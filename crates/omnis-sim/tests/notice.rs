//! Hidden objects on the yard fixture (M8.5 step 2a, item 13): a sharp eye in sight and near, a
//! search of the party's cell and the one it faces, and a reveal sensing auras.

use crate::common::six;
use crate::ledger::{apply, enacted};
use crate::objects::{in_yard, objects, yard};
use omnis_core::{Facing, Rotation};
use omnis_data::{Ability, Data, School, SpellEffect, Utility};
use omnis_sim::event::Notice;
use omnis_sim::objects::Refusal;
use omnis_sim::{Act, Actor, Command, Deed, Event, PartyCommand, Rejection, Target, Thing, World};

/// One member at `(x, y)` facing `facing`, with Wisdom `wisdom`.
fn eyed(data: &Data, x: u16, y: u16, facing: Facing, wisdom: u8) -> World {
    let mut world = in_yard(data, 0, x, y, facing);
    world.party.members[0].scores[Ability::Wisdom.index()] = wisdom;
    world
}

fn noticed(events: &[Event]) -> Vec<(String, Notice)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Noticed { object, how, .. } => Some((object.clone(), *how)),
            _ => None,
        })
        .collect()
}

fn found(world: &World, data: &Data, id: &str) -> bool {
    world.known.has_noticed(yard(data), id)
}

fn sees(events: &[Event], cell: (u16, u16)) -> bool {
    events
        .iter()
        .any(|e| matches!(e, Event::Visible { tiles } if tiles.iter().any(|t| (t.x, t.y) == cell)))
}

fn turn(world: &mut World, data: &Data, rotation: Rotation) -> Vec<Event> {
    apply(world, data, Command::Turn(rotation)).expect("a turn")
}

#[test]
fn a_sharp_eye_finds_the_lever_two_cells_off_in_sight() {
    let data = objects();
    let mut world = eyed(&data, 0, 2, Facing::South, 10);
    let eye = omnis_sim::omnis_rules::passive(
        &world.party.members[0],
        &data,
        omnis_data::Skill::Perception,
    );
    assert_eq!(eye, Ok(12), "the lever's difficulty exactly");
    let maps = world.maps.clone();
    let events = turn(&mut world, &data, Rotation::Around);
    assert!(sees(&events, (0, 0)));
    assert_eq!(noticed(&events), [("lever_1".to_owned(), Notice::Passive)]);
    assert!(found(&world, &data, "lever_1"));
    assert_eq!(world.maps, maps, "the party's knowledge, not the map's");
    let again = turn(&mut world, &data, Rotation::Around);
    let back = turn(&mut world, &data, Rotation::Around);
    assert!(
        noticed(&again).is_empty() && noticed(&back).is_empty(),
        "found once"
    );
}

#[test]
fn a_dull_eye_a_far_one_and_a_turned_back_find_nothing() {
    let data = objects();
    let mut dull = eyed(&data, 0, 2, Facing::South, 1);
    assert!(noticed(&turn(&mut dull, &data, Rotation::Around)).is_empty());
    let mut away = eyed(&data, 0, 2, Facing::North, 18);
    let events = turn(&mut away, &data, Rotation::Around);
    assert!(
        !sees(&events, (0, 0)) && noticed(&events).is_empty(),
        "not in sight"
    );
    let mut far = eyed(&data, 3, 0, Facing::East, 18);
    far.position.x = 3;
    far.position.y = 1;
    let events = turn(&mut far, &data, Rotation::Around);
    assert!(
        sees(&events, (0, 0)),
        "in sight from three cells: {events:?}"
    );
    assert!(noticed(&events).is_empty(), "but three cells off");
}

#[test]
fn nothing_is_noticed_outside_exploring() {
    let data = objects();
    let mut world = eyed(&data, 0, 2, Facing::North, 18);
    world.settings.devtools = true;
    world.mode = omnis_sim::Mode::Encounter(omnis_sim::EncounterState {
        source: omnis_sim::EncounterSource::Random,
        stacks: Vec::new(),
        disposition: omnis_data::Disposition::Hostile,
        retreat: world.position,
    });
    let gold = Command::Dev(omnis_sim::DevCommand::SetGold { gold: 1 });
    let events = apply(&mut world, &data, gold).expect("a dev edit");
    assert!(noticed(&events).is_empty());
    assert!(!found(&world, &data, "lever_1"));
}

/// Search from (0, 1) facing the lever at (0, 0), Wisdom too low for a sharp eye.
fn search_the_lever(seed: u64) -> (World, Vec<Event>, Data) {
    let data = objects();
    let mut world = eyed(&data, 0, 1, Facing::North, 1);
    world.seed = seed;
    let events = apply(&mut world, &data, Command::Search).expect("exploring");
    (world, events, data)
}

#[test]
fn a_search_finds_the_lever_on_a_roll_of_its_difficulty() {
    let (mut hits, mut misses) = (0, 0);
    for seed in 0..40 {
        let (world, events, data) = search_the_lever(seed);
        let roll = events
            .iter()
            .find_map(|e| match e {
                Event::Searched { member, roll } => {
                    assert_eq!(*member, world.party.members[0].id);
                    Some(roll.total)
                }
                _ => None,
            })
            .expect("a search rolls");
        let time: u32 = events
            .iter()
            .filter_map(|e| match e {
                Event::TimeAdvanced { minutes, .. } => Some(*minutes),
                _ => None,
            })
            .sum();
        assert_eq!(time, 10, "a search takes ten minutes");
        let expected = if roll >= 12 {
            hits += 1;
            vec![("lever_1".to_owned(), Notice::Search)]
        } else {
            misses += 1;
            Vec::new()
        };
        assert_eq!(noticed(&events), expected, "seed {seed}, roll {roll}");
        assert_eq!(found(&world, &data, "lever_1"), roll >= 12);
    }
    assert!(hits > 0 && misses > 0, "{hits} found, {misses} not");
}

#[test]
fn a_search_with_nothing_hidden_still_rolls_and_takes_its_time() {
    let data = objects();
    let mut world = eyed(&data, 4, 3, Facing::East, 10);
    let before = world.party_clock().elapsed;
    let events = apply(&mut world, &data, Command::Search).expect("exploring");
    assert!(events.iter().any(|e| matches!(e, Event::Searched { .. })));
    assert!(noticed(&events).is_empty());
    assert_eq!(world.party_clock().elapsed, before + 10);
    assert!(
        world
            .rngs
            .contains_key(&omnis_core::StreamName::new("object")),
        "the roll moved the object stream on"
    );
}

#[test]
fn nobody_who_can_act_cannot_search() {
    let data = objects();
    let mut world = eyed(&data, 0, 1, Facing::North, 10);
    world.party.members[0].hp = 0;
    let before = world.clone();
    assert_eq!(
        apply(&mut world, &data, Command::Search),
        Err(Rejection::VerbRefused {
            reason: Refusal::NoneCanAct
        })
    );
    assert_eq!(world, before);
}

/// The yard at `(x, y)` facing `facing`, Brenna with a dull eye and Ilvara the wizard as made,
/// knowing `spell` as well; the events of her casting it on herself.
fn reveal(x: u16, y: u16, facing: Facing, spell: &str) -> (World, Vec<Event>, Data) {
    let data = objects();
    let mut world = eyed(&data, x, y, facing, 1);
    let wizard = six().swap_remove(2);
    apply(
        &mut world,
        &data,
        Command::Party(PartyCommand::Create(wizard)),
    )
    .expect("a wizard");
    let ilvara = world.party.members[1].id;
    let known = data.registry.spells.get(spell).expect("a reveal");
    if !world.party.members[1].known_spells.contains(&known) {
        world.party.members[1].known_spells.push(known);
    }
    let cast = Command::Cast {
        caster: ilvara,
        spell: spell.into(),
        target: Target::Member(ilvara),
    };
    let events = apply(&mut world, &data, cast).expect("cast");
    (world, events, data)
}

#[test]
fn a_reveal_finds_the_rune_by_its_aura_through_the_hedge_but_not_the_lever() {
    // Facing the hedge, the lever behind: no eye finds it, so only the spell is in play.
    let (world, events, data) = reveal(2, 1, Facing::South, "objects:spell:sense_magic");
    assert_eq!(
        noticed(&events),
        [("rune_1".to_owned(), Notice::Spell)],
        "three cells off, the spell's range exactly, unseen, with an aura; the lever has none"
    );
    assert!(!found(&world, &data, "lever_1"));
}

#[test]
fn detect_magic_is_the_base_pack_s_reveal_six_cells_deep() {
    let far = (6, 0, Facing::North);
    let (_, short, _) = reveal(far.0, far.1, far.2, "objects:spell:sense_magic");
    assert!(
        noticed(&short).is_empty(),
        "four cells: past the fixture's three"
    );
    let (world, events, data) = reveal(far.0, far.1, far.2, "base:spell:detect_magic");
    assert_eq!(noticed(&events), [("rune_1".to_owned(), Notice::Spell)]);
    let detect = data.registry.spells.get("base:spell:detect_magic");
    let spell = detect
        .and_then(|id| data.spells.get(&id))
        .expect("in the base pack");
    assert_eq!(
        spell.effect,
        Some(SpellEffect::Utility(Utility::Reveal {
            range_tiles: 6,
            minutes: 10
        })),
        "30 feet, 10 minutes"
    );
    assert!(spell.concentration && spell.ritual && spell.level == 1);
    assert_eq!(spell.school, School::Divination);
    assert!(
        world.party.members[1]
            .known_spells
            .iter()
            .any(|s| Some(*s) == detect),
        "a new wizard knows it from the class list"
    );
    assert_eq!(data.rules.value("notice_tiles"), Some(2));
    assert_eq!(data.rules.value("search_minutes"), Some(10));
}

#[test]
fn search_is_a_script_word() {
    let data = objects();
    let world = in_yard(&data, 0, 0, 1, Facing::North);
    let word = omnis_sim::Word::parse("search").expect("a word");
    assert_eq!(word.command(&world, &data), Some(Command::Search));
    assert_eq!(Command::Search.word(), "search");
}

// Lore (owner, 2026-10-16): text a search turns up in reach, from a cell or an object.

/// The lore a command's events told, as (text key, object).
fn told(events: &[Event]) -> Vec<(String, Option<String>)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Lore { key, object } => Some((key.clone(), object.clone())),
            _ => None,
        })
        .collect()
}

/// The search's roll among `events`.
fn rolled(events: &[Event]) -> i64 {
    events
        .iter()
        .find_map(|e| match e {
            Event::Searched { roll, .. } => Some(roll.total),
            _ => None,
        })
        .expect("a search rolls")
}

fn search(world: &mut World, data: &Data) -> Vec<Event> {
    apply(world, data, Command::Search).expect("exploring")
}

const BOOTPRINTS: &str = "objects:text:lore.bootprints";

#[test]
fn a_cell_s_lore_is_told_by_every_search_after_the_finds() {
    let data = objects();
    let mut world = eyed(&data, 2, 2, Facing::North, 1);
    for _ in 0..2 {
        let events = search(&mut world, &data);
        assert_eq!(told(&events), [(BOOTPRINTS.to_owned(), None)]);
        let lore = events.iter().position(|e| matches!(e, Event::Lore { .. }));
        let searched = events
            .iter()
            .position(|e| matches!(e, Event::Searched { .. }));
        let time = events
            .iter()
            .position(|e| matches!(e, Event::TimeAdvanced { .. }));
        assert!(
            searched < lore && lore < time,
            "after the roll, before the time"
        );
    }
    assert!(
        world.known.lore.is_empty(),
        "lore told every time is not remembered"
    );
}

#[test]
fn lore_in_the_faced_cell_is_told_and_none_through_a_wall() {
    let data = objects();
    let mut world = eyed(&data, 2, 1, Facing::South, 1);
    assert_eq!(
        told(&search(&mut world, &data)),
        [(BOOTPRINTS.to_owned(), None)]
    );
    // South of the hedge, facing the bootprints across it.
    let mut world = eyed(&data, 2, 3, Facing::North, 1);
    assert!(told(&search(&mut world, &data)).is_empty());
}

#[test]
fn lore_with_a_difficulty_is_told_on_a_roll_that_meets_it_and_once_only() {
    let data = objects();
    let carving = ("objects:text:lore.carving".to_owned(), None);
    let (mut hits, mut misses) = (0, 0);
    for seed in 0..40 {
        let mut world = eyed(&data, 4, 3, Facing::West, 1);
        world.seed = seed;
        let events = search(&mut world, &data);
        let met = rolled(&events) >= 10;
        assert_eq!(
            told(&events),
            if met {
                vec![carving.clone()]
            } else {
                Vec::new()
            },
            "seed {seed}"
        );
        let kept = |w: &World| w.known.knows_lore(yard(&data), "carving");
        assert_eq!(kept(&world), met);
        if !met {
            misses += 1;
            continue;
        }
        hits += 1;
        // Told once: never again, through the world's text and back.
        let text = world.to_ron().expect("writes");
        let mut back = World::from_ron(&text, &data, false).expect("reads");
        assert!(kept(&back));
        for _ in 0..3 {
            assert!(told(&search(&mut back, &data)).is_empty());
        }
    }
    assert!(hits > 0 && misses > 0, "{hits} told, {misses} not");
}

#[test]
fn an_object_s_lore_is_its_placement_s_over_its_kind_s() {
    let data = objects();
    // The crate's is its kind's, every time.
    let mut world = eyed(&data, 1, 2, Facing::North, 1);
    assert_eq!(
        told(&search(&mut world, &data)),
        [(
            "objects:text:crate.lore".to_owned(),
            Some("crate_1".to_owned())
        )]
    );
    // The statue's own, DC 12 and once, stands in for its kind's moss: a low roll tells nothing.
    let name = (
        "objects:text:statue.lore".to_owned(),
        Some("statue_1".to_owned()),
    );
    let (mut hits, mut misses) = (0, 0);
    for seed in 0..40 {
        let mut world = eyed(&data, 3, 1, Facing::North, 1);
        world.seed = seed;
        let events = search(&mut world, &data);
        if rolled(&events) >= 12 {
            hits += 1;
            assert_eq!(told(&events), std::slice::from_ref(&name));
            assert!(world.known.was_told(yard(&data), "statue_1"));
            assert!(told(&search(&mut world, &data)).is_empty(), "once");
        } else {
            misses += 1;
            assert!(told(&events).is_empty(), "seed {seed}: not the kind's moss");
        }
    }
    assert!(hits > 0 && misses > 0, "{hits} told, {misses} not");
}

#[test]
fn a_hidden_object_s_lore_is_told_only_once_it_is_found() {
    let lore = (
        "objects:text:lever.lore".to_owned(),
        Some("lever_1".to_owned()),
    );
    let (mut hits, mut misses) = (0, 0);
    for seed in 0..40 {
        let (_, events, _) = search_the_lever(seed);
        if noticed(&events).is_empty() {
            misses += 1;
            assert!(told(&events).is_empty(), "seed {seed}");
        } else {
            hits += 1;
            assert_eq!(told(&events), std::slice::from_ref(&lore), "seed {seed}");
        }
    }
    assert!(hits > 0 && misses > 0);
}

#[test]
fn an_older_save_that_kept_finds_on_the_map_gives_them_to_the_party() {
    let data = objects();
    let mut world = eyed(&data, 0, 2, Facing::South, 10);
    world.map_state(yard(&data)).objects.insert(
        "lever_1".into(),
        omnis_sim::objects::ObjectState {
            state: Some("marker".into()),
            ..Default::default()
        },
    );
    world.schema = 7;
    let text = omnis_data::ron_io::to_string(&world).expect("ron");
    let old = text
        .replace(
            "state: Some(\"marker\"),",
            "noticed: true,\n                    told: true,",
        )
        .replace(
            "cleared: [],",
            "cleared: [],\n            lore_told: [\"carving\"],",
        );
    assert_ne!(old, text, "the text was made old");
    let back = World::from_ron(&old, &data, false).expect("loads");
    let map = yard(&data);
    assert!(back.known.has_noticed(map, "lever_1"));
    assert!(back.known.was_told(map, "lever_1"));
    assert!(back.known.knows_lore(map, "carving"));
    assert!(back.maps.get(&map).is_none_or(|s| s.objects.is_empty()));
}

/// Whose find each `Noticed` event says it was, in the order told.
fn finders(events: &[Event]) -> Vec<Option<omnis_core::CharacterId>> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Noticed { by, .. } => Some(*by),
            _ => None,
        })
        .collect()
}

/// The deeds of finding among `deeds`.
fn finds(deeds: &[Deed]) -> Vec<Deed> {
    let found = |d: &&Deed| matches!(d.act, Act::Noticed { .. });
    deeds.iter().filter(found).cloned().collect()
}

fn find(data: &Data, id: &str, by: Option<omnis_core::CharacterId>) -> Deed {
    Deed {
        actor: Actor::Party,
        act: Act::Noticed {
            thing: Thing::of(yard(data), id),
            by,
        },
    }
}

#[test]
fn a_find_is_a_deed_that_names_whose_eye_or_search_it_was() {
    let data = objects();
    let passive = |world: &World, i: usize| {
        let skill = omnis_data::Skill::Perception;
        omnis_sim::omnis_rules::passive(&world.party.members[i], &data, skill).expect("an eye")
    };
    // Two in the party; the second is made the sharper, then the equal, then the duller.
    let pair = |wisdom: u8| {
        let mut world = eyed(&data, 0, 2, Facing::South, 10);
        let wizard = six().swap_remove(2);
        apply(
            &mut world,
            &data,
            Command::Party(PartyCommand::Create(wizard)),
        )
        .expect("a second");
        world.party.members[1].scores[Ability::Wisdom.index()] = wisdom;
        world
    };
    let equal = (1..=20)
        .find(|w| passive(&pair(*w), 1) == 12)
        .expect("a Wisdom that makes the eyes equal");
    for (wisdom, whose) in [(20, 1), (equal, 0), (1, 0)] {
        let mut world = pair(wisdom);
        let by = world.party.members[whose].id;
        let told = enacted(&mut world, &data, Command::Turn(Rotation::Around)).expect("a turn");
        assert_eq!(
            finds(&told.deeds),
            [find(&data, "lever_1", Some(by))],
            "Wisdom {wisdom}: the sharpest eye, the first among equals"
        );
        assert_eq!(finders(&told), [Some(by)], "the event names the same eye");
        let again = enacted(&mut world, &data, Command::Turn(Rotation::Around)).expect("a turn");
        assert_eq!(finds(&again.deeds), [], "found once");
    }

    // A search is the searcher's find, and a search that finds nothing is no deed.
    let (mut hits, mut misses) = (0, 0);
    for seed in 0..40 {
        let mut world = eyed(&data, 0, 1, Facing::North, 1);
        world.seed = seed;
        let searcher = world.party.members[0].id;
        let told = enacted(&mut world, &data, Command::Search).expect("exploring");
        if found(&world, &data, "lever_1") {
            hits += 1;
            assert_eq!(finds(&told.deeds), [find(&data, "lever_1", Some(searcher))]);
            assert_eq!(
                finders(&told),
                [Some(searcher)],
                "the event names the searcher"
            );
        } else {
            misses += 1;
            assert_eq!(finds(&told.deeds), []);
        }
    }
    assert!(hits > 0 && misses > 0, "{hits} found, {misses} not");
}

#[test]
fn what_a_spell_shows_is_nobody_s_find_and_the_caster_s_deed() {
    let data = objects();
    let mut world = eyed(&data, 2, 1, Facing::South, 1);
    let wizard = six().swap_remove(2);
    apply(
        &mut world,
        &data,
        Command::Party(PartyCommand::Create(wizard)),
    )
    .expect("a wizard");
    let ilvara = world.party.members[1].id;
    let spell = "objects:spell:sense_magic";
    let known = data.registry.spells.get(spell).expect("a reveal");
    world.party.members[1].known_spells.push(known);
    let cast = Command::Cast {
        caster: ilvara,
        spell: spell.into(),
        target: Target::Member(ilvara),
    };
    let told = enacted(&mut world, &data, cast).expect("cast");
    let mut rune = find(&data, "rune_1", None);
    rune.actor = Actor::Member(ilvara);
    assert_eq!(finds(&told.deeds), [rune]);
    assert_eq!(finders(&told), [None], "the event names nobody");
}

// Forgetting (owner, 2026-12-01; `tasks/plans/noticing-forgetting.md`): a find left untouched
// is hidden again once the party is `forget_tiles` squares from it, or leaves its map.

/// The lever spotted from (0, 2): one member with a sharp enough eye.
fn lever_spotted(data: &Data) -> World {
    let mut world = eyed(data, 0, 2, Facing::South, 10);
    let events = turn(&mut world, data, Rotation::Around);
    assert_eq!(noticed(&events), [("lever_1".to_owned(), Notice::Passive)]);
    world
}

/// The objects each `Forgotten` event names, with its map's id.
fn forgotten(events: &[Event]) -> Vec<(String, String)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Forgotten { object, map } => Some((object.clone(), map.clone())),
            _ => None,
        })
        .collect()
}

/// The party set down at `(x, y)` of its map, and a turn made there.
fn turned_at(world: &mut World, data: &Data, x: u16, y: u16) -> Vec<Event> {
    (world.position.x, world.position.y) = (x, y);
    turn(world, data, Rotation::Left)
}

#[test]
fn a_find_left_untouched_is_forgotten_ten_squares_off_and_not_nine() {
    let data = objects();
    let mut world = lever_spotted(&data);
    let nine = turned_at(&mut world, &data, 9, 2);
    assert_eq!(forgotten(&nine), [], "nine squares from (0, 0)");
    assert!(found(&world, &data, "lever_1"));
    let told = {
        (world.position.x, world.position.y) = (10, 2);
        enacted(&mut world, &data, Command::Turn(Rotation::Left)).expect("a turn")
    };
    let yard_id = "objects:map:yard".to_owned();
    assert_eq!(forgotten(&told), [("lever_1".to_owned(), yard_id)]);
    assert!(!found(&world, &data, "lever_1"));
    let forgot = |d: &&Deed| matches!(d.act, Act::Forgot { .. });
    let deeds: Vec<&Deed> = told.deeds.iter().filter(forgot).collect();
    assert_eq!(deeds.len(), 1);
    assert_eq!(
        deeds[0].act,
        Act::Forgot {
            thing: Thing::of(yard(&data), "lever_1")
        }
    );
    // Once: nothing more is said of it while it stays unfound.
    assert_eq!(forgotten(&turn(&mut world, &data, Rotation::Left)), []);
    // It is hidden as it was before it was found: not in reach, and found again as the first time.
    (world.position.x, world.position.y, world.position.facing) = (0, 2, Facing::South);
    let back = turn(&mut world, &data, Rotation::Around);
    assert_eq!(noticed(&back), [("lever_1".to_owned(), Notice::Passive)]);
    assert!(found(&world, &data, "lever_1"));
}

#[test]
fn the_pack_s_rule_sets_how_far_and_nought_means_never() {
    let mut data = objects();
    data.rules.insert_value("forget_tiles", 3);
    let mut world = lever_spotted(&data);
    assert_eq!(forgotten(&turned_at(&mut world, &data, 2, 2)), []);
    assert_eq!(forgotten(&turned_at(&mut world, &data, 3, 2)).len(), 1);

    data.rules.insert_value("forget_tiles", 0);
    let mut world = lever_spotted(&data);
    assert_eq!(forgotten(&turned_at(&mut world, &data, 30, 2)), []);
    world.position.map = data.registry.maps.get("test:map:town").expect("the town");
    assert_eq!(forgotten(&turned_at(&mut world, &data, 1, 1)), []);
    assert!(world.known.has_noticed(yard(&data), "lever_1"));
}

#[test]
fn leaving_the_map_forgets_what_was_found_on_it() {
    let data = objects();
    let mut world = lever_spotted(&data);
    world.position.map = data.registry.maps.get("test:map:town").expect("the town");
    let events = turned_at(&mut world, &data, 1, 1);
    assert_eq!(
        forgotten(&events),
        [("lever_1".to_owned(), "objects:map:yard".to_owned())]
    );
    assert!(!world.known.has_noticed(yard(&data), "lever_1"));
}

#[test]
fn a_thing_the_party_has_used_is_never_forgotten() {
    let data = objects();
    let mut world = lever_spotted(&data);
    // Walk to it and pull it.
    (world.position.x, world.position.y, world.position.facing) = (0, 1, Facing::North);
    let pull = Command::Act {
        object: "lever_1".into(),
        verb: omnis_data::Verb::Pull,
        option: 0,
    };
    apply(&mut world, &data, pull).expect("pulled");
    assert_eq!(forgotten(&turned_at(&mut world, &data, 20, 2)), []);
    world.position.map = data.registry.maps.get("test:map:town").expect("the town");
    assert_eq!(forgotten(&turned_at(&mut world, &data, 1, 1)), []);
    assert!(world.known.has_noticed(yard(&data), "lever_1"));
}

#[test]
fn a_reveal_in_force_keeps_what_it_shows_and_nothing_else() {
    let (mut world, events, mut data) = reveal(2, 1, Facing::South, "objects:spell:sense_magic");
    assert_eq!(noticed(&events), [("rune_1".to_owned(), Notice::Spell)]);
    // The fixture's reveal reaches three cells; forgetting is set to three.
    data.rules.insert_value("forget_tiles", 3);
    // The lever has no aura: known, three cells off, inside the spell's range, it is lost.
    world.known.notice(yard(&data), "lever_1");
    world.position.facing = Facing::East;
    let events = turned_at(&mut world, &data, 3, 1);
    assert_eq!(
        forgotten(&events),
        [("lever_1".to_owned(), "objects:map:yard".to_owned())],
        "the rune, three cells off too, is the spell's"
    );
    for _ in 0..3 {
        let events = turn(&mut world, &data, Rotation::Left);
        assert_eq!(forgotten(&events), []);
        assert!(
            noticed(&events).iter().all(|(id, _)| id != "rune_1"),
            "and it is not found over and over"
        );
    }
    assert!(found(&world, &data, "rune_1"));
}

#[test]
fn no_rule_forgets_inside_the_eye_s_own_reach() {
    let mut data = objects();
    data.rules.insert_value("forget_tiles", 1);
    // Spotted two cells off, the eye's reach: kept there, turn after turn, and lost at three.
    let mut world = lever_spotted(&data);
    for _ in 0..4 {
        let events = turn(&mut world, &data, Rotation::Left);
        assert_eq!((forgotten(&events), noticed(&events)), (vec![], vec![]));
    }
    assert_eq!(forgotten(&turned_at(&mut world, &data, 3, 2)).len(), 1);
}
