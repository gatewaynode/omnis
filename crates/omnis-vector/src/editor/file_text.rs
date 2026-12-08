//! The editor's work on the file open as text (M5.9; the model is `files`): the text typed, a
//! file opened from the list or from the rule it wrote, the loader's check and the write.
//! Moved out of `editor/mod.rs` to keep that file under a thousand lines. Bevy-free.

use super::files::{FileEdit, Mode};
use super::{Asked, Editor};
use omnis_sim::omnis_data::Data;
use omnis_sim::omnis_data::edit::EditError;

impl Editor {
    /// The open file's text was typed into (M5.9): the model holds it, the verdict no longer
    /// holds, and the tools column's Save file follows.
    pub fn typed_file(&mut self, text: String) {
        if let Some(file) = &mut self.file
            && file.typed(text)
        {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Open as text the file that wrote rule `n` of the loaded rules, when the pack being edited
    /// supplied it and keeps it under the name its id ends in (`data/rules/<name>.ron`).
    pub(super) fn open_rule_file(&mut self, data: &Data, n: usize) -> bool {
        let Some(stands) = data.standings.values().nth(n) else {
            return false;
        };
        if stands.pack != self.session.pack() {
            self.message = Some(format!(
                "{} is the pack {}'s, not the one being edited",
                stands.file, stands.pack
            ));
            return false;
        }
        let name = stands.file.rsplit(':').next().unwrap_or_default();
        let rel = format!("data/rules/{name}.ron");
        match self.session.files() {
            Ok(files) => self.files = files,
            Err(e) => {
                self.message = Some(format!("Cannot list the files: {e}"));
                return false;
            }
        }
        match self.files.iter().position(|f| *f == rel) {
            Some(at) => self.open_file(at),
            None => {
                self.message = Some(format!("{} is not in {rel}", stands.file));
                false
            }
        }
    }

    pub(super) fn open_file(&mut self, n: usize) -> bool {
        let Some(rel) = self.files.get(n).cloned() else {
            return false;
        };
        if let Some(file) = &self.file
            && file.dirty()
        {
            self.message = Some(format!("save or revert {} first", file.rel));
            return false;
        }
        match self.session.read(&rel) {
            Ok(text) => {
                self.file = Some(FileEdit::read(rel, text));
                self.message = None;
                self.mode = Mode::Files;
                true
            }
            Err(e) => {
                self.message = Some(format!("Cannot read {rel}: {e}"));
                false
            }
        }
    }

    /// Ask the loader about the open file's text as typed (M5.9): the verdict in the message and
    /// on the file. Whether the loader takes it; none with no file open or when the check itself
    /// could not run.
    pub(super) fn check_file(&mut self, data: &Data) -> Option<bool> {
        let file = self.file.as_ref()?;
        match self.session.check(&file.rel, &file.text, data) {
            Ok(errors) => {
                let words: Vec<String> = errors.iter().map(ToString::to_string).collect();
                self.message = Some(match words.first() {
                    None => format!("The loader takes {}", file.rel),
                    Some(first) => format!("{} error(s); the first: {first}", words.len()),
                });
                let clean = words.is_empty();
                if let Some(file) = &mut self.file {
                    file.checked(words);
                }
                Some(clean)
            }
            Err(e) => {
                self.message = Some(format!("Not checked: {e}"));
                None
            }
        }
    }

    /// Write the open file exactly as typed, reseal the pack, and reopen the document when the
    /// file is the open map's own, so the plan shows what was written.
    pub(super) fn write_file(&mut self, data: &Data) -> Asked {
        let Some(file) = self.file.as_ref() else {
            return Asked::Nothing;
        };
        if let Some(why) = file.blocked_save() {
            self.message = Some(format!("Not written: {why}"));
            return Asked::Nothing;
        }
        let (rel, text) = (file.rel.clone(), file.text.clone());
        match self.session.write(&rel, &text, data) {
            Ok(sealed) => {
                if let Some(file) = &mut self.file {
                    file.written();
                }
                self.message = Some(match sealed {
                    Some(s) => format!(
                        "Wrote {rel}; {} sealed at {}",
                        self.session.pack(),
                        s.version
                    ),
                    None => format!("Wrote {rel} (a note: not sealed)"),
                });
                let own = self.session.document().is_some_and(|d| d.file() == rel);
                if own {
                    self.reopen(data);
                }
                Asked::Saved
            }
            Err(EditError::Invalid(errors)) => {
                if let Some(file) = &mut self.file {
                    file.checked(errors.iter().map(ToString::to_string).collect());
                }
                self.message = Some("Not written: the loader refuses it".to_owned());
                Asked::Nothing
            }
            Err(e) => {
                self.message = Some(format!("Not written: {e}"));
                Asked::Nothing
            }
        }
    }
}
