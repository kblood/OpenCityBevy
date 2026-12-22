//! Which lanes pass through which square of the city, so that a search need not walk along all of them.

use glam::{IVec2, Vec2};

/// The side of a square.
const SIZE: f32 = 40.0;
/// A line this near to a square counts as in it, and a square this much too far is still looked at: for rounding.
const SLACK: f32 = 0.1;

#[derive(Clone, Debug, Default)]
pub struct Cells {
    low: Vec2,
    /// Squares along x and along z.
    size: IVec2,
    /// Where the lanes of each square begin in `lanes`, and at last where they end.
    starts: Vec<u32>,
    lanes: Vec<u32>,
}

impl Cells {
    /// `lines`: the number of each lane and its points, the lowest number first.
    pub fn new<'a>(lines: impl Iterator<Item = (usize, &'a [Vec2])> + Clone) -> Cells {
        let none = (Vec2::INFINITY, Vec2::NEG_INFINITY);
        let (low, high) = lines.clone().flat_map(|l| l.1).fold(none, |(low, high), p| (low.min(*p), high.max(*p)));
        if low.x > high.x {
            return Cells::default();
        }
        let size = ((high - low) / SIZE).floor().as_ivec2() + 1;
        let square = |p: Vec2| ((p - low) / SIZE).floor().as_ivec2().clamp(IVec2::ZERO, size - 1);
        let mut squares: Vec<Vec<u32>> = vec![vec![]; (size.x * size.y) as usize];
        for (lane, line) in lines {
            for ends in line.windows(2) {
                let (a, way) = (ends[0], ends[1] - ends[0]);
                let (from, to) = (square(a.min(ends[1]) - SLACK), square(a.max(ends[1]) + SLACK));
                for z in from.y..=to.y {
                    for x in from.x..=to.x {
                        let middle = low + (IVec2::new(x, z).as_vec2() + 0.5) * SIZE;
                        let along = ((middle - a).dot(way) / way.length_squared()).clamp(0.0, 1.0);
                        let here = &mut squares[(z * size.x + x) as usize];
                        // Never one too few: a line that only passes a corner by may be in it too.
                        if middle.distance(a + way * along) < SIZE * std::f32::consts::FRAC_1_SQRT_2 + SLACK
                            && here.last() != Some(&(lane as u32))
                        {
                            here.push(lane as u32);
                        }
                    }
                }
            }
        }
        let mut starts = vec![0];
        starts.extend(squares.iter().scan(0, |n, s| {
            *n += s.len() as u32;
            Some(*n)
        }));
        Cells { low, size, starts, lanes: squares.concat() }
    }

    /// Shows `visit` every lane that comes within `reach` of a place, the squares nearest to it first; a lane may come more
    /// than once, and lanes that are farther away may come too. `visit` answers how far it still wants to look.
    pub fn outward(&self, at: Vec2, reach: f32, mut visit: impl FnMut(usize) -> f32) {
        if self.lanes.is_empty() {
            return;
        }
        let home = ((at - self.low) / SIZE).floor().as_ivec2().clamp(IVec2::ZERO, self.size - 1);
        let mut reach = reach.max(0.0) + SLACK;
        for ring in 0..self.size.max_element() {
            // Between the place and this ring lie all the rings before it but the first square.
            if (ring - 1) as f32 * SIZE > reach {
                return;
            }
            for z in (home.y - ring).max(0)..=(home.y + ring).min(self.size.y - 1) {
                // The first and the last row whole, of the others both ends.
                let step = if (z - home.y).abs() == ring { 1 } else { 2 * ring };
                for x in (home.x - ring..=home.x + ring).step_by(step as usize).filter(|x| (0..self.size.x).contains(x)) {
                    let corner = self.low + IVec2::new(x, z).as_vec2() * SIZE;
                    if at.distance_squared(at.max(corner).min(corner + SIZE)) > reach * reach {
                        continue;
                    }
                    let n = (z * self.size.x + x) as usize;
                    for &lane in &self.lanes[self.starts[n] as usize..self.starts[n + 1] as usize] {
                        reach = visit(lane as usize).max(0.0) + SLACK;
                    }
                }
            }
        }
    }
}
