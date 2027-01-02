//! What goes over the wire. A change here needs a new [`PROTOCOL`] number: two games with different ones do not play together.

use crate::seam::Side;
use bevy::prelude::*;
use oc_contract::{Act, Cue, Fx, Harm, Keeper, OffRoad, OnLead, Pastime, Role};
use oc_figures::looks::{Diver, Looks};
use oc_vehicles::{
    damage::{Breaks, Stage},
    dent::Dent,
};
use serde::{Deserialize, Serialize};

pub const PROTOCOL: u32 = 7;
/// [`SharedState::cash`] of a guest the host has no purse for yet: the guest keeps what it has and says so with [`Word::Brings`].
pub const NO_PURSE: i64 = -1;
/// The host is 0, the guests are 1 to 3.
pub const MOST_GUESTS: u8 = 3;

/// A person or a vehicle, the same on every machine: who made it, and the maker's own count. The number stays when somebody else takes it
/// over. An `Entity` never goes over the wire.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NetId {
    pub maker: u8,
    pub count: u32,
}

/// On a mirror: whose machine moves and thinks for it just now. Everybody else only follows.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept(pub u8);

// ---- components of a mirror: an entity beside the game's own one, which the wire copies to the other players -------------------

/// Changes nearly every frame; the newest wins and a lost one does not matter.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
    /// The keeper's clock when it was so, to draw it a moment later and evenly.
    pub when: f64,
}

/// Changes seldom, and always arrives.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShownPerson {
    pub role: Role,
    pub seed: u32,
    pub act: Act,
    pub pastime: Option<Pastime>,
    /// The vehicle and the seat in it.
    pub seat: Option<(NetId, u8)>,
    /// Weapon id, empty for bare hands.
    pub holds: String,
    pub dead: bool,
    /// Which player this is: 0 the host, 1 to 3 a guest, `None` for the city's own people.
    pub player: Option<u8>,
    /// What a player wears from their wardrobe. The city's own people are drawn from their seed, and carry none.
    pub wears: Option<Box<Looks>>,
    /// The diving gear a player has on over it.
    pub diver: Option<Diver>,
    /// The dog they walk.
    pub lead: Option<OnLead>,
}

#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShownVehicle {
    pub model: String,
    pub paint: u32,
    pub keeper: Keeper,
    pub shape: f32,
    pub on_fire: bool,
    pub lights: bool,
    pub siren: bool,
    pub horn: bool,
    pub blinker: i8,
    pub off_road: Option<OffRoad>,
    /// Dents, glass, lamps, tyres and what stands open. Only a car with something that can break has them.
    pub marks: Option<Box<Marks>>,
}

/// A thing that is neither a person nor a vehicle and that the others are to see too: a stretcher, a hose, later a bag.
/// Where it is, its [`Place`] says.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShownThing {
    pub kind: ThingKind,
    /// Who has to do with it, and how.
    pub tie: Option<ShownTie>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ThingKind {
    /// Covered over the face: whoever lies on it is dead.
    Stretcher { covered: bool },
    /// The nozzle of a hose, `up` in radians.
    Nozzle { open: bool, up: f32 },
    /// Something thin from its place to `span` away: `of` 0 hose, 1 water, 2 cable.
    Bar { of: u8, thick: f32, span: Vec3 },
    /// A loose thing the figures know by name, such as "bag".
    Loose(String),
}

/// A person and a thing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShownTie {
    pub bond: Bond,
    pub who: Option<NetId>,
    /// In twentieths: how far they are onto it. At [`ShownTie::WHOLE`] they are on it and are no longer a person of their own.
    pub share: u8,
    /// What they look like, for whoever is drawn as part of the thing once the person is gone.
    pub looks: Option<Box<Looks>>,
}
impl ShownTie {
    pub const WHOLE: u8 = 20;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bond {
    Lies,
    Carries,
}

/// What can be seen of a car's damage, and of its doors, bonnet and boot. Numbers are in steps, so that a car which only burns
/// or leaks is not sent again every frame.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Marks {
    /// Health and engine in five hundredths of a whole: the car's `shape` follows from them.
    pub health: u16,
    pub engine: u16,
    pub stage: Stage,
    /// Wear of front, rear, left, right and top, in fiftieths.
    pub sides: [u8; 5],
    pub dents: Vec<Dent>,
    pub glass: [bool; 4],
    pub lamps: [bool; 4],
    pub breaks: Breaks,
    /// Damage and lost air of each tyre, in eighths.
    pub tyres: [[u8; 2]; 4],
    /// One bit for each panel: its lock is broken, it has torn off, a hand holds it open, it has not caught.
    pub loose: u8,
    pub torn: u8,
    pub held: u8,
    pub ajar: u8,
}

/// On a mirror, on its keeper's machine only: which players are near enough to need it, one bit each. The wire hides it from the others.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeenBy(pub u8);

// ---- words: always arrive, and in the order one player sent them ----------------------------------------------------------

/// From any player to any other. The host passes on what is between two guests.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Word {
    /// From the host, the first word to a new guest.
    Welcome {
        you: u8,
        at: Vec3,
        yaw: f32,
    },
    /// From the host, once a second and at once when it changes.
    Shared(Box<SharedState>),
    /// To the keeper of `what`: I want to have it, because I sit down at its wheel, or because you go away and I stay.
    Want {
        what: NetId,
    },
    /// The answer to `Want`, and also unasked for when the keeper goes away: from now on it is yours, with all that a mirror does not
    /// say (the keys of a car, what somebody was about to do), as the giving part writes it.
    Yours {
        what: NetId,
        more: Option<String>,
    },
    /// The answer to `Want` or `GetIn` when it cannot be.
    Refused {
        what: NetId,
        why: String,
    },
    /// To the keeper of the car: my own person sits down there or gets up.
    GetIn {
        car: NetId,
        seat: u8,
        force: bool,
    },
    GetOut {
        car: NetId,
        dive: bool,
    },
    /// Everybody shows it; nobody traces it again.
    Shot {
        by: NetId,
        from: Vec3,
        to: Vec3,
        hit: Option<NetId>,
    },
    /// To the keeper of `who`, who takes the health off.
    Hurt {
        who: NetId,
        by: Option<NetId>,
        amount: f32,
        how: Harm,
        at: Vec3,
        push: Vec3,
    },
    /// To the keeper of the other car.
    Crash {
        car: NetId,
        other: NetId,
        speed: f32,
        at: Vec3,
    },
    /// To the host: pays, or is paid when negative, out of the purse all share.
    Pay {
        amount: i64,
        why: String,
    },
    Effect {
        kind: Fx,
        at: Vec3,
        way: Vec3,
        size: f32,
    },
    Sound {
        name: String,
        at: Option<Vec3>,
        volume: f32,
        pitch: f32,
    },
    Voice {
        who: NetId,
        what: Cue,
    },
    Say {
        who: String,
        text: String,
        seconds: f32,
    },
    Notice {
        text: String,
        big: bool,
    },
    /// The sender is wanted, with so many stars; the others show it beside the name.
    Stars(u8),
    Chat(String),
    /// To the host, once on coming: the number this installation of the game made for itself, so that two of the same name do not
    /// share a purse.
    Install(u64),
    /// To the host: money from the sender's purse into that player's.
    Give {
        to: u8,
        amount: i64,
    },
    /// To the host: moved from cash into the account of the sender's purse, or out of it when negative.
    Banked {
        amount: i64,
    },
    /// From the host: the score of the game being played, empty when there is none.
    Score {
        rows: Vec<(u8, String)>,
        seconds_left: Option<f32>,
    },
    /// To the host, from a guest it has no purse for: the guest's own money, which that purse begins with.
    Brings {
        cash: i64,
        account: i64,
        dirty: i64,
    },
    /// To the host: dirty money put into the sender's purse, or taken out of it when negative.
    Dirty {
        amount: i64,
    },
}

/// What is played. Races, robbers, deathmatch, most money and hot car come later, each as a new one here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// Everybody does as they like.
    #[default]
    Free,
}

/// The rules of the game, chosen by the host. On a guest it is what the host last said.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    /// All use the host's purse. Without it everybody has their own, and the host keeps them all.
    pub shared_purse: bool,
    /// Players can hurt each other.
    pub friendly_fire: bool,
    pub mode: Mode,
}

/// The host's, the same for everybody but the purse.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SharedState {
    pub clock: f64,
    pub day: u32,
    pub hour: f32,
    /// rain, fog, cloud, wet, wind x, wind z, snow, cover, cold: as in `Weather`.
    pub weather: [f32; 9],
    /// The host's season lock and Snow setting (see [`Choices`]): a guest plays with them while it is together with the host.
    pub season: u8,
    pub snow: u8,
    pub rules: Rules,
    /// The purse of whoever this is sent to.
    pub cash: i64,
    pub account: i64,
    /// The goal on the screen, seconds left, and how many of how many.
    pub goal: String,
    pub seconds_left: Option<f32>,
    pub count: Option<(u32, u32)>,
    /// Marks on the map: key, place, icon by its name, shown at the rim when far.
    pub blips: Vec<(String, Vec3, String, bool)>,
    /// And the dirty money in it.
    pub dirty: i64,
}

/// What the host picked in its settings, sent with the day and the weather: the season lock (0 is Automatic, as in the settings) and the
/// Snow setting. The game fills it on the host every frame.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Choices {
    pub season: u8,
    pub snow: u8,
}

/// On a guest: the host's [`Choices`] as it last sent them. `None` until the first word comes.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostChoices(pub Option<Choices>);

/// The choices that count on this machine: while a guest plays together with the host, the host's; otherwise `None`, and the player's
/// own settings hold. The player's own settings are never changed by this.
pub fn played_by(side: Side, host: HostChoices) -> Option<Choices> {
    match side {
        Side::Guest(_) => host.0,
        _ => None,
    }
}

/// Who plays, for the list on the screen and the marks on the map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Friend {
    pub number: u8,
    pub name: String,
    /// There and back again, in milliseconds.
    pub ping: u32,
    /// Always known, however far away.
    pub at: Vec3,
    pub yaw: f32,
    /// The number of the master of this player's group, as the host has it; one's own number when apart from everybody.
    pub group: u8,
    /// Which way their camera looks, as a yaw.
    pub look: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_sends_its_season_and_snow_and_they_come_back_as_they_went() {
        let state = SharedState { season: 4, snow: 2, weather: [0.5; 9], ..default() };
        let bytes = serde_json::to_vec(&state).unwrap();
        let back: SharedState = serde_json::from_slice(&bytes).unwrap();
        assert_eq!((back.season, back.snow), (4, 2));
        assert_eq!(back, state);
    }

    #[test]
    fn a_guest_playing_together_has_the_hosts_choices_and_the_others_have_none() {
        let host = HostChoices(Some(Choices { season: 4, snow: 2 }));
        assert_eq!(played_by(Side::Guest(1), host), Some(Choices { season: 4, snow: 2 }));
        // The host itself, and a player alone, keep their own settings.
        assert_eq!(played_by(Side::Host, host), None);
        assert_eq!(played_by(Side::Alone, host), None);
        // A guest before the first word from the host has its own settings too.
        assert_eq!(played_by(Side::Guest(2), HostChoices(None)), None);
    }

    #[test]
    fn a_guest_follows_the_host_when_it_changes_and_has_its_own_back_after_leaving() {
        let mut host = HostChoices(Some(Choices { season: 4, snow: 0 }));
        assert_eq!(played_by(Side::Guest(1), host).map(|c| c.season), Some(4));
        host = HostChoices(Some(Choices { season: 1, snow: 2 }));
        assert_eq!(played_by(Side::Guest(1), host).map(|c| (c.season, c.snow)), Some((1, 2)));
        // Left: no choice counts any more, so the player's own settings hold.
        assert_eq!(played_by(Side::Alone, host), None);
    }
}
