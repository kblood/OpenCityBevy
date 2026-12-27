//! A small, fixed set of prints. The same stamp can be clipped to the whole car or
//! separately to every piece of its skin, with the same origin and scale.
use crate::tune::COLOURS;
use glam::{Vec2, Vec3};
use oc_city::lettering::{LETTERS, Surface};
use serde::{Deserialize, Deserializer, Serialize};

pub const LENGTH: usize = 12;
pub const PRICE: i64 = 60;
pub const PLACES: [&str; 4] = ["Bonnet", "Roof", "Sides", "Boot lid"];
pub const SIZES: [&str; 3] = ["Small", "Medium", "Large"];
pub type Prints = [Option<Decal>; 4];

/// Top to bottom, bit 6 on the left. Seven dots square, drawn here for the workshop.
#[rustfmt::skip]
pub const DRAWINGS:[(&str,[u8;7]);12]=[
    ("Flash",   [0b0000110,0b0001100,0b0011000,0b0111110,0b0001100,0b0011000,0b0110000]),
    ("Crown",   [0b0001000,0b1001001,0b1111111,0b0101010,0b0111110,0b0000000,0b0111110]),
    ("Anchor",  [0b0001000,0b0010100,0b0001000,0b0111110,0b1001001,0b1101011,0b0011100]),
    ("Night owl",[0b1000001,0b1111111,0b1011101,0b1110111,0b0111110,0b0011100,0b0100010]),
    ("Summit",  [0b0001000,0b0011100,0b0010100,0b0110110,0b0100010,0b1100011,0b1111111]),
    ("Comet",   [0b1000100,0b0101001,0b1111100,0b0101110,0b1000111,0b0000011,0b0000001]),
    ("Twin fins",[0b0000100,0b0001100,0b0011110,0b1011111,0b0111110,0b1001100,0b0000100]),
    ("Cat",     [0b1000001,0b1100011,0b1111111,0b1011101,0b1111111,0b0110110,0b0011100]),
    ("Cut gem", [0b0011100,0b0101010,0b1111111,0b0101010,0b0010100,0b0011100,0b0001000]),
    ("Gale",    [0b0001100,0b0000010,0b1111110,0b0000000,0b1111100,0b0000010,0b0001100]),
    ("Heart",   [0b0110110,0b1111111,0b1101111,0b1111111,0b0111110,0b0011100,0b0001000]),
    ("Reef",    [0b0001000,0b0101001,0b0101010,0b0011110,0b1001000,0b0111100,0b0001000]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Design {
    Number(u8),
    Drawing(u8),
    Text([u8; LENGTH]),
}
impl Design {
    pub fn label(self) -> String {
        match self {
            Self::Number(n) => format!("{n:02}"),
            Self::Drawing(n) => DRAWINGS[n as usize].0.into(),
            Self::Text(bytes) => String::from_utf8_lossy(&bytes).trim().to_owned(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decal {
    pub design: Design,
    pub colour: u8,
    pub size: u8,
    pub shift: u8,
}
impl Default for Decal {
    fn default() -> Self {
        Self { design: Design::Number(0), colour: 0, size: 1, shift: 1 }
    }
}
impl Decal {
    pub fn valid(self) -> bool {
        self.size < 3
            && self.shift < 3
            && (self.colour as usize) < COLOURS.len()
            && match self.design {
                Design::Number(n) => n < 100,
                Design::Drawing(n) => (n as usize) < DRAWINGS.len(),
                Design::Text(bytes) => bytes.iter().any(|&b| b != b' ') && bytes.iter().all(|&b| LETTERS.contains(char::from(b))),
            }
    }

    /// The caller sets one common frame on the undamaged car, then supplies only the
    /// part being drawn. No ink floats in the space left by a missing door.
    pub fn print(self, surface: &Surface, room: Vec2, mut put: impl FnMut([Vec3; 3])) {
        const LIFT: f32 = 0.006;
        if !self.valid() {
            return;
        }
        let size = room * [0.52, 0.76, 1.0][self.size as usize];
        if let Design::Drawing(n) = self.design {
            let dot = size.min_element() / 7.0;
            for (row, bits) in DRAWINGS[n as usize].1.into_iter().enumerate() {
                let mut x = 0usize;
                while x < 7 {
                    let end = (x..7).find(|i| bits & (64u8 >> *i) == 0).unwrap_or(7);
                    if end > x {
                        let lo = Vec2::new(x as f32 - 3.5, 2.5 - row as f32);
                        surface.rect(lo * dot, (lo + Vec2::new((end - x) as f32, 1.0)) * dot, LIFT, &mut put);
                    }
                    x = end + 1;
                }
            }
        } else {
            surface.write(&self.design.label(), size, Vec2::ZERO, LIFT, put);
        }
    }
}

/// A damaged or newer design does not cost the owner the other three, or the rest of the car.
pub fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Prints, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(std::array::from_fn(|i| {
        let decal: Decal = serde_json::from_value(value.get(i)?.clone()).ok()?;
        decal.valid().then_some(decal)
    }))
}
