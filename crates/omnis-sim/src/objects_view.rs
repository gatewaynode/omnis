//! What a client reads of objects (M8.5 step 2a). `objects.get` lists the objects the party
//! reaches, each with every interaction its kind offers in the state it is in now and, when
//! `Act` would refuse one, why: the same checks the command makes (`objects::admit`), each on
//! its own copy of the `object` stream, so looking draws nothing. It also lists the pile the
//! party stands on, which `PickUp` takes from. The viewport carries what is in sight: objects
//! and piles on the visible tiles, to be drawn.

use crate::INTERACT_MINUTES;
use crate::beings::{self, BeingView};
use crate::combat::Roller;
use crate::command::Rejection;
use crate::event::CheckKind;
use crate::ground::{cells, in_reach, pile_at};
use crate::names::id_of;
use crate::objects::{
    admit, checks_of, contents, found_in, offered, reachable, removed_in, state_in, state_of,
};
use crate::world::{Mode, World};
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;
use omnis_core::{Facing, ItemId, Level, MapId};
use omnis_data::placement::{ResolvedPlacement, in_state};
use omnis_data::{Data, Look, ObjectKind, Verb};
use serde::{Deserialize, Serialize};

/// A count of one item, named by its string id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemCount {
    /// The item's id.
    pub item: String,
    /// How many.
    pub count: u16,
}

/// A check an interaction rolls, by the member best at it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckView {
    /// The skill or ability.
    pub kind: CheckKind,
    /// The difficulty to meet.
    pub dc: i64,
    /// Who would roll it now and what they add to the die, before any buff (owner,
    /// 2026-12-08: the party weighs a try against the difficulty); none when nobody can act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best: Option<Best>,
}

/// The member who would roll a check: the party's best at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Best {
    /// The member.
    pub member: omnis_core::CharacterId,
    /// Their bonus to the roll: the ability's modifier and proficiency.
    pub adds: i64,
}

/// One interaction an object offers now: the `verb` and `option` that `Act` takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerbView {
    /// The verb.
    pub verb: Verb,
    /// Which of the verb's offered interactions, counted from 0.
    pub option: u8,
    /// Text key naming this way of doing it, when the kind gives one.
    pub label: Option<String>,
    /// The checks it rolls, in order; the first to fail ends the attempt.
    pub checks: Vec<CheckView>,
    /// Minutes an attempt takes, success or not.
    pub minutes: u32,
    /// Why `Act` would refuse it now, if it would.
    pub refusal: Option<Rejection>,
}

/// One object the party reaches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectView {
    /// The placement's id, the `object` that `Act` takes.
    pub object: String,
    /// Its kind's id.
    pub object_kind: String,
    /// The thing it is nested in, when it is (a needle in a chest's lock): it is drawn nowhere,
    /// and a client lists what it offers among that thing's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside: Option<String>,
    /// Text key of its name: the placement's own, else the kind's.
    pub name: String,
    /// The state it is in; empty when its kind has none.
    pub state: String,
    /// Kinds of item it holds at most; 0 when it is not a container.
    pub capacity: u16,
    /// A container's items when it is open; `None` when shut or not a container.
    pub contents: Option<Vec<ItemCount>>,
    /// Every interaction offered in its state, a spent one with its refusal; none when broken.
    pub verbs: Vec<VerbView>,
    /// Its armor class and whole hit points, when its kind can be damaged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub durability: Option<(u8, u16)>,
    /// Hit points it has lost.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub damage: u16,
    /// Where it is cracked (`scars`): the side each degree of its damage came through.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scars: Vec<Facing>,
    /// Broken: it offers nothing until repaired.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub broken: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero(value: &u16) -> bool {
    *value == 0
}

/// What `objects.get` answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectsView {
    /// The objects in reach, in the order Use reaches them: the party's cell, then the one it
    /// faces across an open edge.
    pub objects: Vec<ObjectView>,
    /// The items on the ground within reach, one entry an item, what `PickUp` takes from: the
    /// pile on the party's cell, then the one in the cell it faces across an open edge.
    pub ground: Vec<ItemCount>,
    /// The groups standing in reach, which `Approach` meets (M8.5 step 2c).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beings: Vec<BeingView>,
}

/// An object in sight, as the viewport carries it to be drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenObject {
    /// The placement's id.
    pub object: String,
    /// Its kind's id.
    pub object_kind: String,
    /// Its home cell.
    pub x: u16,
    /// Its home cell.
    pub y: u16,
    /// Offset from the home cell's centre, eighths east and south.
    pub pos: (i8, i8),
    /// The way it faces; its look's width runs across it.
    pub facing: Facing,
    /// The state it is in; empty when its kind has none.
    pub state: String,
    /// How it looks in that state.
    pub look: Look,
    /// Whether it blocks a step in that state; a client draws a shut arch closed.
    pub blocks: bool,
    /// Broken: a client draws it so.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub broken: bool,
    /// Its armor class and whole hit points, when its kind can be damaged (as `ObjectView`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub durability: Option<(u8, u16)>,
    /// Hit points it has lost: a client draws a damaged thing so (step 12).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub damage: u16,
    /// Where it is cracked (`scars`): the side, in the world's terms, each degree of its
    /// damage came through, in order. A client draws one crack on each; a side not named
    /// looks whole.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scars: Vec<Facing>,
}

/// A pile in sight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PileView {
    /// Its cell.
    pub x: u16,
    /// Its cell.
    pub y: u16,
    /// Offset from the cell's centre, eighths east and south.
    pub pos: (i8, i8),
    /// Its items, in the order they were laid down.
    pub items: Vec<ItemCount>,
}

/// The objects the party reaches and the piles within its reach.
#[must_use]
pub fn objects_view(world: &World, data: &Data) -> ObjectsView {
    let objects = reachable(world, data)
        .filter_map(|p| Some((p, data.objects.get(&p.kind)?)))
        .map(|(p, kind)| object(world, data, p, kind))
        .collect();
    let ground = counted(data, &in_reach(world, data));
    ObjectsView {
        objects,
        ground,
        beings: beings::reached(world, data),
    }
}

fn object(world: &World, data: &Data, p: &ResolvedPlacement, kind: &ObjectKind) -> ObjectView {
    let state = state_of(world, world.position.map, p);
    let open = kind.states.is_empty() || kind.states.get(state).is_some_and(|s| s.open);
    let capacity = kind.attributes.capacity;
    let saved = crate::objects::saved(world, world.position.map, &p.id);
    let broken = saved.is_some_and(|s| s.broken);
    let mut verbs: Vec<VerbView> = Vec::new();
    for (index, interaction) in offered(kind, state).filter(|_| !broken) {
        let earlier = verbs.iter().filter(|v| v.verb == interaction.verb).count();
        let refusal = if matches!(world.mode, Mode::Explore) {
            let mut roller = Roller::take_stream(world, "object");
            admit(world, data, p, index, interaction, &mut roller).err()
        } else {
            Some(Rejection::WrongMode)
        };
        verbs.push(VerbView {
            verb: interaction.verb,
            option: u8::try_from(earlier).unwrap_or(u8::MAX),
            label: interaction.label.clone(),
            checks: checks_of(p, interaction)
                .map(|(spec, kind, dc)| CheckView {
                    kind,
                    dc,
                    best: crate::checks::best_bonus(world, data, &spec).map(|(i, adds)| Best {
                        member: world.party.members[i].id,
                        adds,
                    }),
                })
                .collect(),
            minutes: interaction.minutes.unwrap_or(INTERACT_MINUTES),
            refusal,
        });
    }
    ObjectView {
        object: p.id.clone(),
        object_kind: id_of(&data.registry.objects, p.kind),
        inside: p.inside.clone(),
        name: p
            .name
            .map_or_else(|| kind.name.clone(), |key| id_of(&data.registry.text, key)),
        state: String::from(state),
        capacity,
        contents: (capacity > 0 && open && !broken).then(|| counted(data, contents(world, p))),
        verbs,
        durability: crate::breaking::make(kind).map(|m| (m.armor_class, m.hit_points)),
        damage: saved.map_or(0, |s| s.damage),
        scars: saved.map_or_else(Vec::new, |s| s.scars.clone()),
        broken,
    }
}

/// The objects and piles on the cells in sight, `tiles` nearest first, on the party's level:
/// an object once, though its footprint spans several of them; hidden ones only when found.
pub(crate) fn in_sight(
    world: &World,
    data: &Data,
    tiles: &[(u16, u16)],
) -> (Vec<SeenObject>, Vec<PileView>) {
    let pos = world.position;
    let Some(map) = data.maps.get(&pos.map) else {
        return (Vec::new(), Vec::new());
    };
    let mut seen = BTreeSet::new();
    let objects = tiles
        .iter()
        .flat_map(|&(x, y)| map.objects_at(pos.level, x, y))
        .filter(|(_, p)| seen.insert(p.id.as_str()))
        .filter_map(|(_, p)| drawn(world, pos.map, data, p))
        .collect();
    let piles = tiles
        .iter()
        .filter_map(|&(x, y)| pile(world, data, pos.map, (pos.level, x, y)))
        .collect();
    (objects, piles)
}

/// Every object and pile on `level` of `map` as the party would see them, wherever it stands:
/// for a client that draws the whole level, not only what is in sight. Removed objects are
/// left out, and hidden ones until found, as in the viewport. Objects in file order, piles
/// north to south, then west to east.
#[must_use]
pub fn on_level(
    world: &World,
    data: &Data,
    map: MapId,
    level: Level,
) -> (Vec<SeenObject>, Vec<PileView>) {
    let Some(def) = data.maps.get(&map) else {
        return (Vec::new(), Vec::new());
    };
    let state = world.maps.get(&map);
    let objects = def
        .objects
        .iter()
        .filter(|p| p.level == level)
        .filter_map(|p| drawn(world, map, data, p))
        .collect();
    let saved = state.into_iter().flat_map(|s| s.ground.keys());
    let cells: BTreeSet<(u16, u16)> = def
        .ground
        .keys()
        .chain(saved)
        .filter(|&&(l, _, _)| l == level)
        .map(|&(_, x, y)| (y, x))
        .collect();
    let piles = cells
        .into_iter()
        .filter_map(|(y, x)| pile(world, data, map, (level, x, y)))
        .collect();
    (objects, piles)
}

/// Every object and pile of `level` of `map` as the map places them, for an editor's preview
/// (M5.7): each object in its placed state, none removed, hidden ones shown (an author sees
/// everything), and the piles the map lays down. The map need not be among `data`'s (an edited
/// one). Objects in file order, piles north to south, then west to east.
#[must_use]
pub fn placed_on_level(
    data: &Data,
    map: &omnis_data::MapData,
    level: Level,
) -> (Vec<SeenObject>, Vec<PileView>) {
    let objects = map
        .objects
        .iter()
        .filter(|p| p.level == level)
        .filter_map(|p| {
            let kind = data.objects.get(&p.kind)?;
            let (look, blocks, _) = in_state(kind, &p.state);
            Some(SeenObject {
                object: p.id.clone(),
                object_kind: id_of(&data.registry.objects, p.kind),
                x: p.x,
                y: p.y,
                pos: p.pos,
                facing: p.facing,
                state: p.state.clone(),
                look: *look,
                blocks,
                broken: false,
                durability: crate::breaking::make(kind).map(|m| (m.armor_class, m.hit_points)),
                damage: 0,
                scars: Vec::new(),
            })
        })
        .collect();
    let mut piles: Vec<PileView> = map
        .ground
        .iter()
        .filter(|((l, _, _), pile)| *l == level && !pile.items.is_empty())
        .map(|(&(_, x, y), pile)| PileView {
            x,
            y,
            pos: pile.pos,
            items: counted(data, &pile.items),
        })
        .collect();
    piles.sort_by_key(|p| (p.y, p.x));
    (objects, piles)
}

/// A placement as drawn, unless removed, still hidden, or nested in another: what is nested
/// draws nothing.
fn drawn(world: &World, map: MapId, data: &Data, p: &ResolvedPlacement) -> Option<SeenObject> {
    let state = world.maps.get(&map);
    if removed_in(state, p) || !found_in(&world.known, map, p) || p.inside.is_some() {
        return None;
    }
    let kind = data.objects.get(&p.kind)?;
    let now = state_in(state, p);
    let (look, blocks, _) = crate::objects::standing(kind, state, p);
    let saved = state.and_then(|s| s.objects.get(&p.id));
    Some(SeenObject {
        object: p.id.clone(),
        object_kind: id_of(&data.registry.objects, p.kind),
        x: p.x,
        y: p.y,
        pos: p.pos,
        facing: p.facing,
        state: String::from(now),
        look: *look,
        blocks,
        broken: saved.is_some_and(|s| s.broken),
        durability: crate::breaking::make(kind).map(|m| (m.armor_class, m.hit_points)),
        damage: saved.map_or(0, |s| s.damage),
        scars: saved.map_or_else(Vec::new, |s| s.scars.clone()),
    })
}

/// The piles within the party's reach, each where it lies: the one on its cell, then the one in
/// the cell it faces across an open edge. What [`ObjectsView::ground`] adds up, for a client
/// that lets a drawn pile be picked.
#[must_use]
pub fn piles_in_reach(world: &World, data: &Data) -> Vec<PileView> {
    cells(world, data)
        .into_iter()
        .filter_map(|cell| pile(world, data, world.position.map, cell))
        .collect()
}

fn pile(world: &World, data: &Data, map: MapId, cell: (Level, u16, u16)) -> Option<PileView> {
    let pile = pile_at(world, data, map, cell)?;
    Some(PileView {
        x: cell.1,
        y: cell.2,
        pos: pile.pos,
        items: counted(data, &pile.items),
    })
}

fn counted(data: &Data, items: &[(ItemId, u16)]) -> Vec<ItemCount> {
    items
        .iter()
        .map(|&(item, count)| ItemCount {
            item: id_of(&data.registry.items, item),
            count,
        })
        .collect()
}
