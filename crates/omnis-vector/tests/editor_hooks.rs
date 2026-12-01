//! A cell's hook in the editor (universal hooks, step 5.6): the palette's Hook stamp drops a hook
//! that says a chosen text when its cell is entered; the picker takes several texts and the
//! properties set what each does; the form edits one whole, its requirements and effects as
//! text in the pack's form, and refuses what the loader would; the plan marks it, the cell
//! lists it, the move tool carries it and a right click copies a cell's hooks into the stamp.
//! Headless on the town, and on the engine's hooks fixture for hooks a pack wrote.

use crate::common;
use bevy::input::ButtonState;
use bevy::prelude::*;
use common::app::press_ui;
use common::editor::{
    arrow, editing, field_of, held, in_editor, in_editor_on, mouse, point_at, press_edit,
    top_screen, type_into,
};
use omnis_sim::omnis_core::Level;
use omnis_sim::omnis_data::edit::{Place, Target};
use omnis_sim::omnis_data::hook::{CellHook, HookEffect, HookOn, Phase, Rewrite};
use omnis_sim::omnis_data::{Data, MapDef};
use omnis_vector::editor::EditAct;
use omnis_vector::editor::brush::{self, Entry, Tool};
use omnis_vector::editor::form::{At, Change, Form, FormKind, Value};
use omnis_vector::editor::forms::Placing;
use omnis_vector::editor::plan::{self, Mark};
use omnis_vector::editor::stamp;
use omnis_vector::screen::{ControlId, ScreenId};
use omnis_vector::shell::editor::Editing;
use omnis_vector::shell::screen::Pressable;
use omnis_vector::shell::screen_text::screen_text;
use omnis_vector::shell::session::Packs;
use std::sync::Arc;

const HOOKED: &[&str] = &["crates/omnis-sim/tests/packs/hooked"];
const ROW: &str = "hooked:map:row";

fn data(app: &App) -> Arc<Data> {
    app.world().resource::<Packs>().data.clone()
}

fn def(app: &App) -> MapDef {
    editing(app).def().expect("a map")
}

fn depth(app: &App) -> usize {
    editing(app).status.undo
}

fn message(app: &App) -> String {
    editing(app).message.clone().unwrap_or_default()
}

fn valid(app: &App) {
    let errors = &editing(app).status.errors;
    assert!(errors.is_empty(), "{errors:?}");
}

/// Choose `entry` in the palette by its position, as its icon's press would.
fn choose(app: &mut App, entry: Entry) {
    let i = brush::palette(&def(app))
        .iter()
        .position(|e| *e == entry)
        .expect("in the palette");
    press_edit(app, EditAct::Brush(u8::try_from(i).unwrap()));
    assert_eq!(editing(app).entry, entry);
}

fn click(app: &mut App, cell: (u16, u16)) {
    point_at(app, cell, None);
    mouse(app, MouseButton::Left, ButtonState::Pressed);
    mouse(app, MouseButton::Left, ButtonState::Released);
}

fn right_click(app: &mut App, cell: (u16, u16)) {
    point_at(app, cell, None);
    mouse(app, MouseButton::Right, ButtonState::Pressed);
    mouse(app, MouseButton::Right, ButtonState::Released);
}

/// The hooks on `cell` of the ground, in the file's order.
fn hooks_at(app: &App, cell: (u16, u16)) -> Vec<CellHook> {
    let all = def(app).hooks;
    all.into_iter().filter(|h| (h.x, h.y) == cell).collect()
}

/// The form of the hook `id`, as the cell's list would open it.
fn form_of(app: &App, id: &str) -> Form {
    let key = Target::Hook { id: id.to_owned() };
    let facing = editing(app).facing;
    Form::existing(&key, &def(app), &data(app), facing).unwrap_or_else(|| panic!("hook {id}"))
}

fn set_text(form: &mut Form, label: &str, text: &str) {
    form.set_text(usize::from(field_of(form, label)), text.to_owned());
}

/// What the form would place.
fn placed(form: &Form, def: &MapDef) -> Result<CellHook, String> {
    match form.request(def)? {
        Change::Place(Place::Hook(hook)) => Ok(hook),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_hook_stamp_drops_a_hook_that_says_its_text_when_the_cell_is_entered() {
    let mut app = in_editor("test:map:town");
    let data = data(&app);
    let steps = depth(&app);
    choose(&mut app, Entry::Stamp(Placing::Hook));
    assert!(held(&app, Placing::Hook).is_empty(), "nothing chosen");
    let key = stamp::options(Placing::Hook, &data)
        .first()
        .cloned()
        .expect("the packs have text");
    assert!(data.registry.text.get(&key).is_some(), "{key}");
    click(&mut app, (7, 2));
    let hooks = hooks_at(&app, (7, 2));
    assert_eq!(hooks.len(), 1, "{hooks:?}");
    let hook = &hooks[0].hook;
    assert_eq!(hook.id, "hook_7_2");
    assert_eq!(
        (hook.on, hook.phase, hook.once),
        (HookOn::Enter, Phase::After, false)
    );
    assert_eq!(hook.then, [HookEffect::Message(key.clone())]);
    assert!(hook.requires.is_empty() && hook.when_state.is_none());
    assert_eq!(message(&app), "Hook hook_7_2 placed at (7, 2)");
    assert_eq!(depth(&app), steps + 1);
    valid(&app);
    // The plan marks the cell and the cell lists it.
    let marks = plan::marks(&def(&app), &data, Level::GROUND);
    assert!(marks.contains(&((7, 2), Mark::Hook)), "{marks:?}");
    let here = editing(&app).here_at((7, 2));
    assert!(here.iter().any(|h| h.label == "Hook hook_7_2"), "{here:?}");
    let above = plan::marks(&def(&app), &data, Level(1));
    assert!(!above.iter().any(|(_, m)| *m == Mark::Hook), "{above:?}");
    // A second click on the cell adds a second, its id minted apart.
    click(&mut app, (7, 2));
    let ids: Vec<_> = hooks_at(&app, (7, 2))
        .into_iter()
        .map(|h| h.hook.id)
        .collect();
    assert_eq!(ids, ["hook_7_2", "hook_7_2_2"]);
    valid(&app);
    press_edit(&mut app, EditAct::Undo);
    press_edit(&mut app, EditAct::Undo);
    assert!(def(&app).hooks.is_empty());
}

#[test]
fn two_texts_drop_two_hooks_and_the_properties_set_what_each_does() {
    let mut app = in_editor("test:map:town");
    let data = data(&app);
    let keys = stamp::options(Placing::Hook, &data);
    assert!(keys.len() >= 2, "{keys:?}");
    choose(&mut app, Entry::Stamp(Placing::Hook));
    press_edit(&mut app, EditAct::Pick);
    assert_eq!(top_screen(&app), Some(ScreenId::EditorPick));
    for row in [0, 1] {
        let act = ControlId::Edit(EditAct::PickToggle(row));
        press_ui(&mut app, Pressable(act));
    }
    // A hook has properties: what it answers, when, and what it does.
    press_ui(&mut app, Pressable(ControlId::Edit(EditAct::PickFinish)));
    assert_eq!(top_screen(&app), Some(ScreenId::EditorProps));
    let text = screen_text(app.world());
    assert!(text.contains("HOOK PROPERTIES"), "{text}");
    for label in ["on", "phase", "once", "requires", "then"] {
        assert!(text.contains(label), "{label}: {text}");
    }
    let form = editing(&app).picking.as_ref().unwrap().props[1].clone();
    assert_eq!(form.kind, FormKind::Hook);
    // The second answers once, and gives gold besides its text.
    let then = format!("[Message(\"{}\"), GiveGold(5)]", keys[1]);
    {
        let mut editing = app.world_mut().resource_mut::<Editing>();
        editing.typed_in(EditAct::Prop(1, field_of(&form, "then")), then);
    }
    let once = ControlId::Edit(EditAct::Prop(1, field_of(&form, "once")));
    press_ui(&mut app, Pressable(once));
    press_ui(&mut app, Pressable(ControlId::Edit(EditAct::PropsFinish)));
    assert_eq!(top_screen(&app), None, "{}", message(&app));
    assert_eq!(
        held(&app, Placing::Hook),
        [keys[0].clone(), keys[1].clone()]
    );
    click(&mut app, (7, 2));
    let hooks = hooks_at(&app, (7, 2));
    assert_eq!(hooks.len(), 2, "{hooks:?}");
    assert_eq!(hooks[0].hook.then, [HookEffect::Message(keys[0].clone())]);
    assert!(!hooks[0].hook.once);
    assert_eq!(
        hooks[1].hook.then,
        [
            HookEffect::Message(keys[1].clone()),
            HookEffect::GiveGold(5)
        ]
    );
    assert!(hooks[1].hook.once);
    assert_eq!(
        (hooks[0].hook.id.as_str(), hooks[1].hook.id.as_str()),
        ("hook_7_2", "hook_7_2_2")
    );
    valid(&app);
}

/// The properties refuse what the loader would, the modal standing: a before-hook refuses or
/// rewrites and does nothing else.
#[test]
fn the_properties_refuse_a_hook_the_loader_would() {
    let mut app = in_editor("test:map:town");
    choose(&mut app, Entry::Stamp(Placing::Hook));
    press_edit(&mut app, EditAct::Props);
    assert_eq!(top_screen(&app), Some(ScreenId::EditorProps));
    let form = editing(&app).picking.as_ref().unwrap().props[0].clone();
    assert_eq!(form.choice_of("phase"), "After");
    // After, then round to Before: a message is not a before-hook's to give.
    arrow(&mut app, EditAct::Prop(0, field_of(&form, "phase")), true);
    let now = editing(&app).picking.as_ref().unwrap().props[0].clone();
    assert_eq!(now.choice_of("phase"), "Before");
    press_ui(&mut app, Pressable(ControlId::Edit(EditAct::PropsFinish)));
    assert_eq!(
        top_screen(&app),
        Some(ScreenId::EditorProps),
        "the modal stands"
    );
    assert!(
        message(&app).contains("is before: it does one thing, Refuse or Rewrite"),
        "{}",
        message(&app)
    );
}

#[test]
fn the_form_edits_a_pack_s_hook_whole_and_refuses_what_the_loader_would() {
    let app = in_editor_on(HOOKED, ROW);
    let def = def(&app);
    // The ward as the pack wrote it.
    let form = form_of(&app, "ward");
    assert_eq!(form.kind, FormKind::Hook);
    assert_eq!(form.heading, "Hook ward");
    assert_eq!(form.text_of("id"), "ward");
    assert_eq!((form.number_of("x"), form.number_of("y")), (2, 0));
    assert_eq!(
        (form.choice_of("on"), form.choice_of("phase")),
        ("Enter", "Before")
    );
    assert!(!form.flag_of("once"));
    assert_eq!(
        form.text_of("requires"),
        "[Flag(name:\"hooked:flag:pressed\",min:1)]"
    );
    assert_eq!(form.text_of("then"), "[Refuse(\"hooked:text:warded\")]");
    // Unchanged, it places the hook it was filled from.
    let ward = def.hooks.iter().find(|h| h.hook.id == "ward").unwrap();
    assert_eq!(placed(&form, &def).as_ref(), Ok(ward));
    // Its cell is the form's to change.
    let mut moved = form.clone();
    moved.set(usize::from(field_of(&moved, "x")), 3);
    let there = placed(&moved, &def).expect("moved");
    assert_eq!((there.x, there.y, there.hook.id.as_str()), (3, 0, "ward"));
    // A cell's hook answers an entering or a door, never a use: the choice offers no verb.
    let on = &form.fields[usize::from(field_of(&form, "on"))];
    match &on.value {
        Value::Choice { options, .. } => assert_eq!(options, &["Enter", "Door"]),
        other => panic!("{other:?}"),
    }
    // Text that is not the pack's form is said, with the field's name.
    let mut bad = form.clone();
    set_text(&mut bad, "then", "[Refuse(]");
    let why = placed(&bad, &def).expect_err("not effects");
    assert!(why.starts_with("then: "), "{why}");
    let mut bad = form.clone();
    set_text(&mut bad, "requires", "[Flag(name: 3)]");
    let why = placed(&bad, &def).expect_err("not requirements");
    assert!(why.starts_with("requires: "), "{why}");
    // What the loader refuses of a cell's hook, the form refuses in the loader's words.
    let mut bad = form.clone();
    set_text(&mut bad, "then", "[]");
    assert_eq!(
        placed(&bad, &def),
        Err("hook 'ward' needs 1..=8 effects".to_owned())
    );
    let mut bad = form.clone();
    set_text(&mut bad, "then", "[Remove]");
    let why = placed(&bad, &def).expect_err("a cell has no thing");
    assert!(why.starts_with("hook 'ward' "), "{why}");
    // An id another of the map's cell hooks has is refused; its own is kept.
    let mut bad = form.clone();
    set_text(&mut bad, "id", "plate");
    assert_eq!(
        placed(&bad, &def),
        Err("a hook plate is already on the map".to_owned())
    );
    // A fifth hook on a cell is refused: the plate's cell holds three, and takes one more.
    let at = At {
        level: Level::GROUND,
        x: 1,
        y: 0,
        facing: editing(&app).facing,
    };
    let fourth = Form::placing(Placing::Hook, &def, &data(&app), at, None);
    let fourth = placed(&fourth, &def).expect("a fourth");
    assert_eq!(
        (fourth.x, fourth.y, fourth.hook.id.as_str()),
        (1, 0, "hook_1_0")
    );
    let mut full = def.clone();
    full.hooks.push(fourth);
    let fifth = Form::placing(Placing::Hook, &full, &data(&app), at, None);
    assert_eq!(
        placed(&fifth, &full),
        Err("cell (1, 0) already holds 4 hooks".to_owned())
    );
    // One of the four is still its own to edit.
    let key = Target::Hook { id: "slide".into() };
    let slide = Form::existing(&key, &full, &data(&app), at.facing).expect("the slide");
    assert!(placed(&slide, &full).is_ok(), "{:?}", placed(&slide, &full));
}

/// The form through the editor's own path: the slide is opened from its cell's list, set to
/// land a cell further on, applied as one step, and the loader takes the map.
#[test]
fn a_hook_s_form_is_opened_from_its_cell_changed_and_applied() {
    let mut app = in_editor_on(HOOKED, ROW);
    let steps = depth(&app);
    click_cell(&mut app, (1, 0));
    let here = editing(&app).here();
    let labels: Vec<_> = here.iter().map(|h| h.label.as_str()).collect();
    assert_eq!(labels, ["Hook slide", "Hook plate", "Hook barred"]);
    press_edit(&mut app, EditAct::EditAt(0));
    let form = editing(&app).form.clone().expect("the form");
    assert_eq!(form.heading, "Hook slide");
    // Its fields stand under their headings in the inspector.
    let text = screen_text(app.world());
    for heading in [
        "Hook slide",
        "IDENTITY",
        "ANSWERS",
        "DOES",
        "requires",
        "then",
    ] {
        assert!(
            text.contains(&format!("\"{heading}\"")),
            "{heading}: {text}"
        );
    }
    type_into(
        &mut app,
        EditAct::Field(field_of(&form, "then")),
        "[Rewrite(Enter(x: 2, y: 0))]",
    );
    press_edit(&mut app, EditAct::Apply);
    assert!(editing(&app).form.is_none(), "{}", message(&app));
    assert_eq!(depth(&app), steps + 1);
    let slide = hooks_at(&app, (1, 0)).remove(0);
    assert_eq!(
        slide.hook.then,
        [HookEffect::Rewrite(Rewrite::Enter {
            level: Level::GROUND,
            x: 2,
            y: 0
        })]
    );
    valid(&app);
    // Removed from the list, it is gone and the others stay.
    press_edit(&mut app, EditAct::RemoveAt(0));
    let ids: Vec<_> = hooks_at(&app, (1, 0))
        .into_iter()
        .map(|h| h.hook.id)
        .collect();
    assert_eq!(ids, ["plate", "barred"]);
    valid(&app);
}

/// Put the cursor on `cell` with the select tool's plain click, changing nothing.
fn click_cell(app: &mut App, cell: (u16, u16)) {
    let mut editing = app.world_mut().resource_mut::<Editing>();
    editing.cursor = cell;
    editing.revision = editing.revision.wrapping_add(1);
    app.update();
}

#[test]
fn the_move_tool_carries_a_hook_to_another_cell() {
    let mut app = in_editor("test:map:town");
    choose(&mut app, Entry::Stamp(Placing::Hook));
    click(&mut app, (7, 2));
    let steps = depth(&app);
    press_edit(&mut app, EditAct::Tool(Tool::Move));
    point_at(&mut app, (7, 2), None);
    mouse(&mut app, MouseButton::Left, ButtonState::Pressed);
    point_at(&mut app, (5, 2), None);
    app.update();
    mouse(&mut app, MouseButton::Left, ButtonState::Released);
    assert_eq!(message(&app), "Hook hook_7_2 moved to (5, 2)");
    assert!(hooks_at(&app, (7, 2)).is_empty());
    assert_eq!(hooks_at(&app, (5, 2)).len(), 1);
    assert_eq!(depth(&app), steps + 1);
    valid(&app);
}

/// A right click on a cell that holds hooks takes them all into the stamp, the ones that say
/// nothing among them (named by their ids), and a click drops copies with fresh ids.
#[test]
fn a_right_click_copies_a_cell_s_hooks_into_the_stamp() {
    let mut app = in_editor_on(HOOKED, ROW);
    let data = data(&app);
    right_click(&mut app, (1, 0));
    assert_eq!(editing(&app).entry, Entry::Stamp(Placing::Hook));
    assert_eq!(
        held(&app, Placing::Hook),
        ["Rewrite", "hooked:text:click", "hooked:text:barred"]
    );
    assert_eq!(
        editing(&app).stamps.summary(Placing::Hook, &data),
        "Rewrite, click, barred"
    );
    // The picker's Finish keeps the one that says nothing: it is not the picker's to drop.
    press_edit(&mut app, EditAct::Pick);
    press_ui(&mut app, Pressable(ControlId::Edit(EditAct::PickFinish)));
    press_ui(&mut app, Pressable(ControlId::Edit(EditAct::PropsFinish)));
    assert_eq!(top_screen(&app), None, "{}", message(&app));
    assert_eq!(held(&app, Placing::Hook).len(), 3);
    let before = def(&app).hooks.len();
    click(&mut app, (3, 0));
    let copies = hooks_at(&app, (3, 0));
    let ids: Vec<_> = copies.iter().map(|h| h.hook.id.as_str()).collect();
    assert_eq!(ids, ["hook_3_0", "hook_3_0_2", "hook_3_0_3"]);
    assert_eq!(def(&app).hooks.len(), before + 3);
    let originals = hooks_at(&app, (1, 0));
    for (copy, original) in copies.iter().zip(&originals) {
        assert_eq!(copy.hook.then, original.hook.then);
        assert_eq!(copy.hook.phase, original.hook.phase);
        assert_eq!(copy.hook.requires, original.hook.requires);
    }
}

/// A selection moved carries the hooks of its cells with it (the inn's block of the town, a
/// loop round its six cells, moved eight across and two down).
#[test]
fn a_selection_moved_carries_the_hooks_of_its_cells() {
    let mut app = in_editor("test:map:town");
    choose(&mut app, Entry::Stamp(Placing::Hook));
    click(&mut app, (1, 1));
    assert_eq!(hooks_at(&app, (1, 1)).len(), 1);
    press_edit(&mut app, EditAct::Tool(Tool::Lasso));
    point_at(&mut app, (0, 0), None);
    mouse(&mut app, MouseButton::Left, ButtonState::Pressed);
    for cell in [(1, 0), (2, 0), (2, 1), (1, 1), (0, 1)] {
        point_at(&mut app, cell, None);
        app.update();
    }
    mouse(&mut app, MouseButton::Left, ButtonState::Released);
    let steps = depth(&app);
    press_edit(&mut app, EditAct::Tool(Tool::Move));
    point_at(&mut app, (1, 0), None);
    mouse(&mut app, MouseButton::Left, ButtonState::Pressed);
    point_at(&mut app, (9, 2), None);
    app.update();
    mouse(&mut app, MouseButton::Left, ButtonState::Released);
    assert_eq!(depth(&app), steps + 1, "{}", message(&app));
    assert!(hooks_at(&app, (1, 1)).is_empty());
    let moved = hooks_at(&app, (9, 3));
    assert_eq!(moved.len(), 1, "{:?}", def(&app).hooks);
    assert_eq!(
        moved[0].hook.id, "hook_1_1",
        "the same hook, on its new cell"
    );
}

/// Two hooks that say the same text are two in the stamp: a copy keeps each, and the picker's
/// Finish does not make the second a copy of the first.
#[test]
fn two_hooks_that_say_the_same_text_are_each_kept_in_the_stamp() {
    let mut app = in_editor("test:map:town");
    choose(&mut app, Entry::Stamp(Placing::Hook));
    click(&mut app, (7, 2));
    click(&mut app, (7, 2));
    let key = match &hooks_at(&app, (7, 2))[0].hook.then[0] {
        HookEffect::Message(key) => key.clone(),
        other => panic!("{other:?}"),
    };
    // The second gives gold besides.
    click_cell(&mut app, (7, 2));
    press_edit(&mut app, EditAct::EditAt(1));
    let form = editing(&app).form.clone().expect("the form");
    let then = format!("[Message(\"{key}\"), GiveGold(5)]");
    type_into(&mut app, EditAct::Field(field_of(&form, "then")), &then);
    press_edit(&mut app, EditAct::Apply);
    assert!(editing(&app).form.is_none(), "{}", message(&app));
    right_click(&mut app, (7, 2));
    assert_eq!(held(&app, Placing::Hook), [key.clone(), key.clone()]);
    press_edit(&mut app, EditAct::Pick);
    press_ui(&mut app, Pressable(ControlId::Edit(EditAct::PickFinish)));
    press_ui(&mut app, Pressable(ControlId::Edit(EditAct::PropsFinish)));
    assert_eq!(top_screen(&app), None, "{}", message(&app));
    let effects: Vec<usize> = editing(&app)
        .stamps
        .held(Placing::Hook)
        .iter()
        .map(|p| match p {
            Place::Hook(h) => h.hook.then.len(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(effects, [1, 2]);
}
