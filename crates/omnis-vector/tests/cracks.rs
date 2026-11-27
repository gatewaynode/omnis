//! A mark for damaged things (combat in feet step 12; the owner, 2026-11-26: cracks drawn on
//! the thing, more as it loses hit points, and hit points on the target rows): the cracks on
//! every look and on a shut door, each on the side that was struck (2026-11-27), the view drawn anew at each blow, and the
//! rows' words.

use crate::common;
use omnis_sim::api::SeenObject;
use omnis_sim::api::damage_degree;
use omnis_sim::omnis_core::{Facing, Level};
use omnis_sim::omnis_data::{Data, Look, Shape};
use omnis_sim::{Command, Event, Target};
use omnis_vector::cracks::PIECES;
use omnis_vector::geometry::{SegKind, Segment};
use omnis_vector::ground::Ground;
use omnis_vector::scene::Scene;
use omnis_vector::screen::ScreenId;
use omnis_vector::shapes::{Body, shapes};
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

fn thing(id: &str, shape: Shape, facing: Facing, scars: &[Facing]) -> SeenObject {
    SeenObject {
        object: id.into(),
        object_kind: "objects:object:crate".into(),
        x: 2,
        y: 2,
        pos: (1, -1),
        facing,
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
        damage: 9,
        scars: scars.to_vec(),
    }
}

fn drawn(object: &SeenObject) -> (Vec<Segment>, Vec<Segment>) {
    let ground = Ground::default();
    let (lines, _) = shapes(core::slice::from_ref(object), &[], &ground);
    lines.into_iter().partition(|s| s.kind == SegKind::Crack)
}

fn body(o: &SeenObject) -> Body {
    Body::of(o.x, o.y, o.pos, o.facing, &o.look, &Ground::default())
}

/// How far a point of the plan lies out from the body's centre toward a side of the world.
fn out(body: &Body, side: Facing, p: [f32; 3]) -> f32 {
    let (east, south) = (p[0] - body.centre.0, p[2] - body.centre.1);
    match side {
        Facing::North => -south,
        Facing::East => east,
        Facing::South => south,
        Facing::West => -east,
    }
}

/// On every look, however it is turned, a scar on a side of the world is one crack on that
/// side of the thing and nowhere else: out from its centre that way, inside the thing, running
/// down. The thing itself is drawn as when whole. A thing with damage and no scars (a save
/// from before they were kept) has no crack.
#[test]
fn a_scar_is_a_crack_on_that_side_of_the_thing_however_it_is_turned() {
    for shape in SHAPES {
        for facing in Facing::ALL {
            let (none, whole) = drawn(&thing("it", shape, facing, &[]));
            assert!(none.is_empty(), "{shape:?}: no scars, no crack");
            assert!(whole.iter().all(|s| s.kind == SegKind::Object));
            let points = whole.iter().flat_map(|s| [s.a, s.b]);
            let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in points {
                for i in 0..3 {
                    low[i] = low[i].min(p[i]);
                    high[i] = high[i].max(p[i]);
                }
            }
            for side in Facing::ALL {
                let object = thing("it", shape, facing, &[side]);
                let body = body(&object);
                let (cracks, rest) = drawn(&object);
                assert_eq!(rest, whole, "{shape:?}: the thing itself is unchanged");
                assert_eq!(cracks.len(), PIECES, "{shape:?} {facing:?} {side:?}");
                // The thing is 6 wide and 4 deep: which is its reach toward the side.
                let turned = matches!(facing, Facing::East | Facing::West);
                let east_west = matches!(side, Facing::East | Facing::West);
                let reach = if turned == east_west {
                    body.half_depth
                } else {
                    body.half_width
                };
                for s in &cracks {
                    assert!(s.role.is_none(), "the thing's own colour");
                    assert!(s.a != s.b, "a piece has length");
                    for p in [s.a, s.b] {
                        for i in 0..3 {
                            let inside = (low[i] - 1e-4..=high[i] + 1e-4).contains(&p[i]);
                            assert!(inside, "{shape:?}: {p:?} is outside {low:?}..{high:?}");
                        }
                        let far = out(&body, side, p);
                        assert!(far > reach * 0.4, "{shape:?} {facing:?} {side:?}: {far}");
                        if matches!(shape, Shape::Box | Shape::Post | Shape::Slab) {
                            assert!((far - reach).abs() < 1e-5, "on the side itself");
                        }
                    }
                }
                for pair in cracks.windows(2) {
                    assert_eq!(pair[0].b, pair[1].a, "{shape:?}: one line");
                }
                assert!(cracks[0].a[1] > cracks[PIECES - 1].b[1], "it runs down");
                assert_eq!(drawn(&object).0, cracks, "the same again");
            }
        }
    }
}

/// An arch's front and back are an opening: a crack there lies on a leg, not across the gap.
#[test]
fn an_arch_struck_through_its_opening_is_cracked_on_a_leg() {
    let mut legs = [false; 2];
    for n in 0..40 {
        let name = format!("arch {n}");
        let object = thing(&name, Shape::Arch, Facing::North, &[Facing::North]);
        let body = body(&object);
        let (cracks, _) = drawn(&object);
        let points = cracks.iter().flat_map(|s| [s.a, s.b]);
        let across: Vec<f32> = points
            .map(|p| out(&body, Facing::East, p) / body.half_width)
            .collect();
        let right = across[0] > 0.0;
        legs[usize::from(right)] = true;
        for u in across {
            assert!((0.5..=1.0).contains(&u.abs()), "on a leg: {u}");
            assert_eq!(u > 0.0, right, "one leg");
        }
    }
    assert_eq!(legs, [true; 2], "either leg, by the thing");
}

/// Each crack stays where it was struck: a worse degree keeps the cracks the thing had and
/// adds one on the side of the new blow, and another thing cracks its own way.
#[test]
fn a_worse_degree_keeps_its_cracks_and_adds_one_where_it_was_struck() {
    use Facing::{North, West};
    let object = |scars: &[Facing]| thing("it", Shape::Box, Facing::North, scars);
    let body = body(&object(&[]));
    let (one, _) = drawn(&object(&[West]));
    let (two, _) = drawn(&object(&[West, West]));
    let (three, _) = drawn(&object(&[West, West, North]));
    assert_eq!(
        (one.len(), two.len(), three.len()),
        (PIECES, 2 * PIECES, 3 * PIECES)
    );
    assert_eq!(two[..PIECES], one[..]);
    assert_eq!(three[..2 * PIECES], two[..]);
    assert_ne!(
        two[..PIECES],
        two[PIECES..],
        "two cracks on a side are two lines"
    );
    let on = |side: Facing, reach: f32, s: &Segment| {
        [s.a, s.b]
            .iter()
            .all(|p| (out(&body, side, *p) - reach).abs() < 1e-5)
    };
    assert!(
        three[..2 * PIECES]
            .iter()
            .all(|s| on(West, body.half_width, s))
    );
    assert!(
        three[2 * PIECES..]
            .iter()
            .all(|s| on(North, body.half_depth, s))
    );
    // No more than the degrees there are.
    let (many, _) = drawn(&object(&[West; 5]));
    assert_eq!(many.len(), 3 * PIECES);
    let (other, _) = drawn(&thing("another", Shape::Box, Facing::North, &[West]));
    assert_ne!(other, one, "another thing cracks its own way");
}

/// A broken thing is the wreck, with no cracks.
#[test]
fn a_wreck_has_no_cracks() {
    let broken = SeenObject {
        broken: true,
        ..thing("it", Shape::Box, Facing::North, &[Facing::West])
    };
    assert!(drawn(&broken).0.is_empty());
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

/// The yard's crate at (1, 1), struck from the east: cracked at once on its east side, by its
/// degree. Struck then from the south to a worse degree: the new crack is on its south side and
/// those it had stand. Broken, the wreck has none.
#[test]
fn the_yard_s_crate_cracks_on_the_side_it_is_struck_from() {
    let data = common::objects_data();
    let mut world = crate::loot::yard(&data, 2, 1, Facing::West);
    let yard = common::map(&data, "objects:map:yard");
    let crate_1 = Target::Object {
        object: "crate_1".into(),
    };
    let of = |w: &SimWorld| {
        let (objects, _) = w.objects_on(&data, yard, Level::GROUND);
        let one = objects.into_iter().find(|o| o.object == "crate_1");
        one.expect("the crate")
    };
    let cracks = |w: &SimWorld| -> Vec<Segment> {
        let scene = Scene::build(&data, yard, Level::GROUND, w);
        let near = |p: [f32; 3]| (1.0..=2.0).contains(&p[0]) && (1.0..=2.0).contains(&p[2]);
        let all = scene.own.iter().filter(|s| s.kind == SegKind::Crack);
        all.filter(|s| near(s.a) && near(s.b)).copied().collect()
    };
    let on = |seen: &SeenObject, side: Facing, crack: &[Segment]| {
        let body = body(seen);
        let out_there = |s: &Segment| out(&body, side, s.a) > 0.0 && out(&body, side, s.b) > 0.0;
        !crack.is_empty() && crack.iter().all(out_there)
    };
    assert!(cracks(&world).is_empty(), "whole");
    strike(&mut world, &data, &crate_1, damaged);
    let seen = of(&world);
    let degree = usize::from(damage_degree(seen.damage, seen.durability.unwrap().1));
    assert!((1..3).contains(&degree) && !seen.broken, "{seen:?}");
    assert_eq!(seen.scars, vec![Facing::East; degree]);
    let first = cracks(&world);
    assert_eq!(first.len(), degree * PIECES);
    assert!(on(&seen, Facing::East, &first), "on its east side");
    // Round to its south side.
    common::place(&mut world, yard, 1, 2, Facing::North);
    let worse = loop {
        strike(&mut world, &data, &crate_1, damaged);
        let now = of(&world);
        assert!(!now.broken, "broken before a worse degree: {now:?}");
        if now.scars.len() > degree {
            break now;
        }
    };
    assert_eq!(worse.scars[..degree], seen.scars[..]);
    assert!(worse.scars[degree..].iter().all(|s| *s == Facing::South));
    let both = cracks(&world);
    assert_eq!(both.len(), worse.scars.len() * PIECES);
    assert_eq!(both[..first.len()], first[..], "those it had stand");
    assert!(
        on(&worse, Facing::South, &both[first.len()..]),
        "the new one"
    );
    strike(&mut world, &data, &crate_1, |e| {
        e.iter().any(|e| matches!(e, Event::ObjectBroken { .. }))
    });
    assert!(cracks(&world).is_empty(), "the wreck");
}

/// The torch's door, struck: its shut leaf is cracked by its degree on the side it was struck
/// from, and its frame and cross are as they were; the other doors are clean.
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
    let degree = usize::from(damage_degree(lost, whole));
    assert!(degree > 0);
    assert_eq!(here(&world), degree * PIECES);
    // Struck from the north tile: its cracks stand on the north side of the leaf only.
    let north = |w: &SimWorld| cracks_near(w, &data, (6.0, 7.0), (3.9, 3.9999));
    assert_eq!(
        north(&world),
        degree * PIECES,
        "on the side it was struck from"
    );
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
