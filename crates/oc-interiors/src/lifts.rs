//! What is above the ground: a lift in every block of flats and in the towers, the landing it goes to, a flat, and a hut on the roof.
//! A shaft is no shaft: a cabin stands at each stop, all alike, and whoever is in one is in the next when its door opens.

use crate::{
    Piece, Skin,
    kit::Looks,
    rooms::{Kind, Room, side},
};
use oc_city::export::{BoxRow, City, SOLID};

/// Half the width of a cabin, how deep it is, and its height.
pub const HALF: f32 = 0.9;
pub const DEEP: f32 = 1.85;
pub const HIGH: f32 = 2.45;
/// The wall with its door.
pub const FRONT: f32 = 0.1;
/// Half the width of the opening, and its height.
pub const GAP: f32 = 0.55;
pub const LINTEL: f32 = 2.1;
/// This tower has a lift of its own, to people who want to be left alone.
pub(crate) const OWN_LIFT: &str = "Sawgrass Tower";

/// One place where a lift stops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop {
    /// Index of its room.
    pub room: usize,
    pub words: &'static str,
}
#[derive(Clone, Debug)]
pub struct Shaft {
    pub stops: Vec<Stop>,
    /// Metres in a second.
    pub speed: f32,
}

impl Room {
    /// Where the cabin of a lift stands in this room, across; it is at the back wall.
    pub fn cabin(&self) -> Option<f32> {
        match self.kind {
            Kind::Flats => Some(-3.6),
            Kind::Landing => Some(-2.1625),
            Kind::Tower if self.name != OWN_LIFT => Some(-7.0),
            Kind::Roof => Some(0.0),
            _ => None,
        }
    }
    /// Whether it is over the ground floor.
    pub fn upstairs(&self) -> bool {
        matches!(self.kind, Kind::Landing | Kind::Apartment | Kind::Roof)
    }
}

/// Every lift: the ground floor first, the roof last.
pub fn shafts(rooms: &[Room]) -> Vec<Shaft> {
    let of = |kind: Kind| rooms.iter().enumerate().filter(move |(_, r)| r.kind == kind && r.cabin().is_some()).map(|(i, _)| i);
    // They were built in the same order.
    let mut roofs = of(Kind::Roof);
    let stop = |room, words| Stop { room, words };
    let mut all = Vec::new();
    for ((street, landing), roof) in of(Kind::Flats).zip(of(Kind::Landing)).zip(roofs.by_ref()) {
        all.push(Shaft { stops: vec![stop(street, "Street"), stop(landing, "Fifth floor"), stop(roof, "Roof")], speed: 5.0 });
    }
    for (street, roof) in of(Kind::Tower).zip(roofs) {
        all.push(Shaft { stops: vec![stop(street, "Street"), stop(roof, "Roof")], speed: 12.0 });
    }
    all
}

/// The door of a flat on a landing, across and deep, at the wall it is in.
#[derive(Clone, Copy, Debug)]
pub struct Neighbour {
    pub across: f32,
    pub deep: f32,
    pub looks: Looks,
    pub number: &'static str,
    /// It opens: behind it is the flat that is for sale.
    pub real: bool,
}
pub fn neighbours(room: &Room) -> Vec<Neighbour> {
    if room.kind != Kind::Landing {
        return Vec::new();
    }
    let (w, back) = (room.half() - 0.05, room.depth() - 0.05);
    let door = |across, deep, looks, number| Neighbour { across, deep, looks, number, real: false };
    let front = Neighbour { real: !room.doors.is_empty(), ..door(1.63, 0.05, Looks::In, "51") };
    vec![front, door(-w, 1.7, Looks::Right, "52"), door(w, 2.4, Looks::Left, "53"), door(1.5, back, Looks::Out, "54")]
}

const PLASTER: u32 = 0xbfb39e;
const STONE: u32 = 0x8f8c84;
/// The storey behind the windows of the flat, across: from, to, and from which height.
pub const WINDOWS: [([f32; 2], [f32; 2]); 4] =
    [([-5.5, -3.1], [0.0, 2.1]), ([-2.1, -0.5], [0.9, 2.3]), ([0.9, 2.5], [0.9, 2.3]), ([3.9, 5.5], [0.9, 2.3])];

/// Builds the huts on the roofs, and makes room for the flat: the city has a painted wall behind the windows of every storey.
pub fn raise(city: &mut City, rooms: &[Room]) {
    for room in rooms {
        match room.kind {
            Kind::Roof => {
                let (w, t, d) = (HALF, FRONT, DEEP);
                for (low, high, colour) in [
                    ([-w - t, 0.0, -t], [-w, HIGH, d + t], PLASTER),
                    ([w, 0.0, -t], [w + t, HIGH, d + t], PLASTER),
                    ([-w, 0.0, d], [w, HIGH, d + t], PLASTER),
                    ([-w, 0.0, -t], [-GAP, HIGH, 0.0], PLASTER),
                    ([GAP, 0.0, -t], [w, HIGH, 0.0], PLASTER),
                    ([-GAP, LINTEL, -t], [GAP, HIGH, 0.0], PLASTER),
                    ([-w - 0.25, HIGH, -0.6], [w + 0.25, HIGH + 0.16, d + 0.25], STONE),
                ] {
                    put(city, room.piece(low, high, colour, Skin::Plain, crate::ALL));
                }
            }
            Kind::Apartment => {
                let (w, d, top) = (room.half(), room.depth(), room.height() + 0.2);
                let (low, high) = (room.low.x, room.high.x);
                for tile in &mut city.tiles {
                    let mut rest = Vec::new();
                    tile.boxes.retain_mut(|b| {
                        let ([x, y, z], [wide, ..]) = (b.centre, b.size);
                        let here = b.flags & SOLID == 0
                            && b.colour == PLASTER
                            && wide > 20.0
                            && (room.floor..room.floor + 3.0).contains(&y)
                            && (room.low.y..room.high.y).contains(&z)
                            && x - wide / 2.0 < low
                            && x + wide / 2.0 > high;
                        for (from, to) in [(x - wide / 2.0, low), (high, x + wide / 2.0)] {
                            if here {
                                let mut half = b.clone();
                                (half.centre[0], half.size[0]) = ((from + to) / 2.0, to - from);
                                rest.push(half);
                            }
                        }
                        !here
                    });
                    tile.boxes.append(&mut rest);
                }
                let gap = GAP;
                for (low, high) in [
                    ([-w - 0.2, 0.0, 0.0], [-w, top, d]),
                    ([w, 0.0, 0.0], [w + 0.2, top, d]),
                    ([-w - 0.2, 0.0, -0.2], [-gap, top, 0.0]),
                    ([gap, 0.0, -0.2], [w + 0.2, top, 0.0]),
                    ([-gap, 2.15, -0.2], [gap, top, 0.0]),
                ] {
                    put(city, room.piece(low, high, PLASTER, Skin::Plain, crate::ALL));
                }
            }
            _ => {}
        }
    }
}

/// Into the tile it stands on.
fn put(city: &mut City, p: Piece) {
    let (x, z) = (p.centre.x, p.centre.z);
    let here = |b: &oc_city::export::Bounds| (b.min_x..b.max_x).contains(&x) && (b.min_z..b.max_z).contains(&z);
    let Some(tile) = city.tiles.iter_mut().find(|t| here(&t.bounds)) else { return };
    let (centre, size) = (p.centre.into(), p.size.into());
    tile.boxes.push(BoxRow { centre, size, yaw: 0.0, pitch: 0.0, colour: p.colour, flags: SOLID | 4, facade: -1 });
}

const STEEL: u32 = 0xa9adae;
const PANEL: u32 = 0x8f9496;
const LAMP: u32 = 0xf0b04a;

/// The cabin in a room, with its walls where the room is wider: from `left` on they close it to the wall.
pub fn cabin(room: &Room) -> Vec<Piece> {
    let Some(a) = room.cabin() else { return Vec::new() };
    let (d, top) = (room.depth() - DEEP, room.height());
    let deep = room.depth();
    let mut all = Vec::new();
    let mut put = |low: [f32; 3], high: [f32; 3], (colour, skin): (u32, Skin), faces: u8, solid: bool| {
        let mut p = room.piece([a + low[0], low[1], low[2]], [a + high[0], high[1], high[2]], colour, skin, faces);
        p.solid = solid;
        all.push(p);
    };
    if room.kind != Kind::Roof {
        let style = room.kind.style();
        // Along the whole back there is but one lift that goes; beside the towers' others it all stands out from the wall.
        let (l, r) = if room.kind == Kind::Tower { (-3.2, 3.2) } else { (-room.half() - a, HALF + FRONT) };
        let f = d - FRONT;
        for (low, high) in [([l, 0.0, f], [-GAP, top, d]), ([GAP, 0.0, f], [r, top, d]), ([-GAP, LINTEL, f], [GAP, top, d])] {
            put(low, high, style.wall, side::FRONT, true);
        }
        for (low, high) in [([l, 0.0], [-GAP, 0.14]), ([GAP, 0.0], [r, 0.14])] {
            put([low[0], low[1], f - 0.02], [high[0], high[1], f], (style.trim, Skin::Plain), side::FRONT | side::TOP, false);
        }
        put([-HALF - FRONT, 0.0, d], [-HALF, top, deep], style.wall, side::LEFT, true);
        put([HALF, 0.0, d], [HALF + FRONT, top, deep], style.wall, 0, true);
        put([r - 0.02, 0.0, f], [r, top, deep], style.wall, side::RIGHT, true);
        if room.kind == Kind::Tower {
            put([l, 0.0, f], [l + 0.02, top, deep], style.wall, side::LEFT, true);
        }
        // Its frame, the lamp over it, and the button.
        for x in [[-GAP - 0.1, -GAP], [GAP, GAP + 0.1]] {
            put([x[0], 0.0, f - 0.03], [x[1], LINTEL + 0.1, f], (style.trim, Skin::Plain), 0b11_0011, false);
        }
        put([-GAP, LINTEL, f - 0.03], [GAP, LINTEL + 0.1, f], (style.trim, Skin::Plain), 0b11_1000 & !side::BACK, false);
        put([-0.09, LINTEL + 0.18, f - 0.05], [0.09, LINTEL + 0.3, f], (LAMP, Skin::Glow), crate::ALL, false);
        put([GAP + 0.16, 1.02, f - 0.03], [GAP + 0.27, 1.26, f], (STEEL, Skin::Plain), crate::ALL, false);
        put([GAP + 0.19, 1.12, f - 0.04], [GAP + 0.24, 1.17, f - 0.03], (LAMP, Skin::Glow), side::FRONT, false);
        put([-HALF, HIGH, d], [HALF, HIGH + 0.05, deep], (PANEL, Skin::Plain), side::UNDER, true);
    } else {
        put([-HALF, HIGH - 0.02, d], [HALF, HIGH, deep], (PANEL, Skin::Plain), side::UNDER, false);
    }
    // The inside is the same at every stop, so nobody sees that it is another.
    let steel = (STEEL, Skin::Plain);
    let t = 0.03;
    put([-HALF, 0.0, d], [HALF, 0.014, deep], (0x55524c, Skin::Plain), side::TOP, false);
    put([-HALF, 0.0, d], [-HALF + t, HIGH, deep], steel, side::RIGHT, false);
    put([HALF - t, 0.0, d], [HALF, HIGH, deep], steel, side::LEFT, false);
    put([-HALF, 0.0, deep - t], [HALF, HIGH, deep], steel, side::FRONT, false);
    put([-HALF, 0.0, d], [-GAP, HIGH, d + t], steel, side::BACK, false);
    put([GAP, 0.0, d], [HALF, HIGH, d + t], steel, side::BACK, false);
    put([-GAP, LINTEL, d], [GAP, HIGH, d + t], steel, side::BACK, false);
    // Seams of the panels, a mirror, a rail, the buttons.
    for x in [-0.32, 0.3] {
        put([x, 0.1, deep - t - 0.004], [x + 0.02, HIGH - 0.05, deep - t], (0x6f7476, Skin::Plain), side::FRONT, false);
    }
    put([-0.55, 1.1, deep - t - 0.02], [0.55, 1.95, deep - t], (0x9fb9c2, Skin::Glass), side::FRONT, false);
    put([-0.8, 0.92, deep - 0.09], [0.8, 0.96, deep - 0.05], (0x55585a, Skin::Plain), crate::ALL, false);
    put([HALF - t - 0.02, 0.95, d + 0.3], [HALF - t, 1.5, d + 0.55], (0x6f7476, Skin::Plain), crate::ALL, false);
    for i in 0..4 {
        let u = 1.02 + i as f32 * 0.11;
        let lit = if i == 3 { LAMP } else { 0xe6dfc8 };
        put([HALF - t - 0.03, u, d + 0.39], [HALF - t - 0.02, u + 0.06, d + 0.46], (lit, Skin::Glow), side::LEFT, false);
    }
    put([-0.45, HIGH - 0.05, d + 0.5], [0.45, HIGH - 0.02, d + 1.3], (0xffffff, Skin::Lamp), side::UNDER | 0b11_0011, false);
    all
}

/// The walls of the rooms that the city has not built, and the inner sides of front walls: the city's are bare.
pub fn walls(room: &Room) -> Vec<Piece> {
    let (w, d, top) = (room.half(), room.depth(), room.height());
    let style = room.kind.style();
    let mut all = Vec::new();
    let mut put = |low: [f32; 3], high: [f32; 3], (colour, skin): (u32, Skin), faces: u8, solid: bool| {
        let mut p = room.piece(low, high, colour, skin, faces);
        p.solid = solid;
        all.push(p);
    };
    if !matches!(room.kind, Kind::Landing | Kind::Apartment) {
        return all;
    }
    // The city has nothing between its storeys to stand on.
    put([-w - 0.1, -0.25, -0.1], [w + 0.1, 0.0, d + 0.1], style.floor, 0, true);
    // From, to and the lower edge of what stays open in the front wall.
    let open = room.doors.first().map_or([w, w], |d| *d);
    let mut pane = |x: [f32; 2], u: [f32; 2], z: f32, faces: u8| {
        for (low, high, (colour, skin), off) in [
            (0.0, 1.05, style.dado, 0.0),
            (1.05, 1.14, (style.trim, Skin::Plain), 0.03),
            (1.14, top, style.wall, 0.0),
            (0.0, 0.14, (style.trim, Skin::Plain), 0.02),
        ] {
            let (low, high) = (f32::max(low, u[0]), f32::min(high, u[1]));
            if low < high && x[0] < x[1] {
                let z = if faces == side::BACK { [z, z + 0.04 + off] } else { [z - 0.04 - off, z] };
                all_put(&mut put, x, [low, high], z, colour, skin, faces);
            }
        }
    };
    pane([-w, open[0]], [0.0, top], 0.0, side::BACK);
    pane([open[1], w], [0.0, top], 0.0, side::BACK);
    if open[0] < open[1] {
        pane(open, [2.15, top], 0.0, side::BACK);
    }
    if room.kind == Kind::Apartment {
        // The back wall is the one with the windows.
        let mut from = -w;
        for (x, u) in WINDOWS {
            pane([from, x[0]], [0.0, top], d, side::FRONT);
            pane(x, [0.0, u[0]], d, side::FRONT);
            pane(x, [u[1], top], d, side::FRONT);
            from = x[1];
        }
        pane([from, w], [0.0, top], d, side::FRONT);
        for (x, u) in WINDOWS {
            put([x[0], u[0], d + 0.05], [x[1], u[1], d + 0.06], (0xffffff, Skin::Pane), side::FRONT, false);
        }
        return all;
    }
    // Behind the paint of a landing there is nothing yet that one could run against.
    for (low, high) in [
        ([-w - 0.1, 0.0, -0.1], [-w, top, d + 0.1]),
        ([w, 0.0, -0.1], [w + 0.1, top, d + 0.1]),
        ([-w, 0.0, d], [w, top, d + 0.1]),
        ([-w, 0.0, -0.1], [open[0], top, 0.0]),
        ([open[1], 0.0, -0.1], [w, top, 0.0]),
        ([open[0], 2.15, -0.1], [open[1], top, 0.0]),
    ] {
        if low[0] < high[0] {
            put(low, high, style.wall, 0, true);
        }
    }
    all
}

type Put<'a> = dyn FnMut([f32; 3], [f32; 3], (u32, Skin), u8, bool) + 'a;
fn all_put(put: &mut Put, x: [f32; 2], u: [f32; 2], z: [f32; 2], colour: u32, skin: Skin, faces: u8) {
    put([x[0], u[0], z[0]], [x[1], u[1], z[1]], (colour, skin), faces, false);
}
