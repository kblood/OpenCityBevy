//! How a sound in the world is heard where the player is: distance, direction, walls, a closed car, speed, and what makes the
//! music step back.

use crate::desk::{OPEN, Tone};
use crate::wants::Group;
use glam::Vec3;
use std::f32::consts::FRAC_PI_4;

pub const SPEED_OF_SOUND: f32 = 343.0;

/// The listener.
#[derive(Clone, Copy, Debug)]
pub struct Ear {
    pub at: Vec3,
    /// Unit vector to the right-hand side.
    pub right: Vec3,
    pub velocity: Vec3,
    /// 0 in the street, 1 in a closed car.
    pub shelter: f32,
}
impl Default for Ear {
    fn default() -> Self {
        Ear { at: Vec3::ZERO, right: Vec3::X, velocity: Vec3::ZERO, shelter: 0.0 }
    }
}

/// Where a sound is: at full strength up to `near`, gone at `reach`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub at: Vec3,
    pub near: f32,
    pub reach: f32,
}

pub fn falloff(distance: f32, near: f32, reach: f32) -> f32 {
    if distance <= near {
        return 1.0;
    }
    (1.0 - (distance - near) / (reach - near).max(0.01)).max(0.0).powi(2)
}

/// Left and right shares for a direction, equal power, 1 and 1 straight ahead. Close sounds are all around; the far ear never
/// goes quite deaf.
pub fn balance(to: Vec3, right: Vec3) -> (f32, f32) {
    let distance = to.length();
    let side = to.dot(right) / (distance + 1.5) * 0.85;
    let angle = (side + 1.0) * FRAC_PI_4;
    (angle.cos() * std::f32::consts::SQRT_2, angle.sin() * std::f32::consts::SQRT_2)
}

/// What the air leaves of the high notes.
pub fn air(distance: f32) -> f32 {
    (20_000.0 * (-distance / 110.0).exp()).max(600.0)
}

/// The pitch of a source that moves away at `radial` metres a second (negative when it comes closer), kept within reason.
pub fn doppler(radial: f32) -> f32 {
    (SPEED_OF_SOUND / (SPEED_OF_SOUND + radial).max(1.0)).clamp(0.86, 1.15)
}

/// The Doppler pitch of something at `at` moving with `velocity`.
pub fn passing(ear: &Ear, at: Vec3, velocity: Vec3) -> f32 {
    doppler((velocity - ear.velocity).dot((at - ear.at).normalize_or_zero()))
}

/// The tone at the listener. `wall` is 0 for a free line of sight, 1 behind a wall.
pub fn hear(ear: &Ear, place: Option<Place>, gain: f32, pitch: f32, cutoff: f32, wall: f32) -> Tone {
    let Some(place) = place else {
        return Tone { left: gain, right: gain, pitch, cutoff };
    };
    let to = place.at - ear.at;
    let distance = to.length();
    let (left, right) = balance(to, ear.right);
    // A wall keeps 40 % of the sound and what is under 900 Hz; a closed car keeps 60 % and what is under 2600 Hz.
    let gain = gain * falloff(distance, place.near, place.reach) * (1.0 - 0.6 * wall) * (1.0 - 0.4 * ear.shelter);
    let close = |open: f32, shut: f32, by: f32| open.min(OPEN * (shut / OPEN).powf(by));
    let cutoff = close(close(cutoff.min(air(distance)), 900.0, wall), 2600.0, ear.shelter);
    Tone { left: gain * left, right: gain * right, pitch, cutoff }
}

/// Music and city step back for a while when something more important sounds.
#[derive(Clone, Copy, Debug)]
pub struct Duck {
    level: f32,
    to: f32,
    left: f32,
}
impl Default for Duck {
    fn default() -> Self {
        Duck { level: 1.0, to: 1.0, left: 0.0 }
    }
}
impl Duck {
    /// Down to `to` for `seconds`. The deeper of two wins, the longer of two lasts.
    pub fn press(&mut self, to: f32, seconds: f32) {
        self.to = if self.left > 0.0 { self.to.min(to) } else { to };
        self.left = self.left.max(seconds);
    }
    pub fn step(&mut self, dt: f32) {
        let (goal, time) = if self.left > 0.0 { (self.to, 0.03) } else { (1.0, 0.6) };
        self.left -= dt;
        self.level += (goal - self.level) * (1.0 - (-dt / time).exp());
    }
    pub fn of(&self, group: Group) -> f32 {
        if matches!(group, Group::Music | Group::City) { self.level } else { 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_direction_walls_and_cars_shape_a_sound() {
        let ear = Ear::default();
        let at = |x: f32, z: f32| Some(Place { at: Vec3::new(x, 0.0, z), near: 5.0, reach: 100.0 });
        let tone = |place, wall| hear(&ear, place, 1.0, 1.0, OPEN, wall);
        let ahead = tone(at(0.0, -3.0), 0.0);
        assert!((ahead.left - 1.0).abs() < 1e-4 && (ahead.right - 1.0).abs() < 1e-4);
        let right = tone(at(30.0, 0.0), 0.0);
        assert!(right.right > 3.0 * right.left && right.left > 0.0, "{right:?}");
        assert!(tone(at(60.0, 0.0), 0.0).right < right.right);
        assert_eq!(tone(at(101.0, 0.0), 0.0).right, 0.0);
        let behind_wall = tone(at(30.0, 0.0), 1.0);
        assert!((behind_wall.right / right.right - 0.4).abs() < 1e-3 && (behind_wall.cutoff - 900.0).abs() < 1.0);
        let in_car = hear(&Ear { shelter: 1.0, ..ear }, at(30.0, 0.0), 1.0, 1.0, OPEN, 0.0);
        assert!(in_car.right < right.right && in_car.cutoff < 2700.0);
        assert_eq!(hear(&ear, None, 0.5, 1.2, OPEN, 1.0), Tone { left: 0.5, right: 0.5, pitch: 1.2, cutoff: OPEN });
    }

    #[test]
    fn what_comes_closer_sounds_higher() {
        let ear = Ear::default();
        let at = Vec3::new(0.0, 0.0, -50.0);
        assert!(passing(&ear, at, Vec3::Z * 30.0) > 1.08);
        assert!(passing(&ear, at, Vec3::Z * -30.0) < 0.93);
        assert_eq!(passing(&Ear { velocity: Vec3::X * 20.0, ..ear }, at, Vec3::X * 20.0), 1.0);
    }

    #[test]
    fn music_steps_back_for_a_blast_and_returns() {
        let mut duck = Duck::default();
        duck.press(0.3, 1.0);
        duck.press(0.8, 0.2);
        for _ in 0..30 {
            duck.step(1.0 / 60.0);
        }
        assert!(duck.of(Group::Music) < 0.32 && duck.of(Group::City) < 0.32);
        assert_eq!(duck.of(Group::Effects), 1.0);
        for _ in 0..240 {
            duck.step(1.0 / 60.0);
        }
        assert!(duck.of(Group::Music) > 0.98);
    }
}
