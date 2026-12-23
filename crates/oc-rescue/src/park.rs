//! Where rescue vehicles stop: at the side of the road, one behind the other, and further out when the street is full. One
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
/// From the end of a lane.
const JUNCTION: f32 = 5.5;
/// One without its crew keeps this much of its lane free before it and behind it: nearer to the junction nobody drives past it.
const TO_THE_END: f32 = 15.0;
const FROM_THE_START: f32 = 10.0;
/// All lanes of a road are within this of each other.
const ROAD: f32 = 13.0;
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
fn reach(car: &Plan, yaw: f32) -> Vec2 {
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

/// How well others get past a car that stands for long: 2 beside the lane, 1 in it, 0 too near to a junction.
pub fn passable(car: &Plan, lanes: &[&Path]) -> u8 {
    let own = lanes.iter().map(|lane| (lane.nearest(car.at), lane.length())).min_by(|a, b| a.0.1.total_cmp(&b.0.1));
    let Some(((s, off), length)) = own else { return 0 };
    let clear = s - car.half.y > FROM_THE_START && s + car.half.y < length - TO_THE_END;
    if clear { 1 + u8::from(off > STRIP / 2.0) } else { 0 }
}

/// Whether a car stands in a junction, or half in one: with its whole length it is beside none of the lanes.
pub fn crossing(car: &Plan, lanes: &[&Path]) -> bool {
    !lanes.iter().any(|lane| {
        let (s, off) = lane.nearest(car.at);
        let along = (lane.sample(s).1 - car.yaw).cos().abs() > 0.7;
        along && off < 5.0 && s - car.half.y > 0.0 && s + car.half.y < lane.length()
    })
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
            let inside = along > JUNCTION && along < lane.length() - JUNCTION;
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
    fn others_get_past_beside_the_lane_and_away_from_its_ends() {
        let roads = Roads::parse(&block()).unwrap();
        let lanes = roads.around(Vec2::new(0.0, -98.0), 1.0);
        let lane = lanes[0];
        let how = |s: f32, side: f32| {
            let (at, yaw) = lane.sample(s);
            passable(&Plan { at: at + right(yaw) * side, yaw, half: HALF }, &lanes)
        };
        let end = lane.length();
        assert_eq!([how(end / 2.0, STRIP), how(end / 2.0, 0.6), how(end - 16.0, 0.6), how(11.0, STRIP)], [2, 1, 0, 0]);
        assert_eq!([how(end - 18.0, 0.6), how(13.0, STRIP)], [1, 2]);
    }

    #[test]
    fn whoever_is_beside_no_lane_stands_in_the_junction() {
        let roads = Roads::parse(&block()).unwrap();
        let lanes = roads.around(Vec2::new(-90.0, -98.0), 20.0);
        let at = |x: f32, z: f32, yaw: f32| crossing(&Plan { at: Vec2::new(x, z), yaw, half: HALF }, &lanes);
        // The lanes begin at -90.
        assert!(at(-96.0, -96.0, FRAC_PI_2 * 1.5) && at(-89.0, -98.0, FRAC_PI_2));
        assert!(!at(-87.0, -98.0, FRAC_PI_2) && !at(-80.0, -95.1, FRAC_PI_2) && !at(-80.0, -98.0, -FRAC_PI_2));
        assert!(at(-80.0, -98.0, 0.0), "across the road");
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
}
