//! The Omnis signal bus (ARCHITECTURE.md §4.8, A16): one system raises a signal on a topic and
//! every subscriber of that topic is called, in the order it subscribed. Subscriptions are data
//! (values the host matches to a handler), so a save holds them and a replay calls them in the
//! same order; nothing here is a closure. Delivery is synchronous: [`drain`] runs to the end
//! before the raising code goes on, and a signal raised during delivery is queued one level
//! deeper. Past [`MAX_DEPTH`] or [`MAX_SIGNALS`] the rest of the queue is dropped and counted,
//! never a panic.
//!
//! Before a thing is done its signal can be asked about ([`ask`]; owner, 2026-11-28: "Before
//! hooks may refuse or rewrite"): each subscriber answers with a [`Verdict`], the first refusal
//! ends it, and a rewrite stands for those asked after. A topic may lie within another
//! ([`Host::parent`]): a signal is heard on its own topic first, then outward.
//!
//! This crate is the mechanism only. The topics, subscribers and signals are the user's
//! vocabulary (`omnis-sim/src/bus.rs`), so a new topic never changes this crate.
//!
//! No external crate was taken (survey 2026-10-05): the candidates were thread or async
//! channels, kept closures that cannot be saved, or were abandoned.
//!
//! Simulation crate rules (CLAUDE.md, ARCHITECTURE.md §11): `no_std`, integers only, ordered
//! collections only, no Bevy, no wall clock, no threads, no I/O.
#![no_std]
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]
#![warn(missing_docs)]

extern crate alloc;

use alloc::collections::{BTreeMap, VecDeque};
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

/// The deepest a raised signal may be: a signal raised by a delivery four deep is still
/// delivered, one raised five deep is dropped.
pub const MAX_DEPTH: u8 = 4;

/// The most signals one drain delivers.
pub const MAX_SIGNALS: u32 = 64;

/// A signal: what happened, and the topic it is raised on.
pub trait Signal {
    /// What a signal can be about.
    type Topic: Ord + Clone;
    /// The topic this signal is raised on.
    fn topic(&self) -> Self::Topic;
}

/// The subscriptions, by topic, in call order. Saved with the world.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(bound(
    serialize = "T: Serialize, S: Serialize",
    deserialize = "T: Ord + Deserialize<'de>, S: Deserialize<'de>"
))]
pub struct Bus<T, S> {
    subs: BTreeMap<T, Vec<S>>,
}

impl<T, S> Default for Bus<T, S> {
    fn default() -> Self {
        Bus {
            subs: BTreeMap::new(),
        }
    }
}

impl<T: Ord, S: Copy + Eq> Bus<T, S> {
    /// Add `subscriber` to `topic` after those already there; a second subscription is ignored.
    pub fn subscribe(&mut self, topic: T, subscriber: S) {
        let list = self.subs.entry(topic).or_default();
        if !list.contains(&subscriber) {
            list.push(subscriber);
        }
    }

    /// Remove `subscriber` from `topic`; the others keep their order.
    pub fn unsubscribe(&mut self, topic: T, subscriber: S) {
        if let Some(list) = self.subs.get_mut(&topic) {
            list.retain(|s| *s != subscriber);
            if list.is_empty() {
                self.subs.remove(&topic);
            }
        }
    }

    /// Keep only the topics `keep` accepts, each with its subscribers in order.
    pub fn retain(&mut self, mut keep: impl FnMut(&T) -> bool) {
        self.subs.retain(|topic, _| keep(topic));
    }

    /// Whether nobody is subscribed to anything.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.subs.is_empty()
    }

    /// The subscribers of `topic`, in call order.
    #[must_use]
    pub fn subscribers(&self, topic: T) -> &[S] {
        self.subs.get(&topic).map_or(&[], Vec::as_slice)
    }
}

/// What a subscriber answers when it is asked about a signal before the thing is done
/// ([`ask`]): let it be, stop it with a reason, or put another signal in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict<S, R> {
    /// Let it be.
    Pass,
    /// Stop it: no later subscriber is asked and nothing is done.
    Refuse(R),
    /// This signal stands in its place; later subscribers are asked about it.
    Rewrite(S),
}

/// What a drain or an ask needs from its caller: the subscriptions, and a handler for each
/// subscriber.
pub trait Host {
    /// The signals it carries.
    type Signal: Signal;
    /// Who listens.
    type Subscriber: Copy + Eq;
    /// Why a subscriber stops a signal it is asked about.
    type Refusal;
    /// The subscriptions.
    fn bus(&self) -> &Bus<<Self::Signal as Signal>::Topic, Self::Subscriber>;
    /// Call `to` with `signal`; anything it raises goes in `raised`, in order.
    fn deliver(
        &mut self,
        to: Self::Subscriber,
        signal: &Self::Signal,
        raised: &mut Vec<Self::Signal>,
    );
    /// Ask `to` about `signal` before the thing is done. Nothing may change here: an ask that
    /// ends in a refusal must leave no trace. The default lets everything be.
    fn judge(
        &mut self,
        _to: Self::Subscriber,
        _signal: &Self::Signal,
    ) -> Verdict<Self::Signal, Self::Refusal> {
        Verdict::Pass
    }
    /// The topic `topic` lies within (a thing in its cell, a cell in its map), if any: its
    /// subscribers hear the signal after `topic`'s own. The default is a flat set of topics.
    fn parent(
        &self,
        _topic: &<Self::Signal as Signal>::Topic,
    ) -> Option<<Self::Signal as Signal>::Topic> {
        None
    }
    /// Who listens on exactly `topic`, in call order: the saved subscriptions. A host with
    /// listeners that are not saved (declared by data) adds them after these.
    fn subscribers(&self, topic: &<Self::Signal as Signal>::Topic) -> Vec<Self::Subscriber> {
        self.bus().subscribers(topic.clone()).to_vec()
    }
}

/// The longest chain of topics a signal is heard on: its own and seven it lies within.
pub const MAX_CHAIN: usize = 8;

/// Everyone who hears a signal on `topic`: its own subscribers, then those of each topic it
/// lies within, the most specific first and at most [`MAX_CHAIN`] topics. One who subscribed at
/// two levels is called once, at the most specific.
pub fn listeners<H: Host>(host: &H, topic: <H::Signal as Signal>::Topic) -> Vec<H::Subscriber> {
    let mut heard: Vec<H::Subscriber> = Vec::new();
    let mut at = Some(topic);
    for _ in 0..MAX_CHAIN {
        let Some(topic) = at else { break };
        for subscriber in host.subscribers(&topic) {
            if !heard.contains(&subscriber) {
                heard.push(subscriber);
            }
        }
        at = host.parent(&topic);
    }
    heard
}

/// Deliver `signals` and everything they raise, first in first out. Returns how many signals
/// were dropped at a limit (0 when every one was delivered).
pub fn drain<H: Host>(host: &mut H, signals: Vec<H::Signal>) -> u32 {
    let mut queue: VecDeque<(H::Signal, u8)> = signals.into_iter().map(|s| (s, 0)).collect();
    let mut delivered = 0_u32;
    while let Some((signal, depth)) = queue.pop_front() {
        if depth > MAX_DEPTH || delivered >= MAX_SIGNALS {
            let rest = u32::try_from(queue.len()).unwrap_or(u32::MAX);
            return rest.saturating_add(1);
        }
        delivered += 1;
        for to in listeners(host, signal.topic()) {
            let mut raised = Vec::new();
            host.deliver(to, &signal, &mut raised);
            queue.extend(raised.into_iter().map(|s| (s, depth + 1)));
        }
    }
    0
}

/// What an ask came to: the signal as it stands, and how many rewrites were not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked<S> {
    /// The signal to act on: the one asked about, or what the subscribers put in its place.
    pub signal: S,
    /// Rewrites offered in the second round, which takes none (0 when all were taken).
    pub ignored: u32,
}

/// Ask everyone who hears `signal` whether it may be done, before it is. Each is called in
/// order with the signal as it then stands: a pass goes on, a refusal ends the ask with its
/// reason, a rewrite puts another signal in its place for those asked after.
///
/// When the rewrites moved the signal to another topic, those who hear that topic are asked
/// once more about the signal as it now stands, and may refuse it; a rewrite they offer is not
/// taken, and is counted. So an ask ends after two rounds whatever the subscribers answer.
///
/// # Errors
/// The first refusal.
pub fn ask<H: Host>(host: &mut H, signal: H::Signal) -> Result<Asked<H::Signal>, H::Refusal>
where
    <H::Signal as Signal>::Topic: PartialEq,
{
    let asked = signal.topic();
    let mut signal = signal;
    for to in listeners(host, asked.clone()) {
        match host.judge(to, &signal) {
            Verdict::Pass => {}
            Verdict::Refuse(reason) => return Err(reason),
            Verdict::Rewrite(other) => signal = other,
        }
    }
    let mut ignored = 0_u32;
    if signal.topic() != asked {
        for to in listeners(host, signal.topic()) {
            match host.judge(to, &signal) {
                Verdict::Pass => {}
                Verdict::Refuse(reason) => return Err(reason),
                Verdict::Rewrite(_) => ignored = ignored.saturating_add(1),
            }
        }
    }
    Ok(Asked { signal, ignored })
}

#[cfg(test)]
mod tests;
