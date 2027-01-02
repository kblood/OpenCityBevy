//! The crew's scaffold: a deck band round the house at every storey, and one switchback tower at a corner to reach it.
//!
//! The way for a worker is fixed in shape. From the gate it goes on the ground to the foot of the tower (`stages::route_on`), climbs
//! the tower storey by storey at its fixed points, steps onto the deck ring at the top, and goes round the ring corner by corner to the
//! spot. Coming down is the same list backwards. No general three-dimensional planning is done.

use crate::plots::Plot;
use crate::shape::{Piece, STOREY};
use crate::stages::route_on;

/// The deck band's centre line, from the house envelope.
pub const BAND_MID: f32 = 0.8;
/// The deck band's width, from the inner edge to the outer edge, is twice this.
pub const BAND_HALF: f32 = 0.5;
/// Tread rise and the flights, as in `stair_tower`: seven treads to the half landing, then eight to the floor.
const RISE: f32 = STOREY / 15.0;
const FLIGHT_A_TREADS: f32 = 7.0;

/// A point on the way, in plot coordinates, at a height in metres above the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    pub at: [f32; 2],
    pub y: f32,
}

/// The house footprint, in plot coordinates: (u0, u1, v0, v1). `None` when nothing stands.
pub fn envelope(standing: &[Piece]) -> Option<[f32; 4]> {
    let mut out: Option<[f32; 4]> = None;
    for p in standing {
        let b = &p.part;
        out = Some(match out {
            None => [b.min[0], b.max[0], b.min[2], b.max[2]],
            Some(e) => [e[0].min(b.min[0]), e[1].max(b.max[0]), e[2].min(b.min[2]), e[3].max(b.max[2])],
        });
    }
    out
}

/// The four corners of the deck band's centre line, counter-clockwise from the one at the front-left of the house.
pub fn ring(env: [f32; 4]) -> [[f32; 2]; 4] {
    let [u0, u1, v0, v1] = env;
    let m = BAND_MID;
    [[u0 - m, v0 - m], [u1 + m, v0 - m], [u1 + m, v1 + m], [u0 - m, v1 + m]]
}

/// The corner where the tower stands: the ring corner at the front-left of the house.
pub fn tower_corner(env: [f32; 4]) -> [f32; 2] {
    ring(env)[0]
}

/// The tower's points for one storey, from the corner: the foot on the ground, then the flights, in the order they are walked up.
/// Local x runs away from the house (as `stair_tower`), local z across it; the foot and the landings sit at x = 0.45.
fn climb(corner: [f32; 2], base: f32) -> [Way; 4] {
    let at = |x: f32, z: f32| [corner[0] + z, corner[1] - x];
    [
        Way { at: at(2.0, -0.45), y: base + 3.5 * RISE },
        Way { at: at(3.45, 0.0), y: base + FLIGHT_A_TREADS * RISE },
        Way { at: at(2.0, 0.45), y: base + 7.5 * RISE },
        Way { at: at(0.45, 0.0), y: base + STOREY },
    ]
}

/// Perimeter position of a point on the ring, measured from corner 0 going round in the order of `ring`. The point is taken to its
/// nearest side, and is then the projection on it.
fn perimeter(corners: &[[f32; 2]; 4], p: [f32; 2]) -> (f32, [f32; 2]) {
    let mut best: (f32, f32, [f32; 2]) = (f32::INFINITY, 0.0, p);
    let mut along = 0.0;
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let len2 = d[0] * d[0] + d[1] * d[1];
        let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len2).clamp(0.0, 1.0);
        let q = [a[0] + d[0] * t, a[1] + d[1] * t];
        let dist = (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2);
        if dist < best.0 {
            best = (dist, along + t * len2.sqrt(), q);
        }
        along += len2.sqrt();
    }
    (best.1, best.2)
}

/// Points along the ring from corner 0 to the spot, the shorter way round, at height `y`. The last point is the spot itself.
fn round(env: [f32; 4], spot: [f32; 2], y: f32) -> Vec<Way> {
    let corners = ring(env);
    // cum[i] is the distance along the ring from corner 0 to corner i.
    let mut cum = [0.0f32; 5];
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        cum[i + 1] = cum[i] + ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    }
    let total = cum[4];
    let (forward, q) = perimeter(&corners, spot);
    let mut out = Vec::new();
    if forward <= total - forward {
        // Counter-clockwise: corners 1, 2, 3 that come before the spot.
        for i in 1..4 {
            if cum[i] < forward {
                out.push(Way { at: corners[i], y });
            }
        }
    } else {
        // Clockwise from corner 0: corners 3, 2, 1 that come before the spot the other way round.
        for i in (1..4).rev() {
            if cum[i] > forward {
                out.push(Way { at: corners[i], y });
            }
        }
    }
    // The spot may stand a little off the centre line: then the way turns in from the line to it.
    if (q[0] - spot[0]).abs() + (q[1] - spot[1]).abs() > 1e-3 {
        out.push(Way { at: q, y });
    }
    out.push(Way { at: spot, y });
    out
}

/// The way from `gate` to `to`, in plot coordinates, at the height `y` of `to`.
///
/// On the ground it is `route_on`. Above the ground it runs: the way on the ground to the tower's foot, the tower's points for each
/// storey up to `y`, then round the deck ring to the spot. Empty when there is no way on the ground.
pub fn route(plot: &Plot, standing: &[Piece], machines: &[crate::shape::Part], gate: [f32; 2], to: [f32; 2], y: f32) -> Vec<Way> {
    if y < 0.5 {
        return route_on(plot, standing, machines, gate, to).into_iter().map(|at| Way { at, y: 0.0 }).collect();
    }
    let env = envelope(standing).unwrap_or([-plot.wide / 2.0, plot.wide / 2.0, -plot.deep / 2.0, plot.deep / 2.0]);
    let corner = tower_corner(env);
    let mut out: Vec<Way> = route_on(plot, standing, machines, gate, corner).into_iter().map(|at| Way { at, y: 0.0 }).collect();
    if out.is_empty() {
        return out;
    }
    let storeys = (y / STOREY).round().max(1.0) as u32;
    for k in 0..storeys {
        out.extend(climb(corner, k as f32 * STOREY));
    }
    out.extend(round(env, to, storeys as f32 * STOREY));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::PLOTS;
    use crate::shape::shape;
    use crate::shells::{Build, Roof, Shell};

    fn largest(plot: &Plot) -> Vec<Piece> {
        shape(plot, &Build { shell: Some(Shell::L), floors: 1, roof: Some(Roof::Pitched), ..Build::default() }).pieces
    }

    fn gate(plot: &Plot) -> [f32; 2] {
        [0.0, -plot.deep / 2.0 - 0.5]
    }

    /// How far a point is from the deck ring's centre line.
    fn off_ring(env: [f32; 4], p: [f32; 2]) -> f32 {
        let (_, q) = perimeter(&ring(env), p);
        ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt()
    }

    #[test]
    fn a_worker_goes_up_the_tower_and_round_the_deck_to_every_side() {
        for plot in PLOTS.iter() {
            let standing = largest(plot);
            let env = envelope(&standing).expect("a house");
            let [u0, u1, v0, v1] = env;
            let m = BAND_MID;
            let c = ring(env);
            let targets = [
                [(u0 + u1) / 2.0, v0 - m],
                [u1 + m, (v0 + v1) / 2.0],
                [(u0 + u1) / 2.0, v1 + m],
                [u0 - m, (v0 + v1) / 2.0],
                c[2],
                [u0 - m + 0.3, v0 - m],
            ];
            for level in [STOREY, 2.0 * STOREY] {
                for t in targets {
                    let way = route(plot, &standing, &[], gate(plot), t, level);
                    assert!(!way.is_empty(), "{}: no way to {t:?} at {level}", plot.id);
                    assert_eq!(way[0].y, 0.0, "{}: does not start on the ground", plot.id);
                    let last = way.last().unwrap();
                    assert_eq!(last.at, t, "{}: does not end at the spot", plot.id);
                    assert!((last.y - level).abs() < 1e-4, "{}: ends at {} not {level}", plot.id, last.y);
                    // Nothing on the way goes through the house.
                    assert!(
                        way.iter().all(|w| !(w.at[0] > u0 && w.at[0] < u1 && w.at[1] > v0 && w.at[1] < v1)),
                        "{}: a way to {t:?} goes through the house",
                        plot.id
                    );
                    // Heights only go up on the way, and the deck points are at the level asked for.
                    let ground = way.iter().take_while(|w| w.y == 0.0).count();
                    let tower = 4 * (level / STOREY).round() as usize;
                    let deck = &way[ground + tower..];
                    assert!(way[ground..].windows(2).all(|w| w[1].y >= w[0].y - 1e-4), "{}: goes down on the way up", plot.id);
                    assert!(deck.iter().all(|w| (w.y - level).abs() < 1e-4), "{}: the deck is not at {level}", plot.id);
                    // Each step on the deck stays on the band, so nobody walks across the house or off the scaffold.
                    for pair in deck.windows(2) {
                        let mid = [(pair[0].at[0] + pair[1].at[0]) / 2.0, (pair[0].at[1] + pair[1].at[1]) / 2.0];
                        assert!(off_ring(env, mid) <= BAND_HALF + 1e-3, "{}: {mid:?} is off the deck", plot.id);
                    }
                }
            }
        }
    }

    #[test]
    fn the_way_down_is_the_way_up_backwards() {
        let plot = PLOTS[0];
        let standing = largest(&plot);
        let t = tower_corner(envelope(&standing).unwrap());
        let up = route(&plot, &standing, &[], gate(&plot), [t[0] + 1.0, t[1] + 1.0], 2.0 * STOREY);
        let mut down: Vec<Way> = up.iter().rev().cloned().collect();
        assert_eq!(down[0].at, [t[0] + 1.0, t[1] + 1.0]);
        assert_eq!(down.last().unwrap().y, 0.0);
        assert!(down.iter().any(|w| (w.y - 2.0 * STOREY).abs() < 1e-4));
        down.dedup();
    }
}
