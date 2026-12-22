//! Reeds, mangroves and palms. Where they grow follows from the ground and the same dice every time.

use crate::{
    chance,
    land::clear,
    shape::{Brick, Look, PLAIN, Shape, shade},
    spots::SPOTS,
};
use glam::{Vec2, Vec3};
use oc_city::outland::{CAMP, HUMMOCK, KNOLLS, LANDING, MARSH, SEA, TRAILHEAD, lay};
use std::sync::LazyLock;

const REEDS: [u32; 4] = [0x7d8a45, 0x948d4e, 0x67753b, 0x857c42];
const LEAVES: [u32; 3] = [0x4f6b38, 0x5a7440, 0x465f35];
const ROOT: u32 = 0x5d4c39;

/// Reeds stand in patches, in shallow water and on wet banks.
fn reedy(p: Vec2, i: i32, j: i32) -> bool {
    let patch = (p.x * 0.052).sin() * (p.y * 0.067 + 0.8).sin() + 0.45 * (p.x * 0.17 + p.y * 0.13).sin();
    (-2.55..-1.5).contains(&lay(p)) && clear(p, 1.0) && chance(i, j, 31) < 0.55 + 0.6 * patch
}

/// The reeds of a piece of the wetland: blades one by one from near, or a few big tufts from far.
pub fn reeds(out: &mut Shape, (low, high): (Vec2, Vec2), near: bool) {
    let step = if near { 3.2 } else { 9.6 };
    let (from, to) = ((low / step).ceil(), (high / step).ceil());
    for j in from.y as i32..to.y as i32 {
        for i in from.x as i32..to.x as i32 {
            let p = (Vec2::new(i as f32, j as f32) + Vec2::new(chance(i, j, 1), chance(i, j, 2)) * 0.8) * step;
            if !reedy(p, i, j) {
                continue;
            }
            let colour = shade(REEDS[(chance(i, j, 3) * 4.0) as usize], 0.88 + 0.24 * chance(i, j, 4));
            let foot = Vec3::new(p.x, SEA - 0.5, p.y);
            let tall = 1.9 + 1.0 * chance(i, j, 5);
            if !near {
                out.cone(foot, [2.3, 0.0], tall * 0.95, 4, (colour, Look::Leaf, PLAIN), false);
                continue;
            }
            for k in 0..4 {
                let way = Vec2::from_angle((k as f32 + chance(i, j, 6 + k)) * std::f32::consts::FRAC_PI_2);
                let (away, side) = (Vec3::new(way.x, 0.0, way.y), Vec3::new(-way.y, 0.0, way.x) * 0.13);
                let (base, tip) = (foot + away * 0.3, foot + away * 0.75 + Vec3::Y * tall * (0.75 + 0.25 * chance(i, j, 10 + k)));
                out.leaf([base - side, base + side, tip], colour);
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Tree {
    pub foot: Vec3,
    pub size: f32,
    pub seed: i32,
}

/// The wetland's trees. They stand where even the flattest boat runs aground first.
pub static MANGROVES: LazyLock<Vec<Tree>> = LazyLock::new(|| {
    const STEP: f32 = 6.5;
    let (from, to) = ((MARSH.0 / STEP).ceil().as_ivec2(), (MARSH.1 / STEP).floor().as_ivec2());
    let mut out = Vec::new();
    for j in from.y..to.y {
        for i in from.x..to.x {
            let p = (Vec2::new(i as f32, j as f32) + Vec2::new(chance(i, j, 21), chance(i, j, 22)) * 0.7) * STEP;
            let h = lay(p);
            let wooded = KNOLLS[4..].iter().any(|k| k.ring(p) < 1.0);
            // Yards and camps are kept free, the edge of the country is thinly grown.
            let kept = [LANDING, CAMP, TRAILHEAD, HUMMOCK].iter().any(|k| k.ring(p) < 0.95);
            let free = !kept && clear(p, 3.0) && SPOTS.iter().all(|s| crate::flat(s.place()).distance(p) > 2.5);
            if (-1.9..-0.4).contains(&h) && free && chance(i, j, 23) < if wooded { 0.85 } else { 0.22 } {
                out.push(Tree { foot: Vec3::new(p.x, h, p.y), size: 0.8 + 0.5 * chance(i, j, 24), seed: i * 7919 + j });
            }
        }
    }
    out
});

pub fn mangrove(out: &mut Shape, t: &Tree, near: bool) {
    let leaves = shade(LEAVES[(chance(t.seed, 1, 0) * 3.0) as usize], 0.9 + 0.2 * chance(t.seed, 2, 0));
    let (s, up) = (t.size, |y: f32| t.foot + Vec3::Y * y * t.size);
    let sides = if near { 6 } else { 4 };
    let wood = (ROOT, Look::Wood, PLAIN);
    out.cone(up(-0.2), [0.24 * s, 0.13 * s], 2.6 * s, if near { 5 } else { 3 }, wood, false);
    let leaf = (leaves, Look::Leaf, PLAIN);
    out.cone(up(1.7), [0.5 * s, 2.3 * s], 0.9 * s, sides, leaf, false);
    out.cone(up(2.6), [2.3 * s, 0.4 * s], 1.7 * s, sides, leaf, true);
    if !near {
        return;
    }
    // Roots like stilts, and a second, smaller crown to one side.
    for k in 0..5 {
        let way = Vec2::from_angle((k as f32 + chance(t.seed, 3, k)) * std::f32::consts::TAU / 5.0);
        let (away, side) = (Vec3::new(way.x, 0.0, way.y) * s, Vec3::new(-way.y, 0.0, way.x) * 0.09 * s);
        let (foot, knee) = (up(-0.35) + away * 1.2, up(1.0) + away * 0.1);
        out.leaf([foot, knee - side, knee + side], shade(ROOT, 0.9));
    }
    let way = Vec2::from_angle(chance(t.seed, 4, 0) * std::f32::consts::TAU) * 1.5 * s;
    let side = up(2.2) + Vec3::new(way.x, 0.0, way.y);
    out.cone(side, [1.3 * s, 0.2 * s], 1.3 * s, 5, (shade(leaves, 1.1), Look::Leaf, PLAIN), false);
}

/// A trunk that stops boats, cars and people. Its feet are `t.foot`.
pub fn trunk(t: &Tree) -> Brick {
    Brick::on(t.foot - Vec3::Y * 0.5, [0.5 * t.size, 3.2 * t.size, 0.5 * t.size], ROOT).unseen()
}

/// A palm, its trunk solid.
pub fn palm(out: &mut Shape, foot: Vec3, size: f32, seed: i32) {
    let height = (4.6 + 1.6 * chance(seed, 1, 9)) * size;
    out.cone(foot - Vec3::Y * 0.1, [0.21 * size, 0.13 * size], height + 0.1, 5, (0x8c7a5c, Look::Wood, PLAIN), false);
    out.bricks.push(Brick::on(foot, [0.34, height, 0.34], 0x8c7a5c).unseen());
    let top = foot + Vec3::Y * height;
    for k in 0..8 {
        let way = Vec2::from_angle((k as f32 + 0.5 * chance(seed, k, 8)) * std::f32::consts::TAU / 8.0);
        let (away, side) = (Vec3::new(way.x, 0.0, way.y) * size, Vec3::new(-way.y, 0.0, way.x) * 0.34 * size);
        let bend = top + away * 1.3 + Vec3::Y * 0.35 * size;
        let tip = top + away * 2.7 - Vec3::Y * (0.7 + 0.5 * chance(seed, k, 7)) * size;
        let colour = shade(0x5f7f3c, 0.9 + 0.2 * chance(seed, k, 6));
        out.leaf([top, bend - side, bend + side], colour);
        out.leaf([tip, bend + side, bend - side], colour);
    }
}
