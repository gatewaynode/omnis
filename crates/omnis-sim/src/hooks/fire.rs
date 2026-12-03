//! A hook that answers a deed done (universal hooks, step 5.3): a during-hook and an after-hook
//! do their effects once the deed is done, the during-hooks of a deed first (`raise::after`).
//! What a hook does is told and raised as any writer's is, after its own `HookFired` and
//! `Hooked`; the deeds it makes are heard in their turn, one deeper.
//!
//! A hook answers a use that succeeded, never a failed try. It answers in the map the party
//! stands in. One marked `once` is spent as it answers, with its thing or its map.
//!
//! A hook's harm is `harm.rs`'s; a rule that fails in it fails the command.
//!
//! What a hook reaches for in its map (`Raise`) is done as the party's own hand would do it:
//! another thing's use and a door are asked of those who hear them first, and a refusal is
//! told (`HookRefused`) and leaves nothing of that reach behind. A reach for what is already
//! so (a door open, a thing in the state) does nothing and tells nothing.

use super::{Carrier, HookOwner, HookRef, answers, before_door, find, member};
use crate::apply::{door_broken, toggle_door};
use crate::command::Rejection;
use crate::deed::{Act, Bearer, Deed, Thing, Told};
use crate::event::Event;
use crate::objects;
use crate::world::World;
use alloc::boxed::Box;
use omnis_core::Position;
use omnis_data::{Data, Hook, HookEffect, ObjectEffect, Phase, Raise};
use omnis_rules::RuleError;

/// Whether the hook `at` is marked `once` and has answered: its thing's mark, its map's when
/// a cell's, its bearer's when a member's.
fn spent(world: &World, data: &Data, at: HookRef, hook: &Hook, carrier: Carrier) -> bool {
    let state = world.maps.get(&at.map);
    hook.once
        && match carrier {
            Carrier::Thing(_, placement) => state
                .and_then(|s| s.objects.get(&placement.id))
                .is_some_and(|s| s.hooked.contains(&hook.id)),
            Carrier::Cell(_) => state.is_some_and(|s| s.hooked.contains(&hook.id)),
            Carrier::Member(bearer) => member::spent(world, data, at.owner, bearer, &hook.id),
        }
}

/// Let the hook `at` answer `deed` if it is of `phase` and answers it now: mark it when it
/// answers once, tell that it fired, and do what it does.
pub(crate) fn fire(
    world: &mut World,
    data: &Data,
    at: HookRef,
    phase: Phase,
    deed: &Deed,
    told: &mut Told,
) -> Result<(), RuleError> {
    let Some((hook, carrier)) = find(data, at) else {
        return Ok(());
    };
    let (bearer, member) = (carrier.thing(), carrier.member());
    let failed = matches!(deed.act, Act::Use { success: false, .. });
    if hook.phase != phase || failed || at.map != world.position.map {
        return Ok(());
    }
    if spent(world, data, at, hook, carrier) || !answers(world, data, at, &deed.act) {
        return Ok(());
    }
    let id = hook.id.clone();
    if hook.once {
        match carrier {
            Carrier::Thing(_, placement) => objects::edit(world, at.map, &placement.id, |s| {
                s.hooked.insert(id.clone());
            }),
            Carrier::Cell(_) => {
                world.map_state(at.map).hooked.insert(id.clone());
            }
            Carrier::Member(bearer) => member::mark(world, data, at.owner, bearer, &id),
        }
    }
    let object = bearer.map(|p| p.id.clone());
    told.push(Event::HookFired {
        object: object.clone(),
        hook: id.clone(),
        member,
    });
    let bearer_of = match (at.owner, member) {
        (_, Some(member)) => Bearer::Member { member },
        (HookOwner::Cell(level, x, y), None) => Bearer::Cell {
            map: at.map,
            level,
            x,
            y,
        },
        (_, None) => Bearer::Thing(Thing::of(at.map, object.as_deref().unwrap_or_default())),
    };
    told.did(Act::Hooked {
        bearer: bearer_of,
        hook: id,
    });
    for effect in &hook.then {
        match effect {
            HookEffect::Raise(raise) => {
                let (events, deeds) = (told.events.len(), told.deeds.len());
                if let Err(why) = reach(world, data, at, raise, told) {
                    told.events.truncate(events);
                    told.deeds.truncate(deeds);
                    told.push(Event::HookRefused {
                        object: object.clone(),
                        hook: hook.id.clone(),
                        why: Box::new(why),
                        member,
                    });
                }
            }
            HookEffect::Harm { .. } => super::harm::spring(world, data, effect, member, told)?,
            HookEffect::Heal { dice, whom } => {
                super::boon::heal(world, data, *dice, *whom, member, told)?;
            }
            HookEffect::Condition { id, set, whom } => {
                super::boon::condition(world, data, (id, *set), *whom, member, told);
            }
            // A before-hook's answers are `judge`'s.
            HookEffect::Refuse(_) | HookEffect::Rewrite(_) => {}
            other => match (other.as_object(), bearer) {
                (Some(effect), Some(placement)) => {
                    objects::effect_of(world, data, at.map, placement, &effect, told);
                }
                (Some(ObjectEffect::Message(key)), None) => told.push(Event::HookMessage {
                    hook: hook.id.clone(),
                    key,
                    member,
                }),
                (Some(effect), None) => objects::free_effect(world, data, &effect, told),
                (None, _) => {}
            },
        }
    }
    Ok(())
}

/// Do what a hook reaches for in its map, or say why it may not be done.
fn reach(
    world: &mut World,
    data: &Data,
    at: HookRef,
    raise: &Raise,
    told: &mut Told,
) -> Result<(), Rejection> {
    let Some(map) = data.maps.get(&at.map) else {
        return Ok(());
    };
    let standing = |world: &World, id: &str| {
        let placed = map.objects.iter().find(|p| p.id == id);
        placed.filter(|p| !objects::removed(world, at.map, p))
    };
    match raise {
        Raise::SetState { thing, state } => {
            if let Some(placement) = standing(world, thing)
                && objects::state_of(world, at.map, placement) != state
            {
                let effect = ObjectEffect::SetState(state.clone());
                objects::effect_of(world, data, at.map, placement, &effect, told);
            }
        }
        Raise::Door {
            level,
            x,
            y,
            facing,
            open,
        } => {
            let edge = Position {
                map: at.map,
                level: *level,
                x: *x,
                y: *y,
                facing: *facing,
            };
            let door = map
                .cell(*level, *x, *y)
                .is_some_and(|c| c.doors.has(*facing));
            let state = world.maps.get(&at.map);
            let is = state.is_some_and(|s| s.door_open(*level, *x, *y, *facing));
            if door && is != *open && !door_broken(world, edge) {
                before_door(world, data, edge)?;
                toggle_door(world, data, edge, told);
            }
        }
        Raise::Use { thing, verb } => {
            if let Some(placement) = standing(world, thing) {
                let (index, interaction) = objects::pick(world, data, placement, &[*verb])?;
                objects::perform(world, data, placement, index, interaction, told)?;
            }
        }
    }
    Ok(())
}
