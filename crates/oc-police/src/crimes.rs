//! What a crime weighs, and how acts add up to stars.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Offence {
    CarTheft,
    /// One star, just so; a second one the same day is no more than that.
    CycleTheft,
    CarJacking,
    Assault,
    Murder,
    OfficerHurt,
    OfficerKilled,
    ShotFired,
    WeaponShown,
    HitAndRun,
    Robbery,
    Damage,
    Burglary,
    /// Something small out of a shop.
    Shoplifting,
    /// Breaking free of the handcuffs.
    Resisting,
}

/// What a thief took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Loot {
    #[default]
    Car,
    Boat,
    Aircraft,
    Horse,
    Bicycle,
}

/// The heat at which each of the five stars comes on.
pub const STARS_AT: [f32; 5] = [20.0, 52.0, 94.0, 146.0, 205.0];
pub const MAX_HEAT: f32 = 230.0;
/// A second caller about a crime that is already known adds this share of its heat.
pub const FOLLOW_UP: f32 = 0.15;
/// What somebody does within this many seconds is one act: one bullet that is a shot, a wound and a death counts once.
pub const ONE_ACT: f64 = 2.0;

impl Offence {
    pub fn heat(self) -> f32 {
        match self {
            Offence::CarTheft | Offence::Burglary => 27.0,
            Offence::CycleTheft | Offence::Shoplifting => 20.0,
            Offence::CarJacking => 36.0,
            Offence::Assault | Offence::HitAndRun => 22.0,
            Offence::Murder => 46.0,
            Offence::OfficerHurt => 53.0,
            Offence::OfficerKilled => 70.0,
            Offence::ShotFired => 24.0,
            Offence::WeaponShown => 21.0,
            Offence::Robbery => 56.0,
            Offence::Damage => 6.0,
            Offence::Resisting => 32.0,
        }
    }
    /// Officers draw on somebody who did this.
    pub fn armed(self) -> bool {
        matches!(self, Offence::Murder | Offence::OfficerHurt | Offence::OfficerKilled | Offence::ShotFired | Offence::Robbery)
    }
    /// The dispatcher's words, as the search grows to `stars`. `loot` is what the suspect stole last.
    pub fn radio(self, stars: u8, loot: Loot) -> &'static str {
        match self {
            Offence::CarTheft if loot == Loot::Boat => "Stolen boat reported, units respond.",
            Offence::CarTheft if loot == Loot::Aircraft => "Stolen aircraft reported, units respond.",
            Offence::CarJacking if loot == Loot::Boat => "Boat taken by force, units respond.",
            Offence::CarJacking if loot == Loot::Aircraft => "Aircraft taken by force, units respond.",
            Offence::CarTheft if loot == Loot::Horse => "Stolen horse reported, units respond.",
            Offence::CarJacking if loot == Loot::Horse => "Horse taken by force, units respond.",
            Offence::CycleTheft => "Stolen bicycle reported, one unit take a look.",
            Offence::CarJacking if loot == Loot::Bicycle => "Rider pulled off a bicycle, units respond.",
            Offence::Resisting => "Suspect resisting arrest, units pursue.",
            Offence::ShotFired if stars >= 3 => "Shots fired, all units respond.",
            Offence::ShotFired => "Shots fired in the area, approach with caution.",
            Offence::Murder => "Person down, all units respond.",
            Offence::OfficerHurt | Offence::OfficerKilled if stars >= 4 => "Officer needs assistance, lethal force authorised.",
            Offence::OfficerHurt | Offence::OfficerKilled => "Officer under fire, all units respond.",
            Offence::CarJacking => "Carjacking reported, units respond.",
            Offence::CarTheft => "Stolen car reported, units respond.",
            Offence::WeaponShown => "Armed suspect threatening people, approach with caution.",
            Offence::Damage => "Vandalism reported, units respond.",
            Offence::HitAndRun => "Hit and run reported, units respond.",
            Offence::Robbery => "Robbery reported, units respond.",
            Offence::Burglary => "Break-in reported, units respond.",
            Offence::Shoplifting => "Shoplifter reported, one unit take a look.",
            Offence::Assault => "Assault reported, units respond.",
        }
    }
}

pub fn stars(heat: f32) -> u8 {
    STARS_AT.iter().filter(|t| heat >= **t).count() as u8
}

/// One thing somebody did, with every crime it was.
#[derive(Clone, Debug)]
pub struct Act {
    pub id: u32,
    pub began: f64,
    pub offences: Vec<Offence>,
    /// Heat it has added so far, and the stars before it.
    counted: f32,
    before: Option<u8>,
}
impl Act {
    pub fn new(id: u32, began: f64) -> Act {
        Act { id, began, offences: vec![], counted: 0.0, before: None }
    }
    /// The heat after the police learn that this act was `offence`. An act counts as the worst it was, and never brings more
    /// than one star.
    pub fn count(&mut self, offence: Offence, heat: f32) -> f32 {
        let before = *self.before.get_or_insert(stars(heat));
        let full = offence.heat();
        let add = if self.counted < full { full - self.counted } else { full * FOLLOW_UP };
        self.counted = self.counted.max(full);
        let mut after = heat + add;
        if matches!(offence, Offence::OfficerKilled | Offence::Resisting) && before < 5 {
            after = after.max(STARS_AT[before as usize]);
        }
        let cap = STARS_AT.get(before as usize + 1).map_or(MAX_HEAT, |next| next - 1.0);
        after.min(cap).max(heat)
    }
}
