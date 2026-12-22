//! The open water near the camera: which of the twelve kinds are about, by water and hour; flying fish before a bow; and the boil
//! where small fish are driven up and the birds go in.

use crate::{
    body::Pose,
    geo::{Luck, ahead, facing, flat, lift, yaw_of},
    kinds::{BITES, Bites, Kind, Waters},
    loner::Loner,
    places::{on_reef, waters},
    school::School,
    senses::{News, Senses, Told},
};
use glam::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const SCHOOLS: usize = 3;
const SINGLES: usize = 4;
/// Both for the low, the middle and the high quality.
pub const LEVELS: [(usize, usize); 3] = [(2, 3), (SCHOOLS, SINGLES), (4, 5)];
/// Come in from here, and are forgotten from there. Under water one sees some 34 m.
const COME: (f32, f32) = (27.0, 40.0);
const GONE: f32 = 66.0;
const FLYERS: usize = 9;
const BOILS: usize = 2;
const SHOW: f32 = 11.0;

#[derive(Clone, Copy, Debug)]
pub struct Flyer {
    pub at: Vec3,
    pub velocity: Vec3,
    pub size: f32,
    phase: f32,
}

/// Small fish that leap out of white water.
#[derive(Clone, Copy, Debug)]
pub struct Boil {
    pub at: Vec2,
    pub since: f32,
    pub kind: Kind,
    splash: f32,
}

#[derive(Clone, Debug)]
pub struct Roam {
    /// How many schools and single ones come: one of [`LEVELS`].
    pub most: (usize, usize),
    pub schools: Vec<School>,
    pub singles: Vec<Loner>,
    pub flyers: Vec<Flyer>,
    pub boils: Vec<Boil>,
    look: f32,
    burst: f32,
    boil: f32,
    luck: Luck,
}

impl Roam {
    pub fn new(luck: Luck) -> Roam {
        let (schools, singles, flyers, boils) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        Roam { most: (SCHOOLS, SINGLES), schools, singles, flyers, boils, look: 0.0, burst: 3.0, boil: 25.0, luck }
    }

    /// Which kind comes next there: the common ones often, in their hours, and seldom one that is here already, or the harbour would
    /// be without herring on some days. `alone` asks for one that lives alone.
    pub fn pick(&mut self, water: Waters, hour: f32, alone: bool) -> Option<Kind> {
        let here = |kind: Kind| self.schools.iter().any(|k| k.kind == kind) || self.singles.iter().any(|l| l.kind == kind);
        let weight = |b: &Bites| b.weight(water, hour) * if here(b.kind) { 0.15 } else { 1.0 };
        let all: Vec<_> = BITES.iter().filter(|b| (b.school == 1) == alone).map(|b| (b.kind, weight(b))).collect();
        let mut at = self.luck.unit() * all.iter().map(|k| k.1).sum::<f32>();
        let next = all.into_iter().find(|(_, weight)| {
            at -= weight;
            at < 0.0
        });
        next.map(|k| k.0)
    }

    /// Fills the water round the camera, one at a time.
    fn settle(&mut self, s: &Senses) {
        let eye = flat(s.eye.at);
        self.schools.retain(|k| flat(k.middle).distance(eye) < GONE);
        self.singles.retain(|k| flat(k.at).distance(eye) < GONE);
        // From high up nobody sees a fish.
        if s.eye.at.y > 30.0 {
            return;
        }
        let alone = self.schools.len() >= self.most.0 || self.schools.len() > self.singles.len();
        if alone && self.singles.len() >= self.most.1 {
            return;
        }
        // Whoever looks from above does not see them come.
        let (low, high) = if s.under() { COME } else { (5.0, 32.0) };
        let p = eye + ahead(self.luck.between(-PI, PI)) * self.luck.between(low, high);
        let Some(water) = waters(p).filter(|_| s.deep(p, 1.6) && !on_reef(p)) else { return };
        let Some(kind) = self.pick(water, s.hour, alone) else { return };
        // They stay about where the camera is: whoever fishes here has them under the hook.
        let home = if s.deep(eye, 1.6) && !on_reef(eye) { eye + (p - eye) * 0.4 } else { p };
        let seed = Luck(self.luck.roll());
        let (floor, top) = (s.floor(p), crate::places::level(p));
        if alone {
            let y = floor + 0.05 + if matches!(kind, Kind::Flounder | Kind::Eel) { 0.0 } else { (top - floor) * 0.3 };
            let mut fish = Loner::new(kind, lift(p, y), 14.0, seed);
            fish.home = lift(home, y);
            self.singles.push(fish);
        } else {
            let count = BITES.iter().find(|b| b.kind == kind).map_or(1, |b| b.school);
            self.schools.push(School::new(kind, count, lift(p, (floor + top) / 2.0), home, 15.0, seed));
        }
    }

    /// Fish leap where the birds go in, and now and then by themselves.
    fn boils(&mut self, s: &Senses, dt: f32, told: &mut Told) {
        for b in &mut self.boils {
            b.since += dt;
            b.splash -= dt;
            if b.splash < 0.0 {
                b.splash = self.luck.between(0.25, 0.6);
                let p = b.at + ahead(self.luck.between(-PI, PI)) * self.luck.between(0.2, 2.2);
                told.add(News::Splash { at: lift(p, (s.swell)(p)), size: self.luck.between(0.25, 0.5) });
            }
        }
        self.boils.retain(|b| b.since < SHOW);
        self.boil -= dt;
        let new = |all: &[Boil], p: Vec2| all.len() < BOILS && all.iter().all(|b| b.at.distance(p) > 9.0) && s.deep(p, 1.5);
        let birds = s.feeding.iter().map(|b| flat(*b)).find(|p| s.away(*p) < 170.0 && new(&self.boils, *p));
        let own = (self.boil < 0.0).then(|| {
            self.boil = self.luck.between(45.0, 110.0);
            let way = yaw_of(flat(s.eye.forward)) + self.luck.between(-0.9, 0.9);
            flat(s.eye.at) + ahead(way) * self.luck.between(24.0, 70.0)
        });
        let own = own.filter(|p| !s.night() && waters(*p) != Some(Waters::Lake) && new(&self.boils, *p));
        if let Some(at) = birds.or(own) {
            let water = waters(at).unwrap_or(Waters::Bay);
            let kind = if water == Waters::Harbour { Kind::Herring } else { Kind::Mackerel };
            self.boils.push(Boil { at, since: 0.0, kind, splash: 0.0 });
            told.sound("boil", lift(at, -2.0), 0.8, self.luck.between(0.9, 1.1));
        }
    }

    /// They burst out before a fast bow, to both sides.
    fn flyers(&mut self, s: &Senses, dt: f32, told: &mut Told) {
        self.burst -= dt;
        let bow = s.hulls.iter().find(|h| h.velocity.length() > 7.0 && h.at.x > 690.0 && s.away(flat(h.at)) < 60.0);
        if let Some(h) = bow.filter(|_| self.burst < 0.0) {
            self.burst = self.luck.between(7.0, 16.0);
            let way = h.velocity.normalize();
            let from = flat(h.at) + way * (h.half.z + 5.0);
            for i in self.flyers.len()..FLYERS {
                let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                let p = from + way * self.luck.between(-2.0, 5.0) + way.perp() * side * self.luck.between(0.8, 2.6);
                let out = Vec2::from_angle(side * self.luck.between(0.25, 0.75)).rotate(way) * (h.velocity.length() * 0.6 + 6.0);
                if s.deep(p, 1.5) {
                    let at = lift(p, (s.swell)(p) + 0.05);
                    let size = self.luck.between(0.35, 0.45);
                    self.flyers.push(Flyer { at, velocity: lift(out, self.luck.between(2.4, 3.6)), size, phase: i as f32 });
                    told.add(News::Splash { at, size: 0.25 });
                }
            }
        }
        for f in &mut self.flyers {
            // The wings carry most of it.
            f.velocity.y -= if f.velocity.y > 0.0 { 5.0 } else { 1.7 } * dt;
            f.at += f.velocity * dt;
            f.phase = (f.phase + 14.0 * dt) % (TAU * 100.0);
        }
        self.flyers.retain(|f| {
            let p = flat(f.at);
            let flies = f.at.y > (s.swell)(p) && s.deep(p, 0.6);
            if !flies {
                told.add(News::Splash { at: f.at, size: 0.3 });
            }
            flies
        });
    }

    pub fn step(&mut self, s: &Senses, threats: &[crate::senses::Threat], dt: f32, told: &mut Told) {
        self.look -= dt;
        if self.look < 0.0 {
            self.look = 0.35;
            self.settle(s);
        }
        self.schools.iter_mut().for_each(|k| k.step(s, threats, dt));
        for one in &mut self.singles {
            one.step(s, threats, dt, told);
        }
        self.boils(s, dt, told);
        self.flyers(s, dt, told);
    }
}

impl Flyer {
    pub fn pose(&self) -> Pose {
        let way = flat(self.velocity);
        let pitch = (self.velocity.y / way.length().max(1.0)).atan() * 0.6;
        Pose { at: self.at, turn: facing(yaw_of(way), pitch, 0.0), size: self.size, phase: self.phase, effort: 1.0, ..Pose::default() }
    }
}

impl Boil {
    /// Those in the air now: place, way and size. The same moment always shows the same.
    pub fn leapers(&self) -> impl Iterator<Item = (Vec3, f32, f32)> + '_ {
        (0..7u64).filter_map(move |i| {
            let beat = 0.95 + 0.07 * i as f32;
            let t = self.since / beat + i as f32 * 0.37;
            let mut luck = Luck((i << 40) ^ t.floor() as u64 ^ (u64::from(self.at.x.to_bits()) << 8));
            let way = luck.between(-PI, PI);
            let from = self.at + ahead(luck.between(-PI, PI)) * luck.between(0.0, 2.0);
            let k = t.fract() / 0.62;
            let y = luck.between(0.5, 1.0) * 4.0 * k * (1.0 - k) - 0.08;
            (k < 1.0).then(|| (lift(from + ahead(way) * k * 1.1, y), way, FRAC_PI_2 * 0.75 * (1.0 - 2.0 * k)))
        })
    }
    /// How white the water is, 0 to 1.
    pub fn white(&self) -> f32 {
        (self.since * 1.5).min(1.0) * ((SHOW - self.since) / 2.0).clamp(0.0, 1.0)
    }
}
