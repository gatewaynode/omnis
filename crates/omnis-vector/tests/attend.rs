//! The pointer goes to what a member noticed (owner, 2026-11-28; universal hooks, step 6;
//! `tasks/plans/noticing.md`): in the yard a find takes the drawn pointer from the mouse to the
//! thing, it stays on the thing as the view turns, and a nudge of the mouse or four seconds
//! bring it back. The travel's own rules are `omnis_vector::attend`'s unit tests.

use crate::aim::{SIZE, object, view, yard};
use crate::common::app::right_click;
use crate::loot::hover;
use bevy::prelude::*;
use omnis_sim::omnis_core::Facing;
use omnis_sim::{Command, Notice};
use omnis_vector::attend::{self, Found, HELD, NUDGE, OUT};
use omnis_vector::cursor::Shape;
use omnis_vector::shell::attend::Attending;
use omnis_vector::shell::cursor::Pointer;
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
