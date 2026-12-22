//! All animals of one frame in one mesh, in the vertex format of the game's material.

use crate::{
    beast::Beast,
    luck::{ahead, flat, lift},
    pose::{Pose, Posed, Turns},
    shape::{Model, Part},
};
use glam::{Affine3A, Vec2, Vec3, Vec3A};

/// The material's code for a soft round shadow on the ground.
const BLOB: u8 = 7;
/// The picture is about 90 degrees wide; what is nearer than this is always drawn.
const SIGHT: f32 = 0.5;
const BESIDE: f32 = 6.0;

/// Where somebody looks from, and the time in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub at: Vec3,
    pub forward: Vec3,
    pub time: f32,
}
impl Eye {
    /// How far away a thing is that is in sight, up to a distance.
    pub fn sees(&self, at: Vec3, most: f32) -> Option<f32> {
        let to = at - self.at;
        let far = to.length();
        (far < BESIDE || far < most && to.dot(self.forward) > SIGHT * far).then_some(far)
    }
}

/// The mesh of one frame. It never holds more than its cap: draw what matters most (the nearest) first.
#[derive(Clone, Debug)]
pub struct Batch {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[i8; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub colours: Vec<[u8; 4]>,
    pub indices: Vec<u32>,
    /// Most points, and how many animals did not fit in this frame.
    pub cap: usize,
    pub left_out: usize,
    posed: Posed,
    /// Something of it is on the screen.
    #[cfg(feature = "game")]
    pub(crate) shown: bool,
}

fn packed(n: Vec3A) -> [i8; 4] {
    let n = n * 127.0;
    [n.x as i8, n.y as i8, n.z as i8, 0]
}

impl Batch {
    /// Up to so many points; a near animal has some 1000 to 1800, a far one some 500 to 800.
    pub fn new(cap: usize) -> Batch {
        Batch {
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            colours: Vec::new(),
            indices: Vec::new(),
            cap,
            left_out: 0,
            posed: Posed::default(),
            #[cfg(feature = "game")]
            shown: false,
        }
    }
    /// Empty again for the next frame; keeps its room.
    pub fn clear(&mut self) {
        self.positions.clear();
        self.normals.clear();
        self.uvs.clear();
        self.colours.clear();
        self.indices.clear();
        self.left_out = 0;
    }
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Loose faces, whose points count from `place`: a fence, a ball, a saddle.
    pub fn part(&mut self, part: &Part, place: &Affine3A) {
        let first = self.positions.len() as u32;
        self.positions.extend(part.verts.iter().map(|v| place.transform_point3a(v.at).to_array()));
        // Four points have one normal.
        for face in part.verts.chunks_exact(4) {
            self.normals.extend([packed((place.matrix3 * face[0].normal).normalize_or_zero()); 4]);
        }
        self.uvs.resize(self.positions.len(), [0.0; 2]);
        self.colours.extend(part.verts.iter().map(|v| v.colour));
        let faces = part.verts.len() as u32 / 4;
        self.indices.extend((0..faces).flat_map(|f| [0, 1, 2, 0, 2, 3].map(|i| first + f * 4 + i)));
    }

    /// A shadow on the ground: half sizes across `way` and along it.
    pub fn shadow(&mut self, at: Vec3, way: Vec2, half: Vec2) {
        let first = self.positions.len() as u32;
        let (z, x) = (lift(way, 0.0) * half.y, Vec3::new(way.y, 0.0, -way.x) * half.x);
        for (u, v) in [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)] {
            self.positions.push((at + x * (u * 2.0 - 1.0) + z * (v * 2.0 - 1.0)).to_array());
            self.normals.push([0, 127, 0, 0]);
            self.uvs.push([u, v]);
            self.colours.push([0, 0, 0, BLOB]);
        }
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
    }

    /// Draws an animal with its shadow. Returns whether it did: not when it is out of sight or the cap is reached.
    pub fn draw(&mut self, model: &Model, beast: &Beast, eye: &Eye) -> bool {
        self.draw_with(model, beast, eye, |_| {})
    }

    /// The same, with joints of your own turned after those of the pose.
    pub fn draw_with(&mut self, model: &Model, beast: &Beast, eye: &Eye, also: impl FnOnce(&mut Turns)) -> bool {
        let b = &model.build;
        let Some(away) = eye.sees(beast.at, b.seen * beast.size) else { return false };
        let close = away < b.near * beast.size;
        let parts = if close || model.far.is_empty() { &model.near } else { &model.far };
        if self.positions.len() + parts.iter().map(|p| p.verts.len()).sum::<usize>() + 4 > self.cap {
            self.left_out += 1;
            return false;
        }
        let mut posed = std::mem::take(&mut self.posed);
        posed.set(model, beast, eye.time, also);
        for part in parts {
            if let Some(place) = posed.joint(part.joint) {
                self.part(part, place);
            }
        }
        self.posed = posed;
        if let Some(ground) = beast.ground.filter(|_| away < b.near * beast.size * 2.0) {
            let high = 1.0 - (beast.at.y - ground) / (3.0 + b.high);
            if high > 0.05 {
                let wide = if beast.pose == Pose::Limp { Vec2::new(b.high.max(b.shadow.x), b.shadow.y) } else { b.shadow };
                self.shadow(lift(flat(beast.at), ground + 0.028), ahead(beast.yaw), wide * beast.size * high.min(1.0));
            }
        }
        true
    }

    /// The joints of the animal drawn last: where its collar is, or its saddle.
    pub fn last(&self) -> &Posed {
        &self.posed
    }

    /// A rope or a lead between two points, that hangs through by as much as it is longer.
    pub fn rope(&mut self, from: Vec3, to: Vec3, long: f32, colour: u32) {
        let slack = (long - from.distance(to)).max(0.0) * 0.35;
        let middle = (from + to) / 2.0 - Vec3::Y * slack;
        let mut line = Part::default();
        line.bar(from, [0.011; 2], middle, [0.011; 2], colour);
        line.bar(middle, [0.011; 2], to, [0.011; 2], colour);
        self.part(&line, &Affine3A::IDENTITY);
    }
}
