//! The police helicopter at five stars: it circles the last known place, and its light finds people.

use crate::{ahead, flat, wrap, yaw_of};
use glam::{Vec2, Vec3};

pub const FROM_STARS: u8 = 5;
/// It stays until fewer stars than this are left.
pub const STAYS_TO: u8 = 4;
pub const ALTITUDE: f32 = 46.0;
const CRUISE: f32 = 26.0;
const ACCEL: f32 = 7.0;
/// Radius and turn rate of its circle.
const ORBIT: (f32, f32) = (24.0, 0.11);
pub const COMES_FROM: f32 = 260.0;
const LINGER: f32 = 8.0;
const GONE: f32 = 420.0;
pub const BEAM_RADIUS: f32 = 5.5;
const SLEW: f32 = 16.0;
/// While it searches, the light sweeps this wide.
const SWEEP: (f32, f32) = (10.0, 0.75);
const WORKS_WITHIN: f32 = 70.0;

#[derive(Clone, Copy, Debug)]
pub struct Heli {
    pub at: Vec3,
    pub velocity: Vec2,
    pub yaw: f32,
    /// Where the light falls.
    pub beam: Vec2,
    pub lit: bool,
    /// The last place it was sent to.
    post: Vec2,
    angle: f32,
    low: f32,
    pub leaving: bool,
}
impl Heli {
    pub fn new(goal: Vec2, from: f32) -> Heli {
        let p = goal + ahead(from) * COMES_FROM;
        let at = Vec3::new(p.x, ALTITUDE + 20.0, p.y);
        Heli {
            at,
            velocity: Vec2::ZERO,
            yaw: wrap(from + std::f32::consts::PI),
            beam: p,
            lit: false,
            post: goal,
            angle: from,
            low: 0.0,
            leaving: false,
        }
    }

    /// One step. `goal` is the last known place, `seen` where the suspect is if an officer sees them. Returns whether it is gone.
    pub fn step(&mut self, dt: f32, stars: u8, goal: Option<Vec2>, seen: Option<Vec2>) -> bool {
        self.low = if stars >= STAYS_TO { 0.0 } else { self.low + dt };
        self.leaving = stars == 0 || self.low > LINGER || goal.is_none();
        let me = flat(self.at);
        self.post = goal.unwrap_or(self.post);
        let centre = seen.or(goal).unwrap_or(me);
        let mut want = if self.leaving {
            let away = if self.velocity.length() > 1.0 { self.velocity.normalize() } else { ahead(self.yaw) };
            away * CRUISE
        } else {
            self.angle += ORBIT.1 * dt;
            (centre + ahead(self.angle) * ORBIT.0 - me) * 0.6
        };
        want = want.clamp_length_max(CRUISE);
        self.velocity += (want - self.velocity).clamp_length_max(ACCEL * dt);
        let up = if self.leaving { ALTITUDE + 40.0 } else { ALTITUDE };
        self.at += Vec3::new(self.velocity.x, (up - self.at.y).clamp(-4.0, 4.0), self.velocity.y) * dt;
        let look = if self.leaving || me.distance(centre) > WORKS_WITHIN { self.velocity } else { centre - me };
        if look.length() > 0.5 {
            self.yaw = wrap(self.yaw + (wrap(yaw_of(look) - self.yaw)).clamp(-0.9 * dt, 0.9 * dt));
        }
        self.lit = !self.leaving && me.distance(centre) < WORKS_WITHIN;
        let spot = if seen.is_some() {
            centre
        } else {
            let t = self.angle / ORBIT.1 * SWEEP.1;
            centre + Vec2::new(t.sin(), (t * 0.71).cos()) * SWEEP.0
        };
        self.beam = if self.lit { self.beam + (spot - self.beam).clamp_length_max(SLEW * dt) } else { me };
        self.leaving && me.distance(self.post) > GONE
    }
    pub fn lights(&self, p: Vec2) -> bool {
        self.lit && p.distance(self.beam) <= BEAM_RADIUS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_circles_lights_the_suspect_and_leaves() {
        let (goal, dt) = (Vec2::new(50.0, -20.0), 1.0 / 30.0);
        let mut h = Heli::new(goal, 0.4);
        for _ in 0..30 * 40 {
            assert!(!h.step(dt, 5, Some(goal), Some(goal)));
        }
        assert!(h.lights(goal), "{h:?}");
        assert!((10.0..40.0).contains(&flat(h.at).distance(goal)) && (h.at.y - ALTITUDE).abs() < 1.0);
        let mut seconds = 0.0;
        while !h.step(dt, 0, None, None) {
            seconds += dt;
            assert!(seconds < 60.0);
        }
        assert!(!h.lit);
    }
}
