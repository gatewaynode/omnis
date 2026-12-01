//! The player's settings (parity P8, presentation-ARCHITECTURE §10.5): the file read leniently and
//! written on Apply, the screen's draft dropped by Close and Esc, the screen opened from the
//! title and the pause, and what each setting changes: the floor grid, the quality preset on the
//! cameras. Reduced motion's turn and drift are unit tests in `shell/movement.rs`.

use crate::common;

use bevy::camera::Hdr;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use common::app::{config, press_ui, shell, tap};
use omnis_vector::geometry::{SegKind, extract};
use omnis_vector::look::LevelOnStep;
use omnis_vector::screen::settings::Field;
use omnis_vector::screen::{self, ControlId, Effect, Forms, Payload, ScreenId};
use omnis_vector::settings::{self as prefs, Face, Prefs, Quality};
use omnis_vector::shell::screen::{Arrow, Pressable, Screens};
use omnis_vector::shell::session::{Config, Session};
use omnis_vector::shell::settings::Current;
use std::path::Path;

/// A settings path for one test, under the crate's `.omnis/`, removed when the test ends.
struct Scratch(String);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let s = Scratch(format!(
            ".omnis/test-saves/settings-{name}-{}.ron",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&s.0);
        s
    }

    fn write(&self, text: &str) {
        std::fs::create_dir_all(".omnis/test-saves").expect("the test directory");
        std::fs::write(&self.0, text).expect("the test file");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn read(s: &Scratch) -> (Prefs, Option<String>) {
    prefs::read(Path::new("."), &s.0)
}

#[test]
fn a_missing_file_is_the_first_start_the_defaults_with_no_note() {
    let s = Scratch::new("missing");
    assert_eq!(read(&s), (Prefs::default(), None));
    let d = Prefs::default();
    assert!(!d.reduced_motion && d.grid);
    assert_eq!(
        (d.quality, d.font, d.scale),
        (Quality::High, Face::BuiltIn, 100)
    );
}

#[test]
fn the_settings_written_read_back() {
    let s = Scratch::new("round");
    let p = Prefs {
        reduced_motion: true,
        grid: false,
        quality: Quality::Low,
        font: Face::Alegreya,
        scale: 150,
        level_on_step: LevelOnStep::Never,
        run_speed: 300,
        caps_run_lock: false,
        ..Prefs::default()
    };
    prefs::write(Path::new("."), &s.0, p).expect("written");
    assert_eq!(read(&s), (p, None));
}

#[test]
fn level_view_on_step_steps_through_its_three_choices_and_an_older_file_reads_as_the_default() {
    let s = Scratch::new("level");
    s.write("(reduced_motion: true)");
    assert_eq!(read(&s).0.level_on_step, LevelOnStep::Unlocked, "no key");
    s.write("(level_on_step: \"sideways\")");
    assert_eq!(
        read(&s).0.level_on_step,
        LevelOnStep::Unlocked,
        "an unknown word"
    );
    s.write("(level_on_step: \"always\")");
    assert_eq!(read(&s).0.level_on_step, LevelOnStep::Always);

    let data = common::data();
    let ctx = title_ctx(&data, Prefs::default());
    let mut forms = Forms::default();
    let level = ControlId::Setting(Field::Level);
    let mut seen = Vec::new();
    for _ in 0..3 {
        screen::apply(
            ScreenId::Settings,
            &ctx,
            &mut forms,
            level,
            &Payload::Right,
            0,
        )
        .expect("the choice steps");
        seen.push(forms.settings.expect("a draft").level_on_step);
    }
    assert_eq!(
        seen,
        [
            LevelOnStep::Always,
            LevelOnStep::Never,
            LevelOnStep::Unlocked
        ]
    );
    let shown = screen::content(ScreenId::Settings, &ctx, &forms);
    assert_eq!(
        shown.control(level).map(|c| c.label.clone()),
        Some("Level view on step".to_owned())
    );
}

#[test]
fn an_edited_file_keeps_what_it_can_unknown_keys_ignored_numbers_clamped() {
    let s = Scratch::new("edited");
    s.write("(scale: 333, colour: \"red\", font: \"inter\", quality: \"ultra\")");
    let (p, note) = read(&s);
    assert_eq!(note, None);
    assert_eq!(
        p,
        Prefs {
            scale: 200,
            font: Face::Inter,
            ..Prefs::default()
        }
    );
    s.write("(scale: 7)");
    assert_eq!(read(&s).0.scale, 50);
    s.write("(scale: 105)");
    assert_eq!(read(&s).0.scale, 110);
}

#[test]
fn a_file_that_cannot_be_read_gives_the_defaults_and_a_note() {
    let s = Scratch::new("malformed");
    s.write("((( not settings");
    let (p, note) = read(&s);
    assert_eq!(p, Prefs::default());
    assert!(
        note.is_some_and(|n| n.contains("not used")),
        "a note for the log"
    );
    let refused = prefs::read(Path::new("."), "../outside.ron");
    assert_eq!(refused.0, Prefs::default());
    assert!(refused.1.is_some(), "a path outside the tree is refused");
}

#[cfg(unix)]
#[test]
fn a_linked_settings_file_is_refused() {
    let target = Scratch::new("target");
    target.write("(scale: 150)");
    let link = Scratch::new("link");
    std::os::unix::fs::symlink(
        std::fs::canonicalize(&target.0).expect("the target"),
        &link.0,
    )
    .expect("a link");
    let (p, note) = read(&link);
    assert_eq!(p, Prefs::default());
    assert!(note.is_some(), "the link is refused with a note");
}

/// The settings screen's model at the title.
fn title_ctx(data: &omnis_sim::omnis_data::Data, prefs: Prefs) -> screen::Ctx<'_> {
    screen::Ctx {
        data,
        game: None,
        save: screen::Slot {
            path: "saves/none.ron",
            exists: false,
        },
        prefs,
        fits: omnis_vector::settings::SCALE_MAX,
        editing: None,
        playtest: false,
    }
}

#[test]
fn apply_is_dim_until_a_setting_changes_and_then_sends_the_draft() {
    let data = common::data();
    let ctx = title_ctx(&data, Prefs::default());
    let mut forms = Forms::default();
    let shown = screen::content(ScreenId::Settings, &ctx, &forms);
    assert_eq!(
        shown
            .control(ControlId::Apply)
            .and_then(|c| c.why_not.clone()),
        Some("nothing changed".to_owned())
    );
    let quality = ControlId::Setting(Field::Quality);
    screen::apply(
        ScreenId::Settings,
        &ctx,
        &mut forms,
        quality,
        &Payload::Left,
        0,
    )
    .expect("the quality steps");
    let scale = ControlId::Setting(Field::Scale);
    screen::apply(
        ScreenId::Settings,
        &ctx,
        &mut forms,
        scale,
        &Payload::Right,
        0,
    )
    .expect("the scale steps");
    let shown = screen::content(ScreenId::Settings, &ctx, &forms);
    assert_eq!(
        shown
            .control(ControlId::Apply)
            .and_then(|c| c.why_not.clone()),
        None
    );
    let effect = screen::apply(
        ScreenId::Settings,
        &ctx,
        &mut forms,
        ControlId::Apply,
        &Payload::Press,
        0,
    );
    assert_eq!(
        effect,
        Ok(Effect::Settings(Prefs {
            quality: Quality::Medium,
            scale: 110,
            ..Prefs::default()
        }))
    );
    // Back to the applied settings: nothing changed again.
    screen::apply(
        ScreenId::Settings,
        &ctx,
        &mut forms,
        quality,
        &Payload::Right,
        0,
    )
    .expect("on");
    screen::apply(
        ScreenId::Settings,
        &ctx,
        &mut forms,
        scale,
        &Payload::Left,
        0,
    )
    .expect("back");
    let shown = screen::content(ScreenId::Settings, &ctx, &forms);
    assert!(
        shown
            .control(ControlId::Apply)
            .is_some_and(|c| c.why_not.is_some())
    );
}

fn at_title(settings: &Scratch) -> App {
    shell(
        Config {
            settings: settings.0.clone(),
            ..config()
        },
        false,
    )
}

fn top(app: &App) -> Option<ScreenId> {
    let game = app.world().get_resource::<Session>().map(|s| &s.views);
    app.world().resource::<Screens>().nav.top(game)
}

fn current(app: &App) -> Prefs {
    app.world().resource::<Current>().0
}

#[test]
fn apply_on_the_title_s_settings_keeps_them_and_writes_the_file() {
    let s = Scratch::new("apply");
    let mut app = at_title(&s);
    app.update();
    press_ui(&mut app, Pressable(ControlId::Settings));
    assert_eq!(top(&app), Some(ScreenId::Settings));
    press_ui(&mut app, Arrow(ControlId::Setting(Field::Grid), false));
    press_ui(&mut app, Arrow(ControlId::Setting(Field::Motion), true));
    assert_eq!(current(&app), Prefs::default(), "nothing until Apply");
    press_ui(&mut app, Pressable(ControlId::Apply));
    let want = Prefs {
        grid: false,
        reduced_motion: true,
        ..Prefs::default()
    };
    assert_eq!(current(&app), want);
    assert_eq!(read(&s), (want, None), "the file holds them");
    assert_eq!(top(&app), Some(ScreenId::Settings), "the screen stays open");
    let message = app.world().resource::<Screens>().forms.message.clone();
    assert_eq!(
        message.map(|m| m.text),
        Some(format!("Settings saved to {}", s.0))
    );
}

#[test]
fn close_and_esc_drop_the_draft() {
    let s = Scratch::new("close");
    let mut app = at_title(&s);
    app.update();
    press_ui(&mut app, Pressable(ControlId::Settings));
    press_ui(&mut app, Arrow(ControlId::Setting(Field::Font), true));
    press_ui(&mut app, Pressable(ControlId::Close));
    assert_eq!(top(&app), Some(ScreenId::Title));
    assert_eq!(current(&app), Prefs::default());
    assert!(!Path::new(&s.0).exists(), "nothing written");
    press_ui(&mut app, Pressable(ControlId::Settings));
    assert_eq!(
        app.world().resource::<Screens>().forms.settings,
        None,
        "it reopens on the applied settings"
    );
    press_ui(&mut app, Arrow(ControlId::Setting(Field::Font), true));
    tap(&mut app, KeyCode::Escape);
    assert_eq!(top(&app), Some(ScreenId::Title), "Esc closes it");
    assert_eq!(current(&app), Prefs::default());
    assert_eq!(app.world().resource::<Screens>().forms.settings, None);
}

#[test]
fn the_pause_opens_the_settings_and_esc_returns_to_the_pause() {
    let s = Scratch::new("pause");
    let mut app = shell(
        Config {
            settings: s.0.clone(),
            ..config()
        },
        true,
    );
    app.update();
    tap(&mut app, KeyCode::Escape);
    assert_eq!(top(&app), Some(ScreenId::Pause));
    press_ui(&mut app, Pressable(ControlId::Settings));
    assert_eq!(top(&app), Some(ScreenId::Settings));
    let session = app.world().resource::<Session>();
    let nav = &app.world().resource::<Screens>().nav;
    assert!(nav.paused(Some(&session.views)), "the game waits");
    tap(&mut app, KeyCode::Escape);
    assert_eq!(top(&app), Some(ScreenId::Pause));
}

#[test]
fn quality_sets_the_bloom_on_every_camera() {
    let s = Scratch::new("quality");
    let mut app = at_title(&s);
    let camera = app
        .world_mut()
        .spawn((
            Hdr,
            Bloom {
                intensity: 0.25,
                ..Bloom::NATURAL
            },
        ))
        .id();
    app.update();
    let bloom = |app: &App| app.world().get::<Bloom>(camera).map(|b| b.intensity);
    let set = |app: &mut App, q: Quality| {
        app.world_mut().resource_mut::<Current>().0.quality = q;
        app.update();
    };
    assert_eq!(bloom(&app), Some(0.25), "high: today's look");
    set(&mut app, Quality::Medium);
    assert_eq!(bloom(&app), Some(0.15), "medium softens the bloom in place");
    set(&mut app, Quality::Low);
    assert_eq!(bloom(&app), None, "low: no bloom at all");
    set(&mut app, Quality::High);
    assert_eq!(bloom(&app), Some(0.25), "high puts it back");
    // A camera that appears later takes the preset too.
    let late = app
        .world_mut()
        .spawn((
            Hdr,
            Bloom {
                intensity: 0.9,
                ..Bloom::NATURAL
            },
        ))
        .id();
    app.update();
    assert_eq!(
        app.world().get::<Bloom>(late).map(|b| b.intensity),
        Some(0.25)
    );
}

#[test]
fn the_font_applied_dresses_every_text_and_text_that_comes_later() {
    use bevy::text::FontSource;
    use omnis_vector::shell::fonts::{INTER, handle};
    let s = Scratch::new("font");
    let mut app = at_title(&s);
    app.update();
    let faces = |app: &mut App| {
        let world = app.world_mut();
        let mut q = world.query::<&TextFont>();
        q.iter(world).map(|f| f.font.clone()).collect::<Vec<_>>()
    };
    assert!(!faces(&mut app).is_empty(), "the title has text");
    assert!(
        faces(&mut app)
            .iter()
            .all(|f| *f == FontSource::Handle(handle(Face::BuiltIn)))
    );
    press_ui(&mut app, Pressable(ControlId::Settings));
    press_ui(&mut app, Arrow(ControlId::Setting(Field::Font), true));
    press_ui(&mut app, Pressable(ControlId::Apply));
    assert_eq!(current(&app).font, Face::Inter);
    // Close: the title's text is built again, after the change.
    press_ui(&mut app, Pressable(ControlId::Close));
    app.update();
    let all = faces(&mut app);
    assert!(all.len() > 3);
    assert!(
        all.iter().all(|f| *f == FontSource::Handle(INTER)),
        "every text in Inter: {all:?}"
    );
}

#[test]
fn the_hidden_grid_drops_the_floor_and_ceiling_and_keeps_the_rest() {
    let session = Session::start(&config()).expect("a session");
    let map = session.views.position.map;
    let data = &session.data.maps[&map];
    let ground = omnis_vector::ground::Ground::from_map(data, omnis_sim::omnis_core::Level::GROUND);
    let lines = extract(
        data,
        map,
        omnis_sim::omnis_core::Level::GROUND,
        &session.world,
        &ground,
    );
    let grid = |k: SegKind| matches!(k, SegKind::Floor | SegKind::Ceiling);
    assert!(
        lines.iter().any(|l| grid(l.kind)),
        "the town has a floor grid"
    );
    let hidden: Vec<_> = lines.iter().filter(|l| l.kind.drawn(false)).collect();
    assert!(hidden.iter().all(|l| !grid(l.kind)));
    assert_eq!(
        hidden.len(),
        lines.iter().filter(|l| !grid(l.kind)).count(),
        "every wall, door and block stays"
    );
    assert!(
        lines.iter().all(|l| l.kind.drawn(true)),
        "shown: everything"
    );
}

#[test]
fn a_scale_larger_than_the_window_holds_says_how_far_it_fits() {
    let data = common::data();
    let mut ctx = title_ctx(&data, Prefs::default());
    ctx.fits = 120;
    let mut forms = Forms::default();
    forms.settings = Some(Prefs {
        scale: 150,
        ..Prefs::default()
    });
    let note = |forms: &Forms| {
        let shown = screen::content(ScreenId::Settings, &ctx, forms);
        let row = shown.panels[0]
            .rows
            .iter()
            .find(|r| {
                r.controls
                    .iter()
                    .any(|c| c.id == ControlId::Setting(Field::Scale))
            })
            .expect("the scale's row")
            .clone();
        row.after.first().map(|s| s.text.clone())
    };
    assert_eq!(note(&forms), Some("120% fits this window".to_owned()));
    forms.settings = Some(Prefs {
        scale: 120,
        ..Prefs::default()
    });
    assert_eq!(note(&forms), None);
}

/// The run's speed is one of those offered and the lock's switch a plain yes or no: an older
/// file has the defaults, a speed not offered is the default, and the two rows step.
#[test]
fn the_run_s_speed_and_lock_read_leniently_and_step_on_the_screen() {
    use omnis_vector::settings::RUN_SPEEDS;
    let s = Scratch::new("run");
    s.write("(reduced_motion: true)");
    let old = read(&s).0;
    assert_eq!((old.run_speed, old.caps_run_lock), (200, true), "no keys");
    s.write("(run_speed: 175, caps_run_lock: false)");
    let odd = read(&s).0;
    assert_eq!(
        (odd.run_speed, odd.caps_run_lock),
        (200, false),
        "175 is not offered"
    );
    s.write("(run_speed: 400)");
    assert_eq!(read(&s).0.run_speed, 400);

    let data = common::data();
    let ctx = title_ctx(&data, Prefs::default());
    let mut forms = Forms::default();
    let mut press = |field, payload: &Payload| {
        screen::apply(
            ScreenId::Settings,
            &ctx,
            &mut forms,
            ControlId::Setting(field),
            payload,
            0,
        )
        .expect("the choice steps");
        forms.settings.expect("a draft")
    };
    let mut seen = Vec::new();
    for _ in 0..RUN_SPEEDS.len() {
        seen.push(press(Field::RunSpeed, &Payload::Right).run_speed);
    }
    assert_eq!(seen, [300, 400, 150, 200], "round, from the default");
    assert_eq!(press(Field::RunSpeed, &Payload::Left).run_speed, 150);
    assert!(!press(Field::RunLock, &Payload::Right).caps_run_lock);
    assert!(press(Field::RunLock, &Payload::Right).caps_run_lock);
}

mod keys {
    //! The settings' sections and the keys (owner, 2026-11-27; `tasks/plans/standard-controls.md`
    //! step 5): a row for every control, a key taken by a press, a clash refused and named, Esc
    //! ending the wait, the button again clearing, Defaults, and the file.

    use super::*;
    use omnis_vector::bindings::{Bindings, Control, Key};
    use omnis_vector::screen::Span;
    use omnis_vector::screen::settings::{WAITING, take_key};

    fn shown(ctx: &screen::Ctx, forms: &Forms) -> screen::Screen {
        screen::content(ScreenId::Settings, ctx, forms)
    }

    fn press(ctx: &screen::Ctx, forms: &mut Forms, control: ControlId) -> Effect {
        screen::apply(ScreenId::Settings, ctx, forms, control, &Payload::Press, 0).expect("live")
    }

    fn label(screen: &screen::Screen, control: ControlId) -> String {
        screen
            .control(control)
            .expect("on the screen")
            .label
            .clone()
    }

    fn drafted(forms: &Forms) -> Bindings {
        forms.settings.map_or_else(Bindings::default, |d| d.keys)
    }

    const CAMP: ControlId = ControlId::Rebind(Control::Camp, 0);

    #[test]
    fn the_screen_has_its_sections_and_a_row_of_two_keys_for_every_control() {
        let data = common::data();
        let ctx = title_ctx(&data, Prefs::default());
        let screen = shown(&ctx, &Forms::default());
        assert_eq!(screen.panels.len(), 2);
        let heads = |p: usize| -> Vec<String> {
            (screen.panels[p].rows.iter())
                .filter(|r| r.controls.is_empty())
                .filter_map(|r| r.spans.first())
                .filter(|s| s.role == omnis_vector::style::Role::Title)
                .map(|s| s.text.clone())
                .collect()
        };
        assert_eq!(heads(0), ["DISPLAY", "GAMEPLAY"]);
        assert_eq!(heads(1), ["KEYS"]);
        // What stands under which heading, in order.
        let ids: Vec<ControlId> = (screen.panels[0].rows.iter())
            .flat_map(|r| r.controls.iter().map(|c| c.id))
            .collect();
        let field = ControlId::Setting;
        assert_eq!(
            ids,
            [
                field(Field::Motion),
                field(Field::Grid),
                field(Field::Quality),
                field(Field::Font),
                field(Field::Scale),
                field(Field::RunSpeed),
                field(Field::RunLock),
                field(Field::Level),
                field(Field::FindFade),
                ControlId::Apply,
                ControlId::Close,
            ]
        );
        let gameplay = (screen.panels[0].rows.iter())
            .position(|r| r.spans.first().is_some_and(|s| s.text == "GAMEPLAY"))
            .unwrap();
        assert_eq!(
            screen.panels[0].rows[gameplay + 1].controls[0].id,
            field(Field::RunSpeed),
            "the run is gameplay"
        );
        // A row for every control: its name, then its two keys.
        let rows: Vec<&screen::Row> = (screen.panels[1].rows.iter())
            .filter(|r| r.controls.len() == 2)
            .collect();
        assert_eq!(rows.len(), Control::ALL.len());
        for (row, control) in rows.iter().zip(Control::ALL) {
            assert_eq!(row.spans[0].text, control.label());
            assert!(row.aligned);
            for slot in 0..2u8 {
                let c = &row.controls[usize::from(slot)];
                assert_eq!(c.id, ControlId::Rebind(control, slot));
                let key = control.defaults()[usize::from(slot)];
                assert_eq!(c.label, key.map_or("none", Key::name));
                assert!(c.label.is_ascii());
            }
        }
        assert_eq!(label(&screen, ControlId::Rebind(Control::Forward, 0)), "W");
        assert_eq!(label(&screen, ControlId::Rebind(Control::Forward, 1)), "Up");
        assert_eq!(
            label(&screen, ControlId::Rebind(Control::Actions, 0)),
            "none"
        );
        let defaults = screen.control(ControlId::KeyDefaults).expect("Defaults");
        assert_eq!(defaults.why_not.as_deref(), Some("these are the defaults"));
    }

    #[test]
    fn a_key_s_button_waits_and_the_next_key_is_its_until_apply_only_a_draft() {
        let data = common::data();
        let ctx = title_ctx(&data, Prefs::default());
        let mut forms = Forms::default();
        assert!(!take_key(ctx.prefs, &mut forms, Some(Key::Letter(b'T'))));
        assert_eq!(forms.settings, None, "no key waits: nothing is taken");

        assert_eq!(press(&ctx, &mut forms, CAMP), Effect::None);
        assert_eq!(forms.rebind, Some((Control::Camp, 0)));
        let screen = shown(&ctx, &forms);
        assert_eq!(label(&screen, CAMP), WAITING);
        assert_eq!(
            label(&screen, ControlId::Rebind(Control::Camp, 1)),
            "none",
            "only the one that was pressed waits"
        );
        assert_eq!(label(&screen, ControlId::Rebind(Control::Log, 0)), "L");

        assert!(take_key(ctx.prefs, &mut forms, Some(Key::Letter(b'T'))));
        assert_eq!(forms.rebind, None);
        assert_eq!(
            drafted(&forms).keys(Control::Camp),
            [Some(Key::Letter(b'T')), None]
        );
        let screen = shown(&ctx, &forms);
        assert_eq!(label(&screen, CAMP), "T");
        assert_eq!(screen.control(ControlId::Apply).unwrap().why_not, None);
        assert_eq!(
            screen.control(ControlId::KeyDefaults).unwrap().why_not,
            None
        );
        // The second key of a control, beside the first.
        press(&ctx, &mut forms, ControlId::Rebind(Control::Camp, 1));
        assert!(take_key(ctx.prefs, &mut forms, Some(Key::Tab)));
        assert_eq!(
            drafted(&forms).keys(Control::Camp),
            [Some(Key::Letter(b'T')), Some(Key::Tab)]
        );
        let want = Prefs {
            keys: drafted(&forms),
            ..Prefs::default()
        };
        assert_eq!(
            press(&ctx, &mut forms, ControlId::Apply),
            Effect::Settings(want)
        );
    }

    #[test]
    fn a_key_another_control_has_is_refused_and_that_control_named() {
        let data = common::data();
        let ctx = title_ctx(&data, Prefs::default());
        let mut forms = Forms::default();
        press(&ctx, &mut forms, CAMP);
        assert!(take_key(ctx.prefs, &mut forms, Some(Key::Letter(b'R'))));
        assert_eq!(forms.rebind, None, "the wait is over");
        assert_eq!(drafted(&forms), Bindings::default(), "nothing changed");
        assert_eq!(
            forms.message,
            Some(Span::alert("R is the key of Interact: not changed"))
        );
        // The refusal is said on the screen and goes when a key is asked again.
        assert_eq!(shown(&ctx, &forms).message, forms.message);
        press(&ctx, &mut forms, CAMP);
        assert_eq!(forms.message, None);
        // Against the draft, not the applied table: R was given up, so Camp may have it.
        press(&ctx, &mut forms, ControlId::Rebind(Control::Interact, 0));
        assert!(take_key(ctx.prefs, &mut forms, Some(Key::Letter(b'F'))));
        press(&ctx, &mut forms, CAMP);
        assert!(take_key(ctx.prefs, &mut forms, Some(Key::Letter(b'R'))));
        assert_eq!(forms.message, None);
        assert_eq!(
            drafted(&forms).control_of(Key::Letter(b'R')),
            Some(Control::Camp)
        );
    }

    #[test]
    fn esc_ends_the_wait_the_button_again_clears_and_another_control_ends_it() {
        let data = common::data();
        let ctx = title_ctx(&data, Prefs::default());
        let mut forms = Forms::default();
        press(&ctx, &mut forms, CAMP);
        assert!(take_key(ctx.prefs, &mut forms, None), "Esc");
        assert_eq!((forms.rebind, forms.settings), (None, None));

        // Another setting used while a key waits: the wait is over, and that setting stepped.
        press(&ctx, &mut forms, CAMP);
        press(&ctx, &mut forms, ControlId::Setting(Field::Grid));
        assert_eq!(forms.rebind, None);
        assert!(!forms.settings.expect("a draft").grid);
        assert_eq!(drafted(&forms), Bindings::default());
        // Another key's button: that one waits instead.
        press(&ctx, &mut forms, CAMP);
        press(&ctx, &mut forms, ControlId::Rebind(Control::Log, 0));
        assert_eq!(forms.rebind, Some((Control::Log, 0)));
        assert_eq!(drafted(&forms), Bindings::default());
        assert!(take_key(ctx.prefs, &mut forms, None));

        // The waiting button pressed again: the control goes without that key.
        press(&ctx, &mut forms, CAMP);
        press(&ctx, &mut forms, CAMP);
        assert_eq!(forms.rebind, None);
        assert_eq!(drafted(&forms).keys(Control::Camp), [None, None]);
        assert_eq!(label(&shown(&ctx, &forms), CAMP), "none");
        assert_eq!(
            drafted(&forms).keys(Control::Log),
            Control::Log.defaults(),
            "only that key"
        );
    }

    #[test]
    fn defaults_gives_every_key_back() {
        let data = common::data();
        let mut keys = Bindings::default();
        keys.rebind(Control::Camp, 0, Some(Key::Letter(b'T')))
            .unwrap();
        let applied = Prefs {
            keys,
            grid: false,
            ..Prefs::default()
        };
        let ctx = title_ctx(&data, applied);
        let mut forms = Forms::default();
        let screen = shown(&ctx, &forms);
        assert_eq!(label(&screen, CAMP), "T", "the applied table is shown");
        assert_eq!(
            screen.control(ControlId::KeyDefaults).unwrap().why_not,
            None
        );
        press(&ctx, &mut forms, CAMP);
        assert_eq!(
            press(&ctx, &mut forms, ControlId::KeyDefaults),
            Effect::None
        );
        assert_eq!(forms.rebind, None);
        let d = forms.settings.expect("a draft");
        assert_eq!(d.keys, Bindings::default());
        assert!(!d.grid, "the other settings are left");
        assert_eq!(
            shown(&ctx, &forms)
                .control(ControlId::Apply)
                .unwrap()
                .why_not,
            None
        );
    }

    #[test]
    fn the_keys_are_kept_in_the_file_and_an_edited_file_reads_leniently() {
        let s = Scratch::new("keys");
        let mut keys = Bindings::default();
        keys.rebind(Control::Camp, 0, Some(Key::Letter(b'T')))
            .unwrap();
        keys.rebind(Control::Jump, 0, None).unwrap();
        let p = Prefs {
            keys,
            ..Prefs::default()
        };
        prefs::write(Path::new("."), &s.0, p).expect("written");
        let text = std::fs::read_to_string(&s.0).unwrap();
        assert!(
            text.contains("\"camp\"") && text.contains("\"T\""),
            "{text}"
        );
        assert!(
            !text.contains("\"forward\""),
            "defaults are not written: {text}"
        );
        assert_eq!(read(&s), (p, None));

        // An older file has no keys: the defaults.
        s.write("(scale: 120)");
        assert_eq!(read(&s).0.keys, Bindings::default());
        // A name that is no key and a clash each fall back; the rest of the file is kept.
        s.write(
            r#"(scale: 120, keys: {"camp": ["Esc"], "interact": ["F"], "log": ["F"], "fly": ["Z"]})"#,
        );
        let (odd, note) = read(&s);
        assert_eq!(note, None);
        assert_eq!(odd.scale, 120);
        assert_eq!(odd.keys.keys(Control::Camp), Control::Camp.defaults());
        assert_eq!(
            odd.keys.control_of(Key::Letter(b'F')),
            Some(Control::Interact)
        );
        assert_eq!(odd.keys.keys(Control::Log), Control::Log.defaults());
    }

    #[test]
    fn a_waiting_key_is_dropped_with_the_draft_when_another_screen_is_on_top() {
        let mut forms = Forms::default();
        forms.shown(Some(ScreenId::Settings), None);
        forms.rebind = Some((Control::Camp, 0));
        forms.settings = Some(Prefs::default());
        forms.shown(Some(ScreenId::Settings), None);
        assert!(forms.rebind.is_some(), "the same screen keeps it");
        forms.shown(Some(ScreenId::Pause), None);
        assert_eq!((forms.rebind, forms.settings), (None, None));
    }

    fn in_game(settings: &Scratch) -> App {
        let mut app = shell(
            Config {
                settings: settings.0.clone(),
                ..config()
            },
            true,
        );
        app.update();
        tap(&mut app, KeyCode::Escape);
        press_ui(&mut app, Pressable(ControlId::Settings));
        assert_eq!(top(&app), Some(ScreenId::Settings));
        app
    }

    fn waiting(app: &App) -> Option<(Control, u8)> {
        app.world().resource::<Screens>().forms.rebind
    }

    fn texts(app: &mut App) -> Vec<String> {
        let world = app.world_mut();
        let mut q = world.query::<&Text>();
        q.iter(world).map(|t| t.0.clone()).collect()
    }

    #[test]
    fn a_key_pressed_while_one_waits_is_taken_and_after_apply_it_is_the_control_s() {
        let s = Scratch::new("rebind");
        let mut app = in_game(&s);
        press_ui(&mut app, Pressable(CAMP));
        assert_eq!(waiting(&app), Some((Control::Camp, 0)));
        assert!(texts(&mut app).iter().any(|t| t == WAITING));
        tap(&mut app, KeyCode::KeyT);
        assert_eq!(waiting(&app), None);
        assert_eq!(top(&app), Some(ScreenId::Settings));
        assert_eq!(
            current(&app).keys,
            Bindings::default(),
            "a draft until Apply"
        );
        // Space and Enter are keys like any other, whatever the button under the pointer.
        press_ui(&mut app, Pressable(ControlId::Rebind(Control::Log, 0)));
        tap(&mut app, KeyCode::Enter);
        assert_eq!(waiting(&app), None);
        press_ui(&mut app, Pressable(ControlId::Apply));
        let keys = current(&app).keys;
        assert_eq!(keys.keys(Control::Camp), [Some(Key::Letter(b'T')), None]);
        assert_eq!(keys.keys(Control::Log), [Some(Key::Enter), None]);
        assert_eq!(read(&s).0.keys, keys, "the file holds them");

        // Back in the game: the button says T, T opens the camp and C does not.
        tap(&mut app, KeyCode::Escape);
        tap(&mut app, KeyCode::Escape);
        assert_eq!(top(&app), None);
        app.update();
        let labels = texts(&mut app);
        assert!(labels.iter().any(|t| t == "Camp  T"), "{labels:?}");
        assert!(!labels.iter().any(|t| t == "Camp  C"));
        tap(&mut app, KeyCode::KeyC);
        assert_eq!(top(&app), None, "C is no key now");
        tap(&mut app, KeyCode::KeyT);
        assert_eq!(top(&app), Some(ScreenId::Camp));
    }

    #[test]
    fn esc_while_a_key_waits_only_ends_the_wait_and_a_clash_is_said() {
        let s = Scratch::new("wait");
        let mut app = in_game(&s);
        press_ui(&mut app, Pressable(CAMP));
        tap(&mut app, KeyCode::Escape);
        assert_eq!(waiting(&app), None);
        assert_eq!(top(&app), Some(ScreenId::Settings), "the screen stays");
        // The debug panel's key is a key like any other while one waits: refused as a clash.
        press_ui(&mut app, Pressable(CAMP));
        tap(&mut app, KeyCode::Backquote);
        assert_eq!(top(&app), Some(ScreenId::Settings));
        let forms = &app.world().resource::<Screens>().forms;
        assert_eq!(
            forms.message.as_ref().map(|m| m.text.as_str()),
            Some("` is the key of Debug panel: not changed")
        );
        assert_eq!(forms.settings.map(|d| d.keys), None);
        // A key no control may have (a number) is not taken, and the wait goes on.
        press_ui(&mut app, Pressable(CAMP));
        tap(&mut app, KeyCode::Digit4);
        assert_eq!(waiting(&app), Some((Control::Camp, 0)));
        // Closed while a key waits and opened again: none waits.
        press_ui(&mut app, Pressable(ControlId::Close));
        assert_eq!(top(&app), Some(ScreenId::Pause));
        press_ui(&mut app, Pressable(ControlId::Settings));
        assert_eq!(waiting(&app), None);
        // With no key waiting Esc closes the screen as ever.
        tap(&mut app, KeyCode::Escape);
        assert_eq!(top(&app), Some(ScreenId::Pause));
        assert!(!Path::new(&s.0).exists(), "nothing written");
    }
}

/// How long a find's message box is shown (owner, 2026-12-01): never unless the player says, an
/// older file reads as never, a time not offered is never, and the row steps through the times.
#[test]
fn the_find_messages_fade_is_never_by_default_reads_leniently_and_steps() {
    use omnis_vector::screen::settings::fade_word;
    use omnis_vector::settings::FIND_FADES;
    assert_eq!(Prefs::default().find_fade, 0);
    let s = Scratch::new("find-fade");
    s.write("(reduced_motion: true)");
    assert_eq!(read(&s).0.find_fade, 0, "an older file");
    s.write("(find_fade: 7)");
    assert_eq!(read(&s).0.find_fade, 0, "7 is not offered");
    s.write("(find_fade: 20)");
    assert_eq!(read(&s).0.find_fade, 20);
    let words: Vec<String> = FIND_FADES.iter().map(|s| fade_word(*s)).collect();
    assert_eq!(words, ["never", "5 s", "10 s", "20 s", "30 s"]);

    let data = common::data();
    let ctx = title_ctx(&data, Prefs::default());
    let mut forms = Forms::default();
    let mut press = |payload: &Payload| {
        let id = ControlId::Setting(Field::FindFade);
        screen::apply(ScreenId::Settings, &ctx, &mut forms, id, payload, 0).expect("it steps");
        forms.settings.expect("a draft").find_fade
    };
    let seen: Vec<u16> = (0..FIND_FADES.len())
        .map(|_| press(&Payload::Right))
        .collect();
    assert_eq!(seen, [5, 10, 20, 30, 0], "round, from never");
    assert_eq!(press(&Payload::Left), 30);
    // The row shows the draft's time, and the applied time is written and read back.
    let shown = screen::content(ScreenId::Settings, &ctx, &forms);
    let row = (shown.panels[0].rows.iter())
        .flat_map(|r| r.controls.iter())
        .find(|c| c.id == ControlId::Setting(Field::FindFade))
        .expect("the row");
    match &row.kind {
        screen::Kind::Choice { options, at } => assert_eq!(options[*at], "30 s"),
        other => panic!("a choice: {other:?}"),
    }
    let p = Prefs {
        find_fade: 20,
        ..Prefs::default()
    };
    prefs::write(Path::new("."), &s.0, p).expect("written");
    assert_eq!(read(&s).0.find_fade, 20);
}
