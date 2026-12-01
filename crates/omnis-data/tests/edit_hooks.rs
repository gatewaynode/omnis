//! A cell's hook in the editor's document (universal hooks, step 5.6): placed, replaced and
//! removed by its id as any placement; it goes with its cell when the map grows or is cut, the
//! cells a hook names go with the map too, and a removed level takes its hooks. On the hooks
//! fixture (`crates/omnis-sim/tests/packs/hooked`).

use crate::common::{base_pack, copy_pack, fixture_pack, test_pack};
use omnis_core::{Facing, Level};
use omnis_data::edit::{Document, Edit, EditError, Place, Session, Target, words};
use omnis_data::hook::{CellHook, Hook, HookEffect, HookOn, Phase, Raise, Rewrite};
use omnis_data::{Data, load_packs};
use std::path::PathBuf;

fn with_fixture(name: &str) -> Data {
    let roots = [base_pack(), test_pack(), fixture_pack(name)];
    let roots: Vec<&std::path::Path> = roots.iter().map(PathBuf::as_path).collect();
    load_packs(&roots).unwrap_or_else(|report| panic!("{name}: {report}"))
}

fn open(data: &Data, id: &str) -> Document {
    let map = data.registry.maps.get(id).unwrap_or_else(|| panic!("{id}"));
    let def = data.maps[&map].def.clone();
    let name = id.rsplit(':').next().unwrap();
    Document::from_def(&format!("data/maps/{name}.ron"), def).unwrap_or_else(|e| panic!("{e:?}"))
}

/// A hook that says the plate's click when its cell is entered.
fn chime(level: i8, x: u16, y: u16) -> CellHook {
    CellHook {
        level: Level(level),
        x,
        y,
        hook: Hook {
            id: "chime".into(),
            on: HookOn::Enter,
            phase: Phase::After,
            when_state: None,
            requires: Vec::new(),
            then: vec![HookEffect::Message("hooked:text:click".into())],
            once: false,
        },
    }
}

fn extend(north: i16, east: i16, south: i16, west: i16) -> Edit {
    Edit::Extend {
        north,
        east,
        south,
        west,
    }
}

/// Each cell hook as `(id, x, y)`, in the file's order.
fn hooked(doc: &Document) -> Vec<(String, u16, u16)> {
    let def = doc.def();
    def.hooks
        .iter()
        .map(|h| (h.hook.id.clone(), h.x, h.y))
        .collect()
}

#[test]
fn a_cell_s_hook_is_placed_replaced_and_removed_by_its_id() {
    let data = with_fixture("hooked");
    let mut doc = open(&data, "hooked:map:row");
    let before = doc.def();
    assert_eq!(before.hooks.len(), 4);
    let place = Place::Hook(chime(0, 3, 0));
    assert_eq!(place.key(), Some(Target::Hook { id: "chime".into() }));
    assert_eq!(words::place(&place), "hook chime at (3, 0)");
    doc.place(place).unwrap();
    assert_eq!(hooked(&doc).last().unwrap(), &("chime".to_owned(), 3, 0));
    assert_eq!(doc.def().hooks.len(), 5);
    assert_eq!(doc.validate(Some(&data)), vec![], "the loader takes it");
    // The same id again is the same hook, moved: nothing is added.
    doc.place(Place::Hook(chime(0, 2, 0))).unwrap();
    assert_eq!(doc.def().hooks.len(), 5);
    assert_eq!(hooked(&doc).last().unwrap(), &("chime".to_owned(), 2, 0));
    doc.undo().unwrap();
    assert_eq!(hooked(&doc).last().unwrap(), &("chime".to_owned(), 3, 0));
    // Removed by its id; what is not there cannot be.
    let gone = Place::Remove(Target::Hook { id: "chime".into() });
    assert_eq!(words::place(&gone), "removed hook chime");
    doc.place(gone.clone()).unwrap();
    assert_eq!(doc.def(), before);
    assert!(matches!(doc.place(gone), Err(EditError::NoSuchTarget(_))));
    // One of the map's own goes the same way.
    doc.place(Place::Remove(Target::Hook { id: "ward".into() }))
        .unwrap();
    assert!(hooked(&doc).iter().all(|(id, ..)| id != "ward"));
    assert_eq!(doc.validate(Some(&data)), vec![]);
}

/// The row grown to the west and north: every hook is on its own cell still, the cell the
/// slide lands on and the door the lever opens are the same cell and door, and the loader
/// takes the map. Cut back, it is the map it was.
#[test]
fn a_grow_moves_the_hooks_and_the_cells_they_name() {
    let data = with_fixture("hooked");
    let mut doc = open(&data, "hooked:map:row");
    let before = doc.def();
    let was = hooked(&doc);
    doc.edit(extend(1, 0, 0, 2)).unwrap();
    let after = doc.def();
    let moved: Vec<_> = was
        .iter()
        .map(|(id, x, y)| (id.clone(), x + 2, y + 1))
        .collect();
    assert_eq!(hooked(&doc), moved);
    let slide = after.hooks.iter().find(|h| h.hook.id == "slide").unwrap();
    assert_eq!(
        slide.hook.then,
        [HookEffect::Rewrite(Rewrite::Enter {
            level: Level::GROUND,
            x: 2,
            y: 1
        })]
    );
    let lever = after.objects.iter().find(|o| o.id == "lever").unwrap();
    assert_eq!(
        lever.hooks[0].then,
        [HookEffect::Raise(Raise::Door {
            level: Level::GROUND,
            x: 2,
            y: 1,
            facing: Facing::East,
            open: true
        })]
    );
    assert_eq!(doc.validate(Some(&data)), vec![]);
    doc.edit(extend(-1, 0, 0, -2)).unwrap();
    assert_eq!(doc.def(), before);
}

/// A cut drops the hooks of the cells that go, and says so before it is made.
#[test]
fn a_cut_drops_the_hooks_of_the_cells_that_go_and_lists_them() {
    let data = with_fixture("hooked");
    let mut doc = open(&data, "hooked:map:row");
    let cut = extend(0, -2, 0, 0);
    let lost = doc.losses(&cut).unwrap();
    assert!(
        lost.things.contains(&"hook ward at (2, 0)".to_owned()),
        "{:?}",
        lost.things
    );
    assert!(
        !lost.things.iter().any(|t| t.contains("plate")),
        "{:?}",
        lost.things
    );
    doc.edit(cut).unwrap();
    assert_eq!(
        hooked(&doc),
        [
            ("slide".to_owned(), 1, 0),
            ("plate".to_owned(), 1, 0),
            ("barred".to_owned(), 1, 0)
        ]
    );
}

/// A level removed takes the hooks on it, as it takes everything placed there.
#[test]
fn a_removed_level_takes_its_hooks() {
    let data = with_fixture("levels");
    let mut doc = open(&data, "levels:map:tower");
    let level = doc.def().levels[0].level;
    doc.place(Place::Hook(chime(level, 0, 0))).unwrap();
    doc.place(Place::Hook(CellHook {
        hook: Hook {
            id: "ground".into(),
            ..chime(0, 0, 0).hook
        },
        ..chime(0, 0, 0)
    }))
    .unwrap();
    doc.edit(Edit::LevelRemove { level }).unwrap();
    assert_eq!(hooked(&doc), [("ground".to_owned(), 0, 0)]);
}

/// A note may be written about a cell's hook, by its id, as about an object or a lore.
#[test]
fn a_note_on_a_cell_s_hook_is_not_an_orphan() {
    let data = with_fixture("hooked");
    let scratch = copy_pack(&fixture_pack("hooked"), "edit-hooks-notes");
    let mut session = Session::new(vec![base_pack(), test_pack(), scratch]).unwrap();
    session
        .set_note("hooked:map:row/plate", Some("Arms the ward."))
        .unwrap();
    session
        .set_note("hooked:map:row/nothing", Some("Not on the map."))
        .unwrap();
    assert_eq!(session.orphaned_notes(&data), ["hooked:map:row/nothing"]);
}
