//! The workshop's page: a list of slots, a list of choices for each, and the plates' letters. The choice under the finger is tried
//! on the car at once; it is his after two presses.

use crate::decal::{DRAWINGS, Decal, Design, LENGTH, PLACES, PRICE, SIZES};
use crate::tune::{COLOURS, Choice, NAME, NAME_PRICE, PLATE, PLATE_PRICE, SLOTS, Slot, Subject, Tune, colour_index};
use oc_city::lettering::EditLine;

const _: () = assert!(NAME == LENGTH, "a name is written on the same line as the text of a decal");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Slots,
    Choices(Slot),
    Plate,
    Name,
    Panels,
    Decal(usize),
    Line(usize),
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
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Did {
    Nothing,
    Moved,
    /// Look at the car from further left or right, in radians.
    Turned(f32),
    /// A list opened, or a letter was taken.
    Opened,
    /// Asks "sure?".
    Asked,
    Refused,
    /// It is on the car now: [`Page::tune`] and [`Page::paint`] have it.
    Fitted {
        slot: Slot,
        price: i64,
    },
    Back,
    Shut,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub text: String,
    pub right: String,
    pub greyed: bool,
}

const TURN: f32 = 0.52;
const DONE: &str = "Drive on";
const BACK: &str = "Back";
/// A plate to begin with.
const BLANK: &str = "MINE 01";
/// A name to begin with.
const FIRM: &str = "AND SONS";

#[derive(Clone, Debug)]
pub struct Page {
    pub tune: Tune,
    pub paint: u32,
    slots: Vec<Slot>,
    view: View,
    index: usize,
    confirming: bool,
    message: String,
    letters: EditLine<PLATE>,
    line: EditLine<LENGTH>,
    draft: Decal,
    convertible: bool,
    /// Shown over the slots until he has moved.
    hint: String,
}

fn letter_rows(letters: &[u8], order: Row) -> Vec<Row> {
    let letter = |(i, &l): (usize, &u8)| {
        let shown = if l == b' ' { "gap".to_string() } else { char::from(l).to_string() };
        Row { text: format!("Letter {}", i + 1), right: format!("< {shown} >"), greyed: false }
    };
    letters.iter().enumerate().map(letter).chain([order]).collect()
}
impl Page {
    pub fn new(subject: Subject, tune: Tune, paint: u32, hint: impl Into<String>) -> Page {
        let slots = SLOTS.into_iter().filter(|s| s.fits(subject)).collect();
        let (view, letters) = (View::Slots, EditLine::new(""));
        Page {
            tune,
            paint,
            slots,
            view,
            index: 0,
            confirming: false,
            message: String::new(),
            letters,
            line: EditLine::new(""),
            draft: Decal::default(),
            convertible: subject.convertible,
            hint: hint.into(),
        }
    }

    pub fn view(&self) -> View {
        self.view
    }
    pub fn index(&self) -> usize {
        self.index
    }
    pub fn title(&self) -> &'static str {
        match self.view {
            View::Slots => "Workshop",
            View::Choices(slot) => slot.name(),
            View::Plate => Slot::Plate.name(),
            View::Name => Slot::Name.name(),
            View::Panels => Slot::Decals.name(),
            View::Decal(place) => PLACES[place],
            View::Line(_) => "Decal text",
        }
    }

    fn count(&self) -> usize {
        1 + match self.view {
            View::Slots => self.slots.len(),
            View::Choices(slot) => slot.choices().len(),
            // The letters and the order.
            View::Plate => PLATE + 1,
            View::Panels => PLACES.len(),
            View::Decal(_) => 7,
            View::Line(_) | View::Name => LENGTH + 1,
        }
    }
    fn fitted(&self, slot: Slot) -> Option<usize> {
        if slot == Slot::Paint { colour_index(self.paint) } else { Some(self.tune.get(slot) as usize) }
    }
    /// What the letters say now.
    pub fn text(&self) -> String {
        self.letters.text()
    }
    pub fn writing(&self) -> bool {
        match self.view {
            View::Plate => self.index < PLATE || self.index == PLATE && self.letters.typing && !self.confirming,
            View::Line(_) => self.index <= LENGTH,
            View::Name => self.index < NAME || self.index == NAME && self.line.typing && !self.confirming,
            _ => false,
        }
    }
    pub fn type_in(&mut self, typed: &str) {
        if self.writing() {
            if self.view == View::Plate {
                self.letters.enter(&mut self.index, typed);
            } else {
                self.line.enter(&mut self.index, typed);
            }
            self.message.clear();
        }
    }
    fn plate_price(&self) -> i64 {
        if self.text().is_empty() { 0 } else { PLATE_PRICE }
    }

    fn name_price(&self) -> i64 {
        if self.line.text().is_empty() { 0 } else { NAME_PRICE }
    }

    fn design_rows(&self, place: usize, cash: i64) -> Vec<Row> {
        let d = self.draft;
        let pick = |name: &str, value: &str| Row { text: name.into(), right: format!("< {value} >"), greyed: false };
        let kind = match d.design {
            Design::Number(_) => "Number",
            Design::Drawing(_) => "Drawing",
            Design::Text(_) => "Text",
        };
        let item = if kind == "Text" {
            Row { text: "Edit text".into(), right: d.design.label(), greyed: false }
        } else {
            pick(kind, &d.design.label())
        };
        let positions = if place == 2 { ["Front", "Centre", "Rear"] } else { ["Left", "Centre", "Right"] };
        let fitted = self.tune.decals[place];
        vec![
            pick("Design", kind),
            item,
            pick("Colour", COLOURS[d.colour as usize].0),
            pick("Size", SIZES[d.size as usize]),
            pick("Position", positions[d.shift as usize]),
            Row {
                text: "Apply decal".into(),
                right: if fitted == Some(d) { "Fitted".into() } else { format!("${PRICE}") },
                greyed: !d.valid() || cash < PRICE,
            },
            Row { text: "Remove decal".into(), right: "Free".into(), greyed: fitted.is_none() },
        ]
    }
    pub fn rows(&self, cash: i64) -> Vec<Row> {
        let dollars = |price: i64| if price == 0 { "Free".to_string() } else { format!("${price}") };
        let mut rows: Vec<Row> = match self.view {
            View::Slots => self.slots.iter().map(|s| Row { text: s.name().into(), right: self.now(*s), greyed: false }).collect(),
            View::Choices(slot) => {
                let row = |(i, c): (usize, Choice)| {
                    let on = self.fitted(slot) == Some(i);
                    let right = if on { "Fitted".into() } else { dollars(c.price) };
                    Row { text: c.name.into(), right, greyed: !on && c.price > cash }
                };
                slot.choices().into_iter().enumerate().map(row).collect()
            }
            View::Panels => PLACES
                .iter()
                .enumerate()
                .map(|(i, &name)| {
                    let greyed = i == 1 && self.convertible;
                    let right =
                        if greyed { "Open car".into() } else { self.tune.decals[i].map_or_else(|| "None".into(), |d| d.design.label()) };
                    Row { text: name.into(), right, greyed }
                })
                .collect(),
            View::Decal(place) => self.design_rows(place, cash),
            View::Line(_) => {
                let text = self.line.text();
                let order = Row { text: "Use text".into(), greyed: text.is_empty(), right: text };
                letter_rows(&self.line.letters, order)
            }
            View::Name => {
                let price = self.name_price();
                let text = if price == 0 { "Paint it over".into() } else { format!("Paint \"{}\"", self.line.text()) };
                let order = Row { text, right: dollars(price), greyed: price > cash };
                letter_rows(&self.line.letters, order)
            }
            View::Plate => {
                let price = self.plate_price();
                let text = if price == 0 { "Take the plates off".into() } else { format!("Make \"{}\"", self.text()) };
                let order = Row { text, right: dollars(price), greyed: price > cash };
                letter_rows(&self.letters.letters, order)
            }
        };
        rows.push(Row { text: if self.view == View::Slots { DONE } else { BACK }.into(), ..Row::default() });
        rows
    }
    /// What is fitted in a slot, in a word or two.
    fn now(&self, slot: Slot) -> String {
        match slot {
            Slot::Decals => format!("{} fitted", self.tune.decals.iter().flatten().count()),
            Slot::Plate if self.tune.plate.is_empty() => "None".into(),
            Slot::Plate => self.tune.plate.clone(),
            Slot::Name if self.tune.name.is_empty() => "None".into(),
            Slot::Name => self.tune.name.clone(),
            Slot::Paint => colour_index(self.paint).map_or("Own colour", |i| COLOURS[i].0).into(),
            _ => slot.choices().get(self.tune.get(slot) as usize).map_or(String::new(), |c| c.name.into()),
        }
    }

    pub fn note(&self) -> String {
        if !self.message.is_empty() {
            return self.message.clone();
        }
        match self.view {
            View::Slots if !self.hint.is_empty() => self.hint.clone(),
            View::Slots => self.slots.get(self.index).map_or("Left and right turn the car", |s| s.note()).into(),
            View::Choices(slot) => match slot.choices().get(self.index) {
                Some(_) if slot == Slot::Pattern && self.tune.second == 0 => "Choose a second colour first".into(),
                Some(c) => c.note.into(),
                None => String::new(),
            },
            View::Panels => "One decal per panel, both sides together".into(),
            View::Decal(_) if self.index == 1 && matches!(self.draft.design, Design::Text(_)) => {
                "Select to write up to twelve letters".into()
            }
            View::Decal(_) => format!("Left and right change the design · ${PRICE}"),
            View::Line(_) => format!("Type or use arrows   {}", self.line.text()),
            View::Plate if self.index < PLATE => "Type or use the arrows to change letters".into(),
            View::Name if self.index < NAME => "Type or use the arrows to change letters".into(),
            View::Plate | View::Name => String::new(),
        }
    }

    /// The car as it would be with the choice under the finger, its paint, and the slot that is being tried.
    pub fn trying(&self) -> (Tune, u32, Option<Slot>) {
        let (mut tune, mut paint) = (self.tune.clone(), self.paint);
        match self.view {
            View::Slots | View::Panels => (tune, paint, None),
            View::Line(place) | View::Decal(place) => {
                let mut d = self.draft;
                if matches!(self.view, View::Line(_)) {
                    d.design = Design::Text(self.line.letters);
                }
                if matches!(self.view, View::Line(_)) || self.index < 6 {
                    tune.decals[place] = d.valid().then_some(d);
                } else if self.index == 6 {
                    tune.decals[place] = None;
                }
                (tune, paint, Some(Slot::Decals))
            }
            View::Choices(slot) => {
                if self.index < slot.choices().len() {
                    match slot {
                        Slot::Paint => paint = COLOURS[self.index].1,
                        _ => tune.set(slot, self.index as u8),
                    }
                }
                (tune, paint, Some(slot))
            }
            View::Plate => {
                tune.plate = self.text();
                (tune, paint, Some(Slot::Plate))
            }
            View::Name => {
                tune.name = self.line.text();
                (tune, paint, Some(Slot::Name))
            }
        }
    }

    fn show(&mut self, view: View, index: usize) {
        (self.view, self.index, self.confirming) = (view, index, false);
        self.message.clear();
        self.hint.clear();
    }
    /// The mouse is on another row.
    pub fn point(&mut self, row: usize) -> bool {
        if row == self.index || row >= self.count() {
            return false;
        }
        self.show(self.view, row);
        true
    }
    fn back(&mut self) -> Did {
        let slot = match self.view {
            View::Slots => return Did::Shut,
            View::Choices(slot) => slot,
            View::Plate => Slot::Plate,
            View::Name => Slot::Name,
            View::Panels => Slot::Decals,
            View::Decal(place) => {
                self.show(View::Panels, place);
                return Did::Back;
            }
            View::Line(place) => {
                self.show(View::Decal(place), 1);
                return Did::Back;
            }
        };
        let index = self.slots.iter().position(|s| *s == slot).unwrap_or(0);
        self.show(View::Slots, index);
        Did::Back
    }

    fn change_decal(&mut self, right: bool) -> Did {
        let cycle = |n: u8, count: usize| ((n as usize + if right { 1 } else { count - 1 }) % count) as u8;
        let d = &mut self.draft;
        match self.index {
            0 => {
                let kind = match d.design {
                    Design::Number(_) => 0,
                    Design::Drawing(_) => 1,
                    Design::Text(_) => 2,
                };
                d.design = match cycle(kind, 3) {
                    0 => Design::Number(0),
                    1 => Design::Drawing(0),
                    _ => Design::Text([b' '; LENGTH]),
                };
            }
            1 => match d.design {
                Design::Number(n) => d.design = Design::Number(cycle(n, 100)),
                Design::Drawing(n) => d.design = Design::Drawing(cycle(n, DRAWINGS.len())),
                Design::Text(_) => {}
            },
            2 => d.colour = cycle(d.colour, COLOURS.len()),
            3 => d.size = cycle(d.size, SIZES.len()),
            4 => d.shift = cycle(d.shift, 3),
            _ => {}
        }
        self.message.clear();
        Did::Moved
    }

    pub fn press(&mut self, key: Key, cash: i64) -> Did {
        match key {
            Key::Up | Key::Down => {
                let step = if key == Key::Down { 1 } else { self.count() - 1 };
                self.show(self.view, (self.index + step) % self.count());
                Did::Moved
            }
            Key::Left | Key::Right if self.view == View::Plate && self.index < PLATE => {
                self.letters.step(self.index, key == Key::Right);
                Did::Moved
            }
            Key::Left | Key::Right if matches!(self.view, View::Line(_) | View::Name) && self.index < LENGTH => {
                self.line.step(self.index, key == Key::Right);
                Did::Moved
            }
            Key::Left | Key::Right if matches!(self.view, View::Decal(_)) && self.index < 5 => self.change_decal(key == Key::Right),
            Key::Left => Did::Turned(TURN),
            Key::Right => Did::Turned(-TURN),
            Key::Back if self.confirming => {
                self.show(self.view, self.index);
                Did::Moved
            }
            Key::Back => self.back(),
            Key::Accept if self.index + 1 == self.count() => self.back(),
            Key::Accept => self.accept(cash),
        }
    }

    fn accept(&mut self, cash: i64) -> Did {
        let (slot, price, on, name) = match self.view {
            View::Slots => {
                let slot = self.slots[self.index];
                if slot == Slot::Decals {
                    self.show(View::Panels, 0);
                } else if slot == Slot::Plate {
                    let text = if self.tune.plate.is_empty() { BLANK } else { self.tune.plate.as_str() };
                    self.letters = EditLine::new(text);
                    self.show(View::Plate, 0);
                } else if slot == Slot::Name {
                    self.line = EditLine::new(if self.tune.name.is_empty() { FIRM } else { self.tune.name.as_str() });
                    self.show(View::Name, 0);
                } else {
                    let index = self.fitted(slot).unwrap_or(0);
                    self.show(View::Choices(slot), index);
                }
                return Did::Opened;
            }
            View::Panels => {
                if self.index == 1 && self.convertible {
                    self.message = "There is no roof".into();
                    return Did::Refused;
                }
                self.draft = self.tune.decals[self.index].unwrap_or_default();
                self.show(View::Decal(self.index), 0);
                return Did::Opened;
            }
            View::Line(place) => {
                if self.index < LENGTH {
                    self.show(self.view, if self.line.typing { LENGTH } else { self.index + 1 });
                } else if self.line.text().is_empty() {
                    self.message = "Write something first".into();
                    return Did::Refused;
                } else {
                    self.draft.design = Design::Text(self.line.letters);
                    self.show(View::Decal(place), 1);
                }
                return Did::Opened;
            }
            View::Decal(place) => {
                if self.index == 1 && matches!(self.draft.design, Design::Text(_)) {
                    self.line = EditLine::new(&self.draft.design.label());
                    self.show(View::Line(place), 0);
                    return Did::Opened;
                }
                if self.index < 5 {
                    return self.change_decal(true);
                }
                let fitted = self.tune.decals[place];
                if self.index == 6 {
                    if fitted.is_none() {
                        self.message = "No decal here".into();
                        return Did::Refused;
                    }
                    (Slot::Decals, 0, false, "Decal")
                } else {
                    if !self.draft.valid() {
                        self.message = "Write something first".into();
                        return Did::Refused;
                    }
                    (Slot::Decals, PRICE, Some(self.draft) == fitted, "Decal")
                }
            }
            View::Plate if self.index < PLATE => {
                self.show(View::Plate, if self.letters.typing { PLATE } else { self.index + 1 });
                return Did::Opened;
            }
            View::Plate => (Slot::Plate, self.plate_price(), self.text() == self.tune.plate, "plates"),
            View::Name if self.index < NAME => {
                self.show(View::Name, if self.line.typing { NAME } else { self.index + 1 });
                return Did::Opened;
            }
            View::Name => (Slot::Name, self.name_price(), self.line.text() == self.tune.name, "A name"),
            View::Choices(slot) => {
                let c = slot.choices()[self.index];
                (slot, c.price, self.fitted(slot) == Some(self.index), c.name)
            }
        };
        let no = if on {
            Some("It is on the car already")
        } else if slot == Slot::Pattern && self.tune.second == 0 {
            Some("Choose a second colour first")
        } else {
            (price > cash).then_some("Can't afford")
        };
        if let Some(why) = no {
            (self.confirming, self.message) = (false, why.into());
            return Did::Refused;
        }
        if price > 0 && !self.confirming {
            (self.confirming, self.message) = (true, format!("{name} for ${price}? Press again"));
            return Did::Asked;
        }
        (self.tune, self.paint, _) = self.trying();
        self.confirming = false;
        (self.letters.typing, self.line.typing) = (false, false);
        if let View::Decal(place) = self.view {
            self.show(View::Panels, place);
        }
        self.message = if price > 0 { format!("Fitted · ${price}") } else { "Fitted".into() };
        Did::Fitted { slot, price }
    }
}
