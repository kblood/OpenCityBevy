//! Draws the animals and the grounds to PNG on the CPU, in the light of the game's midday, to judge them without a window.
//!
//! `cargo run -p oc-zoo --example sheet -- <picture> <out.png>`, where `<picture>` is `kinds`, `habits` or a place: `above`, `gate`,
//! `path`, `plain`, `lions`, `monkeys`, `penguins`, `snakes`, `cafe`.

use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use oc_zoo::{
    batch::{Batch, Eye as Sight, Shapes},
    build::{Gate, PIECES},
    kind::Kind,
    layout::*,
    lift,
    model::Part,
    pose::{Look, Pose, pace},
    shape::Shape,
};
use std::error::Error;

const SUN: Vec3 = Vec3::new(0.499, 0.767, 0.403);
const SUNLIGHT: Vec3 = Vec3::new(0.66, 0.60, 0.48);
const ABOVE: Vec3 = Vec3::new(0.54, 0.58, 0.66);
const BELOW: Vec3 = Vec3::new(0.40, 0.38, 0.38);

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

const PAPER: Vec3 = Vec3::new(0.62, 0.62, 0.60);

fn one(shapes: &Shapes, l: &Look, time: f32) -> Batch {
    let mut b = Batch::default();
    let eye = Sight { at: l.at + Vec3::Z, forward: Vec3::Z, time };
    shapes.draw(l, &eye, &mut b);
    b
}

/// A cell of a grid with one animal, seen from a turn round it.
fn cell(p: &mut Picture, (column, row): (usize, usize), size: (usize, usize), b: &Batch, middle: Vec3, away: f32, turn: f32) {
    let from = middle + Quat::from_rotation_y(turn) * Vec3::new(0.0, 0.14 * away, away);
    p.draw(b, &Eye { corner: (column * size.0, row * size.1), size, from, to: middle, angle: 0.42 });
}

/// How high the middle of a kind's picture is, and from how far it is taken.
fn frame(kind: Kind) -> (f32, f32) {
    match kind {
        Kind::Giraffe => (2.45, 14.5),
        Kind::Elephant => (1.55, 13.5),
        Kind::Ostrich => (1.25, 7.0),
        Kind::Flamingo => (0.7, 4.0),
        Kind::Crocodile => (0.2, 11.0),
        Kind::Snake => (0.05, 5.0),
        Kind::Kangaroo => (0.85, 6.2),
        k => {
            let b = k.build();
            (b.back * 0.5, (b.long * 2.0).max(b.back) * 3.4)
        }
    }
}

fn kinds(shapes: &Shapes) -> Picture {
    let size = (132, 118);
    let mut p = Picture::new(size.0 * 10, size.1 * 10, PAPER);
    for (i, kind) in Kind::ALL.into_iter().enumerate() {
        let (block, row) = (i / 10 * 5, i % 10);
        let (high, away) = frame(kind);
        let b = kind.build();
        let mut l = Look::new(kind, Vec3::ZERO, 0.0);
        cell(&mut p, (block, row), size, &one(shapes, &l, 0.3), Vec3::Y * high, away, 1.4);
        l.coat = 1;
        cell(&mut p, (block + 1, row), size, &one(shapes, &l, 0.3), Vec3::Y * high, away, 0.5);
        for (k, (speed, phase)) in [(b.walk, 0.7), (b.walk, 2.6), (b.run, 1.4)].into_iter().enumerate() {
            let l = Look { coat: k as u8 % 2, speed, phase, ..l };
            assert!(pace(kind, speed, 1.0) > 0.0);
            cell(&mut p, (block + 2 + k, row), size, &one(shapes, &l, 0.9), Vec3::Y * high, away, 1.1 + 0.3 * k as f32);
        }
    }
    p
}

fn habits(shapes: &Shapes) -> Picture {
    use Kind::*;
    use Pose::*;
    let rows: [(Kind, [Pose; 8]); 19] = [
        (Elephant, [Shower, Graze, Browse, Call, Threat, Stoop, Sleep, Down]),
        (Giraffe, [Browse, Drink, Stoop, Lie, Sleep, Eat, Threat, Down]),
        (Lion, [Sleep, Sprawl, Lie, Sit, Call, Threat, Drink, Down]),
        (Lioness, [Sleep, Sprawl, Lie, Sit, Call, Threat, Drink, Eat]),
        (Tiger, [Sleep, Swim, Lie, Sit, Call, Threat, Drink, Eat]),
        (Zebra, [Graze, Lie, Sleep, Call, Threat, Drink, Stand, Down]),
        (Rhino, [Graze, Lie, Sleep, Call, Threat, Drink, Stand, Down]),
        (Hippo, [Swim, Call, Graze, Lie, Sleep, Threat, Stand, Down]),
        (Bear, [Rear, Sit, Eat, Graze, Lie, Sleep, Threat, Swim]),
        (Monkey, [Sit, Eat, Climb, Hang, Sleep, Graze, Call, Down]),
        (Gorilla, [Sit, Eat, Call, Lie, Threat, Graze, Sleep, Down]),
        (Kangaroo, [Box, Graze, Lie, Sleep, Threat, Stand, Eat, Down]),
        (Ostrich, [Graze, Dance, Threat, Lie, Sleep, Call, Stand, Down]),
        (Flamingo, [OneLeg, Graze, Sleep, Dance, Call, Lie, Stand, Down]),
        (Penguin, [Swim, Call, Sprawl, Browse, Graze, Sleep, Threat, Down]),
        (Crocodile, [Call, Swim, Lie, Threat, Stand, Sleep, Eat, Down]),
        (Tortoise, [Tuck, Graze, Browse, Stand, Sleep, Eat, Call, Down]),
        (Snake, [Sleep, Threat, Stand, Lie, Call, Sit, Eat, Down]),
        (Seal, [Clap, Lie, Swim, Call, Eat, Sleep, Sit, Down]),
    ];
    let size = (112, 96);
    let mut p = Picture::new(size.0 * 16, size.1 * 10, PAPER);
    for (i, (kind, poses)) in rows.into_iter().enumerate() {
        let (high, away) = frame(kind);
        for (k, pose) in poses.into_iter().enumerate() {
            let l = Look { pose, coat: k as u8 % 2, ..Look::new(kind, Vec3::ZERO, 0.0) };
            let b = one(shapes, &l, 0.9 + 0.5 * k as f32);
            cell(&mut p, (i / 10 * 8 + k, i % 10), size, &b, Vec3::Y * high, away, 1.0);
        }
    }
    p
}

/// A face in pieces of a few metres: what reaches behind the camera is left out as a whole.
fn split(part: &mut Part, [a, b, c, d]: [Vec3; 4], colour: u32) {
    let (n, m) = ((a.distance(b) / 5.0).ceil().max(1.0), (a.distance(d) / 5.0).ceil().max(1.0));
    let at = |s: f32, t: f32| a.lerp(b, s / n).lerp(d.lerp(c, s / n), t / m);
    for i in 0..n as i32 {
        for j in 0..m as i32 {
            let (s, t) = (i as f32, j as f32);
            part.face([at(s, t), at(s + 1.0, t), at(s + 1.0, t + 1.0), at(s, t + 1.0)], colour);
        }
    }
}

/// The grounds in plain colours.
fn grounds(b: &mut Batch, s: &Shape) {
    let mut part = Part::default();
    for f in &s.faces {
        if f.four {
            split(&mut part, f.corners, f.colour);
        } else {
            part.face(f.corners, f.colour);
            // Three corners: the normal of the flat face, not of the doubled corner.
            let n = f.normal().into();
            part.verts.iter_mut().rev().take(4).for_each(|v| v.normal = n);
        }
    }
    for brick in s.bricks.iter().filter(|b| b.seen) {
        let (axes, h) = (brick.axes(), brick.size / 2.0);
        for (n, u, v) in [
            (Vec3::X, Vec3::Y, Vec3::Z),
            (Vec3::Y, Vec3::Z, Vec3::X),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (Vec3::NEG_X, Vec3::Z, Vec3::Y),
            (Vec3::NEG_Y, Vec3::X, Vec3::Z),
            (Vec3::NEG_Z, Vec3::Y, Vec3::X),
        ] {
            let corner = |a: f32, c: f32| brick.at + axes * ((n + u * a + v * c) * h);
            split(&mut part, [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)], brick.colour);
        }
    }
    b.part(&part, &glam::Affine3A::IDENTITY);
}

/// Some animals of each pen in their places, so that sizes can be compared.
fn place(shapes: &Shapes, from: Vec3, to: Vec3, angle: f32, size: (usize, usize)) -> Picture {
    let mut b = Batch::default();
    PIECES.iter().for_each(|s| grounds(&mut b, s));
    let sight = Sight { at: from, forward: (to - from).normalize(), time: 1.0 };
    for (i, pen) in PENS.iter().enumerate() {
        b.gate(Gate::Pen(i), 0.0, &sight);
        let mut n = 0;
        for (kind, many) in pen.kinds {
            for _ in 0..*many {
                n += 1;
                let along = (n as f32 * 0.618).fract() - 0.5;
                let deep = pen.brink() + 3.0 + 9.0 * (n as f32 * 0.37).fract();
                let mut at = pen.keep(pen.at(along * pen.wide() * 0.7, deep), kind.build().girth);
                if *kind == Kind::Snake {
                    let c = CASES[(n - 1) % 4];
                    at = pen.at(c.0, c.1);
                }
                let y = if *kind == Kind::Snake { CASE_FLOOR } else { 0.0 };
                let mut l = Look::new(*kind, lift(at, y), n as f32 * 2.1);
                l.coat = n as u8 % 2;
                shapes.draw(&l, &Sight { forward: sight.forward, ..sight }, &mut b);
            }
        }
    }
    b.gate(Gate::Wide, 0.0, &sight);
    b.gate(Gate::Bar, 0.0, &sight);
    let mut p = Picture::new(size.0, size.1, Vec3::new(0.66, 0.76, 0.86));
    p.draw(&b, &Eye { corner: (0, 0), size, from, to, angle });
    p
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let which = args.next().unwrap_or_else(|| "kinds".into());
    let out = args.next().unwrap_or_else(|| format!("{which}.png"));
    let shapes = Shapes::default();
    let wide = (960, 540);
    let see = |from: [f32; 3], to: [f32; 3]| place(&shapes, from.into(), to.into(), 0.95, wide);
    let picture = match which.as_str() {
        "kinds" => kinds(&shapes),
        "habits" => habits(&shapes),
        "above" => place(&shapes, Vec3::new(-270.0, 330.0, -790.0), Vec3::new(-270.0, 0.0, -806.0), 0.85, (1200, 1000)),
        "gate" => see([-292.0, 2.6, -680.0], [-300.0, 2.2, -720.0]),
        "path" => see([-262.0, 2.4, -751.0], [-222.0, 1.0, -776.0]),
        "plain" => see([-312.0, 2.2, -752.0], [-330.0, 1.2, -780.0]),
        "lions" => see([-340.0, 2.2, -834.5], [-346.0, 0.8, -862.0]),
        "monkeys" => see([-370.0, 2.2, -772.0], [-395.0, 1.8, -774.0]),
        "penguins" => see([-246.0, 2.0, -751.0], [-240.0, 0.3, -730.0]),
        "snakes" => see([-158.4, 1.8, -859.0], [-142.0, 1.2, -862.0]),
        "cafe" => see([-338.0, 2.0, -728.0], [-366.0, 1.5, -733.0]),
        _ => return Err("no such picture".into()),
    };
    picture.save(&out)?;
    Ok(())
}
