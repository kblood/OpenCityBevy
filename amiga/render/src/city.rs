//! The district file, `OCA2`. All numbers are big-endian; places are in sixteenths of a metre.
//!
//! ```text
//! "OCA2", u16 materials, textures, solids, objects, leaves, nodes, grounds, groups, movers, signs
//! 2 looks (day, night): palette 256*3, sky 32, light of [-x +x -z +z top] 5, base material 1,
//!                       material rgb 3 each, shades materials*32*64
//! textures: u32 u-scale, u32 v-scale (tile fractions of 65536 a metre, 16.16), 128*128 and its five halvings
//! solids 18, objects 12, leaves 2, nodes 14, grounds 10, groups 14, movers 8, signs 6 bytes each
//! A solid ends with wall, roof, texture, shop, faces, 0; with a sign on it: wall, high byte, SIGN, lettered sides, faces, low byte.
//! A ground ends with its material and how far it lies below the streets, in eighths of a metre.
//! ```

use crate::{
    fixed::Fx,
    models::{FLAME, GLASS, GREEN_LAMP, LETTERS, RED_LAMP, SPARK, WHITE_LAMP},
};
use alloc::vec::Vec;

pub const TEXTURE_BYTES: usize = 16384 + 4096 + 1024 + 256 + 64 + 16;
/// Where each halving starts.
pub const MIP_AT: [usize; 6] = [0, 16384, 20480, 21504, 21760, 21824];
pub const NONE: u8 = 255;
/// The `texture` of a board with one sign on it from edge to edge, on the sides that `shop` names.
pub const SIGN: u8 = 254;
pub const NO_OBJECT: u16 = 0xFFFF;

pub const WEST: u8 = 1;
pub const EAST: u8 = 2;
pub const NORTH: u8 = 4;
pub const SOUTH: u8 = 8;
pub const TOP: u8 = 16;
/// The underside, seen by those who stand below. It has the colour of the walls.
pub const BOTTOM: u8 = 32;

/// An upright box. Boxes never overlap in plan, except those of one object, which stand on each other.
#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub x0: Fx,
    pub z0: Fx,
    pub x1: Fx,
    pub z1: Fx,
    pub y0: Fx,
    pub y1: Fx,
    pub wall: u8,
    pub roof: u8,
    /// Texture of the walls, and of the ground floor (4.2 m), or `NONE`.
    pub texture: u8,
    pub shop: u8,
    /// The sides that can be seen at all.
    pub faces: u8,
    /// Which of `City::signs`, if `texture` is `SIGN`.
    pub sign: u16,
}

/// A lettered face: a part of a texture, in texels. `v` counts from the foot up.
#[derive(Clone, Copy, Debug)]
pub struct Sign {
    pub texture: u8,
    pub u: u8,
    pub v: u8,
    pub width: u8,
    pub height: u8,
}

/// Height of a ground floor with its own texture.
pub const SHOP: Fx = 4 * 65536 + 13107;

#[derive(Clone, Copy, Debug)]
pub struct Object {
    pub x0: Fx,
    pub z0: Fx,
    pub x1: Fx,
    pub z1: Fx,
    pub first: u16,
    pub count: u8,
    /// Not drawn beyond this many metres.
    pub far: Fx,
}

/// `lo` is the side with smaller coordinates. A negative child is the leaf `!child`.
#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub split: Fx,
    pub along_z: bool,
    pub lo: i16,
    pub hi: i16,
    pub x0: Fx,
    pub z0: Fx,
    pub x1: Fx,
    pub z1: Fx,
    pub y1: Fx,
}

/// A coloured rectangle on the ground. The list runs from the top layer down.
#[derive(Clone, Copy, Debug)]
pub struct Ground {
    pub x0: Fx,
    pub z0: Fx,
    pub x1: Fx,
    pub z1: Fx,
    /// Its height: 0, or less for water.
    pub y: Fx,
    pub material: u8,
}
#[derive(Clone, Copy, Debug)]
pub struct Group {
    pub x0: Fx,
    pub z0: Fx,
    pub x1: Fx,
    pub z1: Fx,
    pub first: u16,
    pub count: u16,
    pub far: Fx,
}

/// A car, a person or anything else that moves: 24 bytes. `City::movers` may be filled anew for every picture.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Mover {
    pub x: Fx,
    pub z: Fx,
    /// The foot's height; streets are at 0.
    pub y: Fx,
    pub yaw: u16,
    /// Which of `models::MODELS`, or `models::BOX` or `models::PUFF`.
    pub kind: u8,
    /// Its paint or shirt.
    pub material: u8,
    /// For a box half its width, its height and half its depth, for a puff its radius three times; in 1/256 metre.
    pub size: [u16; 3],
}

pub struct Look {
    pub palette: Vec<u8>,
    /// Palette indices from the horizon up.
    pub sky: [u8; 32],
    /// Which of the four lights falls on west, east, north, south and top.
    pub light: [u8; 5],
    pub base: u8,
    pub rgb: Vec<[u8; 3]>,
    /// `[material][light 0..4][haze 0..8][texel 0..64]`, one palette index each. One run of pixels stays within 64 bytes.
    pub shades: Vec<u8>,
}
impl Look {
    /// The same seen through water of a colour: everything two thirds of the way there, as near as the palette has it.
    pub fn under(&self, colour: [u8; 3]) -> Look {
        let of = |i: usize| [0, 1, 2].map(|k| self.palette[i * 3 + k] as i32);
        let map: [u8; 256] = core::array::from_fn(|i| {
            let c = of(i);
            let want = [0, 1, 2].map(|k| (c[k] + colour[k] as i32 * 2) / 3);
            let away = |&j: &usize| {
                let c = of(j);
                (0..3).map(|k| (c[k] - want[k]).pow(2) * [3, 4, 2][k]).sum::<i32>()
            };
            (0..256).min_by_key(away).unwrap_or(i) as u8
        });
        Look {
            palette: self.palette.clone(),
            sky: self.sky.map(|i| map[i as usize]),
            light: self.light,
            base: self.base,
            rgb: self.rgb.clone(),
            shades: self.shades.iter().map(|&i| map[i as usize]).collect(),
        }
    }
}

pub struct Texture {
    pub u_scale: i32,
    pub v_scale: i32,
    /// A texel is `glass * 8 + tone`, both 0..8.
    pub texels: Vec<u8>,
}

pub struct City {
    pub looks: Vec<Look>,
    pub textures: Vec<Texture>,
    pub solids: Vec<Solid>,
    pub objects: Vec<Object>,
    pub leaves: Vec<u16>,
    pub nodes: Vec<Node>,
    pub grounds: Vec<Ground>,
    pub groups: Vec<Group>,
    pub movers: Vec<Mover>,
    pub signs: Vec<Sign>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    NotACity,
    TooShort,
    BadIndex,
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Fault> {
        if self.0.len() < n {
            return Err(Fault::TooShort);
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, Fault> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, Fault> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, Fault> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    /// Sixteenths of a metre to 16.16.
    fn place(&mut self) -> Result<Fx, Fault> {
        Ok((self.u16()? as i16 as i32) << 12)
    }
    fn many<T>(&mut self, n: usize, mut one: impl FnMut(&mut Self) -> Result<T, Fault>) -> Result<Vec<T>, Fault> {
        // With its size from the start nothing is left over at the end.
        let mut all = Vec::with_capacity(n);
        for _ in 0..n {
            all.push(one(self)?);
        }
        Ok(all)
    }
}

impl City {
    pub fn read(data: &[u8]) -> Result<City, Fault> {
        let mut r = Reader(data);
        if r.take(4)? != b"OCA2" {
            return Err(Fault::NotACity);
        }
        let [materials, textures, solids, objects, leaves, nodes, grounds, groups, movers, signs] = {
            let mut n = [0usize; 10];
            for n in &mut n {
                *n = r.u16()? as usize;
            }
            n
        };
        let looks = r.many(2, |r| {
            Ok(Look {
                palette: r.take(768)?.to_vec(),
                sky: r.take(32)?.try_into().map_err(|_| Fault::TooShort)?,
                light: r.take(5)?.try_into().map_err(|_| Fault::TooShort)?,
                base: r.u8()?,
                rgb: r.many(materials, |r| Ok([r.u8()?, r.u8()?, r.u8()?]))?,
                shades: r.take(materials * 2048)?.to_vec(),
            })
        })?;
        let textures = r.many(textures, |r| {
            Ok(Texture { u_scale: r.u32()? as i32, v_scale: r.u32()? as i32, texels: r.take(TEXTURE_BYTES)?.to_vec() })
        })?;
        let solids = r.many(solids, |r| {
            let [x0, z0, x1, z1, y0, y1] = [r.place()?, r.place()?, r.place()?, r.place()?, r.place()?, r.place()?];
            let [wall, roof, texture, shop, faces, low] = [r.u8()?, r.u8()?, r.u8()?, r.u8()?, r.u8()?, r.u8()?];
            let (roof, sign) = if texture == SIGN { (wall, u16::from_be_bytes([roof, low])) } else { (roof, 0) };
            Ok(Solid { x0, z0, x1, z1, y0, y1, wall, roof, texture, shop, faces, sign })
        })?;
        let objects = r.many(objects, |r| {
            let [x0, z0, x1, z1] = [r.place()?, r.place()?, r.place()?, r.place()?];
            Ok(Object { x0, z0, x1, z1, first: r.u16()?, count: r.u8()?, far: (r.u8()? as i32 * 4) << 16 })
        })?;
        let leaves = r.many(leaves, Reader::u16)?;
        let nodes = r.many(nodes, |r| {
            let (split, along_z) = (r.place()?, r.u16()? != 0);
            let (lo, hi) = (r.u16()? as i16, r.u16()? as i16);
            // The bounds are whole metres in bytes of four, rounded outwards: a node stays within half a cache line.
            let mut b = [0i32; 4];
            for b in &mut b {
                *b = (r.u8()? as i8 as i32 * 8) << 16;
            }
            Ok(Node { split, along_z, lo, hi, x0: b[0], z0: b[1], x1: b[2], z1: b[3], y1: r.place()? })
        });
        let nodes = nodes?;
        let grounds = r.many(grounds, |r| {
            let [x0, z0, x1, z1] = [r.place()?, r.place()?, r.place()?, r.place()?];
            let material = r.u8()?;
            Ok(Ground { x0, z0, x1, z1, y: -(r.u8()? as i32) << 13, material })
        })?;
        let groups = r.many(groups, |r| {
            let [x0, z0, x1, z1] = [r.place()?, r.place()?, r.place()?, r.place()?];
            Ok(Group { x0, z0, x1, z1, first: r.u16()?, count: r.u16()?, far: r.u16()? as i32 * 65536 })
        })?;
        let movers = r.many(movers, |r| {
            Ok(Mover { x: r.place()?, z: r.place()?, y: 0, yaw: r.u16()?, kind: r.u8()?, material: r.u8()?, size: [0; 3] })
        })?;
        let signs = r.many(signs, |r| {
            let s = Sign { texture: r.u8()?, u: r.u8()?, v: r.u8()?, width: r.u8()?, height: r.u8()? };
            r.u8()?;
            Ok(s)
        })?;
        let city = City { looks, textures, solids, objects, leaves, nodes, grounds, groups, movers, signs };
        city.check(materials)?;
        Ok(city)
    }

    /// Every index is looked at once here, so drawing never meets a bad one.
    fn check(&self, materials: usize) -> Result<(), Fault> {
        let m = |i: u8| (i as usize) < materials;
        let t = |i: u8| i == NONE || (i as usize) < self.textures.len();
        let child =
            |at: usize, c: i16| if c < 0 { (!c as usize) < self.leaves.len() } else { c as usize > at && (c as usize) < self.nodes.len() };
        let good = self.solids.iter().all(|s| {
            m(s.wall) && m(s.roof) && if s.texture == SIGN { (s.sign as usize) < self.signs.len() } else { t(s.texture) && t(s.shop) }
        }) && (self.signs.is_empty() || m(LETTERS))
            && self.signs.iter().all(|s| (s.texture as usize) < self.textures.len())
            && self.objects.iter().all(|o| o.first as usize + o.count as usize <= self.solids.len())
            && self.leaves.iter().all(|&l| l == NO_OBJECT || (l as usize) < self.objects.len())
            && self.nodes.iter().enumerate().all(|(i, n)| child(i, n.lo) && child(i, n.hi))
            && !self.nodes.is_empty()
            && self.grounds.iter().all(|g| m(g.material))
            && self.groups.iter().all(|g| g.first as usize + g.count as usize <= self.grounds.len())
            && self.movers.iter().all(|v| m(v.material) && v.kind < crate::models::KINDS)
            && self.looks.iter().all(|l| m(l.base) && l.light.iter().all(|&l| l < 4));
        if good { Ok(()) } else { Err(Fault::BadIndex) }
    }

    /// The material that looks most like a colour, for paints and shirts. Look it up once and keep it.
    pub fn nearest(&self, rgb: [u8; 3]) -> u8 {
        let away = |c: &[u8; 3]| (0..3).map(|i| (c[i] as i32 - rgb[i] as i32).pow(2) as u32 * [3, 4, 2][i]).sum::<u32>();
        let plain = |i: &usize| ![GLASS, WHITE_LAMP, RED_LAMP, FLAME, SPARK, LETTERS, GREEN_LAMP].contains(&(*i as u8));
        let all = &self.looks[0].rgb;
        (0..all.len()).filter(plain).min_by_key(|&i| away(&all[i])).unwrap_or(0) as u8
    }

    /// The leaf a place lies in.
    pub fn leaf(&self, x: Fx, z: Fx) -> usize {
        let mut at = 0i16;
        while at >= 0 {
            let n = &self.nodes[at as usize];
            at = if (if n.along_z { z } else { x }) < n.split { n.lo } else { n.hi };
        }
        !at as usize
    }
}
