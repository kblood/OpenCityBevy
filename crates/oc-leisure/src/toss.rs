//! Balls into crates: over one of them a lamp burns, and the ball must go into that one. Hold the key for power and let go; as many
//! as one can before the time is up.

use crate::{Chance, Charge, Keys, ahead, flat, turn_to, yaw_of};
use glam::{Vec2, Vec3};

/// Where the player stands, looking north.
pub const STAND: Vec2 = Vec2::new(66.0, 69.6);
/// The crates seen from there: to the right, further north, and how high their rims are.
const CRATES: [(f32, f32, f32); 5] = [(-3.2, 4.6, 0.6), (0.2, 3.8, 0.6), (3.0, 5.4, 0.9), (-1.6, 7.4, 1.0), (1.7, 8.6, 1.3)];
/// Half as wide as a crate, and the lamp's height over its rim.
pub const HALF: f32 = 0.42;
pub const LAMP: f32 = 0.95;
pub const BALL: f32 = 0.07;
pub const SECONDS: f32 = 45.0;
/// So many win the prize.
pub const GOOD: u32 = 8;
pub const RISE: f32 = 1.1;
pub const HANDS: f32 = 1.75;

const G: f32 = 9.81;
/// The rise of the throw: 50 degrees.
const SLOPE: (f32, f32) = (0.766, 0.6428);
const SPEED: (f32, f32) = (4.0, 11.5);
/// Within this of what is right the hands do the rest.
const TOUCH: f32 = 0.35;
const TOUCH_YAW: f32 = 0.07;
const STEP: f32 = 1.0 / 120.0;
/// Seconds until there is another ball in the hand.
const NEXT: f32 = 0.35;

/// The middles of the rims, over the ground there.
pub fn crates() -> [Vec3; 5] {
    CRATES.map(|(x, z, y)| Vec3::new(STAND.x + x, y, STAND.y - z))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    pub at: Vec3,
    pub velocity: Vec3,
    bounced: bool,
    pub time: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Thrown,
    /// Into the one with the lamp.
    In(Vec3),
    /// Into another one.
    Other(Vec3),
    Floor(Vec3),
    Over(u32),
}

#[derive(Clone, Debug)]
pub struct Toss {
    pub lit: usize,
    pub balls: Vec<Ball>,
    pub hits: u32,
    /// It starts with the first throw.
    pub left: f32,
    pub charge: Charge,
    pub over: bool,
    began: bool,
    wait: f32,
    rest: f32,
}

fn hands(yaw: f32) -> Vec3 {
    let at = STAND + ahead(yaw) * 0.35;
    Vec3::new(at.x, HANDS, at.y)
}
/// The speed that falls into a crate from there.
fn needed(from: Vec3, to: Vec3) -> f32 {
    let far = flat(to - from).length();
    let rise = to.y - from.y;
    (G * far * far / (2.0 * SLOPE.1 * SLOPE.1 * (far * SLOPE.0 / SLOPE.1 - rise).max(0.1))).sqrt()
}

impl Toss {
    pub fn new(chance: &mut Chance) -> Toss {
        Toss {
            lit: chance.roll() as usize % CRATES.len(),
            balls: Vec::new(),
            hits: 0,
            left: SECONDS,
            charge: Charge::default(),
            over: false,
            began: false,
            wait: 0.0,
            rest: 0.0,
        }
    }
    /// The way to the lit crate, and the power for it.
    pub fn right(&self) -> (f32, f32) {
        let to = crates()[self.lit];
        let yaw = yaw_of(flat(to) - STAND);
        (yaw, (needed(hands(yaw), to) - SPEED.0) / (SPEED.1 - SPEED.0))
    }
    /// Letting go now goes in, if the aim is right.
    pub fn is_right(&self) -> bool {
        self.charge.on() && (self.charge.power() - self.right().1).abs() * (SPEED.1 - SPEED.0) < TOUCH
    }
    pub fn holds(&self) -> bool {
        self.wait <= 0.0 && !self.over
    }

    fn throw(&mut self, yaw: f32, power: f32) {
        let forgive = |off: f32, touch: f32| if off.abs() < touch { off * 0.1 } else { off };
        let (straight, right) = self.right();
        let yaw = straight + forgive(turn_to(straight, yaw), TOUCH_YAW);
        let speed = SPEED.0 + (SPEED.1 - SPEED.0) * right + forgive((SPEED.1 - SPEED.0) * (power - right), TOUCH);
        let way = ahead(yaw) * SLOPE.1;
        self.balls.push(Ball { at: hands(yaw), velocity: Vec3::new(way.x, SLOPE.0, way.y) * speed, bounced: false, time: 0.0 });
        self.wait = NEXT;
    }

    pub fn step(&mut self, keys: &Keys, ready: bool, dt: f32, chance: &mut Chance, news: &mut Vec<News>) {
        if self.over {
            return;
        }
        self.wait -= dt;
        if self.began {
            self.left = (self.left - dt).max(0.0);
        }
        if ready
            && self.holds()
            && self.left > 0.0
            && let Some(power) = self.charge.step(keys, RISE, dt)
        {
            self.throw(keys.aim, power);
            self.began = true;
            news.push(News::Thrown);
        }
        self.rest += dt;
        while self.rest >= STEP {
            self.rest -= STEP;
            self.fly(chance, news);
        }
        // Those in the air still count.
        if self.left <= 0.0 && self.balls.iter().all(|b| b.bounced) {
            self.over = true;
            self.balls.clear();
            news.push(News::Over(self.hits));
        }
    }

    fn fly(&mut self, chance: &mut Chance, news: &mut Vec<News>) {
        let all = crates();
        let mut hit = false;
        let lit = self.lit;
        self.balls.retain_mut(|b| {
            b.time += STEP;
            b.velocity.y -= G * STEP;
            let was = b.at.y;
            b.at += b.velocity * STEP;
            let over = |c: &Vec3| (b.at.x - c.x).abs() < HALF && (b.at.z - c.z).abs() < HALF;
            if let Some(i) = all.iter().position(|c| was >= c.y && b.at.y < c.y && over(c)) {
                hit |= i == lit;
                news.push(if i == lit { News::In(all[i]) } else { News::Other(all[i]) });
                return false;
            }
            // Off the outside of a crate.
            if let Some(c) = all.iter().find(|c| b.at.y < c.y && over(c)) {
                let off = flat(b.at - *c).normalize_or(Vec2::Y);
                let into = flat(b.velocity).dot(off);
                if into < 0.0 {
                    b.velocity -= Vec3::new(off.x, 0.0, off.y) * into * 1.4;
                }
            }
            if b.at.y < BALL && b.velocity.y < 0.0 {
                b.at.y = BALL;
                b.velocity *= Vec3::new(0.6, -0.5, 0.6);
                if b.velocity.y > 0.5 {
                    news.push(News::Floor(b.at));
                }
                b.bounced = true;
            }
            b.time < 4.0
        });
        if hit {
            self.hits += 1;
            // Never the same one twice.
            self.lit = (lit + 1 + chance.roll() as usize % (CRATES.len() - 1)) % CRATES.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// A whole round with every throw this far beside the right power and way.
    fn round(off: f32, turn: f32) -> Toss {
        let (mut chance, mut news, mut before) = (Chance(7), Vec::new(), false);
        let mut game = Toss::new(&mut chance);
        for _ in 0..60 * 90 {
            if game.over {
                break;
            }
            let (yaw, power) = game.right();
            let main = game.holds() && (!game.charge.on() || game.charge.power() < power + off);
            let keys = Keys { main, main_now: main && !before, aim: yaw + turn, ..Default::default() };
            before = main;
            game.step(&keys, true, DT, &mut chance, &mut news);
        }
        assert!(game.over && news.last() == Some(&News::Over(game.hits)));
        game
    }

    #[test]
    fn right_throws_fall_into_the_lit_crate_and_others_do_not() {
        let good = round(0.0, 0.0).hits;
        assert!(good > GOOD + 4, "{good}");
        assert!(round(0.02, 0.05).hits > GOOD);
        assert_eq!(round(0.0, 0.35).hits, 0);
        let mut chance = Chance(1);
        for lit in 0..CRATES.len() {
            let power = Toss { lit, ..Toss::new(&mut chance) }.right().1;
            assert!((0.1..0.95).contains(&power), "{lit}: {power}");
        }
    }
}
