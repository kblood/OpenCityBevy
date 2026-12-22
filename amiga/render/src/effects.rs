//! Short effects as a small pool of puffs: muzzle flashes, sparks, smoke, fire. When it is full, what is nearest its end makes room.

use crate::{
    city::Mover,
    fixed::*,
    front::V3,
    models::{DUST, FLAME, GLASS, PUFF, SMOKE, SOOT, SPARK},
};
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Burst {
    Muzzle,
    /// `way` is the whole line of the shot.
    Tracer,
    Dust,
    Spark,
    Glass,
    Smoke,
    Flame,
    Splash,
    Skid,
    Blast,
}

#[derive(Clone, Copy, Debug)]
struct Bit {
    at: V3,
    /// Metres a second.
    way: V3,
    /// Radius when born and at its largest; in the last third it shrinks to nothing.
    size: (Fx, Fx),
    age: Fx,
    life: Fx,
    /// Metres a second squared, downwards.
    fall: Fx,
    material: u8,
}

pub struct Effects {
    bits: Vec<Bit>,
    most: usize,
    dice: u32,
}

/// Hundredths to 16.16.
const fn h(v: i32) -> Fx {
    v * 65536 / 100
}
const STILL: V3 = V3 { x: 0, y: 0, z: 0 };

impl Effects {
    /// `most` puffs at once: 64 is plenty, 24 will do for a slow machine.
    pub fn new(most: usize) -> Effects {
        Effects { bits: Vec::with_capacity(most), most, dice: 0x2545_F491 }
    }
    pub fn len(&self) -> usize {
        self.bits.len()
    }
    pub fn is_empty(&self) -> bool {
        self.bits.is_empty()
    }

    /// Between -1 and 1.
    fn roll(&mut self) -> Fx {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 15) as i32 - ONE
    }
    fn any(&mut self, reach: Fx) -> V3 {
        let [x, y, z] = [self.roll(), self.roll(), self.roll()].map(|v| mul(v, reach));
        V3 { x, y, z }
    }

    fn add(&mut self, bit: Bit) {
        if self.bits.len() < self.most {
            return self.bits.push(bit);
        }
        if let Some(old) = self.bits.iter_mut().min_by_key(|b| b.life - b.age) {
            *old = bit;
        }
    }

    /// `size` is 1 for the usual thing. `way` is a direction or a speed, in 16.16.
    pub fn burst(&mut self, kind: Burst, at: V3, way: V3, size: Fx) {
        let size = if size > 0 { size.min(metres(4)) } else { ONE };
        // Few and large on a slow machine.
        let few = self.most < 48;
        let s = |v: i32| mul(h(v), size);
        let rise = |up: Fx| V3 { y: up, ..STILL };
        let bit = |at: V3, way: V3, size: (Fx, Fx), life: Fx, fall: Fx, material: u8| Bit { at, way, size, age: 0, life, fall, material };
        match kind {
            Burst::Muzzle => {
                self.add(bit(at, STILL, (s(24), s(30)), h(7), 0, FLAME));
                self.add(bit(at, STILL, (s(12), s(17)), h(7), 0, SPARK));
            }
            Burst::Tracer => {
                let dots = if few { 2 } else { 5 };
                for i in 1..=dots {
                    let on = |a: Fx, w: Fx| a + w / (dots + 1) * i;
                    let at = V3 { x: on(at.x, way.x), y: on(at.y, way.y), z: on(at.z, way.z) };
                    self.add(bit(at, STILL, (h(4), h(4)), h(6), 0, SPARK));
                }
            }
            Burst::Dust | Burst::Skid => {
                for _ in 0..if few || kind == Burst::Skid { 1 } else { 2 } {
                    let way = self.any(h(50));
                    let material = if kind == Burst::Skid { SMOKE } else { DUST };
                    self.add(bit(at, V3 { y: way.y.abs() + h(30), ..way }, (s(8), s(34)), h(70), 0, material));
                }
            }
            Burst::Spark | Burst::Glass | Burst::Splash => {
                let (material, count) = match kind {
                    Burst::Spark => (SPARK, 4),
                    Burst::Glass => (GLASS, 5),
                    _ => (SMOKE, 5),
                };
                for _ in 0..if few { 2 } else { count } {
                    let way = self.any(h(240));
                    let up = way.y.abs() + if kind == Burst::Spark { h(80) } else { h(160) };
                    self.add(bit(at, V3 { y: up, ..way }, (s(5), s(6)), h(45), h(1180), material));
                }
            }
            Burst::Smoke => {
                // Big smoke is black: a hurt engine starts white and small.
                let material = if size < h(80) { SMOKE } else { SOOT };
                let way = self.any(h(25));
                self.add(bit(at, V3 { y: h(95), ..way }, (s(22), s(80)), h(220), 0, material));
            }
            Burst::Flame => {
                let off = self.any(s(25));
                let at = V3 { x: at.x + off.x, y: at.y + s(20), z: at.z + off.z };
                self.add(bit(at, rise(h(120)), (s(30), s(42)), h(50), 0, FLAME));
                self.add(bit(at, rise(h(90)), (s(14), s(20)), h(40), 0, SPARK));
            }
            Burst::Blast => {
                let middle = V3 { y: at.y + s(80), ..at };
                self.add(bit(middle, STILL, (s(180), s(260)), h(12), 0, SPARK));
                for i in 0..if few { 5 } else { 12 } {
                    let way = self.any(h(380));
                    let way = V3 { y: way.y.abs(), ..way };
                    if i % 2 == 0 {
                        self.add(bit(middle, way, (s(60), s(120)), h(65), 0, FLAME));
                    } else {
                        let way = V3 { x: way.x / 3, y: way.y / 2 + h(110), z: way.z / 3 };
                        self.add(bit(middle, way, (s(60), s(210)), h(280), 0, SOOT));
                    }
                }
            }
        }
    }

    /// `dt` in seconds, 16.16.
    pub fn step(&mut self, dt: Fx) {
        self.bits.retain_mut(|b| {
            b.age += dt;
            b.way.y -= mul(b.fall, dt);
            b.at.x += mul(b.way.x, dt);
            b.at.y += mul(b.way.y, dt);
            b.at.z += mul(b.way.z, dt);
            b.age < b.life && b.at.y > -metres(4)
        });
    }

    /// Adds what is to be drawn now. What glows comes a little towards the eye, so that it lies before its flame.
    pub fn show(&self, r: &Reciprocals, eye: V3, movers: &mut Vec<Mover>) {
        movers.extend(self.bits.iter().map(|b| {
            // Up to two thirds of its life it grows, fast at first; then it goes.
            let t = r.div(b.age, b.life, 16).min(ONE);
            let (early, late) = (ONE * 2 / 3, ONE - t);
            let radius = if t < early {
                let left = ONE - t * 3 / 2;
                b.size.1 + mul(b.size.0 - b.size.1, mul(left, left))
            } else {
                mul(b.size.1, late * 3)
            };
            let mut at = b.at;
            if b.material == SPARK {
                let (dx, dy, dz) = (eye.x - at.x, eye.y - at.y, eye.z - at.z);
                let (x, z) = (dx.abs(), dz.abs());
                let part = r.div(radius * 3, (x.max(z) + x.min(z) / 2).max(radius * 6), 16);
                at = V3 { x: at.x + mul(dx, part), y: at.y + mul(dy, part), z: at.z + mul(dz, part) };
            }
            let radius = (radius >> 8).clamp(1, 65535) as u16;
            Mover { x: at.x, z: at.z, y: at.y, yaw: 0, kind: PUFF, material: b.material, size: [radius; 3] }
        }));
    }
}
