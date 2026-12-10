//! Checks on object kinds that need other files: the items they name, the rules slots, the
//! text keys and the world flags, which are interned here (objects are their first source).

use super::{Effect, ObjectKind, Requirement};
use crate::condition::Condition;
use crate::content::Files;
use crate::error::DataError;
use crate::hook::HookEffect;
use crate::hook::bearer::undefined_condition;
use crate::item::Item;
use crate::loader::Data;
use crate::manifest::is_content_id;
use crate::spell::Spell;
use omnis_expr::Rules;

/// The inputs an object's rules slot receives.
pub const OBJECT_RULE_INPUTS: [&str; 2] = ["party_level", "party_size"];

/// Check every kind's references, then intern the flags the kinds name.
pub(crate) fn check_objects(
    objects: &Files<ObjectKind>,
    items: &Files<Item>,
    conditions: &Files<Condition>,
    spells: &Files<Spell>,
    data: &mut Data,
    errors: &mut Vec<DataError>,
) {
    for (file, kind) in objects.values() {
        let mut error = |message: String| errors.push(DataError::new(file, message));
        for key in text_keys(kind) {
            if data.registry.text.get(key).is_none() {
                error(format!("text key '{key}' is not defined in any language"));
            }
        }
        let has_item = |id: &str| items.contains_key(id);
        for interaction in &kind.interactions {
            for requirement in &interaction.requires {
                check_requirement(requirement, &has_item, &data.rules, &mut error);
            }
            for effect in &interaction.effects {
                check_effect(effect, &has_item, &mut error);
            }
        }
        if let Some(disarm) = kind.trap.as_ref().and_then(|t| t.disarm.as_ref()) {
            if let Some(tool) = disarm.tool.as_ref().filter(|t| !has_item(t)) {
                error(format!("item '{tool}' is not defined by any loaded pack"));
            }
            for spell in disarm.spells.iter().filter(|s| !spells.contains_key(*s)) {
                error(format!("spell '{spell}' is not defined by any loaded pack"));
            }
        }
        for hook in &kind.hooks {
            for requirement in &hook.requires {
                check_requirement(requirement, &has_item, &data.rules, &mut error);
            }
            for effect in &hook.then {
                if let Some(effect) = effect.as_object() {
                    check_effect(&effect, &has_item, &mut error);
                }
                if let HookEffect::Condition { id, .. } = effect
                    && !conditions.contains_key(id)
                {
                    error(format!("hook '{}': {}", hook.id, undefined_condition(id)));
                }
            }
        }
    }
    for kind in objects.values().map(|(_, kind)| kind) {
        for name in flags(kind) {
            if is_content_id(name) {
                data.registry.flags.intern(name);
            }
        }
    }
}

pub(crate) fn check_requirement(
    requirement: &Requirement,
    has_item: &dyn Fn(&str) -> bool,
    rules: &Rules,
    error: &mut impl FnMut(String),
) {
    match requirement {
        Requirement::Item { id, .. } | Requirement::Tool { tool: id, .. } if !has_item(id) => {
            error(format!("item '{id}' is not defined by any loaded pack"));
        }
        Requirement::Flag { name, .. } => check_flag(name, error),
        Requirement::Rule { slot } => match rules.slot(slot) {
            None => error(format!("rule '{slot}' is not a rules slot")),
            Some(found) => {
                for input in found.inputs() {
                    if !OBJECT_RULE_INPUTS.contains(&input.as_str()) {
                        error(format!(
                            "rule '{slot}' declares input '{input}'; an object's rule takes only {}",
                            OBJECT_RULE_INPUTS.join(", ")
                        ));
                    }
                }
            }
        },
        _ => {}
    }
}

pub(crate) fn check_effect(
    effect: &Effect,
    has_item: &dyn Fn(&str) -> bool,
    error: &mut impl FnMut(String),
) {
    match effect {
        Effect::GiveItem { id, .. } if !has_item(id) => {
            error(format!("item '{id}' is not defined by any loaded pack"));
        }
        Effect::SetFlag { name, .. } => check_flag(name, error),
        _ => {}
    }
}

fn check_flag(name: &str, error: &mut impl FnMut(String)) {
    if !is_content_id(name) || name.split(':').nth(1) != Some("flag") {
        error(format!("flag '{name}' is not of the form pack:flag:name"));
    }
}

/// Every text key a kind names: its name, labels, failures, messages and lore.
fn text_keys(kind: &ObjectKind) -> impl Iterator<Item = &str> {
    let per_interaction = kind.interactions.iter().flat_map(|it| {
        let messages = it.effects.iter().filter_map(|e| match e {
            Effect::Message(key) => Some(key.as_str()),
            _ => None,
        });
        it.label
            .as_deref()
            .into_iter()
            .chain(it.failure.as_deref())
            .chain(messages)
    });
    let hooked = kind
        .hooks
        .iter()
        .flat_map(|h| h.then.iter().filter_map(HookEffect::text_key));
    core::iter::once(kind.name.as_str())
        .chain(per_interaction)
        .chain(kind.lore.as_ref().map(|l| l.text.as_str()))
        .chain(hooked)
        .chain(kind.trap.iter().flat_map(super::Trap::text_keys))
}

/// Every flag a kind names, in the requirements and effects of its interactions, then of its
/// hooks.
fn flags(kind: &ObjectKind) -> impl Iterator<Item = &str> {
    let hooked = kind.hooks.iter().flat_map(|hook| {
        let required = hook.requires.iter().filter_map(|r| match r {
            Requirement::Flag { name, .. } => Some(name.as_str()),
            _ => None,
        });
        let set = hook.then.iter().filter_map(|e| match e {
            HookEffect::SetFlag { name, .. } => Some(name.as_str()),
            _ => None,
        });
        required.chain(set)
    });
    let interactions = kind.interactions.iter().flat_map(|it| {
        let required = it.requires.iter().filter_map(|r| match r {
            Requirement::Flag { name, .. } => Some(name.as_str()),
            _ => None,
        });
        let set = it.effects.iter().filter_map(|e| match e {
            Effect::SetFlag { name, .. } => Some(name.as_str()),
            _ => None,
        });
        required.chain(set)
    });
    interactions.chain(hooked)
}
