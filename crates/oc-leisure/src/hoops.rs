//! Basketball shots: ten balls from five spots. Hold the key and let go while the bar is green.

use crate::{Charge, Keys, ahead, flat, turn_to, yaw_of};
use glam::{Vec2, Vec3};

/// The middle of the rim; its height is over the court.
pub const RIM: Vec3 = Vec3::new(112.0, 3.05, 38.2);
pub const RIM_RADIUS: f32 = 0.23;
pub const BALL: f32 = 0.12;
/// The board's face, north of the rim, and its half width and lower and upper edge.
pub const BOARD_Z: f32 = RIM.z - 0.4;
pub const BOARD: (f32, f32, f32) = (0.9, 2.9, 3.95);
/// Beyond this a basket counts three.
pub const ARC: f32 = 6.25;
/// Where the ball leaves the hands.
pub const HANDS: f32 = 2.15;

pub const SPOTS: [Vec2; 5] =
    [Vec2::new(112.0, 42.6), Vec2::new(108.2, 40.6), Vec2::new(115.8, 40.6), Vec2::new(107.6, 43.4), Vec2::new(112.0, 45.6)];
pub const EACH: usize = 2;
pub const BALLS: usize = SPOTS.len() * EACH;
/// This many points win the prize.
pub const GOOD: u32 = 14;

pub const RISE: f32 = 1.5;
const G: f32 = 9.81;
/// The rise of the throw: 52 degrees.
const SLOPE: (f32, f32) = (0.788, 0.6157);
const SPEED: (f32, f32) = (4.5, 11.5);
/// Within this of the right speed the hands do the rest.
pub const TOUCH: f32 = 0.28;
const TOUCH_YAW: f32 = 0.045;
const STEP: f32 = 1.0 / 240.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub at: Vec3,
    pub velocity: Vec3,
    pub time: f32,
    pub made: bool,
    /// It went in without touching anything.
    pub clean: bool,
    bounces: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Thrown,
    /// Rim or board.
    Knock(Vec3),
    Floor(Vec3),
    /// Points, and whether nothing but net was touched.
    Basket(u32, bool),
    Missed,
    /// On to the next spot.
    Spot(Vec2),
    Over(u32),
}

#[derive(Clone, Debug, Default)]
pub struct Hoops {
    pub charge: Charge,
    pub shot: Option<Shot>,
    pub thrown: usize,
    pub points: u32,
    pub over: bool,
    rest: f32,
}

/// Where the ball starts for somebody whose feet are at a place on the court.
pub fn hands(spot: Vec2, yaw: f32) -> Vec3 {
    let at = spot + ahead(yaw) * 0.3;
    Vec3::new(at.x, HANDS, at.y)
}
/// The speed that goes in from there.
pub fn needed(from: Vec3) -> f32 {
    let far = flat(RIM - from).length();
    let rise = RIM.y - from.y;
    (G * far * far / (2.0 * SLOPE.1 * SLOPE.1 * (far * SLOPE.0 / SLOPE.1 - rise).max(0.1))).sqrt()
}
pub fn speed_of(power: f32) -> f32 {
    SPEED.0 + (SPEED.1 - SPEED.0) * power
}
pub fn power_of(speed: f32) -> f32 {
    (speed - SPEED.0) / (SPEED.1 - SPEED.0)
}

impl Hoops {
    pub fn spot(&self) -> Vec2 {
        SPOTS[(self.thrown / EACH).min(SPOTS.len() - 1)]
    }
    pub fn worth(&self) -> u32 {
        if self.spot().distance(flat(RIM)) > ARC { 3 } else { 2 }
    }
    /// Letting go now goes in, if the aim is right.
    pub fn is_right(&self) -> bool {
        let yaw = yaw_of(flat(RIM) - self.spot());
        self.charge.on() && (speed_of(self.charge.power()) - needed(hands(self.spot(), yaw))).abs() < TOUCH
    }

    fn throw(&mut self, yaw: f32, power: f32) {
        let spot = self.spot();
        let straight = yaw_of(flat(RIM) - spot);
        // A near miss of the hands is mostly forgiven; a bad one is not.
        let forgive = |off: f32, touch: f32, left: f32| if off.abs() < touch { off * left } else { off };
        let yaw = straight + forgive(turn_to(straight, yaw), TOUCH_YAW, 0.2);
        let from = hands(spot, yaw);
        let right = needed(from);
        let speed = right + forgive(speed_of(power) - right, TOUCH, 0.05);
        let way = ahead(yaw) * SLOPE.1;
        let velocity = Vec3::new(way.x, SLOPE.0, way.y) * speed;
        self.shot = Some(Shot { at: from, velocity, time: 0.0, made: false, clean: true, bounces: 0 });
        self.rest = 0.0;
    }

    pub fn step(&mut self, keys: &Keys, ready: bool, dt: f32, news: &mut Vec<News>) {
        if self.over {
            return;
        }
        let worth = self.worth();
        let Some(shot) = &mut self.shot else {
            if ready && let Some(power) = self.charge.step(keys, RISE, dt) {
                self.throw(keys.aim, power);
                news.push(News::Thrown);
            }
            return;
        };
        self.rest += dt;
        while self.rest >= STEP {
            self.rest -= STEP;
            let was = shot.made;
            shot.fly(news);
            if shot.made && !was {
                self.points += worth;
                news.push(News::Basket(worth, shot.clean));
            }
        }
        if shot.time > 4.0 || shot.bounces >= 2 || shot.made && shot.bounces >= 1 {
            if !shot.made {
                news.push(News::Missed);
            }
            self.shot = None;
            let spot = self.spot();
            self.thrown += 1;
            if self.thrown == BALLS {
                self.over = true;
                news.push(News::Over(self.points));
            } else if self.spot() != spot {
                news.push(News::Spot(self.spot()));
            }
        }
    }
}

impl Shot {
    fn bounce(&mut self, normal: Vec3, keep: f32) -> bool {
        let into = self.velocity.dot(normal);
        if into >= 0.0 {
            return false;
        }
        self.velocity -= normal * into * (1.0 + keep);
        into < -0.6
    }
    fn fly(&mut self, news: &mut Vec<News>) {
        self.time += STEP;
        self.velocity.y -= G * STEP;
        let before = self.at;
        self.at += self.velocity * STEP;

        // The rim is a thin ring: the nearest point of it pushes the ball away.
        let out = flat(self.at - RIM);
        let edge = out.normalize_or(Vec2::X) * RIM_RADIUS;
        let near = RIM + Vec3::new(edge.x, 0.0, edge.y);
        let off = self.at - near;
        if off.length() < BALL && self.bounce(off.normalize_or(Vec3::Y), 0.55) {
            self.clean = false;
            news.push(News::Knock(self.at));
        }
        let (half, low, high) = BOARD;
        if (self.at.x - RIM.x).abs() < half + BALL && self.at.y > low - BALL && self.at.y < high + BALL {
            let gap = self.at.z - BOARD_Z;
            if gap.abs() < BALL && self.bounce(Vec3::Z * if before.z >= BOARD_Z { 1.0 } else { -1.0 }, 0.6) {
                self.clean = false;
                news.push(News::Knock(self.at));
            }
        }
        if before.y >= RIM.y && self.at.y < RIM.y && out.length() < RIM_RADIUS {
            self.made = true;
            // The net takes its way sideways.
            self.velocity *= Vec3::new(0.25, 0.6, 0.25);
        }
        if self.at.y < BALL && self.velocity.y < 0.0 {
            self.at.y = BALL;
            self.velocity.y *= -0.68;
            self.bounces += 1;
            news.push(News::Floor(self.at));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Throws all balls, `off` metres a second beside the right speed and `turn` beside the right way.
    fn round(off: f32, turn: f32) -> (Hoops, Vec<News>) {
        let (mut game, mut news) = (Hoops::default(), Vec::new());
        let mut before = false;
        for _ in 0..60 * 120 {
            if game.over {
                break;
            }
            let yaw = yaw_of(flat(RIM) - game.spot());
            let want = power_of(needed(hands(game.spot(), yaw)) + off);
            let main = game.shot.is_none() && (!game.charge.on() || game.charge.power() < want);
            let keys = Keys { main, main_now: main && !before, aim: yaw + turn, ..Default::default() };
            before = main;
            game.step(&keys, true, DT, &mut news);
        }
        (game, news)
    }

    #[test]
    fn a_ball_let_go_in_the_green_goes_in_from_every_spot() {
        let (game, news) = round(0.0, 0.0);
        assert!(game.over, "{} balls", game.thrown);
        assert_eq!(game.points, 2 * (2 + 2 + 2) + 2 * (3 + 3), "{news:?}");
        assert_eq!(news.iter().filter(|n| matches!(n, News::Spot(_))).count(), SPOTS.len() - 1);
        assert_eq!(news.last(), Some(&News::Over(game.points)));
        // At the early and the late edge of the green as well.
        assert_eq!((round(-0.27, 0.04).0.points, round(0.19, -0.04).0.points), (game.points, game.points));
    }

    #[test]
    fn too_short_or_beside_misses_and_the_bar_reaches_every_spot() {
        assert_eq!(round(-1.3, 0.0).0.points, 0);
        assert_eq!(round(0.0, 0.3).0.points, 0);
        for spot in SPOTS {
            let yaw = yaw_of(flat(RIM) - spot);
            let power = power_of(needed(hands(spot, yaw)));
            assert!((0.25..0.9).contains(&power), "{spot} needs {power}");
        }
    }
}
