//! Boxes and faces as plain numbers. Core turns them into solids and into meshes with its one material.

use glam::{Mat3, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// What a face is made of. Core has a texture for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Plain,
    Boards,
    Stucco,
    Concrete,
    Masonry,
    Sheet,
    Tiles,
    Asphalt,
    Grass,
    Earth,
    Leaf,
    Bark,
}

// Vertex codes of the game's material.
pub const PLAIN: u8 = 0;
/// A window that is lit at night.
pub const LIT: u8 = 1;
pub const DARK_GLASS: u8 = 2;
/// Shines at night.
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
    /// False for what only stands in the way, such as the inside of a fence.
    pub seen: bool,
}
impl Brick {
    /// By its foot: the middle of its underside.
    pub fn on(foot: Vec3, size: [f32; 3], colour: u32) -> Brick {
        let size = Vec3::from_array(size);
        let at = foot + Vec3::Y * size.y / 2.0;
        Brick { at, size, yaw: 0.0, pitch: 0.0, colour, look: Look::Plain, code: PLAIN, solid: true, seen: true }
    }
    /// Between two heights over a rectangle of the ground.
    pub fn over(low: Vec2, high: Vec2, [from, to]: [f32; 2], colour: u32) -> Brick {
        let (middle, size) = ((low + high) / 2.0, high - low);
        Brick::on(Vec3::new(middle.x, from, middle.y), [size.x, to - from, size.y], colour)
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
    pub fn add(&mut self, brick: Brick) {
        self.bricks.push(brick);
    }
    pub fn quad(&mut self, corners: [Vec3; 4], colour: u32, look: Look) {
        self.faces.push(Face { corners, four: true, colour, look, code: PLAIN });
    }
    pub fn tri(&mut self, [a, b, c]: [Vec3; 3], colour: u32, look: Look) {
        self.faces.push(Face { corners: [a, b, c, c], four: false, colour, look, code: PLAIN });
    }
    /// A thin upright thing, seen from both sides: from `a` to `b` on the ground, with a height at each end.
    pub fn sheet(&mut self, a: Vec3, b: Vec3, up: [f32; 2], colour: u32, look: Look) {
        let (ta, tb) = (a + Vec3::Y * up[0], b + Vec3::Y * up[1]);
        self.quad([a, b, tb, ta], colour, look);
        self.quad([b, a, ta, tb], colour, look);
    }
    /// Level ground with an edge that goes down to the meadow round it.
    pub fn ground(&mut self, low: Vec2, high: Vec2, y: f32, colour: u32, look: Look) {
        let c = [low, Vec2::new(low.x, high.y), high, Vec2::new(high.x, low.y)].map(|p| Vec3::new(p.x, y, p.y));
        self.quad(c, colour, look);
        for i in 0..4 {
            // From outside the next corner is on the left hand.
            let (a, b, down) = (c[i], c[(i + 1) % 4], Vec3::Y * (y + 0.14));
            self.quad([a, a - down, b - down, b], colour, look);
        }
    }
    /// A round thing between two radii, with flat sides, open below. `cap` closes it above. `flat` squeezes it along z.
    pub fn cone(&mut self, foot: Vec3, [r0, r1]: [f32; 2], height: f32, sides: usize, (colour, look): (u32, Look), cap: bool, flat: f32) {
        let ring = |r: f32, y: f32, i: usize| {
            let a = (i % sides) as f32 / sides as f32 * TAU;
            foot + Vec3::new(a.sin() * r, y, a.cos() * r * flat)
        };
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
    }
    pub fn triangles(&self) -> usize {
        self.faces.iter().map(|f| 1 + usize::from(f.four)).sum::<usize>() + self.bricks.iter().filter(|b| b.seen).count() * 12
    }
    /// The least and the greatest corner, seen from above.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let flat = crate::beast::flat;
        let corners = self.faces.iter().flat_map(|f| f.corners.map(|c| (flat(c), Vec2::ZERO)));
        let bricks = self.bricks.iter().filter(|b| b.seen).map(|b| {
            let (axes, half) = (b.axes(), b.size / 2.0);
            (flat(b.at), flat(axes.x_axis.abs() * half.x + axes.y_axis.abs() * half.y + axes.z_axis.abs() * half.z))
        });
        corners.chain(bricks).fold((Vec2::MAX, Vec2::MIN), |(l, h), (p, r)| (l.min(p - r), h.max(p + r)))
    }

    // ---- what a farm is made of -----------------------------------------------------------------------------------------

    /// A straight wall along an axis from `a` to `b`, with gaps: from where to where along it, and from which height to which it
    /// is open.
    pub fn wall(&mut self, a: Vec2, b: Vec2, [low, high]: [f32; 2], thick: f32, (colour, look): (u32, Look), gaps: &[[f32; 4]]) {
        let long = a.distance(b);
        let way = (b - a) / long;
        let side = Vec2::new(way.y, way.x).abs() * thick / 2.0;
        let mut put = |from: f32, to: f32, y: [f32; 2]| {
            if to - from > 0.01 && y[1] - y[0] > 0.01 {
                let (p, q) = (a + way * from, a + way * to);
                self.add(Brick::over(p.min(q) - side, p.max(q) + side, y, colour).look(look));
            }
        };
        let mut gone = 0.0;
        for [from, to, sill, top] in gaps {
            put(gone, *from, [low, high]);
            put(*from, *to, [low, *sill]);
            put(*from, *to, [*top, high]);
            gone = *to;
        }
        put(gone, long, [low, high]);
    }

    /// A roof with two sides over a rectangle; the ridge runs along the longer one. The ends are closed with `gable`.
    pub fn gable(&mut self, low: Vec2, high: Vec2, eaves: f32, rise: f32, over: f32, roof: (u32, Look), gable: (u32, Look)) {
        let (middle, half) = ((low + high) / 2.0, (high - low) / 2.0);
        let along_x = half.x >= half.y;
        let (long, wide) = if along_x { (half.x, half.y) } else { (half.y, half.x) };
        let pitch = rise.atan2(wide);
        // A little past the eaves.
        let slope = (wide.hypot(rise) + over) * 1.0;
        for side in [0.0, PI] {
            let yaw = side + if along_x { 0.0 } else { PI / 2.0 };
            let out = Vec2::new(yaw.sin(), yaw.cos()) * (pitch.cos() * slope / 2.0);
            let y = eaves + rise - pitch.sin() * slope / 2.0 + 0.09;
            let at = Vec3::new(middle.x + out.x, y, middle.y + out.y);
            let b = Brick::on(at, [(long + over) * 2.0, 0.18, slope], roof.0).look(roof.1).turned(yaw).tilted(pitch);
            self.add(Brick { at, ..b });
        }
        let (x, z) = if along_x { (Vec3::X * half.x, Vec3::Z * half.y) } else { (Vec3::Z * half.y, Vec3::X * half.x) };
        let (foot, top) = (Vec3::new(middle.x, eaves, middle.y), Vec3::new(middle.x, eaves + rise, middle.y));
        for end in [x, -x] {
            // Both sides are seen: from the yard and from inside.
            self.tri([foot + end - z, foot + end + z, top + end], gable.0, gable.1);
            self.tri([foot + end + z, foot + end - z, top + end], gable.0, gable.1);
        }
    }

    /// Posts and two rails, and one box that stands in the way. `long` runs are cheap: the rails are single boxes.
    pub fn fence(&mut self, a: Vec2, b: Vec2, colour: u32) {
        let long = a.distance(b);
        if long < 0.3 {
            return;
        }
        let (way, wide) = ((b - a) / long, Vec2::splat(0.05));
        let n = (long / 4.0).ceil();
        for i in 0..=n as u32 {
            let p = a + way * (long * i as f32 / n);
            self.add(Brick::on(Vec3::new(p.x, 0.0, p.y), [0.14, 1.25, 0.14], colour).look(Look::Bark).airy());
        }
        for y in [0.5, 0.95] {
            self.add(Brick::over(a.min(b) - wide, a.max(b) + wide, [y, y + 0.13], colour).look(Look::Bark).airy());
        }
        self.add(Brick::over(a.min(b) - wide, a.max(b) + wide, [0.0, FENCE], colour).unseen());
    }
    /// Fences round a rectangle, but for gaps: the side (0 west, 1 east, 2 north at the least z, 3 south) and from where to where.
    pub fn paddock(&mut self, low: Vec2, high: Vec2, gaps: &[(u8, f32, f32)], colour: u32) {
        let v = Vec2::new;
        for side in 0..4u8 {
            let (a, b) = match side {
                0 => (low, v(low.x, high.y)),
                1 => (v(high.x, low.y), high),
                2 => (low, v(high.x, low.y)),
                _ => (v(low.x, high.y), high),
            };
            let on = |t: f32| if side < 2 { v(a.x, t) } else { v(t, a.y) };
            let mut from = a;
            for gap in gaps.iter().filter(|g| g.0 == side) {
                self.fence(from, on(gap.1), colour);
                from = on(gap.2);
            }
            self.fence(from, b, colour);
        }
    }
}

/// So high is the solid part of a fence: over the hip, or one would step over it.
pub const FENCE: f32 = 1.2;

/// `part` of the way from one colour to another.
pub fn mix(from: u32, to: u32, part: f32) -> u32 {
    let part = part.clamp(0.0, 1.0);
    [16, 8, 0].into_iter().fold(0, |out, shift| {
        let (a, b) = (((from >> shift) & 255) as f32, ((to >> shift) & 255) as f32);
        out | (((a + (b - a) * part).round() as u32) << shift)
    })
}
