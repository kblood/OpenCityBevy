//! The animal shelter: a small house with a yard full of dogs on a free lot of the corridor, who can be had there and when, and the
//! menus of the shelter and of the player's own dog.

use crate::{breeds::dogs, creature::Luck, wants::Block};
use glam::{Vec2, Vec3};
use oc_beasts::{Field, Habits, Herd, Model, Pose, Stable};
use oc_city::collide::World;
use std::ops::Range;

/// The middle of the house, and its half size.
const HOUSE: (Vec2, Vec2) = (Vec2::new(-164.0, -425.0), Vec2::new(6.0, 4.5));
const HIGH: f32 = 3.6;
/// The yard, from corner to corner. The back of it has a roof.
const YARD: (Vec2, Vec2) = (Vec2::new(-157.0, -430.0), Vec2::new(-144.0, -414.4));
const ROOFED: f32 = -418.6;
const FENCE: f32 = 1.05;
/// Before the door, and before the gate: from here one asks for a dog.
pub const DOOR: Vec2 = Vec2::new(-164.0, -430.6);
pub const GATE: Vec2 = Vec2::new(-150.5, -431.2);
/// Where the lamp over the door hangs, over the ground.
pub const LAMP: Vec3 = Vec3::new(-161.6, 2.75, -429.75);
const REACH: f32 = 2.6;
pub const OPEN: Range<f32> = 8.0..20.0;
/// What the shelter asks for, from whoever has it.
pub const GIFT: i64 = 40;
/// Dogs that wait for somebody.
pub const GUESTS: usize = 4;

pub const NAMES: [&str; 24] = [
    "BISCUIT", "PICKLE", "MOSS", "PEPPER", "WAFFLE", "BRIAR", "TOAST", "JUNIPER", "CLOVER", "BANDIT", "NOODLE", "RUSTY", "DOMINO", "HAZEL",
    "OTIS", "MABEL", "SCOUT", "GIZMO", "TRUFFLE", "COMET", "BUTTONS", "SAGE", "PIP", "CRUMPET",
];

pub fn is_open(hour: f32) -> bool {
    OPEN.contains(&hour)
}

/// Whether somebody stands at the door or the gate.
pub fn is_at_desk(at: Vec3, ground: f32) -> bool {
    let p = Vec2::new(at.x, at.z);
    (at.y - ground).abs() < 1.5 && (p.distance(DOOR) < REACH || p.distance(GATE) < REACH)
}

/// A dog that waits for somebody.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Guest {
    pub breed: usize,
    pub name: usize,
}

/// Who is there on a day: other ones every three days, and never two of a breed.
pub fn guests(day: u32) -> [Guest; GUESTS] {
    let mut luck = Luck(0x5E17 ^ (u64::from(day / 3) * 7919));
    let (n, m) = (dogs().len(), NAMES.len());
    let (breed, name) = (luck.below(n), luck.below(m));
    // Steps without a common divisor meet nobody twice.
    std::array::from_fn(|i| Guest { breed: (breed + i * 5) % n, name: (name + i * 7) % m })
}

/// The yard with its dogs, who live there as a herd does.
pub fn yard(all: &[Guest], solids: &World, seed: u64) -> (Herd, Vec<Model>) {
    let models: Vec<Model> = all.iter().map(|g| dogs()[g.breed].model.clone()).collect();
    let inset = Vec2::splat(0.7);
    let field = Field::rect(YARD.0 + inset, Vec2::new(YARD.1.x - 0.7, ROOFED - 0.3));
    let habits = Habits {
        walk: 1.2,
        run: 5.0,
        eats: Pose::Low,
        rests: Pose::Sit,
        shy: 0.0,
        day: [0.12, 0.42, 0.2, 0.26],
        ..Habits::of(&models[0].build)
    };
    let mut herd = Herd::new(field, habits, seed);
    herd.stable = Some(Stable {
        inside: Field::rect(Vec2::new(YARD.0.x + 0.7, ROOFED + 0.3), YARD.1 - inset),
        door: Vec2::new((YARD.0.x + YARD.1.x) / 2.0, ROOFED),
    });
    for (i, m) in models.iter().enumerate() {
        herd.add(i as u16, &m.build, solids);
    }
    (herd, models)
}

/// House, fence, roof and sign on ground of this height.
pub fn blocks(ground: f32) -> Vec<Block> {
    let mut all = Vec::with_capacity(90);
    let mut put = |x: [f32; 2], y: [f32; 2], z: [f32; 2], colour: u32, solid: bool| {
        let (low, high) = (Vec3::new(x[0], y[0] + ground, z[0]), Vec3::new(x[1], y[1] + ground, z[1]));
        all.push(Block { centre: (low + high) / 2.0, size: high - low, yaw: 0.0, colour, solid });
    };
    let (wall, trim, roof, wood, dark, white) = (0xd9cdb4, 0x4f7a78, 0x8a4a3a, 0x9a7a54, 0x2d2a28, 0xefeadd);
    let (low, high) = (HOUSE.0 - HOUSE.1, HOUSE.0 + HOUSE.1);
    let front = low.y;

    // The house: walls, a band at the foot, a flat roof with an edge, a door under a canopy, and windows to the street and the yard.
    put([low.x, high.x], [-0.3, HIGH], [low.y, high.y], wall, true);
    put([low.x - 0.04, high.x + 0.04], [-0.1, 0.45], [low.y - 0.04, high.y + 0.04], trim, false);
    put([low.x - 0.25, high.x + 0.25], [HIGH, HIGH + 0.22], [low.y - 0.25, high.y + 0.25], roof, true);
    let x = DOOR.x;
    put([x - 0.62, x + 0.62], [0.0, 2.3], [front - 0.07, front], white, false);
    put([x - 0.5, x + 0.5], [0.0, 2.18], [front - 0.1, front], trim, false);
    put([x - 0.28, x + 0.28], [1.25, 1.95], [front - 0.12, front], 0x9fc0c4, false);
    put([x - 1.0, x + 1.0], [2.5, 2.6], [front - 1.0, front], roof, false);
    put([x - 0.9, x + 0.9], [-0.05, 0.06], [front - 0.9, front], 0x8f8b84, false);
    for wx in [low.x + 1.6, high.x - 1.6] {
        put([wx - 0.85, wx + 0.85], [0.95, 2.25], [front - 0.06, front], white, false);
        put([wx - 0.75, wx + 0.75], [1.05, 2.15], [front - 0.09, front], 0x6f949c, false);
        put([wx - 0.03, wx + 0.03], [1.05, 2.15], [front - 0.11, front], white, false);
    }
    // A bench for who has to think it over.
    put([low.x + 0.8, low.x + 2.4], [0.38, 0.46], [front - 0.75, front - 0.35], wood, true);
    put([low.x + 0.9, low.x + 1.0], [0.0, 0.38], [front - 0.7, front - 0.4], dark, false);
    put([low.x + 2.2, low.x + 2.3], [0.0, 0.38], [front - 0.7, front - 0.4], dark, false);

    // The sign over the roof: a paw, seen from the street.
    let (sx, sy, sz) = (HOUSE.0.x + 3.4, HIGH + 1.35, front - 0.02);
    for px in [sx - 0.8, sx + 0.8] {
        put([px - 0.05, px + 0.05], [HIGH, HIGH + 0.5], [sz + 0.02, sz + 0.12], dark, false);
    }
    put([sx - 1.1, sx + 1.1], [sy - 1.0, sy + 1.0], [sz, sz + 0.12], white, true);
    let mut pad = |dx: f32, dy: f32, w: f32, h: f32| {
        // Both ways, for who comes along the back.
        put([sx + dx - w, sx + dx + w], [sy + dy - h, sy + dy + h], [sz - 0.03, sz + 0.15], trim, false);
    };
    pad(0.0, -0.42, 0.42, 0.2);
    pad(0.0, -0.2, 0.28, 0.16);
    for (dx, dy) in [(-0.62, 0.02), (-0.24, 0.36), (0.24, 0.36), (0.62, 0.02)] {
        pad(dx, dy, 0.14, 0.2);
    }

    // The fence: two boards all round, posts, and a gate in another colour. The house closes one side.
    let (a, b) = YARD;
    let t = 0.05;
    for (y0, y1) in [(0.12, 0.5), (0.68, FENCE)] {
        put([a.x, GATE.x - 0.8], [y0, y1], [a.y - t, a.y + t], wood, true);
        put([GATE.x + 0.8, b.x], [y0, y1], [a.y - t, a.y + t], wood, true);
        put([GATE.x - 0.8, GATE.x + 0.8], [y0, y1], [a.y - t, a.y + t], trim, true);
        put([b.x - t, b.x + t], [y0, y1], [a.y, b.y], wood, true);
        put([a.x, b.x], [y0, y1], [b.y - t, b.y + t], wood, true);
        put([a.x - t, a.x + t], [y0, y1], [a.y, b.y], wood, true);
    }
    let mut post = |x: f32, z: f32, high: f32| put([x - 0.07, x + 0.07], [-0.1, high], [z - 0.07, z + 0.07], 0x7a5f40, false);
    for i in 0..=4 {
        let x = a.x + (b.x - a.x) * i as f32 / 4.0;
        post(x, a.y, FENCE + 0.1);
    }
    for i in 1..=3 {
        post(b.x, a.y + (ROOFED - a.y) * i as f32 / 4.0, FENCE + 0.1);
        post(a.x, a.y + (ROOFED - a.y) * i as f32 / 4.0, FENCE + 0.1);
    }
    for x in [a.x, (a.x + b.x) / 2.0, b.x] {
        post(x, ROOFED, 2.15);
        post(x, b.y, 2.15);
    }
    // The roof over the back, boxes to sleep in, a trough and a ball.
    put([a.x - 0.2, b.x + 0.2], [2.15, 2.27], [ROOFED - 0.3, b.y + 0.2], roof, true);
    put([a.x, b.x], [FENCE, 2.15], [b.y - 0.04, b.y + 0.04], wall, true);
    for i in 0..4 {
        let x = a.x + 2.0 + 3.0 * i as f32;
        put([x - 0.6, x + 0.6], [0.0, 0.12], [b.y - 1.0, b.y - 0.15], [0x8d5a4a, 0x55708a, 0x6f7f4a, 0x9a7f3a][i], false);
    }
    put([b.x - 1.6, b.x - 0.5], [0.0, 0.18], [a.y + 0.5, a.y + 0.9], 0x7d868a, false);
    put([b.x - 1.52, b.x - 0.58], [0.15, 0.19], [a.y + 0.57, a.y + 0.83], 0x5b8fa8, false);
    all
}

// ---- the menus ----------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
}

/// What comes of a key in a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Nothing,
    Moved,
    Leave,
    /// This dog, with this name.
    Adopt(Guest),
    Stroke,
    Throw,
    /// Wait here, or come along again.
    Wait,
    Home,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    /// The dogs of the shelter.
    List { guests: [Guest; GUESTS], row: usize },
    /// One of them, and what it will be called.
    One { guests: [Guest; GUESTS], of: usize, name: usize, row: usize },
    /// The player's own.
    Own { row: usize },
}

/// A row: its text, what stands at its right end, and whether it can't be chosen.
pub type Row = (String, String, bool);

/// What somebody with so much gives.
pub fn gift(cash: i64) -> i64 {
    cash.clamp(0, GIFT)
}

impl Page {
    pub fn row(&self) -> usize {
        match self {
            Page::List { row, .. } | Page::One { row, .. } | Page::Own { row } => *row,
        }
    }
    /// The mouse may choose a row, too.
    pub fn choose(&mut self, to: usize) {
        let n = self.count();
        match self {
            Page::List { row, .. } | Page::One { row, .. } | Page::Own { row } => *row = to.min(n - 1),
        }
    }
    fn count(&self) -> usize {
        match self {
            Page::List { .. } => GUESTS,
            Page::One { .. } => 2,
            Page::Own { .. } => 4,
        }
    }

    pub fn title(&self, name: &str) -> String {
        match self {
            Page::List { .. } => "WET NOSE ANIMAL SHELTER".into(),
            Page::One { guests, of, .. } => dogs()[guests[*of].breed].name.into(),
            Page::Own { .. } => name.into(),
        }
    }
    /// `with_me`: the player's own dog comes along now.
    pub fn rows(&self, cash: i64, with_me: bool) -> Vec<Row> {
        match self {
            Page::List { guests, .. } => guests.iter().map(|g| (NAMES[g.name].into(), dogs()[g.breed].name.into(), false)).collect(),
            Page::One { name, .. } => {
                let price = match gift(cash) {
                    0 => "FREE".into(),
                    n => format!("${n}"),
                };
                vec![("NAME".into(), format!("< {} >", NAMES[*name]), false), ("TAKE IT HOME".into(), price, false)]
            }
            Page::Own { .. } => {
                let wait = if with_me { "WAIT HERE" } else { "COME ALONG" };
                ["PET", "THROW THE BALL", wait, "GO HOME"].map(|t| (t.into(), String::new(), false)).into()
            }
        }
    }
    pub fn note(&self) -> &'static str {
        match self {
            Page::List { .. } => "All of them are good dogs",
            Page::One { .. } => "Left and right choose a name. The shelter lives on gifts: what you can spare, up to $40",
            Page::Own { .. } => "It rides along, barks at who is after you, and always finds you again",
        }
    }

    pub fn press(&mut self, key: Key) -> Deed {
        let n = self.count();
        let at = self.row();
        match (key, &mut *self) {
            (Key::Up, _) => self.choose((at + n - 1) % n),
            (Key::Down, _) => self.choose((at + 1) % n),
            (Key::Back, Page::One { guests, of, .. }) => *self = Page::List { guests: *guests, row: *of },
            (Key::Back, _) => return Deed::Leave,
            (Key::Accept, Page::List { guests, row }) => {
                *self = Page::One { guests: *guests, of: *row, name: guests[*row].name, row: 1 };
            }
            (Key::Accept, Page::One { guests, of, name, row: 1 }) => return Deed::Adopt(Guest { breed: guests[*of].breed, name: *name }),
            (Key::Right | Key::Accept, Page::One { name, row: 0, .. }) => *name = (*name + 1) % NAMES.len(),
            (Key::Left, Page::One { name, row: 0, .. }) => *name = (*name + NAMES.len() - 1) % NAMES.len(),
            (Key::Accept, Page::Own { row }) => return [Deed::Stroke, Deed::Throw, Deed::Wait, Deed::Home][*row],
            _ => return Deed::Nothing,
        }
        Deed::Moved
    }
}
