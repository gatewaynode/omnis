//! The signal bus's vocabulary (ARCHITECTURE.md §4.8, A16): what a signal can be about, who
//! listens, and what happened. The mechanism (saved subscriptions in call order, synchronous
//! delivery, the depth and budget limits) is the `omnis-bus` crate; a host here is the
//! simulation at a moment (time's `Sim`, combat's `Fight`), matching each subscriber and signal
//! to a handler.

use crate::deed::{Act, Bearer, Deed, Edge, Thing};
use omnis_core::{CharacterId, Level, MapId, ObjectKindId, RegionId};
use serde::{Deserialize, Serialize};

pub use omnis_bus::{Host, MAX_DEPTH, MAX_SIGNALS, drain};

/// The subscriptions, by topic, in call order. Saved with the world.
pub type Bus = omnis_bus::Bus<Topic, Subscriber>;

/// What a signal is about.
///
/// A deed is heard on the topic of what it was done to, then outward (`raise::within`): a thing,
/// its kind, its cell, its map, its region; a door's edge, its tile's cell and on; a member,
/// then the map the party stands in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Topic {
    /// A region: the party entered it.
    Region(RegionId),
    /// The fight under way.
    Battle,
    /// A map.
    Map(MapId),
    /// A cell of a map.
    Cell {
        /// The map.
        map: MapId,
        /// The level.
        level: Level,
        /// The cell.
        x: u16,
        /// The cell.
        y: u16,
    },
    /// A door.
    Edge(Edge),
    /// Every object of a kind.
    Kind(ObjectKindId),
    /// One object.
    Thing(Thing),
    /// A member of the party.
    Member(CharacterId),
}

/// Who listens. Each is a handler the simulation matches on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Subscriber {
    /// Subjective time: reconcile the region with the party (§4.4).
    Reconcile,
    /// Declared reactions answer a combat trigger (§4.7).
    Reactions,
    /// A hook a pack declares on a thing or a cell (`hooks.rs`). Worked out from the data each
    /// time a signal is raised or asked about, and never saved.
    #[serde(skip)]
    Hook(crate::hooks::HookRef),
}

/// What happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// The party entered `region`, from `from` (none at the start of a game).
    Entered {
        /// The region entered.
        region: RegionId,
        /// The region left.
        from: Option<RegionId>,
    },
    /// A moment in the fight that declared reactions may answer.
    Battle(Cue),
    /// A deed was done (`deed.rs`), with the party standing in `map`.
    Deed {
        /// Who changed what.
        deed: Deed,
        /// The map the party stood in when the command began.
        map: MapId,
    },
}

/// The topic a deed is raised on: what it was done to. A deed of the party as a whole (its
/// purse, its stores, a flag, a meeting) is raised on `map`, where the party stood.
#[must_use]
pub fn topic_of(act: &Act, map: MapId) -> Topic {
    match act {
        Act::Enter { map, level, x, y } => Topic::Cell {
            map: *map,
            level: *level,
            x: *x,
            y: *y,
        },
        Act::Door { edge, .. }
        | Act::DoorDamaged { edge, .. }
        | Act::DoorBroken { edge, .. }
        | Act::DoorCleared { edge }
        | Act::DoorRepaired { edge } => Topic::Edge(*edge),
        Act::Use { thing, .. }
        | Act::ObjectState { thing, .. }
        | Act::ObjectRemoved { thing }
        | Act::ObjectDamaged { thing, .. }
        | Act::ObjectBroken { thing }
        | Act::ObjectRepaired { thing }
        | Act::Noticed { thing, .. }
        | Act::Forgot { thing }
        | Act::Hooked {
            bearer: Bearer::Thing(thing),
            ..
        } => Topic::Thing(thing.clone()),
        Act::Hooked {
            bearer: Bearer::Cell { map, level, x, y },
            ..
        } => Topic::Cell {
            map: *map,
            level: *level,
            x: *x,
            y: *y,
        },
        Act::Hooked {
            bearer: Bearer::Member { member },
            ..
        }
        | Act::Equipped { member, .. }
        | Act::Unequipped { member, .. }
        | Act::ItemUsed { member, .. }
        | Act::Cast { caster: member, .. }
        | Act::Joined { member }
        | Act::Left { member }
        | Act::Down { member }
        | Act::Up { member }
        | Act::Death { member }
        | Act::Hurt { member, .. }
        | Act::Healed { member, .. }
        | Act::Condition { member, .. }
        | Act::Experience { member, .. }
        | Act::Level { member, .. }
        | Act::SpellLearned { member, .. } => Topic::Member(*member),
        Act::ItemMoved { .. }
        | Act::ItemGained { .. }
        | Act::ItemLost { .. }
        | Act::Encounter { .. }
        | Act::GroupCleared { .. }
        | Act::FightBegun
        | Act::FightEnded { .. }
        | Act::Rest { .. }
        | Act::Trade { .. }
        | Act::Food { .. }
        | Act::Bank { .. }
        | Act::Flag { .. }
        | Act::Gold { .. } => Topic::Map(map),
    }
}

/// A moment in the fight (ARCHITECTURE.md §4.7), by the members' marching-order slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    /// A monster's attack on `subject` is about to be judged.
    Attack {
        /// The member attacked.
        subject: usize,
    },
    /// A monster's Magic Missile is cast at `subject`.
    Missile {
        /// The member targeted.
        subject: usize,
    },
    /// A monster cast a spell.
    EnemyCast,
    /// `subject` took damage, and fell when `dying`.
    Wound {
        /// The member wounded.
        subject: usize,
        /// Whether they fell.
        dying: bool,
    },
    /// The member `caster` cast a spell.
    Cast {
        /// The member who cast.
        caster: usize,
    },
}

impl omnis_bus::Signal for Signal {
    type Topic = Topic;

    fn topic(&self) -> Topic {
        match self {
            Signal::Entered { region, .. } => Topic::Region(*region),
            Signal::Battle(_) => Topic::Battle,
            Signal::Deed { deed, map } => topic_of(&deed.act, *map),
        }
    }
}
