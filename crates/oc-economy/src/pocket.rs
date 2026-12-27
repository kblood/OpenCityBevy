//! What the player carries in their pockets: small things to eat, and for wounds. Some may not be paid for yet.

use crate::{
    goods::{self, Gives, Goods},
    shops::Shop,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// So many things go in.
pub const ROOM: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub good: String,
    /// The shop whose goods these still are, and what they cost there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<(String, i64)>,
}
impl Item {
    pub fn goods(&self) -> Option<&'static Goods> {
        goods::packed_by(&self.good)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pocket {
    pub items: Vec<Item>,
    /// What a shop saw them walk out with, in dollars. It serves them again when that is paid.
    pub owes: BTreeMap<String, i64>,
}
impl Pocket {
    pub fn full(&self) -> bool {
        self.items.len() >= ROOM
    }
    /// Without what this version does not know.
    pub fn tidy(mut self) -> Pocket {
        self.items.retain(|i| i.goods().is_some());
        self.items.truncate(ROOM);
        self
    }
    /// Paid for already.
    pub fn put(&mut self, good: &str) {
        self.items.push(Item { good: good.into(), due: None });
    }
    /// Off the shelf.
    pub fn take(&mut self, good: &Goods, shop: &Shop) {
        self.items.push(Item { good: good.id.into(), due: Some((shop.id.into(), good.price)) });
    }
    fn of<'a>(&'a self, shop: &'a str) -> impl Iterator<Item = (&'a Item, i64)> {
        self.items.iter().filter_map(move |i| i.due.as_ref().filter(|d| d.0 == shop).map(|d| (i, d.1)))
    }
    /// What the things from this shop cost, with what is owed there.
    pub fn due(&self, shop: &str) -> i64 {
        self.of(shop).map(|i| i.1).sum::<i64>() + self.owes.get(shop).copied().unwrap_or(0)
    }
    /// Whether something here belongs to a shop.
    pub fn unpaid(&self) -> Option<&str> {
        self.items.iter().find_map(|i| i.due.as_ref()).map(|d| d.0.as_str())
    }
    /// `SANDWICH, 2 APPLES`, as short as it goes: the names of the things from this shop.
    pub fn names(&self, shop: &str) -> String {
        let mut counts: Vec<(&str, usize)> = Vec::new();
        for good in self.of(shop).filter_map(|i| i.0.goods()) {
            match counts.iter_mut().find(|c| c.0 == good.name) {
                Some(c) => c.1 += 1,
                None => counts.push((good.name, 1)),
            }
        }
        let one = |&(name, n): &(&str, usize)| if n > 1 { format!("{n} x {name}") } else { name.into() };
        counts.iter().map(one).collect::<Vec<_>>().join(", ").to_uppercase()
    }
    pub fn pay(&mut self, shop: &str) {
        self.owes.remove(shop);
        self.items.iter_mut().filter(|i| i.due.as_ref().is_some_and(|d| d.0 == shop)).for_each(|i| i.due = None);
    }
    /// The things go back to the shop.
    pub fn give_back(&mut self, shop: &str) {
        self.items.retain(|i| i.due.as_ref().is_none_or(|d| d.0 != shop));
    }
    /// Out of the door with them. What they were worth.
    pub fn walk_out(&mut self, shop: &str) -> i64 {
        let worth = self.of(shop).map(|i| i.1).sum();
        self.items.iter_mut().filter(|i| i.due.as_ref().is_some_and(|d| d.0 == shop)).for_each(|i| i.due = None);
        worth
    }
    /// What to eat when this much health is missing: the most that does not go to waste, or else the least. Nobody eats before paying.
    pub fn best(&self, missing: f32) -> Option<(usize, &'static Goods, f32)> {
        let mut own: Vec<_> = (self.items.iter().enumerate())
            .filter(|(_, i)| i.due.is_none())
            .filter_map(|(n, i)| i.goods().map(|g| (n, g)))
            .filter_map(|(n, g)| if let Gives::Packed(h) = g.gives { Some((n, g, h)) } else { None })
            .collect();
        own.sort_by(|a, b| a.2.total_cmp(&b.2));
        own.iter().rev().find(|i| i.2 <= missing).or(own.first()).copied()
    }
}
