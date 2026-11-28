//! The books: every command of these tests is checked against its deeds (actions on the bus,
//! step B3: nothing of value moves without a deed). What the party and the map it stands in
//! hold before a command, with the command's deeds applied, must be what they hold after it:
//! the items of each kit, of the stores, of each pile and of each container, what each member
//! wears, and the purse. A change with no deed, or a deed with no change, fails the test that
//! made it.
//!
//! The tests take their `apply` from here in place of the engine's own.

use omnis_core::{CharacterId, ItemId, MapId};
use omnis_data::{Data, EquipSlot};
use omnis_sim::ground::pile_at;
use omnis_sim::{Act, Command, Deed, Event, Holder, Rejection, Thing, Told, World, enact};
use std::collections::BTreeMap;

/// What is held, worn and owned.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Books {
    items: BTreeMap<(Holder, ItemId), i64>,
    worn: BTreeMap<(CharacterId, EquipSlot), ItemId>,
    gold: i64,
}

impl Books {
    fn add(&mut self, holder: Holder, item: ItemId, count: i64) {
        let key = (holder, item);
        let now = self.items.get(&key).copied().unwrap_or(0) + count;
        if now == 0 {
            self.items.remove(&key);
        } else {
            self.items.insert(key, now);
        }
    }

    /// The books of `world`, with the piles and containers of `map`.
    #[must_use]
    pub fn of(world: &World, data: &Data, map: MapId) -> Books {
        let mut books = Books {
            gold: i64::from(world.party.gold),
            ..Books::default()
        };
        for &(item, count) in &world.party.inventory {
            books.add(Holder::Stores, item, i64::from(count));
        }
        for member in &world.party.members {
            for &(item, count) in &member.equipment {
                books.add(Holder::Kit(member.id), item, i64::from(count));
            }
            for (&slot, &item) in &member.equipped {
                books.worn.insert((member.id, slot), item);
            }
        }
        let saved = world.maps.get(&map);
        let placed = data.maps.get(&map);
        let cells = placed
            .into_iter()
            .flat_map(|m| m.ground.keys())
            .chain(saved.into_iter().flat_map(|s| s.ground.keys()));
        for &cell in cells.collect::<std::collections::BTreeSet<_>>() {
            let pile = pile_at(world, data, map, cell);
            for &(item, count) in pile.map_or(&[][..], |p| &p.items) {
                books.add(Holder::ground(map, cell), item, i64::from(count));
            }
        }
        for p in placed.map_or(&[][..], |m| &m.objects) {
            let held = saved
                .and_then(|s| s.objects.get(p.id.as_str()))
                .and_then(|s| s.contents.as_deref())
                .unwrap_or(&p.contents);
            for &(item, count) in held {
                let holder = Holder::Thing(Thing::of(map, &p.id));
                books.add(holder, item, i64::from(count));
            }
        }
        books
    }

    /// These books after `deeds`.
    #[must_use]
    pub fn after(mut self, deeds: &[Deed]) -> Books {
        for deed in deeds {
            match deed.act.clone() {
                Act::ItemMoved {
                    item,
                    count,
                    from,
                    to,
                } => {
                    self.add(from, item, -i64::from(count));
                    self.add(to, item, i64::from(count));
                }
                Act::ItemGained { item, count, to } => self.add(to, item, i64::from(count)),
                Act::ItemLost { item, count, from } => self.add(from, item, -i64::from(count)),
                Act::Equipped { member, slot, item } => {
                    self.worn.insert((member, slot), item);
                }
                Act::Unequipped { member, slot, item } => {
                    let was = self.worn.remove(&(member, slot));
                    assert_eq!(was, Some(item), "taken off what was not worn: {deed:?}");
                }
                Act::Gold { by } => self.gold += by,
                _ => {}
            }
        }
        self
    }

    /// Without what members who are no longer of the party wore: a member who leaves takes off
    /// nothing, and their kit is moved by deeds.
    fn of_the_party(mut self, world: &World) -> Books {
        self.worn
            .retain(|(member, _), _| world.party.members.iter().any(|m| m.id == *member));
        self
    }
}

/// `enact`, with the books checked.
///
/// # Errors
/// The command's refusal.
///
/// # Panics
/// When the deeds of the command do not account for what changed.
pub fn enacted(world: &mut World, data: &Data, command: Command) -> Result<Told, Rejection> {
    let map = world.position.map;
    let before = Books::of(world, data, map);
    let told = enact(world, data, command.clone())?;
    let expected = before.after(&told.deeds).of_the_party(world);
    let after = Books::of(world, data, map);
    assert_eq!(
        expected, after,
        "the deeds of {command:?} do not account for what changed: {:?}",
        told.deeds
    );
    Ok(told)
}

/// `apply`, with the books checked.
///
/// # Errors
/// The command's refusal.
pub fn apply(world: &mut World, data: &Data, command: Command) -> Result<Vec<Event>, Rejection> {
    enacted(world, data, command).map(|told| told.events)
}
