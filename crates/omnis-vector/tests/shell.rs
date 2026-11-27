//! The shell's headless half (presentation-ARCHITECTURE.md §10.4): held keys and pressed buttons move
//! the world through the movement plugin with no window or GPU.

use crate::common;
use crate::common::app::Pointing;

use bevy::input::ButtonState;
use bevy::prelude::*;
use common::app::{app, app_logging_to, key, set};
use omnis_vector::shell::controls::{Action, Corner};
use omnis_vector::shell::session::Session;

#[test]
fn holding_w_walks_the_party_north_up_the_road() {
    let mut app = app();
    app.update();
    let start = app.world().resource::<Session>().world.position;
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyW);
    for _ in 0..60 {
        app.update();
    }
    let session = app.world().resource::<Session>();
    assert_eq!(session.world.position.x, start.x);
    assert!(session.world.position.y < start.y, "the party moved north");
    assert_eq!(
        (session.binder.refusals, session.binder.disagreements),
        (0, 0)
    );
}

#[test]
fn q_turns_the_party_left_by_a_quarter() {
    let mut app = app();
    app.update();
    key(&mut app, KeyCode::KeyQ, ButtonState::Pressed);
    app.update();
    key(&mut app, KeyCode::KeyQ, ButtonState::Released);
    for _ in 0..60 {
        app.update();
    }
    let facing = app.world().resource::<Session>().world.position.facing;
    assert_eq!(facing, omnis_sim::omnis_core::Facing::West);
}

#[test]
fn holding_the_forward_button_walks_north() {
    let mut app = app();
    app.update();
    let start = app.world().resource::<Session>().world.position;
    set(&mut app, &Action::Forward, Pointing::Press);
    for _ in 0..60 {
        app.update();
    }
    let moved = app.world().resource::<Session>().world.position;
    assert!(moved.y < start.y, "the party moved north");
    // Released, the party stops.
    set(&mut app, &Action::Forward, Pointing::Rest);
    for _ in 0..60 {
        app.update();
    }
    let rest = app.world().resource::<Session>().world.position;
    assert!(start.y - rest.y <= start.y - moved.y + 1, "it stopped");
}

#[test]
fn a_turn_button_held_down_turns_once() {
    let mut app = app();
    app.update();
    set(&mut app, &Action::TurnLeft, Pointing::Press);
    for _ in 0..90 {
        app.update();
    }
    let facing = app.world().resource::<Session>().world.position.facing;
    assert_eq!(facing, omnis_sim::omnis_core::Facing::West);
}

#[test]
fn the_save_button_writes_a_log_that_replays() {
    let dir = std::env::temp_dir().join(format!("omnis-vector-save-{}", std::process::id()));
    let path = dir.join("session.ron");
    let mut app = app_logging_to(path.clone());
    app.update();
    set(&mut app, &Action::Forward, Pointing::Press);
    for _ in 0..30 {
        app.update();
    }
    set(&mut app, &Action::Forward, Pointing::Rest);
    // The log is saved from the pause, which the Menu button opens.
    set(&mut app, &Action::Menu, Pointing::Press);
    app.update();
    app.update();
    set(
        &mut app,
        &omnis_vector::shell::screen::Pressable(omnis_vector::screen::ControlId::SaveLog),
        Pointing::Press,
    );
    app.update();
    let message = app
        .world()
        .resource::<omnis_vector::shell::screen::Screens>()
        .forms
        .message
        .clone()
        .expect("an outcome");
    assert!(message.text.starts_with("Log saved"), "{message:?}");
    let session = app.world().resource::<Session>();
    let saved: omnis_sim::Replay =
        omnis_sim::omnis_data::ron_io::read_ron(&path, &path).expect("the log was written");
    assert_eq!(saved.commands, session.binder.log);
    assert_eq!(
        saved.fingerprint,
        session.world.fingerprint().expect("a fingerprint")
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// The corner group a button sits in: button → row → group.
fn corner_of(app: &mut App, action: Action) -> Corner {
    let world = app.world_mut();
    let mut buttons = world.query::<(Entity, &Action)>();
    let button = buttons
        .iter(world)
        .find(|(_, a)| **a == action)
        .map(|(e, _)| e)
        .expect("the button");
    let parent = |e: Entity| world.get::<ChildOf>(e).expect("a parent").parent();
    let group = parent(parent(button));
    *world.get::<Corner>(group).expect("a corner group")
}

#[test]
fn the_menu_is_kept_away_from_the_movement_pad_and_buttons_are_opaque() {
    let mut app = app();
    app.update();
    for action in [Action::Forward, Action::Back, Action::TurnLeft] {
        assert_eq!(corner_of(&mut app, action), Corner::Left, "{action:?}");
    }
    for action in [Action::Menu, Action::Actions, Action::Log] {
        assert_eq!(corner_of(&mut app, action), Corner::Right, "{action:?}");
    }
    // Rows of three at most: both groups fit side by side at 1280 pixels (owner, 2026-10-17).
    assert!(omnis_vector::shell::controls::widest_row(Corner::Left) <= 3);
    assert!(omnis_vector::shell::controls::widest_row(Corner::Right) <= 3);
    let world = app.world_mut();
    let mut backgrounds = world.query_filtered::<&BackgroundColor, With<Action>>();
    for colour in backgrounds.iter(world) {
        assert!((colour.0.alpha() - 1.0).abs() < f32::EPSILON, "opaque");
    }
}

#[test]
fn the_hud_reports_a_smoothed_frame_rate_and_frame_time() {
    use bevy::diagnostic::FrameTimeDiagnosticsPlugin;
    use omnis_vector::shell::hud::{HudPlugin, StatusText};
    let mut app = app();
    app.add_plugins((FrameTimeDiagnosticsPlugin::default(), HudPlugin));
    for _ in 0..60 {
        app.update();
    }
    let world = app.world_mut();
    let mut query = world.query_filtered::<&Text, With<StatusText>>();
    let status = query.single(world).expect("the status text").0.clone();
    // Frames are 16 ms apart: about 62 frames a second.
    assert!(status.contains("62 fps  16.0 ms"), "{status}");
}

/// The views the shell reads are the world's at the end of every frame: walking, a door, monsters
/// met and a fight (A17: the shell reads views, so a stale one would show the wrong world).
#[test]
fn the_views_are_the_world_s_after_every_frame() {
    use omnis_sim::omnis_core::{Facing, Position};
    use omnis_sim::{CombatCommand, Command, EncounterChoice, ModeKind};
    use omnis_vector::pose::Pose;
    use omnis_vector::sim::Views;
    let fresh = |app: &App, when: &str| {
        let session = app.world().resource::<Session>();
        assert_eq!(
            session.views,
            Views::of(&session.world, &session.data),
            "stale views {when}"
        );
    };
    let mut app = app_logging_to(".omnis/vector-views.ron".into());
    app.update();
    fresh(&app, "at the start");
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        let dungeon = common::map(&session.data, "test:map:dungeon");
        session.world.position = Position {
            map: dungeon,
            level: omnis_sim::omnis_core::Level::GROUND,
            x: 3,
            y: 5,
            facing: Facing::South,
        };
        session.pose = Pose::at(session.world.position);
        session.refresh();
        let before = session.binder.log.len();
        session.order(Command::Interact);
        assert!(session.binder.log.len() > before, "the door opened");
    }
    fresh(&app, "after the door");
    set(&mut app, &Action::Forward, Pointing::Press);
    let mut met = false;
    for frame in 0..120 {
        app.update();
        fresh(&app, &format!("walking, frame {frame}"));
        if app.world().resource::<Session>().views.combat.is_some() {
            met = true;
            break;
        }
    }
    set(&mut app, &Action::Forward, Pointing::Rest);
    assert!(met, "the rats are met");
    let mut session = app.world_mut().resource_mut::<Session>();
    session.order(Command::Encounter(EncounterChoice::Attack));
    let mut fought = false;
    for _ in 0..200 {
        let events_before = session.fight_log.len();
        session.order(Command::Combat(CombatCommand::Dodge));
        session.order(Command::Combat(CombatCommand::EndTurn));
        assert_eq!(
            session.views,
            Views::of(&session.world, &session.data),
            "in the fight"
        );
        fought |= session.fight_log.len() != events_before;
        if session.views.here.mode != ModeKind::Combat {
            break;
        }
    }
    assert!(fought, "the fight ran");
}

/// Frames of W held, with Shift or not: how far the pose went, the cells crossed and the
/// minutes they cost.
fn walked(run_percent: Option<u16>, shift: bool, frames: usize) -> (f32, u16, i64) {
    use omnis_vector::shell::settings::Current;
    let mut app = app();
    app.update();
    if let Some(percent) = run_percent {
        app.world_mut().resource_mut::<Current>().0.run_speed = percent;
    }
    let (start, pose, clock) = {
        let session = app.world().resource::<Session>();
        let clock = session.world.party_clock().elapsed;
        (session.world.position, session.pose, clock)
    };
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.press(KeyCode::KeyW);
    if shift {
        keys.press(KeyCode::ShiftLeft);
    }
    for _ in 0..frames {
        app.update();
    }
    let session = app.world().resource::<Session>();
    assert_eq!(
        (session.binder.refusals, session.binder.disagreements),
        (0, 0)
    );
    let cells = start.y - session.world.position.y;
    let minutes = session.world.party_clock().elapsed - clock;
    (pose.z - session.pose.z, cells, minutes)
}

/// Left Shift runs: the pose covers the settings' multiple of the walk's distance in the same
/// time, and each cell crossed costs the minutes it always did (owner, 2026-11-27: "no fatigue
/// or mechanical change, just a temporal adjustment").
#[test]
fn left_shift_runs_by_the_settings_speed_and_a_step_costs_what_it_did() {
    let (walk, walk_cells, walk_minutes) = walked(None, false, 40);
    assert!(walk > 0.0 && walk_cells > 0);
    let (run, run_cells, run_minutes) = walked(None, true, 40);
    assert!(
        (run / walk - 2.0).abs() < 0.05,
        "twice by default: {run} to {walk}"
    );
    assert!(run_cells > walk_cells);
    assert_eq!(
        run_minutes * i64::from(walk_cells),
        walk_minutes * i64::from(run_cells),
        "the same minutes a cell"
    );
    let (fast, ..) = walked(Some(300), true, 40);
    assert!(
        (fast / walk - 3.0).abs() < 0.08,
        "three times: {fast} to {walk}"
    );
    let (same, ..) = walked(Some(300), false, 40);
    assert!((same - walk).abs() < 1e-4, "the speed is the run's only");
}

fn intent(app: &App) -> &omnis_vector::shell::movement::Intent {
    app.world()
        .resource::<omnis_vector::shell::movement::Intent>()
}

/// The run lock: its key (Caps Lock) keeps the party running until it is struck again, when the
/// settings allow it, and the Run button does the same for the mouse. Caps Lock on macOS is
/// told as held while its light is on, so there the key coming up is the second strike.
#[test]
fn the_run_lock_holds_the_run_by_its_key_and_by_the_button() {
    use omnis_vector::shell::settings::Current;
    let mut app = app();
    app.update();
    assert!(!intent(&app).running());
    key(&mut app, KeyCode::CapsLock, ButtonState::Pressed);
    app.update();
    assert!(intent(&app).run_lock && intent(&app).running(), "locked on");
    app.update();
    assert!(intent(&app).run_lock, "and it stays");
    key(&mut app, KeyCode::CapsLock, ButtonState::Released);
    app.update();
    assert_eq!(
        intent(&app).run_lock,
        !cfg!(target_os = "macos"),
        "the key coming up is a strike on macOS only"
    );
    if intent(&app).run_lock {
        key(&mut app, KeyCode::CapsLock, ButtonState::Pressed);
        app.update();
        key(&mut app, KeyCode::CapsLock, ButtonState::Released);
        app.update();
    }
    assert!(!intent(&app).run_lock, "struck again: off");
    // The button, for the mouse.
    set(&mut app, &Action::Run, Pointing::Press);
    app.update();
    set(&mut app, &Action::Run, Pointing::Rest);
    app.update();
    assert!(intent(&app).run_lock, "the button locks it");
    set(&mut app, &Action::Run, Pointing::Press);
    app.update();
    set(&mut app, &Action::Run, Pointing::Rest);
    app.update();
    assert!(!intent(&app).run_lock, "and unlocks it");
    // With the setting off, the key does nothing.
    app.world_mut().resource_mut::<Current>().0.caps_run_lock = false;
    key(&mut app, KeyCode::CapsLock, ButtonState::Pressed);
    app.update();
    assert!(!intent(&app).run_lock, "the setting is off");
}

/// Space, or the Jump button, hops the view: the eye lifts and comes back down, and the party
/// stands where it stood. Under reduced motion there is no hop.
#[test]
fn a_jump_lifts_the_eye_and_moves_nothing() {
    use omnis_vector::look::{JUMP_HEIGHT, JUMP_SECS};
    use omnis_vector::shell::movement::View;
    use omnis_vector::shell::settings::Current;
    let lift = |app: &App| app.world().resource::<View>().lift();
    let place = |app: &App| {
        let session = app.world().resource::<Session>();
        (session.world.position, session.pose)
    };
    let hop = |app: &mut App, button: bool| {
        if button {
            set(app, &Action::Jump, Pointing::Press);
            app.update();
            set(app, &Action::Jump, Pointing::Rest);
        } else {
            key(app, KeyCode::Space, ButtonState::Pressed);
            app.update();
            key(app, KeyCode::Space, ButtonState::Released);
        }
    };
    for button in [false, true] {
        let mut app = app();
        app.update();
        let before = place(&app);
        assert_eq!(lift(&app), 0.0);
        hop(&mut app, button);
        let mut top: f32 = 0.0;
        // A frame is 16 ms: the hop is over well inside forty.
        let frames = 40;
        const { assert!(JUMP_SECS < 0.016 * 30.0) };
        for _ in 0..frames {
            app.update();
            top = top.max(lift(&app));
        }
        assert!(top > JUMP_HEIGHT * 0.9, "it rose: {top} (button {button})");
        assert_eq!(lift(&app), 0.0, "and landed");
        assert_eq!(place(&app), before, "the party stands where it stood");
    }
    let mut app = app();
    app.update();
    app.world_mut().resource_mut::<Current>().0.reduced_motion = true;
    hop(&mut app, false);
    for _ in 0..10 {
        app.update();
        assert_eq!(lift(&app), 0.0, "no hop under reduced motion");
    }
}
