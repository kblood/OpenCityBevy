//! Every texture of this crate, drawn in code: letters, sign faces, traffic signs, billboards and sprites, packed in one atlas
//! with two smaller copies for the distance.

use crate::{
    look::smooth,
    mesh::{Uv, rgb},
};
use glam::Vec2;
use std::collections::HashMap;

pub mod street;

type Px = [u8; 4];
const CLEAR: Px = [0; 4];

fn solid(hex: u32) -> Px {
    let [r, g, b] = rgb(hex);
    [r, g, b, 255]
}

#[derive(Clone, Debug, PartialEq)]
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<Px>,
}
impl Canvas {
    pub fn new(w: usize, h: usize, fill: Px) -> Canvas {
        Canvas { w, h, px: vec![fill; w * h] }
    }
    fn draw(w: usize, h: usize, at: impl Fn(f32, f32) -> Px) -> Canvas {
        let px = (0..w * h).map(|i| at(((i % w) as f32 + 0.5) / w as f32 * 2.0 - 1.0, ((i / w) as f32 + 0.5) / h as f32 * 2.0 - 1.0));
        Canvas { w, h, px: px.collect() }
    }
    pub fn set(&mut self, x: usize, y: usize, c: Px) {
        if x < self.w && y < self.h {
            self.px[y * self.w + x] = c;
        }
    }
    pub fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, c: Px) {
        for y in y..(y + h).min(self.h) {
            for x in x..(x + w).min(self.w) {
                self.px[y * self.w + x] = c;
            }
        }
    }
    fn frame(&mut self, inset: usize, c: Px) {
        let (w, h) = (self.w - 2 * inset, self.h - 2 * inset);
        self.rect(inset, inset, w, 1, c);
        self.rect(inset, inset + h - 1, w, 1, c);
        self.rect(inset, inset, 1, h, c);
        self.rect(inset + w - 1, inset, 1, h, c);
    }
    pub fn text(&mut self, x: usize, y: usize, scale: usize, text: &str, c: Px) {
        for (i, letter) in text.chars().enumerate() {
            for (row, bits) in glyph(letter).into_iter().enumerate() {
                for k in (0..5).filter(|k| bits >> (4 - k) & 1 == 1) {
                    self.rect(x + (i * 6 + k) * scale, y + row * scale, scale, scale, c);
                }
            }
        }
    }
    fn centred(&mut self, y: usize, scale: usize, text: &str, c: Px) {
        self.text(self.w.saturating_sub(width(text) * scale).div_ceil(2), y, scale, text, c);
    }
    /// A picture written as letters, each a colour of the palette; a dot is nothing.
    fn picture(&mut self, x: usize, y: usize, scale: usize, rows: &[&str]) {
        for (j, row) in rows.iter().enumerate() {
            for (i, letter) in row.chars().enumerate() {
                let colour = match letter {
                    'W' => 0xf4f1e6,
                    'K' => 0x23262c,
                    'R' => 0xcf3d33,
                    'O' => 0xe0813a,
                    'Y' => 0xf2c84b,
                    'G' => 0x4f9a55,
                    'B' => 0xb9753a,
                    'C' => 0x6fc3d6,
                    _ => continue,
                };
                self.rect(x + i * scale, y + j * scale, scale, scale, solid(colour));
            }
        }
    }
}

/// Pixels a line of text is wide, at scale 1.
pub fn width(text: &str) -> usize {
    (text.chars().count() * 6).saturating_sub(1)
}

/// The game's 5 x 7 letters: seven rows of five bits, written as base-32 digits.
fn glyph(c: char) -> [u8; 7] {
    let rows = match c.to_ascii_uppercase() {
        'A' => "EHHVHHH",
        'B' => "UHHUHHU",
        'C' => "EHGGGHE",
        'D' => "UHHHHHU",
        'E' => "VGGUGGV",
        'F' => "VGGUGGG",
        'G' => "EHGNHHF",
        'H' => "HHHVHHH",
        'I' => "E44444E",
        'J' => "72222IC",
        'K' => "HIKOKIH",
        'L' => "GGGGGGV",
        'M' => "HRLLHHH",
        'N' => "HHPLJHH",
        'O' => "EHHHHHE",
        'P' => "UHHUGGG",
        'Q' => "EHHHLID",
        'R' => "UHHUKIH",
        'S' => "FGGE11U",
        'T' => "V444444",
        'U' => "HHHHHHE",
        'V' => "HHHHHA4",
        'W' => "HHHLLLA",
        'X' => "HHA4AHH",
        'Y' => "HHHA444",
        'Z' => "V1248GV",
        '0' => "EHJLPHE",
        '1' => "4C4444E",
        '2' => "EH1248V",
        '3' => "V2421HE",
        '4' => "26AIV22",
        '5' => "VGU11HE",
        '6' => "68GUHHE",
        '7' => "V124888",
        '8' => "EHHEHHE",
        '9' => "EHHF12C",
        '.' => "00000CC",
        ',' => "0000C48",
        '-' => "000V000",
        '!' => "4444004",
        '?' => "EH12404",
        '\'' => "C480000",
        '&' => "CIK8LID",
        '$' => "4FKE5U4",
        '\u{b7}' => "0004000",
        _ => "0000000",
    };
    let mut out = [0; 7];
    for (row, digit) in out.iter_mut().zip(rows.chars()) {
        *row = digit.to_digit(32).unwrap_or(0) as u8;
    }
    out
}
/// Whether the font can write it all.
pub fn writable(text: &str) -> bool {
    text.chars().all(|c| c == ' ' || glyph(c) != [0; 7])
}

/// One or two lines, whichever lets the letters be larger on a board of this size, and the pixels a metre that takes.
fn lines(text: &str, size: Vec2) -> (Vec<&str>, f32) {
    let need = |lines: &[&str]| {
        let wide = lines.iter().map(|l| width(l)).max().unwrap_or(0) + 4;
        (wide as f32 / size.x).max((lines.len() * 9 + 2) as f32 / size.y)
    };
    let mut best = (vec![text], need(&[text]));
    for (i, _) in text.match_indices(' ') {
        let two = vec![text[..i].trim(), text[i..].trim()];
        let n = need(&two);
        if n < best.1 {
            best = (two, n);
        }
    }
    best
}

/// The letters of most signs of the city, and at night of those that turn.
pub const LIGHT: u32 = 0xf6efdc;
/// How much the panel behind letters that turn glows, of 255. The shader has the same number.
pub const DIM: u8 = 30;

/// Whether the letters are dark by day and light while the sign is lit. That is for those which else are lost at night, as dark ones on
/// teal: there the panel glows by two fifths, under a sky that gives a tenth of the light of day, and is then hardly lighter than they.
pub fn turns(ink: [u8; 3], back: [u8; 3], neon: bool) -> bool {
    let apart = |i: usize| (ink[i] as f32 * 1.06 - back[i] as f32 * 0.51).abs() / 255.0;
    !neon && (0..3).all(|i| apart(i) < 0.25)
}

/// A lettered board. Alpha says how much a texel glows when the sign is lit: the letters fully, the panel a little.
pub fn sign(text: &str, size: Vec2, ink: [u8; 3], back: [u8; 3], neon: bool) -> Canvas {
    let (lines, scale) = lines(text, size);
    let (w, h) = ((size.x * scale).round().max(4.0) as usize, (size.y * scale).round().max(9.0) as usize);
    let [r, g, b] = back;
    // Behind light letters the panel can be darker, and the whole board is no brighter than others.
    let (panel, rim) = if turns(ink, back, neon) { (DIM, 2 * DIM) } else { (110, 140) };
    let mut c = Canvas::new(w, h, if neon { [r / 2, g / 2, b / 2, 24] } else { [r, g, b, panel] });
    let ink = [ink[0], ink[1], ink[2], 255];
    if h >= 11 && text.len() > 1 {
        let edge = |v: u8| (v as f32 + (255.0 - v as f32) * 0.35) as u8;
        c.frame(0, if neon { ink } else { [edge(r), edge(g), edge(b), rim] });
    }
    let block = lines.len() * 9 - 2;
    let top = (h - block.min(h)) / 2;
    for (i, line) in lines.iter().enumerate() {
        c.centred(top + i * 9, 1, line, ink);
    }
    c
}

pub fn stop() -> Canvas {
    let mut c = Canvas::draw(27, 27, |x, y| {
        let edge = (x.abs() + y.abs()) / 1.42;
        match edge.max(x.abs()).max(y.abs()) {
            d if d > 1.0 => CLEAR,
            d if d > 0.88 => solid(0xe9e6dc),
            _ => solid(0xb3282b),
        }
    });
    c.centred(10, 1, "STOP", solid(0xf2efe6));
    c
}

pub fn give_way() -> Canvas {
    Canvas::draw(28, 25, |x, y| {
        // Point down; how deep inside its three edges.
        let deep = ((1.0 - y) / 2.0 - x.abs()).min((y + 1.0) * 0.9);
        match deep {
            d if d < 0.0 => CLEAR,
            d if d < 0.24 => solid(0xb8302e),
            _ => solid(0xeeebe0),
        }
    })
}

/// What one sees from behind: bare metal of the same outline, with a folded rim and the two rails that hold it to its post.
pub fn back(front: &Canvas) -> Canvas {
    let (w, h) = (front.w, front.h);
    let there = |x: usize, y: usize| x < w && y < h && front.px[y * w + x][3] > 127;
    let mut c = Canvas::new(w, h, CLEAR);
    for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| there(*x, *y)) {
        let inner = x > 0 && y > 0 && there(x - 1, y) && there(x + 1, y) && there(x, y - 1) && there(x, y + 1);
        // Each rail is two texels high, with its shadow below.
        let rail = [h * 3 / 10, h * 7 / 10].into_iter().find_map(|top| y.checked_sub(top).filter(|k| *k < 3));
        let metal = match rail {
            _ if !inner => 0x747b7e,
            Some(2) => 0x858c8f,
            Some(_) => 0xc3c9cb,
            None => 0xa7adb0,
        };
        c.set(x, y, solid(metal));
    }
    c
}

pub fn speed_limit(mph: u32) -> Canvas {
    let mut c = Canvas::new(35, 43, solid(0xe8e6dd));
    c.frame(1, solid(0x26282b));
    c.centred(5, 1, "SPEED", solid(0x26282b));
    c.centred(14, 1, "LIMIT", solid(0x26282b));
    c.centred(24, 2, &mph.to_string(), solid(0x26282b));
    c
}

/// A street name plate.
pub fn plate(name: &str) -> Canvas {
    let mut c = Canvas::new(width(name) + 6, 11, solid(0x1c5f55));
    c.frame(0, solid(0x5f9a8c));
    c.text(3, 2, 1, name, solid(0xf0eee4));
    c
}

/// Who pays for a billboard, all of them made up: two lines of name, a slogan, sky, ground, ink, picture.
struct Brand(&'static str, &'static str, &'static str, u32, u32, u32, &'static [&'static str]);

const BRANDS: [Brand; 10] = [
    Brand(
        "SUN",
        "SLUSH",
        "ICE COLD SINCE NOON",
        0xf2a65a,
        0xd9534f,
        0xfff3d6,
        &[
            ".......R........",
            "......R.........",
            "..WWWWWWWWWWWW..",
            "...OOOOOOOOOO...",
            "...OYYOOOOOOO...",
            "...OYOOOOOOOO...",
            "....OOOOOOOO....",
            "....OYOOOOOO....",
            "....OOOOOOOO....",
            ".....OOOOOO.....",
            ".....OOOOOO.....",
        ],
    ),
    Brand(
        "GULLET",
        "BURGER",
        "BIG AND REGRETTABLE",
        0x7c2b2b,
        0x4a1f26,
        0xf6d77a,
        &[
            "....BBBBBBBB....",
            "..BBYBBBYBBBBB..",
            ".BBBBBYBBBBYBBB.",
            ".BBBBBBBBBBBBBB.",
            ".GGGGGGGGGGGGGG.",
            "..GRRGGRRGGRRG..",
            ".KKKKKKKKKKKKKK.",
            ".YYYYYYYYYYYYYY.",
            ".BBBBBBBBBBBBBB.",
            "..BBBBBBBBBBBB..",
        ],
    ),
    Brand(
        "VOLT &",
        "WIRE",
        "IT MOSTLY WORKS",
        0x2f6f8f,
        0x1d3f5c,
        0xf2efe6,
        &[
            "....KKKKKKKK....",
            "....KCCCCCCK....",
            "....KCCCYYCK....",
            "....KCCYYCCK....",
            "....KCYYYYCK....",
            "....KCCYYCCK....",
            "....KCYYCCCK....",
            "....KCCCCCCK....",
            "....KKKKKKKK....",
            "....KKKWWKKK....",
            "....KKKKKKKK....",
        ],
    ),
    Brand(
        "MOTE",
        "HATCH",
        "SMALL CAR, BIG LOAN",
        0x9ad0c2,
        0x5f8f86,
        0x23343a,
        &[
            "................",
            "................",
            ".....RRRRRR.....",
            "....RCCRCCRR....",
            "...RCCCRCCCRR...",
            ".RRRRRRRRRRRRRR.",
            "YRRRRRRRRRRRRRRO",
            ".RRKKRRRRRRKKRR.",
            "...KK......KK...",
            "KKKKKKKKKKKKKKKK",
        ],
    ),
    Brand(
        "GULL",
        "WINGS",
        "WE FIND MOST BAGS",
        0x6fb6e0,
        0x3c7fb8,
        0xffffff,
        &[
            "................",
            "..W.............",
            "..WW.......WW...",
            "..WWW......WWW..",
            "RRWWWWWWWWWWWWWW",
            "..WWW..CWCWCWWW.",
            "......WWW.......",
            ".....WWW........",
            "....WW..........",
        ],
    ),
    Brand(
        "QUAY",
        "CREDIT",
        "YOUR MONEY, OUR YACHT",
        0xe7c98a,
        0xc08a4f,
        0x2a3346,
        &[
            ".......W........",
            ".......WW.......",
            ".......WWW......",
            ".......WWWW.....",
            ".......WWWWW....",
            ".......K........",
            ".WWWWWWWWWWWWWW.",
            "..WWCWCWCWCWWW..",
            "...WWWWWWWWWW...",
            "CCCCCCCCCCCCCCCC",
            "CCCCCCCCCCCCCCCC",
        ],
    ),
    Brand(
        "CORAL",
        "CONDOS",
        "SEA VIEW FROM ROOF",
        0xf5b7a3,
        0xe07a7a,
        0x3b2b45,
        &[
            "...GG...GG......",
            ".GGGGG.GGGGG....",
            "GG..GGGGG..GG...",
            "G..GGGOGGG..G...",
            "..GG..O..GG.....",
            "..G...O...G.....",
            "......O...WWWWW.",
            ".....OO...WCWCW.",
            ".....O....WWWWW.",
            ".....O....WCWCW.",
            "YYYYYYYYYYYYYYYY",
        ],
    ),
    Brand(
        "LOW",
        "TIDE",
        "RADIO FOR RAINY DAYS",
        0x3b3560,
        0x231f3d,
        0xf0b8c8,
        &[
            ".............W..",
            "............W...",
            "..WWWWWWWWWWWW..",
            "..WOOOOOOOOOOW..",
            "..WOKKKOOYYYOW..",
            "..WOKWKOOOOOOW..",
            "..WOKKKOOYYYOW..",
            "..WOOOOOOOOOOW..",
            "..WWWWWWWWWWWW..",
        ],
    ),
    Brand(
        "HERON",
        "LAW",
        "HURT? CALL. NOT HURT?",
        0xd8d2bf,
        0xa79f8a,
        0x7a2028,
        &[
            ".....KKKKKK.....",
            ".....K....K.....",
            ".BBBBBBBBBBBBBB.",
            ".BBBBBBBBBBBBBB.",
            ".BBBBBBYYBBBBBB.",
            ".KKKKKKYYKKKKKK.",
            ".BBBBBBBBBBBBBB.",
            ".BBBBBBBBBBBBBB.",
            ".BBBBBBBBBBBBBB.",
        ],
    ),
    Brand(
        "GATOR",
        "GOLF",
        "18 HOLES, 80 TEETH",
        0xb6d47c,
        0x5f9247,
        0x1f3a26,
        &[
            "............GG..",
            "...........GKGG.",
            "GG.......GGGGGGG",
            ".GGG..GGGGGGWWWW",
            "..GGGGGGGGGGGGG.",
            "...GGGGGGGGG....",
            "....GG...GG.....",
            "W...............",
        ],
    ),
];
pub const BILLBOARDS: usize = BRANDS.len();

/// The words on a billboard.
pub fn slogan(i: usize) -> [&'static str; 3] {
    let Brand(a, b, line, ..) = BRANDS[i % BILLBOARDS];
    [a, b, line]
}

/// Four flat bands from one colour to the other, not a smooth fade.
fn bands(w: usize, h: usize, high: u32, low: u32) -> Canvas {
    let (a, b) = (rgb(high), rgb(low));
    let mut c = Canvas::new(w, h, CLEAR);
    for y in 0..h {
        let t = (y * 4 / h) as f32 / 3.0;
        let mixed = [0, 1, 2].map(|k| (a[k] as f32 + (b[k] as f32 - a[k] as f32) * t) as u8);
        c.rect(0, y, w, 1, [mixed[0], mixed[1], mixed[2], 150]);
    }
    c
}

/// The same brands upright, for the panel at the end of a bus shelter: 78 x 117 texels for 1.18 x 1.77 metres.
pub fn poster(i: usize) -> Canvas {
    let Brand(first, second, line, high, low, ink, picture) = BRANDS[i % BILLBOARDS];
    let mut c = bands(78, 117, high, low);
    c.picture(7, 7 + (11 - picture.len().min(11)) * 2, 4, picture);
    c.centred(56, 2, first, solid(ink));
    c.centred(73, 2, second, solid(ink));
    for (k, line) in lines(line, Vec2::ONE).0.iter().enumerate() {
        c.centred(93 + k * 10, 1, line, solid(ink));
    }
    c.frame(0, solid(0x3a3d40));
    c
}

/// 128 x 56 texels, meant for 10 x 4.4 metres. The letters glow with the lamps, the rest is lit from below.
pub fn billboard(i: usize) -> Canvas {
    let Brand(first, second, line, high, low, ink, picture) = BRANDS[i % BILLBOARDS];
    let mut c = bands(128, 56, high, low);
    c.picture(4, 5 + (11 - picture.len().min(11)) * 3 / 2, 3, picture);
    c.text(56, 6, 2, first, solid(ink));
    c.text(56, 23, 2, second, solid(ink));
    c.centred(46, 1, line, solid(ink));
    c.frame(0, solid(0x3a3d40));
    c
}

/// The small pictures of effects and lamps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sprite {
    /// A soft round shine.
    Halo,
    /// The star at a muzzle.
    Star,
    PuffA,
    PuffB,
    PuffC,
    FlameA,
    FlameB,
    FlameC,
    /// Full.
    Block,
    Shard,
    Ring,
    /// A signal's lens.
    Lens,
    Arrow,
    Hand,
    Walker,
    /// Rubber on the road.
    Skid,
    Scorch,
    /// A shoe in the snow, its toe up.
    Step,
}
impl Sprite {
    pub const ALL: [Sprite; 18] = [
        Sprite::Halo,
        Sprite::Star,
        Sprite::PuffA,
        Sprite::PuffB,
        Sprite::PuffC,
        Sprite::FlameA,
        Sprite::FlameB,
        Sprite::FlameC,
        Sprite::Block,
        Sprite::Shard,
        Sprite::Ring,
        Sprite::Lens,
        Sprite::Arrow,
        Sprite::Hand,
        Sprite::Walker,
        Sprite::Skid,
        Sprite::Scorch,
        Sprite::Step,
    ];

    fn draw(self) -> Canvas {
        let grain = |x: f32, y: f32, k: f32| (((x * 12.989 + y * 78.23 + k) * 43.758).sin() * 437.58).rem_euclid(1.0);
        let white = |a: f32| [255, 255, 255, (a.clamp(0.0, 1.0) * 255.0) as u8];
        let icon = |rows: &[&str]| {
            let mut c = Canvas::new(rows[0].len(), rows.len(), CLEAR);
            c.picture(0, 0, 1, rows);
            c
        };
        let puff = |k: usize| {
            let lumps = [(0.0, 0.05, 0.62), (-0.42, 0.25, 0.42), (0.40, 0.2, 0.45), (0.1, -0.42, 0.44)];
            Canvas::draw(16, 16, move |x, y| {
                let turn = k as f32 * 2.1;
                let (x, y2) = (x * turn.cos() - y * turn.sin(), x * turn.sin() + y * turn.cos());
                let deep = lumps.iter().map(|(a, b, r)| 1.0 - Vec2::new(x - a, y2 - b).length() / r).fold(-1.0, f32::max);
                let shade = (235.0 - 60.0 * (y * 0.5 + 0.5) + 20.0 * grain(x, y2, 1.0)) as u8;
                // It starts from nothing, or its rim is an edge.
                [shade, shade, shade, ((150.0 + 210.0 * deep) * smooth(0.0, 0.4, deep)).min(255.0) as u8]
            })
        };
        let flame = |k: usize| {
            Canvas::draw(12, 16, move |x, y| {
                let up = (1.0 - y) / 2.0;
                let lean = (up * 3.0 + k as f32 * 2.1).sin() * 0.28 * up;
                let wide = 0.85 * (1.0 - up).powf(0.65) * (0.45 + 1.6 * up.min(0.34)) + 0.08 * (grain(x, y, k as f32) - 0.5);
                match (x - lean).abs() / wide.max(0.01) {
                    d if d > 1.0 => CLEAR,
                    d if d < 0.45 && up < 0.55 => solid(0xfff2b0),
                    d if d < 0.75 && up < 0.8 => solid(0xffb63c),
                    _ => solid(0xe8571f),
                }
            })
        };
        match self {
            // Fine enough that no squares show where it is blended before the eye.
            Sprite::Halo => Canvas::draw(64, 64, |x, y| white((1.0 - Vec2::new(x, y).length()).max(0.0).powf(1.6))),
            Sprite::Star => Canvas::draw(16, 16, |x, y| {
                let (d, thin) = (Vec2::new(x, y).length(), x.abs().min(y.abs()));
                match () {
                    _ if d < 0.42 => solid(0xfffbe0),
                    _ if d < 0.62 || thin < 0.22 * (1.0 - x.abs().max(y.abs())) + 0.02 => solid(0xffd060),
                    _ if (x.abs() - y.abs()).abs() < 0.16 && d < 0.95 => solid(0xff9a38),
                    _ => CLEAR,
                }
            }),
            Sprite::PuffA => puff(0),
            Sprite::PuffB => puff(1),
            Sprite::PuffC => puff(2),
            Sprite::FlameA => flame(0),
            Sprite::FlameB => flame(1),
            Sprite::FlameC => flame(2),
            Sprite::Block => Canvas::new(4, 4, white(1.0)),
            Sprite::Shard => Canvas::draw(8, 8, |x, y| if x + y > 0.1 || x < -0.9 + y.abs() * 0.4 { CLEAR } else { white(1.0) }),
            Sprite::Ring => Canvas::draw(16, 16, |x, y| {
                let d = Vec2::new(x, y).length();
                white(if (0.68..1.0).contains(&d) { 0.9 } else { 0.0 })
            }),
            Sprite::Lens => Canvas::draw(8, 8, |x, y| if Vec2::new(x, y).length() < 1.0 { white(1.0) } else { CLEAR }),
            Sprite::Arrow => icon(&["...W....", "..WW....", ".WWWWWWW", "WWWWWWWW", ".WWWWWWW", "..WW....", "...W...."]),
            Sprite::Hand => {
                icon(&["..W.W.W..", "W.W.W.W..", "W.W.W.W.W", "W.W.W.W.W", "WWWWWWWWW", "WWWWWWWWW", ".WWWWWWW.", ".WWWWWWW.", "..WWWWW.."])
            }
            Sprite::Walker => {
                icon(&["...WW....", "...WW....", "..WWWW...", ".WWWW.W..", ".W.WW..W.", "...WW....", "..WW.W...", ".WW...W..", ".W....WW."])
            }
            Sprite::Skid => Canvas::draw(8, 16, |x, y| white(if x.abs() > 0.8 { 0.3 } else { 0.55 + 0.4 * grain(x, y, 2.0) })),
            Sprite::Scorch => Canvas::draw(16, 16, |x, y| {
                let d = Vec2::new(x, y).length() + 0.3 * grain(x, y, 5.0);
                white(1.15 - d)
            }),
            Sprite::Step => Canvas::draw(8, 16, |x, y| {
                let (sole, heel) = (Vec2::new(x / 0.9, (y + 0.36) / 0.64).length(), Vec2::new(x / 0.7, (y - 0.68) / 0.32).length());
                white(if sole.min(heel) < 1.0 { 0.95 } else { 0.0 })
            }),
        }
    }
}

/// One picture for the graphics card: rgba, row after row, then its half and quarter size.
#[derive(Clone, Debug)]
pub struct Atlas {
    pub width: u32,
    pub height: u32,
    pub levels: Vec<Vec<u8>>,
    sprites: [Uv; Sprite::ALL.len()],
    faces: Vec<Uv>,
}
impl Atlas {
    pub fn sprite(&self, s: Sprite) -> Uv {
        self.sprites[s as usize]
    }
    pub fn face(&self, i: usize) -> Uv {
        self.faces[i]
    }
}

/// Collects faces, each only once, and packs them.
#[derive(Default)]
pub struct Faces {
    named: HashMap<String, usize>,
    all: Vec<Canvas>,
}
impl Faces {
    /// The number of a face; `draw` runs only the first time a name comes.
    pub fn add(&mut self, name: String, draw: impl FnOnce() -> Canvas) -> usize {
        *self.named.entry(name).or_insert_with(|| {
            self.all.push(draw());
            self.all.len() - 1
        })
    }
    /// The back of a face that is there already.
    pub fn back(&mut self, i: usize) -> usize {
        let back = back(&self.all[i]);
        self.add(format!("back of {i}"), || back)
    }
    pub fn len(&self) -> usize {
        self.all.len()
    }
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
    /// How many texels wide and high a face is.
    pub fn size(&self, i: usize) -> (usize, usize) {
        (self.all[i].w, self.all[i].h)
    }

    /// Rows of cells, highest first. Every cell has a rim of its own edge colours, so a neighbour never shows.
    pub fn pack(self) -> Atlas {
        const WIDTH: usize = 1024;
        const RIM: usize = 2;
        let sprites = Sprite::ALL.map(Sprite::draw);
        let cells: Vec<&Canvas> = sprites.iter().chain(&self.all).collect();
        let mut order: Vec<usize> = (0..cells.len()).collect();
        order.sort_by_key(|&i| (std::cmp::Reverse(cells[i].h), i));
        let mut at = vec![(0, 0); cells.len()];
        let (mut x, mut y, mut row) = (0, 0, 0);
        let whole = |v: usize| (v + 2 * RIM).next_multiple_of(4);
        for i in order {
            let (w, h) = (whole(cells[i].w), whole(cells[i].h));
            assert!(w <= WIDTH, "a sign face is {w} texels wide");
            if x + w > WIDTH {
                (x, y, row) = (0, y + row, 0);
            }
            at[i] = (x, y);
            x += w;
            row = row.max(h);
        }
        // Whole texels in both smaller copies, and nothing that is empty.
        let height = (y + row).next_multiple_of(4);
        let mut level = vec![0u8; WIDTH * height * 4];
        for (c, (x, y)) in cells.iter().zip(&at) {
            for j in 0..whole(c.h) {
                for i in 0..whole(c.w) {
                    let from = j.saturating_sub(RIM).min(c.h - 1) * c.w + i.saturating_sub(RIM).min(c.w - 1);
                    let to = ((y + j) * WIDTH + x + i) * 4;
                    level[to..to + 4].copy_from_slice(&c.px[from]);
                }
            }
        }
        let uvs: Vec<Uv> = cells
            .iter()
            .zip(&at)
            .map(|(c, (x, y))| {
                let (x, y) = ((x + RIM) as f32, (y + RIM) as f32);
                let (w, h) = (WIDTH as f32, height as f32);
                [x / w, y / h, (x + c.w as f32) / w, (y + c.h as f32) / h]
            })
            .collect();
        let (half, quarter) = {
            let half = halve(&level, WIDTH);
            let quarter = halve(&half, WIDTH / 2);
            (half, quarter)
        };
        Atlas {
            width: WIDTH as u32,
            height: height as u32,
            levels: vec![level, half, quarter],
            sprites: std::array::from_fn(|i| uvs[i]),
            faces: uvs[Sprite::ALL.len()..].to_vec(),
        }
    }
}

fn halve(from: &[u8], width: usize) -> Vec<u8> {
    let height = from.len() / 4 / width;
    let mut out = Vec::with_capacity(from.len() / 4);
    for y in 0..height / 2 {
        for x in 0..width / 2 {
            let i = (y * 2 * width + x * 2) * 4;
            for k in 0..4 {
                let sum: u32 = [0, 4, width * 4, width * 4 + 4].iter().map(|d| from[i + d + k] as u32).sum();
                out.push((sum / 4) as u8);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_never_share_texels_and_long_names_wrap() {
        let mut faces = Faces::default();
        for i in 0..BILLBOARDS {
            faces.add(format!("board {i}"), || billboard(i));
            assert!(slogan(i).iter().all(|t| writable(t) && width(t) <= 126), "{:?}", slogan(i));
            faces.add(format!("poster {i}"), || poster(i));
            let [first, second, line] = slogan(i);
            let wide = lines(line, Vec2::ONE).0.into_iter().map(width).chain([width(first) * 2, width(second) * 2]).max();
            assert!(wide <= Some(74), "{first} {second} does not fit on a poster");
        }
        let long = "BREAKWATER RESIDENCES";
        assert_eq!(lines(long, Vec2::new(3.0, 1.0)).0, ["BREAKWATER", "RESIDENCES"]);
        assert_eq!(lines(long, Vec2::new(14.0, 0.6)).0.len(), 1);
        let a = faces.add("s".into(), || sign(long, Vec2::new(3.0, 1.0), [255; 3], [0; 3], false));
        assert_eq!(a, faces.add("s".into(), || unreachable!()));
        faces.add("stop".into(), stop);
        let atlas = faces.pack();
        let all: Vec<Uv> = atlas.sprites.iter().chain(&atlas.faces).copied().collect();
        for (i, a) in all.iter().enumerate() {
            assert!(a[0] >= 0.0 && a[3] <= 1.0 && a[0] < a[2] && a[1] < a[3]);
            for b in &all[..i] {
                assert!(a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1], "two faces overlap");
            }
        }
        assert_eq!(atlas.levels[2].len() * 16, atlas.levels[0].len());
    }
}
