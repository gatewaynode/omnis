//! Deeds on the bus (universal hooks, step 4c): the topic a deed is raised on, the topics it is
//! heard on outward from there, and who hears it. What a hearer does with a deed is step 5's.

use crate::ledger::enacted;
use crate::objects::{in_yard, objects, yard};
use omnis_core::{Facing, Level, Rotation};
use omnis_sim::bus::{Subscriber, Topic, topic_of};
use omnis_sim::raise::{chain, hearers};
use omnis_sim::{Act, Command, Edge, Event, Thing};

fn cell(map: omnis_core::MapId, x: u16, y: u16) -> Topic {
    Topic::Cell {
        map,
        level: Level(0),
        x,
        y,
    }
}

#[test]
fn a_deed_is_heard_on_what_it_was_done_to_and_outward() {
    let data = objects();
    let map = yard(&data);
    let region = Topic::Region(data.maps[&map].region);
    let elsewhere = omnis_core::MapId(map.0 + 1);

    let lever = Thing::of(map, "lever_1");
    let kind = data.maps[&map]
        .objects
        .iter()
        .find(|p| p.id == "lever_1")
        .expect("the lever")
        .kind;
    assert_eq!(
        chain(&data, elsewhere, Topic::Thing(lever.clone())),
        [
            Topic::Thing(lever),
            Topic::Kind(kind),
            cell(map, 0, 0),
            Topic::Map(map),
            region.clone()
        ],
        "a thing, its kind, its cell, its map, its region; not where the party stands"
    );

    let off = data.maps[&map]
        .objects
        .iter()
        .find(|p| p.x != p.y && p.level == Level(0))
        .expect("a thing off the diagonal");
    let its = chain(&data, map, Topic::Thing(Thing::of(map, &off.id)));
    assert_eq!(its[2], cell(map, off.x, off.y), "{}", off.id);

    let gone = Thing::of(map, "no_such_thing");
    assert_eq!(
        chain(&data, map, Topic::Thing(gone.clone())),
        [Topic::Thing(gone), Topic::Map(map), region.clone()],
        "a thing the map does not place is in its map"
    );
    assert_eq!(
        chain(&data, map, Topic::Kind(kind)),
        [Topic::Kind(kind)],
        "a kind alone lies within nothing"
    );

    let edge = Edge {
        map,
        level: Level(0),
        x: 6,
        y: 3,
        facing: Facing::South,
    };
    assert_eq!(
        chain(&data, elsewhere, Topic::Edge(edge)),
        [
            Topic::Edge(edge),
            cell(map, 6, 3),
            Topic::Map(map),
            region.clone()
        ]
    );

    let member = Topic::Member(omnis_core::CharacterId(7));
    assert_eq!(
        chain(&data, map, member.clone()),
        [member, Topic::Map(map), region],
        "a member is in the map the party stands in"
    );
    assert_eq!(chain(&data, map, Topic::Battle), [Topic::Battle]);
}

#[test]
fn each_deed_is_raised_on_its_subject_and_the_party_s_own_on_the_map() {
    let data = objects();
    let map = yard(&data);
    let other = omnis_core::MapId(map.0 + 1);
    let lever = Thing::of(map, "lever_1");
    let member = omnis_core::CharacterId(3);
    let enter = Act::Enter {
        map,
        level: Level(0),
        x: 4,
        y: 5,
    };
    assert_eq!(topic_of(&enter, other), cell(map, 4, 5));
    let state = Act::ObjectState {
        thing: lever.clone(),
        state: "down".into(),
    };
    assert_eq!(topic_of(&state, other), Topic::Thing(lever.clone()));
    let found = Act::Noticed {
        thing: lever.clone(),
        by: Some(member),
    };
    assert_eq!(topic_of(&found, other), Topic::Thing(lever));
    assert_eq!(
        topic_of(&Act::Down { member }, other),
        Topic::Member(member)
    );
    assert_eq!(topic_of(&Act::Gold { by: -5 }, other), Topic::Map(other));
    assert_eq!(topic_of(&Act::FightBegun, other), Topic::Map(other));
}

#[test]
fn those_on_a_deed_s_topics_hear_it_the_nearest_first_and_each_once() {
    let data = objects();
    let mut world = in_yard(&data, 0, 0, 2, Facing::South);
    let map = yard(&data);
    let lever = Topic::Thing(Thing::of(map, "lever_1"));
    assert_eq!(
        hearers(&world, &data, map, lever.clone()),
        [Subscriber::Reconcile],
        "the region's, at the end of the chain"
    );
    world.bus.subscribe(cell(map, 0, 0), Subscriber::Reactions);
    world.bus.subscribe(Topic::Map(map), Subscriber::Reconcile);
    assert_eq!(
        hearers(&world, &data, map, lever),
        [Subscriber::Reactions, Subscriber::Reconcile]
    );
    assert_eq!(
        hearers(&world, &data, map, cell(map, 1, 1)),
        [Subscriber::Reconcile]
    );

    // A deed heard by those who have nothing to say to it changes nothing and drops nothing.
    let mut plain = in_yard(&data, 0, 0, 2, Facing::South);
    let turn = Command::Turn(Rotation::Around);
    let heard = enacted(&mut world, &data, turn.clone()).expect("a turn");
    let unheard = enacted(&mut plain, &data, turn).expect("a turn");
    assert!(!heard.deeds.is_empty(), "the lever is found");
    assert_eq!(heard.events, unheard.events);
    assert_eq!(heard.deeds, unheard.deeds);
    let dropped = |e: &Event| matches!(e, Event::SignalsDropped { .. });
    assert!(!heard.events.iter().any(dropped));
}

/// The most deeds one command of the golden replay `name` makes: by a command that makes a
/// member (their kit comes with them), and by any other; with the deeds of the replay in all.
fn most(name: &str) -> (usize, usize, usize) {
    let data = crate::common::data();
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/replays")
        .join(format!("{name}.ron"));
    let replay: omnis_sim::replay::Replay =
        omnis_data::ron_io::read_ron(&path, &path).unwrap_or_else(|e| panic!("{e}"));
    let mut world = omnis_sim::World::new(&data, replay.seed, replay.settings).expect("a world");
    let (mut making, mut other, mut all) = (0, 0, 0);
    for command in &replay.commands {
        let told = enacted(&mut world, &data, command.clone()).expect("as recorded");
        let count = told.deeds.len();
        all += count;
        if matches!(command, Command::Party(omnis_sim::PartyCommand::Create(_))) {
            making = making.max(count);
        } else {
            other = other.max(count);
        }
    }
    (making, other, all)
}

/// The deeds are a short list (actions on the bus, B3: light). Pinned, so a writer that begins
/// to raise a deed a tile or a deed a roll is seen here.
#[test]
fn a_command_makes_few_deeds_on_the_golden_replays() {
    assert_eq!(
        most("walk"),
        (0, 2, 38),
        "46 commands: a step is one deed, a door two"
    );
    assert_eq!(
        most("fight"),
        (15, 8, 130),
        "52 commands: a member made with their kit is 15, the fight's last blow 8"
    );
}
