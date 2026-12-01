//! The pointer the client draws (owner, 2026-11-27; `crate::cursor` has the shapes and the
//! rules). The system's pointer is hidden over the window, always, and three pictures stand in
//! one small node above every other: the plain circle and dot in the interface's colour, and the
//! indicator's two rings, the inner blue and the outer yellow, turned from real time so they
//! spin while the game is held. The node ignores the pointer, so what is under it is still
//! pressed. While the mouse looks a veil under it takes the picking (`Veil`). Headless-safe: with no images the node is placed and its parts shown or hidden all
//! the same, which is what the tests read.

use super::VectorSet;
use super::aim::Aimed;
use super::combat::FightScreen;
use super::controls::{Over, over_control};
use super::movement::Intent;
use super::settings::Current;
use super::theme::Theme;
use crate::cursor::{self, INNER, OUTER, SIDE, Shape, Under};
use crate::style::{POINTER_INNER, POINTER_OUTER, Role};
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::window::{CursorOptions, PrimaryWindow};

/// The pointer as drawn this frame.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct Pointer {
    /// Its shape.
    pub shape: Shape,
    /// Its centre in the window's logical pixels; `None` when it is outside the window.
    pub at: Option<(f32, f32)>,
    /// The rings' angles, radians clockwise: the inner's, then the outer's.
    pub turn: (f32, f32),
    /// Seconds of real time the rings have turned for.
    secs: f32,
}

/// The pointer's node: it follows the pointer and holds the three parts.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointerNode;

/// One picture of the pointer.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The circle and its dot.
    Plain,
    /// The indicator's inner ring.
    Inner,
    /// The indicator's outer ring.
    Outer,
}

impl Part {
    /// Whether this part is shown for `shape`.
    #[must_use]
    pub fn of(self, shape: Shape) -> bool {
        (self == Part::Plain) == (shape == Shape::Plain)
    }
}

/// Above every screen, panel and tip.
const POINTER_Z: i32 = i32::MAX;

/// What stands between the system's pointer and the interface while the mouse looks (the
/// owner's report, 2026-11-28). The system's pointer is hidden then and rests wherever it was;
/// ours is the middle of the view. Without this a click meant for the thing at the middle
/// pressed the control the hidden pointer rested on (the log opened), and that control's tip and
/// highlight showed. The veil covers the window under the drawn pointer and takes the picking,
/// so no control is hovered or pressed until the look ends.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Veil;

fn spawn(mut commands: Commands) {
    let part = |part: Part| {
        (
            part,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            UiTransform::IDENTITY,
            Visibility::Hidden,
            Pickable::IGNORE,
        )
    };
    commands
        .spawn((
            PointerNode,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(SIDE),
                height: Val::Px(SIDE),
                ..default()
            },
            GlobalZIndex(POINTER_Z),
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_children(|node| {
            node.spawn(part(Part::Plain));
            node.spawn(part(Part::Inner));
            node.spawn(part(Part::Outer));
        });
}

fn spawn_veil(mut commands: Commands) {
    commands.spawn((
        Veil,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        GlobalZIndex(POINTER_Z - 1),
        Visibility::Hidden,
        Pickable::default(),
    ));
}

/// The veil is up exactly while the mouse looks.
fn veil(intent: Option<Res<Intent>>, mut veils: Query<&mut Visibility, With<Veil>>) {
    let up = if intent.is_some_and(|i| i.looking) {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for mut visibility in &mut veils {
        visibility.set_if_neq(up);
    }
}

/// The system's pointer is never shown over the window: ours is.
fn hide(mut options: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    for mut options in &mut options {
        if options.visible {
            options.visible = false;
        }
    }
}

/// What the pointer reads.
#[derive(bevy::ecs::system::SystemParam)]
struct Seen<'w, 's> {
    window: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    controls: Over<'w, 's>,
    intent: Option<Res<'w, Intent>>,
    aimed: Option<Res<'w, Aimed>>,
    fight: Option<Res<'w, FightScreen>>,
    attending: Option<Res<'w, super::attend::Attending>>,
    current: Option<Res<'w, Current>>,
    time: Res<'w, Time<Real>>,
}

/// The shape, the place and the rings' angles of this frame.
fn track(seen: Seen, mut pointer: ResMut<Pointer>) {
    let looking = seen.intent.as_deref().is_some_and(|i| i.looking);
    let shape = cursor::shape(Under {
        control: over_control(&seen.controls),
        thing: seen.aimed.as_deref().is_some_and(|a| a.0.is_some()),
        target: seen.fight.as_deref().is_some_and(|f| f.hover.is_some()),
        looking,
    });
    let at = seen.window.single().ok().and_then(|window| {
        cursor::place(
            window.cursor_position().map(|p| (p.x, p.y)),
            (window.width(), window.height()),
            looking,
        )
    });
    // Away from the mouse for what a member noticed, it is the turning rings there.
    let (at, shape) = match seen.attending.as_deref().and_then(|a| a.at) {
        Some(away) => (Some(away), Shape::Indicator),
        None => (at, shape),
    };
    let secs = pointer.secs + seen.time.delta_secs();
    let still = seen.current.as_deref().is_some_and(|c| c.0.reduced_motion);
    let next = Pointer {
        shape,
        at,
        turn: cursor::turn(secs, still),
        secs,
    };
    if *pointer != next {
        *pointer = next;
    }
}

/// The pointer's own node, apart from its parts.
type Whole = (With<PointerNode>, Without<Part>);

/// The node at the pointer, the parts of its shape shown and the rings turned.
fn show(
    pointer: Res<Pointer>,
    ui: Option<Res<UiScale>>,
    mut node: Query<(&mut Node, &mut Visibility), Whole>,
    mut parts: Query<(&Part, &mut Visibility, &mut UiTransform)>,
) {
    if !pointer.is_changed() {
        return;
    }
    // A node's lengths are multiplied by the interface scale; the pointer's place is not.
    let scale = ui.map_or(1.0, |u| u.0).max(f32::EPSILON);
    for (mut node, mut visibility) in &mut node {
        let shown = match pointer.at {
            Some((x, y)) => {
                let (left, top) = (
                    Val::Px(x / scale - SIDE / 2.0),
                    Val::Px(y / scale - SIDE / 2.0),
                );
                if (node.left, node.top) != (left, top) {
                    (node.left, node.top) = (left, top);
                }
                Visibility::Visible
            }
            None => Visibility::Hidden,
        };
        visibility.set_if_neq(shown);
    }
    for (part, mut visibility, mut transform) in &mut parts {
        visibility.set_if_neq(if part.of(pointer.shape) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let angle = match part {
            Part::Plain => 0.0,
            Part::Inner => pointer.turn.0,
            Part::Outer => pointer.turn.1,
        };
        let rotation = Rot2::radians(angle);
        if transform.rotation != rotation {
            transform.rotation = rotation;
        }
    }
}

/// A picture as an image that turns smoothly.
fn image(raster: &crate::raster::Raster) -> Image {
    let mut image = super::minimap::image(raster);
    image.sampler = ImageSampler::linear();
    image
}

/// The pictures, drawn at the window's own pixels whenever the interface scale or the screen's
/// changes, and tinted: the plain one in the theme's interface colour, the rings in their own.
fn paint(
    mut commands: Commands,
    images: Option<ResMut<Assets<Image>>>,
    window: Query<&Window, With<PrimaryWindow>>,
    ui: Option<Res<UiScale>>,
    theme: Option<Res<Theme>>,
    mut parts: Query<(Entity, &Part, Option<&mut ImageNode>)>,
    mut drawn: Local<u32>,
) {
    let (Some(mut images), Ok(window)) = (images, window.single()) else {
        return;
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let px = (SIDE * ui.map_or(1.0, |u| u.0) * window.scale_factor())
        .round()
        .max(1.0) as u32;
    let theme = theme.map(|t| *t).unwrap_or_default();
    let redraw = *drawn != px;
    *drawn = px;
    for (entity, part, node) in &mut parts {
        let colour = match part {
            Part::Plain => theme.colour(Role::Interface),
            Part::Inner => Color::srgb_from_array(POINTER_INNER),
            Part::Outer => Color::srgb_from_array(POINTER_OUTER),
        };
        match node {
            Some(mut node) if !redraw => {
                if node.color != colour {
                    node.color = colour;
                }
            }
            _ => {
                let raster = match part {
                    Part::Plain => cursor::plain(px),
                    Part::Inner => cursor::ring(px, &INNER),
                    Part::Outer => cursor::ring(px, &OUTER),
                };
                let handle = images.add(image(&raster));
                commands
                    .entity(entity)
                    .insert(ImageNode::new(handle).with_color(colour));
            }
        }
    }
}

/// The pointer, on every screen: the title, the game, the fight and the editor.
pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Pointer>()
        .add_systems(Startup, (spawn, spawn_veil))
        .add_systems(
            Update,
            (
                hide,
                veil.after(VectorSet::Grab),
                (track, show, paint).chain().after(VectorSet::Grab),
            ),
        );
}
