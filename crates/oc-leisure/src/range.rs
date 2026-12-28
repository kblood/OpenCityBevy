//! The air-gun range: three rounds, at standing boards, at boards that pop up, and at boards that run along a rail.

use crate::Chance;
use glam::Vec3;

/// Where the shooter stands; the boards are north of it. Heights are over the ground.
pub const STAND: Vec3 = Vec3::new(70.0, 0.0, 214.6);
/// The foot of the wall of earth behind the boards.
pub const BACK: f32 = 187.5;
pub const BOARDS: usize = 5;
/// Rings: how far from the middle, and the points.
pub const RINGS: [(f32, u32); 3] = [(0.09, 10), (0.19, 7), (0.31, 4)];
pub const PELLETS: u32 = 8;
/// Points for the small and the big prize.
pub const PRIZES: [(u32, i64); 2] = [(170, 25), (120, 10)];
pub const ROUNDS: [(&str, &str, f32); 3] = [
    ("Standing boards", "Eight pellets, take your time.", 45.0),
    ("Pop-ups", "Each board stays up for a moment only.", 24.0),
    ("Runners", "Aim ahead of them.", 30.0),
];
const PAUSE: f32 = 2.5;
const RELOAD: f32 = 0.55;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    /// Its middle when it stands.
    pub at: Vec3,
    /// 0 lying, 1 standing.
    pub up: f32,
    pub wants_up: bool,
    speed: f32,
    left: f32,
    /// Where the last pellets hit, from its middle.
    pub hole: Option<(f32, f32)>,
}
impl Board {
    fn new(x: f32, z: f32) -> Board {
        Board { at: Vec3::new(x, 1.35, z), up: 1.0, wants_up: true, speed: 0.0, left: 0.0, hole: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Shot,
    Hit(Vec3, u32),
    /// Into the earth.
    Dust(Vec3),
    /// The round that is over, and its points.
    Round(usize, u32),
    Begins(usize),
    Over(u32),
}

#[derive(Clone, Debug)]
pub struct Range {
    pub round: usize,
    pub pellets: u32,
    pub left: f32,
    pub points: [u32; 3],
    pub boards: [Board; BOARDS],
    /// Seconds until the round begins.
    pub pause: f32,
    pub over: bool,
    load: f32,
    next: f32,
    shown: usize,
}
impl Default for Range {
    fn default() -> Self {
        let mut r = Range {
            round: 0,
            pellets: PELLETS,
            left: ROUNDS[0].2,
            points: [0; 3],
            boards: resting(),
            pause: PAUSE,
            over: false,
            load: 0.0,
            next: 0.0,
            shown: BOARDS,
        };
        r.set(0);
        r
    }
}

/// The boards as they stand when nobody shoots.
pub fn resting() -> [Board; BOARDS] {
    std::array::from_fn(|i| Board::new(STAND.x - 5.0 + 2.5 * i as f32, STAND.z - [15.0, 18.0, 13.5, 18.0, 15.0][i]))
}

/// What a pellet meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Met {
    /// Which one, where, and how far from its middle.
    Board(usize, Vec3, f32),
    Earth(Vec3),
    Nothing,
}
pub fn meet(boards: &[Board], eye: Vec3, way: Vec3) -> Met {
    if way.z > -0.1 {
        return Met::Nothing;
    }
    let on = |z: f32| eye + way * ((z - eye.z) / way.z);
    // The nearest board that stands.
    let mut hit: Option<(usize, f32)> = None;
    for (i, b) in boards.iter().enumerate().filter(|b| b.1.up > 0.6) {
        let off = on(b.at.z) - b.at;
        let far = off.x.hypot(off.y);
        if far < RINGS[2].0 && hit.is_none_or(|h| boards[h.0].at.z < b.at.z) {
            hit = Some((i, far));
        }
    }
    let earth = on(BACK);
    match hit {
        Some((i, far)) => Met::Board(i, on(boards[i].at.z), far),
        None if (0.0..4.5).contains(&earth.y) => Met::Earth(earth),
        None => Met::Nothing,
    }
}

impl Range {
    pub fn total(&self) -> u32 {
        self.points.iter().sum()
    }

    fn set(&mut self, round: usize) {
        self.round = round;
        (self.pellets, self.left, self.pause) = (PELLETS, ROUNDS[round].2, PAUSE);
        self.boards = resting();
        (self.next, self.shown) = (0.0, BOARDS);
        for (i, b) in self.boards.iter_mut().enumerate() {
            match round {
                0 => {}
                1 => (b.up, b.wants_up) = (0.0, false),
                // Three run, the far ones faster.
                _ => {
                    b.at.z = STAND.z - 14.0 - i as f32 * 2.0;
                    b.speed = if i % 2 == 0 { 1.5 + 0.5 * i as f32 } else { -1.5 - 0.5 * i as f32 };
                    (b.up, b.wants_up) = if i < 3 { (1.0, true) } else { (0.0, false) };
                }
            }
        }
    }

    /// `fire` is a pull of the trigger, along `way` from `eye`.
    pub fn step(&mut self, fire: bool, eye: Vec3, way: Vec3, dt: f32, chance: &mut Chance, news: &mut Vec<News>) {
        if self.over {
            return;
        }
        self.load = (self.load - dt).max(0.0);
        for b in &mut self.boards {
            let to = if b.wants_up { 1.0 } else { 0.0 };
            b.up += (to - b.up).clamp(-6.0 * dt, 6.0 * dt);
        }
        if self.pause > 0.0 {
            self.pause -= dt;
            if self.pause <= 0.0 {
                news.push(News::Begins(self.round));
            }
            return;
        }
        self.left -= dt;
        match self.round {
            1 => self.pop(dt, chance),
            2 => {
                for b in &mut self.boards {
                    b.at.x += b.speed * dt;
                    if (b.at.x - STAND.x).abs() > 6.5 && (b.at.x - STAND.x) * b.speed > 0.0 {
                        b.speed = -b.speed;
                    }
                }
            }
            _ => {}
        }
        if fire && self.load == 0.0 && self.pellets > 0 {
            self.pellets -= 1;
            self.load = RELOAD;
            news.push(News::Shot);
            self.shoot(eye, way, news);
        }
        if self.left <= 0.0 || self.pellets == 0 && self.load == 0.0 {
            news.push(News::Round(self.round, self.points[self.round]));
            if self.round + 1 == ROUNDS.len() {
                self.over = true;
                news.push(News::Over(self.total()));
            } else {
                self.set(self.round + 1);
            }
        }
    }

    /// One board after the other comes up, never the same twice.
    fn pop(&mut self, dt: f32, chance: &mut Chance) {
        if let Some(b) = self.boards.get_mut(self.shown) {
            b.left -= dt;
            if b.left <= 0.0 {
                b.wants_up = false;
            }
        }
        self.next -= dt;
        if self.next <= 0.0 {
            let step = 1 + (chance.unit() * (BOARDS - 1) as f32) as usize;
            self.shown = (self.shown + step) % BOARDS;
            let b = &mut self.boards[self.shown];
            (b.wants_up, b.left, b.hole) = (true, 1.9, None);
            self.next = 2.3;
        }
    }

    fn shoot(&mut self, eye: Vec3, way: Vec3, news: &mut Vec<News>) {
        let (i, at, far) = match meet(&self.boards, eye, way) {
            Met::Board(i, at, far) => (i, at, far),
            Met::Earth(at) => return news.push(News::Dust(at)),
            Met::Nothing => return,
        };
        let points = RINGS.iter().find(|r| far < r.0).map_or(0, |r| r.1);
        self.points[self.round] += points;
        let b = &mut self.boards[i];
        b.hole = Some((at.x - b.at.x, at.y - b.at.y));
        if self.round == 1 {
            b.wants_up = false;
        }
        news.push(News::Hit(at, points));
    }
}

/// What a round of so many points wins.
pub fn prize(points: u32) -> Option<i64> {
    PRIZES.iter().find(|p| points >= p.0).map(|p| p.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const EYE: Vec3 = Vec3::new(70.4, 1.62, 215.0);

    /// Shoots all three rounds at whatever stands, `off` metres beside its middle.
    fn all(off: f32) -> (Range, Vec<News>) {
        let (mut game, mut chance, mut news) = (Range::default(), Chance(5), Vec::new());
        for _ in 0..60 * 200 {
            if game.over {
                break;
            }
            let aim = game.boards.iter().find(|b| b.up > 0.95 && b.wants_up).map(|b| b.at + Vec3::X * off);
            let way = (aim.unwrap_or(EYE - Vec3::Z) - EYE).normalize();
            game.step(aim.is_some(), EYE, way, DT, &mut chance, &mut news);
        }
        (game, news)
    }

    #[test]
    fn a_steady_hand_gets_every_point_in_three_rounds() {
        let (game, news) = all(0.0);
        assert_eq!(game.points, [80, 80, 80]);
        let begins: Vec<_> = news.iter().filter(|n| matches!(n, News::Begins(_))).collect();
        assert_eq!(begins, [&News::Begins(0), &News::Begins(1), &News::Begins(2)]);
        assert_eq!(news.last(), Some(&News::Over(240)));
        assert_eq!(news.iter().filter(|n| **n == News::Shot).count() as u32, 3 * PELLETS);
    }

    #[test]
    fn rings_count_and_a_round_ends_without_a_shot() {
        assert_eq!(all(0.25).0.points[0], 4 * PELLETS);
        let (game, news) = all(0.6);
        assert_eq!(game.points[0], 0);
        assert!(news.iter().any(|n| matches!(n, News::Dust(_))));
        assert_eq!((prize(119), prize(120), prize(240)), (None, Some(10), Some(25)));
        let (mut game, mut chance, mut news) = (Range::default(), Chance(5), Vec::new());
        for _ in 0..60 * 120 {
            game.step(false, EYE, -Vec3::Z, DT, &mut chance, &mut news);
        }
        assert!(game.over && game.total() == 0);
    }
}
