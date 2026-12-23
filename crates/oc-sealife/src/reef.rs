//! The reef: rocks on the shelf, and what has grown on them. It is made once from one seed, and never moves.

use crate::{
    body::{Build, Face},
    geo::{Luck, ahead, flat, lift, yaw_of},
    places::{REEF, SEA, level},
};
use glam::{Quat, Vec2, Vec3};
use oc_city::collide::{Kind, Obb};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const SEED: u64 = 0x0A17_2EEF;
/// Middle from the reef's middle, half sizes and height, turn.
const ROCKS: [([f32; 2], [f32; 3], f32); 12] = [
    ([0.0, 0.0], [5.4, 3.6, 4.0], 0.3),
    ([10.5, 6.5], [4.0, 2.6, 3.0], -0.5),
    ([-10.5, 5.5], [4.4, 2.9, 3.1], 0.9),
    ([4.5, -11.5], [4.8, 2.3, 3.0], 0.1),
    ([-11.0, -8.5], [3.4, 3.2, 3.4], 0.6),
    ([17.0, -5.5], [3.1, 2.0, 3.8], 0.2),
    ([-20.5, 0.5], [2.8, 1.8, 3.0], -0.3),
    ([18.5, 15.0], [3.4, 1.7, 2.4], 0.7),
    ([-4.0, 15.5], [3.9, 2.2, 2.4], -0.2),
    ([-1.0, -23.0], [3.4, 1.9, 2.8], 0.4),
    ([27.5, 3.5], [2.5, 1.4, 2.4], -0.8),
    ([-18.0, 13.5], [2.4, 1.3, 2.2], 0.5),
];
/// Nothing of the reef stands higher than this: boats pass over it.
pub const HIGHEST: f32 = SEA - 2.0;

#[derive(Clone, Copy, Debug)]
pub struct Rock {
    pub at: Vec2,
    pub half: Vec2,
    pub yaw: f32,
    /// The way of the yaw: every fish asks for it all the time.
    way: Vec2,
    pub foot: f32,
    pub top: f32,
}
impl Rock {
    fn side(&self) -> (Vec2, Vec2) {
        (Vec2::new(self.way.y, -self.way.x), self.way)
    }
    /// A place on the rock, from the middle in half sizes.
    pub fn on(&self, x: f32, z: f32) -> Vec2 {
        let (right, forward) = self.side();
        self.at + right * x * self.half.x + forward * z * self.half.y
    }
    pub fn holds(&self, p: Vec2, margin: f32) -> bool {
        let (d, (right, forward)) = (p - self.at, self.side());
        d.dot(right).abs() < self.half.x + margin && d.dot(forward).abs() < self.half.y + margin
    }
    /// A place on its side, by the way from the middle and the share of its height: a rounded box, narrow above.
    fn wall(&self, way: f32, up: f32, lump: f32) -> Vec3 {
        let (s, c) = way.sin_cos();
        let square = 1.0 / s.abs().max(c.abs());
        let out = (0.42 + 0.58 * square) * lump * (1.05 + 0.1 * up - 0.29 * up * up);
        lift(self.on(s * out, c * out), self.foot - 0.2 + (self.top - self.foot + 0.2) * up)
    }
    /// What stops a diver: a little less than what is seen.
    pub fn solid(&self) -> Obb {
        let (low, high) = (self.foot - 1.0, self.top - 0.08);
        let size = Vec3::new(self.half.x * 1.8, high - low, self.half.y * 1.8);
        Obb::new(lift(self.at, (low + high) / 2.0), size, self.yaw, 0.0, Kind::Solid)
    }
}

/// A hole at the foot of a rock, and the way it looks.
#[derive(Clone, Copy, Debug)]
pub struct Hole {
    pub at: Vec3,
    pub yaw: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Reef {
    pub rocks: Vec<Rock>,
    pub faces: Vec<Face>,
    pub holes: Vec<Hole>,
    pub fans: Vec<Vec3>,
    pub anemones: Vec<Vec3>,
    /// Places on top of the rocks where somebody can sit.
    pub seats: Vec<Vec3>,
    /// Open sand between and round them.
    pub sand: Vec<Vec2>,
}

/// The rocks alone, for whoever wants to know what is solid.
pub fn rocks(bed: &dyn Fn(Vec2) -> f32) -> Vec<Rock> {
    let rock = |(at, [x, high, z], yaw): ([f32; 2], [f32; 3], f32)| {
        let at = REEF + Vec2::from(at);
        let foot = bed(at);
        Rock { at, half: Vec2::new(x, z), yaw, way: ahead(yaw), foot, top: (foot + high).min(HIGHEST - 1.35) }
    };
    ROCKS.map(rock).into()
}

impl Reef {
    /// The rock under or beside a place.
    pub fn top(&self, p: Vec2) -> Option<f32> {
        if p.distance_squared(REEF) > 40.0 * 40.0 {
            return None;
        }
        self.rocks.iter().filter(|r| r.holds(p, 0.5)).map(|r| r.top).reduce(f32::max)
    }

    /// Where the eyes have to be to see something in the water from `gap` metres away, or a little more: about as high as it is, in
    /// free water, with no rock between, and on the side of `from` if that can be. For scripts.
    pub fn view(&self, at: Vec3, from: Vec2, gap: f32, bed: &dyn Fn(Vec2) -> f32) -> Option<Vec3> {
        let here = flat(at);
        let ground = |p: Vec2| self.top(p).unwrap_or(f32::MIN).max(bed(p));
        // Whoever lies on the ground is better seen from above.
        let over = if at.y < ground(here) + 0.6 { 0.3 * gap } else { 0.0 };
        let side = yaw_of(from - here);
        let ways = (0..5).flat_map(|more| (0..16).map(move |i| (more as f32, i)));
        ways.map(|(more, i)| {
            let turn = (i as f32 / 2.0).ceil() * if i % 2 == 0 { 1.0 } else { -1.0 };
            here + ahead(side + turn * TAU / 16.0) * (gap + more)
        })
        .find_map(|p| {
            let (low, high) = (bed(p) + 1.0, level(p) - 1.2);
            let eye = lift(p, (at.y + over).max(low).min(high));
            let clear = || (0..5).all(|k| !inside(&self.rocks, eye.lerp(at, k as f32 * 0.15), 0.15));
            (low < high && self.top(p).is_none() && clear()).then_some(eye)
        })
    }

    pub fn new(bed: &dyn Fn(Vec2) -> f32) -> Reef {
        let (mut b, mut luck) = (Build::default(), Luck(SEED));
        let mut reef = Reef { rocks: rocks(bed), ..Reef::default() };
        for r in &reef.rocks {
            boulder(&mut b, r, &mut luck);
        }
        for (n, r) in reef.rocks.iter().enumerate() {
            // The garden on top.
            let count = (r.half.x * r.half.y * 0.9) as usize + 3;
            for i in 0..count {
                let p = r.on(luck.between(-0.82, 0.82), luck.between(-0.82, 0.82));
                let at = lift(p, r.top - 0.06);
                match (i + n) % 9 {
                    0 => reef.seats.push(at + Vec3::Y * 0.06),
                    1 | 5 => brain(&mut b, at, luck.between(0.3, 0.75), &mut luck),
                    2 | 6 => staghorn(&mut b, at, luck.between(0.5, 1.0), &mut luck),
                    3 => table(&mut b, at, luck.between(0.6, 1.15), &mut luck),
                    4 => sponges(&mut b, at, &mut luck),
                    7 => {
                        anemone(&mut b, at, &mut luck);
                        reef.anemones.push(at);
                    }
                    _ => {
                        fan(&mut b, at, luck.between(-PI, PI), luck.between(0.7, 1.2), &mut luck);
                        reef.fans.push(at);
                    }
                }
            }
            // And on its sides, wherever the light still comes.
            for i in 0..(r.half.x + r.half.y) as usize * 3 {
                let at = r.wall(luck.between(-PI, PI), luck.between(0.3, 0.92), 0.97);
                match i % 4 {
                    0 => brain(&mut b, at - Vec3::Y * 0.1, luck.between(0.2, 0.5), &mut luck),
                    1 => sponges(&mut b, at - Vec3::Y * 0.1, &mut luck),
                    2 => staghorn(&mut b, at, luck.between(0.3, 0.6), &mut luck),
                    _ => fan(&mut b, at, luck.between(-PI, PI), luck.between(0.5, 0.9), &mut luck),
                }
            }
            // Fans on the edge, across the way of the water.
            for side in [-1.0, 1.0] {
                let p = r.on(side * 0.97, luck.between(-0.5, 0.5));
                let at = lift(p, r.top - luck.between(0.25, 0.6));
                fan(&mut b, at, r.yaw + FRAC_PI_2 + luck.between(-0.4, 0.4), luck.between(0.8, 1.35), &mut luck);
                reef.fans.push(at);
            }
        }
        // Holes on the long sides of the four greatest.
        for (i, side) in [(0, 1.0), (1, -1.0), (2, 1.0), (4, -1.0), (0, -1.0), (3, 1.0), (8, 1.0)] {
            let r = reef.rocks[i];
            let p = r.on(0.25, side * 1.1);
            let yaw = r.yaw + if side > 0.0 { 0.0 } else { PI };
            let hole = Hole { at: lift(p, bed(p) + 0.42), yaw };
            burrow(&mut b, &hole);
            reef.holes.push(hole);
        }
        // Between the rocks: sand, weed, and small heads of coral.
        for _ in 0..90 {
            let p = REEF + ahead(luck.between(-PI, PI)) * 38.0 * luck.unit().sqrt();
            if reef.rocks.iter().any(|r| r.holds(p, 1.3)) {
                continue;
            }
            let at = lift(p, bed(p) - 0.03);
            match luck.below(8) {
                0 => brain(&mut b, at, luck.between(0.2, 0.55), &mut luck),
                1 => staghorn(&mut b, at, luck.between(0.4, 0.7), &mut luck),
                2 => sponges(&mut b, at, &mut luck),
                3 | 4 => weed(&mut b, at, &mut luck),
                _ => reef.sand.push(p),
            }
        }
        reef.faces = b.faces;
        reef
    }

    /// Least and greatest corner of what is drawn.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let all = self.faces.iter().flat_map(|f| f.at);
        all.fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)))
    }
}

/// Bare rock, and the crusts on it.
const STONE: [u32; 8] = [0x6e6456, 0x5e564c, 0x7a6a5c, 0x66604e, 0x8a5a66, 0x5e6a4e, 0x7c4f62, 0x8c7440];

fn boulder(b: &mut Build, r: &Rock, luck: &mut Luck) {
    const SIDES: usize = 14;
    const LEVELS: usize = 5;
    let lumps: Vec<f32> = (0..SIDES * (LEVELS + 1)).map(|_| luck.between(0.93, 1.07)).collect();
    let ring = |level: usize, i: usize| {
        let i = i % SIDES;
        // Every other storey is turned by half a side.
        let way = (i as f32 + 0.5 * (level % 2) as f32) / SIDES as f32 * TAU;
        r.wall(way, level as f32 / LEVELS as f32, lumps[level * SIDES + i])
    };
    let middle = lift(r.at, (r.foot + r.top) / 2.0);
    for level in 0..LEVELS {
        for i in 0..SIDES {
            // Two sides of three corners, with the seam the way the storeys are turned.
            let (a, c, d, e) = (ring(level, i), ring(level, i + 1), ring(level + 1, i + 1), ring(level + 1, i));
            let (one, two) = if level % 2 == 0 { ([a, c, e, e], [c, d, e, e]) } else { ([a, c, d, d], [a, d, e, e]) };
            // Darker below, coloured crusts above.
            let most = if level < 2 { 4 } else { 8 };
            b.away(one, middle, STONE[luck.below(most)]);
            b.away(two, middle, STONE[luck.below(most)]);
        }
    }
    let cap = lift(r.at, r.top + 0.12);
    for i in 0..SIDES {
        b.away([ring(LEVELS, i), ring(LEVELS, i + 1), cap, cap], middle, STONE[luck.below(8)]);
    }
}

fn brain(b: &mut Build, at: Vec3, r: f32, luck: &mut Luck) {
    let colours = [[0xb89a4a, 0xd0b464], [0x8a9a4c, 0xa6b45c], [0xc07a6a, 0xd8948a]][luck.below(3)];
    let point = |level: usize, i: usize| {
        let way = i as f32 / 7.0 * TAU;
        at + lift(ahead(way) * r * [1.0, 0.92, 0.5][level], r * [0.0, 0.42, 0.78][level])
    };
    for i in 0..7 {
        for level in 0..2 {
            b.away([point(level, i), point(level, i + 1), point(level + 1, i + 1), point(level + 1, i)], at, colours[(i + level) % 2]);
        }
        let cap = at + Vec3::Y * r * 0.84;
        b.away([point(2, i), point(2, i + 1), cap, cap], at, colours[i % 2]);
    }
}

fn staghorn(b: &mut Build, at: Vec3, high: f32, luck: &mut Luck) {
    let (stem, tip) = [(0xc86a3a, 0xf6d8b0), (0x4a72c0, 0xc8dcf8), (0xb85a90, 0xf4c8e0), (0xc8a838, 0xf8f0c0)][luck.below(4)];
    for _ in 0..4 + luck.below(3) {
        let lean = ahead(luck.between(-PI, PI)) * luck.between(0.15, 0.6) * high;
        let knee = at + lift(lean * 0.5, high * 0.5);
        b.bar(at, knee, (0.06, 0.05), stem);
        for turn in [-0.7, 0.6] {
            let out = Vec2::from_angle(turn).rotate(lean) * 1.1;
            b.bar(knee, at + lift(out, high * luck.between(0.75, 1.05)), (0.045, 0.025), if turn > 0.0 { tip } else { stem });
        }
    }
}

fn table(b: &mut Build, at: Vec3, r: f32, luck: &mut Luck) {
    let high = luck.between(0.3, 0.55);
    let (over, rim) = [(0x9a8a4a, 0xd8cc8a), (0x5a8a86, 0xa8d4cc), (0xa07050, 0xe0b48c)][luck.below(3)];
    b.bar(at, at + Vec3::Y * high, (0.13, 0.2), 0x6a5e4a);
    let point = |k: f32, y: f32, i: usize| at + lift(ahead(i as f32 / 8.0 * TAU + k) * r * k, high + y);
    let (up, down) = (at + Vec3::Y * high, at + Vec3::Y * (high + 0.3));
    for i in 0..8 {
        let cap = at + Vec3::Y * (high + 0.02);
        b.away([point(0.82, 0.05, i), point(0.82, 0.05, i + 1), cap, cap], up - Vec3::Y, over);
        b.away([point(0.82, 0.05, i), point(0.82, 0.05, i + 1), point(1.0, 0.1, i + 1), point(1.0, 0.1, i)], up - Vec3::Y, rim);
        b.away([point(1.0, 0.09, i), point(1.0, 0.09, i + 1), at + Vec3::Y * high * 0.8, at + Vec3::Y * high * 0.8], down, 0x5a5040);
    }
}

fn sponges(b: &mut Build, at: Vec3, luck: &mut Luck) {
    let (skin, mouth) = [(0xd8a020, 0x5a3c08), (0x9a4ab0, 0x34123e), (0xd8543a, 0x4e160c)][luck.below(3)];
    for _ in 0..3 + luck.below(3) {
        let foot = at + lift(ahead(luck.between(-PI, PI)) * luck.between(0.05, 0.28), 0.0);
        let top = foot + Vec3::new(luck.between(-0.1, 0.1), luck.between(0.3, 0.85), luck.between(-0.1, 0.1));
        b.bar(foot, top, (0.07, 0.1), skin);
        b.bar(top - Vec3::Y * 0.02, top + Vec3::Y * 0.012, (0.066, 0.06), mouth);
    }
}

/// A flat bush, like lace.
fn fan(b: &mut Build, at: Vec3, yaw: f32, high: f32, luck: &mut Luck) {
    let colour = [0xc0407a, 0xd86a2a, 0x8a4ac0, 0xe0b030][luck.below(4)];
    let side = lift(ahead(yaw + FRAC_PI_2), 0.0);
    b.bar(at, at + Vec3::Y * high * 0.35, (0.03, 0.022), colour);
    // Slats with gaps between them, fanned out.
    for i in 0..7 {
        let way = (i as f32 - 3.0) * 0.36;
        let (s, c) = way.sin_cos();
        let to = |r: f32, turn: f32| at + (side * (s + turn * c) + Vec3::Y * (c - turn * s)) * r * high;
        let reach = 1.0 - 0.04 * (i as f32 - 3.0).powi(2);
        let slat = [to(0.2, -0.05), to(0.2, 0.05), to(reach, 0.13), to(reach, -0.13)];
        b.fin(slat.map(|p| p.to_array()), colour);
    }
    for r in [0.5, 0.78] {
        let to = |way: f32, r: f32| at + (side * way.sin() + Vec3::Y * way.cos()) * r * high;
        for i in 0..3 {
            let (from, end) = (-1.05 + 0.7 * i as f32, -0.35 + 0.7 * i as f32);
            b.fin([to(from, r), to(end, r), to(end, r + 0.05), to(from, r + 0.05)].map(|p| p.to_array()), colour);
        }
    }
}

fn anemone(b: &mut Build, at: Vec3, luck: &mut Luck) {
    let (arm, tip) = [(0xb8c878, 0xf0a0c0), (0xd89a80, 0xf4e6c0), (0x88b8a0, 0xd070d0)][luck.below(3)];
    b.bar(at - Vec3::Y * 0.05, at + Vec3::Y * 0.14, (0.2, 0.26), 0x9a5a50);
    for i in 0..13 {
        let way = i as f32 * 2.4;
        let r = 0.06 + 0.02 * i as f32;
        let (foot, lean) = (at + lift(ahead(way) * r * 0.8, 0.14), ahead(way + luck.between(-0.4, 0.4)));
        let knee = foot + lift(lean * r * 0.6, luck.between(0.16, 0.24));
        b.bar(foot, knee, (0.032, 0.026), arm);
        b.bar(knee, knee + lift(lean * (0.04 + r * 0.3), 0.09), (0.026, 0.03), tip);
    }
}

fn weed(b: &mut Build, at: Vec3, luck: &mut Luck) {
    for i in 0..5 {
        let way = luck.between(-PI, PI);
        let (foot, side) = (at + lift(ahead(way) * 0.08 * i as f32, 0.0), lift(ahead(way + 1.3), 0.0) * 0.045);
        let top = foot + lift(ahead(way) * luck.between(0.05, 0.25), luck.between(0.4, 0.95));
        b.fin(
            [foot - side, foot + side, top + side * 0.3, top - side * 0.3].map(|p| p.to_array()),
            if i % 2 == 0 { 0x4a7a3a } else { 0x5e8c3c },
        );
    }
}

/// Three stones round a dark mouth.
fn burrow(b: &mut Build, h: &Hole) {
    let turn = Quat::from_rotation_y(h.yaw);
    let to = |x: f32, y: f32, z: f32| h.at + turn * Vec3::new(x, y, z);
    b.bar(to(-0.42, -0.6, 0.1), to(-0.36, 0.36, 0.05), (0.2, 0.15), 0x6a6052);
    b.bar(to(0.42, -0.6, 0.1), to(0.36, 0.36, 0.05), (0.18, 0.16), 0x5a5246);
    b.bar(to(-0.5, 0.4, 0.05), to(0.5, 0.44, 0.05), (0.17, 0.2), 0x74685a);
    // Some way out of the rock, but behind the stones.
    b.quad([to(-0.3, -0.45, 0.06), to(0.3, -0.45, 0.06), to(0.3, 0.32, 0.06), to(-0.3, 0.32, 0.06)], 0x0a0c0f);
}

/// How far a place is over the reef's rocks; for those who swim into them.
pub fn inside(rocks: &[Rock], p: Vec3, margin: f32) -> bool {
    rocks.iter().any(|r| p.y < r.top + margin && r.holds(flat(p), margin))
}
