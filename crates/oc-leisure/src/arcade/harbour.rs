//! HARBOUR RUN: a small boat against the clock, up a harbour that is full of rocks and ferries. Each gate of a red and a green buoy gives
//! a little more time.

use super::{Cabinet, HIGH, LIVES, News, Screen, WIDE, hash};
use crate::Chance;
use glam::Vec2;

pub const GOOD: u32 = 250;
/// Seconds to begin with, the most one can have, what a gate gives and what a missed one costs.
const TIME: f32 = 30.0;
const MOST: f32 = 36.0;
const GIVES: f32 = 2.6;
const COSTS: f32 = 2.0;
/// Dots a second, with and without the button.
const SLOW: f32 = 34.0;
const FAST: f32 = 66.0;
/// Where the boat is on the screen, and half its width.
const ROW: f32 = 98.0;
const HALF: f32 = 3.0;
/// The quays on both sides.
const QUAY: f32 = 12.0;
/// Dots between two gates.
const APART: f32 = 62.0;
/// Seconds one is safe after a knock.
const SAFE: f32 = 1.6;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Half its opening.
    Gate(f32),
    Rock,
    /// It crosses with so many dots a second.
    Ferry(f32),
}
#[derive(Clone, Copy, Debug)]
struct Thing {
    /// From the left, and along the way.
    at: Vec2,
    kind: Kind,
    /// A gate that was passed: through it or beside it.
    done: Option<bool>,
}

pub struct Harbour {
    x: f32,
    side: f32,
    speed: f32,
    run: f32,
    left: f32,
    things: Vec<Thing>,
    next: f32,
    last: f32,
    gates: u32,
    /// Gates one after another.
    row: u32,
    score: u32,
    lives: u8,
    level: u32,
    safe: f32,
    time: f32,
    over: bool,
    chance: Chance,
}
impl Harbour {
    pub fn new(seed: u64) -> Harbour {
        Harbour {
            x: 80.0,
            side: 0.0,
            speed: SLOW,
            run: 0.0,
            left: TIME,
            things: Vec::with_capacity(16),
            next: 70.0,
            last: 80.0,
            gates: 0,
            row: 0,
            score: 0,
            lives: LIVES,
            level: 1,
            safe: 0.0,
            time: 0.0,
            over: false,
            chance: Chance(seed),
        }
    }

    /// The next gate, and something in the way before the one after it.
    fn lay(&mut self) {
        let half = (17.0 - 1.2 * self.level as f32).max(9.0);
        let (low, high) = (QUAY + half + 3.0, WIDE as f32 - QUAY - half - 3.0);
        let x = (self.last + self.chance.between(-46.0, 46.0)).clamp(low, high);
        self.things.push(Thing { at: Vec2::new(x, self.next), kind: Kind::Gate(half), done: None });
        let half_way = self.next + APART * 0.5;
        if self.level > 1 && self.chance.unit() < 0.12 * self.level as f32 {
            let way = if self.chance.unit() < 0.5 { 1.0 } else { -1.0 };
            let from = if way > 0.0 { QUAY + 8.0 } else { WIDE as f32 - QUAY - 8.0 };
            self.things.push(Thing { at: Vec2::new(from, half_way), kind: Kind::Ferry(way * 16.0), done: None });
        } else {
            for _ in 0..1 + self.level.min(4) / 2 {
                let x = self.chance.between(QUAY + 6.0, WIDE as f32 - QUAY - 6.0);
                let at = Vec2::new(x, half_way + self.chance.between(-9.0, 9.0));
                self.things.push(Thing { at, kind: Kind::Rock, done: None });
            }
        }
        self.last = x;
        self.next += APART;
    }

    fn knock(&mut self, news: &mut Vec<News>) {
        (self.lives, self.safe, self.speed, self.row) = (self.lives.saturating_sub(1), SAFE, 10.0, 0);
        news.push(News::Crash);
    }
}

impl Cabinet for Harbour {
    fn step(&mut self, stick: Vec2, main: bool, dt: f32, news: &mut Vec<News>) {
        self.time += dt;
        if self.over {
            return;
        }
        (self.left, self.safe) = (self.left - dt, (self.safe - dt).max(0.0));
        let goal = if main { FAST } else { SLOW } + 3.0 * self.level as f32;
        self.speed += (goal - self.speed) * (2.2 * dt).min(1.0);
        self.side += (stick.x.clamp(-1.0, 1.0) * 84.0 - self.side) * (6.0 * dt).min(1.0);
        self.x += self.side * dt;
        self.run += self.speed * dt;
        let (low, high) = (QUAY + HALF, WIDE as f32 - QUAY - HALF);
        if self.x < low || self.x > high {
            (self.x, self.side) = (self.x.clamp(low, high), 0.0);
            // Along the quay it only scrapes.
            self.speed = self.speed.min(SLOW * 0.6);
        }
        while self.next < self.run + HIGH as f32 + 20.0 {
            self.lay();
        }
        let mut hit = false;
        let mut things = std::mem::take(&mut self.things);
        for t in &mut things {
            let off = Vec2::new(t.at.x - self.x, t.at.y - self.run);
            match &mut t.kind {
                Kind::Gate(half) => {
                    let beside = off.x.abs();
                    if t.done.is_none() && off.y <= 0.0 {
                        let through = beside < *half;
                        t.done = Some(through);
                        if through {
                            (self.gates, self.row) = (self.gates + 1, self.row + 1);
                            let points = 10 + 2 * self.row.min(5) + self.level;
                            self.score += points;
                            self.left = (self.left + (GIVES - 0.12 * self.level as f32).max(1.2)).min(MOST);
                            news.push(News::Good(points));
                            let level = 1 + self.gates / 6;
                            if level > self.level {
                                self.level = level;
                                news.push(News::Level(level));
                            }
                        } else {
                            self.row = 0;
                            self.left -= COSTS;
                            news.push(News::Bad);
                        }
                    }
                }
                Kind::Rock => hit |= off.x.abs() < HALF + 4.0 && off.y.abs() < 6.0,
                Kind::Ferry(way) => {
                    // It waits until it is seen, and turns back at the quays.
                    if off.y < HIGH as f32 {
                        t.at.x += *way * dt;
                    }
                    if t.at.x < QUAY + 8.0 || t.at.x > WIDE as f32 - QUAY - 8.0 {
                        *way = -*way;
                        t.at.x = t.at.x.clamp(QUAY + 8.0, WIDE as f32 - QUAY - 8.0);
                    }
                    hit |= off.x.abs() < HALF + 9.0 && off.y.abs() < 7.0;
                }
            }
        }
        things.retain(|t| t.at.y > self.run - 30.0);
        self.things = things;
        if hit && self.safe == 0.0 {
            self.knock(news);
        }
        if self.lives == 0 || self.left <= 0.0 {
            (self.over, self.left) = (true, self.left.max(0.0));
            news.push(News::Over(self.score));
        }
    }

    fn draw(&self, best: u32) -> Vec<u8> {
        let mut c = Screen::default();
        let run = self.run as i32;
        for y in 0..HIGH as i32 {
            // Down the screen is back along the way.
            let along = run + ROW as i32 - y;
            for x in 0..WIDE as i32 {
                let quay = x < QUAY as i32 || x >= WIDE as i32 - QUAY as i32;
                let edge = x == QUAY as i32 - 1 || x == WIDE as i32 - QUAY as i32;
                let ink = match quay {
                    true if edge => [150, 132, 104],
                    true if along.rem_euclid(14) == 0 => [70, 68, 74],
                    true => [96, 92, 96],
                    false if hash(x / 4, along).is_multiple_of(41) => [74, 134, 168],
                    false => [26, 78, 118],
                };
                c.dot(x, y, ink);
            }
            if along.rem_euclid(48) < 10 {
                c.rect(2, y, 6, 1, [168, 74, 52]);
                c.rect(WIDE as i32 - 8, y, 6, 1, [70, 112, 74]);
            }
        }
        let row = |along: f32| (ROW - (along - self.run)) as i32;
        for t in &self.things {
            let (x, y) = (t.at.x as i32, row(t.at.y));
            match t.kind {
                Kind::Gate(half) => {
                    let h = half as i32;
                    let lit = |own: [u8; 3]| match t.done {
                        Some(true) => [244, 240, 200],
                        Some(false) => [70, 70, 76],
                        None => own,
                    };
                    for (side, own) in [(-1, [226, 56, 44]), (1, [60, 200, 90])] {
                        let bx = x + side * h;
                        c.rect(bx - 2, y - 1, 4, 3, lit(own));
                        c.rect(bx - 1, y - 4, 2, 3, lit(own));
                    }
                    if t.done.is_none() {
                        for k in (-h + 4..h - 3).step_by(4) {
                            c.dot(x + k, y, [150, 190, 210]);
                        }
                    }
                }
                Kind::Rock => {
                    c.rect(x - 5, y - 2, 10, 5, [186, 214, 224]);
                    c.rect(x - 4, y - 3, 8, 5, [92, 86, 84]);
                    c.rect(x - 2, y - 4, 4, 3, [128, 120, 114]);
                }
                Kind::Ferry(way) => {
                    c.rect(x - 10, y - 4, 20, 8, [232, 230, 222]);
                    c.rect(x - 10, y + 2, 20, 2, [190, 62, 50]);
                    c.rect(x - 5, y - 3, 9, 4, [90, 118, 140]);
                    c.rect(if way > 0.0 { x + 10 } else { x - 12 }, y - 2, 2, 4, [232, 230, 222]);
                }
            }
        }
        if self.safe == 0.0 || (self.time * 12.0) as i32 % 2 == 0 {
            let (x, y) = (self.x as i32, ROW as i32);
            let long = (self.speed / 8.0) as i32;
            c.rect(x - 1, y + 7, 2, long, [206, 226, 234]);
            for k in 0..long {
                c.dot(x - 2 - k / 2, y + 6 + k, [160, 200, 216]);
                c.dot(x + 1 + k / 2, y + 6 + k, [160, 200, 216]);
            }
            let lean = (self.side / 40.0) as i32;
            c.rect(x - 3, y - 2, 6, 9, [244, 196, 60]);
            c.rect(x - 2 + lean, y - 5, 4, 3, [244, 196, 60]);
            c.rect(x - 1 + lean, y - 7, 2, 2, [244, 196, 60]);
            c.rect(x - 2, y + 1, 4, 3, [70, 52, 40]);
        }
        c.top(self.score, best, self.level, self.lives);
        c.foot("TIME", self.left / MOST, "HARBOUR RUN");
        if self.over {
            c.end(if self.lives == 0 { "SHE IS SUNK" } else { "TIME IS UP" }, self.score, best);
        } else if self.time < 4.0 {
            c.middle(40, "BETWEEN THE BUOYS", [244, 240, 226]);
        }
        c.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Steers for the next gate, and round what lies before it.
    fn skipper(g: &Harbour) -> f32 {
        let gate = g.things.iter().find(|t| matches!(t.kind, Kind::Gate(_)) && t.done.is_none()).map_or(80.0, |t| t.at.x);
        let near = g.things.iter().filter(|t| !matches!(t.kind, Kind::Gate(_)));
        let near = near.filter(|t| (-4.0..34.0).contains(&(t.at.y - g.run)) && (t.at.x - g.x).abs() < 17.0).next();
        let to = near.map_or(gate, |t| if g.x < t.at.x && t.at.x > 40.0 || t.at.x > 120.0 { t.at.x - 22.0 } else { t.at.x + 22.0 });
        ((to - g.x) * 0.2).clamp(-1.0, 1.0)
    }

    #[test]
    fn a_good_skipper_wins_the_prize_and_an_idle_one_does_not() {
        let mut won = 0;
        for seed in 0..12 {
            let (mut game, mut news) = (Harbour::new(seed), Vec::new());
            while !game.over && game.time < 300.0 {
                let way = skipper(&game);
                game.step(Vec2::X * way, false, 1.0 / 30.0, &mut news);
            }
            won += u32::from(game.score >= GOOD);
            let (mut idle, mut news) = (Harbour::new(seed), Vec::new());
            while !idle.over {
                idle.step(Vec2::ZERO, false, 1.0 / 30.0, &mut news);
            }
            assert!(idle.time < TIME + 25.0 && idle.score < GOOD, "{} points in {} s", idle.score, idle.time);
        }
        assert!((6..=12).contains(&won), "{won} of 12");
    }

    #[test]
    fn a_rock_costs_a_life_once_and_a_missed_gate_time() {
        let (mut game, mut news) = (Harbour::new(3), Vec::new());
        game.next = 1e6;
        game.things = vec![
            Thing { at: Vec2::new(80.0, 30.0), kind: Kind::Rock, done: None },
            Thing { at: Vec2::new(30.0, 80.0), kind: Kind::Gate(12.0), done: None },
        ];
        let left = game.left;
        for _ in 0..30 * 5 {
            game.step(Vec2::ZERO, true, 1.0 / 30.0, &mut news);
        }
        assert_eq!(news, [News::Crash, News::Bad]);
        assert!(game.lives == LIVES - 1 && (left - game.left - 5.0 - COSTS).abs() < 0.05);
    }
}
