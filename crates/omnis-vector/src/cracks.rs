//! The mark of a damaged thing (combat in feet step 12; the owner, 2026-11-26: "cracks drawn on
//! it", growing with the damage): how far gone a thing is as a degree, and the run of a crack
//! down a face. An object's faces (`shapes`) and a door's leaf (`doorway`) lay the same run on
//! their own surfaces, by the thing's own number, so it is cracked the same way every time it
//! is drawn and a worse degree keeps the cracks it had.

/// Pieces in one crack.
pub const PIECES: usize = 3;
/// Where a crack begins, as a share of the face's height.
const TOP: f32 = 0.95;
/// How far a piece drops, as a share of the face's height: the least and the spread.
const DROP: (f32, f32) = (0.15, 0.1);
/// How far a piece runs sideways, as a share of the face's width: the least and the spread.
const JOG: (f32, f32) = (0.06, 0.08);
/// The cracks keep this share of the face's width clear at either side.
const MARGIN: f32 = 0.12;

/// How damaged a thing is that has lost `damage` of `whole` hit points: 0 whole, 1 any loss,
/// 2 at or below half left, 3 at or below a quarter. A thing with no hit points is not marked.
#[must_use]
pub const fn stage(damage: u16, whole: u16) -> u8 {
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

/// A share of one in `[0, 1)` for the `n`th choice of the thing numbered `seed`: the same every
/// time.
#[must_use]
pub(crate) fn chance(seed: u32, n: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ n.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    #[allow(clippy::cast_precision_loss)]
    let share = (x >> 8) as f32 / (1u32 << 24) as f32;
    share
}

/// A number for a thing from its name (FNV-1a).
#[must_use]
pub(crate) fn seed_of(name: &str) -> u32 {
    let step = |hash: u32, byte: &u8| (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193);
    name.as_bytes().iter().fold(0x811C_9DC5, step)
}

/// The `k`th crack of the thing numbered `seed`: its points down a face, each `(across, up)`
/// as shares of the face's width and height, from near the top, jogging from side to side.
#[must_use]
pub(crate) fn run(seed: u32, k: u32) -> [(f32, f32); PIECES + 1] {
    let pick = |n: u32| chance(seed, 0x00C0_FFEE ^ (k * 16 + n));
    let span = 1.0 - 2.0 * MARGIN;
    let mut at = (MARGIN + span * pick(0), TOP);
    let mut way = if pick(1) < 0.5 { -1.0 } else { 1.0 };
    let mut points = [at; PIECES + 1];
    let mut n = 2;
    for point in points.iter_mut().skip(1) {
        let across = at.0 + way * (JOG.0 + JOG.1 * pick(n));
        // Turned back at the margin rather than run off the face.
        let across = if (MARGIN..=1.0 - MARGIN).contains(&across) {
            across
        } else {
            at.0 - way * (JOG.0 + JOG.1 * pick(n))
        };
        at = (across, at.1 - (DROP.0 + DROP.1 * pick(n + 1)));
        *point = at;
        way = -way;
        n += 2;
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_goes_down_a_face_inside_it_and_is_its_thing_s_own() {
        for seed in 0..400 {
            for k in 0..3 {
                let points = run(seed, k);
                assert!((points[0].1 - TOP).abs() < 1e-6);
                for pair in points.windows(2) {
                    assert!(pair[1].1 < pair[0].1, "down: {points:?}");
                    assert!((pair[1].0 - pair[0].0).abs() >= JOG.0 - 1e-6, "it jogs");
                }
                for (across, up) in points {
                    assert!((0.0..=1.0).contains(&across), "{points:?}");
                    assert!((0.2..=1.0).contains(&up), "{points:?}");
                }
                assert_eq!(run(seed, k), points);
            }
            assert_ne!(run(seed, 0), run(seed, 1));
            assert_ne!(run(seed, 0), run(seed + 1, 0));
        }
    }
}
