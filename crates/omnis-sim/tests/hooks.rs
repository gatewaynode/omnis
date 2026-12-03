//! Hooks that answer before a thing is done (universal hooks, step 5.2): a pack's hook on a
//! thing or a bare cell is asked about a step, a use and a door while the command is checked,
//! and may refuse it with its reason or put another landing in its place. A refusal is a
//! rejection: nothing changes, no time passes and no die is rolled.

use crate::breaking_doors::{HAND, spell};
use crate::common::{base_pack, party_of, test_pack};
use crate::ledger::{apply, enacted};
use omnis_core::{Direction, Facing, Level, MapId, Position, Rotation};
use omnis_data::{Data, Verb, load_packs};
use omnis_sim::objects_view::objects_view;
use omnis_sim::{Act, Command, DevCommand, Event, Rejection, Settings, World};
use std::path::PathBuf;

pub const PRESSED: &str = "hooked:flag:pressed";

pub fn hooked() -> Data {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/packs/hooked");
    load_packs(&[&base_pack(), &test_pack(), &fixture]).unwrap_or_else(|r| panic!("{r}"))
}

pub fn row(data: &Data) -> MapId {
    data.registry.maps.get("hooked:map:row").expect("the row")
}

/// A party of `members` in the row at `x`, facing `facing`: four cells west to east, a door
/// between the first two, a post in the last and another beside it.
pub fn in_row(data: &Data, members: usize, x: u16, facing: Facing) -> World {
    let settings = Settings {
        devtools: true,
        ..Settings::default()
    };
    let mut world = World::new(data, 11, settings).expect("entry map");
    party_of(&mut world, data, members);
    world.position = Position {
        map: row(data),
        level: Level(0),
        x,
        y: 0,
        facing,
    };
    world
}

pub fn press(world: &mut World, data: &Data, value: i64) {
    let flag = PRESSED.into();
    apply(
        world,
        data,
        Command::Dev(DevCommand::SetFlag { flag, value }),
    )
    .expect("the flag");
}

pub fn refused(object: Option<&str>, hook: &str, key: &str) -> Rejection {
    Rejection::Hook {
        object: object.map(Into::into),
        hook: hook.into(),
        key: key.into(),
        member: None,
    }
}

pub fn pull(object: &str) -> Command {
    Command::Act {
        object: object.into(),
        verb: Verb::Pull,
        option: 0,
    }
}

pub const FORWARD: Command = Command::Step(Direction::Forward);

#[test]
fn a_cell_s_hook_refuses_the_step_while_its_requirement_holds() {
    let data = hooked();
    let mut world = in_row(&data, 1, 3, Facing::West);
    press(&mut world, &data, 1);
    let was = world.clone();
    assert_eq!(
        apply(&mut world, &data, FORWARD),
        Err(refused(None, "ward", "hooked:text:warded"))
    );
    assert_eq!(world, was, "a refusal leaves no trace");
    assert_eq!(
        omnis_sim::query::step_lands(&world, &data, Direction::Forward),
        None
    );
    // The same step is told to a client that asks first.
    let ahead = (world.position.map, Level(0), (3, 0), Facing::West);
    assert_eq!(
        omnis_sim::api::step_refused(&world, &data, ahead.0, ahead.1, ahead.2, ahead.3),
        Some(refused(None, "ward", "hooked:text:warded"))
    );
    // With the ward down the step is a step.
    press(&mut world, &data, 0);
    assert_eq!(
        omnis_sim::api::step_refused(&world, &data, ahead.0, ahead.1, ahead.2, ahead.3),
        None
    );
    apply(&mut world, &data, FORWARD).expect("the way is free");
    assert_eq!(world.position.x, 2);
}

#[test]
fn a_cell_s_hook_puts_another_landing_in_place_of_the_step_s() {
    let data = hooked();
    let mut world = in_row(&data, 1, 2, Facing::West);
    let lands = omnis_sim::query::step_lands(&world, &data, Direction::Forward);
    assert_eq!(lands.map(|p| (p.x, p.y)), Some((0, 0)));
    let told = enacted(&mut world, &data, FORWARD).expect("the slide");
    // The party steps onto the slide and is carried on, past the shut door, as through a portal.
    let moves: Vec<(u16, u16)> = told
        .events
        .iter()
        .filter_map(|e| match e {
            Event::Moved { to, .. } => Some((to.x, to.y)),
            _ => None,
        })
        .collect();
    assert_eq!(moves, [(1, 0), (0, 0)]);
    assert_eq!((world.position.x, world.position.facing), (0, Facing::West));
    let entered: Vec<u16> = told
        .deeds
        .iter()
        .filter_map(|d| match d.act {
            Act::Enter { x, .. } => Some(x),
            _ => None,
        })
        .collect();
    assert_eq!(entered, [1, 0]);
    // The step costs the slide's cell and no more.
    let minutes: u32 = told
        .events
        .iter()
        .filter_map(|e| match e {
            Event::TimeAdvanced { minutes, .. } => Some(*minutes),
            _ => None,
        })
        .sum();
    assert_eq!(minutes, 2);
}

#[test]
fn a_kind_s_hook_refuses_a_use_in_its_state_and_only_of_its_own_thing() {
    let data = hooked();
    let mut world = in_row(&data, 1, 3, Facing::West);
    apply(&mut world, &data, pull("post")).expect("the first pull");
    let was = world.clone();
    let stuck = refused(Some("post"), "stuck", "hooked:text:stuck");
    assert_eq!(apply(&mut world, &data, pull("post")), Err(stuck.clone()));
    assert_eq!(world, was);
    // The view says what the command says, for each post by itself.
    let view = objects_view(&world, &data);
    let refusal = |id: &str| {
        let object = view.objects.iter().find(|o| o.object == id).expect("seen");
        object.verbs[0].refusal.clone()
    };
    assert_eq!(refusal("post"), Some(stuck));
    assert_eq!(refusal("other"), None);
    apply(&mut world, &data, pull("other")).expect("the other post is not stuck");
}

#[test]
fn a_thing_s_hook_refuses_the_step_into_its_cell() {
    let data = hooked();
    let mut world = in_row(&data, 1, 3, Facing::West);
    apply(&mut world, &data, pull("other")).expect("it falls");
    assert_eq!(
        apply(&mut world, &data, FORWARD),
        Err(refused(Some("other"), "guard", "hooked:text:guarded"))
    );
    // A thing taken away answers nothing, and neither does a broken one.
    let guarded = world.clone();
    let map = row(&data);
    let state = |world: &mut World, set: fn(&mut omnis_sim::objects::ObjectState)| {
        set(world
            .map_state(map)
            .objects
            .get_mut("other")
            .expect("its state"));
    };
    state(&mut world, |s| s.removed = true);
    apply(&mut world, &data, FORWARD).expect("nothing guards the cell");
    let mut world = guarded;
    state(&mut world, |s| s.broken = true);
    apply(&mut world, &data, FORWARD).expect("a broken thing guards nothing");
}

#[test]
fn a_kind_s_hook_on_entering_answers_for_each_thing_of_the_kind_in_its_own_cell() {
    // The guard moved from the one post to the kind: every fallen post bars its own cell.
    let mut data = hooked();
    let map = row(&data);
    let placed = data.maps.get_mut(&map).unwrap();
    let other = placed.objects.iter_mut().find(|p| p.id == "other").unwrap();
    let guard = other.hooks.remove(0);
    let kind = other.kind;
    data.objects.get_mut(&kind).unwrap().hooks.push(guard);
    let mut world = in_row(&data, 1, 3, Facing::West);
    // The post in the party's own cell falls: it bars its cell and not the next.
    apply(&mut world, &data, pull("post")).expect("it falls");
    apply(&mut world, &data, FORWARD).expect("the other post stands");
    assert_eq!(world.position.x, 2);
    apply(&mut world, &data, Command::Turn(Rotation::Left)).unwrap();
    apply(&mut world, &data, Command::Turn(Rotation::Left)).unwrap();
    assert_eq!(
        apply(&mut world, &data, FORWARD),
        Err(refused(Some("post"), "guard", "hooked:text:guarded"))
    );
}

#[test]
fn a_hook_refuses_a_door_from_either_side_by_hand_and_by_spell() {
    let data = hooked();
    let barred = refused(None, "barred", "hooked:text:barred");
    for (x, facing) in [(0, Facing::East), (1, Facing::West)] {
        let mut world = in_row(&data, 3, x, facing);
        press(&mut world, &data, 2);
        let was = world.clone();
        assert_eq!(apply(&mut world, &data, Command::Door), Err(barred.clone()));
        assert_eq!(
            apply(&mut world, &data, Command::Interact),
            Err(barred.clone())
        );
        let hand = spell(&world, HAND, (x, 0, facing));
        assert_eq!(apply(&mut world, &data, hand), Err(barred.clone()));
        assert_eq!(world, was);
        press(&mut world, &data, 1);
        let events = apply(&mut world, &data, Command::Door).expect("it opens");
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::Door { open: true, .. }))
        );
        // Shutting it is asked as opening it was.
        press(&mut world, &data, 2);
        assert_eq!(apply(&mut world, &data, Command::Door), Err(barred.clone()));
    }
}

#[test]
fn a_rewritten_landing_is_asked_of_those_who_hear_it() {
    // The slide carries the party to the first cell; a ward put there refuses the step.
    let mut data = hooked();
    let map = row(&data);
    let ward = data.maps[&map].hooks[&(Level(0), 2, 0)].clone();
    data.maps
        .get_mut(&map)
        .unwrap()
        .hooks
        .insert((Level(0), 0, 0), ward);
    let mut world = in_row(&data, 1, 2, Facing::West);
    apply(&mut world, &data, FORWARD).expect("the ward is down");
    assert_eq!(world.position.x, 0);
    let mut world = in_row(&data, 1, 2, Facing::West);
    press(&mut world, &data, 1);
    apply(&mut world, &data, Command::Turn(Rotation::Left)).expect("a turn");
    apply(&mut world, &data, Command::Turn(Rotation::Right)).expect("a turn");
    assert_eq!(
        apply(&mut world, &data, FORWARD),
        Err(refused(None, "ward", "hooked:text:warded"))
    );
    assert_eq!(world.position.x, 2);
}
