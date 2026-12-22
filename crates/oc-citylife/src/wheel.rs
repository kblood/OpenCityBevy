//! The big wheel of the funfair. Its axle runs along z; an angle of 0 has the first cabin at the bottom, and it turns so that the
//! cabins go towards the sea there.

use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// The foot of the wheel, under the hub.
pub const FOOT: Vec2 = Vec2::new(582.0, -128.0);
pub const RADIUS: f32 = 10.0;
/// The floor of a cabin hangs so far below the rim.
pub const HANG: f32 = 2.2;
/// How high the hub is over the ground.
pub const HUB: f32 = RADIUS + HANG + 0.3;
pub const CABINS: usize = 8;
/// Radians a second: once round in seventy-two.
pub const SPEED: f32 = TAU / 72.0;
/// Half of a cabin, along the wheel and along its axle; so far to each side of the wheel's middle its rim goes.
const CABIN: Vec2 = Vec2::new(0.68, 0.66);
const RIM: f32 = 1.05;
/// Where people get in and out, on the platform.
pub const GATE: Vec2 = Vec2::new(582.0, -126.3);
pub const PLATFORM: f32 = 0.25;
/// So close to the bottom, in radians, a cabin can be entered.
const DOOR: f32 = 0.2;
pub const FARE: i64 = 5;
/// The ride ends by itself after so many turns.
pub const TURNS: f32 = 3.0;

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// How far cabin `i` is from the bottom, in radians: negative before it.
pub fn from_bottom(i: usize, angle: f32) -> f32 {
    wrap(angle + i as f32 * TAU / CABINS as f32)
}

/// The middle of the floor of cabin `i`, from [`FOOT`] on the ground.
pub fn floor(i: usize, angle: f32) -> Vec3 {
    let a = from_bottom(i, angle);
    Vec3::new(a.sin() * RADIUS, HUB - HANG - a.cos() * RADIUS, 0.0)
}

/// Its speed at `speed` radians a second.
pub fn velocity(i: usize, angle: f32, speed: f32) -> Vec3 {
    let a = from_bottom(i, angle);
    Vec3::new(a.cos(), a.sin(), 0.0) * RADIUS * speed
}

/// Cabin `i` can be entered or left now.
pub fn at_gate(i: usize, angle: f32) -> bool {
    from_bottom(i, angle).abs() < DOOR
}
/// The cabin at the platform.
pub fn waiting(angle: f32) -> Option<usize> {
    (0..CABINS).find(|i| at_gate(*i, angle))
}

/// The wheel is solid: where somebody has to step aside to whom it would go through, by the shortest way out. `feet` is from
/// [`FOOT`], `wide` half as wide as they are, and `high` how tall.
pub fn aside(feet: Vec3, wide: f32, high: f32, angle: f32) -> Option<Vec3> {
    // The rim with its spokes, from its lower edge up. Under it only the cabins come past.
    let edge = RADIUS + 0.1;
    let half = (edge * edge - feet.x * feet.x).max(0.0).sqrt();
    if feet.z.abs() < RIM + wide && feet.y + high > HUB - half && feet.y < HUB + half {
        return Some(Vec3::new(feet.x, feet.y, (RIM + wide).copysign(feet.z)));
    }
    (0..CABINS).map(|i| feet - floor(i, angle)).find_map(|off| {
        let (x, z) = (CABIN.x + wide - off.x.abs(), CABIN.y + wide - off.z.abs());
        let meets = x > 0.0 && z > 0.0 && off.y < HANG && off.y + high > -0.1;
        meets.then(|| feet + if x < z { Vec3::X * x.copysign(off.x) } else { Vec3::Z * z.copysign(off.z) })
    })
}

/// It gets going and stops gently.
pub fn speed(now: f32, runs: bool, dt: f32) -> f32 {
    let to = if runs { SPEED } else { 0.0 };
    now + (to - now).clamp(-SPEED * dt / 3.0, SPEED * dt / 3.0)
}
