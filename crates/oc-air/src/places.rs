//! Where one finds aircraft: the airfield west of the city, pads on roofs, a field, the quay and a dock. Data and plain functions:
//! boxes to draw, boxes to run into, places to stand, marks for the map.

use crate::land::{RIM, SEA, SOFT};
use glam::{Vec2, Vec3};
use oc_city::collide::{EDGE, Kind, LAKE, Obb, QUAY};
use std::f32::consts::{FRAC_PI_2, PI};

/// The city's texture layers that are used here, by their number in core's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Look {
    Plain = 0,
    Asphalt = 1,
    Pavement = 2,
    Grass = 4,
    Stucco = 5,
    Concrete = 6,
    Membrane = 8,
    Glass = 10,
}
/// Core's vertex codes: nothing special, dark glass, a lamp that shines at night.
pub const PLAIN: u8 = 0;
pub const DARK_GLASS: u8 = 2;
pub const LAMP: u8 = 4;

/// One box of a place.
#[derive(Clone, Copy, Debug)]
pub struct Brick {
    pub at: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    /// Slopes down towards its front, as in the city.
    pub pitch: f32,
    pub colour: u32,
    pub look: Look,
    pub code: u8,
    pub solid: bool,
    /// False for the invisible wall in a wire fence.
    pub seen: bool,
}

impl Brick {
    /// By its foot: the middle of its underside.
    fn on(x: f32, y: f32, z: f32, size: [f32; 3], colour: u32) -> Brick {
        let size = Vec3::from_array(size);
        let at = Vec3::new(x, y + size.y / 2.0, z);
        Brick { at, size, yaw: 0.0, pitch: 0.0, colour, look: Look::Plain, code: PLAIN, solid: true, seen: true }
    }
    /// Paint or paving: only its top counts, `y` over the ground.
    fn flat(x: f32, z: f32, size: [f32; 2], y: f32, colour: u32, look: Look) -> Brick {
        Brick { look, solid: false, ..Brick::on(x, y - 0.04, z, [size[0], 0.04, size[1]], colour) }
    }
    fn look(self, look: Look) -> Brick {
        Brick { look, ..self }
    }
    fn code(self, code: u8) -> Brick {
        Brick { code, ..self }
    }
    fn turned(self, yaw: f32) -> Brick {
        Brick { yaw, ..self }
    }
    pub fn obb(&self) -> Obb {
        Obb::new(self.at, self.size, self.yaw, self.pitch, if self.pitch == 0.0 { Kind::Solid } else { Kind::Floor })
    }
}

/// An upright post, for shapes made elsewhere.
pub(crate) fn post(foot: Vec3, height: f32, colour: u32) -> Brick {
    Brick::on(foot.x, foot.y, foot.z, [0.2, height, 0.2], colour)
}

// ---- the airfield -------------------------------------------------------------------------------------------------------

/// The runway's middle line runs along z.
pub const RUNWAY_X: f32 = -900.0;
/// Half width, half length.
pub const RUNWAY: Vec2 = Vec2::new(10.0, 200.0);
/// The taxiway beside it.
pub const TAXI_X: f32 = -868.0;
/// The fence: least and greatest corner. The gate is in its east side at z = 0, where the road comes in.
pub const FENCE: (Vec2, Vec2) = (Vec2::new(-965.0, -250.0), Vec2::new(-740.0, 250.0));
const GATE: f32 = 6.0;
const FENCE_HEIGHT: f32 = 2.2;
/// The road from the end of the west avenue to the gate.
const ROAD: [f32; 2] = [-624.0, -740.0];
/// The tops of the masts with a windsock; the plugin hangs the sock there.
pub const WINDSOCKS: [Vec3; 2] = [Vec3::new(-880.0, 6.2, 34.0), Vec3::new(-704.0, 4.2, 60.0)];
/// Where the people of the airfield stand, and where they look.
pub const STAFF: [(Vec3, f32); 4] = [
    (Vec3::new(-737.5, 0.0, 5.6), FRAC_PI_2),
    (Vec3::new(-829.0, 0.0, 34.0), -FRAC_PI_2),
    (Vec3::new(-800.0, 0.0, -36.0), -2.2),
    (Vec3::new(-789.5, 0.0, 26.0), -FRAC_PI_2),
];

const ASPHALT: u32 = 0x3b3e41;
const WHITE: u32 = 0xd8d6cc;
const YELLOW: u32 = 0xd0a52c;
const STEEL: u32 = 0x6d7478;
const APRON: u32 = 0x8b8a82;

fn hangar(out: &mut Vec<Brick>, x: f32, z: f32, colour: u32) {
    let (w, d, h) = (24.0, 28.0, 7.5);
    let wall = |x: f32, z: f32, size: [f32; 3]| Brick::on(x, 0.0, z, size, colour).look(Look::Stucco);
    out.extend([
        Brick::flat(x, z, [w, d], 0.02, 0x7d7c75, Look::Concrete),
        wall(x + w / 2.0, z, [0.4, h, d]),
        wall(x, z - d / 2.0, [w, h, 0.4]),
        wall(x, z + d / 2.0, [w, h, 0.4]),
        // The doors stand open to both sides, and leave room for the widest wings.
        Brick::on(x - w / 2.0, 0.0, z - d / 2.0 + 2.9, [0.5, 6.4, 5.4], 0x59636a),
        Brick::on(x - w / 2.0, 0.0, z + d / 2.0 - 2.9, [0.5, 6.4, 5.4], 0x59636a),
        Brick::on(x - w / 2.0, 6.4, z, [0.6, h - 6.4, d], 0x59636a),
        Brick::on(x, h, z, [w + 1.2, 0.5, d + 1.2], 0x5a6068).look(Look::Membrane),
        Brick::on(x, h + 0.5, z, [w * 0.6, 0.9, d + 1.2], 0x5a6068).look(Look::Membrane),
        Brick { solid: false, ..Brick::on(x, h - 0.3, z, [6.0, 0.2, 1.0], 0xf4e6b0) }.code(LAMP),
        Brick::on(x + 10.0, 0.0, z - 8.0, [2.0, 1.0, 5.0], 0x7a5b3a),
        Brick::on(x + 10.0, 0.0, z + 7.0, [1.4, 1.8, 2.4], 0xa23b2e),
    ]);
}

fn airfield(out: &mut Vec<Brick>) {
    let (r, x) = (RUNWAY, RUNWAY_X);
    let road = (ROAD[0] + ROAD[1]) / 2.0;
    out.extend([
        Brick::flat(road, 0.0, [ROAD[0] - ROAD[1], 9.0], 0.0, ASPHALT, Look::Asphalt),
        Brick::flat(-767.0, 0.0, [56.0, 9.0], 0.0, ASPHALT, Look::Asphalt),
        // Where the visitors park, before the gate.
        Brick::flat(-722.0, -14.5, [30.0, 20.0], -0.01, 0x55585a, Look::Asphalt),
        Brick::flat(x, 0.0, [r.x * 2.0, r.y * 2.0], 0.0, 0x45484a, Look::Asphalt),
        Brick::flat(TAXI_X, 0.0, [9.0, 360.0], 0.0, 0x505355, Look::Asphalt),
        Brick::flat(-827.5, 0.0, [71.0, 170.0], 0.0, APRON, Look::Concrete),
    ]);
    for z in [-175.5, 0.0, 175.5] {
        out.push(Brick::flat(-881.2, z, [17.6, 9.0], 0.0, 0x505355, Look::Asphalt));
        out.push(Brick::flat(-881.2, z, [17.6, 0.25], 0.03, YELLOW, Look::Plain));
    }
    for i in 0..13 {
        out.push(Brick::flat(x, i as f32 * 26.0 - 156.0, [0.5, 13.0], 0.03, WHITE, Look::Plain));
    }
    for end in [-1.0, 1.0] {
        for i in 0..6 {
            out.push(Brick::flat(x - 7.5 + i as f32 * 3.0, end * 188.0, [1.4, 16.0], 0.03, WHITE, Look::Plain));
        }
        out.push(Brick::flat(x + end * 9.6, 0.0, [0.25, 400.0], 0.03, WHITE, Look::Plain));
        // The lights at the ends are red and level with the ground, along the sides warm.
        for i in 0..5 {
            let lamp = Brick::on(x - 8.0 + i as f32 * 4.0, 0.0, end * 201.0, [0.4, 0.04, 0.4], 0xff5a3c).code(LAMP);
            out.push(Brick { solid: false, ..lamp });
        }
        for i in 0..11 {
            let z = i as f32 * 40.0 - 200.0;
            if (z.abs() - 175.5).abs() > 6.0 && z.abs() > 6.0 {
                out.push(Brick::on(x + end * 10.6, 0.0, z, [0.25, 0.22, 0.25], 0xffe2a0).code(LAMP));
            }
        }
    }
    out.push(Brick::flat(TAXI_X, 0.0, [0.25, 351.0], 0.03, YELLOW, Look::Plain));
    for z in [-45.0, 40.0] {
        out.push(Brick::flat(-849.0, z, [38.0, 0.25], 0.03, YELLOW, Look::Plain));
    }

    hangar(out, -780.0, -56.0, 0x9aa4a0);
    hangar(out, -780.0, 58.0, 0xb9a98a);

    // The clubhouse and the tower.
    let pane = |x: f32, y: f32, z: f32, size: [f32; 3]| Brick { solid: false, ..Brick::on(x, y, z, size, 0x26343b) }.look(Look::Glass);
    out.extend([
        Brick::on(-780.0, 0.0, 25.0, [16.0, 3.6, 10.0], 0xd8cdb4).look(Look::Stucco),
        Brick::on(-780.0, 3.6, 25.0, [17.4, 0.35, 11.4], 0x8a4a36).look(Look::Membrane),
        pane(-788.05, 1.0, 22.6, [0.1, 1.4, 3.2]).code(DARK_GLASS),
        pane(-788.05, 1.0, 27.8, [0.1, 1.4, 2.4]).code(DARK_GLASS),
        Brick { solid: false, ..Brick::on(-788.05, 0.0, 25.4, [0.12, 2.2, 1.1], 0x4a3626) },
        Brick::on(-782.0, 0.0, -24.0, [5.0, 9.5, 5.0], 0xcfc8b8).look(Look::Stucco),
        Brick::on(-782.0, 9.5, -24.0, [6.6, 0.4, 6.6], 0x6d7478),
        Brick::on(-782.0, 9.9, -24.0, [5.8, 2.2, 5.8], 0x3d5568).look(Look::Glass).code(DARK_GLASS),
        Brick::on(-782.0, 12.1, -24.0, [6.8, 0.4, 6.8], 0x8a4a36),
        Brick::on(-782.0, 12.5, -24.0, [0.12, 3.0, 0.12], STEEL),
        Brick { solid: false, ..Brick::on(-782.0, 15.5, -24.0, [0.3, 0.3, 0.3], 0xff4030) }.code(LAMP),
        // The guard's hut and the gate's bar, which stands up by day and by night.
        Brick::on(-737.0, 0.0, 8.4, [2.4, 2.5, 2.4], 0xc7c2b4),
        Brick::on(-737.0, 2.5, 8.4, [3.0, 0.2, 3.0], 0x34506b),
        pane(-735.75, 1.1, 8.4, [0.08, 0.9, 1.6]).code(DARK_GLASS),
        Brick::on(-740.0, 0.0, -5.6, [0.3, 1.1, 0.3], YELLOW),
        Brick { solid: false, ..Brick::on(-740.0, 1.1, -5.6, [0.12, 5.4, 0.12], 0xd04a3a) },
        // Fuel.
        Brick::on(-815.0, 0.0, 74.0, [6.0, 2.4, 2.4], 0xd6d2c6),
        Brick::on(-815.0, 0.9, 74.0, [6.06, 0.5, 2.46], 0xb23a2c),
        Brick::on(-810.4, 0.0, 74.0, [0.8, 1.5, 0.8], 0xd0a52c),
    ]);
    for (x, z) in [(-861.0, -78.0), (-861.0, 78.0), (-797.0, -8.0), (-797.0, 9.0)] {
        out.push(Brick::on(x, 0.0, z, [0.25, 9.0, 0.25], STEEL));
        out.push(Brick { solid: false, ..Brick::on(x, 9.0, z, [1.6, 0.4, 0.5], 0xfff0c0) }.code(LAMP));
    }
    // Street lamps along the road out of the city.
    for i in 0..4 {
        let x = -640.0 - i as f32 * 28.0;
        out.push(Brick::on(x, 0.0, 6.4, [0.2, 5.2, 0.2], STEEL));
        out.push(Brick { solid: false, ..Brick::on(x, 5.2, 5.7, [0.35, 0.18, 1.6], 0xffd9a0) }.code(LAMP));
    }
    fence(out);
}

fn fence(out: &mut Vec<Brick>) {
    let (a, b) = FENCE;
    let mut side = |from: Vec2, to: Vec2| {
        let (middle, way) = ((from + to) / 2.0, to - from);
        let size = |thick: f32, high: f32| [way.x.abs() + thick, high, way.y.abs() + thick];
        out.push(Brick { seen: false, ..Brick::on(middle.x, 0.0, middle.y, size(0.12, FENCE_HEIGHT), STEEL) });
        for y in [0.35, 0.95, 1.55, 2.1] {
            out.push(Brick { solid: false, ..Brick::on(middle.x, y, middle.y, size(0.05, 0.05), 0x8b9296) });
        }
        let posts = (way.length() / 8.0).round().max(1.0) as usize;
        for i in 0..=posts {
            let p = from + way * i as f32 / posts as f32;
            out.push(Brick { solid: false, ..Brick::on(p.x, 0.0, p.y, [0.12, FENCE_HEIGHT + 0.1, 0.12], STEEL) });
        }
    };
    side(a, Vec2::new(b.x, a.y));
    side(a, Vec2::new(a.x, b.y));
    side(Vec2::new(a.x, b.y), b);
    side(Vec2::new(b.x, a.y), Vec2::new(b.x, -GATE));
    side(Vec2::new(b.x, GATE), b);
}

/// Behind the fence.
pub fn on_airfield(p: Vec2) -> bool {
    p.cmpgt(FENCE.0).all() && p.cmplt(FENCE.1).all()
}

// ---- pads ---------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Public,
    Hospital,
    Police,
}

/// A place for helicopters. `at` is its ground.
#[derive(Clone, Copy, Debug)]
pub struct Pad {
    pub name: &'static str,
    pub at: Vec3,
    pub whose: Whose,
}

pub const PADS: [Pad; 7] = [
    Pad { name: "BAY HELIPAD", at: Vec3::new(585.0, 0.0, -60.0), whose: Whose::Public },
    Pad { name: "HOSPITAL HELIPAD", at: Vec3::new(62.0, 9.06, 109.0), whose: Whose::Hospital },
    // On the station, beside the pad of the helicopter that chases people.
    Pad { name: "POLICE HELIPAD", at: Vec3::new(244.0, 11.46, 155.2), whose: Whose::Police },
    Pad { name: "ROOFTOP PAD", at: Vec3::new(414.0, 13.36, 213.0), whose: Whose::Public },
    Pad { name: "ROOFTOP PAD", at: Vec3::new(114.0, 13.36, 420.0), whose: Whose::Public },
    Pad { name: "ROOFTOP PAD", at: Vec3::new(-450.0, 11.46, -327.0), whose: Whose::Public },
    Pad { name: "ROOFTOP PAD", at: Vec3::new(-306.0, 11.46, 237.0), whose: Whose::Public },
];
/// Half the width of a pad's square.
pub const PAD: f32 = 5.0;
/// The police do not like strangers closer to their pad than this: aside, and above it.
pub const POLICE_AIR: Vec2 = Vec2::new(45.0, 40.0);

fn pad(out: &mut Vec<Brick>, p: &Pad) {
    let (x, y, z) = (p.at.x, p.at.y, p.at.z);
    let (ground, mark) = match p.whose {
        Whose::Public => (0x4b5054, YELLOW),
        Whose::Hospital => (0x9a3a34, WHITE),
        Whose::Police => (0x2f4a72, WHITE),
    };
    let line = |dx: f32, dz: f32, w: f32, d: f32| Brick::flat(x + dx, z + dz, [w, d], y + 0.05, mark, Look::Plain);
    out.push(Brick::flat(x, z, [PAD * 2.0, PAD * 2.0], y + 0.02, ground, Look::Concrete));
    out.extend([line(-1.2, 0.0, 0.6, 4.0), line(1.2, 0.0, 0.6, 4.0), line(0.0, 0.0, 1.8, 0.6)]);
    for s in [-1.0, 1.0] {
        out.extend([line(s * 4.6, 0.0, 0.3, 9.5), line(0.0, s * 4.6, 9.5, 0.3)]);
        for t in [-1.0, 1.0] {
            out.push(Brick::on(x + s * 4.9, y, z + t * 4.9, [0.2, 0.18, 0.2], 0xa8ffb0).code(LAMP));
        }
    }
}

/// A door in the street and the end of its stairs on the roof. Whoever uses one comes out at the other.
#[derive(Clone, Copy, Debug)]
pub struct Stairs {
    pub foot: Vec3,
    /// The way one looks when coming out in the street.
    pub foot_yaw: f32,
    pub head: Vec3,
    pub head_yaw: f32,
    pub whose: Whose,
}
pub const STAIRS: [Stairs; 2] = [
    Stairs {
        foot: Vec3::new(43.0, 0.0, 106.0),
        foot_yaw: -FRAC_PI_2,
        head: Vec3::new(55.0, 9.06, 104.5),
        head_yaw: 1.0,
        whose: Whose::Hospital,
    },
    Stairs {
        foot: Vec3::new(236.0, 0.0, 140.5),
        foot_yaw: PI,
        head: Vec3::new(207.0, 11.46, 155.2),
        head_yaw: FRAC_PI_2,
        whose: Whose::Police,
    },
];

fn stairs(out: &mut Vec<Brick>, s: &Stairs) {
    let colour = if s.whose == Whose::Police { 0x2f4a72 } else { 0x9a3a34 };
    let back = crate::ahead(s.foot_yaw) * -1.35;
    // A sign beside the door, and a small hood where the stairs come up.
    out.push(Brick::on(s.foot.x + back.x, s.foot.y, s.foot.z + back.y, [1.2, 2.2, 0.25], colour).turned(s.foot_yaw));
    let back = crate::ahead(s.head_yaw) * -1.5;
    out.push(Brick::on(s.head.x + back.x, s.head.y, s.head.z + back.y, [1.4, 2.3, 1.4], colour).turned(s.head_yaw));
}

// ---- the dock -----------------------------------------------------------------------------------------------------------

/// The seaplane's pontoon lies at the quay, between those of the boats, and reaches along x.
pub const DOCK_Z: f32 = 235.0;
const DOCK_HALF: f32 = 1.4;
const DOCK_X: [f32; 3] = [611.4, 620.0, 646.0];
pub const DECK: f32 = SEA + 0.55;

fn dock(out: &mut Vec<Brick>) {
    let [shore, near, far] = DOCK_X;
    let (long, high) = (near + 0.4 - shore, -DECK);
    let length = (long * long + high * high).sqrt();
    let wood = 0x8a6a45;
    out.extend([
        // The gangway slopes down to the deck.
        Brick {
            at: Vec3::new((shore + near + 0.4) / 2.0, DECK / 2.0 - 0.06, DOCK_Z),
            size: Vec3::new(1.7, 0.12, length),
            yaw: FRAC_PI_2,
            pitch: (high / long).atan(),
            ..Brick::on(0.0, 0.0, 0.0, [1.0; 3], STEEL)
        },
        Brick::on((near + far) / 2.0, SEA - 0.5, DOCK_Z, [far - near, DECK - SEA + 0.5, DOCK_HALF * 2.0], wood),
    ]);
    for x in [near + 1.0, (near + far) / 2.0, far - 1.0] {
        out.push(Brick::on(x, SEA - 4.5, DOCK_Z - DOCK_HALF - 0.16, [0.28, 6.6, 0.28], 0x4a5054));
    }
    out.push(Brick { solid: false, ..Brick::on(far - 0.4, DECK, DOCK_Z, [0.2, 0.9, 0.2], 0xffd9a0) }.code(LAMP));
}

/// The top of the gangway and the deck. The city's `World::ground` knows no floor below the street, so ask here as well.
pub fn dock_floor(p: Vec2) -> Option<f32> {
    let [shore, near, far] = DOCK_X;
    if (p.y - DOCK_Z).abs() > DOCK_HALF || p.x < shore || p.x > far {
        return None;
    }
    if p.x > near {
        return Some(DECK);
    }
    ((p.y - DOCK_Z).abs() < 0.85).then(|| DECK * (p.x - shore) / (near - shore))
}

/// A place on the deck for whoever steps off a seaplane beside it.
pub fn ashore(p: Vec2) -> Option<Vec3> {
    let on = p.clamp(Vec2::new(DOCK_X[1] + 1.0, DOCK_Z - 0.8), Vec2::new(DOCK_X[2] - 1.0, DOCK_Z + 0.8));
    (on.distance(p) < 7.0).then_some(Vec3::new(on.x, DECK, on.y))
}

// ---- who stands where ---------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Anybody may take it.
    Free,
    /// It is somebody's, and people watch.
    Watched,
    /// The lock takes a while, and makes noise.
    Locked,
}

#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub model: &'static str,
    pub at: Vec3,
    pub yaw: f32,
    pub access: Access,
    pub police: bool,
    pub paint: u32,
}

const fn spot(model: &'static str, at: [f32; 3], yaw: f32, access: Access, paint: u32) -> Spot {
    Spot { model, at: Vec3::from_array(at), yaw, access, police: false, paint }
}

pub const SPOTS: [Spot; 8] = [
    // For everybody: a field beside the road to the airfield, and the pad at the bay.
    spot("drift_ultralight", [-690.0, 0.0, 46.0], 0.0, Access::Free, 0xe0b23a),
    spot("kestrel_heli", [585.0, 0.0, -60.0], -FRAC_PI_2, Access::Free, 0xc8402f),
    spot("plover_plane", [-835.0, 0.0, 40.0], -FRAC_PI_2, Access::Watched, 0xe0ddd0),
    spot("courier_twin", [-838.0, 0.0, -45.0], -FRAC_PI_2, Access::Locked, 0x8fa3b0),
    spot("swift_stunt", [-782.0, 0.0, 58.0], -FRAC_PI_2, Access::Locked, 0xd9a02c),
    spot("pelican_seaplane", [632.0, SEA, DOCK_Z + 3.6], FRAC_PI_2, Access::Watched, 0xe0ddd0),
    spot("osprey_heli", [62.0, 9.06, 109.0], PI, Access::Locked, 0xd8d6cc),
    Spot { police: true, ..spot("osprey_heli", [244.0, 11.46, 155.2], PI, Access::Locked, 0x24303c) },
];

// ---- for the world ------------------------------------------------------------------------------------------------------

/// Everything that is built here.
pub fn bricks() -> Vec<Brick> {
    let mut out = Vec::new();
    airfield(&mut out);
    PADS.iter().for_each(|p| pad(&mut out, p));
    STAIRS.iter().for_each(|s| stairs(&mut out, s));
    dock(&mut out);
    // The field: a mown strip, two boards at its start, and the masts of the windsocks.
    out.push(Brick::flat(-690.0, 130.0, [16.0, 190.0], -0.06, 0x8c9a5c, Look::Grass));
    for x in [-698.5, -681.5] {
        out.push(Brick::on(x, 0.0, 36.0, [1.6, 0.7, 0.12], WHITE));
    }
    for top in WINDSOCKS {
        out.push(Brick::on(top.x, 0.0, top.z, [0.14, top.y, 0.14], WHITE));
    }
    out
}

/// What people, cars and aircraft run into. Goes into the city's `World` once.
pub fn solids() -> impl Iterator<Item = Obb> {
    bricks().into_iter().filter(|b| b.solid).map(|b| b.obb())
}

/// The land people and cars may stand on: least and greatest corner. Aircraft turn round before its end, so nobody who lands
/// outside the city is pulled back into it.
pub const LAND: (Vec2, Vec2) = (Vec2::new(SOFT.0.x - RIM * 1.5, SOFT.0.y - RIM * 1.5), Vec2::new(QUAY, SOFT.1.y + RIM * 1.5));

/// Takes the place of `oc_city::collide::stay_in_world`: out of the bay and the lake, but the land past the city is open.
pub fn stay_in_world(p: Vec2, radius: f32) -> Vec2 {
    // North and south of the bay the land reaches a little further out.
    let east = if p.y.abs() < EDGE { QUAY } else { EDGE };
    let mut p = Vec2::new(p.x.clamp(LAND.0.x + radius, east - radius), p.y.clamp(LAND.0.y + radius, LAND.1.y - radius));
    let (c, r) = (LAKE.0, LAKE.1 + radius);
    let d = (p - c) / r;
    let l = d.length();
    if l < 1.0 {
        p = c + if l > 1e-4 { d / l } else { Vec2::NEG_Y } * r;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{STEP, flat, flight::*, land::Land, spec::Spec};
    use oc_city::collide::World;

    #[test]
    fn every_aircraft_stands_free_and_can_be_reached() {
        let world = World::from_boxes(solids().collect());
        let land = Land { solids: &world, wind: Vec2::ZERO };
        for s in SPOTS.iter().filter(|s| s.at.y < 1.0) {
            let spec = Spec::built_in(s.model);
            let mut c = Craft::new(s.at, s.yaw);
            for _ in 0..600 {
                let hits = c.step(&spec, Controls::default(), &land, STEP);
                assert!(hits.is_empty(), "{} stands in something: {hits:?}", s.model);
            }
            assert!(c.touching && c.at.distance(s.at) < 0.3, "{} rolls away: {c:?}", s.model);
        }
        for s in STAFF {
            assert!(world.slide(flat(s.0), 0.35, 0.3, 1.7).1.is_none(), "{s:?} stands in a wall");
        }
    }

    #[test]
    fn the_road_leads_through_the_gate_to_the_runway() {
        let world = World::from_boxes(solids().collect());
        // A wide van drives in, over the apron and the taxiway.
        let mut x = -600.0;
        while x > RUNWAY_X {
            let p = Vec2::new(x, 0.0);
            assert_eq!(world.slide(p, 1.3, 0.3, 2.5).0, p, "something stands in the way at {x}");
            assert_eq!(stay_in_world(p, 1.3), p);
            x -= 0.5;
        }
        // The fence stops whoever goes round, and the runway is free from end to end.
        assert!(world.sweep(Vec3::new(-735.0, 1.0, 60.0), Vec3::NEG_X, 20.0, 0.3) < 6.0);
        let free = world.sweep(Vec3::new(RUNWAY_X, 6.3, -230.0), Vec3::Z, 460.0, 6.0);
        assert!(free >= 460.0, "{free}");
    }

    #[test]
    fn the_dock_is_one_way_down_from_the_quay() {
        let mut last = 0.0;
        for i in 0..68 {
            let y = dock_floor(Vec2::new(611.5 + i as f32 * 0.5, DOCK_Z)).unwrap();
            assert!(y <= 0.01 && last - y < 0.2, "{i}: {last} {y}");
            last = y;
        }
        assert_eq!(last, DECK);
        // The gangway's box has the same slope as its floor.
        let ramp = bricks().into_iter().find(|b| b.pitch != 0.0).unwrap().obb();
        assert!((ramp.top() - 0.0).abs() < 0.15 && (ramp.bottom() - DECK).abs() < 0.35, "{} {}", ramp.top(), ramp.bottom());
    }
}
