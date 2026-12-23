//! The game's signs: their pictures packed into textures of 128 by 128 texels that share 64 colours, and the boards they are on.

use crate::{Materials, R4, Rgb, Thing, overlap, palette, stand::{ALL, Add}};
use oc_amiga_render::city::{EAST, NORTH, SOUTH, Sign, WEST};
use oc_sky::{mesh::code, signs::Signs};
use std::collections::HashMap;

const EDGE: usize = 128;
/// No picture is larger than this, so that a dozen fit into one texture.
const LARGEST: (usize, usize) = (124, 60);
/// What is cut out of a sign shows the post's grey.
const METAL: Rgb = [107.0, 112.0, 116.0];

struct Picture {
    w: usize,
    h: usize,
    /// From the foot up.
    dots: Vec<Rgb>,
}

pub struct Letters {
    /// The 64 colours.
    pub inks: Vec<Rgb>,
    /// Six sizes of each texture, as indices into `inks`.
    pub sheets: Vec<Vec<u8>>,
    /// Where each picture lies.
    pub signs: Vec<Sign>,
    pub adds: Vec<Add>,
}

fn shrink(p: Picture) -> Picture {
    let by = (LARGEST.0 as f32 / p.w as f32).min(LARGEST.1 as f32 / p.h as f32).min(1.0);
    let (w, h) = ((p.w as f32 * by).round().max(1.0) as usize, (p.h as f32 * by).round().max(1.0) as usize);
    let mut dots = Vec::with_capacity(w * h);
    for (y, x) in (0..h).flat_map(|y| (0..w).map(move |x| (y, x))) {
        // Every new dot is the mean of what it covers.
        let span = |i: usize, new: usize, old: usize| {
            let (a, b) = (i as f32 * old as f32 / new as f32, (i + 1) as f32 * old as f32 / new as f32);
            (a.floor() as usize..(b.ceil() as usize).min(old)).map(move |k| (k, (b.min(k as f32 + 1.0) - a.max(k as f32)).max(0.0)))
        };
        let (mut sum, mut all) = ([0.0; 3], 0.0);
        for (j, v) in span(y, h, p.h) {
            for (i, u) in span(x, w, p.w) {
                let c = p.dots[j * p.w + i];
                sum = std::array::from_fn(|k| sum[k] + c[k] * u * v);
                all += u * v;
            }
        }
        dots.push(sum.map(|s: f32| s / all));
    }
    Picture { w, h, dots }
}

/// Moves a board out of the walls it would be in: ours are not quite where the city's are.
fn out_of_walls(rect: &mut R4, y: [f32; 2], side: u8, houses: &[Thing]) -> bool {
    for _ in 0..4 {
        let inside = |t: &&Thing| overlap(&t.rect, rect) && t.blocks.iter().any(|b| b.y0 < y[1] && b.y1 > y[0]);
        let Some(wall) = houses.iter().find(inside).map(|t| t.rect) else { return true };
        let (axis, by) = match side {
            WEST => (0, wall[0] - rect[2]),
            EAST => (0, wall[2] - rect[0]),
            NORTH => (1, wall[1] - rect[3]),
            _ => (1, wall[3] - rect[1]),
        };
        if by.abs() > 3.0 {
            return false;
        }
        rect[axis] += by;
        rect[axis + 2] += by;
    }
    false
}

pub fn letters(signs: &Signs, houses: &[Thing], area: &R4, materials: &mut Materials) -> Letters {
    let steel = materials.get([84.0, 88.0, 92.0], false);
    let atlas = &signs.atlas;
    let (wide, high) = (atlas.width as usize, atlas.height as usize);
    let mut pictures: Vec<Picture> = Vec::new();
    let mut known: HashMap<[usize; 4], u16> = HashMap::new();
    let mut boards: Vec<(R4, [f32; 2], u16, u8)> = Vec::new();
    let (mut turned, mut walled) = (0, 0);
    for shape in signs.patches.0.values() {
        for q in shape.index.chunks(6) {
            let first = q[0] as usize;
            let n = shape.normal[first];
            let kind = shape.colour[first][3];
            // The bare back of a traffic sign has another `extra`; our boards are plain behind anyway.
            if kind != code::SIGN && (kind != code::CUT || n[3] != 0) || shape.colour[first][..3] != [255; 3] {
                continue;
            }
            let corner = |i: usize| shape.at[first + i];
            let (low, up) = (corner(0), corner(2));
            let uv = [shape.uv[first], shape.uv[first + 2]];
            let place = [
                (uv[0][0] * wide as f32).round() as usize,
                (uv[1][1] * high as f32).round() as usize,
                (uv[1][0] * wide as f32).round() as usize,
                (uv[0][1] * high as f32).round() as usize,
            ];
            if place[2] <= place[0] || place[3] <= place[1] {
                continue;
            }
            // Turned boards are set straight, to the side they face most.
            let (nx, nz) = (n[0] as i32, n[2] as i32);
            let side = match (nx.abs() > nz.abs(), nx > 0, nz > 0) {
                (true, true, _) => EAST,
                (true, false, _) => WEST,
                (false, _, true) => SOUTH,
                _ => NORTH,
            };
            turned += (nx.abs().min(nz.abs()) > 4) as usize;
            let middle: [f32; 3] = std::array::from_fn(|i| (low[i] + up[i]) / 2.0);
            let half = (up[0] - low[0]).hypot(up[2] - low[2]) / 2.0;
            const DEEP: f32 = 1.0 / 16.0;
            let snap = |v: f32| (v * 16.0).round() / 16.0;
            let mut rect = if side & (EAST | WEST) != 0 {
                let x = snap(middle[0] - DEEP / 2.0);
                [x, middle[2] - half, x + DEEP, middle[2] + half]
            } else {
                let z = snap(middle[2] - DEEP / 2.0);
                [middle[0] - half, z, middle[0] + half, z + DEEP]
            };
            let y = [low[1], up[1]];
            let inside = rect[0] > area[0] && rect[1] > area[1] && rect[2] < area[2] && rect[3] < area[3];
            if !inside {
                continue;
            }
            if !out_of_walls(&mut rect, y, side, houses) {
                walled += 1;
                continue;
            }
            let picture = *known.entry(place).or_insert_with(|| {
                let [x0, y0, x1, y1] = place;
                let dots = (y0..y1).rev().flat_map(|y| (x0..x1).map(move |x| (y * wide + x) * 4));
                let dots = dots
                    .map(|i| {
                        let p = &atlas.levels[0][i..i + 4];
                        let solid = p[3] as f32 / 255.0;
                        std::array::from_fn(|k| METAL[k] + (p[k] as f32 - METAL[k]) * solid)
                    })
                    .collect();
                pictures.push(shrink(Picture { w: x1 - x0, h: y1 - y0, dots }));
                pictures.len() as u16 - 1
            });
            // A street name hangs back to back.
            let near = |a: &R4| a.iter().zip(&rect).all(|(a, b)| (a - b).abs() < 0.1);
            match boards.iter_mut().find(|b| b.2 == picture && b.3 != side && near(&b.0) && (b.1[0] - y[0]).abs() < 0.05) {
                Some(b) => b.3 |= side,
                None => boards.push((rect, y, picture, side)),
            }
        }
    }

    // One palette for all of them.
    let mut wanted: HashMap<[u8; 3], f32> = HashMap::new();
    for c in pictures.iter().flat_map(|p| &p.dots) {
        *wanted.entry(c.map(|v| (v / 4.0).round() as u8 * 4)).or_default() += 1.0;
    }
    let inks = palette(&wanted, 64);
    // Shelves of pictures, highest first, each with a rim of its own edge.
    let mut order: Vec<usize> = (0..pictures.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(pictures[i].h), i));
    let mut places = vec![Sign { texture: 0, u: 0, v: 0, width: 0, height: 0 }; pictures.len()];
    let mut sheets: Vec<Vec<Rgb>> = Vec::new();
    let mut shelves: Vec<[usize; 4]> = Vec::new();
    let mut used: Vec<usize> = Vec::new();
    for i in order {
        let p = &pictures[i];
        let (w, h) = (p.w + 2, p.h + 2);
        // A shelf is a sheet, its foot, its height and how far it is full.
        let shelf = shelves.iter().position(|s| s[2] >= h && s[3] + w <= EDGE).unwrap_or_else(|| {
            let sheet = used.iter().position(|u| u + h <= EDGE).unwrap_or_else(|| {
                used.push(0);
                sheets.push(vec![METAL; EDGE * EDGE]);
                used.len() - 1
            });
            shelves.push([sheet, used[sheet], h, 0]);
            used[sheet] += h;
            shelves.len() - 1
        });
        let [sheet, foot, _, left] = shelves[shelf];
        shelves[shelf][3] += w;
        for (y, x) in (0..h).flat_map(|y| (0..w).map(move |x| (y, x))) {
            let from = y.saturating_sub(1).min(p.h - 1) * p.w + x.saturating_sub(1).min(p.w - 1);
            sheets[sheet][(foot + y) * EDGE + left + x] = p.dots[from];
        }
        places[i] = Sign { texture: sheet as u8, u: left as u8 + 1, v: foot as u8 + 1, width: p.w as u8, height: p.h as u8 };
    }
    let sheets: Vec<Vec<u8>> = sheets
        .into_iter()
        .map(|mut t| {
            let (mut out, mut size) = (Vec::new(), EDGE);
            loop {
                out.extend(t.iter().map(|c| crate::nearest(&inks, *c) as u8));
                if size == 4 {
                    return out;
                }
                size /= 2;
                t = (0..size * size)
                    .map(|i| {
                        let (x, y, w) = (i % size * 2, i / size * 2, size * 2);
                        let four = [t[y * w + x], t[y * w + x + 1], t[(y + 1) * w + x], t[(y + 1) * w + x + 1]];
                        std::array::from_fn(|k| four.iter().map(|f| f[k]).sum::<f32>() / 4.0)
                    })
                    .collect();
            }
        })
        .collect();
    println!(
        "{} signs with {} pictures on {} textures; {turned} set straight, {walled} left out inside walls",
        boards.len(),
        pictures.len(),
        sheets.len()
    );
    let adds = boards
        .into_iter()
        .map(|(rect, y, picture, sides)| {
            let large = (rect[2] - rect[0]).max(rect[3] - rect[1]);
            Add { rect, y, material: steel, sign: Some((picture, sides)), faces: ALL, far: (60.0 + 34.0 * large).clamp(90.0, 400.0) }
        })
        .collect();
    Letters { inks, sheets, signs: places, adds }
}
