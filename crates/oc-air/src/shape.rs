//! What is drawn, as plain arrays in the layout of core's one material: aircraft from their files, the places from their boxes, the
//! windsocks and the parachute from numbers.

use crate::{
    flight::Craft,
    places::{self, Brick, Look, PLAIN},
};
use glam::{Mat3, Quat, Vec2, Vec3};
use serde::Deserialize;

/// Core's vertex code for a skin whose alpha tells paint and lamps, as on the cars.
pub const SKIN: u8 = 6;
/// The same, but about half of the pixels are left out: panes.
pub const PANE: u8 = 10;
/// What turning blades look like. The low eight bits of the `MeshTag` say how much of them one sees, see [`haze`].
pub const DISC: u8 = 12;
/// A rotor slower than the first shows blades only, one faster than the second only the round they go through.
pub const BLURRED: (f32, f32) = (0.2, 0.45);
/// A tile of the city's textures covers this many metres.
const TILE: f32 = 8.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub at: Vec<[f32; 3]>,
    /// The normal, and the texture layer.
    pub normal: Vec<[i8; 4]>,
    pub uv: Vec<[f32; 2]>,
    /// The colour and the code.
    pub colour: Vec<[u8; 4]>,
    pub index: Vec<u32>,
}

impl Shape {
    fn point(&mut self, at: Vec3, n: Vec3, uv: Vec2, (colour, code, layer): (u32, u8, u8)) -> u32 {
        let n = (n * 127.0).round();
        self.at.push(at.to_array());
        self.normal.push([n.x as i8, n.y as i8, n.z as i8, layer as i8]);
        self.uv.push(uv.to_array());
        self.colour.push([(colour >> 16) as u8, (colour >> 8) as u8, colour as u8, code]);
        self.at.len() as u32 - 1
    }

    /// Three or four corners, counter-clockwise from outside, all with one colour.
    fn face(&mut self, corners: &[Vec3], uv: impl Fn(Vec3) -> Vec2, paint: (u32, u8, u8)) {
        let n = (corners[1] - corners[0]).cross(corners[corners.len() - 1] - corners[0]).normalize_or(Vec3::Y);
        let first = self.at.len() as u32;
        for &c in corners {
            self.point(c, n, uv(c), paint);
        }
        for i in 1..corners.len() as u32 - 1 {
            self.index.extend([first, first + i, first + i + 1]);
        }
    }

    /// A box, its texture in metres. What lies flat shows only its top.
    pub fn brick(&mut self, b: &Brick) {
        let axes = Mat3::from_rotation_y(b.yaw);
        let (x, y, z, h) = (axes.x_axis, axes.y_axis, axes.z_axis, b.size / 2.0);
        let paint = (b.colour, b.code, b.look as u8);
        let faces = [
            (y, x, -z, h.y, h.x, h.z),
            (x, -z, y, h.x, h.z, h.y),
            (-x, z, y, h.x, h.z, h.y),
            (z, x, y, h.z, h.x, h.y),
            (-z, -x, y, h.z, h.x, h.y),
            (-y, x, z, h.y, h.x, h.z),
        ];
        // Paint and paving is thinner than anything that stands.
        let shown = if b.size.y <= 0.04 { 1 } else { 6 };
        for (n, u, v, out, wide, high) in &faces[..shown] {
            let on = b.at + *n * *out;
            let (u2, v2) = (*u * *wide, *v * *high);
            let uv = |p: Vec3| if shown == 1 { Vec2::new(p.x, p.z) } else { Vec2::new(p.dot(*u), -p.dot(*v)) } / TILE;
            self.face(&[on - u2 - v2, on + u2 - v2, on + u2 + v2, on - u2 + v2], uv, paint);
        }
    }

    /// Whether one sees through some of it: glass, or turning blades.
    pub fn is_sheer(&self) -> bool {
        self.colour.iter().any(|c| matches!(c[3], PANE | DISC))
    }
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.at.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(Vec3::from(*p)), h.max(Vec3::from(*p))))
    }
}

// ---- aircraft -----------------------------------------------------------------------------------------------------------

/// A piece of an aircraft that turns by itself.
#[derive(Clone, Debug, Deserialize)]
pub struct Part {
    pub name: String,
    pub pivot: Vec3,
    pub axis: Vec3,
    /// Triangles: place, normal, place on the skin.
    pub vertices: Vec<[f32; 8]>,
}

/// The drawing in `assets/aircraft/<id>.json`.
pub fn read(json: &str) -> Result<Vec<Part>, String> {
    #[derive(Deserialize)]
    struct File {
        parts: Vec<Part>,
    }
    let parts = serde_json::from_str::<File>(json).map_err(|e| e.to_string())?.parts;
    let whole = |p: &Part| !p.vertices.is_empty() && p.vertices.len().is_multiple_of(3) && (p.axis.length() - 1.0).abs() < 0.01;
    match parts.iter().find(|p| !whole(p)) {
        Some(p) => Err(format!("part {} is broken", p.name)),
        None => Ok(parts),
    }
}

/// A part of an aircraft's file that stands for turning blades: only its size, its place and the colour of the tips are used.
#[derive(Clone, Debug)]
pub struct Swept {
    /// Triangles near the axis, such as a spinner. They stay as they are.
    pub solid: Vec<[f32; 8]>,
    /// The square about the pivot in which the round is drawn, and its texture coordinates.
    pub corners: [Vec3; 4],
    pub uvs: [Vec2; 4],
    /// Where on the skin the tips have their colour.
    pub colour: [u8; 3],
}
impl Swept {
    pub fn of(vertices: &[[f32; 8]], pivot: Vec3, axis: Vec3) -> Swept {
        let at = |v: &[f32; 8]| Vec3::new(v[0], v[1], v[2]) - pivot;
        let out = |t: &[[f32; 8]]| t.iter().map(|v| at(v).reject_from(axis).length()).fold(0.0, f32::max);
        let radius = out(vertices);
        let (mut solid, mut tip, mut along) = (Vec::new(), Vec2::ZERO, 0.0);
        for t in vertices.chunks_exact(3) {
            let reach = out(t);
            if reach < 0.3 * radius {
                solid.extend_from_slice(t);
            } else if reach > radius - 0.01 {
                tip = t.iter().map(|v| Vec2::new(v[6], v[7])).sum::<Vec2>() / 3.0;
                along = at(&t[0]).dot(axis);
            }
        }
        let (a, b) = axis.normalize_or(Vec3::Y).any_orthonormal_pair();
        let uvs = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(Vec2::from);
        let byte = |v: f32| (v.rem_euclid(1.0) * 255.0).round() as u8;
        Swept { solid, corners: uvs.map(|p| (a * p.x + b * p.y) * radius + axis * along), uvs, colour: [byte(tip.x), byte(tip.y), 0] }
    }
}
/// How much one sees of the round at this speed of the rotor, for the `MeshTag`.
pub fn haze(rotor: f32) -> u32 {
    let t = ((rotor - BLURRED.0) / 0.4).clamp(0.0, 1.0);
    (t * 255.0) as u32
}

impl Part {
    pub fn is_blur(&self) -> bool {
        matches!(self.name.as_str(), "rotor_blur" | "propeller_blur")
    }

    /// About its pivot, with the skin on `layer`; without a skin in plain colours.
    pub fn shape(&self, layer: Option<u8>) -> Shape {
        let mut out = Shape::default();
        let paint = match (layer, self.name.as_str()) {
            (Some(l), "glass") => (0xffffff, PANE, l),
            (Some(l), _) => (0xffffff, SKIN, l),
            (None, "glass") => (0x3a5560, PANE, Look::Plain as u8),
            (None, "body") => (0xffffff, PLAIN, Look::Plain as u8),
            (None, _) => (0x4a4e52, PLAIN, Look::Plain as u8),
        };
        let swept = self.is_blur().then(|| Swept::of(&self.vertices, self.pivot, self.axis));
        for v in swept.as_ref().map_or(&self.vertices, |s| &s.solid) {
            let i = out.point(Vec3::new(v[0], v[1], v[2]) - self.pivot, Vec3::new(v[3], v[4], v[5]), Vec2::new(v[6], v[7]), paint);
            out.index.push(i);
        }
        if let Some(s) = swept {
            let [r, g, b] = s.colour.map(u32::from);
            // From both sides.
            for (n, order) in [(self.axis, [0, 1, 2, 0, 2, 3]), (-self.axis, [0, 2, 1, 0, 3, 2])] {
                let first = out.at.len() as u32;
                for (corner, uv) in s.corners.into_iter().zip(s.uvs) {
                    out.point(corner, n, uv, (r << 16 | g << 8 | b, DISC, paint.2));
                }
                out.index.extend(order.map(|i| first + i));
            }
        }
        out
    }

    /// Whether it is drawn now. While a rotor gathers speed its blades fade into their blur.
    pub fn shown(&self, rotor: f32) -> bool {
        match self.name.as_str() {
            _ if self.is_blur() => rotor > BLURRED.0,
            "main_rotor" | "tail_rotor" | "propeller" | "propeller_left" | "propeller_right" => rotor <= BLURRED.1,
            _ => true,
        }
    }

    /// How far it is turned about its axis.
    pub fn angle(&self, m: &Moving) -> f32 {
        match self.name.as_str() {
            "main_rotor" | "tail_rotor" | "rotor_blur" => m.blades,
            "propeller" | "propeller_left" | "propeller_blur" => m.blades * 1.7,
            "propeller_right" => -m.blades * 1.7,
            // Positive is the trailing edge up: up on the left leans it to the left.
            "aileron_left" => m.bank * 0.42,
            "aileron_right" => -m.bank * 0.42,
            "elevator" => -m.nose * 0.4,
            "rudder" => -m.yaw * 0.45,
            "wheel" => m.rolled / 0.3,
            _ => 0.0,
        }
    }
}

/// What turns on an aircraft, smoothed for the drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moving {
    pub blades: f32,
    pub nose: f32,
    pub bank: f32,
    pub yaw: f32,
    /// Metres the wheels have rolled.
    pub rolled: f32,
}
impl Moving {
    pub fn follow(&mut self, craft: &Craft, dt: f32) {
        use std::f32::consts::TAU;
        // Slower than real, or it would seem to stand still between two pictures.
        self.blades = (self.blades + craft.rotor * 17.0 * dt) % (TAU * 10.0);
        let k = (9.0 * dt).min(1.0);
        self.nose += (craft.sticks.nose - self.nose) * k;
        self.bank += (craft.sticks.bank - self.bank) * k;
        self.yaw += (craft.sticks.yaw - self.yaw) * k;
        if craft.touching {
            self.rolled = (self.rolled + craft.velocity.dot(craft.nose()) * dt) % (TAU * 0.3 * 100.0);
        }
    }
}

/// A plain model for an aircraft whose file is missing: its boxes.
pub fn stand_in(spec: &crate::spec::Spec) -> Vec<Part> {
    let mut boxes = Shape::default();
    for b in &spec.solids {
        boxes.brick(&Brick { at: b.at, size: b.half * 2.0, ..places::post(Vec3::ZERO, 1.0, 0xffffff) });
    }
    let vertex = |i: &u32| {
        let (p, n) = (boxes.at[*i as usize], boxes.normal[*i as usize]);
        [p[0], p[1], p[2], n[0] as f32 / 127.0, n[1] as f32 / 127.0, n[2] as f32 / 127.0, 0.0, 0.0]
    };
    vec![Part { name: "body".into(), pivot: Vec3::ZERO, axis: Vec3::Y, vertices: boxes.index.iter().map(vertex).collect() }]
}

// ---- places, windsocks, parachutes --------------------------------------------------------------------------------------

/// Everything that is built, in pieces small enough to be left out when far away. With the middle of each.
pub fn built() -> Vec<(Shape, Vec3)> {
    const PIECE: f32 = 130.0;
    let mut pieces: std::collections::BTreeMap<(i32, i32), Shape> = Default::default();
    for b in places::bricks().iter().filter(|b| b.seen) {
        let key = ((b.at.x / PIECE).floor() as i32, (b.at.z / PIECE).floor() as i32);
        pieces.entry(key).or_default().brick(b);
    }
    pieces
        .into_values()
        .map(|s| {
            let (low, high) = s.bounds();
            (s, (low + high) / 2.0)
        })
        .collect()
}

/// A sock that hangs from its ring at the origin along +z, in five rings of red and white.
pub fn windsock() -> Shape {
    let mut out = Shape::default();
    let ring = |i: usize| {
        let r = 0.32 - 0.035 * i as f32;
        [(-r, -r), (r, -r), (r, r), (-r, r)].map(|(x, y)| Vec3::new(x, y, 0.1 + i as f32 * 0.42))
    };
    for i in 0..5 {
        let (a, b) = (ring(i), ring(i + 1));
        let paint = (if i % 2 == 0 { 0xd8482f } else { 0xeae6da }, PLAIN, Look::Plain as u8);
        for k in 0..4 {
            let j = (k + 1) % 4;
            out.face(&[a[k], a[j], b[j], b[k]], |_| Vec2::ZERO, paint);
            out.face(&[a[k], b[k], b[j], a[j]], |_| Vec2::ZERO, paint);
        }
    }
    out
}

/// How a sock hangs in the wind: its turn.
pub fn blown(wind: Vec2, seconds: f32) -> Quat {
    let speed = wind.length();
    let yaw = if speed > 0.2 { wind.x.atan2(wind.y) } else { 0.6 };
    let droop = 1.35 * (1.0 - (speed / 9.0).min(1.0)) + 0.06 * (seconds * (2.0 + speed * 0.6)).sin();
    Quat::from_rotation_y(yaw + 0.05 * (seconds * 1.7).sin()) * Quat::from_rotation_x(droop)
}

/// An open canopy with its lines, over a person whose feet are at the origin and who looks along +z.
pub fn canopy() -> Shape {
    let mut out = Shape::default();
    let paint = |i: usize| (if i.is_multiple_of(2) { 0xd8842f } else { 0xe9e2cf }, PLAIN, Look::Plain as u8);
    const CELLS: usize = 8;
    let rib = |i: usize, z: f32, up: f32| {
        let a = (i as f32 / CELLS as f32 - 0.5) * 1.9;
        Vec3::new(a.sin() * 3.9, 3.6 + a.cos() * 2.9 + up, z)
    };
    for i in 0..CELLS {
        let (front, back, drop) = (0.95, -1.05, 0.22);
        let (a, b, c, d) = (rib(i, front, drop), rib(i + 1, front, drop), rib(i + 1, back, 0.0), rib(i, back, 0.0));
        out.face(&[a, b, c, d], |_| Vec2::ZERO, paint(i));
        out.face(&[d, c, b, a], |_| Vec2::ZERO, (0xa8693a, PLAIN, Look::Plain as u8));
    }
    // Lines from the harness to every second rib.
    let line = (0x2c2f33, PLAIN, Look::Plain as u8);
    for i in (0..=CELLS).step_by(2) {
        let hand = Vec3::new(if i < CELLS / 2 { -0.22 } else { 0.22 }, 1.45, 0.0);
        for z in [0.8, -0.9] {
            let top = rib(i, z, 0.0);
            let side = Vec3::new(0.02, 0.0, 0.02);
            out.face(&[hand - side, hand + side, top + side, top - side], |_| Vec2::ZERO, line);
            out.face(&[top - side, top + side, hand + side, hand - side], |_| Vec2::ZERO, line);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{IDS, Spec};

    #[test]
    fn every_file_gives_an_aircraft_with_its_moving_parts() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/aircraft");
        for id in IDS {
            let spec = Spec::built_in(id);
            let parts = read(&std::fs::read_to_string(folder.join(format!("{id}.json"))).unwrap()).unwrap();
            let count = |name: &str| parts.iter().filter(|p| p.name.starts_with(name)).count();
            assert_eq!(count("body"), 1, "{id}");
            if spec.is_heli() {
                assert_eq!((count("main_rotor"), count("tail_rotor"), count("rotor_blur")), (1, 1, 2), "{id}");
            } else {
                assert!(count("propeller") >= 2, "{id}");
            }
            // Blades, then their blur, and never neither. The blur is a few triangles that the shader thins out.
            let turning = |p: &&Part| ["rotor", "prop"].iter().any(|w| p.name.contains(w));
            for (rotor, blur) in [(0.0, false), (1.0, true)] {
                let shown: Vec<&Part> = parts.iter().filter(turning).filter(|p| p.shown(rotor)).collect();
                assert!(!shown.is_empty() && shown.iter().all(|p| p.is_blur() == blur), "{id}");
            }
            for p in parts.iter().filter(|p| p.is_blur()) {
                let s = p.shape(Some(15));
                let disc: Vec<usize> = (0..s.at.len()).filter(|i| s.colour[*i][3] == DISC).collect();
                assert_eq!(disc.len(), 8, "{id}");
                let reach = |v: &[f32; 8]| (Vec3::new(v[0], v[1], v[2]) - p.pivot).reject_from(p.axis).length();
                let radius = p.vertices.iter().map(reach).fold(0.0, f32::max);
                assert!(disc.iter().all(|i| (Vec3::from(s.at[*i]).length() - radius * 2f32.sqrt()).abs() < 0.1), "{id}");
            }
            assert!(parts.iter().all(|p| p.shape(Some(15)).is_sheer() == (p.is_blur() || p.name == "glass")), "{id}");
            let s = parts[0].shape(Some(15));
            assert!(s.index.len() > 1000 && s.normal[0][3] == 15 && s.colour[0][3] == SKIN, "{id}");
            assert!(!stand_in(&spec)[0].vertices.is_empty());
        }
        // The trailing edges: stick to the left lifts the left one, pulling lifts the elevator.
        let part = |name: &str| Part { name: name.into(), pivot: Vec3::ZERO, axis: Vec3::X, vertices: vec![] };
        let m = Moving { bank: 1.0, nose: -1.0, ..Default::default() };
        assert!(part("aileron_left").angle(&m) > 0.0 && part("aileron_right").angle(&m) < 0.0 && part("elevator").angle(&m) > 0.0);
    }

    #[test]
    fn faces_look_outwards_and_the_places_are_cheap() {
        // Seen from outside, the corners of every face go round against the clock: the normal agrees with the way from the middle.
        let mut s = Shape::default();
        s.brick(&Brick { yaw: 0.7, size: Vec3::new(2.0, 3.0, 4.0), at: Vec3::ZERO, ..places::post(Vec3::ZERO, 1.0, 0) });
        for t in s.index.chunks_exact(3) {
            let p = |i: usize| Vec3::from(s.at[t[i] as usize]);
            let n = (p(1) - p(0)).cross(p(2) - p(0));
            assert!(n.dot(p(0) + p(1) + p(2)) > 0.0, "a face looks inwards");
        }
        let all = built();
        let triangles: usize = all.iter().map(|(s, _)| s.index.len() / 3).sum();
        assert!(triangles < 12_000 && all.len() < 40, "{triangles} triangles in {} pieces", all.len());
        for (s, _) in all.iter().map(|(s, m)| (s, m)).chain([(&windsock(), &Vec3::ZERO), (&canopy(), &Vec3::ZERO)]) {
            assert!(s.at.iter().flatten().all(|v| v.is_finite()) && s.index.iter().all(|i| (*i as usize) < s.at.len()));
        }
    }
}
