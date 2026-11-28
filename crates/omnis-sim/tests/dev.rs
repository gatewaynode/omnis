//! Dev commands: the devtools gate, each explore-mode edit and its rejections, the echo event,
//! and that a dev world says so in its save and its replays.

use crate::common;
use crate::ledger::apply;

use common::{data, party_of, world};
use omnis_core::{CharacterId, Direction, Facing, Position, StreamName};
use omnis_data::Ability;
use omnis_sim::items::count_of;
use omnis_sim::omnis_rules::{DeathSaves, armor_class, spell_point_pool};
use omnis_sim::world::layer;
use omnis_sim::{
    Command, DevCommand, EncounterChoice, Event, Mode, Rejection, Settings, World, query, replay,
};

/// A new devtools world. A party made on it by `party_of` takes the ids 0, 1, … in slot
/// order, and nothing here reorders it, so the edits name members by those ids.
fn dev_world(data: &omnis_data::Data) -> World {
    let settings = Settings {
        devtools: true,
        ..Settings::default()
    };
    common::new_world(data, 0x0123_4567_89ab_cdef, settings)
}

fn every_edit() -> Vec<DevCommand> {
    vec![
        DevCommand::GiveItem {
            member: Some(CharacterId(0)),
            item: "base:item:spyglass".into(),
            count: 1,
        },
        DevCommand::SetHp {
            member: CharacterId(0),
            hp: 1,
        },
        DevCommand::SetSpellPoints {
            member: CharacterId(0),
            points: 1,
        },
        DevCommand::SetGold { gold: 5 },
        DevCommand::SetFood { food: 5 },
        DevCommand::SetXp {
            member: CharacterId(0),
            xp: 5,
        },
        DevCommand::SetScore {
            member: CharacterId(0),
            ability: Ability::Strength,
            score: 5,
        },
        DevCommand::SetCondition {
            member: CharacterId(0),
            condition: "base:condition:poisoned".into(),
            applied: true,
        },
        DevCommand::SetFlag {
            flag: "test:flag:x".into(),
            value: 1,
        },
        DevCommand::Teleport {
            map: "test:map:dungeon".into(),
            level: omnis_core::Level::GROUND,
            x: 3,
            y: 8,
            facing: Facing::South,
        },
        DevCommand::Fold,
        DevCommand::Pass { minutes: 5 },
    ]
}

#[test]
fn dev_commands_need_the_devtools_setting() {
    let data = data();
    let mut world = world(&data);
    party_of(&mut world, &data, 1);
    let before = world.clone();
    for edit in every_edit() {
        assert_eq!(
            apply(&mut world, &data, Command::Dev(edit.clone())),
            Err(Rejection::DevOnly),
            "{edit:?}"
        );
    }
    assert_eq!(
        world, before,
        "a refused edit changes nothing, not even the turn"
    );
    assert_eq!(Command::Dev(every_edit().remove(0)).word(), "dev");
    assert_eq!(
        Rejection::DevOnly.to_string(),
        "dev commands need a devtools world"
    );
}

#[test]
fn items_go_to_a_member_or_the_stores() {
    let data = data();
    let mut world = dev_world(&data);
    party_of(&mut world, &data, 2);
    let glass = data.registry.items.get("base:item:spyglass").unwrap();
    let give = |member, item: &str, count| {
        Command::Dev(DevCommand::GiveItem {
            member,
            item: item.into(),
            count,
        })
    };
    let turn = world.turn;
    let events = apply(
        &mut world,
        &data,
        give(Some(CharacterId(1)), "base:item:spyglass", 2),
    )
    .unwrap();
    assert!(matches!(
        &events[0],
        Event::Dev {
            command: DevCommand::GiveItem { count: 2, .. }
        }
    ));
    assert_eq!(count_of(&world.party.members[1].equipment, glass), 2);
    apply(
        &mut world,
        &data,
        give(Some(CharacterId(1)), "base:item:spyglass", 1),
    )
    .unwrap();
    assert_eq!(
        count_of(&world.party.members[1].equipment, glass),
        3,
        "counts merge"
    );
    apply(&mut world, &data, give(None, "base:item:gem", 4)).unwrap();
    let gem = data.registry.items.get("base:item:gem").unwrap();
    assert_eq!(world.party.inventory, [(gem, 4)]);
    assert_eq!(world.turn, turn + 3, "every accepted edit is a turn");
    let before = world.clone();
    assert_eq!(
        apply(
            &mut world,
            &data,
            give(Some(CharacterId(0)), "base:item:spyglass", 0)
        ),
        Err(Rejection::OutOfRange)
    );
    assert_eq!(
        apply(
            &mut world,
            &data,
            give(Some(CharacterId(0)), "base:item:nope", 1)
        ),
        Err(Rejection::UnknownId {
            id: "base:item:nope".into()
        })
    );
    assert_eq!(
        apply(
            &mut world,
            &data,
            give(Some(CharacterId(9)), "base:item:gem", 1)
        ),
        Err(Rejection::NoSuchMember {
            member: CharacterId(9)
        })
    );
    assert_eq!(world, before);
}

#[test]
fn hit_points_pass_the_maximum_and_move_a_member_down_and_back_up() {
    let data = data();
    let mut world = dev_world(&data);
    party_of(&mut world, &data, 1);
    let condition = |name: &str| {
        data.registry
            .conditions
            .get(&format!("base:condition:{name}"))
            .unwrap()
    };
    let set = |world: &mut World, hp| {
        apply(
            world,
            &data,
            Command::Dev(DevCommand::SetHp {
                member: CharacterId(0),
                hp,
            }),
        )
        .unwrap()
    };
    let max = world.party.members[0].hp_max;
    set(&mut world, 999);
    assert_eq!(world.party.members[0].hp, 999, "no cap at the maximum");
    assert_eq!(world.party.members[0].hp_max, max, "the maximum stays");
    // Whatever the saves held, going down starts them afresh.
    world.party.members[0].death_saves.successes = 2;
    let events = set(&mut world, -4);
    let brenna = &world.party.members[0];
    assert_eq!(brenna.hp, 0);
    assert!(brenna.conditions.contains(&condition("unconscious")));
    assert_eq!(brenna.death_saves, DeathSaves::default());
    assert!(events.iter().any(|e| matches!(e, Event::Down { .. })));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Condition { applied: true, .. }))
    );
    world.party.members[0].death_saves.failures = 2;
    apply(
        &mut world,
        &data,
        Command::Dev(DevCommand::SetCondition {
            member: CharacterId(0),
            condition: "base:condition:dead".into(),
            applied: true,
        }),
    )
    .unwrap();
    let events = set(&mut world, 5);
    let brenna = &world.party.members[0];
    assert_eq!(brenna.hp, 5);
    assert!(!brenna.conditions.contains(&condition("unconscious")));
    assert!(
        !brenna.conditions.contains(&condition("dead")),
        "revived for the temple test"
    );
    assert_eq!(brenna.death_saves, DeathSaves::default());
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::Condition { applied: false, .. }))
            .count(),
        2
    );
    set(&mut world, 5);
    assert_eq!(
        world.party.members[0].conditions.len(),
        0,
        "nothing to clear twice"
    );
}

#[test]
fn points_gold_food_experience_and_scores_are_set() {
    let data = data();
    let mut world = dev_world(&data);
    party_of(&mut world, &data, 2);
    let dev = |world: &mut World, edit| apply(world, &data, Command::Dev(edit));
    dev(
        &mut world,
        DevCommand::SetSpellPoints {
            member: CharacterId(1),
            points: 99,
        },
    )
    .unwrap();
    let durin = &world.party.members[1];
    assert_eq!(durin.spell_points, 99, "no cap at the maximum");
    assert_eq!(durin.spell_points_max, 2, "the dwarf cleric's pool stays");
    dev(
        &mut world,
        DevCommand::SetSpellPoints {
            member: CharacterId(1),
            points: 0,
        },
    )
    .unwrap();
    assert_eq!(world.party.members[1].spell_points, 0);
    dev(&mut world, DevCommand::SetGold { gold: 1234 }).unwrap();
    dev(&mut world, DevCommand::SetFood { food: 3 }).unwrap();
    dev(
        &mut world,
        DevCommand::SetXp {
            member: CharacterId(0),
            xp: 350,
        },
    )
    .unwrap();
    assert_eq!((world.party.gold, world.party.food), (1234, 3));
    // Up as well as down, and to nothing: the purse is set, whatever it held.
    dev(&mut world, DevCommand::SetGold { gold: 0 }).unwrap();
    assert_eq!(world.party.gold, 0);
    dev(&mut world, DevCommand::SetGold { gold: u32::MAX }).unwrap();
    assert_eq!(world.party.gold, u32::MAX);
    dev(&mut world, DevCommand::SetGold { gold: 1234 }).unwrap();
    assert_eq!(world.party.gold, 1234);
    assert_eq!(
        (world.party.members[0].xp, world.party.members[0].level),
        (350, 2),
        "experience levels on the spot"
    );
    let ac = armor_class(&world.party.members[0], &data);
    dev(
        &mut world,
        DevCommand::SetScore {
            member: CharacterId(0),
            ability: Ability::Dexterity,
            score: 20,
        },
    )
    .unwrap();
    assert_eq!(
        world.party.members[0].scores[Ability::Dexterity.index()],
        20
    );
    assert_eq!(
        armor_class(&world.party.members[0], &data),
        ac,
        "chain mail caps Dexterity, so the armor class holds"
    );
    for score in [0, 31, 255] {
        dev(
            &mut world,
            DevCommand::SetScore {
                member: CharacterId(0),
                ability: Ability::Strength,
                score,
            },
        )
        .unwrap();
        assert_eq!(
            world.party.members[0].scores[Ability::Strength.index()],
            score,
            "no 1 to 30 limit"
        );
    }
}

#[test]
fn a_score_carries_its_derived_numbers_and_experience_levels_on_the_spot() {
    let data = data();
    let mut world = dev_world(&data);
    party_of(&mut world, &data, 3);
    let dev = |world: &mut World, edit| apply(world, &data, Command::Dev(edit)).unwrap();
    let streams =
        |world: &World| ["party", "combat"].map(|s| world.rngs.get(&StreamName::new(s)).copied());
    let untouched = streams(&world);

    let events = dev(
        &mut world,
        DevCommand::SetXp {
            member: CharacterId(0),
            xp: 300,
        },
    );
    let ups: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::LevelUp { level, cost, .. } => Some((*level, *cost)),
            _ => None,
        })
        .collect();
    assert_eq!(ups, [(2, 0)], "one free level");
    assert_eq!(world.party.members[0].level, 2);
    let events = dev(
        &mut world,
        DevCommand::SetXp {
            member: CharacterId(1),
            xp: 900,
        },
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::LevelUp { .. }))
            .count(),
        2,
        "a level at a time, as a trainer grants them"
    );
    assert_eq!(world.party.members[1].level, 3);
    dev(
        &mut world,
        DevCommand::SetXp {
            member: CharacterId(1),
            xp: 0,
        },
    );
    assert_eq!(
        (world.party.members[1].xp, world.party.members[1].level),
        (0, 3),
        "lower experience keeps the level"
    );
    assert!(world.rngs.contains_key(&StreamName::new("dev")));
    assert_eq!(streams(&world), untouched, "the dev stream, no other");

    let con = Ability::Constitution.index();
    let brenna = world.party.members[0].clone();
    let raised = brenna.scores[con] + 4;
    dev(
        &mut world,
        DevCommand::SetScore {
            member: CharacterId(0),
            ability: Ability::Constitution,
            score: raised,
        },
    );
    let after = &world.party.members[0];
    assert_eq!(
        (after.hp_max, after.hp),
        (brenna.hp_max + 4, brenna.hp + 4),
        "two more points of modifier at level 2"
    );

    let int = Ability::Intelligence.index();
    let ilvara = world.party.members[2].clone();
    dev(
        &mut world,
        DevCommand::SetScore {
            member: CharacterId(2),
            ability: Ability::Intelligence,
            score: ilvara.scores[int] + 6,
        },
    );
    let after = &world.party.members[2];
    let mut rng = omnis_core::Pcg32::for_stream(1, &StreamName::new("x"));
    let pool = spell_point_pool(after, &data, &mut rng).unwrap();
    assert!(pool > ilvara.spell_points_max, "a wizard's pool grows");
    assert_eq!(after.spell_points_max, pool);
    assert_eq!(
        after.spell_points,
        ilvara.spell_points + (pool - ilvara.spell_points_max)
    );
}

#[test]
fn conditions_and_flags_are_set_by_id() {
    let mut data = data();
    let flag = data.registry.flags.intern("test:flag:rats_cleared");
    let mut world = dev_world(&data);
    party_of(&mut world, &data, 1);
    let poisoned = data
        .registry
        .conditions
        .get("base:condition:poisoned")
        .unwrap();
    let set = |world: &mut World, applied| {
        apply(
            world,
            &data,
            Command::Dev(DevCommand::SetCondition {
                member: CharacterId(0),
                condition: "base:condition:poisoned".into(),
                applied,
            }),
        )
    };
    let events = set(&mut world, true).unwrap();
    assert!(world.party.members[0].conditions.contains(&poisoned));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::Condition { condition, applied: true, .. } if condition == "base:condition:poisoned"
    )));
    let events = set(&mut world, true).unwrap();
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, Event::Condition { .. }))
            .count(),
        0,
        "already on"
    );
    set(&mut world, false).unwrap();
    assert!(!world.party.members[0].conditions.contains(&poisoned));
    assert_eq!(
        apply(
            &mut world,
            &data,
            Command::Dev(DevCommand::SetCondition {
                member: CharacterId(0),
                condition: "base:condition:sleepy".into(),
                applied: true
            })
        ),
        Err(Rejection::UnknownId {
            id: "base:condition:sleepy".into()
        })
    );
    apply(
        &mut world,
        &data,
        Command::Dev(DevCommand::SetFlag {
            flag: "test:flag:rats_cleared".into(),
            value: 7,
        }),
    )
    .unwrap();
    assert_eq!(world.flags.get(&flag), Some(&7));
    assert_eq!(
        apply(
            &mut world,
            &data,
            Command::Dev(DevCommand::SetFlag {
                flag: "test:flag:none".into(),
                value: 1
            })
        ),
        Err(Rejection::UnknownId {
            id: "test:flag:none".into()
        })
    );
}

#[test]
fn teleport_moves_the_party_without_a_trigger_and_only_while_exploring() {
    let data = data();
    let mut world = dev_world(&data);
    party_of(&mut world, &data, 2);
    let dungeon = data.registry.maps.get("test:map:dungeon").unwrap();
    let go = |world: &mut World, map: &str, x, y| {
        apply(
            world,
            &data,
            Command::Dev(DevCommand::Teleport {
                map: map.into(),
                level: omnis_core::Level::GROUND,
                x,
                y,
                facing: Facing::South,
            }),
        )
    };
    let clock = world.party_clock().elapsed;
    let events = go(&mut world, "test:map:dungeon", 3, 8).unwrap();
    assert_eq!(
        world.position,
        Position {
            map: dungeon,
            level: omnis_core::Level::GROUND,
            x: 3,
            y: 8,
            facing: Facing::South
        }
    );
    assert!(events.iter().any(|e| matches!(e, Event::Moved { .. })));
    assert!(
        !events.iter().any(|e| matches!(
            e,
            Event::EncounterStarted { .. } | Event::TimeAdvanced { .. }
        )),
        "no trigger, no minutes"
    );
    assert_eq!(world.mode, Mode::Explore);
    assert_eq!(world.party_clock().elapsed, clock);
    let known = &world.automap.maps[&dungeon][&(3, 8)];
    assert_ne!(known.layers & layer::VISITED, 0, "the tile is visited");
    let before = world.clone();
    assert_eq!(
        go(&mut world, "test:map:dungeon", 99, 99),
        Err(Rejection::OffMap { x: 99, y: 99 })
    );
    assert_eq!(
        go(&mut world, "test:map:cellar", 0, 0),
        Err(Rejection::UnknownId {
            id: "test:map:cellar".into()
        })
    );
    assert_eq!(world, before);

    let mut world = dev_world(&data);
    party_of(&mut world, &data, 2);
    go(&mut world, "test:map:dungeon", 3, 7).unwrap();
    apply(&mut world, &data, Command::Step(Direction::Forward)).unwrap();
    assert!(
        matches!(world.mode, Mode::Encounter(_)),
        "stepping onto the rats' tile triggers them: {:?}",
        world.mode
    );
    assert_eq!(
        go(&mut world, "test:map:dungeon", 1, 1),
        Err(Rejection::WrongMode)
    );
    apply(
        &mut world,
        &data,
        Command::Dev(DevCommand::SetGold { gold: 9 }),
    )
    .unwrap();
    assert_eq!(world.party.gold, 9, "party edits work before the fight");
    apply(
        &mut world,
        &data,
        Command::Encounter(EncounterChoice::Attack),
    )
    .unwrap();
    assert!(matches!(world.mode, Mode::Combat(_)));
    apply(
        &mut world,
        &data,
        Command::Dev(DevCommand::SetGold { gold: 1 }),
    )
    .unwrap();
    assert_eq!(world.party.gold, 1, "party edits work in a fight too");
    assert_eq!(
        go(&mut world, "test:map:dungeon", 1, 1),
        Err(Rejection::WrongMode)
    );
}

/// Stage a fight against `stacks` with `count` members and wait on the first member turn.
fn fight(data: &omnis_data::Data, count: usize, stacks: &[(&str, u8)]) -> World {
    let mut world = dev_world(data);
    party_of(&mut world, data, count);
    let here = world.position;
    let encounter = common::encounter(data, stacks, omnis_data::Disposition::Hostile, here);
    let mut events = omnis_sim::Told::default();
    omnis_sim::combat::start(
        &mut world,
        data,
        encounter,
        omnis_sim::Surprise::None,
        &mut events,
    )
    .unwrap();
    assert!(matches!(world.mode, Mode::Combat(_)));
    world
}

fn acting(world: &World) -> Option<omnis_sim::ActorRef> {
    match &world.mode {
        Mode::Combat(state) => state.current_actor(),
        _ => None,
    }
}

#[test]
fn stack_edits_need_a_fight_and_a_kill_of_the_last_stack_is_a_victory() {
    let data = data();
    let mut world = dev_world(&data);
    party_of(&mut world, &data, 2);
    let before = world.clone();
    assert_eq!(
        apply(
            &mut world,
            &data,
            Command::Dev(DevCommand::KillStack { stack: 0 })
        ),
        Err(Rejection::WrongMode)
    );
    assert_eq!(world, before);

    let mut world = fight(&data, 2, &[("giant_rat", 2), ("goblin", 1)]);
    let events = apply(
        &mut world,
        &data,
        Command::Dev(DevCommand::SetMonsterHp {
            stack: 0,
            index: 1,
            hp: 0,
        }),
    )
    .unwrap();
    assert!(events.iter().any(|e| matches!(
        e,
        Event::Death {
            target: omnis_sim::ActorRef::Monster { stack: 0, index: 1 },
            gold: None,
            ..
        }
    )));
    let Mode::Combat(state) = &world.mode else {
        panic!("still fighting")
    };
    assert_eq!(state.encounter.stacks[0].hp.len(), 1);
    assert_eq!(
        apply(
            &mut world,
            &data,
            Command::Dev(DevCommand::SetMonsterHp {
                stack: 0,
                index: 5,
                hp: 1
            })
        ),
        Err(Rejection::OutOfRange)
    );
    assert_eq!(
        apply(
            &mut world,
            &data,
            Command::Dev(DevCommand::KillStack { stack: 9 })
        ),
        Err(Rejection::NoSuchStack { stack: 9 })
    );
    apply(
        &mut world,
        &data,
        Command::Dev(DevCommand::KillStack { stack: 0 }),
    )
    .unwrap();
    assert!(
        matches!(world.mode, Mode::Combat(_)),
        "a goblin still stands"
    );
    let events = apply(
        &mut world,
        &data,
        Command::Dev(DevCommand::KillStack { stack: 1 }),
    )
    .unwrap();
    let Some(Event::CombatEnded {
        outcome, xp, gold, ..
    }) = events
        .iter()
        .find(|e| matches!(e, Event::CombatEnded { .. }))
    else {
        panic!("{events:?}")
    };
    assert_eq!(*outcome, omnis_sim::CombatOutcome::Victory);
    assert_eq!(
        (*xp, *gold),
        (50, 0),
        "two rats at 25 and a goblin at 50 split two ways, no gold rolled"
    );
    assert_eq!(world.mode, Mode::Explore);
}

#[test]
fn downing_the_acting_member_moves_the_fight_on_and_the_save_still_loads() {
    let data = data();
    let mut world = fight(&data, 3, &[("giant_rat", 1)]);
    let Some(omnis_sim::ActorRef::Member(actor)) = acting(&world) else {
        panic!("the fight parks on a member")
    };
    let events = apply(
        &mut world,
        &data,
        Command::Dev(DevCommand::SetHp {
            member: actor,
            hp: 0,
        }),
    )
    .unwrap();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Down { target } if *target == actor))
    );
    assert!(
        events.iter().any(|e| matches!(e, Event::Turn { .. })),
        "the loop ran on: {events:?}"
    );
    match acting(&world) {
        Some(omnis_sim::ActorRef::Member(id)) => assert_ne!(id, actor, "a living member acts"),
        None => assert_eq!(world.mode, Mode::Explore, "or the fight ended"),
        other => panic!("{other:?}"),
    }
    let text = world.to_ron().unwrap();
    World::from_ron(&text, &data, false).unwrap_or_else(|e| panic!("{e}"));
    if let Some(omnis_sim::ActorRef::Member(id)) = acting(&world) {
        let events = apply(
            &mut world,
            &data,
            Command::Dev(DevCommand::SetCondition {
                member: id,
                condition: "base:condition:paralyzed".into(),
                applied: true,
            }),
        )
        .unwrap();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Turn { .. } | Event::CombatEnded { .. }))
        );
        assert_ne!(
            acting(&world),
            Some(omnis_sim::ActorRef::Member(id)),
            "an incapacitated member is skipped"
        );
    }
}

#[test]
fn a_dev_world_says_so_in_its_save_and_its_replays() {
    let data = data();
    let mut world = dev_world(&data);
    party_of(&mut world, &data, 1);
    let text = world.to_ron().unwrap();
    assert!(text.contains("devtools: true"));
    assert_eq!(
        query::path(&world, "settings.devtools").as_deref(),
        Some("true")
    );
    let loaded = World::from_ron(&text, &data, false).unwrap();
    assert!(loaded.settings.devtools);
    assert_eq!(loaded.to_ron().unwrap(), text);
    let commands = vec![
        Command::Party(omnis_sim::PartyCommand::Create(common::six().remove(0))),
        Command::Dev(DevCommand::SetGold { gold: 50 }),
    ];
    let dev = Settings {
        devtools: true,
        ..Settings::default()
    };
    let a = replay::run(&data, 1, dev, &commands).unwrap();
    let b = replay::run(&data, 1, dev, &commands).unwrap();
    assert_eq!(a, b, "dev edits replay");
    assert_eq!(
        replay::run(&data, 1, Settings::default(), &commands),
        Err(replay::ReplayError::Rejected { index: 1 })
    );
}

#[test]
fn pass_lives_the_minutes_where_the_party_stands_and_nothing_else() {
    let data = data();
    let mut world = dev_world(&data);
    party_of(&mut world, &data, 2);
    let pass = |minutes| Command::Dev(DevCommand::Pass { minutes });
    let (age, shared, date) = (
        world.party_clock().elapsed,
        world.party_time.shared_milli,
        world.party_time.date,
    );
    let (turn, food, position) = (world.turn, world.party.food, world.position);
    let members = world.party.members.clone();

    // The shared time counts at the company of the region the party stands in.
    let company = i64::from(data.regions[&data.maps[&world.position.map].region].company);
    assert!(company > 0);
    let events = apply(&mut world, &data, pass(90)).unwrap();
    assert_eq!(
        events[..2],
        [
            Event::Dev {
                command: DevCommand::Pass { minutes: 90 },
            },
            Event::TimeAdvanced {
                holder: "party:0".into(),
                minutes: 90,
                day_rolled: false,
            },
        ]
    );
    assert_eq!(world.party_clock().elapsed, age + 90);
    assert_eq!(world.party_time.shared_milli, shared + 90 * company);
    assert_eq!(world.party_time.date, date + 90);
    assert_eq!(world.turn, turn + 1);
    assert_eq!(
        (world.party.food, world.position, &world.party.members),
        (food, position, &members),
        "no food eaten, no step taken, nobody healed"
    );
    assert!(matches!(world.mode, Mode::Explore));

    // A day and more rolls the day; the most one command lives is a year of 360 days.
    let events = apply(&mut world, &data, pass(1440)).unwrap();
    assert!(events.contains(&Event::TimeAdvanced {
        holder: "party:0".into(),
        minutes: 1440,
        day_rolled: true,
    }));
    assert_eq!(DevCommand::MAX_PASS, 360 * 1440);
    apply(&mut world, &data, pass(DevCommand::MAX_PASS)).unwrap();
    assert_eq!(
        world.party_clock().elapsed,
        age + 90 + 1440 + i64::from(DevCommand::MAX_PASS)
    );

    let before = world.clone();
    for minutes in [0, DevCommand::MAX_PASS + 1, u32::MAX] {
        assert_eq!(
            apply(&mut world, &data, pass(minutes)),
            Err(Rejection::OutOfRange),
            "{minutes}"
        );
    }
    assert_eq!(world, before);
}

#[test]
fn pass_is_refused_in_a_fight() {
    let data = data();
    let mut world = fight(&data, 2, &[("giant_rat", 2)]);
    let before = world.clone();
    assert_eq!(
        apply(
            &mut world,
            &data,
            Command::Dev(DevCommand::Pass { minutes: 10 })
        ),
        Err(Rejection::WrongMode)
    );
    assert_eq!(world, before);
}
