//! The fight screen, headless (presentation-ARCHITECTURE.md §9): walking into the placed group switches
//! to it, with the encounter's choices as buttons and the 3D view's movement pad put away; a
//! fight runs to its end from its buttons and clicks on the figures alone, every one accepted;
//! and leaving puts the pose where the party is.

use crate::common;
use crate::common::app::Pointing;

use bevy::input::ButtonState;
use bevy::prelude::*;
use common::app::{click, key, met_with};
use common::fight::{enabled, step};
use common::id;
use omnis_sim::{Command, EncounterChoice, Mode};
use omnis_vector::arena::Rect;
use omnis_vector::cinema::Scene;
use omnis_vector::combat_menu::{Act, Action, Pick, Step};
use omnis_vector::grid::cell_of;
use omnis_vector::shell::ViewState;
use omnis_vector::shell::cinema::Screen;
use omnis_vector::shell::combat::{FightRoot, FightScreen};
use omnis_vector::shell::controls::Corner;
use omnis_vector::shell::screen::Showing;
use omnis_vector::shell::session::Session;

fn view(app: &App) -> ViewState {
    *app.world().resource::<State<ViewState>>().get()
}

fn session(app: &App) -> &Session {
    app.world().resource::<Session>()
}

fn screen(app: &App) -> &FightScreen {
    app.world().resource::<FightScreen>()
}

fn press(app: &mut App, act: Act) {
    common::fight::press(app, &act);
}

fn encounter(choice: EncounterChoice) -> Act {
    Act::Command(Command::Encounter(choice))
}

fn pad_display(app: &mut App) -> Display {
    let world = app.world_mut();
    let mut query = world.query::<(&Corner, &Node)>();
    query
        .iter(world)
        .find(|(c, _)| **c == Corner::Left)
        .map(|(_, n)| n.display)
        .expect("the movement pad")
}

fn centre(r: &Rect) -> (f32, f32) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

/// Where to click to choose `pick`: the middle of its first figure.
fn spot(app: &App, pick: Pick) -> (f32, f32) {
    let arena = screen(app).arena.as_ref().expect("a fight laid out");
    let group = arena
        .groups()
        .find(|g| g.pick == pick)
        .unwrap_or_else(|| panic!("a group for {pick:?}"));
    centre(&group.figures[0].rect)
}

#[test]
fn meeting_the_group_switches_to_the_fight_screen() {
    let mut app = met_with(1);
    assert_eq!(view(&app), ViewState::Fight);
    let acts = enabled(&mut app);
    assert_eq!(
        acts[..],
        [
            encounter(EncounterChoice::Attack),
            encounter(EncounterChoice::Bribe),
            encounter(EncounterChoice::Hide),
            encounter(EncounterChoice::Run),
        ]
    );
    assert_eq!(pad_display(&mut app), Display::None, "the pad is put away");
    assert!(!app.world().resource::<Showing>().0, "the panel stays down");
    // The picture window shows the monsters met, inside the screen.
    let monster = match &session(&app).world.mode {
        Mode::Encounter(state) => state.stacks[0].monster,
        _ => unreachable!(),
    };
    let world = app.world_mut();
    let mut pictures = world.query::<(&Screen, &ChildOf)>();
    let (picture, parent) = pictures.single(world).expect("one picture window");
    assert_eq!(*picture, Screen(Scene::Enemy(monster)));
    assert!(world.get::<FightRoot>(parent.parent()).is_some());
    // A name label for the rats and each member.
    let mut texts = world.query::<&Text>();
    let texts: Vec<&str> = texts.iter(world).map(|t| t.0.as_str()).collect();
    for name in ["Giant Rat  5 ft", "Brenna", "Durin", "Ilvara", "Pip"] {
        assert!(texts.contains(&name), "{name} labelled in {texts:?}");
    }
}

#[test]
fn running_puts_the_pose_on_the_retreat_and_the_3d_view_back() {
    // Seed 2: the run check succeeds.
    let mut app = met_with(2);
    let retreat = match &session(&app).world.mode {
        Mode::Encounter(state) => state.retreat,
        _ => unreachable!(),
    };
    press(&mut app, encounter(EncounterChoice::Run));
    app.update();
    let s = session(&app);
    assert!(matches!(s.world.mode, Mode::Explore), "the party got away");
    assert_eq!(s.world.position, retreat);
    let here = cell_of(s.pose.x, s.pose.z);
    assert_eq!(here, (i32::from(retreat.x), i32::from(retreat.y)));
    assert_eq!(s.binder.refusals, 0);
    assert_eq!(view(&app), ViewState::Explore);
    let world = app.world_mut();
    assert_eq!(world.query::<&FightRoot>().iter(world).count(), 0);
    assert_eq!(pad_display(&mut app), Display::Flex, "the pad is back");
}

/// A look the fight took the pointer from is back when the fight and its spoils are done (the
/// owner, 2026-11-24).
#[test]
fn the_mouse_look_comes_back_after_a_fight() {
    use omnis_vector::shell::movement::{Intent, Resume};
    let mut app = met_with(1);
    app.world_mut().spawn((
        Window {
            resolution: bevy::window::WindowResolution::new(1600, 900),
            ..default()
        },
        bevy::window::PrimaryWindow,
    ));
    // The party walked into the fight looking.
    app.world_mut().resource_mut::<Intent>().looking = true;
    app.update();
    let intent = app.world().resource::<Intent>();
    assert!(!intent.looking, "the fight has the pointer");
    assert_eq!(intent.resume, Resume::Yes);
    key(&mut app, KeyCode::Digit1, ButtonState::Pressed);
    app.update();
    key(&mut app, KeyCode::Digit1, ButtonState::Released);
    app.update();
    for _ in 0..300 {
        if view(&app) == ViewState::Explore {
            break;
        }
        assert!(!app.world().resource::<Intent>().looking);
        if let Some(&target) = screen(&app).targets.first() {
            let point = spot(&app, target);
            click(&mut app, point);
        } else if let Some(act) = enabled(&mut app).into_iter().next() {
            press(&mut app, act);
        } else {
            app.update();
        }
    }
    assert_eq!(view(&app), ViewState::Explore);
    // The spoils' window, when there is one, still has the pointer; closed, the view is bare.
    for _ in 0..4 {
        app.update();
        if common::app::top(&app).is_some() {
            assert!(!app.world().resource::<Intent>().looking);
            common::app::tap(&mut app, KeyCode::Escape);
        }
    }
    app.update();
    assert_eq!(common::app::top(&app), None);
    assert!(
        app.world().resource::<Intent>().looking,
        "the look is back after the fight"
    );
}

#[test]
fn a_fight_runs_to_its_end_from_the_screen_alone() {
    let mut app = met_with(1);
    let accepted = session(&app).binder.log.len();
    // The number key picks the first button: Fight.
    key(&mut app, KeyCode::Digit1, ButtonState::Pressed);
    app.update();
    key(&mut app, KeyCode::Digit1, ButtonState::Released);
    app.update();
    assert!(matches!(session(&app).world.mode, Mode::Combat(_)));
    assert_eq!(session(&app).binder.log.len(), accepted + 1);
    let mut clicks = 0;
    for _ in 0..300 {
        if view(&app) == ViewState::Explore {
            break;
        }
        // A target to click when the step has one; otherwise the first button.
        if let Some(&target) = screen(&app).targets.first() {
            let point = spot(&app, target);
            click(&mut app, point);
            clicks += 1;
        } else if let Some(act) = enabled(&mut app).into_iter().next() {
            press(&mut app, act);
        } else {
            app.update();
        }
    }
    let s = session(&app);
    assert!(matches!(s.world.mode, Mode::Explore), "the fight ended");
    assert_eq!(view(&app), ViewState::Explore);
    assert_eq!(s.binder.refusals, 0, "every offered choice was accepted");
    assert!(clicks > 0, "targets were chosen by clicking");
    let here = cell_of(s.pose.x, s.pose.z);
    assert_eq!(
        here,
        (i32::from(s.world.position.x), i32::from(s.world.position.y)),
        "the pose stands on the party's cell"
    );
    let ending = ["Victory", "The party got away", "The party has fallen"];
    assert!(
        s.lines
            .iter()
            .any(|l| ending.iter().any(|e| l.starts_with(e))),
        "the HUD says how it ended: {:?}",
        s.lines
    );
}

/// The app at the start of the fight, on the first member's turn with the rats in reach.
fn fighting() -> App {
    let mut app = met_with(1);
    press(&mut app, encounter(EncounterChoice::Attack));
    for _ in 0..40 {
        if !screen(&app).targets.is_empty() {
            return app;
        }
        press(
            &mut app,
            Act::Command(Command::Combat(omnis_sim::CombatCommand::Dodge)),
        );
    }
    panic!("no turn with a foe in reach");
}

fn point_at(app: &mut App, (x, y): (f32, f32)) {
    app.world_mut()
        .query_filtered::<&mut Window, With<bevy::window::PrimaryWindow>>()
        .single_mut(app.world_mut())
        .expect("the window")
        .set_cursor_position(Some(Vec2::new(x, y)));
    app.update();
}

#[test]
fn the_pointer_frames_a_target_and_a_click_attacks_it() {
    let mut app = fighting();
    assert_eq!(screen(&app).targets, [Pick::Stack(0)]);
    let rats = spot(&app, Pick::Stack(0));
    // A click on empty field chooses nothing.
    let field = screen(&app).arena.as_ref().expect("laid out").layout.field;
    let accepted = session(&app).binder.log.len();
    click(&mut app, (field.x + 2.0, field.y + 2.0));
    assert_eq!(session(&app).binder.log.len(), accepted);
    assert_eq!(screen(&app).hover, None);
    // A member is no target for an attack: resting on one frames nothing, clicking does nothing.
    let pip = spot(&app, Pick::Member(id(&session(&app).world, 3)));
    point_at(&mut app, pip);
    assert_eq!(screen(&app).hover, None);
    app.update();
    let pointer = |app: &App| {
        app.world()
            .resource::<omnis_vector::shell::cursor::Pointer>()
            .shape
    };
    assert_eq!(pointer(&app), omnis_vector::cursor::Shape::Plain);
    click(&mut app, pip);
    assert_eq!(session(&app).binder.log.len(), accepted);
    // Resting on the rats frames them; clicking them attacks.
    point_at(&mut app, rats);
    assert_eq!(screen(&app).hover, Some(Pick::Stack(0)));
    let marks = &screen(&app).arena.as_ref().expect("laid out").marks;
    assert_eq!(marks.hover, Some(Pick::Stack(0)));
    // The drawn pointer says so too: a click here acts.
    app.update();
    assert_eq!(pointer(&app), omnis_vector::cursor::Shape::Indicator);
    click(&mut app, rats);
    let s = session(&app);
    assert!(s.binder.log.len() > accepted, "the attack was accepted");
    assert_eq!(s.binder.refusals, 0);
}

#[test]
fn at_a_larger_scale_the_fight_zooms_with_the_interface_and_a_click_still_finds_its_target() {
    let mut app = fighting();
    assert_eq!(screen(&app).zoom, 1.0, "the default scale draws as before");
    app.world_mut()
        .resource_mut::<omnis_vector::shell::settings::Current>()
        .0
        .scale = 200;
    app.update();
    // 1600x900 holds the interface at 120%, and the fight as far as that.
    assert_eq!(
        app.world().resource::<bevy::ui::UiScale>().0,
        1.2,
        "the interface as far as the window holds it"
    );
    let z = omnis_vector::arena::zoom(1600.0, 900.0, 1.2);
    assert!((z - 1.2).abs() < 1e-6, "{z}");
    assert_eq!(screen(&app).zoom, z);
    let laid = screen(&app).arena.as_ref().expect("laid out").layout.window;
    assert!((laid.w * z - 1600.0).abs() < 0.01 && (laid.h * z - 900.0).abs() < 0.01);
    // The rats where they are drawn, in the window's pixels.
    let (x, y) = spot(&app, Pick::Stack(0));
    let accepted = session(&app).binder.log.len();
    click(&mut app, (x * z, y * z));
    assert!(
        session(&app).binder.log.len() > accepted,
        "the attack was accepted"
    );
}

#[test]
fn a_step_opens_from_its_button_and_esc_steps_back() {
    let mut app = fighting();
    press(&mut app, Act::Open(Step::Target(Action::Attack)));
    assert_eq!(step(&app), Step::Target(Action::Attack));
    let acts = enabled(&mut app);
    assert_eq!(acts.last(), Some(&Act::Back), "a way back: {acts:?}");
    let world = app.world_mut();
    let mut texts = world.query::<&Text>();
    assert!(
        texts.iter(world).any(|t| t.0.ends_with("attacks whom?")),
        "the step asks its question"
    );
    key(&mut app, KeyCode::Escape, ButtonState::Pressed);
    app.update();
    assert_eq!(step(&app), Step::Top);
    assert_eq!(session(&app).binder.refusals, 0);
}

/// A turn that passed elsewhere (a load, an order through the socket) takes the menu back to the
/// turn's list: before the fix the step stayed on the last actor's target list, so the next
/// actor was asked for a target for a choice never made (P7).
#[test]
fn a_turn_that_passed_elsewhere_takes_the_menu_back_to_the_top() {
    let mut app = fighting();
    press(&mut app, Act::Open(Step::Target(Action::Attack)));
    assert_eq!(step(&app), Step::Target(Action::Attack));
    let before = session(&app).views.combat.as_ref().and_then(|v| v.current);
    // The turn passes without the screen: as the socket's orders do.
    app.world_mut()
        .resource_mut::<Session>()
        .order(Command::Combat(omnis_sim::CombatCommand::Dodge));
    app.update();
    let after = session(&app).views.combat.as_ref().and_then(|v| v.current);
    assert_ne!(after, before, "another acts");
    assert_eq!(step(&app), Step::Top);
}

/// Cast opens the spells in the panel over the picture, which hides the picture; the budget line
/// heads it; Esc closes it back to the action column with the picture (P7).
#[test]
fn cast_opens_the_picker_over_the_picture_and_esc_closes_it() {
    let mut app = fighting();
    for _ in 0..40 {
        if common::fight::acting(session(&app)).as_deref() == Some("Durin") {
            break;
        }
        press(
            &mut app,
            Act::Command(Command::Combat(omnis_sim::CombatCommand::Dodge)),
        );
    }
    press(&mut app, Act::Open(Step::Spells));
    assert_eq!(step(&app), Step::Spells);
    let layout = screen(&app).arena.as_ref().expect("laid out").layout;
    let panel = omnis_vector::arena::picker(&layout);
    let world = app.world_mut();
    let mut nodes = world.query_filtered::<&Node, With<ZIndex>>();
    let placed: Vec<(Val, Val, Val)> = nodes
        .iter(world)
        .map(|n| (n.left, n.top, n.width))
        .collect();
    assert!(
        placed.contains(&(Val::Px(panel.x), Val::Px(panel.y), Val::Px(panel.w))),
        "the panel at the picker's rectangle: {placed:?}"
    );
    assert_eq!(
        world.query::<&Screen>().iter(world).count(),
        0,
        "no picture"
    );
    let mut texts = world.query::<&Text>();
    let texts: Vec<String> = texts.iter(world).map(|t| t.0.clone()).collect();
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with("SP 2/2   Action 1   Bonus 1   Reaction 1 (on)")),
        "{texts:?}"
    );
    assert!(texts.iter().any(|t| t.contains("Bless  1 pt")), "{texts:?}");
    key(&mut app, KeyCode::Escape, ButtonState::Pressed);
    app.update();
    assert_eq!(step(&app), Step::Top);
    let world = app.world_mut();
    assert_eq!(
        world.query::<&Screen>().iter(world).count(),
        1,
        "the picture back"
    );
}

/// The reactions switch in the column turns the acting member's reactions off, says so, and
/// leaves the turn as it was (P7).
#[test]
fn the_reactions_switch_turns_them_off_and_the_turn_goes_on() {
    let mut app = fighting();
    let who = common::fight::acting(session(&app)).expect("a member acts");
    let budget = session(&app).views.combat.as_ref().map(|v| v.budget);
    let switch =
        omnis_vector::screen::ControlId::Fight(omnis_vector::screen::fight::FightAct::Reactions);
    common::app::set(
        &mut app,
        &omnis_vector::shell::screen::Arrow(switch, false),
        Pointing::Press,
    );
    app.update();
    let s = session(&app);
    assert_eq!(common::fight::acting(s).as_deref(), Some(who.as_str()));
    assert_eq!(s.views.combat.as_ref().map(|v| v.budget), budget, "free");
    assert!(
        s.views
            .combat
            .as_ref()
            .is_some_and(|v| v.members.iter().any(|m| !m.reactions_on))
    );
    assert!(
        s.lines
            .iter()
            .any(|l| *l == format!("{who}'s reactions are off")),
        "{:?}",
        s.lines
    );
    assert_eq!(s.binder.refusals, 0);
}

/// Every text drawn on the fight screen.
fn texts(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut query = world.query::<&Text>();
    query.iter(world).map(|t| t.0.clone()).collect()
}

/// A stack thrown back mid-fight is labelled where it now stands at the next frame: the label
/// under its figure follows the fight's view (owner's report, 2026-11-24).
#[test]
fn a_stack_s_label_follows_its_distance_within_a_turn() {
    let mut app = fighting();
    assert!(texts(&mut app).iter().any(|t| t.ends_with("  5 ft")));
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        let Mode::Combat(state) = &mut session.world.mode else {
            panic!("in a fight");
        };
        state.encounter.stacks[0].distance = 55;
        session.refresh();
    }
    app.update();
    let texts = texts(&mut app);
    assert!(texts.iter().any(|t| t.ends_with("  55 ft")), "{texts:?}");
    assert!(!texts.iter().any(|t| t.ends_with("  5 ft")), "{texts:?}");
}
