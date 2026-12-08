//! Casting outside a fight: healing, buffs, light, and mage hand, on the `cast` stream, for
//! `cast_minutes` of the party's clock.

use crate::apply::advance;
use crate::breaking::{self, Blow, Thing};
use crate::combat::cast::{self, Aim, CastPlan, Target};
use crate::combat::{Roller, state};
use crate::command::Rejection;
use crate::deed::Told;
use crate::objects;
use crate::party;
use crate::repair::{self, Worn};
use crate::utility::{self, Hand};
use crate::world::World;
use alloc::string::String;
use omnis_core::{CharacterId, Pcg32};
use omnis_data::placement::ResolvedPlacement;
use omnis_data::{Data, Interaction, Spell, SpellEffect, Utility, Verb};
use omnis_rules::{EffectKind, heal_roll};

/// Minutes a cast costs when the rules do not say.
const DEFAULT_CAST_MINUTES: u32 = 1;

/// A cast outside a fight that passed every check: who, what, and on whom.
pub(crate) struct Checked<'a> {
    own: usize,
    def: &'a Spell,
    /// What it does; nothing when it is cast at a trap it makes safe.
    effect: Option<SpellEffect>,
    plan: CastPlan,
    /// What a hand will do, when the spell is one.
    hand: Option<Hand<'a>>,
    /// The standing group an opening strike is sent at, when the cast is one.
    strike: Option<String>,
    /// The object the spell is to damage, when it is aimed at one.
    thing: Option<Thing<'a>>,
    /// The thing the spell is to make whole, when it mends.
    mends: Option<Worn<'a>>,
    /// The trap the spell is to make safe in place of what it does, when cast at one that
    /// lists it: the trap, and its disarm among its kind's interactions.
    trap: Option<(&'a ResolvedPlacement, u8, &'a Interaction)>,
}

/// The trap `target` names when `spell` cast at it would make it safe (traps as objects): a
/// thing the party has found and can get at, whose kind lists the spell, still live.
pub(crate) fn unbound<'a>(
    world: &World,
    data: &'a Data,
    spell: &str,
    target: &Target,
) -> Option<(&'a ResolvedPlacement, u8, &'a Interaction)> {
    let Target::Object { object } = target else {
        return None;
    };
    let (placement, _) = crate::targets::map::object(world, data, object)?;
    let (index, disarm) = objects::unbinds(world, data, placement, spell)?;
    Some((placement, index, disarm))
}

/// Every check of an explore-mode cast, before anything is paid: a caster who can act, a
/// spell they know that is castable here and affordable, and a target its effect and its
/// `targeting` reach. `rng` is the `cast` stream or a copy of it (a pack's cost may roll).
pub(crate) fn validate<'a>(
    world: &World,
    data: &'a Data,
    caster: CharacterId,
    spell: &str,
    target: Target,
    rng: &mut Pcg32,
) -> Result<Checked<'a>, Rejection> {
    let own = usize::from(world.party.slot_of(caster)?);
    let member = &world.party.members[own];
    if state::is_dead(member, data) {
        return Err(Rejection::MemberDead { member: caster });
    }
    if member.is_down() {
        return Err(Rejection::MemberDown { member: caster });
    }
    let spell = cast::spell_id(data, spell)?;
    let (id, def, cost) = cast::check(world, data, own, spell, false, rng)?;
    // Cast at a trap that lists it, the spell makes the trap safe and does nothing else.
    let name = cast::spell_name(data, id);
    let trap = unbound(world, data, &name, &target);
    if let Some((placement, index, _)) = trap {
        crate::targets::in_range(world, data, None, own, def.targeting(), &target)?;
        crate::hooks::before_use(world, data, placement, Verb::Disarm, index)?;
        let plan = CastPlan {
            own,
            spell: id,
            cost,
            target: Aim::Party,
            advance: 0,
        };
        return Ok(Checked {
            own,
            def,
            effect: None,
            plan,
            hand: None,
            strike: None,
            thing: None,
            mends: None,
            trap,
        });
    }
    let effect = def
        .effect
        .clone()
        .ok_or(Rejection::NotCastable { spell: name })?;
    // Mending: a harmed thing in touch, no bigger than the spell restores.
    let mut mends = None;
    if let SpellEffect::Utility(Utility::Mend { up_to }) = effect {
        let harmed = repair::harmed(world, data, &target)?;
        crate::targets::in_range(world, data, None, own, def.targeting(), &target)?;
        if harmed.thing.size > up_to {
            return Err(Rejection::TooLarge);
        }
        mends = Some(harmed.thing);
    }
    if let SpellEffect::Heal { .. } | SpellEffect::Buff { .. } = effect {
        let Target::Member(id) = target else {
            return Err(Rejection::WrongTarget);
        };
        let member = &world.party.members[usize::from(world.party.slot_of(id)?)];
        if state::is_dead(member, data) {
            return Err(Rejection::MemberDead { member: id });
        }
        crate::targets::in_range(world, data, None, own, def.targeting(), &target)?;
    }
    let hand = match effect {
        SpellEffect::Utility(Utility::OpenDoor { .. }) => {
            Some(utility::check(world, data, own, def.targeting(), &target)?)
        }
        _ => None,
    };
    // A harmful spell on the road is an opening strike, at a group the party sees.
    let mut thing = None;
    let strike = match &target {
        Target::Being { being } if effect.strikes() => {
            crate::targets::in_range(world, data, None, own, def.targeting(), &target)?;
            Some(being.clone())
        }
        // A spell that may strike objects, at a thing that can be damaged: no fight starts.
        Target::Object { object } if effect.strikes() => {
            if !def.objects {
                return Err(Rejection::CannotBeDamaged);
            }
            crate::targets::in_range(world, data, None, own, def.targeting(), &target)?;
            thing = Some(breaking::thing(world, data, object)?);
            None
        }
        // And at a door, when the map's doors can be damaged (step 9). A hand is no strike.
        Target::Door { x, y, facing } if effect.strikes() => {
            if !def.objects {
                return Err(Rejection::CannotBeDamaged);
            }
            crate::targets::in_range(world, data, None, own, def.targeting(), &target)?;
            thing = Some(breaking::door(world, data, (*x, *y, *facing))?);
            None
        }
        _ if effect.strikes() => return Err(Rejection::WrongTarget),
        _ => None,
    };
    let aim = match target {
        Target::Member(id) => Aim::Member(usize::from(world.party.slot_of(id)?)),
        Target::Stack(stack) => Aim::Stack(stack),
        _ if hand.is_some() || strike.is_some() || thing.is_some() || mends.is_some() => Aim::Party,
        _ => return Err(Rejection::WrongTarget),
    };
    let plan = CastPlan {
        own,
        spell: id,
        cost,
        target: aim,
        advance: 0,
    };
    Ok(Checked {
        own,
        def,
        effect: Some(effect),
        plan,
        hand,
        strike,
        thing,
        mends,
        trap: None,
    })
}

/// The effect with a cantrip's dice at the caster's level.
fn scaled(
    world: &World,
    data: &Data,
    own: usize,
    def: &Spell,
    effect: SpellEffect,
    roller: &mut Roller,
) -> Result<SpellEffect, Rejection> {
    let caster = &world.party.members[own];
    let mut at = |dice| {
        if def.level > 0 {
            return Ok(def.dice_at(dice, caster.level));
        }
        omnis_rules::cantrip_dice(caster, data, dice, &mut roller.rng, &roller.stream)
            .map_err(Rejection::Rule)
    };
    Ok(match effect {
        SpellEffect::Attack { dice, damage_type } => SpellEffect::Attack {
            dice: at(dice)?,
            damage_type,
        },
        SpellEffect::AutoHit { dice, damage_type } => SpellEffect::AutoHit {
            dice: at(dice)?,
            damage_type,
        },
        SpellEffect::Save {
            ability,
            dice,
            damage_type,
            half_on_save,
            push_feet,
        } => SpellEffect::Save {
            ability,
            dice: at(dice)?,
            damage_type,
            half_on_save,
            push_feet,
        },
        other => other,
    })
}

/// Apply an explore-mode cast: validation on a copy of the `cast` stream, then payment,
/// the effect, and the minutes.
pub(crate) fn apply(
    world: &mut World,
    data: &Data,
    caster: CharacterId,
    spell: &str,
    target: Target,
    events: &mut Told,
) -> Result<(), Rejection> {
    let mut roller = Roller::take_stream(world, "cast");
    let Checked {
        own,
        def,
        effect,
        plan,
        hand,
        strike,
        thing,
        mends,
        trap,
    } = validate(world, data, caster, spell, target, &mut roller.rng)?;
    cast::pay(world, data, &plan, events).map_err(Rejection::Rule)?;
    let Some(effect) = effect else {
        if let Some((placement, index, disarm)) = trap {
            objects::unbind(world, data, placement, (index, disarm), events);
        }
        roller.store(world);
        advance(world, data, minutes(data), events);
        return Ok(());
    };
    if let Some(being) = strike {
        // The opening strike: the group is met where the party stands and the spell lands in
        // the fight it starts, which keeps the time from here.
        roller.store(world);
        let retreat = omnis_core::Position {
            facing: world.position.facing.opposite(),
            ..world.position
        };
        let met = crate::encounter::struck(world, data, &being, retreat, events);
        if let Some(state) = met.map_err(Rejection::Rule)? {
            let opening = crate::combat::Opening::Spell(&plan);
            crate::combat::start_struck(world, data, state, &opening, events)
                .map_err(Rejection::Rule)?;
        }
        return Ok(());
    }
    if let Some(thing) = &thing {
        let effect = scaled(world, data, own, def, effect.clone(), &mut roller)?;
        let blow = Blow::Spell(&effect);
        breaking::strike(world, data, own, thing, &blow, &mut roller, events)
            .map_err(Rejection::Rule)?;
    }
    match (effect, plan.target) {
        (SpellEffect::Heal { dice, add_mod }, Aim::Member(slot)) => {
            let caster = &world.party.members[own];
            let heal = heal_roll(caster, data, dice, add_mod, &mut roller.rng, &roller.stream)
                .map_err(Rejection::Rule)?;
            party::heal(world, data, slot, heal.rolls, heal.amount, events);
        }
        (SpellEffect::Buff { .. }, Aim::Member(slot)) => {
            cast::cast_buff(world, data, &plan, slot, events);
        }
        (SpellEffect::Light { depth, minutes }, _) => {
            let light = EffectKind::Light { depth };
            cast::cast_lasting(world, data, &plan, def, light, minutes, events);
        }
        (SpellEffect::Utility(Utility::Mend { .. }), _) => {
            if let Some(harmed) = &mends {
                repair::restore(world, data, harmed, Some(caster), true, events);
            }
        }
        (SpellEffect::Utility(Utility::OpenDoor { .. }), _) => {
            if let Some(hand) = &hand {
                utility::carry_out(world, data, hand, events)?;
            }
        }
        (
            SpellEffect::Utility(Utility::Reveal {
                range_tiles,
                minutes,
            }),
            _,
        ) => {
            let reveal = EffectKind::Reveal { range: range_tiles };
            cast::cast_lasting(world, data, &plan, def, reveal, minutes, events);
        }
        _ => {}
    }
    roller.store(world);
    advance(world, data, minutes(data), events);
    Ok(())
}

/// Minutes a cast on the road takes.
fn minutes(data: &Data) -> u32 {
    let rule = data.rules.value("cast_minutes");
    rule.and_then(|v| u32::try_from(v).ok())
        .unwrap_or(DEFAULT_CAST_MINUTES)
}
