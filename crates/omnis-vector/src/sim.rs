//! The world, kept private: this crate reaches the simulation only through the engine's API
//! (ARCHITECTURE.md §4.9, A17), as the methods of [`SimWorld`], and reads it through
//! [`Views`]. `World`'s fields are not API. Tests reach the world as a fixture
//! (`test-fixtures`); the library is checked without it, so a field read does not compile.
//! Bevy-free.

use omnis_sim::api::{
    BeingView, CastView, CombatView, Command, CreationView, Direction, Event, Facing, Here, Known,
    Level, MapId, ModeKind, NewGameError, ObjectsView, Op, OpError, PartyView, PileView, Position,
    Rejection, ReloadRefused, Reply, RestView, SaveCheck, SeenObject, ServiceView, Settings,
    Status, World, apply, automap, beings_on_level, cast_view, combat_view, creation_view,
    dispatch, door_broken, door_collapsed, door_damage, door_open, door_scars, here, object_blocks,
    objects_on_level, objects_view, party_view, reload, rest_view, service_view, solid_near,
    status, step_lands, step_refused, viewport,
};
use omnis_sim::omnis_data::Data;
use std::collections::BTreeMap;

/// The authoritative world, private to this module.
#[derive(Debug, Clone)]
pub struct SimWorld(World);

impl SimWorld {
    /// A running game on `world`.
    #[must_use]
    pub fn new(world: World) -> SimWorld {
        SimWorld(world)
    }

    /// A new game (`World::new`).
    ///
    /// # Errors
    /// The packs have no entry map, or the settings are refused.
    pub fn start(data: &Data, seed: u64, settings: Settings) -> Result<SimWorld, NewGameError> {
        World::new(data, seed, settings).map(SimWorld)
    }

    /// Apply one command (`api::apply`).
    ///
    /// # Errors
    /// The simulation's rejection; the world is unchanged.
    pub fn apply(&mut self, data: &Data, command: Command) -> Result<Vec<Event>, Rejection> {
        apply(&mut self.0, data, command)
    }

    /// What `command` would do now, tried on a copy; the world is unchanged.
    ///
    /// # Errors
    /// The simulation's rejection.
    pub fn trial(&self, data: &Data, command: &Command) -> Result<Vec<Event>, Rejection> {
        apply(&mut self.0.clone(), data, command.clone())
    }

    /// What `chosen` may be aimed at by `member` now, each with the engine's refusal; empty
    /// when the engine has no list to give (not a member, not their turn).
    #[must_use]
    pub fn targets(
        &self,
        data: &Data,
        member: omnis_sim::omnis_core::CharacterId,
        chosen: &omnis_sim::api::Chosen,
    ) -> Vec<omnis_sim::api::TargetView> {
        omnis_sim::api::targets(&self.0, data, member, chosen).unwrap_or_default()
    }

    /// Answer one op of the JSON protocol (`api::dispatch`).
    ///
    /// # Errors
    /// As `api::dispatch`; host ops answer `HostOnly`.
    pub fn dispatch(&mut self, data: &Data, op: &Op) -> Result<Reply, OpError> {
        dispatch(&mut self.0, data, op)
    }

    /// Every member's spells castable outside a fight (`api::cast_view`).
    #[must_use]
    pub fn casts(&self, data: &Data) -> Vec<CastView> {
        cast_view(&self.0, data)
    }

    /// What a rest would do for each member, and why either rest is refused (`api::rest_view`).
    #[must_use]
    pub fn rest(&self, data: &Data) -> RestView {
        rest_view(&self.0, data)
    }

    /// Where the party is and what it is doing (`api::here`).
    #[must_use]
    pub fn here(&self, data: &Data) -> Here {
        here(&self.0, data)
    }

    /// The party's position as registry numbers: `here`'s place looked up in the packs.
    /// `None` only for a map no pack names, which a loaded world never stands on.
    #[must_use]
    pub fn position(&self, data: &Data) -> Option<Position> {
        position(data, &self.here(data))
    }

    /// The party's position while it explores; `None` in a fight, a service or anywhere
    /// movement stops.
    #[must_use]
    pub fn exploring_at(&self, data: &Data) -> Option<Position> {
        let here = self.here(data);
        if here.mode == ModeKind::Explore {
            position(data, &here)
        } else {
            None
        }
    }

    /// How many tiles the party sees (`api::viewport`'s `visibility_depth`); 6 when its map
    /// is not loaded.
    #[must_use]
    pub fn sight(&self, data: &Data) -> u8 {
        viewport(&self.0, data).map_or(6, |v| v.visibility_depth)
    }

    /// The party and every member's sheet (`api::party_view`).
    #[must_use]
    pub fn party(&self, data: &Data) -> PartyView {
        party_view(&self.0, data)
    }

    /// Every world flag and its value, 0 when unset, in registry order (`api::flags`).
    #[must_use]
    pub fn flags(&self, data: &Data) -> Vec<(String, i64)> {
        omnis_sim::api::flags(&self.0, data)
    }

    /// The world's parts by size and whether they join back (`api::split_report`).
    ///
    /// # Errors
    /// A part that would not serialize.
    pub fn split_report(&self, data: &Data) -> Result<omnis_sim::api::SplitReport, String> {
        omnis_sim::api::split_report(&self.0, data).map_err(|e| e.to_string())
    }

    /// How many interactions a load lays over the bases (`api::journal_len`).
    #[must_use]
    pub fn journal_len(&self) -> usize {
        omnis_sim::api::journal_len(&self.0)
    }

    /// The party's log, oldest first (`api::history`, M8.5 7f).
    #[must_use]
    pub fn history(&self) -> &[omnis_sim::api::Logged] {
        omnis_sim::api::history(&self.0)
    }

    /// How many archive segments the folds have put away (`api::archive_len`).
    #[must_use]
    pub fn archive_len(&self) -> usize {
        omnis_sim::api::archive_len(&self.0)
    }

    /// The encounter or fight, if one is on (`api::combat_view`).
    #[must_use]
    pub fn combat(&self, data: &Data) -> Option<CombatView> {
        combat_view(&self.0, data)
    }

    /// The service the party is inside, if any (`api::service_view`).
    #[must_use]
    pub fn service(&self, data: &Data) -> Option<ServiceView> {
        service_view(&self.0, data)
    }

    /// What the party knows of a level of a map (`api::automap`).
    #[must_use]
    pub fn automap(&self, map: MapId, level: Level) -> Option<&BTreeMap<(u16, u16), Known>> {
        automap(&self.0, map, level)
    }

    /// Whether a door is open in the world (`api::door_open`).
    #[must_use]
    pub fn door_open(&self, map: MapId, level: Level, x: u16, y: u16, facing: Facing) -> bool {
        door_open(&self.0, map, level, x, y, facing)
    }

    /// Whether a door's doorway fell in and is rubble still (`api::door_collapsed`).
    #[must_use]
    pub fn door_collapsed(&self, map: MapId, level: Level, x: u16, y: u16, facing: Facing) -> bool {
        door_collapsed(&self.0, map, level, x, y, facing)
    }

    /// Hit points a door has lost in the world (`api::door_damage`).
    #[must_use]
    pub fn door_damage(&self, map: MapId, level: Level, x: u16, y: u16, facing: Facing) -> u16 {
        door_damage(&self.0, map, level, x, y, facing)
    }

    /// Where a door is cracked in the world (`api::door_scars`).
    #[must_use]
    pub fn door_scars(
        &self,
        map: MapId,
        level: Level,
        x: u16,
        y: u16,
        facing: Facing,
    ) -> Vec<Facing> {
        door_scars(&self.0, map, level, x, y, facing)
    }

    /// What a repair of `target` by tools would take (`query::repair_quote`).
    ///
    /// # Errors
    /// The engine's reason the thing is none to repair.
    pub fn repair_quote(
        &self,
        data: &Data,
        target: &omnis_sim::Target,
    ) -> Result<omnis_sim::repair::RepairQuote, Rejection> {
        omnis_sim::query::repair_quote(&self.0, data, target)
    }

    /// Whether a door is broken in the world (`api::door_broken`).
    #[must_use]
    pub fn door_broken(&self, map: MapId, level: Level, x: u16, y: u16, facing: Facing) -> bool {
        door_broken(&self.0, map, level, x, y, facing)
    }

    /// Whether the party faces a door, and if so whether it is open.
    #[must_use]
    pub fn faced_door(&self, data: &Data) -> Option<bool> {
        let p = self.position(data)?;
        let map = data.maps.get(&p.map)?;
        map.cell(p.level, p.x, p.y)?
            .doors
            .has(p.facing)
            .then(|| self.door_open(p.map, p.level, p.x, p.y, p.facing))
    }

    /// Whether an object's footprint stops a step out of `(x, y)` toward `heading`
    /// (`api::object_blocks`), as the engine's step checks it.
    #[must_use]
    pub fn object_blocks(
        &self,
        data: &Data,
        map: MapId,
        level: Level,
        cell: (u16, u16),
        heading: Facing,
    ) -> bool {
        object_blocks(&self.0, data, map, level, cell, heading)
    }

    /// The footprints the party cannot pass through about cell `(x, y)` (`api::solid_near`), in
    /// sixteenths of a cell from the map's north-west corner.
    #[must_use]
    pub fn solid_near(
        &self,
        data: &Data,
        map: MapId,
        level: Level,
        cell: (u16, u16),
    ) -> Vec<omnis_sim::api::Footprint> {
        solid_near(&self.0, data, map, level, cell)
    }

    /// Why a hook would refuse a step out of `(x, y)` toward `heading`, if one would
    /// (`api::step_refused`): the engine's own ask, with nothing changed.
    #[must_use]
    pub fn step_refused(
        &self,
        data: &Data,
        map: MapId,
        level: Level,
        cell: (u16, u16),
        heading: Facing,
    ) -> Option<Rejection> {
        step_refused(&self.0, data, map, level, cell, heading)
    }

    /// The objects in the party's reach, with what each offers and why not, and the pile on its
    /// cell (`api::objects_view`).
    #[must_use]
    pub fn objects(&self, data: &Data) -> ObjectsView {
        objects_view(&self.0, data)
    }

    /// The piles within the party's reach, each where it lies (`api::piles_in_reach`).
    #[must_use]
    pub fn piles_in_reach(&self, data: &Data) -> Vec<PileView> {
        omnis_sim::api::piles_in_reach(&self.0, data)
    }

    /// Every object and pile on a level of a map as the party would see them drawn
    /// (`api::objects_on_level`).
    #[must_use]
    pub fn objects_on(
        &self,
        data: &Data,
        map: MapId,
        level: Level,
    ) -> (Vec<SeenObject>, Vec<PileView>) {
        objects_on_level(&self.0, data, map, level)
    }

    /// Every group standing on a level of a map, as the party would see it drawn
    /// (`api::beings_on_level`, M8.5 step 2c).
    #[must_use]
    pub fn beings_on(&self, data: &Data, map: MapId, level: Level) -> Vec<BeingView> {
        beings_on_level(&self.0, data, map, level)
    }
}

/// The game's world answers the scene's questions from its state (M5.7).
impl crate::scene::Occupancy for SimWorld {
    fn door_open(&self, map: MapId, level: Level, x: u16, y: u16, facing: Facing) -> bool {
        SimWorld::door_open(self, map, level, x, y, facing)
    }

    fn door_broken(&self, map: MapId, level: Level, x: u16, y: u16, facing: Facing) -> bool {
        SimWorld::door_broken(self, map, level, x, y, facing)
    }

    fn door_collapsed(&self, map: MapId, level: Level, x: u16, y: u16, facing: Facing) -> bool {
        SimWorld::door_collapsed(self, map, level, x, y, facing)
    }

    fn door_scars(&self, map: MapId, level: Level, x: u16, y: u16, facing: Facing) -> Vec<Facing> {
        SimWorld::door_scars(self, map, level, x, y, facing)
    }

    fn objects_on(
        &self,
        data: &Data,
        map: MapId,
        level: Level,
    ) -> (Vec<SeenObject>, Vec<PileView>) {
        SimWorld::objects_on(self, data, map, level)
    }

    fn beings_on(&self, data: &Data, map: MapId, level: Level) -> Vec<BeingView> {
        SimWorld::beings_on(self, data, map, level)
    }
}

impl SimWorld {
    /// Where a step in `direction` would leave the party (`api::step_lands`).
    #[must_use]
    pub fn step_lands(&self, data: &Data, direction: Direction) -> Option<Position> {
        step_lands(&self.0, data, direction)
    }

    /// The files that save the world at `path`: the world folder's, then the character save
    /// (`api::save_files`).
    ///
    /// # Errors
    /// The save rule refuses a save here, or a part will not serialize.
    pub fn save_files(
        &self,
        data: &Data,
        path: &str,
    ) -> Result<Vec<omnis_sim::api::FileOut>, OpError> {
        omnis_sim::api::save_files(&self.0, data, path)
    }

    /// `game.status` (`api::status`).
    ///
    /// # Errors
    /// The world could not be fingerprinted.
    pub fn status(&self, data: &Data) -> Result<Status, OpError> {
        status(&self.0, data)
    }

    /// Take freshly loaded packs in place of `old`, the ones it runs on (`api::reload`, M8.5
    /// 7h5): the world is fitted to them by name, through their migrations with `migrate`
    /// (7h6), or nothing changes.
    ///
    /// # Errors
    /// The fresh packs lack a name the world holds, or cannot hold it; with the report.
    pub fn reload(
        &mut self,
        old: &Data,
        fresh: &Data,
        migrate: bool,
    ) -> Result<SaveCheck, ReloadRefused> {
        reload(&mut self.0, old, fresh, migrate)
    }

    /// Put a loaded world in place of this one.
    pub fn replace(&mut self, world: World) {
        self.0 = world;
    }

    /// Every view the shell reads.
    #[must_use]
    pub fn views(&self, data: &Data) -> Views {
        Views::of(self, data)
    }
}

/// The world itself, for tests that build or inspect a fixture.
#[cfg(any(test, feature = "test-fixtures"))]
impl core::ops::Deref for SimWorld {
    type Target = World;
    fn deref(&self) -> &World {
        &self.0
    }
}

/// The world itself, mutable, for tests that build a fixture.
#[cfg(any(test, feature = "test-fixtures"))]
impl core::ops::DerefMut for SimWorld {
    fn deref_mut(&mut self) -> &mut World {
        &mut self.0
    }
}

/// A place as registry numbers, when a pack names its map.
fn position(data: &Data, here: &Here) -> Option<Position> {
    Some(Position {
        map: data.registry.maps.get(&here.position.map)?,
        level: here.position.level,
        x: here.position.x,
        y: here.position.y,
        facing: here.position.facing,
    })
}

/// The settings a game starts with: the player's choices, and `Dev` commands accepted in builds
/// with the developer tools (as the retired client's `game_settings`), so the dev socket's
/// `time.reconcile` and the debug tools work there. A save says what it was started with.
#[must_use]
pub fn game_settings(base: Settings) -> Settings {
    Settings {
        devtools: cfg!(feature = "devtools"),
        ..base
    }
}

/// What the shell reads of the world each frame: the engine's views, refreshed by the session
/// after every accepted command and every new world.
#[derive(Debug, Clone, PartialEq)]
pub struct Views {
    /// Where the party is and what it is doing.
    pub here: Here,
    /// `here`'s place as registry numbers, for the maps the packs hold.
    pub position: Position,
    /// The party and every member's sheet.
    pub party: PartyView,
    /// The encounter or fight, if one is on.
    pub combat: Option<CombatView>,
    /// The service the party is inside: every offer with its command, price and refusal.
    pub service: Option<ServiceView>,
    /// Every member's spells castable outside a fight, with cost and refusal.
    pub casts: Vec<CastView>,
    /// What a short or a long rest would do now, and why either is refused.
    pub rest: RestView,
    /// What a new member's draft may be (the loaded rules', so a rule set over the dev socket
    /// shows at the next refresh).
    pub creation: CreationView,
    /// Every world flag with its value, in registry order; only in a devtools world, for the
    /// debug panel (the retired client's rule).
    pub flags: Vec<(String, i64)>,
    /// How many tiles the party sees from where it stands, as the engine counts them (the
    /// terrain, a light, height), for the fog.
    pub sight: u8,
    /// The objects in reach with their interactions, and the pile on the party's cell (M8.5
    /// step 2b).
    pub objects: ObjectsView,
    /// How many interactions the engine has journaled since the world's base (M8.5 7d).
    pub journal: usize,
    /// How many archive segments the folds have put away (M8.5 7e).
    pub archive: usize,
    /// How many names a save's world manifest holds for these packs (M8.5 7h2); only in a
    /// devtools world, for the debug panel.
    pub names: usize,
}

impl Views {
    /// Every view of `world`, read through the engine's API only.
    #[must_use]
    pub fn of(world: &SimWorld, data: &Data) -> Views {
        let here = world.here(data);
        let here_devtools = here.settings.devtools;
        // A map no pack names (never the case for a loaded world) reads as one no pack holds.
        let position = position(data, &here).unwrap_or(Position {
            map: MapId(u32::MAX),
            level: here.position.level,
            x: here.position.x,
            y: here.position.y,
            facing: here.position.facing,
        });
        Views {
            here,
            position,
            party: world.party(data),
            combat: world.combat(data),
            service: world.service(data),
            casts: world.casts(data),
            rest: world.rest(data),
            creation: creation_view(data),
            flags: if here_devtools {
                world.flags(data)
            } else {
                Vec::new()
            },
            sight: world.sight(data),
            objects: world.objects(data),
            journal: world.journal_len(),
            archive: world.archive_len(),
            names: if here_devtools {
                omnis_sim::api::NameTable::of(data).len()
            } else {
                0
            },
        }
    }

    /// Whether the party is exploring (not in an encounter, a fight or a service).
    #[must_use]
    pub fn exploring(&self) -> bool {
        self.here.mode == ModeKind::Explore
    }

    /// Whether the party can no longer fight: every member is down, dead or incapacitated (or
    /// none is left). A fallen party walks no further (`screen::defeat`).
    #[must_use]
    pub fn fallen(&self) -> bool {
        !self.party.members.iter().any(|m| m.can_fight)
    }
}
