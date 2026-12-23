//! The wood round the country. Everybody is stopped at the edge of [`LAND`], which stays as it is; a few steps behind it the fields
//! end at trees instead of going on for nobody. Out of anybody's reach, so none of it is solid. Farther out the woods are only a colour
//! of the ground, `woodland` in `assets/sky/retro.wesl`.

use crate::{
    chance,
    pieces::Piece,
    plants::clump,
    shape::{Look, PLAIN, Shape, shade},
};
use glam::{Vec2, Vec3};
use oc_city::collide::LAND;

/// The first bushes stand this far behind the line, so that a camera behind somebody who turns their back on it sees no tree from
/// inside.
pub const GAP: f32 = 4.5;
/// Nearer than this a stretch is drawn with all its trees' parts.
pub const NEAR: f32 = 170.0;
/// A stretch is this long.
const LONG: f32 = 240.0;
/// From tree to tree, and from row to row.
const STEP: f32 = 8.0;
/// No tree stands farther out than this.
pub const DEEP: f32 = 130.0;
/// The fields lie this low.
const FIELD: f32 = -0.12;
/// The wood keeps this far from the headlands' sea walls.
const COAST: f32 = 11.0;
const NEEDLES: [u32; 3] = [0x3d5a36, 0x456339, 0x37523a];
const LEAVES: [u32; 3] = [0x587339, 0x64803f, 0x6f8347];
const BARK: u32 = 0x57483a;

/// One side of the country: where its wood begins, along which way and how far, and which way is out.
struct Side {
    from: Vec2,
    along: Vec2,
    out: Vec2,
    long: f32,
}

fn sides() -> [Side; 3] {
    let (low, high) = LAND;
    let wide = high.x - COAST - low.x;
    // The west one closes both corners.
    let corner = DEEP;
    [
        Side { from: Vec2::new(low.x, low.y - corner), along: Vec2::Y, out: Vec2::NEG_X, long: high.y - low.y + 2.0 * corner },
        Side { from: low, along: Vec2::X, out: Vec2::NEG_Y, long: wide },
        Side { from: Vec2::new(low.x, high.y), along: Vec2::X, out: Vec2::Y, long: wide },
    ]
}

/// The waves in which the front of the wood wanders: how high, how many radians a metre, and how much farther on they are on the next
/// side. `rim_bay` in `assets/sky/retro.wesl` has them too, for the woods that are only a colour of the ground begin there.
pub(crate) const WAVES: [[f32; 3]; 3] = [[10.0, 0.019, 2.1], [6.5, 0.047, 1.0], [2.5, 0.13, 0.0]];

/// How far back the wood steps here, up to 38 m: bays and tongues, or it would be a hedge along a ruler from the air.
pub(crate) fn bay(side: i32, at: f32) -> f32 {
    WAVES.iter().map(|[high, turns, next]| high * (1.0 + (at * turns + side as f32 * next).sin())).sum()
}

/// How many rows deep the wood is at a place along it, and whether firs grow there rather than leafy trees.
fn grown(seed: i32, at: f32) -> (i32, bool) {
    let deep = (at * 0.021 + seed as f32).sin() + 0.6 * (at * 0.057 + 2.0 * seed as f32).sin();
    ((5.0 + 1.4 * deep).round() as i32, (at * 0.013 + 1.7 * seed as f32).sin() > -0.25)
}

fn tree(out: &mut Shape, foot: Vec3, seed: i32, fir: bool, front: bool, near: bool) {
    let size = 0.85 + 0.5 * chance(seed, 1, 60);
    let pick = (chance(seed, 2, 60) * 3.0) as usize;
    let colour = shade(if fir { NEEDLES } else { LEAVES }[pick], 0.88 + 0.22 * chance(seed, 3, 60));
    let up = |y: f32| foot + Vec3::Y * y * size;
    let leaf = (colour, Look::Leaf, PLAIN);
    if !near {
        let (r, y, high) = if fir { (2.3, 0.9, 8.4) } else { (3.1, 1.2, 5.6) };
        out.cone(up(y), [r * size, 0.0], high * size, 4, leaf, false);
        return;
    }
    if front {
        out.cone(foot, [0.24 * size, 0.16 * size], 2.6 * size, 3, (BARK, Look::Wood, PLAIN), false);
    }
    if fir {
        out.cone(up(0.9), [2.3 * size, 0.0], 4.6 * size, 5, (shade(colour, 0.86), Look::Leaf, PLAIN), false);
        out.cone(up(3.6), [1.7 * size, 0.0], 5.7 * size, 5, leaf, false);
    } else {
        clump(out, up(4.3), [2.7 * size, 3.1 * size], 5, seed, colour, front);
    }
}

/// The stretches of the wood, each once with all it has and once for whoever is far away.
pub fn woods() -> Vec<Piece> {
    let mut all = Vec::new();
    for (n, side) in sides().iter().enumerate() {
        let n = n as i32;
        let trees = (side.long / STEP) as i32;
        let each = (LONG / STEP) as i32;
        for from in (0..trees).step_by(each as usize) {
            let draw = |near: bool| {
                let mut s = Shape::default();
                for i in from..(from + each).min(trees) {
                    let along = (i as f32 + 0.5) * STEP;
                    let (rows, fir) = grown(n, along);
                    for row in 0..=rows {
                        // It thins out where nobody comes.
                        if chance(n * 8 + row, i, 61) < 0.22 * (row - 3) as f32 {
                            continue;
                        }
                        let seed = (n * 8 + row) * 4096 + i;
                        let off = Vec2::new(chance(seed, 4, 60) - 0.5, chance(seed, 5, 60)) * STEP * Vec2::new(0.8, 0.45);
                        let far = GAP + bay(n, along) + if row == 0 { 0.5 } else { (row as f32 - 0.5).powf(1.35) * STEP } + off.y;
                        let p = side.from + side.along * (along + off.x) + side.out * far;
                        let foot = Vec3::new(p.x, FIELD, p.y);
                        if row > 0 {
                            tree(&mut s, foot, seed, fir == (chance(seed, 6, 60) < 0.85), row == 1, near);
                        } else if near {
                            // The bushes at its foot hide what lies between the trunks.
                            let wide = 1.6 + 1.3 * chance(seed, 7, 60);
                            let colour = shade(LEAVES[(chance(seed, 8, 60) * 3.0) as usize], 0.8);
                            clump(&mut s, foot + Vec3::Y * 0.15, [wide, 1.7], 4, seed, colour, false);
                        }
                    }
                }
                s
            };
            let (near, far) = (draw(true), draw(false));
            // Both steps must agree on where the stretch is.
            let (low, high) = near.bounds();
            all.push(Piece { low, high, from: 0.0, until: NEAR, shape: near });
            all.push(Piece { low, high, from: NEAR, until: f32::MAX, shape: far });
        }
    }
    all
}
