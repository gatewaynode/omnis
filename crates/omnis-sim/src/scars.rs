//! Where a thing is cracked (`tasks/plans/cracks-where-struck.md`; the owner, 2026-11-27: "the
//! damage should always show up from the physical interaction direction"). A thing that can be
//! damaged is so by degrees, and each degree it reaches is remembered with the side the blow
//! came through, in the world's terms: a client draws its cracks there, and a side never
//! struck looks whole.

use crate::world::door_key;
use alloc::vec::Vec;
use core::cmp::Ordering;
use omnis_core::Facing;

/// How damaged a thing is that has lost `damage` of `whole` hit points: 0 whole, 1 any loss,
/// 2 at or below half left, 3 at or below a quarter. A thing with no hit points has no degree.
#[must_use]
pub const fn damage_degree(damage: u16, whole: u16) -> u8 {
    if damage == 0 || whole == 0 {
        return 0;
    }
    let (left, whole) = (whole.saturating_sub(damage) as u32, whole as u32);
    if left * 4 <= whole {
        3
    } else if left * 2 <= whole {
        2
    } else {
        1
    }
}

/// The side of a thing a blow comes through: the thing is in the tile `to`, `pos` eighths east
/// and south of its centre, and the striker stands in the tile `from`, facing `facing`. The
/// longer way decides; a diagonal goes by the striker's facing; in the thing's own tile, its
/// place in the tile, else the side the striker looks at.
pub(crate) fn side(from: (u16, u16), facing: Facing, to: (u16, u16), pos: (i8, i8)) -> Facing {
    let way = (
        i32::from(from.0) - i32::from(to.0),
        i32::from(from.1) - i32::from(to.1),
    );
    let (east, south) = if way == (0, 0) {
        (-i32::from(pos.0), -i32::from(pos.1))
    } else {
        way
    };
    let across = if east > 0 { Facing::East } else { Facing::West };
    let along = if south > 0 {
        Facing::South
    } else {
        Facing::North
    };
    match east.abs().cmp(&south.abs()) {
        Ordering::Greater => across,
        Ordering::Less => along,
        Ordering::Equal if way == (0, 0) => facing.opposite(),
        Ordering::Equal if matches!(facing, Facing::North | Facing::South) => along,
        Ordering::Equal => across,
    }
}

/// The side of the door on the `facing` edge of `(x, y)` that one standing in `from` strikes.
pub(crate) fn door_side(from: (u16, u16), (x, y, facing): (u16, u16, Facing)) -> Facing {
    let (x, y, facing) = door_key(x, y, facing);
    match facing {
        Facing::East | Facing::West if from.0 <= x => Facing::West,
        Facing::East | Facing::West => Facing::East,
        Facing::North | Facing::South if from.1 <= y => Facing::North,
        Facing::North | Facing::South => Facing::South,
    }
}

/// Remember a blow through `side` that left the thing with `damage` lost of `whole`: a scar
/// for each degree it has reached and has none for. A broken thing keeps none: it is a wreck.
pub(crate) fn mark(scars: &mut Vec<Facing>, damage: u16, whole: u16, side: Facing) {
    if damage >= whole {
        scars.clear();
        return;
    }
    let degree = usize::from(damage_degree(damage, whole));
    while scars.len() < degree {
        scars.push(side);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Facing::{East, North, South, West};

    #[test]
    fn a_blow_comes_through_the_side_toward_the_striker() {
        let at = (5, 5);
        // Beside it, whatever the striker faces.
        for facing in Facing::ALL {
            assert_eq!(side((4, 5), facing, at, (0, 0)), West);
            assert_eq!(side((6, 5), facing, at, (0, 0)), East);
            assert_eq!(side((5, 4), facing, at, (0, 0)), North);
            assert_eq!(side((5, 6), facing, at, (0, 0)), South);
            // From a distance: the longer way.
            assert_eq!(side((1, 4), facing, at, (0, 0)), West);
            assert_eq!(side((6, 9), facing, at, (0, 0)), South);
            assert_eq!(
                side((9, 3), facing, at, (3, 3)),
                East,
                "its place is no matter"
            );
        }
        // A diagonal: by the striker's facing.
        assert_eq!(side((3, 3), South, at, (0, 0)), North);
        assert_eq!(side((3, 3), North, at, (0, 0)), North);
        assert_eq!(side((3, 3), East, at, (0, 0)), West);
        assert_eq!(side((7, 7), West, at, (0, 0)), East);
        assert_eq!(side((7, 3), North, at, (0, 0)), North);
        assert_eq!(side((3, 7), East, at, (0, 0)), West);
        // In its own tile: by where it stands in the tile, else the side looked at.
        assert_eq!(side(at, North, at, (3, 0)), West);
        assert_eq!(side(at, North, at, (-3, 1)), East);
        assert_eq!(side(at, East, at, (1, -2)), South);
        assert_eq!(side(at, East, at, (0, 2)), North);
        assert_eq!(side(at, North, at, (0, 0)), South);
        assert_eq!(side(at, West, at, (2, 2)), East);
    }

    #[test]
    fn a_door_is_struck_on_the_striker_s_side_of_its_edge() {
        // The edge between (5, 5) and (5, 6), named from either tile.
        for edge in [(5, 5, South), (5, 6, North)] {
            assert_eq!(door_side((5, 5), edge), North);
            assert_eq!(door_side((2, 1), edge), North);
            assert_eq!(door_side((5, 6), edge), South);
            assert_eq!(door_side((9, 8), edge), South);
        }
        for edge in [(5, 5, East), (6, 5, West)] {
            assert_eq!(door_side((5, 5), edge), West);
            assert_eq!(door_side((6, 5), edge), East);
            assert_eq!(door_side((9, 0), edge), East);
        }
    }

    #[test]
    fn a_scar_for_each_degree_reached() {
        let mut scars = Vec::new();
        mark(&mut scars, 0, 18, West);
        assert!(scars.is_empty(), "a miss");
        mark(&mut scars, 3, 18, West);
        mark(&mut scars, 5, 18, North);
        assert_eq!(scars, [West], "no new degree");
        mark(&mut scars, 15, 18, North);
        assert_eq!(scars, [West, North, North], "two at once");
        mark(&mut scars, 18, 18, East);
        assert!(scars.is_empty(), "broken");
    }
}
