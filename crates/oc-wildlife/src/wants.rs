//! What the animals notice, and what comes of it. The game fills [`Senses`] and answers [`News`].

use crate::creature::{Kind, ahead, flat};
use glam::{Vec2, Vec3};
use oc_city::collide::World;
use std::f32::consts::TAU;

/// A person on foot, or something that drives or sails.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mover {
    /// Whom the game means by it.
    pub id: u64,
    pub at: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    /// Half width, height and length of a vehicle; nothing for a person.
    pub half: Vec3,
    /// The player, or what the player drives.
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
    /// Whether something solid of this half size can stand there now: not on somebody, not in a car, and not right before one that
    /// comes too fast to be stopped by it. That one knocks it over instead.
    pub fn leaves_room(&self, p: Vec3, yaw: f32, half: Vec3) -> bool {
        let here = flat(p);
        if (self.at.y - p.y).abs() > 3.0 || here.distance_squared(flat(self.at)) > 400.0 {
            return true;
        }
        if self.is_vehicle() {
            let runs = if self.speed() > 3.0 { half.z + 0.6 + 0.2 * self.speed() } else { half.x * 0.5 };
            return self.gap(here) > runs;
        }
        let (d, way) = (flat(self.at) - here, ahead(yaw));
        // Whoever leans on it stands farther off than this.
        let off = Vec2::new(d.dot(Vec2::new(way.y, -way.x)).abs() - half.x, d.dot(way).abs() - half.z);
        off.max_element() > 0.15
    }
    /// How fast it comes nearer to a place, in metres a second.
    pub fn nears(&self, p: Vec2) -> f32 {
        flat(self.velocity).dot((p - flat(self.at)).normalize_or_zero())
    }
    /// How far its side will pass from a place if it goes straight on.
    pub fn misses(&self, p: Vec2) -> f32 {
        let way = flat(self.velocity).normalize_or(ahead(self.yaw));
        (p - flat(self.at)).perp_dot(way).abs() - self.half.x
    }
    /// How far away one hears it: somebody who creeps hardly, somebody who runs very well.
    pub fn loud(&self) -> f32 {
        match (self.is_vehicle(), self.low) {
            (true, _) if self.speed() < 0.5 => 6.0,
            (true, _) => 16.0 + 1.5 * self.speed(),
            (_, true) => 1.0 + 1.6 * self.speed(),
            _ => 1.5 + 4.4 * self.speed(),
        }
    }
}

/// The player, when they are not away or dead.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hero {
    pub at: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    pub on_foot: bool,
    pub swims: bool,
    pub low: bool,
    /// On a mission, in a scene or a menu, or not free to move: nothing goes for them, and nobody starts to talk to them.
    pub busy: bool,
    /// So badly hurt that nothing goes for them.
    pub weak: bool,
}
impl Hero {
    /// Whether they can do something with their hands.
    pub fn free(&self) -> bool {
        self.on_foot && !self.swims && !self.busy
    }
    pub fn here(&self) -> Vec2 {
        flat(self.at)
    }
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
            Din::Shot => 110.0,
            Din::Blast => 200.0,
            Din::Crash => 60.0,
            Din::Horn => 32.0,
            Din::Siren => 24.0,
        }
    }
}

/// What the hunt has to do with the animals. As it is by default nobody hunts, and nothing is different.
#[derive(Clone, Debug, PartialEq)]
pub struct Hunted {
    /// Whoever is hit badly enough dies of a shot only if its kind is in here.
    pub open: Vec<Kind>,
    /// The way the player's smell goes, as long as it is far.
    pub scent: Vec2,
    /// How much of the player there is to see.
    pub shown: f32,
    /// What brings a kind nearer: where, and how far it works.
    pub lures: Vec<(Kind, Vec2, f32)>,
    /// Single animals with a number of their own: kind, number, size and place.
    pub special: Vec<(Kind, u32, f32, Vec2)>,
}
impl Default for Hunted {
    fn default() -> Hunted {
        Hunted { open: Vec::new(), scent: Vec2::ZERO, shown: 1.0, lures: Vec::new(), special: Vec::new() }
    }
}
impl Hunted {
    /// How strongly somebody at `at` smells to a nose, 0 to 1: the same cone as in the game's contract.
    pub fn smells(&self, at: Vec2, nose: Vec2) -> f32 {
        let (far, to) = (self.scent.length(), nose - at);
        let long = to.length();
        if far < 1.0 || long >= far || to.dot(self.scent) < 0.86 * long * far { 0.0 } else { 1.0 - long / far }
    }
    /// The nearest lure for one of a kind.
    pub fn lure(&self, kind: Kind, here: Vec2) -> Option<Vec2> {
        let near = self.lures.iter().filter(|l| l.0 == kind && l.1.distance(here) < l.2);
        near.map(|l| l.1).min_by(|a, b| a.distance_squared(here).total_cmp(&b.distance_squared(here)))
    }
}

/// What the animals know of the world in one step.
pub struct Senses<'a> {
    /// The city without the animals' own backs.
    pub solids: &'a World,
    /// People and vehicles near the camera.
    pub movers: &'a [Mover],
    pub hero: Option<Hero>,
    pub eye: Vec3,
    pub forward: Vec3,
    /// 0 to 24, and the number of the day.
    pub hour: f32,
    pub day: u32,
    /// 0 to 1: rain, fog, and how wet the ground is.
    pub rain: f32,
    pub fog: f32,
    pub wet: f32,
    /// The height of the water at a place.
    pub swell: &'a dyn Fn(Vec2) -> f32,
    pub hunt: &'a Hunted,
}
/// Whether an hour lies between two others, over midnight too.
pub fn between(hour: f32, from: f32, to: f32) -> bool {
    if from <= to { (from..to).contains(&hour) } else { hour >= from || hour < to }
}
impl Senses<'_> {
    pub fn night(&self) -> bool {
        !(5.5..20.5).contains(&self.hour)
    }
    /// How far away the camera is, on the ground. From high up in the air everything is far away.
    pub fn far(&self, at: Vec3) -> f32 {
        flat(at).distance(flat(self.eye)) + (self.eye.y - at.y - 60.0).max(0.0)
    }
    /// Whether something can come or go there without being seen to: beside or behind the camera and not at hand, or this far.
    pub fn hidden(&self, at: Vec3, near: f32, far: f32) -> bool {
        let d = at - self.eye;
        let long = d.length();
        long > near && (long > far || d.dot(self.forward) < 0.45 * long)
    }
    /// The nearest person or vehicle that counts, by the distance to its outline.
    pub fn nearest(&self, p: Vec2, reach: f32, counts: impl Fn(&Mover) -> bool) -> Option<(&Mover, f32)> {
        // Nearly all are far away: only the outline of the others is worth a sine and a cosine.
        let may = |m: &&Mover| flat(m.at).distance_squared(p) < (reach + 0.3 + m.half.x + m.half.z).powi(2) && counts(m);
        let near = self.movers.iter().filter(may).map(|m| (m, m.gap(p))).filter(|(_, d)| *d < reach);
        near.min_by(|a, b| a.1.total_cmp(&b.1))
    }
    /// Degrees Celsius. Every third night the wind comes from the north.
    pub fn warmth(&self) -> f32 {
        let day = 6.0 * ((self.hour - 15.0) / 24.0 * TAU).cos();
        // The night belongs to the day on which it began.
        let night = if self.hour < 12.0 { self.day.wrapping_sub(1) } else { self.day };
        let north = night % 3 == 2 && between(self.hour, 21.0, 8.0);
        24.0 + day - if north { 7.0 } else { 0.0 } - 3.0 * self.rain
    }
    /// Too cold for an iguana to hold on to anything.
    pub fn cold(&self) -> bool {
        self.warmth() < 13.5
    }
}

/// Somebody of ours who has something to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Ranger,
    Robbed,
    Keeper,
}
impl Who {
    pub fn name(self) -> &'static str {
        match self {
            Who::Ranger => "Ranger Odette",
            Who::Robbed => "Robbed citizen",
            Who::Keeper => "Shopkeeper",
        }
    }
}

/// Where these people are now, as long as they are well and still ours.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Folk(pub [Option<Vec3>; 3]);
impl Folk {
    pub fn at(&self, who: Who) -> Option<Vec3> {
        self.0[who as usize]
    }
    /// Whether the player stands before one of them, near enough to talk.
    pub fn beside(&self, who: Who, hero: &Hero) -> bool {
        self.at(who).is_some_and(|p| {
            let to = flat(p) - hero.here();
            to.length() < 2.7 && (p.y - hero.at.y).abs() < 1.5 && to.dot(ahead(hero.yaw)) > 0.3 * to.length()
        })
    }
}

/// What the key does for the player here and now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    /// A pony, by its band and its place in it.
    Stroke(usize, usize),
    /// Read the ranger's board.
    Board,
    Borrow,
    HandIn,
    Ask,
    /// Take a picture of one of [`crate::rounds::SUBJECTS`].
    Snap(usize),
    Follow,
    PickWatch,
    GiveWatch,
    PickSnake,
    FreeSnake,
    TellKeeper,
}
/// An entry for the prompt: its rank, its words and what comes of it.
pub type Offer = (u8, &'static str, Deed);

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
    /// The player is knocked over. It never kills by itself: see [`crate::life::spare`].
    Knock {
        at: Vec3,
        amount: f32,
        push: Vec3,
    },
    /// The driver of a car sees an animal on the road.
    Brake {
        car: u64,
        seconds: f32,
    },
    /// A car has run into something heavy.
    Bump {
        car: u64,
        change: Vec3,
    },
    /// A message to the player.
    Tell(String),
    /// What came of the key the player just pressed: shown at once.
    Reply(String),
    Speak {
        who: &'static str,
        text: &'static str,
    },
    Pay {
        amount: i64,
        why: &'static str,
    },
    /// Somebody is wanted at a place, or has nothing more to do.
    Come {
        who: Who,
        seed: u32,
        at: Vec3,
        yaw: f32,
    },
    Go(Who),
    /// The player has hit an animal, or one has died of it: its number and its length.
    Shot {
        kind: Kind,
        id: u32,
        size: f32,
        at: Vec3,
        dead: bool,
    },
    /// An animal set its feet there, so many seconds ago; `hurt` when it was hit.
    Trod {
        kind: Kind,
        at: Vec3,
        yaw: f32,
        hurt: bool,
        age: f32,
    },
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
    pub fn tell(&mut self, text: &str) {
        self.0.push(News::Tell(text.into()));
    }
    pub fn reply(&mut self, text: &str) {
        self.0.push(News::Reply(text.into()));
    }
    pub fn speak(&mut self, who: Who, text: &'static str) {
        self.0.push(News::Speak { who: who.name(), text });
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

    /// What is solid of us now, by number: first the animals, from [`FIXED`] on the ranger's things. The game puts it among the
    /// city's solids.
    #[derive(Resource, Clone, Default)]
    pub struct Bulk(pub Vec<(u32, Obb)>);
    /// Under these keys the game has the animals' backs among the city's solids.
    #[derive(Resource, Clone, Default)]
    pub struct Backs(pub Vec<u64>);

    /// The driver of a car in the traffic is to wait for an animal.
    #[derive(Message, Clone, Copy, Debug, PartialEq)]
    pub struct Brake {
        pub car: Entity,
        pub seconds: f32,
    }
    /// A car ran into something heavy: its speed changes by this.
    #[derive(Message, Clone, Copy, Debug, PartialEq)]
    pub struct Bump {
        pub car: Entity,
        pub change: Vec3,
    }

    /// The two meshes with all animals: one of what moves, one of what stands round them. The game gives them their material.
    #[derive(Component, Clone, Copy, Debug)]
    pub struct WildlifeMesh;
    /// The ranger, whom the game dresses.
    #[derive(Component, Clone, Copy, Debug)]
    pub struct Ranger;
}
#[cfg(feature = "game")]
pub use resources::*;

/// At most so many animals are solid at once.
pub const BACKS: usize = 10;
/// From here on the numbers in the solids are the ranger's things.
pub const FIXED: u32 = 100;
