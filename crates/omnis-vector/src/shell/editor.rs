//! The editor's layer (M5.4; `tasks/plans/m5-editor-v1.md` §Client side, presentation-ARCHITECTURE
//! §6): while the `Editing` resource is there, three columns stand in place of the 3D view:
//! the tools (a kit screen), the plan (the Bevy-free raster in one image node, with the cursor
//! as a bordered node over it, and since M5.6 the attribute bar over it, a kit screen) and the
//! inspector (a kit screen). Built like the fight screen: a column is rebuilt only when its
//! screen's shape changed and its words are rewritten in place when only they did (so a
//! field keeps its caret), the plan repainted only when what it shows changed. The pointer paints (M5.5): a left click paints the brush at what the
//! pointer aims at (`Editor::aim`, shown as a hover over the plan before the click) and a drag
//! is one stroke, a right click picks what is there; a drag with the Move tool carries a
//! placement or pans the plan, as the middle button does with any tool (step 2, 2026-10-25). The editor
//! runs with no `Session`, so nothing of the game moves or draws; its menu is a screen of the
//! kit (`ScreenId::EditorMenu`). Headless-safe: without `Assets<Image>` the plan is not
//! painted, and the rest stands.
//! The layer's nodes are built in `editor_layout.rs` and drawn in `editor_draw.rs`; this file
//! holds its resources and the routing of what is pressed.

use super::controls::{Over, Pressing, over_control};
use super::editor_draw::{Drawn, refresh};
use super::editor_layout::{enter, leave};
use super::screen::{Arrow, Screens, Slid};
use super::screen_draw::{EditorPress, WHEEL_LINE};
use super::session::{Packs, Session};
use super::{VectorSet, ViewState};
use crate::editor::run::{Pointer, Press};
use crate::editor::{Asked, EditAct, Editor, playtest, view};
use crate::pose::Pose;
use crate::screen::nav::Nav;
use crate::screen::{ControlId, ScreenId};
use crate::sim::game_settings;
use bevy::ecs::system::SystemParam;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::text::EditableText;
use bevy::ui::RelativeCursorPosition;
use omnis_sim::{Command, Settings};

/// The editor, while it is open. Wraps the Bevy-free model.
#[derive(Resource, Debug)]
pub struct Editing(pub Editor);

impl core::ops::Deref for Editing {
    type Target = Editor;
    fn deref(&self) -> &Editor {
        &self.0
    }
}

impl core::ops::DerefMut for Editing {
    fn deref_mut(&mut self) -> &mut Editor {
        &mut self.0
    }
}

/// The editor parked while its playtest runs (M5.8): the whole model, untouched, so Back to
/// editor brings it back as it was left. Removing `Editing` takes the layer and the preview
/// down through their own hooks; inserting it again rebuilds them from this.
#[derive(Resource, Debug)]
pub struct Playtesting(pub Editor);

/// Marks the layer's root; everything of the editor is under it.
#[derive(Component)]
pub struct EditorRoot;

/// Which column a node is.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    /// The tools, left.
    Tools,
    /// The plan's pane, centre.
    Plan,
    /// The attribute bar over the plan (M5.6).
    Bar,
    /// A file's text in the centre, in Files mode (M5.9).
    Text,
    /// The preview's picture over the inspector (M5.7); only with a renderer.
    Preview,
    /// The inspector, right.
    Inspector,
}

/// The plan's picture.
#[derive(Component)]
pub struct PlanImage;

/// The cursor's border over the plan.
#[derive(Component)]
pub struct PlanCursor;

/// The aim under the pointer, over the plan: a cell's outline, or a bar along the side an edge
/// brush would paint.
#[derive(Component)]
pub struct PlanHover;

/// The wheel's motion over the plan not yet turned into a zoom step (M5.9d): a notch is a step,
/// a trackpad's pixels add up to the kit's line first.
#[derive(Resource, Default)]
pub struct Zooming(pub f32);

/// The layer, its input and its drawing.
pub struct EditorPlugin;

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drawn>()
            .init_resource::<Zooming>()
            .add_systems(
                Update,
                (
                    enter.run_if(resource_added::<Editing>),
                    leave.run_if(resource_removed::<Editing>),
                    (route, refresh, super::controls::shade)
                        .chain()
                        .run_if(resource_exists::<Editing>),
                )
                    .chain()
                    .in_set(VectorSet::Screens),
            );
    }
}

/// Use a control of the editor: the act applied to the model and, after a Save, the packs
/// read from disk again (the sealed pack is what a new game walks) and the editor told.
pub fn act(editing: &mut Editing, packs: &mut Packs, act: EditAct, step: i8) -> Asked {
    let asked = editing.apply(&packs.data, act, step);
    if asked == Asked::Saved {
        match Packs::load(&packs.config) {
            Ok(fresh) => {
                packs.data = fresh.data;
                editing.changed(&packs.data);
            }
            Err(e) => editing.message = Some(format!("Saved, but the packs did not reload: {e}")),
        }
    }
    asked
}

/// Open or close the overlays an act asked for: the menu, the file picker, a stamp's detail
/// picker, its properties (in the picker's place when that is on top), or the modal on top
/// closed when something was picked. A playtest and a save are the layer's own.
pub fn answer(nav: &mut Nav, asked: Asked) {
    match asked {
        Asked::Menu => nav.open(ScreenId::EditorMenu, None),
        Asked::Pick => nav.open(ScreenId::EditorFiles, None),
        Asked::PickDetail => nav.open(ScreenId::EditorPick, None),
        Asked::History => nav.open(ScreenId::EditorHistory, None),
        Asked::Rules => nav.open(ScreenId::EditorRules, None),
        Asked::Resize => nav.open(ScreenId::EditorResize, None),
        Asked::Props => {
            if nav.top(None) == Some(ScreenId::EditorPick) {
                nav.back();
            }
            nav.open(ScreenId::EditorProps, None);
        }
        Asked::Picked => {
            if matches!(
                nav.top(None),
                Some(
                    ScreenId::EditorFiles
                        | ScreenId::EditorPick
                        | ScreenId::EditorProps
                        | ScreenId::EditorRules
                        | ScreenId::EditorResize
                )
            ) {
                nav.back();
            }
        }
        Asked::Nothing | Asked::Saved | Asked::Playtest => {}
    }
}

/// A game on the edited map as the editor holds it, the fixed party standing on the cursor's
/// cell facing as the cursor does (M5.8). The packs are copied with the map put in, never
/// changed.
///
/// # Errors
/// What stops it (`playtest::blocked`), a game that will not start, or a teleport refused.
pub fn start_playtest(editing: &Editor, packs: &Packs) -> Result<Session, String> {
    if let Some(why) = playtest::blocked(editing) {
        return Err(why);
    }
    let data = playtest::data_for(editing, &packs.data).ok_or("the map has not loaded")?;
    let temp = Packs {
        data,
        config: packs.config.clone(),
    };
    let mut session = Session::with_party(
        &temp,
        packs.config.seed,
        game_settings(Settings::default()),
        &crate::party::fixed(),
    )?;
    let step = playtest::teleport(editing).ok_or("open a map first")?;
    session.ordered(Command::Dev(step))?;
    session.pose = Pose::at(session.views.position);
    Ok(session)
}

/// Whether the columns offer `act` now: a dim control takes no press.
fn live(editing: &Editing, data: &omnis_sim::omnis_data::Data, act: EditAct) -> bool {
    let id = ControlId::Edit(act);
    [
        view::tools(editing, data),
        view::bar(editing, data),
        view::inspector(editing, data),
    ]
    .iter()
    .find_map(|s| s.control(id).map(|c| c.why_not.is_none()))
    .unwrap_or(true)
}

/// The pane's size in logical pixels once laid out; the model's last size before that.
pub(super) fn pane_size(node: Option<&ComputedNode>, editing: &Editing) -> (u32, u32) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    match node {
        Some(n) if n.size().x > 0.0 && n.size().y > 0.0 => (
            (n.size().x * n.inverse_scale_factor()).round() as u32,
            (n.size().y * n.inverse_scale_factor()).round() as u32,
        ),
        _ => editing.pane,
    }
}

/// The layer's input: a pressed control or a choice's arrow; on the plan, the pointer's aim
/// (`Editor::aim`: the cell under it, or with an edge brush its nearest side) is kept as the
/// hover, a left click paints the brush there (the cursor goes to the cell) and a drag is one
/// stroke, a right click picks what is there; and the keys while no screen stands over the
/// editor and no field has the keyboard: the arrows and WASD move the cursor, Enter paints at it
/// (or takes a pending wall run; Backspace drops the run's last corner), the
/// digits choose palette entries, V, B, P, N and X the tools (select, brush, run by corners,
/// freehand run, eraser), `-` and `=` step the height, `[` and `]` zoom, C centres, Q and E
/// turn the facing, and with Cmd or Ctrl, Z undoes, Shift+Z and Y redo, S saves. Esc is the
/// screens' (`Nav::escape` opens the menu). A click on the plan while a field has the keyboard
/// takes it from the field: clicking elsewhere is the way out of a field.
/// The window's input as the frame reads it: the keys, the mouse's buttons and its wheel.
#[derive(SystemParam)]
struct Inputs<'w> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    scroll: Res<'w, AccumulatedMouseScroll>,
}

#[allow(clippy::too_many_arguments)]
fn route(
    buttons: Query<&EditorPress, Pressing>,
    arrows: Query<&Arrow, Pressing>,
    input: Inputs,
    pane: Query<(&RelativeCursorPosition, &ComputedNode), With<Column>>,
    controls: Over,
    focus: Option<ResMut<InputFocus>>,
    fields: Query<(Ref<EditableText>, &EditorPress)>,
    mut slid: ResMut<Slid>,
    mut zooming: ResMut<Zooming>,
    mut packs: ResMut<Packs>,
    mut editing: ResMut<Editing>,
    mut screens: ResMut<Screens>,
    mut commands: Commands,
    mut view: ResMut<NextState<ViewState>>,
    mut stood: Local<bool>,
) {
    let (keys, mouse, scroll) = (&*input.keys, &*input.mouse, &*input.scroll);
    let covered = screens.nav.top(None).is_some();
    // A press on the frame a screen over the editor closes is that screen's (the screens'
    // router may run first in the frame, so the plan would see the button go down with
    // nothing over it): the plan takes no button that went down while a screen stood (the
    // owner's report, 2026-11-07: the picker's Finish dropped the stamp under the pointer, so
    // the click meant for the plan placed an unlinked portal).
    let closing = *stood && !covered;
    *stood = covered;
    let typing = focus
        .as_ref()
        .and_then(|f| f.get())
        .is_some_and(|e| fields.get(e).is_ok());
    let data = packs.data.clone();
    if !covered {
        // Typed text goes to the open form's field, or the open file (M5.9); the words on
        // screen are the field's own.
        // A field reads as changed every frame in the window (Bevy's layout takes it mutably),
        // so "changed" is not "typed". A field drawn for an older form or file is stale while the
        // model is `fresh` and the rebuild has not run: its text never flows into the model (the
        // owner's report, 2026-10-24: the first file's text typed into the second at the pick).
        // The same while a field's text was set by the model (`refill`: a link's row pressed,
        // Unlink), until the rebuild draws it anew (W1 step 2c).
        for (field, press) in &fields {
            if !field.is_changed() {
                continue;
            }
            match press.0 {
                ControlId::Edit(EditAct::Field(i)) => {
                    let text = field.value().to_string();
                    if editing
                        .form
                        .as_ref()
                        .is_some_and(|f| !f.fresh && !f.refill && f.text(usize::from(i)) != text)
                    {
                        editing.typed(i, text);
                    }
                }
                ControlId::Edit(EditAct::FileText) => {
                    let text = field.value().to_string();
                    if editing
                        .file
                        .as_ref()
                        .is_some_and(|f| !f.fresh && f.text != text)
                    {
                        editing.typed_file(text);
                    }
                }
                _ => {}
            }
        }
        if let Some((ControlId::Edit(EditAct::Field(i)), n)) = slid.0.take() {
            editing.set_field(i, n);
        }
    }
    let pressed = buttons.iter().next().map(|p| (p.0, 0_i8));
    let stepped = || {
        arrows
            .iter()
            .find(|a| matches!(a.0, ControlId::Edit(_)))
            .map(|a| (a.0, if a.1 { 1 } else { -1 }))
    };
    let mut asked = Asked::Nothing;
    if !covered
        && let Some((ControlId::Edit(a), step)) = pressed.or_else(stepped)
        && live(&editing, &data, a)
    {
        asked = act(&mut editing, &mut packs, a, step);
    }
    if !covered {
        let plan = pane.iter().find(|(c, _)| c.cursor_over()).map(|(c, node)| {
            (
                c.normalized.unwrap_or_default(),
                pane_size(Some(node), &editing),
            )
        });
        let over_button = over_control(&controls);
        // Bevy's `normalized` runs from (-0.5, -0.5) at the pane's top left to (0.5, 0.5) at its
        // bottom right; the plan's pixels run from its top left.
        let pixel = plan.filter(|_| !over_button).map(|(at, size)| {
            #[allow(clippy::cast_precision_loss)]
            ((at.x + 0.5) * size.0 as f32, (at.y + 0.5) * size.1 as f32)
        });
        // The wheel over the plan zooms about the pointer (M5.9d): a notch a step, up is in; a
        // trackpad's pixels add up to a line first. Off the plan the remainder is dropped.
        match pixel {
            Some((px, py)) => {
                if scroll.delta.y != 0.0 {
                    zooming.0 += match scroll.unit {
                        MouseScrollUnit::Line => scroll.delta.y,
                        MouseScrollUnit::Pixel => scroll.delta.y / WHEEL_LINE,
                    };
                }
                while zooming.0 >= 1.0 {
                    zooming.0 -= 1.0;
                    editing.zoom_at(1, px, py);
                }
                while zooming.0 <= -1.0 {
                    zooming.0 += 1.0;
                    editing.zoom_at(-1, px, py);
                }
            }
            None if zooming.0 != 0.0 => zooming.0 = 0.0,
            None => {}
        }
        // The pointer's rules are the model's (`Editor::pointer`): the hover, a click's paint
        // or pick, a drag's stroke, and the run tools' corners.
        let press = |button| {
            if mouse.just_pressed(button) && !closing {
                Press::Down
            } else if mouse.pressed(button) {
                Press::Held
            } else {
                Press::Up
            }
        };
        let clicked = editing.pointer(
            &data,
            Pointer {
                pixel,
                left: press(MouseButton::Left),
                right_down: mouse.just_pressed(MouseButton::Right) && !closing,
                middle: press(MouseButton::Middle),
            },
        );
        if clicked
            && typing
            && let Some(mut focus) = focus
        {
            focus.clear();
        }
    }
    if !covered && !typing {
        super::editor_keys::keys(keys, &mut editing, &mut packs, &data);
    }
    answer(&mut screens.nav, asked);
    if asked == Asked::Playtest {
        match start_playtest(&editing, &packs) {
            Ok(session) => {
                // The editor is parked whole; the game takes its place until Back to editor.
                commands.queue(|world: &mut World| {
                    if let Some(parked) = world.remove_resource::<Editing>() {
                        world.insert_resource(Playtesting(parked.0));
                    }
                });
                screens.reset(Some(&session.views));
                screens.nav.edit(false);
                view.set(ViewState::Explore);
                commands.insert_resource(session);
            }
            Err(why) => editing.message = Some(format!("No playtest: {why}")),
        }
    }
}
