//! The mechanism on a vocabulary of its own: places numbered from 0, a fight, two subscribers.

use super::*;
use alloc::vec;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Topic {
    Place(u32),
    Fight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Sub {
    First,
    Second,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sig {
    Entered(u32),
    Cue,
}

impl Signal for Sig {
    type Topic = Topic;
    fn topic(&self) -> Topic {
        match self {
            Sig::Entered(place) => Topic::Place(*place),
            Sig::Cue => Topic::Fight,
        }
    }
}

/// A host that records each call and raises `fan` signals per delivery to `First` on the next
/// place, up to place `stop`.
struct Recorder {
    bus: Bus<Topic, Sub>,
    calls: Vec<(Sub, u32)>,
    fan: u32,
    stop: u32,
}

impl Host for Recorder {
    type Signal = Sig;
    type Subscriber = Sub;
    type Refusal = ();
    fn bus(&self) -> &Bus<Topic, Sub> {
        &self.bus
    }
    fn deliver(&mut self, to: Sub, signal: &Sig, raised: &mut Vec<Sig>) {
        let Sig::Entered(place) = *signal else {
            return;
        };
        self.calls.push((to, place));
        if place < self.stop && to == Sub::First {
            for _ in 0..self.fan {
                raised.push(Sig::Entered(place + 1));
            }
        }
    }
}

fn recorder(fan: u32, stop: u32) -> Recorder {
    let mut bus = Bus::default();
    for place in 0..=8 {
        bus.subscribe(Topic::Place(place), Sub::First);
        bus.subscribe(Topic::Place(place), Sub::Second);
    }
    Recorder {
        bus,
        calls: Vec::new(),
        fan,
        stop,
    }
}

#[test]
fn subscribers_are_called_in_order_and_raises_after_the_signal_that_raised_them() {
    let mut host = recorder(1, 2);
    host.bus.subscribe(Topic::Place(0), Sub::First);
    assert_eq!(drain(&mut host, vec![Sig::Entered(0), Sig::Entered(5)]), 0);
    let (f, s) = (Sub::First, Sub::Second);
    assert_eq!(
        host.calls,
        [
            (f, 0),
            (s, 0),
            (f, 5),
            (s, 5),
            (f, 1),
            (s, 1),
            (f, 2),
            (s, 2)
        ],
        "first in first out; each topic's subscribers in subscription order; a repeat is ignored"
    );
    host.bus.unsubscribe(Topic::Place(5), f);
    host.calls.clear();
    drain(&mut host, vec![Sig::Entered(5), Sig::Entered(7)]);
    assert_eq!(host.calls, [(s, 5), (f, 7), (s, 7)]);
    assert!(host.bus.subscribers(Topic::Fight).is_empty());
}

#[test]
fn the_order_survives_a_save() {
    let mut bus = Bus::default();
    let topic = Topic::Place(3);
    bus.subscribe(topic, Sub::Second);
    bus.subscribe(topic, Sub::First);
    bus.subscribe(Topic::Fight, Sub::Second);
    let text = ron::to_string(&bus).unwrap();
    let back: Bus<Topic, Sub> = ron::from_str(&text).unwrap();
    assert_eq!(back, bus);
    assert_eq!(back.subscribers(topic), [Sub::Second, Sub::First]);
}

#[test]
fn a_chain_deeper_than_the_cap_is_dropped_and_counted() {
    let mut host = recorder(1, 8);
    assert_eq!(
        drain(&mut host, vec![Sig::Entered(0)]),
        1,
        "place 5 is five deep"
    );
    let deepest = host.calls.iter().map(|(_, place)| *place).max();
    assert_eq!(deepest, Some(u32::from(MAX_DEPTH)));
}

#[test]
fn a_fan_past_the_budget_is_dropped_and_counted() {
    let mut host = recorder(3, 8);
    let dropped = drain(&mut host, vec![Sig::Entered(0)]);
    let delivered = host.calls.len() / 2;
    assert_eq!(delivered, MAX_SIGNALS as usize);
    // The first signal and three from each of the 64 delivered; the rest are dropped.
    assert_eq!(dropped, 1 + 3 * MAX_SIGNALS - MAX_SIGNALS);
}

/// A host whose subscriber answers every cue with another: a runaway the depth cap stops.
struct Echo {
    bus: Bus<Topic, Sub>,
    calls: Vec<Sub>,
}

impl Host for Echo {
    type Signal = Sig;
    type Subscriber = Sub;
    type Refusal = ();
    fn bus(&self) -> &Bus<Topic, Sub> {
        &self.bus
    }
    fn deliver(&mut self, to: Sub, signal: &Sig, raised: &mut Vec<Sig>) {
        self.calls.push(to);
        if *signal == Sig::Cue {
            raised.push(Sig::Cue);
        }
    }
}

#[test]
fn a_cue_raised_by_every_answer_stops_at_the_depth_cap() {
    let mut bus = Bus::default();
    bus.subscribe(Topic::Fight, Sub::Second);
    bus.subscribe(Topic::Place(0), Sub::First);
    let mut host = Echo {
        bus,
        calls: Vec::new(),
    };
    assert_eq!(
        drain(&mut host, vec![Sig::Cue]),
        1,
        "the sixth cue is dropped"
    );
    assert_eq!(
        host.calls,
        [Sub::Second; MAX_DEPTH as usize + 1],
        "the cue and four nested answers, and only the fight's subscribers"
    );
}

#[test]
fn retain_keeps_the_topics_it_accepts_in_order() {
    let mut bus = Bus::<Topic, Sub>::default();
    bus.subscribe(Topic::Place(1), Sub::First);
    bus.subscribe(Topic::Fight, Sub::Second);
    bus.subscribe(Topic::Fight, Sub::First);
    bus.retain(|t| *t == Topic::Fight);
    assert_eq!(bus.subscribers(Topic::Place(1)), &[] as &[Sub]);
    assert_eq!(bus.subscribers(Topic::Fight), &[Sub::Second, Sub::First]);
}

/// A host for asking: places lie within the place ten below them (23 in 13 in 3), each
/// subscriber answers by a rule of its own, and every question is recorded.
struct Judge {
    bus: Bus<Topic, Sub>,
    asked: Vec<(Sub, u32)>,
    /// What `First` answers at a place.
    first: fn(u32) -> Verdict<Sig, &'static str>,
    /// What `Second` answers at a place.
    second: fn(u32) -> Verdict<Sig, &'static str>,
    /// Listeners declared apart from the saved subscriptions, heard after them.
    declared: Vec<(Topic, Sub)>,
}

impl Host for Judge {
    type Signal = Sig;
    type Subscriber = Sub;
    type Refusal = &'static str;
    fn bus(&self) -> &Bus<Topic, Sub> {
        &self.bus
    }
    fn deliver(&mut self, to: Sub, signal: &Sig, _raised: &mut Vec<Sig>) {
        if let Sig::Entered(place) = *signal {
            self.asked.push((to, place));
        }
    }
    fn judge(&mut self, to: Sub, signal: &Sig) -> Verdict<Sig, &'static str> {
        let Sig::Entered(place) = *signal else {
            return Verdict::Pass;
        };
        self.asked.push((to, place));
        match to {
            Sub::First => (self.first)(place),
            Sub::Second => (self.second)(place),
        }
    }
    fn parent(&self, topic: &Topic) -> Option<Topic> {
        match topic {
            Topic::Place(place) if *place >= 10 => Some(Topic::Place(place - 10)),
            _ => None,
        }
    }
    fn subscribers(&self, topic: &Topic) -> Vec<Sub> {
        let mut all = self.bus.subscribers(*topic).to_vec();
        all.extend(
            self.declared
                .iter()
                .filter(|(t, _)| t == topic)
                .map(|(_, s)| *s),
        );
        all
    }
}

fn pass(_: u32) -> Verdict<Sig, &'static str> {
    Verdict::Pass
}

fn judge(subs: &[(u32, Sub)]) -> Judge {
    let mut bus = Bus::default();
    for (place, sub) in subs {
        bus.subscribe(Topic::Place(*place), *sub);
    }
    Judge {
        bus,
        asked: Vec::new(),
        first: pass,
        second: pass,
        declared: Vec::new(),
    }
}

const F: Sub = Sub::First;
const S: Sub = Sub::Second;

#[test]
fn an_ask_that_all_pass_gives_the_signal_back_and_asks_in_order() {
    let mut host = judge(&[(1, S), (1, F)]);
    let asked = ask(&mut host, Sig::Entered(1));
    assert_eq!(
        asked,
        Ok(Asked {
            signal: Sig::Entered(1),
            ignored: 0
        })
    );
    assert_eq!(host.asked, [(S, 1), (F, 1)], "in subscription order");
    // No one listening is no one asked, and the signal stands.
    assert_eq!(
        ask(&mut host, Sig::Entered(2)).map(|a| a.signal),
        Ok(Sig::Entered(2))
    );
    assert_eq!(host.asked.len(), 2);
}

#[test]
fn the_first_refusal_ends_the_ask() {
    let mut host = judge(&[(1, F), (1, S)]);
    host.first = |_| Verdict::Refuse("warded");
    host.second = |_| Verdict::Refuse("never asked");
    assert_eq!(ask(&mut host, Sig::Entered(1)), Err("warded"));
    assert_eq!(host.asked, [(F, 1)], "the second is not asked");
    // The second alone refuses when the first passes.
    host.first = pass;
    host.asked.clear();
    assert_eq!(ask(&mut host, Sig::Entered(1)), Err("never asked"));
    assert_eq!(host.asked, [(F, 1), (S, 1)]);
}

#[test]
fn a_rewrite_stands_for_those_asked_after_and_the_new_topic_is_asked_once() {
    // At place 1 the first sends the signal on to place 2; the second, asked after, sees 2.
    let mut host = judge(&[(1, F), (1, S), (2, S)]);
    host.first = |place| {
        if place == 1 {
            Verdict::Rewrite(Sig::Entered(2))
        } else {
            Verdict::Pass
        }
    };
    let asked = ask(&mut host, Sig::Entered(1)).unwrap();
    assert_eq!(asked.signal, Sig::Entered(2));
    assert_eq!(asked.ignored, 0);
    assert_eq!(
        host.asked,
        [(F, 1), (S, 2), (S, 2)],
        "place 1's listeners, the second about the rewrite; then place 2's, once"
    );
}

#[test]
fn the_second_round_may_refuse_and_takes_no_rewrite() {
    // Place 1 sends on to 2, and place 2's listener would send on to 3: not followed.
    let mut host = judge(&[(1, F), (2, S), (3, F), (3, S)]);
    host.first = |_| Verdict::Rewrite(Sig::Entered(2));
    host.second = |_| Verdict::Rewrite(Sig::Entered(3));
    let asked = ask(&mut host, Sig::Entered(1)).unwrap();
    assert_eq!(asked.signal, Sig::Entered(2), "the second form stands");
    assert_eq!(asked.ignored, 1);
    assert_eq!(host.asked, [(F, 1), (S, 2)], "place 3 is never asked");
    // And the second round's refusal ends it.
    host.second = |_| Verdict::Refuse("shut");
    assert_eq!(ask(&mut host, Sig::Entered(1)), Err("shut"));
}

#[test]
fn a_rewrite_within_one_topic_needs_no_second_round() {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Blow(u32);
    impl Signal for Blow {
        type Topic = ();
        fn topic(&self) {}
    }
    struct Halve {
        bus: Bus<(), Sub>,
        asked: u32,
    }
    impl Host for Halve {
        type Signal = Blow;
        type Subscriber = Sub;
        type Refusal = ();
        fn bus(&self) -> &Bus<(), Sub> {
            &self.bus
        }
        fn deliver(&mut self, _: Sub, _: &Blow, _: &mut Vec<Blow>) {}
        fn judge(&mut self, _: Sub, blow: &Blow) -> Verdict<Blow, ()> {
            self.asked += 1;
            Verdict::Rewrite(Blow(blow.0 / 2))
        }
    }
    let mut bus = Bus::default();
    bus.subscribe((), F);
    bus.subscribe((), S);
    let mut host = Halve { bus, asked: 0 };
    let asked = ask(&mut host, Blow(12)).unwrap();
    assert_eq!(
        asked.signal,
        Blow(3),
        "each halves what the one before left"
    );
    assert_eq!((host.asked, asked.ignored), (2, 0), "one round");
}

#[test]
fn a_signal_is_heard_on_its_topic_then_outward_and_once_by_each() {
    // 23 lies in 13, which lies in 3. The first listens at 23 and at 3; the second at 13.
    let mut host = judge(&[(23, F), (13, S), (3, F), (3, S)]);
    assert_eq!(listeners(&host, Topic::Place(23)), [F, S]);
    assert_eq!(listeners(&host, Topic::Place(13)), [S, F]);
    assert_eq!(listeners(&host, Topic::Place(3)), [F, S]);
    ask(&mut host, Sig::Entered(23)).unwrap();
    assert_eq!(host.asked, [(F, 23), (S, 23)]);
    // A drain delivers along the same chain.
    host.asked.clear();
    assert_eq!(drain(&mut host, vec![Sig::Entered(13)]), 0);
    assert_eq!(host.asked, [(S, 13), (F, 13)]);
    // A refusal from an outer topic stops the inner signal.
    host.second = |_| Verdict::Refuse("the region forbids it");
    assert_eq!(
        ask(&mut host, Sig::Entered(23)),
        Err("the region forbids it")
    );
}

#[test]
fn the_chain_of_topics_is_capped() {
    // 95 lies in 85, ... in 5: ten topics. Only the first eight are heard.
    let mut host = judge(&[(95, F), (25, S), (15, S), (5, S)]);
    assert_eq!(
        listeners(&host, Topic::Place(95)),
        [F, S],
        "25 is the eighth"
    );
    host.bus.unsubscribe(Topic::Place(25), S);
    assert_eq!(
        listeners(&host, Topic::Place(95)),
        [F],
        "15 and 5 are the ninth and tenth"
    );
    assert_eq!(MAX_CHAIN, 8);
}

#[test]
fn declared_listeners_are_heard_after_the_saved_ones_of_their_topic() {
    let mut host = judge(&[(1, S)]);
    host.declared = vec![(Topic::Place(1), F), (Topic::Place(11), F)];
    assert_eq!(listeners(&host, Topic::Place(1)), [S, F]);
    assert_eq!(
        listeners(&host, Topic::Place(11)),
        [F, S],
        "the nearer topic first, and the first is not called again further out"
    );
}
