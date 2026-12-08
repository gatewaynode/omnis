//! Traps as objects (step 8, A2): a trap is disarmed by its skill against its difficulty, with
//! its tool carried; a try short by five springs it on the one who tried; a safe trap is
//! silent; a placement tunes the difficulty and the dice. The fixture's row of traps
//! (`hooked:map:traps`): from the east a snare, one tuned easy, one tuned past anyone, a spring
//! gun, two vents.

use crate::hooks::{FORWARD, hooked};
use crate::hooks_harm::damage;
use crate::ledger::enacted;
use omnis_core::{CharacterId, Facing, Level, Position};
use omnis_data::{DamageType, Data, Skill, Verb};
use omnis_sim::event::{ActorRef, CheckKind};
use omnis_sim::objects::{Choice, Refusal, state_of};
use omnis_sim::{Command, Event, Rejection, Settings, Told, World, objects_view};

const TOOLS: &str = "base:item:thieves_tools";

/// A party of three in the trapped row at `x`, facing west, each with 50 hit points; the
/// second is the one deft hand, so whoever tries is not whoever leads.
fn row(data: &Data, seed: u64, x: u16, tools: bool) -> World {
    on(data, seed, "hooked:map:traps", (x, 0), tools)
}

/// The same party on `map` at `(x, y)`, facing west.
fn on(data: &Data, seed: u64, map: &str, (x, y): (u16, u16), tools: bool) -> World {
    let mut world = World::new(data, seed, Settings::default()).expect("entry map");
    crate::common::party_of(&mut world, data, 3);
    for (slot, member) in world.party.members.iter_mut().enumerate() {
        (member.hp, member.hp_max) = (50, 50);
        member.skills.retain(|s| *s != Skill::SleightOfHand);
        if slot == 1 {
            member.skills.push(Skill::SleightOfHand);
            member.scores[1] = 16;
        } else {
            member.scores[1] = 10;
        }
    }
    if tools {
        let id = data.registry.items.get(TOOLS).expect(TOOLS);
        world.party.inventory.push((id, 1));
    }
    world.position = Position {
        map: data.registry.maps.get(map).expect(map),
        level: Level(0),
        x,
        y,
        facing: Facing::West,
    };
    world
}

fn disarm(object: &str) -> Command {
    Command::Act {
        object: object.into(),
        verb: Verb::Disarm,
        option: 0,
    }
}

/// The sleight of hand `told` rolled: who, the total, the difficulty, whether it passed.
fn tried(told: &Told) -> Option<(CharacterId, i64, i64, bool)> {
    told.events.iter().find_map(|e| match e {
        Event::Check {
            actor: ActorRef::Member(who),
            kind: CheckKind::Skill(Skill::SleightOfHand),
            roll: Some(roll),
            dc,
            success,
        } => Some((*who, roll.total, *dc, *success)),
        _ => None,
    })
}

fn says(told: &Told, thing: &str, text: &str) -> bool {
    let said = |e: &Event| matches!(e, Event::ObjectMessage { object, key } if object == thing && key == text);
    told.events.iter().any(said)
}

fn fired(told: &Told) -> Vec<String> {
    let of = |e: &Event| match e {
        Event::HookFired { hook, .. } => Some(hook.clone()),
        _ => None,
    };
    told.events.iter().filter_map(of).collect()
}

fn hp(world: &World) -> Vec<i32> {
    world.party.members.iter().map(|m| m.hp).collect()
}

fn state(world: &World, data: &Data, id: &str) -> String {
    let map = &data.maps[&world.position.map];
    let placement = map.objects.iter().find(|p| p.id == id).expect(id);
    state_of(world, world.position.map, placement).to_owned()
}

/// What the view offers for `id`: each verb with its checks' difficulties and its refusal.
fn offered(world: &World, data: &Data, id: &str) -> Vec<(Verb, Vec<i64>, u32, Option<Rejection>)> {
    let view = objects_view(world, data);
    let object = view.objects.iter().find(|o| o.object == id).expect(id);
    let verbs = object.verbs.iter().map(|v| {
        let dcs = v.checks.iter().map(|c| c.dc).collect();
        (v.verb, dcs, v.minutes, v.refusal.clone())
    });
    verbs.collect()
}

/// The snare, tried from the next cell by the deft hand: made safe on a roll of its
/// difficulty; a slip short by less than five costs the time; short by five or more it bites
/// the one who tried, not whoever leads. Safe, it is silent and offers no disarm.
#[test]
fn a_snare_is_made_safe_slips_or_bites_the_one_who_tried() {
    let data = hooked();
    let (mut safe, mut slipped, mut bitten) = (0, 0, 0);
    for seed in 1..=60 {
        let mut world = row(&data, seed, 5, true);
        let deft = world.party.members[1].id;
        assert_eq!(
            offered(&world, &data, "snare_1"),
            [(Verb::Disarm, vec![12], 7, None)]
        );
        let before = world.clocks.clone();
        let told = enacted(&mut world, &data, disarm("snare_1")).expect("a try");
        let (who, total, dc, passed) = tried(&told).expect("a roll");
        assert_eq!((who, dc, passed), (deft, 12, total >= 12), "seed {seed}");
        assert_ne!(world.clocks, before, "a try takes its minutes");
        // The tool is not used up.
        assert_eq!(world.party.inventory.len(), 1);
        if total >= 12 {
            safe += 1;
            assert!(says(&told, "snare_1", "hooked:text:snare.safe"));
            assert_eq!(state(&world, &data, "snare_1"), "safe");
            assert_eq!((fired(&told), hp(&world)), (vec![], vec![50, 50, 50]));
            assert_eq!(offered(&world, &data, "snare_1"), []);
            let again = enacted(&mut world.clone(), &data, disarm("snare_1"));
            let not_offered = Rejection::VerbRefused {
                reason: Refusal::NotOffered,
            };
            assert_eq!(again.err(), Some(not_offered));
            let told = enacted(&mut world, &data, FORWARD).expect("the step");
            assert_eq!(world.position.x, 4);
            assert_eq!((fired(&told), hp(&world)), (vec![], vec![50, 50, 50]));
            continue;
        }
        assert!(says(&told, "snare_1", "hooked:text:snare.slip"));
        assert!(!says(&told, "snare_1", "hooked:text:snare.safe"));
        assert_eq!(state(&world, &data, "snare_1"), "armed");
        assert_eq!(
            offered(&world, &data, "snare_1").len(),
            1,
            "it may be tried again"
        );
        if total > 12 - 5 {
            slipped += 1;
            assert_eq!(
                (fired(&told), hp(&world)),
                (vec![], vec![50, 50, 50]),
                "{total}"
            );
        } else {
            bitten += 1;
            assert_eq!(fired(&told), ["bite"], "seed {seed}, {total}");
            assert!(says(&told, "snare_1", "hooked:text:snare.bite"));
            let hits = damage(&told);
            assert_eq!(hits.len(), 1);
            assert_eq!(
                (hits[0].0, hits[0].1, hits[0].3),
                (deft, DamageType::Piercing, 4)
            );
            assert_eq!(hp(&world), [50, 46, 50]);
        }
    }
    assert!(
        safe > 0 && slipped > 0 && bitten > 0,
        "{safe} safe, {slipped} slipped, {bitten} bitten"
    );
}

/// Use at a trap alone in reach never tries its disarm unasked (owner, 2026-12-08): it may
/// spring the trap, so the engine asks, listing the disarm, and nothing is rolled or spent.
#[test]
fn use_never_tries_a_disarm_unasked() {
    let data = hooked();
    let mut world = row(&data, 1, 5, true);
    let before = world.clone();
    let asked = enacted(&mut world, &data, Command::Interact);
    let Err(Rejection::ChooseVerb { choices }) = asked else {
        panic!("Use tried the disarm: {asked:?}");
    };
    assert_eq!(
        choices,
        [Choice::Object {
            object: "snare_1".into(),
            verb: Verb::Disarm,
            option: 0,
        }]
    );
    assert_eq!(world, before, "nothing rolled, no time spent");
}

/// Armed, the snare bites whoever leads when walked onto.
#[test]
fn an_armed_snare_bites_whoever_leads() {
    let data = hooked();
    let mut world = row(&data, 4, 5, true);
    let told = enacted(&mut world, &data, FORWARD).expect("the step");
    assert_eq!(fired(&told), ["bite"]);
    assert_eq!(hp(&world), [46, 50, 50]);
}

/// With no tools carried the try is refused before any die, and the view says why.
#[test]
fn without_its_tool_a_disarm_is_refused_and_rolls_nothing() {
    let data = hooked();
    let mut world = row(&data, 4, 5, false);
    let lacks = Rejection::VerbRefused {
        reason: Refusal::Lacks { item: TOOLS.into() },
    };
    assert_eq!(
        offered(&world, &data, "snare_1"),
        [(Verb::Disarm, vec![12], 7, Some(lacks.clone()))]
    );
    let before = world.clone();
    assert_eq!(
        enacted(&mut world, &data, disarm("snare_1")).err(),
        Some(lacks)
    );
    assert_eq!(world, before);
}

/// One placement tuned easy is always made safe and bites harder; one tuned past anyone
/// always bites the one who tried, with its kind's teeth.
#[test]
fn a_placement_tunes_the_difficulty_and_the_dice() {
    let data = hooked();
    for seed in 1..=12 {
        let mut world = row(&data, seed, 4, true);
        assert_eq!(offered(&world, &data, "snare_easy")[0].1, [1]);
        let told = enacted(&mut world, &data, disarm("snare_easy")).expect("a try");
        let (_, _, dc, passed) = tried(&told).expect("a roll");
        assert_eq!((dc, passed), (1, true), "seed {seed}");
        assert_eq!(state(&world, &data, "snare_easy"), "safe");

        let mut world = row(&data, seed, 3, true);
        assert_eq!(offered(&world, &data, "snare_hard")[0].1, [30]);
        let told = enacted(&mut world, &data, disarm("snare_hard")).expect("a try");
        let (_, total, dc, passed) = tried(&told).expect("a roll");
        assert!(dc == 30 && !passed && total <= 25, "seed {seed}: {total}");
        assert_eq!(fired(&told), ["bite"]);
        assert_eq!(hp(&world), [50, 46, 50], "its kind's four");
    }
    let mut world = row(&data, 2, 4, true);
    let told = enacted(&mut world, &data, FORWARD).expect("onto the easy one");
    assert_eq!(fired(&told), ["bite"]);
    assert_eq!(hp(&world), [43, 50, 50], "tuned to seven");
}

/// The spring gun, sprung by a failed try: its harming hooks answer at once, the shot and the
/// kick at the one who tried and the smoke at everyone, and the hook that only speaks stays
/// quiet. The shot is spent: a second failed try brings the kick and the smoke alone, and
/// walked onto after, the gun kicks whoever leads, smokes and clicks.
#[test]
fn a_sprung_gun_shoots_the_one_who_tried_and_its_one_shot_is_spent() {
    let data = hooked();
    let mut world = row(&data, 9, 2, false);
    assert_eq!(
        offered(&world, &data, "gun_1"),
        [(Verb::Disarm, vec![30], 1, None)]
    );
    let told = enacted(&mut world, &data, disarm("gun_1")).expect("a try without tools");
    assert_eq!(fired(&told), ["shot", "kick", "smoke"]);
    assert_eq!(hp(&world), [49, 42, 49]);
    assert_eq!(state(&world, &data, "gun_1"), "armed");
    let told = enacted(&mut world, &data, disarm("gun_1")).expect("a second try");
    assert_eq!(fired(&told), ["kick", "smoke"]);
    assert_eq!(hp(&world), [48, 39, 48]);
    let told = enacted(&mut world, &data, FORWARD).expect("the step");
    assert_eq!(world.position.x, 1);
    assert_eq!(fired(&told), ["kick", "smoke", "click"]);
    assert_eq!(hp(&world), [45, 38, 47]);
}

/// One the shot kills is not kicked: a sprung trap aims at the one who tried only while they
/// live, and at nobody in their place.
#[test]
fn a_sprung_trap_does_not_strike_the_one_it_has_killed() {
    let data = hooked();
    let mut world = row(&data, 9, 2, false);
    let deft = world.party.members[1].id;
    (world.party.members[1].hp, world.party.members[1].hp_max) = (1, 2);
    let told = enacted(&mut world, &data, disarm("gun_1")).expect("a try");
    assert_eq!(fired(&told), ["shot", "kick", "smoke"]);
    let hits = damage(&told);
    let on_deft = hits.iter().filter(|h| h.0 == deft).count();
    assert_eq!(
        (hits.len(), on_deft),
        (3, 1),
        "the shot, then smoke on the two who live"
    );
    let hps: Vec<i32> = world
        .party
        .members
        .iter()
        .filter(|m| m.id != deft)
        .map(|m| m.hp)
        .collect();
    assert_eq!(hps, [49, 49]);
}

/// A trap with no disarm offers none, found or not; it hides at its kind's difficulty unless
/// its placement names one, and a kind that names none lies in plain sight.
#[test]
fn a_trap_with_no_disarm_offers_none_and_hides_as_its_kind_or_its_placement_says() {
    let data = hooked();
    let mut world = row(&data, 1, 1, true);
    let map = &data.maps[&world.position.map];
    let hidden = |id: &str| map.objects.iter().find(|p| p.id == id).expect(id).hidden;
    assert_eq!(
        (
            hidden("vent_1"),
            hidden("vent_2"),
            hidden("snare_1"),
            hidden("gun_1")
        ),
        (Some(14), Some(5), None, None)
    );
    let seen = |world: &World, id: &str| {
        objects_view(world, &data)
            .objects
            .iter()
            .any(|o| o.object == id)
    };
    assert!(!seen(&world, "vent_1"));
    world.known.notice(world.position.map, "vent_1");
    assert!(seen(&world, "vent_1"));
    assert_eq!(offered(&world, &data, "vent_1"), []);
    let not_offered = Rejection::VerbRefused {
        reason: Refusal::NotOffered,
    };
    assert_eq!(
        enacted(&mut world, &data, disarm("vent_1")).err(),
        Some(not_offered)
    );
    let told = enacted(&mut world, &data, FORWARD).expect("the step");
    assert_eq!(fired(&told), ["gas", "gas"]);
    // Three of poison from each vent to all three; the second member's kind resists poison.
    assert_eq!(damage(&told).len(), 6);
    assert_eq!(hp(&world), [44, 48, 44]);
}

// Nesting (A3): a trap nested in a thing of its cell.

const YARD: &str = "objects:map:yard";

fn open(object: &str) -> Command {
    Command::Act {
        object: object.into(),
        verb: Verb::Open,
        option: 0,
    }
}

fn no_such(object: &str) -> Option<Rejection> {
    Some(Rejection::NoSuchObject {
        object: object.into(),
    })
}

/// What the view lists in reach: each thing with the thing it is nested in.
fn listed(world: &World, data: &Data) -> Vec<(String, Option<String>)> {
    let view = objects_view(world, data);
    let pair = |o: &omnis_sim::objects_view::ObjectView| (o.object.clone(), o.inside.clone());
    view.objects.iter().map(pair).collect()
}

/// Whether anything draws `id`: the viewport, or the whole level's listing.
fn drawn(world: &World, data: &Data, id: &str) -> bool {
    let seen = omnis_sim::query::viewport(world, data).expect("a view");
    let (all, _) = omnis_sim::objects_view::on_level(world, data, world.position.map, Level(0));
    seen.objects.iter().chain(&all).any(|o| o.object == id)
}

/// The yard's second chest holds a needle nested in its lock. Unfound, it is not there to a
/// hand; found, it is listed as the chest's, drawn nowhere, and eased out with tools: the lid
/// then comes up with nothing sprung.
#[test]
fn a_needle_nested_in_a_chest_is_found_and_eased_out_from_the_chest() {
    let data = crate::objects::objects();
    let mut clean = 0;
    for seed in 1..=30 {
        let mut world = on(&data, seed, YARD, (1, 4), true);
        let here = world.position.map;
        let chest = ("chest_2".to_owned(), None);
        let needle = ("needle_1".to_owned(), Some("chest_2".to_owned()));
        assert!(listed(&world, &data).contains(&chest));
        assert!(!listed(&world, &data).contains(&needle));
        let unfound = enacted(&mut world.clone(), &data, disarm("needle_1"));
        assert_eq!(unfound.err(), no_such("needle_1"));
        world.known.notice(here, "needle_1");
        assert!(listed(&world, &data).contains(&needle), "seed {seed}");
        assert!(!drawn(&world, &data, "needle_1"), "nothing nested is drawn");
        assert!(drawn(&world, &data, "chest_2"));
        assert_eq!(
            offered(&world, &data, "needle_1"),
            [(Verb::Disarm, vec![13], 5, None)]
        );
        let mut sprung = false;
        for _ in 0..80 {
            let told = enacted(&mut world, &data, disarm("needle_1")).expect("a try");
            sprung |= !fired(&told).is_empty();
            if says(&told, "needle_1", "objects:text:needle.out") {
                break;
            }
        }
        assert_eq!(state(&world, &data, "needle_1"), "safe", "seed {seed}");
        assert_eq!(offered(&world, &data, "needle_1"), []);
        clean += u32::from(!sprung);
        let before = hp(&world);
        let mut up = false;
        for _ in 0..80 {
            let told = enacted(&mut world, &data, open("chest_2")).expect("a try");
            assert_eq!(fired(&told), [] as [&str; 0], "seed {seed}");
            if says(&told, "chest_2", "objects:text:chest.opened") {
                up = true;
                break;
            }
        }
        assert!(up, "seed {seed}: the lid never came up");
        assert_eq!(hp(&world), before, "a needle eased out pricks nobody");
    }
    assert!(clean > 0, "no seed eased the needle out before it sprang");
}

/// The needle waits for the lid, and a disarm short by five springs it all the same: on the
/// one who tried, once, so the lid then comes up with nothing left to spring.
#[test]
fn a_nested_needle_sprung_by_a_slip_pricks_the_one_who_tried() {
    let data = crate::objects::objects();
    let mut pricked = 0;
    for seed in 1..=60 {
        let mut world = on(&data, seed, YARD, (1, 4), true);
        let here = world.position.map;
        let deft = world.party.members[1].id;
        world.known.notice(here, "needle_1");
        let told = enacted(&mut world, &data, disarm("needle_1")).expect("a try");
        let (who, total, dc, _) = tried(&told).expect("a roll");
        assert_eq!((who, dc), (deft, 13));
        if total > 13 - 5 {
            assert_eq!(fired(&told), [] as [&str; 0], "seed {seed}");
            continue;
        }
        pricked += 1;
        assert_eq!(fired(&told), ["needle"], "seed {seed}");
        assert!(says(&told, "needle_1", "objects:text:chest.needle"));
        let hits = damage(&told);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].0, hits[0].1), (deft, DamageType::Poison));
        let mut up = false;
        for _ in 0..80 {
            let told = enacted(&mut world, &data, open("chest_2")).expect("a try");
            assert_eq!(fired(&told), [] as [&str; 0], "the needle is spent");
            if says(&told, "chest_2", "objects:text:chest.opened") {
                up = true;
                break;
            }
        }
        assert!(up, "seed {seed}: the lid never came up");
    }
    assert!(pricked > 0, "no seed slipped by five");
}

/// A chest smashed or taken away takes its needle with it: a found one is no longer in reach,
/// and one not yet found is never turned up by a search.
#[test]
fn a_chest_broken_or_taken_takes_its_needle_with_it() {
    let data = crate::objects::objects();
    for broken in [true, false] {
        let mut world = on(&data, 4, YARD, (1, 4), true);
        let here = world.position.map;
        let state = world.maps.entry(here).or_default();
        let chest = state.objects.entry("chest_2".into()).or_default();
        (chest.broken, chest.removed) = (broken, !broken);
        for _ in 0..30 {
            enacted(&mut world, &data, Command::Search).expect("a search");
        }
        assert!(
            !world.known.has_noticed(here, "needle_1"),
            "found a needle in no chest"
        );
        world.known.notice(here, "needle_1");
        assert!(listed(&world, &data).iter().all(|(id, _)| id != "needle_1"));
        let tried = enacted(&mut world, &data, disarm("needle_1"));
        assert_eq!(tried.err(), no_such("needle_1"));
    }
    // The chest whole, the same searches turn the needle up.
    let mut world = on(&data, 4, YARD, (1, 4), true);
    let here = world.position.map;
    for _ in 0..30 {
        enacted(&mut world, &data, Command::Search).expect("a search");
    }
    assert!(world.known.has_noticed(here, "needle_1"));
}

/// What is nested in a thing not yet found is out of reach with it, though it is in plain
/// sight itself; the thing found, both are listed.
#[test]
fn what_is_nested_in_a_hidden_thing_waits_for_it_to_be_found() {
    let data = hooked();
    let mut world = on(&data, 2, "hooked:map:nest", (2, 0), false);
    let here = world.position.map;
    assert_eq!(listed(&world, &data), []);
    let tried = enacted(&mut world.clone(), &data, disarm("thorn"));
    assert_eq!(tried.err(), no_such("thorn"));
    world.known.notice(here, "cache");
    assert_eq!(
        listed(&world, &data),
        [
            ("cache".to_owned(), None),
            ("thorn".to_owned(), Some("cache".to_owned()))
        ]
    );
    assert_eq!(
        offered(&world, &data, "thorn"),
        [(Verb::Disarm, vec![12], 1, None)]
    );
}

/// The pit's post holds a needle in plain sight: a pull pricks whoever leads each time, and
/// eased out from the post it pricks nobody.
#[test]
fn a_needle_in_a_post_pricks_at_each_pull_until_it_is_eased_out() {
    let data = hooked();
    let pull = |object: &str| Command::Act {
        object: object.into(),
        verb: Verb::Pull,
        option: 0,
    };
    let mut world = on(&data, 3, "hooked:map:pit", (5, 0), false);
    let first = world.party.members[0].id;
    let told = enacted(&mut world.clone(), &data, pull("trapped")).expect("a pull");
    // Its kind's hook as the post comes down, then its own once it is down.
    assert_eq!(fired(&told), ["needle", "twang"]);
    assert!(says(&told, "sting", "hooked:text:needle"));
    assert!(says(&told, "sting", "hooked:text:twang"));
    assert_eq!(damage(&told)[0].0, first);
    // The needle itself is not pulled: it offers its disarm and nothing else.
    assert_eq!(
        offered(&world, &data, "sting"),
        [(Verb::Disarm, vec![12], 1, None)]
    );
    for _ in 0..80 {
        let told = enacted(&mut world, &data, disarm("sting")).expect("a try");
        if says(&told, "sting", "hooked:text:needle.out") {
            break;
        }
    }
    assert_eq!(state(&world, &data, "sting"), "safe");
    let before = hp(&world);
    let told = enacted(&mut world, &data, pull("trapped")).expect("a pull");
    assert_eq!((fired(&told), hp(&world)), (vec![], before));
}

// Spells and the hand at a distance (A4).

const UNBIND: &str = "hooked:spell:unbind";
const MAGE_HAND: &str = "base:spell:mage_hand";

/// The first member, taught `spell`, casting it at the thing `object`.
fn cast(world: &mut World, data: &Data, spell: &str, object: &str) -> Command {
    let id = data.registry.spells.get(spell).expect(spell);
    let caster = &mut world.party.members[0];
    if !caster.known_spells.contains(&id) {
        caster.known_spells.push(id);
    }
    Command::Cast {
        caster: caster.id,
        spell: spell.into(),
        target: omnis_sim::Target::Object {
            object: object.into(),
        },
    }
}

/// The things `spell` may be sent at by the first member, each with its refusal.
fn aims(world: &mut World, data: &Data, spell: &str) -> Vec<(String, Option<Rejection>)> {
    let _ = cast(world, data, spell, "");
    let chosen = omnis_sim::Chosen::Spell {
        spell: spell.into(),
        pay: omnis_sim::Pay::Action,
    };
    let first = world.party.members[0].id;
    let rows = omnis_sim::targets(world, data, first, &chosen).expect("rows");
    let thing = |row: &omnis_sim::TargetView| match &row.target {
        omnis_sim::Target::Object { object } => Some((object.clone(), row.refusal.clone())),
        _ => None,
    };
    rows.iter().filter_map(thing).collect()
}

fn rolled(told: &Told) -> bool {
    told.events.iter().any(|e| matches!(e, Event::Check { .. }))
}

/// A spell the snare lists, cast at it, makes it safe: no roll, no tool, the cast's own
/// time. It is offered only the traps that list it and are still live, and is no spell at
/// anything else.
#[test]
fn a_listed_spell_cast_at_a_trap_makes_it_safe_with_no_roll_and_no_tool() {
    let data = hooked();
    for seed in 1..=8 {
        let mut world = row(&data, seed, 5, false);
        // In its two cells' reach: the snare and the one tuned easy, not the gun beyond nor
        // the hard snare past its range.
        assert_eq!(
            aims(&mut world, &data, UNBIND),
            [
                ("snare_1".to_owned(), None),
                ("snare_easy".to_owned(), None)
            ]
        );
        let before = world.clocks.clone();
        let command = cast(&mut world, &data, UNBIND, "snare_1");
        let told = enacted(&mut world, &data, command).expect("the cast");
        assert!(!rolled(&told), "seed {seed}: a spell rolls nothing");
        assert!(says(&told, "snare_1", "hooked:text:snare.safe"));
        let used = Event::ObjectUsed {
            object: "snare_1".into(),
            verb: Verb::Disarm,
            success: true,
        };
        assert!(told.events.contains(&used));
        assert_eq!(state(&world, &data, "snare_1"), "safe");
        assert_ne!(world.clocks, before, "a cast takes its time");
        assert_eq!(
            aims(&mut world, &data, UNBIND),
            [("snare_easy".to_owned(), None)]
        );
        // Safe, it is no target; nor is the air.
        let again = cast(&mut world, &data, UNBIND, "snare_1");
        let not = Rejection::NotCastable {
            spell: UNBIND.into(),
        };
        assert_eq!(enacted(&mut world.clone(), &data, again).err(), Some(not));
        let told = enacted(&mut world, &data, FORWARD).expect("the step");
        assert_eq!((fired(&told), hp(&world)), (vec![], vec![50, 50, 50]));
    }
    // Past its two cells the spell does not reach.
    let mut world = row(&data, 1, 5, false);
    let far = cast(&mut world, &data, UNBIND, "snare_hard");
    assert_eq!(
        enacted(&mut world, &data, far).err(),
        Some(Rejection::BeyondRange)
    );
    // A broken snare is no trap to make safe.
    let here = world.position.map;
    let snare = world.maps.entry(here).or_default();
    snare.objects.entry("snare_1".into()).or_default().broken = true;
    assert_eq!(
        aims(&mut world, &data, UNBIND),
        [("snare_easy".to_owned(), None)]
    );
    // A before-hook that refuses the disarm refuses the spell as it refuses the hand.
    let mut world = row(&data, 1, 5, true);
    let pressed = data
        .registry
        .flags
        .get(crate::hooks::PRESSED)
        .expect("flag");
    world.flags.insert(pressed, 3);
    let jammed = Some(crate::hooks::refused(
        Some("snare_1"),
        "jammed",
        "hooked:text:jammed",
    ));
    let by_spell = cast(&mut world, &data, UNBIND, "snare_1");
    assert_eq!(enacted(&mut world, &data, by_spell).err(), jammed);
    assert_eq!(enacted(&mut world, &data, disarm("snare_1")).err(), jammed);
    assert_eq!(
        aims(&mut world, &data, UNBIND)[0],
        ("snare_1".to_owned(), jammed)
    );
    // In a fight it is no spell at all: a fight has no cells.
    let mut world = row(&data, 1, 5, false);
    let _ = cast(&mut world, &data, UNBIND, "snare_1");
    crate::casting::start(&mut world, &data, &[("goblin", 1)]);
    assert!(crate::casting::until_turn_of(&mut world, &data, 0));
    let unbind = data.registry.spells.get(UNBIND).expect(UNBIND);
    let mut rng = omnis_core::Pcg32::seeded(1, 1);
    let in_fight = omnis_sim::combat::cast::check(&world, &data, 0, unbind, true, &mut rng);
    let not = Rejection::NotCastable {
        spell: UNBIND.into(),
    };
    assert_eq!(in_fight.err(), Some(not));
    assert_eq!(aims(&mut world, &data, UNBIND), []);
    // The gun lists no spell: beside it, the spell is not one to cast at it.
    let mut world = row(&data, 1, 2, false);
    assert!(
        aims(&mut world, &data, UNBIND)
            .iter()
            .all(|(id, _)| id != "gun_1")
    );
    let command = cast(&mut world, &data, UNBIND, "gun_1");
    let not = Rejection::NotCastable {
        spell: UNBIND.into(),
    };
    assert_eq!(enacted(&mut world, &data, command).err(), Some(not));
    assert_eq!(state(&world, &data, "gun_1"), "armed");
}

/// The spell reaches a needle nested in a post as it reaches a snare.
#[test]
fn a_listed_spell_makes_a_nested_needle_safe() {
    let data = hooked();
    let mut world = on(&data, 3, "hooked:map:pit", (5, 0), false);
    assert_eq!(
        aims(&mut world, &data, UNBIND),
        [("sting".to_owned(), None)]
    );
    let command = cast(&mut world, &data, UNBIND, "sting");
    let told = enacted(&mut world, &data, command).expect("the cast");
    assert!(says(&told, "sting", "hooked:text:needle.out"));
    assert_eq!(state(&world, &data, "sting"), "safe");
    // Mage Hand is on the needle's list: cast at it, the hand makes it safe with no roll, and
    // the listing is offered once, not twice.
    let mut world = on(&data, 3, "hooked:map:pit", (5, 0), false);
    let rows = aims(&mut world, &data, MAGE_HAND);
    assert_eq!(rows.iter().filter(|(id, _)| id == "sting").count(), 1);
    let command = cast(&mut world, &data, MAGE_HAND, "sting");
    let told = enacted(&mut world, &data, command).expect("the cast");
    assert!(!rolled(&told), "a listed spell rolls nothing");
    assert_eq!(state(&world, &data, "sting"), "safe");
    // Its post taken away, a needle is no target.
    let mut world = on(&data, 3, "hooked:map:pit", (5, 0), false);
    let here = world.position.map;
    let post = world.maps.entry(here).or_default();
    post.objects.entry("trapped".into()).or_default().removed = true;
    assert_eq!(aims(&mut world, &data, UNBIND), []);
}

/// Mage Hand works the ordinary disarm at a distance: the tool carried, the best hand's
/// roll. A slip by five springs the trap with nobody at it: what it aims at whoever leads
/// hits nobody, what it throws at everyone still lands.
#[test]
fn a_hand_at_a_distance_disarms_by_the_roll_and_is_at_nobody_s_risk() {
    let data = hooked();
    let (mut safe, mut bitten) = (0, 0);
    for seed in 1..=60 {
        // Two cells from the easy snare's neighbour: the plain snare is the one in reach.
        let mut world = row(&data, seed, 5, true);
        let deft = world.party.members[1].id;
        assert!(aims(&mut world, &data, MAGE_HAND).contains(&("snare_1".to_owned(), None)));
        let command = cast(&mut world, &data, MAGE_HAND, "snare_1");
        let told = enacted(&mut world, &data, command).expect("the hand");
        let (who, total, dc, _) = tried(&told).expect("a roll");
        assert_eq!((who, dc), (deft, 12));
        if total >= 12 {
            safe += 1;
            assert_eq!(state(&world, &data, "snare_1"), "safe");
        } else if total <= 7 {
            bitten += 1;
            assert_eq!(fired(&told), ["bite"], "seed {seed}");
            assert_eq!(damage(&told), [], "nobody is at the snare");
            assert_eq!(hp(&world), [50, 50, 50]);
        }
    }
    assert!(safe > 0 && bitten > 0, "{safe} safe, {bitten} bitten");
    // No tools: the hand is refused as a hand of flesh is.
    let mut world = row(&data, 1, 5, false);
    let command = cast(&mut world, &data, MAGE_HAND, "snare_1");
    let lacks = Rejection::VerbRefused {
        reason: Refusal::Lacks { item: TOOLS.into() },
    };
    assert_eq!(enacted(&mut world, &data, command).err(), Some(lacks));
    // The gun, past anyone: its shot and kick find nobody, its smoke finds everyone.
    let mut world = row(&data, 1, 2, false);
    let command = cast(&mut world, &data, MAGE_HAND, "gun_1");
    let told = enacted(&mut world, &data, command).expect("the hand");
    assert_eq!(fired(&told), ["shot", "kick", "smoke"]);
    assert_eq!(hp(&world), [49, 49, 49]);
}
