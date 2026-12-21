//! Short effects from one pool of sprites with a hard cap. When it is full, the sprite nearest its end makes room. Marks on the
//! ground have their own ring, and at most four spots of light reach the shaders.

use crate::{
    Roll,
    art::{Atlas, Sprite},
    look::smooth,
    mesh::{Paint, Shape, code, rgb},
    wants::SPOTS,
};
use glam::{Vec2, Vec3, Vec4};

/// Hard caps.
pub const BITS: usize = 512;
pub const MARKS: usize = 320;
pub const LIGHTS: usize = 24;

/// The kinds of `oc_contract::Fx`, and the ones only this crate starts.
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
}
impl Burst {
    pub const ALL: [Burst; 11] = [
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

/// A mark on the ground.
#[derive(Clone, Copy, Debug)]
struct Mark {
    from: Vec3,
    to: Vec3,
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

#[derive(Clone, Debug)]
pub struct Pool {
    bits: Vec<Bit>,
    marks: Vec<Mark>,
    next_mark: usize,
    lights: Vec<Spot>,
    roll: Roll,
}

impl Default for Pool {
    fn default() -> Pool {
        Pool { bits: Vec::with_capacity(BITS), marks: Vec::with_capacity(MARKS), next_mark: 0, lights: Vec::new(), roll: Roll(5) }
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

    /// Something happens at `at`. `way` is where it goes or, off a surface, its normal; `size` is 1 for the usual.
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
                let v = up * self.roll.between(0.6, 1.2);
                self.puff(at, v, 0xb9b8b4, (0.35 * size, 1.2 * size), 2.6, 0.75);
            }
            Burst::Flame => self.flame(at, size),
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
        }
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
    fn flame(&mut self, at: Vec3, size: f32) {
        for _ in 0..self.count(1.0, 2.0) {
            let off = self.any() * Vec3::new(0.35, 0.1, 0.35) * size;
            let sprite = self.one(FLAMES);
            let half = 0.42 * size * self.roll.between(0.7, 1.2);
            let life = 0.6 * self.roll.between(0.7, 1.15);
            let velocity = Vec3::Y * self.roll.between(0.8, 1.5);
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
        self.mark(Mark { from: at - half, to: at + half, half: 1.7 * size, age: 0.0, life: 90.0, sprite: Sprite::Scorch, solid: 0.9 });
        self.light(at + Vec3::Y * 1.5, 26.0 * size.min(1.5), Vec3::new(1.0, 0.62, 0.3) * 1.6, 0.6);
    }

    /// Rubber from one place to the next.
    pub fn skid(&mut self, from: Vec3, to: Vec3, half: f32, solid: f32) {
        self.mark(Mark { from, to, half, age: 0.0, life: 40.0, sprite: Sprite::Skid, solid });
    }

    /// What a hurt car gives off. `shape` is 1 for a new one; `moment` counts seconds, with an offset for each car.
    pub fn car(&mut self, bonnet: Vec3, velocity: Vec3, shape: f32, on_fire: bool, moment: f64, dt: f32) {
        // Things happen `rate` times a second, at the car's own moments, so no car needs a counter.
        let due = |rate: f64| (moment * rate).floor() != ((moment - dt as f64) * rate).floor();
        let carried = velocity * 0.35;
        if on_fire {
            if due(9.0) {
                self.flame(bonnet, 1.0);
            }
            if due(4.0) {
                let v = carried + Vec3::Y * self.roll.between(1.2, 1.8);
                self.puff(bonnet + Vec3::Y * 0.7, v, 0x2a2826, (0.5, 1.6), 4.2, 0.85);
            }
        } else if shape < 0.35 {
            let worse = 1.0 - shape.max(0.0) / 0.35;
            if due(3.0 + 3.0 * worse as f64) {
                let v = carried + Vec3::Y * self.roll.between(0.8, 1.2);
                let black = shape < 0.16;
                let (hex, end, life) = if black { (0x34312e, 1.3, 3.8) } else { (0xc7c7c2, 0.85, 2.6) };
                self.puff(bonnet, v, hex, (0.22, end), life, 0.45 + 0.3 * worse);
            }
        }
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
            let side = along.cross(Vec3::Y).normalize_or(Vec3::X) * m.half;
            let up = Vec3::Y * 0.025;
            let corners = [m.from - side + up, m.from + side + up, m.to + side + up, m.to - side + up];
            out.quad(corners, Vec3::Y, atlas.sprite(m.sprite), Paint::new(0x17171a, code::MARK).solid(m.solid * left));
        }
        for b in &self.bits {
            let t = b.age / b.life;
            // Big puffs swell at once and then slowly; everything thins out at the end.
            let half = b.size.0 + (b.size.1 - b.size.0) * (1.0 - (1.0 - t) * (1.0 - t));
            let paint = Paint { colour: b.colour, code: b.code, extra: 0 }.solid(b.solid * (1.0 - smooth(0.5, 1.0, t)));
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

    /// The lights that matter most at the eye, together with the ones that burn on (sirens, fires).
    pub fn spots(&self, eye: Vec3, burning: &[Spot]) -> [[Vec4; 2]; SPOTS] {
        let mut all: Vec<(f32, [Vec4; 2])> = self
            .lights
            .iter()
            .chain(burning)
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
        (b - a).cross(to).normalize_or_zero() * half.max(to.length() * 0.0018)
    };
    let (s, t) = (side(a), side(b));
    out.quad([a - s, a + s, b + t, b - t], Vec3::Y, uv, paint);
}

/// A soft shine at a lamp, drawn a little towards the eye so that the lamp does not cover it.
pub fn halo(out: &mut Shape, eye: Vec3, at: Vec3, half: f32, colour: [u8; 3], solid: f32, axes: [Vec3; 2], atlas: &Atlas) {
    let near = at + (eye - at).normalize_or_zero() * 0.2;
    let paint = Paint { colour, code: code::GLOW, extra: 0 }.solid(solid);
    out.sprite(near, axes[0] * half, axes[1] * half, atlas.sprite(Sprite::Halo), paint);
}

/// The light a car's lamps throw on the road ahead of it.
pub fn road_light(out: &mut Shape, nose: Vec3, way: Vec3, solid: f32, atlas: &Atlas) {
    let side = way.cross(Vec3::Y) * 2.4;
    let (a, b) = (nose + way * 0.6 + Vec3::Y * 0.03, nose + way * 13.0 + Vec3::Y * 0.03);
    let paint = Paint::new(0xfff0c8, code::GLOW).solid(solid);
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
