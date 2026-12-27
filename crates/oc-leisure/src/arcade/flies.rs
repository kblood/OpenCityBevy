//! FIREFLIES: a garden at night, a net and a jar. Catch them while they shine, and do not catch the wasps.

use super::{Cabinet, HIGH, LIVES, News, Screen, WIDE, hash};
use crate::Chance;
use glam::Vec2;

pub const GOOD: u32 = 250;
const TIME: f32 = 40.0;
const MOST: f32 = 45.0;
const GIVES: f32 = 1.1;
/// The net's reach, its speed, and the seconds a stroke takes.
const RING: f32 = 9.0;
const PACE: f32 = 118.0;
const STROKE: f32 = 0.24;
const LOW: Vec2 = Vec2::new(6.0, 16.0);
const HIGHEST: Vec2 = Vec2::new(WIDE as f32 - 6.0, HIGH as f32 - 18.0);

#[derive(Clone, Copy, Debug)]
struct Fly {
    at: Vec2,
    way: Vec2,
    wasp: bool,
    /// Seconds it has been there, and how long it stays.
    age: f32,
    stays: f32,
}
impl Fly {
    /// It fades in and out; one can catch it as long as it is seen.
    fn glow(&self) -> f32 {
        (self.age * 3.0).min((self.stays - self.age) * 2.5).clamp(0.0, 1.0)
    }
}

pub struct Flies {
    net: Vec2,
    stroke: f32,
    held: bool,
    flies: Vec<Fly>,
    next: f32,
    left: f32,
    caught: u32,
    /// Strokes that caught something, one after another.
    row: u32,
    score: u32,
    lives: u8,
    level: u32,
    time: f32,
    over: bool,
    chance: Chance,
}
impl Flies {
    pub fn new(seed: u64) -> Flies {
        Flies {
            net: Vec2::new(80.0, 62.0),
            stroke: 0.0,
            held: true,
            flies: Vec::with_capacity(12),
            next: 0.5,
            left: TIME,
            caught: 0,
            row: 0,
            score: 0,
            lives: LIVES,
            level: 1,
            time: 0.0,
            over: false,
            chance: Chance(seed),
        }
    }
    fn hatch(&mut self) {
        let mut any = |a: f32, b: f32| self.chance.between(a, b);
        let at = Vec2::new(any(LOW.x + 6.0, HIGHEST.x - 6.0), any(LOW.y + 6.0, HIGHEST.y - 6.0));
        let way = Vec2::from_angle(any(0.0, std::f32::consts::TAU)) * (7.0 + 3.0 * self.level as f32).min(34.0);
        let stays = (3.6 - 0.22 * self.level as f32).max(1.7) * any(0.8, 1.2);
        let wasp = self.level > 1 && any(0.0, 1.0) < (0.10 + 0.04 * self.level as f32).min(0.36);
        self.flies.push(Fly { at, way, wasp, age: 0.0, stays });
        self.next = (1.05 - 0.07 * self.level as f32).max(0.45) * self.chance.between(0.6, 1.3);
    }
}

impl Cabinet for Flies {
    fn step(&mut self, stick: Vec2, main: bool, dt: f32, news: &mut Vec<News>) {
        self.time += dt;
        if self.over {
            return;
        }
        self.left -= dt;
        self.stroke = (self.stroke - dt).max(0.0);
        self.net = (self.net + Vec2::new(stick.x, -stick.y).clamp_length_max(1.0) * PACE * dt).clamp(LOW, HIGHEST);
        self.next -= dt;
        if self.next <= 0.0 && self.flies.len() < 12 {
            self.hatch();
        }
        let time = self.time;
        for f in &mut self.flies {
            f.age += dt;
            f.way = Vec2::from_angle((time * 1.7 + f.stays * 9.0).sin() * 1.6 * dt).rotate(f.way);
            f.at += f.way * dt;
            // Back from the edges.
            for k in 0..2 {
                if f.at[k] < LOW[k] || f.at[k] > HIGHEST[k] {
                    f.way[k] = -f.way[k];
                    f.at[k] = f.at[k].clamp(LOW[k], HIGHEST[k]);
                }
            }
        }
        self.flies.retain(|f| f.age < f.stays);
        if main && !self.held && self.stroke == 0.0 {
            self.stroke = STROKE;
            let net = self.net;
            let inside = |f: &Fly| f.glow() > 0.0 && f.at.distance(net) < RING;
            let (wasps, good) =
                self.flies.iter().filter(|f| inside(f)).fold((0, 0), |n, f| (n.0 + u32::from(f.wasp), n.1 + u32::from(!f.wasp)));
            self.flies.retain(|f| !inside(f));
            if wasps > 0 {
                (self.lives, self.row) = (self.lives.saturating_sub(1), 0);
                news.push(News::Crash);
            } else if good == 0 {
                self.row = 0;
                news.push(News::Bad);
            }
            if good > 0 {
                self.row += 1;
                self.caught += good;
                // Two in one stroke are worth far more than one and one.
                let points = (8 + self.row.min(5)) * good * good;
                self.score += points;
                self.left = (self.left + GIVES * good as f32).min(MOST);
                news.push(News::Good(points));
                let level = 1 + self.caught / 7;
                if level > self.level {
                    self.level = level;
                    news.push(News::Level(level));
                }
            }
        }
        self.held = main;
        if self.lives == 0 || self.left <= 0.0 {
            (self.over, self.left) = (true, self.left.max(0.0));
            news.push(News::Over(self.score));
        }
    }

    fn draw(&self, best: u32) -> Vec<u8> {
        let mut c = Screen::default();
        let lights: Vec<(Vec2, f32)> = self.flies.iter().filter(|f| !f.wasp).map(|f| (f.at, f.glow())).collect();
        for y in 0..HIGH as i32 {
            for x in 0..WIDE as i32 {
                let p = Vec2::new(x as f32, y as f32);
                let ground = 86 + (hash(x / 9, 5) % 10) as i32;
                let near = lights.iter().map(|(at, g)| g * (1.0 - at.distance(p) / 17.0).max(0.0)).fold(0.0, f32::max);
                let base = match y {
                    _ if y > ground && hash(x, y / 3).is_multiple_of(4) => [26.0, 60.0, 40.0],
                    _ if y > ground => [16.0, 40.0, 30.0],
                    _ if hash(x, y).is_multiple_of(331) => [150.0, 156.0, 180.0],
                    _ => [12.0, 18.0, 40.0],
                };
                // The light has steps, as such a screen shows it.
                let k = (near * 4.0).ceil() / 4.0 * 0.34;
                c.dot(x, y, [base[0] + k * 200.0, base[1] + k * 190.0, base[2] + k * 60.0].map(|v| v as u8));
            }
        }
        c.rect(20, 40, 5, 60, [22, 20, 26]);
        for (x, y, w) in [(4, 34, 40), (10, 26, 30), (0, 44, 30)] {
            c.rect(x, y, w, 10, [16, 36, 30]);
        }
        for f in &self.flies {
            let (x, y, g) = (f.at.x as i32, f.at.y as i32, f.glow());
            let wing = (self.time * 20.0) as i32 % 2;
            if f.wasp {
                let ink = |v: [f32; 3]| v.map(|v| (v * (0.35 + 0.65 * g)) as u8);
                c.rect(x - 3, y - 1, 6, 3, ink([232.0, 96.0, 40.0]));
                c.rect(x - 1, y - 1, 1, 3, ink([40.0, 24.0, 20.0]));
                c.rect(x + 1, y - 1, 1, 3, ink([40.0, 24.0, 20.0]));
                c.rect(x - 1, y - 3 + wing, 3, 1, ink([220.0, 220.0, 230.0]));
            } else {
                c.rect(x - 1, y - 1, 3, 3, [255.0, 244.0, 130.0].map(|v| (v * (0.3 + 0.7 * g)) as u8));
                c.dot(x - 2 + 4 * wing, y - 2, [190, 200, 190]);
            }
        }
        // The net: a ring of dots and its stick. It closes for a stroke.
        let ring = if self.stroke > 0.0 { RING * 0.6 } else { RING };
        let ink = if self.stroke > 0.0 { [255, 255, 255] } else { [196, 206, 216] };
        for k in 0..28 {
            let p = self.net + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 28.0) * ring;
            c.dot(p.x as i32, p.y as i32, ink);
        }
        for k in 0..12 {
            let p = self.net + Vec2::splat(ring * 0.7 + k as f32);
            c.rect(p.x as i32, p.y as i32, 2, 1, [168, 120, 70]);
        }
        c.top(self.score, best, self.level, self.lives);
        c.foot("TIME", self.left / MOST, "FIREFLIES");
        if self.over {
            c.end(if self.lives == 0 { "STUNG ONCE TOO OFTEN" } else { "THE SUN COMES UP" }, self.score, best);
        } else if self.time < 4.0 {
            c.middle(100, "CATCH THE FIREFLIES", [232, 228, 214]);
        }
        c.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quick_hand_wins_the_prize_and_wild_strokes_do_not() {
        for seed in 0..12 {
            let (mut game, mut news) = (Flies::new(seed), Vec::new());
            while !game.over && game.time < 200.0 {
                let good = game.flies.iter().filter(|f| !f.wasp && f.stays - f.age > 0.3);
                let near = good.min_by(|a, b| a.at.distance(game.net).total_cmp(&b.at.distance(game.net))).map(|f| f.at);
                let way = near.map_or(Vec2::ZERO, |at| (at - game.net) * 0.12);
                let wasp = game.flies.iter().any(|f| f.wasp && f.at.distance(game.net) < RING + 2.0);
                let hit = near.is_some_and(|at| at.distance(game.net) < RING * 0.6) && !wasp && !game.held;
                game.step(Vec2::new(way.x, -way.y), hit, 1.0 / 30.0, &mut news);
            }
            assert!(game.score >= GOOD, "seed {seed}: {} points in {} s", game.score, game.time);
            let (mut wild, mut news) = (Flies::new(seed), Vec::new());
            for i in 0..30 * 120 {
                wild.step(Vec2::ZERO, i % 10 < 5, 1.0 / 30.0, &mut news);
            }
            assert!(wild.over && wild.score < GOOD, "{} points", wild.score);
        }
    }

    #[test]
    fn a_wasp_costs_a_life_and_two_at_once_are_worth_more() {
        let (mut game, mut news) = (Flies::new(1), Vec::new());
        game.next = 1e9;
        let fly = |x: f32, wasp: bool| Fly { at: Vec2::new(80.0 + x, 62.0), way: Vec2::ZERO, wasp, age: 1.0, stays: 4.0 };
        game.flies = vec![fly(-3.0, false), fly(3.0, false)];
        game.step(Vec2::ZERO, false, 0.01, &mut news);
        game.step(Vec2::ZERO, true, 0.01, &mut news);
        assert_eq!((news.as_slice(), game.score), ([News::Good(36)].as_slice(), 36));
        game.flies = vec![fly(0.0, true)];
        for i in 0..20 {
            game.step(Vec2::ZERO, i > 15, 0.03, &mut news);
        }
        assert!(news.last() == Some(&News::Crash) && game.lives == LIVES - 1 && game.flies.is_empty());
    }
}
