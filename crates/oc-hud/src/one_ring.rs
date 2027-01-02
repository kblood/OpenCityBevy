//! The one ring (F6): Tab, the pad's ring button, and the mouse wheel's key open it everywhere. What it shows is what systems offered in
//! `oc_contract::RingOffers` (see `docs/RING.md`); this module is the state of it and the picture of it, with no game in it.
//!
//! Selection is one of three things, and the last one to move wins: the pointer (the mouse, or the right stick, as the weapon wheel
//! has always done), the arrow keys or WASD (or the left stick) stepping round the plates, or the pointer held still on a plate.
//! A plate is taken by a click, Enter, or the pad's south button. Right mouse, Esc or the middle button goes back: out of a group,
//! and out of the ring at the top. A ring with more than `PAGE` plates shows `PAGE - 1` of them and a "More" plate, so every entry
//! is reachable by the stick and by the keys.

use crate::{
    ring::pointed,
    view::{RingPlate, RingShown},
};
use glam::Vec2;
use oc_contract::{Chose, Entry, RingOffers, ring::TOP};

/// Most plates on one page of the ring, the "More" plate included.
pub const PAGE: usize = 8;
/// The key of the plate that turns to the next page.
pub const MORE: &str = "ring:more";

/// What one frame gives the ring. Edges are true for one frame only.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    /// The look of this frame: the mouse, or the right stick.
    pub look: Vec2,
    /// Steps round the plates: +1 to the next (clockwise), -1 to the previous, from the arrows, WASD or the left stick.
    pub step: i32,
    /// Take the plate pointed at.
    pub act: bool,
    /// Go back: out of a group, or out of the ring.
    pub back: bool,
}

/// What the ring did this frame, for the system that owns the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    /// A group was opened; the plates are now its entries.
    Opened(String),
    /// A leaf was taken: the system that offered the key acts on it.
    Chose(Chose),
    /// Back out of a group.
    Back,
    /// Back at the top: the ring is closed.
    Closed,
}

/// The state of the ring from one frame to the next.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OneRing {
    pub open: bool,
    /// The groups opened, outermost first. Empty: the top ring.
    pub path: Vec<String>,
    /// Where the pointer is, in a disc of radius 1.
    pub way: Vec2,
    /// The plate chosen by the pointer or the steps.
    pub at: Option<usize>,
    /// Which page of a long ring is shown.
    pub page: usize,
}

/// The plates of the ring now: the entries to show, in order, and the page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plates {
    pub items: Vec<Entry>,
    pub page: usize,
    pub pages: usize,
    /// Whether the last plate is the "More" plate.
    pub more: bool,
}

impl Plates {
    /// Builds the plates of the place at the end of `path` (the top ring when `path` is empty), on `page`.
    pub fn of(offers: &RingOffers, path: &[String], page: usize) -> Plates {
        let place = path.last().map_or(TOP, String::as_str);
        let all: Vec<Entry> = offers.in_place(place).cloned().collect();
        if all.len() <= PAGE {
            return Plates { items: all, page: 0, pages: 1, more: false };
        }
        let per = PAGE - 1;
        let pages = all.len().div_ceil(per);
        let page = page.min(pages - 1);
        let mut items: Vec<Entry> = all[page * per..((page + 1) * per).min(all.len())].to_vec();
        items.push(Entry::top(MORE, "More"));
        Plates { items, page, pages, more: true }
    }

    /// The plate with this key, as `(index)`.
    pub fn index_of(&self, key: &str) -> Option<usize> {
        self.items.iter().position(|e| e.key == key)
    }
}

impl OneRing {
    /// Opens the ring at the top, with nothing pointed at.
    pub fn open(&mut self) {
        *self = OneRing { open: true, ..OneRing::default() };
    }

    pub fn close(&mut self) {
        *self = OneRing::default();
    }

    /// One frame: moves the selection, and says what the player chose or opened. `offers` is what the ring is built from this frame.
    pub fn step(&mut self, input: Input, offers: &RingOffers) -> Outcome {
        if !self.open {
            return Outcome::Nothing;
        }
        let plates = Plates::of(offers, &self.path, self.page);
        let n = plates.items.len();
        if n == 0 {
            // A group with nothing in it is not shown, and neither is an empty top ring: only Back is left.
            return self.back();
        }
        if input.look != Vec2::ZERO {
            self.way = (self.way + input.look * 4.0).clamp_length_max(1.0);
            self.at = pointed(self.way, n);
        } else if input.step != 0 {
            // Nothing pointed at yet: the first step one way lands on the first plate, the other way on the last.
            let from = match self.at {
                Some(i) => i as i32,
                None if input.step > 0 => -1,
                None => 0,
            };
            self.at = Some((from + input.step).rem_euclid(n as i32) as usize);
        }
        if input.back {
            return self.back();
        }
        if input.act {
            let Some(at) = self.at.filter(|i| *i < n) else { return Outcome::Nothing };
            let entry = plates.items[at].clone();
            if entry.key == MORE {
                self.page = (plates.page + 1) % plates.pages;
                self.at = None;
                return Outcome::Nothing;
            }
            if entry.opens {
                self.path.push(entry.key.clone());
                self.at = None;
                self.page = 0;
                self.way = Vec2::ZERO;
                return Outcome::Opened(entry.key);
            }
            return match oc_contract::ring::choose(offers, &entry.key) {
                Some(chose) => {
                    // A choice closes the ring: what it does is done by the system that offered it.
                    self.close();
                    Outcome::Chose(chose)
                }
                None => Outcome::Nothing,
            };
        }
        Outcome::Nothing
    }

    fn back(&mut self) -> Outcome {
        if self.path.pop().is_some() {
            self.at = None;
            self.page = 0;
            self.way = Vec2::ZERO;
            Outcome::Back
        } else {
            self.close();
            Outcome::Closed
        }
    }
}

/// The vehicle's fields of the old ring, whose keys the one ring offers as `car:<id>`.
pub const VEHICLE_IDS: [&str; 13] = [
    "radio",
    "last-radio",
    "lights",
    "signal-left",
    "signal-right",
    "hazards",
    "horn",
    "handbrake",
    "boost",
    "car-look-behind",
    "camera",
    "car-weapon",
    "enter",
];

/// The doing a key of the ring acts through, as the key itself would press it: `car:<field>`, `radio:next`, `radio:back`, `phone`.
/// `None` for what the ring does not press (a weapon is drawn by its own system).
pub fn doing_of(key: &str) -> Option<&'static str> {
    match key {
        "phone" => Some("phone"),
        "radio:next" => Some("radio"),
        "radio:back" => Some("last-radio"),
        _ => {
            let id = key.strip_prefix("car:")?;
            VEHICLE_IDS.iter().copied().find(|v| *v == id)
        }
    }
}

/// The ring as the HUD draws it: the plates of the page, the one pointed at, the middle text (the pointed entry's name, its state,
/// and its key), greyed plates for entries that cannot be used now, and lit ones for what is on.
///
/// `key_of` gives the key that is bound to a doing, as the plate shows it beside its word (empty when there is none).
pub fn picture(offers: &RingOffers, ring: &OneRing, key_of: impl Fn(&str) -> String) -> RingShown {
    let plates = Plates::of(offers, &ring.path, ring.page);
    let plate_of = |e: &Entry| {
        let key = if e.key == MORE { String::new() } else { key_of(&e.key) };
        let mut labels = Vec::new();
        if !key.is_empty() {
            labels.push(format!("{key} {}", e.label));
        }
        labels.push(e.label.clone());
        RingPlate { labels, lit: e.lit, off: !e.enabled }
    };
    let at = ring.at.filter(|i| *i < plates.items.len());
    let (name, state, key) = match at.map(|i| &plates.items[i]) {
        Some(e) if e.opens => {
            let count = offers.in_place(&e.key).count();
            (e.label.clone(), format!("{count} in here"), String::new())
        }
        Some(e) => (e.label.clone(), e.state.clone(), key_of(&e.key)),
        None => Default::default(),
    };
    RingShown { plates: plates.items.iter().map(plate_of).collect(), at, name_short: name.clone(), name, state, key, acting: false }
}

/// How long the pad's button for the next weapon is held before it opens the ring (F6). Let go sooner, it is a press of the weapon as it
/// was. The button does not open the ring again while it is still held: that is one hold, and the ring stays open until Back.
pub const HOLD: f32 = 0.3;

/// What the pad's weapon button did this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Nothing is held.
    Nothing,
    /// Held, but not long enough yet: its press is kept out of the keys until it is let go or the hold is long.
    Pending,
    /// Held long enough: the ring opens.
    Opens,
    /// Let go before the hold was long: the press of the weapon goes through after all.
    Press,
}

/// The hold of the pad's weapon button, one per frame of the input.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadHold {
    held: f32,
    /// The ring was opened by this hold: until it is let go, the button does nothing more.
    opened: bool,
}

impl PadHold {
    /// Moves the hold by one frame: `down` is whether the button is held now, `dt` the time of the frame.
    pub fn step(&mut self, down: bool, dt: f32) -> Hold {
        if down {
            if self.opened {
                return Hold::Nothing;
            }
            self.held += dt;
            if self.held >= HOLD {
                (self.held, self.opened) = (0.0, true);
                return Hold::Opens;
            }
            return Hold::Pending;
        }
        let was = self.held > 0.0;
        (self.held, self.opened) = (0.0, false);
        if was { Hold::Press } else { Hold::Nothing }
    }
}

#[cfg(test)]
mod hold_tests {
    use super::*;

    #[test]
    fn a_short_press_of_the_pad_button_is_the_weapon_and_a_long_hold_opens_the_ring_once() {
        let mut h = PadHold::default();
        assert_eq!(h.step(true, 0.1), Hold::Pending);
        assert_eq!(h.step(false, 0.1), Hold::Press);
        assert_eq!(h.step(false, 0.1), Hold::Nothing);
        let mut opened = 0;
        for _ in 0..60 {
            if h.step(true, 1.0 / 60.0) == Hold::Opens {
                opened += 1;
            }
        }
        assert_eq!(opened, 1, "held for a second: the ring opens once");
        assert_eq!(h.step(false, 0.1), Hold::Nothing, "let go after it opened: nothing is pressed");
    }

    #[test]
    fn the_hold_opens_after_the_hold_time_and_not_before() {
        let mut h = PadHold::default();
        assert_eq!(h.step(true, 0.2), Hold::Pending);
        assert_eq!(h.step(true, 0.2), Hold::Opens);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_contract::ring::{GROUP_FOOD, GROUP_GUNS, PHONE};

    fn offers() -> RingOffers {
        let mut o = RingOffers::default();
        o.offer(Entry::within(GROUP_GUNS, "weapon:pistol", "Pistol").state("12 rounds"));
        o.offer(Entry::within(GROUP_GUNS, "weapon:rifle", "Rifle"));
        o.offer(Entry::within(GROUP_FOOD, "food:sandwich", "Sandwich"));
        o.offer(Entry::top(PHONE, "Phone"));
        o.tidy();
        o
    }

    fn many(n: usize) -> RingOffers {
        let mut o = RingOffers::default();
        for i in 0..n {
            o.offer(Entry::top(format!("car:{i}"), format!("Control {i}")));
        }
        o
    }

    fn act() -> Input {
        Input { act: true, ..Input::default() }
    }

    #[test]
    fn a_group_opens_then_a_leaf_is_chosen_then_back_climbs_out() {
        let o = offers();
        let mut r = OneRing::default();
        r.open();
        let guns = o.find(GROUP_GUNS).map(|e| e.key.clone()).expect("group");
        let at = Plates::of(&o, &[], 0).index_of(&guns).expect("plate");
        r.at = Some(at);
        assert_eq!(r.step(act(), &o), Outcome::Opened(GROUP_GUNS.into()));
        let inside = Plates::of(&o, &r.path, 0);
        assert_eq!(inside.items.len(), 2);
        r.at = inside.index_of("weapon:rifle");
        assert!(matches!(r.step(act(), &o), Outcome::Chose(c) if c.key == "weapon:rifle"));
        assert!(!r.open, "a choice closes the ring");
        assert_eq!(r.step(Input { back: true, ..Input::default() }, &o), Outcome::Nothing);
    }

    #[test]
    fn back_climbs_out_of_a_group_and_then_closes_the_ring() {
        let o = offers();
        let mut r = OneRing::default();
        r.open();
        r.at = Plates::of(&o, &[], 0).index_of(GROUP_FOOD);
        assert_eq!(r.step(act(), &o), Outcome::Opened(GROUP_FOOD.into()));
        assert_eq!(r.step(Input { back: true, ..Input::default() }, &o), Outcome::Back);
        assert!(r.path.is_empty() && r.open);
        assert_eq!(r.step(Input { back: true, ..Input::default() }, &o), Outcome::Closed);
    }

    #[test]
    fn a_disabled_leaf_is_not_chosen() {
        let mut o = RingOffers::default();
        o.offer(Entry::top("phone", "Phone").disabled());
        let mut r = OneRing::default();
        r.open();
        r.at = Some(0);
        assert_eq!(r.step(act(), &o), Outcome::Nothing);
    }

    #[test]
    fn the_keys_step_round_and_wrap() {
        let o = offers();
        let mut r = OneRing::default();
        r.open();
        let n = Plates::of(&o, &[], 0).items.len();
        assert_eq!(r.step(Input { step: 1, ..Input::default() }, &o), Outcome::Nothing);
        assert_eq!(r.at, Some(0));
        r.step(Input { step: -1, ..Input::default() }, &o);
        assert_eq!(r.at, Some(n - 1));
    }

    #[test]
    fn the_pointer_picks_the_plate_it_points_at() {
        let o = offers();
        let mut r = OneRing::default();
        r.open();
        // Straight up is the top plate (index 0); a full turn of the pointer covers every plate, so the top is reached by a stick.
        r.step(Input { look: Vec2::new(0.0, 1.0), ..Input::default() }, &o);
        assert_eq!(r.at, pointed(r.way, Plates::of(&o, &[], 0).items.len()));
        assert!(r.at.is_some());
    }

    #[test]
    fn a_long_ring_pages_and_every_entry_is_reachable() {
        let o = many(20);
        let mut seen = std::collections::BTreeSet::new();
        let mut r = OneRing::default();
        r.open();
        for _ in 0..10 {
            let p = Plates::of(&o, &[], r.page);
            assert!(p.items.len() <= PAGE, "never more than a page of plates");
            for e in &p.items {
                if e.key != MORE {
                    seen.insert(e.key.clone());
                }
            }
            r.at = p.index_of(MORE);
            r.step(act(), &o);
        }
        assert_eq!(seen.len(), 20, "every control is on some page");
    }

    #[test]
    fn a_ring_with_nothing_on_it_closes_on_back() {
        let o = RingOffers::default();
        let mut r = OneRing::default();
        r.open();
        assert_eq!(r.step(Input::default(), &o), Outcome::Closed);
    }

    #[test]
    fn a_key_acts_through_the_doing_it_stands_for() {
        assert_eq!(doing_of("car:lights"), Some("lights"));
        assert_eq!(doing_of("car:signal-left"), Some("signal-left"));
        assert_eq!(doing_of("radio:next"), Some("radio"));
        assert_eq!(doing_of("radio:back"), Some("last-radio"));
        assert_eq!(doing_of("phone"), Some("phone"));
        assert_eq!(doing_of("car:unknown"), None);
        assert_eq!(doing_of("weapon:pistol"), None);
    }

    #[test]
    fn the_picture_greys_and_lights_what_it_should() {
        let mut o = RingOffers::default();
        o.offer(Entry::top("car:lights", "Lights").lit(true));
        o.offer(Entry::top("car:horn", "Horn").disabled());
        let mut r = OneRing::default();
        r.open();
        r.at = Some(0);
        let shown = picture(&o, &r, |k| if k == "car:lights" { "L".into() } else { String::new() });
        assert!(shown.plates[0].lit && !shown.plates[0].off);
        assert!(shown.plates[1].off);
        assert_eq!(shown.plates[0].labels, ["L Lights", "Lights"]);
        assert_eq!(shown.name, "Lights");
        assert_eq!(shown.key, "L");
    }
}
