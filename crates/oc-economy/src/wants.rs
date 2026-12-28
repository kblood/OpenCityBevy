//! What this crate needs that `oc-contract` does not have yet. Each says who should answer it.
//!
//! Boats and aircraft need nothing new: `MakeCar` with a boat's model is **the water's** to answer, with an aircraft's **the air's**,
//! and **core** must make no car of them. The water keeps and saves every boat with `Keeper::Player`; our aircraft are in our part.

use crate::{buildings::Block, estate::End, goods::Fits};
use bevy::prelude::*;
use oc_contract::Crime;

/// Draw these boxes and make the solid ones solid for walkers, cars, shots and the camera; the same key again replaces them, an
/// empty list removes them. **Core answers.** Sent once when the city is loaded, and for a garage shutter while it moves.
#[derive(Message, Clone, Debug)]
pub struct Blocks {
    pub key: String,
    pub blocks: Vec<Block>,
}

/// Stars, reports and the search end now. **The police answer.** Sent when the player's car gets a new colour while
/// `Wanted.stars > 0` and `Wanted.seen` is false, and when a save is loaded.
#[derive(Message, Clone, Copy, Debug, Default)]
pub struct ClearWanted;

/// Undo all wear of a car: body, engine, tyres, glass, fire; with a new colour if there is one. **Vehicles answer.** This crate has
/// already set `Vehicle.shape`, `paint` and `on_fire`.
#[derive(Message, Clone, Copy, Debug)]
pub struct Fix {
    pub car: Entity,
    pub paint: Option<u32>,
}

/// On a car whose frame is bent: what that adds to the steering, 1 is full left. Goes with the next [`Fix`]. Written here; **core** hands it
/// to the vehicles.
#[cfg_attr(feature = "game", derive(Component))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bent(pub f32);

/// He asked for tuning in the respray bay: our menu is shut, open the workshop's page for the car he sits in. **The workshop
/// answers.** This crate answers the menu itself again as soon as he leaves that page.
#[derive(Message, Clone, Copy, Debug)]
pub struct Workshop {
    pub car: Entity,
    pub place: &'static str,
}

/// This car of his has papers now: a plate goes with them. **The workshop answers.**
#[derive(Message, Clone, Copy, Debug)]
pub struct Registered(pub Entity);

/// It is this day and hour now, after loading. **The weather system answers**, as it owns both.
#[derive(Message, Clone, Copy, Debug)]
pub struct SetClock {
    pub day: u32,
    pub hour: f32,
}

/// Somebody phones the police about a crime. **The police answer.** The same as `Witnessed` of the people crate: core should make
/// them one. This crate sends it when a robbed keeper's call is over, so `calls_in_seconds` is always 0.
#[derive(Message, Clone, Copy, Debug)]
pub struct Witnessed {
    pub who: Entity,
    pub crime: Crime,
    pub calls_in_seconds: f32,
}

/// Somebody wants to change clothes or hair, at a counter or at home. **The wardrobe answers** with its page; our menu is shut by then.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dress {
    /// The clothes shop.
    Clothes,
    Barber,
    /// What is in the wardrobe at home, or in the boot.
    Home,
    /// No page: the mask goes into the pocket, as no shop serves one.
    Unmask,
}

/// Opens the cabinet for weapons at home. **Combat answers**, by way of core, with a page like that of the boot.
#[derive(Message, Clone, Copy, Debug)]
pub struct Cabinet;

/// How dark the picture is while the player sleeps, 0 to 1. **Core draws it**.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Dark(pub f32);

/// The player's face is hidden: nobody serves them. **Core copies it** from the wardrobe.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Masked(pub bool);

/// How the story ended. **Core copies it** from the missions' own `StoryEnd`, which knows it from the finished missions; until then
/// the story is open. After `Signed`, core also tells the hideouts that the guards of the tower take the player for a guest.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct StoryEnd(pub End);

/// The stalls that stand open now, by the id of their shop: one of `Kind::is_stall` serves only while it is in here. **Whoever builds
/// them writes it**; without anybody they do not exist, not on the map either.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Stalls(pub Vec<&'static str>);

/// What fits on the guns the player carries. **Core copies it** from combat, which also answers `GiveWeapon` with "silencer",
/// "magazine", "sight", "lamp" and "plates".
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GunParts(pub Fits);

/// So many of a hundred dollars come back at every counter, for a friend of the trade. **Core copies it** from whoever arranged it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rebate(pub i64);

/// Save to or load from one slot: 0 the autosave, 1 to 3 the player's. **This crate answers**; the pause menu may send it. A
/// `SaveRequest` without a slot opens our slot menu while the game is paused, and otherwise autosaves or loads the newest save.
#[derive(Message, Clone, Copy, Debug)]
pub struct SaveSlot {
    pub slot: u8,
    pub load: bool,
}

/// Something is played that shall not count, such as a finished mission once more. **This crate answers**: `Keep` lays the game aside
/// in memory as a save would, when a save would be allowed; `Disk::laid_aside` tells that it is there, and nothing is saved from then
/// on. `Back` puts it back as if a save were loaded, with [`Restored`](oc_contract::Restored), as soon as the player can be moved.
/// `Drop` forgets it, and what is played counts again.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayAside {
    Keep,
    Back,
    Drop,
}

/// Set one of the player's own cars down here, by its number in the fleet. **This crate answers** with [`CarFetched`]. With `to` it is
/// for somebody of that system who drives it, awake and theirs until they release it; without, it stands there and is ours. It is not
/// towed from there, until he has driven it himself.
#[derive(Message, Clone, Copy, Debug)]
pub struct FetchCar {
    pub id: u32,
    pub at: Vec3,
    pub yaw: f32,
    pub to: Option<&'static str>,
}

/// The answer to [`FetchCar`]. Without a body it could not be: it is in the tow lot, or somebody sits in it, or it is his no more.
#[derive(Message, Clone, Copy, Debug)]
pub struct CarFetched {
    pub id: u32,
    pub body: Option<Entity>,
}

/// How it stands behind each counter with a back room, in the order of [`BACKS`](crate::backroom::BACKS). **Core writes it** from the
/// robberies.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct BackRooms(pub Vec<BackRoom>);
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BackRoom {
    /// The safe stands open, or is empty.
    pub open: bool,
    /// The alarm is cut off.
    pub hushed: bool,
    /// Somebody drills there, or worse.
    pub noise: bool,
}
/// Somebody who is with the player holds a gun on this keeper: they keep their hands up, do as told, and phone nobody. **Core writes it.**
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Covered(pub Option<Entity>);
/// Somebody is with the player who would eat with them: then they are never too full for it. **Core** writes it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Table(pub bool);
/// The player eats this at the counter, now. Written here; whoever is with them may have the same.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Eats(pub &'static str);
/// So much was robbed or had for what was stolen, and is in the wallet already. Written here for the tills, by **core** for the rest;
/// whoever helped wants their part of it.
#[derive(Message, Clone, Copy, Debug)]
pub struct Takings(pub i64);
/// The keeper of this shop has opened the safe for a gun. Written here, **core** hands it on.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SafeOpened(pub &'static str);

/// The alarm of this car goes off: `by` was at its door. Anybody may write it, **this crate answers it**.
#[derive(Message, Clone, Copy, Debug)]
pub struct Ring {
    pub car: Entity,
    pub by: Option<Entity>,
}

/// More that the workshops sell to whoever stands in their bay, below their own, and whether the car there has a tracker in it that
/// tells where it is: with one it can be neither registered nor sold. **Core writes it** from the theft system.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Lift {
    pub rows: Vec<crate::dialog::Row>,
    pub tracked: bool,
}
/// One of the rows of [`Lift`] was paid for. Written here, **core** hands it on.
#[derive(Message, Clone, Debug)]
pub struct LiftSold {
    pub id: String,
    pub car: Entity,
}

/// The front door of the stranger's home stands open, or is meant to. **Core writes it**.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ajar(pub bool);

/// What the pawnbroker buys from the player, over what is for sale there. **Core writes it** from the robberies.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Fence(pub Vec<crate::dialog::Row>);
/// The player let one of the rows of [`Fence`] go. Written here; **core** takes the thing and pays for it.
#[derive(Message, Clone, Debug)]
pub struct Fenced(pub String);

/// Something for a fight went over the counter. **Combat** answers, by way of core: with `to_car` it lies in the boot from now on, else
/// it was given to the player already, and only counts as paid for.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct Sold {
    pub what: String,
    pub rounds: u32,
    /// Rounds alone, for that weapon.
    pub loose: bool,
    pub to_car: bool,
}
/// The boot of the player's cars, for the gun shop. **Core copies it** from combat.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct Boot {
    /// One of the cars stands near enough to carry things out to it.
    pub near: bool,
    pub room: crate::goods::Room,
}

/// The keeper of a gun shop has put this on the counter to be looked at: the weapon the player chose in the list. **Written here**,
/// core lays it there.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Looked(pub Option<OnCounter>);
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnCounter {
    pub weapon: &'static str,
    /// The middle of it, on the top of the counter.
    pub at: Vec3,
    /// The way the counter runs.
    pub yaw: f32,
}

/// How many meals the fish that the player carries would make. **Core** copies it from the fishing; the fridge at home offers to take
/// them.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FreshFood(pub u32);
/// The player puts their fish into the fridge, which has room for so many meals. **Core** takes them from the box and adds the meals to
/// `Holdings`.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreFood {
    pub room: u32,
}
