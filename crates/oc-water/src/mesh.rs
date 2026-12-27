//! What this crate draws, as plain arrays: the sea's grid, the lake, the beds and the beach, jetties, boats, wakes and rings.

use crate::{
    boat::{Boat, Model, Part, ahead, left},
    water::*,
};
use glam::{Affine3A, Vec2, Vec3};
use std::{collections::VecDeque, f32::consts::TAU};

/// Vertex codes; `assets/water/water.wesl` has the same list.
pub const PLAIN: u8 = 0;
/// Moved by the waves in the shader.
pub const WATER: u8 = 1;
/// Sand and mud: wet at the water's edge, dim below it.
pub const BED: u8 = 2;
/// Foam; `uv.x` 0 to 1 across, `uv.y` 0 fresh to 1 gone.
pub const FOAM: u8 = 3;
/// A boat's skin.
pub const SKIN: u8 = 4;
/// The same, every other pixel left out.
pub const GLASS: u8 = 5;
/// Boards: dark joints every 0.14 m along `uv.x`.
pub const BOARDS: u8 = 6;
/// Shines by itself.
pub const GLOW: u8 = 7;
/// Sways in the water; `uv.y` metres above its root.
pub const WEED: u8 = 8;
/// A shaft of light under water; `uv.x` 0 to 1 across, `uv.y` 0 at the surface to 1 where it ends.
pub const SHAFT: u8 = 9;

#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub at: Vec<[f32; 3]>,
    /// The normal and the skin's layer.
    pub normal: Vec<[i8; 4]>,
    pub uv: Vec<[f32; 2]>,
    /// The colour and the code.
    pub colour: Vec<[u8; 4]>,
    pub index: Vec<u32>,
}

/// Colour and code.
pub type Paint = (u32, u8);

fn code((hex, code): Paint) -> [u8; 4] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, code]
}

impl Shape {
    pub fn clear(&mut self) {
        self.at.clear();
        self.normal.clear();
        self.uv.clear();
        self.colour.clear();
        self.index.clear();
    }

    pub fn point(&mut self, at: Vec3, n: Vec3, layer: u8, uv: Vec2, paint: Paint) -> u32 {
        let n = (n * 127.0).round();
        self.at.push(at.to_array());
        self.normal.push([n.x as i8, n.y as i8, n.z as i8, layer as i8]);
        self.uv.push(uv.to_array());
        self.colour.push(code(paint));
        self.at.len() as u32 - 1
    }

    /// Four corners, counter-clockwise from outside.
    pub fn quad(&mut self, corners: [Vec3; 4], uvs: [Vec2; 4], paint: Paint) {
        let n = (corners[1] - corners[0]).cross(corners[3] - corners[0]).normalize_or(Vec3::Y);
        let i = self.at.len() as u32;
        for k in 0..4 {
            self.point(corners[k], n, 0, uvs[k], paint);
        }
        self.index.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    /// A box between two corners; its top may slope down by `drop` towards +x.
    pub fn block(&mut self, low: Vec3, high: Vec3, drop: f32, paint: Paint) {
        let c = |x: bool, y: bool, z: bool| {
            let top = high.y - if x { drop } else { 0.0 };
            Vec3::new(if x { high.x } else { low.x }, if y { top } else { low.y }, if z { high.z } else { low.z })
        };
        let faces = [
            [c(true, false, true), c(true, false, false), c(true, true, false), c(true, true, true)],
            [c(false, false, false), c(false, false, true), c(false, true, true), c(false, true, false)],
            [c(false, true, true), c(true, true, true), c(true, true, false), c(false, true, false)],
            [c(false, false, false), c(true, false, false), c(true, false, true), c(false, false, true)],
            [c(false, false, true), c(true, false, true), c(true, true, true), c(false, true, true)],
            [c(true, false, false), c(false, false, false), c(false, true, false), c(true, true, false)],
        ];
        for f in faces {
            // Metres along both sides, so that boards have the same width everywhere.
            let level = (f[1] - f[0]).cross(f[3] - f[0]).normalize_or(Vec3::Y).y.abs() > 0.7;
            let long_x = high.x - low.x > high.z - low.z;
            let uv = f.map(|p| {
                let (along, across) = if long_x { (p.x, p.z) } else { (p.z, p.x) };
                if level { Vec2::new(along, across) } else { Vec2::new(p.y, along) }
            });
            self.quad(f, uv, paint);
        }
    }

    /// A tube of flat faces along y: at each height a round of `sides` corners with its two radii. `bump` makes a corner stick out.
    pub fn tube(&mut self, sides: usize, rings: &[(f32, Vec2)], bump: impl Fn(usize, usize) -> f32, paint: Paint) {
        let corner = |r: usize, k: usize| {
            let (y, radii) = rings[r];
            let q = radii * Vec2::from_angle((k % sides) as f32 / sides as f32 * TAU) * bump(r, k % sides);
            Vec3::new(q.x, y, q.y)
        };
        let end = rings.len() - 1;
        for k in 0..sides {
            for r in 0..end {
                self.quad([corner(r, k), corner(r, k + 1), corner(r + 1, k + 1), corner(r + 1, k)], [Vec2::ZERO; 4], paint);
            }
            for r in [0, end] {
                let middle = Vec3::Y * rings[r].0;
                self.quad([middle, corner(r, k), corner(r, k + 1), middle], [Vec2::ZERO; 4], paint);
            }
        }
    }

    /// A block whose top is smaller than its foot: x and z of both, from least to greatest.
    pub fn taper(&mut self, (y0, foot): (f32, [f32; 4]), (y1, top): (f32, [f32; 4]), paint: Paint) {
        let round = |y: f32, [x0, z0, x1, z1]: [f32; 4]| [(x0, z0), (x1, z0), (x1, z1), (x0, z1)].map(|(x, z)| Vec3::new(x, y, z));
        let (a, b) = (round(y0, foot), round(y1, top));
        for k in 0..4 {
            let n = (k + 1) % 4;
            self.quad([a[k], a[n], b[n], b[k]], [Vec2::ZERO; 4], paint);
        }
        self.quad(b, [Vec2::ZERO; 4], paint);
    }

    /// Moves what was drawn since the point `from`.
    pub fn moved(&mut self, from: usize, by: Affine3A) {
        for (at, normal) in self.at[from..].iter_mut().zip(&mut self.normal[from..]) {
            *at = by.transform_point3(Vec3::from(*at)).to_array();
            let n = Vec3::new(normal[0] as f32, normal[1] as f32, normal[2] as f32);
            let n = (by.transform_vector3(n).normalize_or(Vec3::Y) * 127.0).round();
            [normal[0], normal[1], normal[2]] = [n.x as i8, n.y as i8, n.z as i8];
        }
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.at.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(Vec3::from(*p)), h.max(Vec3::from(*p))))
    }

    /// A patch of quads between lines of x and z.
    fn sheet(&mut self, xs: &[f32], zs: &[f32], height: impl Fn(Vec2) -> f32, keep: impl Fn(Vec2) -> bool, paint: Paint) {
        let first = self.at.len() as u32;
        for &z in zs {
            for &x in xs {
                let p = Vec2::new(x, z);
                let y = height(p);
                let slope = Vec2::new(height(p + Vec2::X) - y, height(p + Vec2::Y) - y);
                self.point(Vec3::new(x, y, z), Vec3::new(-slope.x, 1.0, -slope.y).normalize(), 0, p, paint);
            }
        }
        let wide = xs.len() as u32;
        for (j, z) in zs.windows(2).enumerate() {
            for (i, x) in xs.windows(2).enumerate() {
                if keep(Vec2::new((x[0] + x[1]) / 2.0, (z[0] + z[1]) / 2.0)) {
                    let a = first + j as u32 * wide + i as u32;
                    self.index.extend([a, a + wide, a + wide + 1, a, a + wide + 1, a + 1]);
                }
            }
        }
    }

    /// The lake's round, from the middle to the rim.
    fn round(&mut self, rings: &[f32], height: impl Fn(Vec2) -> f32, paint: Paint) {
        let first = self.at.len() as u32;
        let n = LAKE_CORNERS as u32;
        for &ring in rings {
            for p in lake_rim(ring) {
                self.point(Vec3::new(p.x, height(p), p.y), Vec3::Y, 0, p, paint);
            }
        }
        for r in 0..rings.len() as u32 - 1 {
            for i in 0..n {
                let j = (i + 1) % n;
                let (a, b) = (first + r * n, first + (r + 1) * n);
                self.index.extend([a + i, b + j, b + i, a + i, a + j, b + j]);
            }
        }
    }
}

fn lines(from: f32, to: f32, step: f32) -> impl Iterator<Item = f32> {
    let n = ((to - from) / step).round() as usize;
    (0..=n).map(move |i| from + (to - from) * i as f32 / n as f32)
}

/// The cell size of the sea's finest part; its entity moves in steps of the coarsest.
pub const CELL: f32 = 1.5;
/// The sea moves with the camera in steps of this many metres, so that its corners do not swim.
pub const SNAP: f32 = 24.0;

/// The sea round the camera: fine cells near, wide ones out to where the haze ends for somebody high up.
pub fn sea() -> Shape {
    let mut half: Vec<f32> = lines(0.0, 72.0, CELL).collect();
    half.extend(lines(72.0, 144.0, 6.0).skip(1));
    half.extend([168.0, 216.0, 312.0, 504.0, 888.0, 1656.0, 3800.0]);
    let all: Vec<f32> = half.iter().skip(1).rev().map(|v| -v).chain(half.iter().copied()).collect();
    let mut s = Shape::default();
    s.sheet(&all, &all, |_| 0.0, |_| true, (0x1f5a66, WATER));
    s
}

pub fn lake() -> Shape {
    let mut s = Shape::default();
    let rings: Vec<f32> = lines(0.0, 0.8, 0.05).chain([0.88, 0.94, 0.97, 1.0]).collect();
    s.round(&rings, |_| 0.0, (0x2f5a52, WATER));
    s
}

const SAND: u32 = 0xc9b283;
const MUD: u32 = 0x5a5a48;
const ROCK: u32 = 0x77705f;
/// Half of the square round the cleft.
const CLEFT_FRAME: Vec2 = Vec2::new(CLEFT_RIM + 3.0, CLEFT_LONG + CLEFT_RIM + 3.0);
const WOOD: u32 = 0x8a6f4d;
const STONE: u32 = 0x9a978c;
const STEEL: u32 = 0x6f777b;
const YELLOW: u32 = 0xd8a62a;

/// A strip under the edge of the land hides the hairlines where the two drawings meet.
const HEM: f32 = -0.06;

/// What never moves: beds, beach, headlands, jetties and the ladders the city does not have. Not the wetland and the islands.
pub fn land() -> Shape {
    let mut s = Shape::default();
    // The beach and the bed under it, close to the shore finer.
    let xs: Vec<f32> = [QUAY - 0.6]
        .into_iter()
        .chain(lines(QUAY, 672.0, 4.0))
        .chain([688.0, 720.0, 780.0, 900.0, CLEFT.x - CLEFT_FRAME.x, CLEFT.x + CLEFT_FRAME.x, 1300.0])
        .collect();
    let mut zs: Vec<f32> =
        [-3700.0, -1800.0].into_iter().chain(lines(-1040.0, NORTH, 40.0)).chain(lines(NORTH, MOLE, 10.0).skip(1)).collect();
    // The cleft is finer still, in a frame of the wide sheet's own lines.
    let (low, high) = (CLEFT - CLEFT_FRAME, CLEFT + CLEFT_FRAME);
    zs.extend([low.y, high.y]);
    zs.sort_by(f32::total_cmp);
    let cleft = |p: Vec2| p.cmpgt(low).all() && p.cmplt(high).all();
    let sea = |p: Vec2| (p.x > EDGE || p.y > NORTH) && !cleft(p);
    s.sheet(&xs, &zs, |p| if p.x < QUAY { HEM } else { bay_bed(p) }, sea, (SAND, BED));
    let (xs, zs) = (lines(low.x, high.x, 3.0).collect::<Vec<f32>>(), lines(low.y, high.y, 5.0).collect::<Vec<f32>>());
    let steep = |p: Vec2| (13.0..31.0).contains(&from_cleft(p));
    s.sheet(&xs, &zs, bay_bed, steep, (ROCK, BED));
    s.sheet(&xs, &zs, bay_bed, |p| !steep(p), (SAND, BED));
    // The harbour's bed is mud and drops straight from the wall.
    let xs = [QUAY + 0.01, EDGE - 1.0, EDGE + 0.01, 672.0, 688.0, 720.0, 780.0, 900.0, HOLLOW.x - 78.0, HOLLOW.x + 78.0, 1300.0];
    let zs: Vec<f32> = [MOLE + 0.01]
        .into_iter()
        .chain(lines(MOLE + 10.0, MOLE + 40.0, 10.0))
        .chain(lines(-90.0, SOUTH, 26.0))
        .chain([700.0, 850.0, 1040.0, 1800.0, 3700.0])
        .collect();
    // The hollows are finer; their squares lie on lines of the wide sheet, and the bed is even along their rims.
    let hollow = |p: Vec2| [HOLLOW, TRENCH].iter().any(|at| (p - *at).abs().max_element() < 78.0);
    s.sheet(&xs, &zs, bay_bed, |p| (p.x > EDGE || p.y < SOUTH) && !hollow(p), (MUD, BED));
    let fine = |c: f32| lines(c - 78.0, c + 78.0, 12.0).collect::<Vec<f32>>();
    for at in [HOLLOW, TRENCH] {
        s.sheet(&fine(at.x), &fine(at.y), bay_bed, |_| true, (MUD, BED));
    }
    let rings: Vec<f32> = lines(0.0, 0.2, 0.2).chain(lines(0.3, 1.0, 0.05)).chain([1.012]).collect();
    s.round(&rings, |p| if lake_ring(p) > 1.005 { HEM } else { bottom(p) }, (0x6d6a4c, BED));
    lakeside(&mut s);

    // The corner south of the harbour, as far as the city goes; the open land beyond is the game's.
    let up = |x: f32, z: f32| Vec3::new(x, -0.01, z);
    let c = [up(QUAY, SOUTH), up(QUAY, 657.0), up(EDGE, 657.0), up(EDGE, SOUTH)];
    s.quad(c, c.map(flat), (0x8d8f87, PLAIN));

    for slab in &SLABS {
        let paint = match slab.stuff {
            Stuff::Wood => (WOOD, BOARDS),
            Stuff::Stone => (STONE, PLAIN),
            Stuff::Steel => (STEEL, PLAIN),
        };
        s.block(slab.low, slab.high, slab.drop, paint);
    }
    // Rubber along the pontoons, a light strip on the edge to be seen at night.
    for z in PONTOONS {
        for side in [-1.0, 1.0] {
            let z = z + side * PONTOON_HALF;
            let (a, b) = (z.min(z + side * 0.07), z.max(z + side * 0.07));
            s.block(Vec3::new(620.0, SEA + 0.2, a), Vec3::new(652.0, SEA + 0.42, b), 0.0, (0x25282a, PLAIN));
        }
        for x in [623.0, 632.0, 641.0, 649.0] {
            // A cleat.
            s.block(Vec3::new(x - 0.16, SEA + 0.55, z + 1.1), Vec3::new(x + 0.16, SEA + 0.64, z + 1.17), 0.0, (STEEL, PLAIN));
            s.block(Vec3::new(x - 0.16, SEA + 0.55, z - 1.17), Vec3::new(x + 0.16, SEA + 0.64, z - 1.1), 0.0, (STEEL, PLAIN));
        }
    }
    for l in ladders().skip(NEW_LADDERS) {
        ladder(&mut s, &l);
    }
    s
}

/// Reeds and stones along the lake, in clumps. The stones are low enough to step over.
fn lakeside(s: &mut Shape) {
    const CLUMPS: usize = 84;
    const REEDS: usize = 18;
    // Anything that looks thrown: the fractions of a few odd multiples.
    let any = |i: usize, k: f32| (i as f32 * k).fract();
    let place = |along: f32, ring: f32| {
        let (sin, cos) = (along / CLUMPS as f32 * TAU).sin_cos();
        let p = LAKE + LAKE_RADII * Vec2::new(cos, sin) * ring;
        // Not at the jetty and its boats.
        ((p.x - LAKE.x).abs() > 9.0 || p.y > LAKE.y).then_some(Vec3::new(p.x, bottom(p) - 0.1, p.y))
    };
    for clump in 0..CLUMPS {
        if let Some(p) = place(clump as f32 + 0.7, 0.87 + 0.03 * any(clump, 0.754)) {
            let half = 0.16 + 0.22 * any(clump, 0.37);
            let size = Vec3::new(half, 0.28 + 0.1 * any(clump, 0.91), half * 0.8);
            s.block(p - size.with_y(0.0), p + size, 0.0, (STONE, PLAIN));
        }
        for i in clump * REEDS..(clump + 1) * REEDS {
            let Some(p) = place(clump as f32 + 0.4 * any(i, 0.618), 0.84 + 0.045 * any(i, 0.754)) else { continue };
            let (sin, cos) = (i as f32 * 2.4).sin_cos();
            let (wide, tip) = (Vec3::new(cos, 0.0, sin) * 0.03, p + Vec3::new(sin * 0.15, 1.0 + 0.7 * any(i, 0.443), cos * 0.15));
            let paint = ([0x6f7a3c, 0x59682f, 0x8a8348][i % 3], PLAIN);
            s.quad([p - wide, p + wide, tip + wide * 0.4, tip - wide * 0.4], [Vec2::ZERO; 4], paint);
            if i % 6 == 0 {
                // A cat's tail.
                let half = Vec3::new(0.04, 0.12, 0.04);
                s.block(tip - half, tip + half, 0.0, (0x5b3a22, PLAIN));
            }
        }
    }
}

fn ladder(s: &mut Shape, l: &Ladder) {
    let side = l.out.perp();
    let mut bar = |a: Vec2, b: Vec2, low: f32, high: f32, thick: f32| {
        let (p, q) = (a.min(b) - thick, a.max(b) + thick);
        s.block(Vec3::new(p.x, low, p.y), Vec3::new(q.x, high, q.y), 0.0, (YELLOW, PLAIN));
    };
    let foot = l.at + l.out * 0.12;
    for k in [-0.24, 0.24] {
        bar(foot + side * k, foot + side * k, SEA - 1.1, l.top + 0.9, 0.025);
    }
    let rungs = ((l.top - SEA + 1.0) / 0.3) as i32;
    for i in 0..rungs {
        let y = SEA - 1.0 + 0.3 * i as f32;
        bar(foot - side * 0.24, foot + side * 0.24, y, y + 0.035, 0.018);
    }
}

/// One part of a boat, in the boat's frame; `skin` is its layer.
pub fn part(part: &Part, skin: u8) -> Shape {
    let mut s = Shape::default();
    let paint = (0xffffff, if part.name == "glass" { GLASS } else { SKIN });
    for v in &part.vertices {
        let i = s.point(Vec3::new(v[0], v[1], v[2]), Vec3::new(v[3], v[4], v[5]), skin, Vec2::new(v[6], v[7]), paint);
        s.index.push(i);
    }
    s
}

// ---- foam ---------------------------------------------------------------------------------------------------------------

/// Seconds a wake stays, and metres between its points.
const STAYS: f32 = 7.0;
const STRIDE: f32 = 0.9;

#[derive(Clone, Copy, Debug)]
struct Print {
    at: Vec2,
    side: Vec2,
    half: f32,
    /// How strong, 0 to 1.
    force: f32,
    born: f64,
}

/// The foam behind one boat.
#[derive(Clone, Debug, Default)]
pub struct Wake(VecDeque<Print>);

impl Wake {
    pub fn follow(&mut self, boat: &Boat, m: &Model, now: f64) {
        while self.0.front().is_some_and(|p| now - p.born > STAYS as f64) {
            self.0.pop_front();
        }
        let at = flat(boat.at) - ahead(boat.yaw) * m.half().z * 0.98;
        let speed = flat(boat.velocity).length();
        let force = smooth(0.6, 6.0, speed) * 0.85 + 0.15 * boat.throttle.abs();
        if boat.wet < 0.05 || speed < 0.5 || self.0.back().is_some_and(|p| p.at.distance(at) < STRIDE) {
            return;
        }
        self.0.push_back(Print { at, side: left(boat.yaw), half: m.half().x * 0.8, force, born: now });
    }

    /// The wash in the middle and the two arms that run outwards. Their height is the shader's.
    pub fn draw(&self, now: f64, out: &mut Shape) {
        for (a, b) in self.0.iter().zip(self.0.iter().skip(1)) {
            if a.at.distance_squared(b.at) > 25.0 {
                continue;
            }
            let age = |p: &Print| ((now - p.born) as f32).max(0.0);
            // From, to: metres to the side at an age.
            let strip = |p: &Print, k: f32| {
                let t = age(p);
                let arm = p.half + t * (0.5 + 0.9 * p.force);
                let wash = p.half * (0.7 + 0.12 * t);
                match k as i32 {
                    0 => (-wash, wash, t / STAYS),
                    1 => (arm - 0.18 - 0.1 * t, arm + 0.12, t / STAYS * 1.4),
                    _ => (-arm - 0.12, -arm + 0.18 + 0.1 * t, t / STAYS * 1.4),
                }
            };
            for k in [0.0, 1.0, 2.0] {
                let ((a0, a1, ta), (b0, b1, tb)) = (strip(a, k), strip(b, k));
                // Weak wakes are half gone from the start.
                let gone = |t: f32, p: &Print| (1.0 - (1.0 - t) * p.force).clamp(0.0, 1.0);
                let corner = |p: &Print, d: f32| {
                    let q = p.at + p.side * d;
                    Vec3::new(q.x, 0.0, q.y)
                };
                let (ga, gb) = (gone(ta, a), gone(tb, b));
                let uvs = [Vec2::new(0.0, ga), Vec2::new(1.0, ga), Vec2::new(1.0, gb), Vec2::new(0.0, gb)];
                out.quad([corner(a, a0), corner(a, a1), corner(b, b1), corner(b, b0)], uvs, (0xeef4f2, FOAM));
            }
        }
    }
}

/// A ring that runs outwards where something fell in or somebody swims.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub at: Vec2,
    pub size: f32,
    pub born: f64,
}
pub const RINGS: usize = 64;

pub fn ring(r: &Ring, now: f64, out: &mut Shape) {
    const SIDES: usize = 10;
    let t = (now - r.born) as f32 / (0.8 + r.size);
    if !(0.0..1.0).contains(&t) {
        return;
    }
    let (inner, outer) = (r.size * t.sqrt() * 0.85, r.size * (t.sqrt() * 0.95 + 0.12));
    let corner = |i: usize, far: f32| {
        let (sin, cos) = (i as f32 / SIDES as f32 * TAU).sin_cos();
        Vec3::new(r.at.x + sin * far, 0.0, r.at.y + cos * far)
    };
    let uvs = [Vec2::new(0.0, t), Vec2::new(0.0, t), Vec2::new(1.0, t), Vec2::new(1.0, t)];
    for i in 0..SIDES {
        out.quad([corner(i, inner), corner(i + 1, inner), corner(i + 1, outer), corner(i, outer)], uvs, (0xeef4f2, FOAM));
    }
}

// ---- water inside boats ------------------------------------------------------------------------------------------------

/// Rows of the shader's uniform for each boat that is kept dry, and how many boats.
pub const DRY_ROWS: usize = 3;
pub const DRY_BOATS: usize = 8;

/// How wide a boat's deck is at six places from its aft end to its fore end: the shader leaves out the water there.
#[derive(Clone, Copy, Debug)]
pub struct Dry {
    pub aft: f32,
    pub fore: f32,
    pub half: [f32; 6],
}
impl Dry {
    pub fn of(m: &Model) -> Dry {
        let (aft, fore) = m.deck.iter().fold((f32::MAX, f32::MIN), |(a, f), p| (a.min(p.y), f.max(p.y)));
        // A little beyond the outline, as the file's authors ask.
        let (aft, fore) = (aft - 0.08, fore + 0.08);
        let n = m.deck.len();
        let half = std::array::from_fn(|i| {
            let z = (aft + (fore - aft) * i as f32 / 5.0).clamp(aft + 0.09, fore - 0.09);
            let across = (0..n).filter_map(|k| {
                let (a, b) = (m.deck[k], m.deck[(k + 1) % n]);
                let (low, high) = (a.y.min(b.y), a.y.max(b.y));
                (z >= low && z <= high && high > low).then(|| a.x + (b.x - a.x) * (z - a.y) / (b.y - a.y))
            });
            across.fold(0.0, |w: f32, x| w.max(x.abs())) + 0.05
        });
        Dry { aft, fore, half }
    }

    pub fn rows(&self, boat: &Boat) -> [[f32; 4]; DRY_ROWS] {
        let (sin, cos) = boat.yaw.sin_cos();
        let h = self.half;
        // A sunk boat keeps nothing out.
        let k = if boat.flood > 0.5 { 0.0 } else { 1.0 };
        [[boat.at.x, boat.at.z, sin, cos], [self.aft, self.fore, h[0] * k, h[1] * k], [h[2] * k, h[3] * k, h[4] * k, h[5] * k]]
    }
}
