//! What is under a car: floor pan, frame, engine, exhaust, axles and drive shaft, worked out from the measures of its model.
//!
//! The meshes of the cars end in a flat dark face. [`of`] feels that face from below, lays a pan a finger's breadth under it, and
//! hangs the parts there that such a car has: a low one has a smooth floor and fins, a lorry a frame with a tank at its side.
//! Nothing comes near the road, and beside the wheels it is narrow enough for them to turn.
//!
//! It is only seen when a car lies on its side or roof or jumps, so nobody draws it before that.

use crate::cut::Vertex;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

#[cfg(test)]
mod tests;

/// What it needs to know of a model.
#[derive(Clone, Copy, Debug)]
pub struct Under<'a> {
    pub vertices: &'a [Vertex],
    /// Width, height, length.
    pub size: Vec3,
    /// Rear and front end.
    pub z: [f32; 2],
    /// Front left, front right, rear left, rear right, each at its hub.
    pub wheels: [[f32; 3]; 4],
    pub radius: f32,
    /// The furthest its front wheels turn, radians.
    pub steer: f32,
    /// Share of the drive on the rear axle.
    pub rear_drive: f32,
}

/// Four corners, counter-clockwise from outside. The colour is 0xRRGGBB, times twice the [`texel`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub at: [Vec3; 4],
    pub uv: [Vec2; 4],
    pub colour: u32,
}

/// How a car is built, as far as one sees it from below.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    /// A body that carries itself.
    Shell,
    /// The same, tall, with leaf springs and a spare wheel behind.
    Van,
    /// The same, low, with a covered floor.
    Sport,
    /// A body on a frame: lorries, buses, cars for rough ground.
    Frame,
    /// Armour on tracks.
    Tracks,
}

/// Side of the texture in texels, and the metres it covers.
pub const TEXELS: usize = 128;
pub const COVERS: f32 = 4.0;

/// From the body to the pan.
const GAP: f32 = 0.025;
/// The pan is felt this often along the car.
const STEP: f32 = 0.1;
/// Nothing hangs lower than this above the road, or further than this below the lowest place of the body.
const ROAD: f32 = 0.08;
const HANGS: f32 = 0.08;

const PAN: u32 = 0x5a5c60;
const COVER: u32 = 0x484a4f;
const ARMOUR: u32 = 0x56594a;
const FRAME: u32 = 0x4b4a4a;
const CAST: u32 = 0x92959a;
const STEEL: u32 = 0x85837e;
const PIPE: u32 = 0x8c7767;
const DRUM: u32 = 0x949089;
const AXLE: u32 = 0x45464a;
const TANK: u32 = 0x3c3e44;
const RUBBER: u32 = 0x2a2b2f;

/// The pan at one place along the car.
#[derive(Clone, Copy, Debug)]
struct Rib {
    z: f32,
    /// Heights in the middle and beside it.
    middle: f32,
    side: f32,
    /// Half width.
    edge: f32,
}

struct Shop<'a> {
    car: Under<'a>,
    /// The triangles that look down, as corners.
    down: Vec<[Vec3; 3]>,
    ribs: Vec<Rib>,
    /// Half width of a beam along the middle that hangs lower than what is beside it, or 0.
    spine: f32,
    /// The lowest anything may hang.
    clear: f32,
    faces: Vec<Face>,
}

/// Everything under a car.
pub fn of(car: &Under) -> Vec<Face> {
    let mut shop = Shop::new(*car);
    if shop.ribs.len() < 2 {
        return Vec::new();
    }
    let build = shop.build();
    shop.pan(match build {
        Build::Sport => COVER,
        Build::Tracks => ARMOUR,
        _ => PAN,
    });
    match build {
        Build::Shell | Build::Sport | Build::Van => shop.shell(build),
        Build::Frame => shop.frame(),
        Build::Tracks => shop.tracks(),
    }
    shop.faces
}

/// How a car is built.
pub fn build(car: &Under) -> Build {
    Shop::new(*car).build()
}

impl<'a> Shop<'a> {
    fn new(car: Under<'a>) -> Shop<'a> {
        let corners = car.vertices.chunks_exact(3).map(|t| [0, 1, 2].map(|i| Vec3::new(t[i][0], t[i][1], t[i][2])));
        let down = corners.filter(|[a, b, c]| (*b - *a).cross(*c - *a).y < -1e-6).collect();
        let mut shop = Shop { car, down, ribs: Vec::new(), spine: 0.0, clear: ROAD, faces: Vec::new() };
        let count = ((car.z[1] - car.z[0] - 0.1) / STEP) as usize;
        let places: Vec<f32> = (0..=count).map(|i| car.z[0] + 0.05 + (car.z[1] - car.z[0] - 0.1) * i as f32 / count as f32).collect();
        // Across, every five centimetres.
        let across = (car.size.x * 0.5 / 0.05) as usize;
        // Between two places the body may dip for a hand's breadth.
        let felt: Vec<Vec<f32>> = (places.iter())
            .map(|z| {
                let mut row = vec![f32::MAX; across];
                for z in [-1.0, 0.0, 1.0].map(|k| z + k * STEP / 3.0) {
                    let crossed = |t: &&[Vec3; 3]| t.iter().any(|p| p.z <= z) && t.iter().any(|p| p.z >= z);
                    let near: Vec<&[Vec3; 3]> = shop.down.iter().filter(crossed).collect();
                    for (i, low) in row.iter_mut().enumerate() {
                        *low = low.min(lowest(near.iter().copied(), i as f32 * 0.05 + 0.003, z));
                    }
                }
                row
            })
            .collect();
        let higher = |i: usize| felt.iter().filter(|f| f[i] - f[0] > 0.12 && f[i] < f32::MAX).count() * 4 > felt.len();
        let beside = (3..across.min(14)).find(|i| higher(*i));
        shop.spine = beside.map_or(0.0, |i| i as f32 * 0.05);
        let split = beside.map_or(0, |i| i - 1);
        let ribs: Vec<Rib> = (places.iter().zip(&felt))
            .map(|(z, f)| {
                // As far out as the body has a bottom of about this height.
                let whole = f[0].min(f[split + 1]);
                let wide = (0..across).take_while(|i| f[*i] < whole + 0.6 && f[*i] > whole - 0.1).count();
                let edge = (wide as f32 * 0.05 - 0.08).min(shop.beside_wheels(*z));
                let end = ((edge / 0.05) as usize + 1).clamp(split + 1, across);
                let least = |of: &[f32]| of.iter().copied().fold(f32::MAX, f32::min);
                let middle = least(&f[..=split]);
                Rib { z: *z, middle, side: least(&f[split + 1..end.max(split + 2)]), edge }
            })
            .collect();
        // Never above what is a step further on, so that no corner of the body comes through.
        shop.ribs = (0..ribs.len())
            .map(|i| {
                let near = &ribs[i.saturating_sub(1)..(i + 2).min(ribs.len())];
                let least = |of: fn(&Rib) -> f32| near.iter().map(of).fold(f32::MAX, f32::min);
                Rib { z: ribs[i].z, middle: least(|r| r.middle) - GAP, side: least(|r| r.side) - GAP, edge: least(|r| r.edge) }
            })
            .collect();
        // A slanting tail may have no bottom at its very end.
        shop.ribs.retain(|r| r.middle < car.size.y && r.side < car.size.y && r.edge > 0.15);
        let lowest = shop.ribs.iter().map(|r| r.middle.min(r.side)).fold(f32::MAX, f32::min);
        shop.clear = (lowest - HANGS).max(ROAD);
        shop
    }

    fn build(&self) -> Build {
        let lowest = self.car.vertices.iter().map(|v| v[1]).fold(f32::MAX, f32::min);
        let mut floors: Vec<f32> = self.ribs.iter().map(|r| r.middle).collect();
        floors.sort_by(f32::total_cmp);
        let floor = floors.get(floors.len() / 3).copied().unwrap_or(0.0);
        let size = self.car.size;
        // Beside a frame the floor is far higher.
        let mut beside: Vec<f32> = self.ribs.iter().map(|r| r.side - r.middle).collect();
        beside.sort_by(f32::total_cmp);
        let deep = beside.get(beside.len() * 3 / 4).copied().unwrap_or(0.0);
        match () {
            _ if lowest < 0.05 => Build::Tracks,
            _ if deep > 0.33 || floor > 0.33 || size.z > 5.8 => Build::Frame,
            _ if size.y > 2.1 => Build::Van,
            _ if size.y < 1.3 => Build::Sport,
            _ => Build::Shell,
        }
    }

    fn axle(&self, rear: bool) -> f32 {
        self.car.wheels[if rear { 2 } else { 0 }][2]
    }
    /// Half the track, to the middle of the tyre.
    fn track(&self, rear: bool) -> f32 {
        self.car.wheels[if rear { 2 } else { 0 }][0].abs()
    }
    fn tyre(&self) -> f32 {
        tyre(self.car.radius)
    }

    /// How far out there is room between the wheels.
    fn beside_wheels(&self, z: f32) -> f32 {
        let mut room = f32::MAX;
        for rear in [false, true] {
            if (z - self.axle(rear)).abs() < self.car.radius + 0.14 {
                let turned = if rear { 0.0 } else { self.car.radius * self.car.steer.min(0.7).sin() };
                room = room.min(self.track(rear) - self.tyre() - turned - 0.05);
            }
        }
        room.max(0.2)
    }

    /// The height of the pan over a place: the lowest within a step of it.
    fn floor(&self, x: f32, z: f32) -> f32 {
        let near = self.ribs.iter().filter(|r| (r.z - z).abs() < STEP * 1.05);
        let floor = near.map(|r| if x.abs() < self.spine { r.middle } else { r.side }).fold(f32::MAX, f32::min);
        if floor < f32::MAX { floor } else { self.clear + 0.1 }
    }

    // ---- shapes ---------------------------------------------------------------------------------------------------------

    fn face(&mut self, at: [Vec3; 4], uv: [Vec2; 4], colour: u32) {
        self.faces.push(Face { at, uv: uv.map(|v| v / COVERS), colour });
    }

    /// A box between two corners.
    fn slab(&mut self, a: Vec3, b: Vec3, colour: u32) {
        let (a, b) = (a.min(b), a.max(b));
        let p = |x: bool, y: bool, z: bool| {
            let pick = |up: bool, i: usize| if up { b[i] } else { a[i] };
            Vec3::new(pick(x, 0), pick(y, 1), pick(z, 2))
        };
        let (o, i) = (false, true);
        // The top is under the pan or against it.
        for (at, u, v) in [
            ([p(o, o, o), p(i, o, o), p(i, o, i), p(o, o, i)], 0, 2),
            ([p(i, o, o), p(i, i, o), p(i, i, i), p(i, o, i)], 1, 2),
            ([p(o, o, o), p(o, o, i), p(o, i, i), p(o, i, o)], 1, 2),
            ([p(o, o, i), p(i, o, i), p(i, i, i), p(o, i, i)], 0, 1),
            ([p(o, o, o), p(o, i, o), p(i, i, o), p(i, o, o)], 0, 1),
            ([p(o, i, o), p(o, i, i), p(i, i, i), p(i, i, o)], 0, 2),
        ] {
            self.face(at, at.map(|q| Vec2::new(q[u], q[v])), colour);
        }
    }

    /// A tube along some points, closed at both ends. With four sides it is a square beam.
    fn tube(&mut self, path: &[Vec3], radius: f32, sides: usize, colour: u32) {
        let along = |i: usize| {
            let (a, b) = (path[i.saturating_sub(1)], path[(i + 1).min(path.len() - 1)]);
            (b - a).normalize_or(Vec3::Z)
        };
        let ring = |i: usize| -> Vec<Vec3> {
            let d = along(i);
            let side = if d.x.abs() > 0.9 { Vec3::Z } else { Vec3::X };
            let up = d.cross(side).normalize();
            let side = up.cross(d);
            (0..=sides)
                .map(|k| {
                    let turn = (k as f32 + 0.5) / sides as f32 * TAU;
                    path[i] + (side * turn.cos() + up * turn.sin()) * radius
                })
                .collect()
        };
        let round = TAU * radius / sides as f32;
        let mut far = 0.0;
        for i in 0..path.len().saturating_sub(1) {
            let (a, b) = (ring(i), ring(i + 1));
            let next = far + path[i].distance(path[i + 1]);
            for k in 0..sides {
                let (u, v) = (k as f32 * round, (k + 1) as f32 * round);
                let uv = [Vec2::new(u, far), Vec2::new(v, far), Vec2::new(v, next), Vec2::new(u, next)];
                self.face([a[k], a[k + 1], b[k + 1], b[k]], uv, colour);
            }
            far = next;
        }
        for (i, first) in [(0, true), (path.len() - 1, false)] {
            let r = ring(i);
            for k in (0..sides).step_by(2) {
                let (near, tip, far) = (r[k], r[k + 1], r[(k + 2) % sides]);
                let at = if first { [near, path[i], far, tip] } else { [near, tip, far, path[i]] };
                self.face(at, at.map(|p| Vec2::new(p.x, p.y)), colour);
            }
        }
    }

    /// A round thing that lies flat.
    fn disc(&mut self, middle: Vec3, radius: f32, high: f32, colour: u32) {
        self.tube(&[middle - Vec3::Y * high / 2.0, middle + Vec3::Y * high / 2.0], radius, 10, colour);
    }

    /// A way along the car just under the pan at `x`, never higher than `most`.
    fn way(&self, x: f32, from: f32, to: f32, radius: f32, most: f32) -> Vec<Vec3> {
        let count = ((to - from).abs() / STEP).ceil().max(1.0) as usize;
        let all: Vec<Vec3> = (0..=count)
            .map(|i| {
                let z = from + (to - from) * i as f32 / count as f32;
                Vec3::new(x, (self.floor(x, z) - radius * 0.8).min(most).max(self.clear + radius), z)
            })
            .collect();
        thinned(&all, |a, b, p| (a.y + (b.y - a.y) * (p.z - a.z) / (b.z - a.z) - p.y).abs() < 0.02)
    }

    // ---- parts ----------------------------------------------------------------------------------------------------------

    fn pan(&mut self, colour: u32) {
        let line = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let ribs = thinned(&self.ribs, |a, b, r| {
            let t = (r.z - a.z) / (b.z - a.z);
            let off = |of: fn(&Rib) -> f32| line(of(a), of(b), t) - of(r);
            off(|r| r.middle).abs() < 0.012 && off(|r| r.side).abs() < 0.012 && off(|r| r.edge).abs() < 0.03
        });
        let spine = self.spine;
        let mut far = 0.0;
        for pair in ribs.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let next = far + Vec2::new(b.z - a.z, b.side - a.side).length();
            let mut strip = |x: [f32; 4], y: [f32; 2]| {
                let at = [(x[0], y[0], a.z), (x[1], y[0], a.z), (x[2], y[1], b.z), (x[3], y[1], b.z)].map(Vec3::from);
                let uv = [far, far, next, next];
                self.face(at, [0, 1, 2, 3].map(|i| Vec2::new(at[i].x, uv[i])), colour);
            };
            if spine > 0.0 {
                // Between turned wheels there may be room for less than the beam.
                let (x, w) = (spine.min(a.edge), spine.min(b.edge));
                strip([-x, x, w, -w], [a.middle, b.middle]);
                if a.edge > x && b.edge > w {
                    strip([x, a.edge, b.edge, w], [a.side, b.side]);
                    strip([-a.edge, -x, -w, -b.edge], [a.side, b.side]);
                }
            } else {
                strip([-a.edge, a.edge, b.edge, -b.edge], [a.side, b.side]);
            }
            far = next;
        }
    }

    /// Engine and gearbox, between the front wheels. Returns where the gearbox ends.
    fn engine(&mut self) -> f32 {
        let (z, hub, room) = (self.axle(false), self.car.radius, self.beside_wheels(self.axle(false)));
        let bottom = self.floor(0.0, z - hub - 0.3).min(hub) - 0.03;
        let bottom = bottom.max(self.clear);
        let wide = (room * 0.62).min(0.36);
        // The beam that carries it, then the sump with its drain, then the gearbox, narrower to the back.
        self.slab(Vec3::new(-room, hub - 0.02, z + 0.12), Vec3::new(room, hub + 0.08, z + 0.24), FRAME);
        self.slab(Vec3::new(-wide, bottom, z - 0.30), Vec3::new(wide * 0.7, hub + 0.12, z + 0.16), CAST);
        self.slab(Vec3::new(-wide * 0.5, (bottom - 0.02).max(self.clear), z - 0.16), Vec3::new(0.0, bottom, z + 0.02), STEEL);
        let end = z - hub - 0.55;
        self.slab(Vec3::new(-0.14, bottom + 0.01, end), Vec3::new(0.14, hub + 0.1, z - 0.30), STEEL);
        end
    }

    /// Shafts or arms from the middle to the wheels.
    fn arms(&mut self, rear: bool) {
        let (z, hub) = (self.axle(rear), self.car.radius);
        let (inner, out) = (self.beside_wheels(z).min(0.42), self.track(rear) - self.tyre() * 0.6);
        for side in [-1.0, 1.0] {
            let at = |x: f32, y: f32, z: f32| Vec3::new(x * side, y, z);
            self.tube(&[at(inner * 0.4, hub, z), at(out, hub, z)], 0.032, 5, STEEL);
            // The lower arm, wide at the body and narrow at the wheel.
            for from in [-0.20, 0.17] {
                self.tube(&[at(inner * 0.85, hub - 0.07, z + from), at(out, hub - 0.09, z)], 0.026, 4, AXLE);
            }
        }
    }

    /// A stiff axle from wheel to wheel, with its gears in the middle where it drives.
    fn stiff(&mut self, rear: bool, driven: bool, thick: f32) {
        let (z, hub) = (self.axle(rear), self.car.radius);
        let out = self.track(rear) - self.tyre() * 0.6;
        self.tube(&[Vec3::new(-out, hub, z), Vec3::new(out, hub, z)], thick, 6, AXLE);
        if driven {
            let r = thick * 2.7;
            self.tube(&[-0.9, -0.45, 0.45, 0.9].map(|k| Vec3::new(k * r, hub, z)), r * 0.62, 6, AXLE);
            self.disc(Vec3::new(0.0, hub, z), r, r * 1.3, STEEL);
        }
    }

    /// Leaf springs over an axle, as far out as there is room.
    fn springs(&mut self, rear: bool) {
        let (z, hub) = (self.axle(rear), self.car.radius);
        let at = (self.beside_wheels(z) - 0.05).max(0.2);
        let long = (hub + 0.12).min(if rear { z - self.car.z[0] - 0.12 } else { self.car.z[1] - 0.25 - z });
        for side in [-at, at] {
            let leaf = [(-long, 0.13), (0.0, 0.08), (long, 0.13)].map(|(dz, y)| Vec3::new(side, hub + y, z + dz));
            self.tube(&leaf, 0.035, 4, STEEL);
        }
    }

    /// The spare wheel, where the tail is long enough, or nothing.
    fn spare(&mut self) {
        let (rear, hub) = (self.axle(true), self.car.radius);
        if rear - hub - 0.2 - (self.car.z[0] + 0.55) > hub * 1.8 {
            let r = hub * 0.92;
            let z = rear - hub - 0.2 - r;
            let top = self.floor(0.0, z).min(self.floor(0.0, z - r * 0.7)).min(hub + 0.24);
            let y = (top - 0.10).max(self.clear + 0.09);
            self.disc(Vec3::new(0.0, y, z), r, 0.15, RUBBER);
            self.disc(Vec3::new(0.0, y - 0.08, z), r * 0.55, 0.02, STEEL);
        }
    }

    /// Exhaust from the engine to the tail, over the rear axle, with a silencer across or along it.
    fn exhaust(&mut self, x: f32, thick: f32, twin: bool) {
        let (rear, hub) = (self.axle(true), self.car.radius);
        let from = self.axle(false) - hub - 0.05;
        let tail = self.car.z[0];
        // Behind the wheels if there is room for it, or else before them.
        let behind = [rear - hub - 0.12, tail + 0.24];
        let across = behind[0] - behind[1] > 0.2;
        let over = hub + 0.17;
        if across {
            let z = [behind[1], behind[0].min(behind[1] + 0.34)];
            let half = (self.edge(z[0]).min(self.edge(z[1])) - 0.08).min(if twin { 0.62 } else { 0.46 });
            let top = self.floor(0.0, z[0]).min(self.floor(0.0, z[1]));
            let low = (top - 0.10).max(self.clear);
            self.tube(&self.way(x, from, z[1], thick, over), thick, 6, PIPE);
            let middle = if twin { 0.0 } else { (x.signum() * 0.18).clamp(-half, half) };
            let half = if twin { half } else { half - middle.abs() };
            self.slab(Vec3::new(middle - half, low, z[0]), Vec3::new(middle + half, top + 0.02, z[1]), DRUM);
            // Two bands round it.
            for k in [-0.55, 0.55] {
                let at = middle + half * k;
                self.slab(
                    Vec3::new(at - 0.02, (low - 0.012).max(self.clear), z[0] - 0.012),
                    Vec3::new(at + 0.02, top, z[1] + 0.012),
                    FRAME,
                );
            }
            let ends: &[f32] = if twin { &[-0.78, 0.78] } else { &[x.signum() * 0.7] };
            for k in ends {
                let at = middle + half * k;
                self.tube(&self.way(at, z[0] + 0.02, tail + 0.06, thick * 1.15, over), thick * 1.15, 6, STEEL);
            }
        } else {
            self.tube(&self.way(x, from, tail + 0.06, thick, over), thick, 6, PIPE);
        }
        // The hot part under the seats.
        let before = (rear + hub + 0.25).max(from - 1.7);
        let after = before + if across { 0.42 } else { 0.75 };
        if after < from - 0.2 {
            let r = if across { 0.075 } else { 0.10 };
            let drum = self.way(x, before, after, r, over);
            self.tube(&[drum[0], drum[drum.len() - 1]], r, 6, DRUM);
        }
    }

    fn edge(&self, z: f32) -> f32 {
        let near = self.ribs.iter().filter(|r| (r.z - z).abs() < STEP * 1.05);
        near.map(|r| r.edge).fold(self.car.size.x, f32::min)
    }

    /// The shaft from the gearbox to the rear axle.
    fn shaft(&mut self, from: f32, thick: f32) {
        let to = self.axle(true) + 0.06;
        self.tube(&self.way(0.0, from + 0.03, to, thick, self.car.radius), thick, 6, STEEL);
        let joint = self.way(0.0, from - 0.02, from - 0.12, thick * 1.7, self.car.radius);
        self.tube(&joint, thick * 1.7, 6, AXLE);
    }

    fn shell(&mut self, build: Build) {
        let (sport, van) = (build == Build::Sport, build == Build::Van);
        let (rear, hub) = (self.axle(true), self.car.radius);
        let gearbox = self.engine();
        self.arms(false);
        let driven = self.car.rear_drive > 0.1;
        if van {
            self.stiff(true, driven, 0.055);
            self.springs(true);
            if driven {
                self.shaft(gearbox, 0.042);
            }
        } else if driven {
            self.arms(true);
            self.shaft(gearbox, 0.036);
            let z = [rear - 0.15, rear + 0.15];
            self.slab(Vec3::new(-0.13, hub - 0.11, z[0]), Vec3::new(0.13, hub + 0.10, z[1]), CAST);
        } else {
            self.stiff(true, false, 0.045);
            // The arms it swings on.
            let x = self.beside_wheels(rear) - 0.06;
            for side in [-x, x] {
                self.tube(&[Vec3::new(side, hub, rear), Vec3::new(side, hub + 0.02, rear + hub + 0.1)], 0.04, 4, AXLE);
            }
        }
        self.exhaust(0.24, if sport { 0.042 } else { 0.034 }, sport);
        if van {
            self.spare();
        }
        // The tank is on the other side of the exhaust.
        let z = [rear + hub + 0.20, rear + hub + 0.62];
        let top = self.floor(-0.4, z[0]).min(self.floor(-0.4, z[1]));
        let out = (self.edge(z[0]).min(self.edge(z[1])) - 0.1).min(0.62);
        self.slab(Vec3::new(-out, (top - 0.05).max(self.clear), z[0]), Vec3::new(-0.10, top + 0.02, z[1]), TANK);
        let sills = [z[1] + 0.15, self.axle(false) - hub - 0.25];
        for side in [-1.0, 1.0] {
            // Along the doors the body is folded into two beams.
            let x = (self.edge(sills[0]).min(self.edge(sills[1])) - 0.05) * side;
            let y = self.floor(x, sills[0]).min(self.floor(x, sills[1]));
            if sills[1] > sills[0] {
                self.slab(Vec3::new(x - 0.05, (y - 0.03).max(self.clear), sills[0]), Vec3::new(x + 0.05, y + 0.02, sills[1]), FRAME);
            }
        }
        if sport {
            let tail = self.car.z[0] + 0.07;
            for x in [-0.45, -0.15, 0.15, 0.45] {
                let y = self.floor(x, tail);
                self.slab(Vec3::new(x - 0.012, (y - 0.11).max(self.clear), tail), Vec3::new(x + 0.012, y + 0.02, tail + 0.16), RUBBER);
            }
        }
    }

    fn frame(&mut self) {
        let (front, rear, hub) = (self.axle(false), self.axle(true), self.car.radius);
        let [tail, nose] = [self.car.z[0] + 0.12, self.car.z[1] - 0.25];
        let heavy = self.car.size.y > 2.3;
        let thick = if heavy { 0.075 } else { 0.055 };
        let beside = self.beside_wheels(front).min(self.beside_wheels(rear)) - thick;
        let x = if self.spine > 0.3 { self.spine - thick } else { 0.44 }.min(beside);
        let over = hub + 0.24;
        for side in [-x, x] {
            self.tube(&self.way(side, tail, nose, thick, over), thick, 4, FRAME);
        }
        let count = ((nose - tail) / 0.95) as usize;
        for i in 0..=count {
            let z = tail + 0.05 + (nose - tail - 0.1) * i as f32 / count as f32;
            if (z - front).abs() < 0.45 {
                continue;
            }
            let y = (self.floor(x, z).min(self.floor(0.0, z)) - thick * 0.5).min(over);
            self.slab(Vec3::new(-x, y - 0.03, z - 0.045), Vec3::new(x, y + 0.04, z + 0.045), FRAME);
        }
        let gearbox = self.engine();
        let (axle, drives) = (if heavy { 0.07 } else { 0.05 }, self.car.rear_drive);
        self.stiff(false, drives < 0.95 && drives > 0.05, axle);
        self.stiff(true, drives > 0.05, axle);
        if drives > 0.05 {
            self.shaft(gearbox, if heavy { 0.05 } else { 0.04 });
        }
        self.springs(false);
        self.springs(true);
        self.exhaust(if self.spine > 0.3 { 0.16 } else { 0.22 }, if heavy { 0.05 } else { 0.038 }, false);
        // Tank and batteries hang beside the frame, between the axles.
        let z = [rear + hub + 0.35, front - hub - 0.35];
        let long = (z[1] - z[0]).min(1.1);
        for (side, colour, share) in [(-1.0, TANK, 1.0), (1.0, STEEL, 0.55)] {
            let z = [z[0], z[0] + long * share];
            let count = (long / STEP) as usize;
            let along = (0..=count).map(|i| z[0] + (z[1] - z[0]) * i as f32 / count as f32);
            let (mut top, mut out) = (f32::MAX, f32::MAX);
            for z in along {
                top = top.min(self.floor(x + 0.2, z));
                out = out.min(self.edge(z) - 0.06);
            }
            let inner = x + thick + 0.05;
            let deep = if heavy { 0.42 } else { 0.16 };
            if out - inner > 0.12 && z[1] - z[0] > 0.3 {
                let (a, b) = (Vec3::new(inner * side, (top - deep).max(self.clear), z[0]), Vec3::new(out * side, top + 0.02, z[1]));
                self.slab(a, b, colour);
                for k in [0.25, 0.75] {
                    let at = z[0] + (z[1] - z[0]) * k;
                    let (a, b) =
                        (Vec3::new(a.x, (a.y - 0.012).max(self.clear), at - 0.025), Vec3::new(b.x + 0.012 * side, b.y, at + 0.025));
                    self.slab(a, b, FRAME);
                }
            }
        }
        self.spare();
    }

    /// Plates and hatches between the tracks.
    fn tracks(&mut self) {
        let [tail, nose] = [self.car.z[0] + 0.9, self.car.z[1] - 0.9];
        let half = self.edge(0.0) - 0.12;
        let count = ((nose - tail) / 0.7) as usize;
        for i in 0..=count {
            let z = tail + (nose - tail) * i as f32 / count as f32;
            let y = self.floor(0.0, z);
            self.slab(Vec3::new(-half, y - 0.03, z - 0.05), Vec3::new(half, y + 0.02, z + 0.05), FRAME);
            if i < count {
                let (z, side) = (z + 0.35, if i % 2 == 0 { 0.3 } else { -0.3 } * half);
                let y = self.floor(side, z);
                self.slab(Vec3::new(side - 0.22, y - 0.02, z - 0.17), Vec3::new(side + 0.22, y + 0.02, z + 0.17), STEEL);
            }
        }
    }
}

/// The height of the lowest of some triangles over a place.
fn lowest<'t>(of: impl Iterator<Item = &'t [Vec3; 3]>, x: f32, z: f32) -> f32 {
    let mut low = f32::MAX;
    for [a, b, c] in of {
        let (u, v) = (*b - *a, *c - *a);
        let area = u.x * v.z - v.x * u.z;
        let (px, pz) = (x - a.x, z - a.z);
        let s = (px * v.z - v.x * pz) / area;
        let t = (u.x * pz - px * u.z) / area;
        if s >= 0.0 && t >= 0.0 && s + t <= 1.0 {
            low = low.min(a.y + u.y * s + v.y * t);
        }
    }
    low
}

/// Half the width of a tyre, as core draws it.
fn tyre(radius: f32) -> f32 {
    (radius * 0.5 - 0.1).max(0.105)
}

/// Leaves out the points that lie on a line between others, by the measure of `on`.
fn thinned<T: Copy>(all: &[T], on: impl Fn(&T, &T, &T) -> bool) -> Vec<T> {
    let mut kept = vec![all[0]];
    let mut from = 0;
    while from + 1 < all.len() {
        let reach = |to: &usize| all[from + 1..*to].iter().all(|p| on(&all[from], &all[*to], p));
        let to = (from + 1..all.len()).take_while(reach).last().unwrap_or(from + 1);
        kept.push(all[to]);
        from = to;
    }
    kept
}

/// Pressed steel under a car, 32 texels a metre: seams, folds and bolts, road dirt and rust. Half leaves a colour as it is.
pub fn texel(x: usize, y: usize) -> [f32; 3] {
    let speck = grain(x, y, 1) - 0.5;
    let mut v = 0.5 + speck * 0.07;
    // Seams between the plates, with a bright edge, and two folds along the car.
    let (u, w) = (x % 32, y % 40);
    v += match (u, w) {
        (16, _) | (_, 0) => -0.17,
        (17, _) | (_, 1) => 0.07,
        (4 | 28, 5..=35) => -0.09,
        (5 | 29, 5..=35) => 0.05,
        _ => 0.0,
    };
    if matches!((u, w), (13 | 20, 4 | 14 | 24 | 34)) {
        v += 0.16;
    }
    let mut c = Vec3::splat(v);
    let dirt = (cloud(x, y, 5, 2) * 0.65 + cloud(x, y, 14, 3) * 0.35 - 0.47 + speck * 0.12).clamp(0.0, 0.25) * 3.2;
    c = c.lerp(Vec3::new(0.52, 0.45, 0.36), dirt);
    let rust = cloud(x, y, 9, 4) * 0.6 + cloud(x, y, 25, 5) * 0.4 + speck * 0.10;
    // It begins at the seams.
    let begins = if u == 16 || w < 2 { 0.60 } else { 0.70 };
    if rust > begins {
        c = c.lerp(Vec3::new(0.47, 0.30, 0.21), 0.8);
    }
    c.to_array()
}

fn grain(x: usize, y: usize, seed: u64) -> f32 {
    crate::chance((y * TEXELS + x) as u64, seed)
}

/// Clouds that repeat with the texture, `cells` of them across, 0 to 1.
fn cloud(x: usize, y: usize, cells: usize, seed: u64) -> f32 {
    let place = |v: usize| {
        let v = v as f32 / TEXELS as f32 * cells as f32;
        (v as usize, (1.0 - (v.fract() * PI).cos()) * 0.5)
    };
    let ((i, s), (j, t)) = (place(x), place(y));
    let at = |a: usize, b: usize| grain(a % cells, b % cells, seed);
    let line = |a: f32, b: f32, t: f32| a + (b - a) * t;
    line(line(at(i, j), at(i + 1, j), s), line(at(i, j + 1), at(i + 1, j + 1), s), t)
}
