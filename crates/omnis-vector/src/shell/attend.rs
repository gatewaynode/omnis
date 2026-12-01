//! The pointer goes to what a member noticed (owner, 2026-11-28; universal hooks, step 6): the
//! shell's half of `crate::attend`. Each find the session took in is shown in turn while the
//! party explores with no screen up: the place of the thing is worked out afresh every frame, so
//! the pointer stays on it while the party walks or turns, and `shell/cursor.rs` draws the
//! pointer there instead of at the mouse. On real time, as the pointer's rings are. Nothing is
//! held: the party moves as before.

use super::VectorSet;
use super::aim::{Floor, eye_of};
use super::cursor::Pointer;
use super::editor::Editing;
use super::movement::{Intent, View};
use super::screen::Screens;
use super::session::Session;
use super::settings::Current;
use crate::attend::{self, Attention, Phase};
use crate::cursor;
use crate::shapes::Body;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

/// The pointer away from the mouse, if it is.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Attending {
    /// The find being shown.
    pub now: Option<Attention>,
    /// Where the pointer is drawn for it, in the window's logical pixels.
    pub at: Option<(f32, f32)>,
    /// Whether the pointer rests on the thing (it is neither on its way nor coming back).
    pub resting: bool,
}

/// What the travel reads.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Seen<'w, 's> {
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    session: Option<ResMut<'w, Session>>,
    view: Res<'w, View>,
    intent: Res<'w, Intent>,
    editing: Option<Res<'w, Editing>>,
    screens: Option<Res<'w, Screens>>,
    current: Option<Res<'w, Current>>,
    pointer: Option<Res<'w, Pointer>>,
    motion: Option<Res<'w, AccumulatedMouseMotion>>,
    time: Res<'w, Time<Real>>,
}

/// How far the mouse moved this frame: what the window was told of its movement (all there is
/// while the mouse looks and the pointer is locked), or else how far the pointer is from where
/// it was a frame ago.
fn moved(seen: &Seen, mouse: Option<(f32, f32)>, last: Option<(f32, f32)>) -> (f32, f32) {
    let told = seen.motion.as_deref().map_or(Vec2::ZERO, |m| m.delta);
    if told != Vec2::ZERO {
        return (told.x, told.y);
    }
    match (mouse, last) {
        (Some(now), Some(then)) => (now.0 - then.0, now.1 - then.1),
        _ => (0.0, 0.0),
    }
}

/// The find shown this frame and where the pointer is for it.
pub(super) fn attend(
    mut seen: Seen,
    mut attending: ResMut<Attending>,
    mut floor: Local<Floor>,
    mut last: Local<Option<(f32, f32)>>,
) {
    let size = seen.windows.single().ok().map(|w| (w.width(), w.height()));
    let mouse = (seen.windows.single().ok()).and_then(|w| w.cursor_position().map(|p| (p.x, p.y)));
    let drift = moved(&seen, mouse, *last);
    *last = mouse;
    let next = shown(&mut seen, &attending, size, mouse, drift, &mut floor);
    if *attending != next {
        *attending = next;
    }
}

/// [`attend`]'s answer: nothing while a screen is up, in a fight or in the editor, when the
/// finds waiting are forgotten (they stay lines of the log).
fn shown(
    seen: &mut Seen,
    attending: &Attending,
    size: Option<(f32, f32)>,
    mouse: Option<(f32, f32)>,
    drift: (f32, f32),
    floor: &mut Floor,
) -> Attending {
    let none = Attending::default();
    let (Some(session), Some(size)) = (seen.session.as_deref_mut(), size) else {
        return none;
    };
    let top = (seen.screens.as_deref()).and_then(|s| s.nav.top(Some(&session.views)));
    let pos = session.world.exploring_at(&session.data);
    // A fight is not exploring, so `pos` covers it.
    let (Some(pos), None, None) = (pos, top, seen.editing.as_deref()) else {
        session.noticed.clear();
        return none;
    };
    let looking = seen.intent.looking;
    let home = cursor::place(mouse, size, looking);
    // The next find leaves from where the pointer is drawn now.
    let mut now = match attending.now.clone() {
        Some(now) => now,
        None if session.noticed.is_empty() => return none,
        None => {
            let from = (seen.pointer.as_deref().and_then(|p| p.at))
                .or(home)
                .unwrap_or((size.0 / 2.0, size.1 / 2.0));
            Attention::new(session.noticed.remove(0), from)
        }
    };
    let data = &session.data;
    // The thing as it is drawn; one on another map or level, or gone, is not shown.
    let body = (now.found.map == pos.map)
        .then(|| {
            let ground = floor.of(data.maps.get(&pos.map)?, pos.map, pos.level);
            let (objects, _) = session.world.objects_on(data, pos.map, pos.level);
            let o = objects.iter().find(|o| o.object == now.found.object)?;
            let eye = eye_of(session.pose, &seen.view, ground);
            let body = Body::of(o.x, o.y, o.pos, o.facing, &o.look, ground);
            Some(attend::target(&eye, size, &body))
        })
        .flatten();
    let Some(target) = body else {
        return none;
    };
    let still = seen.current.as_deref().is_some_and(|c| c.0.reduced_motion);
    now.tick(seen.time.delta_secs(), drift);
    let at = now.place(target, home, still);
    match now.phase(still) {
        Phase::Over => none,
        phase => Attending {
            at,
            resting: phase == Phase::Resting,
            now: Some(now),
        },
    }
}

/// Registers the travel ahead of the aim, which reads it.
pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Attending>().add_systems(
        Update,
        attend.before(super::aim::aim).before(VectorSet::Grab),
    );
}
