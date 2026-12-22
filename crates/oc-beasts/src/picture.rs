//! Draws animals to a PNG on the CPU, small and in the light of the game's midday, to judge outline and gait without a window.
//!
//! ```no_run
//! use oc_beasts::{Bird, FourLegs, picture::Sheet};
//! let mut sheet = Sheet::new(2.6);
//! sheet.kind(&FourLegs::hoofed(1.5).model());
//! sheet.metres = 0.5;
//! sheet.kind(&Bird::songbird(0.18).model());
//! sheet.save("target/mine.png").unwrap();
//! ```

use crate::{
    batch::{Batch, Eye},
    beast::Beast,
    four,
    luck::{Luck, lift},
    pose::{Pose, Posed, Rig},
    shape::{Model, Part},
};
use glam::{Affine3A, Vec2, Vec3};
use std::{f32::consts::TAU, io, path::Path};

const SUN: Vec3 = Vec3::new(0.499, 0.767, 0.403);
const SUNLIGHT: Vec3 = Vec3::new(0.66, 0.60, 0.48);
const ABOVE: Vec3 = Vec3::new(0.54, 0.58, 0.66);
const BELOW: Vec3 = Vec3::new(0.40, 0.38, 0.38);
const CELL: (usize, usize) = (130, 100);
const COLUMNS: usize = 6;
/// Each pixel becomes a square of this many.
const GROWN: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Its left side.
    Side,
    Front,
    /// From before it, on its left and above, as one meets it.
    Quarter,
    /// From straight above.
    Top,
    /// The far shape from the side.
    Far,
}

/// What is wrong with a model, in words: too many points, a joint on a later one, or a pose that buries it or tears it apart. The
/// example `sheet` prints it; let a test of your crate say that it is empty for each of your animals.
pub fn faults(m: &Model) -> Vec<String> {
    use Pose::*;
    let mut found = Vec::new();
    let (near, far) = m.points();
    if near > 2400 || far > 1200 || far >= near {
        found.push(format!("{near} points near (at most 2400), {far} far (at most 1200, and fewer than near)"));
    }
    for (i, j) in m.joints.iter().enumerate().skip(1).filter(|(i, j)| j.parent >= *i) {
        found.push(format!("joint {i} hangs on the later joint {}", j.parent));
    }
    if m.near.iter().chain(&m.far).any(|p| p.joint >= m.joints.len()) {
        found.push("something hangs on a joint that is not there".into());
        return found;
    }
    // What swims has its middle at 0, and nothing under it to sink into.
    let floor = if m.build.middle == 0.0 { f32::MIN } else { -0.12 * m.build.high.max(0.15) };
    let mut posed = Posed::default();
    let mut place = |b: &Beast, time: f32| {
        posed.set(m, b, time, |_| {});
        let (mut low, mut wide) = (f32::MAX, 0f32);
        for part in &m.near {
            for at in posed.joint(part.joint).iter().flat_map(|j| part.verts.iter().map(|v| j.transform_point3a(v.at))) {
                (low, wide) = (low.min(at.y), wide.max(if at.is_finite() { at.length() } else { f32::INFINITY }));
            }
        }
        (low, wide)
    };
    let mut b = Beast::new(Vec3::ZERO, 0.0, &mut Luck(3));
    (b.size, b.beat) = (1.0, 0.0);
    let most = place(&b, 0.0).1 * 1.5 + 0.1;
    let v = four::speeds(m.build.leg);
    for (pose, speed) in [Stand, Graze, Low, Browse, Call, Sit, Lie, Sleep, Rear, Buck, Limp, Display, Coil]
        .map(|p| (p, 0.0))
        .into_iter()
        .chain([(Graze, v[0]), (Stand, v[0]), (Stand, v[1]), (Stand, v[2]), (Stand, v[3])])
    {
        b.put(pose);
        b.pace = speed;
        let (low, wide) = (0..12)
            .map(|i| {
                b.phase = i as f32 * TAU / 12.0;
                place(&b, i as f32 * 0.29)
            })
            .fold((f32::MAX, 0f32), |a, c| (a.0.min(c.0), a.1.max(c.1)));
        // Who lies on its back presses its spines into the grass.
        if low < if pose == Limp { floor.min(-0.045) } else { floor } {
            found.push(format!("{pose:?} at {speed:.1} m/s: {:.2} m under the ground", -low));
        }
        if wide > most {
            found.push(format!("{pose:?} at {speed:.1} m/s: a part is {wide:.2} m away from the feet"));
        }
    }
    found
}

/// A sheet of pictures, six in a row.
#[derive(Clone, Debug)]
pub struct Sheet {
    /// The width of what one picture shows.
    pub metres: f32,
    rows: Vec<Vec<[u8; 3]>>,
    used: usize,
}

impl Sheet {
    pub fn new(metres: f32) -> Sheet {
        Sheet { metres, rows: Vec::new(), used: 0 }
    }

    /// Two rows of one kind: it stands (side, front, half front), eats, lies, is stunned; then on its way from slow to fast, one more
    /// pose, and the far shape.
    pub fn kind(&mut self, m: &Model) {
        let mut b = Beast::new(Vec3::ZERO, 0.0, &mut Luck(3));
        (b.size, b.beat, b.phase) = (1.0, 0.0, 0.0);
        self.used = self.used.next_multiple_of(COLUMNS);
        let still = |pose: Pose| {
            let mut b = b;
            b.put(pose);
            b
        };
        let goes = |pose: Pose, speed: f32, round: f32| {
            let mut b = still(pose);
            (b.pace, b.velocity, b.phase) = (speed, Vec3::Z * speed, round * TAU);
            b
        };
        for v in [View::Side, View::Front, View::Quarter] {
            let mut b = still(Pose::Stand);
            if matches!(m.rig, Rig::Fish(_)) {
                b.ground = None;
            }
            self.add(m, &b, 0.3, v);
        }
        match &m.rig {
            Rig::Bird(_) => {
                self.add(m, &still(Pose::Graze), 0.14, View::Side);
                self.add(m, &goes(Pose::Stand, 0.9 * m.build.leg.sqrt(), 0.1), 0.3, View::Side);
                self.add(m, &still(Pose::Limp), 0.3, View::Quarter);
                self.add(m, &still(Pose::Fly).phased(0.25), 0.3, View::Quarter);
                self.add(m, &still(Pose::Fly).phased(0.75), 0.3, View::Quarter);
                self.add(m, &still(Pose::Soar), 0.3, View::Top);
                self.add(m, &still(Pose::Dive), 0.3, View::Side);
                self.add(m, &still(if m.joints.len() > crate::bird::joint::FAN { Pose::Display } else { Pose::Float }), 0.3, View::Quarter);
                self.add(m, &still(Pose::Stand), 0.3, View::Far);
            }
            Rig::Four(_) => {
                self.add(m, &still(Pose::Graze), 0.3, View::Side);
                self.add(m, &still(Pose::Lie), 0.3, View::Quarter);
                self.add(m, &still(Pose::Limp), 0.3, View::Quarter);
                let v = four::speeds(m.build.leg);
                self.add(m, &goes(Pose::Stand, v[0], 0.1), 0.3, View::Side);
                self.add(m, &goes(Pose::Stand, v[1], 0.15), 0.3, View::Side);
                self.add(m, &goes(Pose::Stand, v[3], 0.12), 0.3, View::Side);
                self.add(m, &goes(Pose::Stand, v[3], 0.6), 0.3, View::Side);
                self.add(m, &still(if m.build.feet == crate::Feet::Paw { Pose::Sit } else { Pose::Rear }), 0.3, View::Side);
                self.add(m, &still(Pose::Stand), 0.3, View::Far);
            }
            Rig::Fish(_) => {
                let wet = |pose: Pose, round: f32| {
                    let mut b = goes(pose, m.build.length, round);
                    b.ground = None;
                    b
                };
                for (round, v) in
                    [(0.0, View::Top), (0.35, View::Top), (0.7, View::Top), (0.2, View::Side), (0.7, View::Quarter), (0.45, View::Front)]
                {
                    self.add(m, &wet(Pose::Stand, round), 0.3, v);
                }
                self.add(m, &wet(Pose::Call, 0.0), 0.3, View::Side);
                self.add(m, &wet(Pose::Limp, 0.0), 0.3, View::Quarter);
                self.add(m, &wet(Pose::Stand, 0.0), 0.3, View::Far);
            }
            _ => {
                self.add(m, &still(Pose::Coil), 0.3, View::Quarter);
                self.add(m, &goes(Pose::Stand, m.build.length, 0.2), 0.3, View::Top);
                self.add(m, &goes(Pose::Stand, m.build.length, 0.7), 0.3, View::Top);
                self.add(m, &goes(Pose::Stand, m.build.length, 0.45), 0.3, View::Quarter);
                self.add(m, &still(Pose::Display), 0.3, View::Side);
                self.add(m, &still(Pose::Display), 0.3, View::Front);
                self.add(m, &still(Pose::Limp), 0.3, View::Quarter);
                self.add(m, &goes(Pose::Swim, m.build.length, 0.2), 0.3, View::Quarter);
                self.add(m, &goes(Pose::Stand, m.build.length, 0.2), 0.3, View::Far);
            }
        }
    }

    /// One picture of one animal.
    pub fn add(&mut self, m: &Model, b: &Beast, time: f32, view: View) {
        let mut one = *b;
        one.model = 0;
        self.scene(std::slice::from_ref(m), &[one], time, view);
    }

    /// One picture of several animals round the first one; `beast.model` is its place in `models`.
    pub fn scene(&mut self, models: &[Model], beasts: &[Beast], time: f32, view: View) {
        let Some(b) = beasts.first() else { return };
        let m = &models[usize::from(b.model)];
        let (wide, high) = CELL;
        let row = self.used / COLUMNS;
        while self.rows.len() <= row {
            self.rows.push(vec![[0x9d, 0xa8, 0xb0]; wide * COLUMNS * high]);
        }
        let column = self.used % COLUMNS;
        self.used += 1;

        let mut batch = Batch::new(usize::MAX);
        let in_air = matches!(b.pose, Pose::Fly | Pose::Glide | Pose::Soar | Pose::Dive) || b.ground.is_none();
        let far = if view == View::Far {
            m.build.near * 1.4
        } else if beasts.len() > 1 {
            self.metres * 0.7
        } else {
            1.0
        };
        let eye = Eye { at: b.at + Vec3::Z * far, forward: Vec3::NEG_Z, time };
        if !in_air {
            let mut floor = Part::default();
            let r = self.metres * 0.62;
            for (x, z) in (0..64).map(|i| ((i % 8) as f32, (i / 8) as f32)) {
                let at = |x: f32, z: f32| Vec3::new((x - 4.0) * r / 4.0, -0.002 * self.metres, (z - 4.0) * r / 4.0);
                let colour = if (x + z) as i32 % 2 == 0 { 0x7f8c68 } else { 0x78855f };
                floor.face([at(x, z), at(x, z + 1.0), at(x + 1.0, z + 1.0), at(x + 1.0, z)], colour);
            }
            batch.part(&floor, &Affine3A::from_translation(lift(Vec2::new(b.at.x, b.at.z), b.ground.unwrap_or(0.0))));
        }
        for b in beasts {
            batch.draw(&models[usize::from(b.model)], b, &eye);
        }

        let from = match view {
            View::Side | View::Far => Vec3::new(1.0, 0.12, 0.0),
            View::Front => Vec3::new(0.0, 0.12, 1.0),
            View::Quarter => Vec3::new(0.75, 0.55, 0.85),
            View::Top => Vec3::new(0.0, 1.0, -0.02),
        }
        .normalize();
        let right = (-from).cross(Vec3::Y).normalize();
        let up = from.cross(right);
        let scale = wide as f32 / self.metres;
        let middle = b.at + Vec3::Y * if in_air { m.build.middle } else { self.metres * high as f32 / wide as f32 * 0.4 };
        let seen: Vec<Vec3> = batch
            .positions
            .iter()
            .map(|p| {
                let d = Vec3::from(*p) - middle;
                Vec3::new(wide as f32 * 0.5 + d.dot(right) * scale, high as f32 * 0.5 - d.dot(up) * scale, -d.dot(from))
            })
            .collect();
        let mut deep = vec![f32::MAX; wide * high];
        for shadows in [false, true] {
            for face in batch.indices.chunks_exact(3) {
                let [i, j, k] = [face[0], face[1], face[2]].map(|i| i as usize);
                if (batch.colours[i][3] == 7) != shadows {
                    continue;
                }
                let (a, b, c) = (seen[i], seen[j], seen[k]);
                let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
                if area >= 0.0 {
                    continue;
                }
                let n = Vec3::from_slice(&batch.normals[i].map(|v| f32::from(v) / 127.0));
                let [r, g, bl, _] = batch.colours[i].map(|v| f32::from(v) / 255.0);
                let lit = Vec3::new(r, g, bl) * (BELOW.lerp(ABOVE, n.y * 0.5 + 0.5) + SUNLIGHT * n.dot(SUN).max(0.0));
                let span = |a: f32, b: f32, c: f32, end: usize| {
                    (a.min(b).min(c).max(0.0) as usize)..((a.max(b).max(c).max(-1.0) + 1.0) as usize).min(end)
                };
                for y in span(a.y, b.y, c.y, high) {
                    for x in span(a.x, b.x, c.x, wide) {
                        let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                        let edge = |a: Vec3, b: Vec3| ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)) / area;
                        let w = [edge(b, c), edge(c, a), edge(a, b)];
                        if w.iter().any(|w| *w < 0.0) {
                            continue;
                        }
                        let z = w[0] * a.z + w[1] * b.z + w[2] * c.z;
                        if z > deep[y * wide + x] {
                            continue;
                        }
                        let colour = if shadows {
                            let at = |i: usize| Vec2::from(batch.uvs[i]) * 2.0 - 1.0;
                            let r = (at(i) * w[0] + at(j) * w[1] + at(k) * w[2]).length();
                            if r > 0.85 || r > 0.55 && (x + y) % 2 == 0 {
                                continue;
                            }
                            Vec3::new(0.22, 0.25, 0.2)
                        } else {
                            deep[y * wide + x] = z;
                            lit
                        };
                        self.rows[row][y * wide * COLUMNS + column * wide + x] =
                            (colour.clamp(Vec3::ZERO, Vec3::ONE) * 31.0).round().to_array().map(|v| (v * 255.0 / 31.0) as u8);
                    }
                }
            }
        }
    }

    /// Writes the sheet. Makes the folder if it is not there.
    pub fn save(&self, path: impl AsRef<Path>) -> io::Result<()> {
        let (wide, high) = (CELL.0 * COLUMNS, CELL.1 * self.rows.len());
        let mut raw = Vec::with_capacity((wide * GROWN * 3 + 1) * high * GROWN);
        for line in self.rows.iter().flat_map(|r| r.chunks(wide)) {
            for _ in 0..GROWN {
                raw.push(0);
                raw.extend(line.iter().flat_map(|p| [*p; GROWN]).flatten());
            }
        }
        if let Some(folder) = path.as_ref().parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, png(&raw, wide * GROWN, high * GROWN))
    }
}

impl Beast {
    fn phased(mut self, round: f32) -> Beast {
        self.phase = round * TAU;
        self
    }
}

/// Bits of a deflate stream.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    held: u32,
    count: u32,
}
impl Bits {
    /// The lowest bit first.
    fn low(&mut self, value: u32, count: u32) {
        for i in 0..count {
            self.held |= ((value >> i) & 1) << self.count;
            self.count += 1;
            if self.count == 8 {
                self.out.push(self.held as u8);
                (self.held, self.count) = (0, 0);
            }
        }
    }
    /// A Huffman code: the highest bit first.
    fn code(&mut self, value: u32, count: u32) {
        for i in (0..count).rev() {
            self.low(value >> i & 1, 1);
        }
    }
    fn symbol(&mut self, s: u32) {
        match s {
            0..=143 => self.code(0x30 + s, 8),
            144..=255 => self.code(0x190 + s - 144, 9),
            256..=279 => self.code(s - 256, 7),
            _ => self.code(0xC0 + s - 280, 8),
        }
    }
    fn again(&mut self, long: u32, back: u32) {
        let v = long - 3;
        match v {
            0..8 => self.symbol(257 + v),
            255 => self.symbol(285),
            _ => {
                let e = v.ilog2() - 2;
                self.symbol(257 + 4 * (e + 1) + (v >> e & 3));
                self.low(v & ((1 << e) - 1), e);
            }
        }
        let d = back - 1;
        if d < 4 {
            self.code(d, 5);
        } else {
            let e = d.ilog2() - 1;
            self.code(2 * (e + 1) + (d >> e & 1), 5);
            self.low(d & ((1 << e) - 1), e);
        }
    }
}

/// A PNG of rows that each begin with a 0. It only looks for what stands a pixel to the left or a row above, which is plenty here.
fn png(raw: &[u8], wide: usize, high: usize) -> Vec<u8> {
    let mut bits = Bits { out: vec![0x78, 1], ..Bits::default() };
    bits.low(1, 1);
    bits.low(1, 2);
    let mut i = 0;
    while i < raw.len() {
        let same = |back: usize| if back > i { 0 } else { (i..raw.len().min(i + 258)).take_while(|&k| raw[k] == raw[k - back]).count() };
        let (long, back) = [3, wide * 3 + 1].map(|b| (same(b), b)).into_iter().max_by_key(|m| m.0).unwrap_or((0, 0));
        if long >= 3 && back <= 32768 {
            bits.again(long as u32, back as u32);
            i += long;
        } else {
            bits.symbol(raw[i].into());
            i += 1;
        }
    }
    bits.symbol(256);
    if bits.count > 0 {
        bits.low(0, 8 - bits.count);
    }
    let sum = raw.iter().fold((1u32, 0u32), |(a, b), v| {
        let a = (a + u32::from(*v)) % 65521;
        (a, (b + a) % 65521)
    });
    let mut packed = bits.out;
    packed.extend((sum.1 << 16 | sum.0).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = Vec::new();
    head.extend((wide as u32).to_be_bytes());
    head.extend((high as u32).to_be_bytes());
    head.extend([8, 2, 0, 0, 0]);
    for (name, data) in [(b"IHDR", &head), (b"IDAT", &packed), (b"IEND", &Vec::new())] {
        out.extend((data.len() as u32).to_be_bytes());
        let from = out.len();
        out.extend(name);
        out.extend(data);
        let crc = out[from..]
            .iter()
            .fold(!0u32, |c, v| (0..8).fold(c ^ u32::from(*v), |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
        out.extend((!crc).to_be_bytes());
    }
    out
}
