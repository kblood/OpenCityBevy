//! How a horse moves: gaits that follow the reins, weight in turns, breath, jumps, frights and falls. Fixed steps of [`STEP`].

use crate::{
    ahead,
    breed::{Build, Kind},
    flat, left, lift, turn, yaw_of,
};
use glam::{Vec2, Vec3};
use oc_city::collide::World;

pub const STEP: f32 = 1.0 / 60.0;
const GRAVITY: f32 = 14.0;
/// It steps up so high without jumping, and does not go down farther than this of its own will.
const STAIR: f32 = 0.5;
const DROP: f32 = 1.3;
/// The steepest bank it stands on rises so much on a metre.
const BANK: f32 = 0.75;
/// Whoever is stopped harder than this, metres a second, flies on without the horse.
pub const THROWN: f32 = 5.6;
/// A balk throws only from a good canter on.
const BALKED: f32 = 6.5;
/// Slower than this it does not jump.
const RUNUP: f32 = 2.5;
/// What it can jump is lower than this.
const HIGH: f32 = 1.42;
/// Above this fright it shies, at 1 the rider is off.
pub const SHIES: f32 = 0.5;
pub const REARS: f32 = 1.5;

/// What a rider asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reins {
    /// 0 lets it slow down by itself, small is a walk, full a gallop; below 0 it is held in, and then steps back.
    pub drive: f32,
    /// 1 left.
    pub steer: f32,
    /// Both only in the step they are asked for.
    pub jump: bool,
    pub rear: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Gait {
    #[default]
    Stand,
    Walk,
    Trot,
    Canter,
    Gallop,
}
impl Gait {
    pub fn name(self) -> &'static str {
        ["STAND", "WALK", "TROT", "CANTER", "GALLOP"][self as usize]
    }
    /// The same for each hoof: front left and right, hind left and right. A walk goes one by one, a trot crosswise, and the fast
    /// ones end on the left front leg.
    fn order(self) -> [f32; 4] {
        match self {
            Gait::Stand | Gait::Walk => [0.25, 0.75, 0.0, 0.5],
            Gait::Trot => [0.5, 0.0, 0.0, 0.5],
            Gait::Canter => [0.6, 0.3, 0.3, 0.0],
            Gait::Gallop => [0.56, 0.42, 0.12, 0.0],
        }
    }
    /// When in a stride the hooves come down.
    fn beats(self) -> &'static [f32] {
        match self {
            Gait::Stand => &[],
            Gait::Walk => &[0.0, 0.25, 0.5, 0.75],
            Gait::Trot => &[0.0, 0.5],
            Gait::Canter => &[0.0, 0.3, 0.6],
            Gait::Gallop => &[0.0, 0.12, 0.42, 0.56],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Doing {
    #[default]
    Goes,
    /// Up on the hind legs, for so many seconds more.
    Rears(f32),
    /// Lies stunned, and gets up in the last second. It never dies.
    Down(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// A hoof comes down.
    Beat,
    Leaps,
    /// Metres a second downward.
    Lands(f32),
    /// Runs into something solid.
    Bumps {
        speed: f32,
        at: Vec3,
    },
    /// Stops before a drop, water or a fence.
    Balks(f32),
    Rears,
    Bolts,
    Spent,
    /// The rider is off, with this speed.
    Throws(Vec3),
}

#[derive(Clone, Copy, Debug)]
pub struct Horse {
    pub build: Build,
    /// Between the feet.
    pub at: Vec3,
    pub yaw: f32,
    /// Forward.
    pub speed: f32,
    /// From blows and shoves.
    pub push: Vec2,
    pub up: f32,
    pub aloft: bool,
    /// What the reins have asked for so far: 1 walk, 2 trot, 3 canter, 4 gallop.
    pub level: f32,
    /// Radians a second, to the left.
    pub spin: f32,
    /// Leans to the left.
    pub lean: f32,
    /// Nose up, by the ground.
    pub pitch: f32,
    pub gait: Gait,
    /// Of the stride, 0 to 1.
    pub phase: f32,
    /// When in the stride each hoof comes down: front left and right, hind left and right. They go over to a new gait's order.
    pub order: [f32; 4],
    /// 1 while it lies on its side.
    pub lies: f32,
    /// 1 is fresh.
    pub breath: f32,
    pub spent: bool,
    pub fright: f32,
    /// Seconds it still runs, and where to.
    pub bolt: f32,
    pub away: f32,
    pub doing: Doing,
    /// A jump is asked for, for so long.
    pub(crate) wants_up: f32,
    /// How long it is held at a stand, and since when it balked or shied.
    pub(crate) held: f32,
    pub(crate) calm: f32,
}

fn toward(from: f32, to: f32, by: f32) -> f32 {
    if to > from { (from + by).min(to) } else { (from - by).max(to) }
}

/// The gait that a push of the reins asks for.
pub fn asked(drive: f32) -> f32 {
    match drive {
        d if d <= 0.05 => 0.0,
        d if d < 0.35 => 1.0,
        d if d < 0.6 => 2.0,
        d if d < 0.85 => 3.0,
        _ => 4.0,
    }
}
/// The push of the reins for a gait, for whoever does not hold a key.
pub fn drive_for(gait: Gait) -> f32 {
    [0.0, 0.2, 0.5, 0.75, 1.0][gait as usize]
}

impl Kind {
    /// Metres a second at a level between two gaits.
    pub fn speed(&self, level: f32) -> f32 {
        let l = level.clamp(0.0, 4.0);
        let i = (l as usize).min(3);
        self.pace[i] + (self.pace[i + 1] - self.pace[i]) * (l - i as f32)
    }
    /// The gait at a speed. It changes a little later than it came, so that it does not flicker.
    fn gait(&self, speed: f32, now: Gait) -> Gait {
        let mut gait = Gait::Stand;
        for (i, g) in [Gait::Walk, Gait::Trot, Gait::Canter, Gait::Gallop].into_iter().enumerate() {
            let between = if i == 0 { 0.15 } else { (self.pace[i] + self.pace[i + 1]) / 2.0 };
            if speed > between * if now >= g { 0.92 } else { 1.04 } {
                gait = g;
            }
        }
        gait
    }
    /// How long a stride is.
    pub fn stride(&self, speed: f32) -> f32 {
        (1.0 + 0.4 * speed) * self.half[2] / 1.2
    }
}
/// Something ahead that stops a horse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    /// From its middle.
    pub far: f32,
    /// Low enough to jump.
    pub low: bool,
}

impl Horse {
    pub fn new(build: Build, at: Vec3, yaw: f32) -> Horse {
        Horse {
            build,
            at,
            yaw,
            speed: 0.0,
            push: Vec2::ZERO,
            up: 0.0,
            aloft: false,
            level: 0.0,
            spin: 0.0,
            lean: 0.0,
            pitch: 0.0,
            gait: Gait::Stand,
            phase: 0.0,
            order: Gait::Walk.order(),
            lies: 0.0,
            breath: 1.0,
            spent: false,
            fright: 0.0,
            bolt: 0.0,
            away: 0.0,
            doing: Doing::Goes,
            wants_up: 0.0,
            held: 0.0,
            calm: 0.0,
        }
    }

    pub fn kind(&self) -> &'static Kind {
        self.build.kind()
    }
    pub fn velocity(&self) -> Vec3 {
        lift(ahead(self.yaw) * self.speed + self.push, self.up)
    }
    /// Half width and half length, as others run into it.
    pub fn half(&self) -> Vec2 {
        Vec2::new(self.kind().half[0], self.kind().half[2])
    }
    /// Nobody has it in hand just now.
    pub fn wild(&self) -> bool {
        self.bolt > 0.0 || self.doing != Doing::Goes
    }
    /// How far a point is from its side, on the map.
    pub fn gap(&self, p: Vec2) -> f32 {
        let (f, d, half) = (ahead(self.yaw), p - flat(self.at), self.half());
        let q = Vec2::new(d.dot(left(f)).abs(), d.dot(f).abs()) - half;
        q.max(Vec2::ZERO).length()
    }

    /// Frightens it. 1 is as much as a riding horse can bear.
    pub fn scare(&mut self, amount: f32, from: Vec2) {
        self.fright = (self.fright + amount * self.kind().nerves).min(1.4);
        let off = flat(self.at) - from;
        self.away = if off.length() > 0.3 { yaw_of(off) } else { self.yaw };
    }

    /// Knocks it over. It lies stunned for a while and is well again.
    pub fn fell(&mut self, seconds: f32, push: Vec2) {
        if !matches!(self.doing, Doing::Down(_)) {
            self.doing = Doing::Down(seconds);
            self.push = push.clamp_length_max(9.0);
            (self.speed, self.level, self.bolt, self.wants_up) = (0.0, 0.0, 0.0, 0.0);
        }
    }

    /// What stands ahead, up to a distance from its middle: something it cannot step over, and no slope.
    pub fn bar(&self, world: &World, most: f32) -> Option<Bar> {
        // Along the slope it stands on, or every hill would be a fence.
        let way = (lift(ahead(self.yaw), 0.0) * self.pitch.cos() + Vec3::Y * self.pitch.sin()).normalize();
        let far = world.sweep(self.at + Vec3::Y * 0.62, way, most, 0.09);
        if far >= most {
            return None;
        }
        // A slope is hardly lower half a metre before it.
        let hit = self.at + Vec3::Y * 0.62 + way * far;
        if hit.y - world.ground(flat(hit - way * 0.5), hit.y + 0.1, 0.0) < 0.42 {
            return None;
        }
        let over = world.sweep(self.at + Vec3::Y * HIGH, way, far + 1.4, 0.05);
        Some(Bar { far, low: over > far + 1.2 })
    }

    /// The ground under its feet, and how it slopes from tail to nose. A thin rail under one hoof is no ground.
    fn support(&self, world: &World) -> (f32, f32) {
        let (p, f) = (flat(self.at), ahead(self.yaw) * self.half().y * 0.65);
        let reach = self.at.y + if self.aloft { 0.15 } else { STAIR };
        // On a bank the ground under its nose or its tail is higher than any step. Not to find it there is to sink into the hill.
        let ends = reach + BANK * f.length();
        let [mut a, mut b, mut c] = [(p + f, ends), (p, reach), (p - f, ends)].map(|(q, reach)| world.ground(q, reach, 0.05));
        let rise = a - c;
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        if b > c {
            std::mem::swap(&mut b, &mut c);
        }
        let slope = if rise.abs() < 2.0 * BANK * f.length() { (rise / (f.length() * 2.0)).atan() } else { 0.0 };
        (a.max(b), slope)
    }

    /// Whether it refuses to go on to a place: a drop, or water.
    fn refuses(&self, world: &World, p: Vec2) -> bool {
        // Uphill the ground there is higher than here, and no drop.
        let rise = self.pitch.max(0.0).tan() * p.distance(flat(self.at));
        world.ground(p, self.at.y + STAIR + rise, 0.3) < self.at.y - DROP || world.keep_wheels(p, 0.4).distance_squared(p) > 0.04
    }

    /// One step. Without a rider nobody is thrown.
    pub fn step(&mut self, reins: &Reins, world: &World, ridden: bool, news: &mut Vec<News>) {
        let kind = self.kind();
        let mut reins = *reins;
        self.calm = (self.calm - STEP).max(0.0);

        // ---- nerves
        let reined = reins.drive < -0.05;
        let steady = if reined && ridden { 0.5 } else { 0.09 };
        let was_wild = self.fright;
        self.fright = (self.fright - steady * STEP).max(0.0);
        if self.doing == Doing::Goes && !self.aloft {
            if was_wild >= 1.0 && ridden {
                news.push(News::Rears);
                news.push(News::Throws(lift(-ahead(self.yaw) * 2.0 + left(ahead(self.yaw)) * 1.5, 2.6)));
                (self.doing, self.fright, self.bolt, self.calm) = (Doing::Rears(REARS), 0.45, 3.5, 5.0);
            } else if was_wild > SHIES && self.bolt <= 0.0 && self.calm <= 0.0 {
                if self.speed < 2.5 && ridden {
                    self.doing = Doing::Rears(REARS);
                    news.push(News::Rears);
                }
                news.push(News::Bolts);
                (self.bolt, self.calm) = (if ridden { 2.2 } else { 5.0 }, 6.0);
            }
        }
        match &mut self.doing {
            Doing::Goes => {}
            Doing::Rears(t) | Doing::Down(t) => {
                *t -= STEP;
                if *t <= 0.0 {
                    self.doing = Doing::Goes;
                }
                reins = Reins { drive: -0.3, ..Reins::default() };
            }
        }
        if self.bolt > 0.0 && self.doing == Doing::Goes {
            self.bolt -= STEP * if reined { 2.5 } else { 1.0 };
            let away = (turn(self.yaw, self.away) * 1.5).clamp(-1.0, 1.0);
            reins.steer = (away * 0.6 + reins.steer * 0.7).clamp(-1.0, 1.0);
            reins.drive = 1.0;
            self.level = self.level.max(3.2);
        }
        if reins.rear && self.speed.abs() < 1.0 && !self.aloft && self.calm <= 0.0 && self.doing == Doing::Goes {
            (self.doing, self.calm) = (Doing::Rears(REARS), 2.5);
            news.push(News::Rears);
        }

        // ---- pace
        let most = if self.spent { 2.0 } else { 4.0 };
        let wants = asked(reins.drive).min(most);
        let quick = match (wants > self.level, reins.drive < -0.05) {
            (true, _) => 1.15 * kind.push / RIDING_PUSH,
            (false, true) => 4.0,
            (false, false) => 0.9,
        };
        self.level = toward(self.level, wants, quick * STEP);
        let mut goal = kind.speed(self.level);
        self.held = if reins.drive < -0.5 && self.speed < 0.3 { self.held + STEP } else { 0.0 };
        if self.held > 0.35 {
            goal = -0.9;
        }
        // Tight turns and climbs cost speed.
        let strain = (self.spin * self.speed).abs() / kind.grip;
        goal *= 1.0 - 0.14 * ((strain - 0.6) / 0.4).clamp(0.0, 1.0);
        if self.pitch > 0.12 {
            goal *= 0.82;
        }
        if !self.aloft {
            let gain = if goal > self.speed {
                kind.push * (1.0 - 0.45 * (self.speed / kind.pace[4]).clamp(0.0, 1.0))
            } else if reined {
                6.5
            } else {
                2.6
            };
            self.speed = toward(self.speed, goal, gain * STEP);
        }
        if self.gait == Gait::Gallop {
            self.breath = (self.breath - STEP / kind.breath).max(0.0);
        } else {
            let share = if self.gait == Gait::Canter { 0.3 } else { 1.0 };
            self.breath = (self.breath + STEP * share / kind.rest).min(1.0);
        }
        if self.breath <= 0.0 && !self.spent {
            self.spent = true;
            news.push(News::Spent);
        } else if self.breath > 0.35 {
            self.spent = false;
        }

        // ---- jumps, and what is ahead
        if reins.jump {
            self.wants_up = 1.1;
        }
        self.wants_up = (self.wants_up - STEP).max(0.0);
        let runs = self.speed > 0.4 && !self.aloft && self.doing == Doing::Goes;
        if runs {
            // Where its highest point comes over the fence.
            let best = self.speed * kind.spring / GRAVITY;
            let look = (best + self.speed * 1.0).max(self.half().y + 1.0 + self.speed * 0.4);
            let bar = self.bar(world, look);
            let low = bar.is_some_and(|b| b.low);
            if self.wants_up > 0.0 && self.speed > RUNUP && bar.is_none_or(|b| b.low && b.far <= best + self.speed * STEP) {
                (self.aloft, self.up, self.wants_up) = (true, kind.spring, 0.0);
                news.push(News::Leaps);
            } else if let Some(b) = bar.filter(|_| !(low && self.wants_up > 0.0)) {
                // It is not stupid: it stops, if there is time.
                let room = b.far - self.half().y - 0.15;
                let (sight, brakes) = if b.low { (0.2, 18.0) } else { (0.35, 10.0) };
                if room < self.speed * sight {
                    if self.calm <= 0.0 && self.speed > 3.0 {
                        news.push(News::Balks(self.speed));
                        self.calm = 1.0;
                    }
                    self.speed = toward(self.speed, 0.0, brakes * STEP);
                    self.level = self.level.min(1.0);
                }
            }
            let edge = flat(self.at) + ahead(self.yaw) * (self.half().y + 0.4 + self.speed * 0.22);
            if !self.aloft && self.refuses(world, edge) {
                if self.speed > 1.5 && self.calm <= 0.0 {
                    news.push(News::Balks(self.speed));
                    self.calm = 1.0;
                    if ridden && self.speed > BALKED {
                        news.push(News::Throws(lift(ahead(self.yaw) * self.speed, 3.0)));
                        self.speed = 2.0;
                    }
                }
                self.speed = toward(self.speed, 0.0, 26.0 * STEP);
                (self.level, self.bolt) = (0.0, 0.0);
            }
        }

        // ---- turns
        let v = self.speed.abs();
        let most = kind.turn.min(kind.grip / v.max(0.1));
        let most = most * if self.aloft { 0.2 } else { 1.0 } * if v < 0.3 { 0.75 } else { 1.0 };
        let steer = if self.speed < -0.1 { -reins.steer } else { reins.steer };
        let heavy = 6.0 / (1.0 + v * 0.16);
        self.spin = toward(self.spin, if self.doing == Doing::Goes { steer * most } else { 0.0 }, heavy * STEP);
        self.yaw = turn(0.0, self.yaw + self.spin * STEP);
        let lean = (self.speed * self.spin / 9.8).atan() * 0.75;
        self.lean += (lean - self.lean) * (5.0 * STEP);

        // ---- the way
        let before = flat(self.at);
        let mut p = before + (ahead(self.yaw) * self.speed + self.push) * STEP;
        self.push *= 1.0 - 3.0 * STEP;
        if self.push.length_squared() < 0.01 {
            self.push = Vec2::ZERO;
        }
        self.keep_out(world, &mut p, ridden, news);
        let kept = world.keep_wheels(p, 0.4);
        if kept.distance_squared(p) > 1e-6 {
            p = kept;
            self.speed = self.speed.min(0.5);
        }
        if !self.aloft && self.push == Vec2::ZERO && world.ground(p, self.at.y + STAIR, 0.3) < self.at.y - DROP {
            (p, self.speed) = (before, 0.0);
        }
        (self.at.x, self.at.z) = (p.x, p.y);

        // ---- up and down
        let (floor, slope) = self.support(world);
        if self.aloft {
            self.up -= GRAVITY * STEP;
            self.at.y += self.up * STEP;
            if self.at.y <= floor && self.up <= 0.0 {
                news.push(News::Lands(-self.up));
                (self.at.y, self.up, self.aloft) = (floor, 0.0, false);
                self.speed *= 0.95;
            }
        } else if floor < self.at.y - 0.35 {
            (self.aloft, self.up) = (true, 0.0);
        } else {
            self.at.y = toward(self.at.y, floor, 4.5 * STEP);
        }
        let pitch = if self.aloft { (self.up * 0.09).clamp(-0.4, 0.42) } else { slope };
        self.pitch += (pitch - self.pitch) * (9.0 * STEP);

        // ---- the legs
        self.gait = if self.aloft { self.gait } else { kind.gait(self.speed.abs(), self.gait) };
        let down = matches!(self.doing, Doing::Down(t) if t > 1.2);
        self.lies = toward(self.lies, if down { 1.0 } else { 0.0 }, STEP * if down { 2.6 } else { 0.95 });
        for (now, to) in self.order.iter_mut().zip(self.gait.order()) {
            let by = (to - *now + 0.5).rem_euclid(1.0) - 0.5;
            *now = (*now + by.clamp(-1.4 * STEP, 1.4 * STEP)).rem_euclid(1.0);
        }
        if self.gait != Gait::Stand && !self.aloft && self.doing == Doing::Goes {
            let from = self.phase;
            let to = from + self.speed / kind.stride(v) * STEP;
            for b in self.gait.beats() {
                // Counted in both ways of going.
                if (from.max(to) - b).floor() > (from.min(to) - b).floor() {
                    news.push(News::Beat);
                }
            }
            self.phase = to.rem_euclid(1.0);
        }
    }

    /// Pushes it out of what is solid.
    fn keep_out(&mut self, world: &World, p: &mut Vec2, ridden: bool, news: &mut Vec<News>) {
        let kind = self.kind();
        let f = ahead(self.yaw);
        // In a jump the legs are drawn up, and what counts is the trunk.
        let (low, long) = if self.aloft { (0.35, 0.6) } else { (STAIR + 0.02, 1.0) };
        let half = self.half() * Vec2::new(1.0, long);
        let high = if ridden { kind.back + 0.75 } else { kind.half[1] * 2.0 };
        let mut blow: Option<(f32, Vec2, Vec2)> = None;
        for _ in 0..3 {
            let Some(c) = world.rect_contact(*p, f, half, self.at.y + low, self.at.y + high) else { break };
            *p += c.normal * (c.depth + 1e-3);
            let into = -(f * self.speed + self.push).dot(c.normal);
            if into > 0.05 && blow.is_none_or(|b| into > b.0) {
                blow = Some((into, c.normal, c.point));
            }
        }
        let Some((into, normal, point)) = blow else { return };
        let front = -f.dot(normal) * self.speed.signum();
        self.push -= normal * self.push.dot(normal).min(0.0);
        if into > 1.0 {
            news.push(News::Bumps { speed: into, at: lift(point, self.at.y + 1.0) });
        }
        if ridden && into > THROWN {
            news.push(News::Throws(lift(f * self.speed * 0.8, 3.0)));
        }
        if front > 0.6 {
            // Head on.
            (self.speed, self.level) = (0.0, self.level.min(1.0));
        } else {
            // Along the wall, with the nose turned away from it.
            self.speed *= 1.0 - front.max(0.0) * 0.25;
            self.yaw += left(f).dot(normal).signum() * 0.9 * STEP * self.speed.abs().min(4.0) * 0.5;
        }
    }
}

const RIDING_PUSH: f32 = crate::breed::RIDING.push;
