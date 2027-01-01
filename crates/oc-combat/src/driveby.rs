//! Guns in cars: how far somebody in a seat can aim out of the window, how a moving car spoils it, and when people in a car
//! fire back. No Bevy here. Other crates ask [`answer`] what somebody in a car does about the one who attacks them, and send the
//! contract's `Attack` for [`Reply::Fire`]; the plugin does the rest, with the same limits as for the player.

use crate::trace::{forward, left, sill};
use glam::Vec3;
use std::f32::consts::{PI, TAU};

/// The hand is this far outside the door, over the sill, and ahead of the hips.
const OUT: f32 = 0.12;
const OVER: f32 = 0.16;
const AHEAD: f32 = 0.45;
/// How far back over the shoulder on the own side, and how far a rider turns to either side.
const BACK: f32 = 130.0 * PI / 180.0;
const RIDER: f32 = 110.0 * PI / 180.0;
/// Across the bonnet, at most.
const ACROSS: f32 = 20.0 * PI / 180.0;
/// Looking a little past the limit still fires along it.
const SLACK: f32 = 12.0 * PI / 180.0;
const LOWEST: f32 = -30.0 * PI / 180.0;
/// Up out of the window as far as a helicopter overhead: 80 degrees.
const HIGHEST: f32 = 80.0 * PI / 180.0;

/// A place in a car. Even seats are on the left, seat 0 drives.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    /// The middle of the car at road height.
    pub at: Vec3,
    pub yaw: f32,
    pub half: Vec3,
    pub seat: u8,
    /// How far ahead of the middle the person sits.
    pub along: f32,
}

impl Seat {
    /// 1 on the left, -1 on the right.
    fn side(&self) -> f32 {
        if self.seat.is_multiple_of(2) { 1.0 } else { -1.0 }
    }
    /// Something as narrow as a motorbike has no doors.
    fn open(&self) -> bool {
        self.half.x < 0.6
    }
    fn place(&self, out: f32, up: f32, ahead: f32) -> Vec3 {
        self.at + left(self.yaw) * (out * self.side()) + Vec3::Y * up + forward(self.yaw) * ahead
    }
    fn height(&self) -> f32 {
        if self.open() { 1.3 } else { sill(self.half) + OVER }
    }

    /// The shoulder, inside the car.
    pub fn shoulder(&self) -> Vec3 {
        self.place(if self.open() { 0.0 } else { self.half.x * 0.4 }, self.height(), self.along)
    }
    /// The gun, out of the window.
    pub fn muzzle(&self) -> Vec3 {
        self.place(if self.open() { 0.0 } else { self.half.x + OUT }, self.height(), self.along + AHEAD)
    }

    /// The direction the gun takes for the wish `way`: the same, or the limit when it is just past it. `None` when they cannot turn
    /// that far. Whatever comes back passes the own car.
    pub fn aim(&self, way: Vec3) -> Option<Vec3> {
        let flat = way.x.hypot(way.z);
        // The angle from straight ahead, positive to the own side.
        let turn = ((way.x.atan2(way.z) - self.yaw + PI).rem_euclid(TAU) - PI) * self.side();
        let nose = (self.half.z - self.along - AHEAD).max(0.5);
        let (across, back) = if self.open() {
            (RIDER, RIDER)
        } else {
            // Past the front corner of the cabin.
            let corner = self.half.z * 0.55 - self.along - AHEAD;
            (((OUT + self.half.x * 0.15).atan2(corner) * 0.95).min(ACROSS), BACK)
        };
        if turn < -across - SLACK || turn > back + SLACK {
            return None;
        }
        let turn = turn.clamp(-across, back);
        // Over the bonnet (or the handlebars) the gun stays up; beside the car it may point at the road.
        let over = -(OVER * 0.875).atan2(nose);
        let aside = if self.open() { turn.abs() } else { turn };
        let lowest = over + (LOWEST - over) * (aside / 0.26).clamp(0.0, 1.0);
        let pitch = way.y.atan2(flat).clamp(lowest, HIGHEST);
        Some(forward(self.yaw + turn * self.side()) * pitch.cos() + Vec3::Y * pitch.sin())
    }

    /// Whether the gun can point right at this place.
    pub fn reaches(&self, target: Vec3) -> bool {
        let way = target - self.muzzle();
        self.aim(way).is_some_and(|w| w.angle_between(way) < 0.01)
    }
}

/// How much the car throws the arm about: kerbs, crashes and sudden turns, for a moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shake {
    height: Option<f32>,
    velocity: Option<Vec3>,
    /// Radians added to the spread.
    pub now: f32,
}
impl Shake {
    /// Tyres alone cannot change the speed faster than this, in metres a second each second.
    const TYRES: f32 = 14.0;
    const PER_JOLT: f32 = 0.008;
    const MOST: f32 = 0.06;
    const CALM: f32 = 0.08;

    /// Once a frame, with the car's place and velocity.
    pub fn feel(&mut self, at: Vec3, velocity: Vec3, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let climb = self.height.map(|h| (at.y - h) / dt);
        let velocity = velocity.with_y(climb.unwrap_or(0.0));
        let jolt = self.velocity.map_or(0.0, |v| v.distance(velocity)) - Self::TYRES * dt;
        self.now = (self.now - Self::CALM * dt).max(jolt * Self::PER_JOLT).clamp(0.0, Self::MOST);
        // The first frame has no climb to compare the next one with.
        self.velocity = climb.map(|_| velocity);
        self.height = Some(at.y);
    }
}

/// The spread in a car, from what it would be on foot: one hand, the speed, and what the road does to the arm.
pub fn spread(on_foot: f32, speed: f32, shake: f32, driving: bool) -> f32 {
    const WIDEST: f32 = 0.12;
    let hands = if driving { 1.6 } else { 1.2 };
    let wide = (on_foot + 0.004) * hands + speed.abs() * 0.0009 + shake;
    wide.min(WIDEST).max(on_foot)
}

// ---- firing back --------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Temper {
    /// Shoots only when shot at, or from three stars on.
    Police { stars: u8 },
    /// A driver or passenger with a gun, by nerve from 0 to 1.
    Armed { nerve: f32 },
    /// Belongs to a gang or a mission: starts it, too.
    Hostile,
}

/// What somebody in a car knows about the one they are up against.
#[derive(Clone, Copy, Debug)]
pub struct Duel {
    pub temper: Temper,
    pub seat: Seat,
    /// Of the own car, in metres a second.
    pub speed: f32,
    /// Nobody else in the car has a gun.
    pub alone: bool,
    /// Has a pistol or an SMG.
    pub armed: bool,
    /// Own health, 0 to 1.
    pub health: f32,
    /// The other one's chest, seen now, and nobody else in the line.
    pub foe: Vec3,
    pub sees: bool,
    pub clear: bool,
    /// They shot at this car or its people in the last seconds.
    pub under_fire: bool,
    /// Any number that stays the same for this person, so that not all duck at once.
    pub seed: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reply {
    /// Nothing to do about it: drive on as before.
    Drive,
    /// Head down for a moment, no shot.
    Duck,
    /// Send `Attack` at the foe with this skill.
    Fire { skill: f32 },
    /// Away from here, as fast as it goes.
    Flee,
}

/// Farther than this nobody hits anything from a car.
const REACH: f32 = 38.0;
/// A driver needs both hands above this speed.
const BUSY: f32 = 16.0;

/// What somebody in a car does now about somebody who is after them. Ask every frame or a few times a second; it keeps no state.
pub fn answer(d: &Duel, now: f64) -> Reply {
    let (starts, skill, breaks) = match d.temper {
        Temper::Police { stars } => (stars >= 3, 0.45 + 0.06 * f32::from(stars.min(5)), 0.0),
        Temper::Armed { nerve } => (false, 0.2 + 0.35 * nerve.clamp(0.0, 1.0), 0.75 - 0.5 * nerve.clamp(0.0, 1.0)),
        Temper::Hostile => (true, 0.5, 0.15),
    };
    let coward = matches!(d.temper, Temper::Armed { nerve } if nerve < 0.4);
    if !d.under_fire && !starts {
        return Reply::Drive;
    }
    if !matches!(d.temper, Temper::Police { .. }) && d.under_fire && (!d.armed || coward || d.health < breaks) {
        return Reply::Flee;
    }
    // Up for two seconds, down for a bit more than one, each in their own time.
    let beat = (now + f64::from(d.seed % 97) * 0.37).rem_euclid(3.3);
    if d.under_fire && beat > 2.1 {
        return Reply::Duck;
    }
    // With a partner the driver drives; alone they shoot when the road leaves them a hand.
    let hand_free = d.seat.seat != 0 || (d.alone && d.speed.abs() < BUSY);
    let distance = d.foe.distance(d.seat.muzzle());
    if d.armed && hand_free && d.sees && d.clear && distance < REACH && d.seat.reaches(d.foe) {
        return Reply::Fire { skill: skill.min(0.85) };
    }
    Reply::Drive
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Car;

    fn seat(half: Vec3, seat: u8, along: f32) -> Seat {
        Seat { at: Vec3::new(3.0, 0.2, -7.0), yaw: 0.7, half, seat, along }
    }
    const HATCH: Vec3 = Vec3::new(1.0, 0.739, 2.025);
    /// A direction by its angle from the car's nose, positive to the left, and its height.
    fn way(s: &Seat, turn: f32, pitch: f32) -> Vec3 {
        let (turn, pitch) = (turn.to_radians(), pitch.to_radians());
        forward(s.yaw + turn) * pitch.cos() + Vec3::Y * pitch.sin()
    }

    #[test]
    fn each_side_has_its_own_window() {
        let (driver, passenger) = (seat(HATCH, 0, 0.0), seat(HATCH, 1, 0.0));
        for (turn, by_driver, by_passenger) in [
            (0.0, true, true),
            (60.0, true, false),
            (120.0, true, false),
            (-60.0, false, true),
            (-120.0, false, true),
            (180.0, false, false),
        ] {
            let can = |s: &Seat| s.aim(way(s, turn, 0.0)).is_some_and(|w| w.angle_between(way(s, turn, 0.0)) < 0.01);
            assert_eq!((can(&driver), can(&passenger)), (by_driver, by_passenger), "{turn}");
        }
        // Just past the limit the gun stays at the limit, and it is never pointed into the bonnet.
        let edge = driver.aim(way(&driver, 138.0, 0.0)).unwrap();
        assert!(edge.angle_between(way(&driver, 130.0, 0.0)) < 0.01);
        assert!(driver.aim(way(&driver, 0.0, -40.0)).unwrap().y > -0.12);
        assert!(driver.aim(way(&driver, 90.0, -40.0)).unwrap().y < -0.45);
    }

    #[test]
    fn a_driver_can_shoot_up_at_a_helicopter_at_eighty_degrees() {
        let driver = seat(HATCH, 0, 0.0);
        // Straight ahead and 80 degrees up: the gun goes there, not to the limit of 40 degrees as before.
        for pitch in [60.0f32, 75.0, 80.0] {
            let aimed = driver.aim(way(&driver, 0.0, pitch)).unwrap_or_else(|| panic!("{pitch}"));
            assert!((aimed.y.atan2(aimed.x.hypot(aimed.z)).to_degrees() - pitch).abs() < 0.5, "{pitch}: {aimed}");
        }
    }

    #[test]
    fn no_aim_ever_meets_the_own_car() {
        let suv = Vec3::new(1.158, 0.865, 2.383);
        let (low, lorry) = (Vec3::new(1.037, 0.593, 2.218), Vec3::new(1.236, 1.7, 3.808));
        for (half, along) in [(HATCH, 0.3), (suv, 0.1), (low, -0.1), (lorry, 2.6)] {
            for place in 0..4u8 {
                let s = seat(half, place, if place < 2 { along } else { along - 0.85 });
                let car = Car { id: 1, at: s.at, yaw: s.yaw, half, doors: Default::default() };
                let mut aims = 0;
                for turn in -180..180 {
                    for pitch in [-60.0, -20.0, -5.0, 0.0, 10.0, 60.0] {
                        let Some(w) = s.aim(way(&s, turn as f32, pitch)) else { continue };
                        aims += 1;
                        assert!((w.length() - 1.0).abs() < 1e-4);
                        assert_eq!(car.reach(s.muzzle(), w), None, "{half} seat {place}: {turn} {pitch}");
                    }
                }
                assert!(aims > 800);
            }
        }
    }

    #[test]
    fn a_rider_turns_to_both_sides_but_not_round() {
        let bike = seat(Vec3::new(0.4, 0.55, 1.05), 0, -0.2);
        for (turn, can) in [(100.0, true), (-100.0, true), (0.0, true), (150.0, false), (-150.0, false)] {
            assert_eq!(bike.aim(way(&bike, turn, 0.0)).is_some(), can, "{turn}");
        }
    }

    #[test]
    fn speed_and_kerbs_spoil_the_aim_and_smooth_braking_does_not() {
        let still = spread(0.002, 0.0, 0.0, true);
        assert!(still > 0.002 && spread(0.002, 0.0, 0.0, false) < still, "a passenger has both hands");
        assert!(spread(0.002, 25.0, 0.0, true) > 3.0 * still);
        let drive = |kerb: f32, crash: f32| {
            let (mut shake, mut speed, mut z) = (Shake::default(), 20.0f32, 0.0);
            let mut most: f32 = 0.0;
            for i in 0..100 {
                speed -= 9.0 * 0.02;
                if i == 50 {
                    speed -= crash;
                }
                z += speed * 0.02;
                shake.feel(Vec3::new(0.0, 5.0 + if i >= 50 { kerb } else { 0.0 }, z), Vec3::Z * speed, 0.02);
                most = most.max(shake.now);
            }
            (most, shake.now)
        };
        assert_eq!(drive(0.0, 0.0).0, 0.0, "braking is no bump");
        let (kerb, crash) = (drive(0.12, 0.0), drive(0.0, 6.0));
        assert!(kerb.0 > 0.02 && crash.0 > 0.02, "{kerb:?} {crash:?}");
        assert_eq!((kerb.1, crash.1), (0.0, 0.0), "it is over within a second");
    }

    fn duel(temper: Temper, place: u8) -> Duel {
        let seat = Seat { at: Vec3::ZERO, yaw: 0.0, half: HATCH, seat: place, along: 0.0 };
        let foe = Vec3::new(if place.is_multiple_of(2) { 12.0 } else { -12.0 }, 1.2, 4.0);
        Duel { temper, seat, speed: 8.0, alone: true, armed: true, health: 1.0, foe, sees: true, clear: true, under_fire: true, seed: 0 }
    }
    fn fires(d: &Duel) -> bool {
        matches!(answer(d, 0.5), Reply::Fire { .. })
    }

    #[test]
    fn police_in_a_car_shoot_when_they_must_and_when_they_can() {
        let shot_at = duel(Temper::Police { stars: 1 }, 1);
        let calm = Duel { under_fire: false, ..shot_at };
        assert!(fires(&shot_at));
        assert_eq!(answer(&calm, 0.5), Reply::Drive, "one star and no shots: they only drive");
        assert!(fires(&Duel { temper: Temper::Police { stars: 3 }, ..calm }));
        // Somebody in the line, out of sight, too far, or on the other side of the car.
        assert!(!fires(&Duel { clear: false, ..shot_at }) && !fires(&Duel { sees: false, ..shot_at }));
        assert!(!fires(&Duel { foe: Vec3::new(-60.0, 1.2, 0.0), ..shot_at }));
        assert!(!fires(&Duel { foe: Vec3::new(12.0, 1.2, -2.0), ..shot_at }));
        // The driver leaves it to the partner, and to a slower moment.
        let driver = duel(Temper::Police { stars: 2 }, 0);
        assert!(fires(&driver) && !fires(&Duel { alone: false, ..driver }) && !fires(&Duel { speed: 25.0, ..driver }));
        // They keep their heads down now and then, not all at once, and never run.
        let ducks =
            |seed: u32| (0..66).filter(|i| answer(&Duel { seed, health: 0.05, ..shot_at }, f64::from(*i) * 0.1) == Reply::Duck).count();
        assert!((20..30).contains(&ducks(0)) && (20..30).contains(&ducks(5)));
        assert_eq!(answer(&shot_at, 2.5), Reply::Duck);
        assert!(fires(&shot_at) && answer(&Duel { seed: 5, ..shot_at }, 0.5) == Reply::Duck);
    }

    #[test]
    fn armed_drivers_fire_back_or_flee_by_nerve() {
        let brave = duel(Temper::Armed { nerve: 0.8 }, 0);
        assert!(fires(&brave));
        assert_eq!(answer(&Duel { under_fire: false, ..brave }, 0.5), Reply::Drive, "they never start it");
        assert_eq!(answer(&Duel { temper: Temper::Armed { nerve: 0.2 }, ..brave }, 0.5), Reply::Flee);
        assert_eq!(answer(&Duel { armed: false, ..brave }, 0.5), Reply::Flee);
        assert_eq!(answer(&Duel { health: 0.2, ..brave }, 0.5), Reply::Flee);
        let gang = duel(Temper::Hostile, 1);
        assert!(fires(&Duel { under_fire: false, ..gang }), "a gang does");
    }
}
