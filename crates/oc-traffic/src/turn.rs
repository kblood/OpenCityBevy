//! Turning round in the road: forwards to the left, back to the right, and forwards into the lane against us. Where the road is
//! wide enough it is one round bend.

use glam::Vec2;
use std::f32::consts::PI;

/// The middle of the rear axle draws circles of one radius; the headings `a` and `b` are where it changes direction.
#[derive(Clone, Copy, Debug)]
pub struct Round {
    rear: Vec2,
    way: Vec2,
    base: f32,
    radius: f32,
    a: f32,
    b: f32,
    /// Metres driven so far, and seconds left to change gear.
    pub done: f32,
    pub rest: f32,
}

impl Round {
    /// From the rear axle's middle, heading `way`, to a line `across` metres to the left that runs the other way. The first leg
    /// ends at the heading `a`. `None` when that `a` does not get there.
    pub fn new(rear: Vec2, way: Vec2, base: f32, across: f32, a: f32) -> Option<Round> {
        let round = Round { rear, way, base, radius: base * 1.42, a, b: PI, done: 0.0, rest: 0.0 };
        if across >= 2.0 * round.radius {
            return Some(Round { radius: across / 2.0, a: PI, ..round });
        }
        let b = across / (2.0 * round.radius) - 1.0 + a.cos();
        (b.abs() < 1.0 && b.acos() > a).then(|| Round { b: b.acos(), ..round })
    }
    fn legs(&self) -> [f32; 3] {
        [self.a, self.b - self.a, PI - self.b].map(|turn| turn.max(0.0) * self.radius)
    }
    pub fn length(&self) -> f32 {
        self.legs().iter().sum()
    }
    /// Metres left in this leg, and whether it goes backwards.
    pub fn leg(&self) -> (f32, bool) {
        let mut end = 0.0;
        for (i, leg) in self.legs().into_iter().enumerate() {
            end += leg;
            if self.done < end - 1e-3 {
                return (end - self.done, i == 1);
            }
        }
        (0.0, false)
    }
    /// The car's middle and heading after `q` metres.
    pub fn pose(&self, q: f32) -> (Vec2, Vec2) {
        let (r, [first, second, third]) = (self.radius, self.legs());
        let (sa, ca) = self.a.sin_cos();
        let (sb, cb) = self.b.sin_cos();
        let (turn, on, left) = if q <= first {
            let t = q.max(0.0) / r;
            (t, t.sin(), 1.0 - t.cos())
        } else if q <= first + second {
            let t = self.a + (q - first) / r;
            (t, 2.0 * sa - t.sin(), 1.0 - 2.0 * ca + t.cos())
        } else {
            let t = self.b + (q - first - second).min(third) / r;
            (t, 2.0 * sa - 2.0 * sb + t.sin(), 1.0 - 2.0 * ca + 2.0 * cb - t.cos())
        };
        let side = Vec2::new(self.way.y, -self.way.x);
        let rear = self.rear + (self.way * on + side * left) * r;
        let heading = self.way * turn.cos() + side * turn.sin();
        (rear + heading * self.base / 2.0, heading)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_ends_on_the_line_across_the_other_way_without_a_jump() {
        for (across, a) in [(3.0, 0.9), (4.1, 0.9), (6.4, 1.2), (9.0, 0.9)] {
            let t = Round::new(Vec2::ZERO, Vec2::Y, 2.6, across, a).unwrap();
            let (end, heading) = t.pose(t.length());
            // Heading +z the left is +x.
            assert!((end.x - across).abs() < 1e-3 && heading.dot(Vec2::NEG_Y) > 0.9999, "{across}: {end} {heading}");
            let mut was = t.pose(0.0);
            assert!(was.0.distance(Vec2::Y * 1.3) < 1e-4 && was.1 == Vec2::Y);
            for n in 1..=(t.length() / 0.05) as usize {
                let now = t.pose(n as f32 * 0.05);
                assert!(now.0.distance(was.0) < 0.08 && now.1.dot(was.1) > 0.999, "{across}: a jump at {n}");
                was = now;
            }
        }
        assert!(Round::new(Vec2::ZERO, Vec2::Y, 2.6, 0.1, 2.0).is_none());
    }
}
