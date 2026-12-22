//! What stands on the picture of a sequence: the bars above and below, what is said, title cards, the black between, and the ring of
//! the key that skips it.

use crate::{
    canvas::{AMBER, Area, Canvas, DARK, DIM, FAINT, LINE, PANEL, WHITE, cut, width, wrap},
    view::{LineShown, draw_line},
};

/// Everything in small steps, so that a picture that stays the same is not drawn again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FilmShown {
    /// The bars, 0 to 16: how far they have come in.
    pub bars: u8,
    /// 0 to 32.
    pub black: u8,
    pub line: LineShown,
    pub card: Option<CardShown>,
    /// 0 to [`RING`], and what to hold.
    pub ring: u8,
    pub hint: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardShown {
    pub text: String,
    pub under: String,
    /// The game's own name stands over it.
    pub title: bool,
    /// How much of it is there, 0 to 16.
    pub there: u8,
}

/// Dots round the skip ring.
pub const RING: u8 = 24;
/// The picture between the bars is so many times as wide as high.
const WIDE: f32 = 2.15;

/// How high each bar is when it is all in.
pub fn bar(w: i32, h: i32) -> i32 {
    ((h as f32 - w as f32 / WIDE) / 2.0).max(h as f32 * 0.07) as i32
}

impl FilmShown {
    pub fn draw(&self, c: &mut Canvas) {
        let all = c.whole();
        c.wipe(all);
        let black = [DARK[0], DARK[1], DARK[2], (self.black as u32 * 255 / 32) as u8];
        c.rect(all, black);
        let high = bar(all.w, all.h);
        let bars = high * self.bars as i32 / 16;
        for y in [0, all.h - bars] {
            c.wipe(Area::new(0, y, all.w, bars));
            c.rect(Area::new(0, y, all.w, bars), DARK);
        }
        if let Some(card) = &self.card {
            card.draw(c);
        }
        let room = (all.w - 40).min(400);
        // Its last row is on the lower bar, and longer ones reach up into the picture.
        draw_line(c, Area::new((all.w - room) / 2, all.h - high - 3 * LINE - 4, room, 3 * LINE + 3 + LINE), &self.line);
        if !self.hint.is_empty() {
            self.ring(c, high);
        }
    }

    fn ring(&self, c: &mut Canvas, high: i32) {
        let (w, h) = (c.width as i32, c.height as i32);
        let (x, y) = (w - 16, h - (high / 2).max(10));
        for k in 0..RING {
            let turn = k as f32 / RING as f32 * std::f32::consts::TAU;
            let at = |r: f32| (x + (turn.sin() * r).round() as i32, y - (turn.cos() * r).round() as i32);
            let ink = if k < self.ring { AMBER } else { FAINT };
            for r in [6.0, 7.0] {
                let (x, y) = at(r);
                c.dot(x, y, ink);
            }
        }
        let text = cut(&self.hint, w / 2);
        let (wide, left) = (width(&text), x - 12 - width(&text));
        c.rect(Area::new(left - 3, y - 6, wide + 6, 12), PANEL);
        c.text(left, y - 3, &text, 1, if self.ring > 0 { WHITE } else { DIM });
    }
}

impl CardShown {
    fn draw(&self, c: &mut Canvas) {
        let (w, h) = (c.width as i32, c.height as i32);
        let fade = |mut ink: [u8; 4]| {
            ink[3] = (ink[3] as u32 * self.there as u32 / 16) as u8;
            ink
        };
        let mut y = h * 40 / 100;
        if self.title {
            let size = if h < 240 { 4 } else { 6 };
            for (grow, ink) in [(1, DARK), (0, AMBER)] {
                c.text(w / 2 - width("OPENCITY") * size / 2 + grow, h * 30 / 100 + grow, "OPENCITY", size, fade(ink));
            }
            y = h * 30 / 100 + size * 7 + 10;
        }
        let size = if self.title { 1 } else { 3 };
        // Over a rule, as on a form.
        for line in wrap(&self.text, (w - 40) / size) {
            c.text(w / 2 - width(&line) * size / 2 + 1, y + 1, &line, size, fade(DARK));
            c.text(w / 2 - width(&line) * size / 2, y, &line, size, fade(WHITE));
            y += LINE * size;
        }
        if !self.under.is_empty() {
            let wide = width(&self.under).max(60);
            c.rect(Area::new(w / 2 - wide / 2, y - 2, wide, 1), fade(AMBER));
            c.text(w / 2 - width(&self.under) / 2 + 1, y + 5, &self.under, 1, fade(DARK));
            c.text(w / 2 - width(&self.under) / 2, y + 4, &self.under, 1, fade(WHITE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cover(c: &Canvas, x: usize, y: usize) -> u8 {
        c.dots[(y * c.width + x) * 4 + 3]
    }

    #[test]
    fn bars_line_card_and_ring_fit_every_picture() {
        for (w, h) in [(320, 180), (480, 270), (640, 360), (640, 400)] {
            let mut c = Canvas::new(w, h);
            let line =
                LineShown { who: "Stroud".into(), text: "Forty-one thousand. Not that I am the one who is counting it, you see.".into() };
            let mut shown = FilmShown { bars: 16, line, ..Default::default() };
            shown.draw(&mut c);
            assert_eq!((cover(&c, 2, 2), cover(&c, 2, h - 2), cover(&c, 2, h / 2)), (255, 255, 0), "{w} x {h}");
            let before = c.dots.clone();
            shown.ring = RING / 2;
            shown.hint = "Hold Space to skip".into();
            shown.draw(&mut c);
            assert_ne!(before, c.dots);
            shown.card = Some(CardShown { text: "FINAL NOTICE".into(), under: "Act One".into(), title: false, there: 16 });
            shown.black = 32;
            shown.draw(&mut c);
            assert!((0..w).all(|x| cover(&c, x, h / 2) == 255), "black is black");
        }
    }
}
