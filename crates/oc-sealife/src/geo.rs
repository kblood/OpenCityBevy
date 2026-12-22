//! Ways, turns and luck.

use glam::{Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

pub fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
pub fn lift(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}
/// The way a yaw looks, on the ground: 0 is +z.
pub fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
pub fn yaw_of(way: Vec2) -> f32 {
    way.x.atan2(way.y)
}
/// Between -PI and PI.
pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}
/// Turns a yaw towards another one, by at most so much.
pub fn turn(from: f32, to: f32, most: f32) -> f32 {
    wrap(from + wrap(to - from).clamp(-most, most))
}
/// Goes towards a value, the faster the farther.
pub fn ease(from: f32, to: f32, rate: f32, dt: f32) -> f32 {
    from + (to - from) * (1.0 - (-rate * dt).exp())
}
pub fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// How a body is turned: nose up by `pitch`, left side up by `roll`.
pub fn facing(yaw: f32, pitch: f32, roll: f32) -> Quat {
    Quat::from_euler(glam::EulerRot::YXZ, yaw, -pitch, roll)
}
/// Whether an hour lies in a span that may go over midnight.
pub fn within(hour: f32, (from, to): (f32, f32)) -> bool {
    if from <= to { (from..to).contains(&hour) } else { hour >= from || hour < to }
}

/// Our own random numbers: the same seed gives the same sea.
#[derive(Clone, Copy, Debug)]
pub struct Luck(pub u64);
impl Luck {
    pub fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// From 0 up to, but not, 1.
    pub fn unit(&mut self) -> f32 {
        (self.roll() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.roll() % n.max(1) as u64) as usize
    }
    pub fn often(&mut self, share: f32) -> bool {
        self.unit() < share
    }
    /// Somewhere in a ball around nothing, one metre round.
    pub fn ball(&mut self) -> Vec3 {
        let (yaw, up) = (self.between(-PI, PI), self.between(-1.0, 1.0));
        lift(ahead(yaw) * (1.0 - up * up).sqrt(), up) * self.unit().cbrt()
    }
}
