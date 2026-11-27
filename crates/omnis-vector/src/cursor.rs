//! The pointer the client draws itself (owner, 2026-11-27; `tasks/plans/standard-controls.md`
//! step 3). Over the window the system's pointer is hidden and ours is shown in its place: a
//! small circle with a dot at its centre, and wherever a left click would do something (a
//! button, a thing in the party's reach, a figure in the fight) two broken rings that turn
//! against each other, the inner of two arcs clockwise and the outer of three counter-clockwise.
//! With the mouse look on it stands at the middle of the view, where the look points. Under
//! reduced motion the rings stand still. Bevy-free: which shape, where, the rings' angles and
//! the three pictures; `shell/cursor.rs` shows them.

use crate::raster::Raster;
use std::f32::consts::TAU;

/// The pointer's side in interface units: the outer ring fits inside it.
pub const SIDE: f32 = 28.0;

/// A stroke's width in interface units.
pub const LINE: f32 = 2.0;

/// How fast the inner ring turns, radians a second, clockwise.
pub const INNER_TURN: f32 = 2.4;

/// How fast the outer ring turns, radians a second, counter-clockwise.
pub const OUTER_TURN: f32 = 1.5;

/// What the pointer is drawn as.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Shape {
    /// A small circle with a dot at its centre.
    #[default]
    Plain,
    /// The two turning rings: a left click here does something.
    Indicator,
}

/// What is under the pointer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Under {
    /// A live control of the interface, or one held down.
    pub control: bool,
    /// A thing of the map in the party's reach (`shell::aim::Aimed`).
    pub thing: bool,
    /// A figure of the fight that can be picked now.
    pub target: bool,
    /// Whether the mouse looks: the pointer is then the middle of the view and only a thing of
    /// the map can be under it.
    pub looking: bool,
}

/// The shape over `under`: the indicator wherever a left click acts.
#[must_use]
pub fn shape(under: Under) -> Shape {
    let acts = if under.looking {
        under.thing
    } else {
        under.control || under.thing || under.target
    };
    if acts { Shape::Indicator } else { Shape::Plain }
}

/// Where the pointer's centre is drawn, in the window's logical pixels: at the system's pointer,
/// or at the middle of a window of `size` while the mouse looks. `None` when the pointer is
/// outside the window and the mouse does not look.
#[must_use]
pub fn place(pointer: Option<(f32, f32)>, size: (f32, f32), looking: bool) -> Option<(f32, f32)> {
    if looking {
        Some((size.0 / 2.0, size.1 / 2.0))
    } else {
        pointer
    }
}

/// The rings' angles after `secs` seconds, in radians clockwise: the inner's, then the outer's,
/// which turns the other way. Both zero when `still` (reduced motion).
#[must_use]
pub fn turn(secs: f32, still: bool) -> (f32, f32) {
    if still {
        return (0.0, 0.0);
    }
    ((secs * INNER_TURN) % TAU, -((secs * OUTER_TURN) % TAU))
}

/// A broken ring: `arcs` equal arcs about the picture's centre with a gap between neighbours.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    /// The radius as a part of the picture's side.
    pub radius: f32,
    /// How many arcs.
    pub arcs: u8,
    /// The gap between two arcs, radians. Zero closes the ring.
    pub gap: f32,
}

/// The plain pointer's circle.
pub const CIRCLE: Ring = Ring {
    radius: 0.2,
    arcs: 1,
    gap: 0.0,
};

/// The indicator's inner ring: two arcs.
pub const INNER: Ring = Ring {
    radius: 0.2,
    arcs: 2,
    gap: 0.9,
};

/// The indicator's outer ring: three arcs.
pub const OUTER: Ring = Ring {
    radius: 0.42,
    arcs: 3,
    gap: 0.7,
};

/// White on nothing: the shell tints a picture with its colour.
const INK: [u8; 4] = [255, 255, 255, 255];

/// The brush's radius in a picture of `px` pixels a side.
fn brush(px: u32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let r = LINE * px as f32 / SIDE / 2.0;
    r.max(0.5)
}

/// `ring` drawn in a clear picture of `px` pixels a side.
#[must_use]
pub fn ring(px: u32, ring: &Ring) -> Raster {
    let px = px.max(1);
    let mut raster = Raster::filled(px, px, 1, [0, 0, 0, 0]);
    #[allow(clippy::cast_precision_loss)]
    let side = px as f32;
    let (centre, radius) = ((side - 1.0) / 2.0, ring.radius * side);
    let at = |angle: f32| (centre + radius * angle.cos(), centre + radius * angle.sin());
    let arcs = ring.arcs.max(1);
    let span = TAU / f32::from(arcs);
    for k in 0..arcs {
        let (from, to) = (
            f32::from(k) * span + ring.gap / 2.0,
            f32::from(k + 1) * span - ring.gap / 2.0,
        );
        // Short chords: a tenth of a radian is under a pixel off the circle at this size.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let steps = ((to - from) / 0.1).ceil().max(1.0) as u16;
        for i in 0..steps {
            let a = from + (to - from) * f32::from(i) / f32::from(steps);
            let b = from + (to - from) * f32::from(i + 1) / f32::from(steps);
            raster.stroke(at(a), at(b), brush(px), INK);
        }
    }
    raster
}

/// The plain pointer in a clear picture of `px` pixels a side: the circle and its dot.
#[must_use]
pub fn plain(px: u32) -> Raster {
    let mut raster = ring(px, &CIRCLE);
    #[allow(clippy::cast_precision_loss)]
    let centre = (raster.width as f32 - 1.0) / 2.0;
    raster.stroke((centre, centre), (centre, centre), brush(px), INK);
    raster
}

#[cfg(test)]
mod tests {
    use super::*;

    const PX: u32 = 56;

    fn lit(raster: &Raster, x: f32, y: f32) -> bool {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (x, y) = (x.round() as u32, y.round() as u32);
        raster.pixel(x, y).is_some_and(|p| p[3] > 0)
    }

    /// How many separate lit runs the circle of `radius` (a part of the side) crosses.
    fn runs(raster: &Raster, radius: f32) -> usize {
        #[allow(clippy::cast_precision_loss)]
        let side = raster.width as f32;
        let centre = (side - 1.0) / 2.0;
        let on: Vec<bool> = (0..720u16)
            .map(|i| {
                let a = f32::from(i) * TAU / 720.0;
                lit(
                    raster,
                    centre + radius * side * a.cos(),
                    centre + radius * side * a.sin(),
                )
            })
            .collect();
        (0..on.len())
            .filter(|&i| on[i] && !on[(i + on.len() - 1) % on.len()])
            .count()
    }

    #[test]
    fn the_indicator_shows_wherever_a_left_click_acts() {
        let under = Under::default();
        assert_eq!(shape(under), Shape::Plain);
        for acts in [
            Under {
                control: true,
                ..under
            },
            Under {
                thing: true,
                ..under
            },
            Under {
                target: true,
                ..under
            },
        ] {
            assert_eq!(shape(acts), Shape::Indicator, "{acts:?}");
        }
    }

    #[test]
    fn with_the_look_on_only_a_thing_of_the_map_is_under_the_pointer() {
        let looking = Under {
            looking: true,
            ..Under::default()
        };
        assert_eq!(shape(looking), Shape::Plain);
        // The system's pointer rests wherever the look began: a control there is not pointed at.
        assert_eq!(
            shape(Under {
                control: true,
                target: true,
                ..looking
            }),
            Shape::Plain
        );
        assert_eq!(
            shape(Under {
                thing: true,
                ..looking
            }),
            Shape::Indicator
        );
    }

    #[test]
    fn the_pointer_is_drawn_at_the_system_s_or_at_the_middle_while_looking() {
        let size = (1600.0, 900.0);
        assert_eq!(place(Some((12.0, 34.0)), size, false), Some((12.0, 34.0)));
        assert_eq!(place(None, size, false), None, "outside the window");
        assert_eq!(place(Some((12.0, 34.0)), size, true), Some((800.0, 450.0)));
        assert_eq!(place(None, size, true), Some((800.0, 450.0)));
    }

    #[test]
    fn the_rings_turn_against_each_other_and_stand_still_under_reduced_motion() {
        assert_eq!(turn(0.0, false), (0.0, 0.0));
        let (inner, outer) = turn(0.5, false);
        assert!(
            (inner - 0.5 * INNER_TURN).abs() < 1e-5,
            "clockwise: {inner}"
        );
        assert!(
            (outer + 0.5 * OUTER_TURN).abs() < 1e-5,
            "counter-clockwise: {outer}"
        );
        let later = turn(0.6, false);
        assert!(later.0 > inner && later.1 < outer);
        // A long session wraps and never grows without bound.
        let (a, b) = turn(100_000.0, false);
        assert!((0.0..TAU).contains(&a) && (-TAU..=0.0).contains(&b));
        assert_eq!(turn(0.5, true), (0.0, 0.0));
        assert_eq!(turn(100.0, true), (0.0, 0.0));
    }

    #[test]
    fn the_inner_ring_is_two_arcs_and_the_outer_three() {
        let (inner, outer) = (ring(PX, &INNER), ring(PX, &OUTER));
        assert_eq!(runs(&inner, INNER.radius), 2);
        assert_eq!(runs(&outer, OUTER.radius), 3);
        // Each ring is only its own: nothing of the inner at the outer's radius, nor the other
        // way, and the rings leave the centre clear.
        assert_eq!(runs(&inner, OUTER.radius), 0);
        assert_eq!(runs(&outer, INNER.radius), 0);
        let centre = (PX as f32 - 1.0) / 2.0;
        assert!(!lit(&inner, centre, centre) && !lit(&outer, centre, centre));
        const { assert!(INNER.radius < OUTER.radius, "the inner is the smaller") };
    }

    #[test]
    fn the_plain_pointer_is_a_closed_circle_with_a_dot_at_its_centre() {
        let picture = plain(PX);
        let side = PX as f32;
        let centre = (side - 1.0) / 2.0;
        assert!(lit(&picture, centre, centre), "the dot");
        // Closed: lit all the way round, one run that never ends.
        let all = (0..360u16).all(|i| {
            let a = f32::from(i) * TAU / 360.0;
            lit(
                &picture,
                centre + CIRCLE.radius * side * a.cos(),
                centre + CIRCLE.radius * side * a.sin(),
            )
        });
        assert!(all, "the circle is closed");
        // Clear between the dot and the circle, and beyond the circle: a small mark.
        assert_eq!(runs(&picture, CIRCLE.radius / 2.0), 0);
        assert_eq!(runs(&picture, OUTER.radius), 0);
    }

    #[test]
    fn a_picture_is_clear_but_for_white_strokes_and_holds_at_any_size() {
        for px in [1, 14, 28, 56, 112] {
            for picture in [plain(px), ring(px, &INNER), ring(px, &OUTER)] {
                assert_eq!((picture.width, picture.height), (px, px));
                assert!(
                    picture
                        .rgba
                        .chunks(4)
                        .all(|p| p == [0, 0, 0, 0] || p == [255, 255, 255, 255])
                );
            }
        }
        assert_eq!(runs(&ring(28, &INNER), INNER.radius), 2);
        assert_eq!(runs(&ring(28, &OUTER), OUTER.radius), 3);
        assert_eq!(runs(&ring(112, &OUTER), OUTER.radius), 3);
        assert_eq!(ring(0, &INNER).width, 1, "never an empty picture");
    }
}
