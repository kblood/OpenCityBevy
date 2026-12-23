//! Round instruments, lit from behind, and the needles that go over them.

use crate::{
    Style,
    kit::{Parts, round, shade},
};
use glam::{Quat, Vec3};

/// A needle points this far from the top at the lower and at the upper end of its scale, radians.
pub const DIAL_TURNS: f32 = 2.1;

const INK: u32 = 0xe4dcc0;
const DIM: u32 = 0x8f8a78;
const RED: u32 = 0xe04a34;
const GROUND: u32 = 0x0d0e12;
const NEEDLE: u32 = 0xff8a34;

/// What a dial tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// So many tens of km/h at the upper end.
    Speed(u8),
    Fuel,
    Height,
    /// Up and down from the middle, which is to the left.
    Climb,
}

impl Face {
    /// The scale for something that goes this fast at most, metres a second.
    pub fn speed(top: f32) -> Face {
        let tens = (top * 0.36 * 1.08 / 4.0).ceil().clamp(2.0, 20.0) as u8 * 4;
        Face::Speed(tens)
    }

    /// Where the needle points for a value from 0 to 1, with the clock from the top.
    pub fn turn(self, value: f32) -> f32 {
        let (from, to) = self.ends();
        from + (to - from) * value.clamp(0.0, 1.0)
    }

    fn ends(self) -> (f32, f32) {
        match self {
            Face::Speed(_) => (-DIAL_TURNS, DIAL_TURNS),
            Face::Fuel => (-1.05, 1.05),
            Face::Height => (0.0, std::f32::consts::TAU),
            Face::Climb => (-std::f32::consts::PI, 0.0),
        }
    }

    /// The part of the scale that a speed in metres a second is.
    pub fn part(self, speed: f32) -> f32 {
        match self {
            Face::Speed(tens) => speed.abs() * 0.36 / f32::from(tens),
            _ => 0.0,
        }
    }
}

/// Small letters for the few there are, each row from its left end.
fn letter(which: char) -> [u8; 5] {
    match which {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        _ => [0; 5],
    }
}

/// `high` is the height of a letter.
fn write(p: &mut Parts, text: &str, middle: Vec3, high: f32, colour: u32) {
    let dot = high / 5.0;
    let wide = text.chars().count() as f32 * 4.0 - 1.0;
    for (n, which) in text.chars().enumerate() {
        for (row, bits) in letter(which).into_iter().enumerate() {
            // One plate for each run of dots.
            let mut from = None;
            for column in 0..=3 {
                let on = column < 3 && bits >> (2 - column) & 1 == 1;
                match (on, from) {
                    (true, None) => from = Some(column),
                    (false, Some(first)) => {
                        let x = n as f32 * 4.0 + (first + column) as f32 / 2.0 - wide / 2.0;
                        p.plate(
                            middle + Vec3::new(-x * dot, (2.0 - row as f32) * dot, 0.0),
                            (column - first) as f32 * dot,
                            dot,
                            colour,
                            true,
                        );
                        from = None;
                    }
                    _ => {}
                }
            }
        }
    }
}

/// A dial that looks at the driver: its face at `middle` and all else a little before that.
pub fn dial(p: &mut Parts, middle: Vec3, r: f32, face: Face, style: Style) {
    let bezel = if style == Style::Classic { 0xb9bcc4 } else { shade(style.tone().lip, 1.05) };
    p.disc(middle, r, 18, GROUND, false);
    // Light from above on the ring.
    p.arc(middle - Vec3::Z * 0.003, (r * 0.93, r * 1.07), (-1.6, 1.6), 9, bezel, false);
    p.arc(middle - Vec3::Z * 0.003, (r * 0.93, r * 1.07), (1.6, 4.683), 9, shade(bezel, 0.72), false);
    let on = middle - Vec3::Z * 0.002;
    let (from, to) = face.ends();
    let mut mark = |part: f32, long: f32, wide: f32, colour: u32| {
        let turn = from + (to - from) * part;
        let half = wide / 2.0 / r;
        p.arc(on, (r * (0.90 - long), r * 0.90), (turn - half, turn + half), 1, colour, true);
    };
    match face {
        Face::Speed(tens) => {
            // One long mark for every 20 km/h, or 40 where there are many.
            let step = if tens > 24 { 4 } else { 2 };
            let count = tens / step;
            for i in 0..=count * 2 {
                let long = i % 2 == 0;
                mark(
                    f32::from(i) / f32::from(count * 2),
                    if long { 0.22 } else { 0.12 },
                    if long { 0.0042 } else { 0.0026 },
                    if long { INK } else { DIM },
                );
            }
        }
        Face::Fuel => {
            for (part, long) in [(0.0, 0.26), (0.25, 0.14), (0.5, 0.22), (0.75, 0.14), (1.0, 0.26)] {
                mark(part, long, if long > 0.2 { 0.0042 } else { 0.0028 }, if part < 0.2 { RED } else { INK });
            }
            let (e, f) = (round(-1.45, r * 0.62), round(1.45, r * 0.62));
            write(p, "E", on + e, r * 0.30, RED);
            write(p, "F", on + f, r * 0.30, INK);
            // A pump with its hose.
            let foot = on - Vec3::Y * r * 0.52;
            p.plate(foot, r * 0.26, r * 0.38, DIM, true);
            p.plate(foot + Vec3::new(0.0, r * 0.08, -0.0005), r * 0.15, r * 0.11, GROUND, true);
            p.plate(foot + Vec3::new(-r * 0.20, r * 0.02, 0.0), r * 0.06, r * 0.28, DIM, true);
        }
        Face::Height => {
            for i in 0..10 {
                mark(i as f32 / 10.0, 0.22, if i == 0 { 0.006 } else { 0.0038 }, INK);
            }
        }
        Face::Climb => {
            for i in 0..=8 {
                let long = i % 4 == 0;
                mark(i as f32 / 8.0, if long { 0.24 } else { 0.14 }, if long { 0.0045 } else { 0.0028 }, if long { INK } else { DIM });
            }
        }
    }
}

/// The needle of a dial of this size: it points up and turns about its middle, and a cap is on it.
pub fn needle(r: f32) -> Parts {
    let mut p = Parts::default();
    let at = |x: f32, y: f32| Vec3::new(x * r, y * r, -0.004);
    p.flat(&[at(0.075, -0.20), at(-0.075, -0.20), at(-0.035, 0.80), at(0.035, 0.80)], NEEDLE, true);
    p.disc(Vec3::NEG_Z * 0.0055, r * 0.15, 8, 0x5c5e66, false);
    p
}

/// So far a ring goes out from the middle of its dial, and so far apart two dials of a row are, both for each metre of its half.
const RING: f32 = 1.07;
const APART: f32 = 2.3;

/// A row of dials between two places on a panel, `left` and `right`, as large as they fit there but no larger than `most`: the half of
/// one, and where their middles are, from left to right.
pub fn row(left: f32, right: f32, count: usize, most: f32) -> (f32, Vec<f32>) {
    let gaps = count as f32 - 1.0;
    let r = ((left - right) / (gaps * APART + 2.0 * RING)).min(most);
    (r, (0..count).map(|i| (left + right) / 2.0 + (gaps / 2.0 - i as f32) * APART * r).collect())
}

/// Two dials in a box of their own, speed on the left: for boats, and on the bar of a motorcycle. It leans back to whoever looks down
/// on it. Also gives where the middles of the two are, for the needles, and how they are turned.
pub fn pod(at: Vec3, r: f32, leans: f32, faces: [Face; 2], style: Style) -> (Parts, [Vec3; 2], Quat) {
    let mut p = Parts::default();
    let half = Vec3::new(r * 2.35, r * 1.18, 0.0);
    let tone = style.tone();
    p.wedge(Vec3::new(-half.x, -half.y, 0.0), Vec3::new(half.x, half.y, r * 0.9), r * 0.16, tone.trim);
    let middles = [1.0, -1.0].map(|side| Vec3::new(side * r * 1.13, 0.0, -0.002));
    for (middle, face) in middles.into_iter().zip(faces) {
        dial(&mut p, middle, r, face, style);
    }
    let turn = Quat::from_rotation_x(leans);
    let mut all = Parts::default();
    all.add(&p, turn, at);
    (all, middles.map(|m| at + turn * m), turn)
}
