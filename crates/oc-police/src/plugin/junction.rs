//! A police car does not stay in a junction, nor where it shuts a street for everybody else. It stands there only while its officers have
//! the suspect right there; else somebody drives it on to the kerb of a street that leaves the junction, or further along the street, or
//! it is put there while nobody looks.

use super::{CarSeen, Case, Duty, Police, Unit, units, vacant};
use crate::{
    Plan,
    course::Stage,
    flat, force, park,
    roads::{Path, Roads},
};
use bevy::prelude::*;
use oc_city::collide::World as Solids;
use oc_contract::{Body, Keeper};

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
/// Whoever shuts a street drives on along it if there is so much of it left. And how often it is looked at whether it is shut.
const ALONG: f32 = 25.0;
const LOOKS: f64 = 0.5;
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
    /// When it was last looked at whether it shuts the street, and whether it did.
    shut: Option<(f64, bool)>,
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
    /// Whether it `shuts` the street, looked at now and then.
    pub fn shuts(&mut self, p: &Police, me: Entity, duty: Duty, car: &Plan, now: f64) -> bool {
        match self.shut {
            Some((at, shut)) if now - at < LOOKS => shut,
            _ => {
                let shut = shuts(p, me, duty, car);
                self.shut = Some((now, shut));
                shut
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

/// Whether a crew that has to do with somebody else than the player shuts the street with its car. Who is at the wheel of another car
/// does not count, they drive on. A car that somebody is led to already stays where it is.
pub fn shuts(p: &Police, me: Entity, duty: Duty, car: &Plan) -> bool {
    let waited_for = |who: Entity| {
        let course = p.cases.iter().find(|c| c.who == who).and_then(|c| c.course.as_ref());
        course.is_some_and(|c| c.car == me && matches!(c.stage, Stage::Led | Stage::Loads))
    };
    match duty {
        Duty::Case(_) => {}
        Duty::Fetch(who) if !waited_for(who) => {}
        _ => return false,
    }
    let stands = |c: &&CarSeen| c.who != me && c.velocity.length() < 0.5 && c.plan.at.distance(car.at) < units::FURTHER_OUT;
    let driven = |c: &CarSeen| c.keeper == Keeper::Civilian || c.keeper != Keeper::Police && p.folk.iter().any(|f| f.car == Some(c.who));
    let standing = p.cars.iter().filter(stands).map(|c| park::Stands { car: c.plan, stays: !driven(c) });
    let standing = standing.collect::<Vec<_>>();
    let shut = park::shuts(car, &p.roads.around(car.at, park::ROAD), &standing);
    if shut {
        let who = |c: &CarSeen| {
            format!(
                "{:?} at {:.1} yaw {:.2} empty {} the player's {}",
                c.keeper,
                c.plan.at,
                c.plan.yaw,
                c.empty,
                p.mark.as_ref().is_some_and(|m| m.car == Some(c.who))
            )
        };
        let near = p.cars.iter().filter(stands).filter(|c| !driven(c) && c.plan.at.distance(car.at) < 26.0);
        info!(
            "PROBE SHUT {me:?} {duty:?} at {:.1} yaw {:.2}: {} | {:?}",
            car.at,
            car.yaw,
            park::told(car, &p.roads.around(car.at, park::ROAD), &standing),
            near.map(who).collect::<Vec<_>>()
        );
    }
    shut
}

/// Counts how long the car has stood in a junction for nothing, also when it backs off and comes forward again in between. Or where it
/// `shuts` a street.
pub fn watch(p: &Police, unit: &mut Unit, car: &Plan, shuts: bool, now: f64, dt: f32) {
    if unit.speed.abs() < 1.0 {
        let idle = (shuts || unit.stand.inside(&p.roads, car)) && !fights(p, unit.duty, car.at, SCENE, now);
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
    let into = |lane: &Path| lane.sample(INTO.min(lane.length() - 1.0)).0;
    let mut ways: Vec<Vec2> = exits(p, me, &car).into_iter().map(into).collect();
    if !unit.stand.inside(&p.roads, &car) {
        // It is in the street, which goes on.
        let mine = p.roads.nearest(car.at, Some(car.yaw), true).map(|l| (&p.roads.edges[l.edge].path, l.s));
        let on = mine.filter(|(lane, s)| lane.length() - s > ALONG);
        ways.splice(0..0, on.map(|(lane, s)| lane.sample((s + INTO).min(lane.length() - 1.0)).0));
    }
    let mut street = None;
    for i in 0..ways.len().min(3) {
        let to = ways[(unit.stand.tries + i) % ways.len()];
        let Some(way) = p.roads.way(car.at, car.yaw, to) else { continue };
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

/// Whether it has got out of the junction and stands, and does not shut a street there.
pub fn is_out(p: &Police, unit: &mut Unit, car: &Plan, shuts: bool) -> bool {
    !shuts && unit.speed.abs() < 0.6 && unit.go.path.length() > 0.0 && {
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
