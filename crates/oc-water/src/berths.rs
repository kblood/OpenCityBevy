//! Where boats lie, and where the few that are under way go.

use crate::{
    boat::{Boat, Helm, Model, ahead, left, turn_to},
    water::{FAR, JETTY_HALF, LAKE, MOLE, PONTOON_HALF, PONTOONS, Sea, flat},
};
use glam::Vec2;
use std::f32::consts::FRAC_PI_2;

/// The files in `assets/boats`.
pub const BOATS: [&str; 9] = [
    "skerry_speedboat",
    "gannet_jetski",
    "reed_airboat",
    "harbour_rib",
    "cormorant_trawler",
    "tern_sloop",
    "heron_cruiser",
    "harbour_patrol",
    "otter_rowboat",
];

/// Whose boat lies there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// The player's from the start.
    Yours,
    /// Somebody's: taking it is theft.
    Somebodys,
    Police,
}

#[derive(Clone, Copy, Debug)]
pub struct Berth {
    pub boat: &'static str,
    /// The edge it lies along and the way out from there; `out` is zero for a boat at anchor.
    pub edge: Vec2,
    pub out: Vec2,
    pub yaw: f32,
    pub whose: Whose,
    pub paint: u32,
}

/// Room for the fenders between the hull and the edge.
const FENDER: f32 = 0.38;

impl Berth {
    pub fn place(&self, m: &Model) -> Vec2 {
        self.edge + self.out * (m.half().x + FENDER)
    }
}

const fn at(boat: &'static str, edge: (f32, f32), out: (f32, f32), yaw: f32, whose: Whose, paint: u32) -> Berth {
    Berth { boat, edge: Vec2::new(edge.0, edge.1), out: Vec2::new(out.0, out.1), yaw, whose, paint }
}

/// The side of a pontoon towards -z and towards +z.
const fn north(p: usize, x: f32) -> (f32, f32) {
    (x, PONTOONS[p] - PONTOON_HALF)
}
const fn south(p: usize, x: f32) -> (f32, f32) {
    (x, PONTOONS[p] + PONTOON_HALF)
}
const DOWN: (f32, f32) = (0.0, -1.0);
const UP: (f32, f32) = (0.0, 1.0);

/// Every boat that lies still. All bows point out to sea, on the lake to its middle.
pub const BERTHS: [Berth; 12] = [
    at("heron_cruiser", north(0, 628.6), DOWN, FRAC_PI_2, Whose::Somebodys, 0xe4e2da),
    at("tern_sloop", north(0, 643.4), DOWN, FRAC_PI_2, Whose::Somebodys, 0x2f5d7c),
    at("skerry_speedboat", south(0, 626.4), UP, FRAC_PI_2, Whose::Somebodys, 0xc8402f),
    at("otter_rowboat", south(0, 633.6), UP, FRAC_PI_2, Whose::Yours, 0x3f7a63),
    at("gannet_jetski", south(0, 639.4), UP, FRAC_PI_2, Whose::Somebodys, 0xe0a02c),
    at("harbour_patrol", north(1, 627.6), DOWN, FRAC_PI_2, Whose::Police, 0xdfe5ea),
    at("skerry_speedboat", south(1, 627.4), UP, FRAC_PI_2, Whose::Somebodys, 0x3d6fb0),
    // In front, with a free way out: in Low Season one flees in it.
    at("harbour_rib", south(1, 637.6), UP, FRAC_PI_2, Whose::Somebodys, 0xd8662b),
    at("cormorant_trawler", (636.0, MOLE + 3.0), UP, FRAC_PI_2, Whose::Somebodys, 0x2c6a5c),
    // Just off the beach, where one wades out to it.
    at("gannet_jetski", (662.0, -300.0), (0.0, 0.0), FRAC_PI_2, Whose::Somebodys, 0xc23f6e),
    at("reed_airboat", (LAKE.x + JETTY_HALF, 577.2), (1.0, 0.0), 0.0, Whose::Somebodys, 0x5f7a3a),
    at("otter_rowboat", (LAKE.x - JETTY_HALF, 577.2), (-1.0, 0.0), 0.0, Whose::Somebodys, 0xb8863c),
];

/// Whether a boat here lies by something it is moored to, and not at its anchor.
pub fn alongside(p: Vec2) -> bool {
    let quay = (606.0..656.0).contains(&p.x) && PONTOONS.iter().any(|z| (p.y - z).abs() < 6.5);
    quay || (606.0..668.0).contains(&p.x) && (p.y - MOLE).abs() < 10.0 || p.distance(Vec2::new(LAKE.x, 577.0)) < 8.0
}

/// A round through the bay, sailed again and again.
#[derive(Clone, Copy, Debug)]
pub struct Route {
    pub boat: &'static str,
    pub paint: u32,
    /// Share of full throttle.
    pub pace: f32,
    pub points: &'static [Vec2],
}
const fn p(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}
pub const ROUTES: [Route; 3] = [
    Route {
        boat: "cormorant_trawler",
        paint: 0x8c3b2e,
        pace: 0.7,
        points: &[p(720.0, 60.0), p(705.0, 330.0), p(800.0, 470.0), p(930.0, 300.0), p(900.0, -120.0), p(780.0, -180.0)],
    },
    Route {
        boat: "heron_cruiser",
        paint: 0x2b3f58,
        pace: 0.5,
        points: &[
            p(760.0, 420.0),
            p(700.0, 120.0),
            p(800.0, -215.0),
            p(730.0, -260.0),
            p(850.0, -420.0),
            p(1000.0, -100.0),
            p(960.0, 330.0),
        ],
    },
    Route {
        boat: "gannet_jetski",
        paint: 0x36a0a8,
        pace: 0.55,
        points: &[p(700.0, -230.0), p(745.0, -330.0), p(705.0, -470.0), p(800.0, -540.0), p(850.0, -330.0), p(790.0, -215.0)],
    },
];

/// Something a boat keeps clear of: place, velocity, radius.
pub type Other = (Vec2, Vec2, f32);

/// How a boat under way steers for its next point and round others. Moves `next` on when the point is reached.
pub fn sail_on(route: &Route, next: &mut usize, boat: &Boat, m: &Model, others: &[Other]) -> Helm {
    let here = flat(boat.at);
    let n = route.points.len();
    *next %= n;
    let reach = 14.0 + boat.speed().max(0.0) * 1.2 / m.turn_rate;
    if here.distance(route.points[*next]) < reach {
        *next = (*next + 1) % n;
    }
    let (way, slow) = dodge((route.points[*next] - here).normalize_or(ahead(boat.yaw)), boat, m, others);
    let off = turn_to(boat.yaw, way.x.atan2(way.y));
    let steer = (off * 1.6 - boat.turn * 0.8).clamp(-1.0, 1.0);
    let pace = route.pace * slow * (1.0 - 0.45 * off.abs().min(1.0));
    Helm { drive: pace, steer, brake: false }
}

/// Bends a way round the others, and how much slower to go meanwhile.
pub fn dodge(mut way: Vec2, boat: &Boat, m: &Model, others: &[Other]) -> (Vec2, f32) {
    let (here, mut slow) = (flat(boat.at), 1.0f32);
    let (fwd, side) = (ahead(boat.yaw), left(boat.yaw));
    let own = flat(boat.velocity);
    for &(at, velocity, radius) in others {
        // Where both are at their closest within the next seconds.
        let (gap, drift) = (at - here, velocity - own);
        let when = (-gap.dot(drift) / drift.length_squared().max(0.01)).clamp(0.0, 9.0);
        let close = gap + drift * when;
        let clear = radius + m.half().z + 5.0;
        if gap.dot(fwd) < -2.0 || gap.length() > 90.0 || close.length() > clear {
            continue;
        }
        // Ships that meet both turn right.
        let turn = if close.dot(side) < -clear * 0.5 { side } else { -side };
        let need = 1.0 - close.length() / clear;
        way = (way + turn * (0.6 + 1.6 * need)).normalize_or(turn);
        if gap.length() < clear * 1.6 {
            slow = slow.min(0.25);
        }
    }
    (way, slow)
}

/// Whether a boat may be left lying at a place: water, inside the map, deep enough.
pub fn floats_at(sea: &Sea, p: Vec2, m: &Model) -> bool {
    p.x < FAR.x && p.y.abs() < FAR.y && sea.depth(p) > m.waterline.min(m.draught) * 0.5
}
