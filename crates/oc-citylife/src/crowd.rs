//! How many people there are and where, how they find their way, and who is seen by the player.

use glam::{Vec2, Vec3};
use oc_city::collide::World;

/// At most so many people of all places together, whatever goes on in the city.
pub const CAP: usize = 30;
/// And so many at one of them.
pub const AT_ONE: usize = 20;
/// Both for the low, the middle and the high quality. The first spots of a place are of those it cannot do without.
pub const LEVELS: [(usize, usize); 3] = [(18, 12), (CAP, AT_ONE), (40, 26)];
/// A place fills when the player is so near to its edge, and is given up beyond the second distance.
pub const NEAR: f32 = 145.0;
pub const FAR: f32 = 190.0;

/// Shares `cap` people out, `at_one` place that many at most: each ask is a place, the player's distance and how many it could take.
/// The nearest comes first.
pub fn shares(asks: &mut [(usize, f32, usize)], (cap, at_one): (usize, usize)) -> impl Iterator<Item = (usize, usize)> {
    asks.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut left = cap;
    asks.iter().map(move |(place, _, wants)| {
        let gets = (*wants).min(at_one).min(left);
        left -= gets;
        (*place, gets)
    })
}

/// Where the camera is, for deciding what nobody sees.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub at: Vec3,
    pub forward: Vec3,
}
impl Eye {
    /// Whether somebody who stands there can come or go without being noticed: too far off to tell, behind the camera, or
    /// behind something solid.
    pub fn misses(&self, solids: &World, feet: Vec3) -> bool {
        let to = feet - self.at;
        let flat = Vec2::new(to.x, to.z);
        if flat.length() > 140.0 {
            return true;
        }
        let ahead = Vec2::new(self.forward.x, self.forward.z).normalize_or_zero();
        if flat.length() > 4.0 && flat.normalize().dot(ahead) < 0.4 {
            return true;
        }
        [0.9, 1.7].into_iter().all(|height| {
            let to = to + Vec3::Y * height;
            let length = to.length().max(0.01);
            solids.sweep(self.at, to / length, length, 0.0) < length - 0.4
        })
    }
}

/// So far ahead they look for what stands in the way.
pub const LOOK: f32 = 1.7;

/// Whether somebody can walk so far that way: neither a counter nor what hangs at the height of the head is before them.
pub fn clear(solids: &World, feet: Vec3, way: Vec2, far: f32) -> bool {
    let ahead = Vec3::new(way.x, 0.0, way.y);
    [0.6, 1.4].into_iter().all(|height| solids.sweep(feet + Vec3::Y * height, ahead, far, 0.3) > far - 0.05)
}

/// Goes round things: the wanted direction if it is clear, else the nearest one that is. `side` remembers on which side somebody
/// passes, so that they do not turn back and forth. All shut: they stand.
pub fn steer(want: Vec2, side: &mut f32, clear: impl Fn(Vec2) -> bool) -> Vec2 {
    if want == Vec2::ZERO || clear(want) {
        // They forget it slowly, not at the first gap.
        *side *= 0.8;
        return want;
    }
    let first = if *side < 0.0 { -1.0 } else { 1.0 };
    for angle in [0.6f32, 1.2, 1.9] {
        for turn in [first, -first] {
            let way = Vec2::from_angle(angle * turn).rotate(want);
            if clear(way) {
                *side = turn;
                return way;
            }
        }
    }
    *side = -first;
    Vec2::ZERO
}

/// Notices who gets nowhere.
#[derive(Clone, Copy, Debug, Default)]
pub struct Progress {
    at: Vec2,
    since: f64,
    /// How often in a row.
    pub stuck: u8,
}
impl Progress {
    /// Seconds in which somebody who walks should have come a metre on.
    const PATIENCE: f64 = 3.0;

    pub fn update(&mut self, at: Vec2, now: f64) {
        if self.since == 0.0 || self.at.distance_squared(at) > 1.0 {
            *self = Progress { at, since: now, stuck: 0 };
        } else if now - self.since > Progress::PATIENCE {
            (self.at, self.since, self.stuck) = (at, now, self.stuck.saturating_add(1));
        }
    }
}
