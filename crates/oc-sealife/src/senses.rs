//! What the animals notice, and what comes of it. The game fills [`Senses`] and answers [`News`].

use crate::{
    batch::Eye,
    geo::{flat, lift},
    kinds::Kind,
    places::{SEA, level},
    reef::Reef,
};
use glam::{Vec2, Vec3};
use oc_city::collide::World;

/// Somebody on foot or in the water.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Guest {
    /// The middle of the body.
    pub at: Vec3,
    pub velocity: Vec3,
    pub player: bool,
    pub swims: bool,
}

/// A boat.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hull {
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec2,
    pub half: Vec3,
    /// The player is aboard.
    pub player: bool,
}

/// The player, unless they are dead.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hero {
    /// The feet.
    pub at: Vec3,
    pub swims: bool,
    pub on_foot: bool,
    /// On a mission, in a menu, or held: nobody starts anything with them.
    pub busy: bool,
}

pub struct Senses<'a> {
    pub eye: Eye,
    pub day: u32,
    /// 0 to 24.
    pub hour: f32,
    /// 0 to 1.
    pub rain: f32,
    pub guests: &'a [Guest],
    pub hulls: &'a [Hull],
    pub hero: Option<Hero>,
    /// The ground under the water: the one everybody uses, so that no fish swims through an island.
    pub bed: &'a dyn Fn(Vec2) -> f32,
    /// The moving surface; far below on land.
    pub swell: &'a dyn Fn(Vec2) -> f32,
    /// Where birds just went into the water.
    pub feeding: &'a [Vec3],
    /// Shots and blasts, and how far each frightens.
    pub loud: &'a [(Vec3, f32)],
    pub reef: &'a Reef,
    /// Whether nothing solid is between two places, but for what the second one sits on: see [`open`].
    pub open: &'a dyn Fn(Vec3, Vec3) -> bool,
}

/// Whether one sees from here to there. A little short of it: many sit on a rock, or in a hole of one.
pub fn open(solids: &World, from: Vec3, to: Vec3) -> bool {
    let way = to - from;
    let far = way.length();
    far < 1.0 || solids.sweep(from, way / far, far - 0.7, 0.0) > far - 0.75
}
impl Senses<'_> {
    pub fn night(&self) -> bool {
        !(5.5..20.5).contains(&self.hour)
    }
    /// The bed, or the rock that stands on it.
    pub fn floor(&self, p: Vec2) -> f32 {
        self.reef.top(p).unwrap_or(f32::MIN).max((self.bed)(p))
    }
    /// Whether there is so much water at a place.
    pub fn deep(&self, p: Vec2, metres: f32) -> bool {
        (self.bed)(p) < level(p) - metres
    }
    /// The camera is under water.
    pub fn under(&self) -> bool {
        let p = flat(self.eye.at);
        self.eye.at.y < level(p) + 0.6 && self.eye.at.y < (self.swell)(p)
    }
    /// How far the camera is, on the ground.
    pub fn away(&self, p: Vec2) -> f32 {
        flat(self.eye.at).distance(p)
    }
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
    /// Sand from the bed.
    Dust {
        at: Vec3,
        size: f32,
    },
    /// An octopus leaves this behind.
    Ink {
        at: Vec3,
        size: f32,
    },
    /// A whale's breath.
    Mist {
        at: Vec3,
        size: f32,
    },
    /// The player touched a jellyfish.
    Sting {
        at: Vec3,
        amount: f32,
    },
    Tell(String),
    /// What came of the key the player just pressed: shown at once.
    Reply(String),
    Speak {
        who: &'static str,
        text: String,
        seconds: f32,
    },
    Pay {
        amount: i64,
        why: &'static str,
    },
    /// The biologist's camera took this one.
    Photo {
        kind: Kind,
        at: Vec3,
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
    pub fn speak(&mut self, who: &'static str, text: impl Into<String>, seconds: f32) {
        self.0.push(News::Speak { who, text: text.into(), seconds });
    }
    /// Two short lines, one after the other. Each stands whole on the screen, and the first is over before the second is too old
    /// to be shown.
    pub fn speak_twice(&mut self, who: &'static str, lines: [&'static str; 2]) {
        lines.into_iter().for_each(|text| self.speak(who, text, 3.8));
    }
}

/// Something fish keep away from.
#[derive(Clone, Copy, Debug)]
pub struct Threat {
    pub at: Vec3,
    pub reach: f32,
    /// How far it can still be missed: the reef's own fish are used to visitors.
    pub calm: bool,
}
/// At most so many are thought of.
pub const THREATS: usize = 14;

pub fn threats(s: &Senses, out: &mut Vec<Threat>) {
    out.clear();
    out.extend(s.guests.iter().filter(|g| g.swims).map(|g| Threat { at: g.at, reach: 3.0, calm: g.velocity.length() < 2.4 }));
    let hull = |h: &Hull| {
        let fast = h.velocity.length();
        (fast > 1.0).then(|| Threat { at: lift(flat(h.at), SEA - 0.4), reach: h.half.z.min(5.0) + 0.3 * fast.min(12.0), calm: false })
    };
    out.extend(s.hulls.iter().filter_map(hull));
    out.extend(s.loud.iter().map(|(at, reach)| Threat { at: *at, reach: reach.min(30.0), calm: false }));
    out.truncate(THREATS);
}
