//! The names a screen and its router share: which screen (`ScreenId`), which control
//! (`ControlId`, the same on every screen that has one) and a shortcut's key (`Key`). Apart
//! from `screen/mod.rs` for its size.

use super::{debug, fight, inventory, loot, roster, settings, tactics};

/// Which screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScreenId {
    /// The title: no game yet.
    Title,
    /// The new game's seed and settings.
    NewGame,
    /// A new game's party, created member by member.
    CreateParty,
    /// The game paused: save, load, leave.
    Pause,
    /// The square's actions (a right click, or Interact where nothing is the default).
    Actions,
    /// Inside a town service.
    Service,
    /// A member's kit beside the party's stores.
    Inventory,
    /// A member's spells on the road.
    Cast,
    /// The party's rest on the road: hit dice, a short or a long rest.
    Camp,
    /// The party's marching order, from the party column (owner, 2026-11-24).
    Order,
    /// A member's character sheet: stats, magic, gear.
    Sheet,
    /// A member's declared reactions, opened from the sheet.
    Tactics,
    /// The party has fallen.
    Defeat,
    /// The fight's controls: drawn by the fight screen at the arena's rectangles, never on the
    /// overlays' stack.
    Fight,
    /// The player's own settings, from the title or the pause.
    Settings,
    /// A devtools world's edits, from the pause or backtick.
    Debug,
    /// What the party can do with what is in reach, from the square's Use (M8.5 step 2b).
    Verbs,
    /// Every line of the session, filtered (owner, 2026-10-17).
    Log,
    /// What lies in a place within reach, to take (owner, 2026-11-12).
    Loot,
    /// A save the loaded packs cannot load, and why (M8.5 7h4).
    LoadReport,
    /// The editor's menu: Esc over the editor (M5.4).
    EditorMenu,
    /// The editor's file picker: a modal over the editor (M5.9b).
    EditorFiles,
    /// A stamp's detail picker: a modal over the editor (the column's step 3b).
    EditorPick,
    /// A stamp's properties: a modal over the editor, after the picker.
    EditorProps,
    /// The editor's history list (the column's step 5).
    EditorHistory,
    /// The editor's rules list: every rule, where it came from and what it beat.
    EditorRules,
    /// The map's resize: cells to add or cut on each side, and the warning before a cut.
    EditorResize,
    /// The editor's tools column, built by the editor's layer, never on the overlays' stack.
    EditorTools,
    /// The editor's inspector column, as the tools.
    EditorInspector,
    /// The editor's attribute bar over the plan (M5.6), as the tools.
    EditorBar,
    /// The editor's file text in the centre (M5.9), as the tools.
    EditorText,
}

impl ScreenId {
    /// Whether the party column stands beside this screen, so its selection can be picked
    /// while it is open (owner, P5 and P6).
    #[must_use]
    pub const fn beside_column(self) -> bool {
        matches!(
            self,
            ScreenId::Inventory
                | ScreenId::Cast
                | ScreenId::Camp
                | ScreenId::Order
                | ScreenId::Sheet
                | ScreenId::Tactics
        )
    }
}

/// A control, the same on every screen that has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControlId {
    /// The square's nth action.
    Action(u8),
    /// Close the overlay.
    Close,
    /// Leave the service.
    Leave,
    /// Start the same game again.
    StartAgain,
    /// Start a new game: open the form, or start it from the form.
    NewGame,
    /// Start the game the form describes.
    Start,
    /// The seed field.
    Seed,
    /// The save rule.
    Rule,
    /// Permadeath on or off.
    Permadeath,
    /// Back to the screen before.
    Back,
    /// Close the pause.
    Resume,
    /// Save to the quick save.
    Save,
    /// Load the quick save.
    Load,
    /// Write the command log as a replay.
    SaveLog,
    /// End the game and go back to the title.
    QuitToTitle,
    /// End a playtest and go back to the editor as it was left (M5.8).
    BackToEditor,
    /// Leave the program.
    Quit,
    /// The draft's name.
    Name,
    /// The draft's race.
    Race,
    /// The draft's class.
    Class,
    /// The draft's background.
    Background,
    /// The draft's alignment.
    Alignment,
    /// One bought score, by ability index (SRD order).
    Score(u8),
    /// One skill pick, by index into `Skill::ALL`.
    Skill(u8),
    /// Add the draft to the party.
    AddMember,
    /// The party is made: play.
    Begin,
    /// A member's entry in the party column: selects or clears them.
    Member(omnis_sim::omnis_core::CharacterId),
    /// Open one of the selected member's screens.
    Open(roster::Tool),
    /// A service's offer, by index into its view's offers.
    Offer(u16),
    /// The bank's amount, in whole gold.
    Amount,
    /// Pay the amount into the bank.
    Deposit,
    /// Draw the amount from the bank.
    Withdraw,
    /// Whose kit or spells a screen shows.
    Owner,
    /// A button of a kit's or the stores' row `at`.
    Item {
        /// The row: an index into the kit shown, or into the stores for Take.
        at: u16,
        /// What it does.
        act: inventory::ItemAct,
    },
    /// A control of the loot window.
    Loot(loot::LootAct),
    /// Cast the road spell at index `.0` of the views' casts.
    Cast(u16),
    /// The hit dice a member spends on a short rest, by index into the rest view's members.
    Dice(u8),
    /// Open the marching order.
    Order,
    /// Move a member one place in the marching order.
    Shift {
        /// Who.
        member: omnis_sim::omnis_core::CharacterId,
        /// Toward the front; else toward the back.
        up: bool,
    },
    /// Take a short rest.
    ShortRest,
    /// Take a long rest.
    LongRest,
    /// The sheet's page.
    Page,
    /// Open the member's tactics.
    Tactics,
    /// A control of the tactics screen.
    Tactic(tactics::TacticAct),
    /// A control of the fight's screen.
    Fight(fight::FightAct),
    /// One of the settings.
    Setting(settings::Field),
    /// One of a control's two keys, in the settings: pressed, it waits for the key.
    Rebind(crate::bindings::Control, u8),
    /// Every key back to its default, in the settings.
    KeyDefaults,
    /// Keep the settings as edited.
    Apply,
    /// Open the settings.
    Settings,
    /// A control of the debug panel.
    Debug(debug::DebugAct),
    /// Open the debug panel.
    OpenDebug,
    /// The verbs screen's nth button: the faced door, then each object's interactions.
    Verb(u8),
    /// The target step's nth possible target (`crate::targeting`).
    Target(u8),
    /// The full log's filter.
    LogFilter,
    /// The title's Editor button (M5.4).
    Editor,
    /// A control of the editor's layer (M5.4).
    Edit(crate::editor::EditAct),
}

/// A key a screen offers as a shortcut for one of its controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// A number key, 1 to 9.
    Digit(u8),
}
