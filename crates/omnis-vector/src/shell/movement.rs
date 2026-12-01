//! Input to intent, and intent through the binder (presentation-ARCHITECTURE.md §6).

use super::screen::Showing;
use super::session::Session;
use super::settings::Current;
use super::{VectorSet, ViewState};
use crate::bindings::Control;
use crate::collide::Hold;
use crate::look::{clamp_pitch, level};
use crate::pose::{Motion, Pose, integrate};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use core::f32::consts::FRAC_PI_2;
use omnis_sim::omnis_core::MapId;
use omnis_sim::{BlockReason, Event};

/// Cells a second on terrain that costs one minute a step; slower terrain is slower to cross.
pub const BASE_SPEED: f32 = 3.0;
/// Radians a second for the keyboard and button turns.
pub const TURN_SPEED: f32 = 2.5;
/// Radians per pixel of mouse motion.
pub const MOUSE_SENSITIVITY: f32 = 0.003;
/// The longest frame integrated, so a stall cannot carry the pose across several cells.
pub const MAX_DT: f32 = 0.1;
/// The most yaw, or pitch, one frame of mouse motion may add.
pub const MAX_MOUSE_YAW: f32 = 0.5;

/// What the player asks for this frame, from keys, the mouse and the HUD buttons.
#[derive(Resource, Debug, Default)]
pub struct Intent {
    /// Held movement.
    pub motion: Motion,
    /// Held turning, `-1.0..=1.0` (positive turns left).
    pub turn: f32,
    /// Mouse yaw this frame, radians.
    pub mouse_yaw: f32,
    /// Yaw still to turn for a 90° button turn, radians.
    pub pending_turn: f32,
    /// Whether the mouse looks (the cursor is grabbed).
    pub looking: bool,
    /// Whether the look comes back when the view is bare again.
    pub resume: Resume,
    /// Mouse pitch this frame, radians (positive looks up).
    pub mouse_pitch: f32,
    /// Held tilting, `-1.0..=1.0` (positive looks up).
    pub tilt: f32,
    /// Return the view to level now (Home, the Level button).
    pub level: bool,
    /// The run's key is held this frame.
    pub run: bool,
    /// The run is locked on (the run lock's key, the Run button) until it is pressed again.
    pub run_lock: bool,
    /// A jump was asked for this frame (its key, the Jump button).
    pub jump: bool,
}

impl Intent {
    /// Whether the party runs this frame.
    #[must_use]
    pub const fn running(&self) -> bool {
        self.run || self.run_lock
    }
}

/// Where the head looks, up or down, beside the pose and never in it (`look`, M8.5 step 4b):
/// the binder and the simulation never see it.
#[derive(Resource, Debug, Default)]
pub struct View {
    /// Radians, `[-PITCH_LIMIT, PITCH_LIMIT]`, positive up: just short of straight up or down.
    pub pitch: f32,
    /// Easing back to level after a step.
    pub levelling: bool,
    /// A jump under way: the seconds since it began (`look::jump_lift`). The eye's alone: the
    /// pose, the binder and the simulation never see it.
    pub jump: Option<f32>,
    /// The map and pose the last frame left, so a jump made elsewhere (a load, a new game, a
    /// teleport from the debug panel) starts the view level.
    seen: Option<(MapId, Pose)>,
}

impl View {
    /// How far a jump lifts the eye now, in cells.
    #[must_use]
    pub fn lift(&self) -> f32 {
        self.jump.map_or(0.0, crate::look::jump_lift)
    }
}

/// Whether a mouse look that a screen took the pointer from is to come back.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Resume {
    /// Nothing to bring back.
    #[default]
    No,
    /// The look was let go by a key or a click that may have opened a screen: the next frame
    /// tells (a screen is seen one frame after the press that opens it).
    Pending,
    /// A screen, the fight or the editor took the pointer from the look: it comes back when
    /// the view is bare.
    Yes,
}

/// What the mouse-look decision sees in a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LookInput {
    /// The left button went down.
    pub left_click: bool,
    /// The pointer is over a button or a pile in reach (a click there is theirs, not the
    /// view's).
    pub over_button: bool,
    /// A right click or Esc.
    pub release: bool,
    /// The centre panel is up and needs the pointer.
    pub panel: bool,
}

/// Whether the mouse looks after this frame, and whether it is to come back. A left click in
/// the view toggles it, and is the one way to turn it off for good. The release keys lend the
/// pointer: when a screen follows, or a screen, the fight or the editor covers the view by
/// itself, the look comes back once the view is bare. A click on a thing in reach leaves it on. Turning it off leaves
/// the yaw where it is.
#[must_use]
pub fn look(looking: bool, resume: Resume, input: LookInput) -> (bool, Resume) {
    if input.panel {
        let lent = looking || resume != Resume::No;
        return (false, if lent { Resume::Yes } else { Resume::No });
    }
    // The view is bare: a look that was lent to a screen is back before this frame's input.
    let looking = looking || resume == Resume::Yes;
    if input.release {
        let lent = if looking { Resume::Pending } else { Resume::No };
        return (false, lent);
    }
    if input.left_click {
        if looking {
            // The system's pointer is hidden, so a click turns looking off wherever it rests.
            // One on a thing in reach is the thing's and the look goes on: when a screen
            // follows (a pile's window, the verbs) the panel borrows the pointer next frame and
            // gives it back, and when none does (a door opened, a crate examined) nothing was
            // interrupted.
            return (input.over_button, Resume::No);
        }
        // A click on a button never turns it on.
        return (!input.over_button, Resume::No);
    }
    (looking, Resume::No)
}

/// Input, mouse look and movement, headless-safe: needs only `Time`, the input resources and a
/// `Session` (the cursor is grabbed only when there is a window).
pub struct MovementPlugin;

impl Plugin for MovementPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Intent>()
            .init_resource::<View>()
            .init_resource::<Current>()
            .add_systems(Update, grab_cursor.in_set(VectorSet::Grab))
            .add_plugins(super::aim::plugin)
            .add_systems(Update, read_input.in_set(VectorSet::Input))
            .add_systems(Update, advance.in_set(VectorSet::Move));
    }
}

/// A left click in the view turns mouse look on and another turns it off, leaving the view
/// where it looks. A right click (the square's actions) and Esc take the pointer back, and so
/// do the panel opening, the fight screen and the editor; the look returns when the view is bare
/// again (`movement::look`). A game loaded, started or left, and the editor, forget it.
#[allow(clippy::too_many_arguments)]
fn grab_cursor(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    controls: super::controls::Over,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut intent: ResMut<Intent>,
    showing: Option<Res<Showing>>,
    view: Option<Res<State<ViewState>>>,
    editing: Option<Res<super::editor::Editing>>,
    aimed: Option<Res<super::aim::Aimed>>,
    attending: Option<Res<super::attend::Attending>>,
    screens: Option<Res<super::screen::Screens>>,
    mut resets: Local<u32>,
) {
    let Ok(mut cursor) = cursor.single_mut() else {
        return;
    };
    let count = screens.map_or(0, |s| s.resets);
    if count != *resets || editing.is_some() {
        *resets = count;
        intent.resume = Resume::No;
    }
    let (next, resume) = look(
        intent.looking,
        intent.resume,
        LookInput {
            left_click: mouse.just_pressed(MouseButton::Left),
            // A click on a pile in reach is the pile's, as one on a button is the button's.
            // And a click while the pointer is away for a find is the find's.
            over_button: super::controls::over_control(&controls)
                || aimed.is_some_and(|a| a.0.is_some())
                || attending.is_some_and(|a| a.now.is_some()),
            // Space is the jump since 2026-11-27 and no longer gives the pointer back.
            release: keys.just_pressed(KeyCode::Escape) || mouse.just_pressed(MouseButton::Right),
            panel: showing.is_some_and(|s| s.0)
                || view.is_some_and(|v| *v.get() == ViewState::Fight)
                || editing.is_some(),
        },
    );
    intent.resume = resume;
    if next != intent.looking {
        intent.looking = next;
        cursor.grab_mode = if next {
            CursorGrabMode::Locked
        } else {
            CursorGrabMode::None
        };
        // The system's pointer is hidden always; ours is drawn (`shell/cursor.rs`).
    }
}

/// Whether the run lock's key was struck this frame. Caps Lock on macOS is told as held while
/// its light is on (down when it comes on, up when it goes off), so there either edge is a
/// strike; every other key, and Caps Lock elsewhere, strikes when it goes down.
fn lock_pressed(keys: &ButtonInput<KeyCode>, table: &crate::bindings::Bindings) -> bool {
    let bound = table.keys(Control::RunLock);
    bound.iter().flatten().any(|key| {
        let code = super::keys::code(*key);
        let latching = cfg!(target_os = "macos") && code == KeyCode::CapsLock;
        keys.just_pressed(code) || (latching && keys.just_released(code))
    })
}

/// Keys and mouse to `Intent`, each key by the table of the settings (`bindings`). Buttons add
/// to it in the HUD's systems, which run first.
fn read_input(
    keys: Res<ButtonInput<KeyCode>>,
    current: Option<Res<Current>>,
    mouse: Option<Res<AccumulatedMouseMotion>>,
    mut intent: ResMut<Intent>,
) {
    let (table, lock) = current.map_or_else(Default::default, |c| (c.0.keys, c.0.caps_run_lock));
    let axis = |plus, minus| super::keys::axis(&keys, &table, plus, minus);
    let pressed = |control| super::keys::just_pressed(&keys, &table, control);
    let forward = axis(Control::Forward, Control::Back);
    let strafe = axis(Control::StrafeRight, Control::StrafeLeft);
    if forward != 0.0 || strafe != 0.0 {
        intent.motion = Motion { forward, strafe };
    }
    let turn = axis(Control::TurnLeft, Control::TurnRight);
    if turn != 0.0 {
        intent.turn = turn;
    }
    if pressed(Control::QuarterLeft) {
        intent.pending_turn += FRAC_PI_2;
    }
    if pressed(Control::QuarterRight) {
        intent.pending_turn -= FRAC_PI_2;
    }
    let tilt = axis(Control::LookUp, Control::LookDown);
    if tilt != 0.0 {
        intent.tilt = tilt;
    }
    if pressed(Control::Level) {
        intent.level = true;
    }
    intent.run = super::keys::pressed(&keys, &table, Control::Run);
    if lock && lock_pressed(&keys, &table) {
        intent.run_lock = !intent.run_lock;
    }
    if pressed(Control::Jump) {
        intent.jump = true;
    }
    if intent.looking
        && let Some(mouse) = mouse
    {
        let most = |v: f32| (v * MOUSE_SENSITIVITY).clamp(-MAX_MOUSE_YAW, MAX_MOUSE_YAW);
        intent.mouse_yaw = most(-mouse.delta.x);
        intent.mouse_pitch = most(-mouse.delta.y);
    }
}

/// The frame's yaw change: mouse, held turn, and a slice of any pending 90° turn, or all of it at
/// once under reduced motion (`snap`).
fn yaw_delta(intent: &mut Intent, dt: f32, snap: bool) -> f32 {
    let most = if snap { f32::INFINITY } else { TURN_SPEED * dt };
    let slice = most
        .min(intent.pending_turn.abs())
        .copysign(intent.pending_turn);
    intent.pending_turn -= slice;
    if intent.pending_turn.abs() < 1e-4 {
        intent.pending_turn = 0.0;
    }
    intent.mouse_yaw + intent.turn * TURN_SPEED * dt + slice
}

/// The frame's pitch: the player's tilt first (it stops a return to level), then Home or the
/// Level button, then the return to level a step began, eased, or at once under reduced motion.
fn pitch(view: &mut View, intent: &Intent, dt: f32, snap: bool) {
    let tilt = intent.mouse_pitch + intent.tilt * TURN_SPEED * dt;
    if tilt != 0.0 {
        view.pitch = clamp_pitch(view.pitch + tilt);
        view.levelling = false;
    }
    if intent.level {
        view.pitch = 0.0;
        view.levelling = false;
    }
    if view.levelling {
        view.pitch = level(view.pitch, dt, snap);
        view.levelling = view.pitch != 0.0;
    }
}

fn advance(
    time: Res<Time>,
    current: Res<Current>,
    mut session: ResMut<Session>,
    mut intent: ResMut<Intent>,
    mut view: ResMut<View>,
) {
    let dt = time.delta_secs().min(MAX_DT);
    let snap = current.0.reduced_motion;
    let session = &mut *session;
    if view.seen != Some((session.views.position.map, session.pose)) {
        view.pitch = 0.0;
        view.levelling = false;
    }
    let terrain_minutes = session
        .data
        .maps
        .get(&session.views.position.map)
        .and_then(|m| {
            let p = session.views.position;
            m.cell(p.level, p.x, p.y).map(|c| m.terrain(c).step_minutes)
        })
        .unwrap_or(1)
        .max(1);
    #[allow(clippy::cast_precision_loss)]
    let walk = BASE_SPEED / terrain_minutes as f32;
    // A run is the walk, faster (owner, 2026-11-27: "no fatigue or mechanical change, just a
    // temporal adjustment"): each step still costs its minutes in the engine.
    let speed = if intent.running() {
        walk * f32::from(current.0.run_speed) / 100.0
    } else {
        walk
    };
    // A jump lifts the eye and nothing else; under reduced motion there is none.
    view.jump = match view.jump {
        Some(since) => crate::look::jump_on(since, dt),
        None => (intent.jump && !snap).then_some(0.0),
    };
    let yaw = yaw_delta(&mut intent, dt, snap);
    if session.views.fallen() {
        // The notice offers a restart; a fallen party does not walk on.
        intent.motion = Motion::default();
    }
    let from = session.pose;
    let to = integrate(from, intent.motion, yaw, speed, dt);
    let out = session
        .binder
        .advance(&mut session.world, &session.data, from, to);
    let mut pose = out.pose.unwrap_or(to);
    if intent.motion.is_idle() && session.world.exploring_at(&session.data).is_some() {
        pose = ease(
            pose,
            session.binder.settle(&session.world, &session.data, pose),
            dt,
            snap,
        );
    }
    session.pose = pose;
    session.note(&out.events);
    let stepped = out.events.iter().any(|e| matches!(e, Event::Moved { .. }));
    if stepped && current.0.level_on_step.levels(intent.looking) {
        view.levelling = true;
    }
    pitch(&mut view, &intent, dt, snap);
    view.seen = Some((session.views.position.map, session.pose));
    // The mirror holds the pose at a cliff before the engine hears of a step, so the hold is
    // named with the line a step into it would give.
    // A hook's refusal is held the same way and is said in the hook's own words.
    match out.bumped {
        Some(Hold::Blocked(reason @ BlockReason::Cliff)) => {
            session.note(&[Event::Blocked { reason }]);
        }
        Some(Hold::Refused(why)) => session.say(super::text::refusal(&session.data, &why)),
        _ => {}
    }
    *intent = Intent {
        pending_turn: intent.pending_turn,
        run_lock: intent.run_lock,
        looking: intent.looking,
        resume: intent.resume,
        ..Intent::default()
    };
}

/// Move the pose toward the settled pose at walking pace, so a stop near a boundary eases in; at
/// once under reduced motion (`snap`).
fn ease(pose: Pose, target: Pose, dt: f32, snap: bool) -> Pose {
    let (dx, dz) = (target.x - pose.x, target.z - pose.z);
    let len = dx.hypot(dz);
    let step = BASE_SPEED * 0.5 * dt;
    if snap || len <= step {
        return target;
    }
    Pose {
        x: pose.x + dx / len * step,
        z: pose.z + dz / len * step,
        yaw: pose.yaw,
    }
}

#[cfg(test)]
mod tests {
    use super::{FRAC_PI_2, Intent, LookInput, Pose, Resume, ease, look, yaw_delta};

    #[test]
    fn reduced_motion_turns_a_quarter_in_one_frame_and_the_eased_turn_does_not() {
        let mut eased = Intent {
            pending_turn: FRAC_PI_2,
            ..Intent::default()
        };
        let first = yaw_delta(&mut eased, 1.0 / 60.0, false);
        assert!(first < FRAC_PI_2 * 0.1, "a slice: {first}");
        assert!(eased.pending_turn > 0.0, "the rest still to turn");
        let mut snapped = Intent {
            pending_turn: -FRAC_PI_2,
            ..Intent::default()
        };
        let all = yaw_delta(&mut snapped, 1.0 / 60.0, true);
        assert!((all + FRAC_PI_2).abs() < 1e-6, "the whole quarter: {all}");
        assert_eq!(snapped.pending_turn, 0.0);
    }

    #[test]
    fn reduced_motion_settles_onto_the_cell_at_once() {
        let at = Pose {
            x: 0.0,
            z: 0.0,
            yaw: 0.3,
        };
        let cell = Pose {
            x: 0.4,
            z: 0.0,
            yaw: 0.3,
        };
        assert_eq!(ease(at, cell, 1.0 / 60.0, true), cell);
        let eased = ease(at, cell, 1.0 / 60.0, false);
        assert!(
            eased.x > 0.0 && eased.x < 0.4,
            "part of the way: {}",
            eased.x
        );
    }

    fn click(over_button: bool) -> LookInput {
        LookInput {
            left_click: true,
            over_button,
            ..LookInput::default()
        }
    }

    const BARE: LookInput = LookInput {
        left_click: false,
        over_button: false,
        release: false,
        panel: false,
    };
    const PANEL: LookInput = LookInput {
        panel: true,
        ..BARE
    };
    const RELEASE: LookInput = LookInput {
        release: true,
        ..BARE
    };

    #[test]
    fn a_left_click_in_the_view_toggles_mouse_look() {
        assert_eq!(look(false, Resume::No, click(false)), (true, Resume::No));
        assert_eq!(
            look(true, Resume::No, click(false)),
            (false, Resume::No),
            "and off again, for good"
        );
        assert_eq!(
            look(false, Resume::No, click(true)),
            (false, Resume::No),
            "a click on a button is the button's"
        );
        assert_eq!(look(true, Resume::No, BARE), (true, Resume::No));
        assert_eq!(look(false, Resume::No, BARE), (false, Resume::No));
    }

    #[test]
    fn a_screen_borrows_the_pointer_and_the_look_comes_back() {
        // A screen opened by itself (a key of its own, a find, a fight).
        assert_eq!(look(true, Resume::No, PANEL), (false, Resume::Yes));
        assert_eq!(look(false, Resume::Yes, PANEL), (false, Resume::Yes));
        assert_eq!(look(false, Resume::Yes, BARE), (true, Resume::No));
        // A screen over a view that was not looking gives nothing back.
        assert_eq!(look(false, Resume::No, PANEL), (false, Resume::No));
        // A click with the panel up does not turn looking on.
        let pressed = LookInput {
            panel: true,
            ..click(false)
        };
        assert_eq!(look(false, Resume::No, pressed), (false, Resume::No));
        assert_eq!(look(false, Resume::Yes, pressed), (false, Resume::Yes));
    }

    #[test]
    fn a_release_key_lends_the_pointer_only_when_a_screen_follows() {
        assert_eq!(look(true, Resume::No, RELEASE), (false, Resume::Pending));
        assert_eq!(look(false, Resume::No, RELEASE), (false, Resume::No));
        // The screen the key opened is seen the frame after.
        assert_eq!(look(false, Resume::Pending, PANEL), (false, Resume::Yes));
        // No screen came: the key was a plain release.
        assert_eq!(look(false, Resume::Pending, BARE), (false, Resume::No));
        // A click on a thing in reach while looking is the thing's: the look goes on, and a
        // screen it opens borrows the pointer the frame after as any screen does.
        assert_eq!(look(true, Resume::No, click(true)), (true, Resume::No));
        assert_eq!(look(true, Resume::No, PANEL), (false, Resume::Yes));
        // The look back and a key in one frame: lent again.
        assert_eq!(look(false, Resume::Yes, RELEASE), (false, Resume::Pending));
        // And a click in that frame turns it off for good.
        assert_eq!(look(false, Resume::Yes, click(false)), (false, Resume::No));
    }
}
