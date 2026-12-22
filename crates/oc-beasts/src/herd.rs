//! Animals that live on a field by themselves: they graze, stroll, lie, sleep at night, go in when it rains, run from what frightens
//! them, and get up again when they were stunned.

use crate::{
    beast::Beast,
    field::Field,
    flock::{self, flee},
    four::speeds,
    luck::{Luck, ahead, flat, off_line},
    pose::Pose,
    shape::{Build, Model},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{Obb, World};

/// What one of a herd is about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Mood {
    #[default]
    Eats,
    /// Goes somewhere at a walk.
    Strolls,
    /// Stands and looks round.
    Looks,
    /// Lies and chews.
    Rests,
    Sleeps,
    /// On its way into the stable, or out of it.
    GoesIn,
    GoesOut,
    Flees,
    /// Lies on its side for so long, then gets up and runs.
    Stunned,
    /// The herd leaves it alone: you move it, with [`Herd::lead`].
    Led,
}

/// How a kind lives. Start from [`Habits::of`].
#[derive(Clone, Copy, Debug)]
pub struct Habits {
    pub walk: f32,
    pub run: f32,
    /// What it does with its head when it eats: [`Pose::Graze`], [`Pose::Browse`] for a giraffe, [`Pose::Stand`] for one that only
    /// strolls about.
    pub eats: Pose,
    /// How it rests and sleeps: [`Pose::Lie`], [`Pose::Sit`], [`Pose::Stand`]; and [`Pose::Sleep`], or `Stand` for a horse.
    pub rests: Pose,
    pub sleeps: Pose,
    /// Somebody at a run nearer than this frightens it (a walker only at a third of that); 0 for one that fears nobody.
    pub shy: f32,
    /// How far from the middle of the herd it goes to eat; big numbers for loners.
    pub near: f32,
    /// Shares of the day for: eating, strolling, looking, resting.
    pub day: [f32; 4],
    /// Awake at night and asleep by day.
    pub night: bool,
    /// Goes under its roof in the rain.
    pub minds_rain: bool,
}
impl Habits {
    pub fn of(b: &Build) -> Habits {
        let v = speeds(b.leg);
        Habits {
            walk: v[0].clamp(0.25, 1.5),
            run: v[2].clamp(1.0, 9.0),
            eats: Pose::Graze,
            rests: Pose::Lie,
            sleeps: Pose::Sleep,
            shy: 5.0 + b.length * 2.0,
            near: 9.0 + b.length * 4.0,
            day: [0.55, 0.15, 0.14, 0.16],
            night: false,
            minds_rain: true,
        }
    }
}

/// What the world is like for them just now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Day {
    pub dark: bool,
    pub rain: bool,
}

/// A house or a roof for a herd: the ground in it, and the middle of its door, which lies on the way between it and the field.
/// Leave the door wide enough: twice [`Build::radius`] and half a metre.
#[derive(Clone, Debug)]
pub struct Stable {
    pub inside: Field,
    pub door: Vec2,
}

/// One of a herd.
#[derive(Clone, Copy, Debug)]
pub struct Grazer {
    pub beast: Beast,
    mood: Mood,
    /// Seconds until it thinks of something else.
    left: f32,
    goal: Option<Vec2>,
    /// What it runs from, or its door before it goes on to its goal.
    from: Vec2,
    way: Vec2,
    speed: f32,
    inside: bool,
}
impl Grazer {
    pub fn mood(&self) -> Mood {
        self.mood
    }
    /// Seconds until it does something else; of a stunned one, until it gets up.
    pub fn left(&self) -> f32 {
        self.left
    }
    pub fn is_inside(&self) -> bool {
        self.inside
    }
}

/// Some animals of one way of life on one field. Call [`Herd::step`] for each step while the player is near ([`Herd::is_near`]), and
/// draw `herd.all[..].beast` as in the README. Of up to about thirty; it allocates nothing.
#[derive(Clone, Debug)]
pub struct Herd {
    pub field: Field,
    pub stable: Option<Stable>,
    pub habits: Habits,
    pub all: Vec<Grazer>,
    pub luck: Luck,
    turn: usize,
    middle: Vec2,
}

/// Everybody thinks once in so many steps, and not all in the same one.
const THINKS: usize = 10;

impl Herd {
    pub fn new(field: Field, habits: Habits, seed: u64) -> Herd {
        let middle = field.middle();
        Herd { field, stable: None, habits, all: Vec::new(), luck: Luck(seed), turn: 0, middle }
    }

    /// Puts one more on the field, near the others; `model` is its number in your models. Returns its number in the herd.
    pub fn add(&mut self, model: u16, b: &Build, solids: &World) -> usize {
        let mut at = self.field.any(&mut self.luck, b.radius + 0.5);
        for _ in 0..12 {
            let free = self.all.iter().all(|g| flat(g.beast.at).distance(at) > b.radius * 2.5);
            if free && solids.slide(at, b.radius, 0.3, 1.0).0.distance(at) < 0.01 {
                break;
            }
            at = self.field.any(&mut self.luck, b.radius + 0.5);
        }
        let yaw = self.luck.between(-3.1, 3.1);
        let ground = solids.ground(at, 1.0, 0.0);
        let mut beast = Beast::new(Vec3::new(at.x, ground, at.y), yaw, &mut self.luck);
        beast.model = model;
        let left = self.luck.between(0.0, 12.0);
        self.all.push(Grazer { beast, mood: Mood::Eats, left, goal: None, from: at, way: Vec2::ZERO, speed: 0.0, inside: false });
        beast.put(self.habits.eats);
        self.all.len() - 1
    }

    /// Whether somebody there could see or hear anything of them.
    pub fn is_near(&self, eye: Vec3, most: f32) -> bool {
        let (low, high) = self.field.bounds();
        let p = flat(eye);
        p.distance(p.clamp(low, high)) < most
    }

    /// The bodies of the big ones within 60 m of the eye, for [`crate::mesh::Backs::set`].
    pub fn backs<'a>(&'a self, models: &'a [Model], eye: Vec3) -> impl Iterator<Item = (u32, Obb)> + 'a {
        self.all.iter().enumerate().filter_map(move |(i, g)| {
            let b = &models[usize::from(g.beast.model)].build;
            let big = b.high * g.beast.size > 0.75 && g.beast.at.distance_squared(eye) < 60.0 * 60.0;
            big.then(|| (i as u32, g.beast.solid(b)))
        })
    }

    /// The nearest one to a place, and how far it is: for a prompt to pet or feed it.
    pub fn nearest(&self, at: Vec3) -> Option<(usize, f32)> {
        self.all.iter().enumerate().map(|(i, g)| (i, g.beast.at.distance(at))).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Which one a shot or a blow from here to there hits first.
    pub fn hit(&self, models: &[Model], from: Vec3, to: Vec3) -> Option<usize> {
        let struck = |g: &Grazer| {
            let b = &models[usize::from(g.beast.model)].build;
            off_line(g.beast.middle(b), from, to) < b.hit * g.beast.size
        };
        let far = |g: &Grazer| g.beast.at.distance_squared(from);
        (0..self.all.len()).filter(|i| struck(&self.all[*i])).min_by(|a, b| far(&self.all[*a]).total_cmp(&far(&self.all[*b])))
    }

    /// One is hurt: it falls, slides on with the blow (m/s), lies stunned for so many seconds, gets up and runs. The others run now.
    pub fn stun(&mut self, i: usize, blow: Vec3, seconds: f32) {
        let Some(g) = self.all.get_mut(i) else { return };
        (g.mood, g.left, g.goal) = (Mood::Stunned, seconds, None);
        g.beast.velocity += blow.clamp_length_max(8.0);
        let from = flat(g.beast.at) - flat(blow).normalize_or(Vec2::X);
        g.from = from;
        self.scare(from, 25.0);
    }

    /// Something frightening at a place: all within so many metres run from it. A shot, a horn, an engine that howls.
    pub fn scare(&mut self, at: Vec2, far: f32) {
        for g in &mut self.all {
            if flat(g.beast.at).distance(at) < far && !matches!(g.mood, Mood::Stunned | Mood::Led) {
                (g.mood, g.from, g.goal) = (Mood::Flees, at, None);
                g.left = self.luck.between(3.0, 6.0);
            }
        }
    }

    /// Takes one out of the herd's hands: from now on you move its beast (a halter, a rider, a trailer). It is still kept
    /// ([`Beast::keep`]) and may leave the field.
    pub fn lead(&mut self, i: usize) {
        if let Some(g) = self.all.get_mut(i) {
            (g.mood, g.goal) = (Mood::Led, None);
        }
    }
    /// Gives it back to the herd. If it is outside the field, it walks in by the straight way.
    pub fn let_go(&mut self, i: usize) {
        if let Some(g) = self.all.get_mut(i) {
            (g.mood, g.left, g.goal) = (Mood::Looks, 2.0, None);
            g.inside = self.stable.as_ref().is_some_and(|s| s.inside.holds(flat(g.beast.at)));
        }
    }
    /// Sends one somewhere at a walk or a run: to its trough, to somebody who calls. It stays for a while when it is there.
    pub fn send(&mut self, i: usize, to: Vec2, runs: bool) {
        let to = self.field.keep(to, 0.4);
        if let Some(g) = self.all.get_mut(i).filter(|g| !matches!(g.mood, Mood::Stunned | Mood::Led | Mood::Flees))
            && !g.inside
        {
            (g.mood, g.goal, g.left) = (Mood::Strolls, Some(to), 40.0);
            g.speed = if runs { self.habits.run * 0.6 } else { self.habits.walk };
        }
    }

    /// One step of `dt` seconds for all. `people` are those near the field: where they are and how fast they go.
    pub fn step(&mut self, models: &[Model], solids: &World, day: Day, people: &[(Vec2, f32)], dt: f32) {
        self.turn = (self.turn + 1) % THINKS;
        if self.turn == 0 && !self.all.is_empty() {
            self.middle = self.all.iter().map(|g| flat(g.beast.at)).sum::<Vec2>() / self.all.len() as f32;
        }
        for i in 0..self.all.len() {
            let build = &models[usize::from(self.all[i].beast.model)].build;
            self.all[i].beast.keep(dt);
            if self.all[i].mood == Mood::Led {
                continue;
            }
            self.all[i].left -= dt;
            if i % THINKS == self.turn {
                self.think(i, build, day, people);
            }
            self.go(i, build, solids, dt);
        }
        flock::part(&mut self.all, |g| &mut g.beast, |g| models[usize::from(g.beast.model)].build.radius * g.beast.size * 0.9);
    }

    fn think(&mut self, i: usize, b: &Build, day: Day, people: &[(Vec2, f32)]) {
        let h = self.habits;
        let margin = b.radius + 0.3;
        let g = &mut self.all[i];
        let at = flat(g.beast.at);
        if g.mood == Mood::Stunned {
            if g.left <= 0.0 {
                (g.mood, g.left) = (Mood::Flees, 4.0);
            }
            return;
        }
        // Who comes too near, or too fast.
        let fears = |(p, speed): &&(Vec2, f32)| p.distance(at) < h.shy * (speed / 5.0).clamp(0.33, 1.6);
        let threat = people.iter().filter(fears).min_by(|a, b| a.0.distance_squared(at).total_cmp(&b.0.distance_squared(at)));
        if let Some((p, speed)) = threat.filter(|_| h.shy > 0.0) {
            if *speed > 2.5 || g.mood == Mood::Flees {
                (g.mood, g.from, g.goal) = (Mood::Flees, *p, None);
                g.left = g.left.max(2.0);
            } else if !matches!(g.mood, Mood::GoesIn | Mood::GoesOut) && !g.inside {
                // A walker it only gives way to.
                let to = self.field.keep(at + flee(at, *p, Some(&self.field)) * h.shy * 0.6, margin);
                (g.mood, g.goal, g.left, g.speed) = (Mood::Strolls, Some(to), 6.0, h.walk * 1.2);
            }
        }
        let asleep = day.dark != h.night;
        let wants_in = self.stable.is_some() && (asleep || day.rain && h.minds_rain);
        match g.mood {
            Mood::Flees if g.left <= 0.0 => (g.mood, g.left) = (Mood::Looks, self.luck.between(2.0, 5.0)),
            Mood::Flees | Mood::GoesIn | Mood::GoesOut => return,
            _ => {}
        }
        if let Some(s) = &self.stable
            && wants_in != g.inside
            && self.luck.often(0.35, THINKS as f32 * crate::STEP)
        {
            let to = if wants_in { s.inside.any(&mut self.luck, margin.min(b.radius)) } else { self.field.any(&mut self.luck, margin) };
            (g.mood, g.from, g.goal) = (if wants_in { Mood::GoesIn } else { Mood::GoesOut }, s.door, Some(to));
            (g.left, g.speed) = (90.0, h.walk * if day.rain { 1.7 } else { 1.0 });
            return;
        }
        if asleep {
            if g.mood != Mood::Sleeps && (g.left <= 0.0 || g.goal.is_none() && self.luck.often(0.1, THINKS as f32 * crate::STEP)) {
                (g.mood, g.goal, g.left) = (Mood::Sleeps, None, 60.0);
            }
            return;
        }
        if g.mood == Mood::Sleeps {
            // Not all at the same moment.
            if g.left > 20.0 {
                g.left = self.luck.between(1.0, 20.0);
            }
        }
        if g.left > 0.0 {
            return;
        }
        // Something else, by its shares of the day: what takes long comes up less often.
        let often = [h.day[0] / 16.0, h.day[1] / 16.0, h.day[2] / 6.0, h.day[3] / 52.0];
        let mut pick = self.luck.unit() * often.iter().sum::<f32>();
        let next = [Mood::Eats, Mood::Strolls, Mood::Looks, Mood::Rests].into_iter().zip(often).find(|(_, share)| {
            pick -= share;
            pick < 0.0
        });
        g.mood = next.map_or(Mood::Eats, |n| n.0);
        g.goal = None;
        g.left = match g.mood {
            Mood::Rests => self.luck.between(25.0, 80.0),
            Mood::Looks => self.luck.between(3.0, 9.0),
            _ => self.luck.between(8.0, 25.0),
        };
        if g.mood == Mood::Strolls {
            let ground = if g.inside { self.stable.as_ref().map_or(&self.field, |s| &s.inside) } else { &self.field };
            let mut to = ground.any(&mut self.luck, margin);
            if !g.inside && to.distance(self.middle) > h.near {
                to = ground.keep(self.middle + (to - self.middle).clamp_length_max(h.near), margin);
            }
            (g.goal, g.speed, g.left) = (Some(to), h.walk * self.luck.between(0.8, 1.15), 45.0);
        }
    }

    fn go(&mut self, i: usize, b: &Build, solids: &World, dt: f32) {
        let h = self.habits;
        let g = &mut self.all[i];
        let at = flat(g.beast.at);
        g.beast.tail = if matches!(g.mood, Mood::Flees) { 0.0 } else { 0.3 };
        let arrived = b.radius * 0.6 + 0.35;
        let mut goes = false;
        match g.mood {
            Mood::Stunned => {
                g.beast.slump(b, solids, dt);
                if !g.inside {
                    let kept = self.field.keep(flat(g.beast.at), b.radius.min(0.4));
                    (g.beast.at.x, g.beast.at.z) = (kept.x, kept.y);
                }
                return;
            }
            Mood::Flees => {
                let ground = if g.inside { self.stable.as_ref().map(|s| &s.inside) } else { Some(&self.field) };
                (g.way, g.speed, goes) = (flee(at, g.from, ground), h.run, true);
            }
            _ => {
                if let Some(goal) = g.goal {
                    // Through the door first.
                    let through = matches!(g.mood, Mood::GoesIn | Mood::GoesOut) && g.from != goal;
                    let to = if through { g.from } else { goal };
                    let off = to - at;
                    if off.length() < arrived {
                        if through {
                            g.from = goal;
                        } else {
                            if g.mood == Mood::GoesIn || g.mood == Mood::GoesOut {
                                g.inside = g.mood == Mood::GoesIn;
                            }
                            (g.goal, g.mood) = (None, Mood::Looks);
                            g.left = self.luck.between(2.0, 6.0);
                        }
                    }
                    if g.left <= 0.0 && matches!(g.mood, Mood::GoesIn | Mood::GoesOut) {
                        // It can't get there; it tries again later.
                        (g.goal, g.mood, g.left) = (None, Mood::Looks, 10.0);
                    }
                    (g.way, goes) = (off.normalize_or_zero(), true);
                } else if g.mood == Mood::Eats {
                    // A step on now and then, where its nose points.
                    let round = (g.beast.beat * 7.3 + g.left).rem_euclid(9.0);
                    if round < 1.4 {
                        let on = ahead(g.beast.yaw + (g.beast.beat + g.left * 0.05).sin() * 0.5) + self.field.back(at, 3.0) * 2.0;
                        (g.way, g.speed, goes) = (on.normalize_or_zero(), h.walk * 0.45, !g.inside);
                    }
                }
            }
        }
        g.beast.take(match g.mood {
            Mood::Eats => h.eats,
            Mood::Rests => h.rests,
            Mood::Sleeps => h.sleeps,
            _ => Pose::Stand,
        });
        // First on its feet, then off.
        let up = g.beast.changed() > 0.8 || g.mood == Mood::Eats;
        let blocked = if goes && up {
            g.beast.tread(b, solids, g.way, g.speed, dt)
        } else if (i + self.turn).is_multiple_of(5) || g.beast.velocity != Vec3::ZERO {
            g.beast.tread(b, solids, Vec2::ZERO, 0.0, dt)
        } else {
            false
        };
        if blocked {
            // Round it, or somewhere else.
            let side = if g.beast.beat > 30.0 { 1.0 } else { -1.0 };
            g.beast.yaw += side * 2.0 * b.quick * dt;
            if g.mood == Mood::Strolls {
                g.left -= 10.0 * dt;
                if g.left <= 0.0 {
                    g.goal = None;
                }
            }
        }
        if g.mood == Mood::Looks {
            let round = (g.beast.beat + g.left * 0.25).sin();
            g.beast.watch(Some(at + ahead(g.beast.yaw + round * 1.1)));
        } else {
            g.beast.watch(None);
        }
        // Nobody comes through the fence, however it was pushed; only the way through the door is free.
        if !matches!(g.mood, Mood::GoesIn | Mood::GoesOut) {
            let ground = if g.inside { self.stable.as_ref().map_or(&self.field, |s| &s.inside) } else { &self.field };
            let now = flat(g.beast.at);
            let margin = b.radius.min(0.5);
            if ground.depth(now) < margin {
                // One that was let go outside walks in; no jumps.
                let kept = now + (ground.keep(now, margin) - now).clamp_length_max((h.run * 1.2 * dt).max(now.distance(at)));
                (g.beast.at.x, g.beast.at.z) = (kept.x, kept.y);
            }
        }
    }
}
