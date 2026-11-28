//! What it costs to copy the world before a command, so a refused command can put it back
//! (universal hooks, step 1; `tasks/plans/universal-hooks.md`). Printed for the two golden
//! replays' worlds at their ends, with a full log: the copy whole, the copy with the log, the
//! journal and the archive left out (they are not what a command's failure changes), and for
//! scale a turn on the spot and a step, each a mean over many runs.
//! `cargo test -p omnis-sim --test measure snapshot -- --ignored --nocapture`.

use super::common::data;
use omnis_core::{Direction, Rotation};
use omnis_data::ron_io::read_ron;
use omnis_sim::replay::{Replay, replay_world};
use omnis_sim::{Command, World, apply};
use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant; // lint-sim: allow (an ignored measurement of wall time, never the simulation's)

const RUNS: u32 = 2000;

fn nanos(mut run: impl FnMut()) -> u128 {
    let start = Instant::now(); // lint-sim: allow
    for _ in 0..RUNS {
        run();
    }
    start.elapsed().as_nanos() / u128::from(RUNS)
}

fn ended(name: &str) -> World {
    let data = data();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/replays")
        .join(format!("{name}.ron"));
    let replay: Replay = read_ron(&path, &path).unwrap_or_else(|e| panic!("{e}"));
    replay_world(&data, replay.seed, replay.settings, &replay.commands)
        .unwrap_or_else(|e| panic!("{e}"))
}

#[test]
#[ignore = "a measurement, run deliberately"]
fn snapshot_cost() {
    let data = data();
    for name in ["walk", "fight"] {
        let mut world = ended(name);
        let whole = nanos(|| {
            black_box(world.clone());
        });
        let (log, journal, archive) = (
            core::mem::take(&mut world.log),
            core::mem::take(&mut world.journal),
            core::mem::take(&mut world.archive),
        );
        let lean = nanos(|| {
            black_box(world.clone());
        });
        let (logged, entries) = (log.len(), journal.len());
        world.log = log;
        world.journal = journal;
        world.archive = archive;
        // For scale: what a command costs now, on a copy each time (the copy's cost taken off).
        let turn = nanos(|| {
            let mut copy = world.clone();
            let _ = black_box(apply(&mut copy, &data, Command::Turn(Rotation::Left)));
        })
        .saturating_sub(whole);
        let step = nanos(|| {
            let mut copy = world.clone();
            let _ = black_box(apply(&mut copy, &data, Command::Step(Direction::Forward)));
        })
        .saturating_sub(whole);
        println!(
            "{name}: log {logged} events, journal {entries} entries, maps {}; copy whole {whole} ns, \
             copy without log, journal, archive {lean} ns; a turn {turn} ns, a step {step} ns",
            world.maps.len()
        );
    }
}

/// What raising a command's deeds on the bus costs when nobody answers them (actions on the
/// bus, B3: light): a command with the subscriptions as they are (every region's, so every
/// deed is heard and drained) against the same command with none (nothing is raised).
/// `cargo test -p omnis-sim --test measure deeds_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, run deliberately"]
fn deeds_cost() {
    let data = data();
    for name in ["walk", "fight"] {
        let mut world = ended(name);
        world.log.clear();
        let mut silent = world.clone();
        silent.bus = omnis_sim::bus::Bus::default();
        for (label, command) in [
            ("a turn", Command::Turn(Rotation::Around)),
            ("a step back", Command::Step(Direction::Back)),
        ] {
            let deeds = omnis_sim::enact(&mut world.clone(), &data, command.clone())
                .map_or(0, |told| told.deeds.len());
            let cost = |of: &World| {
                nanos(|| {
                    let mut copy = of.clone();
                    let _ = black_box(apply(&mut copy, &data, command.clone()));
                })
            };
            // Alternated, so a drift of the machine falls on both.
            let (mut heard, mut unheard) = (u128::MAX, u128::MAX);
            for _ in 0..5 {
                heard = heard.min(cost(&world));
                unheard = unheard.min(cost(&silent));
            }
            println!(
                "{name}, {label} ({deeds} deeds): raised {heard} ns, not raised {unheard} ns, \
                 the raise {} ns",
                heard.saturating_sub(unheard)
            );
        }
    }
}
