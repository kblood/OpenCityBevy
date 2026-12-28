//! What this crate needs that `oc-contract` does not have yet, and who should answer it.
//!
//! [`Crooked`] is the other way round: others put it on a car, and this crate steers by it.
//!
//! # For core
//!
//! **Damage.** This crate puts [`crate::damage::Damage`] and [`crate::damage::Handling`] on every `Vehicle`. Core
//!
//! - drives with `Handling`: engine force × `power` (none above `top`), tyre grip and brakes × `grip`, `pull` added to the
//!   steering pedal, `drag` newtons against the way it rolls;
//! - draws with `Damage`: when `version` changes, `dent::dent(&model.vertices, &damage.dents, size)` is the car's own mesh and
//!   `damage::worn_skin(&skin, &damage)` its own skin (or only the soot as a tint, `Damage::soot`). A wheel stands
//!   `Tyre::height` of its radius high and has no tyre when `Tyre::rim`. Lamps in `Damage::lamps` stay dark;
//! - sets `Vehicle::shape` to 1 on a new car. **Anyone** repairs a car by raising `shape`: 1 is as new, less gives a used car
//!   with marks to match, which is also all a save needs.
//!
//! **Models.** [`crate::facts::of`] has seats (hips), doors, beacons and sizes. The files in `assets/vehicles` have the format of
//! `assets/cars`; load both folders. While `Vehicle::siren` is on, draw a glow of `Beacon::glow(seconds)` at each beacon.
//!
//! **Motorbikes.** A model id is a bike when [`crate::bikes::find`] knows it. [`crate::bike::Bike`] is to a bike what `car::Car`
//! is to a car:
//!
//! ```text
//! MakeCar      insert Bike::new(at, yaw) next to Body and Vehicle. Body.half = half of BikeSpec::size.
//! each STEP    let ride = Ride::from_pedals(pedals.drive, pedals.steer, pedals.handbrake, bike.speed());
//!              bike.step(spec, ride, grip, &world, STEP);      // rides, meets walls, stands on the ground
//!                                                              // grip: 1 dry, about 0.7 wet, times Handling::grip
//!              Pedals.steer is the contract's: 1 is LEFT. No conversion.
//! afterwards   Body.at = bike.at, yaw = bike.yaw, velocity = (bike.velocity.x, 0, bike.velocity.y)
//! another car  test bike.plan(spec) with collide::rects as for cars; change bike.velocity, then call
//!              bike.hit(speed_lost, normal), which throws the rider when it was too much.
//!              bike.impact > 1 after a step is a Crash (each step starts it at 0 again).
//! Shove        the same: change bike.velocity, then bike.hit(change.length(), change.normalize()).
//! nobody on it do not call step while it rests (speed 0) unless something hit it; give it Ride::default() when it rolls.
//! GotIn seat 0 bike.pick_up() when bike.fall is set. Seat 0 rides, seat 1 sits behind.
//! ```
//! When `Bike::fall` appears, this crate's plugin sends `GetOut { dive: true }` and the `Hurt` for the riders; core only lets
//! the thrown person keep the bike's velocity.
//!
//! Drawing: `assets/vehicles/<id>.json` has the triangles `body`, `front` (turned by `Bike::steer` about `steer.axis` through
//! `steer.through`) and `wheels` (front, rear; each about its own axle at `axles`, turned by `Bike::turn` about x), all on one
//! skin with the alpha code of the cars. `Bike::turned()` is the rotation and `Bike::point(spec, p)` turns a point of the bike
//! into the world (it pitches about the wheel that is down, so do not rotate about the origin only). `Bike::rider(spec)` gives
//! the seat, both hands and both feet in the world for the **figures** lane.
//!
//! # For health and weapons
//! `ShotCar` of the combat crate and [`HitCar`] are the same thing: put one of them into the contract, or let core copy each
//! `ShotCar` into a `HitCar`.
//!
//! # For sound
//! `PlaySound` names used here: `explosion`, `glass_large`, `metal_medium`, `metal_light`, `tyre_burst`, `water` and
//! `fire_start`. A crash itself is silent here, because sound hears `Crash` on its own.

use crate::smash;
use glam::{Vec2, Vec3};
use oc_city::collide::Obb;

/// Solids that come and go while the game runs. **Core answers**, before the next `Move`: `Town.solids` cannot change, so core
/// keeps a small list beside it and asks both. Written in `Think` and `React`.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Message))]
pub enum ChangeSolids {
    /// The city's own post at `at` (a lamp, sign, bin, bench, hydrant or tree whose box is centred within 0.3 m of it in plan)
    /// is gone: cars, walkers, shots and the camera pass. Core also takes it out of the drawn street and darkens a lamp's light.
    Hide {
        at: Vec2,
        kind: smash::Kind,
    },
    /// It stands again.
    Show {
        at: Vec2,
        kind: smash::Kind,
    },
    /// A new box. The same key again moves it.
    Put {
        key: u64,
        solid: Obb,
    },
    Remove {
        key: u64,
    },
}

/// Another thing that can break, beyond the city's own lamps, bins, benches, hydrants and small trees: a sign or a fence for a
/// mission or a shop. Written by anyone, answered here with `ChangeSolids::Put` for its box; its owner draws it from
/// `Kind::parts` until `ChangeSolids::Hide` names it.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Message))]
pub struct AddBreakable {
    pub kind: smash::Kind,
    pub at: Vec3,
    pub yaw: f32,
}

/// Change the velocity of a car, a bike or a person at once: a broken lamp slows the car, a blast throws it. **Core answers**
/// in the next `Move`; for a parked car it means `Motion::Free`.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Message))]
pub struct Shove {
    #[cfg(feature = "game")]
    pub who: bevy::prelude::Entity,
    /// m/s to add.
    pub change: Vec3,
    /// rad/s to add about y.
    pub spin: f32,
}

/// A bullet or a blow hit a vehicle: the combat crate's `ShotCar`, see above. Answered here.
#[cfg(feature = "game")]
#[derive(bevy::prelude::Message, Clone, Copy, Debug)]
pub struct HitCar {
    pub car: bevy::prelude::Entity,
    pub by: Option<bevy::prelude::Entity>,
    /// What it would do to a person's chest.
    pub amount: f32,
    pub at: Vec3,
    /// Its flight, length 1.
    pub way: Vec3,
}

/// An explosion: anyone writes it (this crate for burning cars), this crate answers for cars, people and street furniture.
/// It sets every car alight that is close enough. Only a burning car's own blast lights no more than a chain has left
/// (`blast::SPARKS`); this crate keeps count of that by itself.
#[cfg(feature = "game")]
#[derive(bevy::prelude::Message, Clone, Copy, Debug)]
pub struct Blast {
    pub at: Vec3,
    pub by: Option<bevy::prelude::Entity>,
    /// 1 is a car: people get hurt up to 10 m away.
    pub size: f32,
}

/// **Traffic answers**: this driver is frightened and drives on for some seconds much faster, over red lights and round others.
/// Sent for cars that belong to traffic, or together with the `Release` that gives one back.
#[cfg(feature = "game")]
#[derive(bevy::prelude::Message, Clone, Copy, Debug)]
pub struct Hurry {
    pub car: bevy::prelude::Entity,
    pub seconds: f32,
}

/// Somebody comes for this car, or is at work on it: a tow truck. **Core** writes it in every frame as long as that lasts. A wreck or a
/// broken car that is spoken of here counts as looked at, so it is not tidied away; 3 s after the last word the usual rule holds again.
#[cfg(feature = "game")]
#[derive(bevy::prelude::Message, Clone, Copy, Debug)]
pub struct Fetched {
    pub car: bevy::prelude::Entity,
}

/// While this is there, traffic itself frightens the drivers of its cars, and this crate leaves them alone. **Core** inserts it when
/// both crates are in the game.
#[cfg(feature = "game")]
#[derive(bevy::prelude::Resource, Clone, Copy, Debug, Default)]
pub struct TrafficMinds;

/// A loose part of something that broke, on an entity with a `Transform`. **Core draws it** from `Kind::parts`.
#[cfg(feature = "game")]
#[derive(bevy::prelude::Component, Clone, Copy, Debug)]
pub struct Debris {
    pub kind: smash::Kind,
}

/// Its frame is bent: added to [`Handling::pull`](crate::damage::Handling), above 0 to the left. Whoever sells or mends the car puts it on
/// and takes it off.
#[cfg(feature = "game")]
#[derive(bevy::prelude::Component, Clone, Copy, Debug, PartialEq)]
pub struct Crooked(pub f32);
