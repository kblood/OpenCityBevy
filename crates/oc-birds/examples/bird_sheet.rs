//! Draws every bird on a sheet, without a graphics card: `cargo run -p oc-birds --example bird_sheet -- sheet.png`. For each kind: from
//! the side and from the front, standing and walking, then in the air from the side, from below and from the front.

use glam::{Mat3, Vec3};
use oc_birds::{
    batch::{Batch, Shapes},
    bird::{Bird, Pose},
    frame::Luck,
    kinds::Kind,
};
use std::{fs::File, io::BufWriter};

const CELL: usize = 118;
const COLUMNS: usize = 9;

struct Sheet {
    wide: usize,
    high: usize,
    dots: Vec<[u8; 3]>,
    depth: Vec<f32>,
}

impl Sheet {
    /// Draws a mesh into a cell, seen along -z after a turn, so many dots to the metre.
    fn draw(&mut self, mesh: &Batch, turn: Mat3, middle: Vec3, scale: f32, column: usize, row: usize) {
        let light = Vec3::new(-0.4, 0.8, 0.5).normalize();
        let centre = Vec3::new((column * CELL + CELL / 2) as f32, (row * CELL + CELL / 2) as f32, 0.0);
        for t in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| {
                let p = turn * (Vec3::from(mesh.positions[i as usize]) - middle) * scale;
                centre + Vec3::new(p.x, -p.y, p.z)
            });
            let n = mesh.normals[t[0] as usize];
            let n = turn * Vec3::new(f32::from(n[0]), f32::from(n[1]), f32::from(n[2])).normalize_or_zero();
            // As on the screen: what looks away is not drawn.
            if n.z <= 0.0 {
                continue;
            }
            let shade = 0.55 + 0.45 * n.dot(light).max(0.0);
            let colour = mesh.colours[t[0] as usize];
            let area = (b - a).truncate().perp_dot((c - a).truncate());
            if area.abs() < 1e-6 {
                continue;
            }
            let (low, high) = (a.min(b).min(c), a.max(b).max(c));
            let cell = |v: f32, k: usize| v.clamp((k * CELL) as f32, ((k + 1) * CELL - 1) as f32) as usize;
            for y in cell(low.y, row)..=cell(high.y, row) {
                for x in cell(low.x, column)..=cell(high.x, column) {
                    let p = Vec3::new(x as f32 + 0.5, y as f32 + 0.5, 0.0);
                    let side = |u: Vec3, v: Vec3| (v - u).truncate().perp_dot((p - u).truncate()) / area;
                    let (wa, wb, wc) = (side(b, c), side(c, a), side(a, b));
                    let z = a.z * wa + b.z * wb + c.z * wc;
                    let i = y * self.wide + x;
                    if wa >= 0.0 && wb >= 0.0 && wc >= 0.0 && z > self.depth[i] {
                        self.depth[i] = z;
                        self.dots[i] = [0, 1, 2].map(|k| (f32::from(colour[k]) * shade) as u8);
                    }
                }
            }
        }
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("the name of the picture");
    // With a second word only this kind, four times as large; with a third one another coat.
    let one = std::env::args().nth(2).and_then(|name| Kind::named(&name));
    let coat = std::env::args().nth(3).and_then(|n| n.parse().ok()).unwrap_or(0);
    let kinds: Vec<Kind> = Kind::ALL.into_iter().filter(|k| one.is_none_or(|o| o == *k)).collect();
    let (wide, high) = (CELL * COLUMNS, CELL * kinds.len());
    let mut sheet = Sheet { wide, high, dots: vec![[150, 178, 196]; wide * high], depth: vec![f32::MIN; wide * high] };
    let shapes = Shapes::default();
    let side = Mat3::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    let front = Mat3::from_rotation_y(-0.35);
    let below = Mat3::from_rotation_x(-1.35) * Mat3::from_rotation_y(0.4);
    for (row, kind) in kinds.into_iter().enumerate() {
        let facts = kind.facts();
        let rests = if matches!(kind, Kind::Duck | Kind::Duckling | Kind::Swan) { Pose::Float } else { Pose::Stand };
        let special = match kind {
            Kind::Cormorant => Pose::Dry,
            Kind::Duck => Pose::Dabble,
            Kind::Osprey => Pose::Stoop,
            Kind::Hummingbird | Kind::Bat => Pose::Hover,
            Kind::Vulture | Kind::Hawk => Pose::Glide,
            Kind::Swan | Kind::Owl | Kind::Duckling => Pose::Sleep,
            _ => Pose::Low,
        };
        let views = [
            (rests, 0.0, 0.0, side),
            (rests, 0.0, 0.0, front),
            (Pose::Stand, 0.8, 1.2, side),
            (special, 1.3, 0.0, side),
            (special, 1.3, 0.0, front),
            (Pose::Fly, 0.5, 1.0, side),
            (Pose::Fly, 3.6, 1.0, side),
            (Pose::Glide, 1.0, 1.0, below),
            (Pose::Fly, 1.0, 1.0, front),
        ];
        for (column, (pose, phase, speed, turn)) in views.into_iter().enumerate() {
            let mut b = Bird { size: 1.0, coat, pose, phase, ..Bird::new(kind, Vec3::ZERO, 0.0, &mut Luck(1)) };
            b.velocity = Vec3::Z * speed;
            b.holds = kind == Kind::Osprey && column == 6;
            let mut mesh = Batch::default();
            shapes.pose(&b, true, 0.4, &mut mesh);
            let flat = if pose.flies() { 0.13 } else { 0.24 };
            let scale = CELL as f32 * flat / facts.girth.0;
            sheet.draw(&mesh, turn, b.middle(), scale, column, row);
        }
    }
    let file = BufWriter::new(File::create(&path).expect("the picture cannot be written"));
    let mut png = png::Encoder::new(file, sheet.wide as u32, sheet.high as u32);
    png.set_color(png::ColorType::Rgb);
    png.set_depth(png::BitDepth::Eight);
    let mut out = png.write_header().expect("no header");
    out.write_image_data(sheet.dots.as_flattened()).expect("no picture");
}
