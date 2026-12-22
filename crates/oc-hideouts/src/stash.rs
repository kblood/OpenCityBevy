//! What lasts longer than a visit: what is known, robbed and refilled, who bears a grudge, and what the goods bring.

use crate::{
    dice::Dice,
    groups::GROUPS,
    layout::{Layout, What},
    turf::Streets,
};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Days until a robbed place is full again.
pub const REFILL: u32 = 3;
/// After so many quiet days they send some of the extra guards home.
const QUIET: u32 = 7;
/// More guards twice, then no more.
pub const MOST_EXTRA: u8 = 2;
/// Nobody ever knew: so much more for the takings, as a share.
const UNSEEN: f32 = 0.4;
/// From this on a group sends somebody after the player.
const HUNT: f32 = 1.0;

/// Who buys goods and asks nothing. Beside the kerb, so that a car can stop there.
pub const BUYERS: [(&str, Vec3); 2] =
    [("the back room of Three Rings Pawn", Vec3::new(67.97, 0.16, 136.6)), ("a man at Brindle Fuel", Vec3::new(-113.0, 0.16, -96.0))];

/// One hideout in the save.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub known: bool,
    /// How many extra guards there are.
    pub extra: u8,
    /// Weakened until this day.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back_on: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub taken: Vec<String>,
    /// The posts that nobody fills for now.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub empty: Vec<u8>,
    pub robbed: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ledger {
    pub places: BTreeMap<String, Record>,
    /// How much each group wants the player, in the order of [`GROUPS`].
    pub grudges: [f32; 3],
    pub day: u32,
    pub streets: Streets,
}

/// What a visit was like, told when the player is out again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Visit {
    pub seen: bool,
    pub alarm: bool,
    pub dead: u32,
    pub cleared: bool,
    pub safe: bool,
    /// What was taken, in dollars.
    pub worth: i64,
}

/// What a new day brings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Morning {
    /// Somebody tells the player about this place.
    Rumour(usize),
    /// This group sends somebody.
    Hunt(usize),
}

impl Record {
    /// The posts that are manned.
    pub fn posts(&self, layout: &Layout) -> Vec<usize> {
        let there = |i: usize| layout.guards[i].extra <= self.extra && !self.empty.contains(&(i as u8));
        (0..layout.guards.len()).filter(|i| there(*i)).collect()
    }
    pub fn fresh(&mut self) {
        (self.back_on, self.taken, self.empty) = (None, Vec::new(), Vec::new());
    }
    /// In the safe, a little more each time they fill it up behind more guards.
    pub fn worth(&self, base: i64, seed: u64) -> i64 {
        let luck = 0.85 + 0.3 * Dice(seed ^ u64::from(self.robbed)).unit();
        let sum = base as f32 * luck * (1.0 + 0.25 * f32::from(self.extra));
        (sum / 10.0).round() as i64 * 10
    }
}

impl Ledger {
    pub fn of(&mut self, id: &str) -> &mut Record {
        self.places.entry(id.into()).or_default()
    }

    /// The visit is over. Gives the reward for never having been seen.
    pub fn leave(&mut self, layout: &Layout, visit: &Visit, day: u32) -> i64 {
        let unseen = !visit.seen && !visit.alarm;
        let r = self.of(layout.id);
        let there = r.posts(layout).len();
        let robbed = visit.safe || (visit.cleared && there == 0);
        // An empty safe takes its time, also when something small went before it on the same day.
        if robbed && (visit.safe || r.back_on.is_none()) {
            r.back_on = Some(day + REFILL);
            r.robbed = day;
        } else if (visit.worth > 0 || visit.dead > 0) && r.back_on.is_none() {
            // Only something small is missing: they make it good tomorrow.
            r.back_on = Some(day + 1);
        }
        let mut anger = 0.15 * visit.dead as f32;
        if robbed {
            // Without a witness they only guess.
            anger += if unseen { 0.25 } else { 1.0 };
        }
        self.grudges[layout.group.index()] = (self.grudges[layout.group.index()] + anger).min(3.0);
        if unseen { (visit.worth as f32 * UNSEEN / 10.0).round() as i64 * 10 } else { 0 }
    }

    /// Goes through the days since the last time. `kept` are places that must not change now.
    pub fn mornings(&mut self, layouts: &[Layout], day: u32, kept: impl Fn(&str) -> bool, dice: &mut Dice) -> Vec<Morning> {
        let mut news = Vec::new();
        if day < self.day {
            // An older game was loaded.
            self.day = day;
        }
        for today in (self.day + 1..=day).rev().take(10).collect::<Vec<_>>().into_iter().rev() {
            for l in layouts.iter().filter(|l| !kept(l.id)) {
                let r = self.of(l.id);
                if r.back_on.is_some_and(|d| today >= d) {
                    if r.taken.iter().any(|t| t == "safe") || r.robbed > 0 && r.robbed + REFILL == today {
                        r.extra = (r.extra + 1).min(MOST_EXTRA);
                    }
                    r.fresh();
                } else if r.extra > 0 && r.back_on.is_none() && today >= r.robbed + REFILL + QUIET {
                    (r.extra, r.robbed) = (r.extra - 1, today - REFILL);
                }
            }
            for (i, g) in GROUPS.iter().enumerate() {
                if self.grudges[i] >= HUNT && dice.unit() < (self.grudges[i] * 0.3).min(0.6) {
                    self.grudges[i] *= 0.5;
                    news.push(Morning::Hunt(i));
                }
                self.grudges[i] *= 0.5f32.powf(1.0 / g.memory);
            }
            let unknown: Vec<usize> = (0..layouts.len()).filter(|i| !self.of(layouts[*i].id).known).collect();
            if !unknown.is_empty() && dice.unit() < 0.5 {
                news.push(Morning::Rumour(unknown[dice.roll() as usize % unknown.len()]));
            }
        }
        self.day = day;
        news
    }
}

/// The buyer nearest to a place.
pub fn buyer(at: Vec3) -> (&'static str, Vec3) {
    let far = |b: &(&str, Vec3)| b.1.distance(at);
    BUYERS.into_iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(BUYERS[0])
}

/// What to call a thing in a prompt.
pub fn title(what: What, name: &str) -> String {
    match what {
        What::Safe => "CRACK THE SAFE".into(),
        What::Cash => "TAKE THE CASH".into(),
        What::Goods => format!("CARRY THE {}", name.to_uppercase()),
        What::Arms => format!("TAKE THE {}", name.to_uppercase()),
        What::Key => "TAKE THE CAR KEY".into(),
        What::Boat => "TAKE THE BOAT KEY".into(),
    }
}
