//! The traffic lights: one ring of stages per cluster of junctions, driven by who is waiting.
//!
//! A stage is green for at least `min`, then as long as cars keep coming (`gap`), up to `max` while others wait. The main
//! road's stage comes back by itself. People get a walk together with the green of the street they walk along.

use crate::{
    graph::{Graph, Rule, Turn},
    wants::{Approach, Axis, CarHead, Junction, Lamp, Signals, WalkHead, WalkLamp},
};
use glam::{Vec2, Vec3};

/// All red after amber.
const ALL_RED: f32 = 0.7;
const WALK: f32 = 7.0;
const WALK_PACE: f32 = 1.4;

#[derive(Clone, Copy, Debug)]
struct Timing {
    min: f32,
    max: f32,
    gap: f32,
}
const MAIN: Timing = Timing { min: 9.0, max: 22.0, gap: 2.6 };
const SIDE: Timing = Timing { min: 5.0, max: 11.0, gap: 2.2 };
const EVEN: Timing = Timing { min: 6.0, max: 14.0, gap: 2.4 };
const ARROW: Timing = Timing { min: 3.1, max: 6.0, gap: 1.4 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Show {
    Green,
    Amber,
    Red,
}

#[derive(Clone, Copy, Debug)]
pub struct Stage {
    pub axis: Axis,
    /// A left arrow for the cars that drive this way; `None` is the green of the whole axis.
    pub arrow: Option<Approach>,
    timing: Timing,
}

/// The cars and people at one cluster, as its detectors see them.
#[derive(Clone, Debug, Default)]
pub struct Demand {
    /// By approach: somebody waits or comes to go straight or right, and to turn left.
    pub ahead: [bool; 4],
    pub left: [bool; 4],
    /// The same, but close enough to hold the green.
    pub ahead_near: [bool; 4],
    pub left_near: [bool; 4],
    pub walkers: [bool; 2],
}

/// A hold put on a crossing from outside the traffic, such as a hacker's: one axis green for a while, or all red for a while. Nothing
/// else changes; the lights come back to their own rules when it runs out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// The stage of this axis is green, whatever is waiting on the other.
    Along(Axis),
    /// Every light is red.
    AllRed,
}

#[derive(Clone, Debug)]
pub struct Controller {
    pub stages: Vec<Stage>,
    /// Left turns that wait for a gap in the green instead of an arrow.
    pub gap_left: [bool; 4],
    amber: [f32; 4],
    /// How long people need to finish crossing, by the axis they walk along.
    finish: [f32; 2],
    home: Option<usize>,
    stage: usize,
    next: usize,
    show: Show,
    time: f32,
    idle: f32,
    /// Seconds since the walk began in this green.
    walk: Option<f32>,
    walked: bool,
    called: [bool; 2],
    /// A hold in force, and the seconds it has left.
    hold: Option<(Hold, f32)>,
}

impl Controller {
    fn new(graph: &Graph, cluster: usize) -> Controller {
        let mut lanes = [0; 4];
        let mut limit = [0.0f32; 4];
        let mut lefts = [false; 4];
        let mut arterial = [false; 2];
        for e in graph.edges.iter().filter(|e| e.lane && !e.way) {
            let j = &graph.junctions[e.junction];
            if j.cluster != cluster || j.rule != Rule::Signal {
                continue;
            }
            let a = e.approach.index();
            lanes[a] += 1;
            limit[a] = limit[a].max(e.limit);
            lefts[a] |= e.next.iter().any(|&n| graph.edges[n].turn == Turn::Left);
            arterial[a / 2] |= e.class == crate::graph::Class::Arterial;
        }
        let main = match arterial {
            [true, false] => Some(Axis::X),
            [false, true] => Some(Axis::Z),
            _ => None,
        };
        let gap_left = std::array::from_fn(|a| {
            let against = a ^ 1;
            lanes[against] == 0 || (lanes[against] == 1 && limit[against] <= 13.5)
        });
        let mut stages = vec![];
        let mut home = None;
        for axis in [Axis::X, Axis::Z] {
            let of = [axis as usize * 2, axis as usize * 2 + 1];
            if of.iter().all(|&a| lanes[a] == 0) {
                continue;
            }
            let timing = match main {
                Some(m) if m == axis => {
                    home = Some(stages.len());
                    MAIN
                }
                Some(_) => SIDE,
                None => EVEN,
            };
            stages.push(Stage { axis, arrow: None, timing });
            for a in of {
                if lefts[a] && !gap_left[a] {
                    stages.push(Stage { axis, arrow: Some(Approach::ALL[a]), timing: ARROW });
                }
            }
        }
        let longest = |axis: Axis| {
            graph
                .crossings
                .iter()
                .filter(|c| c.along == axis && c.junction.is_some_and(|j| graph.junctions[j].cluster == cluster))
                .map(|c| c.a.distance(c.b))
                .fold(0.0, f32::max)
        };
        Controller {
            stages,
            gap_left,
            // Long enough that a car which cannot stop with firm brakes is over the line before red.
            amber: limit.map(|v| (v / 9.0 + 0.4).max(1.3)),
            finish: [Axis::X, Axis::Z].map(|a| longest(a) / WALK_PACE + 1.0),
            home,
            stage: home.unwrap_or(0),
            next: 0,
            show: Show::Green,
            time: 0.0,
            idle: 0.0,
            walk: None,
            walked: false,
            called: [false; 2],
            hold: None,
        }
    }

    fn wanted(&self, stage: usize, demand: &Demand) -> bool {
        let s = &self.stages[stage];
        match s.arrow {
            Some(a) => demand.left[a.index()],
            None => {
                let a = s.axis as usize * 2;
                self.called[s.axis as usize] || (a..a + 2).any(|a| demand.ahead[a] || (demand.left[a] && self.gap_left[a]))
            }
        }
    }
    fn held(&self, demand: &Demand) -> bool {
        let s = &self.stages[self.stage];
        match s.arrow {
            Some(a) => demand.left_near[a.index()],
            None => {
                let a = s.axis as usize * 2;
                (a..a + 2).any(|a| demand.ahead_near[a] || (demand.left_near[a] && self.gap_left[a]))
            }
        }
    }

    /// Puts a hold on this crossing for `seconds`. A hold for an axis that has no stage here is ignored.
    pub fn hold(&mut self, hold: Hold, seconds: f32) {
        if self.stages.is_empty() {
            return;
        }
        self.hold = Some((hold, seconds.max(0.0)));
    }

    /// The stage that a hold keeps green, if this crossing has one for it.
    fn held_stage(&self, hold: Hold) -> Option<usize> {
        match hold {
            Hold::Along(axis) => self.stages.iter().position(|s| s.axis == axis && s.arrow.is_none()),
            Hold::AllRed => None,
        }
    }

    /// What a hold asks of the lights as they are now. Returns `true` when they stay as they are for this step: an axis held green, or
    /// all red. Amber and the change to red run on as they do.
    fn keep(&mut self, hold: Hold, want: Option<usize>) -> bool {
        match (hold, self.show) {
            (Hold::AllRed, Show::Green) => {
                self.next = self.stage;
                self.walk = None;
                self.change(Show::Amber);
                false
            }
            (Hold::AllRed, Show::Red) => {
                self.time = 0.0;
                true
            }
            (Hold::AllRed, Show::Amber) => false,
            (Hold::Along(_), Show::Green) if want == Some(self.stage) => true,
            (Hold::Along(_), Show::Green) => {
                self.next = want.unwrap_or(self.stage);
                self.walk = None;
                self.change(Show::Amber);
                false
            }
            (Hold::Along(_), _) => {
                self.next = want.unwrap_or(self.next);
                false
            }
        }
    }

    pub fn step(&mut self, dt: f32, demand: &Demand) {
        if self.stages.is_empty() {
            return;
        }
        for (called, walker) in self.called.iter_mut().zip(demand.walkers) {
            *called |= walker;
        }
        self.time += dt;
        if let Some((hold, left)) = self.hold {
            let left = left - dt;
            let want = self.held_stage(hold);
            if left <= 0.0 || (hold != Hold::AllRed && want.is_none()) {
                self.hold = None;
            } else {
                self.hold = Some((hold, left));
                if self.keep(hold, want) {
                    return;
                }
            }
        }
        let stage = self.stages[self.stage];
        let axis = stage.axis as usize;
        match self.show {
            Show::Green => {
                let count = self.stages.len();
                let mut waiting = (1..count).map(|k| (self.stage + k) % count).filter(|&k| self.wanted(k, demand));
                let next = waiting.next().or(self.home.filter(|&h| h != self.stage));
                if let Some(t) = &mut self.walk {
                    *t += dt;
                    if *t >= WALK + self.finish[axis] {
                        self.walk = None;
                    }
                } else if self.called[axis]
                    && stage.arrow.is_none()
                    && (next.is_none() || (!self.walked && self.time < stage.timing.max / 2.0))
                {
                    self.walk = Some(0.0);
                    self.walked = true;
                    self.called[axis] = false;
                }
                self.idle = if self.held(demand) { 0.0 } else { self.idle + dt };
                let done = self.time >= stage.timing.min
                    && (self.time >= stage.timing.max || self.idle >= stage.timing.gap)
                    && self.walk.is_none();
                if let Some(next) = next.filter(|_| done) {
                    self.next = next;
                    self.change(Show::Amber);
                }
            }
            Show::Amber => {
                let long = (0..4).filter(|&a| self.lit(a)).map(|a| self.amber[a]).fold(0.0, f32::max);
                if self.time >= long {
                    self.change(Show::Red);
                }
            }
            Show::Red => {
                if self.time >= ALL_RED {
                    self.stage = self.next;
                    self.walked = false;
                    self.idle = 0.0;
                    self.change(Show::Green);
                }
            }
        }
    }
    fn change(&mut self, show: Show) {
        self.show = show;
        self.time = 0.0;
    }

    fn lit(&self, approach: usize) -> bool {
        let s = &self.stages[self.stage];
        s.arrow.map_or(s.axis as usize == approach / 2, |a| a.index() == approach)
    }
    pub fn lamp(&self, approach: Approach) -> Lamp {
        let a = approach.index();
        if self.stages.is_empty() || !self.lit(a) {
            return Lamp::Red;
        }
        match self.show {
            Show::Green if self.stages[self.stage].arrow.is_some() => Lamp::Left,
            Show::Green => Lamp::Green,
            Show::Amber => Lamp::Amber,
            Show::Red => Lamp::Red,
        }
    }
    /// May a car of this approach set off over the line now?
    pub fn open(&self, approach: Approach, turn: Turn) -> bool {
        match self.lamp(approach) {
            Lamp::Green => turn != Turn::Left || self.gap_left[approach.index()],
            Lamp::Left => turn == Turn::Left,
            Lamp::Amber | Lamp::Red => false,
        }
    }
    pub fn walk(&self, along: Axis) -> WalkLamp {
        match self.walk {
            Some(t) if self.stages[self.stage].axis == along => {
                if t < WALK {
                    WalkLamp::Walk
                } else {
                    WalkLamp::Clear
                }
            }
            _ => WalkLamp::DontWalk,
        }
    }
}

/// A corner pole of a signalled junction: its foot, and the way its arm points (towards the middle).
#[derive(Clone, Debug)]
pub struct Pole {
    pub junction: String,
    pub foot: Vec2,
    pub arm: Vec2,
}

/// All lights of the city, and what they show.
#[derive(Clone, Debug, Default)]
pub struct Lights {
    /// By cluster.
    pub controllers: Vec<Option<Controller>>,
    pub shown: Signals,
    /// The cluster of each junction in `shown`.
    of: Vec<usize>,
}
impl Lights {
    pub fn new(graph: &Graph, poles: &[Pole]) -> Lights {
        let mut lights = Lights { controllers: vec![None; graph.clusters.len()], ..Lights::default() };
        let mut place = vec![None; graph.junctions.len()];
        for (i, j) in graph.junctions.iter().enumerate().filter(|(_, j)| j.rule == Rule::Signal) {
            lights.controllers[j.cluster].get_or_insert_with(|| Controller::new(graph, j.cluster));
            place[i] = Some(lights.of.len());
            lights.of.push(j.cluster);
            lights.shown.junctions.push(Junction { id: j.id.clone(), at: j.at, lamps: [Lamp::Red; 4], walk: [WalkLamp::DontWalk; 2] });
        }
        for pole in poles {
            if let Some(junction) = lights.shown.junctions.iter().position(|j| j.id == pole.junction) {
                lights.shown.car_heads.extend(car_heads(junction, pole));
            }
        }
        for c in &graph.crossings {
            if let Some(junction) = c.junction.and_then(|j| place[j]) {
                let middle = lights.shown.junctions[junction].at;
                lights.shown.walk_heads.extend(walk_heads(junction, middle, c.a, c.b));
            }
        }
        lights.publish();
        lights
    }

    pub fn step(&mut self, dt: f32, demand: &[Demand]) {
        for (c, d) in self.controllers.iter_mut().zip(demand) {
            if let Some(c) = c {
                c.step(dt, d);
            }
        }
        self.publish();
    }
    /// Puts a hold on the cluster of the crossing nearest `at`, if one is within `reach` metres. False when no crossing is there.
    pub fn hold_near(&mut self, at: Vec2, reach: f32, hold: Hold, seconds: f32) -> bool {
        let nearest = self
            .shown
            .junctions
            .iter()
            .enumerate()
            .map(|(i, j)| (i, j.at.distance(at)))
            .filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, _)) = nearest else { return false };
        let Some(c) = self.controllers.get_mut(self.of[i]).and_then(Option::as_mut) else { return false };
        c.hold(hold, seconds);
        true
    }
    fn publish(&mut self) {
        for (j, &cluster) in self.shown.junctions.iter_mut().zip(&self.of) {
            if let Some(c) = &self.controllers[cluster] {
                j.lamps = Approach::ALL.map(|a| c.lamp(a));
                j.walk = [c.walk(Axis::X), c.walk(Axis::Z)];
            }
        }
    }
}

/// A pole carries a face for each of its two streets, at the end of the arm over the road and at the pole itself. A face
/// looks out along its street, against the cars it serves.
fn car_heads(junction: usize, pole: &Pole) -> [CarHead; 4] {
    const ARM: (f32, f32) = (5.6, 5.35);
    const LOW: (f32, f32) = (0.18, 2.9);
    const SIDE: f32 = 0.2;
    let arm = pole.arm.normalize_or(Vec2::Y);
    let faces = [Vec2::new(-arm.x.signum(), 0.0), Vec2::new(0.0, -arm.y.signum())];
    std::array::from_fn(|i| {
        let (out, high) = if i < 2 { ARM } else { LOW };
        let face = faces[i % 2];
        let p = pole.foot + arm * out + face * SIDE;
        CarHead { junction, approach: Approach::of(-face), at: Vec3::new(p.x, high, p.y), face }
    })
}

/// A pole at each end of a crossing, on the side away from the junction, looking over at the people on the other kerb.
/// None on a crossing that is short or runs askew.
fn walk_heads(junction: usize, middle: Vec2, a: Vec2, b: Vec2) -> Vec<WalkHead> {
    const KERBWARD: f32 = 0.8;
    const BESIDE: f32 = 1.5 + 0.6;
    let (along, length) = ((b - a).normalize_or_zero(), a.distance(b));
    let skew = along.x.abs().min(along.y.abs()) / along.x.abs().max(along.y.abs()).max(1e-6);
    if length <= 1.0 || skew > 20f32.to_radians().tan() {
        return vec![];
    }
    let mut away = Vec2::new(-along.y, along.x);
    if away.dot((a + b) / 2.0 - middle) < 0.0 {
        away = -away;
    }
    [(a, along), (b, -along)]
        .map(|(end, face)| WalkHead { junction, along: Approach::of(along).axis, foot: end + face * KERBWARD + away * BESIDE, face })
        .to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_town;

    #[test]
    fn everybody_gets_a_turn_and_never_two_streets_at_once() {
        let g = test_town::grid();
        let mut lights = Lights::new(&g, &[]);
        let at = lights.shown.junctions.iter().position(|j| j.id == "j:1,1").unwrap();
        let mut demand = vec![Demand::default(); g.clusters.len()];
        let busy = Demand { ahead: [true; 4], ahead_near: [true; 4], left: [true; 4], left_near: [true; 4], walkers: [true; 2] };
        demand.fill(busy);
        let (mut seen, mut walked, mut was) = ([0; 4], [0; 2], [Lamp::Red; 4]);
        let mut arrows = [0; 4];
        for _ in 0..3000 {
            lights.step(0.1, &demand);
            let j = &lights.shown.junctions[at];
            let on = |a: usize| j.lamps[a] != Lamp::Red;
            assert!(!((on(0) || on(1)) && (on(2) || on(3))), "{:?}", j.lamps);
            for (a, (&lamp, before)) in j.lamps.iter().zip(was).enumerate() {
                seen[a] += usize::from(lamp == Lamp::Green && before != Lamp::Green);
                arrows[a] += usize::from(lamp == Lamp::Left && before != Lamp::Left);
                assert!(!(lamp == Lamp::Red && matches!(before, Lamp::Green | Lamp::Left)), "no amber");
                if lamp == Lamp::Left {
                    assert_eq!((0..4).filter(|&b| on(b)).count(), 1, "an arrow is for one approach");
                }
            }
            for (axis, &walk) in j.walk.iter().enumerate() {
                walked[axis] += usize::from(walk == WalkLamp::Walk);
                assert!(walk == WalkLamp::DontWalk || j.lamps[axis * 2] == Lamp::Green, "walk against red");
            }
            was = j.lamps;
        }
        assert!(seen.iter().all(|&n| n >= 3), "{seen:?}");
        // On the main road a left turn crosses two fast lanes and needs an arrow; on the side street a gap will do.
        assert!(arrows[0] == 0 && arrows[1] == 0 && arrows[2] >= 3 && arrows[3] >= 3, "{arrows:?}");
        assert!(walked[0] > 100 && walked[1] > 100, "{walked:?}");
    }

    #[test]
    fn the_main_road_rests_green() {
        let g = test_town::grid();
        let mut lights = Lights::new(&g, &[]);
        let quiet = vec![Demand::default(); g.clusters.len()];
        for _ in 0..600 {
            lights.step(0.1, &quiet);
        }
        assert_eq!(lights.shown.find("j:1,1").unwrap().lamps, [Lamp::Red, Lamp::Red, Lamp::Green, Lamp::Green]);
    }

    #[test]
    fn heads_look_at_those_they_serve() {
        let g = test_town::grid();
        let poles = [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)].map(|(x, z)| Pole {
            junction: "j:1,1".into(),
            foot: Vec2::new(x, z) * 11.35,
            arm: Vec2::new(-x, -z),
        });
        let lights = Lights::new(&g, &poles);
        let s = &lights.shown;
        assert_eq!((s.car_heads.len(), s.walk_heads.len()), (16, 2 * (4 + 3)));
        for h in &s.car_heads {
            let way = if h.approach.plus { 1.0 } else { -1.0 };
            let way = if h.approach.axis == Axis::X { Vec2::new(way, 0.0) } else { Vec2::new(0.0, way) };
            assert_eq!(h.face, -way);
        }
        for h in &s.walk_heads {
            let middle = s.junctions[h.junction].at;
            // On its own kerb, looking over the street to the other one.
            assert!((middle - h.foot).dot(h.face) > 10.0);
            assert_eq!(Approach::of(h.face).axis, h.along);
        }
    }
}

#[cfg(test)]
mod hold_tests {
    use super::*;
    use crate::test_town;

    /// The test town's lights, and the signalled junction nearest the middle of it.
    fn town() -> (Lights, usize) {
        let lights = Lights::new(&test_town::grid(), &[]);
        let nearest = lights.shown.junctions.iter().enumerate().min_by(|a, b| a.1.at.length().total_cmp(&b.1.at.length())).map(|(i, _)| i);
        (lights, nearest.expect("the test town has lights"))
    }

    fn run(lights: &mut Lights, seconds: f32) {
        let idle = vec![Demand::default(); lights.controllers.len()];
        for _ in 0..(seconds / 0.1).round() as usize {
            lights.step(0.1, &idle);
        }
    }

    /// The lamps of the junction, by approach: x+, x-, z+, z-.
    fn lamps(lights: &Lights, j: usize) -> [Lamp; 4] {
        lights.shown.junctions[j].lamps
    }

    #[test]
    fn a_hold_turns_one_axis_green_and_the_other_red() {
        let (mut lights, j) = town();
        assert!(lights.hold_near(Vec2::ZERO, 30.0, Hold::Along(Axis::X), 20.0));
        run(&mut lights, 12.0);
        let now = lamps(&lights, j);
        assert_eq!([now[0], now[1]], [Lamp::Green, Lamp::Green], "the held axis is green: {now:?}");
        assert_eq!([now[2], now[3]], [Lamp::Red, Lamp::Red], "the other axis is red: {now:?}");
    }

    #[test]
    fn an_all_red_hold_keeps_every_light_red_past_its_usual_green_and_then_lets_go() {
        let (mut lights, j) = town();
        assert!(lights.hold_near(Vec2::ZERO, 30.0, Hold::AllRed, 10.0));
        run(&mut lights, 5.0);
        assert!(lamps(&lights, j).iter().all(|&l| l == Lamp::Red), "all red while held: {:?}", lamps(&lights, j));
        run(&mut lights, 20.0);
        let c = lights.controllers[lights.of[j]].as_ref().expect("a controller");
        assert!(c.hold.is_none(), "the hold has run out");
        assert!(lamps(&lights, j).contains(&Lamp::Green), "the lights come back to green once the hold ends");
    }

    #[test]
    fn a_hold_far_from_every_crossing_is_refused() {
        let (mut lights, _) = town();
        assert!(!lights.hold_near(Vec2::new(10_000.0, 10_000.0), 30.0, Hold::AllRed, 10.0));
    }
}
