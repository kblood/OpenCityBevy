//! Footsteps: when a foot lands and on what.

use glam::Vec3;
use oc_city::export::City;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Road,
    Pavement,
    Grass,
}

/// The export's colour of grass; other flats of its kind are tree pits and parking lots.
const GRASS: u32 = 0x6f8a52;

/// What lies under a point. Anything above the kerb is a floor or a roof.
pub fn ground(city: &City, at: Vec3) -> Ground {
    if at.y > 0.6 {
        return Ground::Pavement;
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
