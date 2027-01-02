//! What the HUD shows during play, where each part stands, and how it is drawn. Every part has its own place that no other part
//! touches, so a part is redrawn alone, and only when it changed.

use crate::{
    canvas::{AMBER, Area, BLUE, Canvas, DARK, DIM, DIRTY, FAINT, GREEN, Ink, LINE, PANEL, RED, WHITE, cut, width, wrap},
    city_map::{CityMap, Flat, NORTH, PAD_INK},
};
use glam::Vec2;

const MARGIN: i32 = 4;
/// The dim backdrop behind the ring, and the edge of a plate that is not pointed at.
const SHADE: Ink = [4, 5, 10, 150];
const EDGE: Ink = [70, 74, 90, 255];

/// Where everything stands on a picture of a given size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Places {
    pub map: Area,
    pub vitals: Area,
    pub stars: Area,
    pub money: Area,
    pub gun: Area,
    pub goal: Area,
    pub notice: Area,
    pub aim: Area,
    pub tip: Area,
    pub bar: Area,
    pub prompt: Area,
    pub lines: Area,
    pub dash: Area,
    pub flight: Area,
    /// What the police look for, under the notice. Where there are no figures of an aircraft it may go down to the dash.
    pub sought: Area,
    /// Lies over the aim, the tip, the notice and the bar: none of them is shown while the wheel is.
    pub wheel: Area,
    /// Where the ring of a vehicle stands: the wheel's place, except on a small picture, where it takes the width and the height under
    /// the notice, so that its plates have room to be whole and not to lie over one another.
    pub ring: Area,
}

impl Places {
    pub fn of(w: i32, h: i32) -> Places {
        let m = MARGIN;
        let side = h * 3 / 10;
        let vitals = Area::new(m, h - m - 6, side, 6);
        let map = Area::new(m, vitals.y - 2 - side, side, side);
        let column = (w / 4 + 24).min(170);
        let right = w - m - column;
        // On the smallest picture the dash has no row for the indicators and the radio: the words need the room.
        let deep = if h < 240 { 32 } else { 44 };
        let dash = Area::new(w - m - 62, h - m - deep, 62, deep);
        // The middle column, between the small map and the speed.
        let (x0, x1) = (map.x + side + 4, dash.x - 4);
        let tall = if h < 240 { 3 } else { 4 };
        // As wide as fits evenly round the middle of the picture.
        let half = (w / 2 - x0).min(x1 - w / 2);
        let lines = Area::new(w / 2 - half, h - m - (tall * LINE + 3), 2 * half, tall * LINE + 3);
        let prompt = Area::new(lines.x, lines.y - 16, lines.w, 14);
        let bar = Area::new(lines.x, prompt.y - 14, lines.w, 12);
        let reach = h * 22 / 180;
        let aim = Area::new(w / 2 - reach, h / 2 - reach, 2 * reach, 2 * reach);
        let notice = Area::new(m, 47, w - 2 * m, 21);
        let tip = Area::new(m, notice.y + notice.h + 1, (aim.x - 2 * m).min(200), 44);
        let (top, wide) = (notice.y, (w / 2 - side - 2 * m).min(w / 2 - 70).min(220));
        let deep = (prompt.y - 1 - top).min(240);
        let wheel = Area::new(w / 2 - wide, top, 2 * wide, deep);
        let ring = if h < 240 {
            let half = w / 2 - m;
            Area::new(w / 2 - half, top, 2 * half, h - m - top)
        } else {
            wheel
        };
        let flight = Area::new(dash.x, dash.y - 50, dash.w, 48);
        let under = notice.y + notice.h + 1;
        Places {
            map,
            vitals,
            stars: Area::new(right, m, column, 10),
            money: Area::new(right, m + 11, column, 10),
            gun: Area::new(right, m + 22, column, 20),
            goal: Area::new(m, m, (right - 2 * m).min(260), 42),
            notice,
            aim,
            tip,
            bar,
            prompt,
            lines,
            dash,
            flight,
            sought: Area::new(right, under, column, (flight.y - 1 - under).min(6 * LINE + 4)),
            wheel,
            ring,
        }
    }

    /// Those that may be shown together.
    pub fn all(&self) -> [(&'static str, Area); 15] {
        [
            ("map", self.map),
            ("vitals", self.vitals),
            ("stars", self.stars),
            ("money", self.money),
            ("gun", self.gun),
            ("goal", self.goal),
            ("notice", self.notice),
            ("aim", self.aim),
            ("tip", self.tip),
            ("bar", self.bar),
            ("prompt", self.prompt),
            ("lines", self.lines),
            ("dash", self.dash),
            ("flight", self.flight),
            ("sought", self.sought),
        ]
    }

    /// Where the bar, the prompt and the spoken words stand now. Whoever looks out of a vehicle has its dials in the lower part of the
    /// picture, up to a third of it from the lower edge, whatever the size of the letters. There the words stand left of the middle and
    /// the prompt with the bar under it right of it, from under the notice down to where the aim ends: over every dial. A long prompt
    /// takes more rows, and where the bar has no room under them it stands under the words.
    /// For everybody else a second row of the prompt goes on the place of the bar, which then stands right of the aim.
    pub fn words(&self, s: &Shown) -> [Area; 3] {
        let (none, left) = (Area::default(), self.beside());
        let (top, wide) = (left.y, left.w);
        let x = self.aim.x + self.aim.w + MARGIN;
        if !s.aside() {
            // A radio subtitle at the bottom takes the place of a line: the key prompt goes up one line while one shows.
            // Only for a prompt with no bar and no wheel: the bar's place is the line above the prompt, and the wheel has the room.
            let up = if s.wheel.is_some() || s.bar.is_some() || s.prompt.is_empty() || spoken(self.lines, &s.line).is_empty() {
                0
            } else {
                LINE
            };
            if self.hint(s).len() < 2 {
                return [self.bar, Area { y: self.prompt.y - up, ..self.prompt }, self.lines];
            }
            let bar = if s.bar.is_some() { Area::new(x, top, BAR.min(wide), self.bar.h) } else { none };
            // Two rows already reach up to the aim: they stay where they are.
            return [bar, Area { y: self.prompt.y - LINE, h: self.prompt.h + LINE, ..self.prompt }, self.lines];
        }
        let (deep, moves) = (self.deep(s), self.bar_moves(s));
        let under = if s.bar.is_some() { self.bar.h } else { 0 };
        let lines = match spoken(self.said(s), &s.line).len() as i32 {
            0 => none,
            n => Area { h: n * LINE + 3, ..left },
        };
        let prompt = match self.hint(s).len() as i32 {
            0 => none,
            1 => Area::new(x, top, (width(&s.prompt) + 8).min(wide), self.prompt.h.min(deep - under)),
            n => Area::new(x, top, wide, n * LINE + 4),
        };
        let bar = if s.bar.is_none() {
            none
        } else if moves {
            Area::new(left.x, if lines == none { top } else { top + lines.h + 1 }, BAR.min(wide), under)
        } else {
            let below = if s.prompt.is_empty() { top } else { (top + prompt.h + 1).min(top + deep - under) };
            Area::new(x, below, BAR.min(wide), under)
        };
        [bar, prompt, lines]
    }

    /// Where spoken words have room at the dials: the bar may take some of it.
    pub fn said(&self, s: &Shown) -> Area {
        let left = self.beside();
        if self.bar_moves(s) { Area { h: left.h - self.bar.h - 1, ..left } } else { left }
    }

    /// How far down the prompt and the bar may go beside the aim. The figures of an aircraft begin higher than the aim ends where the
    /// letters are large.
    fn deep(&self, s: &Shown) -> i32 {
        let left = self.beside();
        if s.flight.is_some() { left.h.min(self.flight.y - 1 - left.y) } else { left.h }
    }

    /// The rows of the prompt as they are drawn. At the dials there are as many as it needs and as fit, elsewhere two, or one under the
    /// wheel; where that is not enough whole parts of it (`E  START THE JOB · F  GET OUT`) go from the end before anything is cut.
    pub fn hint(&self, s: &Shown) -> Vec<String> {
        if s.prompt.is_empty() {
            return Vec::new();
        }
        let (wide, most) = match () {
            () if s.aside() => (self.beside().w, (self.deep(s) - 4) / LINE),
            () => (self.prompt.w, if s.wheel.is_some() { 1 } else { 2 }),
        };
        let (wide, mut text) = (wide - 8, s.prompt.as_str());
        while wrap(text, wide).len() as i32 > most
            && let Some((first, _)) = text.rsplit_once(" · ")
        {
            text = first;
        }
        if width(text) <= wide {
            return vec![text.into()];
        }
        by_keys(text, wide).filter(|r| r.len() as i32 <= most).unwrap_or_else(|| rows(text, wide, most as usize))
    }

    /// Whether the bar stands under the words, since a long prompt leaves no room for it.
    fn bar_moves(&self, s: &Shown) -> bool {
        s.aside() && s.bar.is_some() && {
            let n = self.hint(s).len() as i32;
            n > 1 && n * LINE + 4 + 1 + self.bar.h > self.deep(s)
        }
    }

    /// Where the police's description stands: nowhere while the wheel, or the words, the prompt or the bar are there.
    pub fn sought_at(&self, s: &Shown) -> Option<Area> {
        if s.wheel.is_some() || s.aside() || s.bar.is_some() && self.hint(s).len() > 1 {
            return None;
        }
        let low = if s.flight.is_some() { self.flight.y } else { self.dash.y };
        Some(Area { h: (low - 1 - self.sought.y).min(6 * LINE + 4), ..self.sought })
    }

    /// Left of the aim, from under the notice down to where the aim ends.
    pub fn beside(&self) -> Area {
        let (top, wide) = (self.notice.y + self.notice.h + 1, (self.aim.x - 2 * MARGIN).min(BESIDE));
        Area::new(self.aim.x - MARGIN - wide, top, wide, self.aim.y + self.aim.h - top)
    }
}

// ---- marks on the maps --------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Mission,
    Goal,
    Shop,
    Garage,
    Police,
    Enemy,
    Car,
    Air,
    /// A market, a concert, a fair.
    Event,
    /// A stop on a bus line.
    Bus,
    /// Something hidden that the player found or was told of.
    Find,
    /// A place the player owns or sleeps in.
    Home,
    /// A job that pays by the hour.
    Work,
    /// A ramp to jump, or a race against the clock.
    Sport,
    /// Bicycles for everybody.
    Bicycle,
    /// A filling station.
    Fuel,
    /// A cash machine.
    Cash,
    /// Where helicopters land. Only the big map has it; the ground there has the same colour.
    Pad,
    /// The player's own marker.
    Marker,
}
pub const ICONS: [(Icon, &str); 19] = [
    (Icon::Mission, "Mission"),
    (Icon::Goal, "Goal"),
    (Icon::Shop, "Shop"),
    (Icon::Garage, "Garage"),
    (Icon::Police, "Police"),
    (Icon::Enemy, "Enemy"),
    (Icon::Car, "Your car"),
    (Icon::Air, "Aircraft"),
    (Icon::Event, "Event"),
    (Icon::Bus, "Bus stop"),
    (Icon::Find, "Find"),
    (Icon::Home, "Home"),
    (Icon::Work, "Work"),
    (Icon::Sport, "Jump or race"),
    (Icon::Bicycle, "Bicycles"),
    (Icon::Fuel, "Fuel"),
    (Icon::Cash, "Cash machine"),
    (Icon::Pad, "Helipad"),
    (Icon::Marker, "Marker"),
];
impl Icon {
    pub fn name(self) -> &'static str {
        ICONS.iter().find(|i| i.0 == self).map_or("", |i| i.1)
    }
    /// The map always shows it: where the player has to go and what they marked.
    pub fn stays(self) -> bool {
        matches!(self, Icon::Goal | Icon::Marker)
    }
    /// Which marks give way where there is no room for all: the higher ones.
    fn rank(self) -> u8 {
        match self {
            Icon::Goal | Icon::Marker => 0,
            Icon::Mission => 1,
            Icon::Police | Icon::Enemy => 2,
            Icon::Car | Icon::Find => 3,
            Icon::Event | Icon::Home => 4,
            Icon::Shop | Icon::Garage | Icon::Work => 5,
            Icon::Air | Icon::Sport => 6,
            Icon::Bus | Icon::Bicycle | Icon::Fuel | Icon::Cash => 7,
            Icon::Pad => 8,
        }
    }
}

/// Of marks in dots those that fit: none on another, and no more than `most` and, of those pinned to the rim, `pinned`. The last
/// one is the most important, to be drawn over the rest. `off` is how far a mark is from the player.
pub fn thin(mut marks: Vec<(i32, i32, Icon, bool, f32)>, gap: i32, most: usize, pinned: usize) -> Vec<(i32, i32, Icon)> {
    marks.sort_by(|a, b| a.2.rank().cmp(&b.2.rank()).then(a.4.total_cmp(&b.4)));
    let mut kept: Vec<(i32, i32, Icon)> = Vec::new();
    let mut at_rim = 0;
    for (x, y, icon, rim, _) in marks {
        let full = kept.len() >= most || rim && at_rim >= pinned;
        if !icon.stays() && (full || kept.iter().any(|k| (k.0 - x).abs() < gap && (k.1 - y).abs() < gap)) {
            continue;
        }
        at_rim += rim as usize;
        kept.push((x, y, icon));
    }
    kept.reverse();
    kept
}

pub const ROUTE_GOAL: Ink = [250, 224, 138, 255];
pub const ROUTE_MARKER: Ink = [200, 107, 255, 255];

/// Drawn with its middle at the point.
pub fn draw_icon(c: &mut Canvas, x: i32, y: i32, icon: Icon) {
    let (rows, ink): ([&str; 7], Ink) = match icon {
        Icon::Mission => (["ooooooo", "o#ooo#o", "o##o##o", "o#o#o#o", "o#ooo#o", "o#ooo#o", "ooooooo"], [239, 188, 101, 255]),
        Icon::Goal => ([".ooooo.", "oo###oo", "o##o##o", "o#o#o#o", "o##o##o", "oo###oo", ".ooooo."], ROUTE_GOAL),
        Icon::Shop => (["..ooo..", ".oo#oo.", ".o#o#o.", "o#####o", "o#####o", "o#####o", "ooooooo"], [143, 209, 106, 255]),
        Icon::Garage => (["..ooo..", ".oo#oo.", "oo###oo", "o#####o", "o#ooo#o", "o#ooo#o", "ooooooo"], [242, 79, 208, 255]),
        Icon::Police => (["ooooooo", "o#####o", "o#####o", "o##o##o", "oo###oo", ".oo#oo.", "..ooo.."], BLUE),
        Icon::Enemy => ([".......", "..ooo..", ".o###o.", ".o###o.", ".o###o.", "..ooo..", "......."], [252, 80, 80, 255]),
        Icon::Car => ([".ooooo.", ".o###o.", "o#ooo#o", "o#####o", "o#o#o#o", "o#####o", "ooo.ooo"], [79, 209, 255, 255]),
        Icon::Air => (["..ooo..", "ooo#ooo", "o#####o", "ooo#ooo", ".oo#oo.", ".o###o.", ".ooooo."], [214, 226, 240, 255]),
        Icon::Event => (["...o...", ".o.o.o.", "..o#o..", "oo###oo", "..o#o..", ".o.o.o.", "...o..."], [255, 168, 72, 255]),
        Icon::Bus => (["ooooooo", "o#####o", "o#ooo#o", "o#####o", "o#####o", "oo#o#oo", ".ooooo."], [255, 224, 96, 255]),
        Icon::Find => ([".ooooo.", "oo###oo", "o##o##o", "ooo##oo", ".oo#oo.", ".ooooo.", ".oo#oo."], [72, 214, 178, 255]),
        Icon::Home => (["ooooooo", "o#o#o#o", "o#####o", "o#ooo#o", "o#o#o#o", "o#####o", "ooooooo"], [240, 238, 226, 255]),
        Icon::Work => ([".ooooo.", ".o###o.", "oo#o#oo", "o#####o", "ooo#ooo", "o#####o", "ooooooo"], [178, 150, 255, 255]),
        Icon::Sport => (["ooooo..", "o###ooo", "o#####o", "o###ooo", "o#ooo..", "o#o....", "ooo...."], [95, 200, 232, 255]),
        Icon::Bicycle => (["ooooooo", "oo#o##o", "oo###oo", "ooo#ooo", "###o###", "#o#o#o#", "###o###"], [120, 232, 160, 255]),
        Icon::Fuel => (["ooooooo", "o###oo#", "o#o#o##", "o###o#o", "o####oo", "o###ooo", "ooooooo"], [255, 128, 96, 255]),
        Icon::Cash => (["ooooooo", "ooo#ooo", "oo####o", "oo##ooo", "ooo##oo", "o####oo", "ooo#ooo"], [150, 226, 120, 255]),
        Icon::Pad => (["#######", "#o###o#", "#o###o#", "#ooooo#", "#o###o#", "#o###o#", "#######"], PAD_INK),
        Icon::Marker => (["...o...", "..o#o..", ".o###o.", "o##o##o", ".o###o.", "..o#o..", "...o..."], ROUTE_MARKER),
    };
    if c.manner.contrast {
        // A white edge all round.
        for (j, row) in rows.iter().enumerate() {
            for (i, _) in row.bytes().enumerate().filter(|(_, b)| *b != b'.') {
                c.rect(Area::new(x - 4 + i as i32, y - 4 + j as i32, 3, 3), WHITE);
            }
        }
    }
    c.stamp(x - 3, y - 3, &rows, ink);
}

/// The player: an arrowhead turned to one of sixteen directions; 0 is up, then clockwise.
pub fn draw_arrow(c: &mut Canvas, x: i32, y: i32, turn: u8) {
    let (sin, cos) = (turn as f32 * std::f32::consts::TAU / 16.0).sin_cos();
    let place = |a: f32, b: f32| (x as f32 + a * cos - b * sin, y as f32 + a * sin + b * cos);
    let (tip, left, notch, right) = (place(0.0, -4.0), place(-3.0, 3.0), place(0.0, 1.5), place(3.0, 3.0));
    for (ink, thick) in [(DARK, 3), (WHITE, 1)] {
        for (a, b) in [(tip, left), (left, notch), (notch, right), (right, tip), (tip, notch)] {
            c.line(a, b, thick, ink, |_, _| true);
        }
    }
}

/// Which of the sixteen directions `way` is on a map where `up` is up.
pub fn sixteenth(way: Vec2, up: Vec2) -> u8 {
    let right = Vec2::new(-up.y, up.x);
    let angle = way.dot(right).atan2(way.dot(up));
    (angle / std::f32::consts::TAU * 16.0).round().rem_euclid(16.0) as u8
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: Vec2,
    pub icon: Icon,
    /// Stays at the rim when it is off the small map.
    pub far: bool,
}

/// Where the police look for the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Search {
    pub at: Vec2,
    pub radius: f32,
    /// How far the ring round it reaches, where they only keep their eyes open. 0 for none.
    pub wide: f32,
    pub ink: Ink,
}

/// The small map, already in dots, so that it compares equal until something moves by a dot.
#[derive(Clone, Debug, PartialEq)]
pub struct SmallMap {
    pub round: bool,
    view: Flat,
    arrow: u8,
    marks: Vec<(i32, i32, Icon)>,
    route: Vec<(i32, i32)>,
    route_ink: Ink,
    search: Option<(i32, i32, i32, Ink)>,
    /// How far the ring round it reaches.
    wide: i32,
    grounds: Vec<(i32, i32, i32, Ink)>,
    north: (i32, i32),
    /// Where the others are, and who they are. At the rim when they are far, and then with their name.
    friends: Vec<(i32, i32, u8, Option<String>)>,
}

/// What playing together puts on the screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartyShown {
    /// Names over the others: the dot under the middle of the word, the player's number, and the name.
    pub names: Vec<(i32, i32, u8, String)>,
    /// The game being played: a player and their line.
    pub scores: Vec<(u8, String)>,
    pub seconds_left: Option<u32>,
}

/// A friend on either map.
pub fn draw_friend(c: &mut Canvas, x: i32, y: i32, number: u8) {
    c.stamp(x - 3, y - 3, &[".ooooo.", "oo###oo", "o#####o", "o#####o", "o#####o", "oo###oo", ".ooooo."], crate::party::ink(number));
}

/// The name of a friend who is off the map, beside their dot at its edge: on the side towards the middle, and wholly on the map.
pub fn draw_friend_name(c: &mut Canvas, map: Area, round: bool, x: i32, y: i32, number: u8, name: &str) {
    let (mid_x, mid_y, half) = (map.x + map.w / 2, map.y + map.h / 2, map.w / 2);
    let top = if y < mid_y { y + 6 } else { y - 12 };
    let wide = width(name);
    let room = if round {
        // As far to each side as the round rim lets the row of letters that is farther from the middle go.
        let off = (top - mid_y).abs().max((top + 7 - mid_y).abs());
        ((half - 2).pow(2) - off.pow(2)).max(0).isqrt()
    } else {
        half - 2
    };
    let (least, most) = (mid_x - room + wide / 2 + 1, mid_x + room - (wide + 1) / 2 - 1);
    let at = if least <= most { x.clamp(least, most) } else { mid_x };
    c.edged_mid(at, top, name, 1, crate::party::ink(number));
}

fn draw_party(c: &mut Canvas, a: Area, p: &PartyShown) {
    for (x, y, number, name) in &p.names {
        c.edged_mid(*x, *y - 5, name, 1, crate::party::ink(*number));
    }
    if p.scores.is_empty() {
        return;
    }
    let wide = p.scores.iter().map(|s| width(&s.1)).max().unwrap_or(0).max(width("00:00"));
    let (x, mut y) = (c.width as i32 - wide - 8, c.height as i32 * 2 / 5);
    let lines = p.scores.len() as i32 + p.seconds_left.is_some() as i32;
    let board = Area::new(x - 4, y - 3, wide + 8, lines * LINE + 5);
    if !board.meets(&a) {
        return;
    }
    c.rect(board, [10, 12, 24, 160]);
    if let Some(s) = p.seconds_left {
        c.text(x, y, &clock(s as f32), 1, WHITE);
        y += LINE;
    }
    for (number, line) in &p.scores {
        c.text(x, y, line, 1, crate::party::ink(*number));
        y += LINE;
    }
}

pub struct SmallMapInput<'a> {
    pub at: Vec2,
    /// Where the camera looks, and where the player faces.
    pub look: Vec2,
    pub face: Vec2,
    /// Metres from the middle to the rim.
    pub radius: f32,
    pub round: bool,
    pub turning: bool,
    /// Marks have a white edge.
    pub contrast: bool,
    pub marks: &'a [Mark],
    pub route: &'a mut dyn Iterator<Item = Vec2>,
    pub route_ink: Ink,
    pub search: Option<Search>,
    /// Ground that belongs to somebody.
    pub grounds: &'a [Search],
}

/// Metres shown at walking pace, and with speed added: 52 to 94 as in the Unity game, or more to show a search.
pub fn map_radius(speed: f32, at: Vec2, search: Option<Search>) -> f32 {
    let near = 52.0 + (speed * 1.65).min(42.0);
    search.map_or(near, |s| near.max((s.radius.max(s.wide) * 1.1).max(s.at.distance(at) + s.radius * 0.35).min(270.0)))
}

/// The most marks on the small map, and of them the most at its rim.
const SMALL_MARKS: usize = 14;
const SMALL_PINNED: usize = 5;
/// How wide a mark with a white edge is, and so how far apart two of them are.
pub(crate) const EDGED: i32 = 9;

/// Room for the player at `me` and for the marks that always stay: these move just far enough from the player and from each other,
/// to where it `fits`. What else is that near the player goes.
fn make_room(marks: &mut Vec<(i32, i32, Icon, bool, f32)>, me: (i32, i32), fits: impl Fn(i32, i32) -> bool) {
    let on = |p: (i32, i32), q: (i32, i32)| (p.0 - q.0).abs() < EDGED && (p.1 - q.1).abs() < EDGED;
    marks.retain(|m| m.2.stays() || !on((m.0, m.1), me));
    // The goal first, then the player's own marker.
    marks.sort_by_key(|m| (!m.2.stays(), m.2 == Icon::Marker));
    let mut taken = vec![me];
    for m in marks.iter_mut().take_while(|m| m.2.stays()) {
        let free = |p: (i32, i32)| !taken.iter().any(|t| on(p, *t));
        if !free((m.0, m.1)) {
            let reach = -2 * EDGED..=2 * EDGED;
            let near = reach.clone().flat_map(|y| reach.clone().map(move |x| (x, y)));
            let places = near.map(|(x, y)| (x * x + y * y, m.0 + x, m.1 + y));
            if let Some((_, x, y)) = places.filter(|(_, x, y)| fits(*x, *y) && free((*x, *y))).min() {
                (m.0, m.1) = (x, y);
            }
        }
        taken.push((m.0, m.1));
    }
}

impl SmallMap {
    pub fn new(place: Area, i: SmallMapInput) -> SmallMap {
        let half = place.w as f32 / 2.0;
        // Steps a little under one dot in place, turn and size.
        let radius = (i.radius / 2.0).round() * 2.0;
        let scale = half / radius;
        let up = if i.turning && i.look.length_squared() > 1e-6 {
            let step = 1.0 / half;
            Vec2::from_angle((i.look.to_angle() / step).round() * step)
        } else {
            NORTH
        };
        let mid = (place.x as f32 + half, place.y as f32 + half);
        let view = Flat { centre: (i.at * scale).round() / scale, mid, scale, up };
        let rim = half - 4.0;
        let round = |p: (f32, f32)| (p.0.round() as i32, p.1.round() as i32);
        let off = |x: f32, y: f32| if i.round { x.hypot(y) } else { x.abs().max(y.abs()) };
        let pin = |p: (f32, f32)| {
            let (x, y) = (p.0 - mid.0, p.1 - mid.1);
            let far = off(x, y);
            let k = if far > rim { rim / far } else { 1.0 };
            (far > rim, (mid.0 + x * k, mid.1 + y * k))
        };
        // What is near, and of what is far away the few that matter most.
        let marks = i.marks.iter().filter_map(|m| {
            let (out, p) = pin(view.dot(m.at));
            (!out || m.far).then(|| (round(p).0, round(p).1, m.icon, out, m.at.distance_squared(i.at)))
        });
        let mut marks: Vec<_> = marks.collect();
        if i.contrast {
            make_room(&mut marks, (mid.0 as i32, mid.1 as i32), |x, y| off(x as f32 - mid.0, y as f32 - mid.1) <= rim);
        }
        let marks = thin(marks, if i.contrast { EDGED } else { 5 }, SMALL_MARKS, SMALL_PINNED);
        let mut route = Vec::new();
        let mut was_near = true;
        for p in i.route {
            // One point past the rim is enough.
            let near = view.dot(p);
            if !was_near {
                break;
            }
            was_near = (near.0 - mid.0).hypot(near.1 - mid.1) < half * 2.5;
            route.push(round(near));
        }
        let north = pin(view.dot(view.centre + NORTH * radius * 4.0)).1;
        let ring = |s: Search| {
            let p = round(view.dot(s.at));
            (p.0, p.1, (s.radius * scale) as i32, s.ink)
        };
        SmallMap {
            round: i.round,
            view,
            arrow: sixteenth(i.face, up),
            marks,
            route,
            route_ink: i.route_ink,
            search: i.search.map(ring),
            wide: i.search.map_or(0, |s| (s.wide * scale) as i32),
            grounds: i.grounds.iter().filter(|s| s.at.distance(i.at) < s.radius + radius * 1.5).map(|s| ring(*s)).collect(),
            north: round(north),
            friends: Vec::new(),
        }
    }

    /// Puts the others on the map, at its rim and with their name when they are off it.
    pub fn with_friends(mut self, place: Area, friends: &[(Vec2, u8, &str)]) -> SmallMap {
        let half = place.w as f32 / 2.0;
        let (mid, rim) = ((place.x as f32 + half, place.y as f32 + half), half - 4.0);
        self.friends = friends
            .iter()
            .map(|(at, number, name)| {
                let p = self.view.dot(*at);
                let (x, y) = (p.0 - mid.0, p.1 - mid.1);
                let far = if self.round { x.hypot(y) } else { x.abs().max(y.abs()) };
                let k = if far > rim { rim / far } else { 1.0 };
                ((mid.0 + x * k).round() as i32, (mid.1 + y * k).round() as i32, *number, (far > rim).then(|| name.to_string()))
            })
            .collect();
        self
    }

    /// The marks and their middles, the most important last.
    pub fn marks(&self) -> &[(i32, i32, Icon)] {
        &self.marks
    }

    fn draw(&self, c: &mut Canvas, a: Area, city: &CityMap) {
        let (cx, cy, half) = (a.x as f32 + a.w as f32 / 2.0, a.y as f32 + a.h as f32 / 2.0, a.w as f32 / 2.0);
        let round = self.round;
        // Squared, as this is asked for every dot.
        let from_middle = move |x: i32, y: i32| (x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2);
        let keep = move |x: i32, y: i32| a.holds(x, y) && (!round || from_middle(x, y) < (half - 0.6).powi(2));
        city.draw(c, a, &self.view, keep);
        for (x, y, r, ink) in &self.grounds {
            draw_search(c, (*x as f32, *y as f32), *r as f32, *ink, a, keep);
        }
        if let Some((x, y, r, ink)) = self.search {
            draw_search(c, (x as f32, y as f32), r as f32, ink, a, keep);
            draw_wide(c, (x as f32, y as f32), self.wide as f32, ink, keep);
        }
        draw_route(c, &self.route, self.route_ink, keep);
        if round {
            for y in a.y..a.y + a.h {
                let mut x = a.x;
                // Where the rim began in this row.
                let mut from = None;
                while x < a.x + a.w {
                    let d = from_middle(x, y);
                    if d < half * half && d >= (half - 1.6).powi(2) {
                        from.get_or_insert(x);
                    } else if let Some(from) = from.take() {
                        c.rect(Area::new(from, y, x - from, 1), DARK);
                    }
                    if d < (half - 1.6).powi(2) {
                        // Inside the rim: on to where the row meets it again, just as far from the other end.
                        x = (2 * a.x + a.w - x).max(x + 1);
                        continue;
                    }
                    x += 1;
                }
                if let Some(from) = from {
                    c.rect(Area::new(from, y, x - from, 1), DARK);
                }
            }
        } else {
            c.frame(a, DARK);
        }
        let shown = |x: i32, y: i32| (x.clamp(a.x + 3, a.x + a.w - 4), y.clamp(a.y + 3, a.y + a.h - 4));
        let (x, y) = shown(self.north.0, self.north.1);
        c.text(x - 2, y - 3, "N", 1, WHITE);
        for (x, y, icon) in &self.marks {
            let (x, y) = shown(*x, *y);
            draw_icon(c, x, y, *icon);
        }
        for (x, y, number, name) in &self.friends {
            let (x, y) = shown(*x, *y);
            draw_friend(c, x, y, *number);
            if let Some(name) = name {
                draw_friend_name(c, a, round, x, y, *number, name);
            }
        }
        draw_arrow(c, cx as i32, cy as i32, self.arrow);
    }
}

/// The ring the police search, lightly filled.
pub fn draw_search(c: &mut Canvas, (x, y): (f32, f32), r: f32, ink: Ink, a: Area, keep: impl Fn(i32, i32) -> bool) {
    let span = |v: f32, reach: f32, from: i32, long: i32| {
        ((v - reach).ceil().max(from as f32) as i32, (v + reach).min((from + long - 1) as f32) as i32)
    };
    let (top, bottom) = span(y, r, a.y, a.h);
    for j in top..=bottom {
        let across = |r: f32| (r * r - (j as f32 - y).powi(2)).max(0.0).sqrt();
        let (outer, inner) = (across(r), across((r - 1.5).max(0.0)));
        let (left, right) = span(x, outer, a.x, a.w);
        for i in (left..=right).filter(|&i| keep(i, j)) {
            let cover = if (i as f32 - x).abs() >= inner { 220 } else { 60 };
            c.dot(i, j, [ink[0], ink[1], ink[2], cover]);
        }
    }
}

/// The ring round that, where the police only keep their eyes open: a broken line.
pub fn draw_wide(c: &mut Canvas, (x, y): (f32, f32), r: f32, ink: Ink, keep: impl Fn(i32, i32) -> bool) {
    if r < 4.0 {
        return;
    }
    // Strokes and gaps of about four dots, an even number of them.
    let parts = ((r * std::f32::consts::TAU / 8.0).round() * 2.0).max(8.0);
    let dots = (r * std::f32::consts::TAU * 1.2).ceil() as u32;
    let mut last = None;
    for n in 0..dots {
        let turn = n as f32 / dots as f32;
        if (turn * parts) as u32 % 2 == 1 {
            continue;
        }
        let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
        let p = ((x + cos * r).round() as i32, (y + sin * r).round() as i32);
        if last != Some(p) && keep(p.0, p.1) {
            c.dot(p.0, p.1, [ink[0], ink[1], ink[2], 200]);
        }
        last = Some(p);
    }
}

pub fn draw_route(c: &mut Canvas, route: &[(i32, i32)], ink: Ink, keep: impl Fn(i32, i32) -> bool + Copy) {
    let more = c.manner.contrast as i32;
    for (ink, thick) in [(DARK, 4 + more), (ink, 2 + more)] {
        for w in route.windows(2) {
            let f = |p: (i32, i32)| (p.0 as f32, p.1 as f32);
            c.line(f(w[0]), f(w[1]), thick, ink, keep);
        }
    }
}

// ---- the parts ----------------------------------------------------------------------------------------------------------

/// Bars in dots of a hundred.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vitals {
    pub health: u8,
    pub armour: u8,
    pub flash: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stars {
    pub lit: u8,
    /// The lit ones are hidden for this moment, or grey for a player who wants no blinking.
    pub dark: bool,
    pub grey: bool,
    /// How sure the police are that it is you, 0 to 11; `None` hides the eye.
    pub eye: Option<u8>,
    pub seen: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Money {
    pub cash: String,
    /// Dirty money, in its own colour, when there is any.
    pub dirty: String,
    /// `+$115` for a moment after a change.
    pub change: String,
    pub gain: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gun {
    pub name: String,
    pub count: String,
    pub warn: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GoalShown {
    pub text: String,
    pub time: String,
    pub hurry: bool,
    pub count: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoticeShown {
    pub text: String,
    pub big: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineShown {
    pub who: String,
    pub text: String,
}

/// A named bar in the middle, such as a witness's call or struggling out of cuffs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarShown {
    pub text: String,
    /// 0 to 100.
    pub fill: u8,
    pub good: bool,
}

/// The instruments of an aircraft, in the steps that are drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FlightShown {
    pub height: i32,
    /// Tenths of a metre a second.
    pub climb: i32,
    /// Degrees from north.
    pub heading: u16,
    /// Dots of the bar, 0 to 58.
    pub power: Option<u8>,
    pub word: &'static str,
    pub alarm: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dash {
    pub speed: u32,
    pub gear: char,
    /// How whole the car is, 0 to 100.
    pub shape: u8,
    /// How full the tank is, 0 to 100, when there is one.
    pub fuel: Option<u8>,
    /// How full the bottle of the boost is, 0 to 100, where one is fitted.
    pub boost: Option<u8>,
    /// The indicators, left and right, as they are lit now.
    pub arrows: (bool, bool),
    /// The station that is on, or nothing.
    pub radio: String,
}

/// What the police look for and whether it still fits; and whether they would know the player.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoughtShown {
    pub signs: Vec<(String, bool)>,
    pub known: bool,
    /// Who rings, and the key to answer: the phone looks up in the same place, as nobody rings who is wanted.
    pub call: Option<(String, String)>,
}

/// A mark on the board of a game's card, which is one wide and one high, from its upper left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bit {
    pub at: [f32; 2],
    /// Of a filled box. Without one it is an arrow with its middle at `at`, that points as `way` says: up, right, down, left.
    pub size: Option<[f32; 2]>,
    pub way: u8,
    pub tone: Tone,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Faint,
    Plain,
    Warm,
    Good,
    Bad,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TipShown {
    pub title: String,
    pub text: String,
    pub hint: String,
    /// It may go down to the small map.
    pub tall: bool,
    /// Drawn instead of the text.
    pub board: Vec<Bit>,
    /// Which page of a long text is shown: a long card turns a page every few seconds, each page whole.
    pub page: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aim {
    /// How far the crosshair's lines stand apart in dots; `None` hides it.
    pub gap: Option<i32>,
    pub hit: bool,
    pub kill: bool,
    /// Where pain came from: one of sixteen directions round the middle, 0 is ahead; and strength 1 to 3.
    pub hurt: Vec<(u8, u8)>,
    /// Through the glass on the gun, with its own cross.
    pub scope: bool,
}

/// The weapon wheel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WheelShown {
    /// The field pointed at.
    pub at: usize,
    /// What lies in each field, and whether there is anything to take.
    pub fields: [(&'static str, bool); 8],
    /// The key of each field. The HUD puts the player's own there.
    pub keys: [String; 8],
    /// The weapon pointed at, its rounds, and how to get at the next one in the same field.
    pub name: String,
    pub count: String,
    pub hint: String,
}

/// One plate of the ring: the labels it may show, longest first (such as `L Lights`, then `Lights`), and whether the field is on now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RingPlate {
    pub labels: Vec<String>,
    pub lit: bool,
}

/// The ring of a vehicle: each field on its plate round the middle, the one pointed at lit, and what it is told in the middle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RingShown {
    /// Each plate, clockwise from the top.
    pub plates: Vec<RingPlate>,
    /// The field pointed at.
    pub at: Option<usize>,
    /// What the pointed field is called, what it is in now, and the key or button for it.
    pub name: String,
    /// The short name of the pointed field, for the middle when the whole name does not fit.
    pub name_short: String,
    pub state: String,
    pub key: String,
    /// It acts while its button is held.
    pub acting: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub map: Option<SmallMap>,
    pub vitals: Option<Vitals>,
    pub stars: Stars,
    pub money: Money,
    pub gun: Gun,
    pub sought: SoughtShown,
    pub goal: GoalShown,
    pub notice: NoticeShown,
    pub aim: Aim,
    pub tip: TipShown,
    pub bar: Option<BarShown>,
    pub prompt: String,
    pub line: LineShown,
    /// The words, the prompt and the bar make room for the dials of a vehicle, see [`Places::words`].
    pub dials: bool,
    pub dash: Option<Dash>,
    pub flight: Option<FlightShown>,
    pub wheel: Option<WheelShown>,
    /// The ring of the vehicle, while it is open.
    pub ring: Option<RingShown>,
    /// Gas in the eyes, 0 to 5. It lies under everything.
    pub veil: u8,
    /// The picture goes black, 0 to 8: a cut between two places. It lies under everything too.
    pub fade: u8,
    /// Names over friends and the score. They lie under everything else too.
    pub party: PartyShown,
}
impl Shown {
    /// The wheel, or the ring, lies over the places at the sides, and over the dials too.
    fn aside(&self) -> bool {
        self.dials && self.wheel.is_none() && self.ring.is_none()
    }
    /// The words, or the bar, are where the tip is otherwise, which waits.
    pub fn over_the_tip(&self, places: &Places) -> bool {
        self.aside() && !self.line.text.is_empty() || places.bar_moves(self)
    }
}

const STAR: [&str; 9] =
    ["...ooo...", "..oo#oo..", "ooo###ooo", "o#######o", "oo#####oo", ".oo###oo.", ".o##o##o.", "oo#ooo#oo", "ooo...ooo"];
const EYE: [&str; 9] = [
    "....ooooooo....",
    "..ooo#####ooo..",
    "ooo##ooooo##ooo",
    "o##ooooooooo##o",
    "o#ooooooooooo#o",
    "o##ooooooooo##o",
    "ooo##ooooo##ooo",
    "..ooo#####ooo..",
    "....ooooooo....",
];

fn draw_vitals(c: &mut Canvas, a: Area, v: &Vitals) {
    c.rect(a, DARK);
    let long = (a.w - 3) * 3 / 5;
    let bar = |c: &mut Canvas, x: i32, w: i32, part: u8, ink: Ink| {
        c.rect(Area::new(x, a.y + 1, w, a.h - 2), [44, 48, 58, 255]);
        // Something left always shows.
        let fill = if part == 0 { 0 } else { (w * part as i32 / 100).max(1) };
        c.rect(Area::new(x, a.y + 1, fill, a.h - 2), ink);
        c.rect(Area::new(x, a.y + 1, fill, 1), [255, 255, 255, 60]);
    };
    let health = if v.flash {
        WHITE
    } else if v.health <= 25 {
        RED
    } else {
        GREEN
    };
    bar(c, a.x + 1, long, v.health, health);
    bar(c, a.x + 2 + long, a.w - 3 - long, v.armour, BLUE);
}

fn draw_stars(c: &mut Canvas, a: Area, s: &Stars) {
    if s.lit > 0 {
        for i in 0..5 {
            let ink = match (i < s.lit as i32 && !s.dark, s.grey) {
                (true, false) => AMBER,
                (true, true) => DIM,
                _ => [52, 56, 68, 255],
            };
            c.stamp(a.x + a.w - 9 * (5 - i), a.y, &STAR, ink);
        }
    }
    if let Some(fill) = s.eye {
        let (x, y) = (a.x + a.w - 45 - 18, a.y);
        let ink = if s.seen { RED } else { WHITE };
        c.stamp(x, y, &EYE, ink);
        // Fills from left to right inside the lids, round a dark pupil.
        for (row, (from, to)) in [(2, (5, 10)), (3, (3, 12)), (4, (2, 13)), (5, (3, 12)), (6, (5, 10))] {
            for i in from..to.min(2 + fill as i32) {
                if !(6..9).contains(&i) || !(3..6).contains(&row) {
                    c.dot(x + i, y + row, if s.seen { RED } else { AMBER });
                }
            }
        }
        c.rect(Area::new(x + 7, y + 4, 1, 1), ink);
    }
}

fn draw_money(c: &mut Canvas, a: Area, m: &Money) {
    if m.cash.is_empty() {
        return;
    }
    let right = a.x + a.w - 1;
    c.edged_right(right, a.y + 1, &m.cash, 1, WHITE);
    let mut edge = right - width(&m.cash) - 6;
    if !m.dirty.is_empty() {
        c.edged_right(edge, a.y + 1, &m.dirty, 1, DIRTY);
        edge -= width(&m.dirty) + 6;
    }
    if !m.change.is_empty() && width(&m.change) <= edge - a.x {
        c.edged_right(edge, a.y + 1, &m.change, 1, if m.gain { GREEN } else { RED });
    }
}

fn draw_gun(c: &mut Canvas, a: Area, g: &Gun) {
    if g.name.is_empty() {
        return;
    }
    let right = a.x + a.w - 1;
    c.edged_right(right, a.y + 1, &cut(&g.name, a.w - 2), 1, DIM);
    c.edged_right(right, a.y + 11, &g.count, 1, if g.warn { RED } else { WHITE });
}

fn draw_goal(c: &mut Canvas, a: Area, g: &GoalShown) {
    let mut y = a.y + 1;
    if !g.text.is_empty() {
        let mut lines = wrap(&g.text, a.w - 2);
        if lines.len() > 3 {
            let rest = lines.split_off(2).join(" ");
            // Too long to be cut by its width alone: the third line takes what fits.
            lines.push(cut(&(rest + "…"), a.w - 2));
        }
        for line in lines {
            c.edged(a.x + 1, y, &line, 1, AMBER);
            y += LINE;
        }
    }
    let mut x = a.x + 1;
    if !g.time.is_empty() {
        c.edged(x, y, &g.time, 1, if g.hurry { RED } else { WHITE });
        x += width(&g.time) + 10;
    }
    if !g.count.is_empty() {
        c.edged(x, y, &g.count, 1, WHITE);
    }
}

pub(crate) fn draw_notice(c: &mut Canvas, a: Area, n: &NoticeShown) {
    if n.text.is_empty() {
        return;
    }
    let mid = a.x + a.w / 2;
    if n.big && width(&n.text) * 2 + 4 <= a.w {
        c.edged_mid(mid, a.y + 2, &n.text, 2, AMBER);
        return;
    }
    let mut lines = wrap(&n.text, a.w - 2);
    if lines.len() > 2 {
        let rest = lines.split_off(1).join(" ");
        lines.push(cut(&rest, a.w - 2));
    }
    for (i, line) in lines.iter().enumerate() {
        c.edged_mid(mid, a.y + 1 + i as i32 * LINE, line, 1, if n.big { AMBER } else { WHITE });
    }
}

fn draw_aim(c: &mut Canvas, a: Area, s: &Aim) {
    let (x, y) = (a.x + a.w / 2, a.y + a.h / 2);
    if s.scope {
        c.rect(Area::new(x, y, 1, 1), RED);
    } else if let Some(gap) = s.gap {
        let gap = gap.clamp(2, a.w / 2 - 12);
        for (grow, ink) in [(1, DARK), (0, WHITE)] {
            let mut bar = |x: i32, y: i32, w: i32, h: i32| c.rect(Area::new(x - grow, y - grow, w + 2 * grow, h + 2 * grow), ink);
            bar(x, y, 1, 1);
            bar(x - gap - 4, y, 4, 1);
            bar(x + gap + 1, y, 4, 1);
            bar(x, y - gap - 4, 1, 4);
            bar(x, y + gap + 1, 1, 4);
        }
    }
    if s.hit {
        for (grow, ink) in [(1, DARK), (0, if s.kill { RED } else { WHITE })] {
            for i in 3..7 {
                for (sx, sy) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    c.rect(Area::new(x + sx * i - grow, y + sy * i - grow, 1 + 2 * grow, 1 + 2 * grow), ink);
                }
            }
        }
    }
    let rim = a.w as f32 / 2.0;
    for (turn, strength) in &s.hurt {
        let middle = *turn as f32 * std::f32::consts::TAU / 16.0;
        for j in a.y..a.y + a.h {
            for i in a.x..a.x + a.w {
                let (dx, dy) = ((i - x) as f32 + 0.5, (j - y) as f32 + 0.5);
                let d = dx.hypot(dy);
                if d < rim - 0.5 && d > rim - 4.5 {
                    let off = (dx.atan2(-dy) - middle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                    if off.abs() < 0.42 {
                        c.dot(i, j, [235, 50, 40, 70 * *strength + 40]);
                    }
                }
            }
        }
    }
}

/// How wide the round sight is, in heights of the picture from its middle.
const SIGHT: f32 = 0.45;

/// What lies under all parts, in one of their places: the round sight picture of the glass, black round it, with a cross that is
/// thick outside and open in the middle; and the gas in the eyes, thinner where the player looks.
fn draw_under(c: &mut Canvas, a: Area, s: &Shown) {
    if s.fade > 0 {
        c.rect(a, [0, 0, 0, (s.fade.min(8) as u32 * 255 / 8) as u8]);
    }
    draw_party(c, a, &s.party);
    if !s.aim.scope && s.veil == 0 {
        return;
    }
    let (w, h) = (c.width as i32, c.height as i32);
    let (tall, veil) = (h as f32, s.veil.min(5) as f32);
    // The gas drifts in waves. Their sines are taken once for each column and row, as this goes over the whole picture.
    let columns: Vec<_> = (a.x..a.x + a.w).map(|i| (i - w / 2) as f32 / tall).map(|x| ((x * 9.0).sin(), (x * 5.0).sin_cos())).collect();
    for j in a.y..a.y + a.h {
        let y = j - h / 2;
        let (up, level) = (y as f32 / tall * 11.0).sin_cos();
        for (i, (wave, (sin, cos))) in (a.x..).zip(&columns) {
            let x = i - w / 2;
            let far = ((x as f32 + 0.5).powi(2) + (y as f32 + 0.5).powi(2)).sqrt() / tall;
            if s.aim.scope {
                let (along, across) = if x.abs() > y.abs() { (x.abs(), y.abs()) } else { (y.abs(), x.abs()) };
                let post = along * 4 > h && across <= h / 180;
                if far > SIGHT || post || (across == 0 && along > 4) {
                    c.dot(i, j, DARK);
                    continue;
                }
                // The rim of the tube is out of focus.
                let rim = (far - SIGHT + 0.05) / 0.05;
                if rim > 0.0 {
                    c.dot(i, j, [10, 11, 18, (rim * 200.0) as u8]);
                }
            }
            if veil > 0.0 {
                let drift = wave + up * cos + level * sin;
                let thick = veil * (17.0 + 34.0 * far.min(0.7) + 3.0 * drift);
                c.dot(i, j, [206, 204, 188, thick as u8]);
            }
        }
    }
}

/// Eight plates round the middle; the one pointed at is lit, and what lies in it is told in the middle.
fn draw_wheel(c: &mut Canvas, a: Area, s: &WheelShown) {
    const HIGH: i32 = 11;
    let (x, y) = (a.x + a.w / 2, a.y + a.h / 2);
    let plate = (a.w * 3 / 10).min(92);
    let (rx, ry) = ((a.w - plate) / 2, (a.h - HIGH) / 2);
    for (i, (name, there)) in s.fields.iter().enumerate() {
        let (sin, cos) = (i as f32 * std::f32::consts::TAU / s.fields.len() as f32).sin_cos();
        let mid = (x + (rx as f32 * sin) as i32, y - (ry as f32 * cos) as i32);
        let p = Area::new(mid.0 - plate / 2, mid.1 - HIGH / 2, plate, HIGH);
        c.rect(p, PANEL);
        c.frame(p, if i == s.at { AMBER } else { DARK });
        let key = cut(&s.keys[i], plate / 3);
        let left = if key.is_empty() { 0 } else { width(&key) + 4 };
        c.text(p.x + 3, p.y + 2, &key, 1, DIM);
        let text = cut(name, plate - 6 - left);
        let ink = match (i == s.at, there) {
            (true, true) => AMBER,
            (_, true) => WHITE,
            _ => FAINT,
        };
        c.text(p.x + left + (plate - left - width(&text)) / 2, p.y + 2, &text, 1, ink);
    }
    let room = a.w - 2 * plate - 6;
    for (i, (text, ink)) in [(&s.name, WHITE), (&s.count, AMBER), (&s.hint, DIM)].into_iter().enumerate() {
        c.edged_mid(x, y - 14 + i as i32 * LINE, &cut(text, room), 1, ink);
    }
}

/// Where the plates of a ring stand in `a`: the half widths and heights of the ring they stand on, the width of a plate, and the centre
/// of each, clockwise from the top. A plate is never narrower than `need`, so that its shortest word fits it.
fn ring_plates(a: Area, n: usize, need: i32) -> (i32, i32, i32, i32, Vec<(i32, i32)>) {
    const HIGH: i32 = 11;
    let n = n.max(1);
    let (x, y) = (a.x + a.w / 2, a.y + a.h / 2);
    // The plates take as much of the ring as their neighbours leave them, and no more than a third of its width.
    let wide = a.w * 3 / 10;
    let ry = (a.h - HIGH) / 2;
    let chord = 2.0 * ((a.w - wide) / 2) as f32 * (std::f32::consts::PI / n as f32).sin();
    let plate = (wide as f32).min(chord * 0.92).max(need as f32) as i32;
    let rx = (a.w - plate) / 2;
    let centres = (0..n)
        .map(|i| {
            let (sin, cos) = (i as f32 * std::f32::consts::TAU / n as f32).sin_cos();
            (x + (rx as f32 * sin) as i32, y - (ry as f32 * cos) as i32)
        })
        .collect();
    (plate, rx, ry, HIGH, centres)
}

/// The shortest word a plate may have to hold: every name the fields have, in the words the plates take, and its margin.
fn plate_need() -> i32 {
    ["Next", "Back", "Hazard", "Weapon", "Sail dn", "Anchor", "Look", "Brake", "Right", "Left", "Off", "Out"]
        .iter()
        .map(|w| width(w) + 6)
        .max()
        .unwrap_or(40)
}

/// The fields of a vehicle on plates round the middle, as the weapon wheel has its fields: as many as the vehicle has, each one short
/// name. The middle says what the one pointed at is called, what it is in, and the key for it.
fn draw_ring(c: &mut Canvas, a: Area, s: &RingShown) {
    let (x, y) = (a.x + a.w / 2, a.y + a.h / 2);
    let (plate, rx, ry, high, centres) = ring_plates(a, s.plates.len(), plate_need());
    // A dim round backdrop behind the whole ring, so the plates read over the sky and over the road.
    let (dx, dy) = (rx + plate / 2 + 4, ry + high / 2 + 4);
    for row in (y - dy).max(a.y)..(y + dy).min(a.y + a.h) {
        let t = (row - y) as f32 / dy as f32;
        let half = (dx as f32 * (1.0 - t * t).max(0.0).sqrt()) as i32;
        c.rect(Area::new(x - half, row, 2 * half, 1), SHADE);
    }
    for (i, (plate_of, mid)) in s.plates.iter().zip(centres).enumerate() {
        let p = Area::new(mid.0 - plate / 2, mid.1 - high / 2, plate, high);
        let here = s.at == Some(i);
        // Opaque plates; the one pointed at has an amber edge, a field that is on has an amber bar at its left.
        c.rect(p, DARK);
        c.frame(p, if here { AMBER } else { EDGE });
        if plate_of.lit {
            c.rect(Area::new(p.x, p.y, 2, high), AMBER);
        }
        // The first label that fits the plate: the key with its name when both fit, else the name alone. Every plate is at least as wide
        // as the shortest name, so one always fits.
        let text = plate_of.labels.iter().find(|l| width(l) <= plate - 6).cloned().unwrap_or_default();
        let ink = if here && !s.acting { AMBER } else { WHITE };
        c.text(p.x + (plate - width(&text)) / 2, p.y + 2, &text, 1, ink);
    }
    let room = (a.w - 2 * plate - 6).max(40);
    // The name of the field in the middle, or its short name when the whole one does not fit.
    let name = if width(&s.name) <= room { s.name.as_str() } else { s.name_short.as_str() };
    let told = if s.name.is_empty() { ("Point at what to use", DIM) } else { (name, WHITE) };
    let lines = [told, (s.state.as_str(), AMBER), (s.key.as_str(), DIM)];
    let shown: Vec<(String, Ink)> = lines.into_iter().filter(|(t, _)| !t.is_empty()).map(|(t, ink)| (cut(t, room), ink)).collect();
    // The middle text stands on its own dark panel, like the plates.
    let widest = shown.iter().map(|(t, _)| width(t)).max().unwrap_or(0);
    if !shown.is_empty() {
        c.rect(Area::new(x - widest / 2 - 4, y - 16, widest + 8, shown.len() as i32 * LINE + 4), PANEL);
    }
    for (i, (text, ink)) in shown.iter().enumerate() {
        c.edged_mid(x, y - 14 + i as i32 * LINE, text, 1, *ink);
    }
}

const ARROWS: [[&str; 5]; 4] = [
    ["..#..", ".###.", "#.#.#", "..#..", "..#.."],
    ["..#..", "...#.", "#####", "...#.", "..#.."],
    ["..#..", "..#..", "#.#.#", ".###.", "..#.."],
    ["..#..", ".#...", "#####", ".#...", "..#.."],
];

/// The board of a small game of hand, between its title and its keys.
fn draw_board(c: &mut Canvas, a: Area, t: &TipShown) {
    let hint = wrap(&t.hint, a.w - 7);
    let keys = (hint.len() as i32).min(((a.h - 13 - 16) / LINE).max(0));
    let h = a.h.min(13 + a.w / 2 + keys * LINE);
    c.rect(Area::new(a.x, a.y, a.w, h), PANEL);
    c.rect(Area::new(a.x, a.y, 1, h), AMBER);
    c.text(a.x + 4, a.y + 3, &t.title, 1, AMBER);
    let b = Area::new(a.x + 4, a.y + 13, a.w - 8, h - 14 - keys * LINE);
    let at = |p: [f32; 2]| (b.x + (p[0] * b.w as f32).round() as i32, b.y + (p[1] * b.h as f32).round() as i32);
    for m in &t.board {
        let ink = match m.tone {
            Tone::Faint => FAINT,
            Tone::Plain => WHITE,
            Tone::Warm => AMBER,
            Tone::Good => GREEN,
            Tone::Bad => RED,
        };
        let (x, y) = at(m.at);
        match m.size {
            Some(size) => {
                let (right, foot) = at([m.at[0] + size[0], m.at[1] + size[1]]);
                // Something thin still shows, and nothing leaves the board.
                let (x, y) = (x.clamp(b.x, b.x + b.w - 1), y.clamp(b.y, b.y + b.h - 1));
                let (w, h) = ((right.min(b.x + b.w) - x).max(1), (foot.min(b.y + b.h) - y).max(1));
                c.rect(Area::new(x, y, w, h), ink);
            }
            None => c.stamp(x - 2, y - 2, &ARROWS[m.way as usize % 4], ink),
        }
    }
    for (i, line) in hint.iter().take(keys as usize).enumerate() {
        c.text(a.x + 4, a.y + h - (keys - i as i32) * LINE, line, 1, DIM);
    }
}

fn draw_tip(c: &mut Canvas, a: Area, t: &TipShown) {
    if !t.board.is_empty() {
        return draw_board(c, a, t);
    }
    if t.text.is_empty() {
        return;
    }
    let body = wrap(&t.text, a.w - 7);
    // The lines under the heading. With a hint of its own line, the hint stays on every page; a long text turns a page at a time,
    // each page whole, so nothing is cut off in the middle.
    let full = ((a.h - 13) / LINE).max(1) as usize;
    let own_line = !t.hint.is_empty() && full >= 2;
    let room = if own_line { full - 1 } else { full };
    let pages: Vec<&[String]> = body.chunks(room.max(1)).collect();
    let page = pages.get(t.page % pages.len().max(1)).copied().unwrap_or(&[]);
    let shown = page.len() as i32;
    let h = 13 + (shown + own_line as i32) * LINE;
    c.rect(Area::new(a.x, a.y, a.w, h), PANEL);
    c.rect(Area::new(a.x, a.y, 1, h), AMBER);
    c.text(a.x + 4, a.y + 3, &t.title, 1, AMBER);
    if !own_line && width(&t.title) + width(&t.hint) + 14 <= a.w {
        c.text(a.x + a.w - 3 - width(&t.hint), a.y + 3, &t.hint, 1, DIM);
    }
    for (i, line) in page.iter().enumerate() {
        c.text(a.x + 4, a.y + 13 + i as i32 * LINE, line, 1, WHITE);
    }
    if own_line {
        c.text(a.x + 4, a.y + 13 + shown * LINE, &t.hint, 1, DIM);
    }
}

fn draw_sought(c: &mut Canvas, a: Area, s: &SoughtShown) {
    if let Some((who, key)) = s.call.as_ref().filter(|_| s.signs.is_empty()) {
        return crate::handset::rings(c, a, who, key);
    }
    if s.signs.is_empty() || a.h < 2 * LINE + 4 {
        return;
    }
    let rows = (s.signs.len() as i32).min((a.h - 4) / LINE - 1).max(0);
    let title = if s.known { "Police look for" } else { "They do not know you" };
    let title = cut(title, a.w - 7);
    let signs: Vec<String> = s.signs.iter().take(rows as usize).map(|t| cut(&t.0, a.w - 7)).collect();
    let wide = signs.iter().map(|t| width(t)).fold(width(&title), i32::max) + 7;
    let ink = if s.known { AMBER } else { [96, 214, 104, 255] };
    let a = Area::new(a.x + a.w - wide, a.y, wide, (rows + 1) * LINE + 3);
    c.rect(a, PANEL);
    c.rect(Area::new(a.x + a.w - 1, a.y, 1, a.h), ink);
    c.text(a.x + 3, a.y + 2, &title, 1, ink);
    for (i, (text, sign)) in signs.iter().zip(&s.signs).enumerate() {
        let y = a.y + 2 + (i as i32 + 1) * LINE;
        c.text(a.x + 3, y, text, 1, if sign.1 { WHITE } else { DIM });
        // What fits no longer is struck out.
        if !sign.1 {
            c.rect(Area::new(a.x + 2, y + 4, width(text) + 2, 1), DIM);
        }
    }
}

/// How wide the bar is where there is room, and the words and the prompt beside the aim.
const BAR: i32 = 150;
const BESIDE: i32 = 268;

fn draw_bar(c: &mut Canvas, a: Area, b: &BarShown) {
    let w = a.w.min(BAR);
    let a = Area::new(a.x + (a.w - w) / 2, a.y, w, a.h);
    c.rect(a, PANEL);
    let ink = if b.good { [58, 138, 74, 255] } else { [170, 62, 40, 255] };
    c.rect(Area::new(a.x + 1, a.y + 1, (a.w - 2) * b.fill.min(100) as i32 / 100, a.h - 2), ink);
    c.frame(a, DARK);
    let text = cut(&b.text, a.w - 6);
    c.text(a.x + (a.w - width(&text)) / 2, a.y + 3, &text, 1, WHITE);
}

fn draw_prompt(c: &mut Canvas, a: Area, rows: &[String]) {
    if rows.is_empty() {
        return;
    }
    let w = rows.iter().map(|r| width(r)).max().unwrap_or(0) + 8;
    let x = a.x + (a.w - w) / 2;
    c.rect(Area::new(x, a.y, w, a.h), PANEL);
    for (i, row) in rows.iter().enumerate() {
        c.text(x + 4, a.y + (a.h - 6).min(8) / 2 + i as i32 * LINE, row, 1, WHITE);
    }
}

/// The rows of a hint, in which a key and the word behind its gap (`T  PHONE`, `HOLD Stick up  FASTER`) stay together. None where
/// these two alone are too wide.
fn by_keys(text: &str, wide: i32) -> Option<Vec<String>> {
    let mut pieces: Vec<String> = Vec::new();
    for (i, part) in text.split(" · ").enumerate() {
        if i > 0 {
            pieces.push("·".into());
        }
        // Behind a wide gap comes another key.
        for half in part.split("     ") {
            // No key has more than two words: before a gap there may also be `30 WEST CORAL GATE`.
            let most = if half.starts_with("HOLD ") || half.starts_with("PRESS ") { 3 } else { 2 };
            let mut rest = half;
            if let Some((key, does)) = half.split_once("  ").filter(|(key, _)| key.split(' ').count() <= most) {
                let (word, more) = does.split_once(' ').unwrap_or((does, ""));
                pieces.push(format!("{key} {word}"));
                rest = more;
            }
            pieces.extend(rest.split_whitespace().map(str::to_owned));
        }
    }
    let mut rows: Vec<String> = Vec::new();
    for piece in pieces {
        if width(&piece) > wide {
            return None;
        }
        match rows.last_mut() {
            Some(row) if width(&format!("{row} {piece}")) <= wide => *row = format!("{row} {piece}"),
            _ => rows.push(piece),
        }
    }
    Some(rows)
}

/// At most so many rows; what is left over is cut.
fn rows(text: &str, wide: i32, most: usize) -> Vec<String> {
    let mut rows = wrap(text, wide);
    if rows.len() > most {
        let rest = rows.split_off(most - 1).join(" ");
        rows.push(cut(&rest, wide));
    }
    rows
}

/// The rows of what is said, with the name in front, as many as fit.
fn spoken(a: Area, l: &LineShown) -> Vec<String> {
    if l.text.is_empty() {
        return Vec::new();
    }
    let most = ((a.h - 3) / LINE) as usize;
    let who = if l.who.is_empty() { String::new() } else { format!("{}: ", l.who) };
    rows(&format!("{who}{}", l.text), a.w - 8, most)
}

pub(crate) fn draw_line(c: &mut Canvas, a: Area, l: &LineShown) {
    let lines = spoken(a, l);
    if lines.is_empty() {
        return;
    }
    let w = lines.iter().map(|l| width(l)).max().unwrap_or(0) + 8;
    let h = lines.len() as i32 * LINE + 3;
    let (x, y) = (a.x + (a.w - w) / 2, a.y + a.h - h);
    match c.manner.back {
        0 => {}
        1 => c.rect(Area::new(x, y, w, h), PANEL),
        _ => c.rect(Area::new(x, y, w, h), [PANEL[0], PANEL[1], PANEL[2], 255]),
    }
    for (i, line) in lines.iter().enumerate() {
        let (at, y) = (a.x + (a.w - width(line)) / 2, y + 2 + i as i32 * LINE);
        // With nothing behind them the letters need their own dark edge.
        if c.manner.back == 0 {
            c.edged(at, y, line, 1, WHITE);
        } else {
            c.text(at, y, line, 1, WHITE);
        }
        let name = format!("{}:", l.who);
        if i == 0 && !l.who.is_empty() && line.starts_with(&name) {
            c.text(at, y, &name, 1, AMBER);
        }
    }
}

const ARROW: [&str; 7] = ["...#", "..##", ".###", "####", ".###", "..##", "...#"];
const PUMP: [&str; 7] = ["####...", "#..#.#.", "#..#..#", "####..#", "#####.#", "####.##", "####..."];

fn draw_dash(c: &mut Canvas, a: Area, d: &Dash) {
    // The indicators on both sides of the radio.
    let green = [96, 214, 104, 255];
    let mut arrow = |right: bool| {
        for (j, row) in ARROW.iter().enumerate() {
            for (i, _) in row.bytes().enumerate().filter(|b| b.1 == b'#') {
                let x = if right { a.x + a.w - 2 - i as i32 } else { a.x + 1 + i as i32 };
                c.rect(Area::new(x, a.y + 1 + j as i32, 1, 1), green);
            }
        }
    };
    let top = a.h > 40;
    if top && d.arrows.0 {
        arrow(false);
    }
    if top && d.arrows.1 {
        arrow(true);
    }
    if top && !d.radio.is_empty() {
        let name = cut(&d.radio, a.w - 14);
        c.edged(a.x + (a.w - width(&name)) / 2, a.y + 1, &name, 1, DIM);
    }
    let a = if top { Area::new(a.x, a.y + 11, a.w, a.h - 11) } else { a };
    let speed = d.speed.min(999).to_string();
    c.edged_right(a.x + a.w - 27, a.y + 4, &speed, 2, WHITE);
    c.edged(a.x + a.w - 24, a.y + 1, &d.gear.to_string(), 1, AMBER);
    c.edged(a.x + a.w - 24, a.y + 11, "km/h", 1, DIM);
    // A small pump and what is left in the tank, red when it is time to fill up.
    if let Some(fuel) = d.fuel {
        let ink = if fuel < 15 { RED } else { WHITE };
        for (j, row) in PUMP.iter().enumerate() {
            for (i, _) in row.bytes().enumerate().filter(|b| b.1 == b'#') {
                c.rect(Area::new(a.x + 1 + i as i32, a.y + 20 + j as i32, 1, 1), ink);
            }
        }
        let bar = Area::new(a.x + 10, a.y + 20, a.w - 11, 7);
        c.rect(bar, DARK);
        if fuel > 0 {
            c.rect(Area::new(bar.x + 1, bar.y + 1, ((bar.w - 2) * fuel as i32 / 100).max(1), 5), ink);
        }
        // Marks at each quarter, so that it reads at a glance.
        for i in 1..4 {
            c.rect(Area::new(bar.x + bar.w * i / 4, bar.y + 1, 1, 2), DARK);
        }
    }
    // The boost, a thin blue line under the fuel.
    if let Some(boost) = d.boost {
        c.rect(Area::new(a.x + 10, a.y + 26, a.w - 11, 3), DARK);
        c.rect(Area::new(a.x + 11, a.y + 27, (a.w - 13) * boost as i32 / 100, 1), [92, 190, 255, 255]);
    }
    // The car's shape, once it has a scratch.
    if d.shape < 100 {
        let bar = Area::new(a.x + 1, a.y + a.h - 4, a.w - 2, 3);
        c.rect(bar, DARK);
        let ink = if d.shape < 30 { RED } else { AMBER };
        c.rect(Area::new(bar.x + 1, bar.y + 1, ((bar.w - 2) * d.shape as i32 / 100).max(1), 1), ink);
    }
}

fn draw_flight(c: &mut Canvas, a: Area, f: &FlightShown) {
    let right = a.x + a.w - 2;
    let mut row = |i: i32, name: &str, value: &str, ink: Ink| {
        c.edged(a.x + 2, a.y + 1 + i * LINE, name, 1, DIM);
        c.edged_right(right, a.y + 1 + i * LINE, value, 1, ink);
    };
    if f.word.is_empty() {
        row(0, "HDG", &format!("{:03}", f.heading), WHITE);
    } else {
        row(0, "", f.word, if f.alarm { RED } else { AMBER });
    }
    row(1, "ALT", &format!("{} m", f.height), WHITE);
    let sinks = f.climb < -60 && f.height < 40;
    row(2, "V/S", &format!("{:+.1}", f.climb as f32 / 10.0), if sinks { RED } else { WHITE });
    if let Some(power) = f.power {
        row(3, "PWR", "", WHITE);
        let bar = Area::new(a.x + 1, a.y + a.h - 6, a.w - 2, 4);
        c.rect(bar, DARK);
        c.rect(Area::new(bar.x + 1, bar.y + 1, (power as i32).min(bar.w - 2), 2), AMBER);
    }
}

/// Redraws the parts that differ from `last`; with no `last` it wipes the picture and draws all of them. Returns how many.
pub fn draw(c: &mut Canvas, city: &CityMap, now: &Shown, last: Option<&Shown>) -> usize {
    let p = Places::of(c.width as i32, c.height as i32);
    // The wheel lies over others, and the glass and the gas under all: all is drawn again when one of them comes and goes, and when
    // the player sits down at some dials or gets up. There the words take the place of the tip.
    let under = |s: &Shown| {
        (
            s.wheel.is_some(),
            s.ring.is_some(),
            s.aim.scope,
            s.veil,
            s.dials,
            s.over_the_tip(&p),
            (s.flight.is_some(), s.tip.tall, p.sought_at(s)),
        )
    };
    let last = last.filter(|l| under(l) == under(now) && l.party == now.party);
    if last.is_none() {
        c.wipe(c.whole());
        draw_under(c, c.whole(), now);
    }
    let mut drawn = 0;
    macro_rules! part {
        ($field:ident, $area:expr, |$value:ident| $draw:expr) => {
            part!($field, $area, false, |$value| $draw)
        };
        ($field:ident, $area:expr, $again:expr, |$value:ident| $draw:expr) => {
            if $again || last.is_none_or(|l| l.$field != now.$field) {
                // What a part draws outside its own place would stay there when the part goes.
                c.within = Some($area);
                c.wipe($area);
                draw_under(c, $area, now);
                drawn += 1;
                let $value = &now.$field;
                $draw;
                c.within = None;
            }
        };
    }
    part!(map, p.map, |v| if let Some(v) = v {
        v.draw(c, p.map, city)
    });
    part!(vitals, p.vitals, |v| if let Some(v) = v {
        draw_vitals(c, p.vitals, v)
    });
    part!(stars, p.stars, |v| draw_stars(c, p.stars, v));
    part!(money, p.money, |v| draw_money(c, p.money, v));
    part!(gun, p.gun, |v| draw_gun(c, p.gun, v));
    if let Some(place) = p.sought_at(now) {
        part!(sought, place, |v| draw_sought(c, place, v));
    }
    part!(goal, p.goal, |v| draw_goal(c, p.goal, v));
    part!(notice, p.notice, |v| draw_notice(c, p.notice, v));
    part!(aim, p.aim, |v| draw_aim(c, p.aim, v));
    if !now.over_the_tip(&p) {
        let deep = if now.tip.tall { p.map.y - 2 - p.tip.y } else { 0 };
        let place = Area { h: p.tip.h.max(deep), ..p.tip };
        part!(tip, place, |v| draw_tip(c, place, v));
    }
    // Before the words, which may stand on its place while there is none.
    part!(flight, p.flight, |v| if let Some(v) = v {
        draw_flight(c, p.flight, v)
    });
    if last.is_none_or(|l| (&l.bar, &l.prompt, &l.line) != (&now.bar, &now.prompt, &now.line)) {
        let places = p.words(now);
        // When one makes way for another, all three go from where they were and are drawn again.
        let was = last.map(|l| p.words(l)).filter(|was| *was != places);
        let moved = was.is_some();
        for a in was.into_iter().flatten() {
            c.wipe(a);
            draw_under(c, a, now);
        }
        let [bar, prompt, lines] = places;
        part!(bar, bar, moved, |v| if let Some(v) = v {
            draw_bar(c, bar, v)
        });
        part!(prompt, prompt, moved, |_v| draw_prompt(c, prompt, &p.hint(now)));
        part!(line, lines, moved, |v| draw_line(c, lines, v));
    }
    part!(dash, p.dash, |v| if let Some(v) = v {
        draw_dash(c, p.dash, v)
    });
    if now.wheel.is_some() {
        part!(wheel, p.wheel, |v| if let Some(v) = v {
            draw_wheel(c, p.wheel, v)
        });
    }
    if now.ring.is_some() {
        part!(ring, p.ring, |v| if let Some(v) = v {
            draw_ring(c, p.ring, v)
        });
    }
    drawn
}

/// `$12,345`, with a minus in front of a debt.
pub fn dollars(amount: i64) -> String {
    let figures = amount.unsigned_abs().to_string();
    let mut out = String::from(if amount < 0 { "-$" } else { "$" });
    for (i, c) in figures.chars().enumerate() {
        if i > 0 && (figures.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `1:05`.
pub fn clock(seconds: f32) -> String {
    let s = seconds.max(0.0).ceil() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod ring_tests {
    use super::*;

    #[test]
    fn the_plates_of_a_ring_never_overlap_and_each_holds_its_shortest_word_at_every_picture_size() {
        let need = plate_need();
        for (w, h) in [(320, 180), (480, 270), (640, 360)] {
            let a = Places::of(w, h).ring;
            for n in 1..=14 {
                let (plate, _, _, high, centres) = ring_plates(a, n, need);
                assert!(plate >= need, "{w}x{h} {n} plates: {plate} < {need}");
                for (i, p) in centres.iter().enumerate() {
                    for q in &centres[i + 1..] {
                        let (dx, dy) = ((p.0 - q.0).abs(), (p.1 - q.1).abs());
                        assert!(dx >= plate || dy >= high, "{w}x{h} {n} plates: {p:?} and {q:?} overlap at {plate} wide");
                    }
                }
            }
        }
    }

    #[test]
    fn a_small_picture_gives_the_ring_the_width_under_the_notice() {
        let small = Places::of(320, 180);
        assert!(small.ring.w > small.wheel.w, "{:?} {:?}", small.ring, small.wheel);
        // A larger picture keeps the wheel's place, which the pictures were approved with.
        let big = Places::of(640, 360);
        assert_eq!(big.ring, big.wheel);
    }
}
