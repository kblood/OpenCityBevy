//! Where everything on the farm is, and what it is built of. West is -x and the city lies in the east; z grows towards the south.

use crate::shape::{Brick, DARK_GLASS, LAMP, LIT, Look, Shape, mix};
use glam::{Vec2, Vec3, Vec4};
use std::sync::LazyLock;

pub const NAME: &str = "Sorrel End Farm";

const fn v(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}
/// A rectangle of the ground: least and greatest corner.
pub type Plot = (Vec2, Vec2);
pub fn inside(p: Vec2, plot: &Plot) -> bool {
    p.cmpge(plot.0).all() && p.cmple(plot.1).all()
}
/// How far a rectangle is from a place, 0 inside.
pub fn gap(p: Vec2, (low, high): &Plot) -> f32 {
    p.distance(p.clamp(*low, *high))
}

/// The whole farm, without its road.
pub const LAND: Plot = (v(-1000.0, 330.0), v(-700.0, 620.0));
/// The road from the pavement of the city's west street.
pub const ROAD: Plot = (v(-700.0, 416.7), v(-607.2, 423.7));
pub const DRIVE: Plot = (v(-772.0, 417.2), v(-700.0, 423.2));
pub const YARD: Plot = (v(-840.0, 395.0), v(-772.0, 449.0));
/// Between the barn and the cows' gate.
pub const BACK_YARD: Plot = (v(-866.0, 434.0), v(-838.0, 462.0));
pub const TRACK: Plot = (v(-775.0, 449.0), v(-769.0, 616.0));
pub const LANE: Plot = (v(-866.0, 512.5), v(-775.0, 519.5));
pub const BARN: Plot = (v(-860.0, 406.0), v(-840.0, 434.0));
/// Both doors of the barn are here, along z.
pub const BARN_DOOR: [f32; 2] = [417.2, 422.8];
pub const SHED: Plot = (v(-816.0, 449.0), v(-796.0, 459.0));
/// The door of the milking shed, along x.
pub const SHED_DOOR: [f32; 2] = [-809.0, -803.0];
pub const HOUSE: Plot = (v(-749.0, 435.0), v(-735.0, 445.0));
pub const TOOLS: Plot = (v(-786.0, 383.0), v(-773.0, 393.0));
pub const SILO: Vec2 = v(-848.0, 441.0);
pub const POND: Vec2 = v(-735.0, 372.0);
pub const POND_RADII: Vec2 = v(20.0, 13.0);
pub const POND_TOP: f32 = 0.1;

pub const PASTURE: Plot = (v(-996.0, 336.0), v(-866.0, 470.0));
pub const SHEEP_FIELD: Plot = (v(-996.0, 484.0), v(-866.0, 614.0));
pub const PEN: Plot = (v(-866.0, 493.0), v(-850.0, 509.0));
/// The way from the sheep's field into the pen, along z.
pub const PEN_DOOR: [f32; 2] = [497.5, 504.5];
pub const BULL_FIELD: Plot = (v(-840.0, 470.0), v(-777.0, 511.0));
pub const GOAT_FIELD: Plot = (v(-862.0, 336.0), v(-776.0, 366.0));
pub const STY: Plot = (v(-836.0, 372.0), v(-813.0, 393.0));
pub const HEN_RUN: Plot = (v(-806.0, 372.0), v(-788.0, 393.0));
pub const HEN_HOUSE: Plot = (v(-805.0, 373.0), v(-799.5, 376.5));
pub const PLOUGH_FIELD: Plot = (v(-767.0, 466.0), v(-706.0, 612.0));
/// The gap in its west fence, along z.
pub const PLOUGH_GAP: [f32; 2] = [479.0, 486.0];
pub const WHEAT: Plot = (v(-840.0, 521.0), v(-777.0, 612.0));

/// Roofs on posts, where the sheep and the goats stand in the rain.
pub const SHEEP_ROOF: Plot = (v(-990.0, 590.0), v(-974.0, 598.0));
pub const GOAT_ROOF: Plot = (v(-860.0, 339.0), v(-849.0, 346.0));
pub const STY_ROOF: Plot = (v(-835.0, 373.0), v(-814.0, 379.0));

/// Water, for whoever is thirsty: middle and size.
pub const TROUGHS: [(Vec2, Vec2); 5] = [
    (v(-880.0, 440.0), v(1.0, 5.0)),
    (v(-880.0, 530.0), v(1.0, 4.0)),
    (v(-790.0, 339.0), v(4.0, 1.0)),
    (v(-792.0, 473.0), v(4.0, 1.0)),
    (v(-830.0, 390.5), v(4.0, 0.9)),
];
/// The feed bin beside the barn's east door.
pub const FEED: Vec3 = Vec3::new(-838.9, 0.0, 412.0);
/// Where eggs lie: in the run, and wherever a hen thinks nobody looks.
pub const NESTS: [Vec3; 8] = [
    Vec3::new(-798.6, 0.0, 374.6),
    Vec3::new(-789.5, 0.0, 373.6),
    Vec3::new(-789.6, 0.0, 390.4),
    Vec3::new(-804.6, 0.0, 386.0),
    Vec3::new(-784.6, 0.0, 384.6),
    Vec3::new(-841.2, 0.0, 431.6),
    Vec3::new(-817.6, 0.0, 450.6),
    Vec3::new(-829.0, 0.0, 397.2),
];

/// The tractor under its roof, and the van in the yard, with the way they look.
pub const TRACTOR: (Vec3, f32) = (Vec3::new(-779.5, 0.05, 388.5), 0.0);
pub const VAN: (Vec3, f32) = (Vec3::new(-787.0, 0.05, 441.0), std::f32::consts::FRAC_PI_2);

/// The farmer and the two who help. The way they look as they wait.
pub const AGDA: (Vec3, f32) = (Vec3::new(-767.0, 0.05, 426.0), 2.4);
pub const PIM: (Vec3, f32) = (Vec3::new(-791.5, 0.05, 437.6), 2.2);
pub const LOWELL: (Vec3, f32) = (Vec3::new(-861.0, 0.05, 511.2), 1.2);
/// In front of the door of the farmhouse.
pub const DOORSTEP: Vec2 = v(-742.0, 433.6);

/// Boards with something to read: where one stands to read them, and what they say.
pub const NOTES: [(Vec2, &str); 4] = [
    (v(-808.0, 467.6), "BULL. HE IS NOT DEAF, HE IS IGNORING YOU."),
    (v(-864.6, 460.0), "COWS CROSS AT HALF PAST SIX, TWICE A DAY. THEY DO NOT WAIT."),
    (v(-711.0, 416.8), "SORREL END FARM. WORK FOR ANYBODY WITH TWO HANDS. ASK AGDA."),
    (v(-752.0, 389.0), "THE GEESE OWN THE POND. WE ONLY PAY FOR IT."),
];

// ---- gates --------------------------------------------------------------------------------------------------------------

/// A gate for people, hung at `post`; closed it reaches to `end`.
#[derive(Clone, Copy, Debug)]
pub struct Gate {
    pub post: Vec2,
    pub end: Vec2,
    /// Which way it opens, seen from above.
    pub left: bool,
    /// Only the shepherd opens this one.
    pub kept: bool,
}
const fn gate(post: Vec2, end: Vec2, left: bool) -> Gate {
    Gate { post, end, left, kept: false }
}
pub const GATE_HIGH: f32 = 1.2;
pub const GATES: [Gate; 6] = [
    gate(v(-866.0, 452.0), v(-866.0, 457.0), true),
    gate(v(-866.0, 513.5), v(-866.0, 518.5), true),
    gate(v(-812.0, 470.0), v(-807.0, 470.0), true),
    gate(v(-811.0, 366.0), v(-807.0, 366.0), false),
    gate(v(-799.0, 393.0), v(-796.0, 393.0), false),
    Gate { post: v(-866.0, PEN_DOOR[0]), end: v(-866.0, PEN_DOOR[1]), left: false, kept: true },
];

// ---- colours ------------------------------------------------------------------------------------------------------------

const MEADOW: u32 = 0x7a8c55;
const LUSH: u32 = 0x6d8a48;
const WORN: u32 = 0x8a8a58;
const GRAVEL: u32 = 0xa39a86;
const DIRT: u32 = 0x8b7354;
const SOIL: u32 = 0x73583c;
const STRAW: u32 = 0xc2a55a;
const WOOD: u32 = 0x7a6248;
const OLD_WOOD: u32 = 0x8d8273;
const RED: u32 = 0x8f3f30;
const TRIM: u32 = 0xe8e1cf;
const LIME: u32 = 0xe4ddca;
const TIN: u32 = 0x7d8487;
const SLATE: u32 = 0x5d5a5c;
const CLAY: u32 = 0xa65f42;
const WATER: u32 = 0x3f6b74;
const LEAVES: u32 = 0x4d6b35;

/// A part of the farm with how far off it is still drawn.
pub struct Site {
    pub name: &'static str,
    pub until: f32,
    pub shape: Shape,
}

/// Where a lamp is, and how far it lights the ground.
pub const LAMPS: [Vec4; 12] = [
    Vec4::new(-622.0, 4.4, 415.0, 11.0),
    Vec4::new(-662.0, 4.4, 415.0, 11.0),
    Vec4::new(-701.0, 4.4, 414.6, 11.0),
    Vec4::new(-738.0, 4.4, 425.6, 11.0),
    Vec4::new(-773.0, 4.4, 414.0, 12.0),
    Vec4::new(-801.0, 4.4, 447.6, 12.0),
    Vec4::new(-823.0, 4.4, 396.0, 12.0),
    Vec4::new(-838.8, 4.4, 425.4, 12.0),
    Vec4::new(-850.0, 4.4, 420.0, 13.0),
    Vec4::new(-806.0, 3.2, 454.0, 9.0),
    Vec4::new(-779.5, 3.2, 387.0, 8.0),
    Vec4::new(-863.0, 4.4, 510.6, 11.0),
];
/// The first of these stand on posts of their own, the others hang under a roof.
fn on_post(i: usize) -> bool {
    !(8..11).contains(&i)
}

pub static SITES: LazyLock<Vec<Site>> = LazyLock::new(|| {
    let site = |name, until, build: fn(&mut Shape)| {
        let mut shape = Shape::default();
        build(&mut shape);
        Site { name, until, shape }
    };
    vec![
        site("land", f32::MAX, land),
        site("pond", f32::MAX, pond),
        site("barn", f32::MAX, barn),
        site("silo", f32::MAX, silo),
        site("shed", f32::MAX, shed),
        site("house", f32::MAX, house),
        site("tools", 420.0, tools),
        site("pens", 300.0, pens),
        site("west fences", 300.0, |s| {
            s.paddock(PASTURE.0, PASTURE.1, &[(1, BARN_DOOR[0], BARN_DOOR[1]), (1, 452.0, 457.0)], OLD_WOOD);
            s.paddock(SHEEP_FIELD.0, SHEEP_FIELD.1, &[(1, PEN_DOOR[0], PEN_DOOR[1]), (1, 513.5, 518.5)], OLD_WOOD);
            s.paddock(PEN.0, PEN.1, &[(0, PEN.0.y, PEN.1.y)], WOOD);
        }),
        site("west things", 240.0, west_things),
        site("east fences", 300.0, |s| {
            s.paddock(BULL_FIELD.0, BULL_FIELD.1, &[(2, -812.0, -807.0)], WOOD);
            s.paddock(PLOUGH_FIELD.0, PLOUGH_FIELD.1, &[(0, PLOUGH_GAP[0], PLOUGH_GAP[1])], OLD_WOOD);
        }),
        site("wheat", 230.0, wheat),
        site("yard", 240.0, yard),
        site("road", 420.0, road),
        site("trees", 700.0, trees),
    ]
});

/// All that stands in the way.
pub fn solid() -> impl Iterator<Item = &'static Brick> {
    SITES.iter().flat_map(|s| &s.shape.bricks).filter(|b| b.solid)
}

fn floor(s: &mut Shape, plot: Plot, y: f32, colour: u32, look: Look) {
    s.ground(plot.0, plot.1, y, colour, look);
}
fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
/// A window by its middle, with a frame. `n` is the way it looks: along x or along z.
fn window(s: &mut Shape, middle: Vec3, n: Vec2, size: [f32; 2], code: u8) {
    let across = v(n.y.abs(), n.x.abs());
    for (grow, out, colour, code) in [(0.12, 0.05, TRIM, 0), (0.0, 0.08, 0xcfc79c, code)] {
        let half = across * (size[0] / 2.0 + grow) + n.abs() * out;
        let (y, m) = (size[1] / 2.0 + grow, v(middle.x, middle.z));
        s.add(Brick::over(m - half, m + half, [middle.y - y, middle.y + y], colour).code(code).airy());
    }
}

fn land(s: &mut Shape) {
    // The meadow in squares: fog and light are reckoned at their corners.
    let (low, size) = (LAND.0, (LAND.1 - LAND.0) / 10.0);
    for i in 0..100 {
        let p = low + size * v((i % 10) as f32, (i / 10) as f32);
        let c = [p, p + v(0.0, size.y), p + size, p + v(size.x, 0.0)].map(|p| at(p.x, 0.0, p.y));
        s.quad(c, MEADOW, Look::Grass);
    }
    for i in 0..4 {
        let c = [LAND.0, v(LAND.0.x, LAND.1.y), LAND.1, v(LAND.1.x, LAND.0.y)].map(|p| at(p.x, 0.0, p.y));
        let (a, b, down) = (c[i], c[(i + 1) % 4], Vec3::Y * 0.14);
        s.quad([a, a - down, b - down, b], MEADOW, Look::Grass);
    }
    floor(s, PASTURE, 0.02, LUSH, Look::Grass);
    floor(s, SHEEP_FIELD, 0.02, 0x7f9455, Look::Grass);
    floor(s, BULL_FIELD, 0.02, WORN, Look::Grass);
    floor(s, GOAT_FIELD, 0.02, WORN, Look::Grass);
    floor(s, PEN, 0.02, DIRT, Look::Earth);
    floor(s, STY, 0.03, mix(DIRT, 0x4a3a28, 0.45), Look::Earth);
    floor(s, HEN_RUN, 0.02, mix(DIRT, WORN, 0.4), Look::Earth);
    floor(s, WHEAT, 0.02, 0x9c7c3e, Look::Earth);
    floor(s, PLOUGH_FIELD, 0.02, mix(SOIL, WORN, 0.35), Look::Earth);
    for (plot, y) in [(DRIVE, 0.04), (YARD, 0.04), (BACK_YARD, 0.045), (LANE, 0.03), (TRACK, 0.035)] {
        floor(s, plot, y, if y > 0.036 { GRAVEL } else { DIRT }, Look::Earth);
    }
    // To the house, to the goats, to the field that is worked, to the bull, and where the cows go twice a day.
    for (plot, colour) in [
        ((v(-743.5, 423.0), v(-740.5, 435.0)), GRAVEL),
        ((v(-811.5, 366.5), v(-806.8, 395.2)), DIRT),
        ((v(-769.2, 479.5), v(-760.0, 485.5)), DIRT),
        ((v(-812.0, 459.0), v(-806.0, 469.9)), DIRT),
        ((v(-884.0, 416.0), v(-860.0, 424.0)), DIRT),
        ((v(-874.0, 452.0), v(-865.0, 457.0)), DIRT),
    ] {
        floor(s, plot, 0.032, colour, Look::Earth);
    }
}

fn pond(s: &mut Shape) {
    let ring = |r: f32, y: f32, i: usize| {
        let a = (i % 24) as f32 / 24.0 * std::f32::consts::TAU;
        at(POND.x + a.sin() * POND_RADII.x * r, y, POND.y + a.cos() * POND_RADII.y * r)
    };
    for i in 0..24 {
        s.tri([at(POND.x, POND_TOP, POND.y), ring(1.0, POND_TOP, i), ring(1.0, POND_TOP, i + 1)], WATER, Look::Plain);
        s.faces.last_mut().unwrap().code = DARK_GLASS;
        for (r, y, to, down, colour) in [(0.98, 0.09, 1.07, 0.17, 0x6b5a41), (1.07, 0.17, 1.22, -0.02, LUSH)] {
            let look = if r < 1.0 { Look::Earth } else { Look::Grass };
            s.quad([ring(r, y, i), ring(to, down, i), ring(to, down, i + 1), ring(r, y, i + 1)], colour, look);
        }
    }
    // Reeds at the far side, and a jetty for ducks.
    for i in 0..46u32 {
        let a = 2.0 + 0.055 * i as f32 + 0.03 * (i % 3) as f32;
        let r = 0.9 + 0.045 * ((i * 7) % 5) as f32;
        let foot = at(POND.x + a.sin() * POND_RADII.x * r, 0.05, POND.y + a.cos() * POND_RADII.y * r);
        let (side, up) = (Vec3::new(a.cos(), 0.0, a.sin()) * 0.16, 0.9 + 0.12 * ((i * 5) % 6) as f32);
        let tip = foot + Vec3::new(0.12, up, 0.08);
        s.tri([foot - side, foot + side, tip], 0x6f7a3a, Look::Leaf);
        s.tri([foot + side, foot - side, tip], 0x6f7a3a, Look::Leaf);
    }
    s.add(Brick::on(at(-752.5, 0.1, 372.0), [5.0, 0.12, 1.4], OLD_WOOD).look(Look::Boards));
    s.add(Brick::on(at(-752.0, 0.0, 390.0), [0.12, 1.3, 0.12], WOOD).airy());
    s.add(Brick::on(at(-752.0, 0.9, 390.0), [1.3, 0.6, 0.06], TRIM).look(Look::Boards).airy());
}

/// Posts and a roof that leans to one side.
fn lean_to(s: &mut Shape, plot: Plot, high: f32, colour: u32) {
    let (low, up) = plot;
    for p in [low, v(low.x, up.y), up, v(up.x, low.y)] {
        s.add(Brick::on(at(p.x, 0.0, p.y), [0.2, high, 0.2], WOOD).look(Look::Bark));
    }
    let (middle, size) = ((low + up) / 2.0, up - low);
    let roof = Brick::on(at(middle.x, high, middle.y), [size.x + 0.8, 0.14, size.y + 0.8], colour).look(Look::Sheet);
    s.add(roof.tilted(0.08));
}

fn barn(s: &mut Shape) {
    let (low, high) = BARN;
    floor(s, BARN, 0.05, STRAW, Look::Earth);
    // The cows' way through the middle.
    s.ground(v(low.x, 417.4), v(high.x, 422.6), 0.055, mix(GRAVEL, STRAW, 0.3), Look::Concrete);
    let up = [0.0, 5.0];
    let door = [BARN_DOOR[0] - low.y, BARN_DOOR[1] - low.y, 0.0, 4.0];
    let boards = (RED, Look::Boards);
    for x in [low.x, high.x] {
        s.wall(v(x, low.y), v(x, high.y), up, 0.3, boards, &[[3.0, 5.0, 1.6, 2.8], door, [22.5, 24.5, 1.6, 2.8]]);
    }
    for z in [low.y, high.y] {
        s.wall(v(low.x, z), v(high.x, z), up, 0.3, boards, &[]);
    }
    s.gable(low, high, 5.0, 4.6, 0.5, (TIN, Look::Sheet), boards);
    // White frames round the doors, a cross on the open wings, and the hatch of the loft.
    for (x, out) in [(high.x + 0.18, 1.0), (low.x - 0.18, -1.0)] {
        for z in BARN_DOOR {
            s.add(Brick::on(at(x, 0.0, z), [0.1, 4.0, 0.3], TRIM).airy());
            let wing = if z < 420.0 { z - 1.55 } else { z + 1.55 };
            let wing_at = at(x + 0.06 * out, 0.1, wing);
            s.add(Brick::on(wing_at, [0.1, 3.8, 2.7], mix(RED, 0x40201a, 0.3)).look(Look::Boards).airy());
            for y in [0.2, 1.9, 3.6] {
                s.add(Brick::on(wing_at + Vec3::Y * y, [0.16, 0.2, 2.7], TRIM).airy());
            }
        }
        s.add(Brick::on(at(x, 3.95, 420.0), [0.12, 0.3, 6.2], TRIM).airy());
        s.add(Brick::on(at(x, 5.6, 420.0), [0.08, 1.8, 2.0], mix(RED, 0x40201a, 0.4)).look(Look::Boards).airy());
        s.add(Brick::on(at(x, 7.4, 420.0), [0.1, 0.16, 2.3], TRIM).airy());
    }
    // Posts, racks with hay along both walls, and rails that make stalls of them.
    for x in [-855.0, -845.0] {
        for z in [414.6, 425.4] {
            s.add(Brick::on(at(x, 0.0, z), [0.26, 6.6, 0.26], WOOD).look(Look::Bark));
        }
    }
    for z in [407.0, 433.0] {
        s.add(Brick::on(at(-850.0, 0.0, z), [17.0, 0.8, 1.1], WOOD).look(Look::Boards));
        s.add(Brick::on(at(-850.0, 0.8, z), [16.6, 0.3, 0.9], STRAW).look(Look::Leaf).airy());
    }
    // Bales in the corner by the west door, and the loft's edge.
    for (x, y, z) in [(-858.6, 0.0, 426.0), (-858.6, 0.0, 427.6), (-858.6, 0.8, 426.8), (-841.6, 0.0, 408.2), (-841.6, 0.0, 409.8)] {
        s.add(Brick::on(at(x, y, z), [2.0, 0.8, 1.4], STRAW).look(Look::Leaf));
    }
    s.add(Brick::on(at(-850.0, 4.5, 420.0), [0.5, 0.2, 0.5], 0xfff0c8).code(LAMP).airy());
    s.add(Brick::on(at(-850.0, 4.7, 420.0), [0.06, 4.6, 0.06], 0x3a3a3a).airy());
    // The bin with the feed, and its buckets.
    s.add(Brick::on(FEED - Vec3::X * 0.25, [1.2, 1.0, 1.8], 0x5f7a52).look(Look::Boards));
    s.add(Brick::on(FEED + at(-0.25, 1.0, 0.0), [1.3, 0.1, 1.9], 0x4c6242).look(Look::Boards).airy());
    s.cone(FEED + at(0.65, 0.05, 1.3), [0.14, 0.18], 0.34, 7, (0x9aa3a6, Look::Plain), false, 1.0);
    // Fences beside the cows' way out.
    for z in [414.9, 425.1] {
        s.fence(v(-866.0, z), v(-860.2, z), WOOD);
    }
}

fn silo(s: &mut Shape) {
    let foot = at(SILO.x, 0.0, SILO.y);
    s.cone(foot, [3.2, 3.2], 12.0, 12, (0xb7babb, Look::Sheet), false, 1.0);
    s.cone(foot + Vec3::Y * 12.0, [3.35, 0.0], 1.9, 12, (0x8f9698, Look::Sheet), false, 1.0);
    for y in [3.0, 6.0, 9.0] {
        s.cone(foot + Vec3::Y * y, [3.26, 3.26], 0.22, 12, (0x8a9092, Look::Plain), false, 1.0);
    }
    for yaw in [0.0, std::f32::consts::FRAC_PI_4] {
        s.add(Brick::on(foot, [5.3, 12.0, 5.3], 0).turned(yaw).unseen());
    }
    // A ladder nobody may climb.
    for i in 0..18 {
        s.add(Brick::on(foot + at(3.35, 2.4 + 0.5 * i as f32, 0.0), [0.05, 0.05, 0.5], 0x4c4f52).airy());
    }
    for z in [-0.27, 0.27] {
        s.add(Brick::on(foot + at(3.35, 2.2, z), [0.06, 9.2, 0.06], 0x4c4f52).airy());
    }
}

fn shed(s: &mut Shape) {
    let (low, high) = SHED;
    floor(s, SHED, 0.05, 0xb8b4aa, Look::Concrete);
    let lime = (LIME, Look::Stucco);
    let door = [SHED_DOOR[0] - low.x, SHED_DOOR[1] - low.x, 0.0, 2.9];
    s.wall(low, v(high.x, low.y), [0.0, 3.6], 0.3, lime, &[door]);
    s.wall(v(low.x, high.y), high, [0.0, 3.6], 0.3, lime, &[]);
    for x in [low.x, high.x] {
        s.wall(v(x, low.y), v(x, high.y), [0.0, 3.6], 0.3, lime, &[]);
    }
    s.gable(low, high, 3.6, 2.2, 0.4, (CLAY, Look::Tiles), lime);
    for x in [-813.0, -799.0] {
        window(s, at(x, 1.9, low.y - 0.13), Vec2::NEG_Y, [1.4, 0.9], LIT);
    }
    for x in [-812.0, -806.0, -800.0] {
        window(s, at(x, 2.1, high.y + 0.13), Vec2::Y, [1.4, 0.8], LIT);
    }
    // Four places for cows at the back wall, the pipe over them, the tank, and churns by the door.
    s.add(Brick::on(at(-808.0, 0.0, 458.3), [13.0, 0.9, 0.8], 0x9aa0a0).look(Look::Concrete));
    s.add(Brick::on(at(-808.0, 2.0, 457.6), [13.0, 0.09, 0.09], 0xd4d9da).airy());
    for i in 0..5 {
        s.add(Brick::on(at(-814.5 + 3.25 * i as f32, 0.0, 456.8), [0.08, 1.3, 2.0], 0x6f7678).airy());
    }
    s.cone(at(-798.2, 0.05, 452.4), [1.1, 1.1], 2.0, 10, (0xc9cfd1, Look::Plain), true, 1.0);
    s.add(Brick::on(at(-798.2, 0.0, 452.4), [1.8, 2.0, 1.8], 0).unseen());
    for (x, z) in [(-800.6, 447.9), (-799.9, 448.1), (-800.3, 447.3)] {
        let foot = at(x, 0.05, z);
        s.cone(foot, [0.22, 0.22], 0.6, 8, (0xb9c0c2, Look::Plain), true, 1.0);
        s.cone(foot + Vec3::Y * 0.6, [0.22, 0.13], 0.16, 8, (0xa5adb0, Look::Plain), true, 1.0);
    }
    s.add(Brick::on(at(-806.0, 3.1, 454.0), [2.4, 0.12, 0.3], 0xf4f8ff).code(LAMP).airy());
}

fn house(s: &mut Shape) {
    let (low, high) = HOUSE;
    let stone = (0xc7b48e, Look::Masonry);
    // One cannot go in, so the inside is one block.
    s.add(Brick::over(low, high, [0.0, 5.6], stone.0).look(stone.1));
    s.gable(low, high, 5.6, 3.0, 0.5, (SLATE, Look::Tiles), stone);
    s.add(Brick::on(at(-737.0, 5.6, 441.5), [0.9, 4.0, 0.9], CLAY).look(Look::Masonry));
    for x in [-746.5, -737.5] {
        for y in [1.7, 4.2] {
            window(s, at(x, y, low.y), Vec2::NEG_Y, [1.3, 1.2], LIT);
            window(s, at(x, y, high.y), Vec2::Y, [1.3, 1.2], LIT);
        }
    }
    window(s, at(-742.0, 4.2, low.y), Vec2::NEG_Y, [1.1, 1.2], DARK_GLASS);
    for x in [low.x, high.x] {
        window(s, at(x, 4.2, 440.0), v(if x == low.x { -1.0 } else { 1.0 }, 0.0), [1.3, 1.2], DARK_GLASS);
    }
    // The green door, a step, a porch, and a bench for the evening.
    s.add(Brick::on(at(-742.0, 0.1, low.y), [1.4, 2.4, 0.16], TRIM).airy());
    s.add(Brick::on(at(-742.0, 0.1, low.y), [1.1, 2.2, 0.24], 0x3f5f45).look(Look::Boards).airy());
    s.add(Brick::on(at(-742.0, 0.0, low.y - 0.9), [3.0, 0.14, 1.8], 0xb8b4aa).look(Look::Concrete));
    for x in [-743.4, -740.6] {
        s.add(Brick::on(at(x, 0.14, low.y - 1.65), [0.14, 2.5, 0.14], TRIM));
    }
    s.add(Brick::on(at(-742.0, 2.6, low.y - 0.95), [3.4, 0.14, 2.1], SLATE).look(Look::Sheet).tilted(-0.1).airy());
    s.add(Brick::on(at(-746.3, 0.0, low.y - 0.6), [1.8, 0.45, 0.5], WOOD).look(Look::Boards));
    s.add(Brick::on(at(-742.0, 2.45, low.y - 0.9), [0.24, 0.16, 0.24], 0xfff0c8).code(LAMP).airy());
    // A kitchen garden with a low fence of stones.
    s.ground(v(-733.0, 434.0), v(-722.0, 446.0), 0.03, SOIL, Look::Earth);
    for i in 0..6 {
        for k in 0..8u32 {
            let foot = at(-731.6 + 1.8 * i as f32, 0.03, 435.4 + 1.3 * k as f32);
            let (r, colour) = if i % 2 == 0 { (0.3, 0x6f9a48) } else { (0.22, 0x8b3f52) };
            s.cone(foot, [r, 0.0], 0.34 + 0.04 * (k % 3) as f32, 5, (colour, Look::Leaf), false, 1.0);
        }
    }
}

fn tools(s: &mut Shape) {
    let (low, high) = TOOLS;
    floor(s, TOOLS, 0.05, DIRT, Look::Earth);
    let boards = (OLD_WOOD, Look::Boards);
    s.wall(low, v(high.x, low.y), [0.0, 3.8], 0.24, boards, &[]);
    for x in [low.x, high.x] {
        s.wall(v(x, low.y), v(x, high.y), [0.0, 3.8], 0.24, boards, &[]);
    }
    for x in [low.x + 0.15, high.x - 0.15] {
        s.add(Brick::on(at(x, 0.0, high.y), [0.3, 3.8, 0.3], WOOD).look(Look::Bark));
    }
    s.add(Brick::over(v(low.x, high.y - 0.12), v(high.x, high.y + 0.12), [3.5, 3.8], WOOD).look(Look::Bark));
    s.gable(low, high, 3.8, 1.8, 0.4, (TIN, Look::Sheet), boards);
    s.add(Brick::on(at(-779.5, 3.3, 387.0), [0.4, 0.16, 0.4], 0xfff0c8).code(LAMP).airy());
    // The work bench, drums, and planks against the wall.
    s.add(Brick::on(at(-784.9, 0.0, 386.0), [1.0, 0.95, 4.0], WOOD).look(Look::Boards));
    s.add(Brick::on(at(-784.9, 0.95, 385.4), [0.5, 0.3, 0.7], 0xa03a2c).airy());
    for (x, z, c) in [(-774.0, 384.4, 0x3f5d7a), (-774.0, 385.4, 0x8a4632)] {
        s.cone(at(x, 0.05, z), [0.32, 0.32], 0.95, 9, (c, Look::Plain), true, 1.0);
        s.add(Brick::on(at(x, 0.0, z), [0.55, 0.95, 0.55], 0).unseen());
    }
    for i in 0..3 {
        let plank = Brick::on(at(-774.0 - 0.3 * i as f32, 0.0, 383.45), [0.2, 2.6 - 0.2 * i as f32, 0.06], 0xb39a6e);
        s.add(plank.look(Look::Boards).tilted(0.08).airy());
    }
}

/// The pigs, the hens and the goats.
fn pens(s: &mut Shape) {
    s.paddock(STY.0, STY.1, &[], WOOD);
    lean_to(s, STY_ROOF, 1.9, TIN);
    s.wall(STY_ROOF.0, v(STY_ROOF.1.x, STY_ROOF.0.y), [0.0, 1.8], 0.2, (OLD_WOOD, Look::Boards), &[]);
    // Mud, and a trough along the yard.
    s.cone(at(-820.0, 0.032, 386.0), [2.6, 2.5], 0.01, 10, (0x4b3a29, Look::Plain), true, 0.7);
    for x in [-832.0, -826.0] {
        s.add(Brick::on(at(x, 0.05, 376.0), [4.4, 0.1, 3.6], STRAW).look(Look::Leaf).airy());
    }

    s.paddock(HEN_RUN.0, HEN_RUN.1, &[(3, -799.0, -796.0)], WOOD);
    let (low, high) = HEN_HOUSE;
    let red = (0x9c4a36, Look::Boards);
    for x in [low.x + 0.2, high.x - 0.2] {
        for z in [low.y + 0.2, high.y - 0.2] {
            s.add(Brick::on(at(x, 0.0, z), [0.16, 0.6, 0.16], WOOD).airy());
        }
    }
    s.add(Brick::over(low, high, [0.6, 2.2], red.0).look(red.1));
    s.gable(low, high, 2.2, 1.0, 0.3, (SLATE, Look::Sheet), red);
    s.add(Brick::on(at(-801.0, 0.62, high.y), [0.6, 0.7, 0.08], 0x2a211a).airy());
    s.add(Brick::on(at(-801.0, 0.27, high.y + 0.75), [0.5, 0.06, 1.7], WOOD).look(Look::Boards).tilted(0.38).airy());
    window(s, at(-803.4, 1.5, high.y), Vec2::Y, [0.7, 0.5], LIT);
    for n in &NESTS {
        s.cone(*n + Vec3::Y * 0.03, [0.36, 0.42], 0.09, 8, (STRAW, Look::Leaf), false, 1.0);
        s.cone(*n + Vec3::Y * 0.05, [0.4, 0.0], 0.03, 8, (mix(STRAW, 0x5a4526, 0.35), Look::Leaf), false, 1.0);
    }

    s.paddock(GOAT_FIELD.0, GOAT_FIELD.1, &[(3, -811.0, -807.0)], WOOD);
    lean_to(s, GOAT_ROOF, 2.4, CLAY);
    // Things to stand on: goats like that.
    for (x, z, h, w) in [(-836.0, 348.0, 0.5, 2.6), (-836.6, 347.6, 1.0, 1.5), (-820.0, 354.0, 0.45, 2.0)] {
        s.add(Brick::on(at(x, 0.0, z), [w, h, w * 0.8], 0x8c877c).look(Look::Concrete).turned(0.4));
    }
}

fn west_things(s: &mut Shape) {
    lean_to(s, SHEEP_ROOF, 2.6, CLAY);
    s.add(Brick::on(at(-982.0, 0.0, 597.4), [12.0, 0.9, 0.8], WOOD).look(Look::Boards));
    s.add(Brick::on(at(-982.0, 0.9, 597.4), [11.6, 0.25, 0.6], STRAW).look(Look::Leaf).airy());
    for (middle, size) in &TROUGHS {
        s.add(Brick::over(*middle - *size / 2.0, *middle + *size / 2.0, [0.0, 0.6], 0x9a978c).look(Look::Concrete));
        let water = *size / 2.0 - Vec2::splat(0.12);
        s.add(Brick::over(*middle - water, *middle + water, [0.6, 0.612], WATER).code(DARK_GLASS).airy());
    }
    // Bales in the cows' meadow, wrapped, as they are left.
    for (x, z, yaw) in [(-920.0, 352.0, 0.3), (-917.4, 353.4, 0.5), (-940.0, 459.0, 1.2), (-900.0, 606.0, 0.2), (-903.0, 607.0, 0.1)] {
        s.add(Brick::on(at(x, 0.0, z), [1.5, 1.3, 1.5], STRAW).look(Look::Leaf).turned(yaw));
    }
    // The board at the cows' gate, and the shepherd's hut with his stool.
    note(s, v(-865.6, 460.0), Vec2::X);
    s.add(Brick::on(at(-855.6, 0.45, 526.0), [4.4, 2.1, 2.2], 0x4f7078).look(Look::Boards));
    s.gable(v(-857.8, 524.9), v(-853.4, 527.1), 2.55, 0.5, 0.2, (TIN, Look::Sheet), (0x4f7078, Look::Boards));
    window(s, at(-857.0, 1.6, 524.9), Vec2::NEG_Y, [0.7, 0.6], LIT);
    s.add(Brick::on(at(-855.0, 0.45, 524.88), [0.8, 1.8, 0.08], TRIM).look(Look::Boards).airy());
    s.add(Brick::on(at(-855.0, 0.0, 524.4), [0.9, 0.25, 0.7], WOOD).look(Look::Boards).airy());
    for x in [-857.2, -854.0] {
        for z in [524.9, 527.1] {
            let at = at(x, 0.35, z);
            s.add(Brick { at, ..Brick::on(at, [0.7, 0.7, 0.1], 0x33312e).airy() });
        }
    }
}

/// A board on a post that looks towards `n`.
fn note(s: &mut Shape, p: Vec2, n: Vec2) {
    let across = v(n.y.abs(), n.x.abs());
    s.add(Brick::on(at(p.x, 0.0, p.y), [0.12, 1.5, 0.12], WOOD).look(Look::Bark).airy());
    let half = across * 0.65 + v(0.05, 0.05) * n.abs();
    s.add(Brick::over(p + n * 0.08 - half, p + n * 0.08 + half, [0.9, 1.6], TRIM).look(Look::Boards).airy());
    for y in [1.05, 1.2, 1.35] {
        let half = across * 0.5 + n.abs() * 0.06;
        s.add(Brick::over(p + n * 0.09 - half, p + n * 0.09 + half, [y, y + 0.05], 0x3a332c).airy());
    }
}

fn wheat(s: &mut Shape) {
    let (low, high) = WHEAT;
    let rows = ((high.y - low.y) / 1.7) as u32;
    let step = (high.x - low.x) / 14.0;
    for r in 0..rows {
        let z = low.y + 1.0 + 1.7 * r as f32;
        for i in 0..14u32 {
            let h = |i: u32| 0.72 + 0.05 * ((r * 5 + i * 3) % 7) as f32;
            let sway = |i: u32| 0.25 * ((i + r) % 3) as f32 - 0.25;
            let a = at(low.x + step * i as f32, 0.02, z + sway(i));
            let b = at(low.x + step * (i + 1) as f32, 0.02, z + sway(i + 1));
            s.sheet(a, b, [h(i), h(i + 1)], mix(0xcfae52, 0xb8923c, ((r + i) % 4) as f32 / 3.0), Look::Leaf);
        }
    }
    // The scarecrow has a better coat than most.
    let foot = at(-806.0, 0.0, 560.0);
    s.add(Brick::on(foot, [0.1, 2.0, 0.1], WOOD).airy());
    s.add(Brick::on(foot + Vec3::Y * 1.35, [1.7, 0.1, 0.1], WOOD).airy());
    s.add(Brick::on(foot + Vec3::Y * 0.85, [0.55, 0.75, 0.3], 0x41506b).airy());
    s.add(Brick::on(foot + Vec3::Y * 1.62, [0.28, 0.32, 0.28], 0xcbb27a).airy());
    s.cone(foot + Vec3::Y * 1.92, [0.36, 0.1], 0.26, 7, (0x5a4632, Look::Plain), true, 1.0);
}

fn yard(s: &mut Shape) {
    for (i, l) in LAMPS.iter().enumerate().filter(|(i, _)| on_post(*i)) {
        // Those along the road belong to the road, and are seen from as far.
        if i > 2 {
            lamp(s, l.truncate());
        }
    }
    // Bales, a pump, a wall-high stack of wood, a cart without a horse.
    for (x, y, z) in [(-836.5, 0.0, 430.2), (-836.5, 0.0, 432.0), (-834.6, 0.0, 431.0), (-835.7, 0.9, 431.1)] {
        s.add(Brick::on(at(x, y, z), [1.7, 0.9, 1.5], STRAW).look(Look::Leaf));
    }
    s.add(Brick::on(at(-820.0, 0.0, 412.0), [0.4, 1.2, 0.4], 0x3f5a48));
    s.add(Brick::on(at(-820.0, 1.0, 411.5), [0.1, 0.1, 0.8], 0x33312e).airy());
    s.add(Brick::on(at(-820.0, 0.0, 413.0), [1.2, 0.45, 1.0], 0x9a978c).look(Look::Concrete));
    s.add(Brick::on(at(-820.0, 0.45, 413.0), [1.0, 0.01, 0.8], WATER).code(DARK_GLASS).airy());
    // The wood lies east of the way to the track, which is the tractor's.
    s.add(Brick::on(at(-770.2, 0.0, 440.0), [1.0, 1.5, 7.0], 0x8a6a45).look(Look::Bark));
    s.add(Brick::on(at(-829.0, 0.65, 400.0), [2.0, 0.5, 3.4], WOOD).look(Look::Boards));
    s.add(Brick::on(at(-829.0, 0.5, 402.6), [0.1, 0.1, 2.2], WOOD).airy());
    for x in [-830.1, -827.9] {
        for (size, yaw) in [([0.1, 1.1, 0.5], 0.0), ([0.1, 0.5, 1.1], 0.0)] {
            let at = at(x, 0.55, 400.2);
            s.add(Brick { at, ..Brick::on(at, size, 0x4a3a2c).turned(yaw).airy() });
        }
    }
    // The bull's board, for people outside.
    note(s, v(-806.2, 469.8), Vec2::NEG_Y);
    // A fence along the yard's east side keeps cars off the pond.
    for (a, b) in [(v(-772.0, 397.0), v(-772.0, 414.0)), (v(-772.0, 426.5), v(-772.0, 436.0))] {
        s.fence(a, b, WOOD);
    }
}

fn lamp(s: &mut Shape, bulb: Vec3) {
    let foot = at(bulb.x, 0.0, bulb.z);
    s.add(Brick::on(foot, [0.16, bulb.y, 0.16], 0x4c4a45).look(Look::Bark));
    s.add(Brick::on(foot + Vec3::Y * (bulb.y - 0.2), [0.36, 0.22, 0.36], 0xfff0c8).code(LAMP).airy());
    s.add(Brick::on(foot + Vec3::Y * (bulb.y + 0.02), [0.6, 0.06, 0.6], 0x33312e).airy());
}

fn road(s: &mut Shape) {
    let (low, high) = ROAD;
    floor(s, (low - v(0.0, 1.2), high + v(0.0, 1.2)), -0.02, DIRT, Look::Earth);
    for i in 0..6 {
        let x = |k: i32| low.x + (high.x - low.x) * k as f32 / 6.0;
        s.ground(v(x(i), low.y), v(x(i + 1), high.y), 0.02, 0x55565a, Look::Asphalt);
    }
    // Over the pavement down to the street.
    s.ground(v(-607.3, low.y), v(-603.4, high.y), 0.175, 0x6a6a6c, Look::Asphalt);
    let (z0, z1) = (low.y, high.y);
    s.quad([at(-603.4, 0.175, z0), at(-603.4, 0.175, z1), at(-602.6, 0.02, z1), at(-602.6, 0.02, z0)], 0x6a6a6c, Look::Asphalt);
    s.quad([at(-608.4, 0.021, z0), at(-608.4, 0.021, z1), at(-607.2, 0.175, z1), at(-607.2, 0.175, z0)], 0x6a6a6c, Look::Asphalt);
    // The sign at the street, readable from both sides, and the arch at the gate.
    for x in [-612.6, -609.0] {
        s.add(Brick::on(at(x, 0.0, 413.0), [0.16, 3.7, 0.16], WOOD).look(Look::Bark));
    }
    s.add(Brick::on(at(-610.8, 2.3, 413.0), [3.9, 1.3, 0.14], 0x3f5f45).look(Look::Boards).airy());
    for z in [415.6, 424.8] {
        s.add(Brick::on(at(-700.0, 0.0, z), [0.4, 5.4, 0.4], WOOD).look(Look::Bark));
        // Gates that have not been closed for years.
        let out = if z < 420.0 { -1.0 } else { 1.0 };
        s.fence(v(-700.0, z + 0.3 * out), v(-700.0, z + 7.0 * out), TRIM);
    }
    s.add(Brick::on(at(-700.0, 4.5, 420.2), [0.24, 0.9, 9.4], 0x3f5f45).look(Look::Boards).airy());
    note(s, v(-711.0, 415.8), Vec2::Y);
    LAMPS[..3].iter().for_each(|l| lamp(s, l.truncate()));
    // Posts along the road, white with a red band.
    for i in 0..7 {
        for z in [z0 - 0.9, z1 + 0.9] {
            let foot = at(-616.0 - 12.5 * i as f32, 0.0, z);
            s.add(Brick::on(foot, [0.12, 0.8, 0.12], TRIM).airy());
            s.add(Brick::on(foot + Vec3::Y * 0.55, [0.13, 0.12, 0.13], 0xb0392c).airy());
        }
    }
    // A stall that sells what is left.
    s.add(Brick::on(at(-706.0, 0.0, 412.6), [3.0, 0.9, 1.0], WOOD).look(Look::Boards));
    s.add(Brick::on(at(-706.0, 2.2, 412.4), [3.6, 0.1, 2.0], 0xb0392c).look(Look::Sheet).tilted(0.15).airy());
    for x in [-707.6, -704.4] {
        s.add(Brick::on(at(x, 0.0, 411.8), [0.1, 2.3, 0.1], WOOD).airy());
    }
    for i in 0..5 {
        s.cone(at(-707.1 + 0.55 * i as f32, 0.9, 412.7), [0.2, 0.12], 0.26, 7, (0xd0772e, Look::Plain), true, 1.0);
    }
}

/// Trees: foot, height, and how wide.
pub const TREES: [(Vec2, f32, f32); 26] = [
    (v(-722.0, 452.0), 8.0, 3.2),
    (v(-752.0, 451.0), 7.0, 2.8),
    (v(-757.0, 436.0), 6.0, 2.4),
    (v(-719.0, 430.0), 6.5, 2.6),
    (v(-764.0, 352.0), 9.0, 3.6),
    (v(-711.0, 354.0), 8.0, 3.2),
    (v(-707.0, 392.0), 7.0, 2.8),
    (v(-725.0, 345.0), 7.5, 3.0),
    (v(-846.0, 385.0), 9.0, 3.5),
    (v(-850.0, 397.0), 7.0, 2.7),
    (v(-862.0, 475.0), 8.0, 3.1),
    (v(-892.0, 477.0), 8.5, 3.2),
    (v(-916.0, 476.0), 7.0, 2.8),
    (v(-944.0, 478.0), 9.0, 3.6),
    (v(-972.0, 477.0), 8.0, 3.0),
    (v(-930.0, 400.0), 9.5, 4.0),
    (v(-958.0, 372.0), 8.0, 3.3),
    (v(-926.0, 548.0), 9.0, 3.8),
    (v(-846.0, 486.0), 7.0, 2.6),
    (v(-846.0, 560.0), 8.0, 3.0),
    (v(-854.0, 590.0), 7.5, 2.9),
    (v(-812.0, 497.0), 8.0, 3.3),
    (v(-640.0, 432.0), 7.0, 2.7),
    (v(-672.0, 409.0), 7.5, 2.9),
    (v(-684.0, 433.0), 6.5, 2.5),
    (v(-629.0, 407.0), 6.5, 2.5),
];

fn trees(s: &mut Shape) {
    for (i, (p, h, r)) in TREES.iter().enumerate() {
        let foot = at(p.x, 0.0, p.y);
        s.add(Brick::on(foot, [0.42, h * 0.5, 0.42], 0x6b5842).look(Look::Bark));
        let green = mix(LEAVES, 0x758a3e, (i % 5) as f32 / 6.0);
        // Two lumps, one on the other, each wide in the middle.
        for (y, wide, tall) in [(0.3, 1.0, 0.42), (0.56, 0.72, 0.4)] {
            let (foot, half) = (foot + at(0.3 * (i % 3) as f32 - 0.3, h * y, 0.2), h * tall / 2.0);
            let sides = 7;
            s.cone(foot, [r * wide * 0.5, r * wide], half, sides, (mix(green, 0x2c3d22, 0.25), Look::Leaf), false, 1.0);
            s.cone(foot + Vec3::Y * half, [r * wide, r * wide * 0.4], half, sides, (green, Look::Leaf), true, 1.0);
        }
    }
}
