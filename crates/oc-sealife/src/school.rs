//! Schools: many bodies with one mind. Each fish has a place round the middle; when the school turns, all turn, one a breath after
//! the other. Whoever comes among them finds a hole that moves with them.

use crate::{
    body::{Pose, beat},
    geo::{Luck, ahead, ease, facing, flat, lift, smooth, turn, wrap, yaw_of},
    kinds::Kind,
    places::level,
    senses::{Senses, Threat},
};
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Whoever is over there takes longer steps, of so many seconds.
pub const SELDOM: f32 = 0.099;
/// Nothing but a whale darkens the surface from farther down than this.
pub const SHADED: f32 = 4.6;
/// So far from the camera that a longer step of somebody with this pace is not seen: hardly more than a point of the picture. Or so
/// far under it, for one who looks from above, that not even a shadow shows. `tall` is how far a school reaches up from its middle.
pub fn over_there(s: &Senses, at: Vec3, tall: f32, pace: f32) -> bool {
    let far = (8.0 + 16.0 * pace).min(22.0);
    let top = level(flat(at));
    at.distance_squared(s.eye.at) > far * far || s.eye.at.y > top + 0.6 && at.y + tall < top - SHADED
}

#[derive(Clone, Copy, Debug)]
pub struct Fish {
    pub at: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub phase: f32,
    pub size: f32,
    /// Its place round the middle, and how long after the others it turns.
    slot: Vec3,
    late: f32,
    /// How low and how high it may swim here. Looked up now and then only.
    span: (f32, f32),
}

#[derive(Clone, Debug)]
pub struct School {
    pub kind: Kind,
    pub fish: Vec<Fish>,
    pub middle: Vec3,
    pub yaw: f32,
    /// The way before the last turn, and how long ago that was.
    was: f32,
    since: f32,
    next: f32,
    /// Keeps round here.
    pub home: Vec2,
    pub round: f32,
    /// 0 at the bed, 1 at the surface.
    pub height: f32,
    /// 0 to 1.
    pub fear: f32,
    /// How far the highest place is over the middle.
    tall: f32,
    /// Counts the steps, and the time that a school far away still has to catch up with.
    steps: usize,
    owed: f32,
    luck: Luck,
}

impl School {
    /// A school of so many with its middle at a place. It is as wide as it is numerous.
    pub fn new(kind: Kind, count: usize, at: Vec3, home: Vec2, round: f32, mut luck: Luck) -> School {
        let (low, high) = kind.facts().length;
        let yaw = luck.between(-PI, PI);
        let wide = (high * 2.3).max(0.42) * (count as f32).cbrt();
        let fish = (0..count).map(|_| {
            // Flatter than wide, as schools are.
            let slot = luck.ball() * Vec3::new(wide, wide * 0.55, wide);
            Fish {
                at: at + slot,
                velocity: Vec3::ZERO,
                yaw,
                pitch: 0.0,
                phase: luck.between(0.0, 6.0),
                size: luck.between(low, high),
                slot,
                late: luck.between(0.0, 0.32),
                span: (f32::MAX, f32::MIN),
            }
        });
        let fish: Vec<Fish> = fish.collect();
        let tall = fish.iter().map(|f| f.slot.y).fold(0.0, f32::max) + 0.5;
        School {
            kind,
            fish,
            middle: at,
            yaw,
            was: yaw,
            since: 9.0,
            next: luck.between(1.0, 5.0),
            home,
            round,
            height: 0.5,
            fear: 0.0,
            tall,
            steps: 0,
            owed: 0.0,
            luck,
        }
    }

    pub(crate) fn turn_to(&mut self, yaw: f32) {
        (self.was, self.yaw, self.since) = (self.yaw, wrap(yaw), 0.0);
        self.next = self.luck.between(4.0, 9.0);
    }

    pub fn step(&mut self, s: &Senses, threats: &[Threat], dt: f32) {
        let pace = self.kind.facts().pace;
        self.owed += dt;
        let calm = self.steps > 0 && self.fear < 0.2 && s.loud.is_empty();
        if self.owed < SELDOM && calm && over_there(s, self.middle, self.tall, pace) {
            return;
        }
        let dt = std::mem::take(&mut self.owed);
        self.steps += 1;
        // The reef's own sleep at night, close to the rock; the others go on more slowly.
        let sleeps = s.night() && self.kind.facts().reef;
        self.since += dt;
        self.next -= dt;

        let here = flat(self.middle);
        let near = threats.iter().map(|t| (t, self.middle.distance(t.at) - t.reach)).min_by(|a, b| a.1.total_cmp(&b.1));
        let scared = near.filter(|(_, gap)| *gap < 1.5).map(|(t, _)| t);
        let before = self.fear;
        self.fear = ease(self.fear, scared.map_or(0.0, |t| if t.calm { 0.35 } else { 1.0 }), if scared.is_some() { 6.0 } else { 0.5 }, dt);
        let (to_home, way) = (self.home - here, ahead(self.yaw));
        let blocked = !s.deep(here + way * (2.0 + pace * 2.0), 1.3);
        if (blocked || to_home.length() > self.round) && way.dot(to_home) < 0.3 * to_home.length() && self.since > 0.8 {
            let yaw = yaw_of(to_home) + self.luck.between(-0.5, 0.5);
            self.turn_to(yaw);
        } else if let Some(t) = scared.filter(|_| before < 0.3 && self.fear >= 0.3) {
            let yaw = yaw_of(here - flat(t.at)) + self.luck.between(-0.8, 0.8);
            self.turn_to(yaw);
        } else if self.next < 0.0 {
            let yaw = self.yaw + self.luck.between(0.7, 2.4) * if self.luck.often(0.5) { 1.0 } else { -1.0 };
            self.height = self.luck.unit();
            self.turn_to(yaw);
        }
        let speed = pace * if sleeps { 0.12 } else { 1.0 + 1.6 * self.fear };
        // Not over land, whatever drove them.
        let there = here + ahead(self.yaw) * speed * dt;
        let there = if s.deep(there, 0.8) { there } else { here };
        let (floor, surface) = (s.floor(there), level(there));
        let share = if sleeps { 0.04 } else { 0.15 + 0.7 * self.height };
        let y = floor + 0.5 + (surface - floor - 1.2).max(0.2) * share;
        self.middle = lift(there, ease(self.middle.y, y, 0.5, dt));

        let closer = if sleeps { 0.55 } else { 1.0 - 0.25 * self.fear };
        let (follows, leans) = (1.0 - (-6.0 * dt).exp(), 1.0 - (-5.0 * dt).exp());
        for (i, f) in self.fish.iter_mut().enumerate() {
            let want = if self.since > f.late { self.yaw } else { self.was };
            let mut aim = want + 0.22 * (f.phase * 0.13 + f.late * 20.0).sin();
            let pull = (self.middle + f.slot * closer - f.at) * 0.9;
            let mut go = pull.clamp_length_max(pace * 1.2 + 0.6);
            let mut push = Vec3::ZERO;
            for t in threats {
                let d = f.at - t.at;
                if d.length_squared() < t.reach * t.reach {
                    let far = d.length();
                    push += d.normalize_or(Vec3::X) * (1.0 - far / t.reach) * 12.0;
                }
            }
            if push.length_squared() > 1.0 {
                aim = yaw_of(flat(push) + ahead(aim) * 1.5);
            }
            f.yaw = turn(f.yaw, aim, 8.0 * dt);
            go += lift(ahead(f.yaw) * speed, 0.0) + push;
            f.velocity += (go - f.velocity) * follows;
            let mut at = f.at + f.velocity * dt;
            let p = flat(at);
            // Each looks at the ground at every fourth step, not all at the same one.
            if dt > 0.05 || self.steps == 1 || (self.steps + i).is_multiple_of(4) {
                f.span = (s.floor(p) + f.size * 0.4, level(p) - 0.2 - f.size * 0.2);
            }
            let (low, high) = f.span;
            if low < high {
                at.y = at.y.clamp(low, high);
            } else {
                // Too shallow there.
                at = f.at;
            }
            f.at = at;
            let fast = flat(f.velocity).length();
            f.pitch += ((f.velocity.y / fast.max(0.6)).clamp(-0.7, 0.7) * smooth(0.1, 0.8, fast) - f.pitch) * leans;
            f.phase = (f.phase + beat(f.size, fast) * dt) % (TAU * 100.0);
        }
    }
}

impl Fish {
    pub fn pose(&self) -> Pose {
        Pose { at: self.at, turn: facing(self.yaw, self.pitch, 0.0), size: self.size, phase: self.phase, effort: 0.8, ..Pose::default() }
    }
}
