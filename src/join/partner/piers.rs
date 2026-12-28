//! The pontoons, the mole and the lake's jetty for a friend on foot. The search for a way knows only the land; out here the
//! way is a straight line from the shore to the tip.
use bevy::prelude::*;
use oc_water::water::{JETTY, JETTY_HALF, LAKE, MOLE, PONTOON, PONTOON_HALF, PONTOONS, QUAY};

/// How far beside it something may lie that one gets at from it: half a boat's width and a bit.
const BESIDE: f32 = 5.0;
/// So far from its edge they stay.
const EDGE: f32 = 0.4;
/// Nearer than this to the middle line is on it.
const MIDDLE: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pier {
    /// On dry land in front of it.
    pub root: Vec2,
    tip: Vec2,
    half: f32,
}
/// What to do next on the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Next {
    /// Over land to there.
    Land(Vec2),
    /// Straight on to there.
    Straight(Vec2),
}

fn all() -> impl Iterator<Item = Pier> {
    let out = |z: f32, end: f32, half: f32| Pier { root: Vec2::new(QUAY - 1.5, z), tip: Vec2::new(end, z), half };
    PONTOONS.into_iter().map(move |z| out(z, PONTOON[1] - 0.5, PONTOON_HALF)).chain([
        out(MOLE, 643.0, 1.5),
        Pier { root: Vec2::new(LAKE.x, JETTY[0] - 1.0), tip: Vec2::new(LAKE.x, JETTY[1] - 0.5), half: JETTY_HALF },
    ])
}
impl Pier {
    fn way(&self) -> Vec2 {
        (self.tip - self.root).normalize()
    }
    /// Along it from its root, and to the side of its middle.
    fn local(&self, p: Vec2) -> Vec2 {
        let way = self.way();
        Vec2::new((p - self.root).dot(way), (p - self.root).dot(way.perp()))
    }
    fn holds(&self, p: Vec2, before: f32, beside: f32) -> bool {
        let l = self.local(p);
        l.x > -before && l.x < self.root.distance(self.tip) + BESIDE && l.y.abs() < self.half + beside
    }
    /// The one from which somebody at `p` is got at: they stand on it, or in a boat beside it.
    pub fn to(p: Vec2) -> Option<Pier> {
        all().find(|a| a.holds(p, -2.0, BESIDE))
    }
}

pub fn next(at: Vec2, to: Vec2) -> Next {
    let there = Pier::to(to);
    let Some(on) = all().find(|a| a.holds(at, 0.5, 0.3)) else { return Next::Land(there.map_or(to, |a| a.root)) };
    let me = on.local(at);
    // The gangway is narrow: onto the middle first, and then along it.
    let middle = Next::Straight(on.root + on.way() * me.x.max(0.0));
    if there != Some(on) {
        if me.x >= 0.5 && me.y.abs() > MIDDLE {
            return middle;
        }
        // Back to the shore first.
        return if me.x < 0.5 { Next::Land(there.map_or(to, |a| a.root)) } else { Next::Straight(on.root) };
    }
    let goal = on.local(to);
    let along = goal.x.clamp(0.0, on.root.distance(on.tip));
    // To the edge only when beside it: a board and boxes stand along the sides.
    let beside = (along - me.x).abs() < 1.0;
    if !beside && me.y.abs() > MIDDLE {
        return middle;
    }
    let side = if beside { goal.y.clamp(EDGE - on.half, on.half - EDGE) } else { 0.0 };
    Next::Straight(on.root + on.way() * along + on.way().perp() * side)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(mut at: Vec2, to: Vec2) -> (Vec2, f32) {
        let mut wide = f32::NEG_INFINITY;
        for _ in 0..8000 {
            let (Next::Land(q) | Next::Straight(q)) = next(at, to);
            at += (q - at).clamp_length_max(0.05);
            if at.x > QUAY {
                let off = all().map(|a| a.local(at).y.abs() - if at.x < PONTOON[0] { 0.85 } else { a.half }).fold(f32::INFINITY, f32::min);
                wide = wide.max(off);
            }
        }
        (at, wide)
    }

    #[test]
    fn one_walks_out_to_a_boat_and_back_and_never_beside_the_pontoon() {
        let boat = Vec2::new(626.4, PONTOONS[0] + PONTOON_HALF + 1.3);
        let (at, wide) = walk(Vec2::new(590.0, 70.0), boat);
        assert!((at.x - boat.x).abs() < 0.1 && at.distance(boat) < 2.0, "{at}");
        assert!(wide < 0.0, "{wide}");
        // From one pontoon to the next one, over the quay.
        let (at, wide) = walk(at, Vec2::new(640.0, PONTOONS[2]));
        assert!(at.distance(Vec2::new(640.0, PONTOONS[2])) < 0.3, "{at}");
        assert!(wide < 0.0, "{wide}");
        let home = Vec2::new(580.0, 100.0);
        assert!(walk(at, home).0.distance(home) < 0.1);
    }

    #[test]
    fn on_land_nothing_changes() {
        let (a, b) = (Vec2::new(100.0, 100.0), Vec2::new(130.0, 90.0));
        assert_eq!(next(a, b), Next::Land(b));
        assert_eq!(Pier::to(b), None);
    }
}
