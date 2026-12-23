//! Prints in the grass: they come from the animals' owner, are drawn and read here, and fade.

use crate::{
    kinds::{Foot, foot},
    model::{Batch, Part},
    way::{Luck, compass, flat, left, lift},
};
use glam::{Affine3A, Quat, Vec2, Vec3};

/// So many at once; a new one takes the place of the oldest.
pub const MOST: usize = 160;
/// Gone after so many seconds.
pub const LASTS: f32 = 600.0;
/// Drawn this near, and read this near.
const DRAWN: f32 = 26.0;
const READ: f32 = 1.7;
/// Whoever has read them is not asked again at every step.
const KNOWN: f32 = 14.0;

#[derive(Clone, Copy, Debug)]
pub struct Print {
    pub kind: &'static str,
    pub at: Vec3,
    pub yaw: f32,
    pub hurt: bool,
    pub age: f32,
    /// Counts up, for what lies beside it.
    number: u32,
}

/// Prints and what lies in the grass, by the foot that made them.
pub struct Shapes {
    feet: [Part; 6],
    dung: Part,
    broken: Part,
    maize: Part,
    seed: Part,
}

#[derive(Default)]
pub struct Trail {
    prints: Vec<Print>,
    next: usize,
    number: u32,
    /// What was read last, and how long ago.
    pub read: Option<(&'static str, f32)>,
}

impl Trail {
    pub fn all(&self) -> &[Print] {
        &self.prints
    }
    /// Whether any of them is drawn from there, or from a few steps on.
    pub fn seen(&self, eye: Vec3) -> bool {
        self.prints.iter().any(|p| p.at.distance_squared(eye) < (DRAWN + 5.0) * (DRAWN + 5.0))
    }
    pub fn tread(&mut self, kind: &'static str, at: Vec3, yaw: f32, hurt: bool, age: f32) {
        self.number += 1;
        let print = Print { kind, at, yaw, hurt, age, number: self.number };
        if self.prints.len() < MOST {
            self.next = self.prints.len();
            self.prints.push(print);
        } else {
            self.next = (self.next + 1) % MOST;
            self.prints[self.next] = print;
        }
    }

    pub fn advance(&mut self, dt: f32) {
        self.prints.iter_mut().for_each(|p| p.age += dt);
        if self.prints.iter().any(|p| p.age > LASTS) {
            // In a full ring the oldest is behind the newest: turned round, it stays so.
            if self.prints.len() == MOST {
                self.prints.rotate_left((self.next + 1) % MOST);
            }
            self.prints.retain(|p| p.age <= LASTS);
        }
        if let Some(read) = &mut self.read {
            read.1 += dt;
        }
    }

    /// The print to read here. Tracks of one that was hit can always be read: they matter.
    pub fn here(&self, at: Vec3) -> Option<&Print> {
        let known = |p: &Print| !p.hurt && self.read.is_some_and(|r| r.0 == p.kind && r.1 < KNOWN);
        let near = self.prints.iter().filter(|p| flat(p.at - at).length() < READ && !known(p) && p.age < LASTS * 0.8);
        // The newest of the nearest kind leads on.
        near.filter(|p| !p.hurt || self.read.is_none_or(|r| r.1 > 3.0)).max_by(|a, b| b.age.total_cmp(&a.age))
    }

    /// What somebody sees who kneels down there.
    pub fn read(&mut self, at: Vec3) -> Option<String> {
        let p = *self.here(at)?;
        self.read = Some((p.kind, 0.0));
        let age = match p.age {
            a if a < 45.0 => "just now",
            a if a < 150.0 => "a minute or two old",
            a if a < 360.0 => "some minutes old",
            _ => "nearly gone",
        };
        let way = compass(crate::way::ahead(p.yaw));
        let mut name = p.kind.to_string();
        name[..1].make_ascii_uppercase();
        Some(if p.hurt {
            format!("{name}, limping, {way}. It will not get far. Follow the broken grass.")
        } else {
            format!("{name}, {age}, going {way}.")
        })
    }

    pub fn draw(&self, shapes: &Shapes, eye: Vec3, out: &mut Batch) {
        for p in self.prints.iter().filter(|p| p.at.distance_squared(eye) < DRAWN * DRAWN) {
            // The grass stands up again.
            let left = 1.0 - (p.age / LASTS).powi(2);
            let place = |size: f32, at: Vec3, yaw: f32| {
                Affine3A::from_scale_rotation_translation(Vec3::new(size, 1.0, size), Quat::from_rotation_y(yaw), at)
            };
            let ground = p.at + Vec3::Y * 0.03;
            out.part(&shapes.feet[shape_of(foot(p.kind))], &place(0.55 + 0.45 * left, ground, p.yaw));
            if p.hurt && left > 0.4 {
                out.part(&shapes.broken, &place(1.0, p.at, p.yaw + p.number as f32));
            } else if p.number % 7 == 3 && left > 0.3 {
                let side = lift(left_of(p.yaw) * 0.25, 0.02);
                out.part(&shapes.dung, &place(if p.kind == "rabbit" { 0.45 } else { 1.0 }, p.at + side, p.yaw));
            }
        }
    }
}

fn left_of(yaw: f32) -> Vec2 {
    left(crate::way::ahead(yaw))
}

fn shape_of(foot: Foot) -> usize {
    match foot {
        Foot::Hoof { heavy: false } => 0,
        Foot::Hoof { heavy: true } => 1,
        Foot::Paw => 2,
        Foot::Bear => 3,
        Foot::Hop => 4,
        Foot::Tail => 5,
    }
}

const EARTH: u32 = 0x4a4026;
const DEEP: u32 = 0x382f1c;

/// Everything is larger than life, or it would be thinner than a dot of the picture.
fn feet(foot: Foot) -> Part {
    let mut p = Part::default();
    let mut pad = |x: f32, z: f32, w: f32, l: f32, c: u32| p.patch(Vec2::new(x, z), Vec2::new(w, l) / 2.0, c);
    match foot {
        Foot::Hoof { heavy } => {
            let wide = if heavy { 1.2 } else { 1.0 };
            for (x, z) in [(-0.13, -0.32), (0.13, 0.28)] {
                for half in [-1.0, 1.0] {
                    pad(x + half * 0.034 * wide, z, 0.052 * wide, 0.16, EARTH);
                    if heavy {
                        pad(x + half * 0.075, z - 0.13, 0.036, 0.05, DEEP);
                    }
                }
            }
        }
        Foot::Paw | Foot::Bear => {
            let big = if foot == Foot::Bear { 2.0 } else { 1.0 };
            for (x, z) in [(-0.1 * big, -0.24), (0.1 * big, 0.24)] {
                pad(x, z, 0.1 * big, 0.09 * big, EARTH);
                for i in 0..4 {
                    let t = i as f32 - 1.5;
                    pad(x + t * 0.037 * big, z + (0.09 - 0.012 * t * t) * big, 0.027 * big, 0.04 * big, EARTH);
                    if foot == Foot::Bear {
                        pad(x + t * 0.08, z + 0.27 - 0.03 * t * t, 0.018, 0.05, DEEP);
                    }
                }
            }
        }
        Foot::Hop => {
            for (x, z, l) in [(-0.06, 0.12, 0.14), (0.06, 0.12, 0.14), (-0.02, -0.12, 0.06), (0.025, -0.22, 0.06)] {
                pad(x, z, 0.05, l, EARTH);
            }
        }
        Foot::Tail => {
            pad(0.0, 0.0, 0.07, 2.0, EARTH);
            for (x, z) in [(-0.34, -0.5), (0.34, 0.1), (-0.34, 0.6)] {
                for t in [-1.0, 0.0, 1.0] {
                    pad(x + t * 0.06, z + 0.05 - 0.03 * f32::abs(t), 0.045, 0.16, DEEP);
                }
            }
        }
    }
    p
}

impl Default for Shapes {
    fn default() -> Shapes {
        let order = [Foot::Hoof { heavy: false }, Foot::Hoof { heavy: true }, Foot::Paw, Foot::Bear, Foot::Hop, Foot::Tail].map(feet);
        let mut luck = Luck(77);
        let mut dung = Part::default();
        for _ in 0..7 {
            let at = Vec3::new(luck.between(-0.1, 0.1), 0.02, luck.between(-0.1, 0.1));
            dung.block(at, Vec3::splat(0.045), 0x2c2418, 0);
        }
        // Stalks that somebody heavy has fallen through.
        let mut broken = Part::default();
        for i in 0..8 {
            let foot = Vec2::from_angle(i as f32 * 0.8) * luck.between(0.1, 0.4);
            let (knee, tip) = (lift(foot * 1.15, 0.16), lift(foot * 2.0, 0.05));
            let hex = [0x9a9c58, 0x868b4c][i % 2];
            broken.beam(lift(foot, 0.0), knee, Vec2::splat(0.03), hex, 0);
            broken.beam(knee, tip, Vec2::splat(0.03), hex, 0);
        }
        let mut maize = Part::default();
        for i in 0..26 {
            let at = Vec2::from_angle(i as f32 * 2.4) * (0.09 * (i as f32).sqrt());
            maize.block(lift(at, 0.025), Vec3::splat(0.06), [0xf0c23c, 0xe0a82c, 0xf6d468][i % 3], 0);
        }
        // A tuft of down with its seed under it.
        let mut seed = Part::default();
        seed.block(Vec3::ZERO, Vec3::new(0.05, 0.03, 0.05), 0xf4f2e8, 0);
        seed.block(Vec3::NEG_Y * 0.04, Vec3::new(0.015, 0.05, 0.015), 0x8a7a54, 0);
        Shapes { feet: order, dung, broken, maize, seed }
    }
}

impl Shapes {
    pub fn maize(&self, at: Vec3, out: &mut Batch) {
        out.part(&self.maize, &Affine3A::from_translation(at));
    }

    /// Seeds on the wind, for whoever wants to know where their smell goes. They come out of a box that moves with the eye, so that
    /// a few are enough.
    pub fn seeds(&self, eye: Vec3, wind: Vec2, time: f32, out: &mut Batch) {
        const BOX: Vec3 = Vec3::new(16.0, 2.6, 16.0);
        for i in 0..14 {
            let mut luck = Luck(i * 977 + 5);
            let start = Vec3::new(luck.unit(), luck.unit(), luck.unit()) * BOX;
            let sway = (time * 1.1 + i as f32).sin() * 0.25;
            let drift = lift(wind * (time * 0.75), sway - time * 0.07) + start;
            // Where in the box round the eye that is now.
            let p = (drift - eye).rem_euclid(BOX) - BOX / 2.0;
            let at = eye + p;
            if at.y > 0.15 && p.length() > 1.6 {
                let lean = Quat::from_rotation_z((time + i as f32).sin() * 0.4);
                out.part(&self.seed, &Affine3A::from_rotation_translation(lean, at));
            }
        }
    }
}
