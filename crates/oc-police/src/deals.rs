//! What can be settled without a chase: a tired officer who takes money at one star, and milder treatment for whoever gives up. Also
//! how officers look after each other.

use glam::Vec2;

/// The one offered money has to be this near.
pub const TALKS: f32 = 8.0;
/// Another crew this near would see it.
pub const SEEN: f32 = 30.0;

/// One officer in three is at the end of a long shift; in the small hours one in two.
pub fn tired(number: u32, hour: f32) -> bool {
    let n = number.wrapping_mul(0x9E37_79B1) >> 16;
    if (1.0..6.0).contains(&hour) { n.is_multiple_of(2) } else { n.is_multiple_of(3) }
}
pub fn price(number: u32) -> i64 {
    150 + i64::from(number.wrapping_mul(0x85EB_CA6B) >> 16) % 4 * 50
}
/// Whether the officer takes the money: the same odds as the offer on the spot, for the stars there are (`oc-laundry`'s rule).
/// `unit` is from 0 to 1, and the officer says no when it is under the chance in 100 that the rule gives.
pub fn takes(unit: f32, stars: u32) -> bool {
    unit >= oc_laundry::police::Officer::Patrol.refuse_pct(stars) as f32 / 100.0
}
/// Whether giving up counts for something: not after an attack on the police.
pub fn lenient(hands_up: bool, hostile: bool) -> bool {
    hands_up && !hostile
}

/// Below this share of their health an officer needs help, and up to this it goes with a bandage.
pub const HURT: f32 = 0.45;
pub const BANDAGED: f32 = 0.6;
pub const CARE: f64 = 4.0;
const COMES: f32 = 35.0;

/// The nearest of the free officers, if one is near enough. One always stays with the suspect.
pub fn helper(wounded: Vec2, free: &[Vec2]) -> Option<usize> {
    if free.len() < 2 {
        return None;
    }
    let far = |i: &usize| free[*i].distance(wounded);
    (0..free.len()).filter(|i| far(i) < COMES).min_by(|a, b| far(a).total_cmp(&far(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn some_officers_are_tired_and_more_of_them_at_night() {
        let count = |hour: f32| (0..600).filter(|n| tired(*n, hour)).count();
        assert!((150..250).contains(&count(12.0)) && (250..350).contains(&count(3.0)), "{} {}", count(12.0), count(3.0));
        assert!((0..200).all(|n| [150, 200, 250, 300].contains(&price(n))));
        assert!(lenient(true, false) && !lenient(true, true) && !lenient(false, false));
    }

    #[test]
    fn the_nearest_helps_and_one_stays() {
        let free = [Vec2::new(20.0, 0.0), Vec2::new(6.0, 0.0)];
        assert_eq!(helper(Vec2::ZERO, &free), Some(1));
        assert_eq!(helper(Vec2::ZERO, &free[..1]), None);
        assert_eq!(helper(Vec2::new(200.0, 0.0), &free), None);
    }
}
