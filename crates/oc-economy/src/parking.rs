//! Which of the city's parking places hold a car at an hour. A pure plan: the same day and hour always give the same cars, and
//! during a day cars only come and go with the hour.

use crate::{between, chance, dealer};
use glam::Vec2;
use oc_city::fill;
use std::sync::LazyLock;

pub const SEED: u32 = 20_261_219;
/// Cars stand from this near.
pub const NEAR: f32 = 220.0;
pub const HYSTERESIS: f32 = 8.0;
pub const MOST: usize = 300;
/// The same for the low, the middle and the high quality, and the share of the places that may hold a car at all.
pub const LEVELS: [(usize, f32); 3] = [(180, 0.55), (MOST, 1.0), (420, 1.0)];
const MAX_RATE: f32 = 0.9;
/// Fewer forget it than the tables say: about one in six.
const UNLOCKED: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Kerb,
    Driveway,
    Lot,
    /// At the kerb before the gate of a piece of ground, see [`before_a_gate`]. Nobody parks there.
    Gate,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum District {
    Downtown,
    Midrise,
    Corridor,
    Suburb,
}

#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub at: Vec2,
    pub yaw: f32,
    pub kind: Kind,
    pub district: District,
}

/// Every parking place of the city: see `assets/economy/PROVENANCE.md`.
///
/// Which car stands in a place follows from its number, so the places before the gates keep theirs and stay empty, and those of
/// the town across the bay come last.
pub static SLOTS: LazyLock<Vec<Slot>> = LazyLock::new(|| {
    let mut slots = read(include_str!("../../../assets/economy/parking.txt"));
    let gates: Vec<_> = fill::lots().into_iter().filter(|l| l.drive > 0.0).collect();
    let shut = |at: Vec2| gates.iter().any(|g| before_a_gate(g, at)) || MOUTHS.iter().any(|m| m.distance(at) < GATE_FREE);
    for s in slots.iter_mut().filter(|s| s.kind == Kind::Kerb && shut(s.at)) {
        s.kind = Kind::Gate;
    }
    slots.extend(read(include_str!("../../../assets/economy/parking-larkhaven.txt")));
    slots
});

/// So far from the middle of a gate the kerb on its side of the street is kept free: half the gate, half of the longest car that
/// parks, and a little over two metres for one that turns.
const GATE_FREE: f32 = fill::GATE / 2.0 + 2.8 + 2.2;

/// Ways in from the street that belong to none of the pieces of ground, at the kerb: the lane to the yard in Ledger Heights.
pub const MOUTHS: [Vec2; 1] = [Vec2::new(298.7, 434.2)];

/// A car whose middle is there would stand in the way of those who drive through the gate of this piece of ground.
pub fn before_a_gate(lot: &fill::Lot, at: Vec2) -> bool {
    let [aside, out] = lot.before(at.into());
    // The pavement is 4 m wide and the parked cars stand beside it; what comes after 8 m is on the other side of the street.
    lot.drive > 0.0 && aside.abs() < GATE_FREE && (0.0..lot.drive + 8.0).contains(&out)
}

/// One place a line: x and z in centimetres, yaw in thousandths, kind, district. Lines that make no sense are left out.
pub fn read(text: &str) -> Vec<Slot> {
    let slot = |line: &str| {
        let n: Vec<i32> = line.split_whitespace().map_while(|w| w.parse().ok()).collect();
        let &[x, z, yaw, kind, district] = n.as_slice() else { return None };
        Some(Slot {
            at: Vec2::new(x as f32, z as f32) / 100.0,
            yaw: yaw as f32 / 1000.0,
            kind: *[Kind::Kerb, Kind::Driveway, Kind::Lot].get(kind as usize)?,
            district: *[District::Downtown, District::Midrise, District::Corridor, District::Suburb].get(district as usize)?,
        })
    };
    text.lines().filter_map(slot).collect()
}

const HOURS: [f32; 7] = [0.0, 6.0, 9.0, 13.0, 18.0, 22.0, 24.0];
const WORK: [f32; 7] = [0.45, 0.5, 1.0, 1.0, 0.85, 0.6, 0.45];
const HOME: [f32; 7] = [1.25, 1.2, 0.75, 0.7, 1.0, 1.2, 1.25];

fn curve(table: &[f32; 7], hour: f32) -> f32 {
    let hour = hour.rem_euclid(24.0);
    let i = HOURS.iter().rposition(|h| *h <= hour).unwrap_or(0).min(5);
    let t = (hour - HOURS[i]) / (HOURS[i + 1] - HOURS[i]);
    table[i] + (table[i + 1] - table[i]) * t
}

/// The share of such places taken at an hour.
pub fn rate(kind: Kind, district: District, hour: f32) -> f32 {
    let base = match (kind, district) {
        (Kind::Gate, _) => 0.0,
        (Kind::Driveway, _) => 0.62,
        (Kind::Lot, _) => 0.58,
        (_, District::Downtown) => 0.72,
        (_, District::Midrise) => 0.40,
        (_, District::Corridor) => 0.60,
        (_, District::Suburb) => 0.34,
    };
    let work = kind == Kind::Lot || kind == Kind::Kerb && matches!(district, District::Downtown | District::Corridor);
    (base * curve(if work { &WORK } else { &HOME }, hour)).min(MAX_RATE)
}

const PAINTS: [u32; 8] = [0x396c6b, 0xa1493d, 0x2d4664, 0xb08b45, 0xd2cec0, 0x405643, 0x514858, 0x353a40];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parked {
    pub model: &'static str,
    pub paint: u32,
    pub at: Vec2,
    pub yaw: f32,
    pub locked: bool,
    pub alarmed: bool,
}

/// This place is used when only `share` of them are: always the same ones, and with a larger share those and others.
pub fn used(index: usize, share: f32) -> bool {
    share >= 1.0 || chance(SEED, index as u32, 9) < share
}

/// The car in place `index`, if one stands there at this time.
pub fn plan(slot: &Slot, index: usize, day: u32, hour: f32) -> Option<Parked> {
    let (seed, n) = (SEED ^ day.wrapping_mul(0x9e37_79b9), index as u32);
    if chance(seed, n, 1) >= rate(slot.kind, slot.district, hour) {
        return None;
    }
    let downtown = slot.district == District::Downtown;
    let weights: [f32; 17] = if downtown {
        [36.0, 23.0, 18.0, 9.0, 7.0, 3.0, 4.0, 13.0, 3.0, 4.0, 3.0, 7.0, 3.0, 6.0, 4.0, 5.0, 1.0]
    } else {
        [43.0, 22.0, 19.0, 8.0, 1.0, 2.0, 5.0, 8.0, 10.0, 4.0, 5.0, 4.0, 7.0, 3.0, 1.0, 3.0, 2.0]
    };
    let models = [
        "mote_hatch",
        "vireo_coupe",
        "halden_suv",
        "linden_saloon",
        "skarv_gt",
        "basalt_roadster",
        "pip_commuter",
        "bobbin_city",
        "harrow_pickup",
        "marlow_cabrio",
        "brannock_muscle",
        "merrow_sedan",
        "tarn_offroad",
        "carter_van",
        "sirel_sport",
        "wisp_scooter",
        "drover_chopper",
    ];
    let mut left = chance(seed, n, 2) * weights.iter().sum::<f32>();
    let model = weights.iter().position(|w| {
        left -= w;
        left < 0.0
    });
    let (locked, alarmed) = match slot.district {
        District::Downtown => (0.55, 0.34),
        District::Midrise => (0.45, 0.2),
        District::Corridor => (0.5, 0.3),
        District::Suburb => (0.4, 0.16),
    };
    let model = models[model.unwrap_or(0)];
    // A bike has no doors to lock, and nobody hears it complain.
    let bike = dealer::BIKES.iter().any(|b| b.0 == model);
    // Nobody parks quite straight.
    let aside = Vec2::new(slot.yaw.cos(), -slot.yaw.sin()) * between(seed, n, 7, -0.12, 0.12);
    Some(Parked {
        model,
        paint: PAINTS[(chance(seed, n, 3) * 8.0) as usize],
        at: slot.at + aside,
        yaw: slot.yaw + between(seed, n, 6, -0.05, 0.05),
        locked: !bike && chance(seed, n, 4) < 1.0 - (1.0 - locked) * UNLOCKED,
        alarmed: !bike && chance(seed, n, 5) < alarmed,
    })
}
