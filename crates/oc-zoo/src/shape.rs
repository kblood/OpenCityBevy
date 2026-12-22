//! Boxes and faces as plain numbers. Core turns them into meshes with its one material.

use crate::flat;
use glam::{Mat3, Vec2, Vec3};
use oc_city::collide::{Kind, Obb};
use std::f32::consts::TAU;

/// What a face is made of. Core has a texture for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Plain,
    Wood,
    Stucco,
    Concrete,
    Tiles,
    Asphalt,
    Paving,
    Grass,
    Earth,
    Leaf,
}

// Vertex codes; `src/look.rs` has the whole list.
pub const PLAIN: u8 = 0;
pub const LAMP: u8 = 4;
/// Shines in its own colour, by day and by night.
pub const GLOW: u8 = 13;

/// One box. `yaw` turns it, `pitch` tilts its front (+z before turning) down.
#[derive(Clone, Copy, Debug)]
pub struct Brick {
    pub at: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub colour: u32,
    pub look: Look,
    pub code: u8,
    pub solid: bool,
    /// False for what only stands in the way, such as the inside of a railing.
    pub seen: bool,
    /// Visitors look over it or through it: a rail, or glass.
    pub clear: bool,
}
impl Brick {
    /// By its foot: the middle of its underside.
    pub fn on(foot: Vec3, size: [f32; 3], colour: u32) -> Brick {
        let size = Vec3::from_array(size);
        let at = foot + Vec3::Y * size.y / 2.0;
        Brick { at, size, yaw: 0.0, pitch: 0.0, colour, look: Look::Plain, code: PLAIN, solid: true, seen: true, clear: false }
    }
    pub fn look(self, look: Look) -> Brick {
        Brick { look, ..self }
    }
    pub fn code(self, code: u8) -> Brick {
        Brick { code, ..self }
    }
    pub fn turned(self, yaw: f32) -> Brick {
        Brick { yaw, ..self }
    }
    pub fn tilted(self, pitch: f32) -> Brick {
        Brick { pitch, ..self }
    }
    /// Only to be looked at.
    pub fn airy(self) -> Brick {
        Brick { solid: false, ..self }
    }
    pub fn unseen(self) -> Brick {
        Brick { seen: false, ..self }
    }
    pub fn clear(self) -> Brick {
        Brick { clear: true, ..self }
    }
    pub fn obb(&self) -> Obb {
        Obb::new(self.at, self.size, self.yaw, self.pitch, Kind::Solid)
    }
    pub fn axes(&self) -> Mat3 {
        Mat3::from_rotation_y(self.yaw) * Mat3::from_rotation_x(self.pitch)
    }
}

/// Three or four corners, counter-clockwise from outside.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub corners: [Vec3; 4],
    /// The fourth corner counts.
    pub four: bool,
    pub colour: u32,
    pub look: Look,
    pub code: u8,
}
impl Face {
    pub fn normal(&self) -> Vec3 {
        let [a, b, c, d] = self.corners;
        let n = if self.four { (c - a).cross(d - b) } else { (b - a).cross(c - a) };
        n.normalize_or(Vec3::Y)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub faces: Vec<Face>,
    pub bricks: Vec<Brick>,
}
impl Shape {
    pub fn put(&mut self, b: Brick) {
        self.bricks.push(b);
    }
    pub fn quad(&mut self, corners: [Vec3; 4], colour: u32, look: Look) {
        self.faces.push(Face { corners, four: true, colour, look, code: PLAIN });
    }
    pub fn tri(&mut self, [a, b, c]: [Vec3; 3], colour: u32, look: Look) {
        self.faces.push(Face { corners: [a, b, c, c], four: false, colour, look, code: PLAIN });
    }
    /// A level rectangle, seen from above.
    pub fn floor(&mut self, [x0, z0, x1, z1]: [f32; 4], y: f32, colour: u32, look: Look) {
        self.quad([(x0, z0), (x0, z1), (x1, z1), (x1, z0)].map(|(x, z)| Vec3::new(x, y, z)), colour, look);
    }
    /// A round flat thing, seen from above, whose edge wanders a little.
    pub fn oval(&mut self, middle: Vec3, along: Vec2, radii: Vec2, wander: f32, colour: u32, look: Look) {
        const SIDES: usize = 18;
        let across = crate::left(along);
        let edge = |i: usize| {
            let a = (i % SIDES) as f32 / SIDES as f32 * TAU;
            let r = 1.0 + wander * ((a * 3.0).sin() + 0.6 * (a * 5.0 + 1.0).cos());
            let p = along * a.cos() * radii.x * r + across * a.sin() * radii.y * r;
            middle + Vec3::new(p.x, 0.0, p.y)
        };
        for i in 0..SIDES {
            self.tri([middle, edge(i), edge(i + 1)], colour, look);
        }
    }
    /// A round thing between two radii, with flat sides, open below. `cap` closes it above.
    pub fn cone(&mut self, foot: Vec3, [r0, r1]: [f32; 2], height: f32, sides: usize, (colour, look): (u32, Look), cap: bool) {
        let ring = |r: f32, y: f32, i: usize| {
            let a = (i % sides) as f32 / sides as f32 * TAU + foot.x;
            foot + Vec3::new(a.sin() * r, y, a.cos() * r)
        };
        let top = foot + Vec3::Y * height;
        for i in 0..sides {
            let (a, b, c, d) = (ring(r0, 0.0, i), ring(r0, 0.0, i + 1), ring(r1, height, i + 1), ring(r1, height, i));
            if r1 < 1e-3 {
                self.tri([a, b, top], colour, look);
            } else {
                self.quad([a, b, c, d], colour, look);
            }
            if cap && r1 >= 1e-3 {
                self.tri([top, d, c], colour, look);
            }
        }
    }
    pub fn triangles(&self) -> usize {
        self.faces.iter().map(|f| 1 + f.four as usize).sum::<usize>() + self.bricks.iter().filter(|b| b.seen).count() * 12
    }
    /// The least and the greatest corner, seen from above.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let corners = self.faces.iter().flat_map(|f| f.corners.map(|c| (flat(c), 0.0)));
        let bricks = self.bricks.iter().filter(|b| b.seen).map(|b| (flat(b.at), flat(b.size).length() / 2.0));
        corners.chain(bricks).fold((Vec2::MAX, Vec2::MIN), |(l, h), (p, r)| (l.min(p - r), h.max(p + r)))
    }
}

/// `part` of the way from one colour to another.
pub fn mix(from: u32, to: u32, part: f32) -> u32 {
    let part = part.clamp(0.0, 1.0);
    [16, 8, 0].into_iter().fold(0, |out, shift| {
        let (a, b) = ((from >> shift & 255) as f32, (to >> shift & 255) as f32);
        out | ((a + (b - a) * part).round() as u32) << shift
    })
}
/// A colour a little lighter or darker; 1 leaves it.
pub fn shade(colour: u32, by: f32) -> u32 {
    if by < 1.0 { mix(0, colour, by) } else { mix(colour, 0xffffff, (by - 1.0) * 0.8) }
}
