//! What stands in the way, in the form the city's collision has.

use crate::{
    farm::Farm,
    places::{self, GATES},
};
use glam::Vec3;
use oc_city::collide::{Kind, Obb};

/// Buildings, fences, trees and troughs: they never change.
pub fn solids() -> Vec<Obb> {
    let kind = |pitch: f32| if pitch == 0.0 { Kind::Solid } else { Kind::Floor };
    places::solid().map(|b| Obb::new(b.at, b.size, b.yaw, b.pitch, kind(b.pitch))).collect()
}

/// The gates that are at rest, with their numbers. One that swings pushes nobody.
pub fn gates(farm: &Farm) -> impl Iterator<Item = (usize, Obb)> {
    let rests = |i: &usize| farm.gates[*i].1 == 0.0 || farm.gates[*i].1 == 1.0;
    (0..GATES.len()).filter(rests).map(|i| {
        let (at, half, way) = farm.wing(i);
        let size = Vec3::new(0.12, places::GATE_HIGH, half * 2.0);
        (i, Obb::new(Vec3::new(at.x, places::GATE_HIGH / 2.0, at.y), size, way.x.atan2(way.y), 0.0, Kind::Solid))
    })
}
