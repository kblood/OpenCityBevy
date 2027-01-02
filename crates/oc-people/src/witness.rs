//! The witness rule: who can see a deed, and from how far.
//!
//! Seen needs four things together: the deed is within reach (less at night), it happens
//! inside the witness's view (a 120° cone, all round within [`ALL_ROUND`] metres), there is a
//! clear line past walls and cars (a car's bonnet does not block; a van does), and the deed
//! lasts long enough to be followed. Heard is looser: shots, glass and alarms are heard
//! around corners, but a heard witness only knows what it was and roughly where.

use crate::{lights::Car, mind::sees};
use glam::Vec2;
use oc_city::collide::World;

/// Half the view: 60° either side of where they face (cos 60° = 0.5).
pub const CONE: f32 = 0.5;
/// Nobody turns round to see what is behind them, but anything this close is seen.
pub const ALL_ROUND: f32 = 3.0;
/// A standing witness's eye and the chest of the one they watch, in metres.
const EYE: f32 = 1.55;
const CHEST: f32 = 1.15;
/// A sight line over a car passes the bonnet but not the roof: blocked below this share of its height.
const BONNET: f32 = 0.7;
/// Sample spacing of the line past the cars, in metres.
const STEP: f32 = 0.25;

/// How dark it is, 0 by day to 1 by night. Dusk starts at 18:30, dawn ends at 05:30.
pub fn dark(hour: f32) -> f32 {
    (((hour - 12.0).abs() - 6.5) / 2.0).clamp(0.0, 1.0)
}

/// The reach of a deed at night: 60% of its daytime reach.
pub fn reach(day: f32, dark: f32) -> f32 {
    day * (1.0 - 0.4 * dark)
}

/// Within the view: facing within the cone, or so close that it does not matter which way they face.
pub fn in_view(facing: Vec2, at: Vec2, event: Vec2) -> bool {
    let d = event - at;
    let l = d.length();
    l <= ALL_ROUND || facing.normalize_or_zero().dot(d / l) >= CONE
}

/// A clear line from `a` to `b` past the walls and the cars. A car lets the line pass over its
/// bonnet; the roof blocks it, so a van blocks and a standing witness sees over a car.
pub fn line(solids: &World, cars: &[Car], a: Vec2, a_y: f32, b: Vec2, b_y: f32) -> bool {
    if !sees(solids, a, a_y, b, b_y) {
        return false;
    }
    let d = b - a;
    let length = d.length();
    let n = (length / STEP).ceil().max(1.0) as usize;
    for car in cars {
        // Cars well off the line cannot be in the way.
        if car.at.distance(a) > length + 8.0 && car.at.distance(b) > 8.0 {
            continue;
        }
        let (mut height, mut inside) = (0.0f32, 0u32);
        for i in 0..=n {
            let t = i as f32 / n as f32;
            if car.gap(a + d * t) < 0.0 {
                height += EYE + (CHEST - EYE) * t;
                inside += 1;
            }
        }
        if inside > 0 && (height / inside as f32) < BONNET * car.roof {
            return false;
        }
    }
    true
}

/// A deed lasting `span` seconds is followed by anybody who needs `need` seconds to take it in.
pub fn long_enough(span: f32, need: f32) -> bool {
    span >= need
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn night_is_darker_than_noon() {
        assert_eq!(dark(12.0), 0.0);
        assert_eq!(dark(10.0), 0.0);
        assert_eq!(dark(0.0), 1.0);
        assert!(dark(19.0) > 0.0 && dark(19.0) < 1.0);
        assert!(reach(30.0, dark(1.0)) < reach(30.0, dark(12.0)));
    }

    #[test]
    fn cone_is_a_hundred_and_twenty_degrees_all_round_within_three_metres() {
        let at = Vec2::ZERO;
        let front = Vec2::Y;
        assert!(in_view(front, at, Vec2::new(0.0, 10.0)));
        assert!(!in_view(front, at, Vec2::new(0.0, -10.0)), "the back at 10 m is not seen");
        assert!(in_view(front, at, Vec2::new(0.0, -2.0)), "the back at 2 m is seen");
        assert!(!in_view(front, at, Vec2::new(8.0, 0.0)), "a side at 8 m is outside the cone");
    }

    #[test]
    fn van_blocks_and_bonnet_does_not() {
        let solids = World::default();
        let a = Vec2::new(-10.0, 0.0);
        let b = Vec2::new(10.0, 0.0);
        let car = |roof| Car { id: 1, at: Vec2::ZERO, way: Vec2::Y, velocity: Vec2::ZERO, half: Vec2::new(0.9, 2.2), roof };
        assert!(line(&solids, &[car(1.48)], a, 0.0, b, 0.0), "a car's bonnet does not block");
        assert!(!line(&solids, &[car(2.95)], a, 0.0, b, 0.0), "a van blocks");
    }
}
