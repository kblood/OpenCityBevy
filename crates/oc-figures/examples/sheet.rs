//! Draws the figures to PNG on the CPU, in the light of the game's midday, to judge shapes and poses without a window.
//!
//! `cargo run -p oc-figures --example sheet -- <picture> <out.png>`, where `<picture>` is one of `looks`, `close`, `acts`, `fights`, `walk`,
//! `falls`, `rise`, `props`, `street`; or `bench` for the time 150 people take.

use glam::{Affine3A, Quat, Vec2, Vec3, Vec3Swizzles};
use oc_city::collide::{Kind as Solid, Obb, World};
use oc_figures::{
    acts::Doing,
    figure::{Figure, Now, Seat},
    looks::{Kind, Looks},
    props::{IDS, prop},
    rig::HIPS,
    sculpt::Batch,
};
use std::{error::Error, f32::consts::PI, time::Instant};

const SUN: Vec3 = Vec3::new(0.499, 0.767, 0.403);
const SUNLIGHT: Vec3 = Vec3::new(0.66, 0.60, 0.48);
const ABOVE: Vec3 = Vec3::new(0.54, 0.58, 0.66);
const BELOW: Vec3 = Vec3::new(0.40, 0.38, 0.38);
const DT: f32 = 1.0 / 60.0;

struct Picture {
    wide: usize,
    high: usize,
    pixels: Vec<Vec3>,
    deep: Vec<f32>,
}

/// A part of the picture with its own camera.
#[derive(Clone, Copy)]
struct Eye {
    corner: (usize, usize),
    size: (usize, usize),
    from: Vec3,
    to: Vec3,
    /// Of the height, in radians.
    angle: f32,
}

impl Picture {
    fn new(wide: usize, high: usize, colour: Vec3) -> Picture {
        Picture { wide, high, pixels: vec![colour; wide * high], deep: vec![f32::MAX; wide * high] }
    }

    fn draw(&mut self, b: &Batch, eye: &Eye) {
        let ahead = (eye.to - eye.from).normalize();
        let right = ahead.cross(Vec3::Y).normalize();
        let up = right.cross(ahead);
        let zoom = 0.5 * eye.size.1 as f32 / (0.5 * eye.angle).tan();
        let middle = Vec2::new(eye.size.0 as f32, eye.size.1 as f32) * 0.5;
        let seen: Vec<Vec3> = b
            .positions
            .iter()
            .map(|p| {
                let d = Vec3::from(*p) - eye.from;
                let z = d.dot(ahead);
                Vec3::new(middle.x + d.dot(right) / z * zoom, middle.y - d.dot(up) / z * zoom, z)
            })
            .collect();
        // Shadows last, as they shine through.
        for blobs in [false, true] {
            for face in b.indices.as_chunks::<3>().0 {
                let i = face.map(|i| i as usize);
                if (b.colours[i[0]][3] == 7) == blobs {
                    self.triangle(b, i, i.map(|i| seen[i]), eye);
                }
            }
        }
    }

    fn triangle(&mut self, batch: &Batch, i: [usize; 3], p: [Vec3; 3], eye: &Eye) {
        let [a, b, c] = p;
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if area >= 0.0 || p.iter().any(|p| p.z < 0.05) {
            return;
        }
        let span = |v: [f32; 3], end: usize| {
            let low = v.iter().fold(f32::MAX, |a, b| a.min(*b)).max(0.0) as usize;
            let high = v.iter().fold(f32::MIN, |a, b| a.max(*b)).max(-1.0) + 1.0;
            low..(high as usize).min(end)
        };
        for y in span(p.map(|p| p.y), eye.size.1) {
            for x in span(p.map(|p| p.x), eye.size.0) {
                let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let edge = |a: Vec3, b: Vec3| ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)) / area;
                let w = [edge(b, c), edge(c, a), edge(a, b)];
                if w.iter().any(|w| *w < 0.0) {
                    continue;
                }
                let near = w.map(|w| w).iter().zip(p).map(|(w, p)| w / p.z).sum::<f32>();
                let at = (y + eye.corner.1) * self.wide + x + eye.corner.0;
                if 1.0 / near > self.deep[at] {
                    continue;
                }
                let w = [0, 1, 2].map(|k| w[k] / p[k].z / near);
                let of = |f: &dyn Fn(usize) -> Vec3| f(i[0]) * w[0] + f(i[1]) * w[1] + f(i[2]) * w[2];
                let v = (x & 3, y & 3);
                let m = v.0 ^ v.1;
                let threshold = (((m & 1) << 3 | (v.1 & 1) << 2 | (m & 2) | (v.1 & 2) >> 1) as f32 + 0.5) / 16.0;
                let colour = if batch.colours[i[0]][3] == 7 {
                    let uv = of(&|k| Vec2::from(batch.uvs[k]).extend(0.0));
                    let d = (uv.xy() * 2.0 - 1.0).length();
                    let t = ((d - 0.35) / 0.65).clamp(0.0, 1.0);
                    if threshold > (1.0 - t * t * (3.0 - 2.0 * t)) * 0.62 {
                        continue;
                    }
                    Vec3::new(0.07, 0.075, 0.10)
                } else {
                    let n = of(&|k| Vec3::from_slice(&batch.normals[k].map(|v| f32::from(v) / 127.0))).normalize_or(Vec3::Y);
                    let base = of(&|k| Vec3::from_slice(&batch.colours[k].map(|v| f32::from(v) / 255.0)));
                    base * (BELOW.lerp(ABOVE, n.y * 0.5 + 0.5) + SUNLIGHT * n.dot(SUN).max(0.0))
                };
                self.pixels[at] = (colour.clamp(Vec3::ZERO, Vec3::ONE) * 31.0 + threshold).floor().min(Vec3::splat(31.0)) / 31.0;
                self.deep[at] = 1.0 / near;
            }
        }
    }

    /// Each pixel as a square of `by`, for the small pictures.
    fn grown(&self, by: usize) -> Picture {
        let mut out = Picture::new(self.wide * by, self.high * by, Vec3::ZERO);
        for (i, p) in out.pixels.iter_mut().enumerate() {
            *p = self.pixels[i / (self.wide * by) / by * self.wide + i % (self.wide * by) / by];
        }
        out
    }

    /// A PNG without compression, which needs no library.
    fn save(&self, path: &str) -> std::io::Result<()> {
        let mut raw = Vec::new();
        for row in self.pixels.chunks(self.wide) {
            raw.push(0);
            raw.extend(row.iter().flat_map(|p| (*p * 255.0).round().to_array().map(|v| v as u8)));
        }
        let mut packed = vec![0x78, 1];
        let mut parts = raw.chunks(65535).peekable();
        while let Some(part) = parts.next() {
            packed.push(u8::from(parts.peek().is_none()));
            packed.extend((part.len() as u16).to_le_bytes());
            packed.extend((!(part.len() as u16)).to_le_bytes());
            packed.extend(part);
        }
        let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), v| ((a + u32::from(*v)) % 65521, (b + a + u32::from(*v)) % 65521));
        packed.extend((b << 16 | a).to_be_bytes());
        let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut head = [self.wide as u32, self.high as u32].map(u32::to_be_bytes).concat();
        head.extend([8, 2, 0, 0, 0]);
        for (name, data) in [(b"IHDR", &head), (b"IDAT", &packed), (b"IEND", &Vec::new())] {
            let mut part = name.to_vec();
            part.extend(data);
            let crc = part
                .iter()
                .fold(u32::MAX, |c, v| (0..8).fold(c ^ u32::from(*v), |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
            file.extend((data.len() as u32).to_be_bytes());
            file.extend(part);
            file.extend((!crc).to_be_bytes());
        }
        std::fs::write(path, file)
    }
}

/// Everything about one person in a picture.
struct Actor {
    figure: Figure,
    at: Vec3,
    yaw: f32,
    velocity: Vec3,
    doing: Doing,
    wields: &'static str,
    crouch: bool,
    lean: f32,
    seat: Option<Seat>,
    target: Option<Vec3>,
}

impl Actor {
    fn new(kind: Kind, seed: u32) -> Actor {
        Actor {
            figure: Figure::new(Looks::new(kind, seed), seed as f32),
            at: Vec3::ZERO,
            yaw: 0.0,
            velocity: Vec3::ZERO,
            doing: Doing::Move,
            wields: "",
            crouch: false,
            lean: 0.0,
            seat: None,
            target: None,
        }
    }
    fn play(&mut self, seconds: f32, solids: &World) {
        for _ in 0..(seconds / DT).round() as usize {
            self.at += self.velocity * DT;
            // As core does it.
            let ground = solids.ground(self.at.xz(), self.at.y + 0.45, 0.14);
            self.at.y += (ground - self.at.y) * (1.0 - (-22.0 * DT).exp());
            self.step(solids);
        }
    }
    fn step(&mut self, solids: &World) {
        self.figure.update(&Now {
            at: self.at,
            yaw: self.yaw,
            velocity: self.velocity,
            doing: self.doing,
            wields: self.wields,
            crouch: self.crouch,
            lean: self.lean,
            seat: self.seat,
            target: self.target,
            dt: DT,
            solids,
            cars: &[],
        });
    }
    fn batch(&self) -> Batch {
        let mut b = Batch::default();
        self.figure.draw(true, &mut b);
        b
    }
}

const PAPER: Vec3 = Vec3::new(0.62, 0.62, 0.60);

/// A grid of cells, each with a figure seen from a turn round it.
struct Grid {
    picture: Picture,
    cell: (usize, usize),
}
impl Grid {
    fn new(columns: usize, rows: usize, cell: (usize, usize)) -> Grid {
        Grid { picture: Picture::new(columns * cell.0, rows * cell.1, PAPER), cell }
    }
    fn put(&mut self, column: usize, row: usize, b: &Batch, middle: Vec3, away: f32, turn: f32) {
        let from = middle + Quat::from_rotation_y(turn) * Vec3::new(0.0, 0.12 * away, away);
        let corner = (column * self.cell.0, row * self.cell.1);
        self.picture.draw(b, &Eye { corner, size: self.cell, from, to: middle, angle: 0.5 });
    }
}

fn looks() -> Picture {
    let mut g = Grid::new(14, 5, (100, 200));
    let flat = World::default();
    for i in 0..70 {
        let (kind, seed) = match i {
            0..6 => (Kind::Player, i),
            6..14 => (Kind::Officer, i),
            14..42 => (Kind::Civilian, i),
            42..49 => (Kind::Criminal, i),
            49..56 => (Kind::Medic, i),
            56..63 => (Kind::Firefighter, i),
            _ => (Kind::Shopkeeper, i),
        };
        let mut a = Actor::new(kind, seed);
        a.play(0.1, &flat);
        g.put((i % 14) as usize, (i / 14) as usize, &a.batch(), Vec3::Y * 0.92, 4.0, if i % 3 == 2 { 2.6 } else { 0.55 });
    }
    g.picture
}

/// Four people large, from three sides.
fn close() -> Picture {
    let mut g = Grid::new(6, 2, (230, 460));
    let who = [(Kind::Player, 0), (Kind::Civilian, 25), (Kind::Officer, 9), (Kind::Civilian, 33)];
    for (i, (kind, seed)) in who.into_iter().enumerate() {
        let mut a = Actor::new(kind, seed);
        a.play(0.1, &World::default());
        for (k, turn) in [0.35, 1.57, 2.8].into_iter().enumerate() {
            g.put(i % 2 * 3 + k, i / 2, &a.batch(), Vec3::Y * 0.92, 4.0, turn);
        }
    }
    g.picture
}

/// One row per act and weapon, one column per moment.
fn strips(rows: &[(Doing, &'static str)], moments: &[f32], turn: f32, target: Option<Vec3>) -> Picture {
    let mut g = Grid::new(moments.len(), rows.len(), (130, 170));
    let flat = World::default();
    for (row, (doing, wields)) in rows.iter().enumerate() {
        let mut a = Actor::new(if row % 2 == 0 { Kind::Player } else { Kind::Civilian }, row as u32);
        a.wields = wields;
        a.play(0.5, &flat);
        (a.doing, a.target) = (*doing, target);
        if *doing == Doing::Sit {
            a.seat = Some(Seat::bench(Vec3::ZERO, 0.0, a.figure.frame.size));
        }
        let mut t = 0.0;
        for (column, moment) in moments.iter().enumerate() {
            a.play(moment - t, &flat);
            t = *moment;
            let mut b = a.batch();
            if let Some(target) = target {
                let mut other = Actor::new(Kind::Criminal, 3);
                (other.at, other.yaw) = (target, PI);
                other.play(0.1, &flat);
                other.figure.draw(true, &mut b);
            }
            g.put(column, row, &b, Vec3::new(0.0, 0.86, 0.15), 4.3, turn);
        }
    }
    g.picture
}

/// Rows of people on their way: walking, running, turning, stopping, on stairs, crouched.
fn walk() -> Picture {
    let mut g = Grid::new(12, 8, (110, 170));
    let mut boxes = Vec::new();
    for i in 0..40 {
        let high = 0.16 * (i + 1) as f32;
        boxes.push(Obb::new(Vec3::new(50.0, high * 0.5, 1.0 + 0.30 * i as f32), Vec3::new(3.0, high, 0.30), 0.0, 0.0, Solid::Floor));
    }
    let world = World::from_boxes(boxes);
    let rows: [(f32, f32, bool, &str); 8] = [
        (1.4, 0.0, false, ""),
        (1.4, 0.0, false, "harrier"),
        (4.2, 0.0, false, ""),
        (6.2, 0.0, false, "kestrel"),
        (1.5, 0.0, true, ""),
        (1.6, 1.8, false, ""),
        (0.0, 2.2, false, ""),
        (1.5, 0.0, false, "stairs"),
    ];
    for (row, (speed, turn, crouch, extra)) in rows.into_iter().enumerate() {
        let stairs = extra == "stairs";
        let mut a = Actor::new(if row % 2 == 0 { Kind::Player } else { Kind::Officer }, row as u32);
        (a.crouch, a.wields) = (crouch, if stairs { "" } else { extra });
        a.at.x = if stairs { 50.0 } else { 0.0 };
        for column in 0..12 {
            let steps = if speed > 3.0 { 4 } else { 6 };
            for _ in 0..if column == 0 { 60 } else { steps } {
                a.yaw += turn * DT;
                a.velocity = Vec3::new(a.yaw.sin(), 0.0, a.yaw.cos()) * speed;
                a.play(DT, &world);
            }
            let mut b = a.batch();
            if stairs {
                floor(&mut b, &world, a.at, a.at.y + 0.9);
            }
            g.put(column, row, &b, a.at + Vec3::Y * 0.88, 4.2, 1.35 + a.yaw);
        }
    }
    g.picture
}

/// Up and down a flight of stairs, and the kick and the crouch that are cut short by a walk.
fn stairs() -> Picture {
    let mut g = Grid::new(10, 3, (170, 220));
    let mut boxes = Vec::new();
    for (x, down) in [(50.0, false), (60.0, true)] {
        for i in 0..40 {
            let high = 0.16 * if down { 40 - i } else { i + 1 } as f32;
            boxes.push(Obb::new(Vec3::new(x, high * 0.5, 1.0 + 0.30 * i as f32), Vec3::new(3.0, high, 0.30), 0.0, 0.0, Solid::Floor));
        }
    }
    let world = World::from_boxes(boxes);
    for row in 0..3 {
        let mut a = Actor::new(Kind::Player, row as u32);
        a.at = [Vec3::X * 50.0, Vec3::new(60.0, 6.4, 1.0), Vec3::ZERO][row];
        a.velocity = Vec3::Z * if row < 2 { 1.4 } else { 0.0 };
        a.play(1.6, &world);
        if row == 2 {
            a.doing = Doing::Punch(3);
            a.play(0.32, &world);
            a.doing = Doing::Block;
        }
        for column in 0..10 {
            a.play(if row < 2 { 0.1 } else { 0.034 }, &world);
            let mut b = a.batch();
            floor(&mut b, &world, a.at, a.at.y + 0.9);
            g.put(column, row, &b, a.at + Vec3::Y * 0.8, 4.2, 1.45);
        }
    }
    g.picture
}

/// The ground in squares, to see who sinks in or floats.
fn floor(b: &mut Batch, world: &World, middle: Vec3, under: f32) {
    for x in -8..8 {
        for z in -8..8 {
            let c = (middle.xz() * 4.0).round() * 0.25 + Vec2::new(x as f32, z as f32) * 0.25;
            let first = b.positions.len() as u32;
            let high = world.ground(c + 0.125, under, 0.0);
            for (dx, dz) in [(0.0, 0.0), (0.0, 0.25), (0.25, 0.25), (0.25, 0.0)] {
                b.positions.push([c.x + dx, high, c.y + dz]);
                b.normals.push([0, 127, 0, 0]);
                b.uvs.push([0.0; 2]);
                b.colours.push(if (x + z) & 1 == 0 { [120, 122, 126, 0] } else { [134, 136, 138, 0] });
            }
            b.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        }
    }
}

fn falls(rise: bool) -> Picture {
    let mut g = Grid::new(10, 6, (150, 150));
    let mut boxes = vec![Obb::new(Vec3::new(0.0, -0.9, 40.0), Vec3::new(20.0, 4.0, 14.0), 0.0, -0.30, Solid::Floor)];
    for i in 0..12 {
        let high = 0.17 * (12 - i) as f32;
        boxes.push(Obb::new(Vec3::new(80.0, high * 0.5, 0.29 * i as f32), Vec3::new(4.0, high, 0.29), 0.0, 0.0, Solid::Floor));
    }
    boxes.push(Obb::new(Vec3::new(120.0, 1.5, 1.2), Vec3::new(6.0, 3.0, 0.4), 0.0, 0.0, Solid::Solid));
    let world = World::from_boxes(boxes);
    // Where, how fast, the push and its height.
    let rows = [
        (Vec3::ZERO, 0.0, Vec3::new(0.0, 0.5, -16.0), 1.35),
        (Vec3::ZERO, 5.5, Vec3::new(3.0, 0.0, 2.0), 1.3),
        (Vec3::ZERO, 0.0, Vec3::new(2.0, 0.0, 9.0), 1.2),
        (Vec3::new(0.0, 1.2, 40.0), 0.0, Vec3::new(8.0, 0.0, -8.0), 1.2),
        (Vec3::new(80.0, 2.0, 0.1), 1.5, Vec3::new(1.0, 0.0, 14.0), 1.3),
        (Vec3::new(120.0, 0.0, 0.2), 0.0, Vec3::new(4.0, 0.0, 14.0), 1.4),
    ];
    for (row, (at, speed, push, high)) in rows.into_iter().enumerate() {
        let mut a = Actor::new(if row % 2 == 0 { Kind::Civilian } else { Kind::Criminal }, row as u32 + 5);
        (a.at, a.velocity) = (at, Vec3::Z * speed);
        a.play(0.6, &world);
        a.figure.hit(push, a.at + Vec3::new(0.08, high, 0.0));
        a.doing = Doing::Limp;
        if rise {
            a.play(2.5, &world);
            (a.doing, a.velocity) = (Doing::Move, Vec3::ZERO);
        }
        for column in 0..10 {
            a.velocity = Vec3::ZERO;
            let step = if rise { 0.12 } else { [0.0, 0.1, 0.1, 0.1, 0.12, 0.15, 0.2, 0.4, 0.8, 1.5][column] };
            a.play(step, &world);
            let middle = Vec3::from(a.figure.bones[HIPS].translation);
            let middle = middle.with_y(world.ground(middle.xz(), middle.y + 0.3, 0.0) + 0.4);
            let mut b = a.batch();
            floor(&mut b, &world, middle, middle.y + 0.4);
            g.put(column, row, &b, middle, 5.2, 1.1);
        }
    }
    g.picture
}

/// Seats, bikes, jumps and looking out of cover. Grey bars stand for the bike.
fn rides() -> Picture {
    let mut g = Grid::new(10, 5, (150, 170));
    let flat = World::default();
    let bar = |b: &mut Batch, from: Vec3, to: Vec3, thick: f32| {
        let turn = Quat::from_rotation_arc(Vec3::Z, (to - from).normalize());
        let side = [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y].map(|v| turn * v * thick);
        for i in 0..4 {
            let (u, v) = (side[i], side[(i + 1) % 4]);
            let first = b.positions.len() as u32;
            for p in [from + u, from + v, to + v, to + u] {
                b.positions.push(p.into());
                b.normals.push([0, 127, 0, 0]);
                b.uvs.push([0.0; 2]);
                b.colours.push([70, 74, 82, 0]);
            }
            b.indices.extend([0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2].map(|i| first + i));
        }
    };
    let hips = Vec3::Y * 0.5;
    for (row, sides) in [(0, 2.1), (1, 0.6)] {
        for column in 0..5 {
            let mut a = Actor::new(if column % 2 == 0 { Kind::Player } else { Kind::Civilian }, column as u32);
            a.at = hips;
            let steer = [Some(-1.0), Some(0.0), Some(1.0), None, Some(0.3)][column];
            a.seat = Some(Seat::car(hips, Quat::IDENTITY, steer));
            (a.doing, a.wields) = if column == 4 { (Doing::Aim(0.0), "kestrel") } else { (Doing::Sit, "") };
            a.play(0.6, &flat);
            g.put(column, row, &a.batch(), hips + Vec3::new(0.0, 0.15, 0.25), 3.6, sides);
        }
        for column in 5..10 {
            let (roll, bars, down) =
                [(0.06, 0.0, true), (0.0, 0.0, false), (-0.6, 0.1, false), (0.6, -0.1, false), (0.0, 0.5, false)][column - 5];
            let upright = column == 9;
            let turn = Quat::from_rotation_z(-roll);
            let to = |v: Vec3| turn * v;
            let (seat, grip, peg, lean) = if upright {
                (Vec3::new(0.0, 0.77, -0.15), Vec3::new(0.32, 0.98, 0.27), Vec3::new(0.18, 0.31, -0.08), 0.12)
            } else {
                (Vec3::new(0.0, 0.80, -0.14), Vec3::new(0.34, 1.0, 0.33), Vec3::new(0.19, 0.32, -0.14), 0.26)
            };
            let top = Vec3::new(0.0, 0.92, 0.38);
            let hand = |s: f32| to(top + Quat::from_rotation_y(bars) * (grip * Vec3::new(s, 1.0, 1.0) - top));
            let foot = if down { to(Vec3::new(0.42, 0.0, -0.1)) } else { to(peg) };
            let feet = [foot, to(peg * Vec3::new(-1.0, 1.0, 1.0))];
            let mut a = Actor::new(if column % 2 == 0 { Kind::Player } else { Kind::Criminal }, column as u32);
            let hands = [hand(1.0), hand(-1.0)];
            a.seat = Some(Seat { hips: to(seat), turn, hands: Some(hands), feet, lean });
            a.play(0.6, &flat);
            let mut b = a.batch();
            bar(&mut b, hands[0], hands[1], 0.02);
            bar(&mut b, to(seat + Vec3::new(0.0, -0.12, -0.35)), to(seat + Vec3::new(0.0, -0.08, 0.45)), 0.10);
            bar(&mut b, to(Vec3::new(0.0, 0.3, -0.98)), to(Vec3::new(0.0, 0.3, -0.42)), 0.09);
            bar(&mut b, to(Vec3::new(0.0, 0.3, 0.42)), to(Vec3::new(0.0, 0.3, 0.98)), 0.09);
            g.put(column, row, &b, Vec3::Y * 0.8, 4.3, sides);
        }
    }
    // A running jump and a jump on the spot.
    let mut a = Actor::new(Kind::Player, 2);
    for (row, speed) in [(2, 4.5), (3, 0.0)] {
        a.velocity = Vec3::Z * speed;
        a.play(1.0, &flat);
        let mut up = 4.6f32;
        for column in 0..10 {
            for _ in 0..5 {
                if a.at.y > 0.0 || up > 0.0 {
                    a.at.y = (a.at.y + up * DT).max(0.0);
                    up -= 11.0 * DT;
                } else {
                    up = 0.0;
                }
                a.at += Vec3::Z * speed * DT;
                a.velocity.y = up;
                a.step(&flat);
            }
            g.put(column, row, &a.batch(), a.at.with_y(1.0), 4.8, 1.4);
        }
        (a.at.y, a.velocity) = (0.0, Vec3::ZERO);
    }
    for column in 0..10 {
        let mut a = Actor::new(if column < 5 { Kind::Officer } else { Kind::Criminal }, column as u32);
        (a.doing, a.crouch, a.lean) = [
            (Doing::Cover, false, 0.0),
            (Doing::Aim(0.0), false, 1.0),
            (Doing::Aim(0.0), false, -1.0),
            (Doing::Cover, true, 0.0),
            (Doing::Aim(0.0), true, 0.0),
        ][column % 5];
        a.wields = if column < 5 { "kestrel" } else { "corvid" };
        a.play(0.8, &flat);
        g.put(column, 4, &a.batch(), Vec3::Y * 0.88, 4.3, 0.5);
    }
    g.picture
}

fn props() -> Picture {
    let mut g = Grid::new(6, IDS.len().div_ceil(6), (200, 110));
    for (i, id) in IDS.iter().enumerate() {
        let Some(p) = prop(id) else { continue };
        let mut b = Batch::default();
        b.stiff(&p.shape, &Affine3A::IDENTITY);
        let middle = Vec3::Z * p.tip.z * 0.4;
        g.put(i % 6, i / 6, &b, middle, if p.tip.z > 0.45 { 2.6 } else { 1.3 }, 1.2);
    }
    g.picture
}

/// The size they have in the game: 320 x 180, the player seen from the chase camera and people further and further away.
fn street() -> Picture {
    let mut p = Picture::new(320, 180, Vec3::new(0.60, 0.68, 0.76));
    let flat = World::default();
    let mut b = Batch::default();
    for (a, z) in [(0.0f32, 0.0f32), (8.0, 8.0), (16.0, 16.0), (24.0, 24.0), (32.0, 32.0)] {
        for x in -4..4 {
            let first = b.positions.len() as u32;
            for (dx, dz) in [(0.0, 0.0), (0.0, 8.0), (8.0, 8.0), (8.0, 0.0)] {
                b.positions.push([x as f32 * 8.0 + dx, 0.0, z + dz - 2.0]);
                b.normals.push([0, 127, 0, 0]);
                b.uvs.push([0.0; 2]);
                b.colours.push(if (x + (a / 8.0) as i32) & 1 == 0 { [110, 110, 112, 0] } else { [118, 118, 120, 0] });
            }
            b.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        }
    }
    let kinds =
        [Kind::Civilian, Kind::Officer, Kind::Civilian, Kind::Medic, Kind::Criminal, Kind::Firefighter, Kind::Civilian, Kind::Shopkeeper];
    let acts = [Doing::Move, Doing::Aim(0.0), Doing::Talk, Doing::Move, Doing::HandsUp, Doing::Move, Doing::CallPhone, Doing::Cower];
    let mut player = Actor::new(Kind::Player, 0);
    (player.wields, player.velocity) = ("kestrel", Vec3::Z * 0.01);
    player.play(1.0, &flat);
    player.figure.draw(true, &mut b);
    for i in 0..24 {
        let mut a = Actor::new(kinds[i % 8], i as u32 + 20);
        let z = 3.0 + 1.4 * i as f32;
        a.at = Vec3::new(((i * 7 % 11) as f32 / 5.0 - 1.0) * (1.2 + 0.42 * z), 0.0, z);
        a.yaw = PI + (i as f32 * 1.7).sin();
        a.doing = acts[i * 3 % 8];
        a.play(0.4, &flat);
        if a.doing == Doing::Move {
            a.velocity = Vec3::new(a.yaw.sin(), 0.0, a.yaw.cos()) * if i % 5 == 0 { 4.5 } else { 1.4 };
            a.play(0.5 + 0.13 * i as f32 % 0.6, &flat);
        }
        a.figure.draw(z < 40.0, &mut b);
    }
    p.draw(&b, &Eye { corner: (0, 0), size: (320, 180), from: Vec3::new(-0.45, 1.95, -3.7), to: Vec3::new(-0.3, 1.45, 2.0), angle: 1.03 });
    p.grown(4)
}

/// 150 people in view, 60 of them near.
fn bench() {
    let world = World::from_boxes(
        (0..400)
            .map(|i| {
                let at = Vec3::new((i % 20) as f32 * 12.0 - 120.0, 0.07, (i / 20) as f32 * 12.0 - 120.0);
                Obb::new(at, Vec3::new(6.0, 0.14, 6.0), 0.0, 0.0, Solid::Floor)
            })
            .collect(),
    );
    let mut all: Vec<Actor> = (0..150)
        .map(|i| {
            let mut a = Actor::new(Kind::ALL[i % 7], i as u32);
            a.at = Vec3::new((i % 15) as f32 * 2.0, 0.0, (i / 15) as f32 * 2.0);
            a.velocity = Vec3::new(0.0, 0.0, 0.8 + 0.03 * i as f32);
            a.doing = if i % 6 == 0 { Doing::Aim(0.1) } else { Doing::Move };
            a.wields = if i % 6 == 0 { "kestrel" } else { "" };
            a.play(0.3, &world);
            a
        })
        .collect();
    let (mut pose, mut draw, mut verts) = (0.0, 0.0, 0);
    let mut room = 0;
    const FRAMES: usize = 300;
    for frame in 0..FRAMES {
        let start = Instant::now();
        for (i, a) in all.iter_mut().enumerate() {
            if i < 60 || (frame + i) % 3 == 0 {
                a.play(DT, &world);
            }
        }
        let posed = Instant::now();
        let mut b = Batch::with_room(room);
        for (i, a) in all.iter().enumerate() {
            a.figure.draw(i < 60, &mut b);
        }
        pose += (posed - start).as_secs_f64();
        draw += posed.elapsed().as_secs_f64();
        verts = b.positions.len();
        room = verts + 64;
    }
    let ms = 1000.0 / FRAMES as f64;
    println!("150 people: poses {:.2} ms, meshes {:.2} ms, {verts} vertices", pose * ms, draw * ms);
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let what = args.first().map_or("street", String::as_str);
    let moments = [0.05, 0.12, 0.2, 0.3, 0.42, 0.55, 0.7, 0.9, 1.2, 1.8];
    let picture = match what {
        "looks" => looks(),
        "close" => close(),
        "acts" => strips(
            &[
                (Doing::Aim(0.0), "kestrel"),
                (Doing::Aim(0.4), "harrier"),
                (Doing::Reload, "kestrel"),
                (Doing::Cower, ""),
                (Doing::HandsUp, ""),
                (Doing::Cuffed, ""),
                (Doing::Talk, ""),
                (Doing::CallPhone, ""),
                (Doing::Cover, "kestrel"),
                (Doing::Sit, ""),
                (Doing::GetIn, ""),
                (Doing::Flinch, ""),
            ],
            &moments,
            0.75,
            None,
        ),
        "fights" => strips(
            &[
                (Doing::Punch(0), ""),
                (Doing::Punch(1), ""),
                (Doing::Punch(2), ""),
                (Doing::Punch(3), ""),
                (Doing::Swing(4), "kestrel"),
                (Doing::Punch(5), ""),
                (Doing::Swing(0), "bat"),
                (Doing::Swing(1), "bat"),
                (Doing::Swing(2), "bat"),
                (Doing::Swing(0), "crowbar"),
                (Doing::Swing(2), "baton"),
                (Doing::Block, ""),
            ],
            &moments,
            1.2,
            Some(Vec3::new(0.1, 0.0, 1.0)),
        ),
        "walk" => walk(),
        "stairs" => stairs(),
        "falls" => falls(false),
        "rise" => falls(true),
        "props" => props(),
        "rides" => rides(),
        "street" => street(),
        "bench" => {
            bench();
            return Ok(());
        }
        _ => return Err(format!("no picture {what}").into()),
    };
    picture.save(args.get(1).ok_or("where to?")?)?;
    Ok(())
}
