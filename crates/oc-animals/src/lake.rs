//! The lake: two alligators that lie on the bank in the sun, and turtles. An alligator opens its mouth at who comes too near, and
//! snaps only at who stays; from a shot, a blow or a great noise it slides into the water and stays there for a while.

use crate::{
    creature::{Creature, Kind, Luck, Pose, ahead, flat, lift, off_line, toward, turn, yaw_of},
    places::{POND, WATERLINE, lake, ring},
    wants::{Din, News, Senses, Told},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{Kind as Solid, LAKE, Obb, World};

pub const GATORS: usize = 2;
pub const TURTLES: usize = 5;
/// Where the alligators lie: angles seen from the middle of the lake.
pub const BANKS: [f32; GATORS] = [1.35, -1.35];
/// The camera must be this near.
const NEAR: f32 = 150.0;
/// It warns from here, and snaps from here after so many seconds.
pub const WARNS: f32 = 7.0;
pub const SNAPS: f32 = 2.9;
const STAYS: f32 = 1.1;
pub const BITE: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lies {
    Basks,
    /// On its way into the water.
    Slides,
    /// In the water for so many seconds.
    Swims(f32),
    /// Back to its place on the bank.
    Climbs,
}

#[derive(Clone, Copy, Debug)]
pub struct Gator {
    pub body: Creature,
    pub lies: Lies,
    angle: f32,
    /// How long somebody stands too near, or swims beside it.
    close: f32,
    /// Has warned, for so many seconds more.
    warned: f32,
    /// Until it can bite again.
    slow: f32,
    call: f32,
}

#[derive(Clone, Copy, Debug)]
struct Turtle {
    body: Creature,
    angle: f32,
    /// In the water or on its way there, for so many seconds; 0 on the bank.
    away: f32,
}

#[derive(Clone, Debug)]
pub struct Lake {
    pub gators: Vec<Gator>,
    turtles: Vec<Turtle>,
    luck: Luck,
}

fn bed(solids: &World, p: Vec2) -> f32 {
    solids.ground(p, 1.0, 0.0)
}
/// Into the water from an angle, or out of it.
fn inward(angle: f32) -> Vec2 {
    (LAKE.0 - lake(angle, 1.0)).normalize_or_zero()
}

impl Lake {
    pub fn new(seed: u64) -> Lake {
        Lake { gators: Vec::new(), turtles: Vec::new(), luck: Luck(seed) }
    }

    pub fn all(&self) -> impl Iterator<Item = &Creature> {
        self.gators.iter().map(|g| &g.body).chain(self.turtles.iter().map(|t| &t.body))
    }

    pub fn plan(&mut self, s: &Senses) {
        let far = flat(s.eye).distance(LAKE.0);
        if far > NEAR + 25.0 {
            self.gators.clear();
            self.turtles.clear();
        }
        // From here one cannot make out whether they were there before.
        if far > NEAR || !self.gators.is_empty() {
            return;
        }
        let luck = &mut self.luck;
        for angle in BANKS {
            let p = lake(angle, 0.925);
            let y = bed(s.solids, p);
            // Without a lake there is nothing.
            if !(-2.0..1.0).contains(&y) {
                return;
            }
            let mut body = Creature::new(Kind::Alligator, lift(p, y), yaw_of(-inward(angle)) + 0.9, luck);
            (body.pose, body.ground) = (Pose::Lie, Some(y));
            // Never upon somebody who is already there: then it is in the water.
            let mut lies = Lies::Basks;
            if s.movers.iter().any(|m| m.gap(p) < 10.0) {
                let p = lake(angle, 0.72);
                (lies, body.at) = (Lies::Swims(20.0), lift(p, (POND - 0.24).max(bed(s.solids, p))));
                (body.pose, body.ground) = (Pose::Swim, None);
            }
            self.gators.push(Gator { body, lies, angle, close: 0.0, warned: 0.0, slow: 0.0, call: 0.0 });
        }
        for i in 0..TURTLES {
            let angle = 1.95 + 0.17 * i as f32 + if i > 2 { 1.6 } else { 0.0 };
            let p = lake(angle, 0.89);
            let mut body = Creature::new(Kind::Turtle, lift(p, bed(s.solids, p)), yaw_of(inward(angle)) + luck.between(-0.8, 0.8), luck);
            body.ground = Some(body.at.y);
            self.turtles.push(Turtle { body, angle, away: 0.0 });
        }
    }

    pub fn hear(&mut self, at: Vec3, din: Din) {
        let reach = din.reach() * if matches!(din, Din::Shot | Din::Blast) { 0.6 } else { 0.5 };
        for g in self.gators.iter_mut().filter(|g| g.body.at.distance(at) < reach) {
            flees(g);
        }
        for t in self.turtles.iter_mut().filter(|t| t.body.at.distance(at) < reach) {
            t.away = t.away.max(self.luck.between(28.0, 50.0));
        }
    }

    pub fn shot(&mut self, from: Vec3, to: Vec3, told: &mut Told) -> bool {
        let hits = |c: &Creature| off_line(c.middle(), from, to) < c.kind.girth().0;
        let mut touched = false;
        for g in self.gators.iter_mut().filter(|g| hits(&g.body)) {
            told.sound("gator", g.body.at, 0.9, 1.1);
            flees(g);
            touched = true;
        }
        for t in self.turtles.iter_mut().filter(|t| hits(&t.body)) {
            // Into the shell, and later into the water.
            t.body.pose = Pose::Hide;
            touched = true;
        }
        touched
    }

    pub fn blow(&mut self, at: Vec3, reach: f32, told: &mut Told) -> bool {
        if let Some(g) = self.gators.iter_mut().find(|g| g.body.middle().distance(at) < reach + 0.7) {
            told.sound("gator", g.body.at, 0.9, 1.1);
            flees(g);
            return true;
        }
        let turtle = self.turtles.iter_mut().find(|t| t.body.middle().distance(at) < reach);
        turtle.map(|t| t.body.pose = Pose::Hide).is_some()
    }

    /// The backs that are solid, while they lie on land.
    pub fn bulk(&self) -> impl Iterator<Item = Obb> {
        self.gators.iter().filter(|g| g.lies == Lies::Basks).map(|g| {
            let c = &g.body;
            // Over the step a person takes without noticing.
            Obb::new(c.at + Vec3::Y * 0.24, Vec3::new(0.62, 0.48, 2.4) * c.size, c.yaw, 0.0, Solid::Solid)
        })
    }

    pub fn step(&mut self, s: &Senses, told: &mut Told, dt: f32) {
        for g in &mut self.gators {
            g.body.keep();
            gator(g, s, &mut self.luck, told, dt);
        }
        for t in &mut self.turtles {
            t.body.keep();
            turtle(t, s, &mut self.luck, dt);
        }
    }
}

fn flees(g: &mut Gator) {
    if matches!(g.lies, Lies::Basks | Lies::Climbs) {
        (g.lies, g.close) = (Lies::Slides, 0.0);
    } else if let Lies::Swims(left) = g.lies {
        (g.lies, g.close) = (Lies::Swims(left.max(30.0)), 0.0);
    }
    // `close` counts the moment before it can move: another shot must not begin that anew.
    (g.warned, g.slow) = (0.0, g.slow.max(20.0));
}

fn warn(g: &mut Gator, words: &'static str, luck: &mut Luck, told: &mut Told) {
    if g.warned <= 0.0 {
        told.add(News::Tell(words));
    }
    g.warned = 12.0;
    if g.call <= 0.0 {
        g.call = luck.between(2.4, 4.0);
        told.sound("gator", g.body.at, 0.8, luck.between(0.9, 1.05));
    }
}

fn gator(g: &mut Gator, s: &Senses, luck: &mut Luck, told: &mut Told, dt: f32) {
    let here = flat(g.body.at);
    (g.call, g.slow, g.warned) = (g.call - dt, (g.slow - dt).max(0.0), (g.warned - dt).max(0.0));
    let foot = s.hero.filter(|h| h.on_foot && (h.at.y - g.body.at.y).abs() < 2.5);
    match g.lies {
        Lies::Basks => {
            g.body.velocity = Vec3::ZERO;
            // Cars and boats on the bank are too much for it.
            if s.movers.iter().any(|m| m.is_vehicle() && m.speed() > 2.0 && m.gap(here) < 6.0) {
                flees(g);
                return;
            }
            let Some(h) = foot.filter(|h| !h.swims && flat(h.at).distance(here) < WARNS) else {
                g.close = 0.0;
                g.body.pose = Pose::Lie;
                g.body.look = toward(g.body.look, 0.0, 0.6 * dt);
                return;
            };
            g.body.watch(flat(h.at));
            g.body.pose = Pose::Call;
            warn(g, "THE ALLIGATOR WARNS YOU · STEP BACK", luck, told);
            let far = flat(h.at).distance(here);
            // It turns slowly to who stands there, on the spot.
            if far < WARNS * 0.7 {
                let yaw = yaw_of(flat(h.at) - here);
                g.body.face(yaw, 0.35 * dt);
                g.body.phase += 1.5 * dt;
            }
            g.close = if far < SNAPS { g.close + dt } else { 0.0 };
            if g.close > STAYS && g.slow <= 0.0 && !h.busy {
                bite(g, h.at, 3.5, told);
            }
        }
        Lies::Slides => {
            g.body.pose = Pose::Stand;
            // Its own back was solid until now; the game needs a moment to take that away.
            g.close += dt;
            if g.close > 0.25 {
                g.body.tread(s.solids, inward(g.angle), 3.0, dt);
            }
            if ring(flat(g.body.at)) < WATERLINE - 0.05 {
                let at = lift(flat(g.body.at), POND);
                told.add(News::Splash { at, size: 1.1 });
                told.sound("splash", at, 0.7, 0.8);
                g.lies = Lies::Swims(luck.between(25.0, 45.0));
                g.close = 0.0;
            }
        }
        Lies::Swims(left) => {
            let water = (s.swell)(here).max(POND - 0.5);
            let swimmer =
                s.hero.filter(|h| h.swims && !h.busy && ring(flat(h.at)) < 1.0 && flat(h.at).distance(here) < 16.0 && g.slow <= 0.0);
            let mut speed = 0.5;
            let mut way = lake(g.angle, 0.72) - here;
            if let Some(h) = swimmer {
                warn(g, "AN ALLIGATOR SWIMS TOWARDS YOU · LEAVE THE LAKE", luck, told);
                g.close += dt;
                way = flat(h.at) - here;
                // It looks for a good while before it comes.
                speed = if g.close > 8.0 { 1.9 } else { 0.3 };
                g.body.pose = if g.close > 8.0 { Pose::Call } else { Pose::Swim };
                if g.close > 8.0 && way.length() < 1.9 {
                    bite(g, h.at, 2.0, told);
                    g.slow = 14.0;
                }
            } else {
                g.close = 0.0;
                g.body.pose = Pose::Swim;
                if g.slow > 6.0 {
                    way = lake(g.angle, 0.55) - here;
                    speed = 1.4;
                }
            }
            let go = if way.length() < 0.8 { 0.0 } else { speed };
            if go > 0.0 {
                g.body.face(yaw_of(way), 1.2 * dt);
            }
            let mut to = here + ahead(g.body.yaw) * go * dt;
            to = s.solids.slide(to, 0.4, water - 0.2, water + 0.2).0;
            if ring(to) > WATERLINE - 0.02 {
                to = here;
            }
            g.body.velocity = lift((to - here) / dt, 0.0);
            g.body.phase += (0.6 + go * 2.2) * dt;
            // Only its back and its eyes show.
            let y = (water - 0.24).max(bed(s.solids, to));
            g.body.at = lift(to, toward(g.body.at.y, y, 0.6 * dt));
            (g.body.ground, g.body.look) = (None, toward(g.body.look, 0.0, dt));
            g.lies = if left > dt || swimmer.is_some() { Lies::Swims((left - dt).max(0.0)) } else { Lies::Climbs };
            // Not back to the bank while somebody is there.
            let home = lake(g.angle, 0.925);
            if g.lies == Lies::Climbs && s.movers.iter().any(|m| m.gap(home) < 14.0) {
                g.lies = Lies::Swims(6.0);
            }
        }
        Lies::Climbs => {
            let home = lake(g.angle, 0.925);
            g.body.pose = Pose::Stand;
            let blocked = g.body.tread(s.solids, home - here, 0.8, dt);
            if s.movers.iter().any(|m| m.gap(here) < 6.0) {
                g.lies = Lies::Slides;
            } else if here.distance(home) < 0.5 || blocked && ring(here) > WATERLINE + 0.02 {
                (g.lies, g.body.pose) = (Lies::Basks, Pose::Lie);
            }
        }
    }
}

fn bite(g: &mut Gator, at: Vec3, push: f32, told: &mut Told) {
    let way = (flat(at) - flat(g.body.at)).normalize_or(ahead(g.body.yaw));
    told.add(News::Bite { by: Kind::Alligator, at: g.body.at, amount: BITE, push: lift(way * push, 0.0) });
    told.sound("gator", g.body.at, 1.0, 1.2);
    (g.close, g.slow) = (0.0, 4.0);
}

fn turtle(t: &mut Turtle, s: &Senses, luck: &mut Luck, dt: f32) {
    let c = &mut t.body;
    let here = flat(c.at);
    let near = s.movers.iter().map(|m| m.gap(here)).fold(f32::MAX, f32::min);
    if t.away <= 0.0 {
        if near < 1.4 {
            // Too late to run: into the shell.
            c.pose = Pose::Hide;
            c.velocity = Vec3::ZERO;
            return;
        }
        if near < 5.0 || c.pose == Pose::Hide {
            t.away = luck.between(28.0, 50.0);
        } else {
            let home = lake(t.angle, 0.89);
            let way = if here.distance(home) > 0.3 { home - here } else { Vec2::ZERO };
            c.pose = Pose::Stand;
            c.tread(s.solids, way, 0.18, dt);
            if way == Vec2::ZERO && luck.often(0.2, dt) {
                c.look = luck.between(-0.9, 0.9);
            }
            return;
        }
    }
    t.away -= dt;
    c.look = 0.0;
    let water = (s.swell)(here).max(POND - 0.5);
    let goal = lake(t.angle, 0.8);
    let way = if here.distance(goal) > 0.4 { goal - here } else { Vec2::ZERO };
    if ring(here) > WATERLINE - 0.012 || way != Vec2::ZERO && c.at.y > water - 0.02 {
        c.pose = Pose::Stand;
        c.tread(s.solids, way, 0.7, dt);
    } else {
        // Its shell just under the surface.
        c.pose = Pose::Swim;
        let to = here + way.normalize_or_zero() * 0.35 * dt;
        if way != Vec2::ZERO {
            c.yaw += turn(c.yaw, yaw_of(way)).clamp(-dt, dt);
        }
        c.at = lift(to, toward(c.at.y, (water - 0.14).max(bed(s.solids, to)), 0.4 * dt));
        c.velocity = Vec3::ZERO;
        c.phase += 2.0 * dt;
        c.ground = None;
    }
}
