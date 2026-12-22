//! Keeps the camera of somebody on foot out of the vehicles that stand about. The city's solids know nothing of them: cars push
//! cars and people by rules of their own. Here each model is a few boxes, measured once on its mesh, and the camera's arm needs a
//! free line and a free place at its end. It may look over a low car, but never out of one.
//!
//! What it costs: one distance per vehicle, then some rays against the boxes of the few that are within reach. Nothing is allocated.

use crate::car::{Car, Model};
use bevy::math::{Quat, Vec3};

/// The mesh is measured in this many pieces from end to end.
const PIECES: usize = 20;
/// Neighbours that differ by less than this in height and in half width are one box.
const ALIKE: (f32, f32) = (0.3, 0.2);
/// What moves faster than this, metres a second, is past before the camera has made way for it.
pub const PASSING: f32 = 2.0;
/// Room round the line from the player to the camera, and round the camera itself: enough for the corners of the picture.
pub const SIGHT: Vec3 = Vec3::new(0.1, 0.04, 0.1);
pub const EYE: Vec3 = Vec3::splat(0.16);

/// A box in the model's own frame.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub middle: Vec3,
    pub half: Vec3,
}

/// The boxes round a mesh, down to the road: nobody films from under a car.
pub fn parts(triangles: &[[Vec3; 3]]) -> Vec<Part> {
    let ends = triangles.iter().flatten().fold((f32::MAX, f32::MIN), |e, p| (e.0.min(p.z), e.1.max(p.z)));
    if ends.0 >= ends.1 {
        return Vec::new();
    }
    let long = (ends.1 - ends.0) / PIECES as f32;
    // Height and half width of each piece.
    let mut sizes = [(0.0f32, 0.0f32); PIECES];
    for t in triangles {
        let low = t[0].z.min(t[1].z).min(t[2].z);
        let high = t[0].z.max(t[1].z).max(t[2].z);
        let piece = |z: f32| (((z - ends.0) / long).max(0.0) as usize).min(PIECES - 1);
        for (i, size) in sizes.iter_mut().enumerate().take(piece(high) + 1).skip(piece(low)) {
            let from = ends.0 + i as f32 * long;
            // The highest and the widest point of a triangle's part in here lies on one of its edges.
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let deep = b.z - a.z;
                let at = |z: f32| ((z - a.z) / deep).clamp(0.0, 1.0);
                let (s, e) = if deep.abs() < 1e-5 { (0.0, 1.0) } else { (at(from), at(from + long)) };
                for p in [a.lerp(b, s), a.lerp(b, e)] {
                    if p.z >= from - 1e-3 && p.z <= from + long + 1e-3 {
                        *size = (size.0.max(p.y), size.1.max(p.x.abs()));
                    }
                }
            }
        }
    }
    let mut parts = Vec::new();
    let mut first = 0;
    while first < PIECES {
        let (mut least, mut most) = (sizes[first], sizes[first]);
        let mut end = first + 1;
        while end < PIECES {
            let s = sizes[end];
            let (l, m) = ((least.0.min(s.0), least.1.min(s.1)), (most.0.max(s.0), most.1.max(s.1)));
            if m.0 - l.0 > ALIKE.0 || m.1 - l.1 > ALIKE.1 {
                break;
            }
            (least, most) = (l, m);
            end += 1;
        }
        if most.0 > 0.0 {
            let half = Vec3::new(most.1, most.0 / 2.0, (end - first) as f32 * long / 2.0);
            parts.push(Part { middle: Vec3::new(0.0, half.y, ends.0 + first as f32 * long + half.z), half });
        }
        first = end;
    }
    parts
}

/// When a ray enters and leaves a box grown by `grow`. One that begins closer to the box than that meets a box that has grown
/// less, so it is never taken for being inside.
fn cross(part: &Part, from: Vec3, way: Vec3, most: f32, grow: Vec3) -> Option<(f32, f32)> {
    let d = from - part.middle;
    let off = ((d.abs() - part.half) / grow).max_element();
    if off <= 0.0 {
        return None;
    }
    let half = part.half + grow * (off * 0.9).min(1.0);
    let way = Vec3::select(way.abs().cmplt(Vec3::splat(1e-6)), Vec3::splat(1e-6), way);
    let (a, b) = ((-half - d) / way, (half - d) / way);
    let (near, far) = (a.min(b).max_element(), a.max(b).min_element());
    (near <= far && far > 0.0 && near < most).then_some((near.max(0.0), far))
}

/// A vehicle that stands near the player.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    model: usize,
    at: Vec3,
    /// From the world into the model's frame.
    back: Quat,
}
impl Stand {
    pub fn new(model: usize, car: &Car, shape: &Model) -> Stand {
        // On its side or its roof the model lies beside its place, as it is drawn.
        let off = Quat::from_rotation_y(car.yaw) * car.tip.offset(&shape.hull).extend(0.0);
        Stand { model, at: car.position + off, back: car.rotation().inverse() }
    }

    /// Whether any of it is within `reach` of a place, roughly.
    pub fn near(car: &Car, shape: &Model, place: Vec3, reach: f32) -> bool {
        let away = car.position - place;
        let all = reach + shape.size[2] * 0.6 + shape.size[0] * 0.5;
        away.x * away.x + away.z * away.z < all * all
    }
}

/// Everything that stands within reach of the camera.
#[derive(Clone, Copy)]
pub struct Stands<'a> {
    pub all: &'a [Stand],
    pub models: &'a [Model],
}
impl Stands<'_> {
    /// The boxes a ray may meet, with the ray in their frame. Whoever is in a car, or getting in, looks out of it.
    fn met(&self, from: Vec3, way: Vec3, mut see: impl FnMut(&Part, Vec3, Vec3)) {
        for s in self.all {
            let parts = &self.models[s.model].parts;
            let own = s.back * (from - s.at);
            if parts.iter().any(|p| (own - p.middle).abs().cmple(p.half).all()) {
                continue;
            }
            let way = s.back * way;
            parts.iter().for_each(|p| see(p, own, way));
        }
    }

    /// How far something this thick gets.
    pub fn sweep(&self, from: Vec3, way: Vec3, most: f32, thick: Vec3) -> f32 {
        let mut room = most;
        self.met(from, way, |p, from, way| {
            if let Some((near, _)) = cross(p, from, way, room, thick) {
                room = near;
            }
        });
        room
    }

    /// How far off the camera can stay: it sees the player, and it is in nothing.
    pub fn arm(&self, from: Vec3, way: Vec3, most: f32) -> f32 {
        let mut room = most;
        self.met(from, way, |p, from, way| {
            if let Some((near, _)) = cross(p, from, way, room, SIGHT) {
                room = cross(p, from, way, near, EYE).map_or(near, |wide| wide.0);
            }
        });
        // Out of one box may be into its neighbour.
        for _ in 0..8 {
            let before = room;
            self.met(from, way, |p, from, way| {
                if let Some((near, far)) = cross(p, from, way, room, EYE)
                    && far > room
                {
                    room = near;
                }
            });
            if room == before {
                break;
            }
        }
        room
    }
}

#[cfg(test)]
mod tests;
