//! Expertise in the simulation (step 8, D3): the member who rolls for the party is chosen by
//! the bonus they will roll with, expertise counted; the view's bonus is the roll's; and a
//! save keeps what a member is expert in.

use crate::common::party_of;
use crate::ledger::enacted;
use crate::objects::{in_yard, objects, yard};
use omnis_core::{Facing, Level, Position};
use omnis_data::{Ability, Proficiency, Skill};
use omnis_sim::objects_view::{Best, objects_view};
use omnis_sim::omnis_rules::proficiency_bonus;
use omnis_sim::{Command, Event, Settings, World};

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
