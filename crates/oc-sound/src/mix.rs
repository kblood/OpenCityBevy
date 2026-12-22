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
    /// 1 with the head under water.
    pub under: f32,
    /// The room round the listener, its least and greatest corner: what is in it is not kept out by it.
    pub room: Option<(Vec3, Vec3)>,
    /// 1 inside a house, whose walls keep out more than a car does.
    pub house: f32,
}
/// What the walls of a house leave of the street, besides what a shelter takes.
pub fn walls(house: f32) -> f32 {
    1.0 - 0.5 * house
}
/// Whether a point is within two corners.
pub fn within(at: Vec3, (low, high): (Vec3, Vec3)) -> bool {
    at.cmpgt(low).all() && at.cmplt(high).all()
}
impl Default for Ear {
    fn default() -> Self {
        Ear { at: Vec3::ZERO, right: Vec3::X, velocity: Vec3::ZERO, shelter: 0.0, under: 0.0, room: None, house: 0.0 }
    }
}

/// Where a sound is: at full strength up to `near`, gone at `reach`. What is loud enough goes on beyond that, fainter and
/// fainter: half as strong each time the distance doubles from `carry` on, until nothing is left at `end`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub at: Vec3,
    pub near: f32,
    pub reach: f32,
    pub carry: f32,
    pub end: f32,
}
impl Place {
    pub fn new(at: Vec3, near: f32, reach: f32) -> Place {
        Place { at, near, reach, carry: 0.0, end: reach }
    }

    /// The share of the sound that is left at a distance.
    pub fn share(&self, distance: f32) -> f32 {
        let far = if self.carry > 0.0 { self.carry / (distance + self.carry) * edge(distance, self.end) } else { 0.0 };
        falloff(distance, self.near, self.reach).max(far)
    }
}

/// 1, and over the last third of the way to `end` down to 0.
pub fn edge(distance: f32, end: f32) -> f32 {
    ((end - distance) / (end * 0.3)).clamp(0.0, 1.0)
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

/// How much a wall counts: all of it near by, less from afar, where the sound also comes over the roofs and round the corners.
fn shadow(distance: f32) -> f32 {
    1.0 - 0.5 * ((distance - 40.0) / 260.0).clamp(0.0, 1.0)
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
    let wall = wall * shadow(distance);
    let (shelter, house) = if ear.room.is_some_and(|room| within(place.at, room)) { (0.0, 0.0) } else { (ear.shelter, ear.house) };
    // A wall keeps 40 % of the sound and what is under 900 Hz; a closed car keeps 60 % and what is under 2600 Hz. The water
    // over one's head takes most of the rest.
    let gain = gain * place.share(distance) * (1.0 - 0.6 * wall) * (1.0 - 0.4 * shelter) * walls(house) * (1.0 - 0.5 * ear.under);
    let close = |open: f32, shut: f32, by: f32| open.min(OPEN * (shut / OPEN).powf(by));
    let cutoff = close(close(close(cutoff.min(air(distance)), 900.0, wall), 2600.0, shelter), 500.0, ear.under);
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
        let at = |x: f32, z: f32| Some(Place::new(Vec3::new(x, 0.0, z), 5.0, 100.0));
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
        let dived = hear(&Ear { shelter: 1.0, under: 1.0, ..ear }, at(30.0, 0.0), 1.0, 1.0, OPEN, 0.0);
        assert!(dived.right < 0.6 * in_car.right && dived.cutoff < 600.0, "{dived:?}");
        // A room keeps the street out, but not what is in the room.
        let shop = Ear { shelter: 0.85, room: Some((Vec3::splat(-10.0), Vec3::splat(10.0))), house: 1.0, ..ear };
        assert_eq!(hear(&shop, at(6.0, 0.0), 1.0, 1.0, OPEN, 0.0), tone(at(6.0, 0.0), 0.0));
        assert!(hear(&shop, at(30.0, 0.0), 1.0, 1.0, OPEN, 0.0).right < 0.4 * right.right);
        assert_eq!(hear(&ear, None, 0.5, 1.2, OPEN, 1.0), Tone { left: 0.5, right: 0.5, pitch: 1.2, cutoff: OPEN });
    }

    #[test]
    fn what_is_loud_goes_on_beyond_its_reach() {
        let siren = Place { carry: 30.0, end: 480.0, ..Place::new(Vec3::ZERO, 6.0, 160.0) };
        assert_eq!(siren.share(20.0), falloff(20.0, 6.0, 160.0));
        assert!((siren.share(200.0) - 0.13).abs() < 0.01 && (siren.share(300.0) - 0.09).abs() < 0.01 && siren.share(480.0) == 0.0);
        let steps: Vec<f32> = (0..500).map(|d| siren.share(d as f32)).collect();
        assert!(steps.windows(2).all(|w| w[1] <= w[0] && w[0] - w[1] < 0.02));
        // Behind a house near by, and behind many far away.
        let lost = |distance: f32| {
            let place = Some(Place::new(Vec3::Z * distance, 1e5, 2e5));
            hear(&Ear::default(), place, 1.0, 1.0, OPEN, 1.0).left / hear(&Ear::default(), place, 1.0, 1.0, OPEN, 0.0).left
        };
        assert!((lost(30.0) - 0.4).abs() < 1e-3 && (lost(300.0) - 0.7).abs() < 1e-3);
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
