//! Many that go as one: birds in the air, fish in the water, a herd on the run.

use crate::{beast::Beast, field::Field, luck::flat, shape::Build};
use glam::{Vec2, Vec3};

/// How a crowd holds together. In metres.
#[derive(Clone, Copy, Debug)]
pub struct Flock {
    /// Nearer than this they turn from each other.
    pub apart: f32,
    /// Farther than this from the others they turn back to them.
    pub near: f32,
    /// How much each goes the way the others go, 0 to 1.
    pub along: f32,
    /// How many others each one follows. Six look like a flock already.
    pub minds: usize,
}

impl Flock {
    /// For animals of this build: loose for walkers, tight for birds and fish.
    pub fn of(b: &Build) -> Flock {
        let l = b.length.max(b.radius * 2.0);
        Flock { apart: l * 1.3 + 0.05, near: l * 5.0 + 0.3, along: 0.6, minds: 6 }
    }

    /// Where number `me` is drawn by the others: together, apart and along; 1 long at most. Add it to where it wants to go. For
    /// flocks of up to about forty: each looks at all others once.
    pub fn steer(&self, me: usize, all: &[Beast]) -> Vec3 {
        let n = all.len();
        let minds = self.minds.min(n.saturating_sub(1));
        if minds == 0 {
            return Vec3::ZERO;
        }
        let it = &all[me];
        let (mut middle, mut way, mut push) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
        // Not the nearest, but always the same ones spread over the flock: that needs no search, and nobody splits off.
        for k in 1..=minds {
            let other = &all[(me + (k * n).div_ceil(minds + 1).max(k)) % n];
            let off = other.at - it.at;
            middle += off;
            way += other.velocity.normalize_or_zero();
        }
        for (_, other) in all.iter().enumerate().filter(|(i, _)| *i != me) {
            let off = it.at - other.at;
            if off.length_squared() < self.apart * self.apart {
                push += off.normalize_or(Vec3::X) * (1.0 - off.length() / self.apart);
            }
        }
        let middle = middle / minds as f32;
        let far = middle.length();
        let together = middle.normalize_or_zero() * ((far - self.near) / self.near).clamp(0.0, 1.0);
        (push * 1.5 + together + way / minds as f32 * self.along).clamp_length_max(1.0)
    }

    /// One step for birds in the air that go to `to` together. Call [`Beast::keep`] first.
    pub fn fly(&self, all: &mut [Beast], b: &Build, to: Vec3, speed: f32, dt: f32) {
        for i in 0..all.len() {
            let aim = self.aim(i, all, to);
            all[i].fly_to(b, aim, speed, dt);
        }
    }
    /// One step for fish that go to `to` together. Call [`Beast::keep`] first. Keep `to` under the surface: they follow it up.
    pub fn swim(&self, all: &mut [Beast], b: &Build, to: Vec3, speed: f32, dt: f32) {
        for i in 0..all.len() {
            let aim = self.aim(i, all, to);
            all[i].swim_to(b, aim, speed, dt);
        }
    }
    fn aim(&self, i: usize, all: &[Beast], to: Vec3) -> Vec3 {
        let it = &all[i];
        let ahead = self.near.max(1.0);
        it.at + ((to - it.at).normalize_or_zero() + self.steer(i, all) * 1.4) * ahead
    }
}

/// The way to run from something: straight away from it, but along the fence instead of into it. As long as 1.
pub fn flee(at: Vec2, from: Vec2, field: Option<&Field>) -> Vec2 {
    let away = (at - from).normalize_or(Vec2::X);
    let Some(field) = field else { return away };
    let back = field.back(at, 6.0);
    let way = away + back * 1.6;
    if way.length() > 0.5 {
        return way.normalize();
    }
    // Right in its corner: past the one it runs from, on the side with more room.
    let side = away.perp();
    let side = if field.depth(at + side * 4.0) >= field.depth(at - side * 4.0) { side } else { -side };
    (side + back * 0.5).normalize_or(side)
}

/// Pushes animals out of each other on the ground: call it once a step for a herd whose bodies are solid to each other.
pub fn part<T>(all: &mut [T], beast: impl Fn(&mut T) -> &mut Beast, radius: impl Fn(&T) -> f32) {
    for i in 1..all.len() {
        let (before, rest) = all.split_at_mut(i);
        let ra = radius(&rest[0]);
        let a = beast(&mut rest[0]);
        for b in before {
            let need = ra + radius(b);
            let b = beast(b);
            let off = flat(a.at - b.at);
            if off.x.abs() > need || off.y.abs() > need {
                continue;
            }
            let far = off.length();
            if far < need {
                let push = off.normalize_or(Vec2::X) * ((need - far) * 0.12).min(0.05);
                a.at += Vec3::new(push.x, 0.0, push.y);
                b.at -= Vec3::new(push.x, 0.0, push.y);
            }
        }
    }
}
