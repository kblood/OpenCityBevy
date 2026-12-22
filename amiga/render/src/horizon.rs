//! What houses hide. Everything stands on the ground, so along one direction a house hides all that lies behind it and rises no
//! steeper than its own top: one number for each direction is enough.

use crate::{city::*, fixed::*, front::View};
use alloc::vec::Vec;

/// Directions kept, over twice `WIDE` of slope to the sides.
const COLUMNS: i32 = 256;
/// Wider than the picture's 0.7, because one that looks down also sees what stands beside it.
const WIDE: Dir = UNIT * 5 / 4;
/// The slope from one direction to the next.
const STEP: Dir = WIDE * 2 / COLUMNS;
const NEAR: Fx = ONE / 2;
/// Houses farther away hide too little to be worth it.
const FAR: Fx = metres(300);
const NOTHING: Dir = i32::MIN;

/// Works best when things come nearest first, as in `Front::items`.
pub struct Horizon {
    /// The steepest slope that is hidden in each direction, and one over the distance of the wall that hides it: the nearest corner of a
    /// tower can be nearer than a row of trees that stands before its other end.
    tops: Vec<(Dir, Dir)>,
    r: Reciprocals,
}

impl Default for Horizon {
    fn default() -> Horizon {
        Horizon { tops: Vec::new(), r: Reciprocals::default() }
    }
}

/// A corner of a plan seen from the eye: to the right, and ahead on the level.
fn seen(v: &View, x: Fx, z: Fx) -> (Fx, Fx) {
    let (x, z, s, c) = (x - v.eye.at.x, z - v.eye.at.z, v.right.x, v.right.z);
    (mul_dir(x, s) + mul_dir(z, c), mul_dir(x, c) - mul_dir(z, s))
}

impl Horizon {
    pub fn clear(&mut self) {
        self.tops.clear();
        self.tops.resize(COLUMNS as usize, (NOTHING, 0));
    }

    /// Whether an upright box that rises to `y1` lies behind what came before.
    pub fn hides(&self, v: &View, [x0, z0, x1, z1]: [Fx; 4], y1: Fx) -> bool {
        let (mut left, mut right, mut near, mut far) = (i32::MAX, i32::MIN, i32::MAX, 0);
        for (x, z) in [(x0, z0), (x0, z1), (x1, z0), (x1, z1)] {
            let (side, ahead) = seen(v, x, z);
            if ahead < NEAR {
                return false;
            }
            let t = self.r.div(side, ahead, 24);
            (left, right, near, far) = (left.min(t), right.max(t), near.min(ahead), far.max(ahead));
        }
        if left <= STEP - WIDE || right >= WIDE - STEP {
            return false;
        }
        let rise = y1 - v.eye.at.y;
        let top = self.r.div(rise, if rise > 0 { near } else { far }, 24);
        let close = self.r.div(ONE, near, 24);
        // One direction more on either side, so that nothing is lost in a gap wider than that.
        let at = |t: Dir| ((t + WIDE) / STEP) as usize;
        self.tops[at(left) - 1..=(at(right) + 1).min(COLUMNS as usize - 1)].iter().all(|&(t, c)| t >= top && c >= close)
    }

    /// Takes in the solids of an object that stand on the ground or on one of its solids that does.
    pub fn add(&mut self, v: &View, solids: &[Solid]) {
        let mut under: Option<&Solid> = None;
        for s in solids {
            let stands = s.y0 <= 0 || under.is_some_and(|u| s.y0 <= u.y1 && s.x0 >= u.x0 && s.x1 <= u.x1 && s.z0 >= u.z0 && s.z1 <= u.z1);
            if !stands {
                continue;
            }
            under = Some(s);
            if s.y1 < metres(3) || (s.x1 - s.x0).max(s.z1 - s.z0) < metres(4) || v.reach(s.x0, s.z0, s.x1, s.z1) > FAR {
                continue;
            }
            let (e, rise) = (v.eye.at, s.y1 - v.eye.at.y);
            // Of every side the one towards the eye, from left to right as seen from there.
            if e.x < s.x0 {
                self.wall(v, (s.x0, s.z0), (s.x0, s.z1), rise);
            } else if e.x > s.x1 {
                self.wall(v, (s.x1, s.z1), (s.x1, s.z0), rise);
            }
            if e.z < s.z0 {
                self.wall(v, (s.x1, s.z0), (s.x0, s.z0), rise);
            } else if e.z > s.z1 {
                self.wall(v, (s.x0, s.z1), (s.x1, s.z1), rise);
            }
        }
    }

    fn wall(&mut self, v: &View, p: (Fx, Fx), q: (Fx, Fx), rise: Fx) {
        let (mut p, mut q) = (seen(v, p.0, p.1), seen(v, q.0, q.1));
        if p.1 < NEAR && q.1 < NEAR {
            return;
        }
        // The point of the line half a metre ahead.
        let cut = |a: (Fx, Fx), b: (Fx, Fx)| (a.0 + mul_dir(b.0 - a.0, self.r.div(NEAR - a.1, b.1 - a.1, 24)), NEAR);
        if p.1 < NEAR {
            p = cut(p, q);
        } else if q.1 < NEAR {
            q = cut(q, p);
        }
        // Clamped far outside the picture, so that differences fit.
        let slope = |a: Fx, ahead: Fx| self.r.div(a, ahead, 24).clamp(-UNIT * 40, UNIT * 40);
        let (left, right) = (slope(p.0, p.1), slope(q.0, q.1));
        // The directions whose middle the wall crosses.
        let first = ((left + WIDE + STEP / 2 - 1).max(0) / STEP).min(COLUMNS);
        let last = ((right + WIDE + STEP / 2 - 1).max(0) / STEP).min(COLUMNS);
        if first >= last {
            return;
        }
        // Both are straight lines on the picture; half a direction's fall is taken off to be on the safe side.
        let line = |start: Dir, end: Dir| {
            let fall = self.r.div((end - start) >> 8, right - left, 24);
            let fall = (((fall as i64) * STEP as i64) >> 16).clamp(-(UNIT as i64) * 40, UNIT as i64 * 40);
            let away = first * STEP + STEP / 2 - WIDE - left;
            (start as i64 + away as i64 * fall / STEP as i64 - fall.abs() / 2, fall)
        };
        let (mut top, fall) = line(slope(rise, p.1), slope(rise, q.1));
        let (mut close, nearer) = line(slope(ONE, p.1), slope(ONE, q.1));
        for t in &mut self.tops[first as usize..last as usize] {
            if top as i32 > t.0 {
                *t = (top as i32, close as i32);
            }
            top += fall;
            close += nearer;
        }
    }
}
