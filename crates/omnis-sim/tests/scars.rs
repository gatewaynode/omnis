//! Where a thing is cracked (`tasks/plans/cracks-where-struck.md`; the owner, 2026-11-27: "the
//! damage should always show up from the physical interaction direction"): each degree of
//! damage a thing reaches is remembered with the side the blow came through, and a repair
//! forgets them.

use crate::breaking_doors::{FIGHTER, TORCH, attack, door};
use crate::ledger::apply;
use crate::objects::{objects, yard};
use crate::opening_strike::at;
use omnis_core::{Facing, Level};
use omnis_data::Data;
use omnis_data::ron_io::{parse, to_compact};
use omnis_sim::api::{damage_degree, door_scars, objects_on_level};
use omnis_sim::dev::DevCommand;
use omnis_sim::objects::ObjectState;
use omnis_sim::{Command, Event, Target, World, objects as sim_objects};

const CRATE: &str = "crate_1";
const TOOLS: &str = "base:item:carpenters_tools";

fn thing(id: &str) -> Target {
    Target::Object { object: id.into() }
}

fn seeded(world: &World, seed: u64) -> World {
    let mut world = world.clone();
    world.seed = seed;
    world.rngs.clear();
    world
}

/// The party stands at `(x, y)` of the yard, facing `facing`.
fn stand(world: &mut World, data: &Data, x: u16, y: u16, facing: Facing) {
    let teleport = DevCommand::Teleport {
        map: "objects:map:yard".into(),
        level: Level::GROUND,
        x,
        y,
        facing,
    };
    apply(world, data, Command::Dev(teleport)).expect("a cell of the yard");
}

/// `(damage, broken, scars)` of the crate.
fn crate_state(world: &World, data: &Data) -> (u16, bool, Vec<Facing>) {
    sim_objects::saved(world, yard(data), CRATE).map_or((0, false, Vec::new()), |s| {
        (s.damage, s.broken, s.scars.clone())
    })
}

/// The crate's scars as the scene's view has them.
fn seen(world: &World, data: &Data) -> Vec<Facing> {
    let (objects, _) = objects_on_level(world, data, yard(data), Level::GROUND);
    let one = objects.into_iter().find(|o| o.object == CRATE);
    one.expect("the crate is seen").scars
}

/// `(damage, broken, scars)` of the torch's door.
fn door_state(world: &World, data: &Data) -> (u16, bool, Vec<Facing>) {
    let (x, y, facing) = TORCH;
    let wear = world
        .maps
        .get(&yard(data))
        .map(|s| s.door_wear(Level::GROUND, x, y, facing))
        .unwrap_or_default();
    (wear.damage, wear.broken, wear.scars)
}

fn whole_of_the_crate(data: &Data) -> u16 {
    let world = at(data, 2, 1, Facing::West);
    let (objects, _) = objects_on_level(&world, data, yard(data), Level::GROUND);
    let one = objects.into_iter().find(|o| o.object == CRATE).unwrap();
    one.durability.expect("a crate can be damaged").1
}

#[test]
fn the_degree_of_damage_is_none_then_any_loss_then_half_then_a_quarter() {
    assert_eq!(damage_degree(0, 18), 0);
    assert_eq!(damage_degree(1, 18), 1);
    assert_eq!(damage_degree(8, 18), 1);
    assert_eq!(damage_degree(9, 18), 2);
    assert_eq!(damage_degree(13, 18), 2);
    assert_eq!(damage_degree(14, 18), 3);
    assert_eq!(damage_degree(18, 18), 3);
    assert_eq!(damage_degree(40, 18), 3, "past the whole");
    // At the half and the quarter exactly.
    assert_eq!(damage_degree(7, 16), 1);
    assert_eq!(damage_degree(8, 16), 2);
    assert_eq!(damage_degree(11, 16), 2);
    assert_eq!(damage_degree(12, 16), 3);
    assert_eq!(damage_degree(0, 0), 0);
    assert_eq!(damage_degree(3, 0), 0, "nothing to lose");
    assert_eq!(damage_degree(0, 1), 0);
    assert_eq!(damage_degree(1, 1), 3);
}

/// The crate at (1, 1) is struck from the east, then from the south. After every blow it has as
/// many scars as its degree; the scars it had stay as they were; the new ones are the side
/// struck. Over the seeds: a blow that brings two degrees, a crate scarred on both sides, and
/// a miss are all met (a hit that changes no degree is `scars::mark`'s own test: the crate is
/// too slight for one).
#[test]
fn each_degree_is_scarred_on_the_side_its_blow_came_through() {
    let data = objects();
    let whole = whole_of_the_crate(&data);
    let start = at(&data, 2, 1, Facing::West);
    let (mut two, mut both, mut missed) = (false, false, false);
    for seed in 0..60 {
        let mut world = seeded(&start, seed);
        let command = Command::Attack {
            member: world.party.members[FIGHTER].id,
            target: thing(CRATE),
        };
        let mut side = Facing::East;
        for blow in 0..40 {
            let (before, _, had) = crate_state(&world, &data);
            if blow == 2 || before > 0 && side == Facing::East {
                stand(&mut world, &data, 1, 2, Facing::North);
                side = Facing::South;
            }
            let events = apply(&mut world, &data, command.clone()).expect("a blow");
            let amount = events.iter().find_map(|e| match e {
                Event::ObjectDamaged { amount, .. } => Some(*amount),
                _ => None,
            });
            let amount = amount.expect("the blow is told");
            let (damage, broken, scars) = crate_state(&world, &data);
            assert_eq!(seen(&world, &data), scars, "the view says the same");
            if broken {
                assert!(scars.is_empty(), "a wreck has no cracks to place");
                break;
            }
            let degree = usize::from(damage_degree(damage, whole));
            assert_eq!(scars.len(), degree, "one for each degree: seed {seed}");
            assert_eq!(scars[..had.len()], had[..], "those it had stay");
            assert!(scars[had.len()..].iter().all(|s| *s == side), "{scars:?}");
            missed |= amount == 0;
            two |= scars.len() >= had.len() + 2;
            both |= scars.contains(&Facing::East) && scars.contains(&Facing::South);
        }
    }
    assert!(two && both && missed, "{two} {both} {missed}");
}

/// A door is scarred on the side of its edge the party struck it from, whichever tile names
/// the edge.
#[test]
fn a_door_is_scarred_on_the_side_of_its_edge_that_was_struck() {
    let data = objects();
    let (x, y, facing) = TORCH;
    let scars =
        |world: &World, x, y, facing| door_scars(world, yard(&data), Level::GROUND, x, y, facing);
    // From the north tile.
    let mut world = at(&data, x, y, facing);
    assert!(scars(&world, x, y, facing).is_empty());
    let command = attack(&world, FIGHTER, TORCH);
    while door_state(&world, &data).0 == 0 {
        apply(&mut world, &data, command.clone()).expect("a blow");
    }
    let (_, broken, north) = door_state(&world, &data);
    assert!(!broken && !north.is_empty());
    assert!(north.iter().all(|s| *s == Facing::North), "{north:?}");
    assert_eq!(scars(&world, x, y, facing), north);
    assert_eq!(
        scars(&world, x, y + 1, facing.opposite()),
        north,
        "one edge"
    );
    assert!(
        scars(&world, x, y, facing.opposite()).is_empty(),
        "another edge"
    );
    // From the south tile, on a fresh door.
    let mut world = at(&data, x, y + 1, facing.opposite());
    let command = attack(&world, FIGHTER, (x, y + 1, facing.opposite()));
    while door_state(&world, &data).0 == 0 {
        apply(&mut world, &data, command.clone()).expect("a blow");
    }
    let (_, broken, south) = door_state(&world, &data);
    assert!(!broken && !south.is_empty());
    assert!(south.iter().all(|s| *s == Facing::South), "{south:?}");
    // Broken, it keeps none.
    let mut world = at(&data, x, y, facing);
    let command = attack(&world, FIGHTER, TORCH);
    while !door_state(&world, &data).1 {
        apply(&mut world, &data, command.clone()).expect("a blow");
    }
    assert!(door_state(&world, &data).2.is_empty());
    assert_eq!(door(TORCH), Target::Door { x, y, facing });
}

/// A repair makes a thing whole and forgets where it was cracked.
#[test]
fn a_repair_forgets_the_scars() {
    let data = objects();
    let start = at(&data, 2, 1, Facing::West);
    let repaired = (0..200).any(|seed| {
        let mut world = seeded(&start, seed);
        let member = world.party.members[FIGHTER].id;
        let item = data.registry.items.get(TOOLS).expect("base's tools");
        world.party.members[FIGHTER].equipment.push((item, 1));
        let strike = Command::Attack {
            member,
            target: thing(CRATE),
        };
        while crate_state(&world, &data).0 == 0 {
            apply(&mut world, &data, strike.clone()).expect("a blow");
        }
        if crate_state(&world, &data).1 {
            return false;
        }
        assert!(!crate_state(&world, &data).2.is_empty());
        let repair = Command::Repair {
            member,
            target: thing(CRATE),
        };
        let events = apply(&mut world, &data, repair).expect("a repair");
        let done = events
            .iter()
            .any(|e| matches!(e, Event::ObjectRepaired { .. }));
        if done {
            assert_eq!(crate_state(&world, &data), (0, false, Vec::new()));
            assert!(seen(&world, &data).is_empty());
        } else {
            assert!(!crate_state(&world, &data).2.is_empty(), "a failed repair");
        }
        done
    });
    assert!(repaired, "no seed repaired the crate");
}

/// A thing damaged in a save made before scars were kept reads as it was written, and its next
/// degree fills in the missing ones on the side then struck. What is written keeps the scars,
/// and writes nothing for a thing with none.
#[test]
fn a_save_from_before_the_scars_reads_and_is_filled_at_the_next_degree() {
    let old: ObjectState = parse("(damage: 1)").expect("as it was written");
    assert_eq!(old.damage, 1);
    assert!(old.scars.is_empty());
    assert_eq!(to_compact(&old).unwrap(), "(damage:1)");
    let scarred = ObjectState {
        damage: 5,
        scars: vec![Facing::West, Facing::North],
        ..ObjectState::default()
    };
    let text = to_compact(&scarred).unwrap();
    assert_eq!(text, "(damage:5,scars:[West,North])");
    assert_eq!(parse::<ObjectState>(&text).unwrap(), scarred);

    let data = objects();
    let whole = whole_of_the_crate(&data);
    let mut world = at(&data, 2, 1, Facing::West);
    // Past half, with no memory of where.
    let lost = whole / 2 + 1;
    assert_eq!(damage_degree(lost, whole), 2);
    world.maps.entry(yard(&data)).or_default().objects.insert(
        CRATE.into(),
        ObjectState {
            damage: lost,
            ..old
        },
    );
    assert!(seen(&world, &data).is_empty());
    let command = Command::Attack {
        member: world.party.members[FIGHTER].id,
        target: thing(CRATE),
    };
    while crate_state(&world, &data).0 == lost {
        apply(&mut world, &data, command.clone()).expect("a blow");
    }
    let (damage, broken, scars) = crate_state(&world, &data);
    if !broken {
        assert_eq!(scars.len(), usize::from(damage_degree(damage, whole)));
        assert!(scars.iter().all(|s| *s == Facing::East), "{scars:?}");
    }
}
