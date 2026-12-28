//! The deepest place in the bay: a cleft in the shelf with a freighter on its floor and a grotto in its wall. And what leads people
//! there: doors that must be opened, bottles with a message in them, and the echo of the bed under a boat.

use crate::{
    deep::{Box3, Dive, FINDS, HOARDS, Spot, WRECKS, any},
    swim::Hull,
    water::{SEA, bottom, flat},
};
use glam::{IVec2, Vec2, Vec3};
use oc_city::outland;

// ---- the freighter and the grotto ---------------------------------------------------------------------------------------

/// Which of the [`WRECKS`] they are.
pub const FREIGHTER: usize = 6;
pub const GROTTO: usize = 7;

/// Two holds one behind the other, the engine room behind them, and a cabin on deck over that.
pub const FREIGHTER_BOXES: [Box3; 45] = [
    // The sides, the right one torn open at the fore hold.
    ([4.3, 0.0, -24.0], [4.6, 5.2, 18.0]),
    ([-4.6, 0.0, -24.0], [-4.3, 5.2, 9.0]),
    ([-4.6, 3.4, 9.0], [-4.3, 5.2, 14.0]),
    ([-4.6, 0.0, 14.0], [-4.3, 5.2, 18.0]),
    ([-4.3, -0.5, -24.0], [4.3, 0.3, 18.0]),
    ([-4.2, 0.0, -28.0], [4.2, 5.6, -24.0]),
    ([-3.6, 0.0, 18.0], [3.6, 5.8, 22.0]),
    ([-1.8, 0.0, 22.0], [1.8, 6.4, 26.0]),
    // The deck, the open hatch of the fore hold, and the closed one behind.
    ([-4.3, 4.9, -24.0], [4.3, 5.2, 7.0]),
    ([-4.3, 4.9, 14.0], [4.3, 5.2, 18.0]),
    ([2.0, 4.9, 7.0], [4.3, 5.2, 14.0]),
    ([-4.3, 4.9, 7.0], [-2.0, 5.2, 14.0]),
    ([-2.1, 5.2, -8.0], [2.1, 5.7, 2.0]),
    // Between the holds, with a doorway in the middle.
    ([0.6, 0.3, 3.9], [4.3, 4.9, 4.1]),
    ([-4.3, 0.3, 3.9], [-0.6, 4.9, 4.1]),
    ([-0.6, 2.6, 3.9], [0.6, 4.9, 4.1]),
    // Before the engine, with a doorway on the left.
    ([2.8, 0.3, -10.6], [4.3, 4.9, -10.4]),
    ([-4.3, 0.3, -10.6], [1.6, 4.9, -10.4]),
    ([1.6, 2.6, -10.6], [2.8, 4.9, -10.4]),
    // The engine and its boiler.
    ([-1.2, 0.3, -20.5], [1.2, 2.3, -14.0]),
    ([-3.9, 0.3, -23.5], [-1.8, 2.6, -20.5]),
    // The cabin on deck: sides, back, front with a doorway, roof.
    ([3.4, 5.2, -23.0], [3.7, 7.9, -12.0]),
    ([-3.7, 5.2, -23.0], [-3.4, 7.9, -12.0]),
    ([-3.4, 5.2, -23.0], [3.4, 7.9, -22.7]),
    ([0.6, 5.2, -12.2], [3.4, 7.9, -12.0]),
    ([-3.4, 5.2, -12.2], [-0.6, 7.9, -12.0]),
    ([-0.6, 7.5, -12.2], [0.6, 7.9, -12.0]),
    ([-3.7, 7.9, -23.0], [3.7, 8.2, -12.0]),
    // Its bunk, its table and its locker.
    ([-3.4, 5.2, -22.5], [-2.2, 5.9, -20.0]),
    ([1.7, 5.2, -20.0], [3.1, 6.0, -17.6]),
    ([-3.4, 5.2, -15.4], [-2.7, 7.1, -14.0]),
    // Bridge, funnel, masts, winches.
    ([-2.6, 8.2, -19.0], [2.6, 10.4, -13.0]),
    ([-0.8, 8.2, -22.6], [0.8, 11.4, -20.8]),
    ([-0.2, 5.2, 4.6], [0.2, 12.4, 5.0]),
    ([-0.15, 5.8, 20.0], [0.15, 10.2, 20.3]),
    ([1.2, 5.2, 3.9], [2.6, 6.1, 5.7]),
    ([-2.6, 5.2, 3.9], [-1.2, 6.1, 5.7]),
    // What is left of the cargo.
    ([2.6, 0.3, -3.0], [4.2, 2.2, 1.0]),
    ([2.9, 2.2, -2.6], [4.2, 3.3, -1.0]),
    ([-4.2, 0.3, -9.5], [-2.4, 1.6, -6.5]),
    ([-4.2, 0.3, 0.6], [-2.9, 1.5, 3.2]),
    ([2.4, 0.3, 14.5], [4.2, 1.9, 17.5]),
    ([-4.1, 0.3, 15.2], [-2.6, 1.4, 17.6]),
    ([0.4, 0.3, 16.2], [1.8, 1.3, 17.7]),
    // The rudder.
    ([-0.15, 0.0, -29.4], [0.15, 3.6, -28.0]),
];

/// A passage that turns round at its end into a chamber.
pub const GROTTO_BOXES: [Box3; 8] = [
    ([3.4, -0.5, -8.0], [5.0, 5.2, 8.0]),
    ([-5.0, -0.5, -8.0], [-3.6, 5.2, 8.0]),
    ([-3.6, -0.5, -8.0], [3.4, 5.2, -6.4]),
    ([-5.0, 3.4, -8.0], [5.0, 5.4, 8.0]),
    ([0.6, -0.5, -3.6], [1.6, 3.4, 8.0]),
    ([-3.6, -0.5, 6.4], [0.6, 3.4, 8.0]),
    // What the statue stands on, and a stone in the chamber.
    ([-2.1, -0.3, 4.0], [-1.1, 0.8, 5.0]),
    ([-3.6, -0.3, -0.6], [-2.7, 1.1, 0.8]),
];

// ---- doors --------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Door {
    /// As the prompt names it.
    pub name: &'static str,
    pub wreck: usize,
    /// In the wreck's frame. It hangs on its side of greatest x and opens towards -z.
    pub leaf: Box3,
    /// Which of the [`FINDS`] opens it; the others are only stuck.
    pub key: Option<usize>,
}
/// Saves know them by their number.
pub const DOORS: [Door; 3] = [
    Door { name: "CABIN DOOR", wreck: FREIGHTER, leaf: ([-0.6, 5.2, -12.15], [0.6, 7.5, -12.05]), key: None },
    Door { name: "HATCH DOOR", wreck: FREIGHTER, leaf: ([-0.6, 0.3, 3.95], [0.6, 2.6, 4.05]), key: None },
    Door { name: "ENGINE ROOM", wreck: FREIGHTER, leaf: ([1.6, 0.3, -10.55], [2.8, 2.6, -10.45]), key: Some(KEY) },
];
/// The key among the [`FINDS`].
pub const KEY: usize = 14;
/// Seconds until a door is open that has not moved for years, and how far open one gets past it.
pub const SWINGS: f32 = 2.6;
const PASSES: f32 = 0.6;

impl Door {
    pub fn middle(&self) -> Vec3 {
        let (low, high) = (Vec3::from(self.leaf.0), Vec3::from(self.leaf.1));
        WRECKS[self.wreck].place((low + high) / 2.0)
    }
    fn hull(&self) -> Hull {
        WRECKS[self.wreck].solid(&self.leaf)
    }
}
/// The doors one cannot get past, given how far open each is, from 0 to 1.
pub fn shut(open: &[f32; DOORS.len()], p: Vec2) -> impl Iterator<Item = Hull> {
    let near = move |d: &Door| WRECKS[d.wreck].at.distance(p) < WRECKS[d.wreck].what.room() + 3.0;
    DOORS.iter().zip(*open).filter(move |(d, open)| *open < PASSES && near(d)).map(|(d, _)| d.hull())
}
/// The one that a diver whose feet are at `at` has their hands on.
pub fn door_at(at: Vec3) -> Option<usize> {
    let chest = at + Vec3::Y * 1.0;
    DOORS.iter().position(|d| {
        let gap = d.middle() - chest;
        flat(gap).length() < 2.0 && gap.y.abs() < 1.6
    })
}
impl Dive {
    pub fn opened(&self, door: usize) -> bool {
        self.open & 1 << door != 0
    }
    pub fn opens(&mut self, door: usize) {
        self.open |= 1 << door;
    }
    /// Whether they can open it at all.
    pub fn unlocks(&self, door: usize, day: u32) -> bool {
        DOORS[door].key.is_none_or(|k| !self.lies(k, day))
    }
}

// ---- bottles ------------------------------------------------------------------------------------------------------------

/// Where a bottle drifts ashore: at the beach, by the harbour, at the lake's jetty and round the islands.
pub fn landing(k: usize) -> Vec2 {
    let shore = |isle: &outland::Isle, way: Vec2| isle.at_ring(isle.at + way * 100.0, 1.0) + way * 1.5;
    match k % LANDINGS {
        0 => Vec2::new(656.0, -262.0),
        1 => Vec2::new(656.0, -415.0),
        2 => Vec2::new(656.0, -545.0),
        3 => Vec2::new(655.5, -205.0),
        4 => shore(&outland::LIGHTHOUSE, Vec2::NEG_X),
        5 => shore(&outland::MANOR, Vec2::NEG_Y),
        _ => shore(&outland::BARE, Vec2::Y),
    }
}
pub const LANDINGS: usize = 7;

/// What stands on the paper in the bottle, for each of the hoards.
pub const MESSAGES: [&str; HOARDS.end - HOARDS.start] = [
    "\"I COULD NOT CARRY IT ALL. THE CROSS IS WHERE THE REST LIES.\"",
    "\"THEY SEARCHED THE BOAT TWICE. THEY NEVER LOOKED UNDER IT.\"",
    "\"IF I AM NOT BACK BY SPRING, IT IS YOURS. BRING FINS.\"",
    "\"THE KEEPER SAW NOTHING. I PAID HIM WELL FOR IT.\"",
    "\"DEAR ANNA, I SANK YOUR MOTHER'S SILVER. HERE IS WHERE.\"",
    "\"NORTH OF HERE, DEEP, AND WORTH EVERY BREATH.\"",
];

impl Dive {
    /// Where today's bottle floats. There is none while the last one's cross is still on the map.
    pub fn bottle(&self, day: u32) -> Option<Vec2> {
        let free = self.chart.is_none() && self.bottled.is_none_or(|last| last != day);
        free.then(|| landing((any(IVec2::new(day as i32, 7), 95) * LANDINGS as f32) as usize))
    }
    /// The number of the message in it.
    pub fn uncorks(&mut self, day: u32) -> usize {
        let k = self.charts as usize % HOARDS.len();
        self.charts = self.charts.wrapping_add(1);
        (self.chart, self.bottled) = (Some((HOARDS.start + k) as u8), Some(day));
        k
    }
}

// ---- the echo sounder ---------------------------------------------------------------------------------------------------

/// So far it hears something that is no sand, and so near one knows what it is.
pub const HEARS: f32 = 90.0;
pub const KNOWS: f32 = 15.0;

/// What a boat's sounder shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Echo {
    /// Metres of water under it.
    pub deep: f32,
    /// The nearest thing on the bed: how far, and the way to it over the ground.
    pub far: Option<(f32, Vec2)>,
    /// The wreck under the keel.
    pub over: Option<usize>,
}

pub fn echo(dive: &Dive, at: Vec2, day: u32) -> Echo {
    let wrecks = WRECKS.iter().map(|w| w.at);
    let things = FINDS.iter().enumerate().filter_map(|(k, f)| match f.spot {
        Spot::Bed(x, z) if dive.lies(k, day) => Some(Vec2::new(x, z)),
        _ => None,
    });
    let near = wrecks.chain(things).map(|p| p - at).min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
    Echo {
        deep: (SEA - bottom(at)).max(0.0),
        far: near.map(|d| (d.length(), d.normalize_or_zero())).filter(|d| d.0 < HEARS),
        over: WRECKS.iter().position(|w| w.at.distance(at) < KNOWS),
    }
}
/// Seconds from one ping to the next.
pub fn pause(far: Option<f32>) -> f32 {
    far.map_or(3.2, |d| 0.35 + 2.0 * d / HEARS)
}
