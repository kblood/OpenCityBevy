//! Houses the player can own and walk into, and what one does there: a bed, clothes, food, a shower, news, and a cabinet for weapons.
//! Four of them stand on empty ground and are built here; the flat over the first garage is the city's own. The interiors crate
//! furnishes them from the same list of things, so that what one sees is what one uses.

use crate::buildings::Block;
use glam::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI};

/// What a thing in a house is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Does {
    Bed,
    Wardrobe,
    Fridge,
    Coffee,
    Shower,
    Tv,
    Guns,
    // These need no thing in a house.
    /// Eats what is in the hand.
    Eat,
    /// Takes something off a shelf.
    Take,
}
/// Which way the front of a thing looks, for somebody who has come in at the front door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faces {
    /// To the front door.
    Door,
    Right,
    /// To the back wall.
    Back,
    Left,
}
#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub does: Does,
    /// The middle of the thing, or of its side at the wall: across to the right, and in from the front wall.
    pub at: Vec2,
    pub faces: Faces,
}
const fn thing(does: Does, across: f32, deep: f32, faces: Faces) -> Thing {
    Thing { does, at: Vec2::new(across, deep), faces }
}

/// A sofa or chair before the television: so far from its middle one sits, towards its front.
pub const SEAT: f32 = 0.16;
/// From the sofa to the television.
pub const WATCH: f32 = 2.75;

#[derive(Clone, Copy, Debug)]
pub struct Colours {
    pub walls: u32,
    pub trim: u32,
    pub roof: u32,
    pub door: u32,
}
#[derive(Clone, Copy, Debug)]
pub struct House {
    /// The id of the home.
    pub id: &'static str,
    /// The middle of the front wall's outer side.
    pub front: Vec2,
    /// 1 when the front looks to +z, -1 when it looks to -z.
    pub out: f32,
    /// Between the inner sides of the walls.
    pub wide: f32,
    pub deep: f32,
    /// The height of the floor.
    pub floor: f32,
    /// None: the city has built it.
    pub built: Option<Colours>,
}

const CURB: f32 = oc_city::export::CURB;
/// A step above a paved lot, whose paving and painted lines would lie over the boards.
const RAISED: f32 = CURB + 0.1;
/// Everything goes so far down into the ground.
const FOOT: f32 = -0.12;
pub const WALL: f32 = 0.2;
/// The ceiling over the floor.
pub const HIGH: f32 = 2.7;
/// The front door: its width and height. It is in the middle.
pub const DOOR: Vec2 = Vec2::new(1.1, 2.15);
const EAVES: f32 = 3.0;
const GLASS: u32 = 0x2b3a44;
const STONE: u32 = 0x8d8a82;

pub const WREN: &str = "wren-flat";
/// Nobody can buy this one: somebody lives there.
pub const STRANGER: &str = "strangers-house";
/// On the top storey of a block of flats: one takes the lift.
pub const ALDER: &str = "alder";
/// The flats on a top storey that are for sale: his to walk into, and not somebody else's to break into.
pub const FOR_SALE: [&str; 4] = [ALDER, "harrow-flat", "tern-flat", "tidewater-flat"];
pub fn for_sale(id: &str) -> bool {
    FOR_SALE.contains(&id)
}
pub const HOUSES: [House; 17] = [
    // The room beside the first garage, by the inner sides of its walls.
    House { id: WREN, front: Vec2::new(224.435, 15.58), out: -1.0, wide: 6.77, deep: 12.74, floor: CURB, built: None },
    House {
        id: "marsh-cabin",
        front: Vec2::new(-580.0, 98.0),
        out: 1.0,
        wide: 6.4,
        deep: 6.2,
        floor: RAISED,
        built: Some(Colours { walls: 0x7d6a50, trim: 0x4f4334, roof: 0x50584a, door: 0x4d6b57 }),
    },
    House {
        id: "gull-cabin",
        front: Vec2::new(578.0, -31.0),
        out: 1.0,
        wide: 6.6,
        deep: 6.4,
        floor: 0.0,
        built: Some(Colours { walls: 0xd9d6c8, trim: 0x4c7f96, roof: 0x5b7480, door: 0xd98a45 }),
    },
    House {
        id: "ibis-bungalow",
        front: Vec2::new(458.0, -292.0),
        out: -1.0,
        wide: 9.4,
        deep: 7.6,
        floor: RAISED,
        built: Some(Colours { walls: 0xe0c69a, trim: 0xf0e8d6, roof: 0xa65b3f, door: 0x2f6f6b }),
    },
    // Beside its garage.
    House {
        id: "heron-house",
        front: Vec2::new(296.0, -622.0),
        out: 1.0,
        wide: 13.6,
        deep: 8.8,
        floor: 0.0,
        built: Some(Colours { walls: 0xe9e5da, trim: 0x33383c, roof: 0x3b3f43, door: 0x7a4a2c }),
    },
    House {
        id: STRANGER,
        front: Vec2::new(404.0, -291.155),
        out: -1.0,
        wide: 9.4,
        deep: 7.6,
        floor: RAISED,
        built: Some(Colours { walls: 0xa9b7a4, trim: 0xf2eee2, roof: 0x5a4a42, door: 0x8a2f36 }),
    },
    // Its door is on the landing, and its windows look to the street.
    top_flat(ALDER, 344.5, 167.64, 1.0),
    // The same in the other blocks downtown, where somebody lives.
    top_flat("flat-ledger", 404.27, 43.55, 1.0),
    top_flat("flat-brindle", 552.54, 43.55, 1.0),
    top_flat("flat-ibis", 557.61, 290.53, 1.0),
    top_flat("flat-wren", 410.58, 91.94, -1.0),
    top_flat("flat-coral", 559.75, 91.94, -1.0),
    top_flat("flat-egret", 347.73, 214.83, -1.0),
    top_flat("flat-heron", 558.85, 341.73, -1.0),
    // Larkhaven: the top storey of three blocks across the bay, for sale. Each door is on its landing, as alder's.
    top_flat("harrow-flat", 1983.57, 43.55, 1.0),
    top_flat("tern-flat", 2166.29, 151.75, 1.0),
    top_flat("tidewater-flat", 2247.87, 262.65, 1.0),
];
const fn top_flat(id: &'static str, x: f32, z: f32, out: f32) -> House {
    House { id, front: Vec2::new(x, z), out, wide: 12.0, deep: 10.02, floor: 17.06, built: None }
}
/// The homes of others, which are locked and can be broken into.
pub fn strangers() -> impl Iterator<Item = &'static House> {
    HOUSES.iter().filter(|h| h.id == STRANGER || h.upstairs() && !for_sale(h.id))
}
pub fn find(id: &str) -> Option<&'static House> {
    HOUSES.iter().find(|h| h.id == id)
}

impl House {
    /// On the top storey of a block, with its windows in the back wall.
    pub fn upstairs(&self) -> bool {
        self.floor > 10.0
    }
    pub fn half(&self) -> f32 {
        self.wide / 2.0
    }
    /// A place in the world, by the way to the right and in from the inner side of the front wall.
    pub fn at(&self, across: f32, deep: f32) -> Vec2 {
        self.front + Vec2::new(across, -deep - WALL) * self.out
    }
    /// The other way.
    pub fn from(&self, p: Vec2) -> Vec2 {
        let way = (p - self.front) * self.out;
        Vec2::new(way.x, -way.y - WALL)
    }
    /// The inner corners.
    pub fn corners(&self) -> (Vec2, Vec2) {
        let (a, b) = (self.at(-self.half(), 0.0), self.at(self.half(), self.deep));
        (a.min(b), a.max(b))
    }
    /// Whether somebody whose feet are here is in it, and not on another storey.
    pub fn has(&self, at: Vec3) -> bool {
        (at.y - self.floor).abs() < 1.5 && self.holds(Vec2::new(at.x, at.z))
    }
    pub fn holds(&self, p: Vec2) -> bool {
        let l = self.from(p);
        l.x.abs() < self.half() && (0.0..self.deep).contains(&l.y)
    }

    /// Everything one can use. All the houses of our own have it in the same order round the walls, whatever their size.
    pub fn things(&self) -> [Thing; 7] {
        use Does::*;
        let (w, d) = (self.half() - 0.05, self.deep - 0.05);
        if self.id == WREN {
            return [
                thing(Bed, 2.6, 10.9, Faces::Door),
                thing(Wardrobe, -w, 7.7, Faces::Right),
                thing(Guns, w, 8.7, Faces::Left),
                thing(Fridge, -w, 6.6, Faces::Right),
                thing(Coffee, -w, 5.2, Faces::Right),
                thing(Shower, -w + 0.55, d - 0.55, Faces::Door),
                thing(Tv, -w, 3.2, Faces::Right),
            ];
        }
        if self.upstairs() {
            // The windows are in the back wall, so everything but the television stands at the others.
            return [
                thing(Bed, -w + 0.6, 1.05, Faces::Back),
                thing(Wardrobe, -w, 3.2, Faces::Right),
                thing(Guns, w, 2.6, Faces::Left),
                thing(Fridge, w, 4.4, Faces::Left),
                thing(Coffee, w, 5.9, Faces::Left),
                thing(Shower, w - 0.55, 0.55, Faces::Back),
                thing(Tv, 0.0, d, Faces::Door),
            ];
        }
        [
            thing(Bed, -w + 0.6, d - 1.05, Faces::Door),
            thing(Wardrobe, -w, d - 3.0, Faces::Right),
            thing(Guns, -w, 1.0, Faces::Right),
            thing(Fridge, w, 1.0, Faces::Left),
            thing(Coffee, w, 2.4, Faces::Left),
            thing(Shower, w - 0.55, d - 0.55, Faces::Door),
            thing(Tv, 0.0, d, Faces::Door),
        ]
    }
    /// Where the player stands or sits to use a thing, and the way they look, as a yaw.
    pub fn spot(&self, t: &Thing) -> (Vec2, f32) {
        let ahead = ahead(t.faces);
        let (at, look) = match t.does {
            // On the edge of the bed that is away from the wall.
            Does::Bed => {
                let side = -t.at.x.signum();
                (t.at + Vec2::new(side * 0.36, 0.2), Vec2::new(side, 0.0))
            }
            Does::Shower => (t.at, ahead),
            // The sofa stands before it.
            Does::Tv => (t.at + ahead * (WATCH - SEAT), -ahead),
            Does::Coffee | Does::Wardrobe => (t.at + ahead * 1.05, -ahead),
            Does::Fridge | Does::Guns | Does::Eat | Does::Take => (t.at + ahead * 1.15, -ahead),
        };
        // Forward is (sin yaw, cos yaw) in the world.
        let to = Vec2::new(look.x, -look.y) * self.out;
        (self.at(at.x, at.y), to.x.atan2(to.y))
    }
    /// Where somebody stands who can use a thing: before it, on the floor.
    pub fn reach(&self, t: &Thing) -> Vec2 {
        let at = match t.does {
            Does::Bed => t.at + Vec2::new(-t.at.x.signum() * 1.0, 0.2),
            Does::Tv => t.at + ahead(t.faces) * (WATCH - 1.0),
            Does::Shower => t.at + ahead(t.faces) * 0.9,
            _ => t.at + ahead(t.faces) * 1.15,
        };
        self.at(at.x, at.y)
    }

    fn block(&self, low: [f32; 3], high: [f32; 3], colour: u32) -> Block {
        let (low, high) = (Vec3::from(low), Vec3::from(high));
        let middle = (low + high) / 2.0;
        let at = self.at(middle.x, middle.z);
        Block {
            centre: Vec3::new(at.x, self.floor + middle.y, at.y),
            size: high - low,
            yaw: 0.0,
            colour,
            // What ends at the floor is what one walks on.
            solid: (high.y > 0.3 || high.y == 0.0) && low.y < 5.0,
        }
    }

    /// Walls, roof and what is at them: across, up and in from the inner side of the front wall.
    pub fn blocks(&self) -> Vec<Block> {
        let Some(c) = self.built else { return Vec::new() };
        let (w, d, t, gap) = (self.half(), self.deep, WALL, DOOR.x / 2.0);
        let mut all = Vec::new();
        let mut put = |low, high, colour| all.push(self.block(low, high, colour));
        put([-w - t, FOOT, -t], [-gap, EAVES, 0.0], c.walls);
        put([gap, FOOT, -t], [w + t, EAVES, 0.0], c.walls);
        put([-gap, DOOR.y, -t], [gap, EAVES, 0.0], c.walls);
        put([-w - t, FOOT, 0.0], [-w, EAVES, d], c.walls);
        put([w, FOOT, 0.0], [w + t, EAVES, d], c.walls);
        put([-w - t, FOOT, d], [w + t, EAVES, d + t], c.walls);
        // The roof stands out over the walls, and further over the door.
        put([-w - 0.6, EAVES, -0.7], [w + 0.6, EAVES + 0.16, d + 0.6], c.trim);
        put([-w - 0.45, EAVES + 0.16, -0.55], [w + 0.45, EAVES + 0.42, d + 0.45], c.roof);
        put([-w * 0.72, EAVES + 0.42, 0.6], [w * 0.72, EAVES + 0.68, d - 0.7], c.roof);
        // A chimney.
        put([w * 0.5, EAVES + 0.42, d * 0.7], [w * 0.5 + 0.55, EAVES + 1.35, d * 0.7 + 0.55], STONE);
        // The frame of the door, a porch on two posts, and a flat stone before it.
        for x in [-gap - 0.12, gap] {
            put([x, FOOT, -t - 0.05], [x + 0.12, DOOR.y, -t], c.trim);
        }
        put([-gap - 0.12, DOOR.y, -t - 0.05], [gap + 0.12, DOOR.y + 0.12, -t], c.trim);
        put([-1.6, 2.5, -t - 1.7], [1.6, 2.62, -t], c.roof);
        for x in [-1.5, 1.4] {
            put([x, FOOT, -t - 1.6], [x + 0.1, 2.5, -t - 1.5], c.trim);
        }
        put([-1.6, FOOT, -t - 1.7], [1.6, if self.floor == RAISED { 0.0 } else { 0.02 }, -t], STONE);
        if self.floor == RAISED {
            put([-w - t, FOOT, -t], [w + t, 0.0, d + t], STONE);
        }
        // Windows with a frame, on the outside only: within, the furniture stands before them.
        let mut window = |x: f32, wide: f32| {
            put([x - wide / 2.0 - 0.08, 0.92, -t - 0.04], [x + wide / 2.0 + 0.08, 2.18, -t - 0.01], c.trim);
            put([x - wide / 2.0, 1.0, -t - 0.06], [x + wide / 2.0, 2.1, -t - 0.02], GLASS);
            put([x - 0.03, 1.0, -t - 0.08], [x + 0.03, 2.1, -t - 0.02], c.trim);
        };
        let room = w - 1.7;
        let count = (room / 2.2).floor().max(1.0) as usize;
        for i in 0..count {
            let x = 1.7 + (i as f32 + 0.5) * room / count as f32;
            window(-x, (room / count as f32 - 0.5).clamp(0.9, 1.9));
            window(x, (room / count as f32 - 0.5).clamp(0.9, 1.9));
        }
        all
    }
    /// The leaf of the front door, turned inwards by `open` from 0 to 1. It is in nobody's way unless it is shut.
    pub fn door(&self, open: f32) -> Vec<Block> {
        let Some(c) = self.built else { return Vec::new() };
        let turn = open * FRAC_PI_2 * 1.05;
        // From the hinge, on the left of whoever comes in.
        let along = Vec2::new(turn.cos(), turn.sin());
        let hinge = Vec2::new(-DOOR.x / 2.0, -WALL / 2.0);
        let leaf = |from: f32, to: f32, low: f32, high: f32, thick: f32, colour: u32| {
            let at = hinge + along * (from + to) / 2.0;
            let at = self.at(at.x, at.y);
            let way = Vec2::new(along.x, -along.y) * self.out;
            let centre = Vec3::new(at.x, self.floor + (low + high) / 2.0, at.y);
            Block { centre, size: Vec3::new(to - from, high - low, thick), yaw: (-way.y).atan2(way.x), colour, solid: open == 0.0 }
        };
        vec![
            leaf(0.02, DOOR.x - 0.02, 0.02, DOOR.y - 0.02, 0.06, c.door),
            leaf(0.3, DOOR.x - 0.3, 1.35, 1.85, 0.08, GLASS),
            leaf(DOOR.x - 0.16, DOOR.x - 0.08, 0.98, 1.06, 0.16, 0xc9a94e),
        ]
    }
    /// Somebody here would be hit by the door.
    pub fn in_doorway(&self, p: Vec2) -> bool {
        let l = self.from(p);
        l.x.abs() < DOOR.x / 2.0 + 0.35 && (-0.6..DOOR.x + 0.3).contains(&l.y)
    }
    /// The way somebody looks who comes in.
    pub fn inwards(&self) -> f32 {
        if self.out > 0.0 { PI } else { 0.0 }
    }
}
/// Across and in.
pub(crate) fn ahead(faces: Faces) -> Vec2 {
    match faces {
        Faces::Door => Vec2::new(0.0, -1.0),
        Faces::Right => Vec2::new(1.0, 0.0),
        Faces::Back => Vec2::new(0.0, 1.0),
        Faces::Left => Vec2::new(-1.0, 0.0),
    }
}

/// A front door that opens for its owner and shuts behind them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Leaf {
    /// 0 shut, 1 open.
    pub open: f32,
    wants: bool,
}
impl Leaf {
    const OPENS: f32 = 1.9;
    const SHUTS: f32 = 2.6;
    /// Turned in this many seconds.
    const TAKES: f32 = 0.55;

    /// `far` from the doorway. True when it moved.
    pub fn tick(&mut self, far: f32, blocked: bool, dt: f32) -> bool {
        self.wants = far < if self.wants { Self::SHUTS } else { Self::OPENS };
        let to = if self.wants { 1.0 } else { 0.0 };
        if to < self.open && blocked {
            return false;
        }
        let before = self.open;
        self.open += (to - self.open).clamp(-dt / Self::TAKES, dt / Self::TAKES);
        self.open != before
    }
}

// ---- the larder -------------------------------------------------------------------------------------------------------------

/// A fridge holds this many meals.
pub const MEALS: u32 = 12;
/// What one of them gives, and a cup of coffee.
pub const MEAL: f32 = 30.0;
pub const CUP: f32 = 8.0;
/// Seconds to eat, to drink, to wash.
pub const EATS: f32 = 6.0;
pub const DRINKS: f32 = 4.5;
pub const WASHES: f32 = 7.0;
/// He wakes at this hour.
pub const WAKES: f32 = 7.0;

/// The day and hour on which somebody wakes who goes to bed now.
pub fn morning(day: u32, hour: f32) -> (u32, f32) {
    if hour < WAKES - 1.0 { (day, WAKES) } else { (day + 1, WAKES) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_house_knows_its_inside_from_its_outside() {
        for h in &HOUSES {
            let p = h.at(1.0, 2.0);
            assert!(h.holds(p) && h.from(p).distance(Vec2::new(1.0, 2.0)) < 1e-3, "{}", h.id);
            assert!(!h.holds(h.at(0.0, -0.5)) && h.in_doorway(h.at(0.0, 0.1)), "{}", h.id);
            let (low, high) = h.corners();
            assert!((high - low).distance(Vec2::new(h.wide, h.deep)) < 1e-3);
            for t in h.things() {
                let (spot, _) = h.spot(&t);
                assert!(h.holds(spot) && h.holds(h.reach(&t)), "{}: {t:?}", h.id);
            }
        }
        // The city's room, as the interiors have measured it.
        let (low, high) = find(WREN).unwrap().corners();
        assert!(low.distance(Vec2::new(221.05, 15.78)) < 0.01 && high.distance(Vec2::new(227.82, 28.52)) < 0.01, "{low} {high}");
    }

    #[test]
    fn whoever_uses_a_thing_looks_at_it() {
        for h in &HOUSES {
            for t in h.things().iter().filter(|t| !matches!(t.does, Does::Bed | Does::Shower)) {
                let (spot, yaw) = h.spot(t);
                let to = (h.at(t.at.x, t.at.y) - spot).normalize();
                assert!(to.dot(Vec2::new(yaw.sin(), yaw.cos())) > 0.99, "{}: {t:?}", h.id);
            }
        }
    }

    #[test]
    fn the_door_opens_for_who_comes_and_waits_for_who_stands_in_it() {
        let mut leaf = Leaf::default();
        let run = |leaf: &mut Leaf, far, blocked| (0..60).filter(|_| leaf.tick(far, blocked, 1.0 / 60.0)).count();
        assert_eq!((run(&mut leaf, 5.0, false), leaf.open), (0, 0.0));
        assert!(run(&mut leaf, 1.5, false) > 20 && leaf.open == 1.0);
        assert_eq!((run(&mut leaf, 2.4, false), leaf.open), (0, 1.0), "no flutter at the edge");
        assert_eq!((run(&mut leaf, 4.0, true), leaf.open), (0, 1.0));
        run(&mut leaf, 4.0, false);
        assert_eq!(leaf.open, 0.0);
        let h = &HOUSES[1];
        assert!(h.door(0.0)[0].solid && !h.door(0.3)[0].solid);
        // Open, it lies along the way in; shut, across it.
        let across = |open| h.from(Vec2::new(h.door(open)[0].centre.x, h.door(open)[0].centre.z));
        assert!(across(0.0).x.abs() < 0.01 && across(1.0).x < -0.5 && across(1.0).y > 0.3, "{} {}", across(0.0), across(1.0));
    }

    #[test]
    fn one_wakes_in_the_morning() {
        assert_eq!((morning(3, 23.0), morning(3, 2.0), morning(3, 8.0)), ((4, 7.0), (3, 7.0), (4, 7.0)));
    }
}
