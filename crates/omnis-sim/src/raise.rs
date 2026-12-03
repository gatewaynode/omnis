//! Deeds on the bus (universal hooks, step 4; `tasks/plans/actions-on-the-bus.md`, B2): once a
//! command's rules have run, each of its deeds that anyone hears is raised as a signal on the
//! topic of what it was done to, and heard there and outward ([`within`]). A deed nobody hears
//! costs the look along its chain of topics and no more, and is not counted against the bus's
//! budget.
//!
//! Who answers a deed is a pack's hooks (`hooks.rs`, step 5): the saved subscribers (time's
//! reconciliation, a fight's reactions) hear a deed and do nothing.

use crate::bus::{self, Bus, Host, Signal, Subscriber, Topic, topic_of};
use crate::deed::Told;
use crate::event::Event;
use crate::hooks::Source;
use crate::world::World;
use alloc::vec::Vec;
use omnis_core::MapId;
use omnis_data::{Data, Phase};
use omnis_rules::RuleError;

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

/// The world after a command's rules, as the host of one of its deeds.
struct After<'a> {
    world: &'a mut World,
    data: &'a Data,
    /// What the command has told and done so far; a hook that answers adds to both.
    told: &'a mut Told,
    /// Where the party stood when the command began.
    at: MapId,
    /// What the deed's hearing began at.
    source: Source,
    /// The first rule that failed in a hook's answer: the command's rejection.
    failed: Option<RuleError>,
}

impl Host for After<'_> {
    type Signal = Signal;
    type Subscriber = Subscriber;
    /// Nothing is asked once a thing is done: the asking is `hooks::Before`'s.
    type Refusal = core::convert::Infallible;

    fn bus(&self) -> &Bus {
        &self.world.bus
    }

    fn deliver(&mut self, to: Subscriber, signal: &Signal, _raised: &mut Vec<Signal>) {
        match (to, signal) {
            (Subscriber::Hook(hook), Signal::Deed { deed, .. }) => {
                let (world, told) = (&mut *self.world, &mut *self.told);
                if self.failed.is_none() {
                    let done = crate::hooks::fire(world, self.data, hook, Phase::After, deed, told);
                    self.failed = done.err();
                }
            }
            // Time reconciles on a region entered and reactions answer a fight's moments, each
            // through its own host; a deed is nothing to either.
            (Subscriber::Reconcile | Subscriber::Reactions | Subscriber::Hook(_), _) => {}
        }
    }

    fn parent(&self, topic: &Topic) -> Option<Topic> {
        within(self.data, self.at, topic, self.source.thing.as_ref())
    }

    fn subscribers(&self, topic: &Topic) -> Vec<Subscriber> {
        let mut all = self.world.bus.subscribers(topic.clone()).to_vec();
        let hooks = crate::hooks::listening(self.world, self.data, topic, &self.source);
        all.extend(hooks);
        all
    }
}

/// Who hears a deed raised on `topic`, in call order, with the party standing in `at`: on each
/// topic of its chain the saved subscribers, then the hooks the data declares there.
#[must_use]
pub fn hearers(world: &World, data: &Data, at: MapId, topic: Topic) -> Vec<Subscriber> {
    let source = Source::at(&topic);
    hearers_of(world, data, at, topic, &source)
}

/// [`hearers`] of a deed whose hearing began at `source`: the item or condition a member's deed
/// is about hears it too.
#[must_use]
pub fn hearers_of(
    world: &World,
    data: &Data,
    at: MapId,
    topic: Topic,
    source: &Source,
) -> Vec<Subscriber> {
    let mut heard: Vec<Subscriber> = Vec::new();
    for topic in chain(data, at, topic) {
        let saved = world.bus.subscribers(topic.clone()).iter().copied();
        let hooks = crate::hooks::listening(world, data, &topic, source);
        for subscriber in saved.chain(hooks) {
            if !heard.contains(&subscriber) {
                heard.push(subscriber);
            }
        }
    }
    heard
}

/// Raise the deeds of a command that began with the party in `at`, in order, and the deeds
/// their hearing makes after them: each one that is heard is answered by its during-hooks,
/// then delivered on the bus, where its after-hooks answer.
///
/// The deeds a hook makes join the command's own and are heard one deeper than the deed it
/// answered. A hook's deed deeper than the bus's depth, or past the bus's count of them heard
/// in one command, is done but not heard: those are counted and told (`SignalsDropped`), so a
/// pack's hooks that set each other off end.
///
/// # Errors
///
/// The rule that failed in a hook's harm (a pack's rule slot): the command is rejected whole.
pub(crate) fn after(
    world: &mut World,
    data: &Data,
    at: MapId,
    told: &mut Told,
) -> Result<(), RuleError> {
    let mut depths: Vec<u8> = alloc::vec![0; told.deeds.len()];
    let (mut heard_made, mut dropped) = (0_u32, 0_u32);
    let mut next = 0;
    while let Some(deed) = told.deeds.get(next).cloned() {
        let depth = depths.get(next).copied().unwrap_or(0);
        next += 1;
        let topic = topic_of(&deed.act, at);
        let source = Source::of(&deed.act, &topic);
        let heard = hearers_of(world, data, at, topic, &source);
        if heard.is_empty() {
            continue;
        }
        // The command's own deeds are always heard; the bounds are on what hooks set off.
        let made = depth > 0;
        if depth > bus::MAX_DEPTH || (made && heard_made >= bus::MAX_SIGNALS) {
            dropped = dropped.saturating_add(1);
            continue;
        }
        heard_made += u32::from(made);
        for subscriber in &heard {
            if let Subscriber::Hook(hook) = subscriber {
                crate::hooks::fire(world, data, *hook, Phase::During, &deed, told)?;
            }
        }
        let mut host = After {
            world: &mut *world,
            data,
            told: &mut *told,
            at,
            source,
            failed: None,
        };
        let signal = Signal::Deed { deed, map: at };
        dropped = dropped.saturating_add(bus::drain(&mut host, alloc::vec![signal]));
        if let Some(rule) = host.failed {
            return Err(rule);
        }
        depths.resize(told.deeds.len(), depth.saturating_add(1));
    }
    if dropped > 0 {
        told.push(Event::SignalsDropped { count: dropped });
    }
    Ok(())
}
