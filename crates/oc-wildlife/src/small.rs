//! The small animals of the city. Each one of them lives on something: a trunk, a garden wall, a bin, an alley, a lit house wall.

use crate::{
    creature::{Creature, Kind, Luck, Pose, ahead, flat, free, lift, luck_of, off_line, toward, turn, way_out, yaw_of},
    places::{Line, Places, Tree},
    wants::{Din, Mover, News, Senses, Told, between},
};
use glam::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// They come within the first distance, and go beyond the second.
const NEAR: f32 = 55.0;
const GONE: f32 = 85.0;
const STUNNED: f32 = 7.0;
/// So far away that nobody minds.
const NOWHERE: Vec2 = Vec2::splat(1e6);
/// A car that passes farther to the side than this frightens nobody, and a passer-by has to come this much nearer than the player.
const PASSES: f32 = 1.2;
const USED: f32 = 0.45;
/// How fast one climbs.
const CLIMB: f32 = 1.5;
/// Garden walls are few in this city: this share of the trees has a trunk on which an iguana likes to lie in the sun.
const SUNNY: f32 = 0.15;
/// So high up it lies there, and so long until it moves a little.
const BASK: (f32, f32) = (0.8, 1.5);
const DOZE: (f32, f32) = (15.0, 40.0);

/// How many of a kind there are at most, and how close one is seen to come at all.
const CAPS: [(Kind, usize); 7] =
    [(Kind::Squirrel, 4), (Kind::Raccoon, 2), (Kind::Rat, 4), (Kind::Iguana, 3), (Kind::Gecko, 4), (Kind::Opossum, 1), (Kind::Frog, 5)];

/// Steps between two looks at who comes: a tenth of a second.
const REACTS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Doing {
    Idle,
    Go(Vec2),
    /// To a trunk, and up it.
    ToTree(Tree),
    /// On the trunk: the angle, the height, and the height it wants.
    Climb {
        tree: Tree,
        angle: f32,
        high: f32,
        to: f32,
    },
    /// Along a line: how far it is, and the share where it goes to.
    Run {
        line: Line,
        t: f32,
        to: f32,
    },
    /// On a house wall, with the yaw that looks at the wall, and where it goes to.
    Wall {
        yaw: f32,
        to: Vec3,
    },
    /// From one place to another through the air; the share that is done and how long it takes.
    Leap {
        from: Vec3,
        to: Vec3,
        t: f32,
        long: f32,
    },
    /// An opossum acts.
    Dead,
    Stunned,
    Flee,
}

#[derive(Clone, Copy, Debug)]
pub struct Small {
    pub body: Creature,
    pub doing: Doing,
    left: f32,
    /// Where it belongs.
    home: Vec2,
    /// What it is afraid of now is here.
    fear: Vec2,
    /// It is where nobody sees it any more.
    gone: bool,
    luck: Luck,
}

#[derive(Clone, Debug)]
pub struct Smalls {
    pub list: Vec<Small>,
    luck: Luck,
    told: u32,
    tick: usize,
}

fn about(kind: Kind, s: &Senses) -> bool {
    match kind {
        Kind::Squirrel => between(s.hour, 6.0, 19.5) && s.rain < 0.4,
        Kind::Raccoon => between(s.hour, 20.0, 5.0) && s.rain < 0.6,
        Kind::Rat => between(s.hour, 20.5, 5.5),
        Kind::Iguana => between(s.hour, 9.0, 18.5) && s.rain < 0.2 || s.cold(),
        Kind::Gecko => between(s.hour, 19.5, 5.5) && !s.cold(),
        Kind::Opossum => between(s.hour, 21.0, 5.0) && s.rain < 0.5,
        Kind::Frog => s.wet > 0.35 || s.night(),
        _ => false,
    }
}

/// How near somebody comes until it goes, and how fast it runs.
fn shy(kind: Kind) -> (f32, f32) {
    match kind {
        Kind::Squirrel => (3.2, 4.8),
        Kind::Raccoon => (3.6, 4.6),
        Kind::Rat => (4.2, 3.6),
        Kind::Iguana => (3.0, 4.2),
        Kind::Gecko => (1.9, 1.6),
        Kind::Opossum => (2.6, 0.9),
        _ => (1.8, 1.2),
    }
}

/// Whether somebody is worth a look: on a trunk only the player is, and nobody minds a car that stands or passes by.
fn minds(doing: &Doing, here: Vec2, m: &Mover) -> bool {
    m.player || !matches!(doing, Doing::Climb { .. }) && (!m.is_vehicle() || m.speed() > 0.5 && m.misses(here) < PASSES)
}

impl Small {
    pub fn new(kind: Kind, at: Vec3, doing: Doing, luck: &mut Luck) -> Small {
        let yaw = luck.between(-PI, PI);
        let own = Luck(u64::from(luck.roll()) << 20 | u64::from(luck.roll()));
        let mut body = Creature::new(kind, at, yaw, luck);
        if let Doing::Wall { yaw, .. } = doing {
            // A quarter turn: the back away from the wall.
            (body.yaw, body.pitch, body.spin, body.ground) = (yaw, FRAC_PI_2, luck.between(-PI, PI), None);
        }
        body.keep();
        Small { body, doing, left: luck.between(0.5, 4.0), home: flat(at), fear: NOWHERE, gone: false, luck: own }
    }
    fn start(&mut self, doing: Doing, seconds: f32) {
        (self.doing, self.left) = (doing, seconds);
    }
    fn fall(&mut self, push: Vec3, told: &mut Told) {
        self.body.velocity = push.clamp_length_max(6.0);
        self.start(Doing::Stunned, STUNNED);
        told.add(News::Dust { at: self.body.at, size: 0.3 });
        told.sound("yelp", self.body.at, 0.35, 1.7);
    }
    pub fn down(&self) -> bool {
        self.doing == Doing::Stunned
    }
    fn high_up(&self) -> bool {
        matches!(self.doing, Doing::Climb { .. } | Doing::Wall { .. })
    }

    /// Away from somebody: up a tree if it can and there is one, else simply away.
    pub fn bolt(&mut self, from: Vec2, s: &Senses, places: &Places) {
        self.fear = from;
        let here = self.body.here();
        if matches!(self.body.kind, Kind::Squirrel | Kind::Raccoon | Kind::Iguana) {
            // A tree beyond somebody is no help.
            let trees = places.trees.around(here, 24.0).filter(|(p, _)| p.distance(here) < p.distance(from) + 1.0);
            let nearest = trees.min_by(|a, b| a.0.distance_squared(here).total_cmp(&b.0.distance_squared(here)));
            if let Some((_, tree)) = nearest {
                return self.start(Doing::ToTree(tree), 9.0);
            }
        }
        self.body.yaw = yaw_of(way_out(s.solids, self.body.at, from));
        let seconds = self.luck.between(2.5, 4.0);
        self.start(Doing::Flee, seconds);
    }

    /// Holds on to a trunk and goes up or down it, always on the side away from what it fears.
    fn climb(&mut self, dt: f32) {
        let Doing::Climb { tree, angle, high, to } = &mut self.doing else { return };
        let d = *to - *high;
        let speed = if d > 0.0 { CLIMB * 1.5 } else { CLIMB };
        let goes = d.clamp(-speed * dt, speed * dt);
        *high += goes;
        let far = yaw_of(flat(tree.foot) - self.fear);
        let round = turn(*angle, far).clamp(-2.6 * dt, 2.6 * dt);
        if self.left > 0.0 && flat(tree.foot).distance(self.fear) < 40.0 {
            *angle += round;
        }
        let b = &mut self.body;
        b.at = tree.bark(*angle, *high);
        b.yaw = turn(0.0, *angle + PI);
        b.pitch = FRAC_PI_2;
        let head = if d < -0.02 { PI } else { 0.0 };
        if d.abs() > 0.02 {
            b.spin += turn(b.spin, head).clamp(-9.0 * dt, 9.0 * dt);
        }
        b.velocity = Vec3::Y * (goes / dt);
        b.phase += goes.abs() / 0.3 * TAU;
        b.ground = None;
        b.pose = if d.abs() > 0.02 { Pose::Stand } else { Pose::Alert };
    }

    fn leap(&mut self, to: Vec3, high: f32) {
        let from = self.body.at;
        let long = (from.distance(to) / 2.6).max(0.28) + high * 0.2;
        self.body.yaw = yaw_of(flat(to - from).normalize_or(ahead(self.body.yaw)));
        self.start(Doing::Leap { from, to, t: 0.0, long }, long);
    }

    fn step(&mut self, s: &Senses, places: &Places, told: &mut Told, dt: f32) {
        self.left -= dt;
        let over = self.left <= 0.0;
        let kind = self.body.kind;
        let (_, run) = shy(kind);
        let here = self.body.here();
        match self.doing {
            Doing::Idle => {
                self.body.stay(s.solids, dt);
                self.body.look_ahead(dt);
                if over {
                    self.next(s, places, told);
                }
            }
            Doing::Go(to) => {
                self.body.pose = if kind == Kind::Opossum { Pose::Low } else { Pose::Stand };
                let speed = if kind == Kind::Squirrel { 1.9 } else { 0.7 };
                let blocked = self.body.tread(s.solids, (to - here).normalize_or_zero(), speed, dt);
                if here.distance(to) < 0.25 || blocked || over {
                    self.settle();
                }
            }
            Doing::ToTree(tree) => {
                self.body.pose = Pose::Stand;
                let to = flat(tree.foot) - here;
                let calm = self.fear.distance(here) > 14.0;
                self.body.tread(s.solids, to.normalize_or_zero(), if calm { 1.9 } else { run }, dt);
                // Its box may be a little wider than the trunk.
                if to.length() < tree.radius + 0.42 {
                    let up = if calm { self.luck.between(0.7, 1.7).min(tree.crown) } else { tree.crown };
                    let angle = yaw_of(-to);
                    let high = (self.body.at.y - tree.foot.y).max(0.05);
                    self.start(Doing::Climb { tree, angle, high, to: up }, if calm { 7.0 } else { 16.0 });
                    self.body.spin = 0.0;
                } else if over {
                    self.start(Doing::Flee, 2.0);
                }
            }
            Doing::Climb { tree, angle, high, to } => {
                self.climb(dt);
                let still = (high - to).abs() < 0.03;
                let hidden = still && to >= tree.crown;
                if hidden && kind != Kind::Squirrel {
                    self.gone = self.gone || s.far(self.body.at) > 25.0;
                }
                if kind == Kind::Iguana && s.cold() {
                    return;
                }
                if still && to > 0.1 && to < tree.crown && self.luck.often(0.25, dt) && kind == Kind::Squirrel {
                    told.sound("chitter", self.body.at, 0.35, 1.5);
                }
                if over && still {
                    if kind == Kind::Iguana {
                        // It stays on its trunk, a little higher or lower.
                        let to = self.luck.between(BASK.0, BASK.1).min(tree.crown);
                        self.doing = Doing::Climb { tree, angle, high, to };
                        self.left = self.luck.between(DOZE.0, DOZE.1);
                    } else if to > 0.1 {
                        self.doing = Doing::Climb { tree, angle, high, to: 0.06 };
                        self.left = 6.0;
                    } else {
                        // Down again, a step away from the trunk.
                        let out = flat(tree.foot) + ahead(angle) * (tree.radius + 0.5);
                        (self.body.pitch, self.body.spin) = (0.0, 0.0);
                        self.body.at = lift(out, s.solids.ground(out, self.body.at.y + 0.3, 0.0));
                        self.body.yaw = angle;
                        self.settle();
                    }
                }
            }
            Doing::Run { line, t, to } => {
                let long = line.long().max(0.1);
                let rat = kind == Kind::Rat;
                let speed = if self.fear.distance(here) < 7.0 { run } else { run * 0.62 };
                // Rats go in bursts, and stop to smell something.
                let halt = rat && speed < run && (self.body.phase * 0.02 + self.body.size * 90.0).sin() > 0.8;
                let new = toward(t, to, speed * dt / long);
                let b = &mut self.body;
                if halt && !over {
                    b.velocity = Vec3::ZERO;
                    b.pose = Pose::Low;
                    b.phase += 40.0 * dt;
                    return;
                }
                b.at = line.at(new);
                b.velocity = (line.at(new) - line.at(t)) / dt;
                b.phase += b.velocity.length() * dt / 0.22 * TAU / (1.0 + 0.3 * speed);
                if (to - t).abs() > 1e-4 {
                    b.face(yaw_of(flat(line.b - line.a) * (to - t)), 14.0 * dt);
                    b.pose = Pose::Stand;
                }
                b.ground = Some(b.at.y);
                self.doing = Doing::Run { line, t: new, to };
                if (to - new).abs() < 1e-3 {
                    let came = (to - t).abs() > 1e-4;
                    if rat {
                        // Into some hole.
                        self.gone = true;
                    } else if kind != Kind::Iguana || came && self.fear.distance(self.body.here()) < 5.0 {
                        self.drop_from(&line, s, places);
                    } else if came || over {
                        let seconds = self.luck.between(3.0, 9.0);
                        self.start(Doing::Run { line, t: new, to: new }, seconds);
                        self.body.pose = if self.luck.unit() < 0.5 { Pose::Alert } else { Pose::Stand };
                    }
                }
            }
            Doing::Wall { yaw, to } => {
                let b = &mut self.body;
                let way = to - b.at;
                let d = way.length();
                if d > 0.01 {
                    let speed = if self.fear.distance(flat(b.at)) < 2.5 { run } else { 0.8 };
                    let goes = d.min(speed * dt);
                    // On the wall "up" is ahead, and what is to the left of somebody who looks at the wall is to its left.
                    let side = flat(way).dot(crate::creature::left(ahead(yaw)));
                    b.spin += turn(b.spin, side.atan2(way.y)).clamp(-16.0 * dt, 16.0 * dt);
                    b.at += way / d * goes;
                    b.velocity = way / d * speed;
                    b.phase += goes / 0.08 * TAU * 0.5;
                } else {
                    b.velocity = Vec3::ZERO;
                }
                if over {
                    let near = self.fear.distance(flat(b.at)) < 2.5;
                    if near && d < 0.02 {
                        self.gone = true;
                    }
                    let left = lift(crate::creature::left(ahead(yaw)), 0.0);
                    let far = left * self.luck.between(-0.3, 0.3) + Vec3::Y * self.luck.between(-0.3, 0.3);
                    let to = b.at + far;
                    // It stays by its lamp.
                    let home = flat(to).distance(self.home) < 0.55 && (1.6..3.6).contains(&to.y);
                    let rest = b.at;
                    let seconds = self.luck.between(0.8, 5.0);
                    self.start(Doing::Wall { yaw, to: if home { to } else { rest } }, seconds);
                }
            }
            Doing::Leap { from, to, t, long } => {
                let t = (t + dt / long).min(1.0);
                let b = &mut self.body;
                let high = 0.18 + 0.1 * from.distance(to) + 0.25 * (to.y - from.y).abs();
                let at = from.lerp(to, t) + Vec3::Y * high * 4.0 * t * (1.0 - t);
                b.velocity = (at - b.at) / dt;
                b.at = at;
                b.pose = Pose::Stand;
                b.ground = Some(from.y.min(to.y));
                self.doing = Doing::Leap { from, to, t, long };
                if t >= 1.0 {
                    b.velocity = Vec3::ZERO;
                    self.settle();
                }
            }
            Doing::Dead => {
                self.body.slump(s.solids, dt);
                if over {
                    self.body.pose = Pose::Stand;
                    self.start(Doing::Flee, 3.0);
                }
            }
            Doing::Stunned => {
                self.body.slump(s.solids, dt);
                // The cold does not pass in a few seconds.
                if over && !(kind == Kind::Iguana && s.cold()) {
                    let from = self.fear;
                    self.bolt(from, s, places);
                }
            }
            Doing::Flee => {
                self.body.pose = Pose::Stand;
                if kind == Kind::Frog {
                    return self.hop(s);
                }
                if self.body.tread(s.solids, ahead(self.body.yaw), run, dt) {
                    self.body.yaw = yaw_of(way_out(s.solids, self.body.at, self.fear));
                }
                if over {
                    self.settle();
                }
            }
        }
    }

    /// On its feet, and in no hurry.
    fn settle(&mut self) {
        let roll = self.luck.unit();
        self.body.pose = match self.body.kind {
            Kind::Squirrel if roll < 0.6 => Pose::Sit,
            Kind::Raccoon if roll < 0.3 => Pose::Sit,
            Kind::Frog if roll < 0.35 => Pose::Alert,
            Kind::Frog | Kind::Iguana => Pose::Stand,
            _ => Pose::Low,
        };
        let seconds = self.luck.between(1.2, 5.0);
        self.start(Doing::Idle, seconds);
    }

    /// Down from a garden wall, and off to a tree.
    fn drop_from(&mut self, line: &Line, s: &Senses, places: &Places) {
        let side = crate::creature::left(flat(line.b - line.a).normalize_or(Vec2::Y));
        let here = self.body.here();
        let sides = [side, -side].map(|w| here + w * 0.75);
        let away = if sides[0].distance(self.fear) > sides[1].distance(self.fear) { sides } else { [sides[1], sides[0]] };
        let low = |p: &Vec2| free(s.solids, *p, s.solids.ground(*p, 0.8, 0.0), 0.12);
        match away.iter().find(|p| low(p)) {
            Some(p) => self.leap(lift(*p, s.solids.ground(*p, 0.8, 0.0)), 0.0),
            None => self.bolt(self.fear, s, places),
        }
    }

    fn hop(&mut self, s: &Senses) {
        let way = if self.fear.distance(self.body.here()) < 3.0 {
            way_out(s.solids, self.body.at, self.fear)
        } else {
            (self.luck.round(self.home, 0.0, 2.5) - self.body.here()).normalize_or(Vec2::Y)
        };
        let to = self.body.here() + way * self.luck.between(0.5, 1.0);
        let y = s.solids.ground(to, self.body.at.y + 0.3, 0.0);
        if free(s.solids, to, y, 0.06) && (y - self.body.at.y).abs() < 0.4 {
            self.leap(lift(to, y), 0.2);
        } else {
            self.settle();
        }
    }

    /// Something else to do.
    fn next(&mut self, s: &Senses, places: &Places, told: &mut Told) {
        let here = self.body.here();
        let roll = self.luck.unit();
        match self.body.kind {
            Kind::Squirrel => {
                let tree = places.trees.nearest(here, 14.0);
                let wall = places.walls.nearest(here, 12.0).filter(|(_, w)| w.at(w.nearest(here)).distance(self.body.at) < 5.0);
                if let (Some((_, line)), true) = (wall, roll < 0.25) {
                    // Up on the garden wall, and along it to the farther end.
                    let t = line.nearest(here);
                    let away = line.at(t).distance(self.body.at);
                    if away < 0.35 {
                        self.start(Doing::Run { line, t, to: if t < 0.5 { 1.0 } else { 0.0 } }, 12.0);
                    } else if away < 2.9 {
                        self.leap(line.at(t), 0.0);
                    } else {
                        self.start(Doing::Go(flat(line.at(t))), 6.0);
                    }
                } else if let (Some((_, tree)), true) = (tree, roll < 0.5) {
                    self.start(Doing::ToTree(tree), 9.0);
                } else {
                    let to = self.luck.round(self.home, 0.5, 5.0);
                    let to = if places.on_road(to) { self.home } else { to };
                    self.start(Doing::Go(to), 5.0);
                }
            }
            Kind::Raccoon => {
                // At the bin: rummages, sits up with something, looks round.
                self.body.pose = if roll < 0.7 { Pose::Low } else { Pose::Sit };
                if roll < 0.35 {
                    told.sound("metal_light", self.body.at, 0.45, 0.8 + roll);
                }
                let seconds = self.luck.between(2.0, 6.0);
                self.start(Doing::Idle, seconds);
            }
            Kind::Opossum => {
                let to = self.luck.round(here, 2.0, 6.0);
                let to = if places.on_road(to) { self.home } else { to };
                self.start(Doing::Go(to), 8.0);
            }
            Kind::Frog => {
                if self.body.pose == Pose::Alert || roll < 0.35 {
                    self.body.pose = Pose::Alert;
                    told.sound("croak", self.body.at, 0.4, 0.85 + 0.35 * self.luck.unit());
                    let seconds = self.luck.between(1.5, 4.0);
                    self.start(Doing::Idle, seconds);
                    if self.luck.unit() < 0.4 {
                        self.body.pose = Pose::Stand;
                    }
                } else {
                    self.hop(s);
                }
            }
            Kind::Iguana => self.bolt(self.fear, s, places),
            _ => self.settle(),
        }
    }
}

impl Smalls {
    pub fn new(seed: u64) -> Smalls {
        Smalls { list: Vec::new(), luck: Luck(seed), told: 0, tick: 0 }
    }
    fn once(&mut self, told: &mut Told, bit: u32, text: &str) {
        if self.told & 1 << bit == 0 {
            self.told |= 1 << bit;
            told.tell(text);
        }
    }

    pub fn plan(&mut self, s: &Senses, places: &Places, fresh: bool) {
        self.list.retain(|b| {
            let out = !about(b.body.kind, s) && !b.down();
            !b.gone && s.far(b.body.at) < GONE && !(out && s.hidden(b.body.at, 8.0, 45.0))
        });
        // High up there is nobody to look at them.
        if s.eye.y > 45.0 {
            return;
        }
        for (kind, cap) in CAPS {
            let many = self.list.iter().filter(|b| b.body.kind == kind).count();
            if many < cap && about(kind, s) {
                // Three looks for a place; the next plan has others.
                if let Some(new) = (0..3).find_map(|_| self.find(kind, s, places, fresh)) {
                    self.list.push(new);
                }
            }
        }
    }

    fn find(&mut self, kind: Kind, s: &Senses, places: &Places, fresh: bool) -> Option<Small> {
        let eye = flat(s.eye);
        let luck = &mut self.luck;
        let ground = |p: Vec2| lift(p, s.solids.ground(p, 0.8, 0.0));
        let cold = kind == Kind::Iguana && s.cold();
        let reach = if kind == Kind::Gecko { 20.0 } else { NEAR };
        let (at, doing) = match kind {
            Kind::Squirrel => {
                let all: Vec<_> = places.trees.around(eye, reach).collect();
                let (_, tree) = *all.get(luck.below(all.len()))?;
                let p = luck.round(flat(tree.foot), 0.8, 2.0);
                (ground(p), Doing::Idle)
            }
            Kind::Raccoon => {
                let all: Vec<_> = places.bins.around(eye, reach).collect();
                (all.get(luck.below(all.len()))?.1, Doing::Idle)
            }
            Kind::Rat => {
                let all: Vec<_> = places.alleys.around(eye, reach).collect();
                let line = all.get(luck.below(all.len()))?.1;
                let to = if luck.unit() < 0.5 { 1.0 } else { 0.0 };
                (line.at(1.0 - to), Doing::Run { line, t: 1.0 - to, to })
            }
            Kind::Iguana if cold => {
                let all: Vec<_> = places.trees.around(eye, reach).collect();
                let (_, tree) = *all.get(luck.below(all.len()))?;
                let (angle, high) = (luck.between(-PI, PI), tree.crown.min(2.6) * 0.8);
                (tree.bark(angle, high), Doing::Climb { tree, angle, high, to: high })
            }
            Kind::Iguana => {
                let walls: Vec<_> = places.walls.around(eye, reach).collect();
                let trunks: Vec<_> = places.trees.around(eye, reach).filter(|(p, _)| luck_of(*p, 0x16A).unit() < SUNNY).collect();
                let n = luck.below(walls.len() + trunks.len());
                if let Some((_, line)) = walls.get(n) {
                    let t = luck.between(0.15, 0.85);
                    (line.at(t), Doing::Run { line: *line, t, to: t })
                } else {
                    let (_, tree) = *trunks.get(n - walls.len())?;
                    let (angle, high) = (luck.between(-PI, PI), luck.between(BASK.0, BASK.1).min(tree.crown));
                    (tree.bark(angle, high), Doing::Climb { tree, angle, high, to: high })
                }
            }
            Kind::Gecko => {
                let all: Vec<_> = places.lit.around(eye, reach).collect();
                let (at, yaw) = all.get(luck.below(all.len()))?.1;
                (at, Doing::Wall { yaw, to: at })
            }
            Kind::Opossum => {
                let all: Vec<_> = places.flowers.around(eye, reach).collect();
                (all.get(luck.below(all.len()))?.1, Doing::Idle)
            }
            _ => {
                // Frogs: on the bank, and after rain on any piece of grass.
                let mut all: Vec<_> = places.banks.around(eye, reach).collect();
                if s.wet > 0.35 {
                    all.extend(places.flowers.around(eye, 30.0));
                }
                let p = all.get(luck.below(all.len()))?.0;
                (ground(luck.round(p, 0.0, 0.5)), Doing::Idle)
            }
        };
        let away = if kind == Kind::Gecko { 3.0 } else { 9.0 };
        let unseen = s.hidden(at, away, 42.0) || fresh && s.far(at) > away || matches!(kind, Kind::Rat | Kind::Gecko) && s.far(at) > 12.0;
        let alone = self.list.iter().all(|b| b.body.at.distance(at) > 1.5);
        let dry = kind == Kind::Frog || s.solids.walks(flat(at), 0.1);
        let stands = !matches!(doing, Doing::Idle) || kind == Kind::Raccoon || free(s.solids, flat(at), at.y, 0.1);
        (unseen && alone && dry && stands && at.y > -10.0).then(|| Small::new(kind, at, doing, luck))
    }

    pub fn step(&mut self, s: &Senses, places: &Places, told: &mut Told, dt: f32) {
        for i in 0..self.list.len() {
            let mut b = self.list[i];
            b.body.keep();
            // In the city there are a hundred people and cars to look at: each does so in another step.
            if (self.tick + i).is_multiple_of(REACTS) {
                self.react(&mut b, s, places, told);
            }
            b.step(s, places, told, dt);
            self.list[i] = b;
        }
        self.tick = self.tick.wrapping_add(1);
    }

    fn react(&mut self, b: &mut Small, s: &Senses, places: &Places, told: &mut Told) {
        if b.down() || b.gone {
            return;
        }
        let here = b.body.here();
        let kind = b.body.kind;
        // An iguana in the cold lets go when somebody is there to see it.
        if let (Kind::Iguana, Doing::Climb { .. }, true) = (kind, b.doing, s.cold()) {
            if s.far(b.body.at) < 11.0 && s.hero.is_some() {
                b.body.velocity = -lift(ahead(b.body.yaw), 0.0) * 0.6;
                b.start(Doing::Stunned, 20.0);
                told.sound("body", b.body.at, 0.4, 1.5);
                self.once(told, 0, "It is cold, and an iguana has let go of its tree. It is only stiff. It will thaw.");
            }
            return;
        }
        let Some((m, gap)) = s.nearest(here, 9.0, |m| minds(&b.doing, here, m)) else { return };
        let high = (m.at.y - b.body.at.y).abs();
        if m.is_vehicle() && gap < 0.12 && m.speed() > 3.0 && high < 1.5 && !b.high_up() && kind != Kind::Raccoon {
            b.fear = flat(m.at);
            return b.fall(m.velocity * 0.3 + Vec3::Y * 1.5, told);
        }
        let (near, _) = shy(kind);
        // Who creeps up gets nearer; who runs is noticed early.
        let near = near * if m.low { 0.55 } else { 1.0 } * if m.player || m.is_vehicle() { 1.0 } else { USED } + 0.45 * m.speed();
        if gap > near || high > 4.0 {
            return;
        }
        match (kind, b.doing) {
            (_, Doing::Flee | Doing::ToTree(_) | Doing::Leap { .. } | Doing::Dead) => {}
            (Kind::Squirrel | Kind::Raccoon | Kind::Iguana, Doing::Climb { tree, angle, high, .. }) => {
                b.fear = flat(m.at);
                b.doing = Doing::Climb { tree, angle, high, to: tree.crown };
                b.left = b.left.clamp(8.0, 16.0);
            }
            (Kind::Opossum, _) => {
                b.fear = flat(m.at);
                b.body.velocity = Vec3::ZERO;
                b.start(Doing::Dead, 11.0);
                if m.player {
                    self.once(told, 1, "The opossum has died of fright. Give it a moment: it does this for a living.");
                }
            }
            (Kind::Rat, Doing::Run { line, t, .. }) => {
                // On, away from somebody.
                b.fear = flat(m.at);
                let to = if line.nearest(b.fear) > t { 0.0 } else { 1.0 };
                b.doing = Doing::Run { line, t, to };
            }
            (Kind::Iguana, Doing::Run { line, t, to }) => {
                if to == t {
                    b.fear = flat(m.at);
                    let to = if line.nearest(b.fear) > t { 0.0 } else { 1.0 };
                    b.start(Doing::Run { line, t, to }, 6.0);
                }
            }
            (Kind::Gecko, Doing::Wall { yaw, .. }) => {
                b.fear = flat(m.at);
                // Up, and under the eaves.
                b.start(Doing::Wall { yaw, to: b.body.at + Vec3::Y * 1.4 }, 1.0);
                b.home = NOWHERE;
            }
            (Kind::Frog, _) => {
                b.fear = flat(m.at);
                b.start(Doing::Flee, 1.0);
            }
            (Kind::Raccoon, _) => {
                if b.body.at.y > s.solids.ground(here, b.body.at.y - 0.3, 0.0) + 0.5 {
                    // Off the bin first.
                    let to = here + way_out(s.solids, b.body.at, flat(m.at)) * 1.1;
                    b.fear = flat(m.at);
                    told.sound("chitter", b.body.at, 0.5, 0.8);
                    b.home = to;
                    b.leap(lift(to, s.solids.ground(to, b.body.at.y - 0.3, 0.0)), 0.0);
                } else {
                    b.bolt(flat(m.at), s, places);
                }
            }
            _ => b.bolt(flat(m.at), s, places),
        }
    }

    pub fn hear(&mut self, at: Vec3, din: Din, s: &Senses, places: &Places) {
        for b in self.list.iter_mut().filter(|b| b.body.at.distance(at) < din.reach() * 0.5) {
            if matches!(b.doing, Doing::Idle | Doing::Go(_)) && b.body.kind != Kind::Frog {
                b.bolt(flat(at), s, places);
            }
        }
    }

    pub fn shot(&mut self, from: Vec3, to: Vec3, told: &mut Told) -> Option<Vec3> {
        let mut hit = None;
        for b in self.list.iter_mut().filter(|b| !b.down()) {
            if off_line(b.body.middle(), from, to) < b.body.kind.girth().0 * b.body.size {
                b.fear = flat(from);
                b.fall((to - from).normalize_or_zero(), told);
                hit = Some(b.body.at);
            }
        }
        hit
    }
    pub fn blow(&mut self, at: Vec3, reach: f32, told: &mut Told) -> Option<Vec3> {
        let near = |b: &Small| b.body.middle().distance(at);
        let b = self.list.iter_mut().filter(|b| !b.down() && near(b) < reach).min_by(|a, b| near(a).total_cmp(&near(b)))?;
        b.fear = flat(at);
        let push = (b.body.here() - flat(at)).normalize_or(Vec2::Y) * 1.5;
        b.fall(lift(push, 1.2), told);
        Some(b.body.at)
    }
}
