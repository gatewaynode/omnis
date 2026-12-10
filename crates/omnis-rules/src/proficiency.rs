//! How many times a member's proficiency bonus counts toward something: the one place that
//! answers it. A skill's bonus, a passive score, a rolled check, and the choice of who rolls
//! for the party all come here, so a number shown is the number rolled.

use crate::character::Character;
use crate::stats::{modifier, proficiency_bonus};
use omnis_data::{Ability, Data, Proficiency};
use omnis_expr::RuleError;

/// Whether the member is proficient in it. A skill is the member's own; no tool is anyone's
/// until a class or a background names one.
fn proficient(character: &Character, what: &Proficiency) -> bool {
    match what {
        Proficiency::Skill(skill) => character.skills.contains(skill),
        Proficiency::Tool(_) => false,
    }
}

/// How many times proficiency counts for the member in `what`: 0 without the proficiency, 1
/// with it, 2 when the member is also expert in it (SRD Expertise). Expertise without the
/// proficiency is nothing.
pub fn times(character: &Character, what: &Proficiency) -> i64 {
    match (
        proficient(character, what),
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
    match with.map_or(0, |what| times(character, what)) {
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
