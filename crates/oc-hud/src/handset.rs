//! The player's phone as it looks: a handset at the right of the screen, with the hour on top, its first page as icons in three
//! columns, and lists, messages and pictures on the pages behind them. What stands on it is a [`Sheet`] like any other.

use crate::{
    canvas::{Area, Canvas, DIM, DIRTY, FAINT, Ink, LINE, RED, WHITE, cut, width, wrap},
    pages::{Look, Row, Sheet, SheetPlaces},
};

/// Icons beside each other on the first page. The phone's own keys go by the same number.
pub const COLUMNS: usize = 3;
const WIDE: i32 = 182;
const TALL: i32 = 272;
/// The case round the glass.
const CASE: i32 = 4;
/// The line with the hour and the money.
const TOP: i32 = 12;
/// An icon with its name in one line, on a low screen, or in two.
const TILE: [i32; 2] = [31, 40];
const ICON: i32 = 17;
const NOTE: usize = 7;

const SHELL: Ink = [24, 26, 34, 255];
const EDGE: Ink = [92, 98, 116, 255];
const GLASS: Ink = [20, 28, 46, 255];
const HEAD: Ink = [32, 46, 74, 255];
const PICKED: Ink = [70, 104, 160, 255];
const BUBBLE: Ink = [44, 60, 90, 255];

/// Whose menus are pages of the phone.
pub fn is_phone(owner: &str) -> bool {
    matches!(owner, "phone" | "chat" | "camera" | "birds" | "people" | "leisure/app" | "laundry")
}

fn row_high(s: &Sheet) -> i32 {
    // The second line has what else there is to say about it.
    if s.rows.iter().any(|r| !r.right.is_empty()) { 22 } else { 14 }
}

pub fn places(s: &Sheet, w: i32, h: i32) -> SheetPlaces {
    let home = s.look == Look::PhoneHome;
    let tall = TALL.min(h - 4);
    let panel = Area::new(w - WIDE - (w / 24).min(28), (h - tall) / 2, WIDE, tall);
    let glass = Area::new(panel.x + CASE, panel.y + CASE, WIDE - 2 * CASE, tall - 2 * CASE);
    let head = if home { 0 } else { 14 };
    let hint = if s.hint.is_empty() { 0 } else { LINE + 1 };
    let text = glass.w - 14;
    // The first page keeps the same place for words under the icons, so that they stand still.
    let lines = if home { 3 } else { wrap(&s.note, text).len().clamp(0, NOTE).max(s.keep) as i32 };
    let note = if lines == 0 { 0 } else { lines * LINE + 6 };
    let body = Area::new(glass.x, glass.y + TOP + head, glass.w, glass.h - TOP - head - note - hint);
    let down = s.picture.as_ref().map_or(0, |p| {
        let (wide, high) = (p.width.max(1) as i32, p.height.max(1) as i32);
        ((glass.w - 8) * high / wide).min(body.h - row_high(s) - 6).max(1)
    });
    let across = s.picture.as_ref().map_or(0, |p| (down * p.width.max(1) as i32 / p.height.max(1) as i32).min(glass.w - 8));
    let above = if down > 0 { down + 5 } else { 0 };
    let (first, rows) = if home {
        let high = TILE[usize::from(h >= 240)];
        let fit = (body.h / high).max(1);
        let all = s.rows.len().div_ceil(COLUMNS) as i32;
        let top = ((s.chosen / COLUMNS) as i32 - fit / 2).clamp(0, (all - fit).max(0));
        let shown = s.rows.len().saturating_sub(top as usize * COLUMNS).min(fit as usize * COLUMNS);
        let each = body.w / COLUMNS as i32;
        let tile = |i: usize| Area::new(body.x + (i % COLUMNS) as i32 * each + 1, body.y + (i / COLUMNS) as i32 * high + 1, each, high);
        (top as usize * COLUMNS, (0..shown).map(tile).collect())
    } else {
        let high = row_high(s);
        let fit = ((body.h - above - 2) / high).max(1).min(s.rows.len() as i32);
        let first = (s.chosen as i32 - fit / 2).clamp(0, (s.rows.len() as i32 - fit).max(0));
        let row = |i: i32| Area::new(body.x + 3, body.y + above + 2 + i * high, body.w - 6, high - 1);
        (first as usize, (0..fit).map(row).collect())
    };
    let foot = glass.y + glass.h - hint - note;
    SheetPlaces {
        panel,
        title: Area::new(glass.x, glass.y + TOP, glass.w, head),
        first,
        rows,
        picture: Area::new(glass.x + (glass.w - across) / 2, body.y + 3, across, down),
        note: Area::new(glass.x + 7, foot + 3, text, (note - 6).max(0)),
        hint: Area::new(glass.x + 7, foot + note, text, hint),
        columns: [panel.x + WIDE / 2, panel.x + WIDE * 3 / 4],
        mirror: None,
    }
}

/// A box without its outermost corners.
fn soft(c: &mut Canvas, a: Area, corner: i32, ink: Ink) {
    for i in 0..corner {
        let less = corner - i;
        c.rect(Area::new(a.x + less, a.y + i, a.w - 2 * less, 1), ink);
        c.rect(Area::new(a.x + less, a.y + a.h - 1 - i, a.w - 2 * less, 1), ink);
    }
    c.rect(Area::new(a.x, a.y + corner, a.w, a.h - 2 * corner), ink);
}

pub fn draw(s: &Sheet, c: &mut Canvas) {
    let home = s.look == Look::PhoneHome;
    let p = places(s, c.width as i32, c.height as i32);
    c.wipe(c.whole());
    soft(c, p.panel, 5, EDGE);
    soft(c, Area::new(p.panel.x + 1, p.panel.y + 1, p.panel.w - 2, p.panel.h - 2), 4, SHELL);
    let glass = Area::new(p.panel.x + CASE, p.panel.y + CASE, p.panel.w - 2 * CASE, p.panel.h - 2 * CASE);
    soft(c, glass, 2, GLASS);
    // The hour, the hole of the lens, the money, and how well it hears the mast.
    c.text(glass.x + 6, glass.y + 2, &s.corner, 1, WHITE);
    c.rect(Area::new(glass.x + glass.w / 2 - 2, glass.y + 4, 4, 3), SHELL);
    for i in 0..4 {
        c.rect(Area::new(glass.x + glass.w - 17 + i * 3, glass.y + 8 - 2 * i, 2, 2 * i + 2), DIM);
    }
    let cash = cut(&s.cash, glass.w / 2 - 30);
    let mut at = glass.x + glass.w - 22 - width(&cash);
    c.text(at, glass.y + 2, &cash, 1, DIM);
    if !s.dirty.is_empty() {
        at -= width(&s.dirty) + 6;
        c.text(at, glass.y + 2, &s.dirty, 1, DIRTY);
    }

    if !home {
        c.rect(p.title, HEAD);
        c.text(p.title.x + 7, p.title.y + 3, &cut(&s.title, p.title.w - 14), 1, WHITE);
    }
    if let Some(picture) = &s.picture {
        picture.draw(c, p.picture);
    }
    let people = matches!(s.title.as_str(), "Contacts" | "Messages" | "People");
    for (i, a) in p.rows.iter().enumerate() {
        let n = p.first + i;
        if home { tile(c, *a, &s.rows[n], n == s.chosen) } else { line(c, *a, &s.rows[n], n == s.chosen, people) }
    }
    if let (Some(top), Some(bottom)) = (p.rows.first(), p.rows.last()) {
        let right = glass.x + glass.w - 7;
        if p.first > 0 {
            c.text(right, top.y - 1, "↑", 1, DIM);
        }
        if p.first + p.rows.len() < s.rows.len() {
            c.text(right, if home { p.note.y - 12 } else { bottom.y + bottom.h - 9 }, "↓", 1, DIM);
        }
    }
    let chosen = s.rows.get(s.chosen).filter(|_| home);
    if let Some(row) = chosen {
        // The whole name, as there is little room under an icon.
        c.rect(Area::new(glass.x + 6, p.note.y - 3, glass.w - 12, 1), HEAD);
        c.text(p.note.x, p.note.y, &cut(&row.text, p.note.w), 1, WHITE);
        let more = p.note.w - width(&row.text) - 8;
        if more > 20 {
            let right = cut(&row.right, more);
            c.text(p.note.x + p.note.w - width(&right), p.note.y, &right, 1, DIM);
        }
        for (i, l) in wrap(&s.note, p.note.w).iter().take(2).enumerate() {
            c.text(p.note.x, p.note.y + (i as i32 + 1) * LINE, l, 1, DIM);
        }
    } else if p.note.h > 0 && !s.note.is_empty() {
        soft(c, Area::new(p.note.x - 4, p.note.y - 2, p.note.w + 8, p.note.h + 3), 2, BUBBLE);
        for (i, l) in wrap(&s.note, p.note.w).iter().take(NOTE).enumerate() {
            c.text(p.note.x, p.note.y + i as i32 * LINE, l, 1, WHITE);
        }
    }
    c.text(p.hint.x, p.hint.y + 1, &cut(&s.hint, p.hint.w), 1, DIM);
}

/// The upper part of the phone while it rings in a pocket: who it is, and the key that answers.
pub fn rings(c: &mut Canvas, a: Area, who: &str, key: &str) {
    let wide = (width(who).max(width("is calling")) + 40).clamp(96, a.w.max(96)).min(a.w);
    // The lower edge of the phone is out of sight.
    let a = Area::new(a.x + a.w - wide, a.y, wide, a.h.min(56));
    let below = |by: i32| Area::new(a.x + by, a.y + by, a.w - 2 * by, a.h - by);
    soft(c, below(0), 5, EDGE);
    soft(c, below(1), 4, SHELL);
    let glass = below(CASE);
    soft(c, glass, 2, GLASS);
    soft(c, Area::new(glass.x + 6, glass.y + 6, 17, 17), 5, ink_of(who));
    let first: String = who.chars().take(1).collect();
    c.text(glass.x + 6 + (18 - width(&first)) / 2, glass.y + 10, &first, 1, WHITE);
    let room = glass.w - 32;
    c.text(glass.x + 28, glass.y + 6, &cut(who, room), 1, WHITE);
    c.text(glass.x + 28, glass.y + 6 + LINE, &cut("is calling", room), 1, DIM);
    let answer = Area::new(glass.x + 6, glass.y + 30, glass.w - 12, 14);
    soft(c, answer, 3, [40, 132, 74, 255]);
    let text = cut(&if key.is_empty() { "Answer".into() } else { format!("{key}  Answer") }, answer.w - 6);
    c.text(answer.x + (answer.w - width(&text)) / 2, answer.y + 4, &text, 1, WHITE);
}

fn ink_of(name: &str) -> Ink {
    COLOURS[name.bytes().map(usize::from).sum::<usize>() % COLOURS.len()]
}

/// A name, and under it what belongs to it.
fn line(c: &mut Canvas, a: Area, row: &Row, chosen: bool, person: bool) {
    if chosen {
        soft(c, a, 2, PICKED);
    }
    let mut x = a.x + 4;
    if person && a.h > 16 {
        let ink = ink_of(&row.text);
        soft(c, Area::new(x, a.y + 3, 15, 15), 4, if row.greyed { FAINT } else { ink });
        let first: String = row.text.chars().take(1).collect();
        c.text(x + (16 - width(&first)) / 2, a.y + 6, &first, 1, WHITE);
        x += 20;
    }
    let room = a.x + a.w - 10 - x;
    let ink = if row.greyed { if chosen { DIM } else { FAINT } } else { WHITE };
    c.text(x, a.y + 2, &cut(row.text.trim_start(), room), 1, ink);
    if a.h > 16 {
        c.text(x, a.y + 2 + LINE - 1, &cut(&row.right, room), 1, if chosen { WHITE } else { DIM });
    }
}

const COLOURS: [Ink; 8] = [
    [58, 140, 92, 255],
    [60, 112, 196, 255],
    [186, 92, 52, 255],
    [134, 82, 176, 255],
    [186, 136, 38, 255],
    [40, 138, 150, 255],
    [176, 66, 92, 255],
    [92, 104, 128, 255],
];

/// An app: its colour and its drawing, 9 dots each way. Whoever adds one without a drawing gets its first letter.
fn app(name: &str) -> (Ink, Option<[&'static str; 9]>) {
    let name = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    let known = match () {
        () if has(&["contact"]) => {
            (0, ["...###...", "..#####..", "..#####..", "...###...", ".........", ".#######.", "#########", "#########", "#########"])
        }
        () if has(&["job", "work"]) => {
            (2, ["...###...", "...#.#...", "#########", "#########", "#########", "....#....", "#########", "#########", "#########"])
        }
        () if has(&["message"]) => {
            (1, ["#########", "#########", "#.#.#.#.#", "#########", "#########", "#########", "..##.....", "..#......", "........."])
        }
        () if has(&["taxi"]) => {
            (4, ["...###...", "..#####..", ".#.....#.", ".#.....#.", "#########", "#.#####.#", "#########", ".##...##.", "........."])
        }
        () if has(&["again", "go back"]) => {
            (5, ["..#####.#", ".#.....##", "#.....###", "#........", "#........", "#.......#", ".#.....#.", "..#####..", "........."])
        }
        () if has(&["save"]) => {
            (7, ["########.", "##...####", "##...####", "#########", "#########", "##.....##", "##.....##", "##.....##", "#########"])
        }
        () if has(&["camera"]) => {
            (7, ["...###...", "#########", "###...###", "##.###.##", "##.###.##", "##.###.##", "###...###", "#########", "........."])
        }
        () if has(&["picture", "album", "gallery"]) => {
            (3, ["#########", "#.......#", "#.##....#", "#.##..#.#", "#....##.#", "#.#.###.#", "#######.#", "#.......#", "#########"])
        }
        () if has(&["scanner"]) => {
            (6, ["##.....##", "#.......#", "..#####..", ".#.....#.", ".#######.", ".#.###.#.", "..#...#..", "#.......#", "##.....##"])
        }
        () if has(&["bird"]) => {
            (5, ["...###...", "..##.##..", "#######..", "..######.", "..#######", "..######.", "...###...", "....#....", "...##...."])
        }
        () if has(&["fishing"]) => {
            (1, [".........", "#...###..", "##.#####.", "#######.#", "#########", "########.", "##.#####.", "#...###..", "........."])
        }
        () if has(&["people"]) => {
            (0, [".##...##.", ".##...##.", ".........", "####.####", "####.####", "####.####", ".........", ".........", "........."])
        }
        () if has(&["windowsill", "feed"]) => {
            (3, ["#########", "#...#...#", "#...#...#", "#...#...#", "#########", "#...#...#", "#...#...#", "#...#...#", "#########"])
        }
        () if has(&["bus"]) => {
            (1, [".#######.", "#.......#", "#.......#", "#.......#", "#########", "#.#####.#", "#########", ".##...##.", "........."])
        }
        () if has(&["books"]) => {
            (4, ["#########", "#########", ".........", "#########", "#########", ".........", "#########", "#########", "........."])
        }
        () if has(&["friends"]) => {
            (6, [".##...##.", "#########", "#########", "#########", ".#######.", "..#####..", "...###...", "....#....", "........."])
        }
        () if has(&["leave", "abandon", "end the", "let it go"]) => {
            (6, ["##.....##", "###...###", ".###.###.", "..#####..", "...###...", "..#####..", ".###.###.", "###...###", "##.....##"])
        }
        () => return (COLOURS[name.bytes().map(usize::from).sum::<usize>() % COLOURS.len()], None),
    };
    (COLOURS[known.0], Some(known.1))
}

fn tile(c: &mut Canvas, a: Area, row: &Row, chosen: bool) {
    let icon = Area::new(a.x + (a.w - ICON) / 2, a.y + 2, ICON, ICON);
    if chosen {
        soft(c, Area::new(a.x + 1, a.y, a.w - 3, a.h - 1), 2, PICKED);
    }
    let (ink, picture) = app(&row.text);
    soft(c, icon, 3, if row.greyed { [58, 64, 78, 255] } else { ink });
    let light = if row.greyed { DIM } else { WHITE };
    match picture {
        Some(rows) => c.stamp(icon.x + 4, icon.y + 4, &rows, light),
        None => {
            let first: String = row.text.chars().take(1).collect();
            c.text(icon.x + (ICON - width(&first)) / 2, icon.y + 4, &first, 1, light);
        }
    }
    // How many there are of something new.
    let count: String = row.right.chars().take_while(char::is_ascii_digit).collect();
    if !count.is_empty() && (row.right.ends_with("new") || row.right.contains("mission")) {
        let wide = width(&count) + 4;
        soft(c, Area::new(icon.x + ICON - 5, icon.y - 2, wide.max(9), 10), 2, RED);
        c.text(icon.x + ICON - 5 + (wide.max(9) - width(&count) + 1) / 2, icon.y, &count, 1, WHITE);
    }
    let ink = if row.greyed { DIM } else { WHITE };
    let mut lines = wrap(&row.text, a.w - 3);
    if a.h < TILE[1] {
        lines = vec![cut(&row.text, a.w - 3)];
    }
    for (i, l) in lines.iter().take(2).enumerate() {
        c.text(a.x + (a.w - width(l)) / 2, a.y + ICON + 3 + i as i32 * (LINE - 1), l, 1, ink);
    }
}
