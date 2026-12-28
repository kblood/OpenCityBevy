//! The search for a way on foot round whatever stands in between, for those who chase somebody: a grid of small squares round the
//! one who walks. It can be done a piece at a time.

use crate::collide::World;
use glam::{IVec2, Vec2, Vec3};
use std::{cmp::Reverse, collections::BinaryHeap};

/// How much room a person needs, to all sides and between these heights above their feet.
pub const RADIUS: f32 = 0.38;
pub const LOW: f32 = 0.5;
pub const HIGH: f32 = 1.5;
/// Metres from square to square.
pub const CELL: f32 = 0.75;
const HALF: i32 = 40;
const SIDE: i32 = HALF * 2 + 1;
/// What stands in the squares is found out for blocks of so many by so many at once.
const BLOCK: i32 = 9;
const BLOCKS: i32 = SIDE / BLOCK;
/// Cars farther from the start than this are not in the way of any square.
pub const REACH: f32 = HALF as f32 * CELL + 6.0;

const AROUND: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

const FREE: u8 = 1;
const TAKEN: u8 = 2;
/// Reached, or reached more cheaply than before, and not gone on from yet.
const WAITS: u8 = 4;

#[derive(Clone, Copy, Debug)]
struct Square {
    cost: f32,
    /// Which of `AROUND` led here.
    step: u8,
    marks: u8,
}

/// A car from above.
#[derive(Clone, Copy, Debug)]
pub struct Outline {
    pub at: Vec2,
    /// Unit vectors.
    pub right: Vec2,
    pub ahead: Vec2,
    /// Half width, half length.
    pub half: Vec2,
}

#[derive(Clone, Debug)]
pub struct Search {
    pub from: Vec3,
    to: Vec2,
    cars: Vec<Outline>,
    squares: Vec<Square>,
    /// A bit for every block that is known.
    known: u128,
    /// Cheapest first, made by `entry`.
    open: BinaryHeap<Reverse<u32>>,
    /// The reached square nearest to `to`, and how far that is.
    best: (f32, i32),
    /// The search ends in a square this near.
    enough: f32,
}

fn index(c: IVec2) -> i32 {
    (c.y + HALF) * SIDE + c.x + HALF
}
/// The length of a way in whole centimetres, which order cleanly, up to 5 km, and with it in one number the square.
fn entry(metres: f32, square: i32) -> Reverse<u32> {
    Reverse(((metres * 100.0) as u32).min((1 << 19) - 1) << 13 | square as u32)
}

impl Search {
    /// From somebody's feet to a place, with those cars in the way that are within [`REACH`].
    pub fn new(world: &World, from: Vec3, to: Vec2, cars: Vec<Outline>) -> Search {
        let start = index(IVec2::ZERO);
        let far = Vec2::new(from.x, from.z).distance(to);
        let mut s = Search {
            from,
            to,
            cars,
            squares: vec![Square { cost: f32::INFINITY, step: 0, marks: 0 }; (SIDE * SIDE) as usize],
            known: 0,
            open: BinaryHeap::with_capacity(512),
            best: (far, start),
            enough: 0.0,
        };
        s.squares[start as usize] = Square { cost: 0.0, step: 0, marks: FREE | WAITS };
        s.open.push(entry(far, start));
        s.enough = s.nearest(world);
        s
    }

    fn place(&self, x: i32, z: i32) -> Vec2 {
        Vec2::new(self.from.x, self.from.z) + Vec2::new((x - HALF) as f32, (z - HALF) as f32) * CELL
    }

    /// Finds out in which squares of a block something stands.
    fn learn(&mut self, world: &World, block: IVec2) {
        let first = block * BLOCK;
        let (low, high) = (self.place(first.x, first.y), self.place(first.x + BLOCK - 1, first.y + BLOCK - 1));
        let corner = low - RADIUS;
        // The squares of this block whose middles lie between two places, give or take a centimetre.
        let within = |a: Vec2, b: Vec2| {
            let (a, b) = ((a - corner) / CELL, (b - corner) / CELL);
            let half = RADIUS / CELL;
            let from = |v: f32| ((v.max(0.0) + 0.987 - half) as i32).min(BLOCK);
            let to = |v: f32| ((v.max(0.0) + 1.013 - half) as i32).min(BLOCK);
            (first + IVec2::new(from(a.x), from(a.y)), first + IVec2::new(to(b.x), to(b.y)))
        };
        let (origin, squares) = (Vec2::new(self.from.x, self.from.z), &mut self.squares);
        let mut mark = |(a, b): (IVec2, IVec2), hits: &dyn Fn(Vec2) -> bool| {
            for z in a.y..b.y {
                for x in a.x..b.x {
                    let s = &mut squares[(z * SIDE + x) as usize];
                    // The same sum as in `place`.
                    if s.marks & (TAKEN | FREE) == 0 && hits(origin + Vec2::new((x - HALF) as f32, (z - HALF) as f32) * CELL) {
                        s.marks |= TAKEN;
                    }
                }
            }
        };
        world.solids_between(corner, high + RADIUS, self.from.y + LOW, self.from.y + HIGH, |b| {
            if b.gives {
                return;
            }
            let (min, max) = b.outline();
            mark(within(min - RADIUS, max + RADIUS), &|p| b.touches(p, RADIUS));
        });
        for c in &self.cars {
            let reach = c.right.abs() * c.half.x + c.ahead.abs() * c.half.y + 2.0 * RADIUS;
            if (c.at + reach).cmpgt(low).all() && (c.at - reach).cmplt(high).all() {
                mark(within(c.at - reach, c.at + reach), &|p| {
                    let d = p - c.at;
                    d.dot(c.right).abs() < c.half.x + RADIUS && d.dot(c.ahead).abs() < c.half.y + RADIUS
                });
            }
        }
        self.known |= 1 << (block.y * BLOCKS + block.x);
    }

    /// Whether a person can stand there.
    fn free(&mut self, world: &World, x: i32, z: i32) -> bool {
        if !(0..SIDE).contains(&x) || !(0..SIDE).contains(&z) {
            return false;
        }
        let i = (z * SIDE + x) as usize;
        if self.squares[i].marks & (FREE | TAKEN) == 0 {
            let block = IVec2::new(x / BLOCK, z / BLOCK);
            if self.known >> (block.y * BLOCKS + block.x) & 1 == 0 {
                self.learn(world, block);
            }
            if self.squares[i].marks & TAKEN == 0 {
                self.squares[i].marks |= if world.walks(self.place(x, z), RADIUS) { FREE } else { TAKEN };
            }
        }
        self.squares[i].marks & FREE != 0
    }

    /// How far the free square nearest to the goal is from it. 0 if there is none for some metres around. Nobody can stand in the
    /// square nearest to the goal if that lies in a car, a wall or outside the grid; without this the search would then go through
    /// all squares.
    fn nearest(&mut self, world: &World) -> f32 {
        const RINGS: i32 = 8;
        let origin = Vec2::new(self.from.x, self.from.z);
        let most = HALF as f32 * CELL;
        let on = (self.to - origin).clamp(Vec2::splat(-most), Vec2::splat(most));
        let beyond = (origin + on).distance_squared(self.to);
        let middle = (on / CELL).round().as_ivec2();
        let mut best = f32::INFINITY;
        for ring in 0..=RINGS {
            // No square of this ring or of those outside it is nearer than this.
            let least = (ring as f32 - 0.5).max(0.0) * CELL;
            if best * best <= least * least + beyond {
                break;
            }
            for z in -ring..=ring {
                let step = if z.abs() == ring || ring == 0 { 1 } else { ring * 2 };
                for x in (-ring..=ring).step_by(step as usize) {
                    let c = middle + IVec2::new(x, z);
                    let far = self.place(c.x + HALF, c.y + HALF).distance(self.to);
                    if far < best && self.free(world, c.x + HALF, c.y + HALF) {
                        best = far;
                    }
                }
            }
        }
        if best.is_finite() { best } else { 0.0 }
    }

    /// Goes on for as many squares as `most`. True when the search is over.
    pub fn go_on(&mut self, world: &World, mut most: u32) -> bool {
        while let Some(&Reverse(first)) = self.open.peek() {
            let i = (first & ((1 << 13) - 1)) as i32;
            if self.squares[i as usize].marks & WAITS == 0 {
                self.open.pop();
                continue;
            }
            if most == 0 {
                return false;
            }
            most -= 1;
            self.open.pop();
            self.squares[i as usize].marks &= !WAITS;
            let (x, z) = (i % SIDE, i / SIDE);
            let left = self.place(x, z).distance(self.to);
            if left < self.best.0 {
                self.best = (left, i);
            }
            if left < CELL || left <= self.enough {
                self.open.clear();
                break;
            }
            let cost = self.squares[i as usize].cost;
            // The first four lie straight beside it. No cutting of corners: a slanting step needs both beside it.
            let mut beside = [false; 4];
            for (n, (dx, dz)) in AROUND.into_iter().enumerate() {
                let (there, slant) = (IVec2::new(x + dx, z + dz), n >= 4);
                if n < 4 {
                    beside[n] = self.free(world, there.x, there.y);
                }
                if if slant { !(beside[(dx < 0) as usize] && beside[2 + (dz < 0) as usize]) } else { !beside[n] } {
                    continue;
                }
                let j = there.y * SIDE + there.x;
                let c = cost + if slant { 1.414 } else { 1.0 } * CELL;
                if c + 1e-4 >= self.squares[j as usize].cost || slant && !self.free(world, there.x, there.y) {
                    continue;
                }
                let marks = self.squares[j as usize].marks | WAITS;
                self.squares[j as usize] = Square { cost: c, step: n as u8, marks };
                self.open.push(entry(c + self.place(there.x, there.y).distance(self.to), j));
            }
        }
        true
    }

    /// The corners of the way that was found. If the goal cannot be reached, it leads to the reachable square nearest to it. `clear`
    /// says whether one can walk straight from one place to another.
    pub fn corners(&self, clear: impl Fn(Vec2, Vec2) -> bool) -> Vec<Vec2> {
        let mut cells = vec![];
        let (mut x, mut z) = (self.best.1 % SIDE, self.best.1 / SIDE);
        while (x, z) != (HALF, HALF) {
            cells.push(self.place(x, z));
            let (dx, dz) = AROUND[self.squares[(z * SIDE + x) as usize].step as usize];
            (x, z) = (x - dx, z - dz);
        }
        cells.reverse();
        if self.best.0 < CELL {
            cells.push(self.to);
        }
        let (mut way, mut at, mut n) = (vec![], Vec2::new(self.from.x, self.from.z), 0);
        while n < cells.len() {
            let mut far = n;
            let mut step = 1;
            while n + step < cells.len() && clear(at, cells[n + step]) {
                far = n + step;
                step += 3;
            }
            at = cells[far];
            way.push(at);
            n = far + 1;
        }
        way
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::{Kind, Obb};

    /// Sixty turned boxes at made-up places round (0, 0), some of them over people's heads or below their knees, and four cars.
    fn yard() -> (World, Vec<Outline>) {
        let mut n = 7u32;
        let mut roll = |from: f32, to: f32| {
            n = n.wrapping_mul(1664525).wrapping_add(1013904223);
            from + (to - from) * (n >> 8) as f32 / (1 << 24) as f32
        };
        let boxes = (0..60).map(|_| {
            let (x, y, z) = (roll(-32.0, 32.0), roll(-0.5, 3.0), roll(-32.0, 32.0));
            let size = Vec3::new(roll(0.1, 9.0), roll(0.2, 2.0), roll(0.1, 5.0));
            Obb::new(Vec3::new(x, y, z), size, roll(-3.0, 3.0), 0.0, Kind::Solid)
        });
        let world = World::from_boxes(boxes.filter(|b| b.centre.length() > 6.0).collect());
        let cars = (0..4).map(|_| {
            let ahead = Vec2::from_angle(roll(-3.0, 3.0));
            let at = Vec2::new(roll(8.0, 25.0), roll(-25.0, 25.0));
            Outline { at, right: Vec2::new(ahead.y, -ahead.x), ahead, half: Vec2::new(1.0, 2.3) }
        });
        (world, cars.collect())
    }

    #[test]
    fn blocks_say_the_same_as_a_look_at_every_place() {
        let (world, cars) = yard();
        for feet in [0.0, 0.7] {
            let mut s = Search::new(&world, Vec3::new(0.3, feet, -0.2), Vec2::new(20.0, 20.0), cars.clone());
            let mut taken = 0;
            for (x, z) in (0..SIDE).flat_map(|z| (0..SIDE).map(move |x| (x, z))).filter(|c| *c != (HALF, HALF)) {
                let p = s.place(x, z);
                let car = |c: &Outline| {
                    let d = p - c.at;
                    d.dot(c.right).abs() < c.half.x + RADIUS && d.dot(c.ahead).abs() < c.half.y + RADIUS
                };
                let free = !cars.iter().any(car) && world.slide(p, RADIUS, feet + LOW, feet + HIGH).1.is_none();
                assert_eq!(s.free(&world, x, z), free, "{p}");
                taken += !free as u32;
            }
            assert!(taken > 300, "{taken}");
        }
    }

    #[test]
    fn a_search_in_pieces_finds_the_same_way() {
        let (world, cars) = yard();
        for to in [Vec2::new(25.0, 4.0), Vec2::new(-18.0, -22.0), Vec2::new(3.0, 90.0), cars[0].at] {
            let search = || Search::new(&world, Vec3::ZERO, to, cars.clone());
            let (mut whole, mut pieces, mut steps) = (search(), search(), 1);
            assert!(whole.go_on(&world, u32::MAX));
            while !pieces.go_on(&world, 10) {
                steps += 1;
            }
            let way = whole.corners(|_, _| false);
            assert!(steps > 1 && way.len() > 5);
            assert_eq!(pieces.corners(|_, _| false), way);
            assert!(way.last().unwrap().distance(to) < Vec2::ZERO.distance(to));
        }
    }
}
