//! The person on foot: movement, and the pose of a small body built from tapered blocks.

use crate::{
    car::{forward, left},
    collide::{World, stay_in_world},
};
use bevy::{
    math::{Quat, Vec2, Vec3},
    prelude::Component,
};

pub const RADIUS: f32 = 0.34;
pub const HEIGHT: f32 = 1.76;
pub const STEP_UP: f32 = 0.35;
pub const WALK: f32 = 1.95;
pub const RUN: f32 = 4.55;
const GRIP: f32 = 36.0;
const AIR_GRIP: f32 = 13.0;
const JUMP: f32 = 5.2;
const GRAVITY: f32 = 15.0;
const COYOTE: f32 = 0.085;
const BUFFER: f32 = 0.13;

#[derive(Clone, Copy, Debug, Default)]
pub struct Wish {
    /// x right, y forward, at most 1 long.
    pub step: Vec2,
    pub run: bool,
    pub jump: bool,
    /// Where the camera looks: forward is relative to this.
    pub heading: f32,
}

#[derive(Component, Clone, Debug)]
pub struct Walker {
    pub position: Vec3,
    pub yaw: f32,
    pub velocity: Vec2,
    pub fall: f32,
    pub grounded: bool,
    since_ground: f32,
    since_jump: f32,
    /// Walk cycle in radians, and how much of the pose is walking or airborne.
    pub phase: f32,
    pub stride: f32,
    pub air: f32,
    pub blocked: bool,
    /// Speed of the last touch-down, 0 while nothing was hit. Whoever reads it clears it.
    pub landed: f32,
}

fn turn_towards(from: f32, to: f32, most: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let d = (to - from + PI).rem_euclid(TAU) - PI;
    from + d.clamp(-most, most)
}

impl Walker {
    pub fn new(position: Vec3, yaw: f32) -> Walker {
        Walker {
            position,
            yaw,
            velocity: Vec2::ZERO,
            fall: 0.0,
            grounded: true,
            since_ground: 0.0,
            since_jump: 1.0,
            phase: 0.0,
            stride: 0.0,
            air: 0.0,
            blocked: false,
            landed: 0.0,
        }
    }

    pub fn update(&mut self, wish: Wish, world: &World, dt: f32) {
        let step = wish.step.clamp_length_max(1.0);
        let want = (forward(wish.heading) * step.y - left(wish.heading) * step.x) * if wish.run { RUN } else { WALK };
        self.go(want, None, wish.jump, world, dt);
    }

    /// Thrown off the feet or lifted by something.
    pub fn throw(&mut self, velocity: Vec2, up: f32) {
        self.velocity = velocity;
        if up > 0.0 {
            (self.fall, self.grounded, self.since_ground) = (up, false, 1.0);
        }
    }

    /// Nothing to do: standing still on the ground.
    pub fn idle(&self) -> bool {
        self.grounded && self.velocity == Vec2::ZERO && self.fall == 0.0 && self.stride < 1e-3 && self.air < 1e-3
    }

    /// Limp: slides on along the ground until it stops.
    pub fn slump(&mut self, world: &World, dt: f32) {
        let slow = if self.grounded { 6.5 } else { 0.4 } * dt;
        self.velocity -= self.velocity.clamp_length_max(slow);
        self.travel(false, world, dt);
        (self.stride, self.phase) = (0.0, 0.0);
    }

    /// Walks with a wanted world velocity, looking where it goes or at `face`.
    pub fn go(&mut self, want: Vec2, face: Option<f32>, jump: bool, world: &World, dt: f32) {
        let grip = if self.grounded { GRIP } else { AIR_GRIP };
        self.velocity += (want - self.velocity).clamp_length_max(grip * dt);
        let along = (want.length_squared() > 0.01).then(|| want.x.atan2(want.y));
        if let Some(to) = face.or(along) {
            let d = turn_towards(self.yaw, to, std::f32::consts::PI) - self.yaw;
            self.yaw = turn_towards(self.yaw, to, d.abs().max(0.6) * 13.0 * dt);
        }
        self.travel(jump, world, dt);
    }

    fn travel(&mut self, jump: bool, world: &World, dt: f32) {
        self.since_jump = if jump { 0.0 } else { self.since_jump + dt };
        self.since_ground = if self.grounded { 0.0 } else { self.since_ground + dt };
        if self.since_jump < BUFFER && self.since_ground < COYOTE {
            self.fall = JUMP;
            self.grounded = false;
            self.since_jump = 1.0;
            self.since_ground = 1.0;
        }

        // Sideways, then up and down.
        let from = Vec2::new(self.position.x, self.position.z);
        let (mut p, hit) = world.slide(from + self.velocity * dt, RADIUS, self.position.y + STEP_UP, self.position.y + HEIGHT);
        p = stay_in_world(p, RADIUS);
        self.blocked = false;
        if let Some(n) = hit {
            self.blocked = self.velocity.dot(n) < -0.8 * self.velocity.length();
            self.velocity -= n * self.velocity.dot(n).min(0.0);
        }
        (self.position.x, self.position.z) = (p.x, p.y);

        let reach = self.position.y + if self.grounded { STEP_UP } else { 0.12 };
        let ground = world.ground(p, reach, 0.14);
        if self.grounded {
            if ground >= self.position.y - STEP_UP {
                // Steps are climbed smoothly.
                self.position.y += (ground - self.position.y) * (1.0 - (-22.0 * dt).exp());
                if (ground - self.position.y).abs() < 0.002 {
                    self.position.y = ground;
                }
                self.fall = 0.0;
            } else {
                self.grounded = false;
            }
        }
        if !self.grounded {
            self.fall = (self.fall - GRAVITY * dt).max(-40.0);
            if self.fall > 0.0 {
                let room = world.ceiling(p, self.position.y + HEIGHT - 0.1) - HEIGHT;
                if self.position.y + self.fall * dt > room {
                    self.fall = 0.0;
                }
            }
            self.position.y += self.fall * dt;
            if self.fall <= 0.0 && self.position.y <= ground {
                self.landed = self.landed.max(-self.fall);
                self.position.y = ground;
                self.fall = 0.0;
                self.grounded = true;
            }
        }

        // The pose follows the real speed, so feet do not skate.
        let speed = self.velocity.length();
        self.stride += ((speed / RUN).min(1.0) - self.stride) * (1.0 - (-12.0 * dt).exp());
        self.air += (if self.grounded { 0.0 } else { 1.0 } - self.air) * (1.0 - (-14.0 * dt).exp());
        let length = 0.66 + 0.42 * (speed / RUN).min(1.0);
        self.phase = (self.phase + speed / length * std::f32::consts::PI * dt * 0.82) % std::f32::consts::TAU;
    }
}

/// The body's joints, parents first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Hips,
    Chest,
    Head,
    ArmL,
    ArmR,
    ForearmL,
    ForearmR,
    ThighL,
    ThighR,
    ShinL,
    ShinR,
}

impl Part {
    pub const ALL: [Part; 11] = [
        Part::Hips,
        Part::Chest,
        Part::Head,
        Part::ArmL,
        Part::ArmR,
        Part::ForearmL,
        Part::ForearmR,
        Part::ThighL,
        Part::ThighR,
        Part::ShinL,
        Part::ShinR,
    ];

    pub fn parent(self) -> Option<Part> {
        Some(match self {
            Part::Hips => return None,
            Part::Chest | Part::ThighL | Part::ThighR => Part::Hips,
            Part::Head | Part::ArmL | Part::ArmR => Part::Chest,
            Part::ForearmL => Part::ArmL,
            Part::ForearmR => Part::ArmR,
            Part::ShinL => Part::ThighL,
            Part::ShinR => Part::ThighR,
        })
    }

    /// The joint's place in its parent.
    pub fn joint(self) -> Vec3 {
        match self {
            Part::Hips => Vec3::new(0.0, 0.92, 0.0),
            Part::Chest => Vec3::new(0.0, 0.1, 0.0),
            Part::Head => Vec3::new(0.0, 0.46, 0.0),
            Part::ArmL => Vec3::new(0.215, 0.4, 0.0),
            Part::ArmR => Vec3::new(-0.215, 0.4, 0.0),
            Part::ForearmL | Part::ForearmR => Vec3::new(0.0, -0.28, 0.0),
            Part::ThighL => Vec3::new(0.095, -0.02, 0.0),
            Part::ThighR => Vec3::new(-0.095, -0.02, 0.0),
            Part::ShinL | Part::ShinR => Vec3::new(0.0, -0.43, 0.0),
        }
    }

    /// The joint's turn for a pose. Positive x-rotation swings a hanging limb back.
    pub fn pose(self, walker: &Walker, time: f32) -> (Vec3, Quat) {
        let (s, air) = (walker.stride, walker.air);
        let moving = (s * 6.0).min(1.0);
        let swing = (0.36 + 0.5 * s) * moving * (1.0 - air);
        let side = match self {
            Part::ArmL | Part::ForearmL | Part::ThighL | Part::ShinL => 1.0,
            _ => -1.0,
        };
        let wave = (walker.phase + if side > 0.0 { 0.0 } else { std::f32::consts::PI }).sin();
        let lag = (walker.phase + if side > 0.0 { 0.0 } else { std::f32::consts::PI } + 1.15).sin();
        let breath = (time * 1.7).sin();
        let x = Quat::from_rotation_x;
        let turn = match self {
            Part::Hips => Quat::from_rotation_y(walker.phase.sin() * 0.1 * moving),
            Part::Chest => {
                x(0.02 + 0.17 * s * s + 0.012 * breath * (1.0 - moving)) * Quat::from_rotation_y(-walker.phase.sin() * 0.2 * moving)
            }
            Part::Head => x(-0.1 * s * s) * Quat::from_rotation_y(walker.phase.sin() * 0.1 * moving),
            Part::ThighL | Part::ThighR => x(-wave * swing - air * if side > 0.0 { 0.85 } else { 0.1 }),
            Part::ShinL | Part::ShinR => {
                x((0.12 + (0.35 + 0.85 * s) * lag.max(0.0)) * moving * (1.0 - air) + air * if side > 0.0 { 1.1 } else { 0.5 })
            }
            Part::ArmL | Part::ArmR => x(wave * swing * 0.85 - air * 0.5) * Quat::from_rotation_z(side * (0.07 + 0.35 * air)),
            Part::ForearmL | Part::ForearmR => x(-(0.14 + 1.15 * s * s * moving + 0.5 * air)),
        };
        let mut place = self.joint();
        if self == Part::Hips {
            place.y += (walker.phase * 2.0).cos() * 0.022 * moving * (0.5 + s) - 0.03 * s - 0.004 * (1.0 - breath) * (1.0 - moving);
        }
        (place, turn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::{Kind, Obb};

    fn go(w: &mut Walker, wish: Wish, world: &World, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            w.update(wish, world, 1.0 / 60.0);
        }
    }

    #[test]
    fn walks_runs_and_strafes_the_right_way() {
        let world = World::default();
        let mut w = Walker::new(Vec3::ZERO, 0.0);
        go(&mut w, Wish { step: Vec2::Y, ..Default::default() }, &world, 1.0);
        assert!((w.velocity.y - WALK).abs() < 0.01 && w.position.z > 1.7);
        go(&mut w, Wish { step: Vec2::Y, run: true, ..Default::default() }, &world, 1.0);
        assert!((w.velocity.y - RUN).abs() < 0.01);
        let mut w = Walker::new(Vec3::ZERO, 0.0);
        go(&mut w, Wish { step: Vec2::X, ..Default::default() }, &world, 1.0);
        assert!(w.position.x < -1.7, "right of +z is -x: {}", w.position);
    }

    #[test]
    fn jumps_once_and_lands() {
        let world = World::default();
        let mut w = Walker::new(Vec3::ZERO, 0.0);
        w.update(Wish { jump: true, ..Default::default() }, &world, 1.0 / 60.0);
        let mut top = 0.0f32;
        for _ in 0..90 {
            w.update(Wish::default(), &world, 1.0 / 60.0);
            top = top.max(w.position.y);
        }
        assert!(top > 0.8 && top < 1.0, "{top}");
        assert!(w.grounded && w.position.y == 0.0);
    }

    #[test]
    fn climbs_a_kerb_and_is_stopped_by_a_wall() {
        let world = World::from_boxes(vec![
            Obb::new(Vec3::new(0.0, 0.08, 5.0), Vec3::new(20.0, 0.16, 6.0), 0.0, 0.0, Kind::Floor),
            Obb::new(Vec3::new(0.0, 2.0, 6.0), Vec3::new(20.0, 4.0, 0.3), 0.0, 0.0, Kind::Solid),
        ]);
        let mut w = Walker::new(Vec3::ZERO, 0.0);
        go(&mut w, Wish { step: Vec2::Y, run: true, ..Default::default() }, &world, 3.0);
        assert!((w.position.y - 0.16).abs() < 0.003, "{}", w.position);
        assert!((w.position.z - (5.85 - RADIUS)).abs() < 0.01, "{}", w.position);
        assert!(w.blocked);
    }
}
