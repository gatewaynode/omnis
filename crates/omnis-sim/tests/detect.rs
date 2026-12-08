//! Detect traps (step 8, D1; owner, 2026-12-08): an active look for traps beside Search. The
//! member best at Perception rolls once against each hidden trap in the party's cell and the
//! one it faces, nested ones too; nothing else hidden is found and no lore is told; it takes
//! `detect_traps_minutes` whether or not a trap is there. On the yard fixture: the dart plate
//! (1, 4), found at 16, the needle in the chest's lock (0, 4), found at 14, and the lever
//! (0, 0), hidden at 12 and no trap.

use crate::common::party_of;
use crate::ledger::enacted;
use crate::objects::{objects, yard};
use omnis_core::{CharacterId, Facing, Level, Position};
use omnis_data::{Ability, Data, Skill};
use omnis_sim::event::Notice;
use omnis_sim::omnis_rules::Roll;
use omnis_sim::{Command, Event, Rejection, Settings, Told, World};

/// A party of `members` in the yard at `(x, y)`, on its own seed.
fn stood(data: &Data, seed: u64, members: usize, (x, y): (u16, u16), facing: Facing) -> World {
    let mut world = World::new(data, seed, Settings::default()).expect("entry map");
    party_of(&mut world, data, members);
    world.position = Position {
        map: yard(data),
        level: Level(0),
        x,
        y,
        facing,
    };
    world
}

/// Who looked and what they rolled.
fn sought(told: &Told) -> Option<(CharacterId, Roll)> {
    told.events.iter().find_map(|e| match e {
        Event::TrapsSought { member, roll, .. } => Some((*member, roll.clone())),
        _ => None,
    })
}

/// The traps in reach the party knew of before the look.
fn known(told: &Told) -> Vec<String> {
    let of = |e: &Event| match e {
        Event::TrapsSought { known, .. } => Some(known.clone()),
        _ => None,
    };
    told.events.iter().find_map(of).expect("the look")
}

fn noticed(told: &Told) -> Vec<(String, Notice, Option<CharacterId>)> {
    let of = |e: &Event| match e {
        Event::Noticed { object, how, by } => Some((object.clone(), *how, *by)),
        _ => None,
    };
    told.events.iter().filter_map(of).collect()
}

/// Beside the chest, on the plate's cell: each trap whose difficulty the one roll meets is
/// found, the nested needle as the plate, and by the one who looked.
#[test]
fn a_look_finds_the_traps_its_roll_meets_nested_ones_too() {
    let data = objects();
    let (mut plates, mut needles, mut neither) = (0, 0, 0);
    for seed in 1..=60 {
        let mut world = stood(&data, seed, 1, (1, 4), Facing::West);
        let told = enacted(&mut world, &data, Command::DetectTraps).expect("a look");
        let (who, roll) = sought(&told).expect("the look's roll");
        assert_eq!(who, world.party.members[0].id);
        let mut expected = Vec::new();
        // In the order the cells are reached: the party's own, then the faced one.
        if roll.total >= 16 {
            expected.push(("plate_1".to_owned(), Notice::Detect, Some(who)));
            plates += 1;
        }
        if roll.total >= 14 {
            expected.push(("needle_1".to_owned(), Notice::Detect, Some(who)));
            needles += 1;
        }
        if roll.total < 14 {
            neither += 1;
        }
        assert_eq!(
            noticed(&told),
            expected,
            "seed {seed}, total {}",
            roll.total
        );
        let here = world.position.map;
        for (id, _, _) in expected {
            assert!(world.known.has_noticed(here, &id), "seed {seed}: {id}");
        }
    }
    assert!(
        plates > 0 && needles > plates && neither > 0,
        "{plates} {needles} {neither}"
    );
}

/// The lever is hidden and no trap: a look for traps never finds it, though a search does;
/// and where a search would tell the bootprints' lore, a look for traps tells none.
#[test]
fn a_look_for_traps_finds_nothing_else_hidden_and_tells_no_lore() {
    let data = objects();
    let lore = |told: &Told| told.events.iter().any(|e| matches!(e, Event::Lore { .. }));
    let (mut searched, mut met) = (false, false);
    for seed in 1..=40 {
        let mut world = stood(&data, seed, 1, (0, 1), Facing::North);
        // An eye too dull to notice the lever in passing, so only the look could find it.
        let member = &mut world.party.members[0];
        member.skills.retain(|s| *s != Skill::Perception);
        member.scores[Ability::Wisdom.index()] = 8;
        let told = enacted(&mut world, &data, Command::DetectTraps).expect("a look");
        let (_, roll) = sought(&told).expect("the look's roll");
        met |= roll.total >= 12;
        assert_eq!(noticed(&told), [], "seed {seed}");
        let found = enacted(&mut world, &data, Command::Search).expect("a search");
        searched |= noticed(&found).iter().any(|(id, ..)| id == "lever_1");
    }
    assert!(met, "some look met the lever's difficulty and passed it by");
    assert!(searched, "the lever is there for a search to find");
    let mut world = stood(&data, 1, 1, (2, 2), Facing::North);
    let told = enacted(&mut world, &data, Command::DetectTraps).expect("a look");
    assert!(!lore(&told));
    let told = enacted(&mut world, &data, Command::Search).expect("a search");
    assert!(lore(&told), "the bootprints are told to a search");
}

/// The one who looks is the member best at Perception who can act, not whoever leads, and the
/// roll is Wisdom's with their proficiency.
#[test]
fn the_best_at_perception_looks() {
    let data = objects();
    let mut world = stood(&data, 3, 3, (1, 4), Facing::West);
    for (slot, member) in world.party.members.iter_mut().enumerate() {
        member.skills.retain(|s| *s != Skill::Perception);
        member.scores[Ability::Wisdom.index()] = 10;
        // The second would be the best at Investigation: it is not what is rolled.
        member.scores[Ability::Intelligence.index()] = if slot == 1 { 20 } else { 8 };
    }
    let keen = &mut world.party.members[2];
    keen.skills.push(Skill::Perception);
    keen.scores[Ability::Wisdom.index()] = 16;
    let (keen, level) = (keen.id, keen.level);
    let told = enacted(&mut world, &data, Command::DetectTraps).expect("a look");
    let (who, roll) = sought(&told).expect("the look's roll");
    let bonus = omnis_sim::omnis_rules::proficiency_bonus(level, &data).expect("the table");
    assert_eq!((who, roll.modifier, roll.proficiency), (keen, 3, bonus));
}

/// A look takes its minutes where there is nothing to find, and is an exploring command.
#[test]
fn a_look_takes_its_minutes_and_is_made_only_on_the_road() {
    let data = objects();
    let mut world = stood(&data, 1, 1, (8, 2), Facing::North);
    let before = world.clocks.clone();
    let told = enacted(&mut world, &data, Command::DetectTraps).expect("a look");
    assert_eq!(noticed(&told), []);
    let minutes = told.events.iter().find_map(|e| match e {
        Event::TimeAdvanced { minutes, .. } => Some(*minutes),
        _ => None,
    });
    assert_eq!(minutes, Some(10), "the base pack's detect_traps_minutes");
    assert_ne!(world.clocks, before);
    world.mode = omnis_sim::Mode::Town(omnis_sim::ServiceState {
        service: omnis_core::ServiceId(0),
        kind: omnis_data::ServiceKind::Inn,
    });
    let refused = enacted(&mut world, &data, Command::DetectTraps);
    assert_eq!(refused.err(), Some(Rejection::WrongMode));
}

#[test]
fn the_look_has_its_word() {
    let data = objects();
    let world = stood(&data, 1, 1, (1, 4), Facing::West);
    let word = omnis_sim::Word::parse("detect-traps").expect("a word");
    assert_eq!(word.command(&world, &data), Some(Command::DetectTraps));
    assert_eq!(Command::DetectTraps.word(), "detect-traps");
}

/// A trap the party already knows of is named by every look (owner, 2026-12-08): one in plain
/// sight, as the row's first snare, and one found before, whatever this look rolls; a hidden
/// one not yet found is never named so.
#[test]
fn a_look_names_the_traps_in_reach_already_known() {
    let hooked = crate::hooks::hooked();
    let mut world = World::new(&hooked, 1, Settings::default()).expect("entry map");
    party_of(&mut world, &hooked, 1);
    let row = hooked.registry.maps.get("hooked:map:traps").expect("row");
    world.position = Position {
        map: row,
        level: Level(0),
        x: 5,
        y: 0,
        facing: Facing::West,
    };
    let told = enacted(&mut world, &hooked, Command::DetectTraps).expect("a look");
    assert_eq!(known(&told), ["snare_1"]);
    assert_eq!(noticed(&told), [], "it was never hidden");
    // Facing away, the snare's cell is out of reach.
    world.position.facing = Facing::East;
    let told = enacted(&mut world, &hooked, Command::DetectTraps).expect("a look");
    assert_eq!(known(&told), Vec::<String>::new());
    // In the yard: unfound traps are not known; once found, each later look names them.
    let data = objects();
    let mut world = stood(&data, 7, 1, (1, 4), Facing::West);
    let mut before: Vec<String> = Vec::new();
    for _ in 0..80 {
        let told = enacted(&mut world, &data, Command::DetectTraps).expect("a look");
        let mut sorted = known(&told);
        sorted.sort();
        assert_eq!(sorted, before, "what earlier looks found, and no more");
        before.extend(noticed(&told).into_iter().map(|(id, ..)| id));
        before.sort();
    }
    assert_eq!(before, ["needle_1", "plate_1"]);
}
