//! The predictive collision mirror (presentation-ARCHITECTURE.md §5.4, VA3).
//!
//! `blocks` copies the refusal conditions of `omnis_sim::apply`'s private `move`, in the same
//! order, so the pose slides along walls and objects' footprints instead of walking into them
//! (objects since M8.5 step 2b, through the engine's own check, `api::object_blocks`). The simulation stays
//! authoritative; `tests/agreement.rs` holds the copy to it on every edge of the test maps.
//! A step a pack's hook refuses is held too (universal hooks, step 5.5): the engine is asked
//! (`api::step_refused`), not copied.

use crate::sim::SimWorld;
use omnis_sim::api::Footprint;
use omnis_sim::omnis_core::{Facing, Level, MapId, Position};
use omnis_sim::omnis_data::Data;
use omnis_sim::{BlockReason, Rejection};

/// What holds a step back: the ground itself, or a pack's hook that refuses it.
#[derive(Debug, Clone, PartialEq)]
pub enum Hold {
    /// The engine would answer the step with `Blocked` and this reason.
    Blocked(BlockReason),
    /// The engine would reject the step: a before-hook of the cell ahead, or of a thing
    /// standing in it, refuses the party (universal hooks, step 5), with its reason.
    Refused(Rejection),
}

/// Why a step from `(x, y)` on `level` of `map` toward `heading` would be refused, or `None`
/// when the simulation would take it. Mirrors `omnis_sim::apply::move`: what blocks first, then
/// the hooks' answer, asked of the engine itself (`api::step_refused`).
#[must_use]
pub fn blocks(
    data: &Data,
    world: &SimWorld,
    map: MapId,
    level: Level,
    x: u16,
    y: u16,
    heading: Facing,
) -> Option<Hold> {
    blocked(data, world, map, level, x, y, heading)
        .map(Hold::Blocked)
        .or_else(|| {
            world
                .step_refused(data, map, level, (x, y), heading)
                .map(Hold::Refused)
        })
}

/// The part of [`blocks`] that is the ground's: walls, doors, edges, cliffs and objects.
fn blocked(
    data: &Data,
    world: &SimWorld,
    map: MapId,
    level: Level,
    x: u16,
    y: u16,
    heading: Facing,
) -> Option<BlockReason> {
    let Some(map_data) = data.maps.get(&map) else {
        return Some(BlockReason::MapEdge);
    };
    let Some(cell) = map_data.cell(level, x, y) else {
        return Some(BlockReason::MapEdge);
    };
    if cell.walls.has(heading) {
        return Some(BlockReason::Wall);
    }
    if cell.doors.has(heading) && world.door_collapsed(map, level, x, y, heading) {
        return Some(BlockReason::Rubble);
    }
    if cell.doors.has(heading) && !world.door_open(map, level, x, y, heading) {
        return Some(BlockReason::ClosedDoor);
    }
    let here = Position {
        map,
        level,
        x,
        y,
        facing: heading,
    };
    let Some((tx, ty)) = here
        .neighbour(heading)
        .filter(|&(x, y)| map_data.inside(x, y))
    else {
        return Some(BlockReason::MapEdge);
    };
    let Some(target) = map_data.cell(level, tx, ty) else {
        return Some(BlockReason::NoGround);
    };
    if !map_data.terrain(target).passable {
        return Some(BlockReason::Impassable);
    }
    if cell.cliffs.has(heading) {
        return Some(BlockReason::Cliff);
    }
    if world.object_blocks(data, map, level, (x, y), heading) {
        return Some(BlockReason::Object);
    }
    None
}

/// Keep the ground point `(X, Z)` at least `radius` inside every side of `cell` that `blocked`
/// reports as closed. Open sides are left alone, so movement through them continues.
#[must_use]
pub fn clamp(
    point: (f32, f32),
    cell: (u16, u16),
    radius: f32,
    blocked: impl Fn(Facing) -> bool,
) -> (f32, f32) {
    let (lo_x, lo_z) = (f32::from(cell.0), f32::from(cell.1));
    let (mut x, mut z) = point;
    if blocked(Facing::West) {
        x = x.max(lo_x + radius);
    }
    if blocked(Facing::East) {
        x = x.min(lo_x + 1.0 - radius);
    }
    if blocked(Facing::North) {
        z = z.max(lo_z + radius);
    }
    if blocked(Facing::South) {
        z = z.min(lo_z + 1.0 - radius);
    }
    (x, z)
}

/// Keep a ground point that moved from `from` to `to` a body's `radius` outside every box of
/// `solid` (the engine's blocking footprints, `api::solid_near`, in sixteenths of a cell): the
/// move along the axis that entered a box is stopped at the box's face, so the point slides
/// along it. A point that starts inside a box (a jump onto it) is left free to walk out.
#[must_use]
pub fn keep_out(from: (f32, f32), to: (f32, f32), radius: f32, solid: &[Footprint]) -> (f32, f32) {
    let mut point = to;
    for footprint in solid {
        #[allow(clippy::cast_precision_loss)]
        let cells = |sixteenths: i32| sixteenths as f32 / 16.0;
        let (x0, x1) = (cells(footprint.x0) - radius, cells(footprint.x1) + radius);
        let (z0, z1) = (cells(footprint.y0) - radius, cells(footprint.y1) + radius);
        let within = |(x, z): (f32, f32)| x > x0 && x < x1 && z > z0 && z < z1;
        if !within(point) {
            continue;
        }
        if from.0 <= x0 {
            point.0 = x0;
        } else if from.0 >= x1 {
            point.0 = x1;
        } else if from.1 <= z0 {
            point.1 = z0;
        } else if from.1 >= z1 {
            point.1 = z1;
        }
    }
    point
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_out_stops_at_the_face_it_met_and_slides() {
        // A box over the middle quarter of cell (1, 1), in sixteenths.
        let solid = [Footprint {
            x0: 22,
            y0: 22,
            x1: 26,
            y1: 26,
        }];
        let (lo, hi) = (22.0 / 16.0 - 0.2, 26.0 / 16.0 + 0.2);
        // From the west: held at the west face, the sideways part kept.
        assert_eq!(keep_out((1.0, 1.5), (1.4, 1.6), 0.2, &solid), (lo, 1.6));
        // From the east, the north and the south.
        assert_eq!(keep_out((2.0, 1.5), (1.6, 1.5), 0.2, &solid), (hi, 1.5));
        assert_eq!(keep_out((1.5, 1.0), (1.6, 1.4), 0.2, &solid), (1.6, lo));
        assert_eq!(keep_out((1.5, 2.0), (1.5, 1.6), 0.2, &solid), (1.5, hi));
        // Past it, or starting inside it: untouched.
        assert_eq!(keep_out((1.0, 1.0), (1.1, 1.9), 0.2, &solid), (1.1, 1.9));
        assert_eq!(keep_out((1.5, 1.5), (1.6, 1.5), 0.2, &solid), (1.6, 1.5));
    }

    #[test]
    fn clamp_holds_closed_sides_and_frees_open_ones() {
        let walls = |f: Facing| matches!(f, Facing::North | Facing::East);
        assert_eq!(clamp((3.95, 1.0), (3, 2), 0.2, walls), (3.8, 2.2));
        // West and south are open: the point may pass them.
        assert_eq!(clamp((2.9, 3.1), (3, 2), 0.2, walls), (2.9, 3.1));
    }
}
