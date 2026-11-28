//! Items on the ground and in containers on the yard fixture (M8.5 step 2a, item 11): Drop,
//! PickUp, TakeOut and PutIn, the piles and contents the save keeps, and every refusal.

use crate::ledger::apply;
use crate::objects::{in_yard, objects, yard};
use omnis_core::{CharacterId, Facing, ItemId, Level};
use omnis_data::Data;
use omnis_data::placement::Pile;
use omnis_sim::event::ItemPlace;
use omnis_sim::ground::pile_at;
use omnis_sim::objects::{ObjectState, Refusal};
use omnis_sim::{Command, Event, ItemCommand, Rejection, World};

pub const DAGGER: &str = "base:item:dagger";
pub const ARROWS: &str = "base:item:arrows";

pub fn item(data: &Data, id: &str) -> ItemId {
    data.registry.items.get(id).expect(id)
}

/// A party of one at `(x, y)` facing `facing`, carrying `n` daggers.
pub fn armed(data: &Data, x: u16, y: u16, facing: Facing, n: u16) -> World {
    let mut world = in_yard(data, 0, x, y, facing);
    let dagger = item(data, DAGGER);
    let kit = &mut world.party.members[0].equipment;
    kit.retain(|(i, _)| *i != dagger);
    kit.push((dagger, n));
    world
}

fn carried(world: &World, data: &Data, id: &str) -> u16 {
    let id = item(data, id);
    world.party.members[0]
        .equipment
        .iter()
        .filter(|(i, _)| *i == id)
        .map(|(_, n)| *n)
        .sum()
}

pub fn pile(world: &World, data: &Data, x: u16, y: u16) -> Option<Pile> {
    pile_at(world, data, yard(data), (Level(0), x, y)).cloned()
}

pub fn saved_ground(world: &World, data: &Data) -> usize {
    world.maps.get(&yard(data)).map_or(0, |s| s.ground.len())
}

fn drop(member: CharacterId, id: &str, count: u16) -> Command {
    Command::Item(ItemCommand::Drop {
        member,
        item: id.into(),
        count,
    })
}

fn pick_up(member: CharacterId, id: &str, count: u16) -> Command {
    Command::Item(ItemCommand::PickUp {
        member,
        item: id.into(),
        count,
    })
}

fn take_out(member: CharacterId, object: &str, id: &str, count: u16) -> Command {
    Command::Item(ItemCommand::TakeOut {
        member,
        object: object.into(),
        item: id.into(),
        count,
    })
}

fn put_in(member: CharacterId, object: &str, id: &str, count: u16) -> Command {
    Command::Item(ItemCommand::PutIn {
        member,
        object: object.into(),
        item: id.into(),
        count,
    })
}

fn moved(events: &[Event]) -> Option<(ItemPlace, ItemPlace)> {
    events.iter().find_map(|e| match e {
        Event::ItemMoved { from, to, .. } => Some((from.clone(), to.clone())),
        _ => None,
    })
}

/// Apply a command that must be refused, and check the world did not change.
pub fn refused(world: &mut World, data: &Data, command: Command) -> Rejection {
    let before = world.clone();
    let rejection = apply(world, data, command).expect_err("refused");
    assert_eq!(*world, before, "a refusal changes nothing");
    rejection
}

/// The world read back from its save is the same, but for the log and the journal a save does
/// not keep.
pub fn round_trip(world: &World, data: &Data) {
    let text = world.to_ron().expect("writes");
    let mut back = World::from_ron(&text, data, false).expect("reads");
    back.log.clone_from(&world.log);
    back.journal.clone_from(&world.journal);
    assert_eq!(back, *world);
}

fn set(world: &mut World, data: &Data, id: &str, state: ObjectState) {
    world.map_state(yard(data)).objects.insert(id.into(), state);
}

pub fn open_chest(world: &mut World, data: &Data) {
    let open = ObjectState {
        state: Some("open".into()),
        ..ObjectState::default()
    };
    set(world, data, "chest_1", open);
}

/// `n` kinds of item no pack defines, one of each: they only fill room.
fn others(n: u32) -> Vec<(ItemId, u16)> {
    (0..n).map(|i| (ItemId(100_000 + i), 1)).collect()
}

#[test]
fn a_drop_lies_ahead_stacks_and_survives_a_save() {
    let data = objects();
    let mut world = armed(&data, 0, 1, Facing::East, 2);
    let m = world.party.members[0].id;
    let dagger = item(&data, DAGGER);
    let member = world.party.members[0].id;
    let events = apply(&mut world, &data, drop(m, DAGGER, 1)).expect("carried");
    assert_eq!(
        moved(&events),
        Some((ItemPlace::Member(member), ItemPlace::Ground))
    );
    assert_eq!(carried(&world, &data, DAGGER), 1);
    let laid = Pile {
        pos: (2, 0),
        items: vec![(dagger, 1)],
    };
    assert_eq!(pile(&world, &data, 0, 1), Some(laid));
    world.position.facing = Facing::South;
    apply(&mut world, &data, drop(m, DAGGER, 1)).expect("the other one");
    assert_eq!(
        pile(&world, &data, 0, 1),
        Some(Pile {
            pos: (2, 0),
            items: vec![(dagger, 2)],
        }),
        "a pile already there takes it where it lies"
    );
    round_trip(&world, &data);
}

#[test]
fn dropping_the_last_worn_one_takes_it_off() {
    let data = objects();
    let mut world = armed(&data, 0, 1, Facing::East, 1);
    let m = world.party.members[0].id;
    let member = world.party.members[0].id;
    let wield = Command::Item(ItemCommand::Equip {
        member,
        item: DAGGER.into(),
    });
    apply(&mut world, &data, wield).expect("a dagger in hand");
    let events = apply(&mut world, &data, drop(m, DAGGER, 1)).expect("carried");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Unequipped { member: m, .. } if *m == member))
    );
    assert!(
        !world.party.members[0]
            .equipped
            .values()
            .any(|i| *i == item(&data, DAGGER))
    );
}

#[test]
fn the_placed_pile_is_picked_up_and_put_back_as_it_was() {
    let data = objects();
    let mut world = armed(&data, 2, 2, Facing::North, 0);
    let m = world.party.members[0].id;
    let member = world.party.members[0].id;
    let events = apply(&mut world, &data, pick_up(m, ARROWS, 4)).expect("ten lie here");
    assert_eq!(
        moved(&events),
        Some((ItemPlace::Ground, ItemPlace::Member(member)))
    );
    assert_eq!(carried(&world, &data, ARROWS), 4);
    let arrows = item(&data, ARROWS);
    assert_eq!(
        pile(&world, &data, 2, 2).map(|p| p.items),
        Some(vec![(arrows, 6)])
    );
    apply(&mut world, &data, drop(m, ARROWS, 4)).expect("back");
    assert_eq!(
        saved_ground(&world, &data),
        0,
        "the pile is the map's again, so the save keeps nothing"
    );
    apply(&mut world, &data, pick_up(m, ARROWS, 10)).expect("all of them");
    assert_eq!(pile(&world, &data, 2, 2), None);
    assert_eq!(
        saved_ground(&world, &data),
        1,
        "an emptied placed pile is remembered"
    );
    apply(&mut world, &data, drop(m, ARROWS, 1)).expect("one back");
    assert_eq!(
        pile(&world, &data, 2, 2),
        Some(Pile {
            pos: (0, -2),
            items: vec![(arrows, 1)],
        }),
        "a new pile, ahead of the party"
    );
}

#[test]
fn picking_up_what_is_not_there_is_refused() {
    let data = objects();
    let mut world = armed(&data, 2, 2, Facing::North, 0);
    let m = world.party.members[0].id;
    let refusals = [
        (pick_up(m, ARROWS, 0), Rejection::ZeroCount),
        (
            pick_up(m, ARROWS, 11),
            Rejection::NotEnough {
                item: ARROWS.into(),
                have: 10,
            },
        ),
        (
            pick_up(m, DAGGER, 1),
            Rejection::NotOnGround {
                item: DAGGER.into(),
            },
        ),
        (
            drop(m, DAGGER, 1),
            Rejection::UnknownItem {
                item: DAGGER.into(),
            },
        ),
    ];
    for (command, rejection) in refusals {
        assert_eq!(refused(&mut world, &data, command), rejection);
    }
    world.position.x = 1;
    assert_eq!(
        refused(&mut world, &data, pick_up(m, ARROWS, 1)),
        Rejection::NotOnGround {
            item: ARROWS.into()
        },
        "the pile is in the next cell"
    );
}

#[test]
fn a_full_pile_takes_more_of_what_it_holds_but_no_new_kind() {
    let data = objects();
    let mut world = armed(&data, 0, 1, Facing::East, 2);
    let m = world.party.members[0].id;
    world.party.members[0]
        .equipment
        .push((item(&data, ARROWS), 1));
    let pile = Pile {
        pos: (0, 0),
        items: others(31),
    };
    world
        .map_state(yard(&data))
        .ground
        .insert((Level(0), 0, 1), pile);
    apply(&mut world, &data, drop(m, DAGGER, 1)).expect("the 32nd kind");
    assert_eq!(
        refused(&mut world, &data, drop(m, ARROWS, 1)),
        Rejection::PileFull
    );
    apply(&mut world, &data, drop(m, DAGGER, 1)).expect("a kind it holds");
}

#[test]
fn the_chest_gives_up_its_dagger_only_when_open_and_takes_it_back() {
    let data = objects();
    let mut world = armed(&data, 5, 3, Facing::West, 0);
    let m = world.party.members[0].id;
    let member = world.party.members[0].id;
    assert_eq!(
        refused(&mut world, &data, take_out(m, "chest_1", DAGGER, 1)),
        Rejection::VerbRefused {
            reason: Refusal::Closed
        }
    );
    open_chest(&mut world, &data);
    let events = apply(&mut world, &data, take_out(m, "chest_1", DAGGER, 1)).expect("open now");
    assert_eq!(
        moved(&events),
        Some((
            ItemPlace::Object("chest_1".into()),
            ItemPlace::Member(member)
        ))
    );
    assert_eq!(carried(&world, &data, DAGGER), 1);
    let state = |world: &World| {
        world
            .maps
            .get(&yard(&data))
            .and_then(|s| s.objects.get("chest_1"))
            .cloned()
    };
    assert_eq!(state(&world).and_then(|s| s.contents), Some(vec![]));
    round_trip(&world, &data);
    let events = apply(&mut world, &data, put_in(m, "chest_1", DAGGER, 1)).expect("back in");
    assert_eq!(
        moved(&events),
        Some((
            ItemPlace::Member(member),
            ItemPlace::Object("chest_1".into())
        ))
    );
    assert_eq!(
        state(&world).and_then(|s| s.contents),
        None,
        "as placed, so only its state is kept"
    );
}

#[test]
fn container_refusals() {
    let data = objects();
    let mut world = armed(&data, 5, 3, Facing::West, 1);
    let m = world.party.members[0].id;
    open_chest(&mut world, &data);
    assert_eq!(
        refused(&mut world, &data, take_out(m, "chest_1", ARROWS, 1)),
        Rejection::NotInObject {
            item: ARROWS.into()
        }
    );
    assert_eq!(
        refused(&mut world, &data, take_out(m, "chest_1", DAGGER, 2)),
        Rejection::NotEnough {
            item: DAGGER.into(),
            have: 1
        }
    );
    assert_eq!(
        refused(&mut world, &data, take_out(m, "crate_1", DAGGER, 1)),
        Rejection::NoSuchObject {
            object: "crate_1".into()
        },
        "not in reach"
    );
    let full = ObjectState {
        state: Some("open".into()),
        contents: Some(others(8)),
        ..ObjectState::default()
    };
    set(&mut world, &data, "chest_1", full);
    assert_eq!(
        refused(&mut world, &data, put_in(m, "chest_1", DAGGER, 1)),
        Rejection::VerbRefused {
            reason: Refusal::Full
        }
    );
    let mut room = others(7);
    room.push((item(&data, DAGGER), 1));
    let seven = ObjectState {
        state: Some("open".into()),
        contents: Some(room),
        ..ObjectState::default()
    };
    set(&mut world, &data, "chest_1", seven);
    apply(&mut world, &data, put_in(m, "chest_1", DAGGER, 1)).expect("a kind it holds");

    let mut world = armed(&data, 0, 1, Facing::East, 1);

    let m = world.party.members[0].id;
    assert_eq!(
        refused(&mut world, &data, put_in(m, "crate_1", DAGGER, 1)),
        Rejection::VerbRefused {
            reason: Refusal::NotOffered
        },
        "a crate is no container"
    );
}

#[test]
fn a_member_who_cannot_act_moves_nothing_and_not_outside_exploring() {
    let data = objects();
    let mut world = armed(&data, 2, 2, Facing::North, 1);
    let m = world.party.members[0].id;
    world.party.members[0].hp = 0;
    assert!(matches!(
        refused(&mut world, &data, pick_up(m, ARROWS, 1)),
        Rejection::MemberDead { .. } | Rejection::MemberDown { .. }
    ));
    assert!(matches!(
        refused(&mut world, &data, drop(m, DAGGER, 1)),
        Rejection::MemberDead { .. } | Rejection::MemberDown { .. }
    ));
    let mut world = armed(&data, 2, 2, Facing::North, 1);
    let m = world.party.members[0].id;
    world.mode = omnis_sim::Mode::Town(omnis_sim::ServiceState {
        service: omnis_core::ServiceId(0),
        kind: omnis_data::ServiceKind::Inn,
    });
    for command in [
        pick_up(m, ARROWS, 1),
        drop(m, DAGGER, 1),
        take_out(m, "chest_1", DAGGER, 1),
        put_in(m, "chest_1", DAGGER, 1),
    ] {
        assert_eq!(refused(&mut world, &data, command), Rejection::WrongMode);
    }
}

/// What the objects view lists on the ground.
pub fn listed(world: &World, data: &Data) -> Vec<(String, u16)> {
    omnis_sim::objects_view(world, data)
        .ground
        .into_iter()
        .map(|i| (i.item, i.count))
        .collect()
}

/// A pile the party laid down on `(x, y)` of the yard.
fn laid(world: &mut World, data: &Data, x: u16, y: u16, id: &str, count: u16) {
    let pile = Pile {
        pos: (0, 0),
        items: vec![(item(data, id), count)],
    };
    world
        .map_state(yard(data))
        .ground
        .insert((Level(0), x, y), pile);
}

#[test]
fn a_pile_in_the_faced_cell_is_listed_and_taken_and_one_beside_is_not() {
    let data = objects();
    let mut world = armed(&data, 1, 2, Facing::East, 0);
    let m = world.party.members[0].id;
    assert_eq!(listed(&world, &data), [(ARROWS.to_owned(), 10)]);
    let events = apply(&mut world, &data, pick_up(m, ARROWS, 3)).expect("in reach");
    assert_eq!(
        events[0],
        Event::ItemMoved {
            item: ARROWS.into(),
            count: 3,
            from: ItemPlace::Ground,
            to: ItemPlace::Member(m),
        }
    );
    assert_eq!(carried(&world, &data, ARROWS), 3);
    assert_eq!(
        pile(&world, &data, 2, 2).expect("still there").items,
        [(item(&data, ARROWS), 7)]
    );
    assert_eq!(pile(&world, &data, 1, 2), None, "nothing under the party");
    round_trip(&world, &data);

    for away in [Facing::North, Facing::South, Facing::West] {
        world.position.facing = away;
        assert_eq!(listed(&world, &data), [], "facing {away:?}");
        assert_eq!(
            refused(&mut world, &data, pick_up(m, ARROWS, 1)),
            Rejection::NotOnGround {
                item: ARROWS.into()
            },
            "facing {away:?}"
        );
    }
}

#[test]
fn a_wall_or_a_shut_door_keeps_a_pile_out_of_reach() {
    let data = objects();
    // The hedge runs along the south of row 2.
    let mut world = armed(&data, 2, 3, Facing::North, 0);
    let m = world.party.members[0].id;
    assert_eq!(listed(&world, &data), []);
    assert_eq!(
        refused(&mut world, &data, pick_up(m, ARROWS, 1)),
        Rejection::NotOnGround {
            item: ARROWS.into()
        }
    );

    // The door on the north edge of (6, 4).
    let mut world = armed(&data, 6, 3, Facing::South, 0);
    laid(&mut world, &data, 6, 4, ARROWS, 4);
    assert_eq!(listed(&world, &data), [], "the door is shut");
    assert_eq!(
        refused(&mut world, &data, pick_up(m, ARROWS, 1)),
        Rejection::NotOnGround {
            item: ARROWS.into()
        }
    );
    let open = world
        .map_state(yard(&data))
        .toggle_door(Level(0), 6, 3, Facing::South);
    assert!(open);
    assert_eq!(listed(&world, &data), [(ARROWS.to_owned(), 4)]);
    apply(&mut world, &data, pick_up(m, ARROWS, 4)).expect("through the open door");
    assert_eq!(pile(&world, &data, 6, 4), None);
    assert_eq!(
        saved_ground(&world, &data),
        0,
        "an emptied laid pile is gone"
    );
}

#[test]
fn the_pile_underfoot_goes_first_and_the_faced_one_makes_up_the_rest() {
    let data = objects();
    let mut world = armed(&data, 1, 2, Facing::East, 0);
    let m = world.party.members[0].id;
    laid(&mut world, &data, 1, 2, DAGGER, 1);
    world
        .map_state(yard(&data))
        .ground
        .get_mut(&(Level(0), 1, 2))
        .unwrap()
        .items
        .push((item(&data, ARROWS), 2));
    assert_eq!(
        listed(&world, &data),
        [(DAGGER.to_owned(), 1), (ARROWS.to_owned(), 12)],
        "one line an item, the party's cell first"
    );
    assert_eq!(
        refused(&mut world, &data, pick_up(m, ARROWS, 13)),
        Rejection::NotEnough {
            item: ARROWS.into(),
            have: 12
        }
    );

    apply(&mut world, &data, pick_up(m, ARROWS, 1)).expect("one");
    let arrows = item(&data, ARROWS);
    let dagger = item(&data, DAGGER);
    assert_eq!(
        pile(&world, &data, 1, 2).unwrap().items,
        [(dagger, 1), (arrows, 1)],
        "from under the party"
    );
    assert_eq!(pile(&world, &data, 2, 2).unwrap().items, [(arrows, 10)]);

    let events = apply(&mut world, &data, pick_up(m, ARROWS, 5)).expect("across both");
    let moves: Vec<&Event> = events
        .iter()
        .filter(|e| matches!(e, Event::ItemMoved { .. }))
        .collect();
    assert_eq!(
        moves,
        [&Event::ItemMoved {
            item: ARROWS.into(),
            count: 5,
            from: ItemPlace::Ground,
            to: ItemPlace::Member(m),
        }],
        "one move, wherever it lay"
    );
    assert_eq!(pile(&world, &data, 1, 2).unwrap().items, [(dagger, 1)]);
    assert_eq!(pile(&world, &data, 2, 2).unwrap().items, [(arrows, 6)]);
    assert_eq!(carried(&world, &data, ARROWS), 6);
    round_trip(&world, &data);
}
