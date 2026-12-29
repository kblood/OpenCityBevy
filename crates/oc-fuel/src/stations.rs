//! The filling stations of the city: where they are, their pumps, and what is built beside those.
//!
//! All of them are the same building, turned or not. A lot is its middle and which way it opens: x and z of a point on it are
//! `at + out * local`. The names are those over the roofs.

use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub id: &'static str,
    pub name: &'static str,
    pub at: [f32; 2],
    pub out: f32,
    /// A litre.
    pub cents: i64,
}
const fn station(id: &'static str, name: &'static str, x: f32, z: f32, out: f32, cents: i64) -> Station {
    Station { id, name, at: [x, z], out, cents }
}
/// The dear ones are those on the way out of the town.
pub const STATIONS: [Station; 14] = [
    station("kettle", "Kettle Corner Shop", -494.13, -562.9, -1.0, 62),
    station("brindle-fuel", "Brindle Fuel", -97.59, -120.48, -1.0, 55),
    station("breakwater", "Breakwater Fuel Stop", -549.19, -478.33, 1.0, 64),
    station("key-lime-stop", "Key Lime Fuel Stop", -94.34, -562.9, -1.0, 63),
    station("sunfish", "Sunfish Fuel Stop", -85.14, -478.33, 1.0, 60),
    station("heron", "Heron Petrol", -256.68, -411.58, -1.0, 57),
    station("driftwood", "Driftwood Petrol", -244.98, -332.49, 1.0, 56),
    station("ledger", "Ledger Petrol", -374.17, -265.74, -1.0, 58),
    station("ibis", "Ibis Fuel Stop", -77.16, -265.74, -1.0, 57),
    station("key-lime-go", "Key Lime Fuel & Go", -452.62, -120.48, -1.0, 59),
    station("sunray", "Sunray Gas", -535.12, -37.66, 1.0, 61),
    station("brindle-petrol", "Brindle Petrol", -87.54, -37.66, 1.0, 54),
    station("egret", "Egret Gas", 2083.66, -129.16, -1.0, 58),
    station("tidewater", "Tidewater Fuel Stop", 2148.59, -37.66, 1.0, 60),
];

/// The six pumps of a lot, in three islands of two.
pub const PUMPS: [[f32; 2]; 6] = [[4.0, 5.2], [4.0, 10.6], [10.0, 5.2], [10.0, 10.6], [16.0, 5.2], [16.0, 10.6]];
/// Half of a pump, which is a solid box of the city, and the height of its middle.
pub const HALF: Vec3 = Vec3::new(0.375, 0.8, 0.275);
pub const MIDDLE: f32 = 1.16;
/// The top of the islands.
const ISLAND: f32 = 0.34;
/// Farther than this from the middle of the pumps there is nothing of a station that matters here.
pub const REACH: f32 = 16.0;

impl Station {
    pub fn point(&self, x: f32, z: f32) -> Vec2 {
        Vec2::from(self.at) + self.out * Vec2::new(x, z)
    }
    /// Between the pumps.
    pub fn middle(&self) -> Vec2 {
        self.point(10.0, 7.9)
    }
    pub fn pump(&self, i: usize) -> Vec2 {
        self.point(PUMPS[i][0], PUMPS[i][1])
    }
    /// The middle of a pump's box.
    pub fn box_of(&self, i: usize) -> Vec3 {
        let p = self.pump(i);
        Vec3::new(p.x, MIDDLE, p.y)
    }
}

/// The nearest station, and how far its pumps are.
pub fn nearest(p: Vec2) -> (usize, f32) {
    let off = STATIONS.iter().map(|s| s.middle().distance(p)).enumerate();
    off.min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, f32::MAX))
}

/// The pump that whatever has the distance `off` from each stands at: the nearest within `reach`.
pub fn pump_at(station: usize, reach: f32, off: impl Fn(Vec2) -> f32) -> Option<usize> {
    let all = (0..PUMPS.len()).map(|i| (i, off(STATIONS[station].pump(i)))).filter(|p| p.1 < reach);
    all.min_by(|a, b| a.1.total_cmp(&b.1)).map(|p| p.0)
}

/// Which pump a shot that ended at `p` has hit.
pub fn struck(p: Vec3) -> Option<(usize, usize)> {
    let (station, off) = nearest(Vec2::new(p.x, p.z));
    if off > REACH {
        return None;
    }
    let edge = HALF + Vec3::splat(0.12);
    (0..PUMPS.len()).find(|i| (p - STATIONS[station].box_of(*i)).abs().cmple(edge).all()).map(|i| (station, i))
}

/// How far `p` is from the side of a car that stands at `at`, 0 inside of it.
pub fn beside(at: Vec2, yaw: f32, half: Vec2, p: Vec2) -> f32 {
    let (sin, cos) = yaw.sin_cos();
    let way = p - at;
    let local = Vec2::new(way.x * cos - way.y * sin, way.x * sin + way.y * cos).abs();
    (local - half).max(Vec2::ZERO).length()
}

// ---- what is built ------------------------------------------------------------------------------------------------------

/// The same fields as the economy's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub centre: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    /// 0xRRGGBB
    pub colour: u32,
    pub solid: bool,
}

/// The colour of the cans.
pub const RED: u32 = 0xb83a2c;
pub const CAN: Vec3 = Vec3::new(0.18, 0.4, 0.32);

/// On the island in the middle, between its pumps: a rack with cans, so that one sees there are some.
pub fn rack(s: &Station) -> Vec<Block> {
    let mut out = Vec::with_capacity(5);
    let mut put = |x: f32, y: f32, z: f32, size: Vec3, colour: u32, solid: bool| {
        let p = s.point(x, z);
        out.push(Block { centre: Vec3::new(p.x, y, p.y), size, yaw: 0.0, colour, solid });
    };
    put(10.0, ISLAND + 0.22, 7.9, Vec3::new(0.5, 0.44, 1.3), 0x5c6470, true);
    for z in [-0.42, 0.0, 0.42] {
        put(10.0, ISLAND + 0.44 + CAN.y / 2.0, 7.9 + z, CAN, RED, false);
        put(10.0, ISLAND + 0.44 + CAN.y + 0.02, 7.9 + z, Vec3::new(0.05, 0.05, 0.18), 0x222428, false);
    }
    out
}

/// Soot round every pump that has burnt out. Only paint: the city's own box is what one runs into.
pub fn soot(s: &Station, burnt: impl Iterator<Item = usize>) -> Vec<Block> {
    let mut out = Vec::new();
    for i in burnt {
        let at = s.box_of(i);
        let black = |centre: Vec3, size: Vec3, colour: u32| Block { centre, size, yaw: 0.0, colour, solid: false };
        out.push(black(at, HALF * 2.0 + Vec3::splat(0.05), 0x1b1a19));
        out.push(black(Vec3::new(at.x, ISLAND + 0.02, at.z), Vec3::new(1.1, 0.03, 2.2), 0x262422));
    }
    out
}
