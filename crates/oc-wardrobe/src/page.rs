//! The page in front of the mirror: shelves, then what lies on one. The row that is chosen is tried on at once; that costs nothing.
//! Buying needs two presses, changing into something owned needs one.

use crate::{
    closet::{BEARDS, CUTS, Closet, DYES, INKS, On, Style},
    pieces::{PIECES, Place},
};

pub const CUT: i64 = 15;
pub const DYE: i64 = 20;
pub const SHAVE: i64 = 8;
pub const TATTOO: i64 = 45;
pub const BARE: i64 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    Shop,
    Barber,
    /// At home or at the boot of a car: only what is owned.
    Home,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    Pieces(Place),
    Cut,
    Dye,
    Beard,
    /// 0 left, 1 right.
    Arm(usize),
}
const CHAIR: [Shelf; 5] = [Shelf::Cut, Shelf::Dye, Shelf::Beard, Shelf::Arm(0), Shelf::Arm(1)];

impl Shelf {
    fn name(self) -> &'static str {
        match self {
            Shelf::Pieces(place) => place.name(),
            Shelf::Cut => "Haircut",
            Shelf::Dye => "Hair colour",
            Shelf::Beard => "Beard",
            Shelf::Arm(0) => "Tattoo, left arm",
            Shelf::Arm(_) => "Tattoo, right arm",
        }
    }
    fn on_the_head(self) -> bool {
        matches!(self, Shelf::Cut | Shelf::Dye | Shelf::Beard | Shelf::Pieces(Place::Hat | Place::Glasses | Place::Mask))
    }
}

/// What a row stands for. The numbers count in the lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Nothing(Place),
    Piece(usize),
    Cut(usize),
    Dye(usize),
    Beard(usize),
    Ink(usize, usize),
}
impl Thing {
    pub fn name(self) -> &'static str {
        match self {
            Thing::Nothing(_) => "Nothing",
            Thing::Piece(i) => PIECES[i].name,
            Thing::Cut(i) => CUTS[i].0,
            Thing::Dye(i) => DYES[i].0,
            Thing::Beard(i) => BEARDS[i].0,
            Thing::Ink(_, i) => INKS[i].0,
        }
    }
    /// The player has it on, in whatever colour.
    fn is_on(self, s: &Style) -> bool {
        match self {
            Thing::Nothing(place) => s.at(place).is_none(),
            Thing::Piece(i) => s.at(PIECES[i].place).is_some_and(|on| on.piece == i) && !s.covered(PIECES[i].place),
            Thing::Cut(i) => s.cut == i,
            Thing::Dye(i) => s.dye == i,
            Thing::Beard(i) => s.beard == i,
            Thing::Ink(arm, i) => s.arms[arm] == i,
        }
    }
    /// 0 for what is owned or there already.
    pub fn price(self, closet: &Closet) -> i64 {
        match self {
            Thing::Nothing(_) => 0,
            Thing::Piece(i) if closet.owns(i) => 0,
            Thing::Piece(i) => PIECES[i].price,
            _ if self.is_on(&closet.style) => 0,
            Thing::Cut(_) => CUT,
            Thing::Dye(_) => DYE,
            Thing::Beard(_) => SHAVE,
            Thing::Ink(_, 0) => BARE,
            Thing::Ink(..) => TATTOO,
        }
    }
    fn put_on(self, s: &mut Style, colour: usize) {
        match self {
            Thing::Nothing(place) => s.take_off(place),
            Thing::Piece(piece) => s.wear(On { piece, colour }),
            Thing::Cut(i) => s.cut = i,
            Thing::Dye(i) => s.dye = i,
            Thing::Beard(i) => s.beard = i,
            Thing::Ink(arm, i) => s.arms[arm] = i,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
}

/// What came of a press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Deed {
    pub sound: Option<&'static str>,
    /// Dollars to pay, and what for.
    pub pay: Option<(i64, &'static str)>,
    pub leave: bool,
}
fn sound(name: &'static str) -> Deed {
    Deed { sound: Some(name), ..Deed::default() }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub right: String,
    pub greyed: bool,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub room: Room,
    shelf: Option<Shelf>,
    row: usize,
    /// Of the piece in this row.
    colour: usize,
    asked: bool,
    note: String,
}

impl Page {
    pub fn new(room: Room) -> Page {
        Page { room, shelf: None, row: 0, colour: 0, asked: false, note: String::new() }
    }
    pub fn row(&self) -> usize {
        self.row
    }

    pub fn shelves(&self) -> Vec<Shelf> {
        match self.room {
            Room::Barber => CHAIR.to_vec(),
            Room::Shop | Room::Home => Place::ALL.map(Shelf::Pieces).to_vec(),
        }
    }
    /// What lies on a shelf here.
    pub fn things(&self, shelf: Shelf, closet: &Closet) -> Vec<Thing> {
        match shelf {
            Shelf::Pieces(place) => {
                let here =
                    |i: &usize| PIECES[*i].place == place && if self.room == Room::Shop { PIECES[*i].for_sale() } else { closet.owns(*i) };
                let pieces = (0..PIECES.len()).filter(here).map(Thing::Piece);
                place.may_be_empty().then_some(Thing::Nothing(place)).into_iter().chain(pieces).collect()
            }
            Shelf::Cut => (0..CUTS.len()).map(Thing::Cut).collect(),
            Shelf::Dye => (0..DYES.len()).map(Thing::Dye).collect(),
            Shelf::Beard => (0..BEARDS.len()).map(Thing::Beard).collect(),
            Shelf::Arm(arm) => (0..INKS.len()).map(|i| Thing::Ink(arm, i)).collect(),
        }
    }
    fn empty(&self, shelf: Shelf, closet: &Closet) -> bool {
        self.things(shelf, closet).iter().all(|t| matches!(t, Thing::Nothing(_)))
    }
    /// The thing in the chosen row, unless that is the way back.
    fn thing(&self, closet: &Closet) -> Option<Thing> {
        self.things(self.shelf?, closet).get(self.row).copied()
    }

    /// Chooses a row; the mouse does it with any.
    pub fn choose(&mut self, row: usize, closet: &Closet) {
        self.row = row;
        self.asked = false;
        self.note.clear();
        self.colour = match self.thing(closet) {
            Some(Thing::Piece(i)) => closet.style.at(PIECES[i].place).filter(|on| on.piece == i).map_or(0, |on| on.colour),
            _ => 0,
        };
    }
    fn up(&mut self, closet: &Closet) -> Deed {
        let Some(shelf) = self.shelf.take() else { return Deed { leave: true, ..sound("menu-back") } };
        let row = self.shelves().iter().position(|s| *s == shelf).unwrap_or(0);
        self.choose(row, closet);
        sound("menu-back")
    }
    fn say(&mut self, note: impl Into<String>, name: &'static str) -> Deed {
        self.note = note.into();
        sound(name)
    }

    pub fn press(&mut self, key: Key, closet: &mut Closet, cash: i64) -> Deed {
        let rows = self.shelf.map_or_else(|| self.shelves().len(), |s| self.things(s, closet).len()) + 1;
        match key {
            Key::Up | Key::Down => {
                let row = (self.row + if key == Key::Down { 1 } else { rows - 1 }) % rows;
                self.choose(row, closet);
                sound("menu-move")
            }
            Key::Left | Key::Right => {
                let Some(Thing::Piece(i)) = self.thing(closet) else { return Deed::default() };
                let of = PIECES[i].colours.len();
                if of < 2 {
                    return Deed::default();
                }
                self.colour = (self.colour + if key == Key::Right { 1 } else { of - 1 }) % of;
                // A question that was asked still stands: all colours cost the same.
                if !self.asked {
                    self.note.clear();
                }
                sound("menu-move")
            }
            Key::Back => self.up(closet),
            Key::Accept if self.row + 1 >= rows => self.up(closet),
            Key::Accept => match self.shelf {
                None => {
                    let shelf = self.shelves()[self.row];
                    if self.empty(shelf, closet) {
                        return self.say("Nothing of yours is here yet", "menu-denied");
                    }
                    self.shelf = Some(shelf);
                    let on = self.things(shelf, closet).iter().position(|t| t.is_on(&closet.style)).unwrap_or(0);
                    self.choose(on, closet);
                    sound("menu-choose")
                }
                Some(_) => self.accept(closet, cash),
            },
        }
    }

    fn accept(&mut self, closet: &mut Closet, cash: i64) -> Deed {
        let Some(thing) = self.thing(closet) else { return Deed::default() };
        let price = thing.price(closet);
        let mask = self.room == Room::Shop && matches!(thing, Thing::Piece(i) if PIECES[i].place == Place::Mask);
        if price == 0 {
            if mask {
                return self.say("Not in the shop. Put it on at home or at your car", "menu-denied");
            }
            thing.put_on(&mut closet.style, self.colour);
            return self.say("", "menu-yes");
        }
        if cash < price {
            self.asked = false;
            return self.say("Can't afford", "menu-denied");
        }
        if !self.asked {
            self.asked = true;
            return self.say(format!("{} for ${price}? Press again", thing.name()), "menu-choose");
        }
        self.asked = false;
        if let Thing::Piece(i) = thing {
            closet.gain(i);
        }
        if mask {
            self.note = "Wrapped up. Put it on at home or at your car".into();
        } else {
            thing.put_on(&mut closet.style, self.colour);
            self.note = if matches!(thing, Thing::Piece(_)) { "Yours, in every colour".into() } else { "Done".into() };
        }
        Deed { sound: Some("till"), pay: Some((price, thing.name())), leave: false }
    }

    /// What the mirror shows: the player with the chosen thing on, and whether from near.
    pub fn tried(&self, closet: &Closet) -> (Style, bool) {
        let mut style = closet.style;
        if let Some(thing) = self.thing(closet) {
            thing.put_on(&mut style, self.colour);
        }
        let near = self.shelf.map_or(self.room == Room::Barber, Shelf::on_the_head);
        if near && self.room == Room::Barber {
            style.take_off(Place::Hat);
            style.take_off(Place::Mask);
        }
        // Nobody buys a tattoo under a sleeve.
        if matches!(self.shelf, Some(Shelf::Arm(_))) {
            style.take_off(Place::Set);
            style.take_off(Place::Jacket);
            style.wear(On::first("vest-top"));
        }
        (style, near)
    }

    pub fn title(&self) -> &'static str {
        match (self.shelf, self.room) {
            (Some(shelf), _) => shelf.name(),
            (None, Room::Shop) => "Clothes",
            (None, Room::Barber) => "Hair and tattoos",
            (None, Room::Home) => "Wardrobe",
        }
    }
    pub fn lines(&self, closet: &Closet) -> Vec<Line> {
        let way = |text: &str| Line { text: text.into(), ..Line::default() };
        let Some(shelf) = self.shelf else {
            let line = |s: Shelf| Line { text: s.name().into(), right: self.now(s, closet), greyed: self.empty(s, closet) };
            return self.shelves().into_iter().map(line).chain([way("Leave")]).collect();
        };
        let line = |t: Thing| {
            let right = match t.price(closet) {
                0 if t.is_on(&closet.style) => "On".into(),
                0 if matches!(t, Thing::Piece(_)) && self.room == Room::Shop => "Owned".into(),
                0 => String::new(),
                price => format!("${price}"),
            };
            Line { text: t.name().into(), right, greyed: false }
        };
        self.things(shelf, closet).into_iter().map(line).chain([way("Back")]).collect()
    }
    /// What the player has of a shelf's kind.
    fn now(&self, shelf: Shelf, closet: &Closet) -> String {
        let s = &closet.style;
        match shelf {
            Shelf::Pieces(place) if s.covered(place) => String::new(),
            Shelf::Pieces(place) => s.at(place).map_or(String::new(), |on| PIECES[on.piece].name.into()),
            Shelf::Cut => CUTS[s.cut].0.into(),
            Shelf::Dye => DYES[s.dye].0.into(),
            Shelf::Beard => BEARDS[s.beard].0.into(),
            Shelf::Arm(arm) => INKS[s.arms[arm]].0.into(),
        }
    }
    pub fn note(&self, closet: &Closet) -> String {
        if !self.note.is_empty() {
            return self.note.clone();
        }
        match self.thing(closet) {
            Some(Thing::Piece(i)) if PIECES[i].colours.len() > 1 => {
                let colours = PIECES[i].colours;
                format!("Left, right: {} · {} of {}", colours[self.colour].name, self.colour + 1, colours.len())
            }
            _ => String::new(),
        }
    }
}
