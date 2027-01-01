//! An officer on foot: what they do by star level, and the handcuffs.

/// Seconds from first sight to the draw, and the aim held before the first shot.
const REACTION: f64 = 0.38;
const TELEGRAPH: f64 = 0.6;
const SHOT_EVERY: f64 = 0.55;
const MAGAZINE: u32 = 12;
const RELOAD: f64 = 2.4;
pub const SIGHT: f32 = 47.0;
const SHOUT_RANGE: f32 = 30.0;
const SHOUT_EVERY: f64 = 4.5;
/// At two stars an officer stops this near an armed suspect and gives the order this long.
pub const ORDER_RANGE: f32 = 12.0;
pub const WARNING: f64 = 5.0;
/// Shooting officers keep this far away.
pub const ENGAGE_RANGE: f32 = 20.0;
/// So far they stay from a car on fire, and what they call to whoever sits in it.
pub const FIRE_RANGE: f32 = 12.0;
pub const BURNS: &str = "Get out, it is burning!";
/// Faster than this on foot, or in a car, is running from an order.
const FLEE: (f32, f32) = (2.6, 3.0);
pub const GRAB_RANGE: f32 = 1.25;
/// A car slower than this can be opened.
pub const CAR_STOPPED: f32 = 1.2;
pub const RUN: f32 = 4.3;
pub const DRAWN_WALK: f32 = 2.2;
pub const SEARCH_WALK: f32 = 1.8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    /// One star: walk up and cuff.
    Arrest,
    /// Two: gun out, an order, and shots after a warning or at a threat.
    Warn,
    /// Three and more, or after an attack on the police.
    Shoot,
}
pub fn stance(stars: u8, hostile: bool) -> Stance {
    match stars {
        _ if hostile => Stance::Shoot,
        0 | 1 => Stance::Arrest,
        2 => Stance::Warn,
        _ => Stance::Shoot,
    }
}

/// What an officer knows of the suspect this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sense {
    pub now: f64,
    pub stars: u8,
    /// The suspect attacked the police.
    pub hostile: bool,
    pub distance: f32,
    /// In sight, with nothing between.
    pub sees: bool,
    /// The officer's gun has a clear way to the suspect.
    pub clear_shot: bool,
    pub armed: bool,
    pub aiming: bool,
    /// Shot or hit somebody a moment ago.
    pub fighting: bool,
    pub driving: bool,
    pub speed: f32,
    /// Hands up, or cuffed: nobody shoots.
    pub gave_up: bool,
    /// Sits in a car on fire: nobody shoots at it or goes near it.
    pub burns: bool,
    /// Down behind the door of the car: no shot now.
    pub ducks: bool,
    /// A colleague goes and puts the cuffs on; this one covers them from the car.
    pub covers: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plan {
    /// Close in to this far; `None` stands still.
    pub close_to: Option<f32>,
    pub drawn: bool,
    pub aim: bool,
    pub fire: bool,
    /// Would shoot, but there is no clear way to the suspect.
    pub blocked: bool,
    /// Better from behind a car.
    pub cover: bool,
    pub grab: bool,
    pub shout: Option<&'static str>,
}

#[derive(Clone, Debug)]
pub struct Brain {
    seen_since: Option<f64>,
    warned_at: Option<f64>,
    last: Option<Stance>,
    next_shot: f64,
    next_shout: f64,
    rounds: u32,
    reloaded_at: f64,
    /// Shots at this suspect, which settle the aim.
    shots: u32,
}
impl Default for Brain {
    fn default() -> Brain {
        Brain {
            seen_since: None,
            warned_at: None,
            last: None,
            next_shot: 0.0,
            next_shout: 0.0,
            rounds: MAGAZINE,
            reloaded_at: 0.0,
            shots: 0,
        }
    }
}
impl Brain {
    pub fn reloading(&self, now: f64) -> bool {
        now < self.reloaded_at
    }

    pub fn think(&mut self, s: &Sense) -> Plan {
        let stance = stance(s.stars, s.hostile);
        if self.last != Some(stance) {
            (self.last, self.next_shout) = (Some(stance), s.now);
            if stance != Stance::Warn {
                self.warned_at = None;
            }
        }
        if s.sees {
            self.seen_since.get_or_insert(s.now);
        } else {
            (self.seen_since, self.shots) = (None, 0);
        }
        let watched = self.seen_since.map_or(0.0, |t| s.now - t);
        let ready = s.sees && watched >= REACTION;
        let can_cuff = !s.burns && (s.gave_up || (!s.fighting && !(s.armed && s.aiming) && (!s.driving || s.speed < CAR_STOPPED)));
        let mut plan = Plan { close_to: Some(0.0), ..Plan::default() };
        let (line, shoot) = match stance {
            _ if s.burns => {
                plan.close_to = Some(FIRE_RANGE);
                (BURNS, false)
            }
            _ if s.gave_up => {
                plan.drawn = stance != Stance::Arrest && ready;
                plan.aim = plan.drawn;
                ("Stay where you are!", false)
            }
            Stance::Arrest => (if s.driving { "Police! Pull over!" } else { "Police! Stop!" }, false),
            Stance::Warn => {
                if ready && s.distance <= SHOUT_RANGE {
                    self.warned_at.get_or_insert(s.now);
                }
                plan.drawn = ready || self.warned_at.is_some();
                plan.aim = plan.drawn && s.sees;
                plan.close_to = Some(if s.armed { ORDER_RANGE } else { 0.0 });
                let threat = s.armed && (s.aiming || s.fighting);
                let runs = s.speed > if s.driving { FLEE.1 } else { FLEE.0 };
                let warned = self.warned_at.is_some_and(|t| s.now - t >= WARNING);
                let line = match (s.armed, s.driving) {
                    (true, _) => "Drop the weapon!",
                    (_, true) => "Out of the car! Hands where I can see them!",
                    _ => "Get on the ground!",
                };
                (line, threat || (warned && (runs || s.armed)))
            }
            Stance::Shoot => {
                let calm = can_cuff && !s.armed;
                plan.drawn = ready || self.shots > 0;
                plan.aim = plan.drawn && s.sees;
                if s.sees && !calm {
                    plan.close_to = Some(ENGAGE_RANGE);
                    plan.cover = s.distance <= ENGAGE_RANGE + 14.0;
                } else if s.sees && s.covers {
                    plan.close_to = None;
                    plan.cover = true;
                }
                (if calm { "Get on the ground!" } else { "Open fire!" }, !calm || s.distance > ORDER_RANGE)
            }
        };
        if s.sees && s.distance < SHOUT_RANGE && s.now >= self.next_shout {
            self.next_shout = s.now + SHOUT_EVERY;
            plan.shout = Some(line);
        }
        plan.grab = can_cuff && s.sees && s.distance <= GRAB_RANGE && (s.gave_up || stance == Stance::Arrest || !s.armed);
        if plan.grab {
            plan.close_to = None;
            return plan;
        }
        if s.sees && plan.close_to.is_some_and(|d| d > 0.0 && s.distance <= d) {
            plan.close_to = None;
        }
        if shoot && plan.aim && !s.clear_shot {
            // Come round whatever is in the way.
            (plan.blocked, plan.cover) = (true, false);
        }
        let steady = !s.ducks && watched >= REACTION + TELEGRAPH && s.now >= self.next_shot && !self.reloading(s.now);
        if shoot && plan.aim && s.clear_shot && steady {
            plan.fire = true;
            self.shots += 1;
            self.next_shot = s.now + SHOT_EVERY;
            self.rounds -= 1;
            if self.rounds == 0 {
                (self.rounds, self.reloaded_at) = (MAGAZINE, s.now + RELOAD);
            }
        }
        plan
    }

    /// How well the next shot goes, 0 to 1: worse far away and at a moving suspect, better with each shot.
    pub fn skill(&self, distance: f32, speed: f32) -> f32 {
        let spread = (1.0 + 0.16 * distance + 2.0 * speed.min(4.0)) * (1.0 - 0.07 * self.shots as f32).max(0.8);
        (1.0 - spread / 14.0).clamp(0.1, 0.8)
    }
}

/// How far a shot of this skill goes off in one metre, as combat scatters it.
pub fn scatter(distance: f32, speed: f32, skill: f32) -> f32 {
    ((1.0 + 0.16 * distance + 2.0 * speed.min(4.0)).to_radians() * (1.5 - skill)).tan()
}

/// Cuffing takes this long. The suspect breaks free by filling a bar that drains.
pub const CUFF_SECONDS: f32 = 3.0;
const MASH: f32 = 0.14;
const DRAIN: f32 = 0.3;
/// How long a shoved officer is down.
pub const SHOVED: f64 = 2.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cuffs {
    Going,
    Closed,
    Broken,
}
/// The first seconds of being cuffed, when the presses do not count yet.
const GRACE: f32 = 1.0;
#[derive(Clone, Copy, Debug, Default)]
pub struct Struggle {
    pub done: f32,
    pub free: f32,
    /// Seconds since the cuffs began. Presses in the first second do not count: the press that offered a bribe is not a fight.
    pub age: f32,
}
impl Struggle {
    pub fn step(&mut self, dt: f32, presses: u32) -> Cuffs {
        self.done += dt / CUFF_SECONDS;
        self.age += dt;
        let presses = if self.age < GRACE { 0 } else { presses };
        self.free = (self.free + MASH * presses as f32 - DRAIN * dt).max(0.0);
        match () {
            _ if self.free >= 1.0 => Cuffs::Broken,
            _ if self.done >= 1.0 => Cuffs::Closed,
            _ => Cuffs::Going,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs a brain for some seconds: shots fired, the first of them, and whether it grabbed.
    fn run(seconds: f64, sense: Sense) -> (u32, Option<f64>, bool) {
        let mut brain = Brain::default();
        let (mut shots, mut first, mut grabbed) = (0, None, false);
        for i in 0..(seconds * 30.0) as u32 {
            let now = i as f64 / 30.0;
            let plan = brain.think(&Sense { now, ..sense });
            if plan.fire {
                shots += 1;
                first.get_or_insert(now);
            }
            grabbed |= plan.grab;
        }
        (shots, first, grabbed)
    }

    #[test]
    fn force_goes_with_the_stars() {
        let s = Sense { distance: 10.0, sees: true, clear_shot: true, armed: true, speed: 4.0, ..Sense::default() };
        assert_eq!(run(20.0, Sense { stars: 1, ..s }).0, 0, "one star never shoots");
        let (shots, first, _) = run(20.0, Sense { stars: 2, ..s });
        assert!(shots > 0 && first.unwrap() >= WARNING, "two stars warn first");
        let (_, first, _) = run(20.0, Sense { stars: 3, ..s });
        assert!((0.9..1.5).contains(&first.unwrap()), "three shoot after a moment");
        assert!(run(20.0, Sense { stars: 1, hostile: true, ..s }).0 > 0, "an attacked force shoots");
        assert_eq!(run(20.0, Sense { stars: 5, clear_shot: false, ..s }).0, 0, "not through a wall or a colleague");
        assert_eq!(run(20.0, Sense { stars: 5, gave_up: true, ..s }).0, 0, "not at raised hands");
        assert_eq!(run(20.0, Sense { stars: 5, burns: true, ..s }).0, 0, "nor into a fire");
    }

    #[test]
    fn only_a_quiet_suspect_within_reach_is_grabbed() {
        let s = Sense { stars: 1, distance: 1.0, sees: true, clear_shot: true, ..Sense::default() };
        assert!(run(1.0, s).2);
        assert!(!run(1.0, Sense { distance: 3.0, ..s }).2);
        assert!(!run(1.0, Sense { fighting: true, ..s }).2);
        assert!(!run(1.0, Sense { driving: true, speed: 5.0, ..s }).2);
        assert!(run(1.0, Sense { stars: 4, gave_up: true, armed: true, ..s }).2);
        assert!(!run(1.0, Sense { driving: true, burns: true, gave_up: true, ..s }).2, "not out of a fire");
    }

    #[test]
    fn mashing_fast_breaks_the_cuffs() {
        let struggle = |per_second: f32| {
            let (mut s, mut owed) = (Struggle::default(), 0.0);
            loop {
                owed += per_second / 60.0;
                let presses = owed as u32;
                owed -= presses as f32;
                match s.step(1.0 / 60.0, presses) {
                    Cuffs::Going => {}
                    end => return end,
                }
            }
        };
        assert_eq!((struggle(0.0), struggle(4.0), struggle(7.0)), (Cuffs::Closed, Cuffs::Closed, Cuffs::Broken));
    }
}
