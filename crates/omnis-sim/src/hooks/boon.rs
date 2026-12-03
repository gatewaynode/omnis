//! What a hook does to members that is no harm (universal hooks, step 7.3): hit points back,
//! and a condition set or ended. Whom it reaches is `harm.rs`'s `aimed`: everyone, the front
//! member, or the member who bears the hook; never the dead. The healing is rolled once for
//! all it reaches, on the `object` stream, and lands as a potion's does: one who was down
//! gets up.

use super::harm::aimed;
use crate::combat::Roller;
use crate::deed::Told;
use crate::party;
use crate::world::World;
use alloc::vec;
use omnis_core::{CharacterId, Dice};
use omnis_data::{Data, Whom};
use omnis_rules::RuleError;

/// Give `dice` hit points back to those `whom` names.
pub(super) fn heal(
    world: &mut World,
    data: &Data,
    dice: Dice,
    whom: Whom,
    bearer: Option<CharacterId>,
    told: &mut Told,
) -> Result<(), RuleError> {
    let reached = aimed(world, data, whom, bearer);
    if reached.is_empty() {
        return Ok(());
    }
    let mut roller = Roller::take_stream(world, "object");
    let trace = dice
        .roll(&mut roller.rng, &roller.stream)
        .map_err(|e| RuleError::new("hook", alloc::format!("{e}")))?;
    roller.store(world);
    let amount = i64::from(trace.total);
    for index in reached {
        party::heal(world, data, index, vec![trace.clone()], amount, told);
    }
    Ok(())
}

/// Set the condition `id` on those `whom` names, or end it.
pub(super) fn condition(
    world: &mut World,
    data: &Data,
    (id, set): (&str, bool),
    whom: Whom,
    bearer: Option<CharacterId>,
    told: &mut Told,
) {
    let Some(condition) = data.registry.conditions.get(id) else {
        return;
    };
    for index in aimed(world, data, whom, bearer) {
        let member = &mut world.party.members[index];
        party::set_condition_id(member, data, condition, set, told);
    }
}
