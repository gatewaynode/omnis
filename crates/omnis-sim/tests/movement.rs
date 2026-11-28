//! Walking the test maps: steps, walls, doors, pillars, portals, time, and the automap.

use crate::common;
use crate::ledger::apply;

use common::{data, interact, step, turn, without_visible, world};
use omnis_core::{Direction, Facing, Position, Rotation};
use omnis_sim::world::layer;
use omnis_sim::{
    BlockReason, Command, Event, MessageKey, Op, PARTY, Place, Reply, Settings, World, dispatch,
    query,
};

#[test]
fn a_new_game_starts_in_town_and_the_gate_and_the_road_link_it_to_the_meadow() {
    let data = data();
    let mut world = World::new(&data, 1, Settings::default()).unwrap();
    let town = data.registry.maps.get("test:map:town").unwrap();
    let meadow = data.registry.maps.get("test:map:meadow").unwrap();
    let at = |map, x, y, facing| Position {
        map,
        level: omnis_core::Level::GROUND,
        x,
        y,
        facing,
    };
    assert_eq!(world.position, at(town, 10, 2, Facing::West));
    assert_eq!(world.party_clock().elapsed, 0);
    apply(&mut world, &data, Command::Step(Direction::Back)).unwrap();
    assert_eq!(
        world.position,
        at(meadow, 16, 30, Facing::North),
        "a step back through the gate lands beside the road home"
    );
    turn(&mut world, &data, Rotation::Around);
    step(&mut world, &data);
    assert_eq!(
        world.position,
        at(town, 10, 2, Facing::West),
        "the road's south end leads home"
    );
}

#[test]
fn the_meadow_start_sees_six_clear_rows() {
    let data = data();
    let world = world(&data);
    let meadow = data.registry.maps.get("test:map:meadow").unwrap();
    assert_eq!(
        world.position,
        Position {
            map: meadow,
            level: omnis_core::Level::GROUND,
            x: 16,
            y: 16,
            facing: Facing::North
        }
    );
    assert_eq!(world.party_clock().elapsed, 0);
    assert!(
        world.automap.maps.is_empty(),
        "nothing seen until the first command"
    );
    let view = query::viewport(&world, &data).expect("map loaded");
    assert_eq!((view.detail_depth, view.visibility_depth), (4, 12));
    // Each row is one tile wider than the diagonal on both sides.
    let near: usize = (0..=5).map(|d| 2 * (d + 1) + 1).sum();
    assert!(
        view.tiles[..near].iter().all(|t| t.depth <= 5),
        "nearest rows first"
    );
    assert_eq!(
        view.tiles.iter().filter(|t| t.depth <= 5).count(),
        near,
        "nothing hides the first six rows"
    );
    assert!(
        view.tiles.len() < 169,
        "the tree clumps hide some of the far rows"
    );
    assert_eq!(
        view.tiles[0],
        query::ViewTile {
            depth: 0,
            offset: 0,
            x: 16,
            y: 16,
            terrain: 1,
            height: 0,
            front: query::EdgeView::Open,
            left: query::EdgeView::Open,
            right: query::EdgeView::Open
        }
    );
}

#[test]
fn steps_take_terrain_time_and_fill_the_automap() {
    let data = data();
    let mut world = world(&data);
    let meadow = world.position.map;
    let events = step(&mut world, &data);
    assert_eq!(
        without_visible(events.clone()),
        [
            Event::Moved {
                from: Place {
                    map: "test:map:meadow".to_owned(),
                    level: omnis_core::Level::GROUND,
                    x: 16,
                    y: 16,
                    facing: Facing::North
                },
                to: Place {
                    map: "test:map:meadow".to_owned(),
                    level: omnis_core::Level::GROUND,
                    x: 16,
                    y: 15,
                    facing: Facing::North
                }
            },
            Event::TimeAdvanced {
                holder: "party:0".to_owned(),
                minutes: 1,
                day_rolled: false
            },
        ]
    );
    let Some(Event::Visible { tiles }) = events.last() else {
        panic!("every command ends with Visible")
    };
    assert_eq!(tiles[0].depth, 0);
    let known = query::automap(&world, meadow, omnis_core::Level::GROUND).unwrap();
    assert_eq!(
        known[&(16, 15)].layers,
        layer::VISITED | layer::TERRAIN | layer::STRUCTURE
    );
    assert_eq!(
        known[&(16, 10)].layers,
        layer::TERRAIN | layer::STRUCTURE,
        "seen, not visited"
    );
    assert_eq!(known[&(16, 10)].seen_at, 1);
    assert!(
        !known.contains_key(&(16, 17)),
        "behind the party is not in the cone"
    );

    // Sidestep onto grass costs two minutes; turning costs none.
    let events = apply(&mut world, &data, Command::Step(Direction::Right)).unwrap();
    assert!(
        matches!(events[1], Event::TimeAdvanced { minutes: 2, .. }),
        "{events:?}"
    );
    assert_eq!(world.position.x, 17);
    assert_eq!(world.position.facing, Facing::North);
    let events = turn(&mut world, &data, Rotation::Left);
    assert_eq!(without_visible(events), []);
    assert_eq!(world.position.facing, Facing::West);
    assert_eq!(world.party_clock().elapsed, 3);
    assert_eq!(world.turn, 3);
}

#[test]
fn water_blocks_movement_but_not_sight_and_the_hedge_blocks_both() {
    let data = data();
    let mut world = world(&data);
    let meadow = world.position.map;
    // Pond occupies x 6..=10, y 20..=24. Stand at (11, 22) facing west.
    world.position = Position {
        map: meadow,
        level: omnis_core::Level::GROUND,
        x: 11,
        y: 22,
        facing: Facing::West,
    };
    let events = step(&mut world, &data);
    assert_eq!(
        without_visible(events),
        [Event::Blocked {
            reason: BlockReason::Impassable
        }]
    );
    let known = query::automap(&world, meadow, omnis_core::Level::GROUND).unwrap();
    assert!(
        known.contains_key(&(5, 22)),
        "the far shore is visible across the water"
    );
    // The hedge: at (0, 22) facing west there is nothing to step into.
    world.position = Position {
        map: meadow,
        level: omnis_core::Level::GROUND,
        x: 0,
        y: 22,
        facing: Facing::West,
    };
    let events = step(&mut world, &data);
    assert_eq!(
        without_visible(events),
        [Event::Blocked {
            reason: BlockReason::Wall
        }]
    );
    let view = query::viewport(&world, &data).unwrap();
    assert!(
        view.tiles.iter().all(|t| t.depth == 0),
        "a wall at depth 0 ends the cone"
    );
    assert_eq!(
        view.tiles.len(),
        3,
        "the party's tile and the two beside it"
    );
    assert_eq!(view.tiles[0].front, query::EdgeView::Wall);
}

#[test]
fn the_party_sees_the_tiles_beside_it() {
    let data = data();
    let mut world = world(&data);
    let view = query::viewport(&world, &data).unwrap();
    let row0: Vec<i8> = view
        .tiles
        .iter()
        .filter(|t| t.depth == 0)
        .map(|t| t.offset)
        .collect();
    assert_eq!(
        row0,
        [0, 1, -1],
        "open ground: both neighbours, centre first"
    );

    let dungeon = data.registry.maps.get("test:map:dungeon").unwrap();
    world.position = Position {
        map: dungeon,
        level: omnis_core::Level::GROUND,
        x: 5,
        y: 0,
        facing: Facing::North,
    };
    let view = query::viewport(&world, &data).unwrap();
    let row0: Vec<i8> = view.tiles.iter().map(|t| t.offset).collect();
    assert_eq!(
        row0,
        [0, -1],
        "the room wall on the right hides that neighbour; the map edge ends the cone"
    );
}

#[test]
fn trees_are_opaque() {
    let data = data();
    let mut world = world(&data);
    let meadow = world.position.map;
    // The clump around (24, 10) with radius 3 lies to the north-east of (20, 15).
    world.position = Position {
        map: meadow,
        level: omnis_core::Level::GROUND,
        x: 20,
        y: 15,
        facing: Facing::North,
    };
    let view = query::viewport(&world, &data).unwrap();
    let at = |x: u16, y: u16| view.tiles.iter().any(|t| t.x == x && t.y == y);
    assert!(
        at(20, 8) && at(18, 8),
        "open ground straight ahead and to the left"
    );
    assert!(at(21, 10), "the nearest tree is seen");
    assert!(
        at(21, 9),
        "the tile behind a lone tree shows past its corner"
    );
    assert!(!at(22, 9), "but nothing behind the clump's edge");
    assert!(!at(23, 9) && !at(24, 8), "nor anything past the clump");
    assert!(at(19, 8), "but the line that skirts the clump is clear");
}

#[test]
fn a_step_through_a_portal_names_where_it_lands_as_every_view_does() {
    let data = data();
    let mut world = world(&data);
    for _ in 0..10 {
        step(&mut world, &data);
    }
    let events = step(&mut world, &data);
    let Some(Event::Moved { to, .. }) = events.iter().rfind(|e| matches!(e, Event::Moved { .. }))
    else {
        panic!("no move: {events:?}")
    };
    assert_eq!(*to, Place::of(world.position, &data));
    assert_eq!(to.map, "test:map:dungeon", "the map by its string id");
    assert_eq!(query::here(&world, &data).position, *to);
    let Reply::Status(status) = dispatch(&mut world, &data, &Op::GameStatus).unwrap() else {
        panic!("not a status")
    };
    assert_eq!(status.position, *to);
}

#[test]
fn portals_link_the_maps_both_ways() {
    let data = data();
    let mut world = world(&data);
    let meadow = world.position.map;
    let dungeon = data.registry.maps.get("test:map:dungeon").unwrap();
    for _ in 0..10 {
        step(&mut world, &data);
    }
    assert_eq!((world.position.x, world.position.y), (16, 6));
    let events = without_visible(step(&mut world, &data));
    assert_eq!(events.len(), 4, "{events:?}");
    let meadow_region = data.maps[&meadow].region;
    assert!(
        matches!(&events[3], Event::Reconciled { b, .. } if b == "test:region:dungeon"),
        "entering the dungeon's region reconciles it, not the meadow's {meadow_region:?}: {events:?}"
    );
    assert_eq!(
        events[2],
        Event::Moved {
            from: Place {
                map: "test:map:meadow".to_owned(),
                level: omnis_core::Level::GROUND,
                x: 16,
                y: 5,
                facing: Facing::North
            },
            to: Place {
                map: "test:map:dungeon".to_owned(),
                level: omnis_core::Level::GROUND,
                x: 1,
                y: 0,
                // Away from the stairs back up at (0, 0): the way back stands behind the landing
                // (the entrances and exits enhancement, W1).
                facing: Facing::East
            }
        }
    );
    assert_eq!(world.position.map, dungeon);
    assert_eq!(world.party_clock().elapsed, 11, "eleven road steps");
    assert!(
        query::automap(&world, dungeon, omnis_core::Level::GROUND)
            .unwrap()
            .contains_key(&(1, 0))
    );
    assert!(
        query::automap(&world, meadow, omnis_core::Level::GROUND)
            .unwrap()
            .contains_key(&(16, 5)),
        "the portal tile was visited too"
    );

    // Back out: the exit is the dungeon's (0, 0).
    world.position = Position {
        map: dungeon,
        level: omnis_core::Level::GROUND,
        x: 1,
        y: 0,
        facing: Facing::West,
    };
    step(&mut world, &data);
    assert_eq!(
        world.position,
        Position {
            map: meadow,
            level: omnis_core::Level::GROUND,
            x: 16,
            y: 6,
            facing: Facing::South
        }
    );
}

/// Owner, 2026-09-27 (TODO 3c): the road home was nowhere on the meadow's automap. A party that
/// comes through a portal knows the portal beside where it lands, though its back is to it; no
/// other tile out of sight is known.
#[test]
fn coming_through_a_portal_the_party_knows_the_way_back() {
    let data = data();
    let mut world = World::new(&data, 1, Settings::default()).unwrap();
    let meadow = data.registry.maps.get("test:map:meadow").unwrap();
    let dungeon = data.registry.maps.get("test:map:dungeon").unwrap();
    let events = apply(&mut world, &data, Command::Step(Direction::Back)).unwrap();
    assert_eq!((world.position.map, world.position.y), (meadow, 30));
    let in_sight = |events: &[Event], x, y| {
        events.iter().any(
            |e| matches!(e, Event::Visible { tiles } if tiles.iter().any(|t| (t.x, t.y) == (x, y))),
        )
    };
    assert!(
        !in_sight(&events, 16, 31),
        "the signpost is behind the party"
    );
    let known = query::automap(&world, meadow, omnis_core::Level::GROUND).unwrap();
    let home = known
        .get(&(16, 31))
        .expect("the road home is on the automap");
    assert_eq!(
        home.layers,
        layer::TERRAIN | layer::STRUCTURE,
        "known, not visited"
    );
    for tile in [(15, 31), (17, 31)] {
        assert!(
            !known.contains_key(&tile),
            "{tile:?} is out of sight and no portal"
        );
    }

    // The same from the dungeon's stairs up to the meadow's stairs down, on a fresh automap.
    world.automap.maps.clear();
    world.position = Position {
        map: dungeon,
        level: omnis_core::Level::GROUND,
        x: 1,
        y: 0,
        facing: Facing::West,
    };
    let events = step(&mut world, &data);
    assert_eq!((world.position.x, world.position.y), (16, 6));
    assert!(!in_sight(&events, 16, 5));
    assert_eq!(
        query::automap(&world, meadow, omnis_core::Level::GROUND).unwrap()[&(16, 5)].layers,
        layer::TERRAIN | layer::STRUCTURE
    );
}

#[test]
fn doors_block_until_opened_and_pillars_always() {
    let data = data();
    let mut world = world(&data);
    let dungeon = data.registry.maps.get("test:map:dungeon").unwrap();
    world.position = Position {
        map: dungeon,
        level: omnis_core::Level::GROUND,
        x: 5,
        y: 3,
        facing: Facing::East,
    };
    let view = query::viewport(&world, &data).unwrap();
    assert_eq!(
        view.tiles[0].front,
        query::EdgeView::Door {
            open: false,
            damage: 0,
            broken: false,
            collapsed: false,
        }
    );
    assert!(
        view.tiles.iter().all(|t| t.depth == 0),
        "a closed door ends the cone"
    );

    assert_eq!(
        without_visible(step(&mut world, &data)),
        [Event::Blocked {
            reason: BlockReason::ClosedDoor
        }]
    );
    let events = without_visible(interact(&mut world, &data));
    assert_eq!(
        events,
        [
            Event::Door {
                map: "test:map:dungeon".to_owned(),
                level: omnis_core::Level::GROUND,
                x: 5,
                y: 3,
                facing: Facing::East,
                open: true
            },
            Event::TimeAdvanced {
                holder: "party:0".to_owned(),
                minutes: 1,
                day_rolled: false
            }
        ]
    );
    let view = query::viewport(&world, &data).unwrap();
    assert!(
        view.tiles.len() > 1,
        "an open door lets the cone through: {}",
        view.tiles.len()
    );
    assert_eq!(
        view.tiles[0].front,
        query::EdgeView::Door {
            open: true,
            damage: 0,
            broken: false,
            collapsed: false,
        }
    );
    step(&mut world, &data);
    assert_eq!((world.position.x, world.position.y), (6, 3));

    // From the other side the same door is open, and interacting closes it.
    turn(&mut world, &data, Rotation::Around);
    assert_eq!(
        query::viewport(&world, &data).unwrap().tiles[0].front,
        query::EdgeView::Door {
            open: true,
            damage: 0,
            broken: false,
            collapsed: false,
        }
    );
    let events = without_visible(interact(&mut world, &data));
    assert_eq!(
        events[0],
        Event::Door {
            map: "test:map:dungeon".to_owned(),
            level: omnis_core::Level::GROUND,
            x: 6,
            y: 3,
            facing: Facing::West,
            open: false
        }
    );
    assert_eq!(
        without_visible(step(&mut world, &data)),
        [Event::Blocked {
            reason: BlockReason::ClosedDoor
        }]
    );
}

#[test]
fn sealed_walls_pillars_and_empty_edges() {
    let data = data();
    let mut world = world(&data);
    let dungeon = data.registry.maps.get("test:map:dungeon").unwrap();
    // A sealed room wall and a pillar.
    world.position = Position {
        map: dungeon,
        level: omnis_core::Level::GROUND,
        x: 11,
        y: 3,
        facing: Facing::East,
    };
    assert_eq!(
        without_visible(step(&mut world, &data)),
        [Event::Blocked {
            reason: BlockReason::Wall
        }]
    );
    world.position = Position {
        map: dungeon,
        level: omnis_core::Level::GROUND,
        x: 2,
        y: 3,
        facing: Facing::East,
    };
    assert_eq!(
        without_visible(step(&mut world, &data)),
        [Event::Blocked {
            reason: BlockReason::Impassable
        }]
    );
    let view = query::viewport(&world, &data).unwrap();
    let at = |x: u16, y: u16| view.tiles.iter().any(|t| (t.x, t.y) == (x, y));
    assert!(at(3, 3), "the pillar is seen");
    assert!(!at(4, 3), "but not through");
    assert!(
        at(3, 2) && at(3, 4),
        "the diagonals beside a pillar are seen round the corner"
    );
    assert!(at(5, 0), "and the far corner past them");
    assert!(
        !at(5, 5),
        "the other far corner lies squarely behind the pillar"
    );
    assert!(
        view.tiles.len() >= 10,
        "a lit room is mostly visible: {}",
        view.tiles.len()
    );

    // Interacting with a plain wall says so.
    world.position = Position {
        map: dungeon,
        level: omnis_core::Level::GROUND,
        x: 2,
        y: 2,
        facing: Facing::West,
    };
    turn(&mut world, &data, Rotation::Around);
    assert_eq!(
        without_visible(interact(&mut world, &data)),
        [Event::Message {
            key: MessageKey::NothingHere
        }]
    );
    assert_eq!(
        MessageKey::NothingHere.text_key(),
        "sim:message:nothing_here"
    );
}

#[test]
fn a_day_rolls_after_1440_minutes() {
    let data = data();
    let mut world = world(&data);
    world.clocks.get_mut(&PARTY).unwrap().elapsed = 1439;
    world.party_time.date = 1439;
    let events = step(&mut world, &data);
    assert!(
        matches!(
            events[1],
            Event::TimeAdvanced {
                minutes: 1,
                day_rolled: true,
                ..
            }
        ),
        "{events:?}"
    );
}

#[test]
fn the_log_is_bounded_and_not_saved() {
    let data = data();
    let mut world = world(&data);
    for _ in 0..(omnis_sim::LOG_CAPACITY + 10) {
        turn(&mut world, &data, Rotation::Left);
    }
    assert_eq!(
        world.log.len(),
        omnis_sim::LOG_CAPACITY,
        "one Visible per turn, capped"
    );
    let text = world.to_ron().unwrap();
    assert!(!text.contains("log"), "the log is not part of the save");
}

/// The entrances and exits enhancement (W1, 2026-11-01): the loader refuses a portal whose
/// landing the party cannot stand on; should one reach the engine, the step onto the portal's
/// tile is a plain step, with no second `Moved`.
#[test]
fn a_portal_whose_landing_cannot_be_stood_on_is_a_plain_tile() {
    let mut data = data();
    let meadow = data.registry.maps.get("test:map:meadow").unwrap();
    let stairs = data.maps.get_mut(&meadow).unwrap();
    let down = stairs
        .portals
        .iter_mut()
        .find(|p| (p.x, p.y) == (16, 5))
        .expect("the stairs down");
    // (3, 3) of the dungeon is rock; before the rule the landing was only asked for ground.
    (down.to_x, down.to_y) = (3, 3);
    let mut world = world(&data);
    for _ in 0..10 {
        step(&mut world, &data);
    }
    let events = without_visible(step(&mut world, &data));
    let moves = events
        .iter()
        .filter(|e| matches!(e, Event::Moved { .. }))
        .count();
    assert_eq!(moves, 1, "{events:?}");
    assert_eq!(
        (world.position.map, world.position.x, world.position.y),
        (meadow, 16, 5)
    );
}

/// The entrances and exits enhancement, step 2 (W1, 2026-11-01, links): a portal nothing links
/// to is unlinked, saved yet inert: the loader resolves it to nothing, so the engine sees a
/// plain tile and a step onto it is one `Moved`.
#[test]
fn an_unlinked_portal_is_a_plain_tile() {
    use omnis_core::Level;
    use omnis_sim::omnis_data::MapData;
    let mut data = data();
    let meadow = data.registry.maps.get("test:map:meadow").unwrap();
    let mut def = data.maps[&meadow].def.clone();
    // The cell ahead of the meadow's start, where the test world begins facing north.
    let (sx, sy, facing) = def.start;
    let (x, y) = facing.ahead_of((sx, sy)).expect("inside the map");
    let mut spare = def.portals[0].clone();
    (spare.id, spare.link, spare.x, spare.y) = ("spare".to_owned(), None, x, y);
    let before = def.portals.len();
    def.portals.push(spare);
    let file = std::path::Path::new("data/maps/meadow.ron");
    let resolved = MapData::resolve(&def, file, &data).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(
        resolved.portal_at(Level::GROUND, x, y).is_none(),
        "unlinked: not among the resolved portals"
    );
    assert_eq!(
        resolved.def.portals.len(),
        before + 1,
        "yet saved in the file"
    );
    data.maps.insert(meadow, resolved);
    let mut world = world(&data);
    let events = without_visible(step(&mut world, &data));
    let moves = events
        .iter()
        .filter(|e| matches!(e, Event::Moved { .. }))
        .count();
    assert_eq!(moves, 1, "{events:?}");
    assert_eq!(
        (world.position.map, world.position.x, world.position.y),
        (meadow, x, y)
    );
}
