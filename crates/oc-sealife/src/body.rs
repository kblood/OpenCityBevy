//! The shapes, and how they move. Everything is one long, looks along +z, and is made of few faces; there are no joints: a body
//! bends as a whole, by a rule for each kind.

use crate::{batch::GLOW, kinds::Kind};
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub at: [Vec3; 4],
    pub normal: Vec3,
    pub colour: [u8; 4],
    /// 0 is the trunk; others are the number of an arm, a leg or a flipper.
    pub limb: u8,
}

/// How much of a body is worth drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    Near,
    /// The outline, and what is above or below.
    Plain,
    /// A fish of a few pixels.
    Speck,
}
impl Detail {
    pub fn of(kind: Kind, size: f32, far: f32) -> Detail {
        if far < kind.facts().near {
            Detail::Near
        } else if far < size * 32.0 {
            Detail::Plain
        } else {
            Detail::Speck
        }
    }
}

/// How a body is held now.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub at: Vec3,
    pub turn: Quat,
    /// Length in metres.
    pub size: f32,
    /// Where the stroke is, in radians.
    pub phase: f32,
    /// How strong the stroke is; 1 is swimming at leisure.
    pub effort: f32,
    /// Arms spread out: 1 on the ground, 0 swimming.
    pub spread: f32,
    /// Another colour over its own, and how much of it.
    pub dye: Option<(u32, f32)>,
}
impl Default for Pose {
    fn default() -> Pose {
        Pose { at: Vec3::ZERO, turn: Quat::IDENTITY, size: 1.0, phase: 0.0, effort: 1.0, spread: 1.0, dye: None }
    }
}

/// Whether nothing but the common wave of a fish's tail moves this kind.
pub fn waves(kind: Kind) -> bool {
    use Kind::*;
    !matches!(
        kind,
        Eel | Moray
            | Whale
            | Manatee
            | Ray
            | Turtle
            | FlyingFish
            | Jelly
            | Octopus
            | Squid
            | Crab
            | Lobster
            | Starfish
            | Seahorse
            | Flounder
    )
}
/// How far that wave pushes aside whatever is so far along the body.
pub fn wave(z: f32, pose: &Pose) -> f32 {
    let behind = (0.5 - z).clamp(0.0, 1.0);
    0.13 * pose.effort * behind * behind * (pose.phase + z * 3.4).sin()
}

/// Where a point of the resting shape goes.
pub fn bend(kind: Kind, p: Vec3, limb: u8, pose: &Pose) -> Vec3 {
    use Kind::*;
    let (phase, effort) = (pose.phase, pose.effort);
    let behind = (0.5 - p.z).clamp(0.0, 1.0);
    match kind {
        // A wave through the whole body, stronger to the tail.
        Eel | Moray => Vec3::new(p.x + 0.075 * effort * (0.25 + 0.75 * behind) * (phase + p.z * 9.0).sin(), p.y, p.z),
        Whale | Manatee => {
            let along = p + Vec3::Y * 0.085 * effort * behind * behind * (phase + p.z * 2.6).sin();
            let out = (p.x.abs() - 0.1).max(0.0);
            if limb > 0 { along + Vec3::Y * out * 0.35 * (phase * 0.5).sin() } else { along }
        }
        Ray => {
            let out = p.x.abs();
            p + Vec3::Y * 0.62 * effort * out.powf(1.35) * (phase - p.z * 3.2).sin()
        }
        Turtle => {
            let out = (p.x.abs() - 0.18).max(0.0);
            let beat = if limb == 1 { phase.sin() } else { 0.4 * (phase + 2.0).sin() };
            if limb == 1 || limb == 2 { p + Vec3::new(0.0, out * 0.85 * beat * effort, -out * 0.3 * phase.cos() * effort) } else { p }
        }
        FlyingFish if limb == 1 => {
            // Wings folded along the body in the water, out in the air.
            let out = (p.x.abs() - 0.05).max(0.0);
            let x = p.x.signum() * (0.05 + out * (0.1 + 0.9 * pose.spread)).min(p.x.abs());
            Vec3::new(x, p.y + out * 0.12 * (phase * 3.0).sin() * pose.spread, p.z - out * 0.9 * (1.0 - pose.spread))
        }
        Jelly => {
            let beat = 0.16 * effort * (phase + (0.35 - p.y) * 2.2).sin();
            let sway = if limb > 0 { 0.05 * (phase * 0.5 + p.y * 7.0 + f32::from(limb)).sin() } else { 0.0 };
            Vec3::new(p.x * (1.0 + beat) + sway, p.y + if limb == 0 { beat * 0.12 } else { 0.0 }, p.z * (1.0 + beat) - sway)
        }
        Octopus if limb > 0 => {
            let (way, out) = (p.x.atan2(p.z), p.x.hypot(p.z));
            let curl = 0.35 * out * (phase * 0.6 + f32::from(limb) * 1.9 + out * 7.0).sin();
            let flat = Vec3::new(
                (way + curl).sin() * out,
                p.y + 0.12 * out * (phase * 0.4 + f32::from(limb)).sin().max(0.0),
                (way + curl).cos() * out,
            );
            let trail = Vec3::new(way.sin() * (0.05 + 0.05 * out), 0.06 + way.cos() * (0.05 + 0.05 * out), -out);
            trail.lerp(flat, pose.spread)
        }
        // The sack leans back on the ground and points ahead in the water.
        Octopus => {
            let ahead = Quat::from_rotation_x((1.0 - pose.spread) * 1.9) * (p - Vec3::Y * 0.05);
            ahead * (1.0 + 0.05 * (phase * 0.5).sin()) + Vec3::Y * 0.05
        }
        Squid if limb > 0 => p + Vec3::new(0.05, 0.05, 0.0) * (behind - 0.55).max(0.0) * (phase * 0.7 + f32::from(limb)).sin() * 2.0,
        Squid => {
            let ripple = (p.x.abs() - 0.09).max(0.0) * 0.8 * (phase - p.z * 14.0).sin();
            p + Vec3::Y * ripple * effort
        }
        Crab | Lobster if limb > 0 => {
            let step = (phase + f32::from(limb) * 2.1).sin() * effort;
            let out = (p.x.abs() - 0.12).max(0.0);
            p + Vec3::new(0.0, out * 0.4 * step.max(0.0), out * 0.45 * (phase + f32::from(limb) * 2.1).cos() * effort)
        }
        Crab | Lobster | Starfish => p,
        Seahorse => p + Vec3::Z * 0.04 * (p.y + 0.5) * phase.sin(),
        // A flat fish swims lying down.
        Flounder => p + Vec3::Y * 0.09 * effort * (0.2 + behind) * (phase + p.z * 6.0).sin(),
        _ => Vec3::new(p.x + wave(p.z, pose), p.y, p.z),
    }
}

// ---- building -----------------------------------------------------------------------------------------------------------

#[derive(Default)]
pub struct Build {
    pub faces: Vec<Face>,
    pub limb: u8,
    pub code: u8,
}

fn v(p: [f32; 3]) -> Vec3 {
    Vec3::from(p)
}

impl Build {
    /// Counter-clockwise, seen from outside.
    pub fn quad(&mut self, at: [Vec3; 4], colour: u32) {
        let normal = (at[2] - at[0]).cross(at[3] - at[1]).normalize_or_zero();
        // Without a size it would only cost.
        if normal != Vec3::ZERO {
            let [_, r, g, b] = colour.to_be_bytes();
            self.faces.push(Face { at, normal, colour: [r, g, b, self.code], limb: self.limb });
        }
    }
    /// Turned so that it looks away from a point.
    pub fn away(&mut self, mut at: [Vec3; 4], from: Vec3, colour: u32) {
        let normal = (at[2] - at[0]).cross(at[3] - at[1]);
        if normal.dot((at[0] + at[1] + at[2] + at[3]) / 4.0 - from) < 0.0 {
            at.reverse();
        }
        self.quad(at, colour);
    }
    /// Seen from both sides.
    pub fn fin(&mut self, at: [[f32; 3]; 4], colour: u32) {
        let mut at = at.map(v);
        self.quad(at, colour);
        at.reverse();
        self.quad(at, colour);
    }
    /// One on the left and one on the right.
    pub fn fins(&mut self, at: [[f32; 3]; 4], colour: u32) {
        self.fin(at, colour);
        self.fin(at.map(|[x, y, z]| [-x, y, z]), colour);
    }
    /// A body through rings `[z, y, half width, half height]`, with 6 or 4 sides. The paint is asked with the number of the ring and
    /// the part: 0 back, 1 flank, 2 belly.
    pub fn skin(&mut self, rings: &[[f32; 4]], sides: usize, paint: &dyn Fn(usize, usize) -> u32) {
        const SIX: [(f32, f32); 6] = [(0.0, 1.0), (0.9, 0.42), (0.9, -0.42), (0.0, -1.0), (-0.9, -0.42), (-0.9, 0.42)];
        const FOUR: [(f32, f32); 4] = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)];
        let (points, parts): (&[_], &[usize]) = if sides == 6 { (&SIX, &[0, 1, 2, 2, 1, 0]) } else { (&FOUR, &[0, 2, 2, 0]) };
        let point = |[z, y, wide, high]: [f32; 4], i: usize| {
            let (a, b) = points[i % points.len()];
            Vec3::new(a * wide, y + b * high, z)
        };
        for (n, two) in rings.windows(2).enumerate() {
            let middle = Vec3::new(0.0, (two[0][1] + two[1][1]) / 2.0, (two[0][0] + two[1][0]) / 2.0);
            for (i, part) in parts.iter().enumerate() {
                let at = [point(two[0], i), point(two[0], i + 1), point(two[1], i + 1), point(two[1], i)];
                self.away(at, middle, paint(n, *part));
            }
        }
    }
    /// A square bar that gets thinner, without ends where it is thin.
    pub fn bar(&mut self, from: Vec3, to: Vec3, thick: (f32, f32), colour: u32) {
        let way = (to - from).normalize_or(Vec3::Y);
        let side = way.cross(if way.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize();
        let up = side.cross(way);
        let ring = |c: Vec3, r: f32| [c + (side + up) * r, c + (side - up) * r, c - (side + up) * r, c + (up - side) * r];
        let (a, b) = (ring(from, thick.0), ring(to, thick.1));
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.away([a[i], a[j], b[j], b[i]], (from + to) / 2.0, colour);
        }
        if thick.1 > 0.012 {
            self.away(b, from, colour);
        }
    }
    /// A square spot that lies on a back.
    fn dot(&mut self, at: Vec3, r: f32, colour: u32) {
        let corner = |x: f32, z: f32| at + Vec3::new(x * r, 0.0, z * r);
        self.quad([corner(-1.0, -1.0), corner(-1.0, 1.0), corner(1.0, 1.0), corner(1.0, -1.0)], colour);
    }
    /// Two dark dots with a light rim.
    fn eyes(&mut self, z: f32, y: f32, x: f32, r: f32) {
        for (r, x, colour) in [(r * 1.6, x, 0xd9d2ac), (r, x + 0.004, 0x101418)] {
            for s in [-1.0, 1.0] {
                let x = x * s;
                self.away(
                    [[x, y - r, z - r], [x, y - r, z + r], [x, y + r, z + r], [x, y + r, z - r]].map(v),
                    Vec3::new(0.0, y, z),
                    colour,
                );
            }
        }
    }
}

/// What makes one fish another one.
struct Look {
    /// Half width and half height at the thickest place.
    wide: f32,
    high: f32,
    /// How far the tail spreads, up and down, and how deep it is cut.
    tail: (f32, f32),
    /// The fin on the back: from, to, and how high it stands out.
    dorsal: (f32, f32, f32),
    /// Back, flank, belly, fins.
    paint: [u32; 4],
    /// Every other ring in another colour: stripes.
    stripe: Option<u32>,
    /// The snout: how blunt it is.
    blunt: f32,
}

/// Two blades across each other and a tail: that much is left of a fish in five pixels.
fn speck(b: &mut Build, l: &Look) {
    let (w, h, spread) = (l.wide, l.high, l.tail.0);
    b.fin([[0.0, 0.0, 0.5], [0.0, h, 0.08], [0.0, 0.0, -0.38], [0.0, -h, 0.08]], l.paint[1]);
    let level = [[0.0, 0.0, 0.5], [w, 0.0, 0.08], [0.0, 0.0, -0.38], [-w, 0.0, 0.08]].map(v);
    b.away(level, Vec3::NEG_Y, l.paint[0]);
    b.away(level, Vec3::Y, l.paint[2]);
    b.fin([[0.0, 0.0, -0.38], [0.0, spread, -0.5], [0.0, -spread, -0.5], [0.0, -spread, -0.5]], l.paint[3]);
}

fn fish(b: &mut Build, l: &Look, detail: Detail) {
    if detail == Detail::Speck {
        return speck(b, l);
    }
    let near = detail == Detail::Near;
    let (w, h) = (l.wide, l.high);
    let paint = |n: usize, part: usize| match l.stripe {
        Some(c) if n % 2 == 1 && part < 2 => c,
        _ => l.paint[part],
    };
    let snout = [0.5, 0.0, w * l.blunt, h * l.blunt];
    if near {
        let rings = [
            [0.505, 0.0, 0.0, 0.0],
            snout,
            [0.34, 0.0, w * 0.78, h * 0.72],
            [0.2, 0.0, w * 0.96, h * 0.95],
            [0.06, 0.0, w, h],
            [-0.09, 0.0, w * 0.86, h * 0.88],
            [-0.24, 0.0, w * 0.5, h * 0.55],
            [-0.37, 0.0, w * 0.18, h * 0.2],
        ];
        b.skin(&rings, 6, &paint);
        b.eyes(0.37, h * 0.22, w * 0.76, 0.014 + h * 0.07);
        b.fins([[w * 0.9, -h * 0.15, 0.2], [w * 0.9, -h * 0.4, 0.2], [w * 2.1, -h * 0.75, 0.04], [w * 2.0, -h * 0.35, 0.06]], l.paint[3]);
    } else {
        // Only the outline, and what is above or below.
        let rings = [snout, [0.12, 0.0, w, h], [-0.36, 0.0, w * 0.2, h * 0.22]];
        b.skin(&rings, 4, &|_, part| if part == 0 { l.paint[1] } else { l.paint[2] });
    }
    let (spread, cut) = l.tail;
    let (root, end) = (h * 0.2, -0.5);
    b.fin([[0.0, root, -0.35], [0.0, 0.0, -0.36], [0.0, 0.0, end + cut], [0.0, spread, end]], l.paint[3]);
    b.fin([[0.0, 0.0, -0.36], [0.0, -root, -0.35], [0.0, -spread, end], [0.0, 0.0, end + cut]], l.paint[3]);
    let (from, to, out) = l.dorsal;
    let back = |z: f32| h * (1.0 - ((z - 0.08) / 0.5).powi(2)).max(0.2) * 0.9;
    b.fin(
        [[0.0, back(from), from], [0.0, back(to), to], [0.0, back(to) + out * 0.7, to - 0.06], [0.0, back(from) + out, from - 0.07]],
        l.paint[3],
    );
    if near {
        b.fin(
            [
                [0.0, -back(-0.1), -0.08],
                [0.0, -back(-0.27), -0.25],
                [0.0, -back(-0.27) - out * 0.5, -0.3],
                [0.0, -back(-0.1) - out * 0.7, -0.16],
            ],
            l.paint[3],
        );
    }
}

/// The shape of a kind, near or far away.
pub fn shape(kind: Kind, detail: Detail) -> Vec<Face> {
    use Kind::*;
    let near = detail == Detail::Near;
    let b = &mut Build::default();
    let swim = |wide, high, tail, dorsal, paint, stripe, blunt| {
        let mut b = Build::default();
        fish(&mut b, &Look { wide, high, tail, dorsal, paint, stripe, blunt }, detail);
        b
    };
    *b = match kind {
        Herring => swim(0.05, 0.11, (0.12, 0.09), (0.1, -0.05, 0.05), [0x3d6a86, 0xc9d6dc, 0xf0f4f4, 0x8fa4ae], None, 0.25),
        Mackerel => swim(0.055, 0.1, (0.13, 0.1), (0.16, 0.02, 0.06), [0x1f6b78, 0x9fc4c0, 0xeef2ea, 0x47727a], Some(0x18404e), 0.2),
        Cod => swim(0.085, 0.13, (0.1, 0.02), (0.18, -0.18, 0.08), [0x6e6240, 0x9c8c5c, 0xe6dfc4, 0x7b6c46], None, 0.45),
        Bass => swim(0.075, 0.13, (0.12, 0.05), (0.2, -0.02, 0.09), [0x55636c, 0xb4bcc0, 0xeceee8, 0x59646a], None, 0.3),
        Tuna => swim(0.1, 0.14, (0.2, 0.12), (0.12, 0.0, 0.1), [0x16304e, 0x5b7a96, 0xe2e8ea, 0xd2b23c], None, 0.2),
        Perch => swim(0.07, 0.15, (0.11, 0.04), (0.18, 0.0, 0.1), [0x5a6a30, 0xa6a84c, 0xe9e2b8, 0xd2562a], Some(0x3a4424), 0.3),
        Roach => swim(0.06, 0.14, (0.12, 0.07), (0.08, -0.06, 0.08), [0x5b6f74, 0xc2c9c4, 0xeef0e8, 0xc8502e], None, 0.3),
        Carp => swim(0.1, 0.17, (0.13, 0.06), (0.16, -0.2, 0.07), [0x6a4e24, 0xb08a3c, 0xe0c684, 0x8a5a2a], None, 0.4),
        Pike => swim(0.055, 0.075, (0.1, 0.06), (-0.16, -0.3, 0.08), [0x3f5226, 0x7c8c3e, 0xdcd8a4, 0x9a6a30], Some(0x5a6c2e), 0.42),
        Barracuda => swim(0.04, 0.058, (0.1, 0.09), (-0.1, -0.2, 0.06), [0x4a5a62, 0xb8c6c8, 0xf0f2ee, 0x3a464c], Some(0x7e8e94), 0.45),
        Damsel => swim(0.08, 0.2, (0.15, 0.07), (0.16, -0.2, 0.09), [0x1c4fd0, 0x2f78f0, 0xf2c230, 0xf2c230], None, 0.3),
        Angel => swim(0.055, 0.3, (0.13, 0.02), (0.06, -0.2, 0.22), [0xf0b41e, 0x20387e, 0xf0b41e, 0xf6d24a], Some(0xf6e06a), 0.16),
        Wrasse => swim(0.085, 0.16, (0.12, 0.03), (0.2, -0.22, 0.05), [0x1a9c8c, 0x35c6a0, 0xf088a0, 0xe2589a], Some(0x2aa8c8), 0.5),
        Anthias => swim(0.07, 0.15, (0.18, 0.12), (0.18, -0.16, 0.1), [0xf0603c, 0xff8a50, 0xffc4a0, 0xe04c90], None, 0.3),
        Grouper => swim(0.12, 0.19, (0.13, 0.0), (0.18, -0.24, 0.08), [0x5e4432, 0x8c6a4c, 0xc4a888, 0x523a2a], Some(0x6c4e38), 0.5),
        Landlord => swim(0.14, 0.2, (0.15, 0.0), (0.18, -0.24, 0.09), [0x3c4438, 0x66705c, 0xa8a68e, 0x30382e], Some(0x505a48), 0.55),
        FlyingFish => swim(0.06, 0.08, (0.12, 0.1), (-0.12, -0.24, 0.05), [0x1e4a9a, 0x6c98cc, 0xeef2f4, 0x5c7ca8], None, 0.4),
        Garfish => {
            let mut b = swim(0.026, 0.04, (0.07, 0.06), (-0.14, -0.28, 0.04), [0x2f7a62, 0xb6d2c4, 0xf0f4ee, 0x4a7a68], None, 0.4);
            // The long beak. The body behind it stays as it is.
            b.bar(v([0.0, 0.0, 0.49]), v([0.0, 0.005, 0.66]), (0.013, 0.004), 0x3f8a70);
            b
        }
        ReefShark => {
            let mut b = swim(0.075, 0.08, (0.02, 0.02), (0.1, -0.01, 0.1), [0x949a94, 0xc2c6bc, 0xf4f4ee, 0x949a94], None, 0.3);
            // Pale, or nobody would see it before the rock. A tail with a long upper lobe, wings, and black tips everywhere.
            b.fin([[0.0, 0.02, -0.34], [0.0, -0.01, -0.36], [0.0, 0.1, -0.53], [0.0, 0.17, -0.55]], 0x949a94);
            b.fin([[0.0, 0.0, -0.35], [0.0, -0.02, -0.34], [0.0, -0.09, -0.45], [0.0, -0.02, -0.41]], 0x949a94);
            b.fin([[0.0, 0.1, -0.53], [0.0, 0.17, -0.55], [0.0, 0.2, -0.575], [0.0, 0.16, -0.57]], 0x181a1c);
            b.fins([[0.06, -0.03, 0.2], [0.06, -0.04, 0.07], [0.19, -0.075, -0.02], [0.17, -0.065, 0.05]], 0xa8ada6);
            b.fins([[0.17, -0.065, 0.05], [0.19, -0.075, -0.02], [0.225, -0.085, -0.045], [0.215, -0.08, -0.01]], 0x181a1c);
            b.fin([[0.0, 0.13, 0.05], [0.0, 0.11, -0.03], [0.0, 0.19, -0.06], [0.0, 0.19, -0.03]], 0x181a1c);
            b
        }
        _ => Build::default(),
    };
    match kind {
        Landlord => {
            // Old hooks in the lip, and weed on the back.
            b.bar(v([0.1, -0.06, 0.45]), v([0.13, -0.13, 0.46]), (0.008, 0.005), 0xd8b040);
            b.bar(v([0.08, -0.08, 0.48]), v([0.09, -0.16, 0.5]), (0.007, 0.004), 0xb0b4b8);
            b.fin([[0.0, 0.17, 0.2], [0.03, 0.18, 0.1], [0.05, 0.25, 0.08], [0.02, 0.24, 0.16]], 0x4c7a3a);
        }
        FlyingFish => {
            b.limb = 1;
            b.fins([[0.055, 0.03, 0.22], [0.055, 0.02, 0.02], [0.44, 0.07, -0.14], [0.46, 0.09, 0.06]], 0xa8c8e8);
            b.fins([[0.04, -0.01, -0.12], [0.04, -0.02, -0.2], [0.2, 0.0, -0.3], [0.21, 0.01, -0.22]], 0x88a8d0);
        }
        Flounder => {
            let rings = [
                [0.5, 0.0, 0.03, 0.012],
                [0.32, 0.0, 0.16, 0.042],
                [0.05, 0.0, 0.25, 0.055],
                [-0.2, 0.0, 0.17, 0.036],
                [-0.36, 0.0, 0.04, 0.014],
            ];
            b.skin(&rings, 4, &|n, part| if part == 2 { 0xe8e2d0 } else { [0x8a7448, 0xa08a56, 0x8c764a, 0x78643e][n] });
            // A dark fringe all round makes the outline.
            let rim = [[0.16, 0.32, 0.2, 0.34], [0.25, 0.05, 0.35, 0.05], [0.17, -0.2, 0.27, -0.25], [0.04, -0.36, 0.07, -0.39]];
            for two in rim.windows(2) {
                let ([a, az, ao, aoz], [c, cz, co, coz]) = (two[0], two[1]);
                b.fins([[a, 0.0, az], [c, 0.0, cz], [co, 0.0, coz], [ao, 0.0, aoz]], 0x4a3c22);
            }
            b.fin([[-0.04, 0.0, -0.34], [0.04, 0.0, -0.34], [0.13, 0.0, -0.52], [-0.13, 0.0, -0.52]], 0x4a3c22);
            if near {
                for (x, z) in [(0.07f32, 0.1), (-0.1, 0.02), (0.05, -0.1), (-0.05, 0.2), (0.15, 0.03), (-0.06, -0.14)] {
                    b.dot(Vec3::new(x, 0.052 * (1.0 - x.abs() / 0.25) + 0.006, z), 0.02, 0xd8702a);
                }
            }
            for (x, z) in [(0.03, 0.36), (-0.05, 0.38)] {
                b.bar(v([x, 0.02, z]), v([x, 0.055, z]), (0.024, 0.017), 0x14160f);
            }
        }
        Eel | Moray => {
            let moray = kind == Moray;
            let (back, spot, belly) = if moray { (0x8c9c30, 0xdcc44c, 0xece08c) } else { (0x33382c, 0x3f4436, 0xa8a88c) };
            let thick = if moray { 0.05 } else { 0.026 };
            let count = if near { 12 } else { 5 };
            let ring = |i: usize| {
                let t = i as f32 / count as f32;
                let r = thick * if t < 0.08 { 0.45 } else { (1.0 - t.powi(3)).max(0.08) };
                [0.5 - t, 0.0, r * 0.8, r * 1.15]
            };
            let rings: Vec<_> = (0..=count).map(ring).collect();
            let paint = |n: usize, part: usize| {
                if part == 2 {
                    belly
                } else if (n + part).is_multiple_of(2) {
                    back
                } else {
                    spot
                }
            };
            b.skin(&rings, if near { 6 } else { 4 }, &paint);
            b.fin([[0.0, thick, 0.3], [0.0, thick * 0.3, -0.5], [0.0, thick, -0.45], [0.0, thick * 1.9, 0.2]], back);
            if near {
                b.eyes(0.43, thick * 0.4, thick * 0.62, thick * 0.16);
                // The mouth stands open: it breathes, and looks worse than it means it.
                b.away(
                    [[-0.02, -0.02, 0.46], [0.02, -0.02, 0.46], [0.012, -0.012, 0.515], [-0.012, -0.012, 0.515]].map(v),
                    Vec3::ZERO,
                    0x8a2f2a,
                );
                b.bar(v([0.0, -thick * 0.75, 0.42]), v([0.0, -thick * 1.0, 0.51]), (thick * 0.4, thick * 0.2), belly);
            }
        }
        Ray => ray(b, near),
        Octopus => octopus(b, near),
        Squid => squid(b, near),
        Jelly => jelly(b, near),
        Turtle => turtle(b, near),
        Lobster => lobster(b, near),
        Crab => crab(b, near),
        Starfish => {
            for i in 0..5 {
                let way = i as f32 / 5.0 * TAU;
                let to = |r: f32, turn: f32, y: f32| Vec3::new((way + turn).sin() * r, y, (way + turn).cos() * r);
                let (inner, tip) = (0.19, 0.5);
                let ridge = Vec3::Y * 0.09;
                let (left, right, end) = (to(inner, 0.63, 0.0), to(inner, -0.63, 0.0), to(tip, 0.0, 0.02));
                b.away([ridge, left, end, end], Vec3::NEG_Y, 0xe06a34);
                b.away([ridge, end, right, right], Vec3::NEG_Y, 0xc8502a);
            }
        }
        Seahorse => {
            // Upright: a snout, a proud belly, a rolled tail.
            let line = [
                [0.0, 0.42, 0.02],
                [0.0, 0.3, -0.03],
                [0.0, 0.12, 0.05],
                [0.0, -0.08, 0.03],
                [0.0, -0.26, -0.05],
                [0.0, -0.4, -0.02],
                [0.0, -0.42, 0.08],
                [0.0, -0.33, 0.09],
            ];
            let thick = [0.055, 0.045, 0.075, 0.06, 0.035, 0.024, 0.018, 0.01];
            for i in 0..7 {
                b.bar(v(line[i]), v(line[i + 1]), (thick[i], thick[i + 1]), if i % 2 == 0 { 0xe8b030 } else { 0xc88a20 });
            }
            b.bar(v([0.0, 0.41, 0.05]), v([0.0, 0.37, 0.22]), (0.026, 0.018), 0xe8b030);
            b.bar(v([0.0, 0.44, 0.0]), v([0.0, 0.52, -0.03]), (0.03, 0.01), 0xf0cc60);
            b.fin([[0.0, 0.15, -0.02], [0.0, 0.0, -0.02], [0.0, 0.02, -0.13], [0.0, 0.13, -0.12]], 0xf4dc90);
            b.eyes(0.06, 0.42, 0.057, 0.014);
        }
        Whale => whale(b, near),
        Manatee => {
            let rings = [
                [0.5, -0.03, 0.05, 0.05],
                [0.43, -0.02, 0.085, 0.085],
                [0.32, 0.0, 0.11, 0.105],
                [0.1, 0.0, 0.17, 0.155],
                [-0.12, 0.0, 0.16, 0.14],
                [-0.3, 0.0, 0.08, 0.06],
                [-0.38, 0.0, 0.055, 0.03],
            ];
            b.skin(&rings, 6, &|n, part| {
                if part == 2 {
                    0x9a9890
                } else if n < 2 {
                    0x8e8a80
                } else {
                    0x76766e
                }
            });
            // A tail like a paddle.
            let tail = [[0.06, 0.0, -0.36], [0.13, 0.0, -0.43], [0.09, 0.0, -0.5], [0.0, 0.0, -0.515]];
            b.fins([[0.0, 0.012, -0.36], tail[0], tail[1], [0.0, 0.012, -0.47]], 0x6a6a62);
            b.fins([[0.0, 0.012, -0.47], tail[1], tail[2], tail[3]], 0x6a6a62);
            b.limb = 1;
            b.fins([[0.11, -0.07, 0.29], [0.12, -0.08, 0.2], [0.2, -0.17, 0.1], [0.21, -0.16, 0.18]], 0x6e6e66);
            b.limb = 0;
            if near {
                b.eyes(0.4, 0.03, 0.082, 0.008);
                // The kind face: a broad snout with two holes.
                b.fin([[-0.04, 0.0, 0.503], [0.04, 0.0, 0.503], [0.05, -0.06, 0.505], [-0.05, -0.06, 0.505]], 0xb0a698);
                b.fins([[0.012, 0.0, 0.508], [0.026, 0.0, 0.508], [0.026, 0.012, 0.507], [0.012, 0.012, 0.507]], 0x20201e);
            }
        }
        _ => {}
    }
    std::mem::take(&mut b.faces)
}

fn ray(b: &mut Build, near: bool) {
    const XS: [f32; 4] = [0.0, 0.14, 0.29, 0.42];
    let (front, back) = (|x: f32| 0.3 - x * 0.55, |x: f32| -0.18 + x * 0.42);
    let high = |x: f32| 0.085 * (1.0 - x / 0.42).max(0.03);
    let steps: &[usize] = if near { &[0, 1, 2, 3] } else { &[0, 2, 3] };
    for two in steps.windows(2) {
        let (x, y) = (XS[two[0]], XS[two[1]]);
        for s in [-1.0, 1.0] {
            // Flat at the edges, thicker along a line between them.
            let edge = |x: f32, z: f32| Vec3::new(x * s, 0.004, z);
            let mid = |x: f32| Vec3::new(x * s, high(x), front(x) * 0.6 + back(x) * 0.4);
            b.away([edge(x, front(x)), edge(y, front(y)), mid(y), mid(x)], Vec3::NEG_Y, 0xa08658);
            b.away([mid(x), mid(y), edge(y, back(y)), edge(x, back(x))], Vec3::NEG_Y, 0x644f30);
            b.away(
                [[x * s, -0.008, front(x)], [y * s, -0.008, front(y)], [y * s, -0.008, back(y)], [x * s, -0.008, back(x)]].map(v),
                Vec3::Y,
                0xeae4d4,
            );
        }
    }
    b.bar(v([0.0, 0.01, -0.16]), v([0.0, 0.015, -0.42]), (0.026, 0.014), 0x4a3b24);
    b.bar(v([0.0, 0.015, -0.42]), v([0.0, 0.01, -0.72]), (0.014, 0.004), 0x3a2e1c);
    // Two small fins at the root of the tail.
    b.fins([[0.03, 0.006, -0.12], [0.03, 0.006, -0.2], [0.09, 0.0, -0.27], [0.12, 0.0, -0.18]], 0x4a3b24);
    b.bar(v([0.0, 0.02, -0.36]), v([0.0, 0.05, -0.46]), (0.007, 0.002), 0xe0dcc8);
    if near {
        for s in [-1.0, 1.0] {
            b.bar(v([0.05 * s, 0.05, 0.17]), v([0.05 * s, 0.1, 0.14]), (0.026, 0.018), 0x1c180f);
        }
        // Blue dots, as those have that one should not step on.
        for (x, z) in [(0.12, 0.08), (0.2, 0.02), (0.1, -0.06), (0.27, 0.06), (0.17, 0.12)] {
            for s in [-1.0f32, 1.0] {
                let top = front(x) * 0.6 + back(x) * 0.4;
                let slope = if z > top { (front(x) - z) / (front(x) - top) } else { (z - back(x)) / (top - back(x)) };
                b.dot(Vec3::new(x * s, high(x) * slope + 0.012, z), 0.019, 0x4ab4f0);
            }
        }
    }
}

fn octopus(b: &mut Build, near: bool) {
    let arms = if near { 8 } else { 6 };
    for i in 0..arms {
        b.limb = i as u8 + 1;
        let way = (i as f32 + 0.5) / arms as f32 * TAU;
        let at = |r: f32| Vec3::new(way.sin() * r, 0.035 * (1.0 - r), way.cos() * r);
        let stops: &[(f32, f32)] =
            if near { &[(0.05, 0.038), (0.2, 0.028), (0.35, 0.018), (0.5, 0.005)] } else { &[(0.05, 0.04), (0.5, 0.01)] };
        for two in stops.windows(2) {
            b.bar(at(two[0].0), at(two[1].0), (two[0].1, two[1].1), if i % 2 == 0 { 0xb0563a } else { 0xa04a34 });
        }
    }
    b.limb = 0;
    // The head, and the sack behind it, leaning back.
    b.bar(v([0.0, 0.02, 0.03]), v([0.0, 0.13, 0.02]), (0.075, 0.06), 0xb8603e);
    b.bar(v([0.0, 0.12, 0.02]), v([0.0, 0.2, -0.1]), (0.06, 0.1), 0xb8603e);
    b.bar(v([0.0, 0.2, -0.1]), v([0.0, 0.26, -0.24]), (0.1, 0.03), 0xa65236);
    for s in [-1.0, 1.0] {
        b.bar(v([0.05 * s, 0.11, 0.05]), v([0.06 * s, 0.16, 0.07]), (0.026, 0.02), 0xe8d8a0);
        b.bar(v([0.062 * s, 0.14, 0.085]), v([0.064 * s, 0.14, 0.098]), (0.014, 0.013), 0x14100e);
    }
}

fn squid(b: &mut Build, near: bool) {
    let rings = [[0.5, 0.0, 0.004, 0.004], [0.38, 0.0, 0.05, 0.05], [0.1, 0.0, 0.085, 0.085], [-0.06, 0.0, 0.07, 0.07]];
    b.skin(&rings, 6, &|n, part| {
        if part == 2 {
            0xf4d8d0
        } else if n % 2 == 0 {
            0xe09a90
        } else {
            0xd08078
        }
    });
    b.fins([[0.02, 0.01, 0.48], [0.06, 0.01, 0.18], [0.21, 0.01, 0.27], [0.17, 0.01, 0.4]], 0xe8b0a8);
    b.bar(v([0.0, 0.0, -0.06]), v([0.0, 0.0, -0.16]), (0.055, 0.05), 0xd88c84);
    b.eyes(-0.1, 0.0, 0.058, 0.024);
    for i in 0..if near { 6 } else { 3 } {
        b.limb = i as u8 + 1;
        let way = i as f32 / if near { 6.0 } else { 3.0 } * TAU;
        let at = |r: f32, z: f32| Vec3::new(way.sin() * r, way.cos() * r, z);
        b.bar(at(0.035, -0.15), at(0.05, if i % 3 == 0 { -0.5 } else { -0.38 }), (0.014, 0.005), 0xd88c84);
    }
    b.limb = 0;
    if near {
        // It carries its own lights.
        b.code = GLOW;
        for z in [0.3, 0.2, 0.1, 0.0] {
            let x = 0.076 - (z - 0.05_f32).abs() * 0.12;
            b.away(
                [[x, 0.012, z], [x, -0.012, z], [x, -0.012, z + 0.024], [x, 0.012, z + 0.024]].map(|p| v(p) * 1.12),
                Vec3::ZERO,
                0x80f0ff,
            );
            b.away(
                [[-x, 0.012, z], [-x, -0.012, z], [-x, -0.012, z + 0.024], [-x, 0.012, z + 0.024]].map(|p| v(p) * 1.12),
                Vec3::ZERO,
                0x80f0ff,
            );
        }
        b.code = 0;
    }
}

fn jelly(b: &mut Build, near: bool) {
    b.code = GLOW;
    let sides = if near { 8 } else { 5 };
    let rings = [(0.36, 0.0), (0.32, 0.17), (0.2, 0.28), (0.08, 0.3), (0.06, 0.2)];
    let paint = [0xf0c0dc, 0xd88cc0, 0xb868a8, 0x7c4078];
    let point = |(y, r): (f32, f32), i: usize| {
        let way = i as f32 / sides as f32 * TAU;
        Vec3::new(way.sin() * r, y, way.cos() * r)
    };
    for (n, two) in rings.windows(2).enumerate() {
        for i in 0..sides {
            let at = [point(two[0], i), point(two[0], i + 1), point(two[1], i + 1), point(two[1], i)];
            // The last ring is the underside.
            b.away(at, Vec3::Y * if n == 3 { 0.3 } else { 0.0 }, if n < 3 && i % 2 == 0 { paint[n] } else { paint[(n + 1).min(3)] });
        }
    }
    let threads = if near { 7 } else { 3 };
    for i in 0..threads {
        b.limb = i as u8 + 1;
        let way = i as f32 / threads as f32 * TAU;
        let r = if i % 2 == 0 { 0.2 } else { 0.09 };
        let at = |y: f32| Vec3::new(way.sin() * r, y, way.cos() * r);
        let thick = if i % 2 == 0 { 0.008 } else { 0.022 };
        b.bar(at(0.08), at(-0.16), (thick, thick * 0.8), 0xe8a8d0);
        b.bar(at(-0.16), at(-0.5), (thick * 0.8, 0.003), 0xc880b4);
    }
    (b.limb, b.code) = (0, 0);
}

fn turtle(b: &mut Build, near: bool) {
    let rings =
        [[0.3, 0.0, 0.1, 0.035], [0.18, 0.01, 0.24, 0.09], [0.0, 0.015, 0.29, 0.125], [-0.18, 0.01, 0.22, 0.09], [-0.36, 0.0, 0.05, 0.02]];
    b.skin(&rings, 6, &|n, part| match part {
        2 => 0xe0d09a,
        1 => 0x4a3f22,
        _ => [0x6a5a2a, 0x7c6a34, 0x5e5026, 0x6c5c2c][n],
    });
    // The head on a short neck.
    b.bar(v([0.0, 0.0, 0.26]), v([0.0, 0.03, 0.36]), (0.045, 0.045), 0x8c8a58);
    b.bar(v([0.0, 0.035, 0.34]), v([0.0, 0.025, 0.5]), (0.062, 0.035), 0x7a7a48);
    if near {
        b.eyes(0.43, 0.05, 0.052, 0.011);
        // The plates.
        for z in [0.12, -0.02, -0.16] {
            let y = 0.145 - (z * 1.3_f32).powi(2);
            b.away(
                [[-0.06, y - 0.012, z], [0.0, y + 0.002, z + 0.055], [0.06, y - 0.012, z], [0.0, y - 0.002, z - 0.055]].map(v),
                Vec3::ZERO,
                0x9a8644,
            );
        }
    }
    b.limb = 1;
    b.fins([[0.2, 0.0, 0.2], [0.24, 0.0, 0.08], [0.42, -0.01, 0.02], [0.38, -0.01, 0.16]], 0x7a7a48);
    b.fins([[0.38, -0.01, 0.16], [0.42, -0.01, 0.02], [0.62, -0.02, -0.14], [0.56, -0.02, 0.0]], 0x6a6a3e);
    b.limb = 2;
    b.fins([[0.14, 0.0, -0.22], [0.1, 0.0, -0.3], [0.2, -0.01, -0.44], [0.27, -0.01, -0.34]], 0x7a7a48);
    b.limb = 0;
}

fn lobster(b: &mut Build, near: bool) {
    let rings = [
        [0.24, 0.06, 0.02, 0.02],
        [0.18, 0.07, 0.055, 0.05],
        [0.0, 0.075, 0.065, 0.055],
        [-0.1, 0.065, 0.055, 0.045],
        [-0.24, 0.05, 0.045, 0.035],
        [-0.36, 0.035, 0.03, 0.02],
    ];
    b.skin(&rings, if near { 6 } else { 4 }, &|n, part| {
        if part == 2 {
            0xc07a50
        } else if n % 2 == 0 {
            0x2a4a7a
        } else {
            0x35588c
        }
    });
    b.fins([[0.0, 0.03, -0.35], [0.03, 0.03, -0.35], [0.11, 0.02, -0.47], [0.0, 0.02, -0.5]], 0xb0582e);
    for s in [-1.0, 1.0] {
        // The big claws.
        b.bar(v([0.05 * s, 0.06, 0.16]), v([0.13 * s, 0.05, 0.26]), (0.018, 0.02), 0x35588c);
        b.bar(v([0.13 * s, 0.05, 0.26]), v([0.1 * s, 0.05, 0.43]), (0.042, 0.03), 0x2a4a7a);
        b.bar(v([0.12 * s, 0.05, 0.42]), v([0.12 * s, 0.05, 0.5]), (0.014, 0.004), 0xd06a34);
        b.bar(v([0.08 * s, 0.05, 0.42]), v([0.09 * s, 0.05, 0.5]), (0.014, 0.004), 0xd06a34);
        // Feelers, longer than the rest of it.
        b.bar(v([0.02 * s, 0.09, 0.23]), v([0.22 * s, 0.22, 0.52]), (0.006, 0.002), 0xd06a34);
        if near {
            for (i, z) in [0.1, 0.02, -0.06].into_iter().enumerate() {
                b.limb = i as u8 + 1 + if s > 0.0 { 3 } else { 0 };
                b.bar(v([0.05 * s, 0.05, z]), v([0.14 * s, 0.075, z]), (0.01, 0.008), 0xb0582e);
                b.bar(v([0.14 * s, 0.075, z]), v([0.18 * s, 0.0, z]), (0.008, 0.004), 0xb0582e);
            }
            b.limb = 0;
        }
    }
}

fn crab(b: &mut Build, near: bool) {
    let rings = [[0.17, 0.12, 0.13, 0.02], [0.1, 0.13, 0.25, 0.06], [-0.05, 0.13, 0.22, 0.065], [-0.17, 0.11, 0.1, 0.02]];
    b.skin(&rings, if near { 6 } else { 4 }, &|n, part| {
        if part == 2 {
            0xf0c08a
        } else if n == 1 {
            0xd8542a
        } else {
            0xc44522
        }
    });
    for s in [-1.0, 1.0] {
        b.bar(v([0.19 * s, 0.12, 0.1]), v([0.3 * s, 0.13, 0.22]), (0.025, 0.03), 0xd8542a);
        b.bar(v([0.3 * s, 0.13, 0.22]), v([0.2 * s, 0.14, 0.36]), (0.055, 0.02), 0xe06a34);
        b.bar(v([0.06 * s, 0.14, 0.15]), v([0.07 * s, 0.24, 0.17]), (0.012, 0.02), 0x1a1614);
        for (i, z) in [0.05, -0.04, -0.12].into_iter().enumerate().take(if near { 3 } else { 2 }) {
            b.limb = i as u8 + 1 + if s > 0.0 { 3 } else { 0 };
            let lean = (i as f32 - 1.0) * -0.08;
            b.bar(v([0.18 * s, 0.12, z]), v([0.36 * s, 0.19, z + lean]), (0.022, 0.018), 0xb83e20);
            b.bar(v([0.36 * s, 0.19, z + lean]), v([0.5 * s, 0.0, z + lean * 2.0]), (0.018, 0.006), 0xa03418);
        }
        b.limb = 0;
    }
}

fn whale(b: &mut Build, near: bool) {
    let rings: &[[f32; 4]] = &[
        [0.5, 0.0, 0.03, 0.02],
        [0.44, 0.0, 0.07, 0.05],
        [0.32, -0.005, 0.095, 0.085],
        [0.16, -0.01, 0.11, 0.115],
        [0.0, -0.005, 0.1, 0.105],
        [-0.16, 0.005, 0.07, 0.075],
        [-0.3, 0.01, 0.035, 0.045],
        [-0.41, 0.01, 0.014, 0.02],
    ];
    // White furrows from the chin to the navel.
    let paint = |n: usize, part: usize| match (part, n) {
        (2, 0..=3) => 0xd4d8d6,
        (2, _) => 0x5a666e,
        (1, 0..=1) => 0x3e4a54,
        _ if n.is_multiple_of(2) => 0x2c363e,
        _ => 0x323d46,
    };
    b.skin(rings, 6, &paint);
    // Flukes, pale below, cut in the middle.
    b.fins([[0.0, 0.012, -0.385], [0.1, 0.012, -0.44], [0.17, 0.014, -0.5], [0.0, 0.012, -0.45]], 0x2c363e);
    b.fins([[0.02, 0.004, -0.395], [0.09, 0.004, -0.44], [0.13, 0.004, -0.475], [0.02, 0.004, -0.445]], 0xb8c0c0);
    // The low fin far behind.
    b.fin([[0.0, 0.085, -0.08], [0.0, 0.065, -0.2], [0.0, 0.1, -0.19], [0.0, 0.115, -0.15]], 0x26303a);
    // Very long flippers.
    b.limb = 1;
    b.fins([[0.095, -0.05, 0.24], [0.1, -0.06, 0.16], [0.24, -0.1, 0.03], [0.25, -0.095, 0.1]], 0x323d46);
    b.fins([[0.25, -0.095, 0.1], [0.24, -0.1, 0.03], [0.34, -0.12, -0.07], [0.35, -0.12, -0.03]], 0xc8cecc);
    b.limb = 0;
    if near {
        b.eyes(0.33, -0.03, 0.092, 0.005);
        // Barnacles on the head and round the hole it blows from.
        for (x, y, z) in [(0.02, 0.07, 0.38), (-0.03, 0.075, 0.34), (0.045, 0.045, 0.41), (-0.05, 0.04, 0.43), (0.0, 0.055, 0.42)] {
            b.bar(v([x, y - 0.008, z]), v([x, y + 0.008, z]), (0.01, 0.007), 0xc8c4b4);
        }
        b.bar(v([0.0, 0.085, 0.27]), v([0.0, 0.1, 0.25]), (0.018, 0.013), 0x1c242a);
    }
}

/// A shape as it is drawn: every point only once, for bending them is what costs.
pub struct Shape {
    pub points: Vec<(Vec3, u8)>,
    pub sides: Vec<Side>,
}
#[derive(Clone, Copy, Debug)]
pub struct Side {
    /// Numbers of points.
    pub at: [u16; 4],
    pub normal: Vec3,
    pub colour: [u8; 4],
}
impl Shape {
    pub fn new(faces: &[Face]) -> Shape {
        let mut points: Vec<(Vec3, u8)> = Vec::new();
        let mut number = |p: (Vec3, u8)| {
            let old = points.iter().position(|q| *q == p);
            old.unwrap_or_else(|| {
                points.push(p);
                points.len() - 1
            }) as u16
        };
        let sides = faces.iter().map(|f| Side { at: f.at.map(|p| number((p, f.limb))), normal: f.normal, colour: f.colour }).collect();
        Shape { points, sides }
    }
}

/// Every shape, made once, in the order of the kinds.
pub struct Shapes(Vec<[Shape; 3]>);
impl Default for Shapes {
    fn default() -> Shapes {
        Shapes(Kind::all().map(|k| [Detail::Near, Detail::Plain, Detail::Speck].map(|d| Shape::new(&shape(k, d)))).collect())
    }
}
impl Shapes {
    /// The one for a body of that length so far away.
    pub fn of(&self, kind: Kind, size: f32, far: f32) -> &Shape {
        &self.0[kind as usize][Detail::of(kind, size, far) as usize]
    }
}

/// How fast a stroke goes round, in radians a second, for a body of that length at that speed.
pub fn beat(size: f32, speed: f32) -> f32 {
    (PI + speed / size.max(0.1) * 3.2).min(26.0)
}
