//! Turns the export into meshes: 64 m chunks in two levels of detail, the ground, and the baked ground light.
//! All of it runs on background threads while the window is already up.

use crate::{
    collide::{self, EDGE, Obb, QUAY},
    export::{BoxRow, CURB, City, HIDDEN, Rect, SLAB_MEDIAN, SOLID, Tile, Tree},
    look::*,
};
use bevy::{
    asset::RenderAssetUsages,
    camera::primitives::Aabb,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use oc_city::outland;
use oc_sky::signs::is_glass;
use oc_water::water::without_lake;
use std::collections::HashMap;

pub const CHUNK: f32 = 64.0;

const ROAD: u32 = 0x3b3e41;
pub(crate) const PAVEMENT: u32 = 0xb7b1a2;
const KERB: u32 = 0xa29d90;
const MEDIAN: u32 = 0x9a958a;
const GROUND: u32 = 0x6f705f;
const GRASS: u32 = 0x6f8a52;
const STEEL: u32 = 0x4a5054;
/// What the export lays on the ground as low boxes: lawns, dark yards, pale yards and drives.
const LAWN: u32 = 0x6f8f54;
const YARD: u32 = 0x3a4044;
const DRIVES: [u32; 2] = [0xb3ae9f, 0xb7b3a8];
/// The worn lots of the harbour quarter, and how wide the pavement round a block is.
const LOT: u32 = 0x85827a;
const RIM: f32 = 4.0;
/// The slab of a whole block, in the export's `kind`.
const SLAB_BLOCK: u8 = 0;

/// The far and the near mesh of each chunk of a tile.
pub type Parts = HashMap<(i32, i32), [Builder; 2]>;

pub struct Chunk {
    pub centre: Vec2,
    pub mesh: Mesh,
    pub bounds: Aabb,
    /// Small things that are only drawn close by.
    pub detail: bool,
    /// Crowns only: `Some(false)` are the leaves, drawn in every season but the winter; `Some(true)` the bare crowns, drawn in winter only.
    /// In between the two are dithered into each other, see `winter` in assets/sky/retro.wesl.
    pub winter: Option<bool>,
    pub triangles: usize,
}

fn dark(hex: u32, by: f32) -> [u8; 3] {
    rgb(hex).map(|v| (v as f32 * by) as u8)
}

/// Glass colours the export uses for panes and glass fronts.
pub(crate) fn is_pane(colour: u32) -> bool {
    matches!(colour, 0x41575f | 0x4a6f7c | 0x3f6275 | 0x3d5568 | 0x26343b)
}

/// The paint of a box's sides and top.
pub(crate) fn box_paint(b: &BoxRow, tile: &Tile) -> (Paint, Paint) {
    let c = b.centre.map(|v| (v * 4.0).round() as i32);
    let r = chance(c[0], c[1], c[2]);
    let facade = tile.facades.get(b.facade.max(0) as usize).filter(|_| b.facade >= 0);
    let (w, h, d) = (b.size[0], b.size[1], b.size[2]);
    if is_pane(b.colour) {
        // A big glass front is drawn as rooms; a single pane is one room.
        if h > 2.9 && w.max(d) > 6.0 {
            let p = Paint::new(b.colour, Layer::Curtain).code(CURTAIN);
            return (p, Paint::new(b.colour, Layer::Membrane));
        }
        let code = if h.min(w.max(d)) < 0.6 || r > 0.36 {
            DARK_GLASS
        } else if r > 0.27 {
            LIT_COOL
        } else {
            LIT_WARM
        };
        let p = Paint::new(b.colour, Layer::Glass).code(code);
        return (p, p);
    }
    let Some(f) = facade else {
        let layer = if b.pitch != 0.0 && w.min(d) > 1.5 {
            Layer::RoofTile
        } else if w.max(d) > 3.0 && h > 0.6 {
            Layer::Stucco
        } else {
            Layer::Plain
        };
        let top = if h < 0.7 && w.min(d) > 2.0 && b.pitch == 0.0 { low_top(b) } else { Paint::new(b.colour, layer) };
        return (Paint::new(b.colour, layer), top);
    };
    let layer = match f.layer.as_str() {
        "stucco" => Layer::Stucco,
        "block" => Layer::Block,
        "membrane" => Layer::Membrane,
        // Hedges, and fences of boards or sheets: what `oc_city::fill` stands on bare ground.
        "leaf" => Layer::Leaf,
        "boards" => Layer::Boards,
        _ => Layer::Concrete,
    };
    let side = Paint::new(b.colour, layer);
    let big = w.min(d) > 3.0;
    let top = match f.roof.as_deref() {
        Some("roof-tile") if big || b.pitch != 0.0 => Paint::new(0xa8623f, Layer::RoofTile),
        _ if big => Paint { colour: dark(b.colour, 0.72), ..Paint::new(0, Layer::Membrane) },
        _ => side,
    };
    (side, top)
}

/// A wide low box is a roof, or it lies on the ground as a lawn or a yard.
fn low_top(b: &BoxRow) -> Paint {
    match b.colour {
        _ if b.centre[1] > 1.0 => Paint::new(b.colour, Layer::Membrane),
        LAWN => Paint::new(GRASS, Layer::Grass),
        YARD => Paint::new(b.colour, Layer::Asphalt),
        c if DRIVES.contains(&c) => Paint::new(c, Layer::Pavement),
        c => Paint::new(c, Layer::Membrane),
    }
}

/// The ground inside a block, behind its pavement: gardens go on in the suburb, the harbour quarter has old lots, and the two
/// quarters in the south are paved from street to street.
fn inside(slab: &Rect) -> Paint {
    match (slab.x0 > 0.0, slab.z1 < 0.0) {
        (true, true) => Paint::new(GRASS, Layer::Grass),
        (false, true) => Paint::new(LOT, Layer::Asphalt),
        _ => Paint::new(PAVEMENT, Layer::Pavement),
    }
}

/// Seen from across the district, or only from the street in front of it?
fn is_big(size: [f32; 3]) -> bool {
    let mut s = size;
    s.sort_by(f32::total_cmp);
    s[1] >= 1.2 || s[2] >= 7.0 && s[1] >= 0.25
}

fn add_box(out: &mut Builder, b: &BoxRow, tile: &Tile, hidden: u8) {
    let (side, top) = box_paint(b, tile);
    let axes = Mat3::from_quat(Quat::from_rotation_y(b.yaw) * Quat::from_rotation_x(b.pitch));
    let (c, half) = (Vec3::from(b.centre), Vec3::from(b.size) / 2.0);
    // A box that stands on the ground needs no bottom.
    let faces = if b.pitch == 0.0 && c.y - half.y < CURB + 0.05 { 0x37 } else { 0x3f };
    out.cuboid(c, half, axes, faces & !hidden, side, top);
}

/// A quick hash for the small integer keys of [`hidden_faces`]: a tile has a few hundred thousand faces, and the default hash is
/// the slow part of that pass.
#[derive(Default)]
struct MixHasher(u64);

/// The map's hasher, see [`MixHasher`].
type Mix = std::hash::BuildHasherDefault<MixHasher>;

impl MixHasher {
    fn add(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl std::hash::Hasher for MixHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.add(*b as u64);
        }
    }
    fn write_u32(&mut self, v: u32) {
        self.add(v as u64);
    }
    fn write_i32(&mut self, v: i32) {
        self.add(v as u32 as u64);
    }
    fn write_usize(&mut self, v: usize) {
        self.add(v as u64);
    }
}

/// Bits of the faces of a box in its own frame: +x, -x, +y, -y, +z and -z, as `Builder::cuboid` counts them.
const PLUS_BIT: [u8; 3] = [1, 4, 16];
const MINUS_BIT: [u8; 3] = [2, 8, 32];
/// Planes closer than this are the same plane, and neighbours are looked up in buckets this wide.
const PLANE_EPS: f32 = 0.002;
const PLANE_BUCKET: f32 = 0.05;
/// Neighbours are looked up in cells this wide, on the plane of a face.
const COVER_CELL: f32 = 16.0;

/// The faces of each box that neighbours hide. A face lies in the plane of a neighbour's opposite face, and that face covers it
/// completely: the two boxes abut, both sides of the face are solid, and nobody can see it. Only a drawn box hides a face, as
/// an undrawn one (a collider, a glass pane, a painted door) leaves its neighbour's face visible. A face that is only partly
/// covered stays whole, so no hole can open in a wall.
fn hidden_faces(boxes: &[&BoxRow]) -> Vec<u8> {
    // Each box in its own frame: the frame of its turn, the centre and the half size.
    let frames: Vec<((u32, u32), Vec3, Vec3)> = boxes
        .iter()
        .map(|b| {
            let axes = Mat3::from_quat(Quat::from_rotation_y(b.yaw) * Quat::from_rotation_x(b.pitch));
            ((b.yaw.to_bits(), b.pitch.to_bits()), axes.transpose() * Vec3::from(b.centre), Vec3::from(b.size) / 2.0)
        })
        .collect();
    // The faces of every box by turn, axis, side, bucket of plane and the cells of its rectangle. A neighbour that covers a face
    // has its own rectangle over the face's centre, so a face is only compared with the faces in the cell of its centre.
    let bucket = |p: f32| (p / PLANE_BUCKET).floor() as i32;
    let cell = |v: f32| (v / COVER_CELL).floor() as i32;
    let plane = |at: Vec3, half: Vec3, a: usize, side: usize| if side == 0 { at[a] - half[a] } else { at[a] + half[a] };
    type Key = ((u32, u32), usize, usize, i32, i32, i32);
    // Each key leads to the first of its faces, and each face to the next one with the same key: one list, no allocation per key.
    const NONE: u32 = u32::MAX;
    let mut heads: HashMap<Key, u32, Mix> = HashMap::default();
    let mut links: Vec<(u32, usize)> = Vec::new();
    for (i, (turn, at, half)) in frames.iter().enumerate() {
        for a in 0..3 {
            let (b, c) = ((a + 1) % 3, (a + 2) % 3);
            let (lb, hb) = (at[b] - half[b] - PLANE_EPS, at[b] + half[b] + PLANE_EPS);
            let (lc, hc) = (at[c] - half[c] - PLANE_EPS, at[c] + half[c] + PLANE_EPS);
            for side in 0..2 {
                let k = bucket(plane(*at, *half, a, side));
                for cb in cell(lb)..=cell(hb) {
                    for cc in cell(lc)..=cell(hc) {
                        let head = heads.entry((*turn, a, side, k, cb, cc)).or_insert(NONE);
                        links.push((*head, i));
                        *head = links.len() as u32 - 1;
                    }
                }
            }
        }
    }
    let mut hidden = vec![0u8; boxes.len()];
    for (i, (turn, at, half)) in frames.iter().enumerate() {
        for a in 0..3 {
            let (b, c) = ((a + 1) % 3, (a + 2) % 3);
            let (cb, cc) = (cell(at[b]), cell(at[c]));
            for side in 0..2 {
                let p = plane(*at, *half, a, side);
                // The neighbour's face that meets this one is on the other side of the plane.
                let other = 1 - side;
                let k = bucket(p);
                let covered = (k - 1..=k + 1).any(|k| {
                    let mut link = heads.get(&(*turn, a, other, k, cb, cc)).copied().unwrap_or(NONE);
                    while link != NONE {
                        let (next, j) = links[link as usize];
                        let (_, oat, ohalf) = frames[j];
                        if j != i
                            && (plane(oat, ohalf, a, other) - p).abs() < PLANE_EPS
                            && [b, c].into_iter().all(|c| {
                                oat[c] - ohalf[c] <= at[c] - half[c] + PLANE_EPS && oat[c] + ohalf[c] >= at[c] + half[c] - PLANE_EPS
                            })
                        {
                            return true;
                        }
                        link = next;
                    }
                    false
                });
                if covered {
                    hidden[i] |= if side == 1 { PLUS_BIT[a] } else { MINUS_BIT[a] };
                }
            }
        }
    }
    hidden
}

/// A tree in three parts: its trunk in `big`, its leaves of summer in `summer`, and its bare crown of winter in `winter` (limbs and twig
/// cards). Palms are all in `big`. Deterministic from the tree's place, so a tree looks the same each time it is built.
fn add_tree(big: &mut Builder, summer: &mut Builder, winter: &mut Builder, t: &Tree) {
    let height = 4.5 * t.scale;
    let foot = Vec3::new(t.x, 0.1, t.z);
    let r = |k: i32| chance((t.x * 8.0) as i32, (t.z * 8.0) as i32, k);
    let bark = Paint::new(0x5c4a3a, Layer::Bark);
    // One tree in four is a cherry: its leaves turn white and pink in spring, see the shader.
    let code = if r(31) < 0.25 { CHERRY } else { CROWN };
    let leaf = |k: f32| Paint { colour: dark(t.crown, 1.15 * k), ..Paint::new(0, Layer::Leaf).code(code) };
    let trunk = 0.09 + 0.05 * t.scale;
    if is_palm(t) {
        return add_palm(big, t, foot, height, bark);
    }
    big.trunk(foot, trunk * 1.25, trunk * 0.8, height * 0.45, 5, bark);
    bare_crown(winter, t, foot, height, trunk);
    if t.species == 1 {
        // A slim, stepped crown.
        for (k, (y, w)) in [(0.24, 0.17), (0.46, 0.14), (0.68, 0.10)].into_iter().enumerate() {
            let at = foot + Vec3::Y * height * y;
            let bright = 0.86 + 0.12 * k as f32;
            let rings = [[0.0, height * w, 0.72 * bright], [height * 0.32, height * w * 0.35, 1.12 * bright]];
            summer.leaves(at, t.yaw + k as f32, None, &rings, leaf);
        }
        return;
    }
    // A round crown: two or three clumps, each a low lantern of three rings.
    for k in 0..3 {
        let a = t.yaw + k as f32 * 2.2;
        let off = if k == 0 { 0.0 } else { height * 0.15 };
        let w = height * if k == 0 { 0.25 } else { 0.17 + 0.03 * r(k) };
        let mid = foot + Vec3::new(a.sin() * off, height * (0.66 + 0.07 * (k as f32 - 1.0) * r(k + 5)), a.cos() * off);
        let shade = 0.88 + 0.16 * r(k + 9);
        let low = mid - Vec3::Y * w * 0.85;
        // Dark below, where no light comes through the leaves.
        let rings = [[0.0, 0.45, 0.62], [0.6, 1.0, 0.86], [1.2, 0.82, 1.04], [1.7, 0.25, 1.14]].map(|[y, r, k]| [y * w, r * w, k * shade]);
        summer.leaves(low, a, Some(w * 0.85), &rings, leaf);
    }
}

/// The bare crown of a tree in winter: five limbs that rise from the trunk and lean out, each with two thinner ones, and six crossed cards of
/// twigs at their ends. The tips stay inside the summer crown's outline. Limbs are three-sided prisms, so a crown costs 90 triangles of
/// wood, and each crossed card 8 (both sides, as the material culls the back). Four of the cards are drawn only near the tree, see
/// `TWIG_FAR` in look.rs: far away a crown is the limbs and two cards, 106 triangles.
/// One limb or branch of a bare crown: from `from` to `to`, starting `r0` thick and ending `r1`. A root limb starts on the trunk (`parent`
/// is None); a branch starts on its limb (`parent` is that limb's index in the list).
#[derive(Clone, Copy, Debug)]
struct Limb {
    from: Vec3,
    to: Vec3,
    /// Read by the connectivity test only.
    #[cfg_attr(not(test), allow(dead_code))]
    parent: Option<usize>,
    r0: f32,
    r1: f32,
}

/// The wood of a bare crown, and the cards: each card's centre and the limb it sits on. Limbs come in order: a root limb, then its two
/// branches, and so on for each of the five.
fn bare_layout(t: &Tree, foot: Vec3, height: f32, trunk: f32) -> (Vec<Limb>, Vec<(Vec3, usize)>) {
    const LIMBS: usize = 5;
    const CARDS: [usize; 6] = [1, 4, 5, 8, 10, 13];
    let slim = t.species == 1;
    let r = |k: i32| chance((t.x * 8.0) as i32, (t.z * 8.0) as i32, 300 + k);
    let centre = foot + Vec3::Y * height * if slim { 0.56 } else { 0.66 };
    let reach = height * if slim { 0.16 } else { 0.24 };
    let inside = |p: Vec3| {
        let off = p - centre;
        if off.length() > reach { centre + off.normalize() * reach } else { p }
    };
    let root = foot + Vec3::Y * height * 0.40;
    let base = trunk * 0.75;
    let mut limbs: Vec<Limb> = Vec::new();
    // The tips in order: a limb's own, then its two branches, so the ones that are not a limb's own are the branches. Each is kept as
    // its index in `limbs`, so a card can sit on its own wood.
    let mut tips = Vec::new();
    for i in 0..LIMBS {
        let k = i as i32;
        let a = t.yaw + (i as f32 + 0.5 * r(k)) / LIMBS as f32 * std::f32::consts::TAU;
        let lean = (25.0 + 15.0 * r(10 + k)).to_radians();
        let dir = Vec3::new(lean.sin() * a.sin(), lean.cos(), lean.sin() * a.cos());
        let length = height * (0.30 + 0.04 * r(20 + k)) * if slim { 0.85 } else { 1.0 };
        let tip = inside(root + dir * length);
        limbs.push(Limb { from: root, to: tip, parent: None, r0: base, r1: base * 0.45 });
        let limb = limbs.len() - 1;
        tips.push(limb);
        // The branch grows from the limb itself, so it still starts on the wood when the tip was pulled in to the crown's reach.
        let branch = root.lerp(tip, 0.55);
        let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        for (j, sign) in [1.0, -1.0].into_iter().enumerate() {
            let turn = sign * (30.0 + 10.0 * r(30 + 2 * k + j as i32)).to_radians();
            let way = dir * turn.cos() + side * turn.sin();
            let end = inside(branch + way * length * 0.45);
            limbs.push(Limb { from: branch, to: end, parent: Some(limb), r0: base * 0.5, r1: base * 0.2 });
            tips.push(limbs.len() - 1);
        }
    }
    // A card is 0.20 of the tree's height across, about the length of the last limb: centred 60% of the way out along its own limb, it
    // lies on the wood instead of hanging off the tip in the air.
    let cards = CARDS
        .map(|k| {
            let l = limbs[tips[k]];
            (l.from.lerp(l.to, 0.6), tips[k])
        })
        .to_vec();
    (limbs, cards)
}

fn bare_crown(winter: &mut Builder, t: &Tree, foot: Vec3, height: f32, trunk: f32) {
    const CARDS: usize = 6;
    let wood = Paint::new(0x4a4440, Layer::Bark).code(WINTER);
    let (limbs, cards) = bare_layout(t, foot, height, trunk);
    for l in &limbs {
        winter.limb(l.from, l.to, l.r0, l.r1, 3, wood);
    }
    let r = |k: i32| chance((t.x * 8.0) as i32, (t.z * 8.0) as i32, 300 + k);
    let size = height * 0.20;
    debug_assert_eq!(cards.len(), CARDS);
    for (k, (at, _)) in cards.into_iter().enumerate() {
        // The two planes cross, and each is drawn from both sides.
        let turn = r(40 + k as i32) * std::f32::consts::TAU;
        let paint = Paint::new(0xffffff, Layer::Twigs).code(if k < 2 { TWIG } else { TWIG_FAR });
        let offset = r(50 + k as i32) * 0.7;
        for plane in [turn, turn + std::f32::consts::FRAC_PI_2] {
            let across = Vec3::new(plane.sin(), 0.0, plane.cos()) * size / 2.0;
            let (down, up) = (-Vec3::Y * size / 2.0, Vec3::Y * size / 2.0);
            let corners = [at - across + down, at + across + down, at + across + up, at - across + up];
            let uvs = [Vec2::new(offset, 0.0), Vec2::new(offset + 0.3, 0.0), Vec2::new(offset + 0.3, 0.3), Vec2::new(offset, 0.3)];
            winter.quad(corners, uvs, paint);
            let [c0, c1, c2, c3] = corners;
            winter.quad([c3, c2, c1, c0], uvs, paint);
        }
    }
}

/// Palms grow along the water, and here and there in the town.
pub fn is_palm(t: &Tree) -> bool {
    t.x > 470.0 || chance((t.x * 8.0) as i32, (t.z * 8.0) as i32, 77) < 0.07
}

/// A slim trunk where any other tree has its own, and a head of long leaves that hang over.
fn add_palm(big: &mut Builder, t: &Tree, foot: Vec3, height: f32, bark: Paint) {
    const LEAVES: usize = 9;
    let r = |k: usize| chance((t.x * 8.0) as i32, (t.z * 8.0) as i32, 20 + k as i32);
    let top = foot + Vec3::Y * height * (0.82 + 0.12 * r(0));
    big.trunk(foot, 0.10 + 0.045 * t.scale, 0.07 + 0.03 * t.scale, top.y - foot.y, 5, Paint { colour: rgb(0x86745c), ..bark });
    big.cone(top - Vec3::Y * 0.35, 0.10 + 0.05 * t.scale, 0.05, 0.6, 5, t.yaw, Paint { colour: rgb(0x7a8a44), ..bark }, false);
    for k in 0..LEAVES {
        let turn = t.yaw + (k as f32 + 0.5 * r(k + 1)) / LEAVES as f32 * std::f32::consts::TAU;
        let way = Vec3::new(turn.sin(), 0.0, turn.cos());
        let side = Vec3::Y.cross(way);
        let (long, high) = (height * (0.30 + 0.07 * r(k + 12)), 0.10 + 0.30 * r(k + 24));
        let paint = Paint { colour: dark(0x6f8f45, 0.8 + 0.35 * r(k + 36)), ..Paint::new(0, Layer::Leaf) };
        // It rises, bends over and hangs; widest a third of the way out.
        let at = |s: f32| top + way * long * s + Vec3::Y * long * (high * s * 2.2 - 1.15 * s * s);
        let wide = |s: f32| long * [0.05, 0.11, 0.09, 0.015][(s * 3.0).round() as usize];
        for part in 0..3 {
            let (s, u) = (part as f32 / 3.0, (part + 1) as f32 / 3.0);
            let (a, b, wa, wb) = (at(s), at(u), side * wide(s), side * wide(u));
            let corners = [a - wa, b - wb, b + wb, a + wa];
            let uvs = [Vec2::new(0.0, s), Vec2::new(0.0, u), Vec2::new(0.12, u), Vec2::new(0.12, s)];
            big.quad(corners, uvs, paint);
            let [c0, c1, c2, c3] = corners;
            big.quad([c3, c2, c1, c0], uvs, Paint { colour: paint.colour.map(|v| (v as f32 * 0.8) as u8), ..paint });
        }
    }
}

/// A street lamp with its foot at the origin; the arm reaches `arm` metres along +z, to a bulb at height `bulb`.
pub fn lamp(arm: f32, bulb: f32) -> (Mesh, Aabb) {
    let mut b = Builder::default();
    let steel = Paint::new(STEEL, Layer::Plain);
    b.cone(Vec3::ZERO, 0.10, 0.06, bulb + 0.1, 5, 0.0, steel, false);
    b.cone(Vec3::ZERO, 0.17, 0.13, 0.5, 5, 0.0, steel, true);
    b.cuboid(Vec3::new(0.0, bulb + 0.12, arm * 0.4), Vec3::new(0.035, 0.035, arm * 0.45), Mat3::IDENTITY, 0x3f, steel, steel);
    let head = Vec3::new(0.0, bulb + 0.09, arm);
    b.cuboid(head, Vec3::new(0.13, 0.06, 0.32), Mat3::IDENTITY, 0x3f, steel, steel);
    let shine = Paint::new(0xfff0c8, Layer::Plain).code(LAMP);
    b.cuboid(head - Vec3::Y * 0.085, Vec3::new(0.11, 0.04, 0.27), Mat3::IDENTITY, 0x3f, shine, shine);
    b.finish()
}

const LAMPLIGHT: u32 = 0xfff0c8;
fn spread(v0: f32, v1: f32) -> [Vec2; 4] {
    [Vec2::new(-1.0, v1), Vec2::new(1.0, v1), Vec2::new(1.0, v0), Vec2::new(-1.0, v0)]
}
fn shaft(b: &mut Builder, from: Vec3, to: Vec3, code: u8) {
    b.quad([to, to, from, from], spread(0.0, 1.0), Paint::new(LAMPLIGHT, Layer::Plain).code(code));
}
fn halo(b: &mut Builder, at: Vec3) {
    b.quad([at; 4], spread(1.0, -1.0), Paint::new(LAMPLIGHT, Layer::Plain).code(HALO));
}

/// A searchlight in the origin: its lens, the glare round that, and its light in the air as a line one metre along +z, to be made as
/// long as the light reaches. The shader spreads the last two towards the eye.
pub fn searchlight() -> [(Mesh, Aabb); 3] {
    let (mut lens, mut glare, mut beam) = (Builder::default(), Builder::default(), Builder::default());
    let white = Paint::new(LAMPLIGHT, Layer::Plain).code(GLOW);
    lens.cuboid(Vec3::ZERO, Vec3::splat(0.22), Mat3::IDENTITY, 0x3f, white, white);
    halo(&mut glare, Vec3::ZERO);
    shaft(&mut beam, Vec3::ZERO, Vec3::Z, SEARCH);
    let (lens, mut glare, mut beam) = (lens.finish(), glare.finish(), beam.finish());
    glare.1.half_extents += bevy::math::Vec3A::splat(5.0);
    beam.1.half_extents += bevy::math::Vec3A::new(4.5, 4.5, 0.0);
    [lens, glare, beam]
}

/// Christmas strings between street lamps, in world space, grouped in chunks of 32 m by where each string lies, so that a chunk can go up
/// or down while nobody sees it. Across the street, each lamp joins the opposite lamp that faces it (its arm points back at it) where
/// there is one, 5 to 30 m away; otherwise the lamp joins its nearest lamp on the same side of the street, within 28 m. A bulb about
/// every 1.25 m, five colours in turn. Each chunk has the wire and the dulled bulbs (one mesh, hung by day) and the lit bulbs (another, in
/// the glow paint, shown only when the lights are on). Empty when no lamp has a partner.
pub struct Strings {
    pub hung: (Mesh, Aabb),
    pub lit: (Mesh, Aabb),
    pub bulbs: usize,
    /// One box per string (per pair of lamps), with the wire and bulbs and their sag inside it.
    pub strings: Vec<Aabb>,
}

/// The five colours of the bulbs: warm white, red, green, blue and amber, in turn along a string.
const BULB_COLOURS: [u32; 5] = [0xfff1c1, 0xff3b30, 0x34c759, 0x3a7bff, 0xffb020];

/// A bulb's colour as it looks by day, unlit: the same hue, a little darker, so that it still reads against the sky.
fn dulled(hex: u32) -> u32 {
    let part = |shift: u32| ((hex >> shift) & 0xff) * 55 / 100;
    (part(16) << 16) | (part(8) << 8) | part(0)
}

pub fn strings(lamps: &[(Vec3, Vec2)]) -> Vec<Strings> {
    const REACH: f32 = 28.0;
    const ACROSS: (f32, f32) = (5.0, 30.0);
    const SPACING: f32 = 1.25;
    const CHUNK: f32 = 32.0;
    let flat = |v: Vec3| Vec2::new(v.x, v.z);
    let mut pairs = std::collections::BTreeSet::new();
    let mut across = vec![false; lamps.len()];
    for (i, (bulb, arm)) in lamps.iter().enumerate() {
        let arm = arm.normalize_or_zero();
        let facing = lamps
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .filter_map(|(j, (other, other_arm))| {
                let d = flat(*other - *bulb);
                let len = d.length();
                let dir = d / len.max(1e-3);
                let ok = len >= ACROSS.0 && len <= ACROSS.1 && dir.dot(arm) > 0.7 && dir.dot(-other_arm.normalize_or_zero()) > 0.7;
                ok.then_some((len, j))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, j)) = facing {
            across[i] = true;
            pairs.insert((i.min(j), i.max(j)));
        }
    }
    for (i, (bulb, arm)) in lamps.iter().enumerate() {
        if across[i] {
            continue;
        }
        let arm = arm.normalize_or_zero();
        let along = lamps
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .filter_map(|(j, (other, other_arm))| {
                let len = bulb.distance(*other);
                let same_side = arm.dot(other_arm.normalize_or_zero()) > 0.5;
                (len <= REACH && same_side).then_some((len, j))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, j)) = along {
            pairs.insert((i.min(j), i.max(j)));
        }
    }
    // Each pair goes into the chunk where its middle lies.
    let mut chunks: std::collections::BTreeMap<(i32, i32), Vec<(usize, usize)>> = Default::default();
    for &(i, j) in &pairs {
        let mid = (lamps[i].0 + lamps[j].0) / 2.0;
        chunks.entry(((mid.x / CHUNK).floor() as i32, (mid.z / CHUNK).floor() as i32)).or_default().push((i, j));
    }
    chunks
        .values()
        .map(|chunk| {
            let mut hung = Builder::default();
            let mut lit = Builder::default();
            let wire = Paint::new(0x1c1c1c, Layer::Plain);
            let mut bulbs = 0;
            let mut spans = Vec::new();
            for &(i, j) in chunk {
                let (from, to) = (lamps[i].0, lamps[j].0);
                // The sag lies at most 0.6 m under the line between the two bulbs; the bulbs and wire take 0.15 m more.
                spans.push(Aabb::from_min_max(from.min(to) - Vec3::new(0.15, 0.75, 0.15), from.max(to) + Vec3::splat(0.15)));
                let steps = ((from.distance(to) / SPACING).ceil() as usize).max(2);
                let sag = |t: f32| from.lerp(to, t) - Vec3::Y * 0.6 * 4.0 * t * (1.0 - t);
                let mut prev = from;
                for step in 1..=steps {
                    let next = sag(step as f32 / steps as f32);
                    let (mid, len) = ((prev + next) / 2.0, prev.distance(next));
                    let axes = Mat3::from_quat(Quat::from_rotation_arc(Vec3::Y, (next - prev).normalize_or_zero()));
                    hung.cuboid(mid, Vec3::new(0.035, len / 2.0, 0.035), axes, 0x3f, wire, wire);
                    if step < steps {
                        let colour = BULB_COLOURS[(bulbs + step) % BULB_COLOURS.len()];
                        let dull = Paint::new(dulled(colour), Layer::Plain);
                        let glow = Paint::new(colour, Layer::Plain).code(STRING_BULB);
                        hung.cuboid(next, Vec3::splat(0.11), Mat3::IDENTITY, 0x3f, dull, dull);
                        // A little larger than the dull bulb, so that the lit one covers it.
                        lit.cuboid(next, Vec3::splat(0.125), Mat3::IDENTITY, 0x3f, glow, glow);
                    }
                    prev = next;
                }
                bulbs += steps - 1;
            }
            Strings { hung: hung.finish(), lit: lit.finish(), bulbs, strings: spans }
        })
        .collect()
}

/// The light in the air under street lamps with these bulbs, and round the bulbs: lines and points that the vertex shader spreads towards
/// the eye.
pub fn lamp_light(bulbs: &[Vec3]) -> (Mesh, Aabb) {
    let mut b = Builder::default();
    for bulb in bulbs {
        let high = bulb - Vec3::Y * 0.04;
        shaft(&mut b, high, bulb.with_y(0.05), CONE);
        halo(&mut b, high);
    }
    let (mesh, mut bounds) = b.finish();
    // So wide at the ground, and so large far away.
    bounds.half_extents += bevy::math::Vec3A::new(4.5, 4.0, 4.5);
    (mesh, bounds)
}

/// A hydrant, bin or bench with its foot at the origin. `None` for what is not drawn as a thing of its own.
pub fn prop(kind: &str) -> Option<(Mesh, Aabb)> {
    let mut b = Builder::default();
    let steel = Paint::new(STEEL, Layer::Plain);
    let up = |y: f32| Vec3::Y * y;
    let mut block = |c: Vec3, half: Vec3, paint: Paint| b.cuboid(c, half, Mat3::IDENTITY, 0x3f, paint, paint);
    match kind {
        "hydrant" => {
            let red = Paint::new(0xc2402c, Layer::Plain);
            block(up(0.44), Vec3::new(0.19, 0.055, 0.055), red);
            b.cone(Vec3::ZERO, 0.16, 0.16, 0.07, 6, 0.0, red, true);
            b.cone(Vec3::ZERO, 0.115, 0.105, 0.6, 6, 0.0, red, true);
            b.cone(up(0.6), 0.135, 0.04, 0.17, 6, 0.0, Paint::new(0xd9d5c8, Layer::Plain), true);
        }
        "bin" => {
            b.cone(Vec3::ZERO, 0.22, 0.27, 0.78, 8, 0.0, Paint::new(0x3f5a4b, Layer::Plain), true);
            b.cone(up(0.78), 0.29, 0.2, 0.13, 8, 0.0, Paint::new(0x2c3833, Layer::Plain), true);
        }
        "bench" => {
            let wood = Paint::new(0x8a6342, Layer::Plain);
            for z in [-0.17, 0.0, 0.17] {
                block(Vec3::new(0.0, 0.45, z), Vec3::new(0.88, 0.03, 0.07), wood);
            }
            for y in [0.62, 0.78] {
                block(Vec3::new(0.0, y, -0.27), Vec3::new(0.88, 0.06, 0.025), wood);
            }
            for x in [-0.7, 0.7] {
                block(Vec3::new(x, 0.21, 0.0), Vec3::new(0.04, 0.21, 0.24), steel);
            }
        }
        _ => return None,
    }
    Some(b.finish())
}

/// A tree thin enough for a car to knock over. It is a mesh of its own, already in its place.
pub fn is_thin(t: &Tree) -> bool {
    t.scale < 2.0
}
pub fn thin_tree(t: &Tree) -> (Mesh, Aabb) {
    let (mut b, mut summer, mut winter) = (Builder::default(), Builder::default(), Builder::default());
    add_tree(&mut b, &mut summer, &mut winter, t);
    b.append(summer);
    b.finish()
}

/// The bare crown of a thin tree, drawn in winter only (see [`Chunk::winter`]). None for a palm, and for any tree without one.
pub fn thin_bare(t: &Tree) -> Option<(Mesh, Aabb)> {
    let (mut b, mut summer, mut winter) = (Builder::default(), Builder::default(), Builder::default());
    add_tree(&mut b, &mut summer, &mut winter, t);
    (!winter.is_empty()).then(|| winter.finish())
}

/// Splits a rectangle along the chunk grid, so ground stays cullable and near vertices are never far apart.
fn split(x0: f32, z0: f32, x1: f32, z1: f32, mut each: impl FnMut((i32, i32), [f32; 4])) {
    let cell = |v: f32| (v / CHUNK).floor() as i32;
    for i in cell(x0)..=cell(x1 - 1e-3) {
        for j in cell(z0)..=cell(z1 - 1e-3) {
            let (a, b) = (i as f32 * CHUNK, j as f32 * CHUNK);
            each((i, j), [x0.max(a), z0.max(b), x1.min(a + CHUNK), z1.min(b + CHUNK)]);
        }
    }
}

/// Bare ground, cut out where the lake and the wetland are.
fn open_ground(b: &mut Builder, rect: [f32; 4], y: f32, paint: Paint) {
    let corners = |[x0, z0, x1, z1]: [f32; 4]| [Vec2::new(x0, z0), Vec2::new(x0, z1), Vec2::new(x1, z1), Vec2::new(x1, z0)];
    for piece in outland::without_marsh(rect).flat_map(|r| without_lake(&corners(r))) {
        for k in 1..piece.len() - 1 {
            let t = [piece[0], piece[k], piece[k + 1]];
            b.triangle(t.map(|p| Vec3::new(p.x, y, p.y)), t.map(|p| p / TILE), paint);
        }
    }
}

/// The boxes of a tile that are drawn, and so hide each other's faces.
fn drawn_boxes(tile: &Tile) -> Vec<&BoxRow> {
    let mut drawn = Vec::new();
    for b in &tile.boxes {
        // Colliders without a colour are not drawn; hidden panes are (the export hides them for a glass pass we do not have), but for
        // those of the bus shelters, which `oc_sky::signs` draws to be seen through.
        // Handles and rails that are painted into an open doorway: a real door hangs there, see `join::doors`.
        let painted = b.flags & SOLID == 0 && oc_interiors::doors::is_drawn(b.centre.into(), b.size.into(), b.colour);
        if b.colour == 0 && b.flags & HIDDEN != 0 || is_glass(b) || painted {
            continue;
        }
        drawn.push(b);
    }
    drawn
}

/// The meshes of one export tile.
pub fn tile_chunks(tile: &Tile) -> Vec<Chunk> {
    let mut parts = Parts::new();
    // The crowns of summer and of winter are apart from the rest, so that the winter ones can take the leaves' place (see `Chunk::winter`).
    let (mut summer, mut winter): (HashMap<(i32, i32), Builder>, HashMap<(i32, i32), Builder>) = (HashMap::new(), HashMap::new());
    let key = |x: f32, z: f32| ((x / CHUNK).floor() as i32, (z / CHUNK).floor() as i32);

    let ground = Paint::new(GROUND, Layer::Ground);
    let b = tile.bounds;
    if b.min_x < QUAY {
        split(b.min_x, b.min_z, b.max_x.min(QUAY + 1.0), b.max_z, |k, r| {
            open_ground(&mut parts.entry(k).or_default()[0], r, -0.02, ground);
        });
    }
    for r in &tile.roads {
        split(r.x0, r.z0, r.x1, r.z1, |k, r| {
            parts.entry(k).or_default()[0].floor(r[0], r[1], r[2], r[3], 0.0, Paint::new(ROAD, Layer::Asphalt));
        });
    }
    for s in &tile.slabs {
        let paint = if s.kind == SLAB_MEDIAN { Paint::new(MEDIAN, Layer::Pavement) } else { Paint::new(PAVEMENT, Layer::Pavement) };
        let kerb = Paint::new(KERB, Layer::Kerb);
        split(s.x0, s.z0, s.x1, s.z1, |k, r| {
            let out = &mut parts.entry(k).or_default()[0];
            let yard = [r[0].max(s.x0 + RIM), r[1].max(s.z0 + RIM), r[2].min(s.x1 - RIM), r[3].min(s.z1 - RIM)];
            if s.kind == SLAB_BLOCK && yard[0] < yard[2] && yard[1] < yard[3] {
                out.floor(yard[0], yard[1], yard[2], yard[3], CURB, inside(s));
                // What is left of this square is up to four strips round it.
                for [x0, z0, x1, z1] in [
                    [r[0], r[1], r[2], yard[1]],
                    [r[0], yard[3], r[2], r[3]],
                    [r[0], yard[1], yard[0], yard[3]],
                    [yard[2], yard[1], r[2], yard[3]],
                ] {
                    if x0 < x1 && z0 < z1 {
                        out.floor(x0, z0, x1, z1, CURB, paint);
                    }
                }
            } else {
                out.floor(r[0], r[1], r[2], r[3], CURB, paint);
            }
            // Kerb faces, only on the slab's real edges.
            let faces = [(r[2] == s.x1, 1u8), (r[0] == s.x0, 2), (r[3] == s.z1, 16), (r[1] == s.z0, 32)];
            let faces = faces.iter().filter(|(edge, _)| *edge).map(|(_, bit)| bit).sum();
            let c = Vec3::new((r[0] + r[2]) / 2.0, CURB / 2.0, (r[1] + r[3]) / 2.0);
            out.cuboid(c, Vec3::new((r[2] - r[0]) / 2.0, CURB / 2.0, (r[3] - r[1]) / 2.0), Mat3::IDENTITY, faces, kerb, kerb);
        });
    }
    for f in &tile.flats {
        let (x0, x1, z0, z1) = (f.x - f.width / 2.0, f.x + f.width / 2.0, f.z - f.depth / 2.0, f.z + f.depth / 2.0);
        let paint = match f.kind {
            0 => Paint::new(f.colour, Layer::Kerb),
            1 if f.colour == GRASS => Paint::new(f.colour, Layer::Grass),
            _ => Paint::new(f.colour, Layer::Asphalt),
        };
        let lift = if f.kind == 0 { 0.012 } else { 0.006 };
        split(x0, z0, x1, z1, |k, r| parts.entry(k).or_default()[0].floor(r[0], r[1], r[2], r[3], f.y + lift, paint));
    }
    let drawn = drawn_boxes(tile);
    let hidden = hidden_faces(&drawn);
    for (b, hidden) in drawn.into_iter().zip(hidden) {
        add_box(&mut parts.entry(key(b.centre[0], b.centre[2])).or_default()[!is_big(b.size) as usize], b, tile, hidden);
    }
    // Lamps, benches and thin trees can be knocked over, so they are drawn one by one (`lamp`, `prop`, `thin_tree`).
    for t in tile.trees.iter().filter(|t| !is_thin(t)) {
        let k = key(t.x, t.z);
        add_tree(&mut parts.entry(k).or_default()[0], summer.entry(k).or_default(), winter.entry(k).or_default(), t);
    }
    crate::dress::dress(tile, Some(&mut parts));
    let mut out = Vec::new();
    for ((i, j), pair) in parts {
        for (detail, part) in pair.into_iter().enumerate() {
            if part.is_empty() {
                continue;
            }
            let triangles = part.triangles();
            let (mesh, bounds) = part.finish();
            let centre = Vec2::new((i as f32 + 0.5) * CHUNK, (j as f32 + 0.5) * CHUNK);
            out.push(Chunk { centre, mesh, bounds, detail: detail == 1, winter: None, triangles });
        }
    }
    for (winter, crowns) in [(false, summer), (true, winter)] {
        for ((i, j), part) in crowns {
            if part.is_empty() {
                continue;
            }
            let triangles = part.triangles();
            let (mesh, bounds) = part.finish();
            let centre = Vec2::new((i as f32 + 0.5) * CHUNK, (j as f32 + 0.5) * CHUNK);
            out.push(Chunk { centre, mesh, bounds, detail: false, winter: Some(winter), triangles });
        }
    }
    out
}

/// The land is drawn this far out: from high over the edge of the world the haze must reach farther than this shows.
const FAR_LAND: f32 = 3700.0;

/// A stretch in pieces of 200 m at most.
fn strips(from: f32, to: f32) -> impl Iterator<Item = (f32, f32)> {
    let n = ((to - from) / 200.0).ceil();
    (0..n as u32).map(move |i| (from + (to - from) * i as f32 / n, from + (to - from) * (i + 1) as f32 / n))
}

/// The colour of the land: round the town and the airfield all one meadow, farther out fields.
fn field(at: Vec2) -> u32 {
    let near = at.abs().max_element() < 760.0 || at.y.abs() < 420.0 && (-1250.0..0.0).contains(&at.x);
    let [i, j] = (at / 200.0).floor().as_ivec2().to_array();
    let pick = (i.wrapping_mul(73_856_093) ^ j.wrapping_mul(19_349_663)).unsigned_abs() >> 4;
    if near { 0x7c8a5c } else { [0x7c8a5c, 0x72834f, 0x8d8f5e, 0x9a9262, 0x68794a, 0x7c8a5c, 0x857f56][pick as usize % 7] }
}

/// The open land round the city, with a headland on both sides of the bay. The sea, the lake and their shores are the water crate's.
pub fn surroundings() -> (Mesh, Aabb) {
    let mut b = Builder::default();
    let stone = Paint::new(0x8d877a, Layer::Concrete);
    let (bay, cape) = (QUAY + 1.0, EDGE + 2.0);
    for (from, to, coast) in [(-FAR_LAND, -cape, cape), (-cape, EDGE, bay), (EDGE, FAR_LAND, cape)] {
        for (z, z1) in strips(from, to) {
            for (x, x1) in strips(-FAR_LAND, coast) {
                let paint = Paint::new(field(Vec2::new(x + x1, z + z1) / 2.0), Layer::Grass);
                open_ground(&mut b, [x, z, x1, z1], -0.12, paint);
            }
            if coast == cape {
                // The city's own sea wall ends with the city. Boats get into the wetland through a gap.
                for (z, z1) in [(z, z1.min(outland::MOUTH.0)), (z.max(outland::MOUTH.1), z1)].into_iter().filter(|w| w.1 > w.0) {
                    let (at, half) = (Vec3::new(cape - 0.3, -0.8, (z + z1) / 2.0), Vec3::new(0.3, 1.4, (z1 - z) / 2.0));
                    b.cuboid(at, half, Mat3::IDENTITY, 0x37, stone, stone);
                }
            }
        }
    }
    b.finish()
}

/// A town with pictures of the light on its ground. The shader gets the square of the pictures it is given: [`Square::row`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Square {
    pub centre: Vec2,
    pub size: f32,
}
/// Port Wren, and the town across the bay.
pub const SQUARES: [Square; 2] = [Square { centre: Vec2::ZERO, size: 1360.0 }, Square { centre: Vec2::new(2304.0, 0.0), size: 850.0 }];
impl Square {
    /// For the shader: a place less xy, times z, is how far it lies from the middle of the pictures.
    pub fn row(&self) -> Vec4 {
        self.centre.extend(1.0 / self.size).extend(0.0)
    }
    /// How far outside a place lies.
    pub fn distance(&self, p: Vec2) -> f32 {
        ((p - self.centre).abs() - self.size / 2.0).max(Vec2::ZERO).length()
    }
    /// How many texels its picture has, where the first town's has `first`: all have the same grain.
    pub fn texels(&self, first: usize) -> usize {
        ((first as f32 * self.size / SQUARES[0].size / 8.0).round() as usize * 8).max(8)
    }
    /// A place in texels of a picture of so many.
    fn texel(&self, p: Vec2, size: usize) -> Vec2 {
        (p - self.centre) * (size as f32 / self.size) + size as f32 / 2.0
    }
    /// The tiles that throw something on it.
    fn tiles<'a>(&self, city: &'a City) -> Vec<&'a Tile> {
        let near = |t: &&Tile| {
            let (low, high) = (Vec2::new(t.bounds.min_x, t.bounds.min_z), Vec2::new(t.bounds.max_x, t.bounds.max_z));
            self.distance(self.centre.clamp(low, high)) < 100.0
        };
        city.tiles.iter().filter(near).collect()
    }
}

/// Convex hull (monotone chain) of a few points, counter-clockwise.
fn hull(points: &mut [Vec2]) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut out: Vec<Vec2> = Vec::with_capacity(points.len() + 1);
    for pass in 0..2 {
        let start = out.len();
        let mut add = |p: Vec2| {
            while out.len() >= start + 2 && (out[out.len() - 1] - out[out.len() - 2]).perp_dot(p - out[out.len() - 1]) <= 0.0 {
                out.pop();
            }
            out.push(p);
        };
        if pass == 0 {
            points.iter().for_each(|p| add(*p))
        } else {
            points.iter().rev().for_each(|p| add(*p))
        }
        out.pop();
    }
    out
}

/// Fills a convex polygon given in texels into the rows `from..from + rows` of `out`.
fn fill(poly: &[Vec2], out: &mut [u8], size: usize, from: usize, mut put: impl FnMut(&mut u8)) {
    let rows = out.len() / size;
    let (low, high) = poly.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
    let y0 = ((low - 0.5).ceil().max(from as f32)) as usize;
    let y1 = (high - 0.5).floor().min((from + rows) as f32 - 1.0);
    if y1 < y0 as f32 {
        return;
    }
    for y in y0..=y1 as usize {
        let line = y as f32 + 0.5;
        let (mut a, mut b) = (f32::MAX, f32::MIN);
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            if (p.y <= line) != (q.y <= line) {
                let x = p.x + (q.x - p.x) * (line - p.y) / (q.y - p.y);
                a = a.min(x);
                b = b.max(x);
            }
        }
        let x0 = (a - 0.5).ceil().max(0.0) as usize;
        let x1 = (b - 0.5).floor().min(size as f32 - 1.0);
        if x1 >= x0 as f32 {
            let row = (y - from) * size;
            out[row + x0..=row + x1 as usize].iter_mut().for_each(&mut put);
        }
    }
}

/// A small blur (1 2 1, both ways), so the edges can be drawn smooth from few texels. Rows at the border of the part only
/// blur sideways.
fn soften(part: &mut [u8], size: usize) {
    let mix = |a: u8, b: u8, c: u8| ((a as u16 + 2 * b as u16 + c as u16 + 2) / 4) as u8;
    for row in part.chunks_mut(size) {
        let mut before = row[0];
        for x in 0..size - 1 {
            let here = row[x];
            row[x] = mix(before, here, row[x + 1]);
            before = here;
        }
    }
    let mut above = part[..size].to_vec();
    for y in 1..(part.len() / size).saturating_sub(1) {
        for (x, above) in above.iter_mut().enumerate() {
            let i = y * size + x;
            let here = part[i];
            part[i] = mix(*above, here, part[i + size]);
            *above = here;
        }
    }
}

/// Red: how much sun the ground misses. Green: street lamp light.
pub fn bake(city: &City, square: Square, size: usize) -> Vec<u8> {
    let scale = size as f32 / square.size;
    let sun = sun_direction();
    let texels = |p: Vec3| square.texel(p.xz() - sun.xz() * p.y / sun.y, size);
    // Every caster's shadow as a polygon on the ground, with its strength.
    let casters = |tiles: &[&Tile]| {
        let mut out: Vec<(Vec<Vec2>, u8)> = Vec::new();
        for tile in tiles {
            for b in &tile.boxes {
                let mut s = b.size;
                s.sort_by(f32::total_cmp);
                if s[1] < 0.3 || b.centre[1] < 0.2 || is_glass(b) {
                    continue;
                }
                let axes = Mat3::from_quat(Quat::from_rotation_y(b.yaw) * Quat::from_rotation_x(b.pitch));
                let (c, h) = (Vec3::from(b.centre), Vec3::from(b.size) / 2.0);
                let mut points = [Vec2::ZERO; 8];
                for (i, p) in points.iter_mut().enumerate() {
                    let sign = |bit: usize| if i & bit == 0 { -1.0 } else { 1.0 };
                    let corner = c + axes * (h * Vec3::new(sign(1), sign(2), sign(4)));
                    *p = texels(corner.max(Vec3::new(f32::MIN, 0.0, f32::MIN)));
                }
                out.push((hull(&mut points), 255));
            }
            for t in &tile.trees {
                let height = 4.5 * t.scale;
                let r = height * if t.species == 1 { 0.15 } else { 0.30 };
                let mut points = Vec::new();
                for (y, k) in [(0.42, 0.6), (0.62, 1.0), (0.85, 0.5)] {
                    for i in 0..7 {
                        let a = i as f32 / 7.0 * std::f32::consts::TAU;
                        points.push(texels(Vec3::new(t.x + a.sin() * r * k, height * y, t.z + a.cos() * r * k)));
                    }
                }
                out.push((hull(&mut points), 210));
            }
            for l in &tile.lamps {
                let mut points: Vec<Vec2> =
                    [-0.12f32, 0.12].iter().flat_map(|d| [0.0, 5.3].map(|y| texels(Vec3::new(l.x + d, y, l.z - d)))).collect();
                out.push((hull(&mut points), 200));
            }
        }
        out
    };
    let threads = 6;
    let tiles = square.tiles(city);
    let shadows: Vec<(Vec<Vec2>, u8)> = oc_platform::thread::scope(|s| {
        let work: Vec<_> = tiles.chunks(tiles.len().div_ceil(threads).max(1)).map(|t| s.spawn(move || casters(t))).collect();
        work.into_iter().flat_map(|w| w.join().expect("the shadow bake panicked")).collect()
    });
    let lamps: Vec<Vec2> = tiles.iter().flat_map(|t| &t.lamps).map(|l| square.texel(Vec2::new(l.bulb[0], l.bulb[2]), size)).collect();

    let mut out = vec![0u8; size * size * 2];
    let rows = size.div_ceil(threads);
    oc_platform::thread::scope(|s| {
        for (part, band) in out.chunks_mut(rows * size * 2).enumerate() {
            let (shadows, lamps) = (&shadows, &lamps);
            s.spawn(move || {
                let from = part * rows;
                let mut red = vec![0u8; band.len() / 2];
                for (poly, strength) in shadows {
                    fill(poly, &mut red, size, from, |v| *v = (*v).max(*strength));
                }
                let mut green = vec![0f32; band.len() / 2];
                let reach = 11.5 * scale;
                for l in lamps {
                    let (y0, y1) = ((l.y - reach).max(from as f32) as usize, (l.y + reach).min((from + rows) as f32));
                    for y in y0..(y1.max(0.0) as usize).min(from + green.len() / size) {
                        for x in (l.x - reach).max(0.0) as usize..((l.x + reach).max(0.0) as usize).min(size) {
                            let d = (Vec2::new(x as f32, y as f32) + 0.5 - l).length() / reach;
                            green[(y - from) * size + x] += (1.0 - d * d).max(0.0).powi(2);
                        }
                    }
                }
                soften(&mut red, size);
                for ((out, r), g) in band.chunks_exact_mut(2).zip(&red).zip(&green) {
                    out[0] = *r;
                    out[1] = (g.min(1.0) * 255.0) as u8;
                }
            });
        }
    });
    out
}

/// Heights in [`bake_roofs`] go up in steps of so many metres; the shader has the 255th.
const ROOF_STEP: f32 = 0.2;

/// How high the highest roof over each place is. No snow falls on what lies well below it: streets under bridges, pavements under
/// awnings, floors under floors. `more` is what hangs there besides the city's own boxes.
pub fn bake_roofs(city: &City, more: &[Obb], square: Square, size: usize) -> Vec<u8> {
    let mut out = vec![0u8; size * size];
    let box_of = |b: &BoxRow| Obb::new(b.centre.into(), b.size.into(), b.yaw, b.pitch, collide::Kind::Solid);
    for b in square.tiles(city).into_iter().flat_map(|t| &t.boxes).map(box_of).chain(more.iter().copied()) {
        let up = b.axes.y_axis;
        // Nothing is kept dry by a wall, a pole or a bench.
        if up.y < 0.5 || b.half.x.min(b.half.z) < 0.3 || b.top() < 2.0 {
            continue;
        }
        let (on, x, z) = (b.centre + up * b.half.y, b.axes.x_axis * b.half.x, b.axes.z_axis * b.half.z);
        let corners = [on - x - z, on + x - z, on + x + z, on - x + z];
        // A sloped roof counts as high as its eaves, or its lower half would lie dry under its ridge.
        let eaves = corners.iter().fold(f32::MAX, |low, c| low.min(c.y));
        let high = (eaves / ROOF_STEP).clamp(0.0, 255.0) as u8;
        let mut points = corners.map(|c| square.texel(c.xz(), size));
        fill(&hull(&mut points), &mut out, size, 0, |v| *v = (*v).max(high));
    }
    out
}

/// Puts beside each roof of [`bake_roofs`] how much of the sky one sees from the ground there: 255 in the open, about half at the foot of
/// a wall, little in an alley. Light that comes from the whole sky is weaker by that.
pub fn with_air(city: &City, roofs: &[u8], square: Square, size: usize) -> Vec<u8> {
    /// Metres a step of a height.
    const STEP: f32 = 0.4;
    /// Metres from a place at which a house beside it is looked for.
    const LOOKS: [f32; 8] = [1.4, 2.8, 4.2, 6.2, 9.0, 13.0, 19.0, 28.0];
    // Every second texel is enough: what is drawn from it is soft.
    let half = size / 2;
    let scale = half as f32 / square.size;
    // What stands on the ground, or on something that does; and what hangs over the street.
    let mut heights = vec![0u8; half * half];
    let mut hangs = vec![0u8; half * half];
    let boxes = square.tiles(city).into_iter().flat_map(|t| &t.boxes).filter(|b| !is_glass(b));
    let mut boxes: Vec<(f32, f32, Vec<Vec2>)> = boxes
        .filter_map(|b| {
            let b = Obb::new(b.centre.into(), b.size.into(), b.yaw, b.pitch, collide::Kind::Solid);
            let (x, y, z) = (b.axes.x_axis * b.half.x, b.axes.y_axis * b.half.y, b.axes.z_axis * b.half.z);
            let (top, foot) = (b.top(), 2.0 * b.centre.y - b.top());
            if top < 1.5 || b.half.x.min(b.half.z) < 0.15 {
                return None;
            }
            let mut points: Vec<Vec2> = (0..8)
                .map(|i| {
                    let sign = |bit: usize| if i & bit == 0 { -1.0 } else { 1.0 };
                    square.texel((b.centre + x * sign(1) + y * sign(2) + z * sign(4)).xz(), half)
                })
                .collect();
            Some((foot, top, hull(&mut points)))
        })
        .collect();
    boxes.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (foot, top, poly) in &boxes {
        let from = ((foot - 1.0) / STEP).clamp(0.0, 255.0) as u8;
        let to = (top / STEP).min(255.0) as u8;
        fill(poly, &mut heights, half, 0, |v| *v = if *v >= from { (*v).max(to) } else { *v });
        if (1.5..9.0).contains(foot) {
            fill(poly, &mut hangs, half, 0, |v| *v = 255);
        }
    }
    let solid = |i: usize| heights[i] as f32 * STEP > 1.2;
    let ways: Vec<(f32, isize, isize)> = (0..12)
        .flat_map(|i| {
            let (sin, cos) = (i as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
            LOOKS.map(|far| (far, (sin * far * scale).round() as isize, (cos * far * scale).round() as isize))
        })
        .collect();
    let mut air = vec![255u8; half * half];
    let rows = half.div_ceil(6);
    oc_platform::thread::scope(|s| {
        for (part, band) in air.chunks_mut(rows * half).enumerate() {
            let (heights, hangs, ways) = (&heights, &hangs, &ways);
            s.spawn(move || {
                for (k, out) in band.iter_mut().enumerate() {
                    let i = part * rows * half + k;
                    if solid(i) {
                        continue;
                    }
                    let (x, y) = ((i % half) as isize, (i / half) as isize);
                    let mut sky = 0.0;
                    for way in ways.chunks_exact(LOOKS.len()) {
                        let mut steep = 0f32;
                        for (far, dx, dy) in way {
                            let (x, y) = (x + dx, y + dy);
                            if x < 0 || y < 0 || x >= half as isize || y >= half as isize {
                                break;
                            }
                            steep = steep.max(heights[y as usize * half + x as usize] as f32 * STEP / far);
                        }
                        sky += 1.0 / (1.0 + steep * steep);
                    }
                    let open = if hangs[i] > 0 { 0.55 } else { 1.0 };
                    *out = (sky / 12.0 * open * 255.0) as u8;
                }
            });
        }
    });
    // Inside a house it is what it is before its walls, or a dark seam would run along them.
    let seen = air.clone();
    for y in 1..half - 1 {
        for x in 1..half - 1 {
            let i = y * half + x;
            if solid(i) {
                let near = [i - half - 1, i - half, i - half + 1, i - 1, i + 1, i + half - 1, i + half, i + half + 1];
                let (sum, count) = near.iter().filter(|j| !solid(**j)).fold((0, 0), |(s, n), j| (s + seen[*j] as u32, n + 1));
                air[i] = sum.checked_div(count).unwrap_or(128) as u8;
            }
        }
    }
    let mut out = Vec::with_capacity(size * size * 2);
    for (i, roof) in roofs.iter().enumerate() {
        // Between the middles of four texels.
        let at = |k: usize| ((k as f32 - 0.5) / 2.0).clamp(0.0, half as f32 - 1.001);
        let (x, y) = (at(i % size), at(i / size));
        let (u, v, j) = (x.fract(), y.fract(), y as usize * half + x as usize);
        let of = |j: usize| air[j] as f32;
        let both = (of(j) * (1.0 - u) + of(j + 1) * u) * (1.0 - v) + (of(j + half) * (1.0 - u) + of(j + half + 1) * u) * v;
        out.extend([*roof, both as u8]);
    }
    out
}

/// One, two or four bytes a texel.
pub fn bake_image(data: Vec<u8>, size: usize) -> Image {
    let extent = Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 };
    let format = match data.len() / (size * size) {
        1 => TextureFormat::R8Unorm,
        4 => TextureFormat::Rgba8Unorm,
        _ => TextureFormat::Rg8Unorm,
    };
    let mut image = Image::new(extent, TextureDimension::D2, data, format, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;
    use oc_city::export::Bounds;

    #[test]
    fn a_bare_crown_stays_in_the_summer_outline_and_costs_what_the_budget_says() {
        let mut trees = 0;
        for k in 0..60 {
            let t = Tree {
                x: 100.0 + k as f32 * 7.3,
                z: 40.0 - k as f32 * 3.1,
                scale: 1.0 + 0.03 * k as f32,
                yaw: k as f32,
                species: (k % 4 == 3) as u8,
                crown: 0x486b46,
            };
            if is_palm(&t) {
                continue;
            }
            let (mut big, mut summer, mut winter) = (Builder::default(), Builder::default(), Builder::default());
            add_tree(&mut big, &mut summer, &mut winter, &t);
            // Six crossed cards of two planes, each plane from both sides: 8 triangles a card; five limbs and ten branches of six each.
            assert_eq!(winter.triangles(), 5 * 6 + 10 * 6 + 6 * 8, "tree {k}");
            let (_, bare) = winter.finish();
            let (low, high) = (bare.min(), bare.max());
            let height = 4.5 * t.scale;
            let reach = 0.24 * height + 0.3;
            let across = (low.x - t.x).abs().max((high.x - t.x).abs()).max((low.z - t.z).abs()).max((high.z - t.z).abs());
            assert!(across < reach + 0.35 * height, "tree {k}: {across} m across, crown radius {reach}");
            assert!(high.y < 0.95 * height + 0.1 && low.y > 0.35 * height, "tree {k}: {low} {high}");
            // The leaves: a round crown is three lanterns of 42 triangles (three bands and a top), a slim one three steps of 18.
            assert_eq!(summer.triangles(), if t.species == 1 { 54 } else { 126 }, "tree {k}");
            trees += 1;
        }
        assert!(trees > 40);
    }

    /// Distance from `p` to the segment `a`-`b`.
    fn off_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
        let ab = b - a;
        let u = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
        (p - (a + ab * u)).length()
    }

    #[test]
    fn every_bare_limb_and_card_sits_on_its_own_tree() {
        for k in 0..120 {
            let t = Tree {
                x: 100.0 + k as f32 * 7.3,
                z: 40.0 - k as f32 * 3.1,
                scale: 1.0 + 0.03 * k as f32,
                yaw: k as f32 * 0.7,
                species: (k % 2) as u8,
                crown: 0x486b46,
            };
            let height = 4.5 * t.scale;
            let foot = Vec3::new(t.x, 0.0, t.z);
            let (limbs, cards) = bare_layout(&t, foot, height, 0.6 * t.scale);
            assert_eq!(limbs.len(), 5 + 10, "tree {k}");
            let root = foot + Vec3::Y * height * 0.40;
            for (i, l) in limbs.iter().enumerate() {
                match l.parent {
                    // A root limb starts on the trunk axis, at 0.40 of the height, where the trunk (0.45 of the height) still stands.
                    None => assert!((l.from - root).length() < 1e-4, "tree {k}: root limb {i} at {:?}", l.from),
                    // A branch starts on its parent limb, which is drawn before it.
                    Some(p) => {
                        assert!(p < i, "tree {k}: branch {i} before its parent {p}");
                        let d = off_segment(l.from, limbs[p].from, limbs[p].to);
                        assert!(d < 1e-3, "tree {k}: branch {i} is {d} m off its parent {p}");
                    }
                }
            }
            assert_eq!(cards.len(), 6, "tree {k}");
            for (c, (at, limb)) in cards.iter().enumerate() {
                let l = &limbs[*limb];
                let d = off_segment(*at, l.from, l.to);
                assert!(d < 1e-3, "tree {k}: card {c} is {d} m off its limb {limb}");
            }
        }
    }

    #[test]
    fn palms_stand_by_the_sea_and_lamps_have_room_for_their_light() {
        let palm = Tree { x: 600.0, z: 20.0, scale: 2.4, yaw: 1.0, species: 0, crown: 0x4f7a3a };
        assert!(is_palm(&palm));
        let mut b = Builder::default();
        add_tree(&mut b, &mut Builder::default(), &mut Builder::default(), &palm);
        assert!((100..160).contains(&b.triangles()), "{}", b.triangles());
        let (_, bounds) = b.finish();
        let (low, high) = (bounds.min(), bounds.max());
        assert!(low.y > 0.0 && (9.0..13.0).contains(&high.y) && (high.x - low.x) < 9.0, "{low} {high}");
        // The post itself is thin; its light is as wide as the shader makes it, and hangs where the bulb is.
        let (post, light) = (lamp(2.5, 6.4).1, lamp_light(&[Vec3::new(100.0, 6.4, 52.5)]).1);
        assert!(post.max().x < 0.3 && (2.5..3.0).contains(&post.max().z));
        assert!(light.max().x > 102.4 && light.min().z < 50.1 && light.min().y < 0.1 && light.max().y > 7.0);
    }

    /// Whether the way from one place to another goes through a triangle.
    fn crosses(from: Vec3, to: Vec3, t: &[Vec3]) -> bool {
        let (way, e, f, s) = (to - from, t[1] - t[0], t[2] - t[0], from - t[0]);
        let (h, q) = (way.cross(f), s.cross(e));
        let a = e.dot(h);
        let (u, v, along) = (s.dot(h) / a, way.dot(q) / a, f.dot(q) / a);
        a.abs() > 1e-6 && u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..1.0).contains(&along)
    }

    #[test]
    fn birds_sit_on_the_leaves_and_somebody_below_can_see_them() {
        for (x, species) in [(600.0, 0), (31.0, 0), (45.5, 0), (12.0, 0), (31.0, 1)] {
            let tree = Tree { x, z: 20.0, scale: 2.0, yaw: 0.7, species, crown: 0x4f7a3a };
            assert_eq!(is_palm(&tree), x == 600.0);
            let mesh = thin_tree(&tree).0;
            let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let corners: Vec<Vec3> = mesh.indices().unwrap().iter().map(|i| Vec3::from(at[i])).collect();
            let hits = |from: Vec3, to: Vec3| corners.chunks(3).any(|t| crosses(from, to, t));
            let perches = oc_birds::places::crown(&tree);
            assert!(perches.len() >= 6);
            for p in perches {
                let bird = p + Vec3::Y * 0.22;
                let below = |i: i32| p + Vec3::new((i % 3) as f32 * 0.1 - 0.1, -0.3, (i / 3) as f32 * 0.1 - 0.1);
                assert!((0..9).any(|i| hits(bird, below(i))), "in the air at {p}");
                let eye = |i: i32| Vec3::new(x + 14.0 * (i as f32 * 0.393).sin(), 1.6, 20.0 + 14.0 * (i as f32 * 0.393).cos());
                assert!((0..16).filter(|i| !hits(eye(*i), bird)).count() >= 2, "among the leaves at {p}");
            }
        }
    }

    #[test]
    fn a_bake_has_one_two_or_four_channels() {
        let format = |bytes: usize| bake_image(vec![0; bytes], 4).texture_descriptor.format;
        assert_eq!([format(16), format(32), format(64)], [TextureFormat::R8Unorm, TextureFormat::Rg8Unorm, TextureFormat::Rgba8Unorm]);
    }

    /// A petrol station's roof, a ramp, a thin wall and a bench.
    #[test]
    fn no_snow_falls_under_a_roof() {
        let solid = |centre: Vec3, size: Vec3, pitch: f32| Obb::new(centre, size, 0.0, pitch, collide::Kind::Solid);
        let more = [
            solid(Vec3::new(0.0, 5.0, 0.0), Vec3::new(20.0, 0.4, 10.0), 0.0),
            solid(Vec3::new(0.0, 6.0, 40.0), Vec3::new(20.0, 0.2, 20.0), 0.4),
            solid(Vec3::new(60.0, 3.0, 0.0), Vec3::new(20.0, 6.0, 0.3), 0.0),
            solid(Vec3::new(80.0, 0.3, 0.0), Vec3::new(8.0, 0.6, 8.0), 0.0),
            solid(Vec3::new(0.0, 100.0, -60.0), Vec3::new(20.0, 1.0, 20.0), 0.0),
        ];
        const SIZE: usize = 680;
        let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        let out = bake_roofs(&city, &more, SQUARES[0], SIZE);
        let at = |x: f32, z: f32| out[((z + 680.0) / 2.0) as usize * SIZE + ((x + 680.0) / 2.0) as usize] as f32 * ROOF_STEP;
        assert!((at(0.0, 0.0) - 5.2).abs() < 0.21 && at(0.0, 7.0) == 0.0 && at(13.0, 0.0) == 0.0);
        // The ramp rises 3.9 m to either side of its middle; at its foot it is 2.2 m high, and snow lies all the way up.
        assert!((at(0.0, 40.0) - 2.2).abs() < 0.3 && at(0.0, 47.0) == at(0.0, 33.0), "{}", at(0.0, 40.0));
        assert_eq!((at(60.0, 0.0), at(80.0, 0.0)), (0.0, 0.0));
        assert_eq!(at(0.0, -60.0), 51.0, "a tower's roof is as high as the map goes");
        assert!(include_str!("../assets/sky/retro.wesl").contains("const ROOF_TOP: f32 = 51.0;"));
    }

    /// Two houses with an alley of 4 m between them, and a roof on posts.
    #[test]
    fn less_of_the_sky_gets_into_an_alley() {
        let solid =
            |centre: [f32; 3], size: [f32; 3]| BoxRow { centre, size, yaw: 0.0, pitch: 0.0, colour: 0x808080, flags: 1, facade: -1 };
        let mut tile = empty();
        tile.boxes = vec![
            solid([-14.0, 8.0, 0.0], [24.0, 16.0, 60.0]),
            solid([14.0, 8.0, 0.0], [24.0, 16.0, 60.0]),
            solid([0.0, 5.0, 200.0], [20.0, 0.4, 20.0]),
        ];
        let city = City { tiles: vec![tile], parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        const SIZE: usize = 2048;
        let out = with_air(&city, &vec![7; SIZE * SIZE], SQUARES[0], SIZE);
        let texel = |v: f32| ((v / SQUARES[0].size + 0.5) * SIZE as f32) as usize;
        let at = |x: f32, z: f32| out[2 * (texel(z) * SIZE + texel(x)) + 1] as f32 / 255.0;
        assert!(out.len() == 2 * SIZE * SIZE && out[0] == 7);
        assert!(at(0.0, 0.0) < 0.3, "in the alley {}", at(0.0, 0.0));
        assert!((0.4..0.8).contains(&at(28.0, 0.0)), "before a wall {}", at(28.0, 0.0));
        assert!(at(300.0, 300.0) > 0.98, "in the open {}", at(300.0, 300.0));
        assert!((at(25.0, 0.0) - at(28.0, 0.0)).abs() < 0.2, "a dark seam inside the wall {}", at(25.0, 0.0));
        assert!(at(0.0, 200.0) < 0.7 && at(0.0, 215.0) > 0.9, "under the roof {}, beside it {}", at(0.0, 200.0), at(0.0, 215.0));
    }

    #[test]
    fn hulls_and_fills_cover_the_right_texels() {
        let mut points = [Vec2::new(1.0, 1.0), Vec2::new(5.0, 1.0), Vec2::new(5.0, 4.0), Vec2::new(1.0, 4.0), Vec2::new(3.0, 2.0)];
        let h = hull(&mut points);
        assert_eq!(h.len(), 4);
        let mut out = vec![0u8; 8 * 8];
        fill(&h, &mut out, 8, 0, |v| *v += 1);
        assert_eq!(out.iter().map(|v| *v as usize).sum::<usize>(), 12);
        assert_eq!((out[8 + 1], out[3 * 8 + 4], out[4 * 8 + 1]), (1, 1, 0));
        // The same polygon in two bands covers the same texels.
        let (mut a, mut b) = (vec![0u8; 8 * 2], vec![0u8; 8 * 6]);
        fill(&h, &mut a, 8, 0, |v| *v += 1);
        fill(&h, &mut b, 8, 2, |v| *v += 1);
        assert_eq!([a, b].concat(), out);
    }

    fn empty() -> Tile {
        Tile {
            key: "0,0".into(),
            bounds: Bounds { min_x: QUAY, min_z: 0.0, max_x: QUAY, max_z: 0.0 },
            roads: vec![],
            slabs: vec![],
            flats: vec![],
            boxes: vec![],
            trees: vec![],
            facades: vec![],
            sites: 0,
            houses: vec![],
            known: vec![],
            props: vec![],
            lamps: vec![],
            signal_poles: vec![],
        }
    }
    fn low(colour: u32, y: f32) -> BoxRow {
        BoxRow { centre: [0.0, y, 0.0], size: [20.0, 0.22, 30.0], yaw: 0.0, pitch: 0.0, colour, flags: 0, facade: -1 }
    }

    #[test]
    fn the_shader_knows_bare_land_and_the_rooms_behind_a_glass_front() {
        let retro = include_str!("../assets/sky/retro.wesl");
        let has = |text: String| assert!(retro.contains(&text), "the shader has no {text}");
        let [r, g, b] = rgb(GROUND);
        has(format!("const WASTE: vec3<f32> = vec3<f32>({r}.0, {g}.0, {b}.0) / 255.0;"));
        has(format!("const EARTH: u32 = {}u;", Layer::Ground as u8));
        // Two by two rooms on a tile of the glass front, see `Layer::Curtain`.
        let room = TILE / 2.0;
        has(format!("eye.xz, vec2<f32>(n.z, -n.x)) / {room:?}, eye.y / {room:?}, "));
        has(format!("(in.world.y - {CURB:?}) / 3.2)"));
    }

    #[test]
    fn a_lawn_is_grass_and_a_yard_is_no_roof() {
        let tile = empty();
        let top = |b: &BoxRow| {
            let top = box_paint(b, &tile).1;
            (top.layer, top.colour)
        };
        assert_eq!(top(&low(LAWN, 0.07)), (Layer::Grass as u8, rgb(GRASS)), "like the verge beside it");
        assert_eq!(top(&low(YARD, 0.07)).0, Layer::Asphalt as u8);
        assert!(DRIVES.iter().all(|c| top(&low(*c, 0.07)).0 == Layer::Pavement as u8));
        // The same colours on a house, and any other low box, are roofs.
        assert!([LAWN, YARD].iter().all(|c| top(&low(*c, 7.0)).0 == Layer::Membrane as u8));
        assert_eq!(top(&low(0xa9a69d, 0.07)).0, Layer::Membrane as u8);
    }

    #[test]
    fn a_block_has_pavement_all_round_and_its_own_ground_inside() {
        // Area by layer of what lies at the kerb's height.
        let floors = |x0: f32, z0: f32, kind: u8| {
            let mut tile = empty();
            tile.slabs = vec![Rect { x0, z0, x1: x0 + 250.0, z1: z0 + 90.0, kind }];
            let mut area = HashMap::<u8, f32>::new();
            for chunk in tile_chunks(&tile) {
                let at = chunk.mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
                let Some(VertexAttributeValues::Snorm8x4(normal)) = chunk.mesh.attribute(NORMAL_LAYER) else { panic!() };
                let all: Vec<usize> = chunk.mesh.indices().unwrap().iter().collect();
                for t in all.chunks_exact(3).filter(|t| normal[t[0]][1] == 127 && t.iter().all(|i| at[*i][1] == CURB)) {
                    let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(at[t[k]]));
                    *area.entry(normal[t[0]][3] as u8).or_default() += (b - a).cross(c - a).length() / 2.0;
                }
            }
            area
        };
        let whole = 250.0 * 90.0;
        let rim = whole - (250.0 - 2.0 * RIM) * (90.0 - 2.0 * RIM);
        for (x0, z0, own) in [(20.0, -200.0, Layer::Grass), (-300.0, -200.0, Layer::Asphalt)] {
            let area = floors(x0, z0, SLAB_BLOCK);
            let [paved, inner] = [Layer::Pavement, own].map(|l| area.get(&(l as u8)).copied().unwrap_or(0.0));
            assert!((paved - rim).abs() < 1.0 && (inner - (whole - rim)).abs() < 2.0, "{own:?}: {area:?}");
        }
        // The south is paved throughout, and so is a pavement that is only that.
        for (x0, z0, kind) in [(20.0, 100.0, SLAB_BLOCK), (20.0, -200.0, 1)] {
            let area = floors(x0, z0, kind);
            assert!(area.len() == 1 && (area[&(Layer::Pavement as u8)] - whole).abs() < 2.0, "{area:?}");
        }
    }

    /// `OPENCITY_CITY=<folder of the city> cargo test --release -- --ignored --nocapture probe_hidden_faces`: what the pass that leaves
    /// out hidden faces costs over all the tiles of the city, in milliseconds.
    #[test]
    #[ignore = "a measurement"]
    fn probe_hidden_faces() {
        let folder = oc_platform::env::var("OPENCITY_CITY").unwrap_or("assets/imported/city-export".into());
        let city = oc_city::export::City::read(std::path::Path::new(&folder)).unwrap();
        let (mut total, mut boxes) = (0.0f32, 0);
        for tile in &city.tiles {
            let drawn = drawn_boxes(tile);
            boxes += drawn.len();
            let begun = std::time::Instant::now();
            std::hint::black_box(hidden_faces(&drawn));
            total += begun.elapsed().as_secs_f32() * 1000.0;
        }
        println!("hidden faces: {boxes} boxes in {} tiles took {total:.1} ms in all", city.tiles.len());
    }

    fn a_box(centre: [f32; 3], size: [f32; 3]) -> BoxRow {
        BoxRow { centre, size, yaw: 0.0, pitch: 0.0, colour: 0x8a8070, flags: 0, facade: -1 }
    }

    #[test]
    fn a_wall_between_two_abutting_boxes_is_not_drawn_and_a_partly_covered_one_stays() {
        // Two walls that meet face to face: the face between them is in both boxes, and nobody sees it.
        let (x, y) = (a_box([0.0, 1.0, 0.0], [2.0, 2.0, 2.0]), a_box([2.0, 1.0, 0.0], [2.0, 2.0, 2.0]));
        let hidden = hidden_faces(&[&x, &y]);
        assert_eq!(hidden, vec![PLUS_BIT[0], MINUS_BIT[0]], "the two faces between them are hidden, and nothing else");
        // A neighbour that covers only the lower half of the face leaves the whole face: no hole may open in the wall.
        let low = a_box([2.0, 0.5, 0.0], [2.0, 1.0, 2.0]);
        assert_eq!(hidden_faces(&[&x, &low])[0] & PLUS_BIT[0], 0, "a partly covered face stays");
        // Its neighbour's face, on the other hand, lies wholly inside the wall's face and is hidden.
        assert_ne!(hidden_faces(&[&x, &low])[1] & MINUS_BIT[0], 0, "the neighbour's face is inside the wall's face");
        assert_eq!(hidden_faces(&[&x])[0], 0, "a box by itself hides none of its faces");
        // A box turned by a different yaw is not in the same plane, whatever its size.
        let turned = BoxRow { yaw: 0.5, ..a_box([2.0, 1.0, 0.0], [2.0, 2.0, 2.0]) };
        assert_eq!(hidden_faces(&[&x, &turned])[0], 0, "a turned neighbour does not cover a face");
    }

    #[test]
    fn a_face_on_a_tile_border_stays_while_the_neighbour_is_in_another_tile() {
        // `tile_chunks` hides faces among one tile's boxes only, so a box across the border never hides a face: the face is drawn.
        // When the neighbour is gone, the face is still drawn, and a rebuild of the tile that has it (`forget_cleared` rebuilds
        // every tile whose bounds touch the cleared ground) finds it whole again.
        let (x, y) = (a_box([0.0, 1.0, 0.0], [2.0, 2.0, 2.0]), a_box([2.0, 1.0, 0.0], [2.0, 2.0, 2.0]));
        assert_eq!(hidden_faces(&[&x]), vec![0], "tile A alone: x's face on the border is drawn");
        assert_eq!(hidden_faces(&[&y]), vec![0], "tile B alone: y's face on the border is drawn");
        assert_eq!(hidden_faces(&[&x, &y])[0] & PLUS_BIT[0], PLUS_BIT[0], "in one tile, the face between them is hidden");
        assert_eq!(hidden_faces(&[&x])[0] & PLUS_BIT[0], 0, "the face comes back once the neighbour is gone");
    }

    /// Feet hear the ground that eyes see: `oc_sound::steps` has the same rule in its own words.
    #[test]
    fn grass_sounds_like_grass_where_it_is_drawn() {
        use oc_sound::steps::{Ground, ground};
        let mut tile = empty();
        tile.bounds = Bounds { min_x: -500.0, max_x: 500.0, min_z: -500.0, max_z: 500.0 };
        tile.slabs = [(20.0, -200.0, 0), (-300.0, -200.0, 0), (20.0, 100.0, 0), (300.0, -200.0, 1)]
            .map(|(x0, z0, kind)| Rect { x0, z0, x1: x0 + 150.0, z1: z0 + 90.0, kind })
            .to_vec();
        let slabs = tile.slabs.clone();
        let city = City { tiles: vec![tile], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        for s in &slabs {
            let rim = |p: f32| if s.kind == SLAB_BLOCK { p } else { 0.0 };
            for (x, inner) in [(s.x0 + RIM - 0.2, false), (s.x0 + RIM + 0.2, rim(1.0) > 0.0), (s.x1 - RIM + 0.2, false)] {
                let drawn = inner && inside(s).layer == Layer::Grass as u8;
                let heard = ground(&city, Vec3::new(x, CURB, s.z0 + 40.0)) == Ground::Grass;
                assert_eq!(heard, drawn, "at {x} on {s:?}");
            }
        }
        for colour in [LAWN, YARD, DRIVES[0], DRIVES[1], 0xa9a69d] {
            let mut tile = empty();
            tile.bounds = Bounds { min_x: -500.0, max_x: 500.0, min_z: -500.0, max_z: 500.0 };
            tile.slabs = vec![Rect { x0: 100.0, z0: 100.0, x1: 300.0, z1: 200.0, kind: 0 }];
            let mut b = low(colour, 0.07);
            (b.centre[0], b.centre[2]) = (200.0, 150.0);
            let drawn = box_paint(&b, &tile).1.layer == Layer::Grass as u8;
            tile.boxes = vec![b];
            let city = City { tiles: vec![tile], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
            assert_eq!(ground(&city, Vec3::new(200.0, 0.2, 150.0)) == Ground::Grass, drawn, "{colour:x}");
        }
    }

    #[test]
    fn ground_is_split_without_gaps() {
        let mut area = 0.0;
        split(-70.0, -10.0, 130.0, 64.0, |_, r| area += (r[2] - r[0]) * (r[3] - r[1]));
        assert_eq!(area, 200.0 * 74.0);
    }
}
