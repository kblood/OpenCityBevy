//! What is under an aircraft: roofs, streets, the beach, water, and the wind above it all.

use glam::{Vec2, Vec3};
use oc_city::{
    collide::{LAKE, QUAY, World},
    outland,
};

/// Still water in the bay and in the lake.
pub const SEA: f32 = -2.0;
pub const POND: f32 = -0.25;
/// The mole parts the harbour (north, +z) from the beach (south).
const MOLE: f32 = -150.0;
/// East of this it is open sea along the whole map.
const HEADLAND: f32 = 659.0;

/// Flying gets hard beyond this, and impossible a little further out: least and greatest corner.
pub const SOFT: (Vec2, Vec2) = (Vec2::new(-1500.0, -1300.0), Vec2::new(1450.0, 1300.0));
/// How far past [`SOFT`] the push back grows, and where it ends in a wall.
pub const RIM: f32 = 250.0;
/// The air gets thin above this.
pub const CEILING: f32 = 320.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floor {
    pub height: f32,
    pub water: bool,
}

/// The height of still water at a place, if it is water.
pub fn water(p: Vec2) -> Option<f32> {
    if outland::marsh(p) {
        (outland::lay(p) < SEA).then_some(SEA)
    } else if outland::isle(p) > SEA {
        None
    } else if p.x > HEADLAND || p.x > QUAY + 1.0 && (-HEADLAND..612.0).contains(&p.y) {
        Some(SEA)
    } else if ((p - LAKE.0) / LAKE.1).length_squared() < 1.0 {
        Some(POND)
    } else {
        None
    }
}

/// The sand south of the mole, which falls slowly into the sea.
fn beach(p: Vec2) -> f32 {
    if p.y < MOLE && p.y > -HEADLAND { -0.05 * (p.x - QUAY - 1.0) } else { f32::MIN }
}

/// The world an aircraft moves in.
#[derive(Clone, Copy)]
pub struct Land<'a> {
    pub solids: &'a World,
    /// Metres a second, over the ground.
    pub wind: Vec2,
}

impl Land<'_> {
    /// The highest floor at or below `reach`.
    pub fn floor(&self, p: Vec2, reach: f32) -> Floor {
        let ground = self.solids.ground(p, reach, 0.0);
        // Bare solids know no floor under the street, so 0 may be water; with a shore they know the bed.
        match water(p) {
            Some(level) if ground <= 0.0 => {
                let sand = if ground < 0.0 { ground } else { beach(p) };
                Floor { height: sand.max(level), water: sand <= level }
            }
            _ => Floor { height: ground, water: false },
        }
    }

    /// The top of the highest thing within `margin` of a place, however high.
    pub fn top(&self, p: Vec2, margin: f32) -> f32 {
        self.solids.ground(p, 1.0e4, margin).max(self.floor(p, 1.0e4).height)
    }

    /// The highest thing on the way between two places, trees too.
    pub fn highest(&self, from: Vec2, to: Vec2, margin: f32) -> f32 {
        let steps = (from.distance(to) / 6.0).ceil().clamp(1.0, 60.0) as usize;
        let on_the_way = (0..=steps).map(|i| from.lerp(to, i as f32 / steps as f32));
        on_the_way.map(|p| self.top(p, margin).max(self.solids.treetop(p, margin))).fold(f32::MIN, f32::max)
    }

    /// How fast the wind at the edge of the map turns an aircraft round, radians a second.
    pub fn turn_back(&self, at: Vec3, going: Vec2) -> f32 {
        let p = Vec2::new(at.x, at.z);
        let over = ((p - p.clamp(SOFT.0, SOFT.1)).abs().max_element() / RIM).min(1.0);
        if over <= 0.0 || going.length() < 8.0 {
            return 0.0;
        }
        crate::turn_between(going.x.atan2(going.y), (-p.x).atan2(-p.y)).clamp(-1.0, 1.0) * 0.5 * over
    }

    /// The push that keeps aircraft over the map, m/s². What is fast is turned instead, or a plane would lose its lift.
    pub fn push_back(&self, at: Vec3, speed: f32) -> Vec3 {
        let slow = (1.0 - speed / 20.0).clamp(0.0, 1.0);
        let over = |v: f32, low: f32, high: f32| {
            let out = (v - v.clamp(low, high)) / RIM;
            -out.clamp(-1.5, 1.5) * 9.0 * slow
        };
        let (low, high) = SOFT;
        Vec3::new(over(at.x, low.x, high.x), -((at.y - CEILING) / 40.0).clamp(0.0, 3.0) * 4.0, over(at.z, low.y, high.y))
    }
}
