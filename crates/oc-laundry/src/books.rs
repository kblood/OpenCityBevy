//! What the Books can do besides washing: the hideouts that were cleared, guards and the group that comes back, burning the books,
//! a pocket search, and the cars of the car barn.

use crate::{Event, Laundry, Refusal};

/// Burning the books at a front costs this much clean money, and sets the heat to 60. It is only needed while a warrant is out.
pub const BURN_PRICE: i64 = 500;
pub const BURN_HEAT: i64 = 60;
/// A guard is a daily wage for a place we own, in clean money.
pub const GUARD_WAGE: i64 = 150;
/// The group comes back this many days after a takeover, from the first to the last.
pub const BACK_DAYS: (u32, u32) = (4, 8);
/// With more dirty money than this in the pocket, a search takes all of it.
pub const SEARCH_OVER: i64 = 1000;
/// A stolen car at the car barn pays this much, and at most this many cars a day count.
pub const CAR_PRICE: i64 = 120;
pub const CARS_A_DAY: u32 = 4;
/// The car barn's place id in `hideouts.json`.
const CAR_BARN: &str = "car-barn";

impl Laundry {
    /// A hideout was cleared (`oc-hideouts` says so). Its place can be taken over from now on.
    pub fn cleared(&mut self, hideout: &str) {
        self.cleared.insert(hideout.into());
    }

    pub fn is_cleared(&self, hideout: &str) -> bool {
        self.cleared.contains(hideout)
    }

    /// Posts a guard at one of our places, or takes it off. A guard keeps the group out when it comes back.
    pub fn guard(&mut self, id: &str, on: bool) -> Result<(), Refusal> {
        let i = self.place_index(id).ok_or_else(|| Refusal::NoPlace(id.into()))?;
        if !self.places[i].owned {
            return Err(Refusal::NotOwned(self.places[i].name.clone()));
        }
        self.places[i].guard = on;
        Ok(())
    }

    /// The daily wages of the guards posted, in clean money.
    pub(crate) fn guard_wages(&self) -> i64 {
        self.places.iter().filter(|p| p.owned && p.guard).count() as i64 * GUARD_WAGE
    }

    /// Burns the books at a front while a warrant is out. The price is clean money, which the plugin takes from the pocket or account.
    pub fn burn(&mut self, front: &str) -> Result<Vec<Event>, Refusal> {
        let i = self.front_index(front).ok_or_else(|| Refusal::NoFront(front.into()))?;
        let f = &mut self.fronts[i];
        if f.warrant.is_none() {
            return Err(Refusal::NoWarrant);
        }
        f.heat = BURN_HEAT;
        f.warrant = None;
        Ok(vec![Event::Burned { front: f.id.clone(), clean: BURN_PRICE }])
    }

    /// The group comes back to a place we own, `BACK_DAYS` after the takeover, unless a guard is posted. The pool is lost with it.
    pub(crate) fn returns(&mut self, events: &mut Vec<Event>) {
        for p in self.places.iter_mut().filter(|p| p.owned) {
            let Some(day) = p.back_on else { continue };
            if self.day < day {
                continue;
            }
            p.back_on = None;
            if p.guard {
                continue;
            }
            p.owned = false;
            let lost = std::mem::take(&mut p.pool);
            self.books.taken += lost;
            events.push(Event::Back { place: p.id.clone(), name: p.name.clone(), lost });
        }
    }

    /// An officer sees the player. With more than `SEARCH_OVER` dirty in the pocket, all of it is taken and the stars go up by one.
    pub fn search(&mut self) -> Vec<Event> {
        if self.dirty <= SEARCH_OVER {
            return Vec::new();
        }
        let taken = std::mem::take(&mut self.dirty);
        self.books.taken += taken;
        vec![Event::Searched { dirty: taken }, Event::Stars { n: 1 }]
    }

    /// A stolen car brought to the car barn, while we own it: `CAR_PRICE` into its pool, at most `CARS_A_DAY` cars a day.
    pub fn car_taken(&mut self) -> Vec<Event> {
        let Some(i) = self.place_index(CAR_BARN) else { return Vec::new() };
        if !self.places[i].owned {
            return Vec::new();
        }
        let (day, cars) = self.barn_today;
        let cars = if day == self.day { cars } else { 0 };
        if cars >= CARS_A_DAY {
            self.barn_today = (self.day, cars);
            return Vec::new();
        }
        self.barn_today = (self.day, cars + 1);
        let room = (self.places[i].ceiling() - self.places[i].pool).max(0);
        let add = CAR_PRICE.min(room);
        self.places[i].pool += add;
        self.books.made += add;
        vec![Event::Produced { place: CAR_BARN.into(), amount: add, full: add == room }]
    }
}
