//! ROOFTOPS: a run over the city's roofs in the evening. Jump the gaps, the chimneys and the pigeons' lofts, and pick up the lamps.

use super::{Cabinet, HIGH, LIVES, News, Screen, WIDE, hash};
use crate::Chance;
use glam::Vec2;

pub const GOOD: u32 = 250;
const COLUMN: f32 = 40.0;
/// The street, where a fall ends.
const STREET: f32 = 112.0;
const FALLS: f32 = 330.0;
/// A held button makes the first part of a jump lighter.
const LIGHT: f32 = 0.42;
const LEAPS: f32 = 104.0;
/// Pressed so shortly before the landing it still counts, and so shortly after the edge one can still jump.
const EARLY: f32 = 0.12;
const LATE: f32 = 0.09;
const HALF: f32 = 3.0;

#[derive(Clone, Copy, Debug)]
struct Roof {
    from: f32,
    to: f32,
    /// Down the screen.
    top: f32,
    ink: usize,
    /// Where a chimney stands on it.
    chimney: Option<f32>,
}
const CHIMNEY: (f32, f32) = (3.0, 9.0);

pub struct Roofs {
    /// How far one has run, and the height of the feet, down the screen.
    run: f32,
    y: f32,
    fall: f32,
    wish: f32,
    air: f32,
    held: bool,
    roofs: Vec<Roof>,
    lamps: Vec<(Vec2, bool)>,
    score: u32,
    counted: u32,
    lives: u8,
    level: u32,
    safe: f32,
    time: f32,
    over: bool,
    chance: Chance,
}
impl Roofs {
    pub fn new(seed: u64) -> Roofs {
        let first = Roof { from: -80.0, to: 170.0, top: 80.0, ink: 0, chimney: None };
        let mut out = Roofs {
            run: 0.0,
            y: 80.0,
            fall: 0.0,
            wish: 9.0,
            air: 0.0,
            held: false,
            roofs: vec![first],
            lamps: Vec::new(),
            score: 0,
            counted: 0,
            lives: LIVES,
            level: 1,
            safe: 0.0,
            time: 0.0,
            over: false,
            chance: Chance(seed),
        };
        out.build();
        out
    }
    fn pace(&self, stick: f32) -> f32 {
        (56.0 + 5.0 * self.level as f32).min(100.0) * (1.0 + 0.22 * stick.clamp(-1.0, 1.0))
    }
    /// More roofs, up to a little beyond the picture. Every gap can be jumped at the plain speed.
    fn build(&mut self) {
        while let Some(last) = self.roofs.last().copied().filter(|r| r.to < self.run + 2.0 * WIDE as f32) {
            let top = (last.top + self.chance.between(-17.0, 24.0)).clamp(46.0, 98.0);
            let wide = if top < last.top - 8.0 { 0.42 } else { 0.58 };
            let gap = self.pace(0.0) * self.chance.between(0.26, wide);
            let from = last.to + gap;
            let long = self.chance.between(70.0, 150.0);
            let chimney = (long > 100.0 && self.chance.unit() < 0.25 + 0.08 * self.level as f32).then_some(from + long * 0.6);
            let ink = self.chance.roll() as usize % ROOFS.len();
            self.roofs.push(Roof { from, to: from + long, top, ink, chimney });
            // Lamps over the gap, or along the roof.
            if self.chance.unit() < 0.6 {
                self.lamps.push((Vec2::new(last.to + gap * 0.5, last.top.min(top) - 20.0), false));
            }
            for k in 0..(self.chance.roll() % 3) as usize {
                self.lamps.push((Vec2::new(from + 16.0 + 14.0 * k as f32, top - 7.0), false));
            }
        }
    }
    fn under(&self) -> Option<Roof> {
        self.roofs.iter().copied().find(|r| self.run + HALF > r.from && self.run - HALF < r.to)
    }
    fn stumble(&mut self, news: &mut Vec<News>) {
        self.lives = self.lives.saturating_sub(1);
        news.push(News::Crash);
        // Back on the next roof's near end, if there is a run left.
        let next = self.roofs.iter().copied().find(|r| r.to > self.run + 30.0);
        if let Some(r) = next {
            self.run = self.run.max(r.from + 8.0);
            (self.y, self.fall, self.air) = (r.top, 0.0, 0.0);
        }
        self.safe = 1.5;
    }
}

impl Cabinet for Roofs {
    fn step(&mut self, stick: Vec2, main: bool, dt: f32, news: &mut Vec<News>) {
        self.time += dt;
        if self.over {
            return;
        }
        self.safe = (self.safe - dt).max(0.0);
        self.wish = if main && !self.held { 0.0 } else { self.wish + dt };
        self.held = main;
        // In short steps, or a slow picture would jump another way.
        let mut left = dt;
        while left > 0.0 {
            let dt = left.min(1.0 / 60.0);
            left -= 1.0 / 60.0;
            self.run += self.pace(stick.x) * dt;
            let before = self.y;
            if self.air > 0.0 || self.under().is_none() {
                self.air += dt;
                self.fall += FALLS * if self.held && self.fall < 0.0 { LIGHT } else { 1.0 } * dt;
                self.y += self.fall * dt;
            }
            if self.wish < EARLY && self.air < LATE {
                (self.fall, self.air, self.wish) = (-LEAPS, LATE, 9.0);
                self.y -= 0.01;
            }
            let Some(roof) = self.under() else { continue };
            if self.fall >= 0.0 && before <= roof.top + 2.0 && self.y >= roof.top {
                (self.y, self.fall, self.air) = (roof.top, 0.0, 0.0);
            }
            let wall = self.y > roof.top + 3.0;
            let near = roof.chimney.is_some_and(|x| (x - self.run).abs() < HALF + CHIMNEY.0 && self.y > roof.top - CHIMNEY.1);
            if wall || near && self.safe == 0.0 {
                self.stumble(news);
                break;
            }
        }
        if self.y > STREET {
            self.stumble(news);
        }
        let me = Vec2::new(self.run, self.y - 6.0);
        for lamp in self.lamps.iter_mut().filter(|l| !l.1 && (l.0 - me).abs().cmplt(Vec2::new(7.0, 9.0)).all()) {
            lamp.1 = true;
            self.score += 10;
            news.push(News::Good(10));
        }
        // A point for every few steps, too.
        let far = (self.run / 32.0) as u32;
        self.score += far - self.counted;
        self.counted = far;
        let level = 1 + (self.run / 700.0) as u32;
        if level > self.level {
            self.level = level;
            news.push(News::Level(level));
        }
        self.roofs.retain(|r| r.to > self.run - COLUMN - 10.0);
        self.lamps.retain(|l| !l.1 && l.0.x > self.run - COLUMN - 10.0);
        self.build();
        if self.lives == 0 {
            self.over = true;
            news.push(News::Over(self.score));
        }
    }

    fn draw(&self, best: u32) -> Vec<u8> {
        let mut c = Screen::default();
        for y in 0..HIGH as i32 {
            let t = (y as f32 / STREET).min(1.0);
            let sky = Vec2::new(t, 1.0 - t);
            let mix = |a: f32, b: f32| (a * sky.y + b * sky.x) as u8;
            c.rect(0, y, WIDE as i32, 1, [mix(44.0, 232.0), mix(34.0, 128.0), mix(86.0, 92.0)]);
        }
        c.rect(118, 24, 12, 12, [250, 214, 140]);
        c.rect(120, 22, 8, 16, [250, 214, 140]);
        // The towers behind go by more slowly.
        let far = (self.run * 0.3) as i32;
        for k in far / 22 - 1..far / 22 + 9 {
            let (x, high) = (k * 22 - far, 26 + (hash(k, 3) % 34) as i32);
            c.rect(x, STREET as i32 - high, 17, high, [86, 58, 100]);
            for w in 0..high / 7 {
                if !hash(k, w + 9).is_multiple_of(3) {
                    c.rect(x + 3 + (hash(k, w) % 9) as i32, STREET as i32 - high + 3 + w * 7, 2, 2, [240, 190, 110]);
                }
            }
        }
        let left = self.run - COLUMN;
        for r in &self.roofs {
            let (x, w, y) = ((r.from - left) as i32, (r.to - r.from) as i32, r.top as i32);
            let ink = ROOFS[r.ink];
            c.rect(x, y, w, HIGH as i32 - y, ink.map(|v| v / 2 + 8));
            c.rect(x, y, w, 3, ink);
            for i in 0..w / 12 {
                for j in 0..(STREET as i32 - y) / 11 {
                    let lit = hash(i + r.from as i32, j).is_multiple_of(4);
                    c.rect(x + 4 + i * 12, y + 7 + j * 11, 4, 5, if lit { [250, 208, 120] } else { [30, 28, 44] });
                }
            }
            if let Some(at) = r.chimney {
                let x = (at - left) as i32;
                c.rect(x - 3, y - 8, 6, 8, [132, 64, 52]);
                c.rect(x - 4, y - 9, 8, 2, [90, 44, 40]);
            }
        }
        for (at, _) in self.lamps.iter().filter(|l| !l.1) {
            let (x, y) = ((at.x - left) as i32, at.y as i32 + ((self.time * 5.0 + at.x).sin() * 1.4) as i32);
            c.rect(x - 2, y - 2, 4, 5, [255, 236, 140]);
            c.rect(x - 1, y - 3, 2, 1, [140, 100, 60]);
        }
        if self.safe == 0.0 || (self.time * 12.0) as i32 % 2 == 0 {
            let (x, y) = (COLUMN as i32, self.y as i32);
            let stride = (self.run / 6.0) as i32 % 2;
            let legs = if self.air > 0.0 { [(-3, 2), (2, 3)] } else { [[(-2, 3), (1, 2)], [(-1, 2), (0, 3)]][stride as usize] };
            for (at, long) in legs {
                c.rect(x + at, y - long, 1, long, [36, 40, 66]);
            }
            c.rect(x - 2, y - 8, 4, 5, [206, 60, 60]);
            c.rect(x - 1, y - 11, 3, 3, [240, 196, 160]);
            c.rect(x - 2, y - 12, 4, 1, [60, 40, 34]);
            c.rect(x - 5, y - 8 + stride, 3, 1, [250, 224, 120]);
        }
        c.top(self.score, best, self.level, self.lives);
        c.foot("RUN", self.run % 700.0 / 700.0 + 0.26 * f32::from(self.run % 700.0 < 182.0), "ROOFTOPS");
        if self.over {
            c.end("NO ROOF LEFT", self.score, best);
        } else if self.time < 3.0 {
            c.middle(34, "JUMP THE GAPS", [255, 248, 230]);
        }
        c.0
    }
}
const ROOFS: [[u8; 3]; 4] = [[170, 88, 70], [96, 108, 140], [128, 116, 96], [104, 132, 112]];

#[cfg(test)]
mod tests {
    use super::*;

    /// Jumps shortly before the edge or a chimney, and holds the button as long as it goes up.
    fn runner(g: &Roofs) -> bool {
        if g.air > 0.0 {
            // Over a chimney only as high as it takes.
            let low = g.under().is_some_and(|r| r.chimney.is_some_and(|x| (x - g.run).abs() < 25.0) && g.y < r.top - 10.0);
            return g.fall < 0.0 && !low && g.air < 0.4 + 0.02 * g.level as f32;
        }
        let Some(r) = g.under() else { return true };
        r.to - g.run < 5.0 || r.chimney.is_some_and(|x| (0.0..15.0 + 2.0 * g.pace(0.0) / 11.0).contains(&(x - g.run)))
    }

    #[test]
    fn every_roof_can_be_reached_and_a_good_runner_wins_the_prize() {
        for seed in 0..12 {
            let (mut game, mut news) = (Roofs::new(seed), Vec::new());
            while !game.over && game.time < 60.0 {
                let jump = runner(&game);
                game.step(Vec2::ZERO, jump, 1.0 / 30.0, &mut news);
            }
            assert!(game.score >= GOOD && game.run > 2500.0, "seed {seed}: {} points, {} far, {} s", game.score, game.run, game.time);
        }
    }

    #[test]
    fn who_does_not_jump_falls_three_times() {
        let (mut game, mut news) = (Roofs::new(5), Vec::new());
        while !game.over && game.time < 60.0 {
            game.step(Vec2::ZERO, false, 1.0 / 30.0, &mut news);
        }
        assert_eq!(news.iter().filter(|n| **n == News::Crash).count(), LIVES as usize);
        assert!(game.score < GOOD && game.time < 30.0, "{} points in {} s", game.score, game.time);
    }
}
