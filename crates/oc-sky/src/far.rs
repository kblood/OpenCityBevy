//! What stands beyond the streets: the sky's dome, tall buildings that stay as shapes in the haze, boats and a beacon on the
//! sea, birds, and the rain, which the vertex shader keeps falling round the camera.

use crate::{
    Roll,
    mesh::{Paint, Shape, code},
};
use glam::Vec3;
use oc_city::export::{City, HIDDEN};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Farther than any land is drawn, or its edge would cut the ground off, and nearer than the camera's end.
pub const DOME: f32 = 3800.0;
/// Rain falls in this box round the camera.
pub const RAIN_BOX: Vec3 = Vec3::new(38.0, 26.0, 38.0);
/// Flakes fill only so much of it: as few of them as there are streaks would look lost in all of it. The shader has it too.
pub const SNOW_BOX: f32 = 0.6;
pub const STREAKS: usize = 1100;
/// Birds are repeated on squares of this size.
pub const BIRD_BOX: f32 = 500.0;

/// The dome, seen from inside; it moves with the camera.
pub fn dome() -> Shape {
    let mut s = Shape::default();
    let paint = Paint::new(0xffffff, code::DOME);
    let at = |i: usize, e: f32| {
        let a = i as f32 / 16.0 * TAU;
        Vec3::new(a.sin() * e.cos(), e.sin(), a.cos() * e.cos()) * DOME
    };
    for pair in [-0.5f32, 0.0, 0.35, 0.8, 1.2, FRAC_PI_2].windows(2) {
        for i in 0..16 {
            s.quad([at(i + 1, pair[0]), at(i, pair[0]), at(i, pair[1]), at(i + 1, pair[1])], Vec3::Y, [0.0; 4], paint);
        }
    }
    s
}

/// Tall buildings as plain boxes, a little smaller than the real ones, which hide them while they are near.
pub fn skyline(city: &City) -> Shape {
    let mut s = Shape::default();
    for (i, b) in city.tiles.iter().flat_map(|t| &t.boxes).enumerate() {
        let [w, h, d] = b.size;
        if b.flags & HIDDEN == 0 && b.pitch == 0.0 && b.centre[1] + h / 2.0 > 15.0 && w.min(d) > 9.0 && h > 5.0 {
            let paint = Paint::new(b.colour, code::FAR).extra((i % 127) as u8);
            s.block(Vec3::from(b.centre), b.yaw, Vec3::new(w - 0.8, h - 0.6, d - 0.8), 31, paint);
        }
    }
    s
}

/// The beacon's lamp.
pub const BEACON: Vec3 = Vec3::new(842.0, 15.6, -236.0);
/// How bright the beacon is: one sweep every seven seconds.
pub fn beacon(seconds: f64) -> f32 {
    let t = (seconds % 7.0) as f32;
    (1.0 - (t - 0.35).abs() / 0.35).max(0.0)
}

/// Boats at anchor off the quay, and the beacon on its rock. All beyond the edge of the world.
pub fn sea_things() -> Shape {
    let mut s = Shape::default();
    let lit = |hex: u32| Paint::new(hex, code::LIT);
    let sea = -2.0;
    let glow = |s: &mut Shape, at: Vec3, hex: u32| s.block(at, 0.0, Vec3::splat(0.35), 63, Paint::new(hex, code::NIGHT));
    for (i, (x, z, yaw)) in [(676.0, 96.0, 0.5), (702.0, -58.0, 2.2), (731.0, 214.0, 1.2), (690.0, 388.0, 0.1)].into_iter().enumerate() {
        let foot = Vec3::new(x, sea, z);
        let turn = |a: f32, up: f32, b: f32| {
            let (sin, cos) = f32::sin_cos(yaw);
            foot + Vec3::new(a * cos + b * sin, up, b * cos - a * sin)
        };
        let hull = [0xe9e4d6, 0x2f5f7a, 0xb0463c, 0xe9e4d6][i];
        s.block(turn(0.0, 0.35, 0.0), yaw, Vec3::new(2.4, 1.1, 7.0), 63, lit(hull));
        s.block(turn(0.0, 0.40, 4.0), yaw, Vec3::new(1.3, 0.9, 1.6), 63, lit(hull));
        s.block(turn(0.0, 1.2, -0.8), yaw, Vec3::new(1.6, 0.8, 2.6), 63, lit(0xd8d3c4));
        s.post(turn(0.0, 0.8, 0.8), 0.07, 9.0, lit(0xb8b2a2));
        // The sail is folded on its boom.
        s.block(turn(0.0, 2.3, -1.2), yaw, Vec3::new(0.35, 0.35, 3.8), 63, lit(0xf0ece0));
        glow(&mut s, turn(0.0, 10.0, 0.8), 0xfff2c8);
    }
    // A freighter far out, half lost in the haze.
    let (x, z) = (930.0, 170.0);
    s.block(Vec3::new(x, sea + 3.0, z), 0.0, Vec3::new(14.0, 7.0, 96.0), 63, lit(0x5b2f2c));
    s.block(Vec3::new(x, sea + 12.0, z - 38.0), 0.0, Vec3::new(12.0, 12.0, 12.0), 63, lit(0xd6d0c0));
    for (k, hex) in [0x2f6a7c, 0xb7743a, 0x7c8a4a, 0x9a3f36, 0x3c5686].into_iter().enumerate() {
        let high = 5.0 + 2.6 * (k % 3) as f32;
        s.block(Vec3::new(x, sea + 6.5 + high / 2.0, z - 18.0 + k as f32 * 13.0), 0.0, Vec3::new(12.0, high, 12.0), 63, lit(hex));
    }
    for (dz, up) in [(-38.0, 19.0), (46.0, 9.0)] {
        glow(&mut s, Vec3::new(x, sea + up, z + dz), 0xffe2a8);
    }
    // The rock and the tower.
    let rock = Vec3::new(BEACON.x, sea, BEACON.z);
    s.block(rock, 0.4, Vec3::new(17.0, 3.4, 12.0), 63, lit(0x5a564e));
    s.block(rock + Vec3::new(2.0, 1.4, 1.0), 1.1, Vec3::new(10.0, 3.0, 9.0), 63, lit(0x6a655b));
    for (k, hex) in [0xe6e1d4, 0xb6402f, 0xe6e1d4, 0xb6402f].into_iter().enumerate() {
        s.post(rock + Vec3::Y * (2.8 + 3.4 * k as f32), 2.0 - 0.22 * k as f32, 3.4, lit(hex));
    }
    s.block(rock + Vec3::Y * 17.6, 0.0, Vec3::new(1.7, 2.4, 1.7), 63, lit(0x2a2f33));
    s
}

/// Rain streaks: each has its place in the box in `at`, its corners in `uv`, and in `extra` how much rain it takes to see it.
pub fn rain() -> Shape {
    let mut s = Shape::default();
    let mut roll = Roll(3);
    for i in 0..STREAKS {
        let p = Vec3::new(roll.unit(), roll.unit(), roll.unit());
        let rank = (i * 127 / STREAKS) as u8;
        s.quad([p; 4], Vec3::Y, [-1.0, 1.0, 1.0, 0.0], Paint::new(0xc4d4e2, code::RAIN).extra(rank));
    }
    s
}

/// Gulls in loose flocks. `at` is the flock's place on its square (x, z) and its height (y); the normal says where the bird is in
/// its flock, `uv.x` is the wing, `extra` the moment of its beat.
pub fn birds() -> Shape {
    let mut s = Shape::default();
    let mut roll = Roll(11);
    for _ in 0..4 {
        let flock = Vec3::new(roll.unit(), roll.between(26.0, 52.0), roll.unit());
        for _ in 0..6 {
            let own = Vec3::new(roll.both(), roll.both() * 0.5, roll.both());
            let beat = (roll.unit() * 127.0) as u8;
            for side in [-1.0, 1.0] {
                s.quad([flock; 4], own, [0.0, 1.0, side, -1.0], Paint::new(0x6e747a, code::BIRD).extra(beat));
            }
        }
    }
    s
}
