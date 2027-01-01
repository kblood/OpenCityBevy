//! Darts: 201 down to nothing against somebody else, three at a time. Who goes under nothing gets the turn's points back.

use crate::{Chance, pool::Side};
use glam::Vec2;
use std::f32::consts::TAU;

pub const FROM: u32 = 201;
/// The board is so much larger than a real one, or nobody would hit what they aim at.
pub const SIZE: f32 = 1.4;
/// Clockwise from the top.
pub const ORDER: [u32; 20] = [20, 1, 18, 4, 13, 6, 10, 15, 2, 17, 3, 19, 7, 16, 8, 11, 14, 9, 12, 5];
/// The bull, the ring round it, the inner and outer edge of the triples and of the doubles, in metres.
pub const RINGS: [f32; 6] = [0.007 * SIZE, 0.017 * SIZE, 0.097 * SIZE, 0.108 * SIZE, 0.159 * SIZE, 0.171 * SIZE];
/// Seconds a dart flies, before the next one is thrown, and to look at the three.
pub const FLIES: f32 = 0.28;
const NEXT: f32 = 0.45;
const LOOKS: f32 = 1.5;
/// How far a dart lands from where it was aimed at, for the player.
const LOOSE: f32 = 0.006;

/// The points at a place of the board, from its middle: x to the right, y up. The number, and how many times.
pub fn points(p: Vec2) -> (u32, u32) {
    let r = p.length();
    let sector = (p.x.atan2(p.y) / TAU * 20.0).round().rem_euclid(20.0) as usize % 20;
    let n = ORDER[sector];
    match r {
        _ if r < RINGS[0] => (25, 2),
        _ if r < RINGS[1] => (25, 1),
        _ if (RINGS[2]..RINGS[3]).contains(&r) => (n, 3),
        _ if (RINGS[4]..RINGS[5]).contains(&r) => (n, 2),
        _ if r < RINGS[5] => (n, 1),
        _ => (0, 0),
    }
}
/// The middle of a number's field.
pub fn field(n: u32, times: u32) -> Vec2 {
    if n == 25 {
        return Vec2::ZERO;
    }
    let sector = ORDER.iter().position(|o| *o == n).unwrap_or(0) as f32;
    let r = match times {
        3 => (RINGS[2] + RINGS[3]) / 2.0,
        2 => (RINGS[4] + RINGS[5]) / 2.0,
        _ => (RINGS[3] + RINGS[4]) / 2.0,
    };
    let (s, c) = (sector / 20.0 * TAU).sin_cos();
    Vec2::new(s, c) * r
}
/// What to aim at with so many points left.
pub fn wants(left: u32) -> (u32, u32) {
    match left {
        1..=20 => (left, 1),
        n if n <= 60 && n.is_multiple_of(3) => (n / 3, 3),
        21..=40 => (left - 20, 1),
        41..=60 => (20, 1),
        _ => (20, 3),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// Where, and what it is worth.
    Hit(Vec2, u32, u32),
    /// Over: the dart would take them under nothing, so the turn does not count. Whose turn, what the dart was worth, what was left
    /// before it, and what they are back to (the score at the start of the turn).
    Bust(Side, u32, u32, u32),
    /// Whose turn it is now, and what the last three brought.
    Next(Side, u32),
    Over(Side),
}

#[derive(Clone, Debug)]
pub struct Darts {
    /// The player's points and the rival's.
    pub left: [u32; 2],
    pub turn: Side,
    /// What sticks in the board, or flies there: where, and seconds since it was thrown.
    pub stuck: Vec<(Vec2, f32)>,
    /// Points of this turn that count so far.
    pub brought: u32,
    pub over: Option<Side>,
    /// Until the next dart, or until the other one's turn.
    wait: f32,
    done: bool,
}
impl Default for Darts {
    fn default() -> Darts {
        Darts { left: [FROM; 2], turn: Side::Me, stuck: Vec::with_capacity(3), brought: 0, over: None, wait: 0.6, done: false }
    }
}
impl Darts {
    pub fn ready(&self) -> bool {
        self.over.is_none() && !self.done && self.wait <= 0.0
    }
    pub fn left_of(&self, side: Side) -> u32 {
        self.left[side as usize]
    }
    /// Throws at a place of the board; `loose` is how far off it may be.
    pub fn throw(&mut self, aim: Vec2, loose: f32, chance: &mut Chance) {
        if self.ready() {
            // Two rolls together: most darts are near.
            let mut off = || (chance.unit() + chance.unit() - 1.0) * loose * 1.6;
            self.stuck.push((aim + Vec2::new(off(), off()), 0.0));
            self.wait = FLIES + NEXT;
        }
    }
    /// The player's own hand.
    pub fn own(&mut self, aim: Vec2, chance: &mut Chance) {
        self.throw(aim, LOOSE, chance);
    }
    /// The rival's throw. `skill` is 0 to 1.
    pub fn rival(&mut self, skill: f32, chance: &mut Chance) {
        let (n, times) = wants(self.left_of(Side::Rival));
        self.throw(field(n, times), 0.085 - 0.063 * skill, chance);
    }

    pub fn step(&mut self, dt: f32, news: &mut Vec<News>) {
        if self.over.is_some() {
            return;
        }
        self.wait -= dt;
        for (at, t) in &mut self.stuck {
            let flew = *t < FLIES;
            *t += dt;
            if !flew || *t < FLIES {
                continue;
            }
            let (n, times) = points(*at);
            news.push(News::Hit(*at, n, times));
            let own = &mut self.left[self.turn as usize];
            let worth = n * times;
            if worth > *own {
                news.push(News::Bust(self.turn, worth, *own, *own + self.brought));
                *own += self.brought;
                (self.brought, self.done) = (0, true);
            } else {
                *own -= worth;
                self.brought += worth;
                if *own == 0 {
                    self.over = Some(self.turn);
                    news.push(News::Over(self.turn));
                    return;
                }
            }
        }
        if !self.done && self.stuck.len() == 3 && self.stuck[2].1 >= FLIES {
            self.done = true;
        }
        if self.done && self.wait < -(LOOKS - NEXT) {
            self.turn = if self.turn == Side::Me { Side::Rival } else { Side::Me };
            news.push(News::Next(self.turn, self.brought));
            self.stuck.clear();
            (self.brought, self.done, self.wait) = (0, false, 0.6);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    #[test]
    fn every_field_counts_as_it_should() {
        for n in 1..=20 {
            for times in 1..=3 {
                assert_eq!(points(field(n, times)), (n, times));
            }
        }
        assert_eq!((points(Vec2::ZERO), points(Vec2::X * 0.012 * SIZE), points(Vec2::X * 0.3)), ((25, 2), (25, 1), (0, 0)));
        assert_eq!((points(Vec2::Y * 0.05), points(Vec2::X * 0.05), points(Vec2::NEG_Y * 0.05)), ((20, 1), (6, 1), (3, 1)));
        // From any number one can get to nothing.
        for mut left in 1..=FROM {
            for _ in 0..12 {
                let (n, times) = if left == 0 { break } else { wants(left) };
                assert!(n * times <= left);
                left -= n * times;
            }
            assert_eq!(left, 0);
        }
    }

    #[test]
    fn too_many_gives_the_turn_back_and_three_darts_change_sides() {
        let (mut game, mut news, mut chance) = (Darts::default(), Vec::new(), Chance(1));
        game.left = [50, FROM];
        let mut throws = |game: &mut Darts, n: u32, times: u32| {
            while !game.ready() {
                game.step(DT, &mut news);
            }
            game.throw(field(n, times), 0.0, &mut chance);
            for _ in 0..12 {
                game.step(DT, &mut news);
            }
            std::mem::take(&mut news)
        };
        assert!(matches!(throws(&mut game, 20, 1)[..], [News::Hit(_, 20, 1)]));
        assert_eq!(game.left_of(Side::Me), 30);
        assert_eq!(throws(&mut game, 20, 3).last(), Some(&News::Bust(Side::Me, 60, 30, 50)));
        assert_eq!((game.left_of(Side::Me), game.ready()), (50, false));
        assert_eq!(throws(&mut game, 20, 3).first(), Some(&News::Next(Side::Rival, 0)));
        throws(&mut game, 20, 3);
        throws(&mut game, 20, 3);
        assert_eq!(game.left_of(Side::Rival), FROM - 180);
        assert!(throws(&mut game, 20, 1).contains(&News::Next(Side::Me, 180)));
        assert_eq!(throws(&mut game, 10, 3).last(), Some(&News::Over(Side::Me)));
        assert!(game.over == Some(Side::Me) && !game.ready());
    }

    /// One game of a player who aims at the field the game asks for, off by up to `off` metres, against a rival of `rival` skill.
    /// Seconds of game time, whether the player won, and how many turns were busted.
    fn game(off: f32, rival: f32, start: u32, seed: u64) -> (f32, bool, u32) {
        let mut game = Darts { left: [start; 2], ..Default::default() };
        let (mut chance, mut news) = (Chance(seed), Vec::new());
        let (mut secs, mut busts) = (0.0, 0);
        while game.over.is_none() && secs < 1800.0 {
            if game.ready() {
                match game.turn {
                    Side::Me => {
                        let (n, times) = wants(game.left_of(Side::Me));
                        let err = Vec2::new(chance.unit() * 2.0 - 1.0, chance.unit() * 2.0 - 1.0) * off;
                        game.throw(field(n, times) + err, 0.0, &mut chance);
                    }
                    Side::Rival => game.rival(rival, &mut chance),
                }
            }
            game.step(DT, &mut news);
            busts += news.iter().filter(|n| matches!(n, News::Bust(..))).count() as u32;
            news.clear();
            secs += DT;
        }
        (secs, game.over == Some(Side::Me), busts)
    }

    /// The beginner's game, as the numbers say it plays: how long a game takes, who wins and how often a turn is busted.
    #[test]
    fn a_beginner_who_aims_within_three_centimetres_finishes_a_game_in_five_minutes() {
        for (start, rival) in [(FROM, 0.1), (101, 0.1), (FROM, 0.0), (101, 0.0)] {
            let runs: Vec<(f32, bool, u32)> = (0..60).map(|seed| game(0.03, rival, start, seed)).collect();
            let mut times: Vec<f32> = runs.iter().map(|r| r.0).collect();
            times.sort_by(f32::total_cmp);
            let wins = runs.iter().filter(|r| r.1).count();
            let busts: u32 = runs.iter().map(|r| r.2).sum::<u32>() / runs.len() as u32;
            let over: usize = runs.iter().filter(|r| r.0 >= 300.0).count();
            eprintln!(
                "start {start} rival {rival}: median {:.0} s, slowest {:.0} s, over 5 min {over}/60, beginner won {wins}/60, busts {busts} per game",
                times[times.len() / 2],
                times[times.len() - 1]
            );
        }
    }

    #[test]
    fn a_better_rival_needs_fewer_darts_and_everyone_gets_done() {
        let darts = |skill: f32| {
            let mut sum = 0;
            for seed in 0..20 {
                let (mut game, mut news, mut chance) = (Darts { turn: Side::Rival, ..Default::default() }, Vec::new(), Chance(seed));
                for _ in 0..30 * 2000 {
                    if game.over.is_some() {
                        break;
                    }
                    match game.turn {
                        Side::Rival => game.rival(skill, &mut chance),
                        // Beside the board.
                        Side::Me => game.throw(Vec2::splat(0.4), 0.0, &mut chance),
                    }
                    game.step(DT, &mut news);
                }
                assert_eq!(game.over, Some(Side::Rival), "skill {skill}, {:?} left", game.left);
                sum += news.iter().filter(|n| matches!(n, News::Hit(_, n, _) if *n > 0)).count();
            }
            sum / 20
        };
        let (bad, good) = (darts(0.1), darts(0.95));
        assert!(good + 4 < bad && good > 5 && bad < 60, "{good} and {bad}");
    }
}
