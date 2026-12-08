//! The editor layer's nodes (`editor`): the root and its three columns spawned when `Editing`
//! appears (the tools, the centre's bar, plan and file text, the preview's picture over the
//! inspector), the plan's picture, cursor and hover under its pane, and all of it taken down
//! when the editor closes. Moved out of `shell/editor.rs` to keep that file well under a
//! thousand lines.

use super::editor::{Column, EditorRoot, PlanCursor, PlanHover, PlanImage};
use super::editor_draw::Drawn;
use super::theme::{edge, fill};
use crate::style::Role;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

/// The tools column's width at the reference height.
const TOOLS: f32 = 330.0;
/// The inspector column's width at the reference height.
const INSPECTOR: f32 = 400.0;

pub(super) fn enter(
    mut commands: Commands,
    mut drawn: ResMut<Drawn>,
    picture: Option<Res<super::preview::PreviewTarget>>,
) {
    *drawn = Drawn::default();
    let picture = picture.map(|p| p.0.clone());
    commands
        .spawn((
            EditorRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                ..default()
            },
            fill(0),
        ))
        .with_children(|root| {
            root.spawn((
                Column::Tools,
                super::focus::column(0),
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_shrink: 0.0,
                    width: Val::Px(TOOLS),
                    padding: UiRect::all(Val::Px(12.0)),
                    row_gap: Val::Px(8.0),
                    border: UiRect::right(Val::Px(1.0)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                edge(Role::Dim),
            ));
            // The centre: the bar over the plan.
            root.spawn(Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.0,
                min_width: Val::Px(0.0),
                ..default()
            })
            .with_children(|centre| {
                centre.spawn((
                    Column::Bar,
                    super::focus::column(1),
                    Node {
                        flex_direction: FlexDirection::Column,
                        flex_shrink: 0.0,
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                        row_gap: Val::Px(6.0),
                        border: UiRect::bottom(Val::Px(1.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    edge(Role::Dim),
                ));
                centre
                    .spawn((
                        Column::Plan,
                        RelativeCursorPosition::default(),
                        Node {
                            flex_grow: 1.0,
                            min_width: Val::Px(0.0),
                            min_height: Val::Px(0.0),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(Color::BLACK),
                    ))
                    .with_children(plan_nodes);
                // A file's text in Files mode (M5.9), in place of the bar and the plan.
                centre.spawn((
                    Column::Text,
                    super::focus::column(2),
                    Node {
                        flex_direction: FlexDirection::Column,
                        flex_grow: 1.0,
                        min_width: Val::Px(0.0),
                        min_height: Val::Px(0.0),
                        padding: UiRect::all(Val::Px(12.0)),
                        row_gap: Val::Px(8.0),
                        overflow: Overflow::clip(),
                        display: Display::None,
                        ..default()
                    },
                ));
            });
            // The right: the preview's picture (with a renderer) over the inspector.
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_shrink: 0.0,
                    width: Val::Px(INSPECTOR),
                    min_height: Val::Px(0.0),
                    border: UiRect::left(Val::Px(1.0)),
                    ..default()
                },
                edge(Role::Dim),
            ))
            .with_children(|right| {
                if let Some(image) = picture {
                    let width = INSPECTOR - 24.0;
                    right.spawn((
                        Column::Preview,
                        ImageNode::new(image),
                        Node {
                            width: Val::Px(width),
                            height: Val::Px(super::preview::picture_height(width)),
                            margin: UiRect::new(
                                Val::Px(12.0),
                                Val::Px(12.0),
                                Val::Px(12.0),
                                Val::Px(0.0),
                            ),
                            flex_shrink: 0.0,
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        edge(Role::Dim),
                    ));
                }
                right.spawn((
                    Column::Inspector,
                    super::focus::column(3),
                    Node {
                        flex_direction: FlexDirection::Column,
                        flex_grow: 1.0,
                        min_height: Val::Px(0.0),
                        padding: UiRect::all(Val::Px(12.0)),
                        row_gap: Val::Px(8.0),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                ));
            });
        });
}

/// The plan's nodes under its pane: the picture, the cursor and the hover.
fn plan_nodes(pane: &mut ChildSpawnerCommands) {
    pane.spawn((
        PlanImage,
        ImageNode::default(),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            ..default()
        },
    ));
    pane.spawn((
        PlanCursor,
        Node {
            position_type: PositionType::Absolute,
            border: UiRect::all(Val::Px(2.0)),
            display: Display::None,
            ..default()
        },
        edge(Role::Interface),
        Pickable::IGNORE,
    ));
    pane.spawn((
        PlanHover,
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            ..default()
        },
        edge(Role::Caution),
        BackgroundColor(Color::NONE),
        Pickable::IGNORE,
    ));
}

pub(super) fn leave(
    mut commands: Commands,
    roots: Query<Entity, With<EditorRoot>>,
    mut drawn: ResMut<Drawn>,
) {
    for root in &roots {
        commands.entity(root).despawn();
    }
    *drawn = Drawn::default();
}
