//! Footsteps: when a foot lands and on what.

use crate::ambience::{POND, SHORE, water_level};
use glam::{Vec3, Vec3Swizzles};
use oc_city::{export::City, outland};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Road,
    Pavement,
    Grass,
    /// Jetties and decks.
    Wood,
    /// Up to the chest at most; deeper, one swims.
    Water,
}

/// The export's colour of grass; other flats of its kind are tree pits and parking lots.
const GRASS: u32 = 0x6f8a52;

/// Feet this far under the water mean swimming.
pub const SWIMS: f32 = 1.0;

/// How deep the feet are in the water; below 0 above it or on land.
pub fn depth(at: Vec3) -> f32 {
    water_level(at.xz()).map_or(-1.0, |level| level - at.y)
}

/// The ground outside the city's own: the beach slopes down one in twenty from the quay, the mole is stone, the rest are planks.
fn shore(at: Vec3) -> Option<Ground> {
    let level = water_level(at.xz())?;
    let sand = (at.x - SHORE) * -0.05;
    let p = at.xz();
    let wild = if outland::marsh(p) { outland::lay(p) } else { outland::isle(p) };
    Some(if depth(at) > 0.05 {
        Ground::Water
    } else if (at.y - wild).abs() < 0.2 {
        if outland::nearest_on(&outland::ROAD, p).distance(p) < outland::ROAD_HALF { Ground::Pavement } else { Ground::Grass }
    } else if (at.z + 150.0).abs() < 4.0 && at.y > 0.3 {
        Ground::Pavement
    } else if level == POND || at.z < -153.0 && (at.y - sand).abs() < 0.2 {
        Ground::Grass
    } else {
        Ground::Wood
    })
}

/// What lies under a point. Anything above the kerb is a floor or a roof.
pub fn ground(city: &City, at: Vec3) -> Ground {
    if at.y > 0.6 {
        return Ground::Pavement;
    }
    if let Some(ground) = shore(at) {
        return ground;
    }
    let inside = |x0: f32, z0: f32, x1: f32, z1: f32| at.x >= x0 && at.x <= x1 && at.z >= z0 && at.z <= z1;
    let mut found = Ground::Grass;
    for tile in city.tiles.iter().filter(|t| inside(t.bounds.min_x, t.bounds.min_z, t.bounds.max_x, t.bounds.max_z)) {
        for f in tile.flats.iter().filter(|f| f.kind != 0) {
            if inside(f.x - f.width / 2.0, f.z - f.depth / 2.0, f.x + f.width / 2.0, f.z + f.depth / 2.0) {
                return if f.colour == GRASS { Ground::Grass } else { Ground::Road };
            }
        }
        if tile.slabs.iter().any(|s| inside(s.x0, s.z0, s.x1, s.z1)) {
            found = Ground::Pavement;
        } else if found == Ground::Grass && tile.roads.iter().any(|r| inside(r.x0, r.z0, r.x1, r.z1)) {
            found = Ground::Road;
        }
    }
    found
}

/// Whether feet stand on the bonnet or the roof of a car that stands or drives here. Nobody tells sound how long a car is, so this is
/// the size of an ordinary one.
pub fn on_car(at: Vec3, car: Vec3, yaw: f32) -> bool {
    let (sin, cos) = yaw.sin_cos();
    let way = at - car;
    (0.5..2.3).contains(&way.y) && (way.x * sin + way.z * cos).abs() < 2.4 && (way.x * cos - way.z * sin).abs() < 1.0
}

/// How strongly the player hears a step of their own: a walk is lifted a little, a run is loud enough.
pub fn own(strength: f32) -> f32 {
    0.35 + 0.53 * strength
}

/// One person's walk.
#[derive(Clone, Copy, Debug, Default)]
pub struct Walker {
    travelled: f32,
    /// The fastest fall since the feet left the ground.
    fall: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Foot {
    /// With its strength, 0 to 1.
    Step(f32),
    Land(f32),
}

impl Walker {
    /// `velocity` includes the fall.
    pub fn step(&mut self, velocity: Vec3, dt: f32) -> Option<Foot> {
        if velocity.y < -1.5 || velocity.y > 1.5 {
            self.fall = self.fall.min(velocity.y);
            return None;
        }
        let fall = std::mem::take(&mut self.fall);
        if fall < -3.0 {
            self.travelled = 0.0;
            return Some(Foot::Land((-fall / 10.0).min(1.0)));
        }
        let speed = velocity.length();
        if speed < 0.3 {
            // The first step of a walk comes early.
            self.travelled = 0.4;
            return None;
        }
        self.travelled += speed * dt;
        let stride = (0.72 + (speed - 2.2).max(0.0) * 0.18).min(1.5);
        (self.travelled >= stride).then(|| {
            self.travelled = 0.0;
            Foot::Step((0.25 + speed * 0.09).min(0.9))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bay_has_a_beach_jetties_and_water() {
        let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        let ground = |x, y, z| ground(&city, Vec3::new(x, y, z));
        assert_eq!(ground(632.0, -1.0, -400.0), Ground::Grass);
        assert_eq!(ground(655.0, -2.6, -400.0), Ground::Water);
        assert_eq!(ground(640.0, -1.5, 60.0), Ground::Wood);
        assert_eq!(ground(630.0, 0.6, -150.0), Ground::Pavement);
        assert!(depth(Vec3::new(700.0, -3.46, 0.0)) > SWIMS && depth(Vec3::ZERO) < 0.0);
    }

    #[test]
    fn a_runner_steps_faster_and_harder_and_a_fall_lands() {
        let walk = |speed: f32| {
            let mut w = Walker::default();
            (0..600).filter_map(|_| w.step(Vec3::X * speed, 1.0 / 60.0)).collect::<Vec<_>>()
        };
        let (slow, fast) = (walk(1.4), walk(5.0));
        assert!((17..=21).contains(&slow.len()) && (38..=46).contains(&fast.len()), "{} {}", slow.len(), fast.len());
        let (Foot::Step(a), Foot::Step(b)) = (slow[3], fast[3]) else { panic!() };
        assert!(b > a);
        let mut w = Walker::default();
        assert_eq!(w.step(Vec3::Y * -5.0, 0.1), None);
        assert_eq!(w.step(Vec3::ZERO, 0.1), Some(Foot::Land(0.5)));
        assert_eq!(w.step(Vec3::ZERO, 0.1), None);
    }
}
