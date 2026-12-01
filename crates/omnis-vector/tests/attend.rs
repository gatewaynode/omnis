//! The pointer goes to what a member noticed (owner, 2026-11-28; universal hooks, step 6;
//! `tasks/plans/noticing.md`): in the yard a find takes the drawn pointer from the mouse to the
//! thing, it stays on the thing as the view turns, and a nudge of the mouse or four seconds
//! bring it back. The travel's own rules are `omnis_vector::attend`'s unit tests.

use crate::aim::{SIZE, object, view, yard};
use crate::common::app::{click, right_click, top};
use crate::loot::hover;
use bevy::prelude::*;
use omnis_sim::omnis_core::Facing;
use omnis_sim::{Command, Notice};
use omnis_vector::aim::Aim;
use omnis_vector::attend::{self, Found, HELD, NUDGE, OUT};
use omnis_vector::cursor::Shape;
use omnis_vector::shell::aim::Aimed;
use omnis_vector::shell::attend::{Attending, Said};
use omnis_vector::shell::cursor::Pointer;
use omnis_vector::shell::movement::Intent;
use omnis_vector::shell::session::Session;
use omnis_vector::shell::settings::Current;

/// Where the mouse is left.
const MOUSE: (f32, f32) = (700.0, 30.0);

/// Frames of 16 ms that pass `secs` seconds.
fn frames(secs: f32) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (secs / 0.016).ceil() as usize;
    n + 2
}

fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn pointer(app: &App) -> Pointer {
    *app.world().resource::<Pointer>()
}

/// The find being shown, by its object's id.
fn shown(app: &App) -> Option<String> {
    let attending = app.world().resource::<Attending>();
    attending.now.as_ref().map(|a| a.found.object.clone())
}

/// Where the pointer rests for the object `id`, from the party's pose now.
fn resting_on(app: &App, id: &str) -> (f32, f32) {
    let (eye, _) = view(app);
    attend::target(&eye, SIZE, &object(app, id))
}

fn near(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5
}

/// A find of the object `id` on the party's map, as the session would have taken it in.
fn find(app: &mut App, id: &str) {
    let mut session = app.world_mut().resource_mut::<Session>();
    let map = session.views.position.map;
    session.noticed.push(Found {
        object: id.to_owned(),
        by: None,
        how: Notice::Spell,
        map,
    });
}

/// The yard beside the crate, the mouse left at [`MOUSE`].
fn by_the_crate() -> App {
    let mut app = yard(2, 1, Facing::West);
    hover(&mut app, MOUSE);
    assert_eq!(pointer(&app).at, Some(MOUSE));
    assert_eq!(pointer(&app).shape, Shape::Plain);
    app
}

#[test]
fn a_member_s_find_takes_the_pointer_from_the_mouse_to_the_thing() {
    // By the hidden lever (difficulty 12): search until it is found.
    let mut app = yard(0, 1, Facing::North);
    hover(&mut app, MOUSE);
    let mut found = false;
    for _ in 0..50 {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.ordered(Command::Search).expect("searched");
        if !session.noticed.is_empty() {
            assert_eq!(session.noticed.len(), 1);
            assert_eq!(session.noticed[0].object, "lever_1");
            assert!(session.noticed[0].by.is_some(), "a member's find");
            found = true;
            break;
        }
    }
    assert!(found, "the lever was never found");
    app.update();
    assert_eq!(shown(&app).as_deref(), Some("lever_1"));
    let session = app.world().resource::<Session>();
    assert!(session.noticed.is_empty(), "taken");
    // It sets out from the mouse, as the turning rings.
    app.update();
    let first = pointer(&app);
    assert_eq!(first.shape, Shape::Indicator);
    let lever = resting_on(&app, "lever_1");
    let at = first.at.expect("drawn");
    assert!(
        !near(at, lever) && (at.0 - MOUSE.0).hypot(at.1 - MOUSE.1) < 80.0,
        "{at:?}"
    );
    assert!(!app.world().resource::<Attending>().resting);
    // And arrives on the lever, the mouse never moved.
    run(&mut app, frames(OUT));
    let there = pointer(&app);
    assert!(near(there.at.expect("drawn"), lever), "{there:?} {lever:?}");
    assert_eq!(there.shape, Shape::Indicator);
    assert!(app.world().resource::<Attending>().resting);
}

#[test]
fn it_stays_on_the_thing_as_the_view_turns() {
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    let before = pointer(&app).at.expect("drawn");
    assert!(near(before, resting_on(&app, "crate_1")));
    app.world_mut().resource_mut::<Session>().pose.yaw += 0.2;
    run(&mut app, 2);
    let after = pointer(&app).at.expect("drawn");
    assert!(near(after, resting_on(&app, "crate_1")), "{after:?}");
    assert!((after.0 - before.0).abs() > 20.0, "{before:?} {after:?}");
}

#[test]
fn a_nudge_of_the_mouse_brings_it_back_and_a_smaller_one_does_not() {
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    hover(&mut app, (MOUSE.0 + NUDGE - 2.0, MOUSE.1));
    run(&mut app, 30);
    assert_eq!(shown(&app).as_deref(), Some("crate_1"), "not far enough");
    let mouse = (MOUSE.0 + NUDGE + 2.0, MOUSE.1);
    hover(&mut app, mouse);
    run(&mut app, 30);
    assert_eq!(shown(&app), None);
    assert_eq!(*app.world().resource::<Attending>(), Attending::default());
    assert_eq!(pointer(&app).at, Some(mouse));
    assert_eq!(pointer(&app).shape, Shape::Plain);
}

#[test]
fn left_alone_it_comes_back_after_its_time() {
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    run(&mut app, frames(HELD) - 20);
    assert_eq!(shown(&app).as_deref(), Some("crate_1"), "not yet");
    run(&mut app, 40);
    assert_eq!(shown(&app), None);
    assert_eq!(pointer(&app).at, Some(MOUSE));
}

#[test]
fn under_reduced_motion_it_is_on_the_thing_at_once() {
    let mut app = by_the_crate();
    app.world_mut().resource_mut::<Current>().0.reduced_motion = true;
    find(&mut app, "crate_1");
    run(&mut app, 2);
    let at = pointer(&app).at.expect("drawn");
    assert!(near(at, resting_on(&app, "crate_1")), "{at:?}");
    hover(&mut app, (MOUSE.0 + 2.0 * NUDGE, MOUSE.1));
    assert_eq!(shown(&app), None, "and back at once");
}

#[test]
fn several_finds_are_shown_one_after_another() {
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    find(&mut app, "chest_1");
    run(&mut app, frames(OUT));
    assert_eq!(shown(&app).as_deref(), Some("crate_1"));
    assert_eq!(app.world().resource::<Session>().noticed.len(), 1);
    hover(&mut app, (MOUSE.0 + 2.0 * NUDGE, MOUSE.1));
    // Back to the mouse, then out again.
    run(&mut app, 60);
    assert_eq!(shown(&app).as_deref(), Some("chest_1"));
    let at = pointer(&app).at.expect("drawn");
    assert!(near(at, resting_on(&app, "chest_1")), "{at:?}");
    hover(&mut app, MOUSE);
    run(&mut app, 30);
    assert_eq!(shown(&app), None);
}

#[test]
fn a_find_on_another_map_or_of_nothing_there_is_not_shown() {
    let mut app = by_the_crate();
    find(&mut app, "no_such_thing");
    run(&mut app, 3);
    assert_eq!(shown(&app), None);
    assert_eq!(pointer(&app).at, Some(MOUSE));
    find(&mut app, "crate_1");
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        let town = crate::common::map(&session.data, "test:map:town");
        session.noticed[0].map = town;
    }
    run(&mut app, 3);
    assert_eq!(shown(&app), None);
    assert!(app.world().resource::<Session>().noticed.is_empty());
}

#[test]
fn with_a_screen_up_a_find_is_forgotten() {
    let mut app = by_the_crate();
    right_click(&mut app);
    assert!(
        crate::common::app::top(&app).is_some(),
        "the square's actions"
    );
    find(&mut app, "crate_1");
    run(&mut app, 3);
    assert_eq!(shown(&app), None);
    assert!(app.world().resource::<Session>().noticed.is_empty());
    // A screen opened while the pointer is away takes it back.
    right_click(&mut app);
    assert!(crate::common::app::top(&app).is_none());
    find(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    assert_eq!(shown(&app).as_deref(), Some("crate_1"));
    right_click(&mut app);
    run(&mut app, 2);
    assert_eq!(shown(&app), None);
    assert_eq!(pointer(&app).shape, Shape::Plain);
}

#[test]
fn once_the_party_no_longer_explores_a_find_is_forgotten() {
    // Beside the rats: approaching them begins an encounter.
    let mut app = yard(4, 1, Facing::East);
    hover(&mut app, MOUSE);
    find(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    assert_eq!(shown(&app).as_deref(), Some("crate_1"));
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        let being = session.views.objects.beings[0].being.clone();
        session
            .ordered(Command::Approach { being })
            .expect("approached");
        assert!(session.world.exploring_at(&session.data).is_none());
    }
    find(&mut app, "chest_1");
    run(&mut app, 2);
    assert_eq!(shown(&app), None);
    assert!(app.world().resource::<Session>().noticed.is_empty());
}

/// The box: whether it is shown, its heading (`None` when it takes no room) and its words.
fn said(app: &mut App) -> (bool, Option<String>, String) {
    let world = app.world_mut();
    let mut panel = world.query_filtered::<(&Said, &Visibility), Without<Text>>();
    let shown = panel
        .iter(world)
        .any(|(part, v)| *part == Said::Panel && *v == Visibility::Visible);
    let mut lines = world.query::<(&Said, &Text, &Node)>();
    let line = |world: &World, lines: &mut QueryState<(&Said, &Text, &Node)>, which: Said| {
        lines
            .iter(world)
            .find(|(part, ..)| **part == which)
            .map(|(_, text, node)| (text.0.clone(), node.display))
            .expect("the line")
    };
    let (name, display) = line(world, &mut lines, Said::Name);
    let (words, _) = line(world, &mut lines, Said::Words);
    (shown, (display != Display::None).then_some(name), words)
}

/// The party column's lines as drawn.
fn column(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut texts = world.query::<&Text>();
    texts.iter(world).map(|t| t.0.clone()).collect()
}

/// A find of `id` by the party's first member, by their eye.
fn spotted(app: &mut App, id: &str) -> String {
    let mut session = app.world_mut().resource_mut::<Session>();
    let (map, first) = (
        session.views.position.map,
        session.views.party.members[0].clone(),
    );
    session.noticed.push(Found {
        object: id.to_owned(),
        by: Some(first.member),
        how: Notice::Passive,
        map,
    });
    first.name
}

fn aimed(app: &App) -> Option<Aim> {
    app.world().resource::<Aimed>().0.clone()
}

fn looking(app: &App) -> bool {
    app.world().resource::<Intent>().looking
}

fn accepted(app: &App) -> usize {
    app.world().resource::<Session>().binder.log.len()
}

#[test]
fn the_box_says_who_noticed_and_what_and_their_row_is_marked() {
    let mut app = by_the_crate();
    assert!(!said(&mut app).0, "no box with the pointer at the mouse");
    let name = spotted(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    assert_eq!(
        said(&mut app),
        (true, Some(name.clone()), "I see a Crate.".to_owned())
    );
    let marked = format!("> {name}");
    assert!(
        column(&mut app).iter().any(|l| l.starts_with(&marked)),
        "their row of the party column"
    );
    // Back at the mouse, the box is gone and the row is as it was.
    hover(&mut app, (MOUSE.0 + 2.0 * NUDGE, MOUSE.1));
    run(&mut app, 30);
    assert!(!said(&mut app).0);
    assert!(!column(&mut app).iter().any(|l| l.starts_with(&marked)));
}

#[test]
fn a_spell_s_find_has_a_box_with_no_name_and_marks_no_row() {
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    assert_eq!(
        said(&mut app),
        (true, None, "Sensed by magic: Crate.".to_owned())
    );
    assert!(!column(&mut app).iter().any(|l| l.starts_with("> ")));
}

#[test]
fn the_box_stands_beside_the_pointer() {
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    let at = pointer(&app).at.expect("drawn");
    let place = attend::beside(at, SIZE);
    assert!(
        place.from_left && !place.from_top,
        "the crate is low: {at:?}"
    );
    let world = app.world_mut();
    let mut panel = world.query_filtered::<(&Said, &Node), Without<Text>>();
    let (_, node) = panel.single(world).expect("one box");
    assert_eq!(
        (node.left, node.top, node.right, node.bottom),
        (Val::Px(place.x), Val::Auto, Val::Auto, Val::Px(place.y)),
        "to its right and over it"
    );
}

#[test]
fn a_click_while_it_rests_on_a_thing_in_reach_is_the_thing_s() {
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    // On its way the thing is not yet pointed at.
    run(&mut app, 3);
    assert_eq!(aimed(&app), None);
    run(&mut app, frames(OUT));
    let crate_1 = Aim::Object {
        object: "crate_1".to_owned(),
        at: (1, 1),
    };
    assert_eq!(aimed(&app), Some(crate_1), "the mouse is on the sky");
    let before = accepted(&app);
    click(&mut app, MOUSE);
    assert_eq!(accepted(&app), before + 1, "Examine was sent");
    assert_eq!(top(&app), None);
    assert!(!looking(&app), "the click was the crate's");
    run(&mut app, 30);
    assert_ne!(shown(&app).as_deref(), Some("crate_1"), "it left the crate");
    // The same click with no find shown is the view's: it takes the look. (The use may have
    // made a find of its own; the mouse takes the pointer back from it.)
    hover(&mut app, (MOUSE.0 + 2.0 * NUDGE, MOUSE.1));
    run(&mut app, 30);
    assert_eq!(shown(&app), None);
    click(&mut app, MOUSE);
    assert!(looking(&app));
}

#[test]
fn a_click_while_it_rests_on_a_thing_out_of_reach_only_brings_it_back() {
    let mut app = by_the_crate();
    find(&mut app, "chest_1");
    run(&mut app, frames(OUT));
    assert!(app.world().resource::<Attending>().resting);
    assert_eq!(aimed(&app), None);
    let before = accepted(&app);
    click(&mut app, MOUSE);
    assert_eq!(accepted(&app), before);
    assert!(!looking(&app), "the look is not taken");
    run(&mut app, 30);
    assert_eq!(shown(&app), None);
}

/// The box's system touches the box alone (it once hid every node that was not text).
#[test]
fn the_box_coming_and_going_leaves_the_rest_of_the_screen_shown() {
    let mut app = by_the_crate();
    let before = omnis_vector::shell::screen_text::screen_text(app.world());
    assert!(before.contains("Party"), "{before}");
    let name = spotted(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    let during = omnis_vector::shell::screen_text::screen_text(app.world());
    assert!(
        during.contains("Party") && during.contains("I see a Crate."),
        "{during}"
    );
    assert!(during.contains(&name));
    hover(&mut app, (MOUSE.0 + 2.0 * NUDGE, MOUSE.1));
    run(&mut app, 30);
    let after = omnis_vector::shell::screen_text::screen_text(app.world());
    assert!(
        after.contains("Party") && !after.contains("I see a Crate."),
        "{after}"
    );
}

/// The owner's try path (`tasks/acceptance/noticing.md`): from the yard's start, a turn to the
/// left puts the hidden lever in sight two cells off, and a member spots it unasked.
#[test]
fn from_the_yard_s_start_a_turn_left_has_a_member_spot_the_lever() {
    let mut app = yard(0, 2, Facing::East);
    hover(&mut app, MOUSE);
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        session
            .ordered(Command::Turn(omnis_sim::omnis_core::Rotation::Left))
            .expect("turned");
        assert_eq!(session.noticed.len(), 1, "{:?}", session.noticed);
        assert_eq!(session.noticed[0].how, Notice::Passive);
    }
    // The pose is the tests' own to turn: the party faces north now.
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.pose = omnis_vector::pose::Pose::at(session.world.position);
    }
    run(&mut app, frames(OUT));
    let (shown, name, words) = said(&mut app);
    assert!(shown);
    assert_eq!(words, "I see a Lever.");
    let name = name.expect("a member's find");
    let marked = format!("> {name}");
    assert!(column(&mut app).iter().any(|l| l.starts_with(&marked)));
    let at = pointer(&app).at.expect("drawn");
    assert!(near(at, resting_on(&app, "lever_1")), "{at:?}");
    assert!(at.0 > 0.0 && at.0 < SIZE.0 && at.1 > 0.0 && at.1 < SIZE.1);
}
