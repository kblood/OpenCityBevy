//! Where police cars that arrive stop: at the side of the road, one behind the other, and further out when the street is full. One
//! lane stays open for whoever comes next.

use crate::{Plan, ahead, right, roads::Path};
use glam::Vec2;

/// Free road before and behind a car that stands, and behind one that has to pull in from its lane.
const GAP: f32 = 3.5;
const PULL_IN: f32 = 7.0;
/// Half of the width it takes to drive through.
const PASSAGE: f32 = 1.4;
/// For so far on both sides of a standing car the same lane is open.
const WEAVE: f32 = 20.0;
/// From where a lane begins: whoever comes out of the junction behind the car has room to stop there. And from where it ends.
const JUNCTION: (f32, f32) = (12.0, 8.0);
/// All lanes of a road are within this of each other.
pub const ROAD: f32 = 13.0;
const STEP: f32 = 2.0;
/// Ways to stand, in metres from the middle of the outer lane towards the kerb: in the parking strip, else as near to it as fits.
const STRIP: f32 = 2.9;
const BESIDE: [f32; 4] = [STRIP, 0.6, 0.3, 0.0];

/// A place to stop on a path.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub car: Plan,
    /// Metres along the path, and to the right of it.
    pub s: f32,
    pub side: f32,
}

/// What stands on the road already.
#[derive(Clone, Copy, Debug)]
pub struct Stands {
    pub car: Plan,
    /// For long: not somebody in the traffic who drives on in a moment.
    pub stays: bool,
}

/// How far a car reaches to the sides and to the ends as seen along `yaw`.
pub(crate) fn reach(car: &Plan, yaw: f32) -> Vec2 {
    let turn = ahead(car.yaw - yaw).abs();
    Vec2::new(car.half.x * turn.y + car.half.y * turn.x, car.half.x * turn.x + car.half.y * turn.y)
}

/// Whether `other` is in the place of `car`, or nearer than `front` and `back` to its ends.
pub fn meets(car: &Plan, other: &Plan, front: f32, back: f32) -> bool {
    let (q, half) = (car.local(other.at), car.half + reach(other, car.yaw));
    q.x.abs() < half.x + 0.15 && q.y < half.y + front && q.y > -half.y - back
}

/// How far along the lane a car stands in the way, if it does.
fn closes(lane: &Path, car: &Plan) -> Option<f32> {
    let (s, off) = lane.nearest(car.at);
    (off < PASSAGE + reach(car, lane.sample(s).1).x).then_some(s)
}

/// Whether a car that stands like this shuts a street: together with what else stands there it leaves no lane open, or it is in a lane
/// where that comes out of a junction or goes into one, and nobody has the room to go round it.
pub fn shuts(car: &Plan, lanes: &[&Path], standing: &[Stands]) -> bool {
    let near = lanes.iter().map(|lane| (lane, lane.nearest(car.at))).min_by(|a, b| a.1.1.total_cmp(&b.1.1));
    let Some((lane, (s, _))) = near else { return false };
    let yaw = lane.sample(s).1;
    let road = lanes.iter().map(|lane| (lane, lane.nearest(car.at)));
    let road = road.filter(|(lane, (along, off))| *off < ROAD && (lane.sample(*along).1 - yaw).cos().abs() > 0.9);
    let road: Vec<(&&Path, f32, bool)> = road.map(|(lane, (along, _))| (lane, along, closes(lane, car).is_some())).collect();
    let mouth = |lane: &Path, along: f32| along < JUNCTION.0 || along > lane.length() - JUNCTION.1;
    let jammed = |lane: &Path, along: f32| {
        standing.iter().filter(|c| c.stays).filter_map(|c| closes(lane, &c.car)).any(|j| (j - along).abs() <= WEAVE)
    };
    road.iter().any(|r| r.2 && mouth(r.0, r.1)) || road.iter().any(|r| r.2) && road.iter().all(|r| r.2 || jammed(r.0, r.1))
}

/// Only for a probe: how far each lane of the road is, what the car takes of it, and what else shuts it.
pub fn told(car: &Plan, lanes: &[&Path], standing: &[Stands]) -> String {
    let mut all = vec![];
    for lane in lanes {
        let (along, off) = lane.nearest(car.at);
        if off >= ROAD {
            continue;
        }
        let needs = PASSAGE + reach(car, lane.sample(along).1).x;
        let jams = standing.iter().filter(|c| c.stays).filter_map(|c| Some((c.car.at, closes(lane, &c.car)?)));
        let jams: Vec<String> = jams.filter(|j| (j.1 - along).abs() <= WEAVE).map(|j| format!("{:.1} at {:.1}", j.0, j.1)).collect();
        let yaw = lane.sample(along).1;
        all.push(format!(
            "lane yaw {yaw:.2} at {along:.1} of {:.1}, off {off:.2} needs {needs:.2} closed {} jams {jams:?}",
            lane.length(),
            off < needs
        ));
    }
    all.join("; ")
}

/// The first place to stop on `path`, looking back from `last` to `first` metres. `lanes` are those of the roads there, `strips` the
/// parking strips.
pub fn find(
    path: &Path,
    (first, last): (f32, f32),
    half: Vec2,
    lanes: &[&Path],
    strips: &[(Vec2, Vec2)],
    standing: &[Stands],
    usable: impl Fn(&Plan) -> bool,
) -> Option<Place> {
    let jams = |lane: &&Path| standing.iter().filter(|c| c.stays).filter_map(|c| closes(lane, &c.car)).collect::<Vec<f32>>();
    let jams: Vec<Vec<f32>> = lanes.iter().map(jams).collect();
    let in_strip = |p: Vec2| {
        strips.iter().any(|(a, b)| {
            let (way, d) = ((*b - *a).normalize_or_zero(), p - *a);
            let along = d.dot(way);
            (half.y..a.distance(*b) - half.y).contains(&along) && (d - way * along).length() < 0.7
        })
    };
    let steps = ((last - first) / STEP).floor();
    (0..=steps as i32).filter(|_| steps >= 0.0).map(|i| last - i as f32 * STEP).find_map(|s| {
        let (p, yaw) = path.sample(s);
        // The lanes of this road: which, how far along it, how far to the right.
        let road = lanes.iter().enumerate().filter_map(|(i, lane)| {
            let (along, off) = lane.nearest(p);
            let (q, runs) = lane.sample(along);
            let inside = along > JUNCTION.0 && along < lane.length() - JUNCTION.1;
            (off < ROAD && inside && (runs - yaw).cos().abs() > 0.9).then(|| (i, along, (q - p).dot(right(yaw))))
        });
        let road: Vec<(usize, f32, f32)> = road.collect();
        if !road.iter().any(|r| r.2.abs() < PASSAGE) {
            return None;
        }
        let (left, right_most) = road.iter().fold((0.0f32, 0.0f32), |a, r| (a.0.min(r.2), a.1.max(r.2)));
        // Against the traffic the nearer kerb is on the left.
        let (edge, out) = if right_most <= -left { (right_most, 1.0) } else { (left, -1.0) };
        BESIDE.iter().find_map(|beside| {
            let side = edge + beside * out;
            let car = Plan { at: p + right(yaw) * side, yaw, half };
            let back = if side.abs() > 1.0 { PULL_IN } else { GAP };
            let fits = (*beside != STRIP || in_strip(car.at)) && !standing.iter().any(|c| meets(&car, &c.car, GAP, back));
            let open = |r: &(usize, f32, f32)| closes(lanes[r.0], &car).is_none() && jams[r.0].iter().all(|j| (j - r.1).abs() > WEAVE);
            (fits && road.iter().any(open) && usable(&car)).then_some(Place { car, s, side })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::{Roads, tests::block};
    use std::f32::consts::FRAC_PI_2;

    const HALF: Vec2 = Vec2::new(1.158, 2.383);

    fn arrive(from: Vec2, yaw: f32, strips: &[(Vec2, Vec2)], standing: &[Stands]) -> Option<Place> {
        let roads = Roads::parse(&block()).unwrap();
        let path = roads.way(from, yaw, Vec2::new(0.0, -94.0)).unwrap();
        let lanes = roads.around(path.end().unwrap(), 110.0);
        find(&path, (0.0, path.length() - 8.0), HALF, &lanes, strips, standing, |_| true)
    }

    #[test]
    fn a_full_street_leaves_a_lane_open_and_later_cars_stop_further_out() {
        // The lanes of this road are at z = -98 to the east and -102 to the west.
        let mut standing: Vec<Stands> = vec![];
        for i in 0..8 {
            let west = i % 2 == 0;
            let (from, yaw) = if west { (Vec2::new(-85.0, -98.0), FRAC_PI_2) } else { (Vec2::new(85.0, -102.0), -FRAC_PI_2) };
            let place = arrive(from, yaw, &[], &standing).unwrap();
            assert!(standing.iter().all(|c| !meets(&place.car, &c.car, 2.0, 2.0)), "{i}: in somebody else's place");
            assert!((place.car.at.y + if west { 97.4 } else { 102.6 }).abs() < 0.1, "{i}: not at the kerb but at {}", place.car.at);
            assert!(place.car.at.x.abs() >= 7.9 + (i / 2) as f32 * 8.0, "{i}: at {}", place.car.at);
            standing.push(Stands { car: place.car, stays: true });
        }
        for x in -85..85 {
            let shut = |z: f32| standing.iter().any(|c| (c.car.at.x - x as f32).abs() < 8.0 && (c.car.at.y - z).abs() < 2.5);
            assert!(!(shut(-98.0) && shut(-102.0)), "nobody gets past x = {x}");
        }
    }

    #[test]
    fn nobody_parks_where_the_traffic_comes_out_of_a_junction() {
        let roads = Roads::parse(&block()).unwrap();
        // Round the corner at (100, -100), and 40 m up the next street, which begins at z = -90.
        let path = roads.way(Vec2::new(60.0, -98.0), FRAC_PI_2, Vec2::new(98.0, -50.0)).unwrap();
        let lanes = roads.around(path.end().unwrap(), 110.0);
        for last in (0..30).map(|i| path.length() - i as f32 * 2.0) {
            let place = find(&path, (0.0, last), HALF, &lanes, &[], &[], |_| true).unwrap();
            let at = place.car.at;
            assert!(at.y >= -78.1 || at.x <= 82.1, "at {at}");
            assert!(!roads.junction(&place.car), "at {at}");
        }
    }

    #[test]
    fn it_stops_before_a_street_that_is_shut_and_uses_the_parking_strip() {
        let at = |x: f32, z: f32| Stands { car: Plan { at: Vec2::new(x, z), yaw: FRAC_PI_2, half: HALF }, stays: true };
        let from = Vec2::new(-85.0, -98.0);
        let place = arrive(from, FRAC_PI_2, &[], &[at(-20.0, -98.0), at(-20.0, -102.0)]).unwrap();
        assert!(place.car.at.x < -39.0, "{place:?}");
        // Against the traffic the kerb is on the other side.
        let place = arrive(Vec2::new(-85.0, -102.0), FRAC_PI_2, &[], &[]).unwrap();
        assert!((place.side + 0.6).abs() < 0.1 && (place.car.at.y + 102.6).abs() < 0.1, "{place:?}");
        let strip = [(Vec2::new(-60.0, -95.1), Vec2::new(60.0, -95.1))];
        let place = arrive(from, FRAC_PI_2, &strip, &[at(-20.0, -102.0)]).unwrap();
        assert!((place.car.at - Vec2::new(-8.0, -95.1)).length() < 0.2, "{place:?}");
    }

    #[test]
    fn a_car_shuts_the_street_beside_another_one_and_where_the_lanes_begin_and_end() {
        let roads = Roads::parse(&block()).unwrap();
        // The lanes of this road are at z = -98 to the east and -102 to the west, from x = -90 to 90.
        let car = |x: f32, z: f32| Plan { at: Vec2::new(x, z), yaw: FRAC_PI_2, half: HALF };
        for (x, z, other, stays, shut) in [
            (0.0, -98.0, None, true, false),
            (0.0, -98.0, Some(-102.0), true, true),
            // Somebody in the traffic, who drives on.
            (0.0, -98.0, Some(-102.0), false, false),
            // Behind it in the same lane.
            (0.0, -98.0, Some(-98.0), true, false),
            // In the parking strip.
            (0.0, -95.1, Some(-102.0), true, false),
            (84.0, -98.0, None, true, true),
            (-80.0, -98.0, None, true, true),
            (-76.0, -98.0, None, true, false),
        ] {
            let lanes = roads.around(Vec2::new(x, z), ROAD);
            let standing: Vec<Stands> = other.map(|z| Stands { car: car(x + 12.0, z), stays }).into_iter().collect();
            assert_eq!(shuts(&car(x, z), &lanes, &standing), shut, "at {x}, {z} with {other:?}");
        }
        let lanes = roads.around(Vec2::new(0.0, -98.0), ROAD);
        let far = [Stands { car: car(24.0, -102.0), stays: true }];
        assert!(!shuts(&car(0.0, -98.0), &lanes, &far));
        // Across both lanes.
        assert!(shuts(&Plan { yaw: 0.3, ..car(0.0, -100.0) }, &lanes, &[]));
    }
}
