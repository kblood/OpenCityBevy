//! Where one can walk in a hideout, on several floors: a grid of half metres, found out from the solids themselves with the same
//! numbers as the walker, so that it is right for whatever stands there.

use crate::{
    layout::Layout,
    sense::{clear, flat},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{QUAY, World};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};

const CELL: f32 = 0.5;
/// The walker's own numbers.
const RADIUS: f32 = 0.34;
const HEIGHT: f32 = 1.76;
const STEP_UP: f32 = 0.35;
const EDGE: f32 = 0.14;
/// So much of a corner may still be touched when there is room.
const TOUCH: f32 = 0.03;
/// A jump gets the player this high, and a deeper drop hurts.
const JUMP: f32 = 0.82;
const DROP: f32 = 3.05;
/// A metre over a landing pad is as long as so many beside it.
const PAD: f32 = 12.0;
/// How far outside the fence it goes.
const MARGIN: f32 = 7.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Walk,
    /// Jumps and drops, only for the player.
    Climb,
    /// From one door to the other: the player, and [`Nav::lift`] for those who come to help.
    Lift,
}
#[derive(Clone, Debug)]
pub struct Node {
    pub at: Vec3,
    pub next: Vec<(u32, Move)>,
    cell: (i32, i32),
}

/// Grown bit by bit with [`Nav::grow`].
#[derive(Clone, Debug)]
pub struct Nav {
    pub nodes: Vec<Node>,
    corner: Vec2,
    low: f32,
    high: f32,
    size: (i32, i32),
    cells: HashMap<(i32, i32), Vec<u32>>,
    grown: usize,
    /// Where helicopters land; ways on foot lead around.
    pads: Vec<(Vec3, f32)>,
    /// Which nodes hang together on foot, once all are there.
    part: Vec<u32>,
}

impl Nav {
    pub fn new(layout: &Layout, world: &World) -> Nav {
        let corner = Vec2::new(layout.at.x, layout.at.z) - layout.half - MARGIN;
        let size = ((layout.half + MARGIN) * 2.0 / CELL).as_ivec2();
        let mut nav = Nav {
            nodes: Vec::new(),
            corner,
            low: layout.at.y - 3.6,
            high: layout.top() + 7.0,
            size: (size.x + 1, size.y + 1),
            cells: HashMap::new(),
            grown: 0,
            pads: layout.pads.clone(),
            part: Vec::new(),
        };
        // The first that can be stood on: by the safe, or where a guard stands.
        let seeds = [layout.heart].into_iter().chain(layout.guards.iter().map(|g| g.stops[0].at));
        for at in seeds {
            if nav.seed(world, at).is_some() {
                break;
            }
        }
        for lift in &layout.lifts {
            if let [Some(a), Some(b)] = lift.ends.map(|end| nav.seed(world, end.1)) {
                nav.nodes[a as usize].next.push((b, Move::Lift));
                nav.nodes[b as usize].next.push((a, Move::Lift));
            }
        }
        nav
    }

    /// Begins a floor at the place to stand nearest to `at`.
    fn seed(&mut self, world: &World, at: Vec3) -> Option<u32> {
        let c = self.cell(at);
        let around = (-2..=2).flat_map(|x| (-2..=2).map(move |z| (c.0 + x, c.1 + z)));
        let all = around.filter_map(|here| Some((here, self.stand(world, here, at.y + 0.3).filter(|p| (p.y - at.y).abs() < 0.4)?)));
        let (here, p) = all.min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))?;
        Some(self.node(here, p))
    }

    fn cell(&self, p: Vec3) -> (i32, i32) {
        let c = ((Vec2::new(p.x, p.z) - self.corner) / CELL).round().as_ivec2();
        (c.x, c.y)
    }

    /// A place to stand in a cell, on the highest floor up to `reach`.
    fn stand(&self, world: &World, cell: (i32, i32), reach: f32) -> Option<Vec3> {
        let p = self.corner + Vec2::new(cell.0 as f32, cell.1 as f32) * CELL;
        if p.x > QUAY - RADIUS && !oc_city::outland::COAST.near(p) {
            return None;
        }
        let y = world.ground(p, reach, EDGE);
        let (q, _) = slide(world, p, RADIUS, y + STEP_UP, y + HEIGHT);
        if q.distance(p) > 0.2 || y < self.low || y > self.high {
            return None;
        }
        // Out of the wall and into the box beside it: the gap is too narrow for anybody.
        if slide(world, q, RADIUS - TOUCH, y + STEP_UP, y + HEIGHT).1.is_some() {
            return None;
        }
        // Moved a little, the floor may be another step.
        let y = world.ground(q, y + STEP_UP, EDGE);
        Some(Vec3::new(q.x, y, q.y))
    }

    fn node(&mut self, cell: (i32, i32), at: Vec3) -> u32 {
        let here = self.cells.entry(cell).or_default();
        if let Some(&n) = here.iter().find(|n| (self.nodes[**n as usize].at.y - at.y).abs() < 0.12) {
            return n;
        }
        let n = self.nodes.len() as u32;
        here.push(n);
        self.nodes.push(Node { at, next: Vec::new(), cell });
        n
    }

    pub fn done(&self) -> bool {
        self.grown == self.nodes.len()
    }

    /// Looks at up to `most` more places. True when nothing is left to look at.
    pub fn grow(&mut self, world: &World, most: usize) -> bool {
        for _ in 0..most {
            if self.done() {
                break;
            }
            let i = self.grown;
            self.grown += 1;
            let (from, cell) = (self.nodes[i].at, self.nodes[i].cell);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let to = (cell.0 + dx, cell.1 + dz);
                if to.0 < 0 || to.1 < 0 || to.0 >= self.size.0 || to.1 >= self.size.1 {
                    continue;
                }
                let found = self.stand(world, to, from.y + JUMP).filter(|p| p.y <= from.y + JUMP + 0.01 && p.y >= from.y - DROP);
                let found = found.filter(|p| free(world, from, *p));
                // Something to jump on may hide the floor beside it.
                let low = || self.stand(world, to, from.y + STEP_UP).filter(|p| p.y >= from.y - DROP && free(world, from, *p));
                let Some(at) = found.or_else(low) else { continue };
                let step = if (at.y - from.y).abs() <= STEP_UP { Move::Walk } else { Move::Climb };
                let n = self.node(to, at);
                self.nodes[i].next.push((n, step));
            }
        }
        if self.done() && self.part.len() < self.nodes.len() {
            self.part = self.parts();
        }
        self.done()
    }

    fn parts(&self) -> Vec<u32> {
        let mut part: Vec<u32> = (0..self.nodes.len() as u32).collect();
        fn root(part: &mut [u32], mut n: u32) -> u32 {
            while part[n as usize] != n {
                part[n as usize] = part[part[n as usize] as usize];
                n = part[n as usize];
            }
            n
        }
        for (i, node) in self.nodes.iter().enumerate() {
            for (m, _) in node.next.iter().filter(|m| m.1 == Move::Walk) {
                let (a, b) = (root(&mut part, i as u32), root(&mut part, *m));
                part[a as usize] = b;
            }
        }
        (0..part.len() as u32).map(|n| root(&mut part, n)).collect()
    }

    pub fn nearest(&self, at: Vec3, within: f32) -> Option<u32> {
        let c = self.cell(at);
        let r = (within / CELL).ceil() as i32;
        let mut best: Option<(f32, u32)> = None;
        for (dx, dz) in (-r..=r).flat_map(|x| (-r..=r).map(move |z| (x, z))) {
            for &n in self.cells.get(&(c.0 + dx, c.1 + dz)).into_iter().flatten() {
                let d = self.nodes[n as usize].at - at;
                let far = Vec2::new(d.x, d.z).length() + (d.y.abs() - 0.3).max(0.0) * 2.0;
                if far <= within && best.is_none_or(|b| far < b.0) {
                    best = Some((far, n));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// The way on foot, without jumps unless `climb`. The first point is near `from`.
    pub fn path(&self, world: &World, from: Vec3, to: Vec3, climb: bool) -> Option<Vec<Vec3>> {
        let (a, b) = (self.nearest(from, 2.0)?, self.nearest(to, 2.0)?);
        if !climb && self.part.get(a as usize) != self.part.get(b as usize) {
            // On another floor. No need to look everywhere for a way.
            return None;
        }
        let nodes = self.route(a, b, climb)?;
        let points: Vec<Vec3> = nodes.iter().map(|n| self.nodes[*n as usize].at).collect();
        if climb {
            return Some(points);
        }
        // Cut the corners of the grid where the ground is even and free.
        let mut out = vec![points[0]];
        let mut i = 0;
        while i + 1 < points.len() {
            let mut far = i + 1;
            while far + 1 < points.len() && far - i < 24 && self.short_cut(world, points[i], points[far + 1]) {
                far += 1;
            }
            out.push(points[far]);
            i = far;
        }
        Some(out)
    }

    pub fn on_pad(&self, p: Vec3) -> bool {
        self.pads.iter().any(|(at, far)| (p.y - at.y).abs() < 2.0 && flat(p - *at).length() < *far)
    }

    /// Straight on, and no nearer to the middle of a pad than one is at either end.
    fn short_cut(&self, world: &World, a: Vec3, b: Vec3) -> bool {
        let (from, way) = (flat(a), flat(b - a));
        let around = self.pads.iter().filter(|(at, _)| (a.y - at.y).abs() < 2.0).all(|(at, far)| {
            let middle = flat(*at);
            let t = ((middle - from).dot(way) / way.length_squared().max(0.01)).clamp(0.0, 1.0);
            let ends = middle.distance(from).min(middle.distance(from + way));
            middle.distance(from + way * t) > ends.min(*far) - 0.05
        });
        around && straight(world, a, b)
    }

    /// The lift to take from `from` to `to`, when they are on different floors that one joins: its door here, and the place and the
    /// way one looks when stepping out.
    pub fn lift(&self, layout: &Layout, from: Vec3, to: Vec3) -> Option<(Vec3, Vec3, f32)> {
        if layout.lifts.is_empty() {
            return None;
        }
        let part = |p: Vec3| self.nearest(p, 2.0).and_then(|n| self.part.get(n as usize));
        let (here, there) = (part(from)?, part(to)?);
        if here == there {
            return None;
        }
        let ends = layout.lifts.iter().flat_map(|l| [(l.ends[0], l.ends[1]), (l.ends[1], l.ends[0])]);
        ends.filter(|(a, b)| part(a.1) == Some(here) && part(b.1) == Some(there))
            .min_by(|a, b| a.0.1.distance(from).total_cmp(&b.0.1.distance(from)))
            .map(|(a, b)| (a.1, b.1, b.2))
    }

    /// Whether no way on foot leads from one place to the other. Off the grid nobody knows.
    pub fn apart(&self, from: Vec3, to: Vec3) -> bool {
        let part = |p: Vec3| self.nearest(p, 2.0).and_then(|n| self.part.get(n as usize));
        part(from).zip(part(to)).is_some_and(|(a, b)| a != b)
    }

    /// From a place on the grid to one outside it, on about the same height: to the edge, and on from there where nothing stands
    /// between.
    pub fn outside(&self, world: &World, from: Vec3, to: Vec3) -> Option<Vec<Vec3>> {
        let a = self.nearest(from, 2.0)?;
        let far = |n: &usize| self.nodes[*n].at.distance_squared(to);
        let near = (0..self.nodes.len()).filter(|n| self.part.get(*n) == self.part.get(a as usize));
        let edge = self.nodes[near.min_by(|a, b| far(a).total_cmp(&far(b)))?].at;
        if (edge.y - to.y).abs() > 2.5 {
            return None;
        }
        let mut path = self.path(world, from, edge, false)?;
        if [0.5, 1.2].iter().all(|y| clear(world, edge + Vec3::Y * y, to + Vec3::Y * y)) {
            path.push(to);
        }
        Some(path)
    }

    pub fn route(&self, a: u32, b: u32, climb: bool) -> Option<Vec<u32>> {
        let goal = self.nodes[b as usize].at;
        // Centimetres, so that they can be compared.
        let far = |n: u32| (self.nodes[n as usize].at.distance(goal) * 100.0) as u32;
        let mut open = BinaryHeap::from([Reverse((far(a), a))]);
        let mut came: HashMap<u32, (u32, u32)> = HashMap::from([(a, (0, a))]);
        while let Some(Reverse((guess, n))) = open.pop() {
            if n == b {
                let mut way = vec![b];
                while let Some(&(_, before)) = way.last().and_then(|n| came.get(n)) {
                    if way.last() == Some(&before) {
                        break;
                    }
                    way.push(before);
                }
                way.reverse();
                return Some(way);
            }
            let cost = came[&n].0;
            if guess > cost + far(n) {
                continue;
            }
            for &(m, step) in &self.nodes[n as usize].next {
                if step != Move::Walk && !climb {
                    continue;
                }
                let to = self.nodes[m as usize].at;
                let dear = if !climb && self.on_pad(to) { PAD } else { 1.0 };
                let more = cost + (self.nodes[n as usize].at.distance(to) * dear * 100.0) as u32 + 1;
                if came.get(&m).is_none_or(|c| more < c.0) {
                    came.insert(m, (more, n));
                    open.push(Reverse((more + far(m), m)));
                }
            }
        }
        None
    }
}

/// The walker's own push out of whatever stands there, but for a shut door that opens for whoever comes.
fn slide(world: &World, p: Vec2, radius: f32, low: f32, high: f32) -> (Vec2, Option<Vec2>) {
    world.slide_past(p, radius, low, high, |b| b.gives)
}

/// Whether nothing stands between two neighbouring places.
fn free(world: &World, a: Vec3, b: Vec3) -> bool {
    let y = a.y.max(b.y);
    [0.33, 0.67].iter().all(|t| {
        let p = a.lerp(b, *t);
        let p = Vec2::new(p.x, p.z);
        slide(world, p, RADIUS, y + STEP_UP, y + HEIGHT).0.distance(p) < 0.12
    })
}

/// Whether one can walk in a straight line over even ground.
pub fn straight(world: &World, a: Vec3, b: Vec3) -> bool {
    let d = b - a;
    if d.y.abs() > 0.05 {
        return false;
    }
    let n = (Vec2::new(d.x, d.z).length() / 0.4).ceil().max(1.0);
    (1..n as u32).all(|i| {
        let p = a + d * (i as f32 / n);
        let q = Vec2::new(p.x, p.z);
        (world.ground(q, a.y + STEP_UP, EDGE) - a.y).abs() < 0.05
            && slide(world, q, RADIUS + 0.04, a.y + STEP_UP, a.y + HEIGHT).0.distance(q) < 0.01
    })
}
