//! The editor layer's drawing (`editor`): what the layer last drew, a column rebuilt only when
//! its screen's shape changed and its words rewritten in place when only they did (so a field
//! keeps its caret), the hover placed over the aim, and the plan repainted only when what it
//! shows changed. Moved out of `shell/editor.rs` to keep that file well under a thousand
//! lines.

use super::editor::{Column, Editing, PlanCursor, PlanHover, PlanImage, pane_size};
use super::screen_draw::{EditorPress, Mark, Placed, Scrolls, build, colour, sync};
use super::session::Packs;
use crate::editor::brush::Target;
use crate::editor::plan::{self, Source};
use crate::editor::view;
use crate::screen::{ControlId, Kind, Screen};
use crate::style::{Role, scaled};
use bevy::ecs::system::SystemParam;
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::text::EditableText;
use bevy::window::PrimaryWindow;
use omnis_sim::omnis_core::Facing;

/// The plan's picture node: its image and its size.
type Picture = (&'static mut ImageNode, &'static mut Node);
/// Which node the picture is.
type IsPicture = (With<PlanImage>, Without<PlanCursor>, Without<PlanHover>);
/// Which node the cursor is.
type IsCursor = (With<PlanCursor>, Without<PlanHover>);
/// The hover node: its place and its fill.
type Hover = (&'static mut Node, &'static mut BackgroundColor);
/// Which nodes are the columns, apart from the plan's own.
type IsColumn = (
    With<Column>,
    Without<PlanImage>,
    Without<PlanCursor>,
    Without<PlanHover>,
);

/// What the layer last drew.
#[derive(Resource, Debug, Default)]
pub(super) struct Drawn {
    tools: Option<(Screen, u32)>,
    bar: Option<(Screen, u32)>,
    text: Option<(Screen, u32)>,
    inspector: Option<(Screen, u32)>,
    plan: Option<(u64, (u32, u32))>,
    hover: Option<(Option<Target>, u64, (u32, u32))>,
    /// The scroll of a column rebuilt last frame, for its new panel: a column is rebuilt where
    /// it stood, so stepping the height never sends the brushes back to the top.
    scrolls: Vec<(Column, f32)>,
}

/// The plan's drawn nodes and the images they are painted into, for `refresh` (a system takes
/// sixteen parameters at most).
#[derive(SystemParam)]
pub(super) struct PlanNodes<'w, 's> {
    images: Option<ResMut<'w, Assets<Image>>>,
    picture: Query<'w, 's, Picture, IsPicture>,
    cursor: Query<'w, 's, &'static mut Node, IsCursor>,
    hovers: Query<'w, 's, Hover, With<PlanHover>>,
}

/// The first text field of `screen`, which takes the keyboard when the screen is drawn anew.
fn first_field(screen: &Screen) -> Option<ControlId> {
    screen
        .controls()
        .find(|c| matches!(c.kind, Kind::Text { .. } | Kind::Document { .. }))
        .map(|c| c.id)
}

/// What a column needs this frame: nothing, its words rewritten, or its nodes built anew.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Need {
    Nothing,
    Words,
    Nodes,
}

/// Whether the column drawn as `last` shows `want` already, needs only its words rewritten
/// (the same shape and height bucket, an outcome line in both or neither) or is built anew.
fn need(last: Option<&(Screen, u32)>, want: &Screen, bucket: u32) -> Need {
    match last {
        Some((s, h)) if *h == bucket && s == want => Need::Nothing,
        Some((s, h))
            if *h == bucket
                && s.shape() == want.shape()
                && s.message.is_some() == want.message.is_some() =>
        {
            Need::Words
        }
        _ => Need::Nodes,
    }
}

/// The hover node over `aim`: a cell's rectangle as a thin outline, an edge as a filled bar
/// along that side, a sixth of the side thick; hidden with no aim.
fn place_hover(
    node: &mut Node,
    fill: &mut BackgroundColor,
    aim: Option<((i64, i64, u32), Option<Facing>)>,
) {
    let Some(((left, top, side), edge)) = aim else {
        node.display = Display::None;
        return;
    };
    let side = i64::from(side);
    let thick = (side / 6).max(2);
    let (x, y, w, h) = match edge {
        None => (left, top, side, side),
        Some(Facing::North) => (left, top - thick / 2, side, thick),
        Some(Facing::South) => (left, top + side - thick / 2, side, thick),
        Some(Facing::West) => (left - thick / 2, top, thick, side),
        Some(Facing::East) => (left + side - thick / 2, top, thick, side),
    };
    #[allow(clippy::cast_precision_loss)]
    {
        node.left = Val::Px(x as f32);
        node.top = Val::Px(y as f32);
        node.width = Val::Px(w as f32);
        node.height = Val::Px(h as f32);
    }
    node.border = UiRect::all(Val::Px(if edge.is_some() { 0.0 } else { 1.0 }));
    fill.0 = if edge.is_some() {
        colour(Role::Caution)
    } else {
        Color::NONE
    };
    node.display = Display::Flex;
}

/// The entity of `column` among `columns`; a placeholder when it is not spawned (headless, the
/// preview).
fn column_entity(
    columns: &Query<(Entity, &Column, Option<&ComputedNode>)>,
    column: Column,
) -> Entity {
    columns
        .iter()
        .find(|(_, c, _)| **c == column)
        .map_or(Entity::PLACEHOLDER, |(e, _, _)| e)
}

/// Redraw a column whose screen changed (its words in place when its shape stands, its nodes
/// anew otherwise; the field with the keyboard keeps it), and repaint the plan when what it
/// shows changed.
#[allow(clippy::too_many_arguments)]
pub(super) fn refresh(
    mut commands: Commands,
    packs: Res<Packs>,
    editing: Option<ResMut<Editing>>,
    mut drawn: ResMut<Drawn>,
    window: Query<&Window, With<PrimaryWindow>>,
    capture: Option<Res<super::capture::CaptureSize>>,
    columns: Query<(Entity, &Column, Option<&ComputedNode>)>,
    mut plan_nodes: PlanNodes,
    mut panels: Query<(Entity, &mut ScrollPosition), With<Scrolls>>,
    parents: Query<&ChildOf>,
    mut placed: Query<Placed>,
    focus: Option<Res<InputFocus>>,
    fields: Query<&EditorPress, With<EditableText>>,
    mut nodes: Query<&mut Node, IsColumn>,
) {
    // `route` runs before this under one condition; when it starts a playtest it takes the
    // editor away in between (M5.8), and there is nothing to draw this frame.
    let Some(mut editing) = editing else {
        return;
    };
    let column_of = |panel: Entity| {
        parents
            .iter_ancestors(panel)
            .find_map(|a| columns.get(a).ok().map(|(_, c, _)| *c))
    };
    // A panel built last frame takes the scroll of the one it replaced.
    for (panel, mut at) in &mut panels {
        if at.is_added()
            && let Some(column) = column_of(panel)
            && let Some(i) = drawn.scrolls.iter().position(|(c, _)| *c == column)
        {
            at.0.y = drawn.scrolls.swap_remove(i).1;
        }
    }
    let height = super::combat::size(window.single().ok(), capture.as_deref()).1;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let bucket = height as u32;
    let data = &packs.data;
    let pane_node = columns
        .iter()
        .find(|(_, c, _)| **c == Column::Plan)
        .and_then(|(_, _, n)| n);
    let pane = pane_size(pane_node, &editing);
    editing.laid_out(pane);
    let tools = view::tools(&editing, data);
    let bar = view::bar(&editing, data);
    let text = view::text(&editing);
    let inspector = view::inspector(&editing, data);
    // The centre shows the plan or the file's text, by the mode (M5.9).
    let files = editing.mode == crate::editor::files::Mode::Files;
    for (_, column, _) in &columns {
        let shown = match column {
            Column::Bar | Column::Plan => !files,
            Column::Text => files,
            _ => continue,
        };
        let want = if shown { Display::Flex } else { Display::None };
        if let Ok(mut node) = nodes.get_mut(column_entity(&columns, *column))
            && node.display != want
        {
            node.display = want;
        }
    }
    let focused = focus
        .as_ref()
        .and_then(|f| f.get())
        .and_then(|e| fields.get(e).ok())
        .map(|p| p.0);
    for (entity, column, _) in &columns {
        let (want, last) = match column {
            Column::Tools => (&tools, &mut drawn.tools),
            Column::Bar => (&bar, &mut drawn.bar),
            Column::Text => (&text, &mut drawn.text),
            Column::Inspector => (&inspector, &mut drawn.inspector),
            Column::Plan | Column::Preview => continue,
        };
        // A form or a file just opened (or a file reverted) is drawn anew whatever the shape:
        // the words' sync leaves a field's text alone, since what is typed in it is the model's
        // already, so a new text from the model needs a new field (the owner's report,
        // 2026-10-24: the second file opened showed the first's text).
        let fresh = match column {
            Column::Inspector => editing.form.as_ref().is_some_and(|f| f.fresh),
            Column::Text => editing.file.as_ref().is_some_and(|f| f.fresh),
            _ => false,
        };
        // A field's text set by the model (a link's row pressed, Unlink) needs a new field too,
        // the keyboard staying where it was: the words' sync never rewrites a field.
        let refill =
            *column == Column::Inspector && editing.form.as_ref().is_some_and(|f| f.refill);
        let need = if fresh || refill {
            Need::Nodes
        } else {
            need(last.as_ref(), want, bucket)
        };
        if need == Need::Nothing {
            continue;
        }
        *last = Some((want.clone(), bucket));
        if need == Need::Words {
            sync(want, &mut placed);
            continue;
        }
        // The field that has the keyboard keeps it through the rebuild when the column still
        // has it; a form just opened gives it to its first field. (A rebuild for any other
        // reason leaves the keyboard where the owner put it, which may be nowhere.)
        let keep = focused
            .filter(|id| want.control(*id).is_some())
            .or_else(|| fresh.then(|| first_field(want)).flatten());
        if *column == Column::Inspector
            && let Some(form) = &mut editing.form
        {
            form.fresh = false;
            form.refill = false;
        }
        if *column == Column::Text
            && let Some(file) = &mut editing.file
        {
            file.fresh = false;
        }
        if let Some(y) = panels
            .iter()
            .find(|(p, _)| column_of(*p) == Some(*column))
            .map(|(_, at)| at.0.y)
        {
            drawn.scrolls.retain(|(c, _)| c != column);
            drawn.scrolls.push((*column, y));
        }
        commands.entity(entity).despawn_related::<Children>();
        commands
            .entity(entity)
            .with_children(|p| build(p, want, (height, Mark::Editor), keep));
    }
    let hover_key = (editing.hover, editing.revision, pane);
    if drawn.hover != Some(hover_key) {
        drawn.hover = Some(hover_key);
        let aim = editing.hover.filter(|_| editing.grid().is_some());
        for (mut node, mut fill) in &mut plan_nodes.hovers {
            place_hover(
                &mut node,
                &mut fill,
                aim.map(|t| (editing.view.cell_rect(t.cell), t.edge)),
            );
        }
    }
    let key = (editing.revision, pane);
    if drawn.plan == Some(key) {
        return;
    }
    drawn.plan = Some(key);
    let (def, grid) = (editing.def(), editing.grid());
    let Some((def, grid)) = def.zip(grid) else {
        for mut node in &mut plan_nodes.cursor {
            node.display = Display::None;
        }
        return;
    };
    let start = (editing.level == def.start_level).then_some(def.start);
    let marks = plan::marks(&def, data, editing.level);
    let preview = editing.preview();
    let selection = editing.selection_outline();
    let raster = plan::paint(
        Source {
            grid,
            terrains: &def.terrains,
            size: (def.width, def.height),
            level: editing.level,
            resolved: editing.resolved.as_ref(),
            start,
            marks: &marks,
            preview: preview.as_ref(),
            selection: selection.as_deref(),
        },
        editing.view,
        pane,
    );
    if let Some(images) = plan_nodes.images.as_mut()
        && let Ok((mut image, mut node)) = plan_nodes.picture.single_mut()
    {
        #[allow(clippy::cast_precision_loss)]
        {
            node.width = Val::Px(raster.width as f32);
            node.height = Val::Px(raster.height as f32);
        }
        image.image = images.add(super::minimap::image(&raster));
    }
    let (left, top, side) = editing.view.cell_rect(editing.cursor);
    for mut node in &mut plan_nodes.cursor {
        #[allow(clippy::cast_precision_loss)]
        {
            node.left = Val::Px(left as f32);
            node.top = Val::Px(top as f32);
            node.width = Val::Px(side as f32);
            node.height = Val::Px(side as f32);
        }
        node.display = Display::Flex;
        node.border = UiRect::all(Val::Px(scaled(2.0, height).max(1.0)));
    }
}
