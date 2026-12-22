//! Draws the lodge, the hides, the hunter's weapons and the tracks to a picture without a graphics card.
//!
//! `cargo run -p oc-hunting --example hunting-sheet -- out.png`

use glam::{Affine3A, Quat, Vec2, Vec3};
use oc_figures::{props::prop, sculpt};
use oc_hunting::{
    lodge::{self, HIDES, LODGE, Places},
    model::Batch,
    trail::{self, Trail},
};
use std::{error::Error, fs::File, io::BufWriter};

const CELL: (usize, usize) = (330, 230);
const GRID: (usize, usize) = (4, 3);
const SKY: [u8; 3] = [150, 176, 190];
const GRASS: [u8; 3] = [118, 146, 84];

struct Picture {
    pixels: Vec<[u8; 3]>,
    depth: Vec<f32>,
}

/// What a cell shows: the middle, pixels a metre, and from where: round to the right, and up, in radians.
#[derive(Clone, Copy)]
struct Look {
    middle: Vec3,
    scale: f32,
    turn: f32,
    up: f32,
}
impl Look {
    fn to_eye(&self) -> Vec3 {
        Vec3::new(self.turn.sin() * self.up.cos(), self.up.sin(), self.turn.cos() * self.up.cos())
    }
}

impl Picture {
    fn draw(&mut self, cell: (usize, usize), batch: &Batch, look: Look) {
        let to_eye = look.to_eye();
        let across = Vec3::Y.cross(to_eye).normalize();
        let up = to_eye.cross(across);
        let sun = Vec3::new(0.35, 0.8, 0.5).normalize();
        let (wide, high) = (CELL.0 as f32, CELL.1 as f32);
        let place = |i: u32| {
            let p = Vec3::from(batch.positions[i as usize]) - look.middle;
            Vec3::new(p.dot(across) * look.scale + wide / 2.0, high / 2.0 - p.dot(up) * look.scale, p.dot(to_eye))
        };
        for corner in batch.indices.chunks_exact(3) {
            let [r, g, b, code] = batch.colours[corner[0] as usize];
            let n = batch.normals[corner[0] as usize];
            let n = Vec3::new(f32::from(n[0]), f32::from(n[1]), f32::from(n[2])) / 127.0;
            if n.dot(to_eye) <= 0.0 || code == 7 {
                continue;
            }
            let light = if code == 13 { 1.0 } else { 0.55 + 0.45 * n.dot(sun).max(0.0) };
            let colour = [r, g, b].map(|c| (f32::from(c) * light).min(255.0) as u8);
            let [p, q, s] = [place(corner[0]), place(corner[1]), place(corner[2])];
            let area = (q - p).truncate().perp_dot((s - p).truncate());
            if area.abs() < 1e-6 {
                continue;
            }
            let (low, top) = (p.min(q).min(s), p.max(q).max(s));
            let x_of = |v: f32| v.clamp(0.0, wide) as usize;
            let y_of = |v: f32| v.clamp(0.0, high) as usize;
            for y in y_of(low.y.floor())..y_of(top.y.ceil()) {
                for x in x_of(low.x.floor())..x_of(top.x.ceil()) {
                    let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let a = (q.truncate() - at).perp_dot(s.truncate() - at) / area;
                    let b = (s.truncate() - at).perp_dot(p.truncate() - at) / area;
                    let c = 1.0 - a - b;
                    if a < 0.0 || b < 0.0 || c < 0.0 {
                        continue;
                    }
                    let deep = a * p.z + b * q.z + c * s.z;
                    let i = (cell.1 * CELL.1 + y) * CELL.0 * GRID.0 + cell.0 * CELL.0 + x;
                    if deep > self.depth[i] {
                        (self.depth[i], self.pixels[i]) = (deep, colour);
                    }
                }
            }
        }
    }
}

fn weapon(id: &str) -> Batch {
    let mut b = sculpt::Batch::default();
    if let Some(p) = prop(id) {
        b.stiff(&p.shape, &Affine3A::from_quat(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)));
    }
    Batch { positions: b.positions, normals: b.normals, uvs: b.uvs, colours: b.colours, indices: b.indices }
}

/// Meadow under everything that stands.
fn meadow(at: Vec3) -> Batch {
    let mut part = oc_hunting::model::Part::default();
    let c = |x: f32, z: f32| Vec3::new(x * 60.0, -0.02, z * 60.0);
    let [r, g, b] = GRASS;
    part.face([c(-1.0, -1.0), c(-1.0, 1.0), c(1.0, 1.0), c(1.0, -1.0)], [r, g, b, 0]);
    let mut batch = Batch::default();
    batch.part(&part, &Affine3A::from_translation(Vec3::new(at.x, 0.0, at.z)));
    batch
}

/// A few steps of a kind beside each other, away from the eye.
fn tracks(kinds: &[&'static str], hurt: bool) -> Batch {
    let mut trail = Trail::default();
    for (i, kind) in kinds.iter().enumerate() {
        for k in 0..5 {
            trail.tread(kind, Vec3::new(1.1 * i as f32, 0.0, 1.1 * k as f32), 0.0, hurt, 0.0);
        }
    }
    let shapes = trail::Shapes::default();
    let mut batch = Batch::default();
    trail.draw(&shapes, Vec3::ZERO, &mut batch);
    if hurt {
        shapes.maize(Vec3::new(2.4, 0.0, 2.2), &mut batch);
    }
    batch
}

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args().nth(1).ok_or("which file?")?;
    let size = (CELL.0 * GRID.0, CELL.1 * GRID.1);
    let mut picture = Picture { pixels: vec![SKY; size.0 * size.1], depth: vec![f32::MIN; size.0 * size.1] };
    let places = Places { lodge: true, hides: HIDES.to_vec() };
    let shapes = lodge::Shapes::default();
    let (seat, blind) = (HIDES[0], HIDES[1]);
    let look = |middle: Vec3, scale: f32, turn: f32, up: f32| Look { middle, scale, turn, up };
    let stands = [
        look(LODGE + Vec3::new(0.0, 1.9, 0.0), 21.0, 0.35, 0.22),
        look(LODGE + Vec3::new(0.0, 1.9, 0.0), 21.0, -0.9, 0.35),
        look(LODGE + Vec3::new(-0.6, 1.6, 2.4), 42.0, 0.12, 0.1),
        look(LODGE + Vec3::new(5.2, 1.2, 3.4), 90.0, 0.25, 0.12),
        look(seat.at + Vec3::Y * 1.9, 48.0, seat.yaw + 0.6, 0.18),
        look(seat.at + Vec3::Y * 1.9, 48.0, seat.yaw + 3.7, 0.25),
        look(blind.at + Vec3::Y * 0.6, 75.0, blind.yaw + 0.5, 0.3),
        look(blind.at + Vec3::Y * 0.6, 75.0, blind.yaw + 3.5, 0.45),
    ];
    for (i, view) in stands.into_iter().enumerate() {
        let cell = (i % GRID.0, i / GRID.0);
        let mut batch = Batch::default();
        shapes.draw(&places, 0x7f, view.middle + view.to_eye() * 12.0, &mut batch);
        picture.draw(cell, &meadow(view.middle), view);
        picture.draw(cell, &batch, view);
    }
    for (row, id) in ["crossbow", "marksman"].into_iter().enumerate() {
        let view = look(Vec3::new(0.05, 0.02 + if row == 0 { -0.14 } else { 0.16 }, 0.0), 290.0, 0.35, 0.5);
        picture.draw((0, 2), &weapon(id), view);
    }
    let ground = |x: f32, scale: f32| look(Vec3::new(x, 0.0, 2.2), scale, std::f32::consts::PI, 0.95);
    let rows: [(&[&str], bool, f32); 3] =
        [(&["deer", "boar", "rabbit"], false, 1.1), (&["fox", "bear", "alligator"], false, 1.1), (&["deer", "boar"], true, 1.2)];
    for (i, (kinds, hurt, x)) in rows.into_iter().enumerate() {
        let view = ground(x, 72.0);
        picture.draw((i + 1, 2), &meadow(Vec3::ZERO), view);
        picture.draw((i + 1, 2), &tracks(kinds, hurt), view);
    }
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(&path)?), size.0 as u32, size.1 as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    encoder.write_header()?.write_image_data(picture.pixels.as_flattened())?;
    println!("{path}: the lodge has {} corners", shapes.corners());
    Ok(())
}
