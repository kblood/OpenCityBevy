//! What the places are built of: plain boxes with signs of box letters. Core draws them with the city's material and makes the solid
//! ones solid.

use crate::{
    font, golf,
    hoops::{self, BOARD_Z, RIM},
    places::{ARCADE, CABINETS, COURIER, COURIER_DESK, COURT, KEEPERS, MUGS, PIERS, POOL, STALL, TABLES, TABLES_AT, TOP},
    pool,
    range::{self, STAND},
    tables::{COLUMNS, FOOT, HOLE, ROWS},
    toss,
};
use glam::{Vec2, Vec3};
use std::f32::consts::FRAC_PI_4;

/// The same as the economy's `Block`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub centre: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    /// 0xRRGGBB.
    pub colour: u32,
    /// False only for paint, letters and flags.
    pub solid: bool,
}

const WOOD: u32 = 0x8a6440;
const DARK: u32 = 0x4a3a2c;
const STEEL: u32 = 0x7c8288;
const WHITE: u32 = 0xe8e4d8;
const GREEN: u32 = 0x3f7f45;
const RED: u32 = 0xb8402f;
const NAVY: u32 = 0x25365e;
const AMBER: u32 = 0xe8a93a;

/// Which way a sign looks: to +z, to -x, or to -z.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    South,
    West,
    North,
}
impl Side {
    fn way(self) -> Vec2 {
        match self {
            Side::South => Vec2::Y,
            Side::West => Vec2::NEG_X,
            Side::North => Vec2::NEG_Y,
        }
    }
}

struct Kit {
    out: Vec<Block>,
    /// The ground here.
    y: f32,
}
impl Kit {
    fn new(y: f32) -> Kit {
        Kit { out: Vec::new(), y }
    }
    fn put(&mut self, at: Vec2, foot: f32, size: (f32, f32, f32), colour: u32) {
        self.add(at, foot, size, 0.0, colour, true);
    }
    fn paint(&mut self, at: Vec2, foot: f32, size: (f32, f32, f32), colour: u32) {
        self.add(at, foot, size, 0.0, colour, false);
    }
    fn add(&mut self, at: Vec2, foot: f32, size: (f32, f32, f32), yaw: f32, colour: u32, solid: bool) {
        let size = Vec3::from(size);
        self.out.push(Block { centre: Vec3::new(at.x, self.y + foot + size.y / 2.0, at.y), size, yaw, colour, solid });
    }

    /// A board with a text; `dot` is the size of a letter's dot.
    fn sign(&mut self, text: &str, middle: Vec2, foot: f32, dot: f32, side: Side, board: u32, ink: u32) {
        let (w, h) = (font::width(text) as f32 * dot, 5.0 * dot);
        let edge = dot * 1.6;
        let size = |long: f32, high: f32, thick: f32| match side {
            Side::South | Side::North => (long, high, thick),
            Side::West => (thick, high, long),
        };
        self.put(middle, foot, size(w + 2.0 * edge, h + 2.0 * edge, 0.1), board);
        // The letters stand out by less than a dot, or they would run into each other for whoever reads them from the side.
        let deep = (dot * 0.5).min(0.04);
        let out = 0.05 + deep / 2.0;
        for (column, row, long) in font::runs(text) {
            let along = (column as f32 + long as f32 / 2.0) * dot - w / 2.0;
            // To the right for whoever reads it.
            let at = middle
                + match side {
                    Side::South => Vec2::new(along, out),
                    Side::West => Vec2::new(-out, along),
                    Side::North => Vec2::new(-along, -out),
                };
            self.paint(at, foot + edge + (4 - row) as f32 * dot, size(long as f32 * dot, dot, deep), ink);
        }
    }

    /// A post with a lamp on it.
    fn lamp(&mut self, at: Vec2, high: f32) {
        self.put(at, 0.0, (0.12, high, 0.12), STEEL);
        self.paint(at, high, (0.45, 0.16, 0.45), 0xfff0c0);
    }
}

fn course(y: f32) -> Vec<Block> {
    let mut k = Kit::new(y);
    let felt = [0x3f8f4a, 0x377f58, 0x4a8a3c, 0x3f8f4a, 0x377f58, 0x4a8a3c];
    for (i, h) in golf::HOLES.iter().enumerate() {
        for f in &h.floors {
            k.put(f.middle(), 0.0, (f.size().x, FELT, f.size().y), felt[i]);
        }
        let top = FELT;
        for s in &h.sand {
            k.paint(s.middle(), top, (s.size().x, 0.012, s.size().y), 0xd9c07a);
        }
        for w in &h.water {
            k.paint(w.middle(), top, (w.size().x, 0.012, w.size().y), 0x2f6fa8);
        }
        if let Some((r, _)) = h.lean {
            k.paint(r.middle(), top, (r.size().x, 0.01, r.size().y), 0x6fb35c);
            // Arrows down the slope, to the right.
            for (j, z) in [-2.0f32, 0.0, 2.0].into_iter().enumerate() {
                let tip = r.middle() + Vec2::new(0.6 * (j as f32 - 1.0), z);
                for up in [-1.0f32, 1.0] {
                    k.add(tip + Vec2::new(-0.25, 0.25 * up), top + 0.01, (0.7, 0.01, 0.12), FRAC_PI_4 * up, 0xa8d890, false);
                }
            }
        }
        for (j, w) in h.walls.iter().enumerate() {
            let mill = i == 4 && j >= h.blocks;
            let (high, colour) = if mill { (2.3, WHITE) } else { (top + golf::BOARD.1, if j < h.blocks { WOOD } else { RED }) };
            k.add(w.centre, 0.0, (w.half.x * 2.0, high, w.half.y * 2.0), w.yaw, colour, true);
        }
        if let Some(door) = h.door {
            // The wall over the door, and a cap. The door itself is a sail.
            let deep = h.walls[h.blocks].half.y * 2.0;
            let at = Vec2::new(door.centre.x, h.walls[h.blocks].centre.y);
            k.put(at, 0.9, (1.0, 1.4, deep), WHITE);
            k.put(at, 2.3, (4.3, 0.25, deep + 0.3), DARK);
            k.put(at, 2.55, (2.4, 0.7, deep - 0.3), RED);
        }
        k.paint(h.cup, top, (golf::CUP * 1.7, 0.014, golf::CUP * 1.7), 0x101010);
        k.paint(h.cup, top, (0.03, 1.5, 0.03), WHITE);
        k.paint(h.cup + Vec2::new(0.22, 0.0), top + 1.2, (0.42, 0.28, 0.02), [RED, AMBER, NAVY, RED, AMBER, NAVY][i]);
        k.paint(h.tee, top, (0.5, 0.01, 0.5), 0x2a5a34);
        // Its number beside the tee.
        let post = h.tee + Vec2::new(-h.tee.x + h.floors[0].low.x - 0.5, 0.4);
        k.put(post, 0.0, (0.07, 0.75, 0.07), DARK);
        k.sign(&format!("{}", i + 1), post + Vec2::Y * 0.08, 0.72, 0.07, Side::South, WHITE, DARK);
    }

    for x in [13.0, 27.0, 41.0] {
        k.lamp(golf::COURSE + Vec2::new(x, 18.0), 4.0);
    }

    // The desk: a hut open to the square.
    let desk = KEEPERS[0].at;
    k.put(desk + Vec2::new(0.0, 1.2), 0.0, (3.2, 1.0, 0.5), WOOD);
    k.put(desk + Vec2::new(0.0, -1.3), 0.0, (3.4, 2.5, 0.12), GREEN);
    for side in [-1.0, 1.0] {
        k.put(desk + Vec2::new(1.64 * side, 0.0), 0.0, (0.12, 2.5, 2.6), GREEN);
    }
    k.put(desk + Vec2::new(0.0, 0.1), 2.5, (3.9, 0.12, 3.4), DARK);
    k.sign("MINI GOLF", desk + Vec2::new(0.0, 1.7), 2.62, 0.12, Side::South, GREEN, WHITE);
    k.out
}
/// Where the parcels are: a hut like the greenkeeper's, with some of them behind the counter.
fn courier(y: f32) -> Vec<Block> {
    let mut k = Kit::new(y);
    let desk = KEEPERS[COURIER].at;
    k.put(desk + Vec2::new(0.0, 1.2), 0.0, (3.2, 1.0, 0.5), WOOD);
    k.put(desk + Vec2::new(0.0, -1.3), 0.0, (3.4, 2.5, 0.12), NAVY);
    for side in [-1.0, 1.0] {
        k.put(desk + Vec2::new(1.64 * side, 0.0), 0.0, (0.12, 2.5, 2.6), NAVY);
    }
    k.put(desk + Vec2::new(0.0, 0.1), 2.5, (3.9, 0.12, 3.4), DARK);
    k.sign("PARCELS", desk + Vec2::new(0.0, 1.7), 2.62, 0.12, Side::South, NAVY, WHITE);
    for (x, foot, wide) in [(-1.1, 0.0, 0.7), (-1.05, 0.5, 0.5), (1.1, 0.0, 0.6), (1.15, 0.5, 0.45), (0.45, 0.0, 0.5)] {
        k.put(desk + Vec2::new(x, -0.9), foot, (wide, 0.5, 0.5), 0xb58a4f);
        k.paint(desk + Vec2::new(x, -0.9), foot + 0.004, (0.07, 0.5, 0.506), 0xd8c49a);
    }
    k.out
}
/// The felt lies this high over the pavement.
pub const FELT: f32 = 0.05;

fn arcade(y: f32) -> Vec<Block> {
    let mut k = Kit::new(y);
    let c = ARCADE;
    k.paint(c, 0.0, (8.0, 0.02, 5.0), 0x5a4a6a);
    k.put(c + Vec2::new(0.0, -2.5), 0.0, (8.24, 3.1, 0.12), NAVY);
    for side in [-1.0, 1.0] {
        k.put(c + Vec2::new(4.06 * side, 0.0), 0.0, (0.12, 3.1, 5.0), NAVY);
    }
    k.put(c, 3.1, (8.6, 0.16, 5.6), DARK);
    k.sign("ARCADE", c + Vec2::new(0.0, 2.7), 3.26, 0.17, Side::South, 0x3a2a5a, AMBER);
    k.paint(c + Vec2::new(0.0, 1.2), 3.0, (3.0, 0.08, 0.2), 0xfff0c0);
    for (i, at) in CABINETS.into_iter().enumerate() {
        let side = [0xb8402f, 0x2f6fa8, 0x8a4a9a, 0x3f8f4a][i];
        k.put(at, 0.0, (0.8, 1.0, 0.75), side);
        k.put(at + Vec2::new(0.0, -0.15), 1.0, (0.8, 0.9, 0.45), side);
        k.put(at, 1.72, (0.8, 0.22, 0.72), DARK);
        // The stick and the buttons.
        k.paint(at + Vec2::new(-0.18, 0.3), 1.0, (0.04, 0.1, 0.04), 0x202020);
        k.paint(at + Vec2::new(-0.18, 0.3), 1.1, (0.08, 0.08, 0.08), RED);
        k.paint(at + Vec2::new(0.16, 0.3), 1.0, (0.08, 0.03, 0.08), AMBER);
    }
    k.out
}

/// Three high tables under a light roof, open all round. On the first stands the rack for four in a row.
fn tables(y: f32) -> Vec<Block> {
    let mut k = Kit::new(y);
    let c = TABLES_AT;
    k.paint(c, 0.0, (8.2, 0.02, 3.8), 0x5c5648);
    for (x, z) in [(-3.95, -1.75), (3.95, -1.75), (3.95, 1.75), (-3.95, 1.75)] {
        k.put(c + Vec2::new(x, z), 0.0, (0.14, 2.8, 0.14), DARK);
    }
    k.put(c, 2.8, (8.4, 0.1, 4.0), 0x7a4a34);
    k.paint(c, 2.72, (5.6, 0.06, 0.16), 0xfff0c0);
    k.sign("TABLE GAMES", c + Vec2::new(0.0, 1.9), 2.92, 0.11, Side::South, 0x2c4460, AMBER);
    for (i, t) in TABLES.into_iter().enumerate() {
        k.put(t, 0.0, (0.5, 0.05, 0.5), DARK);
        k.put(t, 0.05, (0.12, TOP - 0.1, 0.12), DARK);
        k.put(t, TOP - 0.05, (1.3, 0.05, 0.8), WOOD);
        if i > 0 {
            k.paint(t, TOP - 0.004, (1.22, 0.005, 0.72), [0, 0x2a6448, 0x6a2c34][i]);
        }
    }
    // The long one for the mugs, with a line before each edge.
    let half = crate::mugs::HALF;
    for z in [-0.85, 0.85] {
        k.put(MUGS + Vec2::Y * z, 0.0, (0.44, TOP - 0.05, 0.1), DARK);
    }
    k.put(MUGS, 0.3, (0.08, 0.1, 1.6), DARK);
    k.put(MUGS, TOP - 0.05, (half.x * 2.0, 0.05, half.y * 2.0), WOOD);
    for z in [-1.0, 1.0] {
        k.paint(MUGS + Vec2::Y * z * (half.y - 0.15), TOP - 0.004, (half.x * 2.0 - 0.06, 0.007, 0.02), 0xe8e4d8);
    }
    let (t, bar, deep) = (TABLES[0], 0.012, 0.05);
    let (wide, high) = (COLUMNS as f32 * HOLE, ROWS as f32 * HOLE);
    for i in 0..=COLUMNS {
        k.paint(t + Vec2::new(i as f32 * HOLE - wide / 2.0, 0.0), TOP, (bar, FOOT + high, deep), 0x2f5fa8);
    }
    for i in 0..ROWS {
        k.paint(t, TOP + FOOT + i as f32 * HOLE - bar / 2.0, (wide, bar, deep), 0x2f5fa8);
    }
    for side in [-1.0, 1.0] {
        k.paint(t + Vec2::new(side * wide / 2.0, 0.0), TOP, (0.05, 0.02, 0.26), 0x2f5fa8);
    }
    k.out
}

/// A roof over the table, walls to the north and the west, and open to the park.
fn table(y: f32) -> Vec<Block> {
    let mut k = Kit::new(y);
    let c = POOL;
    k.paint(c, 0.0, (8.4, 0.02, 6.4), 0x4a3a34);
    k.put(c + Vec2::new(0.0, -3.2), 0.0, (8.52, 3.3, 0.12), 0x5a2f2a);
    k.put(c + Vec2::new(-4.2, 0.0), 0.0, (0.12, 3.3, 6.4), 0x5a2f2a);
    for x in [-4.2, 4.2] {
        k.put(c + Vec2::new(x, 3.1), 0.0, (0.2, 3.3, 0.2), DARK);
    }
    k.put(c, 3.3, (9.0, 0.16, 7.0), DARK);
    k.paint(c, 3.2, (2.6, 0.08, 0.3), 0xfff0c0);
    k.sign("POOL", c + Vec2::new(0.0, 3.4), 3.46, 0.17, Side::South, 0x1f4a38, AMBER);
    // Cues in their rack on the wall, and a bench under it.
    k.paint(c + Vec2::new(2.6, -3.1), 1.0, (1.2, 0.1, 0.08), WOOD);
    k.paint(c + Vec2::new(2.6, -3.1), 1.9, (1.2, 0.1, 0.08), WOOD);
    for i in 0..5 {
        k.paint(c + Vec2::new(2.16 + 0.22 * i as f32, -3.08), 0.75, (0.025, 1.45, 0.025), 0xc89a58);
    }
    k.put(c + Vec2::new(-3.8, -0.4), 0.0, (0.45, 0.45, 2.2), WOOD);
    // Behind the dartboard, and the line to throw from.
    k.paint(c + Vec2::new(-4.12, 2.15), 1.18, (0.04, 1.1, 1.1), 0x2c2420);
    k.paint(c + Vec2::new(-1.72, 2.15), 0.02, (0.06, 0.01, 0.9), 0xe8e4d8);

    // The table: legs, the body, the cloth, and rails with a gap at each pocket.
    let (half, rail) = (pool::HALF, pool::RAIL);
    let all = (half + Vec2::splat(rail)) * 2.0;
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        k.put(c + Vec2::new(x * (half.x - 0.1), z * (half.y - 0.1)), 0.0, (0.16, 0.5, 0.16), DARK);
    }
    k.put(c, 0.5, (all.x, pool::HIGH - 0.52, all.y), WOOD);
    k.paint(c, pool::HIGH - 0.02, (all.x - 0.02, 0.02, all.y - 0.02), 0x1f7a4a);
    let (gap, high) = (0.075, pool::BALL * 1.5);
    let long = half.x - 1.7 * gap;
    for side in [-1.0, 1.0] {
        for end in [-1.0, 1.0] {
            let at = c + Vec2::new(end * (gap + long / 2.0), side * (half.y + rail / 2.0));
            k.paint(at, pool::HIGH, (long - gap * 0.3, high, rail), DARK);
        }
        k.paint(c + Vec2::new(side * (half.x + rail / 2.0), 0.0), pool::HIGH, (rail, high, 2.0 * (half.y - gap)), DARK);
    }
    for p in pool::pockets() {
        k.paint(c + p, pool::HIGH, (0.13, 0.004, 0.13), 0x080808);
    }
    k.out
}

fn court(y: f32) -> Vec<Block> {
    let mut k = Kit::new(y);
    let c = COURT;
    k.paint(c, 0.0, (15.0, 0.02, 14.0), 0xa85a3a);
    let line = |k: &mut Kit, at: Vec2, w: f32, d: f32| k.paint(at, 0.02, (w, 0.012, d), WHITE);
    for side in [-1.0, 1.0] {
        line(&mut k, c + Vec2::new(7.4 * side, 0.0), 0.08, 14.0);
        line(&mut k, c + Vec2::new(0.0, 6.95 * side), 15.0, 0.08);
        line(&mut k, Vec2::new(c.x + 1.8 * side, 39.8), 0.08, 5.6);
    }
    line(&mut k, Vec2::new(c.x, 42.6), 3.6, 0.08);
    // The arc for three points, as a row of short dashes.
    for i in 0..23 {
        let a = (i as f32 - 11.0) * 0.128;
        let at = Vec2::new(RIM.x + a.sin() * hoops::ARC, RIM.z + a.cos() * hoops::ARC);
        k.add(at, 0.02, (0.55, 0.012, 0.08), a, WHITE, false);
    }
    for spot in hoops::SPOTS {
        k.paint(spot, 0.032, (0.5, 0.012, 0.5), AMBER);
    }
    // Pole, arm, board and rim.
    k.put(Vec2::new(RIM.x, BOARD_Z - 1.1), 0.0, (0.2, 3.5, 0.2), STEEL);
    k.put(Vec2::new(RIM.x, BOARD_Z - 0.55), 3.2, (0.12, 0.12, 1.0), STEEL);
    let (half, low, high) = hoops::BOARD;
    k.put(Vec2::new(RIM.x, BOARD_Z - 0.03), low, (half * 2.0, high - low, 0.05), WHITE);
    for (dx, foot, w, h) in [(-0.29, 3.15, 0.05, 0.45), (0.29, 3.15, 0.05, 0.45), (0.0, 3.15, 0.6, 0.05), (0.0, 3.57, 0.6, 0.05)] {
        k.paint(Vec2::new(RIM.x + dx, BOARD_Z + 0.005), foot, (w, h, 0.02), RED);
    }
    k.paint(Vec2::new(RIM.x, BOARD_Z + 0.08), RIM.y - 0.03, (0.1, 0.05, 0.16), RED);
    for i in 0..10 {
        let a = i as f32 * std::f32::consts::TAU / 10.0;
        let at = Vec2::new(RIM.x + a.sin() * hoops::RIM_RADIUS, RIM.z + a.cos() * hoops::RIM_RADIUS);
        k.add(at, RIM.y - 0.02, (0.16, 0.035, 0.035), a, 0xe0602a, false);
        k.add(at * 0.9 + Vec2::new(RIM.x, RIM.z) * 0.1, RIM.y - 0.4, (0.02, 0.38, 0.02), a, WHITE, false);
    }
    // Low walls behind the board keep the ball in.
    k.put(Vec2::new(c.x, 36.2), 0.0, (15.0, 0.9, 0.15), NAVY);
    k.sign("10 SHOTS", Vec2::new(c.x, 36.35), 0.1, 0.11, Side::South, NAVY, AMBER);
    for side in [-1.0, 1.0] {
        k.lamp(Vec2::new(c.x + 8.2 * side, c.y), 5.0);
    }
    k.out
}

/// Five open crates, each with a stick for its lamp, and the line to throw from.
fn crates(y: f32) -> Vec<Block> {
    let mut k = Kit::new(y);
    let s = toss::STAND;
    k.paint(s + Vec2::new(0.0, -4.6), 0.0, (8.6, 0.02, 11.4), 0x54603f);
    k.paint(s + Vec2::new(0.0, -0.45), 0.02, (2.2, 0.012, 0.08), WHITE);
    k.paint(s, 0.02, (0.5, 0.012, 0.5), AMBER);
    for (i, c) in toss::crates().into_iter().enumerate() {
        let (at, half, colour) = (Vec2::new(c.x, c.z), toss::HALF, [RED, NAVY, AMBER, GREEN, WHITE][i]);
        for side in [-1.0, 1.0] {
            k.put(at + Vec2::new(side * (half + 0.03), 0.0), 0.0, (0.06, c.y, 2.0 * half + 0.12), colour);
            k.put(at + Vec2::new(0.0, side * (half + 0.03)), 0.0, (2.0 * half, c.y, 0.06), colour);
        }
        k.paint(at, c.y - 0.3, (2.0 * half, 0.02, 2.0 * half), 0x1c1a18);
        k.paint(at + Vec2::new(0.0, -half - 0.1), 0.0, (0.05, c.y + toss::LAMP, 0.05), DARK);
    }
    let sign = s + Vec2::new(-3.6, -0.6);
    k.put(sign, 0.0, (0.1, 1.2, 0.1), DARK);
    k.sign("CRATES", sign + Vec2::Y * 0.1, 1.1, 0.07, Side::South, GREEN, WHITE);
    k.lamp(s + Vec2::new(-4.6, -3.0), 4.0);
    k.out
}

fn shooting(y: f32) -> Vec<Block> {
    let mut k = Kit::new(y);
    let s = Vec2::new(STAND.x, STAND.z);
    // The shed: open to both sides, a counter in front of the shooter.
    k.put(s + Vec2::new(0.0, -0.75), 0.0, (9.0, 0.95, 0.4), WOOD);
    for (x, z) in [(-4.6, -1.0), (4.6, -1.0), (-4.6, 3.2), (4.6, 3.2)] {
        k.put(s + Vec2::new(x, z), 0.0, (0.16, 3.0, 0.16), DARK);
    }
    k.put(s + Vec2::new(0.0, 1.1), 3.0, (9.8, 0.14, 5.0), GREEN);
    k.paint(s + Vec2::new(0.0, 1.0), 2.9, (2.4, 0.08, 0.2), 0xfff0c0);
    k.sign("AIR GUN RANGE", s + Vec2::new(0.0, 3.65), 3.2, 0.13, Side::South, DARK, AMBER);
    k.sign("LIGHTS", s + Vec2::new(-3.0, -0.52), 0.42, 0.045, Side::South, DARK, AMBER);
    // Earth behind the boards, walls at the sides, and a rail under the boards.
    k.put(Vec2::new(s.x, range::BACK - 1.0), 0.0, (24.0, 4.5, 2.0), 0x6e5a3e);
    k.put(Vec2::new(s.x, range::BACK + 0.6), 0.0, (24.0, 1.2, 1.2), 0x7a6646);
    for side in [-1.0, 1.0] {
        k.put(Vec2::new(s.x + 11.9 * side, 200.5), 0.0, (0.2, 2.4, 24.0), WOOD);
        k.lamp(Vec2::new(s.x + 9.5 * side, s.y - 16.0), 4.5);
    }
    for z in [13.5, 15.0, 18.0] {
        k.put(Vec2::new(s.x, s.y - z), 0.0, (15.0, 0.3, 0.12), DARK);
    }
    k.out
}

fn pier(i: usize) -> Vec<Block> {
    let p = &PIERS[i];
    let mut k = Kit::new(p.at.y);
    k.put(p.sign, 0.0, (0.1, 1.5, 0.1), WOOD);
    let way = p.side.way();
    k.sign("FISHING", p.sign + way * 0.1, 1.3, 0.035, p.side, NAVY, WHITE);
    // Rods to lend lean on it, over a bucket.
    k.add(p.sign - way * 0.12 + way.perp() * 0.12, 0.0, (0.03, 2.1, 0.03), 0.4, DARK, false);
    k.add(p.sign - way * 0.12 - way.perp() * 0.12, 0.0, (0.03, 1.9, 0.03), 0.9, WOOD, false);
    k.put(p.sign - way * 0.28, 0.0, (0.26, 0.28, 0.26), 0x3f78a8);
    k.out
}

fn stall(y: f32) -> Vec<Block> {
    let mut k = Kit::new(y);
    // A counter towards the promenade, with ice and fish on it.
    let c = Vec2::new(STALL.x + 1.4, STALL.y);
    k.put(c, 0.0, (0.7, 0.9, 3.0), WHITE);
    k.paint(c, 0.9, (0.6, 0.05, 2.8), 0xcfe6ee);
    for i in 0..7 {
        let at = c + Vec2::new(if i % 2 == 0 { -0.1 } else { 0.1 }, -1.2 + 0.4 * i as f32);
        k.add(at, 0.95, (0.4, 0.06, 0.12), 0.3 + 0.2 * (i % 3) as f32, [0x8fa3b0, 0x6f8894, 0xb08f7a][i % 3], false);
    }
    for z in [-1.6, 1.6] {
        k.put(c + Vec2::new(-0.3, z), 0.0, (0.08, 2.4, 0.08), WOOD);
        k.put(c + Vec2::new(1.9, z), 0.0, (0.08, 2.4, 0.08), WOOD);
    }
    for i in 0..6 {
        k.put(c + Vec2::new(0.8, -1.5 + 0.6 * i as f32), 2.4, (2.7, 0.08, 0.6), if i % 2 == 0 { NAVY } else { WHITE });
    }
    k.sign("FISH", c + Vec2::new(-0.45, 0.0), 2.48, 0.12, Side::West, NAVY, WHITE);
    k.out
}

/// Everything, by a key for each place. `ground` is the pavement's height at a place.
pub fn all(ground: impl Fn(Vec2) -> f32) -> Vec<(String, Vec<Block>)> {
    let mut out = vec![
        ("leisure/golf".to_owned(), course(ground(golf::COURSE))),
        ("leisure/arcade".to_owned(), arcade(ground(ARCADE))),
        ("leisure/pool".to_owned(), table(ground(POOL))),
        ("leisure/tables".to_owned(), tables(ground(TABLES_AT))),
        ("leisure/courier".to_owned(), courier(ground(COURIER_DESK))),
        ("leisure/court".to_owned(), court(ground(COURT))),
        ("leisure/toss".to_owned(), crates(ground(toss::STAND))),
        ("leisure/range".to_owned(), shooting(ground(Vec2::new(STAND.x, STAND.z)))),
        ("leisure/stall".to_owned(), stall(ground(STALL))),
    ];
    out.extend((0..PIERS.len()).map(|i| (format!("leisure/pier-{i}"), pier(i))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::{GOLF_DESK, PLAYS, RANGE_DESK};
    use glam::Vec3Swizzles;
    use oc_city::collide::{Kind, Obb, World};

    fn world() -> World {
        let blocks = all(|_| 0.0).into_iter().flat_map(|b| b.1).filter(|b| b.solid);
        World::from_boxes(blocks.map(|b| Obb::new(b.centre, b.size, b.yaw, 0.0, Kind::Solid)).collect())
    }

    #[test]
    fn everybody_has_room_and_the_range_a_free_view() {
        let world = world();
        let mut feet: Vec<Vec3> =
            [GOLF_DESK, RANGE_DESK, STALL, toss::STAND, Vec2::new(STAND.x, STAND.z)].map(|p| p.extend(0.0).xzy()).to_vec();
        feet.extend(KEEPERS.iter().map(|k| k.at.extend(0.0).xzy()));
        feet.extend(CABINETS.map(|c| (c + Vec2::Y * PLAYS).extend(0.0).xzy()));
        feet.extend(hoops::SPOTS.map(|c| c.extend(0.0).xzy()));
        feet.extend(golf::HOLES.iter().map(|h| h.tee.extend(FELT).xzy()));
        feet.extend(PIERS.iter().map(|p| p.at));
        for f in feet {
            let p = Vec2::new(f.x, f.z);
            let (free, _) = world.slide(p, 0.34, f.y + 0.35, f.y + 1.76);
            assert!(free.distance(p) < 0.01, "{f} is pushed to {free}");
        }
        assert!(FELT + golf::BOARD.1 < 0.3);
        let all = all(|_| 0.16);
        let count: usize = all.iter().map(|b| b.1.len()).sum();
        assert!(count < 1200, "{count} boxes");
        assert!(all.iter().flat_map(|b| &b.1).all(|b| b.size.min_element() > 0.0 && b.centre.is_finite()));
        let eye = Vec3::new(STAND.x + 0.42, 1.62, STAND.z + 0.5);
        for b in range::resting() {
            let way = b.at - eye;
            assert!(world.sweep(eye, way.normalize(), way.length(), 0.02) > way.length() - 0.05, "{b:?}");
        }
    }
}
