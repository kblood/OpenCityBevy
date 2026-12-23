//! Cars that box in a fleeing driver, nudge them, and wait where they will come by.

use crate::{
    Plan,
    chase::{self, Nudge, Push, Side},
    drive::Order,
    flat, force, over_water,
    plugin::{Duty, Out, Police, Unit},
    yaw_of,
};
use bevy::prelude::*;
use oc_city::collide::World as Solids;
use oc_contract::{Body, Clock, Cue};

/// Seconds between two looks at who takes which side.
const LOOKS: f64 = 1.0;
/// Somebody follows this near, so others may go and wait; and those have to be this far off themselves.
const FOLLOWS: f32 = 60.0;
const AWAY: f32 = 60.0;
/// They wait for so long after the suspect was lost.
const WAITS: f64 = 25.0;
/// And for so long the others drive on the way the suspect went.
const GOES_ON: f64 = 14.0;

#[derive(Default)]
pub struct Pack {
    sides: Vec<(Entity, Side)>,
    shut: bool,
    push: bool,
    nudge: Nudge,
    posts: Vec<Vec2>,
    followed: bool,
    looked_at: f64,
    until: f64,
    /// Where a driver was last seen, how fast they went, and when; and where that must have brought them.
    went: Option<(Vec2, Vec2, f64)>,
    trail: Option<Vec2>,
}
impl Pack {
    /// Where to look now for a driver who has just got out of sight.
    pub fn trail(&self) -> Option<Vec2> {
        self.trail
    }
    /// Which side of the suspect this car takes, if any.
    pub fn side(&self, car: Entity) -> Option<Side> {
        self.sides.iter().find(|s| s.0 == car).map(|s| s.1)
    }
    /// Where this car waits for the suspect, instead of driving behind the others. `lost`: nobody sees them any more.
    pub fn post(&self, unit: &Unit, at: Vec2, suspect: Vec2, lost: bool) -> Option<Vec2> {
        if unit.out || self.posts.is_empty() || !(self.followed || lost) || at.distance(suspect) < AWAY {
            return None;
        }
        // Only where it can be before them.
        chase::post(unit.number, &self.posts).filter(|q| at.distance(*q) < suspect.distance(*q) * 1.2)
    }
}

/// Who takes which side, where the others wait, and whether it is time for a nudge.
pub fn pack(clock: Res<Clock>, mut police: ResMut<Police>, mut out: Out, units: Query<(Entity, &Body, &Unit)>) {
    let p = &mut *police;
    let now = clock.seconds;
    let stars = p.level.stars();
    if stars == 0 || p.busted.is_some() {
        p.tactics.pack = Pack::default();
        return;
    }
    let known = p.level.identified();
    let driven = p.mark.as_ref().filter(|m| known && !m.dead && m.drives()).and_then(|m| m.car);
    let suspect = driven.and_then(|c| p.car(c)).copied().filter(|c| c.velocity.length() > chase::ROLLS);
    // Among soldiers they are not the police's to stop.
    let suspect = suspect.filter(|c| !force::embattled(&p.fronts, c.plan.at));
    let lead = p.level.last_known().map(flat);
    let Some(suspect) = suspect else {
        let pack = &mut p.tactics.pack;
        // Somebody who was found again, or of whom there is other news since, is not where they would have been.
        pack.went = pack.went.filter(|w| !known && lead == Some(w.0) && now - w.2 < GOES_ON);
        match pack.went {
            None => pack.trail = None,
            Some((at, way, when)) if now >= pack.looked_at + LOOKS || now - when < 1.5 * f64::from(clock.dt) => {
                pack.looked_at = now;
                pack.trail = chase::onward(&p.roads, at, yaw_of(way), way.length() * ((now - when) as f32 + 1.0));
            }
            _ => {}
        }
        pack.sides.clear();
        (pack.push, pack.shut) = (false, false);
        if known || now > pack.until {
            pack.posts.clear();
        }
        return;
    };
    let (place, speed) = (suspect.plan.at, suspect.velocity.length());
    p.tactics.pack.went = lead.map(|at| (at, suspect.velocity, now));
    p.tactics.pack.trail = None;
    let way = suspect.velocity / speed;
    // Before and behind is where it drives, also for somebody who goes backwards.
    let moving = Plan { yaw: yaw_of(way), ..suspect.plan };
    if now >= p.tactics.pack.looked_at + LOOKS {
        let working = units.iter().filter(|(_, _, u)| u.duty == Duty::Respond && !u.out && u.crew.iter().any(|c| p.alive(*c)));
        let near: Vec<(Entity, Vec2)> =
            working.map(|(car, body, _)| (car, flat(body.at))).filter(|c| c.1.distance(place) < FOLLOWS).collect();
        let close: Vec<(Entity, Vec2)> = near.iter().copied().filter(|c| c.1.distance(place) < chase::NEAR).collect();
        let at: Vec<Vec2> = close.iter().map(|c| c.1).collect();
        let sides = chase::sides(stars, &moving, &at);
        let posts = if speed > 5.0 { chase::posts(&p.roads, place, moving.yaw) } else { vec![] };
        let pack = &mut p.tactics.pack;
        pack.looked_at = now;
        pack.followed = !near.is_empty();
        pack.sides.clear();
        pack.sides.extend(close.iter().zip(sides).filter_map(|(c, side)| Some((c.0, side?))));
        pack.shut = at.iter().filter(|q| q.distance(place) < 12.0 + chase::room(stars, speed)).count() >= 3;
        if !posts.is_empty() {
            pack.posts = posts;
        }
    }
    let behind = p.tactics.pack.sides.iter().find(|s| s.1 == Side::Behind).and_then(|s| p.car(s.0)).map(|c| c.plan);
    let (mut in_place, mut safe) = (false, false);
    if let Some(car) = behind.filter(|_| stars >= chase::NUDGE_FROM) {
        let q = moving.local(car.at);
        let long = suspect.plan.half.y + car.half.y;
        in_place = q.x.abs() < 1.6 && (-long - 6.0..0.5 - long).contains(&q.y);
        let folk = p.folk.iter().filter(|f| f.car.is_none() && !f.dead).map(|f| flat(f.at));
        safe = chase::safe(place, way, speed, over_water, folk);
    }
    let pack = &mut p.tactics.pack;
    pack.until = now + WAITS;
    let push = pack.nudge.step(now, stars, speed, in_place, safe);
    pack.push = push == Push::Go;
    if push == Push::Warn {
        out.threat("Stop the car, or we push you off the road!");
        if let Some((car, _)) = pack.sides.iter().find(|s| s.1 == Side::Behind) {
            out.voice(*car, Cue::LastWarning);
        }
    }
}

/// How a car near the suspect drives to its side. `None` leaves it on its own way: it has no side, or something is there.
pub fn box_in(p: &Police, solids: &Solids, car: Entity, body: &Body, unit: &Unit) -> Option<Order> {
    let pack = &p.tactics.pack;
    let side = pack.side(car)?;
    let target = p.mark.as_ref()?.car?;
    let (suspect, me) = (p.car(target)?, p.car(car)?.plan);
    // Whoever comes towards it passes first, and then it turns round with a look at what stands there.
    if crate::ahead(me.yaw).dot(suspect.velocity) < -0.4 * suspect.velocity.length() {
        return None;
    }
    let push = pack.push && side == Side::Behind;
    let shut = pack.shut.then(|| chase::room(p.level.stars(), suspect.velocity.length()));
    let order = chase::steer(side, &me, unit.speed, &suspect.plan, suspect.velocity, push, shut);
    // Water, walls, people and everybody else's cars come first.
    let reach = me.half.y + (unit.speed.abs() * 0.8).clamp(3.0, 14.0);
    let mut d = me.half.y + 0.5;
    while d < reach {
        let q = me.at + crate::ahead(me.yaw + order.curve * d * 0.5) * d;
        let taken = p.cars.iter().any(|c| c.who != car && c.who != target && c.plan.at.distance(q) < 6.0 && c.plan.holds(q, 0.9));
        let folk = p.folk.iter().any(|f| f.car.is_none() && !f.dead && flat(f.at).distance_squared(q) < 2.6);
        if over_water(q) || taken || folk || solids.slide(q, 0.95, body.at.y + 0.4, body.at.y + 1.4).1.is_some() {
            return None;
        }
        d += 2.4;
    }
    Some(order)
}
