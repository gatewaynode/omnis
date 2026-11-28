//! Encounters on the test dungeon: the placed rats wait on their tile and the walk reaches
//! them, the four choices resolve by the rules, random tables draw from their own stream, and
//! the protocol knows the choices.

use crate::common;
use crate::ledger::apply;

use common::{data, encounter, party_of, play, script_for_six, walk_to_the_rats, world};
use omnis_core::{Direction, Facing, Position, StreamName};
use omnis_data::{Data, Disposition};
use omnis_sim::{
    ActorRef, CheckKind, Command, EncounterChoice, EncounterSource, Event, Mode, ModeKind, Op,
    Rejection, Reply, Settings, Surprise, World, dispatch,
};

fn dungeon(data: &Data) -> omnis_core::MapId {
    data.registry.maps.get("test:map:dungeon").unwrap()
}

/// The party standing on a dungeon tile with a hand-built encounter of the given placement
/// in front of it, as if the trigger had just noticed the party.
fn facing_encounter(
    data: &Data,
    seed: u64,
    index: u16,
    stacks: &[(&str, u8)],
    disposition: Disposition,
) -> World {
    let mut world = common::new_world(data, seed, Settings::default());
    party_of(&mut world, data, 6);
    let placement = &data.maps[&dungeon(data)].encounters[usize::from(index)];
    world.position = Position {
        map: dungeon(data),
        level: omnis_core::Level::GROUND,
        x: placement.x,
        y: placement.y,
        facing: Facing::South,
    };
    let retreat = Position {
        map: dungeon(data),
        level: omnis_core::Level::GROUND,
        x: placement.x,
        y: placement.y - 1,
        facing: Facing::North,
    };
    let mut state = encounter(data, stacks, disposition, retreat);
    state.source = EncounterSource::Fixed(placement.id.clone());
    world.mode = Mode::Encounter(state);
    world
}

fn choose(world: &mut World, data: &Data, choice: EncounterChoice) -> Vec<Event> {
    apply(world, data, Command::Encounter(choice)).unwrap_or_else(|r| panic!("{r}"))
}

#[test]
fn the_placed_rats_wait_on_their_tile_and_stay_cleared() {
    let data = data();
    let mut world = world(&data);
    party_of(&mut world, &data, 6);
    let (commands, events) = play(&mut world, &data, &walk_to_the_rats());
    assert!(commands.len() >= walk_to_the_rats().len());
    let started: Vec<&Event> = events
        .iter()
        .filter(|e| matches!(e, Event::EncounterStarted { .. }))
        .collect();
    let Some(Event::EncounterStarted {
        source,
        stacks,
        disposition,
        counts,
        stealth,
        noticed,
        ..
    }) = started.last()
    else {
        panic!("no encounter: {events:?}")
    };
    assert_eq!(*source, EncounterSource::Fixed("giant_rat_3_8".into()));
    assert_eq!(stacks.iter().map(|(_, n)| *n).collect::<Vec<_>>(), [2]);
    assert_eq!((*disposition, counts.len()), (Disposition::Hostile, 0));
    assert!(
        stealth.is_none() && *noticed,
        "surprise is off in the base rules: no Stealth roll, the party chooses"
    );
    assert!(
        !events.iter().any(|e| matches!(
            e,
            Event::CombatStarted {
                surprised: Surprise::Party
            }
        )),
        "never surprised with the check off"
    );
    assert!(events.iter().all(|e| match e {
        Event::EncounterCheck { roll, chance, .. } => {
            roll.trace_stream_is_encounter() && (*chance == 0 || *chance == 3)
        }
        _ => true,
    }));
    assert_eq!(world.mode, Mode::Explore);
    assert!(
        world.maps[&dungeon(&data)]
            .cleared
            .contains("giant_rat_3_8")
    );
    let (_, again) = play(
        &mut world,
        &data,
        &[
            Command::Turn(Rotation::Around),
            Command::Step(Direction::Forward),
            Command::Turn(Rotation::Around),
            Command::Step(Direction::Forward),
        ],
    );
    assert!(
        !again.iter().any(|e| matches!(
            e,
            Event::EncounterStarted {
                source: EncounterSource::Fixed(id),
                ..
            } if id == "giant_rat_3_8"
        )),
        "a once encounter does not come back"
    );
    assert_eq!((world.position.x, world.position.y), (3, 8));
}

#[test]
fn with_the_surprise_value_on_an_unnoticed_party_starts_the_fight_surprised() {
    let mut data = data();
    data.rules.insert_value("surprise", 1);
    let mut seen = [false; 2];
    for seed in 0..40u64 {
        let mut world = common::new_world(&data, seed, Settings::default());
        party_of(&mut world, &data, 2);
        let placement = &data.maps[&dungeon(&data)].encounters[0];
        world.position = Position {
            map: dungeon(&data),
            level: omnis_core::Level::GROUND,
            x: placement.x,
            y: placement.y - 1,
            facing: Facing::South,
        };
        let events = apply(&mut world, &data, Command::Step(Direction::Forward)).unwrap();
        let Some(Event::EncounterStarted {
            stealth: Some(roll),
            perception,
            noticed,
            ..
        }) = events
            .iter()
            .find(|e| matches!(e, Event::EncounterStarted { .. }))
        else {
            panic!("{events:?}")
        };
        assert_eq!(roll.trace.stream, StreamName::new("combat"));
        assert_eq!(*noticed, roll.total < *perception);
        let surprised = events.iter().any(|e| {
            matches!(
                e,
                Event::CombatStarted {
                    surprised: Surprise::Party
                }
            )
        });
        assert_eq!(surprised, !*noticed, "unnoticed means surprised");
        assert_eq!(
            matches!(world.mode, Mode::Encounter(_)),
            *noticed,
            "noticed means the choice"
        );
        seen[usize::from(*noticed)] = true;
    }
    assert_eq!(seen, [true, true], "both outcomes over 40 seeds");
}

trait EncounterStream {
    fn trace_stream_is_encounter(&self) -> bool;
}

impl EncounterStream for omnis_core::RollTrace {
    fn trace_stream_is_encounter(&self) -> bool {
        self.stream == StreamName::new("encounter")
    }
}

use omnis_core::Rotation;

#[test]
fn a_bribe_costs_by_the_rules_and_clears_a_once_group() {
    let data = data();
    let mut world = facing_encounter(
        &data,
        1,
        0,
        &[("goblin", 3), ("giant_rat", 2)],
        Disposition::Hostile,
    );
    let before = world.clone();
    assert_eq!(
        apply(
            &mut world,
            &data,
            Command::Encounter(EncounterChoice::Bribe)
        ),
        Err(Rejection::CannotAfford {
            cost: 20_000,
            gold: 9000
        }),
        "3 goblins and 2 rats are worth 200 xp; a hostile bribe is all of it"
    );
    assert_eq!(world, before, "a refused bribe changes nothing");
    world.party.gold = 50_000;
    let events = choose(&mut world, &data, EncounterChoice::Bribe);
    assert_eq!(events[0], Event::Bribed { cost: 20_000 });
    assert_eq!((world.party.gold, &world.mode), (30_000, &Mode::Explore));
    assert!(
        world.maps[&dungeon(&data)]
            .cleared
            .contains("giant_rat_3_8")
    );
    assert!(
        world.party.members.iter().all(|m| m.xp == 0),
        "no experience for paying"
    );

    let mut friendly = facing_encounter(&data, 2, 2, &[("giant_rat", 3)], Disposition::Friendly);
    let events = choose(&mut friendly, &data, EncounterChoice::Bribe);
    assert_eq!(events[0], Event::Bribed { cost: 0 });
    assert_eq!(friendly.party.gold, 9000);
}

#[test]
fn hiding_and_running_roll_against_the_group_or_start_a_surprised_fight() {
    let data = data();
    let mut seen = [false; 4];
    for seed in 0..60u64 {
        let mut world = facing_encounter(&data, seed, 1, &[("skeleton", 2)], Disposition::Wary);
        let events = choose(&mut world, &data, EncounterChoice::Hide);
        let Event::Check {
            kind: CheckKind::Hide,
            roll: Some(roll),
            dc,
            success,
            actor: ActorRef::Member(_),
        } = &events[0]
        else {
            panic!("{events:?}")
        };
        assert_eq!(
            (*dc, *success),
            (9, roll.total >= 9),
            "a skeleton's passive Perception"
        );
        if *success {
            seen[0] = true;
            assert_eq!(world.mode, Mode::Explore);
            assert!(
                !world
                    .maps
                    .get(&dungeon(&data))
                    .is_some_and(|s| s.cleared.contains("giant_rat_9_8"))
            );
        } else {
            seen[1] = true;
            assert!(matches!(
                events[1],
                Event::CombatStarted {
                    surprised: Surprise::Party
                }
            ));
        }
        let mut world = facing_encounter(&data, seed, 1, &[("skeleton", 2)], Disposition::Wary);
        let from = world.position;
        let events = choose(&mut world, &data, EncounterChoice::Run);
        let Event::Check {
            kind: CheckKind::Run,
            roll: Some(roll),
            dc,
            success,
            ..
        } = &events[0]
        else {
            panic!("{events:?}")
        };
        assert_eq!((*dc, *success), (12, roll.total >= 12), "wary: 12");
        if *success {
            seen[2] = true;
            assert!(matches!(&events[1], Event::Moved { to, .. } if to.y == from.y - 1));
            assert!(matches!(events[2], Event::TimeAdvanced { minutes: 1, .. }));
            assert_eq!(
                (world.position.y, world.position.facing, &world.mode),
                (from.y - 1, Facing::North, &Mode::Explore)
            );
        } else {
            seen[3] = true;
            assert!(matches!(world.mode, Mode::Combat(_)));
        }
    }
    assert_eq!(
        seen, [true; 4],
        "hide and run both succeeded and failed across seeds"
    );

    let mut friendly = facing_encounter(&data, 3, 2, &[("giant_rat", 3)], Disposition::Friendly);
    let events = choose(&mut friendly, &data, EncounterChoice::Hide);
    assert!(matches!(
        events[0],
        Event::Check {
            roll: None,
            success: true,
            ..
        }
    ));
    let mut friendly = facing_encounter(&data, 3, 2, &[("giant_rat", 3)], Disposition::Friendly);
    let events = choose(&mut friendly, &data, EncounterChoice::Run);
    assert!(matches!(
        events[0],
        Event::Check {
            roll: None,
            success: true,
            ..
        }
    ));
    assert_eq!(friendly.mode, Mode::Explore);
}

#[test]
fn attacking_starts_the_fight_and_the_protocol_knows_the_choices() {
    let data = data();
    let mut world = facing_encounter(
        &data,
        4,
        0,
        &[("goblin", 3), ("giant_rat", 2)],
        Disposition::Hostile,
    );
    let Reply::Combat { combat } = dispatch(&mut world, &data, &Op::CombatGet).unwrap() else {
        panic!()
    };
    assert_eq!(
        (combat.phase, combat.round, combat.current),
        (ModeKind::Encounter, 0, None)
    );
    assert!(combat.order.is_empty() && combat.stacks.iter().all(|s| !s.reachable));
    assert!(combat.stacks[0].in_front && combat.stacks[1].in_front);
    assert_eq!(
        apply(&mut world, &data, Command::Step(Direction::Forward)),
        Err(Rejection::WrongMode),
        "no walking away without choosing"
    );
    let events = choose(&mut world, &data, EncounterChoice::Attack);
    assert_eq!(
        events[0],
        Event::CombatStarted {
            surprised: Surprise::None
        }
    );
    assert!(matches!(world.mode, Mode::Combat(_)));
    assert_eq!(
        apply(&mut world, &data, Command::Encounter(EncounterChoice::Run)),
        Err(Rejection::WrongMode),
        "the choice is made"
    );
    assert_eq!(
        script_for_six("fight, bribe, hide, run"),
        [
            Command::Encounter(EncounterChoice::Attack),
            Command::Encounter(EncounterChoice::Bribe),
            Command::Encounter(EncounterChoice::Hide),
            Command::Encounter(EncounterChoice::Run),
        ]
    );
    assert_eq!(Command::Encounter(EncounterChoice::Attack).word(), "fight");
}

#[test]
fn random_encounters_draw_from_their_own_stream() {
    let data = data();
    let mut world = world(&data);
    party_of(&mut world, &data, 6);
    let mut checks = 0;
    for _ in 0..6 {
        let events = apply(&mut world, &data, Command::Step(Direction::Forward)).unwrap();
        checks += events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    Event::EncounterCheck {
                        fired: false,
                        chance: 0,
                        ..
                    }
                )
            })
            .count();
    }
    assert_eq!(
        checks, 6,
        "the meadow's table rolls every step and never fires"
    );
    let encounter = StreamName::new("encounter");
    assert_eq!(world.rngs[&encounter].draws(), 6);
    assert!(
        !world.rngs.contains_key(&StreamName::new("combat")),
        "walking never touches the fight's dice"
    );
    let mut hot = data.clone();
    hot.rules.set_slot("encounter.random", "true").unwrap();
    let events = apply(&mut world, &hot, Command::Step(Direction::Forward)).unwrap();
    let Some(Event::EncounterStarted {
        source,
        counts,
        stacks,
        ..
    }) = events
        .iter()
        .find(|e| matches!(e, Event::EncounterStarted { .. }))
    else {
        panic!("{events:?}")
    };
    assert_eq!(*source, EncounterSource::Random);
    assert_eq!(counts.len(), 1);
    assert!(counts[0].trace_stream_is_encounter());
    assert!((1..=2).contains(&stacks[0].1));
    assert!(
        world.rngs[&encounter].draws() >= 8,
        "the check, the entry, the count"
    );
    assert!(
        world.rngs.contains_key(&StreamName::new("combat")),
        "the stealth roll"
    );
    assert!(matches!(world.mode, Mode::Encounter(_) | Mode::Combat(_)));
    if let Mode::Encounter(state) = &world.mode {
        assert_eq!(state.retreat.y, world.position.y + 1);
        assert_eq!(state.retreat.facing, Facing::South);
    }
}

/// A step back and forth on the meadow with the table always firing; the encounter it starts
/// is put aside so the walk goes on. The checks rolled and whether an encounter began.
fn pace(world: &mut World, data: &Data, step: usize) -> (usize, bool) {
    if step > 0 {
        apply(world, data, Command::Turn(omnis_core::Rotation::Around)).unwrap();
    }
    let events = apply(world, data, Command::Step(Direction::Forward)).unwrap();
    world.mode = Mode::Explore;
    (
        events
            .iter()
            .filter(|e| matches!(e, Event::EncounterCheck { .. }))
            .count(),
        events
            .iter()
            .any(|e| matches!(e, Event::EncounterStarted { .. })),
    )
}

/// Owner, 2026-11-12: for `encounter_quiet_steps` steps after an encounter begins no random
/// table is rolled; the step after them rolls again.
#[test]
fn after_an_encounter_the_table_is_quiet_for_the_rule_s_steps() {
    let mut data = data();
    assert_eq!(data.rules.value("encounter_quiet_steps"), Some(8));
    data.rules.set_slot("encounter.random", "true").unwrap();
    let mut world = world(&data);
    party_of(&mut world, &data, 4);
    assert_eq!(world.quiet, 0);
    assert_eq!(
        pace(&mut world, &data, 0),
        (1, true),
        "the first step fires"
    );
    assert_eq!(world.quiet, 8);
    let encounter = StreamName::new("encounter");
    let draws = world.rngs[&encounter].draws();
    for step in 1..=8 {
        assert_eq!(pace(&mut world, &data, step), (0, false), "step {step}");
        assert_eq!(usize::from(world.quiet), 8 - step);
    }
    assert_eq!(
        world.rngs[&encounter].draws(),
        draws,
        "a quiet step draws nothing"
    );
    assert_eq!(
        pace(&mut world, &data, 9),
        (1, true),
        "the ninth rolls again"
    );
    assert_eq!(world.quiet, 8);
    // A pack tunes it: none is a roll on every step, as before.
    data.rules.insert_value("encounter_quiet_steps", 0);
    let mut world = common::world(&data);
    party_of(&mut world, &data, 4);
    assert_eq!(pace(&mut world, &data, 0), (1, true));
    assert_eq!(world.quiet, 0);
    assert_eq!(pace(&mut world, &data, 1), (1, true));
}

/// A placed group starts the quiet too, a placed group is met during it, and a save keeps it.
#[test]
fn a_placed_group_starts_the_quiet_is_met_during_it_and_a_save_keeps_it() {
    let data = data();
    let mut world = common::new_world(&data, 7, Settings::default());
    party_of(&mut world, &data, 4);
    let placement = &data.maps[&dungeon(&data)].encounters[0];
    world.position = Position {
        map: dungeon(&data),
        level: omnis_core::Level::GROUND,
        x: placement.x,
        y: placement.y - 1,
        facing: Facing::South,
    };
    let fresh = world.to_ron().unwrap();
    assert!(!fresh.contains("quiet"), "nothing written at zero");
    let events = apply(&mut world, &data, Command::Step(Direction::Forward)).unwrap();
    assert!(events.iter().any(|e| matches!(
        e,
        Event::EncounterStarted {
            source: EncounterSource::Fixed(_),
            ..
        }
    )));
    assert_eq!(world.quiet, 8);
    let back = omnis_sim::save::join(omnis_sim::save::split(&world, &data), &data, false).unwrap();
    assert_eq!(back.quiet, 8, "the checkpoint carries it");
    let read = World::from_ron(&world.to_ron().unwrap(), &data, false).unwrap();
    assert_eq!(read.quiet, 8);
    // Back off the tile and onto it again, the group not cleared: it is met, quiet or not.
    world.mode = Mode::Explore;
    world.position.y -= 1;
    world.quiet = 5;
    let events = apply(&mut world, &data, Command::Step(Direction::Forward)).unwrap();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::EncounterStarted { .. })),
        "{events:?}"
    );
    assert_eq!(world.quiet, 8, "and the quiet starts over");
}

#[test]
fn a_meeting_a_fight_and_a_group_cleared_are_deeds() {
    use omnis_sim::{Act, CombatOutcome};
    let data = data();
    let mut world = world(&data);
    party_of(&mut world, &data, 6);
    let mut deeds = Vec::new();
    for command in walk_to_the_rats() {
        let told = crate::ledger::enacted(&mut world, &data, command).expect("walked");
        deeds.extend(told.deeds);
        common::settle_with_deeds(&mut world, &data, &mut Vec::new(), &mut deeds);
    }
    assert!(
        deeds
            .iter()
            .filter(|d| matches!(d.act, Act::FightEnded { .. } | Act::GroupCleared { .. }))
            .all(|d| d.actor == omnis_sim::Actor::Party),
        "a fight's end is nobody's in particular, though a member's blow brought it"
    );
    let acts: Vec<Act> = deeds.into_iter().map(|d| d.act).collect();
    let map = dungeon(&data);
    let group = data.maps[&map].encounters[0].id.clone();
    let met = Act::Encounter {
        map,
        source: EncounterSource::Fixed(group.clone()),
    };
    let ended = Act::FightEnded {
        outcome: CombatOutcome::Victory,
    };
    let cleared = Act::GroupCleared { map, group };
    let story: Vec<&Act> = acts
        .iter()
        .filter(|a| {
            matches!(
                a,
                Act::Encounter { .. }
                    | Act::FightBegun
                    | Act::FightEnded { .. }
                    | Act::GroupCleared { .. }
            )
        })
        .collect();
    assert!(
        story.ends_with(&[&met, &Act::FightBegun, &cleared, &ended]),
        "the placed rats: met, fought, cleared, over: {story:?}"
    );
    let count = |of: fn(&Act) -> bool| story.iter().filter(|a| of(a)).count();
    assert_eq!(
        count(|a| matches!(a, Act::Encounter { .. })),
        count(|a| matches!(a, Act::FightBegun)),
        "no fight on this walk without its meeting"
    );
    assert_eq!(
        count(|a| matches!(a, Act::GroupCleared { .. })),
        1,
        "what the table sends is not a group to clear"
    );
    // Paid off, a group placed once is cleared too, and the fee is the purse's deed.
    let mut world = facing_encounter(&data, 1, 0, &[("goblin", 3)], Disposition::Hostile);
    world.party.gold = 100_000;
    let cost = i64::from(omnis_sim::encounter::bribe_cost(&world, &data).expect("a price"));
    let told = crate::ledger::enacted(
        &mut world,
        &data,
        Command::Encounter(EncounterChoice::Bribe),
    )
    .expect("paid");
    let acts: Vec<Act> = told.deeds.into_iter().map(|d| d.act).collect();
    assert_eq!(acts, [Act::Gold { by: -cost }, cleared]);
}
