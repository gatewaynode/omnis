//! The pointer goes to what a member noticed (owner, 2026-11-28; universal hooks, step 6;
//! `tasks/plans/noticing.md`): in the yard a find takes the drawn pointer from the mouse to the
//! thing, it stays on the thing as the view turns, and a nudge of the mouse or four seconds
//! bring it back. The travel's own rules are `omnis_vector::attend`'s unit tests.

use crate::aim::{SIZE, object, view, yard};
use crate::common::app::{click, right_click, top};
use crate::loot::hover;
use bevy::prelude::*;
use omnis_sim::omnis_core::Facing;
use omnis_sim::{Command, Notice};
use omnis_vector::aim::Aim;
use omnis_vector::attend::{self, Found, HELD, NUDGE, OUT};
use omnis_vector::cursor::Shape;
use omnis_vector::shell::aim::Aimed;
use omnis_vector::shell::attend::{Attending, Said};
use omnis_vector::shell::cursor::Pointer;
use omnis_vector::shell::movement::Intent;
use omnis_vector::shell::session::Session;
use omnis_vector::shell::settings::Current;

/// Where the mouse is left.
const MOUSE: (f32, f32) = (700.0, 30.0);

/// Frames of 16 ms that pass `secs` seconds.
fn frames(secs: f32) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (secs / 0.016).ceil() as usize;
    n + 2
}

fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn pointer(app: &App) -> Pointer {
    *app.world().resource::<Pointer>()
}

/// The find being shown, by its object's id.
fn shown(app: &App) -> Option<String> {
    let attending = app.world().resource::<Attending>();
    attending.now.as_ref().map(|a| a.found.object.clone())
}

/// Where the pointer rests for the object `id`, from the party's pose now.
fn resting_on(app: &App, id: &str) -> (f32, f32) {
    let (eye, _) = view(app);
    attend::target(&eye, SIZE, &object(app, id))
}

fn near(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5
}

/// A find of the object `id` on the party's map, as the session would have taken it in.
fn find(app: &mut App, id: &str) {
    let mut session = app.world_mut().resource_mut::<Session>();
    let map = session.views.position.map;
    session.noticed.push(Found {
        object: id.to_owned(),
        by: None,
        how: Notice::Spell,
        map,
    });
}

/// The yard beside the crate, the mouse left at [`MOUSE`].
fn by_the_crate() -> App {
    let mut app = yard(2, 1, Facing::West);
    hover(&mut app, MOUSE);
    assert_eq!(pointer(&app).at, Some(MOUSE));
    assert_eq!(pointer(&app).shape, Shape::Plain);
    app
}

#[test]
fn a_member_s_find_takes_the_pointer_from_the_mouse_to_the_thing() {
    // By the hidden lever (difficulty 12): search until it is found.
    let mut app = yard(0, 1, Facing::North);
    hover(&mut app, MOUSE);
    let mut found = false;
    for _ in 0..50 {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.ordered(Command::Search).expect("searched");
        if !session.noticed.is_empty() {
            assert_eq!(session.noticed.len(), 1);
            assert_eq!(session.noticed[0].object, "lever_1");
            assert!(session.noticed[0].by.is_some(), "a member's find");
            found = true;
            break;
        }
    }
    assert!(found, "the lever was never found");
    app.update();
    assert_eq!(shown(&app).as_deref(), Some("lever_1"));
    let session = app.world().resource::<Session>();
    assert!(session.noticed.is_empty(), "taken");
    // It sets out from the mouse, as the turning rings.
    app.update();
    let first = pointer(&app);
    assert_eq!(first.shape, Shape::Indicator);
    let lever = resting_on(&app, "lever_1");
    let at = first.at.expect("drawn");
    assert!(
        !near(at, lever) && (at.0 - MOUSE.0).hypot(at.1 - MOUSE.1) < 80.0,
        "{at:?}"
    );
    assert!(!app.world().resource::<Attending>().resting);
    // And arrives on the lever, the mouse never moved.
    run(&mut app, frames(OUT));
    let there = pointer(&app);
    assert!(near(there.at.expect("drawn"), lever), "{there:?} {lever:?}");
    assert_eq!(there.shape, Shape::Indicator);
    assert!(app.world().resource::<Attending>().resting);
}

#[test]
fn it_stays_on_the_thing_as_the_view_turns() {
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    let before = pointer(&app).at.expect("drawn");
    assert!(near(before, resting_on(&app, "crate_1")));
    app.world_mut().resource_mut::<Session>().pose.yaw += 0.2;
    run(&mut app, 2);
    let after = pointer(&app).at.expect("drawn");
    assert!(near(after, resting_on(&app, "crate_1")), "{after:?}");
    assert!((after.0 - before.0).abs() > 20.0, "{before:?} {after:?}");
}

#[test]
fn a_nudge_of_the_mouse_brings_it_back_and_a_smaller_one_does_not() {
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    hover(&mut app, (MOUSE.0 + NUDGE - 2.0, MOUSE.1));
    run(&mut app, 30);
    assert_eq!(shown(&app).as_deref(), Some("crate_1"), "not far enough");
    let mouse = (MOUSE.0 + NUDGE + 2.0, MOUSE.1);
    hover(&mut app, mouse);
    run(&mut app, 30);
    assert_eq!(shown(&app), None);
    assert_eq!(app.world().resource::<Attending>().at, None);
    assert_eq!(pointer(&app).at, Some(mouse));
    assert_eq!(pointer(&app).shape, Shape::Plain);
}

#[test]
fn left_alone_it_comes_back_after_its_time() {
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    run(&mut app, frames(HELD) - 20);
    assert_eq!(shown(&app).as_deref(), Some("crate_1"), "not yet");
    run(&mut app, 40);
    assert_eq!(shown(&app), None);
    assert_eq!(pointer(&app).at, Some(MOUSE));
}

#[test]
fn under_reduced_motion_it_is_on_the_thing_at_once() {
    let mut app = by_the_crate();
    app.world_mut().resource_mut::<Current>().0.reduced_motion = true;
    find(&mut app, "crate_1");
    run(&mut app, 2);
    let at = pointer(&app).at.expect("drawn");
    assert!(near(at, resting_on(&app, "crate_1")), "{at:?}");
    hover(&mut app, (MOUSE.0 + 2.0 * NUDGE, MOUSE.1));
    assert_eq!(shown(&app), None, "and back at once");
}

#[test]
fn several_finds_are_shown_one_after_another() {
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    find(&mut app, "chest_1");
    run(&mut app, frames(OUT));
    assert_eq!(shown(&app).as_deref(), Some("crate_1"));
    assert_eq!(app.world().resource::<Attending>().waiting.len(), 1);
    hover(&mut app, (MOUSE.0 + 2.0 * NUDGE, MOUSE.1));
    // Back to the mouse, then out again.
    run(&mut app, 60);
    assert_eq!(shown(&app).as_deref(), Some("chest_1"));
    let at = pointer(&app).at.expect("drawn");
    assert!(near(at, resting_on(&app, "chest_1")), "{at:?}");
    hover(&mut app, MOUSE);
    run(&mut app, 30);
    assert_eq!(shown(&app), None);
}

#[test]
fn a_find_on_another_map_or_of_nothing_there_is_not_shown() {
    let mut app = by_the_crate();
    find(&mut app, "no_such_thing");
    run(&mut app, 3);
    assert_eq!(shown(&app), None);
    assert_eq!(pointer(&app).at, Some(MOUSE));
    find(&mut app, "crate_1");
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        let town = crate::common::map(&session.data, "test:map:town");
        session.noticed[0].map = town;
    }
    run(&mut app, 3);
    assert_eq!(shown(&app), None);
    assert!(app.world().resource::<Session>().noticed.is_empty());
}

#[test]
fn a_find_made_with_a_screen_up_has_its_box_afterwards_and_no_visit() {
    let mut app = by_the_crate();
    right_click(&mut app);
    assert!(top(&app).is_some(), "the square's actions");
    find(&mut app, "crate_1");
    run(&mut app, 3);
    assert_eq!(shown(&app), None);
    assert!(
        app.world().resource::<Session>().noticed.is_empty(),
        "taken"
    );
    assert!(!said(&mut app).0, "kept, and not shown over the screen");
    assert_eq!(boxes(&mut app).len(), 1);
    // The screen closed, the box stands on the find; the pointer stays with the mouse.
    right_click(&mut app);
    assert!(top(&app).is_none());
    run(&mut app, 3);
    assert_eq!(
        said(&mut app),
        (true, None, "Sensed by magic: Crate.".to_owned())
    );
    assert_eq!(shown(&app), None);
    assert_eq!(pointer(&app).at, Some(MOUSE));
    // A screen opened while the pointer is away takes it back, and hides the box again.
    find(&mut app, "chest_1");
    run(&mut app, frames(OUT));
    assert_eq!(shown(&app).as_deref(), Some("chest_1"));
    right_click(&mut app);
    run(&mut app, 2);
    assert_eq!(shown(&app), None);
    assert_eq!(pointer(&app).shape, Shape::Plain);
    assert!(
        boxes(&mut app).iter().all(|b| !b.1),
        "both kept, neither shown"
    );
    assert_eq!(boxes(&mut app).len(), 2);
}

#[test]
fn once_the_party_no_longer_explores_a_find_is_forgotten() {
    // Beside the rats: approaching them begins an encounter.
    let mut app = yard(4, 1, Facing::East);
    hover(&mut app, MOUSE);
    find(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    assert_eq!(shown(&app).as_deref(), Some("crate_1"));
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        let being = session.views.objects.beings[0].being.clone();
        session
            .ordered(Command::Approach { being })
            .expect("approached");
        assert!(session.world.exploring_at(&session.data).is_none());
    }
    find(&mut app, "chest_1");
    run(&mut app, 2);
    assert_eq!(shown(&app), None);
    assert!(app.world().resource::<Session>().noticed.is_empty());
}

/// The parts under `root`, in the order they are laid out (a parent before its children).
fn parts(world: &World, root: Entity) -> Vec<(Entity, Said)> {
    let mut out = Vec::new();
    let Some(children) = world.get::<Children>(root) else {
        return out;
    };
    for child in children {
        if let Some(said) = world.get::<Said>(*child) {
            out.push((*child, *said));
        }
        out.extend(parts(world, *child));
    }
    out
}

/// The box of the object `id`: its parts in order, each with whether it is laid out (an arrow
/// that does not point is not), and each icon's name.
fn laid_out(app: &mut App, id: &str) -> Vec<(Said, bool, Option<&'static str>)> {
    use omnis_vector::shell::attend::SaidOf;
    use omnis_vector::shell::icons::IconOf;
    let world = app.world_mut();
    let mut anchors = world.query::<(Entity, &SaidOf)>();
    let anchor = (anchors.iter(world))
        .find(|(_, of)| of.0 == id)
        .map(|(e, _)| e)
        .expect("its box");
    (parts(world, anchor).into_iter())
        .map(|(e, said)| {
            let shown = world
                .get::<Node>(e)
                .is_none_or(|n| n.display != Display::None);
            (said, shown, world.get::<IconOf>(e).map(|i| i.0))
        })
        .collect()
}

/// The arrows the box of `id` shows.
fn arrows(app: &mut App, id: &str) -> Vec<attend::Way> {
    (laid_out(app, id).into_iter())
        .filter_map(|(said, shown, _)| match said {
            Said::Arrow(way) if shown => Some(way),
            _ => None,
        })
        .collect()
}

/// Each find's box: the object's id, whether it is shown, its heading and its words.
fn boxes(app: &mut App) -> Vec<(String, bool, Option<String>, String)> {
    use omnis_vector::shell::attend::SaidOf;
    let world = app.world_mut();
    let mut anchors = world.query::<(Entity, &SaidOf, &Visibility, &Children)>();
    let found: Vec<(Entity, String, bool, Entity)> = anchors
        .iter(world)
        .map(|(e, of, v, children)| (e, of.0.clone(), *v == Visibility::Visible, children[0]))
        .collect();
    let mut out: Vec<(Entity, String, bool, Option<String>, String)> = Vec::new();
    for (entity, id, shown, panel) in found {
        let lines = parts(world, panel);
        let text = |part: Said| {
            (lines.iter())
                .find(|(_, said)| *said == part)
                .map(|(line, _)| world.get::<Text>(*line).expect("a text").0.clone())
        };
        let words = text(Said::Words).expect("its words");
        out.push((entity, id, shown, text(Said::Name), words));
    }
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out.into_iter()
        .map(|(_, id, shown, name, words)| (id, shown, name, words))
        .collect()
}

/// The one box: whether it is shown, its heading (`None` when it has none) and its words;
/// not shown and empty when there is none.
fn said(app: &mut App) -> (bool, Option<String>, String) {
    let mut all = boxes(app);
    assert!(all.len() <= 1, "{all:?}");
    all.pop()
        .map_or((false, None, String::new()), |(_, shown, name, words)| {
            (shown, name, words)
        })
}

/// The first box's border colour and the alpha of its words.
fn box_ink(app: &mut App) -> (Color, f32) {
    let world = app.world_mut();
    let mut panel = world.query_filtered::<(&Said, &BorderColor), Without<Text>>();
    let border = panel
        .iter(world)
        .find(|(part, _)| **part == Said::Panel)
        .map(|(_, b)| b.top)
        .expect("the box");
    let mut lines = world.query::<(&Said, &TextColor)>();
    let words = lines
        .iter(world)
        .find(|(part, _)| **part == Said::Words)
        .map(|(_, t)| t.0.alpha())
        .expect("the words");
    (border, words)
}

/// The box of `id` clicked away, as the click on it does.
fn click_away(app: &mut App, id: &str) {
    app.world_mut().resource_mut::<Attending>().dismiss(id);
}

/// What is said of the object `id`: where it is on the screen and which way.
fn sight_of(app: &App, id: &str) -> Option<attend::Sight> {
    let attending = app.world().resource::<Attending>();
    let told = attending.said.iter().find(|t| t.saying.found.object == id);
    told.and_then(|t| t.sight)
}

/// The border of `member`'s row of the party column.
fn row_border(app: &mut App, member: omnis_sim::omnis_core::CharacterId) -> Color {
    use omnis_vector::screen::ControlId;
    use omnis_vector::shell::screen_draw::Side;
    let world = app.world_mut();
    let mut rows = world.query::<(&Side, &BorderColor)>();
    rows.iter(world)
        .find(|(side, _)| side.0 == ControlId::Member(member))
        .map(|(_, b)| b.top)
        .expect("the member's row")
}

/// The pointer's yellow, which the borders pulse to.
fn yellow() -> Color {
    Color::srgb_from_array(omnis_vector::style::POINTER_OUTER)
}

/// How far `c` is from `other`, as colours.
fn apart(c: Color, other: Color) -> f32 {
    let (a, b) = (c.to_srgba(), other.to_srgba());
    (a.red - b.red).abs() + (a.green - b.green).abs() + (a.blue - b.blue).abs()
}

/// The party column's lines as drawn.
fn column(app: &mut App) -> Vec<String> {
    let world = app.world_mut();
    let mut texts = world.query::<&Text>();
    texts.iter(world).map(|t| t.0.clone()).collect()
}

/// A find of `id` by the party's first member, by their eye: their id and name.
fn spotted(app: &mut App, id: &str) -> (omnis_sim::omnis_core::CharacterId, String) {
    let mut session = app.world_mut().resource_mut::<Session>();
    let (map, first) = (
        session.views.position.map,
        session.views.party.members[0].clone(),
    );
    session.noticed.push(Found {
        object: id.to_owned(),
        by: Some(first.member),
        how: Notice::Passive,
        map,
    });
    (first.member, first.name)
}

fn aimed(app: &App) -> Option<Aim> {
    app.world().resource::<Aimed>().0.clone()
}

fn looking(app: &App) -> bool {
    app.world().resource::<Intent>().looking
}

fn accepted(app: &App) -> usize {
    app.world().resource::<Session>().binder.log.len()
}

#[test]
fn the_box_says_who_noticed_and_what_and_does_not_go_by_itself() {
    let mut app = by_the_crate();
    assert!(!said(&mut app).0, "no box with nothing said");
    let (_, name) = spotted(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    let words = (true, Some(name), "I see a Crate.".to_owned());
    assert_eq!(said(&mut app), words);
    assert_eq!(box_ink(&mut app).1, 1.0, "whole");
    // The pointer back at the mouse, a long while on, and the party a step away: it stands.
    hover(&mut app, (MOUSE.0 + 2.0 * NUDGE, MOUSE.1));
    run(&mut app, frames(15.0));
    assert_eq!(shown(&app), None);
    app.world_mut().resource_mut::<Session>().pose.z += 0.45;
    run(&mut app, 2);
    assert_eq!(said(&mut app), words);
    assert_eq!(box_ink(&mut app).1, 1.0, "still whole");
    // Clicked away, it fades and is gone, and nothing is left behind.
    click_away(&mut app, "crate_1");
    run(&mut app, frames(attend::DISMISS / 2.0) - 2);
    let (border, faded) = box_ink(&mut app);
    assert!(faded > 0.2 && faded < 0.8, "fading: {faded}");
    assert!(
        (border.alpha() - faded).abs() < 0.01,
        "the border fades with the words"
    );
    run(&mut app, frames(attend::DISMISS));
    assert!(boxes(&mut app).is_empty(), "gone");
    assert!(app.world().resource::<Attending>().said.is_empty());
}

#[test]
fn every_find_has_its_own_box_on_its_own_thing() {
    let mut app = by_the_crate();
    let (member, name) = spotted(&mut app, "crate_1");
    find(&mut app, "chest_1");
    run(&mut app, frames(OUT));
    assert_eq!(
        boxes(&mut app),
        [
            (
                "chest_1".to_owned(),
                true,
                None,
                "Sensed by magic: Chest.".to_owned()
            ),
            (
                "crate_1".to_owned(),
                true,
                Some(name),
                "I see a Crate.".to_owned()
            ),
        ]
    );
    let (on_crate, on_chest) = (
        sight_of(&app, "crate_1").expect("said"),
        sight_of(&app, "chest_1").expect("said"),
    );
    assert!(near(on_crate.at, resting_on(&app, "crate_1")));
    assert!(near(on_chest.at, resting_on(&app, "chest_1")));
    assert_ne!(on_crate.at, on_chest.at);
    // The same thing found again is said anew, in the one box.
    spotted(&mut app, "crate_1");
    run(&mut app, 3);
    assert_eq!(boxes(&mut app).len(), 2);
    assert_eq!(app.world().resource::<Attending>().said.len(), 2);
    // One clicked away, the other stands, and the member's row pulses as long as theirs does.
    click_away(&mut app, "chest_1");
    run(&mut app, frames(attend::DISMISS) + 2);
    let left = boxes(&mut app);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].0, "crate_1");
    assert_eq!(app.world().resource::<Attending>().speakers(), [member]);
}

#[test]
fn a_box_goes_when_its_thing_is_forgotten_or_broken() {
    use omnis_sim::omnis_core::Rotation;
    // Forgotten: ten squares from the crate, the engine hides... the crate is not hidden, so
    // the lever: spotted from the yard's start, then the party set down far to the east.
    let mut app = yard(0, 2, Facing::East);
    hover(&mut app, MOUSE);
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        session
            .ordered(Command::Turn(Rotation::Left))
            .expect("turned");
        session.pose = omnis_vector::pose::Pose::at(session.world.position);
    }
    run(&mut app, frames(OUT));
    assert_eq!(boxes(&mut app).len(), 1);
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.world.position.x = 12;
        let said = session
            .ordered(Command::Turn(Rotation::Left))
            .expect("turned");
        assert_eq!(said.as_deref(), Some("Lost track of: Lever"));
        session.pose = omnis_vector::pose::Pose::at(session.world.position);
    }
    run(&mut app, 3);
    assert!(
        boxes(&mut app).is_empty(),
        "nothing is said of what the party no longer knows"
    );
    assert_eq!(shown(&app), None);

    // Broken: the crate struck until it is a wreck.
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    assert_eq!(boxes(&mut app).len(), 1);
    for _ in 0..200 {
        let mut session = app.world_mut().resource_mut::<Session>();
        let member = session.views.party.members[0].member;
        let target = omnis_sim::Target::Object {
            object: "crate_1".into(),
        };
        session
            .ordered(Command::Attack { member, target })
            .expect("a blow");
        let pos = session.world.position;
        let (objects, _) = session.world.objects_on(&session.data, pos.map, pos.level);
        if objects.iter().any(|o| o.object == "crate_1" && o.broken) {
            break;
        }
    }
    run(&mut app, 3);
    // (The blows let a member spot the lever, which has its own box.)
    assert!(
        boxes(&mut app).iter().all(|b| b.0 != "crate_1"),
        "a wreck has no box"
    );
}

#[test]
fn the_box_s_border_and_the_member_s_row_pulse_to_yellow() {
    let mut app = by_the_crate();
    let (member, _) = spotted(&mut app, "crate_1");
    let own = row_border(&mut app, member);
    run(&mut app, frames(OUT));
    // Over a beat the borders come near the yellow and go far from it, together.
    let (mut nearest, mut farthest, mut row_nearest, mut row_farthest) =
        (9.0_f32, 0.0_f32, 9.0_f32, 0.0_f32);
    for _ in 0..frames(1.0 / attend::PULSE) {
        app.update();
        let d = apart(box_ink(&mut app).0, yellow());
        (nearest, farthest) = (nearest.min(d), farthest.max(d));
        let d = apart(row_border(&mut app, member), yellow());
        (row_nearest, row_farthest) = (row_nearest.min(d), row_farthest.max(d));
    }
    assert!(nearest < 0.05 && farthest > 0.3, "{nearest} {farthest}");
    assert!(
        row_nearest < 0.05 && row_farthest > 0.3,
        "{row_nearest} {row_farthest}"
    );
    // No other row pulses.
    let other = app.world().resource::<Session>().views.party.members[1].member;
    let before = row_border(&mut app, other);
    run(&mut app, 7);
    assert_eq!(row_border(&mut app, other), before);
    // Nothing said any more, the member's row is its own colour again.
    click_away(&mut app, "crate_1");
    run(&mut app, frames(attend::DISMISS) + 3);
    assert_eq!(row_border(&mut app, member), own);
}

#[test]
fn under_reduced_motion_the_borders_stand_yellow() {
    let mut app = by_the_crate();
    app.world_mut().resource_mut::<Current>().0.reduced_motion = true;
    let (member, _) = spotted(&mut app, "crate_1");
    run(&mut app, 3);
    for _ in 0..5 {
        app.update();
        assert!(apart(box_ink(&mut app).0, yellow()) < 0.01);
        assert!(apart(row_border(&mut app, member), yellow()) < 0.01);
    }
}

/// The owner, 2026-12-03: the arrow by the member's row was of little use; it stands on the box
/// instead, on the side the find lies to, and the row only pulses.
#[test]
fn a_find_out_of_the_view_puts_the_box_at_the_edge_with_an_arrow_on_the_side_it_lies_to() {
    use attend::Way;
    // The chest is behind the party.
    let mut app = by_the_crate();
    let (_, name) = spotted(&mut app, "chest_1");
    run(&mut app, frames(OUT));
    let sight = sight_of(&app, "chest_1").expect("said");
    let way = sight.way.expect("out of the view");
    assert_ne!(way, Way::Down, "the chest is not underfoot");
    assert!(
        sight.at.0 == attend::EDGE || sight.at.0 == SIZE.0 - attend::EDGE,
        "{sight:?}"
    );
    assert!(said(&mut app).0, "the box stands at the edge");
    assert_eq!(
        arrows(&mut app, "chest_1"),
        [way],
        "one arrow, the find's way"
    );
    // In the box: the name over a line of the left arrow, the words and the right arrow, and
    // the down arrow under them; each arrow is its Lucide icon.
    let laid: Vec<(Said, Option<&str>)> = (laid_out(&mut app, "chest_1").into_iter())
        .map(|(said, _, icon)| (said, icon))
        .collect();
    assert_eq!(
        laid,
        [
            (Said::Panel, None),
            (Said::Name, None),
            (Said::Line, None),
            (Said::Arrow(Way::Left), Some("arrow-left")),
            (Said::Words, None),
            (Said::Arrow(Way::Right), Some("arrow-right")),
            (Said::Arrow(Way::Down), Some("arrow-down")),
        ]
    );
    // The member's row carries no arrow.
    let no_arrow_by_the_row = |app: &mut App, name: &str| {
        let rows = column(app);
        let row = (rows.iter())
            .find(|l| l.contains(&format!("{name}  ")))
            .expect("their row");
        assert!(
            row.starts_with(name) && !row.contains("->") && !row.contains("<-"),
            "{row}"
        );
    };
    no_arrow_by_the_row(&mut app, &name);
    // A find in the view has no arrow at all.
    let mut app = by_the_crate();
    let (_, name) = spotted(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    assert_eq!(sight_of(&app, "crate_1").expect("said").way, None);
    assert_eq!(arrows(&mut app, "crate_1"), []);
    no_arrow_by_the_row(&mut app, &name);
}

#[test]
fn the_arrow_follows_the_find_as_the_party_turns_and_points_down_underfoot() {
    use attend::Way;
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    assert_eq!(arrows(&mut app, "crate_1"), []);
    // Turned about, the crate is behind: an arrow, to one side.
    app.world_mut().resource_mut::<Session>().pose.yaw += std::f32::consts::PI;
    run(&mut app, 2);
    let way = sight_of(&app, "crate_1").expect("said").way;
    assert!(matches!(way, Some(Way::Left | Way::Right)), "{way:?}");
    assert_eq!(arrows(&mut app, "crate_1"), [way.expect("a way")]);
    // Standing on it: the down arrow.
    let centre = object(&app, "crate_1").centre;
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        (session.pose.x, session.pose.z) = centre;
    }
    run(&mut app, 2);
    assert_eq!(
        sight_of(&app, "crate_1").expect("said").way,
        Some(Way::Down)
    );
    assert_eq!(arrows(&mut app, "crate_1"), [Way::Down]);
    // Turned back, the crate in the view again: none.
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    app.world_mut().resource_mut::<Session>().pose.yaw += std::f32::consts::PI;
    run(&mut app, frames(OUT));
    assert_eq!(arrows(&mut app, "crate_1").len(), 1);
    app.world_mut().resource_mut::<Session>().pose.yaw -= std::f32::consts::PI;
    run(&mut app, 2);
    assert_eq!(arrows(&mut app, "crate_1"), []);
}

/// An arrow is drawn in the border's colour: it pulses to neon yellow and fades with its box.
#[test]
fn a_box_s_arrow_pulses_and_fades_as_its_border_does() {
    let mut app = by_the_crate();
    app.world_mut().resource_mut::<Current>().0.reduced_motion = true;
    spotted(&mut app, "chest_1");
    run(&mut app, 3);
    let tint = |app: &mut App| {
        let world = app.world_mut();
        let mut shown = world.query::<(&Said, &Node, &ImageNode)>();
        (shown.iter(world))
            .find(|(said, node, _)| matches!(said, Said::Arrow(_)) && node.display != Display::None)
            .map(|(_, _, image)| image.color)
            .expect("the arrow shown")
    };
    assert!(apart(tint(&mut app), yellow()) < 0.01);
    assert_eq!(tint(&mut app), box_ink(&mut app).0);
    click_away(&mut app, "chest_1");
    run(&mut app, frames(attend::DISMISS / 2.0) - 2);
    let (border, faded) = box_ink(&mut app);
    assert!(faded > 0.2 && faded < 0.8, "fading: {faded}");
    assert!((tint(&mut app).alpha() - border.alpha()).abs() < 0.01);
}

#[test]
fn the_name_is_in_the_title_s_colour_and_the_words_in_the_interface_s() {
    use omnis_vector::shell::theme::Theme;
    use omnis_vector::style::Role;
    let mut app = by_the_crate();
    spotted(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    let theme = (app.world().get_resource::<Theme>().copied()).unwrap_or_default();
    let world = app.world_mut();
    let mut lines = world.query::<(&Said, &TextColor)>();
    let mut ink = |part: Said| {
        (lines.iter(world))
            .find(|(said, _)| **said == part)
            .map(|(_, t)| t.0)
            .expect("the line")
    };
    assert_eq!(ink(Said::Name), theme.colour(Role::Title));
    assert_eq!(ink(Said::Words), theme.colour(Role::Interface));
}

#[test]
fn a_spell_s_find_has_a_box_with_no_name_and_no_row_pulses() {
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    assert_eq!(
        said(&mut app),
        (true, None, "Sensed by magic: Crate.".to_owned())
    );
    assert_eq!(app.world().resource::<Attending>().speakers(), []);
}

#[test]
fn the_box_is_centred_on_the_find() {
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    let on = resting_on(&app, "crate_1");
    let world = app.world_mut();
    let mut anchor = world.query_filtered::<(&Said, &Node, &Children), Without<Text>>();
    let (_, node, children) = anchor
        .iter(world)
        .find(|(part, ..)| **part == Said::Anchor)
        .expect("the anchor");
    // A point of no size on the find, its one child the box, centred about it.
    assert_eq!((node.left, node.top), (Val::Px(on.0), Val::Px(on.1)));
    assert_eq!((node.width, node.height), (Val::Px(0.0), Val::Px(0.0)));
    assert_eq!(
        (node.justify_content, node.align_items),
        (JustifyContent::Center, AlignItems::Center)
    );
    assert_eq!(children.len(), 1);
    assert_eq!(world.get::<Said>(children[0]), Some(&Said::Panel));
}

#[test]
fn a_click_while_it_rests_on_a_thing_in_reach_is_the_thing_s() {
    let mut app = by_the_crate();
    find(&mut app, "crate_1");
    // On its way the thing is not yet pointed at.
    run(&mut app, 3);
    assert_eq!(aimed(&app), None);
    run(&mut app, frames(OUT));
    let crate_1 = Aim::Object {
        object: "crate_1".to_owned(),
        at: (1, 1),
    };
    assert_eq!(aimed(&app), Some(crate_1), "the mouse is on the sky");
    let before = accepted(&app);
    click(&mut app, MOUSE);
    assert_eq!(accepted(&app), before + 1, "Examine was sent");
    assert_eq!(top(&app), None);
    assert!(!looking(&app), "the click was the crate's");
    run(&mut app, 30);
    assert_ne!(shown(&app).as_deref(), Some("crate_1"), "it left the crate");
    // The same click with no find shown is the view's: it takes the look. (The use may have
    // made a find of its own; the mouse takes the pointer back from it.)
    hover(&mut app, (MOUSE.0 + 2.0 * NUDGE, MOUSE.1));
    run(&mut app, 30);
    assert_eq!(shown(&app), None);
    click(&mut app, MOUSE);
    assert!(looking(&app));
}

#[test]
fn a_click_at_any_other_time_goes_where_the_mouse_is_and_brings_it_back() {
    // Resting on a thing out of reach: the click on the sky is the view's, and takes the look.
    let mut app = by_the_crate();
    find(&mut app, "chest_1");
    run(&mut app, frames(OUT));
    assert!(app.world().resource::<Attending>().resting);
    assert_eq!(aimed(&app), None);
    let before = accepted(&app);
    click(&mut app, MOUSE);
    assert_eq!(accepted(&app), before);
    assert!(looking(&app), "the click was the view's");
    run(&mut app, 30);
    assert_eq!(shown(&app), None, "and the pointer came back");

    // On its way to a thing, the mouse on the crate: the click is the crate's.
    let mut app = by_the_crate();
    let spot = crate::aim::middle(&app, &object(&app, "crate_1"));
    hover(&mut app, spot);
    find(&mut app, "chest_1");
    run(&mut app, 3);
    assert_eq!(shown(&app).as_deref(), Some("chest_1"));
    assert!(!app.world().resource::<Attending>().resting);
    assert!(aimed(&app).is_some(), "the mouse's own place decides");
    let before = accepted(&app);
    click(&mut app, spot);
    assert_eq!(accepted(&app), before + 1, "Examine was sent");
}

/// The box's system touches the box alone (it once hid every node that was not text).
#[test]
fn the_box_coming_and_going_leaves_the_rest_of_the_screen_shown() {
    let mut app = by_the_crate();
    let before = omnis_vector::shell::screen_text::screen_text(app.world());
    assert!(before.contains("Party"), "{before}");
    let (_, name) = spotted(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    let during = omnis_vector::shell::screen_text::screen_text(app.world());
    assert!(
        during.contains("Party") && during.contains("I see a Crate."),
        "{during}"
    );
    assert!(during.contains(&name));
    click_away(&mut app, "crate_1");
    run(&mut app, frames(attend::DISMISS) + 3);
    let after = omnis_vector::shell::screen_text::screen_text(app.world());
    assert!(
        after.contains("Party") && !after.contains("I see a Crate."),
        "{after}"
    );
}

/// The owner's try path (`tasks/acceptance/noticing.md`): from the yard's start, a turn to the
/// left puts the hidden lever in sight two cells off, and a member spots it unasked.
#[test]
fn from_the_yard_s_start_a_turn_left_has_a_member_spot_the_lever() {
    let mut app = yard(0, 2, Facing::East);
    hover(&mut app, MOUSE);
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        session
            .ordered(Command::Turn(omnis_sim::omnis_core::Rotation::Left))
            .expect("turned");
        assert_eq!(session.noticed.len(), 1, "{:?}", session.noticed);
        assert_eq!(session.noticed[0].how, Notice::Passive);
    }
    // The pose is the tests' own to turn: the party faces north now.
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        session.pose = omnis_vector::pose::Pose::at(session.world.position);
    }
    run(&mut app, frames(OUT));
    let (shown, name, words) = said(&mut app);
    assert!(shown);
    assert_eq!(words, "I see a Lever.");
    let name = name.expect("a member's find");
    let speakers = app.world().resource::<Attending>().speakers();
    let by = *speakers.first().expect("their row pulses");
    assert_eq!(arrows(&mut app, "lever_1"), [], "the lever is in the view");
    let session = app.world().resource::<Session>();
    assert_eq!(session.names.member(by), name);
    let at = pointer(&app).at.expect("drawn");
    assert!(near(at, resting_on(&app, "lever_1")), "{at:?}");
    assert!(at.0 > 0.0 && at.0 < SIZE.0 && at.1 > 0.0 && at.1 < SIZE.1);
}

/// Through the real layout and the real picking: the box is laid out centred on its find, the
/// pointer on it is on a control, and a left click there fades the box away and is not the
/// view's.
#[test]
fn a_click_on_a_box_fades_it_away_and_is_not_the_view_s() {
    use crate::common::app::ui_yard_app;
    use bevy::input::ButtonState;
    use bevy::input::mouse::MouseButtonInput;
    use bevy::picking::hover::Hovered;
    use bevy::ui::{ComputedNode, UiGlobalTransform};
    use bevy::window::WindowEvent;
    use omnis_vector::shell::attend::SaidOf;

    let (mut app, window) = ui_yard_app((2, 1, Facing::West));
    find(&mut app, "crate_1");
    find(&mut app, "chest_1");
    run(&mut app, frames(OUT) + 4);
    let (panel, anchor_at, centre) = {
        let world = app.world_mut();
        let mut anchors = world.query::<(&SaidOf, &Node, &Children)>();
        let (panel, at) = anchors
            .iter(world)
            .find(|(of, ..)| of.0 == "crate_1")
            .map(|(_, node, children)| (children[0], (node.left, node.top)))
            .expect("the crate's box");
        let (node, tf) = (
            world.get::<ComputedNode>(panel).expect("laid out"),
            world.get::<UiGlobalTransform>(panel).expect("placed"),
        );
        assert!(
            node.size().x > 20.0 && node.size().y > 10.0,
            "{:?}",
            node.size()
        );
        (panel, at, tf.translation * node.inverse_scale_factor())
    };
    let (Val::Px(left), Val::Px(top)) = anchor_at else {
        panic!("the anchor is placed in pixels: {anchor_at:?}");
    };
    assert!(
        (centre.x - left).abs() < 1.5 && (centre.y - top).abs() < 1.5,
        "the box's middle {centre:?} is on its find ({left}, {top})"
    );
    // Picking follows the window's events, not the window's own cursor position.
    app.world_mut()
        .get_mut::<Window>(window)
        .expect("the window")
        .set_cursor_position(Some(centre));
    app.world_mut()
        .write_message(WindowEvent::CursorMoved(bevy::window::CursorMoved {
            window,
            position: centre,
            delta: None,
        }));
    run(&mut app, 2);
    assert_eq!(
        app.world().get::<Hovered>(panel).map(Hovered::get),
        Some(true),
        "the pointer is on the box"
    );
    for state in [ButtonState::Pressed, ButtonState::Released] {
        let input = MouseButtonInput {
            button: MouseButton::Left,
            state,
            window,
        };
        app.world_mut().write_message(input);
        app.world_mut()
            .write_message(WindowEvent::MouseButtonInput(input));
        app.update();
    }
    assert!(!looking(&app), "the click was the box's, not the view's");
    run(&mut app, frames(attend::DISMISS) + 3);
    let left: Vec<String> = boxes(&mut app).into_iter().map(|b| b.0).collect();
    assert_eq!(left, ["chest_1"], "that box alone is gone");
}

#[test]
fn each_box_has_its_own_arrow_and_the_member_s_row_pulses_once() {
    // The chest behind the party, then the crate ahead: the chest's box alone has an arrow.
    let mut app = by_the_crate();
    let (member, _) = spotted(&mut app, "chest_1");
    spotted(&mut app, "crate_1");
    run(&mut app, frames(OUT));
    let way = sight_of(&app, "chest_1").expect("said").way;
    assert_eq!(arrows(&mut app, "chest_1"), [way.expect("out of the view")]);
    assert_eq!(sight_of(&app, "crate_1").expect("said").way, None);
    assert_eq!(arrows(&mut app, "crate_1"), []);
    assert_eq!(app.world().resource::<Attending>().speakers(), [member]);
}

#[test]
fn with_a_time_in_the_settings_a_box_fades_out_after_it() {
    let mut app = by_the_crate();
    app.world_mut().resource_mut::<Current>().0.find_fade = 5;
    find(&mut app, "crate_1");
    run(&mut app, frames(4.5));
    assert!(said(&mut app).0);
    assert_eq!(box_ink(&mut app).1, 1.0, "whole for its time");
    run(&mut app, frames(1.5) - 2);
    let faded = box_ink(&mut app).1;
    assert!(faded > 0.1 && faded < 0.9, "fading: {faded}");
    run(&mut app, frames(attend::TAIL));
    assert!(boxes(&mut app).is_empty(), "gone");
}
