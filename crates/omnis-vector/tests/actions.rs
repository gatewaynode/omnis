//! The extended WASD keys and the action menu, headless (presentation-ARCHITECTURE.md §8): E turns right,
//! a right click opens the square's actions, Interact (R) runs the default action or opens the menu, and
//! the menu lists only what the simulation would accept.

use crate::common;
use crate::common::app::Pointing;

use bevy::input::ButtonState;
use bevy::prelude::*;
use common::app::{app, key, right_click, set};
use common::map;
use omnis_sim::omnis_core::{Facing, Position};
use omnis_vector::pose::Pose;
use omnis_vector::screen::actions::{available, default_action};
use omnis_vector::screen::{self, ControlId, Forms, ScreenId};
use omnis_vector::shell::controls::Action;
use omnis_vector::shell::screen::{Pressable, Screens, Showing, ctx};
use omnis_vector::shell::session::Session;

fn tap(app: &mut App, code: KeyCode) {
    key(app, code, ButtonState::Pressed);
    app.update();
    key(app, code, ButtonState::Released);
    app.update();
}

/// Interact, R by default: the obvious thing, else the list (it was Shift+Space until
/// 2026-11-27).
fn interact(app: &mut App) {
    tap(app, KeyCode::KeyR);
    app.update();
}

fn open(app: &App) -> bool {
    app.world()
        .resource::<Screens>()
        .nav
        .is_open(ScreenId::Actions)
}

/// An app with the party at the dungeon's (3, 5), facing the closed door on its south side.
fn at_the_door() -> App {
    let mut app = app();
    app.update();
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        let dungeon = map(&session.data, "test:map:dungeon");
        session.world.position = Position {
            map: dungeon,
            level: omnis_sim::omnis_core::Level::GROUND,
            x: 3,
            y: 5,
            facing: Facing::South,
        };
        session.pose = Pose::at(session.world.position);
        session.refresh();
    }
    app.update();
    app
}

fn door_open(app: &App) -> bool {
    let session = app.world().resource::<Session>();
    let p = session.world.position;
    // A map nothing has happened on has no state yet: its doors are as placed, shut.
    let state = session.world.maps.get(&p.map);
    state.is_some_and(|m| m.door_open(omnis_sim::omnis_core::Level::GROUND, p.x, p.y, p.facing))
}

fn labels(app: &App) -> Vec<String> {
    if !open(app) {
        return Vec::new();
    }
    let session = app.world().resource::<Session>();
    screen::content(ScreenId::Actions, &ctx(session), &Forms::default())
        .controls()
        .map(|c| c.label.clone())
        .collect()
}

#[test]
fn e_turns_the_party_right_by_a_quarter() {
    let mut app = app();
    app.update();
    tap(&mut app, KeyCode::KeyE);
    for _ in 0..60 {
        app.update();
    }
    let facing = app.world().resource::<Session>().world.position.facing;
    assert_eq!(facing, Facing::East);
}

#[test]
fn a_right_click_opens_the_squares_actions_and_a_choice_runs_and_closes_it() {
    let mut app = at_the_door();
    right_click(&mut app);
    assert!(open(&app));
    assert!(app.world().resource::<Showing>().0, "the panel is up");
    // A door can be struck as well as opened (combat in feet step 9).
    assert_eq!(
        labels(&app),
        [
            "Open the door",
            "Attack...",
            "Search here",
            "Detect traps (10 min)",
            "Close"
        ]
    );
    tap(&mut app, KeyCode::Digit1);
    assert!(door_open(&app), "the door opened");
    assert!(!open(&app), "choosing closes the menu");
    // Opened again, the same door offers to close.
    right_click(&mut app);
    // Through the open door the rats beyond are seen, and may be attacked from here.
    assert_eq!(
        labels(&app),
        [
            "Close the door",
            "Attack...",
            "Search here",
            "Detect traps (10 min)",
            "Close"
        ]
    );
    // A right click again closes the menu without acting.
    right_click(&mut app);
    assert!(!open(&app));
    assert!(door_open(&app));
    assert_eq!(app.world().resource::<Session>().binder.refusals, 0);
}

#[test]
fn shift_space_runs_the_default_action_when_there_is_one() {
    let mut app = at_the_door();
    interact(&mut app);
    assert!(door_open(&app), "the door opened at once");
    assert!(!open(&app), "no menu");
}

#[test]
fn shift_space_with_only_a_search_opens_the_menu() {
    let mut app = app();
    app.update();
    {
        let session = app.world().resource::<Session>();
        // Search is always there, and never the default: it spends ten minutes.
        let offers = available(&session.world, &session.data);
        assert_eq!(offers.len(), 2);
        assert_eq!(offers[0].label, "Search here");
        assert_eq!(offers[1].label, "Detect traps (10 min)");
        assert_eq!(default_action(&session.world, &session.data), None);
    }
    interact(&mut app);
    assert!(open(&app));
    assert_eq!(
        labels(&app),
        ["Search here", "Detect traps (10 min)", "Close"]
    );
    // The Close button closes it.
    set(&mut app, &Pressable(ControlId::Close), Pointing::Press);
    app.update();
    assert!(!open(&app));
    assert_eq!(app.world().resource::<Session>().binder.refusals, 0);
}

#[test]
fn the_actions_button_toggles_the_menu_and_moving_or_esc_closes_it() {
    let mut app = at_the_door();
    set(&mut app, &Action::Actions, Pointing::Press);
    app.update();
    assert!(open(&app));
    set(&mut app, &Action::Actions, Pointing::Rest);
    app.update();
    tap(&mut app, KeyCode::Escape);
    assert!(!open(&app), "Esc closes it");
    right_click(&mut app);
    assert!(open(&app));
    // Walking north into the next cell closes the menu.
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.pose.yaw = 0.0;
    }
    set(&mut app, &Action::Forward, Pointing::Press);
    for _ in 0..40 {
        app.update();
    }
    set(&mut app, &Action::Forward, Pointing::Rest);
    assert_ne!(app.world().resource::<Session>().world.position.y, 5);
    assert!(!open(&app), "moving closes it");
}

#[test]
fn a_right_click_opens_and_closes_the_actions() {
    let mut app = at_the_door();
    right_click(&mut app);
    assert!(open(&app), "a right click opens the menu");
    // A door can be struck as well as opened (combat in feet step 9).
    assert_eq!(
        labels(&app),
        [
            "Open the door",
            "Attack...",
            "Search here",
            "Detect traps (10 min)",
            "Close"
        ]
    );
    right_click(&mut app);
    assert!(!open(&app), "and closes it");
    // Shift is the run now: with it a right click is still only the list.
    key(&mut app, KeyCode::ShiftLeft, ButtonState::Pressed);
    right_click(&mut app);
    key(&mut app, KeyCode::ShiftLeft, ButtonState::Released);
    app.update();
    assert!(open(&app) && !door_open(&app), "Shift changes nothing");
}

/// The keys of the square are the settings' (`bindings`): R is Interact, C the camp, and
/// neither is the other's. With the table changed the control moves with its key, and the old
/// key does nothing.
#[test]
fn the_square_s_keys_are_the_table_s_and_move_when_it_changes() {
    use omnis_vector::bindings::{Control, Key};
    use omnis_vector::shell::settings::Current;
    let camp = |app: &App| {
        let nav = &app.world().resource::<Screens>().nav;
        nav.is_open(ScreenId::Camp)
    };
    let mut app = at_the_door();
    tap(&mut app, KeyCode::KeyC);
    assert!(camp(&app), "C opens the camp");
    assert!(!door_open(&app));
    tap(&mut app, KeyCode::KeyC);
    assert!(!camp(&app), "and closes it");
    tap(&mut app, KeyCode::KeyR);
    app.update();
    assert!(
        door_open(&app) && !camp(&app),
        "R is Interact, not the camp"
    );
    // Shift is the run: with Space it runs nothing and opens nothing.
    key(&mut app, KeyCode::ShiftLeft, ButtonState::Pressed);
    tap(&mut app, KeyCode::Space);
    key(&mut app, KeyCode::ShiftLeft, ButtonState::Released);
    app.update();
    assert!(
        door_open(&app) && !open(&app),
        "Shift and Space do nothing here"
    );
    // The camp on T, Interact on F.
    {
        let mut current = app.world_mut().resource_mut::<Current>();
        let keys = &mut current.0.keys;
        keys.rebind(Control::Camp, 0, Some(Key::Letter(b'T')))
            .unwrap();
        keys.rebind(Control::Interact, 0, Some(Key::Letter(b'F')))
            .unwrap();
    }
    tap(&mut app, KeyCode::KeyC);
    assert!(!camp(&app), "C is no key now");
    tap(&mut app, KeyCode::KeyT);
    assert!(camp(&app), "T opens the camp");
    tap(&mut app, KeyCode::KeyT);
    tap(&mut app, KeyCode::KeyR);
    app.update();
    assert!(door_open(&app), "R is no key now: the door stays open");
    tap(&mut app, KeyCode::KeyF);
    app.update();
    assert!(!door_open(&app), "F shut the door");
}

/// Where nothing runs by default, Interact opens the list (owner, 2026-11-27: "do the obvious
/// thing, else list").
#[test]
fn interact_with_nothing_obvious_opens_the_list() {
    let mut app = app();
    app.update();
    assert!(!open(&app));
    interact(&mut app);
    assert!(open(&app), "the list, where nothing is the default");
}

/// A button names its key as the table has it, and a control with no key is named alone.
#[test]
fn a_button_s_hint_is_its_control_s_key() {
    use omnis_vector::bindings::{Bindings, Control, Key};
    let mut keys = Bindings::default();
    let label = |keys: &Bindings, action: Action| action.label(keys);
    assert_eq!(label(&keys, Action::Camp), "Camp  C");
    assert_eq!(label(&keys, Action::Actions), "Actions");
    assert_eq!(label(&keys, Action::TurnLeft), "Turn left  Q");
    assert_eq!(label(&keys, Action::TurnRight), "Turn right  E");
    assert_eq!(label(&keys, Action::Forward), "Forward  W");
    assert_eq!(label(&keys, Action::Level), "Level  Home");
    assert_eq!(label(&keys, Action::Log), "Log  L");
    assert_eq!(label(&keys, Action::Menu), "Menu  Esc");
    keys.rebind(Control::Camp, 0, Some(Key::Letter(b'T')))
        .unwrap();
    keys.rebind(Control::Actions, 0, Some(Key::Tab)).unwrap();
    assert_eq!(label(&keys, Action::Camp), "Camp  T");
    assert_eq!(label(&keys, Action::Actions), "Actions  Tab");
}

/// The walk's keys are the table's too: a quarter turn moved to X turns on X, and E is no key.
#[test]
fn a_moved_quarter_turn_turns_on_its_new_key() {
    use omnis_vector::bindings::{Control, Key};
    use omnis_vector::shell::settings::Current;
    let mut app = app();
    app.update();
    let facing = |app: &App| app.world().resource::<Session>().world.position.facing;
    let start = facing(&app);
    {
        let mut current = app.world_mut().resource_mut::<Current>();
        let keys = &mut current.0.keys;
        keys.rebind(Control::QuarterRight, 0, Some(Key::Letter(b'X')))
            .unwrap();
    }
    tap(&mut app, KeyCode::KeyE);
    for _ in 0..60 {
        app.update();
    }
    assert_eq!(facing(&app), start, "E is no key now");
    tap(&mut app, KeyCode::KeyX);
    for _ in 0..60 {
        app.update();
    }
    assert_eq!(facing(&app), Facing::East, "X turns right");
}
