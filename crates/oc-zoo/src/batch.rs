//! All animals, gates and what is thrown or carried, in one mesh, in the vertex format of the game's material.

use crate::{
    build::Gate,
    kind::Kind,
    left, lift,
    model::{Model, Part},
    pose::{Look, Pose, joints},
};
use glam::{Affine3A, Quat, Vec2, Vec3, Vec3A};
use std::f32::consts::FRAC_PI_2;

/// The material's code for a soft round shadow on the ground.
const BLOB: u8 = 7;
/// The picture is about 90 degrees wide; what is nearer than this is always drawn.
const SIGHT: f32 = 0.5;
const BESIDE: f32 = 9.0;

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
        let (z, x) = (lift(way, 0.0) * half.y, lift(left(way), 0.0) * half.x);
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
    pub fn sees(&self, at: Vec3, most: f32) -> Option<f32> {
        let to = at - self.at;
        let far = to.length();
        (far < BESIDE || far < most && to.dot(self.forward) > SIGHT * far).then_some(far)
    }
}

/// Something small and loose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Bucket,
    Hay,
    Fish,
    Meat,
    Melon,
    Leaves,
    /// A drop of what the elephant sprays.
    Drop,
}
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub thing: Thing,
    pub at: Vec3,
    pub yaw: f32,
}

/// Every shape, made once.
pub struct Shapes {
    /// Two coats of each kind, in the order of [`Kind::ALL`].
    models: Vec<Model>,
    things: [Part; 7],
}
impl Default for Shapes {
    fn default() -> Shapes {
        let models = Kind::ALL.iter().flat_map(|k| (0..2).map(|coat| Model::new(*k, coat))).collect();
        let all = [Thing::Bucket, Thing::Hay, Thing::Fish, Thing::Meat, Thing::Melon, Thing::Leaves, Thing::Drop];
        Shapes { models, things: all.map(thing) }
    }
}

fn thing(which: Thing) -> Part {
    let mut p = Part::default();
    let mut bar = |a: [f32; 3], ha: [f32; 2], b: [f32; 3], hb: [f32; 2], paint: [u32; 3]| {
        p.bar(a.into(), ha.into(), b.into(), hb.into(), paint, None);
    };
    match which {
        Thing::Bucket => {
            bar([0.0, -0.36, 0.0], [0.11, 0.11], [0.0, -0.06, 0.0], [0.16, 0.16], [0xa9b0b4, 0x9aa1a5, 0x8a9195]);
            bar([0.0, -0.07, 0.0], [0.13, 0.13], [0.0, -0.02, 0.0], [0.1, 0.1], [0xc9a24a, 0xd4b25a, 0xb08a3a]);
            for x in [-0.15, 0.15] {
                bar([x, -0.07, 0.0], [0.01, 0.01], [x * 0.2, 0.06, 0.0], [0.01, 0.01], [0x5a6064; 3]);
            }
        }
        Thing::Hay => {
            bar([-0.45, 0.13, 0.0], [0.35, 0.13], [0.45, 0.13, 0.05], [0.3, 0.12], [0xdcbc62, 0xcaa84e, 0xb0903e]);
            bar([-0.1, 0.28, 0.2], [0.25, 0.09], [0.1, 0.27, -0.35], [0.2, 0.08], [0xe6ca78, 0xd0ae54, 0xb0903e]);
        }
        Thing::Fish => {
            bar([0.0, 0.03, -0.12], [0.012, 0.03], [0.0, 0.03, 0.04], [0.025, 0.035], [0x7a8f9c, 0xc6d0d4, 0xe6ebe8]);
            bar([0.0, 0.03, 0.04], [0.025, 0.035], [0.0, 0.03, 0.13], [0.008, 0.012], [0x7a8f9c, 0xc6d0d4, 0xe6ebe8]);
            bar([0.0, 0.03, -0.19], [0.008, 0.05], [0.0, 0.03, -0.11], [0.008, 0.012], [0x7a8f9c; 3]);
        }
        Thing::Meat => {
            bar([0.0, 0.09, -0.2], [0.1, 0.09], [0.0, 0.1, 0.14], [0.16, 0.1], [0xa8503e, 0x9c4636, 0x8a3c30]);
            bar([0.0, 0.1, 0.12], [0.04, 0.04], [0.0, 0.11, 0.38], [0.035, 0.035], [0xefe6cd; 3]);
        }
        Thing::Melon => {
            bar([0.0, 0.15, -0.17], [0.09, 0.08], [0.0, 0.15, 0.0], [0.16, 0.15], [0x4f8a3c, 0x3f7432, 0x86a85a]);
            bar([0.0, 0.15, 0.0], [0.16, 0.15], [0.0, 0.15, 0.17], [0.09, 0.08], [0x4f8a3c, 0x3f7432, 0x86a85a]);
        }
        Thing::Leaves => {
            bar([-0.6, 0.05, 0.0], [0.03, 0.03], [0.5, 0.1, 0.1], [0.02, 0.02], [0x6b5238; 3]);
            bar([-0.2, 0.16, 0.0], [0.28, 0.12], [0.55, 0.18, 0.1], [0.34, 0.1], [0x7c9a45, 0x6a8a3a, 0x55702e]);
        }
        Thing::Drop => bar([0.0, -0.05, 0.0], [0.05, 0.05], [0.0, 0.05, 0.0], [0.04, 0.04], [0xb8dbe2, 0x9accd6, 0x86bcc8]),
    }
    p
}

/// From where on the far shape is enough, how far it is drawn at all, and the half size of its shadow.
fn reach(kind: Kind) -> (f32, f32, Vec2) {
    let b = kind.build();
    ((14.0 + 12.0 * b.back).min(46.0), (60.0 + 90.0 * b.back).min(260.0), Vec2::new(b.girth * 1.0, b.long * 0.95))
}

impl Shapes {
    pub fn model(&self, kind: Kind, coat: u8) -> &Model {
        &self.models[kind as usize * 2 + usize::from(coat % 2)]
    }

    /// Draws an animal, unless it is out of sight.
    pub fn draw(&self, l: &Look, eye: &Eye, out: &mut Batch) {
        let (far, most, shadow) = reach(l.kind);
        let Some(away) = eye.sees(l.at, most) else { return };
        let model = self.model(l.kind, l.coat);
        let places = joints(l, model, eye.time);
        for part in if away < far { &model.near } else { &model.far } {
            if let Some(place) = &places[part.joint] {
                out.part(part, place);
            }
        }
        if let Some(ground) = l.ground.filter(|_| away < far * 2.5) {
            let high = 1.0 - (l.at.y - ground) / 4.0;
            if high > 0.05 {
                let wide = if matches!(l.pose, Pose::Down | Pose::Sleep | Pose::Lie) { 1.25 } else { 1.0 };
                out.blob(lift(crate::flat(l.at), ground + 0.05), crate::ahead(l.yaw), shadow * l.size * high.min(1.0) * wide);
            }
        }
    }

    pub fn item(&self, i: &Item, eye: &Eye, out: &mut Batch) {
        if eye.sees(i.at, 70.0).is_some() {
            out.part(&self.things[i.thing as usize], &Affine3A::from_rotation_translation(Quat::from_rotation_y(i.yaw), i.at));
        }
    }
}

const POST: u32 = 0x6b5238;
const BOARD: u32 = 0x9a7a52;
const STEEL: u32 = 0x5a6166;

impl Batch {
    /// A gate, `open` from 0 to 1. Its leaves swing inward, the turnstile's bar turns away.
    pub fn gate(&mut self, gate: Gate, open: f32, eye: &Eye) {
        let (foot, size, yaw) = gate.stands();
        if eye.sees(foot, 160.0).is_none() {
            return;
        }
        let out = Quat::from_rotation_y(yaw);
        let half = size.x / 2.0;
        let mut leaf = Part::default();
        let mut bar = |a: Vec3, h: f32, b: Vec3, colour: u32| leaf.bar(a, Vec2::splat(h), b, Vec2::splat(h), [colour; 3], None);
        // One leaf from its hinge along +x.
        let long = if gate == Gate::Bar { size.x } else { half - 0.03 };
        match gate {
            Gate::Bar => {
                for y in [0.45, 0.9] {
                    bar(Vec3::new(0.0, y, 0.0), 0.035, Vec3::new(long, y, 0.0), 0xb9c0c4);
                }
            }
            Gate::Wide | Gate::Grille => {
                for y in [0.15, size.y - 0.1] {
                    bar(Vec3::new(0.0, y, 0.0), 0.04, Vec3::new(long, y, 0.0), STEEL);
                }
                let n = (long / 0.3).round();
                for i in 0..=n as i32 {
                    let x = long * i as f32 / n;
                    bar(Vec3::new(x, 0.1, 0.0), 0.025, Vec3::new(x, size.y, 0.0), STEEL);
                }
            }
            Gate::Pen(_) => {
                for y in [0.3, 0.7, 1.1] {
                    bar(Vec3::new(0.0, y, 0.0), 0.05, Vec3::new(long, y, 0.0), BOARD);
                }
                bar(Vec3::new(0.05, 0.3, 0.02), 0.045, Vec3::new(long - 0.05, 1.1, 0.02), POST);
            }
        }
        let sides: &[f32] = if gate == Gate::Bar { &[1.0] } else { &[1.0, -1.0] };
        for s in sides {
            // The hinge is at the outer end; the second leaf is the first one turned round.
            let hinge = foot + out * Vec3::new(-half * s, 0.0, 0.0);
            let shut = if *s > 0.0 { 0.0 } else { std::f32::consts::PI };
            let turn = out * Quat::from_rotation_y(shut + s * open.clamp(0.0, 1.0) * FRAC_PI_2);
            self.part(&leaf, &Affine3A::from_rotation_translation(turn, hinge));
        }
    }
}
