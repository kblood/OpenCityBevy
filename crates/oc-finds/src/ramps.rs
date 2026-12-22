//! Fifteen ramps of timber: where they stand, what they are built of, and what a first clean landing pays.
//!
//! They stand on grass, lawns, sand and one roof, off every lane, parking place and pavement, with a clear run and a clear landing.
//! The joined game's tests hold them against the city, the missions and the hideouts.

use glam::{Vec2, Vec3};
use oc_city::collide::{Kind, Obb};
use std::f32::consts::FRAC_PI_4;

/// Metres up for one metre ahead.
pub const SLOPE: f32 = 0.26;
/// Between the two kerbs.
pub const WIDTH: f32 = 4.8;
const KERB: f32 = 0.15;
const THICK: f32 = 0.12;
const WALL: f32 = 0.7;

#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    pub name: &'static str,
    /// The middle of the upper edge, on the map.
    pub lip: Vec2,
    /// Its way in eighths of a circle: 0 is south, 2 east, 4 north, 6 west.
    pub way: u8,
    /// What it stands on, and how high it rises over that.
    pub base: f32,
    pub high: f32,
    /// Dollars for the first clean landing.
    pub pays: i64,
}

const fn r(name: &'static str, x: f32, z: f32, way: u8, high: f32, pays: i64) -> Ramp {
    Ramp { name, lip: Vec2::new(x, z), way, base: 0.0, high, pays }
}

/// The save keeps them by their number: add new ones at the end only.
pub const RAMPS: [Ramp; 15] = [
    // Across the road to the wetland, from its west side, and well past the ranger's hut.
    r("The Front Door", -12.0, -658.0, 2, 2.0, 200),
    r("Back Garden", -398.0, -621.0, 0, 2.0, 200),
    r("Alder Hop", -200.5, -324.0, 0, 2.0, 250),
    r("Out of the Park", 502.0, -224.0, 1, 1.8, 250),
    r("Late for Work", -620.0, -522.0, 2, 2.0, 200),
    r("Garden Party", -316.0, -372.0, 2, 1.8, 250),
    r("Last Exit", -4.0, 625.0, 4, 2.0, 200),
    r("Wet Sand", 543.0, -284.0, 5, 1.8, 250),
    r("Fence? What Fence?", -738.8, -150.0, 6, 2.6, 400),
    r("Sandpiper", 572.0, -300.0, 4, 2.4, 300),
    r("Lunch Break", 124.0, 193.0, 0, 1.6, 300),
    r("Service Entrance", 364.0, 340.0, 2, 1.8, 300),
    r("Southern Comfort", 300.0, 560.0, 6, 2.2, 250),
    r("Long Weeds", -450.0, 570.0, 2, 2.2, 250),
    Ramp { name: "Top Deck, No Brakes", lip: Vec2::new(32.0, 312.0), way: 4, base: 13.36, high: 1.8, pays: 600 },
];

/// A board, a beam or a lamp of a ramp or of Odile's cart, to draw, and to run into when it has a kind.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub centre: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    /// Below 0 the far end is the higher one.
    pub pitch: f32,
    /// 0xRRGGBB.
    pub colour: u32,
    /// It shines at night.
    pub lamp: bool,
    pub solid: Option<Kind>,
}
impl Part {
    pub fn obb(&self) -> Option<Obb> {
        self.solid.map(|kind| Obb::new(self.centre, self.size, self.yaw, self.pitch, kind))
    }
}

const BOARDS: [u32; 2] = [0xa8_8456, 0x93_7148];
const LIP: u32 = 0xe9_b62e;
const SIDES: u32 = 0x6f_5436;
pub const AMBER: u32 = 0xff_b648;

impl Ramp {
    pub fn yaw(&self) -> f32 {
        self.way as f32 * FRAC_PI_4
    }
    pub fn ahead(&self) -> Vec2 {
        let (sin, cos) = self.yaw().sin_cos();
        Vec2::new(sin, cos)
    }
    pub fn length(&self) -> f32 {
        self.high / SLOPE
    }
    /// The top of the boards, `along` metres past the lip; before it the number is below 0.
    pub fn level(&self, along: f32) -> f32 {
        self.base + self.high + along * SLOPE
    }
    /// From metres past the lip and to the left of the middle to the map.
    pub fn place(&self, along: f32, left: f32) -> Vec2 {
        let f = self.ahead();
        self.lip + f * along + Vec2::new(f.y, -f.x) * left
    }
    /// The other way round.
    pub fn local(&self, p: Vec2) -> (f32, f32) {
        let (f, d) = (self.ahead(), p - self.lip);
        (d.dot(f), d.dot(Vec2::new(f.y, -f.x)))
    }

    pub fn parts(&self) -> Vec<Part> {
        let (yaw, length) = (self.yaw(), self.length());
        let on = |along: f32, left: f32, y: f32| {
            let p = self.place(along, left);
            Vec3::new(p.x, y, p.y)
        };
        let mut out = Vec::new();
        // The boards lie in one plane, so that no wheel feels where one ends.
        let (pitch, count) = (-SLOPE.atan(), (length / 1.6).round() as usize);
        let one = length / count as f32;
        let down = THICK / 2.0 * (1.0 + SLOPE * SLOPE).sqrt();
        for i in 0..count {
            let along = -length + (i as f32 + 0.5) * one;
            out.push(Part {
                centre: on(along, 0.0, self.level(along) - down),
                size: Vec3::new(WIDTH, THICK, one * (1.0 + SLOPE * SLOPE).sqrt()),
                yaw,
                pitch,
                colour: if i + 1 == count { LIP } else { BOARDS[i % 2] },
                lamp: false,
                solid: Some(Kind::Floor),
            });
        }
        // The kerbs reach down to the ground and close the sides. Each rises a little over the lower end of its boards.
        let steps = length.ceil() as usize;
        let one = length / steps as f32;
        for i in 0..steps {
            let along = -length + (i as f32 + 0.5) * one;
            let high = self.level(along - one / 2.0) + 0.2 - self.base;
            for side in [-1.0, 1.0] {
                out.push(Part {
                    centre: on(along, side * (WIDTH + KERB) / 2.0, self.base + high / 2.0),
                    size: Vec3::new(KERB, high, one),
                    yaw,
                    pitch: 0.0,
                    colour: SIDES,
                    lamp: false,
                    solid: Some(Kind::Solid),
                });
            }
        }
        // The wall under the lip stops who comes from behind. Only its lower half is solid: a long truck's nose is over the lip while
        // its middle is still far down the ramp.
        let top = self.high - 0.3;
        for (low, high, solid) in [(0.0, WALL, Some(Kind::Solid)), (WALL, top, None)] {
            out.push(Part {
                centre: on(-0.3, 0.0, self.base + (low + high) / 2.0),
                size: Vec3::new(WIDTH, high - low, 0.12),
                yaw,
                pitch: 0.0,
                colour: SIDES,
                lamp: false,
                solid,
            });
        }
        out.extend(self.lamps().map(|centre| Part {
            centre,
            size: Vec3::splat(0.16),
            yaw,
            pitch: 0.0,
            colour: AMBER,
            lamp: true,
            solid: None,
        }));
        out
    }

    /// What one reads before it, with the longest jump so far. The name is last: where the picture is small only its end is cut.
    pub fn hint(&self, best: Option<f32>) -> String {
        let name = self.name.to_uppercase();
        match best {
            Some(best) => format!("BEST {best:.0} M · {name}"),
            None => format!("FULL SPEED! {} · {name}", crate::book::dollars(self.pays)),
        }
    }

    /// Two lamps on the kerbs at the lip, and two at the foot.
    pub fn lamps(&self) -> [Vec3; 4] {
        [(-0.3, -1.0), (-0.3, 1.0), (0.3 - self.length(), -1.0), (0.3 - self.length(), 1.0)].map(|(along, side)| {
            let p = self.place(along, side * (WIDTH + KERB) / 2.0);
            Vec3::new(p.x, self.level(along) + 0.26, p.y)
        })
    }
}

/// Odile's cart: a box on wheels with a lantern on it.
pub fn cart() -> Vec<Part> {
    use crate::crickets::{CART, CART_AT};
    let part = |by: [f32; 3], size: [f32; 3], colour, lamp, solid| Part {
        centre: CART_AT + Vec3::from(by),
        size: Vec3::from(size),
        yaw: 0.0,
        pitch: 0.0,
        colour,
        lamp,
        solid,
    };
    let mut out = vec![
        part([0.0, CART.y / 2.0 + 0.05, 0.0], [CART.x, CART.y - 0.1, CART.z], 0x3f_6b5a, false, None),
        part([0.0, CART.y, 0.0], [CART.x + 0.1, 0.06, CART.z + 0.1], 0xb0_8d3c, false, None),
        part([0.0, CART.y / 2.0, 0.0], [CART.x + 0.1, CART.y + 0.06, CART.z + 0.1], 0, false, Some(Kind::Solid)),
        part([0.0, CART.y + 0.18, 0.4], [0.2, 0.3, 0.2], AMBER, true, None),
        part([0.1, CART.y + 0.08, -0.1], [0.1, 0.1, 0.26], 0xc9_a24a, false, None),
        part([-0.2, CART.y + 0.08, -0.35], [0.1, 0.1, 0.26], 0x9f_8a5a, false, None),
    ];
    for (x, z) in [(-0.4, -0.45), (0.4, -0.45), (-0.4, 0.45), (0.4, 0.45)] {
        out.push(part([x, 0.16, z], [0.08, 0.32, 0.32], 0x2a_2622, false, None));
    }
    out
}

/// Everything of ours that one can run into or drive on.
pub fn solids() -> impl Iterator<Item = Obb> {
    RAMPS.iter().flat_map(Ramp::parts).chain(cart()).filter_map(|p| p.obb())
}
