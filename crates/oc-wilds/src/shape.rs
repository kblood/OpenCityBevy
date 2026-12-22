//! Boxes and faces as plain numbers. Core turns them into meshes with its one material.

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
    Masonry,
    Sheet,
    Tiles,
    Asphalt,
    Paving,
    Grass,
    Earth,
    Leaf,
}

// Vertex codes; `src/look.rs` has the whole list.
pub const PLAIN: u8 = 0;
pub const LIT: u8 = 1;
pub const DARK_GLASS: u8 = 2;
pub const LAMP: u8 = 4;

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
}
impl Brick {
    /// By its foot: the middle of its underside.
    pub fn on(foot: Vec3, size: [f32; 3], colour: u32) -> Brick {
        let size = Vec3::from_array(size);
        let at = foot + Vec3::Y * size.y / 2.0;
        Brick { at, size, yaw: 0.0, pitch: 0.0, colour, look: Look::Plain, code: PLAIN, solid: true, seen: true }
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
    /// Only to be looked at: paint, windows, what is out of reach.
    pub fn airy(self) -> Brick {
        Brick { solid: false, ..self }
    }
    pub fn unseen(self) -> Brick {
        Brick { seen: false, ..self }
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
        // The diagonals of a quad see both of its halves.
        let n = if self.four { (c - a).cross(d - b) } else { (b - a).cross(c - a) };
        n.normalize_or(Vec3::Y)
    }
    pub fn triangles(&self) -> usize {
        1 + self.four as usize
    }
}

#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub faces: Vec<Face>,
    pub bricks: Vec<Brick>,
}
impl Shape {
    pub fn quad(&mut self, corners: [Vec3; 4], colour: u32, look: Look) {
        self.faces.push(Face { corners, four: true, colour, look, code: PLAIN });
    }
    pub fn tri(&mut self, [a, b, c]: [Vec3; 3], colour: u32, look: Look) {
        self.faces.push(Face { corners: [a, b, c, c], four: false, colour, look, code: PLAIN });
    }
    /// A thin thing, seen from both sides.
    pub fn leaf(&mut self, [a, b, c]: [Vec3; 3], colour: u32) {
        self.tri([a, b, c], colour, Look::Leaf);
        self.tri([a, c, b], colour, Look::Leaf);
    }
    /// A round thing between two radii, with flat sides, open below. `cap` closes it above.
    pub fn cone(&mut self, foot: Vec3, [r0, r1]: [f32; 2], height: f32, sides: usize, (colour, look, code): (u32, Look, u8), cap: bool) {
        let ring = |r: f32, y: f32, i: usize| {
            let a = (i % sides) as f32 / sides as f32 * TAU;
            foot + Vec3::new(a.sin() * r, y, a.cos() * r)
        };
        let from = self.faces.len();
        let top = foot + Vec3::Y * height;
        for i in 0..sides {
            let (a, b, c, d) = (ring(r0, 0.0, i), ring(r0, 0.0, i + 1), ring(r1, height, i + 1), ring(r1, height, i));
            if r1 < 1e-3 {
                self.tri([a, b, top], colour, look);
            } else if r0 < 1e-3 {
                self.tri([foot, c, d], colour, look);
            } else {
                self.quad([a, b, c, d], colour, look);
            }
            if cap && r1 >= 1e-3 {
                self.tri([top, d, c], colour, look);
            }
        }
        self.faces[from..].iter_mut().for_each(|f| f.code = code);
    }
    /// Closes the gap below an edge that runs from `a` to `b` with the outside on its right hand, as seen from above.
    pub fn skirt(&mut self, a: Vec3, b: Vec3, depth: f32, colour: u32, look: Look) {
        let down = Vec3::Y * depth;
        self.quad([a - down, b - down, b, a], colour, look);
    }
    pub fn triangles(&self) -> usize {
        self.faces.iter().map(Face::triangles).sum::<usize>() + self.bricks.iter().filter(|b| b.seen).count() * 12
    }
    /// The least and the greatest corner, seen from above.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let corners = self.faces.iter().flat_map(|f| f.corners.map(|c| (crate::flat(c), 0.0)));
        let bricks = self.bricks.iter().filter(|b| b.seen).map(|b| (crate::flat(b.at), b.size.length() / 2.0));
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
