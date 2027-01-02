//! Everybody's money. The host keeps every guest's purse, by the guest's name, among the parts of its saved game, where it stays
//! until the game is saved, loaded or not. With the rule `shared_purse` all use the host's own.

use super::*;
use crate::seam::{Friends, GiveMoney, Installs};
use std::collections::BTreeMap;

/// The key in [`SaveParts`]: installations, or names where none is known, to cash, account and dirty money.
pub const PURSES: &str = "coop.purses";

fn all(parts: &SaveParts) -> BTreeMap<String, Vec<i64>> {
    parts.0.get(PURSES).and_then(|p| serde_json::from_value(p.clone()).ok()).unwrap_or_default()
}

/// What a purse is kept under.
pub(super) fn key(installs: &Installs, number: u8, name: &str) -> String {
    installs.0.get(&number).map_or_else(|| name.to_string(), |id| format!("#{id:016x}"))
}

pub(super) fn of(parts: &SaveParts, name: &str) -> Wallet {
    let Some(purse) = all(parts).remove(name) else { return Wallet::default() };
    // A saved game from before the dirty money has two numbers only.
    let part = |n: usize| purse.get(n).copied().unwrap_or(0);
    Wallet { cash: part(0), account: part(1), dirty: part(2), ..Default::default() }
}

/// Whether the host has a purse under this name.
pub(super) fn known(parts: &SaveParts, name: &str) -> bool {
    all(parts).contains_key(name)
}

/// The purses as the host has them.
#[derive(SystemParam)]
pub(super) struct Purses<'w> {
    rules: Res<'w, Rules>,
    friends: Res<'w, Friends>,
    installs: ResMut<'w, Installs>,
    wallet: Option<ResMut<'w, Wallet>>,
    parts: ResMut<'w, SaveParts>,
    send: MessageWriter<'w, SendWord>,
    notice: MessageWriter<'w, Notice>,
}
impl Purses<'_> {
    fn name(&self, number: u8) -> String {
        self.friends.0.iter().find(|f| f.number == number).map_or_else(|| format!("Player {}", number + 1), |f| f.name.clone())
    }
    /// Is there such a player with a purse?
    fn there(&self, number: u8) -> bool {
        number == 0 || self.friends.0.iter().any(|f| f.number == number)
    }
    /// Does something with a player's purse: their own, or the host's when all share it.
    fn with<R>(&mut self, number: u8, what: impl FnOnce(&mut Wallet) -> R) -> Option<R> {
        if !self.there(number) {
            return None;
        }
        if number == 0 || self.rules.shared_purse {
            return self.wallet.as_mut().map(|w| what(w));
        }
        let name = key(&self.installs, number, &self.name(number));
        let mut purse = of(&self.parts, &name);
        let done = what(&mut purse);
        self.keep(name, purse);
        Some(done)
    }
    fn keep(&mut self, name: String, purse: Wallet) {
        let mut purses = all(&self.parts);
        purses.insert(name, vec![purse.cash, purse.account, purse.dirty]);
        self.parts.0.insert(PURSES.into(), serde_json::json!(purses));
    }
    /// A guest's first coming: its purse begins with what it brings. Nothing is given, and one who comes back finds the purse.
    fn begin(&mut self, number: u8, cash: i64, account: i64, dirty: i64) {
        if number == 0 || self.rules.shared_purse || !self.there(number) {
            return;
        }
        let name = key(&self.installs, number, &self.name(number));
        if !known(&self.parts, &name) {
            let own = Wallet { cash: cash.max(0), account: account.max(0), dirty: dirty.max(0), ..Default::default() };
            self.keep(name, own);
        }
    }
    /// A line on one player's screen.
    fn tell(&mut self, number: u8, text: String) {
        if number == 0 {
            self.notice.write(Notice { text, big: false, answer: true });
        } else {
            word(&mut self.send, Some(number), Word::Notice { text, big: false });
        }
    }
    /// Money from one player to another.
    fn give(&mut self, from: u8, to: u8, amount: i64) {
        if amount <= 0 || from == to || !self.there(to) {
            return;
        }
        if self.rules.shared_purse {
            return self.tell(from, "There is only the one purse, and you both have it.".into());
        }
        if self.with(from, |w| w.spend(amount)) != Some(true) {
            return self.tell(from, format!("You have not got ${amount} to give."));
        }
        self.with(to, |w| w.cash = w.cash.saturating_add(amount));
        let (giver, taker) = (self.name(from), self.name(to));
        self.tell(from, format!("You gave {taker} ${amount}."));
        self.tell(to, format!("{giver} gave you ${amount}."));
    }
}

pub(super) fn hear(mut heard: MessageReader<HeardWord>, mut given: MessageReader<GiveMoney>, side: Res<Side>, mut purses: Purses) {
    let gifts: Vec<GiveMoney> = given.read().copied().collect();
    if let Side::Guest(_) = *side {
        for g in gifts {
            word(&mut purses.send, Some(0), Word::Give { to: g.to, amount: g.amount });
        }
        heard.clear();
        return;
    }
    for g in gifts {
        purses.give(0, g.to, g.amount);
    }
    for h in heard.read() {
        match h.what {
            Word::Pay { amount, ref why } => {
                let paid = purses.with(h.from, |w| {
                    if amount < 0 {
                        w.cash = w.cash.saturating_sub(amount);
                        true
                    } else {
                        w.spend(amount)
                    }
                });
                if paid == Some(false) {
                    let what = if why.is_empty() { String::new() } else { format!(" for {why}") };
                    let whose = if purses.rules.shared_purse { "The shared purse" } else { "Your purse" };
                    purses.tell(h.from, format!("{whose} has not got ${amount}{what}."));
                }
            }
            Word::Banked { amount } => {
                purses.with(h.from, |w| {
                    let moved = amount.clamp(-w.account.max(0), w.cash.max(0));
                    w.cash -= moved;
                    w.account += moved;
                });
            }
            Word::Dirty { amount } => {
                purses.with(h.from, |w| w.dirty = w.dirty.saturating_add(amount).max(0));
            }
            Word::Give { to, amount } => purses.give(h.from, to, amount),
            Word::Brings { cash, account, dirty } => purses.begin(h.from, cash, account, dirty),
            Word::Install(id) => {
                purses.installs.0.insert(h.from, id);
            }
            _ => {}
        }
    }
}
