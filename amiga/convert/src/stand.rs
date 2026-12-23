//! Puts what stands about (gates, piers, signs, hideouts) among the buildings. The renderer wants boxes that never overlap in plan
//! except in one stack, so whatever touches is cut along a grid into columns, and columns alike become one again.

use crate::{Block, R4, Thing, overlap};
use oc_amiga_render::city::{BOTTOM, EAST, NONE, NORTH, SIGN, SOUTH, TOP, WEST};
use std::collections::HashMap;

/// A box along the axes. Where two overlap the later one is seen.
#[derive(Clone, Debug)]
pub struct Add {
    pub rect: R4,
    pub y: [f32; 2],
    pub material: u8,
    /// Which picture is on it, and on which sides.
    pub sign: Option<(u16, u8)>,
    /// The sides that are drawn, [`ALL`] or some of them.
    pub faces: u8,
    /// Drawn this far, in metres.
    pub far: f32,
}
pub const ALL: u8 = WEST | EAST | NORTH | SOUTH | TOP | BOTTOM;

/// The whole of a lettered board, from which a piece may be cut.
#[derive(Clone, Copy, Debug)]
pub struct Whole {
    pub picture: u16,
    pub rect: R4,
    pub y: [f32; 2],
}

fn snap(v: f32) -> i32 {
    (v * 16.0).round() as i32
}
fn metres(v: i32) -> f32 {
    v as f32 / 16.0
}

struct Part {
    /// x0, z0, x1, z1 and y0, y1 in sixteenths of a metre.
    at: [i32; 4],
    y: [i32; 2],
    block: Block,
    far: f32,
    faces: u8,
    /// Parts of one kind may grow together. Buildings and signs are alone in theirs.
    kind: usize,
    built: bool,
}
type Column = Vec<(i32, i32, usize)>;

pub fn stand(things: Vec<Thing>, adds: Vec<Add>) -> Vec<Thing> {
    // Which belong together: everything that overlaps in plan.
    let count = things.len() + adds.len();
    let rects: Vec<R4> = things
        .iter()
        .map(|t| t.rect)
        .chain(adds.iter().map(|a| {
            let [x0, z0, x1, z1] = a.rect.map(snap);
            [x0, z0, x1.max(x0 + 1), z1.max(z0 + 1)].map(metres)
        }))
        .collect();
    let mut of: Vec<usize> = (0..count).collect();
    fn head(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    for i in things.len()..count {
        for j in 0..i {
            if overlap(&rects[i], &rects[j]) {
                let (a, b) = (head(&mut of, i), head(&mut of, j));
                of[a.max(b)] = a.min(b);
            }
        }
    }
    let mut groups: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for i in 0..count {
        let h = head(&mut of, i);
        groups.entry(h).or_default().push(i);
    }
    let mut out = Vec::new();
    for group in groups.into_values() {
        if let [one] = group[..]
            && one < things.len()
        {
            out.push(things[one].clone());
            continue;
        }
        let mut parts: Vec<Part> = Vec::new();
        for i in group {
            if let Some(t) = things.get(i) {
                for b in &t.blocks {
                    let y = [snap(b.y0), snap(b.y1)];
                    parts.push(Part { at: b.rect.map(snap), y, block: b.clone(), far: t.far, faces: ALL, kind: parts.len(), built: true });
                }
                continue;
            }
            let a = &adds[i - things.len()];
            let y = [snap(a.y[0]), snap(a.y[1]).max(snap(a.y[0]) + 1)];
            let sign = a.sign.map(|(picture, _)| Whole { picture, rect: rects[i], y: y.map(metres) });
            let block = Block {
                rect: rects[i],
                y0: metres(y[0]),
                y1: metres(y[1]),
                wall: a.material,
                roof: a.material,
                texture: if sign.is_some() { SIGN } else { NONE },
                shop: a.sign.map_or(NONE, |s| s.1),
                faces: 0,
                sign,
            };
            let same = |p: &Part| !p.built && p.block.sign.is_none() && p.block.wall == a.material && p.far == a.far && p.faces == a.faces;
            let kind = parts.iter().position(same).filter(|_| sign.is_none()).unwrap_or(parts.len());
            parts.push(Part { at: rects[i].map(snap), y, block, far: a.far, faces: a.faces, kind, built: false });
        }
        cut(&parts, &mut out);
    }
    out
}

fn cut(parts: &[Part], out: &mut Vec<Thing>) {
    let edges = |lo: usize| {
        let mut e: Vec<i32> = parts.iter().flat_map(|p| [p.at[lo], p.at[lo + 2]]).collect();
        e.sort_unstable();
        e.dedup();
        e
    };
    let (xs, zs) = (edges(0), edges(1));
    let (nx, nz) = (xs.len() - 1, zs.len() - 1);
    // Every cell's stack; equal stacks have the same number, and 0 is nothing at all.
    let mut columns: Vec<Column> = vec![Vec::new()];
    let mut known: HashMap<Column, usize> = [(Vec::new(), 0)].into();
    let mut cells = vec![0usize; nx * nz];
    for (j, i) in (0..nz).flat_map(|j| (0..nx).map(move |i| (j, i))) {
        let here: Vec<usize> = (0..parts.len())
            .filter(|&p| {
                let [x0, z0, x1, z1] = parts[p].at;
                x0 <= xs[i] && x1 >= xs[i + 1] && z0 <= zs[j] && z1 >= zs[j + 1]
            })
            .collect();
        let mut ys: Vec<i32> = here.iter().flat_map(|&p| parts[p].y).collect();
        ys.sort_unstable();
        ys.dedup();
        let mut column: Column = Vec::new();
        for w in ys.windows(2) {
            let Some(&top) = here.iter().rev().find(|&&p| parts[p].y[0] <= w[0] && parts[p].y[1] >= w[1]) else { continue };
            let kind = parts[top].kind;
            match column.last_mut() {
                Some(l) if l.1 == w[0] && l.2 == kind => l.1 = w[1],
                _ => column.push((w[0], w[1], kind)),
            }
        }
        let next = columns.len();
        cells[j * nx + i] = *known.entry(column.clone()).or_insert_with(|| {
            columns.push(column);
            next
        });
    }
    let hides = |cell: Option<usize>, y0: i32, y1: i32| {
        let Some(cell) = cell else { return false };
        let mut at = y0;
        for &(a, b, _) in &columns[cells[cell]] {
            if a <= at {
                at = at.max(b);
            }
        }
        at >= y1
    };
    let mut done = vec![false; cells.len()];
    for (j, i) in (0..nz).flat_map(|j| (0..nx).map(move |i| (j, i))) {
        let id = cells[j * nx + i];
        if id == 0 || done[j * nx + i] {
            continue;
        }
        let fits = |done: &[bool], x: usize, z: usize| cells[z * nx + x] == id && !done[z * nx + x];
        let mut i1 = i + 1;
        while i1 < nx && fits(&done, i1, j) {
            i1 += 1;
        }
        let mut j1 = j + 1;
        while j1 < nz && (i..i1).all(|x| fits(&done, x, j1)) {
            j1 += 1;
        }
        for z in j..j1 {
            done[z * nx + i..z * nx + i1].fill(true);
        }
        let at = [xs[i], zs[j], xs[i1], zs[j1]];
        let rect = at.map(metres);
        let mut far = 0.0f32;
        let column = &columns[id];
        let mut blocks: Vec<Block> = Vec::new();
        for (n, &(y0, y1, kind)) in column.iter().enumerate() {
            let p = &parts[kind];
            far = far.max(p.far);
            let mut faces = 0;
            let side = |bit: u8, edge: usize, mut beside: Box<dyn Iterator<Item = Option<usize>> + '_>| {
                // What a building hid behind its neighbour stays hidden.
                let hidden = p.built && p.block.faces & bit == 0 && at[edge] == p.at[edge];
                if hidden || beside.all(|c| hides(c, y0, y1)) { 0 } else { bit }
            };
            faces |= side(WEST, 0, Box::new((j..j1).map(|z| i.checked_sub(1).map(|x| z * nx + x))));
            faces |= side(EAST, 2, Box::new((j..j1).map(|z| (i1 < nx).then_some(z * nx + i1))));
            faces |= side(NORTH, 1, Box::new((i..i1).map(|x| j.checked_sub(1).map(|z| z * nx + x))));
            faces |= side(SOUTH, 3, Box::new((i..i1).map(|x| (j1 < nz).then_some(j1 * nx + x))));
            if column.get(n + 1).is_none_or(|above| above.0 > y1) {
                faces |= TOP;
            }
            if y0 > 4 && (n == 0 || column[n - 1].1 < y0) {
                faces |= BOTTOM;
            }
            faces &= p.faces;
            if faces != 0 {
                blocks.push(Block { rect, y0: metres(y0), y1: metres(y1), faces, ..p.block.clone() });
            }
        }
        if !blocks.is_empty() {
            out.push(Thing { rect, blocks, far });
        }
    }
}
