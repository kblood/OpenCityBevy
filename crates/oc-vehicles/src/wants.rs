//! What this crate needs that `oc-contract` does not have yet, and who should answer it.
//!
//! # Motorbikes, for core
//! A model id is a bike when [`crate::bikes::find`] knows it. [`crate::bike::Bike`] is to a bike what `car::Car` is to a car:
//!
//! ```text
//! MakeCar      insert Bike::new(at, yaw) next to Body and Vehicle. Body.half = half of BikeSpec::size.
//! each STEP    let ride = Ride::from_pedals(pedals.drive, pedals.steer, pedals.handbrake, bike.speed());
//!              bike.step(spec, ride, grip, &world, STEP);      // rides, meets walls, stands on the ground
//!                                                              // grip: 1 dry, about 0.7 wet, times Handling::grip
//!              Pedals.steer is the contract's: 1 is LEFT. No conversion.
//! afterwards   Body.at = bike.at, yaw = bike.yaw, velocity = (bike.velocity.x, 0, bike.velocity.y)
//! another car  test bike.plan(spec) with collide::rects as for cars; change bike.velocity, then call
//!              bike.hit(speed_lost, normal), which throws the rider when it was too much. bike.impact > 1 is a Crash.
//! nobody on it do not call step while it rests (speed 0) unless something hit it; give it Ride::default() when it rolls.
//! GotIn seat 0 bike.pick_up() when bike.fall is set. A bike has one seat for the driver and one behind.
//! ```
//! When `Bike::fall` appears, this crate's plugin sends `GetOut { dive: true }` and the `Hurt` for the rider; core only lets the
//! thrown person keep the bike's velocity.
//!
//! Drawing: `Bike::turned()` is the rotation and `Bike::point(spec, p)` turns a point of the bike into the world (it pitches about
//! the wheel that is down, so do not rotate about the origin only). Meshes: `crate::bikemesh`. Rider: `Bike::rider(spec)` gives
//! the seat, both hands and both feet in the world for the figures lane; seat 0 of a bike uses it instead of a car seat.

use glam::Vec2;
use oc_city::collide::Obb;

/// Solids that come and go while the game runs. **Core answers**, before the next `Move`: `Town.solids` cannot change, so core
/// keeps a small list beside it and asks both. Written in `Think` and `React`.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Message))]
pub enum ChangeSolids {
    /// The city's own post at `at` (a lamp, sign, bin, bench, hydrant or tree whose box is centred within 0.3 m of it in plan)
    /// is gone: cars, walkers, shots and the camera pass.
    Hide {
        at: Vec2,
    },
    /// It stands again.
    Show {
        at: Vec2,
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
