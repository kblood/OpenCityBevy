//! What this crate needs that `oc-contract` does not have yet, and who should answer it. The game works without the answers, only
//! poorer: no police in the missions that call them, no real fire.

pub use crate::drive::StopLine;
use bevy::prelude::*;

/// The player is wanted with this many stars now, without a witness, because the story says so; 0 ends the search and drops every
/// report. **The police answer.** The same need as the economy's `ClearWanted`: core may join the two.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct SetWanted {
    pub stars: u8,
    /// Where the police start to look.
    pub at: Vec3,
}

/// Set this car on fire. **Vehicles answer** (`Vehicle.on_fire`). It blows up after `seconds` unless somebody puts it out.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Ignite {
    pub car: Entity,
    pub seconds: f32,
}

/// Water on a car: its fire is out when this has come for about two seconds. **Vehicles answer.** Sent each frame that a hose is on
/// it. `out` is true when the fire is to be out at once.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Douse {
    pub car: Entity,
    pub seconds: f32,
    pub out: bool,
}

/// Somebody else sends fire engines to the burning cars of the city: this crate then sends none of its own. The player's fire runs are
/// not touched by it. **Core** sets it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct FireServiceElsewhere(pub bool);

/// The lines at the traffic lights and what they show now, for the cars of this crate that keep to them. **Core writes it.** Without
/// it they drive as if there were no lights.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct StopLines(pub Vec<StopLine>);

/// The street of the race that is on, from behind the grid to past the last gate; `None` without a race. **Traffic stays out of it.**
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct RaceStreet(pub Option<(Vec2, Vec2)>);

/// Rings on the ground to draw this frame: where missions start, goals, race gates and stops for a fare. Written by this crate;
/// **core draws them** (a flat ring or a pillar of light in the retro style). They are not solid.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Rings(pub Vec<Ring>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub at: Vec3,
    pub radius: f32,
    /// `0xrrggbb`
    pub colour: u32,
}

/// How sure somebody in a mission is that the player is there, 0 to 1. Written by this crate each frame. **Core** may copy it to the
/// HUD's `Suspicion` while the police do not use that; without it the goal line warns.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Noticed(pub f32);

/// Who rings the player now, until they answer or it stops. Written by this crate each frame. **Core** hands it to the HUD.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Calling(pub Option<String>);

/// The story sends the police's helicopter to where the player is, as long as the goal lasts that says so. Written by this crate each
/// frame. **The police answer** from three stars on. When this ends, because the goal is done, lost or given up, it flies home.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct AirUnit(pub Option<AirCall>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirCall {
    pub at: Vec2,
    pub velocity: Vec2,
}

/// A taxi fare has paid and gets out. Written by this crate; the seed is the one of their face.
#[derive(Message, Clone, Copy, Debug)]
pub struct FareDone {
    pub seed: u32,
}

/// Something for a radio station to say between two songs, after a mission. **Sound answers**; it keeps the last few.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct RadioNews {
    /// A station's id, such as `low-tide`.
    pub station: String,
    pub text: String,
}

/// The player's hands are empty now, because the story says so: their weapons lie in a box at the police station, or they would not
/// draw one on this person. Written by this crate each frame. **Weapons and melee** treat it as they treat a swimmer: nothing is
/// drawn and no blow starts, and what the player carries is there again afterwards.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Unarmed(pub bool);

/// The player stands with their hands up for the police, or an officer has hold of them: until they run, draw, fire or break free, or
/// are at the station. **Core writes it** from the police. Who hunts the player by car or boat keeps off meanwhile.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caught(pub bool);

/// Straight to the start of a mission, however late in the story it is: every mission before it counts as finished, with the choices in
/// `tags` (`dead-air/tess`), nothing after it does, and the player stands at its start. For play scripts, and for whoever wants to look
/// at one mission. It throws away how far the player was, so **core** offers it nowhere in the finished game.
#[derive(Message, Clone, Debug, Default, PartialEq)]
pub struct StartAt {
    pub id: String,
    pub tags: Vec<String>,
}

/// Begins a mission that somebody of the city asks for (`asked_by` in its file), if nothing else is on, nobody is after the player
/// and it is still to be had. `who` stands there already: they take part in it instead of a second one of them. Their owner sends
/// `Release` to `"missions"` in the same frame, and gets them back the same way when their part is over. **This crate answers** with
/// `MissionStarted`, or not at all.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Begin {
    pub id: String,
    pub who: Option<(Entity, &'static str)>,
}

/// Which goal of which mission is on, counted from 0. Written by this crate each frame, for play scripts; empty without a mission.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Step {
    pub mission: String,
    pub goal: usize,
    pub of: usize,
}

/// The sequence that a mission has for this moment, by its file's name. **Core** plays it when it likes: no rule of a mission waits for
/// it or knows whether it was seen.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Film(pub String);

/// How the story ended, once it has: read from the finished missions, so it is there again after loading. Written by this crate.
/// **The economy and core** may answer. `Burnt`: nobody owes rent, food at the diner is free, the bank stays shut. `Signed`: rent comes
/// in every day, and the tower and its helicopter are the player's.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub enum StoryEnd {
    #[default]
    Open,
    Burnt,
    Signed,
}

// ---- the army's depot: mirrors of what `oc-army` has in its `wants.rs` ------------------------------------------------------------
//
// **Core passes them on.** Without an answer the depot is simply empty ground with the mission's own two guards.

/// Written by this crate each frame. `quiet` is the army's own. `guests` is new, and **the army answers** it: while it is on, the
/// barrier at the gate stays up and the guards take the player for somebody who belongs there, until a shot falls or somebody is
/// hurt. When both go off again while the player is still inside, the alarm goes at once, as always. Without `guests` only the loud way
/// is left: through the barrier.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DepotRules {
    pub quiet: bool,
    pub guests: bool,
}
/// The army's `DepotEvent::Alarm`.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DepotAlarm;

// ---- boats and aircraft --------------------------------------------------------------------------------------------------
//
// Nothing new to pass on: missions use the contract. What they expect of **water** and **air** for a boat or an aircraft in a file:
//
// * One of that model that lies or stands free somewhere is borrowed: its `Vehicle::keeper` becomes `Keeper::Story` and is set back
//   afterwards. `Teleport` brings it to the mission's place. While the keeper is `Story` it must neither be taken away because the
//   player is far off, nor be sent on a round, nor count as stolen when the player takes it.
// * Only if there is none, `MakeCar` with a boat's or an aircraft's model is sent. Whoever owns the model answers; **core** must not
//   make a car of it.
// * A boat that somebody of the mission steers has `Pedals` written by this crate, as a car has.
// * `GetIn` for seats 1 to 3 while the player is at the helm: somebody comes along.
// * `GetIn` for seats 0 to 3 of a boat at anchor out in the bay, which nobody of us can walk to: guests on a yacht, and somebody who
//   jumps from a pontoon onto a jet ski. The player climbs aboard from the water, at whichever side.
// * A boat of a mission may lie at anchor for minutes. It does not drift further than a few metres.

// ---- hideouts: mirrors of what `oc-hideouts` has in its `wants.rs`, as much of it as missions use -----------------------------
//
// **Core passes them on**, both ways. While [`Hideouts`] is empty nobody answers, and a mission brings its own guards.

/// Keep a hideout for a mission and fill it up again.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Reserve {
    pub by: String,
    pub hideout: String,
    pub fresh: bool,
}
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Reserved {
    pub by: String,
    pub hideout: String,
    /// Empty when it worked.
    pub refused: String,
}
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Unreserve {
    pub by: String,
}
/// Put a thing of the mission at the heart of a hideout, for the player to take.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct PlaceThing {
    pub by: String,
    pub hideout: String,
    pub key: String,
    pub name: String,
}
/// Raise the alarm in a hideout, or end it and send everybody back to their posts.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct SetAlarm {
    pub hideout: String,
    pub on: bool,
}
#[derive(Message, Clone, Debug, PartialEq)]
pub struct HideoutNews {
    pub hideout: String,
    pub what: Happened,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Happened {
    /// `Seen` or `Alarm`.
    Alarm,
    ThingTaken {
        key: String,
    },
}
/// The guards take the player for a guest until there is an alarm, the player hurts one of them or takes what is theirs, or the hideout
/// is given back. They do not help the player either.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct SetTruce {
    pub hideout: String,
    pub on: bool,
}
/// Every hideout's id and where its heart is, and its marks as `id/mark`: `("sunray-motel/cell", ..)`.
/// **Core** fills it from the heart and the `marks` of the list that hideouts keep.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Hideouts(pub Vec<(String, Vec3)>);

/// The mark the player has set on the map, or none: a taxi goes there too. **Core** writes it from the HUD's `Marker`.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct MapMark(pub Option<Vec2>);

/// What keeps the player from answering the phone and only others know of: nobody rings meanwhile. What shows a [`Goal`], a film and
/// the police are seen from here. **Core** writes it each frame.
///
/// [`Goal`]: oc_contract::Goal
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Occupied {
    /// Under water.
    pub dives: bool,
    /// A round, a race or a trial that runs against the clock.
    pub works: bool,
}

/// Rows that other systems put on the phone's first page, or among its jobs if the `id` begins with `work/`. **Core writes them**, from
/// whoever has an app.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PhoneApps(pub Vec<PhoneApp>);

impl PhoneApps {
    /// Puts the rows of one system in place of its own rows, and leaves every other system's row where it is. The rows take the
    /// place of the first of `ids` that was there, or go last; `rows` empty takes that system's rows away. A system that writes the
    /// whole list would take the rows of the others with it.
    pub fn put(&mut self, ids: &[&str], rows: Vec<PhoneApp>) {
        let first = self.0.iter().position(|a| ids.contains(&a.id.as_str()));
        self.0.retain(|a| !ids.contains(&a.id.as_str()));
        let at = first.map_or(self.0.len(), |i| i.min(self.0.len()));
        self.0.splice(at..at, rows);
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhoneApp {
    pub id: String,
    pub name: String,
    /// On the right of the row, such as `3 new`.
    pub right: String,
    pub note: String,
    /// Why it cannot be opened now.
    pub why: Option<String>,
}

#[cfg(test)]
mod phone_apps_tests {
    use super::*;

    fn app(id: &str) -> PhoneApp {
        PhoneApp { id: id.into(), name: id.into(), ..PhoneApp::default() }
    }

    #[test]
    fn a_system_puts_its_rows_in_place_and_leaves_the_others_alone() {
        let mut apps = PhoneApps(vec![app("birds"), app("camera"), app("pictures"), app("feed"), app("partner")]);
        apps.put(&["camera", "pictures", "feed"], vec![app("camera"), app("pictures"), app("feed")]);
        assert_eq!(apps.0.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["birds", "camera", "pictures", "feed", "partner"]);
        // Taken away, the others keep their order; a row that is not there yet goes last.
        apps.put(&["books"], vec![app("books")]);
        apps.put(&["camera", "pictures", "feed"], Vec::new());
        assert_eq!(apps.0.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["birds", "partner", "books"]);
    }
}

/// The player chose one of the [`PhoneApps`]; the phone has just closed its menu. **Whoever has the app answers.**
#[derive(Message, Clone, Debug, PartialEq)]
pub struct AppOpened {
    pub id: String,
}

/// An app is closed: the phone shows its first page again, with that app's row chosen. **This crate answers.**
#[derive(Message, Clone, Debug, PartialEq)]
pub struct BackToPhone {
    pub id: String,
}

/// A finished mission is played once more, and nothing of it counts. **The economy answers**, which owns the saves: `Keep` lays the
/// game aside in memory, and [`Kept`] tells that it is there; `Back` puts it back as if a save were loaded, with
/// [`Restored`](oc_contract::Restored); `Drop` forgets it.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Memory {
    Keep,
    Back,
    Drop,
}

/// The game lies aside. **Core copies it** from the economy; without anybody no mission can be played again.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kept(pub bool);

/// The cars the player has put something into. A second try of a mission takes none of them away. **Core copies them** from the
/// hideouts' boxes.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Laden(pub Vec<Entity>);

/// The weapons the player carries, and the rounds with each, loaded and spare; of thrown ones how many there are. **Core copies them**
/// from the combat.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Armed(pub Vec<(String, u32)>);

/// On a mission's car that somebody in the story lends or gives to the player. **Core** says GET IN at its door instead of STEAL. It
/// changes nothing else: whose car it is, the police and the witnesses go by its keeper and its owner as before.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Lent;

/// The player's own cars, for the phone. **Core copies them** from the economy, with the last ones that were wrecked.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct OwnCars(pub Vec<OwnCar>);
#[derive(Clone, Debug, PartialEq)]
pub struct OwnCar {
    /// The economy's number; 0 for a wreck, which has none.
    pub id: u32,
    pub name: String,
    pub stands: Stands,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stands {
    /// In the street or in a garage.
    At(Vec2),
    /// In the tow lot.
    Towed,
    Wrecked,
}

/// Set the player's own car with this number down here. **The economy answers** with [`CarFetched`]. When it is to be `driven` it is
/// awake, and [`Owner`](oc_contract::Owner) is this crate until we release it.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct FetchCar {
    pub car: u32,
    pub at: Vec3,
    pub yaw: f32,
    pub driven: bool,
}
/// Without a body it could not be.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CarFetched {
    pub car: u32,
    pub body: Option<Entity>,
}

/// Somebody who comes along with the player and gets into the same car: a cab waits for them. **Core** writes it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Along(pub Option<Entity>);
