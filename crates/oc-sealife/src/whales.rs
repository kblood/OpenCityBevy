//! Three whales far out. They go round their part of the bay whether somebody looks or not; what they do on the way (blow, dive,
//! leap) follows from a clock of their own.

use crate::{
    body::Pose,
    geo::{Luck, ahead, ease, facing, flat, lift, smooth, turn, yaw_of},
    places::{SEA, WHALES, WHALES_RADII},
    senses::{News, Senses, Told},
};
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

pub const POD: usize = 3;
/// Once round in so many seconds.
const ROUND: f32 = 640.0;
const LEAP: f32 = 3.6;
const FLUKE: f32 = 6.5;
/// They blow so often, in seconds, while they are up.
const BREATH: f32 = 6.5;
/// Heard and seen to be heard up to here.
const HEARD: f32 = 420.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Now {
    Up,
    Fluke,
    Down,
    Leap,
}

#[derive(Clone, Copy, Debug)]
pub struct Beast {
    pub now: Now,
    pub since: f32,
    pub lasts: f32,
    pub at: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub phase: f32,
    pub size: f32,
    /// Behind the first one, and beside its way.
    behind: f32,
    beside: f32,
    /// Held by an old net: lies at the surface, and the others wait.
    pub netted: bool,
}

#[derive(Clone, Debug)]
pub struct Pod {
    /// Where they are on their way round, in radians.
    pub angle: f32,
    pub beasts: [Beast; POD],
    song: f32,
    luck: Luck,
}

/// A place on their way, and the way it goes there.
pub fn track(angle: f32) -> (Vec2, Vec2) {
    let (s, c) = angle.sin_cos();
    (WHALES + Vec2::new(c, s) * WHALES_RADII, (Vec2::new(-s, c) * WHALES_RADII).normalize())
}

impl Pod {
    pub fn new(mut luck: Luck) -> Pod {
        let beast = |size: f32, behind: f32, beside: f32, since: f32| Beast {
            now: Now::Up,
            since,
            lasts: 27.0,
            at: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            phase: since,
            size,
            behind,
            beside,
            netted: false,
        };
        let beasts = [beast(12.5, 0.0, 0.0, 2.0), beast(11.0, 0.05, 9.0, 14.0), beast(7.5, 0.062, -8.0, 8.0)];
        let mut pod = Pod { angle: luck.between(0.0, TAU), beasts, song: 12.0, luck };
        for b in &mut pod.beasts {
            let (at, way) = track(pod.angle - b.behind);
            (b.at, b.yaw) = (lift(at + way.perp() * b.beside, SEA - 3.0), yaw_of(way));
        }
        pod
    }
    pub fn middle(&self) -> Vec2 {
        self.beasts.iter().map(|b| flat(b.at)).sum::<Vec2>() / POD as f32
    }
    /// Where a boat can lie and see them all from near: always on the city's side, so that it never has to cross their way.
    pub fn view(&self) -> Vec2 {
        track(self.angle + 0.03).0 - Vec2::X * 32.0
    }
    /// The way they swim, in metres a second.
    pub fn drift(&self) -> Vec2 {
        if self.netted().is_some() { Vec2::ZERO } else { (track(self.angle + 0.01).0 - track(self.angle - 0.01).0) / 0.02 * TAU / ROUND }
    }
    pub fn netted(&self) -> Option<&Beast> {
        self.beasts.iter().find(|b| b.netted)
    }
    pub fn catch(&mut self, netted: bool) {
        self.beasts[POD - 1].netted = netted;
        let b = &mut self.beasts[POD - 1];
        (b.now, b.since, b.lasts) = if netted { (Now::Up, 0.0, 27.0) } else { (Now::Down, 0.0, 12.0) };
    }

    /// Cheap when nobody is near: then only the numbers go on.
    pub fn step(&mut self, s: &Senses, dt: f32, told: &mut Told) {
        let waits = self.netted().is_some();
        if !waits {
            self.angle = (self.angle + TAU / ROUND * dt).rem_euclid(TAU);
        }
        let away = s.away(self.middle());
        let near = away < HEARD;
        if near && s.hero.is_some_and(|h| h.swims) && s.under() {
            self.song -= dt;
            if self.song < 0.0 {
                self.song = self.luck.between(24.0, 42.0);
                told.sound("whale_song", self.beasts[0].at, 1.0, self.luck.between(0.9, 1.08));
            }
        }
        for i in 0..POD {
            self.beast(i, s, near, dt, told);
        }
    }

    fn beast(&mut self, i: usize, s: &Senses, near: bool, dt: f32, told: &mut Told) {
        let luck = &mut self.luck;
        let b = &mut self.beasts[i];
        let before = b.since;
        b.since += dt;
        // A boat that presses on sends them down.
        let pressed = near && s.hulls.iter().any(|h| h.velocity.length() > 5.0 && flat(h.at - b.at).length() < b.size * 0.8 + 9.0);
        if pressed && b.now == Now::Up && b.since > 2.0 && !b.netted {
            (b.now, b.since) = (Now::Fluke, 0.0);
        } else if b.since > b.lasts && !b.netted {
            b.since = 0.0;
            (b.now, b.lasts) = match b.now {
                Now::Up => (Now::Fluke, FLUKE),
                Now::Fluke => (Now::Down, luck.between(20.0, 38.0)),
                Now::Down if luck.often(0.42) => (Now::Leap, LEAP),
                Now::Down | Now::Leap => (Now::Up, luck.between(22.0, 34.0)),
            };
        }

        let (middle, way) = track(self.angle - b.behind);
        let (p, yaw) = (middle + way.perp() * b.beside, yaw_of(way));
        let sea = if near { (s.swell)(p) } else { SEA };
        let deep = ((s.bed)(p) + 0.2 * b.size).max(SEA - 10.0);
        // The back lies on the water like a low island when the middle is this far down.
        let awash = sea - b.size * 0.045;
        let t = b.since;
        let (y, pitch, roll) = match b.now {
            _ if b.netted => (awash - 0.02 * b.size + 0.12 * (t * 0.6).sin(), 0.03, 0.1 * (t * 0.35).sin()),
            // Up for each breath, and just under in between.
            Now::Up => {
                let arch = (t / BREATH * TAU).cos();
                (awash - b.size * 0.04 * (1.0 - arch), -0.13 * (t / BREATH * TAU).sin(), 0.0)
            }
            // Over the top, and the tail last.
            Now::Fluke => {
                let k = t / FLUKE;
                (awash + b.size * (0.04 * (k * PI).sin() - 0.62 * smooth(0.35, 1.0, k)), -1.15 * smooth(0.08, 0.55, k), 0.0)
            }
            Now::Down => (deep, 0.0, 0.0),
            Now::Leap => {
                let k = t / LEAP;
                let y = sea - 0.55 * b.size + b.size * 0.86 * (k * PI).sin();
                (y, 1.15 - 1.75 * smooth(0.3, 1.0, k), 2.4 * smooth(0.25, 1.0, k))
            }
        };
        let leaps = b.now == Now::Leap;
        b.at = lift(p, if leaps { y } else { ease(b.at.y, y, if b.now == Now::Down { 0.35 } else { 1.8 }, dt) });
        b.pitch = if leaps && t < 0.2 { 1.15 } else { ease(b.pitch, pitch, if leaps { 12.0 } else { 2.0 }, dt) };
        b.roll = if leaps { roll } else { ease(b.roll % TAU, roll, 1.5, dt) };
        b.yaw = turn(b.yaw, yaw, 0.6 * dt);
        b.phase = (b.phase
            + if leaps {
                7.0
            } else if b.netted {
                0.5
            } else {
                1.3
            } * dt)
            % (TAU * 100.0);
        if !near {
            return;
        }

        let nose = b.at + lift(ahead(b.yaw) * b.size * 0.27, 0.0);
        if b.now == Now::Up && (before / BREATH).floor() != (t / BREATH).floor() {
            let at = lift(flat(nose), sea + 0.2);
            told.add(News::Mist { at, size: b.size });
            told.sound("whale_blow", at, 1.0, 1.25 - b.size * 0.02);
        }
        let passes = |when: f32| before < when && t >= when;
        if b.now == Now::Fluke && passes(FLUKE * 0.8) {
            told.add(News::Splash { at: lift(p - ahead(b.yaw) * b.size * 0.2, sea), size: 1.6 });
            told.sound("splash", b.at, 0.8, 0.7);
        }
        if leaps && passes(0.35) {
            told.add(News::Splash { at: lift(p, sea), size: 2.4 });
            told.sound("splash", b.at, 1.0, 0.6);
        }
        if leaps && passes(LEAP * 0.86) {
            for turn in 0..5 {
                let out = ahead(turn as f32 * 1.3) * b.size * 0.22;
                told.add(News::Splash { at: lift(p + out, sea), size: 3.2 });
            }
            told.sound("plunge", b.at, 1.0, 0.55);
        }
    }
}

impl Beast {
    pub fn pose(&self) -> Pose {
        let effort = if self.netted { 0.25 } else { 0.8 };
        Pose { at: self.at, turn: facing(self.yaw, self.pitch, self.roll), size: self.size, phase: self.phase, effort, ..Pose::default() }
    }
    /// Its trunk as a rod with a thickness: from, to, radius.
    pub fn trunk(&self) -> (Vec3, Vec3, f32) {
        let way = facing(self.yaw, self.pitch, 0.0) * Vec3::Z * self.size;
        (self.at - way * 0.3, self.at + way * 0.38, self.size * 0.1)
    }
}
