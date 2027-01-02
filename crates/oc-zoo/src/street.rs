//! One zoo tortoise out in the street: the zoo's own model and walk, drawn on its own for a story that has it there. The zoo draws its
//! animals in its own picture, and only while its grounds are awake; this one is drawn wherever it is, and only when it can be seen.

use crate::{
    batch::{Batch, Eye, Shapes},
    kind::Kind,
    pose::{Look, Pose, pace},
};
use bevy::prelude::*;

/// How fast a tortoise walks, in metres a second: slower than anybody in a hurry.
pub const PACE: f32 = 0.3;
/// How fast it turns, in radians a second.
const TURN: f32 = 2.0;

/// A tortoise in the street: where it is, and how it stands.
pub struct Street {
    shapes: Shapes,
    pub look: Look,
}

impl Street {
    /// Standing at `at`, facing `yaw`.
    pub fn new(at: Vec3, yaw: f32) -> Street {
        let mut look = Look::new(Kind::Tortoise, at, yaw);
        look.pose = Pose::Stand;
        look.ground = Some(at.y);
        Street { shapes: Shapes::default(), look }
    }

    /// Whether it can be seen from where the eye is.
    pub fn seen(&self, eye: &Eye) -> bool {
        eye.sees(self.look.at, 60.0).is_some()
    }

    /// Walks on towards `to` at its pace, turning to face the way it goes. It does not jump: see [`Street::place`].
    pub fn walk(&mut self, to: Vec3, dt: f32) {
        let d = Vec2::new(to.x - self.look.at.x, to.z - self.look.at.z);
        let left = d.length();
        let step = (PACE * dt).min(left);
        if left > 1e-3 && step > 0.0 {
            let way = d / left;
            self.look.at.x += way.x * step;
            self.look.at.z += way.y * step;
            self.look.at.y = to.y;
            self.look.ground = Some(to.y);
            self.look.yaw += crate::turn(self.look.yaw, crate::yaw_of(way)).clamp(-TURN * dt, TURN * dt);
            self.look.speed = PACE;
        } else {
            self.look.speed = 0.0;
        }
        self.look.phase += pace(Kind::Tortoise, self.look.speed, self.look.size) * dt;
    }

    /// Puts it at `at` at once. Only for when nobody can see it go there.
    pub fn place(&mut self, at: Vec3) {
        self.look.at = at;
        self.look.ground = Some(at.y);
        self.look.speed = 0.0;
    }

    /// Held in the air at `at`, facing `yaw`: no ground under it, and no walk.
    pub fn lift(&mut self, at: Vec3, yaw: f32) {
        self.look.at = at;
        self.look.yaw = yaw;
        self.look.ground = None;
        self.look.speed = 0.0;
    }

    /// Its part of the picture, or nothing when it is out of sight.
    pub fn draw(&self, eye: &Eye, out: &mut Batch) {
        self.shapes.draw(&self.look, eye, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_drawn_when_seen_a_few_metres_away() {
        // The tree of the story: a tortoise on the ground, the eye four metres off and looking at it.
        let street = Street::new(Vec3::new(2377.0, 0.16, 12.6), 0.0);
        let eye = Eye { at: Vec3::new(2377.0, 1.5, 8.6), forward: Vec3::Z, time: 0.0 };
        assert!(street.seen(&eye), "seen");
        let mut out = Batch::default();
        street.draw(&eye, &mut out);
        assert!(!out.indices.is_empty(), "drawn: {} positions", out.positions.len());
    }

    #[test]
    fn it_walks_at_its_pace_and_stops_at_the_goal() {
        let mut t = Street::new(Vec3::ZERO, 0.0);
        t.walk(Vec3::new(10.0, 0.0, 0.0), 0.1);
        assert!((t.look.at.x - PACE * 0.1).abs() < 1e-5, "one step of {PACE} a second, got {}", t.look.at.x);
        t.walk(Vec3::new(0.01, 0.0, 0.0), 1.0);
        assert!((t.look.at - Vec3::new(0.01, 0.0, 0.0)).length() < 1e-5, "stops at the goal");
        t.walk(Vec3::new(0.01, 0.0, 0.0), 1.0);
        assert_eq!(t.look.speed, 0.0, "standing at the goal, it stands");
    }

    #[test]
    fn it_turns_to_face_the_way_it_goes_without_spinning_round() {
        let mut t = Street::new(Vec3::ZERO, 3.1);
        // Just past the back: the short way is a little way over the edge, not all the way round.
        t.walk(Vec3::new(0.0, 0.0, -5.0), 0.05);
        assert!(t.look.yaw.abs() > 3.0 && t.look.yaw.abs() <= std::f32::consts::PI + 1e-4, "yaw {}", t.look.yaw);
    }
}
