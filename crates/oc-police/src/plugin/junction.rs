//! A police car does not stay in a junction. It stands there only while its officers have the suspect right there; else somebody drives
//! it on to the kerb of a street that leaves it, or it is put there while nobody looks.

use super::{Case, Duty, Police, Unit, units, vacant};
use crate::{
    Plan, flat, force, park,
    roads::{Path, Roads},
};
use bevy::prelude::*;
use oc_city::collide::World as Solids;
use oc_contract::Body;

/// The suspect is this near to a car that may stay for them, and this near to an officer who does not leave them to drive a car.
pub const SCENE: f32 = 34.0;
pub const BUSY: f32 = 25.0;
/// Seconds in a junction until a car leaves that stopped there, that others hold up on a call, on its way to somebody the police see,
/// and on its round, where it waits in a queue for a while like everybody else, but does not shut the crossing for a whole jam.
pub const STOPPED: f32 = 3.0;
pub const HELD_UP: f32 = 10.0;
pub const IN_CHASE: f32 = 20.0;
pub const QUEUES: f32 = 15.0;
/// Seconds until it is put aside if nobody sees it, and the way to the player for that.
pub const TOO_LONG: f32 = 15.0;
const AWAY: f32 = 25.0;
/// Seconds until it tries another street.
const ANOTHER: f64 = 8.0;
/// A crew that has to get out does so after that long, wherever it is.
pub const NO_WAY: f64 = 15.0;
/// Streets that begin this near, and how far into them it goes at most.
const EXITS: f32 = 35.0;
const INTO: f32 = 60.0;
/// The first places it looks at are not further in than this, then this.
const FIRST: [f32; 2] = [32.0, 46.0];
pub const PACE: f32 = 9.0;

/// The car as seen from above.
pub fn outline(body: &Body) -> Plan {
    Plan { at: flat(body.at), yaw: body.yaw, half: Vec2::new(body.half.x, body.half.z) }
}

/// On a unit: whether it stands in a junction, and what it does about that.
#[derive(Default)]
pub struct Stand {
    /// Seconds it has stood in the junction for no good reason.
    pub seconds: f32,
    /// Since when it is on its way out of there.
    pub leaves: Option<f64>,
    tries: usize,
    /// When it chose its way out.
    chose: f64,
    look_at: f64,
    /// Where it was last looked at, and whether that was in a junction.
    seen: Option<(Vec2, bool)>,
}
impl Stand {
    pub fn inside(&mut self, roads: &Roads, car: &Plan) -> bool {
        match self.seen {
            Some((at, inside)) if at.distance(car.at) < 0.3 => inside,
            _ => {
                let inside = roads.junction(car);
                self.seen = Some((car.at, inside));
                inside
            }
        }
    }
}

/// Whether the suspect of these officers is known to be within `reach`.
pub fn fights(p: &Police, duty: Duty, at: Vec2, reach: f32, now: f64) -> bool {
    match duty {
        Duty::Case(who) => {
            // Somebody who is only talked to, or walks along in handcuffs, leaves time to move the car.
            let hot = |c: &&Case| c.course.as_ref().map_or(c.deed.crime() && now - c.seen_at < 1.0, |k| k.stage.hot());
            p.cases.iter().find(|c| c.who == who).filter(hot).is_some_and(|c| flat(c.at).distance(at) < reach)
        }
        Duty::Respond | Duty::Stop | Duty::Leave => {
            let known = p.level.identified() || duty == Duty::Stop || p.arrest.is_some() || p.busted.is_some();
            known && p.mark.as_ref().is_some_and(|m| flat(m.at).distance(at) < reach)
        }
        _ => false,
    }
}

/// Counts how long the car has stood in a junction for nothing, also when it backs off and comes forward again in between.
pub fn watch(p: &Police, unit: &mut Unit, car: &Plan, now: f64, dt: f32) {
    if unit.speed.abs() < 1.0 {
        let idle = unit.stand.inside(&p.roads, car) && !fights(p, unit.duty, car.at, SCENE, now);
        unit.stand.seconds = if idle { unit.stand.seconds + dt } else { 0.0 };
    } else if unit.speed > 4.0 && unit.stand.seconds > 0.0 && !unit.stand.inside(&p.roads, car) {
        unit.stand.seconds = 0.0;
    }
}

pub fn leave(unit: &mut Unit, now: f64) {
    let stand = &mut unit.stand;
    (stand.leaves, stand.tries, stand.chose, stand.look_at) = (Some(now), 0, f64::NEG_INFINITY, now);
}

/// The streets that leave the junction, the easiest first: near, straight ahead, and with nobody standing in them.
fn exits<'a>(p: &'a Police, me: Entity, car: &Plan) -> Vec<&'a Path> {
    let nose = crate::ahead(car.yaw);
    let near = p.roads.edges.iter().filter(|e| e.lane && e.path.points()[0].distance(car.at) < EXITS);
    let ease = |lane: &Path| {
        let to = lane.sample(FIRST[0]).0 - car.at;
        let full = p.cars.iter().filter(|c| c.who != me && c.velocity.length() < 1.0).filter(|c| {
            let (s, off) = lane.nearest(c.plan.at);
            off < 2.0 && s < FIRST[1]
        });
        to.length() + 15.0 * (1.0 - to.normalize_or(nose).dot(nose)) + 12.0 * full.count() as f32
    };
    let mut ways: Vec<(f32, &Path)> = near.map(|e| (ease(&e.path), &e.path)).collect();
    ways.sort_by(|a, b| a.0.total_cmp(&b.0));
    ways.into_iter().map(|w| w.1).collect()
}

/// Sets the car on its way out of the junction, and on another one when that did not work for a while.
pub fn drive_out(p: &Police, solids: &Solids, me: Entity, body: &Body, unit: &mut Unit, places: &[(Entity, Plan)], now: f64) {
    // On its way, or it has only just begun. Without any way at all it looks again soon.
    let goes = unit.go.path.length() > 0.0 && (unit.speed.abs() > 1.0 || now - unit.stand.chose < ANOTHER);
    let fails = unit.go.path.length() == 0.0 && now - unit.stand.chose < 1.0;
    if unit.go.backing() || unit.go.turning() || goes || fails {
        return;
    }
    let car = outline(body);
    let ways = exits(p, me, &car);
    let mut street = None;
    for i in 0..ways.len().min(3) {
        let lane = ways[(unit.stand.tries + i) % ways.len()];
        let Some(way) = p.roads.way(car.at, car.yaw, lane.sample(INTO.min(lane.length() - 1.0)).0) else { continue };
        let last = way.length() - 1.0;
        let look = |far: f32| units::place_on(p, solids, me, body, &way, (6.0, far.min(last)), places, |_| true);
        let place = FIRST.into_iter().chain([f32::INFINITY]).find_map(look);
        if place.is_some() {
            street = Some((way, place));
            break;
        }
        // Without room at a kerb the street itself is still better than the junction.
        street = street.or(Some((way, None)));
    }
    (unit.stand.tries, unit.stand.chose) = (unit.stand.tries + 1, now);
    if let Some((way, place)) = street {
        unit.go.set(way);
        unit.go.fresh();
        unit.park = place;
        unit.go.kerb = place.map(|q| (q.s, q.side));
    }
}

/// Whether it has got out of the junction and stands.
pub fn is_out(p: &Police, unit: &mut Unit, car: &Plan) -> bool {
    unit.speed.abs() < 0.6 && unit.go.path.length() > 0.0 && {
        let stands = unit.parked() || unit.go.left() < 4.0 || unit.go.tried();
        stands && !unit.stand.inside(&p.roads, car)
    }
}

/// A free place at the kerb near by for a car that stands in a junction, if nobody sees it go and come.
pub fn put_aside(
    p: &Police,
    solids: &Solids,
    me: Entity,
    body: &Body,
    unit: &mut Unit,
    (eye, forward): (Vec3, Vec3),
    places: &[(Entity, Plan)],
    now: f64,
) -> Option<Plan> {
    if unit.stand.seconds < TOO_LONG || now < unit.stand.look_at {
        return None;
    }
    unit.stand.look_at = now + 1.0;
    let car = outline(body);
    let mark = p.mark.as_ref()?;
    if mark.car == Some(me) || flat(mark.at).distance(car.at) < AWAY || force::in_picture(eye, forward, car.at, 240.0) {
        return None;
    }
    exits(p, me, &car).into_iter().find_map(|lane| {
        let lane = lane.beginning(INTO);
        let usable = |q: &Plan| vacant(&p.cars, solids, eye, forward, q.at, q.yaw);
        units::place_on(p, solids, me, body, &lane, (6.0, lane.length()), places, usable).map(|q: park::Place| q.car)
    })
}
