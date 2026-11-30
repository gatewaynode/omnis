//! The turn loop: initiative, a member's turn of one or more commands within their budget,
//! monster turns until the next member, the end of a round, and the end of the fight.

use super::state::{CombatState, Initiative, can_fight};
use super::{Opening, Plan, Roller};
use super::{budget, cast, feature, monster_cast, opportunity, reaction, resolve};
use crate::apply::{advance, retreat};
use crate::bus::{Subscriber, Topic};
use crate::checks::{self, CheckSpec};
use crate::deed::{Act, Actor, Told};
use crate::effects;
use crate::encounter::{EncounterState, clear_once};
use crate::event::{ActorRef, CheckKind, CombatOutcome, EffectEnd, Event, Loot, Surprise};
use crate::world::{Mode, World};
use crate::{ground, items};
use alloc::vec::Vec;
use core::cmp::Reverse;
use omnis_core::{CharacterId, RollTrace};
use omnis_data::{Ability, Cost, Data, Disposition};
use omnis_rules::{RollMode, RuleError, initiative, modifier, modifier_of};

/// Minutes a round costs when the rules do not say.
const DEFAULT_ROUND_MINUTES: u32 = 1;

pub(crate) fn start(
    world: &mut World,
    data: &Data,
    encounter: EncounterState,
    surprised: Surprise,
    opening: Option<&Opening<'_>>,
    roller: &mut Roller,
    events: &mut Told,
) -> Result<(), RuleError> {
    events.push(Event::CombatStarted { surprised });
    events.did(Act::FightBegun);
    let (order, rolls) = roll_initiative(world, data, &encounter, roller)?;
    events.push(Event::Initiative {
        order: order.iter().map(|i| (i.actor, i.total)).collect(),
        rolls,
    });
    let mut state = CombatState {
        encounter,
        order,
        current: 0,
        round: 1,
        surprised,
        dodging: Vec::new(),
        gold: 0,
        loot: Vec::new(),
        budget: super::state::Budget::default(),
        reactions: Vec::new(),
        hidden: Vec::new(),
        monster_shields: Vec::new(),
        struck: None,
        advanced: 0,
    };
    // Every combatant may react from the start, except the side that is surprised, which gets
    // its reactions at its first turn.
    for entry in state.order.clone() {
        let caught = match entry.actor {
            ActorRef::Member(_) => surprised == Surprise::Party,
            _ => surprised == Surprise::Monsters,
        };
        if !caught {
            budget::refresh_reactions(world, data, &mut state, entry.actor, roller)?;
        }
    }
    world.bus.subscribe(Topic::Battle, Subscriber::Reactions);
    if let Some(opening) = opening {
        strike(world, data, &mut state, opening, roller, events)?;
    }
    events.push(Event::RoundStarted { round: 1 });
    if !run_until_member(world, data, &mut state, roller, events)? {
        world.mode = Mode::Combat(state);
    }
    Ok(())
}

/// The opening strike: a spell already paid for on the road, or a weapon's blow, lands on the
/// group before the first round, on its nearest stack, as in any fight; it was its maker's
/// action for the round.
fn strike(
    world: &mut World,
    data: &Data,
    state: &mut CombatState,
    opening: &Opening<'_>,
    roller: &mut Roller,
    events: &mut Told,
) -> Result<(), RuleError> {
    // The nearest stack: the first that stands.
    let stacks = &state.encounter.stacks;
    let front = stacks.iter().position(crate::encounter::Stack::alive);
    let front = front.and_then(|i| u8::try_from(i).ok()).unwrap_or(0);
    let own = match opening {
        Opening::Spell(plan) => plan.own,
        Opening::Weapon { own, .. } => *own,
    };
    let Some(striker) = world.party.members.get(own).map(|m| m.id) else {
        return Ok(());
    };
    // Unseen, the striker attacks with advantage, as anyone hidden does; the strike is the
    // one attack that has it, whether or not it rolled to hit.
    if state.surprised == Surprise::Monsters
        && let Err(at) = state.hidden.binary_search(&striker)
    {
        state.hidden.insert(at, striker);
    }
    match opening {
        Opening::Spell(plan) => {
            let plan = cast::CastPlan {
                target: cast::Aim::Stack(front),
                ..(*plan).clone()
            };
            cast::resolve(world, data, state, &plan, roller, events)?;
        }
        Opening::Weapon {
            weapon, hindered, ..
        } => {
            let far = *hindered;
            resolve::member_attacks(
                world,
                data,
                state,
                striker,
                (front, far),
                weapon,
                roller,
                events,
            )?;
        }
    }
    state.reveal(striker);
    state.struck = Some(striker);
    Ok(())
}

/// Members in marching order, then stacks; sorted by total, then Dexterity, then the party
/// first, then the order rolled (a stable sort keeps it).
fn roll_initiative(
    world: &World,
    data: &Data,
    encounter: &EncounterState,
    roller: &mut Roller,
) -> Result<(Vec<Initiative>, Vec<RollTrace>), RuleError> {
    let mut order = Vec::new();
    let mut rolls = Vec::new();
    for member in world.party.members.iter().filter(|m| can_fight(m, data)) {
        let dex = modifier(member.scores[Ability::Dexterity.index()]);
        let (total, trace) = initiative(data, dex, &mut roller.rng, &roller.stream)?;
        order.push(Initiative {
            actor: ActorRef::Member(member.id),
            total,
            dex,
        });
        rolls.push(trace);
    }
    for (i, stack) in encounter.stacks.iter().enumerate() {
        let monster = resolve::monster(data, stack)?;
        let dex = modifier_of(monster, Ability::Dexterity);
        let (total, trace) = initiative(data, dex, &mut roller.rng, &roller.stream)?;
        order.push(Initiative {
            actor: ActorRef::Stack(u8::try_from(i).unwrap_or(u8::MAX)),
            total,
            dex,
        });
        rolls.push(trace);
    }
    let is_stack = |i: &Initiative| matches!(i.actor, ActorRef::Stack(_));
    order.sort_by(|a, b| {
        b.total
            .cmp(&a.total)
            .then(b.dex.cmp(&a.dex))
            .then(is_stack(a).cmp(&is_stack(b)))
    });
    Ok((order, rolls))
}

/// One member's validated action, then the loop. The state leaves the world while it is
/// worked on and returns unless the fight ended.
pub(crate) fn act(
    world: &mut World,
    data: &Data,
    actor: CharacterId,
    plan: Plan,
    cost: Cost,
    roller: &mut Roller,
    events: &mut Told,
) -> Result<(), RuleError> {
    let Mode::Combat(mut state) = core::mem::replace(&mut world.mode, Mode::Explore) else {
        return Ok(());
    };
    budget::spend(&mut state.budget, cost);
    match act_inner(world, data, &mut state, actor, plan, roller, events) {
        Ok(true) => Ok(()),
        Ok(false) => {
            world.mode = Mode::Combat(state);
            Ok(())
        }
        Err(e) => {
            world.mode = Mode::Combat(state);
            Err(e)
        }
    }
}

fn act_inner(
    world: &mut World,
    data: &Data,
    state: &mut CombatState,
    actor: CharacterId,
    plan: Plan,
    roller: &mut Roller,
    events: &mut Told,
) -> Result<bool, RuleError> {
    match plan {
        Plan::Attack { stack, strike } => {
            state.advance(strike.advance, events);
            let at = (stack, strike.hindered);
            let weapon = &strike.weapon;
            resolve::member_attacks(world, data, state, actor, at, weapon, roller, events)?;
        }
        Plan::Advance { feet } => state.advance(feet, events),
        Plan::Cast(plan) => {
            cast::pay(world, data, &plan, events)?;
            state.advance(plan.advance, events);
            cast::resolve(world, data, state, &plan, roller, events)?;
            reaction::on_cast(world, data, state, plan.own, roller, events)?;
        }
        Plan::Use(plan) => items::use_item(world, data, &plan, roller, events)?,
        Plan::Dodge => {
            if let Err(at) = state.dodging.binary_search(&actor) {
                state.dodging.insert(at, actor);
            }
            events.push(Event::Dodging {
                actor: ActorRef::Member(actor),
            });
        }
        Plan::Exchange { own, with } => {
            let front = crate::party::front_row(data);
            if own < front && with >= front {
                opportunity::provoke(world, data, state, own, roller, events)?;
            }
            // A member felled on the way out falls where they stood.
            if !world.party.members[own].is_down() {
                exchange(world, own, with, events);
            }
        }
        Plan::Run => {
            if flee(world, data, state, roller, events)? {
                // A friendly group lets the party go without a swing.
                if state.encounter.disposition != Disposition::Friendly {
                    opportunity::provoke_run(world, data, state, roller, events)?;
                }
                let outcome = match state.outcome(&world.party, data) {
                    Some(CombatOutcome::Defeat) => CombatOutcome::Defeat,
                    _ => CombatOutcome::Fled,
                };
                finish(world, data, state, outcome, events);
                return Ok(true);
            }
        }
        Plan::Feature(plan) => feature::resolve(world, data, state, &plan, roller, events)?,
        Plan::EndTurn => {
            step_current(world, data, state, roller, events)?;
            return run_until_member(world, data, state, roller, events);
        }
    }
    if let Some(outcome) = state.outcome(&world.party, data) {
        finish(world, data, state, outcome, events);
        return Ok(true);
    }
    let own = world.party.members.iter().position(|m| m.id == actor);
    if own.is_some_and(|own| budget::goes_on(world, data, state, own, roller)) {
        return Ok(false);
    }
    step_current(world, data, state, roller, events)?;
    run_until_member(world, data, state, roller, events)
}

/// Swap two marching-order slots, with the events.
pub(crate) fn exchange(world: &mut World, own: usize, with: usize, events: &mut Told) {
    let member = world.party.members[own].id;
    let partner = world.party.members[with].id;
    world.party.members.swap(own, with);
    events.push(Event::Exchanged {
        member,
        with: partner,
    });
    events.push(Event::PartyChanged);
}

/// The party's best Dexterity against the run difficulty; a friendly group lets them go.
fn flee(
    world: &mut World,
    data: &Data,
    state: &CombatState,
    roller: &mut Roller,
    events: &mut Told,
) -> Result<bool, RuleError> {
    let dc = run_dc(data, state.encounter.disposition);
    let Some(runner) = world
        .party
        .members
        .iter()
        .enumerate()
        .filter(|(_, m)| can_fight(m, data))
        .min_by_key(|(_, m)| Reverse(modifier(m.scores[Ability::Dexterity.index()])))
        .map(|(i, _)| i)
    else {
        return Ok(false);
    };
    let (roll, success) = if state.encounter.disposition == Disposition::Friendly {
        (None, true)
    } else {
        let spec = CheckSpec {
            skill: None,
            ability: Ability::Dexterity,
            mode: RollMode::Normal,
        };
        let roll = checks::roll(world, data, runner, spec, roller, events)?;
        let success = roll.total >= dc;
        (Some(roll), success)
    };
    events.push(Event::Check {
        actor: ActorRef::Member(world.party.members[runner].id),
        kind: CheckKind::Flee,
        roll,
        dc,
        success,
    });
    Ok(success)
}

/// The run difficulty for a disposition (rules table `run_dc`).
#[must_use]
pub fn run_dc(data: &Data, disposition: Disposition) -> i64 {
    data.rules
        .table("run_dc")
        .and_then(|t| t.get(disposition.index()).copied())
        .unwrap_or(10)
}

/// Advance to the next entry, ending the round at the end of the order.
fn step_current(
    world: &mut World,
    data: &Data,
    state: &mut CombatState,
    roller: &mut Roller,
    events: &mut Told,
) -> Result<(), RuleError> {
    // A turn is over: what follows is nobody's in particular (the round's end, a death save)
    // until a stack takes its turn or a member's command comes.
    events.acting(Actor::Party);
    state.current = state.current.saturating_add(1);
    if usize::from(state.current) >= state.order.len() {
        end_of_round(world, data, state, roller, events)?;
        state.current = 0;
    }
    Ok(())
}

/// After an edit: nothing if the fight still waits on a member who can act and is not over;
/// otherwise the loop, exactly as after a member action.
pub(crate) fn settle(
    world: &mut World,
    data: &Data,
    state: &mut CombatState,
    roller: &mut Roller,
    events: &mut Told,
) -> Result<bool, RuleError> {
    let waits = matches!(
        state.current_actor(),
        Some(ActorRef::Member(id)) if member_acts(state, world, data, id)
    );
    if waits && state.outcome(&world.party, data).is_none() {
        return Ok(false);
    }
    run_until_member(world, data, state, roller, events)
}

/// Monster turns until a member can act (`false`) or the fight ends (`true`). Every pass
/// advances the order, a round with no member action ends with round processing, and a
/// party that cannot fight at all is a defeat, so the loop terminates.
pub(crate) fn run_until_member(
    world: &mut World,
    data: &Data,
    state: &mut CombatState,
    roller: &mut Roller,
    events: &mut Told,
) -> Result<bool, RuleError> {
    loop {
        if let Some(outcome) = state.outcome(&world.party, data) {
            finish(world, data, state, outcome, events);
            return Ok(true);
        }
        let Some(actor) = state.current_actor() else {
            finish(world, data, state, CombatOutcome::Defeat, events);
            return Ok(true);
        };
        match actor {
            ActorRef::Member(id) => {
                if member_acts(state, world, data, id) {
                    effects::clear_next_turn(world, data, Some(id), EffectEnd::TurnBegan, events);
                    budget::begin_member_turn(world, data, state, id, roller)?;
                    if state.struck == Some(id) {
                        // The strike that opened the fight was this turn's action.
                        state.struck = None;
                        state.budget.actions = state.budget.actions.saturating_sub(1);
                    }
                    events.push(Event::Turn { actor });
                    return Ok(false);
                }
            }
            ActorRef::Stack(i) => {
                if stack_acts(state, i) {
                    monster_cast::drop_shields(state, i);
                    budget::refresh_reactions(world, data, state, actor, roller)?;
                    events.push(Event::Turn { actor });
                    events.acting(Actor::Foe(i));
                    resolve::monster_turn(world, data, state, i, roller, events)?;
                }
            }
            ActorRef::Monster { .. } => {}
        }
        step_current(world, data, state, roller, events)?;
    }
}

fn member_acts(state: &CombatState, world: &World, data: &Data, id: CharacterId) -> bool {
    let surprised = state.round == 1 && state.surprised == Surprise::Party;
    !surprised
        && world
            .party
            .members
            .iter()
            .any(|m| m.id == id && can_fight(m, data))
}

fn stack_acts(state: &CombatState, stack: u8) -> bool {
    let surprised = state.round == 1 && state.surprised == Surprise::Monsters;
    !surprised
        && state
            .encounter
            .stacks
            .get(usize::from(stack))
            .is_some_and(|s| s.alive())
}

/// Death saves for members lying at zero, dodges end, the clock moves, the next round.
fn end_of_round(
    world: &mut World,
    data: &Data,
    state: &mut CombatState,
    roller: &mut Roller,
    events: &mut Told,
) -> Result<(), RuleError> {
    for index in 0..world.party.members.len() {
        let member = &world.party.members[index];
        if member.is_down() && !super::state::is_dead(member, data) && !member.death_saves.stable {
            resolve::death_save_member(world, data, index, roller, events)?;
        }
    }
    state.dodging.clear();
    state.advanced = 0;
    let minutes = data
        .rules
        .value("combat_round_minutes")
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(DEFAULT_ROUND_MINUTES);
    advance(world, data, minutes, events);
    state.round = state.round.saturating_add(1);
    events.push(Event::RoundStarted { round: state.round });
    Ok(())
}

/// The party fell to something outside the fight's own turns (a trap's harm): the fight it
/// was in is lost.
pub(crate) fn lost(world: &mut World, data: &Data, events: &mut Told) {
    if !matches!(world.mode, Mode::Combat(_)) {
        return;
    }
    if let Mode::Combat(state) = core::mem::replace(&mut world.mode, Mode::Explore) {
        finish(world, data, &state, CombatOutcome::Defeat, events);
    }
}

/// Experience and gold on victory, the retreat on flight, permadeath, and back to exploring.
fn finish(
    world: &mut World,
    data: &Data,
    state: &CombatState,
    outcome: CombatOutcome,
    events: &mut Told,
) {
    // The end of a fight is the party's, whoever struck last.
    events.acting(Actor::Party);
    let (mut xp, mut gold, mut loot) = (0, 0, Vec::new());
    match outcome {
        CombatOutcome::Victory => {
            xp = award_xp(world, data, state, events);
            gold = state.gold;
            world.party.gain(gold, events);
            ground::lay(world, data, &state.loot, events);
            loot = Loot::of(data, &state.loot);
            clear_once(world, data, &state.encounter.source, events);
        }
        CombatOutcome::Fled => retreat(world, data, state.encounter.retreat, events),
        CombatOutcome::Defeat => {}
    }
    effects::clear_next_turn(world, data, None, EffectEnd::FightOver, events);
    let fallen = resolve::bury(world, data, events);
    events.did(Act::FightEnded { outcome });
    events.push(Event::CombatEnded {
        outcome,
        xp,
        gold,
        fallen,
        loot,
    });
    world.bus.unsubscribe(Topic::Battle, Subscriber::Reactions);
    world.mode = Mode::Explore;
}

/// The monsters' experience for every individual killed, split equally among the members
/// who are not dead, rounded down; each gets the share.
fn award_xp(world: &mut World, data: &Data, state: &CombatState, events: &mut Told) -> u32 {
    let total: u32 = state
        .encounter
        .stacks
        .iter()
        .map(|s| {
            let each = data.monsters.get(&s.monster).map_or(0, |m| m.xp);
            each.saturating_mul(u32::from(s.initial.saturating_sub(s.count())))
        })
        .fold(0u32, u32::saturating_add);
    let survivors: Vec<usize> = world
        .party
        .members
        .iter()
        .enumerate()
        .filter(|(_, m)| !super::state::is_dead(m, data))
        .map(|(i, _)| i)
        .collect();
    let Ok(count) = u32::try_from(survivors.len()) else {
        return 0;
    };
    if count == 0 {
        return 0;
    }
    let share = total / count;
    for i in survivors {
        let member = &mut world.party.members[i];
        let had = member.xp;
        member.xp = member.xp.saturating_add(share);
        if member.xp != had {
            events.did(Act::Experience {
                member: member.id,
                by: i64::from(member.xp) - i64::from(had),
            });
        }
    }
    share
}
