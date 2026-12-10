//! Finding hidden objects (M8.5 step 2), four ways. A sharp eye: after each look while
//! exploring, the party's best passive Perception against each hidden object whose cell is in
//! sight within `notice_tiles`. A reveal in force: every hidden object with a magical aura within
//! its range, seen or not. A look for traps (`detect`): one Perception roll against the hidden
//! traps in the party's cell and the one it faces. A search: one Investigation roll by the member best at it against
//! each hidden object in the party's cell and the one it faces, which takes `search_minutes`
//! whether or not anything is there. The same roll turns up lore in reach (owner, 2026-10-16):
//! each cell's, then each object's (a placement's own, else its kind's), when it asks no
//! difficulty or the roll meets it, and a `once` lore only the first time.

use super::act::{reach, reachable};
use super::{Refusal, saved};
use crate::apply::advance;
use crate::checks::{self, CheckSpec};
use crate::combat::Roller;
use crate::combat::state::can_fight;
use crate::command::Rejection;
use crate::deed::{Act, Thing, Told};
use crate::event::{Event, Notice, SeenTile};
use crate::world::{Mode, World};
use alloc::string::String;
use alloc::vec::Vec;
use omnis_core::CharacterId;
use omnis_data::placement::ResolvedPlacement;
use omnis_data::{Data, Proficiency, Skill};
use omnis_rules::{Roll, RollMode, passive, reveal_range};

/// Cells a sharp eye reaches when the rules do not say.
const NOTICE_TILES: u16 = 2;
/// Squares from a find at which it is forgotten when the rules do not say.
const FORGET_TILES: u16 = 10;
/// Minutes a search takes when the rules do not say.
const SEARCH_MINUTES: u32 = 10;
/// Minutes a look for traps takes when the rules do not say.
const DETECT_MINUTES: u32 = 10;

/// What the party finds by looking, after a look while exploring: by a reveal in force or by
/// its best passive Perception.
pub(crate) fn look(world: &mut World, data: &Data, tiles: &[SeenTile], events: &mut Told) {
    let pos = world.position;
    let placements: Vec<&ResolvedPlacement> = data
        .maps
        .get(&pos.map)
        .into_iter()
        .flat_map(|m| m.objects.iter())
        .filter(|p| p.level == pos.level && unfound(world, p))
        .collect();
    if placements.is_empty() || !matches!(world.mode, Mode::Explore) {
        return;
    }
    let near = rule(data, "notice_tiles").map_or(NOTICE_TILES, |v| u16::try_from(v).unwrap_or(0));
    let reveal = reveal_range(&world.party.effects).map(u16::from);
    // The sharpest eye, and whose it is: the first in the order among equals.
    let eye = world
        .party
        .members
        .iter()
        .filter(|m| can_fight(m, data))
        .filter_map(|m| Some((passive(m, data, Skill::Perception).ok()?, m.id)))
        .reduce(|best, next| if next.0 > best.0 { next } else { best });
    let found: Vec<(String, Notice)> = placements
        .into_iter()
        .filter_map(|p| {
            let far = distance(world, p);
            let aura = data
                .objects
                .get(&p.kind)
                .is_some_and(|k| k.attributes.aura.is_some());
            let seen = tiles.iter().any(|t| (t.x, t.y) == (p.x, p.y));
            let sharp = eye.is_some_and(|(e, _)| p.hidden.is_some_and(|dc| e >= i64::from(dc)));
            if aura && reveal.is_some_and(|r| far <= r) {
                Some((p.id.clone(), Notice::Spell))
            } else if seen && far <= near && sharp {
                Some((p.id.clone(), Notice::Passive))
            } else {
                None
            }
        })
        .collect();
    for (object, how) in found {
        let by = eye.map(|(_, id)| id).filter(|_| how == Notice::Passive);
        mark(world, object, how, by, events);
    }
}

/// Who rolled a sweep, what they rolled, and what it found.
struct Swept {
    member: CharacterId,
    roll: Roll,
    found: Vec<String>,
}

/// One roll of `skill` by the member best at it against each hidden placement in the party's
/// cell and the one it faces that `keep` lets through: the unfound ones it meets, in the order
/// the cells are reached.
fn sweep(
    world: &mut World,
    data: &Data,
    skill: Skill,
    keep: impl Fn(&ResolvedPlacement) -> bool,
    events: &mut Told,
) -> Result<Swept, Rejection> {
    let spec = CheckSpec {
        with: Some(Proficiency::Skill(skill)),
        ability: skill.ability(),
        mode: RollMode::Normal,
    };
    let member = checks::best(world, data, &spec).ok_or(Rejection::VerbRefused {
        reason: Refusal::NoneCanAct,
    })?;
    let mut roller = Roller::take_stream(world, "object");
    let roll =
        checks::roll(world, data, member, &spec, &mut roller, events).map_err(Rejection::Rule)?;
    roller.store(world);
    let pos = world.position;
    let mut found: Vec<String> = Vec::new();
    if let Some(map) = data.maps.get(&pos.map) {
        let placements = reach(world, map, pos)
            .into_iter()
            .flat_map(|(x, y)| map.objects_at(pos.level, x, y))
            .map(|(_, p)| p);
        for p in placements {
            let beaten = p.hidden.is_some_and(|dc| roll.total >= i64::from(dc));
            if beaten && keep(p) && unfound(world, p) && !found.contains(&p.id) {
                found.push(p.id.clone());
            }
        }
    }
    Ok(Swept {
        member: world.party.members[member].id,
        roll,
        found,
    })
}

/// Search the party's cell and the one it faces.
pub(crate) fn search(world: &mut World, data: &Data, events: &mut Told) -> Result<(), Rejection> {
    let swept = sweep(world, data, Skill::Investigation, |_| true, events)?;
    let total = swept.roll.total;
    events.push(Event::Searched {
        member: swept.member,
        roll: swept.roll,
    });
    for object in swept.found {
        mark(world, object, Notice::Search, Some(swept.member), events);
    }
    tell(world, data, total, events);
    let minutes =
        rule(data, "search_minutes").map_or(SEARCH_MINUTES, |v| u32::try_from(v).unwrap_or(0));
    advance(world, data, minutes, events);
    Ok(())
}

/// Look for traps in the party's cell and the one it faces (owner, 2026-12-08): the hidden
/// trap kinds only, nested ones too, by Perception; no lore is told. The traps in reach already
/// known, in plain sight or found before, are named with the look, whatever it rolls.
pub(crate) fn detect(world: &mut World, data: &Data, events: &mut Told) -> Result<(), Rejection> {
    let trap = |p: &ResolvedPlacement| data.objects.get(&p.kind).is_some_and(|k| k.trap.is_some());
    // Known before the roll: a look never passes by a trap the party can already see.
    let known: Vec<String> = reachable(world, data)
        .filter(|p| trap(p))
        .map(|p| p.id.clone())
        .collect();
    let swept = sweep(world, data, Skill::Perception, trap, events)?;
    events.push(Event::TrapsSought {
        member: swept.member,
        roll: swept.roll,
        known,
    });
    for object in swept.found {
        mark(world, object, Notice::Detect, Some(swept.member), events);
    }
    let minutes = rule(data, "detect_traps_minutes")
        .map_or(DETECT_MINUTES, |v| u32::try_from(v).unwrap_or(0));
    advance(world, data, minutes, events);
    Ok(())
}

/// Whose lore a search tells: a cell's by its id, or a placement's.
enum Teller {
    Cell(String),
    Object(String),
}

/// Tell the lore in reach that a search's `total` meets, once lore only once.
fn tell(world: &mut World, data: &Data, total: i64, events: &mut Told) {
    let pos = world.position;
    let Some(map) = data.maps.get(&pos.map) else {
        return;
    };
    let meets = |dc: Option<u8>| dc.is_none_or(|dc| total >= i64::from(dc));
    let cells = reach(world, map, pos)
        .into_iter()
        .flat_map(|(x, y)| map.lore.get(&(pos.level, x, y)).into_iter().flatten())
        .filter(|l| meets(l.dc) && !(l.once && world.known.knows_lore(pos.map, &l.id)))
        .map(|l| (l.text.clone(), l.once, Teller::Cell(l.id.clone())));
    let objects = reachable(world, data).filter_map(|p| {
        let lore = p
            .lore
            .as_ref()
            .or_else(|| data.objects.get(&p.kind)?.lore.as_ref())?;
        let spent = lore.once && world.known.was_told(pos.map, &p.id);
        (meets(lore.dc) && !spent)
            .then(|| (lore.text.clone(), lore.once, Teller::Object(p.id.clone())))
    });
    let told: Vec<_> = cells.chain(objects).collect();
    for (key, once, teller) in told {
        let object = match teller {
            Teller::Cell(id) => {
                if once {
                    world.known.lore.insert((pos.map, id));
                }
                None
            }
            Teller::Object(id) => {
                if once {
                    world.known.told.insert((pos.map, id.clone()));
                }
                Some(id)
            }
        };
        events.push(Event::Lore { key, object });
    }
}

/// What the party forgets after a command (owner, 2026-12-01): a find it has left untouched is
/// hidden again once the party is `forget_tiles` squares from it (as a king moves, levels not
/// counted) or on another map, and must be found afresh. Never a thing the party has used (it
/// has a saved state), nor one a reveal in force would show again at once. A rule of 0 forgets
/// nothing, and no rule forgets within the eye's reach (`notice_tiles`). The one place that
/// forgets.
pub(crate) fn forget(world: &mut World, data: &Data, events: &mut Told) {
    let far = rule(data, "forget_tiles").map_or(FORGET_TILES, |v| u16::try_from(v).unwrap_or(0));
    if far == 0 || world.known.found().next().is_none() {
        return;
    }
    // Never inside the eye's own reach, or a thing would be spotted and lost on alternate steps.
    let near = rule(data, "notice_tiles").map_or(NOTICE_TILES, |v| u16::try_from(v).unwrap_or(0));
    let far = far.max(near.saturating_add(1));
    let here = world.position.map;
    let reveal = reveal_range(&world.party.effects).map(u16::from);
    let lost: Vec<(omnis_core::MapId, String)> = world
        .known
        .found()
        .filter(|(map, id)| {
            if saved(world, *map, id).is_some() {
                return false;
            }
            if *map != here {
                return true;
            }
            let placed = data
                .maps
                .get(map)
                .and_then(|m| m.objects.iter().find(|p| p.id == *id));
            placed.is_some_and(|p| {
                let off = distance(world, p);
                let aura = (data.objects.get(&p.kind)).is_some_and(|k| k.attributes.aura.is_some());
                let shown = aura && reveal.is_some_and(|r| off <= r);
                off >= far && !shown
            })
        })
        .cloned()
        .collect();
    for (map, object) in lost {
        world.known.forget(map, &object);
        events.did(Act::Forgot {
            thing: Thing::of(map, &object),
        });
        events.push(Event::Forgotten {
            object,
            map: data.registry.maps.name(map).unwrap_or_default().into(),
        });
    }
}

/// Whether a placement is hidden and not yet found nor taken away, itself or with the thing it
/// is nested in.
fn unfound(world: &World, p: &ResolvedPlacement) -> bool {
    let map = world.position.map;
    p.hidden.is_some()
        && !world.known.has_noticed(map, &p.id)
        && !saved(world, map, &p.id).is_some_and(|s| s.removed)
        && !super::orphaned(world, map, p)
}

/// Cells from the party to a placement's own cell, as a king moves.
fn distance(world: &World, p: &ResolvedPlacement) -> u16 {
    let pos = world.position;
    pos.x.abs_diff(p.x).max(pos.y.abs_diff(p.y))
}

fn rule(data: &Data, key: &str) -> Option<i64> {
    data.rules.value(key)
}

/// The one writer of what the party has found: `by` is whose eye or search found it, nobody's
/// when a spell showed it.
fn mark(
    world: &mut World,
    object: String,
    how: Notice,
    by: Option<CharacterId>,
    events: &mut Told,
) {
    let map = world.position.map;
    world.known.notice(map, &object);
    events.did(Act::Noticed {
        thing: Thing::of(map, &object),
        by,
    });
    events.push(Event::Noticed { object, how, by });
}
