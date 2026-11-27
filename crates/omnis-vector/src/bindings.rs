//! The keys (owner, 2026-11-27: "something closer to a standard mouse and keyboard
//! configuration", every control "exposed in the gameplay config section"): one table of which
//! key does what while exploring. Every system that reads a key asks it, a button's hint is
//! read from it, and the settings change it. Bevy-free: [`Key`] is the client's own name for a
//! key, and the shell turns it into the windowing layer's.
//!
//! Not in the table, and fixed: Esc (the menu must always open), the number keys in lists and
//! the fight, the keys inside a form, and the editor's own keys. The mouse's buttons are not
//! keys: a left click acts or turns the look, a right click opens the square's actions.

use std::collections::BTreeMap;

/// Something a key does while exploring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Control {
    /// Walk forward, held.
    Forward,
    /// Walk back, held.
    Back,
    /// Sidestep left, held.
    StrafeLeft,
    /// Sidestep right, held.
    StrafeRight,
    /// Turn left, held.
    TurnLeft,
    /// Turn right, held.
    TurnRight,
    /// A quarter turn left.
    QuarterLeft,
    /// A quarter turn right.
    QuarterRight,
    /// Tilt the view up, held.
    LookUp,
    /// Tilt the view down, held.
    LookDown,
    /// The view back to level.
    Level,
    /// Do the obvious thing here, or list what can be done.
    Interact,
    /// The list of what the square offers.
    Actions,
    /// A hop of the view.
    Jump,
    /// Move faster, held.
    Run,
    /// Keep running until pressed again.
    RunLock,
    /// The camp.
    Camp,
    /// The full log.
    Log,
    /// The debug panel, in a game with developer tools.
    Debug,
}

impl Control {
    /// Every control, in the order the settings list them.
    pub const ALL: [Control; 19] = [
        Control::Forward,
        Control::Back,
        Control::StrafeLeft,
        Control::StrafeRight,
        Control::TurnLeft,
        Control::TurnRight,
        Control::QuarterLeft,
        Control::QuarterRight,
        Control::LookUp,
        Control::LookDown,
        Control::Level,
        Control::Interact,
        Control::Actions,
        Control::Jump,
        Control::Run,
        Control::RunLock,
        Control::Camp,
        Control::Log,
        Control::Debug,
    ];

    /// What the settings call it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Control::Forward => "Walk forward",
            Control::Back => "Walk back",
            Control::StrafeLeft => "Sidestep left",
            Control::StrafeRight => "Sidestep right",
            Control::TurnLeft => "Turn left",
            Control::TurnRight => "Turn right",
            Control::QuarterLeft => "Quarter turn left",
            Control::QuarterRight => "Quarter turn right",
            Control::LookUp => "Look up",
            Control::LookDown => "Look down",
            Control::Level => "Level the view",
            Control::Interact => "Interact",
            Control::Actions => "Actions list",
            Control::Jump => "Jump",
            Control::Run => "Run (hold)",
            Control::RunLock => "Run lock",
            Control::Camp => "Camp",
            Control::Log => "Log",
            Control::Debug => "Debug panel",
        }
    }

    /// Its word in the settings file.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Control::Forward => "forward",
            Control::Back => "back",
            Control::StrafeLeft => "strafe_left",
            Control::StrafeRight => "strafe_right",
            Control::TurnLeft => "turn_left",
            Control::TurnRight => "turn_right",
            Control::QuarterLeft => "quarter_left",
            Control::QuarterRight => "quarter_right",
            Control::LookUp => "look_up",
            Control::LookDown => "look_down",
            Control::Level => "level",
            Control::Interact => "interact",
            Control::Actions => "actions",
            Control::Jump => "jump",
            Control::Run => "run",
            Control::RunLock => "run_lock",
            Control::Camp => "camp",
            Control::Log => "log",
            Control::Debug => "debug",
        }
    }

    /// The control a word of the settings file names.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Control> {
        Control::ALL.into_iter().find(|c| c.word() == word)
    }

    /// The keys it has until the player says otherwise: a first, and for some a second.
    #[must_use]
    pub const fn defaults(self) -> [Option<Key>; 2] {
        const fn one(key: Key) -> [Option<Key>; 2] {
            [Some(key), None]
        }
        match self {
            Control::Forward => [Some(Key::Letter(b'W')), Some(Key::Up)],
            Control::Back => [Some(Key::Letter(b'S')), Some(Key::Down)],
            Control::StrafeLeft => one(Key::Letter(b'A')),
            Control::StrafeRight => one(Key::Letter(b'D')),
            Control::TurnLeft => one(Key::Left),
            Control::TurnRight => one(Key::Right),
            Control::QuarterLeft => one(Key::Letter(b'Q')),
            Control::QuarterRight => one(Key::Letter(b'E')),
            Control::LookUp => one(Key::PageUp),
            Control::LookDown => one(Key::PageDown),
            Control::Level => one(Key::Home),
            Control::Interact => one(Key::Letter(b'R')),
            // A right click and its button.
            Control::Actions => [None, None],
            Control::Jump => one(Key::Space),
            Control::Run => one(Key::ShiftLeft),
            Control::RunLock => one(Key::CapsLock),
            Control::Camp => one(Key::Letter(b'C')),
            Control::Log => one(Key::Letter(b'L')),
            Control::Debug => one(Key::Backquote),
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

/// A key a control may have. Esc and the number keys are not among them: they are fixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Key {
    /// A letter, as its capital's byte.
    Letter(u8),
    /// The up arrow.
    Up,
    /// The down arrow.
    Down,
    /// The left arrow.
    Left,
    /// The right arrow.
    Right,
    /// The space bar.
    Space,
    /// The left Shift.
    ShiftLeft,
    /// The right Shift.
    ShiftRight,
    /// The left Control.
    ControlLeft,
    /// The left Alt (Option).
    AltLeft,
    /// Caps Lock.
    CapsLock,
    /// Tab.
    Tab,
    /// Enter.
    Enter,
    /// Backspace.
    Backspace,
    /// Page Up.
    PageUp,
    /// Page Down.
    PageDown,
    /// Home.
    Home,
    /// End.
    End,
    /// The backtick.
    Backquote,
    /// Minus.
    Minus,
    /// Equals.
    Equal,
    /// The left bracket.
    BracketLeft,
    /// The right bracket.
    BracketRight,
    /// The semicolon.
    Semicolon,
    /// The apostrophe.
    Quote,
    /// The comma.
    Comma,
    /// The full stop.
    Period,
    /// The slash.
    Slash,
    /// The backslash.
    Backslash,
}

/// The keys that are not letters, each with its name: what a hint and the settings file say.
const NAMED: [(Key, &str); 28] = [
    (Key::Up, "Up"),
    (Key::Down, "Down"),
    (Key::Left, "Left"),
    (Key::Right, "Right"),
    (Key::Space, "Space"),
    (Key::ShiftLeft, "Left Shift"),
    (Key::ShiftRight, "Right Shift"),
    (Key::ControlLeft, "Left Ctrl"),
    (Key::AltLeft, "Left Alt"),
    (Key::CapsLock, "Caps Lock"),
    (Key::Tab, "Tab"),
    (Key::Enter, "Enter"),
    (Key::Backspace, "Backspace"),
    (Key::PageUp, "Page Up"),
    (Key::PageDown, "Page Down"),
    (Key::Home, "Home"),
    (Key::End, "End"),
    (Key::Backquote, "`"),
    (Key::Minus, "-"),
    (Key::Equal, "="),
    (Key::BracketLeft, "["),
    (Key::BracketRight, "]"),
    (Key::Semicolon, ";"),
    (Key::Quote, "'"),
    (Key::Comma, ","),
    (Key::Period, "."),
    (Key::Slash, "/"),
    (Key::Backslash, "\\"),
];

const LETTERS: [&str; 26] = [
    "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S",
    "T", "U", "V", "W", "X", "Y", "Z",
];

impl Key {
    /// Every key there is, letters first.
    pub fn all() -> impl Iterator<Item = Key> {
        let letters = (b'A'..=b'Z').map(Key::Letter);
        letters.chain(NAMED.iter().map(|(key, _)| *key))
    }

    /// Its name: on a button's hint, in the settings and in the settings file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Key::Letter(byte) => {
                let at = usize::from(byte.saturating_sub(b'A'));
                LETTERS.get(at).copied().unwrap_or("?")
            }
            other => {
                let found = NAMED.iter().find(|(key, _)| *key == other);
                found.map_or("?", |(_, name)| name)
            }
        }
    }

    /// The key a name is.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Key> {
        Key::all().find(|key| key.name() == name)
    }
}

/// The two slots a settings file's names give: an empty name is no key. `None` when there are
/// more than two, when one is no key's name, or when both are the same key.
fn named(names: &[String]) -> Option<[Option<Key>; 2]> {
    if names.len() > 2 {
        return None;
    }
    let mut keys = [None; 2];
    for (slot, name) in names.iter().enumerate() {
        if !name.is_empty() {
            keys[slot] = Some(Key::from_name(name)?);
        }
    }
    (keys[0].is_none() || keys[0] != keys[1]).then_some(keys)
}

/// A key asked for is another control's already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clash(pub Control);

/// Which keys do what.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Bindings([[Option<Key>; 2]; Control::ALL.len()]);

impl Default for Bindings {
    fn default() -> Bindings {
        Bindings(Control::ALL.map(Control::defaults))
    }
}

impl Bindings {
    /// A control's keys: the first and the second.
    #[must_use]
    pub const fn keys(&self, control: Control) -> [Option<Key>; 2] {
        self.0[control.index()]
    }

    /// The control a key belongs to.
    #[must_use]
    pub fn control_of(&self, key: Key) -> Option<Control> {
        let has = |control: &Control| self.keys(*control).contains(&Some(key));
        Control::ALL.into_iter().find(has)
    }

    /// The name of a control's first key, for a button's hint.
    #[must_use]
    pub fn hint(&self, control: Control) -> Option<&'static str> {
        let keys = self.keys(control);
        keys.iter().flatten().next().map(|key| key.name())
    }

    /// `label` with the control's key after it, as a button says it: "Camp  C".
    #[must_use]
    pub fn hinted(&self, label: &str, control: Control) -> String {
        match self.hint(control) {
            Some(key) => format!("{label}  {key}"),
            None => label.to_owned(),
        }
    }

    /// The table as the settings file keeps it: each control whose keys are not its defaults,
    /// by its word, with its keys' names, the first then the second, an empty name for none.
    /// Only what the player changed is kept, so a later change of a default reaches them.
    #[must_use]
    pub fn words(&self) -> BTreeMap<String, Vec<String>> {
        let changed = |control: &Control| self.keys(*control) != control.defaults();
        let names = |control: Control| {
            let mut names: Vec<String> = (self.keys(control).iter())
                .map(|key| key.map_or("", Key::name).to_owned())
                .collect();
            while names.last().is_some_and(String::is_empty) {
                names.pop();
            }
            (control.word().to_owned(), names)
        };
        Control::ALL
            .into_iter()
            .filter(changed)
            .map(names)
            .collect()
    }

    /// The table a settings file's `words` give, read leniently since a person may edit them. A
    /// control the file does not name, or names with a key that is not one, with more than two
    /// keys, with one key twice, or with a key a control before it has, keeps its defaults, as
    /// far as they are still free; a word that is no control is ignored. No key ever does two
    /// things.
    #[must_use]
    pub fn from_words(words: &BTreeMap<String, Vec<String>>) -> Bindings {
        let mut table = Bindings([[None; 2]; Control::ALL.len()]);
        let mut defaulted = Vec::new();
        for control in Control::ALL {
            let asked = words.get(control.word()).and_then(|names| named(names));
            let free = |keys: &[Option<Key>; 2]| {
                let mut keys = keys.iter().flatten();
                keys.all(|key| table.control_of(*key).is_none())
            };
            match asked.filter(free) {
                Some(keys) => table.0[control.index()] = keys,
                None => defaulted.push(control),
            }
        }
        for control in defaulted {
            for (slot, key) in control.defaults().into_iter().enumerate() {
                if key.is_some_and(|key| table.control_of(key).is_none()) {
                    table.0[control.index()][slot] = key;
                }
            }
        }
        table
    }

    /// Give a control's first (`slot` 0) or second key: a key, or none. A key another control
    /// has, or the control's other slot, is refused, and nothing changes.
    ///
    /// # Errors
    /// [`Clash`] naming the control that has the key.
    pub fn rebind(&mut self, control: Control, slot: usize, key: Option<Key>) -> Result<(), Clash> {
        let slot = slot.min(1);
        if let Some(key) = key
            && let Some(other) = self.control_of(key)
            && (other != control || self.keys(control)[slot] != Some(key))
        {
            return Err(Clash(other));
        }
        self.0[control.index()][slot] = key;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_owner_s_and_no_key_does_two_things() {
        let keys = Bindings::default();
        let first = |control| keys.keys(control)[0];
        assert_eq!(first(Control::Interact), Some(Key::Letter(b'R')));
        assert_eq!(first(Control::Camp), Some(Key::Letter(b'C')));
        assert_eq!(first(Control::Jump), Some(Key::Space));
        assert_eq!(first(Control::Run), Some(Key::ShiftLeft));
        assert_eq!(first(Control::RunLock), Some(Key::CapsLock));
        assert_eq!(first(Control::QuarterLeft), Some(Key::Letter(b'Q')));
        assert_eq!(first(Control::QuarterRight), Some(Key::Letter(b'E')));
        assert_eq!(
            keys.keys(Control::Forward),
            [Some(Key::Letter(b'W')), Some(Key::Up)]
        );
        assert_eq!(keys.keys(Control::Actions), [None, None]);
        let mut seen = Vec::new();
        for control in Control::ALL {
            for key in keys.keys(control).into_iter().flatten() {
                assert!(!seen.contains(&key), "{key:?} twice");
                assert_eq!(keys.control_of(key), Some(control));
                seen.push(key);
            }
        }
        assert_eq!(keys.control_of(Key::Letter(b'Z')), None);
    }

    #[test]
    fn every_control_and_key_has_a_name_of_its_own_that_reads_back() {
        for (i, control) in Control::ALL.into_iter().enumerate() {
            assert_eq!(control.index(), i, "the table is in the order of ALL");
            assert_eq!(Control::from_word(control.word()), Some(control));
            assert!(!control.label().is_empty());
        }
        assert_eq!(Control::from_word("fly"), None);
        let keys: Vec<Key> = Key::all().collect();
        assert_eq!(keys.len(), 26 + NAMED.len());
        for key in &keys {
            assert!(key.name().is_ascii() && key.name() != "?", "{key:?}");
            assert_eq!(Key::from_name(key.name()), Some(*key));
        }
        assert_eq!(Key::Letter(b'W').name(), "W");
        assert_eq!(Key::ShiftLeft.name(), "Left Shift");
        assert_eq!(Key::from_name("Esc"), None);
        assert_eq!(Key::from_name("1"), None);
    }

    #[test]
    fn a_hint_is_the_first_key_and_a_control_with_none_has_none() {
        let mut keys = Bindings::default();
        assert_eq!(keys.hinted("Camp", Control::Camp), "Camp  C");
        assert_eq!(keys.hinted("Forward", Control::Forward), "Forward  W");
        assert_eq!(keys.hinted("Actions", Control::Actions), "Actions");
        keys.rebind(Control::Forward, 0, None).unwrap();
        assert_eq!(keys.hinted("Forward", Control::Forward), "Forward  Up");
    }

    #[test]
    fn a_rebind_moves_the_key_and_a_clash_changes_nothing() {
        let mut keys = Bindings::default();
        keys.rebind(Control::Camp, 0, Some(Key::Letter(b'T')))
            .unwrap();
        assert_eq!(keys.control_of(Key::Letter(b'T')), Some(Control::Camp));
        assert_eq!(
            keys.control_of(Key::Letter(b'C')),
            None,
            "its old key is free"
        );
        let before = keys;
        let clash = keys.rebind(Control::Camp, 0, Some(Key::Letter(b'R')));
        assert_eq!(clash, Err(Clash(Control::Interact)));
        assert_eq!(keys, before);
        // Its own other slot is a clash too; the same key in the same slot is not.
        assert_eq!(
            keys.rebind(Control::Forward, 0, Some(Key::Up)),
            Err(Clash(Control::Forward))
        );
        assert_eq!(keys.rebind(Control::Forward, 1, Some(Key::Up)), Ok(()));
        assert_eq!(keys, before);
        keys.rebind(Control::Actions, 1, Some(Key::Tab)).unwrap();
        assert_eq!(keys.keys(Control::Actions), [None, Some(Key::Tab)]);
        keys.rebind(Control::Actions, 9, None).unwrap();
        assert_eq!(
            keys.keys(Control::Actions),
            [None, None],
            "a slot past the second is the second"
        );
        assert_ne!(keys, Bindings::default());
    }

    fn file(entries: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
        let own = |(word, names): &(&str, &[&str])| {
            let names = names.iter().map(|n| (*n).to_owned()).collect();
            ((*word).to_owned(), names)
        };
        entries.iter().map(own).collect()
    }

    #[test]
    fn only_what_was_changed_is_kept_and_it_reads_back() {
        let mut keys = Bindings::default();
        assert!(keys.words().is_empty(), "the defaults are not written");
        assert_eq!(Bindings::from_words(&BTreeMap::new()), keys);
        keys.rebind(Control::Camp, 0, Some(Key::Letter(b'T')))
            .unwrap();
        keys.rebind(Control::Forward, 0, None).unwrap();
        keys.rebind(Control::Actions, 1, Some(Key::Tab)).unwrap();
        keys.rebind(Control::Jump, 0, None).unwrap();
        assert_eq!(
            keys.words(),
            file(&[
                ("actions", &["", "Tab"]),
                ("camp", &["T"]),
                ("forward", &["", "Up"]),
                ("jump", &[]),
            ])
        );
        assert_eq!(Bindings::from_words(&keys.words()), keys);
    }

    #[test]
    fn an_edited_file_s_keys_are_read_leniently_and_no_key_does_two_things() {
        let read = |entries: &[(&str, &[&str])]| Bindings::from_words(&file(entries));
        let d = Bindings::default();
        // A word that is no control, a name that is no key, three keys, one key twice: the
        // defaults for that control, and the rest kept.
        let odd = read(&[
            ("fly", &["F"]),
            ("camp", &["Esc"]),
            ("log", &["J", "K", "M"]),
            ("jump", &["J", "J"]),
            ("interact", &["F"]),
        ]);
        assert_eq!(odd.keys(Control::Camp), d.keys(Control::Camp));
        assert_eq!(odd.keys(Control::Log), d.keys(Control::Log));
        assert_eq!(odd.keys(Control::Jump), d.keys(Control::Jump));
        assert_eq!(odd.keys(Control::Interact), [Some(Key::Letter(b'F')), None]);
        assert_eq!(odd.control_of(Key::Letter(b'R')), None, "R is free");
        // A key a control before it has: the later one keeps its defaults.
        let clash = read(&[("interact", &["T"]), ("camp", &["T"])]);
        assert_eq!(clash.control_of(Key::Letter(b'T')), Some(Control::Interact));
        assert_eq!(clash.keys(Control::Camp), d.keys(Control::Camp));
        // A key taken from a control the file does not name: that control goes without it.
        let taken = read(&[("interact", &["C"]), ("back", &["Up"])]);
        assert_eq!(taken.control_of(Key::Letter(b'C')), Some(Control::Interact));
        assert_eq!(taken.keys(Control::Camp), [None, None]);
        assert_eq!(taken.keys(Control::Back), [Some(Key::Up), None]);
        assert_eq!(
            taken.keys(Control::Forward),
            [Some(Key::Letter(b'W')), None],
            "the first default stays, the second was taken"
        );
        // Two controls may trade keys.
        let traded = read(&[("interact", &["C"]), ("camp", &["R"])]);
        assert_eq!(
            traded.control_of(Key::Letter(b'C')),
            Some(Control::Interact)
        );
        assert_eq!(traded.control_of(Key::Letter(b'R')), Some(Control::Camp));
        for table in [odd, clash, taken, traded] {
            let mut seen = Vec::new();
            for control in Control::ALL {
                for key in table.keys(control).into_iter().flatten() {
                    assert!(!seen.contains(&key), "{key:?} twice");
                    seen.push(key);
                }
            }
        }
    }
}
