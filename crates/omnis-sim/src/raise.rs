//! Deeds on the bus (universal hooks, step 4; `tasks/plans/actions-on-the-bus.md`, B2): once a
//! command's rules have run, each of its deeds that anyone hears is raised as a signal on the
//! topic of what it was done to, and heard there and outward ([`within`]). A deed nobody hears
//! costs the look along its chain of topics and no more, and is not counted against the bus's
//! budget.
//!
//! Who can answer a deed is the next step's (a pack's hooks, step 5): the subscribers there are
//! today (time's reconciliation, a fight's reactions) hear a deed and do nothing.

use crate::bus::{self, Bus, Host, Signal, Subscriber, Topic, topic_of};
use crate::deed::Told;
use crate::event::Event;
use crate::world::World;
use alloc::vec::Vec;
use omnis_core::MapId;
use omnis_data::Data;

/// The topic `topic` lies within, with the party standing in `at`: a thing in its kind, a kind's
/// thing in its cell, a cell and a door in their map, a map in its region, a member in the map
/// the party stands in. A region and the fight lie within nothing.
///
/// A thing's kind is heard before its cell, so the step from a kind onward needs the thing:
/// `of` is the thing the chain began at, when it began at one.
#[must_use]
pub fn within(
    data: &Data,
    at: MapId,
    topic: &Topic,
    of: Option<&crate::deed::Thing>,
) -> Option<Topic> {
    let placed = |thing: &crate::deed::Thing| {
        let map = data.maps.get(&thing.map)?;
        map.objects.iter().find(|p| p.id == thing.id)
    };
    match topic {
        Topic::Thing(thing) => Some(match placed(thing) {
            Some(p) => Topic::Kind(p.kind),
            None => Topic::Map(thing.map),
        }),
        Topic::Kind(_) => {
            let thing = of?;
            Some(match placed(thing) {
                Some(p) => Topic::Cell {
                    map: thing.map,
                    level: p.level,
                    x: p.x,
                    y: p.y,
                },
                None => Topic::Map(thing.map),
            })
        }
        Topic::Edge(edge) => Some(Topic::Cell {
            map: edge.map,
            level: edge.level,
            x: edge.x,
            y: edge.y,
        }),
        Topic::Cell { map, .. } => Some(Topic::Map(*map)),
        Topic::Member(_) => Some(Topic::Map(at)),
        Topic::Map(map) => data.maps.get(map).map(|m| Topic::Region(m.region)),
        Topic::Region(_) | Topic::Battle => None,
    }
}

/// Every topic a signal raised on `topic` is heard on, the most specific first.
#[must_use]
pub fn chain(data: &Data, at: MapId, topic: Topic) -> Vec<Topic> {
    let of = match &topic {
        Topic::Thing(thing) => Some(thing.clone()),
        _ => None,
    };
    let mut topics = Vec::new();
    let mut next = Some(topic);
    while let Some(topic) = next {
        if topics.len() >= omnis_bus::MAX_CHAIN {
            break;
        }
        next = within(data, at, &topic, of.as_ref());
        topics.push(topic);
    }
    topics
}

/// The world after a command's rules, as the host of its deeds.
struct After<'a> {
    world: &'a mut World,
    data: &'a Data,
    /// Where the party stood when the command began.
    at: MapId,
    /// The thing the signal being delivered was raised on, for the step from its kind onward.
    of: Option<crate::deed::Thing>,
}

impl Host for After<'_> {
    type Signal = Signal;
    type Subscriber = Subscriber;
    /// Nothing is asked of these subscribers yet (universal hooks, step 5).
    type Refusal = core::convert::Infallible;

    fn bus(&self) -> &Bus {
        &self.world.bus
    }

    fn deliver(&mut self, to: Subscriber, _signal: &Signal, _raised: &mut Vec<Signal>) {
        match to {
            // Time reconciles on a region entered and reactions answer a fight's moments, each
            // through its own host; a deed is nothing to either.
            Subscriber::Reconcile | Subscriber::Reactions | Subscriber::Hook(_) => {}
        }
    }

    fn parent(&self, topic: &Topic) -> Option<Topic> {
        within(self.data, self.at, topic, self.of.as_ref())
    }
}

/// Who hears a deed raised on `topic`, in call order, with the party standing in `at`.
#[must_use]
pub fn hearers(world: &World, data: &Data, at: MapId, topic: Topic) -> Vec<Subscriber> {
    let mut heard: Vec<Subscriber> = Vec::new();
    for topic in chain(data, at, topic) {
        for subscriber in world.bus.subscribers(topic) {
            if !heard.contains(subscriber) {
                heard.push(*subscriber);
            }
        }
    }
    heard
}

/// Raise the deeds of a command that began with the party in `at`: each one that is heard, in
/// order, and whatever the hearing raises. Signals dropped at the bus's limits are told.
pub(crate) fn after(world: &mut World, data: &Data, at: MapId, told: &mut Told) {
    if world.bus.is_empty() {
        return;
    }
    let mut dropped = 0_u32;
    let mut next = 0;
    while let Some(deed) = told.deeds.get(next).cloned() {
        next += 1;
        let topic = topic_of(&deed.act, at);
        if hearers(world, data, at, topic.clone()).is_empty() {
            continue;
        }
        let of = match topic {
            Topic::Thing(thing) => Some(thing),
            _ => None,
        };
        let mut host = After {
            world: &mut *world,
            data,
            at,
            of,
        };
        let signal = Signal::Deed { deed, map: at };
        dropped = dropped.saturating_add(bus::drain(&mut host, alloc::vec![signal]));
    }
    if dropped > 0 {
        told.push(Event::SignalsDropped { count: dropped });
    }
}
