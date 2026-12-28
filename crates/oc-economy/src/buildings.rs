//! What stands on the empty ground the economy uses: lock-ups, the booths of the dealer and the broker, the tow hut and painted marks. Plain boxes;
//! core draws them with the city's material and makes the solid ones solid.

use crate::{
    dealer,
    garage::{BAY_WIDTH, DEPTH, GARAGES, Garage, TOW_SPOT, WALL},
    house::HOUSES,
    places::{Bay, turned},
    respray::{self, Works},
};
use glam::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub centre: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    /// 0xRRGGBB.
    pub colour: u32,
    /// False only for paint on the ground.
    pub solid: bool,
}

const HEIGHT: f32 = 3.0;
const OPENING: f32 = 2.45;
const WALLS: u32 = 0x9e998f;
const ROOF: u32 = 0x4d4d4f;
const SHUTTER: u32 = 0x8c9499;
const BAND: u32 = 0xed8f29;
const FLOOR: u32 = 0x5c5c5e;
const WINDOW: u32 = 0x2b3a44;
const MARK: u32 = 0xd8d2bf;

/// Boxes in the frame of a front: x across, y up from the ground, z inwards.
struct Frame {
    at: Vec2,
    ground: f32,
    yaw: f32,
    blocks: Vec<Block>,
}
impl Frame {
    fn new(at: Vec2, ground: f32, yaw: f32) -> Frame {
        Frame { at, ground, yaw, blocks: Vec::new() }
    }
    fn put(&mut self, low: [f32; 3], high: [f32; 3], colour: u32) {
        let (low, high) = (Vec3::from(low), Vec3::from(high));
        let centre = Vec3::new(self.at.x, self.ground, self.at.y) + turned((low + high) / 2.0, self.yaw);
        let size = high - low;
        self.blocks.push(Block { centre, size, yaw: self.yaw, colour, solid: size.y > 0.05 });
    }
}

/// Nothing for one that the city has built.
pub fn garage(g: &Garage, ground: f32) -> Vec<Block> {
    if g.front.is_some() {
        return Vec::new();
    }
    let mut f = Frame::new(g.door, ground, g.yaw);
    let w = g.width() / 2.0;
    f.put([-w, 0.0, 0.0], [-w + WALL, HEIGHT, DEPTH], WALLS);
    f.put([w - WALL, 0.0, 0.0], [w, HEIGHT, DEPTH], WALLS);
    f.put([-w + WALL, 0.0, DEPTH - WALL], [w - WALL, HEIGHT, DEPTH], WALLS);
    f.put([-w - 0.1, HEIGHT, -0.15], [w + 0.1, HEIGHT + 0.18, DEPTH + 0.1], ROOF);
    f.put([-w + WALL, OPENING, 0.0], [w - WALL, HEIGHT, WALL], BAND);
    f.put([-w + WALL, 0.0, 0.0], [w - WALL, 0.02, DEPTH - WALL], FLOOR);
    f.blocks
}

/// The shutter, rolled up by `open` from 0 to 1. Nothing is left of an open one.
pub fn shutter(g: &Garage, ground: f32, open: f32) -> Vec<Block> {
    let mut f = Frame::new(g.door, ground, g.yaw);
    let (w, top) = g.front.map_or((g.bays as f32 * BAY_WIDTH / 2.0, OPENING), |f| (f.x / 2.0, f.y));
    let foot = top * open;
    if top - foot > 0.06 {
        f.put([-w, foot, 0.06], [w, top, 0.16], SHUTTER);
    }
    f.blocks
}

/// A small office with a counter. `at` is the middle of its front, `yaw` looks inwards.
fn booth(at: Vec2, ground: f32, yaw: f32, width: f32, depth: f32) -> Vec<Block> {
    let mut f = Frame::new(at, ground, yaw);
    let (w, t) = (width / 2.0, 0.12);
    f.put([-w, 0.0, 0.0], [w, 1.05, 0.45], WALLS);
    f.put([-w, 0.0, 0.45], [-w + t, 2.4, depth], WALLS);
    f.put([w - t, 0.0, 0.45], [w, 2.4, depth], WALLS);
    f.put([-w + t, 0.0, depth - t], [w - t, 2.4, depth], WINDOW);
    f.put([-w, 1.05, 0.0], [-w + t, 2.4, 0.12], WALLS);
    f.put([w - t, 1.05, 0.0], [w, 2.4, 0.12], WALLS);
    f.put([-w - 0.15, 2.4, -0.35], [w + 0.15, 2.55, depth + 0.1], ROOF);
    f.put([-w, 2.55, -0.05], [w, 3.0, 0.07], BAND);
    f.blocks
}

/// White lines round a bay.
fn lines(bay: Bay, ground: f32) -> Vec<Block> {
    let mut f = Frame::new(bay.at, ground, bay.yaw);
    let (x, z, t) = (bay.half.x, bay.half.y, 0.12);
    f.put([-x, 0.005, -z], [-x + t, 0.02, z], MARK);
    f.put([x - t, 0.005, -z], [x, 0.02, z], MARK);
    f.put([-x, 0.005, -z], [x, 0.02, -z + t], MARK);
    f.put([-x, 0.005, z - t], [x, 0.02, z], MARK);
    f.blocks
}

/// A workshop with its shutter down, a door beside it, a board for its name and an apron with the bay. They work before the house.
fn workshop(w: &Works, ground: f32) -> Vec<Block> {
    let Some((front, walls)) = w.built else { return lines(w.bay, ground) };
    let mut f = Frame::new(front, ground, w.bay.yaw);
    f.put([-3.6, 0.0, 0.0], [3.6, 3.8, 7.0], walls);
    f.put([-3.75, 3.8, -0.15], [3.75, 4.0, 7.15], ROOF);
    f.put([-3.6, 0.0, -0.03], [3.6, 0.35, 0.0], ROOF);
    f.put([-3.0, 0.0, -0.05], [0.9, 2.75, 0.0], SHUTTER);
    for i in 1..9 {
        let y = i as f32 * 0.3;
        f.put([-3.0, y, -0.07], [0.9, y + 0.06, -0.05], ROOF);
    }
    f.put([1.7, 0.0, -0.05], [2.7, 2.1, 0.0], WINDOW);
    f.put([-2.6, 3.02, -0.1], [2.6, 3.62, 0.0], BAND);
    f.put([-3.6, 0.0, -9.2], [3.6, 0.012, 0.0], FLOOR);
    let mut bay = lines(w.bay, ground);
    // Over the apron.
    bay.iter_mut().for_each(|b| b.centre.y += 0.012);
    f.blocks.extend(bay);
    f.blocks
}

/// Everything but the shutters, by key. `ground` gives the height of the ground.
pub fn all(ground: impl Fn(Vec2) -> f32) -> Vec<(String, Vec<Block>)> {
    let mut out: Vec<_> = GARAGES.iter().map(|g| (format!("garage/{}", g.id), garage(g, ground(g.point(0.0, 1.0))))).collect();
    out.extend(HOUSES.iter().map(|h| (format!("house/{}", h.id), h.blocks())));
    out.retain(|(_, blocks)| !blocks.is_empty());
    let front = dealer::BOOTH + Vec2::new(1.6, 0.0);
    let mut lot = booth(front, ground(front), -FRAC_PI_2, 2.6, 3.2);
    lot.extend(lines(dealer::SELL_BAY, ground(dealer::SELL_BAY.at)));
    lot.extend(lines(dealer::DELIVERY, ground(dealer::DELIVERY.at)));
    for i in 0..dealer::STANDS.len() {
        let (at, yaw) = dealer::stand(i);
        lot.extend(lines(Bay { at, half: Vec2::new(1.6, 3.2), yaw }, ground(at)));
    }
    out.push(("dealer".into(), lot));
    let front = Vec2::new(258.5, 144.8);
    let mut tow = booth(front, ground(front), 0.0, 2.8, 2.4);
    tow.extend(lines(TOW_SPOT, ground(TOW_SPOT.at)));
    out.push(("tow-lot".into(), tow));
    let front = Vec2::new(586.0, 62.0);
    out.push(("broker".into(), booth(front, ground(front), -FRAC_PI_2, 2.6, 3.2)));
    out.extend(respray::all().iter().map(|w| (w.key.into(), workshop(w, ground(w.bay.at)))));
    out
}

/// Places no parked car may block: point and radius.
pub fn kept_clear() -> Vec<(Vec2, f32)> {
    let mut out = vec![(Vec2::new(228.0, 257.2), 6.5), (Vec2::new(222.0, 257.2), 4.0)];
    out.extend((0..7).map(|i| (Vec2::new(212.719 + 6.0 * i as f32, 126.2), 5.0)));
    out.extend(GARAGES.iter().map(|g| (g.point(0.0, -5.2), 6.5)));
    out.extend(HOUSES.iter().filter(|h| h.built.is_some()).map(|h| (h.at(0.0, -3.0), 4.0)));
    out.extend(respray::all().iter().filter(|w| w.built.is_some()).map(|w| (w.bay.at, 6.5)));
    // The way from the tow lot to the street.
    out.push((TOW_SPOT.at + crate::places::heading(PI) * 16.0, 6.5));
    out
}
