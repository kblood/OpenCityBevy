//! What stands at the places, as plain boxes and rounds, in metres and in the city's own coordinates; and the things people hold.
//! Core draws them with its one material, and makes solids of those that are marked so.

use crate::{fireworks, places::*, poses::Gear, volley, wheel};
use glam::{EulerRot, Quat, Vec2, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    Box,
    /// Upright and round; its `size` is the width at the foot, the height, and the width at the top.
    Round,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glow {
    No,
    /// A warm lamp while it is dark.
    Lamp,
    /// Coloured light that comes and goes in turns; the number is the turn, 0 to 7.
    Party(u8),
    /// None of its own, but it is of cloth: the sun behind it shines through.
    Cloth,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub at: Vec3,
    pub size: Vec3,
    /// Round y, then x, then z. What is solid has no `roll`.
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    /// `0xrrggbb`
    pub colour: u32,
    pub form: Form,
    pub glow: Glow,
    pub solid: bool,
}
impl Part {
    pub fn turn(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, self.roll)
    }
    fn glows(&mut self, glow: Glow) {
        self.glow = glow;
    }
}

/// Things that come and go together.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    pub key: &'static str,
    /// There all the time; the others only while the venue that names them is open.
    pub always: bool,
    pub parts: Vec<Part>,
}
impl Set {
    /// The mean of all its parts.
    pub fn middle(&self) -> Vec3 {
        self.parts.iter().map(|p| p.at).sum::<Vec3>() / self.parts.len().max(1) as f32
    }
    /// Whether something solid of it would stand round whoever is there, or so near to them.
    pub fn in_the_way(&self, feet: Vec3, near: f32) -> bool {
        self.parts.iter().filter(|p| p.solid).any(|p| {
            let off = Quat::from_rotation_y(-p.yaw) * (feet - p.at);
            let half = p.size / 2.0 + near;
            off.x.abs() < half.x && off.z.abs() < half.z && off.y.abs() < half.y + 1.8
        })
    }
    /// From there to its farthest part, on the map.
    pub fn reach(&self) -> f32 {
        let middle = self.middle();
        self.parts.iter().map(|p| Vec2::new(p.at.x - middle.x, p.at.z - middle.z).length()).fold(0.0, f32::max)
    }
}

const WOOD: u32 = 0x9a7448;
const PALE: u32 = 0xd8cdb4;
const DARK: u32 = 0x2b2d33;
const STEEL: u32 = 0x8d949b;
const WHITE: u32 = 0xf0ede4;
const RED: u32 = 0xc8402e;
const SAND: u32 = 0xc9b083;

/// Puts parts down in a frame of their own: x to the left of whoever stands there and looks along `yaw`, z ahead.
struct Site<'a> {
    ground: &'a dyn Fn(Vec2) -> f32,
    parts: Vec<Part>,
    at: Vec3,
    yaw: f32,
}
impl<'a> Site<'a> {
    fn new(ground: &'a dyn Fn(Vec2) -> f32) -> Site<'a> {
        Site { ground, parts: Vec::new(), at: Vec3::ZERO, yaw: 0.0 }
    }
    /// The next parts belong here, `up` over the ground.
    fn go(&mut self, at: Vec2, up: f32, yaw: f32) {
        self.at = vec3(at.x, (self.ground)(at) + up, at.y);
        self.yaw = yaw;
    }
    fn add(&mut self, at: Vec3, size: Vec3, colour: u32, form: Form, solid: bool) -> &mut Part {
        let at = self.at + Quat::from_rotation_y(self.yaw) * at;
        self.parts.push(Part { at, size, yaw: self.yaw, pitch: 0.0, roll: 0.0, colour, form, glow: Glow::No, solid });
        self.parts.last_mut().unwrap()
    }
    /// `at` is the middle of the box.
    fn block(&mut self, at: Vec3, size: Vec3, colour: u32) -> &mut Part {
        self.add(at, size, colour, Form::Box, false)
    }
    fn solid(&mut self, at: Vec3, size: Vec3, colour: u32) -> &mut Part {
        self.add(at, size, colour, Form::Box, true)
    }
    fn round(&mut self, at: Vec3, size: Vec3, colour: u32) -> &mut Part {
        self.add(at, size, colour, Form::Round, false)
    }
    fn pillar(&mut self, at: Vec3, size: Vec3, colour: u32) -> &mut Part {
        self.add(at, size, colour, Form::Round, true)
    }

    /// A counter under a striped cloth, seen from whoever sells there. What lies on it depends on `goods`.
    fn stall(&mut self, keeper: Vec2, counter: Vec2, cloth: u32, goods: [u32; 3]) {
        let way = (counter - keeper).normalize_or(Vec2::Y);
        self.go(keeper, 0.0, way.x.atan2(way.y));
        self.solid(vec3(0.0, 0.5, 1.0), vec3(2.6, 1.0, 0.5), WOOD);
        self.block(vec3(0.0, 1.02, 1.0), vec3(2.7, 0.05, 0.62), PALE);
        self.solid(vec3(0.0, 0.45, -0.75), vec3(2.2, 0.9, 0.35), 0x7d6242);
        for x in [-1.32, 1.32] {
            for (z, high) in [(1.15, 2.3), (-0.85, 2.55)] {
                self.round(vec3(x, high / 2.0, z), vec3(0.07, high, 0.07), PALE);
            }
        }
        for i in 0..5 {
            let colour = if i % 2 == 0 { cloth } else { WHITE };
            let roof = self.block(vec3((i as f32 - 2.0) * 0.58, 2.46, 0.2), vec3(0.58, 0.05, 2.5), colour);
            roof.pitch = 0.11;
            roof.glows(Glow::Cloth);
            self.block(vec3((i as f32 - 2.0) * 0.58, 2.2, 1.44), vec3(0.58, 0.24, 0.03), colour).glows(Glow::Cloth);
        }
        for i in 0..6 {
            let x = (i as f32 - 2.5) * 0.4;
            self.block(vec3(x, 1.12, 1.0 + 0.1 * (i % 2) as f32), vec3(0.3, 0.16, 0.3), goods[i % 3]);
            self.block(vec3(x * 0.85, 1.0, -0.75), vec3(0.26, 0.2, 0.24), goods[(i + 1) % 3]);
        }
        self.block(vec3(0.0, 2.24, 0.5), vec3(0.5, 0.08, 0.12), WHITE).glows(Glow::Lamp);
    }

    fn bench(&mut self, at: Vec2, yaw: f32) {
        self.go(at, 0.0, yaw);
        self.solid(vec3(0.0, 0.41, -0.08), vec3(1.7, 0.08, 0.46), WOOD);
        self.block(vec3(0.0, 0.72, -0.33), vec3(1.7, 0.36, 0.06), WOOD).pitch = -0.15;
        for x in [-0.7, 0.7] {
            self.block(vec3(x, 0.19, -0.08), vec3(0.08, 0.38, 0.42), DARK);
        }
    }

    /// Small lamps along a line between two points, which are `up` over the ground at their feet.
    fn garland(&mut self, from: Vec2, to: Vec2, up: f32, lamps: usize) {
        let [a, b] = [from, to].map(|p| vec3(p.x, (self.ground)(p) + up, p.y));
        (self.at, self.yaw) = (Vec3::ZERO, 0.0);
        for i in 1..lamps {
            let t = i as f32 / lamps as f32;
            // The line hangs through.
            let at = a.lerp(b, t) - Vec3::Y * (1.2 * t * (1.0 - t));
            self.block(at, Vec3::splat(0.14), WHITE).glows(Glow::Lamp);
        }
    }

    /// A row of rails with their posts, waist high and solid.
    fn rail(&mut self, from: Vec2, to: Vec2, colour: u32) {
        let way = to - from;
        self.go((from + to) / 2.0, 0.0, way.x.atan2(way.y));
        let long = way.length();
        self.solid(vec3(0.0, 0.98, 0.0), vec3(0.07, 0.08, long), colour);
        self.solid(vec3(0.0, 0.45, 0.0), vec3(0.05, 0.06, long), colour);
        let posts = (long / 1.8).ceil().max(1.0) as usize;
        for i in 0..=posts {
            self.block(vec3(0.0, 0.5, (i as f32 / posts as f32 - 0.5) * long), vec3(0.07, 1.0, 0.07), colour);
        }
    }

    /// Stacked boxes, the lowest layer solid as one.
    fn crates(&mut self, at: Vec2, yaw: f32, colours: [u32; 2]) {
        self.go(at, 0.0, yaw);
        self.solid(vec3(0.0, 0.07, 0.0), vec3(1.2, 0.14, 1.0), PALE);
        self.solid(vec3(0.0, 0.52, 0.0), vec3(1.1, 0.76, 0.9), colours[0]);
        self.solid(vec3(-0.2, 1.15, 0.05), vec3(0.66, 0.5, 0.7), colours[1]);
        self.block(vec3(0.0, 0.52, 0.0), vec3(1.12, 0.08, 0.92), DARK);
    }
}

/// Everything, once and for all. `ground` gives the height of the bare city.
pub fn sets(ground: &dyn Fn(Vec2) -> f32) -> Vec<Set> {
    let make = |key, always, build: fn(&mut Site)| {
        let mut site = Site::new(ground);
        build(&mut site);
        Set { key, always, parts: site.parts }
    };
    vec![
        make("beach", true, beach),
        make("fire", true, fire),
        make("boardwalk", true, boardwalk),
        make("skate", true, skate),
        make("club", true, club),
        make("fair", true, fair),
        make("bakery", true, bakery),
        make("dock", true, dock),
        make("site", true, building_site),
        make("garden", true, garden),
        make("parasols", false, parasols),
        make("easels", false, easels),
        make("market", false, market),
        make("stage", false, stage),
        make("rack", false, rack),
        make("parcels", false, parcels),
    ]
}

fn sells(id: &str) -> Stall {
    *STALLS.iter().find(|s| s.id == id).unwrap_or(&STALLS[0])
}

fn beach(s: &mut Site) {
    // The kiosk: a stall with walls, open to the sea and with a door behind.
    let k = sells("stall-beach");
    s.stall(k.keeper, k.counter, k.cloth, [0xf2c14e, 0xe8623a, 0x7ac74f]);
    for x in [-1.55, 1.55] {
        s.solid(vec3(x, 1.25, 0.1), vec3(0.1, 2.5, 2.3), 0x6fb7c4);
        s.solid(vec3(x * 0.68, 1.25, -1.05), vec3(1.0, 2.5, 0.1), 0x6fb7c4);
    }
    s.solid(vec3(0.0, 2.66, 0.1), vec3(3.5, 0.12, 3.0), WHITE);
    // Its letters, which shine at night, are in `assets/sky/signs-places.json`.
    s.block(vec3(0.0, 2.95, 1.45), vec3(2.2, 0.5, 0.08), 0x1a4c56);

    // The lifeguard's tower, with stairs up from the land side.
    s.go(TOWER, 0.0, FRAC_PI_2);
    s.solid(vec3(0.0, TOWER_UP - 0.08, 0.0), vec3(2.6, 0.16, 2.6), PALE);
    for (x, z) in [(-1.15, -1.15), (1.15, -1.15), (-1.15, 1.15), (1.15, 1.15)] {
        s.solid(vec3(x, 1.6, z), vec3(0.14, 4.6, 0.14), WHITE);
    }
    s.solid(vec3(0.0, 3.95, 0.0), vec3(3.0, 0.12, 3.0), RED);
    s.block(vec3(0.0, TOWER_UP + 0.95, 1.2), vec3(2.4, 0.06, 0.06), WHITE);
    for x in [-1.2, 1.2] {
        s.solid(vec3(x, TOWER_UP + 0.95, 0.0), vec3(0.06, 0.06, 2.4), WHITE);
    }
    for i in 0..5 {
        let top = TOWER_UP - 0.32 * i as f32;
        s.solid(vec3(0.0, (top - 0.6) / 2.0, -1.45 - 0.42 * i as f32), vec3(1.1, top + 0.6, 0.42), PALE);
    }
    s.block(vec3(1.6, 0.9, 0.3), vec3(0.12, 2.4, 0.6), 0xf2c14e).pitch = 0.12;
    s.round(vec3(1.15, 4.7, 1.15), vec3(0.06, 1.5, 0.06), STEEL);
    s.block(vec3(0.7, 5.15, 1.15), vec3(0.9, 0.5, 0.03), 0xf2c14e);

    // The net, its posts, and the tape round the court.
    s.go(COURT, 0.0, 0.0);
    for x in [-4.7, 4.7] {
        s.pillar(vec3(x, 1.1, 0.0), vec3(0.12, 2.6, 0.12), 0x3a6ea5);
    }
    s.solid(vec3(0.0, volley::NET - 0.5, 0.0), vec3(9.2, 1.0, 0.04), 0xb9b8a8);
    s.block(vec3(0.0, volley::NET - 0.03, 0.0), vec3(9.3, 0.08, 0.06), WHITE);
    for side in [-1.0, 1.0] {
        for i in 0..8 {
            s.go(COURT + Vec2::new(4.0 * side, i as f32 * 2.0 - 7.0), 0.0, 0.0);
            s.block(Vec3::ZERO, vec3(0.06, 0.03, 2.0), 0x3a6ea5);
        }
        for i in 0..4 {
            s.go(COURT + Vec2::new(i as f32 * 2.0 - 3.0, 8.0 * side), 0.0, 0.0);
            s.block(Vec3::ZERO, vec3(2.0, 0.03, 0.06), 0x3a6ea5);
        }
    }
}

fn fire(s: &mut Site) {
    s.go(FIRE, 0.0, 0.0);
    s.solid(vec3(0.0, 0.1, 0.0), vec3(1.0, 0.3, 1.0), 0x2a2420);
    for i in 0..9 {
        let a = i as f32 / 9.0 * TAU;
        s.round(vec3(a.sin() * 0.85, 0.12, a.cos() * 0.85), vec3(0.42, 0.36, 0.26), if i % 2 == 0 { 0x7d7a74 } else { 0x95918a });
    }
    for i in 0..4 {
        let part = s.block(vec3(0.0, 0.42, 0.0), vec3(0.14, 1.0, 0.14), 0x4a3524);
        (part.yaw, part.pitch) = (i as f32 * FRAC_PI_2 + 0.4, 0.75);
    }
    for a in LOGS.1 {
        s.go(FIRE + Vec2::new(a.sin(), a.cos()) * LOGS.0, 0.0, a);
        s.solid(vec3(0.0, LOG / 2.0 - 0.05, 0.0), vec3(1.8, LOG + 0.1, 0.4), 0x6b4d31);
        for x in [-0.91, 0.91] {
            s.block(vec3(x, LOG / 2.0, 0.0), vec3(0.03, LOG - 0.06, 0.32), 0xc9a878);
        }
    }
}

fn boardwalk(s: &mut Site) {
    for (id, goods) in [("stall-grill", [0x8a4a2a, 0xe0b04a, 0xb0302a]), ("stall-ices", [0xf6d7e2, 0xb8e0c8, 0xf4ecc8])] {
        let k = sells(id);
        s.stall(k.keeper, k.counter, k.cloth, goods);
    }
    for (at, yaw) in &BENCHES[..3] {
        s.bench(*at, *yaw);
    }
    // A guitar case, open for coins.
    s.go(Vec2::new(608.9, 162.0), 0.0, 0.0);
    s.block(vec3(0.0, 0.07, 0.0), vec3(0.4, 0.12, 1.1), 0x3a2a22);
    s.block(vec3(0.0, 0.14, 0.0), vec3(0.32, 0.02, 1.0), 0x8a2f3a);
}

fn easels(s: &mut Site) {
    for (i, at) in EASELS.into_iter().enumerate() {
        // The canvas looks at the painter, who looks at the sea.
        s.go(at, 0.0, -FRAC_PI_2);
        for x in [-0.3, 0.3] {
            s.block(vec3(x, 0.75, -0.02), vec3(0.05, 1.5, 0.05), WOOD).pitch = -0.1;
        }
        s.block(vec3(0.0, 0.7, -0.35), vec3(0.05, 1.45, 0.05), WOOD).pitch = 0.35;
        s.solid(vec3(0.0, 1.25, 0.0), vec3(0.8, 0.62, 0.05), WHITE);
        let [sky, sea] = [[0x9cc9e0, 0x3f7f9c], [0xf0b080, 0x5a5f8c]][i];
        s.block(vec3(0.0, 1.38, 0.03), vec3(0.72, 0.28, 0.02), sky);
        s.block(vec3(0.0, 1.13, 0.03), vec3(0.72, 0.22, 0.02), sea);
        s.block(vec3(-0.75, 0.22, 0.35), vec3(0.4, 0.44, 0.3), 0x6b4d31);
    }
}

fn skate(s: &mut Site) {
    for at in LEDGES {
        s.go(at, 0.0, 0.0);
        s.solid(vec3(0.0, 0.2, 0.0), vec3(0.55, 0.42, 3.4), 0xb0aca2);
        s.block(vec3(-0.27, 0.4, 0.0), vec3(0.05, 0.05, 3.4), STEEL);
    }
    // Low enough to roll over.
    s.go(Vec2::new(608.2, 312.0), 0.0, 0.0);
    s.solid(vec3(0.0, 0.07, 0.0), vec3(1.1, 0.14, 2.6), WOOD);
    for z in [313.0, 338.0] {
        s.go(Vec2::new(609.6, z), 0.0, 0.0);
        s.pillar(vec3(0.0, 2.1, 0.0), vec3(0.14, 4.2, 0.1), STEEL);
        s.block(vec3(0.0, 4.25, 0.0), vec3(1.2, 0.14, 0.24), WHITE).glows(Glow::Lamp);
    }
}

fn club(s: &mut Site) {
    let (a, b) = CLUB;
    let (size, middle) = (b - a, (a + b) / 2.0);
    s.go(middle, 0.0, 0.0);
    let half = size / 2.0;
    s.solid(vec3(0.0, CLUB_UP - 0.15, 0.0), vec3(size.x, 0.3, size.y), 0x4a4752);
    s.solid(vec3(0.0, 1.9, -half.y + 0.1), vec3(size.x, 3.6, 0.2), 0x33303c);
    for x in [-1.0, 1.0] {
        s.solid(vec3(x * (half.x - 0.1), 1.9, 0.0), vec3(0.2, 3.6, size.y), 0x3c3846);
    }
    s.solid(vec3(0.0, 3.8, 0.2), vec3(size.x + 0.8, 0.2, size.y + 1.0), 0x26242c);
    for x in [-3.2, 3.6] {
        s.pillar(vec3(x, 1.9, half.y - 0.25), vec3(0.24, 3.6, 0.24), 0x5a5666);
    }
    // Lights along the edge of the roof, and over them a gull of tin.
    for i in 0..14 {
        let x = (i as f32 - 6.5) * 1.45;
        s.block(vec3(x, 3.8, half.y + 0.74), vec3(0.7, 0.12, 0.08), [0xff4a8a, 0x4ad0ff, 0xffd24a][i % 3])
            .glows(Glow::Party((i % 8) as u8));
    }
    for (side, x) in [(-1.0, -0.62), (1.0, 0.62)] {
        s.block(vec3(x - 4.0, 4.75, half.y + 0.4), vec3(1.4, 0.16, 0.1), 0xfff0d0).glows(Glow::Lamp);
        s.parts.last_mut().unwrap().roll = side * 0.42;
        s.block(vec3(x * 2.5 - 4.0, 4.85, half.y + 0.4), vec3(1.0, 0.14, 0.1), 0xfff0d0).glows(Glow::Lamp);
        s.parts.last_mut().unwrap().roll = side * -0.35;
    }
    s.block(vec3(-4.0, 4.2, half.y + 0.4), vec3(0.08, 0.8, 0.08), STEEL);

    // The dance floor: tiles that light up in turns.
    s.go(Vec2::new(558.5, -30.4), CLUB_UP, 0.0);
    for i in 0..20 {
        let (x, z) = ((i % 5) as f32 - 2.0, (i / 5) as f32 - 1.5);
        let colour = [0xe0407a, 0x4a70e0, 0x40c0a0, 0xe0a040][(i * 3 + i / 5) % 4];
        s.block(vec3(x * 1.62, 0.01, z * 1.62), vec3(1.56, 0.02, 1.56), colour).glows(Glow::Party((i * 5 % 8) as u8));
    }
    // Whoever plays the records, between two towers of sound.
    s.go(Vec2::new(559.0, -35.85), CLUB_UP, 0.0);
    s.solid(vec3(0.0, 0.52, 0.0), vec3(2.4, 1.04, 0.7), 0x1e1d24);
    s.block(vec3(0.0, 0.5, 0.36), vec3(2.0, 0.5, 0.02), 0x4ad0ff).glows(Glow::Party(3));
    for x in [-0.55, 0.55] {
        s.round(vec3(x, 1.07, -0.05), vec3(0.42, 0.05, 0.42), 0x101014);
    }
    s.block(vec3(0.0, 1.09, 0.0), vec3(0.4, 0.09, 0.4), STEEL);
    for x in [-3.6, 3.6] {
        s.solid(vec3(x, 1.0, -0.7), vec3(0.95, 2.0, 0.85), 0x17161b);
        for y in [0.55, 1.35] {
            s.block(vec3(x, y, -0.27), vec3(0.62, 0.62, 0.03), 0x3a3842);
        }
    }

    // The bar: one long counter, bottles behind it. The economy's keeper stands between the two.
    let k = sells("stall-club");
    let x = (k.counter.x + k.keeper.x) / 2.0;
    s.go(Vec2::new(x, k.keeper.y), CLUB_UP, 0.0);
    s.solid(vec3(-0.05, 0.54, 0.0), vec3(0.55, 1.08, 7.6), 0x5a3a28);
    s.block(vec3(-0.05, 1.11, 0.0), vec3(0.72, 0.06, 7.8), 0xc09a68);
    s.block(vec3(-0.36, 0.3, 0.0), vec3(0.03, 0.08, 7.4), 0xffb060).glows(Glow::Lamp);
    for (y, colour) in [(1.35, 0x6b4d31), (1.8, 0x6b4d31)] {
        s.block(vec3(1.72, y, 0.0), vec3(0.24, 0.04, 6.4), colour);
        for i in 0..12 {
            let bottle = [0x3f7a4a, 0xb06a2a, 0x8ab8c8, 0xa03a3a, 0xd8c070][(i * 3 + (y * 4.0) as usize) % 5];
            s.round(vec3(1.72, y + 0.16, (i as f32 - 5.5) * 0.52), vec3(0.09, 0.28, 0.04), bottle);
        }
    }
    for i in 0..4 {
        s.block(vec3(-0.05, 2.75, (i as f32 - 1.5) * 1.9), vec3(0.24, 0.2, 0.24), WHITE).glows(Glow::Lamp);
        s.block(vec3(-0.05, 3.25, (i as f32 - 1.5) * 1.9), vec3(0.03, 0.9, 0.03), DARK);
    }

    // A rail towards the street with one way in, and the ropes of the queue.
    s.rail(Vec2::new(549.3, -24.2), Vec2::new(551.0, -24.2), STEEL);
    s.rail(Vec2::new(553.3, -24.2), Vec2::new(564.6, -24.2), STEEL);
    for z in [-23.3, -21.5] {
        for i in 0..4 {
            s.go(Vec2::new(546.4 + i as f32 * 1.7, z), 0.0, 0.0);
            s.pillar(vec3(0.0, 0.48, 0.0), vec3(0.16, 0.96, 0.07), 0xc9a24a);
            if i < 3 {
                s.block(vec3(0.85, 0.78, 0.0), vec3(1.66, 0.06, 0.05), 0x8a2f3a);
            }
        }
    }
}

fn fair(s: &mut Site) {
    let k = sells("stall-fair");
    s.stall(k.keeper, k.counter, k.cloth, [0xff9ac0, 0xfff0f4, 0xd8a0ff]);
    for (at, cloth) in BOOTHS {
        s.stall(at, at + Vec2::Y * 1.9, cloth, [0xe05a4a, 0x4aa8e0, 0xf0c040]);
        // Prizes on the back wall.
        s.solid(vec3(0.0, 1.2, -1.05), vec3(2.6, 2.4, 0.08), cloth);
        for i in 0..8 {
            let at = vec3((i % 4) as f32 * 0.55 - 0.82, 1.45 + (i / 4) as f32 * 0.45, -0.94);
            s.block(at, vec3(0.3, 0.32, 0.16), [0xf0a0b8, 0x90c8e8, 0xf0d890, 0xa8d8a0][(i * 3) % 4]);
        }
    }
    for (at, yaw) in &BENCHES[3..] {
        s.bench(*at, *yaw);
    }

    // The wheel's legs, two on each side, its axle and the platform to get in.
    s.go(wheel::FOOT, 0.0, 0.0);
    let (hub, out) = (wheel::HUB, 4.6);
    let long = (hub * hub + out * out).sqrt();
    for z in [-1.55, 1.55] {
        for side in [-1.0, 1.0] {
            let leg = s.block(vec3(-side * out / 2.0, hub / 2.0, z), vec3(0.34, long, 0.34), WHITE);
            // Turned so that the leg leans in the plane of the wheel. Only its foot is in anybody's way.
            (leg.yaw, leg.pitch) = (FRAC_PI_2, side * (out / hub).atan());
            s.solid(vec3(-side * (out - 0.35), 1.0, z), vec3(1.0, 2.0, 0.5), 0x9a968c);
        }
        s.block(vec3(0.0, hub * 0.45, z), vec3(out * 1.1, 0.18, 0.18), WHITE);
    }
    s.block(vec3(0.0, hub, 0.0), vec3(0.5, 0.5, 3.6), RED);
    let deep = wheel::GATE.y - wheel::FOOT.y;
    s.solid(vec3(0.0, wheel::PLATFORM / 2.0 - 0.1, deep + 0.05), vec3(4.4, wheel::PLATFORM + 0.2, 1.7), WOOD);
    s.solid(vec3(-1.9, 1.1, deep + 0.6), vec3(0.5, 1.7, 0.4), RED);
    s.block(vec3(-1.9, 1.6, deep + 0.81), vec3(0.36, 0.3, 0.03), WHITE).glows(Glow::Lamp);
    // A fence round it, open at the platform.
    let corner = |x: f32, z: f32| wheel::FOOT + Vec2::new(x, z);
    let (wide, back, front) = (7.4, -3.2, deep + 0.9);
    s.rail(corner(-wide, back), corner(wide, back), RED);
    s.rail(corner(-wide, back), corner(-wide, front), RED);
    s.rail(corner(wide, back), corner(wide, front), RED);
    s.rail(corner(-wide, front), corner(-2.2, front), RED);
    s.rail(corner(2.2, front), corner(wide, front), RED);

    // Try your strength: a pad, a tall board, a bell.
    s.go(Vec2::new(560.0, -123.15), 0.0, 0.0);
    s.solid(vec3(0.0, 0.2, 0.0), vec3(0.55, 0.4, 0.45), DARK);
    s.block(vec3(0.0, 0.43, 0.0), vec3(0.4, 0.06, 0.34), RED);
    s.solid(vec3(0.0, 2.1, -0.5), vec3(0.5, 4.2, 0.16), 0xf0c040);
    for i in 0..9 {
        let colour = [0x4aa8e0, 0x7ac74f, 0xe05a4a][i / 3];
        s.block(vec3(0.0, 0.8 + i as f32 * 0.38, -0.4), vec3(0.3, 0.2, 0.06), colour).glows(Glow::Party((i % 8) as u8));
    }
    s.round(vec3(0.0, 4.32, -0.45), vec3(0.4, 0.26, 0.12), 0xd8a24a);

    // Strings of lamps from mast to mast.
    let masts =
        [Vec2::new(557.5, -108.0), Vec2::new(577.0, -108.0), Vec2::new(594.0, -110.0), Vec2::new(594.0, -139.0), Vec2::new(560.0, -139.0)];
    for (i, at) in masts.into_iter().enumerate() {
        s.go(at, 0.0, 0.0);
        s.pillar(vec3(0.0, 2.3, 0.0), vec3(0.16, 4.6, 0.12), [RED, 0xf0c040][i % 2]);
        s.garland(at, masts[(i + 1) % masts.len()], 4.5, 11);
    }
}

fn bakery(s: &mut Site) {
    let k = sells("stall-bakery");
    s.stall(k.keeper, k.counter, k.cloth, [0xc98a4a, 0xe0b878, 0x8a5a30]);
    // The table where they knead, and a rack of trays.
    s.go(Vec2::new(43.6, 70.15), 0.0, 0.0);
    s.solid(vec3(0.0, 0.46, 0.0), vec3(1.5, 0.92, 0.6), PALE);
    for x in [-0.45, 0.0, 0.45] {
        s.round(vec3(x, 0.98, 0.05), vec3(0.3, 0.12, 0.18), 0xf0e0c0);
    }
    s.go(Vec2::new(46.4, 70.0), 0.0, 0.0);
    s.solid(vec3(0.0, 0.85, 0.0), vec3(0.6, 1.7, 0.5), STEEL);
    for i in 0..4 {
        s.block(vec3(0.0, 0.4 + i as f32 * 0.36, 0.0), vec3(0.66, 0.1, 0.56), 0xc98a4a);
    }
}

fn dock(s: &mut Site) {
    s.crates(Vec2::new(609.0, 440.0), 0.05, [WOOD, 0xb58a4f]);
    s.crates(Vec2::new(610.8, 440.2), -0.08, [0x7f8f6a, WOOD]);
    s.crates(Vec2::new(609.2, 457.7), 0.1, [0xb58a4f, WOOD]);
    s.crates(Vec2::new(610.8, 457.5), -0.04, [WOOD, 0x6a7f8f]);
    s.go(Vec2::new(610.9, 449.0), 0.0, 0.0);
    s.pillar(vec3(0.0, 2.1, 0.0), vec3(0.18, 4.2, 0.12), STEEL);
    s.block(vec3(-0.5, 4.2, 0.0), vec3(1.3, 0.12, 0.26), WHITE).glows(Glow::Lamp);
}

fn building_site(s: &mut Site) {
    // Two walls that are being put up, first the posts, then the boards.
    for (x, z, boards) in [(263.0, 53.2, 3), (276.0, 49.9, 2)] {
        s.go(Vec2::new(x, z), 0.0, 0.0);
        s.solid(vec3(0.0, 0.12, 0.0), vec3(6.4, 0.3, 0.3), 0xa8a49a);
        for i in 0..8 {
            s.block(vec3((i as f32 - 3.5) * 0.88, 1.45, 0.0), vec3(0.1, 2.5, 0.12), 0xd0a868);
        }
        s.block(vec3(0.0, 2.72, 0.0), vec3(6.4, 0.1, 0.14), 0xd0a868);
        s.solid(vec3(1.4, 0.3 + boards as f32 * 0.25, -0.1), vec3(3.5, boards as f32 * 0.5, 0.06), WOOD);
    }
    // Timber, bricks, sand and a mixer.
    s.go(Vec2::new(281.6, 71.0), 0.0, 0.4);
    s.solid(vec3(0.0, 0.3, 0.0), vec3(1.3, 0.6, 4.2), 0xd0a868);
    s.block(vec3(0.0, 0.32, 0.0), vec3(1.32, 0.05, 4.22), WOOD);
    s.go(Vec2::new(259.0, 66.0), 0.0, -0.2);
    s.solid(vec3(0.0, 0.5, 0.0), vec3(1.2, 1.0, 1.1), 0xa85a3c);
    s.solid(vec3(1.6, 0.35, 0.2), vec3(1.1, 0.7, 1.1), 0xa85a3c);
    s.go(Vec2::new(278.0, 41.5), 0.0, 0.0);
    s.round(vec3(0.0, 0.55, 0.0), vec3(4.2, 1.2, 0.5), SAND);
    s.solid(vec3(0.0, 0.3, 0.0), vec3(2.2, 0.6, 2.2), SAND);
    s.go(Vec2::new(272.5, 42.5), 0.0, 0.3);
    s.solid(vec3(0.0, 0.35, 0.0), vec3(0.8, 0.7, 1.0), 0xe07b28);
    s.round(vec3(0.0, 1.05, 0.0), vec3(0.85, 0.8, 0.45), 0xe0a028);
    s.go(SITE + Vec2::new(-9.0, -8.0), 0.0, 0.0);
    s.pillar(vec3(0.0, 2.5, 0.0), vec3(0.2, 5.0, 0.14), STEEL);
    s.block(vec3(0.3, 5.0, 0.2), vec3(1.0, 0.34, 0.16), WHITE).glows(Glow::Lamp);
    // Barriers towards the street.
    for i in 0..5 {
        s.go(Vec2::new(261.0 + i as f32 * 4.6, 81.5), 0.0, 0.0);
        s.solid(vec3(0.0, 0.85, 0.0), vec3(2.6, 0.3, 0.08), if i % 2 == 0 { RED } else { WHITE });
        for x in [-1.1, 1.1] {
            s.block(vec3(x, 0.45, 0.0), vec3(0.08, 0.9, 0.4), 0xe07b28);
        }
    }
}

fn garden(s: &mut Site) {
    let (rows, half) = BEDS;
    for (r, z) in rows.into_iter().enumerate() {
        s.go(Vec2::new(GARDEN.x, z), 0.0, 0.0);
        s.solid(vec3(0.0, 0.05, 0.0), vec3(half * 2.0, 0.22, 1.2), 0x5c4632);
        for i in 0..11 {
            let at = vec3((i as f32 - 5.0) * 1.15, 0.36, if i % 2 == 0 { 0.22 } else { -0.2 });
            let leaf = [0x5f8f3a, 0x7fae46, 0x4a7d44, 0x8aa83c, 0x5f8f3a][r];
            s.round(at, vec3(0.5, 0.42, 0.12), leaf);
            if r % 2 == 0 {
                s.block(at + vec3(0.1, 0.14, 0.1), Vec3::splat(0.1), [0xd8402e, 0xf0c040][i % 2]);
            }
        }
    }
    // A shed for the tools, a barrel, a barrow.
    s.go(Vec2::new(95.8, -247.5), 0.0, 0.0);
    s.solid(vec3(0.0, 1.05, 0.0), vec3(2.6, 2.1, 1.9), 0x7f6a4a);
    s.block(vec3(0.0, 2.2, 0.0), vec3(3.0, 0.14, 2.3), 0x6a3f34).pitch = 0.12;
    s.block(vec3(0.0, 0.95, 0.97), vec3(0.9, 1.8, 0.04), 0x5c4632);
    s.pillar(vec3(-1.9, 0.45, 0.4), vec3(0.6, 0.9, 0.56), 0x4a6a8a);
    s.go(Vec2::new(85.0, -247.5), 0.0, 0.5);
    s.solid(vec3(0.0, 0.42, 0.0), vec3(0.7, 0.4, 1.0), 0x4f7f4a);
    s.round(vec3(0.0, 0.17, 0.62), vec3(0.34, 0.34, 0.34), DARK);
}

fn parasols(s: &mut Site) {
    const CLOTHS: [u32; 6] = [0xe0503c, 0x3a8fc0, 0xf0c040, 0x4aa870, 0xe07ab0, 0xe8843a];
    for (i, spot) in PARASOLS.into_iter().enumerate() {
        let (pole, yaw) = spot;
        s.go(pole, 0.0, yaw);
        s.pillar(vec3(0.0, 1.0, -0.5), vec3(0.07, 2.4, 0.07), WHITE);
        s.round(vec3(0.0, 2.15, -0.5), vec3(2.7, 0.5, 0.12), CLOTHS[i]).glows(Glow::Cloth);
        s.block(vec3(0.0, 0.18, -0.95), vec3(0.42, 0.34, 0.3), [0x3a8fc0, 0xe0503c][i % 2]);
        for (k, at) in towels(spot).into_iter().enumerate() {
            s.go(at, 0.0, yaw);
            s.block(vec3(0.0, 0.015, -0.02), vec3(0.85, 0.03, 1.95), CLOTHS[(i + 2 + k) % 6]);
            s.block(vec3(0.0, 0.02, 0.7), vec3(0.85, 0.03, 0.18), WHITE);
        }
    }
}

fn market(s: &mut Site) {
    for (id, goods) in [("stall-greens", [0x5f9f3a, 0xd8402e, 0xe8a030]), ("stall-market", [0x8a4a2a, 0xe0b04a, 0xb0302a])] {
        let k = sells(id);
        s.stall(k.keeper, k.counter, k.cloth, goods);
    }
    let goods =
        [[0xd8c8a0, 0x8ab8c8, 0xb06a8a], [0xc98a4a, 0xf0e0b0, 0xa85a3c], [0xe070a0, 0xf0d050, 0xa050c0], [0x6a8f9a, 0xe8e0d0, 0x3f5f7a]];
    for ((at, cloth), goods) in MARKET.into_iter().zip(goods) {
        s.stall(at, at + Vec2::Y * 1.9, cloth, goods);
    }
}

fn stage(s: &mut Site) {
    let (a, b) = STAGE;
    let (size, half) = (b - a, (b - a) / 2.0);
    s.go((a + b) / 2.0, 0.0, 0.0);
    s.solid(vec3(0.0, STAGE_UP / 2.0 - 0.1, 0.0), vec3(size.x, STAGE_UP + 0.2, size.y), 0x3a3844);
    s.block(vec3(0.0, STAGE_UP / 2.0, half.y + 0.02), vec3(size.x, STAGE_UP * 0.7, 0.03), 0x5a2f6a);
    // Steps at the eastern end.
    for i in 0..2 {
        let top = STAGE_UP - 0.3 * (i + 1) as f32;
        s.solid(vec3(half.x + 0.25 + 0.45 * i as f32, top / 2.0, 0.0), vec3(0.5, top, 1.6), DARK);
    }
    s.solid(vec3(0.0, STAGE_UP + 2.2, -half.y + 0.1), vec3(size.x, 4.4, 0.16), 0x2a2834);
    for i in 0..7 {
        let x = (i as f32 - 3.0) * 2.6;
        let high = 1.0 + (i % 3) as f32 * 0.7;
        let colour = [0xff7a4a, 0x5a8aff, 0xc080ff][i % 3];
        s.block(vec3(x, STAGE_UP + 1.0 + high / 2.0, -half.y + 0.2), vec3(1.2, high, 0.03), colour).glows(Glow::Party(i as u8));
    }
    for x in [-half.x + 0.3, half.x - 0.3] {
        s.pillar(vec3(x, STAGE_UP + 2.4, half.y - 0.3), vec3(0.24, 4.8, 0.24), STEEL);
        s.solid(vec3(x * 0.86, STAGE_UP + 1.0, half.y - 0.6), vec3(1.1, 2.0, 0.9), 0x17161b);
        for y in [0.55, 1.4] {
            s.block(vec3(x * 0.86, STAGE_UP + y, half.y - 0.14), vec3(0.7, 0.64, 0.03), 0x3a3842);
        }
    }
    s.block(vec3(0.0, STAGE_UP + 4.8, half.y - 0.3), vec3(size.x, 0.26, 0.26), STEEL);
    for i in 0..8 {
        let at = vec3((i as f32 - 3.5) * 2.2, STAGE_UP + 4.52, half.y - 0.3);
        s.block(at, vec3(0.3, 0.3, 0.3), [0xff7a4a, 0xfff0d0, 0x5a8aff, 0xc080ff][i % 4]).glows(Glow::Party(i as u8));
    }
    // The drums on their riser, a microphone and three small amplifiers.
    s.block(vec3(0.0, STAGE_UP + 0.15, -1.2), vec3(3.0, 0.3, 2.6), 0x4a4656);
    let drums = STAGE_UP + 0.3;
    s.round(vec3(0.0, drums + 0.24, -1.4), vec3(0.36, 0.48, 0.36), DARK);
    s.round(vec3(0.0, drums + 0.3, -0.55), vec3(0.62, 0.6, 0.62), 0xb0302a);
    for (x, y, z) in [(0.38, 0.72, -0.85), (-0.38, 0.72, -0.85), (0.62, 0.62, -1.2)] {
        s.round(vec3(x, drums + y, z), vec3(0.36, 0.2, 0.36), 0xb0302a);
    }
    for x in [-0.75, 0.8] {
        s.round(vec3(x, drums + 1.05, -0.8), vec3(0.46, 0.02, 0.46), 0xd8b050);
        s.block(vec3(x, drums + 0.52, -0.8), vec3(0.03, 1.04, 0.03), STEEL);
    }
    for x in [-4.0, 4.0] {
        s.block(vec3(x, STAGE_UP + 0.4, -0.6), vec3(0.8, 0.8, 0.4), 0x2a2420);
    }
}

fn rack(s: &mut Site) {
    s.go(fireworks::RACK, 0.0, 0.0);
    s.solid(vec3(0.0, 0.25, 0.0), vec3(2.4, 0.5, 0.9), WOOD);
    for i in 0..10 {
        let at = vec3((i % 5) as f32 * 0.42 - 0.84, 0.68, (i / 5) as f32 * 0.4 - 0.2);
        s.round(at, vec3(0.2, 0.5, 0.2), [RED, 0x3a6ea5, DARK][i % 3]);
    }
}

fn parcels(s: &mut Site) {
    s.crates(DELIVERY.0 + Vec2::new(1.2, 0.0), 0.1, [0xb58a4f, 0xc9a878]);
    s.crates(DELIVERY.0 + Vec2::new(1.3, -1.4), -0.12, [0xc9a878, 0xb58a4f]);
    s.go(DELIVERY.0 + Vec2::new(-1.0, -1.2), 0.0, 0.0);
    s.block(vec3(0.0, 1.35, 0.0), vec3(0.04, 2.7, 0.04), STEEL);
    s.block(vec3(0.0, 2.7, 0.0), vec3(0.24, 0.2, 0.24), WHITE).glows(Glow::Lamp);
}

/// A thing on its own, round its own origin.
pub fn gear(gear: Gear) -> Vec<Part> {
    let flat = |_: Vec2| 0.0f32;
    let mut site = Site::new(&flat);
    let s = &mut site;
    match gear {
        Gear::Broom => {
            s.block(vec3(0.0, -0.62, 0.0), vec3(0.035, 1.24, 0.035), WOOD);
            s.block(vec3(0.0, -1.30, 0.0), vec3(0.42, 0.18, 0.09), 0xc8a040);
        }
        Gear::Hoe => {
            s.block(vec3(0.0, -0.68, 0.0), vec3(0.035, 1.36, 0.035), WOOD);
            s.block(vec3(0.0, -1.35, 0.07), vec3(0.2, 0.03, 0.16), STEEL);
        }
        Gear::Hammer => {
            s.block(vec3(0.0, 0.0, 0.14), vec3(0.035, 0.035, 0.4), WOOD);
            s.block(vec3(0.0, -0.02, 0.34), vec3(0.06, 0.16, 0.07), DARK);
        }
        Gear::Mike => {
            s.block(vec3(0.0, 0.02, 0.0), vec3(0.035, 0.18, 0.035), DARK);
            s.block(vec3(0.0, 0.13, 0.0), vec3(0.06, 0.06, 0.06), STEEL);
        }
        Gear::Brush => {
            s.block(vec3(0.0, 0.0, 0.06), vec3(0.015, 0.015, 0.26), WOOD);
        }
        Gear::Guitar => {
            s.block(vec3(-0.08, 0.0, 0.0), vec3(0.42, 0.32, 0.07), 0xb0302a);
            s.block(vec3(-0.08, 0.0, 0.04), vec3(0.2, 0.16, 0.01), DARK);
            s.block(vec3(0.42, 0.0, 0.02), vec3(0.62, 0.06, 0.04), 0x6b4d31);
            s.block(vec3(0.78, 0.0, 0.02), vec3(0.16, 0.1, 0.04), DARK);
        }
        Gear::Board => {
            s.block(vec3(0.0, 0.092, 0.0), vec3(0.21, 0.02, 0.62), DARK);
            for z in [-0.37, 0.37f32] {
                s.block(vec3(0.0, 0.112, z), vec3(0.2, 0.02, 0.15), DARK).pitch = -0.3 * z.signum();
                s.block(vec3(0.0, 0.03, z * 0.6), vec3(0.2, 0.055, 0.055), 0xf0e0c0);
            }
        }
        Gear::Ball => {
            s.block(Vec3::ZERO, Vec3::splat(0.19), WHITE);
            s.block(Vec3::ZERO, vec3(0.15, 0.225, 0.15), 0xf0c040);
            s.block(Vec3::ZERO, vec3(0.225, 0.15, 0.15), 0x3a8fc0);
            s.block(Vec3::ZERO, vec3(0.15, 0.15, 0.225), WHITE);
        }
        // The strings are as good as solid from here.
        Gear::Racket => {
            s.block(vec3(0.0, -0.10, 0.0), vec3(0.035, 0.30, 0.03), DARK);
            s.block(vec3(0.0, -0.46, 0.0), vec3(0.21, 0.31, 0.008), 0xd8dcc8);
            for x in [-0.12, 0.12] {
                s.block(vec3(x, -0.46, 0.0), vec3(0.025, 0.28, 0.025), 0xb0302a);
            }
            for y in [-0.29, -0.63] {
                s.block(vec3(0.0, y, 0.0), vec3(0.19, 0.025, 0.025), 0xb0302a);
            }
        }
        // A little larger than life, or nobody could follow it.
        Gear::TennisBall => ball(s, 0.10, 0xd6e04a, 0xd6e04a),
        Gear::Football => ball(s, 0.22, WHITE, 0x2c2f33),
        Gear::Basketball => ball(s, 0.24, 0xc8672a, 0xb85a22),
        Gear::Rim => rim(s),
        Gear::Cabin => cabin(s),
    }
    site.parts
}

/// Rounded off with three boxes, as large as `wide`.
fn ball(s: &mut Site, wide: f32, colour: u32, spots: u32) {
    let (long, short) = (wide, wide * 0.68);
    s.block(Vec3::ZERO, Vec3::splat(wide * 0.84), colour);
    s.block(Vec3::ZERO, vec3(short, long, short), spots);
    s.block(Vec3::ZERO, vec3(long, short, short), spots);
    s.block(Vec3::ZERO, vec3(short, short, long), spots);
}

/// Round its axle; the first cabin hangs at the bottom.
fn rim(s: &mut Site) {
    let sides = 2 * wheel::CABINS;
    let step = TAU / sides as f32;
    let long = 2.0 * wheel::RADIUS * (step / 2.0).sin();
    for z in [-0.95, 0.95] {
        for i in 0..sides {
            // The middle of this piece of the rim, counted from the bottom.
            let a = (i as f32 + 0.5) * step;
            let r = wheel::RADIUS * (step / 2.0).cos();
            let at = vec3(a.sin() * r, -a.cos() * r, z);
            s.block(at, vec3(long, 0.16, 0.12), WHITE).roll = a;
            s.block(at * vec3(1.02, 1.02, 1.08), Vec3::splat(0.16), [0xff5a4a, 0xffd24a, 0x62b8ff][i % 3]).glows(if i % 2 == 0 {
                Glow::Lamp
            } else {
                Glow::Party((i / 2 % 8) as u8)
            });
        }
        for i in 0..wheel::CABINS {
            let a = i as f32 * 2.0 * step;
            let at = vec3(a.sin(), -a.cos(), 0.0) * wheel::RADIUS / 2.0 + Vec3::Z * z;
            s.block(at, vec3(0.1, wheel::RADIUS, 0.08), 0xd8d4c8).roll = a;
        }
    }
    for i in 0..wheel::CABINS {
        let a = i as f32 * 2.0 * step;
        s.block(vec3(a.sin(), -a.cos(), 0.0) * wheel::RADIUS, vec3(0.1, 0.1, 1.9), STEEL).roll = a;
    }
    s.block(Vec3::ZERO, vec3(1.0, 1.0, 2.2), RED);
}

/// The origin is the middle of the floor; the seat is at the back, one looks along z.
fn cabin(s: &mut Site) {
    s.block(vec3(0.0, -0.05, 0.0), vec3(1.35, 0.1, 1.3), DARK);
    s.block(vec3(0.0, 0.24, -0.42), vec3(1.25, 0.4, 0.42), 0x6b4d31);
    s.block(vec3(0.0, 0.42, -0.64), vec3(1.35, 0.9, 0.06), WHITE);
    s.block(vec3(0.0, 0.32, 0.63), vec3(1.35, 0.6, 0.06), WHITE);
    // One side is whole, the one to the platform has a way in.
    s.block(vec3(0.66, 0.34, 0.0), vec3(0.05, 0.64, 1.3), RED);
    s.block(vec3(-0.66, 0.34, -0.36), vec3(0.05, 0.64, 0.58), RED);
    s.block(vec3(-0.66, 0.34, 0.6), vec3(0.05, 0.64, 0.1), RED);
    for x in [-0.66, 0.66] {
        s.block(vec3(x, 1.2, -0.1), vec3(0.06, 1.9, 0.06), STEEL);
    }
    s.round(vec3(0.0, wheel::HANG - 0.05, 0.0), vec3(1.7, 0.3, 0.3), RED);
}
