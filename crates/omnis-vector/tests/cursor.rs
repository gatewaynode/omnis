//! The pointer the client draws (owner, 2026-11-27; `tasks/plans/standard-controls.md` step 3):
//! the system's is hidden, ours follows it as a circle and dot, becomes the two turning rings
//! over what a left click acts on, and stands at the middle of the view while the mouse looks.
//! The shapes and the rules are `omnis_vector::cursor`'s own tests; a pile in reach is
//! `loot.rs` and `pile_reach.rs`, a figure of the fight `combat.rs`.

use crate::common::app::{Pointing, app, click, rest, set, tap};
use bevy::prelude::*;
use bevy::window::{CursorOptions, PrimaryWindow};
use omnis_vector::cursor::{SIDE, Shape};
use omnis_vector::shell::controls::Action;
use omnis_vector::shell::cursor::{Part, Pointer, PointerNode};
use omnis_vector::shell::movement::Intent;
use omnis_vector::shell::settings::Current;

/// The meadow in a 1600 by 900 window.
fn windowed() -> App {
    let mut app = app();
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

fn point_at(app: &mut App, at: Option<(f32, f32)>) {
    let world = app.world_mut();
    let mut q = world.query_filtered::<&mut Window, With<PrimaryWindow>>();
    q.single_mut(world)
        .expect("the window")
        .set_cursor_position(at.map(|(x, y)| Vec2::new(x, y)));
    app.update();
    app.update();
}

fn pointer(app: &App) -> Pointer {
    *app.world().resource::<Pointer>()
}

/// The node's top left in interface units and whether it is shown.
fn node(app: &mut App) -> ((Val, Val), Visibility) {
    let world = app.world_mut();
    let mut q = world.query_filtered::<(&Node, &Visibility), With<PointerNode>>();
    let (node, visibility) = q.single(world).expect("one pointer node");
    ((node.left, node.top), *visibility)
}

/// Each part's visibility and its angle, radians clockwise.
fn part(app: &mut App, which: Part) -> (Visibility, f32) {
    let world = app.world_mut();
    let mut q = world.query::<(&Part, &Visibility, &UiTransform)>();
    q.iter(world)
        .find(|(p, ..)| **p == which)
        .map(|(_, v, t)| (*v, t.rotation.as_radians()))
        .expect("the part")
}

#[test]
fn the_system_s_pointer_is_hidden_and_ours_follows_it_as_the_circle_and_dot() {
    let mut app = windowed();
    let world = app.world_mut();
    let mut options = world.query_filtered::<&CursorOptions, With<PrimaryWindow>>();
    assert!(!options.single(world).expect("the window").visible);

    // Outside the window there is none to draw.
    assert_eq!(pointer(&app).at, None);
    assert_eq!(node(&mut app).1, Visibility::Hidden);

    point_at(&mut app, Some((300.0, 200.0)));
    assert_eq!(pointer(&app).at, Some((300.0, 200.0)));
    assert_eq!(pointer(&app).shape, Shape::Plain);
    let scale = app.world().resource::<UiScale>().0;
    let (place, visibility) = node(&mut app);
    assert_eq!(visibility, Visibility::Visible);
    // Centred on the pointer, in interface units.
    assert_eq!(
        place,
        (
            Val::Px(300.0 / scale - SIDE / 2.0),
            Val::Px(200.0 / scale - SIDE / 2.0)
        )
    );
    assert_eq!(part(&mut app, Part::Plain).0, Visibility::Inherited);
    assert_eq!(part(&mut app, Part::Inner).0, Visibility::Hidden);
    assert_eq!(part(&mut app, Part::Outer).0, Visibility::Hidden);

    // It follows, and leaves with the pointer.
    point_at(&mut app, Some((1200.0, 640.0)));
    assert_eq!(pointer(&app).at, Some((1200.0, 640.0)));
    assert_eq!(
        node(&mut app).0.0,
        Val::Px(1200.0 / scale - SIDE / 2.0),
        "it moved"
    );
    point_at(&mut app, None);
    assert_eq!(node(&mut app).1, Visibility::Hidden);
}

#[test]
fn the_node_is_above_everything_and_takes_no_press() {
    let mut app = windowed();
    let world = app.world_mut();
    let mut q = world.query_filtered::<(&GlobalZIndex, &Pickable), With<PointerNode>>();
    let (z, pickable) = q.single(world).expect("one pointer node");
    assert_eq!(z.0, i32::MAX);
    assert_eq!(*pickable, Pickable::IGNORE);
    let mut parts = world.query_filtered::<&Pickable, With<Part>>();
    assert_eq!(parts.iter(world).count(), 3);
    assert!(parts.iter(world).all(|p| *p == Pickable::IGNORE));
}

#[test]
fn over_a_button_it_is_the_two_rings_turning_against_each_other() {
    let mut app = windowed();
    point_at(&mut app, Some((300.0, 200.0)));
    set(&mut app, &Action::Camp, Pointing::Hover);
    app.update();
    app.update();
    assert_eq!(pointer(&app).shape, Shape::Indicator);
    assert_eq!(part(&mut app, Part::Plain).0, Visibility::Hidden);
    assert_eq!(part(&mut app, Part::Inner).0, Visibility::Inherited);
    assert_eq!(part(&mut app, Part::Outer).0, Visibility::Inherited);

    let (inner, outer) = (part(&mut app, Part::Inner).1, part(&mut app, Part::Outer).1);
    assert_eq!((inner, outer), pointer(&app).turn);
    app.update();
    let (inner2, outer2) = (part(&mut app, Part::Inner).1, part(&mut app, Part::Outer).1);
    assert!(
        inner2 > inner,
        "the inner turns clockwise: {inner} {inner2}"
    );
    assert!(
        outer2 < outer,
        "the outer turns counter-clockwise: {outer} {outer2}"
    );
    assert_eq!(part(&mut app, Part::Plain).1, 0.0, "the circle does not");

    // Off the button it is the circle again.
    rest(&mut app);
    set(&mut app, &Action::Camp, Pointing::Rest);
    app.update();
    app.update();
    assert_eq!(pointer(&app).shape, Shape::Plain);
    assert_eq!(part(&mut app, Part::Plain).0, Visibility::Inherited);
    assert_eq!(part(&mut app, Part::Inner).0, Visibility::Hidden);
}

#[test]
fn under_reduced_motion_the_rings_stand_still() {
    let mut app = windowed();
    app.world_mut().resource_mut::<Current>().0.reduced_motion = true;
    point_at(&mut app, Some((300.0, 200.0)));
    set(&mut app, &Action::Camp, Pointing::Hover);
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(pointer(&app).shape, Shape::Indicator);
    assert_eq!(pointer(&app).turn, (0.0, 0.0));
    assert_eq!(part(&mut app, Part::Inner).1, 0.0);
    assert_eq!(part(&mut app, Part::Outer).1, 0.0);
}

#[test]
fn with_the_mouse_look_on_it_stands_at_the_middle_of_the_view() {
    let mut app = windowed();
    // A click on the sky takes the look.
    click(&mut app, (500.0, 100.0));
    app.update();
    assert!(app.world().resource::<Intent>().looking);
    assert_eq!(pointer(&app).at, Some((800.0, 450.0)));
    assert_eq!(pointer(&app).shape, Shape::Plain);
    assert_eq!(node(&mut app).1, Visibility::Visible);
    let world = app.world_mut();
    let mut options = world.query_filtered::<&CursorOptions, With<PrimaryWindow>>();
    assert!(!options.single(world).expect("the window").visible);

    // A button where the system's pointer was left is not what the view points at.
    set(&mut app, &Action::Camp, Pointing::Hover);
    app.update();
    app.update();
    assert_eq!(pointer(&app).shape, Shape::Plain);
    set(&mut app, &Action::Camp, Pointing::Rest);

    // Esc gives the pointer back (and opens the pause): ours is at the system's again, still
    // drawn by us.
    tap(&mut app, KeyCode::Escape);
    app.update();
    assert!(!app.world().resource::<Intent>().looking);
    assert_eq!(pointer(&app).at, Some((500.0, 100.0)));
    let world = app.world_mut();
    let mut options = world.query_filtered::<&CursorOptions, With<PrimaryWindow>>();
    assert!(!options.single(world).expect("the window").visible);
}

#[test]
fn at_another_interface_scale_it_is_still_centred_on_the_pointer() {
    let mut app = windowed();
    app.world_mut().resource_mut::<Current>().0.scale = 50;
    app.update();
    let scale = app.world().resource::<UiScale>().0;
    assert_eq!(scale, 0.5);
    point_at(&mut app, Some((300.0, 200.0)));
    // A node's lengths are multiplied by the scale: 600 units at a half is 300 pixels.
    assert_eq!(
        node(&mut app).0,
        (Val::Px(600.0 - SIDE / 2.0), Val::Px(400.0 - SIDE / 2.0))
    );
}

/// The owner's report (2026-11-28): with the mouse look on, the system's pointer is hidden and
/// rests wherever it was, and a click meant for the thing at the middle of the view pressed the
/// control under it (the log, which opened). Through Bevy's own picking: while the mouse looks
/// no control is under the pointer and none is pressed, and they are the pointer's again when
/// the look ends.
#[test]
fn while_the_mouse_looks_the_resting_pointer_is_on_no_control() {
    use crate::common::app::{top, ui_game_app};
    use bevy::input::ButtonState;
    use bevy::input::mouse::MouseButtonInput;
    use bevy::picking::hover::Hovered;
    use bevy::ui::{ComputedNode, Pressed, UiGlobalTransform};
    use bevy::window::WindowEvent;

    let (mut app, window) = ui_game_app();
    let (menu, at) = {
        let world = app.world_mut();
        let mut q = world.query::<(Entity, &Action, &ComputedNode, &UiGlobalTransform)>();
        q.iter(world)
            .find(|(_, action, ..)| **action == Action::Menu)
            .map(|(entity, _, node, tf)| (entity, tf.translation * node.inverse_scale_factor()))
            .expect("the Menu button is laid out")
    };
    // Picking follows the window's events, not the window's own cursor position.
    app.world_mut()
        .get_mut::<Window>(window)
        .expect("the window")
        .set_cursor_position(Some(at));
    app.world_mut()
        .write_message(WindowEvent::CursorMoved(bevy::window::CursorMoved {
            window,
            position: at,
            delta: None,
        }));
    app.update();
    app.update();
    let hovered = |app: &App| app.world().get::<Hovered>(menu).map(Hovered::get);
    assert_eq!(hovered(&app), Some(true), "the pointer is on Menu");

    // The look goes on with the pointer resting there (the log grew under it, say).
    app.world_mut().resource_mut::<Intent>().looking = true;
    app.update();
    app.update();
    assert_eq!(
        hovered(&app),
        Some(false),
        "nothing is under a hidden pointer"
    );
    assert_eq!(pointer(&app).shape, Shape::Plain);

    let button = |app: &mut App, state| {
        let input = MouseButtonInput {
            button: MouseButton::Left,
            state,
            window,
        };
        app.world_mut().write_message(input);
        app.world_mut()
            .write_message(WindowEvent::MouseButtonInput(input));
        app.update();
    };
    button(&mut app, ButtonState::Pressed);
    assert!(app.world().get::<Pressed>(menu).is_none(), "not pressed");
    assert_eq!(top(&app), None, "the click opened nothing");
    button(&mut app, ButtonState::Released);
    // That click was on nothing, so it gave the pointer back: Menu is under it again.
    assert!(!app.world().resource::<Intent>().looking);
    app.update();
    app.update();
    assert_eq!(hovered(&app), Some(true), "the pointer's again");
    button(&mut app, ButtonState::Pressed);
    assert!(top(&app).is_some(), "and a press opens the menu");
}
