//! Boats and aircraft for sale at the broker's by the quay. A boat lies at a free berth at once and is the water's from then on; an
//! aircraft stands at the airfield whenever he is not out with it.

use crate::{
    dialog::Row,
    estate::{End, Estate, TOWER},
};
use glam::{Vec2, Vec3};
use std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, Debug)]
pub struct Boat {
    pub model: &'static str,
    pub name: &'static str,
    pub price: i64,
    pub paint: u32,
    /// Half its width.
    pub half: f32,
}
const fn boat(model: &'static str, name: &'static str, price: i64, paint: u32, half: f32) -> Boat {
    Boat { model, name, price, paint, half }
}
pub const BOATS: [Boat; 7] = [
    boat("gannet_jetski", "Gannet Jet Ski", 900, 0x2f8f8a, 0.61),
    boat("reed_airboat", "Reed Airboat", 1_900, 0x6a7f3c, 1.14),
    boat("harbour_rib", "Harbour RIB", 2_600, 0x3a4b5c, 1.24),
    boat("skerry_speedboat", "Skerry Speedboat", 4_200, 0xe6dfcf, 1.18),
    boat("tern_sloop", "Tern Sloop", 7_500, 0x8a3b32, 1.35),
    boat("cormorant_trawler", "Cormorant Trawler", 9_500, 0x2f5f4a, 1.95),
    boat("heron_cruiser", "Heron Cruiser", 24_000, 0xf0ece2, 1.7),
];

/// A free length of pontoon.
#[derive(Clone, Copy, Debug)]
pub struct Berth {
    /// On the edge of the planks, and which way along z the water is.
    edge: Vec2,
    out: f32,
    pub words: &'static str,
}
/// The ends of the two pontoons, where the harbour's own boats leave room for the longest of ours.
pub const BERTHS: [Berth; 3] = [
    Berth { edge: Vec2::new(647.2, 56.4), out: 1.0, words: "at the end of the pontoon behind you" },
    Berth { edge: Vec2::new(641.0, 413.6), out: -1.0, words: "at the south pontoon" },
    Berth { edge: Vec2::new(647.2, 416.4), out: 1.0, words: "at the end of the south pontoon" },
];
/// Bows point out to sea.
pub const BERTH_YAW: f32 = FRAC_PI_2;
impl Berth {
    pub fn place(&self, half: f32) -> Vec2 {
        self.edge + Vec2::new(0.0, self.out * (half + 0.38))
    }
}
/// The first berth where none of these lies.
pub fn free_berth(boats: &[Vec2]) -> Option<&'static Berth> {
    BERTHS.iter().find(|b| boats.iter().all(|p| p.distance(b.place(1.2)) > 5.0))
}

#[derive(Clone, Copy, Debug)]
pub struct Aircraft {
    pub model: &'static str,
    pub name: &'static str,
    pub price: i64,
    pub paint: u32,
    /// Its place on the apron, nose to the taxiway.
    at: Vec2,
}
const fn aircraft(model: &'static str, name: &'static str, price: i64, paint: u32, x: f32, z: f32) -> Aircraft {
    Aircraft { model, name, price, paint, at: Vec2::new(x, z) }
}
pub const AIRCRAFT: [Aircraft; 5] = [
    aircraft("drift_ultralight", "Drift Ultralight", 4_800, 0x4f86a8, -846.0, 9.0),
    aircraft("plover_plane", "Plover", 14_000, 0xc85a34, -846.0, 21.0),
    aircraft("swift_stunt", "Swift Stunt Plane", 26_000, 0x3b4f8f, -846.0, -3.0),
    aircraft("kestrel_heli", "Kestrel Light Helicopter", 45_000, 0x2c3338, -846.0, -13.0),
    aircraft("courier_twin", "Courier Twin", 60_000, 0xe9e4d6, -846.0, -28.0),
];

/// One of his aircraft and the place it belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// The model, or the tower for the one that came with it.
    pub key: &'static str,
    pub model: &'static str,
    pub paint: u32,
    pub at: Vec3,
    pub yaw: f32,
}
/// The pad on the roof of the tower.
const PAD: Vec3 = Vec3::new(496.13, 107.36, 68.95);

pub fn stands(estate: &Estate, end: End) -> Vec<Stand> {
    let own = AIRCRAFT.iter().filter(|a| estate.aircraft.contains(a.model));
    let mut out: Vec<Stand> =
        own.map(|a| Stand { key: a.model, model: a.model, paint: a.paint, at: Vec3::new(a.at.x, 0.0, a.at.y), yaw: -FRAC_PI_2 }).collect();
    if end == End::Signed {
        out.push(Stand { key: TOWER, model: "kestrel_heli", paint: 0xf2efe6, at: PAD, yaw: -FRAC_PI_2 });
    }
    out
}

/// The broker's list.
pub fn rows(estate: &Estate, berth: bool) -> Vec<Row> {
    let full = (!berth).then_some("No free berth · move a boat first");
    let boats = BOATS.iter().map(|b| Row::new(b.model, b.name, b.price).note("In the water at once").refused(full));
    let planes = AIRCRAFT.iter().map(|a| {
        let has = estate.aircraft.contains(a.model).then_some("Yours · it stands at the airfield");
        Row::new(a.model, a.name, a.price).note("Stands at the airfield in the west").refused(has)
    });
    boats.chain(planes).collect()
}
