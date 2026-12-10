//! Tool proficiency and the tool form of a disarm (step 8, D4): the SRD's Dexterity check
//! using thieves' tools. The party must carry the tools; whoever is best rolls; a member
//! proficient with them (a rogue, by the class) adds their proficiency and nobody's skill
//! counts. On the fixture's tumbler row (`hooked:map:tumblers`): from the east the start, a
//! latch at 12, and one tuned past anyone.

use crate::common::party_of;
use crate::hooks::hooked;
use crate::ledger::enacted;
use omnis_core::{CharacterId, Facing, Level, Position};
use omnis_data::{Ability, Data, Proficiency, Requirement, Verb};
use omnis_sim::event::{ActorRef, CheckKind};
use omnis_sim::objects::Refusal;
use omnis_sim::objects_view::{Best, CheckView, objects_view};
use omnis_sim::omnis_rules::{Roll, modifier, proficiency_bonus, tools};
use omnis_sim::{Command, Event, Rejection, Settings, Told, World};

const TOOLS: &str = "base:item:thieves_tools";

/// The first `members` of the six on the tumbler row at `x`, facing west: a fighter, a
/// cleric, a wizard, and fourth the rogue, who alone carries thieves' tools.
fn row(data: &Data, seed: u64, members: usize, x: u16) -> World {
    let mut world = World::new(data, seed, Settings::default()).expect("entry map");
    party_of(&mut world, data, members);
    world.position = Position {
        map: data.registry.maps.get("hooked:map:tumblers").expect("row"),
        level: Level(0),
        x,
        y: 0,
        facing: Facing::West,
    };
    world
}

fn stores_tools(world: &mut World, data: &Data) {
    let id = data.registry.items.get(TOOLS).expect(TOOLS);
    world.party.inventory.push((id, 1));
}

fn disarm(object: &str) -> Command {
    Command::Act {
        object: object.into(),
        verb: Verb::Disarm,
        option: 0,
    }
}

fn with_tools() -> CheckKind {
    CheckKind::Tool {
        ability: Ability::Dexterity,
        tool: TOOLS.into(),
    }
}

/// The check `told` rolled with the tools: who, the roll, the difficulty.
fn tried(told: &Told) -> Option<(CharacterId, Roll, i64)> {
    told.events.iter().find_map(|e| match e {
        Event::Check {
            actor: ActorRef::Member(who),
            kind,
            roll: Some(roll),
            dc,
            ..
        } if *kind == with_tools() => Some((*who, roll.clone(), *dc)),
        _ => None,
    })
}

fn weighed(world: &World, data: &Data, id: &str) -> CheckView {
    let view = objects_view(world, data);
    let object = view.objects.iter().find(|o| o.object == id).expect(id);
    let verb = object.verbs.iter().find(|v| v.verb == Verb::Disarm);
    verb.expect("a disarm").checks[0].clone()
}

fn dex(world: &World, slot: usize) -> i64 {
    modifier(world.party.members[slot].scores[Ability::Dexterity.index()])
}

/// The base pack's rogue is proficient with thieves' tools and its traps are disarmed the
/// tool way, at 15; a class that names no tool has none.
#[test]
fn the_rogue_has_the_tools_and_the_base_traps_ask_for_them() {
    let data = hooked();
    let world = row(&data, 1, 4, 2);
    let of = |slot: usize| tools(&world.party.members[slot], &data).collect::<Vec<_>>();
    assert_eq!(of(3), [TOOLS]);
    assert!(of(0).is_empty() && of(1).is_empty() && of(2).is_empty());
    let mut seen = 0;
    for name in ["dart_plate", "blade", "gas_vent", "needle_lock"] {
        let id = data.registry.objects.get(&format!("base:object:{name}"));
        let kind = &data.objects[&id.expect(name)];
        let disarm = kind.interactions.iter().find(|i| i.verb == Verb::Disarm);
        assert_eq!(
            disarm.expect(name).requires,
            [Requirement::Tool {
                tool: TOOLS.into(),
                ability: Ability::Dexterity,
                dc: 15
            }],
            "{name}"
        );
        seen += 1;
    }
    assert_eq!(seen, 4);
}

/// With the rogue in the party the rogue tries, their proficiency in the roll; the view says
/// the same member and the same bonus. Without the rogue the best Dexterity tries, and adds
/// no proficiency: the skill they have or lack is nothing to a check made with a tool.
#[test]
fn the_proficient_roll_with_their_proficiency_and_the_rest_with_none() {
    let data = hooked();
    let pb = proficiency_bonus(1, &data).expect("the table");

    let mut world = row(&data, 3, 4, 2);
    let pip = world.party.members[3].id;
    let adds = dex(&world, 3) + pb;
    assert_eq!(
        weighed(&world, &data, "latch_1"),
        CheckView {
            kind: with_tools(),
            dc: 12,
            best: Some(Best { member: pip, adds }),
        }
    );
    let told = enacted(&mut world, &data, disarm("latch_1")).expect("a try");
    let (who, roll, dc) = tried(&told).expect("the roll");
    assert_eq!((who, dc), (pip, 12));
    assert_eq!(roll.proficiency, pb);
    assert_eq!(roll.total, i64::from(roll.face) + adds);

    let mut world = row(&data, 3, 3, 2);
    stores_tools(&mut world, &data);
    let best = (0..3)
        .max_by_key(|s| (dex(&world, *s), 3 - s))
        .expect("three");
    let member = world.party.members[best].id;
    assert_eq!(
        weighed(&world, &data, "latch_1").best,
        Some(Best {
            member,
            adds: dex(&world, best)
        })
    );
    let told = enacted(&mut world, &data, disarm("latch_1")).expect("a try");
    let (who, roll, _) = tried(&told).expect("the roll");
    assert_eq!(who, member);
    assert_eq!(roll.proficiency, 0);
}

/// Expert with the tools, the rogue's proficiency counts twice: shown and rolled.
#[test]
fn expertise_with_the_tools_doubles_the_proficiency() {
    let data = hooked();
    let pb = proficiency_bonus(1, &data).expect("the table");
    let mut world = row(&data, 5, 4, 2);
    world.party.members[3]
        .expertise
        .insert(Proficiency::Tool(TOOLS.into()));
    let adds = dex(&world, 3) + 2 * pb;
    assert_eq!(
        weighed(&world, &data, "latch_1").best.map(|b| b.adds),
        Some(adds)
    );
    let told = enacted(&mut world, &data, disarm("latch_1")).expect("a try");
    let (_, roll, _) = tried(&told).expect("the roll");
    assert_eq!(roll.proficiency, 2 * pb);
}

/// Nobody carries the tools: the try is refused, in the view and at the command, and the
/// world is as it was.
#[test]
fn without_the_tools_the_try_is_refused() {
    let data = hooked();
    let mut world = row(&data, 1, 3, 2);
    let lacks = Rejection::VerbRefused {
        reason: Refusal::Lacks { item: TOOLS.into() },
    };
    let view = objects_view(&world, &data);
    let latch = view.objects.iter().find(|o| o.object == "latch_1");
    let offered = &latch.expect("the latch").verbs;
    assert_eq!(offered[0].refusal, Some(lacks.clone()));
    let was = world.clone();
    assert_eq!(
        enacted(&mut world, &data, disarm("latch_1")).err(),
        Some(lacks)
    );
    assert_eq!(world, was);
}

/// A try short of the difficulty by five or more springs the latch on the one who tried, as
/// the skill form does.
#[test]
fn a_try_short_by_five_springs_the_latch_on_who_tried() {
    let data = hooked();
    let mut world = row(&data, 9, 4, 1);
    for m in &mut world.party.members {
        (m.hp, m.hp_max) = (50, 50);
    }
    let told = enacted(&mut world, &data, disarm("latch_hard")).expect("a try");
    let (who, roll, dc) = tried(&told).expect("the roll");
    assert_eq!(dc, 30);
    assert!(dc - roll.total >= 5);
    let fired = told
        .events
        .iter()
        .any(|e| matches!(e, Event::HookFired { hook, .. } if hook == "bite"));
    assert!(fired, "{:?}", told.events);
    for m in &world.party.members {
        assert_eq!(m.hp, if m.id == who { 47 } else { 50 }, "{}", m.name);
    }
}
