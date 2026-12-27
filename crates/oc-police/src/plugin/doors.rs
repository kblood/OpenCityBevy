//! Behind the open door of their own car: from three stars on nobody walks up to a suspect who may shoot. The crew crouches there,
//! comes up to fire and goes down again.

use super::{Cop, Police};
use crate::{Plan, ahead, fire, flat, nav, right, wants::Shield};
use bevy::prelude::*;
use oc_city::collide::World as Solids;

/// From this many stars on.
pub const STARS: u8 = 3;
/// A suspect who is nearer than this gets round the door anyway.
const NEAREST: f32 = 6.0;
/// So far from it they still go to a door, and from this near on they hold it.
const REACH: f32 = 9.0;
const HOLDS: f32 = 2.2;
/// At the place itself.
const THERE: f32 = 0.7;
/// Behind the middle of the door, and beside the body of the car.
const BACK: f32 = 0.6;
const BESIDE: f32 = 0.42;
/// Seconds from one time up to the next, and how many of them they are down.
const BEAT: (f64, f64) = (3.8, 1.5);

/// Seconds they stay there after they lost sight of the suspect.
pub const WAITS: f64 = 5.0;

/// The door that an officer uses as a shield.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Behind {
    pub car: Entity,
    /// 0 left, 1 right.
    pub side: usize,
    pub to: Vec2,
}

fn world(plan: &Plan, p: Vec2) -> Vec2 {
    plan.at + right(plan.yaw) * p.x + ahead(plan.yaw) * p.y
}

/// Where somebody stands behind this door, in the plan's own frame.
fn place(plan: &Plan, door: &Shield) -> Vec2 {
    let middle = (door.hinge + door.edge) / 2.0;
    Vec2::new(middle.x.signum() * middle.x.abs().max(plan.half.x + BESIDE), middle.y - BACK)
}

/// Whether the door is between `from` and `to`, all in the plan's own frame.
fn between(door: &Shield, from: Vec2, to: Vec2) -> bool {
    let (way, leaf, off) = (to - from, door.edge - door.hinge, door.hinge - from);
    let cross = way.perp_dot(leaf);
    if cross.abs() < 1e-4 {
        return false;
    }
    let (along, across) = (off.perp_dot(leaf) / cross, off.perp_dot(way) / cross);
    (0.0..1.0).contains(&along) && (0.1..=1.05).contains(&across)
}

/// The best door of a police car near `from` that has the suspect on its other side, and past whose car one can fire.
pub fn shield(p: &Police, solids: &Solids, me: Entity, feet: Vec3, cop: &Cop, threat: Vec3) -> Option<Behind> {
    let (from, there) = (flat(feet), flat(threat));
    let mut best: Option<(f32, Behind)> = None;
    for c in p.cars.iter().filter(|c| c.velocity.length() < 0.5 && !c.burns && c.plan.at.distance(from) < REACH + 3.0) {
        for (side, door) in c.doors.iter().enumerate().filter_map(|(i, d)| Some((i, d.as_ref()?))) {
            let spot = place(&c.plan, door);
            let to = world(&c.plan, spot);
            // Whoever is there already does not give it up for a step of the suspect.
            let stays = cop.behind.is_some_and(|b| (b.car, b.side) == (c.who, side));
            let far = to.distance(from) - if stays { 2.0 } else { 0.0 };
            let over = (Vec3::new(to.x, feet.y + 1.4, to.y), threat + Vec3::Y * 1.2);
            let mut others = p.folk.iter().filter(|f| f.who != me && !f.dead && f.car.is_none());
            if far < REACH
                && best.is_none_or(|b| far < b.0)
                && to.distance(there) > NEAREST
                && between(door, spot, c.plan.local(there))
                && !fire::stops(&c.plan, c.y, c.high, over.0, over.1)
                && others.all(|f| flat(f.at).distance(to) > 0.8)
                && nav::stands(solids, feet.y, to, &[])
            {
                best = Some((far, Behind { car: c.who, side, to }));
            }
        }
    }
    best.map(|b| b.1)
}

impl Behind {
    /// Their hand is on the door.
    pub fn holds(&self, at: Vec2) -> bool {
        self.to.distance(at) < HOLDS
    }
    pub fn there(&self, at: Vec2) -> bool {
        self.to.distance(at) < THERE
    }
}

/// Down behind it at this moment. The two of a crew take turns.
pub fn down(number: u32, now: f64) -> bool {
    (now + number as f64 * BEAT.0 / 2.0).rem_euclid(BEAT.0) < BEAT.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_door_shields_from_ahead_and_not_from_behind_or_the_side() {
        let car = Plan { at: Vec2::ZERO, yaw: 0.0, half: Vec2::new(0.95, 2.43) };
        for side in [-1.0, 1.0] {
            let door = Shield { hinge: Vec2::new(0.86 * side, 0.95), edge: Vec2::new(1.85 * side, 0.5) };
            let at = place(&car, &door);
            assert!(!car.holds(at, 0.3), "not in the car: {at}");
            let safe = |x: f32, y: f32| between(&door, at, Vec2::new(x * side, y));
            assert!(safe(1.4, 20.0) && safe(4.0, 20.0) && safe(-2.0, 20.0));
            assert!(!safe(1.4, -20.0) && !safe(20.0, 0.0) && !safe(-20.0, 0.0));
        }
    }

    #[test]
    fn a_crew_takes_turns_and_everybody_comes_up() {
        let share = |n: u32| (0..380).filter(|i| down(n, *i as f64 / 100.0)).count();
        assert!((140..160).contains(&share(0)) && (140..160).contains(&share(1)));
        assert!((0..380).all(|i| !(down(0, i as f64 / 100.0) && down(1, i as f64 / 100.0))));
    }
}
