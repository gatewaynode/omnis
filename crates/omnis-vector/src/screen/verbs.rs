//! The verbs (M8.5 step 2b; presentation-ARCHITECTURE §6.7): everything the party can do with
//! what is in reach, one button each, opened from the square's Use when there is more than one
//! thing to do or the one thing is refused. The faced door comes first, then each group standing
//! in reach (M8.5 step 2c) by its front monster's name and count with Approach, then each object
//! in the order Use reaches them (`ObjectsView`): its name and state, then a row per interaction
//! its state offers, dim with the view's refusal (shared with `Act`, so they agree) or a trial's,
//! its checks and minutes after. What is nested in an object (a needle in a chest's lock) has no
//! heading: its buttons follow the object's own, each named for it. A verb sends its command and the screen stays open, so the next
//! thing (open, then search) is one press on; Approach closes it, as the encounter takes over.

use super::{Control, ControlId, Effect, Game, Key, Panel, Row, Screen, ScreenId, Span};
use crate::labels;
use crate::style::{Role, Size};
use omnis_sim::api::{BeingView, ObjectView, VerbView};
use omnis_sim::omnis_data::Data;
use omnis_sim::{Command, Rejection};

/// A small dim note.
fn note(text: impl Into<String>) -> Span {
    Span {
        text: text.into(),
        role: Role::Dim,
        size: Size::Small,
    }
}

/// One button of the screen: what it says and sends, why not, and whether sending it closes
/// the screen.
struct Entry {
    label: String,
    command: Command,
    why_not: Option<String>,
    after: Vec<String>,
    close: bool,
}

/// What a button belongs to, under whose heading it stands.
#[derive(Clone, Copy)]
enum Owner<'g> {
    Door,
    Being(&'g BeingView),
    Object(&'g ObjectView),
}

impl<'g> Owner<'g> {
    /// Which heading it stands under: the door's, or a group's or an object's id.
    fn key(self) -> (u8, &'g str) {
        match self {
            Owner::Door => (0, ""),
            Owner::Being(b) => (1, &b.being),
            Owner::Object(o) => (2, &o.object),
        }
    }

    /// Its heading row: "Door", a group's front monster and how many, or an object's name and
    /// state.
    fn heading(self, data: &Data) -> Row {
        let (name, note_text) = match self {
            Owner::Door => return Row::text(Span::body("Door")),
            Owner::Being(b) => (
                labels::monster(data, &b.monster),
                (b.count > 1).then(|| format!("x{}", b.count)),
            ),
            Owner::Object(o) => (
                labels::text(data, &o.name),
                (!o.state.is_empty()).then(|| o.state.clone()),
            ),
        };
        Row {
            spans: vec![Span::body(name)],
            after: note_text.map(note).into_iter().collect(),
            ..Row::default()
        }
    }
}

/// The engine's refusal of `command`, worded short; the view's when it gives one.
fn why_not(data: &Data, game: Game, view: Option<&Rejection>, command: &Command) -> Option<String> {
    let refusal = view
        .cloned()
        .or_else(|| game.world.trial(data, command).err())?;
    Some(labels::refused(data, &game.views.party, &refusal))
}

/// The faced door's button, when the party faces one.
fn door(data: &Data, game: Game) -> Option<Entry> {
    let open = game.world.faced_door(data)?;
    let command = Command::Door;
    Some(Entry {
        label: if open {
            "Close the door"
        } else {
            "Open the door"
        }
        .to_owned(),
        why_not: why_not(data, game, None, &command),
        command,
        after: Vec::new(),
        close: false,
    })
}

/// A standing group's button: go up to it, which begins the encounter.
fn approach(data: &Data, game: Game, being: &BeingView) -> Entry {
    let command = Command::Approach {
        being: being.being.clone(),
    };
    Entry {
        label: "Approach".to_owned(),
        why_not: why_not(data, game, None, &command),
        command,
        after: Vec::new(),
        close: true,
    }
}

/// An object's interaction's button.
fn verb(data: &Data, game: Game, object: &ObjectView, v: &VerbView) -> Entry {
    let command = Command::Act {
        object: object.object.clone(),
        verb: v.verb,
        option: v.option,
    };
    let mut after: Vec<String> = v
        .checks
        .iter()
        .map(|c| labels::check_weighed(data, &game.views.party, c))
        .collect();
    if v.minutes > 0 {
        after.push(format!("{} min", v.minutes));
    }
    Entry {
        label: v.label.as_deref().map_or_else(
            || labels::verb(v.verb),
            |key| labels::text(data, key).to_owned(),
        ),
        why_not: why_not(data, game, v.refusal.as_ref(), &command),
        command,
        after,
        close: false,
    }
}

/// Every button in screen order, each with what it belongs to.
fn entries<'g>(data: &Data, game: Game<'g>) -> Vec<(Owner<'g>, Entry)> {
    let mut out: Vec<_> = door(data, game)
        .map(|d| (Owner::Door, d))
        .into_iter()
        .collect();
    for being in &game.views.objects.beings {
        out.push((Owner::Being(being), approach(data, game, being)));
    }
    let objects = &game.views.objects.objects;
    let listed = |id: &str| objects.iter().any(|o| o.object == id);
    for object in objects {
        // What is nested in a thing stands under that thing's heading, after its own buttons.
        if object.inside.as_deref().is_some_and(listed) {
            continue;
        }
        let own = object.verbs.iter().map(|v| verb(data, game, object, v));
        out.extend(own.map(|entry| (Owner::Object(object), entry)));
        let within = objects
            .iter()
            .filter(|o| o.inside.as_deref() == Some(object.object.as_str()));
        for nested in within {
            let name = labels::text(data, &nested.name);
            for v in &nested.verbs {
                let mut entry = verb(data, game, nested, v);
                entry.label = format!("{}: {name}", entry.label);
                out.push((Owner::Object(object), entry));
            }
        }
    }
    out
}

/// The screen: Close, then the door, each standing group and each object with its buttons.
#[must_use]
pub fn content(data: &Data, game: Game) -> Screen {
    let mut rows = vec![Row::controls(vec![Control::button(
        ControlId::Close,
        "Close",
    )])];
    let entries = entries(data, game);
    if entries.is_empty() {
        rows.push(Row::text(Span::body("Nothing within reach")));
    }
    let mut keys = Vec::new();
    let mut heading = None;
    for (at, (owner, entry)) in (0u8..).zip(entries) {
        if heading != Some(owner.key()) {
            heading = Some(owner.key());
            rows.push(owner.heading(data));
        }
        let id = ControlId::Verb(at);
        if at < 9 {
            keys.push((Key::Digit(at + 1), id));
        }
        rows.push(Row {
            controls: vec![Control {
                why_not: entry.why_not,
                ..Control::button(id, entry.label)
            }],
            after: entry.after.into_iter().map(note).collect(),
            ..Row::default()
        });
    }
    Screen {
        id: ScreenId::Verbs,
        title: Span::title("Within reach"),
        panels: vec![Panel { rows }],
        keys,
        message: None,
    }
}

/// A verb sends its command and the screen stays open (Approach's closes it); Close closes it.
/// The control was found live on the screen as it stands.
#[must_use]
pub fn apply(data: &Data, game: Game, control: ControlId) -> Effect {
    match control {
        ControlId::Verb(at) => {
            entries(data, game)
                .into_iter()
                .nth(usize::from(at))
                .map_or(Effect::None, |(_, e)| Effect::Command {
                    command: e.command,
                    close: e.close,
                })
        }
        _ => Effect::Back,
    }
}
