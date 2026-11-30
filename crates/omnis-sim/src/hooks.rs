//! Hooks (universal hooks, step 5; `tasks/plans/hooks-on-things.md`): what a pack declares a
//! thing or a bare cell does when something is done to it (`omnis_data::hook`). A hook is a
//! subscriber that is never saved: who listens on a topic is worked out from the data
//! ([`listening`]) and added after the saved subscriptions.
//!
//! What a hook does once a deed is done is `fire.rs`. This file is the asking, before a thing is done: a step into a cell, a use of a thing and a
//! door opened or shut are each asked of the hooks that hear them, with nothing changed. A
//! before-hook that answers refuses with its reason ([`Rejection::Hook`]) or puts another
//! landing in the step's place. Whether a hook answers is decided when it is asked: it must be
//! about its own thing or cell, its thing neither taken away nor broken and in the hook's
//! state, and every requirement holding.
//!
//! The deed asked about is the attempt: a `Use` asked about has not been tried, and carries
//! `success: false`.

mod fire;
mod harm;

pub(crate) use fire::fire;

use crate::bus::{Bus, Host, Signal, Subscriber, Topic};
use crate::combat::Roller;
use crate::command::Rejection;
use crate::deed::{Act, Actor, Deed, Edge, Thing};
use crate::objects;
use crate::world::World;
use alloc::vec::Vec;
use omnis_bus::Verdict;
use omnis_core::{Facing, Level, MapId, Position};
use omnis_data::placement::ResolvedPlacement;
use omnis_data::{Data, Hook, HookEffect, HookOn, MapData, Phase, Rewrite, Verb};

/// What carries a hook, in its map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HookOwner {
    /// The placement in this row of the map's objects: one of its own hooks.
    Thing(u16),
    /// The placement in this row: one of its kind's hooks, as that thing bears it.
    Kind(u16),
    /// A bare cell.
    Cell(Level, u16, u16),
}

/// One hook of the loaded data: its map, what carries it, and its place in that owner's list.
/// It names data, so it is worked out afresh and never saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HookRef {
    /// The map.
    pub map: MapId,
    /// What carries it.
    pub owner: HookOwner,
    /// Which of the owner's hooks.
    pub index: u8,
}

/// The cell across `edge` from its own.
fn across(edge: &Edge) -> Option<(u16, u16)> {
    let (dx, dy) = edge.facing.delta();
    let x = u16::try_from(i32::from(edge.x) + dx).ok()?;
    let y = u16::try_from(i32::from(edge.y) + dy).ok()?;
    Some((x, y))
}

/// The hooks that listen on exactly `topic`, in call order: a thing's own on the thing, its
/// kind's on the kind (`of` is the thing the chain began at), and on a cell the cell's own and
/// then those of each thing standing in it. A door is heard in the cells on both its sides.
#[must_use]
pub fn listening(data: &Data, topic: &Topic, of: Option<&Thing>) -> Vec<Subscriber> {
    let mut heard = Vec::new();
    let placed = |thing: &Thing| {
        let map = data.maps.get(&thing.map)?;
        let row = map.objects.iter().position(|p| p.id == thing.id)?;
        Some((u16::try_from(row).ok()?, &map.objects[row]))
    };
    let used = |hook: &Hook| matches!(hook.on, HookOn::Use(_));
    match topic {
        Topic::Thing(thing) => {
            if let Some((row, placement)) = placed(thing) {
                list(
                    &mut heard,
                    thing.map,
                    HookOwner::Thing(row),
                    &placement.hooks,
                    used,
                );
            }
        }
        Topic::Kind(kind) => {
            let borne = of.and_then(|thing| Some((thing.map, placed(thing)?)));
            if let Some((map, (row, _))) = borne.filter(|(_, (_, p))| p.kind == *kind)
                && let Some(kind) = data.objects.get(kind)
            {
                list(&mut heard, map, HookOwner::Kind(row), &kind.hooks, used);
            }
        }
        Topic::Cell { map, level, x, y } => standing(&mut heard, data, *map, *level, *x, *y),
        Topic::Edge(edge) => {
            standing(&mut heard, data, edge.map, edge.level, edge.x, edge.y);
            if let Some((x, y)) = across(edge) {
                standing(&mut heard, data, edge.map, edge.level, x, y);
            }
        }
        Topic::Region(_) | Topic::Battle | Topic::Map(_) | Topic::Member(_) => {}
    }
    heard
}

/// Add the hooks of `owner` that `keep` accepts.
fn list(
    heard: &mut Vec<Subscriber>,
    map: MapId,
    owner: HookOwner,
    hooks: &[Hook],
    keep: impl Fn(&Hook) -> bool,
) {
    for (index, hook) in hooks.iter().enumerate() {
        if let Ok(index) = u8::try_from(index)
            && keep(hook)
        {
            heard.push(Subscriber::Hook(HookRef { map, owner, index }));
        }
    }
}

/// The hooks that hear what happens in a cell: its own, then those of the things standing in
/// it that answer an entering or a door.
fn standing(heard: &mut Vec<Subscriber>, data: &Data, map_id: MapId, level: Level, x: u16, y: u16) {
    let Some(map) = data.maps.get(&map_id) else {
        return;
    };
    if let Some(hooks) = map.hooks.get(&(level, x, y)) {
        list(heard, map_id, HookOwner::Cell(level, x, y), hooks, |_| true);
    }
    let here = |hook: &Hook| !matches!(hook.on, HookOn::Use(_));
    for (row, placement) in map.objects_at(level, x, y) {
        list(heard, map_id, HookOwner::Thing(row), &placement.hooks, here);
        if let Some(kind) = data.objects.get(&placement.kind) {
            list(heard, map_id, HookOwner::Kind(row), &kind.hooks, here);
        }
    }
}

/// The hook `at` names, with its map and the thing that bears it (none for a cell's).
fn find(data: &Data, at: HookRef) -> Option<(&Hook, &MapData, Option<&ResolvedPlacement>)> {
    let map = data.maps.get(&at.map)?;
    let index = usize::from(at.index);
    let (hooks, bearer): (&[Hook], _) = match at.owner {
        HookOwner::Thing(row) => {
            let placement = map.objects.get(usize::from(row))?;
            (&placement.hooks, Some(placement))
        }
        HookOwner::Kind(row) => {
            let placement = map.objects.get(usize::from(row))?;
            (&data.objects.get(&placement.kind)?.hooks, Some(placement))
        }
        HookOwner::Cell(level, x, y) => (map.hooks.get(&(level, x, y))?, None),
    };
    Some((hooks.get(index)?, map, bearer))
}

/// Whether the hook `at` answers `act` now: it is about its own thing or cell, its thing is
/// there, whole and in the hook's state, and its requirements hold.
fn answers(world: &World, data: &Data, at: HookRef, act: &Act) -> bool {
    let Some((hook, map, bearer)) = find(data, at) else {
        return false;
    };
    if let Some(placement) = bearer {
        let gone =
            objects::removed(world, at.map, placement) || objects::broken(world, at.map, placement);
        let state = objects::state_of(world, at.map, placement);
        if gone || hook.when_state.as_deref().is_some_and(|s| s != state) {
            return false;
        }
    }
    let here = |level: Level, x: u16, y: u16| match at.owner {
        HookOwner::Cell(l, cx, cy) => (l, cx, cy) == (level, x, y),
        HookOwner::Thing(row) | HookOwner::Kind(row) => {
            map.objects_at(level, x, y).any(|(i, _)| i == row)
        }
    };
    let about = match (hook.on, act) {
        (
            HookOn::Use(verb),
            Act::Use {
                thing, verb: tried, ..
            },
        ) => verb == *tried && bearer.is_some_and(|p| thing.map == at.map && thing.id == p.id),
        (HookOn::Enter, Act::Enter { map, level, x, y }) => *map == at.map && here(*level, *x, *y),
        (HookOn::Door, Act::Door { edge, .. }) => {
            edge.map == at.map
                && (here(edge.level, edge.x, edge.y)
                    || across(edge).is_some_and(|(x, y)| here(edge.level, x, y)))
        }
        _ => false,
    };
    if !about {
        return false;
    }
    let mut roller = Roller::take_stream(world, "object");
    hook.requires
        .iter()
        .all(|requirement| objects::gate(world, data, requirement, &mut roller).is_ok())
}

/// The world while a command is checked, as the host of what is asked: nothing changes here.
struct Before<'a> {
    world: &'a World,
    data: &'a Data,
    /// The thing the ask began at, for the step from its kind onward.
    of: Option<Thing>,
}

impl Host for Before<'_> {
    type Signal = Signal;
    type Subscriber = Subscriber;
    type Refusal = Rejection;

    fn bus(&self) -> &Bus {
        &self.world.bus
    }

    fn deliver(&mut self, _to: Subscriber, _signal: &Signal, _raised: &mut Vec<Signal>) {}

    fn judge(&mut self, to: Subscriber, signal: &Signal) -> Verdict<Signal, Rejection> {
        let (Subscriber::Hook(at), Signal::Deed { deed, map }) = (to, signal) else {
            return Verdict::Pass;
        };
        let Some((hook, _, bearer)) = find(self.data, at) else {
            return Verdict::Pass;
        };
        if hook.phase != Phase::Before || !answers(self.world, self.data, at, &deed.act) {
            return Verdict::Pass;
        }
        match hook.then.first() {
            Some(HookEffect::Refuse(key)) => Verdict::Refuse(Rejection::Hook {
                object: bearer.map(|p| p.id.clone()),
                hook: hook.id.clone(),
                key: key.clone(),
            }),
            Some(HookEffect::Rewrite(Rewrite::Enter { level, x, y })) => {
                let act = Act::Enter {
                    map: at.map,
                    level: *level,
                    x: *x,
                    y: *y,
                };
                let deed = Deed {
                    actor: deed.actor,
                    act,
                };
                Verdict::Rewrite(Signal::Deed { deed, map: *map })
            }
            _ => Verdict::Pass,
        }
    }

    fn parent(&self, topic: &Topic) -> Option<Topic> {
        crate::raise::within(self.data, self.world.position.map, topic, self.of.as_ref())
    }

    fn subscribers(&self, topic: &Topic) -> Vec<Subscriber> {
        let mut all = self.world.bus.subscribers(topic.clone()).to_vec();
        all.extend(listening(self.data, topic, self.of.as_ref()));
        all
    }
}

/// Ask those who hear `act` whether it may be done: the act as it stands after them, or the
/// first refusal.
fn ask(world: &World, data: &Data, act: Act) -> Result<Act, Rejection> {
    let of = match &act {
        Act::Use { thing, .. } => Some(thing.clone()),
        _ => None,
    };
    let mut host = Before { world, data, of };
    let deed = Deed {
        actor: Actor::Party,
        act: act.clone(),
    };
    let map = world.position.map;
    let asked = omnis_bus::ask(&mut host, Signal::Deed { deed, map })?;
    Ok(match asked.signal {
        Signal::Deed { deed, .. } => deed.act,
        _ => act,
    })
}

/// Ask before interaction `index` of `placement`, by `verb`, is tried.
pub(crate) fn before_use(
    world: &World,
    data: &Data,
    placement: &ResolvedPlacement,
    verb: Verb,
    index: u8,
) -> Result<(), Rejection> {
    let thing = Thing::of(world.position.map, &placement.id);
    let act = Act::Use {
        thing,
        verb,
        index,
        success: false,
    };
    ask(world, data, act).map(|_| ())
}

/// Ask before the party comes to stand at `to`: where it comes to stand instead, when a hook
/// puts another cell of the map in its place and that cell can be entered.
pub(crate) fn before_enter(
    world: &World,
    data: &Data,
    to: Position,
) -> Result<Position, Rejection> {
    let act = Act::Enter {
        map: to.map,
        level: to.level,
        x: to.x,
        y: to.y,
    };
    let Act::Enter { map, level, x, y } = ask(world, data, act)? else {
        return Ok(to);
    };
    let ground = data
        .maps
        .get(&map)
        .is_some_and(|m| m.enterable(level, x, y));
    let moved = Position {
        map,
        level,
        x,
        y,
        facing: to.facing,
    };
    Ok(if ground { moved } else { to })
}

/// Ask before the door on the edge `at` faces is opened, or shut when it stands open.
pub(crate) fn before_door(world: &World, data: &Data, at: Position) -> Result<(), Rejection> {
    let state = world.maps.get(&at.map);
    let open = state.is_some_and(|s| s.door_open(at.level, at.x, at.y, at.facing));
    let edge = Edge {
        map: at.map,
        level: at.level,
        x: at.x,
        y: at.y,
        facing: at.facing,
    };
    ask(world, data, Act::Door { edge, open: !open }).map(|_| ())
}

/// Why a hook would refuse a step from `(x, y)` of `level` toward `heading`, if one would: the
/// engine's own ask, for a client that moves the party's picture before it sends the step.
#[must_use]
pub fn step_refused(
    world: &World,
    data: &Data,
    map: MapId,
    level: Level,
    (x, y): (u16, u16),
    heading: Facing,
) -> Option<Rejection> {
    let from = Position {
        map,
        level,
        x,
        y,
        facing: heading,
    };
    let (x, y) = from.neighbour(heading)?;
    before_enter(world, data, from.at(x, y)).err()
}
