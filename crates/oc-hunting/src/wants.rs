//! What the rules hear and say, and what core has to join.

use glam::{Vec2, Vec3};
use oc_city::collide::World;

/// The player, unless dead.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hero {
    pub at: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    pub on_foot: bool,
    pub low: bool,
    /// In a menu, held, or with both arms full of something else.
    pub busy: bool,
}

/// A vehicle near the player.
#[derive(Clone, Copy, Debug)]
pub struct Car {
    pub id: u64,
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
    pub half: Vec3,
    pub hold: Hold,
}
/// How much game goes into a vehicle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hold {
    pub room: u8,
    /// The height of an open bed or deck; `None` is a boot with a lid.
    pub open: Option<f32>,
}

/// Somebody of ours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Hunter,
    Poacher,
}

/// Everything the rules look at in one frame.
pub struct See<'a> {
    pub solids: &'a World,
    pub hero: Option<Hero>,
    pub cars: &'a [Car],
    pub eye: Vec3,
    pub forward: Vec3,
    pub day: u32,
    pub hour: f32,
    /// Seconds of play, and since the last frame.
    pub seconds: f64,
    pub dt: f32,
    pub wind: Vec2,
    pub rain: f32,
    pub cash: i64,
    /// The weapon in hand, and all that are carried; `None` while nobody has said so.
    pub held: &'a str,
    pub arms: Option<&'a [&'static str]>,
    pub stars: u8,
    /// Where the hunter and the poacher stand, as long as they are well.
    pub folk: [Option<Vec3>; 2],
}
impl See<'_> {
    /// Days of the game, with the hour as a fraction.
    pub fn now(&self) -> f64 {
        f64::from(self.day) + f64::from(self.hour) / 24.0
    }
    pub fn has(&self, weapon: &str) -> bool {
        self.arms.is_some_and(|a| a.contains(&weapon))
    }
    /// Whether nobody would see something appear there.
    pub fn hidden(&self, at: Vec3) -> bool {
        let to = at - self.eye;
        let far = to.length();
        far > 95.0 || far > 24.0 && to.dot(self.forward) < 0.2 * far
    }
}

/// What the rules want done.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// A line on the screen, and one that answers a key.
    Tell(String),
    Reply(String),
    Speak {
        who: Who,
        text: String,
    },
    Sound {
        name: &'static str,
        at: Vec3,
        volume: f32,
    },
    Pay {
        amount: i64,
        why: &'static str,
    },
    /// Something for the police, if anybody saw it.
    Crime(Vec3),
    Give {
        weapon: &'static str,
        rounds: u32,
    },
    TakeBack(&'static str),
    /// Dead game is there now, or is taken for good.
    Haul {
        kind: &'static str,
        id: u32,
        at: Vec3,
        yaw: f32,
        hidden: bool,
    },
    Taken {
        kind: &'static str,
        id: u32,
        at: Vec3,
    },
    Place {
        at: Vec3,
        yaw: f32,
    },
    Come {
        who: Who,
        seed: u32,
        at: Vec3,
        yaw: f32,
    },
    Go(Who),
}

#[derive(Default)]
pub struct Told(pub Vec<News>);
impl Told {
    pub fn add(&mut self, news: News) {
        self.0.push(news);
    }
    pub fn tell(&mut self, text: impl Into<String>) {
        self.0.push(News::Tell(text.into()));
    }
    pub fn reply(&mut self, text: impl Into<String>) {
        self.0.push(News::Reply(text.into()));
    }
    pub fn speak(&mut self, who: Who, text: impl Into<String>) {
        self.0.push(News::Speak { who, text: text.into() });
    }
    pub fn sound(&mut self, name: &'static str, at: Vec3, volume: f32) {
        self.0.push(News::Sound { name, at, volume });
    }
    pub fn pay(&mut self, amount: i64, why: &'static str) {
        self.0.push(News::Pay { amount, why });
    }
}

#[cfg(feature = "game")]
mod joined {
    use super::{Vec3, Who};
    use bevy::prelude::*;
    use oc_city::collide::Obb;

    /// What the player carries, by weapon id. **Core copies it** from weapons. Without it nothing is lent.
    #[derive(Resource, Clone, Debug, Default)]
    pub struct Arms(pub Option<Vec<&'static str>>);

    /// The police have just learned what the player did from then on, by `Clock::seconds`, for as long as one act lasts. **Core
    /// passes it on.** Without it nobody ever pays a fine for a shot.
    #[derive(Message, Clone, Copy, Debug)]
    pub struct Reported {
        pub began: f64,
    }

    /// The player has both arms full of something that is not ours. **Core writes it.**
    #[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct ArmsFull(pub bool);

    /// On the player while they drag game: **core** lets them neither shoot nor draw.
    #[derive(Component, Clone, Copy, Debug)]
    pub struct Burden;

    /// The lodge and the hides, solid. **Core puts them** among the city's solids whenever this changes.
    #[derive(Resource, Clone, Debug, Default)]
    pub struct Walls(pub Vec<Obb>);

    /// For the HUD, while the player hunts: where their smell goes, and how easily they are noticed, 0 to 1. **Core passes it on.**
    #[derive(Resource, Clone, Debug, Default, PartialEq)]
    pub struct Sign(pub Option<(&'static str, f32)>);

    /// On the hunter and the poacher, for **core** to dress them.
    #[derive(Component, Clone, Copy, Debug)]
    pub struct Dress(pub Who);

    /// On the entity with all that is drawn here. **Core gives it** the city's material.
    #[derive(Component, Clone, Copy, Debug)]
    pub struct HuntingMesh;

    /// The lantern on the porch: where, and its colour.
    pub const LAMP: (Vec3, u32) = (crate::lodge::LAMP, 0xffd890);
}
#[cfg(feature = "game")]
pub use joined::*;
