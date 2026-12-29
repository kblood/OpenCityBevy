//! What the ground looks like: the wetland in squares, coarse and fine, the islands in rings, the road and the paths as ribbons.

use crate::{
    chance,
    shape::{Look, Shape, mix, shade},
};
use glam::{Vec2, Vec3};
use oc_city::outland::{Coast, ISLE_FALL, Isle, KNOLLS, MARSH, ROAD, ROAD_HALF, SEA, TRACK, TRACK_HALF, lay, nearest_on};

/// Ground is drawn a little lower than it is, so that roads and paths lie on it.
const SUNK: f32 = 0.06;
/// The open country round the wetland is drawn this low.
const COUNTRY: f32 = -0.12;
/// The islands' slopes are drawn down to here; the bottom of the bay is higher there.
const DEEPEST: f32 = -13.0;
/// The avenue is so wide where the road takes over from it.
const AVENUE_HALF: f32 = 10.7;

const GRASS: u32 = 0x6f8a52;
const SEDGE: u32 = 0x6b7440;
const MUD: u32 = 0x5a5138;
const DEEP: u32 = 0x1f2d25;
const SAND: u32 = 0xc9b98c;
const TAR: u32 = 0x44474a;
const DIRT: u32 = 0x86704f;
const YELLOW: u32 = 0xc9a63c;

/// The wetland is cut into so many pieces.
pub const CUT: (usize, usize) = (6, 3);

/// The least and greatest corner of a piece of the wetland.
pub fn piece(i: usize, j: usize) -> (Vec2, Vec2) {
    let size = (MARSH.1 - MARSH.0) / Vec2::new(CUT.0 as f32, CUT.1 as f32);
    let low = MARSH.0 + size * Vec2::new(i as f32, j as f32);
    (low, low + size)
}

/// How high the wetland is drawn at a place.
fn drawn(p: Vec2) -> f32 {
    let inside = (p - MARSH.0).min_element().min((MARSH.1 - p).min_element());
    let sink = if inside < 0.01 { -COUNTRY } else { SUNK };
    lay(p) - sink
}

/// The yards by the road are trodden earth.
fn yard(p: Vec2) -> bool {
    KNOLLS[..3].iter().any(|k| k.ring(p) < k.flat * 0.95)
}

fn marsh_paint(p: Vec2, h: f32) -> (u32, Look) {
    let shadow = 0.9 + 0.2 * chance((p.x * 3.0) as i32, (p.y * 3.0) as i32, 5);
    let (colour, look) = match h {
        _ if yard(p) => (DIRT, Look::Earth),
        _ if h > -0.5 => (GRASS, Look::Grass),
        _ if h > -1.75 => (mix(GRASS, SEDGE, (-0.5 - h) / 0.8), Look::Grass),
        _ => (mix(mix(SEDGE, MUD, (-1.75 - h) / 0.3), DEEP, (SEA - 0.2 - h) / 1.1), Look::Earth),
    };
    (shade(colour, shadow), look)
}

/// One piece of the wetland's ground from so many squares each way.
pub fn marsh_ground(out: &mut Shape, (low, high): (Vec2, Vec2), n: usize) {
    let at = |i: usize, j: usize| low + (high - low) * Vec2::new(i as f32, j as f32) / n as f32;
    let heights: Vec<f32> = (0..=n).flat_map(|j| (0..=n).map(move |i| (i, j))).map(|(i, j)| drawn(at(i, j))).collect();
    let corner = |i: usize, j: usize| {
        let p = at(i, j);
        Vec3::new(p.x, heights[j * (n + 1) + i], p.y)
    };
    for j in 0..n {
        for i in 0..n {
            let [a, b, c, d] = [corner(i, j), corner(i, j + 1), corner(i + 1, j + 1), corner(i + 1, j)];
            // Cut along the flatter diagonal, so that banks run smoothly.
            let halves = if (a.y - c.y).abs() <= (b.y - d.y).abs() { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] };
            for t in halves {
                let middle = (t[0] + t[1] + t[2]) / 3.0;
                let (colour, look) = marsh_paint(crate::flat(middle), middle.y);
                out.tri(t, colour, look);
            }
        }
    }
    // Pieces of different steps meet without gaps, and the bed ends at the headland's face.
    // There it hangs a little behind the face of the wall, or the two would flicker.
    let (mouth, back) = if high.x > MARSH.1.x - 1.0 { (4.0, Vec3::X * 0.05) } else { (1.2, Vec3::ZERO) };
    for k in 0..n {
        let m = n - k;
        out.skirt(corner(0, k), corner(0, k + 1), 1.2, MUD, Look::Earth);
        out.skirt(corner(m, 0), corner(m - 1, 0), 1.2, MUD, Look::Earth);
        out.skirt(corner(n, m) - back, corner(n, m - 1) - back, mouth, MUD, Look::Earth);
        out.skirt(corner(k, n), corner(k + 1, n), 1.2, MUD, Look::Earth);
    }
}

/// Where the level land of an island ends, as a share of its radii.
pub fn brow(i: &Isle) -> f32 {
    1.0 - (i.top - SEA) / i.slope / i.radii.min_element()
}

/// A whole island: level land, its beach, and the slope under water.
pub fn isle_ground(out: &mut Shape, i: &Isle, sides: usize) {
    let brow = brow(i);
    let foot = 1.0 + (SEA - DEEPEST) / ISLE_FALL / i.radii.min_element();
    let shore = |part: f32| brow + (1.0 - brow) * part;
    let rings =
        [0.0, brow * 0.35, brow * 0.7, brow, shore(0.33), shore(0.66), 1.0, 1.0 + (foot - 1.0) * 0.12, 1.0 + (foot - 1.0) * 0.4, foot];
    let at = |ring: f32, k: usize| {
        let (sin, cos) = ((k % sides) as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
        let p = i.at + i.radii * ring * Vec2::new(sin, cos);
        Vec3::new(p.x, i.height(p) - SUNK, p.y)
    };
    for (n, w) in rings.windows(2).enumerate() {
        let (colour, look) = match n {
            0..=2 => (GRASS, Look::Grass),
            3 => (mix(GRASS, SAND, 0.6), Look::Earth),
            4 | 5 => (SAND, Look::Earth),
            6 => (mix(SAND, MUD, 0.5), Look::Earth),
            _ => (mix(MUD, DEEP, 0.5), Look::Earth),
        };
        for k in 0..sides {
            let colour = shade(colour, 0.93 + 0.14 * chance(n as i32, k as i32, i.at.x as i32));
            let (a, b, c, d) = (at(w[0], k), at(w[1], k), at(w[1], k + 1), at(w[0], k + 1));
            if n == 0 { out.tri([a, b, c], colour, look) } else { out.quad([a, b, c, d], colour, look) }
        }
    }
}

/// The coast across the bay: level land in rings round its middle, the beach, and the slope under water.
pub fn coast_ground(out: &mut Shape, c: &Coast) {
    const SIDE: usize = 14;
    const CORNER: usize = 6;
    // Round the core: a place on its rim, and the way out from there.
    let (low, high) = c.core();
    let corners = [Vec2::new(low.x, high.y), low, Vec2::new(high.x, low.y), high];
    let mut rim = Vec::new();
    for (k, at) in corners.into_iter().enumerate() {
        let out = |part: f32| Vec2::from_angle((k as f32 + 1.0 + part) * std::f32::consts::FRAC_PI_2);
        rim.extend((0..=CORNER).map(|i| (at, out(i as f32 / CORNER as f32))));
        rim.extend((1..SIDE).map(|i| (at.lerp(corners[(k + 1) % 4], i as f32 / SIDE as f32), out(1.0))));
    }
    let brow = c.brow();
    let deep = (SEA - DEEPEST) / ISLE_FALL;
    let middle = (c.low + c.high) / 2.0;
    // Shares of the way from the middle to the rim, then metres inland.
    let inner = [0.0, 0.25, 0.5, 0.75].map(|t| (t, c.round));
    let rings: Vec<(f32, f32)> =
        inner.into_iter().chain([c.round, 70.0, 35.0, brow, brow * 0.5, 0.0, -5.0, -16.0, -deep].map(|s| (1.0, s))).collect();
    let at = |(share, inland): (f32, f32), k: usize| {
        let (core, way) = rim[k % rim.len()];
        let p = middle.lerp(core, share) + way * (c.round - inland);
        Vec3::new(p.x, c.height(p) - SUNK, p.y)
    };
    for (n, w) in rings.windows(2).enumerate() {
        let (colour, look) = match w[1].1 {
            s if s > brow => (GRASS, Look::Grass),
            s if s == brow => (mix(GRASS, SAND, 0.25), Look::Grass),
            s if s >= 0.0 => (SAND, Look::Earth),
            s if s > -10.0 => (mix(SAND, MUD, 0.5), Look::Earth),
            _ => (mix(MUD, DEEP, 0.5), Look::Earth),
        };
        for k in 0..rim.len() {
            let colour = shade(colour, 0.95 + 0.1 * chance(n as i32, k as i32, 77));
            let (a, b, c, d) = (at(w[0], k), at(w[1], k), at(w[1], k + 1), at(w[0], k + 1));
            if n == 0 { out.tri([a, c, b], colour, look) } else { out.quad([d, c, b, a], colour, look) }
        }
    }
}

/// A strip between two points of a line, by their numbers, `lift` over what `ground` says, with sloping sides. Each point has its
/// half width.
fn ribbon(
    out: &mut Shape,
    line: &[(Vec2, f32)],
    (from, to): (usize, usize),
    lift: f32,
    ground: fn(Vec2) -> f32,
    (colour, look): (u32, Look),
) {
    let way = |k: usize| {
        let step = |a: usize, b: usize| (line[b].0 - line[a].0).normalize_or_zero();
        let (before, after) = (step(k.saturating_sub(1), k), step(k, (k + 1).min(line.len() - 1)));
        let along = (before + after).normalize_or(Vec2::Y);
        // At a corner the strip is as wide as before.
        let turn = if before == Vec2::ZERO || after == Vec2::ZERO { 1.0 } else { along.dot(after).max(0.6) };
        (Vec2::new(along.y, -along.x), 1.0 / turn)
    };
    // The left edge, the right one, and the feet of the sides.
    let across = |k: usize| {
        let ((p, half), (left, wide)) = (line[k], way(k));
        let put = |off: f32, y: f32| {
            let q = p + left * off * wide;
            Vec3::new(q.x, ground(p) + y, q.y)
        };
        [put(half + 1.6, lift - 0.75), put(half, lift), put(-half, lift), put(-half - 1.6, lift - 0.75)]
    };
    // In a yard there are none: a finger's breadth of them would show there as a bright line.
    let sides = |k: usize| if yard(line[k].0) { (DIRT, Look::Earth) } else { (SEDGE, Look::Grass) };
    let inside = |k: usize| yard(line[k - 1].0) && yard(line[k].0);
    for k in from + 1..=to {
        let (a, b, side) = (across(k - 1), across(k), sides(k));
        for (e, (colour, look)) in [side, (colour, look), side].into_iter().enumerate() {
            if e == 1 || !inside(k) {
                out.quad([a[e + 1], b[e + 1], b[e], a[e]], colour, look);
            }
        }
    }
}

/// A line of points with more of them, no farther apart than `step`.
fn finer(line: &[Vec2], step: f32) -> Vec<Vec2> {
    let mut out = vec![line[0]];
    for w in line.windows(2) {
        let n = (w[0].distance(w[1]) / step).ceil() as i32;
        out.extend((1..=n).map(|i| w[0].lerp(w[1], i as f32 / n as f32)));
    }
    out
}

/// Every road and track from the first to the last point, as pieces of about 100 m.
pub fn roads() -> Vec<Shape> {
    let mut out = Vec::new();
    let half =
        |p: Vec2| if p.y > -640.0 { ROAD_HALF + (AVENUE_HALF - ROAD_HALF) * ((p.y + 640.0) / 28.0).clamp(0.0, 1.0) } else { ROAD_HALF };
    let road: Vec<(Vec2, f32)> = finer(&ROAD, 8.0).into_iter().map(|p| (p, half(p))).collect();
    let track: Vec<(Vec2, f32)> = finer(&TRACK, 8.0).into_iter().map(|p| (p, TRACK_HALF)).collect();
    for (line, paint, lift) in [(&track, (DIRT, Look::Earth), 0.01), (&road, (TAR, Look::Asphalt), 0.02)] {
        let mut from = 0;
        while from + 1 < line.len() {
            let to = (from + 13).min(line.len() - 1);
            let mut s = Shape::default();
            ribbon(&mut s, line, (from, to), lift, |_| 0.0, paint);
            if paint.0 == TAR {
                // Dashes in the middle.
                for w in line[from..=to].windows(2).filter(|w| w[1].1 == ROAD_HALF) {
                    let way = (w[1].0 - w[0].0).normalize_or(Vec2::Y);
                    let left = Vec2::new(way.y, -way.x) * 0.08;
                    let (a, b) = (w[0].0 + way * 1.5, w[0].0 + way * 4.5);
                    s.quad([a - left, b - left, b + left, a + left].map(|p| Vec3::new(p.x, 0.035, p.y)), YELLOW, Look::Plain);
                }
            }
            out.push(s);
            from = to;
        }
    }
    out
}

/// A paved path over an island's ground.
pub fn path(out: &mut Shape, line: &[Vec2], half: f32, colour: u32) {
    let line: Vec<(Vec2, f32)> = finer(line, 4.0).into_iter().map(|p| (p, half)).collect();
    ribbon(out, &line, (0, line.len() - 1), 0.02, crate::ground, (colour, Look::Paving));
}

/// Whether a place is free of roads, tracks and boards, `gap` metres from each.
pub fn clear(p: Vec2, gap: f32) -> bool {
    let off = |line: &[Vec2], half: f32| nearest_on(line, p).distance(p) > half + gap;
    off(&ROAD, ROAD_HALF) && off(&TRACK, TRACK_HALF) && !oc_city::outland::piers(p).iter().any(|b| b.over(p, gap))
}
