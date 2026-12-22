//! Help with aiming: a shot that passes close bends to its target, and with a pad the view is drawn to it.

use glam::Vec3;

/// The player's help, from the settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Help {
    /// Bends shots that pass near somebody, 0 to 1. 0 turns it off.
    pub magnet: f32,
    /// Draws the view to a target while aiming, 0 to 1. Meant for a pad.
    pub pull: f32,
}

/// How far off a shot may pass and still be bent, in metres at the target and in radians.
const BEND_WIDTH: f32 = 0.45;
const BEND_MOST: f32 = 0.045;
const PULL_CONE: f32 = 0.12;

/// The angle between the aim and `at`, and how far away it is.
fn off(eye: Vec3, way: Vec3, at: Vec3) -> (f32, f32) {
    let to = at - eye;
    (way.angle_between(to), to.length())
}

/// The one nearest to the line of aim inside the cone, by index.
pub fn pick(eye: Vec3, way: Vec3, range: f32, cone: f32, chests: &[Vec3]) -> Option<usize> {
    let mut best: Option<(f32, usize)> = None;
    for (i, at) in chests.iter().enumerate() {
        let (angle, distance) = off(eye, way, *at);
        if distance > 0.5 && distance < range && angle < cone && best.is_none_or(|b| angle < b.0) {
            best = Some((angle, i));
        }
    }
    best.map(|b| b.1)
}

/// The aim, bent towards the one it nearly hits.
pub fn bend(eye: Vec3, way: Vec3, range: f32, help: Help, chests: &[Vec3]) -> Vec3 {
    if help.magnet <= 0.0 {
        return way;
    }
    let Some(at) = pick(eye, way, range, BEND_MOST, chests).map(|i| chests[i]) else { return way };
    let (angle, distance) = off(eye, way, at);
    if angle * distance > BEND_WIDTH {
        return way;
    }
    way.lerp((at - eye) / distance, help.magnet.min(1.0)).normalize_or(way)
}

/// How far to turn the view this frame (yaw, pitch): faster the nearer it is to the target already, never past it.
pub fn pull(eye: Vec3, way: Vec3, range: f32, help: Help, chests: &[Vec3], dt: f32) -> (f32, f32) {
    if help.pull <= 0.0 {
        return (0.0, 0.0);
    }
    let Some(i) = pick(eye, way, range, PULL_CONE, chests) else { return (0.0, 0.0) };
    let to = chests[i] - eye;
    let angles = |v: Vec3| (v.x.atan2(v.z), v.y.atan2(v.x.hypot(v.z)));
    let ((yaw, pitch), (wanted_yaw, wanted_pitch)) = (angles(way), angles(to));
    let turn = (wanted_yaw - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let rate = (5.0 * help.pull.min(1.0) * dt).min(1.0);
    (turn * rate, (wanted_pitch - pitch) * rate * 0.6)
}

/// How fast the view may still turn while it is on somebody, 1 for as fast as ever: a pad stops on people more easily so.
pub fn drag(eye: Vec3, way: Vec3, range: f32, help: Help, chests: &[Vec3]) -> f32 {
    const CONE: f32 = 0.06;
    if help.pull <= 0.0 {
        return 1.0;
    }
    let Some(i) = pick(eye, way, range, CONE, chests) else { return 1.0 };
    1.0 - 0.75 * help.pull.min(1.0) * (1.0 - off(eye, way, chests[i]).0 / CONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_near_miss_is_bent_and_only_when_asked() {
        let (eye, at) = (Vec3::Y * 1.6, [Vec3::new(0.3, 1.4, 20.0), Vec3::new(8.0, 1.2, 20.0)]);
        let help = Help { magnet: 1.0, pull: 1.0 };
        let miss = |way: Vec3| way.angle_between(at[0] - eye);
        assert!(miss(bend(eye, Vec3::Z, 60.0, help, &at)) < 1e-3);
        assert_eq!(bend(eye, Vec3::Z, 60.0, Help { magnet: 0.0, ..help }, &at), Vec3::Z);
        assert_eq!(bend(eye, Vec3::Z, 10.0, help, &at), Vec3::Z, "out of range");
        let wide = Vec3::new(0.1, 0.0, 1.0).normalize();
        assert_eq!(bend(eye, wide, 60.0, help, &at), wide, "a real miss stays a miss");
        let (yaw, pitch) = pull(eye, Vec3::Z, 60.0, help, &at, 0.02);
        assert!(yaw > 0.0 && yaw < 0.015 && pitch < 0.0);
        assert_eq!(pull(eye, Vec3::Z, 60.0, Help { pull: 0.0, ..help }, &at, 0.02), (0.0, 0.0));
    }

    #[test]
    fn the_view_turns_slower_on_somebody_and_only_with_a_pad() {
        let (eye, at) = (Vec3::Y * 1.2, [Vec3::new(0.0, 1.2, 15.0)]);
        let pad = Help { magnet: 0.35, pull: 0.6 };
        let on = drag(eye, Vec3::Z, 60.0, pad, &at);
        let beside = drag(eye, Vec3::new(0.03, 0.0, 1.0).normalize(), 60.0, pad, &at);
        assert!((0.5..0.6).contains(&on) && on < beside && beside < 1.0, "{on} {beside}");
        assert_eq!(drag(eye, Vec3::X, 60.0, pad, &at), 1.0);
        assert_eq!(drag(eye, Vec3::Z, 60.0, Help { pull: 0.0, ..pad }, &at), 1.0);
    }
}
