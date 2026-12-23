//! The animals: where each one is, what it does and why. Habits come from a small table for each kind; feeding, dusk, rain, night,
//! somebody in the pen, a bang and an open gate go before them.

use crate::{
    Luck, ahead,
    batch::{Batch, Eye, Shapes},
    build::{RACK, SEAL_ROCK, is_clear},
    day::{is_dusk, is_night},
    flat,
    kind::Kind,
    layout::*,
    lift,
    pose::{Look, Pose, pace},
    toward, turn,
    wants::{Car, News, Senses, Snapped},
    yaw_of,
};
use glam::{Vec2, Vec3};
use oc_city::collide::{Kind as Solid, Obb, World};
use std::f32::consts::{PI, TAU};

const DT: f32 = 1.0 / 30.0;
/// So many choices in one step; the others wait for the next.
const CHOICES: usize = 4;
/// At most so many animals are solid at once.
const SOLID: usize = 10;
/// Whoever stands higher than this is safe from them.
const REACHED: f32 = 1.2;
/// So many seconds lie between two warnings in words.
const TOLD: f32 = 20.0;
/// The player's car leads them home while it is slower than this; faster, it only chases them.
const SLOW: f32 = 8.0;

/// Those that get out, and where they are found.
const OUT: [(Kind, usize, Vec2); 8] = [
    (Kind::Elephant, 1, v(-318.0, -738.0)),
    (Kind::Giraffe, 0, v(-306.0, -676.0)),
    (Kind::Zebra, 0, v(-318.0, -610.0)),
    (Kind::Zebra, 1, v(-277.0, -618.0)),
    (Kind::Ostrich, 0, v(-262.0, -688.0)),
    (Kind::Penguin, 0, v(-284.0, -735.0)),
    (Kind::Penguin, 1, v(-286.0, -733.0)),
    (Kind::Penguin, 2, v(-340.0, -728.0)),
];

/// Where a habit happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Where {
    Here,
    Roam,
    /// Fast, to somewhere else.
    Dash,
    /// Near the visitors, looking at them; or with the back to them.
    Rail,
    Back,
    /// At the water, looking at it; and in it.
    Bank,
    Pool,
    /// At a tree, looking at it; or with the back against it.
    Tree,
    Bark,
    /// At the rubbing post, looking at it.
    Post,
    /// In front of the first rock; the seals on theirs.
    Rock,
    Shed,
    /// Near the others of its kind.
    Herd,
    /// Opposite another one, who joins in.
    Mate,
}

/// What, where, from how many seconds to how many, and how often beside the others.
struct Habit(Pose, Where, f32, f32, f32);

fn habits(kind: Kind) -> &'static [Habit] {
    use Pose::*;
    use Where::*;
    match kind {
        Kind::Elephant => &[
            Habit(Shower, Bank, 16.0, 30.0, 3.0),
            Habit(Graze, Roam, 12.0, 24.0, 2.5),
            Habit(Browse, Tree, 10.0, 18.0, 2.0),
            Habit(Stoop, Rail, 10.0, 18.0, 2.0),
            Habit(Call, Here, 3.0, 4.0, 0.6),
            Habit(Stand, Herd, 6.0, 14.0, 2.0),
            Habit(Stoop, Post, 6.0, 10.0, 0.8),
        ],
        Kind::Giraffe => &[
            Habit(Browse, Tree, 14.0, 28.0, 4.0),
            Habit(Stoop, Rail, 8.0, 16.0, 2.5),
            Habit(Drink, Bank, 8.0, 12.0, 1.0),
            Habit(Stand, Roam, 6.0, 12.0, 2.0),
            Habit(Lie, Roam, 25.0, 40.0, 0.5),
        ],
        Kind::Zebra => &[
            Habit(Graze, Herd, 10.0, 22.0, 5.0),
            Habit(Stand, Herd, 4.0, 10.0, 2.0),
            Habit(Drink, Bank, 6.0, 10.0, 1.0),
            Habit(Call, Here, 2.0, 3.0, 0.5),
            Habit(Lie, Herd, 20.0, 30.0, 0.4),
        ],
        // The other four hours are meetings.
        Kind::Lion => &[
            Habit(Sleep, Rock, 90.0, 180.0, 6.0),
            Habit(Sprawl, Here, 40.0, 80.0, 2.5),
            Habit(Lie, Rock, 10.0, 16.0, 1.0),
            Habit(Drink, Bank, 6.0, 9.0, 0.3),
        ],
        Kind::Lioness => &[
            Habit(Lie, Tree, 20.0, 45.0, 3.0),
            Habit(Sleep, Rock, 30.0, 70.0, 2.0),
            Habit(Sit, Rail, 8.0, 16.0, 1.5),
            Habit(Stand, Roam, 2.0, 5.0, 2.5),
            Habit(Drink, Bank, 6.0, 9.0, 0.7),
        ],
        Kind::Tiger => &[
            Habit(Stand, Roam, 1.0, 4.0, 4.0),
            Habit(Swim, Pool, 14.0, 26.0, 2.0),
            Habit(Lie, Tree, 18.0, 35.0, 1.5),
            Habit(Sit, Rail, 6.0, 12.0, 1.5),
            Habit(Sleep, Rock, 30.0, 60.0, 1.0),
        ],
        Kind::Rhino => &[
            Habit(Graze, Roam, 14.0, 26.0, 4.0),
            // The mud is its sun cream.
            Habit(Lie, Pool, 25.0, 45.0, 2.5),
            Habit(Stand, Rail, 6.0, 12.0, 1.5),
            // The post has lost this argument every day so far.
            Habit(Threat, Post, 4.0, 7.0, 1.2),
            Habit(Call, Here, 2.0, 3.0, 0.4),
        ],
        Kind::Hippo => &[Habit(Swim, Pool, 25.0, 50.0, 6.0), Habit(Call, Pool, 3.5, 5.0, 2.0), Habit(Graze, Bank, 12.0, 20.0, 1.2)],
        Kind::Bear => &[
            // Scratches its back.
            Habit(Rear, Bark, 9.0, 16.0, 2.5),
            Habit(Sit, Rail, 10.0, 20.0, 2.0),
            Habit(Swim, Pool, 12.0, 20.0, 1.2),
            Habit(Graze, Roam, 8.0, 16.0, 2.5),
            Habit(Rear, Roam, 4.0, 7.0, 1.2),
            Habit(Lie, Tree, 20.0, 40.0, 1.0),
        ],
        Kind::Monkey => &[
            Habit(Sit, Roam, 4.0, 9.0, 2.0),
            Habit(Eat, Roam, 5.0, 10.0, 2.0),
            Habit(Graze, Herd, 3.0, 6.0, 1.0),
            Habit(Sit, Rail, 4.0, 8.0, 2.0),
            Habit(Call, Here, 1.5, 2.5, 0.7),
            Habit(Stand, Dash, 0.5, 1.5, 1.0),
        ],
        Kind::Gorilla => &[
            Habit(Sit, Back, 25.0, 50.0, 4.0),
            Habit(Eat, Roam, 16.0, 30.0, 3.0),
            Habit(Call, Here, 2.6, 3.4, 0.8),
            Habit(Stand, Roam, 3.0, 6.0, 1.5),
            Habit(Lie, Tree, 20.0, 40.0, 1.0),
        ],
        Kind::Kangaroo => &[
            Habit(Graze, Roam, 8.0, 18.0, 4.0),
            Habit(Lie, Tree, 25.0, 50.0, 2.5),
            Habit(Box, Mate, 7.0, 12.0, 1.2),
            Habit(Stand, Dash, 3.0, 8.0, 1.5),
            Habit(Stand, Rail, 5.0, 12.0, 1.0),
        ],
        Kind::Ostrich => &[
            Habit(Graze, Roam, 8.0, 16.0, 3.5),
            Habit(Stand, Rail, 6.0, 14.0, 2.5),
            Habit(Dance, Here, 8.0, 13.0, 0.9),
            Habit(Stand, Dash, 1.0, 3.0, 1.4),
            Habit(Lie, Roam, 20.0, 35.0, 0.6),
        ],
        Kind::Flamingo => &[
            Habit(OneLeg, Pool, 20.0, 50.0, 4.0),
            Habit(Graze, Pool, 10.0, 24.0, 4.0),
            Habit(Sleep, Pool, 25.0, 50.0, 1.5),
            Habit(Call, Pool, 3.0, 5.0, 0.6),
        ],
        Kind::Penguin => &[
            Habit(Swim, Pool, 4.0, 9.0, 4.0),
            Habit(Stand, Bank, 5.0, 12.0, 3.0),
            Habit(Call, Here, 2.0, 3.5, 0.9),
            Habit(Stand, Herd, 5.0, 12.0, 2.0),
        ],
        Kind::Crocodile => &[
            // With the mouth open, for the cool of it.
            Habit(Call, Bank, 60.0, 120.0, 3.0),
            Habit(Swim, Pool, 30.0, 70.0, 3.0),
            Habit(Lie, Bank, 40.0, 80.0, 1.5),
        ],
        Kind::Tortoise => &[
            Habit(Graze, Roam, 15.0, 30.0, 4.0),
            Habit(Browse, Here, 10.0, 18.0, 1.0),
            Habit(Stand, Roam, 6.0, 14.0, 2.0),
            Habit(Tuck, Here, 15.0, 30.0, 0.6),
        ],
        Kind::Snake => &[Habit(Sleep, Here, 40.0, 90.0, 3.0), Habit(Stand, Roam, 5.0, 12.0, 2.0)],
        Kind::Seal => &[
            Habit(Swim, Pool, 5.0, 12.0, 5.0),
            Habit(Lie, Rock, 20.0, 40.0, 1.2),
            Habit(Lie, Bank, 15.0, 35.0, 1.6),
            Habit(Call, Bank, 3.0, 5.0, 1.0),
        ],
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Calm,
    /// Somebody is in its pen: so many seconds more, then it comes.
    Warns(f32),
    Charges(f32),
    Flees(f32),
    /// Stunned.
    Down(f32),
}

/// Where a monkey is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Perch {
    Ground,
    /// On a pole, so high, on the way up or down.
    Climbs {
        pole: usize,
        high: f32,
        up: bool,
    },
    Sits(usize),
    /// From one pole to another, by so much of the rope.
    Swings {
        from: usize,
        to: usize,
        part: f32,
    },
}

/// An animal that got out.
#[derive(Clone, Copy, Debug)]
pub struct Stray {
    /// About where it strolls.
    pub about: Vec2,
    /// Follows the bucket.
    pub led: bool,
    /// Seconds for which it goes home from something loud.
    pub shy: f32,
    /// 1 on the way to its gate, 2 through it.
    pub leg: u8,
    /// It was the player, and nothing that hurts, who last set it on its way.
    pub mine: bool,
    /// The keepers have taken over.
    pub late: bool,
}

/// What it does when it has arrived.
#[derive(Clone, Copy, Debug)]
struct Plan {
    goal: Vec2,
    /// On the way there first, for what stands behind walls.
    via: Option<Vec2>,
    speed: f32,
    pose: Pose,
    face: Option<f32>,
    secs: f32,
    /// Up this pole.
    pole: Option<usize>,
}

pub struct Beast {
    pub look: Look,
    /// In the last step: place, yaw and phase.
    was: (Vec3, f32, f32),
    pub pen: usize,
    /// Its number in the pen, and among its kind there.
    pub slot: usize,
    pub kin: usize,
    pub mood: Mood,
    pub stray: Option<Stray>,
    pub perch: Perch,
    plan: Option<Plan>,
    /// Seconds left of what it does.
    left: f32,
    face: Option<f32>,
    wet: bool,
    /// Seconds until it may use its voice again.
    hoarse: f32,
}

impl Beast {
    pub fn kind(&self) -> Kind {
        self.look.kind
    }
    pub fn place(&self) -> Vec2 {
        flat(self.look.at)
    }
    fn girth(&self) -> f32 {
        self.kind().build().girth * self.look.size
    }
    fn long(&self) -> f32 {
        self.kind().build().long * self.look.size
    }
    fn set(&mut self, pose: Pose) {
        if pose != self.look.pose {
            (self.look.was, self.look.pose, self.look.mix) = (self.look.pose, pose, 0.0);
        }
    }
    /// Between the last step and this one.
    fn seen(&self, part: f32) -> Look {
        let (at, yaw, phase) = self.was;
        let l = &self.look;
        Look { at: at.lerp(l.at, part), yaw: yaw + turn(yaw, l.yaw) * part, phase: phase + (l.phase - phase) * part, ..*l }
    }
    fn stop(&mut self) {
        self.look.speed = 0.0;
    }
    fn speak(&mut self, volume: f32, news: &mut Vec<News>) {
        if self.hoarse <= 0.0
            && let Some((name, loud, pitch)) = self.kind().voice()
        {
            self.hoarse = 5.0;
            // A small one has a high voice.
            let pitch = pitch * (1.0 + 0.7 * (1.0 - self.look.size).max(0.0));
            news.push(News::Sound { name, at: self.look.at + Vec3::Y * self.kind().build().back, volume: loud * volume, pitch });
        }
    }
    /// Is still getting up.
    fn rises(&self) -> bool {
        let l = &self.look;
        let lay = matches!(l.was, Pose::Sleep | Pose::Lie | Pose::Sprawl | Pose::Sit | Pose::Down | Pose::Tuck);
        lay && l.mix < 0.7 && matches!(l.pose, Pose::Stand | Pose::Swim | Pose::Dance)
    }
    /// Goes towards a place; true when it is there.
    fn travel(&mut self, to: Vec2, speed: f32) -> bool {
        if self.rises() {
            self.stop();
            return false;
        }
        let b = self.kind().build();
        let way = to - self.place();
        let far = way.length();
        if far < 0.18 + 0.12 * speed.min(4.0) {
            self.stop();
            return true;
        }
        let off = turn(self.look.yaw, yaw_of(way));
        let quick = b.quick * if speed > b.walk * 1.5 { 1.4 } else { 1.0 };
        self.look.yaw += off.clamp(-quick * DT, quick * DT);
        // Slower where it has to turn, so that it does not circle round its goal.
        let go = off.cos().max(0.12) * (0.35 + far / 1.6).min(1.0) * speed;
        self.look.speed = toward(self.look.speed, go, (1.5 + b.run * 0.9) * DT);
        let step = ahead(self.look.yaw) * self.look.speed * DT;
        self.look.at += lift(step, 0.0);
        self.look.phase += pace(self.kind(), self.look.speed, self.look.size) * DT;
        false
    }
}

/// How fast it is in water.
fn strokes(kind: Kind) -> f32 {
    match kind {
        Kind::Penguin => 2.2,
        Kind::Seal => 2.4,
        Kind::Tiger | Kind::Bear => 0.9,
        _ => 0.6,
    }
}
/// How deep its feet are in the pool, and whether it goes in at all.
fn draught(kind: Kind) -> Option<f32> {
    Some(match kind {
        Kind::Hippo => 0.98,
        Kind::Tiger => 0.62,
        Kind::Bear => 0.66,
        Kind::Penguin => 0.02,
        Kind::Crocodile => 0.24,
        Kind::Seal => 0.36,
        Kind::Flamingo => 0.14,
        Kind::Elephant => 0.45,
        // It lies in the mud.
        Kind::Rhino => 0.12,
        _ => return None,
    })
}

/// A march that all of a kind go on together.
struct Parade {
    pen: usize,
    kind: Kind,
    way: &'static [(f32, f32)],
    /// Metres between two rows, and how many go side by side.
    gap: f32,
    abreast: usize,
    speed: f32,
    pose: Pose,
    every: (f32, f32),
}
const PARADES: [Parade; 3] = [
    // In single file to the edge, and in.
    Parade {
        pen: PENGUINS,
        kind: Kind::Penguin,
        way: &[(9.0, 25.0), (-2.0, 23.0), (-7.0, 18.6), (2.0, 17.4), (6.0, 14.0), (0.0, 9.0)],
        gap: 0.8,
        abreast: 1,
        speed: 0.75,
        pose: Pose::Stand,
        every: (70.0, 130.0),
    },
    Parade {
        pen: FLAMINGOS,
        kind: Kind::Flamingo,
        way: &[(-13.0, 11.0), (-4.0, 15.0), (6.0, 11.5), (14.0, 14.0), (5.0, 16.0), (-6.0, 10.5), (-12.0, 14.0)],
        gap: 0.9,
        abreast: 3,
        speed: 0.85,
        pose: Pose::Dance,
        every: (60.0, 120.0),
    },
    // One lap, for no reason.
    Parade {
        pen: PLAIN,
        kind: Kind::Zebra,
        way: &[(-30.0, 17.0), (12.0, 16.0), (17.0, 36.0), (-4.0, 44.0), (-28.0, 42.0), (-31.0, 20.0)],
        gap: 3.2,
        abreast: 1,
        speed: 4.0,
        pose: Pose::Stand,
        every: (110.0, 200.0),
    },
];
/// Seconds in which they line up.
const LINES_UP: f32 = 9.0;

impl Parade {
    fn long(&self) -> f32 {
        self.way.windows(2).map(|w| v(w[0].0, w[0].1).distance(v(w[1].0, w[1].1))).sum()
    }
    /// The place so many metres from the start, and before it so many behind.
    fn at(&self, far: f32) -> (Vec2, Vec2) {
        let p = |i: usize| v(self.way[i].0, self.way[i].1);
        let mut left = far;
        for i in 0..self.way.len() - 1 {
            let (long, way) = (p(i).distance(p(i + 1)), (p(i + 1) - p(i)).normalize());
            if left < long {
                return (p(i) + way * left, way);
            }
            left -= long;
        }
        let n = self.way.len();
        (p(n - 1), (p(n - 1) - p(n - 2)).normalize())
    }
}

/// A monkey with somebody's money.
#[derive(Clone, Copy, Debug)]
struct Theft {
    who: usize,
    has: bool,
    left: f32,
}

pub struct Fauna {
    pub list: Vec<Beast>,
    /// Seconds for which there is food in each pen.
    pub meals: [f32; 17],
    /// Until the next march, and how long this one has been going.
    waits: [f32; 3],
    marches: [Option<f32>; 3],
    theft: Option<Theft>,
    /// Seconds until the monkeys think of money again.
    honest: f32,
    /// Seconds until the player is told again that somebody in a pen minds them.
    told: f32,
    luck: Luck,
    rest: f32,
}

impl Fauna {
    pub fn new(seed: u64) -> Fauna {
        let mut luck = Luck(seed);
        let mut list = Vec::new();
        for (pen, p) in PENS.iter().enumerate() {
            let mut slot = 0;
            for (kind, many) in p.kinds {
                for kin in 0..*many {
                    let b = kind.build();
                    let at = p.keep(p.at(luck.between(-0.4, 0.4) * p.wide(), luck.between(p.brink() + 3.0, p.deep() * 0.6)), b.girth);
                    let mut look = Look::new(*kind, lift(at, 0.0), luck.between(0.0, TAU));
                    look.coat = (kin % 2) as u8;
                    look.phase = luck.between(0.0, TAU);
                    look.size = luck.between(0.93, 1.06);
                    match (kind, kin) {
                        // The calf, the foal and the small ones.
                        (Kind::Elephant, 3) => look.size = 0.5,
                        (Kind::Giraffe, 2) => look.size = 0.68,
                        (Kind::Zebra, 4) => look.size = 0.66,
                        (Kind::Kangaroo, 4) => look.size = 0.55,
                        (Kind::Monkey, 7) => look.size = 0.6,
                        // The one with the silver back.
                        (Kind::Gorilla, 0) => look.size = 1.12,
                        (Kind::Snake, _) => {
                            let c = CASES[kin % 4];
                            look.at = lift(p.at(c.0, c.1), CASE_FLOOR);
                            look.size = 0.95;
                        }
                        _ => {}
                    }
                    list.push(Beast {
                        was: (look.at, look.yaw, look.phase),
                        look,
                        pen,
                        slot,
                        kin,
                        mood: Mood::Calm,
                        stray: None,
                        perch: Perch::Ground,
                        plan: None,
                        left: luck.between(0.0, 4.0),
                        face: None,
                        wet: false,
                        hoarse: luck.between(3.0, 20.0),
                    });
                    slot += 1;
                }
            }
        }
        Fauna {
            list,
            meals: [0.0; 17],
            waits: [12.0, 20.0, 45.0],
            marches: [None; 3],
            theft: None,
            honest: 5.0,
            told: 0.0,
            luck,
            rest: 0.0,
        }
    }

    /// Runs on in steps of the same length, whatever the picture does.
    pub fn advance(&mut self, s: &Senses, dt: f32, news: &mut Vec<News>) {
        self.rest = (self.rest + dt).min(DT * 3.0);
        while self.rest >= DT {
            self.rest -= DT;
            self.step(s, news);
        }
    }

    pub fn step(&mut self, s: &Senses, news: &mut Vec<News>) {
        self.meals.iter_mut().for_each(|m| *m = (*m - DT).max(0.0));
        self.march(s);
        self.steal(s, news);
        let mut choices = CHOICES;
        for i in 0..self.list.len() {
            let b = &mut self.list[i];
            b.was = (b.look.at, b.look.yaw, b.look.phase);
            b.hoarse -= DT;
            b.look.mix = (b.look.mix + DT / if b.kind().build().back > 1.3 { 0.8 } else { 0.4 }).min(1.0);
            if b.stray.is_some() {
                self.stroll(i, s, news);
            } else {
                self.minds(i, s, news);
                self.lives(i, s, &mut choices, news);
            }
            self.watches(i, s);
        }
        self.apart();
    }

    // ---- moods ----------------------------------------------------------------------------------------------------------

    /// Somebody is in its pen, or was a moment ago.
    fn minds(&mut self, i: usize, s: &Senses, news: &mut Vec<News>) {
        let b = &mut self.list[i];
        let pen = &PENS[b.pen];
        let p = b.place();
        let within = |p: Vec2| pen.holds(p) && pen.own(p).y > pen.brink() - 0.4;
        // On a rock or a roof one is out of reach.
        let hero = s.hero.filter(|h| h.on_foot && h.at.y < REACHED && within(flat(h.at)));
        match b.mood {
            Mood::Calm => {
                let Some(h) = hero else { return };
                let far = flat(h.at).distance(p);
                if let Some(t) = b.kind().temper() {
                    // Whoever creeps past a sleeping lion is a fool, but a lucky one.
                    let minds = if matches!(b.look.pose, Pose::Sleep | Pose::Sprawl) { 6.0 } else { t.minds };
                    if far < minds && b.look.size > 0.8 {
                        b.mood = Mood::Warns(t.warns);
                        b.plan = None;
                        b.hoarse = 0.0;
                        b.speak(1.0, news);
                        // Once for all lions.
                        if s.time > self.told || s.time < self.told - TOLD {
                            self.told = s.time + TOLD;
                            let name = b.kind().name().to_uppercase();
                            news.push(News::Tell(format!("THE {name} HAS SEEN YOU. THIS IS THE POLITE PART.")));
                        }
                    } else if far < minds {
                        b.mood = Mood::Flees(4.0);
                        b.plan = None;
                    }
                } else if b.kind() == Kind::Crocodile {
                    // It has not moved since Tuesday; now it goes into the water, quickly.
                    if far < 7.0 && !b.wet && b.plan.is_none_or(|p| p.speed < 1.0) {
                        let pool = pen.pool.map_or(p, |(at, _)| pen.at(at.x, at.y));
                        let speed = b.kind().build().run * 0.8;
                        b.plan = Some(Plan { goal: pool, via: None, speed, pose: Pose::Swim, face: None, secs: 20.0, pole: None });
                        b.left = 10.0;
                        b.hoarse = 0.0;
                        b.speak(0.9, news);
                    }
                } else if far < 3.2 && b.kind() != Kind::Snake {
                    match b.kind() {
                        Kind::Tortoise => {
                            b.stop();
                            b.set(Pose::Tuck);
                            (b.plan, b.left) = (None, 8.0);
                        }
                        _ if h.bucket => {}
                        _ => {
                            b.mood = Mood::Flees(2.5);
                            b.plan = None;
                        }
                    }
                }
            }
            Mood::Warns(left) => {
                let Some(h) = hero else {
                    (b.mood, b.left) = (Mood::Calm, 1.0);
                    return;
                };
                b.stop();
                b.set(Pose::Threat);
                let off = turn(b.look.yaw, yaw_of(flat(h.at) - p));
                b.look.yaw += off.clamp(-2.0 * DT, 2.0 * DT);
                b.mood = if left > 0.0 { Mood::Warns(left - DT) } else { Mood::Charges(7.0) };
            }
            Mood::Charges(left) => {
                let Some(h) = hero.filter(|_| left > 0.0) else {
                    (b.mood, b.left) = (Mood::Calm, 1.0);
                    return;
                };
                b.mood = Mood::Charges(left - DT);
                b.set(Pose::Stand);
                let speed = b.kind().build().run * 0.85;
                b.travel(flat(h.at), speed);
                let way = (flat(h.at) - b.place()).normalize_or(ahead(b.look.yaw));
                let near = flat(h.at).distance(b.place()) < b.girth() * 0.6 + b.long() * 0.8 + 0.3;
                if near && way.dot(ahead(b.look.yaw)) > 0.5 {
                    let harm = b.kind().temper().map_or(0.0, |t| t.harm).min(h.spare);
                    news.push(News::Knock { kind: b.kind(), at: h.at + Vec3::Y, push: lift(way * 14.0, 2.0), harm });
                    news.push(News::Dust { at: h.at, size: 1.0 });
                    b.hoarse = 0.0;
                    b.speak(0.8, news);
                    // Time to get up and out.
                    b.mood = Mood::Warns(7.0);
                }
                self.settle(i, news);
            }
            Mood::Flees(left) => {
                b.mood = if left > 0.0 { Mood::Flees(left - DT) } else { Mood::Calm };
                if left <= 0.0 {
                    (b.plan, b.left) = (None, 2.0);
                }
            }
            Mood::Down(left) => {
                b.stop();
                b.set(Pose::Down);
                b.mood = if left > 0.0 { Mood::Down(left - DT) } else { Mood::Flees(5.0) };
            }
        }
    }

    /// Loud and near: they run from it.
    pub fn bang(&mut self, at: Vec2, reach: f32) {
        for b in &mut self.list {
            let from = b.place() - at;
            if from.length() > reach || !matches!(b.mood, Mood::Calm | Mood::Warns(_)) || b.kind() == Kind::Snake {
                continue;
            }
            if let Some(stray) = &mut b.stray {
                (stray.shy, stray.mine) = (stray.shy.max(8.0), false);
                continue;
            }
            b.mood = Mood::Flees(7.0);
            b.plan = None;
            b.flee(at);
        }
    }

    /// Something hit it. It falls, and gets up again. False when it lies there already.
    pub fn strike(&mut self, i: usize, from: Vec2, news: &mut Vec<News>) -> bool {
        let secs = self.luck.between(10.0, 14.0);
        let b = &mut self.list[i];
        if matches!(b.mood, Mood::Down(_)) {
            return false;
        }
        b.hoarse = 0.0;
        b.speak(0.8, news);
        b.stop();
        if matches!(b.perch, Perch::Ground) {
            b.mood = Mood::Down(secs);
            b.set(Pose::Down);
        } else {
            b.mood = Mood::Flees(6.0);
        }
        b.plan = None;
        news.push(News::Dust { at: b.look.at, size: 0.8 });
        self.bang(from, 45.0);
        true
    }

    /// Somebody hit a big one. It minds; false when it did so already.
    pub fn provoke(&mut self, i: usize) -> bool {
        let b = &mut self.list[i];
        let calm = matches!(b.mood, Mood::Calm | Mood::Warns(_)) && b.stray.is_none_or(|s| s.shy < 4.0);
        if calm {
            b.plan = None;
            // One that is out, or too small to be brave, goes home.
            match &mut b.stray {
                Some(stray) => (stray.shy, stray.mine) = (8.0, false),
                None if b.look.size < 0.8 => b.mood = Mood::Flees(5.0),
                // A moment to think better of it.
                None => b.mood = Mood::Warns(1.0),
            }
        }
        calm
    }

    /// The animal under or before a vehicle that drives into it.
    pub fn under(&self, at: Vec2, way: Vec2, half: Vec3) -> Option<usize> {
        self.list.iter().position(|b| {
            let d = b.place() - at;
            let (side, along) = (d.dot(crate::left(way)).abs(), d.dot(way));
            let near = side < half.x + b.girth() * 0.8 && along > -half.z && along < half.z + b.girth() + 0.35;
            near && b.kind() != Kind::Snake && b.perch == Perch::Ground && !matches!(b.mood, Mood::Down(_))
        })
    }

    /// The first animal between two places.
    pub fn hit(&self, from: Vec3, to: Vec3) -> Option<usize> {
        let way = to - from;
        let long = way.length();
        let mut best: Option<(f32, usize)> = None;
        for (i, b) in self.list.iter().enumerate() {
            // Behind glass.
            if b.kind() == Kind::Snake || long < 0.01 {
                continue;
            }
            let high = b.kind().build().back * b.look.size;
            let middle = b.look.at + Vec3::Y * high * 0.6;
            let along = ((middle - from).dot(way) / long).clamp(0.0, long + 0.6);
            let gap = from + way / long * along - middle;
            let wide = b.girth() + (b.long() - b.girth()) * (way / long).dot(lift(crate::left(ahead(b.look.yaw)), 0.0)).abs();
            if flat(gap).length() < wide && gap.y.abs() < high * 0.65 && best.is_none_or(|x| along < x.0) {
                best = Some((along, i));
            }
        }
        best.map(|b| b.1)
    }

    // ---- every day ------------------------------------------------------------------------------------------------------

    fn lives(&mut self, i: usize, s: &Senses, choices: &mut usize, news: &mut Vec<News>) {
        let b = &self.list[i];
        if matches!(b.mood, Mood::Warns(_) | Mood::Charges(_) | Mood::Down(_)) {
            if b.kind() == Kind::Monkey {
                self.list[i].look.at.y = 0.0;
            }
            return;
        }
        if b.perch != Perch::Ground {
            self.climbs(i, s);
            return;
        }
        let (kind, pen) = (b.kind(), b.pen);
        if let Mood::Flees(_) = b.mood {
            if b.plan.is_none() {
                let from = s.hero.map_or(b.place() - ahead(b.look.yaw), |h| flat(h.at));
                self.list[i].flee(from);
            }
            self.goes(i, s, news);
            return;
        }
        // Food goes before everything.
        if self.meals[pen] > 0.0 && kind != Kind::Snake {
            self.eats(i, s, news);
            return;
        }
        if let Some((k, t)) = self.marches_with(i) {
            self.walks_along(i, k, t);
            self.settle(i, news);
            return;
        }
        // The tiger walks where one stands.
        if kind == Kind::Tiger
            && !is_night(s.hour)
            && s.rain < 0.35
            && let Some(h) = s.hero.filter(|h| h.on_foot && !h.busy)
        {
            let p = &PENS[pen];
            let own = p.own(flat(h.at));
            if own.x.abs() < p.wide() / 2.0 + 2.0 && (-7.0..0.2).contains(&own.y) {
                let to = p.at(own.x, p.brink() + 1.5);
                let b = &mut self.list[i];
                (b.plan, b.left) = (None, 1.5);
                b.set(Pose::Stand);
                if b.place().distance(to) < 1.3 {
                    b.stop();
                    b.look.yaw += turn(b.look.yaw, p.yaw()).clamp(-1.6 * DT, 1.6 * DT);
                } else {
                    let speed = if b.place().distance(to) > 9.0 { 3.4 } else { 1.5 };
                    b.travel(to, speed);
                }
                self.settle(i, news);
                return;
            }
        }
        if self.list[i].plan.is_some() {
            self.goes(i, s, news);
            return;
        }
        let b = &mut self.list[i];
        b.left -= DT;
        if kind == Kind::Lion && is_dusk(s.hour) && matches!(b.look.pose, Pose::Sleep | Pose::Sprawl) {
            // It is time.
            b.left = b.left.min(1.0);
        }
        b.stop();
        if let Some(face) = b.face {
            let quick = b.kind().build().quick;
            b.look.yaw += turn(b.look.yaw, face).clamp(-quick * DT, quick * DT);
        }
        if b.look.pose == Pose::Shower {
            // Over the head, as the picture has it.
            let phase = |t: f32| ((t + f32::from(b.look.coat) * 1.7 + b.look.size * 40.0) * 0.8).rem_euclid(TAU);
            if phase(s.time) >= 2.6 && phase(s.time - DT) < 2.6 {
                let at = b.look.at + Vec3::Y * 2.9 * b.look.size + lift(ahead(b.look.yaw) * 0.4, 0.0);
                news.push(News::Splash { at, size: 0.9 });
                news.push(News::Sound { name: "splash", at, volume: 0.35, pitch: 1.3 });
            }
        }
        self.settle(i, news);
        if self.list[i].left <= 0.0 && *choices > 0 {
            *choices -= 1;
            self.choose(i, s);
        }
    }

    /// Goes on with its plan, and does what it came for.
    fn goes(&mut self, i: usize, _s: &Senses, news: &mut Vec<News>) {
        let b = &mut self.list[i];
        let Some(mut plan) = b.plan else { return };
        b.left -= DT;
        let swims = b.wet && b.kind().swims();
        let here = plan.via.is_none() && b.place().distance(plan.goal) < 0.18;
        if !here {
            b.set(if swims { Pose::Swim } else { Pose::Stand });
        }
        let speed = if swims { strokes(b.kind()).max(plan.speed * 0.5) } else { plan.speed };
        let there = if here {
            true
        } else if let Some(via) = plan.via {
            if b.travel(via, speed) {
                plan.via = None;
                b.plan = Some(plan);
            }
            false
        } else {
            b.travel(plan.goal, speed)
        };
        // Whoever is held up on the way does it here.
        if there || b.left < 0.0 {
            b.stop();
            b.plan = None;
            if matches!(b.mood, Mood::Flees(_)) {
                b.set(Pose::Stand);
                (b.mood, b.left) = (Mood::Calm, 2.0);
            } else if let Some(pole) = plan.pole.filter(|_| there) {
                b.perch = Perch::Climbs { pole, high: 0.1, up: true };
            } else {
                (b.face, b.left) = (plan.face, plan.secs);
                b.set(match plan.pose {
                    // On land nobody swims.
                    Pose::Swim if !b.wet => Pose::Stand,
                    p => p,
                });
                if plan.pose == Pose::Call && b.kind() != Kind::Crocodile {
                    b.speak(1.0, news);
                }
            }
        }
        self.settle(i, news);
    }

    /// Keeps it in its pen, in or out of the water, and at the right height.
    fn settle(&mut self, i: usize, news: &mut Vec<News>) {
        let b = &mut self.list[i];
        let (kind, pen) = (b.kind(), &PENS[b.pen]);
        if kind == Kind::Snake {
            let c = CASES[b.kin % 4];
            let own = pen.own(b.place());
            let p = pen.at(own.x.clamp(c.0 - c.2 + 0.35, c.0 + c.2 - 0.35), own.y.clamp(c.1 - c.3 + 0.5, c.1 + c.3 - 0.5));
            b.look.at = lift(p, CASE_FLOOR);
            b.look.ground = Some(CASE_FLOOR);
            return;
        }
        let mut p = pen.keep(b.place(), b.girth());
        let mut ring = pen.ring(p);
        let deep = draught(kind);
        if ring < 1.06
            && deep.is_none()
            && let Some((at, _)) = pen.pool
        {
            let own = pen.own(p) - at;
            let out = own / ring.max(0.01) * 1.06;
            p = pen.at(at.x + out.x, at.y + out.y);
            // Not across the water: round it.
            ring = 1.06;
        }
        let wet = ring < 0.97;
        if wet && !b.wet && b.look.speed > 0.35 && kind != Kind::Flamingo && kind != Kind::Rhino {
            let size = (b.girth() * 1.4).clamp(0.3, 1.2);
            news.push(News::Splash { at: lift(p, 0.1), size });
            news.push(News::Sound { name: "splash", at: lift(p, 0.1), volume: 0.25 + 0.4 * size, pitch: 1.4 - 0.4 * size });
        }
        b.wet = wet;
        let mut y = if wet { -deep.unwrap_or(0.0) * b.look.size * ((0.97 - ring) / 0.12).clamp(0.0, 1.0) } else { 0.0 };
        if kind == Kind::Seal && pen.own(p).distance(v(SEAL_ROCK.0, SEAL_ROCK.1)) < 1.5 {
            y = SEAL_ROCK.2;
        }
        let ground = if y > 0.0 { Some(y) } else { (!wet).then_some(0.0) };
        let y = toward(b.look.at.y, y, 1.6 * DT);
        b.look.at = lift(p, y);
        b.look.ground = ground;
    }

    /// What next?
    fn choose(&mut self, i: usize, s: &Senses) {
        let (kind, n) = (self.list[i].kind(), self.list[i].pen);
        let pen = &PENS[n];
        let luck = &mut self.luck;
        if is_night(s.hour) {
            let at = match kind {
                Kind::Hippo | Kind::Crocodile | Kind::Flamingo => Where::Pool,
                Kind::Seal => Where::Bank,
                Kind::Snake => Where::Here,
                _ => Where::Shed,
            };
            let pose = match kind {
                Kind::Hippo | Kind::Crocodile => Pose::Swim,
                Kind::Tortoise => Pose::Tuck,
                _ => Pose::Sleep,
            };
            let secs = luck.between(60.0, 120.0);
            // Whoever sleeps already does not move for it.
            let at = if self.list[i].look.pose == pose { Where::Here } else { at };
            self.wants(i, Habit(pose, at, secs, secs, 1.0));
            return;
        }
        if s.rain > 0.35 && !kind.likes_rain() && pen.shed.is_some() {
            let pose = if luck.unit() < 0.5 { Pose::Lie } else { Pose::Stand };
            let there = pen.shed.is_some_and(|(at, w, _)| {
                let d = pen.own(self.list[i].place()) - at;
                d.x.abs() < w / 2.0 && d.y.abs() < SHED_DEEP / 2.0
            });
            self.wants(i, Habit(pose, if there { Where::Here } else { Where::Shed }, 15.0, 30.0, 1.0));
            return;
        }
        if kind == Kind::Lion && is_dusk(s.hour) {
            // Once more, for the whole district.
            let called = self.list[i].look.pose == Pose::Call;
            let habit =
                if called { Habit(Pose::Stand, Where::Here, 8.0, 14.0, 1.0) } else { Habit(Pose::Call, Where::Rock, 3.6, 4.2, 1.0) };
            self.wants(i, habit);
            return;
        }
        // Somebody at the rail is worth a look.
        if let Some(h) = s.hero.filter(|h| h.on_foot && !h.busy)
            && matches!(kind, Kind::Giraffe | Kind::Elephant | Kind::Lioness | Kind::Ostrich | Kind::Seal)
        {
            let own = pen.own(flat(h.at));
            if own.x.abs() < pen.wide() / 2.0 && (-4.5..0.3).contains(&own.y) && luck.unit() < if h.bucket { 0.95 } else { 0.55 } {
                let pose = match kind {
                    Kind::Giraffe | Kind::Elephant => Pose::Stoop,
                    Kind::Lioness => Pose::Sit,
                    Kind::Seal => Pose::Clap,
                    _ => Pose::Stand,
                };
                let b = &mut self.list[i];
                let along = own.x + (b.slot as f32 - 1.0) * 2.2 * b.girth().max(0.6);
                let goal = pen.keep(pen.at(along, pen.brink() + b.girth() + b.long() * 0.5), b.girth());
                b.plan = Some(Plan {
                    goal,
                    via: None,
                    speed: kind.build().walk * 1.15,
                    pose,
                    face: Some(yaw_of(flat(h.at) - goal)),
                    secs: luck.between(7.0, 13.0),
                    pole: None,
                });
                b.left = 45.0;
                return;
            }
        }
        if kind == Kind::Monkey && luck.unit() < 0.55 {
            let pole = luck.below(POLES.len());
            let foot = pen.at(POLES[pole].0, POLES[pole].1);
            let b = &mut self.list[i];
            let near = foot + (b.place() - foot).normalize_or(Vec2::X) * 0.3;
            let speed = kind.build().run * 0.6;
            b.plan = Some(Plan { goal: near, via: None, speed, pose: Pose::Stand, face: None, secs: 1.0, pole: Some(pole) });
            b.left = 25.0;
            return;
        }
        // The small ones stay with the big ones.
        if self.list[i].look.size < 0.8 && luck.unit() < 0.6 {
            self.wants(i, Habit(Pose::Stand, Where::Herd, 4.0, 10.0, 1.0));
            return;
        }
        let all = habits(kind);
        let mut roll = luck.unit() * all.iter().map(|h| h.4).sum::<f32>();
        let mut pick = &all[0];
        for h in all {
            pick = h;
            roll -= h.4;
            if roll < 0.0 {
                break;
            }
        }
        self.wants(i, Habit(pick.0, pick.1, pick.2, pick.3, pick.4));
    }

    /// Makes a plan of a habit.
    fn wants(&mut self, i: usize, Habit(pose, at, low, high, _): Habit) {
        let secs = self.luck.between(low, high);
        let luck = &mut self.luck;
        let b = &self.list[i];
        let (kind, pen, girth, long) = (b.kind(), &PENS[b.pen], b.girth(), b.long());
        let build = kind.build();
        let mut speed = build.walk;
        let (mut via, mut face) = (None, None);
        let around = |luck: &mut Luck| pen.at(luck.between(-0.44, 0.44) * pen.wide(), luck.between(pen.brink() + 1.0, pen.deep() * 0.78));
        let edge = |luck: &mut Luck| pen.pool.map(|(at, radii)| (at, radii, luck.between(0.0, TAU)));
        let mut mate = None;
        let goal = match at {
            Where::Here => b.place(),
            Where::Roam if kind == Kind::Snake => {
                let c = CASES[b.kin % 4];
                pen.at(c.0 + luck.between(-0.6, 0.6) * c.2, c.1 + luck.between(-0.8, 0.8) * c.3)
            }
            Where::Roam => {
                // Not from one end to the other every time.
                let to = around(luck);
                b.place() + (to - b.place()).clamp_length_max(24.0)
            }
            Where::Dash => {
                speed = build.run * 0.7;
                around(luck)
            }
            Where::Rail | Where::Back => {
                face = Some(pen.yaw() + if at == Where::Back { PI } else { luck.between(-0.3, 0.3) });
                pen.at(luck.between(-0.4, 0.4) * pen.wide(), pen.brink() + girth + long * 0.5 + luck.between(0.2, 1.6))
            }
            Where::Bank | Where::Pool => match edge(luck) {
                Some((middle, radii, a)) => {
                    let way = v(a.cos(), a.sin());
                    let own = if at == Where::Pool {
                        middle + way * radii * luck.between(0.1, 0.72)
                    } else {
                        // Its head over the water.
                        middle + way * (radii + long * 0.75 + 0.25)
                    };
                    let to = pen.at(own.x, own.y);
                    if at == Where::Bank && !matches!(pose, Pose::Lie | Pose::Sleep) {
                        face = Some(yaw_of(pen.at(middle.x, middle.y) - to));
                    }
                    to
                }
                None => around(luck),
            },
            Where::Tree | Where::Bark if !pen.trees.is_empty() => {
                // The giraffes have a rack as well.
                let rack = kind == Kind::Giraffe && luck.unit() < 0.5;
                let t = if rack { RACK } else { pen.trees[luck.below(pen.trees.len())] };
                let trunk = pen.at(t.0, t.1);
                let way = (b.place() - trunk).normalize_or(pen.front.way());
                let (gap, turned) = if at == Where::Bark { (0.8, 0.0) } else { (0.5 + long, PI) };
                face = (at == Where::Bark || pose == Pose::Browse).then(|| yaw_of(way) + turned);
                trunk + way * gap
            }
            Where::Post if !pen.rocks.is_empty() => {
                let post = pen.at(pen.rocks[0].0 - 6.0, pen.rocks[0].1);
                let way = (b.place() - post).normalize_or(pen.front.way());
                face = Some(yaw_of(-way));
                post + way * (long + 0.5)
            }
            Where::Rock if kind == Kind::Seal => pen.at(SEAL_ROCK.0, SEAL_ROCK.1),
            Where::Rock if !pen.rocks.is_empty() => {
                let r = pen.rocks[0];
                let along = (b.slot as f32 - 1.0) * 2.6;
                face = (pose == Pose::Call).then(|| pen.yaw());
                pen.at(r.0 + along, r.1 - r.2 - girth - 0.5)
            }
            Where::Shed => match pen.shed {
                Some((middle, w, _)) => {
                    let all: usize = pen.kinds.iter().map(|k| k.1).sum();
                    let x = middle.x + ((b.slot as f32 + 0.5) / all as f32 - 0.5) * (w - 2.0 * girth - 0.6);
                    via = Some(pen.at(x, middle.y - SHED_DEEP / 2.0 - girth - 0.6));
                    face = Some(pen.yaw());
                    speed *= 1.3;
                    pen.at(x, middle.y + if b.slot.is_multiple_of(2) { 0.6 } else { -0.6 })
                }
                None => around(luck),
            },
            Where::Herd | Where::Mate => {
                let ours = |o: &&Beast| o.pen == b.pen && o.kind() == kind && o.stray.is_none();
                if at == Where::Mate {
                    let free = |o: &&Beast| ours(o) && o.slot != b.slot && o.look.size > 0.8 && o.mood == Mood::Calm;
                    mate = self.list.iter().position(|o| free(&o)).filter(|_| b.look.size > 0.8);
                }
                match mate {
                    Some(m) => b.place().midpoint(self.list[m].place()),
                    None => {
                        let first = self.list.iter().find(ours).map_or(b.place(), Beast::place);
                        first + v(luck.between(-1.0, 1.0), luck.between(-1.0, 1.0)) * (3.0 + 2.0 * girth)
                    }
                }
            }
            _ => around(luck),
        };
        let plan = |goal: Vec2, face: Option<f32>, speed: f32| Plan { goal, via, speed, pose, face, secs, pole: None };
        if let Some(m) = mate {
            // Face to face.
            let way = (self.list[m].place() - goal).normalize_or(Vec2::X) * 0.62;
            for (k, w) in [(i, -way), (m, way)] {
                let to = pen.keep(goal + w, girth);
                let b = &mut self.list[k];
                (b.plan, b.left) = (Some(plan(to, Some(yaw_of(-w)), build.walk * 1.4)), 20.0);
            }
            return;
        }
        let b = &mut self.list[i];
        // The rock and the shed are their own; everything else is moved to where one can stand.
        let goal = if at == Where::Here { goal } else { pen.keep(goal, girth) };
        b.plan = Some(plan(goal, face, speed));
        // Long enough for the way there.
        b.left = 6.0 + 1.6 * b.place().distance(goal) / speed.max(0.05);
        if kind == Kind::Tortoise {
            b.left = b.left.min(60.0);
        }
    }

    /// They come to the food, each to its own place.
    fn eats(&mut self, i: usize, s: &Senses, news: &mut Vec<News>) {
        let left = self.meals[self.list[i].pen];
        let b = &mut self.list[i];
        let pen = &PENS[b.pen];
        let kind = b.kind();
        let goal = plate(b.pen, b.slot, b.girth(), b.long());
        b.plan = None;
        // The last seconds are for looking whether there is more.
        b.left = 1.0;
        b.face = Some(pen.yaw());
        let swims = b.wet && kind.swims();
        // Whoever is close stays there, and is not pushed about by the others.
        let settled = b.look.speed == 0.0 && b.place().distance(goal) < 1.0;
        let speed = if swims { strokes(kind) * 1.3 } else { (kind.build().walk * 1.8).min(kind.build().run * 0.6) };
        if !settled && !b.travel(goal, speed) {
            b.set(if swims { Pose::Swim } else { Pose::Stand });
        } else {
            b.stop();
            b.look.yaw += turn(b.look.yaw, pen.yaw()).clamp(-2.0 * DT, 2.0 * DT);
            // In turns, not all at once.
            let beat = ((s.time + b.slot as f32 * 1.7) / 4.0).fract();
            let pose = match kind {
                Kind::Seal if beat < 0.65 => Pose::Clap,
                Kind::Seal => Pose::Eat,
                Kind::Penguin if swims => Pose::Swim,
                Kind::Penguin if beat < 0.7 => Pose::Browse,
                Kind::Penguin => Pose::Call,
                // The mouth open, for the melon.
                Kind::Hippo if beat < 0.6 => Pose::Call,
                Kind::Giraffe => Pose::Stoop,
                Kind::Monkey | Kind::Gorilla | Kind::Bear => Pose::Eat,
                Kind::Elephant if beat < 0.2 && left > 8.0 => Pose::Stoop,
                _ => Pose::Graze,
            };
            if matches!(kind, Kind::Seal | Kind::Penguin) && beat < 0.02 {
                b.speak(0.7, news);
            }
            b.set(pose);
        }
        self.settle(i, news);
    }

    // ---- marches --------------------------------------------------------------------------------------------------------

    fn march(&mut self, s: &Senses) {
        for (k, p) in PARADES.iter().enumerate() {
            let stopped = is_night(s.hour) || self.meals[p.pen] > 0.0 || s.rain > 0.35 && !p.kind.likes_rain();
            if let Some(t) = &mut self.marches[k] {
                *t += DT;
                let last = PENS[p.pen].kinds.iter().find(|q| q.0 == p.kind).map_or(1, |q| q.1).div_ceil(p.abreast);
                if stopped || *t > LINES_UP + (p.long() + p.gap * last as f32) / p.speed + 1.0 {
                    self.marches[k] = None;
                    self.waits[k] = self.luck.between(p.every.0, p.every.1);
                }
            } else {
                self.waits[k] -= DT;
                if self.waits[k] <= 0.0 && !stopped {
                    self.marches[k] = Some(0.0);
                }
            }
        }
    }

    fn marches_with(&self, i: usize) -> Option<(usize, f32)> {
        let b = &self.list[i];
        let k = PARADES.iter().position(|p| p.pen == b.pen && p.kind == b.kind())?;
        let p = &PARADES[k];
        let t = self.marches[k].filter(|_| b.mood == Mood::Calm)?;
        // Whoever has arrived is free again.
        let far = (t - LINES_UP) * p.speed - p.gap * (b.kin / p.abreast) as f32;
        (far < p.long()).then_some((k, t))
    }

    fn walks_along(&mut self, i: usize, k: usize, t: f32) {
        let (b, p) = (&mut self.list[i], &PARADES[k]);
        let pen = &PENS[p.pen];
        let far = (t - LINES_UP).max(0.0) * p.speed - p.gap * (b.kin / p.abreast) as f32;
        let (mut at, way) = p.at(far);
        at += crate::left(way) * ((b.kin % p.abreast) as f32 - (p.abreast - 1) as f32 / 2.0) * 0.8;
        let to = pen.at(at.x, at.y);
        let off = b.place().distance(to);
        let build = b.kind().build();
        b.plan = None;
        b.left = 0.5;
        let lined = t < LINES_UP && off < 0.5;
        b.set(if b.wet && b.kind().swims() {
            Pose::Swim
        } else if t > LINES_UP {
            p.pose
        } else {
            Pose::Stand
        });
        if lined {
            b.stop();
            let to = pen.at(at.x + way.x, at.y + way.y);
            b.look.yaw += turn(b.look.yaw, yaw_of(to - b.place())).clamp(-3.0 * DT, 3.0 * DT);
        } else {
            // Behind its place it hurries, before it it waits a little.
            b.travel(to, (p.speed + (off - 0.5) * 1.2).clamp(0.0, (build.run * 0.8).max(p.speed * 1.4)));
        }
    }

    // ---- monkeys --------------------------------------------------------------------------------------------------------

    fn climbs(&mut self, i: usize, s: &Senses) {
        let pen = &PENS[MONKEYS];
        let thief = self.theft.is_some_and(|t| t.who == i);
        let hurry = self.meals[MONKEYS] > 0.0 || self.list[i].mood != Mood::Calm || is_night(s.hour) || s.rain > 0.35;
        let b = &mut self.list[i];
        let head = |p: usize| lift(pen.at(POLES[p].0, POLES[p].1), POLES[p].2);
        b.plan = None;
        match b.perch {
            Perch::Ground => {}
            Perch::Climbs { pole, high, up } => {
                let speed = if hurry || thief { 2.4 } else { 1.2 };
                let high = high + if up { speed } else { -speed } * DT;
                b.set(Pose::Climb);
                b.look.speed = speed;
                b.look.phase += speed * 5.0 * DT;
                b.look.at = lift(flat(head(pole)) - ahead(b.look.yaw) * 0.32, high.max(0.0));
                b.perch = Perch::Climbs { pole, high, up };
                if up && high > POLES[pole].2 - 0.35 {
                    b.perch = Perch::Sits(pole);
                    b.left = self.luck.between(6.0, 20.0);
                } else if !up && high <= 0.0 {
                    b.perch = Perch::Ground;
                    b.look.at.y = 0.0;
                    b.left = 0.5;
                    b.stop();
                }
            }
            Perch::Sits(pole) => {
                b.stop();
                b.look.at = head(pole) + Vec3::Y * 0.03;
                b.look.ground = Some(b.look.at.y);
                b.set(if hurry {
                    Pose::Stand
                } else if b.kin.is_multiple_of(3) {
                    Pose::Eat
                } else {
                    Pose::Sit
                });
                b.left -= DT;
                if hurry {
                    b.left = b.left.min(0.4);
                }
                if b.left <= 0.0 && !thief {
                    let ropes: Vec<usize> =
                        ROPES.iter().filter(|r| r.0 == pole || r.1 == pole).map(|r| if r.0 == pole { r.1 } else { r.0 }).collect();
                    b.perch = if !hurry && !ropes.is_empty() && self.luck.unit() < 0.65 {
                        Perch::Swings { from: pole, to: ropes[self.luck.below(ropes.len())], part: 0.0 }
                    } else {
                        Perch::Climbs { pole, high: POLES[pole].2 - 0.4, up: false }
                    };
                }
            }
            Perch::Swings { from, to, part } => {
                let (a, c) = (head(from), head(to));
                let part = part + 1.7 * DT / a.distance(c);
                b.set(Pose::Hang);
                b.look.speed = 1.7;
                b.look.phase += 1.7 * 3.0 * DT;
                b.look.yaw = yaw_of(flat(c - a));
                b.look.at = a.lerp(c, part.min(1.0));
                b.look.ground = None;
                b.perch = Perch::Swings { from, to, part };
                if part >= 1.0 {
                    b.perch = Perch::Sits(to);
                    b.left = self.luck.between(3.0, 14.0);
                }
            }
        }
        if matches!(b.perch, Perch::Climbs { .. }) {
            b.look.ground = Some(0.0);
        }
    }

    /// One of them has seen a pocket.
    fn steal(&mut self, s: &Senses, news: &mut Vec<News>) {
        self.honest -= DT;
        let pen = &PENS[MONKEYS];
        let Some(h) = s.hero.filter(|h| h.on_foot) else {
            self.theft = self.theft.filter(|t| t.has);
            return;
        };
        let own = pen.own(flat(h.at));
        match self.theft {
            None => {
                let near = own.x.abs() < pen.wide() / 2.0 - 1.0 && (-3.0..0.2).contains(&own.y);
                if !near || h.busy || h.cash < 10 || self.honest > 0.0 || is_night(s.hour) || self.meals[MONKEYS] > 0.0 {
                    return;
                }
                let place = flat(h.at);
                let free = |b: &&(usize, &Beast)| b.1.pen == MONKEYS && b.1.perch == Perch::Ground && b.1.mood == Mood::Calm;
                let all: Vec<(usize, &Beast)> = self.list.iter().enumerate().collect();
                let best = all
                    .iter()
                    .filter(free)
                    .min_by(|a, b| a.1.place().distance_squared(place).total_cmp(&b.1.place().distance_squared(place)));
                if let Some((who, _)) = best {
                    self.theft = Some(Theft { who: *who, has: false, left: 14.0 });
                }
            }
            Some(mut t) => {
                t.left -= DT;
                let speed = Kind::Monkey.build().run;
                let b = &mut self.list[t.who];
                if !t.has {
                    let there = pen.at(own.x.clamp(-pen.wide() / 2.0 + 1.0, pen.wide() / 2.0 - 1.0), pen.brink() + 0.6);
                    if t.left < 0.0 || own.y < -5.5 || b.perch != Perch::Ground || b.mood != Mood::Calm {
                        self.theft = None;
                        self.honest = 15.0;
                        return;
                    }
                    if b.place().distance(there) > 1.0 {
                        let go = Plan { goal: there, via: None, speed, pose: Pose::Rear, face: Some(pen.yaw()), secs: 0.6, pole: None };
                        (b.plan, b.left) = (Some(go), 3.0);
                    } else {
                        // At the rail, with a hand out.
                        (b.plan, b.left, b.face) = (None, 1.0, Some(pen.yaw()));
                        b.set(Pose::Rear);
                    }
                    if b.place().distance(there) < 1.1 && own.y > -2.6 {
                        news.push(News::Stole);
                        b.hoarse = 0.0;
                        b.speak(1.0, news);
                        // Up the nearest pole with it.
                        let far = |k: &usize| pen.at(POLES[*k].0, POLES[*k].1).distance(b.place());
                        let pole = (0..POLES.len()).min_by(|a, c| far(a).total_cmp(&far(c))).unwrap_or(0);
                        let foot = pen.at(POLES[pole].0, POLES[pole].1);
                        let goal = foot + (b.place() - foot).normalize_or(Vec2::X) * 0.3;
                        b.plan = Some(Plan { goal, via: None, speed, pose: Pose::Stand, face: None, secs: 1.0, pole: Some(pole) });
                        b.left = 25.0;
                        t = Theft { has: true, left: 26.0, ..t };
                    }
                    self.theft = Some(t);
                } else if t.left < 0.0 {
                    // Counted, and found to be of no use.
                    self.theft = None;
                    self.honest = 240.0;
                    news.push(News::Returned);
                    b.hoarse = 0.0;
                    b.speak(1.0, news);
                } else {
                    self.theft = Some(t);
                }
            }
        }
    }

    // ---- out ------------------------------------------------------------------------------------------------------------

    /// Whether nobody would see them vanish from their pens and stand somewhere else.
    pub fn may_go(&self, s: &Senses) -> bool {
        let goes = |b: &&Beast| OUT.iter().any(|o| (o.0, o.1) == (b.kind(), b.kin));
        OUT.iter().all(|o| s.unseen(o.2)) && self.list.iter().filter(goes).all(|b| s.unseen(b.place()))
    }
    /// The gates were open: some are out already.
    pub fn let_out(&mut self) {
        for (kind, kin, about) in OUT {
            if let Some(b) = self.list.iter_mut().find(|b| b.kind() == kind && b.kin == kin) {
                b.stray = Some(Stray { about, led: false, shy: 0.0, leg: 0, mine: false, late: false });
                b.look.at = lift(about, 0.0);
                b.look.ground = Some(0.0);
                b.was = (b.look.at, b.look.yaw, b.look.phase);
                (b.mood, b.plan, b.left, b.wet) = (Mood::Calm, None, 1.0, false);
                b.set(Pose::Stand);
            }
        }
    }
    /// The keepers take over: whoever is still out goes home, and is there as soon as nobody looks.
    pub fn recall(&mut self) {
        self.list.iter_mut().filter_map(|b| b.stray.as_mut()).for_each(|t| t.late = true);
    }
    /// The player is gone: everybody is where they belong. True when a monkey still had their money.
    pub fn forget(&mut self) -> bool {
        self.list.iter_mut().filter(|b| b.stray.is_some()).for_each(Beast::fetched);
        self.honest = 5.0;
        self.theft.take().is_some_and(|t| t.has)
    }
    pub fn strays(&self) -> impl Iterator<Item = (usize, &Beast, &Stray)> {
        self.list.iter().enumerate().filter_map(|(i, b)| Some((i, b, b.stray.as_ref()?)))
    }

    fn stroll(&mut self, i: usize, s: &Senses, news: &mut Vec<News>) {
        let b = &mut self.list[i];
        let (pen, kind, p, girth) = (&PENS[b.pen], b.kind(), b.place(), b.girth());
        let Some(mut stray) = b.stray else { return };
        let build = kind.build();
        let hurry = (build.run * 0.5).max(2.0);
        if let Mood::Down(left) = b.mood {
            b.mood = if left > 0.0 { Mood::Down(left - DT) } else { Mood::Calm };
            (stray.shy, stray.mine) = (6.0, false);
            b.stray = Some(stray);
            return;
        }
        b.mood = Mood::Calm;
        stray.shy = (stray.shy - DT).max(0.0);
        if stray.late {
            if s.unseen(p) && s.unseen(pen.gate_in()) {
                b.fetched();
                return;
            }
            stray.shy = stray.shy.max(1.0);
        }
        // A vehicle that comes near is an argument. The player's own is a good one while it is slow.
        let near = |c: &&Car| c.at.distance(p) < 7.0 + girth && c.speed.length() > 1.5;
        if s.cars.iter().any(|c| near(&c)) {
            stray.shy = stray.shy.max(3.0);
            stray.mine = s.cars.iter().filter(near).any(|c| c.mine && c.speed.length() < SLOW);
        }
        let far = s.hero.filter(|h| h.bucket && h.on_foot).map(|h| (flat(h.at).distance(p), flat(h.at)));
        let was = stray.led;
        stray.led = far.is_some_and(|(d, _)| d < if stray.led { 24.0 } else { 10.0 });
        if stray.led && !was {
            b.hoarse = b.hoarse.min(0.0);
            b.speak(0.6, news);
        }
        stray.mine |= stray.led;
        let home = p.distance(pen.gate_out());
        if stray.leg == 0 && (home < 9.0 && (stray.led || stray.shy > 0.0) || home < 2.5) {
            stray.leg = 1;
        }
        // Along the paths to somewhere: the first corner that is not here.
        let along = |to: Vec2| route(p, to, true).into_iter().find(|q| q.distance(p) > 1.6).unwrap_or(to);
        let mut pose = Pose::Stand;
        match (stray.leg, far) {
            (1, _) => {
                if b.travel(pen.gate_out(), hurry.min(3.0)) || home < 0.9 {
                    stray.leg = 2;
                }
            }
            (2, _) => {
                if b.travel(pen.gate_in(), hurry.min(3.0)) || p.distance(pen.gate_in()) < 1.0 {
                    b.stray = None;
                    (b.plan, b.left) = (None, 0.5);
                    b.speak(0.6, news);
                    news.push(News::Home(kind, stray.mine));
                    return;
                }
            }
            (_, Some((d, at))) if stray.led => {
                if d > girth + 2.3 {
                    let to = if d < 7.0 { at } else { along(at) };
                    b.travel(to, (d * 0.7).clamp(build.walk.max(1.0), hurry * 1.5));
                } else {
                    b.stop();
                    b.look.yaw += turn(b.look.yaw, yaw_of(at - p)).clamp(-2.0 * DT, 2.0 * DT);
                    pose = if kind == Kind::Penguin { Pose::Browse } else { Pose::Stoop };
                }
            }
            _ if stray.shy > 0.0 => _ = b.travel(along(pen.gate_out()), hurry),
            _ => {
                b.left -= DT;
                if let Some(plan) = b.plan {
                    if b.travel(plan.goal, build.walk) || b.left < 0.0 {
                        b.stop();
                        (b.plan, b.left) = (None, self.luck.between(4.0, 11.0));
                    }
                } else {
                    b.stop();
                    // Shop windows, verges, a policeman's hat.
                    pose = match kind {
                        Kind::Zebra | Kind::Ostrich => Pose::Graze,
                        Kind::Elephant | Kind::Giraffe => Pose::Browse,
                        _ => Pose::Stand,
                    };
                    if b.left <= 0.0 {
                        let goal = abroad(stray.about + v(self.luck.between(-9.0, 9.0), self.luck.between(-7.0, 7.0)));
                        b.plan = Some(Plan { goal, via: None, speed: build.walk, pose, face: None, secs: 0.0, pole: None });
                        b.left = 14.0;
                    }
                }
            }
        }
        if stray.led || stray.shy > 0.0 || stray.leg > 0 {
            b.plan = None;
        }
        b.set(pose);
        let mut p = b.place();
        if stray.leg == 0 {
            p = abroad(p);
        }
        p = s.solids.slide(p, girth * 0.8, 0.4, 1.5).0;
        b.look.at = lift(p, 0.0);
        b.stray = Some(stray);
    }

    /// A horn drives them; `mine` when it is the player's.
    pub fn horn(&mut self, at: Vec2, mine: bool) {
        for b in &mut self.list {
            if b.place().distance(at) < 35.0
                && let Some(stray) = &mut b.stray
            {
                (stray.shy, stray.mine) = (7.0, mine);
            }
        }
    }

    // ---- together -------------------------------------------------------------------------------------------------------

    /// Turns the head to whoever is near.
    fn watches(&mut self, i: usize, s: &Senses) {
        let b = &mut self.list[i];
        let calm = matches!(b.look.pose, Pose::Stand | Pose::Sit | Pose::Lie | Pose::Threat | Pose::OneLeg);
        let to = s.hero.map(|h| flat(h.at) - b.place()).filter(|d| calm && d.length_squared() < 200.0);
        let off = to.map_or(0.0, |d| turn(b.look.yaw, yaw_of(d)));
        let want = if off.abs() < 2.0 { off.clamp(-0.9, 0.9) } else { 0.0 };
        b.look.aside = toward(b.look.aside, want, 1.4 * DT);
    }

    /// Nobody stands in somebody else.
    fn apart(&mut self) {
        let mut from = 0;
        while from < self.list.len() {
            let pen = self.list[from].pen;
            let until = from + self.list[from..].iter().take_while(|b| b.pen == pen).count();
            for i in from..until {
                for j in i + 1..until {
                    let (a, b) = (&self.list[i], &self.list[j]);
                    let solid = |b: &Beast| b.perch == Perch::Ground && b.kind() != Kind::Snake;
                    if !solid(a) || !solid(b) || a.stray.is_some() != b.stray.is_some() {
                        continue;
                    }
                    let d = b.place() - a.place();
                    let least = (a.girth() + b.girth()) * 1.05;
                    if d.length_squared() >= least * least {
                        continue;
                    }
                    let far = d.length();
                    let push = d.normalize_or(ahead(i as f32)) * (least - far).min(1.2 * DT) / 2.0;
                    // The bigger one stays where it is.
                    let share = b.girth() / (a.girth() + b.girth());
                    self.list[i].look.at -= lift(push * 2.0 * share, 0.0);
                    self.list[j].look.at += lift(push * 2.0 * (1.0 - share), 0.0);
                }
            }
            from = until;
        }
    }

    /// The big ones near somebody, and all big ones that are out.
    pub fn bulk(&self, near: Vec2) -> Vec<(u32, Obb)> {
        let mut all: Vec<(f32, usize)> = self
            .list
            .iter()
            .enumerate()
            .filter(|(_, b)| b.kind().is_big() && !matches!(b.mood, Mood::Down(_)))
            .map(|(i, b)| (b.place().distance(near) - if b.stray.is_some() { 60.0 } else { 0.0 }, i))
            .filter(|a| a.0 < 14.0)
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.truncate(SOLID);
        let solid = |i: usize| {
            let b = &self.list[i];
            let high = b.kind().build().back * b.look.size;
            let size = Vec3::new(b.girth() * 1.7, high, b.long() * 1.7);
            Obb::new(b.look.at + Vec3::Y * high / 2.0, size, b.look.yaw, 0.0, Solid::Solid)
        };
        all.into_iter().map(|(_, i)| (i as u32, solid(i))).collect()
    }

    /// The animal nearest to the middle of a picture, of those that nothing hides. Fences and glass hide nobody.
    pub fn framed(&self, shot: &Snapped, walls: &World) -> Option<Kind> {
        let forward = shot.forward.normalize_or(Vec3::Z);
        let edge = (shot.fov * 0.5).min(0.32);
        let mut seen: Vec<(f32, &Beast)> = Vec::new();
        for b in &self.list {
            let build = b.kind().build();
            let to = b.middle() - shot.eye;
            let far = to.length();
            let angle = (to.dot(forward) / far.max(0.01)).clamp(-1.0, 1.0).acos();
            // Big enough in the picture, and not at its edge.
            let size = build.long.max(build.back) * b.look.size / far.max(0.5);
            if size > 0.035 && angle < edge {
                seen.push((angle, b));
            }
        }
        seen.sort_by(|a, b| a.0.total_cmp(&b.0));
        seen.into_iter().map(|s| s.1).find(|b| b.shows(shot.eye, walls)).map(Beast::kind)
    }

    pub fn draw(&self, shapes: &Shapes, eye: &Eye, out: &mut Batch) {
        let part = (self.rest / DT).clamp(0.0, 1.0);
        self.list.iter().for_each(|b| shapes.draw(&b.seen(part), eye, out));
    }
}

impl Beast {
    /// The middle of its body.
    pub(crate) fn middle(&self) -> Vec3 {
        self.look.at + Vec3::Y * self.kind().build().back * 0.6 * self.look.size
    }
    /// Whether the middle, the shoulder or the rump can be seen from there: a trunk or a post before it does not hide it.
    fn shows(&self, eye: Vec3, walls: &World) -> bool {
        let middle = self.middle();
        // Its own body is a solid of the game, too: the one that its middle is in.
        let own = |b: &Obb| (b.axes.transpose() * (middle - b.centre)).abs().cmple(b.half).all();
        let high = self.kind().build().back * 0.9 * self.look.size;
        let end = |part: f32| self.look.at + lift(ahead(self.look.yaw) * self.long() * part, high);
        [middle, end(0.6), end(-0.6)].into_iter().any(|to| walls.is_clear(eye, to, |b| own(b) || is_clear(b)))
    }
    /// Stands in its pen again.
    fn fetched(&mut self) {
        self.stray = None;
        self.look.at = lift(PENS[self.pen].gate_in(), 0.0);
        self.was = (self.look.at, self.look.yaw, self.look.phase);
        (self.mood, self.plan, self.left) = (Mood::Calm, None, 1.0);
    }
    /// Away from a place, as far as the pen goes.
    fn flee(&mut self, from: Vec2) {
        let pen = &PENS[self.pen];
        let half = pen.wide() / 2.0 - self.girth() - 1.0;
        let corners = [(-half, pen.brink() + 3.0), (half, pen.brink() + 3.0), (-half, pen.deep() * 0.8), (half, pen.deep() * 0.8)];
        let score = |p: &Vec2| p.distance(from) - 0.4 * p.distance(self.place());
        let best = corners.map(|c| pen.at(c.0, c.1)).into_iter().max_by(|a, b| score(a).total_cmp(&score(b)));
        let goal = pen.keep(best.unwrap_or(pen.table()), self.girth());
        let speed = self.kind().build().run * 0.85;
        self.plan = Some(Plan { goal, via: None, speed, pose: Pose::Stand, face: None, secs: 2.0, pole: None });
        self.left = 9.0;
    }
}

/// Where the animal with this number eats: side by side along the front.
pub fn plate(pen: usize, slot: usize, girth: f32, long: f32) -> Vec2 {
    let p = &PENS[pen];
    let all: usize = p.kinds.iter().map(|k| k.1).sum();
    // Room for the widest of them.
    let widest = p.kinds.iter().map(|k| k.0.build().girth).fold(0.0, f32::max);
    let gap = (widest * 2.3).max(0.8).min(p.wide() * 0.8 / all as f32);
    let half = p.wide() / 2.0 - girth - 1.0;
    let along = (p.gate * 0.5 + (slot as f32 - (all as f32 - 1.0) / 2.0) * gap).clamp(-half, half);
    p.keep(p.at(along, p.brink() + girth + long * 0.6 + 0.4), girth)
}

/// Food on the ground in front of the plates.
pub fn dishes(pen: usize) -> impl Iterator<Item = (Vec3, f32)> {
    let p = &PENS[pen];
    let all: usize = p.kinds.iter().map(|k| k.1).sum();
    let half = p.wide() / 2.0 - 1.0;
    let gap = (p.wide() * 0.8 / all as f32).min(1.9);
    (0..all.min(6)).map(move |i| {
        let along = (p.gate * 0.5 + (i as f32 - (all.min(6) as f32 - 1.0) / 2.0) * gap).clamp(-half, half);
        (lift(p.at(along, p.brink() + 0.35 + 0.2 * (i % 2) as f32), 0.02), p.yaw() + i as f32 * 1.3)
    })
}
