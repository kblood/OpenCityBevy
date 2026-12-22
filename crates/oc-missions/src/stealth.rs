//! Whether somebody notices the player: what they see in front of them, and running feet close by.

use crate::map::forward;
use glam::Vec2;

/// How the player moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pace {
    /// Crouched.
    Quiet,
    #[default]
    Walk,
    Run,
}

/// Faster than this on foot is running.
pub const RUNNING: f32 = 3.2;
const SEES: f32 = 17.0;
const SEES_QUIET: f32 = 8.0;
const HEARS: f32 = 7.0;
/// Cosine of half the angle in which somebody sees.
const FIELD: f32 = 0.45;
/// How fast a suspicion goes away, a second.
const FORGETS: f32 = 0.25;

/// How much surer they get in a second; at 1 in all they know. `clear` means nothing solid in between.
pub fn notices(eye: Vec2, yaw: f32, to: Vec2, pace: Pace, clear: bool) -> f32 {
    let off = eye.distance(to);
    let range = if pace == Pace::Quiet { SEES_QUIET } else { SEES };
    let ahead = forward(yaw).dot((to - eye).normalize_or_zero());
    let seen = clear && off < range && ahead > FIELD;
    // Behind their back a crouched player can come as near as they like.
    let heard = match pace {
        Pace::Quiet => false,
        Pace::Walk => clear && off < 2.0,
        Pace::Run => off < HEARS,
    };
    match (seen, heard) {
        (true, _) => 0.35 + 1.8 * (1.0 - off / range),
        (false, true) => 0.6,
        _ => 0.0,
    }
}

/// The suspicion after `dt`, with the rate of whoever sees best.
pub fn suspicion(now: f32, rate: f32, dt: f32) -> f32 {
    let rate = if rate > 0.0 { rate } else { -FORGETS };
    (now + rate * dt).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_backs_walls_and_crouching_hide_the_player() {
        let from = |z: f32, pace, clear| notices(Vec2::ZERO, 0.0, Vec2::new(0.0, z), pace, clear);
        assert!(from(4.0, Pace::Walk, true) > from(12.0, Pace::Walk, true));
        assert!(from(12.0, Pace::Walk, true) > 0.0 && from(12.0, Pace::Quiet, true) == 0.0);
        assert_eq!(from(20.0, Pace::Walk, true), 0.0);
        assert_eq!(from(4.0, Pace::Walk, false), 0.0);
        assert_eq!(from(-1.0, Pace::Quiet, true), 0.0);
        assert!(from(-1.0, Pace::Walk, true) > 0.0 && from(-5.0, Pace::Run, false) > 0.0);
        assert_eq!(suspicion(0.1, 0.0, 1.0), 0.0);
        assert_eq!(suspicion(0.9, 1.0, 1.0), 1.0);
    }
}
