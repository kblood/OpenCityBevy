//! What is worth another look: a hard crash, or a jump that was long or high.

/// Metres a second into the obstacle. Less is a dent.
pub const HARD: f32 = 11.0;
/// A car flies when it is this far over the ground, and has landed when it is nearer than that.
const FLIES: f32 = 0.3;
const LANDS: f32 = 0.12;
/// A big jump lasts so many seconds, or goes so high.
pub const LONG: f64 = 0.9;
pub const HIGH: f32 = 2.2;
/// Seconds that belong to it: before a crash, before a jump, and after either.
pub const BEFORE: f64 = 3.0;
const RUN_UP: f64 = 1.6;
pub const AFTER: f64 = 1.3;
/// The whole of it is never longer, and it is offered for so long. Together they have to fit on the tape.
pub const LONGEST: f64 = 6.5;
pub const OFFER: f64 = 5.0;
const _: () = assert!(LONGEST + OFFER <= crate::tape::SECONDS as f64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Crash,
    Jump,
}

/// All in seconds of the game's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub kind: Kind,
    pub from: f64,
    /// The take-off of a jump; for a crash the same as `at`.
    pub begun: f64,
    /// The impact, or the landing.
    pub at: f64,
    pub until: f64,
    /// How hard the hit was.
    pub hard: f32,
}

/// Finds the moments, from one frame to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Watcher {
    /// Since when it is in the air, and how high it was.
    flight: Option<(f64, f32)>,
    moment: Option<Moment>,
}

impl Watcher {
    pub fn forget(&mut self) {
        *self = Watcher::default();
    }

    /// `hit` is the hardest hit of this frame, `over` how far the car is over the ground, if somebody sits in it.
    pub fn step(&mut self, now: f64, hit: Option<f32>, over: Option<f32>) {
        let hit = hit.filter(|h| *h >= HARD);
        match (self.flight, over) {
            (_, None) => self.flight = None,
            (None, Some(over)) if over > FLIES => self.flight = Some((now, over)),
            (Some((since, high)), Some(over)) if over >= LANDS && hit.is_none() => self.flight = Some((since, high.max(over))),
            (Some((since, high)), Some(_)) => {
                self.flight = None;
                if now - since >= LONG || high >= HIGH {
                    self.landed(now, since, hit.unwrap_or(0.0));
                    return;
                }
            }
            _ => {}
        }
        if let Some(hard) = hit {
            self.hit(now, hard);
        }
    }

    fn landed(&mut self, now: f64, since: f64, hard: f32) {
        // A car that a crash has thrown into the air: the crash is the thing to see.
        if let Some(m) = &mut self.moment
            && m.kind == Kind::Crash
            && since <= m.until
        {
            m.until = (now + AFTER).min(m.from + LONGEST);
            return;
        }
        let from = (since - RUN_UP).max(now + AFTER - LONGEST);
        self.moment = Some(Moment { kind: Kind::Jump, from, begun: since.max(from), at: now, until: now + AFTER, hard });
    }
    fn hit(&mut self, now: f64, hard: f32) {
        match &mut self.moment {
            // What comes right after belongs to it, and only a harder crash is the one to look at.
            Some(m) if now <= m.until && (m.kind == Kind::Jump || hard <= m.hard) => {
                m.until = (now + AFTER).min(m.from + LONGEST);
            }
            moment => *moment = Some(Moment { kind: Kind::Crash, from: now - BEFORE, begun: now, at: now, until: now + AFTER, hard }),
        }
    }

    /// What may be seen again just now: all of it is over, and not for long.
    pub fn offered(&self, now: f64) -> Option<Moment> {
        self.moment.filter(|m| (m.until..m.until + OFFER).contains(&now))
    }
}
