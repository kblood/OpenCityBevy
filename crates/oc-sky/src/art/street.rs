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

/// The front of a cash machine, 0.86 x 1.72 metres.
pub fn cash() -> Canvas {
    let mut c = Canvas::new(43, 86, dim(0x3d5a72, 40));
    let (dark, steel, line) = (dim(0x14181b, 20), dim(0x9aa6ad, 20), solid(0xcdeee2));
    c.rect(2, 2, 39, 12, dim(0x24475e, 170));
    c.centred(5, 1, "CASH", solid(0xf4f1e6));
    // The screen.
    c.rect(6, 18, 31, 20, dim(0x1b2126, 90));
    c.rect(8, 20, 27, 16, dim(0x59b7a6, 230));
    c.rect(10, 23, 14, 2, solid(0xe9f6ee));
    for (y, w) in [(27, 20), (30, 20), (33, 11)] {
        c.rect(10, y, w, 1, line);
    }
    c.rect(4, 40, 35, 2, steel);
    // Keys, the slot for the card with its green light, the receipt and the notes.
    for (i, j) in (0..4).flat_map(|j| (0..3).map(move |i| (i, j))) {
        c.rect(8 + i * 5, 45 + j * 4, 4, 3, dim(0xc9ced0, 60));
    }
    c.rect(25, 45, 12, 3, dark);
    c.rect(25, 49, 12, 1, dim(0x8ae6b4, 230));
    c.rect(26, 53, 10, 6, dim(0xd9d4c7, 60));
    c.rect(7, 64, 29, 4, dark);
    c.rect(7, 68, 29, 1, steel);
    c.rect(0, 80, 43, 6, dim(0x23333f, 20));
    c.frame(0, dim(0x24343f, 20));
    c
}

/// The front of a machine full of tins and packets, 0.92 x 1.84 metres.
pub fn snacks() -> Canvas {
    const PACKS: [u32; 8] = [0xc94f3d, 0xe6b43c, 0x4f8f5a, 0x4a7fb0, 0xe9e1cd, 0x9a5a86, 0xd97f3f, 0x63a9a6];
    let mut c = Canvas::new(46, 92, dim(0x8f2f35, 60));
    let dark = dim(0x14181b, 30);
    c.rect(2, 2, 42, 11, dim(0x5e1d24, 170));
    c.centred(4, 1, "SNACKS", solid(0xffe9a8));
    c.rect(3, 15, 30, 58, dim(0x20262b, 150));
    for row in 0..6 {
        let shelf = 25 + row * 9;
        c.rect(3, shelf, 30, 1, dim(0x9aa6ad, 120));
        for i in 0..5 {
            let (x, tall) = (4 + i * 6, 5 + (i + row * 2) % 3);
            c.rect(x, shelf - tall, 4, tall, dim(PACKS[(i * 3 + row * 5 + (i * row) % 3) % 8], 190));
            c.rect(x, shelf - tall + 2, 4, 1, dim(0xf4f1e6, 190));
        }
    }
    // What it costs, the keys, the slots, and where it falls out.
    c.rect(35, 17, 8, 6, dim(0x1b2126, 90));
    c.rect(36, 18, 6, 3, dim(0xe8a21b, 235));
    for (i, j) in (0..4).flat_map(|j| (0..2).map(move |i| (i, j))) {
        c.rect(36 + i * 4, 26 + j * 4, 3, 3, dim(0xd9d4c7, 90));
    }
    c.rect(37, 45, 4, 1, dark);
    c.rect(36, 50, 6, 4, dark);
    c.rect(6, 77, 24, 8, dark);
    c.rect(6, 77, 24, 1, dim(0x9aa6ad, 40));
    c.frame(0, dim(0x4a171c, 20));
    c
}
