//! The crew's scaffold: a deck band round the house at every storey, and one switchback tower at a corner to reach it.
//!
//! The way for a worker is fixed in shape. From the gate it goes on the ground to the foot of the tower (`stages::route_on`), climbs
//! the tower storey by storey at its fixed points, steps onto the deck ring at the top, and goes round the ring corner by corner to the
//! spot. Coming down is the same list backwards. No general three-dimensional planning is done.

use crate::plots::Plot;
use crate::shape::{Part, Piece, Role, STOREY, Tag, shape};
use crate::shells::Build;
use crate::stages::route_on;

/// The colour of the scaffold steel, and of the wooden planks on the deck and the treads.
pub const STEEL_C: u32 = 0x8a9096;
const WOOD_C: u32 = 0x9c7a4e;
/// Thickness of a deck plank or a tread, and half the width of a steel tube (about 7 cm across).
const BOARD: f32 = 0.05;
const POST_HALF: f32 = 0.035;
/// The rail and the toe board on the outer edge of the deck, and the height of the toe board.
const RAIL_H: f32 = 1.0;
const TOE_H: f32 = 0.15;
/// A base plate under each post: a square of this half width, and its thickness.
const PLATE_HALF: f32 = 0.15;
const PLATE_T: f32 = 0.02;
/// Inside the flights, as `stair_tower`: the walking width of each flight, and the gap between the two.
const FLIGHT_W: f32 = 0.8;
const GAP: f32 = 0.05;
const LANDING: f32 = 0.9;
const RUN_A: f32 = 0.3;
const RUN_B: f32 = 0.2625;
const TREADS_A: usize = 7;
const TREADS_B: usize = 8;
const BAND_IN: f32 = 0.3;
const BAND_OUT: f32 = 1.3;
/// The width of the strip on the outer edge of the deck that carries the rail, the toe board and the ledgers.
const STRIP: f32 = 0.07;

/// The deck levels for a build: one for each storey above the ground, and one for a house with no storey yet. Nothing for no shell.
pub fn levels(build: &Build) -> u8 {
    if build.shell.is_none() { 0 } else { build.floors.max(1) }
}

/// The scaffold for a build on the plot: the deck band round the house and the stair tower at its front-left corner, for each level.
/// Tagged by level. Empty when the build has no shell.
pub fn pieces(plot: &Plot, build: &Build) -> Vec<Piece> {
    let walls: Vec<Piece> = shape(plot, build).pieces.into_iter().filter(|p| p.part.role == Role::Wall).collect();
    let Some(env) = envelope(&walls) else { return Vec::new() };
    let corner = tower_corner(env);
    let mut out = Vec::new();
    for j in 1..=levels(build) {
        out.extend(deck(env, j));
        out.extend(tower(corner, j));
    }
    out
}

/// Planks and treads are wood, the tubes are steel.
fn part(role: Role, min: [f32; 3], max: [f32; 3]) -> Part {
    let colour = if matches!(role, Role::Slab | Role::Stair) { WOOD_C } else { STEEL_C };
    Part { role, min, max, colour }
}

/// A box in plot coordinates, from (u0, v0) to (u1, v1), between the heights y0 and y1.
fn block(role: Role, u: [f32; 2], y: [f32; 2], v: [f32; 2]) -> Part {
    part(role, [u[0], y[0], v[0]], [u[1], y[1], v[1]])
}

/// The deck band for the level `j`: boards round the house, at the height of the storey's floor, with posts down to the ground.
fn deck(env: [f32; 4], j: u8) -> Vec<Piece> {
    let [u0, u1, v0, v1] = env;
    let top = j as f32 * STOREY;
    let y = [top - BOARD, top];
    let tag = Tag::Scaffold(j);
    let mut out = Vec::new();
    let boards = [
        ([u0 - BAND_OUT, u1 + BAND_OUT], [v1 + BAND_IN, v1 + BAND_OUT]),
        ([u0 - BAND_OUT, u1 + BAND_OUT], [v0 - BAND_OUT, v0 - BAND_IN]),
        ([u0 - BAND_OUT, u0 - BAND_IN], [v0 - BAND_IN, v1 + BAND_IN]),
        ([u1 + BAND_IN, u1 + BAND_OUT], [v0 - BAND_IN, v1 + BAND_IN]),
    ];
    for (u, v) in boards {
        out.push(Piece { tag, part: block(Role::Slab, u, y, v) });
    }
    // The outer edge of each side: a rail at waist height and a toe board at the deck, both on a strip of the outer edge.
    let strips = [
        ([u0 - BAND_OUT, u1 + BAND_OUT], [v1 + BAND_OUT - STRIP, v1 + BAND_OUT]),
        ([u0 - BAND_OUT, u1 + BAND_OUT], [v0 - BAND_OUT, v0 - BAND_OUT + STRIP]),
        ([u0 - BAND_OUT, u0 - BAND_OUT + STRIP], [v0 - BAND_OUT, v1 + BAND_OUT]),
        ([u1 + BAND_OUT - STRIP, u1 + BAND_OUT], [v0 - BAND_OUT, v1 + BAND_OUT]),
    ];
    for (u, v) in strips {
        out.push(Piece { tag, part: block(Role::Trim, u, [top + RAIL_H - STRIP, top + RAIL_H], v) });
        out.push(Piece { tag, part: block(Role::Trim, u, [top, top + TOE_H], v) });
    }
    // Posts at the corners of the band's centre line and at the middle of each side, down to the ground, each with a base plate,
    // and a ledger tube at every metre of height below the deck on the outer edge of each side.
    // The posts stand on the outer edge, where the rail, the toe board and the ledgers are fixed to them.
    let m = BAND_OUT;
    let mu = (u0 + u1) / 2.0;
    let mv = (v0 + v1) / 2.0;
    for [x, z] in
        [[u0 - m, v0 - m], [u1 + m, v0 - m], [u1 + m, v1 + m], [u0 - m, v1 + m], [mu, v0 - m], [mu, v1 + m], [u0 - m, mv], [u1 + m, mv]]
    {
        out.push(Piece {
            tag,
            part: block(Role::Trim, [x - POST_HALF, x + POST_HALF], [0.0, top + RAIL_H], [z - POST_HALF, z + POST_HALF]),
        });
        out.push(Piece {
            tag,
            part: block(Role::Trim, [x - PLATE_HALF, x + PLATE_HALF], [0.0, PLATE_T], [z - PLATE_HALF, z + PLATE_HALF]),
        });
    }
    for h in [1.0_f32, 2.0] {
        if h < top - BOARD {
            for (u, v) in strips {
                out.push(Piece { tag, part: block(Role::Trim, u, [h - POST_HALF, h + POST_HALF], v) });
            }
        }
    }
    out
}

/// The stair tower for the storey above the floor `j`, as `stair_tower` lays it out, from the corner. Local x runs away from the house,
/// local z across it; the tower's own storey starts at the floor `base`.
fn tower(corner: [f32; 2], j: u8) -> Vec<Piece> {
    let base = (j - 1) as f32 * STOREY;
    let rise = STOREY / 15.0;
    let tag = Tag::Scaffold(j);
    let zb = -(FLIGHT_W * 2.0 + GAP) * 0.5;
    let za = zb + FLIGHT_W;
    let zc = za + GAP;
    let zd = zc + FLIGHT_W;
    // Plot coordinates of the tower's local box (x0..x1 along, z0..z1 across), between the heights y0 and y1.
    let at = |role: Role, x: [f32; 2], z: [f32; 2], y: [f32; 2]| -> Part {
        block(role, [corner[0] + z[0], corner[0] + z[1]], y, [corner[1] - x[1], corner[1] - x[0]])
    };
    let mut out = Vec::new();
    let mut push = |part: Part| out.push(Piece { tag, part });
    // The floor landing at the foot of the storey.
    push(at(Role::Stair, [0.0, LANDING], [zb, zd], [base - BOARD, base]));
    // Each tread and landing stands on a stringer down to the ground, on its outer edge (the carrier of the step, as in a steel stair).
    let stringer = |x: [f32; 2], z: [f32; 2], top: f32| at(Role::Trim, x, [z[0], z[0] + STRIP], [0.0, top]);
    // Flight A: treads from the floor up to the half landing, on the outer edge.
    let a_end = LANDING + TREADS_A as f32 * RUN_A;
    for k in 0..TREADS_A {
        let x0 = LANDING + k as f32 * RUN_A;
        let top = base + (k + 1) as f32 * rise;
        push(at(Role::Stair, [x0, x0 + RUN_A], [zb, za], [top - BOARD, top]));
        push(stringer([x0, x0 + RUN_A], [zb, za], top - BOARD));
    }
    // The half landing, and the flight B treads from it back to the next floor.
    let mid = base + TREADS_A as f32 * rise;
    push(at(Role::Stair, [a_end, a_end + LANDING], [zb, zd], [mid - BOARD, mid]));
    for k in 0..TREADS_B {
        let x1 = a_end - k as f32 * RUN_B;
        let top = mid + (k + 1) as f32 * rise;
        push(at(Role::Stair, [x1 - RUN_B, x1], [zc, zd], [top - BOARD, top]));
        push(stringer([x1 - RUN_B, x1], [zd - STRIP, zd], top - BOARD));
    }
    // Posts down the outer edges of the flights and the landing.
    for (x, z) in [
        ([LANDING, a_end], zb),
        ([a_end, a_end + LANDING], zb),
        ([a_end, a_end + LANDING], zd - POST_HALF * 2.0),
        ([LANDING, a_end], zd - POST_HALF * 2.0),
    ] {
        push(at(Role::Trim, x, [z, z + POST_HALF * 2.0], [base, mid - BOARD]));
    }
    out
}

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

/// The distance round the ring from corner 0 to each corner, and the whole way round.
fn lengths(corners: &[[f32; 2]; 4]) -> ([f32; 5], f32) {
    let mut cum = [0.0f32; 5];
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        cum[i + 1] = cum[i] + ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    }
    (cum, cum[4])
}

/// The way on the deck ring, at height `y`, from one point to another, the shorter way round. It passes the corners on the way, and
/// ends at `to` (turning in from the centre line to it, when it stands off the line).
fn ring_path(env: [f32; 4], from: [f32; 2], to: [f32; 2], y: f32) -> Vec<Way> {
    let corners = ring(env);
    let (cum, total) = lengths(&corners);
    let (s, _) = perimeter(&corners, from);
    let (t, q) = perimeter(&corners, to);
    let ccw = (t - s).rem_euclid(total);
    let cw = total - ccw;
    let mut out = Vec::new();
    let mut passed: Vec<(f32, [f32; 2])> = if ccw <= cw {
        (0..4).map(|i| ((cum[i] - s).rem_euclid(total), corners[i])).filter(|(d, _)| *d > 1e-3 && *d < ccw - 1e-3).collect()
    } else {
        (0..4).map(|i| ((s - cum[i]).rem_euclid(total), corners[i])).filter(|(d, _)| *d > 1e-3 && *d < cw - 1e-3).collect()
    };
    passed.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.extend(passed.into_iter().map(|(_, c)| Way { at: c, y }));
    if (q[0] - to[0]).abs() + (q[1] - to[1]).abs() > 1e-3 {
        out.push(Way { at: q, y });
    }
    out.push(Way { at: to, y });
    out
}

/// The top landing of the tower at a storey: the plan point where the flights meet the deck ring.
fn landing(corner: [f32; 2]) -> [f32; 2] {
    [corner[0], corner[1] - 0.45]
}

/// How many storeys up a height is (0 on the ground).
fn storeys(y: f32) -> u32 {
    (y / STOREY).round().max(0.0) as u32
}

/// The way from a point at height `from_y` to `to` at height `to_y`, in plot coordinates.
///
/// On the ground it is `route_on`. Up the tower it climbs the fixed points for each storey from the foot, then goes round the deck ring
/// to the spot. Down, it comes round the ring to the tower's top and goes down the same points backwards. Empty when there is no way on
/// the ground.
pub fn route_from(plot: &Plot, standing: &[Piece], machines: &[Part], from: [f32; 2], from_y: f32, to: [f32; 2], to_y: f32) -> Vec<Way> {
    let env = envelope(standing).unwrap_or([-plot.wide / 2.0, plot.wide / 2.0, -plot.deep / 2.0, plot.deep / 2.0]);
    let corner = tower_corner(env);
    let (now, top) = (storeys(from_y), storeys(to_y));
    if now > 0 && now == top {
        return ring_path(env, from, to, to_y);
    }
    let ground = |at: [f32; 2], goal: [f32; 2]| -> Vec<Way> {
        route_on(plot, standing, machines, at, goal).into_iter().map(|at| Way { at, y: 0.0 }).collect()
    };
    let mut out = Vec::new();
    // Where the walk on the ground begins: the foot of the tower, or the point itself when it is on the ground already.
    let mut at = from;
    if now > 0 {
        // Down: round the ring to the top landing, then the tower's points backwards to the foot.
        out.extend(ring_path(env, from, landing(corner), from_y));
        for k in (0..now).rev() {
            out.extend(climb(corner, k as f32 * STOREY).into_iter().rev());
        }
        out.push(Way { at: landing(corner), y: 0.0 });
        at = landing(corner);
    }
    if top == 0 {
        let mut way = ground(at, to);
        if way.is_empty() && at != to {
            return Vec::new();
        }
        out.append(&mut way);
        return out;
    }
    // Up: on the ground to the foot, the tower's points for each storey, then round the ring to the spot.
    let foot = landing(corner);
    let mut way = ground(at, foot);
    if way.is_empty() && at != foot {
        return Vec::new();
    }
    out.append(&mut way);
    for k in 0..top {
        out.extend(climb(corner, k as f32 * STOREY));
    }
    out.extend(ring_path(env, landing(corner), to, to_y));
    out
}

/// The way from `gate` to `to` on the ground, and up the tower to `y` for a spot above it: `route_from` for a walker who starts on the
/// ground.
pub fn route(plot: &Plot, standing: &[Piece], machines: &[Part], gate: [f32; 2], to: [f32; 2], y: f32) -> Vec<Way> {
    route_from(plot, standing, machines, gate, 0.0, to, y)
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
