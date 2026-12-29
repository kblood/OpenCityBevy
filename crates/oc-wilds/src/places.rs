//! What people have built out here: the road's lamps, the village, the boardwalk, the camp, the lighthouse, the rich man's house and
//! the wreck. Everything is boxes and faces; the ground under it is in [`oc_city::outland`].

use crate::{
    chance, ground, land,
    plants::palm,
    shape::{Brick, DARK_GLASS, LAMP, LIT, Look, PLAIN, Shape, shade},
};
use glam::{Vec2, Vec3, Vec4};
use oc_city::outland::{BARE, CAMP, DECK, HUMMOCK, LIGHTHOUSE, MANOR, PIERS, Pier, ROAD, ROAD_HALF, STAGE, TRACK, WALK, nearest_on};
use std::{
    f32::consts::{FRAC_PI_2, FRAC_PI_4, PI},
    sync::LazyLock,
};

const PLANK: u32 = 0x8f7a5c;
const LOG: u32 = 0x73583c;
const STEEL: u32 = 0x4a5054;
const WHITE: u32 = 0xe8e4da;
const RED: u32 = 0xb2432f;
const RUST: u32 = 0x7d4a35;
const GLOW: u32 = 0xffd9a0;
const PANE: u32 = 0x3c4a52;
/// How thick the cord of a bulb is.
pub const CORD: f32 = 0.04;

/// Something with a name out here.
#[derive(Default)]
pub struct Place {
    pub name: &'static str,
    pub middle: Vec2,
    pub shape: Shape,
    /// Where a bulb is, and how far it lights the ground.
    pub lamps: Vec<Vec4>,
    /// Lights that ships and aircraft see from afar, with their colours.
    pub beacons: Vec<(Vec3, u32)>,
}

pub static PLACES: LazyLock<Vec<Place>> =
    LazyLock::new(|| vec![road(), village(), boardwalk(), camp(), hummock(), lighthouse(), manor(), wreck(), piers()]);

/// All that stops people, cars, boats and aircraft. The piers are the water crate's, together with its own jetties.
pub fn solids() -> impl Iterator<Item = oc_city::collide::Obb> {
    let trees = crate::plants::MANGROVES.iter().map(|t| crate::plants::trunk(t).obb());
    PLACES.iter().flat_map(|p| &p.shape.bricks).filter(|b| b.solid).map(Brick::obb).chain(trees)
}

/// Where the light of the lighthouse is.
pub const LIGHT: Vec3 = Vec3::new(1094.0, 23.9, -644.0);

/// Stairs inside something solid: the foot, the head, and where one looks there.
pub struct Stairs {
    pub foot: Vec3,
    pub head: Vec3,
    pub yaw: f32,
}
pub const STAIRS: Stairs = Stairs { foot: Vec3::new(1094.0, 2.6, -639.6), head: Vec3::new(1094.0, 22.85, -641.7), yaw: 0.0 };

/// Something written, by its place.
pub struct Sign {
    pub at: Vec2,
    pub yaw: f32,
    pub text: &'static str,
}
pub const SIGNS: [Sign; 5] = [
    Sign { at: Vec2::new(10.5, -634.0), yaw: 0.0, text: "HERON FLATS · STILTWATER 400 M · PLEASE FEED THE BAIT SHOP, NOT THE HERONS" },
    Sign {
        at: Vec2::new(115.7, -891.6), yaw: -0.32, text: "CAMP KINGFISHER · CLOSED FOR THE SEASON · THE SEASON HAS NOT BEEN SEEN SINCE"
    },
    Sign { at: Vec2::new(214.5, -751.5), yaw: PI, text: "BOARDWALK TO THE BIRD HIDE · STAY ON THE PLANKS, THE MUD KEEPS SHOES" },
    Sign {
        at: Vec2::new(219.0, -811.0),
        yaw: -FRAC_PI_2,
        text: "STILTWATER · BAIT, BOATS, STEW · NO CARS ON THE DECK, IT REMEMBERS THE LAST ONE",
    },
    Sign { at: Vec2::new(1050.0, -636.6), yaw: -FRAC_PI_2, text: "GANNET LIGHT · THE LIGHT IS REAL, WHATEVER THE RADIO SAYS" },
];

#[derive(Clone, Copy, PartialEq)]
enum Side {
    North,
    South,
    East,
    West,
}
use Side::*;
/// Least x and z, greatest x and z.
type Rect = [f32; 4];

fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
/// A place on the bare ground.
fn on_ground(x: f32, z: f32) -> Vec3 {
    v3(x, ground(Vec2::new(x, z)), z)
}

impl Place {
    fn new(name: &'static str, middle: Vec2) -> Place {
        Place { name, middle, ..Default::default() }
    }
    fn put(&mut self, b: Brick) {
        self.shape.bricks.push(b);
    }
    /// A bulb without a post.
    /// A bulb on its cord, `up` metres under the roof.
    fn bulb(&mut self, at: Vec3, up: f32, reach: f32) {
        self.put(Brick::on(at + Vec3::Y * 0.12, [CORD, up - 0.12, CORD], STEEL).airy());
        self.put(Brick::on(at - Vec3::Y * 0.12, [0.22, 0.24, 0.22], GLOW).code(LAMP).airy());
        self.lamps.push(at.extend(reach));
    }
    fn lamp(&mut self, foot: Vec3, height: f32, reach: f32) {
        self.put(Brick::on(foot, [0.18, height, 0.18], STEEL));
        self.put(Brick::on(foot + Vec3::Y * (height + 0.14), [0.5, 0.08, 0.5], STEEL).airy());
        self.put(Brick::on(foot + Vec3::Y * height, [0.4, 0.14, 0.4], GLOW).code(LAMP).airy());
        self.lamps.push((foot + Vec3::Y * height).extend(reach));
    }

    /// Four walls round a room, with a wide way in on one side.
    fn room(&mut self, [x0, z0, x1, z1]: Rect, floor: f32, height: f32, (door, from, to): (Side, f32, f32), (colour, look): (u32, Look)) {
        const THICK: f32 = 0.2;
        const HEAD: f32 = 2.3;
        for side in [North, South, East, West] {
            let lies = matches!(side, North | South);
            let (low, high) = if lies { (x0, x1) } else { (z0 + THICK, z1 - THICK) };
            let line = match side {
                North => z1 - THICK / 2.0,
                South => z0 + THICK / 2.0,
                East => x1 - THICK / 2.0,
                West => x0 + THICK / 2.0,
            };
            let mut wall = |a: f32, b: f32, y: f32, h: f32| {
                if b - a > 0.01 && h > 0.01 {
                    let (m, w) = ((a + b) / 2.0, b - a);
                    let (at, size) = if lies { (v3(m, y, line), [w, h, THICK]) } else { (v3(line, y, m), [THICK, h, w]) };
                    self.put(Brick::on(at, size, colour).look(look));
                }
            };
            if side == door {
                wall(low, from, floor, height);
                wall(to, high, floor, height);
                wall(from, to, floor + HEAD, height - HEAD);
            } else {
                wall(low, high, floor, height);
            }
        }
    }

    /// Something flat on the outside of a wall: a door, a window, a board. `along` counts from the wall's middle.
    fn front(&mut self, [x0, z0, x1, z1]: Rect, side: Side, along: f32, y: f32, [w, h]: [f32; 2], colour: u32, code: u8) {
        let (cx, cz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
        let (at, size) = match side {
            North => (v3(cx + along, y, z1), [w, h, 0.08]),
            South => (v3(cx + along, y, z0), [w, h, 0.08]),
            East => (v3(x1, y, cz + along), [0.08, h, w]),
            West => (v3(x0, y, cz + along), [0.08, h, w]),
        };
        self.put(Brick::on(at, size, colour).code(code).airy());
    }

    /// A roof with two slopes that meets the walls' tops at `eave`. The ridge runs along the longer side.
    fn gable(&mut self, [x0, z0, x1, z1]: Rect, eave: f32, rise: f32, roof: u32, wall: (u32, Look)) {
        const OVER: f32 = 0.5;
        let (dx, dz, c) = (x1 - x0, z1 - z0, Vec2::new(x0 + x1, z0 + z1) / 2.0);
        let (w, d, yaw) = if dx >= dz { (dx, dz, 0.0) } else { (dz, dx, FRAC_PI_2) };
        let put = |x: f32, y: f32, z: f32| if yaw == 0.0 { v3(c.x + x, y, c.y + z) } else { v3(c.x + z, y, c.y - x) };
        let (fall, half) = (rise / (d / 2.0), d / 2.0 + OVER);
        for s in [1.0, -1.0] {
            let at = put(0.0, eave + rise - fall * half / 2.0 + 0.06, s * half / 2.0);
            let size = v3(w + 2.0 * OVER, 0.14, half * (1.0 + fall * fall).sqrt() + 0.04);
            let slope = Brick::on(Vec3::ZERO, size.to_array(), roof).look(Look::Tiles).turned(yaw).tilted(s * fall.atan());
            self.put(Brick { at, ..slope });
            let end = [put(s * w / 2.0, eave, s * d / 2.0), put(s * w / 2.0, eave, -s * d / 2.0), put(s * w / 2.0, eave + rise, 0.0)];
            self.shape.tri(end, wall.0, wall.1);
            // One sees it from inside as well.
            self.shape.tri([end[0], end[2], end[1]], wall.0, wall.1);
        }
    }

    /// A wooden board on the edge of a roof, seen from the south, with two posts behind it. Its letters, which shine at night, hang
    /// before it: they are in `assets/sky/signs-places.json`.
    fn roof_board(&mut self, foot: Vec3, [w, h]: [f32; 2], colour: u32) {
        self.put(Brick::on(foot, [w, h, 0.1], colour).look(Look::Wood).airy());
        for x in [-w * 0.36, w * 0.36] {
            self.put(Brick::on(foot + v3(x, 0.0, 0.1), [0.1, h - 0.08, 0.1], LOG).look(Look::Wood).airy());
        }
    }

    /// A house nobody gets into: walls, a door, windows with light or boards, and a roof.
    fn house(&mut self, rect: Rect, floor: f32, height: f32, door: Side, colour: u32, roof: u32, lived_in: bool) {
        let [x0, z0, x1, z1] = rect;
        let body = Brick::on(v3((x0 + x1) / 2.0, floor, (z0 + z1) / 2.0), [x1 - x0, height, z1 - z0], colour);
        self.put(body.look(Look::Wood));
        self.front(rect, door, 0.0, floor, [1.0, 2.05], shade(colour, 0.55), PLAIN);
        for side in [North, South, East, West] {
            let long = if matches!(side, North | South) { x1 - x0 } else { z1 - z0 };
            for along in [-long * 0.3, long * 0.3] {
                let (paint, code) = if lived_in { (PANE, LIT) } else { (shade(LOG, 1.25), PLAIN) };
                self.front(rect, side, along, floor + 1.0, [1.0, 0.95], paint, code);
            }
        }
        self.gable(rect, floor + height, (x1 - x0).min(z1 - z0) * 0.32, roof, (colour, Look::Wood));
    }

    /// Boards, piles, and the dark under them. The water crate has the solid.
    fn pier(&mut self, b: &Pier) {
        let (x0, z0, x1, z1) = (b.low.x, b.low.z, b.high.x, b.high.z);
        let at = |x: f32, z: f32, y: f32| v3(x, b.top(x) + y, z);
        let along_x = x1 - x0 > z1 - z0;
        let long = if along_x { x1 - x0 } else { z1 - z0 };
        let n = (long / 2.4).ceil().max(1.0) as i32;
        for i in 0..n {
            let (s, t) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            let [a, c, d, e] = if along_x { [x0 + long * s, z0, x0 + long * t, z1] } else { [x0, z0 + long * s, x1, z0 + long * t] };
            let colour = shade(PLANK, 0.88 + 0.2 * chance(i, x0 as i32, z0 as i32));
            self.shape.quad([at(a, c, 0.0), at(a, e, 0.0), at(d, e, 0.0), at(d, c, 0.0)], colour, Look::Wood);
        }
        // The edge of the boards, and set back a little what looks like shadow.
        for (inset, from, down, colour) in [(0.0, 0.0, 0.24, 0x6d5a42), (0.3, -0.2, b.high.y - 0.2 - b.low.y, 0x2b2721)] {
            let (x0, z0, x1, z1) = (x0 + inset, z0 + inset, x1 - inset, z1 - inset);
            for [(ax, az), (bx, bz)] in [[(x0, z0), (x0, z1)], [(x1, z0), (x0, z0)], [(x1, z1), (x1, z0)], [(x0, z1), (x1, z1)]] {
                self.shape.skirt(at(ax, az, from), at(bx, bz, from), down, colour, Look::Wood);
            }
        }
        let m = (long / 4.8).ceil().max(1.0) as i32;
        for i in 0..=m {
            let s = 0.14 + (long - 0.28) * i as f32 / m as f32;
            let ends = if along_x { [(x0 + s, z0 + 0.1), (x0 + s, z1 - 0.1)] } else { [(x0 + 0.1, z0 + s), (x1 - 0.1, z0 + s)] };
            for (x, z) in ends {
                let top = b.top(x) - 0.02;
                self.put(Brick::on(v3(x, b.low.y, z), [0.26, top - b.low.y, 0.26], 0x57493a).look(Look::Wood).airy());
            }
        }
    }

    /// A railing between two places at one height.
    fn rail(&mut self, (ax, az): (f32, f32), (bx, bz): (f32, f32), y: f32) {
        let (a, b) = (v3(ax, y, az), v3(bx, y, bz));
        let (long, yaw, middle) = (a.distance(b), (b.x - a.x).atan2(b.z - a.z), (a + b) / 2.0);
        self.put(Brick::on(middle, [0.1, 1.05, long], PLANK).turned(yaw).unseen());
        for (up, thick) in [(0.98, 0.08), (0.5, 0.05)] {
            self.put(Brick::on(middle + Vec3::Y * up, [thick, 0.07, long], PLANK).look(Look::Wood).turned(yaw).airy());
        }
        let n = (long / 2.6).ceil().max(1.0) as i32;
        for i in 0..=n {
            self.put(Brick::on(a.lerp(b, i as f32 / n as f32), [0.1, 1.0, 0.1], 0x6d5a42).airy());
        }
    }

    /// A board on two posts, with lines like writing on its front.
    fn board(&mut self, s: &Sign) {
        let foot = on_ground(s.at.x, s.at.y);
        let (right, ahead) = (v3(s.yaw.cos(), 0.0, -s.yaw.sin()), v3(s.yaw.sin(), 0.0, s.yaw.cos()));
        for side in [-0.85, 0.85] {
            self.put(Brick::on(foot + right * side - Vec3::Y * 0.3, [0.12, 2.2, 0.12], LOG).turned(s.yaw));
        }
        self.put(Brick::on(foot + Vec3::Y * 0.9, [2.0, 1.05, 0.1], 0x3f5a4a).look(Look::Wood).turned(s.yaw));
        for (y, w) in [(1.62, 1.5), (1.38, 1.1), (1.14, 1.6)] {
            self.put(Brick::on(foot + ahead * 0.06 + Vec3::Y * y, [w, 0.1, 0.02], WHITE).turned(s.yaw).airy());
        }
    }
    fn crate_(&mut self, foot: Vec3, size: f32, yaw: f32) {
        self.put(Brick::on(foot, [size, size, size], shade(PLANK, 0.95)).look(Look::Wood).turned(yaw));
    }
    fn barrel(&mut self, foot: Vec3, colour: u32) {
        self.shape.cone(foot, [0.3, 0.3], 0.9, 7, (colour, Look::Sheet, PLAIN), true);
        self.put(Brick::on(foot, [0.52, 0.9, 0.52], colour).unseen());
    }
}

/// Lamps beside the road, and the sign where it begins.
fn road() -> Place {
    let mut out = Place::new("", Vec2::new(60.0, -735.0));
    let (mut gone, mut next) = (0.0, 34.0);
    for w in ROAD.windows(2) {
        let long = w[0].distance(w[1]);
        while next < gone + long {
            let way = (w[1] - w[0]) / long;
            let p = w[0] + way * (next - gone) + Vec2::new(way.y, -way.x) * (ROAD_HALF + 0.7);
            // The inside of a bend may lie on the road's next part.
            if nearest_on(&ROAD, p).distance(p) > ROAD_HALF + 0.5 && nearest_on(&TRACK, p).distance(p) > 5.0 {
                out.lamp(on_ground(p.x, p.y), 5.1, 14.0);
            }
            next += 27.0;
        }
        gone += long;
    }
    out.board(&SIGNS[0]);
    out
}

/// A fish painted on a board that is read from the south. It swims to the reader's left.
fn fish(shape: &mut Shape, middle: Vec3, colour: u32) {
    // `right` and `up` as the reader has them: their right hand points to smaller x.
    let on = |[right, up]: [f32; 2]| middle + v3(-right, up, 0.0);
    let (back, belly) = ([[-0.30, 0.22], [0.10, 0.20]], [[-0.30, -0.22], [0.10, -0.20]]);
    let (nose, tail) = ([-0.60, 0.0], [0.38, 0.0]);
    shape.quad([belly[0], belly[1], back[1], back[0]].map(on), colour, Look::Plain);
    for part in [
        [nose, belly[0], back[0]],
        [belly[1], tail, back[1]],
        // The two halves of the tail, and a fin.
        [[0.30, 0.0], [0.62, -0.26], [0.50, 0.0]],
        [[0.30, 0.0], [0.50, 0.0], [0.62, 0.26]],
        [[-0.15, 0.20], [0.08, 0.19], [0.05, 0.33]],
    ] {
        shape.tri(part.map(on), colour, Look::Plain);
    }
    let eye = [[-0.42, 0.02], [-0.36, 0.02], [-0.36, 0.08], [-0.42, 0.08]];
    shape.quad(eye.map(|p| on(p) - Vec3::Z * 0.015), shade(LOG, 0.4), Look::Plain);
}

fn village() -> Place {
    let mut out = Place::new("Stiltwater", Vec2::new(262.0, -815.0));
    PIERS[..11].iter().for_each(|b| out.pier(b));
    // Cars stop here.
    for z in [-816.3, -815.0, -813.7] {
        out.put(Brick::on(v3(221.2, -0.1, z), [0.26, 1.0, 0.26], WHITE));
    }
    out.board(&SIGNS[3]);
    for (x, z) in [(190.0, -806.0), (217.0, -823.5)] {
        out.lamp(on_ground(x, z), 5.1, 15.0);
    }
    // Along the deck, on its north side between the houses.
    for (x, z) in [(233.0, -812.2), (253.5, -812.2), (278.5, -812.2), (297.0, -812.2), (311.8, -817.8)] {
        out.lamp(v3(x, DECK, z), 3.2, 11.0);
    }
    for (x, z) in [(240.2, -837.8), (276.2, -835.8)] {
        out.lamp(v3(x, STAGE, z), 2.6, 9.0);
    }

    // The bait shop: open in front, a counter, shelves behind it.
    let teal = (0x4f8077, Look::Wood);
    let shop = [238.0, -810.5, 249.0, -802.0];
    out.room(shop, DECK, 2.9, (South, 240.0, 247.0), teal);
    out.gable(shop, DECK + 2.9, 1.9, 0x5a4a44, teal);
    out.put(Brick::on(v3(243.5, DECK, -806.4), [7.4, 1.05, 0.7], PLANK).look(Look::Wood));
    out.put(Brick::on(v3(243.5, DECK, -802.6), [8.0, 2.0, 0.5], LOG).look(Look::Wood));
    for i in 0..7 {
        let colour = [0xc8603a, 0xd8b04a, 0x3f7fa0][i % 3];
        out.put(Brick::on(v3(240.4 + i as f32, DECK + 0.7 + 0.6 * (i % 2) as f32, -802.95), [0.5, 0.4, 0.25], colour).airy());
    }
    out.bulb(v3(243.5, DECK + 2.5, -808.2), 1.43, 9.0);
    out.roof_board(v3(243.5, DECK + 2.9, -810.75), [5.6, 0.86], 0x2a544d);
    fish(&mut out.shape, v3(245.45, DECK + 3.33, -810.83), 0xf0e6c8);

    // The bar: a long counter, two tables with stools.
    let red = (0x8c4a3a, Look::Wood);
    let bar = [258.0, -810.5, 273.0, -800.0];
    out.room(bar, DECK, 3.1, (South, 261.5, 269.5), red);
    out.gable(bar, DECK + 3.1, 2.3, 0x4c4642, red);
    out.put(Brick::on(v3(265.5, DECK, -804.4), [11.0, 1.1, 0.7], LOG).look(Look::Wood));
    out.put(Brick::on(v3(265.5, DECK, -800.5), [12.0, 2.1, 0.45], LOG).look(Look::Wood));
    for i in 0..10 {
        let colour = [0x7fae5a, 0xc89a3c, 0x9c4636, 0xd8d0b0][i % 4];
        out.put(Brick::on(v3(260.4 + 1.1 * i as f32, DECK + 1.2, -800.85), [0.14, 0.42, 0.14], colour).airy());
    }
    for x in [260.4, 270.6] {
        out.put(Brick::on(v3(x, DECK, -808.4), [0.9, 0.76, 0.9], PLANK).look(Look::Wood));
        for z in [-809.4, -807.4] {
            out.put(Brick::on(v3(x, DECK, z), [0.42, 0.46, 0.42], LOG).look(Look::Wood));
        }
    }
    for x in [262.0, 269.0] {
        out.bulb(v3(x, DECK + 2.6, -806.4), 2.3, 8.0);
    }
    out.roof_board(v3(265.5, DECK + 3.1, -810.75), [5.2, 0.9], 0x4a2a22);

    out.house([283.0, -810.0, 292.0, -803.0], DECK, 2.7, South, 0x9aa08c, 0x5d5348, true);
    out.house([302.0, -810.0, 311.0, -803.0], DECK, 2.7, South, 0xb79a6a, 0x54504c, true);
    out.house([297.0, -827.0, 306.0, -820.0], DECK, 2.7, North, 0x7c8f9c, 0x5d4a40, true);

    for (x, z, size) in [(234.2, -813.0, 0.9), (234.4, -814.1, 0.7), (280.6, -817.2, 0.8), (294.4, -813.0, 0.9)] {
        out.crate_(v3(x, DECK, z), size, x);
    }
    for (x, z, colour) in [(252.3, -812.5, 0x3f6f8c), (254.8, -812.5, 0x9c4636), (277.2, -812.5, 0x3f6f8c)] {
        out.barrel(v3(x, DECK, z), colour);
    }
    out.crate_(on_ground(193.0, -826.0), 1.1, 0.4);
    out.crate_(on_ground(194.4, -827.0), 0.9, 1.1);
    out.barrel(on_ground(191.6, -826.6), 0x9c4636);
    for (i, (x, z)) in [(186.0, -818.0), (222.5, -827.5), (213.0, -799.5)].into_iter().enumerate() {
        palm(&mut out.shape, on_ground(x, z), 1.1, 40 + i as i32);
    }
    out.beacons.push((v3(241.5, STAGE + 2.8, -837.8), 0x5ad07a));
    out
}

fn boardwalk() -> Place {
    let mut out = Place::new("Bird hide", Vec2::new(270.0, -745.0));
    PIERS[11..16].iter().for_each(|b| out.pier(b));
    out.put(Brick::on(v3(217.4, -0.1, -756.0), [0.22, 1.0, 0.22], WHITE));
    out.board(&SIGNS[2]);
    let y = WALK;
    out.rail((228.0, -757.15), (264.35, -757.15), y);
    out.rail((228.0, -754.85), (262.05, -754.85), y);
    out.rail((264.35, -757.15), (264.35, -734.35), y);
    out.rail((262.05, -754.85), (262.05, -732.05), y);
    out.rail((262.05, -732.05), (318.0, -732.05), y);
    out.rail((264.35, -734.35), (318.0, -734.35), y);
    // The hide: a low wall all round to look over, posts and a roof.
    let hide = [318.1, -737.9, 327.9, -729.1];
    out.room(hide, y, 1.1, (West, -734.3, -732.1), (LOG, Look::Wood));
    for (x, z) in [(318.2, -737.8), (318.2, -729.2), (327.8, -737.8), (327.8, -729.2)] {
        out.put(Brick::on(v3(x, y, z), [0.2, 2.7, 0.2], LOG).look(Look::Wood));
    }
    out.gable(hide, y + 2.7, 1.6, 0x6a6a48, (LOG, Look::Wood));
    out.put(Brick::on(v3(323.0, y, -730.2), [5.0, 0.46, 0.5], PLANK).look(Look::Wood));
    out.bulb(v3(323.0, y + 2.5, -733.5), 1.8, 9.0);
    // Lamps stand in the mud beside the boards.
    for (x, z) in [(224.0, -753.6), (246.0, -758.0), (261.0, -742.0), (283.0, -731.2), (302.0, -735.2)] {
        let foot = on_ground(x, z);
        out.lamp(foot, y + 3.0 - foot.y, 10.0);
    }
    out
}

fn camp() -> Place {
    let mut out = Place::new("Camp Kingfisher", CAMP.at);
    // A gate over the track. One half stands open since somebody drove through.
    let way = (TRACK[3] - TRACK[2]).normalize();
    let (at, left, yaw) = (TRACK[2].lerp(TRACK[3], 0.55), Vec2::new(way.y, -way.x), way.x.atan2(way.y));
    let spot = |p: Vec2, y: f32| v3(p.x, y, p.y);
    for side in [-3.3, 3.3] {
        out.put(Brick::on(spot(at + left * side, -0.4), [0.3, 2.4, 0.3], LOG).look(Look::Wood));
    }
    for y in [0.35, 0.75, 1.15] {
        out.put(Brick::on(spot(at + left * 1.7, y), [3.0, 0.12, 0.08], WHITE).turned(yaw));
        out.put(Brick::on(spot(at - left * 3.3 - way * 1.6, y), [0.08, 0.12, 3.0], WHITE).turned(yaw));
    }
    out.board(&SIGNS[1]);

    let brown = 0x7a5f42;
    out.house([134.5, -950.0, 141.5, -944.5], 0.0, 2.6, North, brown, 0x4f5548, false);
    out.house([158.5, -950.0, 165.5, -944.5], 0.0, 2.6, North, brown, 0x4f5548, false);
    // The middle cabin's door is gone. Inside is a bunk.
    let cabin = [146.0, -952.0, 154.0, -946.0];
    out.room(cabin, 0.0, 2.7, (North, 149.2, 150.8), (brown, Look::Wood));
    out.gable(cabin, 2.7, 1.8, 0x4f5548, (brown, Look::Wood));
    out.put(Brick::on(v3(147.4, 0.0, -950.6), [2.1, 0.5, 0.95], PLANK).look(Look::Wood));
    out.put(Brick::on(v3(147.4, 0.5, -950.6), [2.0, 0.14, 0.9], 0x7f8f6a).airy());
    out.crate_(v3(153.1, 0.0, -951.1), 0.8, 0.0);
    out.bulb(v3(152.2, 2.35, -945.7), 0.17, 9.0);
    out.lamp(on_ground(130.0, -926.0), 4.6, 13.0);

    // The well, the flagpole without a flag, the cold fire with its logs.
    let well = on_ground(166.0, -932.0);
    out.shape.cone(well, [0.95, 0.95], 0.85, 8, (0x8a867a, Look::Masonry, PLAIN), true);
    out.put(Brick::on(well, [1.7, 0.85, 1.7], 0x8a867a).unseen());
    for x in [-0.95, 0.95] {
        out.put(Brick::on(well + v3(x, 0.0, 0.0), [0.14, 2.3, 0.14], LOG));
    }
    out.gable([164.9, -932.7, 167.1, -931.3], 2.3, 0.6, 0x4f5548, (LOG, Look::Wood));
    out.put(Brick::on(on_ground(141.0, -940.5), [0.12, 7.5, 0.12], WHITE));
    let fire = on_ground(158.0, -926.0);
    out.shape.cone(fire, [0.8, 0.6], 0.25, 7, (0x55524c, Look::Masonry, PLAIN), true);
    out.put(Brick::on(fire, [1.1, 0.25, 1.1], 0).unseen());
    for (x, z, yaw) in [(0.0, 2.2, FRAC_PI_2), (2.2, 0.0, 0.0), (-1.7, -1.6, 0.8)] {
        out.put(Brick::on(fire + v3(x, 0.0, z), [0.45, 0.42, 2.0], LOG).look(Look::Wood).turned(yaw));
    }
    out
}

/// A cabin only boats get to.
fn hummock() -> Place {
    let mut out = Place::new("", HUMMOCK.at);
    let (y, rect) = (HUMMOCK.top, [430.5, -843.0, 437.5, -837.5]);
    let grey = (0x6f6a5a, Look::Wood);
    out.room(rect, y, 2.6, (East, -841.0, -839.4), grey);
    out.gable(rect, y + 2.6, 1.6, 0x55483c, grey);
    out.put(Brick::on(v3(432.0, y, -842.2), [2.1, 0.5, 0.95], PLANK).look(Look::Wood));
    out.put(Brick::on(v3(431.4, y, -838.6), [1.2, 0.78, 0.8], LOG).look(Look::Wood));
    out.crate_(v3(436.6, y, -842.2), 0.8, 0.0);
    out.bulb(v3(434.0, y + 2.3, -840.2), 1.87, 8.0);
    out.barrel(v3(438.4, y, -837.9), 0x3f6f8c);
    out.lamp(v3(441.0, y, -836.0), 2.8, 10.0);
    out
}

fn lighthouse() -> Place {
    let mut out = Place::new("Gannet Light", LIGHTHOUSE.at);
    let y = LIGHTHOUSE.top;
    let foot = v3(LIGHT.x, y, LIGHT.z);
    land::path(&mut out.shape, &[Vec2::new(1047.0, -640.0), Vec2::new(1070.0, -640.5), Vec2::new(1094.0, -638.6)], 1.1, 0xa8a294);
    for i in 0..4 {
        let (r0, r1) = (3.2 - 0.3 * i as f32, 2.9 - 0.3 * i as f32);
        let (base, paint) = (foot + Vec3::Y * 5.0 * i as f32, if i % 2 == 0 { WHITE } else { RED });
        out.shape.cone(base, [r0, r1], 5.0, 10, (paint, Look::Stucco, PLAIN), false);
        for yaw in [0.0, FRAC_PI_4] {
            out.put(Brick::on(base, [r0 * 1.6, 5.0, r0 * 1.6], paint).turned(yaw).unseen());
        }
    }
    out.put(Brick::on(v3(foot.x, y, LIGHT.z + 3.2), [1.1, 2.1, 0.12], 0x3a4a44).airy());
    // The gallery with its railing, and the light under a red cap.
    let top = foot + Vec3::Y * 20.0;
    out.put(Brick::on(top, [7.2, 0.25, 7.2], 0x55585a).look(Look::Concrete));
    let floor = top.y + 0.25;
    for (a, b) in [((-1.0, -1.0), (1.0, -1.0)), ((-1.0, 1.0), (1.0, 1.0)), ((-1.0, -1.0), (-1.0, 1.0)), ((1.0, -1.0), (1.0, 1.0))] {
        let at = |(x, z): (f32, f32)| (LIGHT.x + 3.5 * x, LIGHT.z + 3.5 * z);
        out.rail(at(a), at(b), floor);
    }
    out.shape.cone(v3(LIGHT.x, floor, LIGHT.z), [1.2, 1.2], 2.0, 8, (GLOW, Look::Plain, LAMP), false);
    out.shape.cone(v3(LIGHT.x, floor + 2.0, LIGHT.z), [1.6, 0.0], 1.2, 8, (RED, Look::Sheet, PLAIN), false);
    // Its underside, from the glass out to the rim.
    out.shape.cone(v3(LIGHT.x, floor + 1.9, LIGHT.z), [1.2, 1.6], 0.1, 8, (RED, Look::Sheet, PLAIN), false);
    out.put(Brick::on(v3(LIGHT.x, floor, LIGHT.z), [2.0, 2.8, 2.0], RED).unseen());
    out.lamps.push(LIGHT.extend(12.0));

    out.house([1072.0, -636.0, 1080.0, -630.0], y, 2.7, East, WHITE, 0x8c4a3a, true);
    out.lamp(on_ground(1084.0, -634.5), 3.6, 13.0);
    // Low, because a lamp lights nothing more than 6 m below it, and the beach is steep.
    out.lamp(on_ground(1058.0, -638.4), 3.0, 10.0);
    out.pier(&PIERS[16]);
    out.lamp(v3(1020.4, STAGE, -638.8), 2.6, 10.0);
    out.beacons.push((v3(1020.4, STAGE + 2.8, -638.8), 0x5ad07a));
    out.board(&SIGNS[4]);
    for (i, (x, z)) in [(1068.0, -653.0), (1111.0, -628.0), (1108.0, -654.0), (1082.0, -622.0)].into_iter().enumerate() {
        palm(&mut out.shape, on_ground(x, z), 1.0, 60 + i as i32);
    }
    out
}

fn manor() -> Place {
    let mut out = Place::new("Merrow Key", MANOR.at);
    let y = MANOR.top;
    let stone = 0xc9c2b2;
    land::path(
        &mut out.shape,
        &[Vec2::new(985.0, 759.5), Vec2::new(1010.0, 760.0), Vec2::new(1040.0, 768.0), Vec2::new(1059.0, 770.0)],
        1.6,
        stone,
    );
    land::path(&mut out.shape, &[Vec2::new(1040.0, 742.0), Vec2::new(1041.0, 768.0)], 1.1, stone);

    // Two white floors under flat roofs, a lower wing, a porch on pillars towards the dock.
    let (main, wing) = ([1059.0, 763.0, 1085.0, 777.0], [1085.0, 765.0, 1095.0, 775.0]);
    for ([x0, z0, x1, z1], height) in [(main, 7.4), (wing, 3.8)] {
        let (x, z) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
        out.put(Brick::on(v3(x, y, z), [x1 - x0, height, z1 - z0], WHITE).look(Look::Stucco));
        out.put(Brick::on(v3(x, y + height, z), [x1 - x0 + 1.2, 0.35, z1 - z0 + 1.2], 0x5a5c5e).look(Look::Concrete));
    }
    for floor in [0.5, 4.2] {
        for i in 0..5 {
            let along = (i as f32 - 2.0) * 4.9;
            out.front(main, North, along, y + floor, [3.2, 2.3], PANE, LIT);
            out.front(main, South, along, y + floor, [3.2, 2.3], PANE, if i == 1 { DARK_GLASS } else { LIT });
        }
        for along in [-4.6, 4.6] {
            out.front(main, West, along, y + floor, [3.0, 2.3], PANE, LIT);
        }
    }
    out.front(main, West, 0.0, y, [2.2, 2.6], 0x6a4a34, PLAIN);
    out.front(wing, East, 0.0, y + 0.4, [6.0, 2.4], PANE, LIT);
    for z in [765.0, 768.2, 771.8, 775.0] {
        out.put(Brick::on(v3(1056.2, y, z), [0.4, 3.3, 0.4], WHITE).look(Look::Stucco));
    }
    out.put(Brick::on(v3(1057.2, y + 3.3, 770.0), [3.8, 0.3, 11.6], WHITE).look(Look::Stucco));

    // The pool is covered for the winter, hedges keep the wind out, and there is a pad for a helicopter.
    out.put(Brick::on(v3(1036.0, y, 782.0), [13.0, 0.18, 7.0], stone).look(Look::Paving));
    out.put(Brick::on(v3(1036.0, y + 0.18, 782.0), [11.0, 0.1, 5.0], 0x4a86a0).look(Look::Sheet));
    for (x, z, w, d) in [(1062.0, 794.0, 44.0, 1.0), (1072.0, 750.0, 34.0, 1.0), (1098.5, 770.0, 1.0, 24.0)] {
        out.put(Brick::on(v3(x, y - 0.1, z), [w, 1.3, d], 0x4f6b38).look(Look::Leaf));
    }
    out.put(Brick::on(v3(1040.0, y - 0.02, 735.0), [14.0, 0.05, 14.0], 0x6a6d70).look(Look::Concrete).airy());
    for (x, w, d) in [(-1.6, 0.6, 5.0), (1.6, 0.6, 5.0), (0.0, 2.6, 0.6)] {
        out.put(Brick::on(v3(1040.0 + x, y + 0.02, 735.0), [w, 0.03, d], WHITE).airy());
    }

    for (x, z) in [(1010.0, 757.4), (1052.0, 764.8), (1052.0, 775.6), (1048.6, 727.0), (1031.4, 743.6), (1044.0, 787.5), (1090.0, 780.0)] {
        out.lamp(on_ground(x, z), 3.6, 13.0);
    }
    PIERS[17..19].iter().for_each(|b| out.pier(b));
    for (x, z) in [(942.4, 748.4), (942.4, 770.6), (984.0, 757.7)] {
        out.lamp(v3(x, if x < 950.0 { STAGE } else { ground(Vec2::new(x, z)) }, z), 2.8, 10.0);
    }
    for z in [748.4, 770.6] {
        out.beacons.push((v3(942.4, STAGE + 3.0, z), 0xe05a4a));
    }
    for (i, (x, z)) in [
        (1018.0, 750.0),
        (1020.0, 772.0),
        (1026.0, 790.0),
        (1050.0, 751.0),
        (1092.0, 756.0),
        (1094.0, 787.0),
        (1056.0, 728.0),
        (1075.0, 731.0),
    ]
    .into_iter()
    .enumerate()
    {
        palm(&mut out.shape, on_ground(x, z), 1.15, 80 + i as i32);
    }
    out
}

/// The two piers of the ferry across the bay. Its stages at their ends are the ferry's own.
fn piers() -> Place {
    let mut out = Place::new("", Vec2::new(1270.0, -75.0));
    for (b, x, z) in [(&PIERS[19], 647.0, -148.9), (&PIERS[20], 1903.0, 1.1)] {
        out.pier(b);
        let far = if x < 1000.0 { b.high.x - 0.3 } else { b.low.x + 0.3 };
        for x in [x, (x + far) / 2.0] {
            out.lamp(v3(x, b.top(x), z), 2.8, 10.0);
        }
    }
    out
}

/// A small freighter that ran up the beach long ago and broke in two.
fn wreck() -> Place {
    let mut out = Place::new("Rust Bank", BARE.at);
    let (keel, yaw) = (on_ground(842.0, -790.0) - Vec3::Y * 0.35, 0.9_f32);
    let at = |x: f32, y: f32, z: f32| keel + v3(x * yaw.cos() + z * yaw.sin(), y, z * yaw.cos() - x * yaw.sin());
    let mut part = |x: f32, y: f32, z: f32, size: [f32; 3], turn: f32, colour: u32| {
        out.put(Brick::on(at(x, y, z), size, colour).look(Look::Sheet).turned(yaw + turn));
    };
    // The after part, open where it broke.
    part(0.0, 0.0, 0.0, [5.2, 0.45, 11.0], 0.0, shade(RUST, 0.7));
    // A plate has come down in front of it: the floor alone is higher than anybody steps.
    part(0.0, 0.0, 5.9, [3.2, 0.18, 0.8], 0.0, shade(RUST, 0.8));
    part(-2.6, 0.0, 0.0, [0.25, 3.3, 11.0], 0.0, RUST);
    part(2.6, 0.0, 0.0, [0.25, 3.3, 11.0], 0.0, RUST);
    part(0.0, 0.0, -5.6, [5.4, 3.3, 0.25], 0.0, shade(RUST, 1.1));
    part(0.0, 3.3, -3.4, [5.4, 0.2, 4.4], 0.0, shade(RUST, 0.85));
    part(0.0, 3.5, -3.6, [3.8, 2.3, 2.8], 0.0, 0xa9a08c);
    part(0.0, 5.8, -4.0, [0.9, 1.6, 0.9], 0.0, 0x8c3b2e);
    // The bow, a few metres on and turned away.
    part(-1.5, 0.0, 9.6, [0.25, 2.9, 5.4], 0.75, RUST);
    part(1.9, 0.0, 9.0, [0.25, 2.9, 5.4], -0.15, RUST);
    part(4.4, 0.0, 3.0, [1.6, 0.9, 1.1], 0.5, shade(RUST, 0.8));
    out.bulb(at(0.0, 2.9, -2.2), 0.4, 8.0);
    // The mast lies with its head on the sand.
    let mast = Brick::on(Vec3::ZERO, [0.22, 7.0, 0.22], 0x6a5a4a).turned(yaw).tilted(1.2);
    out.put(Brick { at: at(-5.5, 1.0, 2.3), ..mast });
    let post = on_ground(822.0, -808.0);
    out.lamp(post, 4.6, 15.0);
    out.beacons.push((post + Vec3::Y * 4.9, 0xf0c04a));
    for (i, (x, z)) in [(816.0, -794.0), (836.0, -811.0)].into_iter().enumerate() {
        palm(&mut out.shape, on_ground(x, z), 0.9, 100 + i as i32);
    }
    out
}
