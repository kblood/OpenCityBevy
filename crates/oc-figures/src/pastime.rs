//! What people pass the time with: a phone that films, an umbrella, a guitar, a meal. Their shapes, and where hands and things meet.
//!
//! Everything is written for a body of 1.78 m, in the person's frame, and grows with it.

use crate::{
    acts::Doing,
    looks::Looks,
    rig::{HIPS, smooth},
    sculpt::*,
};
use glam::{Affine3A, Mat3, Quat, Vec2, Vec3};
use std::f32::consts::TAU;

/// What carries a thing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum On {
    /// Between both hands.
    Hands,
    /// The left hand (0) or the right one, this far from its middle.
    Hand(usize, Vec3),
    /// The top of the shaft in the right hand.
    Shaft,
    Chest,
    Table,
}

pub struct Thing {
    pub on: On,
    pub near: Shape,
    /// What is left of it from far away, mostly nothing.
    pub far: Option<Shape>,
}

/// Black, blue, wine red and mustard.
pub const UMBRELLAS: [u32; 4] = [0x2a2c34, 0x34599a, 0x9a2f3a, 0xd9a93a];
/// From the hand to the top of an umbrella, and the way its shaft points: back over the head.
const SHAFT: f32 = 1.0;
const LEANS: Vec3 = Vec3::new(0.14, 0.97, -0.17);
/// Seconds an umbrella takes to open.
pub const OPENS: f32 = 0.45;

/// How high a table is, whoever sits at it; and where the middle of the plate lies before the hips.
pub const TABLE: f32 = 0.74;
pub const PLATE: Vec3 = Vec3::new(-0.10, 0.0, 0.455);
/// Where the drink and the food are in the hand that holds them, left and right.
pub const HELD: [Vec3; 2] = [Vec3::new(-0.030, 0.015, 0.010), Vec3::new(0.030, 0.030, 0.015)];
/// Where they are from the lips, at the mouth.
pub const TASTED: [Vec3; 2] = [Vec3::new(0.0, -0.012, 0.077), Vec3::new(0.0, -0.012, 0.050)];
/// The lips, from the joint of the head.
pub const LIPS: Vec3 = Vec3::new(0.0, 0.113, 0.100);
/// How far a cup is tipped to drink.
const TIPS: f32 = 0.9;

const WOOD: u32 = 0x5a3b28;
const HONEY: u32 = 0xc98a45;
/// The neck of the guitar.
pub const NECK: u32 = 0x3d2618;

pub fn things(doing: Doing) -> Vec<Thing> {
    let near = |on: On, near: Shape| Thing { on, near, far: None };
    match doing {
        Doing::Film { both: true } => vec![near(On::Hands, phone(Vec3::new(0.170, 0.085, 0.014)))],
        Doing::Film { both: false } => vec![near(On::Hand(1, Vec3::new(0.0, 0.055, -0.030)), phone(Vec3::new(0.085, 0.170, 0.014)))],
        Doing::Umbrella(colour) => {
            let colour = UMBRELLAS[usize::from(colour) % UMBRELLAS.len()];
            // The canopy is most of what one sees of them, so it stays when the hands are gone.
            vec![near(On::Hand(1, Vec3::ZERO), shaft()), Thing { on: On::Shaft, near: canopy(colour), far: Some(far_canopy(colour)) }]
        }
        Doing::Guitar => vec![near(On::Chest, guitar())],
        Doing::Eat { table } => {
            let mut all = vec![near(On::Hand(0, HELD[0]), cup()), near(On::Hand(1, HELD[1]), burger())];
            if table {
                all.push(near(On::Table, plate()));
            }
            all
        }
        Doing::Snack => vec![near(On::Hand(1, HELD[1]), burger())],
        _ => Vec::new(),
    }
}

// ---- umbrella -----------------------------------------------------------------------------------------------------------

/// How an umbrella is held.
pub fn leaning() -> Quat {
    Quat::from_rotation_arc(Vec3::Y, LEANS.normalize())
}

/// The canopy on its shaft, so many seconds after it began to open: folded it is long and thin.
pub fn opening(t: f32) -> Affine3A {
    let open = 0.12 + 0.88 * smooth(t / OPENS);
    Affine3A::from_scale_rotation_translation(Vec3::new(open, 3.2 - 2.2 * open, open), Quat::IDENTITY, Vec3::Y * SHAFT)
}

fn shaft() -> Shape {
    let (mut s, on, thin) = (Sculpt::default(), Skin::on(HIPS), Vec2::splat(0.016));
    s.block(Vec3::NEG_Y * 0.10, thin, thin, SHAFT + 0.14, 0.0, Quat::IDENTITY, on, ALL & !UNDER, 0xb9bcc2);
    s.cube(Vec3::NEG_Y * 0.085, Vec3::new(0.030, 0.100, 0.030), on, WOOD);
    s.finish()
}

const RIBS: usize = 8;

fn ribs(wide: f32, y: f32) -> impl Iterator<Item = Vec3> {
    (0..RIBS).map(move |k| {
        let (x, z) = (k as f32 / RIBS as f32 * TAU).sin_cos();
        Vec3::new(x * wide, y, z * wide)
    })
}

/// Its top is at the origin.
fn canopy(colour: u32) -> Shape {
    let mut s = Sculpt::default();
    let panels = |k: usize| {
        let (a, b) = (1 + k, 1 + (k + 1) % RIBS);
        [[a, b, 0], [a + RIBS, b + RIBS, b], [a + RIBS, b, a]]
    };
    for inside in [false, true] {
        let down = if inside { 0.008 } else { 0.0 };
        let points = std::iter::once(Vec3::ZERO).chain(ribs(0.30, -0.045)).chain(ribs(0.56, -0.170));
        let at: Vec<Vec3> = points.map(|p| p - Vec3::Y * down).collect();
        let faces = (0..RIBS).flat_map(|k| {
            let paint = shade(colour, if inside { 0.62 } else { [1.0, 0.86][k % 2] });
            panels(k).map(|[a, b, c]| (if inside { [a, c, b] } else { [a, b, c] }, paint))
        });
        s.facets(&at, faces, Skin::on(HIPS));
    }
    s.finish()
}

/// Closed by a flat floor: it leans, and who meets it sees it from below.
fn far_canopy(colour: u32) -> Shape {
    let mut s = Sculpt::default();
    let at: Vec<Vec3> = std::iter::once(Vec3::ZERO).chain(ribs(0.56, -0.170)).collect();
    let top = (0..RIBS).map(|k| ([1 + k, 1 + (k + 1) % RIBS, 0], colour));
    let floor = (2..RIBS).map(|k| ([1, 1 + k, k], shade(colour, 0.62)));
    s.facets(&at, top.chain(floor), Skin::on(HIPS));
    s.finish()
}

// ---- phone --------------------------------------------------------------------------------------------------------------

/// Upright, the screen to the back, where the face is.
fn phone(size: Vec3) -> Shape {
    let (mut s, on, half) = (Sculpt::default(), Skin::on(HIPS), size / 2.0);
    s.cube(Vec3::ZERO, size, on, 0x17181c);
    s.plate(Vec3::NEG_Z * (half.z + 0.001), Vec3::NEG_X * (half.x - 0.008), Vec3::Y * (half.y - 0.008), on, 0x9fd0e0);
    s.plate(half + Vec3::new(-0.020, -0.020, 0.001), Vec3::X * 0.011, Vec3::Y * 0.011, on, 0x8a8d94);
    s.finish()
}

// ---- guitar -------------------------------------------------------------------------------------------------------------

/// Half the outline of its body: along the neck, and how far out.
const BODY: [(f32, f32); 6] = [(-0.190, 0.080), (-0.100, 0.180), (0.000, 0.175), (0.095, 0.118), (0.200, 0.138), (0.285, 0.070)];
const DEEP: f32 = 0.045;

/// Flat before the origin, which is over the bridge; the neck points along +x, the strings look along +z.
fn guitar() -> Shape {
    let (mut s, on) = (Sculpt::default(), Skin::on(HIPS));
    let round: Vec<Vec2> = BODY.iter().map(|&(x, y)| Vec2::new(x, -y)).chain(BODY.iter().rev().map(|&(x, y)| Vec2::new(x, y))).collect();
    let n = round.len();
    let middle = Vec2::new(0.05, 0.0);
    // The front, the back, and the middles of both.
    let at: Vec<Vec3> = [DEEP, -DEEP].into_iter().flat_map(|z| round.iter().chain([&middle]).map(move |p| p.extend(z))).collect();
    let faces = (0..n).flat_map(|k| {
        let (a, b, back) = (k, (k + 1) % n, n + 1);
        let wood = 0x6b3f22;
        [([n, a, b], HONEY), ([n + back, b + back, a + back], wood), ([a + back, b + back, b], wood), ([a + back, b, a], wood)]
    });
    s.facets(&at, faces, on);
    s.cube(Vec3::new(0.465, 0.0, DEEP - 0.005), Vec3::new(0.350, 0.052, 0.024), on, NECK);
    s.cube(Vec3::new(0.700, 0.0, DEEP - 0.011), Vec3::new(0.130, 0.078, 0.022), on, WOOD);
    let hole: Vec<Vec3> = (0..6)
        .map(|k| {
            let (y, x) = (k as f32 / 6.0 * TAU).sin_cos();
            Vec3::new(0.105 + 0.044 * x, 0.044 * y, DEEP + 0.002)
        })
        .collect();
    s.facets(&hole, (1..5).map(|k| ([0, k, k + 1], 0x1c1512)), on);
    s.plate(Vec3::new(-0.060, 0.0, DEEP + 0.002), Vec3::X * 0.012, Vec3::Y * 0.055, on, NECK);
    s.finish()
}

/// The guitar on the chest: before the belly, its neck up to the left.
pub fn worn(l: &Looks) -> Affine3A {
    let neck = Vec3::new(0.86, 0.46, 0.10).normalize();
    let front = Vec3::new(0.0, 0.15, 1.0).reject_from_normalized(neck).normalize();
    let turn = Quat::from_mat3(&Mat3::from_cols(neck, front.cross(neck), front));
    let ahead = 0.205 + 0.13 * (l.build - 0.4).max(0.0);
    Affine3A::from_scale_rotation_translation(Vec3::splat(l.size), turn, Vec3::new(-0.07, -0.10, ahead) * l.size)
}

/// A hand on the guitar, in its frame.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub palm: Vec3,
    /// The ways the fingers and the thumb point.
    pub fingers: Vec3,
    pub thumb: Vec3,
}

const BEAT: f32 = 0.5;
/// Four beats.
const CHORD: f32 = 2.0;
/// Where the left hand holds the neck in one chord after the other.
const FRETS: [f32; 4] = [0.42, 0.50, 0.58, 0.46];

/// The left hand changes chords, the right one goes down and up over the strings.
pub fn playing(life: f32) -> [Touch; 2] {
    let (chord, u) = ((life / CHORD) as usize, (life / CHORD).fract());
    let (now, next) = (FRETS[chord % 4], FRETS[(chord + 1) % 4]);
    let fret = now + (next - now) * smooth((u - 0.88) / 0.12);
    let strum = 0.050 * (life / BEAT * TAU).cos();
    [
        Touch { palm: Vec3::new(fret, -0.010, DEEP - 0.010), fingers: Vec3::Y, thumb: Vec3::NEG_X },
        Touch { palm: Vec3::new(0.105, strum, DEEP + 0.040), fingers: Vec3::new(0.6, -0.8, 0.0), thumb: Vec3::new(0.8, 0.6, 0.0) },
    ]
}

// ---- meal ---------------------------------------------------------------------------------------------------------------

/// How far, from 0 to 1, the food and the drink are at the mouth, and the nod of chewing.
#[derive(Clone, Copy, Debug)]
pub struct Meal {
    pub bite: f32,
    pub sip: f32,
    pub chew: f32,
}
impl Meal {
    /// Two bites and a drink every nine seconds.
    pub fn at(life: f32) -> Meal {
        let p = life.rem_euclid(9.0);
        let lift = |from: f32, stays: f32| smooth((p - from) / 0.7) * (1.0 - smooth((p - from - 0.7 - stays) / 0.8));
        let chews = |from: f32| smooth((p - from) / 0.3) * (1.0 - smooth((p - from - 1.5) / 0.3));
        Meal { bite: lift(0.2, 0.35) + lift(3.4, 0.35), sip: lift(6.5, 0.8), chew: (chews(1.3) + chews(4.5)) * (life * 11.0).sin() }
    }
    /// How the cup is turned.
    pub fn tips(&self) -> Quat {
        Quat::from_rotation_x(-TIPS * self.sip)
    }
}

/// Something round from the table up: heights with their radius, and the colour of each stretch and side.
fn turned_out(rings: &[(f32, f32)], sides: usize, paint: impl Fn(usize, usize) -> u32) -> Shape {
    let mut s = Sculpt::default();
    let rings: Vec<Ring> = rings.iter().map(|&(y, r)| Ring::new(Vec3::Y * y, r, r, Skin::on(HIPS))).collect();
    let last = rings.len() - 1;
    s.tube(&rings, sides, 1.0, |i, k| Some(paint(i, k)));
    s.lid(&rings[0], sides, 1.0, false, paint(0, 0));
    s.lid(&rings[last], sides, 1.0, true, paint(last - 1, 0));
    s.finish()
}

/// Bread, with meat and leaves between.
fn burger() -> Shape {
    turned_out(&[(-0.036, 0.046), (-0.012, 0.056), (0.010, 0.059), (0.038, 0.034)], 6, |i, k| match i {
        1 => [0x5a3322, 0x6f9a4a][k % 2],
        _ => HONEY,
    })
}

/// Paper, with a white lid.
fn cup() -> Shape {
    turned_out(&[(-0.055, 0.026), (0.034, 0.034), (0.052, 0.036)], 6, |i, _| if i == 0 { 0xa8433a } else { 0xf2efe6 })
}

fn plate() -> Shape {
    turned_out(&[(0.0, 0.065), (0.014, 0.105)], 8, |_, _| 0xe9e2cf)
}
