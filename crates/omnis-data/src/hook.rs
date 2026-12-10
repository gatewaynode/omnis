//! Hooks (owner, 2026-11-28; `tasks/plans/hooks-on-things.md`): what a thing or a cell does when
//! something is done to it. A hook names what it answers (`on`), when (`phase`: before the
//! thing is done, with it, or after it), what must hold, and what it does. A kind of object, one
//! placement of it, and a bare cell of a map each carry their own.
//!
//! Hooks are data in a closed vocabulary, never code (PRD R8). This file is the shape and the
//! checks that need no other file; a hook's items, flags, rules and text keys are checked with
//! its owner (`object/check.rs`, `placement.rs`), and what it names in its map (`Raise`,
//! `Rewrite`) when the map is resolved.

use crate::limits::{
    MAX_CHECK_DC, MAX_COLLECTION, MAX_HOOK_EFFECTS, MAX_HOOKS_PER_CELL, MAX_REQUIREMENTS,
};
use crate::map::MapDef;
use crate::object::{Effect, Requirement, StateDef, Verb};
use crate::placement::is_placement_id;
use crate::terms::{Ability, DamageType};
use omnis_core::{Dice, Facing, Level};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// When a hook answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Phase {
    /// While the command is checked, with nothing changed: it may refuse or rewrite.
    Before,
    /// With the thing done: its effects land right after it.
    During,
    /// After the command's rules have run, through the bus.
    After,
}

/// What a hook answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HookOn {
    /// An interaction of its thing by this verb.
    Use(Verb),
    /// The party entering its cell (a thing's: the cell it stands in).
    Enter,
    /// A door of its cell opened or shut.
    Door,
    /// Its bearer putting an item in a slot (an item's own hook: that item).
    Equip,
    /// Its bearer's worn item leaving its slot by their will (an item's own hook: that item).
    Unequip,
    /// Its bearer casting a spell.
    Cast,
    /// Its bearer healed.
    Healed,
    /// Its bearer hurt.
    Hurt,
    /// A condition put on its bearer, or ended (a condition's own hook: that condition).
    Condition {
        /// Put on, or ended.
        set: bool,
    },
    /// Its bearer falling to 0 hit points.
    Down,
    /// Its bearer back on their feet.
    Up,
}

impl HookOn {
    /// Whether it is something of a member, which only what a member bears may answer.
    #[must_use]
    pub fn of_member(self) -> bool {
        !matches!(self, HookOn::Use(_) | HookOn::Enter | HookOn::Door)
    }

    /// Whether a before-hook is asked of it: the rest have happened by the time they are heard.
    #[must_use]
    pub fn asked(self) -> bool {
        matches!(
            self,
            HookOn::Use(_)
                | HookOn::Enter
                | HookOn::Door
                | HookOn::Equip
                | HookOn::Unequip
                | HookOn::Cast
        )
    }
}

/// Whom a hook's harm, healing or condition lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Whom {
    /// Every member.
    Everyone,
    /// The first in the marching order who can act.
    Front,
    /// The member who bears the hook. A bearer's hook only.
    Bearer,
}

/// What a passed save does to a trap's damage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Saved {
    /// Half, rounded down.
    Half,
    /// None.
    Nothing,
}

/// Another thing of the map that a hook acts on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Raise {
    /// Put a thing in one of its kind's states.
    SetState {
        /// The placement's id in this map.
        thing: String,
        /// The state.
        state: String,
    },
    /// Open or shut a door.
    Door {
        /// The level.
        #[serde(default)]
        level: Level,
        /// Column of the tile.
        x: u16,
        /// Row of the tile.
        y: u16,
        /// The edge of it.
        facing: Facing,
        /// Open, or shut.
        open: bool,
    },
    /// Work a thing by a verb, as if the party had: the first interaction it offers for it.
    Use {
        /// The placement's id in this map.
        thing: String,
        /// The verb.
        verb: Verb,
    },
}

/// What a before-hook puts in place of what was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rewrite {
    /// The party comes to stand in another cell of the map instead.
    Enter {
        /// The level.
        #[serde(default)]
        level: Level,
        /// Column.
        x: u16,
        /// Row.
        y: u16,
    },
}

/// One thing a hook does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HookEffect {
    /// Move the hook's own thing to a named state.
    SetState(String),
    /// Set a world flag.
    SetFlag {
        /// `pack:flag:name`.
        name: String,
        /// The value.
        value: i64,
    },
    /// Show a text key.
    Message(String),
    /// Give the party gold, in copper pieces.
    GiveGold(u32),
    /// Give the party an item, from the hook's own thing.
    GiveItem {
        /// `pack:item:name`.
        id: String,
        /// How many, at least 1.
        count: u16,
    },
    /// Take the hook's own thing away for good.
    Remove,
    /// Stop what was asked, with this text key as the reason. Before only.
    Refuse(String),
    /// Put something else in its place. Before only.
    Rewrite(Rewrite),
    /// Act on another thing of the map. Not a kind's hook, which knows no map.
    Raise(Raise),
    /// Hurt the party.
    Harm {
        /// The damage rolled, once for all who are hit.
        dice: Dice,
        /// Its type.
        kind: DamageType,
        /// The saving throw each member hit makes, and its difficulty; none, and none is made.
        #[serde(default)]
        save: Option<(Ability, u8)>,
        /// Whom it hits.
        whom: Whom,
        /// What a passed save does.
        on_save: Saved,
    },
    /// Heal members of the party.
    Heal {
        /// The healing rolled, once for all who are healed.
        dice: Dice,
        /// Whom it heals.
        whom: Whom,
    },
    /// Put a condition on members of the party, or end it.
    Condition {
        /// `pack:condition:name`.
        id: String,
        /// Put on, or ended.
        set: bool,
        /// On whom.
        whom: Whom,
    },
}

impl HookEffect {
    /// The object effect this is, when it is one an interaction could have.
    #[must_use]
    pub fn as_object(&self) -> Option<Effect> {
        Some(match self {
            HookEffect::SetState(state) => Effect::SetState(state.clone()),
            HookEffect::SetFlag { name, value } => Effect::SetFlag {
                name: name.clone(),
                value: *value,
            },
            HookEffect::Message(key) => Effect::Message(key.clone()),
            HookEffect::GiveGold(amount) => Effect::GiveGold(*amount),
            HookEffect::GiveItem { id, count } => Effect::GiveItem {
                id: id.clone(),
                count: *count,
            },
            HookEffect::Remove => Effect::Remove,
            HookEffect::Refuse(_)
            | HookEffect::Rewrite(_)
            | HookEffect::Raise(_)
            | HookEffect::Harm { .. }
            | HookEffect::Heal { .. }
            | HookEffect::Condition { .. } => return None,
        })
    }

    /// Whom it lands on, when it is aimed.
    #[must_use]
    pub fn whom(&self) -> Option<Whom> {
        match self {
            HookEffect::Harm { whom, .. }
            | HookEffect::Heal { whom, .. }
            | HookEffect::Condition { whom, .. } => Some(*whom),
            _ => None,
        }
    }

    /// This effect with a harm's dice changed to `dice`; any other effect as it is.
    #[must_use]
    pub fn with_dice(&self, dice: Dice) -> HookEffect {
        let mut tuned = self.clone();
        if let HookEffect::Harm { dice: own, .. } = &mut tuned {
            *own = dice;
        }
        tuned
    }

    /// The text key it shows, when it shows one.
    #[must_use]
    pub fn text_key(&self) -> Option<&str> {
        match self {
            HookEffect::Message(key) | HookEffect::Refuse(key) => Some(key),
            _ => None,
        }
    }
}

/// One hook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hook {
    /// Unique in its owner, `[a-z0-9_]{1,32}`; the save's key for a spent `once`.
    pub id: String,
    /// What it answers.
    pub on: HookOn,
    /// When.
    pub phase: Phase,
    /// Only while its thing is in this state. Not a cell's hook.
    #[serde(default)]
    pub when_state: Option<String>,
    /// All must hold for it to answer. None is a rolled check: a hook rolls nothing here.
    #[serde(default)]
    pub requires: Vec<Requirement>,
    /// What it does, in order.
    pub then: Vec<HookEffect>,
    /// It answers once, then never again. Not a before-hook, which leaves no trace.
    #[serde(default)]
    pub once: bool,
}

/// What carries a hook.
#[derive(Debug, Clone, Copy)]
pub enum Owner<'a> {
    /// A kind of object, with its states.
    Kind(&'a BTreeMap<String, StateDef>),
    /// A kind of object that is a trap, with its states: the one thing whose hooks may harm.
    Trap(&'a BTreeMap<String, StateDef>),
    /// A placement, with its kind's states.
    Placement(&'a BTreeMap<String, StateDef>),
    /// A bare cell of a map.
    Cell,
    /// What a member bears: a worn item, a condition, a feature.
    Bearer,
}

impl<'a> Owner<'a> {
    /// The states its thing may be in, when it has a thing.
    fn states(self) -> Option<&'a BTreeMap<String, StateDef>> {
        match self {
            Owner::Kind(states) | Owner::Trap(states) | Owner::Placement(states) => Some(states),
            Owner::Cell | Owner::Bearer => None,
        }
    }

    /// Whose the hook is, where it has no thing.
    fn whose(self) -> &'static str {
        match self {
            Owner::Bearer => "a bearer's",
            _ => "a cell's",
        }
    }
}

impl Hook {
    /// Each cell of its map the hook names (where a rewrite lands, the tile of a door it works),
    /// to be moved when the map's cells are (`edit::extend`).
    pub fn cells_mut(&mut self, mut each: impl FnMut(&mut u16, &mut u16)) {
        for effect in &mut self.then {
            match effect {
                HookEffect::Rewrite(Rewrite::Enter { x, y, .. })
                | HookEffect::Raise(Raise::Door { x, y, .. }) => each(x, y),
                _ => {}
            }
        }
    }

    /// What is wrong with the hook's own shape, for its `owner`.
    #[must_use]
    pub fn problems(&self, owner: Owner<'_>) -> Vec<String> {
        let mut problems = Vec::new();
        let id = &self.id;
        let mut error = |message: String| problems.push(format!("hook '{id}' {message}"));
        if !is_placement_id(id) {
            error("needs an id of [a-z0-9_]{1,32}".to_owned());
        }
        if self.then.is_empty() || self.then.len() > MAX_HOOK_EFFECTS {
            error(format!("needs 1..={MAX_HOOK_EFFECTS} effects"));
        }
        if self.requires.len() > MAX_REQUIREMENTS {
            error(format!("has more than {MAX_REQUIREMENTS} requirements"));
        }
        let rolled = |r: &Requirement| {
            matches!(
                r,
                Requirement::Skill { .. } | Requirement::Ability { .. } | Requirement::Tool { .. }
            )
        };
        if self.requires.iter().any(rolled) {
            error(
                "cannot roll a check: a hook asks what holds, and a trap's roll is its save"
                    .to_owned(),
            );
        }
        self.answering(owner, &mut error);
        for effect in &self.then {
            self.effect_problems(effect, owner, &mut error);
        }
        problems
    }

    /// What is wrong with what the hook answers and when, for its `owner`.
    fn answering(&self, owner: Owner<'_>, error: &mut impl FnMut(String)) {
        let borne = matches!(owner, Owner::Bearer);
        if self.phase == Phase::Before {
            if self.once {
                error("is before and cannot be once: a before-hook leaves no trace".to_owned());
            }
            if !self.on.asked() {
                error(
                    "is before what has already happened: only Equip, Unequip and Cast are asked"
                        .to_owned(),
                );
            }
            let answers = |e: &HookEffect| match e {
                HookEffect::Refuse(_) => true,
                HookEffect::Rewrite(_) => !borne,
                _ => false,
            };
            if self.then.len() != 1 || !self.then.iter().all(answers) {
                let may = if borne { "Refuse" } else { "Refuse or Rewrite" };
                error(format!("is before: it does one thing, {may}"));
            }
        }
        if borne && self.phase == Phase::During {
            error("is a bearer's and answers before or after, not during".to_owned());
        }
        match (&self.when_state, owner.states()) {
            (Some(_), None) => error(format!("is {} and has no state to be in", owner.whose())),
            (Some(state), Some(states)) if !states.contains_key(state) => {
                error(format!(
                    "answers in state '{state}', which the kind does not have"
                ));
            }
            _ => {}
        }
        if matches!(self.on, HookOn::Use(_)) && matches!(owner, Owner::Cell) {
            error("is a cell's and cannot answer a use: a cell is not used".to_owned());
        }
        if borne && !self.on.of_member() {
            error("is a bearer's and answers only what its member does or meets".to_owned());
        }
        if !borne && self.on.of_member() {
            error(
                "answers what a member does or meets, which only an item, a condition or a feature may"
                    .to_owned(),
            );
        }
    }

    /// What is wrong with one thing the hook does, for its `owner`.
    fn effect_problems(
        &self,
        effect: &HookEffect,
        owner: Owner<'_>,
        error: &mut impl FnMut(String),
    ) {
        let states = owner.states();
        match effect {
            HookEffect::Refuse(_) | HookEffect::Rewrite(_) if self.phase != Phase::Before => {
                error("refuses or rewrites, which only a before-hook may".to_owned());
            }
            HookEffect::Rewrite(Rewrite::Enter { .. }) if self.on != HookOn::Enter => {
                error("rewrites an entering it does not answer".to_owned());
            }
            HookEffect::Raise(_) if matches!(owner, Owner::Kind(_) | Owner::Trap(_)) => {
                error(
                    "is a kind's and cannot name another thing: put it on a placement".to_owned(),
                );
            }
            HookEffect::Raise(_) if matches!(owner, Owner::Bearer) => {
                error("is a bearer's and cannot name another thing: it knows no map".to_owned());
            }
            HookEffect::SetState(_) | HookEffect::Remove | HookEffect::GiveItem { .. }
                if states.is_none() =>
            {
                let what = match effect {
                    HookEffect::SetState(_) => "set a state",
                    HookEffect::Remove => "remove",
                    _ => "give an item from",
                };
                error(format!("is {} and has no thing to {what}", owner.whose()));
            }
            HookEffect::SetState(state) if states.is_some_and(|s| !s.contains_key(state)) => {
                error(format!(
                    "sets state '{state}', which the kind does not have"
                ));
            }
            HookEffect::GiveItem { count: 0, .. } => {
                error("gives an item count of 0".to_owned());
            }
            HookEffect::Harm { dice, save, .. } => {
                // Every harm in the world can be found and made safe (owner, 2026-12-07).
                if !matches!(owner, Owner::Trap(_) | Owner::Bearer) {
                    error(
                        "harms, which only a trap's own hook may: make it a trap object".to_owned(),
                    );
                }
                if dice.count == 0 || dice.sides == 0 {
                    error("harms with no dice".to_owned());
                }
                if save.is_some_and(|(_, dc)| !(1..=MAX_CHECK_DC).contains(&dc)) {
                    error(format!("save dc must be 1..={MAX_CHECK_DC}"));
                }
            }
            HookEffect::Heal { dice, .. } if dice.count == 0 || dice.sides == 0 => {
                error("heals with no dice".to_owned());
            }
            _ => {}
        }
        if effect.whom() == Some(Whom::Bearer) && !matches!(owner, Owner::Bearer) {
            error(
                "aims at its bearer, and only an item's, a condition's or a feature's has one"
                    .to_owned(),
            );
        }
    }
}

/// What is wrong with a list of hooks of one `owner`: each one's shape, an id used twice, too
/// many (`most`).
#[must_use]
pub fn problems(hooks: &[Hook], owner: Owner<'_>, most: usize) -> Vec<String> {
    let mut problems = Vec::new();
    if hooks.len() > most {
        problems.push(format!("at most {most} hooks"));
        return problems;
    }
    let mut ids = BTreeSet::new();
    for hook in hooks {
        if !ids.insert(hook.id.as_str()) {
            problems.push(format!("hook '{}' is declared twice", hook.id));
        }
        problems.extend(hook.problems(owner));
    }
    problems
}

/// A hook on a bare cell of a map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellHook {
    /// The level of its cell.
    #[serde(default)]
    pub level: Level,
    /// Column.
    pub x: u16,
    /// Row.
    pub y: u16,
    /// The hook; its id is unique among the map's cell hooks.
    pub hook: Hook,
}

/// Shape checks of a map's cell hooks: ids, bounds, each hook, the count a cell.
pub(crate) fn validate(def: &MapDef, error: &mut impl FnMut(String)) {
    if def.hooks.len() > MAX_COLLECTION {
        error(format!("more than {MAX_COLLECTION} cell hooks"));
        return;
    }
    let mut ids = BTreeSet::new();
    let mut cells: BTreeMap<(Level, u16, u16), usize> = BTreeMap::new();
    for h in &def.hooks {
        if !ids.insert(h.hook.id.as_str()) {
            error(format!("hook '{}' is declared twice", h.hook.id));
        }
        if h.x >= def.width || h.y >= def.height {
            error(format!(
                "hook '{}' at ({}, {}) is outside the map",
                h.hook.id, h.x, h.y
            ));
        }
        h.hook
            .problems(Owner::Cell)
            .into_iter()
            .for_each(&mut *error);
        *cells.entry((h.level, h.x, h.y)).or_default() += 1;
    }
    for ((level, x, y), count) in cells {
        if count > MAX_HOOKS_PER_CELL {
            error(format!(
                "cell ({x}, {y}) on level {level} holds more than {MAX_HOOKS_PER_CELL} hooks"
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ron_io::{parse, to_compact};

    const SPRING: &str = r#"(
        id: "spring", on: Use(Open), phase: During, when_state: Some("closed"),
        then: [
            Harm(dice: (count: 2, sides: 6, modifier: 0), kind: Piercing,
                save: Some((Dexterity, 13)), whom: Everyone, on_save: Half),
            Message("trap.darts"),
        ],
        once: true,
    )"#;

    #[test]
    fn a_hook_reads_as_written_and_writes_back_the_same() {
        let hook: Hook = parse(SPRING).expect("the plan's example");
        assert_eq!(hook.id, "spring");
        assert_eq!(hook.on, HookOn::Use(Verb::Open));
        assert_eq!(hook.phase, Phase::During);
        assert_eq!(hook.when_state.as_deref(), Some("closed"));
        assert!(hook.requires.is_empty() && hook.once);
        assert_eq!(
            hook.then[0],
            HookEffect::Harm {
                dice: Dice::new(2, 6),
                kind: DamageType::Piercing,
                save: Some((Ability::Dexterity, 13)),
                whom: Whom::Everyone,
                on_save: Saved::Half,
            }
        );
        let written = to_compact(&hook).expect("writes");
        assert_eq!(parse::<Hook>(&written).expect("reads back"), hook);
    }

    #[test]
    fn a_hook_asks_no_more_than_the_limit_of_requirements() {
        let mut hook: Hook = parse(SPRING).expect("reads");
        let states = BTreeMap::from([("closed".to_owned(), StateDef::default())]);
        let flag = Requirement::Flag {
            name: "t:flag:f".to_owned(),
            min: 1,
        };
        hook.requires = vec![flag; MAX_REQUIREMENTS];
        assert_eq!(hook.problems(Owner::Trap(&states)), Vec::<String>::new());
        hook.requires.push(hook.requires[0].clone());
        assert_eq!(
            hook.problems(Owner::Trap(&states)),
            ["hook 'spring' has more than 8 requirements"]
        );
    }

    #[test]
    fn a_sound_hook_has_no_problems_and_only_an_object_s_effect_is_one() {
        let hook: Hook = parse(SPRING).expect("reads");
        let states = BTreeMap::from([("closed".to_owned(), StateDef::default())]);
        assert_eq!(hook.problems(Owner::Trap(&states)), Vec::<String>::new());
        // Its harm is a trap's alone: no other kind's hook, no placement's and no cell's.
        let harms =
            ["hook 'spring' harms, which only a trap's own hook may: make it a trap object"];
        assert_eq!(hook.problems(Owner::Kind(&states)), harms);
        assert_eq!(hook.problems(Owner::Placement(&states)), harms);
        let mut bare = hook.clone();
        (bare.on, bare.when_state) = (HookOn::Enter, None);
        assert_eq!(bare.problems(Owner::Cell), harms);
        assert_eq!(hook.then[0].as_object(), None);
        assert_eq!(
            hook.then[1].as_object(),
            Some(Effect::Message("trap.darts".to_owned()))
        );
        assert_eq!(hook.then[1].text_key(), Some("trap.darts"));
        assert_eq!(HookEffect::Refuse("no".into()).text_key(), Some("no"));
        assert_eq!(HookEffect::Refuse("no".into()).as_object(), None);
        assert_eq!(HookEffect::Remove.as_object(), Some(Effect::Remove));
    }
}

pub(crate) mod bearer;
#[cfg(test)]
mod bearer_tests;
