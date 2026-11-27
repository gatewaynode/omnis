//! A mark for damaged things (combat in feet step 12; the owner, 2026-11-26: cracks drawn on
//! the thing, more as it loses hit points, and hit points on the target rows): the degrees,
//! the cracks on every look and on a shut door, the view drawn anew at each blow, and the
//! rows' words.

use crate::common;
use omnis_sim::api::SeenObject;
use omnis_sim::omnis_core::{Facing, Level};
use omnis_sim::omnis_data::{Data, Look, Shape};
use omnis_sim::{Command, Event, Target};
use omnis_vector::cracks::{PIECES, stage};
use omnis_vector::geometry::{SegKind, Segment};
use omnis_vector::ground::Ground;
use omnis_vector::scene::Scene;
use omnis_vector::screen::ScreenId;
use omnis_vector::shapes::shapes;
use omnis_vector::shell::session::reshapes;
use omnis_vector::sim::SimWorld;
use omnis_vector::targeting::{self, Aim};

const SHAPES: [Shape; 7] = [
    Shape::Box,
    Shape::Post,
    Shape::Slab,
    Shape::Arch,
    Shape::Sign,
    Shape::Heap,
    Shape::Figure,
];
const TORCH: Target = Target::Door {
    x: 6,
    y: 3,
    facing: Facing::South,
};

/// Whole, any loss, at or below half, at or below a quarter.
#[test]
fn the_degrees_are_any_loss_half_and_a_quarter() {
    let of_18: Vec<u8> = (0..=18).map(|lost| stage(lost, 18)).collect();
    let expected = [0, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3];
    assert_eq!(of_18, expected, "by hit points lost of 18");
    assert_eq!(stage(0, 1), 0);
    assert_eq!(stage(1, 1), 3);
    assert_eq!(stage(5, 0), 0, "nothing whole to lose");
    assert_eq!(stage(u16::MAX, u16::MAX), 3);
    assert_eq!(stage(1, u16::MAX), 1);
    assert_eq!(stage(40, 18), 3, "more lost than it had");
}

fn thing(id: &str, shape: Shape, lost: u16) -> SeenObject {
    SeenObject {
        object: id.into(),
        object_kind: "objects:object:crate".into(),
        x: 2,
        y: 2,
        pos: (1, -1),
        facing: Facing::East,
        state: String::new(),
        look: Look {
            shape,
            width: 6,
            depth: 4,
            height: 6,
        },
        blocks: true,
        broken: false,
        durability: Some((15, 18)),
        damage: lost,
        scars: Vec::new(),
    }
}

fn drawn(object: &SeenObject) -> (Vec<Segment>, Vec<Segment>) {
    let ground = Ground::default();
    let (lines, _) = shapes(core::slice::from_ref(object), &[], &ground);
    lines.into_iter().partition(|s| s.kind == SegKind::Crack)
}

/// On every look, a damaged thing is drawn whole with a crack for each degree, each inside
/// the thing; the cracks are its own, the same every time, and a worse degree keeps the ones
/// it had.
#[test]
fn a_damaged_thing_is_drawn_whole_with_a_crack_for_each_degree() {
    for shape in SHAPES {
        let (none, whole) = drawn(&thing("it", shape, 0));
        assert!(none.is_empty(), "{shape:?}: a whole thing has no crack");
        assert!(whole.iter().all(|s| s.kind == SegKind::Object));
        let points = whole.iter().flat_map(|s| [s.a, s.b]);
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in points {
            for i in 0..3 {
                low[i] = low[i].min(p[i]);
                high[i] = high[i].max(p[i]);
            }
        }
        let mut before: Vec<Segment> = Vec::new();
        for (lost, degree) in [(1, 1), (9, 2), (14, 3)] {
            let (cracks, body) = drawn(&thing("it", shape, lost));
            assert_eq!(body, whole, "{shape:?}: the thing itself is unchanged");
            assert_eq!(cracks.len(), degree * PIECES, "{shape:?} at {lost} lost");
            for s in &cracks {
                assert!(s.role.is_none(), "the thing's own colour");
                assert!(s.a != s.b, "a piece has length");
                for p in [s.a, s.b] {
                    for i in 0..3 {
                        let inside = (low[i] - 1e-4..=high[i] + 1e-4).contains(&p[i]);
                        assert!(inside, "{shape:?}: {p:?} is outside {low:?}..{high:?}");
                    }
                }
            }
            // Each crack is one line: a piece starts where the last ended, going down.
            for crack in cracks.chunks(PIECES) {
                for pair in crack.windows(2) {
                    assert_eq!(pair[0].b, pair[1].a, "{shape:?}");
                }
                assert!(crack[0].a[1] > crack[PIECES - 1].b[1], "it runs down");
            }
            assert_eq!(cracks[..before.len()], before[..], "{shape:?}: kept");
            assert_eq!(drawn(&thing("it", shape, lost)).0, cracks, "the same again");
            before = cracks;
        }
        let (other, _) = drawn(&thing("another", shape, 14));
        assert_ne!(other, before, "{shape:?}: another thing cracks its own way");
    }
}

/// A broken thing is the wreck, with no cracks; a thing that cannot be damaged has none.
#[test]
fn a_wreck_and_a_thing_with_no_durability_have_no_cracks() {
    let broken = SeenObject {
        broken: true,
        ..thing("it", Shape::Box, 18)
    };
    assert!(drawn(&broken).0.is_empty());
    let never = SeenObject {
        durability: None,
        ..thing("it", Shape::Box, 5)
    };
    assert!(drawn(&never).0.is_empty());
}

/// The cracks of the scene near a point of the plan.
fn cracks_near(world: &SimWorld, data: &Data, x: (f32, f32), z: (f32, f32)) -> usize {
    let yard = common::map(data, "objects:map:yard");
    let scene = Scene::build(data, yard, Level::GROUND, world);
    let near = |p: [f32; 3]| (x.0..=x.1).contains(&p[0]) && (z.0..=z.1).contains(&p[2]);
    let cracks = scene.own.iter().filter(|s| s.kind == SegKind::Crack);
    cracks.filter(|s| near(s.a) && near(s.b)).count()
}

/// Strike until `done` says so; every blow that damages asks for the view to be drawn anew.
fn strike(world: &mut SimWorld, data: &Data, target: &Target, done: impl Fn(&[Event]) -> bool) {
    let member = common::views(world, data).party.members[0].member;
    let command = Command::Attack {
        member,
        target: target.clone(),
    };
    for _ in 0..200 {
        let events = world.apply(data, command.clone()).expect("a blow");
        let harm =
            |e: &&Event| matches!(e, Event::ObjectDamaged { .. } | Event::DoorDamaged { .. });
        for e in events.iter().filter(harm) {
            assert!(reshapes(e), "the view is drawn anew: {e:?}");
        }
        if done(&events) {
            return;
        }
    }
    panic!("never done");
}

fn damaged(events: &[Event]) -> bool {
    // A miss is told by the same event with nothing lost.
    let harm = |e: &Event| match e {
        Event::ObjectDamaged { amount, .. } | Event::DoorDamaged { amount, .. } => *amount > 0,
        _ => false,
    };
    events.iter().any(harm)
}

/// The yard's crate, struck: cracked at once, by its degree; broken, the wreck has none.
#[test]
fn the_yard_s_crate_cracks_when_struck_and_the_wreck_does_not() {
    let data = common::objects_data();
    let mut world = crate::loot::yard(&data, 2, 1, Facing::West);
    let yard = common::map(&data, "objects:map:yard");
    let crate_1 = Target::Object {
        object: "crate_1".into(),
    };
    let at = |w: &SimWorld| cracks_near(w, &data, (1.0, 2.0), (1.0, 2.0));
    let of = |w: &SimWorld| {
        let (objects, _) = w.objects_on(&data, yard, Level::GROUND);
        let one = objects.into_iter().find(|o| o.object == "crate_1");
        one.expect("the crate")
    };
    assert_eq!(at(&world), 0, "whole");
    strike(&mut world, &data, &crate_1, damaged);
    let seen = of(&world);
    let degree = stage(seen.damage, seen.durability.unwrap().1);
    assert!(degree > 0 && !seen.broken, "{seen:?}");
    assert_eq!(at(&world), usize::from(degree) * PIECES);
    strike(&mut world, &data, &crate_1, |e| {
        e.iter().any(|e| matches!(e, Event::ObjectBroken { .. }))
    });
    assert_eq!(at(&world), 0, "the wreck");
}

/// The torch's door, struck: its shut leaf is cracked by its degree, and its frame and cross
/// are as they were; the other doors are clean.
#[test]
fn a_shut_door_cracks_when_struck() {
    let data = common::objects_data();
    let mut world = crate::loot::yard(&data, 6, 3, Facing::South);
    let yard = common::map(&data, "objects:map:yard");
    let frame = |w: &SimWorld| {
        let scene = Scene::build(&data, yard, Level::GROUND, w);
        let near = |p: [f32; 3]| (p[2] - 4.0).abs() < 0.3 && (6.0..=7.0).contains(&p[0]);
        let doors = scene.own.iter().filter(|s| s.kind == SegKind::Door);
        doors.filter(|s| near(s.a) && near(s.b)).count()
    };
    let here = |w: &SimWorld| cracks_near(w, &data, (6.0, 7.0), (3.9, 4.1));
    let anywhere = |w: &SimWorld| cracks_near(w, &data, (-1.0, 99.0), (-1.0, 99.0));
    assert_eq!((frame(&world), anywhere(&world)), (5, 0), "whole");
    strike(&mut world, &data, &TORCH, damaged);
    let lost = world.door_damage(yard, Level::GROUND, 6, 3, Facing::South);
    let whole = data.maps[&yard].def.door_make.numbers().unwrap().1;
    let degree = usize::from(stage(lost, whole));
    assert!(degree > 0);
    assert_eq!(here(&world), degree * PIECES);
    assert_eq!(anywhere(&world), degree * PIECES, "only this door");
    assert_eq!(frame(&world), 5, "the frame and its cross stand");
}

/// The Attack and Repair lists say a damaged thing's hit points, left of whole; a whole
/// thing's row is as it was.
#[test]
fn a_damaged_thing_s_row_says_its_hit_points() {
    assert_eq!(
        targeting::hit_points_note(Some((12, 18))).as_deref(),
        Some("12/18 HP")
    );
    assert_eq!(
        targeting::hit_points_note(Some((0, 18))).as_deref(),
        Some("0/18 HP")
    );
    assert_eq!(targeting::hit_points_note(Some((18, 18))), None, "whole");
    assert_eq!(targeting::hit_points_note(None), None);
    let data = common::objects_data();
    let mut world = crate::loot::yard(&data, 2, 1, Facing::West);
    let crate_1 = Target::Object {
        object: "crate_1".into(),
    };
    let notes = |world: &SimWorld, aim: fn(omnis_sim::omnis_core::CharacterId) -> Aim| {
        let views = common::views(world, &data);
        let context = common::ctx(&data, world, &views);
        let game = context.game.unwrap();
        let aim = aim(views.party.members[0].member);
        let step = targeting::content(&data, game, &aim, ScreenId::Actions);
        let rows = step.panels[0].rows.iter();
        let row = rows.filter(|r| r.spans.first().is_some_and(|s| s.text.starts_with("Crate")));
        let said: Vec<String> = row
            .map(|r| {
                r.after
                    .iter()
                    .map(|s| s.text.clone())
                    .collect::<Vec<_>>()
                    .join("|")
            })
            .collect();
        said
    };
    // Whole: how far it lies and nothing more.
    let plain = notes(&world, Aim::attack);
    assert_eq!(plain.len(), 1);
    assert!(!plain[0].contains("HP"), "{plain:?}");
    let plain = plain[0].clone();
    strike(&mut world, &data, &crate_1, damaged);
    let rows = world.targets(&data, common::id(&world, 0), &omnis_sim::Chosen::Attack);
    let row = rows
        .iter()
        .find(|r| r.target == crate_1)
        .expect("the crate");
    let (left, whole) = row.hit_points.expect("durable");
    assert!(left < whole);
    let said = format!("{plain}  {left}/{whole} HP");
    assert_eq!(notes(&world, Aim::attack), std::slice::from_ref(&said));
    let repair = notes(&world, Aim::repair);
    assert_eq!(repair.len(), 1);
    assert!(
        repair[0].starts_with(&format!("{said}  ")),
        "before what the work takes: {repair:?}"
    );
}
