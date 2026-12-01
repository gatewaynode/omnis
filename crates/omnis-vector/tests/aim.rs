//! Pointing at things in reach (owner, 2026-11-27; `tasks/plans/standard-controls.md` step 4):
//! in the yard the pointer on the crate, the chest, the door or the rats beside the party is on
//! that thing, the drawn pointer says so, and a left click or Interact does to it what its row of
//! the Actions list would. Things out of reach are not pointed at. Piles are `loot.rs` and
//! `pile_reach.rs`; the geometry's order is `omnis_vector::aim`'s own tests.

use crate::common::app::{click, tap, top};
use crate::loot::{hover, yard_app};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use omnis_sim::Mode;
use omnis_sim::omnis_core::Facing;
use omnis_vector::aim::{self, Aim, Eye};
use omnis_vector::cursor::Shape;
use omnis_vector::ground::{Ground, eye};
use omnis_vector::screen::ScreenId;
use omnis_vector::shapes::Body;
use omnis_vector::shell::aim::Aimed;
use omnis_vector::shell::cursor::Pointer;
use omnis_vector::shell::movement::Intent;
use omnis_vector::shell::session::Session;

pub(crate) const SIZE: (f32, f32) = (1600.0, 900.0);
const SKY: (f32, f32) = (800.0, 30.0);

/// The yard in a 1600 by 900 window, the party at `(x, y)` facing `facing`.
pub(crate) fn yard(x: u16, y: u16, facing: Facing) -> App {
    let mut app = yard_app(x, y, facing);
    app.world_mut().spawn((
        Window {
            resolution: bevy::window::WindowResolution::new(1600, 900),
            ..default()
        },
        PrimaryWindow,
    ));
    app.update();
    app
}

pub(crate) fn view(app: &App) -> (Eye, Ground) {
    let s = app.world().resource::<Session>();
    let pos = s.world.exploring_at(&s.data).expect("exploring");
    let ground = Ground::from_map(s.data.maps.get(&pos.map).unwrap(), pos.level);
    let view = Eye {
        at: [s.pose.x, eye(&ground, s.pose), s.pose.z],
        yaw: s.pose.yaw,
        pitch: 0.0,
        fov: 0.96,
    };
    (view, ground)
}

/// The middle of a body on the screen.
pub(crate) fn middle(app: &App, body: &Body) -> (f32, f32) {
    let (view, _) = view(app);
    let [l, t, r, b] = aim::rect(&view, SIZE, body).expect("ahead of the eye");
    ((l + r) / 2.0, (t + b) / 2.0)
}

/// Where the object `id` is drawn.
pub(crate) fn object(app: &App, id: &str) -> Body {
    let s = app.world().resource::<Session>();
    let pos = s.world.exploring_at(&s.data).expect("exploring");
    let (_, ground) = view(app);
    let (objects, _) = s.world.objects_on(&s.data, pos.map, pos.level);
    let o = objects.iter().find(|o| o.object == id).expect("the object");
    Body::of(o.x, o.y, o.pos, o.facing, &o.look, &ground)
}

/// Where the faced door's opening is.
fn door(app: &App) -> Body {
    let s = app.world().resource::<Session>();
    let pos = s.world.exploring_at(&s.data).expect("exploring");
    let (_, ground) = view(app);
    let map = s.data.maps.get(&pos.map).unwrap();
    aim::door_body(map, &ground, pos.level, (pos.x, pos.y), pos.facing).expect("a cell")
}

fn aimed(app: &App) -> Option<Aim> {
    app.world().resource::<Aimed>().0.clone()
}

fn shape(app: &App) -> Shape {
    app.world().resource::<Pointer>().shape
}

fn looking(app: &App) -> bool {
    app.world().resource::<Intent>().looking
}

fn accepted(app: &App) -> usize {
    app.world().resource::<Session>().binder.log.len()
}

fn faced_door_open(app: &App) -> bool {
    let s = app.world().resource::<Session>();
    s.world.faced_door(&s.data).expect("a door ahead")
}

fn crate_1() -> Aim {
    Aim::Object {
        object: "crate_1".to_owned(),
        at: (1, 1),
    }
}

#[test]
fn the_crate_ahead_is_pointed_at_and_a_click_examines_it() {
    let mut app = yard(2, 1, Facing::West);
    let spot = middle(&app, &object(&app, "crate_1"));

    hover(&mut app, SKY);
    assert_eq!(aimed(&app), None);
    assert_eq!(shape(&app), Shape::Plain);

    hover(&mut app, spot);
    assert_eq!(aimed(&app), Some(crate_1()));
    assert_eq!(shape(&app), Shape::Indicator);

    // The click is the crate's: its one use is done, no list opens and the look is not taken.
    let before = accepted(&app);
    click(&mut app, spot);
    assert_eq!(accepted(&app), before + 1, "Examine was sent");
    assert_eq!(app.world().resource::<Session>().binder.refusals, 0);
    assert_eq!(top(&app), None);
    assert!(!looking(&app), "the click was the crate's");
}

#[test]
fn a_thing_out_of_reach_is_not_pointed_at_and_the_click_is_the_view_s() {
    // Two cells from the crate, looking at it: drawn, and not in reach.
    let mut app = yard(3, 1, Facing::West);
    let spot = middle(&app, &object(&app, "crate_1"));
    hover(&mut app, spot);
    assert_eq!(aimed(&app), None);
    assert_eq!(shape(&app), Shape::Plain);
    let before = accepted(&app);
    click(&mut app, spot);
    assert_eq!(accepted(&app), before);
    assert!(looking(&app), "a click on nothing takes the mouse look");
}

#[test]
fn a_thing_that_offers_nothing_is_not_pointed_at() {
    use omnis_vector::screen::actions::{offers, pointable};
    let mut app = yard(2, 1, Facing::West);
    let spot = middle(&app, &object(&app, "crate_1"));
    hover(&mut app, spot);
    assert_eq!(aimed(&app), Some(crate_1()));
    // The engine's list as it would be for a thing with no use left and nothing inside (the
    // session's own is read afresh every frame, so a copy is asked).
    let s = app.world().resource::<Session>();
    let pos = s.world.exploring_at(&s.data).expect("exploring");
    let seen = || s.world.objects_on(&s.data, pos.map, pos.level).0;
    let ids = |list: Vec<_>| -> Vec<String> {
        list.into_iter()
            .map(|o: omnis_sim::api::SeenObject| o.object)
            .collect()
    };
    assert!(seen().len() > 1, "more is drawn than is in reach");
    let mut view = s.views.objects.clone();
    assert_eq!(ids(pointable(&view, seen())), ["crate_1"]);
    let listed = (view.objects.iter_mut())
        .find(|o| o.object == "crate_1")
        .expect("in reach");
    assert!(offers(listed), "a use");
    listed.verbs.clear();
    assert!(!offers(listed), "no use and no contents");
    assert!(ids(pointable(&view, seen())).is_empty());
}

#[test]
fn interact_acts_on_the_thing_the_pointer_is_on() {
    let mut app = yard(2, 1, Facing::West);
    let spot = middle(&app, &object(&app, "crate_1"));
    hover(&mut app, spot);
    let before = accepted(&app);
    tap(&mut app, KeyCode::KeyR);
    app.update();
    assert_eq!(accepted(&app), before + 1, "Examine was sent");
    assert_eq!(top(&app), None);
}

#[test]
fn with_the_look_on_the_middle_of_the_view_points() {
    let mut app = yard(2, 1, Facing::West);
    // The look is taken from the sky; the system's pointer stays there.
    click(&mut app, SKY);
    app.update();
    assert!(looking(&app));
    assert_eq!(aimed(&app), Some(crate_1()), "the crate fills the middle");
    assert_eq!(shape(&app), Shape::Indicator);

    // Interact uses it, and so does a click, which does not give the look away.
    let before = accepted(&app);
    tap(&mut app, KeyCode::KeyR);
    app.update();
    assert_eq!(accepted(&app), before + 1);
    // The use let a member spot the hidden lever, and the pointer went to it (`attend.rs`):
    // left alone it is back at the middle of the view within its time.
    for _ in 0..280 {
        app.update();
    }
    assert_eq!(aimed(&app), Some(crate_1()));
    click(&mut app, SKY);
    assert_eq!(accepted(&app), before + 2);
    assert!(looking(&app), "the click was the crate's");
}

#[test]
fn the_faced_door_is_pointed_at_and_a_click_or_interact_opens_and_shuts_it() {
    let mut app = yard(6, 4, Facing::North);
    assert!(!faced_door_open(&app));
    let spot = middle(&app, &door(&app));
    hover(&mut app, spot);
    assert_eq!(aimed(&app), Some(Aim::Door));
    assert_eq!(shape(&app), Shape::Indicator);

    click(&mut app, spot);
    assert!(faced_door_open(&app), "the click opened it");
    assert!(!looking(&app));
    hover(&mut app, spot);
    assert_eq!(aimed(&app), Some(Aim::Door), "an open door can be shut");
    tap(&mut app, KeyCode::KeyR);
    app.update();
    assert!(!faced_door_open(&app), "Interact shut it");

    // Beside the opening, on the wall: nothing.
    let [l, _, r, _] = {
        let (view, _) = view(&app);
        aim::rect(&view, SIZE, &door(&app)).unwrap()
    };
    assert!(l > 60.0 && r < SIZE.0 - 60.0, "the wall shows: {l} {r}");
    for x in [l - 40.0, r + 40.0] {
        hover(&mut app, (x, SIZE.1 / 2.0));
        assert_eq!(aimed(&app), None, "the wall at {x}");
        assert_eq!(shape(&app), Shape::Plain);
    }
    hover(&mut app, (l + 10.0, SIZE.1 / 2.0));
    assert_eq!(aimed(&app), Some(Aim::Door), "just inside the opening");
}

#[test]
fn a_group_beside_the_party_is_pointed_at_and_a_click_approaches_it() {
    let mut app = yard(4, 1, Facing::East);
    let rats = {
        let s = app.world().resource::<Session>();
        let (_, ground) = view(&app);
        let b = &s.views.objects.beings[0];
        assert_eq!(b.being, "rat");
        Body::of(b.x, b.y, b.pos, b.facing, &b.look, &ground)
    };
    let spot = middle(&app, &rats);
    hover(&mut app, spot);
    assert_eq!(
        aimed(&app),
        Some(Aim::Group {
            being: "rat".to_owned(),
            at: (5, 1)
        })
    );
    assert_eq!(shape(&app), Shape::Indicator);
    click(&mut app, spot);
    assert!(
        matches!(
            app.world().resource::<Session>().world.mode,
            Mode::Encounter(_)
        ),
        "the encounter began"
    );
    assert!(!looking(&app));
}

#[test]
fn a_thing_with_several_uses_opens_the_verbs() {
    // The shut chest has two ways to be opened: the click asks which.
    let mut app = yard(5, 4, Facing::North);
    let spot = middle(&app, &object(&app, "chest_1"));
    hover(&mut app, spot);
    assert_eq!(
        aimed(&app),
        Some(Aim::Object {
            object: "chest_1".to_owned(),
            at: (5, 3)
        })
    );
    let before = accepted(&app);
    click(&mut app, spot);
    assert_eq!(top(&app), Some(ScreenId::Verbs));
    assert_eq!(accepted(&app), before, "nothing was sent unasked");
    // A screen is up: nothing in the view is pointed at.
    hover(&mut app, spot);
    assert_eq!(aimed(&app), None);
}

/// The rats' view, from beside them.
fn rats(app: &App) -> omnis_sim::api::BeingView {
    app.world().resource::<Session>().views.objects.beings[0].clone()
}

#[test]
fn the_nearer_of_two_things_under_the_pointer_is_the_one() {
    let app = yard(4, 1, Facing::East);
    let (view, ground) = view(&app);
    let far = rats(&app);
    // A second group in the party's own cell, in front of the first.
    let near = omnis_sim::api::BeingView {
        being: "near".to_owned(),
        x: 4,
        pos: (3, 0),
        ..far.clone()
    };
    let body = Body::of(far.x, far.y, far.pos, far.facing, &far.look, &ground);
    let spot = middle(&app, &body);
    let on = |beings: &[omnis_sim::api::BeingView], purpose| {
        let reach = aim::Reach {
            beings,
            ..aim::Reach::default()
        };
        aim::thing_under(spot, SIZE, &view, &reach, &ground, purpose)
    };
    let name = |aim: Option<Aim>| match aim {
        Some(Aim::Group { being, .. }) => being,
        other => panic!("{other:?}"),
    };
    // Whichever way round they are listed.
    assert_eq!(
        name(on(&[far.clone(), near.clone()], aim::Purpose::Act)),
        "near"
    );
    assert_eq!(
        name(on(&[near.clone(), far.clone()], aim::Purpose::Act)),
        "near"
    );
    assert_eq!(
        name(on(std::slice::from_ref(&far), aim::Purpose::Act)),
        "rat"
    );
    // Picking a subject for a chosen action is not built: it finds nothing.
    assert_eq!(on(&[far, near], aim::Purpose::Select), None);
    assert!(aim::Reach::default().is_empty());
}

#[test]
fn the_door_is_behind_what_stands_before_it_and_what_lies_through_it() {
    let app = yard(6, 4, Facing::North);
    let (view, ground) = view(&app);
    let opening = door(&app);
    let spot = middle(&app, &opening);
    // A group seen through the doorway, standing just beyond it, to the east.
    let before = omnis_sim::api::BeingView {
        being: "before".to_owned(),
        x: 6,
        y: 3,
        pos: (3, 2),
        facing: Facing::South,
        ..yard_rats()
    };
    let figure = Body::of(6, 3, (3, 2), Facing::South, &before.look, &ground);
    let on_figure = middle(&app, &figure);
    assert!(
        aim::on_body(on_figure, SIZE, &view, &opening, 0.0),
        "the figure is seen through the doorway"
    );
    // A pile through the doorway, on the cell beyond.
    let s = app.world().resource::<Session>();
    let pos = s.world.exploring_at(&s.data).unwrap();
    let (_, piles) = s.world.objects_on(&s.data, pos.map, pos.level);
    let beyond = omnis_sim::api::PileView {
        x: 6,
        y: 3,
        ..piles[0].clone()
    };
    let floor = aim::floor(&view, SIZE, &ground, 6, 3).expect("the cell beyond is ahead");
    // A point of that floor toward its far left corner, clear of the figure.
    let weigh = |w: [f32; 4]| {
        (
            (0..4).map(|i| floor[i].0 * w[i]).sum::<f32>(),
            (0..4).map(|i| floor[i].1 * w[i]).sum::<f32>(),
        )
    };
    let on_floor = weigh([0.6, 0.15, 0.1, 0.15]);
    assert!(!aim::on_body(on_floor, SIZE, &view, &figure, 0.0));
    assert!(
        aim::on_body(on_floor, SIZE, &view, &opening, 0.0),
        "seen through the doorway"
    );
    let piles = [beyond];
    let beings = [before];
    let reach = aim::Reach {
        piles: &piles,
        beings: &beings,
        door: Some(opening),
        ..aim::Reach::default()
    };
    let on = |p| aim::thing_under(p, SIZE, &view, &reach, &ground, aim::Purpose::Act);
    assert!(
        matches!(on(on_figure), Some(Aim::Group { .. })),
        "{:?}",
        on(on_figure)
    );
    assert_eq!(on(on_floor), Some(Aim::Pile((6, 3))));
    // The door alone, at the same points.
    let alone = aim::Reach {
        door: Some(opening),
        ..aim::Reach::default()
    };
    assert!(!alone.is_empty());
    for p in [spot, on_figure, on_floor] {
        assert_eq!(
            aim::thing_under(p, SIZE, &view, &alone, &ground, aim::Purpose::Act),
            Some(Aim::Door)
        );
    }
    assert_eq!(Aim::Door.cell(), None);
    assert_eq!(Aim::Pile((6, 3)).cell(), Some((6, 3)));
}

/// The rats as the engine shows them from beside them.
fn yard_rats() -> omnis_sim::api::BeingView {
    rats(&yard(4, 1, Facing::East))
}

#[test]
fn what_a_click_does_is_the_thing_s_own_action() {
    use omnis_sim::{Command, ItemPlace};
    use omnis_vector::screen::actions::{Does, act_on};
    let mut app = yard(5, 4, Facing::North);
    let chest = Aim::Object {
        object: "chest_1".to_owned(),
        at: (5, 3),
    };
    let does = |app: &App, aim: &Aim| act_on(aim, &app.world().resource::<Session>().views.objects);
    assert_eq!(
        does(&app, &chest),
        Some(Does::Choose),
        "two ways to open it"
    );
    assert_eq!(
        does(&app, &Aim::Pile((2, 2))),
        Some(Does::Loot(ItemPlace::Ground))
    );
    assert_eq!(does(&app, &Aim::Door), Some(Does::Command(Command::Door)));
    // A thing no longer in reach does nothing.
    let gone = Aim::Object {
        object: "crate_1".to_owned(),
        at: (1, 1),
    };
    assert_eq!(does(&app, &gone), None);
    let fled = Aim::Group {
        being: "rat".to_owned(),
        at: (5, 1),
    };
    assert_eq!(does(&app, &fled), None);

    // Opened, with the dagger inside: the click takes from it.
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        let session = &mut *session;
        crate::loot::open_chest(&session.data, &mut session.world);
        session.refresh();
    }
    assert_eq!(
        does(&app, &chest),
        Some(Does::Loot(ItemPlace::Object("chest_1".to_owned())))
    );
    let spot = middle(&app, &object(&app, "chest_1"));
    hover(&mut app, spot);
    click(&mut app, spot);
    assert_eq!(top(&app), Some(ScreenId::Loot));
}
