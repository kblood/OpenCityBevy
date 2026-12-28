//! What each of them knows and thinks of the player, and what becomes of them. All that is saved of this crate is a [`Ledger`].

use crate::people::{Favour, PEOPLE, Person, Quest};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// What the missions say: core copies it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quests {
    /// Missions that are over, and the choices made in them as `mission/tag`.
    pub done: BTreeSet<String>,
    /// Of ours, those that could begin.
    pub open: BTreeSet<String>,
    /// A mission or a job is on.
    pub busy: bool,
}

/// Opinions go from here to there.
const MOST: i8 = 10;
/// Whoever thinks this of the player asks for nothing and gives nothing.
pub const COLD: i8 = -3;
/// From here on they are glad to see them.
pub const WARM: i8 = 3;
const DAY: f64 = 24.0;
/// Hours somebody who was run over is away.
pub const HEALS: f64 = 2.0 * DAY;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Life {
    /// They have talked with the player.
    pub met: bool,
    /// Somebody has told the player of them.
    pub told: bool,
    opinion: i8,
    /// In hours since the game began: when the opinion was last changed.
    since: f64,
    /// They do not want to see the player until then.
    pub sulks: f64,
    /// They lie in hospital until then.
    pub away: f64,
    /// They are dead.
    pub gone: bool,
    /// The day on which they last did a favour, counted from 1.
    pub used: u32,
    /// The quest that was begun last, and not finished.
    pub tried: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// Something they asked for is done.
    Quest,
    /// A choice in it, for better or worse.
    Choice(i8),
    /// Said sorry.
    Sorry,
    /// Held a gun on them.
    Threat,
    Hurt,
}

impl Life {
    /// What they think now: a bad opinion wears off, a point a day. A good one stays.
    pub fn opinion(&self, now: f64) -> i8 {
        if self.opinion >= 0 { self.opinion } else { (self.opinion + ((now - self.since) / DAY).clamp(0.0, 100.0) as i8).min(0) }
    }
    pub fn deed(&mut self, deed: Deed, now: f64) {
        let by = match deed {
            Deed::Quest => 2,
            Deed::Choice(n) => n,
            Deed::Sorry => 1,
            Deed::Threat => -2,
            Deed::Hurt => -4,
        };
        self.opinion = (self.opinion(now) + by).clamp(-MOST, MOST);
        self.since = now;
        self.sulks = match deed {
            Deed::Hurt => now + DAY,
            Deed::Threat => self.sulks.max(now + 3.0),
            Deed::Sorry => 0.0,
            _ => self.sulks,
        };
    }
    /// They want nothing to do with the player.
    pub fn is_cold(&self, now: f64) -> bool {
        self.opinion(now) <= COLD || now < self.sulks
    }
    /// Not to be found anywhere.
    pub fn is_away(&self, now: f64) -> bool {
        self.gone || now < self.away
    }
    /// The player knows that there is such a person.
    pub fn known(&self) -> bool {
        self.met || self.told
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ledger(BTreeMap<&'static str, Life>);
impl Ledger {
    pub fn get(&self, id: &str) -> &Life {
        static NOBODY: Life =
            Life { met: false, told: false, opinion: 0, since: 0.0, sulks: 0.0, away: 0.0, gone: false, used: 0, tried: String::new() };
        self.0.get(id).unwrap_or(&NOBODY)
    }
    pub fn of(&mut self, p: &Person) -> &mut Life {
        self.0.entry(p.id).or_default()
    }

    /// One of their missions is over.
    pub fn won(&mut self, p: &Person, mission: &str, done: &BTreeSet<String>, now: f64) {
        let life = self.of(p);
        life.tried.clear();
        life.deed(Deed::Quest, now);
        for (tag, by) in p.minds.iter().filter(|m| m.0.split('/').next() == Some(mission) && done.contains(m.0)) {
            debug_assert!(tag.contains('/'));
            life.deed(Deed::Choice(*by), now);
        }
    }

    pub fn save(&self) -> Value {
        let one = |l: &Life| {
            let flags = [l.met, l.told, l.gone].map(u8::from);
            json!([flags, l.opinion, l.since, l.sulks, l.away, l.used, l.tried])
        };
        self.0.iter().map(|(id, l)| (id.to_string(), one(l))).collect::<serde_json::Map<_, _>>().into()
    }
    /// Whatever cannot be read is as new.
    pub fn load(value: Option<&Value>) -> Ledger {
        type Row = ([u8; 3], i8, f64, f64, f64, u32, String);
        let mut all = Ledger::default();
        for p in PEOPLE {
            let Some(row) = value.and_then(|v| v.get(p.id)) else { continue };
            let Ok((flags, opinion, since, sulks, away, used, tried)) = serde_json::from_value::<Row>(row.clone()) else { continue };
            let [met, told, gone] = flags.map(|f| f > 0);
            let opinion = opinion.clamp(-MOST, MOST);
            all.0.insert(p.id, Life { met, told, opinion, since, sulks, away, gone, used, tried });
        }
        all
    }
}

/// How far somebody's story is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// So many of their quests are done.
    Open(usize),
    Done,
    Gone,
}
pub fn standing(p: &Person, ledger: &Ledger, quests: &Quests) -> Standing {
    match p.quests.iter().filter(|q| !q.is_extra() && quests.done.contains(q.id)).count() {
        _ if ledger.get(p.id).gone => Standing::Gone,
        _ if p.is_done(&quests.done) => Standing::Done,
        n => Standing::Open(n),
    }
}

/// What they would ask for next.
pub fn next_quest(p: &Person, ledger: &Ledger, quests: &Quests) -> Option<&'static Quest> {
    if ledger.get(p.id).gone {
        return None;
    }
    p.quests.iter().find(|q| !quests.done.contains(q.id)).filter(|q| quests.open.contains(q.id))
}

/// Why they do not do it now; `None` when they do. `None` inside means that it is not to be spoken of yet.
pub fn refuses(p: &Person, ledger: &Ledger, quests: &Quests, now: f64) -> Option<Option<&'static str>> {
    let life = ledger.get(p.id);
    if !p.is_done(&quests.done) || p.favour.always() {
        return Some(None);
    }
    if life.is_away(now) || life.is_cold(now) {
        return Some(Some("Not today, and not for you."));
    }
    if matches!(p.favour, Favour::Ride(_) | Favour::Bed) && quests.busy {
        return Some(Some("You're in the middle of something. Finish it first."));
    }
    let once = matches!(p.favour, Favour::Calm | Favour::Mend | Favour::Patch | Favour::Bed);
    (once && life.used == day_of(now)).then_some(Some("Once a day. Ask me tomorrow."))
}
/// Counted from 1.
pub fn day_of(now: f64) -> u32 {
    (now / DAY) as u32 + 1
}

/// What is always there, by now: whether the breath lasts longer, and so many of a hundred back at a counter.
pub fn gifts(ledger: &Ledger, quests: &Quests, now: f64) -> (bool, i64) {
    let mut all = (false, 0);
    for p in PEOPLE.iter().filter(|p| p.is_done(&quests.done)) {
        match p.favour {
            // What one has learnt stays.
            Favour::Breath => all.0 = true,
            Favour::Rebate(n) if !ledger.get(p.id).gone && !ledger.get(p.id).is_cold(now) => all.1 = n,
            _ => {}
        }
    }
    all
}
