//! A limp body: seventeen points held together by sticks, joints that bend only the way joints do, and the ground and walls of the
//! city. It keeps the speed the person had, crumples while the muscles let go, comes to rest and sleeps until something moves it.

use crate::rig::{ARM, BONES, CHEST, Frame, HEAD, HIPS, LEG, Pose, SIDE, SPINE, facing};
use glam::{Affine3A, Quat, Vec2, Vec3, Vec3Swizzles};
use oc_city::collide::World;

const HIP: [usize; 2] = [0, 1];
const WAIST: usize = 2;
const SHOULDER: [usize; 2] = [3, 4];
const NECK: usize = 5;
const SKULL: usize = 6;
const ELBOW: [usize; 2] = [7, 8];
const HAND: [usize; 2] = [9, 10];
const KNEE: [usize; 2] = [11, 12];
const ANKLE: [usize; 2] = [13, 14];
const TOE: [usize; 2] = [15, 16];
pub const POINTS: usize = 17;

/// How thick the body is round each point, and its weight in kilograms.
const RADIUS: [f32; POINTS] = [0.10, 0.10, 0.10, 0.08, 0.08, 0.07, 0.10, 0.045, 0.045, 0.04, 0.04, 0.06, 0.06, 0.05, 0.05, 0.035, 0.035];
const MASS: [f32; POINTS] = [10.0, 10.0, 13.0, 8.0, 8.0, 4.0, 5.0, 2.4, 2.4, 1.4, 1.4, 5.5, 5.5, 2.6, 2.6, 1.0, 1.0];
/// How much of its weight the water carries: the back comes up, then slowly the legs; the head and the arms hang.
const LIFT: [f32; POINTS] = [1.2, 1.2, 1.4, 1.3, 1.3, 1.0, 0.85, 0.9, 0.9, 0.85, 0.85, 1.12, 1.12, 1.08, 1.08, 1.0, 1.0];
const WATER_DRAG: f32 = 3.2;
/// A body that goes faster than this in a fall turns over: the speed over `SPIN_BODY` metres, at most `SPIN_MAX` rad/s.
const SPIN_FROM: f32 = 4.0;
const SPIN_BODY: f32 = 0.35;
const SPIN_MAX: f32 = 14.0;
const STICKS: [(usize, usize); 21] = [
    (0, 1),
    (0, 2),
    (1, 2),
    (3, 4),
    (3, 2),
    (4, 2),
    (3, 5),
    (4, 5),
    (5, 2),
    (5, 6),
    (3, 7),
    (4, 8),
    (7, 9),
    (8, 10),
    (0, 11),
    (1, 12),
    (11, 13),
    (12, 14),
    (13, 15),
    (14, 16),
    // Across the shoulders to the head, so that the neck is no loose hinge.
    (2, 6),
];
/// Pairs that muscles hold for the first moments.
const TONE: [(usize, usize); 8] = [(0, 13), (1, 14), (3, 9), (4, 10), (0, 3), (1, 4), (3, 6), (4, 6)];
/// Pairs that cannot come nearer: legs do not pass through each other, nor arms through the belly.
const APART: [(usize, usize, f32); 12] = [
    (11, 12, 0.13),
    (13, 14, 0.10),
    (9, 2, 0.15),
    (10, 2, 0.15),
    (7, 2, 0.17),
    (8, 2, 0.17),
    (9, 6, 0.13),
    (10, 6, 0.13),
    (11, 2, 0.24),
    (12, 2, 0.24),
    (13, 12, 0.10),
    (14, 11, 0.10),
];

/// Pairs that drift apart or together while the muscles let go, each body its own way: nobody falls like a plank. Shares of the
/// body's size.
const LOOSE: [(usize, usize, f32, f32); 5] =
    [(9, 2, 0.30, 0.62), (10, 2, 0.30, 0.62), (0, 13, 0.55, 0.86), (1, 14, 0.55, 0.86), (13, 14, 0.22, 0.60)];
const LOOSE_SECONDS: f32 = 1.3;

/// The hands of somebody who is pulled come into the hands that pull at no more than this, in m/s.
const PULLED: f32 = 2.2;
/// And no part of them goes faster than this: arms held fast and joints at their ends would fling the rest about.
const PULLED_MOST: f32 = 3.0;

const STEP: f32 = 1.0 / 120.0;
const ROUNDS: usize = 7;
const GRAVITY: f32 = 11.0;
const FRICTION: f32 = 0.75;
/// Slower than this for [`REST_SECONDS`] and the body sleeps.
const REST: f32 = 0.13;
const REST_SECONDS: f32 = 0.30;
/// Whatever still twitches after this is laid to rest if it lies on something.
const LONGEST: f32 = 6.0;

/// A car near a lying body: its middle at road height, half sizes, and how it moves.
#[derive(Clone, Copy, Debug)]
pub struct Bumper {
    pub at: Vec3,
    pub yaw: f32,
    pub half: Vec3,
    pub velocity: Vec3,
}
impl Bumper {
    /// The way out of the box for a ball, if it is in it.
    fn push(&self, p: Vec3, r: f32) -> Option<Vec3> {
        let turn = Quat::from_rotation_y(self.yaw);
        let q = turn.inverse() * (p - self.at);
        let (x, z) = (self.half.x + r - q.x.abs(), self.half.z + r - q.z.abs());
        let up = 2.0 * self.half.y + r - q.y;
        if x <= 0.0 || z <= 0.0 || up <= 0.0 {
            return None;
        }
        Some(if up < x.min(z) && up < 0.45 {
            Vec3::Y * up
        } else if x < z {
            turn * Vec3::X * x * q.x.signum()
        } else {
            turn * Vec3::Z * z * q.z.signum()
        })
    }
}

#[derive(Clone, Debug)]
pub struct Limp {
    pub at: [Vec3; POINTS],
    was: [Vec3; POINTS],
    speed: [Vec3; POINTS],
    long: [f32; STICKS.len()],
    tone: [f32; TONE.len()],
    loose: [f32; LOOSE.len()],
    touching: [bool; POINTS],
    size: f32,
    age: f32,
    owed: f32,
    still: f32,
    pub asleep: bool,
    /// The hands of whoever pulls, left and right, and whether this body's own are the other way round.
    pulled: Option<[Vec3; 2]>,
    crossed: bool,
}

/// The body's points in the rest pose or in any other.
fn points(f: &Frame, bones: &[Affine3A; BONES]) -> [Vec3; POINTS] {
    let mut p = [Vec3::ZERO; POINTS];
    let on = |bone: usize, v: Vec3| bones[bone].transform_point3(v * f.size);
    let zero = Vec3::ZERO;
    p[WAIST] = on(SPINE, Vec3::Y * 0.075);
    p[NECK] = on(HEAD, zero);
    p[SKULL] = on(HEAD, Vec3::new(0.0, 0.165, 0.01));
    for i in 0..2 {
        p[HIP[i]] = on(LEG[i], zero);
        p[KNEE[i]] = on(LEG[i] + 1, zero);
        p[ANKLE[i]] = on(LEG[i] + 2, zero);
        p[TOE[i]] = on(LEG[i] + 2, Vec3::new(0.0, -0.045, 0.130));
        p[SHOULDER[i]] = on(ARM[i], zero);
        p[ELBOW[i]] = on(ARM[i] + 1, zero);
        p[HAND[i]] = on(ARM[i] + 2, Vec3::Y * -0.06);
    }
    p
}

/// Left, up and forward of a part of the body.
#[derive(Clone, Copy)]
struct Axes {
    x: Vec3,
    y: Vec3,
    z: Vec3,
}
impl Axes {
    fn new(left: Vec3, right: Vec3, up: Vec3) -> Axes {
        let y = up.normalize_or(Vec3::Y);
        let x = (left - right).reject_from_normalized(y).try_normalize().unwrap_or_else(|| y.any_orthonormal_vector());
        Axes { x, y, z: x.cross(y) }
    }
    fn turn(self) -> Quat {
        facing(self.y, self.z)
    }
    /// The same axes carried along by a bone that hangs from this part towards `down`.
    fn along(self, down: Vec3) -> Axes {
        let y = -down.normalize_or(-self.y);
        let x = (self.x - y * self.x.dot(y)).try_normalize().unwrap_or_else(|| y.any_orthonormal_vector());
        Axes { x, y, z: x.cross(y) }
    }
}

impl Limp {
    /// `velocity` is the way the person was going, `blow` a change of speed (m/s) at `struck`.
    pub fn new(f: &Frame, bones: &[Affine3A; BONES], velocity: Vec3, blow: Vec3, struck: Option<Vec3>) -> Limp {
        let at = points(f, bones);
        let home: [Affine3A; BONES] = f.rest.map(Affine3A::from_translation);
        let rest = points(f, &home);
        let mut l = Limp {
            at,
            was: at,
            speed: [velocity; POINTS],
            long: STICKS.map(|(a, b)| rest[a].distance(rest[b])),
            tone: TONE.map(|(a, b)| at[a].distance(at[b])),
            loose: std::array::from_fn(|k| {
                // Where the body is when it falls decides how it lies.
                let chance = ((at[NECK].x * 7.13 + at[NECK].z * 3.71 + 0.618 * k as f32) * 5.0).rem_euclid(1.0);
                let (_, _, low, high) = LOOSE[k];
                (low + (high - low) * chance) * f.size
            }),
            touching: [false; POINTS],
            size: f.size,
            age: 0.0,
            owed: 0.0,
            still: 0.0,
            asleep: false,
            pulled: None,
            crossed: false,
        };
        // The knees give way forward, and the top of the body goes further than the feet.
        let front = l.pelvis().z.with_y(0.0).normalize_or_zero();
        for i in 0..2 {
            l.speed[KNEE[i]] += front * (0.9 + 0.3 * SIDE[i]);
            l.speed[ANKLE[i]] *= 0.35;
            l.speed[TOE[i]] *= 0.35;
        }
        // Thrown out of a moving car or off a bike, the body turns over: forward, about the axis across the way it goes, at the
        // speed over 0.35 m, and no faster than 14 rad/s. The ground takes the turn off as the points touch it.
        let travel = Vec3::new(velocity.x, 0.0, velocity.z);
        let speed = travel.length();
        if speed > SPIN_FROM {
            let axis = Vec3::Y.cross(travel / speed) * (speed / SPIN_BODY).min(SPIN_MAX);
            let middle = at.iter().copied().sum::<Vec3>() / POINTS as f32;
            for i in 0..POINTS {
                l.speed[i] += axis.cross(at[i] - middle);
            }
        }
        l.push(blow, struck.unwrap_or(at[NECK]));
        l
    }

    /// Hit or shoved: `blow` in m/s for the whole body, more where it lands.
    pub fn push(&mut self, blow: Vec3, at: Vec3) {
        if blow.length_squared() < 0.01 {
            return;
        }
        for i in 0..POINTS {
            let near = (-(self.at[i] - at).length_squared() / 0.12).exp();
            self.speed[i] += blow * (0.55 + 1.3 * near);
        }
        self.wake();
    }

    fn wake(&mut self) {
        (self.asleep, self.still) = (false, 0.0);
        self.age = self.age.min(LONGEST - 2.5);
    }

    /// Pulled along by the hands: `by` are the left and the right hand of whoever does it. Nothing lets go.
    pub fn pull(&mut self, by: Option<[Vec3; 2]>) {
        if by.is_some() != self.pulled.is_some() {
            self.wake();
            // Once for the whole way: whichever hand is nearer, so that the arms do not cross.
            self.crossed = by.is_some_and(|by| self.across(by[0] - by[1]) < 0.0);
        }
        self.pulled = by;
    }

    /// 1 if the left shoulder is to the `left` of the right one, -1 if it is the other way round.
    fn across(&self, left: Vec3) -> f32 {
        (self.at[SHOULDER[0]] - self.at[SHOULDER[1]]).normalize_or_zero().dot(left.normalize_or_zero())
    }

    /// The hands, first the one for the left hand of somebody who comes from `from` to pull.
    pub fn hands(&self, from: Vec3) -> [Vec3; 2] {
        let crossed = if self.pulled.is_some() { self.crossed } else { self.across(Vec3::Y.cross(self.middle() - from)) < 0.0 };
        [0, 1].map(|i| self.at[HAND[i ^ usize::from(crossed)]])
    }

    pub fn middle(&self) -> Vec3 {
        (self.at[HIP[0]] + self.at[HIP[1]] + self.at[WAIST] + self.at[NECK]) / 4.0
    }
    /// From the hips to the head.
    pub fn along(&self) -> Vec3 {
        self.at[NECK] - (self.at[HIP[0]] + self.at[HIP[1]]) / 2.0
    }
    pub fn face_down(&self) -> bool {
        self.chest().z.y < 0.0
    }

    fn pelvis(&self) -> Axes {
        let (l, r) = (self.at[HIP[0]], self.at[HIP[1]]);
        Axes::new(l, r, self.at[WAIST] - (l + r) / 2.0)
    }
    fn chest(&self) -> Axes {
        Axes::new(self.at[SHOULDER[0]], self.at[SHOULDER[1]], self.at[NECK] - self.at[WAIST])
    }

    /// Their eyes are shut: soon after the fall, and as long as they lie or are pulled.
    pub fn faints(&self) -> bool {
        self.asleep || self.age > 1.2
    }

    /// `water` is the height of its surface, for bodies in it: they float.
    pub fn step(&mut self, dt: f32, solids: &World, cars: &[Bumper], water: Option<f32>) {
        if self.asleep {
            let hit =
                |c: &Bumper| c.velocity.length_squared() > 0.09 && self.at.iter().zip(RADIUS).any(|(p, r)| c.push(*p, r * 0.5).is_some());
            if !cars.iter().any(hit) {
                return;
            }
            self.wake();
        }
        self.owed = (self.owed + dt).min(0.1);
        // Walls are asked for only when there is one.
        let middle = self.middle();
        let walls = solids.slide(middle.xz(), 1.4 * self.size, middle.y - 0.9, middle.y + 1.2).1.is_some();
        while self.owed >= STEP {
            self.owed -= STEP;
            self.tick(solids, walls, cars, water);
        }
        let fastest = self.speed.iter().map(|v| v.length_squared()).fold(0.0, f32::max).sqrt();
        self.still = if fastest < REST { self.still + dt } else { 0.0 };
        let lying = self.touching.iter().filter(|t| **t).count() >= 4;
        if lying && self.pulled.is_none() && (self.still > REST_SECONDS || self.age > LONGEST) {
            self.asleep = true;
            self.speed = [Vec3::ZERO; POINTS];
        }
    }

    fn tick(&mut self, solids: &World, walls: bool, cars: &[Bumper], water: Option<f32>) {
        self.age += STEP;
        self.was = self.at;
        let (fast, high) = self.energy();
        // The longer it lies, the more it is held back, so that the last twitches die.
        let drag = 1.0 - STEP * (0.35 + 2.5 * ((self.age - 1.2) / 3.0).clamp(0.0, 1.0));
        let mut floats = false;
        for i in 0..POINTS {
            let wet = water.map_or(0.0, |w| ((w - self.at[i].y) / (2.0 * RADIUS[i] * self.size) + 0.5).clamp(0.0, 1.0));
            floats |= wet > 0.0;
            let pull = Vec3::Y * GRAVITY * (LIFT[i] * wet - 1.0);
            self.speed[i] = ((self.speed[i] + pull * STEP) * (drag - WATER_DRAG * wet * STEP)).clamp_length_max(26.0);
            self.at[i] += self.speed[i] * STEP;
        }
        let (mut hands, mut work) = ([Vec3::ZERO; 2], 0.0f32);
        if let Some(by) = self.pulled {
            for i in 0..2 {
                let was = self.was[HAND[i]];
                let on = (by[i ^ usize::from(self.crossed)] - was).clamp_length_max(PULLED * STEP);
                hands[i] = was + on;
                // Enough to give all of the body the speed of the hands.
                work = work.max(0.5 * MASS.iter().sum::<f32>() * on.length_squared() / (STEP * STEP));
            }
        }
        let mut held = [0.0f32; POINTS];
        let mut floors = [0.0f32; POINTS];
        let tone = 0.10 * (1.0 - self.age / 0.65).max(0.0);
        for round in 0..ROUNDS {
            for (k, &(a, b)) in TONE.iter().enumerate().take(if tone > 0.0 { TONE.len() } else { 0 }) {
                self.stick(a, b, self.tone[k], tone);
            }
            if self.age < LOOSE_SECONDS && self.pulled.is_none() {
                let share = 0.012 * (std::f32::consts::PI * self.age / LOOSE_SECONDS).sin();
                // On the face, bent legs would lift the hips.
                let legs = self.age < 0.35 || !self.face_down();
                for (k, (a, b, ..)) in LOOSE.into_iter().enumerate().take(if legs { LOOSE.len() } else { 2 }) {
                    self.stick(a, b, self.loose[k], share);
                }
            }
            self.joints();
            for (a, b, least) in APART {
                let least = least * self.size;
                if self.at[a].distance_squared(self.at[b]) < least * least {
                    self.stick(a, b, least, 1.0);
                }
            }
            for (k, &(a, b)) in STICKS.iter().enumerate() {
                self.stick(a, b, self.long[k], 1.0);
            }
            if self.pulled.is_some() {
                (self.at[HAND[0]], self.at[HAND[1]]) = (hands[0], hands[1]);
            }
            // Asking the city is the dear part: once at the start, once for the final word.
            if round == 0 || round == ROUNDS - 1 {
                self.look_down(solids, water, &mut floors);
            }
            for i in 0..POINTS {
                let deep = floors[i] + RADIUS[i] * self.size - self.at[i].y;
                if deep > 0.0 {
                    self.at[i].y += deep;
                    held[i] += deep;
                }
            }
        }
        if self.pulled.is_some() {
            for (at, was) in self.at.iter_mut().zip(self.was) {
                *at = was + (*at - was).clamp_length_max(PULLED_MOST * STEP);
            }
        }
        if walls {
            for (i, r) in RADIUS.into_iter().enumerate() {
                let r = r * self.size;
                let (p, hit) = solids.slide(self.at[i].xz(), r, self.at[i].y - 0.5 * r, self.at[i].y + 0.5 * r);
                if hit.is_none() {
                    continue;
                }
                // A wall stops a point and never throws it: the way out is no speed.
                let out = (p - self.at[i].xz()).clamp_length_max(0.05);
                let way = out.normalize_or_zero();
                let to = self.at[i].xz() + out;
                let thrown = (to - self.was[i].xz()).dot(way).max(0.0) * way;
                (self.at[i].x, self.at[i].z) = (to.x, to.y);
                self.was[i] += Vec3::new(thrown.x, 0.0, thrown.y);
            }
        }
        let mut shoved = [Vec3::ZERO; POINTS];
        for car in cars {
            for i in 0..POINTS {
                if let Some(out) = car.push(self.at[i], RADIUS[i] * self.size) {
                    let out = out.clamp_length_max(0.12);
                    self.at[i] += out;
                    shoved[i] = if out.y > 0.0 { Vec3::ZERO } else { car.velocity };
                    if out.y > 0.0 {
                        held[i] = held[i].max(out.y);
                    }
                }
            }
        }
        for i in 0..POINTS {
            let mut v = (self.at[i] - self.was[i]) / STEP;
            self.touching[i] = held[i] > 0.0;
            if held[i] > 0.0 {
                // Push from the ground times friction is the most it can brake; below that the point sticks.
                let along = Vec2::new(v.x, v.z);
                let brake = FRICTION * held[i] / STEP + 0.05;
                let left = (along.length() - brake).max(0.0);
                let kept = along.normalize_or_zero() * left;
                self.at[i].x = self.was[i].x + kept.x * STEP;
                self.at[i].z = self.was[i].z + kept.y * STEP;
                v = Vec3::new(kept.x, v.y.min(0.6), kept.y);
            }
            if shoved[i] != Vec3::ZERO {
                let way = shoved[i].normalize();
                v += way * (shoved[i].length() - v.dot(way)).max(0.0);
            }
            self.speed[i] = v;
        }
        // Joints that pull against each other in a body folded up in a corner would throw it: only falls, cars and those who pull
        // make it faster.
        let (faster, higher) = self.energy();
        let most = (fast + high - higher).max(0.0).max(work);
        if faster > most && !floats && shoved.iter().all(|v| *v == Vec3::ZERO) {
            let less = (most / faster).sqrt();
            self.speed.iter_mut().for_each(|v| *v *= less);
        }
    }

    /// Of moving and of height, in joules.
    fn energy(&self) -> (f32, f32) {
        let moving = self.speed.iter().zip(MASS).map(|(v, m)| 0.5 * m * v.length_squared()).sum();
        (moving, self.at.iter().zip(MASS).map(|(p, m)| GRAVITY * m * p.y).sum())
    }

    fn stick(&mut self, a: usize, b: usize, long: f32, share: f32) {
        let d = self.at[b] - self.at[a];
        let l = d.length().max(1e-5);
        self.shift(b, a, d * ((long - l) / l * share));
    }

    /// Moves `a` by `by` against `b`; the lighter one goes further.
    fn shift(&mut self, a: usize, b: usize, by: Vec3) {
        let mass = |i: usize| if self.pulled.is_some() && HAND.contains(&i) { 1000.0 } else { MASS[i] };
        let share = mass(b) / (mass(a) + mass(b));
        self.at[a] += by * share;
        self.at[b] -= by * (1.0 - share);
    }

    /// Keeps the part of the bone from `a` to `b` along `axis` between two shares of its length.
    fn within(&mut self, a: usize, b: usize, axis: Vec3, low: f32, high: f32) {
        let bone = self.at[b] - self.at[a];
        let (l, along) = (bone.length(), bone.dot(axis));
        let wrong = (low * l - along).max(0.0) - (along - high * l).max(0.0);
        if wrong != 0.0 {
            self.shift(b, a, axis * wrong * 0.7);
        }
    }

    fn joints(&mut self) {
        let s = self.size;
        let pelvis = self.pelvis();
        // The back: far forward, hardly backward, a little to the sides, and no more twist than a back has.
        self.within(WAIST, NECK, pelvis.z, -0.16, 0.85);
        self.within(WAIST, NECK, pelvis.x, -0.42, 0.42);
        self.within(WAIST, NECK, pelvis.y, 0.30, 1.0);
        self.within(SHOULDER[1], SHOULDER[0], pelvis.z, -0.55, 0.55);
        let chest = self.chest();
        self.within(NECK, SKULL, chest.z, -0.34, 0.62);
        self.within(NECK, SKULL, chest.x, -0.45, 0.45);
        for (i, side) in SIDE.into_iter().enumerate() {
            let (hip, knee, ankle, toe) = (HIP[i], KNEE[i], ANKLE[i], TOE[i]);
            // The thigh: not far back, not up into the chest, out more than in.
            self.within(hip, knee, pelvis.z, -0.24, 1.0);
            self.within(hip, knee, pelvis.y, -1.0, 0.55);
            self.within(hip, knee, pelvis.x * side, -0.28, 0.66);
            // The knee: a hinge that folds back, to some 130 degrees.
            let thigh = pelvis.along(self.at[knee] - self.at[hip]);
            self.within(knee, ankle, thigh.z, -1.0, 0.02);
            self.within(knee, ankle, thigh.x, -0.12, 0.12);
            self.least(hip, ankle, 0.36 * s);
            let shin = thigh.along(self.at[ankle] - self.at[knee]);
            self.within(ankle, toe, shin.z, 0.30, 1.0);
            self.within(ankle, toe, shin.x, -0.25, 0.25);
            // The elbow folds to some 145 degrees; the shoulder goes everywhere but through the back.
            let (shoulder, elbow, hand) = (SHOULDER[i], ELBOW[i], HAND[i]);
            self.least(shoulder, hand, 0.18 * s);
            self.within(shoulder, elbow, chest.z, -0.62, 1.0);
            self.within(shoulder, elbow, chest.x * side, -0.55, 1.0);
            let upper = chest.along(self.at[elbow] - self.at[shoulder]);
            self.within(elbow, hand, upper.z, -0.12, 1.0);
        }
    }

    fn least(&mut self, a: usize, b: usize, least: f32) {
        if self.at[a].distance_squared(self.at[b]) < least * least {
            self.stick(a, b, least, 0.7);
        }
    }

    /// The floor under each point. The ground only ever pushes up, so a body on a slope or a stair is not rolled down it.
    fn look_down(&mut self, solids: &World, water: Option<f32>, floors: &mut [f32; POINTS]) {
        for (i, floor) in floors.iter_mut().enumerate() {
            let (p, was) = (self.at[i].xz(), self.was[i]);
            *floor = solids.ground(p, was.y + 0.35, 0.0);
            // The city calls everything the height of the street, also where water is deeper than that.
            if *floor == 0.0 && water.is_some_and(|w| w < 0.0) {
                *floor = f32::NEG_INFINITY;
                continue;
            }
            // A floor over the middle of the ball is the side of a step or a kerb, or a deck to lie under: it stops, it does not lift.
            if *floor > was.y {
                if solids.ground(was.xz(), was.y + 0.35, 0.0) < *floor - 0.02 {
                    (self.at[i].x, self.at[i].z) = (was.x, was.z);
                }
                *floor = solids.ground(self.at[i].xz(), was.y.max(0.0), 0.0);
            }
        }
    }

    /// The bones for these points, in the frame `root`.
    pub fn pose(&self, f: &Frame, root: &Affine3A) -> Pose {
        let inverse = root.inverse();
        let (pelvis, chest) = (self.pelvis(), self.chest());
        let mut whole = [Quat::IDENTITY; BONES];
        whole[HIPS] = pelvis.turn();
        whole[CHEST] = chest.turn();
        whole[SPINE] = whole[HIPS].slerp(whole[CHEST], 0.5);
        whole[HEAD] = chest.along(self.at[NECK] - self.at[SKULL]).turn();
        for i in 0..2 {
            let thigh = pelvis.along(self.at[KNEE[i]] - self.at[HIP[i]]);
            let shin = thigh.along(self.at[ANKLE[i]] - self.at[KNEE[i]]);
            (whole[LEG[i]], whole[LEG[i] + 1]) = (thigh.turn(), shin.turn());
            // The foot points to its toes, the sole away from the shin.
            let toes = self.at[TOE[i]] - self.at[ANKLE[i]];
            let tilt = Quat::from_rotation_x(-0.33);
            let ahead = toes.normalize_or(shin.z);
            let up = (shin.y - ahead * shin.y.dot(ahead)).normalize_or(shin.z);
            whole[LEG[i] + 2] = facing(up, ahead) * tilt;
            let upper = chest.along(self.at[ELBOW[i]] - self.at[SHOULDER[i]]);
            let fore = self.at[HAND[i]] - self.at[ELBOW[i]];
            // The upper arm turns so that the elbow folds to its front.
            let fold = fore.reject_from_normalized(upper.y);
            let front = (upper.z * 0.15 + fold.normalize_or_zero() * (fold.length() / (0.25 * f.size)).min(1.0)).normalize_or(upper.z);
            let upper = Axes { x: upper.y.cross(front), y: upper.y, z: front };
            (whole[ARM[i]], whole[ARM[i] + 1]) = (upper.turn(), upper.along(fore).turn());
            whole[ARM[i] + 2] = whole[ARM[i] + 1];
        }
        let turn = Quat::from_mat3a(&inverse.matrix3);
        let whole = whole.map(|q| turn * q);
        Pose::from_whole(inverse.transform_point3((self.at[HIP[0]] + self.at[HIP[1]]) / 2.0), &whole)
    }

    /// The lowest part of the body against the floor under it: below zero it has sunk in.
    pub fn clearance(&self, solids: &World) -> f32 {
        let gap = |(p, r): (&Vec3, f32)| p.y - r * self.size - solids.ground(p.xz(), p.y, 0.0);
        self.at.iter().zip(RADIUS).map(gap).fold(f32::INFINITY, f32::min)
    }

    /// Knee and elbow folds, how far the thighs go back and the back bends back, all in radians: for tests.
    pub fn bends(&self) -> Bends {
        let (pelvis, chest) = (self.pelvis(), self.chest());
        let fold = |a: usize, b: usize, c: usize| (self.at[b] - self.at[a]).angle_between(self.at[c] - self.at[b]);
        let forward = |i: usize| {
            let thigh = pelvis.along(self.at[KNEE[i]] - self.at[HIP[i]]);
            (self.at[ANKLE[i]] - self.at[KNEE[i]]).normalize_or_zero().dot(thigh.z).asin()
        };
        let back = |i: usize| (-(self.at[KNEE[i]] - self.at[HIP[i]]).normalize_or_zero().dot(pelvis.z)).asin();
        Bends {
            knee: [0, 1].map(|i| fold(HIP[i], KNEE[i], ANKLE[i])),
            knee_forward: [0, 1].map(forward),
            elbow: [0, 1].map(|i| fold(SHOULDER[i], ELBOW[i], HAND[i])),
            thigh_back: [0, 1].map(back),
            back: (-(self.at[NECK] - self.at[WAIST]).normalize_or_zero().dot(pelvis.z)).asin(),
            neck: chest.y.angle_between(self.at[SKULL] - self.at[NECK]),
        }
    }

    /// The fastest point.
    pub fn speed(&self) -> f32 {
        self.speed.iter().map(|v| v.length()).fold(0.0, f32::max)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Bends {
    pub knee: [f32; 2],
    pub knee_forward: [f32; 2],
    pub elbow: [f32; 2],
    pub thigh_back: [f32; 2],
    pub back: f32,
    pub neck: f32,
}
