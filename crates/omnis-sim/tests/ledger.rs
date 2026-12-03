//! The books: every command of these tests is checked against its deeds (actions on the bus,
//! step B3: nothing of value moves without a deed). What the party and the map it stands in
//! hold before a command, with the command's deeds applied, must be what they hold after it:
//! the items of each kit, of the stores, of each pile and of each container, what each member
//! wears, the purse, the food and the balance at the bank, and each member's conditions, experience,
//! level and known spells, and the hidden objects the party has found. A change with no deed, or a deed with no change, fails the test that
//! made it. And every change the journal writes for a command (a door, a door's wear, a group
//! cleared, an object, a pile, a flag, a cell's hook spent) must be explained by a deed about the same thing.
//!
//! The tests take their `apply` from here in place of the engine's own.

use omnis_core::{CharacterId, ConditionId, Facing, ItemId, Level, MapId, SpellId};
use omnis_data::{Data, EquipSlot};
use omnis_sim::ground::pile_at;
use omnis_sim::journal::Change;
use omnis_sim::world::door_key;
use omnis_sim::{
    Act, Bearer, Command, Deed, Edge, Event, Holder, Rejection, Thing, Told, World, enact,
};
use std::collections::{BTreeMap, BTreeSet};

/// What is held, worn and owned.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Books {
    items: BTreeMap<(Holder, ItemId), i64>,
    worn: BTreeMap<(CharacterId, EquipSlot), ItemId>,
    gold: i64,
    food: i64,
    bank: i64,
    conditions: BTreeSet<(CharacterId, ConditionId)>,
    xp: BTreeMap<CharacterId, i64>,
    level: BTreeMap<CharacterId, u8>,
    spells: BTreeSet<(CharacterId, SpellId)>,
    noticed: BTreeSet<(MapId, String)>,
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
            food: i64::from(world.party.food),
            bank: i64::from(world.party.bank),
            noticed: world.known.noticed.clone(),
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
            for &condition in &member.conditions {
                books.conditions.insert((member.id, condition));
            }
            for &spell in &member.known_spells {
                books.spells.insert((member.id, spell));
            }
            books.xp.insert(member.id, i64::from(member.xp));
            books.level.insert(member.id, member.level);
        }
        let saved = world.maps.get(&map);
        let placed = data.maps.get(&map);
        let cells = placed
            .into_iter()
            .flat_map(|m| m.ground.keys())
            .chain(saved.into_iter().flat_map(|s| s.ground.keys()));
        for &cell in cells.collect::<BTreeSet<_>>() {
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
    pub fn after(mut self, deeds: &[Deed], now: &World) -> Books {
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
                Act::Condition {
                    member,
                    condition,
                    applied,
                } => {
                    let changed = if applied {
                        self.conditions.insert((member, condition))
                    } else {
                        self.conditions.remove(&(member, condition))
                    };
                    assert!(changed, "a condition set as it was: {deed:?}");
                }
                Act::Joined { member } => {
                    // Who they are is not a change: taken as they stand. Their kit and what
                    // they wear are deeds of their own.
                    let new = now.party.members.iter().find(|m| m.id == member);
                    let new = new.unwrap_or_else(|| panic!("nobody joined: {deed:?}"));
                    assert!(!self.level.contains_key(&member), "joined twice: {deed:?}");
                    self.conditions
                        .extend(new.conditions.iter().map(|c| (member, *c)));
                    self.spells
                        .extend(new.known_spells.iter().map(|s| (member, *s)));
                    self.xp.insert(member, i64::from(new.xp));
                    self.level.insert(member, new.level);
                }
                Act::Left { member } => {
                    self.worn.retain(|(m, _), _| *m != member);
                    self.conditions.retain(|(m, _)| *m != member);
                    self.spells.retain(|(m, _)| *m != member);
                    self.xp.remove(&member);
                    self.level.remove(&member);
                }
                Act::Experience { member, by } => *self.xp.entry(member).or_default() += by,
                Act::Level { member, level } => {
                    self.level.insert(member, level);
                }
                Act::SpellLearned { member, spell } => {
                    self.spells.insert((member, spell));
                }
                Act::Noticed { ref thing, .. } => {
                    let new = self.noticed.insert((thing.map, thing.id.clone()));
                    assert!(new, "found what was found: {deed:?}");
                }
                Act::Forgot { ref thing } => {
                    let was = self.noticed.remove(&(thing.map, thing.id.clone()));
                    assert!(was, "forgot what was not found: {deed:?}");
                }
                Act::Gold { by } => self.gold += by,
                Act::Food { by } => self.food += by,
                Act::Bank { by } => self.bank += by,
                _ => {}
            }
        }
        self
    }
}

/// Whether `deed` is about what `change` changed. The journal's clocks, contacts and dice are
/// time's and chance's: off the bus by the boundary, and explained by nothing.
fn explains(deed: &Deed, change: &Change) -> bool {
    let same_door = |edge: &Edge, map: MapId, level: Level, key: (u16, u16, Facing)| {
        edge.map == map && edge.level == level && door_key(edge.x, edge.y, edge.facing) == key
    };
    let holds = |holder: &Holder| match (holder, change) {
        (Holder::Thing(thing), Change::Object { map, id, .. }) => {
            thing.map == *map && thing.id == *id
        }
        (Holder::Ground { map, level, x, y }, Change::Ground { map: m, at, .. }) => {
            (*map, (*level, *x, *y)) == (*m, *at)
        }
        _ => false,
    };
    match (&deed.act, change) {
        (Act::Door { edge, .. }, Change::Door { map, edge: key, .. }) => {
            same_door(edge, *map, Level(0), *key)
        }
        (Act::Door { edge, .. }, Change::LevelDoor { map, edge: key, .. }) => {
            same_door(edge, *map, key.0, (key.1, key.2, key.3))
        }
        (
            Act::DoorDamaged { edge, .. }
            | Act::DoorBroken { edge, .. }
            | Act::DoorCleared { edge }
            | Act::DoorRepaired { edge },
            Change::DoorWear { map, edge: key, .. },
        ) => same_door(edge, *map, key.0, (key.1, key.2, key.3)),
        (Act::GroupCleared { map, group }, Change::Cleared { map: m, id, .. }) => {
            (map, group) == (m, id)
        }
        (
            Act::Use { thing, .. }
            | Act::ObjectState { thing, .. }
            | Act::ObjectRemoved { thing }
            | Act::ObjectDamaged { thing, .. }
            | Act::ObjectBroken { thing }
            | Act::ObjectRepaired { thing },
            Change::Object { map, id, .. },
        ) => thing.map == *map && thing.id == *id,
        (Act::ItemMoved { from, to, .. }, _) => holds(from) || holds(to),
        (Act::ItemGained { to: holder, .. } | Act::ItemLost { from: holder, .. }, _) => {
            holds(holder)
        }
        (Act::Flag { flag, .. }, Change::Flag { flag: f, .. }) => flag == f,
        // A hook that answers once is spent with its thing, or with its map when a cell's.
        (
            Act::Hooked {
                bearer: Bearer::Thing(thing),
                ..
            },
            Change::Object { map, id, .. },
        ) => thing.map == *map && thing.id == *id,
        (
            Act::Hooked {
                bearer: Bearer::Cell { map, .. },
                hook,
            },
            Change::CellHook {
                map: m, hook: h, ..
            },
        ) => (map, hook) == (m, h),
        _ => false,
    }
}

/// Every change the journal wrote for a command is explained by one of its deeds.
fn account(command: &Command, deeds: &[Deed], changes: &[Change]) {
    for change in changes {
        let off_the_bus = matches!(
            change,
            Change::Clock { .. } | Change::Contact { .. } | Change::Stream { .. }
        );
        assert!(
            off_the_bus || deeds.iter().any(|deed| explains(deed, change)),
            "no deed of {command:?} explains {change:?}: {deeds:?}"
        );
    }
}

/// Every member's marks of hooks that answer once.
fn marks(world: &World) -> BTreeSet<(CharacterId, String)> {
    let members = world.party.members.iter();
    members
        .flat_map(|m| m.hooked.iter().map(|mark| (m.id, mark.clone())))
        .collect()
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
    let marks = marks(world);
    let written = world.journal.len();
    let told = enact(world, data, command.clone())?;
    // A hook that answers once for a member leaves its mark on them: each new mark is some
    // deed's, a hook of that name answering for that member.
    for (member, mark) in self::marks(world).difference(&marks) {
        let answered = |deed: &Deed| match &deed.act {
            Act::Hooked {
                bearer: Bearer::Member { member: m },
                hook,
            } => m == member && mark.ends_with(&format!("/{hook}")),
            _ => false,
        };
        assert!(
            told.deeds.iter().any(answered),
            "no deed of {command:?} explains the mark {mark} on {member:?}: {:?}",
            told.deeds
        );
    }
    // A fold at a safe point puts the journal away; what it held is checked no further.
    if world.journal.len() == written + 1 {
        let entry = world.journal.entries().last().expect("just written");
        account(&command, &told.deeds, &entry.changes);
    }
    let expected = before.after(&told.deeds, world);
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
