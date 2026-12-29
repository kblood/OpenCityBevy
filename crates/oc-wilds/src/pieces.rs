//! Everything out here as meshes, each with the distances between which it is drawn: the wetland in 18 squares with a fine and a
//! coarse step, each place as one, and the wood round the country in stretches.

use crate::{
    land::{self, CUT},
    places::PLACES,
    plants::{self, MANGROVES},
    rim,
    shape::Shape,
};
use glam::Vec2;
use oc_city::outland::{COAST, ISLES};

/// Nearer than this a square of the wetland is drawn with all its reeds. Everything ends with the haze.
pub const NEAR: f32 = 80.0;

pub struct Piece {
    /// Its place seen from above, least and greatest corner. Distances count from its edge.
    pub low: Vec2,
    pub high: Vec2,
    pub from: f32,
    pub until: f32,
    pub shape: Shape,
}
impl Piece {
    fn new(shape: Shape, from: f32, until: f32) -> Piece {
        let (low, high) = shape.bounds();
        Piece { low, high, from, until, shape }
    }
}

/// How far a rectangle is from a place, 0 inside.
pub fn gap(p: Vec2, low: Vec2, high: Vec2) -> f32 {
    p.distance(p.clamp(low, high))
}

pub fn pieces() -> Vec<Piece> {
    let mut out = Vec::new();
    for i in 0..CUT.0 {
        for j in 0..CUT.1 {
            let (low, high) = land::piece(i, j);
            let trees = MANGROVES.iter().filter(|t| {
                let p = crate::flat(t.foot);
                p.cmpge(low).all() && p.cmplt(high).all()
            });
            let trees: Vec<_> = trees.collect();
            for (near, squares) in [(true, 40), (false, 12)] {
                let mut s = Shape::default();
                land::marsh_ground(&mut s, (low, high), squares);
                plants::reeds(&mut s, (low, high), near);
                trees.iter().for_each(|t| plants::mangrove(&mut s, t, near));
                let (from, until) = if near { (0.0, NEAR) } else { (NEAR, f32::MAX) };
                // Both steps must agree on where the piece is.
                out.push(Piece { low, high, from, until, shape: s });
            }
        }
    }
    let mut add = |s: Shape| out.push(Piece::new(s, 0.0, f32::MAX));
    land::roads().into_iter().for_each(&mut add);
    for i in &ISLES {
        let mut s = Shape::default();
        land::isle_ground(&mut s, i, 40);
        add(s);
    }
    let mut coast = Shape::default();
    land::coast_ground(&mut coast, &COAST);
    add(coast);
    PLACES.iter().for_each(|p| add(p.shape.clone()));
    out.extend(rim::woods());
    out
}
