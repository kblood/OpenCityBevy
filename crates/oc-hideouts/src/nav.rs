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
/// A jump gets the player this high, and a deeper drop hurts.
const JUMP: f32 = 0.82;
const DROP: f32 = 3.05;
/// A metre over a landing pad is as long as so many beside it.
const PAD: f32 = 12.0;
/// How far outside the fence it goes.
const MARGIN: f32 = 7.0;

/// The cells around one.
const SIDES: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
/// Packed: the bytes of a place, and what marks a step that is not to a neighbour.
const PLACE: usize = 17;
const FAR: u8 = 0xF0;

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
    cell: (u16, u16),
    /// The next place in the same cell, on another floor.
    other: u32,
    /// Where one gets from here, but for the lifts: the number of the place, and how in the two highest bits. A city has a hundred
    /// thousand places, so nothing of its own is asked for each.
    next: [u32; SIDES.len()],
}
/// No place, or no step.
const NONE: u32 = u32::MAX;
/// Places of a hideout at most: above are the bits for the kind of the step.
const PLACES: u32 = 1 << 30;

impl Node {
    fn new(at: Vec3, cell: (i32, i32)) -> Node {
        Node { at, cell: (cell.0 as u16, cell.1 as u16), other: NONE, next: [NONE; SIDES.len()] }
    }
    fn cell(&self) -> (i32, i32) {
        (self.cell.0 as i32, self.cell.1 as i32)
    }
    /// False if there is no room for it, or no such place.
    fn add(&mut self, (to, step): (u32, Move)) -> bool {
        let Some(free) = self.next.iter_mut().find(|n| **n == NONE).filter(|_| to < PLACES) else { return false };
        *free = to | (step as u32) << 30;
        true
    }
}

/// Grown bit by bit with [`Nav::grow`].
#[derive(Clone, Debug)]
pub struct Nav {
    pub nodes: Vec<Node>,
    corner: Vec2,
    low: f32,
    high: f32,
    size: (i32, i32),
    /// The first place of every cell, row by row.
    cells: Vec<u32>,
    /// From where to where, both ways.
    lifts: Vec<(u32, u32)>,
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
        let size = (size.x + 1, size.y + 1);
        let mut nav = Nav {
            nodes: Vec::new(),
            corner,
            low: layout.at.y - 3.6,
            high: layout.top() + 7.0,
            size,
            cells: vec![NONE; (size.0 * size.1) as usize],
            lifts: Vec::new(),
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
                nav.lifts.extend([(a, b), (b, a)]);
            }
        }
        nav
    }

    /// Begins a floor at the place to stand nearest to `at`.
    fn seed(&mut self, world: &World, at: Vec3) -> Option<u32> {
        let c = self.cell(at);
        let around = (-2..=2).flat_map(|x| (-2..=2).map(move |z| (c.0 + x, c.1 + z)));
        let all = around
            .filter(|here| self.index(*here).is_some())
            .filter_map(|here| Some((here, self.stand(world, here, at.y + 0.3).filter(|p| (p.y - at.y).abs() < 0.4)?)));
        let (here, p) = all.min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))?;
        Some(self.node(here, p))
    }

    /// Where a cell is in `cells`; none outside.
    fn index(&self, cell: (i32, i32)) -> Option<usize> {
        let inside = (0..self.size.0).contains(&cell.0) && (0..self.size.1).contains(&cell.1);
        inside.then(|| (cell.1 * self.size.0 + cell.0) as usize)
    }

    /// The places in a cell, in the order they were found.
    fn places(&self, cell: (i32, i32)) -> impl Iterator<Item = u32> {
        let first = self.index(cell).map(|i| self.cells[i]).filter(|n| *n != NONE);
        std::iter::successors(first, |n| Some(self.nodes[*n as usize].other).filter(|n| *n != NONE))
    }

    /// Where one gets from a place, and how.
    pub fn next(&self, n: u32) -> impl Iterator<Item = (u32, Move)> {
        let lifts = self.lifts.iter().filter(move |l| l.0 == n).map(|l| (l.1, Move::Lift));
        let steps = self.nodes[n as usize].next.iter().take_while(|n| **n != NONE);
        lifts.chain(steps.map(|n| (n & (PLACES - 1), [Move::Walk, Move::Climb, Move::Lift][(n >> 30).min(2) as usize])))
    }

    fn cell(&self, p: Vec3) -> (i32, i32) {
        let c = ((Vec2::new(p.x, p.z) - self.corner) / CELL).round().as_ivec2();
        (c.x, c.y)
    }

    /// A place to stand in a cell, on the highest floor up to `reach`.
    fn stand(&self, world: &World, cell: (i32, i32), reach: f32) -> Option<Vec3> {
        let p = self.corner + Vec2::new(cell.0 as f32, cell.1 as f32) * CELL;
        if p.x > QUAY - RADIUS {
            return None;
        }
        let y = world.ground(p, reach, EDGE);
        let (q, _) = world.slide(p, RADIUS, y + STEP_UP, y + HEIGHT);
        if q.distance(p) > 0.2 || y < self.low || y > self.high {
            return None;
        }
        // Moved a little, the floor may be another step.
        let y = world.ground(q, y + STEP_UP, EDGE);
        Some(Vec3::new(q.x, y, q.y))
    }

    fn node(&mut self, cell: (i32, i32), at: Vec3) -> u32 {
        if let Some(n) = self.places(cell).find(|n| (self.nodes[*n as usize].at.y - at.y).abs() < 0.12) {
            return n;
        }
        self.push(Node::new(at, cell))
    }

    /// A new place, the last in its cell.
    fn push(&mut self, node: Node) -> u32 {
        let n = self.nodes.len() as u32;
        match (self.places(node.cell()).last(), self.index(node.cell())) {
            (Some(last), _) => self.nodes[last as usize].other = n,
            (None, Some(i)) => self.cells[i] = n,
            (None, None) => {}
        }
        self.nodes.push(node);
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
            let (from, cell) = (self.nodes[i].at, self.nodes[i].cell());
            for (dx, dz) in SIDES {
                let to = (cell.0 + dx, cell.1 + dz);
                if self.index(to).is_none() {
                    continue;
                }
                let found = self.stand(world, to, from.y + JUMP).filter(|p| p.y <= from.y + JUMP + 0.01 && p.y >= from.y - DROP);
                let found = found.filter(|p| free(world, from, *p));
                // Something to jump on may hide the floor beside it.
                let low = || self.stand(world, to, from.y + STEP_UP).filter(|p| p.y >= from.y - DROP && free(world, from, *p));
                let Some(at) = found.or_else(low) else { continue };
                let step = if (at.y - from.y).abs() <= STEP_UP { Move::Walk } else { Move::Climb };
                let n = self.node(to, at);
                self.nodes[i].add((n, step));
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
        for n in 0..self.nodes.len() as u32 {
            for (m, _) in self.next(n).filter(|m| m.1 == Move::Walk) {
                let (a, b) = (root(&mut part, n), root(&mut part, m));
                part[a as usize] = b;
            }
        }
        (0..part.len() as u32).map(|n| root(&mut part, n)).collect()
    }

    /// All of it in a few bytes a place, for [`Nav::unpack`]: slow machines read it instead of finding it out.
    pub fn pack(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for v in [self.corner.x, self.corner.y, self.low, self.high] {
            out.extend(v.to_le_bytes());
        }
        for v in [self.size.0 as u32, self.size.1 as u32, self.nodes.len() as u32, self.pads.len() as u32] {
            out.extend(v.to_le_bytes());
        }
        for v in self.pads.iter().flat_map(|(at, far)| [at.x, at.y, at.z, *far]) {
            out.extend(v.to_le_bytes());
        }
        for (i, n) in self.nodes.iter().enumerate() {
            for v in n.at.to_array() {
                out.extend(v.to_le_bytes());
            }
            out.extend(n.cell.0.to_le_bytes());
            out.extend(n.cell.1.to_le_bytes());
            out.push(self.next(i as u32).count() as u8);
        }
        for (i, n) in self.nodes.iter().enumerate() {
            let here = n.cell();
            for (to, step) in self.next(i as u32) {
                let cell = self.nodes[to as usize].cell();
                let side = SIDES.iter().position(|s| (here.0 + s.0, here.1 + s.1) == cell);
                let nth = self.places(cell).position(|m| m == to).filter(|n| *n < 15);
                match (side, nth, step) {
                    (Some(side), Some(nth), Move::Walk | Move::Climb) => {
                        out.push((nth << 4) as u8 | ((step == Move::Climb) as u8) << 3 | side as u8);
                    }
                    // Anything else in full, after a byte that no neighbour has: the sixteenth floor of a cell.
                    _ => {
                        out.push(FAR | step as u8);
                        out.extend(to.to_le_bytes());
                    }
                }
            }
        }
        out
    }

    /// `None` if the bytes are not from [`Nav::pack`].
    pub fn unpack(mut bytes: &[u8]) -> Option<Nav> {
        fn four(b: &mut &[u8]) -> Option<[u8; 4]> {
            let (a, rest) = b.split_first_chunk()?;
            *b = rest;
            Some(*a)
        }
        let b = &mut bytes;
        let mut float = || four(b).map(f32::from_le_bytes);
        let (corner, low, high) = (Vec2::new(float()?, float()?), float()?, float()?);
        let mut number = || four(b).map(u32::from_le_bytes);
        let (size, count, landings) = ((number()? as i32, number()? as i32), number()? as usize, number()?);
        let mut pads = Vec::new();
        for _ in 0..landings {
            let mut float = || four(b).map(f32::from_le_bytes);
            pads.push((Vec3::new(float()?, float()?, float()?), float()?));
        }
        if !(1..=1 << 12).contains(&size.0) || !(1..=1 << 12).contains(&size.1) {
            return None;
        }
        let (cells, lifts) = (vec![NONE; (size.0 * size.1) as usize], Vec::new());
        let mut nav = Nav { nodes: Vec::new(), corner, low, high, size, cells, lifts, grown: count, pads, part: Vec::new() };
        let (places, mut steps) = b.split_at_checked(count.checked_mul(PLACE)?)?;
        nav.nodes.reserve_exact(count);
        for p in places.chunks_exact(PLACE) {
            let float = |k: usize| f32::from_le_bytes([p[k], p[k + 1], p[k + 2], p[k + 3]]);
            let cell = (u16::from_le_bytes([p[12], p[13]]) as i32, u16::from_le_bytes([p[14], p[15]]) as i32);
            nav.index(cell)?;
            nav.push(Node::new(Vec3::new(float(0), float(4), float(8)), cell));
        }
        for (i, p) in places.chunks_exact(PLACE).enumerate() {
            let cell = nav.nodes[i].cell();
            for _ in 0..p[16] {
                let (&step, rest) = steps.split_first()?;
                steps = rest;
                let next = if step & FAR == FAR {
                    let to = u32::from_le_bytes(four(&mut steps)?);
                    (to, [Move::Walk, Move::Climb, Move::Lift][(step & 3).min(2) as usize])
                } else {
                    let side = SIDES[(step & 7) as usize];
                    let to = nav.places((cell.0 + side.0, cell.1 + side.1)).nth((step >> 4) as usize)?;
                    (to, if step & 8 != 0 { Move::Climb } else { Move::Walk })
                };
                if next.0 as usize >= count {
                    return None;
                }
                if next.1 == Move::Lift {
                    nav.lifts.push((i as u32, next.0));
                } else if !nav.nodes[i].add(next) {
                    return None;
                }
            }
        }
        if !steps.is_empty() {
            return None;
        }
        nav.part = nav.parts();
        Some(nav)
    }

    pub fn nearest(&self, at: Vec3, within: f32) -> Option<u32> {
        let c = self.cell(at);
        let r = (within / CELL).ceil() as i32;
        let mut best: Option<(f32, u32)> = None;
        for (dx, dz) in (-r..=r).flat_map(|x| (-r..=r).map(move |z| (x, z))) {
            for n in self.places((c.0 + dx, c.1 + dz)) {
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
            for (m, step) in self.next(n) {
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

/// Whether nothing stands between two neighbouring places.
fn free(world: &World, a: Vec3, b: Vec3) -> bool {
    let y = a.y.max(b.y);
    [0.33, 0.67].iter().all(|t| {
        let p = a.lerp(b, *t);
        let p = Vec2::new(p.x, p.z);
        world.slide(p, RADIUS, y + STEP_UP, y + HEIGHT).0.distance(p) < 0.12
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
            && world.slide(q, RADIUS + 0.04, a.y + STEP_UP, a.y + HEIGHT).0.distance(q) < 0.01
    })
}
