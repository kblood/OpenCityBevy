//! The workshop's page: a list of slots, a list of choices for each, and the plates' letters. The choice under the finger is tried
//! on the car at once; it is his after two presses.

use crate::tune::{COLOURS, Choice, LETTERS, PLATE, PLATE_PRICE, SLOTS, Slot, Subject, Tune, colour_index, plate};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Slots,
    Choices(Slot),
    Plate,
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

#[derive(Clone, Debug)]
pub struct Page {
    pub tune: Tune,
    pub paint: u32,
    slots: Vec<Slot>,
    view: View,
    index: usize,
    confirming: bool,
    message: String,
    /// Places in [`LETTERS`].
    letters: [usize; PLATE],
    /// Shown over the slots until he has moved.
    hint: String,
}

impl Page {
    pub fn new(subject: Subject, tune: Tune, paint: u32, hint: impl Into<String>) -> Page {
        let slots = SLOTS.into_iter().filter(|s| s.fits(subject)).collect();
        let (view, letters) = (View::Slots, [0; PLATE]);
        Page { tune, paint, slots, view, index: 0, confirming: false, message: String::new(), letters, hint: hint.into() }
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
        }
    }

    fn count(&self) -> usize {
        1 + match self.view {
            View::Slots => self.slots.len(),
            View::Choices(slot) => slot.choices().len(),
            // The letters and the order.
            View::Plate => PLATE + 1,
        }
    }
    fn fitted(&self, slot: Slot) -> Option<usize> {
        if slot == Slot::Paint { colour_index(self.paint) } else { Some(self.tune.get(slot) as usize) }
    }
    /// What the letters say now.
    pub fn text(&self) -> String {
        let text: String = self.letters.iter().map(|&i| LETTERS.as_bytes()[i] as char).collect();
        plate(&text)
    }
    fn plate_price(&self) -> i64 {
        if self.text().is_empty() { 0 } else { PLATE_PRICE }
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
            View::Plate => {
                let letter = |(i, &l): (usize, &usize)| {
                    let shown = if l == 0 { "gap".to_string() } else { (LETTERS.as_bytes()[l] as char).to_string() };
                    Row { text: format!("Letter {}", i + 1), right: format!("< {shown} >"), greyed: false }
                };
                let price = self.plate_price();
                let text = if price == 0 { "Take the plates off".into() } else { format!("Make \"{}\"", self.text()) };
                let order = Row { text, right: dollars(price), greyed: price > cash };
                self.letters.iter().enumerate().map(letter).chain([order]).collect()
            }
        };
        rows.push(Row { text: if self.view == View::Slots { DONE } else { BACK }.into(), ..Row::default() });
        rows
    }
    /// What is fitted in a slot, in a word or two.
    fn now(&self, slot: Slot) -> String {
        match slot {
            Slot::Plate if self.tune.plate.is_empty() => "None".into(),
            Slot::Plate => self.tune.plate.clone(),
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
            View::Plate if self.index < PLATE => "Left and right change the letter".into(),
            View::Plate => String::new(),
        }
    }

    /// The car as it would be with the choice under the finger, its paint, and the slot that is being tried.
    pub fn trying(&self) -> (Tune, u32, Option<Slot>) {
        let (mut tune, mut paint) = (self.tune.clone(), self.paint);
        match self.view {
            View::Slots => return (tune, paint, None),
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
        };
        let index = self.slots.iter().position(|s| *s == slot).unwrap_or(0);
        self.show(View::Slots, index);
        Did::Back
    }

    pub fn press(&mut self, key: Key, cash: i64) -> Did {
        match key {
            Key::Up | Key::Down => {
                let step = if key == Key::Down { 1 } else { self.count() - 1 };
                self.show(self.view, (self.index + step) % self.count());
                Did::Moved
            }
            Key::Left | Key::Right if self.view == View::Plate && self.index < PLATE => {
                let step = if key == Key::Right { 1 } else { LETTERS.len() - 1 };
                let letter = &mut self.letters[self.index];
                *letter = (*letter + step) % LETTERS.len();
                Did::Moved
            }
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
                if slot == Slot::Plate {
                    let text = if self.tune.plate.is_empty() { BLANK } else { self.tune.plate.as_str() };
                    let mut letters = [0; PLATE];
                    for (to, c) in letters.iter_mut().zip(text.chars()) {
                        *to = LETTERS.find(c).unwrap_or(0);
                    }
                    self.letters = letters;
                    self.show(View::Plate, 0);
                } else {
                    let index = self.fitted(slot).unwrap_or(0);
                    self.show(View::Choices(slot), index);
                }
                return Did::Opened;
            }
            View::Plate if self.index < PLATE => {
                self.show(View::Plate, self.index + 1);
                return Did::Opened;
            }
            View::Plate => (Slot::Plate, self.plate_price(), self.text() == self.tune.plate, "plates"),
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
        self.message = if price > 0 { format!("Fitted · ${price}") } else { "Fitted".into() };
        Did::Fitted { slot, price }
    }
}
