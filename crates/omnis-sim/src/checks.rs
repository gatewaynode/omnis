//! The one way simulation code rolls an ability check: `stats::check` with the member's
//! effects, then the guidance die it used is spent. Hide, Run, Flee, and Sense come here, never
//! to `stats::check` directly, so a consumed buff is consumed everywhere.

use crate::combat::Roller;
use crate::combat::state::can_fight;
use crate::deed::Told;
use crate::effects;
use crate::world::World;
use core::cmp::Reverse;
use omnis_data::{Ability, BuffOn, Data, Skill};
use omnis_rules::{Roll, RollMode, RuleError, check, modifier, skill_bonus};

/// What a check is for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CheckSpec {
    /// The skill, when one applies.
    pub skill: Option<Skill>,
    /// The ability.
    pub ability: Ability,
    /// Advantage or disadvantage.
    pub mode: RollMode,
}

/// Roll a check for the member in `index`, spending a consumed buff it used.
pub(crate) fn roll(
    world: &mut World,
    data: &Data,
    index: usize,
    spec: CheckSpec,
    roller: &mut Roller,
    events: &mut Told,
) -> Result<Roll, RuleError> {
    let roll = check(
        &world.party.members[index],
        data,
        spec.skill,
        spec.ability,
        spec.mode,
        &mut roller.rng,
        &roller.stream,
    )?;
    if roll.bonus.is_some() {
        effects::consume(world, data, index, BuffOn::AbilityChecks, events);
    }
    Ok(roll)
}

/// The member who rolls a check for the party: of those who can act, the best at it (the
/// skill's bonus, else the ability's modifier), the first in marching order on ties.
pub(crate) fn best(world: &World, data: &Data, spec: CheckSpec) -> Option<usize> {
    best_bonus(world, data, spec).map(|(i, _)| i)
}

/// [`best`] with the bonus that made them so: what they add to the die before any buff.
pub(crate) fn best_bonus(world: &World, data: &Data, spec: CheckSpec) -> Option<(usize, i64)> {
    let bonus = |m: &omnis_rules::Character| match spec.skill {
        Some(skill) => skill_bonus(m, data, skill).unwrap_or(0),
        None => modifier(m.scores[spec.ability.index()]),
    };
    world
        .party
        .members
        .iter()
        .enumerate()
        .filter(|(_, m)| can_fight(m, data))
        .map(|(i, m)| (i, bonus(m)))
        .min_by_key(|&(_, b)| Reverse(b))
}
