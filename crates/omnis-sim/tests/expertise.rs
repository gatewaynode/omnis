//! Expertise in the simulation (step 8, D3): the member who rolls for the party is chosen by
//! the bonus they will roll with, expertise counted; the view's bonus is the roll's; and a
//! save keeps what a member is expert in.

use crate::common::party_of;
use crate::ledger::enacted;
use crate::objects::{in_yard, objects, yard};
use omnis_core::{CharacterId, Facing, Level, Position};
use omnis_data::{Ability, Proficiency, Skill};
use omnis_sim::objects_view::{Best, objects_view};
use omnis_sim::omnis_rules::PickFault;
use omnis_sim::omnis_rules::proficiency_bonus;
use omnis_sim::{Command, Event, PartyCommand, Pick, Rejection, Settings, World};

/// Three members alike in a skill; the third becomes expert in it.
fn alike(world: &mut World, skill: Skill, score: u8) {
    for m in &mut world.party.members {
        m.skills.retain(|s| *s != skill);
        m.skills.push(skill);
        m.scores[skill.ability().index()] = score;
        m.level = 1;
    }
    world.party.members[2]
        .expertise
        .insert(Proficiency::Skill(skill));
}

/// The crate's forced door, an Athletics check: alike in strength and all proficient, the
/// first in order would roll; the expert's doubled proficiency makes them the best, and the
/// view names the bonus they roll with.
#[test]
fn the_best_at_a_check_counts_expertise() {
    let data = objects();
    let mut world = in_yard(&data, 0, 5, 4, Facing::North);
    world.party.members.clear();
    party_of(&mut world, &data, 3);
    let pb = proficiency_bonus(1, &data).expect("the table");
    let force = |world: &World| objects_view(world, &data).objects[0].verbs[0].checks[0].best;

    for m in &mut world.party.members {
        m.skills.retain(|s| *s != Skill::Athletics);
        m.skills.push(Skill::Athletics);
        m.scores[Ability::Strength.index()] = 14;
        m.level = 1;
    }
    let (first, third) = (world.party.members[0].id, world.party.members[2].id);
    assert_eq!(
        force(&world),
        Some(Best {
            member: first,
            adds: 2 + pb
        })
    );
    alike(&mut world, Skill::Athletics, 14);
    assert_eq!(
        force(&world),
        Some(Best {
            member: third,
            adds: 2 + 2 * pb
        })
    );
}

/// A look for traps is the best Perception's: the expert looks, and their roll carries the
/// doubled proficiency.
#[test]
fn the_expert_looks_for_traps_and_rolls_doubled() {
    let data = objects();
    let mut world = World::new(&data, 7, Settings::default()).expect("entry map");
    party_of(&mut world, &data, 3);
    world.position = Position {
        map: yard(&data),
        level: Level(0),
        x: 1,
        y: 4,
        facing: Facing::West,
    };
    alike(&mut world, Skill::Perception, 12);
    let third = world.party.members[2].id;
    let pb = proficiency_bonus(1, &data).expect("the table");
    let told = enacted(&mut world, &data, Command::DetectTraps).expect("a look");
    let (member, roll) = told
        .events
        .iter()
        .find_map(|e| match e {
            Event::TrapsSought { member, roll, .. } => Some((*member, roll.clone())),
            _ => None,
        })
        .expect("the look's roll");
    assert_eq!(member, third);
    assert_eq!(roll.proficiency, 2 * pb);
    assert_eq!(roll.total, i64::from(roll.face) + 1 + 2 * pb);
}

/// A save carries the set; a world where nobody is expert writes no word of it.
#[test]
fn a_save_keeps_what_a_member_is_expert_in() {
    let data = objects();
    let mut world = in_yard(&data, 0, 5, 4, Facing::North);
    let plain = world.to_ron().expect("a save");
    assert!(!plain.contains("expertise"));

    let picks = [
        Proficiency::Skill(Skill::Perception),
        Proficiency::Tool("base:item:thieves_tools".to_owned()),
    ];
    world.party.members[0].expertise.extend(picks.clone());
    let text = world.to_ron().expect("a save");
    let loaded = World::from_ron(&text, &data, false).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        loaded.party.members[0].expertise.iter().collect::<Vec<_>>(),
        picks.iter().collect::<Vec<_>>()
    );
    assert_eq!(
        loaded.fingerprint().expect("a print"),
        world.fingerprint().expect("a print")
    );
}

fn pick(member: CharacterId, what: Proficiency) -> Command {
    Command::Party(PartyCommand::Pick {
        member,
        pick: Pick::Expertise(what),
    })
}

/// Four of the six in the yard: the fourth is the rogue.
fn with_rogue(data: &omnis_data::Data) -> World {
    let mut world = in_yard(data, 0, 5, 4, Facing::North);
    world.party.members.clear();
    party_of(&mut world, data, 4);
    world
}

/// The rogue owes two picks from the start; each pick is made by a command, for good, and
/// the views say what is owed, what is open, and the doubled bonus.
#[test]
fn a_rogue_makes_their_picks_by_command_and_the_views_follow() {
    let data = objects();
    let mut world = with_rogue(&data);
    let tools = Proficiency::Tool("base:item:thieves_tools".to_owned());
    let stealth = Proficiency::Skill(Skill::Stealth);
    let view = |world: &World| omnis_sim::api::party_view(world, &data).members[3].clone();
    let pip = view(&world);
    assert_eq!(pip.tools, ["base:item:thieves_tools"]);
    assert_eq!((pip.expertise_owed, pip.expertise.len()), (2, 0));
    assert_eq!(
        pip.expertise_open.len(),
        7,
        "four skills, the acolyte's two, and the tools"
    );
    for other in &omnis_sim::api::party_view(&world, &data).members[..3] {
        assert_eq!(other.expertise_owed, 0, "{}", other.name);
        assert!(other.expertise_open.is_empty() && other.tools.is_empty());
    }
    let bonus = |world: &World| {
        let skills = view(world).skills;
        skills
            .iter()
            .find(|(s, _)| *s == Skill::Stealth)
            .expect("stealth")
            .1
    };
    let before = bonus(&world);

    let told = enacted(&mut world, &data, pick(pip.member, stealth.clone())).expect("a pick");
    assert!(told.events.contains(&Event::PartyChanged));
    let now = view(&world);
    assert_eq!(now.expertise, core::slice::from_ref(&stealth));
    assert_eq!(now.expertise_owed, 1);
    assert!(!now.expertise_open.contains(&stealth));
    assert_eq!(bonus(&world), before + now.proficiency);

    enacted(&mut world, &data, pick(pip.member, tools.clone())).expect("a pick");
    let now = view(&world);
    assert_eq!(now.expertise, [stealth, tools]);
    assert_eq!(now.expertise_owed, 0);
    assert!(now.expertise_open.is_empty());
}

/// Each refusal, with the world as it was.
#[test]
fn a_pick_is_refused_with_its_reason() {
    let data = objects();
    let mut world = with_rogue(&data);
    let (fighter, pip) = (world.party.members[0].id, world.party.members[3].id);
    let stealth = Proficiency::Skill(Skill::Stealth);
    let refused = |fault| Some(Rejection::Pick(fault));
    let was = world.clone();
    let tried = |world: &mut World, who, what: &Proficiency| {
        enacted(world, &data, pick(who, what.clone())).err()
    };
    assert_eq!(
        tried(&mut world, fighter, &stealth),
        refused(PickFault::NoneOwed)
    );
    let arcana = Proficiency::Skill(Skill::Arcana);
    assert_eq!(
        tried(&mut world, pip, &arcana),
        refused(PickFault::NotProficient)
    );
    assert_eq!(
        tried(&mut world, CharacterId(99), &stealth),
        Some(Rejection::NoSuchMember {
            member: CharacterId(99)
        })
    );
    assert_eq!(world, was);
    assert_eq!(tried(&mut world, pip, &stealth), None);
    assert_eq!(
        tried(&mut world, pip, &stealth),
        refused(PickFault::AlreadyExpert)
    );
}

/// A pick is made on the road or in town, never in a fight.
#[test]
fn a_pick_is_not_made_in_a_fight() {
    let data = crate::common::data();
    let mut world = crate::common::six_world(&data);
    let here = world.position;
    let goblins = crate::common::encounter(
        &data,
        &[("goblin", 2)],
        omnis_data::Disposition::Hostile,
        here,
    );
    let mut told = omnis_sim::Told::default();
    omnis_sim::combat::start(
        &mut world,
        &data,
        goblins,
        omnis_sim::Surprise::None,
        &mut told,
    )
    .expect("a fight");
    assert!(matches!(world.mode, omnis_sim::Mode::Combat(_)), "a fight");
    let pip = world.party.members[3].id;
    let was = world.clone();
    assert_eq!(
        enacted(
            &mut world,
            &data,
            pick(pip, Proficiency::Skill(Skill::Stealth))
        )
        .err(),
        Some(Rejection::WrongMode)
    );
    assert_eq!(world, was);
}

/// A draft's screen is told what a class grants at the start: the rogue two picks and the
/// tools, a fighter neither.
#[test]
fn the_creation_view_says_what_a_class_grants() {
    let data = objects();
    let view = omnis_sim::api::creation_view(&data);
    let class = |id: &str| view.classes.iter().find(|c| c.id == id).expect("the class");
    let rogue = class("base:class:rogue");
    assert_eq!(rogue.expertise_picks, 2);
    assert_eq!(rogue.tools, ["base:item:thieves_tools"]);
    let fighter = class("base:class:fighter");
    assert_eq!(fighter.expertise_picks, 0);
    assert!(fighter.tools.is_empty());
}
