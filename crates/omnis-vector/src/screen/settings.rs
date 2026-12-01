//! The settings (parity P8, presentation-ARCHITECTURE §10.5): the player's own choices, edited as a
//! draft and kept only when Apply is pressed (owner, 2026-10-11); Close and Esc drop the draft.
//! Opened from the title and from the pause. A scale larger than the window holds says how far it
//! fits (`settings::fits`); the interface draws at that. The settings are the client's: they never reach
//! the world or a save.
//!
//! Three sections (owner, 2026-11-27; `tasks/plans/standard-controls.md` step 5): the display,
//! the gameplay, and the keys, a row for every control of `crate::bindings` with its two keys.
//! A key's button waits for the next key pressed ([`take_key`]); Esc ends the wait, a key
//! another control has is refused and that control named, the waiting button pressed again
//! leaves the control without that key, and Defaults gives every key back. The keys are part of
//! the draft: nothing changes until Apply.

use super::{
    Control, ControlId, Ctx, Effect, Forms, Kind, Panel, Payload, Row, Screen, ScreenId, Span,
};
use crate::bindings::{self, Bindings, Clash};
use crate::look::LevelOnStep;
use crate::settings::{
    FIND_FADES, Face, Prefs, Quality, RUN_SPEEDS, SCALE_MAX, SCALE_MIN, SCALE_STEP,
};
use crate::style::Role;

/// A time of [`FIND_FADES`] as its choice's word.
#[must_use]
pub fn fade_word(secs: u16) -> String {
    if secs == 0 {
        "never".to_owned()
    } else {
        format!("{secs} s")
    }
}

/// One setting on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    /// Reduced motion.
    Motion,
    /// The floor grid.
    Grid,
    /// The quality preset.
    Quality,
    /// The typeface.
    Font,
    /// The interface scale.
    Scale,
    /// When a step levels the view.
    Level,
    /// How fast a run is.
    RunSpeed,
    /// Whether Caps Lock locks the run.
    RunLock,
    /// How long a find's message box is shown.
    FindFade,
}

/// The scales offered, smallest first.
fn scales() -> impl Iterator<Item = u16> {
    (SCALE_MIN..=SCALE_MAX).step_by(usize::from(SCALE_STEP))
}

/// The draft shown: the one being edited, else the settings as applied.
#[must_use]
pub fn draft(ctx: &Ctx, forms: &Forms) -> Prefs {
    forms.settings.unwrap_or(ctx.prefs)
}

fn choice(field: Field, label: &str, options: Vec<String>, at: usize) -> Row {
    Row::controls(vec![Control {
        id: ControlId::Setting(field),
        label: label.to_owned(),
        kind: Kind::Choice { options, at },
        why_not: None,
        tip: None,
    }])
}

fn words(options: &[&str]) -> Vec<String> {
    options.iter().map(|&o| o.to_owned()).collect()
}

/// A section's heading.
fn heading(text: &str) -> Row {
    Row::text(Span {
        role: Role::Title,
        ..Span::body(text)
    })
}

fn dim(text: impl Into<String>) -> Row {
    Row::text(Span {
        role: Role::Dim,
        ..Span::body(text)
    })
}

/// What a key's button says while it waits.
pub const WAITING: &str = "Press a key";

/// A control's row of the keys: its name, then its first key and its second.
fn key_row(
    keys: &Bindings,
    waiting: Option<(bindings::Control, u8)>,
    of: bindings::Control,
) -> Row {
    let button = |slot: u8| {
        let label = if waiting == Some((of, slot)) {
            WAITING
        } else {
            keys.keys(of)[usize::from(slot)].map_or("none", bindings::Key::name)
        };
        Control::button(ControlId::Rebind(of, slot), label)
    };
    Row {
        spans: vec![Span {
            role: Role::Dim,
            ..Span::body(of.label())
        }],
        controls: vec![button(0), button(1)],
        aligned: true,
        ..Row::default()
    }
}

/// The screen: the display and the gameplay on the left with Apply and Close, the keys on the
/// right.
#[must_use]
pub fn content(ctx: &Ctx, forms: &Forms) -> Screen {
    let d = draft(ctx, forms);
    let mut apply = Control::button(ControlId::Apply, "Apply");
    apply.why_not = (d == ctx.prefs).then(|| "nothing changed".to_owned());
    let left = vec![
        heading("DISPLAY"),
        choice(
            Field::Motion,
            "Reduced motion",
            words(&["off", "on"]),
            usize::from(d.reduced_motion),
        ),
        choice(
            Field::Grid,
            "Floor grid",
            words(&["hidden", "shown"]),
            usize::from(d.grid),
        ),
        choice(
            Field::Quality,
            "Quality",
            Quality::ALL.iter().map(|q| q.word().to_owned()).collect(),
            Quality::ALL
                .iter()
                .position(|q| *q == d.quality)
                .unwrap_or(0),
        ),
        choice(
            Field::Font,
            "Font",
            Face::ALL.iter().map(|f| f.label().to_owned()).collect(),
            Face::ALL.iter().position(|f| *f == d.font).unwrap_or(0),
        ),
        Row {
            after: (d.scale > ctx.fits)
                .then(|| Span {
                    role: Role::Dim,
                    ..Span::body(format!("{}% fits this window", ctx.fits))
                })
                .into_iter()
                .collect(),
            ..choice(
                Field::Scale,
                "Interface scale",
                scales().map(|s| format!("{s}%")).collect(),
                scales().position(|s| s == d.scale).unwrap_or(0),
            )
        },
        heading("GAMEPLAY"),
        choice(
            Field::RunSpeed,
            "Run speed",
            RUN_SPEEDS.iter().map(|s| format!("{s}%")).collect(),
            RUN_SPEEDS
                .iter()
                .position(|s| *s == d.run_speed)
                .unwrap_or(0),
        ),
        choice(
            Field::RunLock,
            "Run lock key keeps running",
            words(&["off", "on"]),
            usize::from(d.caps_run_lock),
        ),
        choice(
            Field::Level,
            "Level view on step",
            LevelOnStep::ALL
                .iter()
                .map(|l| l.label().to_owned())
                .collect(),
            LevelOnStep::ALL
                .iter()
                .position(|l| *l == d.level_on_step)
                .unwrap_or(0),
        ),
        choice(
            Field::FindFade,
            "Find messages fade",
            FIND_FADES.iter().map(|s| fade_word(*s)).collect(),
            FIND_FADES
                .iter()
                .position(|s| *s == d.find_fade)
                .unwrap_or(0),
        ),
        Row::controls(vec![apply, Control::button(ControlId::Close, "Close")]),
    ];
    let mut defaults = Control::button(ControlId::KeyDefaults, "Defaults");
    defaults.why_not = (d.keys == Bindings::default()).then(|| "these are the defaults".to_owned());
    let mut right = vec![
        heading("KEYS"),
        dim("Press a key's button, then the key. Esc cancels; the button again clears it."),
    ];
    right.extend(
        bindings::Control::ALL
            .into_iter()
            .map(|of| key_row(&d.keys, forms.rebind, of)),
    );
    right.push(Row::controls(vec![defaults]));
    Screen {
        id: ScreenId::Settings,
        title: Span::title("SETTINGS"),
        panels: vec![Panel { rows: left }, Panel { rows: right }],
        keys: Vec::new(),
        message: None,
    }
}

/// The key pressed while one of the settings' keys waits ([`Forms::rebind`]): `None` is Esc,
/// which only ends the wait. The key goes to the draft, or is refused with the control that
/// has it named and nothing changed. Whether a key waited.
pub fn take_key(prefs: Prefs, forms: &mut Forms, key: Option<bindings::Key>) -> bool {
    let Some((of, slot)) = forms.rebind.take() else {
        return false;
    };
    forms.message = None;
    let Some(key) = key else {
        return true;
    };
    let mut d = forms.settings.unwrap_or(prefs);
    match d.keys.rebind(of, usize::from(slot), Some(key)) {
        Ok(()) => forms.settings = Some(d),
        Err(Clash(other)) => {
            forms.message = Some(Span::alert(format!(
                "{} is the key of {}: not changed",
                key.name(),
                other.label()
            )));
        }
    }
    true
}

/// `options` stepped once from `at`: left goes back, a press or right goes on, round.
fn step<T: Copy + PartialEq>(options: &[T], now: T, payload: &Payload) -> T {
    let n = options.len();
    let at = options.iter().position(|o| *o == now).unwrap_or(0);
    options[match payload {
        Payload::Left => (at + n - 1) % n,
        _ => (at + 1) % n,
    }]
}

/// What each control asks of the shell.
#[must_use]
pub fn apply(ctx: &Ctx, forms: &mut Forms, control: ControlId, payload: &Payload) -> Effect {
    let mut d = draft(ctx, forms);
    // Any other control ends a key's wait.
    let waiting = forms.rebind.take();
    match control {
        ControlId::Rebind(of, slot) => {
            if waiting == Some((of, slot)) {
                // Its own button again: no key.
                if d.keys.rebind(of, usize::from(slot), None).is_ok() {
                    forms.settings = Some(d);
                }
            } else {
                forms.rebind = Some((of, slot.min(1)));
            }
            forms.message = None;
            Effect::None
        }
        ControlId::KeyDefaults => {
            d.keys = Bindings::default();
            forms.settings = Some(d);
            forms.message = None;
            Effect::None
        }
        ControlId::Setting(field) => {
            match field {
                Field::Motion => d.reduced_motion = step(&[false, true], d.reduced_motion, payload),
                Field::Grid => d.grid = step(&[false, true], d.grid, payload),
                Field::Quality => d.quality = step(&Quality::ALL, d.quality, payload),
                Field::Font => d.font = step(&Face::ALL, d.font, payload),
                Field::Level => d.level_on_step = step(&LevelOnStep::ALL, d.level_on_step, payload),
                Field::RunSpeed => d.run_speed = step(&RUN_SPEEDS, d.run_speed, payload),
                Field::RunLock => d.caps_run_lock = step(&[false, true], d.caps_run_lock, payload),
                Field::FindFade => d.find_fade = step(&FIND_FADES, d.find_fade, payload),
                Field::Scale => {
                    let all: Vec<u16> = scales().collect();
                    d.scale = step(&all, d.scale, payload);
                }
            }
            forms.settings = Some(d);
            Effect::None
        }
        ControlId::Apply => Effect::Settings(d),
        ControlId::Close => Effect::Back,
        _ => Effect::None,
    }
}
