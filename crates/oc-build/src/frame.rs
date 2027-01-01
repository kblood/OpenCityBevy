//! Where things are in the world. A shape is in the plot's own frame; this turns a box of it into what the game draws and collides:
//! a centre, the size along the box's own axes, and the turn about `y` that those axes have in the world.
//!
//! The axes follow `oc-city`'s boxes: a box turned by `yaw` has its own `x` along `(cos, -sin)` and its own `z` along `(sin, cos)`,
//! in the world's `(x, z)`. Each plot's `at` says where its `u` and `v` go; `placed` checks that they agree (see the tests).

use crate::plots::Plot;
use crate::shape::Part;

/// A box in the world: its centre `[x, y, z]`, its size along its own axes, and its turn about `y`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub centre: [f32; 3],
    pub size: [f32; 3],
    pub yaw: f32,
}

/// The height of a plot's ground floor above the world's `y = 0`: the paving of every plot is at 0.16 m (measured by
/// `the_garden_lies_above_the_paving_of_every_plot`), and the plot is lifted a little over it, so that its floor is not under it.
pub const BASE: f32 = 0.17;

/// The world box of a part of a plot. A part that starts at the ground (`-0.02` to `0.05`) goes 5 cm into it, so that it does not
/// hover over the paving; every part is then lifted by `BASE`.
pub fn placed(plot: &Plot, part: &Part) -> Placed {
    let (cu, cv) = ((part.min[0] + part.max[0]) / 2.0, (part.min[2] + part.max[2]) / 2.0);
    let at = plot.at(cu, cv);
    // Where the plot's `u` points in the world: the box's own `x`.
    let du = plot.at(1.0, 0.0) - plot.at(0.0, 0.0);
    let yaw = (-du.y).atan2(du.x);
    let low = if (-0.02..=0.05).contains(&part.min[1]) { part.min[1] - 0.05 } else { part.min[1] };
    let (low, high) = (low + BASE, part.max[1] + BASE);
    Placed { centre: [at.x, (low + high) / 2.0, at.y], size: [part.max[0] - part.min[0], high - low, part.max[2] - part.min[2]], yaw }
}

/// The corners of a placed box on the ground, in the world's `(x, z)`, in the order of the four corners of its base.
pub fn corners(b: &Placed) -> [[f32; 2]; 4] {
    let (sin, cos) = b.yaw.sin_cos();
    let (hx, hz) = (b.size[0] / 2.0, b.size[2] / 2.0);
    [(-hx, -hz), (hx, -hz), (hx, hz), (-hx, hz)].map(|(lx, lz)| [b.centre[0] + lx * cos + lz * sin, b.centre[2] - lx * sin + lz * cos])
}

/// Where the sign of a plot stands: inside the plot, at its front-left corner, clear of the house and the driveway.
pub fn sign_spot(plot: &Plot) -> [f32; 2] {
    let p = plot.at(-plot.wide / 2.0 + 1.2, -plot.deep / 2.0 + 1.2);
    [p.x, p.y]
}

/// The sign of a plot: a post and a board, in the plot frame, at the spot `sign_spot` gives.
pub fn sign_parts(plot: &Plot, colour: u32, post: u32) -> Vec<Part> {
    use crate::shape::Role;
    let (u, v) = (-plot.wide / 2.0 + 1.2, -plot.deep / 2.0 + 1.2);
    vec![
        Part { role: Role::Wall, min: [u - 0.06, 0.0, v - 0.06], max: [u + 0.06, 1.9, v + 0.06], colour: post },
        Part { role: Role::Wall, min: [u - 0.7, 1.5, v - 0.05], max: [u + 0.7, 2.3, v + 0.05], colour },
    ]
}

/// The colour and height of a hedge along the side of a plot.
pub const HEDGE_C: u32 = 0x3e6b34;
pub const HEDGE_HIGH: f32 = 0.9;

/// Hedges just inside each side of a plot that has no stone wall there (`walls` is left, right), from the front to the back.
/// They are the garden, not the house: they are drawn with the house but not built or priced with it.
pub fn hedges(plot: &Plot, walls: [bool; 2]) -> Vec<Part> {
    use crate::shape::Role;
    let (hw, hd) = (plot.wide / 2.0, plot.deep / 2.0);
    let sides = [(-hw + 0.1, -hw + 0.5), (hw - 0.5, hw - 0.1)];
    sides
        .iter()
        .zip(walls)
        .filter(|(_, wall)| !wall)
        .map(|((a, b), _)| Part { role: Role::Boundary, min: [*a, 0.0, -hd], max: [*b, HEDGE_HIGH, hd], colour: HEDGE_C })
        .collect()
}

pub const GRASS_C: u32 = 0x5f9e45;
pub const PATH_C: u32 = 0xc9bfa6;
pub const DRIVE_C: u32 = 0x6b6e73;
/// The lawn is a flat slab, 2 cm over the plot's ground; the path and the drive lie 3 cm over it, so that they show. Those are
/// heights in the plot's own frame: `placed` lifts them by `BASE`, so the lawn is 2 cm over the paving (which is at 0.16 m).
pub const LAWN_HIGH: f32 = 0.02;
pub const TRACK_HIGH: f32 = 0.03;
/// Half the width of the path to the front door; the door is 1.1 m wide.
pub const PATH_HALF: f32 = 0.8;

/// A rectangle in the plot's `(u, v)`: its low corner and its high corner.
pub type Rect = ([f32; 2], [f32; 2]);

fn inside(p: [f32; 2], r: Rect) -> bool {
    p[0] > r.0[0] && p[0] < r.1[0] && p[1] > r.0[1] && p[1] < r.1[1]
}

/// The garage bays that are built, as `(u0, u1, v0)`: the bay's width across and the front `v` where its door stands.
pub fn bays(plot: &Plot, garages: u8) -> Vec<(f32, f32, f32)> {
    let hd = plot.deep / 2.0;
    crate::shells::GARAGE_SLOTS
        .iter()
        .take(garages as usize)
        .map(|(sign, a, b)| {
            let (u0, u1) = if *sign > 0.0 { (*a, *b) } else { (-*b, -*a) };
            (u0, u1, -hd + 0.5)
        })
        .collect()
}

/// The rectangles a garden must keep out of: the house and each built garage.
pub fn blocked(plot: &Plot, shell: crate::shells::Shell, garages: u8) -> Vec<Rect> {
    use crate::shape::{GARAGE_DEEP, front_v};
    let (w, d) = shell.size();
    let vf = front_v(plot);
    let mut out = vec![([-w / 2.0, vf], [w / 2.0, vf + d])];
    out.extend(bays(plot, garages).into_iter().map(|(u0, u1, v0)| ([u0, v0], [u1, v0 + GARAGE_DEEP])));
    out
}

/// The lawn: the plot's ground, with the house and the garages left out.
fn lawn(plot: &Plot, blocked: &[Rect]) -> Vec<Part> {
    use crate::shape::Role;
    let (hw, hd) = (plot.wide / 2.0, plot.deep / 2.0);
    let mut us = vec![-hw, hw];
    let mut vs = vec![-hd, hd];
    for r in blocked {
        us.extend([r.0[0], r.1[0]]);
        vs.extend([r.0[1], r.1[1]]);
    }
    for (axis, half) in [(&mut us, hw), (&mut vs, hd)] {
        axis.retain(|x| *x >= -half && *x <= half);
        axis.sort_by(|a, b| a.total_cmp(b));
        axis.dedup();
    }
    let mut out = Vec::new();
    for u in us.windows(2) {
        for v in vs.windows(2) {
            let c = [(u[0] + u[1]) / 2.0, (v[0] + v[1]) / 2.0];
            if blocked.iter().any(|r| inside(c, *r)) {
                continue;
            }
            out.push(Part { role: Role::Slab, min: [u[0], -0.02, v[0]], max: [u[1], LAWN_HIGH, v[1]], colour: GRASS_C });
        }
    }
    out
}

/// The garden of a built house: a lawn round the house and the garages, a path from the pavement to the front door, a drive from
/// the pavement to each built garage's own door, and hedges along the front and the back. The side hedges come from `hedges`.
/// The path and the drive are walked over, so they are slabs; the hedges are not.
pub fn garden(plot: &Plot, shell: crate::shells::Shell, garages: u8) -> Vec<Part> {
    use crate::shape::{Role, front_v};
    let (hw, hd) = (plot.wide / 2.0, plot.deep / 2.0);
    let vf = front_v(plot);
    let (_, d) = shell.size();
    let vb = vf + d;
    let blocked = blocked(plot, shell, garages);
    let bays = bays(plot, garages);
    // The lawn keeps out of the house, the garages, the path and the drives, so that no two of the slabs overlap.
    let mut keep = blocked.clone();
    keep.push(([-PATH_HALF, -hd], [PATH_HALF, vf]));
    keep.extend(bays.iter().map(|(u0, u1, v0)| ([*u0, -hd], [*u1, *v0])));
    let mut out = lawn(plot, &keep);
    // The drive covers each bay's full width and ends at its door, so that it leads to the door and not past it.
    for (u0, u1, v0) in &bays {
        out.push(Part { role: Role::Slab, min: [*u0, -0.02, -hd], max: [*u1, TRACK_HIGH, *v0], colour: DRIVE_C });
    }
    // The path comes straight from the pavement to the front wall, across the door.
    out.push(Part { role: Role::Slab, min: [-PATH_HALF, -0.02, -hd], max: [PATH_HALF, TRACK_HIGH, vf], colour: PATH_C });
    // The front hedge is cut where the path and each bay come through.
    let mut gaps: Vec<(f32, f32)> = vec![(-PATH_HALF, PATH_HALF)];
    gaps.extend(bays.iter().map(|(u0, u1, _)| (*u0, *u1)));
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (end, mut at) = (hw - 0.1, -hw + 0.1);
    let mut runs = Vec::new();
    for (a, b) in gaps {
        if a > at {
            runs.push((at, a.min(end)));
        }
        at = at.max(b);
    }
    if at < end {
        runs.push((at, end));
    }
    for (a, b) in runs {
        if b - a > 0.05 {
            out.push(Part { role: Role::Boundary, min: [a, 0.0, -hd + 0.1], max: [b, HEDGE_HIGH, -hd + 0.5], colour: HEDGE_C });
        }
    }
    // Across the back, if the house leaves room between it and the back edge.
    if vb < hd - 0.6 {
        out.push(Part { role: Role::Boundary, min: [-hw + 0.5, 0.0, hd - 0.5], max: [hw - 0.5, HEDGE_HIGH, hd - 0.1], colour: HEDGE_C });
    }
    out
}

/// The four strips round a plot's edge that show it is for sale or being built on: 0.3 m wide, just inside the edge.
pub fn outline(plot: &Plot, colour: u32) -> Vec<Part> {
    use crate::shape::Role;
    let (hw, hd, t) = (plot.wide / 2.0, plot.deep / 2.0, 0.3);
    let strip = |u: [f32; 2], v: [f32; 2]| Part { role: Role::Slab, min: [u[0], 0.02, v[0]], max: [u[1], 0.1, v[1]], colour };
    vec![strip([-hw, hw], [-hd, -hd + t]), strip([-hw, hw], [hd - t, hd]), strip([-hw, -hw + t], [-hd, hd]), strip([hw - t, hw], [-hd, hd])]
}

/// The edge of a bought plot with nothing built on it yet: a low post at each corner, and a string along each side between
/// the posts at knee height. The posts block the way; the string does not, so a person can still step over it.
pub fn edge(plot: &Plot, rail: u32, post: u32) -> Vec<Part> {
    use crate::shape::Role;
    // Thick enough to read from across the road: posts 0.3 m square and 1.2 m high, string 0.08 m thick at knee height.
    let (hw, hd, t) = (plot.wide / 2.0, plot.deep / 2.0, 0.3);
    let corner = |u: f32, v: f32| Part {
        role: Role::Wall,
        min: [u - t / 2.0, 0.0, v - t / 2.0],
        max: [u + t / 2.0, 1.2, v + t / 2.0],
        colour: post,
    };
    let string = |u: [f32; 2], v: [f32; 2]| Part { role: Role::Trim, min: [u[0], 0.6, v[0]], max: [u[1], 0.68, v[1]], colour: rail };
    let mut parts: Vec<Part> = [(-hw, -hd), (hw, -hd), (hw, hd), (-hw, hd)].iter().map(|&(u, v)| corner(u, v)).collect();
    parts.push(string([-hw, hw], [-hd, -hd]));
    parts.push(string([-hw, hw], [hd, hd]));
    parts.push(string([-hw, -hw], [-hd, hd]));
    parts.push(string([hw, hw], [-hd, hd]));
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::PLOTS;
    use crate::shape::Role;

    /// An empty plot's edge is four posts at its corners and a string along each side, all inside the plot.
    #[test]
    fn the_edge_of_a_bought_plot_is_posts_and_string_at_its_frame() {
        for p in PLOTS.iter() {
            let parts = edge(p, 1, 2);
            assert_eq!(parts.len(), 8, "{}", p.id);
            let posts = parts.iter().filter(|q| q.role == Role::Wall).count();
            assert_eq!(posts, 4, "{}: four posts", p.id);
            for part in parts.iter().filter(|q| q.role == Role::Wall) {
                let b = placed(p, part);
                let [x0, z0, x1, z1] = p.rect();
                assert!(corners(&b).iter().all(|c| c[0] > x0 - 0.2 && c[0] < x1 + 0.2 && c[1] > z0 - 0.2 && c[1] < z1 + 0.2), "{}", p.id);
            }
        }
    }

    /// Every plot's frame corners, as the plot's `at` puts them in the world.
    fn frame_corners(p: &Plot) -> Vec<[f32; 2]> {
        let (hw, hd) = (p.wide / 2.0, p.deep / 2.0);
        [(-hw, -hd), (hw, -hd), (hw, hd), (-hw, hd)]
            .iter()
            .map(|(u, v)| {
                let w = p.at(*u, *v);
                [w.x, w.y]
            })
            .collect()
    }

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
    }

    /// A box that covers a whole plot's frame, placed, has exactly the plot's corners in the world, for every turn.
    #[test]
    fn a_placed_box_has_the_plots_corners_for_every_turn() {
        for p in PLOTS.iter() {
            let whole =
                Part { role: Role::Slab, min: [-p.wide / 2.0, 0.0, -p.deep / 2.0], max: [p.wide / 2.0, 1.0, p.deep / 2.0], colour: 0 };
            let b = placed(p, &whole);
            let got = corners(&b);
            for want in frame_corners(p) {
                assert!(got.iter().any(|g| close(*g, want)), "{}: corner {want:?} is not one of {got:?}", p.id);
            }
        }
    }

    /// A small box at a point of the frame is where that point is in the world.
    #[test]
    fn a_box_stands_where_its_frame_point_is() {
        for p in PLOTS.iter() {
            let (u, v) = (p.wide / 4.0, -p.deep / 4.0);
            let part = Part { role: Role::Wall, min: [u - 0.1, 0.0, v - 0.1], max: [u + 0.1, 1.0, v + 0.1], colour: 0 };
            let b = placed(p, &part);
            let w = p.at(u, v);
            assert!((b.centre[0] - w.x).abs() < 1e-4 && (b.centre[2] - w.y).abs() < 1e-4, "{}", p.id);
        }
    }

    /// The sign and the outline are inside the plot, and the sign is not on the driveway.
    #[test]
    fn the_sign_and_the_outline_are_on_the_plot() {
        for p in PLOTS.iter() {
            let s = sign_spot(p);
            let [x0, z0, x1, z1] = p.rect();
            assert!(s[0] > x0 && s[0] < x1 && s[1] > z0 && s[1] < z1, "{}: the sign is off the plot", p.id);
            for strip in outline(p, 0) {
                let b = placed(p, &strip);
                for c in corners(&b) {
                    assert!(c[0] >= x0 - 1e-3 && c[0] <= x1 + 1e-3 && c[1] >= z0 - 1e-3 && c[1] <= z1 + 1e-3, "{}", p.id);
                }
            }
        }
    }
}

#[cfg(test)]
mod garden_tests {
    use super::*;
    use crate::plots::PLOTS;
    use crate::shape::{DOOR_W, front_v};
    use crate::shells::{MAX_GARAGES, Shell, garage_places, shell_fits};

    fn rect(p: &Part) -> Rect {
        ([p.min[0], p.min[2]], [p.max[0], p.max[2]])
    }

    /// Two rectangles that share some area (touching edges do not count).
    fn cross(a: Rect, b: Rect) -> bool {
        a.0[0] < b.1[0] && b.0[0] < a.1[0] && a.0[1] < b.1[1] && b.0[1] < a.1[1]
    }

    #[test]
    fn the_drive_leads_to_each_garage_door_and_the_path_to_the_front_door() {
        for plot in PLOTS.iter() {
            let (hd, vf) = (plot.deep / 2.0, front_v(plot));
            for shell in [Shell::S, Shell::M, Shell::L] {
                if !shell_fits(plot, shell) {
                    continue;
                }
                for garages in 0..=garage_places(plot).min(MAX_GARAGES) {
                    let g = garden(plot, shell, garages);
                    let blocked = blocked(plot, shell, garages);
                    for p in &g {
                        for b in &blocked {
                            assert!(
                                !cross(rect(p), *b),
                                "{} {shell:?} {garages} garages: a garden part is in the house or a garage",
                                plot.id
                            );
                        }
                    }
                    for (u0, u1, v0) in bays(plot, garages) {
                        let drive =
                            g.iter().find(|p| p.colour == DRIVE_C && p.min[0] <= u0 && p.max[0] >= u1 && (p.max[2] - v0).abs() < 1e-3);
                        assert!(drive.is_some(), "{} {shell:?} {garages}: no drive to a garage door at {u0}..{u1}", plot.id);
                        assert!(drive.unwrap().min[2] <= -hd + 0.01, "{}: the drive starts at the pavement", plot.id);
                    }
                    let path = g.iter().find(|p| p.colour == PATH_C && p.min[0] <= -DOOR_W / 2.0 && p.max[0] >= DOOR_W / 2.0);
                    let path = path.unwrap_or_else(|| panic!("{} {shell:?}: no path across the front door", plot.id));
                    assert!((path.max[2] - vf).abs() < 1e-3, "{}: the path ends at the front wall", plot.id);
                    assert!(path.min[2] <= -hd + 0.01, "{}: the path starts at the pavement", plot.id);
                    // The hedges along the sides are not in `garden`; they must keep out of the drive and the path too.
                    let tracks: Vec<Rect> = g.iter().filter(|p| p.colour == DRIVE_C || p.colour == PATH_C).map(rect).collect();
                    for hedge in g.iter().filter(|p| p.colour == HEDGE_C).map(rect).chain(hedges(plot, [false, false]).iter().map(rect)) {
                        for track in &tracks {
                            assert!(!cross(hedge, *track), "{} {shell:?} {garages}: a hedge crosses the drive or the path", plot.id);
                        }
                    }
                }
            }
        }
    }

    /// Two slabs that share some ground at the same height would flicker: the lawn, path and drive never overlap.
    #[test]
    fn no_two_slabs_of_the_garden_overlap() {
        let p = crate::plots::PLOTS.iter().find(|p| p.id == "cellar-street").unwrap();
        for garages in 0..=2u8 {
            let parts = super::garden(p, crate::shells::Shell::S, garages);
            let slabs: Vec<&Part> = parts.iter().filter(|x| x.role == crate::shape::Role::Slab).collect();
            for (i, a) in slabs.iter().enumerate() {
                for b in &slabs[i + 1..] {
                    let ox = a.max[0].min(b.max[0]) - a.min[0].max(b.min[0]);
                    let oz = a.max[2].min(b.max[2]) - a.min[2].max(b.min[2]);
                    assert!(!(ox > 0.01 && oz > 0.01), "slabs overlap with {garages} garages: {:?} {:?}", a.min, b.min);
                }
            }
        }
    }
}

#[cfg(test)]
mod walk_out_tests {
    use crate::plots::PLOTS;
    use crate::shape::{Role, shape};
    use crate::shells::{Build, MAX_GARAGES, Shell, garage_places, shell_fits};
    use crate::stages::spot;

    /// A walker of the crew's width: half a metre across, kept this far from anything that stands at walking height.
    const WALKER: f32 = 0.25;
    const CELL: f32 = 0.2;

    #[test]
    fn a_walker_of_the_crew_gets_out_from_every_work_place_on_every_plot() {
        for plot in PLOTS.iter() {
            let (hw, hd) = (plot.wide / 2.0, plot.deep / 2.0);
            // The grid reaches a little past the plot on every side: the pavement is where the walk out ends.
            let (u0, v0) = (-hw - 2.0, -hd - 4.0);
            let nu = ((plot.wide + 4.0) / CELL).ceil() as usize;
            let nv = ((plot.deep + 6.0) / CELL).ceil() as usize;
            let cell = |i: usize, j: usize| [u0 + (i as f32 + 0.5) * CELL, v0 + (j as f32 + 0.5) * CELL];
            for shell in [Shell::S, Shell::M, Shell::L] {
                if !shell_fits(plot, shell) {
                    continue;
                }
                for garages in 0..=garage_places(plot).min(MAX_GARAGES) {
                    let build = Build { shell: Some(shell), garages, ..Build::default() };
                    // What stands at walking height keeps a walker out; a door opens for whoever comes, and a slab is walked on.
                    let mut blocked = vec![false; nu * nv];
                    for p in shape(plot, &build).parts().filter(|p| p.role != Role::Door && p.min[1] < 1.0 && p.max[1] > 0.3) {
                        let (a, b) = ([p.min[0] - WALKER, p.min[2] - WALKER], [p.max[0] + WALKER, p.max[2] + WALKER]);
                        let i0 = ((a[0] - u0) / CELL).floor().max(0.0) as usize;
                        let i1 = (((b[0] - u0) / CELL).ceil().max(0.0) as usize).min(nu - 1);
                        let j0 = ((a[1] - v0) / CELL).floor().max(0.0) as usize;
                        let j1 = (((b[1] - v0) / CELL).ceil().max(0.0) as usize).min(nv - 1);
                        for i in i0..=i1 {
                            for j in j0..=j1 {
                                let c = cell(i, j);
                                if c[0] > a[0] && c[0] < b[0] && c[1] > a[1] && c[1] < b[1] {
                                    blocked[i * nv + j] = true;
                                }
                            }
                        }
                    }
                    let exit = |j: usize| cell(0, j)[1] <= -hd - 1.0;
                    for index in 0..4 {
                        let [u, v] = spot(plot, index);
                        let (si, sj) = (((u - u0) / CELL) as usize, ((v - v0) / CELL) as usize);
                        assert!(
                            !blocked[si * nv + sj],
                            "{} {shell:?} {garages} garages: work place {index} is inside a wall or a fitting",
                            plot.id
                        );
                        let mut seen = vec![false; nu * nv];
                        let mut queue = std::collections::VecDeque::from([(si, sj)]);
                        seen[si * nv + sj] = true;
                        let mut out = false;
                        while let Some((i, j)) = queue.pop_front() {
                            if exit(j) {
                                out = true;
                                break;
                            }
                            let next = [(i.wrapping_sub(1), j), (i + 1, j), (i, j.wrapping_sub(1)), (i, j + 1)];
                            for (a, b) in next {
                                if a < nu && b < nv && !blocked[a * nv + b] && !seen[a * nv + b] {
                                    seen[a * nv + b] = true;
                                    queue.push_back((a, b));
                                }
                            }
                        }
                        assert!(
                            out,
                            "{} {shell:?} {garages} garages: a walker from work place {index} cannot get out to the pavement",
                            plot.id
                        );
                    }
                }
            }
        }
    }
}
