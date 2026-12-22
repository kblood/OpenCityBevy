//! Where things are. The bed itself is asked from the city; these are its landmarks.

use crate::kinds::Waters;
use glam::{Vec2, Vec3};

/// Still water in the bay and in the lake.
pub const SEA: f32 = -2.0;
pub const POND: f32 = -0.25;
pub const QUAY: f32 = 612.0;
/// The outer face of the headlands, and the harbour's mouth. North is -z on the map, so the two last have each other's name.
pub const EDGE: f32 = 659.0;
const NORTH: f32 = 612.0;
const SOUTH: f32 = -659.0;
/// The mole: harbour south of it, beach north of it.
pub const MOLE: f32 = -150.0;
pub const LAKE: Vec2 = Vec2::new(-190.0, 600.0);
pub const LAKE_RADII: Vec2 = Vec2::new(126.0, 31.0);
/// Boats turn round here.
pub const FAR: Vec2 = Vec2::new(1250.0, 1000.0);

/// The reef's middle, on the open shelf off the north pontoon, clear of the rounds of the boats and of the wrecks.
pub const REEF: Vec2 = Vec2::new(790.0, 150.0);
pub const REEF_ROUND: f32 = 44.0;
/// The bay's big shark keeps out of here; the reef has sharks of its own, and they have manners.
pub const REEF_QUIET: f32 = 62.0;
/// Whether somebody there is among the reef's own.
pub fn on_reef(p: Vec2) -> bool {
    p.distance(REEF) < REEF_QUIET
}
/// A boat's next point on its way somewhere: not over the divers' heads.
pub fn round_reef(from: Vec2, to: Vec2) -> Vec2 {
    const CLEAR: f32 = 58.0;
    let way = to - from;
    let along = ((REEF - from).dot(way) / way.length_squared().max(1e-4)).min(1.0);
    let off = from + way * along - REEF;
    if along <= 0.0 || off.length() > CLEAR { to } else { REEF + off.normalize_or(Vec2::NEG_X) * (CLEAR + 12.0) }
}
/// The yellow buoy over it.
pub const BUOY: Vec2 = Vec2::new(772.0, 150.0);

/// The manatees' corner: calm water behind the mole.
pub const MANATEES: Vec2 = Vec2::new(633.0, -114.0);
pub const MANATEES_ROUND: f32 = 15.0;
/// Their board on the quay: its foot, and the way it faces.
pub const BOARD: Vec3 = Vec3::new(610.4, 0.0, -112.0);
pub const BOARD_YAW: f32 = -std::f32::consts::FRAC_PI_2;

/// The whales go round and round here, far outside everything that stands in the bay.
pub const WHALES: Vec2 = Vec2::new(1112.0, -60.0);
pub const WHALES_RADII: Vec2 = Vec2::new(62.0, 300.0);

/// The biologist on the north pontoon, by the diving tank.
pub const FALK: Vec3 = Vec3::new(644.5, -1.45, 55.9);
pub const FALK_YAW: f32 = std::f32::consts::PI;
/// The whale boat lies at the middle pontoon with its bow to the sea, across from the seaplane. The ferry stops at the two others.
pub const BERTH: Vec2 = Vec2::new(641.5, 231.5);
pub const BERTH_YAW: f32 = std::f32::consts::FRAC_PI_2;
/// Its skipper, on the pontoon beside it.
pub const HALM: Vec3 = Vec3::new(638.9, -1.45, 234.3);
/// Where it turns in again.
pub const APPROACH: Vec2 = Vec2::new(674.0, 229.0);

pub fn in_bay(p: Vec2) -> bool {
    p.x > QUAY && (p.x > EDGE || (SOUTH..NORTH).contains(&p.y))
}
/// 0 in the middle of the lake, 1 at its rim.
pub fn lake_ring(p: Vec2) -> f32 {
    ((p - LAKE) / LAKE_RADII).length()
}
/// Which water a place is in.
pub fn waters(p: Vec2) -> Option<Waters> {
    if in_bay(p) {
        Some(if p.x < EDGE + 14.0 && (MOLE..NORTH).contains(&p.y) { Waters::Harbour } else { Waters::Bay })
    } else {
        (lake_ring(p) < 1.0).then_some(Waters::Lake)
    }
}
/// Still water's height there; far below on land.
pub fn level(p: Vec2) -> f32 {
    match waters(p) {
        Some(Waters::Lake) => POND,
        Some(_) => SEA,
        None => -100.0,
    }
}
/// Close enough to the water for anything here to matter.
pub fn by_the_water(eye: Vec3) -> bool {
    let p = Vec2::new(eye.x, eye.z);
    eye.y < 160.0 && (p.x > QUAY - 45.0 && p.y.abs() < FAR.y + 200.0 || ((p - LAKE).abs() - LAKE_RADII).max_element() < 45.0)
}
/// The part of the beach where crabs live, down to where it drops off knee-deep under the water.
pub fn on_beach(p: Vec2) -> bool {
    (QUAY + 4.0..664.0).contains(&p.x) && (SOUTH + 8.0..MOLE - 8.0).contains(&p.y)
}
