//! Where a home building's street door goes: one per building, on an outer wall, with a free way to the pavement.
//!
//! The chooser is pure. The caller says what is free ([`Free`]) and how far the way to the pavement is from a point outside a wall
//! ([`Way`]); this module only walks the four walls of a footprint in a fixed order and slides along each one. See `docs/HOMES.md`.

use crate::world::Plot;
use glam::Vec2;
use oc_interiors::doors::Style;

/// How far a way to the pavement may be from the door, metres.
pub const WAY_MAX: f32 = 40.0;
/// The door's width is 0.9 m: it needs this much clear wall on either side of its middle.
const HALF_DOOR: f32 = 0.45;
/// How far in front of the wall the walk starts (the yard in front of the door).
const YARD: f32 = 0.5;
/// Clear wall kept free at each corner of a wall.
const CORNER: f32 = 0.3;
/// How far a slide along the wall steps, metres.
const STEP: f32 = 0.25;

/// A door placed on a building's outer wall.
#[derive(Clone, Debug, PartialEq)]
pub struct Entrance {
    /// The building: the place id of its first home.
    pub building: u32,
    /// The middle of the door, on the wall.
    pub at: Vec2,
    /// The wall's outward normal (unit).
    pub out: Vec2,
    /// The door's style: wood for a house, glass on rails for flats and towers.
    pub style: Style,
    /// The door's colour, by building number.
    pub colour: u32,
    /// The homes that go through it.
    pub homes: Vec<u32>,
}

/// Whether a point is free for a door's footprint: no window, shop front, awning, sign, tree, lamp, other door or wall.
pub trait Free {
    fn free(&self, p: Vec2) -> bool;
}

/// Metres along the pavement from a point outside a wall to a pavement, or None when there is no way within [`WAY_MAX`].
pub trait Way {
    fn metres(&self, from: Vec2) -> Option<f32>;
}

/// A wall of a plot: its outward normal, its midpoint, and half its length.
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub out: Vec2,
    pub mid: Vec2,
    pub half: f32,
}

/// The four walls of a plot in the order a door is tried: the wall numbered `number % 4` first, so that a street of houses does not
/// all open the same way.
pub fn walls(plot: &Plot, number: u32) -> [Wall; 4] {
    let forward = Vec2::new(plot.yaw.sin(), plot.yaw.cos());
    let right = Vec2::new(plot.yaw.cos(), -plot.yaw.sin());
    let (hw, hd) = (plot.width / 2.0, plot.depth / 2.0);
    // The walls on the sides run along the depth, the front and back along the width.
    let all = [(right, hw, hd), (forward, hd, hw), (-right, hw, hd), (-forward, hd, hw)];
    let first = (number % 4) as usize;
    std::array::from_fn(|i| {
        let (out, dist, half) = all[(first + i) % 4];
        Wall { out, mid: plot.centre + out * dist, half }
    })
}

/// The door of one building: on the first wall, in the order of [`walls`], where a door fits and its way is short enough. Along a
/// wall it starts at the middle and slides to either side, nearest first, within the corners.
pub fn entrance(
    plot: &Plot,
    building: u32,
    number: u32,
    homes: Vec<u32>,
    style: Style,
    colour: u32,
    free: &dyn Free,
    way: &dyn Way,
) -> Option<Entrance> {
    let tangent = |n: Vec2| Vec2::new(-n.y, n.x);
    for wall in walls(plot, number) {
        let Wall { out, mid, half } = wall;
        let t = tangent(out);
        // Half the wall's length along the tangent, less the corner and half the door.
        let slide = half - CORNER - HALF_DOOR;
        if slide < 0.0 {
            continue;
        }
        let steps = (slide / STEP).floor() as i32;
        for k in 0..=steps * 2 {
            // 0, +1, -1, +2, -2, ... steps along the wall.
            let n = (k + 1) / 2;
            let s = if k % 2 == 0 { -(n as f32) * STEP } else { (n as f32) * STEP };
            if s.abs() > slide {
                continue;
            }
            let at = mid + t * s;
            let yard = at + out * YARD;
            let ok = [at + t * HALF_DOOR, at - t * HALF_DOOR].iter().all(|&p| free.free(p) && free.free(p + out * YARD))
                && free.free(at)
                && free.free(yard);
            if !ok {
                continue;
            }
            let Some(m) = way.metres(yard) else { continue };
            if m > WAY_MAX {
                continue;
            }
            return Some(Entrance { building, at, out, style, colour, homes });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Open;
    impl Free for Open {
        fn free(&self, _: Vec2) -> bool {
            true
        }
    }
    impl Way for Open {
        fn metres(&self, _: Vec2) -> Option<f32> {
            Some(5.0)
        }
    }
    struct Blocked<F: Fn(Vec2) -> bool>(F);
    impl<F: Fn(Vec2) -> bool> Free for Blocked<F> {
        fn free(&self, p: Vec2) -> bool {
            !(self.0)(p)
        }
    }
    struct Far(f32);
    impl Way for Far {
        fn metres(&self, _: Vec2) -> Option<f32> {
            (self.0 <= WAY_MAX).then_some(self.0)
        }
    }

    fn plot() -> Plot {
        Plot { centre: Vec2::ZERO, yaw: 0.0, width: 10.0, depth: 8.0 }
    }

    #[test]
    fn an_open_wall_takes_its_middle() {
        let e = entrance(&plot(), 7, 0, vec![7], Style::Wood, 0x123456, &Open, &Open).unwrap();
        assert!((e.out.length() - 1.0).abs() < 1e-4);
        // The first wall is the right-hand one: its middle is (5, 0).
        assert!((e.at - Vec2::new(5.0, 0.0)).length() < 1e-3, "{:?}", e.at);
        assert_eq!(e.homes, vec![7]);
    }

    #[test]
    fn a_taken_middle_slides_along_the_wall() {
        // Wall 0 of number 0 is the right-hand one at x = 5: its middle is taken, so the door moves along it.
        let taken = Vec2::new(5.0, 0.0);
        let e = entrance(&plot(), 1, 0, vec![1], Style::Wood, 0, &Blocked(move |p: Vec2| p.distance(taken) < 0.6), &Open).unwrap();
        assert!((e.at.x - 5.0).abs() < 1e-3, "still on the same wall: {:?}", e.at);
        assert!(e.at.y.abs() > 0.5, "slid along it: {:?}", e.at);
    }

    #[test]
    fn no_free_place_means_no_door() {
        let everywhere = Blocked(|_| true);
        assert!(entrance(&plot(), 1, 0, vec![1], Style::Wood, 0, &everywhere, &Open).is_none());
    }

    #[test]
    fn a_way_longer_than_forty_metres_is_refused_on_every_wall() {
        assert!(entrance(&plot(), 1, 0, vec![1], Style::Wood, 0, &Open, &Far(41.0)).is_none());
        assert!(entrance(&plot(), 1, 0, vec![1], Style::Wood, 0, &Open, &Far(40.0)).is_some());
    }

    #[test]
    fn the_wall_that_has_a_way_is_taken_when_the_first_has_none() {
        // Only the far side of the first wall in order has a way: it is found on another wall.
        struct OnlyLeft;
        impl Way for OnlyLeft {
            fn metres(&self, from: Vec2) -> Option<f32> {
                (from.x < 0.0).then_some(3.0)
            }
        }
        // The right-hand wall has no way; the front wall is taken, with its door slid to the left where the way is.
        let e = entrance(&plot(), 0, 0, vec![0], Style::Wood, 0, &Open, &OnlyLeft).unwrap();
        assert!(e.out.x.abs() < 0.5 && e.at.x < 0.0, "{:?} {:?}", e.at, e.out);
    }

    #[test]
    fn walls_turn_with_the_plot_and_a_building_number_starts_elsewhere() {
        let a = walls(&plot(), 0);
        let b = walls(&plot(), 1);
        assert_ne!(a[0].out, b[0].out);
        for w in a {
            assert!((w.mid - plot().centre).dot(w.out) > 0.0, "the midpoint is on the outward side");
        }
    }
}
