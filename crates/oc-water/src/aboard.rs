//! Ways over the deck of a boat that is big enough to walk about on: in over the side, to the helm or a seat, and off again. All
//! in the boat's frame, for the feet. What stands there is the model's solids.

use crate::{
    boat::{Boat, Landing, Model, Pose, Seat},
    water::{Sea, flat},
};
use glam::{Vec2, Vec3};

/// So high somebody lifts a foot without climbing.
const LIFTS: f32 = 0.45;
/// So much room there is beside the middle of somebody who squeezes past something.
const SLIM: f32 = 0.12;
const PIECE: f32 = 0.1;
/// Farther than this from the edge to dry land nobody steps.
const STRIDE: f32 = 2.4;

/// Whether one can stand up and walk about on it.
pub fn roomy(m: &Model) -> bool {
    m.walk.len() > 1
}

/// Whether somebody with their feet here is on the boat: on the deck, a bench or the roof.
pub fn on_board(m: &Model, feet: Vec3) -> bool {
    feet.x.abs() < m.size.x / 2.0 && feet.z.abs() < m.size.z / 2.0 && feet.y > m.deck_y - 0.3 && feet.y < m.deck_y + 4.0
}

/// The feet of somebody who walks through here: up on what is low enough to step on.
pub fn treads(m: &Model, feet: Vec3) -> Vec3 {
    let over = m.solids.iter().filter(|s| (feet.x - s.at.x).abs() < s.half.x && (feet.z - s.at.z).abs() < s.half.z);
    feet.with_y(over.map(|s| s.at.y + s.half.y).filter(|top| *top <= feet.y + LIFTS).fold(feet.y, f32::max))
}

/// Whether nothing stands between two places on the deck.
pub fn clear(m: &Model, from: Vec3, to: Vec3) -> bool {
    let pieces = (from.distance(to) / PIECE).ceil().max(1.0) as usize;
    (0..=pieces).map(|i| from.lerp(to, i as f32 / pieces as f32)).all(|p| {
        !m.solids.iter().any(|s| {
            let beside = (p.x - s.at.x).abs() < s.half.x + SLIM && (p.z - s.at.z).abs() < s.half.z + SLIM;
            beside && s.at.y + s.half.y > p.y + LIFTS && s.at.y - s.half.y < p.y + 1.5
        })
    })
}

/// How far along the way over the deck one comes onto it from here: at the nearest point with nothing before it.
fn joins(m: &Model, from: Vec3) -> (f32, bool) {
    let long: f32 = m.walk.windows(2).map(|w| w[0].distance(w[1])).sum();
    let pieces = (long / PIECE).ceil() as usize;
    let spots = (0..=pieces).map(|i| long * i as f32 / pieces as f32);
    let cost = |s: f32| flat(at(m, s)).distance(flat(from));
    let nearest = |free: bool| {
        let open = spots.clone().filter(|s| !free || clear(m, from, at(m, *s)));
        open.min_by(|a, b| cost(*a).total_cmp(&cost(*b)))
    };
    nearest(true).map_or_else(|| (nearest(false).unwrap_or(0.0), false), |s| (s, true))
}

/// The place so many metres along the way over the deck.
fn at(m: &Model, mut s: f32) -> Vec3 {
    for w in m.walk.windows(2) {
        let long = w[0].distance(w[1]);
        if s <= long {
            return w[0].lerp(w[1], s / long.max(1e-3));
        }
        s -= long;
    }
    m.walk[m.walk.len() - 1]
}

/// The way over the deck between two places on it.
fn between(m: &Model, from: f32, to: f32) -> Vec<Vec3> {
    let mut way = vec![at(m, from)];
    let mut corners: Vec<(f32, Vec3)> = Vec::new();
    let mut s = 0.0;
    for w in m.walk.windows(2) {
        s += w[0].distance(w[1]);
        if s > from.min(to) + 0.01 && s < from.max(to) - 0.01 {
            corners.push((s, w[1]));
        }
    }
    if to < from {
        corners.reverse();
    }
    way.extend(corners.into_iter().map(|c| c.1));
    way.push(at(m, to));
    way
}

/// The edge where one comes aboard from here, and where on the deck one is then.
pub fn over(m: &Model, from: Vec3) -> (Vec3, Vec3) {
    let ways = m.board.iter().map(|edge| {
        let (s, free) = joins(m, *edge);
        let inside = at(m, s);
        let far = 2.0 * flat(*edge).distance(flat(from)) + flat(*edge).distance(flat(inside)) + if free { 0.0 } else { 50.0 };
        (far, *edge, inside)
    });
    ways.min_by(|a, b| a.0.total_cmp(&b.0)).map_or((from, m.walk[0]), |w| (w.1, w.2))
}

/// Where one stands on the deck just inside the edge, before the step up onto it or after the step down.
pub fn foot(edge: Vec3, inside: Vec3) -> Vec3 {
    let way = flat(inside - edge);
    let by = way.normalize_or_zero() * 0.5f32.min(way.length());
    Vec3::new(edge.x + by.x, inside.y, edge.z + by.y)
}

/// Over the deck to a seat, from a place on it. It ends beside the seat, or on the spot where one stands at the helm.
pub fn to_seat(m: &Model, here: Vec3, seat: usize) -> Vec<Vec3> {
    let Seat { at: sits, pose, .. } = m.seats[seat];
    let feet = if seat == 0 { m.walk[m.walk.len() - 1] } else { sits.with_y(m.deck_y) };
    let mut way = between(m, joins(m, here).0, joins(m, feet).0);
    let last = way[way.len() - 1];
    way.push(if pose == Pose::Stand { sits } else { last.lerp(sits.with_y(last.y), 0.7) });
    way
}

/// From a seat to where one stands free on the deck beside it.
pub fn from_seat(m: &Model, seat: usize) -> Vec<Vec3> {
    let mut way = to_seat(m, m.walk[m.walk.len() - 1], seat);
    way.reverse();
    let end = way[way.len().min(2) - 1];
    vec![way[0], end]
}

/// From a place on the deck off the boat: the way to the edge, and where one stands on dry land in the world. `None` if there is
/// only water beside it.
pub fn ashore(boat: &Boat, m: &Model, here: Vec3, sea: &Sea) -> Option<(Vec<Vec3>, Vec3)> {
    let from = joins(m, here).0;
    let ways = m.board.iter().filter_map(|edge| {
        let (s, free) = joins(m, *edge);
        let Landing::Ashore(lands) = boat.leave_from(m, *edge, sea) else { return None };
        let step = flat(boat.place(*edge)).distance(flat(lands));
        (free && step < STRIDE).then(|| {
            let mut way = between(m, from, s);
            way.push(foot(*edge, at(m, s)));
            way.push(*edge);
            (length(&way) + step, way, lands)
        })
    });
    ways.min_by(|a, b| a.0.total_cmp(&b.0)).map(|w| (w.1, w.2))
}

/// From a place on the deck to the nearest edge, and a step past it in the world, from where one falls into the water.
pub fn overboard(boat: &Boat, m: &Model, here: Vec3) -> Option<(Vec<Vec3>, Vec3)> {
    let from = joins(m, here).0;
    let ways = m.board.iter().filter_map(|edge| {
        let (s, free) = joins(m, *edge);
        let foot = foot(*edge, at(m, s));
        free.then(|| {
            let mut way = between(m, from, s);
            way.extend([foot, *edge]);
            let out = flat(*edge - foot).normalize_or(flat(*edge).normalize_or_zero()) * 0.7;
            (length(&way), way, boat.place(*edge + Vec3::new(out.x, 0.0, out.y)))
        })
    });
    ways.min_by(|a, b| a.0.total_cmp(&b.0)).map(|w| (w.1, w.2))
}

/// How long a way is.
pub fn length(way: &[Vec3]) -> f32 {
    way.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// The place so many metres along a way, and which way it goes there.
pub fn along(way: &[Vec3], mut s: f32) -> (Vec3, Vec2) {
    for w in way.windows(2) {
        let long = w[0].distance(w[1]);
        if s <= long && long > 1e-4 {
            return (w[0].lerp(w[1], s / long), flat(w[1] - w[0]));
        }
        s -= long;
    }
    (way[way.len() - 1], Vec2::ZERO)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boats() -> Vec<Model> {
        let read = |id: &&str| {
            let path = format!("{}/../../assets/boats/{id}.json", env!("CARGO_MANIFEST_DIR"));
            Model::read(&std::fs::read_to_string(path).unwrap()).unwrap()
        };
        crate::berths::BOATS.iter().map(read).collect()
    }

    #[test]
    fn four_boats_are_big_enough_to_walk_about_on_and_nothing_stands_in_the_way_to_their_helms() {
        let big: Vec<Model> = boats().into_iter().filter(roomy).collect();
        assert_eq!(big.len(), 4);
        assert!(boats().iter().all(|m| roomy(m) == (m.size.z > 8.0)));
        for m in &big {
            for w in m.walk.windows(2) {
                assert!(clear(m, w[0], w[1]), "{}: {} to {}", m.id, w[0], w[1]);
            }
            for p in &m.walk {
                assert!(on_board(m, *p) && (treads(m, *p).y - p.y).abs() < 0.06, "{}: {p} is {}", m.id, treads(m, *p).y);
            }
            for side in [1.0, -1.0] {
                let quay = Vec3::new(side * (m.size.x / 2.0 + 0.6), 0.6, -2.0);
                let (edge, inside) = over(m, quay);
                assert!(edge.x * side > 0.0 && clear(m, edge, inside), "{} from {side}: {edge} to {inside}", m.id);
            }
            for seat in 0..m.seats.len() {
                let way = to_seat(m, m.walk[0], seat);
                // Some sit on a box or a bench, and that is the last bit.
                let on = if m.seats[seat].pose == Pose::Stand { way.len() } else { way.len() - 1 };
                assert!(way[..on].windows(2).all(|w| clear(m, w[0], w[1])), "{} seat {seat}: {way:?}", m.id);
                let back = from_seat(m, seat);
                assert!(back[0].distance(way[way.len() - 1]) < 0.01 && length(&back) < 1.5, "{} seat {seat}: {back:?}", m.id);
            }
        }
    }

    #[test]
    fn from_the_ferry_one_walks_ashore_at_every_landing() {
        let cruiser = boats().into_iter().find(|m| m.id == "heron_cruiser").unwrap();
        let sea = Sea::new(100.0, Vec2::new(2.0, 1.0), 0.0, 1.0);
        for stage in oc_city::outland::STAGES {
            // Three to four metres out from its middle the boat comes to rest, its bow to either end.
            for (out, yaw) in [(3.6, 0.0), (3.6, std::f32::consts::PI), (4.0, 0.0), (4.0, std::f32::consts::PI)] {
                let boat =
                    Boat::new(stage.at + stage.out * out, yaw + if stage.out.x == 0.0 { std::f32::consts::FRAC_PI_2 } else { 0.0 }, &sea);
                for seat in 1..4 {
                    let from = from_seat(&cruiser, seat);
                    let (_, lands) = ashore(&boat, &cruiser, from[1], &sea).unwrap_or_else(|| panic!("{stage:?} {out} {yaw} seat {seat}"));
                    assert!(flat(lands).distance(stage.at) < 3.8 && lands.y == oc_city::outland::STAGE_TOP, "{stage:?} {out}: {lands}");
                }
            }
        }
    }
}
