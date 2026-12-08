//! A hook that hurts (universal hooks, step 5.4): a trap's harm, the first hurt the party
//! takes outside a fight. The damage is rolled once for all it hits. Each member hit makes
//! the trap's saving throw when it has one, the damage goes through that member's own
//! defenses and then the save (half or nothing, as the trap says), and it lands as a fight's
//! does: down at no hit points, dead when what is left over reaches the maximum, a failed
//! death save for one already down, a caster's concentration tried. The dice are the `object`
//! stream's.
//!
//! One the harm took to no hit points, or wounded there, rolls the death saves at once (owner,
//! 2026-11-28), until they lie stable, die or get up: no time passes between the throws. Under
//! permadeath the dead leave the party then. In a fight the fight's own rounds roll the saves
//! and bury the dead.
//!
//! When the harm leaves nobody who can act, the party has fallen (`PartyFell`): a fight it
//! was in is lost and a meeting it was in is over.

use crate::combat::Roller;
use crate::combat::state::{can_fight, is_dead};
use crate::combat::{resolve, turn};
use crate::deed::{Act, Told};
use crate::event::{ActorRef, CheckKind, Event};
use crate::world::{Mode, World};
use alloc::vec::Vec;
use omnis_core::CharacterId;
use omnis_data::{Data, HookEffect, Saved, Whom};
use omnis_rules::{
    Defenses, RollMode, RuleError, adjusted, damage_roll, member_defenses, save, saved_damage,
};

/// Whether anyone in the party can act.
fn stands(world: &World, data: &Data) -> bool {
    world.party.members.iter().any(|m| can_fight(m, data))
}

/// Who stands in front of a hook as it answers: whom `Whom::Front` names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Tripper {
    /// The hook answered a deed: whoever leads and can act.
    #[default]
    Deed,
    /// A member's failed disarm sprang it: that member, wherever they march.
    Member(CharacterId),
    /// A hand at a distance sprang it (Mage Hand): nobody.
    Afar,
}

/// Whom a hook's effect is aimed from: the member who bears the hook, when a member does, and
/// who stands in front of it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Aim {
    /// The hook's bearer: whom `Whom::Bearer` names.
    pub bearer: Option<CharacterId>,
    /// Who is in front of it.
    pub tripper: Tripper,
}

/// The marching-order slots of those `whom` names from `aim`, the dead left out.
pub(super) fn aimed(world: &World, data: &Data, whom: Whom, aim: Aim) -> Vec<usize> {
    let members = world.party.members.iter().enumerate();
    let bearer = aim.bearer;
    match whom {
        Whom::Everyone => members
            .filter(|(_, m)| !is_dead(m, data))
            .map(|(i, _)| i)
            .collect(),
        Whom::Front => match aim.tripper {
            Tripper::Member(id) => members
                .filter(|(_, m)| m.id == id && !is_dead(m, data))
                .map(|(i, _)| i)
                .collect(),
            Tripper::Afar => Vec::new(),
            Tripper::Deed => members
                .filter(|(_, m)| can_fight(m, data))
                .map(|(i, _)| i)
                .take(1)
                .collect(),
        },
        // Only a bearer's hook aims at its bearer (the loader): a thing or a cell has none.
        Whom::Bearer => members
            .filter(|(_, m)| Some(m.id) == bearer && !is_dead(m, data))
            .map(|(i, _)| i)
            .collect(),
    }
}

/// Do the harm `effect` is, when it is one, to those it hits from `aim`.
pub(super) fn spring(
    world: &mut World,
    data: &Data,
    effect: &HookEffect,
    aim: Aim,
    told: &mut Told,
) -> Result<(), RuleError> {
    let HookEffect::Harm {
        dice,
        kind,
        save: throw,
        whom,
        on_save,
    } = effect
    else {
        return Ok(());
    };
    let stood = stands(world, data);
    let hit = aimed(world, data, *whom, aim);
    if hit.is_empty() {
        return Ok(());
    }
    let mut roller = Roller::take_stream(world, "object");
    let (rng, stream) = (&mut roller.rng, &roller.stream);
    let rolled = damage_roll(
        data,
        Some(*dice),
        0,
        false,
        Defenses::default(),
        rng,
        stream,
    )?;
    let mut wounded = Vec::new();
    for &index in &hit {
        let member = &world.party.members[index];
        let id = member.id;
        let (rng, stream) = (&mut roller.rng, &roller.stream);
        let mut passed = false;
        if let Some((ability, dc)) = *throw {
            let roll = save(member, data, ability, RollMode::Normal, rng, stream)?;
            passed = roll.total >= i64::from(dc);
            told.push(Event::Check {
                actor: ActorRef::Member(id),
                kind: CheckKind::Save(ability),
                roll: Some(roll),
                dc: i64::from(dc),
                success: passed,
            });
        }
        let defenses = member_defenses(member, data, *kind);
        let (amount, adjust) = adjusted(data, rolled.raw, defenses, rng, stream)?;
        let half = *on_save == Saved::Half;
        let amount = saved_damage(data, amount, passed, half, rng, stream)?;
        told.push(Event::Damage {
            target: ActorRef::Member(id),
            kind: *kind,
            rolls: rolled.rolls.clone(),
            raw: rolled.raw,
            amount,
            adjust,
        });
        let lost = i32::try_from(amount).unwrap_or(i32::MAX);
        if lost > 0 {
            told.did(Act::Hurt {
                member: id,
                amount: lost,
                hp: member.hp.saturating_sub(lost).max(0),
            });
            wounded.push(index);
        }
        resolve::hurt_member(world, data, index, amount, false, told);
        resolve::keep_concentration(world, data, index, amount, &mut roller, told)?;
    }
    let fighting = matches!(world.mode, Mode::Combat(_));
    if !fighting {
        for index in wounded {
            while dying(world, data, index) {
                resolve::death_save_member(world, data, index, &mut roller, told)?;
            }
        }
    }
    roller.store(world);
    if !fighting {
        resolve::bury(world, data, told);
    }
    if stood && !stands(world, data) {
        told.push(Event::PartyFell);
        match world.mode {
            Mode::Combat(_) => turn::lost(world, data, told),
            Mode::Encounter(_) => world.mode = Mode::Explore,
            Mode::Explore | Mode::Town(_) => {}
        }
    }
    Ok(())
}

/// Whether the member in `index` lies at no hit points with the death saves still to settle.
fn dying(world: &World, data: &Data, index: usize) -> bool {
    let member = &world.party.members[index];
    member.is_down() && !is_dead(member, data) && !member.death_saves.stable
}
