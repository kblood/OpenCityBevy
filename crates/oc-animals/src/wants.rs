//! What the animals notice, and what comes of it. The game fills [`Senses`] and answers [`News`].

use crate::creature::{Kind, ahead, flat};
use glam::{Vec2, Vec3};
use oc_city::collide::World;

/// A person on foot, or something that drives or sails.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mover {
    pub at: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    /// Half width, height and length of a vehicle; nothing for a person.
    pub half: Vec3,
    pub player: bool,
    /// Crouches.
    pub low: bool,
}
impl Mover {
    pub fn is_vehicle(&self) -> bool {
        self.half.x > 0.0
    }
    pub fn speed(&self) -> f32 {
        flat(self.velocity).length()
    }
    /// How far a place on the ground is from its outline; below 0 inside.
    pub fn gap(&self, p: Vec2) -> f32 {
        let d = p - flat(self.at);
        if !self.is_vehicle() {
            return d.length() - 0.3;
        }
        let way = ahead(self.yaw);
        let q = Vec2::new(d.dot(Vec2::new(way.y, -way.x)).abs() - self.half.x, d.dot(way).abs() - self.half.z);
        q.max(Vec2::ZERO).length() + q.max_element().min(0.0)
    }
    /// How fast it comes nearer to a place, in metres a second.
    pub fn nears(&self, p: Vec2) -> f32 {
        flat(self.velocity).dot((p - flat(self.at)).normalize_or_zero())
    }
    /// How far it will pass from a place if it goes straight on.
    pub fn misses(&self, p: Vec2) -> f32 {
        let way = flat(self.velocity).normalize_or(ahead(self.yaw));
        (p - flat(self.at)).perp_dot(way).abs() - self.half.x
    }
}

/// The player, when they are not away or dead.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hero {
    pub at: Vec3,
    pub velocity: Vec3,
    pub on_foot: bool,
    pub swims: bool,
    pub low: bool,
    /// On a mission, in a scene or a menu, or not free to move: nothing hunts them, and nobody starts to talk to them.
    pub busy: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Din {
    Shot,
    Blast,
    Crash,
    Horn,
    Siren,
}
impl Din {
    /// How far animals start at it.
    pub fn reach(self) -> f32 {
        match self {
            Din::Shot => 70.0,
            Din::Blast => 160.0,
            Din::Crash => 45.0,
            Din::Horn => 20.0,
            Din::Siren => 14.0,
        }
    }
}

/// What the animals know of the world in one step.
pub struct Senses<'a> {
    pub solids: &'a World,
    /// People and vehicles near the camera.
    pub movers: &'a [Mover],
    pub hero: Option<Hero>,
    pub eye: Vec3,
    pub forward: Vec3,
    /// 0 to 24.
    pub hour: f32,
    /// 0 to 1.
    pub rain: f32,
    /// The height of the water at a place.
    pub swell: &'a dyn Fn(Vec2) -> f32,
}
impl Senses<'_> {
    pub fn night(&self) -> bool {
        !(5.5..20.5).contains(&self.hour)
    }
    /// How far away the camera is, on the ground. From high up in the air everything small is far away.
    pub fn far(&self, at: Vec3) -> f32 {
        flat(at).distance(flat(self.eye)) + (self.eye.y - at.y - 60.0).max(0.0)
    }
    /// Whether something small can come or go there without being seen to: beside or behind the camera, and not at hand.
    pub fn hidden(&self, at: Vec3, near: f32) -> bool {
        let d = at - self.eye;
        let far = d.length();
        far > near && (far > 95.0 || d.dot(self.forward) < 0.45 * far)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Sound {
        name: &'static str,
        at: Vec3,
        volume: f32,
        pitch: f32,
    },
    Splash {
        at: Vec3,
        size: f32,
    },
    /// Sand, or a few feathers.
    Dust {
        at: Vec3,
        size: f32,
    },
    /// The player is bitten. It never kills by itself: see [`crate::fauna::spare`].
    Bite {
        by: Kind,
        at: Vec3,
        amount: f32,
        push: Vec3,
    },
    /// A message to the player.
    Tell(&'static str),
    /// What came of the key the player just pressed: shown at once.
    Reply(&'static str),
    /// Somebody with a dog speaks.
    Speak(&'static str),
    /// Somebody who walks a dog is wanted, leaves the walk to the crowd, or is not seen any more.
    MakeWalker {
        id: u32,
        seed: u32,
        at: Vec3,
        yaw: f32,
    },
    FreeWalker(u32),
    DropWalker(u32),
}

/// Collects the news of a step.
#[derive(Clone, Debug, Default)]
pub struct Told(pub Vec<News>);
impl Told {
    pub fn sound(&mut self, name: &'static str, at: Vec3, volume: f32, pitch: f32) {
        self.0.push(News::Sound { name, at, volume, pitch });
    }
    pub fn add(&mut self, news: News) {
        self.0.push(news);
    }
}

/// What the person with the dog should do now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Order {
    pub way: Vec2,
    pub speed: f32,
    pub face: Option<f32>,
}

/// One direction of a pavement line. The way back is always the leg with the number `id ^ 1`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leg {
    pub a: Vec2,
    pub b: Vec2,
    /// Where it goes on without crossing a street.
    pub next: Vec<u32>,
}

/// A box somebody builds, solid or not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub centre: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    /// 0xRRGGBB.
    pub colour: u32,
    pub solid: bool,
}

#[cfg(feature = "game")]
mod resources {
    use super::*;
    use bevy::prelude::*;
    use oc_city::collide::Obb;
    use std::sync::Arc;

    /// The pavements for people with dogs, written once by the game when the city is there.
    #[derive(Resource, Default)]
    pub struct Lanes(pub Vec<Leg>);

    /// The moving surface of the water, written by the game each frame. Without it the water is flat.
    #[derive(Resource, Clone, Default)]
    pub struct Swell(pub Option<Arc<dyn Fn(Vec2) -> f32 + Send + Sync>>);

    /// Whether the player swims, written by the game.
    #[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct InWater(pub bool);

    /// What is solid of the animals now, by number. The game puts it among the city's solids.
    #[derive(Resource, Clone, Default)]
    pub struct Bulk(pub Vec<(u32, Obb)>);

    /// Boxes the game builds, drawn and solid.
    #[derive(Message, Clone, Debug)]
    pub struct Blocks {
        pub key: String,
        pub blocks: Vec<Block>,
    }

    /// The doors of the player's homes, written by the game: there the player's dog waits.
    #[derive(Resource, Clone, Debug, Default, PartialEq)]
    pub struct HomeDoors(pub Vec<crate::own::Door>);

    /// The car in which the player sits, and a free seat in it as seen from the car; written by the game.
    #[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
    pub struct Seat(pub Option<(Entity, Vec3)>);

    /// The lamp over the shelter's door, while it burns. The game lights the ground under it.
    #[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
    pub struct Lantern(pub Option<Vec3>);

    /// The one mesh with all animals. The game gives it its material.
    #[derive(Component, Clone, Copy, Debug)]
    pub struct AnimalMesh;
}
#[cfg(feature = "game")]
pub use resources::*;
