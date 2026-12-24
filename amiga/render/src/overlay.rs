//! What lies flat on the picture: texts, bars and the map. It is kept as one byte a dot, and whoever paints into it paints
//! only what changed. A software picture gets it copied on top, run by run, so that empty dots cost nothing. A 3D card gets
//! it as tiles of 64 x 64, and only those that changed.

use crate::{city::Look, soft::Format};
use alloc::{boxed::Box, collections::BTreeMap, vec, vec::Vec};

/// Red, green, blue, cover.
pub type Ink = [u8; 4];

/// Left, top, width, height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Area {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Area {
        Area { x, y, w, h }
    }
    /// The part inside `o`; its width or height may be 0.
    pub fn cut(self, o: Area) -> Area {
        let (x0, y0) = (self.x.max(o.x), self.y.max(o.y));
        let (x1, y1) = ((self.x + self.w).min(o.x + o.w), (self.y + self.h).min(o.y + o.h));
        Area { x: x0, y: y0, w: (x1 - x0).max(0), h: (y1 - y0).max(0) }
    }
}

/// Edge of a tile.
pub const TILE: i32 = 64;

/// Whether all of a row are this one.
fn all(row: &[u8], one: u8) -> bool {
    let (fours, rest) = row.as_chunks::<4>();
    fours.iter().all(|f| u32::from_ne_bytes(*f) == u32::from_ne_bytes([one; 4])) && rest.iter().all(|d| *d == one)
}

/// The rows of a letter, its first used column and its width.
type Shape = ([u8; 9], u8, u8);

struct Tile {
    changed: bool,
    /// Nothing was painted there since it was wiped.
    bare: bool,
    empty: bool,
    /// The only ink on it, if there is just one.
    even: Option<u8>,
}

/// What there is to know about a tile, for a 3D card. Colours are 4-4-4-4 bits, red highest, cover lowest.
pub enum Dots<'a> {
    /// As at the last call.
    Same,
    /// The whole tile, and the part of it that may differ from what was last handed out as new.
    New(&'a [u16], Area),
    /// One colour all over, so that nothing has to be sent: veils over the whole picture are like that.
    Even(u16),
}

/// Dots `from..to` of a row: solid ones of any ink, or see-through ones of the ink `through`.
#[derive(Clone, Copy)]
struct Run {
    from: i16,
    to: i16,
    through: u8,
}

pub struct Overlay {
    pub width: i32,
    pub height: i32,
    /// Numbers of inks; 0 is nothing.
    dots: Vec<u8>,
    /// The same as each tile was when it was last handed out as new.
    handed: Vec<u8>,
    inks: Vec<Ink>,
    /// The numbers of the inks asked for last, each at a place that follows from the ink.
    known: [(Ink, u8); 64],
    runs: Vec<Vec<Run>>,
    /// Rows whose runs are out of date.
    stale: Vec<bool>,
    tiles: Vec<Tile>,
    /// The inks of the last plan and their numbers: a map comes row by row.
    planned: (Vec<Ink>, [u8; 32]),
    letter: fn(char) -> &'static str,
    shapes: BTreeMap<char, Shape>,
    /// Every ink on a screen of 256 colours: by day and by night.
    solid: [Vec<u8>; 2],
    /// What a see-through ink makes of each palette entry, worked out once it is met; 0 stands for not yet.
    through: [BTreeMap<u8, Box<[u16; 256]>>; 2],
}

/// A picture from above, one byte a dot: `inks` says what each is painted with.
#[derive(Clone, Copy)]
pub struct Plan<'a> {
    pub width: i32,
    pub height: i32,
    pub dots: &'a [u8],
    pub inks: &'a [Ink],
}

fn mix(under: Ink, over: Ink) -> Ink {
    let cover = over[3] as u32;
    if cover == 255 || under[3] == 0 {
        return over;
    }
    let below = under[3] as u32 * (255 - cover) / 255;
    let total = (cover + below).max(1);
    let c = |k: usize| ((over[k] as u32 * cover + under[k] as u32 * below) / total) as u8;
    [c(0), c(1), c(2), total as u8]
}

fn apart(a: [u8; 3], b: &[u8]) -> i32 {
    let d = |k: usize| a[k] as i32 - b[k] as i32;
    2 * d(0) * d(0) + 4 * d(1) * d(1) + d(2) * d(2)
}
fn nearest(look: &Look, c: [u8; 3]) -> u8 {
    look.palette.chunks_exact(3).enumerate().min_by_key(|(_, p)| apart(c, p)).map_or(0, |(i, _)| i as u8)
}

impl Overlay {
    /// `letter` gives a letter's rows from the top, each a digit in base 32 with the leftmost dot highest, five dots wide.
    pub fn new(width: i32, height: i32, letter: fn(char) -> &'static str) -> Overlay {
        let across = (width + TILE - 1) / TILE;
        let tiles =
            (0..across * ((height + TILE - 1) / TILE)).map(|_| Tile { changed: false, bare: true, empty: true, even: None }).collect();
        Overlay {
            width,
            height,
            dots: vec![0; (width * height) as usize],
            // Only a 3D card is handed tiles.
            handed: Vec::new(),
            inks: vec![[0; 4]],
            known: [([0; 4], 0); 64],
            runs: (0..height).map(|_| Vec::new()).collect(),
            stale: vec![false; height as usize],
            tiles,
            planned: Default::default(),
            letter,
            shapes: BTreeMap::new(),
            solid: Default::default(),
            through: Default::default(),
        }
    }

    pub fn whole(&self) -> Area {
        Area::new(0, 0, self.width, self.height)
    }

    /// The number of an ink. With 255 of them in use the most alike is taken.
    fn number(&mut self, ink: Ink) -> u8 {
        if ink[3] == 0 {
            return 0;
        }
        let at = (u32::from_be_bytes(ink).wrapping_mul(0x9E37_79B1) >> 26) as usize;
        if self.known[at].0 != ink {
            self.known[at] = (ink, self.find(ink));
        }
        self.known[at].1
    }

    fn find(&mut self, ink: Ink) -> u8 {
        if let Some(i) = self.inks.iter().position(|k| *k == ink) {
            return i as u8;
        }
        if self.inks.len() < 256 {
            self.inks.push(ink);
            return (self.inks.len() - 1) as u8;
        }
        let far = |k: &Ink| apart([ink[0], ink[1], ink[2]], k) + (k[3] as i32 - ink[3] as i32).pow(2) * 8;
        self.inks.iter().enumerate().skip(1).min_by_key(|(_, k)| far(k)).map_or(0, |(i, _)| i as u8)
    }

    fn touch(&mut self, a: Area) {
        if a.w <= 0 || a.h <= 0 {
            return;
        }
        self.stale[a.y as usize..(a.y + a.h) as usize].fill(true);
        let across = (self.width + TILE - 1) / TILE;
        for j in a.y / TILE..=(a.y + a.h - 1) / TILE {
            for i in a.x / TILE..=(a.x + a.w - 1) / TILE {
                let tile = &mut self.tiles[(j * across + i) as usize];
                (tile.changed, tile.bare) = (true, false);
            }
        }
    }

    /// Back to nothing.
    pub fn wipe(&mut self, a: Area) {
        let a = a.cut(self.whole());
        if a.w <= 0 || a.h <= 0 {
            return;
        }
        let across = (self.width + TILE - 1) / TILE;
        for j in a.y / TILE..=(a.y + a.h - 1) / TILE {
            for i in a.x / TILE..=(a.x + a.w - 1) / TILE {
                let n = (j * across + i) as usize;
                // Most of the picture is as empty as it was.
                if self.tiles[n].bare {
                    continue;
                }
                let tile = Area::new(i * TILE, j * TILE, TILE, TILE).cut(self.whole());
                let part = a.cut(tile);
                (self.tiles[n].changed, self.tiles[n].bare) = (true, part.w == tile.w && part.h == tile.h);
                self.stale[part.y as usize..(part.y + part.h) as usize].fill(true);
                self.fill(part, 0);
            }
        }
    }

    fn fill(&mut self, a: Area, number: u8) {
        for y in a.y..a.y + a.h {
            let row = (y * self.width + a.x) as usize;
            self.dots[row..row + a.w as usize].fill(number);
        }
    }

    pub fn rect(&mut self, a: Area, ink: Ink) {
        let a = a.cut(self.whole());
        if a.w <= 0 || a.h <= 0 || ink[3] == 0 {
            return;
        }
        self.touch(a);
        let own = self.number(ink);
        if ink[3] == 255 {
            return self.fill(a, own);
        }
        // Neighbours are mostly alike, so the last answer mostly holds.
        let mut last = (0, own);
        for y in a.y..a.y + a.h {
            for at in (y * self.width + a.x) as usize..(y * self.width + a.x + a.w) as usize {
                let under = self.dots[at];
                if under != last.0 {
                    let mixed = mix(self.inks[under as usize], ink);
                    last = (under, self.number(mixed));
                }
                self.dots[at] = last.1;
            }
        }
    }

    fn shape(&mut self, c: char) -> Shape {
        if let Some(s) = self.shapes.get(&c) {
            return *s;
        }
        let mut rows = [0u8; 9];
        for (row, digit) in rows.iter_mut().zip((self.letter)(c).chars()) {
            *row = digit.to_digit(32).unwrap_or(0) as u8;
        }
        let all = rows.iter().fold(0, |a, b| a | b);
        let shape = if all == 0 {
            (rows, 0, 3)
        } else if c.is_ascii_digit() {
            // Figures are all as wide as each other, so that counters stand still.
            (rows, 0, 5)
        } else {
            let left = all.leading_zeros() as u8 - 3;
            (rows, left, 5 - left - all.trailing_zeros() as u8)
        };
        self.shapes.insert(c, shape);
        shape
    }

    /// One line of text with its top left at `x`, `y`, nothing outside `room`. `grow` makes every dot larger to all sides, for
    /// a dark edge under the text proper.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, x: i32, y: i32, text: &str, scale: i32, ink: Ink, grow: i32, room: Area) {
        let mut pen = x;
        for c in text.chars() {
            let (rows, left, wide) = self.shape(c);
            // Capitals with a mark stand two dots higher, so that they are as tall as the others.
            let top = y - if !c.is_ascii() && "ÅÁÉÍÓÚÜÑ".contains(c) { 2 * scale } else { 0 };
            for (j, bits) in rows.iter().enumerate().filter(|(_, b)| **b != 0) {
                // Dots beside each other go in one piece.
                let mut column = 0;
                while column < 5 {
                    let set = |k: i32| k < 5 && bits >> (4 - k) & 1 == 1;
                    let long = (column..5).take_while(|k| set(*k)).count() as i32;
                    if long > 0 {
                        let at = (pen + (column - left as i32) * scale, top + j as i32 * scale);
                        self.rect(Area::new(at.0 - grow, at.1 - grow, long * scale + 2 * grow, scale + 2 * grow).cut(room), ink);
                    }
                    column += long + 1;
                }
            }
            pen += (wide as i32 + 1) * scale;
        }
    }

    /// Dots `from..to` of row `y` from a plan: `at` is the place under the first of them and `step` the way to the next, in
    /// 65536ths of a dot of the plan. Outside, its outermost dots go on.
    pub fn plan(&mut self, y: i32, from: i32, to: i32, at: (i32, i32), step: (i32, i32), plan: &Plan) {
        let a = Area::new(from, y, to - from, 1).cut(self.whole());
        if a.w <= 0 || a.h <= 0 {
            return;
        }
        self.touch(a);
        if self.planned.0 != plan.inks {
            let mut numbers = [0; 32];
            for (n, ink) in numbers.iter_mut().zip(plan.inks) {
                *n = self.number(*ink);
            }
            self.planned = (plan.inks.to_vec(), numbers);
        }
        let numbers = self.planned.1;
        let skipped = a.x - from;
        let (mut u, mut v) = (at.0.wrapping_add(step.0 * skipped), at.1.wrapping_add(step.1 * skipped));
        let end = (u.wrapping_add(step.0 * (a.w - 1)), v.wrapping_add(step.1 * (a.w - 1)));
        let row = (y * self.width + a.x) as usize;
        let row = &mut self.dots[row..row + a.w as usize];
        let holds = |u: i32, v: i32| u >= 0 && v >= 0 && u >> 16 < plan.width && v >> 16 < plan.height;
        let read = |u: i32, v: i32| numbers[(plan.dots[(v * plan.width + u) as usize] & 31) as usize];
        if holds(u, v) && holds(end.0, end.1) {
            for d in row {
                *d = read(u >> 16, v >> 16);
                (u, v) = (u.wrapping_add(step.0), v.wrapping_add(step.1));
            }
        } else {
            for d in row {
                *d = read((u >> 16).clamp(0, plan.width - 1), (v >> 16).clamp(0, plan.height - 1));
                (u, v) = (u.wrapping_add(step.0), v.wrapping_add(step.1));
            }
        }
    }

    /// Finds the runs of the rows that changed.
    fn settle(&mut self) {
        for (y, stale) in self.stale.iter_mut().enumerate().filter(|(_, s)| **s) {
            *stale = false;
            let (runs, wide) = (&mut self.runs[y], self.width as usize);
            runs.clear();
            let row = &self.dots[y * wide..(y + 1) * wide];
            // Solid inks all count as 0, as no empty dot gets this far.
            let kind = |d: u8| if self.inks[d as usize][3] == 255 { 0 } else { d };
            let mut x = 0;
            while let Some(gap) = row[x..].iter().position(|d| *d != 0) {
                let from = x + gap;
                let through = kind(row[from]);
                x = row[from..].iter().position(|d| *d == 0 || kind(*d) != through).map_or(wide, |n| from + n);
                runs.push(Run { from: from as i16, to: x as i16, through });
            }
        }
    }

    /// Onto a picture of 256 colours with the palette of `look`. See-through dots read the picture, solid ones do not.
    pub fn onto(&mut self, pixels: &mut [u8], stride: usize, look: &Look, night: bool) {
        self.settle();
        let known = &mut self.solid[night as usize];
        for ink in &self.inks[known.len()..] {
            known.push(nearest(look, [ink[0], ink[1], ink[2]]));
        }
        let through = &mut self.through[night as usize];
        for (y, runs) in self.runs.iter().enumerate().filter(|(_, r)| !r.is_empty()) {
            for r in runs {
                let (from, to) = (r.from as usize, r.to as usize);
                let dots = &self.dots[y * self.width as usize..][from..to];
                let out = &mut pixels[y * stride..][from..to];
                if r.through == 0 {
                    for (o, d) in out.iter_mut().zip(dots) {
                        *o = known[*d as usize];
                    }
                    continue;
                }
                let table = through.entry(r.through).or_insert_with(|| Box::new([0; 256]));
                for o in out {
                    let made = &mut table[*o as usize];
                    if *made == 0 {
                        let p = &look.palette[*o as usize * 3..];
                        let [r, g, b, _] = mix([p[0], p[1], p[2], 255], self.inks[r.through as usize]);
                        *made = nearest(look, [r, g, b]) as u16 + 1;
                    }
                    *o = (*made - 1) as u8;
                }
            }
        }
    }

    pub fn onto_16(&mut self, pixels: &mut [u16], stride: usize, format: Format) {
        self.settle();
        let mut whole = [0u16; 256];
        for (w, ink) in whole.iter_mut().zip(&self.inks) {
            *w = format.of([ink[0], ink[1], ink[2]]);
        }
        let (swapped, mask) = match format {
            Format::Rgb565 => (false, 0x07E0_F81F),
            Format::Rgb555 => (false, 0x03E0_7C1F),
            Format::Rgb565Swapped => (true, 0x07E0_F81F),
        };
        let straight = |c: u16| if swapped { c.swap_bytes() } else { c };
        for (y, runs) in self.runs.iter().enumerate().filter(|(_, r)| !r.is_empty()) {
            for r in runs {
                let (from, to) = (r.from as usize, r.to as usize);
                let dots = &self.dots[y * self.width as usize..][from..to];
                let out = &mut pixels[y * stride..][from..to];
                if r.through == 0 {
                    for (o, d) in out.iter_mut().zip(dots) {
                        *o = whole[*d as usize];
                    }
                    continue;
                }
                // The three colours spread over 32 bits, five bits of room above each, are mixed at once.
                let spread = |c: u16| (c as u32 | (c as u32) << 16) & mask;
                let cover = (self.inks[r.through as usize][3] as u32 + 4) >> 3;
                let over = spread(straight(whole[r.through as usize])) * cover;
                for o in out {
                    let m = (over + spread(straight(*o)) * (32 - cover)) >> 5 & mask;
                    *o = straight((m | m >> 16) as u16);
                }
            }
        }
    }

    /// Red, green, blue and cover of a dot.
    pub fn ink(&self, x: i32, y: i32) -> Ink {
        self.inks[self.dots[(y * self.width + x) as usize] as usize]
    }

    /// Hands out the tiles for a 3D card: every one that is not empty, with its number and place.
    pub fn tiles(&mut self, mut each: impl FnMut(u16, i32, i32, Dots)) {
        let across = (self.width + TILE - 1) / TILE;
        self.handed.resize(self.dots.len(), 0);
        let mut inks = [0u16; 256];
        for (n, i) in inks.iter_mut().zip(&self.inks) {
            *n = (i[0] as u16 >> 4) << 12 | (i[1] as u16 >> 4) << 8 | i[2] as u16 & 0xF0 | i[3] as u16 >> 4;
        }
        let mut pixels = [0u16; (TILE * TILE) as usize];
        for (n, tile) in self.tiles.iter_mut().enumerate() {
            let (x, y) = (n as i32 % across * TILE, n as i32 / across * TILE);
            let mut changed = core::mem::take(&mut tile.changed);
            // The part that is not as it was handed out last: from which row to which, and a bit for every four columns.
            let (mut rows, mut columns) = (0..0, 0u32);
            if changed && tile.bare {
                (tile.even, tile.empty) = (Some(0), true);
            } else if changed {
                let (wide, high) = ((self.width - x).min(TILE) as usize, (self.height - y).min(TILE) as usize);
                let row = |j: usize| ((y + j as i32) * self.width + x) as usize..((y + j as i32) * self.width + x) as usize + wide;
                let first = self.dots[row(0).start];
                tile.even = (0..high).all(|j| all(&self.dots[row(j)], first)).then_some(first);
                tile.empty = tile.even == Some(0);
                // Much is wiped and painted again as it was, and to send a tile to the card takes long.
                if tile.even.is_none() {
                    for j in 0..high {
                        let (now, was) = (&self.dots[row(j)], &mut self.handed[row(j)]);
                        let other = now.chunks(4).zip(was.chunks(4)).enumerate().fold(0, |all, (n, (a, b))| all | ((a != b) as u32) << n);
                        if other != 0 {
                            rows = if columns == 0 { j } else { rows.start }..j + 1;
                            columns |= other;
                            was.copy_from_slice(now);
                        }
                    }
                }
                changed = columns != 0;
                if changed {
                    pixels.fill(0);
                    for (j, out) in pixels.chunks_exact_mut(TILE as usize).enumerate().take(high) {
                        for (o, d) in out.iter_mut().zip(&self.dots[row(j)]) {
                            *o = inks[*d as usize];
                        }
                    }
                }
            }
            if !tile.empty {
                let dots = match tile.even {
                    Some(ink) => Dots::Even(inks[ink as usize]),
                    None if changed => {
                        let (from, to) = (columns.trailing_zeros() as i32 * 4, (32 - columns.leading_zeros() as i32) * 4);
                        Dots::New(&pixels, Area::new(from, rows.start as i32, to - from, rows.len() as i32))
                    }
                    None => Dots::Same,
                };
                each(n as u16, x, y, dots);
            }
        }
    }

    /// Dots that are not empty, and how many of them let the picture through.
    pub fn covered(&mut self) -> (u32, u32) {
        self.settle();
        let long = |least: u8| self.runs.iter().flatten().filter(|r| r.through >= least).map(|r| (r.to - r.from) as u32).sum();
        (long(0), long(1))
    }
}
