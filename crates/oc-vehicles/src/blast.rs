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

/// A blast this strong sets a car alight.
pub const LIGHTS: f32 = 0.45;
/// So many more cars may burn because of one that did, all links of the chain together.
pub const SPARKS: u8 = 2;
/// Seconds that a car burns which another car's blast has lit: time for people to get away.
pub const CHAIN_FUSE: f32 = 12.0;

/// What the `i`th nearest of `cars` new fires gets of the sparks that are left. All together get no more than there are, so a
/// chain ends by itself however close the cars stand.
pub fn share(sparks: u8, cars: usize, i: usize) -> u8 {
    let (sparks, cars) = (usize::from(sparks), cars.max(1));
    (sparks / cars + usize::from(i < sparks % cars)) as u8
}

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

/// The same for a person, who may stand right behind the wall, or have the blast right before it. The body itself is this thin.
pub fn covered(world: &World, from: Vec3, chest: Vec3) -> bool {
    let way = chest - from;
    let far = way.length();
    far > 0.2 && world.sweep(from, way / far, far, 0.05) < far - 0.1
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::collide::{Kind, Obb};

    #[test]
    fn a_wall_covers_whoever_is_close_behind_it() {
        // From z = 4.85 to 5.15.
        let wall = |height: f32| {
            let size = Vec3::new(8.0, height, 0.3);
            World::from_boxes(vec![Obb::new(Vec3::new(0.0, height / 2.0, 5.0), size, 0.0, 0.0, Kind::Solid)])
        };
        let (high, low) = (wall(3.0), wall(0.4));
        // The blast is half a metre up, the chest one metre.
        for (blast, person) in [(0.0, 5.5), (4.4, 5.6), (4.4, 9.0), (5.6, 4.5)] {
            let (from, chest) = (Vec3::new(0.0, 0.5, blast), Vec3::new(0.0, 1.0, person));
            assert!(covered(&high, from, chest), "{blast} to {person}");
            assert!(!covered(&low, from, chest), "over a kerb, {blast} to {person}");
        }
        // On the same side, with his back to the wall.
        assert!(!covered(&high, Vec3::new(0.0, 0.5, 2.0), Vec3::new(0.0, 1.0, 4.5)));
        assert!(!covered(&high, Vec3::new(0.0, 0.5, 4.5), Vec3::new(0.0, 0.5, 4.5)));
    }
}
