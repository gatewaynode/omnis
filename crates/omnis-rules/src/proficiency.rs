//! How many times a member's proficiency bonus counts toward something: the one place that
//! answers it. A skill's bonus, a passive score, a rolled check, and the choice of who rolls
//! for the party all come here, so a number shown is the number rolled.

use crate::character::Character;
use crate::stats::{modifier, proficiency_bonus};
use alloc::string::String;
use omnis_data::{Ability, Data, Proficiency};
use omnis_expr::RuleError;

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
