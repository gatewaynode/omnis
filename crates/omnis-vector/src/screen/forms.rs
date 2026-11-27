//! What the screens keep between frames (`Forms`): the forms being filled and the last outcome
//! to report. Apart from `screen/mod.rs` for its size.

use super::create_party::CreateForm;
use super::new_game::NewGameForm;
use super::{ScreenId, Span, debug, fight, load_report, loot, sheet, tactics};
use omnis_sim::Command;

/// What screens keep between frames: the forms being filled, and the last outcome to report.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Forms {
    /// The new game's form; kept across Back, so it reopens as it was left.
    pub new_game: NewGameForm,
    /// The next member's draft.
    pub create: CreateForm,
    /// The last outcome to report (saved, failed to load); cleared when the screen changes.
    pub message: Option<Span>,
    /// The bank's amount in whole gold, the digits as typed; cleared when a service is entered.
    pub bank: String,
    /// The member selected in the party column: who receives a give, a potion or a spell.
    pub selected: Option<omnis_sim::omnis_core::CharacterId>,
    /// Whose kit, spells or sheet a screen shows; set when the column opens one.
    pub owner: Option<omnis_sim::omnis_core::CharacterId>,
    /// The option chosen on the road whose target is being chosen (a spell, an item's use);
    /// cleared when the screen changes, on Back and once a target is chosen.
    pub aim: Option<crate::targeting::Aim>,
    /// The member whose Attack in the party column opens the square's actions on the attack's
    /// target step: taken when that screen is shown.
    pub attacker: Option<omnis_sim::omnis_core::CharacterId>,
    /// The hit dice each member is to spend at camp, by index into the rest view's members;
    /// cleared when the screen changes and after a short rest.
    pub dice: Vec<u8>,
    /// The sheet's page, kept between openings.
    pub page: sheet::Page,
    /// The reaction the tactics screen is writing; a new one each time it opens.
    pub tactics: tactics::TacticsForm,
    /// The fight's menu step; reset when a fight starts or ends and when its turn passes.
    pub fight: fight::FightForm,
    /// The settings being edited; none until one is changed, and dropped when the screen changes
    /// (Close and Esc discard it).
    pub settings: Option<crate::settings::Prefs>,
    /// The key of the settings that waits to be pressed: a control and which of its two;
    /// dropped when the screen changes.
    pub rebind: Option<(crate::bindings::Control, u8)>,
    /// The debug panel's picks and what was typed; kept between openings, reset with the game.
    pub debug: debug::DebugForm,
    /// The full log's filter as typed; cleared when the screen changes.
    pub log_filter: String,
    /// What the packs made of the save the last Load refused, or of the world the last Reload
    /// packs refused; dropped by Close.
    pub load_report: Option<load_report::Refusal>,
    /// The loot window's place and receiver; back to the ground with no one chosen whenever
    /// another screen is on top.
    pub loot: loot::Loot,
    /// The top screen and the base as last shown, for [`Forms::shown`].
    seen: (Option<ScreenId>, Option<ScreenId>),
}

impl Forms {
    /// A command was accepted: a member was created, so the draft starts over for the next.
    pub fn accepted(&mut self, command: &Command) {
        match command {
            Command::Party(omnis_sim::PartyCommand::Create(_)) => {
                self.create = CreateForm::default();
            }
            Command::Dev(dev) => self.debug.accepted(dev),
            _ => {}
        }
    }

    /// The top screen the forms last saw.
    #[must_use]
    pub const fn seen_top(&self) -> Option<ScreenId> {
        self.seen.0
    }

    /// The screens now shown: a new top screen clears the last outcome, and entering a service
    /// clears the bank's amount.
    pub fn shown(&mut self, top: Option<ScreenId>, base: Option<ScreenId>) {
        if top != self.seen.0 {
            self.message = None;
            self.aim = None;
            if let Some(member) = self
                .attacker
                .take()
                .filter(|_| top == Some(ScreenId::Actions))
            {
                self.aim = Some(crate::targeting::Aim::attack(member));
            }
            self.dice.clear();
            self.tactics = tactics::TacticsForm::default();
            self.settings = None;
            self.rebind = None;
            self.log_filter.clear();
            if top != Some(ScreenId::Loot) {
                self.loot = loot::Loot::default();
            }
        }
        if base == Some(ScreenId::Service) && self.seen.1 != base {
            self.bank.clear();
        }
        self.seen = (top, base);
    }
}
