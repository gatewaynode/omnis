//! The parts an [`Event`](super::Event) is made of: reasons, outcomes, places and the small
//! records events carry. Split from `event.rs` (2026-12-03) to keep the list of events in one
//! file of a readable size; everything here is re-exported from `crate::event`.

use alloc::string::String;
use alloc::vec::Vec;
use omnis_core::CharacterId;
use omnis_data::{Ability, Skill};
use omnis_rules::Roll;
use serde::{Deserialize, Serialize};

/// Why a step did not happen. Not an error and not a rejection: the turn was taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BlockReason {
    /// A wall on the edge.
    Wall,
    /// A closed door on the edge.
    ClosedDoor,
    /// A doorway that fell in when its door was broken: rubble, until it is cleared.
    Rubble,
    /// The target terrain cannot be entered.
    Impassable,
    /// The target is off the map or the map is unknown.
    MapEdge,
    /// The height difference is more than the target terrain allows, up or down, and the
    /// edge is not a ramp.
    Cliff,
    /// There is no ground there on the party's level (M8.5 step 1b): air or rock.
    NoGround,
    /// An object's footprint stands in the step's path (M8.5 step 2).
    Object,
}

/// A message for the player, named so packs can localize it under `sim:message:<name>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MessageKey {
    /// Interact found nothing.
    NothingHere,
}

impl MessageKey {
    /// The text key clients look up.
    #[must_use]
    pub const fn text_key(self) -> &'static str {
        match self {
            MessageKey::NothingHere => "sim:message:nothing_here",
        }
    }
}

/// A tile the party perceived this turn, in viewport coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SeenTile {
    /// Column.
    pub x: u16,
    /// Row.
    pub y: u16,
    /// Tiles ahead of the party.
    pub depth: u8,
    /// Tiles to the right of the facing line; negative is left.
    pub offset: i8,
}

/// Someone in a fight: a party member by identity (marching order can change mid-fight), a
/// whole stack (it rolls initiative once), or one individual in a stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ActorRef {
    /// A party member.
    Member(CharacterId),
    /// A stack, by its index in the encounter.
    Stack(u8),
    /// One individual: the stack and its index among the living at that moment.
    Monster {
        /// The stack.
        stack: u8,
        /// The individual.
        index: u8,
    },
}

/// Who lost their first round to surprise.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Surprise {
    /// Nobody.
    #[default]
    None,
    /// The party did not notice the monsters.
    Party,
    /// The monsters did not notice the party (reserved; M4 never produces it).
    Monsters,
}

/// How a fight ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CombatOutcome {
    /// Every stack is dead.
    Victory,
    /// The party got away.
    Fled,
    /// Every member is down.
    Defeat,
}

/// Which check an encounter or a fight asked for.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CheckKind {
    /// The monsters' Stealth against the party's passive Perception at the trigger.
    Stealth,
    /// The party's Stealth against the monsters' passive Perception.
    Hide,
    /// The party's Dexterity against the run difficulty, before a fight.
    Run,
    /// The same, from inside a fight.
    Flee,
    /// A saving throw against a spell.
    Save(Ability),
    /// A skill check an object asks for (M8.5 step 2).
    Skill(Skill),
    /// An ability check an object asks for.
    Ability(Ability),
    /// An ability check made with a tool the party carries, which an object asks for.
    Tool {
        /// The ability.
        ability: Ability,
        /// The tool's item, `pack:item:name`.
        tool: String,
    },
}

/// Whom an effect is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EffectTarget {
    /// A member.
    Member(CharacterId),
    /// The whole party (light).
    Party,
}

/// Why an effect ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EffectEnd {
    /// Its minutes ran out.
    Expired,
    /// The roll it was for used it up.
    Consumed,
    /// The caster stopped concentrating.
    Concentration,
    /// The bearer's next turn began.
    TurnBegan,
    /// The fight ended.
    FightOver,
}

/// One knowledge layer's check when sensing from afar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayerCheck {
    /// The layer: 1 terrain, 2 structure.
    pub layer: u8,
    /// The skill check, none when the source needs no die.
    pub roll: Option<Roll>,
    /// How many tiles along the ray the layer reached.
    pub reach: u8,
}

/// A tile revealed from afar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SensedTile {
    /// Column.
    pub x: u16,
    /// Row.
    pub y: u16,
    /// The `layer::*` bits that reached it.
    pub layers: u8,
}

/// How a hidden object was found (M8.5 step 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Notice {
    /// A sharp eye: the party's best passive Perception, in sight and near.
    Passive,
    /// `Command::Search`.
    Search,
    /// `Command::DetectTraps`: a look for traps.
    Detect,
    /// A reveal in force, sensing the object's aura.
    Spell,
}

/// Items of one kind a monster dropped (M8.5 step 2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loot {
    /// The item's id.
    pub item: String,
    /// How many.
    pub count: u16,
}

impl Loot {
    /// A counted list of items as loot, by string id.
    #[must_use]
    pub fn of(data: &omnis_data::Data, items: &[(omnis_core::ItemId, u16)]) -> Vec<Loot> {
        items
            .iter()
            .map(|&(item, count)| Loot {
                item: crate::names::id_of(&data.registry.items, item),
                count,
            })
            .collect()
    }
}

/// Where an item was or went.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ItemPlace {
    /// A member's kit.
    Member(CharacterId),
    /// The party's stores.
    Stores,
    /// The ground of the party's cell (M8.5 step 2).
    Ground,
    /// A container, by its placement id in the party's map.
    Object(String),
}
