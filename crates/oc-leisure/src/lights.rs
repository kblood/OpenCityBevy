//! Follow the lights, at the air-gun range: lamps over the boards light one after the other, and the boards are to be hit in the same
//! order.

use crate::{
    Chance,
    range::{BOARDS, Board, Met, meet, resting},
};
use glam::Vec3;

/// Where one stands for it, beside the shooter of the range.
pub const STAND: Vec3 = Vec3::new(67.0, 0.0, crate::range::STAND.z);
/// How many lamps light in each round.
pub const ROUNDS: [usize; 4] = [3, 4, 5, 6];
/// Every board of every round.
pub const ALL: u32 = 18;
pub const PRIZE: i64 = 15;
const PAUSE: f32 = 1.6;
/// Seconds a lamp is lit, and dark before the next.
const LIT: f32 = 0.6;
const DARK: f32 = 0.25;
const RELOAD: f32 = 0.45;
/// Seconds to shoot in, and more for each lamp.
const TIME: (f32, f32) = (4.0, 2.2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamp {
    Off,
    /// Remember this one.
    On,
    Right,
    Wrong,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// A lamp lights: how many before it.
    Lit(usize),
    /// Now it is the shooter's turn.
    Go,
    Shot,
    /// The right board.
    Hit(Vec3),
    Wrong(Vec3),
    /// Into the earth.
    Dust(Vec3),
    /// A round is through.
    Round(usize),
    /// Boards hit in all.
    Over(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    /// Seconds since the round began, less the pause.
    Show(f32),
    /// Seconds left.
    Shoot(f32),
}

#[derive(Clone, Debug)]
pub struct Lights {
    pub round: usize,
    pub order: Vec<usize>,
    /// How many of them are hit.
    pub hit: usize,
    pub total: u32,
    pub boards: [Board; BOARDS],
    pub over: bool,
    part: Part,
    load: f32,
    /// The board of the last hit, whether it was right, and the seconds that its lamp still says so.
    last: Option<(usize, bool, f32)>,
}

impl Lights {
    pub fn new(chance: &mut Chance) -> Lights {
        let part = Part::Show(-PAUSE);
        let mut game =
            Lights { round: 0, order: Vec::new(), hit: 0, total: 0, boards: resting(), over: false, part, load: 0.0, last: None };
        game.set(0, chance);
        game
    }
    fn set(&mut self, round: usize, chance: &mut Chance) {
        (self.round, self.hit, self.part) = (round, 0, Part::Show(-PAUSE));
        self.order.clear();
        for _ in 0..ROUNDS[round] {
            // Never the same twice in a row, or one could not tell.
            let step = 1 + (chance.unit() * (BOARDS - 1) as f32) as usize;
            let next = self.order.last().map_or((chance.unit() * BOARDS as f32) as usize, |last| last + step);
            self.order.push(next % BOARDS);
        }
    }
    /// The part of the time that is left, once one may shoot.
    pub fn left(&self) -> Option<f32> {
        match self.part {
            Part::Shoot(left) if !self.over => Some(left / (TIME.0 + TIME.1 * self.order.len() as f32)),
            _ => None,
        }
    }
    pub fn lamps(&self) -> [Lamp; BOARDS] {
        let mut lamps = [Lamp::Off; BOARDS];
        if let Part::Show(since) = self.part
            && since >= 0.0
            && since % (LIT + DARK) < LIT
            && let Some(i) = self.order.get((since / (LIT + DARK)) as usize)
        {
            lamps[*i] = Lamp::On;
        }
        if let Some((i, right, _)) = self.last {
            lamps[i] = if right { Lamp::Right } else { Lamp::Wrong };
        }
        lamps
    }

    /// `fire` is a pull of the trigger, along `way` from `eye`.
    pub fn step(&mut self, fire: bool, eye: Vec3, way: Vec3, dt: f32, chance: &mut Chance, news: &mut Vec<News>) {
        if let Some(last) = &mut self.last {
            last.2 -= dt;
            // What was wrong stays to be seen.
            if last.2 <= 0.0 && !self.over {
                self.last = None;
            }
        }
        if self.over {
            return;
        }
        self.load = (self.load - dt).max(0.0);
        match &mut self.part {
            Part::Show(since) => {
                let was = (*since / (LIT + DARK)).floor();
                *since += dt;
                let now = (*since / (LIT + DARK)).floor();
                if now > was && now >= 0.0 {
                    if now as usize == self.order.len() {
                        self.part = Part::Shoot(TIME.0 + TIME.1 * self.order.len() as f32);
                        news.push(News::Go);
                    } else {
                        news.push(News::Lit(now as usize));
                    }
                }
                return;
            }
            Part::Shoot(left) => {
                *left -= dt;
                if *left <= 0.0 {
                    self.end(news);
                    return;
                }
            }
        }
        if !fire || self.load > 0.0 {
            return;
        }
        self.load = RELOAD;
        news.push(News::Shot);
        match meet(&self.boards, eye, way) {
            Met::Board(i, at, _) => {
                self.boards[i].hole = Some((at.x - self.boards[i].at.x, at.y - self.boards[i].at.y));
                let right = self.order[self.hit] == i;
                self.last = Some((i, right, 0.5));
                if !right {
                    news.push(News::Wrong(at));
                    self.end(news);
                    return;
                }
                news.push(News::Hit(at));
                self.hit += 1;
                self.total += 1;
                if self.hit < self.order.len() {
                    return;
                }
                news.push(News::Round(self.round));
                if self.round + 1 == ROUNDS.len() {
                    self.end(news);
                } else {
                    self.set(self.round + 1, chance);
                }
            }
            Met::Earth(at) => news.push(News::Dust(at)),
            Met::Nothing => {}
        }
    }
    fn end(&mut self, news: &mut Vec<News>) {
        self.over = true;
        news.push(News::Over(self.total));
    }
}

/// What so many boards win: something for all of them only.
pub fn prize(total: u32) -> Option<i64> {
    (total >= ALL).then_some(PRIZE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const EYE: Vec3 = Vec3::new(67.4, 1.62, 215.0);

    /// Somebody who watches the lamps and hits what `picks` makes of the order.
    fn all(seed: u64, picks: fn(&[usize], usize) -> Option<usize>) -> (Lights, Vec<News>) {
        let mut chance = Chance(seed);
        let (mut game, mut news, mut seen) = (Lights::new(&mut chance), Vec::new(), Vec::new());
        for _ in 0..60 * 200 {
            if game.over {
                break;
            }
            let n = news.len();
            let aim = game.left().and_then(|_| picks(&seen, game.hit)).map(|i| game.boards[i].at);
            let way = (aim.unwrap_or(EYE - Vec3::Z) - EYE).normalize();
            let round = game.round;
            game.step(aim.is_some(), EYE, way, DT, &mut chance, &mut news);
            if game.round != round {
                seen.clear();
            }
            if news[n..].iter().any(|n| matches!(n, News::Lit(_))) {
                seen.push(game.lamps().iter().position(|l| *l == Lamp::On).expect("one is lit"));
            }
        }
        (game, news)
    }

    #[test]
    fn whoever_remembers_the_lamps_hits_every_board() {
        assert_eq!(ROUNDS.iter().sum::<usize>() as u32, ALL);
        for seed in 1..20 {
            let (game, news) = all(seed, |seen, hit| seen.get(hit).copied());
            assert_eq!((game.total, news.last()), (ALL, Some(&News::Over(ALL))));
            assert!(game.order.windows(2).all(|w| w[0] != w[1]));
            assert_eq!(news.iter().filter(|n| matches!(n, News::Round(_))).count(), ROUNDS.len());
        }
        assert_eq!((prize(ALL), prize(ALL - 1)), (Some(PRIZE), None));
    }

    #[test]
    fn a_wrong_board_or_no_shot_ends_it() {
        let (game, news) = all(3, |seen, hit| if hit == 0 { Some(seen[0]) } else { Some((seen[1] + 1) % BOARDS) });
        assert_eq!((game.total, game.over), (1, true));
        assert!(news.iter().any(|n| matches!(n, News::Wrong(_))) && game.lamps().contains(&Lamp::Wrong));
        let (game, news) = all(3, |_, _| None);
        assert_eq!((game.total, news.last()), (0, Some(&News::Over(0))));
        assert!(!news.contains(&News::Shot));
    }
}
