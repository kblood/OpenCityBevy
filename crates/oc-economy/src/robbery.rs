//! Robbing a till: a gun held on the keeper, a bag that fills, and a keeper with a temper of their own.
//!
//! The keeper never brings the police by magic. They phone, and the call takes time: see [`Event::Call`].

use crate::{between, chance, shops::Till};

/// Seconds a gun must point at the keeper before they believe it.
const HOLD: f32 = 0.35;
/// The aim must be this good (cosine).
pub const AIM: f32 = 0.992;
pub const GUN_REACH: f32 = 14.0;
/// Further away the robber has gone.
const GONE: f32 = 16.0;
/// The bag is handed over within this distance.
const HAND: f32 = 3.5;
const SHOT_EVERY: f32 = 1.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temper {
    /// Does as told, and phones when the robber has gone.
    Meek,
    /// Does as told, and presses a silent alarm.
    Sly,
    /// Has a shotgun under the counter.
    Bold,
}
pub fn temper(seed: u32) -> Temper {
    match chance(seed, 0, 1) {
        r if r < 0.06 => Temper::Bold,
        r if r < 0.20 => Temper::Sly,
        _ => Temper::Meek,
    }
}

/// What the keeper sees this frame.
#[derive(Clone, Copy, Debug)]
pub struct Sees {
    /// A weapon points at the keeper with nothing between.
    pub aimed: bool,
    /// From the counter to the robber.
    pub distance: f32,
    pub alive: bool,
    /// The robber reaches for the money.
    pub grab: bool,
    /// The alarm under the counter is cut off.
    pub hushed: bool,
    /// Somebody else holds a gun on them all the while.
    pub kept: bool,
    pub dt: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// It is a robbery now.
    Started,
    /// The robber has this much more.
    Paid(i64),
    /// The shotgun comes up.
    Draws,
    Shoots,
    /// The phone call is over: the police know.
    Call,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Calm,
    /// Hands up, the bag fills.
    Robbed,
    /// Shotgun in hand.
    Fights,
    /// It is over, and the keeper is not himself for a while.
    Shaken,
}

#[derive(Clone, Debug, Default)]
pub struct Stickup {
    pub state: State,
    seed: u32,
    aimed: f32,
    since: f32,
    bag: f32,
    paid: bool,
    /// Seconds until the call is over.
    call: Option<f32>,
    called: bool,
    shot: f32,
    rest: f32,
    /// How much of the till is still missing from last time: 1 all of it.
    missing: f32,
}

impl Stickup {
    /// How full the bag is, for the hint.
    pub fn progress(&self, till: Till) -> f32 {
        (self.bag / till.fill).min(1.0)
    }
    pub fn money_left(&self) -> bool {
        !self.paid
    }

    /// The keeper still has something to do, so they must not be taken off the street with the player gone.
    pub fn unfinished(&self) -> bool {
        self.call.is_some() || !self.called && self.state != State::Calm
    }
    /// Time passes with nobody in the shop.
    pub fn wait(&mut self, dt: f32, till: Till) {
        self.rest -= dt;
        self.fill_up(dt, till);
        if self.state == State::Shaken && self.rest <= 0.0 {
            *self = self.again();
        }
    }
    /// The next robbery here: somebody calm, and the till as it is.
    pub fn again(&self) -> Stickup {
        Stickup { missing: self.missing, ..Stickup::default() }
    }
    fn fill_up(&mut self, dt: f32, till: Till) {
        self.missing = (self.missing - dt / till.refill).max(0.0);
    }

    /// `seed` belongs to this keeper and this robbery; it is read when a robbery starts.
    pub fn tick(&mut self, sees: Sees, till: Till, seed: u32) -> Vec<Event> {
        let mut out = Vec::new();
        self.fill_up(sees.dt, till);
        let there = 1.0 - self.missing;
        let bounty = |seed: u32, share: f32| ((between(seed, 0, 2, till.payout.0, till.payout.1) * share * there).round() as i64).max(1);
        if self.state == State::Shaken || self.paid {
            self.rest -= if sees.kept { 0.0 } else { sees.dt };
            if self.rest <= 0.0 && self.call.is_none() && sees.alive {
                *self = self.again();
                return out;
            }
        }
        if !sees.alive {
            // Nobody phones any more, and nobody guards the till.
            self.call = None;
            if sees.grab && !self.paid && sees.distance < HAND {
                if self.state == State::Calm {
                    self.seed = seed;
                    out.push(Event::Started);
                }
                out.push(Event::Paid(bounty(self.seed, 1.0)));
                self.empty(till, 1.0);
            }
            return out;
        }

        if let Some(left) = &mut self.call {
            *left -= sees.dt;
            if *left <= 0.0 {
                (self.call, self.called) = (None, true);
                out.push(Event::Call);
            }
        }
        let gone = sees.distance > GONE && !sees.kept;
        match self.state {
            State::Calm => {
                self.aimed = if sees.aimed { self.aimed + sees.dt } else { 0.0 };
                if self.aimed >= HOLD {
                    *self = Stickup { state: State::Robbed, seed, ..self.again() };
                    if temper(seed) == Temper::Sly && !sees.hushed {
                        self.call = Some(between(seed, 0, 3, 1.2, 3.4));
                    }
                    out.push(Event::Started);
                }
            }
            State::Robbed => {
                self.since += sees.dt;
                if gone {
                    self.empty(till, 0.0);
                } else if temper(self.seed) == Temper::Bold && !sees.kept && self.since >= between(self.seed, 0, 4, 1.6, 3.2) {
                    (self.state, self.shot) = (State::Fights, 0.5);
                    out.push(Event::Draws);
                } else {
                    self.bag += sees.dt;
                    let full = self.bag >= till.fill;
                    if (full || sees.grab && self.bag > 0.5) && sees.distance < HAND {
                        let share = self.progress(till);
                        out.push(Event::Paid(bounty(self.seed, share)));
                        self.empty(till, share);
                    }
                }
            }
            State::Fights if gone => self.empty(till, 0.0),
            State::Fights => {
                self.shot -= sees.dt;
                if self.shot <= 0.0 && sees.distance < GUN_REACH {
                    self.shot = SHOT_EVERY;
                    out.push(Event::Shoots);
                }
            }
            State::Shaken => {
                if gone && !self.called && self.call.is_none() {
                    self.call = Some(between(self.seed, 0, 5, 4.0, 9.0));
                }
            }
        }
        out
    }

    /// It is over, with this share of what was there gone.
    fn empty(&mut self, till: Till, share: f32) {
        self.missing += (1.0 - self.missing) * share;
        self.state = State::Shaken;
        self.paid = true;
        self.rest = till.cooldown * between(self.seed, 0, 6, 0.9, 1.15);
    }
}
