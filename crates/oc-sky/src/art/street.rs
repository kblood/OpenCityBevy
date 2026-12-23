//! Pictures for bus stops and for the booths on the plaza. In all but the pane alpha says how much a texel glows at night.

use super::{Canvas, solid};
use crate::mesh::rgb;

const INK: u32 = 0x2a3036;
const FRAME: u32 = 0x3a3d40;

/// A colour that glows only so much when the lamps are on.
fn dim(hex: u32, glow: u8) -> [u8; 4] {
    let [r, g, b] = rgb(hex);
    [r, g, b, glow]
}

/// A pane between two posts, 1.4 x 2.4 metres, to be thinned by its alpha: aslant what the sky leaves on it, two rows of dots so that
/// nobody walks into it, and dirt at its foot. The rest is not there.
pub fn pane() -> Canvas {
    let mut c = Canvas::new(28, 48, dim(0xd6e6ea, 0));
    for (x, y) in (0..48).flat_map(|y| (0..28).map(move |x| (x, y))) {
        let streak = matches!(x + y, 20..27 | 30..33 | 58..66);
        let cover = if streak { 96 } else { 0 };
        c.set(x, y, dim(0xd6e6ea, if y >= 44 { cover.max(70) } else { cover }));
    }
    for (x, y) in [15, 24].into_iter().flat_map(|y| (1..28).step_by(4).map(move |x| (x, y))) {
        c.rect(x, y, 2, 2, dim(0xf2f6f4, 235));
    }
    c
}

/// When the buses of a line come: hours, and the minutes after each.
pub fn times(number: &str, colour: u32) -> Canvas {
    const ROWS: [&str; 5] = ["6 10 40", "7 05 35", "8 05 35", "9 10 40", "0 15 45"];
    let mut c = Canvas::new(50, 66, dim(0xece8da, 150));
    c.rect(0, 0, 50, 17, dim(colour, 190));
    c.text(4, 2, 2, number, solid(0xffffff));
    c.text(30, 6, 1, "BUS", solid(0xffffff));
    for (k, row) in ROWS.iter().enumerate() {
        let y = 20 + k * 9;
        if k % 2 == 0 {
            c.rect(1, y - 1, 48, 9, dim(0xd9d4c0, 150));
        }
        c.text(5, y, 1, row, solid(INK));
    }
    c.frame(0, solid(FRAME));
    c
}

/// The colours of the lines 10, 20 and 30, as the shelters' roofs carry them.
pub const LINES: [(u32, &str); 3] = [(0x2f8fe0, "10"), (0xe8a21b, "20"), (0x8a5fd0, "30")];

/// A simple map of all bus lines, the bay on its right.
pub fn map() -> Canvas {
    let mut c = Canvas::new(104, 52, dim(0xe6e2d2, 150));
    for (x, y, w, h) in [(86, 0, 18, 52), (82, 20, 6, 14)] {
        c.rect(x, y, w, h, dim(0x9cc6d6, 150));
    }
    let street = dim(0xcfc9b6, 150);
    for x in [10, 24, 60, 74] {
        c.rect(x, 0, 1, 52, street);
    }
    for y in [8, 16, 36, 45] {
        c.rect(0, y, 84, 1, street);
    }
    for (line, x, y, w, h) in [(0, 40, 3, 3, 46), (1, 4, 26, 74, 3), (2, 56, 26, 3, 21), (2, 52, 38, 28, 3)] {
        c.rect(x, y, w, h, dim(LINES[line].0, 200));
    }
    for (x, y) in [(40, 7), (40, 22), (40, 33), (40, 45), (8, 26), (28, 26), (66, 26), (56, 43), (74, 38)] {
        c.rect(x - 1, y, 5, 3, solid(0x23262c));
        c.rect(x, y, 3, 3, solid(0xffffff));
    }
    c.text(4, 3, 1, "BUS", solid(INK));
    c.text(47, 3, 1, "LINES", solid(INK));
    c.frame(0, solid(FRAME));
    c
}

/// The front of a slim machine full of tins, 0.54 x 1.84 metres.
pub fn drinks() -> Canvas {
    const TINS: [u32; 8] = [0xc94f3d, 0xe6b43c, 0x4f8f5a, 0x4a7fb0, 0xe9e1cd, 0x9a5a86, 0xd97f3f, 0x63a9a6];
    let mut c = Canvas::new(27, 92, dim(0x8f2f35, 60));
    let dark = dim(0x14181b, 30);
    c.rect(1, 2, 25, 11, dim(0x5e1d24, 170));
    c.centred(4, 1, "COLD", solid(0xffe9a8));
    c.rect(3, 15, 16, 58, dim(0x20262b, 150));
    for row in 0..6 {
        let shelf = 25 + row * 9;
        c.rect(3, shelf, 16, 1, dim(0x9aa6ad, 120));
        for i in 0..3 {
            let (x, tall) = (4 + i * 5, 6 + row % 2);
            c.rect(x, shelf - tall, 4, tall, dim(TINS[(i * 3 + row * 5) % 8], 190));
            c.rect(x, shelf - tall + 2, 4, 1, dim(0xf4f1e6, 190));
        }
    }
    // What it costs, the keys, the slots, and where it falls out.
    c.rect(20, 17, 5, 5, dim(0x1b2126, 90));
    c.rect(21, 18, 3, 3, dim(0xe8a21b, 235));
    for j in 0..4 {
        c.rect(21, 26 + j * 4, 3, 3, dim(0xd9d4c7, 90));
    }
    c.rect(22, 45, 1, 3, dark);
    c.rect(21, 51, 3, 4, dark);
    c.rect(4, 77, 15, 8, dark);
    c.rect(4, 77, 15, 1, dim(0x9aa6ad, 40));
    c.frame(0, dim(0x4a171c, 20));
    c
}
