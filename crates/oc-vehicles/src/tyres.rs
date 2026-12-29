//! Four tyres that take damage, lose their air, run on the rim and pull the car to their side.

use crate::facts::Facts;
use glam::Vec3;

/// Damage that lets the air out, and that leaves only the rim.
const PUNCTURE: f32 = 0.25;
const SHREDDED: f32 = 0.9;
/// A shot does this much, so one is enough to puncture.
pub const SHOT: f32 = 0.3;
const DEFLATE_SECONDS: f32 = 4.0;
/// Driving this long on a flat tyre leaves the rim.
const FLAT_SECONDS: f32 = 12.0;
const WEAR_SPEED: f32 = 2.0;
/// How strongly uneven drag turns the wheel, per unit of (newtons over a wheel's load).
const PULL: f32 = 0.6;

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tyre {
    pub damage: f32,
    /// 0 full, 1 flat.
    pub loss: f32,
    /// Seconds driven flat.
    ridden: f32,
}

/// What one tyre does to the driving.
struct Effect {
    grip: f32,
    /// Extra rolling resistance, newtons.
    drag: f32,
    /// Nobody goes faster on it.
    top: f32,
}

impl Tyre {
    pub fn rim(&self) -> bool {
        self.damage >= SHREDDED
    }
    pub fn flat(&self) -> bool {
        self.loss >= 1.0 || self.rim()
    }
    pub fn hit(&mut self, amount: f32, burst: bool) {
        self.damage = (self.damage + amount).min(1.0);
        if burst && self.damage >= PUNCTURE || self.rim() {
            self.loss = 1.0;
        }
    }
    /// True when it has just gone flat or down to the rim, which changes how it looks.
    fn step(&mut self, speed: f32, dt: f32) -> bool {
        let before = (self.flat(), self.rim());
        if self.damage >= PUNCTURE && self.loss < 1.0 {
            self.loss = (self.loss + dt / DEFLATE_SECONDS).min(1.0);
        }
        if self.flat() && !self.rim() && speed > WEAR_SPEED {
            self.ridden += dt;
            if self.ridden > FLAT_SECONDS {
                self.damage = 1.0;
            }
        }
        before != (self.flat(), self.rim())
    }
    fn effect(&self) -> Effect {
        let mix = |full: f32, flat: f32| full + (flat - full) * self.loss;
        if self.rim() {
            Effect { grip: 0.08, drag: 1040.0, top: 9.0 }
        } else {
            Effect { grip: mix(1.0, 0.26), drag: mix(0.0, 570.0), top: if self.loss < 0.5 { f32::MAX } else { 18.0 } }
        }
    }
    /// For drawing: the wheel's radius as a share of the full one (it stands on a squashed tyre or the rim).
    pub fn height(&self) -> f32 {
        if self.rim() { 0.72 } else { 1.0 - 0.12 * self.loss }
    }
}

/// What the tyres do together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rolling {
    pub grip: f32,
    /// Added to the steering, in the pedals' units: 1 is full lock to the left.
    pub pull: f32,
    /// Newtons.
    pub drag: f32,
    /// m/s, `f32::MAX` without a limit.
    pub top: f32,
}

/// In the order of [`Facts::wheels`].
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tyres(pub [Tyre; 4]);

impl Tyres {
    pub fn step(&mut self, speed: f32, dt: f32) -> bool {
        self.0.iter_mut().fold(false, |any, t| t.step(speed, dt) | any)
    }

    pub fn rolling(&self, facts: &Facts) -> Rolling {
        let load = facts.mass * crate::G / 4.0;
        let mut sum = Rolling { grip: 0.0, pull: 0.0, drag: 0.0, top: f32::MAX };
        for (tyre, wheel) in self.0.iter().zip(facts.wheels) {
            let e = tyre.effect();
            sum.grip += e.grip / 4.0;
            sum.drag += e.drag;
            // A wheel that drags on the left turns the car left. A bike's wheels are in the middle.
            sum.pull += wheel.x.signum() * e.drag / load * PULL * f32::from(u8::from(wheel.x.abs() > 0.1));
            sum.top = sum.top.min(e.top * (1.0 - 0.1 * (self.0.iter().filter(|t| t.flat()).count() as f32 - 1.0).max(0.0)));
        }
        sum.pull = sum.pull.clamp(-0.35, 0.35);
        sum
    }

    /// Which wheel a shot met that hit the body at `at`, flying along `way` (both in the vehicle's frame).
    pub fn met(facts: &Facts, at: Vec3, way: Vec3) -> Option<usize> {
        facts.wheels.iter().position(|w| {
            // Where the shot passes the wheel's plane, or the spot itself when it flies along the car.
            let t = if way.x.abs() > 0.2 { (w.x - at.x) / way.x } else { 0.0 };
            let p = at + way * t.clamp(-0.3, 0.45);
            // Every wheel is as large as its hub is high.
            (p.x - w.x).abs() < 0.24 && (p.y - w.y).hypot(p.z - w.z) < w.y * 1.15
        })
    }

    pub fn flats(&self) -> usize {
        self.0.iter().filter(|t| t.flat()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts;

    #[test]
    fn a_shot_tyre_empties_pulls_to_its_side_and_ends_on_the_rim() {
        let car = facts::of("linden_saloon");
        // From the left, level, into the front left wheel (index 1).
        let wheel = Tyres::met(car, Vec3::new(1.07, 0.4, 1.7), Vec3::NEG_X);
        assert_eq!(wheel, Some(1));
        assert_eq!(Tyres::met(car, Vec3::new(1.07, 0.8, 0.0), Vec3::NEG_X), None, "a door");
        let mut t = Tyres::default();
        assert_eq!(t.rolling(car), Rolling { grip: 1.0, pull: 0.0, drag: 0.0, top: f32::MAX });
        t.0[1].hit(SHOT, false);
        t.step(20.0, 1.0);
        assert!(t.flats() == 0 && t.rolling(car).pull > 0.0);
        t.step(20.0, 3.1);
        let r = t.rolling(car);
        assert!(t.flats() == 1 && r.pull > 0.04 && r.grip < 0.85 && r.top < 20.0, "{r:?}");
        for _ in 0..13 {
            t.step(0.5, 1.0);
        }
        assert!(!t.0[1].rim(), "standing still wears nothing");
        for _ in 0..13 {
            t.step(10.0, 1.0);
        }
        assert!(t.0[1].rim() && t.rolling(car).pull > r.pull);
        t.0[0].hit(1.0, true);
        assert!(t.rolling(car).pull.abs() < 1e-4, "both sides drag the same");
    }
}
