//! Where each herd may be, and how it gets from one place to the next: rectangles joined by short ways, in the shape of a tree.
//! Animals never leave them, whatever they run from, so none is ever lost, and none stands in a wall.

use crate::places::*;
use glam::Vec2;

/// The herds, each with rooms of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Herd {
    Cows,
    Bull,
    Sheep,
    Goats,
    Pigs,
    Hens,
    Pond,
    Cat,
    Dog,
}

/// A room and the way into it from the one it belongs to.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub plot: Plot,
    /// The number of the room outside; the first room is its own.
    pub up: usize,
    /// Where the way begins inside, and where it ends outside.
    pub inner: Vec2,
    pub outer: Vec2,
    /// Half as wide as the way.
    pub half: f32,
}
const fn v(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}
const fn within(plot: Plot, by: f32) -> Plot {
    (v(plot.0.x + by, plot.0.y + by), v(plot.1.x - by, plot.1.y - by))
}
const fn first(plot: Plot) -> Room {
    Room { plot, up: 0, inner: Vec2::ZERO, outer: Vec2::ZERO, half: 0.0 }
}

pub const MEADOW: usize = 0;
pub const IN_BARN: usize = 1;
pub const IN_YARD: usize = 2;
pub const ON_ROAD: usize = 3;
pub const MILKING: usize = 4;
const COWS: [Room; 5] = [
    first(within(PASTURE, 1.3)),
    Room { plot: (v(-858.4, 409.0), v(-841.6, 431.0)), up: 0, inner: v(-857.0, 420.0), outer: v(-868.5, 420.0), half: 2.0 },
    Room { plot: (v(-834.0, 401.5), v(-776.0, 445.0)), up: 1, inner: v(-833.0, 420.0), outer: v(-843.0, 420.0), half: 2.0 },
    Room { plot: (v(-770.5, 418.2), v(-606.0, 422.2)), up: 2, inner: v(-769.0, 420.2), outer: v(-777.5, 420.2), half: 2.0 },
    Room { plot: (v(-813.0, 451.2), v(-799.8, 456.4)), up: 2, inner: v(-806.0, 452.0), outer: v(-806.0, 444.0), half: 1.8 },
];
const BULL: [Room; 1] = [first(within(BULL_FIELD, 1.5))];
pub const FIELD: usize = 0;
pub const IN_PEN: usize = 1;
const SHEEP: [Room; 2] =
    [first(within(SHEEP_FIELD, 1.0)), Room { plot: within(PEN, 1.3), up: 0, inner: v(-864.0, 501.0), outer: v(-868.0, 501.0), half: 2.8 }];
const GOATS: [Room; 1] = [first(within(GOAT_FIELD, 0.9))];
const PIGS: [Room; 1] = [first(within(STY, 0.9))];
const HENS: [Room; 2] = [
    first((v(-805.2, 377.8), v(-788.8, 392.2))),
    Room { plot: (v(-826.0, 396.5), v(-789.0, 409.0)), up: 0, inner: v(-797.5, 397.0), outer: v(-797.5, 391.0), half: 0.9 },
];
const POND_SIDE: [Room; 1] = [first((v(-767.0, 351.0), v(-706.0, 398.0)))];
const CAT: [Room; 2] = [
    first((v(-835.0, 396.5), v(-774.0, 446.0))),
    Room { plot: (v(-858.4, 408.4), v(-841.6, 431.6)), up: 0, inner: v(-842.0, 420.0), outer: v(-837.0, 420.0), half: 2.0 },
];
const DOG: [Room; 2] = [
    first((v(-864.6, 510.2), v(-852.0, 522.0))),
    Room { plot: within(SHEEP_FIELD, 0.7), up: 0, inner: v(-868.0, 516.0), outer: v(-864.0, 516.0), half: 1.8 },
];

impl Herd {
    pub const ALL: [Herd; 9] = [Herd::Cows, Herd::Bull, Herd::Sheep, Herd::Goats, Herd::Pigs, Herd::Hens, Herd::Pond, Herd::Cat, Herd::Dog];
    pub fn rooms(self) -> &'static [Room] {
        match self {
            Herd::Cows => &COWS,
            Herd::Bull => &BULL,
            Herd::Sheep => &SHEEP,
            Herd::Goats => &GOATS,
            Herd::Pigs => &PIGS,
            Herd::Hens => &HENS,
            Herd::Pond => &POND_SIDE,
            Herd::Cat => &CAT,
            Herd::Dog => &DOG,
        }
    }
}

/// The nearest place to `p` on the way into a room.
fn on_way(p: Vec2, room: &Room) -> Vec2 {
    let along = room.inner - room.outer;
    let t = ((p - room.outer).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
    let middle = room.outer + along * t;
    middle + (p - middle).clamp_length_max(room.half)
}

/// The nearest place to `p` where the herd may be.
pub fn keep(rooms: &[Room], p: Vec2) -> Vec2 {
    if rooms.iter().any(|r| inside(p, &r.plot)) {
        return p;
    }
    let all = rooms.iter().map(|r| p.clamp(r.plot.0, r.plot.1)).chain(rooms.iter().skip(1).map(|r| on_way(p, r)));
    all.min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p))).unwrap_or(p)
}

/// The room nearest to a place.
pub fn room_at(rooms: &[Room], p: Vec2) -> usize {
    let far = |i: &usize| gap(p, &rooms[*i].plot);
    (0..rooms.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
}

/// Whether `inside` lies in `room` or somewhere beyond it.
fn beyond(rooms: &[Room], room: usize, mut inside: usize) -> bool {
    loop {
        if inside == room {
            return true;
        }
        if inside == 0 {
            return false;
        }
        inside = rooms[inside].up;
    }
}

/// Where to go now to get to a place in a room. `room` is where one is, and changes on the way.
pub fn next(rooms: &[Room], room: &mut usize, p: Vec2, to: (usize, Vec2)) -> Vec2 {
    if *room == to.0 {
        return to.1;
    }
    // Down towards the goal, or up and out.
    let down = (1..rooms.len()).find(|i| rooms[*i].up == *room && beyond(rooms, *i, to.0));
    let (door, after) = match down {
        Some(i) => (&rooms[i], i),
        None => (&rooms[*room], rooms[*room].up),
    };
    let (near, far) = if down.is_some() { (door.outer, door.inner) } else { (door.inner, door.outer) };
    if p.distance(far) < 1.3 {
        *room = after;
        return far;
    }
    // On the way already: straight through.
    let on = p.distance(on_way(p, door)) < 0.01;
    if on || p.distance(near) < 1.3 { far } else { near }
}
