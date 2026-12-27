//! The drawing of [`crate::deep`]: wrecks, what is strewn on the bed, things to find, fish, bubbles and shafts of light.

use crate::{
    beasts::{self, Beast, HOLE},
    deep::{Kind, Lies, Piece, Shoal, Thing, WRECKS, Wreck, any},
    gear::Gear,
    mesh::{BOARDS, GLOW, PLAIN, Paint, SHAFT, Shape, WEED},
    water::{bottom, still},
};
use glam::{Affine3A, EulerRot, IVec2, Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

mod cleft;
pub use cleft::{bottle, doors, hung};

const NO_UV: [Vec2; 4] = [Vec2::ZERO; 4];
const RUST: Paint = (0x8a4b32, PLAIN);
const DARK: Paint = (0x1f2b30, PLAIN);
const WOOD: Paint = (0x9a7a52, BOARDS);
const IRON: Paint = (0x7d868a, PLAIN);

fn turned(at: Vec3, yaw: f32, pitch: f32, roll: f32) -> Affine3A {
    Affine3A::from_rotation_translation(Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll), at)
}
/// Boxes of one colour, from corner to corner.
fn boxes(s: &mut Shape, paint: Paint, list: &[([f32; 3], [f32; 3])]) {
    for (low, high) in list {
        s.block(Vec3::from(*low), Vec3::from(*high), 0.0, paint);
    }
}

// ---- wrecks -------------------------------------------------------------------------------------------------------------

/// A wreck's own frame in the world as it is drawn.
fn standing(lies: &Lies) -> Affine3A {
    // How it leans; the solids stand upright, so this is little.
    let (pitch, roll) = match lies.what {
        Wreck::Coaster => (0.025, 0.09),
        Wreck::Plane => (0.05, -0.07),
        Wreck::Car => (0.10, 0.06),
        Wreck::Containers => (0.0, 0.0),
        Wreck::Galleon => (0.01, -0.03),
        Wreck::Freighter => (0.0, 0.012),
        Wreck::Grotto => (0.0, 0.0),
    };
    turned(lies.place(Vec3::ZERO), lies.yaw, pitch, roll)
}

pub fn wreck(lies: &Lies) -> Shape {
    let mut s = Shape::default();
    match lies.what {
        Wreck::Coaster => coaster(&mut s),
        Wreck::Plane => plane(&mut s),
        Wreck::Car => car(&mut s, any(lies.at.as_ivec2(), 1)),
        Wreck::Containers => containers(&mut s),
        Wreck::Galleon => galleon(&mut s),
        Wreck::Freighter => cleft::freighter(&mut s),
        Wreck::Grotto => cleft::grotto(&mut s),
    }
    s.moved(0, standing(lies));
    s
}

fn coaster(s: &mut Shape) {
    // From stern to bow: where, half its width, the height of its side.
    const RIBS: [(f32, f32, f32); 7] =
        [(-11.0, 2.0, 2.8), (-7.5, 2.75, 2.55), (-5.2, 2.85, 2.5), (0.0, 2.85, 2.5), (5.2, 2.8, 2.5), (8.6, 1.9, 2.95), (11.2, 0.12, 3.5)];
    let line = |(z, wide, high): (f32, f32, f32), side: f32, k: usize| {
        let (x, y) = [(0.0, 0.0), (0.72, 0.12), (1.0, 1.35), (1.03, high)][k];
        Vec3::new(x * wide * side, y, z)
    };
    for (n, pair) in RIBS.windows(2).enumerate() {
        for side in [1.0, -1.0] {
            for k in 0..3 {
                // The hole.
                if (n, k) == (3, 1) && side < 0.0 {
                    continue;
                }
                let paint = if k < 2 { RUST } else { (0x3d5d6b, PLAIN) };
                s.quad(
                    [line(pair[0], side, k), line(pair[1], side, k), line(pair[1], side, k + 1), line(pair[0], side, k + 1)],
                    NO_UV,
                    paint,
                );
            }
        }
    }
    // The hole's torn edges.
    for (i, z) in [0.0, 0.9, 2.1, 3.4, 4.3].into_iter().enumerate() {
        let (tip, x) = (0.35 + 0.3 * any(IVec2::new(i as i32, 0), 3), -2.8);
        s.quad(
            [Vec3::new(x, 1.36, z), Vec3::new(x, 1.36, z + 0.8), Vec3::new(x - 0.25, 1.36 - tip, z + 0.5), Vec3::new(x, 1.36, z + 0.4)],
            NO_UV,
            RUST,
        );
    }
    let [a, b] = [1.0, -1.0].map(|side| [0, 1, 2, 3].map(|k| line(RIBS[0], side, k)));
    for k in 0..3 {
        s.quad([a[k], b[k], b[k + 1], a[k + 1]], NO_UV, if k < 2 { RUST } else { (0x3d5d6b, PLAIN) });
    }

    let deck = (0x7d6a4e, BOARDS);
    boxes(
        s,
        deck,
        &[
            ([-2.65, 2.4, -10.9], [2.65, 2.5, -5.2]),
            ([-2.1, 2.45, 6.5], [2.1, 2.55, 8.6]),
            ([-1.1, 2.55, 8.6], [1.1, 2.7, 10.2]),
            ([1.6, 2.4, -5.2], [2.8, 2.5, 6.5]),
            ([-2.8, 2.4, -5.2], [-1.6, 2.5, 6.5]),
            ([-2.2, 0.2, -5.2], [2.2, 0.3, 6.5]),
        ],
    );
    boxes(
        s,
        RUST,
        &[
            // The ends of the hold and the frame of the hatch.
            ([-2.7, 0.0, -5.35], [2.7, 2.4, -5.2]),
            ([-2.4, 0.0, 6.5], [2.4, 2.45, 6.65]),
            ([1.5, 2.5, -5.2], [1.62, 2.8, 6.5]),
            ([-1.62, 2.5, -5.2], [-1.5, 2.8, 6.5]),
            ([-1.5, 2.5, 6.38], [1.5, 2.8, 6.5]),
        ],
    );
    for i in 0..7 {
        let z = -4.6 + 1.7 * i as f32;
        for x in [-2.75, 2.62] {
            s.block(Vec3::new(x, 0.2, z), Vec3::new(x + 0.13, 2.4, z + 0.14), 0.0, RUST);
        }
    }
    // What is left of the cargo, with the moray's hole, and a hatch board that slid in.
    boxes(s, WOOD, &[([-2.1, 0.3, -5.0], [-0.9, 1.3, -3.8]), ([0.8, 0.3, 5.0], [2.1, 1.5, 6.3])]);
    s.block(HOLE - Vec3::new(0.27, 0.27, 0.05), HOLE + Vec3::new(0.27, 0.27, 0.02), 0.0, DARK);
    let from = s.at.len();
    s.block(Vec3::new(-0.5, -0.04, -1.5), Vec3::new(0.5, 0.04, 1.5), 0.0, WOOD);
    s.moved(from, turned(Vec3::new(-0.5, 1.2, 4.6), 0.2, 0.75, 0.0));

    // The wheelhouse with its windows, the funnel, the mast, what stands of the rail.
    boxes(s, (0xb7b19c, PLAIN), &[([-1.7, 2.5, -9.8], [1.7, 4.6, -6.8])]);
    boxes(s, (0x6d4a3a, PLAIN), &[([-1.9, 4.6, -10.0], [1.9, 4.75, -6.5])]);
    let glass = |x: f32| ([x, 3.6, -6.82], [x + 0.75, 4.3, -6.76]);
    boxes(s, DARK, &[glass(-1.4), glass(-0.38), glass(0.65)]);
    boxes(
        s,
        DARK,
        &[([1.66, 3.6, -9.0], [1.73, 4.3, -7.3]), ([-1.73, 3.6, -9.0], [-1.66, 4.3, -7.9]), ([-1.73, 2.5, -7.7], [-1.66, 4.2, -7.0])],
    );
    let from = s.at.len();
    let wide = Vec2::splat(0.36);
    s.tube(8, &[(0.0, wide), (0.7, wide)], |_, _| 1.0, (0x9c4636, PLAIN));
    s.tube(8, &[(0.7, wide), (1.15, wide)], |_, _| 1.0, DARK);
    s.moved(from, Affine3A::from_translation(Vec3::new(0.0, 4.75, -9.15)));
    boxes(s, (0xa08a5e, PLAIN), &[([-0.1, 2.5, 7.25], [0.1, 6.4, 7.45]), ([-1.1, 5.5, 7.3], [1.1, 5.62, 7.4])]);
    for i in 0..6 {
        let z = -10.6 + i as f32;
        for side in [2.4, -2.4] {
            if any(IVec2::new(i, side as i32), 5) < 0.7 {
                s.block(Vec3::new(side - 0.03, 2.5, z - 0.03), Vec3::new(side + 0.03, 3.4, z + 0.03), 0.0, RUST);
            }
        }
    }
    overgrow(s, &[[1.9, 2.5, -2.0], [-1.8, 2.5, 3.0], [1.2, 2.5, -10.0], [0.6, 2.7, 8.0], [-2.2, 2.5, -8.0], [-1.2, 4.75, -7.4]]);
}

fn galleon(s: &mut Shape) {
    const HULL: Paint = (0x5f4a34, BOARDS);
    const PALE: Paint = (0x86704f, BOARDS);
    // From stern to bow: where, half its width, the height of its side.
    const RIBS: [(f32, f32, f32); 7] =
        [(-14.0, 3.75, 5.2), (-6.0, 4.0, 5.2), (-5.9, 4.0, 3.9), (1.0, 4.0, 3.9), (5.0, 4.0, 3.9), (10.0, 3.4, 4.2), (14.3, 0.15, 5.2)];
    let line = |(z, wide, high): (f32, f32, f32), side: f32, k: usize| {
        let (x, y) = [(0.86, 0.0), (0.98, 1.05), (1.0, 2.1), (0.99, high)][k];
        Vec3::new(x * wide * side, y, z)
    };
    for (n, pair) in RIBS.windows(2).enumerate() {
        for side in [1.0, -1.0] {
            for k in (0..3).filter(|k| !(n == 3 && *k < 2 && side < 0.0)) {
                let paint = if k == 1 { PALE } else { HULL };
                s.quad(
                    [line(pair[0], side, k), line(pair[1], side, k), line(pair[1], side, k + 1), line(pair[0], side, k + 1)],
                    NO_UV,
                    paint,
                );
            }
        }
    }
    let [a, b] = [1.0, -1.0].map(|side| [0, 1, 2, 3].map(|k| line(RIBS[0], side, k)));
    for k in 0..3 {
        s.quad([a[k], b[k], b[k + 1], a[k + 1]], NO_UV, HULL);
    }
    // Broken planks reach into the hole from both ends.
    for i in 0..5 {
        let (y, far) = (0.15 + 0.4 * i as f32, 0.3 + 0.7 * any(IVec2::new(i, 1), 3));
        let from = if i % 2 == 0 { ([-4.0, y, 1.0], [-3.92, y + 0.28, 1.0 + far]) } else { ([-4.0, y, 5.0 - far], [-3.92, y + 0.28, 5.0]) };
        boxes(s, HULL, &[from]);
    }
    boxes(
        s,
        PALE,
        &[
            ([-3.5, 0.2, -13.9], [3.5, 0.3, 10.4]),
            ([-3.9, 2.6, -6.0], [3.9, 2.8, 3.4]),
            ([-3.6, 2.6, 6.6], [3.6, 2.8, 10.4]),
            ([1.2, 2.6, 3.4], [3.9, 2.8, 6.6]),
            ([-3.9, 2.6, 3.4], [-1.2, 2.8, 6.6]),
            ([-2.4, 2.9, 10.0], [2.4, 3.0, 12.4]),
            ([-3.7, 5.1, -13.95], [3.7, 5.2, -6.0]),
            // The captain's table.
            ([-2.9, 0.95, -11.4], [-1.5, 1.05, -9.2]),
        ],
    );
    boxes(
        s,
        HULL,
        &[
            // The wall before the cabin with its doorway, and the one over it on deck.
            ([0.6, 0.2, -6.1], [3.9, 2.6, -5.9]),
            ([-3.9, 0.2, -6.1], [-0.6, 2.6, -5.9]),
            ([-0.6, 2.35, -6.1], [0.6, 2.6, -5.9]),
            ([-3.9, 2.8, -6.1], [3.9, 5.1, -5.95]),
            ([-3.7, 2.6, -13.9], [3.7, 2.7, -6.0]),
            ([-2.8, 0.3, -11.3], [-2.68, 0.95, -11.18]),
            ([-1.72, 0.3, -11.3], [-1.6, 0.95, -11.18]),
            ([-2.8, 0.3, -9.42], [-2.68, 0.95, -9.3]),
            ([-1.72, 0.3, -9.42], [-1.6, 0.95, -9.3]),
            // Round the hatch.
            ([1.1, 2.8, 3.3], [1.25, 3.05, 6.7]),
            ([-1.25, 2.8, 3.3], [-1.1, 3.05, 6.7]),
            ([-1.1, 2.8, 3.3], [1.1, 3.05, 3.45]),
            ([-1.1, 2.8, 6.55], [1.1, 3.05, 6.7]),
        ],
    );
    // The ship's ribs, inside.
    for i in 0..11 {
        let z = -13.0 + 2.1 * i as f32;
        for x in [3.72, -3.86] {
            if x > 0.0 || !(0.6..5.2).contains(&z) {
                s.block(Vec3::new(x, 0.2, z), Vec3::new(x + 0.14, 2.6, z + 0.2), 0.0, HULL);
            }
        }
        if i > 3 && !(3.0..6.7).contains(&z) {
            s.block(Vec3::new(-3.7, 2.45, z), Vec3::new(3.7, 2.6, z + 0.18), 0.0, HULL);
        }
    }
    // The door hangs open into the cabin, by one hinge.
    let from = s.at.len();
    boxes(s, PALE, &[([0.0, 0.0, -0.03], [1.1, 1.95, 0.03])]);
    boxes(s, IRON, &[([0.0, 0.3, -0.05], [0.7, 0.38, 0.05]), ([0.0, 1.5, -0.05], [0.7, 1.58, 0.05])]);
    s.moved(from, turned(Vec3::new(0.62, 0.32, -6.15), 1.35, 0.0, 0.06));
    // The windows of the stern, the lamp over them, the doors on deck.
    for x in [-2.6, -0.9, 0.8, 2.5] {
        boxes(s, (0xb99a4c, PLAIN), &[([x - 0.55, 3.2, -14.12], [x + 0.55, 4.4, -14.0])]);
        boxes(s, DARK, &[([x - 0.45, 3.3, -14.15], [x - 0.04, 4.3, -14.05]), ([x + 0.04, 3.3, -14.15], [x + 0.45, 4.3, -14.05])]);
    }
    boxes(s, DARK, &[([-0.55, 2.8, -5.96], [0.55, 4.7, -5.9])]);
    boxes(s, (0xb99a4c, PLAIN), &[([-0.16, 5.4, -14.3], [0.16, 5.85, -13.98]), ([-3.8, 4.7, -14.08], [3.8, 4.85, -13.98])]);
    // Masts: a stump, one that lies beside with its yard, and the bowsprit.
    let pole = |r: f32| Vec2::splat(r);
    let mast = |s: &mut Shape, long: f32, thick: f32, place: Affine3A| {
        let from = s.at.len();
        s.tube(8, &[(0.0, pole(thick)), (long, pole(thick * 0.75))], |_, _| 1.0, (0x6d563b, PLAIN));
        s.moved(from, place);
    };
    mast(s, 7.0, 0.27, turned(Vec3::new(0.0, 0.0, -1.0), 0.0, 0.0, 0.03));
    mast(s, 14.0, 0.24, turned(Vec3::new(-6.0, 0.22, -8.0), 0.0, FRAC_PI_2, 0.0));
    mast(s, 5.0, 0.12, turned(Vec3::new(-8.4, 0.2, 1.8), FRAC_PI_2 + 0.2, FRAC_PI_2, 0.0));
    mast(s, 5.5, 0.18, turned(Vec3::new(0.0, 4.4, 11.5), 0.0, 1.2, 0.0));
    // Six guns, their barrels out over the side.
    for (i, z) in [-4.2, -0.2, 7.6].into_iter().enumerate() {
        for side in [1.0, -1.0] {
            let from = s.at.len();
            let ring = |y: f32, r: f32| (y, Vec2::splat(r));
            s.tube(8, &[ring(0.0, 0.2), ring(0.9, 0.15), ring(1.55, 0.12), ring(1.6, 0.16), ring(1.7, 0.16)], |_, _| 1.0, DARK);
            s.moved(from, turned(Vec3::new(2.5 * side, 3.22, z), side * FRAC_PI_2, 1.52 + 0.05 * i as f32, 0.0));
            let (x0, x1) = if side > 0.0 { (2.35, 3.5) } else { (-3.5, -2.35) };
            boxes(s, HULL, &[([x0, 2.8, z - 0.28], [x1, 3.08, z + 0.28])]);
        }
    }
    // Casks in the hold and crates before the bow.
    for (x, y, z) in [(2.72, 0.62, -4.4), (3.32, 0.62, -4.4), (3.0, 1.02, -4.4), (2.72, 0.62, -3.1), (3.32, 0.62, -3.1)] {
        let from = s.at.len();
        s.tube(8, &[(0.0, pole(0.24)), (0.5, pole(0.31)), (1.0, pole(0.24))], |_, _| 1.0, WOOD);
        s.moved(from, turned(Vec3::new(x, y, z), 0.0, FRAC_PI_2, 0.0));
    }
    boxes(s, WOOD, &[([-3.5, 0.3, 7.0], [-2.1, 1.2, 8.1]), ([-3.4, 0.3, 8.3], [-2.0, 1.6, 9.5])]);
    // On the table: a candle that burnt down, a cup, the ship's bell on the floor.
    boxes(s, (0xb99a4c, PLAIN), &[([-2.3, 1.05, -10.4], [-2.2, 1.2, -10.3]), ([-1.9, 1.05, -9.9], [-1.8, 1.17, -9.8])]);
    boxes(s, (0xd8d2b0, PLAIN), &[([-2.7, 1.05, -10.8], [-2.45, 1.09, -10.45])]);
    overgrow(
        s,
        &[[3.0, 2.8, -2.2], [-2.4, 2.8, 1.2], [2.0, 5.2, -9.0], [-2.8, 5.2, -12.0], [0.4, 3.0, 11.2], [-6.0, 0.4, 3.0], [2.8, 2.8, 8.8]],
    );
}

fn plane(s: &mut Shape) {
    let (white, red) = ((0xd9d5c6, PLAIN), (0xb8442e, PLAIN));
    let from = s.at.len();
    // Along z once it is turned over; the second number is half its height.
    let body = [(-5.1, 0.10, 0.16), (-2.2, 0.42, 0.45), (-0.8, 0.6, 0.72), (1.3, 0.6, 0.70), (2.2, 0.46, 0.46), (2.75, 0.26, 0.26)];
    s.tube(8, &body.map(|(z, x, y)| (z, Vec2::new(x, y))), |_, _| 1.0, white);
    s.moved(from, turned(Vec3::Y * 0.75, 0.0, FRAC_PI_2, 0.0));
    // The windows: dark, a little outside of the body.
    s.taper((0.95, [-0.63, -0.6, 0.63, 1.55]), (1.42, [-0.42, -0.4, 0.42, 1.0]), DARK);
    boxes(s, red, &[([-0.05, 0.9, -5.2], [0.05, 2.2, -4.3]), ([-0.63, 0.55, -2.2], [0.63, 0.7, 1.9])]);
    boxes(s, white, &[([-1.6, 0.95, -5.1], [1.6, 1.03, -4.2]), ([-0.7, 1.4, 0.0], [5.2, 1.52, 1.45])]);
    boxes(s, red, &[([4.4, 1.39, -0.01], [5.21, 1.53, 1.46])]);
    // The other wing lies on the sand, with the strut that held it.
    let from = s.at.len();
    boxes(s, white, &[([-2.2, 0.0, -0.75], [1.4, 0.14, 0.75])]);
    boxes(s, red, &[([-2.21, -0.01, -0.76], [-1.4, 0.15, 0.76])]);
    s.moved(from, turned(Vec3::new(-3.8, 0.08, -1.85), 0.12, 0.05, 0.05));
    boxes(s, IRON, &[([2.0, 0.5, 0.5], [2.06, 1.4, 0.56]), ([-0.9, 0.0, 0.7], [-0.6, 0.45, 1.1]), ([0.6, 0.0, 0.7], [0.9, 0.45, 1.1])]);
    // A bent propeller.
    for turn in [0.5, 2.9] {
        let from = s.at.len();
        boxes(s, DARK, &[([-0.07, 0.0, 0.0], [0.07, 0.85, 0.05])]);
        s.moved(from, turned(Vec3::new(0.0, 0.75, 2.78), 0.0, -0.35, turn));
    }
    overgrow(s, &[[0.0, 1.45, -1.2], [3.6, 1.5, 0.6], [0.2, 1.0, -3.6]]);
}

fn car(s: &mut Shape, own: f32) {
    let paint = (if own < 0.5 { 0x9a5a35 } else { 0x4f6f6a }, PLAIN);
    s.taper((0.22, [-0.85, -2.1, 0.85, 2.1]), (0.85, [-0.8, -2.0, 0.8, 1.95]), paint);
    s.taper((0.85, [-0.74, -1.35, 0.74, 0.85]), (1.33, [-0.58, -0.95, 0.58, 0.35]), DARK);
    boxes(s, paint, &[([-0.6, 1.33, -0.97], [0.6, 1.39, 0.37])]);
    boxes(s, IRON, &[([-0.84, 0.3, 2.05], [0.84, 0.42, 2.16]), ([-0.84, 0.3, -2.16], [0.84, 0.42, -2.05])]);
    boxes(s, (0xd8d2b0, PLAIN), &[([0.5, 0.55, 2.0], [0.74, 0.72, 2.1]), ([-0.74, 0.55, 2.0], [-0.5, 0.72, 2.1])]);
    for (x, z) in [(0.78, 1.3), (0.78, -1.3), (-0.78, 1.3), (-0.78, -1.3)] {
        let from = s.at.len();
        s.tube(8, &[(-0.1, Vec2::splat(0.32)), (0.1, Vec2::splat(0.32))], |_, _| 1.0, DARK);
        s.moved(from, turned(Vec3::new(x, 0.3, z), 0.0, 0.0, FRAC_PI_2));
    }
    // The boot stands open.
    let from = s.at.len();
    boxes(s, paint, &[([-0.7, 0.0, -0.03], [0.7, 0.7, 0.03])]);
    s.moved(from, turned(Vec3::new(0.0, 0.84, -1.42), 0.0, -0.35, 0.0));
    overgrow(s, &[[0.4, 0.85, 1.4], [-0.3, 1.38, -0.4]]);
}

fn containers(s: &mut Shape) {
    let mut closed = |low: Vec3, high: Vec3, hex: u32| {
        s.block(low, high, 0.0, (hex, PLAIN));
        // Ribs along the long sides.
        let (size, thick) = (high - low, 0.05);
        let along = if size.x > size.z { Vec3::X } else { Vec3::Z };
        let n = (size.dot(along) / 0.75) as usize;
        for i in 0..=n {
            let at = low + along * (size.dot(along) - 0.12) * i as f32 / n as f32;
            let across = (size * (Vec3::ONE - along)).with_y(0.0);
            let out = across.normalize() * thick;
            s.block(at - out, at + along * 0.12 + across + out + Vec3::Y * (size.y + 0.02), 0.0, (hex, PLAIN));
        }
    };
    closed(Vec3::new(-5.4, 0.0, -3.0), Vec3::new(-3.0, 2.6, 3.0), 0xa04a34);
    closed(Vec3::new(-4.4, 0.0, 4.6), Vec3::new(1.6, 2.6, 7.0), 0x8f8a44);
    for (low, high) in &Wreck::Containers.boxes()[2..] {
        s.block(Vec3::from(*low), Vec3::from(*high), 0.0, (0x3f7f8c, PLAIN));
    }
    overgrow(s, &[[1.0, 2.6, -1.0], [-4.2, 2.6, 1.5], [-1.0, 2.6, 5.6], [-3.4, 2.6, -2.0]]);
}

/// Weed on a wreck.
fn overgrow(s: &mut Shape, places: &[[f32; 3]]) {
    for (i, at) in places.iter().enumerate() {
        let cell = IVec2::new(i as i32, places.len() as i32);
        blades(s, Vec3::from(*at), cell, 4, 0.5 + 0.5 * any(cell, 9), &[0x5f7d43, 0x738a3e]);
    }
}

// ---- what is strewn about -----------------------------------------------------------------------------------------------

/// Blades of weed from one root, each of two pieces.
fn blades(s: &mut Shape, at: Vec3, cell: IVec2, many: u32, high: f32, colours: &[u32; 2]) {
    for i in 0..many {
        let own = |k: u32| any(cell, 40 + 8 * i + k);
        let (sin, cos) = (own(0) * TAU).sin_cos();
        let root = at + Vec3::new(sin, 0.0, cos) * 0.28 * own(1);
        let tall = high * (0.6 + 0.4 * own(2));
        let wide = Vec3::new(cos, 0.0, -sin) * (0.05 + 0.03 * own(3));
        let lean = Vec3::new(sin, 0.0, cos) * 0.12 * tall;
        let (middle, tip) = (root + lean * 0.4 + Vec3::Y * tall * 0.55, root + lean + Vec3::Y * tall);
        let paint = (colours[(i % 2) as usize], WEED);
        let h = |y: f32| Vec2::new(0.0, y);
        let (low, half, top) = (h(0.0), h(tall * 0.55), h(tall));
        s.quad([root - wide, root + wide, middle + wide * 1.3, middle - wide * 1.3], [low, low, half, half], paint);
        s.quad([middle - wide * 1.3, middle + wide * 1.3, tip + wide * 0.3, tip - wide * 0.3], [half, half, top, top], paint);
    }
}

fn kelp(s: &mut Shape, p: &Piece, room: f32) {
    const JOINTS: u32 = 5;
    for i in 0..3 {
        let own = |k: u32| any(p.cell, 60 + 8 * i + k);
        let (sin, cos) = (own(0) * TAU).sin_cos();
        let root = p.at + Vec3::new(sin, 0.0, cos) * 0.35;
        let tall = room.min(1.8 + 3.2 * own(1));
        let step = tall / JOINTS as f32;
        let paint = ([0x7c8436, 0x66752f, 0x8d8a3a][i as usize], WEED);
        for j in 0..JOINTS {
            let (y0, y1) = (step * j as f32, step * (j + 1) as f32);
            let (a, b) = (root + Vec3::Y * y0, root + Vec3::Y * y1);
            let stem = Vec3::new(cos, 0.0, -sin) * 0.04;
            let (h0, h1) = (Vec2::new(0.0, y0), Vec2::new(0.0, y1));
            s.quad([a - stem, a + stem, b + stem, b - stem], [h0, h0, h1, h1], paint);
            // A leaf at each joint, to one side and then to the other.
            let side = Vec3::new(cos, 0.35, -sin) * if (i + j) % 2 == 0 { 0.6 } else { -0.6 };
            let side = side.with_y(0.25);
            s.quad([b - Vec3::Y * 0.09, b + side * 0.5 - Vec3::Y * 0.12, b + side, b + side * 0.5 + Vec3::Y * 0.12], [h1; 4], paint);
        }
    }
}

pub fn piece(s: &mut Shape, p: &Piece) {
    let from = s.at.len();
    let own = |k: u32| any(p.cell, 10 + k);
    let k = p.size;
    let round = |r: f32| Vec2::splat(r * k);
    let bump = |r: usize, c: usize| 0.78 + 0.4 * any(p.cell, 30 + (r * 9 + c) as u32);
    let stone = ([0x8b897e, 0x767d7a, 0x978d79][(own(0) * 3.0) as usize % 3], PLAIN);
    let lies = |pitch: f32, roll: f32, up: f32| turned(p.at + Vec3::Y * up * k, p.yaw, pitch, roll);
    let stands = lies(0.0, 0.0, 0.0);
    let place = match p.kind {
        Kind::Rock => {
            s.tube(6, &[(-0.2, round(0.5)), (0.26 * k, round(0.45)), (0.45 * k, round(0.2))], bump, stone);
            stands
        }
        Kind::Boulder => {
            s.tube(7, &[(-0.3, round(1.1)), (0.55 * k, round(1.0)), (0.98 * k, round(0.7)), (1.2 * k, round(0.25))], bump, stone);
            blades(s, Vec3::new(0.2, 1.05 * k, 0.1), p.cell, 3, 0.4, &[0x5f7d43, 0x7a6b3a]);
            stands
        }
        Kind::Weed => return blades(s, p.at, p.cell, 6, 1.0 * k, &[0x5d7a3a, 0x77853d]),
        Kind::Grass => return blades(s, p.at, p.cell, 7, 0.45 * k, &[0x5b8a52, 0x4a7348]),
        Kind::Kelp => return kelp(s, p, still(Vec2::new(p.at.x, p.at.z)).unwrap_or(0.0) - p.at.y - 1.2),
        Kind::Star => {
            let paint = ([0xd0683c, 0xb84a5a, 0xd9a441][(own(1) * 3.0) as usize % 3], PLAIN);
            for arm in 0..5 {
                let way = |turn: f32, far: f32, y: f32| {
                    let (sin, cos) = (turn * TAU / 5.0).sin_cos();
                    Vec3::new(sin * far * k, y, cos * far * k)
                };
                let a = arm as f32;
                s.quad([Vec3::Y * 0.07, way(a - 0.5, 0.08, 0.05), way(a, 0.26, 0.03), way(a + 0.5, 0.08, 0.05)], NO_UV, paint);
            }
            stands
        }
        Kind::Tyre => {
            let rings = [(0.0, round(0.34)), (0.2 * k, round(0.34)), (0.2 * k, round(0.19)), (0.03, round(0.17))];
            s.tube(9, &rings, |_, _| 1.0, (0x3a4146, PLAIN));
            lies(0.12, 0.1, 0.0)
        }
        Kind::Crate => {
            let half = 0.34 * k;
            s.block(Vec3::new(-half, -0.2, -half), Vec3::new(half, 0.5 * k, half), 0.0, WOOD);
            let edge = half + 0.03;
            for x in [-edge, edge - 0.08] {
                s.block(Vec3::new(x, -0.2, -edge), Vec3::new(x + 0.08, 0.52 * k, edge), 0.0, (0x6f5638, PLAIN));
            }
            lies(0.18, 0.12, 0.0)
        }
        Kind::Bollard => {
            s.tube(
                8,
                &[(-0.3 * k, round(0.17)), (0.2 * k, round(0.14)), (0.22 * k, round(0.24)), (0.34 * k, round(0.2))],
                |_, _| 1.0,
                RUST,
            );
            lies(1.35, 0.0, 0.14)
        }
        Kind::Drum => {
            let paint = if own(2) < 0.5 { (0x4a7896, PLAIN) } else { RUST };
            s.tube(8, &[(-0.44 * k, round(0.28)), (0.44 * k, round(0.28))], |_, _| 1.0, paint);
            for y in [-0.17, 0.13] {
                s.tube(8, &[(y * k, round(0.3)), ((y + 0.05) * k, round(0.3))], |_, _| 1.0, DARK);
            }
            lies(FRAC_PI_2 - 0.1, 0.0, 0.18)
        }
        Kind::Fan => {
            cleft::fan(s, Vec3::ZERO, p.cell, 1.3 * k);
            stands
        }
    };
    s.moved(from, place);
}

// ---- things to find -----------------------------------------------------------------------------------------------------

pub fn thing(s: &mut Shape, what: Thing, at: Vec3, yaw: f32) {
    let from = s.at.len();
    let brass = (0xd8b04a, PLAIN);
    match what {
        Thing::Bag => {
            let cloth = (0x9c4a3a, PLAIN);
            s.taper((0.0, [-0.36, -0.2, 0.36, 0.2]), (0.3, [-0.28, -0.08, 0.28, 0.08]), cloth);
            boxes(s, brass, &[([-0.2, 0.0, -0.21], [-0.14, 0.32, 0.21]), ([0.14, 0.0, -0.21], [0.2, 0.32, 0.21])]);
            boxes(s, DARK, &[([-0.12, 0.38, -0.02], [0.12, 0.42, 0.02])]);
        }
        Thing::Case => {
            boxes(s, (0xa87b4a, PLAIN), &[([-0.3, 0.0, -0.21], [0.3, 0.2, 0.21])]);
            boxes(s, brass, &[([-0.2, 0.08, 0.205], [-0.12, 0.16, 0.225]), ([0.12, 0.08, 0.205], [0.2, 0.16, 0.225])]);
            boxes(s, DARK, &[([-0.1, 0.09, 0.21], [0.1, 0.13, 0.27])]);
        }
        Thing::Crate => {
            boxes(s, (0xb89362, BOARDS), &[([-0.36, 0.0, -0.36], [0.36, 0.6, 0.36])]);
            boxes(s, (0xc8573a, PLAIN), &[([-0.38, 0.22, -0.38], [0.38, 0.36, 0.38])]);
        }
        Thing::Strongbox => {
            boxes(s, (0x56656c, PLAIN), &[([-0.34, 0.0, -0.26], [0.34, 0.5, 0.26])]);
            boxes(
                s,
                brass,
                &[
                    ([-0.36, 0.0, -0.28], [-0.28, 0.52, 0.28]),
                    ([0.28, 0.0, -0.28], [0.36, 0.52, 0.28]),
                    ([-0.06, 0.24, 0.25], [0.06, 0.36, 0.3]),
                ],
            );
        }
        Thing::Key | Thing::Book | Thing::Bales | Thing::Statue | Thing::Chest => cleft::thing(s, what),
    }
    s.moved(from, turned(at, yaw, 0.06, 0.05));
}

/// The diving tank on the pontoon.
pub fn tank() -> Shape {
    let mut s = Shape::default();
    s.tube(
        8,
        &[(-0.3, Vec2::splat(0.07)), (-0.26, Vec2::splat(0.1)), (0.24, Vec2::splat(0.1)), (0.31, Vec2::splat(0.04))],
        |_, _| 1.0,
        (0xe3b32a, PLAIN),
    );
    s.tube(6, &[(0.31, Vec2::splat(0.03)), (0.4, Vec2::splat(0.03))], |_, _| 1.0, IRON);
    s.moved(0, turned(Vec3::Y * 0.1, 0.0, FRAC_PI_2, 0.0));
    boxes(
        &mut s,
        DARK,
        &[([-0.12, 0.0, -0.14], [0.12, 0.05, -0.08]), ([-0.12, 0.0, 0.1], [0.12, 0.05, 0.16]), ([0.13, 0.0, -0.05], [0.3, 0.06, 0.12])],
    );
    s
}

/// A piece of diving gear as it hangs on its board: the board is at z 0, one stands on the side of -z, the foot is the deck.
pub fn gear(what: Gear) -> Shape {
    const RUBBER: Paint = (0x2a3135, PLAIN);
    const YELLOW: Paint = (0xe3b32a, PLAIN);
    let mut s = Shape::default();
    match what {
        Gear::Fins => {
            for x in [-0.15, 0.15] {
                let from = s.at.len();
                boxes(&mut s, YELLOW, &[([-0.11, 0.0, -0.05], [0.11, 0.42, -0.02])]);
                boxes(&mut s, RUBBER, &[([-0.07, 0.42, -0.11], [0.07, 0.68, -0.01]), ([-0.012, 0.02, -0.065], [0.012, 0.42, -0.02])]);
                s.moved(from, turned(Vec3::new(x, 0.7, 0.0), 0.0, 0.0, -x * 0.5));
            }
        }
        Gear::Lamp => {
            boxes(
                &mut s,
                YELLOW,
                &[
                    ([-0.17, 1.12, -0.16], [0.10, 1.26, -0.02]),
                    ([-0.10, 1.31, -0.11], [0.06, 1.34, -0.07]),
                    ([-0.10, 1.26, -0.11], [-0.07, 1.31, -0.07]),
                ],
            );
            boxes(&mut s, RUBBER, &[([0.10, 1.09, -0.19], [0.17, 1.29, 0.0])]);
            boxes(&mut s, (0xf2efd8, GLOW), &[([0.171, 1.12, -0.16], [0.18, 1.26, -0.03])]);
        }
        Gear::Suit => {
            boxes(
                &mut s,
                RUBBER,
                &[
                    ([-0.19, 0.92, -0.14], [0.19, 1.50, -0.03]),
                    ([-0.18, 0.22, -0.13], [-0.02, 0.92, -0.03]),
                    ([0.02, 0.22, -0.13], [0.18, 0.92, -0.03]),
                    ([-0.30, 0.95, -0.12], [-0.20, 1.48, -0.04]),
                    ([0.20, 0.95, -0.12], [0.30, 1.48, -0.04]),
                    ([-0.02, 1.50, -0.08], [0.02, 1.62, -0.04]),
                ],
            );
            boxes(&mut s, YELLOW, &[([-0.195, 1.22, -0.145], [0.195, 1.28, -0.025]), ([-0.012, 0.95, -0.15], [0.012, 1.22, -0.14])]);
        }
        Gear::Twins => {
            for x in [-0.12, 0.12] {
                let from = s.at.len();
                let ring = |y: f32, r: f32| (y, Vec2::splat(r));
                s.tube(8, &[ring(0.45, 0.09), ring(0.50, 0.11), ring(1.10, 0.11), ring(1.18, 0.05)], |_, _| 1.0, YELLOW);
                s.tube(6, &[ring(1.18, 0.03), ring(1.26, 0.03)], |_, _| 1.0, IRON);
                s.moved(from, turned(Vec3::new(x, 0.0, -0.14), 0.0, 0.0, 0.0));
            }
            boxes(
                &mut s,
                RUBBER,
                &[
                    ([-0.25, 0.62, -0.26], [0.25, 0.68, -0.02]),
                    ([-0.25, 0.94, -0.26], [0.25, 1.0, -0.02]),
                    ([-0.14, 1.22, -0.16], [0.14, 1.25, -0.12]),
                ],
            );
        }
        Gear::Sounder => {
            // A box with a round screen, its cable and what goes under the keel.
            boxes(&mut s, IRON, &[([-0.2, 0.95, -0.2], [0.2, 1.4, -0.02])]);
            boxes(&mut s, (0x3fd08a, GLOW), &[([-0.13, 1.08, -0.21], [0.13, 1.33, -0.2])]);
            boxes(&mut s, RUBBER, &[([-0.13, 1.19, -0.215], [0.02, 1.21, -0.21]), ([0.02, 1.12, -0.215], [0.13, 1.14, -0.21])]);
            boxes(&mut s, YELLOW, &[([-0.16, 0.99, -0.22], [-0.1, 1.04, -0.2]), ([-0.03, 0.99, -0.22], [0.03, 1.04, -0.2])]);
            boxes(&mut s, RUBBER, &[([-0.02, 0.6, -0.1], [0.02, 0.95, -0.06]), ([-0.1, 0.45, -0.17], [0.1, 0.6, -0.02])]);
        }
    }
    s
}

/// A star that comes and goes, turned to the camera.
pub fn glint(s: &mut Shape, at: Vec3, eye: Vec3, now: f64) {
    let beat = ((now * 0.8 + at.x as f64 * 0.37).fract() as f32 * TAU).sin();
    if beat < 0.2 {
        return;
    }
    let side = (at - eye).cross(Vec3::Y).normalize_or(Vec3::X);
    let size = 0.22 * beat;
    for (long, thin) in [(side * size, Vec3::Y * 0.025), (Vec3::Y * size, side * 0.025)] {
        s.quad([at - long, at - thin, at + long, at + thin], NO_UV, (0xfff0b8, GLOW));
    }
}

/// Bubbles that rise from a place to the surface.
pub fn bubbles(s: &mut Shape, at: Vec3, level: f32, eye: Vec3, now: f64) {
    const MANY: i32 = 9;
    let deep = level - at.y;
    for i in 0..MANY {
        let own = any(IVec2::new(i, at.x as i32), 50);
        let part = ((now / (deep as f64 / 1.1 + 1.0) + i as f64 / MANY as f64 + own as f64 * 0.08).fract()) as f32;
        let wave = (now * 2.0 % TAU as f64) as f32 + own * TAU;
        let q = at + Vec3::new(wave.sin() * 0.12, part * deep, wave.cos() * 0.12);
        bubble(s, q, 0.03 + 0.04 * own + 0.03 * part, eye);
    }
}

pub fn bubble(s: &mut Shape, at: Vec3, r: f32, eye: Vec3) {
    let side = (at - eye).cross(Vec3::Y).normalize_or(Vec3::X) * r;
    s.quad([at - side, at - Vec3::Y * r, at + side, at + Vec3::Y * r], NO_UV, (0xb8dcdc, GLOW));
}

// ---- animals ------------------------------------------------------------------------------------------------------------

/// The turn that brings z to `way`, at a place.
fn along(at: Vec3, way: Vec3) -> Affine3A {
    turned(at, way.x.atan2(way.z), -way.y.clamp(-1.0, 1.0).asin(), 0.0)
}

pub fn beast(s: &mut Shape, b: &Beast, now: f64) {
    match b.kind {
        beasts::Kind::Moray => moray(s, b, now),
        beasts::Kind::Shark => shark(s, b, now),
    }
}

/// Its tail stays in the hole; the more it is annoyed the wider it gapes.
fn moray(s: &mut Shape, b: &Beast, now: f64) {
    let hole = WRECKS[0].place(HOLE);
    let long = b.at.distance(hole);
    if WRECKS[0].local(b.at).z < HOLE.z {
        return;
    }
    let (back, belly) = ((0x8a7a34, PLAIN), (0xb9a55a, PLAIN));
    let from = s.at.len();
    let time = (now * 1.7 % TAU as f64) as f32;
    const PARTS: usize = 6;
    let joint = |k: usize| {
        let part = k as f32 / PARTS as f32;
        // Still at both ends.
        let sway = (time + part * 5.0).sin() * 0.10 * (part * (1.0 - part) * 4.0) * long.min(1.0);
        (Vec3::new(sway, 0.3 * sway, -part * long - 0.12), 0.075 + 0.035 * part)
    };
    for k in 0..PARTS {
        let ((a, ra), (b, rb)) = (joint(k), joint(k + 1));
        let round =
            |at: Vec3, r: f32, i: usize| at + Vec3::new([1.0, 0.0, -1.0, 0.0][i % 4] * r * 0.7, [0.0, 1.0, 0.0, -1.0][i % 4] * r, 0.0);
        for i in 0..4 {
            s.quad([round(a, ra, i), round(a, ra, i + 1), round(b, rb, i + 1), round(b, rb, i)], NO_UV, if i < 2 { back } else { belly });
        }
        // The fin along its back.
        let fin = Vec3::Y * 0.05;
        s.quad([a + Vec3::Y * ra, b + Vec3::Y * rb, b + Vec3::Y * rb + fin, a + Vec3::Y * ra + fin], NO_UV, (0x5c5226, PLAIN));
    }
    let gape = 0.10 + 0.07 * time.sin() + 0.45 * b.anger.min(1.0);
    for (up, paint) in [(1.0, back), (-1.0, belly)] {
        let jaw = s.at.len();
        s.taper((0.0, [-0.055, -0.26, 0.055, 0.0]), (0.065, [-0.035, -0.26, 0.035, -0.07]), paint);
        s.block(Vec3::new(-0.045, -0.004, -0.24), Vec3::new(0.045, 0.004, -0.015), 0.0, (0xd9b9a0, PLAIN));
        if up > 0.0 {
            for x in [-0.05, 0.036] {
                s.block(Vec3::new(x, 0.035, -0.13), Vec3::new(x + 0.014, 0.055, -0.105), 0.0, (0xf2efdc, PLAIN));
            }
        }
        let place = Affine3A::from_translation(Vec3::Z * -0.24) * Affine3A::from_rotation_x(-0.6 * gape * up);
        let flip = Affine3A::from_scale(Vec3::new(1.0, up, 1.0));
        s.moved(jaw, place * flip * Affine3A::from_translation(Vec3::Z * 0.24));
    }
    s.moved(from, along(b.at, (b.at - hole).normalize_or(b.way)));
}

/// Nearly three metres of it, grey above and pale below.
fn shark(s: &mut Shape, b: &Beast, now: f64) {
    let (grey, dark) = ((0x6c7f88, PLAIN), (0x55666f, PLAIN));
    let from = s.at.len();
    // From the tail to the snout: where, half its width, half its height.
    let body = [(-2.7, 0.03, 0.06), (-2.1, 0.10, 0.14), (-1.4, 0.23, 0.27), (-0.8, 0.27, 0.30), (-0.3, 0.18, 0.17), (0.0, 0.05, 0.04)];
    s.tube(8, &body.map(|(z, x, y)| (z, Vec2::new(x, y))), |_, _| 1.0, grey);
    s.moved(from, turned(Vec3::ZERO, 0.0, FRAC_PI_2, 0.0));
    for (n, c) in s.normal[from..].iter().zip(&mut s.colour[from..]) {
        if n[1] < -50 {
            [c[0], c[1], c[2]] = [0xcb, 0xd4, 0xd2];
        }
    }
    let fin = |s: &mut Shape, paint: Paint, c: [[f32; 3]; 4]| s.quad(c.map(Vec3::from), NO_UV, paint);
    fin(s, dark, [[0.0, 0.24, -0.85], [0.0, 0.24, -1.35], [0.0, 0.60, -1.45], [0.0, 0.62, -1.30]]);
    fin(s, dark, [[0.0, 0.10, -2.55], [0.0, -0.06, -2.7], [0.0, 0.52, -3.2], [0.0, 0.55, -3.05]]);
    fin(s, dark, [[0.0, 0.02, -2.55], [0.0, -0.06, -2.6], [0.0, -0.36, -2.95], [0.0, -0.30, -2.75]]);
    for side in [1.0, -1.0] {
        fin(s, dark, [[0.2 * side, -0.08, -0.7], [0.2 * side, -0.10, -1.1], [0.78 * side, -0.24, -1.4], [0.74 * side, -0.22, -1.2]]);
        fin(s, dark, [[0.08 * side, -0.10, -1.95], [0.06 * side, -0.10, -2.15], [0.26 * side, -0.20, -2.3], [0.24 * side, -0.19, -2.18]]);
        let eye = Vec3::new(0.165 * side, 0.04, -0.34);
        s.block(eye - 0.02, eye + 0.02, 0.0, (0x14181a, PLAIN));
        s.block(Vec3::new(0.14 * side - 0.05, -0.10, -0.34), Vec3::new(0.14 * side + 0.02, -0.085, -0.16), 0.0, (0x2f3a40, PLAIN));
        for gill in 0..3 {
            let z = -0.52 - 0.08 * gill as f32;
            fin(
                s,
                (0x46555d, PLAIN),
                [[0.245 * side, -0.06, z], [0.245 * side, -0.06, z - 0.02], [0.25 * side, 0.10, z - 0.04], [0.25 * side, 0.10, z - 0.02]],
            );
        }
    }
    // The tail beats, the head hardly moves.
    let time = (now * 2.4 % TAU as f64) as f32;
    for at in &mut s.at[from..] {
        let back = (-at[2] / 2.7).max(0.0);
        at[0] += 0.22 * back * back * (time + back * 2.0).sin();
    }
    s.moved(from, along(b.at, b.way));
}

pub fn shoal(s: &mut Shape, shoal: &Shoal, now: f64) {
    let kind = (any(shoal.cell, 30) * 4.0) as usize % 4;
    let (back, belly) = [(0xb4c4c8, 0xe2e8e4), (0xe09a35, 0xf0c860), (0x5f8fb0, 0xc4d8dc), (0xc8705a, 0xe8b8a0)][kind];
    let size = 0.12 + 0.07 * any(shoal.cell, 31);
    for k in 0..crate::deep::FISH {
        let (at, way) = shoal.fish(k, now);
        let beat = ((now * 9.0 % TAU as f64) as f32 + k as f32).sin() * (0.6 + shoal.fright);
        let side = way.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = Vec3::Y * size * 0.5;
        let (nose, end) = (at + way * size, at - way * size * 0.8);
        let tail = end - way * size * 0.6 + side * beat * size * 0.5;
        s.quad([nose, at + up, end, at], NO_UV, (back, PLAIN));
        s.quad([nose, at, end, at - up], NO_UV, (belly, PLAIN));
        s.quad([end, tail + up * 0.8, tail, tail - up * 0.8], NO_UV, (back, PLAIN));
    }
}

/// Light falls through the water in slanting shafts that stay where they are. `sun` points to the sun.
pub fn shafts(s: &mut Shape, eye: Vec3, sun: Vec3) {
    const GRID: f32 = 5.0;
    let lean = -sun / sun.y.max(0.45);
    let here = (Vec2::new(eye.x, eye.z) / GRID).floor().as_ivec2();
    for j in -3..=3 {
        for i in -3..=3 {
            let cell = here + IVec2::new(i, j);
            if any(cell, 70) > 0.45 {
                continue;
            }
            let p = (cell.as_vec2() + Vec2::new(any(cell, 71), any(cell, 72))) * GRID;
            let Some(level) = still(p) else { continue };
            let long = (level - bottom(p)).min(3.5 + 6.0 * any(cell, 73));
            if long < 0.3 {
                continue;
            }
            let top = Vec3::new(p.x, level - 0.15, p.y);
            let foot = top + lean * long;
            let side = (top - eye).cross(Vec3::Y).normalize_or(Vec3::X) * (0.25 + 0.5 * any(cell, 74));
            let uv = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
            s.quad([top - side, top + side, foot + side * 1.5, foot - side * 1.5], uv, (0xffffff, SHAFT));
        }
    }
}
