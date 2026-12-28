//! Draws the figures to PNG on the CPU, in the light of the game's midday, to judge shapes and poses without a window.
//!
//! `cargo run -p oc-figures --example sheet -- <picture> <out.png>`, where `<picture>` is one of `looks`, `close`, `acts`, `custody`, `fights`, `walk`,
//! `stairs`, `falls`, `rise`, `props`, `rides`, `driveby`, `water`, `boats`, `slopes`, `uniforms`, `pastimes`, `street`, `pavement`, `wardrobe`, `faces`, `eyes`,
//! `cockpit`; or
//! `bench` for the time 150 people take. `boats` puts them in the models of `assets/boats`, or of another folder named last, as
//! far as they are there.

use glam::{Affine3A, Quat, Vec2, Vec3, Vec3Swizzles};
use oc_city::collide::{Kind as Solid, Obb, World};
use oc_cockpit::{Dash, Face as OnDial, Parts, Style, mirror, needle, wheel};
use oc_figures::{
    acts::Doing,
    body::near,
    eyes::{self, EYE},
    figure::{Carries, Figure, Holds, Load, Now, Own, Perch, Seat, WHEEL, WHEEL_LEANS, Wheel},
    looks::{Cut, FieldDress, Hat, HatShape, Kind, Legs, Looks, Top},
    mirror::{View, picture},
    more::{Beard, Feet, Frames, Mask, More, Tattoo},
    props::{IDS, prop},
    rig::{HEAD, HIPS, SIDE, smooth},
    sculpt::{Batch, Sculpt, Shape, Skin},
    swim::{Afloat, Way},
};
use std::{error::Error, f32::consts::PI, time::Instant};

const SUN: Vec3 = Vec3::new(0.499, 0.767, 0.403);
const SUNLIGHT: Vec3 = Vec3::new(0.66, 0.60, 0.48);
const ABOVE: Vec3 = Vec3::new(0.54, 0.58, 0.66);
const BELOW: Vec3 = Vec3::new(0.40, 0.38, 0.38);
const DT: f32 = 1.0 / 60.0;
/// The colour code of the water in these pictures.
const WATER: u8 = 9;
/// Those of what shines by itself, and of what is in a car, out of the sun.
const LIT: u8 = 13;
const INSIDE: u8 = 67;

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
        // Shadows and water last, as they shine through.
        for blobs in [false, true] {
            for face in b.indices.as_chunks::<3>().0 {
                let i = face.map(|i| i as usize);
                if matches!(b.colours[i[0]][3], 7 | WATER) == blobs {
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
                let code = batch.colours[i[0]][3];
                let mut lid = None;
                if code == EYE {
                    // The same at the dots to the right and below, for how much of the eye a dot covers.
                    let uv = |q: Vec2| {
                        let edge = |a: Vec3, b: Vec3| ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)) / area;
                        let w = [edge(b, c) / a.z, edge(c, a) / b.z, edge(a, b) / c.z];
                        [0, 1, 2].map(|k| Vec2::from(batch.uvs[i[k]]) * w[k]).iter().sum::<Vec2>() / w.iter().sum::<f32>()
                    };
                    let here = uv(q);
                    let dot = (uv(q + Vec2::X) - here).abs() + (uv(q + Vec2::Y) - here).abs();
                    lid = eyes::eye(here, dot, Vec3::from_slice(&batch.colours[i[0]].map(|v| f32::from(v) / 255.0)));
                    if lid.is_none() {
                        continue;
                    }
                }
                let v = (x & 3, y & 3);
                let m = v.0 ^ v.1;
                let threshold = (((m & 1) << 3 | (v.1 & 1) << 2 | (m & 2) | (v.1 & 2) >> 1) as f32 + 0.5) / 16.0;
                let colour = if code == 7 {
                    let uv = of(&|k| Vec2::from(batch.uvs[k]).extend(0.0));
                    let d = (uv.xy() * 2.0 - 1.0).length();
                    let t = ((d - 0.35) / 0.65).clamp(0.0, 1.0);
                    if threshold > (1.0 - t * t * (3.0 - 2.0 * t)) * 0.62 {
                        continue;
                    }
                    Vec3::new(0.07, 0.075, 0.10)
                } else if code == WATER {
                    if threshold > 0.40 {
                        continue;
                    }
                    Vec3::new(0.16, 0.38, 0.50)
                } else {
                    let n = of(&|k| Vec3::from_slice(&batch.normals[k].map(|v| f32::from(v) / 127.0))).normalize_or(Vec3::Y);
                    let base = lid.unwrap_or_else(|| of(&|k| Vec3::from_slice(&batch.colours[k].map(|v| f32::from(v) / 255.0))));
                    let sun = if code == INSIDE { 0.0 } else { n.dot(SUN).max(0.0) };
                    if code == LIT { base } else { base * (BELOW.lerp(ABOVE, n.y * 0.5 + 0.5) + SUNLIGHT * sun) }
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
    gun: Option<(Vec3, Vec3)>,
    water: Option<Afloat>,
    load: Option<Load>,
    pulled: Option<[Vec3; 2]>,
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
            gun: None,
            water: None,
            load: None,
            pulled: None,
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
            gun: self.gun,
            water: self.water,
            load: self.load,
            pulled: self.pulled,
            target: self.target,
            own: None,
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

/// What only the player's wardrobe has, as its page shows it.
fn wardrobe(view: View) -> Picture {
    let base = Looks { hat: None, more: More::default(), ..Looks::new(Kind::Player, 0) };
    let tee = Looks { top: Top::Tee, cloth: 0xc9ccd0, trim: 0xc9ccd0, ..base };
    let hat = |shape| Some(Hat { shape, colour: 0x7a6a50, band: 0x2c323c });
    let shirts = [
        Looks {
            more: More { tattoos: [Some(Tattoo::Bands), Some(Tattoo::Waves)], frames: Some((Frames::Round, 0x1c1c20)), ..tee.more },
            ..tee
        },
        Looks {
            top: Top::Tank,
            more: More { tattoos: [Some(Tattoo::Full), Some(Tattoo::Vine)], frames: Some((Frames::Dark, 0x1c1c20)), ..tee.more },
            ..tee
        },
        Looks { top: Top::Polo, cut: Cut::Mohawk, more: More { tattoos: [Some(Tattoo::Checks); 2], feet: Feet::High, ..tee.more }, ..tee },
        Looks { top: Top::Sweater, cut: Cut::Sidecut, more: More { stripes: Some(0x2c5a7a), feet: Feet::Boots, ..tee.more }, ..tee },
        Looks {
            cut: Cut::Braids,
            more: More { bib: true, feet: Feet::Sandals, frames: Some((Frames::Reading, 0x5a2a20)), ..tee.more },
            ..tee
        },
        Looks {
            cut: Cut::Topknot,
            legs: Legs::Skirt,
            more: More { long: true, frames: Some((Frames::Wide, 0x2f7f6b)), ..tee.more },
            ..tee
        },
        Looks { top: Top::Swim, legs: Legs::Shorts, more: More { feet: Feet::Sandals, stripes: Some(0xe2c04c), ..tee.more }, ..tee },
        Looks { hat: hat(HatShape::Bucket), more: More { pockets: true, beard: Some(Beard::Stubble), ..tee.more }, ..tee },
        Looks { hat: hat(HatShape::Flat), more: More { beard: Some(Beard::Goatee), ..tee.more }, ..base },
        Looks { hat: hat(HatShape::Brimmed), beard: true, more: More { beard: Some(Beard::Long), ..tee.more }, ..base },
        Looks { more: More { mask: Some((Mask::Cloth, 0x9a3550)), beard: Some(Beard::Moustache), ..tee.more }, ..base },
        Looks { cut: Cut::Bald, more: More { mask: Some((Mask::Knitted, 0x2c323c)), ..tee.more }, ..base },
        Looks { more: More { mask: Some((Mask::Painted, 0xe9e2cf)), ..tee.more }, ..base },
        Looks { more: More { beard: Some(Beard::Moustache), ..tee.more }, ..base },
    ];
    let (wide, high) = (112, 200);
    let mut out = Picture::new(shirts.len() / 2 * wide * 2, high * 2, PAPER * 0.4);
    for (i, looks) in shirts.iter().enumerate() {
        for (k, yaw) in [0.45, if view == View::Head { 1.45 } else { 2.6 }].into_iter().enumerate() {
            let dots = picture(&near(looks), yaw, wide, high, view);
            let corner = (i % 7 * 2 + k, i / 7);
            for (d, dot) in dots.chunks(4).enumerate().filter(|d| d.1[3] > 0) {
                let at = (corner.1 * high + d / wide) * out.wide + corner.0 * wide + d % wide;
                out.pixels[at] = Vec3::new(f32::from(dot[0]), f32::from(dot[1]), f32::from(dot[2])) / 255.0;
            }
        }
    }
    out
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

/// Faces as large as in the game with 360 lines, from 1 to 6 metres away. The last one is knocked out.
fn gazes() -> Picture {
    let player = Looks::new(Kind::Player, 0);
    let frames = |f| Looks { more: More { frames: Some((f, 0x1c1c20)), ..player.more }, hat: None, ..player };
    let mut all: Vec<Looks> = [2, 5, 11, 25, 33].map(|seed| Looks { glasses: None, ..Looks::new(Kind::Civilian, seed) }).to_vec();
    all.extend([player, frames(Frames::Reading), Looks::new(Kind::Officer, 9)]);
    all.push(Looks { more: More { mask: Some((Mask::Knitted, 0x2c323c)), ..player.more }, hat: None, ..player });
    let cell = (84, 88);
    let far = [1.0, 1.5, 2.2, 3.2, 6.0];
    let mut g = Grid::new(all.len() + 1, far.len(), cell);
    for column in 0..=all.len() {
        let mut a = Actor { figure: Figure::new(all[column % all.len()], 1.0), ..Actor::new(Kind::Civilian, 0) };
        a.play(0.1, &World::default());
        let mut b = a.batch();
        if column == all.len() {
            for (uv, _) in b.uvs.iter_mut().zip(&b.colours).filter(|v| v.1[3] == EYE) {
                uv[1] += 8.0;
            }
        }
        let head = Vec3::from(a.figure.bones[HEAD].translation) + Vec3::Y * 0.12;
        for (row, away) in far.into_iter().enumerate() {
            let turn = [0.0, 0.5, -0.8][(column + row) % 3];
            let from = head + Quat::from_rotation_y(turn) * Vec3::new(0.0, 0.05 * away, away);
            let corner = (column * cell.0, row * cell.1);
            // 319 dots to a metre a metre away.
            g.picture.draw(&b, &Eye { corner, size: cell, from, to: head, angle: 2.0 * (cell.1 as f32 / 2.0 / 319.0).atan() });
        }
    }
    g.picture.grown(3)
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

/// What the police do with somebody else than the player: on the knees, the cuffs, a hand on the arm on the way to the car, and a slip.
fn custody() -> Picture {
    let mut g = Grid::new(8, 4, (170, 215));
    let flat = World::default();
    for row in 0..4 {
        let (mut cop, mut them) = (Actor::new(Kind::Officer, 5), Actor::new(if row < 2 { Kind::Criminal } else { Kind::Civilian }, 7));
        let places = [(Vec3::Z * 1.3, PI), (Vec3::Z * -0.75, 0.0), (Vec3::new(-0.6, 0.0, -0.2), 0.0), (Vec3::Z * 1.1, PI)];
        (cop.at, cop.yaw) = places[row];
        [&mut cop, &mut them].into_iter().for_each(|a| a.play(0.5, &flat));
        match row {
            0 => them.doing = Doing::Kneel,
            1 => (cop.doing, them.doing) = (Doing::Talk, Doing::Cuffed),
            2 => {
                them.doing = Doing::Cuffed;
                // The same as `src/join/custody.rs`.
                let hands = [Vec3::new(0.38, 1.12, 0.17), Vec3::new(-0.27, 0.90, 0.08)];
                cop.load = Some(Load::Thing(Holds { hands, fists: true, bent: false }));
                (cop.velocity, them.velocity) = (Vec3::Z * 1.35, Vec3::Z * 1.35);
            }
            _ => {
                cop.doing = Doing::Talk;
                cop.load = Some(Load::Box(Carries { size: Vec3::new(0.15, 0.02, 0.21), colour: 0xe9e6dc }));
            }
        }
        for column in 0..8 {
            [&mut cop, &mut them].into_iter().for_each(|a| a.play(0.2, &flat));
            let mut b = cop.batch();
            them.figure.draw(true, &mut b);
            g.put(column, row, &b, them.at + Vec3::new(0.0, 0.9, 0.2), 5.2, if column % 2 == 0 { 0.8 } else { 2.4 });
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

/// The colours of the army, as its lane has them.
const RIFLEMAN: FieldDress = FieldDress {
    helmet: 0x6b7350,
    helmet_band: 0x3a3f2c,
    vest: 0x565e40,
    shirt: 0x9a9468,
    trousers: 0x8a855c,
    trim: 0xc9b98a,
    boots: 0x4a3b2a,
    soles: 0x1f1b16,
    pack: Some(0x4c5338),
    goggles: None,
};
const CREWMAN: FieldDress = FieldDress { vest: 0x474e36, pack: None, goggles: Some(0x2c3a3e), ..RIFLEMAN };
const GUARD: FieldDress = FieldDress { helmet: 0xb5a678, pack: None, ..RIFLEMAN };
/// Those of the gangs: top, legs, hat.
const GANGS: [(u32, u32, Option<u32>); 3] =
    [(0xc9b78f, 0x5b4c3c, None), (0x2c3e5a, 0x30343a, Some(0x1f2a3c)), (0xe8e8e2, 0x2f4a38, Some(0x4f8a57))];

fn soldier(dress: &FieldDress, seed: u32) -> Actor {
    let looks = Looks::new(Kind::Officer, seed).in_field_dress(dress);
    Actor { figure: Figure::new(looks, seed as f32), wields: "harrier", ..Actor::new(Kind::Officer, seed) }
}

/// Soldiers and police, the gangs, a box carried, a body dragged; and soldiers and police at 40 m.
fn uniforms() -> Picture {
    let mut g = Grid::new(10, 7, (150, 230));
    let world = World::default();
    let high = Vec3::Y * 0.94;
    let police = || Actor::new(Kind::Officer, 9);
    for (i, mut a) in [soldier(&RIFLEMAN, 3), soldier(&CREWMAN, 4), soldier(&GUARD, 5), police()].into_iter().enumerate() {
        a.play(0.3, &world);
        g.put(2 * i, 0, &a.batch(), high, 4.0, 0.45);
        g.put(2 * i + 1, 0, &a.batch(), high, 4.0, 2.5);
    }
    for (i, dress) in [RIFLEMAN, CREWMAN].iter().enumerate() {
        let mut a = soldier(dress, 7 + i as u32);
        a.doing = Doing::Aim(0.0);
        a.play(0.5, &world);
        g.put(8 + i, 0, &a.batch(), high, 4.0, 1.0);
    }
    for i in 0..9 {
        let (top, legs, hat) = GANGS[i / 3];
        let seed = 11 + i as u32;
        let looks = Looks::new(Kind::Criminal, seed).in_colours(top, legs, hat);
        let mut a = Actor { figure: Figure::new(looks, seed as f32), ..Actor::new(Kind::Criminal, seed) };
        a.play(0.3, &world);
        g.put(i, 1, &a.batch(), high, 4.0, if i % 3 == 2 { 2.6 } else { 0.5 });
    }
    // The box: standing, walking, turning, crouched; from the front, the side and behind.
    let mut a = Actor::new(Kind::Player, 0);
    a.load = Some(Load::Box(Carries::default()));
    for column in 0..10 {
        a.crouch = column >= 8;
        a.velocity = Quat::from_rotation_y(a.yaw) * Vec3::Z * [0.0, 1.6, 1.6, 1.6, 1.6, 1.6, 1.6, 0.0, 0.0, 1.0][column];
        for _ in 0..if column == 0 { 40 } else { 18 } {
            a.yaw += if column == 5 { 0.06 } else { 0.0 };
            a.play(DT, &world);
        }
        let turn = a.yaw + [0.5, 1.57, 1.57, 1.57, 0.5, 2.6, 2.6, 0.0, 1.57, 0.9][column];
        g.put(column, 2, &a.batch(), a.at + high, 4.4, turn);
    }
    // The body: on its back, and on its belly.
    for (row, push) in [(3, Vec3::new(0.0, 0.5, 14.0)), (5, Vec3::new(1.0, 0.5, -14.0))] {
        let mut limp = Actor::new(Kind::Criminal, 5 + row as u32);
        limp.yaw = if row == 3 { PI } else { 0.0 };
        limp.play(0.4, &world);
        limp.figure.hit(push, Vec3::Y * 1.3);
        limp.doing = Doing::Limp;
        limp.play(3.0, &world);
        let mut by = Actor::new(Kind::Player, 0);
        let hands = limp.figure.limp.as_ref().map_or(Vec3::ZERO, |l| l.hands(Vec3::NEG_Z * 9.0)[0]);
        by.at = hands.with_y(0.0) - Vec3::Z * 0.7;
        by.yaw = PI;
        by.play(0.3, &world);
        for column in 0..20 {
            let (steps, yaw, speed) = match column {
                0 => (0, PI, 0.0),
                1..6 => (7, PI, 0.0),
                6..11 => (20, PI, 1.0),
                11..15 => (18, PI + 0.4 * (column - 10) as f32, 1.0),
                15..17 => (30, PI + 1.6, 1.0),
                _ => (12, PI + 1.6, 1.4),
            };
            by.yaw = yaw;
            for _ in 0..steps {
                let pull = limp.figure.limp.as_ref().filter(|_| column < 17).map(|l| (l.middle(), l.hands(by.at)));
                by.load = pull.map(|(middle, hands)| Load::Body { middle, hands });
                limp.pulled = pull.and_then(|_| by.figure.grips(by.at));
                by.velocity = Quat::from_rotation_y(yaw) * Vec3::Z * speed;
                by.play(DT, &world);
                limp.play(DT, &world);
            }
            let mut b = by.batch();
            limp.figure.draw(true, &mut b);
            let middle = by.at + Vec3::Y * 0.6 + Vec3::Z * 0.5;
            floor(&mut b, &world, middle, 0.2);
            g.put(column % 10, row + column / 10, &b, middle, 6.0, 1.2);
        }
    }
    // What the game shows of soldiers and police at 40 m: 320 x 180 for an angle of 1.03, here a strip of it, enlarged.
    let mut far = Picture::new(150, 14, Vec3::new(0.60, 0.68, 0.76));
    let mut b = Batch::default();
    for i in 0..16 {
        let seed = 30 + i as u32;
        let mut a = match i % 4 {
            0 => soldier(&RIFLEMAN, seed),
            1 => Actor::new(Kind::Officer, seed),
            2 => soldier(&GUARD, seed),
            _ => Actor::new(Kind::Officer, seed),
        };
        a.at = Vec3::new(i as f32 * 2.1 - 15.8, 0.0, 41.0);
        a.yaw = if i / 4 % 2 == 0 { PI + 0.4 } else { 0.3 };
        a.play(0.3, &world);
        a.figure.draw(false, &mut b);
    }
    let angle = 2.0 * ((0.5f32 * 1.03).tan() * 14.0 / 180.0).atan();
    far.draw(&b, &Eye { corner: (0, 0), size: (150, 14), from: Vec3::new(0.0, 1.5, 0.0), to: Vec3::new(0.0, 0.95, 41.0), angle });
    let far = far.grown(10);
    let mut out = Picture::new(g.picture.wide, g.picture.high + far.high, PAPER);
    out.pixels[..g.picture.pixels.len()].copy_from_slice(&g.picture.pixels);
    out.pixels[g.picture.pixels.len()..].copy_from_slice(&far.pixels);
    out
}

fn quad(b: &mut Batch, corners: [Vec3; 4], colour: [u8; 4]) {
    let first = b.positions.len() as u32;
    for p in corners {
        b.positions.push(p.into());
        b.normals.push([0, 127, 0, 0]);
        b.uvs.push([0.0; 2]);
        b.colours.push(colour);
    }
    b.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
}

/// Water round a place, seen from both sides.
fn water(b: &mut Batch, middle: Vec3, half: f32) {
    let at = [(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0)].map(|(x, z)| middle + Vec3::new(x, 0.0, z) * half);
    quad(b, at, [0, 0, 0, WATER]);
    quad(b, [at[3], at[2], at[1], at[0]], [0, 0, 0, WATER]);
}

/// Triangles of a car or boat file: place, normal, texture.
fn model(b: &mut Batch, vertices: &serde_json::Value, place: &Affine3A, colour: [u8; 4], below: f32) {
    let read = |v: &serde_json::Value| -> [f32; 6] { std::array::from_fn(|i| v[i].as_f64().unwrap_or(0.0) as f32) };
    let all: Vec<[f32; 6]> = vertices.as_array().into_iter().flatten().map(read).collect();
    for t in all.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|v| v[1] < below)) {
        for v in t {
            b.indices.push(b.positions.len() as u32);
            b.positions.push(place.transform_point3(Vec3::from_slice(v)).into());
            let n = place.transform_vector3(Vec3::from_slice(&v[3..])).normalize_or(Vec3::Y) * 127.0;
            b.normals.push([n.x as i8, n.y as i8, n.z as i8, 0]);
            b.uvs.push([0.0; 2]);
            b.colours.push(colour);
        }
    }
}

fn file(path: &str) -> serde_json::Value {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Shooting out of a car without its roof, as driver on the left and as passenger on the right, and from a bike.
fn driveby() -> Picture {
    let mut g = Grid::new(8, 5, (190, 190));
    let car = file("assets/cars/linden_saloon.json");
    let flat = World::default();
    for (row, seat, away) in [(0, 0u8, 0.0f32), (1, 0, 1.0), (2, 1, 0.0), (3, 1, 1.0), (4, 9, 0.0)] {
        let side = if seat == 0 { 1.0 } else { -1.0 };
        for (column, degrees) in [-15.0f32, 0.0, 35.0, 70.0, 100.0, 130.0, 60.0, 0.0].into_iter().enumerate() {
            let bike = seat == 9;
            let hips = if bike { Vec3::Y * 0.80 } else { Vec3::new(side * 0.41, 0.50, 0.55) };
            let a = degrees.to_radians() * side;
            let up = if column == 6 { 0.5f32 } else { -0.08 };
            let way = Vec3::new(a.sin() * up.cos(), up.sin(), a.cos() * up.cos());
            let mut p = Actor::new(if seat == 0 { Kind::Player } else { Kind::Criminal }, column as u32);
            p.at = hips;
            p.seat = Some(Seat::car(hips, Quat::IDENTITY, (seat != 1).then_some(0.0)));
            p.doing = Doing::Sit;
            p.play(0.3, &flat);
            let from = if bike { Vec3::new(0.0, 1.3, 0.45) } else { Vec3::new(side * 1.197, 1.05, hips.z + 0.45) };
            (p.doing, p.wields, p.gun) = (if column == 7 { Doing::Reload } else { Doing::Aim(up) }, "kestrel", Some((from, way)));
            p.play(0.5, &flat);
            let mut b = p.batch();
            if !bike {
                model(&mut b, &car["vertices"], &Affine3A::IDENTITY, [170, 60, 50, 0], 0.93);
            }
            for i in 0..6 {
                let q = p.figure.muzzle().unwrap_or(from) + way * (0.25 + 0.25 * i as f32);
                let (u, v) = (way.cross(Vec3::Y).normalize() * 0.015, Vec3::Y * 0.015);
                quad(&mut b, [q - u - v, q + u - v, q + u + v, q - u + v], [255, 220, 60, 0]);
                quad(&mut b, [q - u + v, q + u + v, q + u - v, q - u - v], [255, 220, 60, 0]);
            }
            g.put(column, row, &b, hips + Vec3::new(side * 0.35, 0.35, 0.1), 5.0, side * (1.0 + 0.9 * away));
        }
    }
    g.picture
}

/// Treading, both crawls, a dive and the way up, swimming below, both jumps, up a ladder, and a body that floats. The water is
/// 2 m under the quay, and the bodies move as those of the water crate do.
fn swims() -> Picture {
    const SURFACE: f32 = -2.0;
    let mut g = Grid::new(10, 9, (170, 170));
    let world = World::default();
    for row in 0..9 {
        let mut a = Actor::new(if row % 2 == 0 { Kind::Player } else { Kind::Civilian }, row as u32 + 1);
        let way = if row == 4 { Way::Under } else { Way::Surface };
        let mut stroke = 0.0f32;
        a.at = Vec3::new(0.0, SURFACE - if row == 4 { 3.0 } else { 1.46 }, 0.0);
        let mut go = |a: &mut Actor, way: Way, v: Vec3, seconds: f32| {
            for _ in 0..(seconds / DT).round() as usize {
                let effort = (v.length() / 1.2).min(1.0) * if v.length() > 1.5 { 1.0 } else { 0.6 };
                stroke = (stroke + (0.42 + 0.55 * effort) * DT).fract();
                (a.water, a.velocity) = (Some(Afloat { surface: SURFACE, way, stroke }), v);
                a.at += v * DT;
                a.step(&world);
            }
        };
        let mut v = Vec3::Z * [0.0, 1.2, 2.05, 1.2, 1.3, 2.2, 3.5, 0.0, 0.0][row];
        match row {
            5 | 6 => {
                (a.at, a.yaw) = (Vec3::new(0.0, 0.0, -0.2), PI);
                v = Vec3::new(0.0, 2.5, -v.z);
                a.play(0.5, &world);
            }
            7 => {
                a.at.z = -0.45;
                go(&mut a, way, v, 1.0);
            }
            _ => go(&mut a, way, v, 1.5),
        }
        if row == 8 {
            a.figure.hit(Vec3::new(4.0, 0.0, -14.0), a.at + Vec3::new(0.1, 1.4, 0.1));
            a.doing = Doing::Limp;
        }
        for column in 0..10 {
            match row {
                0..3 => go(&mut a, way, v, [0.24, 0.16, 0.13][row]),
                3 => {
                    // Down, along, and up again.
                    let k = [0, 1, 1, 1, 2, 2, 3, 3, 3, 4][column];
                    let v = [v, Vec3::new(0.0, -1.25, 0.9), Vec3::new(0.0, 0.1, 1.3), Vec3::new(0.0, 1.35, 0.6), Vec3::ZERO][k];
                    go(&mut a, if matches!(k, 1..4) { Way::Under } else { Way::Surface }, v, 0.30);
                }
                4 => go(&mut a, way, v, 0.14),
                5 | 6 => {
                    for _ in 0..8 {
                        let deep = SURFACE - 1.46 - a.at.y;
                        if deep > -0.5 {
                            v.y += (deep.clamp(-1.0, 1.0) * 6.0 - v.y * 5.0) * DT;
                            v.z *= 1.0 - 2.5 * DT;
                        } else {
                            v.y -= 11.0 * DT;
                        }
                        go(&mut a, if row == 6 && column < 9 { Way::Under } else { Way::Surface }, v, DT);
                    }
                }
                7 => {
                    // Two seconds up the ladder, 0.9 over the edge.
                    let from = [0.0f32, 0.3, 0.75, 1.2, 1.65, 2.1, 2.3, 2.45, 2.6, 2.75][column];
                    let to = [0.3, 0.75, 1.2, 1.65, 2.1, 2.3, 2.45, 2.6, 2.75, 3.4][column];
                    for k in (from / DT).round() as usize..(to / DT).round() as usize {
                        let t = k as f32 * DT;
                        let up = -3.46 + 2.31 * (t / 2.0).min(1.0);
                        let over = ((t - 2.0) / 0.9).max(0.0);
                        a.at = Vec3::new(0.0, up + 1.15 * smooth(over / 0.7), -0.45 + 0.95 * smooth((over - 0.35) / 0.65));
                        a.water = (over < 1.0).then_some(Afloat { surface: SURFACE, way: Way::Climb { land: Vec3::Z * 0.5 }, stroke: 0.0 });
                        a.step(&world);
                    }
                }
                _ => {
                    for _ in 0..[1, 8, 10, 12, 15, 20, 30, 60, 120, 240][column] {
                        a.step(&world);
                    }
                }
            }
            let mut b = a.batch();
            let hips = Vec3::from(a.figure.bones[HIPS].translation);
            if matches!(row, 5..=7) {
                for (near, far, down) in [(0.0, 0.0, -3.6), (0.0, 1.2, 0.0)] {
                    let front =
                        [(-2.0, 0.0, far), (-2.0, down, near), (2.0, down, near), (2.0, 0.0, far)].map(|p| Vec3::from(p) - Vec3::Y * 0.01);
                    quad(&mut b, front, [150, 140, 125, 0]);
                    quad(&mut b, [front[3], front[2], front[1], front[0]], [150, 140, 125, 0]);
                }
            }
            water(&mut b, Vec3::new(hips.x, SURFACE, if row == 7 { -1.8 } else { hips.z }), 1.8);
            let middle = match row {
                0..3 => Vec3::new(hips.x, SURFACE - 0.1, hips.z),
                7 => Vec3::new(0.0, hips.y, -0.2),
                8 => hips.with_y(SURFACE),
                _ => hips,
            };
            let turn = [0.6, 1.45, 1.45, 1.45, 1.45, 1.7, 1.45, 1.75, 1.1][row];
            g.put(column, row, &b, middle, 5.0, turn);
        }
    }
    g.picture
}

/// Everybody in their seats in the boats, one row with the rowing stroke, one on the jet ski through a bend.
fn boats(folder: &str) -> Picture {
    let mut g = Grid::new(8, 5, (240, 190));
    let flat = World::default();
    let v3 = |v: &serde_json::Value| Vec3::from_array(std::array::from_fn(|i| v[i].as_f64().unwrap_or(0.0) as f32));
    let names = ["skerry_speedboat", "reed_airboat", "harbour_rib", "cormorant_trawler", "tern_sloop", "heron_cruiser", "harbour_patrol"];
    let mut show = |cell: (usize, usize), id: &str, turns: &[f32], bend: f32, view: f32, away: f32| {
        let boat = file(&format!("{folder}/{id}.json"));
        let parts = boat["parts"].as_array().cloned().unwrap_or_default();
        let turn = turns.last().copied().unwrap_or(0.0);
        let mut crew: Vec<Actor> = Vec::new();
        let (mut heading, mut at) = (0.0f32, Vec3::ZERO);
        let mut place = Affine3A::IDENTITY;
        for (step, turn) in turns.iter().enumerate() {
            let (dt, speed) = (if turns.len() > 1 { DT } else { 0.0 }, if bend != 0.0 { 14.0 } else { 0.0 });
            heading += bend * dt;
            at += Vec3::new(heading.sin(), 0.0, heading.cos()) * speed * dt;
            let roll = if id == "tern_sloop" || id == "cormorant_trawler" { 0.22 } else { bend * 0.18 };
            let whole = Quat::from_rotation_y(heading) * Quat::from_rotation_z(-roll);
            place = Affine3A::from_rotation_translation(whole, at);
            for (i, seat) in boat["seats"].as_array().into_iter().flatten().enumerate() {
                let (here, yaw) = (v3(&seat["at"]), seat["yaw"].as_f64().unwrap_or(0.0) as f32);
                let perch = match seat["pose"].as_str() {
                    Some("astride") => Perch::Astride,
                    Some("stand") => Perch::Stand,
                    Some("row") => Perch::Row,
                    _ => Perch::Sit,
                };
                let end = |name: &str, best: &dyn Fn(Vec3) -> f32| {
                    let part = parts.iter().find(|p| p["name"] == name)?;
                    let (pivot, about) = (v3(&part["pivot"]), v3(&part["axis"]).normalize_or(Vec3::Y));
                    let points = part["vertices"].as_array()?.iter().map(v3);
                    let p = points.max_by(|a, b| best(*a).total_cmp(&best(*b)))?;
                    Some(place.transform_point3(oar(name, *turn, about) * (p - pivot) + pivot))
                };
                // Hands and feet as the water crate has them.
                let pair = |x: f32, y: f32, z: f32| SIDE.map(|s| Vec3::new(s * x, y, z));
                let (hands, feet, up) = match perch {
                    Perch::Sit => (if i == 0 { pair(0.17, 0.32, 0.42) } else { pair(0.16, 0.02, 0.30) }, pair(0.13, -0.40, 0.46), 0.0),
                    Perch::Astride => (pair(0.20, 0.08, 0.28), pair(0.30, -0.44, 0.10), 0.0),
                    Perch::Stand => (pair(0.26, 0.02, 0.10), pair(0.14, -0.93, 0.0), 0.93),
                    Perch::Row => (pair(0.22, 0.24, 0.40), pair(0.12, -0.28, 0.62), 0.0),
                };
                let own = whole * Quat::from_rotation_y(yaw);
                let hips = place.transform_point3(here + Vec3::Y * up);
                let mut hands = hands.map(|h| hips + own * h);
                let held = match (i, perch) {
                    (_, Perch::Row) => [end("oar_left", &|p| -p.x), end("oar_right", &|p| p.x)],
                    (0, _) => [end("handlebar", &|p| p.x), end("handlebar", &|p| -p.x)],
                    _ => [None; 2],
                };
                for (hand, held) in hands.iter_mut().zip(held) {
                    *hand = held.unwrap_or(*hand);
                }
                if step == 0 {
                    crew.push(Actor::new([Kind::Player, Kind::Civilian, Kind::Officer][i % 3], i as u32 + 3));
                }
                let a = &mut crew[i];
                a.at = hips;
                a.doing = Doing::Sit;
                let lean = if perch == Perch::Astride { 0.22 } else { 0.0 };
                a.seat = Some(Seat { perch, hips, turn: own, hands: Some(hands), feet: feet.map(|f| hips + own * f), lean, bows: 0.0 });
                a.step(&flat);
            }
        }
        let mut b = Batch::default();
        for a in &crew {
            a.figure.draw(true, &mut b);
        }
        for part in &parts {
            let name = part["name"].as_str().unwrap_or("");
            let (pivot, about) = (v3(&part["pivot"]), v3(&part["axis"]).normalize_or(Vec3::Y));
            let turned = if matches!(name, "handlebar" | "oar_left" | "oar_right") { oar(name, turn, about) } else { Quat::IDENTITY };
            let own = Affine3A::from_translation(pivot) * Affine3A::from_quat(turned) * Affine3A::from_translation(-pivot);
            let colour = if name == "hull" { [190, 190, 180, 0] } else { [70, 74, 82, 0] };
            if name != "glass" {
                model(&mut b, &part["vertices"], &(place * own), colour, 2.3);
            }
        }
        let middle = crew.first().map_or(at, |a| a.at);
        g.put(cell.0, cell.1, &b, middle + Vec3::Y * 0.15, away, heading + view);
    };
    for (i, name) in names.into_iter().enumerate() {
        show((i, 0), name, &[0.3], 0.0, 2.3, 7.0);
        show((i, 1), name, &[0.3], 0.0, 0.7, 7.0);
    }
    for i in 0..8 {
        let phase = |t: f32| t * std::f32::consts::TAU / 2.2;
        let turns: Vec<f32> = (0..60 + i * 17).map(|k| phase(k as f32 * DT)).collect();
        show((i, 2), "otter_rowboat", &turns, 0.0, -1.2, 5.5);
        let bend = [0.0, 0.7, 1.3, -1.3][i % 4];
        show((i, 3), "gannet_jetski", &vec![bend * 0.3; 60], bend, if i < 4 { 0.5 } else { 2.0 }, 5.5);
        show((i, 4), names[i % 7], &[0.0], 0.0, 1.57, 5.0);
    }
    g.picture
}

/// How a part is turned: bars by the angle, oars through a stroke at this phase.
fn oar(name: &str, turn: f32, about: Vec3) -> Quat {
    match name {
        "oar_left" | "oar_right" => {
            let side = if name == "oar_left" { 1.0 } else { -1.0 };
            Quat::from_rotation_y(side * 0.55 * turn.cos()) * Quat::from_rotation_z(-side * 0.16 * turn.sin())
        }
        _ => Quat::from_axis_angle(about, turn),
    }
}

/// Up, down and across a hill.
fn slopes() -> Picture {
    let mut g = Grid::new(8, 4, (170, 200));
    let hill = |z: f32, tilt: f32| Obb::new(Vec3::new(0.0, 0.0, z), Vec3::new(30.0, 4.0, 30.0), 0.0, tilt, Solid::Floor);
    let world = World::from_boxes(vec![hill(0.0, 0.3), hill(100.0, -0.3)]);
    for (row, (z, yaw, speed)) in [(-4.0, 0.0f32, 1.4), (104.0, 0.0, 1.4), (0.0, 1.57, 1.4), (0.0, 0.8, 0.0)].into_iter().enumerate() {
        let mut a = Actor::new(Kind::Player, row as u32);
        a.at = Vec3::new(-2.0, world.ground(Vec2::new(-2.0, z), 20.0, 0.0), z);
        (a.yaw, a.velocity) = (yaw, Vec3::new(yaw.sin(), 0.0, yaw.cos()) * speed);
        a.play(1.0, &world);
        for column in 0..8 {
            a.play(0.12, &world);
            let mut b = a.batch();
            floor(&mut b, &world, a.at, a.at.y + 1.5);
            g.put(column, row, &b, a.at + Vec3::Y * 0.5, 3.4, 1.45 + if row == 2 { -0.2 } else { 0.0 });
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
            a.seat = Some(Seat { perch: Perch::Sit, hips: to(seat), turn, hands: Some(hands), feet, lean, bows: 0.0 });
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

/// Tops of 0.74 and 0.415 m on legs, before and under somebody who sits at the origin.
fn furniture(table: bool) -> Shape {
    let (mut s, on) = (Sculpt::default(), Skin::on(HIPS));
    let mut top = |high: f32, z: f32, wide: f32, deep: f32, colour: u32| {
        s.cube(Vec3::new(0.0, high - 0.02, z), Vec3::new(wide, 0.04, deep), on, colour);
        for (x, y) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let leg = Vec3::new(x * (wide / 2.0 - 0.04), (high - 0.04) / 2.0, z + y * (deep / 2.0 - 0.04));
            s.cube(leg, Vec3::new(0.04, high - 0.04, 0.04), on, 0x50545c);
        }
    };
    top(0.415, -0.03, if table { 0.42 } else { 1.2 }, 0.42, 0x8a6a48);
    if table {
        top(0.74, 0.65, 0.80, 0.70, 0x9a7a55);
    }
    s.finish()
}

fn jogger(seed: u32) -> Actor {
    let looks = Looks::new(Kind::Civilian, seed).in_running_clothes();
    Actor { figure: Figure::new(looks, seed as f32), doing: Doing::Jog, ..Actor::new(Kind::Civilian, seed) }
}

/// Somebody at a meal, at this second of the nine it takes.
fn eater(seed: u32, at: Vec3, yaw: f32, table: bool, second: f32) -> Actor {
    let mut a = Actor::new(Kind::Civilian, seed);
    (a.at, a.yaw, a.doing) = (at, yaw, Doing::Eat { table });
    a.seat = Some(Seat::bench(at, yaw, a.figure.frame.size));
    a.play((second - seed as f32 - 1.0).rem_euclid(9.0) + 1.0, &World::default());
    a
}

/// Each pastime from the front and from behind: phones and an umbrella that opens; umbrellas; the guitar and its beat; meals;
/// jogging, and below it a run for one's life.
fn pastimes() -> Picture {
    let mut g = Grid::new(12, 6, (150, 215));
    let flat = World::default();
    let high = Vec3::Y * 1.05;
    let both = |g: &mut Grid, column: usize, row: usize, a: &Actor, more: Option<&Shape>| {
        let mut b = a.batch();
        if let Some(shape) = more {
            b.stiff(shape, &Affine3A::from_rotation_translation(Quat::from_rotation_y(a.yaw), a.at));
        }
        g.put(column, row, &b, a.at + high, 4.9, a.yaw + 0.45);
        g.put(column + 1, row, &b, a.at + high, 4.9, a.yaw + 2.7);
    };
    let someone = |seed: u32, doing: Doing, speed: f32, seconds: f32| {
        let mut a = Actor::new(Kind::Civilian, seed);
        (a.doing, a.velocity) = (doing, Vec3::Z * speed);
        a.play(seconds, &flat);
        a
    };
    let film = |both: bool| Doing::Film { both };
    for (i, (doing, speed)) in [(film(true), 0.0), (film(true), 1.2), (film(false), 0.0), (film(false), 1.2)].into_iter().enumerate() {
        both(&mut g, 2 * i, 0, &someone(40 + i as u32, doing, speed, 1.3), None);
    }
    let mut a = someone(52, Doing::Move, 0.0, 0.5);
    a.doing = Doing::Umbrella(1);
    for (column, wait) in [0.07, 0.10, 0.12, 0.3].into_iter().enumerate() {
        a.play(wait, &flat);
        g.put(8 + column, 0, &a.batch(), high, 4.9, 0.45);
    }
    for i in 0..6 {
        let speed = if i < 4 { 0.0 } else { 1.4 };
        both(&mut g, 2 * i, 1, &someone(60 + i as u32, Doing::Umbrella(i as u8), speed, 1.3), None);
    }
    for i in 0..3 {
        both(&mut g, 2 * i, 2, &someone(70 + i as u32, Doing::Guitar, 0.0, 1.3), None);
    }
    let mut a = someone(74, Doing::Guitar, 0.0, 1.0);
    for column in 6..11 {
        g.put(column, 2, &a.batch(), high, 4.0, 0.1);
        a.play(0.4, &flat);
    }
    let mut far = Batch::default();
    someone(61, Doing::Umbrella(1), 1.4, 1.0).figure.draw(false, &mut far);
    g.put(11, 2, &far, high + Vec3::Z * 1.4, 4.9, 0.45);
    for (i, table) in [true, false].into_iter().enumerate() {
        for (k, second) in [2.9, 1.05, 7.6].into_iter().enumerate() {
            let a = eater(80 + (3 * i + k) as u32, Vec3::ZERO, 0.0, table, second);
            both(&mut g, 6 * i + 2 * k, 3, &a, Some(&furniture(table)));
        }
    }
    for row in [4, 5] {
        let mut a = if row == 4 { jogger(91) } else { Actor::new(Kind::Civilian, 91) };
        a.velocity = Vec3::Z * if row == 4 { 2.8 } else { 3.6 };
        a.play(1.5, &flat);
        both(&mut g, 0, row, &a, None);
        for column in 2..12 {
            g.put(column, row, &a.batch(), a.at + Vec3::Y * 0.92, 4.4, 1.45);
            a.play(4.0 * DT, &flat);
        }
    }
    g.picture
}

/// The pastimes at the size they have in the game.
fn pavement() -> Picture {
    let flat = World::default();
    let mut b = Batch::default();
    tiles(&mut b);
    let film = |both: bool| Doing::Film { both };
    // What, where, looking where to, how fast.
    let all = [
        (film(true), 2.0, 2.4, 0.5, 0.0),
        (film(false), -3.6, 3.0, 2.3, 0.0),
        (Doing::Umbrella(3), 0.2, 4.6, 3.0, 1.3),
        (Doing::Umbrella(0), -1.6, 6.5, 0.2, 1.3),
        (Doing::Guitar, 5.2, 6.2, 2.6, 0.0),
        (film(true), 2.6, 8.5, 2.9, 0.0),
        (Doing::Jog, 1.2, 8.0, 3.1, 2.8),
        (Doing::Jog, -8.9, 10.0, 0.1, 2.8),
        (Doing::Move, 0.0, 10.5, 3.3, 3.7),
        (Doing::Umbrella(1), 2.6, 13.0, 3.1, 1.2),
        (Doing::Umbrella(2), -5.5, 15.0, 1.5, 0.0),
        (film(false), 6.0, 15.0, 3.6, 0.0),
        (Doing::Umbrella(3), -3.0, 43.0, 3.1, 1.3),
        (Doing::Umbrella(2), -0.6, 48.0, 0.1, 1.3),
        (Doing::Move, 1.0, 46.0, 0.1, 1.3),
        (Doing::Umbrella(1), 20.0, 60.0, 3.1, 0.0),
    ];
    for (i, (doing, x, z, yaw, speed)) in all.into_iter().enumerate() {
        let mut a = if doing == Doing::Jog { jogger(i as u32) } else { Actor::new(Kind::Civilian, i as u32 + 100) };
        let seconds = 1.0 + 0.13 * i as f32;
        (a.doing, a.yaw, a.velocity) = (doing, yaw, Quat::from_rotation_y(yaw) * Vec3::Z * speed);
        a.at = Vec3::new(x, 0.0, z) - a.velocity * seconds;
        a.play(seconds, &flat);
        a.figure.draw(z < 40.0, &mut b);
    }
    for (at, yaw, table, second) in [
        (Vec3::new(-4.2, 0.0, 6.6), 1.3, true, 7.6),
        (Vec3::new(-2.9, 0.0, 7.0), 4.44, true, 1.0),
        (Vec3::new(5.6, 0.0, 11.0), 2.8, false, 2.9),
    ] {
        eater(120 + at.z as u32, at, yaw, table, second).figure.draw(true, &mut b);
        b.stiff(&furniture(table), &Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), at));
    }
    from_behind_the_player(&b)
}

/// The size they have in the game: 320 x 180, the player seen from the chase camera and people further and further away.
fn street() -> Picture {
    let flat = World::default();
    let mut b = Batch::default();
    tiles(&mut b);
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
    from_behind_the_player(&b)
}

/// A street of large squares.
fn tiles(b: &mut Batch) {
    for z in 0..9 {
        for x in -4..4 {
            let at = [(0, 0), (0, 1), (1, 1), (1, 0)].map(|(i, k)| Vec3::new((x + i) as f32, 0.0, (z + k) as f32 - 0.25) * 8.0);
            quad(b, at, if (x + z) & 1 == 0 { [110, 110, 112, 0] } else { [118, 118, 120, 0] });
        }
    }
}

fn from_behind_the_player(b: &Batch) -> Picture {
    let mut p = Picture::new(320, 180, Vec3::new(0.60, 0.68, 0.76));
    let (from, to) = (Vec3::new(-0.45, 1.95, -3.7), Vec3::new(-0.3, 1.45, 2.0));
    p.draw(b, &Eye { corner: (0, 0), size: (320, 180), from, to, angle: 1.03 });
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

fn fitted(b: &mut Batch, parts: &Parts, turn: Quat, by: Vec3) {
    for t in &parts.0 {
        let first = b.positions.len() as u32;
        let at = t.at.map(|p| turn * p + by);
        let n = (at[1] - at[0]).cross(at[2] - at[0]).normalize_or(Vec3::Y) * 127.0;
        let [r, g, blue] = [16, 8, 0].map(|k| (t.colour >> k) as u8);
        for p in at {
            b.positions.push(p.to_array());
            b.normals.push([n.x as i8, n.y as i8, n.z as i8, 0]);
            b.uvs.push([0.0; 2]);
            b.colours.push([r, g, blue, if t.lit { LIT } else { INSIDE }]);
        }
        b.indices.extend([first, first + 1, first + 2]);
    }
}

/// What the player sees at the wheel of each kind of vehicle, in the size of the game's own picture.
fn cockpit() -> Picture {
    const CELL: (usize, usize) = (640, 360);
    let flat = World::default();
    let mut sheet = Picture::new(CELL.0 * 3, CELL.1 * 5, PAPER);
    let mut cell = 0;
    let mut show = |b: &mut Batch, eye: Vec3| {
        // Sky, ground and a line on the road.
        let far = |x: f32, y: f32, z: f32| eye + Vec3::new(x, y, z);
        quad(
            b,
            [far(400.0, 0.0, 200.0), far(-400.0, 0.0, 200.0), far(-400.0, 200.0, 200.0), far(400.0, 200.0, 200.0)],
            [150, 185, 215, LIT],
        );
        quad(b, [far(60.0, -1.2, 0.3), far(-60.0, -1.2, 0.3), far(-60.0, -1.2, 199.0), far(60.0, -1.2, 199.0)], [112, 112, 116, LIT]);
        for i in 0..12 {
            let z = 2.0 + i as f32 * 5.0;
            quad(
                b,
                [far(-1.4, -1.19, z), far(-1.55, -1.19, z), far(-1.55, -1.19, z + 2.5), far(-1.4, -1.19, z + 2.5)],
                [220, 220, 210, LIT],
            );
        }
        let corner = (cell % 3 * CELL.0, cell / 3 * CELL.1);
        let to = eye + Quat::from_rotation_x(0.05) * Vec3::Z;
        sheet.draw(b, &Eye { corner, size: CELL, from: eye, to, angle: 60f32.to_radians() });
        cell += 1;
    };
    let eye = Vec3::new(0.36, 1.2, 0.0);
    let sat = |seat: Seat, own: Own, rods: Option<[Vec3; 2]>, b: &mut Batch| {
        let mut a = Actor::new(Kind::Player, 0);
        a.figure.rods = rods;
        for _ in 0..40 {
            a.figure.update(&Now {
                at: seat.hips,
                yaw: 0.0,
                velocity: Vec3::ZERO,
                doing: Doing::Move,
                wields: "",
                crouch: false,
                lean: 0.0,
                seat: Some(seat),
                gun: None,
                water: None,
                load: None,
                pulled: None,
                target: None,
                own: Some(own),
                dt: DT,
                solids: &flat,
                cars: &[],
            });
        }
        a.figure.draw(true, b);
    };
    for (style, turned, deep, value) in [
        (Style::Family, 0.0, 0.60, [0.0, 0.8]),
        (Style::Family, 0.7, 0.60, [0.45, 0.5]),
        (Style::Family, -1.2, 0.60, [0.7, 0.1]),
        (Style::Sport, 0.0, 0.60, [0.6, 0.6]),
        (Style::Classic, 0.0, 0.60, [0.3, 0.3]),
        (Style::Work, 0.0, 0.16, [0.4, 0.9]),
        (Style::Work, -0.5, 0.16, [0.4, 0.9]),
        (Style::Army, 0.3, 0.30, [0.4, 0.9]),
    ] {
        let mut b = Batch::default();
        let near = 0.56;
        let dash = Dash { eye: eye.x, top: eye.y - 0.25, near, far: near + deep, wide: 0.72, lift: 0.0, style, speed: OnDial::speed(50.0) };
        fitted(&mut b, &dash.parts(), Quat::IDENTITY, Vec3::ZERO);
        for ((at, r, face), value) in dash.dials().into_iter().zip(value) {
            fitted(&mut b, &needle(r), Quat::from_rotation_z(face.turn(value)), at);
        }
        fitted(&mut b, &mirror(Vec3::new(0.0, eye.y + 0.225, 0.6), 0.17, 0.045), Quat::IDENTITY, Vec3::ZERO);
        let raise = (0.148 - 0.25 / (near + deep) * 0.47).clamp(0.0, 0.045);
        let middle = WHEEL + Vec3::Y * raise;
        fitted(&mut b, &wheel(style.rim()), Quat::from_rotation_x(WHEEL_LEANS) * Quat::from_rotation_z(-turned), eye + middle);
        let own = Own { eye, look: Quat::IDENTITY, room: 2.0, wheel: Some((middle, turned)) };
        sat(Seat::own_car(&own, 1.0), own, None, &mut b);
        show(&mut b, eye);
    }
    // Low dashboards, on which the dials stand up: a tall car and a bus.
    for (style, at, drop, deep, wide, lift, speed) in
        [(Style::Family, 0.38, 0.36, 0.21, 0.74, 0.047, 50.0), (Style::Work, 0.70, 0.33, 0.37, 1.14, 0.077, 25.0)]
    {
        let mut b = Batch::default();
        let (eye, near) = (Vec3::new(at, 1.7, 0.0), 0.56);
        let dash = Dash { eye: at, top: eye.y - drop, near, far: near + deep, wide, lift, style, speed: OnDial::speed(speed) };
        fitted(&mut b, &dash.parts(), Quat::IDENTITY, Vec3::ZERO);
        for (at, r, face) in dash.dials() {
            fitted(&mut b, &needle(r), Quat::from_rotation_z(face.turn(0.4)), at);
        }
        fitted(&mut b, &wheel(style.rim()), Quat::from_rotation_x(WHEEL_LEANS), eye + WHEEL);
        let own = Own { eye, look: Quat::IDENTITY, room: 2.0, wheel: Some((WHEEL, 0.0)) };
        sat(Seat::own_car(&own, 1.0), own, None, &mut b);
        show(&mut b, eye);
    }
    // What is no car: a motorcycle, a boat, a helicopter and a plane. The numbers are those of `cab/helm.rs` and `cab/deck.rs`.
    let eye = Vec3::new(0.0, 1.5, 0.0);
    let hips = eye - oc_figures::figure::eye_over_the_hips(0.1);
    let rides = |hands: [Vec3; 2], rods: [Vec3; 2], b: &mut Batch| {
        let feet = [0.2, -0.2].map(|x| hips + Vec3::new(x, -0.4, 0.3));
        let seat = Seat { perch: Perch::Sit, hips, turn: Quat::IDENTITY, hands: Some(hands), feet, lean: 0.1, bows: 0.0 };
        sat(seat, Own { eye, look: Quat::IDENTITY, room: 2.0, wheel: None }, Some(rods), b);
    };
    let across = [Vec3::NEG_X, Vec3::X];
    let clocks = |b: &mut Batch, (at, r, leans): (Vec3, f32, f32), style: Style, on: Vec3| {
        let faces = [OnDial::speed(50.0), OnDial::Fuel];
        let (parts, middles, turn) = oc_cockpit::pod(at, r, leans, faces, style);
        fitted(b, &parts, Quat::IDENTITY, on);
        for (at, face) in middles.into_iter().zip(faces) {
            fitted(b, &needle(r), turn * Quat::from_rotation_z(face.turn(0.4)), on + at);
        }
    };
    let mut b = Batch::default();
    let at = eye + Vec3::new(0.0, -0.23, 0.42);
    fitted(&mut b, &oc_cockpit::bar(true), Quat::IDENTITY, at);
    clocks(&mut b, oc_cockpit::BAR_DIALS, Style::Work, at);
    rides([0.25, -0.25].map(|x| at + Vec3::X * x), across, &mut b);
    show(&mut b, eye);

    let mut b = Batch::default();
    let at = eye + WHEEL;
    let held = Wheel { middle: at, rim: 0.17, leans: WHEEL_LEANS, hold: 1.15 };
    fitted(&mut b, &wheel(oc_cockpit::Rim::Helm), Quat::from_rotation_x(WHEEL_LEANS) * Quat::from_rotation_z(-0.3), at);
    fitted(&mut b, &oc_cockpit::post(), Quat::IDENTITY, at);
    clocks(&mut b, oc_cockpit::HELM_DIALS, Style::Work, at);
    rides(held.hands(0.3), held.along(0.3), &mut b);
    show(&mut b, eye);

    let mut fly = |low: Vec3, high: Vec3, yoke: bool| {
        let mut b = Batch::default();
        let on = |x: f32, hand: f32| (hips.x + x) * (low.z - 0.004) / (hips.z + hand - eye.z);
        let (left, right) = if yoke { (on(0.095, 0.47), on(-0.095, 0.47)) } else { (on(0.24, 0.46), on(0.045, 0.46)) };
        let (r, middles) = oc_cockpit::row(left.min(high.x - 0.012), right.max(low.x + 0.012), 3, 0.048);
        let y = high.y - oc_cockpit::PANEL_TOP.0 * r - oc_cockpit::PANEL_TOP.1;
        let faces = [(OnDial::speed(70.0), 0.6), (OnDial::Height, 0.3), (OnDial::Climb, 0.6)];
        let row: Vec<_> =
            middles.into_iter().zip(faces).map(|(x, (face, value))| (eye + Vec3::new(x, y, low.z - 0.004), face, value)).collect();
        let dials: Vec<_> = row.iter().map(|d| (d.0, d.1)).collect();
        fitted(&mut b, &oc_cockpit::panel(eye + low, eye + high, &dials, r), Quat::IDENTITY, Vec3::ZERO);
        for (at, face, value) in row {
            fitted(&mut b, &needle(r), Quat::from_rotation_z(face.turn(value)), at);
        }
        if yoke {
            let at = hips + Vec3::new(0.0, 0.45, 0.47);
            let horn = Vec3::new(0.14, 0.05, 0.0);
            fitted(&mut b, &oc_cockpit::yoke(horn), Quat::IDENTITY, at);
            rides([at + horn, at + horn * Vec3::new(-1.0, 1.0, 1.0)], [Vec3::Y; 2], &mut b);
        } else {
            let (lever, right) = ([Vec3::new(0.295, -0.12, 0.06), Vec3::new(0.285, 0.49, 0.46)], Vec3::new(0.0, 0.50, 0.46));
            let ways = [lever[1] - lever[0], right - Vec3::new(0.0, 0.17, 0.36)].map(Vec3::normalize);
            for (at, way) in [lever[1], right].into_iter().zip(ways) {
                fitted(&mut b, &oc_cockpit::stick(0.055), Quat::from_rotation_arc(Vec3::Y, way), hips + at);
            }
            rides([hips + lever[1], hips + right], ways, &mut b);
        }
        show(&mut b, eye);
    };
    // Those of the small helicopter and of the high-wing plane.
    fly(Vec3::new(0.04, -0.437, 0.57), Vec3::new(0.60, -0.277, 0.745), false);
    fly(Vec3::new(-0.62, -0.457, 0.50), Vec3::new(0.10, -0.255, 0.605), true);
    sheet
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
                (Doing::Kneel, ""),
                (Doing::Lie, ""),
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
        "custody" => custody(),
        "walk" => walk(),
        "stairs" => stairs(),
        "falls" => falls(false),
        "rise" => falls(true),
        "props" => props(),
        "rides" => rides(),
        "driveby" => driveby(),
        "water" => swims(),
        "boats" => boats(args.get(2).map_or("assets/boats", String::as_str)),
        "slopes" => slopes(),
        "uniforms" => uniforms(),
        "pastimes" => pastimes(),
        "street" => street(),
        "pavement" => pavement(),
        "wardrobe" => wardrobe(View::Whole),
        "faces" => wardrobe(View::Head),
        "eyes" => gazes(),
        "cockpit" => cockpit(),
        "bench" => {
            bench();
            return Ok(());
        }
        _ => return Err(format!("no picture {what}").into()),
    };
    picture.save(args.get(1).ok_or("where to?")?)?;
    Ok(())
}
