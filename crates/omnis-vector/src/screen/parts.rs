//! What a screen is described in: its text (`Span`), its controls (`Control`, used as its
//! `Kind` says), the rows and panels that hold them and the `Screen` itself, with the hash of
//! its shape the renderer rebuilds by. Apart from `screen/mod.rs` for its size.

use super::{ControlId, Key, ScreenId};
use crate::style::{Role, Size};
use core::hash::{Hash, Hasher};

/// What a piece of text is: its words, what it means, and its size.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Span {
    /// The words.
    pub text: String,
    /// What it means, and so its colour.
    pub role: Role,
    /// Its size on the type scale.
    pub size: Size,
}

impl Span {
    /// Body text in the interface role.
    #[must_use]
    pub fn body(text: impl Into<String>) -> Span {
        Span {
            text: text.into(),
            role: Role::Interface,
            size: Size::Body,
        }
    }

    /// A heading.
    #[must_use]
    pub fn title(text: impl Into<String>) -> Span {
        Span {
            text: text.into(),
            role: Role::Title,
            size: Size::Title,
        }
    }

    /// A refusal or failure.
    #[must_use]
    pub fn alert(text: impl Into<String>) -> Span {
        Span {
            text: text.into(),
            role: Role::Alert,
            size: Size::Body,
        }
    }
}

/// How a control is used.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Pressed.
    Button,
    /// One of `options`, stepped left and right (a press steps right); `at` is the current one.
    Choice {
        /// The options' words.
        options: Vec<String>,
        /// The current option.
        at: usize,
    },
    /// A whole number from `min` to `max`, stepped left and right (a press steps right) or set
    /// outright (a slider).
    Number {
        /// The number.
        value: i64,
        /// The lowest it may be.
        min: i64,
        /// The highest it may be.
        max: i64,
    },
    /// Typed text, at most `max` bytes, on `lines` lines (more than one takes newlines).
    Text {
        /// The text.
        value: String,
        /// The most bytes it takes.
        max: usize,
        /// The lines it shows; above one, Enter breaks a line.
        lines: u8,
    },
    /// A whole file as text (M5.9c): every line shown and numbered, no wrapping, scrolled on both
    /// axes, the view following the caret.
    Document {
        /// The text.
        value: String,
        /// The most bytes it takes.
        max: usize,
    },
    /// A yes or no as a tick box (owner, 2026-11-13): a press turns it.
    Flag(bool),
    /// A square button showing the Lucide icon `name` (the owner's drawing-GUI column, 2026-10-25);
    /// pressed like a button. `chosen` is the one pressed state of a grid of them: framed and drawn
    /// white. The label is the icon's name for the text readers and is not drawn.
    Icon {
        /// The icon's name in the set.
        name: &'static str,
        /// Whether this is the grid's current one.
        chosen: bool,
    },
    /// A square button of one colour with a glyph on it (a terrain of the editor's palette);
    /// pressed like a button, `chosen` as an icon's.
    Swatch {
        /// The square's colour.
        rgb: (u8, u8, u8),
        /// The glyph drawn on it.
        glyph: char,
        /// Whether this is the grid's current one.
        chosen: bool,
    },
}

/// A control: what it is, what it says, and why it cannot be used now, if it cannot.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Control {
    /// Which control.
    pub id: ControlId,
    /// Its label.
    pub label: String,
    /// How it is used.
    pub kind: Kind,
    /// Why it cannot be used now; it is drawn dim with this reason and takes no input.
    pub why_not: Option<String>,
    /// What it is for, in a sentence or two (owner, 2026-11-13): shown in a box beside it when
    /// the pointer rests on it or it holds the keyboard.
    pub tip: Option<String>,
}

impl Control {
    /// The control with `tip` to explain it.
    #[must_use]
    pub fn explained(mut self, tip: impl Into<String>) -> Control {
        self.tip = Some(tip.into());
        self
    }

    /// A live button.
    #[must_use]
    pub fn button(id: ControlId, label: impl Into<String>) -> Control {
        Control {
            id,
            label: label.into(),
            kind: Kind::Button,
            why_not: None,
            tip: None,
        }
    }
}

/// One line of a panel: text, then controls, then text after them, side by side.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Row {
    /// The text.
    pub spans: Vec<Span>,
    /// The controls.
    pub controls: Vec<Control>,
    /// Text after the controls (a score's bonus and cost).
    pub after: Vec<Span>,
    /// The role the row's live controls are drawn in (a member's health in the party column);
    /// none draws them as interface.
    pub tint: Option<Role>,
    /// A field's row (owner, 2026-11-13): its spans are the field's name, drawn in a column of
    /// fixed width, and its controls are drawn without their names, each in its own box filling
    /// the rest of the row, so the inputs of the rows under one another start at one place.
    pub aligned: bool,
}

impl Row {
    /// A row of one span.
    #[must_use]
    pub fn text(span: Span) -> Row {
        Row {
            spans: vec![span],
            ..Row::default()
        }
    }

    /// Span `i` of the row, counting the spans after the controls on from the ones before.
    #[must_use]
    pub fn span(&self, i: usize) -> Option<&Span> {
        self.spans
            .get(i)
            .or_else(|| self.after.get(i.checked_sub(self.spans.len())?))
    }

    /// A field's row: `label` dim in the labels' column, then `control` in its own box.
    #[must_use]
    pub fn field(label: impl Into<String>, control: Control) -> Row {
        Row {
            spans: vec![Span {
                text: label.into(),
                role: Role::Dim,
                size: Size::Body,
            }],
            controls: vec![control],
            aligned: true,
            ..Row::default()
        }
    }

    /// A row of controls.
    #[must_use]
    pub fn controls(controls: Vec<Control>) -> Row {
        Row {
            controls,
            ..Row::default()
        }
    }
}

/// A block of rows.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Panel {
    /// Top to bottom.
    pub rows: Vec<Row>,
}

/// A screen: everything the renderer draws and the router may route to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Screen {
    /// Which screen.
    pub id: ScreenId,
    /// The heading.
    pub title: Span,
    /// The panels, top to bottom.
    pub panels: Vec<Panel>,
    /// Shortcuts: each names a control on this screen.
    pub keys: Vec<(Key, ControlId)>,
    /// The last outcome to report (saved, failed to load), under the panels.
    pub message: Option<Span>,
}

impl Screen {
    /// Every control, in screen order.
    pub fn controls(&self) -> impl Iterator<Item = &Control> {
        self.panels
            .iter()
            .flat_map(|p| &p.rows)
            .flat_map(|r| &r.controls)
    }

    /// The control `id`, if the screen has it.
    #[must_use]
    pub fn control(&self, id: ControlId) -> Option<&Control> {
        self.controls().find(|c| c.id == id)
    }

    /// The control a key stands for, if the screen has that key.
    #[must_use]
    pub fn key(&self, key: Key) -> Option<ControlId> {
        self.keys.iter().find(|(k, _)| *k == key).map(|(_, c)| *c)
    }

    /// A hash of the screen's shape: its panels, rows, spans' count and controls' ids, kinds,
    /// tips, whether they are live and which icon is chosen, not their words. The renderer rebuilds its
    /// nodes only when the shape changes, and rewrites the words in place otherwise.
    #[must_use]
    pub fn shape(&self) -> u64 {
        let mut h = Fnv(0xcbf2_9ce4_8422_2325);
        self.id.hash(&mut h);
        for panel in &self.panels {
            panel.rows.len().hash(&mut h);
            for row in &panel.rows {
                row.spans.len().hash(&mut h);
                for c in &row.controls {
                    let chosen = matches!(
                        c.kind,
                        Kind::Icon { chosen: true, .. } | Kind::Swatch { chosen: true, .. }
                    );
                    (
                        c.id,
                        core::mem::discriminant(&c.kind),
                        c.why_not.is_some(),
                        chosen,
                        &c.tip,
                    )
                        .hash(&mut h);
                }
                row.after.len().hash(&mut h);
                row.tint.hash(&mut h);
                row.aligned.hash(&mut h);
            }
        }
        h.0
    }
}

/// A deterministic hasher for [`Screen::shape`] (std's is seeded per process).
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}
