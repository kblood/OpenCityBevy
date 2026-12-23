//! Somebody who stands where officers on foot do not reach them, such as on a box or a roof: orders first, then the stunner, then
//! somebody climbs up, and at last they ask for help.

use glam::{Vec2, Vec3};

/// Higher than this over the officers is out of their reach: more than a step.
pub const UP: f32 = 0.6;
/// Officers this near to them are at the scene.
pub const SCENE: f32 = 12.0;
/// From a place higher than this a stunned person would come to harm.
const STUN_HIGH: f32 = 2.4;
/// The highest wall people climb, and the lowest that is not just a step, as core has it.
pub const CLIMBS: (f32, f32) = (0.55, 1.9);
/// The cuffs hold somebody this near, and no higher over the officer's feet than hands get hold of them: on the roof of a car, but
/// not on a wall of 2 m. More than the lowest and less than the highest wall they climb, so nobody stands safe between the two.
const HOLDS: f32 = 2.2;
const HANDS: f32 = 1.7;
/// Seconds of orders, of tries with the stunner and at climbing, and until it starts anew.
pub const ORDERS: f64 = 10.0;
const STUNS: f64 = 7.0;
const CLIMBS_FOR: f64 = 8.0;
const WAITS: f64 = 15.0;
/// Somebody who went this far is somewhere else.
const MOVED: f32 = 3.0;

/// Whether an officer whose feet are there has their hands on somebody who stands at `there`.
pub fn holds(officer: Vec3, there: Vec3) -> bool {
    officer.distance(there) < HOLDS && there.y - officer.y < HANDS
}

/// Seconds in which somebody who gave up out of reach may come down, and how far that may lead them.
const COMES_DOWN: f64 = 8.0;
const LEADS: f32 = 6.0;

/// Whether somebody who gave up there has to come down for the cuffs: nobody reaches them or climbs up to them.
pub fn comes_down(officer: Vec3, there: Vec3) -> bool {
    there.y - officer.y > CLIMBS.1
}

/// Somebody who gave up out of reach and is on the way down. As long as that lasts they count as having given up.
#[derive(Clone, Copy, Debug)]
pub struct Descent {
    from: Vec2,
    until: f64,
}
impl Descent {
    pub fn new(from: Vec2, now: f64) -> Descent {
        Descent { from, until: now + COMES_DOWN }
    }
    pub fn lasts(&self, at: Vec2, now: f64) -> bool {
        now < self.until && self.from.distance(at) < LEADS
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    /// They do what they always do.
    #[default]
    Order,
    /// They stand back a little for a clear line.
    Stun,
    /// One climbs, the others keep watch.
    Climb,
    /// Nothing helped. One more car may.
    Wait,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Perch {
    from: Option<Vec2>,
    step: Step,
    until: f64,
}
impl Perch {
    pub fn now(&self) -> Step {
        self.step
    }
    /// Whether somebody stands out of reach at all.
    pub fn up(&self) -> bool {
        self.from.is_some()
    }
    /// `up` is where they stand and how high over the officers, or nothing when somebody can walk up to them. Whether to ask for help.
    pub fn step(&mut self, up: Option<(Vec2, f32)>, gave_up: bool, now: f64) -> bool {
        let Some((at, high)) = up else {
            *self = Perch::default();
            return false;
        };
        if self.from.is_none_or(|f| f.distance(at) > MOVED) {
            *self = Perch { from: Some(at), step: Step::Order, until: now + ORDERS };
        }
        // Nobody stuns raised hands, not even when it was their turn.
        if now < self.until && !(gave_up && self.step == Step::Stun) {
            return false;
        }
        let (step, lasts) = match self.step {
            Step::Order if high <= STUN_HIGH && !gave_up => (Step::Stun, STUNS),
            Step::Order | Step::Stun if high <= CLIMBS.1 => (Step::Climb, CLIMBS_FOR),
            Step::Wait => (Step::Order, ORDERS),
            _ => (Step::Wait, WAITS),
        };
        (self.step, self.until) = (step, now + lasts);
        step == Step::Wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The steps one after the other, in 60 s.
    fn steps(high: f32, gave_up: bool) -> Vec<Step> {
        let (mut perch, mut all) = (Perch::default(), vec![]);
        for i in 0..600 {
            perch.step(Some((Vec2::ZERO, high)), gave_up, f64::from(i) * 0.1);
            if all.last() != Some(&perch.now()) {
                all.push(perch.now());
            }
        }
        all
    }

    #[test]
    fn what_they_try_goes_with_the_height() {
        use Step::*;
        assert_eq!(steps(1.5, false)[..5], [Order, Stun, Climb, Wait, Order]);
        assert_eq!(steps(1.5, true)[..4], [Order, Climb, Wait, Order]);
        assert_eq!(steps(1.96, false)[..4], [Order, Stun, Wait, Order]);
        assert_eq!(steps(6.0, false)[..3], [Order, Wait, Order]);
    }

    #[test]
    fn hands_reach_onto_a_kerb_a_slope_and_a_car_but_not_onto_a_wall_of_two_metres() {
        // Arm's length away, but for the slope of 40 degrees.
        for (far, high) in [(1.2, 0.0), (1.2, 0.15), (1.5, 1.26), (1.2, 1.49), (0.8, -1.9)] {
            assert!(holds(Vec3::ZERO, Vec3::new(far, high, 0.0)), "{high} m up");
        }
        // The box from the street and from the kerb.
        for high in [1.81, 1.96] {
            assert!(!holds(Vec3::ZERO, Vec3::new(0.3, high, 0.0)), "{high} m up");
        }
        assert!(holds(Vec3::Y * 1.96, Vec3::new(1.0, 1.96, 0.0)), "up there themselves");
    }

    #[test]
    fn at_no_height_the_police_neither_reach_nor_climb_nor_call_for_help() {
        for cm in 0..400 {
            let high = cm as f32 / 100.0;
            let tried = if high > UP { steps(high, true) } else { vec![] };
            // Without the stunner, which nobody has to have.
            let ends = holds(Vec3::ZERO, Vec3::new(1.2, high, 0.0)) || tried.contains(&Step::Climb);
            assert!(ends || high > CLIMBS.1 && tried.contains(&Step::Wait), "{high} m");
        }
    }

    #[test]
    fn raised_hands_end_the_turn_of_the_stunner_at_once() {
        let mut perch = Perch::default();
        for now in [0.0, ORDERS] {
            perch.step(Some((Vec2::ZERO, 1.96)), false, now);
        }
        assert_eq!(perch.now(), Step::Stun);
        perch.step(Some((Vec2::ZERO, 1.96)), true, ORDERS + 0.1);
        assert_eq!(perch.now(), Step::Wait);
    }

    #[test]
    fn whoever_comes_down_or_goes_elsewhere_is_only_given_orders() {
        for next in [None, Some((Vec2::X * 4.0, 1.5))] {
            let mut perch = Perch::default();
            perch.step(Some((Vec2::ZERO, 1.5)), false, 0.0);
            perch.step(Some((Vec2::ZERO, 1.5)), false, ORDERS);
            assert_eq!(perch.now(), Step::Stun);
            perch.step(next, false, ORDERS + 0.1);
            assert_eq!(perch.now(), Step::Order);
        }
    }
}
