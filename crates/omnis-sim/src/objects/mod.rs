//! Objects standing in cells (M8.5 step 2): what the save remembers of each placement, the state
//! it is in now, and whether its footprint blocks a step. Placements and kinds come from data
//! (`omnis_data::placement`); a map whose objects were never touched saves nothing new.

mod act;
mod container;
mod knowledge;
pub(crate) mod notice;
mod outcome;

pub(crate) use act::{act, admit, choices, offered, perform, pick, reach, reachable};
pub use container::contents;
pub(crate) use container::{put_in, take as take_from_container, take_out};
pub use knowledge::Knowledge;
pub(crate) use notice::{detect, search};
pub(crate) use outcome::checks_of;
pub(crate) use outcome::{effect_of, free_effect, gate, unbind, unbinds};

use crate::world::{MapState, World};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;
use omnis_core::{Facing, ItemId, Level, MapId};
use omnis_data::footprint::Footprint;
use omnis_data::placement::{ResolvedPlacement, in_state};
use omnis_data::{Data, Look, MapData, ObjectKind, School, Verb};
use serde::{Deserialize, Serialize};

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_false(value: &bool) -> bool {
    !*value
}

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_zero(value: &u16) -> bool {
    *value == 0
}

/// What the save remembers of one placement; every field left out holds its default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectState {
    /// The state it is in, when changed from where it started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Taken away for good.
    #[serde(default, skip_serializing_if = "is_false")]
    pub removed: bool,
    /// Interactions marked `once` that have succeeded, by index in the kind.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub used: BTreeSet<u8>,
    /// A container's items, once changed from what it started with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contents: Option<Vec<(ItemId, u16)>>,
    /// Hit points lost, of a kind that can be damaged (`tasks/plans/combat-in-feet.md` step 8).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub damage: u16,
    /// Where it is cracked: the side each degree of its damage came through, in order
    /// (`scars::mark`); unwritten when none, so a save reads as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scars: Vec<Facing>,
    /// Broken: it offers nothing, and blocks nothing unless its kind's broken state says so.
    #[serde(default, skip_serializing_if = "is_false")]
    pub broken: bool,
    /// Its hooks marked `once` that have answered, its own and its kind's, by id (`hooks.rs`);
    /// unwritten when none, so a save reads as before.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub hooked: BTreeSet<String>,
}

/// Why an object does not allow what was asked of it now. Checks are not refusals: a failed
/// roll spends the time and says the kind's failure text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    /// The kind offers no such interaction in the state the object is in.
    NotOffered,
    /// It succeeds once, and it has.
    Spent,
    /// The party carries none of an item it needs, or none to spare when one is used up.
    Lacks {
        /// The item's id.
        item: String,
    },
    /// A world flag is below what it needs.
    Flag {
        /// The flag's id.
        flag: String,
    },
    /// Nobody who can act knows a spell of the school.
    School {
        /// The school.
        school: School,
    },
    /// The kind's rules slot answers no.
    Rule {
        /// The slot's name.
        rule: String,
    },
    /// Nobody in the party can act.
    NoneCanAct,
    /// A container that is shut.
    Closed,
    /// A container with no room for another kind of item.
    Full,
}

/// One thing Use could mean when there is more than one; each names the command that does it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    /// Open or close the door on the faced edge: `Command::Door`.
    Door,
    /// Go up to a group standing in reach: `Command::Approach` (M8.5 step 2c).
    Being {
        /// The group's id in the map.
        being: String,
    },
    /// An interaction of an object in reach: `Command::Act` with these fields.
    Object {
        /// The placement's id in the map.
        object: String,
        /// The verb.
        verb: Verb,
        /// Which of the verb's offered interactions, counted from 0.
        option: u8,
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NotOffered => f.write_str("the object does not allow that now"),
            Refusal::Spent => f.write_str("that has been done already"),
            Refusal::Lacks { item } => write!(f, "that needs {item}"),
            Refusal::Flag { flag } => write!(f, "that needs {flag} first"),
            Refusal::School { school } => {
                write!(f, "that needs someone who knows {school:?} magic")
            }
            Refusal::Rule { rule } => write!(f, "{rule} does not allow that"),
            Refusal::NoneCanAct => f.write_str("nobody in the party can act"),
            Refusal::Closed => f.write_str("it is closed"),
            Refusal::Full => f.write_str("there is no room in it"),
        }
    }
}

/// The saved state of a placement, if the save holds any.
#[must_use]
pub fn saved<'w>(world: &'w World, map: MapId, id: &str) -> Option<&'w ObjectState> {
    world.maps.get(&map).and_then(|s| s.objects.get(id))
}

/// The state a placement is in now, read from its map's saved state.
#[must_use]
pub fn state_in<'a>(state: Option<&'a MapState>, p: &'a ResolvedPlacement) -> &'a str {
    state
        .and_then(|s| s.objects.get(&p.id))
        .and_then(|s| s.state.as_deref())
        .unwrap_or(&p.state)
}

/// Whether a placement on `map` is in sight of the party: not hidden, or found.
#[must_use]
pub fn found_in(known: &Knowledge, map: MapId, p: &ResolvedPlacement) -> bool {
    p.hidden.is_none() || known.has_noticed(map, &p.id)
}

/// Change what the save remembers of a placement in the party's map; an entry back at its
/// defaults is dropped, so a map whose objects are as they started saves nothing.
pub(crate) fn edit(world: &mut World, map: MapId, id: &str, change: impl FnOnce(&mut ObjectState)) {
    let objects = &mut world.map_state(map).objects;
    let entry = objects.entry(id.into()).or_default();
    change(entry);
    if *entry == ObjectState::default() {
        objects.remove(id);
    }
}

/// Whether a placement has been taken away, read from its map's saved state.
#[must_use]
pub fn removed_in(state: Option<&MapState>, p: &ResolvedPlacement) -> bool {
    state
        .and_then(|s| s.objects.get(&p.id))
        .is_some_and(|s| s.removed)
}

/// The state a placement is in now: the saved one, else the one it started in.
#[must_use]
pub fn state_of<'a>(world: &'a World, map: MapId, p: &'a ResolvedPlacement) -> &'a str {
    saved(world, map, &p.id)
        .and_then(|s| s.state.as_deref())
        .unwrap_or(&p.state)
}

/// Whether a placement lies broken.
#[must_use]
pub fn broken(world: &World, map: MapId, p: &ResolvedPlacement) -> bool {
    saved(world, map, &p.id).is_some_and(|s| s.broken)
}

/// The look, movement blocking and sight blocking of a placement as it stands now. A broken
/// thing whose kind names no broken state lies as a heap: its kind's look, blocking nothing.
#[must_use]
pub fn standing<'a>(
    kind: &'a ObjectKind,
    state: Option<&'a MapState>,
    p: &'a ResolvedPlacement,
) -> (&'a Look, bool, bool) {
    let saved = state.and_then(|s| s.objects.get(&p.id));
    let heap = saved.is_some_and(|s| s.broken)
        && !kind
            .attributes
            .durability
            .as_ref()
            .is_some_and(|d| d.broken_state.is_some());
    if heap {
        return (&kind.look, false, false);
    }
    in_state(kind, state_in(state, p))
}

/// Whether a placement has been taken away.
#[must_use]
pub fn removed(world: &World, map: MapId, p: &ResolvedPlacement) -> bool {
    saved(world, map, &p.id).is_some_and(|s| s.removed)
}

/// Whether the thing `p` is nested in has been taken away or lies broken: what was in it went
/// with it.
#[must_use]
pub fn orphaned(world: &World, map: MapId, p: &ResolvedPlacement) -> bool {
    let parent = p.inside.as_deref().and_then(|id| saved(world, map, id));
    parent.is_some_and(|s| s.removed || s.broken)
}

/// Whether a thing can be got at where it is nested: the thing it is in stands whole and is
/// in the party's sight. A thing nested in nothing always can.
pub(crate) fn at_hand(world: &World, def: &MapData, map: MapId, p: &ResolvedPlacement) -> bool {
    let Some(parent) = p.inside.as_deref() else {
        return true;
    };
    let found = def.objects.iter().find(|q| q.id == parent);
    !orphaned(world, map, p) && found.is_some_and(|q| found_in(&world.known, map, q))
}

/// Whether an object's footprint, in its state now, stands in the path of a step from `(x, y)`
/// toward `heading` on `level`: the path runs centre to centre, half a cell wide, and the
/// objects of both cells count.
#[must_use]
pub fn blocks_step(
    world: &World,
    data: &Data,
    map_id: MapId,
    level: Level,
    (x, y): (u16, u16),
    heading: Facing,
) -> bool {
    let Some(map) = data.maps.get(&map_id) else {
        return false;
    };
    if map.objects.is_empty() {
        return false;
    }
    let path = Footprint::path(x, y, heading);
    let next = match heading {
        Facing::North => y.checked_sub(1).map(|y| (x, y)),
        Facing::South => y.checked_add(1).map(|y| (x, y)),
        Facing::East => x.checked_add(1).map(|x| (x, y)),
        Facing::West => x.checked_sub(1).map(|x| (x, y)),
    };
    let cells = core::iter::once((x, y)).chain(next);
    cells
        .flat_map(|(cx, cy)| map.objects_at(level, cx, cy))
        .any(|(_, p)| blocks(world, data, map_id, p, &path))
}

/// The footprints the party cannot pass through, in their state now, of the things whose box
/// reaches into cell `(x, y)` of `level` or one of the eight cells around it, in sixteenths of a cell
/// from the map's north-west corner. For a client that moves the party's picture freely within
/// a cell: [`blocks_step`] judges the step, this keeps the picture out of what stands there.
#[must_use]
pub fn solid_near(
    world: &World,
    data: &Data,
    map_id: MapId,
    level: Level,
    (x, y): (u16, u16),
) -> Vec<Footprint> {
    let Some(map) = data.maps.get(&map_id) else {
        return Vec::new();
    };
    if map.objects.is_empty() {
        return Vec::new();
    }
    let state = world.maps.get(&map_id);
    let around = |at: u16| at.saturating_sub(1)..=at.saturating_add(1);
    // A thing is listed under every cell it reaches into: each is taken once.
    let mut things = BTreeMap::new();
    for cy in around(y) {
        for cx in around(x) {
            things.extend(map.objects_at(level, cx, cy));
        }
    }
    let solid = things.into_values().filter_map(|p| {
        let kind = data.objects.get(&p.kind)?;
        let (look, moves, _) = standing(kind, state, p);
        (moves && !removed(world, map_id, p)).then(|| p.footprint(look))
    });
    solid.collect()
}

fn blocks(
    world: &World,
    data: &Data,
    map_id: MapId,
    p: &ResolvedPlacement,
    path: &Footprint,
) -> bool {
    let Some(kind) = data.objects.get(&p.kind) else {
        return false;
    };
    if removed(world, map_id, p) {
        return false;
    }
    let (look, moves, _) = standing(kind, world.maps.get(&map_id), p);
    moves && p.footprint(look).overlaps(path)
}
