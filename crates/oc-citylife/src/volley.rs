//! Beach volleyball, two against two, as a play that goes on by itself: where the ball is and who goes for it follow from the time
//! alone. Places are in the court's frame: the net along x at z 0.

use crate::hours::share;
use glam::{Vec2, Vec3};

/// Seconds from one touch to the next.
pub const TOUCH: f32 = 1.45;
const GRAVITY: f32 = 9.81;
/// The top of the net.
pub const NET: f32 = 2.3;
/// Where the four stand when nothing happens: 0 and 1 on the side of -z, 2 and 3 on the other.
pub const HOMES: [Vec2; 4] = [Vec2::new(-1.9, -4.6), Vec2::new(1.9, -3.0), Vec2::new(1.9, 4.6), Vec2::new(-1.9, 3.0)];

/// Who has the touch number `k`: a side takes the ball low, the partner plays it back over the net.
pub fn player(k: u64) -> usize {
    (k % 4) as usize
}

/// Where that touch happens.
pub fn touch(k: u64) -> Vec3 {
    let home = HOMES[player(k)];
    let off = |salt: u64| share(&[41, k, salt]) * 2.0 - 1.0;
    let height = if k.is_multiple_of(2) { 1.15 } else { 2.15 };
    Vec3::new(home.x + off(1) * 1.4, height, home.y + off(2) * 1.1)
}

/// The number of the touch before this moment, and how long ago it was.
fn last(seconds: f64) -> (u64, f32) {
    let k = (seconds.max(0.0) / TOUCH as f64).floor();
    (k as u64, (seconds.max(0.0) - k * TOUCH as f64) as f32)
}

pub fn ball(seconds: f64) -> Vec3 {
    let (k, t) = last(seconds);
    touch(k).lerp(touch(k + 1), t / TOUCH) + Vec3::Y * (0.5 * GRAVITY * t * (TOUCH - t))
}

/// Where a player should be now.
pub fn place(who: usize, seconds: f64) -> Vec2 {
    let k = last(seconds).0;
    let mine = |k: u64| player(k) == who;
    // Whoever has the next touch, or the one after it, is already on the way.
    let next = (k + 1..k + 3).find(|k| mine(*k)).map(touch);
    next.map_or(HOMES[who], |p| Vec2::new(p.x, p.z))
}

/// The arms are up: 1 at the moment of the touch.
pub fn arms(who: usize, seconds: f64) -> f32 {
    let (k, t) = last(seconds);
    let near = |k: u64, away: f32| if player(k) == who { (1.0 - away / 0.35).max(0.0) } else { 0.0 };
    near(k, t).max(near(k + 1, TOUCH - t))
}
