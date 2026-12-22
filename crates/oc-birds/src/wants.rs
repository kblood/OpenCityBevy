//! What the birds notice, and what comes of it. The game fills [`Senses`] and answers [`News`].

use crate::frame::{ahead, flat};
use glam::{Vec2, Vec3};
use oc_city::collide::World;

/// A person on foot, or something that drives, sails or flies.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mover {
    pub at: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    /// Half width, height and length of a vehicle; nothing for a person.
    pub half: Vec3,
    /// Goes on foot, and bent down.
    pub low: bool,
    /// An aircraft in the air. One that stands somewhere is a vehicle like any other.
    pub flies: bool,
}
impl Mover {
    pub fn is_vehicle(&self) -> bool {
        self.half.x > 0.0
    }
    /// How near it may come to a bird this shy, measured from its outside.
    pub fn scares_at(&self, shy: f32) -> f32 {
        let speed = self.velocity.length();
        if self.flies {
            return 42.0;
        }
        match (self.is_vehicle(), speed) {
            // What only stands there is part of the street.
            (true, ..1.0) => 0.0,
            (true, _) => shy * 0.6 + 0.16 * speed,
            (false, 3.6..) => shy * 1.9,
            (false, 0.3..) if self.low => shy * 0.45,
            (false, 0.3..) => shy,
            (false, _) => shy * 0.5,
        }
    }
    /// How far a bird is from its outside.
    pub fn gap(&self, p: Vec3) -> f32 {
        // A vehicle's place is at the height of its wheels.
        let d = p - self.at - Vec3::Y * self.half.y;
        if !self.is_vehicle() {
            // A person is a line from the feet to the head.
            return Vec3::new(d.x, d.y - d.y.clamp(0.0, 1.7), d.z).length() - 0.3;
        }
        let way = ahead(self.yaw);
        let side = flat(d).dot(Vec2::new(way.y, -way.x)).abs() - self.half.x;
        let along = flat(d).dot(way).abs() - self.half.z;
        Vec3::new(side, d.y.abs() - self.half.y, along).max(Vec3::ZERO).length()
    }
}

/// The player, when they are not away or dead.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hero {
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
    pub on_foot: bool,
    pub swims: bool,
    /// In a scene or a menu, or not free to move.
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
    /// How far birds start at it.
    pub fn reach(self) -> f32 {
        match self {
            Din::Shot => 85.0,
            Din::Blast => 190.0,
            Din::Crash => 45.0,
            Din::Horn => 18.0,
            Din::Siren => 14.0,
        }
    }
}

/// What the birds know of the world in one step.
pub struct Senses<'a> {
    pub solids: &'a World,
    /// People and vehicles near the camera.
    pub movers: &'a [Mover],
    pub hero: Option<Hero>,
    pub eye: Vec3,
    pub forward: Vec3,
    /// 0 to 24, and the number of the day.
    pub hour: f32,
    pub day: u32,
    /// 0 to 1.
    pub rain: f32,
    /// The height of the water at a place; far below everything where there is none.
    pub swell: &'a dyn Fn(Vec2) -> f32,
}
impl Senses<'_> {
    /// They sit with their feathers up and say nothing.
    pub fn wet(&self) -> bool {
        self.rain > 0.35
    }
    /// The hour in which they all sing at once.
    pub fn dawn(&self) -> bool {
        (5.2..8.0).contains(&self.hour)
    }
    pub fn dusk(&self) -> bool {
        (18.0..20.4).contains(&self.hour)
    }
    /// How far away the camera is, on the ground.
    pub fn far(&self, at: Vec3) -> f32 {
        flat(at).distance(flat(self.eye))
    }
    /// Whether something small can come or go there without being seen to: beside or behind the camera, or far off.
    pub fn hidden(&self, at: Vec3, beyond: f32) -> bool {
        hidden(self.eye, self.forward, at, beyond)
    }
}
pub fn hidden(eye: Vec3, forward: Vec3, at: Vec3, beyond: f32) -> bool {
    let d = at - eye;
    let far = d.length();
    far > beyond || far > 14.0 && d.dot(forward) < 0.4 * far
}

/// Whether the camera, or the clock, is suddenly somewhere else since the last look: farther than anything drives or flies in
/// that time. What is there has then been there all the time.
pub fn jumped(before: Option<(Vec3, f32)>, eye: Vec3, hour: f32) -> bool {
    let hours = |then: f32| ((hour - then + 12.0).rem_euclid(24.0) - 12.0).abs();
    before.is_none_or(|(at, then)| at.distance(eye) > 25.0 || hours(then) > 0.3)
}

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
    /// A few feathers, or what flies out of a bin.
    Dust {
        at: Vec3,
        size: f32,
    },
    /// A message to the player; an answer to a key they just pressed is shown at once.
    Tell {
        text: String,
        answer: bool,
    },
    /// Somebody speaks, or the parrot does.
    Speak {
        who: &'static str,
        text: String,
        seconds: f32,
    },
    Pay {
        amount: i64,
        why: &'static str,
    },
    /// A shot has hit a bird here.
    Struck(Vec3),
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
    pub fn tell(&mut self, text: impl Into<String>, answer: bool) {
        self.0.push(News::Tell { text: text.into(), answer });
    }
    pub fn speak(&mut self, who: &'static str, text: impl Into<String>) {
        let text: String = text.into();
        // As long as it takes to read.
        let seconds = 2.2 + text.len() as f32 * 0.045;
        self.0.push(News::Speak { who, text, seconds });
    }
}

#[cfg(feature = "game")]
mod resources {
    use super::*;
    use bevy::prelude::*;
    use oc_city::collide::Obb;
    use std::sync::Arc;

    /// The moving surface of the water, written by the game each frame. Without it the water is flat.
    #[derive(Resource, Clone, Default)]
    pub struct Swell(pub Option<Arc<dyn Fn(Vec2) -> f32 + Send + Sync>>);

    /// Whether the player swims, written by the game.
    #[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct InWater(pub bool);

    /// Birds of other systems that count for the book, by the name of their page: `pigeon`, `gull`, `pelican`, `heron`. Written
    /// by the game a few times a second.
    #[derive(Resource, Clone, Debug, Default)]
    pub struct Others(pub Vec<(&'static str, Vec3)>);

    /// Aircraft that are no `Vehicle`, such as those of the police and the army: where, and how fast. Written by the game.
    #[derive(Resource, Clone, Debug, Default)]
    pub struct Flyers(pub Vec<(Vec3, Vec3)>);

    /// The player takes a picture with the phone: from where, which way, and how wide in radians. Sent by the game.
    #[derive(Message, Clone, Copy, Debug)]
    pub struct Snap {
        pub eye: Vec3,
        pub forward: Vec3,
        pub fov: f32,
    }

    /// The bird book is opened from the phone; sent by the game. And it is shut again with "back", sent by us.
    #[derive(Message, Clone, Copy, Debug)]
    pub struct OpenBook;
    #[derive(Message, Clone, Copy, Debug)]
    pub struct BookShut;

    /// What the phone shows beside the bird book; nothing while the player has none. Written by us.
    #[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
    pub struct OnPhone(pub Option<String>);

    /// Birds near enough to be in a picture, by the name of their kind. Written by us.
    #[derive(Resource, Clone, Debug, Default)]
    pub struct InView(pub Vec<(&'static str, Vec3)>);

    /// What we have put up that is solid: tubs, a board and a telescope. The game puts it among the city's solids.
    #[derive(Resource, Clone, Default)]
    pub struct Solids(pub Vec<Obb>);

    /// The one mesh with all birds. The game gives it its material.
    #[derive(Component, Clone, Copy, Debug)]
    pub struct BirdMesh;
}
#[cfg(feature = "game")]
pub use resources::*;
