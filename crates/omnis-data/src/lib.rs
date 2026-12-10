//! Omnis data: schema structs for every content type, the pack manifest and loader, the ID
//! registry, validation of packs as untrusted input, schema migrations, and RON read and write.
//!
//! This is the only simulation crate permitted to read or write files (ARCHITECTURE.md §3).
//! Everything else receives loaded data. Integers only; ordered collections only.
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]
#![warn(missing_docs)]

pub mod action;
pub mod biosphere;
pub mod catalog;
pub mod character;
pub mod condition;
mod content;
pub mod durability;
pub mod edit;
pub mod encounter;
pub mod error;
pub mod flag;
pub mod footprint;
pub mod hook;
pub mod item;
pub mod levels;
pub mod limits;
pub mod loader;
pub mod loot;
pub mod lore;
pub mod manifest;
pub mod map;
pub mod map_data;
pub mod migration;
pub mod monster;
pub mod notes;
pub mod object;
pub mod placement;
pub mod region;
pub mod registry;
pub mod rest_event;
pub mod ron_io;
pub mod rules;
pub mod seal;
pub mod sense;
pub mod service;
pub mod spell;
pub mod stairs;
pub mod strings;
pub mod targeting;
pub mod terms;
pub mod text;
pub mod tileset;

pub use action::{Cost, FeatureEffect, Recharge, Uses};
pub use biosphere::{BiosphereDef, ColourRole, Ink};
pub use character::{
    Background, Casting, Class, ClassFeature, Effect, Feature, Grant, Race, SkillChoice,
};
pub use condition::Condition;
pub use content::DEFAULT_COMPONENT_THRESHOLD;
pub use durability::{Craft, DEFAULT_RANGE, DoorMake, Durability, SQUARE_FEET};
pub use encounter::{
    Disposition, FixedEncounter, RandomEncounters, RandomEntry, ResolvedEncounter, ResolvedEntry,
    ResolvedRandom, Stand,
};
pub use error::{DataError, LoadReport};
pub use flag::{FlagDef, FlagScope};
pub use hook::{CellHook, Hook, HookEffect, HookOn, Phase, Raise, Rewrite, Saved, Whom};
pub use item::{EquipSlot, Item, ItemKind, UseEffect};
pub use levels::{LevelData, LevelDef, NO_GROUND};
pub use loader::{Data, PackFingerprint, load_packs};
pub use loot::{LootEntry, LootTable};
pub use lore::{CellLore, Lore};
pub use manifest::{Attribution, PackManifest};
pub use map::{Cell, Face, Join, MapDef, MapKind, Portal, Terrain, WallSurfaces};
pub use map_data::{MapData, ResolvedPortal, partner_of, unlinked_portals, unlinked_portals_in};
pub use monster::{Attack, Monster, MonsterCasting};
pub use notes::{NotesFile, is_note_key};
pub use object::{
    Attributes, Effect as ObjectEffect, Interaction, Look, Material, ObjectKind, Requirement,
    Shape, StateDef, Verb,
    trap::{Disarm, SPRUNG_BY, Trap, Tune},
};
pub use omnis_expr;
pub use placement::{GroundDef, Pile, Placement, ResolvedPlacement};
pub use region::{Region, RegionDef, RegionKind};
pub use registry::Registry;
pub use rest_event::{ResolvedRestEvent, RestEventDef, RestKind};
pub use rules::{RulesFile, SlotDef, TableDef, ValueDef};
pub use sense::{Fidelity, Geometry, Persistence, SenseSource};
pub use service::{ResolvedSite, RumorDef, ServiceDef, ServiceKind, Site};
pub use spell::{BuffOn, Reach, Spell, SpellEffect, Utility};
pub use targeting::{Range, Targeting};
pub use terms::{
    Ability, Alignment, ArmorKind, DamageType, Proficiency, SaveAgainst, School, Size, Skill,
    WeaponKind,
};
pub use text::TextFile;
pub use tileset::{Slot, SlotKind, Surface, Tileset};

/// The schema version every data type is written at today. Older files are migrated on load.
pub const SCHEMA: u32 = 1;
