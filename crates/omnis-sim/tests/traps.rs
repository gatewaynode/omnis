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
use omnis_sim::objects::{Refusal, state_of};
use omnis_sim::{Command, Event, Rejection, Settings, Told, World, objects_view};

const TOOLS: &str = "base:item:thieves_tools";

/// A party of three in the trapped row at `x`, facing west, each with 50 hit points; the
/// second is the one deft hand, so whoever tries is not whoever leads.
fn row(data: &Data, seed: u64, x: u16, tools: bool) -> World {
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
        map: data.registry.maps.get("hooked:map:traps").expect("the row"),
        level: Level(0),
        x,
        y: 0,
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
