//! After the player goes down: how long the screen stays dark, where they wake up and what it costs.

use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

/// Outside the hospital doors, and the way to face. The last is across the bay.
const HOSPITALS: [(Vec3, f32); 5] = [
    (Vec3::new(25.0, 0.16, 13.65), FRAC_PI_2),
    (Vec3::new(-567.28, 0.16, 13.65), FRAC_PI_2),
    (Vec3::new(-567.28, 0.16, -13.65), FRAC_PI_2),
    (Vec3::new(25.0, 0.16, -13.65), FRAC_PI_2),
    (Vec3::new(2151.72, 0.16, -171.3), 0.0),
];
/// In front of the police station downtown, and of that of Larkhaven.
const STATIONS: [(Vec3, f32); 2] = [(Vec3::new(227.719, 0.16, 137.641), PI), (Vec3::new(2543.25, 0.16, 129.3), PI)];

pub const HOSPITAL_FEE: i64 = 75;
pub const BAIL: i64 = 150;

/// Where to stand, and the way to face.
pub fn wake_at(arrested: bool, from: Vec3) -> (Vec3, f32) {
    let doors: &[(Vec3, f32)] = if arrested { &STATIONS } else { &HOSPITALS };
    let gap = |(h, _): &(Vec3, f32)| (h.x - from.x).hypot(h.z - from.z);
    doors.iter().copied().min_by(|a, b| gap(a).total_cmp(&gap(b))).unwrap_or(doors[0])
}

/// As much of the bill as they can pay.
pub fn bill(arrested: bool, cash: i64) -> i64 {
    (if arrested { BAIL } else { HOSPITAL_FEE }).min(cash.max(0))
}

/// The player is out of it.
#[derive(Clone, Copy, Debug)]
pub struct Trip {
    pub arrested: bool,
    pub since: f64,
    /// Woken up at the other end already.
    pub moved: bool,
}
impl Trip {
    const LIE: f32 = 1.8;
    const FADE: f32 = 0.8;
    const BLACK: f32 = 0.5;

    fn at(&self, now: f64) -> f32 {
        (now - self.since) as f32
    }
    /// How dark the screen is, 0 to 1.
    pub fn dark(&self, now: f64) -> f32 {
        let t = self.at(now) - Self::LIE;
        if t <= Self::FADE + Self::BLACK {
            (t / Self::FADE).clamp(0.0, 1.0)
        } else {
            (1.0 - (t - Self::FADE - Self::BLACK) / Self::FADE).max(0.0)
        }
    }
    /// Dark enough to be moved.
    pub fn move_now(&self, now: f64) -> bool {
        !self.moved && self.at(now) >= Self::LIE + Self::FADE
    }
    pub fn over(&self, now: f64) -> bool {
        self.moved && self.at(now) >= Self::LIE + 2.0 * Self::FADE + Self::BLACK
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_hospital_and_a_bill_they_can_pay() {
        assert_eq!(wake_at(false, Vec3::new(-400.0, 0.0, -90.0)).0.x, -567.28);
        assert_eq!(wake_at(false, Vec3::new(100.0, 0.0, -90.0)).0.z, -13.65);
        assert_eq!(wake_at(true, Vec3::ZERO), STATIONS[0]);
        // Across the bay they have their own.
        let across = Vec3::new(2300.0, 0.0, 40.0);
        assert_eq!([false, true].map(|a| wake_at(a, across)), [HOSPITALS[4], STATIONS[1]]);
        assert_eq!((bill(false, 1000), bill(false, 30), bill(true, 1000), bill(true, -5)), (75, 30, 150, 0));
        let mut trip = Trip { arrested: false, since: 10.0, moved: false };
        assert!(trip.dark(11.0) == 0.0 && !trip.move_now(12.5) && trip.move_now(12.7) && trip.dark(12.7) == 1.0);
        trip.moved = true;
        assert!(!trip.move_now(12.8) && !trip.over(13.5) && trip.over(14.0) && trip.dark(14.0) == 0.0);
    }
}
