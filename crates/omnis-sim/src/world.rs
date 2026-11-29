//! The complete game state (ARCHITECTURE.md §4.1). Ordered collections, integers, serde. A save
//! is this struct as RON text; the fingerprint hashes that text.

use crate::PARTY;
use crate::bus::Bus;
use crate::combat::CombatState;
use crate::deed::Told;
use crate::encounter::EncounterState;
use crate::event::{ActorRef, Event};
use crate::journal::Journal;
use crate::migrate::{
    WorldV1, legacy_knowledge, v1_to_v2, v2_to_v3, v3_to_v4, v4_to_v5, v5_to_v6, v6_to_v7,
};
use crate::objects::{Knowledge, ObjectState};
use crate::party::Party;
use crate::service::ServiceState;
use crate::time::PartyTime;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;
use omnis_core::{
    Clock, Contact, Edges, EraId, Facing, FlagId, HolderId, Level, MapId, Pcg32, Position,
    StreamName, fnv1a64,
};
use omnis_data::placement::Pile;
use omnis_data::{Data, DataError, PackFingerprint, ServiceKind};
use serde::{Deserialize, Serialize};

/// The save schema this build writes. Schema 1 (no party, a save switch), schema 2 (no combat)
/// schema 3 (no equipment slots, no effects, no devtools bit) and schema 4 (gold in whole pieces)
/// migrate on load, and so do schema 5 (no turn budget) and schema 6 (no subjective time:
/// contacts, the party's shared time and date, the signal bus). Schema 8 (M8.5 7d, PRD D28) is the
/// character save (`save::CharacterSave`); a schema 1 to 7 save is a whole world, converted on
/// load by making it the base its journal starts from. Schema 9 (M8.5 7h2) names fixed
/// encounters by id where 8 and before name their rows, converted on load (`save::rows`), and
/// its world folders' manifests carry the packs' names. `World::from_ron` reads a whole world of
/// any schema, as a snapshot.
pub const SAVE_SCHEMA: u32 = 9;

/// Mutable state of one map. Static tiles come from data.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapState {
    /// Open doors on the map's own level by canonical edge (see `door_key`).
    pub open_doors: BTreeSet<(u16, u16, Facing)>,
    /// Open doors on its other levels (M8.5 step 1b), by level and canonical edge; unwritten
    /// when none, so a save of a map of one level reads as before.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub level_doors: BTreeSet<(Level, u16, u16, Facing)>,
    /// Fixed encounters cleared for good, by their id in the map (M8.5 7h2; before, their rows).
    #[serde(default, deserialize_with = "crate::save::rows_or_ids")]
    pub cleared: BTreeSet<String>,
    /// What has changed of the map's objects, by placement id (M8.5 step 2); unwritten when
    /// nothing has, so a save with no objects reads as before.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub objects: BTreeMap<String, ObjectState>,
    /// The piles on the ground that differ from the map's, by level and cell; an emptied
    /// placed pile is kept with no items. Unwritten when none, so a save reads as before.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ground: BTreeMap<(Level, u16, u16), Pile>,
    /// The doors that have taken damage, by level and canonical edge (combat in feet step 9);
    /// unwritten when none, so a save reads as before.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub worn_doors: BTreeMap<(Level, u16, u16, Facing), DoorWear>,
    /// The cells' hooks marked `once` that have answered, by id (`hooks.rs`); unwritten when
    /// none, so a save reads as before.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub hooked: BTreeSet<String>,
}

/// What a door has suffered.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoorWear {
    /// Hit points lost.
    #[serde(default)]
    pub damage: u16,
    /// Broken: it stands open and cannot be shut.
    #[serde(default)]
    pub broken: bool,
    /// Its frame gave way with it: the doorway is rubble, which nothing passes or sees
    /// through until it is cleared. Only a broken door's; unwritten when it stood.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub collapsed: bool,
    /// Where it is cracked: the side of its edge each degree of its damage came through, in
    /// order (`scars::mark`); unwritten when none, so a save reads as before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scars: Vec<Facing>,
}

/// A door edge is shared by two tiles; this names it once, from the north or west tile.
#[must_use]
pub fn door_key(x: u16, y: u16, facing: Facing) -> (u16, u16, Facing) {
    match facing {
        Facing::East | Facing::South => (x, y, facing),
        Facing::West => (x.saturating_sub(1), y, Facing::East),
        Facing::North => (x, y.saturating_sub(1), Facing::South),
    }
}

impl MapState {
    /// What the door on `facing` of tile `(x, y)` of `level` has suffered.
    #[must_use]
    pub fn door_wear(&self, level: Level, x: u16, y: u16, facing: Facing) -> DoorWear {
        let (x, y, facing) = door_key(x, y, facing);
        self.worn_doors
            .get(&(level, x, y, facing))
            .cloned()
            .unwrap_or_default()
    }

    /// Change what that door has suffered; a door back to whole is forgotten.
    pub fn wear_door(
        &mut self,
        level: Level,
        (x, y, facing): (u16, u16, Facing),
        change: impl FnOnce(&mut DoorWear),
    ) {
        let (x, y, facing) = door_key(x, y, facing);
        let key = (level, x, y, facing);
        let mut wear = self.worn_doors.get(&key).cloned().unwrap_or_default();
        change(&mut wear);
        if wear == DoorWear::default() {
            self.worn_doors.remove(&key);
        } else {
            self.worn_doors.insert(key, wear);
        }
    }

    /// Whether the door on `facing` of tile `(x, y)` of `level` is open. A broken door is
    /// open, unless its doorway fell in: this is the one place that says so, for steps, sight,
    /// reach and the views.
    #[must_use]
    pub fn door_open(&self, level: Level, x: u16, y: u16, facing: Facing) -> bool {
        let wear = self.door_wear(level, x, y, facing);
        if wear.broken {
            return !wear.collapsed;
        }
        let (x, y, facing) = door_key(x, y, facing);
        if level.is_ground() {
            self.open_doors.contains(&(x, y, facing))
        } else {
            self.level_doors.contains(&(level, x, y, facing))
        }
    }

    /// Open the door if closed, close it if open; whether it is open now.
    pub fn toggle_door(&mut self, level: Level, x: u16, y: u16, facing: Facing) -> bool {
        let (x, y, facing) = door_key(x, y, facing);
        if level.is_ground() {
            let key = (x, y, facing);
            !self.open_doors.remove(&key) && self.open_doors.insert(key)
        } else {
            let key = (level, x, y, facing);
            !self.level_doors.remove(&key) && self.level_doors.insert(key)
        }
    }
}

/// Knowledge layers recorded on an automap tile.
pub mod layer {
    /// Terrain type known.
    pub const TERRAIN: u8 = 1;
    /// Walls and doors known.
    pub const STRUCTURE: u8 = 2;
    /// The party has stood here.
    pub const VISITED: u8 = 4;
    /// The latest knowledge came from afar (a spyglass), not from the party's own eyes; a
    /// direct sighting clears it.
    pub const REMOTE: u8 = 8;
}

/// What the party knows about one tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    /// Terrain index into the map's terrains.
    pub terrain: u8,
    /// Walls seen.
    pub walls: Edges,
    /// Doors seen.
    pub doors: Edges,
    /// `layer::*` bits.
    pub layers: u8,
    /// Party clock when last seen; the automap shows what was seen and when, not what is.
    pub seen_at: i64,
}

/// The party's persistent record of the world (PRD §7.2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Automap {
    /// Per map, per tile of the map's own level.
    pub maps: BTreeMap<MapId, BTreeMap<(u16, u16), Known>>,
    /// Per map and level, per tile, for the other levels (M8.5 step 1b); unwritten when none,
    /// so a save that never left level 0 reads as before.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub levels: BTreeMap<(MapId, Level), BTreeMap<(u16, u16), Known>>,
}

impl Automap {
    /// Record a tile: the terrain when `TERRAIN` is carried, the walls and doors when
    /// `STRUCTURE` is, layers merged (`VISITED` sticks), the time the newest. `REMOTE` is set
    /// by a remote recording and cleared by a direct one.
    pub fn record(&mut self, map: MapId, level: Level, x: u16, y: u16, known: Known) {
        let tiles = if level.is_ground() {
            self.maps.entry(map).or_default()
        } else {
            self.levels.entry((map, level)).or_default()
        };
        let entry = tiles.entry((x, y)).or_insert(Known {
            terrain: known.terrain,
            walls: Edges::default(),
            doors: Edges::default(),
            layers: 0,
            seen_at: known.seen_at,
        });
        if known.layers & layer::TERRAIN != 0 {
            entry.terrain = known.terrain;
        }
        if known.layers & layer::STRUCTURE != 0 {
            entry.walls = known.walls;
            entry.doors = known.doors;
        }
        entry.layers = (entry.layers | known.layers) & !layer::REMOTE;
        if known.layers & layer::REMOTE != 0 {
            entry.layers |= layer::REMOTE;
        }
        entry.seen_at = known.seen_at;
    }

    /// Known tiles of a level of a map.
    #[must_use]
    pub fn tiles(&self, map: MapId, level: Level) -> Option<&BTreeMap<(u16, u16), Known>> {
        if level.is_ground() {
            self.maps.get(&map)
        } else {
            self.levels.get(&(map, level))
        }
    }
}

/// What the party is doing. The journal mode arrives with its milestone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// Walking the map.
    Explore,
    /// Monsters ahead; the party chooses what to do.
    Encounter(EncounterState),
    /// Fighting.
    Combat(CombatState),
    /// Inside a service on the party's tile: an inn, a temple, a shop (M7).
    Town(ServiceState),
}

impl Mode {
    /// The mode without its state.
    #[must_use]
    pub const fn kind(&self) -> ModeKind {
        match self {
            Mode::Explore => ModeKind::Explore,
            Mode::Encounter(_) => ModeKind::Encounter,
            Mode::Combat(_) => ModeKind::Combat,
            Mode::Town(_) => ModeKind::Town,
        }
    }
}

/// A mode by name, for status lines and state machines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ModeKind {
    /// Walking the map.
    Explore,
    /// Choosing before a fight.
    Encounter,
    /// Fighting.
    Combat,
    /// Inside a service.
    Town,
}

/// Where the player may save (PRD D17), easiest first.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum SaveRule {
    /// Anywhere, any time.
    #[default]
    Anywhere,
    /// At inns, and wherever an item or spell grants a save (M7).
    Relief,
    /// At inns only.
    InnOnly,
}

/// Difficulty options (D17), fixed when the game starts and kept in the save.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Where saving is allowed.
    pub save_rule: SaveRule,
    /// A dead member stays dead; enforced when death arrives (M4).
    pub permadeath: bool,
    /// `Dev` commands are accepted (ARCHITECTURE.md §12). Set by dev builds of the app when a
    /// game starts and by the headless driver, never by a command; a save says what it was.
    #[serde(default)]
    pub devtools: bool,
}

impl Settings {
    /// Whether a save is allowed here: anywhere under `Anywhere`, else only at an inn.
    #[must_use]
    pub const fn may_save(&self, at_inn: bool) -> bool {
        match self.save_rule {
            SaveRule::Anywhere => true,
            SaveRule::Relief | SaveRule::InnOnly => at_inn,
        }
    }
}

/// Whether a count is nothing (serde's skip for a field that is left out at zero).
#[allow(clippy::trivially_copy_pass_by_ref)]
pub(crate) const fn is_zero(n: &u16) -> bool {
    *n == 0
}

/// What each member is linked to: the targets a `Link` range reaches for them.
pub type Links = BTreeMap<omnis_core::CharacterId, BTreeSet<crate::combat::Target>>;

/// The world.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct World {
    /// Save schema version.
    pub schema: u32,
    /// The world seed every RNG stream derives from (A14).
    pub seed: u64,
    /// The packs this world was created with.
    pub packs: Vec<PackFingerprint>,
    /// Every RNG stream used so far, with its state and draw count.
    pub rngs: BTreeMap<StreamName, Pcg32>,
    /// Subjective time per holder; no global clock (§4.4).
    pub clocks: BTreeMap<HolderId, Clock>,
    /// The last contact each holder keeps with another, keyed (self, other) (M8).
    #[serde(default)]
    pub contacts: BTreeMap<(HolderId, HolderId), Contact>,
    /// The party's shared time and the date it believes (M8).
    #[serde(default)]
    pub party_time: PartyTime,
    /// The signal bus's subscriptions, in call order (M8).
    #[serde(default)]
    pub bus: Bus,
    /// Where the party is.
    pub position: Position,
    /// Mutable per-map state.
    pub maps: BTreeMap<MapId, MapState>,
    /// What the party knows.
    pub automap: Automap,
    /// The hidden objects the party has found and the lore it has been told once (M8.5 7d):
    /// the party's knowledge, not the map's.
    #[serde(default, skip_serializing_if = "Knowledge::is_empty")]
    pub known: Knowledge,
    /// The steps left with no roll on a map's random table: set when an encounter begins to
    /// the rules value `encounter_quiet_steps`, one less each step after (owner, 2026-11-12).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub quiet: u16,
    /// What each member is linked to (owner, 2026-11-14): the targets an option whose range is
    /// `Link` reaches for them, wherever they are. A door is kept by its canonical edge.
    /// Unwritten when none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub links: Links,
    /// What the party is doing.
    pub mode: Mode,
    /// Named integer flags.
    pub flags: BTreeMap<FlagId, i64>,
    /// Difficulty options.
    pub settings: Settings,
    /// The party.
    pub party: Party,
    /// Commands applied so far.
    pub turn: u64,
    /// The party's log: the newest `LOG_CAPACITY` events, stamped (M8.5 7f). The character
    /// save carries it, and `events.tail` reads it; not part of the world's RON or the
    /// fingerprint.
    #[serde(skip)]
    pub log: Vec<crate::log::Logged>,
    /// The interactions since the world's base and what each changed (PRD D28). The character
    /// save carries it (M8.5 7d); not part of the fingerprint.
    #[serde(skip)]
    pub journal: Journal,
    /// The bases the journal's changes lie over: `None` for base 0, the packs as written; a
    /// converted old save or a fold sets them (M8.5 7d). Not part of the fingerprint.
    #[serde(skip)]
    pub origin: Option<crate::save::Bases>,
    /// The interactions folded away, oldest first (M8.5 7e): the history before the bases. The
    /// character save names them; not part of the fingerprint.
    #[serde(skip)]
    pub archive: Vec<crate::save::Archived>,
    /// The pack migrations it went through, oldest first (M8.5 7h6). The character save
    /// carries them; not part of the fingerprint.
    #[serde(skip)]
    pub migrated: Vec<crate::save::Migrated>,
}

/// Why a new game could not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewGameError {
    /// No loaded pack names an entry map.
    NoEntryMap,
}

impl fmt::Display for NewGameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("no loaded pack names an entry map")
    }
}

impl core::error::Error for NewGameError {}

/// Why a save could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// The text is not a world.
    Parse(DataError),
    /// The save was written by a schema this build has no migration for.
    Schema(u32),
    /// The save's packs differ from the loaded ones; pass `force` to load anyway.
    PackMismatch,
    /// The party stands on a map no loaded pack defines, or outside it.
    BadPosition(Position),
    /// The saved encounter or fight is not one this build can continue.
    BadCombat(&'static str),
    /// A member's sheet contradicts itself (an equipped item that is not carried).
    BadParty(&'static str),
    /// The saved service is not the one on the party's tile.
    BadTown,
    /// A character save that does not hold together: what is wrong (M8.5 7d).
    BadSave(String),
    /// A world base a save names is missing or not what its name says: which.
    BadBase(String),
    /// The save names what the loaded packs do not have, each with where (M8.5 7h3).
    Unresolved(Vec<crate::save::Missing>),
    /// The packs' migrations change the save, and the load was not told to apply them: each
    /// offered file, by pack (M8.5 7h6).
    NeedsMigration(Vec<(String, String)>),
    /// The world rebuilt from the save is not the one the save recorded.
    Diverged {
        /// What the save recorded.
        expected: u64,
        /// What the replay reached.
        actual: u64,
    },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Parse(e) => write!(f, "save is not readable: {e}"),
            LoadError::Schema(s) => write!(
                f,
                "save schema {s} is not supported; this build reads {SAVE_SCHEMA}"
            ),
            LoadError::PackMismatch => f.write_str("save was made with different packs"),
            LoadError::BadPosition(p) => write!(f, "save position {p} is not on a loaded map"),
            LoadError::BadCombat(why) => write!(f, "save combat cannot continue: {why}"),
            LoadError::BadParty(why) => write!(f, "save party is inconsistent: {why}"),
            LoadError::BadTown => f.write_str("save service is not the one where the party stands"),
            LoadError::BadSave(why) => write!(f, "save does not hold together: {why}"),
            LoadError::BadBase(which) => write!(f, "world base {which} is missing or altered"),
            LoadError::Unresolved(missing) => {
                f.write_str("save names what the packs no longer have:")?;
                for (i, m) in missing.iter().enumerate() {
                    write!(f, "{} {m}", if i == 0 { "" } else { ";" })?;
                }
                Ok(())
            }
            LoadError::NeedsMigration(files) => {
                f.write_str("the packs' migrations change it; migrate applies them")?;
                for (i, (pack, file)) in files.iter().enumerate() {
                    write!(f, "{} {pack} {file}", if i == 0 { ":" } else { "," })?;
                }
                Ok(())
            }
            LoadError::Diverged { expected, actual } => write!(
                f,
                "save rebuilt the world {actual:016x}, not the recorded {expected:016x}"
            ),
        }
    }
}

impl core::error::Error for LoadError {}

impl World {
    /// A new game on the packs' entry map, with an empty party and the given settings.
    pub fn new(data: &Data, seed: u64, settings: Settings) -> Result<World, NewGameError> {
        let map = data.entry.ok_or(NewGameError::NoEntryMap)?;
        let def = &data.maps[&map].def;
        let (x, y, facing) = def.start;
        let mut clocks = BTreeMap::new();
        clocks.insert(PARTY, Clock::new(EraId(0)));
        Ok(World {
            schema: SAVE_SCHEMA,
            seed,
            packs: data.fingerprints.clone(),
            rngs: BTreeMap::new(),
            clocks,
            contacts: BTreeMap::new(),
            party_time: PartyTime::default(),
            bus: crate::time::subscriptions(data),
            position: Position {
                map,
                level: def.start_level,
                x,
                y,
                facing,
            },
            maps: BTreeMap::new(),
            automap: Automap::default(),
            known: Knowledge::default(),
            quiet: 0,
            links: Links::new(),
            mode: Mode::Explore,
            flags: BTreeMap::new(),
            settings,
            party: Party::default(),
            turn: 0,
            log: Vec::new(),
            journal: Journal::default(),
            origin: None,
            archive: Vec::new(),
            migrated: Vec::new(),
        })
    }

    /// Whether the settings allow a save where the party stands: inside an inn counts as one.
    #[must_use]
    pub const fn may_save(&self) -> bool {
        let at_inn = matches!(
            &self.mode,
            Mode::Town(ServiceState {
                kind: ServiceKind::Inn,
                ..
            })
        );
        self.settings.may_save(at_inn)
    }

    /// The RNG stream `name`, created from the seed on first use.
    pub fn stream(&mut self, name: &StreamName) -> &mut Pcg32 {
        let seed = self.seed;
        self.rngs
            .entry(name.clone())
            .or_insert_with(|| Pcg32::for_stream(seed, name))
    }

    /// The party's clock.
    #[must_use]
    pub fn party_clock(&self) -> Clock {
        self.clocks
            .get(&PARTY)
            .copied()
            .unwrap_or(Clock::new(EraId(0)))
    }

    /// Mutable state of the map the party is on, created on first touch.
    pub fn map_state(&mut self, map: MapId) -> &mut MapState {
        self.maps.entry(map).or_default()
    }

    /// Drop what holds only defaults: an object's state back where it started, a map with
    /// nothing changed. The world then reads the same however it came to be, played or rebuilt
    /// from its parts (M8.5 7d).
    pub(crate) fn prune(&mut self) {
        for state in self.maps.values_mut() {
            state.objects.retain(|_, o| *o != ObjectState::default());
            state.worn_doors.retain(|_, d| *d != DoorWear::default());
        }
        self.maps.retain(|_, s| *s != MapState::default());
    }

    /// Set a flag: the one writer of `flags` in play (actions on the bus, B1). A flag never set
    /// reads 0; a value it already has changes nothing and tells nothing.
    pub(crate) fn set_flag(&mut self, data: &Data, flag: FlagId, value: i64, events: &mut Told) {
        let from = self.flags.get(&flag).copied().unwrap_or(0);
        if from == value {
            return;
        }
        self.flags.insert(flag, value);
        events.did(crate::deed::Act::Flag {
            flag,
            from,
            to: value,
        });
        events.push(Event::FlagChanged {
            flag: data.registry.flags.name(flag).unwrap_or_default().into(),
            from,
            to: value,
        });
    }

    /// Append events to the bounded log, stamped with the party's clock and map now.
    pub fn record(&mut self, events: &[Event]) {
        let (minute, map) = (self.party_clock().elapsed, self.position.map);
        self.log
            .extend(events.iter().map(|event| crate::log::Logged {
                minute,
                map,
                event: event.clone(),
            }));
        crate::log::bound(&mut self.log);
    }

    /// The save text.
    pub fn to_ron(&self) -> Result<String, DataError> {
        omnis_data::ron_io::to_string(self)
    }

    /// The hash of the canonical save text. Equal fingerprints on two platforms is the
    /// determinism test.
    pub fn fingerprint(&self) -> Result<u64, DataError> {
        Ok(fnv1a64(self.to_ron()?.as_bytes()))
    }

    /// A world from save text, migrated from an older schema when one applies and checked
    /// against the loaded packs. `force` skips the pack fingerprint comparison, not the
    /// structural checks.
    pub fn from_ron(text: &str, data: &Data, force: bool) -> Result<World, LoadError> {
        #[derive(Deserialize)]
        struct Header {
            schema: u32,
        }
        let header: Header = omnis_data::ron_io::parse(text).map_err(LoadError::Parse)?;
        let schema = header.schema;
        let mut world: World = match schema {
            1 => omnis_data::ron_io::parse::<WorldV1>(text)
                .map(v1_to_v2)
                .map_err(LoadError::Parse)?,
            // Schema 7 is the last whole-world save; 8 and 9 are whole worlds only as snapshots.
            2..=SAVE_SCHEMA => omnis_data::ron_io::parse(text).map_err(LoadError::Parse)?,
            other => return Err(LoadError::Schema(other)),
        };
        if schema < SAVE_SCHEMA {
            // Before the migrations, which look items up by the numbers they find.
            crate::save::remap::before_names(&mut world, data);
        }
        if schema <= 2 {
            world = v2_to_v3(world);
        }
        if schema <= 3 {
            world = v3_to_v4(world, data);
        }
        if schema <= 4 {
            world = v4_to_v5(world);
        }
        if schema <= 5 {
            world = v5_to_v6(world, data);
        }
        if schema <= 6 {
            world = v6_to_v7(world, data);
        }
        world.known = legacy_knowledge(text).map_err(LoadError::Parse)?;
        crate::save::rows::world(data, &mut world)?;
        world.prune();
        world.schema = SAVE_SCHEMA;
        world.checked(data, force)
    }

    /// The world, when it fits the loaded packs: the same packs unless `force`, the party on a
    /// loaded cell, a mode that can go on, a party whose sheets agree. What a load checks after
    /// reading, and what joining a world's parts checks (`save::join`).
    pub(crate) fn checked(self, data: &Data, force: bool) -> Result<World, LoadError> {
        if !force && self.packs != data.fingerprints {
            return Err(LoadError::PackMismatch);
        }
        let p = self.position;
        if !data
            .maps
            .get(&p.map)
            .is_some_and(|map| map.cell(p.level, p.x, p.y).is_some())
        {
            return Err(LoadError::BadPosition(p));
        }
        self.check_mode(data)?;
        self.check_party()?;
        Ok(self)
    }

    /// Every equipped item must be carried: the rules read slots, so a slot naming an item
    /// the member does not have is a hand-edited save.
    fn check_party(&self) -> Result<(), LoadError> {
        for member in &self.party.members {
            if member
                .equipped
                .values()
                .any(|item| !member.equipment.iter().any(|(id, n)| id == item && *n > 0))
            {
                return Err(LoadError::BadParty("an equipped item is not carried"));
            }
        }
        Ok(())
    }

    /// A saved encounter or fight must name known monsters and, in a fight, wait on a living
    /// member: the turn loop parks there between commands, so anything else is a hand-edited
    /// save. A saved service must be the one on the party's tile, of the kind it says.
    fn check_mode(&self, data: &Data) -> Result<(), LoadError> {
        let stacks = match &self.mode {
            Mode::Explore => return Ok(()),
            Mode::Town(state) => {
                let p = self.position;
                let here = data
                    .maps
                    .get(&p.map)
                    .and_then(|m| m.site_at(p.level, p.x, p.y));
                let kind = data.services.get(&state.service).map(|s| s.kind);
                return if here == Some(state.service) && kind == Some(state.kind) {
                    Ok(())
                } else {
                    Err(LoadError::BadTown)
                };
            }
            Mode::Encounter(e) => &e.stacks,
            Mode::Combat(c) => &c.encounter.stacks,
        };
        if stacks
            .iter()
            .any(|s| !data.monsters.contains_key(&s.monster))
        {
            return Err(LoadError::BadCombat("a stack names an unknown monster"));
        }
        if let Mode::Combat(c) = &self.mode {
            let waiting = c
                .order
                .get(usize::from(c.current))
                .and_then(|entry| match entry.actor {
                    ActorRef::Member(id) => self.party.members.iter().find(|m| m.id == id),
                    _ => None,
                });
            if !waiting.is_some_and(|m| !m.is_down()) {
                return Err(LoadError::BadCombat(
                    "the fight is not waiting on a living member",
                ));
            }
        }
        Ok(())
    }
}
