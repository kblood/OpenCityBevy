//! Two trucks across a road, a main one where there is one, with staggered barriers before them and soldiers behind.

use crate::{
    ahead,
    facts::Kind,
    right,
    roads::{Path, Roads},
    wrap, yaw_of,
};
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

const NEAR: f32 = 120.0;
const FAR: f32 = 280.0;
const BEST: f32 = 170.0;
/// So much worse is any other street: it comes after every main road the same way. Downtown has no main road in reach.
const SIDE_STREET: f32 = 130.0;
/// Clear road wanted before a lane's end.
const END_ROOM: f32 = 12.0;
const HALF_LANE: f32 = 1.75;
const ANGLE: f32 = 76.0 * PI / 180.0;
/// The widest road two trucks close.
const WIDEST: f32 = 15.5;
const ROW: f32 = 5.0;
/// Lanes farther apart than the first have a median between them; beyond the second it is another road.
const MEDIAN: (f32, f32) = (6.5, 16.0);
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

/// The best place on a road away from `at`, rather ahead of somebody who drives along `heading`. Else how many it looked at.
pub fn plan(roads: &Roads, at: Vec2, heading: Option<f32>, usable: impl Fn(&Block) -> bool) -> Result<Block, usize> {
    let mut places: Vec<(f32, usize, f32)> = vec![];
    for (i, e) in roads.edges.iter().enumerate().filter(|(_, e)| e.lane) {
        let mut s = END_ROOM + BARRIERS_BEFORE;
        while s < e.path.length() - END_ROOM {
            let (p, yaw) = e.path.sample(s);
            let (to, far) = (p - at, p.distance(at));
            // The lane has to lead away from the player.
            if (NEAR..FAR).contains(&far) && to.dot(ahead(yaw)) > far * 0.6 {
                let ahead_of = heading.map_or(0.0, |h| 1.0 - to.dot(ahead(h)) / far);
                let street = if e.main { 0.0 } else { SIDE_STREET };
                places.push((ahead_of * 120.0 + (far - BEST).abs() + street, i, s));
            }
            s += 12.0;
        }
    }
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    let all = places.len();
    places.into_iter().filter_map(|(_, edge, s)| site(roads, edge, s)).find(|b| usable(b)).ok_or(all)
}

fn site(roads: &Roads, lane: usize, s: f32) -> Option<Block> {
    let (at, yaw) = roads.edges[lane].path.sample(s);
    let (f, r) = (ahead(yaw), right(yaw));
    // Every lane beside this one: how far across it runs.
    let mut across: Vec<(f32, usize)> = vec![];
    for (i, e) in roads.edges.iter().enumerate().filter(|(_, e)| e.lane) {
        if e.path.points()[0].distance(at) > e.path.length() + 32.0 {
            continue;
        }
        let (t, off) = e.path.nearest(at);
        let (p, y) = e.path.sample(t);
        if off <= 32.0 && (y - yaw).cos().abs() > 0.94 && (p - at).dot(f).abs() < 1.5 {
            across.push(((p - at).dot(r), i));
        }
    }
    across.sort_by(|a, b| a.0.total_cmp(&b.0));
    // The trucks close the side that leads away, and concrete the one over the median that leads back.
    let sides: Vec<&[(f32, usize)]> = across.chunk_by(|a, b| b.0 - a.0 <= MEDIAN.0).collect();
    let own = sides.iter().position(|s| s.iter().any(|a| a.1 == lane))?;
    let (across, first, last) = (sides[own], sides[own][0].0, sides[own][sides[own].len() - 1].0);
    let back = own.checked_sub(1).into_iter().chain([own + 1]).filter_map(|i| sides.get(i)).find(|s| {
        let near = (s[0].0 - last).max(first - s[s.len() - 1].0) < MEDIAN.1;
        let yaw_there = |path: &Path| path.sample(path.nearest(at).0).1;
        near && s.iter().all(|l| ahead(yaw_there(&roads.edges[l.1].path)).dot(f) < 0.0)
    });
    let (low, high) = (first - HALF_LANE, last + HALF_LANE);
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
    let rows = |low: f32, high: f32, apart: f32| {
        let count = ((high - low) / apart) as usize;
        (0..=count).map(move |i| {
            let beside = low + 0.6 + (high - low - 1.2) * i as f32 / count.max(1) as f32;
            (at + r * beside + f * (-BARRIERS_BEFORE + (i % 2) as f32 * 4.5), yaw)
        })
    };
    // No truck stands behind these, so nothing gets straight through them.
    let over = back.map(|b| (b[0].0 - HALF_LANE, b[b.len() - 1].0 + HALF_LANE));
    // Nor over the grass between the two: a row of its own, from the last concrete here to the first over there.
    let median = over.into_iter().flat_map(|(near, far)| {
        let (from, to) = if near > high { (high - 0.6, near + 0.6) } else { (far - 0.6, low + 0.6) };
        let parts = ((to - from) / 3.2).ceil();
        (1..parts as usize).map(move |i| (place(from + (to - from) * i as f32 / parts, 2.25 - BARRIERS_BEFORE), yaw))
    });
    let barriers = rows(low, high, 3.6).chain(over.into_iter().flat_map(|(low, high)| rows(low, high, 2.4))).chain(median).collect();
    let lanes = across.iter().chain(back.into_iter().copied().flatten()).map(|l| roads.edges[l.1].id.clone()).collect();
    Some(Block { at, yaw, trucks, posts, barriers, lanes })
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
        assert!(plan(&roads, at, None, |_| false).is_err_and(|looked_at| looked_at > 10));
    }

    #[test]
    fn a_main_road_comes_first_and_without_one_any_street_will_do() {
        let at = Vec2::new(-95.0, -98.0);
        // Only the road at the other end of the block is a main one.
        let main = r#""class":"arterial""#;
        let rows = |keep: &[&str]| -> String {
            let text = block();
            let rows = text.split_inclusive("},{\"id\"");
            rows.map(|r| if keep.iter().any(|k| r.contains(k)) { r.into() } else { r.replace(main, r#""class":"downtown""#) }).collect()
        };
        let mixed = Roads::parse(&rows(&["l23s", "l32s"])).unwrap();
        assert_eq!(mixed.edges.iter().filter(|e| e.main).count(), 2);
        let b = plan(&mixed, at, None, |_| true).unwrap();
        assert!(b.lanes.contains(&"l32".to_string()), "{b:?}");
        let none = Roads::parse(&rows(&[])).unwrap();
        assert!(none.edges.iter().all(|e| !e.main));
        assert_eq!(plan(&none, at, None, |_| true).unwrap().lanes.len(), 2);
    }

    /// The real city, where it has been fetched: wherever somebody is in its streets, and whichever way they look.
    #[test]
    fn there_is_a_place_for_it_from_every_street_of_the_real_city() {
        let folder = std::env::var_os("OC_CITY")
            .map_or(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/imported/city-export"), std::path::PathBuf::from);
        if !folder.exists() {
            return;
        }
        let land = oc_city::collide::World::from_city(&oc_city::export::City::read(&folder).unwrap());
        let roads = Roads::parse(&std::fs::read_to_string(folder.join("graph.json")).unwrap()).unwrap();
        let half = Vec2::new(Kind::Truck.facts().size.x, Kind::Truck.facts().size.z) / 2.0 + 0.1;
        let streets = roads.edges.iter().filter(|e| e.lane).step_by(6).map(|e| e.path.sample(e.path.length() / 2.0).0);
        // Where the picture check starts, and where nothing was ever found.
        let from: Vec<Vec2> = [Vec2::new(250.0, 256.0), Vec2::new(234.0, 258.0)].into_iter().chain(streets).collect();
        let mut without = vec![];
        for at in &from {
            for look in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                let free = |b: &Block| {
                    let clear = |t: &(Vec2, f32)| land.rect_contact(t.0, ahead(t.1), half, 0.35, 1.5).is_none();
                    b.trucks.iter().all(|t| !crate::in_picture(Vec3::new(at.x, 2.0, at.y), look, t.0, 300.0) && clear(t))
                };
                if let Err(looked_at) = plan(&roads, *at, None, free) {
                    without.push((*at, look, looked_at));
                }
            }
        }
        assert!(from.len() > 50 && without.is_empty(), "{} of {}: {without:?}", without.len(), from.len() * 4);
    }

    #[test]
    fn on_a_boulevard_the_side_beyond_the_median_is_shut_too() {
        let row = |id: usize, z: f32, a: f32, b: f32| {
            format!(
                r#"{{"id":"b{id}","kind":"lane","from":"b{id}s","to":"b{id}e","path":[{{"x":{a},"z":{z}}},{{"x":{b},"z":{z}}}],"class":"arterial"}}"#
            )
        };
        // Two lanes out and two back with a median of 7 m, and another road 35 m off.
        let rows = [
            row(0, 5.0, 0.0, 400.0),
            row(1, 8.5, 0.0, 400.0),
            row(2, -5.5, 400.0, 0.0),
            row(3, -9.0, 400.0, 0.0),
            row(4, -44.0, 400.0, 0.0),
        ];
        let roads = Roads::parse(&format!(r#"{{"lanes":[{}]}}"#, rows.join(","))).unwrap();
        let b = plan(&roads, Vec2::new(20.0, 7.0), Some(PI / 2.0), |_| true).unwrap();
        assert_eq!(b.lanes.len(), 4, "{b:?}");
        assert!(b.trucks.iter().all(|t| t.0.y > 3.0), "{b:?}");
        // No car of 1.8 m goes straight through over there, nor over the median.
        for z in [2.4, 1.2, 0.0, -1.2, -2.4, -3.6, -4.7, -5.8, -7.2, -8.7, -9.8] {
            assert!(b.barriers.iter().any(|q| (q.0.y - z).abs() < BARRIER.x / 2.0 + 0.9), "a gap at {z}: {b:?}");
        }
    }
}
