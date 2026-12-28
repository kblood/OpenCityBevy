//! What lasts: the rod, the fish in the box, and the best results. This is our part of a saved game.

use crate::{
    fish::{Bait, Catch, RODS, Rod, SPECIES},
    sea::{HOLD, POTS, Pot},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// So many fish fit into the box.
pub const BOX: usize = 12;
/// And so many more into the one a friend carries.
pub const MORE: usize = 6;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    /// The player's own rod, for fishing anywhere.
    pub rod: bool,
    /// Which of [`RODS`] it is.
    pub gear: usize,
    /// Worms and squid in the box, and what goes on the hook.
    pub worms: u32,
    pub squid: u32,
    pub bait: Bait,
    pub basket: Vec<Catch>,
    /// A friend is there and carries a box too.
    #[serde(skip)]
    pub helped: bool,
    /// What the trawler's net brought up.
    pub hold: Vec<Catch>,
    /// Pots they carry, and those in the water.
    pub pots: usize,
    pub set: Vec<Pot>,
    /// The heaviest of each fish, by its name.
    pub heaviest: BTreeMap<String, f32>,
    /// The best results; for golf the fewest strokes. Missing until the first game.
    pub best: BTreeMap<String, u32>,
    /// The last day on which a game paid its prize.
    pub paid: BTreeMap<String, u32>,
}

/// What the fish buyer looks for on a day, and what they pay for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Order {
    pub kind: usize,
    pub kg: f32,
    pub pays: i64,
}
impl Order {
    /// Every common fish gets its day; tuna wants a boat and a strong arm, and is never ordered.
    pub fn of(day: u32) -> Order {
        const TUNA: usize = 7;
        let n = (day as usize % 11 * 7 + 3) % 11;
        let kind = n + (n >= TUNA) as usize;
        let s = &SPECIES[kind];
        let kg = ((s.kg.0 + 0.25 * (s.kg.1 - s.kg.0)) * 10.0).round() / 10.0;
        let pays = ((kg * s.price * 3.0 + 40.0) / 5.0).round() as i64 * 5;
        Order { kind, kg, pays }
    }
    pub fn likes(&self, c: &Catch) -> bool {
        c.kind == self.kind && c.kg >= self.kg
    }
}
/// The key of the order among the prizes paid once a day.
pub const ORDER: &str = "fish-order";

impl Book {
    /// The rod they fish with: their own, or a lent one.
    pub fn tackle(&self) -> &'static Rod {
        &RODS[if self.rod { self.gear.min(RODS.len() - 1) } else { 0 }]
    }
    pub fn left(&self, bait: Bait) -> Option<u32> {
        match bait {
            Bait::Bread => None,
            Bait::Worms => Some(self.worms),
            Bait::Squid => Some(self.squid),
        }
    }
    /// The next bait of which there is some.
    pub fn change_bait(&mut self) {
        let all = [Bait::Bread, Bait::Worms, Bait::Squid];
        let next = (1..=3).map(|i| all[(self.bait as usize + i) % 3]).find(|b| self.left(*b) != Some(0));
        self.bait = next.unwrap_or_default();
    }
    /// Something took the bait off the hook. After the last one it is bread again.
    pub fn eaten(&mut self) {
        match self.bait {
            Bait::Bread => {}
            Bait::Worms => self.worms = self.worms.saturating_sub(1),
            Bait::Squid => self.squid = self.squid.saturating_sub(1),
        }
        if self.left(self.bait) == Some(0) {
            self.bait = Bait::Bread;
        }
    }
    /// How many kinds they have caught.
    pub fn kinds(&self) -> usize {
        SPECIES.iter().filter(|s| self.heaviest.contains_key(s.name)).count()
    }
    /// The fish in the box for today's order, as long as that is open.
    pub fn ordered(&self, day: u32) -> Option<usize> {
        let order = Order::of(day);
        let open = self.paid.get(ORDER) != Some(&day);
        self.basket.iter().position(|c| order.likes(c)).filter(|_| open)
    }

    pub fn read(v: &serde_json::Value) -> Book {
        let mut book: Book = serde_json::from_value(v.clone()).unwrap_or_default();
        for (fish, room) in [(&mut book.basket, BOX + MORE), (&mut book.hold, HOLD)] {
            fish.retain(|c| c.kind < SPECIES.len() && c.kg.is_finite() && c.kg > 0.0);
            fish.truncate(room);
        }
        book.set.retain(|p| p.at.is_finite() && p.since.is_finite());
        book.set.truncate(POTS);
        book.pots = book.pots.min(POTS - book.set.len());
        book.gear = book.gear.min(RODS.len() - 1);
        book
    }
    pub fn write(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or_default()
    }

    pub fn best(&self, game: &str) -> Option<u32> {
        self.best.get(game).copied()
    }
    /// Notes a result and tells whether it is the best so far.
    pub fn note(&mut self, game: &str, result: u32, fewer_is_better: bool) -> bool {
        let better = self.best(game).is_none_or(|old| if fewer_is_better { result < old } else { result > old });
        if better {
            self.best.insert(game.into(), result);
        }
        better
    }
    /// A game pays its prize once a day.
    pub fn pays(&mut self, game: &str, day: u32) -> bool {
        self.paid.insert(game.into(), day) != Some(day)
    }

    /// Notes a fish and tells whether it is the heaviest of its kind.
    pub fn landed(&mut self, catch: Catch) -> bool {
        let old = self.heaviest.entry(catch.species().name.into()).or_default();
        let record = catch.kg > *old;
        *old = old.max(catch.kg);
        record
    }
    /// So many fish they can carry now.
    pub fn room(&self) -> usize {
        BOX + if self.helped { MORE } else { 0 }
    }
    /// Puts a fish into the box, if there is room.
    pub fn keep(&mut self, catch: Catch) -> bool {
        let room = self.basket.len() < self.room();
        if room {
            self.basket.push(catch);
        }
        room
    }
    pub fn worth(&self) -> i64 {
        worth(&self.basket)
    }
    /// How many meals the fish in the box make.
    pub fn food(&self) -> u32 {
        self.basket.iter().map(Catch::meals).sum()
    }
    /// Turns fish of the box into meals until there is no more room for any, the cheapest first. Gives how many there are.
    pub fn cook(&mut self, room: u32) -> u32 {
        self.basket.sort_by_key(|c| std::cmp::Reverse(c.worth()));
        let mut meals = 0;
        while meals < room
            && let Some(fish) = self.basket.pop()
        {
            meals += fish.meals();
        }
        meals.min(room)
    }
}

pub fn worth(fish: &[Catch]) -> i64 {
    fish.iter().map(Catch::worth).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fish_become_meals_until_the_fridge_is_full() {
        let of = |kg| Catch { kind: 4, kg };
        let mut book = Book { basket: vec![of(9.0), of(0.8), of(2.3)], ..Default::default() };
        assert_eq!(book.food(), 4 + 1 + 3);
        // The cheap ones go first, and the big one stays for the buyer.
        assert_eq!((book.cook(4), book.basket.len()), (4, 1));
        assert_eq!((book.cook(2), book.basket.len(), book.cook(5)), (2, 0, 0));
    }

    #[test]
    fn pots_and_hold_come_back_with_the_game() {
        let pot = Pot { at: glam::Vec2::new(700.0, 5.0), since: 70.5, bay: true };
        let book = Book { pots: 1, set: vec![pot; 2], hold: vec![Catch { kind: 0, kg: 0.5 }; 9], ..Default::default() };
        assert_eq!(Book::read(&book.write()), book);
        let many = Book { pots: 9, set: vec![pot; 3], hold: vec![Catch { kind: 0, kg: 0.5 }; 90], ..Default::default() };
        let read = Book::read(&many.write());
        assert_eq!((read.pots, read.set.len(), read.hold.len()), (1, 3, HOLD));
    }

    #[test]
    fn bait_runs_out_and_orders_change_with_the_day() {
        let mut book = Book { worms: 2, ..Default::default() };
        book.change_bait();
        assert_eq!(book.bait, Bait::Worms);
        book.eaten();
        assert_eq!((book.bait, book.worms), (Bait::Worms, 1));
        book.eaten();
        assert_eq!((book.bait, book.worms), (Bait::Bread, 0));
        book.change_bait();
        assert_eq!(book.bait, Bait::Bread, "there is nothing else");
        let kinds: std::collections::BTreeSet<_> = (0..11).map(|d| Order::of(d).kind).collect();
        assert_eq!(kinds.len(), 11);
        for day in 0..11 {
            let order = Order::of(day);
            let fish = Catch { kind: order.kind, kg: order.kg };
            assert!(!fish.species().rare && order.pays > 2 * fish.worth() && order.pays <= 200, "{order:?}");
            assert!(book.keep(fish));
            assert_eq!(book.ordered(day), Some(0));
            assert!(book.pays(ORDER, day) && book.ordered(day).is_none());
            book.basket.clear();
        }
        // The lent rod is a plain one, whatever the book says.
        assert_eq!(Book { gear: 2, ..Default::default() }.tackle(), &RODS[0]);
        assert_eq!(Book { rod: true, gear: 2, ..Default::default() }.tackle(), &RODS[2]);
    }

    #[test]
    fn a_book_comes_back_as_it_was_and_pays_once_a_day() {
        let mut book = Book { rod: true, ..Default::default() };
        assert!(book.note("golf", 20, true) && !book.note("golf", 22, true) && book.note("golf", 15, true));
        assert!(book.note("range", 90, false) && !book.note("range", 90, false));
        let cod = Catch { kind: 4, kg: 5.0 };
        assert!(book.landed(cod) && !book.landed(cod) && book.keep(cod));
        assert_eq!(book.worth(), 35);
        assert_eq!(Book::read(&book.write()), book);
        let odd = serde_json::json!({ "basket": [{ "kind": 99, "kg": 1.0 }], "later": 3 });
        assert_eq!(Book::read(&odd), Book::default());
        assert_eq!(Book::read(&serde_json::Value::Null), Book::default());
        let mut book = Book::default();
        assert!(book.pays("range", 1) && !book.pays("range", 1) && book.pays("range", 2) && book.pays("golf", 2));
        let kept = (0..20).filter(|_| book.keep(Catch { kind: 0, kg: 0.5 })).count();
        assert_eq!(kept, BOX);
    }
}
