//! The person on foot: movement, and the pose of a small body built from tapered blocks.

use crate::{
    car::{forward, left},
    join::water::Land,
};
use bevy::{
    math::{Vec2, Vec3},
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
/// A jump reaches 0.9 m. What is higher, up to here, is climbed: garden walls, crates, bins and low fences.
const LOW_WALL: f32 = 0.55;
const HIGH_WALL: f32 = 1.9;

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
    climb: Option<Climb>,
}

/// On the way up a wall: hands on the edge, then over it.
#[derive(Clone, Copy, Debug)]
struct Climb {
    from: Vec3,
    to: Vec3,
    t: f32,
    lasts: f32,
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
            climb: None,
        }
    }

    pub fn update<'a>(&mut self, wish: Wish, land: impl Into<Land<'a>>, dt: f32) {
        let step = wish.step.clamp_length_max(1.0);
        let want = (forward(wish.heading) * step.y - left(wish.heading) * step.x) * if wish.run { RUN } else { WALK };
        self.go(want, None, wish.jump, land.into(), dt);
    }

    /// Thrown off the feet or lifted by something.
    pub fn throw(&mut self, velocity: Vec2, up: f32) {
        self.velocity = velocity;
        self.climb = None;
        if up > 0.0 {
            (self.fall, self.grounded, self.since_ground) = (up, false, 1.0);
        }
    }

    /// The top of the wall right in front that can be climbed, if any: low enough, with room to stand on it and nothing overhead.
    pub fn ledge(&self, land: Land) -> Option<Vec3> {
        if !self.grounded || self.climb.is_some() {
            return None;
        }
        let (feet, ahead) = (self.position, forward(self.yaw));
        let from = Vec2::new(feet.x, feet.z);
        let (at, top) = [0.45, 0.6, 0.75].into_iter().find_map(|d| {
            let p = from + ahead * d;
            let top = land.ground(p, feet.y + HIGH_WALL, 0.05);
            (top > feet.y + LOW_WALL).then_some((p + ahead * 0.1, top))
        })?;
        let room = land.ceiling(from, feet.y + HEIGHT - 0.1).min(land.ceiling(at, top + 0.1)) - top;
        let free = room > HEIGHT && land.slide(at, RADIUS, top + STEP_UP, top + HEIGHT).1.is_none() && land.keep(at, top) == at;
        // Nothing may stand in between either, such as a fence or a shutter with a crate behind it.
        let clear = |i: u8| land.slide(from + ahead * (0.15 * i as f32), 0.1, top + STEP_UP, top + HEIGHT).1.is_none();
        (free && (0..6).all(clear)).then_some(Vec3::new(at.x, top, at.y))
    }

    /// On the way up a wall, or over its edge.
    pub fn climbs(&self) -> bool {
        self.climb.is_some()
    }

    /// Nothing to do: standing still on the ground.
    pub fn idle(&self) -> bool {
        self.grounded && self.velocity == Vec2::ZERO && self.fall == 0.0 && self.stride < 1e-3 && self.air < 1e-3
    }

    /// Limp: slides on along the ground until it stops.
    pub fn slump(&mut self, land: Land, dt: f32) {
        self.climb = None;
        let slow = if self.grounded { 6.5 } else { 0.4 } * dt;
        self.velocity -= self.velocity.clamp_length_max(slow);
        self.travel(false, land, dt);
        (self.stride, self.phase) = (0.0, 0.0);
    }

    /// Walks with a wanted world velocity, looking where it goes or at `face`.
    pub fn go(&mut self, want: Vec2, face: Option<f32>, jump: bool, land: Land, dt: f32) {
        let grip = if self.grounded { GRIP } else { AIR_GRIP };
        self.velocity += (want - self.velocity).clamp_length_max(grip * dt);
        let along = (want.length_squared() > 0.01).then(|| want.x.atan2(want.y));
        if let Some(to) = face.or(along) {
            let d = turn_towards(self.yaw, to, std::f32::consts::PI) - self.yaw;
            self.yaw = turn_towards(self.yaw, to, d.abs().max(0.6) * 13.0 * dt);
        }
        self.travel(jump, land, dt);
    }

    fn travel(&mut self, jump: bool, land: Land, dt: f32) {
        self.since_jump = if jump { 0.0 } else { self.since_jump + dt };
        self.since_ground = if self.grounded { 0.0 } else { self.since_ground + dt };
        if let Some(c) = &mut self.climb {
            c.t += dt;
            let part = |from: f32, to: f32| {
                let x = ((c.t / c.lasts - from) / (to - from)).clamp(0.0, 1.0);
                x * x * (3.0 - 2.0 * x)
            };
            // Up along the wall first, and only then over its edge.
            let (up, over) = (part(0.0, 0.7), part(0.6, 1.0));
            self.position = Vec3::new(
                c.from.x + (c.to.x - c.from.x) * over,
                c.from.y + (c.to.y - c.from.y) * up,
                c.from.z + (c.to.z - c.from.z) * over,
            );
            (self.velocity, self.fall, self.stride) = (Vec2::ZERO, 0.0, 0.0);
            self.air += (1.0 - self.air) * (1.0 - (-14.0 * dt).exp());
            if c.t >= c.lasts {
                (self.climb, self.grounded) = (None, true);
                self.velocity = forward(self.yaw) * 1.2;
            }
            return;
        }
        if self.since_jump < BUFFER
            && let Some(to) = self.ledge(land)
        {
            let lasts = 0.35 + 0.3 * (to.y - self.position.y);
            self.climb = Some(Climb { from: self.position, to, t: 0.0, lasts });
            (self.grounded, self.since_jump, self.since_ground) = (false, 1.0, 1.0);
            return;
        }
        if self.since_jump < BUFFER && self.since_ground < COYOTE {
            self.fall = JUMP;
            self.grounded = false;
            self.since_jump = 1.0;
            self.since_ground = 1.0;
        }

        // Sideways, then up and down.
        let from = Vec2::new(self.position.x, self.position.z);
        let (mut p, hit) = land.slide(from + self.velocity * dt, RADIUS, self.position.y + STEP_UP, self.position.y + HEIGHT);
        p = land.keep(p, self.position.y);
        self.blocked = false;
        if let Some(n) = hit {
            self.blocked = self.velocity.dot(n) < -0.8 * self.velocity.length();
            self.velocity -= n * self.velocity.dot(n).min(0.0);
        }
        (self.position.x, self.position.z) = (p.x, p.y);

        let reach = self.position.y + if self.grounded { STEP_UP } else { 0.12 };
        let mut ground = land.ground(p, reach, 0.14);
        if self.grounded
            && ground > self.position.y
            && land.is_car(p, ground)
            && land.ceiling(p, self.position.y + HEIGHT - 0.1) < ground + HEIGHT
        {
            // By a windscreen there is no way up through an awning.
            (self.position.x, self.position.z) = (from.x, from.y);
            (self.velocity, self.blocked) = (Vec2::ZERO, true);
            p = from;
            ground = land.ground(p, reach, 0.14).min(self.position.y);
        }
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
                let room = land.ceiling(p, self.position.y + HEIGHT - 0.1) - HEIGHT;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::{Kind, Obb, World};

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
    fn whoever_is_stunned_on_a_big_bin_always_falls_off_it() {
        let block = |z: f32, size: Vec3| Obb::new(Vec3::new(0.0, size.y / 2.0, z), size, 0.0, 0.0, Kind::Solid);
        // In an alley: 4 m long, with a house close behind it.
        let world = World::from_boxes(vec![block(0.0, Vec3::new(4.0, 1.96, 1.4)), block(1.2, Vec3::new(30.0, 9.0, 0.6))]);
        for (x, z) in [(-1.7, 0.3), (0.0, 0.0), (0.0, 0.4), (0.6, -0.4), (1.8, 0.2)] {
            for eighth in 0..8 {
                let at = Vec3::new(x, 1.96, z);
                let towards = Vec2::from_angle(eighth as f32 * std::f32::consts::FRAC_PI_4);
                let push = oc_combat::foes::topple(&world, at, towards);
                let mut w = Walker::new(at, 0.0);
                w.velocity = Vec2::new(push.x, push.z) / 4.0;
                // One slow frame in which they still try to stand.
                w.go(Vec2::ZERO, None, false, (&world).into(), 0.04);
                for _ in 0..(oc_combat::foes::PLAYER_LIES * 60.0) as u32 {
                    w.slump((&world).into(), 1.0 / 60.0);
                }
                assert!(w.position.y < 0.01 && w.landed < 9.0, "from {at} with the officer {towards}: {}", w.position);
            }
        }
    }

    #[test]
    fn climbs_what_is_low_enough_and_jumps_before_the_rest() {
        let wall = |high: f32, thick: f32| {
            World::from_boxes(vec![Obb::new(Vec3::new(0.0, high / 2.0, 2.0), Vec3::new(20.0, high, thick), 0.0, 0.0, Kind::Solid)])
        };
        let ahead = Wish { step: Vec2::Y, ..Default::default() };
        for (high, thick, over) in [(1.6, 1.4, true), (1.6, 0.2, true), (1.1, 0.2, true), (2.4, 0.2, false)] {
            let world = wall(high, thick);
            let mut w = Walker::new(Vec3::ZERO, 0.0);
            go(&mut w, ahead, &world, 2.0);
            assert!(w.blocked && w.ledge((&world).into()).is_some() == over, "{high} m: {w:?}");
            w.update(Wish { jump: true, ..ahead }, &world, 1.0 / 60.0);
            let mut top = 0.0f32;
            for _ in 0..240 {
                w.update(ahead, &world, 1.0 / 60.0);
                top = top.max(w.position.y);
                assert!(w.position.y >= 0.0);
            }
            assert_eq!(w.position.z > 3.0, over, "{high} m high, {thick} m thick: {}", w.position);
            assert!(!over || (top - high).abs() < 0.02 && w.grounded && w.position.y == 0.0, "{high} m: top {top}, {}", w.position);
        }
    }

    #[test]
    fn nobody_climbs_into_a_ceiling_or_onto_a_street_kerb() {
        let solid = |y: f32, h: f32, z: f32| Obb::new(Vec3::new(0.0, y, z), Vec3::new(20.0, h, 1.0), 0.0, 0.0, Kind::Solid);
        let low = World::from_boxes(vec![solid(0.7, 1.4, 1.0), solid(3.0, 0.4, 1.0)]);
        assert!(Walker::new(Vec3::new(0.0, 0.0, 0.1), 0.0).ledge((&low).into()).is_none(), "only 1.4 m of room on it");
        let kerb = World::from_boxes(vec![solid(0.08, 0.16, 1.0)]);
        assert!(Walker::new(Vec3::new(0.0, 0.0, 0.1), 0.0).ledge((&kerb).into()).is_none());
    }

    #[test]
    fn nobody_climbs_through_a_thin_wall_onto_what_stands_behind_it() {
        let solid =
            |high: f32, z: f32, deep: f32| Obb::new(Vec3::new(0.0, high / 2.0, z), Vec3::new(20.0, high, deep), 0.0, 0.0, Kind::Solid);
        let (fence, crate_) = (solid(3.0, 2.0, 0.1), solid(1.0, 2.9, 1.2));
        let ledge = |boxes| Walker::new(Vec3::new(0.0, 0.0, 1.6), 0.0).ledge((&World::from_boxes(boxes)).into());
        assert!(ledge(vec![crate_]).is_some());
        assert!(ledge(vec![fence, crate_]).is_none());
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
