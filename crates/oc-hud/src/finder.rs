//! What stands round the picture while the player holds up a camera, on the phone or in photo mode: a frame, a few words and the
//! keys. Everything else of the HUD is away.

use crate::{
    canvas::{AMBER, Area, Canvas, DIM, LINE, PANEL, WHITE, cut, width, wrap},
    view::{LineShown, NoticeShown, Places, draw_line, draw_notice},
};

const MARGIN: i32 = 6;
const ROW: i32 = 11;
<<<<<<< HEAD
/// How wide the list of dials is.
const LIST: i32 = 160;
=======
/// How wide the list of dials is: "Colours" and "< Black and white >" side by side with a gap between them.
const LIST: i32 = 152;
>>>>>>> 27c6000e3046dd6207efaa02c46184297f4b9b56
const BAR: [u8; 4] = [10, 11, 18, 150];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FinderShown {
    pub title: String,
    pub right: String,
    /// Name and value of what can be turned.
    pub rows: Vec<(String, String)>,
    pub chosen: usize,
    /// The keys, in the player's own names.
    pub hint: String,
    pub note: String,
    /// 0 to 4: how white it is just after a picture.
    pub flash: u8,
    /// Nothing but the flash.
    pub bare: bool,
    pub line: LineShown,
    pub notice: NoticeShown,
}

/// Where the parts stand.
#[derive(Clone, Debug, PartialEq)]
pub struct FinderPlaces {
    pub top: Area,
    pub bottom: Area,
    pub rows: Vec<Area>,
    pub note: Area,
}

impl FinderShown {
    fn keys(&self, w: i32) -> Vec<String> {
        let mut lines = wrap(&self.hint, w - 2 * MARGIN);
        lines.truncate(3);
        lines
    }

    pub fn places(&self, w: i32, h: i32) -> FinderPlaces {
        let top = Area::new(0, 0, w, 15);
        let tall = self.keys(w).len() as i32 * LINE + 4;
        let bottom = Area::new(0, h - tall, w, tall);
        let note = Area::new(MARGIN, bottom.y - LINE - 3, w - 2 * MARGIN, LINE);
        let first = note.y - 4 - self.rows.len() as i32 * ROW;
        let rows = (0..self.rows.len() as i32).map(|i| Area::new(MARGIN, first + i * ROW, LIST, ROW)).collect();
        FinderPlaces { top, bottom, rows, note }
    }

    pub fn draw(&self, c: &mut Canvas) {
        let (w, h) = (c.width as i32, c.height as i32);
        let whole = c.whole();
        c.wipe(whole);
        if self.flash > 0 {
            c.rect(whole, [255, 255, 255, self.flash.min(4) * 45]);
        }
        if self.bare {
            return;
        }
        let p = self.places(w, h);
        c.rect(p.top, BAR);
        c.rect(p.bottom, BAR);
        let room = w - 2 * MARGIN - width(&self.right) - 8;
        c.text(MARGIN, p.top.y + 4, &cut(&self.title, room), 1, AMBER);
        c.text(w - MARGIN - width(&self.right), p.top.y + 4, &self.right, 1, WHITE);
        for (i, line) in self.keys(w).iter().enumerate() {
            c.text((w - width(line)) / 2, p.bottom.y + 3 + i as i32 * LINE, line, 1, DIM);
        }
        // The corners of the picture and its middle.
        let (x0, y0, x1, y1) = (MARGIN, p.top.h + 5, w - MARGIN, p.bottom.y - 5);
        let ink = [240, 238, 226, 190];
        for (x, y, dx, dy) in [(x0, y0, 0, 0), (x1 - 1, y0, 1, 0), (x0, y1 - 1, 0, 1), (x1 - 1, y1 - 1, 1, 1)] {
            c.rect(Area::new(x - dx * 9, y, 10, 1), ink);
            c.rect(Area::new(x, y - dy * 9 + (1 - dy), 1, 9), ink);
        }
        let (x, y) = (w / 2, (y0 + y1) / 2);
        c.rect(Area::new(x - 3, y, 7, 1), [240, 238, 226, 120]);
        c.rect(Area::new(x, y - 3, 1, 7), [240, 238, 226, 120]);

        if let (Some(first), Some(last)) = (p.rows.first(), p.rows.last()) {
            c.rect(Area::new(first.x, first.y - 2, first.w, last.y + last.h - first.y + 3), PANEL);
        }
        for (i, (a, (name, value))) in p.rows.iter().zip(&self.rows).enumerate() {
            let chosen = i == self.chosen;
            let ink = if chosen { AMBER } else { WHITE };
            if chosen {
                c.rect(Area::new(a.x + 1, a.y, a.w - 2, a.h - 1), [255, 190, 74, 46]);
            }
            c.text(a.x + 4, a.y + 1, name, 1, ink);
            let value = if chosen { format!("< {value} >") } else { value.clone() };
            c.text(a.x + a.w - 4 - width(&value), a.y + 1, &value, 1, ink);
        }
        if !self.note.is_empty() {
            c.edged_mid(w / 2, p.note.y, &cut(&self.note, p.note.w), 1, WHITE);
        }
        draw_notice(c, Places::of(w, h).notice, &self.notice);
        let mut said = Places::of(w, h).lines;
        said.y = p.note.y - 2 - said.h;
        draw_line(c, said, &self.line);
    }
}
