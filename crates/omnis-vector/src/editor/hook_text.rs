//! A placement's hooks in the object form (universal hooks, step 5): one text field holding their
//! RON, so an edit of the object keeps its hooks and they can be changed in place. What they say
//! is checked by the loader when the map is checked, as everything a form writes is.

use omnis_sim::omnis_data::Hook;
use omnis_sim::omnis_data::ron_io;

/// The longest text of a placement's hooks the form holds.
pub(super) const HOOKS_MAX: usize = 4000;

/// A placement's hooks as the form shows them: their RON on one line, nothing when none.
pub(super) fn hooks_text(hooks: &[Hook]) -> String {
    if hooks.is_empty() {
        return String::new();
    }
    ron_io::to_compact(&hooks).unwrap_or_default()
}

/// The hooks a form's text holds; none for an empty field.
pub(super) fn hooks_of(text: &str) -> Result<Vec<Hook>, String> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    ron_io::parse(text).map_err(|e| format!("hooks: {e}"))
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
}
