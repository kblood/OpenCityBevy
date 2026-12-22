//! Two or three police cars and a spike strip across the road, ahead of where the police believe the suspect is heading.

use crate::{ahead, right, roads::Roads, wrap};
use glam::Vec2;
use std::f32::consts::PI;

pub const FROM_STARS: u8 = 4;
const AHEAD: (f32, f32) = (95.0, 165.0);
const SPIKE_BACK: f32 = 14.0;
pub const SPIKE_DEPTH: f32 = 0.55;
/// Clear road wanted before a lane's end.
const END_ROOM: f32 = 9.0;
const OFFICER_BACK: f32 = 3.2;
const CAR_ANGLE: f32 = 68.0 * PI / 180.0;
/// Seconds between one block and the next, and how long one stands.
pub const COOLDOWN: f64 = 20.0;
pub const LIFETIME: f64 = 120.0;
/// It is over when the suspect is this far past it.
pub const PASSED: f32 = 35.0;
const HALF_LANE: f32 = 1.75;
const CAR_COVER: f32 = 4.4;
const ROW_GAP: (f32, f32) = (3.8, 5.0);
const START_REACH: f32 = 14.0;
const STEP: f32 = 5.0;

pub fn cars(stars: u8) -> usize {
    match stars {
        0..=3 => 0,
        4 => 2,
        _ => 3,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parked {
    pub at: Vec2,
    pub yaw: f32,
    pub heavy: bool,
    /// Where its officer stands, behind it.
    pub post: Vec2,
}

/// A spike strip: it lies square across the heading `yaw`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub at: Vec2,
    pub yaw: f32,
    pub length: f32,
}
impl Strip {
    pub fn covers(&self, p: Vec2) -> bool {
        let d = p - self.at;
        d.dot(ahead(self.yaw)).abs() <= SPIKE_DEPTH / 2.0 + 0.15 && d.dot(right(self.yaw)).abs() <= self.length / 2.0
    }
}

#[derive(Clone, Debug)]
pub struct Block {
    pub at: Vec2,
    /// The way the suspect comes.
    pub yaw: f32,
    pub width: f32,
    pub cars: Vec<Parked>,
    pub strip: Strip,
    /// The lanes it closes.
    pub lanes: Vec<String>,
}
impl Block {
    /// Metres that `p` is past the block.
    pub fn past(&self, p: Vec2) -> f32 {
        (p - self.at).dot(ahead(self.yaw))
    }
}

/// Straight on from `at` along `heading`, on the narrowest road within reach.
pub fn plan(roads: &Roads, at: Vec2, heading: f32, stars: u8, usable: impl Fn(&Block) -> bool) -> Option<Block> {
    if cars(stars) == 0 {
        return None;
    }
    let start = roads.nearest(at, Some(heading), true).filter(|s| s.off <= START_REACH)?;
    let (mut edge, mut s, mut gone) = (start.edge, start.s, 0.0);
    let mut best: Option<(f32, Block)> = None;
    for _ in 0..400 {
        if gone > AHEAD.1 {
            break;
        }
        let e = &roads.edges[edge];
        let length = e.path.length();
        if e.lane
            && gone >= AHEAD.0
            && s >= SPIKE_BACK + END_ROOM
            && s <= length - END_ROOM
            && let Some(block) = site(roads, edge, s, stars)
        {
            let score = block.width + (gone - (AHEAD.0 + AHEAD.1) / 2.0).abs() * 0.02;
            if best.as_ref().is_none_or(|b| score < b.0) && usable(&block) {
                best = Some((score, block));
            }
        }
        if length - s > STEP {
            (s, gone) = (s + STEP, gone + STEP);
            continue;
        }
        gone += length - s;
        let yaw = e.path.sample(length).1;
        let bend = |i: &usize| {
            let p = &roads.edges[*i].path;
            (p.sample(p.length()).1 - yaw).cos()
        };
        let Some(next) = roads.next(edge).iter().copied().max_by(|a, b| bend(a).total_cmp(&bend(b))).filter(|n| bend(n) > 0.3) else {
            break;
        };
        (edge, s) = (next, 0.0);
    }
    best.map(|b| b.1)
}

/// The block at `s` on a lane, or nothing when the road there will not take it.
fn site(roads: &Roads, lane: usize, s: f32, stars: u8) -> Option<Block> {
    let count = cars(stars);
    let (at, yaw) = roads.edges[lane].path.sample(s);
    let (f, r) = (ahead(yaw), right(yaw));
    // Every lane beside this one: its place across, and whether it runs the same way.
    let mut across: Vec<(f32, bool, usize)> = vec![];
    for (i, e) in roads.edges.iter().enumerate().filter(|(_, e)| e.lane) {
        if e.path.points()[0].distance(at) > e.path.length() + 13.0 {
            continue;
        }
        let (t, off) = e.path.nearest(at);
        let (p, y) = e.path.sample(t);
        let same = (y - yaw).cos();
        let square = (p - at).dot(f).abs() < 1.5 && t >= END_ROOM * 0.6 && t <= e.path.length() - END_ROOM * 0.6;
        if off <= 13.0 && same.abs() > 0.94 && square {
            across.push(((p - at).dot(r), same > 0.0, i));
        }
    }
    across.sort_by(|a, b| a.0.total_cmp(&b.0));
    // A wide gap is a median: only the suspect's side counts.
    while let Some(gap) = across.windows(2).position(|w| w[1].0 - w[0].0 > 6.5) {
        if across.iter().position(|a| a.2 == lane)? <= gap {
            across.truncate(gap + 1);
        } else {
            across.drain(..=gap);
        }
    }
    let (low, high) = (across.first()?.0 - HALF_LANE, across.last()?.0 + HALF_LANE);
    let width = high - low;
    if width > count as f32 * 4.6 * CAR_ANGLE.sin() + 3.2 {
        return None;
    }
    let heavy = count == 3;
    let row = if heavy { ROW_GAP.1 } else { ROW_GAP.0 };
    let two_rows = width / (count as f32) < CAR_COVER;
    let parked = (0..count).map(|i| {
        let beside = low + width * (i as f32 + 0.5) / count as f32;
        let further = if two_rows { (i % 2) as f32 * row } else { (i as f32 - (count as f32 - 1.0) / 2.0) * 0.8 };
        let p = at + r * beside + f * further;
        let turn = if i.is_multiple_of(2) { CAR_ANGLE } else { -CAR_ANGLE };
        Parked { at: p, yaw: wrap(yaw + turn), heavy: heavy && i == 1, post: p + f * OFFICER_BACK }
    });
    let (mut a, mut b) = (f32::INFINITY, f32::NEG_INFINITY);
    across.iter().filter(|l| l.1).for_each(|l| (a, b) = (a.min(l.0), b.max(l.0)));
    let strip = Strip { at: at + r * (a + b) / 2.0 - f * SPIKE_BACK, yaw, length: b - a + 2.0 * HALF_LANE - 0.3 };
    let lanes = across.iter().map(|l| roads.edges[l.2].id.clone()).collect();
    Some(Block { at, yaw, width, cars: parked.collect(), strip, lanes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::{Roads, tests::block};

    #[test]
    fn a_block_closes_the_road_ahead_with_a_strip_before_it() {
        let roads = Roads::parse(&block()).unwrap();
        let (at, heading) = (Vec2::new(-85.0, -98.0), PI / 2.0);
        assert!(plan(&roads, at, heading, 3, |_| true).is_none(), "not before four stars");
        for stars in [4, 5] {
            let b = plan(&roads, at, heading, stars, |_| true).unwrap();
            assert_eq!((b.cars.len(), b.lanes.len()), (cars(stars), 2));
            let gone = b.at.x - at.x;
            assert!((AHEAD.0 - 1.0..AHEAD.1).contains(&gone), "{gone}");
            assert!(b.past(at) < -90.0 && b.past(b.cars[0].post) > 2.0);
            // Nobody drives through: the cars reach across, and no two stand in each other.
            let half = Vec2::new(1.158, 2.383);
            for y in [-103.0, -101.0, -99.0, -97.0] {
                let shut = b
                    .cars
                    .iter()
                    .any(|c| crate::Plan { at: c.at, yaw: c.yaw, half }.cuts(Vec2::new(gone - 105.0, y), Vec2::new(gone - 65.0, y), 0.95));
                assert!(shut, "a gap at {y}");
            }
            assert!(b.strip.covers(Vec2::new(b.strip.at.x, -98.0)) && !b.strip.covers(Vec2::new(b.strip.at.x, -103.0)));
        }
        assert!(plan(&roads, at, heading, 4, |_| false).is_none());
    }
}
