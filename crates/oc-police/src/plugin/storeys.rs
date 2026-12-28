//! Up and down after the suspect: who fled into a lift, or stands on a roof that a lift goes to, is followed there. Some of the
//! officers ride, the others stay in the street. They call it, step in, wait until its door shuts, and step out on the other storey.
//! Out of sight they look on one storey after the other, and when it is over they come down to their car again.

use super::{Cop, Duty, Police, Unit, officers};
use crate::{
    Plan, flat, officer, right,
    wants::{Lift, Lifts, Rides, Stop},
    yaw_of,
};
use bevy::prelude::*;
use oc_city::collide::World as Solids;
use oc_contract::{Body, Clock, Dead, Seated, Walk};

/// So many are upstairs at once, and a cabin holds them all.
const RIDERS: usize = 4;
/// Somebody is on the storey of a stop when they are no higher or lower than this, and this near to its lift.
const STOREY: f32 = 1.6;
const REACH: f32 = 45.0;
/// From the street they go for the lift when they are this near to it.
const FROM_STREET: f32 = 30.0;
/// Who was last seen this near to a cabin may be in it.
const VANISHED: f32 = 9.0;
/// Seconds they look round on a storey.
const LOOKS: f64 = 14.0;
/// Half the inside of a cabin.
const HALF: f32 = 0.88;

#[derive(Default)]
pub struct Storeys {
    lifts: Vec<Lift>,
    /// Where they saw the suspect last: the lift and its stop.
    known: Option<(usize, usize)>,
    /// How many storeys they have looked at since, and since when somebody is on this one.
    turn: usize,
    /// Where the lamps over the door said that it went with them.
    shown: Option<usize>,
    there: Option<f64>,
    /// Where they want to be now.
    pub wants: Option<(usize, usize)>,
    /// Cars whose officers are on the way with a lift: nobody calls them back meanwhile.
    pub busy: Vec<Entity>,
}

fn within(stop: &Stop, at: Vec3) -> bool {
    let off = at - stop.cabin;
    off.x.abs() < HALF && off.z.abs() < HALF && (-0.4..2.4).contains(&off.y)
}
/// The stop of this lift on whose storey a place is.
fn storey(lift: &Lift, at: Vec3, reach: f32) -> Option<usize> {
    lift.stops.iter().position(|s| (s.cabin.y - at.y).abs() < STOREY && flat(s.cabin).distance(flat(at)) < reach)
}
/// The nearest lift with a stop there.
fn near(lifts: &[Lift], at: Vec3, reach: f32) -> Option<(usize, usize)> {
    let all = lifts.iter().enumerate().filter_map(|(i, l)| storey(l, at, reach).map(|k| (i, k)));
    let far = |c: &(usize, usize)| flat(lifts[c.0].stops[c.1].cabin).distance_squared(flat(at));
    all.min_by(|a, b| far(a).total_cmp(&far(b)))
}
/// The storey they look at in this turn: first the one the lift went to, then the one where they saw them, then the others from the
/// lowest up. The street is watched by those who stay there, so nobody comes down only to look.
fn sought(known: usize, shown: Option<usize>, stops: usize, turn: usize) -> usize {
    let first = shown.filter(|s| *s != known);
    let rest = (0..stops).filter(|k| *k != known && Some(*k) != first);
    let mut all: Vec<usize> = first.into_iter().chain([known]).chain(rest).collect();
    let head = all[0];
    all.retain(|k| *k > 0 || head == 0);
    all[turn % all.len()]
}

impl Storeys {
    /// In a cabin whose door is shut: it goes, or opens in a moment. Says where its door is.
    pub fn shut_in(&self, at: Vec3) -> Option<Vec2> {
        let inside = |l: &Lift| l.stops.iter().position(|s| within(s, at)).filter(|k| l.open != Some(*k)).map(|k| flat(l.stops[k].before));
        self.lifts.iter().find_map(inside)
    }
    fn step(&mut self, seen: Option<Vec3>, lead: Option<Vec3>, cops: &[Vec3], ridden: bool, now: f64) {
        let known = match (seen, lead) {
            (Some(at), _) => near(&self.lifts, at, REACH),
            // From the street they may have gone up, but only who was near the lift.
            (_, Some(at)) => {
                near(&self.lifts, at, REACH).filter(|(i, k)| *k > 0 || flat(self.lifts[*i].stops[0].cabin).distance(flat(at)) < VANISHED)
            }
            _ => None,
        };
        if known != self.known || seen.is_some() {
            (self.known, self.turn, self.there, self.shown) = (known, 0, None, None);
        }
        if let (Some((i, k)), Some(at), false) = (known, lead, ridden || seen.is_some()) {
            // Nobody but the suspect has called it yet.
            let lift = &self.lifts[i];
            if self.turn == 0 && flat(lift.stops[k].cabin).distance(flat(at)) < VANISHED {
                self.shown = Some(lift.at);
            }
        }
        let wants = known.map(|(i, k)| (i, sought(k, self.shown, self.lifts[i].stops.len(), self.turn)));
        if wants != self.wants {
            // Another storey, and they begin anew.
            (self.wants, self.there) = (wants, None);
        }
        if let Some((i, k)) = self.wants
            && seen.is_none()
        {
            let here = cops.iter().any(|at| storey(&self.lifts[i], *at, REACH) == Some(k));
            self.there = self.there.or(here.then_some(now));
            if self.there.is_some_and(|t| now - t > LOOKS) {
                (self.turn, self.there) = (self.turn + 1, None);
            }
        }
    }
}

type Cops<'w, 's> = Query<'w, 's, (Entity, &'static Body, &'static mut Cop, Option<&'static Seated>, Option<&'static Rides>, Has<Dead>)>;

/// Who rides, and where to.
pub fn plan(mut commands: Commands, clock: Res<Clock>, lifts: Res<Lifts>, mut police: ResMut<Police>, units: Query<&Unit>, mut cops: Cops) {
    let p = &mut *police;
    let now = clock.seconds;
    if lifts.0.is_empty() {
        return;
    }
    if lifts.is_changed() {
        p.storeys.lifts.clone_from(&lifts.0);
    }
    let hunted = p.level.stars() > 0 && p.busted.is_none();
    let mark = p.mark.as_ref().filter(|m| hunted && !m.dead);
    let seen = mark.filter(|m| p.level.identified() && m.car.is_none() && !m.flies).map(|m| m.at);
    let lead = p.level.last_known().filter(|_| hunted && !p.level.identified());
    let feet: Vec<Vec3> = cops.iter().filter(|c| c.3.is_none() && !c.5).map(|c| c.1.at).collect();
    p.storeys.step(seen, lead, &feet, cops.iter().any(|c| c.4.is_some()), now);
    let wants = p.storeys.wants;
    let lifts = &p.storeys.lifts;
    // From where to where each would ride, and how far it is to the lift.
    let mut up: Vec<(f32, Entity, Rides)> = Vec::new();
    let mut rides: Vec<(Entity, Rides)> = Vec::new();
    let mut upstairs = 0;
    for (who, body, cop, seated, had, dead) in &cops {
        // With the suspect in cuffs everybody stays where they are.
        if dead || seated.is_some() || p.busted.is_some() || p.arrest.is_some_and(|a| a.by == who) || p.engaged(who) || p.contact(who) {
            continue;
        }
        let unit = units.get(cop.unit).ok();
        let hunts = unit.is_none_or(|u| u.duty == Duty::Lost || u.duty == Duty::Respond && u.out) && cop.post.is_none();
        let to = wants.filter(|_| hunts);
        let here = to.and_then(|(i, k)| storey(&lifts[i], body.at, REACH).map(|from| (i, from, k)));
        match here {
            Some((lift, from, to)) if from != to && to > 0 => {
                let far = flat(lifts[lift].stops[from].before).distance(flat(body.at));
                // Whoever is on the way stays the one who goes.
                let far = if from > 0 { -2.0 } else { far - if had.is_some() { 100.0 } else { 0.0 } };
                if far < FROM_STREET {
                    up.push((far, who, Rides { lift, from, to }));
                }
            }
            Some((lift, from, to)) if from != to => rides.push((who, Rides { lift, from, to })),
            Some((_, from, _)) => upstairs += usize::from(from > 0),
            // Nothing to look for up here.
            None => {
                if let Some((lift, from)) = near(lifts, body.at, REACH).filter(|n| n.1 > 0) {
                    rides.push((who, Rides { lift, from, to: 0 }));
                }
            }
        }
    }
    up.sort_by(|a, b| a.0.total_cmp(&b.0));
    rides.extend(up.into_iter().take(RIDERS.saturating_sub(upstairs)).map(|u| (u.1, u.2)));
    // They fill the cabin from the back: who is in keeps their corner, and the next takes the first that is free.
    let mut corners: Vec<(Entity, Rides, u32)> = Vec::new();
    let mut come: Vec<(f32, Entity, Rides)> = Vec::new();
    for (who, body, cop, ..) in &cops {
        let Some((_, ride)) = rides.iter().find(|r| r.0 == who) else { continue };
        let stop = &p.storeys.lifts[ride.lift].stops[ride.from];
        if within(stop, body.at) && cop.lift == Some(*ride) {
            corners.push((who, *ride, cop.corner));
        } else {
            come.push((flat(stop.cabin).distance(flat(body.at)), who, *ride));
        }
    }
    come.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, who, ride) in come {
        let taken = |n: &u32| corners.iter().any(|c| (c.1.lift, c.1.from, c.2) == (ride.lift, ride.from, *n));
        corners.push((who, ride, (0..).find(|n| !taken(n)).unwrap_or(0)));
    }
    p.storeys.busy.clear();
    for (who, _, mut cop, _, had, _) in &mut cops {
        let new = rides.iter().find(|r| r.0 == who).map(|r| r.1);
        if cop.lift != new {
            if let Some(r) = new {
                info!("{now:.1} officer {} takes lift {} from stop {} to {}", cop.number, r.lift, r.from, r.to);
            }
            cop.lift = new;
        }
        if let Some(c) = corners.iter().find(|c| c.0 == who).filter(|c| c.2 != cop.corner) {
            cop.corner = c.2;
        }
        p.storeys.busy.extend(new.map(|_| cop.unit));
        match new {
            Some(new) if had != Some(&new) => _ = commands.entity(who).try_insert(new),
            None if had.is_some() => _ = commands.entity(who).try_remove::<Rides>(),
            _ => {}
        }
    }
}

/// To the lift, into it, and there with their face to the door.
pub fn walk(
    storeys: &Storeys,
    rides: Rides,
    solids: &Solids,
    cars: &[Plan],
    body: &Body,
    cop: &mut Cop,
    walk: &mut Walk,
    now: f64,
    dt: f32,
    plans: &mut u32,
) {
    let Some((lift, stop)) = storeys.lifts.get(rides.lift).and_then(|l| Some((l, l.stops.get(rides.from)?))) else { return };
    let at = flat(body.at);
    let (cabin, before) = (flat(stop.cabin), flat(stop.before));
    let out = (before - cabin).normalize_or(Vec2::Y);
    let side = right(yaw_of(out));
    // Each has a corner, two by two, those at the back first.
    let corner = |n: u32| (if n.is_multiple_of(2) { -0.42 } else { 0.42 }, if (n / 2).is_multiple_of(2) { -0.35 } else { 0.35 });
    let (across, deep) = corner(cop.corner);
    let place = cabin + side * across + out * deep;
    if within(stop, body.at) {
        let off = place - at;
        *walk = Walk { face: Some(yaw_of(out)), ..Walk::default() };
        if off.length() > 0.2 {
            (walk.way, walk.speed) = (off.normalize_or_zero(), 1.2);
        }
        return;
    }
    if let Some(door) = stop.street.filter(|d| !stop.holds(at) && at.distance(flat(*d)) > 1.6) {
        // First to the front door.
        go(solids, cars, body, cop, walk, flat(door), officer::RUN, now, dt, plans);
        return;
    }
    let open = lift.open == Some(rides.from);
    // Before a shut door they leave room for whoever comes out.
    let to = if open { place } else { before + side * across * 2.0 + out * (deep + 0.35) };
    let pace = if at.distance(to) > 6.0 { officer::RUN } else { officer::DRAWN_WALK };
    if go(solids, cars, body, cop, walk, to, pace, now, dt, plans) && !open {
        *walk = Walk { face: Some(yaw_of(-out)), ..Walk::default() };
    }
}

fn go(
    solids: &Solids,
    cars: &[Plan],
    body: &Body,
    cop: &mut Cop,
    walk: &mut Walk,
    to: Vec2,
    pace: f32,
    now: f64,
    dt: f32,
    plans: &mut u32,
) -> bool {
    officers::go(solids, cars, body, cop, walk, to, pace, now, dt, plans)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_look_first_where_the_lift_went() {
        let order = |known, shown| (0..3).map(|t| sought(known, shown, 3, t)).collect::<Vec<_>>();
        assert_eq!(order(0, Some(2)), [2, 1, 2]);
        assert_eq!(order(0, Some(0)), [0, 1, 2]);
        assert_eq!(order(2, Some(0)), [0, 2, 1]);
        assert_eq!(order(2, None), [2, 1, 2]);
    }
}
