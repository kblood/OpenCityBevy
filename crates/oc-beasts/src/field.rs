//! Ground that animals keep to: a polygon on the map.

use crate::luck::{Luck, soft};
use glam::Vec2;

/// A piece of the map (x, z) with three corners or more, in either order round; it need not be convex. Its edge is where the fence
/// is: animals stay their own width inside.
#[derive(Clone, Debug)]
pub struct Field {
    corners: Vec<Vec2>,
    low: Vec2,
    high: Vec2,
}

impl Field {
    pub fn new(corners: impl Into<Vec<Vec2>>) -> Field {
        let corners = corners.into();
        assert!(corners.len() > 2, "a field has at least three corners");
        let (low, high) = corners.iter().fold((corners[0], corners[0]), |(l, h), c| (l.min(*c), h.max(*c)));
        Field { corners, low, high }
    }
    /// From the lowest to the highest x and z.
    pub fn rect(low: Vec2, high: Vec2) -> Field {
        Field::new([low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)])
    }
    /// A round one, for a pond or an island.
    pub fn round(middle: Vec2, radius: f32) -> Field {
        Field::new((0..16).map(|i| middle + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.0) * radius).collect::<Vec<_>>())
    }

    pub fn corners(&self) -> &[Vec2] {
        &self.corners
    }
    /// The lowest and the highest x and z.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        (self.low, self.high)
    }
    pub fn middle(&self) -> Vec2 {
        (self.low + self.high) / 2.0
    }
    fn edges(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        self.corners.iter().copied().zip(self.corners.iter().copied().cycle().skip(1))
    }

    pub fn holds(&self, p: Vec2) -> bool {
        if p.cmplt(self.low).any() || p.cmpgt(self.high).any() {
            return false;
        }
        self.edges().filter(|(a, b)| (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y)).count() % 2 == 1
    }

    /// The nearest place on the edge, and the way inward there.
    fn edge(&self, p: Vec2) -> (Vec2, Vec2) {
        let mut best = (f32::MAX, p, Vec2::X);
        for (a, b) in self.edges() {
            let way = b - a;
            let at = a + way * ((p - a).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let far = at.distance_squared(p);
            if far < best.0 {
                best = (far, at, way.perp().normalize_or(Vec2::X));
            }
        }
        let (far, at, across) = best;
        let inward = if self.holds(p) { p - at } else { at - p };
        // Just on the edge both are nothing: then the side that is inside.
        let across = if self.holds(at + across * 0.05) { across } else { -across };
        (at, if far > 1e-6 { inward.normalize_or(across) } else { across })
    }

    /// Metres to the edge: more than 0 inside, less than 0 outside.
    pub fn depth(&self, p: Vec2) -> f32 {
        let far = self.edge(p).0.distance(p);
        if self.holds(p) { far } else { -far }
    }

    /// The same place, or, when that is nearer than `margin` to the edge or outside, the next one that far inside.
    pub fn keep(&self, p: Vec2, margin: f32) -> Vec2 {
        let mut p = p;
        // Twice, for the corners.
        for _ in 0..3 {
            if self.depth(p) >= margin - 1e-3 {
                break;
            }
            let (at, inward) = self.edge(p);
            p = at + inward * margin;
        }
        p
    }

    /// Back inside: nothing deeper than `margin`, and as long as 1 at the edge and beyond it. Add it to the way an animal goes.
    pub fn back(&self, p: Vec2, margin: f32) -> Vec2 {
        let depth = self.depth(p);
        if depth >= margin { Vec2::ZERO } else { self.edge(p).1 * soft(margin, 0.0, depth.max(0.0)) }
    }

    /// Any place at least `margin` inside; the middle of the bounds if the field is too narrow for that.
    pub fn any(&self, luck: &mut Luck, margin: f32) -> Vec2 {
        for _ in 0..24 {
            let p = Vec2::new(luck.between(self.low.x, self.high.x), luck.between(self.low.y, self.high.y));
            if self.depth(p) >= margin {
                return p;
            }
        }
        self.keep(self.middle(), margin)
    }
}
