//! What a thing's hook and a cell's do to members that is no harm, and the fixture's own map
//! (universal hooks, step 7.4): a shrine that wards everyone, a fountain and a spring that
//! mend, cords that bind whoever leads; the chain's cap on a healing that answers a healing;
//! and a burial, which asks no curse.

use crate::ground::refused;
use crate::hooks::{FORWARD, hooked};
use crate::ledger::{apply, enacted};
use omnis_core::{CharacterId, Direction, Facing, Level, Position};
use omnis_data::{Data, EquipSlot, Verb};
use omnis_sim::world::ModeKind;
use omnis_sim::{Act, Command, Event, ItemCommand, Rejection, Settings, World};

const BLADE: &str = "hooked:item:grasping_blade";
const GAG: &str = "hooked:item:gag";
const WARDED: &str = "hooked:condition:warded";
const BOUND: &str = "hooked:condition:bound";
const POTION: &str = "base:item:potion_of_healing";

/// A party of `members` on a map of the fixture at `x`, facing west, each with 10 hit points
/// of 100.
fn on(data: &Data, map: &str, members: usize, x: u16, permadeath: bool) -> World {
    let settings = Settings {
        devtools: true,
        permadeath,
        ..Settings::default()
    };
    let mut world = World::new(data, 11, settings).expect("entry map");
    crate::common::party_of(&mut world, data, members);
    for member in &mut world.party.members {
        (member.hp, member.hp_max) = (10, 100);
    }
    world.position = Position {
        map: data.registry.maps.get(map).expect(map),
        level: Level(0),
        x,
        y: 0,
        facing: Facing::West,
    };
    world
}

/// In the shrine's row: seven cells, the chest in the last, the rats in the first.
fn in_shrine(data: &Data, members: usize, x: u16) -> World {
    on(data, "hooked:map:shrine", members, x, false)
}

fn act(object: &str, verb: Verb) -> Command {
    Command::Act {
        object: object.into(),
        verb,
        option: 0,
    }
}

fn has(world: &World, data: &Data, slot: usize, condition: &str) -> bool {
    let id = data.registry.conditions.get(condition).expect(condition);
    world.party.members[slot].conditions.contains(&id)
}

fn give(world: &mut World, data: &Data, slot: usize, condition: &str) {
    let id = data.registry.conditions.get(condition).expect(condition);
    world.party.members[slot].conditions.push(id);
}

fn hp(world: &World) -> Vec<i32> {
    world.party.members.iter().map(|m| m.hp).collect()
}

/// Who has the condition, by slot.
fn with(world: &World, data: &Data, condition: &str) -> Vec<bool> {
    (0..world.party.members.len())
        .map(|slot| has(world, data, slot, condition))
        .collect()
}

/// The hooks that fired, in order: a member's with their id, a thing's or a cell's with none.
fn fired(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::HookFired {
                object,
                hook,
                member,
            } => Some(format!(
                "{}{}{hook}",
                object.as_deref().map_or(String::new(), |o| format!("{o}/")),
                member.map_or(String::new(), |m| format!("{}:", m.0)),
            )),
            _ => None,
        })
        .collect()
}

fn healed(events: &[Event]) -> Vec<(u32, i64)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Healed { target, amount, .. } => Some((target.0, *amount)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_shrine_wards_everyone_but_the_dead() {
    let data = hooked();
    let mut world = in_shrine(&data, 3, 5);
    give(&mut world, &data, 2, "base:condition:dead");
    let told = enacted(&mut world, &data, act("shrine", Verb::Use)).expect("touched");
    assert_eq!(fired(&told.events), ["shrine/blessing"]);
    assert_eq!(with(&world, &data, WARDED), [true, true, false]);
    // Each ward's coming is its member's deed.
    let warded = data.registry.conditions.get(WARDED).expect(WARDED);
    let came = |d: &&omnis_sim::Deed| matches!(d.act, Act::Condition { condition, applied: true, .. } if condition == warded);
    assert_eq!(told.deeds.iter().filter(came).count(), 2);
    // Touched again it wards nobody twice.
    apply(&mut world, &data, act("shrine", Verb::Use)).expect("touched");
    let wards = |slot: usize| {
        let all = &world.party.members[slot].conditions;
        all.iter().filter(|c| **c == warded).count()
    };
    assert_eq!((wards(0), wards(1)), (1, 1));
}

#[test]
fn a_fountain_mends_whoever_leads_and_their_ward_answers() {
    let data = hooked();
    let mut world = in_shrine(&data, 3, 3);
    // The first is down: the second leads.
    world.party.members[0].hp = 0;
    give(&mut world, &data, 0, "base:condition:unconscious");
    for slot in 0..3 {
        give(&mut world, &data, slot, WARDED);
    }
    let object = omnis_core::StreamName::new("object");
    let dice = world.rngs.get(&object).copied();
    let events = apply(&mut world, &data, act("fountain", Verb::Drink)).expect("drunk");
    assert_ne!(world.rngs.get(&object).copied(), dice, "the dice are kept");
    // Three from the water, then the leader's ward: two more, and it is gone.
    assert_eq!(fired(&events), ["fountain/mends", "1:ward"]);
    assert_eq!(healed(&events), [(1, 3), (1, 2)]);
    assert_eq!(hp(&world), [0, 15, 10]);
    assert_eq!(with(&world, &data, WARDED), [true, false, true]);
}

#[test]
fn cords_bind_whoever_leads_once_and_a_spring_frees_and_mends_everyone() {
    let data = hooked();
    let mut world = in_shrine(&data, 4, 3);
    world.party.members[0].hp = 0;
    give(&mut world, &data, 0, "base:condition:unconscious");
    give(&mut world, &data, 3, "base:condition:dead");
    world.party.members[3].hp = 0;
    let events = apply(&mut world, &data, FORWARD).expect("onto the cords");
    // The cell binds the leader, and the cords say so as they come.
    assert_eq!(fired(&events), ["cords", "1:binds"]);
    assert_eq!(with(&world, &data, BOUND), [false, true, false, false]);
    let off = Command::Item(ItemCommand::Unequip {
        member: world.party.members[1].id,
        slot: EquipSlot::Body,
    });
    assert!(matches!(
        refused(&mut world, &data, off.clone()),
        Rejection::Hook { hook, .. } if hook == "held"
    ));
    // The down one is bound by hand, to be freed with the rest.
    give(&mut world, &data, 0, BOUND);
    let events = apply(&mut world, &data, FORWARD).expect("onto the spring");
    assert_eq!(fired(&events), ["spring"]);
    assert_eq!(with(&world, &data, BOUND), [false; 4]);
    // Everyone but the dead is mended, the one who was down gets up; rolled once for all.
    assert_eq!(healed(&events), [(0, 2), (1, 2), (2, 2)]);
    assert_eq!(hp(&world), [2, 12, 12, 0]);
    assert!(!has(&world, &data, 0, "base:condition:unconscious"));
    apply(&mut world, &data, off).expect("bound no longer");
    // Back over the cords: they sprang once.
    let events = apply(&mut world, &data, Command::Step(Direction::Back)).expect("back");
    assert_eq!((world.position.x, fired(&events)), (2, vec![]));
    assert_eq!(with(&world, &data, BOUND), [false; 4]);
}

#[test]
fn a_healing_that_answers_a_healing_ends_at_the_chain_s_cap() {
    let data = hooked();
    let mut world = in_shrine(&data, 2, 5);
    give(&mut world, &data, 0, "hooked:condition:brimming");
    let potion = data.registry.items.get(POTION).expect(POTION);
    world.party.members[0].equipment.push((potion, 1));
    let drink = Command::Item(ItemCommand::Use {
        member: world.party.members[0].id,
        item: POTION.into(),
        receiver: None,
    });
    let events = apply(&mut world, &data, drink).expect("drunk");
    let depth = usize::from(omnis_sim::bus::MAX_DEPTH);
    // The potion's healing is heard and each answer to it down to the bus's depth; the last
    // answer is given and not heard.
    assert_eq!(fired(&events), vec!["0:brims"; depth + 1]);
    let got = healed(&events);
    assert_eq!(got.len(), depth + 2, "the potion's and one for each answer");
    assert!(got[1..].iter().all(|h| *h == (0, 1)));
    let dropped: Vec<u32> = events
        .iter()
        .filter_map(|e| match e {
            Event::SignalsDropped { count } => Some(*count),
            _ => None,
        })
        .collect();
    // Two deeds went unheard: the last healing, and the word that the hook answered.
    assert_eq!(dropped, [2]);
    let more = i32::try_from(got[0].1).expect("small") + 5;
    assert_eq!(hp(&world), [10 + more, 10]);
}

#[test]
fn a_hook_mends_no_one_its_own_effect_killed_and_rolls_nothing_for_nobody() {
    let data = hooked();
    let mut world = in_shrine(&data, 2, 5);
    give(&mut world, &data, 0, "hooked:condition:doomed");
    let potion = data.registry.items.get(POTION).expect(POTION);
    world.party.members[0].equipment.push((potion, 1));
    let drink = Command::Item(ItemCommand::Use {
        member: world.party.members[0].id,
        item: POTION.into(),
        receiver: None,
    });
    let object = omnis_core::StreamName::new("object");
    let dice = world.rngs.get(&object).copied();
    let events = apply(&mut world, &data, drink).expect("drunk");
    assert_eq!(fired(&events), ["0:doom"]);
    assert!(has(&world, &data, 0, "base:condition:dead"));
    // The potion's healing alone: the doom's reaches nobody, and no die is rolled for it.
    let got = healed(&events);
    assert_eq!(got.len(), 1);
    assert_eq!(i64::from(hp(&world)[0]), 10 + got[0].1);
    assert_eq!(world.rngs.get(&object).copied(), dice);
}

#[test]
fn a_burial_asks_no_curse() {
    let data = hooked();
    let mut world = on(&data, "hooked:map:pit", 2, 5, true);
    let (first, second) = (world.party.members[0].id, world.party.members[1].id);
    let blade = data.registry.items.get(BLADE).expect(BLADE);
    world.party.members[0].equipment.push((blade, 1));
    let wield = Command::Item(ItemCommand::Equip {
        member: first,
        item: BLADE.into(),
    });
    apply(&mut world, &data, wield).expect("taken up");
    let stow = Command::Item(ItemCommand::Stow {
        member: first,
        item: BLADE.into(),
        count: 1,
    });
    assert!(matches!(
        refused(&mut world, &data, stow),
        Rejection::Hook { hook, .. } if hook == "grasp"
    ));
    // Four darts past a maximum of three: dead outright, and buried with the blade in hand.
    (world.party.members[0].hp, world.party.members[0].hp_max) = (1, 3);
    let told = enacted(&mut world, &data, FORWARD).expect("the step");
    let left = |d: &omnis_sim::Deed| matches!(d.act, Act::Left { member } if member == first);
    assert!(told.deeds.iter().any(left));
    let members: Vec<CharacterId> = world.party.members.iter().map(|m| m.id).collect();
    assert_eq!(members, [second]);
    assert!(
        world
            .party
            .inventory
            .iter()
            .any(|(i, c)| *i == blade && *c == 1)
    );
    assert!(
        !told
            .events
            .iter()
            .any(|e| matches!(e, Event::HookRefused { .. }))
    );
}

#[test]
fn the_shrine_s_row_is_walked_from_the_chest_to_the_rats() {
    let data = hooked();
    let mut world = in_shrine(&data, 2, 6);
    let first = world.party.members[0].id;
    for item in [BLADE, GAG] {
        let take = Command::Item(ItemCommand::TakeOut {
            member: first,
            object: "chest".into(),
            item: item.into(),
            count: 1,
        });
        apply(&mut world, &data, take).expect("the chest stands open");
    }
    let wield = Command::Item(ItemCommand::Equip {
        member: first,
        item: BLADE.into(),
    });
    assert_eq!(
        fired(&apply(&mut world, &data, wield).expect("taken up")),
        ["0:hum"]
    );
    let back = Command::Item(ItemCommand::PutIn {
        member: first,
        object: "chest".into(),
        item: BLADE.into(),
        count: 1,
    });
    assert!(matches!(
        refused(&mut world, &data, back),
        Rejection::Hook { hook, .. } if hook == "grasp"
    ));
    // To the shrine, warded; onto the darts, three off the leader; the fountain ahead.
    apply(&mut world, &data, FORWARD).expect("to the shrine");
    apply(&mut world, &data, act("shrine", Verb::Use)).expect("touched");
    assert_eq!(with(&world, &data, WARDED), [true, true]);
    let events = apply(&mut world, &data, FORWARD).expect("onto the darts");
    assert_eq!(
        (fired(&events), hp(&world)),
        (vec!["darts/darts".to_string()], vec![7, 10])
    );
    let events = apply(&mut world, &data, act("fountain", Verb::Drink)).expect("in reach ahead");
    assert_eq!(fired(&events), ["fountain/mends", "0:ward"]);
    assert_eq!(hp(&world), [12, 10]);
    // Past the cords and the spring, where the other's ward answers, to the den.
    for _ in 0..3 {
        apply(&mut world, &data, FORWARD).expect("west");
    }
    assert_eq!(with(&world, &data, WARDED), [false, false]);
    assert_eq!(hp(&world), [14, 14]);
    apply(&mut world, &data, FORWARD).expect("into the den");
    assert_eq!(world.position.x, 0);
    assert_eq!(world.mode.kind(), ModeKind::Encounter);
}

/// Where the party stands: its map's id and its cell.
fn place(world: &World, data: &Data) -> (String, u16, u16, Facing) {
    let p = world.position;
    let map = data.registry.maps.name(p.map).expect("a loaded map");
    (map.to_owned(), p.x, p.y, p.facing)
}

/// The `qa` pack joins the shrine's row and the yard by a passage; without it the fixtures'
/// own portals lead nowhere and their tiles are plain (owner, 2026-12-04).
#[test]
fn the_passage_joins_the_shrine_and_the_yard_and_only_when_its_pack_is_loaded() {
    let fixture = |name: &str| {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/packs")
            .join(name)
    };
    let mut packs = vec![
        crate::common::base_pack(),
        crate::common::test_pack(),
        fixture("objects"),
        fixture("hooked"),
    ];
    let load = |packs: &[std::path::PathBuf]| {
        let paths: Vec<&std::path::Path> = packs.iter().map(|p| p.as_path()).collect();
        omnis_data::load_packs(&paths).unwrap_or_else(|r| panic!("{r}"))
    };
    let back = Command::Step(Direction::Back);
    // Alone, the tile behind the start is a tile.
    let data = load(&packs);
    let mut world = in_shrine(&data, 1, 6);
    apply(&mut world, &data, back.clone()).expect("a step");
    assert_eq!(
        place(&world, &data),
        ("hooked:map:shrine".to_owned(), 7, 0, Facing::West)
    );
    // With the passage: out of the shrine, through, into the yard, and back the same way.
    packs.push(fixture("qa"));
    let data = load(&packs);
    let mut world = in_shrine(&data, 1, 6);
    let around = Command::Turn(omnis_core::Rotation::Around);
    let at = |world: &World| place(world, &data);
    let named = |map: &str, x, y, facing| (map.to_owned(), x, y, facing);
    apply(&mut world, &data, around.clone()).expect("turned");
    apply(&mut world, &data, FORWARD).expect("onto the signpost");
    assert_eq!(at(&world), named("qa:map:way", 1, 0, Facing::East));
    apply(&mut world, &data, FORWARD).expect("on");
    assert_eq!(at(&world), named("objects:map:yard", 2, 1, Facing::South));
    apply(&mut world, &data, around).expect("turned");
    apply(&mut world, &data, FORWARD).expect("onto the yard's signpost");
    assert_eq!(at(&world), named("qa:map:way", 1, 0, Facing::West));
    apply(&mut world, &data, FORWARD).expect("on");
    assert_eq!(at(&world), named("hooked:map:shrine", 6, 0, Facing::West));
}
