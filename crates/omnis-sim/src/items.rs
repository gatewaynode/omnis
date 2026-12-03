//! Item stock and the item commands (PRD §8.1, §8.2): counted lists of items on a member or
//! in the party's stores, the spell components a cast consumes from the stores, and what a
//! member does with a carried item while exploring: wear it, take it off, hand it over, stow
//! it, take it back, use it. A fight uses an item through `CombatCommand::Use`, which shares
//! the validation and the resolution here. Every command is validated in full before anything
//! changes, so a rejection leaves the world as it was.

use crate::apply::advance;
use crate::combat::{Roller, state};
use crate::command::Rejection;
use crate::deed::{Act, Holder, Told};
use crate::event::{Event, ItemPlace};
use crate::names::id_of;
use crate::party::{self, Party};
use crate::sense;
use crate::world::World;
use crate::{ground, hooks, objects};
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use omnis_core::{CharacterId, Dice, ItemId};
use omnis_data::{Data, EquipSlot, SenseSource, UseEffect};
use omnis_rules::{Character, EquipRefusal, RuleError};
use serde::{Deserialize, Serialize};

/// Minutes donning or doffing armor costs when the rules do not say.
const DEFAULT_DON_MINUTES: u32 = 5;
/// Minutes using an item costs when the rules do not say.
const DEFAULT_USE_MINUTES: u32 = 1;

/// A change to who carries, wears, or uses what. Every `item` is an item kind's string id
/// (`base:item:dagger`) that the list the command names holds (a member's kit, or the stores
/// for `Take`); a counted list holds each kind once.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ItemCommand {
    /// Wear or wield a carried item; what the slot held stays carried. Armor takes
    /// `don_armor_minutes`.
    Equip {
        /// The member.
        member: CharacterId,
        /// The item's id; the member's kit must hold it.
        item: String,
    },
    /// Empty a slot; the item stays carried. Armor takes `don_armor_minutes` to doff too.
    Unequip {
        /// The member.
        member: CharacterId,
        /// Which slot.
        slot: EquipSlot,
    },
    /// Hand items from one member's kit to another's.
    Give {
        /// The giver.
        giver: CharacterId,
        /// The receiver.
        receiver: CharacterId,
        /// The item's id; the giver's kit must hold it.
        item: String,
        /// How many; at least one.
        count: u16,
    },
    /// Put items from a member's kit into the party's stores.
    Stow {
        /// The member.
        member: CharacterId,
        /// The item's id; the member's kit must hold it.
        item: String,
        /// How many; at least one.
        count: u16,
    },
    /// Take items from the stores into a member's kit.
    Take {
        /// The member.
        member: CharacterId,
        /// The item's id; the stores must hold it.
        item: String,
        /// How many; at least one.
        count: u16,
    },
    /// Use a carried item, for `use_item_minutes`: a potion heals `receiver`, or the user when
    /// none is named. A consumable loses one count.
    Use {
        /// The member.
        member: CharacterId,
        /// The item's id; the member's kit must hold it.
        item: String,
        /// Whom a potion goes to; the user when `None`.
        receiver: Option<CharacterId>,
    },
    /// Lay items from a member's kit on the ground of the party's cell (M8.5 step 2).
    Drop {
        /// The member.
        member: CharacterId,
        /// The item's id; the member's kit must hold it.
        item: String,
        /// How many; at least one.
        count: u16,
    },
    /// Pick items up from the ground of the party's cell into a member's kit.
    PickUp {
        /// The member.
        member: CharacterId,
        /// The item's id; the pile must hold it.
        item: String,
        /// How many; at least one.
        count: u16,
    },
    /// Take items out of an open container in reach into a member's kit.
    TakeOut {
        /// The member.
        member: CharacterId,
        /// The container's placement id.
        object: String,
        /// The item's id; the container must hold it.
        item: String,
        /// How many; at least one.
        count: u16,
    },
    /// Put items from a member's kit into an open container in reach.
    PutIn {
        /// The member.
        member: CharacterId,
        /// The container's placement id.
        object: String,
        /// The item's id; the member's kit must hold it.
        item: String,
        /// How many; at least one.
        count: u16,
    },
    /// Put items from a place in reach that the party does not carry into the party's stores
    /// (owner, 2026-11-12): `from` is the ground within reach or an open container in reach;
    /// a kit or the stores is refused (`NotFromThere`; a kit's way there is `Stow`).
    Stash {
        /// Where the items are: `Ground` or `Object(id)`.
        from: ItemPlace,
        /// The item's id; the place must hold it.
        item: String,
        /// How many; at least one.
        count: u16,
    },
    /// Destroy items in a place in reach that the party does not carry: they are gone for
    /// good. `from` as for `Stash`.
    Destroy {
        /// Where the items are: `Ground` or `Object(id)`.
        from: ItemPlace,
        /// The item's id; the place must hold it.
        item: String,
        /// How many; at least one.
        count: u16,
    },
}

/// What a use does, from the item's `use_effect`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UseKind {
    /// Heal the target with these dice.
    Heal(Dice),
    /// Look from afar.
    Sense(SenseSource),
}

/// A use that passed every check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UsePlan {
    /// The user's slot.
    pub own: usize,
    /// The item.
    pub item: ItemId,
    /// The member a heal goes to.
    pub target: usize,
    /// What it does.
    pub kind: UseKind,
    /// Whether one count is spent.
    pub consumable: bool,
}

/// One of the two counted lists an item can be in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// A member's kit, by slot.
    Kit(usize),
    /// The party's stores.
    Stores,
}

impl ItemCommand {
    /// The member whose deed the command is: the one who wears, uses, gives or carries. None
    /// for what the party does with no hands (`Stash`, `Destroy`).
    #[must_use]
    pub fn member(&self) -> Option<CharacterId> {
        match *self {
            ItemCommand::Equip { member, .. }
            | ItemCommand::Unequip { member, .. }
            | ItemCommand::Stow { member, .. }
            | ItemCommand::Take { member, .. }
            | ItemCommand::Use { member, .. }
            | ItemCommand::Drop { member, .. }
            | ItemCommand::PickUp { member, .. }
            | ItemCommand::TakeOut { member, .. }
            | ItemCommand::PutIn { member, .. } => Some(member),
            ItemCommand::Give { giver, .. } => Some(giver),
            ItemCommand::Stash { .. } | ItemCommand::Destroy { .. } => None,
        }
    }
}

/// Apply an item command while exploring.
pub(crate) fn apply(
    world: &mut World,
    data: &Data,
    command: &ItemCommand,
    events: &mut Told,
) -> Result<(), Rejection> {
    match *command {
        ItemCommand::Equip { member, ref item } => equip(world, data, member, item, events),
        ItemCommand::Unequip { member, slot } => unequip(world, data, member, slot, events),
        ItemCommand::Give {
            giver,
            receiver,
            ref item,
            count,
        } => {
            if giver == receiver {
                return Err(Rejection::SameMember);
            }
            let (from, to) = (member_index(world, giver)?, member_index(world, receiver)?);
            let route = (Place::Kit(from), Place::Kit(to));
            transfer(world, data, route, item, count, events)
        }
        ItemCommand::Stow {
            member,
            ref item,
            count,
        } => {
            let own = member_index(world, member)?;
            let route = (Place::Kit(own), Place::Stores);
            transfer(world, data, route, item, count, events)
        }
        ItemCommand::Take {
            member,
            ref item,
            count,
        } => {
            let own = member_index(world, member)?;
            let route = (Place::Stores, Place::Kit(own));
            transfer(world, data, route, item, count, events)
        }
        ItemCommand::Drop {
            member,
            ref item,
            count,
        } => ground::drop(world, data, member, item, count, events),
        ItemCommand::PickUp {
            member,
            ref item,
            count,
        } => ground::pick_up(world, data, member, item, count, events),
        ItemCommand::TakeOut {
            member,
            ref object,
            ref item,
            count,
        } => objects::take_out(world, data, member, object, item, count, events),
        ItemCommand::PutIn {
            member,
            ref object,
            ref item,
            count,
        } => objects::put_in(world, data, member, object, item, count, events),
        ItemCommand::Stash {
            ref from,
            ref item,
            count,
        } => {
            let lifted = lift(world, data, from, item, count)?;
            let id = lifted.item;
            add_to(&mut world.party.inventory, id, count);
            for (from, taken) in lifted.from {
                events.items(id, taken, Some(from), Some(Holder::Stores));
            }
            events.push(ground::moved(
                data,
                id,
                count,
                from.clone(),
                ItemPlace::Stores,
            ));
            Ok(())
        }
        ItemCommand::Destroy {
            ref from,
            ref item,
            count,
        } => {
            let lifted = lift(world, data, from, item, count)?;
            let id = lifted.item;
            for (from, taken) in lifted.from {
                events.items(id, taken, Some(from), None);
            }
            events.push(Event::ItemDestroyed {
                item: id_of(&data.registry.items, id),
                count,
                from: from.clone(),
            });
            Ok(())
        }
        ItemCommand::Use {
            member,
            ref item,
            receiver,
        } => {
            let own = actor(world, data, member)?;
            let plan = validate_use(world, data, own, item, receiver, false)?;
            let (stream, minutes) = match &plan.kind {
                UseKind::Heal(_) => (
                    "items",
                    minutes(data, "use_item_minutes", DEFAULT_USE_MINUTES),
                ),
                UseKind::Sense(source) => ("sense", source.minutes),
            };
            let mut roller = Roller::take_stream(world, stream);
            use_item(world, data, &plan, &mut roller, events).map_err(Rejection::Rule)?;
            roller.store(world);
            advance(world, data, minutes, events);
            Ok(())
        }
    }
}

/// Take `count` of an item out of a place in reach that the party does not carry, checked in
/// full before anything changes: the ground within reach, or an open container in reach.
fn lift(
    world: &mut World,
    data: &Data,
    from: &ItemPlace,
    item: &str,
    count: u16,
) -> Result<Lifted, Rejection> {
    match from {
        ItemPlace::Ground => ground::take(world, data, item, count),
        ItemPlace::Object(object) => objects::take_from_container(world, data, object, item, count),
        ItemPlace::Member(_) | ItemPlace::Stores => Err(Rejection::NotFromThere),
    }
}

/// A rules value in minutes, or the default.
fn minutes(data: &Data, key: &str, default: u32) -> u32 {
    data.rules
        .value(key)
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(default)
}

/// A member's slot.
fn member_index(world: &World, member: CharacterId) -> Result<usize, Rejection> {
    world.party.slot_of(member).map(usize::from)
}

/// The slot of a member who can act: alive and up.
pub(crate) fn actor(world: &World, data: &Data, member: CharacterId) -> Result<usize, Rejection> {
    let own = member_index(world, member)?;
    let m = &world.party.members[own];
    if state::is_dead(m, data) {
        return Err(Rejection::MemberDead { member });
    }
    if m.is_down() {
        return Err(Rejection::MemberDown { member });
    }
    Ok(own)
}

/// The item kind a command names by its string id, when the list holds some of it.
fn held(data: &Data, list: &[(ItemId, u16)], item: &str) -> Option<ItemId> {
    data.registry
        .items
        .get(item)
        .filter(|id| count_of(list, *id) > 0)
}

/// An item's string id, the name its refusals carry.
pub(crate) fn item_name(data: &Data, item: ItemId) -> String {
    String::from(data.registry.items.name(item).unwrap_or("?"))
}

/// The kit holds none of the item asked for.
fn not_in_kit(item: &str) -> Rejection {
    Rejection::UnknownItem {
        item: String::from(item),
    }
}

/// The refusal of the equipment rules as a rejection.
fn refusal(refusal: EquipRefusal) -> Rejection {
    match refusal {
        EquipRefusal::NotCarried => Rejection::NotCarried,
        EquipRefusal::NotEquippable => Rejection::NotEquippable,
        EquipRefusal::HandsFull => Rejection::HandsFull,
    }
}

/// Armor on or off takes its minutes; the rest is free.
fn don(world: &mut World, data: &Data, slot: EquipSlot, events: &mut Told) {
    if slot == EquipSlot::Body {
        advance(
            world,
            data,
            minutes(data, "don_armor_minutes", DEFAULT_DON_MINUTES),
            events,
        );
    }
}

fn equip(
    world: &mut World,
    data: &Data,
    member: CharacterId,
    item: &str,
    events: &mut Told,
) -> Result<(), Rejection> {
    let own = actor(world, data, member)?;
    let m = &world.party.members[own];
    let id = held(data, &m.equipment, item).ok_or_else(|| not_in_kit(item))?;
    // What the slot holds is asked about its taking off, then the item about its putting on.
    let slot = omnis_rules::can_equip(data, &m.equipment, &m.equipped, id).map_err(refusal)?;
    if let Some(old) = m.equipped.get(&slot).copied().filter(|old| *old != id) {
        hooks::before_unequip(world, data, member, slot, old)?;
    }
    hooks::before_equip(world, data, member, slot, id)?;
    let m = &mut world.party.members[own];
    let (slot, displaced) =
        omnis_rules::equip(data, &m.equipment, &mut m.equipped, id).map_err(refusal)?;
    let member = m.id;
    if let Some(old) = displaced {
        events.push(Event::Unequipped {
            member,
            slot,
            item: id_of(&data.registry.items, old),
        });
        events.did(Act::Unequipped {
            member,
            slot,
            item: old,
        });
    }
    events.push(Event::Equipped {
        member,
        slot,
        item: id_of(&data.registry.items, id),
    });
    events.did(Act::Equipped {
        member,
        slot,
        item: id,
    });
    don(world, data, slot, events);
    Ok(())
}

fn unequip(
    world: &mut World,
    data: &Data,
    member: CharacterId,
    slot: EquipSlot,
    events: &mut Told,
) -> Result<(), Rejection> {
    let own = actor(world, data, member)?;
    let worn = world.party.members[own].equipped.get(&slot).copied();
    let worn = worn.ok_or(Rejection::SlotEmpty { slot })?;
    hooks::before_unequip(world, data, member, slot, worn)?;
    let m = &mut world.party.members[own];
    let item = omnis_rules::unequip(&mut m.equipped, slot).ok_or(Rejection::SlotEmpty { slot })?;
    let member = m.id;
    events.push(Event::Unequipped {
        member,
        slot,
        item: id_of(&data.registry.items, item),
    });
    events.did(Act::Unequipped { member, slot, item });
    don(world, data, slot, events);
    Ok(())
}

fn list_mut(party: &mut Party, place: Place) -> &mut Vec<(ItemId, u16)> {
    match place {
        Place::Kit(own) => &mut party.members[own].equipment,
        Place::Stores => &mut party.inventory,
    }
}

fn holder(party: &Party, place: Place) -> Holder {
    match place {
        Place::Kit(own) => Holder::Kit(party.members[own].id),
        Place::Stores => Holder::Stores,
    }
}

fn place_of(party: &Party, place: Place) -> ItemPlace {
    match place {
        Place::Kit(own) => ItemPlace::Member(party.members[own].id),
        Place::Stores => ItemPlace::Stores,
    }
}

/// A slot that held an item the kit no longer carries empties, with the event.
fn drop_worn(member: &mut Character, data: &Data, item: ItemId, events: &mut Told) {
    if count_of(&member.equipment, item) > 0 {
        return;
    }
    for slot in EquipSlot::ALL {
        if member.equipped.get(&slot) == Some(&item) {
            member.equipped.remove(&slot);
            events.push(Event::Unequipped {
                member: member.id,
                slot,
                item: id_of(&data.registry.items, item),
            });
            events.did(Act::Unequipped {
                member: member.id,
                slot,
                item,
            });
        }
    }
}

/// The item a member's kit gives up for `count` of `item`, checked before anything changes: a
/// worn item whose last would go is asked about its taking off (`hooks::before_leaving`).
pub(crate) fn from_kit(
    world: &World,
    data: &Data,
    own: usize,
    item: &str,
    count: u16,
) -> Result<ItemId, Rejection> {
    let kit = &world.party.members[own].equipment;
    let id = from_list(data, kit, item, count, not_in_kit)?;
    hooks::before_leaving(world, data, own, id, count)?;
    Ok(id)
}

/// The item a counted list gives up for `count` of `item`, checked before anything changes;
/// `missing` is the refusal when it holds none.
pub(crate) fn from_list(
    data: &Data,
    list: &[(ItemId, u16)],
    item: &str,
    count: u16,
    missing: fn(&str) -> Rejection,
) -> Result<ItemId, Rejection> {
    if count == 0 {
        return Err(Rejection::ZeroCount);
    }
    let id = held(data, list, item).ok_or_else(|| missing(item))?;
    let have = count_of(list, id);
    if have < count {
        return Err(Rejection::NotEnough {
            item: String::from(item),
            have,
        });
    }
    Ok(id)
}

/// Take `count` of an item already checked by [`from_kit`] out of a member's kit, a worn one
/// taken off first when the last goes.
pub(crate) fn out_of_kit(
    world: &mut World,
    data: &Data,
    own: usize,
    item: ItemId,
    count: u16,
    events: &mut Told,
) {
    let member = &mut world.party.members[own];
    if take_from(&mut member.equipment, item, count).is_ok() {
        drop_worn(member, data, item, events);
    }
}

/// Move `count` of the item `item` from one list into the other. A kit that loses the last of
/// a worn item takes it off first. No minutes pass.
fn transfer(
    world: &mut World,
    data: &Data,
    (from, to): (Place, Place),
    item: &str,
    count: u16,
    events: &mut Told,
) -> Result<(), Rejection> {
    let missing = |item: &str| Rejection::NotInStores {
        item: String::from(item),
    };
    let id = match from {
        Place::Kit(own) => from_kit(world, data, own, item, count)?,
        Place::Stores => from_list(data, &world.party.inventory, item, count, missing)?,
    };
    take_from(list_mut(&mut world.party, from), id, count)
        .map_err(|short| short.rejection(data))?;
    add_to(list_mut(&mut world.party, to), id, count);
    if let Place::Kit(own) = from {
        drop_worn(&mut world.party.members[own], data, id, events);
    }
    events.push(Event::ItemMoved {
        item: id_of(&data.registry.items, id),
        count,
        from: place_of(&world.party, from),
        to: place_of(&world.party, to),
    });
    let (from, to) = (holder(&world.party, from), holder(&world.party, to));
    events.items(id, count, Some(from), Some(to));
    Ok(())
}

/// Why a use outside a fight would be refused now, if it would: a user who can act, then the
/// use's own checks. The list of possible targets judges its rows here.
pub(crate) fn use_refusal(
    world: &World,
    data: &Data,
    member: CharacterId,
    item: &str,
    receiver: Option<CharacterId>,
) -> Option<Rejection> {
    let own = match actor(world, data, member) {
        Ok(own) => own,
        Err(rejection) => return Some(rejection),
    };
    validate_use(world, data, own, item, receiver, false).err()
}

/// The checks a use passes before any die: a carried item with a use, usable here (`fight`
/// says whether a fight is on; a sense item is not used from one), and for a heal a living
/// target. `own` is the user, already known to be able to act.
pub(crate) fn validate_use(
    world: &World,
    data: &Data,
    own: usize,
    item: &str,
    target: Option<CharacterId>,
    fight: bool,
) -> Result<UsePlan, Rejection> {
    let id =
        held(data, &world.party.members[own].equipment, item).ok_or_else(|| not_in_kit(item))?;
    let def = data.items.get(&id).ok_or_else(|| not_in_kit(item))?;
    let kind = match &def.use_effect {
        Some(UseEffect::Heal { dice }) => UseKind::Heal(*dice),
        Some(UseEffect::Sense(_)) if fight => return Err(Rejection::NotUsableHere),
        Some(UseEffect::Sense(source)) => UseKind::Sense(source.clone()),
        None => return Err(Rejection::NotUsable),
    };
    let slot = match kind {
        UseKind::Heal(_) => {
            let member = target.unwrap_or(world.party.members[own].id);
            let slot = member_index(world, member)?;
            if state::is_dead(&world.party.members[slot], data) {
                return Err(Rejection::TargetDead { member });
            }
            if let Some(targeting) = def.targeting() {
                let fight = match &world.mode {
                    crate::world::Mode::Combat(state) => Some(state),
                    _ => None,
                };
                let to = crate::combat::Target::Member(member);
                crate::targets::in_range(world, data, fight, own, targeting, &to)?;
            }
            slot
        }
        UseKind::Sense(_) => own,
    };
    Ok(UsePlan {
        own,
        item: id,
        target: slot,
        kind,
        consumable: def.consumable,
    })
}

/// Resolve a validated use: the count, the event, then the healing on the target or the
/// look from afar.
pub(crate) fn use_item(
    world: &mut World,
    data: &Data,
    plan: &UsePlan,
    roller: &mut Roller,
    events: &mut Told,
) -> Result<(), RuleError> {
    let target = world.party.members[plan.target].id;
    let user = &mut world.party.members[plan.own];
    if plan.consumable {
        take_from(&mut user.equipment, plan.item, 1)
            .map_err(|_| RuleError::new("use", "the item left the kit mid-use"))?;
    }
    let heals = matches!(plan.kind, UseKind::Heal(_));
    let member = user.id;
    events.push(Event::ItemUsed {
        member,
        item: id_of(&data.registry.items, plan.item),
        receiver: heals.then_some(target),
        consumed: plan.consumable,
    });
    events.did(Act::ItemUsed {
        member,
        item: plan.item,
        receiver: heals.then_some(target),
    });
    if plan.consumable {
        events.items(plan.item, 1, Some(Holder::Kit(member)), None);
    }
    match &plan.kind {
        UseKind::Heal(dice) => {
            let trace = dice
                .roll(&mut roller.rng, &roller.stream)
                .map_err(|e| RuleError::new("use", alloc::format!("{e}")))?;
            let amount = i64::from(trace.total);
            party::heal(world, data, plan.target, vec![trace], amount, events);
        }
        UseKind::Sense(source) => sense::resolve(world, data, plan.item, source, roller, events)?,
    }
    Ok(())
}

/// Items taken out of the ground or a container, and from where: the ground gives from the
/// party's cell first and the faced cell after, so one taking may have two holders.
pub(crate) struct Lifted {
    /// The item.
    pub item: ItemId,
    /// How many came from each holder.
    pub from: Vec<(Holder, u16)>,
}

/// Add `count` of an item to a counted list.
pub(crate) fn add_to(list: &mut Vec<(ItemId, u16)>, item: ItemId, count: u16) {
    if count == 0 {
        return;
    }
    match list.iter_mut().find(|(i, _)| *i == item) {
        Some((_, have)) => *have = have.saturating_add(count),
        None => list.push((item, count)),
    }
}

/// How many of an item a counted list holds.
#[must_use]
pub fn count_of(list: &[(ItemId, u16)], item: ItemId) -> u16 {
    list.iter()
        .filter(|(i, _)| *i == item)
        .map(|(_, n)| *n)
        .fold(0u16, u16::saturating_add)
}

/// A counted list held too few of an item: the item and how many there were.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Short {
    /// The item.
    pub item: ItemId,
    /// How many there were.
    pub have: u16,
}

impl Short {
    /// The refusal, naming the item by its string id.
    #[must_use]
    pub fn rejection(self, data: &Data) -> Rejection {
        Rejection::NotEnough {
            item: item_name(data, self.item),
            have: self.have,
        }
    }
}

/// Remove `count` of an item from a counted list, dropping the entry at zero, or refuse
/// without touching it.
pub(crate) fn take_from(
    list: &mut Vec<(ItemId, u16)>,
    item: ItemId,
    count: u16,
) -> Result<(), Short> {
    let have = count_of(list, item);
    if have < count {
        return Err(Short { item, have });
    }
    let mut left = count;
    for (i, n) in list.iter_mut() {
        if *i == item && left > 0 {
            let taken = (*n).min(left);
            *n -= taken;
            left -= taken;
        }
    }
    list.retain(|(_, n)| *n > 0);
    Ok(())
}

/// Whether the party's stores hold every `(item, count)`.
#[must_use]
pub fn has_all(party: &Party, needs: &[(ItemId, u16)]) -> bool {
    needs
        .iter()
        .all(|(item, count)| count_of(&party.inventory, *item) >= *count)
}

/// Remove every `(item, count)` from the party's stores, or refuse without touching them.
///
/// # Errors
/// The first item the stores hold too few of.
pub fn consume(party: &mut Party, needs: &[(ItemId, u16)], events: &mut Told) -> Result<(), Short> {
    if let Some((item, _)) = needs
        .iter()
        .find(|(item, count)| count_of(&party.inventory, *item) < *count)
    {
        return Err(Short {
            item: *item,
            have: count_of(&party.inventory, *item),
        });
    }
    for (item, count) in needs {
        take_from(&mut party.inventory, *item, *count)?;
        events.items(*item, *count, Some(Holder::Stores), None);
    }
    Ok(())
}

/// The item a pack defines under `<pack>:item:<name>`: the first interned id whose name ends
/// in `:<name>`, so the simulation finds `gem` in any pack.
#[must_use]
pub fn item_id(data: &Data, name: &str) -> Option<ItemId> {
    let registry = &data.registry.items;
    (0..u32::try_from(registry.len()).unwrap_or(u32::MAX))
        .map(ItemId)
        .find(|id| {
            registry
                .name(*id)
                .is_some_and(|n| n.rsplit(':').next() == Some(name) && n.contains(':'))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_equipment_refusal_has_its_rejection() {
        assert_eq!(refusal(EquipRefusal::NotCarried), Rejection::NotCarried);
        assert_eq!(
            refusal(EquipRefusal::NotEquippable),
            Rejection::NotEquippable
        );
        assert_eq!(refusal(EquipRefusal::HandsFull), Rejection::HandsFull);
    }
}
