//! The pointer goes to what a member noticed (owner, 2026-11-28; universal hooks, step 6): the
//! shell's half of `crate::attend`. Each find the session took in is shown in turn while the
//! party explores with no screen up: the place of the thing is worked out afresh every frame, so
//! the pointer stays on it while the party walks or turns, and `shell/cursor.rs` draws the
//! pointer there instead of at the mouse. A box centred on the find says who noticed and what
//! (owner, 2026-12-01): it outlives the pointer's visit, fades with time and with the distance
//! walked as the outcome notice does, and its border pulses to neon yellow, as does the border
//! of that member's row in the party column. On real time, as the pointer's rings are. Nothing
//! is held: the party moves as before.

use super::VectorSet;
use super::aim::{Floor, eye_of};
use super::cursor::Pointer;
use super::editor::Editing;
use super::movement::{Intent, View};
use super::screen::Screens;
use super::screen_draw::Side;
use super::session::Session;
use super::settings::Current;
use super::theme::{Edge, Theme};
use crate::aim::Aim;
use crate::attend::{self, Attention, Phase, Saying, Sight, Way};
use crate::cursor;
use crate::screen::ControlId;
use crate::screen::actions::pointable;
use crate::shapes::Body;
use crate::style::POINTER_OUTER;
use crate::style::Role;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use omnis_sim::omnis_core::CharacterId;

/// The pointer away from the mouse, if it is, and what is said of the newest find.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Attending {
    /// The find the pointer is away for.
    pub now: Option<Attention>,
    /// Where the pointer is drawn for it, in the window's logical pixels.
    pub at: Option<(f32, f32)>,
    /// Whether the pointer rests on the thing (it is neither on its way nor coming back).
    pub resting: bool,
    /// The thing, while the pointer rests on it and it is in reach and offers something: a
    /// left click acts on it (`shell/aim.rs`), wherever the mouse is. At any other time a click
    /// goes where the mouse is (owner, 2026-12-01).
    pub thing: Option<Aim>,
    /// What is said of the newest find: the box, which outlives the pointer's visit.
    pub said: Option<Saying>,
    /// Where that find is on the screen, and which way when it is out of the view.
    pub sight: Option<Sight>,
    /// How opaque the box is, 0 to 1.
    pub alpha: f32,
    /// How far toward neon yellow the borders are, 0 to 1.
    pub glow: f32,
}

impl Attending {
    /// The member whose find is said, and which way it lies when it is out of the view: their
    /// row of the party column pulses and carries the arrow.
    #[must_use]
    pub fn speaker(&self) -> Option<(CharacterId, Option<Way>)> {
        let by = self.said.as_ref()?.found.by?;
        Some((by, self.sight.and_then(|s| s.way)))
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
    // The next find leaves from where the pointer is drawn now, and is what is said from now.
    let here = (session.pose.x, session.pose.z);
    let (mut now, mut said) = (attending.now.clone(), attending.said.clone());
    if now.is_none() && !session.noticed.is_empty() {
        let from = (seen.pointer.as_deref().and_then(|p| p.at))
            .or(home)
            .unwrap_or((size.0 / 2.0, size.1 / 2.0));
        let found = session.noticed.remove(0);
        said = Some(Saying::new(found.clone(), here));
        now = Some(Attention::new(found, from));
    }
    let Some(mut said) = said else {
        return none;
    };
    let data = &session.data;
    // The thing as it is drawn; one on another map or level, or gone, is not shown.
    let seen_thing = (said.found.map == pos.map)
        .then(|| {
            let ground = floor.of(data.maps.get(&pos.map)?, pos.map, pos.level);
            let (objects, _) = session.world.objects_on(data, pos.map, pos.level);
            let o = objects.iter().find(|o| o.object == said.found.object)?;
            let eye = eye_of(session.pose, &seen.view, ground);
            let body = Body::of(o.x, o.y, o.pos, o.facing, &o.look, ground);
            let reach = !pointable(&session.views.objects, vec![o.clone()]).is_empty();
            let thing = reach.then(|| Aim::Object {
                object: o.object.clone(),
                at: (o.x, o.y),
            });
            Some((attend::sight(&eye, size, &body), thing))
        })
        .flatten();
    let Some((sight, thing)) = seen_thing else {
        return none;
    };
    let still = seen.current.as_deref().is_some_and(|c| c.0.reduced_motion);
    let dt = seen.time.delta_secs();
    said.tick(dt);
    let alpha = said.alpha(here);
    let mut next = Attending {
        sight: Some(sight),
        alpha,
        glow: attend::pulse(seen.time.elapsed_secs(), still),
        ..none.clone()
    };
    if let Some(mut now) = now {
        now.tick(dt, drift);
        next.at = now.place(sight.at, home, still);
        let phase = now.phase(still);
        // A left click sends the pointer back; it is the thing's only while `thing` says so.
        if (seen.buttons.as_deref()).is_some_and(|b| b.just_pressed(MouseButton::Left)) {
            now.release();
        }
        if phase != Phase::Over {
            next.resting = phase == Phase::Resting;
            next.thing = thing.filter(|_| next.resting);
            next.now = Some(now);
        }
    }
    if next.now.is_none() && alpha <= 0.0 {
        return none;
    }
    next.said = Some(said);
    next
}

/// The box on the find: who noticed, and what they say.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    /// The point the box is centred on: a node of no size at the find, its one child the box.
    Anchor,
    /// The box itself.
    Panel,
    /// The member's name, its heading; empty for a spell's find.
    Name,
    /// The words.
    Words,
}

/// The widest the box stands, in pixels.
pub const SAID_WIDTH: f32 = 320.0;

/// Half the room kept for the box's height when it is held on the screen, in pixels.
const SAID_HALF_HEIGHT: f32 = 36.0;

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
            TextLayout::justify(Justify::Center),
            Pickable::IGNORE,
        )
    };
    commands
        .spawn((
            Said::Anchor,
            // No size of its own: its child, centred, spreads evenly about this point.
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(0.0),
                height: Val::Px(0.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_children(|anchor| {
            anchor
                .spawn((
                    Said::Panel,
                    Node {
                        max_width: Val::Px(SAID_WIDTH),
                        flex_shrink: 0.0,
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                        ..default()
                    },
                    BorderColor::all(Color::NONE),
                    BackgroundColor(Color::NONE),
                    Pickable::IGNORE,
                ))
                .with_children(|panel| {
                    panel.spawn(line(Said::Name, 16.0));
                    panel.spawn(line(Said::Words, 18.0));
                });
        });
}

/// The borders' colour: the interface's, `glow` of the way to neon yellow.
fn pulsed(base: Color, glow: f32) -> Color {
    base.mix(&Color::srgb_from_array(POINTER_OUTER), glow)
}

/// The anchor: where the box is centred, and whether it is shown.
type Anchor = (&'static Said, &'static mut Node, &'static mut Visibility);

/// The box's own colours.
type Panel = (
    &'static Said,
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

/// The window, the theme and the interface's scale, for the box.
#[derive(bevy::ecs::system::SystemParam)]
struct Screen<'w, 's> {
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    theme: Option<Res<'w, Theme>>,
    ui: Option<Res<'w, UiScale>>,
}

/// The box on the find while something is said: the member's name over their words, its border
/// pulsing to neon yellow, all of it faded as the saying is. It takes no click.
fn say(
    attending: Res<Attending>,
    session: Option<Res<Session>>,
    screen: Screen,
    mut anchor: Query<Anchor, Without<Text>>,
    mut panel: Query<Panel, Without<Text>>,
    mut lines: Query<Lines>,
) {
    let said = || {
        let (saying, sight) = (attending.said.as_ref()?, attending.sight?);
        let (session, window) = (session.as_deref()?, screen.windows.single().ok()?);
        let name = saying.found.by.map(|by| session.names.member(by));
        let thing = session.names.object(&session.data, &saying.found.object);
        let half = (SAID_WIDTH / 2.0, SAID_HALF_HEIGHT);
        let at = attend::centred(sight.at, (window.width(), window.height()), half);
        Some((name, attend::words(saying.found.how, &thing), at))
    };
    let said = said().filter(|_| attending.alpha > 0.0);
    let theme = screen.theme.as_deref().copied().unwrap_or_default();
    let alpha = attending.alpha;
    // A node's lengths are multiplied by the interface scale; the pointer's place is not.
    let scale = screen.ui.as_deref().map_or(1.0, |u| u.0).max(f32::EPSILON);
    for (part, mut node, mut visibility) in &mut anchor {
        if *part != Said::Anchor {
            continue;
        }
        let Some((_, _, at)) = &said else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Visible);
        let place = (Val::Px(at.0 / scale), Val::Px(at.1 / scale));
        if (node.left, node.top) != place {
            (node.left, node.top) = place;
        }
    }
    if said.is_none() {
        return;
    }
    for (part, mut border, mut back) in &mut panel {
        if *part == Said::Panel {
            let edge = pulsed(theme.colour(Role::Interface), attending.glow);
            *border = BorderColor::all(edge.with_alpha(alpha));
            back.0 = theme.shade(0).with_alpha(alpha);
        }
    }
    for (part, mut text, mut tint, mut node) in &mut lines {
        let Some((name, words, _)) = &said else {
            continue;
        };
        let (line, role) = match part {
            Said::Name => (name.clone().unwrap_or_default(), Role::Title),
            Said::Words => (words.clone(), Role::Interface),
            Said::Anchor | Said::Panel => continue,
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
        tint.0 = theme.colour(role).with_alpha(alpha);
    }
}

/// The border of the speaking member's row of the party column pulses as the box's does, and
/// is the theme's again once nothing is said.
fn glow_row(
    attending: Res<Attending>,
    theme: Option<Res<Theme>>,
    mut rows: Query<(&Side, &Edge, &mut BorderColor)>,
    mut lit: Local<bool>,
) {
    let speaker = attending.speaker().map(|(by, _)| by);
    if speaker.is_none() && !*lit {
        return;
    }
    *lit = speaker.is_some();
    let theme = theme.map(|t| *t).unwrap_or_default();
    for (side, edge, mut border) in &mut rows {
        let ControlId::Member(member) = side.0 else {
            continue;
        };
        let own = theme.colour(edge.0);
        let colour = if speaker == Some(member) {
            pulsed(own, attending.glow)
        } else {
            own
        };
        let colour = BorderColor::all(colour.with_alpha(border.top.alpha()));
        if *border != colour {
            *border = colour;
        }
    }
}

/// Registers the travel ahead of the aim, which reads it, the box after it and the row's
/// pulse after the column is drawn.
pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Attending>()
        .add_systems(Startup, spawn)
        .add_systems(
            Update,
            (
                attend.before(super::aim::aim).before(VectorSet::Grab),
                say.after(attend),
                glow_row.after(attend).after(super::roster::paint),
            ),
        );
}
