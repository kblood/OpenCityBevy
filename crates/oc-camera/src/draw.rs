//! The pictures strangers post, drawn by us: small, few colours, no two quite alike.

use crate::{lines::Topic, luck::Luck, snap::Snap};

pub const W: u32 = 128;
pub const H: u32 = 72;
const GROUND: i32 = 58;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Drawing {
    Skyline,
    Night,
    Rain,
    Lightning,
    Fog,
    Sun,
    Dark,
    Smoke,
    Police,
    /// On four legs.
    Beast,
    Bird,
}

type Ink = [u8; 3];
const BLACK: Ink = [14, 14, 20];
const LAMP: Ink = [255, 214, 130];

impl Drawing {
    pub const ALL: [Drawing; 11] = [
        Drawing::Skyline,
        Drawing::Night,
        Drawing::Rain,
        Drawing::Lightning,
        Drawing::Fog,
        Drawing::Sun,
        Drawing::Dark,
        Drawing::Smoke,
        Drawing::Police,
        Drawing::Beast,
        Drawing::Bird,
    ];

    pub fn of(topic: Topic, what: &str) -> Option<Drawing> {
        Some(match topic {
            Topic::Chase | Topic::Arrest | Topic::Robbery | Topic::Filmed => Drawing::Police,
            Topic::Crash | Topic::Blast => Drawing::Smoke,
            Topic::Rain => Drawing::Rain,
            Topic::Storm => Drawing::Lightning,
            Topic::Fog => Drawing::Fog,
            Topic::Dawn | Topic::Dusk => Drawing::Sun,
            Topic::Night => Drawing::Night,
            Topic::Blackout => Drawing::Dark,
            Topic::Clear | Topic::Idle => Drawing::Skyline,
            Topic::Animal => {
                let birds = ["bird", "heron", "gull", "swan", "goose", "owl", "eagle", "parrot", "flamingo", "duck", "pelican", "stork"];
                let what = what.to_lowercase();
                if birds.iter().any(|b| what.contains(b)) { Drawing::Bird } else { Drawing::Beast }
            }
            Topic::Escape | Topic::Hospital | Topic::Shots | Topic::CarTaken | Topic::LightBack => return None,
        })
    }

    pub fn draw(self, seed: u64) -> Snap {
        let mut p = Paint { snap: Snap::new(W, H), luck: Luck::of(&[seed, self as u64]) };
        match self {
            Drawing::Skyline => {
                p.sky([96, 150, 210], [200, 220, 230]);
                p.houses([110, 116, 136], [78, 84, 104], Some([170, 200, 220]), 0.35);
                p.street([92, 92, 98]);
            }
            Drawing::Night => {
                p.sky([10, 12, 34], [44, 40, 80]);
                p.stars(26);
                p.houses([30, 32, 56], [20, 22, 40], Some(LAMP), 0.3);
                p.street([34, 34, 44]);
                p.lamps();
            }
            Drawing::Rain => {
                p.sky([70, 80, 96], [120, 128, 140]);
                p.houses([80, 88, 104], [58, 64, 80], Some(LAMP), 0.2);
                p.street([60, 66, 78]);
                p.rain(90);
            }
            Drawing::Lightning => {
                p.sky([24, 20, 48], [92, 80, 140]);
                p.houses([36, 32, 58], [22, 20, 38], Some(LAMP), 0.12);
                p.street([40, 38, 56]);
                p.bolt();
                p.rain(50);
            }
            Drawing::Fog => {
                p.sky([170, 176, 180], [196, 198, 198]);
                p.houses([160, 166, 172], [142, 148, 156], None, 0.0);
                p.street([150, 154, 158]);
                p.lamps();
            }
            Drawing::Sun => {
                p.sky([88, 70, 140], [250, 160, 84]);
                let x = p.luck.between(30.0, 98.0) as i32;
                p.disc(x, 44, 9, [255, 226, 140]);
                p.houses([96, 60, 90], [58, 38, 66], Some(LAMP), 0.1);
                p.street([70, 50, 70]);
            }
            Drawing::Dark => {
                p.sky([8, 9, 20], [18, 19, 36]);
                p.stars(60);
                p.houses([12, 12, 22], [7, 7, 14], None, 0.0);
                p.street(BLACK);
                // One candle.
                let (x, y) = (p.luck.between(20.0, 108.0) as i32, p.luck.between(38.0, 52.0) as i32);
                p.disc(x, y, 3, [110, 70, 24]);
                p.rect(x, y, 1, 3, [230, 220, 200]);
                p.rect(x, y - 2, 1, 2, [255, 200, 90]);
            }
            Drawing::Smoke => {
                p.sky([120, 150, 180], [190, 196, 196]);
                p.houses([112, 108, 118], [84, 80, 92], Some([160, 186, 200]), 0.3);
                p.street([80, 80, 86]);
                let x = p.luck.between(40.0, 80.0) as i32;
                let paint = [[190, 60, 50], [60, 110, 170], [210, 170, 60]][p.luck.below(3)];
                p.car(x, paint, false);
                for n in 0..12 {
                    let (dx, r) = (p.luck.between(-2.0, 5.0) as i32, 2 + n / 2);
                    let grey = (62 + n * 7) as u8;
                    p.disc(x + 4 + dx + n, GROUND - 8 - n * 4, r, [grey, grey, grey]);
                }
            }
            Drawing::Police => {
                p.sky([16, 18, 44], [56, 48, 88]);
                p.houses([40, 40, 66], [26, 26, 46], Some(LAMP), 0.2);
                p.street([44, 44, 56]);
                let x = p.luck.between(20.0, 70.0) as i32;
                p.disc(x + 12, GROUND - 12, 10, [40, 60, 150]);
                p.car(x, [226, 230, 236], true);
                p.lamps();
            }
            Drawing::Beast => {
                p.sky([130, 170, 190], [214, 216, 190]);
                p.houses([140, 146, 140], [112, 120, 112], None, 0.0);
                p.street([104, 132, 84]);
                p.beast();
            }
            Drawing::Bird => {
                p.sky([120, 176, 214], [220, 226, 214]);
                p.houses([150, 160, 170], [126, 134, 146], None, 0.0);
                p.street([108, 104, 98]);
                p.bird();
            }
        }
        p.snap
    }
}

struct Paint {
    snap: Snap,
    luck: Luck,
}

impl Paint {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Ink) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.snap.set(xx, yy, c);
            }
        }
    }
    fn disc(&mut self, x: i32, y: i32, r: i32, c: Ink) {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r + r / 2 {
                    self.snap.set(x + dx, y + dy, c);
                }
            }
        }
    }
    /// Six bands, like the low colours of the game.
    fn sky(&mut self, top: Ink, low: Ink) {
        for y in 0..GROUND {
            let part = (y * 6 / GROUND) as f32 / 5.0;
            let c = std::array::from_fn(|k| (f32::from(top[k]) + (f32::from(low[k]) - f32::from(top[k])) * part) as u8);
            self.rect(0, y, W as i32, 1, c);
        }
    }
    fn stars(&mut self, many: usize) {
        for _ in 0..many {
            let (x, y) = (self.luck.below(W as usize) as i32, self.luck.below(34) as i32);
            self.snap.set(x, y, [210, 214, 235]);
        }
    }
    fn houses(&mut self, far: Ink, near: Ink, window: Option<Ink>, lit: f32) {
        for (ink, low, high, windows) in [(far, 20.0, 44.0, false), (near, 10.0, 30.0, true)] {
            let mut x = -(self.luck.below(8) as i32);
            while x < W as i32 {
                let (w, h) = (self.luck.between(9.0, 22.0) as i32, self.luck.between(low, high) as i32);
                self.rect(x, GROUND - h, w, h, ink);
                if self.luck.unit() < 0.25 {
                    self.rect(x + w / 2, GROUND - h - 4, 1, 4, ink);
                }
                if let Some(c) = window.filter(|_| windows) {
                    for wy in (GROUND - h + 3..GROUND - 4).step_by(5) {
                        for wx in (x + 2..x + w - 2).step_by(4) {
                            if self.luck.unit() < lit {
                                self.rect(wx, wy, 2, 2, c);
                            }
                        }
                    }
                }
                x += w + self.luck.below(3) as i32;
            }
        }
    }
    fn street(&mut self, c: Ink) {
        self.rect(0, GROUND, W as i32, H as i32 - GROUND, c);
        let mark = c.map(|v| v.saturating_add(40));
        for x in (4..W as i32).step_by(18) {
            self.rect(x, GROUND + 7, 9, 1, mark);
        }
    }
    fn lamps(&mut self) {
        for x in [16, 60, 104] {
            self.rect(x, GROUND - 18, 1, 18, BLACK);
            self.rect(x, GROUND - 18, 5, 1, BLACK);
            self.disc(x + 5, GROUND - 16, 2, LAMP);
        }
    }
    fn rain(&mut self, many: usize) {
        for _ in 0..many {
            let (x, y) = (self.luck.below(W as usize) as i32, self.luck.below(H as usize) as i32);
            for n in 0..4 {
                self.snap.set(x - n / 2, y + n, [176, 192, 212]);
            }
        }
    }
    fn bolt(&mut self) {
        let mut x = self.luck.between(34.0, 94.0) as i32;
        for y in 0..GROUND - 14 {
            x += self.luck.below(5) as i32 - 2;
            self.rect(x, y, 2, 1, [250, 246, 255]);
            if y == 18 {
                let mut side = x;
                for n in 0..12 {
                    side += self.luck.below(3) as i32;
                    self.snap.set(side, y + n, [208, 200, 250]);
                }
            }
        }
    }
    fn car(&mut self, x: i32, paint: Ink, police: bool) {
        self.rect(x, GROUND - 3, 26, 6, paint);
        self.rect(x + 6, GROUND - 8, 13, 5, paint);
        self.rect(x + 7, GROUND - 7, 5, 4, [40, 52, 66]);
        self.rect(x + 13, GROUND - 7, 5, 4, [40, 52, 66]);
        self.disc(x + 6, GROUND + 3, 2, BLACK);
        self.disc(x + 20, GROUND + 3, 2, BLACK);
        if police {
            self.rect(x, GROUND - 1, 26, 2, [44, 70, 150]);
            self.rect(x + 10, GROUND - 10, 3, 2, [90, 150, 255]);
            self.rect(x + 13, GROUND - 10, 3, 2, [255, 80, 80]);
        }
    }
    fn beast(&mut self) {
        let coat = [[120, 84, 52], [96, 92, 88], [176, 120, 62], [60, 52, 50]][self.luck.below(4)];
        let dark = coat.map(|v: u8| v / 2);
        let (x, y) = (self.luck.between(36.0, 62.0) as i32, GROUND + 4);
        for (dx, c) in [(3, dark), (6, coat), (24, dark), (27, coat)] {
            self.rect(x + dx, y - 9, 2, 9, c);
        }
        self.rect(x + 2, y - 19, 28, 11, coat);
        self.rect(x + 27, y - 27, 5, 12, coat);
        self.rect(x + 28, y - 30, 10, 7, coat);
        self.snap.set(x + 34, y - 28, BLACK);
        self.rect(x + 28, y - 33, 2, 3, dark);
        self.rect(x, y - 18, 2, 7, dark);
        if self.luck.unit() < 0.5 {
            // Horns.
            self.rect(x + 31, y - 35, 1, 5, [226, 216, 190]);
            self.rect(x + 34, y - 34, 1, 4, [226, 216, 190]);
        }
    }
    fn bird(&mut self) {
        let coat = [[236, 236, 236], [150, 160, 176], [240, 160, 170], [90, 80, 70]][self.luck.below(4)];
        let (x, y) = (self.luck.between(46.0, 74.0) as i32, GROUND + 4);
        let leg = [220, 140, 50];
        self.rect(x + 5, y - 10, 1, 10, leg);
        self.rect(x + 9, y - 10, 1, 10, leg);
        self.disc(x + 7, y - 15, 6, coat);
        self.rect(x - 4, y - 16, 6, 3, coat);
        self.rect(x + 11, y - 27, 3, 12, coat);
        self.disc(x + 13, y - 28, 3, coat);
        self.rect(x + 16, y - 28, 6, 2, leg);
        self.snap.set(x + 14, y - 29, BLACK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_drawing_shows_something_and_differs_by_its_seed() {
        for d in Drawing::ALL {
            let snap = d.draw(1);
            assert_eq!((snap.w, snap.h, snap.rgb.len()), (W, H, (W * H * 3) as usize));
            let inks: BTreeSet<&[u8]> = snap.rgb.chunks_exact(3).collect();
            assert!((5..200).contains(&inks.len()), "{d:?} has {} colours", inks.len());
            assert_eq!(snap, d.draw(1));
            assert_ne!(snap, d.draw(2), "{d:?}");
        }
        assert_eq!(Drawing::of(Topic::Animal, "A grey heron"), Some(Drawing::Bird));
        assert_eq!(Drawing::of(Topic::Animal, "a boar"), Some(Drawing::Beast));
    }
}
