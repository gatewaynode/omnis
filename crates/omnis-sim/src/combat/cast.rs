//! Casting in a fight: the checks a spell passes before any die (known, castable, affordable,
//! components in the stores, a target the effect reaches), the payment, and the effects that
//! land on monsters or members. Rust rolls; the `casting` slots add and compare.

use super::Roller;
use super::resolve::{hurt_individual, monster};
use super::state::CombatState;
use crate::command::Rejection;
use crate::deed::{Act, Told};
use crate::effects;
use crate::event::{ActorRef, CheckKind, Event};
use crate::items::{consume, has_all};
use crate::names::id_of;
use crate::party;
use crate::world::World;
use alloc::string::String;
use alloc::vec::Vec;
use omnis_core::{CharacterId, Facing, ItemId, Pcg32, SpellId};
use omnis_data::{BuffOn, Cost, Data, Reach, Spell, SpellEffect};
use omnis_rules::{
    ActiveEffect, EffectKind, Expiry, RollMode, RuleError, cantrip_dice, damage_roll, flags,
    heal_roll, monster_defenses, monster_save, needs_components, roll_bonus, save_dc, saved_damage,
    spell_attack, spell_cost,
};
use serde::{Deserialize, Serialize};

/// Whom or what an option goes to. The things of the map (owner, 2026-11-14) are named as
/// `objects::Choice` names them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Target {
    /// A stack, by its index in the encounter; the whole stack under `Reach::Stack`.
    Stack(u8),
    /// A member, by identity.
    Member(CharacterId),
    /// A door of the party's level, by a tile and the edge of it the door stands on; either
    /// tile of the edge names the same door.
    Door {
        /// Column.
        x: u16,
        /// Row.
        y: u16,
        /// The edge of the tile.
        facing: Facing,
    },
    /// An object of the party's map, by its placement's id.
    Object {
        /// The placement's id in the map (`chest_1`).
        object: String,
    },
    /// A group standing in the party's map, by its id.
    Being {
        /// The group's id in the map (`rat`).
        being: String,
    },
}

/// A checked target: a member by slot once validation has found them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aim {
    /// A stack, by its index in the encounter.
    Stack(u8),
    /// A member, by marching-order slot.
    Member(usize),
    /// Nobody in particular (light).
    Party,
}

/// A cast that passed every check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CastPlan {
    /// The caster's slot.
    pub own: usize,
    /// The spell.
    pub spell: SpellId,
    /// Points it costs.
    pub cost: u32,
    /// Whom it goes to.
    pub target: Aim,
    /// Feet the party's line advances first, for a touch at a stack just out of reach.
    pub advance: u16,
}

/// The spell a command names by its string id, refused as `UnknownSpell` with the id as asked
/// when no pack defines it.
pub(crate) fn spell_id(data: &Data, spell: &str) -> Result<SpellId, Rejection> {
    data.registry
        .spells
        .get(spell)
        .ok_or_else(|| Rejection::UnknownSpell {
            spell: String::from(spell),
        })
}

/// A spell's string id, the name its refusals carry.
pub(crate) fn spell_name(data: &Data, spell: SpellId) -> String {
    String::from(data.registry.spells.name(spell).unwrap_or("?"))
}

/// The target-free half of validation: a spell the member knows, castable here (`fight` says
/// whether a fight is on), affordable, its components in the stores. What a picker shows as
/// the reason a row is grey.
pub fn check<'a>(
    world: &World,
    data: &'a Data,
    own: usize,
    id: SpellId,
    fight: bool,
    rng: &mut Pcg32,
) -> Result<(SpellId, &'a Spell, u32), Rejection> {
    let member = world.party.members.get(own).ok_or(Rejection::NotYourTurn)?;
    let unknown = || Rejection::UnknownSpell {
        spell: spell_name(data, id),
    };
    if !member.known_spells.contains(&id) {
        return Err(unknown());
    }
    let spell = data.spells.get(&id).ok_or_else(unknown)?;
    let castable = match &spell.effect {
        // Reactions are cast by the simulation when a declared reaction fires.
        _ if spell.cost == Cost::Reaction => false,
        // A spell that does nothing by itself is cast on the road at a trap that lists it.
        None => !fight && unbinds_any(data, id),
        Some(SpellEffect::Reaction { .. }) => false,
        Some(SpellEffect::Utility(_)) => !fight,
        // A harmful spell is cast on the road as an opening strike, at a group in sight.
        Some(effect) => fight || effect.explore_castable() || effect.strikes(),
    };
    if !castable {
        return Err(Rejection::NotCastable {
            spell: spell_name(data, id),
        });
    }
    let cost = spell_cost(spell, data, rng).map_err(Rejection::Rule)?;
    if member.spell_points < cost {
        return Err(Rejection::NotEnoughPoints {
            need: cost,
            have: member.spell_points,
        });
    }
    if (needs_components(spell, data) && spell.components.is_empty())
        || !has_all(&world.party, &component_ids(data, spell))
    {
        return Err(Rejection::MissingComponents {
            spell: spell_name(data, id),
        });
    }
    // The rules would let it be cast: what the caster bears is asked last (`hooks/member.rs`).
    crate::hooks::before_cast(world, data, member.id, id, cost)?;
    Ok((id, spell, cost))
}

/// Whether some kind of trap lists the spell among those that make it safe.
fn unbinds_any(data: &Data, id: SpellId) -> bool {
    let name = data.registry.spells.name(id);
    let lists = |kind: &omnis_data::ObjectKind| {
        let disarm = kind.trap.as_ref().and_then(|t| t.disarm.as_ref());
        disarm.is_some_and(|d| d.spells.iter().any(|s| Some(s.as_str()) == name))
    };
    data.objects.values().any(lists)
}

/// What a declared reaction's spell costs the member in slot `own`, when the points and the
/// components are there; the cast-time checks a reaction skips are the turn's.
pub(crate) fn reaction_cost(
    world: &World,
    data: &Data,
    own: usize,
    spell: SpellId,
    rng: &mut Pcg32,
) -> Result<Option<u32>, RuleError> {
    let (Some(member), Some(def)) = (world.party.members.get(own), data.spells.get(&spell)) else {
        return Ok(None);
    };
    let cost = spell_cost(def, data, rng)?;
    let components = (!needs_components(def, data) || !def.components.is_empty())
        && has_all(&world.party, &component_ids(data, def));
    Ok((member.spell_points >= cost && components).then_some(cost))
}

/// The spell's component list as interned ids; an id no pack defines never matches the stores.
fn component_ids(data: &Data, spell: &Spell) -> Vec<(ItemId, u16)> {
    spell
        .components
        .iter()
        .map(|(name, count)| {
            (
                data.registry.items.get(name).unwrap_or(ItemId(u32::MAX)),
                *count,
            )
        })
        .collect()
}

/// The whole validation: the checks above, then a target the effect reaches.
pub(crate) fn validate(
    state: &CombatState,
    world: &World,
    data: &Data,
    own: usize,
    spell: SpellId,
    target: Target,
    rng: &mut Pcg32,
) -> Result<CastPlan, Rejection> {
    let (spell, def, cost) = check(world, data, own, spell, true, rng)?;
    let effect = def.effect.as_ref().ok_or_else(|| Rejection::NotCastable {
        spell: spell_name(data, spell),
    })?;
    if matches!(effect, SpellEffect::Light { .. }) {
        return Ok(CastPlan {
            own,
            spell,
            cost,
            target: Aim::Party,
            advance: 0,
        });
    }
    let mut advance = 0;
    let aim = match (effect.targets_members(), target.clone()) {
        (true, Target::Member(id)) => {
            let slot = usize::from(world.party.slot_of(id)?);
            if super::state::is_dead(&world.party.members[slot], data) {
                return Err(Rejection::MemberDead { member: id });
            }
            crate::targets::in_range(world, data, Some(state), own, def.targeting(), &target)?;
            Aim::Member(slot)
        }
        (false, Target::Stack(stack)) => {
            let s = state
                .encounter
                .stacks
                .get(usize::from(stack))
                .ok_or(Rejection::NoSuchStack { stack })?;
            if !s.alive() {
                return Err(Rejection::StackDead { stack });
            }
            crate::targets::in_range(world, data, Some(state), own, def.targeting(), &target)?;
            if def.targeting().range == omnis_data::Range::Touch {
                advance = s.distance.saturating_sub(crate::encounter::ENGAGED_FEET);
            }
            Aim::Stack(stack)
        }
        _ => return Err(Rejection::WrongTarget),
    };
    Ok(CastPlan {
        own,
        spell,
        cost,
        target: aim,
        advance,
    })
}

/// Pay the points and the components, with the event. Validation guaranteed both.
pub(crate) fn pay(
    world: &mut World,
    data: &Data,
    plan: &CastPlan,
    events: &mut Told,
) -> Result<CharacterId, RuleError> {
    let components = data
        .spells
        .get(&plan.spell)
        .map(|s| component_ids(data, s))
        .unwrap_or_default();
    consume(&mut world.party, &components, events)
        .map_err(|_| RuleError::new("cast", "components left the stores mid-cast"))?;
    let member = &mut world.party.members[plan.own];
    member.spell_points = member.spell_points.saturating_sub(plan.cost);
    events.did(Act::Cast {
        caster: member.id,
        spell: plan.spell,
        points: plan.cost,
    });
    events.push(Event::SpellCast {
        caster: member.id,
        spell: id_of(&data.registry.spells, plan.spell),
        points: plan.cost,
        components_consumed: components
            .iter()
            .map(|&(item, count)| (id_of(&data.registry.items, item), count))
            .collect(),
    });
    Ok(member.id)
}

/// Resolve a paid cast against its target.
pub(crate) fn resolve(
    world: &mut World,
    data: &Data,
    state: &mut CombatState,
    plan: &CastPlan,
    roller: &mut Roller,
    events: &mut Told,
) -> Result<(), RuleError> {
    let spell = data
        .spells
        .get(&plan.spell)
        .ok_or_else(|| RuleError::new("cast", "the spell vanished from the data"))?;
    let Some(effect) = &spell.effect else {
        return Ok(());
    };
    match (effect, plan.target) {
        (SpellEffect::Attack { dice, damage_type }, Aim::Stack(stack)) => {
            let dice = scaled(world, data, plan, spell, *dice, roller)?;
            cast_attack(
                world,
                data,
                state,
                plan,
                stack,
                (dice, *damage_type),
                roller,
                events,
            )
        }
        (SpellEffect::AutoHit { dice, damage_type }, Aim::Stack(stack)) => {
            let dice = scaled(world, data, plan, spell, *dice, roller)?;
            cast_auto(data, state, stack, (dice, *damage_type), roller, events)
        }
        (
            SpellEffect::Save {
                ability,
                dice,
                damage_type,
                half_on_save,
                push_feet,
            },
            Aim::Stack(stack),
        ) => {
            let dice = scaled(world, data, plan, spell, *dice, roller)?;
            let save = SaveSpell {
                ability: *ability,
                dice,
                damage_type: *damage_type,
                half_on_save: *half_on_save,
                push_feet: u16::from(*push_feet),
                reach: spell.reach,
            };
            cast_save(world, data, state, plan, stack, &save, roller, events)
        }
        (SpellEffect::Heal { dice, add_mod }, Aim::Member(slot)) => {
            let caster = &world.party.members[plan.own];
            let heal = heal_roll(
                caster,
                data,
                *dice,
                *add_mod,
                &mut roller.rng,
                &roller.stream,
            )?;
            party::heal(world, data, slot, heal.rolls, heal.amount, events);
            Ok(())
        }
        (SpellEffect::Buff { .. }, Aim::Member(slot)) => {
            cast_buff(world, data, plan, slot, events);
            Ok(())
        }
        (SpellEffect::Light { depth, minutes }, _) => {
            let light = EffectKind::Light { depth: *depth };
            cast_lasting(world, data, plan, spell, light, *minutes, events);
            Ok(())
        }
        _ => Ok(()),
    }
}

/// A lasting effect on the whole party (a light, a reveal), ending the caster's previous
/// concentration first.
pub(crate) fn cast_lasting(
    world: &mut World,
    data: &Data,
    plan: &CastPlan,
    spell: &Spell,
    kind: EffectKind,
    minutes: u32,
    events: &mut Told,
) {
    let caster = world.party.members[plan.own].id;
    effects::end_concentration(world, data, caster, events);
    let until = Expiry::Minute(world.party_clock().elapsed + i64::from(minutes));
    effects::apply_to_party(
        world,
        data,
        ActiveEffect {
            source: plan.spell,
            caster,
            concentration: spell.concentration,
            kind,
            until,
        },
        events,
    );
}

/// A buff on up to `targets` members, fanning out from the anchor in marching order and
/// skipping the down and the dead; a concentration spell ends the caster's previous one.
pub(crate) fn cast_buff(
    world: &mut World,
    data: &Data,
    plan: &CastPlan,
    anchor: usize,
    events: &mut Told,
) {
    let Some(spell) = data.spells.get(&plan.spell) else {
        return;
    };
    let Some(SpellEffect::Buff {
        bonus,
        on,
        targets,
        consumed,
        minutes,
    }) = &spell.effect
    else {
        return;
    };
    let caster = world.party.members[plan.own].id;
    if spell.concentration {
        effects::end_concentration(world, data, caster, events);
    }
    let until = Expiry::Minute(world.party_clock().elapsed + i64::from(*minutes));
    let count = world.party.members.len();
    let chosen: Vec<usize> = (0..count)
        .map(|k| (anchor + k) % count)
        .filter(|i| {
            let m = &world.party.members[*i];
            !m.is_down() && !super::state::is_dead(m, data)
        })
        .take(usize::from(*targets))
        .collect();
    for index in chosen {
        effects::apply_to_member(
            world,
            data,
            index,
            ActiveEffect {
                source: plan.spell,
                caster,
                concentration: spell.concentration,
                kind: EffectKind::Buff {
                    bonus: *bonus,
                    on: on.clone(),
                    consumed: *consumed,
                },
                until,
            },
            events,
        );
    }
}

/// A cantrip's dice at the caster's level; a levelled spell's as written.
fn scaled(
    world: &World,
    data: &Data,
    plan: &CastPlan,
    spell: &Spell,
    dice: omnis_core::Dice,
    roller: &mut Roller,
) -> Result<omnis_core::Dice, RuleError> {
    let caster = &world.party.members[plan.own];
    if spell.level > 0 {
        return Ok(spell.dice_at(dice, caster.level));
    }
    cantrip_dice(caster, data, dice, &mut roller.rng, &roller.stream)
}

fn push_damage(
    events: &mut Told,
    target: ActorRef,
    kind: omnis_data::DamageType,
    damage: &omnis_rules::DamageRoll,
) {
    events.push(Event::Damage {
        target,
        kind,
        rolls: damage.rolls.clone(),
        raw: damage.raw,
        amount: damage.amount,
        adjust: damage.adjust,
    });
}

/// Damage with no roll to hit, on the lead individual.
fn cast_auto(
    data: &Data,
    state: &mut CombatState,
    stack: u8,
    (dice, damage_type): (omnis_core::Dice, omnis_data::DamageType),
    roller: &mut Roller,
    events: &mut Told,
) -> Result<(), RuleError> {
    let target = ActorRef::Monster { stack, index: 0 };
    if super::monster_cast::shield_on_missile(data, state, (stack, 0), roller, events)? {
        events.push(Event::ShieldStops { target });
        return Ok(());
    }
    let monster = monster(data, &state.encounter.stacks[usize::from(stack)])?;
    let damage = damage_roll(
        data,
        Some(dice),
        0,
        false,
        monster_defenses(monster, damage_type),
        &mut roller.rng,
        &roller.stream,
    )?;
    push_damage(events, target, damage_type, &damage);
    hurt_individual(state, data, stack, 0, damage.amount, roller, events)
}

#[allow(clippy::too_many_arguments)]
fn cast_attack(
    world: &mut World,
    data: &Data,
    state: &mut CombatState,
    plan: &CastPlan,
    stack: u8,
    (dice, damage_type): (omnis_core::Dice, omnis_data::DamageType),
    roller: &mut Roller,
    events: &mut Told,
) -> Result<(), RuleError> {
    let caster = &world.party.members[plan.own];
    let target = ActorRef::Monster { stack, index: 0 };
    let monster = monster(data, &state.encounter.stacks[usize::from(stack)])?;
    // A ranged spell attack with a foe upon the caster has disadvantage, as a bow's has.
    let ranged = data
        .spells
        .get(&plan.spell)
        .is_some_and(|def| def.targeting().range != omnis_data::Range::Touch);
    let pressed = ranged && state.presses(plan.own, data);
    let mode = RollMode::combine(
        state.reveal(caster.id),
        pressed || flags(&caster.conditions, data).own_attacks_disadvantage,
    );
    let ac = i64::from(monster.ac) + super::monster_cast::shield_bonus(state, data, stack, 0);
    let extra = roll_bonus(
        &caster.effects,
        BuffOn::AttackRolls,
        &mut roller.rng,
        &roller.stream,
    )?;
    let mut roll = spell_attack(
        caster,
        data,
        ac,
        mode,
        extra,
        &mut roller.rng,
        &roller.stream,
    )?;
    let caster_id = caster.id;
    let ac =
        super::monster_cast::shield_on_hit(data, state, (stack, 0), &mut roll, roller, events)?;
    events.push(Event::AttackResolved {
        attacker: ActorRef::Member(caster_id),
        target,
        roll: roll.roll.clone(),
        ac,
        hit: roll.hit,
        crit: roll.crit,
    });
    if !roll.hit {
        return Ok(());
    }
    let damage = damage_roll(
        data,
        Some(dice),
        0,
        roll.crit,
        monster_defenses(monster, damage_type),
        &mut roller.rng,
        &roller.stream,
    )?;
    push_damage(events, target, damage_type, &damage);
    hurt_individual(state, data, stack, 0, damage.amount, roller, events)
}

/// A save-or-damage spell as resolved.
struct SaveSpell {
    ability: omnis_data::Ability,
    dice: omnis_core::Dice,
    damage_type: omnis_data::DamageType,
    half_on_save: bool,
    push_feet: u16,
    reach: Reach,
}

/// One damage roll, then each individual saves, from the last index down so a removal never
/// shifts a pending one.
#[allow(clippy::too_many_arguments)]
fn cast_save(
    world: &mut World,
    data: &Data,
    state: &mut CombatState,
    plan: &CastPlan,
    stack: u8,
    save: &SaveSpell,
    roller: &mut Roller,
    events: &mut Told,
) -> Result<(), RuleError> {
    let caster = &world.party.members[plan.own];
    let dc = save_dc(caster, data, &mut roller.rng, &roller.stream)?;
    let stacks: Vec<u8> = match save.reach {
        Reach::One | Reach::Stack | Reach::Area { .. } => alloc::vec![stack],
        Reach::AllStacks => (0..state.encounter.stacks.len())
            .rev()
            .filter(|i| state.encounter.stacks[*i].alive())
            .map(|i| u8::try_from(i).unwrap_or(u8::MAX))
            .collect(),
    };
    for stack in stacks {
        let monster = monster(data, &state.encounter.stacks[usize::from(stack)])?;
        // A spell that only pushes has no dice: no damage is rolled or told.
        let damage = if save.dice.count == 0 {
            None
        } else {
            Some(damage_roll(
                data,
                Some(save.dice),
                0,
                false,
                monster_defenses(monster, save.damage_type),
                &mut roller.rng,
                &roller.stream,
            )?)
        };
        let count = state.encounter.stacks[usize::from(stack)].hp.len();
        let individuals: Vec<usize> = match save.reach {
            Reach::One => alloc::vec![0],
            Reach::Stack | Reach::AllStacks => (0..count).rev().collect(),
            // An area catches as many of the stack as fit its squares, the nearest first.
            Reach::Area { squares } => {
                let fit = usize::from(monster.fitting(squares.into()));
                (0..count.min(fit)).rev().collect()
            }
        };
        // Who failed and lives, by index among the living; the walk runs from the last index
        // down, so a death lowers those recorded above it.
        let caught = individuals.len();
        let (mut failed, mut thrown) = (0, Vec::new());
        for index in individuals {
            let actor = ActorRef::Monster {
                stack,
                index: u8::try_from(index).unwrap_or(u8::MAX),
            };
            let (roll, success) =
                monster_save(monster, save.ability, dc, &mut roller.rng, &roller.stream)?;
            events.push(Event::Check {
                actor,
                kind: CheckKind::Save(save.ability),
                roll: Some(roll),
                dc,
                success,
            });
            let living = state.encounter.stacks[usize::from(stack)].hp.len();
            if let Some(damage) = &damage {
                let amount = saved_damage(
                    data,
                    damage.amount,
                    success,
                    save.half_on_save,
                    &mut roller.rng,
                    &roller.stream,
                )?;
                // One the throw kills is thrown all the same: told, since no body is kept.
                let points = state.encounter.stacks[usize::from(stack)].hp.get(index);
                let dies = points.is_some_and(|hp| i64::from(*hp) <= amount);
                if dies && !success && save.push_feet > 0 {
                    events.push(Event::Thrown {
                        target: actor,
                        feet: save.push_feet,
                    });
                }
                events.push(Event::Damage {
                    target: actor,
                    kind: save.damage_type,
                    rolls: damage.rolls.clone(),
                    raw: damage.raw,
                    amount,
                    adjust: damage.adjust,
                });
                hurt_individual(state, data, stack, index, amount, roller, events)?;
            }
            let died = state.encounter.stacks[usize::from(stack)].hp.len() < living;
            failed += usize::from(!success);
            if died {
                for above in &mut thrown {
                    *above -= 1;
                }
            } else if !success {
                thrown.insert(0, u8::try_from(index).unwrap_or(u8::MAX));
            }
        }
        let half = failed * 2 >= caught;
        super::push::thrown(state, stack, &thrown, half, save.push_feet, events);
    }
    Ok(())
}
