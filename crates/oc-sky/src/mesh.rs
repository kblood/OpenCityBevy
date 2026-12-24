//! Plain triangles for this crate's shader (`assets/sky/sky.wesl`), in the vertex layout of the game's other material.

use glam::{Vec2, Vec3};

/// What a face is; the shader has the same list.
pub mod code {
    /// Painted, lit like the city.
    pub const LIT: u8 = 0;
    /// A lettered board from the atlas. By night its letters glow while the shop is open (`extra` = opening-hours group).
    pub const SIGN: u8 = 1;
    /// Added to the `extra` of a sign whose letters take the colour of its paint while it is lit.
    pub const TURNS: u8 = 8;
    /// A traffic sign from the atlas with cut-out corners.
    pub const CUT: u8 = 2;
    /// A sprite that shines. `extra` is how solid it is, 0 to 127; the dither thins it.
    pub const GLOW: u8 = 3;
    /// A sprite lit by the sky: smoke, dust, splashes.
    pub const PUFF: u8 = 4;
    pub const DOME: u8 = 5;
    /// A rain streak; the vertex shader moves it.
    pub const RAIN: u8 = 6;
    /// Far buildings that stay as shapes in the haze.
    pub const FAR: u8 = 7;
    /// A mark on the ground: skids, scorches.
    pub const MARK: u8 = 8;
    /// Like GLOW, but only as bright as the street lamps are on.
    pub const NIGHT: u8 = 9;
    /// A bird; the vertex shader flies it.
    pub const BIRD: u8 = 10;
    /// The streak of a lamp or a sign on wet ground or on the sea; the vertex shader lays it between its foot and the eye.
    pub const MIRROR: u8 = 11;
    /// Breath in the cold: a sprite a little brighter than snow under the same sky, so that it is seen before it.
    pub const MIST: u8 = 12;

    /// These let through what lies behind them: the card blends them where it may, and else a share of their pixels is left out.
    pub const SHEER: [u8; 6] = [GLOW, PUFF, MARK, NIGHT, MIRROR, MIST];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    pub colour: [u8; 3],
    pub code: u8,
    pub extra: u8,
}
impl Paint {
    pub fn new(hex: u32, code: u8) -> Paint {
        Paint { colour: rgb(hex), code, extra: 127 }
    }
    pub fn extra(self, extra: u8) -> Paint {
        Paint { extra, ..self }
    }
    pub fn solid(self, part: f32) -> Paint {
        self.extra((part.clamp(0.0, 1.0) * 127.0 + 0.5) as u8)
    }
}
pub fn rgb(hex: u32) -> [u8; 3] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8]
}

/// The left, top, right and bottom edge of a picture in the atlas.
pub type Uv = [f32; 4];

#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub at: Vec<[f32; 3]>,
    /// The normal, and `extra`.
    pub normal: Vec<[i8; 4]>,
    pub uv: Vec<[f32; 2]>,
    /// The colour, and the code.
    pub colour: Vec<[u8; 4]>,
    pub index: Vec<u32>,
    /// It is blended: what lies over something else hides a share of that, and does not fall on the same pixels.
    pub soft: bool,
}

impl Shape {
    pub fn clear(&mut self) {
        self.at.clear();
        self.normal.clear();
        self.uv.clear();
        self.colour.clear();
        self.index.clear();
    }
    pub fn quads(&self) -> usize {
        self.index.len() / 6
    }
    /// Takes another shape in.
    pub fn add(&mut self, other: Shape) {
        let first = self.at.len() as u32;
        self.index.extend(other.index.iter().map(|i| i + first));
        self.at.extend(other.at);
        self.normal.extend(other.normal);
        self.uv.extend(other.uv);
        self.colour.extend(other.colour);
    }
    /// Keeps only the first so many.
    pub fn cut(&mut self, quads: usize) {
        self.index.truncate(quads * 6);
        self.at.truncate(quads * 4);
        self.normal.truncate(quads * 4);
        self.uv.truncate(quads * 4);
        self.colour.truncate(quads * 4);
    }
    /// Takes out the quads of [`code::SHEER`]; what is solid stays.
    pub fn take_sheer(&mut self) -> Shape {
        let all = std::mem::take(self);
        let mut sheer = Shape::default();
        for (i, colour) in all.colour.iter().enumerate() {
            let to = if code::SHEER.contains(&colour[3]) { &mut sheer } else { &mut *self };
            if i % 4 == 0 {
                let first = to.at.len() as u32;
                to.index.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
            }
            to.at.push(all.at[i]);
            to.normal.push(all.normal[i]);
            to.uv.push(all.uv[i]);
            to.colour.push(*colour);
        }
        sheer
    }
    /// The farthest first, and marks on the ground before all else, for what is blended goes over what was drawn before it.
    /// `order` is only there to be used again.
    pub fn sort(&mut self, eye: Vec3, order: &mut Vec<(f32, u32)>) {
        order.clear();
        order.extend(self.at.chunks_exact(4).zip(self.colour.chunks_exact(4)).zip(0..).map(|((at, colour), quad)| {
            let middle = Vec3::from(at[0]).midpoint(Vec3::from(at[2]));
            (if colour[0][3] == code::MARK { f32::INFINITY } else { middle.distance_squared(eye) }, quad)
        }));
        order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        self.index.clear();
        self.index.extend(order.iter().flat_map(|(_, quad)| [0, 1, 2, 0, 2, 3].map(|k| quad * 4 + k)));
    }
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let all = || self.at.iter().map(|p| Vec3::from(*p));
        (all().fold(Vec3::INFINITY, Vec3::min), all().fold(Vec3::NEG_INFINITY, Vec3::max))
    }

    fn corner(&mut self, p: Vec3, n: [i8; 3], uv: [f32; 2], paint: Paint) {
        self.at.push(p.to_array());
        self.normal.push([n[0], n[1], n[2], paint.extra as i8]);
        self.uv.push(uv);
        self.colour.push([paint.colour[0], paint.colour[1], paint.colour[2], paint.code]);
    }

    /// Lower left, lower right, upper right, upper left, seen from the front.
    pub fn quad(&mut self, corners: [Vec3; 4], normal: Vec3, [u0, v0, u1, v1]: Uv, paint: Paint) {
        let i = self.at.len() as u32;
        let n = (normal * 127.0).round();
        for (p, uv) in corners.into_iter().zip([[u0, v1], [u1, v1], [u1, v0], [u0, v0]]) {
            self.corner(p, [n.x as i8, n.y as i8, n.z as i8], uv, paint);
        }
        self.index.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    /// What wet ground at `foot` mirrors of something bright `high` metres over it that is `half` wide to each side and is seen from
    /// where it `faces`. On water, `faces` is up.
    pub fn streak(&mut self, foot: Vec3, faces: Vec3, half: f32, high: f32, colour: [u8; 3]) {
        if high > 0.05 {
            self.quad([foot; 4], faces, [-half, -high, half, high], Paint { colour, code: code::MIRROR, extra: 127 });
        }
    }

    /// An upright board: its middle, the way it faces (yaw) and its size.
    pub fn board(&mut self, middle: Vec3, yaw: f32, size: Vec2, uv: Uv, paint: Paint) {
        let (sin, cos) = yaw.sin_cos();
        let (right, up) = (Vec3::new(cos, 0.0, -sin) * size.x / 2.0, Vec3::Y * size.y / 2.0);
        self.quad(
            [middle - right - up, middle + right - up, middle + right + up, middle - right + up],
            Vec3::new(sin, 0.0, cos),
            uv,
            paint,
        );
    }

    /// A box turned by `yaw`; `size` is width, height and depth. `faces`: 1 front, 2 back, 4 right, 8 left, 16 top, 32 bottom.
    pub fn block(&mut self, middle: Vec3, yaw: f32, size: Vec3, faces: u8, paint: Paint) {
        let (sin, cos) = yaw.sin_cos();
        let (x, y, z) = (Vec3::new(cos, 0.0, -sin), Vec3::Y, Vec3::new(sin, 0.0, cos));
        let h = size / 2.0;
        for (bit, n, r, u, hn, hr, hu) in [
            (1, z, x, y, h.z, h.x, h.y),
            (2, -z, -x, y, h.z, h.x, h.y),
            (4, x, -z, y, h.x, h.z, h.y),
            (8, -x, z, y, h.x, h.z, h.y),
            (16, y, x, -z, h.y, h.x, h.z),
            (32, -y, x, z, h.y, h.x, h.z),
        ] {
            if faces & bit != 0 {
                let (on, r, u) = (middle + n * hn, r * hr, u * hu);
                self.quad([on - r - u, on + r - u, on + r + u, on - r + u], n, [0.0; 4], paint);
            }
        }
    }

    /// An upright five-sided post.
    pub fn post(&mut self, foot: Vec3, radius: f32, height: f32, paint: Paint) {
        let ring = |i: usize| {
            let a = i as f32 / 5.0 * std::f32::consts::TAU;
            Vec3::new(a.sin(), 0.0, a.cos())
        };
        for i in 0..5 {
            let (a, b) = (ring(i), ring(i + 1));
            let up = Vec3::Y * height;
            self.quad(
                [foot + a * radius, foot + b * radius, foot + b * radius + up, foot + a * radius + up],
                (a + b).normalize(),
                [0.0; 4],
                paint,
            );
        }
    }

    /// A sprite that faces the camera, whose axes are `right` and `up`.
    pub fn sprite(&mut self, middle: Vec3, right: Vec3, up: Vec3, uv: Uv, paint: Paint) {
        let normal = right.cross(up).normalize_or(Vec3::Y);
        self.quad([middle - right - up, middle + right - up, middle + right + up, middle - right + up], normal, uv, paint);
    }
}

/// The way a yaw faces.
pub fn facing(yaw: f32) -> Vec3 {
    Vec3::new(yaw.sin(), 0.0, yaw.cos())
}

/// Shapes by squares of the ground, so that each is drawn only when it is near and in sight.
#[derive(Clone, Debug, Default)]
pub struct Patches(pub std::collections::BTreeMap<(i32, i32), Shape>);
impl Patches {
    pub const SIZE: f32 = 160.0;
    pub fn at(&mut self, p: Vec3) -> &mut Shape {
        self.0.entry(((p.x / Patches::SIZE).floor() as i32, (p.z / Patches::SIZE).floor() as i32)).or_default()
    }
}
