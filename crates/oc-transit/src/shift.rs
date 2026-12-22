//! Work as a bus driver: where the bus has to stand, the timetable, how the ride feels to those who sit in it, and what it pays.

use crate::{
    ahead,
    depot::STANDS,
    lines::{LINES, Stop},
    right, yaw_of,
};
use glam::Vec2;

/// The timetable counts on this speed over the whole way, with its lights and turns. The road lets one drive twice as fast.
pub const PACE: f32 = 8.0;
/// So long it lets a bus stand at a stop.
pub const HALT: f32 = 14.0;
/// So late is still on time.
pub const GRACE: f32 = 15.0;
/// Whoever is later than this gets a new timetable from the control room: one jam costs one stop and not the whole shift.
const HOPELESS: f64 = 45.0;
/// An early bus gains no more than this for the next stop.
const AHEAD: f64 = 10.0;

pub const BASE: i64 = 6;
pub const PUNCTUAL: i64 = 5;
pub const SOFT: i64 = 4;
/// For a whole shift on time and without a complaint.
pub const BONUS: i64 = 40;

/// When the bus is due at the next stop, `way` metres on, if it was due here at `due` and leaves at `now`.
pub fn next_due(due: Option<f64>, now: f64, way: f32) -> f64 {
    let planned = due.map_or(now, |d| d + f64::from(HALT));
    let leaves = if now - planned > HOPELESS { now } else { planned.min(now + AHEAD) };
    leaves + f64::from(way / PACE)
}
/// How late a bus is that opens its doors at `now`. Before the first stop nothing is due.
pub fn late(due: Option<f64>, now: f64) -> f32 {
    due.map_or(0.0, |d| (now - d) as f32)
}
pub fn pay(on_time: bool, soft: bool) -> i64 {
    BASE + if on_time { PUNCTUAL } else { 0 } + if soft { SOFT } else { 0 }
}

/// Where the middle of a bus belongs that halts here: its front door is then just past the shelter.
pub fn spot(stop: &Stop) -> Vec2 {
    stop.lane - stop.way * 1.15 + right(yaw_of(stop.way)) * stop.pull
}
/// Whether a bus stands well enough for people to get on and off: along the kerb, its front door near the shelter.
pub fn at_stop(stop: &Stop, middle: Vec2, yaw: f32) -> bool {
    let off = middle - (stop.lane - stop.way * 1.15);
    let (along, side) = (off.dot(stop.way), off.dot(right(yaw_of(stop.way))));
    along.abs() < 5.0 && (-2.2..stop.pull + 2.5).contains(&side) && ahead(yaw).dot(stop.way) > 0.8
}

/// The stop where a shift begins that is taken here: from a stand its own, elsewhere the nearest one ahead.
pub fn first_stop(line: usize, middle: Vec2, yaw: f32) -> usize {
    if let Some(s) = STANDS.iter().find(|s| s.line == line && s.at.distance(middle) < 25.0) {
        return s.first;
    }
    let way = ahead(yaw);
    let cost = |s: &Stop| {
        let to = s.lane - middle;
        to.length() + if to.dot(way) < -8.0 { 300.0 } else { 0.0 } + if s.way.dot(way) < 0.0 { 150.0 } else { 0.0 }
    };
    let stops = LINES[line].stops;
    (0..stops.len()).min_by(|a, b| cost(&stops[*a]).total_cmp(&cost(&stops[*b]))).unwrap_or(0)
}

/// How many wait at a stop: `roll` is from 0 to 1.
pub fn waiting(hour: f32, roll: f32) -> usize {
    if (6.0..22.5).contains(&hour) { 1 + (roll * 3.0) as usize } else { usize::from(roll > 0.5) }
}
/// How many stops somebody rides who gets on with `left` stops still to come.
pub fn rides(left: usize, roll: f32) -> usize {
    (1 + (roll * 3.0) as usize).min(left)
}

/// Metres a second squared that nobody minds.
const COMFORT: f32 = 4.0;
/// What people think of it above that, for each second.
const UPSET: f32 = 0.07;
/// Faster than this feels too fast in a bus.
const FAST: f32 = 16.5;
/// They complain from here on, and get off from there on.
const GRUMBLE: f32 = 0.35;
const ENOUGH: f32 = 1.0;
/// Seconds between two complaints.
const QUIET: f32 = 7.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Calm,
    /// Somebody says something, now.
    Grumbles,
    /// They want out.
    Leaves,
}

/// How the ride feels to those who sit in it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ride {
    before: Option<Vec2>,
    felt: Vec2,
    pub nerves: f32,
    /// The worst since the last stop.
    worst: f32,
    /// Seconds until the next complaint.
    quiet: f32,
}
impl Ride {
    pub fn feel(&mut self, velocity: Vec2, dt: f32) -> Mood {
        if dt <= 0.0 {
            return Mood::Calm;
        }
        let push = (velocity - self.before.replace(velocity).unwrap_or(velocity)) / dt;
        // More than any brakes can do is a step of the game, or a crash, and those are told apart.
        if push.length() < 60.0 {
            self.felt += (push - self.felt) * (dt / 0.35).min(1.0);
        }
        let hard = (self.felt.length() - COMFORT).max(0.0) * UPSET;
        let fast = if velocity.length() > FAST { 0.05 } else { 0.0 };
        self.nerves = (self.nerves + (hard + fast - 0.03) * dt).clamp(0.0, 2.0);
        self.quiet -= dt;
        self.mood()
    }
    /// A crash at `speed` metres a second into something.
    pub fn jolt(&mut self, speed: f32) {
        if speed > 1.5 {
            self.nerves = (self.nerves + speed * 0.07).min(2.0);
        }
    }
    fn mood(&mut self) -> Mood {
        self.worst = self.worst.max(self.nerves);
        if self.nerves >= ENOUGH {
            Mood::Leaves
        } else if self.nerves >= GRUMBLE && self.quiet <= 0.0 {
            self.quiet = QUIET;
            Mood::Grumbles
        } else {
            Mood::Calm
        }
    }
    pub fn soft(&self) -> bool {
        self.worst < GRUMBLE
    }
    /// The next leg is judged by itself.
    pub fn leg(&mut self) {
        self.nerves = self.nerves.min(GRUMBLE * 0.6);
        self.worst = self.nerves;
    }
}

const GRUMBLES: [&str; 9] = [
    "Easy! I have eggs in this bag!",
    "My coffee is on the ceiling now.",
    "Is this the bus or the funfair?",
    "Some of us would like to arrive.",
    "There is something between nothing and full brakes!",
    "I felt that one in my teeth.",
    "Three dollars, and I get to fly!",
    "I had a hat when I got on.",
    "My mother drives better, and she sold her car.",
];
pub fn grumble(roll: f32) -> &'static str {
    GRUMBLES[((roll * GRUMBLES.len() as f32) as usize).min(GRUMBLES.len() - 1)]
}

/// How the clerk at the depot explains the work, a line for every time they are asked.
pub const CLERK_SAYS: [&str; 4] = [
    "Take the bus of the line you like. The number is over the bay.",
    "Stop beside the shelter, open the doors, close them again. That is the whole art.",
    "On time pays more. Soft on the brakes pays more. Both is how I got this chair.",
    "Leave the bus and the shift is over. If they all get off at once, so is my good mood.",
];

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    #[test]
    fn the_timetable_forgives_one_jam_and_saves_no_time_up() {
        // The first stop: nothing was due, and the clock starts as the doors close.
        assert_eq!(next_due(None, 100.0, 400.0), 150.0);
        // On time, and gone sooner than the halt lasts: it is counted in full as far as ten seconds go.
        assert_eq!(next_due(Some(100.0), 104.0, 80.0), 124.0);
        assert_eq!(next_due(Some(100.0), 80.0, 80.0), 100.0);
        // A little late stays late, very late begins anew.
        assert_eq!(next_due(Some(100.0), 134.0, 80.0), 124.0);
        assert_eq!(next_due(Some(100.0), 200.0, 80.0), 210.0);
        assert_eq!((late(None, 5.0), late(Some(100.0), 112.0), late(Some(100.0), 90.0)), (0.0, 12.0, -10.0));
    }

    #[test]
    fn care_pays() {
        assert!(pay(true, true) > pay(true, false) && pay(true, false) > pay(false, false) && pay(false, false) > 0);
        assert_eq!(pay(true, true), 15);
    }

    #[test]
    fn a_bus_has_to_stand_beside_the_shelter_and_look_the_right_way() {
        for line in &LINES {
            for s in line.stops {
                let (yaw, p) = (yaw_of(s.way), spot(s));
                assert!(at_stop(s, p, yaw) && at_stop(s, p + s.way * 4.0, yaw) && at_stop(s, p - s.way * 4.0, yaw + 0.2), "{}", s.name);
                assert!(!at_stop(s, p + s.way * 7.0, yaw) && !at_stop(s, p, yaw + 3.1), "{}", s.name);
                // From the next lane nobody gets in.
                assert!(!at_stop(s, s.lane - s.way * 1.15 - right(yaw) * 3.4, yaw), "{}", s.name);
                // The door is by the queue.
                let door = p + s.way * 4.75 + right(yaw) * 1.3;
                assert!(door.distance(s.queue(0)) < 5.0, "{} {}", s.name, door.distance(s.queue(0)));
            }
        }
    }

    #[test]
    fn a_shift_begins_at_the_stop_that_lies_ahead() {
        for s in &STANDS {
            assert_eq!(first_stop(s.line, s.at, s.yaw), s.first);
        }
        // Northwards on Meridian between Ledger High and Coral Gate.
        assert_eq!(first_stop(0, Vec2::new(7.5, 100.0), std::f32::consts::PI), 6);
        assert_eq!(first_stop(0, Vec2::new(-7.5, 100.0), 0.0), 2);
    }

    #[test]
    fn people_wait_by_day_and_nobody_rides_past_the_end() {
        assert_eq!((waiting(12.0, 0.0), waiting(12.0, 0.99), waiting(2.0, 0.2), waiting(2.0, 0.8)), (1, 3, 0, 1));
        assert_eq!((rides(5, 0.0), rides(5, 0.99), rides(1, 0.99)), (1, 3, 1));
    }

    /// Down from `speed` with `brake`.
    fn stop(ride: &mut Ride, speed: f32, brake: f32) -> bool {
        let (mut v, mut complained) = (speed, false);
        for _ in 0..((speed / brake + 1.0) / DT) as u32 {
            complained |= ride.feel(Vec2::Y * v, DT) != Mood::Calm;
            v = (v - brake * DT).max(0.0);
        }
        complained
    }

    #[test]
    fn soft_brakes_please_and_hard_ones_do_not() {
        let mut ride = Ride::default();
        assert!(!stop(&mut ride, 14.0, 3.0) && ride.soft() && ride.nerves == 0.0);
        // Full brakes at walking pace are forgiven, from fast driving they are not.
        assert!(!stop(&mut ride, 5.0, 9.0) && ride.soft(), "{ride:?}");
        ride = Ride::default();
        assert!(stop(&mut ride, 16.0, 9.0) && !ride.soft(), "{ride:?}");
        // The next leg is a new one, and calm driving calms.
        ride.leg();
        assert!(ride.soft());
        (0..900).for_each(|_| _ = ride.feel(Vec2::Y * 10.0, DT));
        assert_eq!(ride.nerves, 0.0);
    }

    #[test]
    fn wild_driving_empties_the_bus() {
        let mut ride = Ride::default();
        // To and fro at 7 m/s2 to the side, three seconds each way: nobody bears that for half a minute.
        let mut v = Vec2::new(0.0, 12.0);
        let left = (0..900).position(|i| {
            let push = if (i / 90) % 2 == 0 { 7.0 } else { -7.0 };
            v.x += push * DT;
            ride.feel(v, DT) == Mood::Leaves
        });
        assert!(left.is_some_and(|i| i > 120), "{left:?} {ride:?}");
        // One crash is a complaint, a hard one is the end. A scratch is nothing.
        let mut ride = Ride::default();
        ride.jolt(1.0);
        assert_eq!(ride.nerves, 0.0);
        ride.jolt(6.0);
        assert_eq!(ride.feel(Vec2::ZERO, DT), Mood::Grumbles);
        assert_eq!(ride.feel(Vec2::ZERO, DT), Mood::Calm, "they do not say it every frame");
        ride.jolt(12.0);
        assert_eq!(ride.feel(Vec2::ZERO, DT), Mood::Leaves);
        // Set down elsewhere by the game: no push at all.
        let mut ride = Ride::default();
        ride.feel(Vec2::Y * 15.0, DT);
        assert_eq!(ride.feel(Vec2::ZERO, DT), Mood::Calm);
        assert_eq!(ride.nerves, 0.0);
    }

    #[test]
    fn everybody_has_something_to_say() {
        assert!(GRUMBLES.iter().chain(&CLERK_SAYS).all(|t| t.len() < 100));
        assert_eq!((grumble(0.0), grumble(0.9999)), (GRUMBLES[0], GRUMBLES[8]));
    }
}
