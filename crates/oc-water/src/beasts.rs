//! What lives in the bay and bites: a moray in the coaster's hold, and a slow shark that goes round over the hollow. Both show it
//! long before. The moray only minds who stays by its hole; the shark is slower than a swimmer and does not come down to the bed.

use crate::{
    deep::{Lies, WRECKS},
    water::{HOLLOW, SEA, bottom, flat, still},
};
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Moray,
    Shark,
}

/// Metres, seconds, metres a second.
struct Nature {
    notices: f32,
    /// How long it puts up with a diver before it comes for them.
    patience: f32,
    /// How far it leaves its place.
    tether: f32,
    slow: f32,
    fast: f32,
    /// How fast it changes its way, a second.
    agile: f32,
    bites: f32,
    harm: f32,
    /// How long it stays away after a bite.
    rests: f32,
}
const MORAY: Nature =
    Nature { notices: 1.9, patience: 1.4, tether: 1.25, slow: 0.35, fast: 3.5, agile: 9.0, bites: 0.65, harm: 8.0, rests: 9.0 };
const SHARK: Nature =
    Nature { notices: 14.0, patience: 6.0, tether: 26.0, slow: 1.1, fast: 1.2, agile: 1.1, bites: 1.2, harm: 16.0, rests: 45.0 };
/// It has had enough after so many times its patience.
const GIVES_UP: f32 = 2.6;

/// The moray's hole is in the old cargo on the left in the hold; it looks out towards the bow.
pub const HOLE: Vec3 = Vec3::new(-1.5, 0.75, -3.8);
const COASTER: &Lies = &WRECKS[0];
/// The shark's round: over the middle of the hollow, this wide and this deep.
const ROUND: f32 = 20.0;
const DEPTH: f32 = 10.0;
/// The shark leaves whoever is nearer to the bed than this alone.
const BED: f32 = 2.4;
/// Farther away from the player than this they do nothing.
const WAKES: f32 = 90.0;

#[derive(Clone, Copy, Debug)]
pub struct Beast {
    pub kind: Kind,
    /// Its snout, and the way that points.
    pub at: Vec3,
    pub way: Vec3,
    velocity: Vec3,
    /// From 0; from 1 on it comes.
    pub anger: f32,
    rests: f32,
    /// Where on its round, in radians.
    turn: f32,
    awake: bool,
}

impl Beast {
    pub fn new(kind: Kind) -> Beast {
        let new = Beast { kind, at: Vec3::ZERO, way: Vec3::Z, velocity: Vec3::ZERO, anger: 0.0, rests: 0.0, turn: 0.0, awake: false };
        Beast { at: new.home(), ..new }
    }
    fn nature(&self) -> &'static Nature {
        match self.kind {
            Kind::Moray => &MORAY,
            Kind::Shark => &SHARK,
        }
    }
    pub fn harm(&self) -> f32 {
        self.nature().harm
    }

    /// Where it would be now if nobody were there.
    fn home(&self) -> Vec3 {
        match self.kind {
            Kind::Moray => COASTER.place(HOLE + Vec3::Z * if self.rests > 0.0 { -0.5 } else { 0.35 }),
            Kind::Shark => {
                let p = HOLLOW + ROUND * Vec2::from_angle(self.turn);
                Vec3::new(p.x, SEA - DEPTH, p.y)
            }
        }
    }

    /// Whether somebody with their chest there is any of its business.
    fn minds(&self, chest: Vec3) -> bool {
        match self.kind {
            Kind::Moray => {
                let p = COASTER.local(chest);
                p.x.abs() < 2.1 && (HOLE.z..6.5).contains(&p.z) && (0.3..3.2).contains(&p.y)
            }
            Kind::Shark => chest.y > bottom(flat(chest)) + BED,
        }
    }

    /// Falls asleep far from the player and wakes up near them; whether it is awake.
    pub fn wakes(&mut self, player: Vec3) -> bool {
        let near = self.home().distance(player) < WAKES;
        if near && !self.awake {
            *self = Beast::new(self.kind);
            if self.kind == Kind::Shark {
                // A quarter of a round away, and on its way to them.
                self.turn = (flat(player) - HOLLOW).to_angle() - TAU / 4.0;
            }
            self.at = self.home();
        }
        self.awake = near;
        near
    }

    /// `diver` is the chest of the player under water. Whether it bites.
    pub fn step(&mut self, dt: f32, diver: Option<Vec3>) -> bool {
        let (n, moray) = (self.nature(), self.kind == Kind::Moray);
        self.rests = (self.rests - dt).max(0.0);
        self.turn = (self.turn + dt * 0.9 * n.slow / ROUND) % TAU;
        let prey = diver.filter(|d| self.rests == 0.0 && d.distance(self.at) < n.notices && self.minds(*d));
        self.anger = if prey.is_some() { self.anger + dt / n.patience } else { (self.anger.min(1.0) - dt / n.patience).max(0.0) };
        if self.anger > GIVES_UP {
            (self.anger, self.rests) = (0.0, 0.3 * n.rests);
        }
        let comes = self.anger >= 1.0;
        let home = self.home();
        let goal = match prey {
            Some(d) if comes => d,
            // The shark looks at them from all sides first.
            Some(d) if !moray && self.anger > 0.15 => {
                let from = (flat(self.at) - flat(d)).normalize_or(Vec2::X);
                let side = Vec2::from_angle(0.6).rotate(from) * 5.0;
                d + Vec3::new(side.x, 0.0, side.y)
            }
            _ => home,
        };
        let goal = home + (goal - home).clamp_length_max(n.tether);
        // The moray is back in its hole as fast as it came.
        let most = if comes || moray && self.rests > 0.0 { n.fast } else { n.slow };
        let want = ((goal - self.at) * if moray { 6.0 } else { 0.8 }).clamp_length_max(most);
        self.velocity += (want - self.velocity) * (1.0 - (-n.agile * dt).exp());
        self.at += self.velocity * dt;
        let looks = if moray {
            prey.map_or(COASTER.place(Vec3::Z) - COASTER.place(Vec3::ZERO), |d| d - self.at)
        } else {
            let p = flat(self.at);
            let top = still(p).unwrap_or(SEA) - 1.5;
            self.at.y = self.at.y.clamp((bottom(p) + 1.8).min(top), top);
            self.velocity
        };
        self.way = self.way.lerp(looks.normalize_or(self.way), 1.0 - (-4.0 * dt).exp()).normalize_or(Vec3::Z);
        let bites = comes && prey.is_some_and(|d| d.distance(self.at) < n.bites);
        if bites {
            (self.anger, self.rests) = (0.0, n.rests);
        }
        bites
    }
}
