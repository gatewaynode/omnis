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
use super::theme::Theme;
use crate::aim::Aim;
use crate::attend::{self, Attention, Phase};
use crate::cursor;
use crate::screen::actions::pointable;
use crate::shapes::Body;
use crate::style::Role;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use omnis_sim::omnis_core::CharacterId;

/// The pointer away from the mouse, if it is.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Attending {
    /// The find being shown.
    pub now: Option<Attention>,
    /// Where the pointer is drawn for it, in the window's logical pixels.
    pub at: Option<(f32, f32)>,
    /// Whether the pointer rests on the thing (it is neither on its way nor coming back).
    pub resting: bool,
    /// The thing, while the pointer rests on it and it is in reach and offers something: a
    /// left click acts on it (`shell/aim.rs`), wherever the mouse is.
    pub thing: Option<Aim>,
}

impl Attending {
    /// The member whose find is shown: their row of the party column is marked.
    #[must_use]
    pub fn speaker(&self) -> Option<CharacterId> {
        self.now.as_ref().and_then(|a| a.found.by)
    }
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
    buttons: Option<Res<'w, ButtonInput<MouseButton>>>,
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
            let reach = !pointable(&session.views.objects, vec![o.clone()]).is_empty();
            let thing = reach.then(|| Aim::Object {
                object: o.object.clone(),
                at: (o.x, o.y),
            });
            Some((attend::target(&eye, size, &body), thing))
        })
        .flatten();
    let Some((target, thing)) = body else {
        return none;
    };
    let still = seen.current.as_deref().is_some_and(|c| c.0.reduced_motion);
    now.tick(seen.time.delta_secs(), drift);
    let at = now.place(target, home, still);
    let phase = now.phase(still);
    // A left click is the thing's this frame (the aim reads `thing`) and sends the pointer back.
    if (seen.buttons.as_deref()).is_some_and(|b| b.just_pressed(MouseButton::Left)) {
        now.release();
    }
    match phase {
        Phase::Over => none,
        phase => Attending {
            at,
            resting: phase == Phase::Resting,
            thing: thing.filter(|_| phase == Phase::Resting),
            now: Some(now),
        },
    }
}

/// The box beside the pointer: who noticed, and what they say.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    /// The box itself.
    Panel,
    /// The member's name, its heading; empty for a spell's find.
    Name,
    /// The words.
    Words,
}

/// The widest the box stands, in pixels.
const SAID_WIDTH: f32 = 320.0;

fn spawn(mut commands: Commands) {
    let line = |part: Said, size: f32| {
        (
            part,
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(Color::NONE),
            Pickable::IGNORE,
        )
    };
    commands
        .spawn((
            Said::Panel,
            Node {
                position_type: PositionType::Absolute,
                max_width: Val::Px(SAID_WIDTH),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(Val::Px(1.0)),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                ..default()
            },
            BorderColor::all(Color::NONE),
            BackgroundColor(Color::NONE),
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_children(|panel| {
            panel.spawn(line(Said::Name, 16.0));
            panel.spawn(line(Said::Words, 18.0));
        });
}

/// The box's own node.
type Panel = (
    &'static mut Node,
    &'static mut Visibility,
    &'static mut BorderColor,
    &'static mut BackgroundColor,
);

/// The box's lines.
type Lines = (
    &'static Said,
    &'static mut Text,
    &'static mut TextColor,
    &'static mut Node,
);

/// The box beside the pointer while it is away: the member's name over their words, bordered
/// in the caution's colour so it stands out from the interface. It takes no click.
fn say(
    attending: Res<Attending>,
    session: Option<Res<Session>>,
    theme: Option<Res<Theme>>,
    ui: Option<Res<UiScale>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut panel: Query<Panel, (With<Said>, Without<Text>)>,
    mut lines: Query<Lines>,
) {
    let said = || {
        let (now, at) = (attending.now.as_ref()?, attending.at?);
        let (session, window) = (session.as_deref()?, windows.single().ok()?);
        let name = now.found.by.map(|by| session.names.member(by));
        let thing = session.names.object(&session.data, &now.found.object);
        let place = attend::beside(at, (window.width(), window.height()));
        Some((name, attend::words(now.found.how, &thing), place))
    };
    let said = said();
    let theme = theme.map(|t| *t).unwrap_or_default();
    // A node's lengths are multiplied by the interface scale; the pointer's place is not.
    let scale = ui.map_or(1.0, |u| u.0).max(f32::EPSILON);
    for (mut node, mut visibility, mut border, mut back) in &mut panel {
        let Some((_, _, place)) = &said else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Visible);
        let px = |on: bool, v: f32| if on { Val::Px(v / scale) } else { Val::Auto };
        let sides = (
            px(place.from_left, place.x),
            px(!place.from_left, place.x),
            px(place.from_top, place.y),
            px(!place.from_top, place.y),
        );
        if (node.left, node.right, node.top, node.bottom) != sides {
            (node.left, node.right, node.top, node.bottom) = sides;
        }
        *border = BorderColor::all(theme.colour(Role::Caution));
        back.0 = theme.shade(0);
    }
    for (part, mut text, mut tint, mut node) in &mut lines {
        let Some((name, words, _)) = &said else {
            continue;
        };
        let (line, role) = match part {
            Said::Name => (name.clone().unwrap_or_default(), Role::Caution),
            Said::Words => (words.clone(), Role::Interface),
            Said::Panel => continue,
        };
        // A spell's find has no heading: its line takes no room.
        let display = if line.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
        if text.0 != line {
            text.0 = line;
        }
        tint.0 = theme.colour(role);
    }
}

/// Registers the travel ahead of the aim, which reads it, and the box after it.
pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Attending>()
        .add_systems(Startup, spawn)
        .add_systems(
            Update,
            (
                attend.before(super::aim::aim).before(VectorSet::Grab),
                say.after(attend),
            ),
        );
}
