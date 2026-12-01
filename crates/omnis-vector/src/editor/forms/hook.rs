//! A cell's hook's form (universal hooks, step 5.6): its id and cell, what it answers and when,
//! whether it answers once, and its requirements and effects as text in the pack's own form.
//! What the loader refuses of a cell's hook on its shape alone (`Hook::problems`), the form
//! refuses in the loader's words; what a hook names (text keys, flags, items, doors, cells) is
//! the loader's to check on the map as it then stands, as for everything a form writes.

use super::fields::{ID_MAX, coordinate, free_id, u16_of};
use super::{Placing, id_taken};
use crate::editor::form::{self, At, Form, FormKind};
use crate::editor::hook_text::{HOOKS_MAX, listed, read};
use omnis_sim::omnis_data::hook::{CellHook, Hook, HookEffect, HookOn, Owner, Phase};
use omnis_sim::omnis_data::{Data, MapDef};

/// What a cell's hook may answer: a cell is not used, so no verb.
const ONS: [HookOn; 2] = [HookOn::Enter, HookOn::Door];
const PHASES: [Phase; 3] = [Phase::Before, Phase::During, Phase::After];

/// The first text a hook says, when it says any: what its stamp is chosen and listed by.
#[must_use]
pub fn said(hook: &Hook) -> Option<&str> {
    hook.then.iter().find_map(HookEffect::text_key)
}

/// A hook's form; a new one takes a free id and says the text `detail` names (the packs' first
/// key when none) after the cell is entered.
pub(super) fn hook(
    def: &MapDef,
    data: &Data,
    at: At,
    was: Option<&CellHook>,
    detail: Option<&str>,
) -> Form {
    let id = was.map_or_else(
        || free_id("hook", (at.x, at.y), |id| id_taken(def, Placing::Hook, id)),
        |h| h.hook.id.clone(),
    );
    let was = was.map(|h| &h.hook);
    let then = was.map_or_else(
        || {
            let key = detail.or_else(|| data.registry.text.names().min());
            key.map_or_else(String::new, |key| {
                listed(&[HookEffect::Message(key.to_owned())])
            })
        },
        |h| listed(&h.then),
    );
    let on = was.and_then(|h| ONS.iter().position(|o| *o == h.on));
    let phase = was.and_then(|h| PHASES.iter().position(|p| *p == h.phase));
    Form::new(
        FormKind::Hook,
        was.map_or_else(
            || format!("Hook at ({}, {})", at.x, at.y),
            |h| format!("Hook {}", h.id),
        ),
        at,
        vec![
            form::text("id", &id, ID_MAX),
            coordinate("x", at.x, def.width),
            coordinate("y", at.y, def.height),
            form::choice(
                "on",
                ONS.iter().map(|o| format!("{o:?}")).collect(),
                on.unwrap_or(0),
            ),
            form::choice(
                "phase",
                PHASES.iter().map(|p| format!("{p:?}")).collect(),
                phase.unwrap_or(2),
            ),
            form::flag("once", was.is_some_and(|h| h.once)),
            form::text(
                "requires",
                &was.map_or_else(String::new, |h| listed(&h.requires)),
                HOOKS_MAX,
            ),
            form::text("then", &then, HOOKS_MAX),
        ],
        Vec::new(),
    )
}

impl Form {
    /// The cell's hook the form's fields describe, sound in its own shape.
    pub(super) fn hook_fields(&self) -> Result<CellHook, String> {
        let hook = Hook {
            id: form::id(self.text_of("id"))?,
            on: ONS
                .get(self.chosen_of("on"))
                .copied()
                .unwrap_or(HookOn::Enter),
            phase: PHASES
                .get(self.chosen_of("phase"))
                .copied()
                .unwrap_or(Phase::After),
            when_state: None,
            requires: read("requires", self.text_of("requires"))?,
            then: read("then", self.text_of("then"))?,
            once: self.flag_of("once"),
        };
        if let Some(problem) = hook.problems(Owner::Cell).into_iter().next() {
            return Err(problem);
        }
        Ok(CellHook {
            level: self.at.level,
            x: u16_of(self.number_of("x")),
            y: u16_of(self.number_of("y")),
            hook,
        })
    }
}
