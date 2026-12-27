//! How it looks: where the second colour goes on a body, and the boxes of spoilers and plates. Nothing here knows a model by name:
//! places are found on the body itself, so that every car, also a dented one, can have them.

use crate::tune::Tune;
use glam::{Vec2, Vec3};

/// Position, normal, uv.
pub type Corner = [f32; 8];

/// The measures of a body; x to the left, y up, z forward, the ground at 0.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// Width, height, length.
    pub size: Vec3,
    /// Rear and front end.
    pub z: [f32; 2],
    /// The lower edge of the body, and the lower edge of the windows.
    pub belly: f32,
    pub belt: f32,
    pub bike: bool,
    /// Without a painted roof: the second colour goes on all that faces up.
    pub open: bool,
    /// How high the plates in front and behind sit, where that is known: over one that is drawn on the body.
    pub plates: [Option<f32>; 2],
}

/// A flat piece, counter-clockwise from outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub corners: [Vec3; 4],
    pub colour: u32,
}

const DARK: u32 = 0x26282c;
/// Bare metal: whoever draws a face of this colour lets it shine.
pub const STEEL: u32 = 0xb4b9bf;
const BOARD: u32 = 0xe9e6da;
const INK: u32 = 0x22305c;
/// Behind this a bike is painted in the second colour.
const TAIL: f32 = -0.12;
/// Inner and outer edge of a stripe, from the middle.
const STRIPE: [f32; 2] = [0.1, 0.34];

fn mix(a: &Corner, b: &Corner, t: f32) -> Corner {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
/// Cuts a triangle by the plane where `axis` is `at`: the part below and the part above.
fn cut(tri: [Corner; 3], axis: usize, at: f32) -> [Vec<[Corner; 3]>; 2] {
    let side = tri.map(|c| c[axis] >= at);
    if side == [side[0]; 3] {
        return if side[0] { [vec![], vec![tri]] } else { [vec![tri], vec![]] };
    }
    let mut parts = [Vec::with_capacity(4), Vec::with_capacity(4)];
    for i in 0..3 {
        let (a, b) = (&tri[i], &tri[(i + 1) % 3]);
        parts[side[i] as usize].push(*a);
        if side[i] != side[(i + 1) % 3] {
            let edge = mix(a, b, (at - a[axis]) / (b[axis] - a[axis]));
            parts[0].push(edge);
            parts[1].push(edge);
        }
    }
    parts.map(|p| (2..p.len()).map(|i| [p[0], p[i - 1], p[i]]).collect())
}

/// The body in two colours: its triangles, cut where the colours meet, and whether each is in the second one.
pub fn coat(body: &[Corner], frame: &Frame, pattern: u8) -> Vec<([Corner; 3], bool)> {
    let mut out = Vec::with_capacity(body.len() / 3 + 64);
    if pattern >= 3 && !frame.bike {
        for t in body.chunks_exact(3) {
            pattern_piece([t[0], t[1], t[2]], frame, pattern, &mut out);
        }
        return out;
    }
    let mut split = |tri: [Corner; 3], axis: usize, at: f32, below: bool| {
        let [low, high] = cut(tri, axis, at);
        out.extend(low.into_iter().map(|t| (t, below)));
        out.extend(high.into_iter().map(|t| (t, !below)));
    };
    for t in body.chunks_exact(3) {
        let tri = [t[0], t[1], t[2]];
        let up = facing(&tri);
        match pattern {
            _ if frame.bike => split(tri, 2, TAIL, true),
            0 if frame.open => split(tri, 1, if up.y > 0.6 { frame.belly } else { f32::MAX }, false),
            0 => split(tri, 1, frame.belt + 0.03, false),
            1 => split(tri, 1, frame.belly + (frame.belt - frame.belly) * 0.42, true),
            // The stripes do not run over the flanks.
            _ if up.x.abs() > 0.75 => split(tri, 1, f32::MAX, false),
            _ => {
                let mut parts = vec![tri];
                for at in [-STRIPE[1], -STRIPE[0], STRIPE[0], STRIPE[1]] {
                    parts = parts.into_iter().flat_map(|p| cut(p, 0, at).into_iter().flatten()).collect();
                }
                for p in parts {
                    let x = ((p[0][0] + p[1][0] + p[2][0]) / 3.0).abs();
                    split(p, 1, f32::MAX, x > STRIPE[0] && x < STRIPE[1]);
                }
            }
        }
    }
    out
}
// Slice the polygon once per colour change. Keeping the polygon intact until the last
// cut avoids ever thinner triangles through a long series of chequers.
fn take_below(poly: &mut Vec<Corner>, axis: usize, edge: f32) -> Vec<Corner> {
    if poly.iter().all(|p| p[axis] >= edge) {
        return Vec::new();
    }
    if poly.iter().all(|p| p[axis] <= edge) {
        return std::mem::take(poly);
    }
    let mut lower = Vec::with_capacity(7);
    let mut upper = Vec::with_capacity(7);
    let mut a = poly[poly.len() - 1];
    for &b in poly.iter() {
        let (u, v) = (a[axis] - edge, b[axis] - edge);
        if u * v < 0.0 {
            let cross = mix(&a, &b, u / (u - v));
            lower.push(cross);
            upper.push(cross);
        }
        if v <= 0.0 {
            lower.push(b);
        }
        if v >= 0.0 {
            upper.push(b);
        }
        a = b;
    }
    *poly = upper;
    lower
}

type Pieces = Vec<([Corner; 3], bool)>;
fn lay(poly: &[Corner], second: bool, out: &mut Pieces) {
    for i in 2..poly.len() {
        out.push(([poly[0], poly[i - 1], poly[i]], second));
    }
}

// One bit per cell, from tail to nose. The masks repeat around the top of the car.
const FLAMES: [u16; 7] = [
    0b0000000000011111,
    0b0000111100001111,
    0b0011000111111111,
    0b0000000000111111,
    0b0000011111100111,
    0b0111100001111111,
    0b0000000000000111,
];
const CAMO: [u16; 7] = [0x38c7, 0x1066, 0xc07c, 0xe719, 0x3f01, 0x188f, 0x00ce];

fn pattern_piece(tri: [Corner; 3], frame: &Frame, pattern: u8, out: &mut Pieces) {
    let face = facing(&tri).abs();
    let flank = face.x > face.y.max(face.z);
    let depth = frame.belt - frame.belly;
    let [back, front] = frame.z;
    let mut rest = tri.to_vec();
    let (rows, axis, base, height): (&[u16], usize, f32, f32) = match pattern {
        3 => {
            lay(&take_below(&mut rest, 2, back + (front - back) * 0.46), true, out);
            return lay(&rest, false, out);
        }
        4 if !flank => {
            for (edge, colour) in [(0.08, false), (0.22, true), (0.25, false), (0.29, true)] {
                lay(&take_below(&mut rest, 0, edge * frame.size.x), colour, out);
            }
            return lay(&rest, false, out);
        }
        5 if flank => (&[0xaaaa, 0x5555], 1, frame.belly + depth * 0.34, depth * 0.57),
        6 if flank => (&FLAMES, 1, frame.belly, depth),
        7 if face.y > face.x.max(face.z) => (&CAMO, 0, -0.5 * frame.size.x, frame.size.x),
        7 => (&CAMO, 1, frame.belly, frame.size.y - frame.belly),
        // The fade takes its colour per vertex.
        _ => {
            out.push((tri, pattern == crate::tune::FADE));
            return;
        }
    };
    let (along, start, width) = if face.z > face.x.max(face.y) { (0, -0.5 * frame.size.x, frame.size.x) } else { (2, back, front - back) };
    lay(&take_below(&mut rest, axis, base), false, out);
    for (i, &bits) in rows.iter().enumerate() {
        if rest.is_empty() {
            break;
        }
        let mut row = take_below(&mut rest, axis, base + height * ((i + 1) as f32 / rows.len() as f32));
        for col in 1..16 {
            if row.is_empty() {
                break;
            }
            let edge = 1u16 << (15 - col);
            if (bits & edge == 0) != (bits & (edge << 1) == 0) {
                let strip = take_below(&mut row, along, start + width * col as f32 / 16.0);
                lay(&strip, bits & (edge << 1) != 0, out);
            }
        }
        lay(&row, bits & 1 != 0, out);
    }
    lay(&rest, false, out);
}

fn at(c: &Corner) -> Vec3 {
    Vec3::new(c[0], c[1], c[2])
}
fn facing(t: &[Corner; 3]) -> Vec3 {
    (at(&t[1]) - at(&t[0])).cross(at(&t[2]) - at(&t[0])).normalize_or(Vec3::Y)
}

/// The outermost place of the body on a line along `axis`, seen from its positive or negative end. `p` has the line's place on the
/// two other axes.
fn touch(body: &[Corner], axis: usize, p: Vec3, end: f32) -> Option<f32> {
    let (u, v) = [(1, 2), (0, 2), (0, 1)][axis];
    let mut best: Option<f32> = None;
    for t in body.chunks_exact(3) {
        let (a, b, c) = (&t[0], &t[1], &t[2]);
        let (ab, ac) = (Vec2::new(b[u] - a[u], b[v] - a[v]), Vec2::new(c[u] - a[u], c[v] - a[v]));
        let area = ab.perp_dot(ac);
        if area.abs() < 1e-9 {
            continue;
        }
        let ap = Vec2::new(p[u] - a[u], p[v] - a[v]);
        let (s, r) = (ap.perp_dot(ac) / area, ab.perp_dot(ap) / area);
        if s < -1e-4 || r < -1e-4 || s + r > 1.0001 {
            continue;
        }
        let there = a[axis] + s * (b[axis] - a[axis]) + r * (c[axis] - a[axis]);
        if best.is_none_or(|b| (there - b) * end > 0.0) {
            best = Some(there);
        }
    }
    best
}

/// Half width and half height of a plate.
pub fn board(frame: &Frame) -> Vec2 {
    if frame.bike { Vec2::new(0.13, 0.075) } else { Vec2::new(0.26, 0.075) }
}
/// Where a plate sits: the middle of its back, at the rear (`end` -1) or the front (1). Bikes have none in front.
pub fn plate_place(body: &[Corner], frame: &Frame, end: f32) -> Option<Vec3> {
    // The depth and the unevenness of the body behind a board there.
    let look = |points: &[Vec2], y: f32| {
        let mut far = f32::MIN;
        let mut near = f32::MAX;
        for p in points {
            let z = touch(body, 2, Vec3::new(p.x, y + p.y, 0.0), end)? * end;
            (far, near) = (far.max(z), near.min(z));
        }
        Some((far, far - near))
    };
    let heights = |low: f32, high: f32, step: f32| (0..=((high - low) / step) as usize).map(move |i| low + i as f32 * step);
    let best = |found: &mut dyn Iterator<Item = (f32, f32, f32)>| found.min_by(|a, b| a.2.total_cmp(&b.2));
    let (y, far, _) = if frame.bike {
        if end > 0.0 {
            return None;
        }
        let points = [-0.05, 0.0, 0.05].map(|y| Vec2::new(0.02, y));
        best(&mut heights(0.45, 0.93, 0.03).filter_map(|y| look(&points, y).map(|(far, rough)| (y, far, rough * 2.0 - far))))?
    } else {
        let h = board(frame);
        let points = [Vec2::ZERO, Vec2::new(-h.x, -h.y), Vec2::new(h.x, -h.y), Vec2::new(-h.x, h.y), Vec2::new(h.x, h.y)];
        if let Some(y) = frame.plates[usize::from(end < 0.0)]
            && let Some((far, _)) = look(&points, y)
        {
            return Some(Vec3::new(0.0, y, far * end));
        }
        let low = (frame.belly + 0.1).max(0.28);
        let high = (frame.belt - 0.08).max(low + 0.1);
        let tip = if end > 0.0 { frame.z[1] } else { -frame.z[0] };
        best(&mut heights(low, high, 0.04).filter_map(|y| {
            let (far, rough) = look(&points, y)?;
            let inside = tip - far;
            (inside < 0.5).then_some((y, far, rough * 3.0 + inside + (y - (low + high) / 2.0).abs() * 0.15))
        }))?
    };
    Some(Vec3::new(0.0, y, far * end))
}

/// Where a spoiler stands: the first flat place from the rear, high enough. Its height and how far back it is.
pub fn deck(body: &[Corner], frame: &Frame) -> Option<Vec2> {
    if frame.bike {
        return None;
    }
    let height = |z: f32| {
        let x = 0.3 * frame.size.x;
        let y = [-x, x].map(|x| touch(body, 1, Vec3::new(x, 0.0, z), 1.0));
        y.into_iter().flatten().reduce(f32::max)
    };
    let mut z = frame.z[0] + 0.04;
    while z < frame.z[0] + frame.size.z * 0.45 {
        if let (Some(a), Some(b)) = (height(z), height(z + 0.12))
            && b - a < 0.045
            && a > frame.belt - 0.32
        {
            return Some(Vec2::new(a.max(b), z));
        }
        z += 0.05;
    }
    None
}

fn cuboid(out: &mut Vec<Face>, c: Vec3, h: Vec3, colour: u32) {
    const SIDES: [(Vec3, Vec3, Vec3); 6] = [
        (Vec3::X, Vec3::NEG_Z, Vec3::Y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
    ];
    for (n, u, v) in SIDES {
        let corner = |a: f32, b: f32| c + (n + u * a + v * b) * h;
        out.push(Face { corners: [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)], colour });
    }
}

/// The spoiler on its deck: 1 a lip, 2 a wing, 3 a big one.
fn spoiler(out: &mut Vec<Face>, kind: u8, wide: f32, deck: Vec2, colour: u32) {
    let (w, y, z) = (wide / 2.0, deck.x, deck.y);
    match kind {
        0 => {}
        1 => cuboid(out, Vec3::new(0.0, y + 0.03, z + 0.08), Vec3::new(w * 0.78, 0.035, 0.05), colour),
        2 => {
            for s in [-1.0, 1.0] {
                cuboid(out, Vec3::new(s * w * 0.55, y + 0.08, z + 0.14), Vec3::new(0.025, 0.1, 0.06), DARK);
            }
            cuboid(out, Vec3::new(0.0, y + 0.19, z + 0.12), Vec3::new(w * 0.82, 0.02, 0.13), colour);
        }
        _ => {
            for s in [-1.0, 1.0] {
                cuboid(out, Vec3::new(s * w * 0.42, y + 0.15, z + 0.16), Vec3::new(0.025, 0.17, 0.06), DARK);
                cuboid(out, Vec3::new(s * w * 0.9, y + 0.31, z + 0.12), Vec3::new(0.015, 0.1, 0.2), colour);
            }
            cuboid(out, Vec3::new(0.0, y + 0.33, z + 0.12), Vec3::new(w * 0.88, 0.022, 0.17), colour);
        }
    }
}

/// A strip across the nose (`end` 1) or the tail (-1), as wide as `wide` of the car, from height `y[0]` to `y[1]`, that stands `out` of
/// the body everywhere: it follows the body's curve, measured at height `look`.
fn strip(out: &mut Vec<Face>, body: &[Corner], frame: &Frame, end: f32, wide: f32, y: [f32; 2], look: f32, stands: f32, colour: u32) {
    const PIECES: usize = 6;
    let half = frame.size.x / 2.0 * wide;
    let tip = if end > 0.0 { frame.z[1] } else { frame.z[0] };
    let points: Vec<(f32, f32)> = (0..=PIECES)
        .filter_map(|i| {
            let x = half * (i as f32 / PIECES as f32 * 2.0 - 1.0);
            let z = touch(body, 2, Vec3::new(x, look, 0.0), end)?;
            // Not into the wheel arch or under the car.
            ((tip - z).abs() < 0.6).then_some((x, z))
        })
        .collect();
    let mut face = |corners: [Vec3; 4]| {
        let corners = if end > 0.0 { corners } else { [corners[1], corners[0], corners[3], corners[2]] };
        out.push(Face { corners, colour });
    };
    let at = |p: (f32, f32), y: f32, far: f32| Vec3::new(p.0, y, p.1 + end * far);
    const IN: f32 = -0.06;
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        face([at(a, y[0], stands), at(b, y[0], stands), at(b, y[1], stands), at(a, y[1], stands)]);
        face([at(a, y[1], stands), at(b, y[1], stands), at(b, y[1], IN), at(a, y[1], IN)]);
        face([at(a, y[0], IN), at(b, y[0], IN), at(b, y[0], stands), at(a, y[0], stands)]);
    }
    if let (Some(&a), Some(&b)) = (points.first(), points.last()) {
        face([at(a, y[0], IN), at(a, y[0], stands), at(a, y[1], stands), at(a, y[1], IN)]);
        face([at(b, y[0], stands), at(b, y[0], IN), at(b, y[1], IN), at(b, y[1], stands)]);
    }
}

fn bumper(out: &mut Vec<Face>, body: &[Corner], frame: &Frame, kind: u8, end: f32, colour: u32) {
    let low = frame.belly.max(0.12);
    let look = low + 0.14;
    // It ends under the plate.
    let plate = plate_place(body, frame, end).map_or(f32::MAX, |p| p.y - board(frame).y - 0.02);
    match kind {
        1 if end > 0.0 => strip(out, body, frame, end, 0.86, [low - 0.02, low + 0.02], look, 0.13, DARK),
        2 => {
            let top = (low + 0.2).min(plate).max(low + 0.08);
            strip(out, body, frame, end, 0.9, [low - 0.03, top], look, 0.06, colour);
            strip(out, body, frame, end, 0.8, [low - 0.06, low - 0.03], look, if end > 0.0 { 0.12 } else { 0.04 }, DARK);
        }
        3 if end > 0.0 => {
            let Some(z) = touch(body, 2, Vec3::new(0.0, look, 0.0), end) else { return };
            let (w, y) = (frame.size.x * 0.3, [low + 0.06, (frame.belt - 0.12).clamp(low + 0.3, low + 0.55)]);
            for y in [y[0], (y[0] + y[1]) / 2.0, y[1]] {
                cuboid(out, Vec3::new(0.0, y, z + 0.13), Vec3::new(w, 0.028, 0.028), STEEL);
            }
            for s in [-1.0, 1.0] {
                cuboid(out, Vec3::new(s * w, (y[0] + y[1]) / 2.0, z + 0.13), Vec3::new(0.03, (y[1] - y[0]) / 2.0 + 0.03, 0.03), STEEL);
                cuboid(out, Vec3::new(s * w * 0.6, y[0], z + 0.03), Vec3::new(0.03, 0.03, 0.1), DARK);
            }
        }
        _ => {}
    }
}

/// The middle of the bonnet and how high it is there, where there is one: a lorry's face has none.
pub fn bonnet(body: &[Corner], frame: &Frame) -> Option<Vec3> {
    if frame.bike {
        return None;
    }
    let long = frame.z[1] - frame.z[0];
    let height = |z: f32| touch(body, 1, Vec3::new(0.0, 0.0, z), 1.0);
    let z = frame.z[1] - long * 0.15;
    let (a, y, b) = (height(z - 0.22)?, height(z)?, height(z + 0.22)?);
    (y < frame.belt + 0.14 && (a - b).abs() < 0.22).then_some(Vec3::new(0.0, a.max(y).max(b), z))
}
fn on_bonnet(out: &mut Vec<Face>, kind: u8, at: Vec3, colour: u32) {
    let box_at = |out: &mut Vec<Face>, x: f32, low: f32, high: f32, z: f32, half: Vec2, colour: u32| {
        cuboid(out, at + Vec3::new(x, (low + high) / 2.0, z), Vec3::new(half.x, (high - low) / 2.0, half.y), colour);
    };
    match kind {
        1 => {
            for s in [-1.0, 1.0] {
                for i in 0..3 {
                    box_at(out, s * 0.3, -0.1, 0.012, i as f32 * 0.11 - 0.11, Vec2::new(0.12, 0.022), DARK);
                }
            }
        }
        2 => {
            box_at(out, 0.0, -0.12, 0.07, -0.02, Vec2::new(0.25, 0.24), colour);
            box_at(out, 0.0, -0.005, 0.055, 0.225, Vec2::new(0.22, 0.02), DARK);
        }
        3 => {
            box_at(out, 0.0, -0.12, 0.04, 0.0, Vec2::new(0.2, 0.24), DARK);
            box_at(out, 0.0, 0.04, 0.1, 0.0, Vec2::new(0.13, 0.2), STEEL);
            for z in [-0.1, 0.1] {
                box_at(out, 0.0, 0.1, 0.15, z, Vec2::new(0.11, 0.075), STEEL);
                box_at(out, 0.0, 0.148, 0.153, z, Vec2::new(0.085, 0.05), DARK);
            }
        }
        _ => {}
    }
}

/// Where the sill runs between the wheels: how far out it is and the height of its lower edge, at a few places from behind.
fn sill(body: &[Corner], frame: &Frame, side: f32) -> Vec<Vec3> {
    let (from, to) = (frame.z[0] + frame.size.z * 0.31, frame.z[1] - frame.size.z * 0.31);
    let y = frame.belly + 0.1;
    let place = |i: usize| from + (to - from) * i as f32 / 4.0;
    (0..=4).filter_map(|i| touch(body, 0, Vec3::new(0.0, y, place(i)), side).map(|x| Vec3::new(x, frame.belly, place(i)))).collect()
}
fn skirt(out: &mut Vec<Face>, sill: &[Vec3], side: f32, kind: u8, colour: u32) {
    let (low, high, far, colour) = if kind == 1 { (-0.03, 0.005, 0.07, DARK) } else { (-0.07, 0.1, 0.045, colour) };
    for w in sill.windows(2) {
        let (a, b) = (w[0], w[1]);
        let x = side * (a.x.abs().max(b.x.abs()) + far) / 2.0 + side * a.x.abs().min(b.x.abs()) / 2.0 - side * 0.03;
        let half = Vec3::new((far + 0.06) / 2.0 + (a.x - b.x).abs() / 2.0, (high - low) / 2.0, (b.z - a.z) / 2.0);
        cuboid(out, Vec3::new(x, a.y + (low + high) / 2.0, (a.z + b.z) / 2.0), half, colour);
    }
}

/// A pipe along z with a dark mouth at its rear end.
fn pipe(out: &mut Vec<Face>, rear: Vec3, long: f32, radius: f32) {
    const SIDES: usize = 8;
    let at = |i: usize, r: f32, z: f32| {
        let a = i as f32 / SIDES as f32 * std::f32::consts::TAU;
        rear + Vec3::new(a.cos() * r, a.sin() * r, z)
    };
    for i in 0..SIDES {
        let j = i + 1;
        out.push(Face { corners: [at(i, radius, 0.0), at(j, radius, 0.0), at(j, radius, long), at(i, radius, long)], colour: STEEL });
        out.push(Face {
            corners: [at(j, radius, 0.0), at(i, radius, 0.0), at(i, radius * 0.75, 0.0), at(j, radius * 0.75, 0.0)],
            colour: STEEL,
        });
        let (a, b) = (at(i, radius * 0.75, 0.01), at(j, radius * 0.75, 0.01));
        out.push(Face { corners: [b, a, rear + Vec3::Z * 0.01, rear + Vec3::Z * 0.01], colour: 0x0c0c0e });
    }
}
fn pipes(body: &[Corner], frame: &Frame, kind: u8) -> Vec<Fitting> {
    let mut all = Vec::new();
    if kind == 3 {
        for side in [-1.0, 1.0] {
            let sill = sill(body, frame, side);
            if let (Some(a), Some(b)) = (sill.first(), sill.last()) {
                let mut faces = Vec::new();
                let at = Vec3::new(side * (a.x.abs().max(b.x.abs()) + 0.035), a.y + 0.03, a.z);
                pipe(&mut faces, at, b.z - a.z, 0.042);
                all.push(Fitting { foot: at, faces });
            }
        }
        return all;
    }
    let y = frame.belly.max(0.12) + 0.05;
    let places: &[f32] = if kind == 1 { &[0.6] } else { &[0.44, 0.66] };
    for s in [-1.0, 1.0] {
        for x in places.iter().map(|p| s * p * frame.size.x / 2.0) {
            let Some(z) = touch(body, 2, Vec3::new(x, y + 0.09, 0.0), -1.0) else { continue };
            let mut faces = Vec::new();
            pipe(&mut faces, Vec3::new(x, y, z - 0.07), 0.28, 0.048);
            all.push(Fitting { foot: Vec3::new(x, y, z), faces });
        }
    }
    all
}
/// Where the flames of a boost come out: behind the pipes, whichever it has.
pub fn mouths(half: Vec3, tune: &Tune) -> [Vec3; 2] {
    let (x, z) = if tune.exhaust == 3 { (half.x + 0.05, -half.z * 0.38) } else { (half.x * 0.6, -half.z - 0.12) };
    [Vec3::new(-x, 0.26, z), Vec3::new(x, 0.26, z)]
}

/// A plate with its text. `back` is the middle of its back, `end` where it looks: -1 to the rear, 1 to the front.
fn plate(out: &mut Vec<Face>, text: &str, back: Vec3, end: f32, half: Vec2) {
    let middle = back + Vec3::Z * end * 0.012;
    cuboid(out, middle, half.extend(0.012), BOARD);
    let face = middle + Vec3::Z * end * 0.017;
    oc_city::lettering::line(text, half * Vec2::new(1.84, 1.5), |lo, hi| {
        let place = |x, y| face + Vec3::new(end * x, y, 0.0);
        out.push(Face { corners: [place(lo.x, lo.y), place(hi.x, lo.y), place(hi.x, hi.y), place(lo.x, hi.y)], colour: INK });
    });
}

/// One thing that is bolted on.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitting {
    /// Where it holds on to the body: whatever opens there takes it along.
    pub foot: Vec3,
    pub faces: Vec<Face>,
}

/// Everything that is bolted on, in the second colour if there is one, and the plates.
pub fn kit(body: &[Corner], frame: &Frame, tune: &Tune, paint: u32) -> Vec<Face> {
    fittings(body, frame, tune, paint).into_iter().flat_map(|f| f.faces).collect()
}
/// The same, each for itself.
pub fn fittings(body: &[Corner], frame: &Frame, tune: &Tune, paint: u32) -> Vec<Fitting> {
    let mut out = Vec::new();
    if tune.spoiler > 0
        && let Some(deck) = deck(body, frame)
    {
        let mut faces = Vec::new();
        spoiler(&mut faces, tune.spoiler, frame.size.x, deck, tune.second_colour().unwrap_or(paint));
        out.push(Fitting { foot: Vec3::new(0.3 * frame.size.x, deck.x, deck.y + 0.12), faces });
    }
    let colour = tune.second_colour().unwrap_or(paint);
    if frame.bike {
        // Nothing of the following fits it.
    } else {
        for end in [-1.0, 1.0] {
            let mut faces = Vec::new();
            bumper(&mut faces, body, frame, tune.bumpers, end, colour);
            if !faces.is_empty() {
                let z = if end > 0.0 { frame.z[1] } else { frame.z[0] };
                out.push(Fitting { foot: Vec3::new(0.0, frame.belly + 0.14, z - end * 0.05), faces });
            }
        }
        if tune.bonnet > 0
            && let Some(at) = bonnet(body, frame)
        {
            let mut faces = Vec::new();
            on_bonnet(&mut faces, tune.bonnet, at, colour);
            out.push(Fitting { foot: at, faces });
        }
        if tune.skirts > 0 {
            for side in [-1.0, 1.0] {
                let mut faces = Vec::new();
                let sill = sill(body, frame, side);
                skirt(&mut faces, &sill, side, tune.skirts, colour);
                if let Some(first) = sill.first() {
                    out.push(Fitting { foot: *first, faces });
                }
            }
        }
        if tune.exhaust > 0 {
            out.extend(pipes(body, frame, tune.exhaust));
        }
    }
    if !tune.plate.is_empty() {
        for end in [-1.0, 1.0] {
            if let Some(back) = plate_place(body, frame, end) {
                let mut faces = Vec::new();
                plate(&mut faces, &tune.plate, back, end, board(frame));
                out.push(Fitting { foot: back, faces });
            }
        }
    }
    out
}
