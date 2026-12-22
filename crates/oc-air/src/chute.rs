//! A person under a parachute.

use crate::{GRAVITY, land::Land};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// Below this height it does not open any more, metres.
pub const LOWEST: f32 = 12.0;
/// How fast one comes down: hands off, and with the brakes pulled.
const SINK: f32 = 5.2;
const FLARED: f32 = 2.6;
const GLIDE: f32 = 7.0;

/// Seen from its owner: how it opens, turns and lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chute {
    pub yaw: f32,
    /// 0 packed, 1 full.
    pub open: f32,
    /// How far it leans into a turn, 1 left. For the drawing.
    pub lean: f32,
}

impl Chute {
    pub fn new(yaw: f32) -> Chute {
        Chute { yaw, open: 0.0, lean: 0.0 }
    }

    /// One step. `steer.x` is 1 to the right; `steer.y` 1 dives, -1 brakes. Returns true on the ground or in the water.
    pub fn step(&mut self, at: &mut Vec3, velocity: &mut Vec3, steer: Vec2, land: &Land, dt: f32) -> bool {
        self.open = (self.open + dt / 0.9).min(1.0);
        self.lean += (-steer.x - self.lean) * (3.0 * dt).min(1.0);
        self.yaw += self.lean * 1.1 * dt;
        let brake = (-steer.y).clamp(0.0, 1.0);
        let dive = steer.y.clamp(0.0, 1.0);
        let sink = SINK + (FLARED - SINK) * brake + 3.5 * dive;
        let ahead = crate::ahead(self.yaw) * GLIDE * (1.0 - 0.75 * brake + 0.4 * dive) + land.wind;
        let want = Vec3::new(ahead.x, -sink, ahead.y);
        // The cloth catches the fall within a second or two, softly.
        let hold = self.open * self.open;
        velocity.y -= GRAVITY * (1.0 - hold) * dt;
        *velocity += (want - *velocity) * (2.6 * hold * dt).min(1.0);
        let next = *at + *velocity * dt;
        // Walls: it slides along them and goes on down.
        let (free, wall) = land.solids.slide(next.xz(), 0.35, next.y + 0.3, next.y + 1.7);
        if let Some(way) = wall {
            let into = velocity.xz().dot(way).min(0.0);
            velocity.x -= way.x * into;
            velocity.z -= way.y * into;
        }
        *at = Vec3::new(free.x, next.y, free.y);
        let floor = land.floor(free, at.y.max(next.y) + 0.6);
        if at.y <= floor.height {
            at.y = floor.height;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STEP;
    use oc_city::collide::World;

    #[test]
    fn it_catches_a_fall_and_steers() {
        let world = World::default();
        let land = Land { solids: &world, wind: Vec2::ZERO };
        let mut downs = Vec::new();
        for steer in [Vec2::ZERO, Vec2::new(-1.0, 0.0), Vec2::new(0.0, -1.0)] {
            let mut c = Chute::new(0.0);
            let (mut at, mut v) = (Vec3::Y * 90.0, Vec3::new(0.0, -28.0, 25.0));
            let mut t = 0.0;
            while !c.step(&mut at, &mut v, steer, &land, STEP) {
                t += STEP;
                assert!(t < 60.0 && at.is_finite());
            }
            assert!(v.y > -6.0, "a landing one walks away from: {v}");
            downs.push((c.yaw, t));
        }
        assert!(downs[1].0 > 3.0, "left is left: {downs:?}");
        assert!(downs[2].1 > downs[0].1 * 1.3, "brakes keep it up: {downs:?}");
    }
}
