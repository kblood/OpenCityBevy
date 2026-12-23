//! Eyes: a plate each, on which the game's shader draws white, iris, pupil, lashes and lid, or from afar a dark spot. [`eye`] is the
//! same drawing on the CPU, for the menus: whoever changes one changes the other, `eye_at` in assets/sky/retro.wesl.

use crate::{
    looks::Looks,
    rig::smooth,
    sculpt::{Shape, rgb},
};
use glam::{FloatExt, Vec2, Vec3};

/// The material's code for an eye. Its colour is the lid's; its texture coordinates run from -1 to 1 over the plate, counted on by 4
/// for each colour of the iris (across) and each stage of the lids (up).
pub const EYE: u8 = 69;
/// Half the width and height of the plate, on a body of 1.78 m.
pub const HALF: Vec2 = Vec2::new(0.0150, 0.0125);
/// Three browns, green, blue and grey.
pub const IRISES: [u32; 6] = [0x5a3620, 0x7a4e28, 0x8a6c34, 0x55804e, 0x4878a8, 0x748896];
const WHITE: Vec3 = Vec3::new(0.92, 0.91, 0.88);
const LASH: Vec3 = Vec3::new(0.12, 0.09, 0.09);
/// The spot, and the pupil.
const DARK: Vec3 = Vec3::new(0.090, 0.094, 0.110);
/// From so few dots across it is only a spot, from so many on the whole eye.
const DOTS: [f32; 2] = [2.6, 4.4];

/// The colour of somebody's eyes, one of [`IRISES`]. New clothes and dyed hair do not change it.
pub fn iris(l: &Looks) -> usize {
    let own = l.size.to_bits().wrapping_mul(0x9E37_79B9) >> 24;
    let of: &[usize] = match rgb(l.skin)[0] {
        0..0xa8 => &[0, 0, 1, 0],
        0xa8..0xe0 => &[0, 1, 1, 2],
        _ => &[4, 1, 3, 5, 2, 4, 0, 1],
    };
    of[own as usize % of.len()]
}

/// How far the lids are down after so many seconds: 0 open, 1 half, 2 shut. People blink every few seconds, each in a time of their own.
pub fn lids(seconds: f32) -> f32 {
    const EVERY: f32 = 3.7;
    let turn = (seconds / EVERY).floor();
    let from_blink = (seconds / EVERY - turn - (0.1 + 0.8 * (turn * 0.618).fract())) * EVERY;
    match from_blink.abs() {
        away if away < 0.050 => 2.0,
        away if away < 0.095 => 1.0,
        _ => 0.0,
    }
}

/// Where the corners of the eyes in `shape` are on them, with the lids so far down.
pub fn corners(shape: &Shape, lids: f32) -> impl Iterator<Item = (usize, [f32; 2])> + '_ {
    shape.eyes.iter().map(move |(i, [x, y])| (usize::from(*i), [*x, y + 4.0 * lids]))
}

/// The colour at a place on an eye, nothing beside it. `dot` is how much of the texture coordinates a dot of the picture covers.
pub fn eye(uv: Vec2, dot: Vec2, lid: Vec3) -> Option<Vec3> {
    let band = ((uv + 2.0) * 0.25).floor();
    let p = uv - 4.0 * band;
    let across = 2.0 / dot.x.min(dot.y * HALF.y / HALF.x).max(0.001);
    let whole = smooth((across - DOTS[0]) / (DOTS[1] - DOTS[0]));
    // Of few dots the dark parts are larger, or they would drown in the white.
    let few = 1.0 - smooth((across - DOTS[1]) / DOTS[1]);
    let round = 1.0 - p.x * p.x;
    let low = -0.60 * round;
    let high = (0.68 * round).lerp(low, 0.5 * band.y.min(2.0));
    let there =
        if whole < 0.5 { p.x.abs() < 0.77 } else { p.y > low - 0.5 * dot.y && p.y < (high + 0.24).max(0.98 * round.max(0.0).sqrt()) };
    if !there {
        return None;
    }
    let soft = |by: f32, dot: f32| (by / dot.max(0.001) + 0.5).clamp(0.0, 1.0);
    let from_middle = Vec2::new(p.x, (p.y - 0.04) * HALF.y / HALF.x).length();
    let mut c = WHITE * 0.72.lerp(1.0, ((high - p.y) * 2.0).clamp(0.0, 1.0));
    let iris = Vec3::from(rgb(IRISES[(band.x.max(0.0) as usize).min(IRISES.len() - 1)]).map(|v| f32::from(v) / 255.0));
    c = c.lerp(iris, soft(0.45 - from_middle, dot.x));
    c = c.lerp(DARK, soft(0.21 + 0.17 * few - from_middle, dot.x));
    c = c.lerp(lid, soft(low - p.y, dot.y));
    c = c.lerp(LASH, soft(p.y - high + 0.06 + 0.12 * few, dot.y));
    c = c.lerp(lid, soft(p.y - high - 0.22, dot.y));
    Some(DARK.lerp(c, whole))
}
