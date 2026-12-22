//! Two trucks across a main road, with staggered barriers before them and soldiers behind.

use crate::{ahead, facts::Kind, right, roads::Roads, wrap, yaw_of};
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

const NEAR: f32 = 120.0;
const FAR: f32 = 280.0;
const BEST: f32 = 170.0;
/// Clear road wanted before a lane's end.
const END_ROOM: f32 = 12.0;
const HALF_LANE: f32 = 1.75;
const ANGLE: f32 = 76.0 * PI / 180.0;
/// The widest road two trucks close.
const WIDEST: f32 = 15.5;
const ROW: f32 = 5.0;
const BARRIERS_BEFORE: f32 = 13.0;
pub const BARRIER: Vec3 = Vec3::new(2.2, 0.95, 0.6);
/// It is given up when the player is this far past it, or after this long.
pub const PASSED: f32 = 40.0;
pub const LIFETIME: f64 = 150.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub at: Vec2,
    /// The way the player would come.
    pub yaw: f32,
    pub trucks: [(Vec2, f32); 2],
    /// Where each of the soldiers stands, behind the trucks.
    pub posts: [Vec2; 4],
    /// Concrete barriers, each with its middle on the ground and its yaw.
    pub barriers: Vec<(Vec2, f32)>,
    /// The lanes it closes, for traffic.
    pub lanes: Vec<String>,
}
impl Block {
    /// Metres that `p` is past the block.
    pub fn past(&self, p: Vec2) -> f32 {
        (p - self.at).dot(ahead(self.yaw))
    }
}

/// The best place on a main road away from `at`, rather ahead of somebody who drives along `heading`.
pub fn plan(roads: &Roads, at: Vec2, heading: Option<f32>, usable: impl Fn(&Block) -> bool) -> Option<Block> {
    let mut places: Vec<(f32, usize, f32)> = vec![];
    for (i, e) in roads.edges.iter().enumerate().filter(|(_, e)| e.lane && e.main) {
        let mut s = END_ROOM + BARRIERS_BEFORE;
        while s < e.path.length() - END_ROOM {
            let (p, yaw) = e.path.sample(s);
            let (to, far) = (p - at, p.distance(at));
            // The lane has to lead away from the player.
            if (NEAR..FAR).contains(&far) && to.dot(ahead(yaw)) > far * 0.6 {
                let ahead_of = heading.map_or(0.0, |h| 1.0 - to.dot(ahead(h)) / far);
                places.push((ahead_of * 120.0 + (far - BEST).abs(), i, s));
            }
            s += 12.0;
        }
    }
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    places.into_iter().take(60).filter_map(|(_, edge, s)| site(roads, edge, s)).find(|b| usable(b))
}

fn site(roads: &Roads, lane: usize, s: f32) -> Option<Block> {
    let (at, yaw) = roads.edges[lane].path.sample(s);
    let (f, r) = (ahead(yaw), right(yaw));
    // Every lane beside this one: how far across it runs.
    let mut across: Vec<(f32, usize)> = vec![];
    for (i, e) in roads.edges.iter().enumerate().filter(|(_, e)| e.lane) {
        if e.path.points()[0].distance(at) > e.path.length() + 16.0 {
            continue;
        }
        let (t, off) = e.path.nearest(at);
        let (p, y) = e.path.sample(t);
        if off <= 16.0 && (y - yaw).cos().abs() > 0.94 && (p - at).dot(f).abs() < 1.5 {
            across.push(((p - at).dot(r), i));
        }
    }
    across.sort_by(|a, b| a.0.total_cmp(&b.0));
    // A wide gap is a median: they close the side that leads away.
    while let Some(gap) = across.windows(2).position(|w| w[1].0 - w[0].0 > 6.5) {
        if across.iter().position(|a| a.1 == lane)? <= gap {
            across.truncate(gap + 1);
        } else {
            across.drain(..=gap);
        }
    }
    let (low, high) = (across.first()?.0 - HALF_LANE, across.last()?.0 + HALF_LANE);
    let width = high - low;
    if width > WIDEST {
        return None;
    }
    let place = |beside: f32, on: f32| at + r * beside + f * on;
    // On a narrow road one stands behind the other.
    let row = if width < 2.0 * Kind::Truck.facts().size.z * ANGLE.sin() { ROW } else { 0.0 };
    let quarter = |i: f32| low + width * (0.25 + 0.5 * i);
    let trucks = [(place(quarter(0.0), 0.0), wrap(yaw + ANGLE)), (place(quarter(1.0), row), wrap(yaw - ANGLE))];
    let posts = [0.1, 0.4, 0.6, 0.9].map(|t| place(low + width * t, row + 3.6));
    // Two staggered rows: a small car can wind through, slowly.
    let count = (width / 3.6) as usize;
    let barriers = (0..=count).map(|i| {
        let beside = low + 0.6 + (width - 1.2) * i as f32 / count.max(1) as f32;
        (place(beside, -BARRIERS_BEFORE + (i % 2) as f32 * 4.5), yaw)
    });
    let lanes = across.iter().map(|l| roads.edges[l.1].id.clone()).collect();
    Some(Block { at, yaw, trucks, posts, barriers: barriers.collect(), lanes })
}

/// Which way a post looks.
pub fn face(block: &Block, post: Vec2) -> f32 {
    yaw_of(block.at - ahead(block.yaw) * 40.0 - post)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Plan, roads::tests::block};

    #[test]
    fn a_roadblock_closes_a_main_road_ahead_and_keeps_its_soldiers_behind_the_trucks() {
        let roads = Roads::parse(&block()).unwrap();
        let at = Vec2::new(-85.0, -98.0);
        let b = plan(&roads, at, Some(PI / 2.0), |_| true).unwrap();
        assert!(b.at.x > 30.0 && (b.at.y + 98.0).abs() < 6.0 && b.lanes.len() == 2, "{b:?}");
        assert!(b.past(at) < -NEAR && b.posts.iter().all(|p| b.past(*p) > 3.0));
        let half = Vec2::new(1.25, 3.65);
        for y in [-103.0, -101.0, -99.0, -97.0] {
            let shut = b
                .trucks
                .iter()
                .any(|t| Plan { at: t.0, yaw: t.1, half }.cuts(Vec2::new(b.at.x - 11.0, y), Vec2::new(b.at.x + 12.0, y), 0.9));
            assert!(shut, "a gap at {y}");
        }
        assert!(b.posts.iter().all(|p| b.trucks.iter().all(|t| !Plan { at: t.0, yaw: t.1, half }.holds(*p, 0.35))));
        assert!(plan(&roads, at, None, |_| false).is_none());
    }
}
