//! The pointer on a pile (owner, 2026-11-12): while the party explores with no screen up, a
//! pile within its reach can be clicked where it is drawn. The pointer over one is the indicator, and
//! a left click there opens the loot window on the ground instead of taking the mouse look;
//! with the mouse look on, the middle of the view is the pointer. The geometry is `crate::aim`.
//! What opens the window besides the click is `shell/loot.rs`.

use super::controls::{Over, over_control};
use super::editor::Editing;
use super::movement::{Intent, View};
use super::render::FOV;
use super::screen::{Pressable, Screens};
use super::session::Session;
use super::{VectorSet, ViewState};
use crate::aim::{Aim, Eye, Purpose, Reach, door_body, thing_under};
use crate::ground::{Ground, eye};
use crate::pose::Pose;
use crate::screen::actions::{act_on, faced_door, pointable};
use crate::screen::{ControlId, ScreenId};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use omnis_sim::api::SeenObject;
use omnis_sim::omnis_core::{Level, MapId};
use omnis_sim::omnis_data::MapData;

/// The thing in the party's reach that the pointer is on, if any: a click there is the
/// thing's, not the view's, the drawn pointer is the indicator (`shell/cursor.rs`) and the
/// floor of its cell is outlined (`render::ViewAim`).
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct Aimed(pub Option<Aim>);

/// The cell of the thing of the map whose row of the target step the pointer is on (owner,
/// 2026-11-14): the 3D view outlines its floor as it does a pile's, so a door or an object in a
/// list is found in the view. Nothing is clicked there.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Marked(pub Option<(u16, u16)>);

/// The mark follows the pointer over the target step's rows, a dim row too.
fn mark(
    screens: Option<Res<Screens>>,
    session: Option<Res<Session>>,
    rows: Query<(&Pressable, &Hovered)>,
    mut marked: ResMut<Marked>,
) {
    let cell = || {
        let (screens, session) = (screens.as_deref()?, session.as_deref()?);
        let aim = screens.forms.aim.as_ref()?;
        let at = rows.iter().find_map(|(row, over)| match row.0 {
            ControlId::Target(at) if over.get() => Some(at),
            _ => None,
        })?;
        aim.marked(&session.data, super::screen::ctx(session).game?, at)
    };
    let cell = cell();
    if marked.0 != cell {
        marked.0 = cell;
    }
}

/// The floor of the party's level, kept until the map or the level changes.
#[derive(Default)]
pub(super) struct Floor(Option<((MapId, Level), Ground)>);

impl Floor {
    /// The floor of `level` of `map`, made anew only when the map or the level is another.
    pub(super) fn of(&mut self, map: &MapData, id: MapId, level: Level) -> &Ground {
        let key = (id, level);
        if self.0.as_ref().is_none_or(|(k, _)| *k != key) {
            self.0 = None;
        }
        &(self.0)
            .get_or_insert_with(|| (key, Ground::from_map(map, level)))
            .1
    }
}

/// Where the view is seen from: the party's pose on `ground`, with a jump's lift, so the
/// pointer stays on what the picture shows.
pub(super) fn eye_of(pose: Pose, view: &View, ground: &Ground) -> Eye {
    Eye {
        at: [pose.x, eye(ground, pose) + view.lift(), pose.z],
        yaw: pose.yaw,
        pitch: view.pitch,
        fov: FOV,
    }
}

/// What the aim reads besides the input.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Seen<'w, 's> {
    windows: Query<'w, 's, (Entity, &'static Window), With<PrimaryWindow>>,
    session: Option<ResMut<'w, Session>>,
    view: Res<'w, View>,
    intent: Res<'w, Intent>,
    state: Option<Res<'w, State<ViewState>>>,
    editing: Option<Res<'w, Editing>>,
    controls: Over<'w, 's>,
    attending: Option<Res<'w, super::attend::Attending>>,
}

impl Seen<'_, '_> {
    /// The thing in reach that the pointer is on, with no screen on `top`.
    fn on_thing(&self, top: Option<ScreenId>, floor: &mut Floor) -> Option<Aim> {
        let session = self.session.as_deref()?;
        let fighting = self
            .state
            .as_deref()
            .is_some_and(|s| *s.get() == ViewState::Fight);
        if top.is_some() || fighting || self.editing.is_some() || over_control(&self.controls) {
            return None;
        }
        // The pointer resting on a found thing in reach: that thing is pointed at, wherever
        // the mouse is. At any other time the mouse's own place decides (owner, 2026-12-01).
        if let Some(thing) = self.attending.as_deref().and_then(|a| a.thing.clone()) {
            return Some(thing);
        }
        let data = &session.data;
        let pos = session.world.exploring_at(data)?;
        let (map, (_, window)) = (data.maps.get(&pos.map)?, self.windows.single().ok()?);
        let ground = floor.of(map, pos.map, pos.level);
        // What is in reach, as the engine lists it: the piles, the objects that offer something
        // (as they are drawn), the groups, and the faced door unless it is broken.
        let piles = session.world.piles_in_reach(data);
        let objects: Vec<SeenObject> = if session.views.objects.objects.is_empty() {
            Vec::new()
        } else {
            let (seen, _) = session.world.objects_on(data, pos.map, pos.level);
            pointable(&session.views.objects, seen)
        };
        // A broken door is nothing to open or shut, as the Actions list has it.
        let door = (faced_door(&session.world, data).is_some())
            .then(|| door_body(map, ground, pos.level, (pos.x, pos.y), pos.facing))
            .flatten();
        let reach = Reach {
            piles: &piles,
            objects: &objects,
            beings: &session.views.objects.beings,
            door,
        };
        if reach.is_empty() {
            return None;
        }
        let size = (window.width(), window.height());
        let point = if self.intent.looking {
            (size.0 / 2.0, size.1 / 2.0)
        } else {
            window.cursor_position().map(|p| (p.x, p.y))?
        };
        let eye = eye_of(session.pose, &self.view, ground);
        thing_under(point, size, &eye, &reach, ground, Purpose::Act)
    }
}

/// What the pointer is on, which the drawn pointer shows (`shell/cursor.rs`), and a left click
/// on a thing in reach does what Interact would do to it (`actions::act_on`): a pile opens the
/// loot window, a door opens or shuts, an object is used or its verbs open, a group is
/// approached.
pub(super) fn aim(
    mut seen: Seen,
    mouse: Res<ButtonInput<MouseButton>>,
    mut screens: Option<ResMut<Screens>>,
    mut floor: Local<Floor>,
    mut aimed: ResMut<Aimed>,
) {
    let views = seen.session.as_deref().map(|s| &s.views);
    let top = screens.as_deref().and_then(|s| s.nav.top(views));
    let on = screens
        .is_some()
        .then(|| seen.on_thing(top, &mut floor))
        .flatten();
    if on != aimed.0 {
        aimed.0.clone_from(&on);
    }
    if let (Some(aim), true, Some(screens), Some(session)) = (
        on,
        mouse.just_pressed(MouseButton::Left),
        screens.as_deref_mut(),
        seen.session.as_deref_mut(),
    ) {
        let does = act_on(&aim, &session.views.objects);
        super::loot::run(does, session, screens);
    }
}

/// Registers the aim ahead of the mouse look's own click.
pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Aimed>()
        .init_resource::<Marked>()
        .add_systems(Update, (aim.before(VectorSet::Grab), mark))
        .add_plugins((super::loot::plugin, super::attend::plugin));
}
