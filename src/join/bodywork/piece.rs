//! Light pieces of bodywork. They keep the car's motion, spin about their own middle,
//! bounce, and slide on the outside of the panel until the road brings them to rest.

use bevy::prelude::{Quat, Vec2, Vec3};
use oc_city::collide::{Kind, Obb, World};

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub at: Vec3,
    pub turn: Quat,
    pub velocity: Vec3,
    spin: Vec3,
    down: Vec3,
    pub lying: bool,
    pub still: bool,
}

impl Piece {
    pub fn new(at: Vec3, turn: Quat, inward: Vec3, speed: Vec3, slot: usize) -> Piece {
        let down = inward.normalize_or(Vec3::NEG_Y);
        Piece {
            at,
            turn,
            down,
            velocity: speed - turn * down * 2.2 + Vec3::Y * 2.0,
            spin: Vec3::new(2.0, 5.0 - slot as f32, 3.0),
            lying: false,
            still: false,
        }
    }

    pub fn kick(&mut self, velocity: Vec2) {
        self.velocity = Vec3::new(velocity.x, 1.4, velocity.y).clamp_length_max(14.0);
        self.spin = Vec3::new(2.5, 1.6, -2.0);
        self.lying = false;
        self.still = false;
    }

    pub fn step(&mut self, world: &World, dt: f32) {
        let steps = (dt * 60.0).ceil().clamp(1.0, 6.0) as usize;
        let h = dt / steps as f32;
        for _ in 0..steps {
            if self.still {
                break;
            }
            self.velocity.y -= 9.81 * h;
            let here = Vec2::new(self.at.x, self.at.z);
            let drift = Vec2::new(self.velocity.x, self.velocity.z) * h;
            let mut to = here + drift;
            if drift.length_squared() > 0.01 {
                let way = drift.normalize_or_zero();
                let from = self.at + Vec3::Y * 0.12;
                let far = world.sweep(from, Vec3::new(way.x, 0.0, way.y), drift.length(), 0.12);
                to = here + way * far;
            }
            let (to, wall) = world.slide(to, 0.14, self.at.y + 0.07, self.at.y + 0.3);
            if let Some(n) = wall {
                let n = Vec3::new(n.x, 0.0, n.y);
                self.velocity -= n * (self.velocity.dot(n).min(0.0) * 1.25);
            }
            let ground = world.ground(to, self.at.y + 0.18, 0.0) + 0.055;
            self.at = Vec3::new(to.x, self.at.y + self.velocity.y * h, to.y);
            if !self.lying {
                self.turn = (Quat::from_scaled_axis(self.spin * h) * self.turn).normalize();
            }
            if self.at.y > ground {
                continue;
            }
            self.at.y = ground;
            if self.velocity.y < -2.5 {
                self.velocity *= Vec3::new(0.66, -0.28, 0.66);
                self.spin *= 0.45;
                self.lying = false;
            } else {
                if !self.lying {
                    self.turn = Quat::from_rotation_arc(self.turn * self.down, Vec3::NEG_Y) * self.turn;
                    self.lying = true;
                }
                self.velocity.y = 0.0;
                self.velocity = self.velocity.move_towards(Vec3::ZERO, 7.5 * h);
                self.still = self.velocity == Vec3::ZERO;
            }
        }
    }

    /// Walkers step on it. It is well below the 32 cm clearance of cars.
    pub fn solid(&self, size: Vec2) -> Obb {
        let axis = self.turn * if self.down.x.abs() > 0.5 { Vec3::Z } else { Vec3::X };
        let yaw = (-axis.z).atan2(axis.x);
        Obb::new(self.at, Vec3::new(size.x, 0.11, size.y), yaw, 0.0, Kind::Solid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_door_keeps_its_speed_then_bounces_slides_and_can_be_kicked_on() {
        let world = World::default();
        let mut p = Piece::new(Vec3::Y, Quat::IDENTITY, Vec3::NEG_X, Vec3::Z * 14.0, 1);
        assert_eq!(p.velocity.z, 14.0);
        let mut slid = false;
        for _ in 0..180 {
            p.step(&world, 1.0 / 30.0);
            slid |= p.lying && !p.still;
        }
        assert!(slid && p.still && p.at.z > 10.0 && (p.turn * p.down).y < -0.99);
        let solid = p.solid(Vec2::ONE);
        assert!(solid.bottom().abs() < 0.001 && solid.top() < 0.32);
        let road = World::from_boxes(vec![solid]);
        let point = Vec2::new(p.at.x, p.at.z);
        assert!(road.ground(point, 0.3, 0.0) > 0.1);
        assert!(road.rect_contact(point, Vec2::Y, Vec2::ONE, 0.3, 1.5).is_none());
        p.kick(Vec2::X * 5.0);
        assert!(!p.still && p.velocity.x > 4.0);
    }
}
