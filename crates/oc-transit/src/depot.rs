//! Where a bus stands ready for whoever wants to drive it: the depot by Lake Road, and two places in the streets.
//!
//! The depot is a roof on posts, open to the north, on the empty ground west of the stop at Lake Road. Its buses leave between the
//! trees of the pavement before it: the outer two straight on, the middle one to either side.

use crate::{lines::LINES, numbers, tram::Slab};
use glam::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI};

pub struct Stand {
    pub line: usize,
    /// The middle of the bus.
    pub at: Vec2,
    pub yaw: f32,
    /// The stop where a shift from here begins.
    pub first: usize,
}
const fn stand(line: usize, at: [f32; 2], yaw: f32, first: usize) -> Stand {
    Stand { line, at: Vec2::from_array(at), yaw, first }
}
/// How many of them are at the depot. They come first.
pub const BAYS: usize = 3;
pub const PLACES: usize = 5;
pub static STANDS: [Stand; PLACES] = [
    // The shift of line 10 ends across the street from where it began.
    stand(0, [-39.8, 560.0], PI, 5),
    stand(2, [-35.2, 560.0], PI, 1),
    stand(1, [-30.6, 560.0], PI, 3),
    // Along the kerb, where nobody else parks: a hand's breadth on it, so that the line's own buses get by.
    stand(1, [350.0, 374.95], -FRAC_PI_2, 4),
    stand(2, [-447.0, 207.55], -FRAC_PI_2, 3),
];

/// The clerk stands before the hut and looks over the yard to the street.
pub const CLERK: Vec2 = Vec2::new(-22.6, 548.2);
pub const CLERK_YAW: f32 = PI;
pub const CLERK_NAME: &str = "Ottavia";
/// The middle of the yard, for the map.
pub const YARD: Vec2 = Vec2::new(-33.0, 552.0);

/// The stand nearest to `p` and how far it is.
pub fn nearest(p: Vec2) -> (usize, f32) {
    let far = |s: &Stand| s.at.distance(p);
    STANDS.iter().map(far).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, f32::INFINITY))
}

const ASPHALT: u32 = 0x4b_4f53;
const CREAM: u32 = 0xe6_dfca;
const TEAL: u32 = 0x2f_8f95;
const STEEL: u32 = 0x3f_6f78;
const LINE: u32 = 0xd8_d4c4;
const WARM: u32 = 0xff_e2b0;
const AMBER: u32 = 0xff_b038;
const GLASS: u32 = 0x9c_c2c6;

/// Where the roof begins and ends.
const WEST: f32 = -43.4;
const EAST: f32 = -27.0;
const NORTH: f32 = 553.2;
const SOUTH: f32 = 567.6;
/// The roof's underside. A bus is 3.1 m high.
const CLEAR: f32 = 4.2;

/// The depot, to be drawn and made solid.
pub fn blocks() -> Vec<(String, Vec<Slab>)> {
    let mut out: Vec<Slab> = vec![];
    let mut put = |at: [f32; 3], size: [f32; 3], colour: u32, solid: bool, lit: bool| {
        out.push(Slab { at: at.into(), size: size.into(), colour, solid, lit });
    };
    let (x, z) = ((WEST + EAST) / 2.0, (NORTH + SOUTH) / 2.0);
    let (wide, deep) = (EAST - WEST, SOUTH - NORTH);
    // The yard, and the two ways over the pavement between its trees.
    put([-32.8, 0.015, 551.8], [24.8, 0.03, 32.8], ASPHALT, false, false);
    for way in [-40.05, -30.75] {
        put([way, 0.168, 533.3], [6.0, 0.02, 3.7], ASPHALT, false, false);
    }
    put([x, CLEAR + 0.15, z], [wide, 0.3, deep], CREAM, true, false);
    // The board over the bays, with the lines' numbers for those who come from the street.
    put([x, CLEAR + 0.35, NORTH - 0.1], [wide + 0.3, 1.1, 0.2], TEAL, true, false);
    for s in &STANDS[..BAYS] {
        for [right, up, long] in numbers::strokes(LINES[s.line].number, 0.13) {
            // Whoever reads it looks south, and has the west to their right.
            put([s.at.x - right, CLEAR + 0.35 + up, NORTH - 0.22], [long, 0.12, 0.05], AMBER, false, true);
        }
        for along in [-3.6, 2.6] {
            put([s.at.x, CLEAR - 0.04, s.at.y + along], [0.3, 0.08, 1.6], WARM, false, true);
        }
    }
    // Lines between the bays, and a low wall that no bus rolls over.
    for i in 0..=BAYS {
        let line = STANDS[0].at.x + (i as f32 - 0.5) * 4.6;
        put([line, 0.035, z], [0.12, 0.012, deep - 1.0], LINE, false, false);
    }
    put([x, 0.45, SOUTH - 0.15], [wide, 0.9, 0.3], CREAM, true, false);
    for post in [WEST + 0.25, EAST - 0.25] {
        for at in [NORTH + 0.3, z, SOUTH - 0.45] {
            put([post, CLEAR / 2.0, at], [0.3, CLEAR, 0.3], STEEL, true, false);
        }
    }
    // The clerk's hut, with a lamp over its door.
    let hut = Vec3::new(CLERK.x, 0.0, CLERK.y + 3.0);
    put([hut.x, 1.35, hut.z], [3.6, 2.7, 3.0], CREAM, true, false);
    put([hut.x, 2.8, hut.z - 0.2], [4.2, 0.2, 3.8], TEAL, true, false);
    put([hut.x + 0.85, 1.05, hut.z - 1.51], [0.95, 2.1, 0.06], STEEL, false, false);
    put([hut.x - 0.75, 1.5, hut.z - 1.51], [1.5, 0.9, 0.06], GLASS, false, false);
    put([hut.x, 2.55, hut.z - 1.55], [1.4, 0.1, 0.1], WARM, false, true);
    vec![("transit/depot".into(), out)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ahead,
        bus::{HALF, TO_DRIVER},
        flat, from_frame,
        lines::Place,
        right,
    };

    /// Distance from `p` to the box on the ground.
    fn gap(s: &Slab, p: Vec2) -> f32 {
        let (at, half) = (flat(s.at), flat(s.size) / 2.0);
        ((p - at).abs() - half).max(Vec2::ZERO).length()
    }
    fn solid() -> Vec<Slab> {
        let walls = |s: &Slab| s.solid && s.at.y - s.size.y / 2.0 < 3.3;
        blocks().into_iter().flat_map(|b| b.1).filter(walls).collect()
    }

    #[test]
    fn a_bus_fits_its_bay_and_one_gets_to_its_wheel() {
        let walls = solid();
        assert!(walls.len() >= 9, "{}", walls.len());
        for (i, s) in STANDS[..BAYS].iter().enumerate() {
            let (way, side) = (ahead(s.yaw), right(s.yaw));
            // The whole bus and the yard before it, a step wider than it is.
            for along in -6..=16 {
                for across in [-1.0, 0.0, 1.0] {
                    let p = s.at + way * along as f32 + side * across * (HALF.x + 0.3);
                    assert!(walls.iter().all(|w| gap(w, p) > 0.05), "bay {i}: something at {p}");
                }
            }
            let door = flat(from_frame(Vec3::new(s.at.x, 0.0, s.at.y), s.yaw, TO_DRIVER + Vec3::X * 1.3));
            assert!(walls.iter().all(|w| gap(w, door) > 0.5), "bay {i}: no way to the wheel at {door}");
            assert!(STANDS[..BAYS].iter().all(|o| o.at.x == s.at.x || (o.at.x - s.at.x).abs() > HALF.x * 2.0 + 1.5));
        }
        // The two ways out are as wide as the trees allow: these stand at -44.7, -35.4 and -26.1.
        for (s, tree) in [(0, -44.7), (0, -35.4), (2, -35.4), (2, -26.1)] {
            assert!((STANDS[s].at.x - tree).abs() > HALF.x + 2.0);
        }
    }

    #[test]
    fn every_line_has_a_bus_at_the_depot_and_none_stands_at_a_stop() {
        let mut lines: Vec<usize> = STANDS[..BAYS].iter().map(|s| s.line).collect();
        lines.sort();
        assert_eq!(lines, [0, 1, 2]);
        for s in &STANDS {
            assert!(s.first < LINES[s.line].stops.len());
            assert!(Place::all().all(|p| p.stop().shelter.distance(s.at) > 14.0));
        }
        assert_eq!(nearest(CLERK).0, 2);
        let (stand, far) = nearest(Vec2::new(300.0, 374.95));
        assert!(stand == 3 && (far - 50.0).abs() < 0.01);
    }

    #[test]
    fn one_can_ask_the_clerk() {
        assert!(solid().iter().all(|w| gap(w, CLERK) > 0.6 && gap(w, CLERK + ahead(CLERK_YAW) * 1.5) > 1.0));
        // Nothing of it reaches the pavement of Lake Road or the lake.
        for s in blocks().iter().flat_map(|b| &b.1).filter(|s| s.solid) {
            let (low, high) = (flat(s.at) - flat(s.size) / 2.0, flat(s.at) + flat(s.size) / 2.0);
            assert!(low.x > -46.0 && high.x < -16.0 && low.y > 536.0 && high.y < 570.0, "{low} {high}");
        }
        // Lamps for the night.
        assert!(blocks()[0].1.iter().filter(|s| s.lit).count() > 20);
    }
}
