//! For players who cannot or will not keep a key held: one press starts running, aiming or crouching, the next one ends it.

use crate::bindings::{AIR, CAR, Did, FOOT, RIDE};

const RUN: usize = 0;
const AIM: usize = 1;
const CROUCH: usize = 2;
/// What each latch stands for.
const DOES: [&[&str]; 3] = [&["run", "sprint"], &["aim", "car-aim", "air-aim"], &["crouch"]];

#[derive(Clone, Copy, Debug, Default)]
pub struct Latches {
    on: [bool; 3],
    /// Running began to move somewhere; standing still ends it then.
    moved: bool,
    place: u8,
}

/// What goes on, as far as the latches care.
#[derive(Clone, Copy, Debug, Default)]
pub struct Way {
    /// One of `bindings::WAYS`.
    pub place: u8,
    pub moves: bool,
    /// Under water the keys mean diving and rising: they are held there. The dead let go of everything.
    pub lets_go: bool,
}

impl Latches {
    /// Puts what is latched into `did`. `wants` says which of running, aiming and crouching the player wants latched.
    pub fn step(&mut self, did: &mut Did, way: Way, wants: [bool; 3]) {
        if way.place != self.place || way.lets_go {
            *self = Latches { place: way.place, ..Latches::default() };
        }
        if way.lets_go {
            return;
        }
        let pressed = DOES.map(|ids| ids.iter().any(|id| did.now(id)));
        for (k, ids) in DOES.into_iter().enumerate() {
            let works = wants[k] && (way.place == FOOT || k == AIM || k == RUN && way.place == RIDE);
            if !works {
                self.on[k] = false;
                continue;
            }
            self.on[k] ^= pressed[k];
            match k {
                RUN => {
                    if pressed[RUN] {
                        self.moved = false;
                    }
                    self.moved |= way.moves;
                    self.on[RUN] &= way.moves || !self.moved;
                }
                // Up again to run or to jump.
                CROUCH => self.on[CROUCH] &= !(did.now("jump") || pressed[RUN]),
                _ => {}
            }
            did.down.retain(|d| !ids.contains(d));
            if self.on[k] {
                did.down.push(match (k, way.place) {
                    (AIM, CAR) => "car-aim",
                    (AIM, AIR) => "air-aim",
                    (RUN, RIDE) => "sprint",
                    _ => ids[0],
                });
            } else {
                did.just.retain(|d| !ids.contains(d));
            }
        }
    }
}
