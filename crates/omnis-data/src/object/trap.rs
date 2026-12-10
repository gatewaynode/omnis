//! A kind of object that is a trap (owner, 2026-12-07; `tasks/plans/traps-as-objects.md`). Only
//! a trap's hooks may harm (`hook.rs`), so every harm in the world can be found and made safe:
//! a trap says how hard it is to find, the state it is safe in, and how it is disarmed.

use super::{Effect, Interaction, ObjectKind, Requirement, Verb};
use crate::limits::{MAX_CHECK_DC, MAX_DISARM_SPELLS};
use crate::terms::{Ability, Skill};
use omnis_core::Dice;
use serde::{Deserialize, Serialize};

/// What makes a kind a trap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trap {
    /// Hidden wherever it is placed, at this difficulty of finding it, unless the placement
    /// names its own. In plain sight when left out.
    #[serde(default)]
    pub find: Option<u8>,
    /// The state it is safe in: a disarm leaves it there, and its hooks are silent in it.
    pub safe: String,
    /// How it is made safe. Left out, it cannot be (a lava floor).
    #[serde(default)]
    pub disarm: Option<Disarm>,
}

/// How a trap is made safe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Disarm {
    /// The skill rolled, by the party's best member: the skill form, written bare
    /// (`skill: SleightOfHand`). Exactly one of it and `ability` is given.
    #[serde(default, with = "bare", skip_serializing_if = "Option::is_none")]
    pub skill: Option<Skill>,
    /// The ability rolled instead: with a `tool`, the SRD's check using it, which adds the
    /// proficiency of a member proficient with the tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ability: Option<Ability>,
    /// The difficulty, 1..=30. A roll short of it by [`SPRUNG_BY`] or more springs the trap.
    pub dc: u8,
    /// An item the party must carry to try. None is needed when left out.
    #[serde(default)]
    pub tool: Option<String>,
    /// Spells that make it safe when cast at it, with no roll and no tool.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spells: Vec<String>,
    /// Minutes a try takes; the interact cost when left out.
    #[serde(default)]
    pub minutes: Option<u32>,
    /// Text key shown when it is made safe.
    #[serde(default)]
    pub done: Option<String>,
    /// Text key shown when a try fails.
    #[serde(default)]
    pub failure: Option<String>,
}

/// A skill written bare, as packs wrote it when a disarm always had one, and left out when
/// there is none.
mod bare {
    use crate::terms::Skill;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[allow(clippy::ref_option, reason = "the signature serde's `with` asks for")]
    pub(super) fn serialize<S: Serializer>(
        skill: &Option<Skill>,
        to: S,
    ) -> Result<S::Ok, S::Error> {
        match skill {
            Some(skill) => skill.serialize(to),
            None => to.serialize_none(),
        }
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        from: D,
    ) -> Result<Option<Skill>, D::Error> {
        Skill::deserialize(from).map(Some)
    }
}

/// A disarming roll short of its difficulty by this much springs the trap (SRD).
pub const SPRUNG_BY: u8 = 5;

/// What one placement of a trap changes of its kind's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Tune {
    /// The difficulty of disarming it, instead of its kind's.
    #[serde(default)]
    pub disarm_dc: Option<u8>,
    /// The dice of its harm, instead of those its kind's hooks name.
    #[serde(default)]
    pub dice: Option<Dice>,
}

impl Tune {
    /// What is wrong with it on a placement of `kind`.
    #[must_use]
    pub fn problems(&self, kind: &ObjectKind) -> Vec<String> {
        let mut problems = Vec::new();
        let Some(trap) = &kind.trap else {
            problems.push("is tuned, and its kind is not a trap".to_owned());
            return problems;
        };
        if let Some(dc) = self.disarm_dc {
            if trap.disarm.is_none() {
                problems.push("tunes a disarm its kind does not have".to_owned());
            }
            if !(1..=MAX_CHECK_DC).contains(&dc) {
                problems.push(format!("disarm dc must be 1..={MAX_CHECK_DC}"));
            }
        }
        if self.dice.is_some_and(|d| d.count == 0 || d.sides == 0) {
            problems.push("is tuned to harm with no dice".to_owned());
        }
        problems
    }
}

impl Trap {
    /// The disarm as the interaction the engine works: the tool carried, the skill rolled,
    /// the safe state set. The loader adds it to the kind's own once the kind is checked
    /// ([`ObjectKind::arm`]), so a disarm is offered, refused, timed and shown as any use is.
    #[must_use]
    pub fn disarming(&self) -> Option<Interaction> {
        let disarm = self.disarm.as_ref()?;
        let dc = disarm.dc;
        let carried = |id: &String| Requirement::Item {
            id: id.clone(),
            consume: false,
        };
        let requires = match (disarm.skill, disarm.ability, &disarm.tool) {
            (Some(skill), _, tool) => tool
                .iter()
                .map(carried)
                .chain([Requirement::Skill { skill, dc }])
                .collect(),
            (None, Some(ability), Some(tool)) => vec![Requirement::Tool {
                tool: tool.clone(),
                ability,
                dc,
            }],
            (None, Some(ability), None) => vec![Requirement::Ability { ability, dc }],
            // Refused by `problems`: nothing is rolled, so nothing is offered.
            (None, None, _) => return None,
        };
        let said = disarm.done.iter().cloned().map(Effect::Message);
        Some(Interaction {
            verb: Verb::Disarm,
            label: None,
            when_state: None,
            requires,
            effects: [Effect::SetState(self.safe.clone())]
                .into_iter()
                .chain(said)
                .collect(),
            failure: disarm.failure.clone(),
            once: false,
            minutes: disarm.minutes,
        })
    }

    /// What is wrong with it by itself, on `kind`.
    pub(super) fn problems(&self, kind: &ObjectKind) -> Vec<String> {
        let mut problems = Vec::new();
        if !kind.states.contains_key(&self.safe) {
            problems.push(format!(
                "trap is safe in state '{}', which the kind does not have",
                self.safe
            ));
        } else if kind.initial_state == self.safe {
            problems.push(format!("trap starts in its safe state '{}'", self.safe));
        }
        if self
            .find
            .is_some_and(|dc| !(1..=MAX_CHECK_DC).contains(&dc))
        {
            problems.push(format!("trap find dc must be 1..={MAX_CHECK_DC}"));
        }
        if let Some(disarm) = &self.disarm {
            if disarm.skill.is_some() == disarm.ability.is_some() {
                problems.push("trap disarm rolls exactly one of a skill and an ability".to_owned());
            }
            if !(1..=MAX_CHECK_DC).contains(&disarm.dc) {
                problems.push(format!("trap disarm dc must be 1..={MAX_CHECK_DC}"));
            }
            if disarm.spells.len() > MAX_DISARM_SPELLS {
                problems.push(format!(
                    "trap is disarmed by more than {MAX_DISARM_SPELLS} spells"
                ));
            }
        }
        problems
    }

    /// The text keys it names.
    pub(super) fn text_keys(&self) -> impl Iterator<Item = &str> {
        self.disarm
            .iter()
            .flat_map(|d| d.done.as_deref().into_iter().chain(d.failure.as_deref()))
    }
}
