//! All animals, boards and leads of one frame in one mesh, in the vertex format of the game's material.

use crate::{
    breeds::Breed,
    creature::{Creature, Kind, Pose, ahead, flat, lift},
    model::{Model, Part, Vert, board},
    pose::joints,
    signs::{Picture, Sign},
};
use glam::{Affine3A, Quat, Vec2, Vec3, Vec3A};
use oc_beasts::{Posed, four::joint::TAIL, nod};

/// The material's code for a soft round shadow on the ground.
const BLOB: u8 = 7;
/// Boards are drawn from this near.
const BOARDS: f32 = 70.0;
/// The picture is about 90 degrees wide; what is nearer than this is always drawn.
const SIGHT: f32 = 0.5;
const BESIDE: f32 = 5.0;

#[derive(Clone, Debug, Default)]
pub struct Batch {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[i8; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub colours: Vec<[u8; 4]>,
    pub indices: Vec<u32>,
    posed: Posed,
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
            posed: Posed::default(),
        }
    }

    pub fn part(&mut self, part: &Part, place: &Affine3A) {
        self.faces(&part.verts, place);
    }
    fn faces(&mut self, verts: &[Vert], place: &Affine3A) {
        let first = self.positions.len() as u32;
        self.positions.extend(verts.iter().map(|v| place.transform_point3a(v.at).to_array()));
        // Four points have one normal.
        for face in verts.chunks_exact(4) {
            self.normals.extend([packed((place.matrix3 * face[0].normal).normalize_or_zero()); 4]);
        }
        self.uvs.resize(self.positions.len(), [0.0; 2]);
        self.colours.extend(verts.iter().map(|v| v.colour));
        let faces = verts.len() as u32 / 4;
        self.indices.extend((0..faces).flat_map(|f| [0, 1, 2, 0, 2, 3].map(|i| first + f * 4 + i)));
    }

    /// A dog or a cat.
    fn pet(&mut self, c: &Creature, breed: &Breed, eye: &Eye) {
        let (m, b) = (&breed.model, &breed.model.build);
        let Some(away) = eye.sees(c.at, b.seen * c.size) else { return };
        let near = b.near * c.size;
        let hisses = c.kind == Kind::Cat && c.pose == Pose::Call;
        let mut posed = std::mem::take(&mut self.posed);
        posed.set(m, &c.beast(), eye.time, |t| {
            if hisses {
                t.more(TAIL, nod(0.8));
            }
        });
        for part in if away < near { &m.near } else { &m.far } {
            if let Some(place) = posed.joint(part.joint) {
                self.faces(&part.verts, place);
            }
        }
        self.posed = posed;
        if let Some(ground) = c.ground.filter(|_| away < near * 2.0) {
            let high = 1.0 - (c.at.y - ground) / 3.0;
            if high > 0.05 {
                let wide = if c.pose == Pose::Limp { Vec2::new(b.high.max(b.shadow.x), b.shadow.y) } else { b.shadow };
                self.blob(lift(flat(c.at), ground + 0.028), ahead(c.yaw), wide * c.size * high.min(1.0));
            }
        }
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

/// Every shape, made once.
pub struct Shapes {
    /// Four coats of each kind, in the order of [`Kind::ALL`].
    models: Vec<Model>,
    boards: [Part; 4],
}
impl Default for Shapes {
    fn default() -> Shapes {
        let models = Kind::ALL.iter().flat_map(|k| (0..4).map(|coat| Model::new(*k, coat))).collect();
        Shapes { models, boards: [Picture::Alligator, Picture::Shark, Picture::Pelican, Picture::Dolphin].map(board) }
    }
}

/// From where on the far shape is enough, how far it is drawn at all, and the half size of its shadow.
fn reach(kind: Kind) -> (f32, f32, Vec2) {
    match kind {
        Kind::Pigeon => (16.0, 95.0, Vec2::new(0.09, 0.14)),
        Kind::Gull => (22.0, 140.0, Vec2::new(0.12, 0.2)),
        Kind::Pelican => (30.0, 165.0, Vec2::new(0.2, 0.32)),
        Kind::Heron => (28.0, 140.0, Vec2::new(0.16, 0.28)),
        // By their breed.
        Kind::Dog | Kind::Cat => (0.0, 0.0, Vec2::ZERO),
        Kind::Alligator => (34.0, 160.0, Vec2::new(0.42, 1.2)),
        Kind::Turtle => (16.0, 60.0, Vec2::new(0.2, 0.22)),
        Kind::Dolphin | Kind::Manta | Kind::Shark => (40.0, 220.0, Vec2::ZERO),
    }
}

impl Shapes {
    pub fn model(&self, kind: Kind, coat: u8) -> &Model {
        let place = Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        &self.models[place * 4 + usize::from(coat % 4)]
    }

    /// Draws an animal, unless it is out of sight.
    pub fn draw(&self, c: &Creature, eye: &Eye, out: &mut Batch) {
        if let Some(breed) = c.breed() {
            return out.pet(c, breed, eye);
        }
        let (far, most, shadow) = reach(c.kind);
        let Some(away) = eye.sees(c.at, most) else { return };
        let model = self.model(c.kind, c.coat);
        let places = joints(c, model, eye.time);
        for part in if away < far { &model.near } else { &model.far } {
            if let Some(place) = &places[part.joint] {
                out.part(part, place);
            }
        }
        if let Some(ground) = c.ground.filter(|_| away < far * 2.0) {
            let high = 1.0 - (c.at.y - ground) / 3.0;
            if high > 0.05 {
                let wide = if c.pose == Pose::Limp { 1.4 } else { 1.0 };
                out.blob(lift(Vec2::new(c.at.x, c.at.z), ground + 0.028), ahead(c.yaw), shadow * c.size * high.min(1.0) * wide);
            }
        }
    }

    pub fn board(&self, sign: &Sign, eye: &Eye, out: &mut Batch) {
        if eye.sees(sign.at, BOARDS).is_none() {
            return;
        }
        let place = Affine3A::from_rotation_translation(Quat::from_rotation_y(sign.yaw), sign.at);
        out.part(&self.boards[sign.picture as usize], &place);
        out.blob(sign.at + Vec3::Y * 0.028, ahead(sign.yaw), Vec2::new(0.16, 0.12));
    }

    /// The lead from a hand to a dog's neck: it hangs through in the middle.
    pub fn lead(&self, from: Vec3, to: Vec3, eye: &Eye, out: &mut Batch) {
        if eye.sees(to, 30.0).is_none() {
            return;
        }
        let slack = (2.2 - from.distance(to)).max(0.0) * 0.25;
        let middle = (from + to) / 2.0 - Vec3::Y * slack;
        let thin = Vec2::splat(0.009);
        let mut line = Part::default();
        line.bar(from, thin, middle, thin, [0x3b2f28; 3]);
        line.bar(middle, thin, to, thin, [0x3b2f28; 3]);
        out.part(&line, &Affine3A::IDENTITY);
    }
}
