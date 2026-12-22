//! The Loose Rein, south-west of the city: barn, paddock, jumping course, race track, a hill with a view and a trail round it all.
//! Data and plain functions: boxes to draw and to run into, places to stand, ways to go.

use crate::{Luck, ahead, breed::RESIDENTS, flat, left, lift, yaw_of};
use glam::{Vec2, Vec3};
use oc_city::collide::{Kind, Obb};
use std::f32::consts::{FRAC_PI_2, PI};

/// The city's texture layers that are used here, by their number in core's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Look {
    Plain = 0,
    Asphalt = 1,
    Grass = 4,
    Stucco = 5,
    Concrete = 6,
    RoofTile = 9,
    Leaf = 11,
    Bark = 12,
    Ground = 14,
    Boards = 16,
}
const DARK_GLASS: u8 = 2;
const LAMP: u8 = 4;

/// One box of a place.
#[derive(Clone, Copy, Debug)]
pub struct Brick {
    pub at: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    /// Lowers its end at +z.
    pub pitch: f32,
    pub colour: u32,
    pub look: Look,
    pub code: u8,
    /// How it stops things, if it does.
    pub solid: Option<Kind>,
    /// False for the invisible wall in a fence.
    pub seen: bool,
    /// The size of its top, as a share of its foot. Only for the eye.
    pub taper: Vec2,
}

impl Brick {
    /// By its foot: the middle of its underside.
    pub fn on(x: f32, y: f32, z: f32, size: [f32; 3], colour: u32) -> Brick {
        let size = Vec3::from_array(size);
        Brick {
            at: Vec3::new(x, y + size.y / 2.0, z),
            size,
            yaw: 0.0,
            pitch: 0.0,
            colour,
            look: Look::Plain,
            code: 0,
            solid: Some(Kind::Solid),
            seen: true,
            taper: Vec2::ONE,
        }
    }
    /// Paint or paving: only its top counts, `y` over the ground.
    fn flat(x: f32, z: f32, size: [f32; 2], y: f32, colour: u32, look: Look) -> Brick {
        Brick { look, solid: None, ..Brick::on(x, y - 0.04, z, [size[0], 0.04, size[1]], colour) }
    }
    /// Only to look at.
    fn thin(self) -> Brick {
        Brick { solid: None, ..self }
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
    fn taper(self, x: f32, z: f32) -> Brick {
        Brick { taper: Vec2::new(x, z), ..self }
    }
    pub fn obb(&self) -> Option<Obb> {
        self.solid.map(|kind| Obb::new(self.at, self.size, self.yaw, self.pitch, kind))
    }
    fn lamp(x: f32, y: f32, z: f32, size: [f32; 3]) -> Brick {
        Brick::on(x, y, z, size, 0xffe0a8).thin().code(LAMP)
    }
}

// ---- where things are ---------------------------------------------------------------------------------------------------

/// The grounds, least and greatest corner.
pub const GROUNDS: (Vec2, Vec2) = (Vec2::new(-996.0, 664.0), Vec2::new(-702.0, 896.0));
pub const BARN: (Vec2, Vec2) = (Vec2::new(-790.0, 692.0), Vec2::new(-764.0, 708.0));
/// The aisle runs along x here.
const AISLE: f32 = 700.0;
const DOOR: f32 = 1.9;
pub const PADDOCK: (Vec2, Vec2) = (Vec2::new(-850.0, 672.0), Vec2::new(-796.0, 728.0));
pub const ARENA: (Vec2, Vec2) = (Vec2::new(-792.0, 742.0), Vec2::new(-712.0, 798.0));
/// The way into the arena.
const ARENA_GATE: f32 = -748.0;
/// The road from the city's south-west corner: along z = [`ROAD_Z`] to the corner, then to the gate at z = [`AISLE`].
const ROAD_X: [f32; 2] = [-597.7, -660.3];
const ROAD_Z: f32 = 529.5;
const WIDE: f32 = 7.4;
/// Who runs the place, and where she looks.
pub const KEEPER: (Vec3, f32) = (Vec3::new(-761.6, 0.0, 705.4), FRAC_PI_2);
/// The marks on the map, and where one is asked for a race, a course and a ride.
pub const GATE: Vec3 = Vec3::new(-702.0, 0.0, 700.0);
pub const TRAILHEAD: Vec3 = Vec3::new(-793.0, 0.0, 733.0);
/// The bench on the hill.
pub const LOOKOUT: Vec3 = Vec3::new(-955.0, 8.8, 712.0);
/// Saddled horses wait at a rail in the yard.
pub const RAIL: [(Vec3, f32); 3] =
    [(Vec3::new(-754.0, 0.0, 688.3), PI), (Vec3::new(-750.4, 0.0, 688.3), PI), (Vec3::new(-746.8, 0.0, 688.3), PI)];

const TAN: u32 = 0xb59a6c;
const SAND: u32 = 0xc9b48a;
const EARTH: u32 = 0x9c7f58;
const GREEN: u32 = 0x7f9a55;
const TIMBER: u32 = 0x7a5a3c;
const DARK_TIMBER: u32 = 0x4e3a28;
const BARN_RED: u32 = 0x8c3a2e;
const WHITE: u32 = 0xe8e4d8;
const STEEL: u32 = 0x6d7478;

/// A horse's box in the barn, and the way it looks: out over the half door.
pub fn stall(i: usize) -> (Vec3, f32) {
    let x = |k: usize| BARN.0.x + 2.6 + 4.2 * k as f32;
    if i < 6 { (Vec3::new(x(i), 0.0, 694.9), 0.0) } else { (Vec3::new(x(i - 6), 0.0, 705.1), PI) }
}

/// Where a horse spends a dry day.
pub fn pasture(i: usize) -> (Vec3, f32) {
    let mut luck = Luck(0x9A55 + i as u64 * 77);
    let (low, high) = (PADDOCK.0 + 9.0, PADDOCK.1 - 9.0);
    let at = Vec3::new(luck.between(low.x, high.x), 0.0, low.y + (high.y - low.y) * ((i * 3 % 7) as f32 + 0.5) / 7.0);
    (at, luck.between(-PI, PI))
}

/// From a horse's box out of the barn: to the paddock, or to the yard. Backwards it is the way home.
pub fn way_out(i: usize, yard: bool) -> [Vec2; 4] {
    let (at, _) = stall(i);
    let door = if yard { BARN.1.x + 3.0 } else { BARN.0.x - 3.0 };
    let next = if yard { Vec2::new(-752.0, 695.0) } else { Vec2::new(PADDOCK.1.x - 4.0, AISLE) };
    [flat(at), Vec2::new(at.x, AISLE), Vec2::new(door, AISLE), next]
}

// ---- the track ----------------------------------------------------------------------------------------------------------

pub const TRACK: Vec2 = Vec2::new(-896.0, 816.0);
/// Half a straight, and the radius of the middle line in the bends.
const STRAIGHT: f32 = 52.0;
const BEND: f32 = 36.0;
/// Half the width.
pub const TRACK_HALF: f32 = 6.0;
/// Once round, along the middle.
pub const LAP: f32 = 4.0 * STRAIGHT + 2.0 * PI * BEND;

/// A place so far along the track, counted from the finish line and against the sun: `out` metres outside the middle line. Also the
/// way it goes there.
pub fn on_track(along: f32, out: f32) -> (Vec2, f32) {
    // The line is in the middle of the straight next to the yard, and one starts westward.
    let s = along.rem_euclid(LAP);
    let half = PI * BEND;
    let (at, way) = if s < STRAIGHT {
        (Vec2::new(-s, -BEND - out), Vec2::NEG_X)
    } else if s < STRAIGHT + half {
        let a = (s - STRAIGHT) / BEND;
        (Vec2::new(-STRAIGHT, 0.0) + Vec2::new(-a.sin(), -a.cos()) * (BEND + out), Vec2::new(-a.cos(), a.sin()))
    } else if s < 3.0 * STRAIGHT + half {
        (Vec2::new(-STRAIGHT + (s - STRAIGHT - half), BEND + out), Vec2::X)
    } else if s < 3.0 * STRAIGHT + 2.0 * half {
        let a = (s - 3.0 * STRAIGHT - half) / BEND;
        (Vec2::new(STRAIGHT, 0.0) + Vec2::new(a.sin(), a.cos()) * (BEND + out), Vec2::new(a.cos(), -a.sin()))
    } else {
        (Vec2::new(STRAIGHT - (s - 3.0 * STRAIGHT - 2.0 * half), -BEND - out), Vec2::NEG_X)
    };
    (TRACK + at, yaw_of(way))
}

/// How far along the track a place is, and how far outside its middle line.
pub fn track_at(p: Vec2) -> (f32, f32) {
    let d = p - TRACK;
    let half = PI * BEND;
    let (along, out) = if d.x < -STRAIGHT {
        let q = d + Vec2::new(STRAIGHT, 0.0);
        (STRAIGHT + (-q.x).atan2(-q.y) * BEND, q.length() - BEND)
    } else if d.x > STRAIGHT {
        let q = d - Vec2::new(STRAIGHT, 0.0);
        (3.0 * STRAIGHT + half + q.x.atan2(q.y) * BEND, q.length() - BEND)
    } else if d.y < 0.0 {
        (-d.x, -d.y - BEND)
    } else {
        (2.0 * STRAIGHT + half + d.x, d.y - BEND)
    };
    (along.rem_euclid(LAP), out)
}

// ---- the jumping course -------------------------------------------------------------------------------------------------

/// A fence of the course: the middle of its foot, the way it is jumped, and how high its rail lies.
#[derive(Clone, Copy, Debug)]
pub struct Fence {
    pub at: Vec2,
    pub yaw: f32,
    pub high: f32,
}
/// Half the width between the wings.
pub const FENCE_HALF: f32 = 2.4;

const fn fence(x: f32, z: f32, yaw: f32, high: f32) -> Fence {
    Fence { at: Vec2::new(x, z), yaw, high }
}
/// In the order they are jumped.
pub const FENCES: [Fence; 8] = [
    fence(-764.0, 751.0, -FRAC_PI_2, 0.7),
    fence(-766.0, 767.5, FRAC_PI_2, 0.75),
    fence(-738.0, 767.5, FRAC_PI_2, 0.8),
    fence(-738.0, 784.0, -FRAC_PI_2, 0.85),
    fence(-766.0, 784.0, -FRAC_PI_2, 0.9),
    fence(-744.0, 759.2, FRAC_PI_2, 0.9),
    fence(-738.0, 775.8, -FRAC_PI_2, 0.95),
    fence(-766.0, 775.8, -FRAC_PI_2, 1.0),
];
/// Where the clock of the course starts: from here to the west.
pub const COURSE_START: Vec2 = Vec2::new(-747.0, 751.0);

impl Fence {
    /// The rail, as something solid.
    pub fn rail(&self) -> Obb {
        Obb::new(lift(self.at, self.high / 2.0), Vec3::new(FENCE_HALF * 2.0, self.high, 0.16), self.yaw, 0.0, Kind::Solid)
    }
    /// How far a place is beyond it, and how far to its left.
    pub fn seen_from(&self, p: Vec2) -> (f32, f32) {
        let (d, way) = (p - self.at, ahead(self.yaw));
        (d.dot(way), d.dot(left(way)))
    }
}

// ---- the trail ----------------------------------------------------------------------------------------------------------

/// Once round the grounds, from the trailhead and back to it.
pub const TRAIL: [Vec2; 21] = [
    Vec2::new(-793.0, 736.0),
    Vec2::new(-806.0, 748.0),
    Vec2::new(-840.0, 752.0),
    Vec2::new(-876.0, 744.0),
    Vec2::new(-920.0, 748.0),
    Vec2::new(-964.0, 750.0),
    Vec2::new(-988.0, 762.0),
    Vec2::new(-992.5, 790.0),
    Vec2::new(-993.0, 830.0),
    Vec2::new(-988.0, 860.0),
    Vec2::new(-964.0, 875.0),
    Vec2::new(-920.0, 880.0),
    Vec2::new(-870.0, 876.0),
    Vec2::new(-830.0, 882.0),
    Vec2::new(-790.0, 868.0),
    Vec2::new(-756.0, 872.0),
    Vec2::new(-722.0, 850.0),
    Vec2::new(-706.5, 820.0),
    Vec2::new(-706.5, 770.0),
    Vec2::new(-706.5, 738.5),
    Vec2::new(-748.0, 735.5),
];
/// The turning from the trail up to the lookout: after the corner of this number.
pub const CLIMB_AT: usize = 3;
/// Its last corner lies before the ramp, so that one comes to the logs straight and not across.
pub const CLIMB: [Vec2; 4] = [Vec2::new(-873.0, 726.0), Vec2::new(-880.0, 712.5), Vec2::new(-891.0, 712.0), Vec2::new(-955.0, 712.0)];

/// How long the trail is.
pub fn trail_length() -> f32 {
    legs().map(|(a, b)| a.distance(b)).sum()
}
fn legs() -> impl Iterator<Item = (Vec2, Vec2)> {
    (0..TRAIL.len()).map(|i| (TRAIL[i], TRAIL[(i + 1) % TRAIL.len()]))
}
/// A place on the trail so many metres from the trailhead, the way there, and the number of the next corner.
pub fn on_trail(along: f32) -> (Vec2, f32, usize) {
    let mut left = along.rem_euclid(trail_length());
    for (i, (a, b)) in legs().enumerate() {
        let far = a.distance(b);
        if left <= far {
            return (a.lerp(b, left / far), yaw_of(b - a), (i + 1) % TRAIL.len());
        }
        left -= far;
    }
    (TRAIL[0], 0.0, 1)
}

// ---- the hill -----------------------------------------------------------------------------------------------------------

/// Each terrace: least x, greatest x and half width, one step higher than the one before.
const HILL: [[f32; 3]; 4] = [[-980.0, -905.0, 19.0], [-974.0, -919.0, 14.0], [-968.0, -933.0, 9.5], [-962.0, -947.0, 5.5]];
const HILL_Z: f32 = 712.0;
const RISE: f32 = 2.2;
/// How far its sides reach out, and its ramps.
const BANK: f32 = 3.2;
const RAMP: f32 = 11.0;

/// A slab whose upper side goes down from an edge. `down` is the way.
fn slope(edge: Vec3, down: f32, run: f32, wide: f32, thick: f32) -> Brick {
    let (long, pitch) = (run.hypot(RISE), (RISE / run).atan());
    let way = ahead(down);
    let normal = lift(way * pitch.sin(), pitch.cos());
    let middle = edge + lift(way * run / 2.0, -RISE / 2.0) - normal * thick / 2.0;
    Brick {
        at: middle,
        size: Vec3::new(wide, thick, long),
        yaw: down,
        pitch,
        look: Look::Grass,
        ..Brick::on(0.0, 0.0, 0.0, [0.0; 3], GREEN)
    }
}

fn hill(out: &mut Vec<Brick>) {
    let floor = |b: Brick| Brick { solid: Some(Kind::Floor), ..b };
    let mut luck = Luck(0x41A1);
    for (i, [x0, x1, half]) in HILL.into_iter().enumerate() {
        let (foot, top) = (RISE * i as f32, RISE * (i + 1) as f32);
        let (x, wide) = ((x0 + x1) / 2.0, x1 - x0);
        let tint = [0x7f9a55, 0x87a25a, 0x8faa60, 0x9ab26a][i];
        out.push(floor(Brick::on(x, foot, HILL_Z, [wide, RISE, half * 2.0], tint).look(Look::Grass)));
        for (dx, dz, long) in [(0.0, 1.0, wide), (0.0, -1.0, wide), (1.0, 0.0, half * 2.0), (-1.0, 0.0, half * 2.0)] {
            let edge = Vec3::new(x + dx * wide / 2.0, top, HILL_Z + dz * half);
            out.push(Brick { colour: tint - 0x0c0c08, ..floor(slope(edge, yaw_of(Vec2::new(dx, dz)), BANK, long, 0.4)) });
        }
        // Boulders hold the corners.
        for (sx, sz) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let size = luck.between(3.3, 3.8);
            let at = Vec2::new(x + sx * (wide / 2.0 + 1.3), HILL_Z + sz * (half + 1.3));
            let rock = Brick::on(at.x, foot - 0.2, at.y, [size, luck.between(1.9, 2.5), size], 0x8d8a80);
            out.push(rock.turned(luck.between(-0.3, 0.3)).taper(luck.between(0.5, 0.7), luck.between(0.5, 0.7)).look(Look::Concrete));
        }
        // The ramp on the city's side, with a log along each edge.
        let edge = Vec3::new(x1, top, HILL_Z);
        out.push(Brick { colour: EARTH, look: Look::Ground, ..floor(slope(edge, FRAC_PI_2, RAMP, 5.0, 1.6)) });
        for side in [-2.6, 2.6] {
            let log = slope(edge + Vec3::new(0.0, 0.32, side), FRAC_PI_2, RAMP, 0.3, 1.9);
            out.push(Brick { colour: TIMBER, look: Look::Bark, ..log });
        }
        // The path over the terrace to the next ramp.
        let path = if i < 3 { [HILL[i + 1][1] + RAMP, x1] } else { [LOOKOUT.x - 2.0, x1] };
        let path = Brick::flat((path[0] + path[1]) / 2.0, HILL_Z, [path[1] - path[0] + 0.4, 4.0], top + 0.02, EARTH, Look::Ground);
        out.push(path);
    }
    // On top: a rail against the drop, a bench that looks at the city, a sign and a lamp.
    let (y, [x0, x1, half]) = (RISE * 4.0, HILL[3]);
    let corner = |x: f32, z: f32| Vec3::new(x, y, HILL_Z + z);
    wood_fence(out, corner(x1, half), corner(x0, half), 1.05);
    wood_fence(out, corner(x0, half), corner(x0, -half), 1.05);
    wood_fence(out, corner(x0, -half), corner(x1, -half), 1.05);
    out.extend([
        Brick::on(x0 + 1.6, y, HILL_Z + 2.6, [0.5, 0.45, 2.0], TIMBER).look(Look::Boards),
        Brick::on(x0 + 1.25, y + 0.45, HILL_Z + 2.6, [0.1, 0.45, 2.0], TIMBER).look(Look::Boards),
        Brick::on(x0 + 1.2, y, HILL_Z - 3.2, [0.16, 2.6, 0.16], DARK_TIMBER),
        Brick::lamp(x0 + 1.2, y + 2.6, HILL_Z - 3.2, [0.4, 0.3, 0.4]),
    ]);
    board(out, Vec3::new(x0 + 0.5, y + 1.2, HILL_Z), FRAC_PI_2, &[("VIEW", 0.14)], 0x35502f);
}

// ---- pieces -------------------------------------------------------------------------------------------------------------

/// A wall nobody sees, from one place to another.
fn wall(out: &mut Vec<Brick>, a: Vec3, b: Vec3, high: f32) {
    let (m, way) = ((a + b) / 2.0, flat(b - a));
    out.push(Brick { seen: false, ..Brick::on(m.x, m.y, m.z, [0.14, high, way.length() + 0.14], 0).turned(yaw_of(way)) });
}
fn posts(out: &mut Vec<Brick>, a: Vec3, b: Vec3, apart: f32, high: f32, colour: u32) {
    let n = (a.distance(b) / apart).round().max(1.0) as usize;
    for i in 0..=n {
        let p = a.lerp(b, i as f32 / n as f32);
        out.push(Brick::on(p.x, p.y, p.z, [0.16, high, 0.16], colour).thin());
    }
}
fn rail(a: Vec3, b: Vec3, y: f32, thick: f32, colour: u32) -> Brick {
    let (m, way) = ((a + b) / 2.0, flat(b - a));
    Brick::on(m.x, m.y + y, m.z, [0.07, thick, way.length()], colour).turned(yaw_of(way)).thin()
}
/// Posts and two rails, low enough to jump.
fn wood_fence(out: &mut Vec<Brick>, a: Vec3, b: Vec3, high: f32) {
    wall(out, a, b, high);
    posts(out, a, b, 4.0, high, DARK_TIMBER);
    out.extend([rail(a, b, high * 0.42, 0.12, TIMBER), rail(a, b, high - 0.14, 0.12, TIMBER)]);
}
/// Round a rectangle, with one opening: in the side that begins at this corner (0 is the least, then along z), from and to.
fn pen(out: &mut Vec<Brick>, (low, high): (Vec2, Vec2), side: usize, gap: [f32; 2]) {
    let corners = [low, Vec2::new(low.x, high.y), high, Vec2::new(high.x, low.y)].map(|p| lift(p, 0.0));
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        if i == side {
            let far = a.distance(b);
            wood_fence(out, a, a.lerp(b, gap[0] / far), 1.1);
            wood_fence(out, a.lerp(b, gap[1] / far), b, 1.1);
        } else {
            wood_fence(out, a, b, 1.1);
        }
    }
}

/// Letters of three by five, each row from the left with 4, 2 and 1.
const LETTERS: [(char, [u8; 5]); 27] = [
    ('A', [2, 5, 7, 5, 5]),
    ('B', [6, 5, 6, 5, 6]),
    ('C', [3, 4, 4, 4, 3]),
    ('D', [6, 5, 5, 5, 6]),
    ('E', [7, 4, 6, 4, 7]),
    ('G', [3, 4, 5, 5, 3]),
    ('H', [5, 5, 7, 5, 5]),
    ('I', [7, 2, 2, 2, 7]),
    ('J', [1, 1, 1, 5, 2]),
    ('K', [5, 5, 6, 5, 5]),
    ('L', [4, 4, 4, 4, 7]),
    ('M', [5, 7, 7, 5, 5]),
    ('N', [6, 5, 5, 5, 5]),
    ('O', [7, 5, 5, 5, 7]),
    ('P', [6, 5, 6, 4, 4]),
    ('R', [6, 5, 6, 5, 5]),
    ('S', [7, 4, 7, 1, 7]),
    ('T', [7, 2, 2, 2, 2]),
    ('U', [5, 5, 5, 5, 7]),
    ('V', [5, 5, 5, 5, 2]),
    ('W', [5, 5, 7, 7, 5]),
    ('1', [2, 6, 2, 2, 7]),
    ('2', [7, 1, 7, 4, 7]),
    ('3', [7, 1, 3, 1, 7]),
    ('4', [5, 5, 7, 1, 1]),
    ('6', [7, 4, 7, 5, 7]),
    ('7', [7, 1, 2, 2, 2]),
];
fn letter(c: char) -> [u8; 5] {
    match c {
        '5' => letter('S'),
        '8' => [7, 5, 7, 5, 7],
        _ => LETTERS.iter().find(|l| l.0 == c).map_or([0; 5], |l| l.1),
    }
}
fn wide(text: &str, cell: f32) -> f32 {
    (text.len() * 4 - 1) as f32 * cell
}

/// Lines of block letters on a board that looks the way of `yaw`; `foot` is the middle of its lower edge. Each line has the size of
/// one dot.
fn board(out: &mut Vec<Brick>, foot: Vec3, yaw: f32, lines: &[(&str, f32)], colour: u32) {
    let (way, right) = (ahead(yaw), left(ahead(yaw)));
    let high = lines.iter().map(|l| l.1 * 6.5).sum::<f32>() + lines[0].1;
    let across = lines.iter().map(|l| wide(l.0, l.1) + l.1 * 3.0).fold(0.0, f32::max);
    out.push(Brick::on(foot.x, foot.y, foot.z, [across, high, 0.12], colour).turned(yaw).look(Look::Boards));
    let mut y = foot.y + high;
    for (text, cell) in lines {
        y -= cell * 1.25;
        for (i, c) in text.chars().enumerate() {
            for (row, bits) in letter(c).into_iter().enumerate() {
                // Dots beside each other are one box.
                let mut k = 0;
                while k < 3 {
                    let lit = |k: usize| k < 3 && bits >> (2 - k) & 1 == 1;
                    let from = k;
                    while lit(k) {
                        k += 1;
                    }
                    if k > from {
                        let x = (i * 4 + from) as f32 * cell + (k - from) as f32 * cell / 2.0 - wide(text, *cell) / 2.0;
                        let p = flat(foot) + right * x + way * 0.08;
                        let size = [(k - from) as f32 * cell, *cell, 0.05];
                        out.push(Brick::on(p.x, y - (row + 1) as f32 * cell, p.y, size, 0xf4ead0).turned(yaw).thin());
                    }
                    k += 1;
                }
            }
        }
        y -= cell * 5.25;
    }
}

/// A board on two posts.
fn sign(out: &mut Vec<Brick>, at: Vec2, yaw: f32, lines: &[(&str, f32)]) {
    let half = lines.iter().map(|l| wide(l.0, l.1) + l.1 * 3.0).fold(0.0, f32::max) / 2.0;
    for s in [-1.0, 1.0] {
        let p = at + left(ahead(yaw)) * s * (half - 0.1) - ahead(yaw) * 0.1;
        out.push(Brick::on(p.x, 0.0, p.y, [0.12, 1.3, 0.12], DARK_TIMBER));
    }
    board(out, lift(at, 1.2), yaw, lines, 0x35502f);
}

fn lamp_post(out: &mut Vec<Brick>, x: f32, z: f32, high: f32) {
    out.push(Brick::on(x, 0.0, z, [0.18, high, 0.18], STEEL));
    out.push(Brick::lamp(x, high, z, [0.45, 0.3, 0.45]));
}

/// A strip of ground between two places.
fn strip(a: Vec2, b: Vec2, wide: f32, y: f32, colour: u32) -> Brick {
    let m = (a + b) / 2.0;
    Brick::flat(m.x, m.y, [wide, a.distance(b) + wide * 0.6], y, colour, Look::Ground).turned(yaw_of(b - a))
}

// ---- what is built ------------------------------------------------------------------------------------------------------

fn road(out: &mut Vec<Brick>) {
    const ASPHALT: u32 = 0x3b3e41;
    let lane = |x: f32, z: f32, size: [f32; 2]| Brick::flat(x, z, size, 0.0, ASPHALT, Look::Asphalt);
    let end = ROAD_X[1] - WIDE / 2.0;
    out.push(lane((ROAD_X[0] + end) / 2.0, ROAD_Z, [ROAD_X[0] - end, WIDE]));
    let (from, to) = (ROAD_Z + WIDE / 2.0, AISLE + WIDE / 2.0);
    // In pieces, so that far ones are left out of the picture.
    let pieces = 3;
    let long = (to - from) / pieces as f32;
    for i in 0..pieces {
        out.push(lane(ROAD_X[1], from + long * (i as f32 + 0.5), [WIDE, long]));
    }
    let west = -726.0;
    out.push(lane((end + west) / 2.0, AISLE, [end - west, WIDE]));
    let dash = |x: f32, z: f32, size: [f32; 2]| Brick::flat(x, z, size, 0.02, 0xd8d6cc, Look::Plain);
    for i in 0..5 {
        out.push(dash(-608.0 - i as f32 * 9.5, ROAD_Z, [3.0, 0.16]));
        out.push(dash(-670.0 - i as f32 * 9.5, AISLE, [3.0, 0.16]));
    }
    for i in 0..16 {
        out.push(dash(ROAD_X[1], 541.0 + i as f32 * 9.6, [0.16, 3.0]));
    }
    for i in 0..5 {
        lamp_post(out, ROAD_X[1] + 5.0, 545.0 + i as f32 * 34.0, 5.0);
    }
    lamp_post(out, -630.0, ROAD_Z + 5.0, 5.0);
    lamp_post(out, -684.0, AISLE - 5.2, 5.0);
    sign(out, Vec2::new(-611.0, 536.5), FRAC_PI_2, &[("HORSES", 0.2)]);
    // The arch over the way in.
    for z in [-6.2, 6.2] {
        out.push(Brick::on(GATE.x, 0.0, AISLE + z, [0.5, 8.0, 0.5], DARK_TIMBER).look(Look::Bark));
    }
    board(out, Vec3::new(GATE.x + 0.1, 4.7, AISLE), FRAC_PI_2, &[("LOOSE REIN", 0.25), ("STABLES", 0.2)], 0x35502f);
    for z in [-4.4, 4.4] {
        out.push(Brick::lamp(GATE.x + 0.4, 4.4, AISLE + z, [0.3, 0.25, 0.3]));
    }
}

fn barn(out: &mut Vec<Brick>) {
    let ((x0, z0), (x1, z1)) = ((BARN.0.x, BARN.0.y), (BARN.1.x, BARN.1.y));
    let (x, long, high) = ((x0 + x1) / 2.0, x1 - x0, 3.5);
    let plank = |x: f32, y: f32, z: f32, size: [f32; 3]| Brick::on(x, y, z, size, BARN_RED).look(Look::Boards);
    out.push(Brick::flat(x, AISLE, [long, z1 - z0], 0.03, 0xa9957a, Look::Concrete));
    for z in [z0, z1] {
        out.push(plank(x, 0.0, z, [long + 0.2, high, 0.2]));
    }
    let side = AISLE - DOOR - z0;
    for end in [x0, x1] {
        for z in [z0 + side / 2.0, z1 - side / 2.0] {
            out.push(plank(end, 0.0, z, [0.2, high, side]));
        }
        out.push(plank(end, 3.2, AISLE, [0.24, 0.5, DOOR * 2.0 + 0.2]));
        // The gable, white round the door.
        for (i, half) in [6.2, 4.4, 2.6, 0.7].into_iter().enumerate() {
            out.push(plank(end, high + 0.62 * i as f32, AISLE, [0.2, 0.62, half * 2.0]));
        }
        let front = end + if end > x { 0.13 } else { -0.13 };
        out.push(Brick::on(front, 3.2, AISLE, [0.05, 0.16, DOOR * 2.0 + 0.3], WHITE).thin());
        for z in [-DOOR - 0.08, DOOR + 0.08] {
            out.push(Brick::on(front, 0.0, AISLE + z, [0.05, 3.2, 0.16], WHITE).thin());
        }
    }
    // The roof.
    let (half, rise) = ((z1 - z0) / 2.0 + 0.7, 2.7);
    let pitch = (rise / half).atan();
    for s in [-1.0, 1.0] {
        let at = Vec3::new(x, high + rise / 2.0 + 0.05, AISLE + s * half / 2.0);
        let size = Vec3::new(long + 1.6, 0.2, half.hypot(rise) + 0.1);
        let one = Brick { at, size, pitch: pitch * s, look: Look::RoofTile, ..Brick::on(0.0, 0.0, 0.0, [0.0; 3], 0x6a6f74) };
        out.push(one);
    }
    // The boxes: walls between them, half a wall beside each opening.
    let wood = |x: f32, y: f32, z: f32, size: [f32; 3]| Brick::on(x, y, z, size, 0x9a764c).look(Look::Boards);
    for (row, boxes) in [(-1.0, 6), (1.0, 4)] {
        let (front, middle) = (AISLE + row * 2.2, AISLE + row * 5.0);
        for i in 0..=boxes {
            let x = x0 + 0.5 + 4.2 * i as f32;
            out.push(wood(x, 0.0, middle, [0.12, 1.9, 5.6]));
            out.push(wood(x, 0.0, front, [0.2, high, 0.2]));
        }
        for i in 0..boxes {
            let x = x0 + 2.6 + 4.2 * i as f32;
            for s in [-1.55, 1.55] {
                out.push(wood(x + s, 0.0, front, [1.1, 1.25, 0.1]));
            }
            out.push(Brick::flat(x, middle, [3.9, 5.3], 0.05, 0xd2b45c, Look::Ground));
            let hay = Brick::on(x + 1.5, 0.9, AISLE + row * 7.5, [0.9, 0.5, 0.5], 0xc8b04e).thin();
            out.push(hay);
        }
    }
    // The office takes two boxes.
    let office = Vec2::new(x1 - 4.3, AISLE + 5.0);
    out.extend([
        Brick::on(office.x, 0.0, office.y, [8.2, 2.9, 5.6], 0xd8cdb4).look(Look::Stucco),
        Brick::on(x1 + 0.12, 1.0, office.y + 1.4, [0.06, 1.1, 1.6], 0x26343b).thin().code(DARK_GLASS),
        Brick::on(x1 + 0.12, 0.0, office.y - 1.0, [0.06, 2.1, 1.0], DARK_TIMBER).thin(),
    ]);
    for i in 0..3 {
        out.push(Brick::lamp(x0 + 5.0 + 8.0 * i as f32, 3.1, AISLE, [0.7, 0.14, 0.3]));
    }
    for (x, s) in [(x0, -1.0), (x1, 1.0)] {
        out.push(Brick::lamp(x + s * 0.3, 3.45, AISLE, [0.3, 0.25, 0.5]));
    }
}

fn yard(out: &mut Vec<Brick>) {
    out.extend([
        Brick::flat(-732.0, 706.0, [64.0, 52.0], -0.015, TAN, Look::Ground),
        // Where the visitors park.
        Brick::flat(-718.0, 717.0, [24.0, 20.0], 0.0, 0x77716a, Look::Asphalt),
    ]);
    for i in 0..7 {
        out.push(Brick::flat(-729.0 + i as f32 * 3.6, 718.0, [0.12, 5.4], 0.02, WHITE, Look::Plain));
    }
    // The hitching rail and the trough.
    let z = RAIL[0].0.z - 1.9;
    for x in [-756.0, -750.4, -744.8] {
        out.push(Brick::on(x, 0.0, z, [0.18, 1.15, 0.18], DARK_TIMBER));
    }
    out.push(Brick::on(-750.4, 0.95, z, [11.4, 0.14, 0.14], TIMBER));
    let water = |x: f32, z: f32| {
        [Brick::on(x, 0.0, z, [2.4, 0.6, 0.8], 0x8a8f8c), Brick::on(x, 0.6, z, [2.2, 0.01, 0.6], 0x4a6f7c).thin().code(DARK_GLASS)]
    };
    out.extend(water(-740.0, z));
    out.extend(water(-820.0, 675.0));
    out.push(Brick::on(-836.0, 0.0, 675.0, [2.6, 1.1, 1.0], 0xc8b04e).look(Look::Ground).taper(0.8, 0.7));
    // Straw.
    for (x, y, h) in [(-767.5, 689.6, 0.0), (-770.2, 689.6, 0.0), (-768.8, 689.6, 0.9), (-773.4, 689.8, 0.0)] {
        out.push(Brick::on(x, h, y, [2.4, 0.9, 1.1], 0xcdb35a).look(Look::Ground));
    }
    for (x, z) in [(-758.0, 711.0), (-738.0, 682.0), (-731.0, 729.0)] {
        lamp_post(out, x, z, 4.6);
    }
    sign(out, Vec2::new(-753.5, 740.6), PI, &[("JUMPS", 0.14)]);
    sign(out, Vec2::new(-798.0, 733.0), FRAC_PI_2, &[("TRAIL", 0.14), ("TRACK", 0.14)]);
    lamp_post(out, TRAILHEAD.x + 7.0, TRAILHEAD.z - 1.0, 4.6);
    pen(out, PADDOCK, 2, [PADDOCK.1.y - AISLE - 2.6, PADDOCK.1.y - AISLE + 2.6]);
}

fn arena(out: &mut Vec<Brick>) {
    let m = (ARENA.0 + ARENA.1) / 2.0;
    let size = ARENA.1 - ARENA.0;
    out.push(Brick::flat(m.x, m.y, [size.x, size.y], 0.0, SAND, Look::Ground));
    // Its opening is in the side towards the yard, which begins at the greatest x.
    pen(out, ARENA, 3, [ARENA.1.x - ARENA_GATE - 3.0, ARENA.1.x - ARENA_GATE + 3.0]);
    let paint = [0xc2453a, 0x3a68a8, 0xd9a52f, 0x3f8a55];
    for (i, f) in FENCES.iter().enumerate() {
        let (way, side) = (ahead(f.yaw), left(ahead(f.yaw)));
        for s in [-1.0, 1.0] {
            let p = f.at + side * s * (FENCE_HALF + 0.3);
            out.push(Brick::on(p.x, 0.0, p.y, [0.55, 1.45, 0.4], WHITE).turned(f.yaw).taper(0.8, 0.5));
            out.push(Brick::on(p.x, 0.5, p.y, [0.57, 0.3, 0.42], paint[i % 4]).turned(f.yaw).thin());
        }
        let number = char::from(b'1' + i as u8).to_string();
        let foot = lift(f.at + side * (FENCE_HALF + 0.3) - way * 0.3, 1.5);
        board(out, foot, f.yaw + PI, &[(number.as_str(), 0.13)], 0x24303c);
    }
    let line = COURSE_START;
    out.push(Brick::flat(line.x, line.y, [0.25, 6.0], 0.02, WHITE, Look::Plain));
    for (x, z) in [(ARENA.0.x + 1.0, ARENA.0.y + 1.0), (ARENA.1.x - 1.0, ARENA.1.y - 1.0), (-752.0, ARENA.1.y - 1.0)] {
        lamp_post(out, x, z, 6.0);
    }
}

fn track(out: &mut Vec<Brick>) {
    // The sand, in pieces across the way.
    let pieces = 44;
    let step = LAP / pieces as f32;
    for i in 0..pieces {
        let ((p, yaw), y) = (on_track((i as f32 + 0.5) * step, 0.0), if i % 2 == 0 { 0.0 } else { -0.012 });
        // In a bend the outer edge is longer.
        let long = step * (1.0 + TRACK_HALF / BEND) + 0.3;
        out.push(Brick::flat(p.x, p.y, [TRACK_HALF * 2.0, long], y, SAND - 0x0a0c0c, Look::Ground).turned(yaw));
    }
    for (off, from) in [(-TRACK_HALF - 0.6, 0.0), (TRACK_HALF + 0.6, 0.0)] {
        let n = 52;
        for i in 0..n {
            let at = |i: usize| lift(on_track(from + LAP * i as f32 / n as f32, off).0, 0.0);
            let (a, b) = (at(i), at(i + 1));
            // The way in is on the outside of the straight next to the yard, before the line.
            if off > 0.0 && a.z < TRACK.y && (-866.0..-846.0).contains(&((a.x + b.x) / 2.0)) {
                continue;
            }
            wall(out, a, b, 1.05);
            out.push(rail(a, b, 0.9, 0.12, WHITE));
            out.push(Brick::on(a.x, 0.0, a.z, [0.1, 1.0, 0.1], WHITE).thin());
        }
    }
    // The line, and a gate over it.
    let (p, _) = on_track(0.0, 0.0);
    for i in 0..8 {
        for k in 0..2 {
            let colour = if (i + k) % 2 == 0 { WHITE } else { 0x2c2f33 };
            out.push(Brick::flat(p.x - 0.35 + 0.7 * k as f32, p.y - 5.25 + 1.5 * i as f32, [0.7, 1.5], 0.02, colour, Look::Plain));
        }
    }
    for s in [-1.0, 1.0] {
        out.push(Brick::on(p.x, 0.0, p.y + s * 7.2, [0.35, 5.4, 0.35], WHITE));
    }
    out.push(Brick::on(p.x, 4.5, p.y, [0.25, 0.25, 14.4], WHITE));
    board(out, Vec3::new(p.x + 0.2, 4.3, p.y), FRAC_PI_2, &[("START", 0.22)], 0x8c3a2e);
    for along in [30.0, LAP * 0.25, LAP * 0.5, LAP * 0.75, LAP - 30.0] {
        let (q, _) = on_track(along, TRACK_HALF + 1.6);
        lamp_post(out, q.x, q.y, 6.0);
    }
    // Three steps to watch from.
    for i in 0..3 {
        let size = [16.0, 0.4 * (i + 1) as f32, 0.9];
        out.push(Brick::on(p.x - 18.0, 0.0, p.y - 9.0 - 0.9 * i as f32, size, TIMBER).look(Look::Boards));
    }
}

/// Whether a tree may stand there.
fn free(p: Vec2) -> bool {
    let off = |(low, high): (Vec2, Vec2), by: f32| p.x < low.x - by || p.x > high.x + by || p.y < low.y - by || p.y > high.y + by;
    let near = |a: Vec2, b: Vec2| {
        let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        a.lerp(b, t).distance(p)
    };
    let hill = (Vec2::new(HILL[0][0] - 4.0, HILL_Z - 23.0), Vec2::new(HILL[0][1] + 16.0, HILL_Z + 23.0));
    let yard = (Vec2::new(-796.0, 676.0), Vec2::new(-700.0, 742.0));
    let track = track_at(p).1;
    off(BARN, 4.0)
        && off(PADDOCK, 2.5)
        && off(ARENA, 3.0)
        && off(hill, 1.0)
        && off(yard, 0.0)
        && !(-60.0..12.0).contains(&track)
        && legs().all(|(a, b)| near(a, b) > 4.2)
        && near(TRAIL[CLIMB_AT], CLIMB[0]) > 5.0
        && near(CLIMB[0], CLIMB[1]) > 5.0
        && near(CLIMB[1], CLIMB[2]) > 5.0
        && near(TRAIL[0], on_track(LAP - 40.0, 8.0).0) > 5.0
}

fn trees(out: &mut Vec<Brick>) {
    let mut luck = Luck(0x7E11);
    let mut stand: Vec<Vec2> = Vec::new();
    for _ in 0..900 {
        let p = Vec2::new(luck.between(GROUNDS.0.x + 3.0, GROUNDS.1.x - 3.0), luck.between(GROUNDS.0.y + 3.0, GROUNDS.1.y - 3.0));
        // In groves: where two slow waves meet.
        let grove = (p.x * 0.05).sin() + (p.y * 0.071 + 1.0).cos();
        if stand.len() < 64 && grove > 0.1 && free(p) && stand.iter().all(|q| q.distance(p) > 4.5) {
            stand.push(p);
        }
    }
    for p in stand {
        let (size, turn, tint) = (luck.between(0.8, 1.25), luck.between(0.0, FRAC_PI_2), luck.unit());
        out.push(Brick::on(p.x, 0.0, p.y, [0.42 * size, 2.2 * size, 0.42 * size], 0x5e4630).turned(turn).look(Look::Bark));
        let green = if tint < 0.5 { 0x4a6b3c } else { 0x577a42 };
        for (i, (y, wide, high)) in [(1.3, 4.2, 3.2), (3.3, 3.3, 2.8), (5.2, 2.3, 2.8)].into_iter().enumerate() {
            let size3 = [wide * size, high * size, wide * size];
            let crown = Brick::on(p.x, y * size, p.y, size3, green).turned(turn + i as f32 * 0.7).look(Look::Leaf);
            out.push(crown.taper(0.16, 0.16).thin());
        }
    }
}

/// Everything that is built here.
pub fn bricks() -> Vec<Brick> {
    let mut out = Vec::new();
    // The grounds are greener than the country round them.
    let (low, size) = (GROUNDS.0, GROUNDS.1 - GROUNDS.0);
    let cells = Vec2::new(12.0, 10.0);
    let cell = size / cells;
    for i in 0..cells.x as i32 * cells.y as i32 {
        let k = Vec2::new((i % 12) as f32 + 0.5, (i / 12) as f32 + 0.5);
        let p = low + cell * k;
        out.push(Brick::flat(p.x, p.y, [cell.x, cell.y], -0.05, GREEN, Look::Grass));
    }
    road(&mut out);
    barn(&mut out);
    yard(&mut out);
    arena(&mut out);
    track(&mut out);
    hill(&mut out);
    for (i, (a, b)) in legs().enumerate() {
        out.push(strip(a, b, 3.4, if i % 2 == 0 { -0.022 } else { -0.034 }, EARTH));
    }
    out.push(strip(TRAIL[CLIMB_AT], CLIMB[0], 3.4, -0.028, EARTH));
    out.push(strip(CLIMB[0], CLIMB[1], 3.4, -0.022, EARTH));
    out.push(strip(CLIMB[1], CLIMB[2], 3.4, -0.034, EARTH));
    out.push(strip(TRAIL[0], on_track(LAP - 40.0, 4.0).0, 4.0, -0.028, EARTH));
    trees(&mut out);
    out
}

/// What people, cars and horses run into. Goes into the city's `World` once.
pub fn solids() -> Vec<Obb> {
    bricks().iter().filter_map(Brick::obb).collect()
}

/// The lamps, just over their tops: where, and in which colour.
pub fn lamps() -> Vec<(Vec3, u32)> {
    bricks().iter().filter(|b| b.code == LAMP).map(|b| (b.at + Vec3::Y * (b.size.y / 2.0 + 0.2), b.colour)).collect()
}

/// Whether hooves ring there: on the road, in the barn and in the streets of the city.
pub fn hard(p: Vec2) -> bool {
    let within = |a: Vec2, b: Vec2| p.cmpgt(a).all() && p.cmplt(b).all();
    p.x > -608.0
        || within(BARN.0, BARN.1)
        || within(Vec2::new(-665.0, 525.0), Vec2::new(-597.0, 534.0))
        || within(Vec2::new(-664.5, 525.0), Vec2::new(-656.0, 704.0))
        || within(Vec2::new(-726.0, 696.0), Vec2::new(-656.0, 704.0))
        || within(Vec2::new(-730.0, 707.0), Vec2::new(-706.0, 727.0))
}

/// How far out of the grounds a place is.
pub fn off_grounds(p: Vec2) -> f32 {
    p.distance(p.clamp(GROUNDS.0, GROUNDS.1))
}

/// How many horses live here.
pub const HORSES: usize = RESIDENTS.len();
