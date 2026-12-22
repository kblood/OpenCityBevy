//! What somebody at the wheel does against the rules of the road. Forgiving on purpose: only what nobody would argue about.

use crate::{
    graph::{Graph, right_of},
    wants::{Approach, Fault, Lamp, Signals},
};
use glam::Vec2;

/// A light counts as red only after so long, and only for who drives over the line faster than this.
const RED_FOR: f32 = 1.5;
const ROLLS: f32 = 4.5;
/// So near its end a lane's light is watched, and how far beside the lane somebody still belongs to it.
const WATCHED: f32 = 60.0;
const BESIDE: f32 = 5.0;
/// Whoever is so far over the line, still going the same way, has driven through. Whoever turns off or stops has not.
const THROUGH: f32 = 12.0;
const THROUGH_WITHIN: f32 = 6.0;
/// Wildly too fast: this many times the limit and so much more, for so long.
const WILD: (f32, f32) = (1.7, 4.0);
const WILD_FOR: f32 = 2.0;
/// On the pavement: past the kerb by so much, but still beside the street, along it, faster than this and for so long.
const PAST_KERB: (f32, f32) = (0.4, 5.0);
const ALONG: f32 = 0.85;
const PAVED: (f32, f32) = (5.0, 1.5);
/// Against the traffic: within so much of the middle of a lane that comes the other way, faster than this, and longer than anybody
/// takes to overtake.
const IN_LANE: f32 = 1.7;
const AGAINST: (f32, f32) = (6.0, 4.0);
/// Near a junction the lanes cross, and nothing is told of them there.
const CROSSED: f32 = 5.0;
/// What goes on is told again after so long.
const AGAIN: f32 = 1.0;
/// Nobody drives so far in one frame: they were set down somewhere else.
const JUMP: f32 = 8.0;

/// A light ahead: the end of the lane, the way the lane goes there, and how long it has been red.
#[derive(Clone, Copy, Debug)]
struct Ahead {
    junction: usize,
    approach: Approach,
    end: Vec2,
    way: Vec2,
    red: f32,
}

/// Watches one driver.
#[derive(Clone, Debug, Default)]
pub struct Judge {
    last: Option<Vec2>,
    ahead: Option<Ahead>,
    /// Went over a line at red: where, which way, and how long that still counts.
    over: Option<(Vec2, Vec2, f32)>,
    wild: f32,
    paved: f32,
    against: f32,
}

/// Counts up while it is so, and down when it is not. True each time it was so for long enough.
fn lasts(time: &mut f32, so: bool, enough: f32, dt: f32) -> bool {
    *time = if so { *time + dt } else { (*time - 2.0 * dt).max(0.0) };
    let told = *time >= enough;
    if told {
        *time -= AGAIN;
    }
    told
}

impl Judge {
    /// One frame of somebody who drives there. `raised`: the car is on something as high as a kerb.
    pub fn step(&mut self, graph: &Graph, lights: &Signals, at: Vec2, velocity: Vec2, raised: bool, dt: f32) -> Option<Fault> {
        if self.last.is_some_and(|l| l.distance(at) > JUMP) {
            *self = Judge::default();
        }
        self.last = Some(at);
        let speed = velocity.length();
        let way = velocity.normalize_or_zero();
        let red = self.light(graph, lights, at, way, speed, dt);
        let (mut wild, mut paved, mut against) = (false, false, false);
        if speed > AGAINST.0.min(PAVED.0) {
            if let Some((lane, ..)) = graph.nearest(at, Some(way), 10.0) {
                wild = speed > graph.edges[lane].limit * WILD.0 + WILD.1;
            }
            if let Some((lane, s, side)) = graph.nearest(at, None, 12.0) {
                let lane = &graph.edges[lane];
                let along = lane.path.sample(s).1.dot(way);
                let between = s > CROSSED && s < lane.length() - CROSSED;
                let kerb = side - lane.kerbs().1;
                paved = between && raised && speed > PAVED.0 && along.abs() > ALONG && kerb > PAST_KERB.0 && kerb < PAST_KERB.1;
                against = between && !raised && speed > AGAINST.0 && along < -ALONG && side.abs() < IN_LANE;
            }
        }
        // All of them count, whichever is told first.
        let paved = lasts(&mut self.paved, paved, PAVED.1, dt);
        let against = lasts(&mut self.against, against, AGAINST.1, dt);
        let wild = lasts(&mut self.wild, wild, WILD_FOR, dt);
        match () {
            _ if paved => Some(Fault::Pavement),
            _ if red => Some(Fault::RedLight),
            _ if against => Some(Fault::WrongWay),
            _ if wild => Some(Fault::Speeding),
            _ => None,
        }
    }

    fn light(&mut self, graph: &Graph, lights: &Signals, at: Vec2, way: Vec2, speed: f32, dt: f32) -> bool {
        if let Some(a) = &mut self.ahead {
            let red = lights.find(&graph.junctions[a.junction].id).is_some_and(|j| j.lamps[a.approach.index()] == Lamp::Red);
            a.red = if red { a.red + dt } else { 0.0 };
            let off = at - a.end;
            if off.dot(a.way) > 0.0 {
                let ran = a.red >= RED_FOR && speed > ROLLS && way.dot(a.way) > 0.5 && off.dot(right_of(a.way)).abs() < BESIDE;
                self.over = if ran { Some((a.end, a.way, THROUGH_WITHIN)) } else { self.over };
                self.ahead = None;
            }
        }
        if speed > 1.0
            && let Some((i, s, side)) = graph.nearest(at, Some(way), BESIDE)
        {
            let lane = &graph.edges[i];
            let left = lane.length() - s;
            if side.abs() < BESIDE && left > 0.1 && left < WATCHED && lights.find(&graph.junctions[lane.junction].id).is_some() {
                let (end, way) = lane.path.sample(lane.length());
                // The lane beside it has the same light.
                let same = self.ahead.filter(|a| (a.junction, a.approach) == (lane.junction, lane.approach));
                let red = same.map_or(0.0, |a| a.red);
                self.ahead = Some(Ahead { junction: lane.junction, approach: lane.approach, end, way, red });
            }
        }
        let Some((end, along, left)) = &mut self.over else { return false };
        *left -= dt;
        if (at - *end).dot(*along) > THROUGH {
            let straight = way.dot(*along) > 0.8;
            self.over = None;
            return straight;
        }
        if *left <= 0.0 {
            self.over = None;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{signals::Lights, test_town};

    const DT: f32 = 0.05;
    /// The kerb lane that comes to the middle from the south, along +z: its side is towards -x, and it ends at z = -13.
    const LANE: f32 = -(4.125 + 3.35);

    struct Drive {
        graph: Graph,
        lights: Signals,
        judge: Judge,
        at: Vec2,
        told: Vec<Fault>,
    }
    impl Drive {
        fn new(at: Vec2, lamp: Lamp) -> Drive {
            let graph = test_town::grid();
            let mut lights = Lights::new(&graph, &[]).shown;
            assert!(lights.find("j:1,1").is_some(), "the middle has lights");
            lights.junctions.iter_mut().for_each(|j| j.lamps = [lamp; 4]);
            Drive { graph, lights, judge: Judge::default(), at, told: vec![] }
        }
        fn go(&mut self, velocity: Vec2, seconds: f32, raised: bool) {
            for _ in 0..(seconds / DT).round() as u32 {
                self.at += velocity * DT;
                self.told.extend(self.judge.step(&self.graph, &self.lights, self.at, velocity, raised, DT));
            }
        }
    }

    #[test]
    fn only_who_drives_on_through_a_red_light_ran_it() {
        // At 10 m/s from 50 m before the line to 30 m behind it.
        for (lamp, faults) in [(Lamp::Red, 1), (Lamp::Amber, 0), (Lamp::Green, 0)] {
            let mut d = Drive::new(Vec2::new(LANE, -63.0), lamp);
            d.go(Vec2::Y * 10.0, 8.0, false);
            assert_eq!(d.told, vec![Fault::RedLight; faults], "{lamp:?}");
        }
        // Just turned red.
        let mut d = Drive::new(Vec2::new(LANE, -63.0), Lamp::Green);
        d.go(Vec2::Y * 10.0, 4.5, false);
        d.lights.junctions.iter_mut().for_each(|j| j.lamps = [Lamp::Red; 4]);
        d.go(Vec2::Y * 10.0, 3.0, false);
        assert!(d.told.is_empty(), "{:?}", d.told);
        // Stops a bit over the line.
        let mut d = Drive::new(Vec2::new(LANE, -63.0), Lamp::Red);
        d.go(Vec2::Y * 10.0, 5.2, false);
        d.go(Vec2::ZERO, 8.0, false);
        d.go(Vec2::Y * 10.0, 3.0, false);
        assert!(d.told.is_empty(), "{:?}", d.told);
        // Turns off to the right.
        let mut d = Drive::new(Vec2::new(LANE, -63.0), Lamp::Red);
        d.go(Vec2::Y * 10.0, 5.6, false);
        d.go(-Vec2::X * 8.0, 5.0, false);
        assert!(d.told.is_empty(), "{:?}", d.told);
    }

    #[test]
    fn only_wild_speed_for_a_while_counts() {
        // The limit is 17.9 there: over 34.4 m/s is wild.
        for (speed, seconds, faults) in [(30.0, 3.0, 0), (38.0, 1.5, 0), (38.0, 2.5, 1)] {
            let mut d = Drive::new(Vec2::new(LANE, -135.0), Lamp::Green);
            d.go(Vec2::Y * speed, seconds, false);
            assert_eq!(d.told, vec![Fault::Speeding; faults], "{speed} m/s for {seconds} s");
        }
    }

    #[test]
    fn the_pavement_counts_along_the_street_and_not_across_it() {
        // This lane has 3.1 m to its kerb, so the kerb is at x = -10.575.
        let start = Vec2::new(-12.5, -120.0);
        for (raised, faults) in [(true, 2), (false, 0)] {
            let mut d = Drive::new(start, Lamp::Green);
            d.go(Vec2::Y * 8.0, 2.8, raised);
            assert_eq!(d.told, vec![Fault::Pavement; faults], "raised: {raised}");
        }
        let mut d = Drive::new(Vec2::new(-30.0, -75.0), Lamp::Green);
        d.go(Vec2::X * 8.0, 2.4, true);
        assert!(d.told.is_empty(), "into a drive: {:?}", d.told);
    }

    #[test]
    fn overtaking_is_no_ghost_driving() {
        // The same lane from the other end.
        for (seconds, faults) in [(3.5, 0), (4.5, 1)] {
            let mut d = Drive::new(Vec2::new(LANE, -30.0), Lamp::Green);
            d.go(-Vec2::Y * 10.0, seconds, false);
            assert_eq!(d.told, vec![Fault::WrongWay; faults], "{seconds} s");
        }
    }

    #[test]
    fn who_is_set_down_behind_the_line_has_not_driven_over_it() {
        let mut d = Drive::new(Vec2::new(LANE, -40.0), Lamp::Red);
        d.go(Vec2::Y * 5.0, 3.0, false);
        d.at = Vec2::new(LANE, 30.0);
        d.go(Vec2::Y * 10.0, 3.0, false);
        assert!(d.told.is_empty(), "{:?}", d.told);
    }
}
