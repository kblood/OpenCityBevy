//! Decides when something happens, and what. Rare, one at a time, never the same twice in a row.

use crate::{
    dice::Dice,
    memory::Memory,
    tale::{ALL, By, Sky, Tale},
    ways::District,
};

/// How things stand round the player.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub hour: f32,
    pub rain: f32,
    pub district: District,
    pub by_car: bool,
    /// On the ground, alive, not in a menu, and not in somebody's cellar.
    pub free: bool,
    /// A mission or a job is on.
    pub mission: bool,
    pub stars: u8,
    /// On foot, not long after the player's car broke down.
    pub broke: bool,
}

/// Seconds of play before the first one, between two, and after one that the player never came near.
const FIRST: f32 = 100.0;
const PAUSE: (f32, f32) = (150.0, 320.0);
const MISSED: f32 = 40.0;
/// Somebody told the player to stay a little.
const SOON: f32 = 35.0;
/// The street needs a while after a mission or a chase.
const QUIET: f32 = 25.0;
/// So long people talk about how the police lost somebody.
const SHAKEN: f32 = 240.0;

#[derive(Clone, Debug)]
pub struct Director {
    dice: Dice,
    wait: f32,
    last: Option<Tale>,
    before: Option<Tale>,
    /// Seconds since the last star went, while anybody still speaks of it.
    shaken: Option<f32>,
}
impl Director {
    pub fn new(seed: u64) -> Director {
        Director { dice: Dice(seed), wait: FIRST, last: None, before: None, shaken: None }
    }

    /// Counts on. True when it is time to look for a place; ask again a little later when there was none.
    pub fn tick(&mut self, now: &Now, dt: f32) -> bool {
        if now.stars > 0 {
            self.shaken = Some(0.0);
        } else if let Some(s) = &mut self.shaken {
            *s += dt;
            if *s > SHAKEN {
                self.shaken = None;
            }
        }
        if now.mission || now.stars > 0 {
            self.wait = self.wait.max(QUIET);
            return false;
        }
        if !now.free {
            return false;
        }
        self.wait = (self.wait - dt).max(0.0);
        self.wait <= 0.0
    }

    pub fn may(&self, tale: Tale, now: &Now, memory: &Memory) -> bool {
        let rule = tale.rule();
        let old = !tale.has_past() || memory.reason(tale).is_some();
        old && !now.mission
            && now.stars == 0
            && now.free
            && self.last != Some(tale)
            && rule.at_hour(now.hour)
            && rule.in_district(now.district)
            && !(rule.sky == Sky::Dry && now.rain > 0.1)
            && (!rule.shaken || self.shaken.is_some())
            && match rule.by {
                By::Any => true,
                By::Foot => !now.by_car,
                By::Car => now.by_car,
            }
    }

    /// Draws one of those that may be. None when nothing fits.
    pub fn pick(&mut self, now: &Now, memory: &Memory) -> Option<Tale> {
        let mut sum = 0.0;
        let mut found = None;
        for tale in ALL {
            if !self.may(tale, now, memory) {
                continue;
            }
            let rule = tale.rule();
            let mut weight = rule.weight;
            if rule.sky == Sky::RatherWet && now.rain > 0.2 {
                weight *= 3.0;
            }
            // Whoever owes the player a lift comes when one is needed.
            if tale == Tale::Again && now.broke {
                weight *= 20.0;
            }
            if self.before == Some(tale) {
                weight *= 0.3;
            }
            sum += weight;
            if self.dice.unit() * sum < weight {
                found = Some(tale);
            }
        }
        found
    }

    /// It is on now.
    pub fn begun(&mut self, tale: Tale) {
        (self.before, self.last) = (self.last, Some(tale));
    }
    /// It is over. `met` says whether the player had anything of it, `tip` that the next one comes soon.
    pub fn ended(&mut self, met: bool, tip: bool) {
        self.wait = match (met, tip) {
            (_, true) => SOON,
            (true, _) => self.dice.between(PAUSE.0, PAUSE.1),
            _ => MISSED,
        };
    }
    /// Nothing for so long, for instance after a night at the station.
    pub fn rest(&mut self) {
        self.wait = self.wait.max(FIRST);
    }
}
