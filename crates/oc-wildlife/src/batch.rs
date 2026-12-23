//! All animals and the ranger's things of one frame in one mesh, in the vertex format of the game's material.

use crate::{
    creature::{Creature, Kind, Pose, Rig, ahead, lift},
    model::{Model, Paint, Part, paint},
    pose::joints,
};
use glam::{Affine3A, Quat, Vec2, Vec3, Vec3A};

/// The material's code for a soft round shadow on the ground.
const BLOB: u8 = 7;
/// The picture is about 90 degrees wide; what is nearer than this is always drawn.
const SIGHT: f32 = 0.5;
const BESIDE: f32 = 5.0;
/// A face counts as turned away from the eye only when the eye is this far behind it.
const BEHIND: f32 = 0.1;

#[derive(Clone, Debug, Default)]
pub struct Batch {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[i8; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub colours: Vec<[u8; 4]>,
    pub indices: Vec<u32>,
    /// The only place this is looked at from: what is turned away from there is left out, which is half of it.
    pub seen_from: Option<Vec3>,
}

/// From a normal of length 127.
fn packed(n: Vec3A) -> [i8; 4] {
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
            seen_from: None,
        }
    }

    pub fn part(&mut self, part: &Part, place: &Affine3A) {
        self.faces(part, place, |own| own);
    }

    /// The same of an animal, whose faces only know the number of their colour in its coat.
    pub fn painted(&mut self, part: &Part, place: &Affine3A, paint: &Paint) {
        self.faces(part, place, |own| paint[usize::from(own[0])]);
    }

    fn faces(&mut self, part: &Part, place: &Affine3A, colour: impl Fn([u8; 4]) -> [u8; 4]) {
        let (first, turn) = (self.positions.len() as u32, place.matrix3);
        // Most parts are only turned and as big one way as the other, so that one number brings all their normals to their length;
        // grass and a swollen throat are not.
        let (a, b, c) = (turn.x_axis, turn.y_axis, turn.z_axis);
        let x = a.length_squared();
        let uneven = [x - b.length_squared(), x - c.length_squared(), a.dot(b), a.dot(c), b.dot(c)];
        let even = uneven.iter().all(|u| u.abs() < 1e-3 * x);
        let long = 127.0 / x.sqrt();
        // The eye as the part sees it.
        let eye = self.seen_from.map(|eye| {
            let eye = Vec3A::from(eye);
            if even { turn.transpose() * (eye - place.translation) / x } else { place.inverse().transform_point3a(eye) }
        });
        for face in &part.faces {
            let normal = Vec3A::from(face.normal);
            if eye.is_some_and(|eye| (eye - Vec3A::from(face.corners[0])).dot(normal) < -BEHIND) {
                continue;
            }
            self.positions.extend(face.corners.map(|p| place.transform_point3(p).to_array()));
            let normal = turn * normal;
            self.normals.extend([packed(if even { normal * long } else { normal.normalize_or_zero() * 127.0 }); 4]);
            self.colours.extend([colour(face.colour); 4]);
        }
        let end = self.positions.len();
        self.uvs.resize(end, [0.0; 2]);
        self.indices.extend((first / 4..end as u32 / 4).flat_map(|f| [0, 1, 2, 0, 2, 3].map(|i| f * 4 + i)));
    }

    /// A shadow on the ground: half sizes across `way` and along it.
    pub fn blob(&mut self, at: Vec3, way: Vec2, half: Vec2) {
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
    pub fn sees(&self, at: Vec3, most: f32) -> Option<f32> {
        let to = at - self.at;
        let far = to.length();
        (far < BESIDE || far < most && to.dot(self.forward) > SIGHT * far).then_some(far)
    }
    /// Whether anything can be in sight that is within `room` of a place.
    pub fn may_see(&self, at: Vec3, room: f32) -> bool {
        let to = at - self.at;
        let far = to.length();
        far < BESIDE + room || to.dot(self.forward) + room > SIGHT * (far - room)
    }
}

/// Every shape, made once, and its four coats, in the order of [`Kind::ALL`]. All coats of a kind share its faces: that is less to
/// read when several of them are in sight.
pub struct Shapes {
    models: Vec<Model>,
    /// The deer of the first coat.
    stag: Model,
    paints: Vec<[Paint; 4]>,
}
impl Default for Shapes {
    fn default() -> Shapes {
        Shapes {
            models: Kind::ALL.iter().map(|k| Model::new(*k, false)).collect(),
            stag: Model::new(Kind::Deer, true),
            paints: Kind::ALL.iter().map(|k| std::array::from_fn(|coat| paint(*k, coat))).collect(),
        }
    }
}

/// From where on the far shape is enough, how far it is drawn at all, and the half size of its shadow.
pub fn reach(kind: Kind) -> (f32, f32, Vec2) {
    match kind {
        Kind::Squirrel => (14.0, 60.0, Vec2::new(0.07, 0.15)),
        Kind::Rat => (12.0, 45.0, Vec2::new(0.06, 0.13)),
        Kind::Raccoon => (18.0, 80.0, Vec2::new(0.14, 0.3)),
        Kind::Opossum => (16.0, 70.0, Vec2::new(0.12, 0.27)),
        Kind::Iguana => (16.0, 65.0, Vec2::new(0.09, 0.3)),
        Kind::Gecko => (10.0, 22.0, Vec2::new(0.03, 0.07)),
        Kind::Frog => (10.0, 28.0, Vec2::new(0.07, 0.08)),
        Kind::Deer => (32.0, 190.0, Vec2::new(0.24, 0.62)),
        Kind::Boar => (28.0, 150.0, Vec2::new(0.28, 0.66)),
        Kind::Piglet => (16.0, 80.0, Vec2::new(0.1, 0.27)),
        Kind::Fox => (24.0, 130.0, Vec2::new(0.13, 0.4)),
        Kind::Rabbit => (14.0, 70.0, Vec2::new(0.09, 0.16)),
        Kind::Armadillo => (14.0, 70.0, Vec2::new(0.13, 0.26)),
        Kind::Otter => (18.0, 90.0, Vec2::new(0.1, 0.38)),
        Kind::Bear => (36.0, 190.0, Vec2::new(0.42, 0.9)),
        Kind::Panther => (30.0, 160.0, Vec2::new(0.2, 0.62)),
        Kind::Pony => (36.0, 200.0, Vec2::new(0.32, 0.8)),
        Kind::Snake => (22.0, 45.0, Vec2::ZERO),
        Kind::Butterfly => (30.0, 30.0, Vec2::ZERO),
        Kind::Dragonfly => (26.0, 26.0, Vec2::ZERO),
        Kind::Firefly => (48.0, 48.0, Vec2::ZERO),
        Kind::Bee => (16.0, 16.0, Vec2::ZERO),
    }
}

/// Far away what is small is drawn larger than it is, or a rabbit would be five brown pixels in a brown field: true to life within six
/// metres, and up to four tenths more from there on.
pub fn grown(kind: Kind, away: f32) -> f32 {
    let (far, _, shadow) = reach(kind);
    if far > 18.0 || shadow.x == 0.0 { 1.0 } else { 1.0 + 0.4 * ((away - 6.0) / 18.0).clamp(0.0, 1.0) }
}

impl Shapes {
    pub fn model(&self, kind: Kind, coat: u8) -> &Model {
        if kind == Kind::Deer && coat.is_multiple_of(4) { &self.stag } else { &self.models[kind as usize] }
    }

    /// Draws an animal, unless it is out of sight.
    pub fn draw(&self, c: &Creature, eye: &Eye, out: &mut Batch) {
        let (far, most, shadow) = reach(c.kind);
        let Some(away) = eye.sees(c.at, most) else { return };
        let model = self.model(c.kind, c.coat);
        let paint = &self.paints[c.kind as usize][usize::from(c.coat % 4)];
        let mut places = joints(c, model, eye.time);
        let grown = grown(c.kind, away);
        if grown > 1.0 {
            // About the place it stands on.
            let larger = Affine3A::from_scale_rotation_translation(Vec3::splat(grown), Quat::IDENTITY, c.at * (1.0 - grown));
            places.iter_mut().for_each(|p| *p = larger * *p);
        }
        match &model.ball {
            Some(ball) if c.pose == Pose::Curl => out.painted(ball, &places[0], paint),
            _ => {
                for part in if away < far { &model.near } else { &model.far } {
                    out.painted(part, &places[part.joint], paint);
                }
            }
        }
        if c.loot && away < most {
            // Something that glitters, held before the mouth.
            let (ring, nose) = (loot(), if c.kind.rig() == Rig::Four { 2 } else { 0 });
            let at = Affine3A::from_translation(Vec3::new(0.0, -0.05, 0.13) * c.size);
            out.part(&ring, &(places[nose] * at));
        }
        if let Some(ground) = c.ground.filter(|_| away < far * 2.0 && shadow.x > 0.0) {
            let high = 1.0 - (c.at.y - ground) / 3.0;
            if high > 0.05 {
                let wide = if c.pose == Pose::Limp { 1.4 } else { 1.0 };
                out.blob(lift(c.here(), ground + 0.028), ahead(c.yaw), shadow * c.size * grown * high.min(1.0) * wide);
            }
        }
    }
}

/// What a raccoon carries off: a wristwatch on a light strap, big enough to be seen.
pub fn loot() -> Part {
    let mut part = Part::default();
    part.block(Vec3::ZERO, Vec3::new(0.17, 0.035, 0.03), 0xe8e2d0, 0);
    part.block(Vec3::Z * 0.012, Vec3::new(0.06, 0.06, 0.03), 0xf2cf52, 13);
    part
}
