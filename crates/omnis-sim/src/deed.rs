//! Deeds: the short list of who changed what, which the bus carries (owner, 2026-11-28;
//! `tasks/plans/actions-on-the-bus.md`). The events tell a command to a client, every roll and
//! every tile seen; the deeds say what a mediator must know and a hook may answer, and no more.
//! A change is a deed only when it matters to someone else (value, ownership, the shared world,
//! or an attempt a thing could stop), happens a bounded number of times a command, and has an
//! actor and a subject that can be named.
//!
//! Each writer of such a change raises its deed where it tells its event (the owner's choice,
//! 2026-11-28: "Each writer raises"), into the [`Told`] that is passed where the events were.

use crate::encounter::EncounterSource;
use crate::event::CombatOutcome;
use crate::event::Event;
use alloc::string::String;
use alloc::vec::Vec;
use core::ops::{Deref, DerefMut};
use omnis_core::{
    CharacterId, ConditionId, Facing, FlagId, ItemId, Level, MapId, ServiceId, SpellId,
};
use omnis_data::{EquipSlot, Verb};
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
    /// A group of monsters on its turn in a fight, by its stack in the encounter.
    Foe(u8),
}

/// A door, by the tile and the edge of it that it was named by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Edge {
    /// The map.
    pub map: MapId,
    /// The level.
    pub level: Level,
    /// The tile.
    pub x: u16,
    /// The tile.
    pub y: u16,
    /// The edge of it.
    pub facing: Facing,
}

/// An object of a map, by its placement's id.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Thing {
    /// The map.
    pub map: MapId,
    /// The placement's id in it.
    pub id: String,
}

impl Thing {
    /// The placement `id` of `map`.
    #[must_use]
    pub fn of(map: MapId, id: &str) -> Thing {
        Thing { map, id: id.into() }
    }
}

/// What bears a hook: a thing (its own hook, or its kind's as it bears it), a bare cell, or a
/// member (a worn item's, a condition's or a feature's).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Bearer {
    /// An object.
    Thing(Thing),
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
    /// A member of the party.
    Member {
        /// Who.
        member: CharacterId,
    },
}

/// Where items are held.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Holder {
    /// A member's kit.
    Kit(CharacterId),
    /// The party's stores.
    Stores,
    /// The pile on the ground of a cell.
    Ground {
        /// The map.
        map: MapId,
        /// The level.
        level: Level,
        /// The cell.
        x: u16,
        /// The cell.
        y: u16,
    },
    /// A container.
    Thing(Thing),
}

impl Holder {
    /// The holder of what the party carries, as an event names it; none for the ground or a
    /// container, which an event names without their map.
    #[must_use]
    pub fn carried(place: &crate::event::ItemPlace) -> Option<Holder> {
        match place {
            crate::event::ItemPlace::Member(id) => Some(Holder::Kit(*id)),
            crate::event::ItemPlace::Stores => Some(Holder::Stores),
            crate::event::ItemPlace::Ground | crate::event::ItemPlace::Object(_) => None,
        }
    }

    /// The pile of `cell` in `map`.
    #[must_use]
    pub fn ground(map: MapId, cell: (Level, u16, u16)) -> Holder {
        Holder::Ground {
            map,
            level: cell.0,
            x: cell.1,
            y: cell.2,
        }
    }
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
    /// A door was opened or shut.
    Door {
        /// The door.
        edge: Edge,
        /// Open now.
        open: bool,
    },
    /// A door lost hit points to a blow. A blow that took none is no deed.
    DoorDamaged {
        /// The door.
        edge: Edge,
        /// How many it lost.
        amount: u16,
        /// How many it has left.
        left: u16,
    },
    /// A door broke; its doorway fell in with it when `collapsed`.
    DoorBroken {
        /// The door.
        edge: Edge,
        /// Whether the doorway is rubble.
        collapsed: bool,
    },
    /// A fallen doorway was cleared.
    DoorCleared {
        /// The doorway.
        edge: Edge,
    },
    /// A door was made whole.
    DoorRepaired {
        /// The door.
        edge: Edge,
    },
    /// An interaction of an object was tried: the checks were rolled and the time spent.
    Use {
        /// The object.
        thing: Thing,
        /// The verb.
        verb: Verb,
        /// Which of the kind's interactions.
        index: u8,
        /// Whether it succeeded; a `once` interaction that did is spent.
        success: bool,
    },
    /// An object went into another of its kind's states.
    ObjectState {
        /// The object.
        thing: Thing,
        /// The state it is in now.
        state: String,
    },
    /// An object was taken away for good.
    ObjectRemoved {
        /// The object.
        thing: Thing,
    },
    /// An object lost hit points to a blow. A blow that took none is no deed.
    ObjectDamaged {
        /// The object.
        thing: Thing,
        /// How many it lost.
        amount: u16,
        /// How many it has left.
        left: u16,
    },
    /// An object broke.
    ObjectBroken {
        /// The object.
        thing: Thing,
    },
    /// An object was made whole.
    ObjectRepaired {
        /// The object.
        thing: Thing,
    },
    /// Items went from one holder to another; none came into being and none were lost.
    ItemMoved {
        /// The item.
        item: ItemId,
        /// How many.
        count: u16,
        /// Where they were.
        from: Holder,
        /// Where they are.
        to: Holder,
    },
    /// Items came into a holder from outside the world's holders: bought, a thing's gift, a
    /// fight's spoils, a new member's kit, a dev grant.
    ItemGained {
        /// The item.
        item: ItemId,
        /// How many.
        count: u16,
        /// Where they are.
        to: Holder,
    },
    /// Items left a holder for good: used up, destroyed, sold.
    ItemLost {
        /// The item.
        item: ItemId,
        /// How many.
        count: u16,
        /// Where they were.
        from: Holder,
    },
    /// A member wore or wielded an item of their kit.
    Equipped {
        /// Who.
        member: CharacterId,
        /// Where.
        slot: EquipSlot,
        /// The item.
        item: ItemId,
    },
    /// A member took an item off, or the last of it left the kit.
    Unequipped {
        /// Who.
        member: CharacterId,
        /// Where it was.
        slot: EquipSlot,
        /// The item.
        item: ItemId,
    },
    /// A member used an item. One that is used up is an `ItemLost` beside this.
    ItemUsed {
        /// Who.
        member: CharacterId,
        /// The item.
        item: ItemId,
        /// Whom it went to, when it went to someone.
        receiver: Option<CharacterId>,
    },
    /// A group of monsters and the party met: come upon, struck from the road, or an ambush.
    Encounter {
        /// The map.
        map: MapId,
        /// Where the group came from; a placed one by its id.
        source: EncounterSource,
    },
    /// A group placed once is cleared from its map for good: beaten or paid off.
    GroupCleared {
        /// The map.
        map: MapId,
        /// The placement's id.
        group: String,
    },
    /// A fight began.
    FightBegun,
    /// A fight ended.
    FightEnded {
        /// How.
        outcome: CombatOutcome,
    },
    /// A member cast a spell and paid for it. Components it used up are `ItemLost` beside this.
    Cast {
        /// Who.
        caster: CharacterId,
        /// The spell.
        spell: SpellId,
        /// The spell points paid.
        points: u32,
    },
    /// The party rested: a short rest, a long one, or a night in a room.
    Rest {
        /// A long rest.
        long: bool,
    },
    /// A deal was done at a service; what it cost and gave are the deeds beside this.
    Trade {
        /// The service.
        service: ServiceId,
    },
    /// The party's food changed, in units: bought or given when positive, eaten when negative.
    Food {
        /// By how much.
        by: i64,
    },
    /// The party's balance at the bank changed, in copper.
    Bank {
        /// By how much.
        by: i64,
    },
    /// A member joined the party. Their kit and what they wear are the deeds beside this.
    Joined {
        /// Who.
        member: CharacterId,
    },
    /// A member left the party for good: the dead under permadeath, their kit moved before.
    Left {
        /// Who.
        member: CharacterId,
    },
    /// A member at no hit points went down.
    Down {
        /// Who.
        member: CharacterId,
    },
    /// A downed member got up.
    Up {
        /// Who.
        member: CharacterId,
    },
    /// A member died.
    Death {
        /// Who.
        member: CharacterId,
    },
    /// A member lost hit points to a hook's harm (a trap). A fight's wounds are not yet deeds.
    Hurt {
        /// Who.
        member: CharacterId,
        /// The damage taken, which may be more than the hit points they had.
        amount: i32,
        /// How many they have.
        hp: i32,
    },
    /// A member got hit points back. Healing that gave none is no deed.
    Healed {
        /// Who.
        member: CharacterId,
        /// How many they got.
        amount: i32,
        /// How many they have.
        hp: i32,
    },
    /// A condition came upon a member or left them.
    Condition {
        /// Who.
        member: CharacterId,
        /// The condition.
        condition: ConditionId,
        /// Upon them now.
        applied: bool,
    },
    /// A member's experience changed.
    Experience {
        /// Who.
        member: CharacterId,
        /// By how much.
        by: i64,
    },
    /// A member reached a level.
    Level {
        /// Who.
        member: CharacterId,
        /// The level they are.
        level: u8,
    },
    /// A member learned a spell.
    SpellLearned {
        /// Who.
        member: CharacterId,
        /// The spell.
        spell: SpellId,
    },
    /// The party found a hidden object.
    Noticed {
        /// The object.
        thing: Thing,
        /// Whose eye or search found it; nobody's when a spell showed it.
        by: Option<CharacterId>,
    },
    /// The party lost a find it had left untouched: it is hidden again (owner, 2026-12-01).
    Forgot {
        /// The object.
        thing: Thing,
    },
    /// A hook a pack declares answered a deed (`hooks.rs`): what it did are the deeds after
    /// this one. One marked `once` is spent.
    Hooked {
        /// What bears the hook.
        bearer: Bearer,
        /// The hook's id in its owner.
        hook: String,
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

    /// Raise the deed of `count` of `item` going `from` a holder `to` another: a move when both
    /// are named, a gain with no `from`, a loss with no `to`. None of nothing is no deed.
    pub fn items(&mut self, item: ItemId, count: u16, from: Option<Holder>, to: Option<Holder>) {
        if count == 0 {
            return;
        }
        match (from, to) {
            (Some(from), Some(to)) => self.did(Act::ItemMoved {
                item,
                count,
                from,
                to,
            }),
            (None, Some(to)) => self.did(Act::ItemGained { item, count, to }),
            (Some(from), None) => self.did(Act::ItemLost { item, count, from }),
            (None, None) => {}
        }
    }

    /// From here on the deeds are `actor`'s; returns whose they were. A fight changes hands
    /// within one command: the member's action, each stack's turn, the fight's own end.
    pub fn acting(&mut self, actor: Actor) -> Actor {
        core::mem::replace(&mut self.actor, actor)
    }

    /// Raise a deed by whoever is acting.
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
