//! A pack's hooks in play (universal hooks, step 5.5): a refusal is said in the hook's own
//! words, a trap's harm is told on the road, and a party a trap fells meets the defeat screen.
//! On the engine's hooks fixture (`crates/omnis-sim/tests/packs/hooked`).

use crate::common;

use bevy::prelude::*;
use common::app::{Pointing, hooked, set, top};
use omnis_sim::omnis_core::Facing;
use omnis_sim::omnis_data::Verb;
use omnis_sim::{Command, Event, Rejection};
use omnis_vector::labels;
use omnis_vector::rolllog::Names;
use omnis_vector::screen::ScreenId;
use omnis_vector::screen::actions::{Does, available};
use omnis_vector::shell::controls::Action;
use omnis_vector::shell::screen_text::screen_text;
use omnis_vector::shell::session::Session;
use omnis_vector::shell::text;
use omnis_vector::style::Role;

const ROW: &str = "hooked:map:row";
const PIT: &str = "hooked:map:pit";

fn session(app: &App) -> &Session {
    app.world().resource::<Session>()
}

fn press_plate(app: &mut App, value: i64) {
    let mut session = app.world_mut().resource_mut::<Session>();
    let session = &mut *session;
    common::press_plate(&mut session.world, &session.data, value);
    session.refresh();
}

/// Hold Forward for `frames` frames, then let go.
fn walk(app: &mut App, frames: u32) {
    set(app, &Action::Forward, Pointing::Press);
    for _ in 0..frames {
        app.update();
    }
    set(app, &Action::Forward, Pointing::Rest);
    app.update();
}

fn order(app: &mut App, command: Command) -> Result<Option<String>, String> {
    let out = app.world_mut().resource_mut::<Session>().ordered(command);
    app.update();
    out
}

fn pull(object: &str) -> Command {
    Command::Act {
        object: object.into(),
        verb: Verb::Pull,
        option: 0,
    }
}

fn count(lines: &[String], line: &str) -> usize {
    lines.iter().filter(|l| l.as_str() == line).count()
}

#[test]
fn walking_into_a_ward_says_its_words_once() {
    let mut app = hooked(ROW, (3, 0, Facing::West));
    press_plate(&mut app, 1);
    walk(&mut app, 120);
    let s = session(&app);
    assert_eq!((s.views.position.x, s.views.position.y), (3, 0));
    assert_eq!(
        count(&s.lines, "A ward holds you back."),
        1,
        "{:?}",
        s.lines
    );
    assert_eq!((s.binder.refusals, s.binder.disagreements), (0, 0));
}

#[test]
fn a_use_a_hook_refuses_is_said_in_the_hook_s_words() {
    let mut app = hooked(ROW, (3, 0, Facing::West));
    assert!(order(&mut app, pull("post")).is_ok());
    // The post is down: its kind's hook refuses a second pull.
    assert_eq!(
        order(&mut app, pull("post")),
        Err("It will not move again.".to_owned())
    );
    let s = session(&app);
    let notice = s.notice.as_ref().expect("a refusal is a notice");
    assert_eq!(notice.lines, ["It will not move again."]);
    assert_eq!(notice.role, Role::Alert);
    // The dim button's reason is the same words.
    let stuck = Rejection::Hook {
        object: Some("post".into()),
        hook: "stuck".into(),
        key: "hooked:text:stuck".into(),
    };
    assert_eq!(
        labels::refused(&s.data, &s.views.party, &stuck),
        "It will not move again."
    );
}

#[test]
fn a_door_a_hook_bars_is_offered_with_its_reason_and_refused_in_its_words() {
    let mut app = hooked(ROW, (1, 0, Facing::West));
    let open = available(&session(&app).world, &session(&app).data);
    assert_eq!(open[0].label, "Open the door");
    press_plate(&mut app, 2);
    // Interact would be refused: the verbs open on it, where the dim button says why.
    let barred = available(&session(&app).world, &session(&app).data);
    assert_eq!(barred[0].label, "Use...");
    assert_eq!(barred[0].does, Does::Choose);
    assert_eq!(
        order(&mut app, Command::Door),
        Err("The gate is held fast.".to_owned())
    );
    // A lever's reach for the same door is stopped too, and says so.
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        let session = &mut *session;
        let row = common::map(&session.data, ROW);
        session.pose = common::place(&mut session.world, row, 3, 0, Facing::West);
        session.refresh();
    }
    assert!(order(&mut app, pull("lever")).is_ok());
    let s = session(&app);
    assert_eq!(
        count(&s.lines, "The gate is held fast."),
        2,
        "{:?}",
        s.lines
    );
}

#[test]
fn a_cell_s_hook_s_text_and_a_fallen_party_have_their_lines() {
    let data = common::hooked_data();
    let names = Names::default();
    let click = Event::HookMessage {
        hook: "plate".into(),
        key: "hooked:text:click".into(),
    };
    assert_eq!(
        text::describe(&click, &names, &data).as_deref(),
        Some("Something clicks underfoot.")
    );
    assert_eq!(
        text::describe(&Event::PartyFell, &names, &data).as_deref(),
        Some("The party has fallen")
    );
    // That a hook answered is the pack's bookkeeping: what it did has the lines.
    let fired = Event::HookFired {
        object: None,
        hook: "plate".into(),
    };
    assert_eq!(text::describe(&fired, &names, &data), None);
}

#[test]
fn a_trap_s_harm_is_told_on_the_road() {
    let mut app = hooked(PIT, (5, 0, Facing::West));
    // The needle in the post: its words and what it did, in the notice and the lines.
    assert!(order(&mut app, pull("trapped")).is_ok());
    let s = session(&app);
    let notice = s.notice.as_ref().expect("the trap's notice");
    assert!(
        notice.lines.contains(&"Brenna takes 2 poison".to_owned()),
        "{:?}",
        notice.lines
    );
    assert!(
        notice
            .lines
            .contains(&"A needle springs from the post.".to_owned()),
        "{:?}",
        notice.lines
    );
    // The cause is said before what it did (owner, 2026-11-30).
    let at = |line: &str| notice.lines.iter().position(|l| l == line);
    assert!(
        at("A needle springs from the post.") < at("Brenna takes 2 poison"),
        "{:?}",
        notice.lines
    );
    // The darts a step on: said in the lines as the party walks onto them.
    walk(&mut app, 40);
    let s = session(&app);
    assert_eq!(s.views.position.x, 4, "one step, then let go");
    assert_eq!(
        count(&s.lines, "Brenna takes 4 piercing"),
        1,
        "{:?}",
        s.lines
    );
    // The full log keeps each of the trap's lines once.
    let kept = |line: &str| s.history.iter().filter(|e| e.text == line).count();
    assert_eq!(kept("Brenna takes 4 piercing"), 1);
    assert_eq!(kept("Brenna takes 2 poison"), 1);
}

#[test]
fn a_party_a_trap_fells_meets_the_defeat_screen() {
    let mut app = hooked(PIT, (1, 0, Facing::West));
    walk(&mut app, 60);
    let s = session(&app);
    assert_eq!(s.views.position.x, 0);
    assert!(s.views.fallen());
    assert_eq!(count(&s.lines, "The party has fallen"), 1, "{:?}", s.lines);
    assert_eq!(top(&app), Some(ScreenId::Defeat));
    let text = screen_text(app.world());
    // The screen repeats how it ended: the trap's last lines.
    assert!(text.contains("\"Pip takes 200 bludgeoning\""), "{text}");
    assert!(text.contains("\"Pip dies\""), "{text}");
    // A fallen party walks no further, though the engine would let it.
    {
        let mut session = app.world_mut().resource_mut::<Session>();
        let session = &mut *session;
        let pit = common::map(&session.data, PIT);
        session.pose = common::place(&mut session.world, pit, 0, 0, Facing::East);
        session.refresh();
    }
    walk(&mut app, 60);
    assert_eq!(session(&app).views.position.x, 0);
}

/// The lever fells the post in the next cell, which then bars the way; pushing the lever back
/// stands the posts up again, so the row is never a dead end (owner, 2026-11-30).
#[test]
fn the_lever_pushed_back_opens_the_way_its_pull_closed() {
    let mut app = hooked(ROW, (3, 0, Facing::West));
    assert!(order(&mut app, pull("lever")).is_ok());
    walk(&mut app, 60);
    let s = session(&app);
    assert_eq!(s.views.position.x, 3, "the fallen post bars the way");
    assert_eq!(
        count(&s.lines, "The fallen post bars the way."),
        1,
        "{:?}",
        s.lines
    );
    let push = Command::Act {
        object: "lever".into(),
        verb: Verb::Push,
        option: 0,
    };
    assert!(order(&mut app, push).is_ok());
    walk(&mut app, 60);
    assert!(session(&app).views.position.x < 3, "the way is open again");
}

/// A thing keeps clear of its cell's sides, so it is not drawn into the hedge beside it: every
/// thing of the hooks fixture, as the look's margin asks (presentation-ARCHITECTURE, XR7).
#[test]
fn the_fixture_s_things_keep_clear_of_their_cells_sides() {
    let data = common::hooked_data();
    for name in [ROW, PIT] {
        let map = &data.maps[&common::map(&data, name)];
        for thing in &map.def.objects {
            let kind = &data.objects[&data.registry.objects.get(&thing.kind).expect("its kind")];
            let half = i16::from(kind.look.width.max(kind.look.depth));
            for at in [thing.pos.0, thing.pos.1] {
                let reach = 2 * i16::from(at).abs() + half;
                assert!(reach < 8, "{} of {name} reaches its cell's side", thing.id);
            }
        }
    }
}
