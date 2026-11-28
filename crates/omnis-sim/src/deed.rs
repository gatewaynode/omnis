//! Deeds: the short list of who changed what, which the bus carries (owner, 2026-11-28;
//! `tasks/plans/actions-on-the-bus.md`). The events tell a command to a client, every roll and
//! every tile seen; the deeds say what a mediator must know and a hook may answer, and no more.
//! A change is a deed only when it matters to someone else (value, ownership, the shared world,
//! or an attempt a thing could stop), happens a bounded number of times a command, and has an
//! actor and a subject that can be named.
//!
//! Each writer of such a change raises its deed where it tells its event (the owner's choice,
//! 2026-11-28: "Each writer raises"), into the [`Told`] that is passed where the events were.

use crate::event::Event;
use alloc::vec::Vec;
use core::ops::{Deref, DerefMut};
use omnis_core::{CharacterId, Facing, FlagId, Level, MapId};
use serde::{Deserialize, Serialize};

/// Who did it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Actor {
    /// The party as one: a step, a door, a purchase.
    Party,
    /// One member, named by the command.
    Member(CharacterId),
    /// A dev command: an edit no rule made.
    Dev,
}

/// What was done, to what. Ids are the engine's own, as in the journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Act {
    /// The party came to stand in a cell. A turn on the spot is no deed.
    Enter {
        /// The map.
        map: MapId,
        /// The level.
        level: Level,
        /// The cell.
        x: u16,
        /// The cell.
        y: u16,
    },
    /// A door was opened or shut, by the edge it was named by.
    Door {
        /// The map.
        map: MapId,
        /// The level.
        level: Level,
        /// The tile.
        x: u16,
        /// The tile.
        y: u16,
        /// The edge of it.
        facing: Facing,
        /// Open now.
        open: bool,
    },
    /// A flag took another value.
    Flag {
        /// The flag.
        flag: FlagId,
        /// What it was (0 when unset).
        from: i64,
        /// What it is.
        to: i64,
    },
    /// The purse changed, in copper: gained when positive, paid when negative.
    Gold {
        /// By how much.
        by: i64,
    },
}

/// One deed: who, and what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deed {
    /// Who did it.
    pub actor: Actor,
    /// What was done.
    pub act: Act,
}

/// What a command comes to: its events, in order, and its deeds, in order. It stands where the
/// list of events stood (it reads and writes as that list), so a writer tells and raises in one
/// place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    /// What happened, for a client.
    pub events: Vec<Event>,
    /// Who changed what.
    pub deeds: Vec<Deed>,
    actor: Actor,
}

impl Told {
    /// Nothing told yet, with `actor` the one whose deeds are raised.
    #[must_use]
    pub fn by(actor: Actor) -> Told {
        Told {
            events: Vec::new(),
            deeds: Vec::new(),
            actor,
        }
    }

    /// Raise a deed by the actor of this command.
    pub fn did(&mut self, act: Act) {
        self.deeds.push(Deed {
            actor: self.actor,
            act,
        });
    }
}

impl Default for Told {
    fn default() -> Told {
        Told::by(Actor::Party)
    }
}

impl Deref for Told {
    type Target = Vec<Event>;

    fn deref(&self) -> &Vec<Event> {
        &self.events
    }
}

impl DerefMut for Told {
    fn deref_mut(&mut self) -> &mut Vec<Event> {
        &mut self.events
    }
}
