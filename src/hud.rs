//! Text and panels, drawn on the CPU into one small picture with our own 5 x 7 letters. It is laid over the scene at a whole
//! number of screen pixels per dot and does not follow the scene's resolution, so it stays readable at 320 x 180.

pub type Ink = [u8; 4];
pub const WHITE: Ink = [240, 238, 226, 255];
pub const AMBER: Ink = [255, 190, 74, 255];
pub const DIM: Ink = [168, 172, 178, 255];
pub const PANEL: Ink = [12, 14, 24, 200];
const EDGE: Ink = [10, 11, 18, 255];

/// Seven rows of five dots; each row is one digit in base 32.
fn letter(c: char) -> &'static str {
    match c.to_ascii_uppercase() {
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
        '/' => "01248G0",
        '-' => "000V000",
        '+' => "044V440",
        '!' => "4444004",
        '?' => "EH12404",
        '(' => "2488842",
        ')' => "8422248",
        '%' => "OP248J3",
        '\'' => "C480000",
        '>' => "8421248",
        '<' => "248G842",
        '=' => "00V0V00",
        '[' => "E88888E",
        ']' => "E22222E",
        '|' => "4444444",
        _ => "0000000",
    }
}

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub dots: Vec<u8>,
}

pub fn text_width(text: &str) -> i32 {
    text.chars().count() as i32 * 6 - 1
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Canvas {
        Canvas { width, height, dots: vec![0; width * height * 4] }
    }

    pub fn clear(&mut self) {
        self.dots.fill(0);
    }

    pub fn dot(&mut self, x: i32, y: i32, ink: Ink) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            let i = (y as usize * self.width + x as usize) * 4;
            self.dots[i..i + 4].copy_from_slice(&ink);
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, ink: Ink) {
        for j in y..y + h {
            for i in x..x + w {
                self.dot(i, j, ink);
            }
        }
    }

    fn glyphs(&mut self, x: i32, y: i32, text: &str, scale: i32, ink: Ink, grow: i32) {
        for (n, c) in text.chars().enumerate() {
            for (row, digit) in letter(c).chars().enumerate() {
                let bits = digit.to_digit(32).unwrap_or(0);
                for column in (0..5).filter(|k| bits >> (4 - k) & 1 == 1) {
                    let (px, py) = (x + (n as i32 * 6 + column) * scale, y + row as i32 * scale);
                    self.rect(px - grow, py - grow, scale + 2 * grow, scale + 2 * grow, ink);
                }
            }
        }
    }

    /// Text with a dark edge, so it reads on sky and on asphalt.
    pub fn text(&mut self, x: i32, y: i32, text: &str, scale: i32, ink: Ink) {
        self.glyphs(x, y, text, scale, EDGE, 1);
        self.glyphs(x, y, text, scale, ink, 0);
    }

    pub fn centred(&mut self, y: i32, text: &str, scale: i32, ink: Ink) {
        self.text((self.width as i32 - text_width(text) * scale) / 2, y, text, scale, ink);
    }
}

/// Everything the HUD shows; it is redrawn only when this changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub loading: Option<u32>,
    pub paused: Option<usize>,
    pub hidden: bool,
    pub speed: Option<(u32, char)>,
    pub prompt: String,
    pub notice: String,
    pub hour: &'static str,
    pub picture: String,
    pub controls: bool,
    pub driving: bool,
}

pub const MENU: [&str; 2] = ["RESUME", "QUIT"];

/// Where a menu entry is, for the mouse: x, y, width, height in dots.
pub fn menu_box(width: usize, height: usize, entry: usize) -> [i32; 4] {
    let (w, h) = (110, 17);
    [(width as i32 - w) / 2, height as i32 / 2 - 34 + entry as i32 * (h + 3), w, h]
}

pub fn draw(c: &mut Canvas, s: &Shown) {
    c.clear();
    let (w, h) = (c.width as i32, c.height as i32);
    if let Some(done) = s.loading {
        c.rect(0, 0, w, h, [16, 18, 30, 255]);
        c.centred(h / 2 - 34, "OPEN CITY", 4, AMBER);
        c.centred(h / 2 + 12, "BUILDING THE CITY", 1, WHITE);
        c.rect(w / 2 - 82, h / 2 + 27, 164, 8, DIM);
        c.rect(w / 2 - 81, h / 2 + 28, 162, 6, EDGE);
        c.rect(w / 2 - 80, h / 2 + 29, 160 * done as i32 / 100, 4, AMBER);
        return;
    }
    if let Some(chosen) = s.paused {
        c.rect(0, 0, w, h, [10, 12, 24, 120]);
        let top = h / 2 - 84;
        c.rect(w / 2 - 154, top, 308, 172, PANEL);
        c.centred(top + 12, "PAUSED", 3, AMBER);
        for (i, name) in MENU.iter().enumerate() {
            let [x, y, bw, bh] = menu_box(c.width, c.height, i);
            let on = i == chosen;
            c.rect(x, y, bw, bh, if on { AMBER } else { [40, 44, 60, 255] });
            let ink = if on { [20, 20, 24, 255] } else { WHITE };
            c.glyphs((w - text_width(name)) / 2, y + 5, name, 1, ink, 0);
        }
        for (i, line) in [
            "WASD MOVE / DRIVE     MOUSE LOOK",
            "SHIFT RUN   SPACE JUMP / HANDBRAKE",
            "F OR ENTER  GET IN / OUT",
            "P PIXEL SIZE   V WOBBLE   B DITHER",
            "N DAY / DUSK / NIGHT   U UNSTUCK",
            "F11 FULL SCREEN    H HIDE THIS TEXT",
        ]
        .iter()
        .enumerate()
        {
            c.centred(h / 2 + 14 + i as i32 * 11, line, 1, DIM);
        }
        return;
    }
    if !s.notice.is_empty() {
        c.centred(12, &s.notice, 1, AMBER);
    }
    if !s.prompt.is_empty() {
        let tw = text_width(&s.prompt);
        c.rect((w - tw) / 2 - 6, h - 46, tw + 12, 15, PANEL);
        c.centred(h - 42, &s.prompt, 1, WHITE);
    }
    if let Some((speed, gear)) = s.speed {
        let text = format!("{speed}");
        let x = w - 14 - 24 - text_width(&text) * 3;
        c.text(x, h - 42, &text, 3, WHITE);
        c.text(w - 34, h - 28, "KM/H", 1, DIM);
        c.text(w - 34, h - 41, &format!("G {gear}"), 1, AMBER);
    }
    if s.hidden {
        return;
    }
    c.text(8, 8, s.hour, 1, WHITE);
    c.text(8, 19, &s.picture, 1, DIM);
    if s.controls {
        let line = if s.driving {
            "WASD DRIVE  SPACE HANDBRAKE  F GET OUT  P PIXELS  N TIME  ESC PAUSE"
        } else {
            "WASD WALK  SHIFT RUN  SPACE JUMP  F GET IN  P PIXELS  N TIME  ESC PAUSE"
        };
        c.text(8, h - 15, line, 1, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_used_has_a_shape() {
        for c in ('A'..='Z').chain('0'..='9').chain(".,:/-+!?()%'<>".chars()) {
            assert_eq!(letter(c).len(), 7);
            assert!(letter(c).chars().all(|d| d.is_digit(32)) && letter(c) != "0000000", "{c}");
        }
    }

    #[test]
    fn the_controls_line_fits_the_smallest_hud() {
        let mut c = Canvas::new(480, 270);
        let shown = Shown { controls: true, speed: Some((188, '5')), hour: "DAY", ..Default::default() };
        draw(&mut c, &shown);
        assert!(text_width("WASD WALK  SHIFT RUN  SPACE JUMP  F GET IN  P PIXELS  N TIME  ESC PAUSE") + 8 < 480);
        assert!(c.dots.iter().any(|v| *v != 0));
    }
}
