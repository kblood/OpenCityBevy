//! One connection to one target: it connects, the puzzle runs while the world goes on, the trace rises, and it ends in one of three
//! outcomes. What the outcome does to the world, and who comes, is decided here too, so the game only has to carry it out.

use crate::{
    puzzle::{Arrow, KEY, Puzzle, Reply},
    target::{Act, Kind, Target},
    trace::Trace,
};
use serde::{Deserialize, Serialize};

/// Seconds to connect before the puzzle starts. Nothing is traced meanwhile.
pub const CONNECT: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    /// The effect happens.
    In,
    /// The player stepped off: nothing happens, and the trace stays where it is.
    Out,
    /// The meter reached the top: the target answers, see [`Told`].
    Traced,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Phase {
    Connecting { left: f32 },
    Puzzle(Puzzle),
    Over(Outcome),
}

/// A connection to a target for one act.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub target: Target,
    pub act: Act,
    pub phase: Phase,
    pub trace: Trace,
    pub seed: u64,
    /// Seconds for each arrow of the puzzle; the settings set it. See [`Session::set_key_time`].
    #[serde(default = "default_key_time")]
    pub key_time: f32,
}

fn default_key_time() -> f32 {
    KEY
}

/// The law broken by an act that went in, for the game to write as a crime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Breach {
    None,
    Burglary,
    Robbery,
    CarTheft,
}

/// Who comes or is told. The game turns these into messages: a keeper's call, an alarm, the owner's phone, a patrol.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Told {
    /// The keeper and a guard of the place go to look.
    Guard,
    /// The owner of the car comes out.
    Owner,
    /// The police travel to the place, or to where the car is.
    Police,
    /// A patrol stops at the car on the road.
    Patrol,
    /// A police or army car: its own force comes.
    Force,
}

/// The end of a connection, ready to be carried out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub target: Target,
    pub act: Act,
    pub outcome: Outcome,
    pub breach: Breach,
    pub told: Vec<Told>,
}

impl Session {
    /// A connection for `act`, or `None` when the target does not take it.
    pub fn new(target: Target, act: Act, seed: u64) -> Option<Session> {
        target.takes(act).then(|| Session {
            target,
            act,
            phase: Phase::Connecting { left: CONNECT },
            trace: Trace::default(),
            seed,
            key_time: KEY,
        })
    }

    /// Seconds for each arrow, from the settings: for the puzzle that runs now, and for the one that comes next.
    pub fn set_key_time(&mut self, secs: f32) {
        self.key_time = secs;
        if let Phase::Puzzle(puzzle) = &mut self.phase {
            puzzle.set_limit(secs);
        }
    }

    pub fn outcome(&self) -> Option<Outcome> {
        match self.phase {
            Phase::Over(o) => Some(o),
            _ => None,
        }
    }

    /// The puzzle, while it runs.
    pub fn puzzle(&self) -> Option<&Puzzle> {
        match &self.phase {
            Phase::Puzzle(p) => Some(p),
            _ => None,
        }
    }

    /// Time goes on. Returns the outcome once, when this step ends the connection.
    pub fn tick(&mut self, dt: f32) -> Option<Outcome> {
        let dt = dt.max(0.0);
        match &mut self.phase {
            Phase::Connecting { left } => {
                *left -= dt;
                if *left <= 0.0 {
                    self.phase = Phase::Puzzle(Puzzle::new(self.target.level, self.seed).with_limit(self.key_time));
                }
                None
            }
            Phase::Puzzle(puzzle) => {
                self.trace.connected(self.target.level, dt);
                if self.trace.traced() {
                    return self.end(Outcome::Traced);
                }
                // Too late for the arrow that is up is a slip: the trace rises, and the same arrow stays up.
                if !puzzle.tick(dt) {
                    return None;
                }
                puzzle.late();
                self.trace.miss(self.target.level);
                if self.trace.traced() { self.end(Outcome::Traced) } else { None }
            }
            Phase::Over(_) => None,
        }
    }

    /// An arrow was pressed. Returns the outcome once, when this press ends the connection.
    pub fn press(&mut self, arrow: Arrow) -> Option<Outcome> {
        let level = self.target.level;
        let Phase::Puzzle(puzzle) = &mut self.phase else {
            return None;
        };
        match puzzle.press(arrow) {
            Reply::Step => None,
            Reply::Done => self.end(Outcome::In),
            Reply::Miss => {
                self.trace.miss(level);
                if self.trace.traced() { self.end(Outcome::Traced) } else { None }
            }
        }
    }

    /// The player steps off. Nothing happens; the trace stays.
    pub fn leave(&mut self) -> Option<Outcome> {
        self.end(Outcome::Out)
    }

    fn end(&mut self, outcome: Outcome) -> Option<Outcome> {
        if self.outcome().is_some() {
            return None;
        }
        self.phase = Phase::Over(outcome);
        Some(outcome)
    }

    /// What is to be carried out, once the connection is over.
    pub fn report(&self) -> Option<Report> {
        let outcome = self.outcome()?;
        let breach = match (outcome, self.target.kind) {
            // Nobody sees what a phone does: a clean hack at a place is no crime of its own. Going in through a door, or taking
            // things, makes the crime that it is.
            (Outcome::In, Kind::Camera | Kind::Door | Kind::Alarm | Kind::Lights | Kind::Cash) => Breach::None,
            (Outcome::Out, _) => Breach::None,
            // A traced hack is still the crime, and the police come for it.
            _ => breach(self.act),
        };
        Some(Report { target: self.target, act: self.act, outcome, breach, told: told(&self.target, self.act, outcome, breach) })
    }
}

/// The crime an act is, when it goes in. A stop on the road is no crime: nothing is taken, and the car's driver is let back in. The patrol
/// that comes for it is told by `told`, and that is not a report of a carjacking.
pub fn breach(act: Act) -> Breach {
    match act {
        Act::Unlock | Act::AlarmOff => Breach::Burglary,
        Act::Payout => Breach::Robbery,
        Act::Start | Act::OpenBoot => Breach::CarTheft,
        _ => Breach::None,
    }
}

/// Who is told. A place's keeper and guard come when a place's camera, door, alarm or lights are traced; the police come for any
/// breach and for a diverted alarm, a cash machine, a traced car, and a camera on the street. A car's owner comes out when its
/// engine, boot or lock is touched, and a patrol stops a car on the road.
pub fn told(target: &Target, act: Act, outcome: Outcome, breach: Breach) -> Vec<Told> {
    let mut out = Vec::new();
    let mut add = |t: Told| {
        if !out.contains(&t) {
            out.push(t);
        }
    };
    match (outcome, target.kind) {
        (Outcome::In, _) if act == Act::Divert => add(Told::Police),
        (Outcome::In, _) => {}
        (Outcome::Out, _) => {}
        (Outcome::Traced, Kind::Camera | Kind::Door | Kind::Alarm | Kind::Lights) => {
            if target.place.is_some() {
                add(Told::Guard);
            } else {
                add(Told::Police);
            }
        }
        (Outcome::Traced, Kind::Cash) => add(Told::Police),
        (Outcome::Traced, Kind::ParkedCar | Kind::CarEngine | Kind::CarBoot) => {
            add(Told::Owner);
            add(Told::Police);
        }
        (Outcome::Traced, Kind::CarLure) => add(Told::Owner),
        (Outcome::Traced, Kind::CarStop) => add(Told::Patrol),
        (Outcome::Traced, Kind::Signal | Kind::Lamps) => {}
    }
    if outcome != Outcome::Out && breach != Breach::None && matches!(target.kind, Kind::Door | Kind::Alarm) {
        add(Told::Police);
    }
    if outcome == Outcome::In && act == Act::Lure {
        add(Told::Owner);
    }
    if outcome == Outcome::In && act == Act::Stop {
        add(Told::Patrol);
    }
    if outcome != Outcome::Out
        && target.level == crate::target::LEVELS
        && matches!(target.kind, Kind::CarStop | Kind::ParkedCar | Kind::CarEngine)
    {
        add(Told::Force);
    }
    out
}
