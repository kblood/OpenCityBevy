//! The pavements and crossings of graph.json, the way along them for officers with somebody in handcuffs, and where they wait on it.

use crate::right;
use glam::Vec2;
use serde::Deserialize;
use std::{cmp::Reverse, collections::BinaryHeap, collections::HashMap};

/// A crossing counts as so many metres more: one with a light, and one without.
const LIGHT: f32 = 15.0;
const NO_LIGHT: f32 = 60.0;
/// They walk to one of the points on their way that are so far apart. One is done when it is no further than the second.
const APART: f32 = 6.0;
const DONE: f32 = 1.5;
/// And one that is no further from them than this is done too, however far along the way it is: that doubles back at some corners.
const HERE: f32 = 0.6;
/// Up to so many corners are left out if the way round by them is so much longer than straight on: some lie out in the road.
const CORNERS: usize = 5;
const ROUND: f32 = 1.6;
/// So near to a crossing they look whether they may cross, and so far on it nobody stops any more.
const LOOKS: f32 = 0.9;
const ON_IT: f32 = 0.6;
/// They are looked for on their way so far back and ahead of where they were.
const ABOUT: (f32, f32) = (3.0, 12.0);
/// After so many seconds without a gap they trust the cars to brake, and after so many a light is out of order.
const TRUST: f32 = 12.0;
const BROKEN: f32 = 100.0;
/// Room before and behind a car that comes across.
const BUMPER: f32 = 1.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Light {
    /// Which of [`Walks::junctions`], and 0 to walk along x, 1 along z.
    pub junction: usize,
    pub axis: usize,
}

#[derive(Clone, Debug)]
struct Line {
    a: usize,
    b: usize,
    length: f32,
    /// Painted on the road.
    zebra: bool,
    /// It goes over a road.
    crosses: bool,
    light: Option<Light>,
}

#[derive(Clone, Debug, Default)]
pub struct Walks {
    nodes: Vec<Vec2>,
    lines: Vec<Line>,
    out: Vec<Vec<usize>>,
    /// The carriageways: x0, z0, x1, z1.
    roads: Vec<[f32; 4]>,
    /// Those with lights.
    pub junctions: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    intersections: Vec<Junction>,
    walk: Option<Net>,
}
#[derive(Deserialize)]
struct Junction {
    id: String,
    mode: String,
}
#[derive(Deserialize)]
struct Net {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}
#[derive(Deserialize)]
struct Node {
    id: String,
    x: f32,
    z: f32,
}
#[derive(Deserialize)]
struct Edge {
    kind: String,
    a: String,
    b: String,
    junction: Option<String>,
}

/// The nearest point to `p` between `a` and `b`, as a part of the way.
fn part(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    let d = b - a;
    ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0)
}

/// How many metres from `a` to `b` are over one of these roads.
fn street(roads: &[[f32; 4]], a: Vec2, b: Vec2) -> f32 {
    let (low, high, length) = (a.min(b), a.max(b), a.distance(b));
    let near: Vec<_> = roads.iter().filter(|r| r[0] < high.x && r[2] > low.x && r[1] < high.y && r[3] > low.y).collect();
    if near.is_empty() {
        return 0.0;
    }
    let steps = (length / 0.25).ceil().max(1.0);
    let over = |p: Vec2| near.iter().any(|r| p.x > r[0] + 0.05 && p.x < r[2] - 0.05 && p.y > r[1] + 0.05 && p.y < r[3] - 0.05);
    let on = (0..=steps as u32).filter(|i| over(a.lerp(b, *i as f32 / steps))).count();
    on as f32 * length / (steps + 1.0)
}

impl Walks {
    /// `roads` are the carriageways: x0, z0, x1, z1. A line over one of them is a crossing, whatever it is called.
    pub fn parse(text: &str, roads: &[[f32; 4]]) -> Result<Walks, String> {
        let file: File = serde_json::from_str(text).map_err(|e| format!("graph.json: {e}"))?;
        let Some(net) = file.walk else { return Ok(Walks::default()) };
        let junctions: Vec<String> = file.intersections.into_iter().filter(|j| j.mode == "signal").map(|j| j.id).collect();
        let index: HashMap<&str, usize> = net.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
        let nodes: Vec<Vec2> = net.nodes.iter().map(|n| Vec2::new(n.x, n.z)).collect();
        let mut walks = Walks { out: vec![vec![]; nodes.len()], nodes, lines: vec![], roads: roads.to_vec(), junctions };
        for e in &net.edges {
            let (Some(&a), Some(&b)) = (index.get(e.a.as_str()), index.get(e.b.as_str())) else {
                return Err(format!("graph.json: walk edge {}/{} has no such node", e.a, e.b));
            };
            let (p, q) = (walks.nodes[a], walks.nodes[b]);
            let length = p.distance(q);
            if length < 0.01 {
                continue;
            }
            let zebra = e.kind == "crossing";
            let crosses = zebra || street(roads, p, q) > 0.0;
            let axis = usize::from((q - p).y.abs() > (q - p).x.abs());
            let junction = e.junction.as_ref().filter(|_| crosses).and_then(|j| walks.junctions.iter().position(|k| k == j));
            let light = junction.map(|junction| Light { junction, axis });
            for n in [a, b] {
                walks.out[n].push(walks.lines.len());
            }
            walks.lines.push(Line { a, b, length, zebra, crosses, light });
        }
        Ok(walks)
    }

    /// The nearest place on a pavement: on which line, how far along it, and where.
    fn nearest(&self, p: Vec2) -> Option<(usize, f32, Vec2)> {
        let place = |(i, l): (usize, &Line)| {
            let (a, b) = (self.nodes[l.a], self.nodes[l.b]);
            let t = part(a, b, p);
            (i, t * l.length, a.lerp(b, t))
        };
        let all = self.lines.iter().enumerate().filter(|l| !l.1.crosses).map(place);
        all.min_by(|x, y| x.2.distance_squared(p).total_cmp(&y.2.distance_squared(p)))
    }

    /// The way along pavements and over crossings, from the pavement nearest to `from` to the one nearest to `to`.
    pub fn way(&self, from: Vec2, to: Vec2) -> Option<Route> {
        let (start, goal) = (self.nearest(from)?, self.nearest(to)?);
        if start.0 == goal.0 {
            return Some(Route::new(vec![(start.2, None), (goal.2, None)]));
        }
        let (first, last) = (&self.lines[start.0], &self.lines[goal.0]);
        let mut cost = vec![f32::INFINITY; self.nodes.len()];
        let mut came: Vec<Option<usize>> = vec![None; self.nodes.len()];
        let mut open = BinaryHeap::new();
        // Tenths of a millimetre, to sort by.
        let key = |c: f32| (c * 1e4) as u64;
        for (n, c) in [(first.a, start.1), (first.b, first.length - start.1)] {
            cost[n] = c;
            open.push(Reverse((key(c), n)));
        }
        while let Some(Reverse((c, n))) = open.pop() {
            if c > key(cost[n]) {
                continue;
            }
            for &i in &self.out[n] {
                let l = &self.lines[i];
                let other = if l.a == n { l.b } else { l.a };
                let more = match l.crosses {
                    true if l.light.is_some() => LIGHT,
                    true => NO_LIGHT,
                    false => 0.0,
                };
                let c = cost[n] + l.length + more;
                if c < cost[other] {
                    (cost[other], came[other]) = (c, Some(i));
                    open.push(Reverse((key(c), other)));
                }
            }
        }
        let ends = [(last.a, goal.1), (last.b, last.length - goal.1)];
        let (mut n, c) = ends.into_iter().min_by(|x, y| (cost[x.0] + x.1).total_cmp(&(cost[y.0] + y.1)))?;
        if !(cost[n] + c).is_finite() {
            return None;
        }
        // From the end to the beginning: each place, and the line they walk along to get there.
        let mut back = vec![(goal.2, None)];
        while let Some(i) = came[n] {
            let l = &self.lines[i];
            back.push((self.nodes[n], Some(i)));
            n = if l.a == n { l.b } else { l.a };
        }
        back.push((self.nodes[n], None));
        back.push((start.2, None));
        back.reverse();
        Some(Route::new(self.straight(&back)))
    }

    /// Without the corners that only lead there and back, and what they walk over to each place. No crossing is left out.
    fn straight(&self, places: &[(Vec2, Option<usize>)]) -> Vec<(Vec2, Option<Option<Light>>)> {
        let line = |i: usize| places[i].1.map(|l| &self.lines[l]);
        let (mut out, mut i) = (vec![(places[0].0, None)], 0);
        while i + 1 < places.len() {
            let (from, mut next, mut long, mut road) = (places[i].0, i + 1, 0.0, 0.0);
            for j in i + 1..places.len().min(i + 1 + CORNERS) {
                if line(j).is_some_and(|l| l.zebra) {
                    break;
                }
                let (a, b) = (places[j - 1].0, places[j].0);
                (long, road) = (long + a.distance(b), road + street(&self.roads, a, b));
                let shorter = j > i + 1 && long > ROUND * from.distance(places[j].0);
                if shorter && street(&self.roads, from, places[j].0) <= road + 0.1 {
                    next = j;
                }
            }
            let to = places[next].0;
            let over = if next == i + 1 {
                line(next).filter(|l| l.crosses).map(|l| l.light)
            } else {
                (street(&self.roads, from, to) > 0.0).then_some(None)
            };
            out.push((to, over));
            i = next;
        }
        out
    }
}

/// A crossing on the way: from where to where, in metres along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossing {
    pub from: f32,
    pub to: f32,
    pub light: Option<Light>,
}

/// Where to walk now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Next {
    To(Vec2),
    /// Before a crossing, until there is time to cross.
    Waits,
    /// This way is done.
    End,
}

/// Somebody's way.
#[derive(Clone, Debug)]
pub struct Route {
    points: Vec<Vec2>,
    at: Vec<f32>,
    crossings: Vec<Crossing>,
    /// How far they have come, and how far they are beside it.
    s: f32,
    off: f32,
    /// Seconds they have waited at this crossing.
    waited: f32,
    /// They may walk over the crossing that begins there, and over those before it.
    over: f32,
    /// They have been so far, and do not go back before it.
    past: f32,
}
impl Route {
    /// The places on it, each with the crossing that leads there from the one before.
    fn new(places: Vec<(Vec2, Option<Option<Light>>)>) -> Route {
        let none = f32::NEG_INFINITY;
        let mut r = Route { points: vec![], at: vec![], crossings: vec![], s: 0.0, off: 0.0, waited: 0.0, over: none, past: 0.0 };
        for (p, crosses) in places {
            let from = r.length();
            let far = r.points.last().map_or(0.0, |q| q.distance(p));
            if !r.points.is_empty() && far < 0.05 {
                continue;
            }
            r.points.push(p);
            r.at.push(from + far);
            if let Some(light) = crosses {
                r.crossings.push(Crossing { from, to: from + far, light });
            }
        }
        r
    }
    pub fn length(&self) -> f32 {
        self.at.last().copied().unwrap_or(0.0)
    }
    /// Metres still to walk on it, and how far they are beside it.
    pub fn left(&self) -> f32 {
        self.length() - self.s + self.off
    }
    pub fn off(&self) -> f32 {
        self.off
    }
    pub fn crossings(&self) -> &[Crossing] {
        &self.crossings
    }
    pub fn place(&self, s: f32) -> Vec2 {
        let i = self.at.partition_point(|a| *a < s).clamp(1, self.at.len().max(2) - 1);
        let (Some(a), Some(b)) = (self.points.get(i - 1), self.points.get(i)) else { return self.points[0] };
        a.lerp(*b, ((s - self.at[i - 1]) / (self.at[i] - self.at[i - 1])).clamp(0.0, 1.0))
    }
    /// Where they are on it now, and where to walk. `free` tells whether they may set out over that crossing, after so many seconds before
    /// it.
    pub fn next(&mut self, p: Vec2, dt: f32, free: impl Fn(&Crossing, &Route, f32) -> bool) -> Next {
        let (mut s, mut off) = (self.s, f32::INFINITY);
        for i in 1..self.points.len() {
            let (low, high) = (self.at[i - 1].max(self.s - ABOUT.0).max(self.past), self.at[i].min(self.s + ABOUT.1));
            if low <= high {
                let (a, b) = (self.place(low), self.place(high));
                let t = part(a, b, p);
                let far = a.lerp(b, t).distance(p);
                if far < off - 0.01 {
                    (s, off) = (low + (high - low) * t, far);
                }
            }
        }
        (self.s, self.off) = (s, if off.is_finite() { off } else { 0.0 });
        loop {
            if self.s > self.length() - DONE && self.off < 2.0 * DONE {
                return Next::End;
            }
            let to = (((self.s + DONE) / APART).floor() + 1.0) * APART;
            let there = |c: &&Crossing| self.s < c.from + ON_IT && c.from <= to && c.from > self.over;
            if let Some(c) = self.crossings.iter().copied().find(|c| there(&c)) {
                let begins = self.place(c.from);
                if begins.distance(p) > LOOKS {
                    return Next::To(begins);
                }
                if !free(&c, self, self.waited) {
                    self.waited += dt;
                    return Next::Waits;
                }
                (self.waited, self.over) = (0.0, c.from);
            }
            // Not across a corner: that would be over the road, or through a house.
            let corner = self.at.iter().copied().find(|a| (self.s + DONE..to).contains(a));
            let far = corner.unwrap_or(to).min(self.length());
            let place = self.place(far);
            if place.distance(p) > HERE || far >= self.length() {
                return Next::To(place);
            }
            (self.s, self.past) = (far, far);
        }
    }
}

/// A car as those see it who want to cross: its middle, its velocity, and half its length.
#[derive(Clone, Copy, Debug)]
pub struct Comes {
    pub at: Vec2,
    pub velocity: Vec2,
    pub half: f32,
}

/// Seconds until that car is on the strip from `a` to `b`, if it comes there.
fn reaches(car: &Comes, a: Vec2, b: Vec2) -> Option<f32> {
    let (long, way) = (a.distance(b), (b - a).normalize_or_zero());
    let aside = right(crate::yaw_of(way));
    let (s, side, reach) = ((car.at - a).dot(way), (car.at - a).dot(aside), car.half + BUMPER);
    if car.velocity.length() < 0.6 {
        return (side.abs() < reach && s > -1.0 && s < long + 1.0).then_some(0.0);
    }
    let across = car.velocity.dot(aside);
    if across.abs() < 0.3 {
        return (side.abs() < 1.5 && s > -1.0 && s < long + 1.0).then_some(0.0);
    }
    if side * across > 0.0 && side.abs() > reach {
        return None;
    }
    let meets = s + car.velocity.dot(way) * (-side / across).max(0.0);
    let first = ((side.abs() - reach) / across.abs()).max(0.0);
    (meets > -2.0 && meets < long + 2.0).then_some(first)
}

/// Whether they may step on that strip now. `walk` is what its light shows, if it has one that works. With a light only a car that plainly
/// runs it counts.
pub fn may_cross(a: Vec2, b: Vec2, walk: Option<bool>, cars: impl Iterator<Item = Comes>, pace: f32, waited: f32) -> bool {
    let walk = walk.filter(|_| waited < BROKEN);
    let need = match walk {
        Some(true) => 1.2,
        Some(false) => return false,
        None if waited > TRUST => 2.6,
        None => a.distance(b) / pace + 1.0,
    };
    // Round one that stands on the crossing they walk in the end.
    let slow = match walk {
        Some(_) => 3.0,
        None if waited > TRUST => 0.6,
        None => 0.0,
    };
    let mut counts = cars.filter(|c| c.velocity.length() >= slow);
    counts.all(|c| reaches(&c, a, b).is_none_or(|t| t > need))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A street along z = 0 between two pavements at z = -6 and 6, 400 m long, with one crossing in its middle, that has a light, and
    /// another one without at x = 180.
    pub fn street() -> String {
        let nodes = [(-200, -6), (0, -6), (180, -6), (200, -6), (-200, 6), (0, 6), (180, 6), (200, 6)];
        let nodes = nodes.map(|(x, z)| format!(r#"{{"id":"{x}:{z}","x":{x},"z":{z}}}"#)).join(",");
        let line = |kind: &str, a: &str, b: &str, j: &str| format!(r#"{{"kind":"{kind}","a":"{a}","b":"{b}","junction":"{j}"}}"#);
        let side = |z: i32| [(-200, 0), (0, 180), (180, 200)].map(|(a, b)| line("sidewalk", &format!("{a}:{z}"), &format!("{b}:{z}"), ""));
        let over = [line("crossing", "0:-6", "0:6", "lights"), line("crossing", "180:-6", "180:6", "none")];
        let lines = [&side(-6)[..], &side(6)[..], &over[..]].concat().join(",");
        format!(r#"{{"intersections":[{{"id":"lights","mode":"signal"}}],"walk":{{"nodes":[{nodes}],"edges":[{lines}]}}}}"#)
    }

    /// Goes along a line of such pavements and crossings from its first place to its last, and tells everywhere they were.
    fn along(places: &[(f32, f32)], crossing: usize) -> Vec<Vec2> {
        let node = |(i, (x, z)): (usize, &(f32, f32))| format!(r#"{{"id":"{i}","x":{x},"z":{z}}}"#);
        let line = |i: usize| {
            let kind = if i == crossing { "crossing" } else { "corner" };
            format!(r#"{{"kind":"{kind}","a":"{i}","b":"{}"}}"#, i + 1)
        };
        let nodes = places.iter().enumerate().map(node).collect::<Vec<_>>().join(",");
        let lines = (0..places.len() - 1).map(line).collect::<Vec<_>>().join(",");
        let text = format!(r#"{{"walk":{{"nodes":[{nodes}],"edges":[{lines}]}}}}"#);
        let walks = Walks::parse(&text, &[[-90.0, -12.0, 90.0, 12.0]]).unwrap();
        let (first, last) = (Vec2::from(places[0]), Vec2::from(places[places.len() - 1]));
        let (mut way, mut p, mut were) = (walks.way(first, last).unwrap(), first, vec![]);
        for _ in 0..900 {
            let Next::To(to) = way.next(p, 0.1, |_, _, _| true) else {
                assert!(p.distance(last) < 2.0, "it ends at {p}");
                return were;
            };
            // So near `nav::Walker` stops.
            assert!(p.distance(to) > 0.25, "it stops at {p}: {way:?}");
            p += (to - p).normalize() * 0.135;
            were.push(p);
        }
        panic!("still at {p}: {way:?}");
    }

    /// At [160, 12.5] in the city.
    #[test]
    fn nobody_stops_where_the_way_doubles_back_behind_a_crossing() {
        along(&[(-20.0, -13.0), (0.0, -13.0), (0.0, 13.65), (-0.15, 12.65), (-20.0, 12.65)], 1);
    }

    /// At [13, -593] in the city a corner behind the crossing lies out in the road.
    #[test]
    fn nobody_walks_back_into_the_road_for_a_corner_that_lies_in_it() {
        let were = along(&[(-20.0, 13.0), (0.0, 13.0), (0.0, -13.0), (1.0, -7.0), (1.0, -25.0), (1.0, -50.0)], 1);
        let back = were.windows(2).map(|w| w[1].y - w[0].y).filter(|d| *d > 0.0).sum::<f32>();
        assert!(back < 0.5, "{back} m back");
    }

    #[test]
    fn they_keep_to_the_pavement_and_wait_at_a_light() {
        let walks = Walks::parse(&street(), &[]).unwrap();
        let mut way = walks.way(Vec2::new(-100.0, -8.0), Vec2::new(120.0, 9.0)).unwrap();
        assert!((way.length() - 232.0).abs() < 0.1 && way.crossings().len() == 1, "{way:?}");
        let (mut p, mut waits, dt) = (Vec2::new(-100.0, -8.0), 0.0, 0.1);
        for i in 0..3000 {
            let green = i as f32 * dt > 120.0;
            match way.next(p, dt, |c, _, _| c.light.is_some_and(|l| l.axis == 1 && walks.junctions[l.junction] == "lights") && green) {
                Next::To(to) => p += (to - p).normalize_or_zero() * 1.35 * dt,
                Next::Waits => {
                    waits += dt;
                    assert!(p.distance(Vec2::new(0.0, -6.0)) < 1.0, "waits at {p}");
                }
                Next::End => {
                    assert!(p.distance(Vec2::new(120.0, 6.0)) < 2.0 && waits > 30.0, "at {p}, waited {waits} s");
                    return;
                }
            }
            assert!(p.y.abs() > 5.0 || p.x.abs() < 1.0, "in the road at {p}");
        }
        panic!("still at {p}: {way:?}");
    }

    /// The real city, where it has been fetched: from all its corners to the station, at a walk, between everything that stands there.
    #[test]
    fn from_every_corner_of_the_real_city_they_get_to_the_station() {
        use oc_city::collide::World;
        let folder = oc_city::export::folder();
        if !folder.exists() {
            return;
        }
        let city = oc_city::export::City::read(&folder).unwrap();
        let world = World::from_city(&city);
        let roads = city.tiles.iter().flat_map(|t| &t.roads).filter(|r| r.kind != 4).map(|r| [r.x0, r.z0, r.x1, r.z1]).collect::<Vec<_>>();
        let walks = Walks::parse(&std::fs::read_to_string(folder.join("graph.json")).unwrap(), &roads).unwrap();
        let door = Vec2::new(234.72, 119.88);
        // Larkhaven, across the bay, has its own station.
        let here = walks.nodes.iter().filter(|n| n.x < 1500.0);
        let mut ways: Vec<(f32, Vec2)> = here.map(|n| (walks.way(*n, door).expect("a way").length(), *n)).collect();
        ways.sort_by(|a, b| b.0.total_cmp(&a.0));
        assert!((1400.0..2200.0).contains(&ways[0].0), "{ways:?}");
        // The longest one, and others from places that are far from each other.
        let mut from: Vec<Vec2> = vec![];
        for (_, n) in &ways {
            if from.iter().all(|f| f.distance(*n) > 260.0) {
                from.push(*n);
            }
        }
        assert!(from.len() > 8, "{from:?}");
        let mut stuck = vec![];
        for start in from {
            let mut way = walks.way(start, door).unwrap();
            let (mut p, mut me, mut seconds, dt) = (start, crate::nav::Walker::default(), 0.0, 0.05);
            let (mut nearest, most) = ((f32::INFINITY, 0.0), way.length() / 1.35 * 1.3 + 20.0);
            loop {
                seconds += dt;
                let to = match way.next(p, dt, |_, _, _| true) {
                    Next::To(to) => to,
                    _ => break,
                };
                let feet = glam::Vec3::new(p.x, world.ground(p, 1.0, 0.0), p.y);
                p += me.way(&world, &[], feet, to, 10.0 + f64::from(seconds), dt, &mut 1) * 1.35 * dt;
                p = world.slide(p, 0.3, feet.y + 0.25, feet.y + 1.4).0;
                if way.left() < nearest.0 - 1.0 {
                    nearest = (way.left(), seconds);
                }
                // As in the game: after so long on the spot they give up.
                if seconds - nearest.1 > 35.0 || seconds > most {
                    stuck.push((start, p, way.left(), seconds));
                    break;
                }
            }
        }
        assert!(stuck.is_empty(), "from, stuck at, metres left, seconds: {stuck:?}");
    }

    #[test]
    fn without_a_light_they_wait_for_a_gap_but_not_for_ever() {
        let (a, b) = (Vec2::new(0.0, -6.0), Vec2::new(0.0, 6.0));
        let car = |x: f32, v: f32| Comes { at: Vec2::new(x, 0.0), velocity: Vec2::new(v, 0.0), half: 2.4 };
        let may = |walk: Option<bool>, car: Comes, waited: f32| may_cross(a, b, walk, [car].into_iter(), 1.35, waited);
        // From the left, 5 s away, and gone by.
        assert!(!may(None, car(-60.0, 11.0), 0.0) && may(None, car(-60.0, 11.0), 13.0) && !may(None, car(-20.0, 11.0), 13.0));
        assert!(may(None, car(20.0, 11.0), 0.0) && !may(None, car(0.0, 0.0), 0.0) && may(None, car(0.0, 0.0), 13.0));
        // Before a light the cars stand, and one out of order does not hold them up for ever.
        assert!(may(Some(true), car(-20.0, 2.0), 0.0) && !may(Some(true), car(-10.0, 14.0), 0.0));
        assert!(!may(Some(false), car(20.0, 11.0), 99.0) && may(Some(false), car(20.0, 11.0), 101.0));
    }
}
