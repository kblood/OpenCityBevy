//! The ranger's hut by the north avenue, the bins of the camp in the wetland, and what grows: all that stands still.

use crate::{
    batch::{Batch, Eye},
    bugs::flowers,
    creature::{flat, lift, luck_of},
    model::Part,
    places::Places,
    wants::Hero,
};
use glam::{Affine3A, Quat, Vec2, Vec3};
use oc_city::collide::{Kind, Obb, World};

/// The middle of the hut's floor. It looks at the city, and stands beside the end of the north avenue.
pub const HUT: Vec3 = Vec3::new(-24.0, 0.0, -634.0);
const SIZE: Vec3 = Vec3::new(3.6, 2.6, 2.8);
/// Where the ranger waits, and which way they look.
pub const RANGER: Vec3 = Vec3::new(-23.0, 0.0, -631.4);
/// The board with what is still missing, beside the hut.
const BOARD: Vec3 = Vec3::new(-27.4, 0.0, -631.8);
/// The lamp over the counter.
pub const LAMP: Vec3 = Vec3::new(-24.0, 2.45, -632.35);
/// The bins of the camp, with lids a bear cannot open. So they say.
pub const CAMP_BINS: [Vec3; 2] = [Vec3::new(138.4, 0.0, -919.4), Vec3::new(140.0, 0.0, -919.2)];
/// How far away these things are drawn.
const SEEN: f32 = 230.0;
const GRASS: f32 = 48.0;
const FLOWERS: f32 = 24.0;
/// The picture of what stands still is good until the camera is so far from where it was made.
pub const STRAYS: f32 = 6.0;
/// Grass nearer than this to where it was made is not in it: the wind goes through it. Farther off one does not see that.
const SWAYS: f32 = 18.0;

const LOG: u32 = 0x7a5a3a;
const DARK: u32 = 0x4e3a28;
const ROOF: u32 = 0x3f5a3c;
const PAPER: u32 = 0xe9e2cc;
/// The code of the material for what shines by itself, and for dark glass.
const GLOW: u8 = 13;
const GLASS: u8 = 2;

/// Everything of it that never changes.
pub struct Station {
    hut: Part,
    board: Part,
    bin: Part,
    tuft: Part,
    stalks: [Part; 4],
}

impl Default for Station {
    fn default() -> Station {
        Station { hut: hut(), board: board(), bin: bin(), tuft: tuft(), stalks: [0xe8d44a, 0xd96a8a, 0xf0ece0, 0x8a72c8].map(stalk) }
    }
}

fn hut() -> Part {
    let mut p = Part::default();
    let b = |p: &mut Part, x: f32, y: f32, z: f32, w: f32, h: f32, d: f32, c: u32, code: u8| {
        p.block(Vec3::new(x, y, z), Vec3::new(w, h, d), c, code);
    };
    b(&mut p, 0.0, 0.08, 0.0, SIZE.x + 0.3, 0.16, SIZE.z + 0.3, DARK, 0);
    // Logs, one above the other, every second one a little farther out.
    for i in 0..9 {
        let (y, out) = (0.3 + 0.27 * i as f32, 0.05 * (i % 2) as f32);
        let open = (4..7).contains(&i);
        b(&mut p, 0.0, y, -SIZE.z / 2.0 + 0.1, SIZE.x + out, 0.27, 0.2, LOG, 0);
        for x in [-1.0, 1.0] {
            b(&mut p, x * (SIZE.x / 2.0 - 0.1), y, 0.0, 0.2, 0.27, SIZE.z - 0.1 + out, LOG, 0);
            if open {
                b(&mut p, x * (SIZE.x / 2.0 - 0.45), y, SIZE.z / 2.0 - 0.1, 0.9, 0.27, 0.2, LOG, 0);
            }
        }
        if !open {
            b(&mut p, 0.0, y, SIZE.z / 2.0 - 0.1, SIZE.x + out, 0.27, 0.2, LOG, 0);
        }
    }
    // The counter with its window, the dark room behind it, and the sign over it.
    b(&mut p, 0.0, 1.27, SIZE.z / 2.0 + 0.1, 2.0, 0.07, 0.55, DARK, 0);
    b(&mut p, 0.0, 1.65, 0.6, 1.9, 0.82, 0.05, 0x20262a, GLASS);
    b(&mut p, 0.0, 2.28, SIZE.z / 2.0 + 0.04, 1.9, 0.34, 0.06, ROOF, 0);
    // A paw on the sign: one pad and four toes.
    b(&mut p, 0.0, 2.22, SIZE.z / 2.0 + 0.085, 0.13, 0.1, 0.03, PAPER, 0);
    for (x, y) in [(-0.1, 2.3), (-0.035, 2.35), (0.035, 2.35), (0.1, 2.3)] {
        b(&mut p, x, y, SIZE.z / 2.0 + 0.085, 0.045, 0.055, 0.03, PAPER, 0);
    }
    // The roof in three steps, and a lamp under its edge.
    for (i, w) in [(0, 0.8), (1, 0.45), (2, 0.1)] {
        let y = 2.78 + 0.2 * i as f32;
        b(&mut p, 0.0, y, 0.05, SIZE.x + w, 0.2, SIZE.z + w + 0.1 - 0.9 * i as f32, if i == 2 { DARK } else { ROOF }, 0);
    }
    b(&mut p, 0.0, 2.55, SIZE.z / 2.0 + 0.25, 0.26, 0.12, 0.16, 0xffd890, GLOW);
    // A pair of binoculars and a mug on the counter.
    b(&mut p, 0.55, 1.35, SIZE.z / 2.0 + 0.15, 0.16, 0.09, 0.12, 0x23262a, 0);
    b(&mut p, -0.6, 1.36, SIZE.z / 2.0 + 0.18, 0.08, 0.1, 0.08, 0xb8493a, 0);
    p
}

fn board() -> Part {
    let mut p = Part::default();
    for x in [-0.72, 0.72] {
        p.block(Vec3::new(x, 0.95, 0.0), Vec3::new(0.1, 1.9, 0.1), DARK, 0);
    }
    p.block(Vec3::new(0.0, 1.35, 0.0), Vec3::new(1.5, 1.0, 0.07), LOG, 0);
    p.block(Vec3::new(0.0, 1.95, 0.0), Vec3::new(1.8, 0.09, 0.3), ROOF, 0);
    // Twelve little pictures.
    for i in 0..12 {
        let at = Vec3::new(-0.525 + 0.35 * (i % 4) as f32, 1.65 - 0.3 * (i / 4) as f32, 0.045);
        p.block(at, Vec3::new(0.27, 0.22, 0.03), PAPER, 0);
        let c = [0x9a6c40, 0x453a30, 0xb05a24, 0x82694c, 0x5f9438, 0x4e3a2b][i % 6];
        p.block(at + Vec3::new(0.0, -0.01, 0.01), Vec3::new(0.15, 0.1, 0.03), c, 0);
    }
    p
}

fn bin() -> Part {
    let mut p = Part::default();
    p.block(Vec3::Y * 0.55, Vec3::new(0.95, 1.1, 0.8), 0x44584a, 0);
    p.block(Vec3::new(0.0, 1.14, 0.04), Vec3::new(1.05, 0.09, 0.95), 0x2f3d34, 0);
    // The handle, bent, and four scratches.
    p.block(Vec3::new(0.0, 0.95, 0.43), Vec3::new(0.4, 0.05, 0.06), 0x9aa39c, 0);
    for x in [-0.18, -0.08, 0.02, 0.12] {
        p.block(Vec3::new(x, 0.62, 0.402), Vec3::new(0.022, 0.4, 0.012), 0xb7c0b8, 0);
    }
    p
}

fn colour(hex: u32) -> [[u8; 4]; 3] {
    [[(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 0]; 3]
}

fn tuft() -> Part {
    let mut p = Part::default();
    let mut luck = luck_of(Vec2::ZERO, 9);
    for i in 0..9 {
        let foot = luck.round(Vec2::ZERO, 0.05, 0.42);
        let tip = foot * luck.between(1.5, 2.1) + Vec2::splat(0.02);
        let high = luck.between(0.75, 1.15);
        let (low, half) = ([0x7d8a45, 0x8b9450, 0x6f7f3e][i % 3], Vec2::new(0.075, 0.035));
        p.bar(lift(foot, -0.03), half, lift(tip, high), Vec2::splat(0.012), colour(low));
    }
    p
}

fn stalk(hex: u32) -> Part {
    let mut p = Part::default();
    p.bar(Vec3::ZERO, Vec2::splat(0.012), Vec3::Y * 0.85, Vec2::splat(0.01), colour(0x5d7a3a));
    p.block(Vec3::Y * 0.92, Vec3::new(0.3, 0.12, 0.3), hex, 0);
    p.block(Vec3::Y * 1.0, Vec3::new(0.12, 0.08, 0.12), 0xd8b23a, 0);
    p
}

/// What of it is solid. The camp has its bins only if there is a camp.
pub fn solids(marsh: bool) -> Vec<Obb> {
    let cube = |at: Vec3, size: Vec3| Obb::new(at + Vec3::Y * size.y / 2.0, size, 0.0, 0.0, Kind::Solid);
    let mut all = vec![cube(HUT, SIZE + Vec3::Y * 0.5), cube(BOARD, Vec3::new(1.6, 1.95, 0.16))];
    if marsh {
        all.extend(CAMP_BINS.map(|at| cube(at, Vec3::new(1.0, 1.18, 0.85))));
    }
    all
}

/// Whether the place for the hut is free: nobody else has built there.
pub fn stands(world: &World) -> bool {
    let clear = |p: Vec2| world.ground(p, 0.6, 0.0).abs() < 0.2 && world.walks(p, 0.3) && crate::creature::free(world, p, 0.0, 0.3);
    [Vec2::ZERO, Vec2::X * 1.8, Vec2::X * -4.2, Vec2::Y * 3.0].into_iter().all(|d| clear(flat(HUT) + d))
}

pub fn reads(hero: &Hero) -> bool {
    let to = flat(BOARD) - hero.here();
    to.length() < 2.4 && hero.at.z > BOARD.z && to.dot(crate::creature::ahead(hero.yaw)) > 0.6 * to.length()
}

/// A tuft of high grass: where it stands, how it is turned, and how high it is.
pub struct Tuft {
    foot: Vec3,
    turn: Quat,
    high: f32,
}
fn tuft_at(at: Vec2, foot: Vec3) -> Tuft {
    let mut luck = luck_of(at, 2);
    Tuft { foot, turn: Quat::from_rotation_y(luck.between(0.0, 6.2)), high: luck.between(0.85, 1.25) }
}

/// The grass that is not in the still picture made at `from`: the wind goes through it.
pub fn swaying(places: &Places, from: Vec3) -> Vec<Tuft> {
    let near = places.tufts.around(flat(from), SWAYS).filter(|(_, foot)| foot.distance(from) < SWAYS);
    near.map(|(at, foot)| tuft_at(at, foot)).collect()
}

impl Station {
    /// Everything that stands still on all sides of a place, as far as it is seen from there and from [`STRAYS`] beside it.
    pub fn still(&self, places: &Places, hut: bool, from: Vec3, out: &mut Batch) {
        let near = |at: Vec3, most: f32| at.distance(from) < most + STRAYS;
        let mut put = |part: &Part, at: Vec3, most: f32| {
            if near(at, most) {
                out.part(part, &Affine3A::from_translation(at));
            }
        };
        if hut {
            put(&self.hut, HUT, SEEN);
            put(&self.board, BOARD, SEEN * 0.5);
        }
        if places.marsh {
            CAMP_BINS.iter().for_each(|at| put(&self.bin, *at, SEEN * 0.5));
        }
        let here = flat(from);
        for (at, foot) in places.tufts.around(here, GRASS + STRAYS) {
            if near(foot, GRASS) && foot.distance(from) >= SWAYS {
                self.grass(&tuft_at(at, foot), 0.0, out);
            }
        }
        for (_, home) in places.flowers.around(here, FLOWERS + STRAYS) {
            if near(home, FLOWERS) {
                for (at, high, kind) in flowers(home) {
                    out.part(&self.stalks[kind], &Affine3A::from_scale_rotation_translation(Vec3::splat(high), Quat::IDENTITY, at));
                }
            }
        }
    }

    /// What [`swaying`] has found, as it stands now.
    pub fn sways(&self, tufts: &[Tuft], eye: &Eye, out: &mut Batch) {
        for tuft in tufts {
            if let Some(far) = eye.sees(tuft.foot, SWAYS + STRAYS) {
                // Less and less the farther it is: it stands still before it changes into the other picture.
                let wind = ((SWAYS - STRAYS - far) / 4.0).clamp(0.0, 1.0);
                self.grass(tuft, 0.05 * wind * (eye.time * 1.4 + tuft.foot.x * 0.3).sin(), out);
            }
        }
    }

    fn grass(&self, tuft: &Tuft, lean: f32, out: &mut Batch) {
        let size = Vec3::new(1.0, tuft.high, 1.0);
        out.part(&self.tuft, &Affine3A::from_scale_rotation_translation(size, Quat::from_rotation_z(lean) * tuft.turn, tuft.foot));
    }
}
