//! The police's eyes and ears: a cone ahead, a range that shrinks at night, and a moment to be sure.

use crate::{ahead, wrap, yaw_of};
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eye {
    /// The crew through the windscreen.
    Car,
    Foot,
    Air,
}

const DAY: f32 = 60.0;
const NIGHT: f32 = 35.0;
const AIR: f32 = 140.0;
/// Within this they notice all round.
const AWARE: f32 = 8.0;
/// Seconds of clear view to be sure, close by and at the edge of the range.
const BUILD: (f32, f32) = (0.5, 1.5);
const FADE: f32 = 0.7;
/// A recognition holds while the sighting is above this.
const KEEP: f32 = 0.3;
/// A long look from close by is enough even when nothing fits.
const CLOSE_LOOK: (f32, f32) = (2.2, 9.0);
/// A noise turns them round for this long.
const ALERT: f64 = 2.5;

impl Eye {
    /// `dark` from 0 (day) to 1 (night), `fog` from 0 to 1.
    pub fn range(self, dark: f32, fog: f32) -> f32 {
        let clear = if self == Eye::Air { AIR } else { DAY + (NIGHT - DAY) * dark.clamp(0.0, 1.0) };
        clear * (1.0 - 0.5 * fog.clamp(0.0, 1.0))
    }
    fn half_angle(self) -> f32 {
        match self {
            Eye::Car => 65f32.to_radians(),
            Eye::Foot => 60f32.to_radians(),
            Eye::Air => std::f32::consts::PI,
        }
    }
    /// Whether a point is where this eye looks. Walls are the caller's business.
    pub fn field(self, from: Vec2, yaw: f32, to: Vec2, range: f32, alert: bool) -> bool {
        let d = from.distance(to);
        d <= AWARE || (d <= range && (alert || wrap(yaw_of(to - from) - yaw).abs() <= self.half_angle()))
    }
}

/// How dark it is at an hour of the day.
pub fn dark(hour: f32) -> f32 {
    let from_noon = (hour - 12.0).abs();
    ((from_noon - 6.5) / 2.0).clamp(0.0, 1.0)
}

/// What the watcher knows besides what is in view.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hint {
    /// The suspect fits the description and is in the searched area.
    pub fits: bool,
    pub shooting: bool,
    /// In the helicopter's light.
    pub lit: bool,
}

/// One watcher's view of the suspect.
#[derive(Clone, Copy, Debug)]
pub struct Sighting {
    pub eye: Eye,
    pub sure: f32,
    pub knows: bool,
    pub sees: bool,
    close: f32,
    alert_until: f64,
}
impl Sighting {
    pub fn new(eye: Eye) -> Sighting {
        Sighting { eye, sure: 0.0, knows: false, sees: false, close: 0.0, alert_until: f64::NEG_INFINITY }
    }
    pub fn alert(&self, now: f64) -> bool {
        now < self.alert_until
    }
    pub fn hear(&mut self, now: f64) {
        self.alert_until = now + ALERT;
    }
    /// Saw the crime itself.
    pub fn witness(&mut self) {
        (self.sees, self.knows, self.sure) = (true, true, 1.0);
    }
    pub fn step(&mut self, dt: f32, distance: f32, range: f32, in_view: bool, hint: Hint) {
        self.sees = in_view;
        if in_view {
            let t = ((distance - AWARE) / (range - AWARE).max(1.0)).clamp(0.0, 1.0);
            let sure_now = hint.shooting || hint.lit;
            self.sure = if sure_now { 1.0 } else { (self.sure + dt / (BUILD.0 + (BUILD.1 - BUILD.0) * t)).min(1.0) };
            self.close = if distance <= CLOSE_LOOK.1 { self.close + dt } else { (self.close - dt).max(0.0) };
            if sure_now || (self.sure >= 1.0 && (hint.fits || self.close >= CLOSE_LOOK.0)) {
                self.knows = true;
            }
        } else {
            self.sure = (self.sure - FADE * dt).max(0.0);
            self.close = (self.close - 2.0 * dt).max(0.0);
        }
        self.knows &= self.sure >= KEEP;
    }
    pub fn forget(&mut self) {
        *self = Sighting::new(self.eye);
    }
}

/// Whether a noise carries: half as far through a wall.
pub fn hears(reach: f32, distance: f32, clear: bool) -> bool {
    distance <= if clear { reach } else { reach * 0.5 }
}

/// Where to look when looking round.
pub fn glance(yaw: f32, now: f64, id: u32) -> f32 {
    yaw_of(ahead(yaw + ((now * 0.9) as f32 + id as f32).sin() * 0.9))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eyes_have_a_cone_a_range_and_need_a_moment() {
        let (me, yaw) = (Vec2::ZERO, 0.0);
        let range = Eye::Foot.range(0.0, 0.0);
        assert!(Eye::Foot.field(me, yaw, Vec2::new(0.0, 50.0), range, false));
        assert!(!Eye::Foot.field(me, yaw, Vec2::new(0.0, -50.0), range, false), "not behind the back");
        assert!(Eye::Foot.field(me, yaw, Vec2::new(0.0, -50.0), range, true), "turned round by a noise");
        assert!(Eye::Foot.field(me, yaw, Vec2::new(0.0, -5.0), range, false), "close by");
        assert!(!Eye::Foot.field(me, yaw, Vec2::new(0.0, 50.0), Eye::Foot.range(dark(0.0), 0.0), false), "too far at night");
        assert_eq!((dark(12.0), dark(23.5)), (0.0, 1.0));

        let mut s = Sighting::new(Eye::Foot);
        let hint = Hint { fits: true, ..Hint::default() };
        s.step(0.1, 30.0, range, true, hint);
        assert!(s.sees && !s.knows);
        (0..15).for_each(|_| s.step(0.1, 30.0, range, true, hint));
        assert!(s.knows);
        (0..5).for_each(|_| s.step(0.1, 30.0, range, false, hint));
        assert!(s.knows, "a moment behind a tree is not enough");
        (0..10).for_each(|_| s.step(0.1, 30.0, range, false, hint));
        assert!(!s.knows);
        // Somebody who does not fit is passed by, unless they shoot.
        s.forget();
        (0..40).for_each(|_| s.step(0.1, 30.0, range, true, Hint::default()));
        assert!(!s.knows);
        s.step(0.1, 30.0, range, true, Hint { shooting: true, ..Hint::default() });
        assert!(s.knows);
    }
}
