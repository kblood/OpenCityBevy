//! What an explosion does at a distance: a burning car's, and anybody else's through `wants::Blast`.

use glam::Vec3;
use oc_city::collide::World;

pub const REACH: f32 = 10.0;
/// Within this the full force.
const CORE: f32 = 1.5;
/// A person feels this much at the centre; people in another car half of it.
pub const HURTS: f32 = 160.0;
/// The player gets away a little easier.
pub const HURTS_PLAYER: f32 = 120.0;
/// Props break from this strength on.
pub const BREAKS: f32 = 0.3;

/// 1 at the centre, 0 at the edge of a blast of `size` (1 is a car).
pub fn strength(distance: f32, size: f32) -> f32 {
    let (reach, core) = (REACH * size, CORE * size);
    let k = (1.0 - (distance - core) / (reach - core)).clamp(0.0, 1.0);
    k * k
}

/// The speed a car of `mass` kilograms gets, and a person's push.
pub fn throw(from: Vec3, to: Vec3, strength: f32, mass: Option<f32>) -> Vec3 {
    let away = Vec3::new(to.x - from.x, 0.0, to.z - from.z).normalize_or_zero();
    match mass {
        Some(mass) => (away * 0.8 + Vec3::Y * 0.4) * 9000.0 * strength / mass,
        None => (away + Vec3::Y * 0.6) * (3.0 + 6.0 * strength),
    }
}

/// A wall between them takes nearly all of it. Both points should be about chest high.
pub fn sheltered(world: &World, from: Vec3, to: Vec3) -> bool {
    let way = to - from;
    let far = way.length();
    // The burning car's own neighbourhood does not count, such as the kerb it stands on.
    far > 1.6 && world.sweep(from, way / far, far, 0.05) < far - 0.6
}
