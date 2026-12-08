//! A hook that hurts (universal hooks, step 5.4): a trap's harm is the first hurt the party
//! takes outside a fight. Each member hit saves as the trap says, the damage goes through the
//! member's own defenses, and one taken to no hit points rolls the death saves at once. When
//! nobody is left who can act, the party has fallen.

use crate::hooks::{FORWARD, hooked, pull};
use crate::ledger::{apply, enacted};
use omnis_core::{CharacterId, Facing, Level, Position};
use omnis_data::{Ability, DamageType, Data};
use omnis_sim::event::{ActorRef, CheckKind, CombatOutcome};
use omnis_sim::omnis_rules::{DamageAdjust, DeathSaveResult, condition_id};
use omnis_sim::world::ModeKind;
use omnis_sim::{Act, Command, Event, Settings, Target, Told, World};

/// A party of `members` in the pit at `x`, facing west, each with 20 hit points of 20: six
/// cells, the traps to the west of the post in the last.
fn in_pit(data: &Data, members: usize, x: u16, seed: u64, permadeath: bool) -> World {
    let settings = Settings {
        devtools: true,
        permadeath,
        ..Settings::default()
    };
    let mut world = World::new(data, seed, settings).expect("entry map");
    crate::common::party_of(&mut world, data, members);
    for member in &mut world.party.members {
        (member.hp, member.hp_max) = (20, 20);
    }
    world.position = Position {
        map: data.registry.maps.get("hooked:map:pit").expect("the pit"),
        level: Level(0),
        x,
        y: 0,
        facing: Facing::West,
    };
    world
}

fn id(world: &World, index: usize) -> CharacterId {
    world.party.members[index].id
}

/// The damage told to members: whom, its type, what was rolled, what landed and how adjusted.
pub fn damage(told: &Told) -> Vec<(CharacterId, DamageType, i64, i64, DamageAdjust)> {
    let of = |event: &Event| match event {
        Event::Damage {
            target: ActorRef::Member(member),
            kind,
            raw,
            amount,
            adjust,
            ..
        } => Some((*member, *kind, *raw, *amount, *adjust)),
        _ => None,
    };
    told.events.iter().filter_map(of).collect()
}

/// The hit points lost that were raised as deeds: whom, how many, how many are left.
fn hurt(told: &Told) -> Vec<(CharacterId, i32, i32)> {
    let of = |deed: &omnis_sim::Deed| match deed.act {
        Act::Hurt { member, amount, hp } => Some((member, amount, hp)),
        _ => None,
    };
    told.deeds.iter().filter_map(of).collect()
}

/// The saving throws told: whom, the ability, the difficulty, whether it was passed.
pub fn saves(told: &Told) -> Vec<(CharacterId, Ability, i64, bool)> {
    let of = |event: &Event| match event {
        Event::Check {
            actor: ActorRef::Member(member),
            kind: CheckKind::Save(ability),
            dc,
            success,
            ..
        } => Some((*member, *ability, *dc, *success)),
        _ => None,
    };
    told.events.iter().filter_map(of).collect()
}

fn fell(told: &Told) -> usize {
    let fell = |e: &&Event| matches!(e, Event::PartyFell);
    told.events.iter().filter(fell).count()
}

#[test]
fn darts_hit_whoever_leads_and_the_loss_is_a_deed() {
    let data = hooked();
    let mut world = in_pit(&data, 2, 5, 11, false);
    let (first, second) = (id(&world, 0), id(&world, 1));
    let told = enacted(&mut world, &data, FORWARD).expect("the step");
    let none = DamageAdjust::None;
    assert_eq!(damage(&told), [(first, DamageType::Piercing, 4, 4, none)]);
    assert_eq!(hurt(&told), [(first, 4, 16)]);
    assert_eq!(saves(&told), []);
    assert_eq!(world.party.members[0].hp, 16);
    assert_eq!(world.party.members[1].hp, 20);
    assert_eq!(fell(&told), 0);
    // The harm follows the hook's own telling, and its deed the hook's.
    let fired = told
        .events
        .iter()
        .position(|e| matches!(e, Event::HookFired { object: Some(object), hook, .. } if object == "darts" && hook == "darts"));
    let hit = told
        .events
        .iter()
        .position(|e| matches!(e, Event::Damage { .. }));
    assert!(fired.expect("fired") < hit.expect("hit"));

    // The loss is a member's deed, heard where a member's deeds are.
    let lost = Act::Hurt {
        member: first,
        amount: 4,
        hp: 16,
    };
    assert_eq!(
        omnis_sim::bus::topic_of(&lost, world.position.map),
        omnis_sim::bus::Topic::Member(first)
    );

    // With the leader down, the next who can act leads.
    let mut world = in_pit(&data, 2, 5, 11, false);
    world.party.members[0].hp = 0;
    let told = enacted(&mut world, &data, FORWARD).expect("the step");
    assert_eq!(hurt(&told), [(second, 4, 16)]);
    assert_eq!(world.party.members[0].hp, 0);
}

#[test]
fn gas_is_saved_against_by_each_and_a_dwarf_withstands_half() {
    let data = hooked();
    let mut world = in_pit(&data, 3, 4, 11, false);
    let dwarf = data.registry.races.get("base:race:dwarf").expect("dwarf");
    world.party.members[1].race = dwarf;
    let ids = [id(&world, 0), id(&world, 1), id(&world, 2)];
    let told = enacted(&mut world, &data, FORWARD).expect("the step");
    let con = Ability::Constitution;
    assert_eq!(
        saves(&told),
        [
            (ids[0], con, 30, false),
            (ids[1], con, 30, false),
            (ids[2], con, 30, false)
        ]
    );
    let poison = DamageType::Poison;
    assert_eq!(
        damage(&told),
        [
            (ids[0], poison, 6, 6, DamageAdjust::None),
            (ids[1], poison, 6, 3, DamageAdjust::Resisted),
            (ids[2], poison, 6, 6, DamageAdjust::None),
        ]
    );
    assert_eq!(
        hurt(&told),
        [(ids[0], 6, 14), (ids[1], 3, 17), (ids[2], 6, 14)]
    );
    // Each one's save is told before the damage it is for.
    let order: Vec<u8> = told
        .events
        .iter()
        .filter_map(|e| match e {
            Event::Check { .. } => Some(0),
            Event::Damage { .. } => Some(1),
            _ => None,
        })
        .collect();
    assert_eq!(order, [0, 1, 0, 1, 0, 1]);
    // The dice of the saves moved the `object` stream, and it was kept.
    assert!(
        world
            .rngs
            .keys()
            .any(|name| format!("{name:?}").contains("object"))
    );
}

#[test]
fn the_dead_are_not_hit_and_a_party_already_down_does_not_fall_again() {
    let data = hooked();
    let dead = condition_id(&data, "dead").unwrap();
    let mut world = in_pit(&data, 2, 4, 11, false);
    world.party.members[0].hp = 0;
    world.party.members[0].conditions.push(dead);
    let second = id(&world, 1);
    let told = enacted(&mut world, &data, FORWARD).expect("the step");
    // The second of the six is a dwarf, who withstands half of the poison.
    assert_eq!(hurt(&told), [(second, 3, 17)]);
    assert_eq!(damage(&told).len(), 1);

    // One lying stable is wounded where they lie, and rolls again at once; nobody stood, so
    // nobody fell.
    let mut world = in_pit(&data, 1, 4, 11, false);
    world.party.members[0].hp = 0;
    world.party.members[0].death_saves.stable = true;
    let told = enacted(&mut world, &data, FORWARD).expect("the step");
    assert_eq!(hurt(&told), [(id(&world, 0), 6, 0)]);
    assert!(
        told.events
            .iter()
            .any(|e| matches!(e, Event::Wounded { .. }))
    );
    assert!(
        told.events
            .iter()
            .any(|e| matches!(e, Event::DeathSave { .. }))
    );
    assert_eq!(fell(&told), 0);
}

#[test]
fn a_rule_that_fails_in_a_trap_rejects_the_command_whole() {
    let mut data = hooked();
    data.rules.set_slot("spell.save_damage", "true").unwrap();
    // An after-hook's harm (the darts) and a during-hook's (the needle).
    for command in [FORWARD, pull("trapped")] {
        let mut world = in_pit(&data, 2, 5, 11, false);
        let was = world.clone();
        let refused = apply(&mut world, &data, command);
        assert!(
            matches!(refused, Err(omnis_sim::Rejection::Rule(_))),
            "{refused:?}"
        );
        assert_eq!(world, was);
    }
}

#[test]
fn a_passed_save_halves_or_spares_as_the_trap_says() {
    let data = hooked();
    let mut world = in_pit(&data, 2, 3, 11, false);
    for member in &mut world.party.members {
        member.scores[Ability::Dexterity.index()] = 30;
    }
    let ids = [id(&world, 0), id(&world, 1)];
    let dex = Ability::Dexterity;
    // The flash: half for one who ducks.
    let told = enacted(&mut world, &data, FORWARD).expect("onto the flash");
    assert_eq!(
        saves(&told),
        [(ids[0], dex, 1, true), (ids[1], dex, 1, true)]
    );
    assert_eq!(hurt(&told), [(ids[0], 3, 17), (ids[1], 3, 17)]);
    // The puff: nothing for one who ducks, and nothing lost is no deed.
    let told = enacted(&mut world, &data, FORWARD).expect("onto the puff");
    assert_eq!(
        saves(&told),
        [(ids[0], dex, 1, true), (ids[1], dex, 1, true)]
    );
    let amounts: Vec<i64> = damage(&told).iter().map(|d| d.3).collect();
    assert_eq!(amounts, [0, 0]);
    assert_eq!(hurt(&told), []);
    assert_eq!(world.party.members[0].hp, 17);
}

#[test]
fn a_thing_s_hook_harms_as_the_thing_is_worked() {
    let data = hooked();
    let mut world = in_pit(&data, 2, 5, 11, false);
    let first = id(&world, 0);
    let told = enacted(&mut world, &data, pull("trapped")).expect("the pull");
    let none = DamageAdjust::None;
    assert_eq!(damage(&told), [(first, DamageType::Poison, 2, 2, none)]);
    assert_eq!(hurt(&told), [(first, 2, 18)]);
    let said = |e: &Event| matches!(e, Event::ObjectMessage { object, key } if object == "sting" && key == "hooked:text:needle");
    assert!(told.events.iter().any(said));
}

/// How a member lying at no hit points ended: got up, lies stable, or died.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum End {
    Up,
    Stable,
    Dead,
}

#[test]
fn one_felled_by_a_trap_rolls_the_death_saves_at_once() {
    let data = hooked();
    let dead = condition_id(&data, "dead").unwrap();
    let unconscious = condition_id(&data, "unconscious").unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..60 {
        let mut world = in_pit(&data, 1, 5, seed, false);
        world.party.members[0].hp = 3;
        let told = enacted(&mut world, &data, FORWARD).expect("the step");
        let member = &world.party.members[0];
        assert_eq!(hurt(&told), [(member.id, 4, 0)], "seed {seed}");
        assert!(told.events.iter().any(|e| matches!(e, Event::Down { .. })));
        let rolls: Vec<DeathSaveResult> = told
            .events
            .iter()
            .filter_map(|e| match e {
                Event::DeathSave { result, .. } => Some(*result),
                _ => None,
            })
            .collect();
        assert!((1..=5).contains(&rolls.len()), "seed {seed}: {rolls:?}");
        let end = match rolls.last().expect("a roll") {
            DeathSaveResult::Revived => End::Up,
            DeathSaveResult::Stable => End::Stable,
            DeathSaveResult::Died => End::Dead,
            other => panic!("seed {seed}: the saves stopped at {other:?}"),
        };
        // Only the last roll settles it.
        let settled = |r: &&DeathSaveResult| {
            matches!(
                r,
                DeathSaveResult::Revived | DeathSaveResult::Stable | DeathSaveResult::Died
            )
        };
        assert_eq!(rolls.iter().filter(settled).count(), 1, "seed {seed}");
        match end {
            End::Up => {
                assert_eq!(member.hp, 1);
                assert!(!member.conditions.contains(&unconscious));
            }
            End::Stable => {
                assert_eq!(member.hp, 0);
                assert!(member.death_saves.stable);
                assert!(member.conditions.contains(&unconscious));
                assert!(!member.conditions.contains(&dead));
            }
            End::Dead => {
                assert_eq!(member.hp, 0);
                assert!(member.conditions.contains(&dead));
            }
        }
        // The party of one has fallen unless it got up; no fight was on.
        assert_eq!(fell(&told), usize::from(end != End::Up), "seed {seed}");
        assert_eq!(world.mode.kind(), ModeKind::Explore);
        seen.insert(end);
    }
    assert!(seen.contains(&End::Stable) && seen.contains(&End::Dead));
}

#[test]
fn damage_past_the_maximum_kills_outright_and_the_dead_leave_under_permadeath() {
    let data = hooked();
    let dead = condition_id(&data, "dead").unwrap();
    for permadeath in [false, true] {
        let mut world = in_pit(&data, 2, 5, 11, permadeath);
        let (first, second) = (id(&world, 0), id(&world, 1));
        (world.party.members[0].hp, world.party.members[0].hp_max) = (1, 3);
        let kit = world.party.members[0].equipment.clone();
        let told = enacted(&mut world, &data, FORWARD).expect("the step");
        // One hit point of four, and the three left over are the maximum: no death save.
        assert_eq!(hurt(&told), [(first, 4, 0)]);
        let rolled = |e: &Event| matches!(e, Event::DeathSave { .. } | Event::Down { .. });
        assert!(!told.events.iter().any(rolled));
        let died = |e: &Event| matches!(e, Event::Death { target: ActorRef::Member(m), .. } if *m == first);
        assert!(told.events.iter().any(died));
        // One still stands.
        assert_eq!(fell(&told), 0);
        let left = |d: &omnis_sim::Deed| matches!(d.act, Act::Left { member } if member == first);
        assert_eq!(told.deeds.iter().any(left), permadeath);
        if permadeath {
            assert_eq!(world.party.members.len(), 1);
            assert_eq!(world.party.members[0].id, second);
            for (item, count) in kit {
                let held = world.party.inventory.iter().find(|(i, _)| *i == item);
                assert!(held.is_some_and(|(_, c)| *c >= count));
            }
        } else {
            assert_eq!(world.party.members.len(), 2);
            assert!(world.party.members[0].conditions.contains(&dead));
        }
    }
}

#[test]
fn a_trap_s_damage_tries_a_caster_s_concentration() {
    let data = hooked();
    let mut world = in_pit(&data, 2, 4, 11, false);
    let cleric = id(&world, 1);
    let bless = Command::Cast {
        caster: cleric,
        spell: "base:spell:bless".into(),
        target: Target::Member(cleric),
    };
    apply(&mut world, &data, bless).expect("bless");
    let told = enacted(&mut world, &data, FORWARD).expect("onto the gas");
    let con = Ability::Constitution;
    // The gas's own save, then the save to hold the spell: ten, for six points of damage.
    let of_cleric: Vec<(Ability, i64)> = saves(&told)
        .into_iter()
        .filter(|s| s.0 == cleric)
        .map(|s| (s.1, s.2))
        .collect();
    assert_eq!(of_cleric, [(con, 30), (con, 10)]);
}

#[test]
fn a_fall_that_fells_everyone_ends_the_meeting_or_the_fight_it_fell_into() {
    // With the rules' surprise on, a party that does not notice the rats is fighting as it falls.
    let mut data = hooked();
    data.rules.insert_value("surprise", 1);
    let (mut met, mut fought) = (0, 0);
    for seed in 0..40 {
        let mut world = in_pit(&data, 2, 1, seed, false);
        let told = enacted(&mut world, &data, FORWARD).expect("the step");
        assert!(
            told.events
                .iter()
                .any(|e| matches!(e, Event::EncounterStarted { .. })),
            "seed {seed}"
        );
        assert_eq!(fell(&told), 1, "seed {seed}");
        assert_eq!(world.mode.kind(), ModeKind::Explore, "seed {seed}");
        let began = |e: &Event| matches!(e, Event::CombatStarted { .. });
        let lost = |e: &&Event| {
            matches!(
                e,
                Event::CombatEnded {
                    outcome: CombatOutcome::Defeat,
                    ..
                }
            )
        };
        if told.events.iter().any(began) {
            // The rats had the party by surprise: the fight is lost, and told so once.
            assert_eq!(told.events.iter().filter(lost).count(), 1, "seed {seed}");
            fought += 1;
        } else {
            assert_eq!(told.events.iter().filter(lost).count(), 0, "seed {seed}");
            met += 1;
        }
    }
    assert!(met > 0 && fought > 0, "met {met}, fought {fought}");
}
