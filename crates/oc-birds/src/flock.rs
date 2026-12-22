//! Flocks that sit: in crowns, on wires, roofs, lamps and bins, and in the shallow water of the marsh. They pick, sing and look
//! about; something frightens them, and they go round together and come down again.

use crate::{
    bird::{Bird, Pose},
    frame::{Luck, ahead, flat, lift},
    kinds::Kind,
    places::{Class, Places, Site},
    wants::{News, Senses, Told},
};
use glam::Vec3;
use std::f32::consts::TAU;

/// What every way of living is told in a step.
pub struct Now<'a> {
    pub s: &'a Senses<'a>,
    pub places: &'a Places,
    pub dt: f32,
    /// Seconds since the birds came, for what goes round and round.
    pub time: f32,
    /// Something has frightened this group just now, from there.
    pub fright: Option<Vec3>,
    /// A hawk that crows have seen.
    pub hawk: Option<Vec3>,
    /// They have been frightened again and again, and would rather sit high up.
    pub nervous: bool,
    /// What flies near here and is no bird: its middle, and how much room it needs.
    pub flyers: &'a [(Vec3, f32)],
}
impl Now<'_> {
    /// A place in the air that keeps clear of what flies there: the nearer to it, the farther it is moved outward.
    pub fn clear_of(&self, to: Vec3) -> Vec3 {
        self.flyers.iter().fold(to, |to, (at, room)| {
            let way = to - *at;
            let far = way.length();
            if far < room * 1.6 { *at + way.normalize_or(Vec3::Y) * (room + 0.375 * far) } else { to }
        })
    }
}

/// Calls are few, so that a street with four flocks is no aviary.
#[derive(Clone, Copy, Debug, Default)]
pub struct Throat(pub f32);
impl Throat {
    pub fn call(&mut self, b: &Bird, s: &Senses, luck: &mut Luck, told: &mut Told) {
        let (name, pitch, volume) = b.kind.facts().voice;
        if self.0 > 0.0 || name.is_empty() || s.eye.distance(b.at) > 110.0 {
            return;
        }
        let song = b.kind.sings() && s.dawn() && !b.air;
        let pitch = pitch * luck.between(0.94, 1.06);
        told.sound(if song { "birdsong" } else { name }, b.middle(), volume, pitch);
        self.0 = if song { luck.between(0.5, 1.4) } else { luck.between(0.9, 2.6) };
    }
}

#[derive(Clone, Debug)]
pub struct Flock {
    pub site: usize,
    /// How much longer they go round.
    pub air: f32,
    /// Which way round, and how fast.
    spin: f32,
    /// How much longer they chase the hawk.
    pub mob: f32,
    /// How long they have been here undisturbed since they last went round.
    calm: f32,
    /// The bin is open.
    pub opened: bool,
    /// Every one's own place in the crowd.
    apart: Vec<Vec3>,
}

/// How a kind goes round: so far out, so high over the roofs, and for so long.
fn round(kind: Kind) -> (f32, f32, [f32; 2]) {
    match kind {
        Kind::Hawk => (26.0, 16.0, [22.0, 40.0]),
        Kind::Crow => (15.0, 5.0, [8.0, 16.0]),
        Kind::Parrot => (22.0, 4.0, [9.0, 18.0]),
        Kind::Spoonbill | Kind::Egret => (24.0, 6.0, [12.0, 20.0]),
        Kind::Owl => (12.0, 1.0, [2.0, 4.0]),
        _ => (9.0, 2.5, [5.0, 12.0]),
    }
}

impl Flock {
    pub fn new(site: usize, many: usize, luck: &mut Luck) -> Flock {
        let apart = (0..many).map(|_| luck.ball() * Vec3::new(2.4, 1.1, 2.4)).collect();
        Flock { site, air: 0.0, spin: 1.0, mob: 0.0, calm: 0.0, opened: false, apart }
    }

    /// Everybody sits, or already comes down.
    pub fn arrive(kind: Kind, site: &Site, many: usize, luck: &mut Luck) -> Vec<Bird> {
        let mut free: Vec<usize> = (0..site.perches.len()).collect();
        let low = kind.feeds_below() && site.perches.len() > site.high;
        let made = (0..many.min(free.len())).map(|_| {
            // Half of those that pick are on the ground.
            let wish =
                if low && luck.unit() < 0.5 { site.high + luck.below(site.perches.len() - site.high) } else { luck.below(site.high) };
            let k = free.iter().position(|f| *f == wish).unwrap_or(0);
            let spot = free.remove(k);
            let p = site.perches[spot];
            let yaw = p.yaw.unwrap_or_else(|| luck.between(-3.1, 3.1));
            Bird { spot, ground: Some(p.at.y), ..Bird::new(kind, p.at, yaw, luck) }
        });
        made.collect()
    }

    fn go_up(&mut self, birds: &mut [Bird], luck: &mut Luck) {
        let Some(first) = birds.first() else { return };
        let (_, _, [least, most]) = round(first.kind);
        self.air = luck.between(least, most);
        self.spin = if luck.unit() < 0.5 { 1.0 } else { -1.0 };
        self.calm = 0.0;
        for b in birds.iter_mut().filter(|b| !b.air) {
            // Not all in the same moment.
            b.wait = luck.between(0.0, 0.45);
        }
    }

    /// Those that were on the ground take the free places over it.
    fn up_there(&self, birds: &mut [Bird], high: usize) {
        let mut taken = birds.iter().fold(0u32, |all, b| all | 1 << b.spot);
        for b in birds.iter_mut().filter(|b| b.spot >= high) {
            if let Some(free) = (0..high).find(|i| taken & 1 << i == 0) {
                taken |= 1 << free;
                b.spot = free;
            }
        }
    }

    pub fn step(&mut self, birds: &mut [Bird], now: &Now, throat: &mut Throat, luck: &mut Luck, told: &mut Told) {
        let Some(kind) = birds.first().map(|b| b.kind) else { return };
        let site = &now.places.sites[self.site];
        let (s, dt) = (now.s, now.dt);
        if let Some(from) = now.fright
            && self.air <= 0.0
        {
            self.go_up(birds, luck);
            if now.nervous {
                self.up_there(birds, site.high);
            }
            if birds.len() > 2 || !kind.is_small() {
                told.sound("flutter", site.at, 0.5 + 0.04 * birds.len() as f32, if kind.is_small() { 1.1 } else { 0.75 });
            }
            throat.0 = throat.0.min(0.2);
            // Away from what it was, first of all.
            for b in birds.iter_mut() {
                b.velocity += lift(flat(b.at - from).normalize_or_zero() * 2.0, 0.0);
            }
        }
        self.mob = if now.hawk.is_some() { self.mob - dt } else { 0.0 };
        self.air -= dt;
        // Not while they go round, or a hawk would go up again as soon as it sits.
        self.calm = if self.air > 0.0 { 0.0 } else { self.calm + dt };
        // A hawk goes up now and then without any reason, and an owl changes its branch.
        let restless = match kind {
            Kind::Hawk => 35.0,
            Kind::Owl => 55.0,
            Kind::Parrot => 45.0,
            _ => f32::INFINITY,
        };
        if self.calm > restless && !s.wet() && !kind.sleeps(s.hour) {
            self.go_up(birds, luck);
        }
        let (wide, over, _) = round(kind);
        let speed = kind.facts().speed;
        let turns = self.spin * now.time * speed / wide;
        let centre = lift(flat(site.at), site.clear + over);
        let mut taken = birds.iter().fold(0u32, |all, b| all | 1 << b.spot);
        for (i, b) in birds.iter_mut().enumerate().filter(|(_, b)| b.stun <= 0.0) {
            let own = self.apart[i % self.apart.len()];
            let up = self.air > 0.0 || self.mob > 0.0;
            if up && !b.air {
                b.wait -= dt;
                if b.wait > 0.0 {
                    continue;
                }
                b.takes_off(s, centre);
            }
            if up {
                let goal = match now.hawk {
                    Some(hawk) if self.mob > 0.0 => {
                        // One after the other goes for its back.
                        let a = now.time * 2.6 + i as f32 * TAU / 5.0;
                        hawk + lift(ahead(a) * (1.4 + 1.2 * (now.time * 1.7 + i as f32).sin().abs()), 0.7 + 0.5 * a.cos())
                    }
                    // All turn at the same time, each in its own place.
                    _ => centre + lift(ahead(turns) * wide, (now.time * 0.7).sin()) + own * (1.0 + 0.3 * (now.time * 0.9).sin()),
                };
                b.fly(s, now.clear_of(goal), speed * if self.mob > 0.0 { 1.3 } else { 1.1 }, dt);
                b.air = true;
                // Loud ones are loud in the air.
                if matches!(kind, Kind::Parrot | Kind::Crow) && !s.wet() {
                    throat.call(b, s, luck, told);
                }
            } else if b.air {
                let perch = site.perches[b.spot];
                b.wait -= dt;
                if b.fly(s, perch.at, speed, dt) {
                    b.yaw = perch.yaw.unwrap_or(b.yaw);
                    b.ground = Some(perch.at.y);
                    b.wait = luck.between(0.5, 3.0);
                }
            } else if let Some(goal) = b.goal {
                let fast = if kind.wades() { 0.35 } else { 0.9 };
                if b.walk(s, flat(goal), fast, dt) {
                    b.wait = luck.between(0.5, 2.0);
                }
            } else {
                b.wait -= dt;
                if b.wait <= 0.0 {
                    self.next(b, site, &mut taken, now, throat, luck, told);
                }
            }
        }
        if site.class == Class::Bin && !self.opened && self.calm > 6.0 {
            let lid = birds.iter().find(|b| b.spot == 0 && !b.air && b.stun <= 0.0);
            if let Some(b) = lid.filter(|b| b.kind == Kind::Crow) {
                self.opened = true;
                told.add(News::Dust { at: b.at, size: 0.5 });
                throat.0 = 0.0;
                throat.call(b, s, luck, told);
            }
        }
    }

    /// What it does next, where it sits.
    fn next(&self, b: &mut Bird, site: &Site, taken: &mut u32, now: &Now, throat: &mut Throat, luck: &mut Luck, told: &mut Told) {
        let s = now.s;
        let below = b.spot >= site.high;
        (b.look, b.pose) = (0.0, Pose::Stand);
        if b.kind.sleeps(s.hour) || s.wet() {
            // An owl sleeps upright.
            b.pose = Pose::Sleep;
            b.wait = luck.between(5.0, 11.0);
            return;
        }
        let mut goes = |b: &mut Bird, low: usize, high: usize, luck: &mut Luck| {
            let wish = low + luck.below(high - low);
            if high > low && *taken & 1 << wish == 0 {
                *taken = *taken & !(1 << b.spot) | 1 << wish;
                b.spot = wish;
                return Some(site.perches[wish].at);
            }
            None
        };
        let chance = luck.unit();
        if b.kind == Kind::Owl {
            // It looks round and round, and says one thing in half a minute.
            b.look = luck.between(-2.5, 2.5);
            b.wait = luck.between(1.5, 4.5);
            if chance < 0.14 {
                b.pose = Pose::Call;
                b.look = 0.0;
                throat.call(b, s, luck, told);
            }
        } else if b.kind.wades() {
            b.look = luck.between(-0.8, 0.8);
            b.pose = if chance < 0.75 { Pose::Low } else { Pose::Stand };
            b.wait = luck.between(4.0, 12.0);
            if chance > 0.85 {
                b.goal = goes(b, 0, site.perches.len(), luck);
            }
        } else if below {
            // Dusk and danger bring them up; crumbs keep them down.
            if chance < 0.12 || s.dusk() || now.nervous && site.high > 1 {
                if let Some(at) = goes(b, 0, site.high, luck) {
                    b.takes_off(s, at);
                }
            } else if chance < 0.42 {
                b.goal = goes(b, site.high, site.perches.len(), luck);
            } else {
                b.pose = Pose::Low;
            }
            b.wait = luck.between(0.8, 2.6);
        } else {
            let sings = if s.dawn() { 0.6 } else { 0.24 };
            b.wait = luck.between(1.2, 4.5);
            let busy = b.kind == Kind::Crow && site.class == Class::Bin;
            if busy && chance < 0.7 {
                b.pose = Pose::Low;
            } else if chance < sings && b.kind != Kind::Hawk {
                b.pose = Pose::Call;
                b.wait = luck.between(0.7, 1.5);
                throat.call(b, s, luck, told);
            } else if chance > 0.9 && b.kind.feeds_below() && !s.dusk() && !now.nervous {
                if let Some(at) = goes(b, site.high, site.perches.len(), luck) {
                    b.takes_off(s, at);
                }
            } else if chance > 0.82 {
                if let Some(at) = goes(b, 0, site.high, luck) {
                    b.takes_off(s, at);
                }
            } else {
                b.look = luck.between(-1.2, 1.2);
                if b.kind == Kind::Hawk && chance < 0.05 {
                    throat.call(b, s, luck, told);
                }
            }
        }
    }
}
