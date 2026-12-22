//! People in the water: treading, crawl, swimming below, jumping in and climbing out.
//!
//! The strokes are computed, not keyed, and the body lies along its way. Only climbing out has keys, in `poses.json`; the ladder
//! before that is computed too.

use crate::{
    acts::{self, poses},
    rig::*,
};
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Way {
    /// Head out of the water; or on the way down to it, feet first.
    #[default]
    Surface,
    /// Below, where `Body` is, along its way; or on the way down to it, head first.
    Under,
    /// Up a ladder or over an edge that `Body.yaw` looks at, to where the feet will stand. The hands take the edge half a metre
    /// before that; how far they are is read from the height of `Body`.
    Climb { land: Vec3 },
}

/// Somebody in deep water. **Core** fills it from water's `Swimmer` (`way`, `stroke`, the `land` of its `WayOut`) and
/// `Sea::surface`, best from the moment they fall towards the water, until they stand again. `Body.at` is where the feet of somebody upright would be. How fast they swim is read from its
/// way: up to 0.4 m/s they tread water, from 1.3 m/s on they begin to sprint. Whoever is limp over water needs it as well, for
/// `surface`: they float, and without it they would lie on the ground the city has there.
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Afloat {
    /// Height of the water right there, in the world, waves and all.
    pub surface: f32,
    pub way: Way,
    /// The stroke, 0 to 1 and round again, also while treading.
    pub stroke: f32,
}

/// The body in the frame of its hips, as if it stood upright: x to the left, y to the head, z ahead. Metres for a body of size 1.
struct Limbs {
    chest: Quat,
    head: Quat,
    /// Wrists from the shoulders, the way the elbows point, and how the palms turn.
    wrist: [Vec3; 2],
    elbow: [Vec3; 2],
    palm: [f32; 2],
    /// Ankles from the hip joints, the way the knees point, and the feet.
    ankle: [Vec3; 2],
    knee: [Vec3; 2],
    foot: [Quat; 2],
}

impl Limbs {
    fn pose(&self, f: &Frame, hips: Vec3, tilt: Quat) -> Pose {
        let mut whole = [Quat::IDENTITY; BONES];
        (whole[CHEST], whole[HEAD]) = (self.chest, self.head);
        whole[SPINE] = Quat::IDENTITY.slerp(self.chest, 0.5);
        for i in 0..2 {
            let arm = reach(Vec3::ZERO, self.wrist[i] * f.size, f.upper, f.fore, self.elbow[i], 1.0);
            let turn = -SIDE[i] * self.palm[i] * FRAC_PI_2;
            whole[ARM[i]] = arm.upper;
            whole[ARM[i] + 1] = arm.lower * Quat::from_rotation_y(turn * 0.5);
            whole[ARM[i] + 2] = arm.lower * Quat::from_rotation_y(turn);
            let leg = reach(Vec3::ZERO, self.ankle[i] * f.size, f.thigh, f.shin, self.knee[i], -1.0);
            (whole[LEG[i]], whole[LEG[i] + 1], whole[LEG[i] + 2]) = (leg.upper, leg.lower, self.foot[i]);
        }
        let mut pose = Pose::from_whole(hips, &whole);
        pose.turn[HIPS] = tilt;
        pose
    }
}

/// The toes pointed by this much.
fn toes(by: f32) -> Quat {
    Quat::from_rotation_x(by)
}

/// A closed way through points that follow each other in equal times, at 0 to 1 of the round.
fn round<const N: usize>(points: [[f32; 3]; N], phase: f32) -> Vec3 {
    let u = phase.rem_euclid(1.0) * N as f32;
    let (i, t) = (u as usize, u.fract());
    let [a, b, c, d] = [N - 1, 0, 1, 2].map(|k| Vec3::from(points[(i + k) % N]));
    b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
}

/// Upright in the water: the hands scull, the legs cycle.
fn tread(beat: f32, wide: f32) -> Limbs {
    let a = beat * TAU;
    Limbs {
        chest: turned(0.05, 0.05 * a.sin(), 0.0),
        // Below, the body leans ahead and the face still looks there.
        head: turned(-0.12 - 0.40 * wide, 0.0, 0.0),
        wrist: SIDE.map(|x| Vec3::new(x * (0.20 + 0.10 * wide + 0.13 * a.sin()), -0.20 + 0.03 * (2.0 * a).cos(), 0.30 + 0.06 * a.cos())),
        elbow: SIDE.map(|x| Vec3::new(x, -0.7, -0.5)),
        palm: [1.0; 2],
        ankle: SIDE.map(|x| {
            let a = a + x * FRAC_PI_2;
            Vec3::new(x * 0.10, -0.66 + 0.11 * a.sin(), 0.06 + 0.22 * a.cos())
        }),
        knee: SIDE.map(|x| Vec3::new(0.35 * x, 0.2, 1.0)),
        foot: SIDE.map(|x| toes(0.55 + 0.25 * (a + x * FRAC_PI_2).cos())),
    }
}

/// Front crawl. `phase` goes round once for both arms; `breathes`: the face comes up to the left for air.
fn crawl(phase: f32, fast: f32, breathes: bool) -> (Limbs, f32) {
    // 1 with the left side up, while the left arm comes back over the water.
    let roll = -((phase - 0.025) * TAU).sin();
    let breath = if breathes { smooth((phase - 0.52) / 0.16) * (1.0 - smooth((phase - 0.80) / 0.18)) } else { 0.0 };
    let arm = |i: usize| {
        let (x, u) = (SIDE[i], (phase + 0.5 * i as f32).fract());
        let pull = 0.55;
        let a = if u < pull { PI * u / pull } else { PI + PI * (u - pull) / (1.0 - pull) };
        let (out, up) = (a.sin().max(0.0), (-a.sin()).max(0.0));
        // Down under the body and back to the thigh, then forward again with the elbow high.
        (
            Vec3::new(x * (0.03 - 0.07 * out + 0.17 * up), 0.48 * a.cos() + 0.03, 0.40 * out - 0.17 * up),
            Vec3::new(x * 0.8, 0.25, -0.5 - 0.5 * up),
        )
    };
    let arms = [arm(0), arm(1)];
    let legs = SIDE.map(|x| (phase * 3.0 * TAU + x * FRAC_PI_2).sin());
    let limbs = Limbs {
        chest: Quat::from_rotation_x(-0.10 - 0.06 * fast) * Quat::from_rotation_y(0.32 * roll),
        head: Quat::from_rotation_y(-0.35 * roll + 1.15 * breath) * Quat::from_rotation_x(-0.42 - 0.12 * fast),
        wrist: arms.map(|a| a.0),
        elbow: arms.map(|a| a.1),
        palm: [1.0; 2],
        ankle: [0, 1].map(|i| Vec3::new(SIDE[i] * 0.01, -0.815, (0.09 + 0.05 * fast) * legs[i])),
        knee: [Vec3::Z; 2],
        foot: legs.map(|l| toes(1.15 + 0.25 * l)),
    };
    (limbs, roll * 0.32)
}

/// The long stroke under water: the arms sweep out and shoot ahead, the legs kick out and close. At 0 the body glides, straight as
/// an arrow; so do those who go in head first.
fn glide(phase: f32) -> Limbs {
    let phase = phase.fract();
    let arm = round(
        [[0.0, 0.51, 0.03], [0.02, 0.51, 0.03], [0.30, 0.38, 0.08], [0.40, -0.02, 0.16], [0.02, -0.02, 0.27], [-0.02, 0.36, 0.14]],
        phase,
    );
    let leg = round(
        [[0.0, -0.83, -0.02], [0.0, -0.83, -0.02], [0.0, -0.82, 0.02], [0.04, -0.62, -0.18], [0.14, -0.42, -0.20], [0.30, -0.64, -0.08]],
        phase,
    );
    // Feet out for the kick, long for the glide.
    let push = smooth((phase - 0.45) / 0.2) * (1.0 - smooth((phase - 0.84) / 0.14));
    Limbs {
        chest: turned(-0.06 - 0.16 * push, 0.0, 0.0),
        head: turned(-0.30 - 0.30 * push, 0.0, 0.0),
        wrist: SIDE.map(|x| arm * Vec3::new(x, 1.0, 1.0) - Vec3::X * x * 0.06 * smooth(arm.y / 0.4)),
        elbow: SIDE.map(|x| Vec3::new(x, -0.1, -0.35)),
        palm: [1.0; 2],
        ankle: SIDE.map(|x| leg * Vec3::new(x, 1.0, 1.0)),
        knee: SIDE.map(|x| Vec3::new(0.9 * push * x, 0.0, 1.0)),
        foot: SIDE.map(|x| Quat::from_rotation_y(x * 0.9 * push) * toes(1.3 - 0.9 * push)),
    }
}

/// In the air, feet first: arms out, one knee higher than the other.
fn leap(beat: f32) -> Limbs {
    let wave = SIDE.map(|x| (beat * 1.6 * TAU + x).sin());
    Limbs {
        chest: turned(0.10, 0.0, 0.0),
        head: turned(0.22, 0.0, 0.0),
        wrist: [0, 1].map(|i| Vec3::new(SIDE[i] * 0.36, 0.20 + 0.10 * wave[i], 0.14)),
        elbow: SIDE.map(|x| Vec3::new(x, -0.5, -0.8)),
        palm: [1.0; 2],
        ankle: SIDE.map(|x| Vec3::new(0.03 * x, -0.68 + 0.09 * x, 0.02 + 0.13 * x)),
        knee: SIDE.map(|x| Vec3::new(0.25 * x, 0.0, 1.0)),
        foot: [toes(0.5); 2],
    }
}

/// Out of the water. `hips` are those of `Body` in the frame of the edge, which has z towards the land.
fn climb(f: &Frame, hips: Vec3) -> (Limbs, Vec3, Quat) {
    let clip = poses().get("climb-out");
    // The keys go up all the way, so the height says which one it is.
    let (mut low, mut high) = (0.0, clip.seconds());
    for _ in 0..9 {
        let t = (low + high) / 2.0;
        *(if clip.at(t).0[acts::PELVIS + 1] < hips.y { &mut low } else { &mut high }) = t;
    }
    let key = clip.at(low);
    let written = key.v(acts::PELVIS);
    let at = Vec3::new(hips.x, hips.y.min(written.y), written.z + (hips.z - written.z).clamp(-0.35, 0.35));
    let (bow, bend) = (key.v(acts::HIP), key.v(acts::HIP) + key.v(acts::SPINE));
    let tilt = turned(bow.x, bow.y, bow.z);
    let back = tilt.inverse();
    let chest = back * turned(bend.x, bend.y, bend.z);
    let joint = |bone: usize| f.joint[bone] / f.size;
    let up = joint(SPINE) + Quat::IDENTITY.slerp(chest, 0.5) * joint(CHEST);
    // Below the edge the hands and feet go up a ladder in turns: each stays on its rung for three quarters of the way.
    let ladder = 1.0 - smooth((at.y - clip.first().0[acts::PELVIS + 1]) / 0.25 + 1.0);
    let rung = |turn: f32| {
        let u = (hips.y / 0.6 + turn).rem_euclid(1.0);
        if u < 0.75 { 0.225 - 0.6 * u } else { -0.225 + 0.45 * smooth((u - 0.75) / 0.25) }
    };
    let limbs = Limbs {
        chest,
        head: back * turned(key.0[acts::HEAD], key.0[acts::HEAD + 1], 0.0),
        wrist: [0, 1].map(|i| {
            let hand = key.v(acts::HAND[i]);
            let on = Vec3::new(SIDE[i] * 0.20, (at.y + 0.66 + rung(0.5 * i as f32)).min(hand.y), -0.07);
            back * (hand.lerp(on, ladder) - at.with_x(0.0)) - up - chest * joint(ARM[i])
        }),
        elbow: [0, 1].map(|i| back * key.v(acts::ELBOW[i])),
        palm: [0, 1].map(|i| key.0[acts::TURN + i]),
        ankle: [0, 1].map(|i| {
            let foot = key.v(acts::FOOT[i]) + Vec3::Z * (at.z - written.z);
            let on = Vec3::new(SIDE[i] * 0.12, at.y - 0.58 + rung(0.5 - 0.5 * i as f32), -0.14);
            back * (foot.lerp(on, ladder) - at.with_x(0.0)) - joint(LEG[i])
        }),
        knee: SIDE.map(|x| back * Vec3::new(0.45 * x, 0.1, 1.0)),
        foot: [0, 1].map(|i| back * turned(key.0[acts::FOOT[i] + 3] * (1.0 - ladder), key.0[acts::FOOT[i] + 4], 0.0)),
    };
    (limbs, at, tilt)
}

/// One pose, or the other, or something between.
fn between(share: f32, a: impl FnOnce() -> Pose, b: impl FnOnce() -> Pose) -> Pose {
    match share {
        s if s < 0.01 => a(),
        s if s > 0.99 => b(),
        s => a().mix(&b(), s),
    }
}

/// How far the hips are under the surface: treading, and in the crawl.
const TREADS: f32 = 0.55;
const LIES: f32 = 0.17;
/// Below, the body turns about the chest, this far over `Body.at`: the water crate keeps the ground away from that.
const PIVOT: f32 = 1.2;
/// How far a body leans that hangs still below, and the most it does on the way down.
const HOVERS: f32 = 0.85;
const STEEPEST: f32 = 2.55;
/// The most the body turns over, in radians a second, and the strokes a second the arms make to catch up.
const TURNS: f32 = 4.5;
const CATCHES_UP: f32 = 2.0;

/// One swimmer, from frame to frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Swim {
    alive: bool,
    last: Vec3,
    velocity: Vec3,
    /// How far the hips are drawn over those of an upright `Body`.
    off: f32,
    /// How far the body leans ahead: 0 upright, a quarter turn in the crawl, half a turn straight down.
    tilt: f32,
    /// 0 treading to 1 swimming; 0 at the surface to 1 below it; 0 in the water to 1 falling into it feet first.
    flat: f32,
    below: f32,
    falls: f32,
    /// Falling, and has not come to a stop in the water yet.
    falling: bool,
    /// The stroke as it is drawn, and whether it is one with a breath.
    stroke: f32,
    breathes: bool,
}

impl Swim {
    pub fn forget(&mut self) {
        self.alive = false;
    }

    /// The face is under water.
    pub fn under(&self) -> bool {
        self.alive && self.below > 0.5
    }

    /// The pose in the frame of the person: at their `at`, turned by their yaw. `hurt` is how a hit throws the chest.
    pub fn step(&mut self, f: &Frame, water: &Afloat, body: (Vec3, f32, Vec3), dt: f32, hurt: [f32; 2]) -> Pose {
        let (at, yaw, velocity) = body;
        let front = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        if let Way::Climb { land } = water.way {
            self.alive = false;
            let from = at - (land - front * 0.5);
            let (limbs, hips, tilt) = climb(f, Vec3::new(0.0, from.y / f.size + HIP_HEIGHT, from.dot(front) / f.size));
            return limbs.pose(f, (hips - Vec3::new(0.0, from.y, from.dot(front)) / f.size) * f.size, tilt);
        }
        let under = water.way == Way::Under;
        let deep = water.surface - at.y - HIP_HEIGHT * f.size;
        let fresh = !self.alive || self.last.distance(at) > 1.5 + 14.0 * dt;
        let go = |rate: f32| if fresh { 1.0 } else { ease(rate, dt) };
        if fresh {
            // Whoever comes under at speed without having dived from above fell in feet first.
            let falling = velocity.y < -1.5 && !(under && deep < -0.3);
            *self = Swim { alive: true, velocity, falling, ..Swim::default() };
        } else if dt > 0.0 {
            self.velocity = self.velocity.lerp((at - self.last) / dt, ease(14.0, dt));
        }
        self.last = at;
        let v = self.velocity;
        let (speed, ahead) = (v.length(), v.dot(front));
        let air = deep < -0.3 && (v.y < -0.5 || deep < -0.75);
        self.falling = if air { !under } else { self.falling && v.y < -1.0 };

        let flat = if under { smooth((speed - 0.25) / 0.6) } else { smooth((ahead - 0.40) / 0.6) };
        self.falls += (f32::from(u8::from(self.falling)) - self.falls) * go(9.0);
        self.flat += (if self.falling {
            0.0
        } else if air {
            1.0
        } else {
            flat
        } - self.flat)
            * go(4.5);
        self.below += (f32::from(u8::from(under)) - self.below) * go(6.0);

        // Those who swim below lie along their way, but nobody hangs quite upside down, and whoever stops hovers.
        let tilt = if self.falling {
            0.05
        } else if !under {
            0.12 + 1.30 * self.flat + 0.10 * (ahead / 0.4).clamp(-1.0, 1.0) * (1.0 - self.flat)
        } else {
            let way = Vec2::new(v.y, ahead.max(0.0) + 0.05).to_angle().min(STEEPEST);
            HOVERS + (way - HOVERS) * smooth((speed - 0.15) / 0.55)
        };
        let most = |rate: f32| if fresh { f32::INFINITY } else { rate * dt };
        self.tilt += ((tilt - self.tilt) * go(if air { 9.0 } else { 6.0 })).clamp(-most(TURNS), most(TURNS));

        // Whoever falls in or dives is where the body is; all others float.
        let floats = deep - (TREADS + (LIES - TREADS) * self.flat) * f.size + 0.018 * (water.stroke * TAU).sin();
        self.off += (if under || self.falling || deep > 1.1 { 0.0 } else { floats } - self.off) * go(7.0);

        // In the air the arms wait; then they catch up the shorter way round.
        let behind = (if air { 0.0 } else { water.stroke } - self.stroke + 0.5).rem_euclid(1.0) - 0.5;
        let stroke = self.stroke + behind.clamp(-most(CATCHES_UP), most(CATCHES_UP));
        self.breathes ^= stroke >= 1.0;
        self.stroke = stroke.rem_euclid(1.0);
        let stroke = self.stroke;
        let zero = |limbs: Limbs| limbs.pose(f, Vec3::ZERO, Quat::IDENTITY);
        let (strokes, roll) = crawl(stroke, smooth((speed - 1.3) / 0.7), self.breathes);
        let roll = roll * (1.0 - self.below) * self.flat;
        let still = || between(self.falls, || zero(tread(stroke, self.below)), || zero(leap(stroke)));
        let goes = || between(self.below, || zero(strokes), || zero(glide(stroke)));
        let mut pose = between(self.flat, still, goes);
        let tilt = Quat::from_rotation_x(self.tilt);
        pose.hips = Vec3::Y * (HIP_HEIGHT * f.size + self.off) + (Vec3::Y - tilt * Vec3::Y) * (PIVOT - HIP_HEIGHT) * f.size * self.below;
        pose.turn[HIPS] = tilt * Quat::from_rotation_y(roll);
        for bone in [SPINE, CHEST] {
            pose.turn[bone] *= turned(0.5 * hurt[0], 0.0, 0.5 * hurt[1]);
        }
        pose
    }
}
