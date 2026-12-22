//! KEEPER'S LIGHT, the game in the cabinet: a lighthouse on a reef at night. Turn the beam and hold it on the ships until they see the
//! rocks and turn away. Ghost ships drink the lamp's oil when they are lit, and fade when they are left alone.

use crate::{Chance, font};
use glam::Vec2;

pub const WIDE: usize = 160;
pub const HIGH: usize = 120;
const MIDDLE: Vec2 = Vec2::new(80.0, 64.0);
/// Ships come over this oval and founder on the reef.
const RIM: Vec2 = Vec2::new(76.0, 52.0);
const REEF: f32 = 13.0;
const REACH: f32 = 74.0;
/// Half the beam's width, and with the flare.
const NARROW: f32 = 0.17;
const FLARE: f32 = 0.42;
/// Radians a second the beam turns.
const TURN: f32 = 2.9;
/// Light a ship needs, in seconds.
const SEES: f32 = 0.7;
pub const LIVES: u8 = 3;
/// So many points win the prize.
pub const GOOD: u32 = 250;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fate {
    Coming,
    /// Seconds since.
    Saved(f32),
    Wrecked(f32),
    Faded(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Ship {
    pub at: Vec2,
    pub way: Vec2,
    pub ghost: bool,
    pub lit: f32,
    pub fate: Fate,
    /// The beam is on it now.
    bright: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Saved(u32),
    Ghost,
    Wreck,
    Level(u32),
    Over(u32),
}

#[derive(Clone, Debug)]
pub struct Keeper {
    /// Where the beam points: 0 up, to the right.
    pub beam: f32,
    pub flare: bool,
    /// 0 to 1, for the flare.
    pub oil: f32,
    pub ships: Vec<Ship>,
    pub score: u32,
    pub lives: u8,
    pub level: u32,
    pub over: bool,
    done: u32,
    next: f32,
    time: f32,
    chance: Chance,
}

impl Keeper {
    pub fn new(seed: u64) -> Keeper {
        Keeper {
            beam: 0.0,
            flare: false,
            oil: 1.0,
            ships: Vec::with_capacity(12),
            score: 0,
            lives: LIVES,
            level: 1,
            over: false,
            done: 0,
            next: 1.0,
            time: 0.0,
            chance: Chance(seed),
        }
    }

    fn beam_way(&self) -> Vec2 {
        Vec2::new(self.beam.sin(), -self.beam.cos())
    }
    fn width(&self) -> f32 {
        if self.flare { FLARE } else { NARROW }
    }
    /// How far the light on a place is from the middle of the beam, as a part of its width; over 1 is dark.
    fn off(&self, at: Vec2) -> f32 {
        let d = at - MIDDLE;
        if d.length() > REACH { 2.0 } else { self.beam_way().angle_to(d).abs() / self.width() }
    }

    fn launch(&mut self) {
        let a = self.chance.between(0.0, std::f32::consts::TAU);
        let at = MIDDLE + Vec2::new(a.sin(), -a.cos()) * RIM;
        let ghosts = if self.level < 2 { 0.0 } else { (0.1 + 0.04 * self.level as f32).min(0.34) };
        let ghost = self.chance.unit() < ghosts;
        self.ships.push(Ship { at, way: Vec2::ZERO, ghost, lit: 0.0, fate: Fate::Coming, bright: false });
        self.next = (3.4 - 0.25 * self.level as f32).max(1.1) * self.chance.between(0.7, 1.2);
    }

    /// `turn` is -1 to 1, to the right; `flare` holds the wide light.
    pub fn step(&mut self, turn: f32, flare: bool, dt: f32, news: &mut Vec<News>) {
        self.time += dt;
        if self.over {
            return;
        }
        self.beam = (self.beam + turn.clamp(-1.5, 1.5) * TURN * dt).rem_euclid(std::f32::consts::TAU);
        self.flare = flare && self.oil > 0.0;
        self.oil = (self.oil + dt * if self.flare { -0.3 } else { 0.035 }).clamp(0.0, 1.0);
        self.next -= dt;
        if self.next <= 0.0 && self.ships.len() < 12 {
            self.launch();
        }
        let speed = 5.5 + 0.7 * self.level as f32;
        let mut ships = std::mem::take(&mut self.ships);
        for s in &mut ships {
            let from = s.at - MIDDLE;
            match &mut s.fate {
                Fate::Coming => {
                    s.bright = self.off(s.at) < 1.0;
                    s.lit = (s.lit + if s.bright { dt } else { -0.25 * dt }).max(0.0);
                    // A little sideways, so that they do not come like on a string.
                    let sway = (self.time * 0.9 + s.at.x * 0.05).sin() * 0.45;
                    s.way = Vec2::from_angle(sway).rotate(-from.normalize_or(Vec2::X));
                    s.at += s.way * speed * dt;
                    if s.lit >= SEES {
                        s.fate = Fate::Saved(0.0);
                        self.done += 1;
                        if s.ghost {
                            self.oil = (self.oil - 0.35).max(0.0);
                            news.push(News::Ghost);
                        } else {
                            // Far out is worth more.
                            let points = 10 + self.level + (from.length() - REEF).max(0.0) as u32 / 6;
                            self.score += points;
                            self.oil = (self.oil + 0.06).min(1.0);
                            news.push(News::Saved(points));
                        }
                    } else if from.length() < REEF {
                        self.done += 1;
                        if s.ghost {
                            s.fate = Fate::Faded(0.0);
                            self.score += 5;
                        } else {
                            s.fate = Fate::Wrecked(0.0);
                            self.lives = self.lives.saturating_sub(1);
                            news.push(News::Wreck);
                        }
                    }
                }
                Fate::Saved(t) => {
                    *t += dt;
                    let out = from.normalize_or(Vec2::X);
                    s.way = (s.way + (out + out.perp() * 0.6) * 2.5 * dt).normalize_or(out);
                    s.at += s.way * 14.0 * dt;
                }
                Fate::Wrecked(t) | Fate::Faded(t) => *t += dt,
            }
        }
        ships.retain(|s| match s.fate {
            Fate::Coming => true,
            Fate::Saved(t) => t < 4.0,
            Fate::Wrecked(t) | Fate::Faded(t) => t < 1.5,
        });
        self.ships = ships;
        let level = 1 + self.done / 6;
        if level > self.level {
            self.level = level;
            news.push(News::Level(level));
        }
        if self.lives == 0 {
            self.over = true;
            news.push(News::Over(self.score));
        }
    }

    /// The whole picture, four bytes a dot.
    pub fn draw(&self, best: u32) -> Vec<u8> {
        let mut c = Screen(vec![255; WIDE * HIGH * 4]);
        let beam = self.beam_way();
        let (sin, cos) = self.width().sin_cos();
        let swell = (self.time * 2.0) as i32;
        for y in 0..HIGH as i32 {
            for x in 0..WIDE as i32 {
                let d = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - MIDDLE;
                // Inside the wedge: beside the middle of the beam by less than its width.
                let (along, beside) = (d.dot(beam), d.perp_dot(beam).abs());
                let lit = along > 0.0 && beside * cos < along * sin && d.length_squared() < REACH * REACH;
                let fleck = hash(x / 3, y + (swell + x / 8) % 3).is_multiple_of(23);
                let ink = match (lit, fleck) {
                    (true, true) => [196, 188, 120],
                    // The edge of the light is every second dot.
                    (true, false) if beside * cos > along * sin * 0.72 && (x + y) % 2 == 0 => [40, 52, 74],
                    (true, false) => [112, 116, 92],
                    (false, true) => [28, 46, 82],
                    (false, false) => [12, 20, 46],
                };
                c.dot(x, y, ink);
            }
        }
        for k in 0..26 {
            let a = k as f32 * 2.4;
            let at = MIDDLE + Vec2::new(a.cos(), a.sin()) * (REEF - 1.0 - (k % 4) as f32 * 2.0);
            c.rect(at.x as i32, at.y as i32, 2, 1 + k % 2, if k % 3 == 0 { [120, 116, 110] } else { [76, 74, 80] });
        }
        let (mx, my) = (MIDDLE.x as i32, MIDDLE.y as i32);
        c.rect(mx - 4, my - 1, 8, 5, [70, 92, 60]);
        c.rect(mx - 2, my - 6, 4, 9, [232, 228, 214]);
        c.rect(mx - 2, my - 3, 4, 2, [196, 52, 44]);
        c.rect(mx - 1, my - 8, 2, 2, [255, 236, 140]);
        for s in &self.ships {
            self.ship(&mut c, s);
        }

        c.rect(0, 0, WIDE as i32, 9, [6, 8, 16]);
        c.text(3, 2, &format!("{:05}", self.score), [255, 236, 140]);
        c.text(46, 2, &format!("BEST {best:05}"), [150, 150, 160]);
        c.text(100, 2, &format!("L{}", self.level), [150, 150, 160]);
        for i in 0..LIVES as i32 {
            c.rect(122 + i * 12, 4, 8, 2, if i < self.lives as i32 { [232, 228, 214] } else { [60, 40, 44] });
            c.rect(125 + i * 12, 2, 1, 2, if i < self.lives as i32 { [232, 228, 214] } else { [60, 40, 44] });
        }
        c.rect(0, HIGH as i32 - 8, WIDE as i32, 8, [6, 8, 16]);
        c.text(3, HIGH as i32 - 7, "OIL", [150, 150, 160]);
        c.rect(18, HIGH as i32 - 6, 60, 3, [44, 40, 36]);
        c.rect(18, HIGH as i32 - 6, (60.0 * self.oil) as i32, 3, if self.oil > 0.25 { [240, 170, 50] } else { [214, 60, 40] });
        c.text(90, HIGH as i32 - 7, "KEEPER'S LIGHT", [90, 104, 150]);
        if self.over {
            c.rect(30, 42, 100, 34, [6, 8, 16]);
            c.middle(47, "THE LIGHT IS OUT", [214, 60, 40]);
            c.middle(56, &format!("{} POINTS", self.score), [255, 236, 140]);
            c.middle(66, if self.score > best { "A NEW BEST!" } else { "ONCE MORE?" }, [232, 228, 214]);
        } else if self.time < 5.0 && self.level == 1 {
            c.middle(92, "HOLD THE BEAM ON THE SHIPS", [232, 228, 214]);
        }
        c.0
    }

    fn ship(&self, c: &mut Screen, s: &Ship) {
        let (x, y) = (s.at.x as i32, s.at.y as i32);
        let (hull, sail) = match (s.fate, s.ghost) {
            (Fate::Wrecked(t), _) => {
                // It breaks up.
                let apart = (t * 4.0) as i32;
                c.rect(x - 2 - apart, y, 2, 1, [200, 70, 50]);
                c.rect(x + 1 + apart, y + 1, 2, 1, [200, 70, 50]);
                return;
            }
            (Fate::Faded(t), _) if (t * 10.0) as i32 % 2 == 0 => return,
            (Fate::Faded(_), _) => ([90, 70, 130], [120, 100, 170]),
            (Fate::Saved(_), true) | (Fate::Coming, true) if s.bright || s.fate != Fate::Coming => ([170, 110, 220], [214, 170, 255]),
            // In the dark a ghost gives itself away by a faint shimmer.
            (_, true) => ([64, 62, 92], if (self.time * 3.0) as i32 % 3 == 0 { [130, 90, 170] } else { [92, 96, 120] }),
            (Fate::Saved(_), _) => ([90, 170, 100], [200, 240, 200]),
            (Fate::Coming, _) if s.bright => ([190, 120, 70], [255, 252, 236]),
            (Fate::Coming, _) => ([70, 58, 60], [104, 108, 128]),
        };
        c.rect(x - 3, y, 7, 2, hull);
        c.rect(x, y - 4, 1, 4, hull);
        let lee = if s.way.x < 0.0 { -2 } else { 1 };
        c.rect(x + lee, y - 4, 2, 3, sail);
        if s.fate == Fate::Coming && s.lit > 0.0 {
            c.rect(x - 3, y + 3, (7.0 * (s.lit / SEES).min(1.0)) as i32, 1, [120, 230, 120]);
        }
    }
}

fn hash(x: i32, y: i32) -> u32 {
    let h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    (h ^ (h >> 15)).wrapping_mul(0xC2B2_AE3D) >> 8
}

struct Screen(Vec<u8>);
impl Screen {
    fn dot(&mut self, x: i32, y: i32, ink: [u8; 3]) {
        if (0..WIDE as i32).contains(&x) && (0..HIGH as i32).contains(&y) {
            let i = (y as usize * WIDE + x as usize) * 4;
            self.0[i..i + 3].copy_from_slice(&ink);
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, ink: [u8; 3]) {
        for j in y..y + h {
            for i in x..x + w {
                self.dot(i, j, ink);
            }
        }
    }
    fn text(&mut self, x: i32, y: i32, text: &str, ink: [u8; 3]) {
        for (column, row, long) in font::runs(text) {
            self.rect(x + column as i32, y + row as i32, long as i32, 1, ink);
        }
    }
    fn middle(&mut self, y: i32, text: &str, ink: [u8; 3]) {
        self.text((WIDE as i32 - font::width(text) as i32) / 2, y, text, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    /// Turns the beam to the nearest ship that is no ghost.
    fn keeper(game: &Keeper) -> f32 {
        let near = game.ships.iter().filter(|s| s.fate == Fate::Coming && !s.ghost);
        let next = near.min_by(|a, b| a.at.distance(MIDDLE).total_cmp(&b.at.distance(MIDDLE)));
        next.map_or(0.0, |s| (game.beam_way().angle_to(s.at - MIDDLE) * 6.0).clamp(-1.0, 1.0))
    }

    #[test]
    fn the_game_ends_when_nobody_keeps_the_light() {
        let (mut game, mut news) = (Keeper::new(4), Vec::new());
        for _ in 0..30 * 200 {
            game.step(0.0, false, DT, &mut news);
        }
        assert!(game.over && game.lives == 0);
        assert_eq!(news.iter().filter(|n| **n == News::Wreck).count(), LIVES as usize);
        assert_eq!(news.last(), Some(&News::Over(game.score)));
    }

    #[test]
    fn a_good_keeper_wins_the_prize_and_ghosts_drink_the_oil() {
        let play = || {
            let (mut game, mut news) = (Keeper::new(9), Vec::new());
            for _ in 0..30 * 90 {
                let turn = keeper(&game);
                game.step(turn, false, DT, &mut news);
            }
            (game.score, game.lives, game.level)
        };
        let (score, _, level) = play();
        assert!(score >= GOOD && level > 2, "{score} points, level {level}");
        assert_eq!(play().0, score);
        let (mut game, mut news) = (Keeper::new(1), Vec::new());
        game.next = 1e9;
        for _ in 0..60 {
            game.step(0.0, true, DT, &mut news);
        }
        assert!((game.oil - 0.4).abs() < 0.03, "{}", game.oil);
        let at = MIDDLE - Vec2::Y * 40.0;
        game.ships.push(Ship { at, way: Vec2::ZERO, ghost: true, lit: 0.0, fate: Fate::Coming, bright: false });
        for _ in 0..30 {
            game.step(0.0, false, DT, &mut news);
        }
        assert!(news.contains(&News::Ghost) && game.score == 0 && game.oil < 0.15);
    }

    #[test]
    fn the_picture_is_whole_and_shows_the_beam() {
        let game = Keeper::new(1);
        let dots = game.draw(120);
        assert_eq!(dots.len(), WIDE * HIGH * 4);
        assert!(dots.chunks(4).all(|d| d[3] == 255));
        // Up is light, down is dark.
        let sum = |x: usize, y: usize| dots[(y * WIDE + x) * 4..][..3].iter().map(|v| *v as u32).sum::<u32>();
        assert!(sum(80, 30) > 2 * sum(80, 100));
    }
}
