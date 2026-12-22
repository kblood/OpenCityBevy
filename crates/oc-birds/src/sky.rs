//! Birds that hardly ever sit: vultures over open country, the osprey over the bay, hummingbirds at the tubs, bats round the lamps,
//! the great flock that turns over the roofs at sunset, and geese on their way to somewhere better.

use crate::{
    bird::{Bird, Pose},
    flock::{Now, Throat},
    frame::{Luck, ahead, flat, left, lift, yaw_of},
    kinds::Kind,
    model::TUB,
    places::SEA,
    wants::{News, Senses, Told},
};
use glam::{Vec2, Vec3};

/// Puts a bird where a sum says it is, and lets it look as if it had flown there.
fn carry(b: &mut Bird, to: Vec3, now: &Now) {
    let (to, dt) = (now.clear_of(to), now.dt);
    if b.air {
        // Back from a fall: it catches up.
        let way = to - b.at;
        let far = way.length();
        let speed = b.kind.facts().speed * 1.8;
        b.velocity = way / far.max(0.01) * speed;
        b.at += way.clamp_length_max(speed * dt);
        b.air = far > 1.0;
    } else {
        b.velocity = (to - b.at) / dt;
        b.at = to;
    }
    b.wings(dt);
}

// ---- vultures -----------------------------------------------------------------------------------------------------------

/// Three to five that go round in rising air and look down.
#[derive(Clone, Copy, Debug)]
pub struct Kettle {
    middle: Vec3,
}
impl Kettle {
    pub fn new(at: Vec2, luck: &mut Luck) -> Kettle {
        Kettle { middle: lift(at, luck.between(95.0, 125.0)) }
    }
    fn place(&self, i: usize, time: f32) -> Vec3 {
        let k = i as f32;
        let wide = 34.0 + 11.0 * k;
        let turn = time * 9.5 / wide + k * 1.9;
        // The whole kettle wanders with the wind.
        let drift = Vec3::new((time * 0.021).sin() * 45.0, 6.0 * (time * 0.05 + k).sin() + 9.0 * k, (time * 0.017).cos() * 45.0);
        self.middle + drift + lift(ahead(turn) * wide, 0.0)
    }
    pub fn arrive(&self, time: f32, luck: &mut Luck) -> Vec<Bird> {
        let many = 3 + luck.below(3);
        (0..many).map(|i| Bird { pose: Pose::Glide, ..Bird::new(Kind::Vulture, self.place(i, time), 0.0, luck) }).collect()
    }
    pub fn step(&self, birds: &mut [Bird], now: &Now) {
        for (i, b) in birds.iter_mut().enumerate().filter(|(_, b)| b.stun <= 0.0) {
            carry(b, self.place(i, now.time), now);
            // One lazy beat in a long while.
            if (now.time * 0.21 + i as f32 * 0.7).sin() < 0.96 {
                b.pose = Pose::Glide;
            }
        }
    }
}

// ---- the osprey ---------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hunt {
    /// Goes round and looks, for so long.
    Looks(f32),
    /// Stands in the air over a fish.
    Hangs(f32),
    Falls,
    /// Carries what it has caught to its perch.
    Home,
    Eats(f32),
}

/// One osprey and the water it lives from.
#[derive(Clone, Copy, Debug)]
pub struct Fisher {
    middle: Vec2,
    /// Among the places: where it eats.
    pub site: usize,
    hunt: Hunt,
    fish: Vec3,
}
const HEIGHT: f32 = 24.0;

impl Fisher {
    pub fn new(site: usize, perch: Vec3, luck: &mut Luck) -> Fisher {
        let middle = Vec2::new(perch.x + 45.0, perch.z + if perch.z < 0.0 { 45.0 } else { -45.0 });
        Fisher { middle, site, hunt: Hunt::Looks(luck.between(4.0, 9.0)), fish: Vec3::ZERO }
    }
    fn round(&self, time: f32) -> Vec3 {
        lift(self.middle + ahead(time * 0.3) * Vec2::new(28.0, 36.0), SEA + HEIGHT + 2.5 * (time * 0.37).sin())
    }
    pub fn arrive(&self, time: f32, luck: &mut Luck) -> Vec<Bird> {
        vec![Bird { air: true, ..Bird::new(Kind::Osprey, self.round(time), 0.0, luck) }]
    }

    pub fn step(&mut self, birds: &mut [Bird], now: &Now, throat: &mut Throat, luck: &mut Luck, told: &mut Told) {
        let Some(b) = birds.first_mut().filter(|b| b.stun <= 0.0) else { return };
        let (s, dt) = (now.s, now.dt);
        let site = &now.places.sites[self.site];
        let perch = site.perches[site.perches.len() / 2].at;
        let speed = b.kind.facts().speed;
        let asleep = b.kind.sleeps(s.hour);
        if now.fright.is_some() && matches!(self.hunt, Hunt::Eats(_) | Hunt::Hangs(_)) {
            if let Hunt::Eats(_) = self.hunt {
                b.takes_off(s, self.round(now.time));
            }
            b.holds = false;
            self.hunt = Hunt::Looks(luck.between(12.0, 20.0));
            throat.call(b, s, luck, told);
        }
        self.hunt = match self.hunt {
            Hunt::Looks(left) => {
                b.fly(s, self.round(now.time), speed * 1.3, dt);
                b.air = true;
                if asleep || s.wet() {
                    // Nothing to be seen in the water now.
                    b.takes_off(s, perch);
                    Hunt::Home
                } else if left <= 0.0 {
                    let on = flat(b.at) + flat(b.velocity).normalize_or(Vec2::Y) * 9.0;
                    self.fish = lift(on, (s.swell)(on).max(SEA - 1.0));
                    throat.call(b, s, luck, told);
                    Hunt::Hangs(luck.between(1.6, 2.8))
                } else {
                    Hunt::Looks(left - dt)
                }
            }
            Hunt::Hangs(left) => {
                let over = self.fish + Vec3::Y * (HEIGHT - 6.0);
                b.velocity += ((over - b.at) * 1.2 - b.velocity) * (3.0 * dt).min(1.0);
                b.at += b.velocity * dt;
                b.wings(dt);
                (b.pose, b.pitch, b.roll) = (Pose::Hover, 0.0, 0.0);
                if left > 0.0 { Hunt::Hangs(left - dt) } else { Hunt::Falls }
            }
            Hunt::Falls => {
                let way = self.fish - b.at;
                b.velocity += (way.normalize_or(Vec3::NEG_Y) * 23.0 - b.velocity).clamp_length_max(26.0 * dt);
                b.at += b.velocity * dt;
                b.pose = Pose::Stoop;
                if b.at.y > self.fish.y + 0.3 {
                    Hunt::Falls
                } else {
                    // Feet first. Two out of three times there is a fish in them.
                    b.at.y = self.fish.y + 0.3;
                    b.velocity = lift(flat(b.velocity) * 0.2, 2.0);
                    told.add(News::Splash { at: self.fish, size: 1.1 });
                    b.holds = luck.unit() < 0.67;
                    if b.holds {
                        b.takes_off(s, perch);
                        Hunt::Home
                    } else {
                        Hunt::Looks(luck.between(10.0, 22.0))
                    }
                }
            }
            Hunt::Home => {
                if b.fly(s, perch, if b.holds { speed * 0.8 } else { speed }, dt) {
                    b.ground = Some(perch.y);
                    Hunt::Eats(if asleep { 60.0 } else { luck.between(16.0, 28.0) })
                } else {
                    Hunt::Home
                }
            }
            Hunt::Eats(left) => {
                let eats = b.holds && (now.time * 1.3).sin() > -0.3;
                b.pose = if asleep {
                    Pose::Sleep
                } else if eats {
                    Pose::Low
                } else {
                    Pose::Stand
                };
                if left > 0.0 || asleep || s.wet() {
                    Hunt::Eats(left - dt)
                } else {
                    b.holds = false;
                    b.takes_off(s, self.round(now.time));
                    Hunt::Looks(luck.between(10.0, 22.0))
                }
            }
        };
        // After a fall it flies on from wherever it is.
        if b.air && matches!(self.hunt, Hunt::Eats(_)) {
            self.hunt = Hunt::Home;
        }
    }
}

// ---- hummingbirds -------------------------------------------------------------------------------------------------------

/// In the air before a flower of a tub, with the bill just in it.
fn before(tub: Vec3, flower: u8) -> Vec3 {
    let (turn, share) = (f32::from(flower) * 2.4, (f32::from(flower) + 0.5) / 9.0);
    let out = TUB.1 * 0.475 * share.sqrt() + 0.17;
    tub + Vec3::new(turn.sin() * out, TUB.0 - 0.12 - 0.018 * f32::from(flower), turn.cos() * out)
}

/// One or two at a tub of flowers.
#[derive(Clone, Debug)]
pub struct Sippers {
    pub tub: Vec3,
    /// Which flower each is at, and how much longer they stay away.
    flowers: Vec<u8>,
    away: f32,
}
impl Sippers {
    pub fn new(tub: Vec3, many: usize) -> Sippers {
        Sippers { tub, flowers: (0..many as u8).map(|i| i * 4).collect(), away: 0.0 }
    }
    pub fn arrive(&self, luck: &mut Luck) -> Vec<Bird> {
        self.flowers.iter().map(|f| Bird::new(Kind::Hummingbird, before(self.tub, *f), 0.0, luck)).collect()
    }

    pub fn step(&mut self, birds: &mut [Bird], now: &Now, throat: &mut Throat, luck: &mut Luck, told: &mut Told) {
        let (s, dt) = (now.s, now.dt);
        if now.fright.is_some() {
            self.away = luck.between(3.0, 6.0);
        }
        // At night and in heavy rain they are somewhere under a leaf.
        if Kind::Hummingbird.sleeps(s.hour) || s.wet() {
            self.away = self.away.max(1.0);
        }
        self.away -= dt;
        for (i, (b, flower)) in birds.iter_mut().zip(&mut self.flowers).enumerate() {
            if b.stun > 0.0 {
                continue;
            }
            b.wait -= dt;
            if b.wait <= 0.0 {
                *flower = luck.below(9) as u8;
                b.wait = luck.between(0.7, 2.4);
                if luck.unit() < 0.3 {
                    throat.call(b, s, luck, told);
                }
            }
            let goal = if self.away > 0.0 {
                let a = now.time * 1.9 + i as f32 * 3.0;
                self.tub + lift(ahead(a) * 3.5, 5.5 + a.cos())
            } else {
                before(self.tub, *flower)
            };
            let way = goal - b.at;
            let far = way.length();
            // Like a shot from flower to flower, and then dead still.
            let want = way.normalize_or_zero() * (far * 9.0).min(9.0);
            b.velocity += (want - b.velocity) * (14.0 * dt).min(1.0);
            b.at += b.velocity * dt;
            b.at.y = b.at.y.max(self.tub.y + 0.3);
            b.air = false;
            let speed = b.velocity.length();
            b.wings(dt);
            if speed < 2.0 {
                b.face(yaw_of(flat(self.tub - b.at)), 12.0 * dt);
                (b.pose, b.pitch, b.roll) = (Pose::Hover, 0.0, 0.0);
            }
        }
    }
}

// ---- bats ---------------------------------------------------------------------------------------------------------------

/// Bats after the moths round a lamp.
#[derive(Clone, Copy, Debug)]
pub struct Flutterers {
    pub light: Vec3,
}
impl Flutterers {
    pub fn arrive(&self, many: usize, luck: &mut Luck) -> Vec<Bird> {
        let place = |luck: &mut Luck| self.light + luck.ball() * 5.0 + Vec3::Y * 2.0;
        (0..many).map(|_| Bird { pose: Pose::Fly, ..Bird::new(Kind::Bat, place(luck), 0.0, luck) }).collect()
    }
    pub fn step(&self, birds: &mut [Bird], now: &Now, luck: &mut Luck) {
        for b in birds.iter_mut().filter(|b| b.stun <= 0.0) {
            b.wait -= now.dt;
            if b.wait <= 0.0 || b.goal.is_none() {
                // Never straight on for long.
                let mut to = self.light + luck.ball() * Vec3::new(7.5, 2.6, 7.5) + Vec3::Y * 1.2;
                if now.fright.is_some() {
                    to.y += 6.0;
                }
                (b.goal, b.wait) = (Some(to), luck.between(0.25, 0.7));
            }
            let way = b.goal.map_or(Vec3::ZERO, |g| g - b.at);
            let want = way.normalize_or_zero() * b.kind.facts().speed;
            b.velocity += (want - b.velocity).clamp_length_max(30.0 * now.dt);
            let to = b.at + b.velocity * now.dt;
            b.at = lift(now.s.solids.slide(flat(to), 0.15, to.y - 0.1, to.y + 0.15).0, to.y);
            b.wings(now.dt);
        }
    }
}

// ---- the flock at sunset ------------------------------------------------------------------------------------------------

/// So many turn in it.
pub const IN_THE_CLOUD: usize = 64;

/// Starlings before they sleep: one cloud that stretches, folds and turns, with the turn running through it from end to end.
#[derive(Clone, Debug)]
pub struct Cloud {
    middle: Vec3,
    places: Vec<Vec3>,
    /// How far it has burst apart, and how much longer that lasts.
    burst: f32,
    /// How long it has been there: they come one after the other.
    age: f32,
    /// How long it has been on its way to bed; nothing before that.
    gone: f32,
}
/// So long after the one before it the next one joins the cloud.
const ONE_BY_ONE: f32 = 0.45;

impl Cloud {
    /// `whole`: all are there already.
    pub fn new(middle: Vec3, whole: bool, luck: &mut Luck) -> Cloud {
        let age = if whole { ONE_BY_ONE * IN_THE_CLOUD as f32 } else { 0.0 };
        Cloud { middle, places: (0..IN_THE_CLOUD).map(|_| luck.ball()).collect(), burst: 0.0, age, gone: 0.0 }
    }
    /// Where the leaders were at a time: round and round, never the same way twice, and never so slowly that the whole cloud
    /// would have to swing about on the spot.
    fn path(&self, t: f32) -> Vec3 {
        let (x, z) = (34.0 * (0.26 * t).sin() + 6.0 * (0.53 * t).sin(), 26.0 * (0.26 * t).cos() + 5.0 * (0.41 * t).sin());
        self.middle + Vec3::new(x, 9.0 * (0.37 * t).sin(), z)
    }
    fn place(&self, own: Vec3, time: f32) -> Vec3 {
        // Those behind do what those before them did a moment ago: so the turn is a wave.
        let t = time - 1.1 * (1.0 + own.x);
        let (at, soon) = (self.path(t), self.path(t + 0.2));
        let way = (soon - at).normalize_or(Vec3::Z);
        let side = lift(left(flat(way)).normalize_or(Vec2::X), 0.0);
        let breath = 1.0 + 0.35 * (0.7 * t).sin();
        let wide = Vec3::new(13.0 * breath, 5.0 / breath, 7.0 + 3.0 * (0.5 * t + 1.0).sin()) * (1.0 + 1.6 * self.burst);
        let twist = 0.9 * (0.6 * t).sin();
        let up = Vec3::Y * twist.cos() + side * twist.sin();
        at + way * own.x * wide.x + up * own.y * wide.y + side * own.z * wide.z
    }
    pub fn arrive(&self, time: f32, luck: &mut Luck) -> Vec<Bird> {
        let one = |(i, p): (usize, &Vec3)| {
            let hidden = self.age < ONE_BY_ONE * i as f32;
            Bird { pose: Pose::Fly, hidden, ..Bird::new(Kind::Starling, self.place(*p, time), 0.0, luck) }
        };
        self.places.iter().enumerate().map(one).collect()
    }
    pub fn step(&mut self, birds: &mut [Bird], now: &Now, throat: &mut Throat, luck: &mut Luck, told: &mut Told) {
        if now.fright.is_some() {
            self.burst = 1.0;
        }
        self.burst = (self.burst - 0.22 * now.dt).max(0.0);
        self.age += now.dt;
        if self.gone > 0.0 || !now.s.dusk() || now.s.wet() {
            // Off to bed, all together, and nobody turns back.
            self.gone += now.dt;
            self.middle += Vec3::new(-9.0, 0.6, -7.0) * now.dt;
        }
        for (i, (b, own)) in birds.iter_mut().zip(&self.places).enumerate().filter(|(_, (b, _))| b.stun <= 0.0) {
            b.hidden = self.age < ONE_BY_ONE * i as f32;
            let to = self.place(*own, now.time);
            carry(b, to, now);
        }
        if let Some(b) = birds.iter().filter(|b| !b.hidden).min_by(|a, b| a.at.distance(now.s.eye).total_cmp(&b.at.distance(now.s.eye))) {
            throat.call(b, now.s, luck, told);
        }
    }
    pub fn over(&self) -> bool {
        // By then nobody sees them any more, wherever they went over.
        self.gone > 70.0
    }
}

// ---- travellers ---------------------------------------------------------------------------------------------------------

/// Geese in a V, from one horizon to the other.
#[derive(Clone, Copy, Debug)]
pub struct Vee {
    start: Vec3,
    way: Vec2,
    gone: f32,
}
/// So far out it comes and goes, a little farther than anybody sees it.
const HORIZON: f32 = 560.0;
/// Over the highest roof.
const ALOFT: f32 = 128.0;

impl Vee {
    pub fn new(s: &Senses, luck: &mut Luck) -> Vee {
        // South in the evening, north in the morning, more or less.
        let way = ahead(if s.hour < 12.0 { std::f32::consts::PI } else { 0.0 } + luck.between(-0.5, 0.5));
        let past = flat(s.eye) + left(way) * luck.between(-70.0, 70.0);
        Vee { start: lift(past - way * HORIZON, ALOFT + luck.between(0.0, 18.0)), way, gone: 0.0 }
    }
    fn place(&self, i: usize, time: f32) -> Vec3 {
        let rank = i.div_ceil(2) as f32;
        let side = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
        // One arm is longer, and nobody keeps the line quite.
        let wavers = 0.35 * (time * 0.8 + i as f32 * 1.3).sin();
        let at = flat(self.start) + self.way * (self.gone - 1.9 * rank) + left(self.way) * side * (1.75 * rank + wavers);
        lift(at, self.start.y + 0.3 * (time * 0.6 + rank).sin())
    }
    pub fn arrive(&self, time: f32, luck: &mut Luck) -> Vec<Bird> {
        let yaw = yaw_of(self.way);
        let many = 9 + 2 * luck.below(2);
        (0..many).map(|i| Bird { pose: Pose::Fly, ..Bird::new(Kind::Goose, self.place(i, time), yaw, luck) }).collect()
    }
    pub fn step(&mut self, birds: &mut [Bird], now: &Now, throat: &mut Throat, luck: &mut Luck, told: &mut Told) {
        self.gone += Kind::Goose.facts().speed * now.dt;
        for (i, b) in birds.iter_mut().enumerate().filter(|(_, b)| b.stun <= 0.0) {
            carry(b, self.place(i, now.time), now);
        }
        // Heard from the ground: one hears a V before one sees it.
        if throat.0 <= 0.0 && luck.unit() < 0.02 {
            let from = now.s.eye + (birds[luck.below(birds.len())].at - now.s.eye).clamp_length_max(38.0);
            told.sound("quack", from, 0.5, luck.between(0.68, 0.78));
            throat.0 = 0.8;
        }
    }
    pub fn over(&self) -> bool {
        self.gone > 2.0 * HORIZON
    }
}

/// The turns of a V are counted in days and hours, so that the same day has the same travellers: one every so many hours, in the
/// morning and in the afternoon.
pub fn travellers(day: u32, hour: f32) -> Option<u32> {
    let due = (6.5..10.5).contains(&hour) || (15.5..19.5).contains(&hour);
    due.then_some(day * 24 + hour as u32)
}
