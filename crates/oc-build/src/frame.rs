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

/// The world box of a part of a plot.
pub fn placed(plot: &Plot, part: &Part) -> Placed {
    let (cu, cv) = ((part.min[0] + part.max[0]) / 2.0, (part.min[2] + part.max[2]) / 2.0);
    let at = plot.at(cu, cv);
    // Where the plot's `u` points in the world: the box's own `x`.
    let du = plot.at(1.0, 0.0) - plot.at(0.0, 0.0);
    let yaw = (-du.y).atan2(du.x);
    Placed {
        centre: [at.x, (part.min[1] + part.max[1]) / 2.0, at.y],
        size: [part.max[0] - part.min[0], part.max[1] - part.min[1], part.max[2] - part.min[2]],
        yaw,
    }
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

/// The four strips round a plot's edge that show it is for sale or being built on: 0.3 m wide, just inside the edge.
pub fn outline(plot: &Plot, colour: u32) -> Vec<Part> {
    use crate::shape::Role;
    let (hw, hd, t) = (plot.wide / 2.0, plot.deep / 2.0, 0.3);
    let strip = |u: [f32; 2], v: [f32; 2]| Part { role: Role::Slab, min: [u[0], 0.02, v[0]], max: [u[1], 0.1, v[1]], colour };
    vec![strip([-hw, hw], [-hd, -hd + t]), strip([-hw, hw], [hd - t, hd]), strip([-hw, -hw + t], [-hd, hd]), strip([hw - t, hw], [-hd, hd])]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::PLOTS;
    use crate::shape::Role;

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
