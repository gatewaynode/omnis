//! Detect traps on the screen (step 8, D2; owner, 2026-12-08): the square's actions offer it
//! after the search with its minutes, it is never what Interact does, and a look's lines say
//! who looked, what they rolled, and the trap found or that none was. From the Actions screen,
//! as the player reaches it, on the yard beside the chest (the plate's cell).

use crate::common;

use common::{ctx, objects_data, place, town_session};
use omnis_sim::omnis_core::Facing;
use omnis_sim::omnis_data::Data;
use omnis_sim::{Command, Event, Notice};
use omnis_vector::rolllog::Names;
use omnis_vector::screen::actions::{Does, available, default_action, runs_by_default};
use omnis_vector::screen::{self, Effect, Forms, Payload, ScreenId};
use omnis_vector::shell::text;
use omnis_vector::sim::SimWorld;

const LABEL: &str = "Detect traps (10 min)";

fn beside_the_chest(data: &Data) -> SimWorld {
    let (mut world, _) = town_session(data);
    place(
        &mut world,
        common::map(data, "objects:map:yard"),
        1,
        4,
        Facing::West,
    );
    world
}

#[test]
fn the_square_offers_a_look_for_traps_after_the_search_and_never_by_default() {
    let data = objects_data();
    let world = beside_the_chest(&data);
    let labels: Vec<String> = available(&world, &data)
        .into_iter()
        .map(|o| o.label)
        .collect();
    let search = labels
        .iter()
        .position(|l| l == "Search here")
        .expect("the search");
    assert_eq!(
        labels.get(search + 1).map(String::as_str),
        Some(LABEL),
        "{labels:?}"
    );
    assert!(!runs_by_default(&Does::Command(Command::DetectTraps)));
    assert_ne!(
        default_action(&world, &data),
        Some(Does::Command(Command::DetectTraps))
    );
    // The button on the Actions screen sends the command and closes the screen.
    let views = common::views(&world, &data);
    let c = ctx(&data, &world, &views);
    let actions = screen::content(ScreenId::Actions, &c, &Forms::default());
    let button = actions
        .controls()
        .find(|b| b.label == LABEL)
        .expect("the button");
    assert_eq!(button.why_not, None);
    let pressed = screen::apply(
        ScreenId::Actions,
        &c,
        &mut Forms::default(),
        button.id,
        &Payload::Press,
        0,
    );
    assert!(matches!(
        pressed,
        Ok(Effect::Command {
            command: Command::DetectTraps,
            close: true
        })
    ));
}

/// Look after look until both traps are found: each look says who looked and the roll, then
/// each trap it found by name, or that none was found, and never what a search says.
#[test]
fn a_look_s_lines_name_the_one_who_looked_the_roll_and_the_trap_or_none() {
    let data = objects_data();
    let mut world = beside_the_chest(&data);
    let (mut none, mut plate, mut needle) = (false, false, false);
    for _ in 0..80 {
        let events = world.apply(&data, Command::DetectTraps).expect("a look");
        let views = common::views(&world, &data);
        let mut names = Names::default();
        names.observe(&views.party);
        names.locate(views.position.map);
        let (who, total) = events
            .iter()
            .find_map(|e| match e {
                Event::TrapsSought { member, roll, .. } => {
                    Some((names.member(*member), roll.total))
                }
                _ => None,
            })
            .expect("the look");
        let said: Vec<String> = events
            .iter()
            .filter(|e| matches!(e, Event::TrapsSought { .. } | Event::Noticed { .. }))
            .filter_map(|e| text::describe(e, &names, &data))
            .collect();
        assert_eq!(
            said[0],
            format!("{who} looks for traps: Perception {total}")
        );
        let found: Vec<&str> = events
            .iter()
            .filter_map(|e| match e {
                Event::Noticed {
                    object,
                    how: Notice::Detect,
                    ..
                } => Some(object.as_str()),
                _ => None,
            })
            .collect();
        let after = text::searched(&events, &views, &data, None);
        // What earlier looks found is named again by each look after.
        let known = match (plate, needle) {
            (false, false) => None,
            (true, false) => Some("Known traps here: Floor plate (armed)"),
            (false, true) => Some("Known traps here: Lock needle (armed)"),
            (true, true) => Some("Known traps here: Floor plate (armed), Lock needle (armed)"),
        };
        let rest = match (known.is_some(), found.is_empty()) {
            (false, true) => Some("No traps found here"),
            (true, true) => Some("No other traps found"),
            (_, false) => None,
        };
        none |= known.is_none() && found.is_empty();
        if found.is_empty() {
            assert_eq!(said.len(), 1, "{said:?}");
        }
        let expected: Vec<&str> = known.into_iter().chain(rest).collect();
        assert_eq!(after, expected);
        if found.contains(&"plate_1") {
            plate = true;
            assert!(
                said.contains(&format!("{who} finds a trap: Floor plate")),
                "{said:?}"
            );
        }
        if found.contains(&"needle_1") {
            needle = true;
            assert!(
                said.contains(&format!("{who} finds a trap: Lock needle")),
                "{said:?}"
            );
        }
    }
    assert!(
        none && plate && needle,
        "none {none}, plate {plate}, needle {needle}"
    );
}

/// The owner's report (2026-12-08): at the row's first snare, in plain sight, a look for traps
/// said "No traps found here" though a search listed the snare. From the Actions screen at the
/// row's start: the look names the snare as a trap known here.
#[test]
fn a_look_names_a_trap_in_plain_sight() {
    let data = common::hooked_data();
    let (mut world, _) = town_session(&data);
    place(
        &mut world,
        common::map(&data, "hooked:map:traps"),
        5,
        0,
        Facing::West,
    );
    let views = common::views(&world, &data);
    let c = ctx(&data, &world, &views);
    let actions = screen::content(ScreenId::Actions, &c, &Forms::default());
    let button = actions
        .controls()
        .find(|b| b.label == LABEL)
        .expect("the button");
    let pressed = screen::apply(
        ScreenId::Actions,
        &c,
        &mut Forms::default(),
        button.id,
        &Payload::Press,
        0,
    );
    let Ok(Effect::Command { command, .. }) = pressed else {
        panic!("{pressed:?}");
    };
    let events = world.apply(&data, command).expect("a look");
    let views = common::views(&world, &data);
    assert_eq!(
        text::searched(&events, &views, &data, None),
        ["Known traps here: Snare (armed)", "No other traps found"]
    );
}
