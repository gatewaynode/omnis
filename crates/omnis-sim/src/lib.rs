//! Omnis simulation: `World` + `Command` -> `Vec<Event>`. Pure Rust, no Bevy, no I/O, no wall
//! clock, no threads. Every client (renderer, editor, MCP, CLI, tests) drives this library.
//!
//! Exploration and the party: one party holder with its own clock, movement with walls,
//! doors, portals, a visibility cone that fills the automap, a party of up to six characters
//! built from pack data, difficulty settings, saves as RON text with migrations, fingerprints,
//! and replays. Combat: encounters on map tiles and the fight state (M4). Town: the services
//! placed on map tiles, entered by a step (M7).
#![no_std]
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]
#![warn(missing_docs)]

extern crate alloc;

pub mod api;
pub mod apply;
mod assault;
pub mod beings;
mod breaking;
pub mod bus;
pub mod cast_view;
mod casting;
mod checks;
pub mod combat;
pub mod command;
pub mod creation_view;
pub mod data_ops;
pub mod deed;
pub mod dev;
pub mod editor_ops;
pub mod effects;
pub mod encounter;
pub mod event;
pub mod ground;
pub mod hooks;
pub mod items;
pub mod journal;
pub mod log;
mod migrate;
pub mod names;
pub mod objects;
pub mod objects_view;
pub mod ops;
pub mod party;
pub mod party_view;
pub mod query;
pub mod raise;
pub mod repair;
pub mod replay;
pub mod rest;
pub mod rest_view;
pub mod rules_ops;
pub mod save;
pub mod scars;
mod sense;
pub mod service;
mod service_level;
pub mod service_view;
pub mod tactics;
pub mod targets;
pub mod time;
pub mod time_view;
mod utility;
pub mod view;
pub mod visibility;
pub mod word;
pub mod world;

// Clients depend on this crate alone (ARCHITECTURE.md §3); the types they need from the
// crates below reach them through these re-exports.
pub use omnis_core;
pub use omnis_data;
pub use omnis_rules;

pub use apply::{apply, enact};
pub use cast_view::{CastView, cast_view};
pub use combat::{Budget, CombatCommand, CombatState, FeatureChoice, Initiative, Pay, Target};
pub use command::{Command, Rejection};
pub use creation_view::{BackgroundOption, ClassOption, CreationView, RaceOption, creation_view};
pub use deed::{Act, Actor, Bearer, Deed, Edge, Holder, Thing, Told};
pub use dev::DevCommand;
pub use encounter::{
    EncounterChoice, EncounterSource, EncounterState, Stack, bribe_cost, groups_cleared,
};
pub use event::{
    ActorRef, BlockReason, CheckKind, CombatOutcome, EffectEnd, EffectTarget, Event, ItemPlace,
    LayerCheck, Loot, MessageKey, Notice, SeenTile, SensedTile, Surprise,
};
pub use items::ItemCommand;
pub use journal::{Entry, Journal, journal_len};
pub use log::{Logged, history, told};
pub use names::Place;
pub use objects_view::{ObjectsView, objects_view};
pub use ops::{Op, OpError, Reply, Status, dispatch};
pub use party::{Party, PartyCommand, Pick};
pub use party_view::{
    AnswerView, EffectView, ItemView, KnownSpellView, MemberView, PartyView, ReactionView,
    TacticsView, party_view,
};
pub use repair::Job;
pub use replay::{Replay, ReplayError};
pub use rest::RestCommand;
pub use rest_view::{CampMember, RestView, rest_view};
pub use service::{ServiceCommand, ServiceState};
pub use service_view::{OfferView, ServiceView, service_view};
pub use targets::{Chosen, Sight, TargetView, targets};
pub use view::{
    ChoiceKind, CombatView, FeatureView, FightItemView, FighterView, SpellView, StackView,
    combat_view,
};
pub use word::{ScriptError, Word, parse_script};
pub use world::{
    Automap, DoorWear, Known, LoadError, MapState, Mode, ModeKind, NewGameError, SaveRule,
    Settings, World,
};

use omnis_core::{HolderId, PartyId};

/// The single party of v1.
pub const PARTY: HolderId = HolderId::Party(PartyId(0));
/// Minutes opening or closing a door costs.
pub const INTERACT_MINUTES: u32 = 1;
/// How many events `World::log`, the party's log, keeps (M8.5 7f: 16,384, owner 2026-10-18).
pub const LOG_CAPACITY: usize = 16_384;
