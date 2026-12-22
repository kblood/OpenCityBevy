//! What a stranger answers, and what they do then.

use crate::lines::*;
use glam::Vec2;
use std::collections::VecDeque;

/// The four kinds of people: how they take things.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Careful,
    Curious,
    Bold,
    Timid,
}

/// Somebody in the street.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stranger {
    pub kind: Kind,
    /// 0 fearful to 1 fearless.
    pub nerve: f32,
    pub seed: u32,
}
impl Stranger {
    /// Their own number for one question, so that they do not answer all of them with the first line.
    fn roll(&self, salt: u32) -> u32 {
        let mut h = self.seed.wrapping_add(salt.wrapping_mul(0x9E37_79B9));
        h = (h ^ (h >> 16)).wrapping_mul(0x85EB_CA6B);
        h = (h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35);
        h ^ (h >> 16)
    }
    fn one(&self, lines: &[&'static str], salt: u32) -> &'static str {
        lines[self.roll(salt) as usize % lines.len()]
    }
    fn mine(&self, lines: &[&'static [&'static str]; 4], salt: u32) -> &'static str {
        self.one(lines[self.kind as usize], salt)
    }
    pub fn hello(&self) -> &'static str {
        self.mine(&HELLO, 1)
    }
    pub fn bye(&self) -> &'static str {
        self.mine(&BYE, 2)
    }
    pub fn notices_follower(&self, last: bool) -> &'static str {
        self.mine(if last { &BEHIND_LAST } else { &BEHIND }, 3)
    }
    /// Whether they turn on somebody rather than walk away.
    pub fn fights(&self) -> bool {
        match self.kind {
            Kind::Bold => self.nerve > 0.3,
            Kind::Curious => self.nerve > 0.85,
            _ => false,
        }
    }
}

/// What the player can say. The order is that of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Way,
    News,
    Small,
    Praise,
    Insult,
    Bye,
}
impl Ask {
    pub const ALL: [Ask; 6] = [Ask::Way, Ask::News, Ask::Small, Ask::Praise, Ask::Insult, Ask::Bye];
    pub fn text(self) -> &'static str {
        match self {
            Ask::Way => "Ask the way",
            Ask::News => "Any news?",
            Ask::Small => "Small talk",
            Ask::Praise => "Say something nice",
            Ask::Insult => "Say something rude",
            Ask::Bye => "Goodbye",
        }
    }
}

/// What they do after an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Stays,
    /// Says it and goes on.
    Goes,
    StepsBack,
    Flees,
    ComesAt,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub line: String,
    pub after: After,
    /// A place they have told of, for the map.
    pub mark: Option<Vec2>,
}
impl Answer {
    fn new(line: impl Into<String>, after: After) -> Answer {
        Answer { line: line.into(), after, mark: None }
    }
}

/// Somewhere to ask the way to: what one looks for, and what stands there.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// "Something to eat".
    pub want: &'static str,
    /// "Marrow Diner".
    pub name: String,
    pub at: Vec2,
}
/// Something people in the street know. With a place it goes on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct Tip {
    pub text: String,
    pub at: Option<Vec2>,
}

/// The day, as far as people talk about it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Day {
    pub hour: f32,
    pub rain: f32,
    pub stars: u8,
}

/// What somebody remembers of the player.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Bond {
    who: u64,
    praised: u8,
    crossed: bool,
    told: u8,
    chatted: u8,
}
/// The last few people the player has talked to.
#[derive(Clone, Debug, Default)]
pub struct Memory(VecDeque<Bond>);
/// How many it holds. Whoever is forgotten has long gone round the corner.
pub const REMEMBERED: usize = 16;
impl Memory {
    fn of(&mut self, who: u64) -> &mut Bond {
        let known = self.0.iter().position(|b| b.who == who);
        let bond = known.and_then(|i| self.0.remove(i)).unwrap_or(Bond { who, ..Bond::default() });
        if self.0.len() == REMEMBERED {
            self.0.pop_front();
        }
        self.0.push_back(bond);
        self.0.back_mut().expect("just added")
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// How somebody meets the player who comes up to them: `None` when they will talk.
pub fn refuses(s: &Stranger, id: u64, memory: &mut Memory, day: &Day) -> Option<Answer> {
    if day.stars > 0 {
        let after = if s.kind == Kind::Bold { After::Goes } else { After::Flees };
        return Some(Answer::new(s.one(WANTED, 4), after));
    }
    memory.of(id).crossed.then(|| Answer::new(s.one(CROSS, 5), After::Goes))
}

/// The answer to all but [`Ask::Way`], which needs a place: see [`way_to`].
pub fn answer(ask: Ask, s: &Stranger, id: u64, memory: &mut Memory, day: &Day, tips: &[Tip]) -> Answer {
    let bond = memory.of(id);
    match ask {
        Ask::Way => Answer::new(s.hello(), After::Stays),
        Ask::News => {
            // One piece of news each, two for somebody who was nice.
            let most = 1 + u8::from(bond.praised > 0);
            if bond.told >= most || tips.is_empty() {
                return Answer::new(s.one(NO_NEWS, 6), After::Stays);
            }
            let tip = &tips[(s.roll(7) as usize + bond.told as usize) % tips.len()];
            bond.told += 1;
            Answer { line: tip.text.clone(), after: After::Stays, mark: tip.at }
        }
        Ask::Small => {
            let about = if day.rain > 0.2 {
                SMALL_RAIN
            } else if !(5.5..22.0).contains(&day.hour) {
                SMALL_NIGHT
            } else if day.hour < 9.0 {
                SMALL_MORNING
            } else {
                SMALL
            };
            // The day first, then whatever is on their mind.
            let line = if bond.chatted == 0 { s.one(about, 8) } else { SMALL[(s.roll(9) as usize + bond.chatted as usize) % SMALL.len()] };
            bond.chatted = bond.chatted.saturating_add(1);
            Answer::new(line, if bond.chatted > 3 { After::Goes } else { After::Stays })
        }
        Ask::Praise => {
            bond.praised = bond.praised.saturating_add(1);
            match bond.praised {
                1 => Answer::new(s.mine(&PRAISED, 10), After::Stays),
                _ => Answer::new(s.mine(&PRAISED_AGAIN, 11), After::Goes),
            }
        }
        Ask::Insult => {
            bond.crossed = true;
            let after = match s.kind {
                _ if s.fights() => After::ComesAt,
                Kind::Timid => After::Flees,
                Kind::Careful => After::Goes,
                _ => After::StepsBack,
            };
            Answer::new(s.mine(&INSULTED, 12), after)
        }
        Ask::Bye => Answer::new(s.bye(), After::Goes),
    }
}

/// One in nine does not know the way.
pub fn way_to(s: &Stranger, place: &Place, from: Vec2) -> Answer {
    let salt = 20 + place.want.len() as u32;
    if s.roll(salt).is_multiple_of(9) {
        return Answer::new(s.one(LOST, salt), After::Stays);
    }
    let to = place.at - from;
    let far = match to.length() {
        d if d < 45.0 => {
            return Answer { mark: Some(place.at), ..Answer::new(format!("{}? You are nearly standing in it.", place.name), After::Stays) };
        }
        d if d < 180.0 => "round the corner",
        d if d < 450.0 => "a short walk",
        _ => "a good way. I would drive",
    };
    let line = format!("{}? {}, {far}. I'll show you on the map.", place.name, heading(to));
    Answer { mark: Some(place.at), ..Answer::new(line, After::Stays) }
}

/// North is up on the map, which is -z; the sea is east, +x.
pub fn heading(to: Vec2) -> &'static str {
    const NAMES: [&str; 8] = ["North", "North-east", "East", "South-east", "South", "South-west", "West", "North-west"];
    let turns = to.x.atan2(-to.y) / std::f32::consts::TAU * 8.0;
    NAMES[turns.round().rem_euclid(8.0) as usize % 8]
}

/// For each thing one can ask for, the nearest place that has it, in the order in which they are first listed.
pub fn nearest(places: &[Place], from: Vec2) -> Vec<&Place> {
    let mut best: Vec<&Place> = Vec::new();
    for p in places {
        match best.iter_mut().find(|b| b.want == p.want) {
            Some(b) if p.at.distance_squared(from) < b.at.distance_squared(from) => *b = p,
            Some(_) => {}
            None => best.push(p),
        }
    }
    best
}
