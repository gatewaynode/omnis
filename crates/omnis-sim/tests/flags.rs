//! A flag has one writer and tells of its change (actions on the bus, step B1;
//! `tasks/plans/actions-on-the-bus.md`). Before 2026-11-28 an object's effect and the dev
//! command each wrote `World.flags` themselves and neither raised an event: only the journal's
//! diff knew.

use crate::ledger::apply;
use crate::objects::{in_yard, objects};
use omnis_core::Facing;
use omnis_data::Verb;
use omnis_sim::{Command, DevCommand, Event, Settings, World};

const LEVER: &str = "objects:flag:lever";

fn changed(events: &[Event]) -> Vec<(String, i64, i64)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::FlagChanged { flag, from, to } => Some((flag.clone(), *from, *to)),
            _ => None,
        })
        .collect()
}

fn set(flag: &str, value: i64) -> Command {
    Command::Dev(DevCommand::SetFlag {
        flag: flag.into(),
        value,
    })
}

#[test]
fn an_object_s_effect_tells_of_the_flag_it_set() {
    let data = objects();
    let mut world = in_yard(&data, 0, 0, 1, Facing::North);
    world.known.notice(
        data.registry.maps.get("objects:map:yard").unwrap(),
        "lever_1",
    );
    let pull = Command::Act {
        object: "lever_1".into(),
        verb: Verb::Pull,
        option: 0,
    };
    let events = apply(&mut world, &data, pull).expect("the lever is in reach");
    assert_eq!(changed(&events), [(LEVER.to_owned(), 0, 1)]);
    // After the state it follows in the kind's list of effects, before its message.
    let at = |wanted: fn(&Event) -> bool| events.iter().position(wanted).expect("there");
    let state = at(|e| matches!(e, Event::ObjectState { .. }));
    let flag = at(|e| matches!(e, Event::FlagChanged { .. }));
    let message = at(|e| matches!(e, Event::ObjectMessage { .. }));
    assert!(state < flag && flag < message, "{events:?}");
}

#[test]
fn the_dev_command_tells_of_it_and_a_value_already_held_is_no_change() {
    let data = objects();
    let mut world = World::new(
        &data,
        7,
        Settings {
            devtools: true,
            ..Settings::default()
        },
    )
    .unwrap();
    let flag = data.registry.flags.get(LEVER).unwrap();
    assert_eq!(
        changed(&apply(&mut world, &data, set(LEVER, 3)).unwrap()),
        [(LEVER.to_owned(), 0, 3)]
    );
    assert_eq!(world.flags.get(&flag), Some(&3));
    assert_eq!(
        changed(&apply(&mut world, &data, set(LEVER, 3)).unwrap()),
        []
    );
    assert_eq!(
        changed(&apply(&mut world, &data, set(LEVER, -2)).unwrap()),
        [(LEVER.to_owned(), 3, -2)]
    );
    assert_eq!(world.flags.get(&flag), Some(&-2));
}

/// A flag never set reads as 0, so setting it to 0 changes nothing: no event, and no entry in
/// the world that a save or a journal would then carry for a change that did not happen.
#[test]
fn setting_an_unset_flag_to_nought_changes_nothing() {
    let data = objects();
    let mut world = World::new(
        &data,
        7,
        Settings {
            devtools: true,
            ..Settings::default()
        },
    )
    .unwrap();
    let before = world.flags.clone();
    assert_eq!(
        changed(&apply(&mut world, &data, set(LEVER, 0)).unwrap()),
        []
    );
    assert_eq!(world.flags, before);
    assert!(world.journal.is_empty(), "nothing to journal");
}
