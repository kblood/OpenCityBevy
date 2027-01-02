//! When a crossing may be walked.

use crate::streets::{Link, Streets};
#[cfg(feature = "game")]
use crate::wants::Opened;
use glam::Vec2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lamp {
    #[default]
    Stop,
    Walk,
    /// Flashing: finish crossing, do not start.
    Clear,
}

/// A car as a walker sees it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Car {
    pub id: u64,
    pub at: Vec2,
    pub way: Vec2,
    pub velocity: Vec2,
    /// Half width and half length.
    pub half: Vec2,
    /// The height of the roof: a van blocks a sight line, a car does not.
    pub roof: f32,
}
impl Car {
    /// As large as it is with its doors and its boot open. (The game only: its type is a Bevy component.)
    #[cfg(feature = "game")]
    pub fn opened(mut self, open: Opened) -> Car {
        self.at += crate::streets::right(self.way) * (open.right - open.left) / 2.0 - self.way * open.behind / 2.0;
        self.half += Vec2::new(open.right + open.left, open.behind) / 2.0;
        self
    }
    /// Ahead of the car's middle, and to its right.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let d = p - self.at;
        Vec2::new(d.dot(crate::streets::right(self.way)), d.dot(self.way))
    }
    /// Metres from its body to `p`, negative inside.
    pub fn gap(&self, p: Vec2) -> f32 {
        let q = self.local(p).abs() - self.half;
        q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0)
    }
}

/// The signals when no traffic runs them: each street in turn walks for 7 s, then has time to clear.
pub fn own_cycle(junction: u32, now: f64) -> [Lamp; 2] {
    const WALK: f64 = 7.0;
    const CLEAR: f64 = 20.0;
    const HALF: f64 = WALK + CLEAR + 2.0;
    let t = (now + junction as f64 * 11.0).rem_euclid(HALF * 2.0);
    let lamp = |t: f64| match t {
        t if (0.0..WALK).contains(&t) => Lamp::Walk,
        t if (WALK..WALK + CLEAR).contains(&t) => Lamp::Clear,
        _ => Lamp::Stop,
    };
    [lamp(t), lamp(t - HALF)]
}

/// Seconds until a car reaches the strip of a crossing ahead of a walker who stands `along` metres on it; none if it does not.
fn reaches(car: &Car, link: &Link, along: f32) -> Option<f32> {
    let speed = car.velocity.length();
    let (s, side) = link.place(car.at);
    let reach = car.half.y + 1.4;
    if speed < 0.6 {
        return (side.abs() < reach && s > along - 1.0 && s < link.length + 1.0).then_some(0.0);
    }
    let across = car.velocity.dot(crate::streets::right(link.way));
    if across.abs() < 0.3 {
        return (side.abs() < 1.5).then_some(0.0);
    }
    let t = (-side / across).max(0.0);
    let gone = side * across > 0.0 && side.abs() > reach;
    let meets = s + car.velocity.dot(link.way) * t;
    let first = ((side.abs() - reach) / across.abs()).max(0.0);
    (!gone && meets > along - 2.0 && meets < link.length + 2.0).then_some(first)
}

/// May somebody step out now? At a signal on `Walk`, unless a car plainly runs the light. Elsewhere when no car comes before
/// they are over; after a long wait they trust cars to brake.
pub fn may_cross(streets: &Streets, link: &Link, lamp: Option<Lamp>, cars: &[Car], pace: f32, waited: f32) -> bool {
    let Some(id) = link.crossing else { return true };
    let signalled = streets.crossings[id as usize].signalled;
    let need = match lamp {
        Some(Lamp::Walk) => 1.2,
        Some(_) => return false,
        None if signalled => return false,
        None if waited > 12.0 => 2.6,
        None => link.length / pace.max(0.5) + 1.0,
    };
    cars.iter().all(|c| {
        // A car that waits at a signal stands behind its line; only moving ones count there.
        lamp.is_some() && c.velocity.length() < 3.0 || reaches(c, link, 0.0).is_none_or(|t| t > need)
    })
}
