//! The lake: turtles on its bank. Its alligators live in `oc-gators`, with all the others.

use crate::{
    creature::{Creature, Kind, Luck, Pose, flat, lift, off_line, toward, turn, yaw_of},
    places::{POND, WATERLINE, lake, ring},
    wants::{Din, Senses},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{LAKE, World};

pub const TURTLES: usize = 5;
/// The camera must be this near.
const NEAR: f32 = 150.0;

#[derive(Clone, Copy, Debug)]
struct Turtle {
    body: Creature,
    angle: f32,
    /// In the water or on its way there, for so many seconds; 0 on the bank.
    away: f32,
}

#[derive(Clone, Debug)]
pub struct Lake {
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
        Lake { turtles: Vec::new(), luck: Luck(seed) }
    }

    pub fn all(&self) -> impl Iterator<Item = &Creature> {
        self.turtles.iter().map(|t| &t.body)
    }

    pub fn plan(&mut self, s: &Senses) {
        let far = flat(s.eye).distance(LAKE.0);
        if far > NEAR + 25.0 {
            self.turtles.clear();
        }
        // From here one cannot make out whether they were there before.
        if far > NEAR || !self.turtles.is_empty() {
            return;
        }
        let luck = &mut self.luck;
        for i in 0..TURTLES {
            let angle = 1.95 + 0.17 * i as f32 + if i > 2 { 1.6 } else { 0.0 };
            let p = lake(angle, 0.89);
            let y = bed(s.solids, p);
            // Without a lake there is nothing.
            if !(-2.0..1.0).contains(&y) {
                return;
            }
            let mut body = Creature::new(Kind::Turtle, lift(p, y), yaw_of(inward(angle)) + luck.between(-0.8, 0.8), luck);
            body.ground = Some(body.at.y);
            self.turtles.push(Turtle { body, angle, away: 0.0 });
        }
    }

    pub fn hear(&mut self, at: Vec3, din: Din) {
        let reach = din.reach() * if matches!(din, Din::Shot | Din::Blast) { 0.6 } else { 0.5 };
        for t in self.turtles.iter_mut().filter(|t| t.body.at.distance(at) < reach) {
            t.away = t.away.max(self.luck.between(28.0, 50.0));
        }
    }

    pub fn shot(&mut self, from: Vec3, to: Vec3) -> bool {
        let hits = |c: &Creature| off_line(c.middle(), from, to) < c.kind.girth().0;
        let mut touched = false;
        for t in self.turtles.iter_mut().filter(|t| hits(&t.body)) {
            // Into the shell, and later into the water.
            t.body.pose = Pose::Hide;
            touched = true;
        }
        touched
    }

    pub fn blow(&mut self, at: Vec3, reach: f32) -> bool {
        let turtle = self.turtles.iter_mut().find(|t| t.body.middle().distance(at) < reach);
        turtle.map(|t| t.body.pose = Pose::Hide).is_some()
    }

    pub fn step(&mut self, s: &Senses, dt: f32) {
        for t in &mut self.turtles {
            t.body.keep();
            turtle(t, s, &mut self.luck, dt);
        }
    }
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
