//! Draws every animal of the farm to a picture on the processor: `sheet <file.png> [birds]`. Each row is one kind: from the side,
//! from the front, walking, running, with the head down, lying.

use glam::{Mat3, Vec3};
use oc_farm::{
    batch::{Batch, Eye, Shapes},
    beast::{Figure, Kind},
    pose::joints,
};
use std::{f32::consts::FRAC_PI_2, io::Write};

const CELL: usize = 190;

struct Picture {
    wide: usize,
    dots: Vec<[u8; 3]>,
    depth: Vec<f32>,
}
impl Picture {
    fn new(wide: usize, high: usize) -> Picture {
        let dots = (0..wide * high).map(|i| if (i / wide / CELL + i % wide / CELL) % 2 == 0 { [126, 146, 120] } else { [136, 154, 130] });
        Picture { wide, dots: dots.collect(), depth: vec![f32::MAX; wide * high] }
    }
    /// Three corners in dots, the third number is the distance.
    fn triangle(&mut self, [a, b, c]: [Vec3; 3], colour: [u8; 3], (low, high): ([usize; 2], [usize; 2])) {
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        // Seen from behind, as the game leaves it out.
        if area > -1e-6 {
            return;
        }
        let (least, most) = (a.min(b).min(c), a.max(b).max(c));
        for y in (least.y.max(low[1] as f32) as usize)..=(most.y as usize).min(high[1] - 1) {
            for x in (least.x.max(low[0] as f32) as usize)..=(most.x as usize).min(high[0] - 1) {
                let p = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, 0.0);
                let edge = |a: Vec3, b: Vec3| ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)) / area;
                let (u, v, w) = (edge(b, c), edge(c, a), edge(a, b));
                let far = u * a.z + v * b.z + w * c.z;
                let i = y * self.wide + x;
                if u >= 0.0 && v >= 0.0 && w >= 0.0 && far < self.depth[i] {
                    (self.depth[i], self.dots[i]) = (far, colour);
                }
            }
        }
    }
    /// A mesh in one cell of the sheet, `scale` dots a metre, its foot low in the cell.
    fn draw(&mut self, b: &Batch, (column, row): (usize, usize), scale: f32) {
        let turn = Mat3::from_rotation_x(0.16);
        let light = Vec3::new(0.45, 0.8, 0.5).normalize();
        let (x0, y0) = ((column * CELL) as f32, (row * CELL) as f32);
        for t in b.indices.chunks_exact(3) {
            let i = t[0] as usize;
            if b.colours[i][3] == 7 {
                continue;
            }
            let n = Vec3::from_array(b.normals[i][..3].iter().map(|v| f32::from(*v) / 127.0).collect::<Vec<_>>().try_into().unwrap());
            let shade = 0.55 + 0.5 * n.dot(light).max(0.0);
            let colour = [0, 1, 2].map(|k| (f32::from(b.colours[i][k]) * shade).min(255.0) as u8);
            let corners = [t[0], t[1], t[2]].map(|k| {
                let p = turn * Vec3::from_array(b.positions[k as usize]);
                Vec3::new(x0 + CELL as f32 / 2.0 + p.x * scale, y0 + CELL as f32 * 0.86 - p.y * scale, -p.z)
            });
            self.triangle(corners, colour, ([column * CELL, row * CELL], [(column + 1) * CELL, (row + 1) * CELL]));
        }
    }
    /// A picture without packing: the smallest that every reader takes.
    fn save(&self, path: &str) {
        let high = self.dots.len() / self.wide;
        let mut raw = Vec::with_capacity(self.dots.len() * 3 + high);
        for row in self.dots.chunks_exact(self.wide) {
            raw.push(0);
            row.iter().for_each(|d| raw.extend(d));
        }
        let mut packed = vec![0x78, 0x01];
        let last = raw.len().div_ceil(65_535) - 1;
        for (i, part) in raw.chunks(65_535).enumerate() {
            packed.push((i == last) as u8);
            packed.extend((part.len() as u16).to_le_bytes());
            packed.extend((!(part.len() as u16)).to_le_bytes());
            packed.extend(part);
        }
        let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), v| ((a + u32::from(*v)) % 65_521, (b + (a + u32::from(*v)) % 65_521) % 65_521));
        packed.extend((b << 16 | a).to_be_bytes());
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk = |name: &[u8; 4], data: &[u8]| {
            let body = [name.as_slice(), data].concat();
            let mut crc = !0u32;
            for byte in &body {
                crc ^= u32::from(*byte);
                (0..8).for_each(|_| crc = if crc & 1 == 1 { crc >> 1 ^ 0xEDB8_8320 } else { crc >> 1 });
            }
            out.extend((data.len() as u32).to_be_bytes());
            out.extend(body);
            out.extend((!crc).to_be_bytes());
        };
        let head = [&(self.wide as u32).to_be_bytes()[..], &(high as u32).to_be_bytes(), &[8, 2, 0, 0, 0]].concat();
        chunk(b"IHDR", &head);
        chunk(b"IDAT", &packed);
        chunk(b"IEND", &[]);
        std::fs::File::create(path).unwrap().write_all(&out).unwrap();
    }
}

fn main() {
    let mut words = std::env::args().skip(1);
    let path = words.next().unwrap_or_else(|| "farm-animals.png".into());
    let birds = words.next().is_some();
    let shapes = Shapes::default();
    let coats = |k: Kind| if matches!(k, Kind::Cow | Kind::Goat | Kind::Pig | Kind::Hen | Kind::Duck | Kind::Sheep) { 3 } else { 1 };
    let mut rows: Vec<(Kind, u8)> = Vec::new();
    for k in Kind::ALL.into_iter().filter(|k| birds == (k.is_bird() || matches!(k, Kind::Dog | Kind::Cat))) {
        rows.extend((0..coats(k)).map(|c| (k, c)));
    }
    let mut picture = Picture::new(CELL * 8, CELL * rows.len());
    for (row, (kind, coat)) in rows.into_iter().enumerate() {
        let facts = kind.facts();
        let still = Figure::new(kind, coat, Vec3::ZERO, FRAC_PI_2);
        let walk = Figure { speed: facts.walk, phase: 1.1, ..still };
        let poses = [
            still,
            Figure { yaw: 0.35, ..still },
            Figure { yaw: FRAC_PI_2 * 1.7, ..still },
            walk,
            Figure { speed: facts.run, phase: 1.2, flap: if kind.is_bird() { 1.0 } else { 0.0 }, ..still },
            Figure { down: 1.0, ..still },
            Figure { rest: 1.0, yaw: 0.8, ..still },
            if kind.is_bird() { Figure { float: 1.0, yaw: 0.9, ..still } } else { Figure { fall: 1.0, ..still } },
        ];
        let long = (facts.half.z * 3.3).max(facts.half.y * 1.4);
        for (column, f) in poses.into_iter().enumerate() {
            let mut b = Batch::default();
            shapes.draw(&f, 0.0, &Eye { at: Vec3::new(0.0, 1.0, 4.0), forward: Vec3::NEG_Z, time: 0.4 }, &mut b);
            picture.draw(&b, (column, row), CELL as f32 / long);
        }
        let m = shapes.model(kind, coat);
        // How high the mouth is over the ground while it eats.
        let eats = joints(&Figure { down: 1.0, ..still }, m, 0.4);
        let low = m.near.iter().filter(|p| p.joint == 2).flat_map(|p| p.verts.iter().map(|v| eats[2].unwrap().transform_point3a(v.at).y));
        let low = low.fold(f32::MAX, f32::min);
        println!("{} {coat}: {} faces, {} from afar, eats at {low:.2} m", kind.name(), m.faces(false), m.faces(true));
    }
    picture.save(&path);
}
