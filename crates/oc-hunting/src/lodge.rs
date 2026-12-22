//! The hunters' lodge beside the road into the wetland, and the high seats and blinds out where the game is.

use crate::{
    model::{Batch, GLASS, GLOW, Part, paint},
    way::{ahead, flat, lift},
};
use glam::{Affine3A, Quat, Vec2, Vec3};
use oc_city::collide::{Kind, Obb, World};

/// The middle of the house. Its porch looks to +z, at the road.
pub const LODGE: Vec3 = Vec3::new(50.0, 0.0, -764.0);
/// Where the hunter stands, behind the counter on the porch.
pub const HUNTER: Vec3 = Vec3::new(48.8, 0.0, -761.25);
/// Before the counter: here one talks, and here game is taken off one's hands.
pub const COUNTER: Vec3 = Vec3::new(48.8, 0.0, -760.0);
/// The lantern over the counter.
pub const LAMP: Vec3 = Vec3::new(47.4, 2.15, -760.4);
/// How far from the counter a car may stand to be unloaded.
pub const YARD: f32 = 20.0;
const BOARD: Vec3 = Vec3::new(55.2, 0.0, -760.6);

const SIZE: Vec3 = Vec3::new(7.0, 2.9, 4.6);
/// So high is the floor of a high seat.
pub const FLOOR: f32 = 3.0;
const SEAT: f32 = 1.8;
/// Drawn from here: the house is solid, and a mark in the land.
const SEEN: f32 = 260.0;
const SEEN_HIDE: f32 = 190.0;
/// From this part of it on with everything small.
const NEAR: f32 = 0.35;

const LOG: u32 = 0x86603a;
const LIGHT_LOG: u32 = 0x9a7347;
const DARK: u32 = 0x4a3726;
const ROOF: u32 = 0x5a4038;
const PAPER: u32 = 0xe9e2cc;
const BONE: u32 = 0xe4dac0;
const REED: u32 = 0xa89a5c;

/// A place to wait in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hide {
    pub at: Vec3,
    /// It looks this way; the ladder or the way in is behind.
    pub yaw: f32,
    pub high: bool,
}
pub const HIDES: [Hide; 4] = [
    Hide { at: Vec3::new(24.0, 0.0, -842.0), yaw: -2.79, high: true },
    Hide { at: Vec3::new(-36.0, 0.0, -905.0), yaw: 1.16, high: false },
    Hide { at: Vec3::new(62.0, 0.0, -948.0), yaw: -2.41, high: true },
    Hide { at: Vec3::new(-560.0, 0.0, -790.0), yaw: -2.2, high: false },
];

impl Hide {
    /// A place of it in the world.
    fn spot(&self, x: f32, z: f32) -> Vec2 {
        let way = ahead(self.yaw);
        flat(self.at) + way * z + Vec2::new(way.y, -way.x) * x
    }
    /// Where one stands before climbing up, and after climbing down.
    pub fn foot(&self) -> Vec3 {
        lift(self.spot(0.0, -SEAT / 2.0 - 0.75), 0.0)
    }
    pub fn top(&self) -> Vec3 {
        self.at + Vec3::Y * FLOOR
    }
    /// Whether somebody with their feet there is in it.
    pub fn holds(&self, at: Vec3) -> bool {
        let way = flat(at - self.at);
        let along = way.dot(ahead(self.yaw));
        let across = way.dot(ahead(self.yaw + std::f32::consts::FRAC_PI_2));
        let (wide, high) = if self.high { (SEAT / 2.0 + 0.1, FLOOR) } else { (1.15, 0.0) };
        along.abs() < wide && across.abs() < wide && (at.y - high).abs() < 0.6
    }
    /// How much of somebody the game sees there.
    pub fn shows(&self, low: bool) -> f32 {
        match (self.high, low) {
            // Nothing that eats grass looks up.
            (true, _) => 0.15,
            (false, true) => 0.12,
            (false, false) => 0.45,
        }
    }
    fn walls(&self) -> Vec<Obb> {
        // Middle, size, all turned with it.
        let part = |x: f32, y: f32, z: f32, size: Vec3| Obb::new(lift(self.spot(x, z), y), size, self.yaw, 0.0, Kind::Solid);
        if !self.high {
            return vec![
                part(0.0, 0.6, 1.1, Vec3::new(2.4, 1.2, 0.16)),
                part(1.15, 0.6, 0.1, Vec3::new(0.16, 1.2, 1.9)),
                part(-1.15, 0.6, 0.1, Vec3::new(0.16, 1.2, 1.9)),
            ];
        }
        let edge = SEAT / 2.0;
        let mut all = vec![part(0.0, FLOOR - 0.06, 0.0, Vec3::new(SEAT, 0.12, SEAT))];
        for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            all.push(part(x * (edge - 0.08), FLOOR / 2.0 - 0.1, z * (edge - 0.08), Vec3::new(0.16, FLOOR - 0.2, 0.16)));
        }
        // Somebody who only looked through the sights does not walk off the edge.
        for side in [-1.0, 1.0] {
            all.push(part(side * edge, FLOOR + 0.42, 0.0, Vec3::new(0.08, 0.84, SEAT)));
            all.push(part(0.0, FLOOR + 0.42, side * edge, Vec3::new(SEAT, 0.84, 0.08)));
        }
        all
    }
    /// Whether its place is free.
    fn stands(&self, world: &World) -> bool {
        [(0.0, 0.0), (1.2, 1.2), (-1.2, 1.2), (1.2, -1.2), (-1.2, -1.2), (0.0, -2.0)].iter().all(|(x, z)| clear(world, self.spot(*x, *z)))
    }
}

fn clear(world: &World, p: Vec2) -> bool {
    let free = world.slide(p, 0.3, 0.3, 1.6).0.distance_squared(p) < 1e-4;
    world.ground(p, 0.6, 0.0).abs() < 0.2 && world.walks(p, 0.3) && free && world.ceiling(p, 0.5).is_infinite()
}

/// What of all this found its place free in this city.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places {
    pub lodge: bool,
    pub hides: Vec<Hide>,
}
impl Places {
    pub fn find(world: &World) -> Places {
        let spots = [-4.6f32, -2.0, 0.0, 2.0, 4.6, 6.0].into_iter().flat_map(|x| [-3.0f32, 0.0, 3.0, 5.5].map(|z| Vec2::new(x, z)));
        let lodge = spots.into_iter().all(|d| clear(world, flat(LODGE) + d));
        Places { lodge, hides: HIDES.into_iter().filter(|h| lodge && h.stands(world)).collect() }
    }

    pub fn solids(&self) -> Vec<Obb> {
        let mut all = Vec::new();
        if self.lodge {
            // Middles as seen from the middle of the house, and their sizes.
            let boxes = [
                ([0.0, 1.45, 0.0], [SIZE.x, SIZE.y, SIZE.z]),
                ([0.0, 3.55, 0.0], [7.6, 1.3, 2.4]),
                ([-1.2, 0.52, 3.3], [2.6, 1.04, 0.5]),
                ([-3.6, 1.25, 4.5], [0.18, 2.5, 0.18]),
                ([3.6, 1.25, 4.5], [0.18, 2.5, 0.18]),
                ([-4.4, 0.6, -0.4], [1.0, 1.2, 2.8]),
                ([5.2, 1.0, 3.4], [2.0, 2.0, 0.18]),
                ([9.5, 0.85, -2.0], [1.3, 1.7, 0.5]),
                ([-7.4, 1.15, 3.6], [0.16, 2.3, 0.16]),
                ([-5.4, 1.15, 3.6], [0.16, 2.3, 0.16]),
            ];
            all.extend(boxes.map(|(at, size)| Obb::new(LODGE + Vec3::from(at), Vec3::from(size), 0.0, 0.0, Kind::Solid)));
        }
        all.extend(self.hides.iter().flat_map(Hide::walls));
        all
    }

    /// Which of it is drawn from there, a bit each.
    pub fn sight(&self, eye: Vec3) -> u32 {
        let house = [SEEN, SEEN * NEAR].map(|most| self.lodge && LODGE.distance_squared(eye) < most * most);
        let hides = self.hides.iter().map(|h| h.at.distance_squared(eye) < SEEN_HIDE * SEEN_HIDE);
        house.into_iter().chain(hides).enumerate().map(|(i, seen)| u32::from(seen) << i).sum()
    }

    pub fn inside(&self, at: Vec3) -> Option<&Hide> {
        self.hides.iter().find(|h| h.holds(at))
    }
    pub fn reads(&self, at: Vec3, yaw: f32) -> bool {
        let to = flat(BOARD - at);
        self.lodge && to.length() < 2.4 && at.z > BOARD.z && to.dot(ahead(yaw)) > 0.6 * to.length()
    }
}

/// Everything here that never changes.
pub struct Shapes {
    house: Part,
    path: Part,
    seat: Part,
    blind: Part,
    trophies: [Part; TROPHIES],
}
/// Deer, boar, rabbit, alligator, the old stag, the boar of the fields, and a poacher's hat.
pub const TROPHIES: usize = 7;

impl Default for Shapes {
    fn default() -> Shapes {
        Shapes { house: house(), path: path(), seat: seat(), blind: blind(), trophies: std::array::from_fn(trophy) }
    }
}

impl Shapes {
    pub fn draw(&self, places: &Places, trophies: u8, eye: Vec3, out: &mut Batch) {
        let near = |at: Vec3, most: f32| at.distance_squared(eye) < most * most;
        if places.lodge && near(LODGE, SEEN) {
            let there = Affine3A::from_translation(LODGE);
            out.part(&self.house, &there);
            if near(LODGE, SEEN * NEAR) {
                out.part(&self.path, &there);
                for (i, part) in self.trophies.iter().enumerate().filter(|(i, _)| trophies & 1 << i != 0) {
                    let x = [-3.0, -2.2, -1.4, -0.6, 0.45, 1.15, 3.1][i];
                    let at = LODGE + Vec3::new(x, 2.15, SIZE.z / 2.0 + 0.03);
                    out.part(part, &Affine3A::from_translation(at));
                }
            }
        }
        for h in places.hides.iter().filter(|h| near(h.at, SEEN_HIDE)) {
            let at = Affine3A::from_rotation_translation(Quat::from_rotation_y(h.yaw), h.at);
            out.part(if h.high { &self.seat } else { &self.blind }, &at);
        }
    }

    /// How many corners all of it has together.
    pub fn corners(&self) -> usize {
        let trophies: usize = self.trophies.iter().map(|t| t.0.len()).sum();
        self.house.0.len() + self.path.0.len() + 2 * (self.seat.0.len() + self.blind.0.len()) + trophies
    }
}

fn house() -> Part {
    let mut p = Part::default();
    let b = |p: &mut Part, at: [f32; 3], size: [f32; 3], c: u32, code: u8| p.block(at.into(), size.into(), c, code);
    let (w, d) = (SIZE.x, SIZE.z);
    // The floor of the house and the porch, then logs one above the other, with their ends out at the corners.
    b(&mut p, [0.0, 0.03, 1.2], [w + 0.3, 0.06, d + 2.6], DARK, 0);
    for i in 0..10 {
        let (y, out) = (0.2 + 0.28 * i as f32, 0.5 * (i % 2) as f32);
        let c = if i % 2 == 0 { LOG } else { LIGHT_LOG };
        for side in [-1.0, 1.0] {
            b(&mut p, [0.0, y, side * (d / 2.0 - 0.12)], [w + out, 0.26, 0.24], c, 0);
            b(&mut p, [side * (w / 2.0 - 0.12), y, 0.0], [0.24, 0.26, d + 0.5 - out], c, 0);
        }
    }
    let front = d / 2.0;
    // The door with its handle, and a window with a cross.
    b(&mut p, [2.1, 1.05, front + 0.02], [0.95, 2.05, 0.06], DARK, 0);
    b(&mut p, [2.45, 1.05, front + 0.07], [0.06, 0.16, 0.06], 0xc8a040, 0);
    b(&mut p, [-1.2, 1.35, front + 0.02], [1.5, 0.85, 0.06], 0x20262a, GLASS);
    b(&mut p, [-1.2, 1.35, front + 0.06], [0.06, 0.85, 0.04], DARK, 0);
    b(&mut p, [-1.2, 1.35, front + 0.06], [1.5, 0.06, 0.04], DARK, 0);
    // The counter: a trunk cut in half on two stumps, with a bell, a ledger and a mug.
    b(&mut p, [-1.2, 0.98, front + 1.0], [2.6, 0.12, 0.5], LIGHT_LOG, 0);
    for x in [-2.2, -0.2] {
        b(&mut p, [x, 0.46, front + 1.0], [0.42, 0.92, 0.4], LOG, 0);
    }
    b(&mut p, [-1.2, 0.5, front + 1.1], [1.6, 0.8, 0.06], DARK, 0);
    b(&mut p, [-0.35, 1.08, front + 1.05], [0.12, 0.08, 0.12], 0xd8b040, 0);
    b(&mut p, [-1.25, 1.06, front + 1.0], [0.42, 0.04, 0.3], PAPER, 0);
    b(&mut p, [-2.1, 1.09, front + 0.95], [0.1, 0.12, 0.1], 0x4a6a8a, 0);
    // The roof over the house, and the one over the porch.
    let (eave, ridge) = (2.86, 4.35);
    let (long, deep) = (w / 2.0 + 0.45, d / 2.0 + 0.4);
    let v = Vec3::new;
    let shade = [ROOF, 0x4c352e];
    for (i, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let (low, high) = (v(long * side, eave, deep * side), v(long * side, ridge, 0.0));
        let across = Vec3::X * 2.0 * long * side;
        p.face([low - across, low, high, high - across], paint(shade[i], 0));
        p.face(
            [high - across - Vec3::Y * 0.12, high - Vec3::Y * 0.12, low - Vec3::Y * 0.12, low - across - Vec3::Y * 0.12],
            paint(DARK, 0),
        );
        // Two rows of shingles stand out a little.
        for t in [0.34, 0.68] {
            let at = low.lerp(high, t) - across / 2.0 + Vec3::Y * 0.05;
            p.block(at, v(2.0 * long, 0.08, 0.14), shade[1 - i], 0);
        }
        // The gable.
        let x = side * (w / 2.0);
        let (a, c, top) = (v(x, eave - 0.1, front * side), v(x, eave - 0.1, -front * side), v(x, ridge - 0.1, 0.0));
        p.face([a, c, top, top], paint(LIGHT_LOG, 0));
    }
    let (from, to, wide) = (v(0.0, 2.84, front - 0.1), v(0.0, 2.5, front + 2.5), Vec3::X * (w / 2.0 + 0.3));
    p.face([to - wide, to + wide, from + wide, from - wide], paint(ROOF, 0));
    p.face([from - wide, from + wide, to + wide, to - wide], paint(DARK, 0));
    p.block(to - Vec3::Y * 0.08, v(w + 0.6, 0.16, 0.12), DARK, 0);
    for x in [-3.6, 3.6] {
        b(&mut p, [x, 1.25, front + 2.2], [0.18, 2.5, 0.18], LOG, 0);
    }
    // The sign: antlers over a bolt.
    let sign = front + 2.52;
    b(&mut p, [0.0, 2.72, sign], [2.6, 0.62, 0.08], 0x3f5a3c, 0);
    let mut horn = |a: [f32; 2], c: [f32; 2]| {
        for side in [-1.0, 1.0] {
            let at = |q: [f32; 2]| v(side * q[0], 2.72 + q[1], sign + 0.06);
            p.beam(at(a), at(c), Vec2::new(0.07, 0.03), PAPER, 0);
        }
    };
    horn([0.05, -0.14], [0.22, 0.0]);
    horn([0.22, 0.0], [0.34, 0.24]);
    horn([0.2, -0.02], [0.16, 0.18]);
    horn([0.3, 0.12], [0.46, 0.22]);
    b(&mut p, [0.0, 2.52, sign + 0.05], [1.6, 0.05, 0.03], 0xc8a040, 0);
    // The lantern, and the chimney with a stone head.
    b(&mut p, [-2.6, 2.15, front + 1.3], [0.2, 0.26, 0.2], 0xffd890, GLOW);
    b(&mut p, [-2.6, 2.32, front + 1.3], [0.26, 0.06, 0.26], DARK, 0);
    b(&mut p, [2.3, 4.1, -1.0], [0.8, 2.2, 0.8], 0x7c7a74, 0);
    b(&mut p, [2.3, 5.24, -1.0], [0.96, 0.16, 0.96], 0x5e5c58, 0);
    // Firewood.
    for row in 0..4 {
        for i in 0..5 {
            let c = [0x9c7a4c, 0x83613a, 0xb08c5a][(row * 2 + i) % 3];
            b(&mut p, [-4.4, 0.16 + 0.29 * row as f32, -1.6 + 0.6 * i as f32], [0.95, 0.26, 0.54], c, 0);
        }
    }
    // The board of records.
    for x in [-0.95, 0.95] {
        b(&mut p, [5.2 + x, 1.0, 3.4], [0.12, 2.0, 0.12], DARK, 0);
    }
    b(&mut p, [5.2, 1.4, 3.4], [1.9, 1.05, 0.08], LOG, 0);
    b(&mut p, [5.2, 2.02, 3.4], [2.2, 0.1, 0.34], ROOF, 0);
    for i in 0..4 {
        let x = 5.2 - 0.66 + 0.44 * i as f32;
        b(&mut p, [x, 1.4, 3.45], [0.36, 0.78, 0.03], PAPER, 0);
        b(&mut p, [x, 1.58, 3.47], [0.24, 0.24, 0.02], [0x9a6c40, 0x453a30, 0x82694c, 0x5f7a3c][i], 0);
        for y in [1.32, 1.22, 1.12] {
            b(&mut p, [x, y, 3.47], [0.26, 0.03, 0.02], 0x6a6458, 0);
        }
    }
    // A target of straw behind the house's corner, for whoever wants to try the sights.
    b(&mut p, [9.5, 0.85, -2.0], [1.3, 1.7, 0.5], 0xc8b064, 0);
    for (r, c) in [(1.0, PAPER), (0.72, 0x3a6ea0), (0.46, 0xb8402e), (0.2, 0xe8c440)] {
        b(&mut p, [9.5, 0.95, -1.74 + 0.02 * (1.0 - r)], [r, r, 0.03], c, 0);
    }
    // Where game is weighed: two posts, a beam, and a round scale with a hook.
    for x in [-7.4, -5.4] {
        b(&mut p, [x, 1.15, 3.6], [0.16, 2.3, 0.16], LOG, 0);
    }
    b(&mut p, [-6.4, 2.36, 3.6], [2.5, 0.16, 0.18], LOG, 0);
    b(&mut p, [-6.4, 2.0, 3.6], [0.4, 0.4, 0.12], PAPER, 0);
    p.beam(v(-6.4, 1.98, 3.67), v(-6.28, 2.12, 3.67), Vec2::new(0.04, 0.02), 0xb8402e, 0);
    b(&mut p, [-6.4, 1.65, 3.6], [0.05, 0.34, 0.05], 0x5e5c58, 0);
    p
}

/// Gravel from the porch to the road, and a wide place for a car.
fn path() -> Part {
    let mut p = Part::default();
    for i in 0..9 {
        let z = 6.2 + 2.6 * i as f32;
        p.patch(Vec2::new(0.35 * (i as f32 * 1.7).sin(), z), Vec2::new(1.5, 1.45), [0x8d8268, 0x85795f][i % 2]);
    }
    p.patch(Vec2::new(3.4, 10.0), Vec2::new(3.4, 3.0), 0x85795f);
    p.0.iter_mut().for_each(|v| v.at.y += 0.03);
    p
}

fn seat() -> Part {
    let mut p = Part::default();
    let (v, edge) = (Vec3::new, SEAT / 2.0);
    for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let (foot, top) = (v(x * (edge + 0.12), 0.0, z * (edge + 0.12)), v(x * (edge - 0.06), FLOOR + 0.84, z * (edge - 0.06)));
        p.beam(foot, top, Vec2::splat(0.15), LOG, 0);
    }
    p.block(v(0.0, FLOOR - 0.06, 0.0), v(SEAT, 0.12, SEAT), LIGHT_LOG, 0);
    for side in [-1.0, 1.0] {
        // Braces between the legs, and rails with reeds woven in.
        p.beam(v(side * edge, 0.4, -edge), v(side * edge, 2.4, edge), Vec2::new(0.07, 0.1), DARK, 0);
        p.beam(v(-edge, 0.4, side * edge), v(edge, 2.4, side * edge), Vec2::new(0.1, 0.07), DARK, 0);
        p.block(v(side * edge, FLOOR + 0.8, 0.0), v(0.1, 0.1, SEAT + 0.1), LOG, 0);
        p.block(v(0.0, FLOOR + 0.8, side * edge), v(SEAT + 0.1, 0.1, 0.1), LOG, 0);
        p.block(v(side * edge, FLOOR + 0.38, 0.0), v(0.05, 0.66, SEAT - 0.1), REED, 0);
    }
    p.block(v(0.0, FLOOR + 0.38, edge), v(SEAT - 0.1, 0.66, 0.05), REED, 0);
    // The ladder, leaning on the back.
    let (foot, top) = (-edge - 0.55, -edge - 0.05);
    for x in [-0.24, 0.24] {
        p.beam(v(x, 0.0, foot), v(x, FLOOR + 0.5, top), Vec2::splat(0.07), LIGHT_LOG, 0);
    }
    for i in 1..9 {
        let t = i as f32 / 9.5;
        p.block(v(0.0, t * (FLOOR + 0.5), foot + (top - foot) * t), v(0.5, 0.06, 0.06), DARK, 0);
    }
    p
}

fn blind() -> Part {
    let mut p = Part::default();
    // Bundles of reed side by side, a little uneven, tied together with a pole.
    let bundle = |p: &mut Part, x: f32, z: f32, i: usize| {
        let (high, hex) = (1.16 + 0.1 * (i % 3) as f32, [REED, 0x948850, 0xb6a868][i % 3]);
        p.beam(Vec3::new(x, 0.0, z), Vec3::new(x * 1.02, high, z * 1.02), Vec2::splat(0.19), hex, 0);
    };
    for i in 0..13 {
        bundle(&mut p, -1.14 + 0.19 * i as f32, 1.1, i);
    }
    for i in 0..10 {
        for side in [-1.0, 1.0] {
            bundle(&mut p, side * 1.15, 0.94 - 0.19 * i as f32, i + 1);
        }
    }
    p.block(Vec3::new(0.0, 0.86, 1.22), Vec3::new(2.6, 0.07, 0.07), DARK, 0);
    for side in [-1.0, 1.0] {
        p.block(Vec3::new(side * 1.27, 0.86, 0.1), Vec3::new(0.07, 0.07, 2.0), DARK, 0);
    }
    // Something to sit on.
    p.block(Vec3::new(0.55, 0.2, -0.3), Vec3::new(0.4, 0.4, 0.4), LOG, 0);
    p
}

/// A plaque for the wall. Antlers, tusks and the like; nobody looks down from it.
fn trophy(i: usize) -> Part {
    let mut p = Part::default();
    let v = Vec3::new;
    let mut plaque = |w: f32, h: f32| {
        p.block(Vec3::Z * 0.02, v(w, h, 0.05), DARK, 0);
        p.block(v(0.0, -h * 0.36, 0.05), v(w * 0.6, 0.06, 0.02), 0xc8a040, 0);
    };
    plaque([0.42, 0.42, 0.26, 0.62, 0.5, 0.46, 0.4][i], [0.44, 0.4, 0.3, 0.36, 0.5, 0.42, 0.4][i]);
    let mut pair = |a: [f32; 3], b: [f32; 3], thick: f32| {
        for side in [-1.0, 1.0] {
            let at = |q: [f32; 3]| v(side * q[0], q[1], q[2]);
            p.beam(at(a), at(b), Vec2::splat(thick), BONE, 0);
        }
    };
    match i {
        0 | 4 => {
            let s = if i == 4 { 1.45 } else { 1.0 };
            pair([0.03, 0.0, 0.08], [0.14 * s, 0.1 * s, 0.14], 0.045);
            pair([0.14 * s, 0.1 * s, 0.14], [0.2 * s, 0.32 * s, 0.12], 0.04);
            pair([0.1 * s, 0.07 * s, 0.12], [0.08 * s, 0.24 * s, 0.2], 0.035);
            pair([0.17 * s, 0.2 * s, 0.13], [0.28 * s, 0.28 * s, 0.18], 0.035);
            if i == 4 {
                pair([0.27, 0.36, 0.12], [0.4, 0.52, 0.16], 0.035);
                pair([0.25, 0.4, 0.12], [0.22, 0.56, 0.2], 0.035);
            }
        }
        1 | 5 => {
            let s = if i == 5 { 1.35 } else { 1.0 };
            pair([0.05, -0.06, 0.07], [0.13 * s, 0.0, 0.13], 0.05);
            pair([0.13 * s, 0.0, 0.13], [0.12 * s, 0.13 * s, 0.14], 0.04);
        }
        // A rabbit's foot would be in poor taste: a carrot, half eaten.
        2 => {
            p.beam(v(0.0, -0.05, 0.08), v(0.03, 0.05, 0.08), Vec2::splat(0.05), 0xe07a2c, 0);
            p.beam(v(0.03, 0.05, 0.08), v(0.05, 0.13, 0.08), Vec2::splat(0.03), 0x5d8a3a, 0);
        }
        // A row of teeth.
        3 => {
            for k in 0..6 {
                let x = -0.22 + 0.088 * k as f32;
                p.beam(v(x, 0.07, 0.07), v(x, -0.03, 0.09), Vec2::splat(0.045), BONE, 0);
            }
        }
        _ => {
            p.block(v(0.0, 0.0, 0.1), v(0.36, 0.04, 0.24), 0x6a5a34, 0);
            p.block(v(0.0, 0.08, 0.1), v(0.2, 0.14, 0.16), 0x7a683e, 0);
        }
    }
    p
}
