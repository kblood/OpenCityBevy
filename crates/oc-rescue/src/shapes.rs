//! The stretcher and the nozzle as coloured boxes, in the low-poly look of the game. Our own drawing.

use glam::Vec3;

/// A box in the frame of its thing: middle, size, and colour `0xrrggbb`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub at: Vec3,
    pub size: Vec3,
    pub colour: u32,
}
const fn block(at: [f32; 3], size: [f32; 3], colour: u32) -> Block {
    Block { at: Vec3::from_array(at), size: Vec3::from_array(size), colour }
}

const STEEL: u32 = 0x9AA0A6;
const RUBBER: u32 = 0x26262A;
const SHEET: u32 = 0xE4E6E2;
const BLANKET: u32 = 0x3E6C8F;
const STRAP: u32 = 0xD9822B;

/// Half the length of the stretcher.
pub const HALF: f32 = 1.0;

/// Its foot end is at +z; it stands on the ground at the origin.
pub const STRETCHER: [Block; 12] = [
    block([0.0, 0.72, 0.0], [0.62, 0.08, 1.98], STEEL),
    block([0.0, 0.8, 0.0], [0.56, 0.1, 1.9], SHEET),
    block([0.0, 0.88, -0.78], [0.44, 0.09, 0.3], SHEET),
    block([0.24, 0.42, 0.62], [0.05, 0.62, 0.05], STEEL),
    block([-0.24, 0.42, 0.62], [0.05, 0.62, 0.05], STEEL),
    block([0.24, 0.42, -0.62], [0.05, 0.62, 0.05], STEEL),
    block([-0.24, 0.42, -0.62], [0.05, 0.62, 0.05], STEEL),
    block([0.0, 0.2, 0.0], [0.05, 0.05, 1.3], STEEL),
    block([0.24, 0.08, 0.62], [0.07, 0.16, 0.16], RUBBER),
    block([-0.24, 0.08, 0.62], [0.07, 0.16, 0.16], RUBBER),
    block([0.24, 0.08, -0.62], [0.07, 0.16, 0.16], RUBBER),
    block([-0.24, 0.08, -0.62], [0.07, 0.16, 0.16], RUBBER),
];
/// Somebody under a blanket, strapped in, on top of the stretcher.
pub const PATIENT: [Block; 6] = [
    block([0.0, 0.98, -0.18], [0.46, 0.26, 0.76], BLANKET),
    block([0.0, 0.95, 0.5], [0.4, 0.2, 0.76], BLANKET),
    block([0.0, 1.0, 0.84], [0.32, 0.26, 0.16], BLANKET),
    block([0.0, 1.0, -0.74], [0.3, 0.2, 0.32], SHEET),
    block([0.0, 1.0, -0.2], [0.6, 0.28, 0.07], STRAP),
    block([0.0, 0.96, 0.46], [0.56, 0.23, 0.07], STRAP),
];
/// Held at the hip, the water leaves at +z.
pub const NOZZLE: [Block; 4] = [
    block([0.0, 0.0, -0.1], [0.08, 0.08, 0.5], RUBBER),
    block([0.0, 0.0, 0.24], [0.11, 0.11, 0.26], 0xB08A3C),
    block([0.0, -0.1, 0.02], [0.05, 0.16, 0.07], RUBBER),
    block([0.0, 0.0, 0.4], [0.08, 0.08, 0.08], STEEL),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stretcher_stands_on_its_wheels_and_the_patient_lies_on_it() {
        let low = |b: &Block| b.at.y - b.size.y / 2.0;
        assert!(STRETCHER.iter().map(low).fold(1.0, f32::min).abs() < 0.01);
        let top = STRETCHER.iter().filter(|b| b.colour == SHEET).map(|b| b.at.y + b.size.y / 2.0).fold(0.0, f32::max);
        assert!(PATIENT.iter().all(|b| low(b) < top + 0.05 && b.at.z.abs() + b.size.z / 2.0 < HALF));
    }
}
