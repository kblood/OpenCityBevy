//! Steering wheels, round their own middle and upright; whoever puts one somewhere leans and turns it. It turns, so its shades may
//! only depend on how far something is from its middle.

use crate::kit::{Parts, round, shade};
use glam::Vec3;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rim {
    Family,
    Sport,
    Classic,
    /// Of lorries, buses and vans: two spokes go up.
    Work,
    /// Of boats.
    Helm,
}

impl Rim {
    pub const ALL: [Rim; 5] = [Rim::Family, Rim::Sport, Rim::Classic, Rim::Work, Rim::Helm];
}

/// From the middle of the wheel to that of its rim: where the hands are.
pub const RADIUS: f32 = 0.17;

/// A spoke from the hub to the rim: with the clock from the top, and its half widths there.
fn spoke(p: &mut Parts, turn: f32, (from, to): (f32, f32), (inner, outer): (f32, f32), z: (f32, f32), colour: u32) {
    const DEEP: f32 = 0.010;
    let way = round(turn, 1.0);
    // To the right of somebody who looks from the hub to the rim.
    let across = round(turn + TAU / 4.0, 1.0);
    let at = |r: f32, x: f32, z: f32| way * r + across * x + Vec3::Z * z;
    let near = [at(from, inner, z.0), at(to, outer, z.1), at(to, -outer, z.1), at(from, -inner, z.0)];
    let far = near.map(|c| c + Vec3::Z * DEEP);
    p.flat(&near, colour, false);
    p.flat(&[far[0], far[1], near[1], near[0]], shade(colour, 0.62), false);
    p.flat(&[near[3], near[2], far[2], far[3]], shade(colour, 0.62), false);
}

fn rim(p: &mut Parts, thick: f32, sides: usize, colours: impl Fn(usize) -> u32) {
    /// Round the rim's own middle, from its outer side over the near one: where, and how light.
    const ROUND: [(f32, f32); 6] = [(1.0, 0.0), (0.5, -0.87), (-0.5, -0.87), (-1.0, 0.0), (-0.5, 0.87), (0.5, 0.87)];
    const LIGHT: [f32; 6] = [0.92, 1.12, 0.78, 0.55, 0.4, 0.5];
    for i in 0..sides {
        let [a, b] = [i, i + 1].map(|i| (i as f32 - 0.5) / sides as f32 * TAU);
        let at = |turn: f32, (r, z): (f32, f32)| round(turn, RADIUS + r * thick) + Vec3::Z * z * thick;
        for (k, light) in LIGHT.into_iter().enumerate() {
            let (from, to) = (ROUND[k], ROUND[(k + 1) % 6]);
            p.flat(&[at(a, from), at(a, to), at(b, to), at(b, from)], shade(colours(i), light), false);
        }
    }
}

pub fn wheel(which: Rim) -> Parts {
    let mut p = Parts::default();
    let near = |r: f32, turn: f32, z: f32| round(turn, r) + Vec3::Z * z;
    match which {
        Rim::Family => {
            rim(&mut p, 0.0135, 20, |_| 0x33353c);
            for turn in [1.28, -1.28] {
                spoke(&mut p, turn, (0.05, 0.160), (0.024, 0.016), (-0.010, -0.004), 0x3c3e46);
                spoke(&mut p, turn, (0.062, 0.150), (0.010, 0.006), (-0.0115, -0.0055), 0xa9adb6);
            }
            spoke(&mut p, TAU / 2.0, (0.04, 0.160), (0.024, 0.018), (-0.010, -0.004), 0x3c3e46);
            // The pad: wide, with cut corners, and a plain ring on it.
            let shape = [(0.060, 0.012), (0.040, -0.050), (-0.040, -0.050), (-0.060, 0.012), (-0.044, 0.044), (0.044, 0.044)];
            pad(&mut p, &shape, -0.012, 0x45474f);
            p.arc(Vec3::NEG_Z * 0.0255, (0.0085, 0.0125), (0.0, TAU), 8, 0xb4b8c0, false);
        }
        Rim::Sport => {
            // A mark at the top tells how far it is turned.
            rim(&mut p, 0.0148, 20, |i| if i == 0 { 0xd8a62c } else { 0x2c2d33 });
            for turn in [1.30, -1.30, TAU / 2.0] {
                spoke(&mut p, turn, (0.035, 0.160), (0.020, 0.013), (-0.010, -0.004), 0xa4a8b2);
                for r in [0.075, 0.100, 0.124] {
                    p.disc(near(r, turn, -0.0115), 0.0062, 6, 0x24252a, false);
                }
            }
            let ring: Vec<(f32, f32)> = (0..10).map(|i| round(-(i as f32) / 10.0 * TAU, 0.040)).map(|c| (c.x, c.y)).collect();
            pad(&mut p, &ring, -0.012, 0x33343b);
            p.arc(Vec3::NEG_Z * 0.0255, (0.018, 0.024), (0.0, TAU), 10, 0xb0392e, false);
        }
        Rim::Classic => {
            rim(&mut p, 0.0098, 22, |_| 0x8a5a34);
            for turn in [1.45, -1.45, TAU / 2.0] {
                spoke(&mut p, turn, (0.03, 0.163), (0.012, 0.009), (-0.008, -0.002), 0xc4c8d0);
                spoke(&mut p, turn, (0.05, 0.150), (0.0035, 0.0025), (-0.0095, -0.0035), 0x4a4c54);
            }
            let ring: Vec<(f32, f32)> = (0..10).map(|i| round(-(i as f32) / 10.0 * TAU, 0.040)).map(|c| (c.x, c.y)).collect();
            pad(&mut p, &ring, -0.010, 0xb9bdc6);
            p.disc(Vec3::NEG_Z * 0.0235, 0.026, 10, 0x6e4526, false);
        }
        Rim::Work => {
            rim(&mut p, 0.0125, 20, |_| 0x3a3c42);
            for turn in [0.80, -0.80, TAU / 2.0 - 0.7, TAU / 2.0 + 0.7] {
                spoke(&mut p, turn, (0.045, 0.162), (0.016, 0.011), (-0.012, -0.004), 0x4c4f56);
            }
            let ring: Vec<(f32, f32)> = (0..10).map(|i| round(-(i as f32) / 10.0 * TAU, 0.054)).map(|c| (c.x, c.y)).collect();
            pad(&mut p, &ring, -0.012, 0x5a5d65);
            p.disc(Vec3::NEG_Z * 0.0255, 0.030, 10, 0x3a3c42, false);
        }
        Rim::Helm => {
            rim(&mut p, 0.0120, 20, |_| 0xd6d2c4);
            for turn in [0.72, -0.72, TAU / 2.0] {
                spoke(&mut p, turn, (0.02, 0.162), (0.010, 0.010), (-0.008, -0.002), 0xa4a8b2);
            }
            let ring: Vec<(f32, f32)> = (0..10).map(|i| round(-(i as f32) / 10.0 * TAU, 0.034)).map(|c| (c.x, c.y)).collect();
            pad(&mut p, &ring, -0.010, 0x3a4658);
        }
    }
    p
}

/// The middle of a wheel: a flat shape with its corners against the clock, on a low cone.
fn pad(p: &mut Parts, shape: &[(f32, f32)], z: f32, colour: u32) {
    const HIGH: f32 = 0.012;
    let at = |i: usize, by: f32, z: f32| {
        let (x, y) = shape[i % shape.len()];
        Vec3::new(x * by, y * by, z)
    };
    let top: Vec<Vec3> = (0..shape.len()).map(|i| at(i, 0.82, z - HIGH)).collect();
    p.flat(&top, colour, false);
    for i in 0..shape.len() {
        p.flat(&[at(i, 1.0, z), at(i + 1, 1.0, z), at(i + 1, 0.82, z - HIGH), at(i, 0.82, z - HIGH)], shade(colour, 0.74), false);
    }
}
