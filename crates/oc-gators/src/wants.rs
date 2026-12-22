//! What the rules must be told each step, what comes of them, and what the game's join gives this crate.

use glam::{Vec2, Vec3};
use oc_city::collide::{Obb, World};

/// The player.
#[derive(Clone, Copy, Debug)]
pub struct Hero {
    pub at: Vec3,
    pub yaw: f32,
    /// Not in a car or a boat.
    pub on_foot: bool,
    pub swims: bool,
    /// Somebody else has them just now: a mission, a menu, handcuffs.
    pub busy: bool,
    /// The police lead them away.
    pub cuffed: bool,
}

/// Cars and boats that are near.
#[derive(Clone, Copy, Debug)]
pub struct Mover {
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec2,
    pub half: Vec3,
    pub boat: bool,
    pub lamps: bool,
    /// The player sits in it.
    pub player: bool,
}
impl Mover {
    /// From its side to a place, in metres.
    pub fn gap(&self, p: Vec2) -> f32 {
        let d = p - Vec2::new(self.at.x, self.at.z);
        let ahead = Vec2::new(self.yaw.sin(), self.yaw.cos());
        let (along, across) = (d.dot(ahead).abs() - self.half.z, d.perp_dot(ahead).abs() - self.half.x);
        Vec2::new(along.max(0.0), across.max(0.0)).length()
    }
}

pub struct Senses<'a> {
    pub solids: &'a World,
    /// The water's height at a place, with its waves; under -50 where there is none.
    pub water: &'a dyn Fn(Vec2) -> f32,
    pub eye: Vec3,
    pub hero: Option<Hero>,
    pub movers: &'a [Mover],
    /// Burning flares and other fire.
    pub flames: &'a [Vec3],
    pub day: u32,
    pub hour: f32,
    pub rain: f32,
    pub cloud: f32,
}
impl Senses<'_> {
    pub fn dark(&self) -> bool {
        !(5.5..20.5).contains(&self.hour)
    }
    /// How warm they are, 0.55 to 1: slow in the cool of the night and in the rain, quick on a hot afternoon.
    pub fn warm(&self) -> f32 {
        let from_top = (self.hour - 15.0).rem_euclid(24.0);
        let day = 0.5 + 0.5 * (from_top / 24.0 * std::f32::consts::TAU).cos();
        (0.62 + 0.42 * day - 0.14 * self.rain - 0.06 * self.cloud).clamp(0.55, 1.0)
    }
    /// Whether it is worth lying on the bank.
    pub fn sunny(&self) -> bool {
        (8.5..18.5).contains(&self.hour) && self.rain < 0.25
    }
    /// The player stands in water, or swims.
    pub fn is_wet(&self, h: &Hero) -> bool {
        h.swims || {
            let p = Vec2::new(h.at.x, h.at.z);
            h.at.y < (self.water)(p) - 0.12
        }
    }
}

/// The player has taken a picture: from where, which way, and how wide from top to bottom, in radians. **Written by core.**
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Message))]
pub struct Snapped {
    pub eye: Vec3,
    pub forward: Vec3,
    pub fov: f32,
}
impl Snapped {
    /// Whether a body is in the picture: its middle inside the frame, not too far away, and nothing solid before it.
    pub fn shows(&self, solids: &World, body: &Obb, most: f32) -> bool {
        let to = body.centre - self.eye;
        let far = to.length().max(0.01);
        let way = to / far;
        if far > most || way.dot(self.forward) < (self.fov * 0.5).cos() {
            return false;
        }
        // The body itself is one of the solids: the ray may stop where it comes into it.
        let along = (body.axes.transpose() * way).abs().max(Vec3::splat(1e-4));
        let own = (body.half / along).min_element();
        solids.sweep(self.eye, way, far, 0.0) > far - own - 0.3
    }
}

/// What has happened, for the game to show.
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
    /// A hint on the screen, and the answer to a key.
    Tell(String),
    Reply(String),
    Speak(String),
    Pay {
        amount: i64,
        why: &'static str,
    },
    /// `last`: the player had a bite and a warning before, so this one may be the end.
    Bite {
        at: Vec3,
        amount: f32,
        push: Vec3,
        last: bool,
    },
}

#[derive(Clone, Debug, Default)]
pub struct Told(pub Vec<News>);
impl Told {
    pub fn add(&mut self, news: News) {
        self.0.push(news);
    }
    pub fn tell(&mut self, text: impl Into<String>) {
        self.add(News::Tell(text.into()));
    }
    pub fn sound(&mut self, name: &'static str, at: Vec3, volume: f32, pitch: f32) {
        self.add(News::Sound { name, at, volume, pitch });
    }
}

#[cfg(feature = "game")]
mod game {
    use bevy::prelude::*;
    use std::sync::Arc;

    /// The height of the water at a place, or far down where there is none. **Written by core**; without it the water is flat.
    #[derive(Resource, Clone, Default)]
    #[allow(clippy::type_complexity)]
    pub struct Swell(pub Option<Arc<dyn Fn(Vec2) -> f32 + Send + Sync>>);

    /// The player swims. **Written by core.**
    #[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
    pub struct InWater(pub bool);

    /// One of them has the player's leg: **core keeps the body** near this place until it is `None` again. Written by this crate.
    #[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
    pub struct Gripped(pub Option<Vec3>);
}
#[cfg(feature = "game")]
pub use game::*;
