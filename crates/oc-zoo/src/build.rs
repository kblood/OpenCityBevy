//! What stands on the ground: paths, rails, water, houses, trees and signs, as boxes and faces. None of it moves; the gates that do
//! are [`Gate`]s.

use crate::{
    Luck, ahead,
    kind::Kind,
    layout::*,
    left, lift,
    shape::{Brick, GLOW, LAMP, Look, Shape, mix, shade},
    yaw_of,
};
use glam::{Vec2, Vec3};
use oc_city::collide::Obb;
use std::{
    f32::consts::{FRAC_PI_2, PI},
    sync::LazyLock,
};

const GRASS: u32 = 0x748f55;
const SAND: u32 = 0xc9b385;
const EARTH: u32 = 0x967b5b;
const STONE: u32 = 0xb9b6ac;
const PATH: u32 = 0xbcab8c;
const WATER: u32 = 0x4a8a96;
const DEEP: u32 = 0x3a7482;
const ROCK: u32 = 0x9a9488;
const WOOD: u32 = 0x8a6a48;
const POST: u32 = 0x6b5238;
const HEDGE: u32 = 0x4f7a3c;
const STEEL: u32 = 0x4a5054;
const WHITE: u32 = 0xefe9dc;
const GREEN: u32 = 0x3f6b4a;
const RED: u32 = 0xb5452f;
const BULB: u32 = 0xffd9a0;

/// How high the rail in front of a pen is, those round the rest of it, and the hedge round the zoo: all can be climbed.
pub const RAIL: f32 = 1.05;
const SIDES: f32 = 1.5;
pub const HEDGE_HIGH: f32 = 1.85;

/// Everything as shapes that are drawn and hidden one by one.
pub static PIECES: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    let mut all = vec![ground(), hedge(), entrance(), cafe(), yard(), snake_house(), furniture()];
    all.extend(PENS.iter().enumerate().filter(|p| p.0 != SNAKES).map(|(i, p)| pen(i, p)));
    all.extend(greenery());
    all
});

pub fn solids() -> impl Iterator<Item = Obb> {
    PIECES.iter().flat_map(|p| &p.bricks).filter(|b| b.solid).map(Brick::obb)
}

/// The pens' rails and gates and the snakes' glass: one takes pictures over them or through them.
static CLEAR: LazyLock<Vec<Obb>> = LazyLock::new(|| {
    let still = PIECES.iter().flat_map(|p| &p.bricks).filter(|b| b.solid && b.clear).map(Brick::obb);
    still.chain((0..PENS.len()).map(|i| Gate::Pen(i).solid())).collect()
});
pub fn is_clear(b: &Obb) -> bool {
    CLEAR.iter().any(|c| c.centre == b.centre && c.half == b.half)
}

/// What opens and shuts: the wide gate, the turnstile's bar, its grille at night, and a gate for each pen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gate {
    Wide,
    Bar,
    Grille,
    Pen(usize),
}
impl Gate {
    pub fn key(self) -> usize {
        match self {
            Gate::Wide => 0,
            Gate::Bar => 1,
            Gate::Grille => 2,
            Gate::Pen(i) => 3 + i,
        }
    }
    /// Shut: the middle of its foot, its size and its turn.
    pub fn stands(self) -> (Vec3, Vec3, f32) {
        match self {
            Gate::Wide => (lift(GATE, 0.0), Vec3::new(WIDE[2] - WIDE[0], 1.8, 0.14), 0.0),
            Gate::Bar => (lift(STILE, 0.0), Vec3::new(STILE_HALF * 2.0, 1.05, 0.16), 0.0),
            Gate::Grille => (lift(STILE + v(0.0, 0.3), 0.0), Vec3::new(STILE_HALF * 2.0, 1.8, 0.1), 0.0),
            Gate::Pen(i) => {
                let p = &PENS[i];
                (lift(p.at(p.gate, 0.1), 0.0), Vec3::new(GATE_HALF * 2.0, 1.2, 0.14), p.yaw())
            }
        }
    }
    pub fn solid(self) -> Obb {
        let (foot, size, yaw) = self.stands();
        Brick::on(foot, size.to_array(), 0).turned(yaw).obb()
    }
}

impl Shape {
    /// A box by a place on the ground, its height above it, its size and its turn.
    fn on(&mut self, p: Vec2, y: f32, size: [f32; 3], colour: u32, look: Look, yaw: f32) -> &mut Brick {
        self.put(Brick::on(lift(p, y), size, colour).look(look).turned(yaw));
        self.bricks.last_mut().expect("just put")
    }
    /// The same, only to be looked at.
    fn see(&mut self, p: Vec2, y: f32, size: [f32; 3], colour: u32, look: Look, yaw: f32) {
        self.on(p, y, size, colour, look, yaw).solid = false;
    }
    /// A rail of so many boards between two places.
    fn rail(&mut self, a: Vec2, b: Vec2, high: f32, boards: usize) {
        let (long, yaw, middle) = (a.distance(b), yaw_of(b - a), (a + b) / 2.0);
        if long < 0.2 {
            return;
        }
        self.put(Brick::on(lift(middle, 0.0), [0.12, high, long], WOOD).turned(yaw).unseen().clear());
        for i in 0..boards {
            let y = high - 0.1 - i as f32 * (high - 0.2) / boards as f32;
            self.see(
                middle,
                y - 0.06,
                [if i == 0 { 0.14 } else { 0.05 }, 0.12, long],
                shade(WOOD, 1.0 + 0.1 * (i % 2) as f32),
                Look::Wood,
                yaw,
            );
        }
        let n = (long / 3.6).ceil() as i32;
        for i in 0..=n {
            self.see(a.lerp(b, i as f32 / n as f32), 0.0, [0.14, high, 0.14], POST, Look::Plain, 0.0);
        }
    }
    fn rock(&mut self, p: Vec2, r: f32, high: f32, colour: u32, solid: bool) {
        let foot = lift(p, -0.05);
        self.cone(foot, [r, r * 0.8], high * 0.55, 7, (shade(colour, 0.9), Look::Concrete), false);
        self.cone(foot + Vec3::Y * high * 0.55, [r * 0.8, r * 0.38], high * 0.45, 7, (colour, Look::Concrete), true);
        if solid {
            self.put(Brick::on(foot, [r * 1.5, high, r * 1.5], colour).unseen());
        }
    }
    /// Lines like writing, over a board.
    fn board(&mut self, at: Vec2, yaw: f32, [wide, high]: [f32; 2], foot: f32, colour: u32) {
        let right = left(ahead(yaw)) * wide * 0.42;
        for s in [-1.0, 1.0] {
            self.see(at + right * s, 0.0, [0.1, foot + high, 0.1], POST, Look::Wood, yaw);
        }
        self.on(at, foot, [wide, high, 0.1], colour, Look::Wood, yaw);
        for (i, w) in [0.72, 0.5, 0.8].into_iter().enumerate() {
            self.see(at + ahead(yaw) * 0.06, foot + high * (0.72 - 0.26 * i as f32), [wide * w, high * 0.1, 0.02], WHITE, Look::Plain, yaw);
        }
    }
    fn lamp(&mut self, p: Vec2) {
        self.on(p, 0.0, [0.16, LAMP_HIGH, 0.16], STEEL, Look::Plain, 0.0);
        self.see(p, LAMP_HIGH, [0.42, 0.3, 0.42], BULB, Look::Plain, 0.0);
        self.bricks.last_mut().expect("just put").code = LAMP;
        self.see(p, LAMP_HIGH + 0.3, [0.56, 0.08, 0.56], STEEL, Look::Plain, 0.0);
    }
    fn bench(&mut self, p: Vec2, yaw: f32) {
        self.on(p, 0.36, [1.8, 0.08, 0.5], WOOD, Look::Wood, yaw).solid = false;
        self.see(p - ahead(yaw) * 0.24, 0.5, [1.8, 0.4, 0.07], WOOD, Look::Wood, yaw);
        for s in [-0.75, 0.75] {
            self.see(p + left(ahead(yaw)) * s, 0.0, [0.08, 0.38, 0.44], STEEL, Look::Plain, yaw);
        }
        self.put(Brick::on(lift(p, 0.0), [1.8, 0.85, 0.55], WOOD).turned(yaw).unseen());
    }
    fn tree(&mut self, p: Vec2, style: Tree, size: f32) {
        let foot = lift(p, 0.0);
        let crown = |s: &mut Shape, y: f32, r: [f32; 2], h: f32, colour: u32| {
            s.cone(foot + Vec3::Y * y * size, r.map(|r| r * size), h * size, 7, (colour, Look::Leaf), true);
        };
        let (thick, high, bark) = match style {
            Tree::Acacia => (0.34, 4.3, 0x7a6248),
            Tree::Broad => (0.4, 2.4, 0x6b5238),
            Tree::Pine => (0.34, 1.4, 0x5d4632),
            Tree::Gum => (0.3, 4.0, 0xc9bfae),
            Tree::Bamboo => (0.12, 4.6, 0x9aa24e),
            Tree::Bare => (0.32, 3.2, 0x9a8a74),
        };
        self.put(Brick::on(foot, [thick * size, high * size, thick * size], bark).look(Look::Wood));
        match style {
            Tree::Acacia => {
                // Flat as a table, on two forks.
                for s in [-1.0, 1.0] {
                    let fork = Brick::on(foot + Vec3::new(s * 0.7, 3.4, 0.0) * size, [0.2 * size, 1.7 * size, 0.2 * size], bark);
                    self.put(fork.turned(s * FRAC_PI_2).tilted(0.85).airy());
                }
                crown(self, 4.2, [1.4, 2.9], 0.45, 0x5f7f38);
                crown(self, 4.65, [2.9, 1.7], 0.5, 0x7c9a45);
            }
            Tree::Broad => {
                crown(self, 2.0, [1.1, 2.1], 1.1, 0x4a6f35);
                crown(self, 3.1, [2.1, 1.9], 1.3, 0x5b8440);
                crown(self, 4.4, [1.9, 0.7], 1.1, 0x6c9549);
            }
            Tree::Pine => {
                crown(self, 1.2, [1.7, 0.5], 2.0, 0x3b5f3a);
                crown(self, 2.6, [1.35, 0.35], 1.9, 0x446c41);
                crown(self, 4.0, [0.95, 0.0], 1.9, 0x4f7a48);
            }
            Tree::Gum => {
                crown(self, 3.6, [0.6, 1.3], 0.7, 0x7d9468);
                crown(self, 4.3, [1.3, 0.5], 0.9, 0x8fa578);
            }
            Tree::Bamboo => {
                for (x, z, h) in [(0.5, 0.2, 4.0), (-0.4, 0.4, 4.9), (0.1, -0.5, 4.4), (-0.5, -0.3, 3.7), (0.6, -0.4, 4.7)] {
                    let q = p + v(x, z) * size;
                    self.see(q, 0.0, [0.1, h * size, 0.1], 0xa8b058, Look::Plain, x);
                    self.cone(lift(q, h * 0.55 * size), [0.5 * size, 0.0], h * 0.5 * size, 5, (0x7f9f42, Look::Leaf), false);
                }
            }
            Tree::Bare => {
                for (yaw, y) in [(0.4, 2.2), (2.6, 2.7), (4.4, 2.4)] {
                    let way = ahead(yaw);
                    let twig = Brick::on(foot + Vec3::new(way.x * 0.55, y, way.y * 0.55) * size, [0.13, 1.5 * size, 0.13], bark);
                    self.put(twig.turned(yaw).tilted(0.8).airy());
                }
            }
        }
    }
    /// Letters of five rows, seen along `yaw`.
    fn letters(&mut self, text: &str, middle: Vec3, yaw: f32, dot: f32, colour: u32) {
        let right = left(ahead(yaw));
        let wide = text.len() as f32 * 4.0 - 1.0;
        for (n, c) in text.chars().enumerate() {
            for (row, bits) in glyph(c).into_iter().enumerate() {
                for col in (0..3).filter(|col| bits >> (2 - col) & 1 == 1) {
                    let x = (n as f32 * 4.0 + col as f32 + 0.5 - wide / 2.0) * dot;
                    let at = middle + lift(right * x, (2.0 - row as f32) * dot);
                    self.put(Brick::on(at, [dot, dot, 0.12], colour).turned(yaw).code(GLOW).airy());
                }
            }
        }
    }
}

fn glyph(c: char) -> [u8; 5] {
    match c {
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b110, 0b101, 0b101, 0b101, 0b101],
        'O' => [0b111, 0b101, 0b101, 0b101, 0b111],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        _ => [0; 5],
    }
}

/// How high the bulbs of the lamps hang.
pub const LAMP_HIGH: f32 = 3.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tree {
    Acacia,
    Broad,
    Pine,
    Gum,
    Bamboo,
    Bare,
}

/// Paths, plaza and road, over grass that hides the wild one.
fn ground() -> Shape {
    let mut s = Shape::default();
    let [x0, z0, x1, z1] = GROUNDS;
    // In squares, so that the light changes over them.
    for i in 0..6 {
        for j in 0..5 {
            let (w, d) = ((x1 - x0) / 6.0, (z1 + 4.0 - z0) / 5.0);
            let (x, z) = (x0 + w * i as f32, z0 + d * j as f32);
            s.floor([x, z, x + w, z + d], -0.03, shade(GRASS, 0.97 + 0.06 * ((i + j) % 2) as f32), Look::Grass);
        }
    }
    s.floor([ROAD_X - 14.0, -706.0, ROAD_X + 14.0, -608.0], -0.04, GRASS, Look::Grass);
    s.floor(ROAD, 0.01, 0x4c4f52, Look::Asphalt);
    for i in 0..12 {
        let z = -616.0 - 8.0 * i as f32;
        s.floor([ROAD_X - 0.08, z - 3.0, ROAD_X + 0.08, z], 0.035, 0xd9b04a, Look::Plain);
    }
    s.floor([STILE.x - 2.2, -711.0, STILE.x + 2.2, -703.0], 0.015, PATH, Look::Paving);
    s.floor(PLAZA, 0.0, PATH, Look::Paving);
    s.floor([-352.0, -745.0, -330.0, -719.0], 0.0, shade(PATH, 0.95), Look::Paving);
    s.floor([-396.0, -896.0, -375.0, -866.0], 0.0, EARTH, Look::Earth);
    for (i, w) in WAYS.iter().enumerate().filter(|w| w.1.2 == Way::Path) {
        let (a, b) = (NODES[w.0], NODES[w.1]);
        let (low, high) = (a.min(b) - PATH_HALF, a.max(b) + PATH_HALF);
        // Crossing paths lie one over the other.
        s.floor([low.x, low.y, high.x, high.y], 0.004 + 0.0008 * i as f32, PATH, Look::Paving);
    }
    s.floor([-165.0, -862.0, -160.0, -856.0], 0.0, PATH, Look::Paving);
    s
}

fn hedge() -> Shape {
    let mut s = Shape::default();
    let [x0, z0, x1, z1] = GROUNDS;
    let mut row = |a: Vec2, b: Vec2| {
        let (long, yaw) = (a.distance(b), yaw_of(b - a));
        let n = (long / 12.0).ceil().max(1.0);
        for i in 0..n as i32 {
            let m = a.lerp(b, (i as f32 + 0.5) / n);
            s.on(m, 0.0, [0.7, HEDGE_HIGH, long / n], shade(HEDGE, 0.95 + 0.1 * (i % 2) as f32), Look::Leaf, yaw);
        }
    };
    row(v(x0, z1), v(x0, z0));
    row(v(x0, z0), v(x1, z0));
    row(v(x1, z0), v(x1, z1));
    row(v(x0, z1), v(WIDE[0] - 1.2, z1));
    row(v(OFFICE[2], z1), v(x1, z1));
    s
}

fn entrance() -> Shape {
    let mut s = Shape::default();
    // Pillars on both sides of the wide gate and of the turnstile.
    let z = GATE.y;
    for (x, w, high) in [(WIDE[0] - 0.6, 1.2, 5.2), (WIDE[2] + 0.6, 1.2, 5.2)] {
        s.on(v(x, z), 0.0, [w, high, 1.4], 0xd8c39a, Look::Stucco, 0.0);
        s.see(v(x, z), high, [w + 0.3, 0.25, 1.7], RED, Look::Tiles, 0.0);
    }
    let (from, to) = (WIDE[2] + 1.2, STILE.x - STILE_HALF);
    s.on(v((from + to) / 2.0, z), 0.0, [to - from, 2.6, 0.5], 0xd8c39a, Look::Stucco, 0.0);
    let (from, to) = (STILE.x + STILE_HALF, OFFICE[0]);
    s.on(v((from + to) / 2.0, z), 0.0, [to - from, 2.6, 0.5], 0xd8c39a, Look::Stucco, 0.0);
    // The arch with the name, seen from the city and from inside.
    let beam = lift(GATE, 5.45);
    s.put(Brick::on(beam, [11.4, 1.9, 0.5], GREEN).look(Look::Wood).airy());
    for yaw in [0.0, PI] {
        s.letters("TAMARIND ZOO", beam + lift(ahead(yaw) * 0.3, 0.8), yaw, 0.21, 0xffe2a8);
    }
    // An elephant in boards on the arch.
    let e = beam + Vec3::Y * 1.9;
    for (x, y, w, h) in [
        (0.0, 0.7, 2.0, 1.0),
        (-1.2, 0.95, 0.9, 0.95),
        (-1.75, 0.35, 0.28, 0.9),
        (-0.7, 0.0, 0.4, 0.8),
        (0.75, 0.0, 0.4, 0.8),
        (1.1, 0.9, 0.12, 0.5),
    ] {
        s.put(Brick::on(e + Vec3::new(x, y, 0.0), [w, h, 0.18], 0x9aa0a4).airy());
    }
    // The ticket office.
    let [x0, z0, x1, z1] = OFFICE;
    let c = v((x0 + x1) / 2.0, (z0 + z1) / 2.0);
    s.on(c, 0.0, [x1 - x0, 3.0, z1 - z0], 0xe2d2ac, Look::Stucco, 0.0);
    s.see(c, 3.0, [x1 - x0 + 1.0, 0.2, z1 - z0 + 1.0], RED, Look::Tiles, 0.0);
    s.see(v(c.x, z1 + 0.02), 1.05, [2.6, 1.2, 0.1], 0x35454c, Look::Plain, 0.0);
    s.see(v(c.x, z1 + 0.25), 0.95, [3.0, 0.1, 0.6], WOOD, Look::Wood, 0.0);
    s.bricks.push(Brick::on(Vec3::new(c.x, 2.35, z1 + 0.05), [2.2, 0.4, 0.12], 0xffe2a8).code(GLOW).airy());
    // At the street: a board with an arrow, high enough to be seen from a car.
    let at = v(-309.5, -612.5);
    for x in [-1.6, 1.6] {
        s.on(at + v(x, 0.0), 0.0, [0.16, 3.0, 0.16], POST, Look::Wood, 0.0);
    }
    s.see(at, 2.6, [4.4, 1.5, 0.14], GREEN, Look::Wood, 0.0);
    s.letters("ZOO", Vec3::new(at.x, 3.25, at.y + 0.1), 0.0, 0.2, 0xffe2a8);
    for g in SIGNS.iter() {
        s.board(g.at, g.yaw, [1.9, 0.95], 0.95, GREEN);
    }
    s
}

fn cafe() -> Shape {
    let mut s = Shape::default();
    let [x0, z0, x1, z1] = CAFE;
    let c = v((x0 + x1) / 2.0, (z0 + z1) / 2.0);
    s.on(c, 0.0, [x1 - x0, 3.2, z1 - z0], 0xdcc8a2, Look::Stucco, 0.0);
    s.see(c, 3.2, [x1 - x0 + 1.2, 0.22, z1 - z0 + 1.2], RED, Look::Tiles, 0.0);
    // The counter under its awning looks east.
    s.see(v(x1 + 0.03, c.y), 1.0, [0.1, 1.3, 7.0], 0x3a3f3c, Look::Plain, 0.0);
    s.on(v(x1 + 0.4, c.y), 0.0, [0.7, 1.02, 7.4], WOOD, Look::Wood, 0.0);
    for i in 0..8 {
        let z = c.y - 3.5 + i as f32;
        let stripe = if i % 2 == 0 { RED } else { WHITE };
        s.put(Brick::on(Vec3::new(x1 + 0.9, 2.5, z), [1.0, 0.06, 1.8], stripe).turned(FRAC_PI_2).tilted(0.3).airy());
    }
    s.put(Brick::on(Vec3::new(x1 + 0.1, 2.9, c.y), [0.12, 0.3, 5.0], BULB).code(GLOW).airy());
    for (i, t) in TABLES.iter().enumerate() {
        s.on(*t, 0.0, [0.12, 2.5, 0.12], STEEL, Look::Plain, 0.0);
        s.on(*t, 0.68, [1.1, 0.06, 1.1], WHITE, Look::Plain, 0.0);
        s.cone(lift(*t, 2.2), [1.5, 0.0], 0.6, 8, ([RED, 0xd9a43a, GREEN][i % 3], Look::Plain), false);
        for a in 0..4 {
            s.see(*t + ahead(a as f32 * FRAC_PI_2 + 0.5), 0.0, [0.42, 0.45, 0.42], WOOD, Look::Wood, a as f32 * FRAC_PI_2 + 0.5);
        }
    }
    s
}

fn yard() -> Shape {
    let mut s = Shape::default();
    let [x0, z0, x1, z1] = BARN;
    let c = v((x0 + x1) / 2.0, (z0 + z1) / 2.0);
    let (w, d) = (x1 - x0, z1 - z0);
    s.on(c, 0.0, [w, 3.6, d], 0x9a4a38, Look::Wood, 0.0);
    // Two slopes and their gables.
    let slope = (2.4f32).atan2(w / 2.0);
    for side in [-1.0, 1.0] {
        let long = (w / 2.0 + 0.5) / slope.cos();
        let mid = Vec3::new(c.x + side * (w / 4.0 + 0.2), 4.75, c.y);
        let roof = Brick::on(Vec3::ZERO, [d + 1.0, 0.16, long], 0x5a5550).look(Look::Tiles).turned(side * FRAC_PI_2).tilted(slope).airy();
        s.put(Brick { at: mid, ..roof });
        let z = c.y + side * d / 2.0;
        let (a, b, t) = (Vec3::new(c.x - side * w / 2.0, 3.6, z), Vec3::new(c.x + side * w / 2.0, 3.6, z), Vec3::new(c.x, 6.0, z));
        s.tri([a, b, t], 0x9a4a38, Look::Wood);
    }
    s.see(v(x1 + 0.03, c.y - 4.0), 0.0, [0.1, 2.9, 4.0], 0x5d2d22, Look::Wood, 0.0);
    for z in [-6.0, -2.0] {
        s.see(v(x1 + 0.07, c.y + z), 0.0, [0.1, 2.9, 0.18], WHITE, Look::Plain, 0.0);
    }
    // The shelf with the buckets, and hay.
    s.on(BUCKETS, 0.0, [0.7, 0.8, 3.0], WOOD, Look::Wood, 0.0);
    for i in 0..4 {
        s.cone(lift(BUCKETS + v(0.0, -1.1 + 0.72 * i as f32), 0.8), [0.13, 0.18], 0.32, 7, (0xa9b0b4, Look::Plain), true);
    }
    for (x, z, y) in [(-392.0, -898.0, 0.0), (-390.6, -898.0, 0.0), (-391.3, -898.0, 0.9), (-392.0, -900.0, 0.0), (-390.6, -900.0, 0.0)] {
        s.on(v(x, z), y, [1.3, 0.9, 1.7], 0xd4b25a, Look::Wood, 0.0);
    }
    // A cart, for the look of it.
    s.on(v(-386.0, -874.0), 0.45, [1.4, 0.5, 2.2], GREEN, Look::Wood, 0.6);
    for a in [0.0, PI] {
        s.see(v(-386.0, -874.0) + ahead(0.6 + FRAC_PI_2 + a) * 0.75, 0.0, [0.1, 0.7, 0.7], STEEL, Look::Plain, 0.6);
    }
    s
}

/// One goes in here: a room with four lit cases.
fn snake_house() -> Shape {
    let mut s = Shape::default();
    let p = &PENS[SNAKES];
    const HIGH: f32 = 3.4;
    let (wide, deep, yaw) = (p.wide(), p.deep(), p.yaw());
    let wall = (0xb9a878, Look::Stucco);
    s.floor(p.rect, 0.012, 0x8f8a80, Look::Paving);
    let mut put = |along: f32, d: f32, y: f32, size: [f32; 3]| _ = s.on(p.at(along, d), y, size, wall.0, wall.1, yaw);
    for side in [-1.0, 1.0] {
        put(side * (wide / 2.0 - 0.1), deep / 2.0, 0.0, [0.2, HIGH, deep]);
        let w = wide / 2.0 - 1.4;
        put(side * (1.4 + w / 2.0), 0.1, 0.0, [w, HIGH, 0.2]);
    }
    put(0.0, deep - 0.1, 0.0, [wide, HIGH, 0.2]);
    put(0.0, 0.1, 2.5, [2.8, HIGH - 2.5, 0.2]);
    s.on(p.at(0.0, deep / 2.0), HIGH, [wide + 0.8, 0.24, deep + 0.8], 0x4f6b46, Look::Concrete, yaw);
    // A snake over the door.
    for i in 0..9 {
        let x = -3.2 + 0.8 * i as f32;
        s.see(p.at(x, -0.3), 3.75 + 0.35 * (i % 2) as f32, [0.95, 0.3, 0.3], if i == 8 { RED } else { 0x7fae3f }, Look::Plain, yaw);
    }
    for (i, (along, d, half, long)) in CASES.into_iter().enumerate() {
        let at = p.at(along, d);
        let size = |w: f32, h: f32, l: f32| [w, h, l];
        s.on(at, 0.0, size(half * 2.0, CASE_FLOOR - 0.02, long * 2.0), 0x6b5a42, Look::Wood, yaw);
        s.see(
            at,
            CASE_FLOOR - 0.02,
            size(half * 2.0 - 0.08, 0.02, long * 2.0 - 0.08),
            if i % 2 == 0 { SAND } else { 0x7f8f56 },
            Look::Earth,
            yaw,
        );
        s.put(Brick::on(lift(at, CASE_FLOOR), size(half * 2.0, 1.3, long * 2.0), 0).turned(yaw).unseen().clear());
        // The top with its light, the back wall, and the glass's edges.
        s.see(at, CASE_FLOOR + 1.3, size(half * 2.0, 0.14, long * 2.0), 0x3f3a34, Look::Plain, yaw);
        s.see(at, CASE_FLOOR + 1.22, size(0.3, 0.08, long * 1.6), 0xfff0c8, Look::Plain, yaw);
        s.bricks.last_mut().expect("just put").code = GLOW;
        let back = along.signum() * (half - 0.05);
        s.see(p.at(along + back, d), CASE_FLOOR, size(0.06, 1.3, long * 2.0), 0x7a9a9a, Look::Plain, yaw);
        for e in [-1.0, 1.0] {
            s.see(p.at(along - back, d + e * (long - 0.04)), CASE_FLOOR, size(0.08, 1.3, 0.08), 0x3f3a34, Look::Plain, yaw);
        }
        // A branch and a stone.
        s.put(Brick::on(lift(p.at(along + back * 0.5, d - 1.6), CASE_FLOOR), [0.1, 1.2, 0.1], WOOD).turned(yaw + 1.3).tilted(0.9).airy());
        s.rock(p.at(along + back * 0.5, d + 2.2), 0.3, CASE_FLOOR + 0.25, ROCK, false);
    }
    s.lamp(p.at(2.6, -1.0));
    s
}

/// Lamps, benches and the pens' signs.
fn furniture() -> Shape {
    let mut s = Shape::default();
    LAMPS.iter().for_each(|l| s.lamp(*l));
    BENCHES.iter().for_each(|(p, yaw)| s.bench(*p, *yaw));
    for p in PENS.iter() {
        s.board(p.sign(), p.yaw(), [1.5, 0.8], 0.75, 0x35604a);
        // The kind's own colour, so that the signs differ from afar.
        s.see(p.sign() + ahead(p.yaw()) * 0.02, 1.6, [1.5, 0.12, 0.12], sample(p.kinds[0].0), Look::Plain, p.yaw());
    }
    s
}

fn sample(kind: Kind) -> u32 {
    crate::model::coat(kind, 0)[0]
}

fn pen(i: usize, p: &Pen) -> Shape {
    let mut s = Shape::default();
    let yaw = p.yaw();
    let (half, deep) = (p.wide() / 2.0, p.deep());
    let (colour, look) = match p.floor {
        Floor::Grass => (shade(GRASS, 1.06), Look::Grass),
        Floor::Sand => (SAND, Look::Earth),
        Floor::Earth => (EARTH, Look::Earth),
        Floor::Stone => (STONE, Look::Concrete),
    };
    s.floor(p.rect, 0.0, colour, look);
    // The rail in front leaves room for the gate; the others go round.
    s.rail(p.at(-half, 0.1), p.at(p.gate - GATE_HALF, 0.1), RAIL, 2);
    s.rail(p.at(p.gate + GATE_HALF, 0.1), p.at(half, 0.1), RAIL, 2);
    s.rail(p.at(-half, 0.1), p.at(-half, deep), SIDES, 3);
    s.rail(p.at(half, 0.1), p.at(half, deep), SIDES, 3);
    s.rail(p.at(-half, deep), p.at(half, deep), SIDES, 3);
    for e in [-1.0, 1.0] {
        s.on(p.at(p.gate + e * (GATE_HALF + 0.12), 0.1), 0.0, [0.26, 1.7, 0.26], POST, Look::Wood, yaw).clear = true;
    }
    let rect = |a: Vec2, b: Vec2| {
        let (l, h) = (a.min(b), a.max(b));
        [l.x, l.y, h.x, h.y]
    };
    let mut luck = Luck(0x9_0000 + i as u64);
    if p.moat {
        for (a, b) in [(-half + 0.1, p.gate - GATE_HALF - 0.4), (p.gate + GATE_HALF + 0.4, half - 0.1)] {
            if b - a < 0.5 {
                continue;
            }
            s.floor(rect(p.at(a, 0.4), p.at(b, 4.2)), 0.03, WATER, Look::Plain);
            s.floor(rect(p.at(a, 1.4), p.at(b, 3.2)), 0.045, DEEP, Look::Plain);
            let n = ((b - a) / 1.9).round().max(1.0);
            for k in 0..n as i32 {
                let x = a + (k as f32 + 0.5) * (b - a) / n;
                let (h, w) = (luck.between(0.25, 0.5), (b - a) / n + 0.1);
                let turned = yaw + luck.between(-0.12, 0.12);
                s.see(p.at(x, 4.4), -0.1, [w, h, luck.between(0.6, 0.9)], shade(ROCK, luck.between(0.85, 1.1)), Look::Concrete, turned);
            }
        }
    }
    if let Some((at, radii)) = p.pool {
        let mud = matches!(i, RHINOS);
        let (rim, water, deeper) = if mud { (0x7d6246, 0x6b5138, 0x5e4630) } else { (mix(colour, 0x8a7a5a, 0.55), WATER, DEEP) };
        let (middle, along) = (p.at(at.x, at.y), left(p.front.way()));
        s.oval(lift(middle, 0.02), along, radii + 0.9, 0.04, rim, Look::Earth);
        s.oval(lift(middle, 0.04), along, radii, 0.03, water, Look::Plain);
        s.oval(lift(middle, 0.055), along, radii * 0.72, 0.05, deeper, Look::Plain);
        for k in 0..12 {
            let a = k as f32 / 12.0 * PI * 2.0 + 0.2;
            // The way in from the back stays free.
            if a.sin() > 0.55 || luck.unit() < 0.35 {
                continue;
            }
            let q = at + v(a.cos(), a.sin()) * (radii + 0.5);
            s.rock(p.at(q.x, q.y), luck.between(0.3, 0.6), luck.between(0.25, 0.5), ROCK, false);
        }
    }
    if let Some((at, w, high)) = p.shed {
        shed(&mut s, p, at, w, high);
    }
    let style = match i {
        ELEPHANTS | PLAIN | LIONS | RHINOS => Tree::Acacia,
        TIGER | GORILLAS => Tree::Bamboo,
        BEARS => Tree::Pine,
        KANGAROOS => Tree::Gum,
        CROCODILES | OSTRICHES | HIPPOS => Tree::Bare,
        _ => Tree::Broad,
    };
    for t in p.trees {
        s.tree(p.at(t.0, t.1), style, if i == PLAIN { 1.0 } else { luck.between(0.85, 1.05) });
    }
    for r in p.rocks {
        s.rock(p.at(r.0, r.1), r.2 * 1.1, r.2 * 0.8, ROCK, true);
    }
    match i {
        MONKEYS => frames(&mut s, p),
        ELEPHANTS | RHINOS => {
            // Something to rub against.
            let at = p.at(p.rocks[0].0 - 6.0, p.rocks[0].1);
            s.on(at, 0.0, [0.5, 2.4, 0.5], POST, Look::Wood, 0.4);
        }
        PENGUINS => {
            for (k, (x, y, h)) in [(-13.0, 21.0, 0.5), (-14.5, 23.0, 0.9), (12.0, 20.0, 0.35)].into_iter().enumerate() {
                s.rock(p.at(x, y), 1.4 - 0.2 * k as f32, h, 0xdfe3e2, true);
            }
        }
        SEALS => s.rock(p.at(SEAL_ROCK.0, SEAL_ROCK.1), 2.2, SEAL_ROCK.2 + 0.05, ROCK, true),
        GORILLAS => {
            // A tyre on a rope from a frame.
            let c = p.at(10.0, 22.0);
            for e in [-1.4, 1.4] {
                s.on(c + left(ahead(yaw)) * e, 0.0, [0.2, 3.2, 0.2], POST, Look::Wood, yaw);
            }
            s.see(c, 3.1, [3.2, 0.2, 0.2], POST, Look::Wood, yaw);
            s.see(c, 1.4, [0.06, 1.8, 0.06], 0xb09a6a, Look::Plain, yaw);
            s.see(c, 0.7, [0.8, 0.8, 0.25], 0x2b2b2d, Look::Plain, yaw);
        }
        PLAIN => {
            // A rack as high as a giraffe eats.
            let c = p.at(RACK.0, RACK.1);
            s.on(c, 0.0, [0.24, 3.6, 0.24], POST, Look::Wood, yaw);
            s.see(c, 3.5, [1.3, 0.5, 1.3], 0x7c9a45, Look::Leaf, yaw);
        }
        OSTRICHES => {
            for (x, y) in [(-6.0, 12.0), (8.0, 16.0), (18.0, 12.0)] {
                s.oval(lift(p.at(x, y), 0.02), Vec2::X, v(0.7, 0.6), 0.05, shade(SAND, 0.6), Look::Earth);
            }
        }
        _ => {}
    }
    s
}

/// The giraffes' rack, in the pen's own numbers.
pub const RACK: (f32, f32) = (-4.0, 12.0);
/// The rock in the seals' pool: place in the pen and height.
pub const SEAL_ROCK: (f32, f32, f32) = (-4.0, 17.0, 0.55);

/// Three walls, a roof and straw; open towards the visitors.
fn shed(s: &mut Shape, p: &Pen, at: Vec2, w: f32, high: f32) {
    let yaw = p.yaw();
    let hd = SHED_DEEP / 2.0;
    for e in [-1.0, 1.0] {
        s.on(p.at(at.x + e * w / 2.0, at.y), 0.0, [0.24, high, SHED_DEEP], 0x9a7a52, Look::Wood, yaw);
    }
    s.on(p.at(at.x, at.y + hd), 0.0, [w, high * 0.92, 0.24], 0x7d6242, Look::Wood, yaw);
    let roof = Brick::on(lift(p.at(at.x, at.y), high), [w + 1.0, 0.2, SHED_DEEP + 1.4], 0x5f7050).look(Look::Tiles).turned(yaw);
    s.put(roof.tilted(-0.07));
    s.see(p.at(at.x, at.y), 0.0, [w - 0.4, 0.05, SHED_DEEP - 0.4], 0xd8bd6a, Look::Earth, yaw);
}

/// The monkeys' poles, seats and ropes.
fn frames(s: &mut Shape, p: &Pen) {
    for (x, y, h) in POLES {
        let at = p.at(x, y);
        s.on(at, 0.0, [0.24, h, 0.24], POST, Look::Wood, 0.3);
        s.see(at, h - 0.1, [1.3, 0.12, 1.3], WOOD, Look::Wood, 0.3);
    }
    for (a, b) in ROPES {
        let ((ax, ay, ah), (bx, by, bh)) = (POLES[a], POLES[b]);
        let (a, b) = (lift(p.at(ax, ay), ah), lift(p.at(bx, by), bh));
        let way = b - a;
        let level = v(way.x, way.z);
        let rope =
            Brick::on(Vec3::ZERO, [0.09, 0.09, way.length()], 0xb09a6a).turned(yaw_of(level)).tilted(-way.y.atan2(level.length())).airy();
        s.put(Brick { at: (a + b) / 2.0, ..rope });
    }
}

/// Whether a bush may stand here: neither on a path nor in a pen or a house.
fn free(p: Vec2, margin: f32) -> bool {
    let on_way = WAYS.iter().any(|w| {
        let (a, b) = (NODES[w.0], NODES[w.1]);
        let (low, high) = (a.min(b) - PATH_HALF - margin, a.max(b) + PATH_HALF + margin);
        w.2 == Way::Path && p.cmpgt(low).all() && p.cmplt(high).all()
    });
    let houses = [PLAZA, OFFICE, CAFE, YARD, [-356.0, -748.0, -330.0, -716.0], [-166.0, -872.0, -134.0, -846.0]];
    !on_way
        && inside(GROUNDS, p, 1.6 + margin)
        && houses.iter().all(|r| !inside(*r, p, -margin))
        && PENS.iter().all(|q| !inside(q.rect, p, -margin))
        && LAMPS.iter().all(|l| l.distance(p) > margin + 0.4)
}

/// Trees and bushes on what is left, in pieces by quarter.
fn greenery() -> Vec<Shape> {
    let mut quarters: Vec<Shape> = (0..4).map(|_| Shape::default()).collect();
    let mut luck = Luck(0x2_00F0);
    let mut stand: Vec<Vec2> = Vec::new();
    for i in 0..900 {
        let p = v(luck.between(GROUNDS[0], GROUNDS[2]), luck.between(GROUNDS[1], GROUNDS[3]));
        let big = i % 3 == 0;
        if stand.len() >= 90 || !free(p, if big { 1.8 } else { 0.7 }) || stand.iter().any(|q| q.distance(p) < 4.2) {
            continue;
        }
        stand.push(p);
        let q = &mut quarters[usize::from(p.x > -270.0) * 2 + usize::from(p.y > -834.0)];
        if big {
            q.tree(p, if luck.unit() < 0.7 { Tree::Broad } else { Tree::Pine }, luck.between(0.9, 1.3));
        } else {
            let r = luck.between(0.6, 1.0);
            q.cone(lift(p, 0.0), [r, r * 0.9], r * 0.8, 6, (0x557f3e, Look::Leaf), false);
            q.cone(lift(p, r * 0.8), [r * 0.9, r * 0.3], r * 0.5, 6, (0x68944a, Look::Leaf), true);
            q.put(Brick::on(lift(p, 0.0), [r * 1.3, r * 1.2, r * 1.3], 0).unseen());
        }
    }
    // Flower beds round the plaza.
    for (x, z) in [(-326.0, -745.0), (-314.0, -745.6), (-288.0, -745.6), (-326.0, -716.0), (-275.0, -722.0)] {
        let q = &mut quarters[1];
        q.on(v(x, z), 0.0, [3.4, 0.35, 1.4], ROCK, Look::Concrete, 0.0);
        q.see(v(x, z), 0.35, [3.1, 0.12, 1.1], HEDGE, Look::Leaf, 0.0);
        for k in 0..8 {
            let c = [0xe0637a, 0xf0c04a, 0xefe9dc][k % 3];
            q.see(v(x - 1.4 + 0.4 * k as f32, z + if k % 2 == 0 { 0.25 } else { -0.25 }), 0.45, [0.18, 0.16, 0.18], c, Look::Plain, 0.4);
        }
    }
    quarters.retain(|q| !q.bricks.is_empty());
    quarters
}
