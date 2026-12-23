//! The streets that the groups hold: the corners, what each group thinks of the player, and how ground changes hands.

use crate::{build::Block, dice::Dice, groups::GROUPS, layout::Layout};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The ground round a corner reaches so far; the map shows it.
pub const GROUND: f32 = 58.0;
/// The painted wall: half its length, its height and its thickness.
const WALL: Vec3 = Vec3::new(1.8, 2.3, 0.24);
/// The pavement's height.
const KERB: f32 = 0.16;
/// A hideout that was emptied loosens the corner nearest to it, when it is not further off than this.
const LOOSENS: f32 = 260.0;
/// Two groups quarrel about a corner only when both have one within these metres.
const BORDER: f32 = 650.0;
/// The chance a day that a quiet corner is taken, that its old owner is the one who comes back, and that a held one changes hands.
const TAKEN: f32 = 0.5;
const COMES_BACK: f32 = 0.4;
const CHANGES: f32 = 0.2;

/// Where some of a group stand about, before a wall with their picture on it.
#[derive(Debug)]
pub struct Corner {
    pub id: &'static str,
    pub name: &'static str,
    /// Whose it is when a game begins, in the order of [`GROUPS`].
    pub home: usize,
    /// The foot of the wall, its middle.
    pub wall: Vec2,
    /// Where the picture looks.
    pub yaw: f32,
}

const fn corner(id: &'static str, name: &'static str, home: usize, wall: (f32, f32), degrees: f32) -> Corner {
    Corner { id, name, home, wall: Vec2::new(wall.0, wall.1), yaw: degrees.to_radians() }
}
/// Three of each group, on the streets round its hideouts. All stand on pavement, beside the way that people walk.
pub static CORNERS: [Corner; 9] = [
    corner("lock-up", "Lock-up Corner", 0, (-217.83, 16.0), 180.0),
    corner("sunray", "Sunray Corner", 0, (-288.79, -139.86), 270.0),
    corner("barn", "Car Barn Corner", 0, (-580.28, -313.12), 270.0),
    corner("quay", "Quay Corner", 1, (586.0, 484.0), 0.0),
    corner("crate", "Crate Corner", 1, (585.7, 389.58), 180.0),
    corner("top-deck", "Top Deck Corner", 1, (291.2, 119.79), 0.0),
    corner("depot", "Depot Corner", 2, (140.24, 119.79), 0.0),
    corner("show-home", "Show Home Corner", 2, (18.0, -439.95), 180.0),
    corner("tower", "Tower Corner", 2, (449.93, -16.0), 0.0),
];
/// Where the members stand: metres to the right along the wall, as one sees who looks at it, and out from it.
pub const SPOTS: [Vec2; 4] = [Vec2::new(-0.9, 1.0), Vec2::new(0.6, 1.0), Vec2::new(2.6, 0.7), Vec2::new(-2.6, 0.7)];

impl Corner {
    pub fn find(id: &str) -> Option<usize> {
        CORNERS.iter().position(|c| c.id == id)
    }
    /// So far to the right along the wall, and so far out from it, on the pavement.
    pub fn place(&self, right: f32, out: f32) -> Vec3 {
        let (sin, cos) = self.yaw.sin_cos();
        Vec3::new(self.wall.x + cos * right + sin * out, KERB, self.wall.y - sin * right + cos * out)
    }
    /// Before the wall, in the middle of the ground.
    pub fn at(&self) -> Vec3 {
        self.place(0.0, 2.0)
    }
    /// The bulb over the picture.
    pub fn bulb(&self) -> Vec3 {
        self.place(0.0, 0.7).with_y(KERB + WALL.y + 0.3)
    }

    /// The wall and its lamp. They stay whoever holds the ground.
    pub fn wall_blocks(&self) -> Vec<Block> {
        let block = |out: f32, y: f32, size: Vec3, colour: u32| Block {
            centre: self.place(0.0, out).with_y(KERB + y),
            size,
            yaw: self.yaw,
            colour,
            solid: true,
        };
        let top = WALL.y;
        vec![
            block(0.0, top / 2.0, Vec3::new(WALL.x * 2.0, top, WALL.z), 0x8d8a82),
            block(0.0, top + 0.17, Vec3::new(0.07, 0.34, 0.07), 0x33363a),
            block(0.34, top + 0.37, Vec3::new(0.07, 0.06, 0.75), 0x33363a),
            block(0.7, top + 0.36, Vec3::new(0.5, 0.08, 0.2), 0xf4e8c4),
        ]
    }

    /// The picture of whoever holds it, or a wall painted over.
    pub fn paint(&self, holder: Option<usize>) -> Vec<Block> {
        let look = holder.map_or(&PAINTED_OVER, |h| &MURALS[h]);
        let face = |right: f32, y: f32, size: Vec2, deep: f32, colour: u32| Block {
            centre: self.place(right, WALL.z / 2.0 + deep / 2.0).with_y(KERB + y),
            size: size.extend(deep),
            yaw: self.yaw,
            colour,
            solid: false,
        };
        let mut all = vec![face(0.0, WALL.y / 2.0, Vec2::new(WALL.x * 2.0 - 0.06, WALL.y - 0.08), 0.02, look.ground)];
        let mut dots = [[0u8; WIDE]; HIGH];
        write(&mut dots, look.word);
        for (row, line) in look.picture.iter().enumerate() {
            dots[HIGH - look.picture.len() - 1 + row].copy_from_slice(line.as_bytes());
        }
        for (ink, x, y, w, h) in plates(dots) {
            let colour = match ink {
                b'a' => look.inks[0],
                b'b' => look.inks[1],
                _ => look.letters,
            };
            let right = (x as f32 + w as f32 / 2.0 - WIDE as f32 / 2.0) * DOT;
            let up = WALL.y / 2.0 + (HIGH as f32 / 2.0 - y as f32 - h as f32 / 2.0) * DOT;
            all.push(face(right, up, Vec2::new(w as f32, h as f32) * DOT, 0.04, colour));
        }
        all
    }
}

// ---- the pictures -------------------------------------------------------------------------------------------------------

/// A picture is made of dots of this size, so many wide and high.
const DOT: f32 = 0.108;
const WIDE: usize = 32;
const HIGH: usize = 20;

struct Mural {
    word: &'static str,
    ground: u32,
    letters: u32,
    inks: [u32; 2],
    picture: &'static [&'static str],
}

/// A friendly badge, waves under a moon, and a form with everything ticked.
static MURALS: [Mural; 3] = [
    Mural {
        word: "COURTESY",
        ground: 0xd2bd8e,
        letters: 0x5b4c3c,
        inks: [0xf4efdf, 0x9a5b3c],
        picture: &[
            "......aaaaaaaaaaaaaaaaaaaa......",
            "......aaaaaaaaaaaaaaaaaaaa......",
            "......aaaabbaaaaaaaabbaaaa......",
            "......aaaabbaaaaaaaabbaaaa......",
            "......aaaaaaaaaaaaaaaaaaaa......",
            "......aabbaaaaaaaaaaaabbaa......",
            "......aaabbaaaaaaaaaabbaaa......",
            "......aaaabbbbbbbbbbbbaaaa......",
            "......aaaaaaaaaaaaaaaaaaaa......",
            "......aaaaaaaaaaaaaaaaaaaa......",
        ],
    },
    Mural {
        word: "THE TIDE",
        ground: 0x2c3e5a,
        letters: 0xe2eaee,
        inks: [0x7fb4c8, 0xf2e6b8],
        picture: &[
            ".........................bbbb...",
            "........................bbbbbb..",
            "........................bbbbbb..",
            ".........................bbbb...",
            "....aa........aa........aa......",
            "..aaaaaa....aaaaaa....aaaaaa....",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "................................",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "................................",
        ],
    },
    Mural {
        word: "STEWARDS",
        ground: 0xe8e8e2,
        letters: 0x2f4a38,
        inks: [0x4f8a57, 0xa9b4aa],
        picture: &[
            "...aaa...bbbbbbbbbbbbbbbbbbbb...",
            "...aaa...bbbbbbbbbbbbbbbbbbbb...",
            "...aaa..........................",
            "................................",
            "...aaa...bbbbbbbbbbbbbbb........",
            "...aaa...bbbbbbbbbbbbbbb........",
            "...aaa..........................",
            "................................",
            "...aaa...bbbbbbbbbbbbbbbbbb.....",
            "...aaa...bbbbbbbbbbbbbbbbbb.....",
        ],
    },
];
static PAINTED_OVER: Mural = Mural {
    word: "",
    ground: 0x9b9c95,
    letters: 0,
    inks: [0xa9aaa2, 0x8f9089],
    picture: &[
        "....aaaaaaaaaaaa................",
        "....aaaaaaaaaaaa......bbbbbb....",
        "....aaaaaaaaaaaa......bbbbbb....",
        "......................bbbbbb....",
    ],
};

/// Three dots wide and five high, a row in each three bits.
fn letter(c: char) -> [u8; 5] {
    match c {
        'A' => [2, 5, 7, 5, 5],
        'C' => [7, 4, 4, 4, 7],
        'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7],
        'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7],
        'O' => [7, 5, 5, 5, 7],
        'R' => [6, 5, 6, 5, 5],
        'S' => [7, 4, 7, 1, 7],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'W' => [5, 5, 5, 7, 5],
        'Y' => [5, 5, 7, 2, 2],
        _ => [0; 5],
    }
}
fn write(dots: &mut [[u8; WIDE]; HIGH], word: &str) {
    let left = (WIDE + 1).saturating_sub(word.len() * 4) / 2;
    for (i, c) in word.chars().enumerate() {
        for (row, bits) in letter(c).into_iter().enumerate() {
            for k in (0..3).filter(|k| bits >> (2 - k) & 1 == 1) {
                dots[2 + row][left + i * 4 + k] = b'x';
            }
        }
    }
}
/// The dots as few rectangles: ink, left, top, width and height.
fn plates(mut dots: [[u8; WIDE]; HIGH]) -> Vec<(u8, usize, usize, usize, usize)> {
    let mut all = Vec::new();
    for y in 0..HIGH {
        for x in 0..WIDE {
            let ink = dots[y][x];
            if !ink.is_ascii_alphabetic() {
                continue;
            }
            let wide = dots[y][x..].iter().take_while(|d| **d == ink).count();
            let high = dots[y..].iter().take_while(|row| row[x..x + wide].iter().all(|d| *d == ink)).count();
            dots[y..y + high].iter_mut().for_each(|row| row[x..x + wide].fill(0));
            all.push((ink, x, y, wide, high));
        }
    }
    all
}

// ---- who holds what, and what they think of the player ------------------------------------------------------------------

/// What a group makes of the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Regard {
    /// Fought wherever they see them.
    Enemy,
    /// Told to go.
    Unwelcome,
    Stranger,
    /// May carry what they like.
    Friend,
}

/// What the player did to a group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    Job,
    /// Took a job and did not do it.
    Failed,
    /// Struck down somebody they were fighting.
    Helped,
    Hurt,
    Killed,
    /// A hideout; whether somebody saw it.
    Robbed(bool),
    /// Put somebody else's picture over theirs.
    Painted,
}
impl Deed {
    fn worth(self) -> f32 {
        match self {
            Deed::Job => 12.0,
            Deed::Failed => -4.0,
            Deed::Helped => 6.0,
            Deed::Hurt => -6.0,
            Deed::Killed => -14.0,
            Deed::Robbed(true) => -35.0,
            Deed::Robbed(false) => -8.0,
            Deed::Painted => -12.0,
        }
    }
}

/// A corner that has another holder than before.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub corner: usize,
    pub from: Option<usize>,
    pub to: Option<usize>,
}

/// All that is saved of the streets.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Streets {
    /// From -100 to 100, in the order of [`GROUPS`]; 0 for somebody they do not know.
    pub standing: [f32; 3],
    /// The corners that are not in the hands they began in: the group's id, or nothing while nobody holds it.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub held: BTreeMap<String, String>,
}

impl Streets {
    pub fn holder(&self, corner: usize) -> Option<usize> {
        let c = &CORNERS[corner];
        match self.held.get(c.id) {
            Some(id) => GROUPS.iter().position(|g| g.id == id),
            None => Some(c.home),
        }
    }
    pub fn give(&mut self, corner: usize, to: Option<usize>) -> Change {
        let (c, from) = (&CORNERS[corner], self.holder(corner));
        if to == Some(c.home) {
            self.held.remove(c.id);
        } else {
            self.held.insert(c.id.into(), to.map_or(String::new(), |g| GROUPS[g].id.into()));
        }
        Change { corner, from, to }
    }
    fn many(&self, group: usize) -> usize {
        (0..CORNERS.len()).filter(|i| self.holder(*i) == Some(group)).count()
    }

    pub fn regard(&self, group: usize) -> Regard {
        match self.standing[group] {
            s if s <= -60.0 => Regard::Enemy,
            s if s <= -20.0 => Regard::Unwelcome,
            s if s < 30.0 => Regard::Stranger,
            _ => Regard::Friend,
        }
    }
    /// Gives what they think of the player now, when that is not what they thought before.
    pub fn did(&mut self, group: usize, deed: Deed) -> Option<Regard> {
        let was = self.regard(group);
        self.standing[group] = (self.standing[group] + deed.worth()).clamp(-100.0, 100.0);
        Some(self.regard(group)).filter(|now| *now != was)
    }

    /// Who would like to have this corner: another group than its holder, or than its first owner while nobody holds it, the one that
    /// has ground nearest to it.
    pub fn rival(&self, corner: usize) -> Option<usize> {
        let c = &CORNERS[corner];
        let not = self.holder(corner).unwrap_or(c.home);
        let far = |i: usize| CORNERS[i].wall.distance(c.wall);
        let others = (0..CORNERS.len()).filter(|i| *i != corner && self.holder(*i).is_some_and(|h| h != not) && far(*i) < BORDER);
        others.min_by(|a, b| far(*a).total_cmp(&far(*b))).and_then(|i| self.holder(i))
    }

    /// The last guard of a hideout is down: the group lets go of the corner nearest to it.
    pub fn emptied(&mut self, place: &Layout) -> Option<Change> {
        let far = |i: usize| CORNERS[i].wall.distance(Vec2::new(place.at.x, place.at.z));
        let theirs = (0..CORNERS.len()).filter(|i| self.holder(*i) == Some(place.group.index()) && far(*i) < LOOSENS);
        let i = theirs.min_by(|a, b| far(*a).total_cmp(&far(*b)))?;
        Some(self.give(i, None))
    }

    /// A new day: bad blood fades, and at most one corner changes hands. `kept` are corners that must not change now.
    pub fn morning(&mut self, kept: impl Fn(usize) -> bool, dice: &mut Dice) -> Option<Change> {
        for (s, g) in self.standing.iter_mut().zip(&GROUPS).filter(|(s, _)| **s < 0.0) {
            *s *= 0.5f32.powf(1.0 / g.memory);
        }
        let open: Vec<usize> = (0..CORNERS.len()).filter(|i| !kept(*i)).collect();
        let one = |all: &[usize], dice: &mut Dice| (!all.is_empty()).then(|| all[dice.roll() as usize % all.len()]);
        let quiet: Vec<usize> = open.iter().copied().filter(|i| self.holder(*i).is_none()).collect();
        if let Some(i) = one(&quiet, dice) {
            if dice.unit() >= TAKEN {
                return None;
            }
            let back = dice.unit() < COMES_BACK;
            let to = self.rival(i).filter(|_| !back).unwrap_or(CORNERS[i].home);
            return Some(self.give(i, Some(to)));
        }
        if dice.unit() >= CHANGES {
            return None;
        }
        // Nobody loses the last one without the player.
        let loose = |i: &usize| self.holder(*i).is_some_and(|h| self.many(h) > 1) && self.rival(*i).is_some();
        let held: Vec<usize> = open.iter().copied().filter(loose).collect();
        let i = one(&held, dice)?;
        let to = self.rival(i)?;
        Some(self.give(i, Some(to)))
    }
}

// ---- what they do about the player --------------------------------------------------------------------------------------

/// They speak to somebody who is this near, and forget them this far away.
const SPEAKS: f32 = 13.0;
const FORGETS: f32 = 20.0;
/// Seconds from one word to the next, and from the first to the fight for strangers; enemies have the second.
const WORDS: f64 = 2.6;
const PATIENCE: (f64, f64) = (6.0, 1.6);
/// They fight whoever is this near to the corner, and give up when nobody was there for so many seconds.
const FIGHTS: f32 = 48.0;
const GIVES_UP: f64 = 6.0;
/// So long after the first blow somebody calls friends.
const CALLS: f64 = 3.0;
/// So many come. There is one call in a visit.
pub const FRIENDS: usize = 2;

/// Of the player, as those at a corner see it.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub now: f64,
    /// Metres from the corner.
    pub far: f32,
    pub seen: bool,
    pub armed: bool,
    pub regard: Regard,
    /// Has a spray can at their wall.
    pub paints: bool,
    /// On a mission, or the police are after them: a bad time for a quarrel.
    pub busy: bool,
    pub down: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Weapon,
    Paint,
    Grudge,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Temper {
    #[default]
    Easy,
    Warns {
        since: f64,
        why: Why,
        words: u32,
    },
    Fights {
        since: f64,
        /// When the player was last near.
        near: f64,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    /// The first word, and the ones after it.
    Warned(Why),
    Again(u32),
    Fight,
    /// The player did as they were told.
    Content,
    GaveUp,
    /// Friends are on their way.
    Call,
}

/// How those at a corner feel about the player, as one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mood {
    pub temper: Temper,
    pub called: bool,
}
impl Mood {
    pub fn fights(&self) -> bool {
        matches!(self.temper, Temper::Fights { .. })
    }
    /// The player hurt one of them. True when that begins the fight.
    pub fn struck(&mut self, now: f64) -> bool {
        let new = !self.fights();
        if new {
            self.temper = Temper::Fights { since: now, near: now };
        }
        new
    }
    pub fn think(&mut self, look: &Look) -> Option<Word> {
        let now = look.now;
        let cause = match look.regard {
            _ if look.paints => Some(Why::Paint),
            Regard::Friend => None,
            Regard::Unwelcome | Regard::Enemy => Some(Why::Grudge),
            Regard::Stranger => look.armed.then_some(Why::Weapon),
        };
        match &mut self.temper {
            Temper::Easy => {
                let why = cause.filter(|_| look.seen && look.far < SPEAKS && !look.busy && !look.down)?;
                self.temper = Temper::Warns { since: now, why, words: 1 };
                Some(Word::Warned(why))
            }
            Temper::Warns { since, why, words } => {
                if cause.is_none() || look.far > FORGETS || look.busy || look.down {
                    self.temper = Temper::Easy;
                    return Some(Word::Content);
                }
                let patience = if look.regard == Regard::Enemy { PATIENCE.1 } else { PATIENCE.0 };
                if now >= *since + patience && look.seen {
                    self.temper = Temper::Fights { since: now, near: now };
                    return Some(Word::Fight);
                }
                if now >= *since + WORDS * f64::from(*words) {
                    *words += 1;
                    *why = cause.unwrap_or(*why);
                    return Some(Word::Again(*words - 1));
                }
                None
            }
            Temper::Fights { since, near } => {
                if look.far < FIGHTS && !look.down {
                    *near = now;
                }
                if look.down || now > *near + GIVES_UP {
                    self.temper = Temper::Easy;
                    return Some(Word::GaveUp);
                }
                (now > *since + CALLS && !std::mem::replace(&mut self.called, true)).then_some(Word::Call)
            }
        }
    }
}

// ---- what they say -------------------------------------------------------------------------------------------------------

/// What those at a corner say. The rest is in the group's own [`Lines`](crate::groups::Lines).
#[derive(Debug)]
pub struct Talk {
    /// To each other, and to a friend.
    pub idle: &'static [&'static str],
    pub friend: &'static [&'static str],
    pub weapon: &'static [&'static str],
    pub paint: &'static [&'static str],
    pub grudge: &'static [&'static str],
    pub again: &'static [&'static str],
    pub fight: &'static [&'static str],
    pub content: &'static [&'static str],
    pub call: &'static [&'static str],
    /// To another group that comes to their corner, or whose corner they come to.
    pub rival: &'static [&'static str],
    /// `{}` is the corner the work leads to.
    pub carries: &'static str,
    pub paints: &'static str,
    pub nothing: &'static str,
}
/// In the order of [`GROUPS`].
pub static TALK: [Talk; 3] = [
    Talk {
        idle: &["Smile. Somebody may be looking.", "I wrote them a thank-you note. They cried.", "We are two compliments behind today."],
        friend: &["A pleasure, as always!", "Our favourite customer!"],
        weapon: &["Would you kindly put that away?", "We do not discuss things with that in the room."],
        paint: &["Excuse me. That wall is taken."],
        grudge: &["You are no longer a valued customer. Please go.", "We have your name on a list. The short one."],
        again: &["We are asking nicely. This is nicely.", "The nice part is nearly over."],
        fight: &["Colleagues, the customer is wrong!", "We regret what happens next!"],
        content: &["Thank you for your understanding.", "Do come again. Not today."],
        call: &["Two colleagues to the corner, if it is no trouble!"],
        rival: &["This corner is fully booked.", "With all respect, and there is little: leave."],
        carries: "Would you take this parcel to {}? Do not shake it. Thank you ever so much.",
        paints: "There is an ugly picture at {}. Kindly put ours over it.",
        nothing: "Nothing today, thank you for asking.",
    },
    Talk {
        idle: &["Wind turns at nine.", "Seen the boat? Neither have I.", "Too many gulls. One of them is counting us."],
        friend: &["You again. Good.", "All quiet. Stay if you like."],
        weapon: &["Put it away.", "Not here. Not that."],
        paint: &["Hands off the wall."],
        grudge: &["You took from the harbour. Walk.", "Wrong street."],
        again: &["I said it once.", "Last wave."],
        fight: &["Over the side.", "High water!"],
        content: &["Good. Keep walking.", "Fine."],
        call: &["Two more. Corner. Now."],
        rival: &["This side is ours.", "Ebb, or flood. You choose."],
        carries: "This goes to {}. You carried nothing.",
        paints: "Wrong picture at {}. Fix it.",
        nothing: "Nothing. Go home.",
    },
    Talk {
        idle: &[
            "Is this queue moving? Is this a queue?",
            "I stamped it twice, to be safe.",
            "Loitering is allowed with a permit. We have the permit.",
        ],
        friend: &["Your papers are in order, as ever!", "A model citizen. I shall note it."],
        weapon: &["That item needs form nine. Put it away.", "Weapons are handled on Thursdays only!"],
        paint: &["That wall has a permit! You have not!"],
        grudge: &["Your access to this pavement was withdrawn.", "There is an open case about you. Leave, please."],
        again: &["This is the second reminder.", "Final notice!"],
        fight: &["The deadline has passed!", "Enforcement! Enforcement!"],
        content: &["Compliance noted. Thank you.", "The case is closed for today."],
        call: &["Two additional stewards to this corner, urgently, signed, me!"],
        rival: &["This corner is registered. To us.", "You were sent a letter about this!"],
        carries: "Deliver this file to {}. Do not read it. It is very dull.",
        paints: "The sign at {} is out of date. Replace it with ours.",
        nothing: "No open positions. Ask again later.",
    },
];

/// The name of a group with the word that fits it: the Tide is, the Stewards are.
pub fn verb(group: usize, one: &str, many: &str) -> String {
    let g = &GROUPS[group];
    format!("{} {}", g.name, if g.many { many } else { one })
}
/// What the player reads when a group thinks otherwise of them than before.
pub fn regarded(group: usize, now: Regard, better: bool) -> String {
    let text = match now {
        Regard::Friend => verb(group, "takes you for a friend", "take you for a friend"),
        Regard::Stranger if better => verb(group, "lets you be again", "let you be again"),
        Regard::Stranger => verb(group, "is no friend of yours any more", "are no friends of yours any more"),
        Regard::Unwelcome if better => verb(group, "still wants you off its streets", "still want you off their streets"),
        Regard::Unwelcome => verb(group, "wants you off its streets", "want you off their streets"),
        Regard::Enemy => verb(group, "fights you on sight", "fight you on sight"),
    };
    text.to_uppercase()
}
/// What the player reads when a corner has another holder.
pub fn changed(change: &Change) -> String {
    let name = CORNERS[change.corner].name;
    let text = match change.to {
        Some(g) => verb(g, &format!("holds {name} now"), &format!("hold {name} now")),
        None => format!("{name} is nobody's now"),
    };
    text.to_uppercase()
}
/// The colour of each group on the map, and of ground that nobody holds.
pub const INKS: [u32; 3] = [0xe0b04a, 0x3fa6c8, 0x62b862];
pub const QUIET: u32 = 0x9c9c9c;

// ---- work ---------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// Something to a box at another corner of theirs.
    Carry,
    /// Their picture over a rival's.
    Paint,
}
/// Work for a group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Job {
    pub group: usize,
    pub task: Task,
    /// The corner it leads to.
    pub to: usize,
    pub until: f64,
    pub pays: i64,
}
impl Job {
    /// For the goal on the screen.
    pub fn text(&self) -> String {
        let name = CORNERS[self.to].name;
        match self.task {
            Task::Carry => format!("Bring the parcel to {name}"),
            Task::Paint => format!("Paint over the picture at {name}"),
        }
    }
    /// Where one stands to do it, before the wall.
    pub fn at(&self) -> Vec3 {
        CORNERS[self.to].place(0.0, 0.8)
    }
}

impl Streets {
    /// What there is to do for those who hold a corner.
    pub fn job(&self, from: usize, now: f64, dice: &mut Dice) -> Option<Job> {
        let group = self.holder(from)?;
        let far = |i: usize| CORNERS[i].wall.distance(CORNERS[from].wall);
        let theirs: Vec<usize> = (0..CORNERS.len()).filter(|i| *i != from && self.holder(*i) == Some(group)).collect();
        let others = (0..CORNERS.len()).filter(|i| self.holder(*i).is_some_and(|h| h != group));
        let rival = others.min_by(|a, b| far(*a).total_cmp(&far(*b)));
        let paint = theirs.is_empty() || dice.unit() < 0.35;
        let (task, to) = match rival.filter(|_| paint) {
            Some(i) => (Task::Paint, i),
            None if theirs.is_empty() => return None,
            None => (Task::Carry, theirs[dice.roll() as usize % theirs.len()]),
        };
        // On foot it can be done as well.
        let (metres, base) = (far(to), if task == Task::Paint { 110 } else { 40 });
        let pays = base + (metres / 5.0) as i64 / 10 * 10;
        Some(Job { group, task, to, until: now + 60.0 + f64::from(metres / 2.5), pays })
    }
}
