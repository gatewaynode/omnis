//! The roll log: one short line per fight event (presentation-ARCHITECTURE.md §9). Bevy-free.
//!
//! The simulation numbers a monster among its stack's living, so the second rat becomes the
//! first when the first dies. [`Names`] gives each individual the number it was met with and
//! keeps it, and it keeps the names of members a fight's last command buries. The session
//! shows it every event after describing it.

use crate::labels;
use omnis_sim::omnis_core::{CharacterId, MapId};
use omnis_sim::omnis_data::Data;
use omnis_sim::omnis_rules::{DamageAdjust, DeathSaveResult};
use omnis_sim::{ActorRef, CheckKind, CombatOutcome, EffectTarget, Event, PartyView, Surprise};
use std::collections::BTreeMap;

/// One stack as the log names it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stack {
    /// The monster's name.
    name: String,
    /// How many it started with.
    initial: u8,
    /// The numbers, from one, of those still standing, in the simulation's order.
    living: Vec<u8>,
}

/// Who is in the fight, by the references events carry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    /// Every member seen, kept after they leave the party.
    members: BTreeMap<CharacterId, String>,
    /// The stacks of the current or last encounter.
    stacks: Vec<Stack>,
    /// The map the party stands on, whose placements object events name.
    map: Option<MapId>,
}

impl Names {
    /// Take in the party's members. Members are added, never removed.
    pub fn observe(&mut self, party: &PartyView) {
        for m in &party.members {
            self.members.insert(m.member, m.name.clone());
        }
    }

    /// Take in the map the party stands on.
    pub fn locate(&mut self, map: MapId) {
        self.map = Some(map);
    }

    /// An object of the party's map by its placement id: the placement's own name, else its
    /// kind's; "Something" for one the map does not hold.
    #[must_use]
    pub fn object(&self, data: &Data, object: &str) -> String {
        self.map
            .and_then(|map| data.maps.get(&map))
            .and_then(|map| map.objects.iter().find(|p| p.id == object))
            .and_then(|p| match p.name {
                Some(key) => data.registry.text.name(key),
                None => data.objects.get(&p.kind).map(|k| k.name.as_str()),
            })
            .map_or_else(
                || "Something".to_owned(),
                |key| labels::text(data, key).to_owned(),
            )
    }

    /// Follow an event already described: meeting monsters numbers them afresh, a death takes
    /// its number out of the living, and those thrown out of a stack keep their numbers in the
    /// stack they become.
    pub fn follow(&mut self, event: &Event, data: &Data) {
        match event {
            Event::EncounterStarted { stacks, .. } => {
                self.stacks = stacks
                    .iter()
                    .map(|(monster, count)| Stack {
                        name: labels::monster(data, monster).to_owned(),
                        initial: *count,
                        living: (1..=*count).collect(),
                    })
                    .collect();
            }
            Event::Death {
                target: ActorRef::Monster { stack, index },
                ..
            } => {
                if let Some(s) = self.stacks.get_mut(usize::from(*stack))
                    && usize::from(*index) < s.living.len()
                {
                    s.living.remove(usize::from(*index));
                }
            }
            Event::StackSplit { stack, moved, .. } => {
                let Some(parent) = self.stacks.get_mut(usize::from(*stack)) else {
                    return;
                };
                let leaves = |place: usize| moved.iter().any(|m| usize::from(*m) == place);
                let numbered = parent.living.iter().copied().enumerate();
                let (gone, kept): (Vec<_>, Vec<_>) =
                    numbered.partition(|(place, _)| leaves(*place));
                parent.living = kept.into_iter().map(|(_, n)| n).collect();
                let thrown = Stack {
                    name: parent.name.clone(),
                    initial: parent.initial,
                    living: gone.into_iter().map(|(_, n)| n).collect(),
                };
                self.stacks.push(thrown);
            }
            _ => {}
        }
    }

    /// A member's name, kept after they leave the party; "someone" for one never seen.
    #[must_use]
    pub fn member(&self, id: CharacterId) -> String {
        self.members
            .get(&id)
            .cloned()
            .unwrap_or_else(|| "someone".to_owned())
    }

    /// A member's name, a stack's monster name, or one individual by the number it was met
    /// with ("Giant rat 2") when its stack started with more than one.
    #[must_use]
    pub fn actor(&self, actor: ActorRef) -> String {
        let Some(stack) = (match actor {
            ActorRef::Member(id) => return self.member(id),
            ActorRef::Stack(s) | ActorRef::Monster { stack: s, .. } => {
                self.stacks.get(usize::from(s))
            }
        }) else {
            return "a monster".to_owned();
        };
        match actor {
            ActorRef::Monster { index, .. } if stack.initial > 1 => {
                match stack.living.get(usize::from(index)) {
                    Some(n) => format!("{} {n}", stack.name),
                    None => stack.name.clone(),
                }
            }
            _ => stack.name.clone(),
        }
    }

    fn effect(&self, target: EffectTarget) -> String {
        match target {
            EffectTarget::Member(id) => self.member(id),
            EffectTarget::Party => "the party".to_owned(),
        }
    }
}

/// A line for a fight event, or `None` for the ones the screen shows another way (whose turn
/// it is) and for events outside fights.
#[must_use]
pub fn describe(event: &Event, names: &Names, data: &Data) -> Option<String> {
    Some(match event {
        Event::EncounterStarted {
            stacks,
            disposition,
            noticed,
            ..
        } => {
            let met: Vec<String> = stacks
                .iter()
                .map(|(monster, count)| format!("{count} {}", labels::monster(data, monster)))
                .collect();
            let mood = labels::disposition(*disposition);
            let surprise = if *noticed {
                ""
            } else {
                "; they caught the party unaware"
            };
            format!("Met {} ({mood}){surprise}", met.join(", "))
        }
        Event::Check {
            actor,
            kind,
            roll,
            dc,
            success,
        } => {
            let what = match kind {
                CheckKind::Stealth => "Stealth".to_owned(),
                CheckKind::Hide => "Hide".to_owned(),
                CheckKind::Run => "Run".to_owned(),
                CheckKind::Flee => "Flee".to_owned(),
                CheckKind::Save(ability) => format!("{ability:?} save"),
                CheckKind::Skill(skill) => labels::skill(*skill),
                CheckKind::Ability(ability) => format!("{ability:?}"),
                CheckKind::Tool { ability, tool } => labels::with_tool(data, *ability, tool),
            };
            let rolled = roll
                .as_ref()
                .map_or_else(String::new, |r| format!(" {} against {dc}", r.total));
            let outcome = if *success { "success" } else { "failure" };
            format!("{} {what}:{rolled}, {outcome}", names.actor(*actor))
        }
        Event::Bribed { cost } => format!("Paid {}; the monsters leave", labels::gold(*cost)),
        Event::CombatStarted { surprised } => match surprised {
            Surprise::None => "The fight begins",
            Surprise::Party => "The fight begins; the party is surprised",
            Surprise::Monsters => "The fight begins; the monsters are surprised",
        }
        .to_owned(),
        Event::Initiative { order, .. } => {
            let order: Vec<String> = order
                .iter()
                .map(|(actor, total)| format!("{} {total}", names.actor(*actor)))
                .collect();
            format!("Initiative: {}", order.join(", "))
        }
        Event::RoundStarted { round } => format!("Round {round}"),
        Event::Waited { actor } => format!("{} waits", names.actor(*actor)),
        Event::StackMoved {
            stack,
            from,
            to,
            dash,
        } => {
            let who = names.actor(ActorRef::Stack(*stack));
            let how = if *dash { "dashes and closes" } else { "closes" };
            if to > from {
                format!("{who} is thrown back to {to} ft")
            } else if *to <= 5 {
                format!("{who} {how} with the party")
            } else {
                format!("{who} {how} to {to} ft")
            }
        }
        Event::StackSplit {
            stack, moved, to, ..
        } => {
            let who: Vec<String> = moved
                .iter()
                .map(|index| {
                    names.actor(ActorRef::Monster {
                        stack: *stack,
                        index: *index,
                    })
                })
                .collect();
            let verb = if who.len() == 1 { "is" } else { "are" };
            format!("{} {verb} thrown back to {to} ft", listed(&who))
        }
        Event::PartyDrivenBack { feet } => format!("The party is thrown back {feet} ft"),
        Event::Thrown { target, feet } => {
            format!("{} is thrown back {feet} ft", names.actor(*target))
        }
        Event::PartyAdvanced { feet } => format!("The party advances {feet} ft"),
        Event::Dodging { actor } => format!("{} dodges", names.actor(*actor)),
        Event::Exchanged { member, with } => {
            let (a, b) = (names.member(*member), names.member(*with));
            format!("{a} and {b} swap places")
        }
        Event::AttackResolved {
            attacker,
            target,
            roll,
            ac,
            hit,
            crit,
        } => {
            let verb = match (hit, crit) {
                (true, true) => "lands a critical hit on",
                (true, false) => "hits",
                (false, _) => "misses",
            };
            format!(
                "{} {verb} {} ({} against AC {ac})",
                names.actor(*attacker),
                names.actor(*target),
                roll.total
            )
        }
        Event::Damage {
            target,
            kind,
            amount,
            adjust,
            ..
        } => {
            let adjust = match adjust {
                DamageAdjust::None => "",
                DamageAdjust::Resisted => " (resisted)",
                DamageAdjust::Vulnerable => " (vulnerable)",
                DamageAdjust::Immune => " (immune)",
            };
            let kind = format!("{kind:?}").to_lowercase();
            format!("{} takes {amount} {kind}{adjust}", names.actor(*target))
        }
        Event::SpellCast {
            caster,
            spell: id,
            points,
            ..
        } => {
            let cost = if *points == 0 {
                String::new()
            } else {
                format!(" ({points} points)")
            };
            format!(
                "{} casts {}{cost}",
                names.member(*caster),
                labels::spell(data, id)
            )
        }
        Event::EffectApplied {
            target, spell: id, ..
        } => {
            format!(
                "{} takes hold on {}",
                labels::spell(data, id),
                names.effect(*target)
            )
        }
        Event::EffectEnded {
            target, spell: id, ..
        } => {
            format!(
                "{} on {} ends",
                labels::spell(data, id),
                names.effect(*target)
            )
        }
        Event::Concentration {
            caster, spell: id, ..
        } => format!(
            "{} stops concentrating on {}",
            names.member(*caster),
            labels::spell(data, id)
        ),
        Event::ItemUsed {
            member,
            item,
            receiver,
            ..
        } => {
            let item = labels::item(data, item);
            let on = receiver.map_or_else(String::new, |t| format!(" on {}", names.member(t)));
            format!("{} uses {item}{on}", names.member(*member))
        }
        Event::Healed { target, hp, .. } => {
            format!("{} is healed to {hp} hp", names.member(*target))
        }
        Event::Down { target } => format!("{} is down", names.member(*target)),
        Event::Wounded { member, failures } => format!(
            "{} is hurt while down ({failures} of 3 failures)",
            names.member(*member)
        ),
        Event::DeathSave { member, result, .. } => {
            let result = match result {
                DeathSaveResult::Success => "a success",
                DeathSaveResult::Failure => "a failure",
                DeathSaveResult::Stable => "stable",
                DeathSaveResult::Revived => "back on their feet",
                DeathSaveResult::Died => "dead",
            };
            format!("{} death save: {result}", names.member(*member))
        }
        Event::Condition {
            target,
            condition,
            applied,
        } => {
            let condition = labels::condition(data, condition);
            let state = if *applied { "is now" } else { "is no longer" };
            format!("{} {state} {condition}", names.actor(*target))
        }
        Event::Death { target, gold, loot } => {
            let mut dropped: Vec<String> = gold
                .iter()
                .filter(|g| g.total > 0)
                .map(|g| format!("{} gold", g.total))
                .collect();
            if !loot.is_empty() {
                dropped.push(labels::loot(data, loot));
            }
            let dropped = if dropped.is_empty() {
                String::new()
            } else {
                format!(", dropping {}", dropped.join(", "))
            };
            format!("{} dies{dropped}", names.actor(*target))
        }
        Event::CombatEnded {
            outcome,
            xp,
            gold,
            fallen,
            loot,
        } => {
            let line = match outcome {
                CombatOutcome::Victory if !loot.is_empty() => format!(
                    "Victory! {xp} XP each, {}; on the ground: {}",
                    labels::gold(*gold),
                    labels::loot(data, loot)
                ),
                CombatOutcome::Victory => format!("Victory! {xp} XP each, {}", labels::gold(*gold)),
                CombatOutcome::Fled => "The party got away".to_owned(),
                CombatOutcome::Defeat => "The party has fallen".to_owned(),
            };
            if fallen.is_empty() {
                line
            } else {
                let lost: Vec<String> = fallen.iter().map(|id| names.member(*id)).collect();
                format!("{line}. Lost: {}", lost.join(", "))
            }
        }
        _ => return None,
    })
}

/// Names in a row: "A", "A and B", "A, B and C".
fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}
