//! The pointer goes to what a member noticed (owner, 2026-11-28; universal hooks, step 6;
//! `tasks/plans/noticing.md`): when the engine tells of a hidden thing found, the drawn pointer
//! leaves the mouse, travels to the thing, rests on it and comes back when the mouse is moved a
//! little or after a few seconds. This is the model, with no Bevy in it: what was found
//! ([`Found`]), the travel ([`Attention`]) and where on the screen the thing is ([`target`]).
//! The shell's half is `shell/attend.rs`.

use crate::aim::{self, Eye};
use crate::shapes::Body;
use omnis_sim::omnis_core::{CharacterId, MapId};
use omnis_sim::{Event, Notice};

/// Seconds the pointer takes to reach the thing.
pub const OUT: f32 = 0.35;

/// Seconds it takes to come back to the mouse.
pub const BACK: f32 = 0.2;

/// Seconds after which it comes back by itself.
pub const HELD: f32 = 4.0;

/// How far the mouse is moved, in the window's logical pixels, to take the pointer back.
pub const NUDGE: f32 = 24.0;

/// How near the window's edge the pointer may rest, so that the whole of it shows.
pub const EDGE: f32 = 20.0;

/// Nearer than this to the eye across the floor, in cells, a thing is underfoot.
const UNDERFOOT: f32 = 0.75;

/// A hidden thing found, as the engine told it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The placement's id in `map`.
    pub object: String,
    /// Whose eye or search found it; nobody's when a spell showed it.
    pub by: Option<CharacterId>,
    /// How.
    pub how: Notice,
    /// The map the party was on.
    pub map: MapId,
}

impl Found {
    /// The find `event` tells of on `map`, if it tells of one.
    #[must_use]
    pub fn of(event: &Event, map: MapId) -> Option<Found> {
        match event {
            Event::Noticed { object, how, by } => Some(Found {
                object: object.clone(),
                by: *by,
                how: *how,
                map,
            }),
            _ => None,
        }
    }
}

/// Where the travel is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// On its way to the thing.
    Out,
    /// On the thing.
    Resting,
    /// On its way back to the mouse.
    Back,
    /// Back: the mouse has the pointer again.
    Over,
}

/// The pointer away from the mouse for one find.
#[derive(Debug, Clone, PartialEq)]
pub struct Attention {
    /// What was found.
    pub found: Found,
    /// Where the pointer was when it left.
    from: (f32, f32),
    /// Seconds since it left.
    age: f32,
    /// Its age when it turned back, once it has.
    left: Option<f32>,
    /// How far the mouse has moved since it left, as one displacement.
    drift: (f32, f32),
    /// Where it was last drawn: where the way back starts.
    last: (f32, f32),
}

impl Attention {
    /// The pointer leaving `from` for `found`.
    #[must_use]
    pub fn new(found: Found, from: (f32, f32)) -> Attention {
        Attention {
            found,
            from,
            age: 0.0,
            left: None,
            drift: (0.0, 0.0),
            last: from,
        }
    }

    /// `dt` seconds on, the mouse moved by `moved` meanwhile: it turns back once it has been
    /// away [`HELD`] seconds or the mouse is more than [`NUDGE`] from where it was.
    pub fn tick(&mut self, dt: f32, moved: (f32, f32)) {
        self.age += dt;
        self.drift = (self.drift.0 + moved.0, self.drift.1 + moved.1);
        if self.age >= HELD || self.drift.0.hypot(self.drift.1) > NUDGE {
            self.release();
        }
    }

    /// Turn back now (a click, or what it showed is gone).
    pub fn release(&mut self) {
        if self.left.is_none() {
            self.left = Some(self.age);
        }
    }

    /// Where the travel is; with `still` (reduced motion) there is no way out or back.
    #[must_use]
    pub fn phase(&self, still: bool) -> Phase {
        match self.left {
            Some(left) if still || self.age - left >= BACK => Phase::Over,
            Some(_) => Phase::Back,
            None if still || self.age >= OUT => Phase::Resting,
            None => Phase::Out,
        }
    }

    /// Where the pointer is drawn: on its way to `target`, on it, or on its way to `home`
    /// (where the mouse has it; `None` outside the window). `None` once it is back.
    pub fn place(
        &mut self,
        target: (f32, f32),
        home: Option<(f32, f32)>,
        still: bool,
    ) -> Option<(f32, f32)> {
        let at = match self.phase(still) {
            Phase::Out => lerp(self.from, target, ease(self.age / OUT)),
            Phase::Resting => target,
            Phase::Back => {
                let since = self.age - self.left.unwrap_or(self.age);
                return Some(lerp(self.last, home?, ease(since / BACK)));
            }
            Phase::Over => return None,
        };
        self.last = at;
        Some(at)
    }
}

/// A smooth start and stop over `t` in 0 to 1.
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// A point kept [`EDGE`] inside a screen of `size`.
fn held_in(point: (f32, f32), size: (f32, f32)) -> (f32, f32) {
    let within = |v: f32, most: f32| v.clamp(EDGE.min(most / 2.0), (most - EDGE).max(most / 2.0));
    (within(point.0, size.0), within(point.1, size.1))
}

/// Which way a find out of the view lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// To the left, or behind and nearer by the left.
    Left,
    /// To the right, or behind and nearer by the right.
    Right,
    /// Underfoot.
    Down,
}

/// Where a thing is on the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sight {
    /// Where the pointer rests for it and the box is centred: on it, or at the screen's edge
    /// toward it.
    pub at: (f32, f32),
    /// Which way it lies when it is not in the view; `None` when it is.
    pub way: Option<Way>,
}

/// Where `body` is on a screen of `size` seen from `eye`. In the view (its rectangle's middle on
/// the screen): that middle, kept inside. Out of it: the bottom middle when it is underfoot,
/// else the screen's edge on the side it lies to, at the height of its own middle when that is
/// before the eye.
#[must_use]
pub fn sight(eye: &Eye, size: (f32, f32), body: &Body) -> Sight {
    let on_screen = |p: (f32, f32)| (0.0..=size.0).contains(&p.0) && (0.0..=size.1).contains(&p.1);
    let whole = aim::rect(eye, size, body).map(|[l, t, r, b]| ((l + r) / 2.0, (t + b) / 2.0));
    if let Some(point) = whole.filter(|p| on_screen(*p)) {
        return Sight {
            at: held_in(point, size),
            way: None,
        };
    }
    let middle = body.at(0.0, 0.0, 0.5);
    let (dx, dz) = (middle[0] - eye.at[0], middle[2] - eye.at[2]);
    if dx.hypot(dz) < UNDERFOOT {
        return Sight {
            at: (size.0 / 2.0, (size.1 - EDGE).max(size.1 / 2.0)),
            way: Some(Way::Down),
        };
    }
    let right = aim::across(eye, middle) >= 0.0;
    let y = (whole.or_else(|| aim::project(eye, size, middle))).map_or(size.1 / 2.0, |p| p.1);
    Sight {
        at: held_in((if right { size.0 } else { 0.0 }, y), size),
        way: Some(if right { Way::Right } else { Way::Left }),
    }
}

/// Where the pointer rests for `body`: [`sight`]'s place.
#[must_use]
pub fn target(eye: &Eye, size: (f32, f32), body: &Body) -> (f32, f32) {
    sight(eye, size, body).at
}

/// Seconds a box takes to fade out once it is clicked away.
pub const DISMISS: f32 = 0.3;

/// Seconds a box takes to fade out at the end of the setting's time.
pub const TAIL: f32 = 2.0;

/// How often the borders pulse, times a second.
pub const PULSE: f32 = 1.2;

/// What a member says of a find: its box on the view, which outlives the pointer's visit. It
/// does not go by itself (owner, 2026-12-01): it is clicked away, or timed out when the
/// settings give it a time, or dropped by the shell when its thing is forgotten or gone.
#[derive(Debug, Clone, PartialEq)]
pub struct Saying {
    /// What was found.
    pub found: Found,
    /// Seconds it has been shown.
    age: f32,
    /// Its age when it was clicked away, once it has been.
    gone: Option<f32>,
}

impl Saying {
    /// `found`, said now.
    #[must_use]
    pub fn new(found: Found) -> Saying {
        Saying {
            found,
            age: 0.0,
            gone: None,
        }
    }

    /// `dt` seconds on, shown.
    pub fn tick(&mut self, dt: f32) {
        self.age += dt;
    }

    /// Clicked away: it fades out from now.
    pub fn dismiss(&mut self) {
        if self.gone.is_none() {
            self.gone = Some(self.age);
        }
    }

    /// How opaque the box is: whole, until it is clicked away ([`DISMISS`] seconds to nothing)
    /// or has been shown the `fade_after` seconds of the settings ([`TAIL`] seconds to nothing);
    /// with no such time it stays whole.
    #[must_use]
    pub fn alpha(&self, fade_after: Option<f32>) -> f32 {
        let clicked = self
            .gone
            .map_or(1.0, |gone| 1.0 - (self.age - gone) / DISMISS);
        let timed = fade_after.map_or(1.0, |secs| 1.0 - (self.age - secs) / TAIL);
        clicked.min(timed).clamp(0.0, 1.0)
    }
}

/// How far toward neon yellow the borders are after `secs` seconds, 0 to 1: a smooth swing
/// [`PULSE`] times a second, and steadily all the way when `still` (reduced motion).
#[must_use]
pub fn pulse(secs: f32, still: bool) -> f32 {
    if still {
        return 1.0;
    }
    0.5 - 0.5 * (secs * PULSE * std::f32::consts::TAU).cos()
}

/// Where the middle of a box `half` wide and high (its half sizes) stands for a find at `at` on
/// a screen of `size`: on the find, moved only as far as keeps the whole box on the screen.
#[must_use]
pub fn centred(at: (f32, f32), size: (f32, f32), half: (f32, f32)) -> (f32, f32) {
    let within =
        |v: f32, half: f32, most: f32| v.clamp(half.min(most / 2.0), (most - half).max(most / 2.0));
    (within(at.0, half.0, size.0), within(at.1, half.1, size.1))
}

/// What the box says of the thing named `thing`: a member's own words for what their eye or
/// their search found, and a plain line for what a spell showed.
#[must_use]
pub fn words(how: Notice, thing: &str) -> String {
    let a = match thing.chars().next().map(|c| c.to_ascii_lowercase()) {
        Some('a' | 'e' | 'i' | 'o' | 'u') => "an",
        _ => "a",
    };
    match how {
        Notice::Passive => format!("I see {a} {thing}."),
        Notice::Search => format!("I found {a} {thing}."),
        Notice::Detect => format!("I found a trap: {thing}."),
        Notice::Spell => format!("Sensed by magic: {thing}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_member_speaks_of_their_find_and_a_spell_s_is_a_plain_line() {
        assert_eq!(
            words(Notice::Passive, "Pressure plate"),
            "I see a Pressure plate."
        );
        assert_eq!(words(Notice::Passive, "Iron lever"), "I see an Iron lever.");
        assert_eq!(words(Notice::Search, "Lever"), "I found a Lever.");
        assert_eq!(words(Notice::Search, "Urn"), "I found an Urn.");
        assert_eq!(words(Notice::Spell, "Rune"), "Sensed by magic: Rune.");
        assert_eq!(
            words(Notice::Detect, "Floor plate"),
            "I found a trap: Floor plate."
        );
    }

    #[test]
    fn a_box_stays_whole_until_it_is_clicked_away() {
        let mut s = Saying::new(found());
        s.tick(1000.0);
        assert_eq!(s.alpha(None), 1.0, "it does not go by itself");
        s.dismiss();
        assert_eq!(s.alpha(None), 1.0);
        s.tick(DISMISS / 2.0);
        assert!((s.alpha(None) - 0.5).abs() < 0.001);
        // A second click does not start it over.
        s.dismiss();
        s.tick(DISMISS / 2.0 + 0.001);
        assert_eq!(s.alpha(None), 0.0);
    }

    #[test]
    fn with_a_time_in_the_settings_it_fades_out_after_it() {
        let mut s = Saying::new(found());
        s.tick(5.0);
        assert_eq!(s.alpha(Some(5.0)), 1.0, "whole for its time");
        assert_eq!(s.alpha(Some(10.0)), 1.0);
        s.tick(TAIL / 2.0);
        assert!((s.alpha(Some(5.0)) - 0.5).abs() < 0.001);
        s.tick(TAIL / 2.0);
        assert_eq!(s.alpha(Some(5.0)), 0.0);
        assert_eq!(s.alpha(None), 1.0, "and never with none");
        // Clicked away during its time, the click's fade is the sooner.
        let mut s = Saying::new(found());
        s.tick(1.0);
        s.dismiss();
        s.tick(DISMISS + 0.001);
        assert_eq!(s.alpha(Some(5.0)), 0.0);
    }

    #[test]
    fn the_borders_swing_to_yellow_and_back_and_stand_yellow_when_still() {
        assert!(pulse(0.0, false).abs() < 0.001);
        assert!(
            (pulse(0.5 / PULSE, false) - 1.0).abs() < 0.001,
            "half a beat on"
        );
        assert!(pulse(1.0 / PULSE, false).abs() < 0.001, "a whole beat on");
        assert!((pulse(0.25 / PULSE, false) - 0.5).abs() < 0.001);
        assert_eq!(pulse(0.0, true), 1.0);
        assert_eq!(pulse(0.37, true), 1.0);
    }

    #[test]
    fn the_box_is_centred_on_the_find_and_kept_whole_on_the_screen() {
        let (size, half) = ((1600.0, 900.0), (160.0, 40.0));
        assert_eq!(centred((800.0, 450.0), size, half), (800.0, 450.0));
        assert_eq!(centred((20.0, 880.0), size, half), (160.0, 860.0));
        assert_eq!(centred((1590.0, 5.0), size, half), (1440.0, 40.0));
    }

    const SIZE: (f32, f32) = (1600.0, 900.0);

    fn found() -> Found {
        Found {
            object: "lever_1".into(),
            by: Some(CharacterId(3)),
            how: Notice::Passive,
            map: MapId(0),
        }
    }

    fn away() -> Attention {
        Attention::new(found(), (100.0, 100.0))
    }

    /// An eye at the middle of cell (2, 2), a little above the floor, looking north.
    fn eye() -> Eye {
        Eye {
            at: [2.5, 0.6, 2.5],
            yaw: 0.0,
            pitch: 0.0,
            fov: 0.96,
        }
    }

    /// A small box standing at `(x, z)`.
    fn body(x: f32, z: f32) -> Body {
        Body {
            centre: (x, z),
            across: (1.0, 0.0),
            along: (0.0, -1.0),
            half_width: 0.1,
            half_depth: 0.1,
            floor: 0.0,
            height: 0.4,
        }
    }

    #[test]
    fn only_a_find_is_a_find() {
        let told = Event::Noticed {
            object: "lever_1".into(),
            how: Notice::Passive,
            by: Some(CharacterId(3)),
        };
        assert_eq!(Found::of(&told, MapId(0)), Some(found()));
        assert_eq!(Found::of(&Event::PartyChanged, MapId(0)), None);
    }

    #[test]
    fn it_goes_out_rests_and_comes_back_after_its_time() {
        let mut a = away();
        let (target, home) = ((900.0, 500.0), Some((100.0, 100.0)));
        assert_eq!(a.phase(false), Phase::Out);
        assert_eq!(a.place(target, home, false), Some((100.0, 100.0)));
        a.tick(OUT / 2.0, (0.0, 0.0));
        assert_eq!(a.phase(false), Phase::Out);
        assert_eq!(
            a.place(target, home, false),
            Some((500.0, 300.0)),
            "half way"
        );
        a.tick(OUT / 2.0, (0.0, 0.0));
        assert_eq!(a.phase(false), Phase::Resting);
        assert_eq!(a.place(target, home, false), Some(target));
        // The thing moves on the screen and the pointer stays on it.
        assert_eq!(a.place((700.0, 400.0), home, false), Some((700.0, 400.0)));
        a.tick(HELD - OUT - 0.01, (0.0, 0.0));
        assert_eq!(a.phase(false), Phase::Resting, "just short of its time");
        a.tick(0.01, (0.0, 0.0));
        assert_eq!(a.phase(false), Phase::Back);
        assert_eq!(a.place(target, home, false), Some((700.0, 400.0)));
        a.tick(BACK / 2.0, (0.0, 0.0));
        let half = a.place(target, home, false).expect("on its way");
        assert!(
            (half.0 - 400.0).abs() < 0.01 && (half.1 - 250.0).abs() < 0.01,
            "half way: {half:?}"
        );
        // The sums of the frames' times are not exact: a hair past the whole way.
        a.tick(BACK / 2.0 + 0.001, (0.0, 0.0));
        assert_eq!(a.phase(false), Phase::Over);
        assert_eq!(a.place(target, home, false), None);
    }

    #[test]
    fn a_nudge_of_the_mouse_takes_it_back_and_a_tremble_does_not() {
        let mut a = away();
        a.tick(1.0, (0.0, 0.0));
        // Back and forth: far in all, nowhere in the end.
        for _ in 0..20 {
            a.tick(0.01, (10.0, 0.0));
            a.tick(0.01, (-10.0, 0.0));
        }
        assert_eq!(a.phase(false), Phase::Resting);
        a.tick(0.01, (NUDGE, 0.0));
        assert_eq!(
            a.phase(false),
            Phase::Resting,
            "the nudge exactly is not past it"
        );
        a.tick(0.01, (0.0, 12.0));
        assert_eq!(a.phase(false), Phase::Back);
    }

    #[test]
    fn a_release_is_kept_from_when_it_was_first_asked() {
        let mut a = away();
        a.tick(1.0, (0.0, 0.0));
        a.release();
        a.tick(BACK / 2.0, (0.0, 0.0));
        a.release();
        assert_eq!(a.phase(false), Phase::Back);
        a.tick(BACK / 2.0, (0.0, 0.0));
        assert_eq!(a.phase(false), Phase::Over);
    }

    #[test]
    fn with_reduced_motion_it_is_there_at_once_and_back_at_once() {
        let mut a = away();
        assert_eq!(a.phase(true), Phase::Resting);
        assert_eq!(a.place((900.0, 500.0), None, true), Some((900.0, 500.0)));
        a.release();
        assert_eq!(a.phase(true), Phase::Over);
        assert_eq!(a.place((900.0, 500.0), None, true), None);
    }

    #[test]
    fn with_the_mouse_outside_the_window_there_is_no_way_back_to_draw() {
        let mut a = away();
        a.tick(1.0, (0.0, 0.0));
        a.release();
        assert_eq!(a.phase(false), Phase::Back);
        assert_eq!(a.place((900.0, 500.0), None, false), None);
    }

    #[test]
    fn the_pointer_rests_on_the_middle_of_a_thing_ahead() {
        let ahead = body(2.5, 0.5);
        let [l, t, r, b] = aim::rect(&eye(), SIZE, &ahead).expect("ahead");
        let at = target(&eye(), SIZE, &ahead);
        assert_eq!(at, ((l + r) / 2.0, (t + b) / 2.0));
        assert!((at.0 - 800.0).abs() < 1.0, "straight ahead: {at:?}");
    }

    #[test]
    fn a_thing_off_the_screen_holds_the_pointer_at_the_edge_toward_it() {
        // Ahead and far to the right, then to the left: past the screen's side.
        let right = target(&eye(), SIZE, &body(6.5, 1.5));
        assert_eq!(right.0, SIZE.0 - EDGE, "{right:?}");
        let left = target(&eye(), SIZE, &body(-1.5, 1.5));
        assert_eq!(left.0, EDGE, "{left:?}");
        // Behind the eye, to its right and to its left.
        assert_eq!(
            target(&eye(), SIZE, &body(4.5, 4.5)),
            (SIZE.0 - EDGE, 450.0)
        );
        assert_eq!(target(&eye(), SIZE, &body(0.5, 4.5)), (EDGE, 450.0));
        // And each says which way it lies; one in the view says none.
        let way = |x: f32, z: f32| sight(&eye(), SIZE, &body(x, z)).way;
        assert_eq!(way(2.5, 0.5), None);
        assert_eq!(way(6.5, 1.5), Some(Way::Right));
        assert_eq!(way(-1.5, 1.5), Some(Way::Left));
        assert_eq!(way(4.5, 4.5), Some(Way::Right));
        assert_eq!(way(0.5, 4.5), Some(Way::Left));
        assert_eq!(way(2.6, 2.4), Some(Way::Down));
    }

    #[test]
    fn a_thing_underfoot_holds_the_pointer_at_the_bottom_middle() {
        assert_eq!(
            target(&eye(), SIZE, &body(2.6, 2.4)),
            (800.0, SIZE.1 - EDGE)
        );
        // Just past underfoot and behind: to the side, not the bottom.
        assert_eq!(target(&eye(), SIZE, &body(3.3, 2.9)).1, 450.0);
    }
}
