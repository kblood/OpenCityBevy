//! All birds of one frame and what belongs to them in one mesh, in the vertex format of the game's material.

use crate::{
    bird::{Bird, Pose},
    frame::{ahead, flat, lift},
    kinds::Kind,
    model::{self, BODY, Model, Part},
    pose::joints,
};
use glam::{Affine3A, Quat, Vec2, Vec3, Vec3A};

/// The material's code for a soft round shadow on the ground.
const BLOB: u8 = 7;
/// The picture is about 90 degrees wide; what is nearer than this is always drawn.
const SIGHT: f32 = 0.5;
const BESIDE: f32 = 3.0;
/// Things that stand are drawn from this near.
const THINGS: f32 = 90.0;

#[derive(Clone, Debug, Default)]
pub struct Batch {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[i8; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub colours: Vec<[u8; 4]>,
    pub indices: Vec<u32>,
}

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
            indices: Vec::with_capacity(verts * 3 / 2),
        }
    }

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
    fn blob(&mut self, at: Vec3, way: Vec2, half: Vec2) {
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
}

/// Where somebody looks from, and the time in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub at: Vec3,
    pub forward: Vec3,
    pub time: f32,
}
impl Eye {
    /// How far away a thing is that is in sight, up to a distance.
    fn sees(&self, at: Vec3, most: f32) -> Option<f32> {
        let to = at - self.at;
        let far = to.length();
        (far < BESIDE || far < most && to.dot(self.forward) > SIGHT * far).then_some(far)
    }
}

/// What stands or lies about and is no bird.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Tub,
    Telescope,
    Board,
    Litter,
}

/// Every shape, made once.
pub struct Shapes {
    /// Four coats of each kind, in the order of [`Kind::ALL`].
    models: Vec<Model>,
    things: [Part; 4],
    fish: Part,
}
impl Default for Shapes {
    fn default() -> Shapes {
        let models = Kind::ALL.iter().flat_map(|k| (0..4).map(|coat| Model::new(*k, coat))).collect();
        Shapes { models, things: [model::tub(), model::telescope(), model::board(), model::litter()], fish: model::fish() }
    }
}

impl Shapes {
    pub fn model(&self, kind: Kind, coat: u8) -> &Model {
        &self.models[kind as usize * 4 + usize::from(coat % 4)]
    }

    /// Draws a bird, unless it is out of sight.
    pub fn draw(&self, b: &Bird, eye: &Eye, out: &mut Batch) {
        let facts = b.kind.facts();
        if b.hidden {
            return;
        }
        let Some(away) = eye.sees(b.at, facts.drawn) else { return };
        self.pose(b, away < facts.simple, eye.time, out);
        if let Some(ground) = b.ground.filter(|_| away < facts.simple * 2.0) {
            let high = 1.0 - (b.at.y - ground) / 3.0;
            if high > 0.05 {
                let wide = if b.pose == Pose::Limp { 1.4 } else { 1.0 };
                out.blob(lift(flat(b.at), ground + 0.028), ahead(b.yaw), facts.shadow * b.size * high.min(1.0) * wide);
            }
        }
    }

    /// Only the bird, near or simple.
    pub fn pose(&self, b: &Bird, near: bool, time: f32, out: &mut Batch) {
        let model = self.model(b.kind, b.coat);
        let places = joints(b, model, time);
        for part in if near { &model.near } else { &model.far } {
            if let Some(place) = &places[part.joint] {
                out.part(part, place);
            }
        }
        if b.holds
            && let Some(place) = places[BODY]
        {
            // In its claws, or before it on the perch.
            let at = place.transform_point3(if b.pose.flies() { model.middle - Vec3::Y * model.half } else { Vec3::new(0.0, 0.08, 0.05) });
            out.part(&self.fish, &Affine3A::from_rotation_translation(Quat::from_rotation_y(b.yaw), at));
        }
    }

    pub fn thing(&self, thing: Thing, at: Vec3, yaw: f32, eye: &Eye, out: &mut Batch) {
        if eye.sees(at + Vec3::Y * 0.5, THINGS).is_none() {
            return;
        }
        out.part(&self.things[thing as usize], &Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), at));
        let shadow = match thing {
            Thing::Tub => Vec2::splat(0.42),
            Thing::Telescope => Vec2::splat(0.4),
            Thing::Board => Vec2::new(0.5, 0.1),
            Thing::Litter => return,
        };
        out.blob(at + Vec3::Y * 0.028, ahead(yaw), shadow);
    }
}
