//! The steps of a script that is one of two, playing together: `friend ..` stands by the other player, looks at them, or
//! waits for something about them.
//!
//! - `friend seen [s]`: waits until their figure is there; `friend within m [s]`, `friend beyond m [s]`: how far off they are
//! - `friend beside m`: sets the player down so far to their right, facing as they do; `friend face [s]`: looks at them
//! - `friend car [s]`: waits until they sit in a car; `friend door`: sets the player down at the passenger's side of it;
//!   `friend rides [s]`: waits until both sit in the same car
//! - `friend smooth s`: watches them for so long, and fails if they ever jump, or never move
//! - `friend life [s]`: traffic and people are about the player; `friend hurt [s]`, `friend whole s`: the player has been
//!   hurt, or still has not after so long
//! - `friend wears rrggbb [s]`: waits until their top is of that colour here (`dress rrggbb` puts such a top on)
//! - `watch people|cars m [model|any] [n]`: remembers those within m metres; with n, that many and no more
//! - `kept s`: after s seconds, fails if one of them has gone from within 45 m of either player
//! - `moved m [s]`: waits until one of them is m metres from where it was watched
//! - `roll speed`: sets the nearest empty car of this machine rolling, with nobody's foot on anything, and watches it

use bevy::prelude::*;

/// Further than this in one frame beyond what the speed accounts for is a jump.
const JUMP: f32 = 1.5;

/// What `friend smooth` has seen so far.
#[derive(Default)]
pub struct Mate {
    last: Option<Vec3>,
    worst: f32,
    gone: f32,
}

/// Within this of a player nobody and nothing may go.
const IN_SIGHT: f32 = 45.0;

/// What `watch` remembers: who, where they were first and where they were last.
#[derive(Default)]
pub struct Watch {
    all: Vec<(Entity, Vec3, Vec3)>,
    many: usize,
    /// How far from the nearest player each was that has gone.
    gone: Vec<f32>,
    pub tail: Tail,
}

/// One car, followed frame by frame while it changes hands.
#[derive(Default)]
pub struct Tail {
    pub car: Option<Entity>,
    last: Option<Vec3>,
    far: f32,
    /// The longest step beyond what its speed accounts for.
    jump: f32,
    stood: f32,
    longest: f32,
}
impl Tail {
    pub fn take(&mut self, car: Entity) {
        *self = Self { car: Some(car), ..Self::default() };
    }
    /// Every frame: where it is and how fast, or nothing when it has gone.
    pub fn frame(&mut self, now: Option<(Vec3, f32)>, dt: f32) {
        let Some((at, speed)) = now else {
            self.car = None;
            return;
        };
        if let Some(last) = self.last.replace(at) {
            let step = at.distance(last);
            self.far += step;
            self.jump = self.jump.max(step - speed * dt);
            self.stood = if speed < 0.5 { self.stood + dt } else { 0.0 };
            self.longest = self.longest.max(self.stood);
        }
    }
    pub fn told(&self) -> String {
        format!("gone {:.0} m, the worst jump {:.2} m, longest standing {:.1} s", self.far, self.jump, self.longest)
    }
}
impl Watch {
    pub fn take(&mut self, all: impl Iterator<Item = (Entity, Vec3)>) -> usize {
        self.all = all.map(|(e, at)| (e, at, at)).collect();
        (self.many, self.gone) = (self.all.len(), Vec::new());
        self.many
    }
    /// Every frame, so that where somebody was last is known.
    pub fn follow(&mut self, at: impl Fn(Entity) -> Option<Vec3>, players: &[Vec3]) {
        let gone = &mut self.gone;
        self.all.retain_mut(|(e, _, last)| match at(*e) {
            Some(now) => {
                *last = now;
                true
            }
            None => {
                gone.push(players.iter().map(|p| p.distance(*last)).fold(f32::MAX, f32::min));
                false
            }
        });
    }
    pub fn kept(&self) -> (bool, String) {
        let seen = self.gone.iter().filter(|d| **d < IN_SIGHT).count();
        let far: Vec<i32> = self.gone.iter().map(|d| *d as i32).collect();
        let text = format!("watched {}, gone {far:?} m from the nearest player, {seen} of them in sight", self.many);
        (self.many > 0 && seen == 0, text)
    }
    pub fn moved(&self) -> f32 {
        self.all.iter().map(|(_, first, last)| first.distance(*last)).fold(0.0, f32::max)
    }
}

/// The other player's figure.
#[derive(Clone, Copy)]
pub struct Figure {
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
    pub car: Option<Entity>,
    /// The colour of their top, if they wear clothes of their own.
    pub cloth: Option<u32>,
}

pub struct Seen {
    pub friend: Option<Figure>,
    pub me: Vec3,
    pub my_car: Option<Entity>,
    pub health: f32,
    /// Their car: where, which way, and half its width.
    pub car: Option<(Vec3, f32, f32)>,
    /// Cars of the traffic and people within 200 m of the player.
    pub life: (usize, usize),
}

#[derive(Default)]
pub struct Does {
    pub done: Option<bool>,
    pub place: Option<(Vec2, f32)>,
    pub look: Option<Vec3>,
    pub say: Option<String>,
}

fn right(yaw: f32) -> Vec2 {
    // +x is the driver's side of one who looks along +z, so the right is -x.
    Vec2::new(-yaw.cos(), yaw.sin())
}

pub fn step(mate: &mut Mate, words: &[&str], seen: &Seen, t: f32, dt: f32, first: bool) -> Does {
    let number = |n: usize, or: f32| words.get(n).and_then(|w| w.parse().ok()).unwrap_or(or);
    let mut does = Does::default();
    let friend = seen.friend;
    let away = friend.map(|f| f.at.distance(seen.me));
    let until = |is: bool, limit: f32| if is { Some(true) } else { (t > limit).then_some(false) };
    match words.get(1).copied().unwrap_or("") {
        "seen" => does.done = until(friend.is_some(), number(2, 30.0)),
        "within" => does.done = until(away.is_some_and(|d| d < number(2, 5.0)), number(3, 30.0)),
        "beyond" => does.done = until(away.is_some_and(|d| d > number(2, 1000.0)), number(3, 30.0)),
        "beside" => {
            if let Some(f) = friend {
                let at = Vec2::new(f.at.x, f.at.z) + right(f.yaw) * number(2, 2.0);
                does.place = Some((at, f.yaw));
            }
            does.done = Some(friend.is_some());
        }
        "face" => {
            does.look = friend.map(|f| f.at + Vec3::Y);
            does.done = (t > number(2, 1.0)).then_some(friend.is_some());
        }
        "wears" => {
            let colour = words.get(2).and_then(|w| u32::from_str_radix(w, 16).ok());
            does.done = until(colour.is_some() && friend.is_some_and(|f| f.cloth == colour), number(3, 30.0));
            if does.done == Some(false) {
                does.say = Some(format!("the friend's top is {:06x?}", friend.and_then(|f| f.cloth)));
            }
        }
        "car" => does.done = until(friend.is_some_and(|f| f.car.is_some()), number(2, 30.0)),
        "door" => {
            if let Some((at, yaw, half)) = seen.car {
                does.place = Some((Vec2::new(at.x, at.z) + right(yaw) * (half + 0.6), yaw));
            }
            does.done = Some(seen.car.is_some());
        }
        "rides" => does.done = until(seen.my_car.is_some() && friend.is_some_and(|f| f.car == seen.my_car), number(2, 30.0)),
        "smooth" => {
            if first {
                *mate = Mate::default();
            }
            if let Some(f) = friend {
                if let Some(last) = mate.last {
                    let step = f.at.distance(last);
                    mate.worst = mate.worst.max(step - f.velocity.length() * dt);
                    mate.gone += step;
                }
                mate.last = Some(f.at);
            }
            if t > number(2, 5.0) {
                does.say = Some(format!("the friend went {:.0} m, the worst jump {:.2} m", mate.gone, mate.worst.max(0.0)));
                does.done = Some(friend.is_some() && mate.gone > 5.0 && mate.worst < JUMP);
            }
        }
        "life" => {
            let (cars, people) = seen.life;
            does.done = until(cars > 0 && people > 0, number(2, 30.0));
            if does.done.is_some() {
                does.say = Some(format!("{cars} cars of the traffic and {people} people within 200 m"));
            }
        }
        "hurt" => does.done = until(seen.health < 99.0, number(2, 10.0)),
        "whole" => does.done = (t > number(2, 5.0)).then_some(seen.health >= 99.0),
        other => {
            does.say = Some(format!("no such step: friend {other}"));
            does.done = Some(false);
        }
    }
    if does.done == Some(false) && does.say.is_none() {
        does.say = Some(format!("the friend is {away:?} m off, the player at {:?}", seen.me));
    }
    does
}
