//! The on-screen buttons: every action has one, and the keys are shortcuts for them
//! (presentation-ARCHITECTURE.md §8). Headless-safe: the buttons are plain UI nodes whose `Hovered`
//! and `Pressed` a test can set.

use super::VectorSet;
use super::movement::Intent;
use super::screen::Screens;
use super::session::Session;
use super::theme::{Edge, Ink, Theme, edge, fill, ink};
use crate::bindings::{Bindings, Control as Bind};
use crate::screen::ScreenId;
use crate::style::Role;
use bevy::picking::events::{PointerCancel, PointerDragEnd, PointerPress, PointerRelease};
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::ui::Pressed;
use core::f32::consts::FRAC_PI_2;

/// What a button does.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Walk forward while held.
    Forward,
    /// Walk back while held.
    Back,
    /// Sidestep left while held.
    StrafeLeft,
    /// Sidestep right while held.
    StrafeRight,
    /// Turn a quarter to the left.
    TurnLeft,
    /// Turn a quarter to the right.
    TurnRight,
    /// Return the view to level (M8.5 step 4b).
    Level,
    /// Open or close the camp: rest on the road.
    Camp,
    /// Open or close the action menu for the square.
    Actions,
    /// Open the full log (owner, 2026-10-17); Esc or its Close shuts it, as the buttons rest
    /// under a screen that pauses.
    Log,
    /// Open the pause: save, load, the log, leave.
    Menu,
    /// Lock the run on, or off (owner, 2026-11-27): the mouse's way to run.
    Run,
    /// A hop of the view.
    Jump,
}

impl Action {
    /// The button's words and the control whose key it names; the menu's key is fixed.
    #[must_use]
    pub const fn names(self) -> (&'static str, Option<Bind>) {
        match self {
            Action::Forward => ("Forward", Some(Bind::Forward)),
            Action::Back => ("Back", Some(Bind::Back)),
            Action::StrafeLeft => ("Left", Some(Bind::StrafeLeft)),
            Action::StrafeRight => ("Right", Some(Bind::StrafeRight)),
            Action::TurnLeft => ("Turn left", Some(Bind::QuarterLeft)),
            Action::TurnRight => ("Turn right", Some(Bind::QuarterRight)),
            Action::Level => ("Level", Some(Bind::Level)),
            Action::Camp => ("Camp", Some(Bind::Camp)),
            Action::Actions => ("Actions", Some(Bind::Actions)),
            Action::Log => ("Log", Some(Bind::Log)),
            Action::Menu => ("Menu  Esc", None),
            Action::Run => ("Run", Some(Bind::Run)),
            Action::Jump => ("Jump", Some(Bind::Jump)),
        }
    }

    /// The button's label, naming its key as `keys` has it: "Camp  C", and the words alone for
    /// a control with no key.
    #[must_use]
    pub fn label(self, keys: &Bindings) -> String {
        match self.names() {
            (words, Some(control)) => keys.hinted(words, control),
            (words, None) => words.to_owned(),
        }
    }

    /// Whether the action lasts while the button is held, rather than firing once a press.
    #[must_use]
    pub const fn held(self) -> bool {
        matches!(
            self,
            Action::Forward | Action::Back | Action::StrafeLeft | Action::StrafeRight
        )
    }
}

/// The movement pad's rows, top to bottom, bottom left.
const PAD: [&[Action]; 3] = [
    &[Action::Run, Action::Jump],
    &[Action::TurnLeft, Action::Forward, Action::TurnRight],
    &[Action::StrafeLeft, Action::Back, Action::StrafeRight],
];

/// The other actions, bottom right, away from the pad, in rows of three at most so the two groups
/// fit side by side at 1280 pixels wide (owner, 2026-10-17: a fifth button, the full log, made one
/// row of five meet the pad there): levelling the view and the full log above; the camp, the
/// square's actions and the menu (the pause: save, load, quitting) below, flush right.
const SIDE: [&[Action]; 2] = [
    &[Action::Level, Action::Log],
    &[Action::Camp, Action::Actions, Action::Menu],
];

/// The most buttons a row of `corner`'s group holds: at most three each, about 490 pixels, so
/// the two groups and their margins take about 1,030 of the narrowest window's 1,280.
#[must_use]
pub fn widest_row(corner: Corner) -> usize {
    let rows: &[&[Action]] = match corner {
        Corner::Left => &PAD,
        Corner::Right => &SIDE,
    };
    rows.iter().map(|r| r.len()).max().unwrap_or(0)
}

/// A live control: a node the pointer can press. It carries the pointer's state as Bevy's own
/// components, `Hovered` (kept by Bevy's picking) and `Pressed` (kept here, below), and a dim
/// control is one without it. Not Bevy's `ui_widgets::Button`: that one is pressed by any mouse
/// button, and here the right button is the action key and the editor's pick.
#[derive(Component, Clone, Copy, Debug, Default)]
#[require(Hovered)]
pub struct Control;

/// What makes a node a live control. Every pressable node takes this and nothing else.
#[must_use]
pub fn pressable() -> impl Bundle {
    Control
}

/// What a dim control loses (`pressable` taken back).
pub type Unpressable = (Control, Hovered, Pressed);

/// The controls pressed this frame: a press acts once, as the button goes down.
pub type Pressing = Added<Pressed>;

/// The pointer's state on every live control, for `over_control`.
pub type Over<'w, 's> = Query<'w, 's, (&'static Hovered, Has<Pressed>), With<Control>>;

/// Whether the pointer is on a live control or holds one down: a click there is the control's,
/// not the view's or the plan's.
#[must_use]
pub fn over_control(controls: &Over) -> bool {
    controls
        .iter()
        .any(|(hovered, pressed)| hovered.get() || pressed)
}

/// The left button goes down on a control: it is pressed until the button comes up, the drag
/// ends or the pointer is lost. The press stops here, so a control inside another is the one
/// pressed.
fn pointer_down(
    mut press: On<PointerPress>,
    controls: Query<Has<Pressed>, With<Control>>,
    mut commands: Commands,
) {
    if let Ok(pressed) = controls.get(press.entity) {
        press.propagate(false);
        if press.button == PointerButton::Primary && !pressed {
            commands.entity(press.entity).insert(Pressed);
        }
    }
}

fn pointer_up(
    mut release: On<PointerRelease>,
    controls: Query<(), With<Control>>,
    mut commands: Commands,
) {
    if controls.contains(release.entity) {
        release.propagate(false);
        if release.button == PointerButton::Primary {
            commands.entity(release.entity).remove::<Pressed>();
        }
    }
}

fn drag_end(
    mut end: On<PointerDragEnd>,
    controls: Query<(), With<Control>>,
    mut commands: Commands,
) {
    if controls.contains(end.entity) {
        end.propagate(false);
        if end.button == PointerButton::Primary {
            commands.entity(end.entity).remove::<Pressed>();
        }
    }
}

fn pointer_lost(
    mut cancel: On<PointerCancel>,
    controls: Query<(), With<Control>>,
    mut commands: Commands,
) {
    if controls.contains(cancel.entity) {
        cancel.propagate(false);
        commands.entity(cancel.entity).remove::<Pressed>();
    }
}

/// The left button comes up: every control is let go, wherever the pointer is by then. The
/// pointer's own release reaches only what lies under it, and a button that opened a screen
/// over itself (Menu, the log, a modal's Finish) lies under nothing: it stayed pressed, and a
/// pressed control takes the view's and the plan's clicks (the owner's report, 2026-11-12). At
/// the frame's end, so a press and its release in one frame are still a press.
fn button_up(
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    held: Query<Entity, (With<Control>, With<Pressed>)>,
    mut commands: Commands,
) {
    if mouse.is_some_and(|m| m.just_released(MouseButton::Left)) {
        for control in &held {
            commands.entity(control).remove::<Pressed>();
        }
    }
}

/// The movement pad, bottom left, and the other actions, bottom right.
pub struct ControlsPlugin;

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(pointer_down)
            .add_observer(pointer_up)
            .add_observer(drag_end)
            .add_observer(pointer_lost)
            .add_systems(PostUpdate, button_up)
            .add_systems(Startup, (spawn, super::notice::spawn))
            .add_systems(
                Update,
                (press, shade, super::notice::close).in_set(VectorSet::Input),
            )
            .add_systems(
                Update,
                (super::notice::paint, light, relabel).in_set(VectorSet::Screens),
            );
    }
}

/// A button: a bordered box with a label, carrying `marker`. A disabled one is drawn dim and
/// takes no clicks (it is no `Control`), so what cannot be done is still shown.
pub fn button(parent: &mut ChildSpawnerCommands, label: &str, marker: impl Bundle, enabled: bool) {
    let role = if enabled { Role::Interface } else { Role::Dim };
    let mut entity = parent.spawn((
        marker,
        Node {
            min_width: Val::Px(150.0),
            height: Val::Px(34.0),
            padding: UiRect::horizontal(Val::Px(10.0)),
            border: UiRect::all(Val::Px(1.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        edge(role),
        fill(0),
    ));
    if enabled {
        entity.insert(pressable());
    }
    entity.with_children(|b| {
        b.spawn((
            Text::new(label),
            TextFont {
                font_size: FontSize::Px(16.0),
                ..default()
            },
            ink(role),
        ));
    });
}

/// Which bottom corner a group of buttons sits in.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    /// Bottom left: the movement pad.
    Left,
    /// Bottom right: the view, the log, the camp, actions, the menu.
    Right,
}

fn spawn(mut commands: Commands, current: Option<Res<super::settings::Current>>) {
    let keys = current.map(|c| c.0.keys).unwrap_or_default();
    group(&mut commands, Corner::Left, &PAD, &keys);
    group(&mut commands, Corner::Right, &SIDE, &keys);
}

/// A button says its key as the table has it now: rewritten when the settings change.
fn relabel(
    current: Option<Res<super::settings::Current>>,
    buttons: Query<(&Action, &Children)>,
    mut texts: Query<&mut Text>,
) {
    let Some(current) = current.filter(|c| c.is_changed()) else {
        return;
    };
    for (action, children) in &buttons {
        let label = action.label(&current.0.keys);
        for child in children {
            if let Ok(mut text) = texts.get_mut(*child)
                && text.0 != label
            {
                text.0 = label.clone();
            }
        }
    }
}

/// A block of button rows anchored 16 pixels from a bottom corner.
fn group(commands: &mut Commands, corner: Corner, rows: &[&[Action]], keys: &Bindings) {
    let (left, right, align) = match corner {
        Corner::Left => (Val::Px(16.0), Val::Auto, AlignItems::FlexStart),
        // Shorter rows sit flush right, over the menu.
        Corner::Right => (Val::Auto, Val::Px(16.0), AlignItems::FlexEnd),
    };
    commands
        .spawn((
            corner,
            Node {
                position_type: PositionType::Absolute,
                left,
                right,
                bottom: Val::Px(16.0),
                flex_direction: FlexDirection::Column,
                align_items: align,
                row_gap: Val::Px(6.0),
                ..default()
            },
        ))
        .with_children(|block| {
            for &row in rows {
                block
                    .spawn(Node {
                        column_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|r| {
                        for &action in row {
                            button(r, &action.label(keys), action, true);
                        }
                    });
            }
        });
}

/// Held buttons add motion every frame they are down; the others fire once per press.
fn press(
    buttons: Query<(Ref<Pressed>, &Action)>,
    mut intent: ResMut<Intent>,
    session: Res<Session>,
    mut screens: ResMut<Screens>,
) {
    for (pressed, &action) in &buttons {
        if action.held() {
            let motion = &mut intent.motion;
            match action {
                Action::Forward => motion.forward = (motion.forward + 1.0).min(1.0),
                Action::Back => motion.forward = (motion.forward - 1.0).max(-1.0),
                Action::StrafeLeft => motion.strafe = (motion.strafe - 1.0).max(-1.0),
                _ => motion.strafe = (motion.strafe + 1.0).min(1.0),
            }
            continue;
        }
        if !pressed.is_added() {
            continue;
        }
        match action {
            Action::TurnLeft => intent.pending_turn += FRAC_PI_2,
            Action::TurnRight => intent.pending_turn -= FRAC_PI_2,
            Action::Level => intent.level = true,
            Action::Run => intent.run_lock = !intent.run_lock,
            Action::Jump => intent.jump = true,
            Action::Camp => screens.nav.toggle(ScreenId::Camp, Some(&session.views)),
            Action::Actions => screens.nav.toggle(ScreenId::Actions, Some(&session.views)),
            Action::Log => screens.nav.toggle(ScreenId::Log, Some(&session.views)),
            Action::Menu => screens.nav.open(ScreenId::Pause, Some(&session.views)),
            _ => {}
        }
    }
}

/// Light the Camp button while the world allows a camp (exploring, outside a service and a
/// fight; the retired client's tool bar), and dim it otherwise: a dim button takes no clicks.
fn light(
    mut commands: Commands,
    session: Option<Res<Session>>,
    screens: Res<Screens>,
    buttons: Query<(Entity, &Action, Has<Control>, &Children)>,
    mut borders: Query<&mut Edge>,
    mut texts: Query<&mut Ink>,
) {
    let views = session.as_deref().map(|s| &s.views);
    let live = views.is_some() && screens.nav.allowed(ScreenId::Camp, views);
    for (entity, &action, lit, children) in &buttons {
        if action != Action::Camp || lit == live {
            continue;
        }
        let role = if live { Role::Interface } else { Role::Dim };
        if live {
            commands.entity(entity).insert(pressable());
        } else {
            // The pointer cannot press it (`button` draws a disabled one the same way).
            commands.entity(entity).remove::<Unpressable>();
        }
        if let Ok(mut border) = borders.get_mut(entity) {
            border.0 = role;
        }
        for &child in children {
            if let Ok(mut text) = texts.get_mut(child) {
                text.0 = role;
            }
        }
    }
}

/// What `shade` reads of a control: the pointer's state on it and the background it paints.
type Shaded<'a> = (
    Entity,
    Ref<'a, Hovered>,
    Option<Ref<'a, Pressed>>,
    &'a mut BackgroundColor,
);

/// A button's background follows the pointer: at rest, hovered, pressed, painted when either
/// changes (and as the button is made). Run while a game plays (this plugin) and while the
/// editor is open (`shell/editor.rs`), which has no game.
pub(super) fn shade(
    theme: Res<Theme>,
    mut buttons: Query<Shaded, With<Control>>,
    mut released: RemovedComponents<Pressed>,
) {
    let released: Vec<Entity> = released.read().collect();
    for (entity, hovered, pressed, mut colour) in &mut buttons {
        let moved = hovered.is_changed()
            || pressed.as_ref().is_some_and(Ref::is_added)
            || released.contains(&entity);
        if !moved {
            continue;
        }
        colour.0 = match (pressed.is_some(), hovered.get()) {
            (true, _) => theme.shade(2),
            (false, true) => theme.shade(1),
            (false, false) => theme.shade(0),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Resource, Default)]
    struct Presses(usize);

    fn count(pressing: Query<(), Pressing>, mut presses: ResMut<Presses>) {
        presses.0 += pressing.iter().count();
    }

    /// The routes read `Pressing` and act on what it gives: it gives a control on the frame its
    /// button goes down and not again while it is held, so a held button is one press. (A
    /// screen that redraws its controls after a press hides the difference; one that does not
    /// would act every frame.)
    #[test]
    fn a_control_is_pressing_on_the_frame_it_goes_down_and_not_while_held() {
        let mut app = App::new();
        app.init_resource::<Presses>().add_systems(Update, count);
        let control = app.world_mut().spawn(pressable()).id();
        app.update();
        assert_eq!(app.world().resource::<Presses>().0, 0, "at rest");
        app.world_mut().entity_mut(control).insert(Pressed);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(
            app.world().resource::<Presses>().0,
            1,
            "held for three frames"
        );
        app.world_mut().entity_mut(control).remove::<Pressed>();
        app.update();
        app.world_mut().entity_mut(control).insert(Pressed);
        app.update();
        assert_eq!(app.world().resource::<Presses>().0, 2, "pressed again");
    }
}
