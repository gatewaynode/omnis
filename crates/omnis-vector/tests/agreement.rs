//! The collision mirror agrees with the simulation on every edge of every test map
//! (presentation-ARCHITECTURE.md §5.4, §10.2): for each cell and heading, `collide::blocks` names a
//! reason exactly when `apply(Step)` reports `Blocked` with that reason, closed doors and open.

use crate::common;

use common::{SEED, data, heights_data, hooked_data, levels_data, map, objects_data, press_plate};
use omnis_sim::api::ObjectState;
use omnis_sim::omnis_core::{Direction, Facing, Position};
use omnis_sim::{BlockReason, Command, Event, Rejection, Settings, World, apply};
use omnis_vector::collide::{Hold, blocks};
use omnis_vector::sim::SimWorld;

/// What the engine answers a step forward with: `Blocked` and its reason, a hook's refusal, or
/// nothing when the step is taken.
fn simulated(world: &World, data: &omnis_sim::omnis_data::Data) -> Option<Hold> {
    let mut trial = world.clone();
    match apply(&mut trial, data, Command::Step(Direction::Forward)) {
        Ok(events) => events.iter().find_map(|e| match e {
            Event::Blocked { reason } => Some(Hold::Blocked(*reason)),
            _ => None,
        }),
        Err(refusal @ Rejection::Hook { .. }) => Some(Hold::Refused(refusal)),
        Err(other) => panic!("explore accepts a step: {other}"),
    }
}

/// What `agree` met: every heading checked, doors opened, service doors, cliffs, edges onto no
/// ground.
#[derive(Default)]
struct Met {
    checked: usize,
    doors: usize,
    services: usize,
    cliffs: usize,
    no_ground: usize,
    objects: usize,
    refused: usize,
}

/// Every map, level, cell and heading of `data`: the mirror names the simulation's reason.
fn agree(data: &omnis_sim::omnis_data::Data) -> Met {
    agree_in(
        data,
        &SimWorld::start(data, SEED, Settings::default()).expect("an entry map"),
    )
}

/// `agree` from the world `base`, its maps' state as it has them.
fn agree_in(data: &omnis_sim::omnis_data::Data, base: &SimWorld) -> Met {
    let mut met = Met::default();
    let Met {
        checked,
        doors,
        services,
        cliffs,
        no_ground,
        objects,
        refused,
    } = &mut met;
    for (&map_id, map) in &data.maps {
        for level in map.levels.iter().map(|l| l.level) {
            for y in 0..map.def.height {
                for x in 0..map.def.width {
                    for facing in Facing::ALL {
                        let mut world = base.clone();
                        world.position = Position {
                            map: map_id,
                            level,
                            x,
                            y,
                            facing,
                        };
                        let mirror = blocks(data, &world, map_id, level, x, y, facing);
                        assert_eq!(
                            mirror,
                            simulated(&world, data),
                            "{} level {level} ({x}, {y}) {facing:?}",
                            map.def.id
                        );
                        *checked += 1;
                        if mirror == Some(Hold::Blocked(BlockReason::Cliff)) {
                            *cliffs += 1;
                        }
                        if mirror == Some(Hold::Blocked(BlockReason::NoGround)) {
                            *no_ground += 1;
                        }
                        if mirror == Some(Hold::Blocked(BlockReason::Object)) {
                            *objects += 1;
                        }
                        if matches!(mirror, Some(Hold::Refused(_))) {
                            *refused += 1;
                        }
                        if mirror == Some(Hold::Blocked(BlockReason::ClosedDoor)) {
                            // Where an object is in reach too, Use asks which: the door.
                            let events = match apply(&mut world, data, Command::Interact) {
                                Err(Rejection::ChooseVerb { .. }) => {
                                    apply(&mut world, data, Command::Door).expect("the door")
                                }
                                other => other.expect("explore accepts interact"),
                            };
                            // On a service's site Interact enters the service, not the door.
                            if events
                                .iter()
                                .any(|e| matches!(e, Event::ServiceEntered { .. }))
                            {
                                *services += 1;
                                continue;
                            }
                            let opened = blocks(data, &world, map_id, level, x, y, facing);
                            assert_ne!(
                                opened,
                                Some(Hold::Blocked(BlockReason::ClosedDoor)),
                                "the door opened"
                            );
                            assert_eq!(
                                opened,
                                simulated(&world, data),
                                "open door {} level {level} ({x}, {y}) {facing:?}",
                                map.def.id
                            );
                            *doors += 1;
                        }
                    }
                }
            }
        }
    }
    // Every map, every level, every cell, four headings.
    let cells: usize = data
        .maps
        .values()
        .map(|m| m.levels.len() * usize::from(m.def.width) * usize::from(m.def.height))
        .sum();
    assert_eq!(*checked, 4 * cells);
    met
}

#[test]
fn the_mirror_agrees_with_the_simulation_everywhere() {
    let met = agree(&data());
    assert!(met.doors > 0, "the dungeon's doors were exercised");
    assert!(met.services > 0, "the town's service doors were met");
}

/// The engine's elevation fixture (M8.5 step 1a): slopes, cliffs, a one-way edge and a ramp.
#[test]
fn the_mirror_agrees_on_cliffs_and_ramps() {
    let met = agree(&heights_data());
    assert!(met.cliffs > 10, "{} cliffs met", met.cliffs);
}

/// The engine's levels fixture (M8.5 step 1b): four levels, each checked on its own cells, with
/// edges onto no ground.
#[test]
fn the_mirror_agrees_on_every_level() {
    let met = agree(&levels_data());
    assert!(
        met.no_ground > 0,
        "{} edges onto no ground met",
        met.no_ground
    );
}

/// The engine's objects fixture (M8.5 step 2): the yard's footprints block as the engine's do,
/// the shut gate across the hedge's gap among them, and once the gate is open it no longer does.
#[test]
fn the_mirror_agrees_on_the_yard_s_objects() {
    let data = objects_data();
    let mut world = SimWorld::start(&data, SEED, Settings::default()).expect("an entry map");
    let shut = agree_in(&data, &world);
    assert!(shut.objects > 10, "{} steps into objects met", shut.objects);
    let yard = map(&data, "objects:map:yard");
    let gap = |w: &SimWorld| {
        blocks(
            &data,
            w,
            yard,
            omnis_sim::omnis_core::Level::GROUND,
            3,
            2,
            Facing::South,
        )
    };
    assert_eq!(
        gap(&world),
        Some(Hold::Blocked(BlockReason::Object)),
        "the shut gate"
    );
    world.map_state(yard).objects.insert(
        "gate_1".into(),
        ObjectState {
            state: Some("open".into()),
            ..ObjectState::default()
        },
    );
    let open = agree_in(&data, &world);
    assert_eq!(gap(&world), None, "through the open gate");
    assert!(open.objects < shut.objects);
}

/// The engine's hooks fixture (universal hooks, step 5): a step a before-hook refuses is held
/// by the mirror with the engine's own refusal, a cell's hook while its flag stands and a
/// thing's while it lies in its state; the traps and the slide hold nothing.
#[test]
fn the_mirror_agrees_on_the_steps_hooks_refuse() {
    let data = hooked_data();
    let mut world = SimWorld::start(&data, SEED, Settings::default()).expect("an entry map");
    let row = map(&data, "hooked:map:row");
    let ahead = |w: &SimWorld| {
        blocks(
            &data,
            w,
            row,
            omnis_sim::omnis_core::Level::GROUND,
            3,
            0,
            Facing::West,
        )
    };
    assert_eq!(agree_in(&data, &world).refused, 0, "nothing is armed");
    assert_eq!(ahead(&world), None);
    // The ward: the cell's own hook, from both sides of it.
    press_plate(&mut world, &data, 1);
    assert_eq!(agree_in(&data, &world).refused, 2, "the ward");
    assert_eq!(
        ahead(&world),
        Some(Hold::Refused(Rejection::Hook {
            object: None,
            hook: "ward".into(),
            key: "hooked:text:warded".into(),
            member: None,
        }))
    );
    // The fallen post: a thing's hook, by its state.
    press_plate(&mut world, &data, 0);
    world.map_state(row).objects.insert(
        "other".into(),
        ObjectState {
            state: Some("down".into()),
            ..ObjectState::default()
        },
    );
    assert_eq!(agree_in(&data, &world).refused, 2, "the fallen post");
    assert_eq!(
        ahead(&world),
        Some(Hold::Refused(Rejection::Hook {
            object: Some("other".into()),
            hook: "guard".into(),
            key: "hooked:text:guarded".into(),
            member: None,
        }))
    );
}
