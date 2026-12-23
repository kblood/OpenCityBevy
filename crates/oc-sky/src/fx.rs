//! Short effects from one pool of sprites with a hard cap. When it is full, the sprite nearest its end makes room. Marks on the
//! ground have their own ring, and at most four spots of light reach the shaders.

use crate::{
    Roll,
    art::{Atlas, Sprite},
    look::smooth,
    mesh::{Paint, Shape, code, rgb},
    wants::{Beam, SPOTS},
};
use glam::{Vec2, Vec3, Vec4};

/// Hard caps.
pub const BITS: usize = 512;
pub const MARKS: usize = 320;
pub const LIGHTS: usize = 24;
/// Smoke hides at most this part of the picture, however much of it there is.
pub const VEIL: f32 = 0.4;
/// The picture in squares to measure that, and half its height one metre before the eye.
const SQUARES: (usize, usize) = (16, 9);
const TALL: f32 = 0.57;

/// The kinds of `oc_contract::Fx`, and a raindrop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Burst {
    Muzzle,
    Tracer,
    Dust,
    Spark,
    Glass,
    Smoke,
    Flame,
    Splash,
    Skid,
    Blast,
    /// One raindrop on the ground.
    Drip,
    /// From a tailpipe.
    Exhaust,
    /// Earth and sand behind a wheel.
    Dirt,
    /// Water in the air: small behind wheels on a wet road, from 1 on a wave that breaks at the quay.
    Spray,
    /// One leaf in the wind.
    Leaf,
    /// Somebody breathes out in the cold.
    Breath,
}
impl Burst {
    pub const ALL: [Burst; 16] = [
        Burst::Muzzle,
        Burst::Tracer,
        Burst::Dust,
        Burst::Spark,
        Burst::Glass,
        Burst::Smoke,
        Burst::Flame,
        Burst::Splash,
        Burst::Skid,
        Burst::Blast,
        Burst::Drip,
        Burst::Exhaust,
        Burst::Dirt,
        Burst::Spray,
        Burst::Leaf,
        Burst::Breath,
    ];
}

#[derive(Clone, Copy, Debug)]
struct Bit {
    at: Vec3,
    velocity: Vec3,
    age: f32,
    life: f32,
    /// Half its width when born and when it ends.
    size: (f32, f32),
    sprite: Sprite,
    code: u8,
    colour: [u8; 3],
    /// How solid at its best.
    solid: f32,
    /// Metres a second squared, downwards; smoke has it negative.
    fall: f32,
    /// How fast the air stops it and the wind takes it.
    drag: f32,
    floor: f32,
    shape: Form,
}
impl Bit {
    /// Half its width now, and how solid it is.
    fn now(&self) -> (f32, f32) {
        let t = self.age / self.life;
        // Big puffs swell at once and then slowly; everything thins out at the end.
        let half = self.size.0 + (self.size.1 - self.size.0) * (1.0 - (1.0 - t) * (1.0 - t));
        (half, self.solid * (1.0 - smooth(0.5, 1.0, t)))
    }
    fn is_puff(&self) -> bool {
        matches!(self.code, code::PUFF | code::MIST) && self.shape == Form::Round
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    /// Faces the camera.
    Round,
    /// Drawn along its flight, this long for each metre a second.
    Streak(f32),
    /// A line to a place.
    Line(Vec3),
    /// Lies on the ground.
    Flat,
}

/// A mark on the ground or on a wall.
#[derive(Clone, Copy, Debug)]
struct Mark {
    from: Vec3,
    to: Vec3,
    /// Away from what it is on.
    normal: Vec3,
    half: f32,
    age: f32,
    life: f32,
    sprite: Sprite,
    solid: f32,
}

/// A light that dies away.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: Vec3,
    pub reach: f32,
    pub colour: Vec3,
    age: f32,
    life: f32,
}
impl Spot {
    /// A light for this frame only.
    pub fn now(at: Vec3, reach: f32, colour: Vec3) -> Spot {
        Spot { at, reach, colour, age: 0.0, life: 0.0 }
    }
}

const PUFFS: [Sprite; 3] = [Sprite::PuffA, Sprite::PuffB, Sprite::PuffC];
const FLAMES: [Sprite; 3] = [Sprite::FlameA, Sprite::FlameB, Sprite::FlameC];
const GRAVITY: f32 = 11.8;
const LEAVES: [u32; 4] = [0x7f9a4a, 0x93803f, 0x5f7d3c, 0xa8793a];

#[derive(Clone, Debug)]
pub struct Pool {
    bits: Vec<Bit>,
    marks: Vec<Mark>,
    next_mark: usize,
    lights: Vec<Spot>,
    roll: Roll,
    /// Raindrops that are due.
    due: f32,
}

impl Default for Pool {
    fn default() -> Pool {
        Pool { bits: Vec::with_capacity(BITS), marks: Vec::with_capacity(MARKS), next_mark: 0, lights: Vec::new(), roll: Roll(5), due: 0.0 }
    }
}

impl Pool {
    pub fn bits(&self) -> usize {
        self.bits.len()
    }
    pub fn marks(&self) -> usize {
        self.marks.len()
    }
    pub fn lights(&self) -> usize {
        self.lights.len()
    }

    fn add(&mut self, bit: Bit) {
        if self.bits.len() < BITS {
            self.bits.push(bit);
        } else if let Some(old) = self.bits.iter_mut().max_by(|a, b| (a.age / a.life).total_cmp(&(b.age / b.life))) {
            *old = bit;
        }
    }
    fn mark(&mut self, mark: Mark) {
        if self.marks.len() < MARKS {
            self.marks.push(mark);
        } else {
            self.marks[self.next_mark] = mark;
            self.next_mark = (self.next_mark + 1) % MARKS;
        }
    }
    fn light(&mut self, at: Vec3, reach: f32, colour: Vec3, life: f32) {
        if self.lights.len() < LIGHTS {
            self.lights.push(Spot { at, reach, colour, age: 0.0, life });
        }
    }

    fn any(&mut self) -> Vec3 {
        Vec3::new(self.roll.both(), self.roll.both(), self.roll.both())
    }
    /// A direction near `way`.
    fn near(&mut self, way: Vec3, spread: f32) -> Vec3 {
        (way + self.any() * spread).normalize_or(Vec3::Y)
    }
    fn count(&mut self, low: f32, high: f32) -> usize {
        self.roll.between(low, high + 1.0) as usize
    }
    fn one<const N: usize>(&mut self, of: [Sprite; N]) -> Sprite {
        of[((self.roll.unit() * N as f32) as usize).min(N - 1)]
    }

    /// A firework shell: a ball of stars with tails that hangs and sinks, in a shine of its colour. A small one is the spark that
    /// climbs. `fine` has more of them; `glow` is how much it lights the ground far below, 0 to 1.
    pub fn firework(&mut self, at: Vec3, colour: u32, size: f32, fine: bool, glow: f32) {
        if size < 0.3 {
            let half = self.roll.between(0.4, 0.7);
            self.add(Bit { life: 0.5, size: (half, half * 0.3), fall: 4.0, ..shine(at, Sprite::Block, 0xffe0a0) });
            return;
        }
        let size = size.min(2.0);
        let own = rgb(colour);
        let mix = |to: f32, by: f32| own.map(|c| (c as f32 + (to - c as f32) * by) as u8);
        let (pale, deep) = (mix(255.0, 0.5), mix(0.0, 0.4));
        self.add(Bit { life: 0.25, size: (4.0 * size, 9.0 * size), solid: 0.9, ..shine(at, Sprite::Halo, 0xfff4dc) });
        // Soon gone and smaller than the ball, or it would look like a thing with prickles.
        self.add(Bit { colour: deep, life: 0.6, size: (8.0 * size, 15.0 * size), solid: 0.45, ..shine(at, Sprite::Halo, colour) });
        // Seen from the beach a dot of the picture is half a metre, and a star of the sky five dots.
        let (stars, white, wide) = if fine { (32, 6, 1.0) } else { (14, 0, 1.4) };
        let turn = self.roll.between(0.0, std::f32::consts::TAU);
        for i in 0..stars {
            // Evenly over the ball. The air stops them less up and down, so they start slower that way.
            let up = 1.0 - (2 * i + 1) as f32 / stars as f32;
            let (s, c) = (turn + i as f32 * 2.399_963).sin_cos();
            let out = (1.0 - up * up).sqrt();
            let velocity = Vec3::new(c * out, up * 0.65, s * out) * self.roll.between(30.5, 35.5) * size;
            let (life, half) = (self.roll.between(1.6, 2.4), self.roll.between(0.7, 0.95) * size * wide);
            let star = Bit { velocity, life, size: (half, half * 0.6), fall: 3.2, drag: 1.3, ..shine(at, Sprite::Block, colour) };
            self.add(Bit { size: (half * 0.6, half * 0.3), shape: Form::Streak(0.4), ..star });
            self.add(Bit { colour: pale, ..star });
        }
        for _ in 0..white {
            let velocity = self.any().normalize_or(Vec3::Y) * self.roll.between(6.0, 12.0) * size;
            let life = self.roll.between(0.9, 1.4);
            let half = 0.55 * size;
            self.add(Bit { velocity, life, size: (half, half * 0.5), fall: 3.2, drag: 1.3, ..shine(at, Sprite::Block, 0xffffff) });
        }
        if glow > 0.0 {
            // It hangs a hundred metres up, so this reaches the beach weakly and hardly the streets behind it.
            let light = Vec3::from(own.map(|c| c as f32 / 255.0)) * 0.9 * size.min(1.4) * glow;
            self.light(at, 240.0, light, 1.2);
        }
    }

    /// Something happens at `at`. `way` is where it goes or, off a surface, its normal; for a tracer it reaches to the end. `size` is 1
    /// for the usual.
    pub fn burst(&mut self, kind: Burst, at: Vec3, way: Vec3, size: f32) {
        let size = if size > 0.0 { size.min(4.0) } else { 1.0 };
        let up = way.normalize_or(Vec3::Y);
        match kind {
            Burst::Muzzle => {
                let half = (0.13 + 0.09 * self.roll.unit()) * size.max(0.6);
                self.add(Bit { life: 0.05, size: (half, half * 1.5), ..shine(at + up * 0.12, Sprite::Star, 0xffffff) });
                self.add(Bit { life: 0.06, size: (half * 3.0, half * 3.0), solid: 0.6, ..shine(at + up * 0.1, Sprite::Halo, 0xffc070) });
                self.puff(at + up * 0.25, up * 1.2, 0x9b9a96, (0.06 * size, 0.24 * size), 0.5, 0.4);
                self.light(at + up * 0.3, 7.0 * size.max(1.0), Vec3::new(1.0, 0.72, 0.42) * 0.9, 0.07);
            }
            Burst::Tracer => {
                // `way` reaches to the end; a bare direction gets a usual length.
                let end = if way.length() > 1.5 { at + way } else { at + up * 40.0 };
                let from = at + up * 0.6;
                self.add(Bit { life: 0.07, size: (0.012, 0.012), shape: Form::Line(end), ..shine(from, Sprite::Block, 0xffd18c) });
            }
            Burst::Dust => {
                for _ in 0..self.count(2.0, 3.0 + size) {
                    let v = self.near(up, 0.7) * self.roll.between(0.5, 1.6) * size;
                    self.puff(at + up * 0.05, v, 0xb3a893, (0.08 * size, 0.38 * size), 0.55, 0.7);
                }
                for _ in 0..2 {
                    let v = self.near(up, 0.6) * self.roll.between(1.5, 3.2);
                    self.crumb(at, v, 0x7d766a, 0.022 * size);
                }
            }
            Burst::Spark => {
                for _ in 0..self.count(2.0 + 2.0 * size, 5.0 + 4.0 * size) {
                    let v = self.near(up, 0.8) * self.roll.between(2.2, 4.8) * (0.8 + 0.4 * size);
                    let life = self.roll.between(0.14, 0.38);
                    let half = self.roll.between(0.012, 0.02);
                    self.add(Bit {
                        velocity: v,
                        life,
                        size: (half, half * 0.5),
                        fall: GRAVITY,
                        floor: at.y - 1.4,
                        shape: Form::Streak(0.035),
                        ..shine(at, Sprite::Block, 0xffd27a)
                    });
                }
                self.light(at, 3.0 * size, Vec3::new(1.0, 0.75, 0.4) * 0.5, 0.08);
            }
            Burst::Glass => {
                for _ in 0..self.count(5.0 * size, 9.0 * size) {
                    let v = self.near(up, 1.0) * self.roll.between(0.8, 3.0);
                    let half = self.roll.between(0.025, 0.06);
                    let life = self.roll.between(0.6, 1.1);
                    self.add(Bit {
                        velocity: v,
                        life,
                        size: (half, half),
                        fall: GRAVITY,
                        floor: at.y - 1.2,
                        ..lit(at, Sprite::Shard, 0xcfe8ee)
                    });
                }
            }
            Burst::Smoke => {
                // Big smoke is black: a hurt engine starts white and small.
                let hex = if size < 0.8 { 0xc4c3be } else { 0x37332f };
                let solid = if size < 0.8 { 0.55 } else { 0.7 };
                let v = drift(way) * self.roll.between(0.7, 1.1);
                self.puff(at, v, hex, (0.22 * size.sqrt(), 1.25 * size.sqrt()), 2.4 + size, solid);
            }
            Burst::Flame => {
                self.flame(at, drift(way), size);
                self.light(at + Vec3::Y * 0.6, 5.5 * size.max(0.6), Vec3::new(1.0, 0.55, 0.22) * 0.8, 0.45);
            }
            // A burst hydrant throws its water high.
            Burst::Splash if way.y > 2.0 => {
                for _ in 0..3 {
                    let v = way + self.any() * way.length() * 0.13;
                    self.add(Bit {
                        velocity: v,
                        life: 1.5,
                        size: (0.05, 0.13),
                        fall: GRAVITY,
                        solid: 0.75,
                        ..lit(at, Sprite::PuffB, 0xd6e6ee)
                    });
                }
                self.ring(at.with_y(at.y - 0.15), 0.2, 1.1, 0.5);
            }
            Burst::Splash => {
                self.ring(at, 0.12 * size, 0.55 * size, 0.45);
                for _ in 0..self.count(2.0, 3.0 + 3.0 * size) {
                    let v = self.near(Vec3::Y, 0.5) * self.roll.between(1.2, 2.6) * size.sqrt();
                    self.crumb(at, v, 0xb9ccd6, 0.028 * size);
                }
            }
            Burst::Drip => self.ring(at, 0.03, 0.13 * size, 0.22),
            Burst::Skid => {
                let half = way.with_y(0.0).normalize_or(Vec3::Z) * (way.length().clamp(0.4, 2.0) / 2.0);
                self.skid(at - half, at + half, 0.11 * size, 0.7);
            }
            Burst::Blast => self.blast(at, size),
            Burst::Exhaust => {
                self.puff(at, way, 0x9a9ca2, (0.05 * size, 0.26 * size), 0.9, 0.34);
            }
            Burst::Breath => {
                let (sprite, life) = (self.one(PUFFS), 1.4 * self.roll.between(0.85, 1.2));
                let size = (0.04 * size, 0.17 * size);
                self.add(Bit {
                    velocity: way,
                    life,
                    size,
                    solid: 0.68,
                    drag: 1.6,
                    fall: -0.35,
                    code: code::MIST,
                    ..lit(at, sprite, 0xf6f9ff)
                });
            }
            Burst::Dirt => {
                let v = way + self.any() * 0.5;
                self.puff(at, v, 0xa48f6c, (0.16 * size, 0.75 * size), 1.2, 0.5);
            }
            Burst::Spray if size < 1.0 => {
                let v = way + self.any() * 0.4;
                self.puff(at, v, 0xb7c1c8, (0.12 + 0.2 * size, 0.5 + size), 0.55, 0.38);
            }
            Burst::Spray => {
                for _ in 0..3 {
                    let v = way + self.any() * 1.2;
                    let at = at + self.any() * 0.6;
                    // Water comes down again. As a puff of smoke it would hang over the sea.
                    let (sprite, life) = (self.one(PUFFS), 1.1 * self.roll.between(0.85, 1.2));
                    let size = (0.3 * size, 0.9 * size);
                    self.add(Bit { velocity: v, life, size, solid: 0.7, drag: 1.6, fall: 7.0, ..lit(at, sprite, 0xdfe8ec) });
                }
                for _ in 0..5 {
                    let v = way * self.roll.between(0.8, 1.4) + self.any() * 1.6;
                    self.add(Bit { velocity: v, life: 1.3, size: (0.05, 0.07), fall: GRAVITY, ..lit(at, Sprite::PuffB, 0xe6eef2) });
                }
            }
            Burst::Leaf => {
                let hex = LEAVES[((self.roll.unit() * LEAVES.len() as f32) as usize).min(LEAVES.len() - 1)];
                let half = self.roll.between(0.045, 0.085);
                let (velocity, life) = (way + self.any() * 0.8, self.roll.between(2.2, 3.6));
                self.add(Bit { velocity, life, size: (half, half), drag: 1.5, fall: 1.1, floor: 0.2, ..lit(at, Sprite::Shard, hex) });
            }
        }
    }

    /// One puff of tyre smoke in a colour of its own.
    pub fn coloured(&mut self, at: Vec3, way: Vec3, hex: u32) {
        let v = drift(way) * self.roll.between(0.7, 1.1);
        self.puff(at, v, hex, (0.16, 0.95), 2.2, 0.72);
    }
    fn puff(&mut self, at: Vec3, velocity: Vec3, hex: u32, size: (f32, f32), life: f32, solid: f32) {
        let sprite = self.one(PUFFS);
        let life = life * self.roll.between(0.85, 1.2);
        self.add(Bit { velocity, life, size, solid, drag: 1.6, fall: -0.35, ..lit(at, sprite, hex) });
    }
    fn crumb(&mut self, at: Vec3, velocity: Vec3, hex: u32, half: f32) {
        self.add(Bit { velocity, life: 0.6, size: (half, half), fall: GRAVITY, floor: at.y, ..lit(at, Sprite::Block, hex) });
    }
    fn ring(&mut self, at: Vec3, from: f32, to: f32, life: f32) {
        self.add(Bit { life, size: (from, to), solid: 0.8, shape: Form::Flat, ..lit(at + Vec3::Y * 0.02, Sprite::Ring, 0xc6d8e2) });
    }
    fn flame(&mut self, at: Vec3, way: Vec3, size: f32) {
        for _ in 0..self.count(1.0, 2.0) {
            let off = self.any() * Vec3::new(0.35, 0.1, 0.35) * size;
            let sprite = self.one(FLAMES);
            let half = 0.42 * size * self.roll.between(0.7, 1.2);
            let life = 0.6 * self.roll.between(0.7, 1.15);
            let velocity = way * self.roll.between(0.5, 1.0);
            self.add(Bit {
                velocity,
                life,
                size: (half, half * 0.35),
                drag: 0.6,
                ..shine(at + off + Vec3::Y * half * 0.6, sprite, 0xffffff)
            });
        }
    }
    fn blast(&mut self, at: Vec3, size: f32) {
        self.add(Bit { life: 0.14, size: (2.2 * size, 3.4 * size), solid: 0.9, ..shine(at + Vec3::Y * 0.8, Sprite::Halo, 0xfff0c0) });
        for _ in 0..self.count(9.0, 14.0) {
            let v = self.near(Vec3::Y * 0.5, 1.0) * self.roll.between(3.0, 8.0) * size.sqrt();
            let sprite = self.one(FLAMES);
            let life = self.roll.between(0.35, 0.8);
            let half = 0.9 * size * self.roll.between(0.6, 1.2);
            self.add(Bit { velocity: v, life, size: (half, half * 0.4), drag: 3.0, ..shine(at + Vec3::Y * 0.5, sprite, 0xffffff) });
        }
        for _ in 0..self.count(10.0, 18.0) {
            let v = self.near(Vec3::Y * 0.8, 1.0) * self.roll.between(8.0, 16.0);
            let life = self.roll.between(0.4, 0.9);
            self.add(Bit {
                velocity: v,
                life,
                size: (0.035, 0.015),
                fall: GRAVITY,
                floor: at.y,
                shape: Form::Streak(0.03),
                ..shine(at + Vec3::Y * 0.4, Sprite::Block, 0xffc45a)
            });
        }
        for _ in 0..7 {
            let v = self.near(Vec3::Y, 0.8) * self.roll.between(1.0, 2.6);
            let off = self.any() * 0.9 * size;
            self.puff(at + off + Vec3::Y * 0.9, v, 0x2b2927, (0.9 * size, 2.3 * size), 4.6, 0.9);
        }
        let half = Vec3::Z * 1.7 * size;
        self.mark(Mark {
            from: at - half,
            to: at + half,
            normal: Vec3::Y,
            half: 1.7 * size,
            age: 0.0,
            life: 90.0,
            sprite: Sprite::Scorch,
            solid: 0.9,
        });
        self.light(at + Vec3::Y * 1.5, 26.0 * size.min(1.5), Vec3::new(1.0, 0.62, 0.3) * 1.6, 0.6);
    }

    /// Raindrops hit the ground before the eye. `ground` gives its height, or nothing under a roof.
    pub fn rain(&mut self, eye: Vec3, forward: Vec3, amount: f32, dt: f32, ground: impl Fn(Vec2) -> Option<f32>) {
        self.due = (self.due + 110.0 * amount * dt).min(12.0);
        while self.due >= 1.0 {
            self.due -= 1.0;
            let (turn, far) = (self.roll.between(0.0, std::f32::consts::TAU), 11.0 * self.roll.unit().sqrt());
            let p = Vec2::new(eye.x + forward.x * 7.0 + turn.sin() * far, eye.z + forward.z * 7.0 + turn.cos() * far);
            if let Some(y) = ground(p) {
                self.burst(Burst::Drip, Vec3::new(p.x, y, p.y), Vec3::Y, 1.0);
            }
        }
    }

    /// Rubber from one place to the next.
    pub fn skid(&mut self, from: Vec3, to: Vec3, half: f32, solid: f32) {
        self.mark(Mark { from, to, normal: Vec3::Y, half, age: 0.0, life: 40.0, sprite: Sprite::Skid, solid });
    }

    /// What a bullet leaves in a wall or in the ground.
    pub fn hole(&mut self, at: Vec3, normal: Vec3) {
        let half = self.roll.between(0.055, 0.085);
        let along = normal.any_orthonormal_vector() * half;
        self.mark(Mark { from: at - along, to: at + along, normal, half, age: 0.0, life: 60.0, sprite: Sprite::Scorch, solid: 1.0 });
    }

    pub fn step(&mut self, dt: f32, wind: Vec2) {
        let wind = Vec3::new(wind.x, 0.0, wind.y) * 0.35;
        self.bits.retain_mut(|b| {
            b.age += dt;
            if b.drag > 0.0 {
                b.velocity += (wind - b.velocity * Vec3::new(1.0, 0.35, 1.0)) * (b.drag * dt).min(1.0);
            }
            b.velocity.y -= b.fall * dt;
            b.at += b.velocity * dt;
            if b.fall > 0.0 && b.at.y < b.floor {
                b.at.y = b.floor;
                b.velocity *= Vec3::new(0.4, -0.25, 0.4);
            }
            b.age < b.life
        });
        self.marks.iter_mut().for_each(|m| m.age += dt);
        self.lights.retain_mut(|l| {
            l.age += dt;
            l.age < l.life
        });
    }

    pub fn draw(&self, eye: Vec3, axes: [Vec3; 2], atlas: &Atlas, out: &mut Shape) {
        for m in &self.marks {
            let left = 1.0 - smooth(0.4, 1.0, m.age / m.life);
            let along = m.to - m.from;
            if left <= 0.01 || (m.from - eye).length_squared() > 90.0 * 90.0 || along.length_squared() < 1e-6 {
                continue;
            }
            let side = along.cross(m.normal).normalize_or(Vec3::X) * m.half;
            let up = m.normal * 0.025;
            let corners = [m.from - side + up, m.from + side + up, m.to + side + up, m.to - side + up];
            out.quad(corners, m.normal, atlas.sprite(m.sprite), Paint::new(0x17171a, code::MARK).solid(m.solid * left));
        }
        let (ahead, veil) = (axes[1].cross(axes[0]), self.veil(eye, axes, out.soft));
        for b in &self.bits {
            let (half, mut solid) = b.now();
            if b.is_puff() {
                solid *= thin((b.at - eye).dot(ahead), half);
                solid = if out.soft { 1.0 - (-veil * thick(solid)).exp() } else { solid * veil };
            }
            let paint = Paint { colour: b.colour, code: b.code, extra: 0 }.solid(solid);
            if paint.extra == 0 {
                continue;
            }
            let uv = atlas.sprite(b.sprite);
            let [right, up] = axes;
            match b.shape {
                Form::Round => out.sprite(b.at, right * half, up * half, uv, paint),
                Form::Flat => out.sprite(b.at, Vec3::X * half, Vec3::NEG_Z * half, uv, paint),
                Form::Streak(long) => line(out, eye, b.at, b.at - b.velocity * long, half, uv, paint),
                Form::Line(end) => line(out, eye, b.at, end, half, uv, paint),
            }
        }
    }

    /// What all puffs have to be thinned by so that they hide no more than [`VEIL`] of the picture. The dither is the same for all of
    /// them, so where two overlap only the more solid one counts. Blended ones hide more together, and it is [`thick`] that is thinned.
    fn veil(&self, eye: Vec3, [right, up]: [Vec3; 2], soft: bool) -> f32 {
        let (wide, high) = SQUARES;
        let mut squares = [0.0f32; SQUARES.0 * SQUARES.1];
        let ahead = up.cross(right);
        // One square is as wide as it is high.
        let square = 2.0 * TALL / high as f32;
        for b in self.bits.iter().filter(|b| b.is_puff()) {
            let ((half, solid), to) = (b.now(), b.at - eye);
            let deep = to.dot(ahead);
            let solid = solid * thin(deep, half);
            if solid <= 0.0 {
                continue;
            }
            // In squares from the upper left corner of the picture.
            let x = to.dot(right) / deep / square + wide as f32 / 2.0 - 0.5;
            let y = high as f32 / 2.0 - 0.5 - to.dot(up) / deep / square;
            let reach = half * 0.9 / deep / square;
            let span = |middle: f32, count: usize| {
                ((middle - reach).ceil().max(0.0) as usize)..((middle + reach + 1.0).floor().clamp(0.0, count as f32) as usize)
            };
            for j in span(y, high) {
                for i in span(x, wide) {
                    if (i as f32 - x).powi(2) + (j as f32 - y).powi(2) <= reach * reach {
                        let s = &mut squares[j * wide + i];
                        *s = if soft { *s + thick(solid) } else { s.max(solid) };
                    }
                }
            }
        }
        if soft {
            let hidden = |part: f32| squares.iter().map(|s| 1.0 - (-part * s).exp()).sum::<f32>() / squares.len() as f32;
            if hidden(1.0) <= VEIL {
                return 1.0;
            }
            // Halved until it is near enough.
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..10 {
                let middle = (low + high) / 2.0;
                if hidden(middle) > VEIL { high = middle } else { low = middle }
            }
            return low;
        }
        let hidden = squares.iter().sum::<f32>() / squares.len() as f32;
        if hidden > VEIL { VEIL / hidden } else { 1.0 }
    }

    /// The lights that matter most at the eye, together with the ones that burn on (sirens, fires).
    pub fn spots(&self, eye: Vec3, burning: &[Spot]) -> [[Vec4; 2]; SPOTS] {
        brightest(self.lights.iter().chain(burning), eye)
    }
}

/// The lights that count most for this eye.
pub fn brightest<'a>(lights: impl Iterator<Item = &'a Spot>, eye: Vec3) -> [[Vec4; 2]; SPOTS] {
    let mut all: Vec<(f32, [Vec4; 2])> = lights
        .map(|l| {
            let left = if l.life > 0.0 { (1.0 - l.age / l.life).max(0.0) } else { 1.0 };
            let colour = l.colour * left;
            let worth = colour.max_element() * l.reach / (8.0 + l.at.distance(eye));
            (worth, [l.at.extend(l.reach), colour.extend(0.0)])
        })
        .collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out = [[Vec4::ZERO; 2]; SPOTS];
    for (to, from) in out.iter_mut().zip(all) {
        *to = from.1;
    }
    out
}

/// How much is left of a puff `deep` metres before the eye: nothing where the camera would be inside it, and of a big one little
/// within a few metres, so that the player and whoever is near can be seen.
pub fn thin(deep: f32, half: f32) -> f32 {
    let outside = smooth(1.0, 3.5, deep / half.max(0.01));
    let big = smooth(0.3, 0.8, half);
    outside * (1.0 - big * (1.0 - smooth(1.5, 6.0, deep)))
}

/// How much smoke it takes to hide this share of what is behind it; that of two puffs, one before the other, adds up.
fn thick(solid: f32) -> f32 {
    -(1.0 - solid.min(0.98)).ln()
}

/// Smoke and flames go the way they are given, or straight up.
fn drift(way: Vec3) -> Vec3 {
    if way.length_squared() > 0.01 { way } else { Vec3::Y * 1.5 }
}

fn shine(at: Vec3, sprite: Sprite, hex: u32) -> Bit {
    Bit { code: code::GLOW, ..lit(at, sprite, hex) }
}
fn lit(at: Vec3, sprite: Sprite, hex: u32) -> Bit {
    Bit {
        at,
        velocity: Vec3::ZERO,
        age: 0.0,
        life: 0.1,
        size: (0.1, 0.1),
        sprite,
        code: code::PUFF,
        colour: rgb(hex),
        solid: 1.0,
        fall: 0.0,
        drag: 0.0,
        floor: f32::NEG_INFINITY,
        shape: Form::Round,
    }
}

/// A line that turns its flat side to the eye and stays about a pixel wide in the distance.
fn line(out: &mut Shape, eye: Vec3, a: Vec3, b: Vec3, half: f32, uv: [f32; 4], paint: Paint) {
    let side = |p: Vec3| {
        let to = p - eye;
        // At least a pixel wide far away, and no wall when it passes right by the eye.
        let far = to.length();
        (b - a).cross(to).normalize_or_zero() * half.min(far * 0.008).max(far * 0.0018)
    };
    // It is thin where it passes the eye, however far the end behind it is.
    let part = (eye - a).dot(b - a) / (b - a).length_squared().max(1e-6);
    let middle = a.lerp(b, part.clamp(0.0, 1.0));
    let mut piece = |a: Vec3, b: Vec3| {
        let (s, t) = (side(a), side(b));
        out.quad([a - s, a + s, b + t, b - t], Vec3::Y, uv, paint);
    };
    // Only a long line close by needs two pieces for that.
    if a.distance_squared(b) > 16.0 && (0.01..0.99).contains(&part) && middle.distance_squared(eye) < 100.0 {
        piece(a, middle);
        piece(middle, b);
    } else {
        piece(a, b);
    }
}

/// A beam is drawn in so many pieces.
const BEAM: usize = 8;

/// A soft shine at a lamp, drawn a little towards the eye so that the lamp does not cover it.
pub fn halo(out: &mut Shape, eye: Vec3, at: Vec3, half: f32, colour: [u8; 3], solid: f32, axes: [Vec3; 2], atlas: &Atlas) {
    let near = at + (eye - at).normalize_or_zero() * 0.2;
    let paint = Paint { colour, code: code::GLOW, extra: 0 }.solid(solid);
    out.sprite(near, axes[0] * half, axes[1] * half, atlas.sprite(Sprite::Halo), paint);
}

/// How strongly a beam shines into an eye: 0 beside it, 1 where it points nearly there; also from below, at the foot of a pier.
pub fn dazzles(beam: &Beam, eye: Vec3) -> f32 {
    let to = (eye - beam.at).normalize_or_zero();
    ((to.dot(beam.way) - 0.90) / 0.07).clamp(0.0, 1.0)
}

/// A beam in the air, softer towards its sides and its end, and the flash of its lamp when it points at the eye.
pub fn beam(out: &mut Shape, eye: Vec3, beam: &Beam, solid: f32, axes: [Vec3; 2], atlas: &Atlas) {
    let [_, r, g, b] = beam.colour.to_be_bytes();
    let flash = dazzles(beam, eye) * solid;
    if flash > 0.05 {
        // Before the glass, which would hide it.
        let before = beam.at + (eye - beam.at).normalize_or_zero() * beam.glass;
        halo(out, eye, before, 1.2 + eye.distance(beam.at) * 0.012, [r, g, b], flash, axes, atlas);
    }
    let paint = Paint { colour: [r, g, b], code: code::GLOW, extra: 0 };
    // The upper half of the soft shine, drawn out: full at the lamp, nothing at the end.
    let [u0, v0, u1, v1] = atlas.sprite(Sprite::Halo);
    let edge = |i: usize| {
        let share = i as f32 / BEAM as f32;
        let middle = beam.at + beam.way * (beam.glass + beam.long * share);
        let side = beam.way.cross(middle - eye).normalize_or_zero() * (0.7 + 0.05 * beam.long * share);
        (middle, side, (v0 + v1) / 2.0 + (v0 - v1) / 2.0 * share)
    };
    for i in 0..BEAM {
        let ((a, s, va), (b, t, vb)) = (edge(i), edge(i + 1));
        // No wall of light where it goes past close by the eye.
        let near = ((a.distance(eye).min(b.distance(eye)) - 3.0) / 14.0).clamp(0.0, 1.0);
        out.quad([a - s, a + s, b + t, b - t], Vec3::Y, [u0, vb, u1, va], paint.solid(solid * 0.6 * near));
    }
}

/// The light a car's lamps throw on the road ahead of it: the colour of lit asphalt, not that of the lamp.
pub fn road_light(out: &mut Shape, nose: Vec3, way: Vec3, solid: f32, atlas: &Atlas) {
    let side = way.cross(Vec3::Y) * 3.0;
    let (a, b) = (nose + way * 0.6 + Vec3::Y * 0.03, nose + way * 15.0 + Vec3::Y * 0.03);
    let paint = Paint::new(0xa89e86, code::GLOW).solid(solid);
    out.quad([a - side * 0.6, a + side * 0.6, b + side, b - side], Vec3::Y, atlas.sprite(Sprite::Halo), paint);
}

/// The crooked line of a lightning strike, far away over the roofs.
pub fn bolt(out: &mut Shape, eye: Vec3, way: Vec2, seed: u64, solid: f32, atlas: &Atlas) {
    let mut roll = Roll(seed);
    let side = Vec3::new(way.y, 0.0, -way.x);
    let mut at = eye.with_y(0.0) + Vec3::new(way.x, 0.0, way.y) * 640.0 + Vec3::Y * 330.0;
    let paint = Paint::new(0xe8ecff, code::GLOW).solid(solid);
    let uv = atlas.sprite(Sprite::Block);
    for step in 0..9 {
        let next = at + side * roll.both() * 32.0 - Vec3::Y * 38.0;
        line(out, eye, at, next, 1.5, uv, paint);
        if step % 3 == 1 {
            line(out, eye, next, next + side * roll.both() * 60.0 - Vec3::Y * 34.0, 0.9, uv, paint.solid(solid * 0.6));
        }
        at = next;
    }
}

/// The two blue lamps of a siren, left and right: a double flash on one side, then on the other.
pub fn siren(seconds: f64, own: u32) -> [f32; 2] {
    let t = (seconds * 1.9 + own as f64 * 0.37).fract() as f32;
    let on = |t: f32| if (0.0..0.10).contains(&t) || (0.16..0.27).contains(&t) { 1.0 } else { 0.0 };
    [on(t), on(t - 0.5)]
}
/// On for half of each blink.
pub fn blinks(seconds: f64) -> bool {
    (seconds * 1.5).fract() < 0.5
}

/// What a car shows of its lamps.
#[derive(Clone, Copy, Debug, Default)]
pub struct CarLamps {
    /// On the road, under its middle.
    pub at: Vec3,
    pub yaw: f32,
    /// Half its width, height and length.
    pub half: Vec3,
    pub on: bool,
    pub brake: bool,
    /// -1 left, 1 right, 2 both.
    pub blinker: i8,
    pub siren: bool,
    /// A free taxi's sign on the roof.
    pub sign: bool,
    /// The driven car's beam is in the shaders, so it needs no light on the road.
    pub beam: bool,
    pub own: u32,
}
impl CarLamps {
    pub fn way(&self) -> Vec3 {
        crate::mesh::facing(self.yaw)
    }
    /// The blue light a siren throws on the street around it.
    pub fn flash(&self, seconds: f64, night: f32) -> Option<Spot> {
        let [left, right] = siren(seconds, self.own);
        let bright = (left + right) * (0.3 + 0.7 * night);
        let lit = self.siren && bright > 0.0;
        lit.then(|| Spot::now(self.at + Vec3::Y * (self.half.y * 2.0 + 0.4), 15.0, Vec3::new(0.16, 0.34, 1.0) * 0.9 * bright))
    }

    /// What the wet street shows of its lamps.
    pub fn mirrors(&self, seconds: f64, eye: Vec3, out: &mut Shape) {
        let ahead = self.way();
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        let high = (self.half.y * 0.9).min(0.8);
        let place = |z: f32, x: f32| self.at + ahead * self.half.z * z + right * self.half.x * x;
        let mut lamp = |z: f32, x: f32, up: f32, half: f32, hex: u32| out.streak(place(z, x), ahead * z.signum(), half, up, rgb(hex));
        let sides: &[f32] = if self.half.x < 0.55 { &[0.0] } else { &[-0.72, 0.72] };
        for &x in sides {
            // Whoever sits behind the wheel does not see his own.
            if self.on && !self.beam {
                lamp(1.0, x, high, 0.20, 0xfff1d0);
            }
            if self.on || self.brake {
                lamp(-1.0, x, high + 0.1, 0.15, if self.brake { 0xff3a20 } else { 0xa8281c });
            }
        }
        if self.siren && siren(seconds, self.own).iter().any(|on| *on > 0.0) {
            let faces = (eye - self.at).with_y(0.0).normalize_or(ahead);
            out.streak(self.at, faces, 0.6, self.half.y * 2.0, rgb(0x3f7dff));
        }
    }

    pub fn draw(&self, seconds: f64, dark: f32, eye: Vec3, axes: [Vec3; 2], atlas: &Atlas, out: &mut Shape) {
        let ahead = self.way();
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        let place = |z: f32, x: f32, up: f32| self.at + ahead * self.half.z * z + right * self.half.x * x + Vec3::Y * up;
        let far = eye.distance(self.at);
        // A lamp shines most at those it looks at.
        let mut shine = |at: Vec3, looks: Vec3, hex: u32, half: f32, solid: f32| {
            let seen = smooth(0.0, 0.7, (eye - at).normalize_or_zero().dot(looks));
            if seen * solid > 0.06 {
                halo(out, eye, at, half * (0.6 + 0.4 * seen) + far * 0.004, rgb(hex), solid * seen, axes, atlas);
            }
        };
        // Motorbikes have one of each.
        let sides: &[f32] = if self.half.x < 0.55 { &[0.0] } else { &[-0.72, 0.72] };
        let high = (self.half.y * 0.9).min(0.8);
        for &x in sides {
            if self.on {
                shine(place(1.0, x, high), ahead, 0xfff1d0, 0.62, 0.95 * dark);
                shine(place(-1.0, x, high + 0.1), -ahead, 0xff2a18, 0.34, 0.5 * dark);
            }
            if self.brake {
                shine(place(-1.0, x, high + 0.1), -ahead, 0xff3a20, 0.46, 0.45 + 0.45 * dark);
            }
        }
        if self.blinker != 0 && blinks(seconds + self.own as f64 * 0.13) {
            for x in [-1.0f32, 1.0] {
                if self.blinker == 2 || self.blinker as f32 == x {
                    shine(place(1.0, x * 0.9, high), ahead, 0xffa020, 0.3, 0.8);
                    shine(place(-1.0, x * 0.9, high), -ahead, 0xffa020, 0.3, 0.8);
                }
            }
        }
        if self.siren {
            for (x, on) in [-0.4, 0.4].into_iter().zip(siren(seconds, self.own)) {
                if on > 0.0 {
                    let at = place(-0.05, x, self.half.y * 2.0 + 0.1);
                    halo(out, eye, at, 0.55 + 0.5 * dark + far * 0.006, rgb(0x3f7dff), 0.9, axes, atlas);
                }
            }
        }
        if self.sign && dark > 0.05 {
            let at = place(0.0, 0.0, self.half.y * 2.0 - 0.07);
            halo(out, eye, at, 0.42 + far * 0.004, rgb(0xffd488), 0.7 * dark, axes, atlas);
        }
        if self.on && !self.beam && far < 80.0 {
            road_light(out, place(1.0, 0.0, 0.0), ahead, 0.55 * dark, atlas);
        }
    }
}
