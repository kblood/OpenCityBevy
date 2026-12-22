//! Pigeons, gulls, pelicans and herons. A flock settles somewhere, picks and rests, and goes up all together when somebody comes too
//! near or something bangs; it wheels round and comes down again elsewhere. There are never more than [`MOST`] birds.

use crate::{
    creature::{Creature, Kind, Luck, Pose, ahead, flat, left, lift, off_line, toward, turn, yaw_of},
    places::{Class, Places, Site, ring},
    wants::{Din, Mover, News, Senses, Told},
};
use glam::{Vec2, Vec3};
use oc_city::collide::QUAY;
use std::f32::consts::TAU;

/// Farther from the camera than this a flock is forgotten.
pub const GONE: f32 = 150.0;
pub const MOST: usize = 3 * 11 + 2 * 7 + 4 + 2;

struct Habit {
    /// Birds in a flock, least and most, and flocks at once.
    birds: (u32, u32),
    flocks: usize,
    speed: f32,
    /// Lets a slow walker come this near, and each metre a second makes it this much more.
    shy: (f32, f32),
    /// Over the ground, and the width of its rounds.
    height: (f32, f32),
    round: (f32, f32),
    /// Seconds in the air and on the ground.
    up: (f32, f32),
    rest: (f32, f32),
    /// How much of the time it only glides, and the wing beats a second.
    glides: f32,
    beat: f32,
}

const PIGEON: Habit = Habit {
    birds: (7, 11),
    flocks: 3,
    speed: 11.0,
    shy: (1.0, 0.9),
    height: (9.0, 16.0),
    round: (13.0, 24.0),
    up: (7.0, 14.0),
    rest: (70.0, 200.0),
    glides: 0.1,
    beat: 6.0,
};
const GULL: Habit = Habit {
    birds: (4, 7),
    flocks: 2,
    speed: 9.0,
    shy: (3.0, 1.2),
    height: (14.0, 26.0),
    round: (24.0, 44.0),
    up: (30.0, 70.0),
    rest: (25.0, 80.0),
    glides: 0.65,
    beat: 2.6,
};
const PELICAN: Habit = Habit {
    birds: (3, 4),
    flocks: 1,
    speed: 9.5,
    shy: (3.5, 1.0),
    height: (7.0, 9.0),
    round: (30.0, 40.0),
    up: (40.0, 80.0),
    rest: (40.0, 100.0),
    glides: 0.6,
    beat: 1.6,
};
const HERON: Habit = Habit {
    birds: (1, 1),
    flocks: 2,
    speed: 7.0,
    shy: (6.0, 1.4),
    height: (7.0, 10.0),
    round: (18.0, 26.0),
    up: (6.0, 10.0),
    rest: (90.0, 240.0),
    glides: 0.3,
    beat: 1.5,
};
const KINDS: [Kind; 4] = [Kind::Pigeon, Kind::Gull, Kind::Pelican, Kind::Heron];

fn habit(kind: Kind) -> &'static Habit {
    match kind {
        Kind::Gull => &GULL,
        Kind::Pelican => &PELICAN,
        Kind::Heron => &HERON,
        _ => &PIGEON,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Down,
    /// Frightened: up in so many seconds.
    Starts(f32),
    Air,
    /// On its way to its place in the site.
    Lands,
    /// Folded, beak first into the water.
    Plunge,
    /// On the water for so many seconds.
    Floats(f32),
    /// Shot at or struck: falls and lies for so many seconds, then flies again.
    Stunned(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Bird {
    pub body: Creature,
    pub mode: Mode,
    spot: usize,
    /// What is its own in the flock: keeps its distance, beats out of time.
    own: Vec3,
    /// Until it does something else on the ground, in seconds.
    next: f32,
    /// Walks there.
    goal: Option<Vec2>,
    /// Something is ahead: rises and turns so many seconds more.
    dodge: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Flight {
    Settled {
        left: f32,
    },
    Up {
        left: f32,
        middle: Vec2,
        height: f32,
        round: f32,
        sense: f32,
    },
    /// Comes down, for so many seconds until now.
    Down {
        since: f32,
    },
}

#[derive(Clone, Debug)]
pub struct Flock {
    pub kind: Kind,
    pub birds: Vec<Bird>,
    site: usize,
    flight: Flight,
    /// Until its next call.
    call: f32,
}

impl Flock {
    pub fn settled(&self) -> bool {
        matches!(self.flight, Flight::Settled { .. })
    }
    fn middle(&self) -> Vec3 {
        self.birds.iter().map(|b| b.body.at).sum::<Vec3>() / self.birds.len().max(1) as f32
    }
}

#[derive(Clone, Debug)]
pub struct Birds {
    pub flocks: Vec<Flock>,
    /// For a weak machine: one flock of each kind.
    pub few: bool,
    luck: Luck,
    tick: u32,
}

impl Birds {
    pub fn new(seed: u64) -> Birds {
        Birds { flocks: Vec::new(), few: false, luck: Luck(seed), tick: 0 }
    }

    pub fn all(&self) -> impl Iterator<Item = &Creature> {
        self.flocks.iter().flat_map(|f| &f.birds).map(|b| &b.body)
    }

    /// About once a second: who is far away goes, and new ones settle where nobody looks. `fresh` is right after the player came
    /// here all at once: then nobody could have seen what was there.
    pub fn plan(&mut self, s: &Senses, places: &Places, fresh: bool) {
        self.flocks.retain(|f| {
            let far = s.far(f.middle());
            far < GONE && !(fresh && far > 110.0)
        });
        for kind in KINDS {
            let h = habit(kind);
            let wanted = match kind {
                Kind::Pigeon if s.rain > 0.6 || s.night() => 1,
                Kind::Gull if s.night() => 1,
                Kind::Gull | Kind::Pelican if s.rain > 0.8 => 0,
                _ if self.few => 1,
                _ => h.flocks,
            };
            // Who comes to the harbour finds the pelicans there already.
            let near = match kind {
                _ if !fresh => 26.0,
                Kind::Pelican => 5.0,
                _ => 11.0,
            };
            if self.flocks.iter().filter(|f| f.kind == kind).count() < wanted
                && let Some(site) =
                    self.site_for(kind, s, places, s.eye, (near, 125.0), |at| s.far(at) < GONE && (fresh || s.hidden(at, 45.0)))
            {
                self.settle(kind, site, &places.sites[site]);
            }
        }
    }

    fn settle(&mut self, kind: Kind, index: usize, site: &Site) {
        let h = habit(kind);
        let n = (h.birds.0 + self.luck.roll() % (h.birds.1 - h.birds.0 + 1)) as usize;
        let mut birds: Vec<Bird> = Vec::with_capacity(n);
        for (spot, at) in site.spots.iter().enumerate().take(n) {
            let yaw = if kind == Kind::Heron { self.luck.between(-0.6, 0.6) } else { self.luck.between(-3.1, 3.1) };
            let mut body = Creature::new(kind, *at, yaw, &mut self.luck);
            body.ground = Some(at.y);
            let luck = &mut self.luck;
            let own = Vec3::new(luck.between(-1.0, 1.0), luck.between(-1.0, 1.0), luck.between(0.0, TAU));
            birds.push(Bird { body, mode: Mode::Down, spot, own, next: luck.between(0.2, 4.0), goal: None, dodge: 0.0 });
        }
        let left = self.luck.between(h.rest.0, h.rest.1);
        let call = self.luck.between(1.0, 8.0);
        self.flocks.push(Flock { kind, birds, site: index, flight: Flight::Settled { left }, call });
    }

    /// A site for this kind between two distances from a place, empty and undisturbed; each one that fits has the same chance.
    fn site_for(
        &mut self,
        kind: Kind,
        s: &Senses,
        places: &Places,
        from: Vec3,
        (near, far): (f32, f32),
        fits: impl Fn(Vec3) -> bool,
    ) -> Option<usize> {
        let night = s.night();
        let (mut found, mut count) = (None, 0);
        for (i, site) in places.sites.iter().enumerate() {
            let off = flat(site.at).distance(flat(from));
            // The pontoons' piles are the pelicans' own: few, and boats lie beside them all day.
            let piles = site.class == Class::Harbour && site.spots.len() <= 6;
            let class = match kind {
                Kind::Pigeon if night || s.rain > 0.6 => site.class == Class::Roof,
                Kind::Pigeon => site.class == Class::Ground || site.class == Class::Roof && i % 4 == 0,
                Kind::Gull => site.class == Class::Harbour && !piles || site.at.x > 400.0 && site.class == Class::Roof,
                Kind::Pelican => piles,
                _ => site.class == Class::Bank,
            };
            // Of the pontoons there are three, so pelicans come from farther away.
            let far = if kind == Kind::Pelican { far.max(145.0) } else { far };
            if !class || off < near || off > far || !fits(site.at) {
                continue;
            }
            let taken = self.flocks.iter().any(|f| f.site == i || flat(places.sites[f.site].at).distance(flat(site.at)) < 14.0);
            let people = s.movers.iter().filter(|m| (m.at.y - site.at.y).abs() < 3.0).any(|m| {
                if !piles || m.is_vehicle() && m.speed() >= 0.8 {
                    m.gap(flat(site.at)) < 7.0
                } else {
                    // Somebody who sells tickets there is no danger from the next pile.
                    !m.is_vehicle() && site.spots.iter().any(|p| m.gap(flat(*p)) < PELICAN.shy.0 + 0.1)
                }
            });
            if taken || people {
                continue;
            }
            count += 1;
            if self.luck.below(count) == 0 {
                found = Some(i);
            }
        }
        found
    }

    /// The whole flock goes up, the nearest to the danger first.
    fn startle(&mut self, f: usize, from: Vec2, places: &Places, told: &mut Told) {
        let luck = &mut self.luck;
        let flock = &mut self.flocks[f];
        let h = habit(flock.kind);
        for b in flock.birds.iter_mut() {
            if matches!(b.mode, Mode::Down | Mode::Floats(_)) {
                b.mode = Mode::Starts((flat(b.body.at).distance(from) * 0.03).min(0.25) + luck.between(0.02, 0.12));
            } else if b.mode == Mode::Lands {
                b.mode = Mode::Air;
            }
        }
        if let Flight::Up { .. } = flock.flight {
            return;
        }
        if flock.settled() && flock.kind != Kind::Heron {
            told.sound("flutter", places.sites[flock.site].at, 0.9, if flock.kind == Kind::Pigeon { 1.0 } else { 0.7 });
        } else if flock.settled() {
            // A heron complains about it.
            told.sound("caw", places.sites[flock.site].at, 0.5, 0.6);
        }
        flock.flight = rise(flock.kind, h, places.sites[flock.site].at, Some(from), luck);
    }

    pub fn hear(&mut self, at: Vec3, din: Din, places: &Places, told: &mut Told) {
        for f in 0..self.flocks.len() {
            let middle = self.flocks[f].middle();
            // Gulls start at a shot from farther away; a horn means nothing on a roof, and little to pigeons, who live beside it.
            let street = matches!(din, Din::Horn | Din::Siren);
            let reach = din.reach()
                * match self.flocks[f].kind {
                    Kind::Pigeon if street => 0.4,
                    Kind::Pigeon => 1.0,
                    _ => 1.25,
                };
            let high = middle.y - at.y > 5.0 && street;
            if middle.distance(at) < reach && !high {
                self.startle(f, flat(at), places, told);
            }
        }
    }

    /// A shot from one place to another. Returns whether it touched a bird, which then falls stunned.
    pub fn shot(&mut self, from: Vec3, to: Vec3, told: &mut Told) -> bool {
        let mut touched = false;
        for b in self.flocks.iter_mut().flat_map(|f| &mut f.birds) {
            if matches!(b.mode, Mode::Stunned(_)) || off_line(b.body.middle(), from, to) > b.body.kind.girth().0 {
                continue;
            }
            touched = true;
            b.mode = Mode::Stunned(self.luck.between(12.0, 18.0));
            b.goal = None;
            b.body.velocity = b.body.velocity * 0.4 + (to - from).normalize_or_zero() * 1.5;
            told.add(News::Dust { at: b.body.middle(), size: 0.5 });
        }
        touched
    }

    pub fn step(&mut self, s: &Senses, places: &Places, told: &mut Told, dt: f32) {
        self.tick = self.tick.wrapping_add(1);
        for f in 0..self.flocks.len() {
            self.mind(f, s, places, told, dt);
            let flight = self.flocks[f].flight;
            let mut flock = std::mem::take(&mut self.flocks[f].birds);
            for i in 0..flock.len() {
                let mut b = flock[i];
                b.body.keep();
                let near = crowded(&flock, i);
                self.fly_or_walk(&mut b, i, f, flight, near, s, places, told, dt);
                flock[i] = b;
            }
            self.flocks[f].birds = flock;
        }
    }

    /// What the flock as a whole does next.
    fn mind(&mut self, f: usize, s: &Senses, places: &Places, told: &mut Told, dt: f32) {
        let kind = self.flocks[f].kind;
        let h = habit(kind);
        let site = &places.sites[self.flocks[f].site];
        // On the ground: who comes too near?
        if !matches!(self.flocks[f].flight, Flight::Up { .. }) {
            let near = |m: &&Mover| (m.at.y - site.at.y).abs() < 2.5 && m.gap(flat(site.at)) < 24.0;
            let danger = s.movers.iter().filter(near).find(|m| {
                let speed = m.speed();
                self.flocks[f].birds.iter().filter(|b| matches!(b.mode, Mode::Down | Mode::Lands)).any(|b| {
                    let p = flat(b.body.at);
                    let nears = m.nears(p).max(0.0);
                    let far = if m.is_vehicle() {
                        // A parked car is a thing like others, and one that goes past is no danger.
                        if speed < 0.8 || m.misses(p) > 1.0 { 0.3 } else { 1.5 + 0.7 * nears }
                    } else if kind == Kind::Pigeon && strolls(m) {
                        // They step out of the way of these.
                        0.35
                    } else {
                        (h.shy.0 + h.shy.1 * (nears - 1.0).max(0.0)) * if m.low { 0.6 } else { 1.0 }
                    };
                    m.gap(p) < far
                })
            });
            if let Some(m) = danger {
                self.startle(f, flat(m.at), places, told);
            }
        }
        let flock = &mut self.flocks[f];
        flock.call -= dt;
        if flock.call < 0.0 {
            let at = flock.middle();
            flock.call = self.luck.between(5.0, 14.0);
            let near = s.eye.distance(at);
            let pitch = self.luck.between(0.92, 1.1);
            match kind {
                Kind::Gull if near < 90.0 && !s.night() => told.sound("gull", at, 0.8, pitch),
                Kind::Pigeon if near < 16.0 && flock.settled() => told.sound("coo", at, 0.5, pitch),
                _ => {}
            }
        }
        let over = match &mut self.flocks[f].flight {
            Flight::Settled { left } | Flight::Up { left, .. } => {
                *left -= dt;
                *left < 0.0
            }
            Flight::Down { since } => {
                *since += dt;
                *since > 25.0
            }
        };
        match self.flocks[f].flight {
            Flight::Settled { .. } if over => {
                // For no reason at all, as birds do; at night they stay.
                if s.night() || s.rain > 0.6 {
                    self.flocks[f].flight = Flight::Settled { left: 60.0 };
                } else {
                    let away = flat(site.at) + ahead(self.luck.between(-3.1, 3.1)) * 9.0;
                    self.startle(f, away, places, told);
                }
            }
            Flight::Up { .. } if over => {
                let from = self.flocks[f].middle();
                let site = self.site_for(kind, s, places, from, (18.0, 110.0), |_| true).unwrap_or(self.flocks[f].site);
                let flock = &mut self.flocks[f];
                flock.site = site;
                flock.flight = Flight::Down { since: 0.0 };
                let spots = places.sites[site].spots.len();
                for (i, b) in flock.birds.iter_mut().enumerate() {
                    b.spot = i % spots;
                    if b.mode == Mode::Air {
                        b.mode = Mode::Lands;
                    }
                }
            }
            Flight::Down { .. } => {
                let flock = &mut self.flocks[f];
                if flock.birds.iter().all(|b| b.mode != Mode::Lands) {
                    flock.flight = Flight::Settled { left: self.luck.between(h.rest.0, h.rest.1) };
                } else if over {
                    // It cannot get there; up again, and somewhere else.
                    let from = flock.middle();
                    self.flocks[f].flight = rise(kind, h, from, None, &mut self.luck);
                    self.flocks[f].birds.iter_mut().filter(|b| b.mode == Mode::Lands).for_each(|b| b.mode = Mode::Air);
                }
            }
            _ => {}
        }
    }

    fn fly_or_walk(
        &mut self,
        b: &mut Bird,
        i: usize,
        f: usize,
        flight: Flight,
        near: Vec3,
        s: &Senses,
        places: &Places,
        told: &mut Told,
        dt: f32,
    ) {
        let kind = b.body.kind;
        let h = habit(kind);
        let site = &places.sites[self.flocks[f].site];
        match b.mode {
            Mode::Down => self.on_the_ground(b, site, s, dt),
            Mode::Starts(left) => {
                b.mode = if left > dt { Mode::Starts(left - dt) } else { Mode::Air };
                if b.mode == Mode::Air {
                    let away = lift(ahead(b.body.yaw), 0.0) * 2.0;
                    b.body.velocity = away + Vec3::Y * 4.0;
                    b.goal = None;
                }
            }
            Mode::Air => {
                let Flight::Up { middle, height, round, sense, .. } = flight else {
                    b.mode = Mode::Lands;
                    return;
                };
                let p = flat(b.body.at);
                let middle = middle + Vec2::new(b.own.x, b.own.y) * 2.5;
                let out = p - middle;
                let far = out.length().max(0.1);
                let own = round + b.own.x * 3.0;
                let mut way = left(out / far) * sense + out / far * ((own - far) / own * 1.6).clamp(-1.5, 1.5);
                if b.dodge > 0.0 {
                    way += left(flat(b.body.velocity).normalize_or_zero()) * sense * 2.0;
                }
                let rises = ((height + b.own.y * 1.8 - b.body.at.y) * 0.8).clamp(-2.5, 4.5);
                let rises = if b.dodge > 0.0 { rises.max(4.0) } else { rises };
                let way = way.normalize_or_zero() * h.speed * (1.0 + 0.12 * b.own.y);
                self.wing(b, i, lift(way, rises) + near * 2.5, s, dt);
                // Pelicans see a fish now and then.
                if kind == Kind::Pelican && over_deep(s, p) && b.body.at.y > 3.0 && b.dodge <= 0.0 && self.luck.often(0.045, dt) {
                    b.mode = Mode::Plunge;
                }
            }
            Mode::Lands => {
                let goal = site.spots[b.spot];
                let d = goal - b.body.at;
                let far = flat(d).length();
                if far < 0.4 && d.y.abs() < 0.45 {
                    b.body.at = goal;
                    b.body.ground = Some(goal.y);
                    (b.body.velocity, b.body.pitch, b.body.roll) = (Vec3::ZERO, 0.0, 0.0);
                    (b.mode, b.body.pose, b.next) = (Mode::Down, Pose::Stand, self.luck.between(0.3, 3.0));
                    return;
                }
                let speed = (1.0 + far * 0.9).min(h.speed);
                // From above, so that nothing low is in the way.
                let over = (far * 0.4).min(7.0);
                let rises = ((d.y + over) * 1.6).clamp(-3.5, 4.0);
                let rises = if b.dodge > 0.0 { 4.0 } else { rises };
                let push = if far > 6.0 { near * 2.0 } else { Vec3::ZERO };
                self.wing(b, i, lift(flat(d).normalize_or_zero() * speed, rises) + push, s, dt);
                if far < 5.0 {
                    b.body.pose = Pose::Fly;
                }
            }
            Mode::Plunge => {
                let p = flat(b.body.at);
                let water = (s.swell)(p);
                b.body.pose = Pose::Plunge;
                let way = ahead(b.body.yaw) * 5.0;
                b.body.velocity = b.body.velocity.lerp(lift(way, -11.0), (5.0 * dt).min(1.0));
                b.body.pitch = toward(b.body.pitch, -1.1, 4.0 * dt);
                b.body.roll = 0.0;
                b.body.at += b.body.velocity * dt;
                b.body.ground = None;
                if b.body.at.y < water {
                    b.body.at.y = water;
                    told.add(News::Splash { at: b.body.at, size: 0.9 });
                    told.sound("splash", b.body.at, 0.6, 1.1);
                    b.mode = Mode::Floats(self.luck.between(4.0, 9.0));
                } else if !over_deep(s, p) {
                    b.mode = Mode::Air;
                }
            }
            Mode::Floats(left) => {
                let p = flat(b.body.at) + ahead(b.body.yaw) * 0.25 * dt;
                b.body.at = lift(p, (s.swell)(p));
                b.body.velocity = Vec3::ZERO;
                (b.body.pitch, b.body.roll, b.body.pose) = (toward(b.body.pitch, 0.0, 3.0 * dt), 0.0, Pose::Float);
                b.mode = if left > dt { Mode::Floats(left - dt) } else { Mode::Air };
                if b.mode == Mode::Air {
                    b.body.velocity = lift(ahead(b.body.yaw) * 4.0, 3.0);
                }
            }
            Mode::Stunned(left) => {
                let p = flat(b.body.at);
                if over_water(s, p) && b.body.at.y <= (s.swell)(p) + 0.05 {
                    b.body.at.y = (s.swell)(p);
                    b.body.velocity = Vec3::ZERO;
                    b.body.pose = Pose::Limp;
                    b.body.ground = None;
                } else {
                    // Wings slow the fall.
                    b.body.velocity.y = b.body.velocity.y.max(-6.0);
                    b.body.slump(s.solids, dt);
                }
                (b.body.pitch, b.body.roll) = (0.0, 0.0);
                b.mode = if left > dt { Mode::Stunned(left - dt) } else { Mode::Air };
                if b.mode == Mode::Air {
                    b.body.velocity = Vec3::Y * 3.0;
                    if self.flocks[f].settled() {
                        b.mode = Mode::Lands;
                    }
                }
            }
        }
    }

    fn on_the_ground(&mut self, b: &mut Bird, site: &Site, s: &Senses, dt: f32) {
        let kind = b.body.kind;
        let walks = site.class == Class::Ground || kind == Kind::Heron;
        let spot = flat(site.spots[b.spot]);
        b.next -= dt;
        let mut hurry = 1.0;
        // Out of the way of somebody who only strolls by.
        if walks && kind == Kind::Pigeon {
            let p = flat(b.body.at);
            if let Some(m) = s.movers.iter().find(|m| !m.is_vehicle() && m.gap(p) < 1.9) {
                let away = (p - flat(m.at)).normalize_or(Vec2::X);
                let side = left(flat(m.velocity).normalize_or_zero());
                // Not along the way they walk: there they come after it.
                let out = if m.speed() > 0.3 && m.nears(p) > 0.0 { side * away.dot(side).signum() } else { away };
                b.goal = Some(p + out * 0.9);
                b.next = 0.8;
                hurry = 1.5;
            }
        }
        if b.next < 0.0 {
            let what = self.luck.unit();
            b.next = self.luck.between(0.6, 3.4) * if kind == Kind::Heron { 3.0 } else { 1.0 };
            b.goal = None;
            b.body.pose = if what < 0.45 && walks && !s.night() { Pose::Low } else { Pose::Stand };
            if what > 0.7 && walks {
                let reach = if kind == Kind::Heron { 0.6 } else { 1.4 };
                b.goal = Some(spot + ahead(self.luck.between(-3.1, 3.1)) * self.luck.between(0.2, reach));
            } else if what > 0.6 {
                let yaw = b.body.yaw + self.luck.between(-1.2, 1.2);
                b.body.yaw = turn(0.0, yaw);
            }
            b.body.look = self.luck.between(-0.9, 0.9);
        }
        let way = b.goal.map_or(Vec2::ZERO, |g| g - flat(b.body.at));
        if way.length() < 0.08 {
            b.goal = None;
        }
        if b.goal.is_some() {
            b.body.pose = Pose::Stand;
            if b.body.tread(s.solids, way, if kind == Kind::Heron { 0.35 } else { 0.75 * hurry }, dt) {
                b.goal = None;
            }
        } else {
            b.body.velocity = Vec3::ZERO;
        }
    }

    /// One step in the air towards a velocity, round what is solid.
    fn wing(&mut self, b: &mut Bird, i: usize, wish: Vec3, s: &Senses, dt: f32) {
        let h = habit(b.body.kind);
        b.dodge = (b.dodge - dt).max(0.0);
        let quick = if h.speed > 10.0 { 14.0 } else { 7.0 };
        let change = wish - b.body.velocity;
        let push = change.clamp_length_max(quick * dt);
        b.body.velocity += push;
        let from = b.body.at;
        let speed = b.body.velocity.length();
        if (self.tick as usize + i).is_multiple_of(4) && speed > 2.0 {
            let way = b.body.velocity / speed;
            let look = (speed * 0.8).min(9.0);
            if way.y > -0.6 && s.solids.sweep(from + Vec3::Y * 0.2, way, look, 0.3) < look - 0.05 {
                b.dodge = 0.7;
            }
        }
        let mut to = from + b.body.velocity * dt;
        let p = s.solids.slide(flat(to), 0.2, to.y - 0.05, to.y + 0.3).0;
        // Under a roof it cannot rise any farther.
        if b.body.velocity.y > 0.0 && b.dodge > 0.0 && s.solids.ceiling(p, from.y + 0.1) < to.y + 0.5 {
            to.y = from.y;
        }
        let wet = over_water(s, p);
        let floor = if wet { (s.swell)(p) + 0.4 } else { s.solids.ground(p, from.y + 0.4, 0.0) };
        b.body.ground = (!wet).then_some(floor);
        b.body.at = lift(p, to.y.max(floor + 0.02));
        // The way it flies, and leans into the turn.
        let flown = flat(b.body.velocity);
        if flown.length() > 0.6 {
            let turned = turn(b.body.yaw, yaw_of(flown));
            b.body.face(yaw_of(flown), 5.0 * dt);
            b.body.roll = toward(b.body.roll, (-turned * 1.6).clamp(-0.8, 0.8), 2.5 * dt);
        }
        b.body.pitch = toward(b.body.pitch, (b.body.velocity.y / speed.max(3.0)).clamp(-0.5, 0.6), 2.0 * dt);
        b.body.phase += TAU * h.beat * dt * (1.0 + 0.1 * b.own.x);
        // Beats go on for a while, and then it glides for a while.
        let share = (self.tick as f32 * dt * 0.16 + b.own.z / TAU).fract();
        let glides = share < h.glides && b.body.velocity.y < 0.9 && b.dodge <= 0.0;
        b.body.pose = if glides { Pose::Glide } else { Pose::Fly };
    }
}

/// Somebody of the town who walks by and minds their own business; a flock knows them.
fn strolls(m: &Mover) -> bool {
    !m.player && m.speed() < 2.0
}

fn over_water(s: &Senses, p: Vec2) -> bool {
    // Most birds are over the town, where it need not be looked up.
    (p.x > QUAY - 2.0 || ring(p) < 1.1) && s.solids.ground(p, 0.0, 0.0) < (s.swell)(p) - 0.05
}
fn over_deep(s: &Senses, p: Vec2) -> bool {
    p.x > QUAY + 6.0 && s.solids.ground(p, 0.7, 0.0) < (s.swell)(p) - 2.0
}

/// A round in the air, a little away from where it began. Those of the bay fly over the water.
fn rise(kind: Kind, h: &Habit, from: Vec3, danger: Option<Vec2>, luck: &mut Luck) -> Flight {
    let away = danger.map_or(Vec2::ZERO, |d| (flat(from) - d).normalize_or_zero());
    let mut middle = flat(from) + away * 14.0;
    if kind == Kind::Pelican {
        middle.x = middle.x.max(QUAY + 62.0);
    }
    let height = from.y.max(0.0) + luck.between(h.height.0, h.height.1);
    let sense = if luck.unit() < 0.5 { 1.0 } else { -1.0 };
    Flight::Up { left: luck.between(h.up.0, h.up.1), middle, height, round: luck.between(h.round.0, h.round.1), sense }
}

/// Which way the others are too near.
fn crowded(birds: &[Bird], i: usize) -> Vec3 {
    let me = birds[i].body.at;
    let room = 1.4 * birds[i].body.kind.girth().0.max(0.5) / 0.5;
    let others = birds.iter().enumerate().filter(|(k, b)| *k != i && b.mode != Mode::Down);
    others.fold(Vec3::ZERO, |sum, (_, b)| {
        let d = me - b.body.at;
        let far = d.length();
        if far < room { sum + d.normalize_or(Vec3::Y) * (1.0 - far / room) } else { sum }
    })
}
