//! Stunt jumps: from the lip of a ramp to a clean landing, measured by length, height and turns.

use crate::ramps::{RAMPS, SLOPE, WIDTH};
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Slower than this one only rolls off the edge, in m/s.
pub const SLOWEST: f32 = 9.0;
/// Shorter than this is not a jump.
pub const SHORTEST: f32 = 8.0;
/// The nose may point this far from where the car goes when it lands.
const STRAIGHT: f32 = 0.7;
/// No engine gains so much speed in one frame, in m/s: somebody was rammed or blown along.
const BLOWN: f32 = 2.5;
/// Seconds after that in which no ramp counts.
const DAZED: f32 = 1.0;
/// Nobody goes so much farther in one frame than their speed takes them, in metres: they were set down there.
const SET_DOWN: f32 = 6.0;
/// Seconds after landing in which nothing may go wrong.
const SETTLE: f32 = 1.0;
/// Shape a landing may cost.
const SCRATCH: f32 = 0.08;
/// Slow motion and the camera beside the jump last at most this long, in the game's own seconds, and the time runs this slowly.
pub const SHOW: f32 = 0.62;
pub const SLOW: f32 = 0.4;

/// The player's car, once a frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec2,
    /// The highest ground under it.
    pub ground: f32,
    /// How far ahead of its middle the front wheels are.
    pub nose: f32,
    pub bike: bool,
    pub shape: f32,
    /// It ran into something since the last time.
    pub hit: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Jump {
    pub ramp: usize,
    /// Metres along the ground, and the greatest height over it.
    pub far: f32,
    pub high: f32,
    /// Whole turns about the upright axis, either way.
    pub turns: f32,
}
impl Jump {
    /// `31 M FAR · 4.2 M HIGH · HALF A TURN`
    pub fn words(&self) -> String {
        let quarters = (self.turns * 4.0 + 0.2) as u32;
        let turn = match quarters {
            0 => String::new(),
            1 => " · A QUARTER TURN".into(),
            2 => " · HALF A TURN".into(),
            3 => " · THREE QUARTERS ROUND".into(),
            4..=7 => " · ONCE ROUND".into(),
            n => format!(" · {} TIMES ROUND", n / 4),
        };
        format!("{:.0} M FAR · {:.1} M HIGH{turn}", self.far, self.high)
    }
    /// Half turns that are paid for.
    pub fn halves(&self) -> i64 {
        ((self.turns * 2.0 + 0.1) as i64).min(4)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// Give the car this much speed upwards. The show begins when it is `true`.
    Launch {
        up: f32,
        show: bool,
    },
    Clean(Jump),
    Spoiled(&'static str),
}

#[derive(Clone, Copy, Debug, Default)]
struct Flown {
    jump: Jump,
    from: Vec2,
    yaw: f32,
    turned: f32,
    seconds: f32,
    shape: f32,
}
#[derive(Clone, Copy, Debug, Default)]
enum Stage {
    #[default]
    Ground,
    Air(Flown),
    /// On its wheels again, for so long.
    Down(Flown, f32),
}

/// Follows the car the player drives.
#[derive(Clone, Copy, Debug, Default)]
pub struct Watch {
    before: Option<Sample>,
    stage: Stage,
    /// Seconds in which it still goes as fast as something threw it.
    dazed: f32,
}

fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// How fast a ramp throws somebody up who leaves it at `speed`. A bike lands on its own small wheels: its rider falls off when it comes
/// down faster than 7.5 m/s, so it is thrown less high.
pub fn thrown(speed: f32, bike: bool, high: f32) -> f32 {
    // A little more than the ramp itself gives, so that it comes clear of the boards.
    let up = (speed * SLOPE + 1.0).min(9.0);
    if bike { up.min((7.2f32 * 7.2 - 2.0 * 9.81 * high).max(0.0).sqrt()) } else { up }
}

/// The ramp whose foot is ahead of the car, near enough to say its name.
pub fn ahead(at: Vec3, yaw: f32) -> Option<usize> {
    RAMPS.iter().position(|r| {
        let (along, left) = r.local(crate::flat(at));
        (-r.length() - 45.0..-r.length()).contains(&along)
            && left.abs() < 6.0
            && (at.y - r.base).abs() < 1.0
            && turn(yaw, r.yaw()).abs() < 0.7
    })
}

impl Watch {
    /// In the air after a ramp: since when, in seconds.
    pub fn flying(&self) -> Option<f32> {
        if let Stage::Air(f) = &self.stage { Some(f.seconds) } else { None }
    }
    /// The ramp that the car left.
    pub fn ramp(&self) -> Option<usize> {
        match &self.stage {
            Stage::Ground => None,
            Stage::Air(f) | Stage::Down(f, _) => Some(f.jump.ramp),
        }
    }

    pub fn step(&mut self, s: &Sample, dt: f32) -> Option<News> {
        let before = self.before.replace(*s);
        if let Some(b) = before {
            let speed = b.velocity.length().max(s.velocity.length());
            if crate::flat(b.at).distance(crate::flat(s.at)) > speed * dt * 1.5 + SET_DOWN {
                (self.stage, self.dazed) = (Stage::Ground, 0.0);
                return None;
            }
            self.dazed = if s.velocity.length() - b.velocity.length() > BLOWN { DAZED } else { (self.dazed - dt).max(0.0) };
        }
        match self.stage {
            Stage::Ground => {
                let before = before.filter(|_| self.dazed <= 0.0)?;
                let (ramp, speed) = RAMPS.iter().enumerate().find_map(|(k, r)| {
                    if r.lip.distance_squared(crate::flat(s.at)) > 64.0 {
                        return None;
                    }
                    let ((was, _), (is, left)) = (r.local(crate::flat(before.at)), r.local(crate::flat(s.at)));
                    // It is thrown when its front wheels leave the boards: a moment later its nose would drop.
                    let over = was + s.nose <= 0.0 && is + s.nose > 0.0 && left.abs() < WIDTH / 2.0 + 0.3;
                    // On springs it follows the boards a little late.
                    let up = (-0.6..0.8).contains(&(before.at.y - r.level(was)));
                    let speed = s.velocity.dot(r.ahead());
                    (over && up && speed >= SLOWEST).then_some((k, speed))
                })?;
                let r = &RAMPS[ramp];
                let jump = Jump { ramp, ..Default::default() };
                self.stage = Stage::Air(Flown { jump, from: r.lip, yaw: s.yaw, turned: 0.0, seconds: 0.0, shape: s.shape });
                Some(News::Launch { up: thrown(speed, s.bike, r.high), show: speed > 13.0 })
            }
            Stage::Air(mut f) => {
                f.seconds += dt;
                f.turned += turn(f.yaw, s.yaw);
                f.yaw = s.yaw;
                f.jump.high = f.jump.high.max(s.at.y - s.ground);
                f.jump.far = f.from.distance(crate::flat(s.at));
                f.jump.turns = f.turned.abs() / TAU;
                self.stage = Stage::Air(f);
                if s.hit {
                    return self.spoil("NOT CLEAN: YOU HIT SOMETHING");
                }
                if self.dazed > 0.0 {
                    return self.spoil("NOT CLEAN: SOMETHING PUSHED YOU");
                }
                if f.seconds > 9.0 {
                    self.stage = Stage::Ground;
                    return None;
                }
                if f.seconds < 0.2 || s.at.y - s.ground > 0.12 {
                    return None;
                }
                if f.jump.far < SHORTEST {
                    self.stage = Stage::Ground;
                    return None;
                }
                if !straight(s) {
                    return self.spoil("NOT CLEAN: YOU LANDED SIDEWAYS");
                }
                self.stage = Stage::Down(f, SETTLE);
                None
            }
            Stage::Down(f, left) => {
                if s.hit || s.shape < f.shape - SCRATCH {
                    return self.spoil("NOT CLEAN: YOU HIT SOMETHING");
                }
                if left > dt {
                    self.stage = Stage::Down(f, left - dt);
                    return None;
                }
                self.stage = Stage::Ground;
                Some(News::Clean(f.jump))
            }
        }
    }

    fn spoil(&mut self, why: &'static str) -> Option<News> {
        self.stage = Stage::Ground;
        Some(News::Spoiled(why))
    }
}

/// It goes where it points, forwards or backwards, or hardly moves.
fn straight(s: &Sample) -> bool {
    let speed = s.velocity.length();
    if speed < 3.0 {
        return true;
    }
    let off = turn(s.yaw, s.velocity.x.atan2(s.velocity.y)).abs();
    off.min(PI - off) < STRAIGHT
}
