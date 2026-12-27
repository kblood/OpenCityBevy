//! The drawing of [`crate::cleft`]: the freighter, its doors, the grotto, the corals of the cleft and the bottles.

use super::*;
use crate::cleft::{DOORS, Door, FREIGHTER_BOXES, GROTTO_BOXES};

const PLATE: Paint = (0x34444c, PLAIN);
const KEEL: Paint = (0x7a3f2c, PLAIN);
const DECK: Paint = (0x5d5a4a, PLAIN);
const CREAM: Paint = (0xb9b295, PLAIN);
const BRASS: Paint = (0xd8b04a, PLAIN);

pub(super) fn freighter(s: &mut Shape) {
    // The first eight are the hull, which has a better shape than its solids.
    for (k, b) in FREIGHTER_BOXES.iter().enumerate().skip(8) {
        let paint = match k {
            8..=11 => DECK,
            12 => (0x4a5a48, PLAIN),
            13..=18 => RUST,
            19 | 20 => IRON,
            21..=26 | 31 => CREAM,
            27 => (0x6d4a3a, PLAIN),
            28 => (0x5c6f78, PLAIN),
            29 => (0x86704f, BOARDS),
            30 => (0x56656c, PLAIN),
            32 => (0x9c4636, PLAIN),
            33 | 34 => (0xa08a5e, PLAIN),
            35 | 36 | 44 => DARK,
            _ => WOOD,
        };
        boxes(s, paint, &[*b]);
    }
    boxes(s, (0x4c4a3c, BOARDS), &[([-4.3, 0.2, -24.0], [4.3, 0.3, 18.0])]);
    // The sides: red under the old waterline, dark over it, and the hole at the fore hold.
    for (x0, x1) in [(4.3, 4.6), (-4.6, -4.3)] {
        let whole = x0 > 0.0;
        for (z0, z1) in [(-24.0, 9.0), (9.0, 14.0), (14.0, 18.0)] {
            if whole || z0 != 9.0 {
                boxes(s, KEEL, &[([x0, 0.0, z0], [x1, 2.2, z1])]);
                boxes(s, PLATE, &[([x0, 2.2, z0], [x1, 5.2, z1])]);
            } else {
                boxes(s, PLATE, &[([x0, 3.4, z0], [x1, 5.2, z1])]);
            }
        }
        // Frames inside.
        for i in 0..13 {
            let z = -23.0 + 3.2 * i as f32;
            if whole || !(8.8..14.0).contains(&z) {
                let x = if whole { 4.15 } else { -4.3 };
                boxes(s, RUST, &[([x, 0.3, z], [x + 0.15, 4.9, z + 0.18])]);
            }
        }
    }
    // Torn plates hang round the hole.
    for i in 0..7 {
        let own = |k: u32| any(IVec2::new(i, 3), k);
        let (z, long) = (9.0 + 0.72 * i as f32, 0.3 + 0.7 * own(3));
        let (a, b) = (Vec3::new(-4.45, 3.42, z), Vec3::new(-4.45, 3.42, z + 0.66));
        let tip = Vec3::new(-4.5 - 0.6 * own(4), 3.4 - long, z + 0.3);
        s.quad([a, b, tip, tip], NO_UV, PLATE);
        s.quad([b, a, tip, tip], NO_UV, RUST);
    }
    // Bow and stern: where along the ship, half its width at the bed and on deck, how high.
    let ends: [&[(f32, f32, f32, f32)]; 2] = [
        &[(18.0, 4.4, 4.6, 5.2), (22.0, 2.6, 3.9, 5.8), (26.4, 0.1, 0.5, 6.7)],
        &[(-24.0, 4.4, 4.6, 5.2), (-26.4, 3.0, 4.4, 5.5), (-28.4, 1.2, 3.5, 5.9)],
    ];
    for ribs in ends {
        for pair in ribs.windows(2) {
            let line = |(z, foot, wide, high): (f32, f32, f32, f32), side: f32| {
                let middle = foot + (wide - foot) * 0.5;
                [Vec3::new(foot * side, 0.0, z), Vec3::new(middle * side, 2.2, z), Vec3::new(wide * side, high, z)]
            };
            for side in [1.0, -1.0] {
                let (a, b) = (line(pair[0], side), line(pair[1], side));
                s.quad([a[0], b[0], b[1], a[1]], NO_UV, KEEL);
                s.quad([a[1], b[1], b[2], a[2]], NO_UV, PLATE);
            }
            let (a, b) = (line(pair[0], 1.0)[2], line(pair[1], 1.0)[2]);
            let across = Vec3::new(-1.0, 1.0, 1.0);
            s.quad([a, b, b * across, a * across], NO_UV, DECK);
        }
        let (z, foot, wide, high) = ribs[2];
        let corner = |x: f32, y: f32| Vec3::new(x, y, z);
        s.quad([corner(-foot, 0.0), corner(foot, 0.0), corner(wide, high), corner(-wide, high)], NO_UV, PLATE);
    }
    boxes(s, DARK, &[([3.0, 3.6, 21.4], [3.6, 4.4, 22.0]), ([-3.6, 3.6, 21.4], [-3.0, 4.4, 22.0])]);

    // Round the open hatch, with one of its boards still across it.
    boxes(
        s,
        RUST,
        &[
            ([2.0, 5.2, 6.9], [2.12, 5.6, 14.1]),
            ([-2.12, 5.2, 6.9], [-2.0, 5.6, 14.1]),
            ([-2.0, 5.2, 6.9], [2.0, 5.6, 7.0]),
            ([-2.0, 5.2, 14.0], [2.0, 5.6, 14.1]),
        ],
    );
    let from = s.at.len();
    boxes(s, WOOD, &[([-2.6, -0.05, -0.5], [2.6, 0.05, 0.5])]);
    s.moved(from, turned(Vec3::new(0.3, 5.35, 13.1), 0.12, 0.0, 0.16));

    // The cabin's portholes and the bridge's windows; inside, a lamp, a chair that floated up, the ladder that is no use now.
    for z in [-20.8, -18.0, -15.2] {
        for (x0, x1) in [(3.69, 3.74), (-3.74, -3.69)] {
            boxes(s, BRASS, &[([x0, 6.3, z - 0.3], [x1, 6.9, z + 0.3])]);
            let out = if x0 > 0.0 { 0.02 } else { -0.02 };
            boxes(s, DARK, &[([x0 + out, 6.37, z - 0.22], [x1 + out, 6.83, z + 0.22])]);
        }
    }
    for i in 0..4 {
        let x = -2.3 + 1.2 * i as f32;
        boxes(s, DARK, &[([x, 9.1, -13.02], [x + 0.95, 9.9, -12.96])]);
    }
    for (x0, x1) in [(2.58, 2.64), (-2.64, -2.58)] {
        boxes(s, DARK, &[([x0, 9.1, -17.6], [x1, 9.9, -13.8])]);
    }
    boxes(s, (0x6d4a3a, PLAIN), &[([-2.9, 10.4, -19.3], [2.9, 10.55, -12.6])]);
    boxes(s, (0xd8d2b0, PLAIN), &[([-0.83, 9.9, -22.63], [0.83, 10.5, -20.77])]);
    boxes(s, BRASS, &[([2.0, 6.0, -19.6], [2.2, 6.35, -19.4])]);
    let from = s.at.len();
    boxes(s, WOOD, &[([-0.22, 0.0, -0.22], [0.22, 0.05, 0.22]), ([-0.22, 0.05, -0.22], [0.22, 0.5, -0.17])]);
    s.moved(from, turned(Vec3::new(0.6, 7.6, -15.0), 0.7, 2.4, 0.5));

    // Pipes and wheels in the engine room, a hanging lamp in the hold.
    for (x, y) in [(-0.8, 2.5), (0.0, 2.9), (0.8, 2.5)] {
        boxes(s, (0x8d6b3a, PLAIN), &[([x - 0.08, y, -23.8], [x + 0.08, y + 0.16, -11.0])]);
    }
    for i in 0..4 {
        let z = -19.6 + 1.5 * i as f32;
        boxes(s, DARK, &[([-0.4, 2.3, z], [0.4, 2.75, z + 0.7])]);
        let from = s.at.len();
        s.tube(8, &[(0.0, Vec2::splat(0.28)), (0.06, Vec2::splat(0.28))], |_, _| 1.0, KEEL);
        s.moved(from, turned(Vec3::new(1.24, 1.3, z + 0.3), 0.0, 0.0, -FRAC_PI_2));
    }
    // Derricks: one still up, one across the rail.
    let boom = |s: &mut Shape, long: f32, place: Affine3A| {
        let from = s.at.len();
        s.tube(6, &[(0.0, Vec2::splat(0.12)), (long, Vec2::splat(0.08))], |_, _| 1.0, (0xa08a5e, PLAIN));
        s.moved(from, place);
    };
    boom(s, 8.0, turned(Vec3::new(0.0, 6.2, 5.1), 0.35, 0.85, 0.0));
    boom(s, 8.0, turned(Vec3::new(0.0, 6.0, 4.4), 2.3, 1.62, 0.0));
    for i in 0..16 {
        let z = -11.0 + 1.9 * i as f32;
        for side in [4.4, -4.4] {
            if any(IVec2::new(i, side as i32), 6) < 0.66 {
                boxes(s, RUST, &[([side - 0.03, 5.2, z - 0.03], [side + 0.03, 6.1, z + 0.03])]);
                boxes(s, RUST, &[([side - 0.02, 6.06, z], [side + 0.02, 6.1, z + 1.3])]);
            }
        }
    }
    // Crates and casks that rolled to the side.
    for (i, (x, z)) in [(3.6, -7.0), (2.9, -6.2), (-3.7, 5.0), (3.8, 9.0)].into_iter().enumerate() {
        let from = s.at.len();
        let ring = |y: f32, r: f32| (y, Vec2::splat(r));
        s.tube(8, &[ring(0.0, 0.27), ring(0.45, 0.32), ring(0.9, 0.27)], |_, _| 1.0, if i % 2 == 0 { RUST } else { (0x3f7f8c, PLAIN) });
        s.moved(from, turned(Vec3::new(x, 0.62, z), i as f32 * 1.1, FRAC_PI_2, 0.0));
    }
    overgrow(
        s,
        &[
            [3.0, 5.2, -9.0],
            [-3.4, 5.2, 1.0],
            [1.4, 5.7, -3.0],
            [-1.6, 8.2, -20.0],
            [2.0, 10.5, -15.0],
            [0.6, 5.8, 20.5],
            [-3.0, 5.2, 16.0],
            [3.2, 5.2, 11.0],
        ],
    );
    for (i, at) in [[3.9, 5.2, -4.0], [-4.0, 5.2, 6.4], [-2.0, 8.2, -13.4], [0.8, 5.5, 23.4], [2.9, 5.2, 15.8]].into_iter().enumerate() {
        fan(s, Vec3::from(at), IVec2::new(i as i32, 77), 0.8);
    }
}

/// A door by its hinge, closed; it is turned about y to open.
pub fn door(d: &Door) -> Shape {
    let mut s = Shape::default();
    let size = Vec3::from(d.leaf.1) - Vec3::from(d.leaf.0);
    let paint = if d.key.is_some() { (0x8c3a2c, PLAIN) } else { (0x5f7078, PLAIN) };
    let half = size.z / 2.0;
    boxes(&mut s, paint, &[([-size.x, 0.0, -half], [0.0, size.y, half])]);
    // Its rim, the wheel in the middle and what is left of the paint.
    for (x, y) in [(-size.x + 0.08, 0.15), (-0.2, 0.15)] {
        boxes(&mut s, RUST, &[([x, y, -half - 0.03], [x + 0.1, size.y - 0.15, half + 0.03])]);
    }
    for z in [-half - 0.09, half + 0.03] {
        let (x, y) = (-size.x / 2.0, size.y * 0.52);
        boxes(
            &mut s,
            BRASS,
            &[
                ([x - 0.24, y - 0.03, z], [x + 0.24, y + 0.03, z + 0.06]),
                ([x - 0.03, y - 0.24, z], [x + 0.03, y + 0.24, z + 0.06]),
                ([x - 0.07, y - 0.07, z - 0.02], [x + 0.07, y + 0.07, z + 0.08]),
            ],
        );
    }
    s
}
/// Where its hinge is in the world, `open` from 0 to 1.
pub fn hung(d: &Door, open: f32) -> Affine3A {
    let (low, high) = (Vec3::from(d.leaf.0), Vec3::from(d.leaf.1));
    let hinge = Vec3::new(high.x, low.y, (low.z + high.z) / 2.0);
    standing(&WRECKS[d.wreck]) * turned(hinge, 1.75 * open, 0.0, 0.0)
}
pub fn doors() -> [Shape; DOORS.len()] {
    DOORS.each_ref().map(door)
}

pub(super) fn grotto(s: &mut Shape) {
    const ROCK: Paint = (0x6d6758, PLAIN);
    for (k, b) in GROTTO_BOXES.iter().enumerate() {
        boxes(s, if k == 6 { (0x8f8a78, PLAIN) } else { ROCK }, &[*b]);
    }
    // Stones against it from outside and on top, so that it is a part of the wall.
    let bump = |i: usize| move |r: usize, c: usize| 0.8 + 0.35 * any(IVec2::new(i as i32, 11), (r * 9 + c) as u32);
    let stone = |s: &mut Shape, i: usize, x: f32, y: f32, z: f32, size: f32, flat: f32| {
        let from = s.at.len();
        let ring = |up: f32, r: f32| (up * size * flat, Vec2::splat(r * size));
        let paint = ([0x77705f, 0x676152, 0x827a66][i % 3], PLAIN);
        s.tube(7, &[ring(-0.5, 1.0), ring(0.25, 0.95), ring(0.75, 0.62), ring(1.0, 0.2)], bump(i), paint);
        s.moved(from, turned(Vec3::new(x, y, z), i as f32 * 1.7, 0.0, 0.0));
    };
    for i in 0..6 {
        let z = -7.0 + 2.8 * i as f32;
        stone(s, i, 5.2, 0.4, z, 1.7 + 0.5 * any(IVec2::new(i as i32, 1), 5), 1.5);
        stone(s, i + 6, -5.2, 0.6, z, 1.8 + 0.4 * any(IVec2::new(i as i32, 2), 5), 1.7);
        stone(s, i + 12, if i % 2 == 0 { 2.2 } else { -2.4 }, 5.0, z * 0.85, 2.2, 0.5);
    }
    for (i, x) in [-3.0, 0.2, 3.2].into_iter().enumerate() {
        stone(s, i + 20, x, 0.4, -8.2, 1.9, 1.6);
    }
    stone(s, 24, -1.6, 0.3, 8.2, 1.7, 1.7);
    stone(s, 25, 4.6, 0.2, 8.4, 1.2, 1.4);
    // Points of stone from the roof, and what glows on the walls and shows the way in.
    for i in 0..14 {
        let own = |k: u32| any(IVec2::new(i, 31), k);
        let (x, z) = if i < 5 { (2.0 + 1.0 * own(1), -5.0 + 2.6 * i as f32) } else { (-3.0 + 3.0 * own(1), -5.6 + 11.0 * own(2)) };
        let from = s.at.len();
        let long = 0.3 + 0.6 * own(3);
        s.tube(5, &[(-long, Vec2::splat(0.02)), (0.05, Vec2::splat(0.16))], |_, _| 1.0, (0x8a8270, PLAIN));
        s.moved(from, turned(Vec3::new(x, 3.4, z), 0.0, 0.0, 0.0));
    }
    for i in 0..26 {
        let own = |k: u32| any(IVec2::new(i, 37), k);
        let y = 0.5 + 2.4 * own(1);
        let at = match i % 4 {
            0 => Vec3::new(3.38, y, -5.0 + 12.0 * own(2)),
            1 => Vec3::new(1.62, y, -3.0 + 10.0 * own(2)),
            2 => Vec3::new(-3.58, y, -6.0 + 12.0 * own(2)),
            _ => Vec3::new(-3.0 + 6.0 * own(2), y, -6.38),
        };
        let size = 0.03 + 0.05 * own(3);
        let paint = ([0x5fe0d0, 0x6fb8ff, 0xa8f0a0][i as usize % 3], GLOW);
        s.block(at - size, at + size, 0.0, paint);
    }
    // Flowers before the statue, not old.
    for i in 0..5 {
        let at = Vec3::new(-2.0 + 0.2 * i as f32, 0.8, 4.12);
        boxes(s, (0x4f7a3a, PLAIN), &[((at - Vec3::new(0.01, 0.0, 0.01)).to_array(), (at + Vec3::new(0.01, 0.16, 0.01)).to_array())]);
        let paint = ([0xe86a8a, 0xf0c85a, 0xe8e4d8][i % 3], PLAIN);
        s.block(at + Vec3::new(-0.04, 0.15, -0.04), at + Vec3::new(0.04, 0.22, 0.04), 0.0, paint);
    }
    for (i, at) in [[3.0, 0.1, 7.6], [1.9, 0.1, 7.9], [-3.0, 0.1, 2.2], [0.1, 0.1, -5.6]].into_iter().enumerate() {
        fan(s, Vec3::from(at), IVec2::new(i as i32, 78), 0.7);
    }
}

/// A coral like an open hand, its finger tips alight.
pub(super) fn fan(s: &mut Shape, at: Vec3, cell: IVec2, size: f32) {
    let own = |k: u32| any(cell, 110 + k);
    let (sin, cos) = (own(0) * TAU).sin_cos();
    let side = Vec3::new(cos, 0.0, -sin);
    let paint = [0xc4553f, 0xb04a86, 0xd0893a][(own(1) * 3.0) as usize % 3];
    let tall = size * (0.7 + 0.5 * own(2));
    for i in 0..5 {
        let turn = -0.9 + 0.45 * i as f32;
        let way = side * turn.sin() + Vec3::Y * turn.cos();
        let tip = at + way * tall * (0.8 + 0.3 * own(3 + i));
        let wide = way.cross(side.cross(Vec3::Y)).normalize_or(side) * 0.07 * size;
        s.quad([at - wide * 0.6, at + wide * 0.6, tip + wide, tip - wide], NO_UV, (paint, PLAIN));
        s.block(tip - 0.025, tip + 0.025, 0.0, (0xffc890, GLOW));
    }
}

/// A bottle that floats on its side, a paper in it. `at` is on the water.
pub fn bottle(s: &mut Shape, at: Vec3, now: f64) {
    let from = s.at.len();
    let ring = |y: f32, r: f32| (y, Vec2::splat(r));
    let glass = (0x4f9a68, PLAIN);
    s.tube(8, &[ring(-0.16, 0.05), ring(0.06, 0.05), ring(0.12, 0.02), ring(0.18, 0.02)], |_, _| 1.0, glass);
    s.tube(6, &[ring(0.17, 0.024), ring(0.22, 0.024)], |_, _| 1.0, WOOD);
    boxes(s, (0xf0e6c4, PLAIN), &[([-0.053, -0.12, -0.03], [0.053, 0.05, 0.03])]);
    let rocks = (now * 1.7 % TAU as f64) as f32;
    s.moved(from, turned(at + Vec3::Y * 0.02, 0.6 + 0.3 * (rocks * 0.5).sin(), 0.0, 1.25 + 0.2 * rocks.sin()));
}

/// The things to find that only lie here.
pub(super) fn thing(s: &mut Shape, what: Thing) {
    match what {
        Thing::Key => {
            boxes(
                s,
                BRASS,
                &[
                    ([-0.03, 0.02, -0.14], [0.03, 0.05, 0.12]),
                    ([-0.1, 0.02, 0.1], [0.1, 0.05, 0.24]),
                    ([0.03, 0.02, -0.14], [0.1, 0.05, -0.06]),
                ],
            );
            boxes(s, (0xc8573a, PLAIN), &[([-0.09, 0.0, 0.24], [0.09, 0.03, 0.44])]);
        }
        Thing::Book => {
            boxes(s, (0x2f4f6a, PLAIN), &[([-0.19, 0.0, -0.14], [0.19, 0.02, 0.14]), ([-0.19, 0.08, -0.14], [0.19, 0.1, 0.14])]);
            boxes(s, (0xe4dcc0, PLAIN), &[([-0.17, 0.02, -0.13], [0.18, 0.08, 0.13])]);
        }
        Thing::Bales => {
            let cloth = (0x4c6b52, PLAIN);
            boxes(
                s,
                cloth,
                &[([-0.5, 0.0, -0.3], [-0.02, 0.4, 0.3]), ([0.02, 0.0, -0.3], [0.5, 0.4, 0.3]), ([-0.25, 0.4, -0.28], [0.25, 0.78, 0.28])],
            );
            boxes(s, (0xd8d2b0, PLAIN), &[([-0.51, 0.17, -0.31], [0.51, 0.22, 0.31]), ([-0.26, 0.56, -0.29], [0.26, 0.61, 0.29])]);
        }
        Thing::Statue => {
            s.taper((0.0, [-0.17, -0.13, 0.17, 0.13]), (0.62, [-0.1, -0.08, 0.1, 0.08]), BRASS);
            boxes(s, BRASS, &[([-0.07, 0.62, -0.07], [0.07, 0.8, 0.07]), ([-0.16, 0.36, 0.06], [0.16, 0.44, 0.17])]);
            boxes(s, (0xf4d878, GLOW), &[([-0.14, 0.76, -0.1], [0.14, 0.79, -0.08]), ([-0.015, 0.66, -0.1], [0.015, 0.92, -0.08])]);
        }
        _ => {
            // Its lid stands open a hand's breadth, and something shines there.
            boxes(s, WOOD, &[([-0.42, -0.1, -0.26], [0.42, 0.26, 0.26])]);
            boxes(s, (0xf4d878, GLOW), &[([-0.36, 0.26, -0.2], [0.36, 0.28, 0.2])]);
            boxes(s, IRON, &[([-0.44, -0.1, -0.28], [-0.32, 0.28, 0.28]), ([0.32, -0.1, -0.28], [0.44, 0.28, 0.28])]);
            let from = s.at.len();
            boxes(s, WOOD, &[([-0.42, 0.0, 0.0], [0.42, 0.14, 0.52])]);
            s.moved(from, turned(Vec3::new(0.0, 0.28, -0.26), 0.0, -0.45, 0.0));
        }
    }
}
