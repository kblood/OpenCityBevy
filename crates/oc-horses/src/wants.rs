//! What the horses need from the rest of the game and give to it. Whoever joins the plugins copies these to where they are used.
//!
//! **Riders of others, such as mounted police:** spawn [`plugin::horse`](crate::plugin::horse) with an owner of your own, send
//! `GetIn` with seat 0 for your officer, and put a [`Guide`](crate::mind::Guide) on the horse with the corners to ride along: this
//! crate then turns it into `Pedals`. Without a `Guide` write the `Pedals` yourself; `drive` picks the gait, see
//! [`drive_for`](crate::ride::drive_for), `handbrake` jumps and `horn` rears. Whoever spawned a horse removes it.

use glam::{Quat, Vec3};
#[cfg(feature = "game")]
use oc_city::collide::Obb;

/// Where a rider's hips, hands and feet are, in the world. On everybody in the saddle; the figures draw them astride.
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rider {
    pub hip: Vec3,
    pub turn: Quat,
    /// Left, right.
    pub hands: [Vec3; 2],
    pub feet: [Vec3; 2],
    /// Forward.
    pub lean: f32,
}

#[cfg(feature = "game")]
mod resources {
    use super::*;
    use bevy::prelude::*;

    /// On the meshes of this crate. The game gives them its material.
    #[derive(Component, Clone, Copy, Debug)]
    pub struct HorseMesh;

    /// What is solid now and may be gone soon, by number: the rails of the course, and from 100 on horses that stand. The game puts
    /// it among the city's solids.
    #[derive(Resource, Clone, Default)]
    pub struct Bulk(pub Vec<(u32, Obb)>);

    /// Somebody flew off a horse. The game makes them tumble as after any other blow.
    #[derive(Message, Clone, Copy, Debug)]
    pub struct Thrown {
        pub who: Entity,
        pub change: Vec3,
        pub spin: f32,
    }
    /// A car hit a horse, and gets this out of it.
    #[derive(Message, Clone, Copy, Debug)]
    pub struct Jolt {
        pub car: Entity,
        pub change: Vec3,
    }

    /// The bar of whoever rides: a text, the horse's breath, and whether that is well.
    #[derive(Resource, Clone, Debug, Default, PartialEq)]
    pub struct Gauge(pub Option<(String, f32, bool)>);

    /// The game sets it where a whistle means something else, such as near guards: no horse comes to it there.
    #[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Quiet(pub bool);
}
#[cfg(feature = "game")]
pub use resources::*;
