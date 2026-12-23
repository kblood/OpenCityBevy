//! A small modelling kit: tubes, blocks and plates that hang on one or two bones, and the finished shape.

use crate::{
    eyes::{self, EYE},
    rig::BONES,
};
use glam::{Affine3A, Quat, Vec2, Vec3, Vec3A};
use std::collections::HashMap;

/// Which bones carry a point: `w` is the second one's share.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub a: u8,
    pub b: u8,
    pub w: f32,
}

impl Skin {
    pub fn on(bone: usize) -> Skin {
        Skin { a: bone as u8, b: bone as u8, w: 0.0 }
    }
    pub fn between(a: usize, b: usize, w: f32) -> Skin {
        if w >= 0.999 { Skin::on(b) } else { Skin { a: a as u8, b: b as u8, w: w.max(0.0) } }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Vert {
    pub at: Vec3A,
    pub normal: Vec3A,
    pub skin: Skin,
    pub colour: [u8; 4],
}

/// A finished shape in the rest pose.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub verts: Vec<Vert>,
    pub faces: Vec<[u16; 3]>,
    /// The corners of eyes: which vertex, and where on the eye it is. See [`crate::eyes`].
    pub eyes: Vec<(u16, [f32; 2])>,
}

impl Shape {
    /// The same without the faces that hang on this bone, even by one corner.
    pub fn without(&self, bone: usize) -> Shape {
        let on = |i: u16| {
            let Skin { a, b, w } = self.verts[usize::from(i)].skin;
            usize::from(if w < 0.5 { a } else { b }) == bone
        };
        let faces: Vec<[u16; 3]> = self.faces.iter().filter(|f| !f.iter().any(|i| on(*i))).copied().collect();
        let mut place = vec![u16::MAX; self.verts.len()];
        let mut verts = Vec::new();
        let faces = faces.into_iter().map(|f| {
            f.map(|i| {
                let to = &mut place[usize::from(i)];
                if *to == u16::MAX {
                    *to = verts.len() as u16;
                    verts.push(self.verts[usize::from(i)]);
                }
                *to
            })
        });
        let faces = faces.collect();
        let eyes = self.eyes.iter().map(|e| (place[usize::from(e.0)], e.1)).filter(|e| e.0 != u16::MAX).collect();
        Shape { verts, faces, eyes }
    }

    /// Takes over all of another one that has no eyes.
    pub fn join(&mut self, other: &Shape) {
        let first = self.verts.len() as u16;
        self.verts.extend(&other.verts);
        self.faces.extend(other.faces.iter().map(|f| f.map(|i| first + i)));
    }
}

/// One slice of a tube: its middle, half width and half depth, and how it hangs on the bones.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub at: Vec3,
    pub half: Vec2,
    pub skin: Hang,
}
#[derive(Clone, Copy, Debug)]
pub enum Hang {
    On(Skin),
    /// Cloth over both legs: each corner goes this much with the nearer bone of the two.
    Over([usize; 3], f32),
}

impl Ring {
    pub fn new(at: Vec3, x: f32, z: f32, skin: Skin) -> Ring {
        Ring { at, half: Vec2::new(x, z), skin: Hang::On(skin) }
    }
}

struct Corner {
    at: Vec3,
    skin: Skin,
}
struct Face {
    at: [u32; 3],
    colour: [u8; 3],
    soft: bool,
}

pub fn rgb(hex: u32) -> [u8; 3] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8]
}

/// A colour made darker or lighter.
pub fn shade(hex: u32, by: f32) -> u32 {
    let [r, g, b] = rgb(hex).map(|c| (c as f32 * by).clamp(0.0, 255.0) as u32);
    r << 16 | g << 8 | b
}

/// Faces of a block, to leave out those nobody sees.
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const TOP: u8 = 4;
pub const UNDER: u8 = 8;
pub const FRONT: u8 = 16;
pub const BACK: u8 = 32;
pub const ALL: u8 = 63;

#[derive(Default)]
pub struct Sculpt {
    corners: Vec<Corner>,
    faces: Vec<Face>,
    /// The first of the four corners of each eye, and the colour of its iris.
    eyes: Vec<(u32, usize)>,
}

impl Sculpt {
    fn corner(&mut self, at: Vec3, skin: Skin) -> u32 {
        self.corners.push(Corner { at, skin });
        self.corners.len() as u32 - 1
    }

    fn quad(&mut self, c: [u32; 4], colour: [u8; 3], soft: bool) {
        self.faces.push(Face { at: [c[0], c[1], c[2]], colour, soft });
        self.faces.push(Face { at: [c[0], c[2], c[3]], colour, soft });
    }

    /// A tube through the rings, from low to high or from high to low. Side 0 looks forward, the sides then go round over the
    /// left. `paint` gives the colour of a stretch and side, or nothing to leave a hole. `boxy` below 1 squares the corners.
    pub fn tube(&mut self, rings: &[Ring], sides: usize, boxy: f32, paint: impl Fn(usize, usize) -> Option<u32>) {
        let ring = |s: &mut Sculpt, r: &Ring| -> Vec<u32> {
            (0..sides)
                .map(|k| {
                    let (x, z) = ((k as f32 - 0.5) / sides as f32 * std::f32::consts::TAU).sin_cos();
                    let full = |v: f32| v.signum() * v.abs().powf(boxy);
                    let x = full(x) * r.half.x;
                    let skin = match r.skin {
                        Hang::On(skin) => skin,
                        Hang::Over([middle, left, right], w) => {
                            Skin::between(middle, if x > 0.0 { left } else { right }, w * (x.abs() / r.half.x.max(0.01)).min(1.0))
                        }
                    };
                    s.corner(r.at + Vec3::new(x, 0.0, full(z) * r.half.y), skin)
                })
                .collect()
        };
        let down = rings[0].at.y > rings[rings.len() - 1].at.y;
        let mut last = ring(self, &rings[0]);
        for (i, r) in rings.iter().enumerate().skip(1) {
            let next = ring(self, r);
            let (low, high) = if down { (&next, &last) } else { (&last, &next) };
            for k in 0..sides {
                let j = (k + 1) % sides;
                if let Some(colour) = paint(i - 1, k) {
                    self.quad([low[k], low[j], high[j], high[k]], rgb(colour), true);
                }
            }
            last = next;
        }
    }

    /// Closes a tube with a flat lid, `up` or down.
    pub fn lid(&mut self, r: &Ring, sides: usize, boxy: f32, up: bool, colour: u32) {
        let at: Vec<u32> = {
            let first = self.corners.len() as u32;
            self.tube(&[*r, Ring { at: r.at + Vec3::Y * 1e-4, ..*r }], sides, boxy, |_, _| None);
            (first..first + sides as u32).collect()
        };
        for k in 1..sides - 1 {
            let c = if up { [at[0], at[k], at[k + 1]] } else { [at[0], at[k + 1], at[k]] };
            self.faces.push(Face { at: c, colour: rgb(colour), soft: false });
        }
    }

    /// A block that may narrow: `low` and `high` are its sizes (left to right, back to front) at the foot and `up` over it.
    pub fn block(&mut self, foot: Vec3, low: Vec2, high: Vec2, up: f32, shift: f32, turn: Quat, skin: Skin, faces: u8, colour: u32) {
        let at = |s: Vec2, y: f32, dz: f32, x: f32, z: f32| foot + turn * Vec3::new(x * s.x / 2.0, y, z * s.y / 2.0 + dz);
        let p = |high_end: bool, x: f32, z: f32| if high_end { at(high, up, shift, x, z) } else { at(low, 0.0, 0.0, x, z) };
        for (bit, c) in [
            (LEFT, [p(false, 1., 1.), p(false, 1., -1.), p(true, 1., -1.), p(true, 1., 1.)]),
            (RIGHT, [p(false, -1., -1.), p(false, -1., 1.), p(true, -1., 1.), p(true, -1., -1.)]),
            (TOP, [p(true, -1., 1.), p(true, 1., 1.), p(true, 1., -1.), p(true, -1., -1.)]),
            (UNDER, [p(false, -1., -1.), p(false, 1., -1.), p(false, 1., 1.), p(false, -1., 1.)]),
            (FRONT, [p(false, -1., 1.), p(false, 1., 1.), p(true, 1., 1.), p(true, -1., 1.)]),
            (BACK, [p(false, 1., -1.), p(false, -1., -1.), p(true, -1., -1.), p(true, 1., -1.)]),
        ] {
            if faces & bit != 0 {
                let c = c.map(|at| self.corner(at, skin));
                self.quad(c, rgb(colour), false);
            }
        }
    }

    /// A plain box by its middle and size.
    pub fn cube(&mut self, middle: Vec3, size: Vec3, skin: Skin, colour: u32) {
        let s = Vec2::new(size.x, size.z);
        self.block(middle - Vec3::Y * (size.y / 2.0), s, s, size.y, 0.0, Quat::IDENTITY, skin, ALL, colour);
    }

    /// Flat triangles between points, each against the clock as seen from outside.
    pub fn facets(&mut self, at: &[Vec3], faces: impl IntoIterator<Item = ([usize; 3], u32)>, skin: Skin) {
        let first = self.corners.len() as u32;
        self.corners.extend(at.iter().map(|&at| Corner { at, skin }));
        let face = |(c, colour): ([usize; 3], u32)| Face { at: c.map(|i| first + i as u32), colour: rgb(colour), soft: false };
        self.faces.extend(faces.into_iter().map(face));
    }

    /// A flat rectangle seen from the side `right` x `up` points to.
    pub fn plate(&mut self, middle: Vec3, right: Vec3, up: Vec3, skin: Skin, colour: u32) {
        let c = [middle - right - up, middle + right - up, middle + right + up, middle - right + up].map(|at| self.corner(at, skin));
        self.quad(c, rgb(colour), false);
    }

    /// An eye that looks forward, `size` times as large as they are; the colours are of its lid and one of [`eyes::IRISES`].
    pub fn eye(&mut self, middle: Vec3, size: f32, skin: Skin, lid: u32, iris: usize) {
        self.eyes.push((self.corners.len() as u32, iris));
        self.plate(middle, Vec3::X * eyes::HALF.x * size, Vec3::Y * eyes::HALF.y * size, skin, lid);
    }

    pub fn finish(self) -> Shape {
        let normal = |f: &Face| {
            let [a, b, c] = f.at.map(|i| self.corners[i as usize].at);
            (b - a).cross(c - a)
        };
        // Soft corners take the mean of their faces, larger faces counting more.
        let mut sums = vec![Vec3::ZERO; self.corners.len()];
        for f in self.faces.iter().filter(|f| f.soft) {
            let n = normal(f);
            f.at.iter().for_each(|&i| sums[i as usize] += n);
        }
        let mut known: HashMap<(u32, [u8; 3], [i8; 3]), u16> = HashMap::new();
        let mut shape = Shape::default();
        for f in &self.faces {
            let flat = normal(f);
            if flat.length_squared() < 1e-14 {
                continue;
            }
            let face = f.at.map(|i| {
                let n = if f.soft { sums[i as usize] } else { flat }.normalize_or(Vec3::Y);
                let q = (n * 127.0).round();
                *known.entry((i, f.colour, [q.x as i8, q.y as i8, q.z as i8])).or_insert_with(|| {
                    let c = &self.corners[i as usize];
                    let [r, g, b] = f.colour;
                    let new = shape.verts.len() as u16;
                    let eye = self.eyes.iter().find(|e| (e.0..e.0 + 4).contains(&i));
                    if let Some(&(first, iris)) = eye {
                        let [x, y] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]][(i - first) as usize];
                        shape.eyes.push((new, [x + 4.0 * iris as f32, y]));
                    }
                    let code = if eye.is_some() { EYE } else { 0 };
                    shape.verts.push(Vert { at: c.at.into(), normal: n.into(), skin: c.skin, colour: [r, g, b, code] });
                    new
                })
            });
            shape.faces.push(face);
        }
        shape
    }
}

/// Everything to draw, in the vertex format of the game's one material.
#[derive(Clone, Debug, Default)]
pub struct Batch {
    pub positions: Vec<[f32; 3]>,
    /// The fourth number is the texture layer; people use the plain one, 0.
    pub normals: Vec<[i8; 4]>,
    pub uvs: Vec<[f32; 2]>,
    /// The fourth number is the vertex code.
    pub colours: Vec<[u8; 4]>,
    pub indices: Vec<u32>,
}

/// The material's code for a contact shadow.
const BLOB: u8 = 7;

fn packed(n: Vec3A) -> [i8; 4] {
    let n = n * 127.0;
    [n.x as i8, n.y as i8, n.z as i8, 0]
}

impl Batch {
    pub fn with_room(verts: usize) -> Batch {
        Batch {
            positions: Vec::with_capacity(verts),
            normals: Vec::with_capacity(verts),
            uvs: Vec::with_capacity(verts),
            colours: Vec::with_capacity(verts),
            indices: Vec::with_capacity(verts * 2),
        }
    }

    /// The number of the first new vertex, and the places and normals still to fill in for this shape.
    fn room(&mut self, shape: &Shape) -> (u32, &mut [[f32; 3]], &mut [[i8; 4]]) {
        let first = self.positions.len();
        let all = first + shape.verts.len();
        self.positions.resize(all, [0.0; 3]);
        self.normals.resize(all, [0; 4]);
        self.uvs.resize(all, [0.0; 2]);
        self.colours.extend(shape.verts.iter().map(|v| v.colour));
        (first as u32, &mut self.positions[first..], &mut self.normals[first..])
    }

    /// Draws a shape by its bones' skin transforms (from the rest pose to the world).
    pub fn skinned(&mut self, shape: &Shape, bones: &[Affine3A; BONES]) {
        let (first, ats, normals) = self.room(shape);
        for ((v, to), to_n) in shape.verts.iter().zip(ats).zip(normals) {
            let (a, b) = (&bones[v.skin.a as usize], &bones[v.skin.b as usize]);
            let (mut at, mut n) = (a.transform_point3a(v.at), a.matrix3 * v.normal);
            if v.skin.w > 0.0 {
                at = at.lerp(b.transform_point3a(v.at), v.skin.w);
                n = n.lerp(b.matrix3 * v.normal, v.skin.w).normalize_or_zero();
            }
            (*to, *to_n) = (at.to_array(), packed(n));
        }
        self.indices.extend(shape.faces.iter().flatten().map(|&i| first + u32::from(i)));
    }

    /// Draws a stiff thing.
    pub fn stiff(&mut self, shape: &Shape, place: &Affine3A) {
        let (first, ats, normals) = self.room(shape);
        for ((v, to), to_n) in shape.verts.iter().zip(ats).zip(normals) {
            (*to, *to_n) = (place.transform_point3a(v.at).to_array(), packed((place.matrix3 * v.normal).normalize_or_zero()));
        }
        self.indices.extend(shape.faces.iter().flatten().map(|&i| first + u32::from(i)));
    }

    /// A contact shadow on the ground: half sizes along `ahead` and across it.
    pub fn blob(&mut self, at: Vec3, ahead: Vec2, half: Vec2) {
        let first = self.positions.len() as u32;
        let (z, x) = (Vec3::new(ahead.x, 0.0, ahead.y) * half.y, Vec3::new(ahead.y, 0.0, -ahead.x) * half.x);
        for (u, v) in [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)] {
            let p = at + x * (u * 2.0 - 1.0) + z * (v * 2.0 - 1.0);
            self.positions.push(p.to_array());
            self.normals.push([0, 127, 0, 0]);
            self.uvs.push([u, v]);
            self.colours.push([0, 0, 0, BLOB]);
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }
}
