//! Coats: colours for the parts of an animal, and patterns that lie in space, so that patches run on from back to belly.

use crate::{
    luck::Luck,
    shape::{Paint, shade},
};
use glam::Vec3;

/// What lies over the ground colour, in [`Coat::mark`]. Sizes in metres.
#[derive(Clone, Copy, Debug, Default)]
#[non_exhaustive]
pub enum Pattern {
    #[default]
    Plain,
    /// Big fields with a wandering edge (cattle, piebald horses, cats): the share they cover, and their size.
    Patches { share: f32, size: f32 },
    /// Small round spots: their distance, and how much of it each takes (0 to 1).
    Spots { every: f32, wide: f32 },
    /// Across body and neck, and round the legs: their distance, and the share that is dark.
    Stripes { every: f32, share: f32 },
    /// Everything high up, down to this share of the body's height (shepherd dogs, badgers).
    Saddle { low: f32 },
    /// A belt round the middle, from here to there along z.
    Belt { from: f32, to: f32 },
    /// Single hairs lighter or darker: grey horses, wild boar.
    Mottled,
    /// Your own: is this place of the standing model marked?
    Own(fn(Vec3) -> bool),
}

/// Everything about an animal's colours. Start from [`Coat::plain`] and change what differs:
/// `Coat { mane: 0x201a16, ..Coat::plain(0x8a5a34, 0x7c4e2c, 0x5e3a22) }`.
#[derive(Clone, Copy, Debug)]
pub struct Coat {
    pub over: u32,
    pub side: u32,
    pub under: u32,
    pub mark: u32,
    pub pattern: Pattern,
    /// Moves the pattern: each animal its own.
    pub seed: u64,
    /// Below knee and hock.
    pub legs: u32,
    /// Hoofs, or the toes of a paw.
    pub hoof: u32,
    pub muzzle: u32,
    pub nose: u32,
    /// The middle of the forehead and the nose's back.
    pub blaze: u32,
    pub ears: u32,
    pub eye: u32,
    pub mane: u32,
    pub tail: u32,
    pub horn: u32,
}
impl Coat {
    /// One colour with its light and its dark side; everything else follows from it.
    pub fn plain(over: u32, side: u32, under: u32) -> Coat {
        Coat {
            over,
            side,
            under,
            mark: shade(side, 0.45),
            pattern: Pattern::Plain,
            seed: 1,
            legs: side,
            hoof: 0x2c2622,
            muzzle: side,
            nose: 0x231d1c,
            blaze: over,
            ears: over,
            eye: 0x14100e,
            mane: shade(over, 0.7),
            tail: over,
            horn: 0xcfc3a4,
        }
    }
    /// The paint for a region of the body.
    pub fn on(&self, region: Region) -> Hide<'_> {
        Hide { coat: self, region }
    }
    /// How small the faces must be for the pattern to show, if there is one.
    pub fn grain(&self) -> Option<f32> {
        match self.pattern {
            Pattern::Plain | Pattern::Saddle { .. } => None,
            Pattern::Patches { size, .. } => Some(size * 0.4),
            Pattern::Spots { every, .. } => Some(every * 0.5),
            Pattern::Stripes { every, share } => Some(every * share.min(1.0 - share)),
            Pattern::Belt { from, to } => Some((to - from).abs() * 0.34),
            Pattern::Mottled => Some(0.12),
            Pattern::Own(_) => Some(0.08),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Region {
    /// The trunk; its lowest and highest y.
    Body(f32, f32),
    Neck,
    Head,
    Muzzle,
    Ear,
    /// Above knee and hock.
    Thigh,
    /// Below them.
    Leg,
    Foot,
    Mane,
    Tail,
}

/// A coat on one region: a [`Paint`].
#[derive(Clone, Copy, Debug)]
pub struct Hide<'a> {
    pub coat: &'a Coat,
    pub region: Region,
}

/// A number from 0 to 1 for a cell in space.
fn cell(x: i32, y: i32, z: i32, seed: u64) -> f32 {
    let mix = |v: i32, by: u64| (v as i64 as u64).wrapping_mul(by);
    Luck(seed ^ mix(x, 0x9E37_79B1) ^ mix(y, 0x85EB_CA77_0001) ^ mix(z, 0xC2B2_AE3D_0101)).unit()
}

/// The nearest of the points strewn in space, one to a cell of size 1: how far it is, and its number from 0 to 1.
fn strewn(at: Vec3, seed: u64) -> (f32, f32) {
    let base = at.floor();
    let mut best = (f32::MAX, 0.0);
    for i in 0..27 {
        let c = base + Vec3::new((i % 3) as f32, (i / 3 % 3) as f32, (i / 9) as f32) - 1.0;
        let (x, y, z) = (c.x as i32, c.y as i32, c.z as i32);
        let off = Vec3::new(cell(x, y, z, seed), cell(x, y, z, seed ^ 11), cell(x, y, z, seed ^ 23)) * 0.8 + 0.1;
        let far = (c + off).distance(at);
        if far < best.0 {
            best = (far, cell(x, y, z, seed ^ 37));
        }
    }
    best
}

impl Hide<'_> {
    fn marked(&self, at: Vec3) -> bool {
        let c = self.coat;
        let small = matches!(self.region, Region::Head | Region::Leg);
        match c.pattern {
            Pattern::Plain => false,
            Pattern::Patches { share, size } => !small && strewn(at / size, c.seed).1 < share,
            Pattern::Spots { every, wide } => self.region != Region::Leg && strewn(at / every, c.seed).0 < wide * 0.6,
            Pattern::Stripes { every, share } => {
                let wave = 0.22 * every * (at.y / every * 1.1 + c.seed as f32).sin();
                let along = match self.region {
                    Region::Leg | Region::Thigh => at.y * 1.25,
                    Region::Neck | Region::Head => at.z * 0.8 + at.y * 0.55 + wave * 0.4,
                    _ => at.z + wave,
                };
                (along / every).rem_euclid(1.0) < share
            }
            Pattern::Saddle { low } => match self.region {
                Region::Body(under, over) => at.y > under + (over - under) * low,
                Region::Neck => at.x.abs() < 0.03,
                _ => false,
            },
            Pattern::Belt { from, to } => matches!(self.region, Region::Body(..) | Region::Thigh) && at.z > from && at.z < to,
            Pattern::Mottled => {
                !small && cell((at.x * 11.0).floor() as i32, (at.y * 11.0).floor() as i32, (at.z * 9.0).floor() as i32, c.seed) < 0.35
            }
            Pattern::Own(marked) => marked(at),
        }
    }
}
impl Paint for Hide<'_> {
    fn at(&self, at: Vec3, normal: Vec3) -> u32 {
        let c = self.coat;
        let plain = |hex: u32| if normal.y < -0.45 { shade(hex, 0.8) } else { hex };
        match self.region {
            Region::Muzzle => plain(c.muzzle),
            Region::Ear => plain(c.ears),
            Region::Foot => plain(c.hoof),
            Region::Mane => plain(c.mane),
            Region::Tail => plain(c.tail),
            Region::Leg if !matches!(c.pattern, Pattern::Stripes { .. } | Pattern::Own(_)) => plain(c.legs),
            _ if self.marked(at) => plain(c.mark),
            Region::Leg => plain(c.legs),
            _ => [c.over, c.side, c.under].at(at, normal),
        }
    }
}
