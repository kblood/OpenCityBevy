//! What lasts: the rod, the fish in the box, and the best results. This is our part of a saved game.

use crate::fish::{Catch, SPECIES};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// So many fish fit into the box.
pub const BOX: usize = 12;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    /// The player's own rod, for fishing anywhere.
    pub rod: bool,
    pub basket: Vec<Catch>,
    /// The heaviest of each fish, by its name.
    pub heaviest: BTreeMap<String, f32>,
    /// The best results; for golf the fewest strokes. Missing until the first game.
    pub best: BTreeMap<String, u32>,
    /// The last day on which a game paid its prize.
    pub paid: BTreeMap<String, u32>,
}

impl Book {
    pub fn read(v: &serde_json::Value) -> Book {
        let mut book: Book = serde_json::from_value(v.clone()).unwrap_or_default();
        book.basket.retain(|c| c.kind < SPECIES.len() && c.kg.is_finite() && c.kg > 0.0);
        book.basket.truncate(BOX);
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
    /// Puts a fish into the box, if there is room.
    pub fn keep(&mut self, catch: Catch) -> bool {
        let room = self.basket.len() < BOX;
        if room {
            self.basket.push(catch);
        }
        room
    }
    pub fn worth(&self) -> i64 {
        self.basket.iter().map(Catch::worth).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
