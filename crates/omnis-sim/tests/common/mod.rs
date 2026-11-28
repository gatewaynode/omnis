//! Shared setup for the simulation's integration tests: real pack data, no mocks.
#![allow(dead_code)]

use crate::ledger::apply;
use omnis_core::{Direction, Facing, Pcg32, Position, Rotation, StreamName};
use omnis_data::{Alignment, Data, Disposition, Skill, load_packs};
use omnis_sim::omnis_rules::{Draft, monster_hit_points};
use omnis_sim::{
    ActorRef, CombatCommand, Command, EncounterChoice, EncounterSource, EncounterState, Event,
    Mode, ModeKind, PartyCommand, Rejection, Settings, Stack, Word, World, combat_view,
    parse_script,
};
use std::path::PathBuf;

pub fn test_pack() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../crates/omnis-sim/tests/packs/test")
}

pub fn base_pack() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs/base")
}

/// The base content and the test maps, in the order every default pack list uses.
pub fn data() -> Data {
    load_packs(&[&base_pack(), &test_pack()]).unwrap_or_else(|r| panic!("{r}"))
}

pub fn world(data: &Data) -> World {
    new_world(data, 0x0123_4567_89ab_cdef, Settings::default())
}

/// A new game placed on the meadow's start. New games begin in town (M7); the tests written
/// before the town existed start where new games used to, with nothing else changed. The
/// town's own tests and the replays use `World::new` and walk out through the gate.
pub fn new_world(data: &Data, seed: u64, settings: Settings) -> World {
    let mut world = World::new(data, seed, settings).expect("entry map");
    let map = data.registry.maps.get("test:map:meadow").expect("meadow");
    let (x, y, facing) = data.maps[&map].def.start;
    world.position = Position {
        map,
        level: data.maps[&map].def.start_level,
        x,
        y,
        facing,
    };
    world
}

pub fn step(world: &mut World, data: &Data) -> Vec<Event> {
    apply(world, data, Command::Step(Direction::Forward)).expect("explore accepts steps")
}

pub fn turn(world: &mut World, data: &Data, rotation: Rotation) -> Vec<Event> {
    apply(world, data, Command::Turn(rotation)).expect("explore accepts turns")
}

pub fn interact(world: &mut World, data: &Data) -> Vec<Event> {
    apply(world, data, Command::Interact).expect("explore accepts interact")
}

/// Everything but the per-step chatter: the trailing `Visible` and the random encounter check
/// a map with a table rolls on every step.
pub fn without_visible(events: Vec<Event>) -> Vec<Event> {
    events
        .into_iter()
        .filter(|e| !matches!(e, Event::Visible { .. } | Event::EncounterCheck { .. }))
        .collect()
}

pub fn draft(name: &str, race: &str, class: &str, scores: [u8; 6], skills: &[Skill]) -> Draft {
    Draft {
        name: name.to_owned(),
        race: format!("base:race:{race}"),
        class: format!("base:class:{class}"),
        background: "base:background:acolyte".to_owned(),
        alignment: Alignment::LawfulGood,
        scores,
        skills: skills.to_vec(),
    }
}

/// Six drafts: two fighters, two clerics, a wizard, a rogue, in marching order.
pub fn six() -> Vec<Draft> {
    let two = [Skill::Athletics, Skill::Perception];
    vec![
        draft("Brenna", "human", "fighter", [15, 14, 13, 12, 10, 8], &two),
        draft(
            "Durin",
            "dwarf",
            "cleric",
            [10, 8, 14, 10, 15, 8],
            &[Skill::Medicine, Skill::History],
        ),
        draft(
            "Ilvara",
            "elf",
            "wizard",
            [8, 14, 13, 15, 12, 10],
            &[Skill::Arcana, Skill::History],
        ),
        draft(
            "Pip",
            "halfling",
            "rogue",
            [8, 15, 12, 10, 13, 14],
            &[
                Skill::Stealth,
                Skill::Acrobatics,
                Skill::Deception,
                Skill::Perception,
            ],
        ),
        draft("Gorm", "dwarf", "fighter", [15, 10, 14, 8, 13, 8], &two),
        draft(
            "Wren",
            "human",
            "cleric",
            [10, 10, 12, 8, 15, 13],
            &[Skill::Medicine, Skill::Persuasion],
        ),
    ]
}

/// The first `count` of the six drafts, created through commands.
pub fn party_of(world: &mut World, data: &Data, count: usize) {
    for draft in six().into_iter().take(count) {
        apply(world, data, Command::Party(PartyCommand::Create(draft))).expect("a valid draft");
    }
}

/// A hand-built encounter of base monsters by short name, each individual at the rules'
/// hit points, retreating to `retreat`.
pub fn encounter(
    data: &Data,
    stacks: &[(&str, u8)],
    disposition: Disposition,
    retreat: Position,
) -> EncounterState {
    let stream = StreamName::new("combat");
    let mut rng = Pcg32::for_stream(0, &stream);
    let stacks = stacks
        .iter()
        .map(|(name, count)| {
            let id = data
                .registry
                .monsters
                .get(&format!("base:monster:{name}"))
                .unwrap_or_else(|| panic!("{name}"));
            let hp = monster_hit_points(&data.monsters[&id], data, &mut rng, &stream).unwrap();
            Stack {
                monster: id,
                initial: *count,
                hp: vec![hp; usize::from(*count)],
                spent: Vec::new(),
                distance: 5,
            }
        })
        .collect();
    EncounterState {
        source: EncounterSource::Random,
        stacks,
        disposition,
        retreat,
    }
}

/// Put a stack of the fight under way `feet` from the party's front line: 600 is past any bow
/// in the packs, so it only closes, by its speed a turn.
pub fn stand_back(world: &mut World, stack: usize, feet: u16) {
    let Mode::Combat(state) = &mut world.mode else {
        panic!("no fight");
    };
    state.encounter.stacks[stack].distance = feet;
}

/// From the meadow start to the rats at (3, 8) of the dungeon: up the road through the
/// portal, down the first room, left to the door, through it, and three tiles in.
pub fn walk_to_the_rats() -> Vec<Command> {
    // Eleven steps up the road and down the stairs, arriving facing east (away from the way
    // back up); a right turn faces south, into the dungeon.
    let mut commands = vec![Command::Step(Direction::Forward); 11];
    commands.push(Command::Turn(Rotation::Right));
    commands.extend(vec![Command::Step(Direction::Forward); 5]);
    commands.extend([
        Command::Turn(Rotation::Left),
        Command::Step(Direction::Forward),
        Command::Step(Direction::Forward),
        Command::Turn(Rotation::Right),
        Command::Interact,
        Command::Step(Direction::Forward),
        Command::Step(Direction::Forward),
        Command::Step(Direction::Forward),
    ]);
    commands
}

/// The first living stack the acting member can reach.
pub fn reachable_stack(world: &World, data: &Data) -> Option<u8> {
    combat_view(world, data)?
        .stacks
        .iter()
        .find(|s| s.alive && s.reachable)
        .map(|s| s.stack)
}

/// Fight whatever stands in the way until the party explores again: attack on an encounter,
/// then the nearest reachable stack on every member turn. Every command taken is appended to
/// `commands`; the events come back.
/// The actor whose turn a fight waits on, if a fight is on.
fn acting(world: &World) -> Option<ActorRef> {
    match &world.mode {
        Mode::Combat(state) => state.current_actor(),
        _ => None,
    }
}

/// One command as one whole turn, as a turn was before the budget (M7c): when the member's turn
/// goes on with the action spent (a bonus action has something left to pay for), it is ended.
pub fn act(world: &mut World, data: &Data, command: Command) -> Result<Vec<Event>, Rejection> {
    let before = acting(world);
    let mut events = apply(world, data, command)?;
    let spent = matches!(&world.mode, Mode::Combat(state) if state.budget.actions == 0);
    if before.is_some() && acting(world) == before && spent {
        events.extend(apply(world, data, Command::Combat(CombatCommand::EndTurn))?);
    }
    Ok(events)
}

pub fn settle(world: &mut World, data: &Data, commands: &mut Vec<Command>) -> Vec<Event> {
    settle_with_deeds(world, data, commands, &mut Vec::new())
}

/// [`settle`], with the deeds of every command it took added to `deeds`.
pub fn settle_with_deeds(
    world: &mut World,
    data: &Data,
    commands: &mut Vec<Command>,
    deeds: &mut Vec<omnis_sim::Deed>,
) -> Vec<Event> {
    let mut apply = |world: &mut World, data: &Data, command: Command| {
        crate::ledger::enacted(world, data, command).map(|told| {
            deeds.extend(told.deeds);
            told.events
        })
    };
    let mut events = Vec::new();
    for _ in 0..1000 {
        let command = match &world.mode {
            Mode::Explore | Mode::Town(_) => return events,
            Mode::Encounter(_) => Command::Encounter(EncounterChoice::Attack),
            Mode::Combat(_) => {
                let stack = reachable_stack(world, data).expect("something to hit");
                Command::Combat(CombatCommand::Attack { stack })
            }
        };
        let before = acting(world);
        events.extend(apply(world, data, command.clone()).unwrap_or_else(|r| panic!("{r}")));
        commands.push(command);
        let spent = matches!(&world.mode, Mode::Combat(state) if state.budget.actions == 0);
        if before.is_some() && acting(world) == before && spent {
            let end = Command::Combat(CombatCommand::EndTurn);
            events.extend(apply(world, data, end.clone()).unwrap_or_else(|r| panic!("{r}")));
            commands.push(end);
        }
    }
    panic!("the fight did not end");
}

/// Apply commands in order, settling any fight on the way; returns every command taken and
/// every event.
pub fn play(world: &mut World, data: &Data, script: &[Command]) -> (Vec<Command>, Vec<Event>) {
    let mut commands = Vec::new();
    let mut events = Vec::new();
    for command in script {
        events.extend(apply(world, data, command.clone()).unwrap_or_else(|r| panic!("{r}")));
        commands.push(command.clone());
        events.extend(settle(world, data, &mut commands));
    }
    (commands, events)
}

/// A world with the six drafts in marching order, ids 0 to 5, exploring: what the words that
/// name members but no rows resolve against in the tests that check a word's syntax.
pub fn six_world(data: &Data) -> World {
    let mut world = world(data);
    party_of(&mut world, data, 6);
    world
}

/// One script word as a command for [`six_world`]; `None` when it is not a word, or names a row
/// that world has not got (a combat row outside a fight).
pub fn word(text: &str) -> Option<Command> {
    let data = data();
    let world = six_world(&data);
    Word::parse(text).and_then(|w| w.command(&world, &data))
}

/// A script as commands for this world as it stands now: each word's slots and rows resolved
/// against it, all at once.
pub fn script(world: &World, data: &Data, text: &str) -> Vec<Command> {
    parse_script(text)
        .unwrap_or_else(|e| panic!("{e}"))
        .iter()
        .map(|w| {
            w.command(world, data)
                .unwrap_or_else(|| panic!("{w}: no such member or row"))
        })
        .collect()
}

/// A script as commands for [`six_world`].
pub fn script_for_six(text: &str) -> Vec<Command> {
    let data = data();
    script(&six_world(&data), &data, text)
}

/// Where each service stands in the test town.
pub fn site(name: &str) -> (u16, u16) {
    match name {
        "inn" => (1, 1),
        "temple" => (4, 1),
        "trainer" => (7, 1),
        "guild" => (10, 1),
        "smith" => (1, 3),
        "tavern" => (4, 3),
        "bank" => (7, 3),
        _ => panic!("no {name}"),
    }
}

/// A new game with two members and 50 gold, inside the named service.
pub fn inside(data: &Data, name: &str) -> World {
    inside_with(data, name, 2)
}

/// A new game with the first `members` of the six and 50 gold, inside the named service.
pub fn inside_with(data: &Data, name: &str, members: usize) -> World {
    let mut world = World::new(data, 11, Settings::default()).unwrap();
    party_of(&mut world, data, members);
    world.party.gold = 5000;
    let map = data.registry.maps.get("test:map:town").unwrap();
    let (x, y) = site(name);
    world.position = Position {
        map,
        level: omnis_core::Level::GROUND,
        x,
        y,
        facing: Facing::North,
    };
    apply(&mut world, data, Command::Interact).unwrap();
    assert_eq!(world.mode.kind(), ModeKind::Town, "inside the {name}");
    world
}
