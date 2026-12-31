//! A small picture drawn on the CPU, with our own bitmap letters: capitals seven dots high, small letters with tails two dots
//! below the line, and what Danish and Spanish need.

pub type Ink = [u8; 4];

pub const WHITE: Ink = [240, 238, 226, 255];
pub const AMBER: Ink = [255, 190, 74, 255];
pub const DIM: Ink = [168, 172, 178, 255];
/// Dirty money: a second colour beside the cash.
pub const DIRTY: Ink = [214, 128, 230, 255];
pub const FAINT: Ink = [96, 100, 112, 255];
pub const RED: Ink = [239, 84, 74, 255];
pub const GREEN: Ink = [126, 224, 140, 255];
pub const BLUE: Ink = [110, 160, 255, 255];
pub const PANEL: Ink = [12, 14, 24, 205];
pub const DARK: Ink = [10, 11, 18, 255];

/// How the player wants to see things. Another manner needs the whole picture drawn anew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Manner {
    /// Bright letters, dark panels, a white edge round marks.
    pub contrast: bool,
    /// 0 as they are, 1 for eyes that mix up red and green, 2 for those that mix up blue and yellow.
    pub colours: usize,
    /// Behind spoken lines: 0 nothing, 1 the usual panel, 2 a solid one.
    pub back: usize,
}
impl Default for Manner {
    fn default() -> Manner {
        Manner { contrast: false, colours: 0, back: 1 }
    }
}

/// Colours that mean something and what they become for both kinds of colour-blind eyes: they differ in lightness, too.
const FOR_EYES: [([u8; 3], [u8; 3], [u8; 3]); 10] = [
    ([239, 84, 74], [240, 90, 0], [226, 32, 62]),
    ([126, 224, 140], [104, 214, 240], [184, 255, 178]),
    ([110, 160, 255], [84, 110, 255], [60, 120, 226]),
    ([255, 190, 74], [255, 232, 112], [255, 158, 70]),
    // The marks: enemy, shop, garage, mission, car, find.
    ([252, 80, 80], [240, 90, 0], [226, 32, 62]),
    ([143, 209, 106], [104, 214, 240], [184, 255, 178]),
    ([242, 79, 208], [226, 160, 226], [242, 79, 208]),
    ([239, 188, 101], [255, 232, 112], [255, 158, 70]),
    ([79, 209, 255], [150, 170, 255], [60, 120, 226]),
    ([72, 214, 178], [214, 240, 255], [120, 214, 140]),
];

impl Manner {
    fn ink(&self, ink: Ink) -> Ink {
        let [r, g, b, cover] = ink;
        let rgb = [r, g, b];
        if self.contrast {
            let to = |v: u8, cover| [v, v, v, cover];
            if rgb == [PANEL[0], PANEL[1], PANEL[2]] {
                return to(0, 255);
            }
            if ink == DIM {
                return WHITE;
            }
            if ink == FAINT {
                return to(170, 255);
            }
        }
        if self.colours > 0
            && let Some(row) = FOR_EYES.iter().find(|row| row.0 == rgb)
        {
            let [r, g, b] = if self.colours == 1 { row.1 } else { row.2 };
            return [r, g, b, cover];
        }
        ink
    }
}

/// From one line of text to the next.
pub const LINE: i32 = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Area {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Area {
        Area { x, y, w, h }
    }
    pub fn meets(&self, o: &Area) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
    pub fn holds(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn inside(&self, o: &Area) -> bool {
        self.x >= o.x && self.y >= o.y && self.x + self.w <= o.x + o.w && self.y + self.h <= o.y + o.h
    }
}

/// Up to nine rows of five dots; each row is one digit in base 32. Rows seven and eight hang below the line, or
/// stand above it for the capitals in `raised`.
pub fn letter(c: char) -> &'static str {
    match c {
        ' ' | '\u{a0}' => "",
        'A' => "EHHVHHH",
        'B' => "UHHUHHU",
        'C' => "EHGGGHE",
        'D' => "UHHHHHU",
        'E' => "VGGUGGV",
        'F' => "VGGUGGG",
        'G' => "EHGNHHF",
        'H' => "HHHVHHH",
        'I' => "E44444E",
        'J' => "72222IC",
        'K' => "HIKOKIH",
        'L' => "GGGGGGV",
        'M' => "HRLLHHH",
        'N' => "HHPLJHH",
        'O' => "EHHHHHE",
        'P' => "UHHUGGG",
        'Q' => "EHHHLID",
        'R' => "UHHUKIH",
        'S' => "FGGE11U",
        'T' => "V444444",
        'U' => "HHHHHHE",
        'V' => "HHHHHA4",
        'W' => "HHHLLLA",
        'X' => "HHA4AHH",
        'Y' => "HHHA444",
        'Z' => "V1248GV",
        'a' => "00E1FHF",
        'b' => "GGUHHHU",
        'c' => "00EHGHE",
        'd' => "11FHHHF",
        'e' => "00EHVGE",
        'f' => "698S888",
        'g' => "00FHHHF1E",
        'h' => "GGUHHHH",
        'i' => "40C444E",
        'j' => "2062222IC",
        'k' => "GGIKOKI",
        'l' => "C44444E",
        'm' => "00QLLLL",
        'n' => "00UHHHH",
        'o' => "00EHHHE",
        'p' => "00UHHHUGG",
        'q' => "00FHHHF11",
        'r' => "00MPGGG",
        's' => "00FGE1U",
        't' => "88S8896",
        'u' => "00HHHJD",
        'v' => "00HHHA4",
        'w' => "00HLLLA",
        'x' => "00HA4AH",
        'y' => "00HHHHF1E",
        'z' => "00V248V",
        'Æ' => "FKKVKKN",
        'Ø' => "1EJLPEG",
        'Å' => "4AEHHVHHH",
        'æ' => "00Q5FKF",
        'ø' => "00FJLPU",
        'å' => "4A4FHHF",
        'Á' => "24EHHVHHH",
        'É' => "24VGGUGGV",
        'Í' => "24E44444E",
        'Ó' => "24EHHHHHE",
        'ó' => "24EHHHE",
        'Ú' => "24HHHHHHE",
        'Ü' => "A0HHHHHHE",
        'Ñ' => "DIHPPLJJH",
        'á' => "24E1FHF",
        'é' => "24EHVGE",
        'í' => "24C444E",
        'ú' => "24HHHJD",
        'ü' => "A0HHHJD",
        'ñ' => "DI0UHHH",
        '¿' => "4048GHE",
        '¡' => "4004444",
        '0' => "EHJLPHE",
        '1' => "4C4444E",
        '2' => "EH1248V",
        '3' => "V2421HE",
        '4' => "26AIV22",
        '5' => "VGU11HE",
        '6' => "68GUHHE",
        '7' => "V124888",
        '8' => "EHHEHHE",
        '9' => "EHHF12C",
        '.' => "00000CC",
        ',' => "0000C48",
        ':' => "0CC0CC0",
        ';' => "0CC0C48",
        '/' => "11248GG",
        '\\' => "GG84211",
        '-' | '–' => "000E000",
        '_' => "000000V",
        '+' => "044V440",
        '!' => "4444004",
        '?' => "EH12404",
        '(' => "2488842",
        ')' => "8422248",
        '%' => "OP248J3",
        '\'' | '’' => "C480000",
        '`' => "8400000",
        '"' => "AAA0000",
        '#' => "AAVAVAA",
        '&' => "CIK8LID",
        '$' => "4FKE5U4",
        '*' => "04LEL40",
        '°' => "4A40000",
        '·' => "000CC00",
        '…' => "000000L",
        '>' => "8421248",
        '<' => "248G842",
        '=' => "00V0V00",
        '[' => "E88888E",
        ']' => "E22222E",
        '|' => "4444444",
        '←' => "048V840",
        '→' => "042V240",
        '↑' => "4EL4444",
        '↓' => "4444LE4",
        // Something we have no letter for: an empty box, easy to spot.
        _ => "VHHHHHV",
    }
}

/// Capitals whose mark stands two dots above the line, so that they are as tall as the others.
fn raised(c: char) -> i32 {
    if "ÅÁÉÍÓÚÜÑ".contains(c) { 2 } else { 0 }
}

/// The rows' bits, the first used column and the width. Figures all have the same width, so counters do not shiver.
fn shape(c: char) -> ([u8; 9], u32, i32) {
    let mut rows = [0u8; 9];
    for (row, digit) in rows.iter_mut().zip(letter(c).chars()) {
        *row = digit.to_digit(32).unwrap_or(0) as u8;
    }
    let all = rows.iter().fold(0, |a, b| a | b);
    if all == 0 {
        return (rows, 0, 3);
    }
    if c.is_ascii_digit() {
        return (rows, 0, 5);
    }
    let left = all.leading_zeros() - 3;
    (rows, left, 5 - left as i32 - all.trailing_zeros() as i32)
}

/// Width in dots at size 1, without the space after the last letter.
pub fn width(text: &str) -> i32 {
    (text.chars().map(|c| shape(c).2 + 1).sum::<i32>() - 1).max(0)
}

/// Breaks text into lines of at most `room` dots, between words where it can. Newlines are kept.
pub fn wrap(text: &str, room: i32) -> Vec<String> {
    let mut lines = Vec::new();
    for part in text.split('\n') {
        let mut line = String::new();
        for word in part.split_whitespace() {
            let mut word = word.to_owned();
            let gap = if line.is_empty() { "" } else { " " };
            if width(&format!("{line}{gap}{word}")) <= room {
                line = format!("{line}{gap}{word}");
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            while width(&word) > room && word.chars().count() > 1 {
                let fit = word.char_indices().map(|(i, _)| i).skip(1).take_while(|&i| width(&word[..i]) <= room).last();
                let rest = word.split_off(fit.unwrap_or_else(|| word.chars().next().map_or(1, char::len_utf8)));
                lines.push(std::mem::replace(&mut word, rest));
            }
            line = word;
        }
        lines.push(line);
    }
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

/// Cuts text to `room` dots, with dots at the end when something is missing.
pub fn cut(text: &str, room: i32) -> String {
    if width(text) <= room {
        return text.to_owned();
    }
    let mut out = text.to_owned();
    while !out.is_empty() && width(&out) + 6 > room {
        out.pop();
    }
    out.trim_end().to_owned() + "…"
}

/// One step of painting, for a machine that paints the picture its own way. Areas are cut to the picture already.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Wipe(Area),
    Rect(Area, Ink),
    /// Every dot is `grow` larger to all sides; nothing goes outside `room`.
    Text {
        x: i32,
        y: i32,
        text: String,
        scale: i32,
        ink: Ink,
        grow: i32,
        room: Area,
    },
    /// Dots `from..to` of row `y` out of a copy of the city map: the place under the first dot and the way to the next, in
    /// 65536ths of a dot of that copy. Past its edges the outermost dots go on.
    Plan {
        y: i32,
        from: i32,
        to: i32,
        copy: u8,
        at: [i32; 2],
        step: [i32; 2],
    },
}

#[derive(Clone, Debug, Default)]
pub struct Canvas {
    pub width: usize,
    pub height: usize,
    /// Four bytes a dot: red, green, blue, cover.
    pub dots: Vec<u8>,
    /// Rows changed since the owner last looked, from and up to.
    pub dirty: Option<(usize, usize)>,
    /// Nothing is drawn outside this area.
    pub within: Option<Area>,
    pub manner: Manner,
    /// When there, everything is noted here and nothing painted.
    pub orders: Option<Vec<Order>>,
}

/// The first and the last step of a line that can touch `area`, with a dot or two to spare.
fn steps_in(area: Area, from: (f32, f32), way: (f32, f32), steps: i32, thick: i32) -> Option<(i32, i32)> {
    let spare = thick as f32 + 2.0;
    let (mut low, mut high) = (0.0f32, 1.0f32);
    for (from, way, start, long) in [(from.0, way.0, area.x, area.w), (from.1, way.1, area.y, area.h)] {
        let (a, b) = (start as f32 - spare - from, (start + long) as f32 + spare - from);
        if way.abs() < 1e-6 {
            if a > 0.0 || b < 0.0 {
                return None;
            }
        } else {
            let (a, b) = (a / way, b / way);
            (low, high) = (low.max(a.min(b)), high.min(a.max(b)));
        }
    }
    let n = steps as f32;
    (low <= high).then(|| (((low * n) as i32 - 1).max(0), ((high * n) as i32 + 2).min(steps)))
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Canvas {
        Canvas {
            width,
            height,
            dots: vec![0; width * height * 4],
            dirty: Some((0, height)),
            within: None,
            manner: Manner::default(),
            orders: None,
        }
    }

    /// One without dots, which only notes what to paint.
    pub fn noting(width: usize, height: usize) -> Canvas {
        Canvas { width, height, orders: Some(Vec::new()), ..Canvas::default() }
    }

    pub fn whole(&self) -> Area {
        Area::new(0, 0, self.width as i32, self.height as i32)
    }

    /// The part of `a` on the picture, as column and row ranges; its rows are marked as changed.
    fn clip(&mut self, a: Area) -> Option<(usize, usize, usize, usize)> {
        let room = self.within.unwrap_or(self.whole());
        let (x0, y0) = (a.x.max(room.x).max(0), a.y.max(room.y).max(0));
        let (x1, y1) = ((a.x + a.w).min(room.x + room.w).min(self.width as i32), (a.y + a.h).min(room.y + room.h).min(self.height as i32));
        if x0 >= x1 || y0 >= y1 {
            return None;
        }
        let (y0, y1) = (y0 as usize, y1 as usize);
        self.dirty = Some(self.dirty.map_or((y0, y1), |(a, b)| (a.min(y0), b.max(y1))));
        Some((x0 as usize, x1 as usize, y0, y1))
    }

    /// Marks an area as changed for someone who writes `dots` directly; returns the part on the picture.
    pub fn touch(&mut self, a: Area) -> Area {
        self.clip(a).map_or(Area::default(), |(x0, x1, y0, y1)| Area::new(x0 as i32, y0 as i32, (x1 - x0) as i32, (y1 - y0) as i32))
    }

    /// Back to see-through.
    pub fn wipe(&mut self, a: Area) {
        if let Some((x0, x1, y0, y1)) = self.clip(a) {
            if let Some(orders) = &mut self.orders {
                orders.push(Order::Wipe(Area::new(x0 as i32, y0 as i32, (x1 - x0) as i32, (y1 - y0) as i32)));
                return;
            }
            for y in y0..y1 {
                self.dots[(y * self.width + x0) * 4..(y * self.width + x1) * 4].fill(0);
            }
        }
    }

    fn blend(under: &mut [u8], ink: Ink) {
        let cover = ink[3] as u32;
        if cover == 255 || under[3] == 0 {
            under.copy_from_slice(&ink);
            return;
        }
        let below = under[3] as u32 * (255 - cover) / 255;
        let total = (cover + below).max(1);
        for k in 0..3 {
            under[k] = ((ink[k] as u32 * cover + under[k] as u32 * below) / total) as u8;
        }
        under[3] = total as u8;
    }

    pub fn dot(&mut self, x: i32, y: i32, ink: Ink) {
        self.rect(Area::new(x, y, 1, 1), ink);
    }

    pub fn rect(&mut self, a: Area, ink: Ink) {
        if ink[3] == 0 {
            return;
        }
        let ink = if self.manner == Manner::default() { ink } else { self.manner.ink(ink) };
        if let Some((x0, x1, y0, y1)) = self.clip(a) {
            if self.orders.is_some() {
                self.note(Area::new(x0 as i32, y0 as i32, (x1 - x0) as i32, (y1 - y0) as i32), ink);
                return;
            }
            for y in y0..y1 {
                for d in self.dots[(y * self.width + x0) * 4..(y * self.width + x1) * 4].chunks_exact_mut(4) {
                    Canvas::blend(d, ink);
                }
            }
        }
    }

    fn note(&mut self, a: Area, ink: Ink) {
        let Some(orders) = &mut self.orders else { return };
        match orders.last_mut() {
            // Drawings come dot by dot.
            Some(Order::Rect(l, i)) if *i == ink && (l.y, l.h, l.x + l.w) == (a.y, a.h, a.x) => l.w += a.w,
            _ => orders.push(Order::Rect(a, ink)),
        }
    }

    /// Puts a dot of a picture where [`Canvas::touch`] was before, whatever is there.
    pub fn put(&mut self, x: usize, y: usize, ink: Ink) {
        if self.orders.is_some() {
            self.note(Area::new(x as i32, y as i32, 1, 1), ink);
            return;
        }
        let to = (y * self.width + x) * 4;
        self.dots[to..to + 4].copy_from_slice(&ink);
    }

    /// Copies a picture; its see-through dots leave what is there.
    pub fn picture(&mut self, x: i32, y: i32, m: &crate::pages::Picture) {
        let Some((x0, x1, y0, y1)) = self.clip(Area::new(x, y, m.wide as i32, m.high as i32)) else { return };
        for row in y0..y1 {
            for column in x0..x1 {
                let from = ((row as i32 - y) as usize * m.wide + (column as i32 - x) as usize) * 4;
                if let Some(&[r, g, b, cover]) = m.dots.get(from..from + 4).filter(|d| d[3] > 0) {
                    self.put(column, row, [r, g, b, cover]);
                }
            }
        }
    }

    pub fn frame(&mut self, a: Area, ink: Ink) {
        self.rect(Area::new(a.x, a.y, a.w, 1), ink);
        self.rect(Area::new(a.x, a.y + a.h - 1, a.w, 1), ink);
        self.rect(Area::new(a.x, a.y + 1, 1, a.h - 2), ink);
        self.rect(Area::new(a.x + a.w - 1, a.y + 1, 1, a.h - 2), ink);
    }

    fn write(&mut self, x: i32, y: i32, text: &str, scale: i32, ink: Ink, grow: i32) {
        let room = self.within.unwrap_or(self.whole());
        if let Some(orders) = &mut self.orders {
            let ink = self.manner.ink(ink);
            orders.push(Order::Text { x, y, text: text.into(), scale, ink, grow, room });
            return;
        }
        let mut pen = x;
        for c in text.chars() {
            let (rows, left, wide) = shape(c);
            let top = y - raised(c) * scale;
            for (row, bits) in rows.iter().enumerate().filter(|(_, b)| **b != 0) {
                for column in (0..5u32).filter(|k| bits >> (4 - k) & 1 == 1) {
                    let at = (pen + (column as i32 - left as i32) * scale, top + row as i32 * scale);
                    self.rect(Area::new(at.0 - grow, at.1 - grow, scale + 2 * grow, scale + 2 * grow), ink);
                }
            }
            pen += (wide + 1) * scale;
        }
    }

    /// Plain text, for panels.
    pub fn text(&mut self, x: i32, y: i32, text: &str, scale: i32, ink: Ink) {
        self.write(x, y, text, scale, ink, 0);
    }

    /// Text with a dark edge one dot wide, so it reads on sky and on asphalt.
    pub fn edged(&mut self, x: i32, y: i32, text: &str, scale: i32, ink: Ink) {
        self.write(x, y, text, scale, DARK, 1);
        self.write(x, y, text, scale, ink, 0);
    }

    pub fn edged_right(&mut self, right: i32, y: i32, text: &str, scale: i32, ink: Ink) {
        self.edged(right - width(text) * scale, y, text, scale, ink);
    }

    pub fn edged_mid(&mut self, mid: i32, y: i32, text: &str, scale: i32, ink: Ink) {
        self.edged(mid - width(text) * scale / 2, y, text, scale, ink);
    }

    /// A line one dot wide, or `thick`. Dots outside `keep` are left out.
    pub fn line(&mut self, from: (f32, f32), to: (f32, f32), thick: i32, ink: Ink, keep: impl Fn(i32, i32) -> bool) {
        self.line_in(Area::new(0, 0, self.width as i32, self.height as i32), from, to, thick, ink, keep);
    }

    /// The same where nothing outside `area` is kept: the way there is not walked.
    pub fn line_in(&mut self, area: Area, from: (f32, f32), to: (f32, f32), thick: i32, ink: Ink, keep: impl Fn(i32, i32) -> bool) {
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
        let Some((first, last)) = steps_in(area, from, (dx, dy), steps, thick) else { return };
        for i in first..=last {
            let t = i as f32 / steps as f32;
            let (x, y) = ((from.0 + dx * t).round() as i32, (from.1 + dy * t).round() as i32);
            for j in 0..thick {
                for k in 0..thick {
                    let (px, py) = (x + j - (thick - 1) / 2, y + k - (thick - 1) / 2);
                    if keep(px, py) {
                        self.dot(px, py, ink);
                    }
                }
            }
        }
    }

    /// A small drawing: one string for each row, `#` in `ink`, `o` in the dark edge colour, anything else left alone.
    pub fn stamp(&mut self, x: i32, y: i32, rows: &[&str], ink: Ink) {
        for (j, row) in rows.iter().enumerate() {
            for (i, c) in row.chars().enumerate() {
                match c {
                    '#' => self.dot(x + i as i32, y + j as i32, ink),
                    'o' => self.dot(x + i as i32, y + j as i32, DARK),
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{cut, width};

    /// A choice's words are cut in the menu when they are wider than its row: every pick of every mission must fit the menu's text room
    /// (220 dots, the panel of 240 less its margins, see `SheetPlaces::text_room` in pages.rs), so none is cut in the middle of a sentence.
    #[test]
    fn every_choice_of_every_mission_fits_the_menu() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/missions");
        let room = 220;
        let mut wide = Vec::new();
        let mut picks = 0;
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            for goal in file["goals"].as_array().into_iter().flatten() {
                for pick in goal["picks"].as_array().into_iter().flatten() {
                    let text = pick["text"].as_str().unwrap();
                    picks += 1;
                    let dots = width(text);
                    if dots > room {
                        wide.push(format!("{}: {text:?} is {dots} dots wide, cut to {:?}", path.display(), cut(text, room)));
                    }
                }
            }
        }
        assert!(picks > 0, "no choices found in {}", folder.display());
        assert!(wide.is_empty(), "{} of {picks} choices are too wide:\n{}", wide.len(), wide.join("\n"));
    }
}
