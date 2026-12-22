//! The road graph from graph.json, and a bus line's way through it: a loop with its stops, its junctions and its pace.

use crate::{ahead, path::Path, right, wrap, yaw_of};
use glam::Vec2;
use serde::Deserialize;
use std::{cmp::Reverse, collections::BinaryHeap, collections::HashMap};

/// The fastest a bus goes, how it slows for what it knows of, and how hard it may lean in a turn.
pub const TOP: f32 = 13.0;
pub const EASY: f32 = 1.2;
const LEAN: f32 = 1.5;
/// The pace is known at every so many metres.
const STEP: f32 = 3.0;
/// A bus far away loses this much of its pace to lights and traffic.
pub const LOSS: f32 = 0.78;
/// Time at a stop.
pub const DWELL: f32 = 9.0;
/// The half circle in which a bus turns round at the end of a road, and how long it takes to swing out for it.
const ABOUT: f32 = 9.0;
const SWING: f32 = 16.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Turn {
    #[default]
    Straight,
    Left,
    Right,
    About,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Rule {
    #[default]
    Yield,
    Stop,
    Signal,
}

struct Edge {
    to: usize,
    path: Path,
    lane: bool,
    turn: Turn,
    shift: f32,
    junction: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Point {
    Named { x: f32, z: f32 },
    Pair([f32; 2]),
}
impl Point {
    fn flat(&self) -> Vec2 {
        match *self {
            Point::Named { x, z } => Vec2::new(x, z),
            Point::Pair(p) => Vec2::from(p),
        }
    }
}
#[derive(Deserialize)]
struct Row {
    kind: String,
    from: String,
    to: String,
    path: Vec<Point>,
    #[serde(default)]
    turn: Option<String>,
    #[serde(default, rename = "uTurn")]
    u_turn: bool,
    #[serde(default, rename = "laneShift")]
    shift: f32,
    #[serde(default)]
    intersection: Option<String>,
}
#[derive(Deserialize)]
struct Meeting {
    id: String,
    #[serde(default)]
    mode: String,
}
#[derive(Deserialize)]
struct File {
    lanes: Vec<Row>,
    #[serde(default)]
    intersections: Vec<Meeting>,
}

#[derive(PartialEq)]
struct Cost(f32);
impl Eq for Cost {}
impl PartialOrd for Cost {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Cost {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

#[derive(Default)]
pub struct Roads {
    edges: Vec<Edge>,
    out: Vec<Vec<usize>>,
    rules: HashMap<String, Rule>,
}

/// Where a line goes into a junction, and where it is out again.
#[derive(Clone, Debug)]
pub struct Gate {
    pub s: f32,
    pub exit: f32,
    pub turn: Turn,
    pub rule: Rule,
    pub junction: String,
    /// Which of the four approaches this is: from the west, the east, the north, the south (heading +x, -x, +z, -z).
    pub approach: usize,
    /// The junction's place in the list of lights the game keeps.
    pub lights: usize,
}

/// One line's loop.
#[derive(Clone, Debug, Default)]
pub struct Route {
    pub path: Path,
    /// How far along each stop is, in the order of the line.
    pub stops: Vec<f32>,
    /// How far to the right the bus pulls over at each.
    pub pull: Vec<f32>,
    pub gates: Vec<Gate>,
    pace: Vec<f32>,
    /// Seconds from the start to each place where the pace is known, without the stops.
    time: Vec<f32>,
}

/// A place on a lane: where, which way, and how far the kerb is from the lane's line.
#[derive(Clone, Copy, Debug)]
pub struct Halt {
    pub at: Vec2,
    pub way: Vec2,
    pub pull: f32,
}

impl Roads {
    pub fn parse(text: &str) -> Result<Roads, String> {
        let file: File = serde_json::from_str(text).map_err(|e| format!("graph.json: {e}"))?;
        let (mut names, mut roads) = (HashMap::<String, usize>::new(), Roads::default());
        for j in file.intersections {
            let rule = match j.mode.as_str() {
                "signal" => Rule::Signal,
                "stop" => Rule::Stop,
                _ => Rule::Yield,
            };
            roads.rules.insert(j.id, rule);
        }
        for row in file.lanes {
            let (pts, lane) = (row.path.iter().map(Point::flat).collect::<Vec<Vec2>>(), row.kind == "lane");
            let path = match pts[..] {
                // Three points of a way through a junction are a curve with its handle in the middle.
                [a, m, b] if !lane => Path::new((0..=10).map(|i| {
                    let t = i as f32 / 10.0;
                    a.lerp(m, t).lerp(m.lerp(b, t), t)
                })),
                _ => Path::new(pts.iter().copied()),
            };
            if path.points().len() < 2 {
                continue;
            }
            let mut node = |name: String| {
                *names.entry(name).or_insert_with(|| {
                    roads.out.push(vec![]);
                    roads.out.len() - 1
                })
            };
            let (from, to) = (node(row.from), node(row.to));
            let turn = match row.turn.as_deref() {
                _ if row.u_turn => Turn::About,
                Some("left") => Turn::Left,
                Some("right") => Turn::Right,
                _ => Turn::Straight,
            };
            roads.out[from].push(roads.edges.len());
            roads.edges.push(Edge { to, path, lane, turn, shift: row.shift.abs(), junction: row.intersection });
        }
        Ok(roads)
    }

    /// The lane a stop is on, and how far along it.
    fn lane_at(&self, halt: &Halt) -> Option<(usize, f32)> {
        let yaw = yaw_of(halt.way);
        let mut best: Option<(usize, f32, f32)> = None;
        for (i, e) in self.edges.iter().enumerate().filter(|(_, e)| e.lane) {
            let b = e.path.beside(halt.at, 0.0, e.path.length());
            if b.off < best.map_or(4.0, |b| b.2) && wrap(e.path.sample(b.s).1 - yaw).cos() > 0.8 {
                best = Some((i, b.s, b.off));
            }
        }
        best.map(|(i, s, _)| (i, s))
    }

    /// The edges that follow `from` until and with `goal`, by the shortest way with few turns.
    fn way(&self, from: usize, goal: usize) -> Option<Vec<usize>> {
        let (mut cost, mut came) = (vec![f32::INFINITY; self.edges.len()], vec![usize::MAX; self.edges.len()]);
        let mut open = BinaryHeap::from([Reverse((Cost(0.0), from))]);
        while let Some(Reverse((Cost(c), e))) = open.pop() {
            if e == goal && c > 0.0 {
                let mut list = vec![goal];
                let mut at = came[goal];
                while at != from && at != usize::MAX {
                    list.push(at);
                    at = came[at];
                }
                list.reverse();
                return Some(list);
            }
            if c > 0.0 && c > cost[e] {
                continue;
            }
            for &n in &self.out[self.edges[e].to] {
                let edge = &self.edges[n];
                let turning = match edge.turn {
                    Turn::Straight => 0.0,
                    Turn::Left | Turn::Right => 12.0,
                    Turn::About => 900.0,
                };
                let next = c + edge.path.length() + edge.shift * 6.0 + turning + 0.01;
                if next < cost[n] {
                    (cost[n], came[n]) = (next, e);
                    open.push(Reverse((Cost(next), n)));
                }
            }
        }
        None
    }

    /// The loop from each stop to the next, and from the last to the first.
    pub fn route(&self, halts: &[Halt]) -> Result<Route, String> {
        let on: Vec<(usize, f32)> =
            halts.iter().map(|h| self.lane_at(h).ok_or_else(|| format!("no lane at {}", h.at))).collect::<Result<_, _>>()?;
        let mut r = Route { pull: halts.iter().map(|h| h.pull).collect(), ..Route::default() };
        let mut skip = 0.0;
        for (i, &(edge, s)) in on.iter().enumerate() {
            r.stops.push(r.path.length());
            let (goal, end) = on[(i + 1) % on.len()];
            if goal == edge && end > s + 1.0 {
                self.edges[edge].path.copy(s, end, &mut r.path);
                continue;
            }
            let way = self.way(edge, goal).ok_or_else(|| format!("no way on from {}", halts[i].at))?;
            self.edges[edge].path.copy(s, self.edges[edge].path.length(), &mut r.path);
            for (k, &e) in way.iter().enumerate() {
                let (edge, last) = (&self.edges[e], k + 1 == way.len());
                let from = r.path.length();
                if edge.turn == Turn::About {
                    skip = about(&mut r.path, edge);
                } else {
                    let end = if last { end } else { edge.path.length() };
                    edge.path.copy(std::mem::take(&mut skip).min(end), end, &mut r.path);
                }
                let Some(junction) = edge.junction.as_ref().filter(|_| !edge.lane && edge.turn != Turn::About) else { continue };
                let way = ahead(edge.path.sample(0.0).1);
                let approach = if way.x.abs() > way.y.abs() { usize::from(way.x < 0.0) } else { 2 + usize::from(way.y < 0.0) };
                let rule = self.rules.get(junction).copied().unwrap_or_default();
                r.gates.push(Gate {
                    s: from,
                    exit: r.path.length(),
                    turn: edge.turn,
                    rule,
                    junction: junction.clone(),
                    approach,
                    lights: usize::MAX,
                });
            }
        }
        r.settle();
        Ok(r)
    }
}

/// Turns round at the end of a road in a half circle that a bus can drive. Returns how much of the next lane is already driven.
fn about(path: &mut Path, edge: &Edge) -> f32 {
    let (a, yaw) = path.sample(path.length());
    let b = *edge.path.points().last().unwrap_or(&a);
    let (way, half, back) = (ahead(yaw), a.distance(b) / 2.0, ABOUT - 1.0 + SWING);
    if path.length() < back + 1.0 || half >= ABOUT {
        edge.path.copy(0.0, edge.path.length(), path);
        return 0.0;
    }
    path.cut(path.length() - back);
    let (mid, out) = (a.lerp(b, 0.5) - way * (ABOUT - 1.0), (a - b).normalize_or_zero());
    let swing = |t: f32| half + (ABOUT - half) * t * t * (3.0 - 2.0 * t);
    (1..=8).for_each(|i| path.push(mid + out * swing(i as f32 / 8.0) - way * SWING * (1.0 - i as f32 / 8.0)));
    (1..16).for_each(|i| {
        let t = i as f32 / 16.0 * std::f32::consts::PI;
        path.push(mid + out * t.cos() * ABOUT + way * t.sin() * ABOUT);
    });
    (0..=8).for_each(|i| path.push(mid - out * swing(1.0 - i as f32 / 8.0) - way * SWING * (i as f32 / 8.0)));
    back
}

impl Route {
    pub fn length(&self) -> f32 {
        self.path.length()
    }
    /// The distance on from `a` to `b` along the loop.
    pub fn on(&self, a: f32, b: f32) -> f32 {
        (b - a).rem_euclid(self.length().max(0.01))
    }

    /// Works out the pace: turns are slow, and the bus brakes for them in time.
    fn settle(&mut self) {
        let n = (self.length() / STEP).ceil() as usize;
        let bend = |s: f32| wrap(self.path.around(s + 4.0).1 - self.path.around(s - 4.0).1).abs() / 8.0;
        let mut pace: Vec<f32> = (0..n).map(|i| (LEAN / bend(i as f32 * STEP).max(1e-4)).sqrt().clamp(2.6, TOP)).collect();
        for i in (0..n * 2).rev() {
            let next = pace[(i + 1) % n];
            pace[i % n] = pace[i % n].min((next * next + 2.0 * EASY * STEP).sqrt());
        }
        let mut t = 0.0;
        self.time = (pace.iter())
            .map(|v| {
                let now = t;
                t += STEP / v;
                now
            })
            .collect();
        self.time.push(t);
        self.pace = pace;
    }
    pub fn pace(&self, s: f32) -> f32 {
        let i = (s.rem_euclid(self.length().max(0.01)) / STEP) as usize;
        self.pace.get(i).copied().unwrap_or(5.0)
    }
    fn time_at(&self, s: f32) -> f32 {
        let (i, t) = ((s / STEP) as usize, (s / STEP).fract());
        let i = i.min(self.time.len() - 2);
        self.time[i] + (self.time[i + 1] - self.time[i]) * t
    }
    /// Seconds a bus needs from `a` on to `b`, with all the stops on its way.
    pub fn seconds(&self, a: f32, b: f32) -> f32 {
        let (whole, a, far) = (self.length(), a.rem_euclid(self.length()), self.on(a, b));
        let end = a + far;
        let drive = if end <= whole {
            self.time_at(end) - self.time_at(a)
        } else {
            self.time[self.time.len() - 1] - self.time_at(a) + self.time_at(end - whole)
        };
        let halts = self.stops.iter().filter(|s| (1.0..far - 1.0).contains(&self.on(a, **s))).count();
        drive / LOSS + halts as f32 * DWELL
    }
    /// The next stop after `s`, and the distance to it.
    pub fn next_stop(&self, s: f32) -> (usize, f32) {
        let far = |i: usize| self.on(s, self.stops[i]);
        let i = (0..self.stops.len()).min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(0);
        (i, far(i))
    }
    /// The junction that the front of a bus at `s` comes to next, or is in, and the distance to its line.
    pub fn next_gate(&self, s: f32) -> Option<(&Gate, f32)> {
        let far = |g: &Gate| {
            let on = self.on(s, g.s);
            // Inside the junction the line is behind.
            if self.on(g.s, s) < g.exit - g.s { -self.on(g.s, s) } else { on }
        };
        self.gates.iter().map(|g| (g, far(g))).min_by(|a, b| a.1.total_cmp(&b.1))
    }
    /// How far to the right of the lane a bus is at `s`: it pulls over to its stops and out again.
    pub fn side(&self, s: f32) -> f32 {
        let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
        let at = |(stop, pull): (&f32, &f32)| {
            let (before, after) = (self.on(s, *stop), self.on(*stop, s));
            pull * smooth((1.0 - (before - 6.0).max(0.0) / 22.0).max(1.0 - (after - 2.0).max(0.0) / 20.0).clamp(0.0, 1.0))
        };
        self.stops.iter().zip(&self.pull).map(at).fold(0.0, f32::max)
    }
    /// The front axle's place at `s`, with the pull to the kerb.
    pub fn place(&self, s: f32) -> (Vec2, f32) {
        let (p, yaw) = self.path.around(s);
        (p + right(yaw) * self.side(s), yaw)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A ring road round a block of 200 by 100 metres, driven with left turns only, and a
    /// blind road to the west with a place to turn at its end.
    pub fn town() -> String {
        let mut rows = vec![];
        let mut lane = |id: &str, a: [f32; 2], b: [f32; 2]| {
            rows.push(format!(
                r#"{{"id":"{id}","kind":"lane","from":"{id}<","to":"{id}>","path":[{{"x":{},"z":{}}},{{"x":{},"z":{}}}]}}"#,
                a[0], a[1], b[0], b[1]
            ))
        };
        lane("south", [10.0, 0.0], [190.0, 0.0]);
        lane("east", [200.0, -10.0], [200.0, -90.0]);
        lane("north", [190.0, -100.0], [10.0, -100.0]);
        lane("west", [0.0, -90.0], [0.0, -10.0]);
        lane("out", [-10.0, 3.0], [-150.0, 3.0]);
        lane("back", [-150.0, -3.0], [-10.0, -3.0]);
        let mut bend = |a: &str, b: &str, pts: [[f32; 2]; 3], turn: &str, about: bool, j: &str| {
            let p = pts.map(|p| format!("[{},{}]", p[0], p[1])).join(",");
            rows.push(format!(r#"{{"id":"{a}{b}","kind":"connector","from":"{a}>","to":"{b}<","path":[{p}],"turn":"{turn}","uTurn":{about},"laneShift":0,"intersection":"{j}"}}"#));
        };
        bend("south", "east", [[190.0, 0.0], [200.0, 0.0], [200.0, -10.0]], "left", false, "j:200:0");
        bend("east", "north", [[200.0, -90.0], [200.0, -100.0], [190.0, -100.0]], "left", false, "j:200:-100");
        bend("north", "west", [[10.0, -100.0], [0.0, -100.0], [0.0, -90.0]], "left", false, "j:0:-100");
        bend("west", "south", [[0.0, -10.0], [0.0, 0.0], [10.0, 0.0]], "left", false, "j:0:0");
        bend("west", "out", [[0.0, -10.0], [0.0, 3.0], [-10.0, 3.0]], "right", false, "j:0:0");
        bend("out", "back", [[-150.0, 3.0], [-156.0, 0.0], [-150.0, -3.0]], "left", true, "j:-160:0");
        bend("back", "south", [[-10.0, -3.0], [0.0, -2.0], [10.0, 0.0]], "straight", false, "j:0:0");
        format!(
            r#"{{"lanes":[{}],"intersections":[{{"id":"j:200:0","mode":"signal"}},{{"id":"j:200:-100","mode":"stop"}},{{"id":"j:0:-100","mode":"yield"}},{{"id":"j:0:0","mode":"signal"}}]}}"#,
            rows.join(",")
        )
    }
    pub fn halt(at: [f32; 2], way: [f32; 2], pull: f32) -> Halt {
        Halt { at: at.into(), way: way.into(), pull }
    }
    pub fn ring() -> Route {
        Roads::parse(&town()).unwrap().route(&[halt([100.0, 0.0], [1.0, 0.0], 1.4), halt([100.0, -100.0], [-1.0, 0.0], 0.0)]).unwrap()
    }

    #[test]
    fn a_line_is_a_loop_with_stops_and_gates() {
        let r = ring();
        assert!((540.0..600.0).contains(&r.length()), "{}", r.length());
        assert_eq!(
            r.gates.iter().map(|g| (g.rule, g.approach)).collect::<Vec<_>>(),
            [(Rule::Signal, 0), (Rule::Stop, 3), (Rule::Yield, 1), (Rule::Signal, 2)]
        );
        assert!(r.path.around(r.stops[1]).0.distance(Vec2::new(100.0, -100.0)) < 0.1);
        assert!(r.path.sample(0.0).0.distance(r.path.sample(r.length()).0) < 0.1, "it closes");
        assert_eq!(r.next_stop(5.0).0, 1);
        assert_eq!(r.next_stop(r.length() - 5.0), (0, r.on(r.length() - 5.0, 0.0)));
    }

    #[test]
    fn it_is_slow_in_turns_and_pulls_over_at_stops() {
        let r = ring();
        let corner = r.gates[0].s + 7.0;
        assert!(r.pace(corner) < 5.0 && r.pace(corner - 90.0) == TOP, "{} {}", r.pace(corner), r.pace(corner - 90.0));
        assert!((r.side(0.0) - 1.4).abs() < 1e-3 && r.side(60.0) == 0.0 && r.side(r.stops[1]) == 0.0);
        // Heading +x the right hand is +z.
        assert!(r.place(0.0).0.y > 1.3);
        let around = r.seconds(1.0, 0.0);
        assert!((60.0..120.0).contains(&around), "{around}");
        assert!(r.seconds(50.0, r.stops[1]) < around);
    }

    #[test]
    fn it_turns_round_in_a_blind_road_with_room_for_a_bus() {
        // A way round the ring and out to the blind end: the loop goes west, about, and back in.
        let r = Roads::parse(&town())
            .unwrap()
            .route(&[halt([0.0, -50.0], [0.0, 1.0], 0.0), halt([-80.0, 3.0], [-1.0, 0.0], 0.0), halt([-80.0, -3.0], [1.0, 0.0], 0.0)])
            .unwrap();
        let (low, high) = r.path.points().iter().fold((0f32, 0f32), |(a, b), p| (a.min(p.y * f32::from(p.x < -100.0)), b.max(p.y)));
        assert!(low < -8.9 && high > 8.9, "a half circle of nine metres: {low} {high}");
        let tight =
            (0..r.length() as usize).map(|s| wrap(r.path.around(s as f32 + 1.0).1 - r.path.around(s as f32).1).abs()).fold(0.0, f32::max);
        assert!(tight < 0.5, "no kink: {tight}");
        assert!(r.gates.iter().all(|g| g.junction != "j:-160:0"));
    }

    #[test]
    fn the_gate_ahead_and_the_gate_one_is_in() {
        let r = ring();
        let g = &r.gates[1];
        assert!((r.next_gate(g.s - 12.0).unwrap().1 - 12.0).abs() < 0.01);
        assert!((r.next_gate(g.s + 3.0).unwrap().1 + 3.0).abs() < 0.01);
        assert!(r.next_gate(g.exit + 1.0).unwrap().0.approach == 1);
    }
}
