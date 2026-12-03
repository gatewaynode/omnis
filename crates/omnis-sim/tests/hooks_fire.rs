//! Hooks that answer a deed done (universal hooks, step 5.3): a during-hook and an after-hook
//! of a thing or a bare cell do their effects once the deed is done, the during-hooks first.
//! What they do is told and raised as the party's own doing is, and what they reach for in
//! their map is asked as the party's own hand would be.

use crate::hooks::{FORWARD, PRESSED, hooked, in_row, press, pull, refused, row};
use crate::ledger::enacted;
use omnis_core::{Facing, Level, Rotation};
use omnis_data::{Ability, Data, HookEffect, HookOn, Phase, Raise, Requirement, Verb};
use omnis_sim::bus::{Subscriber, Topic};
use omnis_sim::hooks::{HookOwner, HookRef};
use omnis_sim::{Act, Bearer, Command, Event, Rejection, Thing, Told, World};

/// The events of a command that tell of things and hooks, each in a few words.
fn story(told: &Told) -> Vec<String> {
    let of = |object: &Option<String>| object.clone().unwrap_or_else(|| "-".into());
    let short = |why: &Rejection| match why {
        Rejection::Hook { object, hook, .. } => format!("{}/{hook}", of(object)),
        other => format!("{other:?}"),
    };
    told.events
        .iter()
        .filter_map(|event| {
            Some(match event {
                Event::ObjectUsed {
                    object, success, ..
                } => format!("used {object} {success}"),
                Event::ObjectState { object, state } => format!("{object} {state}"),
                Event::ObjectMessage { object, key } => format!("{object} says {key}"),
                Event::HookFired { object, hook, .. } => format!("fired {}/{hook}", of(object)),
                Event::HookMessage { hook, key, .. } => format!("{hook} says {key}"),
                Event::HookRefused {
                    object, hook, why, ..
                } => {
                    format!("refused {}/{hook} by {}", of(object), short(why))
                }
                Event::Door { x, open, .. } => format!("door {x} open {open}"),
                Event::GoldFound { amount } => format!("gold {amount}"),
                Event::FlagChanged { from, to, .. } => format!("flag {from} to {to}"),
                Event::SignalsDropped { count } => format!("dropped {count}"),
                _ => return None,
            })
        })
        .collect()
}

fn act(object: &str, verb: Verb) -> Command {
    Command::Act {
        object: object.into(),
        verb,
        option: 0,
    }
}

fn state(world: &World, data: &Data, id: &str) -> String {
    let map = row(data);
    let placed = data.maps[&map].objects.iter().find(|p| p.id == id);
    omnis_sim::objects::state_of(world, map, placed.expect("placed")).to_owned()
}

fn door_open(world: &World, data: &Data) -> bool {
    let state = world.maps.get(&row(data));
    state.is_some_and(|s| s.door_open(Level(0), 0, 0, Facing::East))
}

#[test]
fn a_lever_s_hooks_answer_its_pull_the_during_hook_first_and_reach_across_the_map() {
    let data = hooked();
    let map = row(&data);
    let mut world = in_row(&data, 1, 3, Facing::West);
    let gold = world.party.gold;

    // Who hears the pull: the lever's own hooks, its kind's, then the region's saved listener.
    let lever = Thing::of(map, "lever");
    let at = data.maps[&map].objects.iter().position(|p| p.id == "lever");
    let at = u16::try_from(at.expect("placed")).unwrap();
    let hook = |owner, index| Subscriber::Hook(HookRef { map, owner, index });
    assert_eq!(
        omnis_sim::raise::hearers(&world, &data, map, Topic::Thing(lever.clone())),
        [
            hook(HookOwner::Thing(at), 0),
            hook(HookOwner::Thing(at), 1),
            hook(HookOwner::Thing(at), 2),
            hook(HookOwner::Thing(at), 3),
            hook(HookOwner::Kind(at), 0),
            Subscriber::Reconcile,
        ]
    );

    let told = enacted(&mut world, &data, pull("lever")).expect("the pull");
    assert_eq!(
        story(&told),
        [
            "used lever true",
            "lever down",
            // The kind's during-hook answers before the lever's own after-hooks, though the
            // lever is the nearer.
            "fired lever/creak",
            "lever says hooked:text:creak",
            "fired lever/opens",
            "door 0 open true",
            "fired lever/pulls",
            "used other true",
            "other down",
            "post down",
            "fired lever/prize",
            "gold 5",
        ]
    );
    assert!(door_open(&world, &data));
    assert_eq!(state(&world, &data, "other"), "down");
    assert_eq!(state(&world, &data, "post"), "down");
    assert_eq!(world.party.gold, gold + 5);

    // Each answer is a deed, before the deeds of what it did.
    let hooked: Vec<(usize, &str)> = told
        .deeds
        .iter()
        .enumerate()
        .filter_map(|(i, d)| match &d.act {
            Act::Hooked { bearer, hook } => {
                assert_eq!(*bearer, Bearer::Thing(lever.clone()));
                Some((i, hook.as_str()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        hooked,
        [(2, "creak"), (3, "opens"), (5, "pulls"), (9, "prize")]
    );
    assert!(matches!(told.deeds[4].act, Act::Door { open: true, .. }));
    assert!(matches!(told.deeds[10].act, Act::Gold { by: 5 }));

    // The prize is given once, and the save keeps that with the lever.
    let saved = &world.maps[&map].objects["lever"];
    assert_eq!(saved.hooked.iter().collect::<Vec<_>>(), ["prize"]);
    let told = enacted(&mut world, &data, act("lever", Verb::Push)).expect("back up");
    // Pushed back, the lever stands both posts up again (`rights`), so the row is no dead end.
    assert_eq!(
        story(&told),
        [
            "used lever true",
            "lever up",
            "fired lever/rights",
            "other up",
            "post up"
        ]
    );
    // Both posts felled again by other means, the lever still up.
    for post in ["other", "post"] {
        let things = &mut world.maps.get_mut(&map).expect("the row").objects;
        things.entry(post.into()).or_default().state = Some("down".into());
    }
    let told = enacted(&mut world, &data, pull("lever")).expect("the second pull");
    assert_eq!(
        story(&told),
        [
            "used lever true",
            "lever down",
            "fired lever/creak",
            "lever says hooked:text:creak",
            // The door stands open and the post lies down: nothing to do and nothing told.
            "fired lever/opens",
            // The other post will not be pulled twice: its kind's hook refuses the lever's
            // reach as it would the party's hand.
            "fired lever/pulls",
            "refused lever/pulls by other/stuck",
        ]
    );
    assert_eq!(world.party.gold, gold + 5);
}

#[test]
fn a_hook_s_reach_for_a_door_is_asked_and_a_refusal_leaves_the_door_as_it_was() {
    let data = hooked();
    let mut world = in_row(&data, 1, 3, Facing::West);
    press(&mut world, &data, 2);
    let told = enacted(&mut world, &data, pull("lever")).expect("the pull");
    let told = story(&told);
    assert_eq!(
        told[4..6],
        ["fired lever/opens", "refused lever/opens by -/barred"]
    );
    assert!(!told.iter().any(|line| line.starts_with("door")));
    assert!(!door_open(&world, &data));
    let why = refused(None, "barred", "hooked:text:barred");
    assert!(matches!(&why, Rejection::Hook { key, .. } if key == "hooked:text:barred"));
}

#[test]
fn a_hook_reaches_for_nothing_that_is_gone_broken_or_no_door() {
    let mut data = hooked();
    let map = row(&data);
    // The lever's first hook now shuts the door, which lies broken, and opens one that is not
    // there; the post its second hook pulls has been taken away.
    let placed = &mut data.maps.get_mut(&map).unwrap().objects;
    let lever = placed.iter_mut().find(|p| p.id == "lever").unwrap();
    let door = |x, open| {
        HookEffect::Raise(Raise::Door {
            level: Level(0),
            x,
            y: 0,
            facing: Facing::East,
            open,
        })
    };
    lever.hooks[0].then = vec![door(0, false), door(2, true)];
    let mut world = in_row(&data, 1, 3, Facing::West);
    let state = world.map_state(map);
    let broken = omnis_sim::world::DoorWear {
        broken: true,
        ..Default::default()
    };
    state
        .worn_doors
        .insert((Level(0), 0, 0, Facing::East), broken);
    state.objects.entry("other".into()).or_default().removed = true;
    let told = enacted(&mut world, &data, pull("lever")).expect("the pull");
    assert_eq!(
        story(&told),
        [
            "used lever true",
            "lever down",
            "fired lever/creak",
            "lever says hooked:text:creak",
            "fired lever/opens",
            "fired lever/pulls",
            "post down",
            "fired lever/prize",
            "gold 5",
        ]
    );
}

#[test]
fn a_failed_try_is_answered_by_no_hook() {
    let mut data = hooked();
    let kind = data.registry.objects.get("hooked:object:lever").unwrap();
    let pull_it = &mut data.objects.get_mut(&kind).unwrap().interactions[0];
    pull_it.requires.push(Requirement::Ability {
        ability: Ability::Strength,
        dc: 99,
    });
    let mut world = in_row(&data, 1, 3, Facing::West);
    let told = enacted(&mut world, &data, pull("lever")).expect("a try");
    assert_eq!(story(&told), ["used lever false"]);
    assert!(!world.maps.contains_key(&row(&data)), "nothing is spent");
}

#[test]
fn a_cell_s_hook_answers_the_party_entering_once_and_the_journal_keeps_it() {
    let data = hooked();
    let map = row(&data);
    let mut world = in_row(&data, 1, 2, Facing::West);
    let start = world.clone();
    let told = enacted(&mut world, &data, FORWARD).expect("onto the plate");
    assert_eq!(
        story(&told),
        [
            "fired -/plate",
            "flag 0 to 1",
            "plate says hooked:text:click"
        ]
    );
    let plate = Bearer::Cell {
        map,
        level: Level(0),
        x: 1,
        y: 0,
    };
    let fired = |d: &omnis_sim::Deed| matches!(&d.act, Act::Hooked { bearer, hook } if *bearer == plate && hook == "plate");
    assert_eq!(told.deeds.iter().filter(|d| fired(d)).count(), 1);
    assert_eq!(
        world.maps[&map].hooked.iter().collect::<Vec<_>>(),
        ["plate"]
    );

    // Back over the plate: it has clicked, and does not again.
    press(&mut world, &data, 0);
    enacted(&mut world, &data, Command::Turn(Rotation::Around)).expect("a turn");
    enacted(&mut world, &data, Command::Door).expect("the door");
    let told = enacted(&mut world, &data, FORWARD).expect("over the plate");
    assert_eq!((world.position.x, story(&told)), (0, vec![]));
    let pressed = data.registry.flags.get(PRESSED).expect("the flag");
    assert_eq!(world.flags.get(&pressed).copied().unwrap_or(0), 0);

    // A load lays the journal over the base: the plate is spent there too.
    let mut loaded = start;
    for entry in world.journal.entries() {
        omnis_sim::journal::apply_changes(&mut loaded, &entry.changes);
    }
    assert_eq!(loaded.maps, world.maps);
    // A map whose hooks have not answered saves no word of them.
    let text = |world: &World| omnis_data::ron_io::to_compact(&world.maps[&map]).expect("writes");
    assert!(text(&world).contains("hooked"));
    let mut plain = in_row(&data, 3, 0, Facing::East);
    enacted(&mut plain, &data, Command::Door).expect("the door");
    assert!(!text(&plain).contains("hooked"));
}

/// The row with `count` hooks on its first cell that answer the door there by shutting and
/// opening it in turn: each sets the next off, without end.
fn quarrel(count: usize) -> Data {
    let mut data = hooked();
    let map = row(&data);
    let hooks = (0..count).map(|i| omnis_data::Hook {
        id: format!("q{i}"),
        on: HookOn::Door,
        phase: Phase::After,
        when_state: None,
        requires: Vec::new(),
        then: vec![HookEffect::Raise(Raise::Door {
            level: Level(0),
            x: 0,
            y: 0,
            facing: Facing::East,
            open: i % 2 == 1,
        })],
        once: false,
    });
    let cells = &mut data.maps.get_mut(&map).unwrap().hooks;
    cells.insert((Level(0), 0, 0), hooks.collect());
    data
}

#[test]
fn hooks_that_set_each_other_off_end_at_the_bus_s_depth_and_count() {
    // Two hooks: each door deed heard makes four (two answers, two doors). The deeds five deep
    // are done and not heard: 4 * 2^4.
    let data = quarrel(2);
    let mut world = in_row(&data, 1, 0, Facing::East);
    let told = enacted(&mut world, &data, Command::Door).expect("it ends");
    assert_eq!(story(&told).last().map(String::as_str), Some("dropped 64"));
    let doors = |told: &Told| {
        let door = |d: &&omnis_sim::Deed| matches!(d.act, Act::Door { .. });
        told.deeds.iter().filter(door).count()
    };
    assert_eq!(doors(&told), 1 + 2 + 4 + 8 + 16 + 32);

    // Four hooks: eight deeds for each door deed heard. Sixty-four of the hooks' deeds are
    // heard (8 + 32 + 24 of the 128 three deep); the rest are not.
    let data = quarrel(4);
    let mut world = in_row(&data, 1, 0, Facing::East);
    let told = enacted(&mut world, &data, Command::Door).expect("it ends");
    assert_eq!(story(&told).last().map(String::as_str), Some("dropped 200"));
    // The door moved for every deed heard: three deep 64 times, and 4 for each of the 12
    // door deeds heard there.
    assert_eq!(doors(&told), 1 + 4 + 16 + 64 + 12 * 4);
}
