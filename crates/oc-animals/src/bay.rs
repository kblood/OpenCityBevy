//! What swims in the bay: a pod of dolphins that rides beside a fast boat, a manta that keeps to itself, and one shark. The shark
//! first swims rounds about a diver, then comes nearer, and bites only who stays; whoever makes for the shore is let go.

use crate::{
    creature::{Creature, Kind, Luck, Pose, ahead, flat, left, lift, off_line, toward, turn, yaw_of},
    wants::{Din, Hero, News, Senses, Told},
};
use glam::{Vec2, Vec3};
use oc_city::{collide::World, outland};
use std::f32::consts::TAU;

pub const POD: usize = 4;
/// Nothing that swims comes nearer to the land than this, nor farther out.
const LOW: Vec2 = Vec2::new(666.0, -960.0);
const HIGH: Vec2 = Vec2::new(1230.0, 960.0);
/// So far off the beach of an island it is deep enough for them.
const OFF_ISLES: f32 = 14.0;
/// Their rounds are inside this.
const IN: (Vec2, Vec2) = (Vec2::new(740.0, -880.0), Vec2::new(1150.0, 880.0));
/// The camera must be this far out for them to be there.
const SHORE: f32 = 380.0;
const GRAVITY: f32 = 9.8;

/// How long the shark swims rounds before it bites, when it warns again, and how long somebody swims before it takes notice.
pub const PATIENCE: f32 = 24.0;
const SECOND: f32 = 13.0;
const NOTICES: f32 = 10.0;
pub const BITE: f32 = 18.0;

#[derive(Clone, Copy, Debug)]
struct Dolphin {
    body: Creature,
    /// Its place in the pod, to the left and ahead, and how much deeper it goes.
    own: Vec3,
    /// Until it comes up for air; below 0 it is up.
    breath: f32,
    leaps: bool,
    limp: f32,
}

#[derive(Clone, Debug)]
struct Pod {
    fins: Vec<Dolphin>,
    lead: Vec2,
    yaw: f32,
    home: Vec2,
    /// Frightened for so many seconds: deep and fast.
    shy: f32,
    leap: f32,
}

#[derive(Clone, Copy, Debug)]
struct Manta {
    body: Creature,
    home: Vec2,
    shy: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Prowls,
    /// Round the diver, for this long so far.
    Circles(f32),
    Charges(f32),
    /// Away, for so many seconds.
    Leaves(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Shark {
    pub body: Creature,
    pub mood: Mood,
    home: Vec2,
    /// How long somebody swims out here.
    scent: f32,
    limp: f32,
}

#[derive(Clone, Debug)]
pub struct Bay {
    pod: Option<Pod>,
    manta: Option<Manta>,
    pub shark: Option<Shark>,
    luck: Luck,
}

/// Where something that swims may be, nearest to `p`: inside the bay and off its islands.
fn afloat(p: Vec2) -> Vec2 {
    let p = p.clamp(LOW, HIGH);
    let near = outland::ISLES.iter().find(|i| i.inland(p) > -OFF_ISLES);
    near.map_or(p, |i| i.at_ring(p, 1.0 + OFF_ISLES / i.radii.min_element()))
}

/// One step through the water on the nose: a way to go, a speed, and the height to be at.
fn swim(c: &mut Creature, way: Vec2, speed: f32, high: f32, quick: f32, solids: &World, dt: f32) {
    let yaw = if way == Vec2::ZERO { c.yaw } else { yaw_of(way) };
    let turned = turn(c.yaw, yaw);
    c.face(yaw, quick * dt);
    c.roll = toward(c.roll, (-turned).clamp(-0.5, 0.5), 1.2 * dt);
    let go = toward(flat(c.velocity).length(), speed, 5.0 * dt);
    let rises = toward(c.velocity.y, ((high - c.at.y) * 1.3).clamp(-2.6, 2.6), 7.0 * dt);
    let to = flat(c.at) + ahead(c.yaw) * go * dt;
    let to = afloat(solids.slide(to, 0.5 * c.size, c.at.y - 0.25, c.at.y + 0.25).0);
    let y = (c.at.y + rises * dt).max(solids.ground(to, c.at.y, 0.0) + 0.6);
    c.velocity = lift(ahead(c.yaw) * go, rises);
    c.at = lift(to, y);
    c.pitch = toward(c.pitch, rises.atan2(go.max(1.2)).clamp(-0.9, 0.9), 2.4 * dt);
    c.phase += (2.0 + go * 1.1) * dt;
    c.pose = Pose::Swim;
}

/// Stunned: hangs near the surface.
fn drift(c: &mut Creature, level: f32, dt: f32) {
    c.pose = Pose::Limp;
    c.velocity *= (1.0 - 1.5 * dt).max(0.0);
    c.at += c.velocity * dt;
    c.at.y = toward(c.at.y, level - 0.35, 0.8 * dt);
    c.pitch = toward(c.pitch, 0.0, dt);
    c.roll = toward(c.roll, 0.5, 0.5 * dt);
}

/// A way round a place at a distance, to the left hand of it.
fn round(at: Vec2, home: Vec2, radius: f32) -> Vec2 {
    let out = at - home;
    let far = out.length().max(0.1);
    (left(out / far) + out / far * ((radius - far) / radius * 2.0).clamp(-2.0, 2.0)).normalize_or_zero()
}

fn off_shore(eye: Vec3) -> Vec2 {
    flat(eye).clamp(IN.0, IN.1)
}

/// A place this far from another. Under water nothing may appear before the player's eyes.
fn hiding(luck: &mut Luck, s: &Senses, near: Vec2, distance: f32) -> Option<Vec2> {
    let start = luck.between(-3.1, 3.1);
    let mut ways = (0..6).map(|i| (near + ahead(start + i as f32 * TAU / 6.0) * distance).clamp(IN.0, IN.1));
    ways.find(|p| s.hidden(lift(*p, s.eye.y), 40.0))
}

impl Bay {
    pub fn new(seed: u64) -> Bay {
        Bay { pod: None, manta: None, shark: None, luck: Luck(seed) }
    }

    pub fn all(&self) -> impl Iterator<Item = &Creature> {
        let pod = self.pod.iter().flat_map(|p| &p.fins).map(|f| &f.body);
        pod.chain(self.manta.iter().map(|m| &m.body)).chain(self.shark.iter().map(|s| &s.body))
    }

    pub fn plan(&mut self, s: &Senses, fresh: bool) {
        let near = off_shore(s.eye);
        let here = s.eye.x > SHORE && flat(s.eye).distance(near) < 380.0;
        // They follow the player's part of the bay slowly, and are set down anew when it is far away.
        let far = |home: Vec2| home.distance(near) > 260.0;
        self.pod.take_if(|p| !here || far(p.lead));
        self.manta.take_if(|m| !here || far(m.home));
        self.shark.take_if(|k| s.eye.x < 610.0 || far(k.home) || fresh);
        if !here {
            return;
        }
        let luck = &mut self.luck;
        if self.pod.is_none()
            && let Some(home) = hiding(luck, s, near, 70.0)
        {
            let n = POD - luck.below(2);
            let yaw = luck.between(-3.1, 3.1);
            let lead = home + left(ahead(yaw)) * 45.0;
            let fins = (0..n).map(|i| {
                let side = [0.0, 1.0, -1.0, 0.3][i] * luck.between(2.2, 3.4);
                let own = Vec3::new(side, luck.unit(), -2.4 * i as f32);
                let mut body = Creature::new(Kind::Dolphin, lift(lead + ahead(yaw) * own.z, -4.5), yaw, luck);
                body.pose = Pose::Swim;
                Dolphin { body, own, breath: 2.0 + 1.3 * i as f32, leaps: false, limp: 0.0 }
            });
            self.pod = Some(Pod { fins: fins.collect(), lead, yaw, home, shy: 0.0, leap: 8.0 });
        }
        if self.manta.is_none()
            && let Some(home) = hiding(luck, s, near, 48.0)
        {
            let mut body = Creature::new(Kind::Manta, lift(home + Vec2::X * 16.0, -6.0), 0.0, luck);
            body.pose = Pose::Swim;
            self.manta = Some(Manta { body, home, shy: 0.0 });
        }
        if self.shark.is_none() && s.eye.x > 640.0 {
            let way = ahead(luck.between(-3.1, 3.1));
            let home = (near + way * 62.0).clamp(IN.0, IN.1);
            if s.hidden(lift(home, s.eye.y), 40.0) {
                let mut body = Creature::new(Kind::Shark, lift(home + Vec2::X * 20.0, -7.0), 0.0, luck);
                body.pose = Pose::Swim;
                self.shark = Some(Shark { body, mood: Mood::Prowls, home, scent: 0.0, limp: 0.0 });
            }
        }
        for home in
            [self.pod.as_mut().map(|p| &mut p.home), self.manta.as_mut().map(|m| &mut m.home), self.shark.as_mut().map(|k| &mut k.home)]
        {
            if let Some(home) = home.filter(|h| h.distance(near) > 70.0) {
                *home += (near - *home).normalize_or_zero() * 3.0;
            }
        }
    }

    pub fn hear(&mut self, at: Vec3, din: Din, told: &mut Told) {
        // What is only loud on land means nothing here.
        if !matches!(din, Din::Shot | Din::Blast) || at.x < 600.0 {
            return;
        }
        let reach = din.reach() * 0.7;
        let frightened = |c: &Creature| c.at.distance(at) < reach;
        if let Some(p) = self.pod.as_mut().filter(|p| p.fins.iter().any(|f| frightened(&f.body))) {
            p.shy = 25.0;
        }
        if let Some(m) = self.manta.as_mut().filter(|m| frightened(&m.body)) {
            m.shy = 25.0;
        }
        if let Some(k) = self.shark.as_mut().filter(|k| k.body.at.distance(at) < if din == Din::Blast { 60.0 } else { 14.0 }) {
            repel(k, told);
        }
    }

    pub fn shot(&mut self, from: Vec3, to: Vec3, told: &mut Told) -> bool {
        let hits = |c: &Creature| off_line(c.at, from, to) < c.kind.girth().0;
        let mut touched = false;
        if let Some(p) = &mut self.pod {
            for f in p.fins.iter_mut().filter(|f| hits(&f.body)) {
                (f.limp, f.leaps) = (self.luck.between(9.0, 14.0), false);
                touched = true;
            }
            if touched {
                p.shy = 40.0;
            }
        }
        if let Some(m) = self.manta.as_mut().filter(|m| hits(&m.body)) {
            m.shy = 60.0;
            touched = true;
        }
        if let Some(k) = self.shark.as_mut().filter(|k| hits(&k.body)) {
            repel(k, told);
            touched = true;
        }
        touched
    }

    /// A fist or a knife under water. A shark that is struck turns away.
    pub fn blow(&mut self, at: Vec3, reach: f32, told: &mut Told) -> bool {
        let Some(k) = self.shark.as_mut().filter(|k| k.body.at.distance(at) < reach + 1.4) else { return false };
        repel(k, told);
        true
    }

    pub fn step(&mut self, s: &Senses, told: &mut Told, dt: f32) {
        if let Some(p) = &mut self.pod {
            pod(p, s, &mut self.luck, told, dt);
        }
        if let Some(m) = &mut self.manta {
            m.body.keep();
            let at = flat(m.body.at);
            m.shy = (m.shy - dt).max(0.0);
            let mut way = round(at, m.home, 16.0);
            let mut speed = 1.7;
            if let Some(h) = s.hero.filter(|h| h.swims && h.at.distance(m.body.at) < 3.0 || m.shy > 0.0) {
                (way, speed) = ((at - flat(h.at)).normalize_or(way), if m.shy > 0.0 { 5.0 } else { 2.4 });
            }
            let high = (s.swell)(at) - 4.0 - 0.8 * (m.body.phase * 0.07).sin();
            swim(&mut m.body, way, speed, high, 0.9, s.solids, dt);
        }
        if let Some(k) = &mut self.shark {
            shark(k, s, told, dt);
        }
    }
}

fn pod(p: &mut Pod, s: &Senses, luck: &mut Luck, told: &mut Told, dt: f32) {
    p.shy = (p.shy - dt).max(0.0);
    // The player's boat under way is what they like best.
    let boat = s.movers.iter().find(|m| m.player && m.is_vehicle() && m.speed() > 5.0 && m.at.x > LOW.x + 6.0);
    let boat = boat.filter(|b| p.shy <= 0.0 && flat(b.at).distance(p.lead) < 130.0);
    let speed = if let Some(b) = boat {
        let side = left(ahead(b.yaw));
        // On the side where they already are.
        let side = side * (p.lead - flat(b.at)).dot(side).signum();
        let goal = flat(b.at) + side * (b.half.x + 5.0) + ahead(b.yaw) * 4.0;
        let far = goal - p.lead;
        let speed = (b.speed() + far.dot(ahead(b.yaw)).clamp(-3.0, 6.0)).clamp(3.0, 14.0);
        p.yaw += turn(p.yaw, yaw_of(flat(b.velocity) + far * 0.5)).clamp(-1.6 * dt, 1.6 * dt);
        speed
    } else {
        p.yaw += turn(p.yaw, yaw_of(round(p.lead, p.home, 45.0))).clamp(-0.7 * dt, 0.7 * dt);
        if p.shy > 0.0 { 8.0 } else { 3.6 }
    };
    p.lead = afloat((p.lead + ahead(p.yaw) * speed * dt).max(LOW + 14.0));
    p.leap -= dt;
    let who = if p.leap < 0.0 && p.shy <= 0.0 {
        p.leap = if boat.is_some() { luck.between(3.5, 8.0) } else { luck.between(9.0, 24.0) };
        luck.below(p.fins.len())
    } else {
        usize::MAX
    };
    for (i, f) in p.fins.iter_mut().enumerate() {
        f.body.keep();
        let c = &mut f.body;
        let at = flat(c.at);
        let level = (s.swell)(at).max(-4.0);
        if f.limp > 0.0 {
            f.limp -= dt;
            drift(c, level, dt);
            continue;
        }
        if f.leaps {
            // Through the air in a bow, and in again nose first.
            c.velocity.y -= GRAVITY * dt;
            c.at += c.velocity * dt;
            c.at = lift(afloat(flat(c.at)), c.at.y);
            c.pitch = c.velocity.y.atan2(flat(c.velocity).length().max(2.0));
            c.phase += 5.0 * dt;
            if c.velocity.y < 0.0 && c.at.y < level {
                f.leaps = false;
                f.breath = luck.between(5.0, 9.0);
                told.add(News::Splash { at: lift(at, level), size: 1.2 });
                told.sound("splash", lift(at, level), 0.6, 0.9);
            }
            continue;
        }
        let far = p.lead + left(ahead(p.yaw)) * f.own.x + ahead(p.yaw) * f.own.z - at;
        let mut way = ahead(p.yaw) + far * 0.25;
        // Not into a swimmer, nor under a keel.
        if let Some(h) = s.hero.filter(|h| h.swims && h.at.distance(c.at) < 3.6) {
            way += (at - flat(h.at)).normalize_or(Vec2::X) * 3.0;
        }
        if let Some(m) = s.movers.iter().find(|m| m.is_vehicle() && m.gap(at) < 1.6) {
            way += (at - flat(m.at)).normalize_or(Vec2::X) * 3.0;
        }
        f.breath -= dt * if boat.is_some() { 1.8 } else { 1.0 };
        let up = f.breath < 0.0 && p.shy <= 0.0;
        if f.breath < -1.7 {
            f.breath = luck.between(5.0, 10.0);
        }
        let high = level
            - if p.shy > 0.0 {
                5.0
            } else if up {
                -0.1
            } else {
                1.5 + 1.6 * f.own.y
            };
        let was = c.at.y;
        let own = (speed + far.dot(ahead(p.yaw)) * 0.8).clamp(1.5, 15.0);
        swim(c, way, own, high, 2.2, s.solids, dt);
        if up && was < level - 0.3 && c.at.y >= level - 0.3 {
            told.sound("blow", c.at, 0.5, luck.between(0.9, 1.15));
        }
        if i == who {
            // Up from a little below, fast.
            f.leaps = true;
            c.at.y = c.at.y.max(level - 1.2);
            c.velocity = lift(ahead(c.yaw) * own.max(4.5), 7.2);
            told.add(News::Splash { at: lift(at, level), size: 0.8 });
        }
    }
}

fn repel(k: &mut Shark, told: &mut Told) {
    if matches!(k.mood, Mood::Circles(_) | Mood::Charges(_)) {
        told.add(News::Tell("THE SHARK TURNS AWAY"));
    }
    k.mood = Mood::Leaves(90.0);
    (k.scent, k.limp) = (0.0, 0.0);
}

/// Whether the player makes for the land, or for a boat.
fn leaves(h: &Hero, s: &Senses) -> bool {
    let way = flat(h.velocity);
    let boat = |m: &crate::wants::Mover| {
        m.is_vehicle() && m.gap(flat(h.at)) < 30.0 && way.dot((flat(m.at) - flat(h.at)).normalize_or_zero()) > 0.6
    };
    let isle = outland::shores(flat(h.at), 80.0).any(|q| way.dot((q - flat(h.at)).normalize_or_zero()) > 0.6);
    way.x < -0.5 || isle || s.movers.iter().any(boat)
}

/// Metres under the surface that a shark hunts in.
const LIT: f32 = 14.0;

fn shark(k: &mut Shark, s: &Senses, told: &mut Told, dt: f32) {
    let c = &mut k.body;
    c.keep();
    let at = flat(c.at);
    let level = (s.swell)(at).max(-4.0);
    // It hunts near the light: a diver who is deep down, in the wrecks there too, is left alone.
    let lit = |h: &Hero| h.at.y > level - LIT;
    // Only who swims over deep water, away from the piers, is of any interest.
    let deep = |h: &Hero| h.swims && !h.busy && h.at.x > 672.0 && (s.swell)(flat(h.at)) - s.solids.ground(flat(h.at), h.at.y, 0.0) > 3.0;
    let prey = s.hero.filter(deep).filter(lit).filter(|h| flat(h.at).distance(at) < 110.0);
    k.scent = if prey.is_some() { k.scent + dt } else { 0.0 };
    let cruise = level - 4.5;
    let Some(h) = prey else {
        if !matches!(k.mood, Mood::Leaves(_)) {
            k.mood = Mood::Prowls;
        }
        k.mood = match k.mood {
            Mood::Leaves(left) if left > dt => Mood::Leaves(left - dt),
            _ => Mood::Prowls,
        };
        swim(c, round(at, k.home, 20.0), 2.2, cruise, 0.9, s.solids, dt);
        return;
    };
    let to = flat(h.at) - at;
    // At the surface its fin shows; a diver sees all of it.
    let beside = if h.at.y > level - 2.0 { level - 0.72 } else { h.at.y + 0.3 };
    match k.mood {
        Mood::Prowls => {
            swim(c, round(at, k.home, 20.0), 2.2, cruise, 0.9, s.solids, dt);
            if k.scent > NOTICES {
                k.mood = Mood::Circles(0.0);
                told.add(News::Tell("A SHARK CIRCLES YOU · MAKE FOR THE SHORE, A BOAT OR THE DEEP"));
            }
        }
        Mood::Circles(t) => {
            // Whoever leaves gets the time to do so.
            let next = t + dt * if leaves(&h, s) { 0.1 } else { 1.0 };
            let radius = 13.0 - 7.0 * (next / PATIENCE).min(1.0);
            let speed = if to.length() > radius + 8.0 { 7.0 } else { 3.4 + flat(h.velocity).length() * 0.6 };
            swim(c, round(at, flat(h.at), radius), speed, beside, 1.8, s.solids, dt);
            if t < SECOND && next >= SECOND {
                told.add(News::Tell("THE SHARK COMES CLOSER · LEAVE THE WATER NOW"));
            }
            // It must have been seen before it bites.
            let near = to.length() < 16.0;
            k.mood = if next > PATIENCE && near { Mood::Charges(0.0) } else { Mood::Circles(if near { next } else { next.min(PATIENCE) }) };
        }
        Mood::Charges(t) => {
            swim(c, to, 8.0, beside, 3.2, s.solids, dt);
            c.pose = Pose::Call;
            k.mood = if t > 5.0 { Mood::Leaves(20.0) } else { Mood::Charges(t + dt) };
            if (h.at - c.at).length() < 2.0 {
                let push = lift(to.normalize_or_zero() * 2.5, 0.0);
                told.add(News::Bite { by: Kind::Shark, at: c.at, amount: BITE, push });
                told.add(News::Splash { at: lift(flat(h.at), level), size: 1.0 });
                told.sound("splash", h.at, 0.9, 0.7);
                k.mood = Mood::Leaves(35.0);
                k.scent = 0.0;
            }
        }
        Mood::Leaves(left) => {
            let away = if to.length() < 45.0 { -to } else { round(at, flat(h.at), 60.0) };
            swim(c, away, 5.0, level - 6.0, 2.0, s.solids, dt);
            k.mood = if left > dt { Mood::Leaves(left - dt) } else { Mood::Prowls };
            k.scent = 0.0;
        }
    }
}
