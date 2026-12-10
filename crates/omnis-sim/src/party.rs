//! The party: up to six members in marching order, the shared purse and larder, and the
//! commands that build and reorder it (PRD §7.1, D10).

use crate::command::Rejection;
use crate::deed::{Act, Told};
use crate::event::{ActorRef, Event};
use crate::names::id_of;
use crate::tactics::{self, TacticsCommand};
use crate::world::World;
use alloc::vec::Vec;
use omnis_core::{CharacterId, ConditionId, ItemId, Pcg32, RollTrace, StreamName, money};
use omnis_data::{Data, Proficiency};
use omnis_rules::{
    ActiveEffect, Character, DeathSaves, Draft, condition_id, create, pick_expertise,
};
use serde::{Deserialize, Serialize};

/// Slots when the rules give no `party_slots` value.
pub const DEFAULT_SLOTS: usize = 6;
/// Front-row size when the rules give no `front_row` value.
pub const DEFAULT_FRONT_ROW: usize = 3;

/// The party. Member order is marching order: the first `front_row` members can melee and be
/// meleed, the rest are the back row.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Party {
    /// Members in marching order.
    pub members: Vec<Character>,
    /// The purse in copper pieces, the smallest coin (`omnis_core::money`; save schema 5).
    /// The name is kept from when it counted whole gold.
    pub gold: u32,
    /// Deprecated and never written: spell components are items in `inventory` (the gem item
    /// first). Kept so saves and the protocol keep their shape.
    pub gems: u32,
    /// Food units.
    pub food: u32,
    /// Shared items as `(item, count)`.
    pub inventory: Vec<(ItemId, u16)>,
    /// The next character id to hand out.
    pub next_character: u32,
    /// Party-wide spell effects in force (light); only live ones are kept.
    #[serde(default)]
    pub effects: Vec<ActiveEffect>,
    /// Copper held for the party at the bank.
    #[serde(default)]
    pub bank: u32,
    /// The party clock's `elapsed` at the end of the last long rest, if any.
    #[serde(default)]
    pub last_long_rest: Option<i64>,
}

impl Party {
    /// Coin into the purse, in copper. With [`Party::pay`] the only writers of the purse in play
    /// (actions on the bus, B1): whoever calls tells what it was for.
    pub(crate) fn gain(&mut self, amount: u32, told: &mut Told) {
        let had = self.gold;
        self.gold = had.saturating_add(amount);
        Self::purse(had, self.gold, told);
    }

    /// Coin out of the purse, in copper. The caller has checked the purse holds it.
    pub(crate) fn pay(&mut self, cost: u32, told: &mut Told) {
        let had = self.gold;
        self.gold = had.saturating_sub(cost);
        Self::purse(had, self.gold, told);
    }

    /// Set the food the party carries, with its deed; none when it is what it was.
    pub(crate) fn larder(&mut self, food: u32, told: &mut Told) {
        if food != self.food {
            told.did(Act::Food {
                by: i64::from(food) - i64::from(self.food),
            });
            self.food = food;
        }
    }

    /// Set the balance at the bank, with its deed; none when it is what it was.
    pub(crate) fn banked(&mut self, bank: u32, told: &mut Told) {
        if bank != self.bank {
            told.did(Act::Bank {
                by: i64::from(bank) - i64::from(self.bank),
            });
            self.bank = bank;
        }
    }

    /// The deed of a purse that changed; none when it holds what it held.
    fn purse(had: u32, has: u32, told: &mut Told) {
        if had != has {
            told.did(Act::Gold {
                by: i64::from(has) - i64::from(had),
            });
        }
    }

    /// The members' identities in marching order: what a script word's slots resolve against.
    #[must_use]
    pub fn ids(&self) -> Vec<CharacterId> {
        self.members.iter().map(|m| m.id).collect()
    }

    /// The marching-order slot of the member with this identity; commands name members by id
    /// (protocol 2), the party's own lists are in marching order.
    ///
    /// # Errors
    /// [`Rejection::NoSuchMember`] when no member has the id.
    pub fn slot_of(&self, member: CharacterId) -> Result<u8, Rejection> {
        self.members
            .iter()
            .position(|m| m.id == member)
            .and_then(|slot| u8::try_from(slot).ok())
            .ok_or(Rejection::NoSuchMember { member })
    }
}

/// A change to the party.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PartyCommand {
    /// Create a character from a draft and add it to the last free slot.
    Create(Draft),
    /// Set the marching order: every member, each once, front first.
    Reorder {
        /// The members in their new order.
        order: Vec<CharacterId>,
    },
    /// A change to a member's tactics: the reactions switch, or a declared reaction.
    Tactics(TacticsCommand),
    /// A choice a member owes, made for good.
    Pick {
        /// The member who chooses.
        member: CharacterId,
        /// What they choose.
        pick: Pick,
    },
}

/// A choice a member makes for good. Open for the choices to come.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pick {
    /// Expertise in one of the member's proficiencies (SRD): proficiency counts twice there.
    Expertise(Proficiency),
}

/// How many members the rules allow.
#[must_use]
pub fn slots(data: &Data) -> usize {
    data.rules
        .value("party_slots")
        .and_then(|v| usize::try_from(v).ok())
        .unwrap_or(DEFAULT_SLOTS)
}

/// How many members stand in the front row.
#[must_use]
pub fn front_row(data: &Data) -> usize {
    data.rules
        .value("front_row")
        .and_then(|v| usize::try_from(v).ok())
        .unwrap_or(DEFAULT_FRONT_ROW)
}

/// Apply a party command. Validation completes before anything changes, so a rejection
/// leaves the world as it was.
pub(crate) fn apply(
    world: &mut World,
    data: &Data,
    command: &PartyCommand,
    events: &mut Told,
) -> Result<(), Rejection> {
    match command {
        PartyCommand::Create(draft) => create_member(world, data, draft, events)?,
        PartyCommand::Reorder { order } => reorder(world, order)?,
        PartyCommand::Tactics(command) => return tactics::apply(world, data, command, events),
        PartyCommand::Pick { member, pick } => {
            let found = world.party.members.iter_mut().find(|m| m.id == *member);
            let sheet = found.ok_or(Rejection::NoSuchMember { member: *member })?;
            let Pick::Expertise(what) = pick;
            pick_expertise(sheet, data, what).map_err(Rejection::Pick)?;
        }
    }
    events.push(Event::PartyChanged);
    Ok(())
}

fn create_member(
    world: &mut World,
    data: &Data,
    draft: &Draft,
    events: &mut Told,
) -> Result<(), Rejection> {
    if world.party.members.len() >= slots(data) {
        return Err(Rejection::PartyFull);
    }
    let id = CharacterId(world.party.next_character);
    let elapsed = world.party_clock().elapsed;
    // The stream is read without being created, so a refused draft leaves `rngs` untouched.
    let stream = StreamName::new("party");
    let mut rng = world
        .rngs
        .get(&stream)
        .copied()
        .unwrap_or_else(|| Pcg32::for_stream(world.seed, &stream));
    let character = create(draft, data, id, elapsed, &mut rng).map_err(Rejection::Character)?;
    world.rngs.insert(stream, rng);
    let gold = data
        .backgrounds
        .get(&character.background)
        .map_or(0, |b| money::from_gp(u32::from(b.gold)));
    let food = data
        .rules
        .value("starting_food")
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0);
    let party = &mut world.party;
    party.gain(gold, events);
    party.larder(party.food.saturating_add(food), events);
    party.next_character = party.next_character.saturating_add(1);
    events.did(Act::Joined { member: id });
    for &(item, count) in &character.equipment {
        events.items(item, count, None, Some(crate::deed::Holder::Kit(id)));
    }
    for (&slot, &item) in &character.equipped {
        events.did(Act::Equipped {
            member: id,
            slot,
            item,
        });
    }
    party.members.push(character);
    Ok(())
}

fn reorder(world: &mut World, order: &[CharacterId]) -> Result<(), Rejection> {
    let len = world.party.members.len();
    if order.len() != len {
        return Err(Rejection::BadOrder);
    }
    let mut slots = Vec::with_capacity(len);
    for &member in order {
        let slot = usize::from(
            world
                .party
                .slot_of(member)
                .map_err(|_| Rejection::BadOrder)?,
        );
        if slots.contains(&slot) {
            return Err(Rejection::BadOrder);
        }
        slots.push(slot);
    }
    let old = core::mem::take(&mut world.party.members);
    let mut old: Vec<Option<Character>> = old.into_iter().map(Some).collect();
    world.party.members = slots.iter().filter_map(|&i| old[i].take()).collect();
    Ok(())
}

/// Add or remove a pack condition by name, with the event, when the pack defines it.
pub(crate) fn set_condition(
    member: &mut Character,
    data: &Data,
    name: &str,
    applied: bool,
    events: &mut Told,
) {
    if let Some(condition) = condition_id(data, name) {
        set_condition_id(member, data, condition, applied, events);
    }
}

/// Add or remove a condition by id, with the event; nothing when already so.
pub(crate) fn set_condition_id(
    member: &mut Character,
    data: &Data,
    condition: ConditionId,
    applied: bool,
    events: &mut Told,
) {
    let at = member.conditions.iter().position(|c| *c == condition);
    match (applied, at) {
        (true, None) => member.conditions.push(condition),
        (false, Some(i)) => {
            member.conditions.remove(i);
        }
        _ => return,
    }
    events.did(Act::Condition {
        member: member.id,
        condition,
        applied,
    });
    events.push(Event::Condition {
        target: ActorRef::Member(member.id),
        condition: id_of(&data.registry.conditions, condition),
        applied,
    });
}

/// Hit points back, capped at the maximum; a downed member gets up (death saves reset, the
/// pack's `unconscious` condition removed). Emits `Healed`. A potion and cure wounds share it.
pub fn heal(
    world: &mut World,
    data: &Data,
    index: usize,
    rolls: Vec<RollTrace>,
    amount: i64,
    events: &mut Told,
) {
    let member = &mut world.party.members[index];
    let was_down = member.is_down();
    let gain = i32::try_from(amount.max(0)).unwrap_or(i32::MAX);
    let had = member.hp;
    member.hp = member.hp.saturating_add(gain).min(member.hp_max);
    if member.hp != had {
        events.did(Act::Healed {
            member: member.id,
            amount: member.hp - had,
            hp: member.hp,
        });
    }
    events.push(Event::Healed {
        target: member.id,
        rolls,
        amount,
        hp: member.hp,
    });
    if was_down && member.hp > 0 {
        rise(member, data, events);
    }
}

/// A member at no hit points goes down: the death saves start afresh, `Down` is told and the
/// pack's `unconscious` condition is set. The one place a member goes down (actions on the bus,
/// B1); the caller has set the hit points.
pub(crate) fn down(member: &mut Character, data: &Data, events: &mut Told) {
    member.death_saves = DeathSaves::default();
    events.push(Event::Down { target: member.id });
    events.did(Act::Down { member: member.id });
    set_condition(member, data, "unconscious", true, events);
}

/// A downed member with hit points again gets up: the death saves are cleared and the pack's
/// `unconscious` condition ends. The one place a member gets up; the caller has set the hit
/// points and tells why (`Healed`, a death save).
pub(crate) fn rise(member: &mut Character, data: &Data, events: &mut Told) {
    member.death_saves = DeathSaves::default();
    events.did(Act::Up { member: member.id });
    set_condition(member, data, "unconscious", false, events);
}
