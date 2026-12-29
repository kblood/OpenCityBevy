//! Steers a boat to a place in the bay: round pontoons, mole and headlands, off the shallows, and never faster than it can stop.

use crate::{
    berths::{Other, dodge},
    boat::{Boat, Helm, Model, ahead, turn_to},
    water::*,
};
use glam::Vec2;

/// On a boat with anybody but the player at the helm: go there. The bay only; on the lake it lies still. **Whoever owns the boat**
/// writes it, as often as they like; the pedals are then written here.
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sail {
    /// On land it means the water beside it.
    pub to: Vec2,
    /// Share of full throttle, 0 to 1.
    pub pace: f32,
    /// Lies still this many metres from there.
    pub stop: f32,
}

/// What reaches out from the western shore: from and to along the shore, and how far east. Nothing stands in the bay without
/// touching that shore, so farther east it is always open water.
type Cape = (f32, f32, f32);

fn capes(m: &Model) -> Vec<Cape> {
    let beach = DROP_X + (m.draught + 0.3 - DROP_DEPTH).max(0.0) / DROP_SLOPE;
    let half = PONTOON_HALF + 0.3;
    let pontoons = PONTOONS.iter().map(|z| (z - half, z + half, PONTOON[1] + 0.2));
    // The sand reaches a little way round the end of the mole, and the ferry's pier leads farther out from there.
    let pier = (MOLE - half, MOLE + half, FERRY_PIER + 0.2);
    pontoons.chain([pier, (f32::MIN, NORTH, EDGE), (NORTH, MOLE + 12.0, beach), (SOUTH, f32::MAX, EDGE)]).collect()
}

/// How far east the land reaches there.
fn shore(capes: &[Cape], z: f32, margin: f32) -> f32 {
    capes.iter().filter(|c| c.0 - margin <= z && z <= c.1 + margin).map(|c| c.2).fold(QUAY, f32::max)
}

/// Open water ahead, up to 60 m, whichever way the boat turns out to go.
fn room(boat: &Boat, m: &Model, capes: &[Cape]) -> f32 {
    let here = flat(boat.at);
    let inside = |p: Vec2| shore(capes, p.y, 0.0) + m.half().x + 0.5 - p.x;
    // From where it is too shallow already every way out is good.
    let now = inside(here).max(0.0) + 0.01;
    let v = flat(boat.velocity);
    let fast = v.length() > 3.0;
    let ways = [Some(ahead(boat.yaw)), fast.then(|| v.normalize()), fast.then(|| ahead(boat.yaw + boat.turn * 0.8))];
    ways.into_iter().flatten().fold(60.0, |free, way| {
        let blocked = |k: &i32| inside(here + way * (*k as f32 * 3.0)) > now;
        (1..=20).find(blocked).map_or(free, |k| free.min((k - 1) as f32 * 3.0))
    })
}

pub fn pilot(sail: &Sail, boat: &Boat, m: &Model, others: &[Other]) -> Helm {
    let rest = Helm { brake: true, ..Default::default() };
    let here = flat(boat.at);
    if still(here) != Some(SEA) {
        return rest;
    }
    let capes = capes(m);
    let half = m.half();
    let clear = half.x + 3.0;
    let z = sail.to.y.clamp(20.0 - FAR.y, FAR.y - 20.0);
    let goal = Vec2::new(sail.to.x.max(shore(&capes, z, half.x) + clear).min(FAR.x - 20.0), z);
    let left_over = goal.distance(here) - sail.stop;
    // Lying at anchor it does not follow every step.
    let slack = if boat.tied.is_some() { 6.0 } else { 0.0 };
    if left_over < slack {
        return rest;
    }

    // Along a shore on one side the shortest way goes by the corner that reaches farthest out, seen from here.
    let out = |p: Vec2| (p.x - here.x) / (p.y - here.y).abs().max(0.5);
    let (low, high) = (here.y.min(goal.y), here.y.max(goal.y));
    let between = capes.iter().filter(|c| c.1 >= low && c.0 <= high);
    let corners = between.flat_map(|c| [c.0 - clear, c.1 + clear].map(|z| Vec2::new(c.2 + clear, z.clamp(low, high))));
    let next = corners.fold(goal, |best, p| if out(p) > out(best) + 1e-6 { p } else { best });

    // Who is at the goal is what it stops for, and who lies still beyond it is not in the way.
    let (there, far) = (sail.stop.max(6.0), here.distance(goal));
    let beyond = |o: &Other| o.1.length() < 0.5 && o.0.distance(here) > far;
    let others: Vec<Other> = others.iter().filter(|o| o.0.distance(sail.to) > there && !beyond(o)).copied().collect();
    let (way, slow) = dodge((next - here).normalize_or(ahead(boat.yaw)), boat, m, &others);
    let off = turn_to(boat.yaw, way.x.atan2(way.y));
    let free = (room(boat, m, &capes) - half.z - 1.0).max(0.0);
    let speed = boat.speed();
    let enough = if speed < -0.2 { 9.0 } else { 1.5 };
    if off.abs() > 0.4 && free < enough {
        // Bow against the quay: back out, the stern swings the other way.
        return Helm { drive: -0.6, steer: -off.signum(), brake: false };
    }
    let mut want = (sail.pace * m.top_speed * slow * (1.0 - 0.45 * off.abs().min(1.0))).min(free * 0.7 + 0.3);
    if next == goal {
        want = want.min(left_over * 0.6 + 0.8);
    }
    let brake = speed > want + 1.5;
    // Close to a wall a sharp turn would swing the stern into it.
    let most = if here.x < shore(&capes, here.y, half.z) + half.z { 0.25 } else { 1.0 };
    let steer = (off * 1.6 - boat.turn * 0.8).clamp(-most, most);
    Helm { drive: if brake { 0.0 } else { want / m.top_speed }, steer, brake }
}
