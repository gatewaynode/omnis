//! Shared builders: the real packs, a world with the fixed party, and a frame driver.

#![allow(dead_code)]

pub mod app;
pub mod editor;
pub mod fight;

use omnis_sim::omnis_core::{CharacterId, Facing, MapId, Position};
use omnis_sim::omnis_data::{Data, load_packs};
use omnis_sim::{Command, Event, PartyCommand, Settings};
use omnis_vector::bind::{Binder, Outcome};
use omnis_vector::party;
use omnis_vector::pose::Pose;
use omnis_vector::sim::{SimWorld, Views};
use std::path::PathBuf;

pub const SEED: u64 = 7;

/// The shipped maps the flat-map checks run on: every one but the depths, which carry the
/// owner's height and pile at (1, 9), drawn in the editor (2026-10-31). At least three.
pub fn flat_maps(data: &Data) -> Vec<(MapId, &omnis_sim::omnis_data::MapData)> {
    let depths = map(data, "test:map:depths");
    let flat: Vec<_> = data
        .maps
        .iter()
        .filter(|(id, _)| **id != depths)
        .map(|(id, m)| (*id, m))
        .collect();
    assert!(flat.len() >= 3, "{} flat maps", flat.len());
    flat
}

/// Put the party on the meadow cell the test pack started on before it gained the town: the
/// walking tests were written there. Set directly, so a session placed here does not replay
/// from its log (`town_session` does).
pub fn to_meadow(world: &mut SimWorld, data: &Data) -> Pose {
    let meadow = map(data, "test:map:meadow");
    place(world, meadow, 16, 16, Facing::North)
}

/// The base pack and the frozen fixture (`crates/omnis-sim/tests/packs/test`, id `test`): what
/// every test loads. The owner's own pack under `packs/` is never a test's.
pub fn data() -> Data {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (base, test) = (root.join("packs/base"), root.join(FIXTURE));
    load_packs(&[base.as_path(), test.as_path()]).expect("the shipped packs load")
}

/// The frozen fixture's path from the repository's root.
pub const FIXTURE: &str = "crates/omnis-sim/tests/packs/test";

/// The shipped packs and the engine's elevation fixture (M8.5 step 1a): slopes, cliffs, a
/// one-way edge and a ramp, on `heights:map:hills`.
pub fn heights_data() -> Data {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    load_packs(&[
        &root.join("packs/base"),
        &root.join("crates/omnis-sim/tests/packs/test"),
        &root.join("crates/omnis-sim/tests/packs/heights"),
    ])
    .expect("the fixture loads")
}

/// The shipped packs and the engine's objects fixture (M8.5 step 2): the yard.
pub fn objects_data() -> Data {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    load_packs(&[
        &root.join("packs/base"),
        &root.join("crates/omnis-sim/tests/packs/test"),
        &root.join("crates/omnis-sim/tests/packs/objects"),
    ])
    .expect("the fixture loads")
}

/// The shipped packs and the engine's hooks fixture (universal hooks, step 5): the row of
/// refusals and the pit of traps.
pub fn hooked_data() -> Data {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    load_packs(&[
        &root.join("packs/base"),
        &root.join("crates/omnis-sim/tests/packs/test"),
        &root.join("crates/omnis-sim/tests/packs/hooked"),
    ])
    .expect("the fixture loads")
}

/// Set the hooks fixture's flag, which arms its ward (1) and bars its gate (2).
pub fn press_plate(world: &mut SimWorld, data: &Data, value: i64) {
    let flag = data
        .registry
        .flags
        .get("hooked:flag:pressed")
        .expect("the fixture's flag");
    world.flags.insert(flag, value);
}

/// The shipped packs and the engine's levels fixture (M8.5 step 1b): a tower of four levels
/// joined by stairs, a ladder and a hole, on `levels:map:tower`.
pub fn levels_data() -> Data {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    load_packs(&[
        &root.join("packs/base"),
        &root.join("crates/omnis-sim/tests/packs/test"),
        &root.join("crates/omnis-sim/tests/packs/levels"),
    ])
    .expect("the fixture loads")
}

/// The member at marching-order `slot`, by identity.
/// Clear every placed group of `map`: a test about something else has no one standing in sight
/// (every placed group is seen since 2026-11-14).
pub fn clear_groups(world: &mut SimWorld, data: &Data, map: MapId) {
    let ids: Vec<String> = data.maps[&map]
        .encounters
        .iter()
        .map(|e| e.id.clone())
        .collect();
    world.maps.entry(map).or_default().cleared.extend(ids);
}

pub fn id(world: &SimWorld, slot: u8) -> CharacterId {
    world.party.members[usize::from(slot)].id
}

pub fn map(data: &Data, name: &str) -> MapId {
    *data
        .maps
        .iter()
        .find(|(_, m)| m.def.id == name)
        .map(|(id, _)| id)
        .expect("a test map")
}

/// A fresh world with the fixed party on the meadow (`to_meadow`).
pub fn session(data: &Data) -> (SimWorld, Binder) {
    let (mut world, binder) = town_session(data);
    to_meadow(&mut world, data);
    (world, binder)
}

/// A fresh world at the entry map (the town) with the fixed party, built through the binder so
/// the party commands are in its log and the session replays.
pub fn town_session(data: &Data) -> (SimWorld, Binder) {
    town_session_seeded(data, SEED)
}

/// `town_session` with its own seed.
pub fn town_session_seeded(data: &Data, seed: u64) -> (SimWorld, Binder) {
    let mut world = SimWorld::start(data, seed, Settings::default()).expect("an entry map");
    let mut binder = Binder::default();
    for draft in party::fixed() {
        binder
            .apply(
                &mut world,
                data,
                Command::Party(PartyCommand::Create(draft)),
            )
            .expect("a valid draft");
    }
    (world, binder)
}

/// Put the party somewhere directly (tests that do not replay).
pub fn place(world: &mut SimWorld, map: MapId, x: u16, y: u16, facing: Facing) -> Pose {
    world.position = Position {
        map,
        level: omnis_sim::omnis_core::Level::GROUND,
        x,
        y,
        facing,
    };
    Pose::at(world.position)
}

/// Drive `frames` frames, moving the ground point by `(dx, dz)` each and holding `yaw`.
/// Returns the final pose and every outcome's events.
pub fn drive(
    binder: &mut Binder,
    world: &mut SimWorld,
    data: &Data,
    mut pose: Pose,
    (dx, dz): (f32, f32),
    yaw: f32,
    frames: u32,
) -> (Pose, Vec<Event>, Vec<Outcome>) {
    let mut events = Vec::new();
    let mut outcomes = Vec::new();
    for _ in 0..frames {
        let to = Pose {
            x: pose.x + dx,
            z: pose.z + dz,
            yaw,
        };
        let out = binder.advance(world, data, pose, to);
        pose = out.pose.expect("advance always reports a pose");
        events.extend(out.events.iter().cloned());
        outcomes.push(out);
    }
    (pose, events, outcomes)
}

pub fn steps(log: &[Command]) -> usize {
    log.iter().filter(|c| matches!(c, Command::Step(_))).count()
}

/// The views of `world` as the shell reads them.
pub fn views(world: &SimWorld, data: &Data) -> Views {
    Views::of(world, data)
}

/// The context of a game in `world`, for the screen model; no quick save.
/// The history a context made without a session reads.
static NO_HISTORY: omnis_vector::history::History = omnis_vector::history::History::new();

pub fn ctx<'a>(
    data: &'a Data,
    world: &'a SimWorld,
    views: &'a Views,
) -> omnis_vector::screen::Ctx<'a> {
    omnis_vector::screen::Ctx {
        data,
        game: Some(omnis_vector::screen::Game {
            world,
            views,
            log: &[],
            unreplayable: None,
            history: &NO_HISTORY,
        }),
        save: omnis_vector::screen::Slot {
            path: "saves/none.ron",
            exists: false,
        },
        prefs: omnis_vector::settings::Prefs::default(),
        fits: omnis_vector::settings::SCALE_MAX,
        editing: None,
        playtest: false,
    }
}
