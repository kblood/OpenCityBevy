//! Crumpled metal: a pure function from a car's mesh and the hits it took to the mesh as it looks now.
//!
//! A hit presses a soft-edged bowl into the body along its direction, with folds in it. How far a point moves depends only on
//! where it is, so triangles that share an edge stay joined. Large triangles near a hit are first cut smaller, edge by edge at
//! the middle, for the same reason.

use crate::facts::Facts;
use glam::Vec3;

/// As in `Model::vertices`: place, normal, skin place.
pub type Vertex = [f32; 8];

/// Speed below which metal springs back.
const SPRINGS: f32 = 0.8;
const PER_SPEED: f32 = 0.052;
const DEEPEST: f32 = 0.7;
/// A vertex never moves further than this share of the body's extent.
const SHARE: f32 = 0.36;
const LONGEST_EDGE: f32 = 0.42;
/// More hits than this merge into the nearest.
pub const MOST: usize = 24;

/// Project a contact in mesh coordinates to the struck face. The narrow collision box stops inside
/// the mirrors, and the centre of a swept post can be beyond the bumper. +x is left and +z is forward.
pub fn face(facts: &Facts, p: Vec3) -> (Vec3, Vec3) {
    let half = facts.half();
    let z = p.z - facts.middle();
    let y = p.y.clamp(facts.belly + 0.15, facts.belt.max(facts.belly + 0.2));
    if p.x.abs() / half.x > z.abs() / half.z {
        let x = p.x.signum();
        (Vec3::new(x * half.x, y, p.z.clamp(facts.z[0], facts.z[1])), -x * Vec3::X)
    } else {
        let end = facts.z[usize::from(z >= 0.0)];
        (Vec3::new(p.x.clamp(-half.x, half.x), y, end), -z.signum() * Vec3::Z)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Dent {
    /// Where, in the vehicle's frame.
    pub at: Vec3,
    /// Into the body, length 1.
    pub way: Vec3,
    pub depth: f32,
    pub radius: f32,
}

impl Dent {
    /// From a hit that took `speed` metres a second.
    pub fn from_hit(at: Vec3, way: Vec3, speed: f32) -> Option<Dent> {
        let soft = 1.0 + 0.5 * way.x * way.x;
        let depth = ((speed - SPRINGS) * PER_SPEED * soft).min(DEEPEST);
        (depth > 0.004).then_some(Dent { at, way, depth, radius: 0.4 + 0.9 * depth })
    }
    pub fn small(at: Vec3, way: Vec3, depth: f32) -> Dent {
        Dent { at, way, depth, radius: 0.18 + 1.5 * depth }
    }
}

/// Adds a hit to a list, deepening one that is already there.
pub fn add(dents: &mut Vec<Dent>, new: Dent) {
    let near = |d: &Dent| d.at.distance(new.at) + (1.0 - d.way.dot(new.way)).max(0.0);
    match dents.iter_mut().min_by(|a, b| near(a).total_cmp(&near(b))) {
        Some(d) if near(d) < 0.35 => {
            let (deep, shallow) = (d.depth.max(new.depth), d.depth.min(new.depth));
            d.depth = (deep + shallow * 0.35).min(DEEPEST);
            d.radius = d.radius.max(new.radius);
        }
        _ => dents.push(new),
    }
    if dents.len() > MOST {
        let least = (0..dents.len()).min_by(|&a, &b| dents[a].depth.total_cmp(&dents[b].depth)).unwrap_or(0);
        dents.swap_remove(least);
    }
}

fn fold(p: Vec3) -> f32 {
    let wrinkle =
        0.6 * (7.3 * p.x + 3.1 * p.z + 1.7).sin() * (6.1 * p.y - 4.3 * p.z).cos() + 0.4 * (11.9 * p.y + 5.3 * p.x - 2.1 * p.z).sin();
    let buckle = 0.375 + 0.625 * (5.7 * p.x - 4.9 * p.y + 6.3 * p.z + 0.4).sin() * (4.1 * p.x + 3.3 * p.z).cos();
    (0.35 * wrinkle + 0.25 * buckle).clamp(-0.6, 0.6)
}

/// The mesh after `dents`. `size` is the body's width, height and length.
pub fn dent(vertices: &[Vertex], dents: &[Dent], size: Vec3) -> Vec<Vertex> {
    if dents.is_empty() {
        return vertices.to_vec();
    }
    let mut mesh = finer(vertices, dents);
    let place = |v: &Vertex| Vec3::new(v[0], v[1], v[2]);
    let old: Vec<Vec3> = mesh.iter().map(place).collect();
    let mut now = old.clone();
    for d in dents {
        // The outermost skin under the hit; the point of a contact is often a little off it.
        let across = |p: Vec3| (p - d.at - d.way * (p - d.at).dot(d.way)).length();
        let inward = |p: Vec3| (p - d.at).dot(d.way);
        let skin = now.iter().filter(|p| across(**p) < d.radius * 0.7).map(|p| inward(*p)).fold(f32::MAX, f32::min);
        let skin = if skin == f32::MAX { 0.0 } else { skin.clamp(-0.6, 0.6) };
        for (p, home) in now.iter_mut().zip(&old) {
            let t = across(*p) / d.radius;
            if t >= 1.0 {
                continue;
            }
            let soft = (1.0 - t * t) * (1.0 - t * t);
            let push = d.depth * (1.0 + fold(*home)) * soft - (inward(*p) - skin);
            if push > 0.0 {
                *p += d.way * push;
            }
        }
    }
    let most = (size * SHARE).max(Vec3::splat(0.1)).min(Vec3::splat(DEEPEST));
    for (p, home) in now.iter_mut().zip(&old) {
        *p = *home + (*p - *home).clamp(-most, most);
        p.y = p.y.max(home.y.min(0.12));
    }
    for (corner, p) in mesh.chunks_exact_mut(3).zip(now.chunks_exact(3)) {
        let flat = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        for (v, p) in corner.iter_mut().zip(p) {
            let normal = if flat == Vec3::ZERO { Vec3::new(v[3], v[4], v[5]) } else { flat };
            v[..3].copy_from_slice(&p.to_array());
            v[3..6].copy_from_slice(&normal.to_array());
        }
    }
    mesh
}

/// Cuts long edges near a hit in half until none is left. Whether an edge is cut depends on the edge alone.
fn finer(vertices: &[Vertex], dents: &[Dent]) -> Vec<Vertex> {
    let place = |v: &Vertex| Vec3::new(v[0], v[1], v[2]);
    let too_long = |a: &Vertex, b: &Vertex| {
        let (a, b) = (place(a), place(b));
        let length = a.distance(b);
        let near = |d: &Dent| {
            let along = (b - a) / length;
            let closest = a + along * (d.at - a).dot(along).clamp(0.0, length);
            closest.distance(d.at) < d.radius + 0.5
        };
        if length > LONGEST_EDGE && dents.iter().any(near) { length } else { 0.0 }
    };
    let mut done = Vec::with_capacity(vertices.len() * 2);
    let mut open: Vec<[Vertex; 3]> = vertices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
    while let Some(t) = open.pop() {
        let edge = (0..3).map(|i| (too_long(&t[i], &t[(i + 1) % 3]), i)).max_by(|a, b| a.0.total_cmp(&b.0));
        match edge {
            Some((length, i)) if length > 0.0 => {
                let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
                let middle: Vertex = std::array::from_fn(|k| (a[k] + b[k]) * 0.5);
                open.push([a, middle, c]);
                open.push([middle, b, c]);
            }
            _ => done.extend(t),
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn on_the_real_hatch_only_skin_on_the_struck_half_moves() {
        let file = include_bytes!("../../../assets/cars/mote_hatch.json");
        let mut model: serde_json::Value = serde_json::from_slice(file).unwrap();
        let mesh: Vec<Vertex> = serde_json::from_value(model["vertices"].take()).unwrap();
        let f = crate::facts::of("mote_hatch");
        let centre = Vec3::new(0.0, 0.6, f.middle());
        for side in [Vec3::Z, Vec3::NEG_Z, Vec3::X, Vec3::NEG_X] {
            let (at, way) = face(f, centre + side * f.half());
            let hits = [Dent::from_hit(at, way, 9.0).unwrap()];
            let before = finer(&mesh, &hits);
            let after = dent(&mesh, &hits, f.size);
            let mut deepest = 0.0_f32;
            let point = |v: Vertex| Vec3::new(v[0], v[1], v[2]);
            for (p, q) in before.into_iter().zip(after) {
                let (p, q) = (point(p), point(q));
                if (p - centre).dot(side) < 0.0 {
                    assert_eq!(p, q, "{side:?} also crushed the opposite face");
                }
                deepest = deepest.max((p - q).dot(side));
            }
            assert!(deepest > 0.1, "{side:?}: {deepest}");
        }
    }

    /// A closed box, 2 × 1.4 × 4 m, on the ground.
    fn body() -> Vec<Vertex> {
        let p = |i: usize| [if i & 1 == 0 { -1.0 } else { 1.0 }, if i & 2 == 0 { 0.0 } else { 1.4 }, if i & 4 == 0 { -2.0 } else { 2.0 }];
        let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 4, 6, 2], [1, 3, 7, 5], [2, 6, 7, 3], [0, 1, 5, 4]];
        let corner = |i: usize| -> Vertex { std::array::from_fn(|k| if k < 3 { p(i)[k] } else { 0.0 }) };
        faces.iter().flat_map(|[a, b, c, d]| [*a, *b, *c, *a, *c, *d]).map(corner).collect()
    }

    #[test]
    fn a_hit_presses_the_metal_in_without_tearing_it() {
        let size = Vec3::new(2.0, 1.4, 4.0);
        let whole = body();
        assert_eq!(dent(&whole, &[], size), whole);
        let mut hits = Vec::new();
        add(&mut hits, Dent::from_hit(Vec3::new(0.6, 0.7, 2.0), Vec3::NEG_Z, 11.0).unwrap());
        add(&mut hits, Dent::from_hit(Vec3::new(-1.0, 0.7, -1.0), Vec3::X, 7.0).unwrap());
        assert!(Dent::from_hit(Vec3::ZERO, Vec3::X, 0.8).is_none(), "a touch leaves no mark");
        let after = dent(&whole, &hits, size);
        assert_eq!(after, dent(&whole, &hits, size), "the same every time");
        // Every edge still has its neighbour, running the other way.
        let key = |v: &Vertex| [v[0].to_bits(), v[1].to_bits(), v[2].to_bits()];
        let mut edges: HashMap<_, i32> = HashMap::new();
        for t in after.chunks_exact(3) {
            for i in 0..3 {
                *edges.entry((key(&t[i]), key(&t[(i + 1) % 3]))).or_default() += 1;
            }
        }
        assert!(edges.iter().all(|((a, b), n)| edges.get(&(*b, *a)) == Some(n)), "a crack");
        let front = after.iter().filter(|v| v[2] > 1.0).map(|v| (v[0], v[2])).collect::<Vec<_>>();
        // Off the edges of the box, so that no point of the roof or the sides counts.
        let nose = after.iter().filter(|v| v[2] > 1.0 && (0.3..0.9).contains(&v[0]) && (0.2..1.2).contains(&v[1]));
        let deepest = nose.map(|v| 2.0 - v[2]).fold(0.0, f32::max);
        assert!((0.25..0.75).contains(&deepest), "{deepest}");
        let far = front.iter().filter(|(x, _)| *x < -0.9).map(|(_, z)| *z).fold(0.0, f32::max);
        assert!((far - 2.0).abs() < 1e-3, "the other corner is whole");
        assert!(after.iter().all(|v| v.iter().all(|n| n.is_finite()) && v[1] >= -1e-3));

        let mut hits = Vec::new();
        for i in 0..200 {
            let z = (i % 40) as f32 * 0.1 - 2.0;
            add(&mut hits, Dent::from_hit(Vec3::new(1.0, 0.6, z), Vec3::NEG_X, 9.0).unwrap());
        }
        assert!(hits.len() <= MOST);
        let after = dent(&body(), &hits, Vec3::new(2.0, 1.4, 4.0));
        let side = after.iter().filter(|v| v[0] > 0.0 && (0.2..1.2).contains(&v[1]) && v[2].abs() < 1.9);
        let left = side.map(|v| v[0]).fold(f32::MAX, f32::min);
        assert!((0.28..0.8).contains(&left), "{left}");
    }
}
