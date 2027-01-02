//! Stashes and the bookkeeper. A home the player owns can keep dirty money: a stash is a pool like a criminal place's. The player
//! puts money into it from the purse and takes it out again. Once a bookkeeper is hired, each morning it plans a route from every
//! pool that has money in it and no route yet, to the front with the most room and the least heat, and it stops a front that has
//! reached its highest heat. The day book says, per day, what went in, what was washed, what was lost, what the wages cost and what
//! reached the account.

use crate::couriers::{RUN_HOURS, Route};
use crate::{Event, Laundry, Refusal};
use serde::{Deserialize, Serialize};

/// A stash holds at most this much dirty money.
pub const STASH_CAPACITY: i64 = 3000;
/// The bookkeeper's wage a day, paid in clean money while hired. The courier each of its routes needs is paid on top.
pub const BOOK_WAGE: i64 = 120;
/// The lowest and highest wage a bookkeeper will be hired for.
pub const BOOK_MIN_WAGE: i64 = 60;
pub const BOOK_MAX_WAGE: i64 = 400;
/// The highest heat a bookkeeper may be set to. A front at this heat is stopped.
pub const BOOK_HEAT: i64 = 60;
/// The lowest heat a bookkeeper may be set to.
pub const BOOK_MIN_HEAT: i64 = 20;
/// The extra heat each route the bookkeeper drives adds each day, over the player's own route: it does not watch for patrols.
pub const BOOK_EXTRA_HEAT: i64 = 1;

/// The one kind of owner there is so far: the local player. Every stash, purse and bag names its owner, so that co-op can give
/// each one to a player later (COOP.md point 5) without changing the saves.
pub const PLAYER: &str = "player";
/// What an old save without an owner means.
pub fn player() -> String {
    PLAYER.into()
}

/// A home or garage the player owns, with the dirty money kept there.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stash {
    /// The home's id, as the economy names it.
    pub id: String,
    pub name: String,
    /// Dirty money kept here.
    pub pool: i64,
    /// The player who owns it. An old save has none: it is the local player's.
    #[serde(default = "player")]
    pub owner: String,
}

/// The bookkeeper: hired for a wage, and set to a highest heat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bookkeeper {
    /// The day hired. Its first routes are planned the day after.
    pub hired: u32,
    /// The wage a day, clean money.
    pub wage: i64,
    /// The highest heat a front may reach before the bookkeeper stops it.
    pub max_heat: i64,
    /// Whether it plans at all. Switched off, it is still paid while hired.
    pub on: bool,
}

impl Default for Bookkeeper {
    fn default() -> Self {
        Bookkeeper { hired: 0, wage: BOOK_WAGE, max_heat: BOOK_HEAT, on: true }
    }
}

/// What happened in one game day, for the day book on the phone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DayBook {
    pub day: u32,
    /// Dirty money sent on routes this day (by a courier or the player).
    pub sent: i64,
    /// Dirty money washed this day.
    pub washed: i64,
    /// What the washes lost this day: 30 %.
    pub loss: i64,
    /// Wages paid this morning, clean money.
    pub wages: i64,
    /// Clean money that reached the account this morning, from the tills.
    pub account: i64,
}

/// A pool a route can start from: a criminal place or a stash.
pub(crate) struct Source {
    pub pool: i64,
    pub tide: bool,
    pub owned: bool,
    pub name: String,
}

impl Laundry {
    pub fn stash(&self, id: &str) -> Option<&Stash> {
        self.stashes.iter().find(|s| s.id == id)
    }

    fn stash_index(&self, id: &str) -> Option<usize> {
        self.stashes.iter().position(|s| s.id == id)
    }

    /// A home the player owns can keep dirty money from now on. Returns whether a stash was made (not when it exists already).
    pub fn open_stash(&mut self, id: &str, name: &str) -> bool {
        if self.stash_index(id).is_some() {
            return false;
        }
        self.stashes.push(Stash { id: id.into(), name: name.into(), pool: 0, owner: PLAYER.into() });
        true
    }

    /// Whether a stash is its owner's: money goes in and out only from the purse of the same owner.
    fn owned_by_purse(&self, s: usize) -> Result<(), Refusal> {
        if self.stashes[s].owner == self.purse_owner { Ok(()) } else { Err(Refusal::NotYours(self.stashes[s].name.clone())) }
    }

    /// Puts dirty money from the purse into a stash, as much as `amount` and the stash's room allow. Returns how much went in.
    pub fn deposit(&mut self, id: &str, amount: i64) -> Result<i64, Refusal> {
        let s = self.stash_index(id).ok_or_else(|| Refusal::NoPlace(id.into()))?;
        self.owned_by_purse(s)?;
        let room = STASH_CAPACITY - self.stashes[s].pool;
        if room <= 0 {
            return Err(Refusal::Full(self.stashes[s].name.clone()));
        }
        let put = amount.min(self.dirty).min(room);
        if put <= 0 {
            return Err(Refusal::NothingToStore);
        }
        self.dirty -= put;
        self.stashes[s].pool += put;
        Ok(put)
    }

    /// Takes dirty money out of a stash back into the purse, up to `amount`. Returns how much came out.
    pub fn withdraw(&mut self, id: &str, amount: i64) -> Result<i64, Refusal> {
        let s = self.stash_index(id).ok_or_else(|| Refusal::NoPlace(id.into()))?;
        self.owned_by_purse(s)?;
        let take = amount.min(self.stashes[s].pool);
        if take <= 0 {
            return Err(Refusal::Empty);
        }
        self.stashes[s].pool -= take;
        self.dirty += take;
        Ok(take)
    }

    /// Hires a bookkeeper for `wage` a day. Only one, and the wage must be between the two limits.
    pub fn hire_bookkeeper(&mut self, wage: i64) -> Result<(), Refusal> {
        if self.bookkeeper.is_some() {
            return Err(Refusal::AlreadyHired);
        }
        if !(BOOK_MIN_WAGE..=BOOK_MAX_WAGE).contains(&wage) {
            return Err(Refusal::BadWage);
        }
        self.bookkeeper = Some(Bookkeeper { hired: self.day, wage, ..Bookkeeper::default() });
        Ok(())
    }

    /// Lets the bookkeeper go. Its routes stay as the player's own, each with its courier, and nothing new is planned.
    pub fn let_go_bookkeeper(&mut self) {
        self.bookkeeper = None;
        for r in self.routes.iter_mut() {
            r.by_book = false;
        }
    }

    /// Sets the highest heat a front may reach, kept between the two limits.
    pub fn set_bookkeeper_heat(&mut self, heat: i64) -> Result<(), Refusal> {
        let b = self.bookkeeper.as_mut().ok_or(Refusal::NoBookkeeper)?;
        b.max_heat = heat.clamp(BOOK_MIN_HEAT, BOOK_HEAT);
        Ok(())
    }

    /// Switches the bookkeeper's planning on or off.
    pub fn switch_bookkeeper(&mut self, on: bool) -> Result<(), Refusal> {
        let b = self.bookkeeper.as_mut().ok_or(Refusal::NoBookkeeper)?;
        b.on = on;
        Ok(())
    }

    /// What a pool holds, for a route to draw on: a stash, or else a criminal place.
    pub(crate) fn source(&self, id: &str) -> Option<Source> {
        if let Some(s) = self.stash(id) {
            return Some(Source { pool: s.pool, tide: false, owned: true, name: s.name.clone() });
        }
        let p = self.place(id)?;
        Some(Source { pool: p.pool, tide: p.group == "tide", owned: p.owned, name: p.name.clone() })
    }

    /// Takes `amount` out of a pool a route drew on.
    pub(crate) fn source_take(&mut self, id: &str, amount: i64) {
        if let Some(s) = self.stash_index(id) {
            self.stashes[s].pool -= amount;
        } else if let Some(p) = self.place_index(id) {
            self.places[p].pool -= amount;
        }
    }

    /// Puts `amount` back into a pool, when it is a stash or a criminal place. Returns false when it is neither.
    pub(crate) fn source_give(&mut self, id: &str, amount: i64) -> bool {
        if let Some(s) = self.stash_index(id) {
            self.stashes[s].pool += amount;
        } else if let Some(p) = self.place_index(id) {
            self.places[p].pool += amount;
        } else {
            return false;
        }
        true
    }

    /// The wage the bookkeeper takes this morning, clean money. Nothing when nobody is hired.
    pub(crate) fn book_wage(&self) -> i64 {
        self.bookkeeper.as_ref().map_or(0, |b| b.wage)
    }

    /// The extra heat the bookkeeper's routes into a front add today.
    pub(crate) fn book_heat(&self, front: &str) -> i64 {
        BOOK_EXTRA_HEAT * self.routes.iter().filter(|r| r.by_book && r.to == front).count() as i64
    }

    /// Each morning, once the bookkeeper has been hired a day: a route the bookkeeper planned into a front at its highest heat is
    /// stopped, and every pool with money and no route gets one to the front with the most room and the least heat below that heat.
    pub(crate) fn plan_books(&mut self, events: &mut Vec<Event>) {
        let Some(b) = self.bookkeeper.clone() else { return };
        if !b.on || self.day <= b.hired {
            return;
        }
        let hot: Vec<String> = self.fronts.iter().filter(|f| f.heat >= b.max_heat).map(|f| f.id.clone()).collect();
        let (gone, kept): (Vec<Route>, Vec<Route>) =
            std::mem::take(&mut self.routes).into_iter().partition(|r| r.by_book && hot.contains(&r.to));
        self.routes = kept;
        for r in &gone {
            if let Some(c) = r.courier {
                self.couriers.retain(|x| x.id != c);
            }
            events.push(Event::RouteGone { from: r.from.clone(), to: r.to.clone() });
            if let Some(f) = self.front(&r.to) {
                events.push(Event::Halted { front: f.id.clone(), heat: f.heat });
            }
        }
        let sources: Vec<String> = self
            .places
            .iter()
            .filter(|p| p.owned && p.pool > 0)
            .map(|p| p.id.clone())
            .chain(self.stashes.iter().filter(|s| s.pool > 0).map(|s| s.id.clone()))
            .collect();
        for from in sources {
            if self.routes.iter().any(|r| r.from == from) {
                continue;
            }
            let best = self
                .fronts
                .iter()
                .filter(|f| !f.closed(self.day) && f.heat < b.max_heat && f.room(self.day) > 0)
                .max_by(|x, y| x.room(self.day).cmp(&y.room(self.day)).then(y.heat.cmp(&x.heat)))
                .map(|f| f.id.clone());
            let Some(to) = best else { continue };
            let courier = self.hire_courier();
            self.routes.push(Route { from, to, hours: RUN_HOURS.to_vec(), courier: Some(courier), by_book: true });
        }
    }
}

#[cfg(all(test, feature = "game"))]
mod capacity_is_the_box_capacity {
    /// The money box in oc-economy holds what a stash holds: the two are checked together here, where both are in sight.
    #[test]
    fn the_box_holds_what_a_stash_holds() {
        assert_eq!(super::STASH_CAPACITY, oc_economy::strongbox::CAPACITY);
    }
}
