//! Where the rooms are. Measured in the city export of seed 1704; the tests compare them with it. Buildings of one kind are all
//! alike, so a kind is measured once and set down on every lot.

use crate::{Piece, Skin, lifts};
use glam::{Vec2, Vec3, Vec4};
use oc_economy::house::{self, HOUSES, House};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Market,
    Guns,
    Clothes,
    Barber,
    Bank,
    Burgers,
    Diner,
    Liquor,
    Pawn,
    Pizza,
    Electronics,
    /// The shop of a petrol station.
    Fuel,
    /// A hall with aisles.
    Grocer,
    Pharmacy,
    /// A shop of a row that sells weapons.
    Gunsmith,
    /// A laundry that sells weapons now.
    Arms,
    /// A laundry that sells jewels now.
    Jeweller,
    Police,
    /// The waiting room beside the paint shop's bay.
    Respray,
    /// The first home, with its garage.
    Garage,
    Store,
    /// A small house of the player, and a larger one.
    Cabin,
    House,
    Motel,
    /// The entrance of a block of flats.
    Flats,
    /// The entrance hall of an office tower.
    Tower,
    /// Before the flats of the top storey.
    Landing,
    /// One of them: the player's, or somebody else's.
    Apartment,
    /// The hut on a roof where a lift arrives.
    Roof,
}

/// One room: a rectangle along the axes of the world, its front with the doors towards +z or -z.
///
/// Inside it things are placed as somebody sees them who comes in: `across` from the middle to the right, `deep` from the front to
/// the back wall, heights over the floor.
#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub name: &'static str,
    pub kind: Kind,
    /// The inner faces of the walls.
    pub low: Vec2,
    pub high: Vec2,
    /// 1 when the front looks to +z, -1 when it looks to -z.
    pub out: f32,
    /// Heights in the world.
    pub floor: f32,
    pub ceiling: f32,
    /// From and to, across.
    pub doors: Vec<[f32; 2]>,
}

/// Which side of a thing somebody sees who comes in.
pub mod side {
    pub const RIGHT: u8 = 1;
    pub const LEFT: u8 = 2;
    pub const TOP: u8 = 4;
    pub const UNDER: u8 = 8;
    /// Towards the door.
    pub const FRONT: u8 = 16;
    pub const BACK: u8 = 32;
}

impl Room {
    pub fn half(&self) -> f32 {
        (self.high.x - self.low.x) / 2.0
    }
    pub fn depth(&self) -> f32 {
        self.high.y - self.low.y
    }
    /// The ceiling over the floor.
    pub fn height(&self) -> f32 {
        self.ceiling - self.floor
    }
    /// A place in the world.
    pub fn at(&self, across: f32, deep: f32) -> Vec2 {
        let front = if self.out > 0.0 { self.high.y } else { self.low.y };
        Vec2::new((self.low.x + self.high.x) / 2.0 + across * self.out, front - deep * self.out)
    }
    /// The other way: across and deep.
    pub fn from(&self, p: Vec2) -> Vec2 {
        let front = if self.out > 0.0 { self.high.y } else { self.low.y };
        Vec2::new((p.x - (self.low.x + self.high.x) / 2.0) * self.out, (front - p.y) * self.out)
    }
    pub fn holds(&self, p: Vec2) -> bool {
        p.cmpge(self.low).all() && p.cmple(self.high).all()
    }
    /// How far a place outside is from the walls; 0 inside.
    pub fn distance(&self, p: Vec2) -> f32 {
        p.distance(p.clamp(self.low, self.high))
    }

    /// A box between two corners: across, up, deep. `faces` are bits of [`side`].
    pub fn piece(&self, low: [f32; 3], high: [f32; 3], colour: u32, skin: Skin, faces: u8) -> Piece {
        let (low, high) = (Vec3::from(low), Vec3::from(high));
        let (middle, size) = ((low + high) / 2.0, high - low);
        let at = self.at(middle.x, middle.z);
        let turned = if self.out > 0.0 { faces } else { faces & 0b1100 | (faces & 0b010001) << 1 | (faces & 0b100010) >> 1 };
        Piece { centre: Vec3::new(at.x, self.floor + middle.y, at.y), size, colour, skin, faces: turned, solid: false }
    }

    /// How many lamps hang across and deep.
    pub fn lamps(&self) -> [u32; 2] {
        let apart = if self.half() > 20.0 { 7.5 } else { 4.2 };
        [self.half() * 2.0, self.depth()].map(|length| (length / apart).round().max(1.0) as u32)
    }

    /// The room as the shaders take it: its walls (x, z, x, z); the ceiling, the lamps along x and z, where the front looks; the
    /// colour of the lamps, and how much daylight comes in.
    pub fn light(&self) -> [Vec4; 3] {
        let [across, deep] = self.lamps();
        let [r, g, b] = self.kind.style().light;
        let day = if matches!(self.kind, Kind::Garage | Kind::Store | Kind::Landing | Kind::Roof) { 0.0 } else { 0.5 };
        // The windows of the flat are in its back wall. A room over the ground says how high its floor is, too.
        let bright = if self.kind == Kind::Apartment { -self.out } else { self.out };
        let bright = if self.upstairs() { bright * (1.0 + self.floor) } else { bright };
        [
            Vec4::new(self.low.x, self.low.y, self.high.x, self.high.y),
            Vec4::new(self.ceiling, across as f32, deep as f32, bright),
            Vec4::new(r, g, b, day),
        ]
    }
}

/// A room by the inner faces of its walls: x from and to, z from and to.
#[allow(clippy::too_many_arguments)]
fn room(name: &'static str, kind: Kind, x: [f32; 2], z: [f32; 2], out: f32, floor: f32, door: [f32; 2]) -> Room {
    let mut r = empty(name, kind, x, z, out, floor);
    r.door(door);
    r
}
/// One without a door, but for that of a lift.
fn empty(name: &'static str, kind: Kind, x: [f32; 2], z: [f32; 2], out: f32, floor: f32) -> Room {
    let ceiling = floor + kind.style().height;
    Room { name, kind, low: Vec2::new(x[0], z[0]), high: Vec2::new(x[1], z[1]), out, floor, ceiling, doors: vec![] }
}
impl Room {
    /// Adds a door between two places along x in the world.
    fn door(&mut self, x: [f32; 2]) {
        let [a, b] = x.map(|x| self.from(Vec2::new(x, 0.0)).x);
        self.doors.push([a.min(b), a.max(b)]);
    }
}

/// A building's lot: its middle, and where its front looks.
type Lot = (f32, f32, f32);
/// A room on a lot that looks to +z: x and z from the lot's middle, the floor, the doors.
struct Plan {
    kind: Kind,
    x: [f32; 2],
    z: [f32; 2],
    floor: f32,
    doors: &'static [[f32; 2]],
}
impl Plan {
    fn on(&self, name: &'static str, (x, z, out): Lot) -> Room {
        let turn = |at: f32, [a, b]: [f32; 2]| if out > 0.0 { [at + a, at + b] } else { [at - b, at - a] };
        let mut r = empty(name, self.kind, turn(x, self.x), turn(z, self.z), out, self.floor);
        for door in self.doors {
            r.door(turn(x, *door));
        }
        r
    }
}

const FLOOR: f32 = oc_city::export::CURB;
/// Where the shops off the plazas, the flats and the towers have their paving.
const PAVED: f32 = 0.172;

/// From Ledger High Street to Harrow Row.
const ACROSS: [f32; 2] = [2308.28, -124.091];

const FUEL: Plan = Plan { kind: Kind::Fuel, x: [-22.87, -3.12], z: [-19.88, -6.01], floor: PAVED, doors: &[[-9.75, -7.25]] };
const GROCER: Plan = Plan { kind: Kind::Grocer, x: [-29.84, 29.84], z: [-49.84, 9.99], floor: PAVED, doors: &[[-3.5, -1.0], [1.0, 3.5]] };
const ANCHOR: Plan =
    Plan { kind: Kind::Grocer, x: [-71.84, -12.16], z: [-47.84, 9.99], floor: PAVED, doors: &[[-45.5, -43.0], [-41.0, -38.5]] };
const ARMS: Plan = Plan { kind: Kind::Arms, x: [-11.84, -3.7], z: [-7.83, 9.99], floor: PAVED, doors: &[[-8.05, -6.15]] };
const JEWELLER: Plan = Plan { kind: Kind::Jeweller, ..ARMS };
const PHARMACY: Plan = Plan { kind: Kind::Pharmacy, x: [-3.5, 4.7], z: [-7.83, 9.99], floor: PAVED, doors: &[[0.35, 2.25]] };
const MOTEL: Plan = Plan { kind: Kind::Motel, x: [-27.88, -14.13], z: [9.12, 18.37], floor: PAVED, doors: &[[-21.75, -19.85]] };
const FLATS: Plan = Plan { kind: Kind::Flats, x: [-5.875, 5.875], z: [-5.87, 2.0], floor: PAVED, doors: &[[-1.22, 1.22]] };
const TOWER: Plan = Plan { kind: Kind::Tower, x: [-13.85, 9.85], z: [10.15, 24.0], floor: PAVED, doors: &[[-3.12, -0.68]] };
/// The top storey of a block of flats, and its roof.
const TOP: f32 = 17.06;
const LANDING: Plan = Plan { kind: Kind::Landing, x: [-5.875, 3.0], z: [-14.4, -8.4], floor: TOP, doors: &[] };
const FLATS_ROOF: Plan = Plan { kind: Kind::Roof, x: [-4.5, -2.7], z: [-5.72, -3.87], floor: 20.46, doors: &[[-4.15, -3.05]] };
const TOWER_ROOF: Plan = Plan { kind: Kind::Roof, x: [-0.9, 0.9], z: [-0.9, 0.95], floor: 107.36, doors: &[[-0.55, 0.55]] };

const STATIONS: [(&str, Lot); 14] = [
    ("corner-1", (-494.13, -562.9, -1.0)),
    ("gas-1", (-97.59, -120.48, -1.0)),
    ("breakwater-fuel", (-549.19, -478.33, 1.0)),
    ("key-lime-stop", (-94.34, -562.9, -1.0)),
    ("sunfish-fuel", (-85.14, -478.33, 1.0)),
    ("heron-petrol", (-256.68, -411.58, -1.0)),
    ("driftwood-petrol", (-244.98, -332.49, 1.0)),
    ("ledger-petrol", (-374.17, -265.74, -1.0)),
    ("ibis-fuel", (-77.16, -265.74, -1.0)),
    ("key-lime-go", (-452.62, -120.48, -1.0)),
    ("sunray-gas", (-535.12, -37.66, 1.0)),
    ("brindle-petrol", (-87.54, -37.66, 1.0)),
    // Larkhaven, by `towns/larkhaven/lots.json`, as below.
    ("egret-gas", (2083.66, -129.16, -1.0)),
    ("tidewater-fuel", (2148.59, -37.66, 1.0)),
];
const GROCERS: [(&str, Lot); 5] = [
    ("grocer-1", (-361.66, -530.4, -1.0)),
    ("breakwater-hall", (-531.4, -233.24, -1.0)),
    ("ibis-grocers", (-361.66, -87.98, -1.0)),
    ("coral-gate", (-239.91, -70.16, 1.0)),
    ("saltmarsh", (2238.85, -96.66, -1.0)),
];
/// The pharmacy the economy knows is the one of Sandpiper Plaza.
const PLAZAS: [([&str; 3], Lot); 3] = [
    (["sandpiper", "jeweller", "pharmacy-1"], (-214.91, -537.4, -1.0)),
    (["seagrape", "spin-cycle", "seagrape-pharmacy"], (-90.16, -357.99, 1.0)),
    (["marsh-hen", "rinse-load", "marsh-hen-pharmacy"], (-214.91, -240.24, -1.0)),
];
const MOTELS: [(&str, Lot); 2] = [("Sunray Motel", (-360.77, -187.23, 1.0)), ("Ledger Motor Inn", (-88.79, -187.23, 1.0))];
const TOWERS: [(&str, Lot); 12] = [
    ("Sawgrass Tower", (490.13, 53.15, -1.0)),
    ("Bayline Tower", (195.58, 332.13, 1.0)),
    ("Seagrape Centre", (261.12, 332.13, 1.0)),
    ("Ibis Tower", (490.97, 205.23, 1.0)),
    ("Egret Plaza", (489.99, 332.13, 1.0)),
    ("Mangrove Tower", (555.87, 205.23, 1.0)),
    ("Sunfish Centre", (490.15, 458.25, 1.0)),
    ("Wren Plaza", (556.21, 427.03, -1.0)),
    ("Tarpon Centre", (2354.54, 200.66, 1.0)),
    ("Heron Centre", (2351.99, 295.56, -1.0)),
    ("Coquina Tower", (2506.61, 318.25, 1.0)),
    ("Key Lime Plaza", (2575.66, 318.25, 1.0)),
];
/// Blocks of flats stand in rows, back to back: z of the row that looks to -z, z of the row that looks to +z, their places along x.
#[rustfmt::skip]
const FLAT_ROWS: [(f32, f32, &[f32]); 5] = [
    (35.15, 79.32, &[-558.31, -498.44, -438.57, -360.66, -302.51, -244.36, -166.18, -105.77, -45.36]),
    (138.22, 182.68, &[-558.31, -498.44, -438.57, -360.66, -302.51, -244.36, -166.18, -105.77, -45.36]),
    (241.58, 286.57, &[-558.31, -498.44, -438.57, -166.18, -105.77, -45.36]),
    (345.47, 390.77, &[-558.31, -498.44, -438.57, -360.66, -302.51, -244.36, -166.18, -105.77, -45.36]),
    (449.67, 496.25, &[-558.31, -498.44, -438.57, -360.66, -302.51, -244.36, -166.18, -105.77, -45.36]),
];
/// Those of Larkhaven.
const FLATS_ACROSS: [Lot; 30] = [
    (2509.76, 35.15, -1.0),
    (2511.27, 92.78, 1.0),
    (2582.26, 35.15, -1.0),
    (2577.95, 92.78, 1.0),
    (2426.14, 151.68, -1.0),
    (2426.80, 218.66, 1.0),
    (1983.76, 35.15, -1.0),
    (2065.78, 35.15, -1.0),
    (1983.76, 84.45, 1.0),
    (2065.78, 84.45, 1.0),
    (2166.48, 35.15, -1.0),
    (2248.06, 35.15, -1.0),
    (2166.48, 84.45, 1.0),
    (2248.06, 84.45, 1.0),
    (1983.76, 143.35, -1.0),
    (2065.78, 143.35, -1.0),
    (1983.76, 195.35, 1.0),
    (2065.78, 195.35, 1.0),
    (2166.48, 143.35, -1.0),
    (2248.06, 143.35, -1.0),
    (2166.48, 195.35, 1.0),
    (2248.06, 195.35, 1.0),
    (1983.76, 254.25, -1.0),
    (2065.78, 254.25, -1.0),
    (1983.76, 306.25, 1.0),
    (2065.78, 306.25, 1.0),
    (2166.48, 254.25, -1.0),
    (2248.06, 254.25, -1.0),
    (2166.48, 306.25, 1.0),
    (2248.06, 306.25, 1.0),
];
/// The others, downtown.
const FLATS_ALONE: [Lot; 8] = [
    (404.46, 35.15, -1.0),
    (552.73, 35.15, -1.0),
    (344.69, 159.24, -1.0),
    (557.8, 282.13, -1.0),
    (410.39, 100.34, 1.0),
    (559.56, 100.34, 1.0),
    (347.54, 223.23, 1.0),
    (558.66, 350.13, 1.0),
];

/// Every room, always in the same order.
pub fn rooms() -> Vec<Room> {
    // Ledger High Street: seven shops, 11 m apart, that look to -z.
    let street = [
        ("pizza-1", Kind::Pizza, [40.6, 51.37]),
        ("volt-1", Kind::Electronics, [51.57, 62.37]),
        ("pawn-1", Kind::Pawn, [62.57, 73.37]),
        ("liquor-1", Kind::Liquor, [73.57, 84.37]),
        ("bank-1", Kind::Bank, [84.57, 95.37]),
        ("diner-1", Kind::Diner, [95.57, 106.37]),
        ("burger-1", Kind::Burgers, [106.57, 117.34]),
    ];
    let mut all: Vec<Room> = (street.into_iter().enumerate())
        .map(|(i, (name, kind, x))| {
            let door = 45.97 + 11.0 * i as f32;
            room(name, kind, x, [140.9, 156.77], -1.0, FLOOR, [door - 0.6, door + 0.6])
        })
        .collect();
    // Harrow Row in Larkhaven is the same building.
    let across = [
        ("pizza-2", Kind::Pizza),
        ("breech", Kind::Gunsmith),
        ("pawn-2", Kind::Pawn),
        ("liquor-2", Kind::Liquor),
        ("bank-2", Kind::Bank),
        ("diner-2", Kind::Diner),
        ("burger-2", Kind::Burgers),
    ];
    for (i, (name, kind)) in across.into_iter().enumerate() {
        let (x, [dx, dz]) = (street[i].2, ACROSS);
        let door = 45.97 + dx + 11.0 * i as f32;
        all.push(room(name, kind, [x[0] + dx, x[1] + dx], [140.9 + dz, 156.77 + dz], -1.0, FLOOR, [door - 0.6, door + 0.6]));
    }
    // Wren Plaza Row, across the square.
    all.extend([
        room("outfitter", Kind::Clothes, [47.1, 62.87], [100.7, 105.99], -1.0, FLOOR, [54.37, 55.57]),
        room("market", Kind::Market, [63.07, 82.87], [100.7, 118.57], -1.0, FLOOR, [72.37, 73.57]),
        room("barber", Kind::Barber, [83.07, 94.87], [100.7, 105.99], -1.0, FLOOR, [88.37, 89.57]),
        room("armory", Kind::Guns, [95.07, 110.84], [100.7, 107.52], -1.0, FLOOR, [102.37, 103.57]),
        // Wren Service Row.
        room("police", Kind::Police, [227.82, 241.59], [102.82, 118.68], 1.0, FLOOR, [234.12, 235.32]),
        room("respray", Kind::Respray, [213.84, 227.62], [102.82, 118.68], 1.0, FLOOR, [220.12, 221.32]),
        // The first home.
        room("home", Kind::Garage, [228.02, 234.39], [15.78, 28.52], -1.0, FLOOR, [228.4, 233.85]),
        room("home store", Kind::Store, [221.05, 227.82], [15.78, 28.52], -1.0, FLOOR, [225.3, 226.35]),
    ]);
    all.extend(STATIONS.map(|(name, lot)| FUEL.on(name, lot)));
    all.extend(GROCERS.map(|(name, lot)| GROCER.on(name, lot)));
    for (names, lot) in PLAZAS {
        let wash = if names[1] == "jeweller" { &JEWELLER } else { &ARMS };
        all.extend([ANCHOR.on(names[0], lot), wash.on(names[1], lot), PHARMACY.on(names[2], lot)]);
    }
    all.extend(MOTELS.map(|(name, lot)| MOTEL.on(name, lot)));
    all.extend(TOWERS.map(|(name, lot)| TOWER.on(name, lot)));
    let rows = FLAT_ROWS.iter().flat_map(|&(z0, z1, row)| row.iter().flat_map(move |&x| [(x, z0, -1.0), (x, z1, 1.0)]));
    let flats: Vec<Lot> = rows.chain(FLATS_ALONE).chain(FLATS_ACROSS).collect();
    all.extend(flats.iter().map(|lot| FLATS.on("Flats", *lot)));
    // The houses that stand on empty ground.
    all.extend(HOUSES.iter().filter(|h| h.built.is_some()).map(|h| {
        let ((low, high), half) = (h.corners(), house::DOOR.x / 2.0);
        let kind = if h.wide < 8.0 { Kind::Cabin } else { Kind::House };
        room(h.id, kind, [low.x, high.x], [low.y, high.y], h.out, h.floor, [h.front.x - half, h.front.x + half])
    }));
    // Upstairs, in the order of the entrances below.
    let door = |h: &House| [h.front.x - house::DOOR.x / 2.0, h.front.x + house::DOOR.x / 2.0];
    let homes = || HOUSES.iter().filter(|h| h.upstairs());
    for lot in flats {
        let mut landing = LANDING.on("Fifth floor", lot);
        if let Some(home) = homes().find(|h| landing.distance(h.front) < 0.5) {
            landing.door(door(home));
        }
        all.extend([landing, FLATS_ROOF.on("Roof", lot)]);
    }
    all.extend(homes().map(|h| {
        let (low, high) = h.corners();
        room(h.id, Kind::Apartment, [low.x, high.x], [low.y, high.y], h.out, h.floor, door(h))
    }));
    all.extend(TOWERS.iter().filter(|t| t.0 != lifts::OWN_LIFT).map(|(name, lot)| TOWER_ROOF.on(name, *lot)));
    all
}
