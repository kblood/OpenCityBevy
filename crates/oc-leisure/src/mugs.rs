//! Mug on the table: by turns each pushes a mug along a table, and the one that stops nearest to the far edge takes the point. A mug
//! that goes over the edge is worth nothing.

use crate::{Chance, Charge, Keys, pool::Side};
use glam::Vec2;

/// Half the table, across and along. The player stands at its end towards +y, the rival at the other.
pub const HALF: Vec2 = Vec2::new(0.31, 1.2);
/// Half a mug's width, and its height.
pub const MUG: f32 = 0.042;
pub const TALL: f32 = 0.11;
/// Where a mug starts: so far to the right of whoever pushes it, and so far from the middle.
pub const START: Vec2 = Vec2::new(0.13, 0.85);
/// So many points win.
pub const POINTS: u32 = 3;
pub const RISE: f32 = 1.5;
/// How far to the side one can push, in radians.
pub const ASIDE: f32 = 0.16;

const SPEED: (f32, f32) = (1.3, 2.6);
const GRIP: f32 = 1.2;
const G: f32 = 9.81;
const STEP: f32 = 1.0 / 240.0;
/// Seconds that one looks at where a mug came to rest.
const LOOK: f32 = 1.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mug {
    /// To the player's right, and towards the player, from the middle of the table.
    pub at: Vec2,
    pub velocity: Vec2,
    /// Seconds since it went over the edge.
    pub falls: Option<f32>,
    pub pushed: bool,
}
impl Mug {
    fn new(side: Side) -> Mug {
        Mug { at: START * sign(side), velocity: Vec2::ZERO, falls: None, pushed: false }
    }
    fn on(&self) -> bool {
        self.at.abs().cmple(HALF).all()
    }
    /// How far under the top of the table it is by now.
    pub fn drop(&self) -> f32 {
        self.falls.map_or(0.0, |t| G / 2.0 * t * t)
    }
    /// How far it is from the edge that its pusher looks at.
    pub fn gap(&self, side: Side) -> Option<f32> {
        (self.falls.is_none() && self.pushed).then_some(HALF.y + self.at.y * sign(side))
    }
}
fn sign(side: Side) -> f32 {
    if side == Side::Me { 1.0 } else { -1.0 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Pushed(Side),
    /// Two mugs met.
    Clink,
    /// It stands, so far from the edge.
    Rests(Side, f32),
    Fell(Side),
    /// A round is over: who has the point.
    Point(Option<Side>),
    Over(Side),
}

#[derive(Clone, Debug)]
pub struct Mugs {
    /// The player's and the rival's.
    pub mugs: [Mug; 2],
    pub points: [u32; 2],
    pub turn: Side,
    pub charge: Charge,
    /// The player's push to the side.
    pub aside: f32,
    pub over: bool,
    /// Seconds until the next one may push, and what comes then.
    wait: f32,
    skill: f32,
    left: f32,
}
impl Mugs {
    /// `skill` is 0 to 1. The player begins.
    pub fn new(skill: f32) -> Mugs {
        Mugs {
            mugs: [Mug::new(Side::Me), Mug::new(Side::Rival)],
            points: [0; 2],
            turn: Side::Me,
            charge: Charge::default(),
            aside: 0.0,
            over: false,
            wait: 0.3,
            skill,
            left: 0.0,
        }
    }
    fn mug(&mut self, side: Side) -> &mut Mug {
        &mut self.mugs[side as usize]
    }
    fn slides(&self) -> bool {
        self.mugs.iter().any(|m| m.velocity != Vec2::ZERO && m.falls.is_none())
    }
    pub fn ready(&self) -> bool {
        !self.over && self.wait <= 0.0 && !self.mugs[self.turn as usize].pushed
    }
    /// From the hand of whoever's turn it is.
    pub fn push(&mut self, speed: f32, aside: f32, news: &mut Vec<News>) {
        let side = self.turn;
        let way = Vec2::new(aside.sin(), -aside.cos()) * sign(side);
        let mug = self.mug(side);
        (mug.velocity, mug.pushed) = (way * speed, true);
        news.push(News::Pushed(side));
    }
    /// The speed at which a mug from the start goes so far before it stops.
    pub fn speed(far: f32) -> f32 {
        (2.0 * GRIP * far.max(0.0)).sqrt()
    }
    /// How the rival pushes: nearer to the edge the better they are, and sometimes over it.
    pub fn think(&self, chance: &mut Chance) -> (f32, f32) {
        let clumsy = 1.0 - self.skill;
        let gap = 0.12 + 0.1 * clumsy + (0.16 + 0.12 * clumsy) * (chance.unit() + chance.unit() - 1.0);
        (Mugs::speed(START.y + HALF.y - gap), 0.05 * (chance.unit() - 0.5))
    }

    pub fn step(&mut self, keys: &Keys, dt: f32, chance: &mut Chance, news: &mut Vec<News>) {
        if self.ready() && self.turn == Side::Me {
            if let Some(power) = self.charge.step(keys, RISE, dt) {
                self.push(SPEED.0 + (SPEED.1 - SPEED.0) * power, self.aside + 0.01 * (chance.unit() - 0.5), news);
            }
        } else {
            self.charge = Charge::default();
        }
        self.left += dt;
        while self.left >= STEP {
            self.left -= STEP;
            self.slide(news);
        }
        if self.slides() || self.mugs.iter().any(|m| m.falls.is_some_and(|t| t < 0.5)) {
            return;
        }
        let waited = self.wait > 0.0;
        self.wait -= dt;
        if self.over {
            return;
        }
        if !self.mugs[self.turn as usize].pushed {
            return;
        }
        if !waited {
            // It has just come to rest.
            if let Some(gap) = self.mugs[self.turn as usize].gap(self.turn) {
                news.push(News::Rests(self.turn, gap));
            }
            self.wait = LOOK;
        } else if self.wait <= 0.0 {
            self.next(news);
        }
    }
    fn next(&mut self, news: &mut Vec<News>) {
        self.wait = 0.0;
        if self.turn == Side::Me {
            self.turn = Side::Rival;
            return;
        }
        let gap = |side: Side| self.mugs[side as usize].gap(side).unwrap_or(f32::MAX);
        let (mine, theirs) = (gap(Side::Me), gap(Side::Rival));
        let point = (mine != theirs).then_some(if mine < theirs { Side::Me } else { Side::Rival });
        news.push(News::Point(point));
        if let Some(side) = point {
            self.points[side as usize] += 1;
            if self.points[side as usize] == POINTS {
                self.over = true;
                news.push(News::Over(side));
                return;
            }
        }
        self.mugs = [Mug::new(Side::Me), Mug::new(Side::Rival)];
        (self.turn, self.wait) = (Side::Me, 0.3);
    }
    fn slide(&mut self, news: &mut Vec<News>) {
        for (mug, side) in self.mugs.iter_mut().zip([Side::Me, Side::Rival]) {
            if let Some(t) = &mut mug.falls {
                *t += STEP;
            } else {
                mug.velocity -= mug.velocity.clamp_length_max(GRIP * STEP);
            }
            mug.at += mug.velocity * STEP;
            if mug.falls.is_none() && !mug.on() {
                mug.falls = Some(0.0);
                news.push(News::Fell(side));
            }
        }
        // As heavy as each other: what one brings along the line between them, the other gets, less a little.
        let [a, b] = &mut self.mugs;
        let way = b.at - a.at;
        if a.falls.is_none() && b.falls.is_none() && way.length() < 2.0 * MUG {
            let line = way.normalize_or(Vec2::X);
            let meets = (a.velocity - b.velocity).dot(line);
            if meets > 0.0 {
                a.velocity -= line * meets * 0.85;
                b.velocity += line * meets * 0.85;
                if meets > 0.05 {
                    news.push(News::Clink);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One push of the player with this power, until it is the rival's turn.
    fn pushed(power: f32, aside: f32) -> Mug {
        let (mut m, mut chance, mut news) = (Mugs::new(0.5), Chance(4), Vec::new());
        m.wait = 0.0;
        m.push(SPEED.0 + (SPEED.1 - SPEED.0) * power, aside, &mut news);
        while m.turn == Side::Me {
            m.step(&Keys::default(), 1.0 / 60.0, &mut chance, &mut news);
        }
        m.mugs[0]
    }

    #[test]
    fn the_right_power_stops_at_the_edge_and_more_goes_over() {
        let (short, near, over) = (pushed(0.4, 0.0), pushed(0.69, 0.0), pushed(0.85, 0.0));
        assert!(short.gap(Side::Me).unwrap() > 0.5, "{short:?}");
        assert!(near.gap(Side::Me).unwrap() < 0.12, "{near:?}");
        assert!(over.gap(Side::Me).is_none() && over.falls.is_some(), "{over:?}");
        assert!(pushed(0.69, ASIDE).falls.is_some(), "over the side");
    }

    #[test]
    fn a_game_ends_and_who_is_good_wins_more() {
        let wins = |skill: f32| {
            (0..60u64)
                .filter(|seed| {
                    let (mut m, mut chance, mut news) = (Mugs::new(skill), Chance(*seed), Vec::new());
                    for n in 0..60 * 600 {
                        assert!(n < 60 * 600 - 1, "it never ends");
                        if m.ready() {
                            // The player is always as good as somebody in the middle.
                            let middle = Mugs::new(0.5);
                            let (speed, aside) = if m.turn == Side::Me { middle.think(&mut chance) } else { m.think(&mut chance) };
                            m.push(speed, aside, &mut news);
                        }
                        m.step(&Keys::default(), 1.0 / 60.0, &mut chance, &mut news);
                        if m.over {
                            break;
                        }
                    }
                    news.contains(&News::Over(Side::Rival))
                })
                .count()
        };
        let (bad, good) = (wins(0.0), wins(1.0));
        assert!(bad < 30 && good > 30 && bad > 3 && good < 57, "{bad} {good}");
    }
}
