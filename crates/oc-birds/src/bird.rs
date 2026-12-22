//! One bird: where it is, and how it flies, walks, swims and falls.

use crate::{
    frame::{Luck, ahead, flat, lift, toward, turn, yaw_of},
    kinds::Kind,
    wants::Senses,
};
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

/// What it does, for the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pose {
    /// On its feet, still or walking: the legs follow the phase and the speed.
    #[default]
    Stand,
    /// Bill to the ground or into the water.
    Low,
    Call,
    /// Head under a wing.
    Sleep,
    /// Wings held out to dry.
    Dry,
    /// On the water.
    Float,
    /// On the water, and upside down.
    Dabble,
    /// Wings that beat.
    Fly,
    /// Wings held out.
    Glide,
    /// Stands in the air.
    Hover,
    /// Falls on its prey.
    Stoop,
    /// Down and stunned.
    Limp,
}
impl Pose {
    pub fn flies(self) -> bool {
        matches!(self, Pose::Fly | Pose::Glide | Pose::Hover | Pose::Stoop)
    }
}

/// A bird that has looked for its way down for so long finds one, wall or not.
const PATIENCE: f32 = 20.0;

/// What was, so that the picture runs smoothly between two steps.
#[derive(Clone, Copy, Debug, Default)]
pub struct Was {
    at: Vec3,
    yaw: f32,
    pitch: f32,
    roll: f32,
    phase: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Bird {
    pub kind: Kind,
    /// Which of its kind's coats it wears.
    pub coat: u8,
    pub size: f32,
    /// The feet.
    pub at: Vec3,
    pub yaw: f32,
    /// Nose up, and left side up, in radians.
    pub pitch: f32,
    pub roll: f32,
    pub velocity: Vec3,
    pub pose: Pose,
    /// Runs on with the steps and the wing beats, in radians.
    pub phase: f32,
    /// The head turned to the left, in radians.
    pub look: f32,
    /// The ground under it, where its shadow falls.
    pub ground: Option<f32>,
    /// Sits on water.
    pub afloat: bool,
    /// Has a fish.
    pub holds: bool,
    /// Under water: nobody sees it.
    pub hidden: bool,
    /// Is on its way through the air.
    pub air: bool,
    /// Its place among the places of its flock, and how long it goes on with what it does.
    pub spot: usize,
    pub wait: f32,
    /// How long it still lies stunned.
    pub stun: f32,
    /// Where it walks or swims to.
    pub goal: Option<Vec3>,
    /// So high it has to fly to clear what is on its way.
    pub via: f32,
    pub was: Was,
}

impl Bird {
    pub fn new(kind: Kind, at: Vec3, yaw: f32, luck: &mut Luck) -> Bird {
        let size = luck.between(0.93, 1.08);
        let phase = luck.between(0.0, TAU);
        Bird {
            kind,
            coat: (luck.roll() % 4) as u8,
            size,
            at,
            yaw,
            pitch: 0.0,
            roll: 0.0,
            velocity: Vec3::ZERO,
            pose: Pose::Stand,
            phase,
            look: 0.0,
            ground: None,
            afloat: false,
            holds: false,
            hidden: false,
            air: false,
            spot: 0,
            wait: luck.between(0.0, 4.0),
            stun: 0.0,
            goal: None,
            via: at.y,
            was: Was { at, yaw, pitch: 0.0, roll: 0.0, phase },
        }
    }

    /// Before each step.
    pub fn keep(&mut self) {
        self.was = Was { at: self.at, yaw: self.yaw, pitch: self.pitch, roll: self.roll, phase: self.phase };
    }

    /// As it is seen a share of a step after the last but one.
    pub fn between(&self, t: f32) -> Bird {
        let w = &self.was;
        Bird {
            at: w.at.lerp(self.at, t),
            yaw: w.yaw + turn(w.yaw, self.yaw) * t,
            pitch: w.pitch + (self.pitch - w.pitch) * t,
            roll: w.roll + (self.roll - w.roll) * t,
            phase: w.phase + (self.phase - w.phase) * t,
            ..*self
        }
    }

    pub fn middle(&self) -> Vec3 {
        self.at + Vec3::Y * self.kind.facts().girth.1 * self.size
    }

    /// Turns to a yaw, at most so many radians.
    pub fn face(&mut self, yaw: f32, most: f32) {
        self.yaw += turn(self.yaw, yaw).clamp(-most, most);
        self.yaw = turn(0.0, self.yaw);
    }

    /// Looks for the way to a place: over all roofs between here and there.
    pub fn takes_off(&mut self, s: &Senses, to: Vec3) {
        let (from, far) = (flat(self.at), flat(to));
        let steps = (from.distance(far) / 7.0).ceil().clamp(1.0, 28.0) as usize;
        let roofs = (0..=steps).map(|i| s.solids.ground(from.lerp(far, i as f32 / steps as f32), 300.0, 0.4));
        self.via = roofs.fold(self.at.y.min(to.y), f32::max) + 1.6;
        (self.air, self.goal, self.afloat, self.hidden) = (true, None, false, false);
        self.ground = None;
        self.wait = self.wait.max(0.0);
    }

    /// Flies there: first up, then across, then down. Says when it has arrived, and stands there then.
    pub fn fly(&mut self, s: &Senses, goal: Vec3, speed: f32, dt: f32) -> bool {
        let over = flat(goal - self.at).length();
        let high = if over > 4.0 + (self.at.y - goal.y).max(0.0) * 0.8 { self.via.max(goal.y) } else { goal.y };
        let rise = high - self.at.y;
        let mut way = flat(goal - self.at).normalize_or_zero() * speed.min(over * 2.0 + 0.5);
        if rise > 1.5 && over > 4.0 {
            way *= 0.35;
        }
        let want = lift(way, (rise * 1.7).clamp(-speed * 0.55, speed * 0.6));
        self.velocity += (want - self.velocity).clamp_length_max((12.0 + speed * 2.5) * dt);
        let mut to = self.at + self.velocity * dt;
        // Not through walls, as far as anybody sees it. Where it sits down the wall is the place it wants.
        if over > 0.8 && self.wait > -PATIENCE && s.far(self.at) < 80.0 {
            let clear = s.solids.slide(flat(to), 0.12, to.y + 0.05, to.y + 0.25).0;
            to = lift(clear, to.y);
        }
        self.at = to;
        self.wings(dt);
        let there = over < 0.3 && (goal.y - self.at.y).abs() < 0.3;
        if there {
            (self.at, self.velocity, self.air) = (goal, Vec3::ZERO, false);
            (self.pitch, self.roll, self.pose, self.phase) = (0.0, 0.0, Pose::Stand, 0.0);
        }
        there
    }

    /// Beats, banks and noses up as its speed asks for it.
    pub fn wings(&mut self, dt: f32) {
        let facts = self.kind.facts();
        let way = flat(self.velocity);
        let speed = way.length();
        let before = self.yaw;
        if speed > 0.4 {
            self.face(yaw_of(way), 7.0 * dt);
        }
        // To the left with the left side down.
        let rate = turn(before, self.yaw) / dt;
        self.roll = toward(self.roll, (-rate * 0.32).clamp(-0.9, 0.9), 3.0 * dt);
        self.pitch = toward(self.pitch, (self.velocity.y * 0.7).atan2(speed.max(1.0)).clamp(-0.7, 0.7), 2.5 * dt);
        self.look = 0.0;
        self.phase += facts.beat * dt * if self.velocity.y > 1.0 { 1.15 } else { 1.0 };
        let sinks = self.velocity.y < 0.4;
        let holds = facts.glides && (self.phase / TAU).rem_euclid(9.0) > 4.0;
        self.pose = if sinks && holds { Pose::Glide } else { Pose::Fly };
    }

    /// Goes there on foot, round what is solid, and stays on ground of about the same height. Says when it has arrived.
    pub fn walk(&mut self, s: &Senses, goal: Vec2, speed: f32, dt: f32) -> bool {
        let to = goal - flat(self.at);
        let far = to.length();
        if far < 0.06 + speed * dt {
            self.stand();
            return true;
        }
        self.face(yaw_of(to), 12.0 * dt);
        let from = flat(self.at);
        let next = from + ahead(self.yaw) * (speed * turn(self.yaw, yaw_of(to)).cos().max(0.0) * dt).min(far);
        let next = s.solids.slide(next, 0.08, self.at.y + 0.12, self.at.y + 0.3).0;
        let ground = s.solids.ground(next, self.at.y + 0.2, 0.0);
        if (ground - self.at.y).abs() > 0.25 {
            self.stand();
            return true;
        }
        self.velocity = lift((next - from) / dt, 0.0);
        self.at = lift(next, ground);
        self.ground = Some(ground);
        // One round of the legs brings it this far.
        let stride = 0.12 + 0.6 * self.kind.facts().girth.1;
        self.phase += next.distance(from) / stride * TAU;
        self.pose = Pose::Stand;
        // Something is in the way.
        let stuck = next.distance(from) < 0.2 * speed * dt && turn(self.yaw, yaw_of(to)).abs() < 0.5;
        if stuck {
            self.stand();
        }
        stuck
    }

    pub fn stand(&mut self) {
        (self.velocity, self.phase, self.goal, self.pose) = (Vec3::ZERO, 0.0, None, Pose::Stand);
    }

    /// Swims there on the water. Says when it has arrived.
    pub fn swim(&mut self, s: &Senses, goal: Vec2, speed: f32, dt: f32) -> bool {
        let to = goal - flat(self.at);
        let there = to.length() < 0.15;
        let want = if there { 0.0 } else { speed.min(to.length() * 1.5) };
        if !there {
            self.face(yaw_of(to), 2.4 * dt);
        }
        let now = flat(self.velocity).length();
        let on = ahead(self.yaw) * toward(now, want * turn(self.yaw, yaw_of(to)).cos().max(0.1), 2.0 * dt);
        let next = flat(self.at) + on * dt;
        self.at = lift(next, (s.swell)(next));
        (self.velocity, self.afloat, self.ground) = (lift(on, 0.0), true, None);
        if self.pose != Pose::Dabble {
            self.pose = Pose::Float;
        }
        there
    }

    /// Falls, and lies stunned on the ground or on the water. Says when it gets up again.
    pub fn slump(&mut self, s: &Senses, dt: f32) -> bool {
        self.stun -= dt;
        let next = flat(self.at) + flat(self.velocity) * dt;
        let next = s.solids.slide(next, 0.12, self.at.y + 0.05, self.at.y + 0.3).0;
        let ground = s.solids.ground(next, self.at.y + 0.3, 0.0).max((s.swell)(next));
        let falls = self.velocity.y - 9.0 * dt;
        let y = (self.at.y + falls * dt).max(ground);
        let lies = y <= ground + 1e-3;
        let slow = if lies { (1.0 - 5.0 * dt).max(0.0) } else { 1.0 };
        self.velocity = lift(flat(self.velocity) * slow, if lies { 0.0 } else { falls });
        (self.at, self.ground) = (lift(next, y), Some(ground));
        (self.pose, self.pitch, self.roll, self.hidden, self.holds) = (Pose::Limp, 0.0, 0.0, false, false);
        if self.stun <= 0.0 {
            // Up and away. Its flock tells it where to.
            (self.stun, self.pose) = (0.0, Pose::Stand);
            return true;
        }
        false
    }
}
