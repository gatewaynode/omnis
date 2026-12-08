//! The placements' marks on the editor's plan, an encounter that starts valid with the form
//! keeping the loader's keys, the Activity stamp placing a service's site (owner, 2026-10-24),
//! and Escape opening the menu over a form whose field keeps the keyboard. Apart from
//! `editor_forms.rs` for its size; its helpers are shared.

use crate::common;
use crate::editor_forms::{form_text, stamp};

use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use common::editor::{editing, in_editor, press_edit};
use omnis_vector::editor::EditAct;
use omnis_vector::editor::stamp;
use omnis_vector::shell::editor::Editing;

// ---- marks on the plan; encounters that start valid (owner, 2026-10-24) ----

/// How many pixels of `colour` lie in the plan's cell `cell` of `raster`.
fn in_plan_cell(
    app: &App,
    raster: &omnis_vector::minimap::Raster,
    cell: (u16, u16),
    colour: [u8; 4],
) -> usize {
    let (left, top, side) = editing(app).view.cell_rect(cell);
    let mut n = 0;
    for y in top..top + i64::from(side) {
        for x in left..left + i64::from(side) {
            if let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y))
                && raster.pixel(x, y) == Some(colour)
            {
                n += 1;
            }
        }
    }
    n
}

/// The plan painted as the layer paints it, with the placements' marks.
fn painted(app: &App) -> omnis_vector::minimap::Raster {
    use omnis_vector::editor::plan::{self, Source};
    let e = editing(app);
    let def = e.def().expect("a map");
    let data = app
        .world()
        .resource::<omnis_vector::shell::session::Packs>()
        .data
        .clone();
    let marks = plan::marks(&def, &data, e.level);
    plan::paint(
        Source {
            grid: e.grid().expect("a grid"),
            terrains: &def.terrains,
            size: (def.width, def.height),
            level: e.level,
            resolved: e.resolved.as_ref(),
            start: None,
            marks: &marks,
            preview: None,
            selection: None,
        },
        e.view,
        e.pane,
    )
}

#[test]
fn the_plan_marks_placements_on_their_cells() {
    use omnis_sim::omnis_core::Level;
    use omnis_vector::editor::plan::{self, Mark, START};
    use omnis_vector::minimap::DOOR;
    let mut app = in_editor("test:map:town");
    let def = editing(&app).def().unwrap();
    let data = app
        .world()
        .resource::<omnis_vector::shell::session::Packs>()
        .data
        .clone();
    let marks = plan::marks(&def, &data, Level::GROUND);
    assert!(
        marks.contains(&((11, 2), Mark::Portal { linked: true })),
        "the gate is linked: {marks:?}"
    );
    // The inn's site is an activity of the inn's kind: its icon, a bed (found by its service:
    // the owner moves the town's sites).
    let site = def
        .sites
        .iter()
        .find(|s| s.service == "base:service:inn")
        .expect("the inn")
        .clone();
    assert!(
        marks.contains(&(
            (site.x, site.y),
            Mark::Activity(Some(omnis_sim::omnis_data::ServiceKind::Inn))
        )),
        "{marks:?}"
    );
    let raster = painted(&app);
    assert!(
        in_plan_cell(&app, &raster, (11, 2), DOOR) > 0,
        "the portal's rectangle and circle"
    );
    assert!(
        in_plan_cell(&app, &raster, (site.x, site.y), START) > 0,
        "the site's icon"
    );
    assert_eq!(
        in_plan_cell(&app, &raster, (3, 4), START),
        0,
        "a plain cell"
    );
    // An encounter stamped marks its cell at once.
    stamp(
        &mut app,
        omnis_vector::editor::forms::Placing::Encounter,
        (3, 4),
    );
    assert!(
        editing(&app)
            .def()
            .unwrap()
            .encounters
            .iter()
            .any(|e| (e.x, e.y) == (3, 4)),
        "{:?}",
        editing(&app).message
    );
    let raster = painted(&app);
    assert!(
        in_plan_cell(&app, &raster, (3, 4), START) > 0,
        "the encounter's triangle"
    );
}

#[test]
fn a_new_encounter_starts_valid_and_the_form_keeps_the_loader_s_keys() {
    use common::editor::{field_of, type_into};
    use omnis_vector::editor::forms::Placing;
    use omnis_vector::editor::view;
    use omnis_vector::screen::ControlId;
    use omnis_vector::shell::session::Packs;
    let mut app = in_editor("test:map:town");
    let data = app.world().resource::<Packs>().data.clone();
    // Stamped with nothing typed: a free id, one stack of a loaded monster, the loader takes
    // the map, Save is live.
    stamp(&mut app, Placing::Encounter, (3, 4));
    let def = editing(&app).def().unwrap();
    let e = def
        .encounters
        .iter()
        .find(|e| (e.x, e.y) == (3, 4))
        .expect("the encounter");
    assert_eq!(e.id, "encounter_3_4");
    assert_eq!(e.stacks.len(), 1, "one stack to start");
    assert!(
        data.monsters.values().any(|m| m.id == e.stacks[0].0),
        "{}",
        e.stacks[0].0
    );
    assert!(
        editing(&app).status.errors.is_empty(),
        "{:?}",
        editing(&app).status.errors
    );
    let save = view::tools(editing(&app), &data)
        .control(ControlId::Edit(EditAct::Save))
        .expect("Save")
        .clone();
    assert_eq!(save.why_not, None, "Save is live");
    // A second encounter on the cell is refused before the document would replace anything.
    let steps = editing(&app).status.undo;
    stamp(&mut app, Placing::Encounter, (3, 4));
    assert!(
        editing(&app)
            .message
            .as_deref()
            .is_some_and(|m| m.contains("already has an encounter")),
        "{:?}",
        editing(&app).message
    );
    assert_eq!(editing(&app).status.undo, steps);
    // A taken id on another cell is refused too, the form standing.
    // The street (row 2): the owner's sites hold the rows above and below.
    stamp(&mut app, Placing::Encounter, (4, 2));
    press_edit(&mut app, EditAct::EditAt(0));
    let form = editing(&app).form.clone().expect("the form");
    assert_eq!(form.text_of("id"), "encounter_4_2", "a free id");
    type_into(
        &mut app,
        EditAct::Field(field_of(&form, "id")),
        "encounter_3_4",
    );
    press_edit(&mut app, EditAct::Apply);
    assert!(editing(&app).form.is_some(), "the form stands");
    assert!(
        editing(&app)
            .message
            .as_deref()
            .is_some_and(|m| m.contains("already on the map")),
        "{:?}",
        editing(&app).message
    );
    // The stacks stop at the loader's four.
    for _ in 0..3 {
        press_edit(&mut app, EditAct::ListAdd(0));
    }
    assert_eq!(editing(&app).form.as_ref().unwrap().rows_of(0).len(), 4);
    press_edit(&mut app, EditAct::ListAdd(0));
    assert_eq!(editing(&app).form.as_ref().unwrap().rows_of(0).len(), 4);
    assert!(
        editing(&app)
            .message
            .as_deref()
            .is_some_and(|m| m.contains("at most 4")),
        "{:?}",
        editing(&app).message
    );
    press_edit(&mut app, EditAct::Cancel);
    // A creature nothing answers to is placed, and the loader's words are said at once.
    press_edit(&mut app, EditAct::EditAt(0));
    let form = editing(&app).form.clone().unwrap();
    let rows = form.rows_of(0);
    type_into(
        &mut app,
        EditAct::Field(u8::try_from(rows[0][0]).unwrap()),
        "test:monster:nobody",
    );
    press_edit(&mut app, EditAct::Apply);
    assert!(editing(&app).form.is_none());
    assert!(
        editing(&app)
            .message
            .as_deref()
            .is_some_and(|m| m.starts_with("Placed; the loader says:")),
        "{:?}",
        editing(&app).message
    );
    assert!(!editing(&app).status.errors.is_empty());
    press_edit(&mut app, EditAct::Undo);
    assert!(
        editing(&app).status.errors.is_empty(),
        "{:?}",
        editing(&app).status.errors
    );
}

/// The palette offers "Activity" (owner, 2026-10-24: the category the services fall under) as a
/// stamp; a click places a service's site the inspector lists as a service, and its form names
/// the kind.
#[test]
fn an_activity_stamp_places_a_service_s_site_the_inspector_lists() {
    use omnis_vector::editor::form::FormKind;
    use omnis_vector::editor::forms::Placing;
    use omnis_vector::shell::session::Packs;
    let mut app = in_editor("test:map:town");
    let text = form_text(&app);
    assert!(
        !text.contains("Site") && !text.contains("Add here"),
        "the word Site and the Add row are gone: {text}"
    );
    let data = app.world().resource::<Packs>().data.clone();
    stamp(&mut app, Placing::Activity, (3, 4));
    let def = editing(&app).def().unwrap();
    let placed = def
        .sites
        .iter()
        .find(|s| s.x == 3 && s.y == 4)
        .expect("the site");
    assert_eq!(
        Some(placed.service.clone()),
        stamp::options(Placing::Activity, &data).first().cloned(),
        "nothing chosen: the stamp drops the packs' first service"
    );
    assert!(placed.service.starts_with("base:service:"));
    let text = form_text(&app);
    assert!(
        text.contains(&format!("Service {}", placed.service)),
        "{text}"
    );
    press_edit(&mut app, EditAct::EditAt(0));
    let form = editing(&app).form.clone().expect("the activity form");
    assert_eq!(form.kind, FormKind::Site);
    assert_eq!(form.choice_of("kind"), "Service site");
    assert_eq!(form.choice_of("service"), placed.service);
    assert!(form_text(&app).contains("Activity at (3, 4)"));
    press_edit(&mut app, EditAct::Cancel);
    // Its mark on the plan is its service's icon.
    let kind = data
        .services
        .values()
        .find(|s| s.id == placed.service)
        .map(|s| s.kind);
    assert!(kind.is_some());
    let marks =
        omnis_vector::editor::plan::marks(&def, &data, omnis_sim::omnis_core::Level::GROUND);
    assert!(marks.contains(&((3, 4), omnis_vector::editor::plan::Mark::Activity(kind))));
}

/// Escape opens the menu over a form and the form's field keeps the keyboard: Bevy's text input
/// gives the keyboard up on Escape since 0.20, and the letters typed after the menu closed chose
/// tools instead of reaching the note.
#[test]
fn escape_opens_the_menu_and_the_field_keeps_the_keyboard_beneath_it() {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::{Key, KeyboardInput};
    use common::app::{keyboard, keyboard_on};
    use common::editor::{field_entity, field_of, top_screen};
    use omnis_vector::editor::NoteOf;
    use omnis_vector::screen::ScreenId;
    let (mut app, window) = keyboard_on(in_editor("test:map:town"));
    app.update();
    app.world_mut().resource_mut::<Editing>().point((3, 4));
    app.update();
    press_edit(&mut app, EditAct::Note(NoteOf::Cell));
    let form = editing(&app).form.clone().expect("the note's form");
    let note = EditAct::Field(field_of(&form, "note"));
    let field = field_entity(&mut app, note).expect("the note field");
    let tool = editing(&app).tool;
    keyboard(&mut app, window, "sign");
    let escape = |app: &mut App| {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            app.world_mut().write_message(KeyboardInput {
                key_code: KeyCode::Escape,
                logical_key: Key::Escape,
                state,
                text: None,
                repeat: false,
                window,
            });
            app.update();
        }
    };
    escape(&mut app);
    assert_eq!(top_screen(&app), Some(ScreenId::EditorMenu));
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(field));
    escape(&mut app);
    assert_eq!(top_screen(&app), None, "the menu closes");
    // L is the lasso's key when no field holds the keyboard.
    keyboard(&mut app, window, "l");
    app.update();
    assert_eq!(
        editing(&app).form.as_ref().unwrap().text_of("note"),
        "signl"
    );
    assert_eq!(editing(&app).tool, tool, "no tool was chosen");
    press_edit(&mut app, EditAct::Cancel);
}
