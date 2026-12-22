//! Draws what is under the cars to a PNG on the CPU, in about the light of the game's midday: each on its side above and on its roof
//! below, as somebody sees it who stands before it.
//!
//! `cargo run -p oc-bodywork --example underside -- <out.png> [ids]`; run it in the folder of the repository.

use glam::{Quat, Vec2, Vec3};
use oc_bodywork::underside::{self, TEXELS, Under};
use std::{error::Error, f32::consts::PI, fs::File, io::BufReader};

const SUN: Vec3 = Vec3::new(0.499, 0.767, 0.403);
const SUNLIGHT: Vec3 = Vec3::new(0.66, 0.60, 0.48);
const ABOVE: Vec3 = Vec3::new(0.54, 0.58, 0.66);
const BELOW: Vec3 = Vec3::new(0.40, 0.38, 0.38);
const CELL: [usize; 2] = [400, 260];

type Paint<'a> = Box<dyn Fn(Vec2) -> Vec3 + 'a>;

struct Picture {
    wide: usize,
    pixels: Vec<Vec3>,
    deep: Vec<f32>,
    corner: [usize; 2],
    eye: Vec3,
    turn: Quat,
}

impl Picture {
    fn face(&mut self, at: &[Vec3], uv: &[Vec2], paint: &Paint) {
        let n = (at[1] - at[0]).cross(at[at.len() - 1] - at[0]).normalize_or(Vec3::Y);
        let light = BELOW.lerp(ABOVE, n.y * 0.5 + 0.5) + SUNLIGHT * n.dot(SUN).max(0.0);
        let zoom = CELL[1] as f32 * 0.95;
        let seen: Vec<Vec3> = (at.iter())
            .map(|p| {
                let d = self.turn.inverse() * (*p - self.eye);
                Vec3::new(CELL[0] as f32 / 2.0 + d.x / -d.z * zoom, CELL[1] as f32 / 2.0 - d.y / -d.z * zoom, -d.z)
            })
            .collect();
        for k in 1..at.len() - 1 {
            let [a, b, c] = [0, k, k + 1].map(|i| seen[i]);
            let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if area >= 0.0 || a.z.min(b.z).min(c.z) < 0.1 {
                continue;
            }
            let span = |v: [f32; 3], end: usize| {
                let low = v.iter().copied().fold(f32::MAX, f32::min).clamp(0.0, end as f32);
                let high = v.iter().copied().fold(0.0, f32::max).clamp(0.0, end as f32);
                low as usize..high.ceil() as usize
            };
            for y in span([a.y, b.y, c.y], CELL[1]) {
                for x in span([a.x, b.x, c.x], CELL[0]) {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let edge = |a: Vec3, b: Vec3| ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)) / area;
                    let w = [edge(b, c) / a.z, edge(c, a) / b.z, edge(a, b) / c.z];
                    let near = w[0] + w[1] + w[2];
                    let i = (y + self.corner[1]) * self.wide + x + self.corner[0];
                    if w.iter().any(|w| *w < 0.0) || near <= self.deep[i] {
                        continue;
                    }
                    self.deep[i] = near;
                    let uv = (uv[0] * w[0] + uv[k] * w[1] + uv[k + 1] * w[2]) / near;
                    let (m, v) = ((x & 3) ^ (y & 3), y & 3);
                    let threshold = (((m & 1) << 3 | (v & 1) << 2 | (m & 2) | (v & 2) >> 1) as f32 + 0.5) / 16.0;
                    let c = (paint(uv) * light).clamp(Vec3::ZERO, Vec3::ONE);
                    self.pixels[i] = (c * 31.0 + threshold).floor().min(Vec3::splat(31.0)) / 31.0;
                }
            }
        }
    }
}

fn colour(hex: u32) -> Vec3 {
    Vec3::new((hex >> 16) as f32, (hex >> 8 & 255) as f32, (hex & 255) as f32) / 255.0
}

fn skin(path: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = png::Decoder::new(BufReader::new(File::open(path)?)).read_info()?;
    let mut data = vec![0; reader.output_buffer_size().ok_or("too large")?];
    reader.next_frame(&mut data)?;
    Ok(data)
}

/// The lowest and the furthest out.
fn low(faces: &[underside::Face]) -> (f32, f32) {
    let all = faces.iter().flat_map(|f| f.at);
    all.fold((f32::MAX, 0.0), |(y, x), p| (y.min(p.y), x.max(p.x.abs())))
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = args.next().ok_or("where to?")?;
    let mut ids: Vec<String> = args.collect();
    if ids.is_empty() {
        ids = ["mote_hatch", "sirel_sport", "carter_van", "dray_box"].map(String::from).into();
    }
    let texels: Vec<Vec3> = (0..TEXELS * TEXELS).map(|i| underside::texel(i % TEXELS, i / TEXELS).into()).collect();
    let (wide, high) = (CELL[0] * ids.len(), CELL[1] * 2);
    let sky = Vec3::new(0.62, 0.72, 0.80);
    let mut picture = Picture {
        wide,
        pixels: vec![sky; wide * high],
        deep: vec![0.0; wide * high],
        corner: [0, 0],
        eye: Vec3::ZERO,
        turn: Quat::IDENTITY,
    };
    for (column, id) in ids.iter().enumerate() {
        let folder = ["cars", "vehicles", "army"].into_iter().find(|f| std::path::Path::new(&format!("assets/{f}/{id}.json")).exists());
        let base = format!("assets/{}/{id}", folder.ok_or("no such car")?);
        let model: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{base}.json"))?)?;
        let skin = skin(&format!("{base}.png"))?;
        let vertices: Vec<[f32; 8]> = serde_json::from_value(model["vertices"].clone())?;
        let size: [f32; 3] = serde_json::from_value(model["size"].clone())?;
        let number = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0) as f32;
        let car = Under {
            vertices: &vertices,
            size: size.into(),
            z: serde_json::from_value(model["z"].clone())?,
            wheels: serde_json::from_value(model["wheels"].clone())?,
            radius: number(&model["wheelRadius"]),
            steer: number(&model["tuning"]["maxSteerRad"]),
            rear_drive: number(&model["tuning"]["rearDrive"]),
        };
        let start = std::time::Instant::now();
        let faces = underside::of(&car);
        println!("{id}: {:?}, low {:?}, {} faces in {:?}", underside::build(&car), low(&faces), faces.len(), start.elapsed());
        for (row, angle) in [PI / 2.0, PI * 0.97].into_iter().enumerate() {
            let turn = Quat::from_rotation_z(angle);
            let low = vertices.iter().map(|v| (turn * Vec3::new(v[0], v[1], v[2])).y).fold(f32::MAX, f32::min);
            let place = |p: Vec3| turn * p - Vec3::Y * low + Vec3::X * if row == 0 { -1.0 } else { 0.0 };
            // The side is seen from the player's camera, the roof from a little higher.
            let far = car.size.z * 0.62 + 0.7;
            let eye = [Vec3::new(far, 1.9, far * 0.35), Vec3::new(far * 0.75, 2.6 + car.size.y * 0.8, -far * 0.55)][row];
            let to = Vec3::new(0.0, car.size.x * 0.42, 0.0);
            (picture.corner, picture.eye) = ([column * CELL[0], row * CELL[1]], eye);
            let ahead = (to - eye).normalize();
            let right = ahead.cross(Vec3::Y).normalize();
            picture.turn = Quat::from_mat3(&glam::Mat3::from_cols(right, right.cross(ahead), -ahead));
            let road: Paint = Box::new(|uv| {
                let (x, y) = ((uv.x * 16.0).floor() as i64, (uv.y * 16.0).floor() as i64);
                Vec3::splat(0.33 + 0.05 * oc_bodywork::chance((x * 7919 + y) as u64, 3))
            });
            for i in 0..400 {
                let a = Vec3::new((i % 20) as f32 - 10.0, 0.0, (i / 20) as f32 - 10.0);
                let at = [a, a + Vec3::Z, a + Vec3::X + Vec3::Z, a + Vec3::X];
                picture.face(&at, &at.map(|p| Vec2::new(p.x, p.z) + 20.0), &road);
            }
            let body: Paint = Box::new(|uv| {
                let at = |v: f32| ((v.rem_euclid(1.0) * 128.0) as usize).min(127);
                let p = &skin[(at(uv.y) * 128 + at(uv.x)) * 4..][..4];
                let c = Vec3::new(p[0].into(), p[1].into(), p[2].into()) / 255.0;
                if (101..160).contains(&p[3]) { c * colour(0xb8c4cc) } else { c }
            });
            for t in vertices.chunks_exact(3) {
                let at = [0, 1, 2].map(|i| place(Vec3::new(t[i][0], t[i][1], t[i][2])));
                picture.face(&at, &[0, 1, 2].map(|i| Vec2::new(t[i][6], t[i][7])), &body);
            }
            for f in &faces {
                let under: Paint = Box::new(|uv| {
                    let at = |v: f32| ((v.rem_euclid(1.0) * TEXELS as f32) as usize).min(TEXELS - 1);
                    (texels[at(uv.y) * TEXELS + at(uv.x)] * colour(f.colour) * 2.0).min(Vec3::ONE)
                });
                picture.face(&f.at.map(place), &f.uv, &under);
            }
            let tyre = (car.radius * 0.5 - 0.1).max(0.105);
            for w in car.wheels.map(Vec3::from).iter().filter(|_| underside::build(&car) != underside::Build::Tracks) {
                let rim = |k: usize, side: f32| {
                    let a = k as f32 / 10.0 * 2.0 * PI;
                    place(Vec3::new(w.x + side, car.radius + a.cos() * car.radius, w.z + a.sin() * car.radius))
                };
                for k in 0..10 {
                    let paint = |hex: u32| -> Paint { Box::new(move |_| colour(hex)) };
                    picture.face(&[rim(k, -tyre), rim(k + 1, -tyre), rim(k + 1, tyre), rim(k, tyre)], &[Vec2::ZERO; 4], &paint(0x232428));
                    for side in [-tyre, tyre] {
                        let (a, b) = if side > 0.0 { (k, k + 1) } else { (k + 1, k) };
                        let hub = place(Vec3::new(w.x + side, car.radius, w.z));
                        let tone = if side * w.x < 0.0 { 0x232428 } else { [0xb4b8bc, 0x4a4d52][k % 2] };
                        picture.face(&[hub, rim(a, side), rim(b, side)], &[Vec2::ZERO; 3], &paint(tone));
                    }
                }
            }
        }
    }
    let mut encoder = png::Encoder::new(File::create(&out)?, wide as u32, high as u32);
    encoder.set_color(png::ColorType::Rgb);
    let bytes: Vec<u8> = picture.pixels.iter().flat_map(|p| (*p * 255.0).round().to_array().map(|v| v as u8)).collect();
    encoder.write_header()?.write_image_data(&bytes)?;
    Ok(())
}
