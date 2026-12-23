//! The car parks inside the blocks: the way from a lane into a bay and out again. [`Place`] knows one car park and the lane at its
//! mouth, [`Way`] is a line of straights and bends for the rear axle, and a [`Trip`] is one car on it. The street does not know of
//! any of this: a car that turns in leaves it, and one that comes out is put into it.

use crate::{
    fleet::{self, MODELS},
    graph::{Graph, right_of},
    street::{Car, Kind, Street, Thing},
};
use glam::Vec2;
use oc_city::{
    collide::{Plan, World, rects},
    fill::{Kind::Cars, Lot},
};

/// The bends of the rear axle: off the street, and inside.
const WIDE: f32 = 5.0;
const TIGHT: f32 = 4.2;
/// How fast a car turns in, drives on the car park, and takes a tight bend there.
pub const PACE: f32 = 3.5;
const SLOW: f32 = 2.6;
const BACKWARDS: f32 = 1.5;
const GATHERS: f32 = 2.0;
const BRAKES: f32 = 2.0;
/// The room round a car on its way, beside what stands there.
const CLEAR: f32 = 0.12;
/// A lane this near to the front of a car park leads past it.
const REACH: f32 = 18.0;
/// Seconds a car waits in its lane until nobody is in its way, and at the mouth until there is a gap.
const TURNS_WITHIN: f32 = 5.0;
const GAP_WITHIN: f32 = 18.0;
/// Seconds it waits behind something on the way.
const HELD: f32 = 8.0;
/// Nobody comes out of a car park while a siren is this near.
const SIREN: f32 = 90.0;

// ---- a way --------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct Leg {
    from: Vec2,
    dir: Vec2,
    /// One over the radius, to the right; 0 is straight.
    bend: f32,
    long: f32,
}
#[derive(Clone, Debug)]
pub struct Way(Vec<Leg>);
impl Way {
    /// Through these points, with a bend of that radius at each but the first and the last. `None` when they are too near together.
    pub fn new(points: &[Vec2], radii: &[f32]) -> Option<Way> {
        let mut legs = vec![];
        // So much of the next straight the last bend has used.
        let mut used = 0.0;
        for (i, p) in points.windows(2).enumerate() {
            let (dir, long) = ((p[1] - p[0]).normalize_or_zero(), p[0].distance(p[1]));
            let bend = points.get(i + 2).map(|next| {
                let to = (next - p[1]).normalize_or_zero();
                (right_of(dir).dot(to).atan2(dir.dot(to)), radii[i])
            });
            let cut = bend.map_or(0.0, |(angle, r)| r * (angle.abs() / 2.0).tan());
            let straight = long - used - cut;
            if straight < -1e-3 || dir == Vec2::ZERO {
                return None;
            }
            legs.push(Leg { from: p[0] + dir * used, dir, bend: 0.0, long: straight.max(0.0) });
            if let Some((angle, r)) = bend {
                legs.push(Leg { from: p[1] - dir * cut, dir, bend: angle.signum() / r, long: angle.abs() * r });
            }
            used = cut;
        }
        Some(Way(legs))
    }
    pub fn length(&self) -> f32 {
        self.0.iter().map(|l| l.long).sum()
    }
    /// The rear axle's middle after `q` metres, and where the car looks there.
    pub fn at(&self, mut q: f32) -> (Vec2, Vec2) {
        q = q.max(0.0);
        for (i, l) in self.0.iter().enumerate() {
            if q > l.long && i + 1 < self.0.len() {
                q -= l.long;
                continue;
            }
            let q = q.min(l.long);
            if l.bend == 0.0 {
                return (l.from + l.dir * q, l.dir);
            }
            let ((sin, cos), side) = ((q * l.bend).sin_cos(), right_of(l.dir));
            return (l.from + (l.dir * sin + side * (1.0 - cos)) / l.bend, l.dir * cos + side * sin);
        }
        Default::default()
    }
    /// How many metres along it the place nearest to `p` on one of its straights is.
    fn along(&self, p: Vec2) -> f32 {
        let (mut before, mut best) = (0.0, (f32::MAX, 0.0));
        for l in &self.0 {
            let q = (p - l.from).dot(l.dir).clamp(0.0, l.long);
            let far = p.distance(l.from + l.dir * q);
            if l.bend == 0.0 && far < best.0 {
                best = (far, before + q);
            }
            before += l.long;
        }
        best.1
    }
    /// How fast a car may be at `q` so that it can keep to every bend that is still to come.
    fn pace(&self, q: f32) -> f32 {
        let (mut before, mut pace) = (0.0, PACE);
        for l in &self.0 {
            if q < before + l.long && l.bend.abs() > 1.0 / (WIDE - 0.7) {
                pace = pace.min((SLOW * SLOW + 2.0 * BRAKES * (before - q).max(0.0)).sqrt());
            }
            before += l.long;
        }
        pace
    }
}

/// The body of a car whose rear axle is there.
fn body((rear, forward): (Vec2, Vec2), size: Size, more: f32) -> Plan {
    (rear + forward * size.base / 2.0, right_of(forward), forward, size.half + more)
}

// ---- a car park ---------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Size {
    pub half: Vec2,
    pub base: f32,
}
/// Cars that fit a bay and the bends to it. Taxis have other things to do.
pub fn fits(model: usize) -> Option<Size> {
    let m = &MODELS[model];
    let fits = m.half.0 > 0.7 && m.half.0 < 1.17 && m.half.1 < 2.45 && m.wheelbase < 2.9;
    (fits && !fleet::cycle(model) && m.id != fleet::TAXI).then_some(Size { half: Vec2::new(m.half.0, m.half.1), base: m.wheelbase })
}

/// A car park with a way in from the lane at the kerb before it.
#[derive(Clone, Debug)]
pub struct Place {
    lot: Lot,
    pub lane: usize,
    /// Where on that lane one would turn in, if one could turn on the spot.
    s: f32,
    corner: Vec2,
    /// The way of the lane, and from it to the car park.
    way: Vec2,
    into: Vec2,
    /// From the lane to the pavement's far side, before the front.
    pavement: f32,
    /// The bays beside the first lane inside that one bend leads into, in the lot's own frame.
    bays: Vec<Vec2>,
}

/// A bay, and how far beside the middle of its lane inside a car drives, to have more room for the bend.
#[derive(Clone, Copy, Debug)]
pub struct Bay {
    at: Vec2,
    off: f32,
}

/// Why no car drives into a car park: nothing leads in from a street, no lane with room to slow down runs past its front, or it is
/// too small for the bends to a bay.
pub const NO_WAY_IN: &str = "no way in";
pub const NO_LANE: &str = "no lane at its front";
pub const NO_BAY: &str = "no bay that one bend leads into";

/// The car parks of the city that cars can use.
pub fn places(graph: &Graph) -> Vec<Place> {
    oc_city::fill::lots().iter().filter_map(|l| Place::new(l, graph).ok()).collect()
}

impl Place {
    /// An error says why no car can use it.
    pub fn new(lot: &Lot, graph: &Graph) -> Result<Place, &'static str> {
        if lot.kind != Cars || lot.drive <= 0.0 {
            return Err(NO_WAY_IN);
        }
        let at = |u: f32, v: f32| Vec2::from(lot.at(u, v));
        let (mouth, into) = (at(0.0, -lot.deep / 2.0), at(0.0, 1.0) - at(0.0, 0.0));
        // The nearest lane at the kerb that runs straight past the front, with the car park on its right.
        let lane = |(n, e): (usize, &crate::graph::Edge)| {
            if !e.lane || e.way || e.right.is_some() || e.dead_end {
                return None;
            }
            let ((from, way), (_, last)) = (e.path.sample(0.0), e.path.sample(e.length()));
            let (s, d) = ((mouth - from).dot(way), (mouth - from).dot(into));
            let straight = way.dot(last) > 0.9999 && right_of(way).dot(into) > 0.999;
            // Room to slow down before it, and to get into the lane after it.
            let fits = s > 20.0 && s < e.length() - 14.0 && d > WIDE && d < REACH;
            (straight && fits).then_some((d, n, s, way))
        };
        let near = graph.edges.iter().enumerate().filter_map(lane).min_by(|a, b| a.0.total_cmp(&b.0));
        let (d, lane, s, way) = near.ok_or(NO_LANE)?;
        let (middle, right) = (at(0.0, 0.0), at(1.0, 0.0) - at(0.0, 0.0));
        let bays = lot.bays().into_iter().map(|(p, _)| {
            let to = Vec2::from(p) - middle;
            Vec2::new(to.dot(right), to.dot(into))
        });
        let aisle = lot.lanes()[0];
        let bays: Vec<Vec2> = bays.filter(|b| (b.y - aisle).abs() < 7.0 && b.x.abs() >= 2.0 * TIGHT).collect();
        let place = Place { lot: *lot, lane, s, corner: mouth - into * d, way, into, pavement: d - lot.drive, bays };
        if place.bays.is_empty() { Err(NO_BAY) } else { Ok(place) }
    }
    /// Somebody who drives there may still make up their mind to turn in.
    pub fn comes(&self, lane: usize, s: f32) -> bool {
        lane == self.lane && s > 8.0 && (12.0..75.0).contains(&(self.s - s))
    }
    /// The middle of its front.
    pub fn mouth(&self) -> Vec2 {
        self.corner + self.into * (self.pavement + self.lot.drive)
    }
    fn at(&self, u: f32, v: f32) -> Vec2 {
        self.lot.at(u, v).into()
    }
    pub fn bay(&self, bay: Bay) -> Vec2 {
        self.at(bay.at.x, bay.at.y)
    }
    /// The corner of the way inside, the one before the bay, the bay, and how a car looks that has driven in.
    fn inside(&self, bay: Bay) -> (Vec2, Vec2, Vec2, Vec2) {
        let v = self.lot.lanes()[0] + bay.off;
        let (turn, middle) = (self.at(bay.at.x, v), self.bay(bay));
        (self.at(0.0, v), turn, middle, (middle - turn).normalize_or(self.into))
    }
    /// From the lane, where the rear axle is at `rear`, into the bay.
    fn way_in(&self, bay: Bay, size: Size, rear: Vec2) -> Option<Way> {
        let corner = self.corner + self.into * (rear - self.corner).dot(self.into);
        let radius = WIDE.min((corner - rear).dot(self.way) - 0.01);
        let (first, turn, middle, looks) = self.inside(bay);
        let points = [rear, corner, first, turn, middle - looks * size.base / 2.0];
        if radius < WIDE - 0.8 { None } else { Way::new(&points, &[radius, TIGHT, TIGHT]) }
    }
    /// From the bay, where the car stands with its nose out, into the lane.
    fn way_out(&self, bay: Bay, size: Size) -> Option<Way> {
        let (first, turn, middle, looks) = self.inside(bay);
        let end = self.corner + self.way * (WIDE + 1.0);
        Way::new(&[middle + looks * size.base / 2.0, turn, first, self.corner, end], &[TIGHT, TIGHT, WIDE])
    }
    /// The rear axle's place in the lane where a car begins to turn in, and the car's middle there, in metres of the lane.
    fn turns_at(&self, size: Size) -> (Vec2, f32) {
        (self.corner - self.way * WIDE, self.s - WIDE + size.base / 2.0)
    }

    /// A bay that a car of this size gets into, or out of: one of a few that `roll` begins with. Nothing solid and nothing
    /// that stands about may be on the way there.
    pub fn choose(&self, size: Size, out: bool, roll: u32, solids: &World, standing: &[Plan]) -> Option<Bay> {
        let count = self.bays.len();
        (0..count.min(2)).find_map(|n| {
            let at = self.bays[(roll as usize + n * 5) % count];
            let side = (at.y - self.lot.lanes()[0]).signum();
            [0.0, -0.6, 0.6, -1.1].into_iter().map(|off| Bay { at, off: off * side }).find(|bay| {
                let way = if out { self.way_out(*bay, size) } else { self.way_in(*bay, size, self.turns_at(size).0) };
                way.is_some_and(|w| free(&w, size, solids, standing))
            })
        })
    }

    /// A car in a bay, with its nose out, that is about to drive away.
    pub fn leave(&self, bay: Bay, size: Size) -> Option<Trip> {
        let way = self.way_out(bay, size)?;
        // It waits with its nose before the pavement.
        let nose = self.corner + self.into * (self.pavement + 0.2 + size.half.y + size.base / 2.0);
        let gate = way.along(nose);
        Some(Trip { way, size, done: 0.0, speed: 0.0, out: true, gate, back: false, waited: 0.0, stood: 0.0 })
    }
}

/// Nothing solid and nothing that stands about is in the way.
fn free(way: &Way, size: Size, solids: &World, standing: &[Plan]) -> bool {
    let steps = (way.length() / 0.6).ceil() as usize;
    (0..=steps).all(|n| {
        let mine = body(way.at(n as f32 * 0.6), size, CLEAR);
        !standing.iter().any(|o| touch(mine, *o)) && solids.rect_contact(mine.0, mine.2, mine.3, 0.45, 1.5).is_none()
    })
}
fn touch(a: Plan, b: Plan) -> bool {
    let far = a.3.length() + b.3.length();
    a.0.distance_squared(b.0) < far * far && rects(a, b).is_some()
}

// ---- somebody turns in --------------------------------------------------------------------------------------------------

/// A car in its lane that wants to turn into a car park.
#[derive(Clone, Copy, Debug)]
pub struct Parks {
    pub place: usize,
    bay: Bay,
    size: Size,
    waited: f32,
}
#[derive(Clone, Debug)]
pub enum Turning {
    /// It is not there yet, or somebody is in its way.
    Waits,
    /// It drives on as if nothing had been, and why.
    Not(&'static str),
    Goes(Trip),
}
impl Parks {
    /// This car slows down for the mouth from now on, if it can do so in time; if not, why.
    pub fn new(street: &mut Street, id: u32, place: usize, at: &Place, bay: Bay, size: Size) -> Result<Parks, &'static str> {
        street.leave_at(id, at.lane, at.turns_at(size).1, PACE)?;
        Ok(Parks { place, bay, size, waited: 0.0 })
    }
    /// One moment of its way to the mouth. `me` is the car's own mark among the things.
    pub fn step(&mut self, street: &mut Street, id: u32, place: &Place, things: &[Thing], me: u64, dt: f32) -> Turning {
        if let Err(why) = street.leaves(id) {
            return Turning::Not(why);
        }
        let Some(c) = street.car(id) else { return Turning::Not("no car in that lane") };
        let turns = place.turns_at(self.size).1;
        let left = turns - c.s;
        if c.speed < 0.5 && left < 8.0 || self.waited > 0.0 {
            self.waited += dt;
        }
        if self.waited > TURNS_WITHIN {
            street.stay(id);
            return Turning::Not("somebody was in the way");
        }
        if left > 7.0 {
            return Turning::Waits;
        }
        let rear = c.at - c.forward * self.size.base / 2.0;
        let Some(way) = place.way_in(self.bay, self.size, rear) else {
            street.stay(id);
            return Turning::Not("too late for the bend");
        };
        let gate = way.along(place.corner + place.into * WIDE);
        let trip = Trip { way, size: self.size, done: 0.0, speed: c.speed, out: false, gate, back: false, waited: 0.0, stood: 0.0 };
        // Who comes behind in the lane sees it slow down. A bicycle may be beside it.
        let behind = |at: Vec2| (at - c.at).dot(place.way) < 0.0 && (at - c.at).dot(place.into).abs() < 1.6;
        let cars = street.cars.iter().filter(|o| o.id != id && (o.cycle() || !behind(o.at))).map(Mover::from);
        let others = things.iter().filter(|t| t.id != me && !t.light && (on_foot(t) || !behind(t.at))).map(Mover::from);
        // From where it is now it still has to get to the bend.
        let clear = trip.meets_nobody(cars.chain(others), c.speed.max(1.0));
        if clear && left < 0.7 {
            return Turning::Goes(trip);
        }
        street.leaves_at_pace(id, if clear { PACE } else { 0.0 });
        Turning::Waits
    }
}

fn on_foot(t: &Thing) -> bool {
    matches!(t.kind, Kind::Walker | Kind::Player)
}

/// Somebody who may be in the way in a moment.
#[derive(Clone, Copy, Debug)]
struct Mover {
    body: Plan,
    velocity: Vec2,
}
impl From<&Thing> for Mover {
    fn from(t: &Thing) -> Mover {
        let more = if on_foot(t) { 0.35 } else { 0.1 };
        Mover { body: (t.at, right_of(t.forward), t.forward, t.half + more), velocity: t.velocity }
    }
}
impl From<&Car> for Mover {
    fn from(c: &Car) -> Mover {
        Mover { body: (c.at, right_of(c.forward), c.forward, c.half + 0.1), velocity: c.forward * c.speed }
    }
}

// ---- on the way ---------------------------------------------------------------------------------------------------------

/// A car between a lane and a bay.
#[derive(Clone, Debug)]
pub struct Trip {
    way: Way,
    size: Size,
    /// Metres of the way it has done.
    done: f32,
    pub speed: f32,
    out: bool,
    /// Where it is off the street on the way in, and where it waits for a gap on the way out.
    gate: f32,
    /// It found no gap, or no way on, and drives back to its bay.
    back: bool,
    waited: f32,
    /// Seconds it has stood where it stands now.
    pub stood: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Goes,
    /// It stands in its bay.
    Parked,
    /// It is in the lane, and belongs to the street again.
    Joins,
    /// Something is in its way for good.
    Stuck,
}

impl std::fmt::Display for Trip {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let way = match (self.out, self.back) {
            (true, true) => "back",
            (true, false) => "out",
            _ => "in",
        };
        write!(f, "on its way {way}, {:.1} of {:.1} m", self.done, self.way.length())
    }
}
impl Trip {
    /// The car's middle, and where it looks.
    pub fn pose(&self) -> (Vec2, Vec2) {
        let (at, _, forward, _) = body(self.way.at(self.done), self.size, 0.0);
        (at, forward)
    }
    pub fn velocity(&self) -> Vec2 {
        self.pose().1 * if self.back { -self.speed } else { self.speed }
    }
    /// Is a part of it in the street, or right before it?
    pub fn on_road(&self) -> bool {
        if self.out { self.done > self.gate - 1.0 } else { self.done < self.gate }
    }
    /// It stands before the pavement and waits for a gap.
    pub fn at_gate(&self) -> bool {
        self.out && !self.back && (self.done - self.gate).abs() < 0.6
    }
    pub fn blinker(&self) -> i8 {
        i8::from(!self.back && if self.out { self.done > self.gate - 8.0 } else { self.on_road() })
    }

    /// Nobody will be where the car is, until it is off the street or in its lane. It is `speed` fast and gathers more.
    fn meets_nobody(&self, others: impl Iterator<Item = Mover>, speed: f32) -> bool {
        let last = if self.out { self.way.length() } else { self.gate + 1.0 };
        let (at, reach) = (self.pose().0, last - self.done + 8.0);
        let near: Vec<Mover> = others.filter(|o| o.body.0.distance(at) < reach + 5.0 * o.velocity.length()).collect();
        let (mut q, mut v, mut t) = (self.done, speed, 0.0);
        while q < last && t < 9.0 {
            let mine = body(self.way.at(q), self.size, 0.1);
            if near.iter().any(|o| touch(mine, (o.body.0 + o.velocity * t, o.body.1, o.body.2, o.body.3))) {
                return false;
            }
            v = (v + GATHERS * 0.3).min(PACE);
            (q, t) = (q + v * 0.3, t + 0.3);
        }
        true
    }
    /// May it drive out into the lane now?
    pub fn gap(&self, place: &Place, street: &Street, things: &[Thing], me: u64) -> bool {
        let lane = place.lane;
        let mouth = place.corner;
        if things.iter().any(|t| t.siren && t.at.distance(mouth) < SIREN) || !street.lane_free(mouth, lane, place.s + WIDE) {
            return false;
        }
        // Those who drive in that lane, or into it, have just been counted.
        let counted = |c: &Car| !c.cycle() && (c.edge == lane || street.graph.edges[c.edge].way);
        let cars = street.cars.iter().filter(|c| !counted(c)).map(Mover::from);
        let others = things.iter().filter(|t| t.id != me && !t.light).map(Mover::from);
        self.meets_nobody(cars.chain(others), self.speed)
    }

    /// How far it can go before it touches somebody, up to `look` metres. The bodies are those near it.
    fn room(&self, look: f32, others: &[Plan]) -> f32 {
        let way = if self.back { -1.0 } else { 1.0 };
        let steps = (look / 0.4).ceil() as usize;
        let meets = |n: &usize| {
            let q = self.done + way * *n as f32 * 0.4;
            let mine = body(self.way.at(q), self.size, 0.07);
            others.iter().any(|o| touch(mine, *o))
        };
        (0..=steps).find(meets).map_or(f32::INFINITY, |n| (n as f32 - 1.0) * 0.4)
    }

    /// One moment. `gap` says whether there is one in the lane, and is only asked at the gate; `held` keeps it where it is.
    pub fn step(&mut self, dt: f32, held: bool, others: &[Plan], gap: impl FnOnce(&Trip) -> bool) -> Step {
        let end = self.way.length();
        // Once it has begun to drive out it goes on.
        let mut stop = if self.back { self.done } else { end - self.done };
        if self.at_gate() && self.done <= self.gate + 0.1 {
            if !gap(self) {
                stop = self.gate - self.done;
            }
        } else if self.out && !self.back && self.done < self.gate {
            stop = self.gate - self.done;
        }
        let look = 1.6 + self.speed * self.speed / (2.0 * BRAKES) + self.speed * 0.3;
        let room = self.room(look, others) - 0.5;
        // It joins the street without stopping.
        let joins = self.out && !self.back && self.done > self.gate + 0.1;
        let ends = if joins { f32::INFINITY } else { stop };
        let left = ends.min(room).max(0.0);
        let top = if self.back { BACKWARDS } else { self.way.pace(self.done) };
        let want = if held { 0.0 } else { top.min((2.0 * BRAKES * 0.8 * (left - 0.03).max(0.0)).sqrt()) };
        let more = (want - self.speed).clamp(-3.0 * BRAKES * dt, GATHERS * dt);
        self.speed = (self.speed + more).max(0.0);
        let moved = (self.speed * dt).min(stop.max(0.0));
        self.done += if self.back { -moved } else { moved };
        let stands = self.speed < 0.15;
        self.stood = if stands { self.stood + dt } else { 0.0 };
        self.waited = match (held, stands) {
            (true, _) => 0.0,
            (_, true) => self.waited + dt,
            _ => (self.waited - dt).max(0.0),
        };

        if self.back && self.done < 0.1 || !self.out && self.done > end - 0.1 {
            self.speed = 0.0;
            return Step::Parked;
        }
        if joins && self.done > end - 0.05 {
            return Step::Joins;
        }
        let patience = if self.at_gate() { GAP_WITHIN } else { HELD };
        if self.waited > patience {
            if self.out && !self.back && self.done < self.gate + 0.5 {
                // Another time, then.
                (self.back, self.waited, self.speed) = (true, 0.0, 0.0);
            } else {
                return Step::Stuck;
            }
        }
        Step::Goes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_town;

    const DT: f32 = 0.05;

    fn town() -> (Street, Place) {
        let s = Street::new(test_town::grid(), &[], 1);
        // South of the lane that leads east along the northern edge, 8.8 m from its middle.
        let lot = Lot { kind: Cars, x: -60.0, z: -130.15, wide: 50.0, deep: 18.0, turn: 0, drive: 0.8 };
        let place = Place::new(&lot, &s.graph).expect("a lane leads past it");
        assert_eq!(s.graph.edges[place.lane].id, "lane:0,0>1,0:0");
        (s, place)
    }
    fn nothing() -> World {
        World::from_boxes(vec![])
    }
    fn hatch() -> (usize, Size) {
        let model = fleet::find("mote_hatch");
        (model, fits(model).unwrap())
    }
    fn thing(kind: Kind, at: Vec2, forward: Vec2, half: Vec2) -> Thing {
        Thing { id: 9, kind, at, forward, half, velocity: Vec2::ZERO, siren: false, on_road: true, light: false, empty: true }
    }
    /// A car with an open road that has made up its mind.
    fn comes(s: &mut Street, place: &Place) -> (u32, Parks) {
        let (model, size) = hatch();
        let id = s.add(model, place.lane, 12.0, 0.8).unwrap();
        let bay = place.choose(size, false, 3, &nothing(), &[]).unwrap();
        (id, Parks::new(s, id, 0, place, bay, size).expect("road enough to slow down"))
    }

    #[test]
    fn a_way_bends_without_a_jump() {
        let (_, place) = town();
        let (_, size) = hatch();
        for &at in &place.bays {
            // From the middle of the lane inside there is no room for the bend: `choose` finds this one too.
            let bay = Bay { at, off: -0.6 * at.y.signum() };
            for way in [place.way_in(bay, size, place.turns_at(size).0).unwrap(), place.way_out(bay, size).unwrap()] {
                let steps = (way.length() / 0.1) as usize;
                for n in 0..steps {
                    let ((a, f), (b, g)) = (way.at(n as f32 * 0.1), way.at((n + 1) as f32 * 0.1));
                    assert!(a.distance(b) < 0.101 && f.dot(g) > 0.9996 && (b - a).dot(f) > 0.099, "{at} at {n}: {a} {b} {f} {g}");
                    assert!((f.length() - 1.0).abs() < 1e-3);
                }
            }
            let way = place.way_in(bay, size, place.turns_at(size).0).unwrap();
            assert!(body(way.at(way.length()), size, 0.0).0.distance(place.bay(bay)) < 0.01);
        }
    }

    #[test]
    fn a_car_turns_in_and_parks() {
        let (mut s, place) = town();
        let (id, mut parks) = comes(&mut s, &place);
        let mut trip = None;
        let mut time = 0.0;
        while trip.is_none() {
            s.step(DT, &[], &[]);
            time += DT;
            assert!(time < 25.0, "still in its lane at {} m", s.car(id).unwrap().s);
            match parks.step(&mut s, id, &place, &[], 1, DT) {
                Turning::Goes(t) => trip = Some(t),
                Turning::Waits => {}
                Turning::Not(why) => panic!("nobody is in its way: {why}"),
            }
        }
        let car = s.take(id).unwrap();
        assert!((2.5..4.5).contains(&car.speed) && car.blinker == 1, "{} m/s", car.speed);
        let mut trip = trip.unwrap();
        // It goes on from where it was, without a jump.
        assert!(trip.pose().0.distance(car.at) < 0.1 && trip.pose().1.dot(car.forward) > 0.999);
        let mut last = trip.pose().0;
        loop {
            let step = trip.step(DT, false, &[], |_| false);
            time += DT;
            assert!(trip.pose().0.distance(last) < 0.3 && time < 60.0);
            last = trip.pose().0;
            if step == Step::Parked {
                break;
            }
            assert_eq!(step, Step::Goes);
        }
        assert!(last.distance(place.bay(parks.bay)) < 0.15, "{last}");
    }

    #[test]
    fn a_blocked_mouth_does_not_hold_up_the_street() {
        let (mut s, place) = town();
        let (id, mut parks) = comes(&mut s, &place);
        let there = [thing(Kind::Walker, place.mouth() - place.into * 3.0, Vec2::X, Vec2::splat(0.3))];
        let (mut stood, mut told) = (0.0, "");
        for _ in 0..(40.0 / DT) as usize {
            s.step(DT, &there, &[]);
            let Some(c) = s.car(id) else { break };
            stood += if c.speed < 0.3 && c.s < place.s { DT } else { 0.0 };
            if told.is_empty() {
                match parks.step(&mut s, id, &place, &there, 1, DT) {
                    Turning::Goes(_) => panic!("somebody stands there"),
                    Turning::Waits => {}
                    Turning::Not(why) => told = why,
                }
            }
        }
        assert!(told == "somebody was in the way" && stood < TURNS_WITHIN + 1.5, "{stood} s: {told}");
        assert!(s.car(id).is_none_or(|c| c.edge != place.lane || c.s > place.s + 5.0), "it drives on");
    }

    #[test]
    fn a_wreck_before_the_turn_is_passed_as_ever() {
        let (mut s, place) = town();
        let (id, mut parks) = comes(&mut s, &place);
        let (_, size) = hatch();
        let (at, way) = s.graph.edges[place.lane].path.sample(place.turns_at(size).1 - 20.0);
        let wreck = [thing(Kind::Car, at, way, Vec2::new(1.0, 2.1))];
        let mut told = "";
        for _ in 0..(60.0 / DT) as usize {
            s.step(DT, &wreck, &[]);
            if let ("", Turning::Not(why)) = (told, parks.step(&mut s, id, &place, &wreck, 1, DT)) {
                told = why;
            }
        }
        assert_eq!(told, "stood behind something");
        let past = |c: &Car| c.edge != place.lane || (c.at - at).dot(way) > 5.0;
        assert!(s.car(id).is_none_or(past), "it stands at {} m", s.car(id).unwrap().s);
    }

    #[test]
    fn who_is_asked_to_wait_does_not_turn_in() {
        let (mut s, place) = town();
        let (id, mut parks) = comes(&mut s, &place);
        s.step(DT, &[], &[]);
        s.halt(id, 4.0);
        s.step(DT, &[], &[]);
        assert!(matches!(parks.step(&mut s, id, &place, &[], 1, DT), Turning::Not("was asked to wait")));
    }

    #[test]
    fn a_siren_makes_it_drive_on() {
        let (mut s, place) = town();
        let (id, mut parks) = comes(&mut s, &place);
        s.step(DT, &[], &[]);
        assert!(matches!(parks.step(&mut s, id, &place, &[], 1, DT), Turning::Waits));
        let c = s.car(id).unwrap();
        let police = thing(Kind::Car, c.at - c.forward * 15.0, c.forward, Vec2::new(1.0, 2.3));
        let police = [Thing { siren: true, empty: false, velocity: c.forward * 18.0, ..police }];
        s.step(DT, &police, &[]);
        s.step(DT, &police, &[]);
        assert!(matches!(parks.step(&mut s, id, &place, &police, 1, DT), Turning::Not("a siren")));
        // And it does not begin while one is near, nor does anybody come out.
        let (_, size) = hatch();
        assert!(Parks::new(&mut s, id, 0, &place, parks.bay, size).is_err());
        let trip = place.leave(parks.bay, size).unwrap();
        assert!(!trip.gap(&place, &s, &police, 1) && trip.gap(&place, &Street::new(test_town::grid(), &[], 1), &[], 1));
    }

    #[test]
    fn a_full_car_park_takes_nobody() {
        let (_, place) = town();
        let (_, size) = hatch();
        let stands = |n: &Vec2| (place.at(n.x, n.y), Vec2::X, Vec2::Y, Vec2::new(1.0, 2.3));
        let all: Vec<Plan> = place.bays.iter().map(stands).collect();
        assert!((0..20).all(|roll| place.choose(size, false, roll, &nothing(), &all).is_none()));
        // With one bay free somebody finds it in the end, and does not touch the cars beside it.
        let one: Vec<Plan> = place.bays[1..].iter().map(stands).collect();
        let bay = (0..20).find_map(|roll| place.choose(size, true, roll, &nothing(), &one)).expect("a free bay");
        assert_eq!(bay.at, place.bays[0]);
    }

    /// Drives out, or does not. Returns how it ended, the trip, and the longest time it stood.
    fn drives_out(s: &mut Street, place: &Place, things: &[Thing]) -> (Step, Trip, f32) {
        let (_, size) = hatch();
        let bay = place.choose(size, true, 3, &nothing(), &[]).unwrap();
        let (mut trip, mut stood) = (place.leave(bay, size).unwrap(), 0.0f32);
        for _ in 0..(120.0 / DT) as usize {
            s.step(DT, things, &[]);
            let step = trip.step(DT, false, &[], |t| t.gap(place, s, things, 1));
            stood = stood.max(trip.stood);
            if step != Step::Goes {
                return (step, trip, stood);
            }
        }
        panic!("it is still on its way: {trip}");
    }

    #[test]
    fn a_car_comes_out_into_a_gap() {
        let (mut s, place) = town();
        let (model, size) = hatch();
        // One comes along the lane just then.
        let other = s.add(model, place.lane, 20.0, 0.8).unwrap();
        let (step, trip, stood) = drives_out(&mut s, &place, &[]);
        assert!(step == Step::Joins && stood < 12.0, "{step:?} after {stood} s: {trip}");
        let (at, forward) = trip.pose();
        let id = s.put(model, at, forward, trip.speed).expect("in the lane");
        assert!(s.car(other).is_none_or(|o| o.at.distance(at) > 2.0 * size.half.y));
        s.step(DT, &[], &[]);
        assert!(s.car(id).unwrap().off_line().abs() < 0.1 && s.car(id).unwrap().edge == place.lane);
    }

    #[test]
    fn without_a_gap_it_drives_back_to_its_bay() {
        let (mut s, place) = town();
        // Somebody stands in the lane right past the mouth, for good.
        let (model, _) = hatch();
        let queue = s.add(model, place.lane, place.s + 8.0, 0.0).unwrap();
        s.halt(queue, 500.0);
        let (step, trip, stood) = drives_out(&mut s, &place, &[]);
        assert!(step == Step::Parked && trip.done < 0.2, "{step:?}: {trip}");
        assert!(stood > GAP_WITHIN - 1.0 && stood < GAP_WITHIN + 2.0, "it stood for {stood} s");
    }

    /// Needs the exported city, which `tools/fetch-assets.mjs` fetches; without it there is nothing to test.
    #[test]
    fn the_real_city_has_car_parks_to_drive_to() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/imported/city-export");
        let Ok(text) = std::fs::read_to_string(folder.join("graph.json")) else {
            return println!("SKIPPED: no city export in {}", folder.display());
        };
        let solids = World::from_city(&oc_city::export::City::read(&folder).unwrap());
        let all = places(&Graph::read(&text).unwrap());
        let (_, size) = hatch();
        // Between everything solid that stands there, the hedges, the lamps and the machines for tickets.
        let used = |p: &&Place| [false, true].iter().all(|&out| (0..8).any(|roll| p.choose(size, out, roll, &solids, &[]).is_some()));
        let count = all.iter().filter(used).count();
        assert!(count >= 12, "{count} of {}", all.len());
    }
}
