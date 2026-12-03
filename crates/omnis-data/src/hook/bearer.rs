//! The hooks of what a member bears (character hooks, step 7): a worn item, a condition, a
//! feature. Their own shape as each file is read, then what they name in other files.

use super::{Hook, HookEffect, Owner, problems};
use crate::content::RawContent;
use crate::error::DataError;
use crate::limits::MAX_HOOKS_PER_BEARER;
use crate::loader::Data;
use crate::object::Requirement;
use crate::object::check::{check_effect, check_requirement};
use std::path::Path;

/// The shape of a bearer's hooks, as errors of its `file`, each led by `lead` (a feature's
/// name, where a file holds several).
pub(crate) fn validate(hooks: &[Hook], lead: &str, file: &Path, errors: &mut Vec<DataError>) {
    for problem in problems(hooks, Owner::Bearer, MAX_HOOKS_PER_BEARER) {
        errors.push(DataError::new(file, format!("{lead}{problem}")));
    }
}

/// Every bearer's hooks with the file that declares them.
fn borne(raw: &RawContent) -> impl Iterator<Item = (&Path, &[Hook])> {
    let items = raw.items.values().map(|(f, item)| (f, &item.hooks));
    let conditions = raw.conditions.values().map(|(f, c)| (f, &c.hooks));
    let races =
        (raw.races.values()).flat_map(|(f, r)| r.features.iter().map(move |x| (f, &x.hooks)));
    let backgrounds = raw.backgrounds.values().map(|(f, b)| (f, &b.feature.hooks));
    let classes =
        (raw.classes.values()).flat_map(|(f, c)| c.features.iter().map(move |x| (f, &x.hooks)));
    items
        .chain(conditions)
        .chain(races)
        .chain(backgrounds)
        .chain(classes)
        .map(|(file, hooks)| (file.as_path(), hooks.as_slice()))
}

/// What the bearers' hooks name beyond themselves: items, rules, flags, conditions and text
/// keys. Called once the kinds' flags are interned, and before the content is.
pub(crate) fn check(raw: &RawContent, data: &Data, errors: &mut Vec<DataError>) {
    let has_item = |id: &str| raw.items.contains_key(id);
    let flagged =
        |name: &str| raw.flags.contains_key(name) || data.registry.flags.get(name).is_some();
    for (file, hooks) in borne(raw) {
        for hook in hooks {
            let mut error = |message: String| {
                errors.push(DataError::new(
                    file,
                    format!("hook '{}': {message}", hook.id),
                ));
            };
            let flag = |name: &str, error: &mut dyn FnMut(String)| {
                if crate::manifest::is_content_id(name) && !flagged(name) {
                    error(format!(
                        "flag '{name}' is not declared (data/flags) nor named by a kind"
                    ));
                }
            };
            for requirement in &hook.requires {
                check_requirement(requirement, &has_item, &data.rules, &mut error);
                if let Requirement::Flag { name, .. } = requirement {
                    flag(name, &mut error);
                }
            }
            for effect in &hook.then {
                if let Some(key) = effect.text_key()
                    && data.registry.text.get(key).is_none()
                {
                    error(format!("text key '{key}' is not defined in any language"));
                }
                if let Some(effect) = effect.as_object() {
                    check_effect(&effect, &has_item, &mut error);
                }
                match effect {
                    HookEffect::SetFlag { name, .. } => flag(name, &mut error),
                    HookEffect::Condition { id, .. } if !raw.conditions.contains_key(id) => {
                        error(undefined_condition(id));
                    }
                    _ => {}
                }
            }
        }
    }
}

/// The error of a hook's condition no pack defines.
pub(crate) fn undefined_condition(id: &str) -> String {
    format!("condition '{id}' is not defined by any loaded pack")
}
