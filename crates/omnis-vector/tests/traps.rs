//! Traps as objects on the screen (step 8, A5): a found trap offers its disarm with its check
//! and minutes, a nested one among the buttons of the thing it is in, and a try's outcome is
//! told in the trap's own words. On the engine's fixtures (the yard's chest with a needle in
//! its lock, the hooks fixture's snare).

use crate::common;

use common::{ctx, hooked_data, objects_data, place, town_session};
use omnis_sim::omnis_core::Facing;
use omnis_sim::omnis_data::{Data, Verb};
use omnis_sim::{Command, Event};
use omnis_vector::rolllog::Names;
use omnis_vector::screen::{self, ControlId, Effect, Forms, Payload, Screen, ScreenId};
use omnis_vector::shell::text;
use omnis_vector::sim::SimWorld;

fn stood(data: &Data, map: &str, x: u16, y: u16) -> SimWorld {
    let (mut world, _) = town_session(data);
    let map = common::map(data, map);
    place(&mut world, map, x, y, Facing::West);
    world
}

fn shown(data: &Data, world: &SimWorld) -> Screen {
    let views = common::views(world, data);
    screen::content(
        ScreenId::Verbs,
        &ctx(data, world, &views),
        &Forms::default(),
    )
}

/// Every row's words: spans, then controls (a dim one with its reason), then the text after.
fn lines(screen: &Screen) -> Vec<String> {
    let row = |r: &screen::Row| {
        let mut words: Vec<String> = r.spans.iter().map(|s| s.text.clone()).collect();
        words.extend(r.controls.iter().map(|c| match &c.why_not {
            Some(why) => format!("[{}: {why}]", c.label),
            None => format!("[{}]", c.label),
        }));
        words.extend(r.after.iter().map(|s| s.text.clone()));
        words.join("  ")
    };
    screen.panels[0].rows.iter().map(row).collect()
}

/// The needle in the chest's lock has no heading of its own: unfound it is not shown, and
/// found its disarm stands among the chest's buttons, named for it, and sends the needle's
/// own command.
#[test]
fn a_found_needle_s_disarm_stands_among_its_chest_s_buttons() {
    let data = objects_data();
    let mut world = stood(&data, "objects:map:yard", 1, 4);
    let before = lines(&shown(&data, &world));
    assert!(before.contains(&"Chest  closed".to_owned()), "{before:?}");
    assert!(before.iter().all(|l| !l.contains("needle")), "{before:?}");
    let yard = world.position.map;
    world.known.notice(yard, "needle_1");
    world.known.notice(yard, "plate_1");
    let screen = shown(&data, &world);
    let after = lines(&screen);
    let chest = after
        .iter()
        .position(|l| l == "Chest  closed")
        .expect("the chest");
    // The chest's two ways to open it, then the needle's disarm (the party carries tools).
    assert_eq!(
        after[chest + 3],
        "[Disarm: Lock needle]  Sleight of Hand DC 13 (best: Pip +5)  5 min",
        "{after:?}"
    );
    assert!(
        after.iter().all(|l| !l.starts_with("Lock needle")),
        "the needle has no heading: {after:?}"
    );
    // The plate, a trap standing in the cell by itself, keeps its own heading.
    assert!(
        after.contains(&"Floor plate  armed".to_owned()),
        "{after:?}"
    );
    // The button sends the needle's own command.
    let button = screen
        .controls()
        .find(|c| c.label == "Disarm: Lock needle")
        .expect("the needle's button");
    assert_eq!(button.why_not, None);
    let views = common::views(&world, &data);
    let pressed = screen::apply(
        ScreenId::Verbs,
        &ctx(&data, &world, &views),
        &mut Forms::default(),
        button.id,
        &Payload::Press,
        0,
    );
    let needle = Command::Act {
        object: "needle_1".into(),
        verb: Verb::Disarm,
        option: 0,
    };
    assert!(matches!(
        pressed,
        Ok(Effect::Command { command, close: false }) if command == needle
    ));
    assert!(screen.controls().any(|c| c.id == ControlId::Close));
}

/// A snare in plain sight offers its disarm under its own name, and a try's lines are the
/// roll, then the trap's words.
#[test]
fn a_snare_s_disarm_is_offered_and_its_outcome_told() {
    let data = hooked_data();
    let world = stood(&data, "hooked:map:traps", 5, 0);
    let rows = lines(&shown(&data, &world));
    let snare = rows
        .iter()
        .position(|l| l == "Snare  armed")
        .expect("the snare");
    assert_eq!(
        rows[snare + 1],
        "[Disarm]  Sleight of Hand DC 12 (best: Pip +5)  7 min"
    );
    let mut names = Names::default();
    names.locate(world.position.map);
    let failed = Event::ObjectUsed {
        object: "snare_1".into(),
        verb: Verb::Disarm,
        success: false,
    };
    let said = text::describe(&failed, &names, &data);
    assert_eq!(said.as_deref(), Some("Snare: Disarm failed"));
}

/// A disarm is asked for by name (owner, 2026-12-08): at a snare alone in reach the square
/// offers "Disarm...", which opens the verbs with the roll and the minutes; neither Interact
/// nor a click on the snare tries it.
#[test]
fn a_disarm_is_never_the_default_and_is_offered_by_name() {
    use omnis_vector::aim::Aim;
    use omnis_vector::screen::actions::{Does, act_on, available, default_action};
    let data = hooked_data();
    let world = stood(&data, "hooked:map:traps", 5, 0);
    let offers: Vec<(String, Does)> = available(&world, &data)
        .into_iter()
        .map(|o| (o.label, o.does))
        .collect();
    assert_eq!(
        offers,
        [
            ("Disarm...".to_owned(), Does::Choose),
            ("Search here".to_owned(), Does::Command(Command::Search)),
            (
                "Detect traps (10 min)".to_owned(),
                Does::Command(Command::DetectTraps)
            ),
        ]
    );
    assert_eq!(default_action(&world, &data), Some(Does::Choose));
    let views = common::views(&world, &data);
    // The snare lies in the faced cell, west of the party's.
    let aim = Aim::Object {
        object: "snare_1".to_owned(),
        at: (4, 0),
    };
    assert_eq!(act_on(&aim, &views.objects), Some(Does::Choose));
}

/// The tool form of a disarm on the screen (step 8, D4): the button says the ability and the
/// tool, and names the rogue with the proficiency the tools give; the roll's line says the
/// same check.
#[test]
fn a_latch_s_disarm_names_the_tool_and_the_proficient_hand() {
    let data = hooked_data();
    let world = stood(&data, "hooked:map:tumblers", 2, 0);
    let rows = lines(&shown(&data, &world));
    let latch = rows
        .iter()
        .position(|l| l == "Latch  armed")
        .expect("the latch");
    assert_eq!(
        rows[latch + 1],
        "[Disarm]  Dexterity (Thieves' tools) DC 12 (best: Pip +5)  5 min"
    );
    let mut world = world;
    let told = world
        .apply(
            &data,
            Command::Act {
                object: "latch_1".into(),
                verb: Verb::Disarm,
                option: 0,
            },
        )
        .expect("a try");
    let mut names = Names::default();
    names.locate(world.position.map);
    let check = told.iter().find(|e| matches!(e, Event::Check { .. }));
    let said = text::describe(check.expect("the roll"), &names, &data).expect("a line");
    assert!(
        said.contains("Dexterity (Thieves' tools)"),
        "the roll's line: {said}"
    );
}
