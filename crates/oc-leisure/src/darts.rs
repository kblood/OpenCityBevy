//! Darts: 201 down to nothing against somebody else, three at a time. A dart worth more than what is left counts nothing; the
//! other darts of the turn still count, and nothing is ever taken back. Landing on exactly nothing wins.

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
    /// More than what is left: the dart counts nothing and the turn goes on. Whose dart, what it was worth, and what is left.
    Short(Side, u32, u32),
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
                // Over what is left: this dart counts nothing. Nothing is taken back, and the turn goes on.
                news.push(News::Short(self.turn, worth, *own));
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

    /// Waits until a dart may be thrown, throws it at `n` x `times` with no error, and runs it to where it lands.
    /// Returns the news since the last call.
    fn throw_one(game: &mut Darts, news: &mut Vec<News>, chance: &mut Chance, n: u32, times: u32) -> Vec<News> {
        while !game.ready() {
            game.step(DT, news);
        }
        game.throw(field(n, times), 0.0, chance);
        for _ in 0..12 {
            game.step(DT, news);
        }
        std::mem::take(news)
    }

    #[test]
    fn a_dart_over_what_is_left_counts_nothing_and_the_turn_goes_on() {
        let (mut game, mut news, mut chance) = (Darts { left: [50, FROM], ..Default::default() }, Vec::new(), Chance(1));
        assert!(matches!(throw_one(&mut game, &mut news, &mut chance, 20, 1)[..], [News::Hit(_, 20, 1)]));
        assert_eq!(game.left_of(Side::Me), 30);
        // 60 is more than the 30 left: this dart counts nothing, and nothing is taken back.
        assert!(matches!(throw_one(&mut game, &mut news, &mut chance, 20, 3)[..], [News::Hit(_, 20, 3), News::Short(Side::Me, 60, 30)]));
        assert_eq!((game.left_of(Side::Me), game.brought, game.turn, game.done), (30, 20, Side::Me, false));
        // The third dart ends the turn, and the rival throws next with the 20 of this turn counted.
        assert!(matches!(throw_one(&mut game, &mut news, &mut chance, 20, 3)[..], [News::Hit(_, 20, 3), News::Short(Side::Me, 60, 30)]));
        let mut turn_end = Vec::new();
        while game.turn == Side::Me {
            game.step(DT, &mut news);
            turn_end.append(&mut news);
        }
        assert!(turn_end.contains(&News::Next(Side::Rival, 20)), "{turn_end:?}");
        assert_eq!(game.left_of(Side::Me), 30);
        // The rival's three trebles: 180 off 201, then the turn comes back to the player.
        for _ in 0..3 {
            throw_one(&mut game, &mut news, &mut chance, 20, 3);
        }
        let mut rival_end = Vec::new();
        while game.turn == Side::Rival {
            game.step(DT, &mut news);
            rival_end.append(&mut news);
        }
        assert!(rival_end.contains(&News::Next(Side::Me, 180)), "{rival_end:?}");
        assert_eq!(game.left_of(Side::Rival), FROM - 180);
        // The 30 left: a treble 10 is exactly 30, and wins.
        assert!(matches!(throw_one(&mut game, &mut news, &mut chance, 10, 3)[..], [News::Hit(_, 10, 3), News::Over(Side::Me)]));
        assert_eq!(game.over, Some(Side::Me));
    }

    /// The same rule for the rival: a dart more than what it has left counts nothing.
    #[test]
    fn the_rival_has_the_same_rule() {
        let mut game = Darts { turn: Side::Rival, left: [FROM, 10], ..Default::default() };
        let (mut chance, mut news) = (Chance(1), Vec::new());
        assert!(matches!(throw_one(&mut game, &mut news, &mut chance, 20, 3)[..], [News::Hit(_, 20, 3), News::Short(Side::Rival, 60, 10)]));
        assert_eq!((game.left_of(Side::Rival), game.over), (10, None));
    }

    /// Seconds a person takes to line up one dart, before it is thrown. The game does not count that time.
    const AIM: f32 = 2.5;

    /// One game of a player who aims at the field the game asks for, off by up to `off` metres in each direction, and takes `AIM`
    /// seconds for each dart, against a rival of `rival` skill. Game seconds (the rival's darts and the player's aim, all counted),
    /// whether the player won, how many of the player's darts counted nothing, and how many darts the player threw.
    fn game(off: f32, rival: f32, start: u32, seed: u64) -> (f32, bool, u32, u32) {
        let mut game = Darts { left: [start; 2], ..Default::default() };
        let (mut chance, mut news) = (Chance(seed), Vec::new());
        let (mut secs, mut lined, mut short, mut darts) = (0.0, 0.0, 0, 0);
        while game.over.is_none() && secs < 1800.0 {
            if game.turn == Side::Me {
                lined += DT;
            }
            if game.ready() {
                match game.turn {
                    Side::Me if lined >= AIM => {
                        lined = 0.0;
                        darts += 1;
                        let (n, times) = wants(game.left_of(Side::Me));
                        let err = Vec2::new(chance.unit() * 2.0 - 1.0, chance.unit() * 2.0 - 1.0) * off;
                        game.throw(field(n, times) + err, 0.0, &mut chance);
                    }
                    Side::Me => {}
                    Side::Rival => game.rival(rival, &mut chance),
                }
            }
            game.step(DT, &mut news);
            if news.iter().any(|n| matches!(n, News::Next(..))) {
                lined = 0.0;
            }
            short += news.iter().filter(|n| matches!(n, News::Short(Side::Me, ..))).count() as u32;
            news.clear();
            secs += DT;
        }
        (secs, game.over == Some(Side::Me), short, darts)
    }

    /// Summary of `runs` games: median and slowest game seconds, how many ran over `limit`, and how many the player won.
    fn summary(runs: &[(f32, bool, u32, u32)], limit: f32) -> (f32, f32, usize, usize, f32) {
        let mut times: Vec<f32> = runs.iter().map(|r| r.0).collect();
        times.sort_by(f32::total_cmp);
        let over = runs.iter().filter(|r| r.0 >= limit).count();
        let wins = runs.iter().filter(|r| r.1).count();
        let shorts = runs.iter().map(|r| r.2).sum::<u32>() as f32 / runs.len() as f32;
        (times[times.len() / 2], times[times.len() - 1], over, wins, shorts)
    }

    /// The strongest rival the game has (`Leisure::darts_skill` tops out at 0.95): about even with a player who is 3 cm off.
    const SIM_RIVAL: f32 = 0.95;

    /// Prints what the sim says for a player 5 cm and 3 cm off, over a few rival skills: median and slowest game seconds,
    /// games over five minutes, and the player's win rate.
    #[test]
    fn the_sim_a_rough_aimer_and_a_good_one_against_the_rival() {
        for (off, rival) in [(0.05, SIM_RIVAL), (0.03, 0.0), (0.03, 0.5), (0.03, 0.7), (0.03, 0.8), (0.03, 0.9), (0.03, 1.0)] {
            let runs: Vec<_> = (0..120).map(|seed| game(off, rival, FROM, seed)).collect();
            let (median, slowest, over, wins, shorts) = summary(&runs, 300.0);
            eprintln!(
                "aim {:.0} cm, rival {rival}: median {median:.0} s, slowest {slowest:.0} s, over 5 min {over}/120, player won {wins}/120, \
                 shorts {shorts:.1} per game, darts {:.0} per game",
                off * 100.0,
                runs.iter().map(|r| r.3).sum::<u32>() as f32 / runs.len() as f32
            );
        }
    }

    /// A rough aimer, 5 cm off, finishes a game within a few minutes nearly always.
    #[test]
    fn a_rough_aimer_five_centimetres_off_finishes_in_a_few_minutes() {
        let runs: Vec<_> = (0..120).map(|seed| game(0.05, SIM_RIVAL, FROM, seed)).collect();
        let (_, _, over, _, _) = summary(&runs, 300.0);
        assert!(over * 10 <= runs.len(), "{over} of {} games ran over 5 minutes", runs.len());
    }

    /// Against a player 3 cm off, the rival is about even: it does not win nearly always.
    #[test]
    fn against_a_three_centimetre_aimer_the_rival_is_about_even() {
        let runs: Vec<_> = (0..120).map(|seed| game(0.03, SIM_RIVAL, FROM, seed)).collect();
        let (_, _, _, wins, _) = summary(&runs, 300.0);
        assert!((42..=78).contains(&wins), "the player won {wins} of {}", runs.len());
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
