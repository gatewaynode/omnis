//! What the writer produces, the loader reads back unchanged: the editor and the game share
//! one code path (PRD §10).

use crate::common;

use omnis_data::ron_io::{from_str, read_ron, to_string, write_ron};
use omnis_data::{
    Ability, Disarm, MapDef, Requirement, Skill, TextFile, Tileset, Trap, load_packs,
};
use std::path::Path;

#[test]
fn structs_survive_text_and_back() {
    let data = common::load_test_packs();
    for map in data.maps.values() {
        let text = to_string(&map.def).unwrap();
        let back: MapDef = from_str(&text, Path::new("memory")).unwrap();
        assert_eq!(back, map.def, "{}", map.def.id);
    }
    for tileset in data.tilesets.values() {
        let text = to_string(tileset).unwrap();
        let back: Tileset = from_str(&text, Path::new("memory")).unwrap();
        assert_eq!(&back, tileset, "{}", tileset.id);
    }
}

#[test]
fn a_rewritten_pack_loads_identically() {
    let data = common::load_test_packs();
    let dir = common::scratch("rewritten-pack");
    write_ron(&dir.join("pack.ron"), &data.packs[1]).unwrap();
    for (i, map) in data.maps.values().enumerate() {
        write_ron(&dir.join(format!("data/maps/m{i}.ron")), &map.def).unwrap();
    }
    for (i, tileset) in data.tilesets.values().enumerate() {
        write_ron(&dir.join(format!("data/tiles/t{i}.ron")), tileset).unwrap();
    }
    for (i, monster) in data.monsters.values().enumerate() {
        write_ron(&dir.join(format!("data/monsters/m{i}.ron")), monster).unwrap();
    }
    for (i, spell) in data.spells.values().enumerate() {
        write_ron(&dir.join(format!("data/spells/s{i}.ron")), spell).unwrap();
    }
    // Regions keep only their resolved form; the files go across as written.
    let regions = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/omnis-sim/tests/packs/test/data/regions");
    for entry in std::fs::read_dir(&regions).unwrap() {
        let path = entry.unwrap().path();
        let to = dir.join("data/regions").join(path.file_name().unwrap());
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(&path, to).unwrap();
    }
    for (lang, table) in &data.text {
        let entries = table
            .iter()
            .map(|(k, v)| (data.registry.text.name(*k).unwrap().to_owned(), v.clone()))
            .collect();
        write_ron(
            &dir.join(format!("text/{lang}/all.ron")),
            &TextFile { schema: 1, entries },
        )
        .unwrap();
    }
    // Written anew, so sealed anew at the same version.
    omnis_data::seal::seal(&dir, Some(&data.packs[1].version)).unwrap();
    let again = load_packs(&[&common::base_pack(), &dir]).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(again.maps, data.maps);
    assert_eq!(again.tilesets, data.tilesets);
    assert_eq!(again.monsters, data.monsters);
    assert_eq!(again.spells, data.spells);
    assert_eq!(again.text, data.text);
    assert_eq!(again.regions, data.regions);
    assert_eq!(again.registry, data.registry);
    assert_ne!(
        again.fingerprints, data.fingerprints,
        "formatting differs, so the content hash does"
    );

    let read: MapDef = read_ron(&dir.join("data/maps/m0.ron"), Path::new("m0")).unwrap();
    assert_eq!(read, data.maps.values().next().unwrap().def);
}

/// The pack hash, the world fingerprint and the world id are taken over pretty RON, so its lines
/// end with LF on every platform. ron's own default is CRLF on Windows: on macOS and Linux this
/// holds by default and the assertion bites on the Windows job, where the golden replays would
/// otherwise fail with their fingerprints.
#[test]
fn pretty_ron_ends_its_lines_with_lf_on_every_platform() {
    let data = common::load_test_packs();
    let map = data.maps.values().next().unwrap();
    let text = to_string(&map.def).unwrap();
    assert!(text.lines().count() > 1, "pretty: one line a field");
    assert!(!text.contains('\r'), "{}", map.def.id);
}

/// A disarm is written in one of two forms and each is read back as written (step 8, D4): the
/// skill form with its skill bare, as packs have always written it, and the tool form with an
/// ability. Each becomes its own requirement.
#[test]
fn both_forms_of_a_disarm_read_and_are_written_back() {
    let read = |text: &str| from_str::<Disarm>(text, Path::new("memory")).unwrap();
    let trap = |disarm: &Disarm| Trap {
        find: None,
        safe: "safe".to_owned(),
        disarm: Some(disarm.clone()),
    };
    let requires = |disarm: &Disarm| trap(disarm).disarming().expect("offered").requires;
    let tools = "base:item:thieves_tools";

    let skill = read(&format!(
        "(skill: SleightOfHand, dc: 12, tool: Some(\"{tools}\"))"
    ));
    assert_eq!(
        (skill.skill, skill.ability),
        (Some(Skill::SleightOfHand), None)
    );
    let text = to_string(&skill).unwrap();
    assert!(text.contains("skill: SleightOfHand"), "{text}");
    assert!(!text.contains("ability"), "{text}");
    assert_eq!(read(&text), skill);
    assert_eq!(
        requires(&skill),
        [
            Requirement::Item {
                id: tools.to_owned(),
                consume: false
            },
            Requirement::Skill {
                skill: Skill::SleightOfHand,
                dc: 12
            },
        ]
    );

    let tool = read(&format!(
        "(ability: Some(Dexterity), dc: 15, tool: Some(\"{tools}\"))"
    ));
    assert_eq!((tool.skill, tool.ability), (None, Some(Ability::Dexterity)));
    let text = to_string(&tool).unwrap();
    assert!(!text.contains("skill"), "{text}");
    assert_eq!(read(&text), tool);
    assert_eq!(
        requires(&tool),
        [Requirement::Tool {
            tool: tools.to_owned(),
            ability: Ability::Dexterity,
            dc: 15
        }]
    );

    // An ability with no tool is a bare ability check.
    let bare = read("(ability: Some(Strength), dc: 10)");
    assert_eq!(
        requires(&bare),
        [Requirement::Ability {
            ability: Ability::Strength,
            dc: 10
        }]
    );
}
