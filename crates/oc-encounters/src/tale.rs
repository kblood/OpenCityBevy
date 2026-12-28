//! What can happen in the street, and when and where it may.

use crate::{
    memory::{Feeling, Known},
    ways::District::{self, *},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tale {
    /// A purse snatcher.
    Purse,
    /// A driver whose car has died.
    Stranded,
    /// A car thief at work.
    Thief,
    /// Two drivers after a bump.
    Quarrel,
    /// A hitchhiker with a story.
    Hitcher,
    /// An actor who has to be on stage.
    Late,
    /// Somebody who drank too much and wants to go home.
    Drunk,
    /// A shop thief on the way out.
    Shoplifter,
    /// A courier who lost a parcel.
    Parcel,
    /// A street racer at the lights.
    Racer,
    /// A boat that came loose.
    Adrift,
    /// Two collectors at a stall.
    Shakedown,
    /// A security van on its round.
    Van,
    /// Somebody plays for coins.
    Busker,
    /// Three cups and a pea.
    Cups,
    /// A wallet on the pavement.
    Wallet,
    /// Somebody is made to hand over what the cash machine gave.
    Cashpoint,
    /// Somebody took a picture of the player and the police.
    Photo,
    /// Somebody from before who has not forgotten a kindness.
    Thanks,
    /// Somebody from before who has not forgotten the other thing.
    Grudge,
    /// The driver whose car the player woke: it still runs, and there is a seat in it.
    Again,
    /// The street racer once more.
    Rematch,
    /// A musician whose band is on the boat already.
    Ferry,
    /// What a passenger left on the back seat.
    Bag,
}
use Tale::*;

pub const ALL: [Tale; 24] = [
    Purse, Stranded, Thief, Quarrel, Hitcher, Late, Drunk, Shoplifter, Parcel, Racer, Adrift, Shakedown, Van, Busker, Cups, Wallet,
    Cashpoint, Photo, Thanks, Grudge, Again, Rematch, Ferry, Bag,
];

/// Where it takes place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needs {
    Pavement,
    /// A car's length at the kerb, with the pavement beside it.
    Kerb,
    /// The kerb just before traffic lights.
    Lights,
    ShopDoor,
    Shore,
    /// A cash machine on a wall.
    Machine,
}
/// How the player has to be under way when it begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Any,
    Foot,
    Car,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Any,
    Dry,
    /// Any weather, but three times as often in the rain.
    RatherWet,
}

pub struct Rule {
    pub id: &'static str,
    pub needs: Needs,
    /// Empty: anywhere.
    pub districts: &'static [District],
    /// From and until this hour; it may go past midnight.
    pub hours: (f32, f32),
    pub sky: Sky,
    /// Only when the police lost the player not long ago. Nothing at all begins while they are after the player.
    pub shaken: bool,
    pub by: By,
    pub weight: f32,
    /// It goes on while the police are after the player.
    pub bold: bool,
}

const TOWN: &[District] = &[Downtown, Midrise];
const STREETS: &[District] = &[Downtown, Midrise, Corridor];
const LANDS: &[District] = &[Downtown, Midrise, Corridor, Suburb];

impl Tale {
    pub fn rule(self) -> Rule {
        let rule = |id, needs, districts, hours, weight| Rule {
            id,
            needs,
            districts,
            hours,
            sky: Sky::Any,
            shaken: false,
            by: By::Any,
            weight,
            bold: false,
        };
        match self {
            Purse => Rule { bold: true, ..rule("purse", Needs::Pavement, STREETS, (8.0, 24.0), 1.2) },
            Stranded => Rule { sky: Sky::RatherWet, ..rule("stranded", Needs::Kerb, &[], (0.0, 24.0), 1.0) },
            Thief => Rule { bold: true, ..rule("thief", Needs::Kerb, LANDS, (17.0, 6.0), 1.2) },
            Quarrel => rule("quarrel", Needs::Kerb, LANDS, (7.0, 21.0), 1.0),
            Hitcher => Rule { by: By::Car, ..rule("hitcher", Needs::Pavement, &[Edge, Corridor, Suburb, Midrise], (6.0, 23.0), 1.0) },
            Late => Rule { by: By::Car, ..rule("late", Needs::Pavement, LANDS, (17.0, 21.0), 1.4) },
            Drunk => rule("drunk", Needs::Pavement, STREETS, (21.0, 4.0), 1.6),
            Shoplifter => Rule { bold: true, ..rule("shoplifter", Needs::ShopDoor, &[], (8.0, 20.0), 1.4) },
            Parcel => rule("parcel", Needs::Pavement, STREETS, (8.0, 19.0), 1.0),
            Racer => Rule { by: By::Car, ..rule("racer", Needs::Lights, &[], (9.0, 3.0), 1.4) },
            Adrift => Rule { sky: Sky::Dry, ..rule("adrift", Needs::Shore, &[Edge], (7.0, 20.0), 2.0) },
            Shakedown => rule("shakedown", Needs::Pavement, STREETS, (9.0, 19.0), 1.0),
            Van => Rule { bold: true, ..rule("van", Needs::Kerb, TOWN, (9.0, 18.0), 0.9) },
            Busker => Rule { sky: Sky::Dry, by: By::Foot, ..rule("busker", Needs::Pavement, TOWN, (10.0, 22.0), 0.8) },
            Cups => Rule { sky: Sky::Dry, by: By::Foot, ..rule("cups", Needs::Pavement, STREETS, (9.0, 20.0), 1.0) },
            Wallet => Rule { by: By::Foot, ..rule("wallet", Needs::Pavement, LANDS, (6.0, 24.0), 0.9) },
            Cashpoint => Rule { bold: true, ..rule("cashpoint", Needs::Machine, &[], (8.0, 24.0), 0.9) },
            Photo => Rule { shaken: true, by: By::Foot, ..rule("photo", Needs::Pavement, LANDS, (7.0, 23.0), 4.0) },
            // These two come only when somebody has a reason, and then before all others.
            Thanks => Rule { by: By::Foot, ..rule("thanks", Needs::Pavement, &[], (7.0, 23.0), 6.0) },
            Grudge => Rule { by: By::Foot, ..rule("grudge", Needs::Pavement, &[], (0.0, 24.0), 6.0) },
            Again => Rule { by: By::Foot, ..rule("again", Needs::Kerb, &[], (6.0, 24.0), 7.0) },
            Rematch => Rule { by: By::Car, ..rule("rematch", Needs::Lights, &[], (9.0, 3.0), 6.0) },
            Ferry => Rule { by: By::Car, ..rule("ferry", Needs::Pavement, LANDS, (15.0, 23.0), 1.4) },
            // Never by chance: only after somebody has paid and gone.
            Bag => rule("bag", Needs::Pavement, &[], (0.0, 24.0), 0.0),
        }
    }
    /// Only for somebody whom the player has met before.
    pub fn has_past(self) -> bool {
        matches!(self, Thanks | Grudge | Again | Rematch | Bag)
    }
    /// Somebody made up who would have a reason for it, when a test or a mission asks and nobody has one.
    pub fn stranger(self, seed: u32, looks: u32) -> Known {
        let (tale, feeling) = match self {
            Grudge => (Purse, Feeling::Grudge),
            Again => (Stranded, Feeling::Thanks),
            Rematch => (Racer, Feeling::Rival),
            _ => (Purse, Feeling::Thanks),
        };
        Known { tale, seed, looks, feeling, wait: 0.0, place: None }
    }
    pub fn id(self) -> &'static str {
        self.rule().id
    }
    pub fn by_id(id: &str) -> Option<Tale> {
        ALL.into_iter().find(|t| t.id() == id)
    }
}

impl Rule {
    pub fn at_hour(&self, hour: f32) -> bool {
        let (from, to) = self.hours;
        if from < to { (from..to).contains(&hour) } else { hour >= from || hour < to }
    }
    pub fn in_district(&self, d: District) -> bool {
        self.districts.is_empty() || self.districts.contains(&d)
    }
}
