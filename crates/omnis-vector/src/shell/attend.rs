//! The pointer goes to what a member noticed (owner, 2026-11-28; universal hooks, step 6): the
//! shell's half of `crate::attend`. Each find the session took in is shown in turn while the
//! party explores with no screen up: the place of the thing is worked out afresh every frame, so
//! the pointer stays on it while the party walks or turns, and `shell/cursor.rs` draws the
//! pointer there instead of at the mouse. Every find has a box centred on it that says who
//! noticed and what (owner, 2026-12-01): it outlives the pointer's visit and does not go by
//! itself. A click on it fades it away, the settings may give it a time, and it is dropped when
//! its thing is forgotten by the party (`Event::Forgotten`), broken or gone. Its border pulses
//! to neon yellow, as does the border of that member's row in the party column. A box whose
//! find is out of the view stands at the view's edge and carries an arrow on the side the find
//! lies to (owner, 2026-12-03: the arrow by the member's row was of little use). A find made in
//! a fight or with a screen up has its box once the view is bare again. On real time, as the
//! pointer's rings are. Nothing is held: the party moves as before.

use super::VectorSet;
use super::aim::{Floor, eye_of};
use super::cursor::Pointer;
use super::editor::Editing;
use super::icons::{self, IconImages, IconOf, NeedsIcon};
use super::movement::{Intent, View};
use super::screen::Screens;
use super::screen_draw::Side;
use super::session::Session;
use super::settings::Current;
use super::theme::{Edge, Fill, Theme};
use crate::aim::Aim;
use crate::attend::{self, Attention, Found, Phase, Saying, Sight, Way};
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

/// One find's box: what is said, where its thing is on the screen now, and how opaque it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    /// What is said.
    pub saying: Saying,
    /// Where the thing is, and which way when it is out of the view; `None` while the view is
    /// not bare (a screen, a fight): the box is kept and not shown.
    pub sight: Option<Sight>,
    /// How opaque the box is, 0 to 1.
    pub alpha: f32,
}

/// The pointer away from the mouse, if it is, and what is said of each find.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Attending {
    /// The find the pointer is away for.
    pub now: Option<Attention>,
    /// The finds the pointer has yet to visit, oldest first.
    pub waiting: Vec<Found>,
    /// Where the pointer is drawn for `now`, in the window's logical pixels.
    pub at: Option<(f32, f32)>,
    /// Whether the pointer rests on the thing (it is neither on its way nor coming back).
    pub resting: bool,
    /// The thing, while the pointer rests on it and it is in reach and offers something: a
    /// left click acts on it (`shell/aim.rs`), wherever the mouse is. At any other time a click
    /// goes where the mouse is (owner, 2026-12-01).
    pub thing: Option<Aim>,
    /// What is said of each find, oldest first: the boxes, which outlive the pointer's visit.
    pub said: Vec<Told>,
    /// How far toward neon yellow the borders are, 0 to 1.
    pub glow: f32,
}

impl Attending {
    /// Each member with a find said, once: their row of the party column pulses.
    #[must_use]
    pub fn speakers(&self) -> Vec<CharacterId> {
        let mut out: Vec<CharacterId> = Vec::new();
        for by in self.said.iter().filter_map(|t| t.saying.found.by) {
            if !out.contains(&by) {
                out.push(by);
            }
        }
        out
    }

    /// The box of the object `id` is clicked away.
    pub fn dismiss(&mut self, id: &str) {
        for told in &mut self.said {
            if told.saying.found.object == id {
                told.saying.dismiss();
            }
        }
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

/// The finds said this frame and where the pointer is.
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

/// The seconds a box is shown before it fades, by the settings; `None` for never.
fn fade_after(current: Option<&Current>) -> Option<f32> {
    let secs = current.map_or(0, |c| c.0.find_fade);
    (secs > 0).then(|| f32::from(secs))
}

/// [`attend`]'s answer. With no game there is nothing. While the view is not bare (a screen, a
/// fight, the editor) the boxes are kept and not shown, a find made then gets its box and no
/// visit, and the pointer is the mouse's.
fn shown(
    seen: &mut Seen,
    attending: &Attending,
    size: Option<(f32, f32)>,
    mouse: Option<(f32, f32)>,
    drift: (f32, f32),
    floor: &mut Floor,
) -> Attending {
    let (Some(session), Some(size)) = (seen.session.as_deref_mut(), size) else {
        return Attending::default();
    };
    let top = (seen.screens.as_deref()).and_then(|s| s.nav.top(Some(&session.views)));
    let pos = session.world.exploring_at(&session.data);
    // A fight is not exploring, so `pos` covers it.
    let bare = match (pos, top, seen.editing.as_deref()) {
        (Some(pos), None, None) => Some(pos),
        _ => None,
    };
    let still = seen.current.as_deref().is_some_and(|c| c.0.reduced_motion);
    let mut next = Attending {
        waiting: attending.waiting.clone(),
        said: attending.said.clone(),
        glow: attend::pulse(seen.time.elapsed_secs(), still),
        ..Attending::default()
    };
    // Each new find is said from now, in place of what was said of the same thing before.
    for found in session.noticed.drain(..) {
        next.said
            .retain(|t| (t.saying.found.map, &t.saying.found.object) != (found.map, &found.object));
        next.said.push(Told {
            saying: Saying::new(found.clone()),
            sight: None,
            alpha: 1.0,
        });
        next.waiting.push(found);
    }
    let Some(pos) = bare else {
        next.waiting.clear();
        for told in &mut next.said {
            told.sight = None;
        }
        return next;
    };
    // Each thing as it is drawn now. One the party no longer knows (forgotten), one broken or
    // gone, or one on another map or level has nothing said of it any more.
    let data = &session.data;
    let (objects, _) = session.world.objects_on(data, pos.map, pos.level);
    let Some(map) = data.maps.get(&pos.map) else {
        return Attending::default();
    };
    let ground = floor.of(map, pos.map, pos.level);
    let eye = eye_of(session.pose, &seen.view, ground);
    let (dt, fade) = (seen.time.delta_secs(), fade_after(seen.current.as_deref()));
    let mut things: Vec<(String, Option<Aim>)> = Vec::new();
    next.said.retain_mut(|told| {
        let found = &told.saying.found;
        let drawn = (objects.iter())
            .find(|o| found.map == pos.map && o.object == found.object && !o.broken);
        let Some(o) = drawn else {
            return false;
        };
        let body = Body::of(o.x, o.y, o.pos, o.facing, &o.look, ground);
        told.sight = Some(attend::sight(&eye, size, &body));
        told.saying.tick(dt);
        told.alpha = told.saying.alpha(fade);
        let reach = !pointable(&session.views.objects, vec![o.clone()]).is_empty();
        things.push((
            o.object.clone(),
            reach.then(|| Aim::Object {
                object: o.object.clone(),
                at: (o.x, o.y),
            }),
        ));
        told.alpha > 0.0
    });
    // The pointer visits one find at a time, and only one that is still said.
    let said_of = |found: &Found| {
        (next.said.iter())
            .find(|t| t.saying.found == *found)
            .and_then(|t| t.sight)
    };
    let home = cursor::place(mouse, size, seen.intent.looking);
    let mut now = attending.now.clone();
    while now.is_none() && !next.waiting.is_empty() {
        let found = next.waiting.remove(0);
        if said_of(&found).is_some() {
            let from = (seen.pointer.as_deref().and_then(|p| p.at))
                .or(home)
                .unwrap_or((size.0 / 2.0, size.1 / 2.0));
            now = Some(Attention::new(found, from));
        }
    }
    if let Some(mut now) = now
        && let Some(sight) = said_of(&now.found)
    {
        now.tick(dt, drift);
        next.at = now.place(sight.at, home, still);
        let phase = now.phase(still);
        // A left click sends the pointer back; it is the thing's only while `thing` says so.
        if (seen.buttons.as_deref()).is_some_and(|b| b.just_pressed(MouseButton::Left)) {
            now.release();
        }
        if phase != Phase::Over {
            next.resting = phase == Phase::Resting;
            next.thing = (things.iter())
                .find(|(id, _)| *id == now.found.object)
                .and_then(|(_, thing)| thing.clone())
                .filter(|_| next.resting);
            next.now = Some(now);
        }
    }
    next
}

/// A part of a find's box.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    /// The point the box is centred on: a node of no size at the find, its one child the box.
    Anchor,
    /// The box itself: a live control, a click on it fades it away.
    Panel,
    /// The member's name, its heading; left out for a spell's find.
    Name,
    /// The line of the words, with the left arrow before them and the right arrow after.
    Line,
    /// The words.
    Words,
    /// An arrow toward a find out of the view: laid out only while the find lies that way.
    /// Left and right stand at that end of the words' line, down under it.
    Arrow(Way),
}

/// The Lucide icon of the arrow that points `way`.
#[must_use]
pub fn arrow_icon(way: Way) -> &'static str {
    match way {
        Way::Left => "arrow-left",
        Way::Right => "arrow-right",
        Way::Down => "arrow-down",
    }
}

/// Whose box an anchor is: the found object's id.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct SaidOf(pub String);

/// The widest a box stands, in pixels.
pub const SAID_WIDTH: f32 = 320.0;

/// Half the room kept for a box's height when it is held on the screen, in pixels.
const SAID_HALF_HEIGHT: f32 = 36.0;

/// An arrow's side in a box, in pixels.
const ARROW: f32 = 18.0;

/// The side of an arrow's image: twice its side in the box, so it is sharp on a dense screen.
const ARROW_IMAGE: u32 = 36;

/// Half the room a box takes, across and down, when its find lies `way`: the down arrow
/// stands under the words and makes the box that much taller.
fn half(way: Option<Way>) -> (f32, f32) {
    let under = if way == Some(Way::Down) { ARROW } else { 0.0 };
    (SAID_WIDTH / 2.0, SAID_HALF_HEIGHT + under / 2.0)
}

/// An arrow of a box, not laid out until its find lies that way. Its image is drawn white
/// and tinted by `say` every frame, so it pulses and fades as the border does.
fn arrow(way: Way, image: Handle<Image>) -> impl Bundle {
    (
        Said::Arrow(way),
        IconOf(arrow_icon(way)),
        Node {
            display: Display::None,
            width: Val::Px(ARROW),
            height: Val::Px(ARROW),
            flex_shrink: 0.0,
            ..default()
        },
        ImageNode::new(image).with_color(Color::NONE),
        Pickable::IGNORE,
    )
}

/// A box for `told`, hidden until it is placed. `image` gives the arrows' images.
fn spawn(
    commands: &mut Commands,
    id: &str,
    name: Option<String>,
    words: String,
    mut image: impl FnMut(Way) -> Handle<Image>,
) {
    let line = |part: Said, text: String, size: f32| {
        (
            part,
            Text::new(text),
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
            SaidOf(id.to_owned()),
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
                    super::controls::pressable(),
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
                    // Its shade is the theme's, whatever the fade has made of its alpha.
                    Fill::Shade(0),
                ))
                .with_children(|panel| {
                    if let Some(name) = name {
                        panel.spawn(line(Said::Name, name, 16.0));
                    }
                    let (left, right) = (image(Way::Left), image(Way::Right));
                    panel
                        .spawn((
                            Said::Line,
                            Node {
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(8.0),
                                ..default()
                            },
                            Pickable::IGNORE,
                        ))
                        .with_children(|row| {
                            row.spawn(arrow(Way::Left, left));
                            row.spawn(line(Said::Words, words, 18.0));
                            row.spawn(arrow(Way::Right, right));
                        });
                    panel.spawn(arrow(Way::Down, image(Way::Down)));
                });
        });
}

/// The borders' colour: the interface's, `glow` of the way to neon yellow.
fn pulsed(base: Color, glow: f32) -> Color {
    base.mix(&Color::srgb_from_array(POINTER_OUTER), glow)
}

/// An anchor: whose it is, where its box is centred, and whether it is shown.
type Anchor = (
    Entity,
    &'static SaidOf,
    &'static mut Node,
    &'static mut Visibility,
);

/// A box's own colours.
type Panel = (&'static mut BorderColor, &'static mut BackgroundColor);

/// An arrow of a box: which, whether it is laid out, and its tint.
type Arrow = (&'static Said, &'static mut Node, &'static mut ImageNode);

/// The window, the theme and the interface's scale, for the boxes, and the icons' images.
#[derive(bevy::ecs::system::SystemParam)]
struct Screen<'w, 's> {
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    theme: Option<Res<'w, Theme>>,
    ui: Option<Res<'w, UiScale>>,
    icons: Option<ResMut<'w, IconImages>>,
    images: Option<ResMut<'w, Assets<Image>>>,
}

impl Screen<'_, '_> {
    /// The image of the arrow that points `way`; headless, none.
    fn arrow(&mut self, way: Way) -> Handle<Image> {
        let need = NeedsIcon {
            name: arrow_icon(way),
            px: ARROW_IMAGE,
            colour: icons::CHOSEN,
        };
        match (self.icons.as_deref_mut(), self.images.as_deref_mut()) {
            (Some(icons), Some(images)) => icons.image(images, need),
            _ => Handle::default(),
        }
    }
}

/// A box for each find said: made when it is first said, centred on its find, its border
/// pulsing to neon yellow, the arrow toward a find out of the view laid out and pulsing with
/// it, faded as its saying is, hidden while the view is not bare, and taken away with its
/// saying.
#[allow(clippy::too_many_arguments)]
fn say(
    mut commands: Commands,
    attending: Res<Attending>,
    session: Option<Res<Session>>,
    mut screen: Screen,
    mut anchors: Query<Anchor, With<Said>>,
    parts: Query<&Children>,
    mut panels: Query<Panel, (With<Said>, Without<SaidOf>)>,
    mut inks: Query<(&Said, &mut TextColor)>,
    mut arrows: Query<Arrow, Without<SaidOf>>,
) {
    let theme = screen.theme.as_deref().copied().unwrap_or_default();
    let size = (screen.windows.single().ok()).map(|w| (w.width(), w.height()));
    // A node's lengths are multiplied by the interface scale; the pointer's place is not.
    let scale = screen.ui.as_deref().map_or(1.0, |u| u.0).max(f32::EPSILON);
    let mut have: Vec<&str> = Vec::new();
    for (entity, of, mut node, mut visibility) in &mut anchors {
        let Some(told) = (attending.said.iter()).find(|t| t.saying.found.object == of.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        have.push(&told.saying.found.object);
        let (Some(sight), Some(size)) = (told.sight, size) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Visible);
        let at = attend::centred(sight.at, size, half(sight.way));
        let place = (Val::Px(at.0 / scale), Val::Px(at.1 / scale));
        if (node.left, node.top) != place {
            (node.left, node.top) = place;
        }
        let edge = pulsed(theme.colour(Role::Interface), attending.glow).with_alpha(told.alpha);
        for part in parts.iter_descendants(entity) {
            if let Ok((mut border, mut back)) = panels.get_mut(part) {
                *border = BorderColor::all(edge);
                // The hover shade (`controls::shade`) sets the colour; the fade sets its alpha.
                back.0 = back.0.with_alpha(told.alpha);
            }
            if let Ok((said, mut ink)) = inks.get_mut(part) {
                let role = if *said == Said::Name {
                    Role::Title
                } else {
                    Role::Interface
                };
                ink.0 = theme.colour(role).with_alpha(told.alpha);
            }
            if let Ok((&Said::Arrow(way), mut node, mut image)) = arrows.get_mut(part) {
                let display = if sight.way == Some(way) {
                    Display::Flex
                } else {
                    Display::None
                };
                if node.display != display {
                    node.display = display;
                }
                if image.color != edge {
                    image.color = edge;
                }
            }
        }
    }
    let Some(session) = session.as_deref() else {
        return;
    };
    for told in &attending.said {
        let found = &told.saying.found;
        if !have.contains(&found.object.as_str()) {
            let name = found.by.map(|by| session.names.member(by));
            let thing = session.names.object(&session.data, &found.object);
            let words = attend::words(found.how, &thing);
            spawn(&mut commands, &found.object, name, words, |way| {
                screen.arrow(way)
            });
        }
    }
}

/// A click on a box fades it away.
fn dismiss(
    pressed: Query<&ChildOf, (super::controls::Pressing, With<Said>)>,
    anchors: Query<&SaidOf>,
    mut attending: ResMut<Attending>,
) {
    for parent in &pressed {
        if let Ok(of) = anchors.get(parent.parent()) {
            attending.dismiss(&of.0);
        }
    }
}

/// The border of each speaking member's row of the party column pulses as the boxes' do, and
/// is the theme's again once nothing of theirs is said.
fn glow_row(
    attending: Res<Attending>,
    theme: Option<Res<Theme>>,
    mut rows: Query<(&Side, &Edge, &mut BorderColor)>,
    mut lit: Local<bool>,
) {
    let speakers = attending.speakers();
    if speakers.is_empty() && !*lit {
        return;
    }
    *lit = !speakers.is_empty();
    let theme = theme.map(|t| *t).unwrap_or_default();
    for (side, edge, mut border) in &mut rows {
        let ControlId::Member(member) = side.0 else {
            continue;
        };
        let own = theme.colour(edge.0);
        let colour = if speakers.contains(&member) {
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

/// Registers the travel ahead of the aim, which reads it, the boxes after it and the row's
/// pulse after the column is drawn.
pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Attending>().add_systems(
        Update,
        (
            attend.before(super::aim::aim).before(VectorSet::Grab),
            dismiss.before(attend),
            say.after(attend),
            glow_row.after(attend).after(super::roster::paint),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_with_the_down_arrow_is_given_the_arrow_s_room() {
        assert_eq!(half(None), (SAID_WIDTH / 2.0, SAID_HALF_HEIGHT));
        assert_eq!(half(Some(Way::Left)), half(None));
        assert_eq!(half(Some(Way::Right)), half(None));
        assert_eq!(
            half(Some(Way::Down)),
            (SAID_WIDTH / 2.0, SAID_HALF_HEIGHT + ARROW / 2.0)
        );
    }
}
