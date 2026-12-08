//! The yard's hooked things (universal hooks, step 5.7): a hidden dart plate at (1, 4), a hook of
//! its kind, on the only way to a second chest at (0, 4) whose lock holds a needle, a trap
//! nested in it. What the owner tries with `just qa`.

use crate::hooks::FORWARD;
use crate::hooks_harm::{damage, saves};
use crate::ledger::enacted;
use crate::objects::{objects, yard};
use omnis_core::{Facing, Level, Position};
use omnis_data::{Ability, DamageType, Data, Verb};
use omnis_sim::omnis_rules::DamageAdjust;
use omnis_sim::{Command, Event, Settings, Told, World};

/// A party of two in the yard at `(x, y)`, each with 20 hit points of 20.
fn stood(data: &Data, seed: u64, x: u16, y: u16, facing: Facing) -> World {
    let mut world = World::new(data, seed, Settings::default()).expect("entry map");
    crate::common::party_of(&mut world, data, 2);
    for member in &mut world.party.members {
        (member.hp, member.hp_max) = (20, 20);
    }
    world.position = Position {
        map: yard(data),
        level: Level(0),
        x,
        y,
        facing,
    };
    world
}

fn act(object: &str, verb: Verb) -> Command {
    Command::Act {
        object: object.into(),
        verb,
        option: 0,
    }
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

/// Walked onto unseen, the plate throws its darts at whoever leads, who saves for half; it is
/// not offered to a hand that has not found it.
#[test]
fn the_hidden_plate_throws_darts_at_whoever_leads() {
    let data = objects();
    let (mut passed, mut failed) = (0, 0);
    for seed in 1..=24 {
        let mut world = stood(&data, seed, 2, 4, Facing::West);
        let first = world.party.members[0].id;
        assert!(!world.known.has_noticed(yard(&data), "plate_1"));
        let mut unfound = world.clone();
        assert!(enacted(&mut unfound, &data, act("plate_1", Verb::Disarm)).is_err());
        let told = enacted(&mut world, &data, FORWARD).expect("the step");
        assert_eq!((world.position.x, world.position.y), (1, 4));
        assert_eq!(fired(&told), ["darts"]);
        assert!(says(&told, "plate_1", "objects:text:plate.darts"));
        let throws = saves(&told);
        assert_eq!(throws.len(), 1, "seed {seed}");
        let (who, ability, dc, pass) = throws[0];
        assert_eq!((who, ability, dc), (first, Ability::Dexterity, 12));
        let hits = damage(&told);
        assert_eq!(hits.len(), 1, "seed {seed}");
        let (hit, kind, raw, amount, adjust) = hits[0];
        assert_eq!(
            (hit, kind, adjust),
            (first, DamageType::Piercing, DamageAdjust::None)
        );
        assert!((2..=8).contains(&raw), "2d4 gave {raw}");
        assert_eq!(amount, if pass { raw / 2 } else { raw }, "seed {seed}");
        assert_eq!(i64::from(world.party.members[0].hp), 20 - amount);
        assert_eq!(world.party.members[1].hp, 20);
        if pass {
            passed += 1;
        } else {
            failed += 1;
        }
    }
    assert!(passed > 0 && failed > 0, "{passed} passed, {failed} failed");
}

/// The party carries thieves' tools.
fn with_tools(world: &mut World, data: &Data) {
    let tools = data.registry.items.get("base:item:thieves_tools");
    world.party.inventory.push((tools.expect("tools"), 1));
}

/// Found, the plate can be wedged with thieves' tools and a sleight of hand; wedged, it lets
/// the party over, and it cannot be wedged twice. Unfound it is not there to work, and with no
/// tools it is refused.
#[test]
fn a_found_plate_is_wedged_and_throws_nothing() {
    let data = objects();
    let disarm = || act("plate_1", Verb::Disarm);
    let mut wedged = 0;
    for seed in 1..=30 {
        let mut world = stood(&data, seed, 2, 4, Facing::West);
        with_tools(&mut world, &data);
        assert!(
            enacted(&mut world.clone(), &data, disarm()).is_err(),
            "unfound"
        );
        world.known.notice(yard(&data), "plate_1");
        let mut bare = world.clone();
        bare.party.inventory.clear();
        assert!(enacted(&mut bare, &data, disarm()).is_err(), "no tools");
        let told = enacted(&mut world, &data, disarm()).expect("a try");
        if !says(&told, "plate_1", "objects:text:plate.disarmed") {
            assert!(
                says(&told, "plate_1", "objects:text:plate.slipped"),
                "seed {seed}"
            );
            continue;
        }
        wedged += 1;
        assert_eq!(fired(&told), [] as [&str; 0]);
        assert!(enacted(&mut world.clone(), &data, disarm()).is_err());
        let told = enacted(&mut world, &data, FORWARD).expect("the step");
        assert_eq!((world.position.x, world.position.y), (1, 4));
        assert_eq!(fired(&told), [] as [&str; 0]);
        assert_eq!(damage(&told), []);
        assert_eq!(world.party.members[0].hp, 20);
    }
    assert!(wedged > 0);
}

/// Whether `told` is a lid that came up.
fn opened(told: &Told, chest: &str) -> bool {
    says(told, chest, "objects:text:chest.opened")
}

/// The second chest's needle springs as the lid comes up, not when the lid holds, and once
/// only; the first chest, of the same kind, has none: the needle is nested in the second.
#[test]
fn the_second_chest_s_needle_springs_once_as_the_lid_comes_up() {
    let data = objects();
    let (mut up, mut held) = (0, 0);
    for seed in 1..=40 {
        let mut world = stood(&data, seed, 1, 4, Facing::West);
        let first = world.party.members[0].id;
        let told = enacted(&mut world, &data, act("chest_2", Verb::Open)).expect("a try");
        if !opened(&told, "chest_2") {
            held += 1;
            assert_eq!(fired(&told), [] as [&str; 0], "seed {seed}");
            assert_eq!(damage(&told), [], "seed {seed}");
            continue;
        }
        up += 1;
        assert_eq!(fired(&told), ["needle"], "seed {seed}");
        assert!(says(&told, "needle_1", "objects:text:chest.needle"));
        let throws = saves(&told);
        assert_eq!(throws.len(), 1);
        let (who, ability, dc, pass) = throws[0];
        assert_eq!((who, ability, dc), (first, Ability::Constitution, 11));
        let hits = damage(&told);
        assert_eq!(hits.len(), 1);
        let (hit, kind, raw, amount, _) = hits[0];
        assert_eq!((hit, kind), (first, DamageType::Poison));
        assert!((1..=4).contains(&raw), "1d4 gave {raw}");
        assert_eq!(amount, if pass { raw / 2 } else { raw });
        // Shut and forced again until the lid comes up: the needle is spent.
        enacted(&mut world, &data, act("chest_2", Verb::Close)).expect("shut");
        let mut again = false;
        for _ in 0..40 {
            let told = enacted(&mut world, &data, act("chest_2", Verb::Open)).expect("a try");
            assert_eq!(fired(&told), [] as [&str; 0], "seed {seed}");
            assert_eq!(damage(&told), [], "seed {seed}");
            if opened(&told, "chest_2") {
                again = true;
                break;
            }
        }
        assert!(again, "seed {seed}: the lid never came up again");
    }
    assert!(up > 0 && held > 0, "{up} opened, {held} held");
    // The first chest opens with no needle.
    let mut plain = 0;
    for seed in 1..=40 {
        let mut world = stood(&data, seed, 4, 3, Facing::East);
        let told = enacted(&mut world, &data, act("chest_1", Verb::Open)).expect("a try");
        if opened(&told, "chest_1") {
            plain += 1;
            assert_eq!(fired(&told), [] as [&str; 0]);
            assert_eq!(damage(&told), []);
        }
    }
    assert!(plain > 0);
}

/// The owner's way, from the yard's start: find and pull the lever, push the gate open, search
/// out the plate beside the rune, wedge it, cross it and force the chest. Every step is a
/// command the game's own controls send.
#[test]
fn the_way_from_the_start_to_the_needle_can_be_walked() {
    use omnis_core::{Direction, Rotation};
    let data = objects();
    let mut world = World::new(&data, 5, Settings::default()).expect("entry map");
    crate::common::party_of(&mut world, &data, 2);
    for member in &mut world.party.members {
        (member.hp, member.hp_max) = (20, 20);
    }
    world.position = Position {
        map: yard(&data),
        level: Level(0),
        x: 0,
        y: 2,
        facing: Facing::East,
    };
    let here = yard(&data);
    let go = |world: &mut World, commands: &[Command]| {
        for command in commands {
            enacted(world, &data, command.clone()).unwrap_or_else(|e| panic!("{command:?}: {e:?}"));
        }
    };
    let (left, right) = (
        Command::Turn(Rotation::Left),
        Command::Turn(Rotation::Right),
    );
    let step = Command::Step(Direction::Forward);
    let search_for = |world: &mut World, thing: &str| {
        for _ in 0..60 {
            if world.known.has_noticed(here, thing) {
                return;
            }
            enacted(world, &data, Command::Search).expect("a search");
        }
        panic!("{thing} was never found");
    };
    go(&mut world, &[left.clone(), step.clone(), step.clone()]);
    search_for(&mut world, "lever_1");
    go(&mut world, &[act("lever_1", Verb::Pull)]);
    go(
        &mut world,
        &[
            left.clone(),
            left.clone(),
            step.clone(),
            step.clone(),
            left.clone(),
            step.clone(),
            step.clone(),
            step.clone(),
            right.clone(),
            act("gate_1", Verb::Push),
            step.clone(),
            step.clone(),
            right.clone(),
            step.clone(),
        ],
    );
    assert_eq!((world.position.x, world.position.y), (2, 4));
    assert_eq!(world.mode.kind(), omnis_sim::world::ModeKind::Explore);
    search_for(&mut world, "plate_1");
    with_tools(&mut world, &data);
    for _ in 0..60 {
        let told = enacted(&mut world, &data, act("plate_1", Verb::Disarm)).expect("a try");
        if says(&told, "plate_1", "objects:text:plate.disarmed") {
            break;
        }
    }
    let hp: Vec<i32> = world.party.members.iter().map(|m| m.hp).collect();
    go(&mut world, std::slice::from_ref(&step));
    assert_eq!((world.position.x, world.position.y), (1, 4));
    let after: Vec<i32> = world.party.members.iter().map(|m| m.hp).collect();
    assert_eq!(after, hp, "the wedged plate threw nothing");
    for _ in 0..60 {
        let told = enacted(&mut world, &data, act("chest_2", Verb::Open)).expect("a try");
        if opened(&told, "chest_2") {
            assert_eq!(fired(&told), ["needle"]);
            assert!(world.party.members[0].hp < 20 || damage(&told)[0].3 == 0);
            return;
        }
    }
    panic!("the lid never came up");
}
