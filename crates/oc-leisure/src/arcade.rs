//! The four cabinets of the arcade, each with a game of its own.

mod flies;
mod harbour;
mod keeper;
mod roofs;

use crate::font;
use glam::Vec2;

pub const WIDE: usize = 160;
pub const HIGH: usize = 120;
const LIVES: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Good(u32),
    Bad,
    Crash,
    Level(u32),
    Over(u32),
}

/// A game in a cabinet. It is the same again from the same seed.
pub trait Cabinet: Send + Sync {
    /// The stick is -1 to 1, x to the right and y up; `main` holds the button. When it is over, that has been told once.
    fn step(&mut self, stick: Vec2, main: bool, dt: f32, news: &mut Vec<News>);
    /// The whole picture, four bytes a dot.
    fn draw(&self, best: u32) -> Vec<u8>;
}

pub struct Title {
    pub name: &'static str,
    /// In the player's book.
    pub key: &'static str,
    /// So many points win the prize.
    pub good: u32,
    pub help: &'static str,
    pub new: fn(u64) -> Box<dyn Cabinet>,
}
/// From the left.
pub const TITLES: [Title; crate::places::CABINETS.len()] = [
    Title {
        name: "KEEPER'S LIGHT",
        key: "arcade",
        good: keeper::GOOD,
        help: "{left}, {right}: turn the beam   {fire}: flare, burns oil",
        new: |seed| Box::new(keeper::Keeper::new(seed)),
    },
    Title {
        name: "HARBOUR RUN",
        key: "harbour",
        good: harbour::GOOD,
        help: "{left}, {right}: steer   {fire}: full speed   Between the red and the green buoy",
        new: |seed| Box::new(harbour::Harbour::new(seed)),
    },
    Title {
        name: "ROOFTOPS",
        key: "roofs",
        good: roofs::GOOD,
        help: "{fire}: jump, hold it to go higher   {left}, {right}: slower, faster",
        new: |seed| Box::new(roofs::Roofs::new(seed)),
    },
    Title {
        name: "FIREFLIES",
        key: "flies",
        good: flies::GOOD,
        help: "Move the net   {fire}: catch   Leave the wasps alone",
        new: |seed| Box::new(flies::Flies::new(seed)),
    },
];

fn hash(x: i32, y: i32) -> u32 {
    let h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    (h ^ (h >> 15)).wrapping_mul(0xC2B2_AE3D) >> 8
}

/// Four bytes a dot.
struct Screen(Vec<u8>);
impl Default for Screen {
    fn default() -> Screen {
        Screen(vec![255; WIDE * HIGH * 4])
    }
}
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
    /// Points, the best, the level and the lives, over the picture.
    fn top(&mut self, score: u32, best: u32, level: u32, lives: u8) {
        self.rect(0, 0, WIDE as i32, 9, [6, 8, 16]);
        self.text(3, 2, &format!("{score:05}"), [255, 236, 140]);
        self.text(46, 2, &format!("BEST {best:05}"), [150, 150, 160]);
        self.text(100, 2, &format!("L{level}"), [150, 150, 160]);
        for i in 0..LIVES as i32 {
            let ink = if i < lives as i32 { [232, 228, 214] } else { [60, 40, 44] };
            self.rect(122 + i * 12, 4, 8, 2, ink);
            self.rect(125 + i * 12, 2, 1, 2, ink);
        }
    }
    /// A bar with its name along the foot, and the game's own on the right.
    fn foot(&mut self, bar: &str, fill: f32, name: &str) {
        let y = HIGH as i32 - 8;
        self.rect(0, y, WIDE as i32, 8, [6, 8, 16]);
        self.text(3, y + 1, bar, [150, 150, 160]);
        let x = 6 + font::width(bar) as i32;
        self.rect(x, y + 2, 60, 3, [44, 40, 36]);
        self.rect(x, y + 2, (60.0 * fill.clamp(0.0, 1.0)) as i32, 3, if fill > 0.25 { [240, 170, 50] } else { [214, 60, 40] });
        self.text(WIDE as i32 - 3 - font::width(name) as i32, y + 1, name, [90, 104, 150]);
    }
    fn end(&mut self, why: &str, score: u32, best: u32) {
        self.rect(30, 42, 100, 34, [6, 8, 16]);
        self.middle(47, why, [214, 60, 40]);
        self.middle(56, &format!("{score} POINTS"), [255, 236, 140]);
        self.middle(66, if score > best { "A NEW BEST!" } else { "ONCE MORE?" }, [232, 228, 214]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cabinet_ends_by_itself_draws_whole_pictures_and_plays_alike_from_one_seed() {
        for t in &TITLES {
            let play = || {
                let (mut game, mut news) = ((t.new)(7), Vec::new());
                let first = game.draw(0);
                assert!(first.len() == WIDE * HIGH * 4 && first.chunks(4).all(|d| d[3] == 255), "{}", t.name);
                for i in 0..30 * 240 {
                    let way = (i as f32 * 0.02).sin();
                    game.step(Vec2::new(way, -way), i % 40 < 12, 1.0 / 30.0, &mut news);
                }
                assert_ne!(game.draw(0), first);
                assert_eq!(news.iter().filter(|n| matches!(n, News::Over(_))).count(), 1, "{}", t.name);
                assert!(matches!(news.last(), Some(News::Over(_))));
                news
            };
            assert_eq!(play(), play());
        }
    }
}
