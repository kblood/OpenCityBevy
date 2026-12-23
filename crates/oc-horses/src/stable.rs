//! What the stable knows of the player: the horse they own, the one they rent, their best times. And the keeper's list of offers.

use crate::{
    breed::{NAMES, RESIDENTS},
    course::{COURSE_ENTRY, RACE_ENTRY, RACING, time},
};
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// How long a rented horse stays, in hours of the game.
pub const RENTED: f64 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Own {
    /// Its number in [`RESIDENTS`]: it keeps its box.
    pub slot: usize,
    /// In [`NAMES`]; none until it was given one.
    pub name: Option<usize>,
    /// Where it was left, and how it stands; none in its box.
    pub out: Option<(Vec3, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rent {
    pub slot: usize,
    /// In hours since the first midnight.
    pub until: f64,
}

/// The part of the save.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub own: Option<Own>,
    pub rent: Option<Rent>,
    /// Best times.
    pub race: Option<f32>,
    pub course: Option<f32>,
    /// Races won.
    pub won: u32,
    /// The days on which the full purses were last paid.
    pub race_day: Option<u32>,
    pub course_day: Option<u32>,
}

impl Book {
    /// A save from elsewhere may say anything.
    pub fn sound(mut self) -> Book {
        let horse = |o: &Own| RESIDENTS.get(o.slot).is_some_and(|r| !r.rider);
        self.own = self.own.filter(horse).map(|o| Own {
            name: o.name.filter(|n| *n < NAMES.len()),
            out: o.out.filter(|(at, yaw)| at.is_finite() && yaw.is_finite()),
            ..o
        });
        let own = self.own.map(|o| o.slot);
        self.rent = self.rent.filter(|r| r.until.is_finite() && Some(r.slot) != own && RESIDENTS.get(r.slot).is_some_and(|h| !h.rider));
        self
    }
    /// What a resident is called: its owner may have thought of something else.
    pub fn name(&self, slot: usize) -> &'static str {
        let own = self.own.filter(|o| o.slot == slot).and_then(|o| o.name);
        own.map_or_else(|| RESIDENTS.get(slot).map_or("HORSE", |r| r.name), |n| NAMES[n])
    }
    /// The player may ride it.
    pub fn may(&self, slot: usize) -> bool {
        self.own.is_some_and(|o| o.slot == slot) || self.rent.is_some_and(|r| r.slot == slot)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Main,
    Rent,
    Buy,
    Name,
}

/// What a row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Open(Page),
    Rent(usize),
    GiveBack,
    /// It costs so much, with the old horse in part exchange.
    Buy(usize, i64),
    Name(usize),
    /// Has the horse saddled at the rail.
    Bring(usize),
    Tell(&'static str),
    Close,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub text: String,
    pub right: String,
    pub greyed: bool,
    pub deed: Deed,
    /// What the keeper says of it.
    pub note: &'static str,
}

fn row(text: impl Into<String>, right: impl Into<String>, deed: Deed, note: &'static str) -> Row {
    Row { text: text.into(), right: right.into(), greyed: false, deed, note }
}

fn best(seconds: Option<f32>, price: i64) -> String {
    seconds.map_or_else(|| format!("${price}"), |s| format!("${price} · BEST {}", time(s)))
}

/// What a horse costs now.
pub fn price(book: &Book, slot: usize) -> i64 {
    let full = |s: usize| RESIDENTS[s].build.kind().price;
    full(slot) - book.own.map_or(0, |o| full(o.slot) / 2)
}

/// The rows of a page. `gone` are horses that are not here to be had.
pub fn rows(book: &Book, page: Page, cash: i64, gone: &[bool]) -> Vec<Row> {
    let here = |i: &usize| !RESIDENTS[*i].rider && !gone.get(*i).copied().unwrap_or(false);
    let free = || (0..RESIDENTS.len()).filter(here).filter(|i| !book.may(*i));
    let look = |i: usize| format!("{} · {} {}", book.name(i), RESIDENTS[i].coat.name(), RESIDENTS[i].build.kind().name);
    let mut all = Vec::new();
    match page {
        Page::Main => {
            for slot in [book.own.map(|o| o.slot), book.rent.map(|r| r.slot)].into_iter().flatten() {
                let note = "Saddled, at the rail in the yard. The horse knows the way.";
                all.push(row(format!("BRING ME {}", book.name(slot)), "", Deed::Bring(slot), note));
            }
            if book.rent.is_none() {
                all.push(row("RENT A HORSE", "A DAY", Deed::Open(Page::Rent), "Bring it back in the same number of pieces."));
            } else {
                all.push(row("GIVE BACK THE RENTED HORSE", "", Deed::GiveBack, "No refund. It has all gone on oats."));
            }
            all.push(row("BUY A HORSE", "", Deed::Open(Page::Buy), "One each. I have seen what happens with two."));
            if book.own.is_some() {
                all.push(row("NAME YOUR HORSE", "", Deed::Open(Page::Name), "It will not come to it, but it will come to a whistle."));
            }
            let race = "The start line is on the track, west of the paddock. Two laps, three rivals, seven to twenty.";
            all.push(row("THE RACE", best(book.race, RACE_ENTRY), Deed::Tell(race), race));
            let jumps = "In the arena, behind the white line. Eight fences, in order. Jump just before you think you should.";
            all.push(row("THE JUMPING COURSE", best(book.course, COURSE_ENTRY), Deed::Tell(jumps), jumps));
            let trail = "From the sign behind the paddock, once round and up the hill. The view is free. So is falling off it.";
            all.push(row("THE TRAIL", "FREE", Deed::Tell(trail), trail));
            all.push(row("GOODBYE", "", Deed::Close, "Heels down."));
        }
        Page::Rent => {
            for i in free() {
                let cost = RESIDENTS[i].build.kind().rent;
                let one = row(look(i), format!("${cost}"), Deed::Rent(i), RESIDENTS[i].word);
                all.push(Row { greyed: cost > cash, ..one });
            }
            all.push(row("BACK", "", Deed::Open(Page::Main), ""));
        }
        Page::Buy => {
            for i in (0..RESIDENTS.len()).filter(here).filter(|i| book.own.is_none_or(|o| o.slot != *i)) {
                let cost = price(book, i);
                let right = if cost < 0 { format!("YOU GET ${}", -cost) } else { format!("${cost}") };
                all.push(Row { greyed: cost > cash, ..row(look(i), right, Deed::Buy(i, cost), RESIDENTS[i].word) });
            }
            let note = if book.own.is_some() { "I take the old one back for half." } else { "" };
            all.push(row("BACK", "", Deed::Open(Page::Main), note));
        }
        Page::Name => {
            all.extend(NAMES.iter().enumerate().map(|(i, n)| row(*n, "", Deed::Name(i), "It will be on the bill.")));
            all.push(row("BACK", "", Deed::Open(Page::Main), ""));
        }
    }
    all
}

/// Whether races are ridden now.
pub fn racing(hour: f32, rain: f32) -> bool {
    (RACING[0]..RACING[1]).contains(&hour) && rain < 0.6
}
