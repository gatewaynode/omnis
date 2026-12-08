//! Screens as descriptions (presentation-ARCHITECTURE §6, VA10). Every screen outside the 3D view
//! and the fight's line drawing is plain data built here from the views, the packs' labels and
//! the screen's own state; one shell renderer draws it (`shell/screen.rs`) and one router turns a
//! press or a key into a [`Payload`] for [`apply`], which answers with an [`Effect`] the shell
//! carries out. Bevy-free, so every screen is tested without a window.
//!
//! A control is enabled, or says why not: [`Control::why_not`]. [`apply`] refuses a control that is
//! not on the screen, one that is dim, and a payload its kind does not take, before any screen
//! sees it, so the renderer and a test reach the same answer.

pub mod actions;
pub mod camp;
pub mod cast;
pub mod create_party;
pub mod debug;
pub mod defeat;
pub mod editor_files;
pub mod editor_history;
pub mod editor_menu;
pub mod editor_pick;
pub mod editor_props;
pub mod editor_resize;
pub mod editor_rules;
pub mod fight;
mod forms;
mod ids;
pub mod inventory;
pub mod load_report;
pub mod log;
pub mod loot;
pub mod nav;
pub mod new_game;
pub mod order;
mod parts;
pub mod pause;
pub mod roster;
pub mod service;
pub mod settings;
pub mod sheet;
pub mod tactics;
pub mod tactics_draft;
pub mod title;
pub mod verbs;

use crate::sim::{SimWorld, Views};
pub use forms::Forms;
pub use ids::{ControlId, Key, ScreenId};
use omnis_sim::omnis_data::Data;
use omnis_sim::{Command, Settings};
pub use parts::{Control, Kind, Panel, Row, Screen, Span};

/// What a control reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payload {
    /// Pressed, or its key.
    Press,
    /// A choice stepped left.
    Left,
    /// A choice stepped right.
    Right,
    /// A text field's new text.
    Text(String),
    /// A number set outright.
    Set(i64),
}

/// The number a `Kind::Number` holds after `payload`: one step either way, held inside
/// `min..=max`, or the number set. `apply` has refused a set outside the range already.
#[must_use]
pub fn stepped(value: i64, min: i64, max: i64, payload: &Payload) -> i64 {
    match payload {
        Payload::Left => value.saturating_sub(1).max(min),
        Payload::Press | Payload::Right => value.saturating_add(1).min(max),
        Payload::Set(n) => (*n).clamp(min, max),
        Payload::Text(_) => value,
    }
}

/// The client's own work a screen asks for: what is not a command to the simulation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostOp {
    /// Start the same game again.
    Restart,
    /// Start a new game.
    NewGame {
        /// Its seed.
        seed: u64,
        /// Its settings.
        settings: Settings,
    },
    /// Save to the quick save.
    Save,
    /// Load the quick save.
    Load {
        /// Apply the packs' migrations, which change it (M8.5 7h6): the Load screen's Apply.
        migrate: bool,
    },
    /// Write the command log as a replay.
    SaveLog,
    /// The party is made: play begins.
    Begin,
    /// List the world-folder files no save names, or delete them (M8.5 7e).
    Tidy {
        /// Delete, rather than list.
        delete: bool,
    },
    /// Reload the packs from disk under the running world, by name (M8.5 7h5).
    Reload {
        /// Apply the packs' migrations, which change the world (M8.5 7h6).
        migrate: bool,
    },
}

/// What the shell does after a control was used.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Nothing more.
    None,
    /// Send a command to the simulation, through the binder, so it is logged; then close the
    /// screen when `close` (the square's actions close, an inventory stays open).
    Command {
        /// The command.
        command: Command,
        /// Close the screen afterwards.
        close: bool,
    },
    /// The client's own work.
    Host(HostOp),
    /// Close the top screen.
    Back,
    /// Send several commands in order, stopping at the first refused; the screen stays open.
    Commands(Vec<Command>),
    /// Open a screen over this one.
    Open(ScreenId),
    /// Open the loot window on a place within reach.
    Loot(omnis_sim::ItemPlace),
    /// End the game and go back to the title.
    ToTitle,
    /// End a game not yet begun and reopen the new game's form, as it was left.
    ToNewGame,
    /// Leave the program.
    Quit,
    /// Apply the player's settings and keep them in the settings file.
    Settings(crate::settings::Prefs),
    /// Open the editor over the loaded packs, with no game (M5.4).
    OpenEditor,
    /// The editor's own act, from its menu (M5.5: Save) or a modal over it, with what the
    /// control reported (a press or an arrow's step, a modal's typed text or set number).
    Editor(crate::editor::EditAct, Payload),
    /// End a playtest and bring the parked editor back (M5.8).
    ToEditor,
}

/// Why [`apply`] did nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The screen has no such control.
    NotHere,
    /// The control is dim; its reason.
    Dim(String),
    /// The control does not take that payload.
    WrongPayload,
    /// The text is longer than the field takes; its limit in bytes.
    TooLong(usize),
    /// The number is outside the control's range.
    OutOfRange,
    /// The field takes only digits.
    NotDigits,
}

/// The game a screen looks at, when one is running.
#[derive(Clone, Copy)]
pub struct Game<'a> {
    /// The world, for trials.
    pub world: &'a SimWorld,
    /// The views, as of the last change.
    pub views: &'a Views,
    /// The current or last fight's roll log.
    pub log: &'a [String],
    /// Why the command log no longer replays, if it does not.
    pub unreplayable: Option<&'a str>,
    /// Every line of the session, for the full log.
    pub history: &'a crate::history::History,
}

/// The quick save: where it is, and whether there is one to load.
#[derive(Debug, Clone, Copy)]
pub struct Slot<'a> {
    /// Its path, relative to the working directory.
    pub path: &'a str,
    /// Whether the file is there.
    pub exists: bool,
}

impl Slot<'_> {
    /// Why Load cannot be used, when there is nothing to load.
    #[must_use]
    pub fn missing(&self) -> Option<String> {
        (!self.exists).then(|| format!("no save at {}", self.path))
    }
}

/// What every screen may read.
#[derive(Clone, Copy)]
pub struct Ctx<'a> {
    /// The packs, for labels and catalogues only (VA9).
    pub data: &'a Data,
    /// The running game, if one is.
    pub game: Option<Game<'a>>,
    /// The quick save.
    pub save: Slot<'a>,
    /// The player's settings as applied.
    pub prefs: crate::settings::Prefs,
    /// The largest interface scale the window holds, in percent.
    pub fits: u16,
    /// The editor, while it is open (M5.5): what its menu says of the document.
    pub editing: Option<EditingCtx<'a>>,
    /// The game is a playtest from the editor (M5.8): not saved, and it goes back to the editor.
    pub playtest: bool,
}

/// The open editor as its menu reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditingCtx<'a> {
    /// A map is open.
    pub open: bool,
    /// The map differs from its file.
    pub dirty: bool,
    /// What the loader would refuse, in its words.
    pub errors: &'a [String],
    /// The pack's files the picker lists (M5.9b), as the data layer lists them.
    pub files: &'a [String],
    /// The file open as text, and whether its text is unsaved.
    pub file: Option<(&'a str, bool)>,
    /// A stamp's detail being chosen (step 3b): what the picker and the properties show.
    pub pick: Option<&'a crate::editor::pick::Picking>,
    /// The history list's steps and where the map stands (step 5), with a map open.
    pub history: Option<(&'a [String], usize)>,
    /// What the rules list's search field holds.
    pub rules_filter: &'a str,
    /// The resize being asked for, while its modal is up.
    pub resize: Option<&'a crate::editor::resize::Resizing>,
    /// The id of the pack being edited: the one whose rules files open as text.
    pub pack: &'a str,
}

/// A screen with nothing on it, for one asked for without the game it needs.
pub(crate) fn empty(id: ScreenId) -> Screen {
    Screen {
        id,
        title: Span::title(""),
        panels: Vec::new(),
        keys: Vec::new(),
        message: None,
    }
}

/// The screen `id` as it stands.
#[must_use]
pub fn content(id: ScreenId, ctx: &Ctx, forms: &Forms) -> Screen {
    let mut screen = match (id, ctx.game) {
        (ScreenId::Title, _) => title::content(ctx),
        (ScreenId::NewGame, _) => new_game::content(&forms.new_game),
        (ScreenId::Settings, _) => settings::content(ctx, forms),
        (ScreenId::LoadReport, _) => load_report::content(forms),
        (ScreenId::EditorMenu, _) => editor_menu::content(ctx),
        (ScreenId::EditorFiles, _) => editor_files::content(ctx),
        (ScreenId::EditorPick, _) => editor_pick::content(ctx),
        (ScreenId::EditorProps, _) => editor_props::content(ctx),
        (ScreenId::EditorHistory, _) => editor_history::content(ctx),
        (ScreenId::EditorRules, _) => editor_rules::content(ctx),
        (ScreenId::EditorResize, _) => editor_resize::content(ctx),
        // The editor's columns are built by its layer (`shell/editor.rs`), not here.
        (
            ScreenId::EditorTools
            | ScreenId::EditorInspector
            | ScreenId::EditorBar
            | ScreenId::EditorText,
            _,
        ) => empty(id),
        (ScreenId::Debug, Some(game)) => debug::content(ctx.data, game, &forms.debug),
        (ScreenId::Pause, Some(game)) => pause::content(ctx, game),
        (ScreenId::Actions, Some(game)) => actions::content(ctx.data, game, forms),
        (ScreenId::Verbs, Some(game)) => verbs::content(ctx.data, game),
        (ScreenId::Log, Some(game)) => log::content(game, forms),
        (ScreenId::Loot, Some(game)) => loot::content(ctx.data, game, forms),
        (ScreenId::Service, Some(game)) => service::content(ctx.data, game, &forms.bank),
        (ScreenId::Inventory, Some(game)) => inventory::content(ctx.data, game, forms),
        (ScreenId::Cast, Some(game)) => cast::content(ctx.data, game, forms),
        (ScreenId::Camp, Some(game)) => camp::content(ctx.data, game, forms),
        (ScreenId::Order, Some(game)) => order::content(ctx.data, game),
        (ScreenId::Sheet, Some(game)) => sheet::content(ctx.data, game, forms),
        (ScreenId::Tactics, Some(game)) => tactics::content(ctx.data, game, forms),
        (ScreenId::Defeat, Some(game)) => defeat::content(ctx, game),
        (ScreenId::Fight, Some(game)) => fight::content(ctx.data, game, &forms.fight),
        (ScreenId::CreateParty, Some(game)) => create_party::content(ctx.data, game, &forms.create),
        (id, None) => empty(id),
    };
    screen.message.clone_from(&forms.message);
    screen
}

/// Use control `control` of screen `id` with `payload`. `entropy` seeds a game whose seed was
/// left blank; the shell passes the clock's, a test a fixed number.
///
/// # Errors
/// [`Refused`] when the screen has no such control, the control is dim, it does not take the
/// payload, the text is too long, or the number is outside its range, or the screen refuses
/// what was typed; nothing is done.
pub fn apply(
    id: ScreenId,
    ctx: &Ctx,
    forms: &mut Forms,
    control: ControlId,
    payload: &Payload,
    entropy: u64,
) -> Result<Effect, Refused> {
    let screen = content(id, ctx, forms);
    let found = screen.control(control).ok_or(Refused::NotHere)?;
    if let Some(why) = &found.why_not {
        return Err(Refused::Dim(why.clone()));
    }
    match (&found.kind, payload) {
        (Kind::Button | Kind::Icon { .. } | Kind::Swatch { .. }, Payload::Press)
        | (Kind::Choice { .. } | Kind::Flag(_), Payload::Press | Payload::Left | Payload::Right) => {
        }
        (Kind::Number { .. }, Payload::Press | Payload::Left | Payload::Right) => {}
        (Kind::Number { min, max, .. }, Payload::Set(n)) => {
            if n < min || n > max {
                return Err(Refused::OutOfRange);
            }
        }
        (Kind::Text { max, .. } | Kind::Document { max, .. }, Payload::Text(text)) => {
            if text.len() > *max {
                return Err(Refused::TooLong(*max));
            }
        }
        _ => return Err(Refused::WrongPayload),
    }
    Ok(match (id, ctx.game) {
        (ScreenId::Title, _) => title::apply(control),
        (ScreenId::NewGame, _) => new_game::apply(&mut forms.new_game, control, payload, entropy),
        (ScreenId::Pause, _) => pause::apply(control),
        (ScreenId::Settings, _) => settings::apply(ctx, forms, control, payload),
        (ScreenId::LoadReport, _) => load_report::apply(forms, control),
        (ScreenId::EditorMenu, _) => editor_menu::apply(control),
        (ScreenId::EditorFiles, _) => editor_files::apply(control),
        (ScreenId::EditorPick, _) => editor_pick::apply(control, payload),
        (ScreenId::EditorProps, _) => editor_props::apply(control, payload),
        (ScreenId::EditorHistory, _) => editor_history::apply(control, payload),
        (ScreenId::EditorRules, _) => editor_rules::apply(control, payload),
        (ScreenId::EditorResize, _) => editor_resize::apply(control, payload),
        (
            ScreenId::EditorTools
            | ScreenId::EditorInspector
            | ScreenId::EditorBar
            | ScreenId::EditorText,
            _,
        ) => Effect::None,
        (ScreenId::Debug, Some(game)) => {
            debug::apply(ctx.data, game, &mut forms.debug, control, payload)?
        }
        (ScreenId::Actions, Some(game)) => actions::apply(ctx.data, game, forms, control, payload),
        (ScreenId::Verbs, Some(game)) => verbs::apply(ctx.data, game, control),
        (ScreenId::Log, _) => log::apply(forms, control, payload),
        (ScreenId::Service, Some(game)) => service::apply(game, &mut forms.bank, control, payload)?,
        (ScreenId::Inventory, Some(game)) => {
            inventory::apply(ctx.data, game, forms, control, payload)
        }
        (ScreenId::Loot, Some(game)) => loot::apply(ctx.data, game, forms, control, payload),
        (ScreenId::Cast, Some(game)) => cast::apply(ctx.data, game, forms, control, payload),
        (ScreenId::Camp, Some(game)) => camp::apply(game, forms, control, payload),
        (ScreenId::Order, Some(game)) => order::apply(game, control),
        (ScreenId::Sheet, Some(game)) => sheet::apply(game, forms, control, payload),
        (ScreenId::Tactics, Some(game)) => tactics::apply(ctx.data, game, forms, control, payload),
        (ScreenId::Defeat, _) => defeat::apply(control),
        (ScreenId::Fight, Some(game)) => fight::apply(ctx.data, game, &mut forms.fight, control),
        (ScreenId::CreateParty, Some(game)) => {
            create_party::apply(&mut forms.create, game, control, payload)
        }
        (
            ScreenId::Actions
            | ScreenId::Verbs
            | ScreenId::CreateParty
            | ScreenId::Service
            | ScreenId::Inventory
            | ScreenId::Loot
            | ScreenId::Cast
            | ScreenId::Camp
            | ScreenId::Order
            | ScreenId::Sheet
            | ScreenId::Tactics
            | ScreenId::Fight
            | ScreenId::Debug,
            None,
        ) => Effect::None,
    })
}
