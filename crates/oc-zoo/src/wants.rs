//! What passes between the rules and the game: who is near, what happened, and what core joins to other crates.

use crate::{flat, kind::Kind};
use glam::{Vec2, Vec3};
use oc_city::collide::World;

/// The player, as the zoo sees them.
#[derive(Clone, Copy, Debug)]
pub struct Hero {
    pub at: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    /// On their own feet, or on the back of a horse.
    pub on_foot: bool,
    /// In a vehicle, or on a horse: too wide for the turnstile.
    pub seated: bool,
    /// Carries a bucket of feed.
    pub bucket: bool,
    /// Has something else to do: a mission, a menu, or is not on their feet.
    pub busy: bool,
    /// The police look for them.
    pub hunted: bool,
    pub cash: i64,
    /// With what is in the bank, for the ticket and the snack.
    pub funds: i64,
    /// Can be hurt this much and still stand.
    pub spare: f32,
    /// Nothing is wrong with them.
    pub whole: bool,
}

/// A vehicle near by.
#[derive(Clone, Copy, Debug)]
pub struct Car {
    pub at: Vec2,
    pub speed: Vec2,
    /// Half its length.
    pub half: f32,
    /// The player is at the wheel.
    pub mine: bool,
}

/// What the animals and people notice in a step.
pub struct Senses<'a> {
    pub hour: f32,
    /// Days since the game began, whole.
    pub day: u32,
    pub rain: f32,
    /// Runs on in seconds, the same as in the picture.
    pub time: f32,
    pub hero: Option<Hero>,
    /// Where the camera looks, seen from above.
    pub look: Vec2,
    pub cars: &'a [Car],
    /// Police or medics are at the wide gate.
    pub called: bool,
    /// What stands in the zoo for good.
    pub solids: &'a World,
}
impl Senses<'_> {
    /// Nobody notices who appears there or goes: it is far off, or some way behind the player's back.
    pub fn unseen(&self, p: Vec2) -> bool {
        let Some(h) = self.hero else { return true };
        let to = p - flat(h.at);
        let far = to.length();
        far > 90.0 || far > 40.0 && to.dot(self.look) < 0.3 * far
    }
}

/// The player has taken a picture with the phone: from where, which way, and how wide from top to bottom, in radians. **Written by
/// core.** Photo mode, in which the world stands still, does not count.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Message))]
pub struct Snapped {
    pub eye: Vec3,
    pub forward: Vec3,
    pub fov: f32,
}

/// What came of it.
#[derive(Clone, Debug, PartialEq)]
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
    Dust {
        at: Vec3,
        size: f32,
    },
    /// Something the player should know, unasked.
    Tell(String),
    /// The answer to what the player just did.
    Reply(String),
    /// Large, in the middle.
    Big(String),
    Say {
        who: &'static str,
        text: String,
    },
    /// A big animal ran into the player.
    Knock {
        kind: Kind,
        at: Vec3,
        push: Vec3,
        harm: f32,
    },
    Pay {
        amount: i64,
        why: &'static str,
    },
    /// A monkey has the player's money; and gives most of it back.
    Stole,
    Returned,
    /// One of those that got out is back in its pen, and whether the player brought it.
    Home(Kind, bool),
    /// The player is taken to a place.
    Lead(Vec2, f32),
    /// Food for the player.
    Heal(f32),
    Radio(&'static str),
}

#[cfg(feature = "game")]
pub use game::*;

#[cfg(feature = "game")]
mod game {
    use bevy::prelude::*;
    use oc_city::collide::Obb;

    /// On the mesh with all animals; core gives it the material.
    #[derive(Component)]
    pub struct ZooMesh;
    /// What moves and is solid now: big animals near by, and shut gates.
    #[derive(Resource, Default)]
    pub struct Bulk(pub Vec<(u32, Obb)>);
    /// Animals one may photograph, with their names.
    #[derive(Resource, Default)]
    pub struct Sights(pub Vec<(String, Vec3)>);
    /// How our people dress, for core to pass on.
    #[derive(Component, Clone, Copy, Debug)]
    pub struct Dress {
        pub top: u32,
        pub legs: u32,
        pub hat: Option<u32>,
    }
    /// A line for the radio.
    #[derive(Message, Clone, Debug)]
    pub struct OnAir(pub &'static str);
    /// For scripts and tests: opens the gates.
    #[derive(Message, Clone, Copy, Debug)]
    pub struct OpenGates;
}
