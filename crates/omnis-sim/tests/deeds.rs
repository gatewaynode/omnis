//! Deeds: who changed what, raised by the writer of each change beside its event (actions on
//! the bus, step B2; `tasks/plans/actions-on-the-bus.md`). The events are for a client; the
//! deeds are the short list a mediator checks and the bus carries.

use crate::objects::{in_yard, objects, yard};
use omnis_core::{Direction, Facing, Level, Rotation};
use omnis_data::Verb;
use omnis_sim::{Act, Actor, Command, Deed, DevCommand, Event, Rejection, Settings, World};
use omnis_sim::{apply, enact};

fn deeds(world: &mut World, data: &omnis_data::Data, command: Command) -> Vec<Deed> {
    enact(world, data, command).expect("done").deeds
}

fn dev(data: &omnis_data::Data) -> World {
    let mut world = in_yard(data, 0, 1, 1, Facing::North);
    world.settings = Settings {
        devtools: true,
        ..Settings::default()
    };
    world
}

#[test]
fn a_command_s_events_are_the_same_with_its_deeds_or_without() {
    let data = objects();
    let mut one = in_yard(&data, 0, 6, 3, Facing::South);
    let mut two = one.clone();
    for command in [
        Command::Door,
        Command::Step(Direction::Forward),
        Command::Turn(Rotation::Left),
    ] {
        let told = enact(&mut one, &data, command.clone()).expect("done");
        assert_eq!(told.events, apply(&mut two, &data, command).expect("done"));
    }
    assert_eq!(one, two);
}

#[test]
fn a_door_opened_and_a_cell_entered_are_the_party_s_deeds() {
    let data = objects();
    let mut world = in_yard(&data, 0, 6, 3, Facing::South);
    let door = |open| Deed {
        actor: Actor::Party,
        act: Act::Door {
            map: yard(&data),
            level: Level(0),
            x: 6,
            y: 3,
            facing: Facing::South,
            open,
        },
    };
    assert_eq!(deeds(&mut world, &data, Command::Door), [door(true)]);
    assert_eq!(
        deeds(&mut world, &data, Command::Step(Direction::Forward)),
        [Deed {
            actor: Actor::Party,
            act: Act::Enter {
                map: yard(&data),
                level: Level(0),
                x: 6,
                y: 4,
            },
        }]
    );
    // Back, and shut behind: each its own deed, named by the edge the party faced.
    let back = deeds(&mut world, &data, Command::Step(Direction::Back));
    assert!(
        matches!(
            back[..],
            [Deed {
                act: Act::Enter { x: 6, y: 3, .. },
                ..
            }]
        ),
        "{back:?}"
    );
    assert_eq!(deeds(&mut world, &data, Command::Door), [door(false)]);
}

#[test]
fn a_turn_and_a_step_that_is_blocked_are_no_deeds() {
    let data = objects();
    let mut world = in_yard(&data, 0, 6, 3, Facing::South);
    assert_eq!(deeds(&mut world, &data, Command::Turn(Rotation::Left)), []);
    world.position.facing = Facing::South;
    let told = enact(&mut world, &data, Command::Step(Direction::Forward)).expect("a turn taken");
    assert!(
        told.events
            .iter()
            .any(|e| matches!(e, Event::Blocked { .. })),
        "the door is shut: {:?}",
        told.events
    );
    assert_eq!(told.deeds, []);
}

#[test]
fn a_flag_an_object_set_is_a_deed_with_what_it_was_and_is() {
    let data = objects();
    let mut world = in_yard(&data, 0, 0, 1, Facing::North);
    world.known.notice(yard(&data), "lever_1");
    let pull = Command::Act {
        object: "lever_1".into(),
        verb: Verb::Pull,
        option: 0,
    };
    let flag = data.registry.flags.get("objects:flag:lever").unwrap();
    let flags: Vec<Deed> = deeds(&mut world, &data, pull)
        .into_iter()
        .filter(|d| matches!(d.act, Act::Flag { .. }))
        .collect();
    assert_eq!(
        flags,
        [Deed {
            actor: Actor::Party,
            act: Act::Flag {
                flag,
                from: 0,
                to: 1
            },
        }]
    );
}

#[test]
fn a_dev_edit_is_a_deed_by_dev_and_an_edit_that_changes_nothing_is_none() {
    let data = objects();
    let mut world = dev(&data);
    let had = i64::from(world.party.gold);
    let gold = |gold| Command::Dev(DevCommand::SetGold { gold });
    let by = |by| Deed {
        actor: Actor::Dev,
        act: Act::Gold { by },
    };
    assert_eq!(deeds(&mut world, &data, gold(5000)), [by(5000 - had)]);
    assert_eq!(deeds(&mut world, &data, gold(5000)), []);
    assert_eq!(deeds(&mut world, &data, gold(1200)), [by(-3800)]);
    let teleport = Command::Dev(DevCommand::Teleport {
        map: "objects:map:yard".into(),
        level: Level(0),
        x: 2,
        y: 2,
        facing: Facing::East,
    });
    assert_eq!(
        deeds(&mut world, &data, teleport),
        [Deed {
            actor: Actor::Dev,
            act: Act::Enter {
                map: yard(&data),
                level: Level(0),
                x: 2,
                y: 2,
            },
        }]
    );
}

#[test]
fn a_refused_command_has_no_deeds_and_changes_nothing() {
    let data = objects();
    let mut world = in_yard(&data, 0, 1, 1, Facing::North);
    let before = world.clone();
    // No devtools: the edit is refused before anything is raised.
    assert_eq!(
        enact(
            &mut world,
            &data,
            Command::Dev(DevCommand::SetGold { gold: 1 })
        ),
        Err(Rejection::DevOnly)
    );
    assert_eq!(world, before);
}
