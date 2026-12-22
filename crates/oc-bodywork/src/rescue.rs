//! Who sets a car upright that lies on its side or roof, how long that takes, and what happens when nobody does.

use crate::chance;
use glam::Vec2;

/// So many kilograms one person can help to tip.
const EACH: f32 = 2700.0;
/// Seconds that people shake their heads before they climb out, and before they start to push.
pub const SHOCK: f64 = 3.0;
pub const GATHER: f64 = 10.0;
/// More people than this only get in each other's way.
pub const CREW: usize = 3;
/// Helpers come from this far when the player pushes, and when a driver looks for some.
pub const NEAR_PLAYER: f32 = 14.0;
pub const NEAR_DRIVER: f32 = 25.0;

/// Radians a second that `people` turn a car of `mass` kilograms; `None` when they cannot move it.
pub fn rate(people: usize, mass: f32) -> Option<f32> {
    let share = people as f32 * EACH / mass.max(1.0);
    (people > 0 && share >= 1.0).then(|| (0.16 * share.sqrt()).min(0.5))
}

/// Where helper number `i` stands: on the side of the roof, from the middle of the car, x to its left and y along it. `side` is 1
/// when the roof points to the left.
pub fn place(i: usize, side: f32, half: Vec2) -> Vec2 {
    let along = [0.0, 0.55, -0.55][i % 3];
    Vec2::new(side * (half.x + 0.42), along * half.y)
}

/// The next point on the way to that place for somebody who stands at `at`: round the end of the car, never through it.
pub fn way(at: Vec2, i: usize, side: f32, half: Vec2) -> Vec2 {
    if at.x * side > half.x + 0.05 {
        return place(i, side, half);
    }
    let end = if at.y < 0.0 { -1.0 } else { 1.0 } * (half.y + 0.7);
    if at.y.abs() < half.y + 0.4 {
        // Beside the car on the wrong side, or before it.
        Vec2::new(at.x.signum() * at.x.abs().max(half.x + 0.4), end)
    } else {
        Vec2::new(side * (half.x + 0.7), end)
    }
}

/// Seconds until petrol from a car on its roof catches fire, for one that was hit at `speed`, m/s; `None` when it does not leak.
pub fn burns(seed: u64, speed: f32) -> Option<f32> {
    let risk = ((speed - 11.0) * 0.04).clamp(0.0, 0.5);
    (chance(seed, 90) < risk).then(|| 9.0 + 9.0 * chance(seed, 91))
}
/// The player is told so many seconds before.
pub const WARNS: f64 = 6.0;

/// Whether a car that nobody helped may stand on its wheels again without anybody noticing: `lay` seconds on the ground, `far`
/// metres from the player, who looks that way or not. Cars are drawn as far as the fog lets one see, so no distance is enough by
/// itself.
pub fn forgotten(lay: f64, far: f32, seen: bool) -> bool {
    !seen && (far > 120.0 && lay > 10.0 || far > 40.0 && lay > 40.0)
}

/// What they say when it is done.
pub fn thanks(seed: u64) -> &'static str {
    const LINES: [&str; 5] = [
        "There. Back on its feet.",
        "Mind your fingers. And... down it goes.",
        "I hope you are insured.",
        "My back will remember this.",
        "All right, all right. Drive on, people are waiting.",
    ];
    LINES[(chance(seed, 95) * LINES.len() as f32) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_can_push_a_car_and_a_lorry_needs_all_hands() {
        let (alone, three) = (rate(1, 1200.0).unwrap(), rate(3, 1200.0).unwrap());
        assert!(three > alone * 1.5 && three <= 0.5);
        // From the side it is about one radian up to the point where the car falls by itself.
        assert!((2.0..7.0).contains(&(1.0 / alone)), "{alone}");
        assert!(rate(0, 100.0).is_none() && rate(1, 6000.0).is_none() && rate(CREW, 6000.0).is_some() && rate(CREW, 12_000.0).is_none());
    }

    #[test]
    fn helpers_stand_beside_the_car_and_not_in_each_other() {
        let half = Vec2::new(0.9, 2.2);
        let all: Vec<Vec2> = (0..CREW).map(|i| place(i, -1.0, half)).collect();
        assert!(all.iter().all(|p| p.x < -half.x && p.y.abs() < half.y));
        assert!(all[0].distance(all[1]) > 1.0 && all[1].distance(all[2]) > 1.0);
        // From everywhere round the car they get there without walking into it.
        for a in 0..24 {
            let mut at = Vec2::from_angle(a as f32 / 24.0 * std::f32::consts::TAU) * 3.4;
            for _ in 0..200 {
                at = at.move_towards(way(at, 1, -1.0, half), 0.1);
                assert!(at.x.abs() > half.x || at.y.abs() > half.y, "{a}: {at}");
            }
            assert!(at.distance(all[1]) < 0.05, "{a}: {at}");
        }
    }

    #[test]
    fn only_a_hard_crash_can_burn_and_not_always() {
        let of = |speed| (0..1000).filter(|s| burns(*s, speed).is_some()).count();
        assert_eq!(of(10.0), 0);
        assert!((100..260).contains(&of(15.5)), "{}", of(15.5));
        assert!((430..570).contains(&of(40.0)));
        assert!((0..1000).filter_map(|s| burns(s, 40.0)).all(|t| (9.0..18.0).contains(&t) && t as f64 > WARNS));
    }

    #[test]
    fn a_car_never_stands_up_before_the_players_eyes() {
        assert!(!forgotten(1e6, 100.0, true) && !forgotten(1e6, 300.0, true) && !forgotten(1e6, 20.0, false));
        assert!(forgotten(50.0, 60.0, false) && forgotten(11.0, 150.0, false) && !forgotten(5.0, 150.0, false));
    }
}
