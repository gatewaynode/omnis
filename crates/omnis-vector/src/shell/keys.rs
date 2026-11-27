//! The keys' table (`crate::bindings`) against the windowing layer's keys: the one place a
//! [`Key`] becomes a `KeyCode`, and what every system that reads a control's key asks.

use crate::bindings::{Bindings, Control, Key};
use bevy::prelude::*;

/// The windowing layer's key for one of ours.
#[must_use]
pub const fn code(key: Key) -> KeyCode {
    match key {
        Key::Letter(byte) => letter(byte),
        Key::Up => KeyCode::ArrowUp,
        Key::Down => KeyCode::ArrowDown,
        Key::Left => KeyCode::ArrowLeft,
        Key::Right => KeyCode::ArrowRight,
        Key::Space => KeyCode::Space,
        Key::ShiftLeft => KeyCode::ShiftLeft,
        Key::ShiftRight => KeyCode::ShiftRight,
        Key::ControlLeft => KeyCode::ControlLeft,
        Key::AltLeft => KeyCode::AltLeft,
        Key::CapsLock => KeyCode::CapsLock,
        Key::Tab => KeyCode::Tab,
        Key::Enter => KeyCode::Enter,
        Key::Backspace => KeyCode::Backspace,
        Key::PageUp => KeyCode::PageUp,
        Key::PageDown => KeyCode::PageDown,
        Key::Home => KeyCode::Home,
        Key::End => KeyCode::End,
        Key::Backquote => KeyCode::Backquote,
        Key::Minus => KeyCode::Minus,
        Key::Equal => KeyCode::Equal,
        Key::BracketLeft => KeyCode::BracketLeft,
        Key::BracketRight => KeyCode::BracketRight,
        Key::Semicolon => KeyCode::Semicolon,
        Key::Quote => KeyCode::Quote,
        Key::Comma => KeyCode::Comma,
        Key::Period => KeyCode::Period,
        Key::Slash => KeyCode::Slash,
        Key::Backslash => KeyCode::Backslash,
    }
}

const LETTERS: [KeyCode; 26] = [
    KeyCode::KeyA,
    KeyCode::KeyB,
    KeyCode::KeyC,
    KeyCode::KeyD,
    KeyCode::KeyE,
    KeyCode::KeyF,
    KeyCode::KeyG,
    KeyCode::KeyH,
    KeyCode::KeyI,
    KeyCode::KeyJ,
    KeyCode::KeyK,
    KeyCode::KeyL,
    KeyCode::KeyM,
    KeyCode::KeyN,
    KeyCode::KeyO,
    KeyCode::KeyP,
    KeyCode::KeyQ,
    KeyCode::KeyR,
    KeyCode::KeyS,
    KeyCode::KeyT,
    KeyCode::KeyU,
    KeyCode::KeyV,
    KeyCode::KeyW,
    KeyCode::KeyX,
    KeyCode::KeyY,
    KeyCode::KeyZ,
];

const fn letter(byte: u8) -> KeyCode {
    let at = byte.saturating_sub(b'A') as usize;
    if at < LETTERS.len() {
        LETTERS[at]
    } else {
        KeyCode::KeyA
    }
}

/// Ours for the windowing layer's key, when a control may have it.
#[must_use]
pub fn key_of(wanted: KeyCode) -> Option<Key> {
    Key::all().find(|key| code(*key) == wanted)
}

/// Whether a key of `control` is down.
#[must_use]
pub fn pressed(keys: &ButtonInput<KeyCode>, table: &Bindings, control: Control) -> bool {
    let bound = table.keys(control);
    bound.iter().flatten().any(|key| keys.pressed(code(*key)))
}

/// Whether a key of `control` went down this frame.
#[must_use]
pub fn just_pressed(keys: &ButtonInput<KeyCode>, table: &Bindings, control: Control) -> bool {
    let bound = table.keys(control);
    let mut bound = bound.iter().flatten();
    bound.any(|key| keys.just_pressed(code(*key)))
}

/// One for the first control held and minus one for the second: an axis.
#[must_use]
pub fn axis(keys: &ButtonInput<KeyCode>, table: &Bindings, plus: Control, minus: Control) -> f32 {
    let held = |control| f32::from(u8::from(pressed(keys, table, control)));
    held(plus) - held(minus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_a_code_of_its_own_that_reads_back() {
        let mut seen = Vec::new();
        for key in Key::all() {
            let code = code(key);
            assert!(!seen.contains(&code), "{key:?} shares {code:?}");
            assert_eq!(key_of(code), Some(key));
            seen.push(code);
        }
        assert_eq!(code(Key::Letter(b'W')), KeyCode::KeyW);
        assert_eq!(key_of(KeyCode::Escape), None);
        assert_eq!(key_of(KeyCode::Digit1), None);
    }

    #[test]
    fn a_control_is_down_while_either_of_its_keys_is() {
        let table = Bindings::default();
        let mut keys = ButtonInput::<KeyCode>::default();
        assert!(!pressed(&keys, &table, Control::Forward));
        keys.press(KeyCode::ArrowUp);
        assert!(pressed(&keys, &table, Control::Forward));
        assert!(just_pressed(&keys, &table, Control::Forward));
        assert!(!pressed(&keys, &table, Control::Back));
        assert_eq!(axis(&keys, &table, Control::Forward, Control::Back), 1.0);
        keys.press(KeyCode::KeyS);
        assert_eq!(axis(&keys, &table, Control::Forward, Control::Back), 0.0);
        keys.clear();
        assert!(pressed(&keys, &table, Control::Forward));
        assert!(!just_pressed(&keys, &table, Control::Forward));
        // A control with no key is never down.
        assert!(!pressed(&keys, &table, Control::Actions));
    }
}
