//! A line of points with the distance along it. A bus line is one that ends where it began.

use crate::yaw_of;
use glam::Vec2;

#[derive(Clone, Debug, Default)]
pub struct Path {
    pts: Vec<Vec2>,
    at: Vec<f32>,
}

/// Where a point lies beside a path: how far along, and how far to the right of it (to the left if negative).
#[derive(Clone, Copy, Debug)]
pub struct Beside {
    pub s: f32,
    pub right: f32,
    /// The straight distance. It is more than `right` beyond the ends of what was looked at.
    pub off: f32,
}

impl Path {
    pub fn new(points: impl IntoIterator<Item = Vec2>) -> Path {
        let mut p = Path::default();
        points.into_iter().for_each(|q| p.push(q));
        p
    }
    pub fn push(&mut self, q: Vec2) {
        match self.pts.last() {
            Some(last) if last.distance(q) < 0.05 => {}
            Some(last) => {
                self.at.push(self.at[self.at.len() - 1] + last.distance(q));
                self.pts.push(q);
            }
            None => {
                self.pts.push(q);
                self.at.push(0.0);
            }
        }
    }
    pub fn length(&self) -> f32 {
        self.at.last().copied().unwrap_or(0.0)
    }
    pub fn points(&self) -> &[Vec2] {
        &self.pts
    }
    /// The place `s` metres along, and the heading there.
    pub fn sample(&self, s: f32) -> (Vec2, f32) {
        if self.pts.len() < 2 {
            return (self.pts.first().copied().unwrap_or_default(), 0.0);
        }
        let i = self.at.partition_point(|a| *a <= s).clamp(1, self.pts.len() - 1);
        let (a, b) = (self.pts[i - 1], self.pts[i]);
        let t = ((s - self.at[i - 1]) / (self.at[i] - self.at[i - 1])).clamp(0.0, 1.0);
        (a.lerp(b, t), yaw_of(b - a))
    }
    /// The same on a path that is a loop: `s` may be less than nothing or more than the whole.
    pub fn around(&self, s: f32) -> (Vec2, f32) {
        self.sample(s.rem_euclid(self.length().max(0.01)))
    }
    /// The nearest place on the path between `from` and `to`.
    pub fn beside(&self, p: Vec2, from: f32, to: f32) -> Beside {
        let mut best = Beside { s: from, right: 0.0, off: f32::INFINITY };
        let first = self.at.partition_point(|a| *a <= from).clamp(1, self.pts.len().max(1));
        for i in first..self.pts.len() {
            if self.at[i - 1] > to {
                break;
            }
            let (a, d, long) = (self.pts[i - 1], self.pts[i] - self.pts[i - 1], self.at[i] - self.at[i - 1]);
            let (low, high) = (((from - self.at[i - 1]) / long).clamp(0.0, 1.0), ((to - self.at[i - 1]) / long).clamp(0.0, 1.0));
            let t = ((p - a).dot(d) / d.length_squared()).clamp(low, high);
            let gap = p - (a + d * t);
            if gap.length() < best.off {
                // Right of a heading (x, z) is (-z, x).
                best = Beside { s: self.at[i - 1] + long * t, right: gap.dot(Vec2::new(-d.y, d.x)) / long, off: gap.length() };
            }
        }
        best
    }
    /// The same on a loop. The answer is between `from` and `from + reach`, and may be more than the whole length.
    pub fn beside_around(&self, p: Vec2, from: f32, reach: f32) -> Beside {
        let (whole, start) = (self.length(), from.rem_euclid(self.length().max(0.01)));
        let mut best = self.beside(p, start, (start + reach).min(whole));
        if start + reach > whole {
            let over = self.beside(p, 0.0, start + reach - whole);
            if over.off < best.off {
                best = Beside { s: over.s + whole, ..over };
            }
        }
        Beside { s: best.s + from - start, ..best }
    }
    /// Cuts off all beyond `s`.
    pub fn cut(&mut self, s: f32) {
        let end = self.sample(s).0;
        let keep = self.at.partition_point(|a| *a < s).max(1);
        self.pts.truncate(keep);
        self.at.truncate(keep);
        self.push(end);
    }
    /// The part of this path from `a` to `b`, added to the end of `to`.
    pub fn copy(&self, a: f32, b: f32, to: &mut Path) {
        to.push(self.sample(a).0);
        for (p, s) in self.pts.iter().zip(&self.at) {
            if *s > a && *s < b {
                to.push(*p);
            }
        }
        to.push(self.sample(b).0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Path {
        Path::new([[0.0, 0.0], [0.0, 10.0], [-10.0, 10.0], [-10.0, 0.0], [0.0, 0.0]].map(Vec2::from))
    }

    #[test]
    fn a_loop_has_no_end() {
        let p = square();
        assert_eq!(p.length(), 40.0);
        assert!(p.around(45.0).0.distance(Vec2::new(0.0, 5.0)) < 1e-4);
        assert!(p.around(-5.0).0.distance(Vec2::new(-5.0, 0.0)) < 1e-4);
        // Heading north along +z, the right hand is towards -x.
        let b = p.beside_around(Vec2::new(-1.0, 4.0), 38.0, 10.0);
        assert!((b.s - 44.0).abs() < 1e-3 && (b.right - 1.0).abs() < 1e-3, "{b:?}");
    }

    #[test]
    fn parts_are_cut_and_copied() {
        let mut p = square();
        let mut part = Path::default();
        p.copy(5.0, 15.0, &mut part);
        assert_eq!(part.points(), [[0.0, 5.0], [0.0, 10.0], [-5.0, 10.0]].map(Vec2::from));
        p.cut(15.0);
        assert!((p.length() - 15.0).abs() < 1e-4 && p.points().len() == 3);
    }
}
