//! What lies behind a shop's sales floor: the door for the staff, the safe, the recorder and the alarm box, and the camera over the
//! counter. Only where things are, and what is in the safe; `oc-interiors` builds the walls round it, the theft system works at it.

use crate::{
    buildings::Block,
    shops::{SHOPS, Shop},
};
use glam::{Vec2, Vec3};
use std::f32::consts::FRAC_PI_2;

/// A thing one works at: where one stands, and where the hands go. Across to the right, up, and in from the front wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub feet: Vec2,
    pub hands: Vec3,
}
const fn stand(across: f32, deep: f32, hands: [f32; 3]) -> Stand {
    Stand { feet: Vec2::new(across, deep), hands: Vec3::from_array(hands) }
}

#[derive(Debug)]
pub struct Back {
    pub shop: &'static str,
    /// Where the customer stands at the counter.
    counter: Vec2,
    /// Its inner walls.
    pub low: Vec2,
    pub high: Vec2,
    /// The door in the wall towards the front, from and to; it hangs at the first and opens inwards.
    pub door: [f32; 2],
    /// Behind the counter, at the drawer.
    pub till: Stand,
    pub safe: Stand,
    pub recorder: Stand,
    pub alarm: Stand,
    /// It hangs there and looks at the customer at the counter.
    pub camera: Vec3,
    /// The way of whoever works here, from the counter to the safe.
    pub way: &'static [Vec2],
    /// What the safe holds when it is full, and the seconds until it is again.
    pub money: (f32, f32),
    /// It is goods and not money: a pawnbroker pays for them.
    pub goods: Option<&'static str>,
    pub case: Option<Case>,
    pub refill: f32,
}

/// A glass case on the sales floor, along a wall, with goods in it: quick, and heard by everybody.
#[derive(Debug)]
pub struct Case {
    pub stand: Stand,
    /// What lies in it, and what a pawnbroker pays for all of it.
    pub what: &'static str,
    pub money: (f32, f32),
}
/// Its half length along the wall and across, and how high the cloth and the glass are.
pub const CASE: [f32; 2] = [0.8, 0.28];
pub const CLOTH: f32 = 0.88;
pub const GLASS: f32 = 1.04;

/// The camera sees so far, and this much to each side (cosine of 35 degrees).
pub const CAMERA_SEES: f32 = 12.0;
pub const CAMERA_WIDE: f32 = 0.82;
pub const DOOR_HIGH: f32 = 2.1;

pub static BACKS: [Back; 3] = [MARKET, BANK, JEWELLER];
const MARKET: Back = Back {
    shop: "market",
    counter: Vec2::new(0.0, 2.641),
    low: Vec2::new(2.0, 12.7),
    high: Vec2::new(8.6, 17.37),
    door: [2.6, 3.6],
    till: stand(-0.9, 4.3, [-0.9, 1.1, 3.5]),
    safe: stand(6.9, 16.05, [6.9, 0.75, 16.72]),
    recorder: stand(4.3, 16.1, [4.3, 0.95, 16.8]),
    alarm: stand(5.6, 13.35, [5.6, 1.45, 12.75]),
    camera: Vec3::new(0.0, 3.3, 9.0),
    way: &[
        Vec2::new(1.3, 4.6),
        Vec2::new(2.7, 6.0),
        Vec2::new(2.9, 11.5),
        Vec2::new(3.1, 13.6),
        Vec2::new(5.3, 14.6),
        Vec2::new(6.9, 16.05),
    ],
    money: (80.0, 100.0),
    goods: None,
    case: None,
    refill: 1500.0,
};
/// Beside the teller, who has to go round the counter and the ropes.
const BANK: Back = Back {
    shop: "bank-1",
    counter: Vec2::new(0.0, 12.716),
    low: Vec2::new(2.1, 10.7),
    high: Vec2::new(5.3, 15.37),
    door: [2.4, 3.4],
    till: stand(-0.9, 14.3, [-0.9, 1.1, 13.5]),
    safe: stand(4.6, 14.05, [4.6, 0.75, 14.72]),
    recorder: stand(3.1, 14.15, [3.1, 0.95, 14.85]),
    alarm: stand(4.4, 11.35, [4.4, 1.45, 10.75]),
    camera: Vec3::new(0.0, 3.1, 15.0),
    way: &[
        Vec2::new(-1.2, 14.6),
        Vec2::new(-2.6, 14.2),
        Vec2::new(-2.6, 11.2),
        Vec2::new(-1.6, 9.5),
        Vec2::new(2.9, 9.5),
        Vec2::new(2.9, 12.2),
        Vec2::new(4.6, 14.05),
    ],
    money: (250.0, 400.0),
    goods: None,
    case: None,
    refill: 3000.0,
};
/// The whole width of the shop behind a partition.
const JEWELLER: Back = Back {
    shop: "jeweller",
    counter: Vec2::new(-1.0, 3.885),
    low: Vec2::new(-3.95, 11.6),
    high: Vec2::new(4.0, 17.76),
    door: [2.3, 3.3],
    till: stand(0.1, 6.95, [0.1, 1.1, 6.0]),
    safe: stand(-1.8, 16.4, [-1.8, 0.75, 17.1]),
    recorder: stand(1.6, 16.4, [1.6, 0.95, 17.1]),
    alarm: stand(0.4, 12.3, [0.4, 1.45, 11.65]),
    camera: Vec3::new(-1.0, 3.3, 10.4),
    way: &[
        Vec2::new(-0.4, 7.5),
        Vec2::new(2.2, 9.4),
        Vec2::new(2.8, 11.0),
        Vec2::new(2.8, 12.7),
        Vec2::new(0.0, 15.0),
        Vec2::new(-1.8, 16.4),
    ],
    money: (160.0, 280.0),
    goods: Some("Tray of rings"),
    case: Some(Case { stand: stand(2.95, 3.6, [3.7, 0.95, 3.6]), what: "Handful of watches", money: (90.0, 170.0) }),
    refill: 3000.0,
};

pub fn of(shop: &str) -> Option<&'static Back> {
    BACKS.iter().find(|b| b.shop == shop)
}

impl Back {
    pub fn shop(&self) -> &'static Shop {
        SHOPS.iter().find(|s| s.id == self.shop).expect("a back room belongs to a shop")
    }
    /// A place in the world.
    pub fn at(&self, p: Vec2) -> Vec2 {
        let (shop, out) = (self.shop(), self.shop().out());
        shop.counter + (p - self.counter) * Vec2::new(out, -out)
    }
    /// The same with a height over the floor.
    pub fn point(&self, p: Vec3, floor: f32) -> Vec3 {
        let at = self.at(Vec2::new(p.x, p.z));
        Vec3::new(at.x, floor + p.y, at.y)
    }
    pub fn from(&self, p: Vec2) -> Vec2 {
        let (shop, out) = (self.shop(), self.shop().out());
        self.counter + (p - shop.counter) * Vec2::new(out, -out)
    }
    /// The way one looks who works at this, as a yaw.
    pub fn yaw(&self, s: &Stand) -> f32 {
        crate::places::facing(self.at(s.feet), self.at(Vec2::new(s.hands.x, s.hands.z)))
    }
    pub fn holds(&self, p: Vec2) -> bool {
        let l = self.from(p);
        l.cmpge(self.low).all() && l.cmple(self.high).all()
    }
    /// The middle of the staff's door.
    pub fn door_at(&self) -> Vec2 {
        self.at(Vec2::new((self.door[0] + self.door[1]) / 2.0, self.low.y))
    }

    /// The leaf of the staff's door, turned inwards by `open` from 0 to 1; in the way unless it is open.
    pub fn leaf(&self, open: f32, floor: f32) -> Vec<Block> {
        let wide = self.door[1] - self.door[0];
        // Right back against the wall beside it, where it is out of everybody's way.
        let wide_open = FRAC_PI_2 + ((self.door[0] - self.low.x - 0.06) / wide).clamp(0.0, 1.0).asin();
        let turned = Leaf { hinge: Vec2::new(self.door[0], self.low.y - 0.05), turn: open * wide_open, solid: open < 0.5 };
        vec![
            turned.block(self, [0.01, wide - 0.01], [0.02, DOOR_HIGH - 0.02], 0.05, 0x5b6b5d, floor),
            turned.block(self, [wide - 0.14, wide - 0.06], [0.98, 1.06], 0.14, 0xb9bcc0, floor),
        ]
    }
    /// The door of the safe, on the side of the hands; it turns towards whoever stands there.
    pub fn safe_door(&self, open: f32, floor: f32) -> Vec<Block> {
        let h = self.safe.hands;
        let turned = Leaf { hinge: Vec2::new(h.x - 0.31, h.z), turn: -open * FRAC_PI_2 * 1.15, solid: false };
        vec![
            turned.block(self, [0.0, 0.62], [0.12, 0.98], 0.05, 0x4a5058, floor),
            turned.block(self, [0.26, 0.38], [0.56, 0.68], 0.11, 0xc9ccd0, floor),
            turned.block(self, [0.46, 0.5], [0.46, 0.62], 0.11, 0xc9a94e, floor),
        ]
    }
    /// What lies in the case, `left` of it from 0 to 1, under its glass or among the pieces of it.
    pub fn goods(&self, broken: bool, left: f32, floor: f32) -> Vec<Block> {
        let Some(case) = &self.case else { return Vec::new() };
        let (h, [long, wide]) = (case.stand.hands, CASE);
        let mut out = Vec::new();
        // Along the wall, up, and away from it.
        let mut put = |a: f32, up: [f32; 2], o: f32, size: [f32; 2], colour: u32| {
            let centre = self.point(Vec3::new(h.x - o, (up[0] + up[1]) / 2.0, h.z + a), floor);
            out.push(Block { centre, size: Vec3::new(size[1], up[1] - up[0], size[0]), yaw: 0.0, colour, solid: false });
        };
        for i in 0..10 {
            if (i as f32 + 0.5) / 10.0 > left {
                continue;
            }
            let (a, o) = ((i / 2) as f32 * 0.3 - 0.6, (i % 2) as f32 * 0.24 - 0.12);
            let (strap, face) = if i % 3 == 1 { (0xb9bcc0, 0xf0ead8) } else { (0xd9a93a, 0x2a2f3a) };
            put(a, [CLOTH, CLOTH + 0.03], o, [0.05, 0.17], strap);
            put(a, [CLOTH + 0.03, CLOTH + 0.055], o, [0.09, 0.09], face);
        }
        if broken {
            for i in 0..9 {
                let (a, o) = (i as f32 * 0.17 - 0.68, ((i * 5) % 7) as f32 * 0.07 - 0.21);
                put(a, [CLOTH, CLOTH + 0.015], o, [0.05 + (i % 3) as f32 * 0.02, 0.04], 0xcfe6ec);
            }
        } else {
            // The light on the pane.
            for (a, long) in [(-0.35, 0.05), (-0.24, 0.02), (0.4, 0.04)] {
                put(a, [GLASS - 0.012, GLASS - 0.006], 0.0, [long, 2.0 * wide - 0.04], 0xe4f3f6);
            }
        }
        for (a, o, size) in [
            (0.0, wide, [2.0 * long, 0.025]),
            (0.0, -wide, [2.0 * long, 0.025]),
            (long, 0.0, [0.025, 2.0 * wide]),
            (-long, 0.0, [0.025, 2.0 * wide]),
        ] {
            put(a, [GLASS - 0.025, GLASS], o, size, 0xc9a94e);
        }
        out
    }
    /// A small lamp on the recorder and one on the alarm box and the camera: green runs, dark does not.
    pub fn lamp(&self, at: Vec3, on: bool, floor: f32) -> Block {
        let colour = if on { 0x5cf07a } else { 0x3a2020 };
        Block { centre: self.point(at, floor), size: Vec3::splat(0.05), yaw: 0.0, colour, solid: false }
    }
}

/// Boxes on a leaf that turns about a hinge.
struct Leaf {
    hinge: Vec2,
    turn: f32,
    solid: bool,
}
impl Leaf {
    fn block(&self, back: &Back, along: [f32; 2], up: [f32; 2], thick: f32, colour: u32, floor: f32) -> Block {
        let way = Vec2::new(self.turn.cos(), self.turn.sin());
        let middle = self.hinge + way * (along[0] + along[1]) / 2.0;
        let out = back.shop().out();
        let world = Vec2::new(way.x, -way.y) * out;
        Block {
            centre: back.point(Vec3::new(middle.x, (up[0] + up[1]) / 2.0, middle.y), floor),
            size: Vec3::new(along[1] - along[0], up[1] - up[0], thick),
            yaw: (-world.y).atan2(world.x),
            colour,
            solid: self.solid,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_back_room_lies_behind_its_counter() {
        for b in &BACKS {
            let shop = b.shop();
            assert!(b.at(b.counter).distance(shop.counter) < 0.01);
            let l = b.from(shop.keeper);
            assert!(l.y > b.counter.y && b.at(l).distance(shop.keeper) < 0.01);
            for s in [&b.safe, &b.recorder, &b.alarm] {
                assert!(b.holds(b.at(s.feet)), "{s:?}");
            }
            assert!(!b.holds(b.at(b.till.feet)));
            assert_eq!(b.way.last(), Some(&b.safe.feet), "the way ends where the safe is opened");
            assert!(b.way[0].distance(l) < 2.0);
            if let Some(c) = &b.case {
                assert!(!b.holds(b.at(c.stand.feet)) && b.at(c.stand.feet).distance(shop.counter) < 6.0);
                assert!(b.goods(false, 1.0, 0.0).len() > b.goods(false, 0.0, 0.0).len());
            }
            // Shut, the leaf fills the doorway; open, it stands beside it.
            let (shut, open) = (b.leaf(0.0, 0.0), b.leaf(1.0, 0.0));
            assert!(shut[0].solid && Vec2::new(shut[0].centre.x, shut[0].centre.z).distance(b.door_at()) < 0.1);
            assert!(!open[0].solid && b.from(Vec2::new(open[0].centre.x, open[0].centre.z)).x < b.door[0] + 0.05);
        }
    }
}
