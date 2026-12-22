//! Birds of the water: ducks, a row of ducklings and swans on the lake, cormorants that dive off the mole, and sandpipers that run
//! after every wave and away from it.

use crate::{
    bird::{Bird, Pose},
    flock::{Now, Throat},
    frame::{Luck, ahead, flat, lift, toward},
    kinds::Kind,
    places::{POND, SEA, ring},
    wants::{News, Told},
};
use glam::{Vec2, Vec3};
use oc_city::collide::LAKE;

/// Ducklings behind their mother, and how many there are of everybody.
const BROOD: usize = 5;
pub const ON_THE_LAKE: usize = 1 + BROOD + 3 + 2;

// ---- the lake -----------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct Pond {
    /// Oats on the water, and how much longer there are any.
    pub oats: Option<(Vec2, f32)>,
    /// How much longer they keep away from something, and what it was.
    flees: f32,
    from: Vec2,
}

/// Open water in the western half: the jetty and the boats lie east of it, and every way between two such places is free.
fn water(luck: &mut Luck) -> Vec2 {
    let mut near = (0..12).map(|_| LAKE.0 + Vec2::new(luck.between(-75.0, -11.0), luck.between(-26.0, 16.0)));
    near.find(|p| ring(*p) < 0.78).unwrap_or(LAKE.0 - Vec2::X * 30.0)
}

impl Pond {
    pub fn arrive(luck: &mut Luck) -> Vec<Bird> {
        let kinds = (0..ON_THE_LAKE).map(|i| match i {
            1..=BROOD => Kind::Duckling,
            0 | 6..=8 => Kind::Duck,
            _ => Kind::Swan,
        });
        let mother = water(luck);
        let mut all: Vec<Bird> = Vec::new();
        for (i, kind) in kinds.enumerate() {
            let at = match i {
                0 => mother,
                1..=BROOD => mother - Vec2::Y * 0.4 * i as f32,
                // The two swans keep together.
                10 => flat(all[9].at) + Vec2::new(1.6, 0.4),
                _ => water(luck),
            };
            let mut b = Bird { pose: Pose::Float, afloat: true, ..Bird::new(kind, lift(at, POND), luck.between(-3.0, 3.0), luck) };
            // A mother is brown.
            b.coat = if i == 0 { 1 } else { b.coat };
            all.push(b);
        }
        all
    }

    pub fn step(&mut self, birds: &mut [Bird], now: &Now, throat: &mut Throat, luck: &mut Luck, told: &mut Told) {
        let (s, dt) = (now.s, now.dt);
        if let Some(from) = now.fright {
            if self.flees <= 0.0 {
                told.sound("flutter", birds[0].at, 0.7, 0.8);
                throat.0 = 0.0;
            }
            (self.flees, self.from, self.oats) = (luck.between(9.0, 14.0), flat(from), None);
            for b in birds.iter_mut() {
                b.goal = None;
                b.wait = 0.0;
                // Those without young take to the air.
                if b.spot == 0 && b.kind == Kind::Duck && b.coat != 1 && !b.air && b.stun <= 0.0 {
                    let to = lift(LAKE.0 - Vec2::X * 40.0, 9.0);
                    b.takes_off(s, to);
                }
            }
        }
        self.flees -= dt;
        self.oats = self.oats.map(|o| (o.0, o.1 - dt)).filter(|o| o.1 > 0.0);
        let night = Kind::Duck.sleeps(s.hour);
        for i in 0..birds.len() {
            if birds[i].stun > 0.0 {
                continue;
            }
            let before = i.checked_sub(1).map(|k| birds[k]);
            let b = &mut birds[i];
            let speed = b.kind.facts().speed;
            if b.air {
                if self.flees > 0.0 {
                    let a = now.time * 0.42 + i as f32 * 0.5;
                    let goal = LAKE.0 - Vec2::X * 25.0 + ahead(a) * Vec2::new(34.0, 20.0);
                    b.fly(s, lift(goal, 7.0 + 0.7 * i as f32), speed, dt);
                    b.air = true;
                } else {
                    let to = b.goal.map_or_else(|| water(luck), flat);
                    let to = lift(to, (s.swell)(to));
                    b.goal = Some(to);
                    if b.fly(s, to, speed, dt) {
                        told.add(News::Splash { at: b.at, size: 0.5 });
                        b.pose = Pose::Float;
                    }
                }
                continue;
            }
            // In a row behind the mother; a stunned one is missed, and the next follows the one before it all the same.
            if let (1..=BROOD, Some(ahead_of)) = (i, before) {
                let gap = if i == 1 { 0.5 } else { 0.3 };
                let to = flat(ahead_of.at) - ahead(ahead_of.yaw) * gap;
                let far = to.distance(flat(b.at));
                b.swim(s, to, (far * 2.2).clamp(0.0, 1.5), dt);
                b.pose = if night && far < 0.6 { Pose::Sleep } else { Pose::Float };
                continue;
            }
            if self.flees > 0.0 {
                // Straight away from it, as far as the water goes.
                let away = flat(b.at) + (flat(b.at) - self.from).normalize_or(Vec2::NEG_X) * 6.0;
                let to = if ring(away) < 0.8 && away.x < LAKE.0.x - 9.0 { away } else { LAKE.0 - Vec2::new(45.0 + i as f32, 0.0) };
                b.swim(s, to, if b.kind == Kind::Swan { 1.4 } else { 1.7 }, dt);
                b.pose = Pose::Float;
                continue;
            }
            let quick = if b.kind == Kind::Swan { 0.45 } else { 0.4 };
            if let Some((at, _)) = self.oats {
                // Everybody has their own place round the oats.
                let own = at + ahead(i as f32 * 2.4) * (0.5 + 0.09 * i as f32);
                let there = b.swim(s, own, 1.5, dt);
                b.pose = if there && (now.time * 1.3 + i as f32 * 1.7).sin() > 0.0 { Pose::Dabble } else { Pose::Float };
                throat.call(b, s, luck, told);
                continue;
            }
            if night {
                b.swim(s, flat(b.at), 0.0, dt);
                b.pose = Pose::Sleep;
                continue;
            }
            match b.goal {
                Some(goal) => {
                    if b.swim(s, flat(goal), quick, dt) {
                        b.goal = None;
                        b.wait = luck.between(3.0, 9.0);
                        // Head under, tail up; a mother has no time for that.
                        b.pose = if b.kind == Kind::Duck && i > 0 && luck.unit() < 0.6 { Pose::Dabble } else { Pose::Float };
                    }
                }
                None => {
                    b.swim(s, flat(b.at), 0.0, dt);
                    b.wait -= dt;
                    if b.wait <= 0.0 {
                        b.pose = Pose::Float;
                        let mate = before.filter(|_| i == 10).map(|m| m.goal.map_or(flat(m.at), flat) + Vec2::new(1.6, 0.4));
                        b.goal = Some(lift(mate.unwrap_or_else(|| water(luck)), POND));
                        if luck.unit() < 0.4 && !s.wet() {
                            throat.call(b, s, luck, told);
                        }
                    }
                }
            }
        }
    }
}

// ---- divers -------------------------------------------------------------------------------------------------------------

/// Cormorants: they dry their wings on a pile, fly out, dive three times and come back.
#[derive(Clone, Debug)]
pub struct Divers {
    pub site: usize,
    shy: f32,
    /// For each: how many dives are still to come.
    dives: Vec<u8>,
}

impl Divers {
    pub fn new(site: usize, many: usize) -> Divers {
        Divers { site, shy: 0.0, dives: vec![0; many] }
    }

    pub fn step(&mut self, birds: &mut [Bird], now: &Now, luck: &mut Luck, told: &mut Told) {
        let (s, dt) = (now.s, now.dt);
        let site = &now.places.sites[self.site];
        if now.fright.is_some() {
            self.shy = luck.between(12.0, 20.0);
        }
        self.shy -= dt;
        let asleep = Kind::Cormorant.sleeps(s.hour);
        for (b, dives) in birds.iter_mut().zip(&mut self.dives).filter(|(b, _)| b.stun <= 0.0) {
            let home = site.perches[b.spot];
            // Open water off its perch, away from the land.
            let out = |luck: &mut Luck| {
                let p =
                    flat(home.at) + Vec2::new(luck.between(6.0, 22.0), luck.between(5.0, 16.0) * if home.at.z < 0.0 { 1.0 } else { -1.0 });
                lift(p, SEA)
            };
            let sits = !b.air && !b.afloat && !b.hidden;
            if self.shy > 0.0 && (sits || b.afloat && self.shy > 11.0) {
                if b.afloat {
                    // Under, and away.
                    (*dives, b.wait) = (1, luck.between(5.0, 8.0));
                    (b.hidden, b.afloat) = (true, false);
                    told.add(News::Splash { at: b.at, size: 0.35 });
                } else {
                    let goal = out(luck);
                    b.takes_off(s, goal);
                    (b.goal, *dives) = (Some(goal), 3);
                }
                continue;
            }
            if b.hidden {
                b.wait -= dt;
                let p = flat(b.at) + ahead(b.yaw) * 0.9 * dt;
                b.at = lift(p, SEA - 1.0);
                if b.wait <= 0.0 {
                    let up = (s.swell)(p);
                    (b.hidden, b.afloat, b.at.y, b.wait) = (false, true, up, luck.between(3.0, 7.0));
                    // Every other time it has something.
                    b.holds = luck.unit() < 0.4;
                    told.add(News::Splash { at: b.at, size: 0.25 });
                }
            } else if b.air {
                let goal = b.goal.unwrap_or(home.at);
                let homeward = goal == home.at;
                let speed = b.kind.facts().speed;
                if b.fly(s, if homeward { goal } else { lift(flat(goal), (s.swell)(flat(goal)).max(SEA - 1.0)) }, speed, dt) {
                    b.goal = None;
                    if homeward {
                        (b.yaw, b.holds, b.ground) = (home.yaw.unwrap_or(b.yaw), false, Some(home.at.y));
                        b.wait = luck.between(24.0, 45.0);
                    } else {
                        (b.afloat, b.pose, b.wait) = (true, Pose::Float, luck.between(2.0, 5.0));
                        told.add(News::Splash { at: b.at, size: 0.5 });
                    }
                }
            } else if b.afloat {
                let on = flat(b.at) + ahead(b.yaw) * 2.0;
                b.swim(s, on, 0.3, dt);
                b.wait -= dt;
                if b.wait <= 0.0 && *dives > 0 && !b.holds {
                    *dives -= 1;
                    (b.hidden, b.afloat, b.wait) = (true, false, luck.between(4.0, 9.0));
                    b.yaw += luck.between(-0.9, 0.9);
                    told.add(News::Splash { at: b.at, size: 0.35 });
                } else if b.wait <= 0.0 {
                    // Home, to dry.
                    b.takes_off(s, home.at);
                    b.goal = Some(home.at);
                }
            } else {
                b.wait -= dt;
                b.ground = Some(home.at.y);
                // Nothing dries in the rain, and nobody fishes at night.
                b.pose = if asleep {
                    Pose::Sleep
                } else if s.wet() {
                    Pose::Stand
                } else {
                    Pose::Dry
                };
                if b.wait <= 0.0 && !asleep {
                    let goal = out(luck);
                    b.takes_off(s, goal);
                    (b.goal, *dives) = (Some(goal), 3);
                }
            }
        }
    }
}

// ---- the edge of the waves ----------------------------------------------------------------------------------------------

/// Sandpipers. The water runs up the sand, and they run before it; it runs back, and they run after it.
#[derive(Clone, Debug)]
pub struct Runners {
    /// Where the water ends now on the sand, and along which part of the beach they are.
    line: f32,
    z: f32,
    way: f32,
    flees: f32,
}

/// The beach they never leave.
const ALONG: (f32, f32) = (-640.0, -175.0);

impl Runners {
    pub fn new(at: Vec3, luck: &mut Luck) -> Runners {
        Runners { line: at.x + 1.0, z: at.z, way: if luck.unit() < 0.5 { 1.0 } else { -1.0 }, flees: 0.0 }
    }
    pub fn middle(&self) -> Vec3 {
        Vec3::new(self.line, SEA, self.z)
    }

    pub fn step(&mut self, birds: &mut [Bird], now: &Now, throat: &mut Throat, luck: &mut Luck, told: &mut Told) {
        let (s, dt) = (now.s, now.dt);
        if let Some(from) = now.fright
            && self.flees <= 0.0
        {
            // Out over the water in a low curve, and down again farther along the beach.
            self.way = if from.z > self.z { -1.0 } else { 1.0 };
            if self.z + self.way * 45.0 < ALONG.0 || self.z + self.way * 45.0 > ALONG.1 {
                self.way = -self.way;
            }
            self.flees = 4.5;
            told.sound("flutter", self.middle(), 0.5, 1.2);
            throat.0 = 0.0;
        }
        self.flees -= dt;
        let runs = self.flees <= 0.0;
        self.z += self.way * dt * if runs { 0.18 } else { 9.0 };
        if self.z < ALONG.0 || self.z > ALONG.1 {
            self.way = -self.way;
            self.z = self.z.clamp(ALONG.0, ALONG.1);
        }
        // The water's height, with a small wash of its own on top, against the sand under it.
        let here = Vec2::new(self.line, self.z);
        let level = (s.swell)(here + Vec2::X * 1.5).clamp(SEA - 0.3, SEA + 0.4) + 0.05 * (now.time * 1.05).sin();
        let sand = s.solids.ground(here, 0.5, 0.0);
        self.line += ((sand - level) / 0.05).clamp(-2.6, 2.6) * dt * 1.5;
        let asleep = Kind::Sandpiper.sleeps(s.hour);
        for (i, b) in birds.iter_mut().enumerate().filter(|(_, b)| b.stun <= 0.0) {
            let row = i as f32 - 3.5;
            let own = Vec2::new(self.line - 0.35 - 0.28 * (i * 5 % 3) as f32, self.z + 0.75 * row);
            let y = s.solids.ground(own, 0.5, 0.0);
            if !runs || b.air || own.distance(flat(b.at)) > 9.0 {
                if !b.air {
                    b.takes_off(s, lift(own, y));
                }
                let out = if runs { Vec3::ZERO } else { Vec3::new(7.0 + 0.5 * row, 1.3 + 0.12 * i as f32, 0.0) };
                let goal = lift(own, if runs { y } else { SEA }) + out;
                if b.fly(s, goal, 11.0, dt) && !runs {
                    b.air = true;
                }
                throat.call(b, s, luck, told);
                continue;
            }
            b.ground = Some(y);
            let to = own - flat(b.at);
            if asleep || s.wet() {
                b.at.y = y;
                (b.pose, b.velocity) = (Pose::Sleep, Vec3::ZERO);
            } else if to.length() > if b.velocity == Vec3::ZERO { 0.45 } else { 0.12 } {
                // As fast as the little legs go.
                let fast = (to.length() * 3.0).clamp(0.8, 2.6);
                b.face(crate::frame::yaw_of(to), 14.0 * dt);
                let on = to.clamp_length_max(fast * dt);
                b.velocity = lift(on / dt, 0.0);
                b.at = lift(flat(b.at) + on, toward(b.at.y, y, 0.6 * dt).max(y - 0.02));
                b.phase += on.length() / 0.09 * std::f32::consts::TAU * 0.5;
                b.pose = Pose::Stand;
            } else {
                b.velocity = Vec3::ZERO;
                b.at.y = y;
                b.pose = if (now.time * 0.9 + i as f32).sin() > -0.4 { Pose::Low } else { Pose::Stand };
            }
        }
    }
}
