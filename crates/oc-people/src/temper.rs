//! What sort of person somebody is, and what a fright does to them.

/// The four sorts of people in the street. Who somebody is follows from their seed, so it never changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    /// Careful: keeps away, does as told, calls it in.
    Commuter,
    /// Curious: looks on, films, runs from guns.
    Student,
    /// Bold: stands ground, hits back.
    Regular,
    /// Fearful: freezes or runs, then calls.
    Shopper,
}

/// Spreads neighbouring seeds over the whole range (murmur3's last step).
pub fn hash(seed: u32) -> u32 {
    let mut h = seed ^ 0x9E37_79B9;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^ (h >> 16)
}

impl Sort {
    pub fn of(seed: u32) -> Sort {
        match hash(seed) as f32 / u32::MAX as f32 {
            u if u < 0.35 => Sort::Commuter,
            u if u < 0.55 => Sort::Student,
            u if u < 0.75 => Sort::Regular,
            _ => Sort::Shopper,
        }
    }
    /// Dollars in the purse on an average day.
    pub fn purse(self) -> f32 {
        match self {
            Sort::Commuter => 45.0,
            Sort::Student => 22.0,
            Sort::Regular => 32.0,
            Sort::Shopper => 61.0,
        }
    }
    /// How likely they are to phone the police about what they saw.
    pub fn calls(self) -> f32 {
        match self {
            Sort::Commuter => 0.85,
            Sort::Student => 0.45,
            Sort::Regular => 0.35,
            Sort::Shopper => 0.95,
        }
    }
}

/// How likely somebody of this sort is to be out there at that hour, against the likeliest.
pub fn seen(who: Sort, district: &str, hour: f32) -> f32 {
    let hour = hour.rem_euclid(24.0);
    let (rush, night) = ((7.0..9.5).contains(&hour) || (16.0..18.5).contains(&hour), is_night(hour));
    match who {
        Sort::Commuter if rush => 1.0,
        Sort::Commuter if night => 0.3,
        Sort::Commuter => {
            if district == "downtown" {
                0.8
            } else {
                0.55
            }
        }
        Sort::Student if night => 1.0,
        Sort::Student => {
            if district == "midrise" {
                0.9
            } else {
                0.65
            }
        }
        Sort::Regular if district == "corridor" || night => 1.0,
        Sort::Regular => 0.6,
        Sort::Shopper if night => 0.12,
        Sort::Shopper if !(9.5..19.5).contains(&hour) || district == "corridor" => 0.4,
        Sort::Shopper => 1.0,
    }
}

/// The share of people who are out for a run.
pub fn jogging(district: &str, hour: f32, rain: f32) -> f32 {
    let hour = hour.rem_euclid(24.0);
    if rain > 0.3 || !(6.0..21.0).contains(&hour) {
        return 0.0;
    }
    let share = match district {
        "suburb" | "suburbs" | "park" => 0.14,
        "midrise" => 0.09,
        "downtown" => 0.04,
        _ => 0.02,
    };
    if (6.0..10.0).contains(&hour) || hour > 16.0 { share } else { share * 0.5 }
}

/// What somebody does whom the player runs into, for the `times`th time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shoved {
    Shouts,
    StepsBack,
    ComesAfter,
}
pub fn shoved(who: Sort, nerve: f32, times: u32) -> Shoved {
    match who {
        Sort::Shopper => Shoved::StepsBack,
        Sort::Commuter if times > 1 => Shoved::StepsBack,
        Sort::Regular if times > 1 && nerve > 0.25 => Shoved::ComesAfter,
        Sort::Student if times > 2 && nerve > 0.6 => Shoved::ComesAfter,
        _ => Shoved::Shouts,
    }
}

/// Something that frightens or interests people.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fright {
    Horn,
    Siren,
    Crash,
    Body,
    Fight,
    /// A weapon in somebody's hand.
    Weapon,
    /// Somebody with a hidden face.
    Mask,
    /// A car knocked somebody down.
    RunOver,
    Shot,
    Blast,
}
impl Fright {
    /// Seen, not heard: it needs a clear line of sight.
    pub fn needs_sight(self) -> bool {
        matches!(self, Fright::Body | Fright::Fight | Fright::Weapon | Fright::Mask | Fright::RunOver)
    }
}

/// From mild to strong; a stronger one takes over from a milder one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reaction {
    Ignore,
    Look,
    BackOff,
    Cower,
    Flee,
}

/// What `who` does about a fright `distance` metres away. `nerve` and `roll` run from 0 to 1.
pub fn react(who: Sort, nerve: f32, fright: Fright, distance: f32, roll: f32) -> Reaction {
    use Reaction::*;
    let near = |d: f32| distance < d;
    match fright {
        Fright::Horn => {
            if near(12.0) && roll < 0.6 {
                Look
            } else {
                Ignore
            }
        }
        Fright::Siren => {
            if roll < if who == Sort::Student { 0.6 } else { 0.25 } {
                Look
            } else {
                Ignore
            }
        }
        Fright::Crash => match who {
            _ if near(5.0) => BackOff,
            Sort::Shopper if near(9.0) => BackOff,
            _ if near(35.0) => Look,
            _ => Ignore,
        },
        Fright::Body => match who {
            Sort::Shopper if near(12.0) => Flee,
            Sort::Commuter if near(8.0) => BackOff,
            _ => Look,
        },
        Fright::RunOver => match who {
            Sort::Shopper if near(10.0) => Flee,
            _ if near(7.0) => BackOff,
            _ => Look,
        },
        Fright::Fight => match who {
            Sort::Shopper if near(9.0) => Flee,
            Sort::Shopper | Sort::Commuter if near(14.0) => BackOff,
            _ if near(3.0) => BackOff,
            _ => Look,
        },
        Fright::Weapon => match who {
            Sort::Shopper if near(5.0) && nerve < 0.3 => Cower,
            Sort::Shopper => Flee,
            Sort::Student if near(7.0) => Flee,
            Sort::Student => Look,
            Sort::Regular if nerve > 0.7 && !near(4.0) => Look,
            _ => BackOff,
        },
        Fright::Mask => match who {
            Sort::Shopper if near(7.0) => BackOff,
            Sort::Commuter if near(4.0) && nerve < 0.6 => BackOff,
            _ if near(9.0) => Look,
            _ => Ignore,
        },
        // About one in four goes down where they stand, more when it is close and they are fearful.
        Fright::Shot | Fright::Blast => {
            let freeze = 0.16 + if near(8.0) { 0.12 } else { 0.0 } + if who == Sort::Shopper { 0.14 } else { 0.0 } - nerve * 0.1;
            if fright == Fright::Shot && !near(70.0) && who == Sort::Regular {
                Look
            } else if roll < freeze {
                Cower
            } else {
                Flee
            }
        }
    }
}

/// Whether somebody who was hit with fists hits back.
pub fn hits_back(who: Sort, nerve: f32) -> bool {
    match who {
        Sort::Regular => nerve > 0.15,
        Sort::Student => nerve > 0.75,
        Sort::Commuter => nerve > 0.9,
        Sort::Shopper => false,
    }
}

/// How somebody held at gunpoint (or by a mugger) ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Pay,
    PayAndCall,
    Flee,
    Fight,
}
pub fn held_up(who: Sort, long_gun: bool) -> Outcome {
    match who {
        Sort::Commuter => Outcome::Pay,
        Sort::Student => Outcome::Flee,
        // Nobody squares up to a shotgun or a rifle.
        Sort::Regular if long_gun => Outcome::Pay,
        Sort::Regular => Outcome::Fight,
        Sort::Shopper => Outcome::PayAndCall,
    }
}

/// How full the pavements are by hour (1 at noon, fewest from 1 to 4) and in bad weather, `rain` from 0 to 1.
pub fn out_walking(hour: f32, rain: f32) -> f32 {
    let smooth = |x: f32, a: f32, b: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let hour = hour.rem_euclid(24.0);
    let sun = ((hour - 6.0) / 24.0 * std::f32::consts::TAU).sin();
    let day = 0.62 + 0.38 * smooth(sun, -0.55, 0.52);
    let evening = if hour < 12.0 { hour + 24.0 } else { hour };
    let late = smooth(evening, 21.0, 25.0) * (1.0 - smooth(evening, 28.0, 30.5));
    day * (1.0 - 0.45 * late) * (1.0 - 0.34 * (rain * 0.8).clamp(0.0, 1.0))
}
/// When musicians play in the street, and when people eat outside.
pub fn playtime(hour: f32) -> bool {
    (10.0..22.0).contains(&hour)
}
pub fn mealtime(hour: f32) -> bool {
    (11.5..14.0).contains(&hour) || (17.5..20.0).contains(&hour)
}

pub fn is_night(hour: f32) -> bool {
    !(6.5..20.5).contains(&hour)
}
