//! Monsters before the party: the trigger when a step lands on a placed group or a random
//! table fires, the stacks they stand in, surprise, and the four choices (attack, bribe, hide,
//! run) before a fight.

use crate::apply::retreat as retreat_to;
use crate::checks::{self, CheckSpec};
use crate::combat::state::can_fight;
use crate::combat::{self, Roller, run_dc};
use crate::command::Rejection;
use crate::deed::{Act, Told};
use crate::event::{ActorRef, CheckKind, Event, Surprise};
use crate::names::id_of;
use crate::world::{Mode, World};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use omnis_core::{Dice, Facing, MapId, MonsterId, Position, RollTrace, StreamName};
use omnis_data::omnis_expr::Value;
use omnis_data::{Ability, Data, Disposition, Proficiency, ResolvedRandom, Skill};
use omnis_rules::{
    Roll, RollMode, RuleError, kept_d20, modifier_of, monster_hit_points, passive,
    passive_perception,
};
use serde::{Deserialize, Serialize};

/// Where an encounter came from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EncounterSource {
    /// A placement on the map, by its id (M8.5 7h2; before, its row in the map file).
    Fixed(#[serde(deserialize_with = "crate::save::row_or_id")] String),
    /// The map's random table.
    Random,
    /// The map's random table, come upon the party at rest (M7 step 5).
    Ambush,
}

/// What the party does about the monsters ahead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EncounterChoice {
    /// Fight.
    Attack,
    /// Pay them to leave (`bribe.cost`); a friendly group asks nothing.
    Bribe,
    /// Slip past on Stealth against their passive Perception; they stay on the tile.
    Hide,
    /// Back off to the tile the party came from, on Dexterity against `run_dc`.
    Run,
}

/// A stack of one monster type. Individuals are their hit points; a dead one is removed, so
/// the length is the living count. An emptied stack keeps its slot so indices stay stable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stack {
    /// The monster type.
    pub monster: MonsterId,
    /// How many there were.
    pub initial: u8,
    /// Hit points of each living individual, in order.
    pub hp: Vec<i32>,
    /// Spell points each caster has spent, aligned with `hp` (M7c); missing entries spent none.
    #[serde(default)]
    pub spent: Vec<u8>,
    /// Feet from the party's front line (owner, 2026-11-14); [`ENGAGED_FEET`] is engaged, and
    /// what a fight saved before distances were kept loads at.
    #[serde(default = "engaged")]
    pub distance: u16,
}

/// The distance of a stack that is engaged: one five-foot square.
pub const ENGAGED_FEET: u16 = omnis_data::SQUARE_FEET;
/// The most stacks a fight holds: past it a push no longer splits a stack.
pub const MAX_FIGHT_STACKS: usize = 12;
/// How far each later stack stands behind the one before, unless the rules say
/// (`stack_spacing_feet`).
pub const DEFAULT_STACK_SPACING: u16 = 10;

const fn engaged() -> u16 {
    ENGAGED_FEET
}

/// Feet between the party and a group `tiles` tiles off on the party's map: the map's own
/// scale, a tile being one square where it states none, and never nearer than engaged.
pub(crate) fn feet_off(world: &World, data: &Data, tiles: u16) -> u16 {
    let tile = data
        .maps
        .get(&world.position.map)
        .map_or(u32::from(ENGAGED_FEET), |m| m.def.tile_feet());
    let feet = u32::from(tiles).saturating_mul(tile);
    u16::try_from(feet).unwrap_or(u16::MAX).max(ENGAGED_FEET)
}

/// Tiles from the party to a cell of its map, as a king moves.
fn tiles_to(world: &World, x: u16, y: u16) -> u16 {
    let pos = world.position;
    pos.x.abs_diff(x).max(pos.y.abs_diff(y))
}

impl Stack {
    /// Whether anyone in it still stands.
    #[must_use]
    pub fn alive(&self) -> bool {
        !self.hp.is_empty()
    }

    /// The living count.
    #[must_use]
    pub fn count(&self) -> u8 {
        u8::try_from(self.hp.len()).unwrap_or(u8::MAX)
    }
}

/// An encounter in progress: from the trigger through the fight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncounterState {
    /// Where it came from.
    pub source: EncounterSource,
    /// The stacks, in order; the first ones stand in front.
    pub stacks: Vec<Stack>,
    /// How the monsters feel about the party.
    pub disposition: Disposition,
    /// Where Run and Flee put the party: the tile it came from, facing away.
    pub retreat: Position,
}

/// The random encounter stream: separate from `combat`, so walking never moves the fight's dice.
fn encounter_stream() -> StreamName {
    StreamName::new("encounter")
}

/// After a step: a placed group on the tile that is not cleared, else the map's random table.
pub(crate) fn trigger(
    world: &mut World,
    data: &Data,
    from: Position,
    move_facing: Facing,
    events: &mut Told,
) -> Result<(), RuleError> {
    let pos = world.position;
    let Some(map) = data.maps.get(&pos.map) else {
        return Ok(());
    };
    let retreat = Position {
        map: from.map,
        level: from.level,
        x: from.x,
        y: from.y,
        facing: move_facing.opposite(),
    };
    let cleared = |id: &str| {
        world
            .maps
            .get(&pos.map)
            .is_some_and(|s| s.cleared.contains(id))
    };
    let placed = map
        .encounter_at(pos.level, pos.x, pos.y)
        .filter(|e| !cleared(&e.id));
    let (source, stacks, disposition, counts) = if let Some(e) = placed {
        (
            EncounterSource::Fixed(e.id.clone()),
            e.stacks.clone(),
            e.disposition,
            Vec::new(),
        )
    } else if world.quiet > 0 {
        // The quiet after an encounter: no roll, no draw, one step less of it.
        world.quiet -= 1;
        return Ok(());
    } else if let Some(random) = &map.random {
        match random_roll(world, data, random, events)? {
            Some(picked) => picked,
            None => return Ok(()),
        }
    } else {
        return Ok(());
    };
    // The group was a tile away when the step began.
    let start = feet_off(world, data, 1);
    begin(
        world,
        data,
        source,
        stacks,
        disposition,
        counts,
        (retreat, start),
        events,
    )
}

type Picked = (
    EncounterSource,
    Vec<(MonsterId, u8)>,
    Disposition,
    Vec<RollTrace>,
);

/// One d100 on the encounter stream against the map's chance; a hit picks an entry by weight
/// and rolls its counts on the same stream.
fn random_roll(
    world: &mut World,
    data: &Data,
    random: &ResolvedRandom,
    events: &mut Told,
) -> Result<Option<Picked>, RuleError> {
    let stream = encounter_stream();
    let rng = world.stream(&stream);
    let roll = Dice::new(1, 100)
        .roll(rng, &stream)
        .map_err(|e| RuleError::new("encounter", format!("{e}")))?;
    let chance = random.chance_percent;
    // A pack without the slot (the test fixtures on their own) gets the plain comparison.
    let fired = if data.rules.slot("encounter.random").is_some() {
        let outcome = data.rules.eval(
            "encounter.random",
            &[
                ("roll", Value::Int(i64::from(roll.total))),
                ("chance_percent", Value::Int(i64::from(chance))),
            ],
            rng,
            &stream,
        )?;
        matches!(outcome.value, Value::Bool(true))
    } else {
        roll.total <= i32::from(chance)
    };
    events.push(Event::EncounterCheck {
        roll,
        chance,
        fired,
    });
    if !fired {
        return Ok(None);
    }
    pick(world, random, EncounterSource::Random)
}

/// An entry of a random table picked by weight, its counts rolled, all on the encounter
/// stream; `None` for a table with no weight.
fn pick(
    world: &mut World,
    random: &ResolvedRandom,
    source: EncounterSource,
) -> Result<Option<Picked>, RuleError> {
    let stream = encounter_stream();
    let rng = world.stream(&stream);
    let total = random.total_weight();
    if total == 0 {
        return Ok(None);
    }
    let mut pick = rng.below(total);
    let Some(entry) = random.entries.iter().find(|e| {
        if pick < u32::from(e.weight) {
            true
        } else {
            pick -= u32::from(e.weight);
            false
        }
    }) else {
        return Ok(None);
    };
    let mut stacks = Vec::new();
    let mut counts = Vec::new();
    for (monster, dice) in &entry.stacks {
        let trace = dice
            .roll(rng, &stream)
            .map_err(|e| RuleError::new("encounter", format!("{e}")))?;
        stacks.push((
            *monster,
            u8::try_from(trace.total.clamp(1, 99)).unwrap_or(1),
        ));
        counts.push(trace);
    }
    Ok(Some((source, stacks, entry.disposition, counts)))
}

/// A rest ambushed: a group from the map's random table comes to the party's own tile, the
/// party facing it (so Run turns it away), surprise as `rest_ambush_surprise` says. Nothing
/// happens on a map with no table or no weight.
pub(crate) fn ambush(world: &mut World, data: &Data, events: &mut Told) -> Result<(), RuleError> {
    let pos = world.position;
    let Some(random) = data.maps.get(&pos.map).and_then(|m| m.random.as_ref()) else {
        return Ok(());
    };
    let Some((source, stacks, disposition, counts)) = pick(world, random, EncounterSource::Ambush)?
    else {
        return Ok(());
    };
    let retreat = Position {
        facing: pos.facing.opposite(),
        ..pos
    };
    // It comes upon the party where it lies.
    begin(
        world,
        data,
        source,
        stacks,
        disposition,
        counts,
        (retreat, ENGAGED_FEET),
        events,
    )
}

/// Meet the placed group `id` of the party's map where the party stands (M8.5 step 2c:
/// `Approach` on a group that stands in view), Run putting it back at `retreat`.
pub(crate) fn meet(
    world: &mut World,
    data: &Data,
    id: &str,
    retreat: Position,
    events: &mut Told,
) -> Result<(), RuleError> {
    let Some(e) = data
        .maps
        .get(&world.position.map)
        .and_then(|m| m.encounter(id))
    else {
        return Ok(());
    };
    let start = feet_off(world, data, tiles_to(world, e.x, e.y));
    begin(
        world,
        data,
        EncounterSource::Fixed(e.id.clone()),
        e.stacks.clone(),
        e.disposition,
        Vec::new(),
        (retreat, start),
        events,
    )
}

/// The stacks of a group as a fight holds them, each individual's hit points rolled, the first
/// `start` feet from the party and each later one behind the one before.
fn build(
    data: &Data,
    stacks: &[(MonsterId, u8)],
    start: u16,
    roller: &mut Roller,
) -> Result<Vec<Stack>, RuleError> {
    let spacing = data
        .rules
        .value("stack_spacing_feet")
        .and_then(|v| u16::try_from(v).ok())
        .unwrap_or(DEFAULT_STACK_SPACING);
    let mut distance = start;
    let mut built = Vec::with_capacity(stacks.len());
    for (monster, count) in stacks {
        let m = data
            .monsters
            .get(monster)
            .ok_or_else(|| RuleError::new("encounter", "an encounter names an unknown monster"))?;
        let mut hp = Vec::with_capacity(usize::from(*count));
        for _ in 0..*count {
            hp.push(monster_hit_points(
                m,
                data,
                &mut roller.rng,
                &roller.stream,
            )?);
        }
        built.push(Stack {
            monster: *monster,
            initial: *count,
            hp,
            spent: Vec::new(),
            distance,
        });
        distance = distance.saturating_add(spacing);
    }
    Ok(built)
}

/// The party's best passive Perception among those who can act.
fn best_perception(world: &World, data: &Data) -> Result<i64, RuleError> {
    let mut perception = 0;
    for member in world.party.members.iter().filter(|m| can_fight(m, data)) {
        perception = perception.max(passive(member, data, Skill::Perception)?);
    }
    Ok(perception)
}

/// The placed group `id` of the party's map as a fight's encounter, struck from the road (the
/// opening strike, PRD §8.2): its stacks are rolled as for any meeting, it is hostile whatever
/// it was, it had no chance to notice the party first and there is no choice before the fight
/// (whether it is surprised is the party's roll, `combat::start_struck`), and Run puts the
/// party back at `retreat`. None when the map has no such group.
pub(crate) fn struck(
    world: &mut World,
    data: &Data,
    id: &str,
    retreat: Position,
    events: &mut Told,
) -> Result<Option<EncounterState>, RuleError> {
    let Some(e) = data
        .maps
        .get(&world.position.map)
        .and_then(|m| m.encounter(id))
    else {
        return Ok(None);
    };
    let mut roller = Roller::take(world);
    let start = feet_off(world, data, tiles_to(world, e.x, e.y));
    let built = build(data, &e.stacks, start, &mut roller)?;
    let stacks = e.stacks.iter();
    events.did(Act::Encounter {
        map: world.position.map,
        source: EncounterSource::Fixed(e.id.clone()),
    });
    events.push(Event::EncounterStarted {
        source: EncounterSource::Fixed(e.id.clone()),
        stacks: stacks
            .map(|&(monster, count)| (id_of(&data.registry.monsters, monster), count))
            .collect(),
        disposition: Disposition::Hostile,
        counts: Vec::new(),
        stealth: None,
        perception: best_perception(world, data)?,
        noticed: true,
    });
    roller.store(world);
    world.quiet = quiet_steps(data);
    Ok(Some(EncounterState {
        source: EncounterSource::Fixed(e.id.clone()),
        stacks: built,
        disposition: Disposition::Hostile,
        retreat,
    }))
}

/// Build the stacks `start` feet off, settle surprise, and either offer the choice or start the
/// fight with the party surprised.
#[allow(clippy::too_many_arguments)]
fn begin(
    world: &mut World,
    data: &Data,
    source: EncounterSource,
    stacks: Vec<(MonsterId, u8)>,
    disposition: Disposition,
    counts: Vec<RollTrace>,
    (retreat, start): (Position, u16),
    events: &mut Told,
) -> Result<(), RuleError> {
    let mut roller = Roller::take(world);
    let built = build(data, &stacks, start, &mut roller)?;
    let perception = best_perception(world, data)?;
    // The surprise check is a rules value (`surprise`, off by default since 2026-09-13): with
    // it off every group is noticed and the party always gets its choice.
    // An ambush at rest reads its own value, `rest_ambush_surprise`.
    let key = if source == EncounterSource::Ambush {
        "rest_ambush_surprise"
    } else {
        "surprise"
    };
    let surprise = data.rules.value(key).unwrap_or(0) != 0;
    let (stealth, noticed) = if disposition == Disposition::Friendly || !surprise {
        (None, true)
    } else {
        let dex = stacks
            .iter()
            .filter_map(|(m, _)| data.monsters.get(m))
            .map(|m| modifier_of(m, Ability::Dexterity))
            .max()
            .unwrap_or(0);
        let (trace, face) = kept_d20(RollMode::Normal, &mut roller.rng, &roller.stream)?;
        let roll = Roll {
            trace,
            mode: RollMode::Normal,
            face,
            modifier: dex,
            proficiency: 0,
            bonus: None,
            total: i64::from(face) + dex,
        };
        let noticed = roll.total < perception;
        (Some(roll), noticed)
    };
    events.did(Act::Encounter {
        map: world.position.map,
        source: source.clone(),
    });
    events.push(Event::EncounterStarted {
        source: source.clone(),
        stacks: stacks
            .iter()
            .map(|&(monster, count)| (id_of(&data.registry.monsters, monster), count))
            .collect(),
        disposition,
        counts,
        stealth,
        perception,
        noticed,
    });
    roller.store(world);
    world.quiet = quiet_steps(data);
    let state = EncounterState {
        source,
        stacks: built,
        disposition,
        retreat,
    };
    if noticed {
        world.mode = Mode::Encounter(state);
        Ok(())
    } else {
        combat::start(world, data, state, Surprise::Party, events)
    }
}

/// How many steps after an encounter begins no random table is rolled (rules value
/// `encounter_quiet_steps`; none without it, as in a pack that does not write it).
fn quiet_steps(data: &Data) -> u16 {
    data.rules
        .value("encounter_quiet_steps")
        .map_or(0, |n| u16::try_from(n.max(0)).unwrap_or(u16::MAX))
}

/// The encounter, taken out of the world (the mode becomes Explore until put back).
fn take(world: &mut World) -> Option<EncounterState> {
    match core::mem::replace(&mut world.mode, Mode::Explore) {
        Mode::Encounter(e) => Some(e),
        other => {
            world.mode = other;
            None
        }
    }
}

/// A cleared placement stays cleared when the map file says `once`.
pub(crate) fn clear_once(
    world: &mut World,
    data: &Data,
    source: &EncounterSource,
    events: &mut Told,
) {
    let EncounterSource::Fixed(id) = source else {
        return;
    };
    let map = world.position.map;
    let once = data
        .maps
        .get(&map)
        .and_then(|m| m.encounter(id))
        .is_some_and(|e| e.once);
    if once && world.map_state(map).cleared.insert(id.clone()) {
        events.did(Act::GroupCleared {
            map,
            group: id.clone(),
        });
    }
}

/// The groups placed `once` on a map, and how many of them are cleared: a map is cleared by
/// combat when the two are equal (one way among many to pass it).
#[must_use]
pub fn groups_cleared(world: &World, data: &Data, map: MapId) -> (u16, u16) {
    let Some(def) = data.maps.get(&map) else {
        return (0, 0);
    };
    let cleared = world.maps.get(&map).map(|s| &s.cleared);
    let (mut done, mut total) = (0u16, 0u16);
    for e in def.encounters.iter().filter(|e| e.once) {
        total = total.saturating_add(1);
        if cleared.is_some_and(|c| c.contains(&e.id)) {
            done = done.saturating_add(1);
        }
    }
    (done, total)
}

/// The party's choice before a fight.
pub(crate) fn apply_choice(
    world: &mut World,
    data: &Data,
    choice: EncounterChoice,
    events: &mut Told,
) -> Result<(), Rejection> {
    if !matches!(world.mode, Mode::Encounter(_)) {
        return Err(Rejection::WrongMode);
    }
    match choice {
        EncounterChoice::Attack => {
            let Some(state) = take(world) else {
                return Err(Rejection::WrongMode);
            };
            combat::start(world, data, state, Surprise::None, events).map_err(Rejection::Rule)
        }
        EncounterChoice::Bribe => bribe(world, data, events),
        EncounterChoice::Hide => hide(world, data, events).map_err(Rejection::Rule),
        EncounterChoice::Run => run(world, data, events).map_err(Rejection::Rule),
    }
}

/// What the monsters ahead ask to leave (`bribe.cost` over their total XP and their
/// disposition), so a client can show the price before the choice. The formula draws no dice;
/// the world is read only.
pub fn bribe_cost(world: &World, data: &Data) -> Result<u32, Rejection> {
    let Mode::Encounter(state) = &world.mode else {
        return Err(Rejection::WrongMode);
    };
    cost_of(state, data, &mut Roller::take(world))
}

fn cost_of(state: &EncounterState, data: &Data, roller: &mut Roller) -> Result<u32, Rejection> {
    let xp: i64 = state
        .stacks
        .iter()
        .map(|s| {
            let each = data.monsters.get(&s.monster).map_or(0, |m| i64::from(m.xp));
            each * i64::from(s.initial)
        })
        .sum();
    let cost = data
        .rules
        .eval(
            "bribe.cost",
            &[
                ("xp", Value::Int(xp)),
                (
                    "disposition",
                    Value::Int(i64::try_from(state.disposition.index()).unwrap_or(0)),
                ),
            ],
            &mut roller.rng,
            &roller.stream,
        )
        .map_err(Rejection::Rule)?;
    cost.value
        .as_int()
        .map(|c| u32::try_from(c.max(0)).unwrap_or(u32::MAX))
        .ok_or_else(|| Rejection::Rule(RuleError::new("bribe.cost", "must be an integer")))
}

fn bribe(world: &mut World, data: &Data, events: &mut Told) -> Result<(), Rejection> {
    let Mode::Encounter(state) = &world.mode else {
        return Err(Rejection::WrongMode);
    };
    let mut roller = Roller::take(world);
    let cost = cost_of(state, data, &mut roller)?;
    if world.party.gold < cost {
        return Err(Rejection::CannotAfford {
            cost,
            gold: world.party.gold,
        });
    }
    roller.store(world);
    world.party.pay(cost, events);
    events.push(Event::Bribed { cost });
    if let Some(state) = take(world) {
        clear_once(world, data, &state.source, events);
    }
    Ok(())
}

/// The member who rolls for the group.
fn roller_for(world: &World, data: &Data, spec: &CheckSpec) -> Result<usize, RuleError> {
    checks::best(world, data, spec).ok_or_else(|| RuleError::new("encounter", "no member can act"))
}

/// The best passive Perception among the stacks that stand: what the party's Stealth has to
/// reach.
pub(crate) fn watch(data: &Data, stacks: &[Stack]) -> i64 {
    let standing = stacks.iter().filter(|s| s.alive());
    standing
        .filter_map(|s| data.monsters.get(&s.monster))
        .map(passive_perception)
        .max()
        .unwrap_or(10)
}

/// Hide: Stealth against the monsters' best passive Perception; they stay where they are.
fn hide(world: &mut World, data: &Data, events: &mut Told) -> Result<(), RuleError> {
    let Mode::Encounter(state) = &world.mode else {
        return Ok(());
    };
    let dc = watch(data, &state.stacks);
    let friendly = state.disposition == Disposition::Friendly;
    let spec = CheckSpec {
        with: Some(Proficiency::Skill(Skill::Stealth)),
        ability: Ability::Dexterity,
        mode: RollMode::Normal,
    };
    let member = roller_for(world, data, &spec)?;
    let success = checked(
        world,
        data,
        member,
        spec,
        CheckKind::Hide,
        dc,
        friendly,
        events,
    )?;
    let Some(state) = take(world) else {
        return Ok(());
    };
    if success {
        Ok(())
    } else {
        combat::start(world, data, state, Surprise::Party, events)
    }
}

/// One member's check before a fight: no die when the group is friendly; the roll on the
/// `combat` stream, stored only when it went through.
#[allow(clippy::too_many_arguments)]
fn checked(
    world: &mut World,
    data: &Data,
    member: usize,
    spec: CheckSpec,
    kind: CheckKind,
    dc: i64,
    friendly: bool,
    events: &mut Told,
) -> Result<bool, RuleError> {
    let mut roller = Roller::take(world);
    let (roll, success) = if friendly {
        (None, true)
    } else {
        let roll = checks::roll(world, data, member, &spec, &mut roller, events)?;
        let success = roll.total >= dc;
        (Some(roll), success)
    };
    events.push(Event::Check {
        actor: ActorRef::Member(world.party.members[member].id),
        kind,
        roll,
        dc,
        success,
    });
    roller.store(world);
    Ok(success)
}

/// Run: Dexterity against the run difficulty; the party steps back on success.
fn run(world: &mut World, data: &Data, events: &mut Told) -> Result<(), RuleError> {
    let Mode::Encounter(state) = &world.mode else {
        return Ok(());
    };
    let dc = run_dc(data, state.disposition);
    let friendly = state.disposition == Disposition::Friendly;
    let spec = CheckSpec {
        with: None,
        ability: Ability::Dexterity,
        mode: RollMode::Normal,
    };
    let member = roller_for(world, data, &spec)?;
    let success = checked(
        world,
        data,
        member,
        spec,
        CheckKind::Run,
        dc,
        friendly,
        events,
    )?;
    let Some(state) = take(world) else {
        return Ok(());
    };
    if success {
        retreat_to(world, data, state.retreat, events);
        Ok(())
    } else {
        combat::start(world, data, state, Surprise::Party, events)
    }
}
