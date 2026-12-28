//! The driving yard: a lot with cones and three things to do there in a car. Park without touching a cone, stop short of three lines,
//! and go down a lane as slowly as one can.

use crate::ramps::{AMBER, Part};
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// On the open ground south of the last street, whence one comes in. The middle of the yard, its height, and the turn from its own ways to those of the map. In its own ways x is to the right of
/// whoever comes in and -y is ahead.
pub const AT: Vec3 = Vec3::new(152.0, 0.0, 541.0);
pub const TURN: f32 = PI;
pub const HALF: Vec2 = Vec2::new(15.0, 21.0);
/// Dollars for a clean run, once a day each.
pub const PAYS: [i64; 3] = [15, 15, 10];
pub const NAMES: [&str; 3] = ["PARKING TEST", "STOP AT THE LINES", "THE SLOW LANE"];
/// Where each begins, and how near one has to be.
pub const STARTS: [Vec2; 3] = [Vec2::new(0.0, 18.2), Vec2::new(10.0, 18.2), Vec2::new(-10.0, 18.2)];
pub const REACH: f32 = 2.2;
/// Seconds for the first two.
const TIME: [f32; 2] = [60.0, 45.0];
/// The cones to weave round, and the bay behind them: its middle and half its size.
const WEAVE: [Vec2; 2] = [Vec2::new(0.0, 10.0), Vec2::new(0.0, -1.5)];
const BAY: (Vec2, Vec2) = (Vec2::new(10.6, -14.0), Vec2::new(3.5, 1.9));
const WEAVED: usize = WEAVE.len();
/// How far along the lines lie, from left to right between their cones, and how near the bumper has to come.
const LINES: [f32; 3] = [9.0, 1.0, -7.0];
const LINE: (f32, f32) = (7.6, 12.4);
pub const SHORT: f32 = 1.2;
/// The slow lane from its first to its last cones, half its width, and the seconds that win.
const LANE: (f32, f32) = (14.0, -18.0);
const GAP: f32 = 2.2;
pub const SLOW: f32 = 18.0;
/// Slower than this is standing.
const STANDS: f32 = 0.25;
const WAITS: f32 = 0.6;
const CONE: f32 = 0.17;

/// The middle of the slow lane.
fn lane(z: f32) -> f32 {
    -10.0 + 1.2 * ((LANE.0 - z) / (LANE.0 - LANE.1) * TAU).sin()
}

/// Every cone, in the yard's own ways.
pub fn cones() -> Vec<Vec2> {
    let mut out = WEAVE.to_vec();
    let (at, half) = BAY;
    for i in 0..4 {
        let x = at.x - half.x + 0.3 + i as f32 * 2.1;
        out.extend([-1.0, 1.0].map(|side| Vec2::new(x, at.y + side * (half.y + 0.15))));
    }
    out.extend([-1.0, 0.0, 1.0].map(|k| Vec2::new(at.x + half.x + 0.3, at.y + k)));
    out.extend(LINES.iter().flat_map(|z| [Vec2::new(LINE.0, *z), Vec2::new(LINE.1, *z)]));
    let steps = 8;
    for i in 0..=steps {
        let z = LANE.0 + (LANE.1 - LANE.0) * i as f32 / steps as f32;
        out.extend([-GAP, GAP].map(|side| Vec2::new(lane(z) + side, z)));
    }
    out
}

/// From the yard's own ways to the map, and back.
pub fn place(p: Vec2) -> Vec3 {
    let p = Vec2::from_angle(TURN).rotate(p);
    AT + Vec3::new(p.x, 0.0, p.y)
}
pub fn local(p: Vec3) -> Vec2 {
    Vec2::from_angle(-TURN).rotate(Vec2::new(p.x - AT.x, p.z - AT.z))
}
/// Which way a car stands on the map that looks down the yard.
pub fn yaw() -> f32 {
    PI - TURN
}

/// A car in the yard's own ways.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    pub at: Vec2,
    /// The way it looks.
    pub ahead: Vec2,
    /// Half its width and its length.
    pub half: Vec2,
    pub speed: f32,
}
impl Car {
    pub fn new(at: Vec3, yaw: f32, half: Vec3, speed: f32) -> Car {
        let (sin, cos) = yaw.sin_cos();
        Car { at: local(at), ahead: Vec2::from_angle(-TURN).rotate(Vec2::new(sin, cos)), half: Vec2::new(half.x, half.z), speed }
    }
    fn corners(&self) -> [Vec2; 4] {
        let side = self.ahead.perp();
        [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)]
            .map(|(a, s)| self.at + self.ahead * (a * self.half.y) + side * (s * self.half.x))
    }
    /// How far down the yard its foremost corner is.
    fn bumper(&self) -> f32 {
        self.corners().iter().map(|c| c.y).fold(f32::INFINITY, f32::min)
    }
    pub fn touches(&self, cone: Vec2) -> bool {
        let d = cone - self.at;
        let off = Vec2::new(d.dot(self.ahead.perp()).abs(), d.dot(self.ahead).abs()) - self.half;
        off.max(Vec2::ZERO).length() < CONE
    }
}

/// The yard's cones: which lie on the ground, and the way they fell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cones(pub Vec<(Vec2, Option<f32>)>);
impl Cones {
    pub fn standing() -> Cones {
        Cones(cones().into_iter().map(|c| (c, None)).collect())
    }
    /// Those that a car knocks over just now.
    pub fn knocked(&mut self, car: &Car) -> usize {
        let mut n = 0;
        for (at, fell) in self.0.iter_mut().filter(|c| c.1.is_none()) {
            if car.touches(*at) {
                let away = (*at - car.at).normalize_or(car.ahead);
                let way = Vec2::from_angle(TURN).rotate((away + car.ahead * car.speed.signum()).normalize_or(away));
                // It rolls as far as it was hit.
                *at += Vec2::from_angle(-TURN).rotate(way) * (0.4 + 0.08 * car.speed.abs()).min(1.6);
                *fell = Some(way.x.atan2(way.y));
                n += 1;
            }
        }
        n
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// Past this cone, or still before this line.
    Good(usize),
    /// Done: seconds, or for the lines the centimetres left over. And whether it was good enough.
    Done(f32, bool),
    Failed(&'static str),
}

/// One of the three that is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Go {
    pub which: usize,
    pub seconds: f32,
    /// Cones or lines that are behind one.
    pub step: usize,
    /// Seconds that the car has been standing.
    still: f32,
    /// On which side it went round the last cone.
    side: f32,
    /// The gaps before the lines so far.
    short: f32,
    was: Vec2,
}
impl Go {
    pub fn new(which: usize, car: &Car) -> Go {
        Go { which, seconds: 0.0, step: 0, still: 0.0, side: 0.0, short: 0.0, was: car.at }
    }
    /// The seconds that are left, where they count.
    pub fn left(&self) -> Option<f32> {
        TIME.get(self.which).map(|t| (t - self.seconds).max(0.0))
    }
    /// What to do now.
    pub fn text(&self) -> String {
        match (self.which, self.step) {
            (0, WEAVED) => format!("STAND STILL IN THE BAY ON THE RIGHT · {:.0}", self.left().unwrap_or(0.0)),
            (0, n) => format!("WEAVE ROUND CONE {} OF {WEAVED} · {:.0}", n + 1, self.left().unwrap_or(0.0)),
            (1, n) => format!("STOP RIGHT BEFORE LINE {} OF 3 · {:.0}", n + 1, self.left().unwrap_or(0.0)),
            (_, 0) => "INTO THE LANE BETWEEN THE CONES".into(),
            _ => format!("AS SLOW AS YOU CAN, BUT DO NOT STOP · {:.1}", self.seconds),
        }
    }

    pub fn step(&mut self, car: &Car, hit: usize, dt: f32) -> Option<News> {
        let was = std::mem::replace(&mut self.was, car.at);
        if hit > 0 {
            return Some(News::Failed("YOU HIT A CONE"));
        }
        if (car.at.abs() - HALF).max_element() > 3.0 {
            return Some(News::Failed("YOU LEFT THE YARD"));
        }
        // In the lane the time begins with its first cones.
        if self.which != 2 || self.step > 0 {
            self.seconds += dt;
        }
        if self.left() == Some(0.0) {
            return Some(News::Failed("OUT OF TIME"));
        }
        self.still = if car.speed.abs() < STANDS { self.still + dt } else { 0.0 };
        let passed = |z: f32| was.y > z && car.at.y <= z;
        match self.which {
            0 => {
                if let Some(cone) = WEAVE.get(self.step) {
                    if passed(cone.y) {
                        let side = (car.at.x - cone.x).signum();
                        if side == self.side || (car.at.x - cone.x).abs() > 5.0 {
                            return Some(News::Failed("ONE CONE ON THE LEFT, THE NEXT ON THE RIGHT"));
                        }
                        (self.side, self.step) = (side, self.step + 1);
                        return Some(News::Good(self.step));
                    }
                    return None;
                }
                let inside = car.corners().iter().all(|c| (*c - BAY.0).abs().cmple(BAY.1 + 0.05).all());
                (inside && self.still > WAITS).then_some(News::Done(self.seconds, true))
            }
            1 => {
                let gap = car.bumper() - LINES[self.step];
                if gap < 0.0 {
                    return Some(News::Failed("OVER THE LINE"));
                }
                if gap > SHORT || self.still < WAITS {
                    return None;
                }
                self.still = 0.0;
                self.short += gap;
                self.step += 1;
                Some(if self.step == LINES.len() { News::Done((self.short * 100.0).round(), true) } else { News::Good(self.step) })
            }
            _ => {
                let inside = (LANE.1..LANE.0).contains(&car.at.y);
                if self.step == 0 {
                    if inside && was.y > LANE.0 {
                        self.step = 1;
                        return Some(News::Good(1));
                    }
                    return None;
                }
                if self.still > WAITS {
                    return Some(News::Failed("YOU STOPPED"));
                }
                if car.at.y <= LANE.1 {
                    return Some(News::Done(self.seconds, self.seconds >= SLOW));
                }
                ((car.at.x - lane(car.at.y)).abs() > GAP + 1.0 || !inside).then_some(News::Failed("YOU LEFT THE LANE"))
            }
        }
    }
}

/// How well one did it best, as one reads it.
pub fn told(which: usize, best: f32) -> String {
    match which {
        1 => format!("{best:.0} CM"),
        _ => format!("{best:.1} S"),
    }
}
/// Whether the first is better than the second.
pub fn better(which: usize, a: f32, b: f32) -> bool {
    if which == 2 { a > b } else { a < b }
}

/// The asphalt and the lines on it, a board at the way in, and two lamps, on the map.
pub fn parts() -> Vec<Part> {
    let mut out = Vec::new();
    let mut put = |p: Vec2, low: f32, size: [f32; 3], colour: u32, lamp: bool, solid: bool| {
        out.push(Part {
            centre: place(p) + Vec3::Y * (low + size[1] / 2.0),
            size: size.into(),
            yaw: -TURN,
            pitch: 0.0,
            colour,
            lamp,
            solid: solid.then_some(oc_city::collide::Kind::Solid),
        });
    };
    const WHITE: u32 = 0xe8_e6dc;
    put(Vec2::ZERO, -0.05, [HALF.x * 2.0, 0.075, HALF.y * 2.0], 0x4a_4c50, false, false);
    let mut paint = |p: Vec2, x: f32, z: f32, colour: u32| put(p, 0.0, [x, 0.035, z], colour, false, false);
    for z in LINES {
        paint(Vec2::new(10.0, z), LINE.1 - LINE.0 - 0.6, 0.18, WHITE);
    }
    let (at, half) = BAY;
    for side in [-1.0, 1.0] {
        paint(at + Vec2::Y * side * half.y, half.x * 2.0, 0.12, WHITE);
    }
    paint(at + Vec2::X * half.x, 0.12, half.y * 2.0, WHITE);
    for (i, s) in STARTS.into_iter().enumerate() {
        let colour = [0x5f_c8e8, AMBER, 0x8f_e06a][i];
        for side in [-1.0, 1.0] {
            paint(s + Vec2::X * side * 1.6, 0.14, 5.0, colour);
            paint(s + Vec2::Y * side * 2.5, 3.34, 0.14, colour);
        }
    }
    for x in [-HALF.x + 0.4, HALF.x - 0.4] {
        let post = Vec2::new(x, HALF.y - 0.4);
        put(post, 0.0, [0.14, 4.2, 0.14], 0x2a_2c30, false, true);
        put(post, 4.2, [0.4, 0.16, 0.4], AMBER, true, false);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Drives a car through these places at this speed, turning no sharper than a car does, and then stands.
    fn drive(which: usize, way: &[Vec2], speed: impl Fn(usize, &Car) -> f32) -> (Option<News>, usize) {
        let mut car = Car { at: STARTS[which], ahead: -Vec2::Y, half: Vec2::new(0.9, 2.1), speed: 0.0 };
        let (mut go, mut cones, mut to, mut good) = (Go::new(which, &car), Cones::standing(), 0, 0);
        for _ in 0..60 * 90 {
            car.speed = speed(to, &car);
            if let Some(goal) = way.get(to) {
                let turn = car.ahead.angle_to(*goal - car.at);
                let most = car.speed / 5.0 * DT;
                car.ahead = Vec2::from_angle(turn.clamp(-most, most)).rotate(car.ahead);
                if car.at.distance(*goal) < 0.5 {
                    to += 1;
                }
            }
            car.at += car.ahead * car.speed * DT;
            let hit = cones.knocked(&car);
            match go.step(&car, hit, DT) {
                Some(News::Good(_)) => good += 1,
                None => {}
                end => {
                    println!("{end:?} at {car:?}");
                    return (end, good);
                }
            }
        }
        (None, good)
    }
    fn v(x: f32, z: f32) -> Vec2 {
        Vec2::new(x, z)
    }

    #[test]
    fn a_car_goes_round_the_cones_and_into_the_bay() {
        let way = [
            v(1.9, 12.0),
            v(1.9, 9.0),
            v(-1.9, 1.0),
            v(-1.9, -4.0),
            v(-1.6, -8.0),
            v(-0.2, -11.4),
            v(3.0, -13.6),
            v(6.0, -14.0),
            v(10.6, -14.0),
        ];
        let (end, good) = drive(0, &way, |to, _| if to < 9 { 3.0 } else { 0.0 });
        assert!(matches!(end, Some(News::Done(s, true)) if s < 30.0), "{end:?} after {good}");
        // Straight ahead is a cone.
        assert_eq!(drive(0, &[v(0.0, -10.0)], |_, _| 3.0).0, Some(News::Failed("YOU HIT A CONE")));
        // Round the first and past the second on the same side.
        assert_eq!(
            drive(0, &[v(2.2, 12.0), v(2.2, -10.0)], |_, _| 3.0),
            (Some(News::Failed("ONE CONE ON THE LEFT, THE NEXT ON THE RIGHT")), 1)
        );
        assert_eq!(drive(0, &[], |_, _| 0.0).0, Some(News::Failed("OUT OF TIME")));
    }

    #[test]
    fn the_bumper_stops_short_of_each_line() {
        // Stands for a second half a metre before each.
        let stood = std::cell::RefCell::new([0.0; 3]);
        let (end, good) = drive(1, &[v(10.0, -20.0)], |_, car| {
            let mut stood = stood.borrow_mut();
            for (z, s) in LINES.into_iter().zip(stood.iter_mut()) {
                if (0.0..0.5).contains(&(car.bumper() - z)) && *s < 1.0 {
                    *s += DT;
                    return 0.0;
                }
            }
            3.0
        });
        assert!(matches!(end, Some(News::Done(cm, true)) if (100.0..151.0).contains(&cm)), "{end:?}");
        assert_eq!(good, 2);
        assert_eq!(drive(1, &[v(10.0, -20.0)], |_, _| 3.0).0, Some(News::Failed("OVER THE LINE")));
    }

    #[test]
    fn slowly_down_the_lane_without_standing() {
        let way: Vec<Vec2> = (0..=40).map(|i| 16.0 - i as f32).map(|z| v(lane(z), z)).collect();
        let (end, _) = drive(2, &way, |_, _| 1.5);
        assert!(matches!(end, Some(News::Done(s, true)) if s > 20.0), "{end:?}");
        let (end, _) = drive(2, &way, |_, _| 4.0);
        assert!(matches!(end, Some(News::Done(s, false)) if s < 10.0), "{end:?}");
        assert_eq!(drive(2, &way, |to, _| if to < 12 { 1.5 } else { 0.0 }).0, Some(News::Failed("YOU STOPPED")));
    }

    #[test]
    fn the_map_and_the_yard_agree() {
        for p in cones().into_iter().chain(STARTS) {
            assert!(local(place(p)).distance(p) < 1e-3 && p.abs().cmplt(HALF).all());
        }
        let car = Car::new(place(STARTS[1]), yaw(), Vec3::new(0.9, 0.7, 2.1), 0.0);
        assert!(car.ahead.distance(-Vec2::Y) < 1e-5 && car.at.distance(STARTS[1]) < 1e-3);
        // Whoever waits at a start touches nothing, not even in a long car.
        for s in STARTS {
            let car = Car { at: s, ahead: -Vec2::Y, half: Vec2::new(1.05, 2.8), speed: 0.0 };
            assert!(!cones().into_iter().any(|c| car.touches(c)));
        }
        let mut all = Cones::standing();
        let car = Car { at: WEAVE[0], ahead: -Vec2::Y, half: Vec2::new(0.9, 2.1), speed: 5.0 };
        assert_eq!((all.knocked(&car), all.knocked(&car)), (1, 0));
    }
}
