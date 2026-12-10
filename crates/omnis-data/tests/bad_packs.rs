//! Known-bad packs are refused with the complete expected error list, never a panic.

use crate::common;

use omnis_data::load_packs;
use std::path::Path;

fn messages(name: &str) -> Vec<String> {
    match load_packs(&[&common::bad_pack(name)]) {
        Ok(_) => panic!("{name} loaded"),
        Err(report) => report.messages(),
    }
}

#[test]
fn missing_manifest() {
    let m = messages("missing-manifest");
    assert_eq!(m.len(), 1);
    assert!(m[0].starts_with("cannot read:"), "{m:?}");
}

#[test]
fn unsupported_schema() {
    assert_eq!(
        messages("bad-schema"),
        ["schema 2 is not supported; this build reads schema 1"]
    );
}

#[test]
fn syntax_error_names_the_line() {
    let report = load_packs(&[&common::bad_pack("syntax-error")]).unwrap_err();
    assert_eq!(report.errors.len(), 1);
    let e = &report.errors[0];
    assert_eq!(
        e.line,
        Some(5),
        "the missing comma is noticed at the next field"
    );
    assert!(e.message.starts_with("parse error:"), "{}", e.message);
    assert!(e.file.ends_with(Path::new("syntax-error/pack.ron")));
}

#[test]
fn every_error_in_a_broken_pack_is_reported() {
    let expected = [
        // pack.ron
        "pack id 'Broken' is not [a-z0-9_-]+",
        "depends on 'base', which is not loaded before this pack",
        // data/tiles/bad.ron
        "surface 'floor' declares (0, 0) twice",
        "surface 'floor' slot depth 5 is beyond detail_depth",
        "surface 'floor' slot offset 3 is beyond width",
        "surface 'floor' slot path '../../etc/passwd.png': path must not contain '.' or '..' components",
        "surface 'floor' slot path 'assets/floor.exe': file type is not allowed",
        // data/maps/glyph.ron
        "terrain glyph '.' is used twice",
        "terrain glyph '-' is reserved for edges and portals",
        "terrain glyph '/' is reserved for edges and portals",
        "terrain 'floor' visibility_depth must be 1..=32",
        "start (2, 0) is outside the map",
        "portal at (5, 5) is outside the map",
        "portal at (5, 5) has no marker; every portal must be visible",
        "tile (1, 0) height 'x' must be a whole number within -4096..=4096",
        "heights row 1 has 3 numbers; a 2-tile-wide map needs 2",
        "tile (1, 0) has unknown glyph '?'",
        // data/maps/heights.ron
        "tile (1, 0) west ramp joins heights 24 and 0, more than 16 apart",
        // data/maps/levels.ron (M8.5 step 1b): shapes on load, then the site at resolution
        "terrain glyph '_' is reserved for no ground",
        "site at (0, 0) is on level 5, which the map does not have",
        "level 0 is the map's own layout; another level needs another number",
        "level 2: layout has 1 rows; a 1-tile-high map needs 3",
        "site at (0, 0) names service 'broken:service:none', which is not defined by any loaded pack",
        "map 'broken:map:levels' belongs to no region",
        // notes/bad.ron (M5.1): checked on load, never hashed into the seal
        "note key 'Not a key' is not a content id, or one followed by '/' and a path",
        "note key 'broken:map:glyph/' is not a content id, or one followed by '/' and a path",
        "note 'broken:map:glyph/0/1,1' is over the size limit",
        // data/maps/stairs.ron (M8.5 step 1c)
        "the stair entry at (1, 0) is not on a stair",
        "the stair up at (0, 0) has no entry in `stairs` saying which way it rises",
        "map 'broken:map:stairs' belongs to no region",
        // data/maps/refs.ron: encounters
        "encounter 0 at (9, 9) is outside the map",
        "encounter 0 stack count must be at least 1",
        "encounter 1 has no stacks",
        "encounter 2 shares tile (0, 0) with encounter 1",
        "encounter 2 has more than 4 stacks",
        // M8.5 7h2: an encounter is named by its id, unique in the map
        "encounter 'twin' shares its id with an object or another encounter",
        "random chance_percent must be 0..=100",
        "random entry 0 weight must be at least 1",
        "random entry 0 has no stacks",
        "random entry 1 count needs dice",
        // data/maps/rows.ron
        "layout row 1 has 7 characters; a 2-tile-wide map needs 5",
        // text/en/strings.ron
        "id 'not-an-id' is not of the form pack:text:name",
        // resolution, maps in id order: glyph, refs, rows
        "wall front surface 'nowhere' is not in tileset 'broken:tileset:bad'",
        "wall left surface 'floor' is a Floor surface, not WallLeft",
        "terrain floor surface 'sky' is a Ceiling surface, not Floor",
        "terrain ceiling surface 'floor' is a Floor surface, not Ceiling",
        "terrain block surface 'sky' is a Ceiling surface, not Block",
        "open door surface 'floor' is a Floor surface, not DoorFrame",
        // glyph.ron's portal is linked from refs.ron's 'refs-b', whose cell ahead is off its map
        "portal 'glyph-out' at (5, 5) lands ahead of 'refs-b' on 'broken:map:refs', outside the map; turn 'refs-b' to face a free cell the party can stand on",
        "name text key 'broken:text:map.refs.name' is not defined in any language",
        "portal 'refs-a' at (0, 0) links to 'nowhere', which no loaded map has",
        "portal 'refs-b' at (0, 0) lands ahead of 'glyph-out' on 'broken:map:glyph', outside the map; turn 'glyph-out' to face a free cell the party can stand on",
        "portal marker surface 'floor' is a Floor surface, not Object",
        "portal marker surface 'nowhere' is not in tileset 'broken:tileset:bad'",
        "encounter 0 monster 'broken:monster:none' is not defined by any loaded pack",
        "encounter 2 monster 'broken:monster:none' is not defined by any loaded pack",
        "random entry 1 monster 'broken:monster:none' is not defined by any loaded pack",
        "tileset 'broken:tileset:missing' is not defined by any loaded pack",
        // data/maps/sites.ron: shapes on load, then the tile and the service at resolution
        "portal at (0, 0) has no marker; every portal must be visible",
        "site at (0, 0) shares its tile with a portal",
        "site at (1, 0) shares its tile with an encounter",
        "site at (2, 0) shares its tile with another site",
        "site at (9, 9) is outside the map",
        "site at (3, 0) is on a tile the party cannot enter",
        "encounter 0 monster 'broken:monster:gone' is not defined by any loaded pack",
        "site at (0, 0) names service 'broken:service:none', which is not defined by any loaded pack",
        "site at (1, 0) names service 'broken:service:none', which is not defined by any loaded pack",
        "site at (2, 0) names service 'broken:service:none', which is not defined by any loaded pack",
        "site at (2, 0) names service 'broken:service:also', which is not defined by any loaded pack",
        "site at (3, 0) names service 'broken:service:none', which is not defined by any loaded pack",
        "site at (9, 9) names service 'broken:service:none', which is not defined by any loaded pack",
        // data/maps/sites.ron's rest events, at resolution
        "rest event 0 names terrain 'moss', which this map does not have",
        "rest event 1 has chance 1001 per mille; at most 1000",
        "rest event 2 repeats terrain 'floor' for the same rest",
        "rest event 2 text key 'broken:text:rest.none' is not defined in any language",
        // data/regions/bad.ron: shapes on load, then references at resolution
        "company and stability are per mille, 0..=1000",
        "map 'broken:map:refs' is listed twice",
        "a region cannot couple to itself",
        "name text key 'broken:text:none' is not defined in any language",
        "rule 'time.none' is not a rules slot",
        "coupling 'broken:region:gone' is not defined by any loaded pack",
        "map 'broken:map:none' is not defined by any loaded pack",
        "map 'broken:map:refs' already belongs to region 'broken:region:bad'",
        // data/regions/twice.ron
        "rule 'time.odd' declares input 'age'; a region's rule takes only lived, shared_time, stability",
        // every map belongs to a region; glyph and refs do
        "map 'broken:map:heights' belongs to no region",
        "map 'broken:map:sites' belongs to no region",
        // data/maps/sites.ron's upper level (M8.5 step 1b)
        "level 1 name text key 'broken:text:level.none' is not defined in any language",
        // data/rules/time.ron: the calendar
        "value 'days_per_year' is 0; it must be 1..=65535",
        "value 'night_to' is 1440; it must be 0..=1439",
    ];
    assert_reports("broken", &expected);
}

/// The pack's report is exactly `expected`, each message once, in any order.
fn assert_reports(name: &str, expected: &[&str]) {
    assert_same(&messages(name), expected);
}

/// `got` is exactly `expected`, each message as often, in any order.
fn assert_same(got: &[String], expected: &[&str]) {
    let missing: Vec<&&str> = expected
        .iter()
        .filter(|e| !got.contains(&(**e).to_owned()))
        .collect();
    let extra: Vec<&String> = got
        .iter()
        .filter(|g| !expected.contains(&g.as_str()))
        .collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "missing: {missing:#?}\nextra: {extra:#?}\nall: {got:#?}"
    );
    assert_eq!(got.len(), expected.len(), "each reported once");
}

#[test]
fn every_error_in_bad_content_is_reported() {
    let expected = [
        // data/races/orc.ron, wrong.ron
        "speed must be 1..=120",
        "starting_age must be at least 1",
        "Strength bonus 9 must be -5..=5",
        "text key 'badc:text:race.orc.fierce' is not defined in any language",
        "id 'badc:item:wrong' must have type 'race'",
        // data/classes/warlord.ron, mute.ron
        "hit_die must be 6, 8, 10, or 12",
        "saving_throws must name two abilities",
        "skills: cannot choose 3 from 2",
        "starting_equipment counts must be at least 1",
        "weapon 'badc:item:none' is not defined by any loaded pack",
        "spell 'badc:spell:none' is not defined by any loaded pack",
        "casting: spells_at_1 > 0 needs a spell list",
        // warlord.ron's features: a cost without an effect; bad heal dice, a reaction, no uses
        "badc:text:class.warlord.name: a cost or uses need an effect",
        "feature heal dice must roll something",
        "no class feature reacts yet: a feature costs an action, a bonus action or nothing",
        "badc:text:class.warlord.name: uses must be at least 1",
        // data/backgrounds/twice.ron
        "skills are listed twice",
        "equipment counts must be at least 1",
        "equipment 'badc:item:none' is not defined by any loaded pack",
        // data/items (blade, plate, flask, lens, vial)
        "weapon damage needs dice",
        "armor base_ac must be 1..=30",
        "a consumable item needs a use effect",
        "text key 'badc:text:item.flask.description' is not defined in any language",
        "sense ray range must be 1..=64",
        "heal dice need dice",
        // data/conditions/dizzy.ron
        "text key 'badc:text:condition.dizzy.description' is not defined in any language",
        // data/spells/zap.ron, hex.ron
        "level must be 0..=9",
        "a spell must be on at least one class list",
        "component counts must be at least 1",
        "class 'badc:class:none' is not defined by any loaded pack",
        "component 'badc:item:none' is not defined by any loaded pack",
        // data/spells/big.ron
        "spell effect dice need dice",
        "attack, heal, buff, reaction, light and utility spells reach one target",
        "level 5 spells need a component list (component_threshold 5)",
        // data/spells/rush.ron, free.ron: costs against D24's fields
        "a Reaction effect costs a reaction",
        "preparation_required_for_bonus_action needs bonus_action_available and preparation_available",
        "a spell costs an action, a bonus action or a reaction",
        "bonus_action_available is for a spell that costs an action",
        // data/monsters/blob.ron, hush.ron
        "ac must be 1..=30",
        "hit_points needs dice",
        "abilities must be 1..=30",
        "challenge denominator must be at least 1",
        "attack damage needs dice",
        "gold needs dice",
        "damage type Fire appears in two of resistances, immunities, vulnerabilities",
        "damage type Cold appears in two of resistances, immunities, vulnerabilities",
        // blob.ron's casting, and hush.ron, a caster with no spells
        "casting save_dc must be 1..=30",
        "casting caster_level must be 1..=20",
        "spell 'badc:spell:none' is not defined by any loaded pack",
        "spell 'badc:spell:rush': a monster casts only attack, auto-hit and save spells and an armor-bonus reaction",
        "casting needs at least one spell",
        // data/rules/bad.ron: a structural check, then two compile errors with positions
        "slot 'a': input '1x' is not an identifier",
        "slot 'b': 1:9: unknown input 'bonus'",
        "slot 'c': 1:1: strings are not allowed in formulas",
        // data/services/shop.ron: stock the kind does not keep, a repeat, three unknown names
        "items are stocked only by kind Smith; this service is kind Inn",
        "spells are stocked only by kind Guild or Temple; this service is kind Inn",
        "rumors are stocked only by kind Tavern; this service is kind Inn",
        "item 'badc:item:blade' is listed twice",
        "item 'badc:item:gone' is not defined by any loaded pack",
        "spell 'badc:spell:gone' is not defined by any loaded pack",
        "text key 'badc:text:rumor.none' is not defined in any language",
        // data/objects/bad.ron (M8.5 step 2): shapes on load, then its name at resolution
        "look width and depth must be 1..=8 eighths",
        "look height must be 1..=32 eighths",
        "state 'a' look height must be 1..=32 eighths",
        "initial_state 'gone' is not one of the states",
        "capacity must be 0..=64",
        "interaction 0 is offered in state 'nope', which the kind does not have",
        "interaction 0 check dc must be 1..=30",
        "interaction 0 sets state 'nowhere', which the kind does not have",
        "interaction 0 gives an item count of 0",
        "interaction 1 needs at least one effect",
        "text key 'badc:text:object.bad' is not defined in any language",
        // data/objects/refs.ron: shapes on load, then references at resolution
        "initial_state 'x' needs states",
        "lore dc must be 1..=30",
        "text key 'badc:text:object.refs' is not defined in any language",
        "text key 'badc:text:object.none' is not defined in any language",
        "text key 'badc:text:object.lore' is not defined in any language",
        "item 'badc:item:none' is not defined by any loaded pack",
        "flag 'badc:item:blade' is not of the form pack:flag:name",
        "rule 'objects.none' is not a rules slot",
        "rule 'objects.age' declares input 'age'; an object's rule takes only party_level, party_size",
        "item 'badc:item:gone' is not defined by any loaded pack",
        "flag 'notaflag' is not of the form pack:flag:name",
        // data/loot/heap.ron, bare.ron (M8.5 step 2): shapes on load, then the item
        "picks must be 1..=8",
        "loot entry 0 count needs dice",
        "loot entry 0 weight must be at least 1",
        "loot entry 0 chance_percent must be 1..=100",
        "a loot table needs 1..=64 entries",
        "item 'badc:item:none' is not defined by any loaded pack",
        // hush.ron names a table no pack defines
        "loot table 'badc:loot:gone' is not defined by any loaded pack",
    ];
    assert_reports("bad-content", &expected);
}

#[test]
fn declared_size_is_checked_before_the_layout_is_trusted() {
    let m = messages("too-big");
    assert!(
        m.contains(&"size 300x300 must be within 1x1 and 256x256".to_owned()),
        "{m:?}"
    );
    assert!(
        m.contains(&"layout has 1 rows; a 300-tile-high map needs 601".to_owned()),
        "{m:?}"
    );
}

#[cfg(unix)]
#[test]
fn symlinked_files_are_refused() {
    let dir = common::scratch("symlink-pack");
    std::os::unix::fs::symlink(common::test_pack().join("pack.ron"), dir.join("pack.ron")).unwrap();
    let m = match load_packs(&[&dir]) {
        Ok(_) => panic!("loaded through a symlink"),
        Err(report) => report.messages(),
    };
    assert_eq!(m, ["symlinks are not allowed in packs"]);
}

#[test]
fn dependencies_must_load_first() {
    let dir = common::scratch("dep-pack");
    std::fs::write(
        dir.join("pack.ron"),
        r#"(schema: 1, id: "mod", version: "0.1.0", name: "a mod", license: "MIT", depends: ["test"])"#,
    )
    .unwrap();
    omnis_data::seal::seal(&dir, None).unwrap();
    assert!(load_packs(&[&dir]).is_err());
    let [base, test] = common::test_packs();
    let data = load_packs(&[&base, &test, &dir]).unwrap_or_else(|r| panic!("{r}"));
    assert_eq!(
        data.packs.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["base", "test", "mod"]
    );
    assert_eq!(
        data.maps.len(),
        4,
        "the mod adds nothing and removes nothing"
    );
    assert_eq!(
        data.entry,
        data.registry.maps.get("test:map:town"),
        "the mod sets no entry, so the test pack's stands"
    );

    let dir = common::scratch("entry-pack");
    std::fs::write(
        dir.join("pack.ron"),
        r#"(schema: 1, id: "mod", version: "0.1.0", name: "a mod", license: "MIT", depends: ["test"], entry: Some("mod:map:none"))"#,
    )
    .unwrap();
    omnis_data::seal::seal(&dir, None).unwrap();
    let report = load_packs(&[&base, &test, &dir]).unwrap_err();
    assert_eq!(
        report.messages(),
        ["entry map 'mod:map:none' is not defined by any loaded pack"]
    );
}

#[test]
fn every_placement_error_is_reported() {
    let [base, test] = common::test_packs();
    let got = match load_packs(&[&base, &test, &common::bad_pack("bad-objects")]) {
        Ok(_) => panic!("bad-objects loaded"),
        Err(report) => report.messages(),
    };
    let expected = [
        // data/maps/shapes.ron (M8.5 step 2): shapes on load
        "object id 'Bad-Id' is not [a-z0-9_]{1,32}",
        "object 'twice' is placed twice",
        "object 'far' at (9, 0) is outside the map",
        "object 'drift' pos must be within -4..=4 eighths",
        "object 'deep' hidden dc must be 1..=30",
        "object 'empty' contents need counts of at least 1, at most 64 stacks",
        "object 'told' lore dc must be 1..=30",
        "pile at (9, 0) is outside the map",
        "pile at (0, 0) shares its cell with another pile",
        "pile at (1, 0) pos must be within -4..=4 eighths",
        "pile at (2, 0) needs 1..=32 stacks of at least 1",
        "lore id 'Bad-Lore' is not [a-z0-9_]{1,32}",
        "lore 'again' is placed twice",
        "lore 'afar' at (9, 0) is outside the map",
        "lore 'hard' dc must be 1..=30",
        // M8.5 step 2c: beings standing in shapes.ron
        "encounter id 'Bad-Being' is not [a-z0-9_]{1,32}",
        "encounter 'twice' shares its id with an object or another encounter",
        "being 'drifter' pos must be within -4..=4 eighths",
        // data/monsters/boxy.ron: a look that is not a figure, too wide
        "look must be a Figure",
        "look width and depth must be 1..=8 eighths",
        // data/maps/refs.ron at resolution: kinds, levels, states, names, contents, hiding,
        // spills, the start's centre, a crowded cell, the piles
        "object 'ghost' kind 'bado:object:none' is not defined by any loaded pack",
        "object 'upstairs' is on level 3, which the map does not have",
        "object 'moody' state 'angry' is not one of its kind's states",
        "text key 'bado:text:none' is not defined in any language",
        "object 'stuffed' holds items but its kind is not a container",
        "object 'full' holds 2 stacks; its kind holds 1",
        "item 'bado:item:none' is not defined by any loaded pack",
        "object 'secret' is hidden but blocks",
        "object 'edge' reaches into (4, 2), which has no ground",
        "object 'walled' reaches across the East edge of (2, 0)",
        "object 'squat' blocks the centre of (0, 0), where the party arrives",
        "text key 'bado:text:lore.none' is not defined in any language",
        "cell (4, 0) on level 0 holds more than 16 objects",
        "item 'bado:item:none' is not defined by any loaded pack",
        "pile at (4, 2) has no ground",
        "lore 'aloft' is on level 3, which the map does not have",
        "lore 'void' at (4, 2) has no ground",
        "text key 'bado:text:lore.gone' is not defined in any language",
        "cell (3, 2) on level 0 holds more than 16 lore",
        // refs.ron's beings: through the wall, onto no ground
        "being 'walled_in' reaches across the East edge of (2, 0)",
        "being 'brink' reaches into (4, 2), which has no ground",
        // shapes.ron at resolution: what lies outside the map has no ground either
        "object 'far' at (9, 0) has no ground",
        "object 'far' reaches into (9, 0), which has no ground",
        "pile at (9, 0) has no ground",
        "lore 'afar' at (9, 0) has no ground",
        "being 'drifter' reaches into (2, -1), which has no ground",
        // data/maps/land.ron: a portal onto the blocked start
        "portal at (0, 0) lands on (0, 0), where object 'squat' blocks the centre",
    ];
    assert_same(&got, &expected);
}

/// The entrances and exits enhancement (W1, 2026-11-01; step 2, links): a linked portal lands
/// ahead of its partner where the party can stand and no portal stands; a link names a portal
/// some loaded map has, not itself, not one that links to a third, and no portal has two
/// claimants; an id is one across the loaded maps; every map of the pack that sets the entry is
/// reached from it once it has a linked portal; a start stands too. The test pack's maps belong
/// to another pack and are not asked to be reached.
#[test]
fn every_entrance_error_is_reported() {
    let [base, test] = common::test_packs();
    let got = match load_packs(&[&base, &test, &common::bad_pack("bad-ways")]) {
        Ok(_) => panic!("bad-ways loaded"),
        Err(report) => report.messages(),
    };
    let expected = [
        // data/maps/stand.ron
        "start (2, 0) is on no ground",
        "portal 'a' at (0, 0) links to 'gone', which no loaded map has",
        "portal 'b' at (0, 0) lands ahead of 'c' on 'ways:map:stand' at (2, 0), where there is no ground; turn 'c' to face a free cell the party can stand on",
        "portal 'c' at (3, 0) lands ahead of 'b' on 'ways:map:stand' at (1, 0), which the party cannot enter; turn 'b' to face a free cell the party can stand on",
        "portal 'd' links to 'e', which links to 'f'",
        "portal 'e' at (5, 0) is linked with both 'f' on 'ways:map:stand' and 'd' on 'ways:map:stand'",
        "portal 'f' at (6, 0) lands ahead of 'e' on 'ways:map:stand' at (4, 0), where a portal stands; turn 'e' to face a free cell the party can stand on",
        "portal 'i' at (8, 0) lands ahead of 'h' on 'ways:map:stand', outside the map; turn 'h' to face a free cell the party can stand on",
        "portal 'g' at (9, 0) links to itself",
        "portal id 'dup' is also on 'ways:map:foot'",
        // data/maps/foot.ron
        "start (0, 0) is on a tile the party cannot enter",
        "portal id 'dup' is also on 'ways:map:stand'",
        // data/maps/up.ron (W1 step 3: the start on an upper floor, over no ground)
        "start (0, 0) on level 1 is on no ground",
        // data/maps/far.ron (the start on a level the map does not have)
        "start at (0, 0) is on level 3, which the map does not have",
    ];
    assert_same(&got, &expected);
}

/// Reachability is asked of a world whose links are sound (an erring link would cut off every
/// map beyond it and say so for each): the `bad-reach` corpus has that one fault alone.
#[test]
fn a_map_nothing_leads_to_is_the_one_error_of_a_sound_world() {
    let [base, test] = common::test_packs();
    let got = match load_packs(&[&base, &test, &common::bad_pack("bad-reach")]) {
        Ok(_) => panic!("bad-reach loaded"),
        Err(report) => report.messages(),
    };
    assert_eq!(
        got,
        [
            "map 'reach:map:foot' cannot be reached from the entry map 'reach:map:stand' through portals"
        ]
    );
}

#[test]
fn every_hook_error_is_reported() {
    let [base, test] = common::test_packs();
    let got = match load_packs(&[&base, &test, &common::bad_pack("bad-hooks")]) {
        Ok(_) => panic!("bad-hooks loaded"),
        Err(report) => report.messages(),
    };
    assert_same(
        &got,
        &[
            "hook 'afar' at (9, 0) is outside the map",
            "hook 'again' is declared twice",
            "hook 'stateful' is a cell's and has no state to be in",
            "hook 'used' is a cell's and cannot answer a use: a cell is not used",
            "hook 'thingless' is a cell's and has no thing to set a state",
            "hook 'thingless' is a cell's and has no thing to remove",
            "hook 'thingless' is a cell's and has no thing to give an item from",
            "cell (0, 0) on level 0 holds more than 4 hooks",
            "hook 'hard_check' cannot roll a check: a hook asks what holds, and a trap's roll is its save",
            "hook 'Bad-Id' needs an id of [a-z0-9_]{1,32}",
            "hook 'twice' is declared twice",
            "hook 'empty' needs 1..=8 effects",
            "hook 'once_before' is before and cannot be once: a before-hook leaves no trace",
            "hook 'rolls_before' cannot roll a check: a hook asks what holds, and a trap's roll is its save",
            "hook 'says_before' is before: it does one thing, Refuse or Rewrite",
            "hook 'mood' answers in state 'angry', which the kind does not have",
            "hook 'late_no' refuses or rewrites, which only a before-hook may",
            "hook 'wrong_way' rewrites an entering it does not answer",
            "hook 'afar' is a kind's and cannot name another thing: put it on a placement",
            "hook 'to_none' sets state 'gone', which the kind does not have",
            "hook 'gives_none' gives an item count of 0",
            "hook 'no_dice' harms with no dice",
            "hook 'hard_save' save dc must be 1..=30",
            "text key 'badh:text:none' is not defined in any language",
            "item 'badh:item:none' is not defined by any loaded pack",
            "flag 'not a flag' is not of the form pack:flag:name",
            "rule 'no.such.rule' is not a rules slot",
            "item 'badh:item:nothing' is not defined by any loaded pack",
            "flag 'also bad' is not of the form pack:flag:name",
            "object 'other' at most 4 hooks",
            "object 'third' hook 'fine' has the id of one of its kind's hooks",
            "hook 'upstairs' at (1, 0) has no ground",
            "hook 'doorless' at (3, 0) answers a door, and its cell has none",
            "object 'third' hook 'deaf' answers a door, and its cell (3, 0) has none",
            "hook 'nobody': thing 'ghost' is not an object of this map",
            "hook 'nostate': thing 'other' has no state 'sideways'",
            "hook 'noverb': thing 'other' offers no Drink",
            "hook 'nodoor': no door on the East edge of (2, 0)",
            "hook 'undeclared': flag 'badh:flag:nowhere' is not declared (data/flags) nor named by a kind",
            "hook 'undeclared': flag 'badh:flag:nowhere_too' is not declared (data/flags) nor named by a kind",
            "hook 'undeclared': text key 'badh:text:missing' is not defined in any language",
            "hook 'slide_off': rewrites to (7, 0), which has no ground",
        ],
    );
}

/// Character hooks, step 7.1: what an item, a condition and a feature may not declare, what
/// their hooks name in other files, and what a thing or a cell may not borrow from a bearer.
#[test]
fn every_bearer_hook_error_is_reported() {
    let [base, test] = common::test_packs();
    let got = match load_packs(&[&base, &test, &common::bad_pack("bad-bearer-hooks")]) {
        Ok(_) => panic!("bad-bearer-hooks loaded"),
        Err(report) => report.messages(),
    };
    assert_same(
        &got,
        &[
            // data/items
            "hook 'dup' is declared twice",
            "hook 'steps' is a bearer's and answers only what its member does or meets",
            "hook 'dup': text key 'badb:text:none' is not defined in any language",
            "hook 'refs': item 'badb:item:none' is not defined by any loaded pack",
            "hook 'refs': flag 'badb:flag:nowhere' is not declared (data/flags) nor named by a kind",
            "hook 'refs': rule 'no.such.rule' is not a rules slot",
            "hook 'refs': flag 'not a flag' is not of the form pack:flag:name",
            "hook 'refs': flag 'badb:flag:unsaid' is not declared (data/flags) nor named by a kind",
            "hook 'refs': condition 'badb:condition:none' is not defined by any loaded pack",
            "at most 4 hooks",
            "has hooks and no slot: an item's hooks hear only while it is worn",
            // data/conditions
            "hook 'unheal' is before what has already happened: only Equip, Unequip and Cast are asked",
            "hook 'with' is a bearer's and answers before or after, not during",
            "hook 'elsewhere' heals with no dice",
            "hook 'with': text key 'badb:text:gone' is not defined in any language",
            // data/races, backgrounds, classes
            "badb:text:name: hook 'mood' is a bearer's and has no state to be in",
            "badb:text:name: hook 'afar' is a bearer's and cannot name another thing: it knows no map",
            "hook 'afar': text key 'badb:text:lost' is not defined in any language",
            "hook 'mood': text key 'badb:text:unheard' is not defined in any language",
            "hook 'called': text key 'badb:text:uncalled' is not defined in any language",
            "badb:text:name: hook 'shut' is before: it does one thing, Refuse",
            "badb:text:name: hook 'shut' is a bearer's and has no thing to set a state",
            // data/objects
            "hook 'worn' answers what a member does or meets, which only an item, a condition or a feature may",
            "hook 'aimed' aims at its bearer, and only an item's, a condition's or a feature's has one",
            "hook 'curse': condition 'badb:condition:nothing' is not defined by any loaded pack",
            // data/maps
            "hook 'plate': condition 'badb:condition:void' is not defined by any loaded pack",
            "hook 'self' aims at its bearer, and only an item's, a condition's or a feature's has one",
        ],
    );
}

#[test]
fn every_trap_error_is_reported() {
    let [base, test] = common::test_packs();
    let got = match load_packs(&[&base, &test, &common::bad_pack("bad-traps")]) {
        Ok(_) => panic!("bad-traps loaded"),
        Err(report) => report.messages(),
    };
    assert_same(
        &got,
        &[
            "object 'a' is inside 'ghost', which is not an object of this map",
            "object 'b' is inside 'c', which is itself nested: nesting is one level deep",
            "object 'h' is inside 'h', which is itself nested: nesting is one level deep",
            "object 'd' is inside 'box1' and must stand in its cell",
            "trap find dc must be 1..=30",
            "trap disarm dc must be 1..=30",
            "trap is disarmed by more than 8 spells",
            "trap disarm rolls exactly one of a skill and an ability",
            "trap disarm rolls exactly one of a skill and an ability",
            "tool 'badt:item:nopick' is not defined by any loaded pack",
            "tool 'badt:item:noscale' is not defined by any loaded pack",
            "trap is safe in state 'calm', which the kind does not have",
            "trap starts in its safe state 'safe'",
            "interaction 0 disarms: that is a trap's own, written as its `trap`",
            "text key 'badt:text:gone' is not defined in any language",
            "text key 'badt:text:lost' is not defined in any language",
            "item 'badt:item:none' is not defined by any loaded pack",
            "spell 'badt:spell:none' is not defined by any loaded pack",
            "object 'e' is nested, and a nested thing neither blocks nor holds items",
            "object 'f' is tuned, and its kind is not a trap",
            "object 'g' tunes a disarm its kind does not have",
            "object 'g' disarm dc must be 1..=30",
            "object 'g' is tuned to harm with no dice",
            "hook 'spikes' harms, which only a trap's own hook may: make it a trap object",
            "hook 'sting' harms, which only a trap's own hook may: make it a trap object",
            "object 'box1' hook 'jab' harms, which only a trap's own hook may: make it a trap object",
            "object 'c' is nested and its hook 'step' hears its cell: a nested thing hears only what is done to the thing it is in",
            "object 'j' is nested and its hook 'sting' hears its cell: a nested thing hears only what is done to the thing it is in",
        ],
    );
}
