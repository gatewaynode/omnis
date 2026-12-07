//! A placement's hooks in the object form (universal hooks, step 5): one text field holding their
//! RON, so an edit of the object keeps its hooks and they can be changed in place. What they say
//! is checked by the loader when the map is checked, as everything a form writes is. A cell's
//! hook's requirements and effects are held the same way (`listed`, `read`; step 5.6).

use omnis_sim::omnis_data::ron_io;
use omnis_sim::omnis_data::{Hook, Tune};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// The longest text of a placement's hooks the form holds.
pub(super) const HOOKS_MAX: usize = 4000;

/// A placement's hooks as the form shows them: their RON on one line, nothing when none.
pub(super) fn hooks_text(hooks: &[Hook]) -> String {
    listed(hooks)
}

/// A list of the pack's shapes as a form shows it: its RON on one line, nothing when empty.
pub(super) fn listed<T: Serialize>(items: &[T]) -> String {
    if items.is_empty() {
        return String::new();
    }
    ron_io::to_compact(&items).unwrap_or_default()
}

/// The list a form's text holds, none for an empty field; an error names the field `what`.
pub(super) fn read<T: DeserializeOwned>(what: &str, text: &str) -> Result<Vec<T>, String> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    ron_io::parse(text).map_err(|e| format!("{what}: {e}"))
}

/// The hooks a form's text holds; none for an empty field.
pub(super) fn hooks_of(text: &str) -> Result<Vec<Hook>, String> {
    read("hooks", text)
}

/// What a placement changes of its kind's trap, as the form shows it; nothing when nothing.
pub(super) fn tune_text(tune: Tune) -> String {
    ron_io::to_compact(&tune).unwrap_or_default()
}

/// The tuning a form's text holds; none for an empty field.
pub(super) fn tune_of(text: &str) -> Result<Option<Tune>, String> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    ron_io::parse(text)
        .map(Some)
        .map_err(|e| format!("tune: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_s_text_gives_back_the_hooks_it_was_made_from() {
        assert_eq!(hooks_text(&[]), "");
        assert_eq!(hooks_of("  "), Ok(Vec::new()));
        let written = r#"[(id: "ward", on: Enter, phase: Before, then: [Refuse("t:text:no")]),
            (id: "plate", on: Enter, phase: After, then: [Message("t:text:click")], once: true)]"#;
        let hooks = hooks_of(written).expect("two hooks");
        assert_eq!(hooks.len(), 2);
        assert!(hooks[1].once && !hooks[0].once);
        let shown = hooks_text(&hooks);
        assert!(!shown.contains('\n') && shown.len() <= HOOKS_MAX);
        assert_eq!(hooks_of(&shown), Ok(hooks));
        let error = hooks_of("[(id: 3)]").expect_err("not a hook");
        assert!(error.starts_with("hooks: "), "{error}");
    }

    #[test]
    fn the_form_s_text_gives_back_a_trap_s_tuning() {
        assert_eq!(tune_of(" "), Ok(None));
        let tune = tune_of("(disarm_dc: Some(17), dice: Some((count: 3, sides: 6, modifier: 1)))")
            .expect("a tuning")
            .expect("some");
        assert_eq!(tune.disarm_dc, Some(17));
        assert_eq!(
            tune.dice.map(|d| (d.count, d.sides, d.modifier)),
            Some((3, 6, 1))
        );
        assert_eq!(tune_of(&tune_text(tune)), Ok(Some(tune)));
        let error = tune_of("(disarm_dc: no)").expect_err("not a tuning");
        assert!(error.starts_with("tune: "), "{error}");
    }
}
