//! Fronts: every legal business the player owns, wherever it is, with a till. A front can wash a half of its daily takings a day,
//! and 30 % of what it washes is lost.

use crate::{Event, Laundry, Refusal};
use serde::{Deserialize, Serialize};

/// The most a front can wash in a day, as a share of its daily takings.
pub const WASH_PCT: i64 = 50;
/// The share of the dirty money that the wash takes.
pub const LOSS_PCT: i64 = 30;

/// A business as the economy gives it to us.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Business {
    pub id: String,
    pub name: String,
    /// Where it is, as the player sees it, such as "Port Wren" or "Larkhaven".
    pub place: String,
    /// Its takings on a normal day, in whole dollars.
    pub takings: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Front {
    pub id: String,
    pub name: String,
    pub place: String,
    pub takings: i64,
    /// 0 to 100.
    pub heat: i64,
    /// The warning level last told: 0 under 40, 1 from 40, 2 from 60, 3 from 80, 4 at 100.
    pub level: u8,
    /// Dirty money washed here today.
    pub washed: i64,
    /// Clean money put through the books here and not yet paid out: it goes to the account the next morning (`Event::Paid`).
    #[serde(default)]
    pub till: i64,
    /// A plain car sits outside.
    pub watched: bool,
    /// The warrant, as hours still to wait. `Some(0)` means now. `None` means no warrant.
    pub warrant: Option<u8>,
    /// Closed while this day is before the day stored here. 0 means open.
    pub closed_until: u32,
    /// No warrant while this day is before the day stored here (a detective has been paid).
    pub calm_until: u32,
}

impl Front {
    /// What it may wash today, at most.
    pub fn capacity(&self) -> i64 {
        self.takings.max(0) * WASH_PCT / 100
    }

    pub fn closed(&self, day: u32) -> bool {
        self.closed_until > day
    }

    /// What it may still wash today.
    pub fn room(&self, day: u32) -> i64 {
        if self.closed(day) {
            return 0;
        }
        (self.capacity() - self.washed).max(0)
    }
}

impl Laundry {
    pub fn front(&self, id: &str) -> Option<&Front> {
        self.fronts.iter().find(|f| f.id == id)
    }

    pub fn front_index(&self, id: &str) -> Option<usize> {
        self.fronts.iter().position(|f| f.id == id)
    }

    /// Gives the fronts as the economy has them now. New ones are added, changed ones updated and their heat kept, and a business
    /// that is gone is removed with its routes.
    pub fn set_fronts(&mut self, owned: &[Business]) -> Vec<Event> {
        let mut events = Vec::new();
        let gone: Vec<String> = self.fronts.iter().filter(|f| !owned.iter().any(|b| b.id == f.id)).map(|f| f.id.clone()).collect();
        self.fronts.retain(|f| !gone.contains(&f.id));
        let (lost, kept): (Vec<_>, Vec<_>) = self.routes.drain(..).partition(|r| gone.contains(&r.to));
        self.routes = kept;
        events.extend(lost.into_iter().map(|r| Event::RouteGone { from: r.from, to: r.to }));
        for b in owned {
            match self.fronts.iter_mut().find(|f| f.id == b.id) {
                Some(f) => {
                    f.name = b.name.clone();
                    f.place = b.place.clone();
                    f.takings = b.takings;
                }
                None => self.fronts.push(Front {
                    id: b.id.clone(),
                    name: b.name.clone(),
                    place: b.place.clone(),
                    takings: b.takings,
                    ..Front::default()
                }),
            }
        }
        events
    }

    /// The player puts dirty money from the purse through the books of one of our fronts. Takes what the front can still wash today,
    /// and no more than the purse has. The clean money waits in the front's till and is paid out the next morning (see `pay_tills`).
    pub fn wash_from_purse(&mut self, front: &str, amount: i64) -> Result<Vec<Event>, Refusal> {
        let i = self.front_index(front).ok_or_else(|| Refusal::NoFront(front.into()))?;
        let room = self.fronts[i].room(self.day);
        if self.fronts[i].closed(self.day) {
            return Err(Refusal::Closed(self.fronts[i].name.clone()));
        }
        if room <= 0 {
            return Err(Refusal::Full(self.fronts[i].name.clone()));
        }
        let amount = amount.min(room).min(self.dirty);
        if amount <= 0 {
            return Err(Refusal::NothingToWash);
        }
        self.dirty -= amount;
        let loss = amount * LOSS_PCT / 100;
        let clean = amount - loss;
        let f = &mut self.fronts[i];
        f.washed += amount;
        f.till += clean;
        self.books.washed += amount;
        self.books.loss += loss;
        Ok(vec![Event::Put { front: f.id.clone(), dirty: amount, clean, loss }])
    }

    /// The morning after: every till is paid out, and the clean money is the books' clean money from now on.
    pub(crate) fn pay_tills(&mut self, events: &mut Vec<Event>) {
        for f in &mut self.fronts {
            if f.till > 0 {
                let clean = std::mem::take(&mut f.till);
                self.books.clean += clean;
                events.push(Event::Paid { front: f.id.clone(), clean });
            }
        }
    }

    /// Washes `amount` dirty money at front `i`. The caller has taken it out of the purse or a pool already, and has checked the room.
    pub(crate) fn wash(&mut self, i: usize, amount: i64, events: &mut Vec<Event>) {
        let loss = amount * LOSS_PCT / 100;
        let clean = amount - loss;
        self.fronts[i].washed += amount;
        self.books.washed += amount;
        self.books.loss += loss;
        self.books.clean += clean;
        events.push(Event::Washed { front: self.fronts[i].id.clone(), dirty: amount, clean, loss });
    }
}
