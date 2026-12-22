//! Draws every kind to a picture without a graphics card: from the side, from the front, and as it moves.
//!
//! `cargo run -p oc-wildlife --example wildlife-sheet -- out.png [kind …]`

use glam::{Vec2, Vec3};
use oc_wildlife::{
    batch::{Batch, Eye, Shapes},
    creature::{Creature, Kind, Luck, Pose, Rig},
    places::Places,
    station::{CAMP_BINS, HUT, Station},
};
use std::{error::Error, f32::consts::FRAC_PI_2, fs::File, io::BufWriter};

const CELL: usize = 150;
const SKY: [u8; 3] = [150, 176, 190];
const GRASS: [u8; 3] = [118, 146, 84];

struct Picture {
    wide: usize,
    pixels: Vec<[u8; 3]>,
    depth: Vec<f32>,
}

impl Picture {
    /// Draws a batch into a cell. `across` and `up` are the axes of the picture; `scale` is pixels a metre.
    fn draw(&mut self, cell: (usize, usize), batch: &Batch, view: (Vec3, Vec3), middle: Vec3, scale: f32) {
        let (across, up) = view;
        let to_eye = across.cross(up);
        let sun = Vec3::new(0.35, 0.8, 0.5).normalize();
        let place = |i: u32| {
            let p = Vec3::from(batch.positions[i as usize]) - middle;
            Vec3::new(p.dot(across) * scale + CELL as f32 / 2.0, CELL as f32 / 2.0 - p.dot(up) * scale, p.dot(to_eye))
        };
        for corner in batch.indices.chunks_exact(3) {
            let first = corner[0] as usize;
            let [r, g, b, code] = batch.colours[first];
            let n = batch.normals[first];
            let n = Vec3::new(f32::from(n[0]), f32::from(n[1]), f32::from(n[2])) / 127.0;
            if n.dot(to_eye) <= 0.0 || code == 7 {
                continue;
            }
            let light = if code == 13 { 1.0 } else { 0.5 + 0.5 * n.dot(sun).max(0.0) + 0.1 * n.y };
            let colour = [r, g, b].map(|c| (f32::from(c) * light).min(255.0) as u8);
            let [p, q, s] = [place(corner[0]), place(corner[1]), place(corner[2])];
            let area = (q - p).truncate().perp_dot((s - p).truncate());
            if area.abs() < 1e-6 {
                continue;
            }
            let (low, high) = (p.min(q).min(s), p.max(q).max(s));
            let clip = |v: f32| v.clamp(0.0, CELL as f32) as usize;
            for y in clip(low.y.floor())..clip(high.y.ceil()) {
                for x in clip(low.x.floor())..clip(high.x.ceil()) {
                    let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let a = (q.truncate() - at).perp_dot(s.truncate() - at) / area;
                    let b = (s.truncate() - at).perp_dot(p.truncate() - at) / area;
                    let c = 1.0 - a - b;
                    if a < 0.0 || b < 0.0 || c < 0.0 {
                        continue;
                    }
                    let (deep, i) = (a * p.z + b * q.z + c * s.z, (cell.1 * CELL + y) * self.wide + cell.0 * CELL + x);
                    if deep > self.depth[i] {
                        (self.depth[i], self.pixels[i]) = (deep, colour);
                    }
                }
            }
        }
    }
}

/// How an animal is shown in a row: a pose, how fast it goes, and the phase of its legs.
fn shots(kind: Kind) -> Vec<(Pose, f32, f32)> {
    let mut all = vec![(Pose::Stand, 0.0, 0.0), (Pose::Stand, 0.0, 0.0), (Pose::Stand, 1.4, 1.2), (Pose::Stand, 6.0, 0.9)];
    all.extend(match kind.rig() {
        Rig::Four => [Pose::Low, Pose::Sit, Pose::Lie, Pose::Limp].map(|p| (p, 0.0, 0.0)),
        Rig::Snake => [Pose::Curl, Pose::Threat, Pose::Limp, Pose::Stand].map(|p| (p, 0.0, 1.0)),
        _ => [Pose::Alert, Pose::Sit, Pose::Swim, Pose::Limp].map(|p| (p, 0.0, 1.0)),
    });
    all.push(match kind {
        Kind::Otter => (Pose::Float, 0.0, 0.0),
        Kind::Armadillo => (Pose::Curl, 0.0, 0.0),
        Kind::Panther | Kind::Fox => (Pose::Creep, 0.8, 1.0),
        Kind::Boar => (Pose::Threat, 0.0, 0.0),
        _ => (Pose::Rear, 0.0, 0.0),
    });
    all
}

/// The ranger's hut and board, a bin of the camp, high grass and flowers, in the row under the animals.
fn station(picture: &mut Picture, row: usize) {
    let there = Vec3::new(-700.0, 0.0, 0.0);
    let mut places = Places { marsh: true, ..Places::default() };
    places.tufts.put(Vec2::new(there.x, there.z), there);
    places.flowers.put(Vec2::new(there.x + 30.0, there.z), there + Vec3::X * 30.0);
    let (hut, board, bin) = (HUT + Vec3::Y * 1.5, HUT + Vec3::new(-3.4, 1.1, 2.2), CAMP_BINS[0] + Vec3::Y * 0.6);
    let views = [
        (hut, 26.0, 0.0),
        (hut, 26.0, 0.6),
        (hut, 26.0, 2.6),
        (board, 60.0, 0.0),
        (board, 60.0, 0.6),
        (bin, 85.0, 0.0),
        (bin, 85.0, 0.7),
        (there + Vec3::Y * 0.6, 75.0, 0.4),
        (there + Vec3::new(30.0, 0.2, 0.0), 110.0, 0.4),
    ];
    for (column, (middle, scale, turn)) in views.into_iter().enumerate() {
        let (s, k) = f32::sin_cos(turn);
        let to_eye = (Vec3::new(s, 0.0, k) + Vec3::Y * 0.22).normalize();
        let across = Vec3::Y.cross(to_eye).normalize();
        let mut batch = Batch::default();
        let (station, from) = (Station::default(), middle + to_eye * 9.0);
        station.still(&places, true, from, &mut batch);
        station.sways(&oc_wildlife::station::swaying(&places, from), &Eye { at: from, forward: -to_eye, time: 0.0 }, &mut batch);
        picture.draw((column, row), &batch, (across, to_eye.cross(across)), middle, scale);
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("which file?")?;
    let named: Vec<String> = args.collect();
    let things = named.is_empty() || named.iter().any(|n| n == "station");
    let kinds: Vec<Kind> = Kind::ALL.into_iter().filter(|k| named.is_empty() || named.iter().any(|n| n == k.name())).collect();
    let (wide, high) = (CELL * 9, CELL * (kinds.len() + usize::from(things)));
    let mut picture = Picture { wide, pixels: vec![SKY; wide * high], depth: vec![f32::MIN; wide * high] };
    let shapes = Shapes::default();
    for (row, kind) in kinds.iter().enumerate() {
        // As big as fits the longest of its pictures.
        let model = shapes.model(*kind, 0);
        let mut size = 0.0f32;
        for part in &model.near {
            for p in part.faces.iter().flat_map(|f| f.corners) {
                size = size.max((p + Vec3::from(model.bones[part.joint].1)).abs().max_element());
            }
        }
        let scale = CELL as f32 / (size * 2.35);
        for (column, (pose, speed, phase)) in shots(*kind).into_iter().enumerate() {
            let mut c = Creature::new(*kind, Vec3::ZERO, 0.0, &mut Luck(row as u64));
            (c.pose, c.phase, c.size, c.velocity) = (pose, phase, 1.0, Vec3::Z * speed);
            c.coat = if column == 1 { 1 } else { 0 };
            let eye = Eye { at: Vec3::X, forward: Vec3::NEG_X, time: 0.3 };
            let mut batch = Batch::default();
            shapes.draw(&c, &eye, &mut batch);
            let middle = Vec3::Y * if pose == Pose::Swim || pose == Pose::Float { 0.0 } else { size * 0.45 };
            // A little from above, and half from the front where it stands for its portrait.
            let turn = if column == 1 { 0.45 } else { FRAC_PI_2 };
            let (s, k) = f32::sin_cos(turn);
            let eye_way = (Vec3::new(s, 0.0, k) + Vec3::Y * 0.22).normalize();
            let across = Vec3::Y.cross(eye_way).normalize();
            let up = eye_way.cross(across);
            for y in 0..CELL {
                let ground = CELL as f32 / 2.0 + middle.y * scale;
                if y as f32 > ground {
                    let from = (row * CELL + y) * wide + column * CELL;
                    picture.pixels[from..from + CELL].fill(GRASS);
                }
            }
            picture.draw((column, row), &batch, (across, up), middle, scale);
        }
    }
    if things {
        station(&mut picture, kinds.len());
    }
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(&path)?), wide as u32, high as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    encoder.write_header()?.write_image_data(picture.pixels.as_flattened())?;
    println!("{path}: {} kinds", kinds.len());
    Ok(())
}
