//! What the player owns and wears, how that is saved, and what it comes to for the eye.

use crate::pieces::{PIECES, Place, Sewn, cap_of, find};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    Short,
    Buzz,
    Shaved,
    Quiff,
    Bob,
    Long,
    Ponytail,
    Bun,
    Afro,
    Mohawk,
    Sidecut,
    Braids,
    Topknot,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beard {
    None,
    Stubble,
    Moustache,
    Goatee,
    Full,
    Long,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    None,
    Bands,
    Waves,
    Checks,
    Vine,
    Full,
}

// The names go into the save; the first of each is what the game begins with.
pub const CUTS: [(&str, Cut); 13] = [
    ("Short", Cut::Short),
    ("Buzz cut", Cut::Buzz),
    ("Shaved", Cut::Shaved),
    ("Quiff", Cut::Quiff),
    ("Bob", Cut::Bob),
    ("Long", Cut::Long),
    ("Ponytail", Cut::Ponytail),
    ("Bun", Cut::Bun),
    ("Afro", Cut::Afro),
    ("Mohawk", Cut::Mohawk),
    ("Sidecut", Cut::Sidecut),
    ("Braids", Cut::Braids),
    ("Topknot", Cut::Topknot),
];
pub const DYES: [(&str, u32); 12] = [
    ("Dark brown", 0x3a2a22),
    ("Black", 0x1d1a1c),
    ("Brown", 0x573a24),
    ("Chestnut", 0x7a5130),
    ("Light brown", 0xa9743a),
    ("Blond", 0xcfa75c),
    ("Grey", 0x8b8a88),
    ("Silver", 0xd6d4cf),
    ("Red", 0x9c3b2e),
    ("Blue", 0x3f6fae),
    ("Pink", 0xc05a8a),
    ("Green", 0x3f9a78),
];
pub const BEARDS: [(&str, Beard); 6] = [
    ("Clean shave", Beard::None),
    ("Stubble", Beard::Stubble),
    ("Moustache", Beard::Moustache),
    ("Goatee", Beard::Goatee),
    ("Full beard", Beard::Full),
    ("Long beard", Beard::Long),
];
pub const INKS: [(&str, Ink); 6] = [
    ("Bare arm", Ink::None),
    ("Bands", Ink::Bands),
    ("Waves", Ink::Waves),
    ("Checks", Ink::Checks),
    ("Vine", Ink::Vine),
    ("Whole sleeve", Ink::Full),
];

/// A piece in one of its colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct On {
    pub piece: usize,
    pub colour: usize,
}
impl On {
    /// Of our own names only.
    pub(crate) fn first(id: &str) -> On {
        On { piece: find(id).unwrap_or(0), colour: 0 }
    }
    fn cloth(self) -> Cloth {
        let p = &PIECES[self.piece];
        let c = &p.colours[self.colour.min(p.colours.len() - 1)];
        Cloth { sewn: p.sewn, main: c.main, second: c.second, striped: p.striped }
    }
}

/// All that can be changed about the player. `cut`, `dye`, `beard` and `arms` count in the lists above.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    worn: [Option<On>; 8],
    pub cut: usize,
    pub dye: usize,
    pub beard: usize,
    pub arms: [usize; 2],
}
impl Default for Style {
    fn default() -> Style {
        let mut worn = [None; 8];
        for (place, id) in [(Place::Top, "tee"), (Place::Jacket, "zip"), (Place::Legs, "jeans"), (Place::Shoes, "trainers")] {
            worn[place as usize] = Some(On::first(id));
        }
        Style { worn, cut: 0, dye: 0, beard: 0, arms: [0; 2] }
    }
}
/// A set is worn instead of these.
const COVERED: [Place; 4] = [Place::Top, Place::Jacket, Place::Legs, Place::Shoes];

impl Style {
    pub fn at(&self, place: Place) -> Option<On> {
        self.worn[place as usize]
    }
    /// There is swimwear or a uniform instead of it.
    pub fn covered(&self, place: Place) -> bool {
        self.at(Place::Set).is_some() && COVERED.contains(&place)
    }
    /// Puts it on, and takes off what it replaces. What was worn before a set is there again after it.
    pub fn wear(&mut self, on: On) {
        let place = PIECES[on.piece].place;
        if COVERED.contains(&place) {
            self.worn[Place::Set as usize] = None;
        }
        self.worn[place as usize] = Some(on);
    }
    pub fn take_off(&mut self, place: Place) {
        if place.may_be_empty() {
            self.worn[place as usize] = None;
        }
    }

    /// What there is to see.
    pub fn shown(&self) -> Shown {
        let cloth = |place| self.at(place).map(On::cloth);
        let plain = |id| On::first(id).cloth();
        let mut hat = cloth(Place::Hat);
        let (mut top, mut over, mut legs, shoes);
        if let Some(on) = self.at(Place::Set) {
            let (p, c) = (&PIECES[on.piece], on.cloth());
            (top, over) = (c, None);
            if c.sewn == Sewn::Coat {
                (top, over) = (Cloth { sewn: Sewn::Tee, main: c.second, ..c }, Some(c));
            }
            legs = Cloth { sewn: p.legs.unwrap_or(Sewn::Trousers), main: c.second, second: c.second, striped: false };
            let id = if c.sewn == Sewn::Swim { "sandals" } else { "work-boots" };
            shoes = if p.id == "deck-hand" { plain("deck-shoes") } else { plain(id) };
            let cap = cap_of(p.id).map(|(sewn, main, second)| Cloth { sewn, main, second, striped: false });
            hat = hat.or(cap);
        } else {
            top = cloth(Place::Top).unwrap_or_else(|| plain("tee"));
            over = cloth(Place::Jacket);
            legs = cloth(Place::Legs).unwrap_or_else(|| plain("jeans"));
            shoes = cloth(Place::Shoes).unwrap_or_else(|| plain("trainers"));
        }
        // A dress is its own skirt.
        match top.sewn {
            Sewn::Dress => legs = Cloth { sewn: Sewn::Skirt, ..top },
            Sewn::LongDress => legs = Cloth { sewn: Sewn::LongSkirt, ..top },
            _ => {}
        }
        // Braces go under a jacket, and there they are not seen.
        if legs.sewn == Sewn::Bib && over.is_some() {
            legs.sewn = Sewn::Trousers;
        }
        let mask = cloth(Place::Mask);
        if mask.is_some_and(|m| m.sewn == Sewn::Knitted) {
            hat = None;
        }
        Shown {
            top,
            over,
            legs,
            shoes,
            hat,
            glasses: cloth(Place::Glasses),
            mask,
            cut: CUTS[self.cut].1,
            hair: DYES[self.dye].1,
            beard: BEARDS[self.beard].1,
            arms: self.arms.map(|i| INKS[i].1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cloth {
    pub sewn: Sewn,
    pub main: u32,
    pub second: u32,
    pub striped: bool,
}

/// The whole player as the eye has them: cloth by cloth, with nothing left to look up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub top: Cloth,
    pub over: Option<Cloth>,
    pub legs: Cloth,
    pub shoes: Cloth,
    pub hat: Option<Cloth>,
    pub glasses: Option<Cloth>,
    pub mask: Option<Cloth>,
    pub cut: Cut,
    pub hair: u32,
    pub beard: Beard,
    /// Left and right.
    pub arms: [Ink; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Closet {
    owned: [bool; PIECES.len()],
    pub style: Style,
}
impl Default for Closet {
    fn default() -> Closet {
        let mut c = Closet { owned: [false; PIECES.len()], style: Style::default() };
        c.style.worn.into_iter().flatten().for_each(|on| c.owned[on.piece] = true);
        c
    }
}

impl Closet {
    pub fn owns(&self, piece: usize) -> bool {
        self.owned[piece]
    }
    /// Whether it is new.
    pub fn gain(&mut self, piece: usize) -> bool {
        !std::mem::replace(&mut self.owned[piece], true)
    }

    /// Names and numbers only: what is owned, what is worn, hair, beard and arms.
    pub fn save(&self) -> Value {
        let own: Vec<&str> = PIECES.iter().zip(self.owned).filter(|(_, o)| *o).map(|(p, _)| p.id).collect();
        let worn: Vec<Value> = self.style.worn.iter().flatten().map(|on| json!([PIECES[on.piece].id, on.colour])).collect();
        let s = &self.style;
        json!({
            "own": own,
            "worn": worn,
            "hair": [CUTS[s.cut].0, DYES[s.dye].0],
            "beard": BEARDS[s.beard].0,
            "arms": s.arms.map(|i| INKS[i].0),
        })
    }

    /// Without a part, or with one that makes no sense, everything is as at the beginning. Unknown pieces are left out.
    pub fn load(part: Option<&Value>) -> Closet {
        let mut c = Closet::default();
        let Some(part) = part else { return c };
        let list = |key: &str| part[key].as_array().map_or(&[][..], Vec::as_slice);
        for piece in list("own").iter().filter_map(|v| find(v.as_str()?)) {
            c.owned[piece] = true;
        }
        if part["worn"].is_array() {
            Place::ALL.into_iter().for_each(|p| c.style.take_off(p));
        }
        let mut on: Vec<On> = Vec::new();
        for v in list("worn") {
            let Some(piece) = v[0].as_str().and_then(find).filter(|p| c.owned[*p]) else { continue };
            let colour = v[1].as_u64().unwrap_or(0) as usize;
            on.push(On { piece, colour: if colour < PIECES[piece].colours.len() { colour } else { 0 } });
        }
        // Sets last, as the other clothes would take them off.
        on.sort_by_key(|on| PIECES[on.piece].place);
        on.into_iter().for_each(|on| c.style.wear(on));
        c.style.cut = named(&CUTS, &part["hair"][0]);
        c.style.dye = named(&DYES, &part["hair"][1]);
        c.style.beard = named(&BEARDS, &part["beard"]);
        c.style.arms = [0, 1].map(|i| named(&INKS, &part["arms"][i]));
        c
    }
}

fn named<T>(list: &[(&str, T)], v: &Value) -> usize {
    list.iter().position(|(name, _)| v.as_str() == Some(name)).unwrap_or(0)
}
