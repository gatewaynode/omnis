//! How many times a member's proficiency bonus counts toward something: the one place that
//! answers it. A skill's bonus, a passive score, a rolled check, and the choice of who rolls
//! for the party all come here, so a number shown is the number rolled.

use crate::character::Character;
use crate::stats::{modifier, proficiency_bonus};
use alloc::string::String;
use alloc::vec::Vec;
use omnis_data::{Ability, Data, Grant, Proficiency, Skill};
use omnis_expr::RuleError;
use serde::{Deserialize, Serialize};

/// The tools a member is proficient with, by item id: their class's, then their
/// background's. Derived, never kept on the sheet, so a pack that changes them changes every
/// member at once.
pub fn tools<'d>(character: &Character, data: &'d Data) -> impl Iterator<Item = &'d str> {
    let class = data.classes.get(&character.class).map(|c| &c.tools);
    let background = data
        .backgrounds
        .get(&character.background)
        .map(|b| &b.tools);
    class
        .into_iter()
        .chain(background)
        .flatten()
        .map(String::as_str)
}

/// Whether the member is proficient in it: a skill of their own, or a tool of [`tools`].
fn proficient(character: &Character, data: &Data, what: &Proficiency) -> bool {
    match what {
        Proficiency::Skill(skill) => character.skills.contains(skill),
        Proficiency::Tool(tool) => tools(character, data).any(|t| t == tool),
    }
}

/// How many times proficiency counts for the member in `what`: 0 without the proficiency, 1
/// with it, 2 when the member is also expert in it (SRD Expertise). Expertise without the
/// proficiency is nothing.
pub fn times(character: &Character, data: &Data, what: &Proficiency) -> i64 {
    match (
        proficient(character, data, what),
        character.expertise.contains(what),
    ) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 2,
    }
}

/// The proficiency a member adds to a check made with `with`: the level's bonus, [`times`].
pub(crate) fn share(
    character: &Character,
    data: &Data,
    with: Option<&Proficiency>,
) -> Result<i64, RuleError> {
    match with.map_or(0, |what| times(character, data, what)) {
        0 => Ok(0),
        n => Ok(n * proficiency_bonus(character.level, data)?),
    }
}

/// What a member adds to a check's die before any buff: the ability's modifier, and their
/// proficiency in what the check is made with.
pub fn check_bonus(
    character: &Character,
    data: &Data,
    ability: Ability,
    with: Option<&Proficiency>,
) -> Result<i64, RuleError> {
    Ok(modifier(character.scores[ability.index()]) + share(character, data, with)?)
}

/// Everything the member is proficient in that expertise may be taken in: their skills in
/// the SRD's order, then their tools.
pub fn proficiencies(character: &Character, data: &Data) -> Vec<Proficiency> {
    let skills = Skill::ALL
        .into_iter()
        .filter(|s| character.skills.contains(s))
        .map(Proficiency::Skill);
    let mut tools: Vec<&str> = tools(character, data).collect();
    tools.sort_unstable();
    tools.dedup();
    skills
        .chain(tools.into_iter().map(|t| Proficiency::Tool(t.into())))
        .collect()
}

/// How many expertise picks the member's class has granted by their level.
fn expertise_granted(character: &Character, data: &Data) -> usize {
    let Some(class) = data.classes.get(&character.class) else {
        return 0;
    };
    class
        .features
        .iter()
        .filter(|f| f.level <= character.level)
        .flat_map(|f| &f.grants)
        .map(|Grant::Expertise { picks }| usize::from(*picks))
        .sum()
}

/// How many expertise picks the member still owes: what their class has granted by their
/// level, less the picks made that are still proficiencies. Derived, so a member made before
/// the grant existed owes it, and one whose pack dropped a proficiency is handed the pick back.
pub fn expertise_owed(character: &Character, data: &Data) -> usize {
    let made = character
        .expertise
        .iter()
        .filter(|e| proficient(character, data, e))
        .count();
    expertise_granted(character, data).saturating_sub(made)
}

/// What the member may still become expert in: their proficiencies not yet picked. Empty
/// when nothing is owed.
pub fn expertise_open(character: &Character, data: &Data) -> Vec<Proficiency> {
    if expertise_owed(character, data) == 0 {
        return Vec::new();
    }
    let mut open = proficiencies(character, data);
    open.retain(|p| !character.expertise.contains(p));
    open
}

/// Why an expertise pick is refused. A rule refusal, not an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PickFault {
    /// The member owes no pick.
    NoneOwed,
    /// The member is not proficient in it.
    NotProficient,
    /// The member is already expert in it.
    AlreadyExpert,
}

/// Make the member expert in `pick`, for good. Refused with the sheet untouched.
pub fn pick_expertise(
    character: &mut Character,
    data: &Data,
    pick: &Proficiency,
) -> Result<(), PickFault> {
    if expertise_owed(character, data) == 0 {
        return Err(PickFault::NoneOwed);
    }
    if !proficient(character, data, pick) {
        return Err(PickFault::NotProficient);
    }
    if !character.expertise.insert(pick.clone()) {
        return Err(PickFault::AlreadyExpert);
    }
    Ok(())
}
