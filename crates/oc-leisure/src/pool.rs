//! Pool, eight-ball: seven whole ones against seven striped ones, and then the black one. The balls roll by simple rules in steps of
//! their own. Places are on the table, from its middle: `x` along it, `y` across. The cue ball starts at `-x`.

use crate::Chance;
use glam::{Vec2, vec2};

/// Half of the cloth between the cushions.
pub const HALF: Vec2 = vec2(1.27, 0.635);
/// A little larger than life, or they would be less than two dots of the picture.
pub const BALL: f32 = 0.034;
/// How wide the wooden rail is round the cloth, and how high that is over the ground.
pub const RAIL: f32 = 0.13;
pub const HIGH: f32 = 0.80;
/// The cue ball, seven whole ones, the black one, seven striped ones.
pub const BALLS: usize = 16;
pub const BLACK: usize = 8;
/// A pocket takes what comes so near to its middle.
const POCKET: f32 = 0.072;
/// The fastest stroke, in metres a second, and how the cloth, the cushions and the balls slow one down.
pub const FAST: f32 = 6.6;
const CLOTH: f32 = 0.62;
const CUSHION: f32 = 0.76;
const CLACK: f32 = 0.95;
const STEP: f32 = 1.0 / 500.0;
/// Where the cue ball begins, and the first of the others.
const HEAD: Vec2 = vec2(-0.66, 0.0);
const FOOT: f32 = 0.60;

/// The middles of the six pockets.
pub fn pockets() -> [Vec2; 6] {
    let (x, y) = (HALF.x + 0.012, HALF.y + 0.012);
    [vec2(-x, -y), vec2(0.0, -y - 0.02), vec2(x, -y), vec2(-x, y), vec2(0.0, y + 0.02), vec2(x, y)]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Me,
    Rival,
}
use Side::*;
impl Side {
    pub fn other(self) -> Side {
        if self == Me { Rival } else { Me }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Whole,
    Striped,
}
impl Group {
    fn of(ball: usize) -> Option<Group> {
        match ball {
            1..=7 => Some(Group::Whole),
            9..=15 => Some(Group::Striped),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        if self == Group::Whole { "whole" } else { "striped" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// Two balls met, or one met a cushion: where, and how hard.
    Clack(Vec2, f32),
    Cushion(Vec2, f32),
    Potted(usize),
    /// All lie still again. Who strikes now, and what there is to say about it.
    Next(Side, &'static str),
    /// Who has won, and why.
    Over(Side, &'static str),
}

#[derive(Clone, Debug)]
pub struct Pool {
    /// Where each ball lies, or nothing when it is down.
    pub balls: [Option<Vec2>; BALLS],
    pub speed: [Vec2; BALLS],
    pub turn: Side,
    /// The player's group, once the first ball is down.
    pub mine: Option<Group>,
    pub rolling: bool,
    pub over: Option<Side>,
    broken: bool,
    /// Of this stroke: the first ball the cue ball met, and what went down.
    first: Option<usize>,
    down: Vec<usize>,
}

impl Pool {
    pub fn new(chance: &mut Chance, begins: Side) -> Pool {
        let mut balls = [None; BALLS];
        balls[0] = Some(HEAD);
        // The black one in the middle, and a whole and a striped one at the back corners.
        let mut rest: Vec<usize> = (1..BALLS).filter(|b| *b != BLACK).collect();
        for i in (1..rest.len()).rev() {
            rest.swap(i, chance.roll() as usize % (i + 1));
        }
        let mut rest = rest.into_iter();
        for row in 0..5 {
            for i in 0..=row {
                let ball = if (row, i) == (2, 1) { BLACK } else { rest.next().unwrap_or(BLACK) };
                let loose = vec2(chance.between(0.0, 0.0008), chance.between(-0.0004, 0.0004));
                let at = vec2(FOOT + row as f32 * BALL * 1.745, (i as f32 - row as f32 / 2.0) * BALL * 2.02);
                balls[ball] = Some(at + loose);
            }
        }
        Pool {
            balls,
            speed: [Vec2::ZERO; BALLS],
            turn: begins,
            mine: None,
            rolling: false,
            over: None,
            broken: false,
            first: None,
            down: Vec::new(),
        }
    }

    pub fn group(&self, side: Side) -> Option<Group> {
        self.mine.map(|g| match (side, g) {
            (Me, g) => g,
            (Rival, Group::Whole) => Group::Striped,
            (Rival, Group::Striped) => Group::Whole,
        })
    }
    /// How many of somebody's balls are still on the table.
    pub fn left(&self, side: Side) -> usize {
        let own = self.group(side);
        (1..BALLS).filter(|b| self.balls[*b].is_some() && Group::of(*b).is_some_and(|g| own.is_none_or(|o| o == g))).count()
    }
    /// Whether somebody may play this ball first.
    pub fn allowed(&self, side: Side, ball: usize) -> bool {
        match self.group(side) {
            _ if ball == 0 => false,
            None => ball != BLACK,
            Some(_) if self.left(side) == 0 => ball == BLACK,
            Some(own) => Group::of(ball) == Some(own),
        }
    }

    /// `aim` is a way on the table, `power` from 0 to 1.
    pub fn strike(&mut self, aim: Vec2, power: f32) {
        if self.rolling || self.over.is_some() {
            return;
        }
        self.speed[0] = aim.normalize_or(Vec2::X) * (0.35 + (FAST - 0.35) * power.clamp(0.0, 1.0).powf(1.5));
        (self.rolling, self.first) = (true, None);
        self.down.clear();
    }

    pub fn step(&mut self, dt: f32, news: &mut Vec<News>) {
        if !self.rolling {
            return;
        }
        let mut left = dt;
        while left > 0.0 && self.rolling {
            self.small(left.min(STEP), news);
            left -= STEP;
        }
    }

    fn small(&mut self, dt: f32, news: &mut Vec<News>) {
        let pockets = pockets();
        let mut moves = false;
        for b in 0..BALLS {
            let Some(at) = &mut self.balls[b] else { continue };
            let v = &mut self.speed[b];
            let fast = v.length();
            if fast == 0.0 {
                continue;
            }
            // Slower and slower, and then it lies.
            *v = if fast < CLOTH * dt * 1.01 { Vec2::ZERO } else { *v * (1.0 - CLOTH * dt / fast) };
            *at += *v * dt;
            moves = true;
            if pockets.iter().any(|p| p.distance(*at) < POCKET) {
                self.balls[b] = None;
                self.speed[b] = Vec2::ZERO;
                self.down.push(b);
                news.push(News::Potted(b));
                continue;
            }
            // At the mouth of a pocket there is no cushion.
            if pockets.iter().any(|p| p.distance(*at) < POCKET + 0.03) {
                let far = HALF + Vec2::splat(0.02);
                *at = at.clamp(-far, far);
                continue;
            }
            for k in 0..2 {
                let most = HALF[k] - BALL;
                if at[k].abs() > most && at[k] * v[k] > 0.0 {
                    news.push(News::Cushion(*at, v[k].abs()));
                    at[k] = most * at[k].signum();
                    v[k] *= -CUSHION;
                }
            }
        }
        for a in 0..BALLS {
            for b in a + 1..BALLS {
                let (Some(p), Some(q)) = (self.balls[a], self.balls[b]) else { continue };
                let way = q - p;
                let far = way.length();
                if far >= 2.0 * BALL || far == 0.0 {
                    continue;
                }
                let way = way / far;
                let apart = (2.0 * BALL - far) / 2.0;
                (self.balls[a], self.balls[b]) = (Some(p - way * apart), Some(q + way * apart));
                let meets = (self.speed[a] - self.speed[b]).dot(way);
                if meets <= 0.0 {
                    continue;
                }
                let push = way * meets * (1.0 + CLACK) / 2.0;
                self.speed[a] -= push;
                self.speed[b] += push;
                moves = true;
                if a == 0 && self.first.is_none() {
                    self.first = Some(b);
                }
                news.push(News::Clack(p + way * BALL, meets));
            }
        }
        if !moves {
            self.rolling = false;
            self.judge(news);
        }
    }

    /// What the stroke has brought, once all lie still.
    fn judge(&mut self, news: &mut Vec<News>) {
        let me = self.turn;
        let breaks = !std::mem::replace(&mut self.broken, true);
        let wet = self.down.contains(&0);
        // The black one that goes down with the last of the own was not allowed yet.
        let before = |p: &Pool| {
            let own = p.group(me);
            p.left(me) + p.down.iter().filter(|b| own.is_some() && Group::of(**b) == own).count()
        };
        let had = before(self);
        let right = match (self.first, self.group(me)) {
            (None, _) => false,
            (Some(_), _) if breaks => true,
            (Some(b), None) => b != BLACK,
            (Some(b), Some(_)) if had == 0 => b == BLACK,
            (Some(b), own) => Group::of(b) == own,
        };
        let foul = wet || !right;
        if self.down.contains(&BLACK) {
            if breaks {
                // Back onto its place.
                self.balls[BLACK] = Some(self.free(vec2(FOOT, 0.0)));
            } else {
                let won = self.group(me).is_some() && had == 0 && !foul;
                let winner = if won { me } else { me.other() };
                self.over = Some(winner);
                news.push(News::Over(winner, if won { "The black one is down" } else { "The black one too early" }));
                return;
            }
        }
        let first = self.down.iter().copied().find(|b| *b != 0 && *b != BLACK);
        let own = first.is_some() && self.group(me).is_none_or(|g| self.down.iter().any(|b| Group::of(*b) == Some(g)));
        if let (None, false, false, Some(ball)) = (self.mine, breaks, foul, first) {
            let whole = (Group::of(ball) == Some(Group::Whole)) == (me == Me);
            self.mine = Some(if whole { Group::Whole } else { Group::Striped });
        }
        if wet {
            self.balls[0] = Some(self.free(HEAD));
        }
        let word = match (wet, self.first, right) {
            (true, ..) => "The white one is down",
            (_, None, _) => "Nothing was hit",
            (_, _, false) => "The wrong ball first",
            _ if own => "One is in",
            _ => "",
        };
        if foul || !own {
            self.turn = me.other();
        }
        news.push(News::Next(self.turn, word));
    }

    /// The nearest place to this where a ball can lie.
    fn free(&self, want: Vec2) -> Vec2 {
        let clear = |p: Vec2| self.balls.iter().flatten().all(|b| b.distance(p) > 2.1 * BALL);
        let round = (0..400).map(|i| {
            let r = 0.012 * (i as f32).sqrt() * 2.0;
            (want + Vec2::from_angle(i as f32 * 2.4) * r).clamp(-HALF * 0.9, HALF * 0.9)
        });
        round.into_iter().find(|p| clear(*p)).unwrap_or(want)
    }

    /// What the cue ball meets first on a way: which ball, where the cue ball is then, and the way that one goes. Without a ball it is
    /// the place at the cushion.
    pub fn sight(&self, aim: Vec2) -> (Option<(usize, Vec2)>, Vec2) {
        let aim = aim.normalize_or(Vec2::X);
        let from = self.balls[0].unwrap_or(HEAD);
        let met = (1..BALLS).filter_map(|b| Some((b, hits(from, aim, self.balls[b]?)?))).min_by(|a, b| a.1.total_cmp(&b.1));
        let wall = |k: usize| if aim[k] == 0.0 { f32::MAX } else { ((HALF[k] - BALL) * aim[k].signum() - from[k]) / aim[k] };
        let far = wall(0).min(wall(1)).max(0.0);
        match met {
            Some((b, d)) if d < far + 0.02 => {
                let at = from + aim * d;
                (self.balls[b].map(|p| (b, (p - at).normalize_or(aim))), at)
            }
            _ => (None, from + aim * far),
        }
    }

    /// What a player of this skill, from 0 to 1, would do: the way and the power.
    pub fn think(&self, side: Side, skill: f32, chance: &mut Chance) -> (Vec2, f32) {
        let from = self.balls[0].unwrap_or(HEAD);
        if !self.broken {
            return (vec2(FOOT, chance.between(-0.02, 0.02)) - from, chance.between(0.85, 1.0));
        }
        let mut best: Option<(f32, Vec2, f32)> = None;
        let own = |b: &usize| self.balls[*b].is_some() && self.allowed(side, *b);
        for b in (1..BALLS).filter(own) {
            let Some(at) = self.balls[b] else { continue };
            for pocket in pockets() {
                let on = (pocket - at).normalize_or_zero();
                let ghost = at - on * 2.0 * BALL;
                let way = ghost - from;
                let cut = way.normalize_or_zero().dot(on);
                let clear = |a: Vec2, to: Vec2, skip: usize| {
                    let (way, long) = ((to - a).normalize_or_zero(), a.distance(to));
                    (1..BALLS).filter(|o| *o != skip).filter_map(|o| self.balls[o]).all(|o| hits(a, way, o).is_none_or(|d| d > long))
                };
                // Into the middle pockets only from before them.
                let narrow = pocket.x.abs() < 0.1 && on.y.abs() < 0.5;
                if cut < 0.25 || narrow || ghost.abs().cmpgt(HALF - BALL * 0.9).any() || !clear(from, ghost, b) || !clear(at, pocket, b) {
                    continue;
                }
                let (long, on) = (way.length(), at.distance(pocket));
                let ease = cut * cut / (0.35 + long * 0.5 + on);
                if best.is_none_or(|x| ease > x.0) {
                    // Just so hard that it falls.
                    let speed = (2.0 * CLOTH * (on + 0.35)).sqrt() / cut.max(0.35);
                    let speed = (speed * speed + 2.0 * CLOTH * long).sqrt() * 1.15;
                    best = Some((ease, way, ((speed - 0.35) / (FAST - 0.35)).clamp(0.1, 1.0).powf(1.0 / 1.5)));
                }
            }
        }
        let (way, power) = best.map_or_else(
            || {
                // Nothing goes in: whatever of the own balls can be hit, else the nearest over the thumb.
                let seen = (0..180).map(|i| Vec2::from_angle(i as f32 * std::f32::consts::TAU / 180.0));
                let good = seen.into_iter().find(|a| self.sight(*a).0.is_some_and(|(b, _)| self.allowed(side, b)));
                let any = (1..BALLS).filter(own).filter_map(|b| self.balls[b]).next().unwrap_or(Vec2::ZERO);
                (good.unwrap_or(any - from), 0.5)
            },
            |b| (b.1, b.2),
        );
        let off = (chance.unit() + chance.unit() - 1.0) * (0.045 - 0.036 * skill.clamp(0.0, 1.0));
        (Vec2::from_angle(off).rotate(way.normalize_or(Vec2::X)), power)
    }
}

/// How far a ball rolls from `from` along `way` until it touches another at `at`.
fn hits(from: Vec2, way: Vec2, at: Vec2) -> Option<f32> {
    let to = at - from;
    let along = to.dot(way);
    let aside = to.length_squared() - along * along;
    let reach = 4.0 * BALL * BALL;
    (along > 0.0 && aside < reach).then(|| (along - (reach - aside).sqrt()).max(0.0))
}

/// Where somebody stands who strikes the ball at `at` along `aim`: behind it, and off the table.
pub fn stand(at: Vec2, aim: Vec2) -> Vec2 {
    let back = -aim.normalize_or(Vec2::X);
    let edge = HALF + Vec2::splat(RAIL + ROOM);
    let out = |k: usize| if back[k].abs() < 1e-4 { f32::MAX } else { (edge[k] * back[k].signum() - at[k]) / back[k] };
    at + back * out(0).min(out(1))
}
/// So far from the rail their middle is.
const ROOM: f32 = 0.36;

/// The next place on the way round the table, from where somebody stands to where they want to be.
pub fn round(from: Vec2, to: Vec2) -> Vec2 {
    let edge = HALF + Vec2::splat(RAIL + ROOM + 0.02);
    let inner = HALF + Vec2::splat(RAIL + ROOM - 0.06);
    let free = |a: Vec2, b: Vec2| {
        let way = b - a;
        // The part of the way within the table's bounds, first along it and then across.
        let (mut enters, mut leaves) = (0.0f32, 1.0f32);
        for k in 0..2 {
            if way[k].abs() < 1e-5 {
                if a[k].abs() >= inner[k] {
                    return true;
                }
            } else {
                let (p, q) = ((-inner[k] - a[k]) / way[k], (inner[k] - a[k]) / way[k]);
                (enters, leaves) = (enters.max(p.min(q)), leaves.min(p.max(q)));
            }
        }
        enters >= leaves
    };
    if free(from, to) {
        return to;
    }
    let corners = [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)].map(|c| c * edge);
    let mut best = (f32::MAX, to, to);
    for (i, a) in corners.into_iter().enumerate().filter(|c| free(from, c.1)) {
        // On from there straight, or round one or two corners more.
        for turn in [1, 3] {
            let (mut at, mut long) = (a, from.distance(a));
            let on = if free(a, to) { to } else { corners[(i + turn) % 4] };
            for n in 1..4 {
                if free(at, to) {
                    long += at.distance(to);
                    if long < best.0 {
                        best = (long, a, on);
                    }
                    break;
                }
                let next = corners[(i + n * turn) % 4];
                long += at.distance(next);
                at = next;
            }
        }
    }
    // At the corner itself the next leg begins, if it can be seen from where they are.
    let (_, corner, on) = best;
    if from.distance(corner) < 0.12 && free(from, on) { on } else { corner }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rolls(p: &mut Pool) -> Vec<News> {
        let mut news = Vec::new();
        for _ in 0..60 * 30 {
            p.step(1.0 / 60.0, &mut news);
            if !p.rolling {
                return news;
            }
        }
        panic!("they still roll");
    }
    fn only(balls: &[(usize, Vec2)], mine: Option<Group>) -> Pool {
        let mut p = Pool::new(&mut Chance(1), Me);
        p.balls = [None; BALLS];
        balls.iter().for_each(|(b, at)| p.balls[*b] = Some(*at));
        (p.broken, p.mine) = (true, mine);
        p
    }

    #[test]
    fn a_break_spreads_them_and_nothing_leaves_the_table() {
        let mut p = Pool::new(&mut Chance(5), Me);
        assert!((1..BALLS).all(|b| p.balls[b].is_some_and(|q| q.cmple(HALF).all())));
        p.strike(Vec2::X, 1.0);
        let news = rolls(&mut p);
        let all: Vec<Vec2> = p.balls.iter().flatten().copied().collect();
        assert!(all.iter().all(|q| q.abs().cmple(HALF + 0.03).all()), "{all:?}");
        for (i, a) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|b| a.distance(*b) > 1.95 * BALL));
        }
        assert!(all.iter().filter(|q| q.x < 0.3).count() > 3, "{all:?}");
        assert!(news.iter().filter(|n| matches!(n, News::Clack(..))).count() > 14);
        assert!(p.mine.is_none(), "the break gives nobody a group");
    }

    #[test]
    fn who_pots_goes_on_and_who_fouls_does_not() {
        let line = |x: f32| vec2(x, HALF.y + 0.012 - (HALF.x + 0.012 - x));
        // Straight into the corner.
        let mut p = only(&[(0, line(0.7)), (3, line(1.0)), (12, vec2(-1.0, 0.0)), (8, vec2(-0.5, 0.3))], None);
        p.strike(Vec2::ONE, 0.3);
        let news = rolls(&mut p);
        assert!(news.contains(&News::Potted(3)), "{news:?}");
        assert_eq!((p.turn, p.mine, p.left(Me), p.left(Rival)), (Me, Some(Group::Whole), 0, 1));
        assert!(p.allowed(Me, BLACK) && !p.allowed(Me, 12) && p.allowed(Rival, 12));
        // The other's ball first.
        let mut p = only(&[(0, vec2(-1.0, 0.0)), (3, vec2(0.0, 0.4)), (12, vec2(0.0, 0.0)), (8, vec2(0.5, 0.3))], Some(Group::Whole));
        p.strike(Vec2::X, 0.3);
        assert!(rolls(&mut p).contains(&News::Next(Rival, "The wrong ball first")));
        // The black one last wins, and too early it loses; with the white one after it as well.
        for (rest, winner) in [(None, Me), (Some(vec2(0.0, -0.3)), Rival)] {
            let mut p = only(&[(0, line(0.7)), (8, line(1.0)), (12, vec2(-1.0, 0.0))], Some(Group::Whole));
            p.balls[2] = rest;
            p.strike(Vec2::ONE, 0.25);
            let news = rolls(&mut p);
            assert_eq!(p.over, Some(winner), "{news:?}");
        }
        // The white one comes back.
        let mut p = only(&[(0, line(0.9)), (3, HEAD), (12, vec2(-1.0, 0.0)), (8, vec2(-0.5, 0.3))], None);
        p.strike(Vec2::ONE, 0.3);
        assert!(rolls(&mut p).contains(&News::Next(Rival, "The white one is down")));
        assert!(p.balls[0].is_some_and(|b| b.distance(HEAD) > 2.0 * BALL));
    }

    #[test]
    fn the_line_shows_what_will_be_hit() {
        let p = only(&[(0, vec2(-1.0, 0.0)), (3, vec2(0.0, 0.03)), (12, vec2(0.5, 0.0))], None);
        let (met, at) = p.sight(Vec2::X);
        let (ball, way) = met.unwrap();
        assert!(ball == 3 && way.y > 0.3 && (at.distance(vec2(0.0, 0.03)) - 2.0 * BALL).abs() < 1e-3);
        let (met, at) = p.sight(vec2(-1.0, 0.0));
        assert!(met.is_none() && (at.x + HALF.x - BALL).abs() < 1e-3);
    }

    #[test]
    fn the_better_one_wins_more_often_and_every_game_ends() {
        let mut won = 0;
        let mut strokes = 0;
        for seed in 0..60u64 {
            let mut chance = Chance(seed);
            let mut p = Pool::new(&mut chance, if seed % 2 == 0 { Me } else { Rival });
            for n in 0.. {
                assert!(n < 400, "it never ends");
                let (aim, power) = p.think(p.turn, if p.turn == Me { 0.9 } else { 0.1 }, &mut chance);
                p.strike(aim, power);
                rolls(&mut p);
                strokes += 1;
                if let Some(who) = p.over {
                    won += (who == Me) as u32;
                    break;
                }
            }
        }
        println!("the better one won {won} of 60, {} strokes a game", strokes / 60);
        assert!((38..60).contains(&won), "{won}");
        assert!((15..90).contains(&(strokes / 60)));
    }

    #[test]
    fn the_way_round_the_table_never_goes_through_it() {
        let mut chance = Chance(9);
        for _ in 0..300 {
            let mut some = || {
                let ball = vec2(chance.between(-1.2, 1.2), chance.between(-0.6, 0.6));
                stand(ball, Vec2::from_angle(chance.between(0.0, std::f32::consts::TAU)))
            };
            let (mut at, to) = (some(), some());
            let bounds = HALF + Vec2::splat(RAIL + ROOM - 0.1);
            for n in 0.. {
                assert!(n < 400, "from there to {to}, now {at}");
                let next = round(at, to);
                at += (next - at).clamp_length_max(0.05);
                assert!(at.abs().cmpge(bounds).any(), "{at} is in the table");
                if at.distance(to) < 0.02 {
                    break;
                }
            }
        }
    }
}
