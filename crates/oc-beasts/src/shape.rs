//! Shapes: tapered bars and lofts of flat faces on a free number of joints.

use crate::pose::Rig;
use glam::{Vec2, Vec3, Vec3A};
use std::f32::consts::TAU;

/// What colour a spot of a shape has: its place in the standing model (metres, feet at y 0, nose to +z, left to +x), and the way it
/// looks. A colour `0xrrggbb` is a paint; so are three of them for over, side and under, a [`crate::coat::Hide`], and a closure
/// `|at: Vec3, normal: Vec3| -> u32`.
pub trait Paint {
    fn at(&self, at: Vec3, normal: Vec3) -> u32;
}
impl Paint for u32 {
    fn at(&self, _: Vec3, _: Vec3) -> u32 {
        *self
    }
}
impl Paint for [u32; 3] {
    fn at(&self, _: Vec3, normal: Vec3) -> u32 {
        self[if normal.y > 0.45 {
            0
        } else if normal.y > -0.45 {
            1
        } else {
            2
        }]
    }
}
impl<F: Fn(Vec3, Vec3) -> u32> Paint for F {
    fn at(&self, at: Vec3, normal: Vec3) -> u32 {
        self(at, normal)
    }
}

/// A darker (below 1) or lighter colour.
pub fn shade(hex: u32, by: f32) -> u32 {
    let one = |shift: u32| ((((hex >> shift) & 255) as f32 * by).min(255.0) as u32) << shift;
    one(16) | one(8) | one(0)
}

#[derive(Clone, Copy, Debug)]
pub struct Vert {
    pub at: Vec3A,
    pub normal: Vec3A,
    /// Red, green, blue, and the code of the game's material (0 is a plain colour).
    pub colour: [u8; 4],
}

/// One cross-section of a loft: its middle and its half sizes. For something that goes along z or stands up, `half` is across (x)
/// and then the other one (up, or along z); for something that goes to the side, like a wing, it is along z and then up.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub at: Vec3,
    pub half: Vec2,
}
/// Short for a [`Ring`].
pub fn ring(at: impl Into<Vec3>, half: impl Into<Vec2>) -> Ring {
    Ring { at: at.into(), half: half.into() }
}

/// More rings between these, so that no gap is longer than `step`; for a pattern that needs small faces.
pub fn fine(rings: &[Ring], step: f32) -> Vec<Ring> {
    let mut out = Vec::new();
    for w in rings.windows(2) {
        let n = ((w[0].at.distance(w[1].at) / step.max(0.01)).ceil() as usize).clamp(1, 40);
        out.extend((0..n).map(|i| {
            let t = i as f32 / n as f32;
            Ring { at: w[0].at.lerp(w[1].at, t), half: w[0].half.lerp(w[1].half, t) }
        }));
    }
    out.extend(rings.last());
    out
}

/// The faces on one joint. Four points and one normal to a face.
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub joint: usize,
    pub verts: Vec<Vert>,
}

impl Part {
    /// Four corners, anticlockwise as seen from outside. Two may be the same point.
    pub fn face(&mut self, corners: [Vec3; 4], paint: impl Paint) {
        let [a, b, c, d] = corners;
        let normal = (c - a).cross(d - b).normalize_or_zero();
        let [_, r, g, b] = paint.at((a + b + c + d) / 4.0, normal).to_be_bytes();
        self.verts.extend(corners.map(|p| Vert { at: p.into(), normal: normal.into(), colour: [r, g, b, 0] }));
    }

    /// A thin thing that is seen from both sides: a feather, a fin, an ear.
    pub fn leaf(&mut self, corners: [Vec3; 4], paint: impl Paint) {
        let [a, b, c, d] = corners;
        self.face([a, b, c, d], |at: Vec3, n: Vec3| paint.at(at, n));
        self.face([d, c, b, a], |at: Vec3, n: Vec3| paint.at(at, n));
    }

    /// A box from one point to another, with its half sizes at both ends (see [`Ring`]).
    pub fn bar(&mut self, a: impl Into<Vec3>, half_a: impl Into<Vec2>, b: impl Into<Vec3>, half_b: impl Into<Vec2>, paint: impl Paint) {
        self.loft(&[ring(a, half_a), ring(b, half_b)], 4, paint);
    }

    /// A closed skin over cross-sections, with 4, 6 or 8 sides.
    pub fn loft(&mut self, rings: &[Ring], sides: usize, paint: impl Paint) {
        self.skin(rings, sides, true, paint);
    }
    /// The same without its two ends, for what runs on inside another shape: it saves faces.
    pub fn tube(&mut self, rings: &[Ring], sides: usize, paint: impl Paint) {
        self.skin(rings, sides, false, paint);
    }

    fn skin(&mut self, rings: &[Ring], sides: usize, closed: bool, paint: impl Paint) {
        let (Some(first), Some(last)) = (rings.first(), rings.last()) else { return };
        let sides = sides.clamp(4, 12) & !1;
        let axis = last.at - first.at;
        let long = axis.abs();
        let side = if long.x > long.y.max(long.z) {
            Vec3::NEG_Z * axis.x.signum()
        } else if long.y > long.z {
            Vec3::X
        } else {
            Vec3::X * if axis.z < 0.0 { -1.0 } else { 1.0 }
        };
        let grow = 1.0 / (TAU / 2.0 / sides as f32).cos();
        let mut points: Vec<Vec3> = Vec::with_capacity(rings.len() * sides);
        for (i, r) in rings.iter().enumerate() {
            let way = (rings[(i + 1).min(rings.len() - 1)].at - rings[i.saturating_sub(1)].at).normalize_or(axis.normalize_or(Vec3::Z));
            let wide = (side - way * side.dot(way)).normalize_or(side);
            let high = way.cross(wide);
            points.extend((0..sides).map(|j| {
                let a = (j as f32 + 0.5) * TAU / sides as f32;
                r.at + (wide * (a.cos() * r.half.x) + high * (a.sin() * r.half.y)) * grow
            }));
        }
        let paint = |at: Vec3, n: Vec3| paint.at(at, n);
        for (here, next) in points.chunks(sides).zip(points.chunks(sides).skip(1)) {
            for j in 0..sides {
                let k = (j + 1) % sides;
                self.face([here[j], here[k], next[k], next[j]], &paint);
            }
        }
        if !closed {
            return;
        }
        let (start, end) = (&points[..sides], &points[points.len() - sides..]);
        for j in (1..sides - 1).step_by(2) {
            if first.half != Vec2::ZERO {
                self.face([start[0], start[j + 2], start[j + 1], start[j]], &paint);
            }
            if last.half != Vec2::ZERO {
                self.face([end[0], end[j], end[j + 1], end[j + 2]], &paint);
            }
        }
    }
}

/// A joint: the one it hangs on, and its place in the standing model.
#[derive(Clone, Copy, Debug)]
pub struct Joint {
    pub parent: usize,
    pub place: Vec3,
}

/// What the rules must know of an animal's body. All in metres for size 1.
#[derive(Clone, Copy, Debug)]
pub struct Build {
    pub feet: Feet,
    /// Hip to ground.
    pub leg: f32,
    /// How wide it is for walls and others.
    pub radius: f32,
    /// Nose to tail root; long animals tilt with the ground.
    pub length: f32,
    /// The height of its back.
    pub high: f32,
    /// The middle of the body over [`crate::Beast::at`], and how far from there a shot still hits.
    pub middle: f32,
    pub hit: f32,
    /// How fast it turns on its feet, in radians a second.
    pub quick: f32,
    /// Goes into the water on foot.
    pub wades: bool,
    /// Half sizes of its shadow across and along.
    pub shadow: Vec2,
    /// The near shape is drawn up to here, and the far one up to there.
    pub near: f32,
    pub seen: f32,
}
impl Build {
    /// Sensible values for a body of this length, width, and height of the back.
    pub fn of(feet: Feet, length: f32, wide: f32, high: f32, leg: f32) -> Build {
        Build {
            feet,
            leg: leg.max(0.01),
            radius: wide * 0.55 + length * 0.12,
            length,
            high,
            middle: (high - leg * 0.35).max(high * 0.5),
            hit: length * 0.42 + 0.06,
            quick: (5.5 / (0.35 + length)).clamp(1.2, 9.0),
            wades: false,
            shadow: Vec2::new(wide * 0.62, length * 0.55),
            near: 10.0 + 11.0 * high.max(length * 0.5),
            seen: (70.0 + 75.0 * high.max(length * 0.6)).min(240.0),
        }
    }
    /// How far it comes at a speed while [`crate::Beast::phase`] goes once round: a round of the legs, or one winding of a snake.
    pub fn stride(&self, speed: f32) -> f32 {
        if self.feet == Feet::None { self.length * 0.72 } else { crate::stride(self.leg, speed) }
    }
}

/// How something goes on its feet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Feet {
    /// Horses, cattle, deer: straight legs, walk, trot, canter, gallop; the back stays stiff.
    #[default]
    Hoof,
    /// Dogs, cats, bears: the same gaits, and the back bends in the gallop.
    Paw,
    /// Elephants, hippos: columns that never leave the ground all four at once.
    Heavy,
    /// Camels, giraffes: both legs of a side together, and a rocking gallop.
    Pacing,
    /// Birds.
    Two,
    /// Snakes and fish.
    None,
    /// Lizards and crocodiles: legs out to the sides, crosswise.
    Sprawl,
}

/// An animal's shape: joints, what hangs on them near and far, and what the rules need to know of it.
///
/// Mostly made by a builder ([`crate::FourLegs`], [`crate::Bird`], [`crate::Long`], [`crate::Fish`]); then add what is its own
/// with [`Model::joint`] and [`Model::both`]. All places are those of the standing model.
#[derive(Clone, Debug)]
pub struct Model {
    pub joints: Vec<Joint>,
    pub near: Vec<Part>,
    pub far: Vec<Part>,
    pub build: Build,
    pub(crate) rig: Rig,
}

fn onto(parts: &mut Vec<Part>, joint: usize, place: Vec3, draw: impl FnOnce(&mut Part)) {
    let i = parts.iter().position(|p| p.joint == joint).unwrap_or_else(|| {
        parts.push(Part { joint, verts: Vec::new() });
        parts.len() - 1
    });
    let first = parts[i].verts.len();
    draw(&mut parts[i]);
    for v in &mut parts[i].verts[first..] {
        v.at -= Vec3A::from(place);
    }
}

impl Model {
    /// A bare one with the joint 0 at `place`, that no pose of the kit moves; turn its joints yourself in
    /// [`crate::Batch::draw_with`].
    pub fn new(build: Build, place: impl Into<Vec3>) -> Model {
        let first = Joint { parent: 0, place: place.into() };
        Model { joints: vec![first], near: Vec::new(), far: Vec::new(), build, rig: Rig::Still }
    }
    /// One more joint on another; returns its number.
    pub fn joint(&mut self, parent: usize, place: impl Into<Vec3>) -> usize {
        self.joints.push(Joint { parent, place: place.into() });
        self.joints.len() - 1
    }
    /// Draws on a joint of the near shape.
    pub fn near(&mut self, joint: usize, draw: impl FnOnce(&mut Part)) {
        onto(&mut self.near, joint, self.joints[joint].place, draw);
    }
    /// Draws on a joint of the far shape: few faces, strong outline.
    pub fn far(&mut self, joint: usize, draw: impl FnOnce(&mut Part)) {
        onto(&mut self.far, joint, self.joints[joint].place, draw);
    }
    /// The same on both shapes.
    pub fn both(&mut self, joint: usize, draw: impl Fn(&mut Part)) {
        self.near(joint, &draw);
        self.far(joint, &draw);
    }
    /// Points of the near and of the far shape: what one of these costs. Those of the builders have about 1000 to 1800 and 500 to 800.
    pub fn points(&self) -> (usize, usize) {
        let count = |parts: &[Part]| parts.iter().map(|p| p.verts.len()).sum();
        (count(&self.near), count(&self.far))
    }
}
