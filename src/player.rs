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
/// Higher edges are caught at the top of a jump, and one hangs from them with the feet so far below.
const HANGS: f32 = 2.0;
/// The highest edge that a jump reaches, for the hint before it.
const HIGHEST: f32 = 2.8;
/// Whoever runs and comes down faster than this rolls over the shoulder, and that takes so much off how hard they land.
const ROLLS: f32 = 6.0;
const SOFTER: f32 = 3.5;
/// Seconds that it takes, and how fast they go on meanwhile.
const ROLL: f32 = 0.75;
const ROLL_ON: f32 = 4.4;
/// From the middle of the body to the wall while one hangs there, and how fast one goes sideways.
const FROM_WALL: f32 = 0.36;
const SIDEWAYS: f32 = 0.75;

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
    hang: Option<Hang>,
    /// In the air by a jump of their own, and not by a fall: then the hands go for an edge.
    leapt: bool,
    /// Knows how to roll when they land: the player.
    pub agile: bool,
    /// Seconds since such a roll began.
    roll: Option<f32>,
}

/// By the hands from an edge.
#[derive(Clone, Copy, Debug)]
struct Hang {
    /// Where one stands after pulling up.
    to: Vec3,
    /// The edge itself, before the body.
    edge: Vec3,
    /// The way to the wall.
    ahead: Vec2,
}

/// On the way up a wall: hands on the edge, then over it.
#[derive(Clone, Copy, Debug)]
struct Climb {
    from: Vec3,
    to: Vec3,
    edge: Vec3,
    /// How fast one goes on after it.
    leaves: f32,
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
            hang: None,
            leapt: false,
            agile: false,
            roll: None,
        }
    }

    pub fn update<'a>(&mut self, wish: Wish, land: impl Into<Land<'a>>, dt: f32) {
        let step = wish.step.clamp_length_max(1.0);
        // On an edge it goes by the wall, wherever one looks: back is always away from it.
        let heading = self.to_the_wall().unwrap_or(wish.heading);
        let want = (forward(heading) * step.y - left(heading) * step.x) * if wish.run { RUN } else { WALK };
        self.go(want, None, wish.jump, land.into(), dt);
    }

    /// Thrown off the feet or lifted by something.
    pub fn throw(&mut self, velocity: Vec2, up: f32) {
        self.velocity = velocity;
        (self.climb, self.hang, self.leapt) = (None, None, false);
        if up > 0.0 {
            (self.fall, self.grounded, self.since_ground) = (up, false, 1.0);
        }
    }

    /// The top of the wall right in front that can be climbed, if any: low enough, with room to stand on it and nothing overhead.
    pub fn ledge(&self, land: Land) -> Option<Vec3> {
        if !self.grounded || self.climb.is_some() {
            return None;
        }
        self.top(self.position, forward(self.yaw), HIGH_WALL, land)
    }

    /// An edge too high to climb from the ground, but not for a jump.
    pub fn high_edge(&self, land: Land) -> bool {
        let up = self.position + Vec3::Y * (HIGHEST - HIGH_WALL);
        self.grounded
            && self.climb.is_none()
            && self.top(up, forward(self.yaw), HIGH_WALL, land).is_some_and(|t| t.y > self.position.y + HIGH_WALL)
    }

    /// The same for feet at another place, up to so high over them.
    fn top(&self, feet: Vec3, ahead: Vec2, most: f32, land: Land) -> Option<Vec3> {
        let from = Vec2::new(feet.x, feet.z);
        let (at, top) = [0.45, 0.6, 0.75].into_iter().find_map(|d| {
            let p = from + ahead * d;
            let top = land.ground(p, feet.y + most, 0.05);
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
    /// How far they are through a roll, from 0 to 1.
    pub fn rolls(&self) -> Option<f32> {
        self.roll.map(|t| (t / ROLL).min(1.0))
    }
    /// Which way the wall is that they hang on.
    pub fn to_the_wall(&self) -> Option<f32> {
        self.hang.map(|h| h.ahead.x.atan2(h.ahead.y))
    }
    pub fn hangs(&self) -> bool {
        self.hang.is_some()
    }
    /// The edge that the hands are on, as long as they are, and whether the feet push against the wall.
    pub fn grip(&self) -> Option<(Vec3, bool)> {
        let climbs = self.climb.filter(|c| c.edge.y - self.position.y > 0.8).map(|c| (c.edge, true));
        self.hang.map(|h| (h.edge, false)).or(climbs)
    }

    /// The edge of the wall under a place on it, seen from these feet.
    fn edge(feet: Vec3, ahead: Vec2, to: Vec3, land: Land) -> Vec3 {
        let from = Vec3::new(feet.x, to.y - 0.08, feet.z);
        let most = Vec2::new(to.x - feet.x, to.z - feet.z).dot(ahead).max(0.1);
        let far = land.sweep(from, Vec3::new(ahead.x, 0.0, ahead.y), most, 0.02).min(most);
        Vec3::new(feet.x + ahead.x * far, to.y, feet.z + ahead.y * far)
    }

    /// In a jump at a wall: whether the hands reach its edge now.
    fn catch(&self, land: Land) -> Option<Hang> {
        let ahead = forward(self.yaw);
        // One hangs before the wall, looking at it.
        let feet = self.position;
        let face = land.slide(Vec2::new(feet.x, feet.z) + ahead * 0.3, RADIUS, feet.y + 0.9, feet.y + 1.4).1?;
        let ahead = if face.dot(ahead) < -0.6 { -face.normalize_or(-ahead) } else { return None };
        let to = self.top(feet, ahead, HANGS + 0.06, land).filter(|t| t.y > feet.y + 1.45)?;
        Some(Hang { to, edge: Walker::edge(feet, ahead, to, land), ahead })
    }

    /// Hanging: sideways along the edge, up over it, or down.
    fn dangle(&mut self, h: Hang, want: Vec2, jump: bool, land: Land, dt: f32) {
        (self.velocity, self.fall, self.stride, self.grounded) = (Vec2::ZERO, 0.0, 0.0, false);
        self.air += (1.0 - self.air) * (1.0 - (-14.0 * dt).exp());
        self.yaw = turn_towards(self.yaw, h.ahead.x.atan2(h.ahead.y), 9.0 * dt);
        let there = Vec3::new(h.edge.x - h.ahead.x * FROM_WALL, h.edge.y - HANGS, h.edge.z - h.ahead.y * FROM_WALL);
        self.position += (there - self.position) * (1.0 - (-14.0 * dt).exp());
        if jump {
            let lasts = 0.95;
            self.climb = Some(Climb { from: self.position, to: h.to, edge: h.edge, leaves: 1.2, t: 0.0, lasts });
            (self.hang, self.leapt, self.since_jump) = (None, false, 1.0);
            return;
        }
        if want.dot(h.ahead) < -0.6 * want.length().max(0.5) {
            (self.hang, self.leapt) = (None, false);
            return;
        }
        let aside = Vec2::new(h.ahead.y, -h.ahead.x);
        let side = want.dot(aside);
        if side.abs() < 0.6 {
            return;
        }
        let step = aside * side.signum() * SIDEWAYS * dt;
        let next = there + Vec3::new(step.x, 0.0, step.y);
        let way = Vec3::new(step.x, 0.0, step.y).normalize();
        let free = land.sweep(there + Vec3::Y * 1.0, way, 0.5, 0.2) > 0.4;
        let on = self.top(next, h.ahead, HANGS + 0.06, land).filter(|t| (t.y - h.to.y).abs() < 0.04);
        if let Some(to) = on.filter(|_| free) {
            let edge = Walker::edge(next, h.ahead, to, land);
            // Round no corner: the wall goes on where it was.
            if (edge - h.edge).with_y(0.0).length() < SIDEWAYS * dt * 2.0 + 0.02 {
                self.hang = Some(Hang { to, edge, ..h });
                self.position += Vec3::new(step.x, 0.0, step.y);
            }
        }
    }

    /// Nothing to do: standing still on the ground.
    pub fn idle(&self) -> bool {
        self.grounded && self.velocity == Vec2::ZERO && self.fall == 0.0 && self.stride < 1e-3 && self.air < 1e-3
    }

    /// Limp: slides on along the ground until it stops.
    pub fn slump(&mut self, land: Land, dt: f32) {
        (self.climb, self.hang, self.leapt) = (None, None, false);
        let slow = if self.grounded { 6.5 } else { 0.4 } * dt;
        self.velocity -= self.velocity.clamp_length_max(slow);
        self.travel(false, land, dt);
        (self.stride, self.phase) = (0.0, 0.0);
    }

    /// Walks with a wanted world velocity, looking where it goes or at `face`.
    pub fn go(&mut self, want: Vec2, face: Option<f32>, jump: bool, land: Land, dt: f32) {
        if let Some(h) = self.hang {
            return self.dangle(h, want, jump, land, dt);
        }
        self.roll = self.roll.map(|t| t + dt).filter(|t| *t < ROLL && self.grounded);
        let (want, face, jump) = if self.roll.is_some() { (forward(self.yaw) * ROLL_ON, None, false) } else { (want, face, jump) };
        let grip = if self.grounded { GRIP } else { AIR_GRIP };
        self.velocity += (want - self.velocity).clamp_length_max(grip * dt);
        let along = (want.length_squared() > 0.01).then(|| want.x.atan2(want.y));
        if let Some(to) = face.or(along) {
            let d = turn_towards(self.yaw, to, std::f32::consts::PI) - self.yaw;
            self.yaw = turn_towards(self.yaw, to, d.abs().max(0.6) * 13.0 * dt);
        }
        self.travel(jump, land, dt);
        if self.grounded {
            self.leapt = false;
        } else if self.leapt
            && self.climb.is_none()
            && (-6.0..2.6).contains(&self.fall)
            && want.dot(forward(self.yaw)) > 0.5
            && let Some(h) = self.catch(land)
        {
            self.hang = Some(h);
        }
    }

    fn travel(&mut self, jump: bool, land: Land, dt: f32) {
        self.since_jump = if jump { 0.0 } else { self.since_jump + dt };
        self.since_ground = if self.grounded { 0.0 } else { self.since_ground + dt };
        if let Some(mut c) = self.climb {
            c.t += dt;
            self.climb = Some(c);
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
                self.velocity = forward(self.yaw) * c.leaves;
            }
            return;
        }
        if self.since_jump < BUFFER
            && let Some(to) = self.ledge(land)
        {
            // Whoever runs goes over a low wall without stopping.
            let runs = self.velocity.length() > WALK + 0.8 && to.y - self.position.y < 1.25;
            let lasts = (0.35 + 0.3 * (to.y - self.position.y)) * if runs { 0.65 } else { 1.0 };
            let edge = Walker::edge(self.position, forward(self.yaw), to, land);
            self.climb = Some(Climb { from: self.position, to, edge, leaves: if runs { RUN * 0.8 } else { 1.2 }, t: 0.0, lasts });
            (self.grounded, self.since_jump, self.since_ground) = (false, 1.0, 1.0);
            return;
        }
        if self.since_jump < BUFFER && self.since_ground < COYOTE {
            self.fall = JUMP;
            (self.grounded, self.leapt) = (false, true);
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
                let mut hard = -self.fall;
                if self.agile && hard > ROLLS && self.velocity.dot(forward(self.yaw)) > WALK + 0.8 {
                    self.roll = Some(0.0);
                    hard -= SOFTER;
                }
                self.landed = self.landed.max(hard);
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
    fn a_jump_catches_a_high_edge_and_one_hangs_goes_aside_pulls_up_or_lets_go() {
        let wall = |high: f32| {
            World::from_boxes(vec![Obb::new(Vec3::new(0.0, high / 2.0, 2.5), Vec3::new(8.0, high, 2.0), 0.0, 0.0, Kind::Solid)])
        };
        let ahead = Wish { step: Vec2::Y, ..Default::default() };
        let hangs = |world: &World| {
            let mut w = Walker::new(Vec3::ZERO, 0.0);
            go(&mut w, ahead, world, 1.5);
            w.update(Wish { jump: true, ..ahead }, world, 1.0 / 60.0);
            go(&mut w, ahead, world, 1.5);
            w
        };
        for high in [2.1, 2.4, 2.8] {
            let world = wall(high);
            let mut w = hangs(&world);
            assert!(w.hangs() && (w.position.y - (high - HANGS)).abs() < 0.02, "{high} m: {w:?}");
            assert!((w.position.z - (1.5 - FROM_WALL)).abs() < 0.03, "{}", w.position);
            // To the right, but not round the corner.
            go(&mut w, Wish { step: Vec2::X, ..Default::default() }, &world, 2.0);
            assert!(w.hangs() && (-1.7..-1.2).contains(&w.position.x), "{}", w.position);
            go(&mut w, Wish { step: Vec2::X, ..Default::default() }, &world, 9.0);
            assert!(w.hangs() && (-4.1..-3.0).contains(&w.position.x), "{}", w.position);
            let mut other = w.clone();
            w.update(Wish { jump: true, ..Default::default() }, &world, 1.0 / 60.0);
            go(&mut w, Wish::default(), &world, 1.5);
            assert!(w.grounded && (w.position.y - high).abs() < 0.01, "{}", w.position);
            // Wherever one looks.
            go(&mut other, Wish { step: Vec2::NEG_Y, heading: 1.57, ..Default::default() }, &world, 1.0);
            assert!(other.grounded && other.position.y == 0.0 && !other.hangs());
        }
        let w = hangs(&wall(3.1));
        assert!(!w.hangs() && w.position.y == 0.0, "too high: {}", w.position);
    }

    #[test]
    fn whoever_runs_off_a_roof_rolls_and_lands_softer() {
        let roof = World::from_boxes(vec![Obb::new(Vec3::new(0.0, 2.0, -5.0), Vec3::new(8.0, 4.0, 10.0), 0.0, 0.0, Kind::Solid)]);
        let lands = |agile: bool, sprint: bool| {
            let mut w = Walker::new(Vec3::new(0.0, 4.0, -4.0), 0.0);
            w.agile = agile;
            let (mut rolled, mut most) = (0, 0.0f32);
            for _ in 0..240 {
                w.update(Wish { step: Vec2::Y, run: sprint, ..Default::default() }, &roof, 1.0 / 60.0);
                rolled += i32::from(w.rolls().is_some());
                most = most.max(w.landed);
            }
            assert!(w.grounded && w.position.y == 0.0 && w.rolls().is_none());
            (rolled, most)
        };
        let ((rolls, soft), (stiff, hard)) = (lands(true, true), lands(false, true));
        assert!((40..50).contains(&rolls) && stiff == 0 && soft < hard - 3.0, "{rolls} {stiff}, {soft} {hard}");
        assert_eq!(lands(true, false).0, 0, "at a walk one only lands");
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
