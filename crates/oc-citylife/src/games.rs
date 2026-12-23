//! Tennis, football and shots at the hoop, as plays that go on by themselves like the [volleyball](crate::volley): where the ball is,
//! who goes for it and how they hold themselves follow from the time alone. Places are in the court's frame: `x` to the left of
//! whoever looks along it, `z` ahead. The net, the middle of the pitch or the ground under the ring is at 0.

use crate::{
    hours::share,
    poses::{self, Posture},
};
use glam::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// So fast the players run.
pub const PACE: f32 = 3.6;
/// Half of what a ball falls in the first second.
const FALL: f32 = 4.905;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Game {
    Tennis,
    /// Four pass the ball round.
    Football,
    /// One shoots, the other fetches the ball.
    Hoops,
}
use Game::*;

/// A court in the city.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Court {
    pub game: Game,
    pub at: Vec2,
    /// Which way its `z` goes.
    pub yaw: f32,
    /// No two courts play the same balls.
    pub own: u64,
}

impl Court {
    pub fn place(&self, p: Vec2) -> Vec2 {
        let (sin, cos) = self.yaw.sin_cos();
        self.at + vec2(cos, -sin) * p.x + vec2(sin, cos) * p.y
    }
    /// The court's own time.
    fn time(&self, seconds: f64) -> f64 {
        seconds.max(0.0) + self.own as f64 * 7.3
    }
    /// Where a player should be now.
    pub fn stand(&self, who: u8, seconds: f64) -> Vec2 {
        self.place(place(self.game, self.own, who as usize, self.time(seconds)))
    }
    /// Which way they look.
    pub fn looks(&self, who: u8, seconds: f64) -> f32 {
        self.yaw + looks(self.game, self.own, who as usize, self.time(seconds))
    }
    /// The ball, over the ground of the court.
    pub fn ball(&self, seconds: f64) -> Vec3 {
        let ball = ball(self.game, self.own, self.time(seconds));
        let at = self.place(flat(ball));
        vec3(at.x, ball.y, at.y)
    }
    pub fn posture(&self, who: u8, seconds: f64) -> Option<Posture> {
        posture(self.game, self.own, who as usize, self.time(seconds))
    }
    /// How often the ball was hit or has met the ground so far.
    pub fn hits(&self, seconds: f64) -> u64 {
        hits(self.game, self.time(seconds))
    }
}

fn flat(p: Vec3) -> Vec2 {
    vec2(p.x, p.z)
}
/// Between -1 and 1.
fn off(own: u64, k: u64, salt: u64) -> f32 {
    share(&[43, own, k, salt]) * 2.0 - 1.0
}
/// The number of the step of `long` seconds that goes on now, and how long it has gone on.
fn step(t: f64, long: f32) -> (u64, f32) {
    let k = (t / long as f64).floor();
    (k as u64, (t - k * long as f64) as f32)
}
/// From one height to another in `long` seconds, falling freely.
fn thrown(from: f32, to: f32, t: f32, long: f32) -> f32 {
    from + (to - from) * t / long + FALL * t * (long - t)
}

/// Where somebody waits for the game to begin, and which way they look.
pub fn home(game: Game, who: usize) -> (Vec2, f32) {
    let there = |at: Vec2| (at, (-at.x).atan2(-at.y));
    match (game, who) {
        (Tennis, who) => (vec2(0.0, side(who) * BASE), if who == 0 { 0.0 } else { PI }),
        (Football, who) => there(ring(who)),
        (Hoops, 0) => there(vec2(0.0, -4.6)),
        (Hoops, _) => there(vec2(1.3, -1.4)),
    }
}
/// So many play it.
pub fn players(game: Game) -> usize {
    match game {
        Football => 4,
        Tennis | Hoops => 2,
    }
}

pub fn ball(game: Game, own: u64, t: f64) -> Vec3 {
    match game {
        Tennis => rally(own, t),
        Football => pass(own, t),
        Hoops => shot(own, t),
    }
}

pub fn place(game: Game, own: u64, who: usize, t: f64) -> Vec2 {
    match game {
        Tennis => {
            let (k, _) = step(t, STROKE);
            // Whoever has struck goes back to the middle.
            if k as usize % 2 == who { home(Tennis, who).0 } else { behind(own, k + 1) }
        }
        Football => {
            let (k, t) = step(t, PASS);
            // Whoever has just played it stays for the swing of the leg.
            let from = if t < 0.25 { k } else { k + 1 };
            let next = (from..from + ROUND.len() as u64).find(|k| kicker(own, *k) == who).unwrap_or(from);
            let (last, ball) = (kick(own, next.max(1) - 1), kick(own, next));
            ball + (ball - last).normalize_or(Vec2::Y) * 0.42
        }
        Hoops => {
            let (k, t) = step(t, SHOT);
            match who {
                0 if t < 0.5 => shoots(own, k),
                0 => shoots(own, k + 1),
                // Back under the ring before the next one comes.
                _ if t < PASSED + 0.3 => fetches(own, k),
                _ => fetches(own, k + 1),
            }
        }
    }
}

pub fn looks(game: Game, own: u64, who: usize, t: f64) -> f32 {
    let towards = |to: Vec2| {
        let d = to - place(game, own, who, t);
        d.x.atan2(d.y)
    };
    match game {
        // Over the net, or the arm with the racket would not be where the ball comes.
        Tennis => home(Tennis, who).1,
        Hoops if who == 0 && !(0.5..CAUGHT - 0.2).contains(&step(t, SHOT).1) => towards(Vec2::ZERO),
        _ => towards(flat(ball(game, own, t))),
    }
}

pub fn posture(game: Game, own: u64, who: usize, t: f64) -> Option<Posture> {
    match game {
        Tennis => {
            let (k, t) = step(t, STROKE);
            // From before the stroke until after it.
            let since = if k as usize % 2 == who { t } else { t - STROKE };
            Some(if since.abs() < SWING { poses::swinging(since / SWING) } else { poses::ready() })
        }
        Football => {
            let (k, t) = step(t, PASS);
            let since = if kicker(own, k) == who { t } else { t - PASS };
            let mine = kicker(own, k) == who || kicker(own, k + 1) == who;
            (mine && since.abs() < 0.3).then(|| poses::kicking(since / 0.3))
        }
        Hoops => {
            let (k, now) = step(t, SHOT);
            let holds = match who {
                0 => !(0.35..=CAUGHT - 0.15).contains(&now),
                _ => (HELD - 0.15..PASSED + 0.1).contains(&now),
            };
            if !holds {
                return None;
            }
            if who == 0 && now < 0.35 {
                // The arms stay up behind the ball.
                return Some(poses::holding(LOOSE, 0.2));
            }
            let ball = shot(own, t);
            let stands = if who == 0 { shoots(own, k + 1) } else { fetches(own, k) };
            let far = flat(ball).distance(stands).min(0.42);
            Some(if who == 0 && (CAUGHT..LIFTS).contains(&now) { poses::dribbling(ball.y) } else { poses::holding(ball.y, far) })
        }
    }
}

pub fn hits(game: Game, t: f64) -> u64 {
    match game {
        Tennis => step(t, STROKE).0,
        Football => step(t, PASS).0,
        Hoops => {
            let (k, t) = step(t, SHOT);
            let bounce = |i: usize| CAUGHT + (LIFTS - CAUGHT) * (i as f32 + 0.5) / BOUNCES;
            let times = [FLOOR, bounce(0), bounce(1), bounce(2)];
            k * times.len() as u64 + times.iter().filter(|b| t >= **b).count() as u64
        }
    }
}

// ---- tennis

/// Seconds from one stroke to the next.
pub const STROKE: f32 = 1.55;
/// And from the back of a swing to its middle.
const SWING: f32 = 0.42;
/// So far from the net they wait.
const BASE: f32 = 12.0;
/// The ball is so far to the right of whoever strikes it, before them, and over the ground.
pub const RACKET: Vec3 = vec3(0.95, 1.0, 0.4);

fn side(who: usize) -> f32 {
    if who == 0 { -1.0 } else { 1.0 }
}
/// Where the ball is struck.
fn stroke(own: u64, k: u64) -> Vec2 {
    vec2(off(own, k, 1) * 2.9, side(k as usize % 2) * (11.4 + 0.6 * off(own, k, 2)))
}
/// Where somebody stands for that.
fn behind(own: u64, k: u64) -> Vec2 {
    stroke(own, k) + vec2(-RACKET.x, RACKET.z) * side(k as usize % 2)
}
fn rally(own: u64, t: f64) -> Vec3 {
    let (k, t) = step(t, STROKE);
    let (a, b) = (stroke(own, k), stroke(own, k + 1));
    let p = a.lerp(b, t / STROKE);
    // It meets the ground between the lines on the other side.
    let deep = 7.2 + 0.9 * off(own, k, 3);
    let down = STROKE * (a.y.abs() + deep) / (a.y.abs() + b.y.abs());
    let y = if t < down { thrown(RACKET.y, 0.05, t, down) } else { thrown(0.05, RACKET.y, t - down, STROKE - down) };
    vec3(p.x, y, p.y)
}

// ---- football

/// Seconds from one touch to the next.
pub const PASS: f32 = 1.3;
/// Who has the ball one after the other.
const ROUND: [usize; 12] = [0, 2, 1, 3, 0, 1, 2, 3, 1, 0, 3, 2];
/// How high the middle of a ball on the ground is.
const LIES: f32 = 0.11;

fn kicker(own: u64, k: u64) -> usize {
    ROUND[((k + own) % ROUND.len() as u64) as usize]
}
fn ring(who: usize) -> Vec2 {
    Vec2::from_angle(who as f32 * TAU / 4.0 + 0.6) * 5.6
}
/// Where the touch number `k` happens. All of them drift up and down the pitch.
fn kick(own: u64, k: u64) -> Vec2 {
    let drift = k as f32 * 0.09 + own as f32;
    let middle = vec2(1.1 * (drift * 1.7).sin(), 7.0 * drift.sin());
    middle + ring(kicker(own, k)) + vec2(off(own, k, 1), off(own, k, 2)) * 1.1
}
fn pass(own: u64, t: f64) -> Vec3 {
    let (k, t) = step(t, PASS);
    // The grass slows it.
    let far = 1.0 - (1.0 - t / PASS).powf(1.5);
    let high = if (k + own).is_multiple_of(5) { FALL * t * (PASS - t) } else { 0.0 };
    let p = kick(own, k).lerp(kick(own, k + 1), if high > 0.0 { t / PASS } else { far });
    vec3(p.x, LIES + high, p.y)
}

// ---- basketball

/// Seconds from one shot to the next, and when after it the ball is at the ring, on the floor, in the hands of whoever fetches it,
/// passed on, caught, and lifted for the next shot.
pub const SHOT: f32 = 6.6;
const RING: f32 = 1.05;
const FLOOR: f32 = 1.8;
const HELD: f32 = 2.35;
const PASSED: f32 = 3.0;
const CAUGHT: f32 = 3.9;
const LIFTS: f32 = 5.6;
const BOUNCES: f32 = 3.0;
/// The ring's height, that of the ball when it is let go, and when it is held.
pub const HOOP: f32 = 3.05;
const LOOSE: f32 = 2.08;
const HOLD: f32 = 1.0;
const ROUND_BALL: f32 = 0.12;

fn shoots(own: u64, k: u64) -> Vec2 {
    let angle = 0.85 * off(own, k, 1);
    vec2(angle.sin(), -angle.cos()) * (4.6 + 0.8 * off(own, k, 2))
}
/// Whether it goes in, and to which side it goes from there.
fn scores(own: u64, k: u64) -> (bool, f32) {
    (share(&[47, own, k]) < 0.6, if off(own, k, 3) < 0.0 { -1.0 } else { 1.0 })
}
/// Where it meets the floor after the ring.
fn lands(own: u64, k: u64) -> Vec2 {
    match scores(own, k) {
        (true, side) => vec2(0.12 * side, -0.35),
        (false, side) => vec2(1.5 * side, -1.5),
    }
}
/// Where the other one stands to fetch it.
fn fetches(own: u64, k: u64) -> Vec2 {
    lands(own, k) + vec2(scores(own, k).1 * 1.15, -0.75)
}
/// In the hands of somebody at `from` who looks to `to`.
fn ahead(from: Vec2, to: Vec2, far: f32) -> Vec2 {
    from + (to - from).normalize_or(Vec2::Y) * far
}
fn shot(own: u64, t: f64) -> Vec3 {
    let (k, t) = step(t, SHOT);
    let (from, next) = (shoots(own, k), shoots(own, k + 1));
    let (fetch, land, (good, side)) = (fetches(own, k), lands(own, k), scores(own, k));
    let ring = if good { Vec2::ZERO } else { vec2(0.24 * side, -0.1) };
    let hands = ahead(fetch, land, 0.35);
    let caught = ahead(next, Vec2::ZERO, 0.35);
    // From one place to another between two of the times: how far, and since when.
    let (a, b, from_y, to_y, begins, ends) = match t {
        t if t < RING => (ahead(from, Vec2::ZERO, 0.2), ring, LOOSE, HOOP + if good { 0.0 } else { 0.12 }, 0.0, RING),
        t if t < FLOOR => (ring, land, HOOP + if good { 0.0 } else { 0.12 }, ROUND_BALL, RING, FLOOR),
        t if t < HELD => (land, hands, ROUND_BALL, HOLD, FLOOR, HELD),
        t if t < PASSED => {
            let turned = ahead(fetch, next, 0.35);
            let p = hands.lerp(turned, (t - HELD) / (PASSED - HELD));
            return vec3(p.x, HOLD, p.y);
        }
        t if t < CAUGHT => (ahead(fetch, next, 0.35), caught, HOLD, HOLD, PASSED, CAUGHT),
        t if t < LIFTS => {
            let s = (t - CAUGHT) / (LIFTS - CAUGHT);
            // Beside the feet on the right, which is to the right of the way to the ring.
            let way = (-next).normalize_or(Vec2::Y);
            let p = caught + vec2(-way.y, way.x) * 0.22 * (s * PI).sin();
            return vec3(p.x, ROUND_BALL + (HOLD - ROUND_BALL) * (s * PI * BOUNCES).cos().abs(), p.y);
        }
        t => {
            let s = ((t - LIFTS) / (SHOT - LIFTS)).clamp(0.0, 1.0);
            let s = s * s * (3.0 - 2.0 * s);
            let p = caught.lerp(ahead(next, Vec2::ZERO, 0.2), s);
            return vec3(p.x, HOLD + (LOOSE - HOLD) * s, p.y);
        }
    };
    let (now, long) = (t - begins, ends - begins);
    let p = a.lerp(b, now / long);
    vec3(p.x, thrown(from_y, to_y, now, long), p.y)
}
