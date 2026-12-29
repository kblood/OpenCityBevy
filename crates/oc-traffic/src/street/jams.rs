//! Nobody stands for ever: cars that block each other, cars that need room to get back, and a word in the log about whoever stands
//! for long without a reason that one can see.

use super::{Ahead, Aside, Car, Hold, Kind, STANDING, Street, What};
use crate::graph::{Turn, right_of};
use glam::Vec2;
use oc_city::collide::rects;

/// Cars that wait for each other do so for this long, and then one of them goes back so far.
const KNOT: f32 = 8.0;
const BACKS: f32 = 4.0;
/// With less room behind it a car does not begin to go back.
const LEAST: f32 = 3.0;
/// It lets the other one go first for this long, going back included, and does not do it again before the second time.
const LETS: (f64, f64) = (7.0, 14.0);
/// A car waits right behind another one when no more than this is between them, and so many at most are in each other's way.
pub(super) const CLOSE: f32 = 6.0;
const RING: usize = 6;
/// So far a car looks behind it, in steps so long.
const BACK_TO: f32 = 12.0;
const STEP: f32 = 0.25;
/// The middle of something, the way it faces, and half its width and length.
type Body = (Vec2, Vec2, Vec2);
/// A standstill that nobody can explain is told after so many seconds, and once more.
const TOLD: [f32; 2] = [30.0, 60.0];
/// Seconds between two counts of the standing cars.
pub(super) const COUNTS: f32 = 0.5;

impl Street {
    fn index(&self, id: u32) -> Option<usize> {
        self.cars.iter().position(|c| c.id == id)
    }
    /// The lane that a car on its way through a junction came from, while it can still go back there.
    pub(super) fn came_from(&self, c: &Car) -> Option<usize> {
        c.gate.filter(|&lane| self.graph.edges[c.edge].way && self.graph.edges[lane].next.contains(&c.edge))
    }
    /// How far the car can go back along the way it came.
    pub(super) fn way_back(&self, c: &Car) -> f32 {
        c.s - c.half.y + self.came_from(c).map_or(0.0, |lane| self.graph.edges[lane].length())
    }

    /// Metres that a car beside its lane can go back the way it came, up to 12. It stands askew on its way out and in: straight behind
    /// it are then the parked cars at the kerb, and it would never come near them.
    pub(super) fn room_on_the_way_back(&self, i: usize) -> f32 {
        let c = &self.cars[i];
        let base = c.model().wheelbase;
        let mut route = vec![(c.edge, -c.s)];
        if let Some(lane) = self.came_from(c) {
            route.insert(0, (lane, -c.s - self.graph.edges[lane].length()));
        }
        // As wide as it is, and a hand's breadth on both sides.
        let half = c.half + Vec2::new(0.2, 0.0);
        let depth = |at: Vec2, forward: Vec2, o: &Body| {
            rects((at, right_of(forward), forward, half), (o.0, right_of(o.1), o.1, o.2)).map_or(0.0, |hit| hit.depth)
        };
        let others = self.cars.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, o)| (o.at, o.forward, o.half));
        let things = self.things.iter().map(|t| (t.at, t.forward, t.half));
        let behind = |o: &Body| (o.0 - c.at).dot(c.forward) < 0.0 && o.0.distance(c.at) < BACK_TO + c.half.length() + o.2.length() + 1.0;
        // What it is close beside already is only in the way if it comes closer still.
        let bodies: Vec<(Body, f32)> = others.chain(things).filter(behind).map(|o| (o, depth(c.at, c.forward, &o) + 0.02)).collect();
        if bodies.is_empty() {
            return BACK_TO;
        }
        // The rear axle keeps to the track, and the front one follows it.
        let (mut front, mut rear) = (c.front, c.rear);
        for n in 1..=(BACK_TO / STEP) as usize {
            let far = n as f32 * STEP;
            rear += (self.track(c, &route, -base / 2.0 - far).0 - rear).clamp_length_max(STEP * 1.6);
            let forward = (front - rear).normalize_or(c.forward);
            front = rear + forward * base;
            if bodies.iter().any(|(o, before)| depth((front + rear) / 2.0, forward, o) > *before) {
                return far - STEP;
            }
        }
        BACK_TO
    }

    /// The car right behind this one that goes the same way.
    pub(super) fn follower(&self, i: usize) -> Option<usize> {
        let c = &self.cars[i];
        let behind = |o: &Car| {
            let to = c.at - o.at;
            let far = to.dot(c.forward);
            let near = far > 0.0 && far < c.half.y + o.half.y + CLOSE && to.perp_dot(c.forward).abs() < c.half.x + o.half.x + 0.2;
            (near && o.forward.dot(c.forward) > 0.5).then_some(far)
        };
        let rows = self.cars.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(j, o)| Some((behind(o)?, j)));
        rows.min_by(|a, b| a.0.total_cmp(&b.0)).map(|r| r.1)
    }
    /// Is there so much room behind the car? If not, the row right behind it goes back, and the answer is yes the next time.
    pub(super) fn make_room(&mut self, i: usize, need: f32) -> bool {
        let need = need.min(11.0);
        if self.room_behind(i) > need {
            return true;
        }
        let (mut row, mut last) = (vec![], i);
        while row.len() < RING
            && let Some(j) = self.follower(last).filter(|j| *j != i && !row.contains(j))
        {
            row.push(j);
            last = j;
            if self.room_behind(j) > need + 1.0 {
                break;
            }
        }
        let free = self.room_behind(last) - 1.0;
        if row.is_empty() || free < LEAST - 1.0 {
            return false;
        }
        for j in row {
            let c = &self.cars[j];
            let back = need.min(free).min(self.way_back(c));
            // One that turned out right behind it goes back too.
            if back > 0.5 && c.back <= 0.0 && (c.aside.is_none() || c.passing) && c.turn.is_none() && c.speed.abs() < STANDING {
                self.cars[j].back = back;
            }
        }
        false
    }

    /// The cars that stand in a ring with this one, each in the way of the one before. Empty when there is no ring.
    fn ring(&self, i: usize) -> Vec<usize> {
        let mut ring = vec![i];
        while ring.len() <= RING {
            let next = self.cars[ring[ring.len() - 1]].front_car.and_then(|id| self.index(id));
            match next.filter(|&j| self.cars[j].still > KNOT / 2.0) {
                Some(j) if j == i => return ring,
                Some(j) if !ring.contains(&j) => ring.push(j),
                _ => break,
            }
        }
        vec![]
    }
    /// Metres the car could go back now. One that is beside something it passes would only come to stand against it.
    fn could_back(&self, i: usize) -> f32 {
        let c = &self.cars[i];
        let busy = c.aside.is_some() || c.turn.is_some() || c.back > 0.0 || self.now < c.yields_at;
        if busy { -1.0 } else { self.room_behind(i).min(self.way_back(c)) }
    }
    /// Cars that wait for each other: the one with the most room goes back a little and lets the others go first. One that is in a
    /// junction would shut it for everybody by that: it only does when no other can.
    pub(super) fn unknot(&mut self, i: usize) -> bool {
        let c = &self.cars[i];
        if c.still < KNOT || c.front_car.is_none() || self.now < c.yields_at {
            return false;
        }
        let ring = self.ring(i);
        let of = |&k: &usize| {
            let room = self.could_back(k);
            (room >= LEAST && !self.graph.edges[self.cars[k].edge].way, room, k)
        };
        let best = ring.iter().map(of).max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.cmp(&b.2)));
        best.is_some_and(|b| b.2 == i) && self.lets_go(i)
    }
    /// Goes back from somebody who is no traffic car, stands across our way or against it, and does not get on either.
    pub(super) fn makes_way(&mut self, i: usize, for_whom: What) -> bool {
        let What::Thing(t) = for_whom else { return false };
        let (c, t) = (&self.cars[i], &self.things[t]);
        let meets = matches!(t.kind, Kind::Car | Kind::PlayerCar) && !t.empty && t.forward.dot(c.forward) < 0.5;
        meets && self.now >= c.yields_at && self.lets_go(i)
    }
    /// On its way into its lane, after it turned round or passed something, it came to stand nose to nose with somebody in the lane
    /// against it. It goes back as it stands and comes in sooner. Those behind the other one rarely leave that one any room.
    pub(super) fn comes_in_again(&mut self, i: usize) {
        let c = &self.cars[i];
        let Some(aside) = c.aside.filter(|_| c.still > KNOT && c.back <= 0.0 && self.now >= c.yields_at) else { return };
        let meets = self.next_ahead(i).is_some_and(|a| match a.what {
            What::Car(j) => self.cars[j].forward.dot(c.forward) < 0.5,
            What::Thing(t) => matches!(self.things[t].kind, Kind::Car | Kind::PlayerCar) && self.things[t].forward.dot(c.forward) < 0.5,
        });
        if !meets {
            return;
        }
        let (by, nose, way_back) = (aside.at(c.odo), c.odo + c.model().wheelbase / 2.0, self.way_back(c));
        let straight = Aside { start: f32::NEG_INFINITY, full: f32::NEG_INFINITY, back: nose, end: nose + BACKS + 2.0, by };
        self.cars[i].aside = Some(straight);
        let room = self.room_on_the_way_back(i).min(way_back);
        if room < LEAST {
            self.cars[i].aside = Some(aside);
            self.make_room(i, BACKS);
            return;
        }
        let far = BACKS.min(room - 0.5);
        let c = &mut self.cars[i];
        c.aside = Some(Aside { back: nose - far, end: nose - far + BACKS + 2.0, ..straight });
        (c.back, c.yields_at) = (far, self.now + LETS.1);
    }
    fn lets_go(&mut self, i: usize) -> bool {
        let room = self.could_back(i);
        if room < LEAST {
            self.make_room(i, BACKS);
            return false;
        }
        let c = &mut self.cars[i];
        c.back = BACKS.min(room - 1.0);
        (c.halt_until, c.yields_at) = (self.now + LETS.0, self.now + LETS.1);
        true
    }

    // ---- who stands for long --------------------------------------------------------------------------------------------

    /// The car at the head of the row that this one stands in.
    fn head(&self, i: usize) -> usize {
        let mut head = i;
        for _ in 0..self.cars.len() {
            match self.cars[head].front_car.and_then(|id| self.index(id)) {
                Some(j) if self.cars[j].speed.abs() < STANDING && j != i => head = j,
                _ => break,
            }
        }
        head
    }
    /// Does it stand at a red light, right at the line or behind somebody else who waits there?
    fn at_red(&self, i: usize) -> bool {
        let c = &self.cars[i];
        let far = self.to_line(c);
        if self.graph.edges[c.edge].way || far > 25.0 || self.open(c.edge, self.next_turn(c)) {
            return false;
        }
        let first = || self.in_way(i, &self.route(i, 40.0), 25.0).into_iter().min_by(|a, b| a.gap.total_cmp(&b.gap));
        far < CLOSE
            || first().is_some_and(|a| match a.what {
                What::Car(_) => false,
                What::Thing(t) => {
                    let t = &self.things[t];
                    matches!(t.kind, Kind::Car | Kind::PlayerCar) && !t.empty && self.in_queue(c.edge, t)
                }
            })
    }
    /// Counts how long each car has stood without a red light before it, or another reason that one can see, and tells of it.
    pub(super) fn count_idle(&mut self) {
        for i in 0..self.cars.len() {
            let c = &self.cars[i];
            if c.speed.abs() > 1.0 {
                self.cars[i].idle = 0.0;
                continue;
            }
            if c.speed.abs() >= STANDING {
                continue;
            }
            let head = self.head(i);
            let h = &self.cars[head];
            if self.at_red(head) || h.turn.is_some() || self.now < h.halt_until {
                continue;
            }
            let idle = c.idle + COUNTS;
            if TOLD.iter().any(|t| c.idle < *t && idle >= *t) {
                let e = &self.graph.edges[c.edge];
                let (first, why) = (h.id, self.reason(self.head(i), true));
                let row = if first == c.id { String::new() } else { format!("behind car {first}, ") };
                let line = format!(
                    "car {} stands for {idle:.0} s at {:.0} in {} at {:.0} of {:.0} m: {row}{why}",
                    c.id,
                    c.at,
                    e.id,
                    c.s,
                    e.length()
                );
                let thing = match self.next_ahead(head) {
                    Some(Ahead { what: What::Thing(t), .. }) => Some(self.things[t].id),
                    _ => None,
                };
                self.jams.push((line, thing));
            }
            self.cars[i].idle = idle;
        }
    }
    /// What is right before a car.
    fn next_ahead(&self, i: usize) -> Option<Ahead> {
        let near = self.in_way(i, &self.route(i, 40.0), 30.0).into_iter().filter(|a| a.gap < 11.0);
        near.min_by(|a, b| a.gap.total_cmp(&b.gap))
    }
    /// Why the car at the head of a row stands.
    fn reason(&self, i: usize, further: bool) -> String {
        let c = &self.cars[i];
        if c.back > 0.0 {
            return "it backs".into();
        }
        if c.stops.is_some() || c.shy {
            return "danger ahead".into();
        }
        let first = self.next_ahead(i);
        let does = [
            (c.passing, " while it passes"),
            (c.stuck, ", stuck"),
            (c.aside.is_some() && !c.passing, ", not yet in the middle of its lane"),
            (self.now < c.retry_at, ", waits for a gap"),
            (self.graph.edges[c.edge].way, ", in a junction"),
            (self.siren(c).is_some(), ", a siren comes"),
            (c.yielded > 0.0, ", it stood for a siren"),
            (self.now < c.lets_at + 1.0, ", lets somebody past who is out in its lane"),
        ];
        let mut does: String = does.iter().filter(|d| d.0).map(|d| d.1).collect();
        if self.now < c.retry_at && !c.lacks.is_empty() {
            does += &format!(" ({})", c.lacks);
        }
        if c.lean.abs() > 0.3 {
            does += &format!(", {:.1} m to the right of its line", c.lean);
        }
        match first.map(|a| (a.what, a.gap)) {
            Some((What::Car(j), gap)) => {
                let o = &self.cars[j];
                let why = if further && o.speed.abs() < STANDING { format!(" ({})", self.reason(j, false)) } else { String::new() };
                return format!("car {} is {gap:.1} m before it at {:.0}, {:.1} m/s{why}{does}", o.id, o.at, o.speed);
            }
            Some((What::Thing(t), gap)) => {
                let t = &self.things[t];
                let who = if t.empty { "nobody in it" } else { "somebody in it or on foot" };
                let (still, across) = (self.stood(t), t.forward.dot(c.forward));
                return format!(
                    "{:?} {gap:.1} m before it at {:.0}, {who}, still for {still:.0} s, heading {across:.1}{does}",
                    t.kind, t.at
                );
            }
            None => {}
        }
        if self.graph.edges[c.edge].way || self.to_line(c) > CLOSE {
            return format!("nothing before it{does}");
        }
        let left = if self.next_turn(c) == Turn::Left { ", turning left" } else { "" };
        let why: String = match self.hold(i) {
            None => "nothing holds it".into(),
            Some(Hold::Light) => "red".into(),
            Some(Hold::Rule) => "it has not stopped at the line, or somebody is before it".into(),
            Some(Hold::Closed) => "the way ahead is closed".into(),
            Some(Hold::Claimed) => "somebody gets past something in the junction".into(),
            Some(Hold::First(id)) => format!("car {id} goes first"),
            Some(Hold::Crosses(id)) => {
                let place =
                    |o: &Car| format!("car {id} is on a way that crosses, at {:.0}, {:.1} m/s, still for {:.0} s", o.at, o.speed, o.still);
                self.car(id).map(place).unwrap_or_default()
            }
            Some(Hold::NoRoom) => "no room behind the junction".into(),
            Some(Hold::Stranger) => "somebody else crosses".into(),
        };
        format!("{why}{left}{does}")
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Held, Thing,
        tests::{lane, overlap, plan, street, thing},
    };
    use super::*;
    use crate::{
        dice::Dice,
        graph::{Class, Graph, Rule},
    };

    const DT: f32 = 0.1;

    fn touch(s: &Street) -> bool {
        let pairs = |i: usize| s.cars[..i].iter().map(move |b| (i, b));
        (0..s.cars.len()).flat_map(pairs).any(|(i, b)| overlap(plan(&s.cars[i]), plan(b)) > 0.1)
    }
    /// Puts a car so far beside its lane.
    fn beside(c: &mut Car, way: Vec2, by: f32) {
        for p in [&mut c.at, &mut c.front, &mut c.rear] {
            *p += right_of(way) * by;
        }
    }

    /// One is out in the lane of the other, beside a parked car and with somebody right behind it: nobody ever moved again.
    #[test]
    fn a_car_that_passes_something_goes_back_for_who_comes_with_a_queue_behind_it() {
        let mut s = street(5);
        let (l, against) = (lane(&s, "lane:0,1>0,2:0"), lane(&s, "lane:0,2>0,1:0"));
        let length = s.graph.edges[l].length();
        let a = s.add(0, l, 40.0, 0.0).unwrap();
        s.add(0, l, 31.0, 0.0).unwrap();
        let b = s.add(0, against, length - 48.0, 0.0).unwrap();
        let (at, way) = s.graph.edges[l].path.sample(43.0);
        let parked = Thing { empty: true, ..thing(Kind::Car, at, way) };
        let by = -at.distance(s.graph.edges[against].path.sample(length - 43.0).0);
        let c = &mut s.cars[0];
        c.aside = Some(Aside { start: c.odo - 8.0, full: c.odo - 1.0, back: c.odo + 9.0, end: c.odo + 17.0, by });
        c.passing = true;
        beside(c, way, by);
        let mut seconds = 0.0;
        while s.car(a).is_some_and(|c| c.edge == l && c.s < 60.0) || s.car(b).is_some_and(|c| c.edge == against) {
            s.step(DT, &[parked], &[]);
            seconds += DT;
            assert!(!touch(&s), "after {seconds:.1} s");
            let tell = |c: &Car| (c.s, c.still, c.back, c.passing, c.front_car);
            assert!(seconds < 100.0, "{:?}", s.cars.iter().map(tell).collect::<Vec<_>>());
        }
    }

    /// It met a bus, went back for it and stood askew half in its lane for ever: it took the parked cars at the kerb for cars behind it.
    #[test]
    fn a_car_that_goes_back_past_parked_cars_gets_all_the_way_into_its_lane() {
        let mut s = street(5);
        let l = lane(&s, "lane:0,1>0,2:0");
        s.graph.edges[l].class = Class::Downtown;
        let id = s.add(0, l, 60.0, 0.0).unwrap();
        let place = |s: &Street, far: f32, side: f32| {
            let (at, way) = s.graph.edges[l].path.sample(far);
            (at + right_of(way) * side, way)
        };
        let mut things: Vec<Thing> = (0..8)
            .map(|n| {
                let (at, way) = place(&s, 28.0 + 5.9 * n as f32, 2.8);
                Thing { id: 20 + n, empty: true, ..thing(Kind::Car, at, way) }
            })
            .collect();
        let by = -2.5;
        let c = &mut s.cars[0];
        c.aside = Some(Aside { start: c.odo - 14.5, full: c.odo - 7.5, back: c.odo + 3.0, end: c.odo + 11.0, by });
        c.passing = true;
        let (nose, way) = (60.0 + c.half.y, c.forward);
        beside(c, way, by);
        // The bus comes after it until it is out of the junction, and waits there.
        let half = Vec2::new(1.27, 6.0);
        let mut bus = nose + 1.4 + half.y;
        for step in 0..500 {
            let c = s.car(id).unwrap();
            let room = bus - half.y - c.s - c.half.y;
            if room > 1.6 && bus > 57.0 {
                bus -= 1.8 * DT;
            }
            let (at, way) = place(&s, bus, -3.3);
            things.truncate(8);
            things.push(Thing { id: 40, half, ..thing(Kind::Car, at, -way) });
            s.step(DT, &things, &[]);
            let c = s.car(id).unwrap();
            let hits = things.iter().any(|t| overlap(plan(c), (t.at, t.forward, t.half)) > 0.0);
            assert!(!hits, "after {step} steps at {:.1} m, {:.1} beside", c.s, c.offset(0.0));
            if c.aside.is_none() && c.offset(0.0).abs() < 0.3 {
                return;
            }
        }
        let c = s.car(id).unwrap();
        panic!("at {:.1} m, {:.1} m beside its lane, {:.1} s, room {:.1}", c.s, c.offset(0.0), c.still, s.room_behind(0));
    }

    #[test]
    fn of_two_cars_nose_to_nose_one_goes_back() {
        let mut s = street(5);
        let (l, against) = (lane(&s, "lane:0,1>0,2:0"), lane(&s, "lane:0,2>0,1:0"));
        let length = s.graph.edges[l].length();
        s.add(0, l, 40.0, 0.0).unwrap();
        s.add(0, against, length - 48.0, 0.0).unwrap();
        let (at, way) = s.graph.edges[l].path.sample(43.0);
        let by = -at.distance(s.graph.edges[against].path.sample(length - 43.0).0);
        s.cars[0].lean = by;
        beside(&mut s.cars[0], way, by);
        let (mut most, mut seconds) = (0, 0.0);
        while seconds < 14.0 {
            s.step(DT, &[], &[]);
            seconds += DT;
            most = most.max(s.cars.iter().filter(|c| c.back > 0.0).count());
            assert!(!touch(&s));
        }
        assert_eq!(most, 1, "{:?}", s.cars.iter().map(|c| (c.s, c.still, c.front_car)).collect::<Vec<_>>());
    }

    /// It had turned round before a queue and stood askew between the lanes, nose to nose with the next one in that queue, which had
    /// no room behind it. Nobody ever moved again, and the street filled up both ways.
    #[test]
    fn a_car_on_its_way_into_its_lane_makes_room_for_a_queue_it_meets() {
        let mut s = street(5);
        let (l, against) = (lane(&s, "lane:0,1>0,2:0"), lane(&s, "lane:0,2>0,1:0"));
        let length = s.graph.edges[l].length();
        let a = s.add(0, l, 40.0, 0.0).unwrap();
        s.add(0, against, length - 46.6, 0.0).unwrap();
        let (at, way) = s.graph.edges[l].path.sample(43.0);
        let between = at.distance(s.graph.edges[against].path.sample(length - 43.0).0);
        // Its left side is in the way of the right side of the others.
        let by = 0.9 - between;
        let c = &mut s.cars[0];
        c.aside = Some(Aside { start: f32::NEG_INFINITY, full: f32::NEG_INFINITY, back: c.odo + 1.0, end: c.odo + 10.0, by });
        beside(c, way, by);
        // The queue, which does not go back.
        let next = &s.cars[1];
        let shut = Thing { ..thing(Kind::Car, next.at - next.forward * 5.2, next.forward) };
        let mut seconds = 0.0;
        while s.car(a).is_some_and(|c| c.edge == l && c.s < 60.0) {
            s.step(DT, &[shut], &[]);
            seconds += DT;
            assert!(!touch(&s), "after {seconds:.1} s");
            let tell = |c: &Car| (c.s, c.still, c.back, c.aside, c.front_car);
            assert!(seconds < 60.0, "{:?}", s.cars.iter().map(tell).collect::<Vec<_>>());
        }
    }

    /// One comes out of a junction, the other stands at its line, too far to the left. The first one went back, into the middle of the
    /// junction, and shut it for those who had green.
    #[test]
    fn of_two_cars_nose_to_nose_the_one_in_the_junction_stays() {
        for shut_in in [false, true] {
            let mut s = street(5);
            let (l, over) = (lane(&s, "lane:0,1>1,1:0"), lane(&s, "turn:lane:2,1>1,1:0:lane:1,1>0,1:0"));
            let at_line = s.graph.edges[l].length() - 2.6;
            // The other one last: of two with as much room it is the one that goes back.
            let ids = [(l, at_line), (over, s.graph.edges[over].length() - 3.3)].map(|(e, at)| s.add(0, e, at, 0.0).unwrap());
            s.cars[1].held.push(Held { edge: over, left_at: None });
            let way = s.cars[0].forward;
            s.cars[0].lean = -2.8;
            beside(&mut s.cars[0], way, -2.8);
            // With something right behind it, it cannot go back.
            let behind = Thing { empty: true, ..thing(Kind::Car, s.cars[0].at - way * 6.0, way) };
            let things = if shut_in { vec![behind] } else { vec![] };
            let (mut first, mut seconds) = (None, 0.0);
            while seconds < 40.0 && s.car(ids[1]).is_some_and(|c| c.edge == over || c.s < 20.0) {
                s.step(DT, &things, &[]);
                seconds += DT;
                first = first.or(s.cars.iter().find(|c| c.back > 0.0).map(|c| (c.id, seconds)));
                assert!(!touch(&s), "after {seconds:.1} s");
                if shut_in && first.is_some() {
                    break;
                }
            }
            let tell = |c: &Car| (c.id, c.s, c.lean, c.still, c.front_car);
            let cars: Vec<_> = s.cars.iter().map(tell).collect();
            let who = ids[usize::from(shut_in)];
            assert!(first.is_some_and(|f| f.0 == who) && seconds < 40.0, "{who} goes back: {first:?}, {seconds:.1} s, {cars:?}");
        }
    }

    /// It stood for eight seconds, crept on, and stood again as soon as the siren behind it had halted: neither ever got away.
    #[test]
    fn who_has_stood_for_a_siren_that_does_not_get_past_drives_on() {
        let mut s = street(4);
        let l = lane(&s, "lane:0,1>0,2:0");
        s.add(0, l, 20.0, 0.5).unwrap();
        let (mut at, mut seconds) = (6.0, 0.0);
        while s.cars[0].edge == l && s.cars[0].s < 55.0 {
            // Right behind it, in fits and starts.
            let gap = s.cars[0].s - at;
            let speed = if gap > 8.0 { 5.0 } else { 0.0 };
            at += speed * DT;
            let (place, way) = s.graph.edges[l].path.sample(at);
            s.step(DT, &[Thing { siren: true, velocity: way * speed, ..thing(Kind::Car, place, way) }], &[]);
            seconds += DT;
            assert!(seconds < 40.0, "at {:.0} m, {:.1} s for sirens", s.cars[0].s, s.cars[0].yielded);
        }
    }

    /// It leaned to the kerb for a siren, against a parked car, and stood there for ever with a queue behind it.
    #[test]
    fn a_car_makes_room_for_a_siren_beside_parked_cars_and_drives_on() {
        for side in [2.6, 2.75, 2.9] {
            let mut s = street(5);
            let l = lane(&s, "lane:0,1>0,2:0");
            s.add(0, l, 20.0, 0.6).unwrap();
            let row = [20, 21, 22, 23].map(|id| {
                let (at, way) = s.graph.edges[l].path.sample(6.0 * id as f32 - 94.0);
                Thing { id, empty: true, ..thing(Kind::Car, at + right_of(way) * side, way) }
            });
            let (mut seconds, mut most) = (0.0, 0.0f32);
            while s.cars[0].edge == l && s.cars[0].s < 60.0 {
                let mut things = row.to_vec();
                if seconds < 12.0 {
                    let (at, way) = s.graph.edges[l].path.sample((s.cars[0].s - 12.0).max(1.0));
                    things.push(Thing { siren: true, velocity: way * 5.0, ..thing(Kind::Car, at, way) });
                }
                s.step(DT, &things, &[]);
                seconds += DT;
                most = most.max(s.cars[0].lean);
                let hits = row.iter().any(|t| overlap(plan(&s.cars[0]), (t.at, t.forward, t.half)) > 0.0);
                assert!(!hits && seconds < 35.0, "row {side} m off, {seconds:.1} s, at {:.0} m, {most:.2} m aside", s.cars[0].s);
            }
        }
    }

    #[test]
    fn a_car_that_stands_against_something_at_its_side_gets_away() {
        // A car that somebody has parked there meanwhile, and somebody on foot who leans against the door.
        for (kind, side, lean) in [(Kind::Car, 2.7, 0.9), (Kind::Walker, 1.2, 0.0)] {
            let mut s = street(5);
            let l = lane(&s, "lane:0,1>0,2:0");
            s.add(0, l, 20.0, 0.0).unwrap();
            let (at, way) = s.graph.edges[l].path.sample(20.5);
            let by = Thing { empty: kind == Kind::Car, ..thing(kind, at + right_of(way) * side, way) };
            s.cars[0].lean = lean;
            beside(&mut s.cars[0], way, lean);
            let steps = (0..200).take_while(|_| {
                s.step(DT, &[by], &[]);
                s.cars[0].s < 30.0
            });
            assert!(steps.count() < 200, "{kind:?}: at {:.1} m, {:.2} m aside", s.cars[0].s, s.cars[0].lean);
        }
    }

    /// It turned out past them, leaned back towards them, and stood there with a queue behind it.
    #[test]
    fn a_car_gets_past_the_player_who_stands_in_the_road() {
        for side in [-0.6, 0.0, 0.6] {
            let mut s = street(5);
            let l = lane(&s, "lane:0,1>0,2:0");
            s.add(0, l, 20.0, 0.6).unwrap();
            let (at, way) = s.graph.edges[l].path.sample(45.0);
            let player = thing(Kind::Player, at + right_of(way) * side, way);
            let mut seconds = 0.0;
            while s.cars[0].edge == l && s.cars[0].s < 60.0 {
                s.step(DT, &[player], &[]);
                seconds += DT;
                let c = &s.cars[0];
                assert!(overlap(plan(c), (player.at, way, player.half)) <= 0.0, "{side}: after {seconds:.1} s");
                assert!(seconds < 45.0, "{side}: at {:.1} m, {:.2} m aside, {}", c.s, c.off_line(), c.passing);
            }
        }
    }

    /// Somebody left their car right before it, and with a queue behind it there was no room to turn out.
    #[test]
    fn a_row_goes_back_so_that_the_first_one_can_turn_out_past_an_empty_car() {
        let mut s = street(5);
        let l = lane(&s, "lane:0,1>0,2:0");
        let ids = [50.0, 42.8, 35.6].map(|at| s.add(0, l, at, 0.0).unwrap());
        let (at, way) = s.graph.edges[l].path.sample(50.0 + s.cars[0].half.y + 1.8 + 2.1);
        let left = Thing { empty: true, ..thing(Kind::Car, at, way) };
        let mut seconds = 0.0;
        while ids.iter().any(|id| s.car(*id).is_some_and(|c| c.edge == l && c.s < 70.0)) {
            s.step(DT, &[left], &[]);
            seconds += DT;
            assert!(!touch(&s) && s.cars.iter().all(|c| overlap(plan(c), (at, way, left.half)) <= 0.0), "after {seconds:.1} s");
            let tell = |c: &Car| (c.s, c.still, c.back, c.passing, c.stuck);
            assert!(seconds < 80.0, "{:?}", s.cars.iter().map(tell).collect::<Vec<_>>());
        }
    }

    #[test]
    fn who_gets_past_something_at_a_junction_is_let_through_by_the_others_there() {
        let mut s = street(5);
        let (l, against) = (lane(&s, "lane:0,2>1,2:0"), lane(&s, "lane:2,2>1,2:0"));
        for lane in [l, against] {
            s.add(0, lane, s.graph.edges[lane].length() - 8.0, 0.0).unwrap();
        }
        assert!(s.may_go(1));
        s.cars[0].claims = (s.now + 5.0, s.now + 9.0);
        assert!(!s.may_go(1) && !s.claimed(&s.cars[0]));
    }

    /// Seventeen cars stood behind one that somebody had wedged against another: it reported a speed, so nobody took it for standing.
    #[test]
    fn a_car_that_reports_a_speed_but_does_not_move_is_passed_too() {
        let mut s = street(5);
        let l = lane(&s, "lane:0,1>0,2:0");
        s.add(0, l, 20.0, 0.6).unwrap();
        let (at, way) = s.graph.edges[l].path.sample(55.0);
        let wedged = Thing { velocity: way * 1.5, ..thing(Kind::Car, at, way) };
        let past = (0..500).any(|_| {
            s.step(DT, &[wedged], &[]);
            assert!(overlap(plan(&s.cars[0]), (at, way, wedged.half)) <= 0.0);
            s.cars[0].edge == l && s.cars[0].s > 70.0
        });
        assert!(past, "at {:.1} m, {:?}", s.cars[0].s, s.still);
        // One that drives is not taken for that.
        let mut s = street(5);
        for n in 0..60 {
            s.step(DT, &[Thing { at: at + way * n as f32 * DT, velocity: way, ..wedged }], &[]);
            assert!(s.things[0].velocity == way && s.stood(&s.things[0]) < 1.0);
        }
    }

    /// The driver had got out for a look at a police car that stood there. Back in the lane the car had yet to come to its middle,
    /// could not, and never thought of anything else: whole rows waited behind it for minutes.
    #[test]
    fn a_car_that_comes_back_into_its_lane_right_behind_something_passes_it() {
        let mut s = street(5);
        let l = lane(&s, "lane:0,1>0,2:0");
        let (at, way) = s.graph.edges[l].path.sample(24.0);
        let stands = Thing { siren: true, ..thing(Kind::Car, s.graph.edges[l].path.sample(38.0).0, way) };
        let id = s.put(0, at + right_of(way) * 0.6, way, 0.0).unwrap();
        let past = (0..600).any(|_| {
            s.step(DT, &[stands], &[]);
            assert!(overlap(plan(&s.cars[0]), (stands.at, way, stands.half)) <= 0.0);
            s.car(id).is_some_and(|c| c.edge == l && c.s > 52.0)
        });
        let c = &s.cars[0];
        assert!(past, "{:.1} m, {:.1} beside, {:?}, held up {:.0} s", c.s, c.lean, c.aside, c.held_up);
    }

    #[test]
    fn who_waits_for_a_gap_and_cannot_use_it_does_not_hold_up_the_others_for_ever() {
        let mut s = street(5);
        let (l, against) = (lane(&s, "lane:0,2>1,2:0"), lane(&s, "lane:2,2>1,2:0"));
        let ways = [lane(&s, "turn:lane:0,2>1,2:0:lane:1,2>1,1:0"), lane(&s, "turn:lane:2,2>1,2:0:lane:1,2>0,2:0")];
        for (i, lane) in [l, against].into_iter().enumerate() {
            s.add(0, lane, s.graph.edges[lane].length() - 3.0, 0.0).unwrap();
            s.cars[i].ahead = [ways[i]].into();
            s.plan(i);
        }
        assert_eq!(s.hold(1), None);
        s.cars[0].waited = 25.0;
        assert_eq!(s.hold(1), Some(Hold::First(s.cars[0].id)));
        s.cars[0].waited = 40.0;
        assert_eq!(s.hold(1), None);
    }

    /// Two lanes led into one, and the one that rolled never let anybody in from the other.
    #[test]
    fn who_comes_from_the_next_lane_gets_a_gap_soon_and_again_later() {
        let mut s = street(5);
        let [own, beside, across] = ["lane:1,0>1,1:0", "lane:1,0>1,1:1", "lane:0,1>1,1:0"].map(|id| lane(&s, id));
        s.add(0, own, 100.0, 0.0).unwrap();
        for (waited, expected) in [(3.0, [false, false]), (8.0, [true, false]), (22.0, [false, true]), (40.0, [true, false])] {
            s.cars[0].waited = waited;
            assert_eq!([beside, across].map(|l| s.gets_a_gap(&s.cars[0], l)), expected, "after {waited} s");
        }
    }

    /// It passed the first one and came back to the kerb against the next, or had turned out so far back that it never tried again.
    #[test]
    fn a_bicycle_gets_past_parked_cars_one_behind_the_other() {
        for turned_out in [false, true] {
            let mut s = street(5);
            let l = lane(&s, "lane:0,1>0,2:0");
            let id = s.add(17, l, 15.0, 0.0).unwrap();
            let parked = |id: u64, s: &Street, far: f32, side: f32| {
                let (at, way) = s.graph.edges[l].path.sample(far);
                Thing { id, empty: true, ..thing(Kind::Car, at + right_of(way) * side, way) }
            };
            let first = if turned_out { 15.0 + s.cars[0].half.y + 2.3 } else { 30.0 };
            let row = [parked(20, &s, first, 0.3), parked(21, &s, first + 9.0, 2.0)];
            if turned_out {
                s.cars[0].aside = Some(Aside { start: -14.0, full: -5.0, back: 30.0, end: 38.0, by: -0.4 });
                s.cars[0].passing = true;
            }
            let mut seconds = 0.0;
            while s.car(id).is_some_and(|c| c.edge == l && c.s < 60.0) {
                s.step(DT, &row, &[]);
                seconds += DT;
                let c = &s.cars[0];
                let hits = row.iter().any(|t| overlap(plan(c), (t.at, t.forward, t.half)) > 0.0);
                assert!(!hits && seconds < 50.0, "{turned_out}: {seconds:.1} s, {:.1} m, {:?}, {:.1}", c.s, c.aside, c.lean);
            }
        }
    }

    /// The first of two bicycles stood against a parked car, and the other had turned out right behind it.
    #[test]
    fn one_that_turned_out_behind_another_goes_back_with_it() {
        let mut s = street(5);
        let l = lane(&s, "lane:0,1>0,2:0");
        s.add(0, l, 50.0, 0.0).unwrap();
        s.add(0, l, 42.8, 0.0).unwrap();
        s.cars[1].aside = Some(Aside { start: -2.0, full: -1.0, back: 90.0, end: 100.0, by: 0.4 });
        s.cars[1].passing = true;
        assert!(!s.make_room(0, 6.0) && s.cars[1].back > 0.5, "{:.1} m", s.cars[1].back);
    }

    /// An empty car stood right behind the line, and too many came the other way for a gap that was long enough.
    #[test]
    fn a_car_gets_past_an_empty_one_in_a_junction_against_a_stream_of_others() {
        let mut s = street(5);
        let (l, against) = (lane(&s, "lane:0,2>1,2:0"), lane(&s, "lane:2,2>1,2:0"));
        let (way, back) = (lane(&s, "turn:lane:2,2>1,2:0:lane:1,2>0,2:0"), lane(&s, "lane:1,2>0,2:0"));
        let length = s.graph.edges[l].length();
        let id = s.add(0, l, length - 30.0, 0.5).unwrap();
        let (end, along) = s.graph.edges[l].path.sample(length);
        let left = Thing { empty: true, ..thing(Kind::Car, end + along * 4.0, right_of(along)) };
        for step in 0..700 {
            if step % 30 == 0 && s.add(0, against, 20.0, 0.8).is_some() {
                let last = s.cars.len() - 1;
                s.cars[last].ahead = [way].into();
                s.plan(last);
            }
            let gone: Vec<u32> = s.cars.iter().filter(|c| c.id != id && c.edge == back && c.s > 60.0).map(|c| c.id).collect();
            for id in gone {
                s.take(id);
            }
            s.step(DT, &[left], &[]);
            let c = s.car(id).unwrap();
            assert!(!touch(&s) && overlap(plan(c), (left.at, left.forward, left.half)) <= 0.0, "after {step} steps");
            if c.edge != l && s.graph.edges[c.edge].lane && !s.graph.edges[c.edge].way {
                assert!(c.edge != back, "it turned round after {step} steps");
                return;
            }
        }
        let c = s.car(id).unwrap();
        panic!("at {:.1} of {length:.1} m, {:.1} s, {}, {:?}", c.s, c.held_up, c.passing, c.claims);
    }

    /// A car that was passing something in a junction stood there for ever: it never went back over the line.
    #[test]
    fn a_car_goes_back_out_of_a_junction_with_another_one_behind_it() {
        let mut s = street(8);
        let (l, way) = (lane(&s, "lane:0,1>1,1:0"), lane(&s, "turn:lane:0,1>1,1:0:lane:1,1>2,1:0"));
        let length = s.graph.edges[l].length();
        for (i, before) in [4.0, 13.0].into_iter().enumerate() {
            s.add(0, l, length - before, 0.0).unwrap();
            // Neither minds the light.
            s.cars[i].reckless_until = 1e9;
            s.cars[i].ahead = [way].into();
            s.plan(i);
        }
        let c = &mut s.cars[0];
        (c.go, c.gate) = (true, Some(l));
        c.held.push(Held { edge: way, left_at: None });
        // Over the line, and then a wall right before it.
        let there = (0..200).any(|_| {
            s.step(DT, &[], &[]);
            s.cars[0].edge == way && s.cars[0].s > 5.0
        });
        assert!(there && s.came_from(&s.cars[0]) == Some(l));
        s.cars[0].speed = 0.0;
        let (at, forward) = (s.cars[0].at, s.cars[0].forward);
        let wall = Thing { half: Vec2::new(0.3, 9.0), ..thing(Kind::Junk, at + forward * 3.2, right_of(forward)) };
        let back = (0..400).any(|_| {
            if s.cars[0].back <= 0.0 && s.make_room(0, 9.0) {
                s.cars[0].back = 9.0;
            }
            s.step(DT, &[wall], &[]);
            assert!(!touch(&s));
            s.cars[0].edge == l && s.cars[0].ahead.front() == Some(&way)
        });
        assert!(back, "{:?}", s.cars.iter().map(|c| (c.edge == l, c.s, c.still, c.back)).collect::<Vec<_>>());
    }

    /// Somebody got out in the middle of the lights, and the next one stood right over the line for as long as that car was there.
    #[test]
    fn a_car_right_over_the_line_gets_past_an_empty_one_in_the_middle_of_the_junction() {
        let mut s = street(8);
        let (l, way) = (lane(&s, "lane:0,1>1,1:0"), lane(&s, "turn:lane:0,1>1,1:0:lane:1,1>2,1:0"));
        // A street with parked cars, as in the middle of the city.
        for e in [l, way, s.graph.edges[way].next[0]] {
            s.graph.edges[e].class = Class::Downtown;
        }
        s.add(0, l, s.graph.edges[l].length() - 4.0, 0.0).unwrap();
        let c = &mut s.cars[0];
        (c.ahead, c.go, c.gate) = ([way].into(), true, Some(l));
        c.held.push(Held { edge: way, left_at: None });
        // Only until it is over the line.
        c.reckless_until = 1e9;
        s.plan(0);
        let there = (0..200).any(|_| {
            s.step(DT, &[], &[]);
            s.cars[0].edge == way && s.cars[0].s > 1.0
        });
        assert!(there);
        (s.cars[0].speed, s.cars[0].reckless_until) = (0.0, 0.0);
        let (at, along) = s.graph.edges[way].path.sample(s.cars[0].s + 8.1);
        let forward = along * 0.3 - right_of(along) * 0.954;
        let left = Thing { empty: true, ..thing(Kind::Car, at - right_of(along) * 1.85, forward) };
        let mut seconds = 0.0;
        while [l, way].contains(&s.cars[0].edge) || s.cars[0].s < 8.0 {
            s.step(DT, &[left], &[]);
            seconds += DT;
            let c = &s.cars[0];
            assert!(overlap(plan(c), (left.at, left.forward, left.half)) <= 0.0, "after {seconds:.1} s");
            assert!(seconds < 60.0, "at {:.1} m, {:.1} s, {:.1}, {}, {}", c.s, c.held_up, c.back, c.passing, c.stuck);
        }
    }

    /// A police car stopped right behind the lights with its crew out, and the way past it was taken by somebody at the red light. The
    /// next car backed into the middle of the junction for room to turn out, and the street across missed a whole green.
    #[test]
    fn a_car_behind_an_empty_one_right_after_a_junction_does_not_shut_it() {
        let mut s = street(8);
        let (l, way) = (lane(&s, "lane:0,1>1,1:0"), lane(&s, "turn:lane:0,1>1,1:0:lane:1,1>2,1:0"));
        let exit = lane(&s, "lane:1,1>2,1:0");
        let across = [0, 1].map(|k| {
            let ids = [format!("lane:1,2>1,1:{k}"), format!("turn:lane:1,2>1,1:{k}:lane:1,1>1,0:{k}"), format!("lane:1,1>1,0:{k}")];
            ids.map(|id| lane(&s, &id))
        });
        let id = s.add(0, l, s.graph.edges[l].length() - 4.0, 0.0).unwrap();
        let c = &mut s.cars[0];
        (c.ahead, c.go, c.gate) = ([way].into(), true, Some(l));
        c.held.push(Held { edge: way, left_at: None });
        // Only until it is over the line.
        c.reckless_until = 1e9;
        s.plan(0);
        let there = (0..200).any(|_| {
            s.step(DT, &[], &[]);
            s.cars[0].edge == way && s.cars[0].s > 1.0
        });
        assert!(there);
        s.cars[0].reckless_until = 0.0;
        let (at, along) = s.graph.edges[exit].path.sample(4.6);
        let police = Thing { empty: true, ..thing(Kind::Car, at, along) };
        let against = lane(&s, "lane:2,1>1,1:0");
        let (at, along) = s.graph.edges[against].path.sample(s.graph.edges[against].length() - 2.7);
        let waits = Thing { id: 10, ..thing(Kind::Car, at, along) };
        let tell = |s: &Street| {
            let c = s.car(id).unwrap();
            format!("at {:.1} m of {}, back {:.1}, {}, {}", c.s, s.graph.edges[c.edge].id, c.back, c.passing, c.lacks)
        };
        let check = |s: &Street| {
            let c = s.car(id).unwrap();
            let hits = |t: &Thing| overlap(plan(c), (t.at, t.forward, t.half)) > 0.0;
            assert!(!touch(s) && !hits(&police) && (s.things.len() < 2 || !hits(&waits)), "{}", tell(s));
        };
        let mut came = 0;
        for step in 0..700 {
            if step % 40 == 0 {
                let [from, over, _] = across[step / 40 % 2];
                if s.add(0, from, s.graph.edges[from].length() - 60.0, 0.5).is_some() {
                    let last = s.cars.len() - 1;
                    s.cars[last].ahead = [over].into();
                    s.plan(last);
                }
            }
            let gone = |c: &&Car| across.iter().any(|a| a[2] == c.edge) && c.s > 30.0;
            let gone: Vec<u32> = s.cars.iter().filter(gone).map(|c| c.id).collect();
            for id in gone {
                came += 1;
                s.take(id);
            }
            s.step(DT, &[police, waits], &[]);
            check(&s);
        }
        assert!(came >= 5, "only {came} came across, and it stands {}", tell(&s));
        // The one at the light has gone: now it gets past.
        let past = (0..600).any(|_| {
            s.step(DT, &[police], &[]);
            check(&s);
            s.car(id).is_some_and(|c| c.edge == exit && c.s > 14.0)
        });
        assert!(past, "it stands {}", tell(&s));
    }

    /// A parked car was pushed into the lane 15 m before a stop sign. Whoever came back into the lane past the line needed a grant
    /// for that, which a stop sign only gives to those who stand at the line: whole rows waited for minutes.
    #[test]
    fn a_car_gets_past_an_empty_one_that_lies_across_the_lane_before_a_stop_sign() {
        for before in [15.0, 8.0] {
            let mut s = street(5);
            let (l, way) = (lane(&s, "lane:0,0>0,1:0"), lane(&s, "turn:lane:0,0>0,1:0:lane:0,1>0,2:0"));
            assert_eq!(s.graph.junctions[s.graph.edges[l].junction].rule, Rule::Stop);
            let length = s.graph.edges[l].length();
            s.add(0, l, length - 60.0, 0.5).unwrap();
            s.cars[0].ahead = [way].into();
            s.plan(0);
            let (at, along) = s.graph.edges[l].path.sample(length - before);
            let forward = right_of(along) * 0.8 - along * 0.6;
            let left = Thing { empty: true, half: Vec2::new(0.85, 1.9), ..thing(Kind::Car, at, forward) };
            let mut seconds = 0.0;
            while s.cars[0].edge == l {
                s.step(DT, &[left], &[]);
                seconds += DT;
                let c = &s.cars[0];
                assert!(overlap(plan(c), (left.at, left.forward, left.half)) <= 0.0, "{before}: after {seconds:.1} s");
                assert!(seconds < 32.0, "{before}: at {:.1} m, {}, {}", c.s, c.passing, c.lacks);
            }
            assert_eq!(s.cars[0].edge, way, "{before}: it turned round");
        }
    }

    #[test]
    fn the_log_tells_who_stands_without_a_reason_and_not_who_was_asked_to() {
        let mut s = street(3);
        let l = lane(&s, "lane:0,1>0,2:0");
        let id = s.add(0, l, 30.0, 0.0).unwrap();
        let (at, way) = s.graph.edges[l].path.sample(40.0);
        let wall = Thing { half: Vec2::new(0.3, 9.0), ..thing(Kind::Junk, at, right_of(way)) };
        for _ in 0..400 {
            // Too long to turn round.
            s.cars[0].half.y = 3.1;
            s.step(DT, &[wall], &[]);
        }
        assert!(s.jams.len() == 1 && s.jams[0].0.contains("Junk") && s.jams[0].0.contains("lane:0,1>0,2:0"), "{:?}", s.jams);
        s.jams.clear();
        s.halt(id, 60.0);
        s.cars[0].idle = 0.0;
        (0..400).for_each(|_| s.step(DT, &[wall], &[]));
        assert!(s.jams.is_empty(), "{:?}", s.jams);
    }

    /// Somebody else's car: it follows the lanes, stops for what is before it, and knows nothing of who goes first.
    struct Stranger {
        edge: usize,
        s: f32,
        speed: f32,
        stood: f32,
        siren: bool,
    }
    impl Stranger {
        fn new(s: &Street, dice: &mut Dice, near: Vec2, siren: bool) -> Stranger {
            let free = |e: usize| {
                let e = &s.graph.edges[e];
                let at = e.path.sample(12.0).0;
                let clear = s.cars.iter().all(|c| c.at.distance(at) > 14.0) && s.things.iter().all(|t| t.at.distance(at) > 14.0);
                e.lane && !e.way && e.length() > 40.0 && at.distance(near) < 130.0 && clear
            };
            let edge = std::iter::repeat_with(|| dice.below(s.graph.edges.len())).take(100_000).find(|e| free(*e));
            Stranger { edge: edge.expect("a free lane"), s: 12.0, speed: 0.0, stood: 0.0, siren }
        }
        fn thing(&self, s: &Street, id: u64) -> Thing {
            let (at, way) = s.graph.edges[self.edge].path.sample(self.s);
            Thing { id, siren: self.siren, velocity: way * self.speed, ..thing(Kind::Car, at, way) }
        }
        fn step(&mut self, s: &Street, dice: &mut Dice, id: u64) {
            let me = self.thing(s, id);
            let e = &s.graph.edges[self.edge];
            let before = |at: Vec2, reach: f32| {
                let to = at - me.at;
                (0.0..reach + 5.0).contains(&to.dot(me.forward)) && to.perp_dot(me.forward).abs() < 2.0
            };
            let stop = 2.0 + self.speed * self.speed / 6.0;
            let blocked = s.cars.iter().any(|c| before(c.at, stop)) || s.things.iter().any(|t| t.id != id && before(t.at, stop));
            // One without a siren minds the lights.
            let line = e.length() - self.s - 2.6;
            let red = !self.siren && !e.way && line > 0.0 && line < stop && !s.open(self.edge, Turn::Straight);
            let want = if blocked || red { 0.0 } else { 9.0 };
            self.speed += (want - self.speed).clamp(-7.0 * DT, 3.0 * DT);
            self.stood = if self.speed < 0.2 && !red { self.stood + DT } else { 0.0 };
            self.s += self.speed * DT;
            if self.s > e.length() {
                self.s -= e.length();
                self.edge = e.next[dice.below(e.next.len())];
            }
        }
    }

    /// Needs the exported city, which `tools/fetch-assets.mjs` fetches; without it there is nothing to test.
    #[test]
    fn nobody_stands_for_long_in_the_real_city_with_everything_that_is_in_the_streets() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/imported/city-export/graph.json");
        let Ok(text) = std::fs::read_to_string(file) else {
            eprintln!("SKIPPED: no {file}");
            return;
        };
        for (seed, near) in [(1, Vec2::new(300.0, 254.0)), (2, Vec2::new(126.0, 84.0))] {
            let mut s = Street::new(Graph::read(&text).unwrap(), &[], seed);
            let mut dice = Dice(seed);
            // Left in the middle of a street, left right behind a junction, and the player's own with them in it.
            let mut lanes: Vec<usize> = (0..s.graph.edges.len())
                .filter(|&e| s.graph.edges[e].lane && !s.graph.edges[e].way && s.graph.edges[e].length() > 70.0)
                .collect();
            lanes.sort_by(|a, b| s.middles[*a].0.distance(near).total_cmp(&s.middles[*b].0.distance(near)));
            let stands = [(lanes[0], 0.5, Kind::Car), (lanes[5], 0.06, Kind::Car), (lanes[9], 0.7, Kind::PlayerCar)];
            let mut stays: Vec<Thing> = vec![];
            for (n, (e, part, kind)) in stands.into_iter().enumerate() {
                let path = &s.graph.edges[e].path;
                let (at, way) = path.sample(s.graph.edges[e].length() * part);
                stays.push(Thing { id: 100 + n as u64, empty: kind == Kind::Car, ..thing(kind, at, way) });
            }
            // People cross in the middle of three other streets, to and fro.
            let walks: Vec<(Vec2, Vec2)> = [2, 7, 12].map(|n| s.graph.edges[lanes[n]].path.sample(30.0)).to_vec();
            s.things = stays.clone();
            let mut others: Vec<Stranger> = (0..4).map(|n| Stranger::new(&s, &mut dice, near, n == 0)).collect();
            let (mut longest, mut tale) = ((0.0, String::new()), vec![]);
            for step in 0..2400 {
                if step % 8 == 0 {
                    s.populate(near, 26, if step < 80 { 26 } else { 3 }, &|p| p.distance(near) > 60.0 || step < 80);
                    for id in s.surplus(near, &|_| false) {
                        s.take(id);
                    }
                }
                let mut things = stays.clone();
                for (n, (at, way)) in walks.iter().enumerate() {
                    // 12 s to cross, 18 s on the pavement.
                    let time = (step as f32 * DT + 10.0 * n as f32) % 60.0;
                    let (off, v) = match time {
                        t if t < 12.0 => (t - 6.0, 1.0),
                        t if t < 30.0 => (6.0, 0.0),
                        t if t < 42.0 => (36.0 - t, -1.0),
                        _ => (-6.0, 0.0),
                    };
                    let across = right_of(*way) * 1.2;
                    let walker = thing(Kind::Walker, *at + across * off, *way);
                    things.push(Thing { id: 200 + n as u64, velocity: across * v, on_road: off.abs() < 5.5, ..walker });
                }
                for (n, o) in others.iter_mut().enumerate() {
                    o.step(&s, &mut dice, 300 + n as u64);
                    if o.stood > 25.0 {
                        *o = Stranger::new(&s, &mut dice, near, o.siren);
                    }
                    things.push(o.thing(&s, 300 + n as u64));
                }
                s.step(DT, &things, &[]);
                if let Some(c) = s.cars.iter().max_by(|a, b| a.idle.total_cmp(&b.idle)).filter(|c| c.idle > longest.0) {
                    longest = (c.idle, format!("car {} in {} at {:.0}", c.id, s.graph.edges[c.edge].id, c.s));
                    if c.idle > 20.0 {
                        let (time, siren, lamp) = (step as f32 * DT, s.siren(c), s.lamp(c.edge));
                        let aside = (c.lean, c.kerb, c.yielded);
                        tale.push(format!("{time:.0} s: {longest:?}, {:.1} m/s, siren {siren:?}, aside {aside:.1?}, {lamp:?}", c.speed));
                    }
                }
            }
            assert!(longest.0 < 45.0, "round {near}: {longest:?}\n{:#?}\n{}", s.jams, tale.join("\n"));
        }
    }
}
