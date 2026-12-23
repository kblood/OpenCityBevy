//! Makes the city file for an old machine out of the city export: `convert <export folder> <out.oca> [downtown]`.
//!
//! The export's walls are thousands of small boxes, one for every window reveal. Here a building is its roofs, each
//! let down to the ground as one upright box, with a texture that says how the wall looked.

mod extras;
mod letters;
mod stand;

use glam::Vec2;
use oc_amiga_render::{city::*, gl::LIGHTS, models};
use oc_city::{
    collide::World,
    export::{BoxRow, City, Tile},
    graph,
};
use oc_sky::{roads::Roads, signals, signs};
use oc_water::water::{bottom, still};
use std::{collections::HashMap, error::Error, path::Path};

/// The part of the city that is taken, in metres.
struct Part {
    area: R4,
    tiles: std::ops::Range<i32>,
}
/// All of it. The tree's bounds reach 1016 m to all sides.
const WHOLE: Part = Part { area: [-1013.0, -1013.0, 1013.0, 1013.0], tiles: -9..9 };
/// The towers and the streets around the place the game begins.
const DOWNTOWN: Part = Part { area: [-48.0, -48.0, 528.0, 528.0], tiles: 0..3 };

type Rgb = [f32; 3];
type R4 = [f32; 4];

fn hex(c: u32) -> Rgb {
    [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]
}
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn scale(a: Rgb, t: f32) -> Rgb {
    a.map(|c| c * t)
}
fn overlap(a: &R4, b: &R4) -> bool {
    a[0] < b[2] - 0.01 && b[0] < a[2] - 0.01 && a[1] < b[3] - 0.01 && b[1] < a[3] - 0.01
}
fn round(v: f32) -> i32 {
    (v * 16.0).round() as i32
}

/// A small repeatable random number.
struct Dice(u32);
impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}

#[derive(Clone, Default)]
struct Material {
    rgb: Rgb,
    /// Seen through a texture, so all 64 texels are needed.
    textured: bool,
    glows: bool,
    /// Its 64 texels are these colours: the letters of all signs.
    inks: Vec<Rgb>,
}
#[derive(Default)]
struct Materials(Vec<Material>);
impl Materials {
    fn get(&mut self, rgb: Rgb, textured: bool) -> u8 {
        let near = |m: &Material| !m.glows && m.inks.is_empty() && (0..3).all(|i| (m.rgb[i] - rgb[i]).abs() < 7.0);
        let i = self.0.iter().position(near).unwrap_or_else(|| {
            self.0.push(Material { rgb, textured, ..Default::default() });
            self.0.len() - 1
        });
        self.0[i].textured |= textured;
        i as u8
    }
    /// The colour that is there already and most like this one, if it is like enough: 256 colours have to do for all.
    fn like(&self, colour: u32) -> u32 {
        let want = hex(colour);
        let off = |m: &&Material| (0..3).map(|i| (m.rgb[i] - want[i]).powi(2)).sum::<f32>();
        let plain = self.0.iter().filter(|m| !m.glows && m.inks.is_empty());
        match plain.min_by(|a, b| off(a).total_cmp(&off(b))) {
            Some(m) if off(&m) < 45.0 * 45.0 => m.rgb.iter().fold(0, |c, v| c << 8 | v.round().clamp(0.0, 255.0) as u32),
            _ => colour,
        }
    }
}

#[derive(Clone, Debug)]
struct Block {
    rect: R4,
    y0: f32,
    y1: f32,
    wall: u8,
    roof: u8,
    texture: u8,
    shop: u8,
    faces: u8,
    sign: Option<stand::Whole>,
}
#[derive(Clone, Debug)]
struct Thing {
    rect: R4,
    blocks: Vec<Block>,
    far: f32,
}

const PUNCHED: u8 = 0;
const CURTAIN: u8 = 1;
const RIBBON: u8 = 2;
const SHOPS: u8 = 3;
const BLANK: u8 = 4;
const LEAVES: u8 = 5;
const TEXTURES: u8 = 6;
const BAY: f32 = 3.6;
const STOREY: f32 = 3.1;

/// One texture as `[glass, darkness]`, both 0..1. Row 0 is the foot of the wall.
fn texture(which: u8) -> Vec<[f32; 2]> {
    let mut dice = Dice(which as u32 * 7919 + 17);
    // Four bays by four storeys; each window has its own glass.
    let panes: Vec<f32> = (0..64).map(|_| dice.roll()).collect();
    let mut out = Vec::with_capacity(128 * 128);
    for y in 0..128 {
        for x in 0..128 {
            let (bay, floor) = (x / 32, y / 32);
            let (a, b) = ((x % 32) as f32 / 32.0, (y % 32) as f32 / 32.0);
            let pane = panes[bay + 8 * floor];
            // At night a third of the windows is lit.
            let glow = if pane > 0.68 { 0.95 } else { pane * 0.9 };
            let grain = (dice.roll() - 0.5) * 0.12;
            out.push(match which {
                PUNCHED => {
                    let inside = (0.28..0.72).contains(&a) && (0.29..0.78).contains(&b);
                    let frame = inside && ((a - 0.5).abs() < 0.018 || b < 0.33);
                    let sill = (0.22..0.29).contains(&b) && (0.24..0.76).contains(&a);
                    let head = (0.78..0.82).contains(&b) && (0.28..0.72).contains(&a);
                    if frame {
                        [0.0, 0.1]
                    } else if inside {
                        [1.0, glow]
                    } else {
                        [
                            0.0,
                            if sill {
                                0.0
                            } else if head {
                                0.75
                            } else {
                                0.24 + grain
                            },
                        ]
                    }
                }
                CURTAIN => {
                    let half = (a * 2.0).fract();
                    let mullion = half < 0.09;
                    let spandrel = b < 0.2;
                    if mullion {
                        [0.0, 0.35]
                    } else if spandrel {
                        [0.55, 0.5]
                    } else {
                        [1.0, (glow + if a < 0.5 { 0.0 } else { 0.03 }).min(1.0)]
                    }
                }
                RIBBON => {
                    let band = (0.34..0.8).contains(&b);
                    if band && (a * 3.0).fract() > 0.07 {
                        [1.0, glow]
                    } else {
                        [
                            0.0,
                            if band {
                                0.5
                            } else if b > 0.95 {
                                0.55
                            } else {
                                0.18 + grain
                            },
                        ]
                    }
                }
                SHOPS => {
                    // One storey over the whole height, two bays to a shop.
                    let (v, u) = (y as f32 / 128.0, (x % 64) as f32 / 64.0);
                    let door = (0.42..0.58).contains(&u);
                    if v > 0.8 {
                        [0.0, if v > 0.96 { 0.1 } else { 0.7 }]
                    } else if v < 0.1 && !door {
                        [0.0, 0.6]
                    } else if !(0.06..0.94).contains(&u) || (u - 0.42).abs() < 0.015 || (u - 0.58).abs() < 0.015 {
                        [0.0, 0.3]
                    } else {
                        [1.0, if x >= 64 { 0.95 } else { 0.5 }]
                    }
                }
                BLANK => [0.0, if x % 64 < 1 || y % 64 < 1 { 0.6 } else { 0.22 + grain * 0.8 }],
                _ => {
                    // Clumps of leaves: smooth noise in three sizes that repeats at the edges, darker towards the foot.
                    let noise = |cells: usize, salt: usize| {
                        let at = |i: usize, j: usize| panes[(i % cells * 7 + j % cells * 13 + salt) % 64];
                        let (u, v) = (x * cells, y * cells);
                        let ease = |t: usize| {
                            let t = (t % 128) as f32 / 128.0;
                            t * t * (3.0 - 2.0 * t)
                        };
                        let (i, j, s, t) = (u / 128, v / 128, ease(u), ease(v));
                        let low = at(i, j) + (at(i + 1, j) - at(i, j)) * s;
                        low + (at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * s - low) * t
                    };
                    let leaf = 0.45 * noise(5, 0) + 0.35 * noise(11, 5) + 0.2 * noise(23, 9);
                    [0.0, ((leaf - 0.28) * 1.5 + grain * 2.0).clamp(0.0, 1.0)]
                }
            });
        }
    }
    out
}

/// 128 by 128 and its five halvings, each averaged from the one before.
fn halvings(mut t: Vec<[f32; 2]>) -> Vec<u8> {
    let mut out = Vec::with_capacity(TEXTURE_BYTES);
    let mut size = 128;
    for _ in 0..MIP_AT.len() {
        out.extend(t.iter().map(|[g, d]| (g * 7.0).round() as u8 * 8 + (d * 7.0).round() as u8));
        size /= 2;
        t = (0..size * size)
            .map(|i| {
                let (x, y, w) = (i % size * 2, i / size * 2, size * 2);
                let four = [t[y * w + x], t[y * w + x + 1], t[(y + 1) * w + x], t[(y + 1) * w + x + 1]];
                std::array::from_fn(|k| four.iter().map(|f| f[k]).sum::<f32>() / 4.0)
            })
            .collect();
    }
    out
}

const DAY_HAZE: Rgb = [188.0, 203.0, 216.0];
const NIGHT_HAZE: Rgb = [44.0, 48.0, 76.0];
fn sky(night: bool, i: usize) -> Rgb {
    let t = (i as f32 / 31.0).powf(0.6);
    if night { mix(NIGHT_HAZE, [6.0, 8.0, 22.0], t) } else { mix(DAY_HAZE, [70.0, 122.0, 188.0], t) }
}

/// The colour of a texel of a material in one light at one distance.
fn shade(m: &Material, night: bool, light: usize, haze: usize, texel: usize) -> Rgb {
    if let Some(&ink) = m.inks.get(texel) {
        // Signs are lit at night.
        let c = scale(ink, if night { 0.8 } else { 0.35 + 0.65 * LIGHTS[light] as f32 / 256.0 });
        return hazy(c, night, haze);
    }
    let (glass, dark) = ((texel / 8) as f32 / 7.0, (texel % 8) as f32 / 7.0);
    let sun = LIGHTS[light] as f32 / 256.0;
    let mut wall = scale(m.rgb, 1.0 - 0.72 * dark);
    let mut pane = mix([38.0, 52.0, 64.0], [118.0, 148.0, 170.0], (dark * 0.8).min(0.7));
    if night {
        wall = if m.glows { m.rgb } else { [wall[0] * 0.32, wall[1] * 0.35, wall[2] * 0.48].map(|c| c * (0.6 + 0.4 * sun) + 3.0) };
        pane = if dark > 0.8 { [250.0, 205.0, 128.0] } else { [20.0, 25.0, 42.0] };
    } else {
        // Shadow is a little blue.
        wall = if m.glows { m.rgb } else { [wall[0] * sun, wall[1] * (sun * 0.97 + 0.03), wall[2] * (sun * 0.9 + 0.1)] };
        pane = scale(pane, 0.55 + 0.45 * sun);
    }
    hazy(mix(wall, pane, glass), night, haze)
}
fn hazy(c: Rgb, night: bool, haze: usize) -> Rgb {
    // The last step hides what stops being drawn there, whatever a step's depth is.
    let far = [0.0, 0.05, 0.12, 0.21, 0.33, 0.47, 0.64, 0.84][haze];
    mix(c, if night { NIGHT_HAZE } else { DAY_HAZE }, far)
}

/// So many colours for all of `wanted`, by k-means; black and white are always there.
fn palette(wanted: &HashMap<[u8; 3], f32>, count: usize) -> Vec<Rgb> {
    let mut all: Vec<(Rgb, f32)> = wanted.iter().map(|(c, w)| (c.map(f32::from), w.sqrt())).collect();
    all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.partial_cmp(&b.0).unwrap()));
    let mut centres: Vec<Rgb> = vec![[0.0; 3], [255.0; 3]];
    // Start with the colours farthest from those already chosen, so rare ones get a place too.
    let mut away: Vec<f32> = all.iter().map(|(c, _)| centres.iter().map(|p| distance(*c, *p)).fold(f32::MAX, f32::min)).collect();
    while centres.len() < count {
        let next = (0..all.len()).max_by(|&a, &b| (away[a] * all[a].1).total_cmp(&(away[b] * all[b].1))).unwrap();
        centres.push(all[next].0);
        for (a, (c, _)) in away.iter_mut().zip(&all) {
            *a = a.min(distance(*c, all[next].0));
        }
    }
    for _ in 0..12 {
        let mut sums = vec![([0.0f32; 3], 0.0f32); count];
        for (c, w) in &all {
            let s = &mut sums[nearest(&centres, *c)];
            s.0 = std::array::from_fn(|i| s.0[i] + c[i] * w);
            s.1 += w;
        }
        for (i, (s, w)) in sums.iter().enumerate().skip(2) {
            if *w > 0.0 {
                centres[i] = scale(*s, 1.0 / w);
            }
        }
    }
    centres
}
fn distance(a: Rgb, b: Rgb) -> f32 {
    let d: Rgb = std::array::from_fn(|i| a[i] - b[i]);
    3.0 * d[0] * d[0] + 4.0 * d[1] * d[1] + 2.0 * d[2] * d[2]
}
fn nearest(palette: &[Rgb], c: Rgb) -> usize {
    (0..palette.len()).min_by(|&a, &b| distance(palette[a], c).total_cmp(&distance(palette[b], c))).unwrap()
}

/// What is left of `from` once `taken` is cut out.
fn subtract(from: Vec<R4>, taken: &R4) -> Vec<R4> {
    from.into_iter()
        .flat_map(|r| {
            if !overlap(&r, taken) {
                return vec![r];
            }
            let (z0, z1) = (r[1].max(taken[1]), r[3].min(taken[3]));
            vec![[r[0], r[1], r[2], z0], [r[0], z1, r[2], r[3]], [r[0], z0, taken[0], z1], [taken[2], z0, r[2], z1]]
        })
        .filter(|r| r[2] - r[0] > 0.8 && r[3] - r[1] > 0.8)
        .collect()
}

/// A box's outline from above; turned boxes only by quarter circles.
fn outline(b: &BoxRow) -> Option<R4> {
    let quarter = b.yaw / std::f32::consts::FRAC_PI_2;
    if (quarter - quarter.round()).abs() > 0.02 || b.pitch.abs() > 0.02 {
        return None;
    }
    let (w, d) = if quarter.round() as i32 % 2 == 0 { (b.size[0], b.size[2]) } else { (b.size[2], b.size[0]) };
    Some([b.centre[0] - w / 2.0, b.centre[2] - d / 2.0, b.centre[0] + w / 2.0, b.centre[2] + d / 2.0])
}

fn is_glass(c: u32) -> bool {
    let [r, g, b] = hex(c);
    b > r + 14.0 && g > r + 8.0 && r < 110.0 || c == 0x2B2826
}

fn buildings(tiles: &[&Tile], materials: &mut Materials) -> Vec<Thing> {
    let boxes: Vec<(R4, &BoxRow)> =
        tiles.iter().flat_map(|t| &t.boxes).filter(|b| b.flags & 2 == 0).filter_map(|b| Some((outline(b)?, b))).collect();
    let mut roofs: Vec<(R4, f32, u32)> = boxes
        .iter()
        .filter(|(r, b)| {
            let (w, d) = (r[2] - r[0], r[3] - r[1]);
            w > 3.0 && d > 3.0 && w * d >= 30.0 && b.centre[1] + b.size[1] / 2.0 > 2.4
        })
        .map(|(r, b)| (r.map(|v| (v * 16.0).round() / 16.0), b.centre[1] + b.size[1] / 2.0, b.colour))
        .collect();
    roofs.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.partial_cmp(&b.0).unwrap()));
    // The highest roof gets its ground first; lower ones keep what is left of theirs.
    let mut pieces: Vec<(R4, f32, u32, R4)> = Vec::new();
    for (rect, top, colour) in roofs {
        let mut left = vec![rect];
        for p in &pieces {
            left = subtract(left, &p.0);
        }
        // A ledge that runs round a taller part is not worth its faces.
        let whole = (rect[2] - rect[0]) * (rect[3] - rect[1]);
        let area: f32 = left.iter().map(|r| (r[2] - r[0]) * (r[3] - r[1])).sum();
        if area > 0.12 * whole {
            left.retain(|r| r[2] - r[0] > 1.6 && r[3] - r[1] > 1.6);
            pieces.extend(left.into_iter().map(|r| (r, top, colour, rect)));
        }
    }
    let mut out: Vec<Thing> = Vec::new();
    for &(rect, top, roof, whole) in &pieces {
        // What stands along the edge says what the wall is made of.
        let (mut glass, mut all) = (0.0f32, 0.0f32);
        let mut colours: HashMap<u32, f32> = HashMap::new();
        for (r, b) in &boxes {
            if r[2] < whole[0] - 0.8 || r[0] > whole[2] + 0.8 || r[3] < whole[1] - 0.8 || r[1] > whole[3] + 0.8 || b.centre[1] > top + 0.2 {
                continue;
            }
            let thin = (r[2] - r[0]).min(r[3] - r[1]);
            let edge = r[0] < whole[0] + 0.8 || r[2] > whole[2] - 0.8 || r[1] < whole[1] + 0.8 || r[3] > whole[3] - 0.8;
            if thin > 1.0 || !edge {
                continue;
            }
            let area = (r[2] - r[0]).max(r[3] - r[1]) * b.size[1];
            all += area;
            if is_glass(b.colour) { glass += area } else { *colours.entry(b.colour).or_default() += area }
        }
        let colour = colours.iter().max_by(|a, b| a.1.total_cmp(b.1).then(a.0.cmp(b.0))).map_or(0xA9A69D, |c| *c.0);
        let share = if all > 0.0 { glass / all } else { 0.0 };
        let small = top < 4.0 || (rect[2] - rect[0]).min(rect[3] - rect[1]) < 2.5;
        let texture = if small || share < 0.04 {
            BLANK
        } else if share > 0.5 {
            CURTAIN
        } else if share > 0.3 || top > 45.0 {
            RIBBON
        } else {
            PUNCHED
        };
        let dull = |c: Rgb| mix(c, [128.0; 3], 0.08);
        out.push(Thing {
            rect,
            far: 1000.0,
            blocks: vec![Block {
                rect,
                y0: 0.0,
                y1: top,
                wall: materials.get(dull(hex(colour)), true),
                roof: materials.get(dull(hex(roof)), false),
                texture,
                shop: if texture == BLANK || top < 7.0 { NONE } else { SHOPS },
                faces: WEST | EAST | NORTH | SOUTH | TOP,
                sign: None,
            }],
        });
    }
    // A side against a wall as high as itself is never seen.
    let copy = out.clone();
    for t in &mut out {
        let (r, top) = (t.rect, t.blocks[0].y1);
        for (bit, across, along) in [(WEST, 0, 1), (EAST, 2, 1), (NORTH, 1, 0), (SOUTH, 3, 0)] {
            let mut covered: Vec<[f32; 2]> = copy
                .iter()
                .filter(|o| o.blocks[0].y1 >= top - 0.05 && (o.rect[(across + 2) % 4] - r[across]).abs() < 0.07)
                .map(|o| [o.rect[along], o.rect[along + 2]])
                .collect();
            covered.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let mut at = r[along];
            for c in covered {
                if c[0] <= at + 0.1 {
                    at = at.max(c[1]);
                }
            }
            if at >= r[along + 2] - 0.1 {
                t.blocks[0].faces &= !bit;
            }
        }
    }
    out
}

/// Trees, lamps and signals that touch nothing placed before them.
fn street(area: &R4, tiles: &[&Tile], things: &mut Vec<Thing>, materials: &mut Materials) {
    let bark = materials.get([92.0, 72.0, 54.0], false);
    let steel = materials.get([74.0, 80.0, 84.0], false);
    let sides = WEST | EAST | NORTH | SOUTH;
    let square = |x: f32, z: f32, half: f32| [x - half, z - half, x + half, z + half].map(|v| (v * 16.0).round() / 16.0);
    let mut try_add = |t: Thing| {
        let inside = t.rect[0] > area[0] && t.rect[1] > area[1] && t.rect[2] < area[2] && t.rect[3] < area[3];
        let fits = !things.iter().any(|o| overlap(&o.rect, &t.rect));
        if inside && fits {
            things.push(t);
        }
        !inside || fits
    };
    let greens = [0x4f6b38, 0x5a7440, 0x5f7f3c];
    let city = tiles.iter().flat_map(|t| &t.trees).map(|t| (Vec2::new(t.x, t.z), 0.0, t.scale.clamp(0.6, 1.6), t.crown, [0.14, 2.2, 5.9]));
    // The wetland's trees stand in the water, with thick trunks and low crowns.
    let marsh = oc_wilds::plants::MANGROVES.iter();
    let marsh = marsh.map(|t| (Vec2::new(t.foot.x, t.foot.z), t.foot.y, t.size, greens[t.seed.rem_euclid(2) as usize], [0.25, 1.7, 4.3]));
    let palms = oc_wilds::places::PLACES.iter().flat_map(|p| &p.shape.bricks).filter(|b| extras::palm(b));
    let palms = palms.map(|b| (Vec2::new(b.at.x, b.at.z), b.at.y - b.size.y / 2.0, 1.0, greens[2], [0.17, b.size.y, b.size.y + 0.9]));
    for (at, foot, s, crown, [thick, low, top]) in city.chain(marsh).chain(palms) {
        let leaf = materials.get(mix(hex(crown), [84.0, 118.0, 62.0], 0.35), true);
        let block = |half: f32, y: [f32; 2], wall: u8, texture: u8, faces: u8| Block {
            rect: square(at.x, at.y, half * s),
            y0: foot + y[0] * s,
            y1: foot + y[1] * s,
            wall,
            roof: wall,
            texture,
            shop: NONE,
            faces,
            sign: None,
        };
        let neck = low + (top - low) * 0.6;
        let mut tree = |wide: f32| {
            try_add(Thing {
                rect: square(at.x, at.y, wide * s),
                far: 260.0,
                blocks: vec![
                    block(thick, [0.0, low], bark, NONE, sides),
                    // Under the flat crown of a palm one looks up.
                    block(wide, [low, neck], leaf, LEAVES, if top - low < 1.0 { sides | TOP | BOTTOM } else { sides | TOP }),
                    block(wide * 0.65, [neck, top], leaf, LEAVES, sides | TOP),
                ],
            })
        };
        // Close to something else its crown is narrower. The game has its trunk in the way all the same.
        let _ = tree(1.7) || tree(1.1) || tree(0.6) || tree(0.3) || tree(0.15);
    }
    let post = |x: f32, z: f32, high: f32, head: u8, far: f32| {
        let block = |half: f32, y0: f32, y1: f32, wall: u8, faces: u8| Block {
            rect: square(x, z, half),
            y0,
            y1,
            wall,
            roof: wall,
            texture: NONE,
            shop: NONE,
            faces,
            sign: None,
        };
        Thing {
            rect: square(x, z, 0.25),
            far,
            blocks: vec![block(0.0625, 0.0, high, steel, sides), block(0.25, high, high + 0.4, head, sides | TOP)],
        }
    };
    for l in tiles.iter().flat_map(|t| &t.lamps) {
        let _ = try_add(post(l.x, l.z, l.bulb[1].clamp(3.0, 9.0), models::WHITE_LAMP, 130.0));
    }
}

#[derive(Default)]
struct Tree {
    nodes: Vec<Vec<u8>>,
    leaves: Vec<u16>,
    things: Vec<Thing>,
    depth: usize,
}
impl Tree {
    /// Splits until every part holds one thing; what a split goes through is cut in two.
    fn part(&mut self, mut things: Vec<Thing>, region: R4, depth: usize) -> i16 {
        self.depth = self.depth.max(depth);
        if things.len() <= 1 {
            self.leaves.push(things.pop().map_or(NO_OBJECT, |t| {
                self.things.push(t);
                (self.things.len() - 1) as u16
            }));
            return !((self.leaves.len() - 1) as i16);
        }
        let mut best = (i32::MAX, 0.0, 0);
        for along in 0..2 {
            for at in things.iter().flat_map(|t| [t.rect[along], t.rect[along + 2]]) {
                let lo = things.iter().filter(|t| t.rect[along + 2] <= at).count() as i32;
                let hi = things.iter().filter(|t| t.rect[along] >= at).count() as i32;
                let cut = things.len() as i32 - lo - hi;
                if lo + cut > 0 && hi + cut > 0 && (lo > 0 || hi > 0) && (lo + cut < things.len() as i32 || hi + cut < things.len() as i32)
                {
                    best = best.min_by_key3((lo - hi).abs() + 12 * cut, at, along);
                }
            }
        }
        let (_, at, along) = best;
        let (mut lo, mut hi) = (Vec::new(), Vec::new());
        for t in things {
            if t.rect[along + 2] <= at {
                lo.push(t);
            } else if t.rect[along] >= at {
                hi.push(t);
            } else {
                let half = |keep: usize, hidden: u8| {
                    let mut h = t.clone();
                    h.rect[(along + keep) % 4] = at;
                    h.blocks.retain(|b| if keep == 2 { b.rect[along] < at } else { b.rect[along + 2] > at });
                    for b in &mut h.blocks {
                        if b.rect[along] < at && b.rect[along + 2] > at {
                            b.rect[(along + keep) % 4] = at;
                            b.faces &= !hidden;
                        }
                    }
                    h
                };
                lo.push(half(2, if along == 0 { EAST } else { SOUTH }));
                hi.push(half(0, if along == 0 { WEST } else { NORTH }));
            }
        }
        let top = lo.iter().chain(&hi).flat_map(|t| &t.blocks).map(|b| b.y1).fold(6.0, f32::max);
        let here = self.nodes.len();
        self.nodes.push(Vec::new());
        let (mut a, mut b) = (region, region);
        a[along + 2] = at;
        b[along] = at;
        let children = [self.part(lo, a, depth + 1), self.part(hi, b, depth + 1)];
        let n = &mut self.nodes[here];
        put(n, round(at));
        put(n, along as i32);
        children.into_iter().for_each(|c| put(n, c as i32));
        // The whole region and not only what stands in it, because cars and people walk about in there.
        n.extend(
            [
                ((region[0] - 3.0) / 8.0).floor(),
                ((region[1] - 3.0) / 8.0).floor(),
                ((region[2] + 3.0) / 8.0).ceil(),
                ((region[3] + 3.0) / 8.0).ceil(),
            ]
            .map(|v| v as i8 as u8),
        );
        put(n, round(top));
        here as i16
    }
}
trait MinBy {
    fn min_by_key3(self, cost: i32, at: f32, along: usize) -> Self;
}
impl MinBy for (i32, f32, usize) {
    fn min_by_key3(self, cost: i32, at: f32, along: usize) -> Self {
        if cost < self.0 { (cost, at, along) } else { self }
    }
}

fn put(out: &mut Vec<u8>, v: i32) {
    out.extend((v as i16).to_be_bytes());
}
fn put_rect(out: &mut Vec<u8>, r: &R4) {
    r.iter().for_each(|&v| put(out, round(v)));
}

struct Layer {
    far: i32,
    rects: Vec<Painted>,
}
/// A rectangle, its material and how far below the streets it lies, in eighths of a metre.
type Painted = (R4, u8, u8);

/// The bay, its beach and the lake, in strips of eight metres; the game's own rule says where they are.
fn water(area: &R4, materials: &mut Materials) -> Vec<Painted> {
    const STEP: f32 = 8.0;
    let [sea, sand] = [[58.0, 104.0, 128.0], [206.0, 190.0, 150.0]].map(|c| materials.get(c, false));
    let mut out: Vec<Painted> = Vec::new();
    let cells = |a: f32, b: f32| ((b - a) / STEP) as i32;
    for j in 0..cells(area[1], area[3]) {
        let z = area[1] + j as f32 * STEP;
        let mut row: Vec<Painted> = Vec::new();
        for i in 0..cells(area[0], area[2]) {
            let x = area[0] + i as f32 * STEP;
            let p = glam::Vec2::new(x + STEP / 2.0, z + STEP / 2.0);
            let Some(level) = still(p) else { continue };
            let (kind, low) = if bottom(p) < level { (sea, level) } else { (sand, bottom(p)) };
            let low = (-low * 8.0).round().clamp(0.0, 255.0) as u8;
            match row.last_mut() {
                Some(l) if l.1 == kind && l.2 == low && l.0[2] == x => l.0[2] = x + STEP,
                _ => row.push(([x, z, x + STEP, z + STEP], kind, low)),
            }
        }
        for r in row {
            match out.iter_mut().find(|o| o.1 == r.1 && o.2 == r.2 && o.0[3] == z && o.0[0] == r.0[0] && o.0[2] == r.0[2]) {
                Some(above) => above.0[3] = z + STEP,
                None => out.push(r),
            }
        }
    }
    out
}

/// The ground from the top layer down, in cells so that far paint is skipped.
fn ground(area: &R4, tiles: &[&Tile], paint: Vec<(R4, u8)>, materials: &mut Materials) -> Vec<Layer> {
    let size = |r: &R4| (r[2] - r[0]) * (r[3] - r[1]);
    let clip = |r: R4, to: &R4| [r[0].max(to[0]), r[1].max(to[1]), r[2].min(to[2]), r[3].min(to[3])];
    let mut layers: Vec<Vec<Painted>> = vec![Vec::new(); 6];
    // Of what the game paints, the smaller lies on the larger.
    layers[0].extend(paint.into_iter().map(|(r, m)| (r, m, 0)));
    layers[0].sort_by(|a, b| size(&a.0).total_cmp(&size(&b.0)));
    for f in tiles.iter().flat_map(|t| &t.flats) {
        let r = [f.x - f.width / 2.0, f.z - f.depth / 2.0, f.x + f.width / 2.0, f.z + f.depth / 2.0];
        layers[f.kind.min(2) as usize].push((r, materials.get(hex(f.colour), false), 0));
    }
    let slab = [[143.0, 141.0, 134.0], [158.0, 156.0, 149.0], [104.0, 134.0, 78.0]].map(|c| materials.get(c, false));
    for s in tiles.iter().flat_map(|t| &t.slabs) {
        layers[3].push(([s.x0, s.z0, s.x1, s.z1], slab[s.kind.min(2) as usize], 0));
    }
    // Smaller slabs lie on larger ones.
    layers[3].sort_by(|a, b| size(&a.0).total_cmp(&size(&b.0)));
    let road = [66.0, 70.0, 74.0, 78.0, 84.0].map(|c| materials.get([c, c + 1.0, c + 4.0], false));
    for r in tiles.iter().flat_map(|t| &t.roads) {
        layers[4].push(([r.x0, r.z0, r.x1, r.z1], road[r.kind.min(4) as usize], 0));
    }
    layers[5] = water(area, materials);
    let mut out = Vec::new();
    for (i, layer) in layers.into_iter().enumerate() {
        let (cell, far) = [(72.0, 120), (72.0, 420), (72.0, 420), (192.0, 1200), (192.0, 1200), (384.0, 1200)][i];
        let mut cells: std::collections::BTreeMap<(i32, i32), Vec<Painted>> = Default::default();
        for (r, m, low) in layer {
            let r = clip(r, area);
            let at = |v: f32| (v / cell).floor() as i32;
            // Cut at the cells' edges, so that what lies on each other stays together and in its order.
            for (x, z) in (at(r[0])..=at(r[2])).flat_map(|x| (at(r[1])..=at(r[3])).map(move |z| (x, z))) {
                let [x0, z0] = [x, z].map(|k| k as f32 * cell);
                let r = clip(r, &[x0, z0, x0 + cell, z0 + cell]);
                if r[2] - r[0] > 0.05 && r[3] - r[1] > 0.05 {
                    cells.entry((x, z)).or_default().push((r, m, low));
                }
            }
        }
        out.extend(cells.into_values().map(|rects| Layer { far, rects }));
    }
    out
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    let (folder, file, Part { area, tiles }) = match &args[..] {
        [_, folder, file] => (folder, file, WHOLE),
        [_, folder, file, part] if part == "downtown" => (folder, file, DOWNTOWN),
        _ => return Err("convert <export folder> <out.oca> [downtown]".into()),
    };
    let city = City::read(Path::new(folder))?;
    let tiles: Vec<&Tile> = city
        .tiles
        .iter()
        .filter(|t| t.key.split_once('_').is_some_and(|(x, z)| [x, z].iter().all(|k| k.parse().is_ok_and(|k| tiles.contains(&k)))))
        .collect();
    println!(
        "{} tiles, {} boxes, begins at {:?} looking {}",
        tiles.len(),
        tiles.iter().map(|t| t.boxes.len()).sum::<usize>(),
        city.spawn,
        city.spawn_yaw
    );

    let mut materials = Materials::default();
    // The order `models` expects.
    for (rgb, glows) in [
        ([44.0, 58.0, 70.0], false),
        ([30.0, 30.0, 33.0], false),
        ([255.0, 244.0, 208.0], true),
        ([214.0, 40.0, 30.0], true),
        ([204.0, 158.0, 128.0], false),
        ([50.0, 56.0, 82.0], false),
        ([58.0, 42.0, 32.0], false),
        ([255.0, 146.0, 38.0], true),
        ([255.0, 236.0, 168.0], true),
        ([126.0, 128.0, 132.0], false),
        ([48.0, 46.0, 46.0], false),
        ([172.0, 156.0, 128.0], false),
    ] {
        materials.0.push(Material { rgb, glows, ..Default::default() });
    }
    let letter = materials.0.len();
    assert_eq!(letter, models::LETTERS as usize);
    materials.0.push(Material { rgb: [128.0; 3], inks: vec![[0.0; 3]; 64], ..Default::default() });
    materials.0.push(Material { rgb: [60.0, 226.0, 110.0], glows: true, ..Default::default() });
    let paints: Vec<u8> =
        [[200, 38, 34], [34, 78, 150], [232, 232, 228], [34, 36, 40], [168, 172, 176], [226, 174, 40], [36, 108, 78], [122, 40, 60]]
            .map(|c| materials.get(c.map(|c: i32| c as f32), false))
            .to_vec();
    let shirts: Vec<u8> = [[212, 92, 48], [70, 128, 188], [226, 220, 200], [96, 140, 72], [150, 70, 130], [64, 66, 72]]
        .map(|c| materials.get(c.map(|c: i32| c as f32), false))
        .to_vec();

    let things = buildings(&tiles, &mut materials);
    let houses = things.len();
    for t in things.iter().filter(|t| t.blocks[0].y1 > 30.0) {
        println!("  tall: {:?} {:.0} m", t.rect.map(|v| v as i32), t.blocks[0].y1);
    }
    // The game's own rules say where signs, gates and piers are.
    let world = World::from_city(&city);
    let roads = Roads::read(Path::new(folder))?;
    let lights = signals::layout(&city, &roads);
    let outlines: Vec<R4> = things.iter().map(|t| t.rect).collect();
    let (rooms, floor) = extras::rooms(&world, &outlines);
    println!("{rooms} pieces of buildings can be walked into, {floor:.0} m2 in all");
    let mut extra = extras::extras(&tiles, &world, &lights, &outlines, &mut materials);
    let boards = signs::read(include_str!("../../../assets/sky/signs.json"))?;
    let signs = signs::build(&city, &world, &roads, &boards, &lights);
    let mut letters = letters::letters(&signs, &things, &area, &mut materials);
    materials.0[letter].inks = std::mem::take(&mut letters.inks);
    let steel = materials.get([84.0, 88.0, 92.0], false);
    for s in &signs.solids {
        let (c, h) = (s.centre, s.half);
        if h.x < 0.3 && h.z < 0.3 {
            let far = if h.x > 0.1 { 260.0 } else { 90.0 };
            let half = h.x.max(0.0625);
            let rect = [c.x - half, c.z - half, c.x + half, c.z + half];
            extra.adds.push(stand::Add { rect, y: [c.y - h.y, c.y + h.y], material: steel, sign: None, faces: stand::ALL, far });
        }
    }
    extra.adds.extend(std::mem::take(&mut letters.adds));
    extra.adds.retain(|a| a.rect[0] > area[0] && a.rect[1] > area[1] && a.rect[2] < area[2] && a.rect[3] < area[3]);
    let before = extra.adds.len();
    let mut things = stand::stand(things, extra.adds);
    println!("{houses} pieces of buildings and {before} boxes that stand about make {} things", things.len());
    let stood = things.len();
    street(&area, &tiles, &mut things, &mut materials);
    println!("{} trees and lamps", things.len() - stood);
    let layers = ground(&area, &tiles, extra.paint, &mut materials);
    let base = materials.get([112.0, 116.0, 106.0], false);

    let mut movers: Vec<(f32, f32, f32, u8, u8)> = Vec::new();
    let mut dice = Dice(20_261_222);
    let inside = |x: f32, z: f32, by: f32| x > area[0] + by && z > area[1] + by && x < area[2] - by && z < area[3] - by;
    let free = |movers: &[(f32, f32, f32, u8, u8)], things: &[Thing], x: f32, z: f32, room: f32| {
        inside(x, z, 6.0)
            && !movers.iter().any(|m| (m.0 - x).hypot(m.1 - z) < room)
            && !things.iter().any(|t| overlap(&t.rect, &[x - 0.4, z - 0.4, x + 0.4, z + 0.4]))
    };
    let car = |dice: &mut Dice| {
        (if dice.roll() < 0.16 { models::VAN } else { models::CAR }, paints[(dice.roll() * paints.len() as f32) as usize])
    };
    for lane in graph::read_lanes(Path::new(folder))? {
        let mut next = 6.0 + dice.roll() * 60.0;
        for w in lane.path.windows(2) {
            let (a, d) = (w[0], w[1] - w[0]);
            let long = d.length();
            while next < long {
                let p = a + d * (next / long);
                if free(&movers, &things, p.x, p.y, 7.5) {
                    let (kind, paint) = car(&mut dice);
                    movers.push((p.x, p.y, d.x.atan2(d.y), kind, paint));
                }
                next += 34.0 + dice.roll() * 40.0;
            }
            next -= long;
        }
    }
    let driving = movers.len();
    for p in &city.parking {
        let (dx, dz) = (p.to[0] - p.from[0], p.to[1] - p.from[1]);
        let mut at = 3.0;
        while at < p.length - 3.0 {
            let (x, z) = (p.from[0] + dx * at / p.length, p.from[1] + dz * at / p.length);
            if dice.roll() < 0.4 && free(&movers, &things, x, z, 3.4) {
                let (kind, paint) = car(&mut dice);
                movers.push((x, z, dx.atan2(dz), kind, paint));
            }
            at += 6.5;
        }
    }
    let parked = movers.len() - driving;
    for l in tiles.iter().flat_map(|t| &t.lamps) {
        for _ in 0..2 {
            let (x, z) = (l.x + (dice.roll() - 0.5) * 3.0, l.z + (dice.roll() - 0.5) * 14.0);
            if dice.roll() < 0.7 && free(&movers, &things, x, z, 1.3) {
                let facing = (dice.roll() * 4.0).floor() * std::f32::consts::FRAC_PI_2;
                movers.push((x, z, facing, models::PERSON, shirts[(dice.roll() * shirts.len() as f32) as usize]));
            }
        }
    }
    println!("{driving} cars driving, {parked} parked, {} people", movers.len() - driving - parked);

    let mut tree = Tree::default();
    tree.part(things, area, 1);
    let solids: usize = tree.things.iter().map(|t| t.blocks.len()).sum();
    println!(
        "tree: {} nodes, {} leaves, {} things after cutting, {} deep; {solids} boxes, {} materials",
        tree.nodes.len(),
        tree.leaves.len(),
        tree.things.len(),
        tree.depth,
        materials.0.len()
    );
    if tree.depth > 60 || materials.0.len() > 250 {
        return Err("too deep a tree or too many materials".into());
    }

    let mut textures: Vec<Vec<u8>> = (0..TEXTURES).map(|t| halvings(texture(t))).collect();
    let mut used = [false; 64];
    textures.iter().flatten().for_each(|&t| used[t as usize] = true);

    textures.extend(letters.sheets);
    // A board may have been cut; every piece shows its own part of the picture.
    let mut places: Vec<Sign> = Vec::new();
    let mut place = |b: &Block, whole: &stand::Whole| {
        let s = letters.signs[whole.picture as usize];
        let long = if whole.rect[2] - whole.rect[0] > whole.rect[3] - whole.rect[1] { 0 } else { 1 };
        let part = |a: f32, b: f32, from: f32, to: f32, first: u8, all: u8| {
            let at = |v: f32| ((v - from) / (to - from) * all as f32).round() as u8;
            (first + at(a).min(all - 1), (at(b) - at(a)).max(1))
        };
        let (from, to) = (whole.rect[long], whole.rect[long + 2]);
        // Seen from the east or the north the letters run the other way.
        let turned = b.shop & (WEST | SOUTH) == 0;
        let ends = if turned { [from + to - b.rect[long + 2], from + to - b.rect[long]] } else { [b.rect[long], b.rect[long + 2]] };
        let (u, width) = part(ends[0], ends[1], from, to, s.u, s.width);
        let (v, height) = part(b.y0, b.y1, whole.y[0], whole.y[1], s.v, s.height);
        let s = Sign { texture: s.texture + TEXTURES, u, v, width, height };
        let same = |o: &Sign| (o.texture, o.u, o.v, o.width, o.height) == (s.texture, u, v, width, height);
        places.iter().position(same).unwrap_or_else(|| {
            places.push(s);
            places.len() - 1
        }) as u16
    };
    let numbers: Vec<u16> = tree.things.iter().flat_map(|t| &t.blocks).map(|b| b.sign.as_ref().map_or(0, |w| place(b, w))).collect();

    let mut out = b"OCA2".to_vec();
    let grounds: usize = layers.iter().map(|l| l.rects.len()).sum();
    for n in [
        materials.0.len(),
        textures.len(),
        solids,
        tree.things.len(),
        tree.leaves.len(),
        tree.nodes.len(),
        grounds,
        layers.len(),
        movers.len(),
        places.len(),
    ] {
        out.extend(u16::try_from(n)?.to_be_bytes());
    }
    for night in [false, true] {
        let mut wanted: HashMap<[u8; 3], f32> = HashMap::new();
        let whole = |c: Rgb| c.map(|c| c.round().clamp(0.0, 255.0) as u8);
        for i in 0..32 {
            *wanted.entry(whole(sky(night, i))).or_default() += 60.0;
        }
        for m in &materials.0 {
            for (light, haze, texel) in (0..2048).map(|i| (i / 512, i / 64 % 8, i % 64)) {
                if texel == 0 || m.textured && used[texel] || !m.inks.is_empty() {
                    *wanted.entry(whole(shade(m, night, light, haze, texel))).or_default() += if texel == 0 { 60.0 } else { 1.0 };
                }
            }
        }
        let colours = palette(&wanted, 256);
        out.extend(colours.iter().flat_map(|c| whole(*c)));
        out.extend((0..32).map(|i| nearest(&colours, sky(night, i)) as u8));
        // West, east, north, south, top. The sun stands in the south-west; the moon is weaker on all sides alike.
        out.extend(if night { [1, 2, 3, 1, 0] } else { [0, 3, 2, 1, 0] });
        out.push(base);
        for m in &materials.0 {
            let c = shade(m, night, 0, 0, 0);
            out.extend(whole(c));
        }
        for m in &materials.0 {
            out.extend((0..2048).map(|i| {
                let (light, haze, texel) = (i / 512, i / 64 % 8, i % 64);
                nearest(&colours, shade(m, night, light, haze, texel)) as u8
            }));
        }
    }
    for (i, t) in textures.iter().enumerate() {
        let (wide, high) = match i as u8 {
            SHOPS => (BAY * 4.0, 4.2),
            LEAVES => (6.0, 6.0),
            BLANK => (12.0, 12.0),
            _ => (BAY * 4.0, STOREY * 4.0),
        };
        for metres in [wide, high] {
            out.extend(((65536.0 / metres) as u32).to_be_bytes());
        }
        out.extend(t);
    }
    for (b, number) in tree.things.iter().flat_map(|t| &t.blocks).zip(numbers) {
        put_rect(&mut out, &b.rect);
        put(&mut out, round(b.y0));
        put(&mut out, round(b.y1));
        let [high, low] = number.to_be_bytes();
        out.extend([b.wall, if b.sign.is_some() { high } else { b.roof }, b.texture, b.shop, b.faces, low]);
    }
    let mut first = 0;
    for t in &tree.things {
        put_rect(&mut out, &t.rect);
        put(&mut out, first);
        out.extend([t.blocks.len() as u8, (t.far / 4.0).min(255.0) as u8]);
        first += t.blocks.len() as i32;
    }
    tree.leaves.iter().for_each(|l| out.extend(l.to_be_bytes()));
    tree.nodes.iter().for_each(|n| out.extend(n));
    layers.iter().flat_map(|l| &l.rects).for_each(|(r, m, low)| {
        put_rect(&mut out, r);
        out.extend([*m, *low]);
    });
    let mut first = 0u16;
    for l in &layers {
        let r = l.rects.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, (r, _, _)| {
            [a[0].min(r[0]), a[1].min(r[1]), a[2].max(r[2]), a[3].max(r[3])]
        });
        put_rect(&mut out, &r);
        out.extend(first.to_be_bytes());
        out.extend((l.rects.len() as u16).to_be_bytes());
        put(&mut out, l.far);
        first += l.rects.len() as u16;
    }
    for (x, z, yaw, kind, material) in &movers {
        put(&mut out, round(*x));
        put(&mut out, round(*z));
        out.extend(((yaw / std::f32::consts::TAU * 65536.0).round() as i32 as u16).to_be_bytes());
        out.extend([*kind, *material]);
    }
    places.iter().for_each(|s| out.extend([s.texture, s.u, s.v, s.width, s.height, 0]));
    oc_amiga_render::city::City::read(&out).map_err(|e| format!("the file does not read back: {e:?}"))?;
    println!("{grounds} rectangles of ground in {} groups; {} KB in all", layers.len(), out.len() / 1024);
    if let Some(folder) = Path::new(file).parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(file, out)?;
    Ok(())
}
