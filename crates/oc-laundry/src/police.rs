//! Heat per front, its warnings, the warrant, the raid as stages, and the bribes. Heat is a second meter beside the stars: the stars
//! come from what the police see you do on the street, the heat from the books. While the player has stars, no warrant counts down
//! and no raid starts.

use crate::{Event, Laundry, Refusal, Sight, couriers::ROUTE_HEAT, fronts::Front};
use serde::{Deserialize, Serialize};

/// Heat moves each day by `LOAD_GAIN × load − LOAD_BASE`, where load is what was washed ÷ the takings, at most 1.
pub const LOAD_GAIN: i64 = 30;
pub const LOAD_BASE: i64 = 10;
/// A tip comes in from a front where the player with stars is near, and adds this much heat.
pub const TIP_HEAT: i64 = 10;
/// Heat after a raid, and what it costs the player.
pub const RAID_HEAT: i64 = 30;
pub const RAID_DAYS: u32 = 2;
/// Stars a raid adds when the player is in the place.
pub const SEEN_STARS: u32 = 2;
/// Hours from a warrant to the raid.
pub const WARRANT_HOURS: u8 = 2;

/// Heat from which each warning is given.
pub const WARNINGS: [i64; 4] = [40, 60, 80, 100];

/// The warning level for a heat.
pub fn level_of(heat: i64) -> u8 {
    WARNINGS.iter().filter(|w| heat >= **w).count() as u8
}

/// The three officers you may pay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Officer {
    Patrol,
    Detective,
    Chief,
}

impl Officer {
    pub fn price(self) -> i64 {
        match self {
            Officer::Patrol => 200,
            Officer::Detective => 2500,
            Officer::Chief => 15000,
        }
    }

    /// The odds as the offer shows them (see [`odds`]).
    pub fn odds(self, stars: u32) -> &'static str {
        odds(self.refuse_pct(stars))
    }

    /// The chance in 100 that the officer says no. It grows with the stars for the first two.
    pub fn refuse_pct(self, stars: u32) -> u32 {
        match self {
            Officer::Patrol => (10 + 5 * stars).min(50),
            Officer::Detective => (20 + 5 * stars).min(50),
            Officer::Chief => 0,
        }
    }
}

/// The offer's words for a chance in a hundred that the officer says no. They say what is true for the number, and nothing about earlier
/// meetings. The offer on the spot and in handcuffs both use it.
pub fn odds(refuse_pct: u32) -> &'static str {
    match refuse_pct {
        0..=19 => "He looks willing",
        20..=50 => "Might take it",
        _ => "Looks honest",
    }
}

/// The money for a price, dirty first: `(dirty, clean)`, where `clean` comes from the pocket or the account.
pub fn split(price: i64, dirty: i64) -> (i64, i64) {
    let dirty = price.min(dirty.max(0));
    (dirty, price - dirty)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The officer took the money and did what the price buys.
    Paid,
    /// The officer said no, and took nothing.
    Refused,
    /// A patrol officer paid twice in one day took the money and reported you.
    Reported,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bribe {
    pub dirty: i64,
    pub clean: i64,
    pub outcome: Outcome,
    pub events: Vec<Event>,
}

/// The stages of a raid, one game hour apart. Nothing happens at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Arrive,
    GoIn,
    Search,
    CarryOut,
    Leave,
}

impl Stage {
    pub const ALL: [Stage; 5] = [Stage::Arrive, Stage::GoIn, Stage::Search, Stage::CarryOut, Stage::Leave];
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Raid {
    pub front: String,
    /// How many stages have happened.
    pub stage: u8,
    /// How many hours the officers have been waited for at the door, before the officers go in (see [`HOLD_HOURS`]).
    #[serde(default)]
    pub held: u8,
    /// How many hours Leave has waited for the crew to be back in the cars (see [`LEAVE_HOLD_HOURS`]).
    #[serde(default)]
    pub leave_held: u8,
}

/// The officers go in once they stand at the door. They are waited for this many hours at most, then the raid is counted with or without them.
pub const HOLD_HOURS: u8 = 3;

/// Leave waits for the crew to be back in the cars, at most this many hours. Once they are back, it comes at once (see [`Laundry::raid_back`]).
pub const LEAVE_HOLD_HOURS: u8 = 1;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Police {
    pub raids: Vec<Raid>,
    /// No raid starts while this day is before the day stored here (the chief was paid).
    pub blocked_until: u32,
    /// The day a chief's leak brings a raid with no warning. 0 means none.
    pub leak: u32,
    /// Warrants issued so far. The chief needs two, or the mission "Regnskabet".
    pub warrants: u32,
    pub mission_done: bool,
    /// (officer id, day) of every patrol officer paid, for the twice-in-a-day rule.
    pub bribed: Vec<(u32, u32)>,
}

impl Laundry {
    /// Settles yesterday's heat: the load of the washes, the routes into the front, and a tip if the player is near with stars.
    pub(crate) fn settle_heat(&mut self, sight: &Sight, events: &mut Vec<Event>) {
        let deltas: Vec<(i64, bool)> = self
            .fronts
            .iter()
            .map(|f| {
                let load = if f.takings > 0 { LOAD_GAIN * f.washed.min(f.takings) / f.takings } else { 0 };
                let tip = sight.stars > 0 && sight.near.contains(&f.id);
                let heat = load - LOAD_BASE + ROUTE_HEAT * self.routes_into(f) + self.book_heat(&f.id) + if tip { TIP_HEAT } else { 0 };
                (heat, tip)
            })
            .collect();
        for (f, (delta, tip)) in self.fronts.iter_mut().zip(deltas) {
            if tip {
                events.push(Event::Tip { front: f.id.clone() });
            }
            f.heat = (f.heat + delta).clamp(0, 100);
            f.washed = 0;
        }
    }

    /// Gives the warnings for every level crossed, and sets the warrant when the level reaches 80 or 100.
    pub(crate) fn warn(&mut self, events: &mut Vec<Event>) {
        let day = self.day;
        let mut issued = 0;
        for f in &mut self.fronts {
            let level = level_of(f.heat);
            while f.level < level {
                f.level += 1;
                match f.level {
                    1 => events.push(Event::Letter { front: f.id.clone(), heat: f.heat }),
                    2 => {
                        f.watched = true;
                        events.push(Event::Watched { front: f.id.clone() });
                    }
                    3 if f.warrant.is_none() && f.calm_until <= day => {
                        f.warrant = Some(WARRANT_HOURS);
                        issued += 1;
                        events.push(Event::Warrant { front: f.id.clone(), hours: WARRANT_HOURS });
                    }
                    4 if f.calm_until <= day => {
                        // At 100 the police come now, once the stars allow it: a warrant that is already counting goes to zero.
                        if f.warrant.is_none() {
                            issued += 1;
                        }
                        f.warrant = Some(0);
                        events.push(Event::Warrant { front: f.id.clone(), hours: 0 });
                    }
                    _ => {}
                }
            }
            if f.level > level {
                f.level = level;
                if level < 2 {
                    f.watched = false;
                }
            }
        }
        self.police.warrants += issued;
    }

    /// Starts a raid on a front and plays its first stage at once.
    pub(crate) fn start_raid(&mut self, i: usize, sight: &Sight, events: &mut Vec<Event>) {
        let id = self.fronts[i].id.clone();
        self.fronts[i].warrant = None;
        self.police.raids.push(Raid { front: id, stage: 0, held: 0, leave_held: 0 });
        let k = self.police.raids.len() - 1;
        self.raid_stage(k, sight, events);
    }

    /// Plays the next stage of raid `k`. The loss is taken at carry-out when the player is away. Leaving closes the front.
    fn raid_stage(&mut self, k: usize, sight: &Sight, events: &mut Vec<Event>) {
        let raid = self.police.raids[k].clone();
        let Some(stage) = Stage::ALL.get(raid.stage as usize).copied() else { return };
        let Some(i) = self.front_index(&raid.front) else {
            self.police.raids.remove(k);
            return;
        };
        // The officers go in only once they stand at the door, for HOLD_HOURS at most: until then the raid waits.
        if stage == Stage::GoIn && !sight.crew_at_door.contains(&raid.front) && raid.held < HOLD_HOURS {
            self.police.raids[k].held += 1;
            return;
        }
        // Leave comes once the officers are back in their cars with the books: at once, and an hour later at most.
        if stage == Stage::Leave && !sight.crew_back.contains(&raid.front) && raid.leave_held < LEAVE_HOLD_HOURS {
            self.police.raids[k].leave_held += 1;
            return;
        }
        events.push(Event::Raid { front: raid.front.clone(), stage });
        let present = sight.player_at.as_deref() == Some(raid.front.as_str());
        match stage {
            Stage::GoIn if present => {
                events.push(Event::Stars { n: SEEN_STARS });
            }
            Stage::CarryOut if !present => self.raid_loss(i, events),
            Stage::Leave => {
                self.close_after_raid(i, events);
                self.police.raids.remove(k);
                return;
            }
            _ => {}
        }
        self.police.raids[k].stage += 1;
    }

    /// Leave for every raid whose officers are back in their cars with the books: the same moment as the drive-off, not an hour later.
    pub fn raid_back(&mut self, sight: &Sight) -> Vec<Event> {
        let mut events = Vec::new();
        for k in (0..self.police.raids.len()).rev() {
            let r = &self.police.raids[k];
            if Stage::ALL.get(r.stage as usize) == Some(&Stage::Leave) && sight.crew_back.contains(&r.front) {
                self.raid_stage(k, sight, &mut events);
            }
        }
        events
    }

    /// What a raid takes when nobody is there: the pools of the places that run into the front, and one day's takings.
    fn raid_loss(&mut self, i: usize, events: &mut Vec<Event>) {
        let id = self.fronts[i].id.clone();
        let mut dirty = 0;
        for r in self.routes.iter().filter(|r| r.to == id).cloned().collect::<Vec<_>>() {
            if let Some(p) = self.place_index(&r.from) {
                dirty += std::mem::take(&mut self.places[p].pool);
            } else if let Some(s) = self.stashes.iter().position(|s| s.id == r.from) {
                dirty += std::mem::take(&mut self.stashes[s].pool);
            }
        }
        self.books.taken += dirty;
        let clean = self.fronts[i].takings;
        events.push(Event::Seized { front: id, dirty, clean });
    }

    /// Two days closed, heat at 30, no warrant, and the routes into the front gone.
    fn close_after_raid(&mut self, i: usize, events: &mut Vec<Event>) {
        let day = self.day;
        let f: &mut Front = &mut self.fronts[i];
        f.closed_until = day + RAID_DAYS;
        f.heat = RAID_HEAT;
        f.level = level_of(f.heat);
        f.watched = false;
        f.warrant = None;
        let id = f.id.clone();
        let (gone, kept): (Vec<_>, Vec<_>) = self.routes.drain(..).partition(|r| r.to == id);
        self.routes = kept;
        for c in gone.iter().filter(|r| r.by_book).filter_map(|r| r.courier) {
            self.couriers.retain(|x| x.id != c);
        }
        events.extend(gone.into_iter().map(|r| Event::RouteGone { from: r.from, to: r.to }));
    }

    /// The hour's police work: raids in progress take their next stage, and warrants count down while the player has no stars.
    pub(crate) fn police_hour(&mut self, sight: &Sight, events: &mut Vec<Event>) {
        for k in (0..self.police.raids.len()).rev() {
            // Newest first, so a raid that leaves does not shift the ones still to play.
            self.raid_stage(k, sight, events);
        }
        if sight.stars > 0 || self.police.blocked_until > self.day {
            return;
        }
        for i in 0..self.fronts.len() {
            let f = &self.fronts[i];
            let busy = self.police.raids.iter().any(|r| r.front == f.id) || f.closed(self.day);
            let Some(hours) = f.warrant else { continue };
            if busy {
                continue;
            }
            if hours > 1 {
                self.fronts[i].warrant = Some(hours - 1);
            } else {
                self.start_raid(i, sight, events);
            }
        }
    }

    /// A chief's leak, and any raid it brings, which comes with no warning and adds two stars.
    pub(crate) fn chief_leak(&mut self, sight: &Sight, events: &mut Vec<Event>) {
        if self.police.leak == 0 || self.police.leak > self.day {
            return;
        }
        self.police.leak = 0;
        let biggest = (0..self.fronts.len()).max_by_key(|&i| (self.fronts[i].heat, self.fronts[i].takings));
        if let Some(i) = biggest {
            events.push(Event::Stars { n: SEEN_STARS });
            events.push(Event::Leak { front: self.fronts[i].id.clone() });
            self.start_raid(i, sight, events);
        }
    }

    /// Pays an officer at a front. Money goes from the dirty purse first, and the rest from `clean_available`, which the caller
    /// pays from the pocket or the account. Nothing is paid for a refusal.
    pub fn bribe(&mut self, officer: Officer, front: &str, officer_id: u32, stars: u32, clean_available: i64) -> Result<Bribe, Refusal> {
        let i = self.front_index(front).ok_or_else(|| Refusal::NoFront(front.into()))?;
        let day = self.day;
        match officer {
            Officer::Chief if self.police.warrants < 2 && !self.police.mission_done => return Err(Refusal::NotYet),
            Officer::Detective if self.fronts[i].heat < 60 => return Err(Refusal::NoDetective),
            _ => {}
        }
        let price = officer.price();
        let have = self.dirty + clean_available;
        if have < price {
            return Err(Refusal::Short { need: price, have });
        }
        let reported = officer == Officer::Patrol && self.police.bribed.iter().any(|(who, when)| *who == officer_id && *when == day);
        // A play may fix the next draw (`next_refusal`); otherwise the dice decide, as the offer says they do.
        let refused = self.next_refusal.take().unwrap_or_else(|| self.dice.percent(officer.refuse_pct(stars)));
        let outcome = if reported {
            Outcome::Reported
        } else if refused {
            Outcome::Refused
        } else {
            Outcome::Paid
        };
        let (dirty, clean) = if outcome == Outcome::Refused {
            (0, 0)
        } else {
            let dirty = split(price, self.dirty).0;
            self.dirty -= dirty;
            self.books.spent += dirty;
            (dirty, price - dirty)
        };
        let id = self.fronts[i].id.clone();
        let mut events = Vec::new();
        match (officer, outcome) {
            (Officer::Patrol, Outcome::Paid) => {
                self.police.bribed.push((officer_id, day));
                self.fronts[i].heat = (self.fronts[i].heat - 15).max(0);
                self.fronts[i].watched = false;
            }
            (Officer::Patrol, Outcome::Reported) => {
                events.push(Event::Stars { n: 1 });
            }
            (Officer::Detective, Outcome::Paid) => {
                let f = &mut self.fronts[i];
                f.heat = 20;
                f.watched = false;
                f.warrant = None;
                f.calm_until = day + 3;
            }
            (Officer::Detective, Outcome::Refused) => {
                self.fronts[i].heat = (self.fronts[i].heat + 20).min(100);
                events.push(Event::Stars { n: 1 });
            }
            (Officer::Chief, Outcome::Paid) => {
                for f in &mut self.fronts {
                    f.heat = 0;
                    f.warrant = None;
                    f.watched = false;
                }
                self.police.blocked_until = day + 5;
                // Fifteen chances in a hundred that it comes out, three days later.
                if self.dice.percent(15) {
                    self.police.leak = day + 3;
                }
            }
            _ => {}
        }
        self.warn(&mut events);
        events.push(Event::Bribe { officer, front: id, outcome, dirty, clean });
        Ok(Bribe { dirty, clean, outcome, events })
    }

    /// The player has done the mission "Regnskabet". The chief then talks to you.
    pub fn finish_mission(&mut self) {
        self.police.mission_done = true;
    }
}
