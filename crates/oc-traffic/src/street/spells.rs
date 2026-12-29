//! Past something that stands in a lane there is only the lane against it. Whoever finds no gap there gets a turn: those who come
//! stop before the narrow place for a while, and then it is theirs again.

use super::{Aside, Car, STANDING, Span, Street, Stretch};
use glam::Vec2;

/// Who has stood for so long without a gap asks for a turn.
const ASKS: f32 = 6.0;
/// Cars turn out for so many seconds, and whoever is out by then gets past. After that nobody asks for so many seconds.
const OURS: f64 = 9.0;
const THEIRS: f64 = 16.0;
/// Room between the narrow place and those who wait before it, and how hard they brake for it at most. Who is nearer drives on.
const LINE: f32 = 3.0;
const BRAKES: f32 = 3.0;
/// Nobody stands there for longer than this: then something has gone wrong. They have so many seconds to get on after that.
const LONGEST: f64 = 25.0;
const GETS_ON: f64 = 10.0;
/// So much room beside the way past, or between it and what stands there, belongs to people on foot, for the next seconds too.
const PEOPLE: f32 = 1.0;
const WALKS: f32 = 4.0;

/// The part of the lane `lane` where somebody drives who comes the other way: whoever is in that lane gets to `from` first.
#[derive(Clone, Copy, Debug)]
pub(super) struct Narrow {
    pub lane: usize,
    pub from: f32,
    pub to: f32,
}
/// Until then those in the lane wait before it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spell {
    narrow: Narrow,
    until: f64,
}

impl Street {
    pub(super) fn end_spells(&mut self) {
        let now = self.now;
        self.spells.retain(|s| now < s.until + THEIRS);
    }

    /// What a car that drives beside its lane like this needs of the lane against it, if anything.
    pub(super) fn narrow(&self, c: &Car, aside: &Aside) -> Option<Narrow> {
        let e = &self.graph.edges[c.edge];
        let (far, (lane, _)) = (e.oncoming?, e.against?);
        // Half of another car, and some room between the two.
        if c.half.x + 1.25 - aside.by < far {
            return None;
        }
        let path = &self.graph.edges[lane].path;
        let place = |odo: f32| path.project(e.path.sample(c.s + odo - c.odo).0).0;
        Some(Narrow { lane, from: place(aside.end) - LINE, to: place(aside.start) })
    }

    /// Places that somebody has a turn at (true), or where somebody is out just now.
    pub(super) fn narrows(&self) -> impl Iterator<Item = (Narrow, bool)> + '_ {
        let now = self.now;
        let turns = self.spells.iter().filter(move |s| now < s.until).map(|s| (s.narrow, true));
        let out = |c: &&Car| c.passing && c.aside.is_some_and(|a| c.odo < a.back || c.off_line().abs() > 0.5);
        turns.chain(self.cars.iter().filter(out).filter_map(|c| c.over).map(|n| (n, false)))
    }
    /// A car's route as far as it matters for [`Street::held`]: empty when there is no narrow place at all.
    pub(super) fn route_to_narrows(&self, i: usize) -> Vec<Stretch> {
        if self.narrows().next().is_some() { self.route(i, 130.0) } else { vec![] }
    }
    /// A car waits before a narrow place now, or drives up to one.
    pub(super) fn lets(&mut self, i: usize) {
        let c = &mut self.cars[i];
        // The time runs on while the light at the end of its lane changes.
        if c.speed.abs() >= STANDING || self.now > c.lets_at + GETS_ON {
            c.lets_from = self.now;
        }
        c.lets_at = self.now;
    }
    /// How far a car can go until it waits before a narrow place, if it does: for whoever has a turn, and unless `turn`, for whoever
    /// is out there.
    pub(super) fn held(&self, c: &Car, route: &[Stretch], turn: bool) -> Option<f32> {
        let enough = self.now > c.lets_from + LONGEST && self.now <= c.lets_at + GETS_ON;
        let busy = c.passing || c.past.is_some() || c.turn.is_some() || self.now < c.flee_until;
        if busy || enough || route.is_empty() {
            return None;
        }
        let stop = |n: Narrow| {
            let base = route.iter().find(|r| r.0 == n.lane)?.1;
            let far = base + n.from - c.half.y;
            // Its tail would be in the junction, or it is there already, or it cannot stop any more.
            let late = n.from < 2.0 * c.half.y + 1.0 || far < -0.5 || c.speed * c.speed > 2.0 * BRAKES * far.max(0.5);
            (!late).then_some(far.max(0.0))
        };
        self.narrows().filter(|n| n.1 || !turn).filter_map(|n| stop(n.0)).min_by(f32::total_cmp)
    }

    /// A car that has waited for long asks for a turn on one of these ways. True when it has one now.
    pub(super) fn asks(&mut self, i: usize, route: &[Stretch], asides: &[Aside]) -> bool {
        let c = &self.cars[i];
        if c.held_up < ASKS {
            return false;
        }
        // Not where it would not help: with something in the way over there, or somebody else who drives.
        let helps = |a: &&Aside| self.clear_of_things(i, route, a, WALKS);
        let Some(narrow) = asides.iter().filter(helps).find_map(|a| self.narrow(c, a)) else { return false };
        let now = self.now;
        let same = |s: &&mut Spell| s.narrow.lane == narrow.lane && s.narrow.from < narrow.to && narrow.from < s.narrow.to;
        match self.spells.iter_mut().find(same) {
            // Theirs until this is over; or ours already.
            Some(s) => now < s.until,
            None => {
                self.spells.push(Spell { narrow, until: now + OURS });
                true
            }
        }
    }

    /// Is somebody on foot on the road, or will be soon, between what stands there and the far side of a car that passes it, so far
    /// beside its lane?
    pub(super) fn somebody_there(&self, c: &Car, route: &[Stretch], by: f32, run: &Span) -> bool {
        let reach = c.half.x + PEOPLE;
        let (low, high) = (run.left.min(by - reach), run.right.max(by + reach));
        // Up to where it is nearly back in its lane.
        let end = run.far + 1.6 * c.half.y + 4.5;
        let there = |at: Vec2, half: Vec2, y: f32| {
            let span = self.span(route, at, Vec2::Y, half, y);
            span.is_some_and(|s| s.far > c.half.y && s.near < end && s.right > low && s.left < high)
        };
        let near = |at: Vec2| at.distance_squared(c.at) < (end + 10.0).powi(2);
        let mut people = self.things.iter().filter(|t| t.person() && t.on_road && near(t.at));
        people.any(|t| (0..=(WALKS * 2.0) as usize).any(|n| there(t.at + t.velocity * (n as f32 / 2.0), t.half, t.y)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Kind, Thing,
        tests::{lane, overlap, plan, street, thing},
    };
    use super::*;
    use crate::graph::right_of;

    const DT: f32 = 0.1;
    /// Where the ambulance stands, and where whoever is past it is back in the lane.
    const THERE: f32 = 60.0;
    const PAST: f32 = 76.0;

    /// Something so far along a lane and so far to the right of its middle.
    fn on(s: &Street, lane: usize, far: f32, side: f32, t: Thing) -> Thing {
        let (at, way) = s.graph.edges[lane].path.sample(far);
        Thing { at: at + right_of(way) * side, forward: way, ..t }
    }
    /// Its crew is out.
    fn ambulance(s: &Street, lane: usize, kind: Kind) -> Thing {
        on(s, lane, THERE, 0.2, Thing { half: Vec2::new(1.1, 3.15), empty: true, ..thing(kind, Vec2::ZERO, Vec2::Y) })
    }
    /// A police car with its driver, right behind it.
    fn patrol(s: &Street, lane: usize) -> Thing {
        on(s, lane, THERE - 7.6, 0.0, Thing { id: 10, half: Vec2::new(0.95, 2.4), ..thing(Kind::Car, Vec2::ZERO, Vec2::Y) })
    }
    fn nobody_touches(s: &Street, things: &[Thing]) {
        for (i, a) in s.cars.iter().enumerate() {
            let others = s.cars[..i].iter().map(plan).chain(things.iter().map(|t| (t.at, t.forward, t.half)));
            let depth = others.map(|b| overlap(plan(a), b)).fold(0.0, f32::max);
            assert!(depth < 0.05, "at {:.1} s car {} at {:.1} m touches something by {depth:.2} m", s.now, a.id, a.s);
        }
    }

    #[test]
    fn a_car_soon_drives_round_an_ambulance_when_nobody_comes() {
        for (kind, police) in [(Kind::Car, false), (Kind::PlayerCar, false), (Kind::Car, true)] {
            let mut s = street(5);
            let l = lane(&s, "lane:0,1>0,2:0");
            let id = s.add(0, l, 15.0, 0.6).unwrap();
            let mut things = vec![ambulance(&s, l, kind)];
            things.extend(police.then(|| patrol(&s, l)));
            while s.car(id).is_some_and(|c| c.edge == l && c.s < PAST) {
                s.step(DT, &things, &[]);
                nobody_touches(&s, &things);
                let c = &s.cars[0];
                assert!(s.now < 32.0, "{kind:?}, {police}: at {:.1} m, {}, held up {:.0} s", c.s, c.passing, c.held_up);
            }
            assert!(s.spells.is_empty(), "nobody had to wait for it");
        }
    }

    /// It had passed something, and stood in the row before it with its tail a little out of the lane. Those who came the other way
    /// waited for it, the walker for them on the crossing, and the row for the walker.
    #[test]
    fn nobody_waits_for_one_who_stands_nearly_back_in_its_lane() {
        let mut s = street(5);
        let (l, against) = (lane(&s, "lane:0,1>0,2:0"), lane(&s, "lane:0,2>0,1:0"));
        s.add(0, l, 40.0, 0.0).unwrap();
        let c = &mut s.cars[0];
        c.aside = Some(Aside { start: c.odo - 25.0, full: c.odo - 15.0, back: c.odo - 5.0, end: c.odo + 3.0, by: -2.6 });
        (c.passing, c.over) = (true, Some(Narrow { lane: against, from: 70.0, to: 100.0 }));
        let far = 40.0 + c.half.y + 1.5;
        let walker = on(&s, l, far, 0.0, thing(Kind::Walker, Vec2::ZERO, Vec2::Y));
        s.step(DT, &[walker], &[]);
        assert_eq!(s.narrows().count(), 1);
        (0..45).for_each(|_| s.step(DT, &[walker], &[]));
        let c = &s.cars[0];
        assert!(s.narrows().next().is_none() && !c.passing && c.off_line() < -0.5, "{} {:.2} {:.1}", c.passing, c.off_line(), c.still);
    }

    /// Each red light at the far end of the lane began the time anew, and a car waited for minutes.
    #[test]
    fn nobody_waits_for_ever_for_one_who_stands_out_in_the_lane() {
        let mut s = street(5);
        let (l, against) = (lane(&s, "lane:0,1>0,2:0"), lane(&s, "lane:0,2>0,1:0"));
        let length = s.graph.edges[l].length();
        s.add(0, l, length - 55.0, 0.0).unwrap();
        // So little beside its lane that there is room.
        let c = &mut s.cars[0];
        c.aside = Some(Aside { start: c.odo - 20.0, full: c.odo - 10.0, back: c.odo + 10.0, end: c.odo + 18.0, by: -0.6 });
        (c.passing, c.over, c.halt_until) = (true, Some(Narrow { lane: against, from: 40.0, to: 70.0 }), 1e9);
        s.add(0, against, 20.0, 0.5).unwrap();
        let mut longest = 0.0f32;
        while s.cars[1].edge == against && s.cars[1].s < 75.0 {
            s.step(DT, &[], &[]);
            s.cars[1].held_up = 0.0;
            let c = &s.cars[1];
            longest = longest.max(c.still);
            assert!(s.now < 50.0, "at {:.1} m, still for {:.0} s", c.s, c.still);
        }
        assert!(longest > 20.0, "it lets them past first: {longest:.0} s");
    }

    #[test]
    fn whoever_stands_behind_an_empty_car_is_in_no_queue_at_the_light() {
        let mut s = street(5);
        let l = lane(&s, "lane:0,1>1,1:0");
        let length = s.graph.edges[l].length();
        let behind = patrol(&s, l);
        s.things = vec![ambulance(&s, l, Kind::Car), behind];
        assert!(!s.in_queue(l, &behind));
        // The same two, with somebody at the wheel of the first and a row before it up to the line.
        s.things[0].empty = false;
        assert!(!s.in_queue(l, &behind), "a free road ahead");
        let mut far = THERE;
        while far < length - 14.0 {
            far += 9.0;
            s.things.push(on(&s, l, far, 0.0, thing(Kind::Car, Vec2::ZERO, Vec2::Y)));
        }
        assert!(s.in_queue(l, &behind));
    }

    /// Cars come one after the other, with never a gap that is long enough.
    #[test]
    fn both_sides_take_turns_past_an_ambulance_and_nobody_stands_for_long() {
        let mut s = street(5);
        let (l, against) = (lane(&s, "lane:0,1>0,2:0"), lane(&s, "lane:0,2>0,1:0"));
        let ambulance = [ambulance(&s, l, Kind::Car)];
        let queue = [44.0, 35.0, 26.0, 17.0].map(|far| s.add(0, l, far, 0.0).unwrap());
        let (mut past, mut met, mut turns, mut longest) = (0, 0, false, (0.0f32, 0));
        for step in 0..1300 {
            if step % 35 == 0 {
                s.add(0, against, 8.0, 0.8);
            }
            s.step(DT, &ambulance, &[]);
            nobody_touches(&s, &ambulance);
            turns |= !s.spells.is_empty();
            for c in &s.cars {
                if c.still > longest.0 {
                    longest = (c.still, c.id);
                }
            }
            // They are out of it.
            let gone: Vec<u32> = s.cars.iter().filter(|c| c.s > if c.edge == l { 90.0 } else { 100.0 }).map(|c| c.id).collect();
            for id in gone {
                s.take(id);
                *if queue.contains(&id) { &mut past } else { &mut met } += 1;
            }
            if past == queue.len() {
                break;
            }
        }
        let tell: Vec<_> = s.cars.iter().map(|c| (c.id, c.edge == l, c.s, c.still, c.passing)).collect();
        assert!(turns && past == queue.len() && met >= 8, "{turns}, {past} past and {met} met them: {tell:?}");
        assert!(longest.0 < 30.0, "car {} stood for {:.0} s", longest.1, longest.0);
    }

    #[test]
    fn nobody_drives_past_the_crew_or_a_walker_beside_an_ambulance() {
        // Somebody who walks to and fro on the other side of the road, and a medic who stands at the rear doors.
        for walks in [true, false] {
            let mut s = street(5);
            let l = lane(&s, "lane:0,1>0,2:0");
            let id = s.add(0, l, 15.0, 0.6).unwrap();
            let van = ambulance(&s, l, Kind::Car);
            while s.car(id).is_some_and(|c| c.edge == l && c.s < PAST) {
                let time = s.now as f32;
                let mut things = vec![van];
                if time < 25.0 {
                    // Four seconds there and four back.
                    let part = time % 8.0;
                    let far = if part < 4.0 { part } else { 8.0 - part };
                    let person = Thing { id: 11, ..thing(Kind::Walker, Vec2::ZERO, Vec2::Y) };
                    let place = if walks { (THERE - 2.0 + far, -2.6) } else { (THERE - 4.0, 0.0) };
                    let mut person = on(&s, l, place.0, place.1, person);
                    if walks {
                        person.velocity = person.forward * if part < 4.0 { 1.0 } else { -1.0 };
                    }
                    things.push(person);
                }
                s.step(DT, &things, &[]);
                nobody_touches(&s, &things);
                let c = &s.cars[0];
                assert!(time >= 25.0 || !c.passing, "{walks}: it turned out after {time:.1} s");
                assert!(time < 55.0, "{walks}: at {:.1} m, {}, held up {:.0} s", c.s, c.passing, c.held_up);
            }
        }
    }
}
