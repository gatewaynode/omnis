//! Deeds: who changed what, raised by the writer of each change beside its event (actions on
//! the bus, step B2; `tasks/plans/actions-on-the-bus.md`). The events are for a client; the
//! deeds are the short list a mediator checks and the bus carries.

use crate::breaking_doors::{FIGHTER, TORCH, attack, door};
use crate::ledger::apply;
use crate::objects::{in_yard, objects, yard};
use crate::opening_strike::at;
use omnis_core::{Direction, Facing, Level, Rotation};
use omnis_data::Verb;
use omnis_sim::enact;
use omnis_sim::{
    Act, Actor, Command, Deed, DevCommand, Edge, Event, Rejection, Settings, Target, Thing, World,
};

fn deeds(world: &mut World, data: &omnis_data::Data, command: Command) -> Vec<Deed> {
    enact(world, data, command).expect("done").deeds
}

/// The yard's door south of (6, 3).
fn torch_door(data: &omnis_data::Data) -> Edge {
    Edge {
        map: yard(data),
        level: Level(0),
        x: 6,
        y: 3,
        facing: Facing::South,
    }
}

const WIZARD: usize = 2;

fn dev(data: &omnis_data::Data) -> World {
    let mut world = in_yard(data, 0, 1, 1, Facing::North);
    world.settings = Settings {
        devtools: true,
        ..Settings::default()
    };
    world
}

#[test]
fn a_command_s_events_are_the_same_with_its_deeds_or_without() {
    let data = objects();
    let mut one = in_yard(&data, 0, 6, 3, Facing::South);
    let mut two = one.clone();
    for command in [
        Command::Door,
        Command::Step(Direction::Forward),
        Command::Turn(Rotation::Left),
    ] {
        let told = enact(&mut one, &data, command.clone()).expect("done");
        assert_eq!(told.events, apply(&mut two, &data, command).expect("done"));
    }
    assert_eq!(one, two);
}

#[test]
fn a_door_opened_and_a_cell_entered_are_the_party_s_deeds() {
    let data = objects();
    let mut world = in_yard(&data, 0, 6, 3, Facing::South);
    let door = |open| Deed {
        actor: Actor::Party,
        act: Act::Door {
            edge: torch_door(&data),
            open,
        },
    };
    assert_eq!(deeds(&mut world, &data, Command::Door), [door(true)]);
    assert_eq!(
        deeds(&mut world, &data, Command::Step(Direction::Forward)),
        [Deed {
            actor: Actor::Party,
            act: Act::Enter {
                map: yard(&data),
                level: Level(0),
                x: 6,
                y: 4,
            },
        }]
    );
    // Back, and shut behind: each its own deed, named by the edge the party faced.
    let back = deeds(&mut world, &data, Command::Step(Direction::Back));
    assert!(
        matches!(
            back[..],
            [Deed {
                act: Act::Enter { x: 6, y: 3, .. },
                ..
            }]
        ),
        "{back:?}"
    );
    assert_eq!(deeds(&mut world, &data, Command::Door), [door(false)]);
}

#[test]
fn a_turn_and_a_step_that_is_blocked_are_no_deeds() {
    let data = objects();
    let mut world = in_yard(&data, 0, 6, 3, Facing::South);
    assert_eq!(deeds(&mut world, &data, Command::Turn(Rotation::Left)), []);
    world.position.facing = Facing::South;
    let told = enact(&mut world, &data, Command::Step(Direction::Forward)).expect("a turn taken");
    assert!(
        told.events
            .iter()
            .any(|e| matches!(e, Event::Blocked { .. })),
        "the door is shut: {:?}",
        told.events
    );
    assert_eq!(told.deeds, []);
}

#[test]
fn a_flag_an_object_set_is_a_deed_with_what_it_was_and_is() {
    let data = objects();
    let mut world = in_yard(&data, 0, 0, 1, Facing::North);
    world.known.notice(yard(&data), "lever_1");
    let pull = Command::Act {
        object: "lever_1".into(),
        verb: Verb::Pull,
        option: 0,
    };
    let flag = data.registry.flags.get("objects:flag:lever").unwrap();
    let lever = Thing::of(yard(&data), "lever_1");
    let by_party = |act| Deed {
        actor: Actor::Party,
        act,
    };
    // The use, then what it did, in the order of the kind's effects. Its message is no deed.
    assert_eq!(
        deeds(&mut world, &data, pull),
        [
            by_party(Act::Use {
                thing: lever.clone(),
                verb: Verb::Pull,
                index: 0,
                success: true,
            }),
            by_party(Act::ObjectState {
                thing: lever,
                state: "down".into(),
            }),
            by_party(Act::Flag {
                flag,
                from: 0,
                to: 1
            }),
        ]
    );
}

/// The blows of one command at a thing, among its events: `(amount, left)` each.
fn blows(events: &[Event]) -> Vec<(u16, u16)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::ObjectDamaged { amount, left, .. } | Event::DoorDamaged { amount, left, .. } => {
                Some((*amount, *left))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_blow_that_harms_a_thing_is_the_member_s_deed_and_so_are_its_breaking_and_mending() {
    let data = objects();
    // South of the chest at (5, 3): Small and wood.
    let mut world = at(&data, 5, 4, Facing::North);
    let fighter = world.party.members[FIGHTER].id;
    let chest = Thing::of(yard(&data), "chest_1");
    let strike = Command::Attack {
        member: fighter,
        target: Target::Object {
            object: "chest_1".into(),
        },
    };
    let by = |member, act| Deed {
        actor: Actor::Member(member),
        act,
    };
    let (mut harmed, mut missed, mut broke) = (0, 0, false);
    for _ in 0..200 {
        let told = enact(&mut world, &data, strike.clone()).expect("a blow");
        let [(amount, left)] = blows(&told.events)[..] else {
            panic!("one blow a command: {:?}", told.events);
        };
        let mut want = Vec::new();
        if amount > 0 {
            harmed += 1;
            want.push(by(
                fighter,
                Act::ObjectDamaged {
                    thing: chest.clone(),
                    amount,
                    left,
                },
            ));
        } else {
            missed += 1;
        }
        if left == 0 {
            want.push(by(
                fighter,
                Act::ObjectBroken {
                    thing: chest.clone(),
                },
            ));
            broke = true;
        }
        // What the chest held is laid out when it breaks: those deeds are the items' own.
        let got: Vec<Deed> = told
            .deeds
            .into_iter()
            .filter(|d| {
                matches!(
                    d.act,
                    Act::ObjectDamaged { .. } | Act::ObjectBroken { .. } | Act::ObjectState { .. }
                )
            })
            .collect();
        assert_eq!(got, want);
        if broke {
            break;
        }
    }
    assert!(broke && harmed > 0, "{harmed} harmed, {missed} missed");
    // Mended by the wizard's cantrip: the deed is the caster's.
    let wizard = world.party.members[WIZARD].id;
    let mending = data.registry.spells.get("base:spell:mending").unwrap();
    world.party.members[WIZARD].known_spells.push(mending);
    let mend = Command::Cast {
        caster: wizard,
        spell: "base:spell:mending".into(),
        target: Target::Object {
            object: "chest_1".into(),
        },
    };
    let got = deeds(&mut world, &data, mend);
    assert!(
        got.contains(&by(wizard, Act::ObjectRepaired { thing: chest })),
        "{got:?}"
    );
}

#[test]
fn a_door_s_harm_its_fall_its_clearing_and_its_repair_are_deeds() {
    let mut data = objects();
    let map = yard(&data);
    data.maps
        .get_mut(&map)
        .unwrap()
        .def
        .door_make
        .collapse_percent = 100;
    let mut world = at(&data, 6, 3, Facing::South);
    let fighter = world.party.members[FIGHTER].id;
    let edge = torch_door(&data);
    let by = |act| Deed {
        actor: Actor::Member(fighter),
        act,
    };
    let strike = attack(&world, FIGHTER, TORCH);
    let mut broke = false;
    for _ in 0..200 {
        let told = enact(&mut world, &data, strike.clone()).expect("a blow");
        let [(amount, left)] = blows(&told.events)[..] else {
            panic!("one blow a command: {:?}", told.events);
        };
        let mut want = Vec::new();
        if amount > 0 {
            want.push(by(Act::DoorDamaged { edge, amount, left }));
        }
        if left == 0 {
            want.push(by(Act::DoorBroken {
                edge,
                collapsed: true,
            }));
            broke = true;
        }
        assert_eq!(told.deeds, want);
        if broke {
            break;
        }
    }
    assert!(broke);
    assert_eq!(
        deeds(&mut world, &data, Command::Clear),
        [Deed {
            actor: Actor::Party,
            act: Act::DoorCleared { edge },
        }]
    );
    // Rebuilt with the tool and timber: a failed try is no repair, and no deed of one.
    let item = |id: &str| data.registry.items.get(id).unwrap();
    let pack = &mut world.party.members[FIGHTER].equipment;
    pack.push((item("base:item:carpenters_tools"), 1));
    pack.push((item("base:item:timber"), 80));
    let repair = Command::Repair {
        member: fighter,
        target: door(TORCH),
    };
    for _ in 0..40 {
        let told = enact(&mut world, &data, repair.clone()).expect("a try");
        let done = told
            .events
            .iter()
            .any(|e| matches!(e, Event::DoorRepaired { .. }));
        let deed = told.deeds.contains(&by(Act::DoorRepaired { edge }));
        assert_eq!(deed, done, "{:?}", told.deeds);
        if done {
            return;
        }
    }
    panic!("never repaired");
}

#[test]
fn a_dev_edit_is_a_deed_by_dev_and_an_edit_that_changes_nothing_is_none() {
    let data = objects();
    let mut world = dev(&data);
    let had = i64::from(world.party.gold);
    let gold = |gold| Command::Dev(DevCommand::SetGold { gold });
    let by = |by| Deed {
        actor: Actor::Dev,
        act: Act::Gold { by },
    };
    assert_eq!(deeds(&mut world, &data, gold(5000)), [by(5000 - had)]);
    assert_eq!(deeds(&mut world, &data, gold(5000)), []);
    assert_eq!(deeds(&mut world, &data, gold(1200)), [by(-3800)]);
    let teleport = Command::Dev(DevCommand::Teleport {
        map: "objects:map:yard".into(),
        level: Level(0),
        x: 2,
        y: 2,
        facing: Facing::East,
    });
    assert_eq!(
        deeds(&mut world, &data, teleport),
        [Deed {
            actor: Actor::Dev,
            act: Act::Enter {
                map: yard(&data),
                level: Level(0),
                x: 2,
                y: 2,
            },
        }]
    );
}

#[test]
fn a_refused_command_has_no_deeds_and_changes_nothing() {
    let data = objects();
    let mut world = in_yard(&data, 0, 1, 1, Facing::North);
    let before = world.clone();
    // No devtools: the edit is refused before anything is raised.
    assert_eq!(
        enact(
            &mut world,
            &data,
            Command::Dev(DevCommand::SetGold { gold: 1 })
        ),
        Err(Rejection::DevOnly)
    );
    assert_eq!(world, before);
}

#[test]
fn a_use_that_fails_is_a_deed_of_the_try_alone_and_a_thing_taken_away_is_one() {
    let data = objects();
    let chest = Thing::of(yard(&data), "chest_1");
    let force = Command::Act {
        object: "chest_1".into(),
        verb: Verb::Open,
        option: 0,
    };
    // Athletics 15 at +4: some seed fails, and the try is all that happened.
    let failed = (0..20).any(|seed| {
        let mut world = in_yard(&data, 0, 5, 4, Facing::North);
        world.seed = seed;
        let got = deeds(&mut world, &data, force.clone());
        let tried = |success| Deed {
            actor: Actor::Party,
            act: Act::Use {
                thing: chest.clone(),
                verb: Verb::Open,
                index: 0,
                success,
            },
        };
        assert!(
            got.first() == Some(&tried(true)) || got == [tried(false)],
            "{got:?}"
        );
        got == [tried(false)]
    });
    assert!(failed, "no seed failed");
    // The stone is taken and is gone.
    let mut world = in_yard(&data, 0, 0, 2, Facing::East);
    let take = Command::Act {
        object: "stone_1".into(),
        verb: Verb::Take,
        option: 0,
    };
    let got = deeds(&mut world, &data, take);
    let stone = Thing::of(yard(&data), "stone_1");
    assert!(
        got.contains(&Deed {
            actor: Actor::Party,
            act: Act::ObjectRemoved { thing: stone },
        }),
        "{got:?}"
    );
}

#[test]
fn a_blow_that_takes_nothing_is_told_and_is_no_deed() {
    let mut data = objects();
    let map = yard(&data);
    // Nothing under 255 in one blow harms the chest or a door of the yard.
    let kind = data.registry.objects.get("objects:object:chest").unwrap();
    let chest = data.objects.get_mut(&kind).unwrap();
    chest.attributes.durability.as_mut().unwrap().threshold = 255;
    let doors = &mut data.maps.get_mut(&map).unwrap().def.door_make;
    doors
        .durability
        .as_mut()
        .expect("doors that wear")
        .threshold = 255;
    let mut world = at(&data, 5, 4, Facing::North);
    let strike = Command::Attack {
        member: world.party.members[FIGHTER].id,
        target: Target::Object {
            object: "chest_1".into(),
        },
    };
    let told = enact(&mut world, &data, strike).expect("a blow");
    assert_eq!(blows(&told.events).len(), 1, "{:?}", told.events);
    assert_eq!(blows(&told.events)[0].0, 0);
    assert_eq!(told.deeds, []);
    let mut world = at(&data, 6, 3, Facing::South);
    let strike = attack(&world, FIGHTER, TORCH);
    let told = enact(&mut world, &data, strike).expect("a blow");
    assert_eq!(blows(&told.events).len(), 1, "{:?}", told.events);
    assert_eq!(blows(&told.events)[0].0, 0);
    assert_eq!(told.deeds, []);
}
