//! What the pointer is on in the 3D view (owner, 2026-11-12, and 2026-11-27 for more than
//! piles): a thing within the party's reach can be clicked, a pile, an object that offers
//! something, the faced door or a group standing there ([`Aim`], [`thing_under`]). No Bevy here: a point of the world is put on the screen through the eye
//! (where it is, its yaw and pitch, the vertical field of view), a pile's box becomes the
//! rectangle around its eight corners, and the pointer is on the pile when it is in that
//! rectangle, grown a little, or anywhere on the floor of the pile's cell, so a small heap is
//! not a small target. Only piles in reach are
//! asked about (the party's cell and the one it faces across an open edge), so nothing can
//! stand between and no wall is tested.

use crate::geom::wall_height;
use crate::geometry::{DOOR, door_head, key, span};
use crate::ground::Ground;
use crate::shapes::{Body, PILE_LOOK};
use omnis_sim::api::{BeingView, PileView, SeenObject};
use omnis_sim::omnis_core::{Facing, Level};
use omnis_sim::omnis_data::MapData;

/// Pixels a pile's rectangle grows by on each side.
pub const MARGIN: f32 = 12.0;

/// Nearer than this in front of the eye, a point is not on the screen.
const NEAR: f32 = 0.05;

/// Where the view is seen from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eye {
    /// The eye, `[X, Y, Z]` in cells.
    pub at: [f32; 3],
    /// The body's yaw, radians; 0 looks north (−Z), positive turns left.
    pub yaw: f32,
    /// The head's pitch, radians, positive up.
    pub pitch: f32,
    /// The vertical field of view, radians.
    pub fov: f32,
}

/// Where a point of the world is on a screen `size` wide and high, in pixels from its top left;
/// `None` behind the eye.
#[must_use]
pub fn project(eye: &Eye, size: (f32, f32), point: [f32; 3]) -> Option<(f32, f32)> {
    let d = [
        point[0] - eye.at[0],
        point[1] - eye.at[1],
        point[2] - eye.at[2],
    ];
    let (sy, cy) = eye.yaw.sin_cos();
    let (sp, cp) = eye.pitch.sin_cos();
    // Into the eye's own axes: the yaw undone, then the pitch.
    let x = d[0] * cy - d[2] * sy;
    let z = d[0] * sy + d[2] * cy;
    let y = d[1] * cp + z * sp;
    let depth = d[1] * sp - z * cp;
    if depth < NEAR {
        return None;
    }
    let half = (eye.fov / 2.0).tan();
    let aspect = size.0 / size.1;
    Some((
        (x / (depth * half * aspect) + 1.0) / 2.0 * size.0,
        (1.0 - y / (depth * half)) / 2.0 * size.1,
    ))
}

/// How far to the right of the eye's line of sight a point of the world lies, in cells; to the
/// left when negative. It holds behind the eye too, where [`project`] has no answer.
#[must_use]
pub fn across(eye: &Eye, point: [f32; 3]) -> f32 {
    let (sy, cy) = eye.yaw.sin_cos();
    (point[0] - eye.at[0]) * cy - (point[2] - eye.at[2]) * sy
}

/// The rectangle around a body on the screen, `[left, top, right, bottom]`; `None` when any
/// corner is behind the eye.
#[must_use]
pub fn rect(eye: &Eye, size: (f32, f32), body: &Body) -> Option<[f32; 4]> {
    let mut out = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for u in [-1.0, 1.0] {
        for v in [-1.0, 1.0] {
            for h in [0.0, 1.0] {
                let (x, y) = project(eye, size, body.at(u, v, h))?;
                out = [out[0].min(x), out[1].min(y), out[2].max(x), out[3].max(y)];
            }
        }
    }
    Some(out)
}

/// Where the floor of cell `(x, y)` is on the screen: its corners north-west, north-east,
/// south-east and south-west at the ground's heights; `None` when a corner is behind the eye,
/// as the party's own cell's always are, or the cell is off the map.
#[must_use]
pub fn floor(
    eye: &Eye,
    size: (f32, f32),
    ground: &Ground,
    x: u16,
    y: u16,
) -> Option<[(f32, f32); 4]> {
    let heights = ground.patch(x, y)?.corners;
    let (w, n) = (f32::from(x), f32::from(y));
    let at = [(w, n), (w + 1.0, n), (w + 1.0, n + 1.0), (w, n + 1.0)];
    let mut out = [(0.0, 0.0); 4];
    for i in 0..4 {
        out[i] = project(eye, size, [at[i].0, heights[i], at[i].1])?;
    }
    Some(out)
}

/// Whether a screen point is inside a convex quad, its corners in order either way round.
#[must_use]
pub fn inside(point: (f32, f32), quad: &[(f32, f32); 4]) -> bool {
    let side = |i: usize| {
        let (a, b) = (quad[i], quad[(i + 1) % 4]);
        (b.0 - a.0) * (point.1 - a.1) - (b.1 - a.1) * (point.0 - a.0)
    };
    let sides = [side(0), side(1), side(2), side(3)];
    sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0)
}

/// Which of `piles` the screen point is on, as they are drawn on `ground`: the first whose
/// rectangle, grown by [`MARGIN`], holds it, or whose cell's floor does (owner, 2026-11-13: the
/// heap alone was too small a target).
#[must_use]
pub fn pile_under(
    point: (f32, f32),
    size: (f32, f32),
    eye: &Eye,
    piles: &[PileView],
    ground: &Ground,
) -> Option<usize> {
    piles.iter().position(|p| {
        let body = Body::of(p.x, p.y, p.pos, Facing::North, &PILE_LOOK, ground);
        on_heap(point, size, eye, &body)
            || floor(eye, size, ground, p.x, p.y).is_some_and(|quad| inside(point, &quad))
    })
}

/// Whether the screen point is in a body's rectangle grown by [`MARGIN`].
#[must_use]
pub fn on_heap(point: (f32, f32), size: (f32, f32), eye: &Eye, body: &Body) -> bool {
    rect(eye, size, body).is_some_and(|[l, t, r, b]| {
        point.0 >= l - MARGIN
            && point.0 <= r + MARGIN
            && point.1 >= t - MARGIN
            && point.1 <= b + MARGIN
    })
}

/// A thing of the map the pointer is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aim {
    /// The pile on this cell.
    Pile((u16, u16)),
    /// An object that offers something, by its placement's id, and its cell.
    Object {
        /// The placement's id, as `Command::Act` takes it.
        object: String,
        /// Its home cell.
        at: (u16, u16),
    },
    /// The door on the faced edge of the party's cell.
    Door,
    /// A group standing in reach, by the map's id for it, and its cell.
    Group {
        /// The group's id, as `Command::Approach` takes it.
        being: String,
        /// Its cell.
        at: (u16, u16),
    },
}

impl Aim {
    /// The cell whose floor is outlined for it; the faced door has none, it stands on an edge.
    #[must_use]
    pub const fn cell(&self) -> Option<(u16, u16)> {
        match self {
            Aim::Pile(at) | Aim::Object { at, .. } | Aim::Group { at, .. } => Some(*at),
            Aim::Door => None,
        }
    }
}

/// What the pointer is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Subject then action, point and click: the thing in reach a left click or Interact acts
    /// on. The only one built.
    Act,
    /// Action then subject, not built (owner, 2026-11-27): an attack, the spyglass or a spell
    /// is chosen first and the pointer then picks its subject among the things in sight, near
    /// or far, the indicator showing over each one that may be picked. Those things are not the
    /// ones in reach: they come from the engine's list for the chosen action (`targets`), and
    /// sight, not touch, decides. Until it is built this asks for nothing.
    Select,
}

/// The things in the party's reach that a click may act on, each as it is drawn.
#[derive(Debug, Clone, Copy, Default)]
pub struct Reach<'a> {
    /// The piles in reach.
    pub piles: &'a [PileView],
    /// The objects in reach that offer something.
    pub objects: &'a [SeenObject],
    /// The groups standing in reach.
    pub beings: &'a [BeingView],
    /// The faced door's opening ([`door_body`]).
    pub door: Option<Body>,
}

impl Reach<'_> {
    /// Whether nothing is in reach.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.piles.is_empty()
            && self.objects.is_empty()
            && self.beings.is_empty()
            && self.door.is_none()
    }
}

/// The opening of the door on the `facing` edge of cell `(x, y)` as a thin body: as wide as the
/// door is drawn (`geometry::DOOR`), from the lower foot to the door's head.
#[must_use]
pub fn door_body(
    map: &MapData,
    ground: &Ground,
    level: Level,
    (x, y): (u16, u16),
    facing: Facing,
) -> Option<Body> {
    let cell = map.cell(level, x, y)?;
    let (feet, top) = span(ground, key(x, y, facing), wall_height(map.terrain(cell)));
    let floor = feet[0].min(feet[1]);
    let whole = Body::of(x, y, (0, 0), facing, &PILE_LOOK, ground);
    Some(Body {
        // The middle of the edge: half a cell ahead of the cell's centre.
        centre: (
            whole.centre.0 + whole.along.0 / 2.0,
            whole.centre.1 + whole.along.1 / 2.0,
        ),
        half_width: (DOOR[1] - DOOR[0]) / 2.0,
        half_depth: 0.02,
        floor,
        height: door_head(feet, top) - floor,
        ..whole
    })
}

/// Whether the screen point is in a body's rectangle grown by `margin` pixels.
#[must_use]
pub fn on_body(point: (f32, f32), size: (f32, f32), eye: &Eye, body: &Body, margin: f32) -> bool {
    rect(eye, size, body).is_some_and(|[l, t, r, b]| {
        point.0 >= l - margin
            && point.0 <= r + margin
            && point.1 >= t - margin
            && point.1 <= b + margin
    })
}

/// How far a body's middle is from the eye, squared.
fn away(eye: &Eye, body: &Body) -> f32 {
    let d = [
        body.centre.0 - eye.at[0],
        body.floor + body.height / 2.0 - eye.at[1],
        body.centre.1 - eye.at[2],
    ];
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

/// What in `reach` the screen point is on, as it is drawn on `ground`. A body stands in front
/// of what is behind it, so the nearest object, group or heap under the point is the one; then
/// the floor of a pile's cell (a small heap is not a small target); then the faced door's
/// opening, last because what stands in the party's own cell is in front of it and what lies
/// beyond it is in reach only through it. Things out of reach are never asked about, so no wall
/// is tested. `Purpose::Select` is not built and finds nothing.
#[must_use]
pub fn thing_under(
    point: (f32, f32),
    size: (f32, f32),
    eye: &Eye,
    reach: &Reach,
    ground: &Ground,
    purpose: Purpose,
) -> Option<Aim> {
    if purpose == Purpose::Select {
        return None;
    }
    let mut bodies: Vec<(Body, f32, Aim)> = Vec::new();
    for o in reach.objects {
        let body = Body::of(o.x, o.y, o.pos, o.facing, &o.look, ground);
        let aim = Aim::Object {
            object: o.object.clone(),
            at: (o.x, o.y),
        };
        bodies.push((body, 0.0, aim));
    }
    for b in reach.beings {
        let body = Body::of(b.x, b.y, b.pos, b.facing, &b.look, ground);
        let aim = Aim::Group {
            being: b.being.clone(),
            at: (b.x, b.y),
        };
        bodies.push((body, 0.0, aim));
    }
    for p in reach.piles {
        let body = Body::of(p.x, p.y, p.pos, Facing::North, &PILE_LOOK, ground);
        bodies.push((body, MARGIN, Aim::Pile((p.x, p.y))));
    }
    let nearest = bodies
        .into_iter()
        .filter(|(body, margin, _)| on_body(point, size, eye, body, *margin))
        .min_by(|a, b| away(eye, &a.0).total_cmp(&away(eye, &b.0)));
    if let Some((_, _, aim)) = nearest {
        return Some(aim);
    }
    let on_floor =
        |p: &&PileView| floor(eye, size, ground, p.x, p.y).is_some_and(|quad| inside(point, &quad));
    if let Some(p) = reach.piles.iter().find(on_floor) {
        return Some(Aim::Pile((p.x, p.y)));
    }
    reach
        .door
        .filter(|door| on_body(point, size, eye, door, 0.0))
        .map(|_| Aim::Door)
}
