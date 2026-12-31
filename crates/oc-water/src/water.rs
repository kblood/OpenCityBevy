//! The water: where it is, how deep, how it moves, what stands in it, and where a person gets out.
//!
//! The bay lies east of the quay: a harbour behind the mole, a long beach north of it, the open sea beyond. The lake is in the
//! park. The quay walls, the mole and most ladders are in the city export already; what is new stands in [`SLABS`].

use glam::{Vec2, Vec3, Vec4};
use oc_city::{collide::stay_on_land, outland};
use std::{f32::consts::TAU, sync::LazyLock};

/// Still water in the bay and in the lake. Streets are at 0.
pub const SEA: f32 = -2.0;
pub const POND: f32 = -0.25;

/// The quay's face, the outer face of the two headlands, and where the headlands begin. North is -z.
pub const QUAY: f32 = 612.0;
pub const EDGE: f32 = 659.0;
pub const SOUTH: f32 = 612.0;
pub const NORTH: f32 = -659.0;
/// The mole's middle, half width and end.
pub const MOLE: f32 = -150.0;
const MOLE_HALF: f32 = 3.0;
const MOLE_END: f32 = 645.0;
const MOLE_TOP: f32 = 0.62;
/// How far east the pier from there reaches, with the stage of the ferry across the bay.
pub const FERRY_PIER: f32 = outland::STAGES[3].at.x + outland::STAGE_HALF.y;
/// Boats and swimmers turn round here.
pub const FAR: Vec2 = Vec2::new(3000.0, 1000.0);

const HARBOUR_BED: f32 = SEA - 4.5;
const BEACH_SLOPE: f32 = 0.05;
/// Past knee-deep water the sand drops away faster.
pub(crate) const DROP_DEPTH: f32 = 0.6;
pub(crate) const DROP_SLOPE: f32 = 0.2;
pub(crate) const DROP_X: f32 = QUAY + (DROP_DEPTH - SEA) / BEACH_SLOPE;

pub const LAKE: Vec2 = Vec2::new(-190.0, 600.0);
pub const LAKE_RADII: Vec2 = Vec2::new(126.0, 31.0);
/// Far out the shelf has a deep hollow: deeper than one gets on one breath.
pub const HOLLOW: Vec2 = Vec2::new(1130.0, 430.0);
pub(crate) const HOLLOW_RIM: f32 = 72.0;
const HOLLOW_DEPTH: f32 = 15.0;
/// And another, deeper than one gets without a suit.
pub const TRENCH: Vec2 = Vec2::new(1130.0, 66.0);
const TRENCH_DEPTH: f32 = 19.0;
/// And a cleft with steep walls: its floor runs from north to south, this far each way.
pub const CLEFT: Vec2 = Vec2::new(1130.0, -330.0);
pub(crate) const CLEFT_LONG: f32 = 60.0;
/// Nothing of it reaches farther than this from the line along its middle.
pub(crate) const CLEFT_RIM: f32 = 33.0;
const CLEFT_DEPTH: f32 = 24.0;
const LAKE_DEPTH: f32 = 3.5;
/// The lake's outline has this many corners, in the drawing and in the hole for it.
pub const LAKE_CORNERS: usize = 64;

pub fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

pub fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 in the middle of the lake, 1 at its rim.
pub fn lake_ring(p: Vec2) -> f32 {
    ((p - LAKE) / LAKE_RADII).length()
}

/// The bay, the open sea, and the wetland north of the city, whose channels are full of the sea.
fn in_bay(p: Vec2) -> bool {
    p.x > QUAY && (p.x > EDGE || (NORTH..SOUTH).contains(&p.y)) || outland::marsh(p)
}

/// Where the ground is lower than the street: the water, its beach and its banks.
pub fn is_basin(p: Vec2) -> bool {
    in_bay(p) || lake_ring(p) < 1.0
}

/// The height of still water, where there can be any.
pub fn still(p: Vec2) -> Option<f32> {
    if in_bay(p) {
        Some(SEA)
    } else if lake_ring(p) < 1.0 {
        Some(POND)
    } else {
        None
    }
}

/// The ground under the water, the beach and the lake's bank, the wetland and the islands; 0 on dry land.
pub fn bottom(p: Vec2) -> f32 {
    if outland::marsh(p) { outland::lay(p) } else { outland::bed(p, bay_bed(p)) }
}

/// How far a place is from the line along the middle of the [`CLEFT`]; its walls stand in and out a little.
pub(crate) fn from_cleft(p: Vec2) -> f32 {
    let along = (p.y - CLEFT.y).clamp(-CLEFT_LONG, CLEFT_LONG);
    p.distance(CLEFT + Vec2::Y * along) + 1.8 * (0.19 * p.y).sin() + 1.1 * (0.47 * p.y + 0.3 * p.x).sin()
}

/// The same without the wetland and the islands, which are drawn by themselves.
pub(crate) fn bay_bed(p: Vec2) -> f32 {
    if p.x > QUAY && in_bay(p) {
        let sand = (-BEACH_SLOPE * (p.x - QUAY)).min(SEA - DROP_DEPTH - DROP_SLOPE * (p.x - DROP_X));
        let dug = |at: Vec2, depth: f32| depth * (1.0 - smooth(12.0, HOLLOW_RIM, p.distance(at)));
        let cleft = || CLEFT_DEPTH * (1.0 - smooth(14.0, 30.0, from_cleft(p)));
        let hollow = if p.x > 1000.0 { dug(HOLLOW, HOLLOW_DEPTH) + dug(TRENCH, TRENCH_DEPTH) + cleft() } else { 0.0 };
        let shelf = HARBOUR_BED - 0.0185 * (p.x - EDGE).max(0.0) - hollow;
        if p.x <= EDGE {
            if p.y < MOLE { sand.max(HARBOUR_BED) } else { HARBOUR_BED }
        } else {
            // The beach runs out under the open sea, but only north of the mole.
            shelf + (sand.max(shelf) - shelf) * (1.0 - smooth(MOLE, MOLE + 30.0, p.y))
        }
    } else {
        let ring = lake_ring(p);
        if ring < 1.0 { (POND - LAKE_DEPTH) * smooth(0.0, 0.8, 1.0 - ring) } else { 0.0 }
    }
}

/// What one can stand on at a place, no higher than `reach`: slabs and jetties, the street, the beach, and the ground under water.
pub fn dry(p: Vec2, reach: f32) -> Option<f32> {
    let slabs = slabs(p).filter(|s| s.over(p, 0.0)).map(|s| s.top(p.x));
    slabs.chain([bottom(p)]).filter(|y| *y <= reach).max_by(f32::total_cmp)
}

/// Keeps a round body inside the map: the land as the city ends it, the headlands, and a good way out to sea.
pub fn bounds(p: Vec2, radius: f32) -> Vec2 {
    if p.x > EDGE {
        return Vec2::new(p.x.min(FAR.x), p.y.clamp(-FAR.y, FAR.y));
    }
    // One can step off a headland, but not farther along it than the sea goes.
    let kept = stay_on_land(p, radius);
    Vec2::new(if p.x > QUAY && p.y.abs() < FAR.y { p.x } else { kept.x }, kept.y)
}

/// How much of the open sea's waves reach a place: little in the harbour and on the lake, less where it is shallow.
pub fn exposure(p: Vec2) -> f32 {
    still(p).map_or(0.0, |level| exposed(p, level, bottom(p)))
}

/// The same where the still water and the ground are known already.
fn exposed(p: Vec2, level: f32, bed: f32) -> f32 {
    let deep = smooth(0.0, 2.2, level - bed);
    if level == POND {
        return 0.13 * deep;
    }
    if outland::marsh(p) {
        return outland::laps(p);
    }
    // The harbour is calm at the quays and opens towards its mouth.
    let along = smooth(MOLE - 6.0, MOLE + 14.0, p.y) * (1.0 - smooth(SOUTH, SOUTH + 40.0, p.y));
    let inside = along * (1.0 - smooth(MOLE_END - 25.0, EDGE + 40.0, p.x));
    (1.0 - 0.76 * inside) * deep
}

// ---- waves --------------------------------------------------------------------------------------------------------------

pub const WAVES: usize = 5;
/// Length in metres, direction (radians, as a yaw), share of the height. The directions never change, only the shares: a turning
/// wind must not make the sea jump.
const KINDS: [(f32, f32, f32); WAVES] = [(27.0, -1.25, 0.42), (17.0, -2.15, 0.27), (10.5, -0.55, 0.16), (6.2, 2.3, 0.09), (3.7, 0.6, 0.06)];

/// The waves at one moment. The same numbers go to the shader. As a resource it is written once a frame, in `Phase::Think`.
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
#[derive(Clone, Copy, Debug, Default)]
pub struct Sea {
    /// Wave vector (radians a metre, x and z), phase, height.
    pub waves: [Vec4; WAVES],
    pub wind: Vec2,
    /// How white the crests are, 0 to 1.
    pub foam: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surface {
    pub height: f32,
    /// How the height grows along x and z.
    pub slope: Vec2,
    /// How fast the surface rises.
    pub rise: f32,
}

impl Sea {
    /// `swell` scales the height for the season (1 is the usual sea). The top is a hard cap, so no season throws boats about.
    pub fn new(seconds: f64, wind: Vec2, rain: f32, swell: f32) -> Sea {
        let force = wind.length();
        let way = wind.normalize_or_zero();
        // Never quite flat; half a metre from trough to crest in a fresh breeze, two in a gale.
        let height = ((0.05 + 0.028 * force + 0.05 * rain) * swell).min(0.75);
        let waves = KINDS.map(|(length, yaw, share)| {
            let dir = Vec2::new(yaw.sin(), yaw.cos());
            let number = TAU / length;
            let speed = (9.81 * number).sqrt() as f64;
            let own = share * (0.45 + 0.55 * dir.dot(way).max(0.0) + 0.55 * (1.0 - force.min(1.0)));
            let phase = (seconds * speed).rem_euclid(std::f64::consts::TAU) as f32;
            (dir * number).extend(phase).extend(height * own)
        });
        Sea { waves, wind, foam: smooth(6.0, 18.0, force) }
    }

    /// The one water surface: its height, slope and rise; `None` where there is no water basin.
    pub fn surface(&self, p: Vec2) -> Option<Surface> {
        still(p).and_then(|_| self.surface_over(p, bottom(p)))
    }

    /// The same for who knows the ground there, which is [`bottom`], already.
    pub fn surface_over(&self, p: Vec2, bed: f32) -> Option<Surface> {
        let level = still(p)?;
        let open = exposed(p, level, bed);
        let mut s = Surface { height: level, ..Default::default() };
        for w in &self.waves {
            let number = Vec2::new(w.x, w.y);
            let (sin, cos) = (number.dot(p) - w.z).sin_cos();
            let height = w.w * open;
            s.height += height * sin;
            s.slope += number * (height * cos);
            s.rise -= (9.81 * number.length()).sqrt() * height * cos;
        }
        Some(s)
    }

    /// How much water stands over the ground at a place; 0 or less where it is dry.
    pub fn depth(&self, p: Vec2) -> f32 {
        self.surface(p).map_or(0.0, |s| s.height - bottom(p))
    }

    /// Whether a point is under water.
    pub fn covers(&self, at: Vec3) -> bool {
        let p = flat(at);
        self.surface(p).is_some_and(|s| at.y < s.height && at.y > bottom(p) - 0.5)
    }
}

// ---- what stands in the water -------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuff {
    Wood,
    Stone,
    Steel,
}

/// A box along the axes: a pontoon, a gangway, a pile, a step.
#[derive(Clone, Copy, Debug)]
pub struct Slab {
    pub low: Vec3,
    pub high: Vec3,
    /// How much lower the top is at the end towards +x.
    pub drop: f32,
    pub stuff: Stuff,
}
impl Slab {
    pub fn top(&self, x: f32) -> f32 {
        let along = ((x - self.low.x) / (self.high.x - self.low.x)).clamp(0.0, 1.0);
        self.high.y - self.drop * along
    }
    pub fn over(&self, p: Vec2, margin: f32) -> bool {
        p.x > self.low.x - margin && p.x < self.high.x + margin && p.y > self.low.z - margin && p.y < self.high.z + margin
    }
}

const fn slab(low: [f32; 3], high: [f32; 3], drop: f32, stuff: Stuff) -> Slab {
    Slab { low: Vec3::from_array(low), high: Vec3::from_array(high), drop, stuff }
}

/// The two pontoons in the harbour: where along the quay they lie. The deck floats a little over half a metre up.
pub const PONTOONS: [f32; 3] = [55.0, 415.0, 235.0];
pub const PONTOON_HALF: f32 = 1.4;
const DECK: f32 = SEA + 0.55;
pub const PONTOON: [f32; 2] = [620.0, 652.0];
/// The lake's jetty reaches out from the north bank, on the side of the city.
pub const JETTY: [f32; 2] = [567.0, 583.0];
pub const JETTY_HALF: f32 = 1.2;
const JETTY_TOP: f32 = 0.14;

const fn gangway(z: f32) -> Slab {
    slab([611.6, DECK - 0.15, z - 0.85], [PONTOON[0] + 0.3, 0.0, z + 0.85], -DECK, Stuff::Steel)
}
const fn pontoon(z: f32) -> Slab {
    slab([PONTOON[0], SEA - 0.5, z - PONTOON_HALF], [PONTOON[1], DECK, z + PONTOON_HALF], 0.0, Stuff::Wood)
}
const fn pile(x: f32, z: f32, foot: f32, top: f32) -> Slab {
    slab([x - 0.14, foot, z - 0.14], [x + 0.14, top, z + 0.14], 0.0, Stuff::Steel)
}

const A: f32 = PONTOONS[0];
const B: f32 = PONTOONS[1];
const C: f32 = PONTOONS[2];
const PILE: f32 = PONTOON_HALF + 0.16;
/// The board with the diving gear on the first pontoon: its foot, from end to end, on the side one stands on.
pub const RACK: [Vec3; 2] = [Vec3::new(636.5, DECK, A + 1.2), Vec3::new(641.5, DECK, A + 1.2)];
pub const RACK_HIGH: f32 = 1.75;
/// Everything this crate adds to the shore. All of it is solid, and its tops can be walked on.
pub const SLABS: [Slab; 26] = [
    gangway(A),
    pontoon(A),
    gangway(B),
    pontoon(B),
    gangway(C),
    pontoon(C),
    slab([LAKE.x - JETTY_HALF, JETTY_TOP - 0.2, JETTY[0]], [LAKE.x + JETTY_HALF, JETTY_TOP, JETTY[1]], 0.0, Stuff::Wood),
    // The export's mole has a thin coping over its solid, and is a high step up from the street.
    slab([QUAY, 0.4, MOLE - MOLE_HALF], [MOLE_END, MOLE_TOP, MOLE + MOLE_HALF], 0.0, Stuff::Stone),
    slab([QUAY - 0.9, -0.1, MOLE - 1.5], [QUAY, 0.31, MOLE + 1.5], 0.0, Stuff::Stone),
    slab([RACK[0].x, DECK, RACK[0].z], [RACK[1].x, DECK + RACK_HIGH, RACK[0].z + 0.08], 0.0, Stuff::Wood),
    pile(621.0, A - PILE, HARBOUR_BED, 0.1),
    pile(636.0, A - PILE, HARBOUR_BED, 0.1),
    pile(651.0, A - PILE, HARBOUR_BED, 0.1),
    pile(621.0, A + PILE, HARBOUR_BED, 0.1),
    pile(651.0, A + PILE, HARBOUR_BED, 0.1),
    pile(621.0, B - PILE, HARBOUR_BED, 0.1),
    pile(636.0, B - PILE, HARBOUR_BED, 0.1),
    pile(651.0, B - PILE, HARBOUR_BED, 0.1),
    pile(621.0, B + PILE, HARBOUR_BED, 0.1),
    pile(651.0, B + PILE, HARBOUR_BED, 0.1),
    // The seaplane's side stays free.
    pile(621.0, C - PILE, HARBOUR_BED, 0.1),
    pile(636.0, C - PILE, HARBOUR_BED, 0.1),
    pile(651.0, C - PILE, HARBOUR_BED, 0.1),
    pile(LAKE.x - 1.35, 582.6, POND - LAKE_DEPTH, 0.75),
    pile(LAKE.x + 1.35, 582.6, POND - LAKE_DEPTH, 0.75),
    pile(LAKE.x + 1.35, 572.0, POND - LAKE_DEPTH, 0.75),
];

/// The piers of the wetland and the islands, which this crate does not draw.
static PIERS: LazyLock<Vec<Slab>> =
    LazyLock::new(|| outland::PIERS.iter().map(|b| Slab { low: b.low, high: b.high, drop: b.drop, stuff: Stuff::Wood }).collect());

/// The ferry's landing stages, which this crate does not draw either.
static STAGES: LazyLock<Vec<Slab>> = LazyLock::new(|| {
    let top = outland::STAGE_TOP;
    let slab = |s: &outland::Stage| {
        let (low, high) = (s.at - s.half(), s.at + s.half());
        Slab { low: Vec3::new(low.x, top - 0.6, low.y), high: Vec3::new(high.x, top, high.y), drop: 0.0, stuff: Stuff::Wood }
    };
    outland::STAGES.iter().map(slab).collect()
});

/// Nobody who asks for slabs reaches farther than this, ships included.
const AWAY: f32 = 60.0;

/// All slabs somebody at a place could touch.
pub fn slabs(p: Vec2) -> impl Iterator<Item = &'static Slab> {
    static OURS: [Slab; SLABS.len()] = SLABS;
    // Most people walk in the city, far from all of it.
    let ours: &'static [Slab] = if p.x > QUAY - AWAY || (p - LAKE).abs().cmplt(LAKE_RADII + AWAY).all() { &OURS } else { &[] };
    let ferry: &'static [Slab] = if ours.is_empty() { &[] } else { &STAGES };
    let more: &'static [Slab] = if outland::piers(p).is_empty() { &[] } else { &PIERS };
    ours.iter().chain(ferry).chain(more)
}

/// The land that stands in the water: the quay, the two headlands and the mole. Seen from above: least and greatest corner, top.
const SHORES: [(Vec2, Vec2, f32); 8] = [
    (Vec2::new(400.0, MOLE), Vec2::new(QUAY, SOUTH), 0.0),
    (Vec2::new(400.0, SOUTH), Vec2::new(EDGE, 1400.0), 0.0),
    // The northern headland, round the wetland and its mouth.
    (Vec2::new(400.0, outland::MARSH.1.y), Vec2::new(EDGE, NORTH), 0.0),
    (Vec2::new(400.0, -1400.0), Vec2::new(EDGE, outland::MARSH.0.y), 0.0),
    (Vec2::new(EDGE - 3.0, outland::MARSH.0.y), Vec2::new(EDGE, outland::MOUTH.0), 0.0),
    (Vec2::new(EDGE - 3.0, outland::MOUTH.1), Vec2::new(EDGE, outland::MARSH.1.y), 0.0),
    (Vec2::new(QUAY, MOLE - MOLE_HALF), Vec2::new(MOLE_END, MOLE + MOLE_HALF), MOLE_TOP),
    // The last metre of the beach, so that nobody swims under the street.
    (Vec2::new(400.0, NORTH), Vec2::new(QUAY - 0.5, MOLE), 0.0),
];

/// A solid seen from above, for boats: least and greatest corner.
pub type Plot = (Vec2, Vec2);

/// The solids near a place that something between `low` and `high` runs into.
pub fn walls(p: Vec2, reach: f32, low: f32, high: f32) -> impl Iterator<Item = Plot> {
    let near = move |a: Vec2, b: Vec2| p.x > a.x - reach && p.x < b.x + reach && p.y > a.y - reach && p.y < b.y + reach;
    let land = SHORES.iter().filter(move |s| s.2 > low && near(s.0, s.1)).map(|s| (s.0, s.1));
    let slabs = slabs(p).filter_map(move |s| {
        let (a, b) = (flat(s.low), flat(s.high));
        (near(a, b) && s.top(p.x) > low && s.low.y < high).then_some((a, b))
    });
    land.chain(slabs)
}

/// Pushes a round thing out of the walls. Returns the new place and the way it was pushed.
pub fn push_out(mut p: Vec2, radius: f32, low: f32, high: f32) -> (Vec2, Option<Vec2>) {
    let mut hit = None;
    for _ in 0..3 {
        let mut worst: Option<(f32, Vec2)> = None;
        for (a, b) in walls(p, radius, low, high) {
            let q = p.clamp(a, b);
            let gap = p - q;
            let far = gap.length();
            let (depth, normal) = if far > 1e-5 {
                (radius - far, gap / far)
            } else {
                // Inside: leave by the nearest side.
                let sides = [(p.x - a.x, Vec2::NEG_X), (b.x - p.x, Vec2::X), (p.y - a.y, Vec2::NEG_Y), (b.y - p.y, Vec2::Y)];
                let (d, n) = sides.into_iter().min_by(|m, n| m.0.total_cmp(&n.0)).unwrap();
                (radius + d, n)
            };
            if depth > 1e-4 && worst.is_none_or(|w| depth > w.0) {
                worst = Some((depth, normal));
            }
        }
        let Some((depth, normal)) = worst else { break };
        p += normal * (depth + 1e-4);
        hit = Some(normal);
    }
    (p, hit)
}

// ---- ways out -----------------------------------------------------------------------------------------------------------

/// A ladder's foot on the wall, the way it faces (out over the water) and the height of its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ladder {
    pub at: Vec2,
    pub out: Vec2,
    pub top: f32,
}

/// Every ladder. The first 26 are in the city export; the mole's two and the headland's are drawn here.
pub fn ladders() -> impl Iterator<Item = Ladder> {
    let quay = (0..25).map(|k| Ladder { at: Vec2::new(QUAY, -140.0 + 30.0 * k as f32), out: Vec2::X, top: 0.0 });
    quay.chain([
        Ladder { at: Vec2::new(640.0, SOUTH), out: Vec2::NEG_Y, top: 0.0 },
        Ladder { at: Vec2::new(626.0, MOLE + MOLE_HALF), out: Vec2::Y, top: MOLE_TOP },
        Ladder { at: Vec2::new(626.0, MOLE - MOLE_HALF), out: Vec2::NEG_Y, top: MOLE_TOP },
        Ladder { at: Vec2::new(EDGE, 640.0), out: Vec2::X, top: 0.0 },
    ])
}
/// The first of [`ladders`] that the export does not draw.
pub const NEW_LADDERS: usize = 26;

/// A place to leave the water by: swim to `water`, end up standing on `land`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WayOut {
    pub water: Vec2,
    pub land: Vec3,
    /// Climbed by a ladder, not walked or hauled over an edge.
    pub ladder: bool,
}

/// The edge or ladder within arm's reach of a swimmer at `p`.
pub fn hold(p: Vec2) -> Option<WayOut> {
    const REACH: f32 = 1.5;
    let level = still(p)?;
    let ladder = ladders().filter(|l| l.at.distance(p) < REACH + 0.3 && (p - l.at).dot(l.out) > 0.0).map(|l| {
        let land = l.at - l.out * 0.55;
        WayOut { water: l.at + l.out * 0.45, land: Vec3::new(land.x, l.top, land.y), ladder: true }
    });
    let edge = slabs(p).filter(|s| s.stuff == Stuff::Wood && s.high.y - level < 0.8).filter_map(|s| {
        let (a, b) = (flat(s.low), flat(s.high));
        let q = p.clamp(a, b);
        let gap = p - q;
        let out = gap.normalize_or_zero();
        (gap.length() < REACH && out != Vec2::ZERO).then(|| {
            let land = (q - out * 0.5).clamp(a + 0.35, b - 0.35);
            WayOut { water: q + out * 0.42, land: Vec3::new(land.x, s.high.y, land.y), ladder: false }
        })
    });
    edge.chain(ladder).min_by(|a, b| a.water.distance_squared(p).total_cmp(&b.water.distance_squared(p)))
}

/// The nearest way out, for people who fell in: `None` on dry land.
pub fn way_out(p: Vec2) -> Option<WayOut> {
    let shallow = |level: f32, q: Vec2| WayOut { water: q, land: Vec3::new(q.x, level - 0.8, q.y), ladder: false };
    if still(p)? == POND {
        // Straight to the nearest bank; it is walked up.
        let bank = lake_rim(0.86).min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))?;
        return Some(shallow(POND, bank));
    }
    let outside = outland::shallow(p).map(|q| shallow(SEA, q));
    if outland::marsh(p) {
        return outside;
    }
    let beach = shallow(SEA, Vec2::new(DROP_X + 1.0, p.y.clamp(NORTH + 6.0, MOLE - 8.0)));
    let ladder = ladders().map(|l| {
        let land = l.at - l.out * 0.55;
        WayOut { water: l.at + l.out * 0.45, land: Vec3::new(land.x, l.top, land.y), ladder: true }
    });
    let pontoon = PONTOONS.map(|z| {
        let side = if p.y < z { -1.0 } else { 1.0 };
        let x = p.x.clamp(PONTOON[0] + 3.0, PONTOON[1] - 3.0);
        let edge = z + side * PONTOON_HALF;
        WayOut { water: Vec2::new(x, edge + side * 0.42), land: Vec3::new(x, DECK, edge - side * 0.5), ladder: false }
    });
    // What the mole or a headland hides counts as farther away.
    let north = p.y > MOLE;
    let cost = |w: &WayOut| w.water.distance(p) + if (w.water.y > MOLE) != north && p.x < EDGE { 80.0 } else { 0.0 };
    ladder.chain(pontoon).chain([beach]).chain(outside).min_by(|a, b| cost(a).total_cmp(&cost(b)))
}

/// Corners of the lake's outline, or of a ring inside it.
pub fn lake_rim(ring: f32) -> impl Iterator<Item = Vec2> {
    (0..LAKE_CORNERS).map(move |i| {
        let (sin, cos) = (i as f32 / LAKE_CORNERS as f32 * TAU).sin_cos();
        LAKE + Vec2::new(cos, sin) * LAKE_RADII * ring
    })
}

/// Cuts the lake out of a convex piece of ground (corners in either order); what is left are convex pieces.
pub fn without_lake(piece: &[Vec2]) -> Vec<Vec<Vec2>> {
    let (low, high) = piece.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
    if (low - LAKE).cmpgt(LAKE_RADII).any() || (LAKE - high).cmpgt(LAKE_RADII).any() {
        return vec![piece.to_vec()];
    }
    let rim: Vec<Vec2> = lake_rim(1.0).collect();
    let mut left = piece.to_vec();
    let mut out = Vec::new();
    for (i, &a) in rim.iter().enumerate() {
        let side = rim[(i + 1) % rim.len()] - a;
        // The rim runs from x towards z, so what is outside lies on the negative side of each edge.
        let away = |p: &Vec2| -side.perp_dot(*p - a);
        let outside = clip(&left, |p| away(p));
        if area(&outside) > 1e-3 {
            out.push(outside);
        }
        left = clip(&left, |p| -away(p));
        if left.len() < 3 {
            break;
        }
    }
    out
}

fn area(p: &[Vec2]) -> f32 {
    (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>().abs() / 2.0
}

/// The part of a convex polygon where `side` is positive.
fn clip(p: &[Vec2], side: impl Fn(&Vec2) -> f32) -> Vec<Vec2> {
    let mut out = Vec::with_capacity(p.len() + 1);
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (u, v) = (side(&a), side(&b));
        if u >= 0.0 {
            out.push(a);
        }
        if (u > 0.0 && v < 0.0) || (u < 0.0 && v > 0.0) {
            out.push(a.lerp(b, u / (u - v)));
        }
    }
    out
}
