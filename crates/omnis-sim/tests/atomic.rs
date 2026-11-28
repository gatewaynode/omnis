//! A command is all or nothing (universal hooks, step 1; `tasks/plans/universal-hooks.md`): a
//! command that is refused leaves the world as it was, whatever it had already done when the
//! refusal came. Before 2026-11-28 a rule that failed part-way (a pack's broken formula) left
//! the party moved, a spell paid for or a fight's turn half resolved, and the command refused.
//! Proven by playing the golden replays' commands with one rule broken at a time.

use crate::common::data;
use crate::ledger::apply;
use omnis_data::ron_io::read_ron;
use omnis_sim::replay::Replay;
use omnis_sim::{Command, Rejection, RestCommand, World};
use std::path::PathBuf;

fn commands(name: &str) -> (u64, omnis_sim::Settings, Vec<Command>) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/replays")
        .join(format!("{name}.ron"));
    let replay: Replay = read_ron(&path, &path).unwrap_or_else(|e| panic!("{e}"));
    (replay.seed, replay.settings, replay.commands)
}

/// Play `name`'s commands and a long rest with `slot` broken, each refusal checked to have
/// changed nothing; how many refusals were a rule's.
fn rule_refusals(name: &str, slot: &str) -> usize {
    let mut data = data();
    let (seed, settings, mut script) = commands(name);
    script.push(Command::Rest(RestCommand::Long));
    // The world is made on whole rules, so a slot the start needs is broken only afterwards.
    let mut world = World::new(&data, seed, settings).unwrap();
    data.rules
        .set_slot(slot, "1 / 0")
        .unwrap_or_else(|e| panic!("{slot}: {e}"));
    let mut rules = 0;
    for (index, command) in script.into_iter().enumerate() {
        let before = world.clone();
        if let Err(rejection) = apply(&mut world, &data, command.clone()) {
            assert!(
                world == before,
                "{name}, {slot}: command {index} ({command:?}) was refused with {rejection:?} \
                 and changed the world"
            );
            if matches!(rejection, Rejection::Rule(_)) {
                rules += 1;
            }
        }
    }
    rules
}

/// Every slot here fails inside a command of the replays after that command began to change
/// the world: the step's encounter check comes after the move, a fight's rolls after the turn's
/// budget is spent, a rest's ambush after its dice. Each is reached at least once, so a slot a
/// later change drops from a replay is noticed here and not passed over.
#[test]
fn a_command_refused_by_a_broken_rule_changes_nothing() {
    for (replay, slot) in [
        ("walk", "encounter.random"),
        ("walk", "rest.ambush_chance"),
        ("fight", "attack.total"),
        ("fight", "attack.hit"),
        ("fight", "damage.total"),
        ("fight", "damage.adjusted"),
        ("fight", "turn.actions"),
    ] {
        assert!(
            rule_refusals(replay, slot) > 0,
            "{replay}, {slot}: never reached"
        );
    }
}
