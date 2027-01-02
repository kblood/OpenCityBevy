//! Five criminal places, each the hideout of `assets/hideouts/hideouts.json`. Once taken over, a place makes dirty money every day
//! into a pool. The pool holds at most two days of it; when it is full the place stops, and nothing is lost.

use crate::{Event, Laundry, Refusal, books::BACK_DAYS};
use serde::{Deserialize, Serialize};

/// The pool holds at most this many days of production.
pub const CEILING_DAYS: i64 = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    /// The hideout's id in `hideouts.json`.
    pub id: String,
    pub name: String,
    /// The hideout's group: `courtesy`, `tide` or `stewards`. Tide's rivals take from a run now and then.
    pub group: String,
    /// Dirty money made each day once it is ours.
    pub daily: i64,
    /// Key money, paid from the dirty purse.
    pub key: i64,
    /// Fit-out, paid from clean money.
    pub fit_out: i64,
    pub owned: bool,
    /// Dirty money waiting to be washed.
    pub pool: i64,
    /// A guard is posted: the group does not come back to this place.
    pub guard: bool,
    /// The day the group comes back, when it is not kept out.
    pub back_on: Option<u32>,
}

impl Place {
    pub fn ceiling(&self) -> i64 {
        self.daily * CEILING_DAYS
    }
}

struct Spec {
    id: &'static str,
    name: &'static str,
    group: &'static str,
    daily: i64,
    key: i64,
    fit_out: i64,
}

/// The five places of the plan, section 3.3. Their sum is $3,250 a day.
const SPECS: [Spec; 5] = [
    Spec { id: "lock-ups", name: "The Lock-ups", group: "courtesy", daily: 450, key: 2000, fit_out: 1200 },
    Spec { id: "car-barn", name: "The Car Barn", group: "courtesy", daily: 700, key: 2500, fit_out: 1500 },
    Spec { id: "net-shed", name: "The Net Shed", group: "tide", daily: 900, key: 2500, fit_out: 1500 },
    Spec { id: "top-deck", name: "Low Tide, Top Deck", group: "tide", daily: 650, key: 2500, fit_out: 1500 },
    Spec { id: "show-home", name: "The Show Home", group: "stewards", daily: 550, key: 3000, fit_out: 1200 },
];

/// The places in their order, none of them ours yet.
pub fn catalogue() -> Vec<Place> {
    SPECS
        .iter()
        .map(|s| Place {
            id: s.id.into(),
            name: s.name.into(),
            group: s.group.into(),
            daily: s.daily,
            key: s.key,
            fit_out: s.fit_out,
            owned: false,
            pool: 0,
            guard: false,
            back_on: None,
        })
        .collect()
}

/// What it costs to take a place over, and what it pays for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deal {
    /// Paid from the dirty purse (key money).
    pub dirty: i64,
    /// Paid from clean money (fit-out).
    pub clean: i64,
    pub events: Vec<Event>,
}

impl Laundry {
    pub fn place(&self, id: &str) -> Option<&Place> {
        self.places.iter().find(|p| p.id == id)
    }

    pub fn place_index(&self, id: &str) -> Option<usize> {
        self.places.iter().position(|p| p.id == id)
    }

    /// Dirty money in the purse and in all pools together.
    pub fn dirty_total(&self) -> i64 {
        self.dirty
            + self.places.iter().map(|p| p.pool).sum::<i64>()
            + self.stashes.iter().map(|s| s.pool).sum::<i64>()
            + self.bags.iter().map(|b| b.dirty).sum::<i64>()
    }

    /// Takes a place over after its hideout is cleared (`cleared`, from `oc-hideouts`). Key money comes from the dirty purse, the
    /// fit-out from `clean_available`. Nothing is paid unless both are there.
    pub fn take_over(&mut self, id: &str, cleared: bool, clean_available: i64) -> Result<Deal, Refusal> {
        let i = self.place_index(id).ok_or_else(|| Refusal::NoPlace(id.into()))?;
        let p = &self.places[i];
        if p.owned {
            return Err(Refusal::AlreadyOwned);
        }
        if !cleared {
            return Err(Refusal::NotCleared);
        }
        if self.dirty < p.key {
            return Err(Refusal::NoKeyMoney { need: p.key, have: self.dirty });
        }
        if clean_available < p.fit_out {
            return Err(Refusal::NoFitOut { need: p.fit_out, have: clean_available });
        }
        let (key, fit_out, name, id) = (p.key, p.fit_out, p.name.clone(), p.id.clone());
        self.dirty -= key;
        self.books.spent += key;
        self.places[i].owned = true;
        // Four to eight days, by the day and the place: the dice stay as they were.
        let wait = (self.day + i as u32) % (BACK_DAYS.1 - BACK_DAYS.0 + 1);
        self.places[i].back_on = Some(self.day + BACK_DAYS.0 + wait);
        Ok(Deal { dirty: key, clean: fit_out, events: vec![Event::Owned { place: id, name }] })
    }

    /// Moves the whole pool of one of our places into the purse. No loss: it is still dirty, and still ours to wash.
    pub fn empty_pool(&mut self, id: &str) -> Result<i64, Refusal> {
        let i = self.place_index(id).ok_or_else(|| Refusal::NoPlace(id.into()))?;
        if !self.places[i].owned {
            return Err(Refusal::NotOwned(self.places[i].name.clone()));
        }
        let amount = std::mem::take(&mut self.places[i].pool);
        self.dirty += amount;
        Ok(amount)
    }

    /// One day's production into every place we own, up to the ceiling.
    pub(crate) fn produce(&mut self, events: &mut Vec<Event>) {
        for p in self.places.iter_mut().filter(|p| p.owned) {
            let add = p.daily.min(p.ceiling() - p.pool).max(0);
            p.pool += add;
            self.books.made += add;
            events.push(Event::Produced { place: p.id.clone(), amount: add, full: p.pool >= p.ceiling() });
        }
    }
}
