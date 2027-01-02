//! Dirty money. Money from a crime is dirty and sits in its own purse. It is not paid into the account. It is washed, once, at a front
//! the player owns, and 30 % of it is lost. Five criminal places make it each day; couriers carry it to fronts; the police keep
//! the heat of each front, and raid it when the heat is too high.
//!
//! Without the feature `game` this is plain rules, quick to test: [`Laundry`] holds every amount, and each step returns [`Event`]s.
//! The plugin (feature `game`) reads the messages of the other crates and sends the notices, the phone page "The Books" and the
//! police. See `docs/LAUNDRY.md` for what the other crates must send.

pub mod books;
pub mod couriers;
pub mod dice;
pub mod fronts;
pub mod places;
#[cfg(feature = "game")]
pub mod plugin;
pub mod police;
pub mod purse;
pub mod stash;
#[cfg(test)]
mod tests;
pub mod ways;
/// Generated: headings of pi are written as the literal the city gave.
#[allow(clippy::approx_constant)]
mod ways_table;

pub use couriers::{Bag, BagState, Courier, Route};
pub use dice::Dice;
pub use fronts::{Business, Front};
pub use places::Place;
pub use police::{Bribe, Officer, Outcome, Police, Raid, Stage};
pub use purse::Use;

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The seed of a new game. The same seed gives the same days.
pub const DEFAULT_SEED: u64 = 0x0C17_1A0D;

/// What the police and the streets can see this hour or day. Names are ids of fronts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sight {
    /// The player's stars (the wanted level of `oc-contract`).
    pub stars: u32,
    /// The front the player stands in, if any.
    pub player_at: Option<String>,
    /// Fronts where the player, with stars, is near enough for a tip.
    pub near: Vec<String>,
    /// Fronts where a patrol officer is near a courier.
    pub patrols: Vec<String>,
    /// Fronts where a raid's officers stand at the door, ready to go in (see `police.rs`, [`HOLD_HOURS`](police::HOLD_HOURS)).
    pub crew_at_door: Vec<String>,
    /// Fronts where a raid's officers are back in their cars with the books: the car leaves at once (see `police.rs`).
    pub crew_back: Vec<String>,
}

/// Running totals, for the tests and the phone page. Every dollar of dirty money is in one of: the purse, a pool, or one of these.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Books {
    /// Dirty money made: production and robberies that were added.
    pub made: i64,
    /// Dirty money spent from the purse: key money, bribes, and purchases.
    pub spent: i64,
    /// Dirty money the police, a rival or a raid took.
    pub taken: i64,
    /// Dirty money washed.
    pub washed: i64,
    /// What the washes lost: 30 %.
    pub loss: i64,
    /// Clean money the washes paid out.
    pub clean: i64,
}

/// The whole of the laundry: one value to save, and the steps that move it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Laundry {
    pub dice: Dice,
    /// The current day, counted from 0 in a new game.
    pub day: u32,
    /// The dirty purse. The wallet keeps it (`Wallet.dirty`): the plugin copies it in and out each frame, so it is not saved twice.
    #[serde(skip)]
    pub dirty: i64,
    /// Whose purse this is: the local player today (see `stash::PLAYER`). Stashes and bags name their owners too.
    #[serde(default = "stash::player")]
    pub purse_owner: String,
    /// A play may fix whether the next bribe is refused (`true`) or paid (`false`). Never saved.
    #[serde(skip)]
    pub next_refusal: Option<bool>,
    pub places: Vec<Place>,
    pub fronts: Vec<Front>,
    pub routes: Vec<Route>,
    pub couriers: Vec<Courier>,
    pub next_courier: u32,
    pub police: Police,
    pub books: Books,
    /// The hideouts that were cleared, by id. Their places can be taken over.
    pub cleared: BTreeSet<String>,
    /// The car barn's cars today: the day, and how many were counted.
    pub barn_today: (u32, u32),
    /// The bags the couriers carry: dirty money on the road. Each dollar is in one place: here, a pool, the purse or the books.
    pub bags: Vec<Bag>,
    /// The last bag number given.
    pub last_bag: u32,
    /// Whether the player has been told how dirty money is washed: the first time it is carried. Saved, so it is told once.
    pub told_first: bool,
    /// Stashes: homes the player owns, with dirty money kept in them. Saved.
    pub stashes: Vec<stash::Stash>,
    /// The bookkeeper, once hired. Saved.
    pub bookkeeper: Option<stash::Bookkeeper>,
    /// What happened today, for the day book. Reset each morning.
    pub today: stash::DayBook,
}

impl Default for Laundry {
    fn default() -> Self {
        Self::new(DEFAULT_SEED)
    }
}

impl Laundry {
    pub fn new(seed: u64) -> Self {
        Laundry {
            dice: Dice(seed),
            day: 0,
            dirty: 0,
            purse_owner: stash::PLAYER.into(),
            next_refusal: None,
            places: places::catalogue(),
            fronts: Vec::new(),
            routes: Vec::new(),
            couriers: Vec::new(),
            next_courier: 1,
            police: Police::default(),
            books: Books::default(),
            cleared: BTreeSet::new(),
            barn_today: (0, 0),
            bags: Vec::new(),
            last_bag: 0,
            told_first: false,
            stashes: Vec::new(),
            bookkeeper: None,
            today: stash::DayBook::default(),
        }
    }

    /// Dirty money from a robbery, a theft or a sale. Nothing is paid for it here.
    pub fn add_dirty(&mut self, amount: i64) {
        if amount > 0 {
            self.dirty += amount;
            self.books.made += amount;
        }
    }

    /// A new game day: yesterday's heat is settled, wages are due, production goes into the pools, and a chief's leak may come.
    pub fn day(&mut self, sight: &Sight) -> Vec<Event> {
        let mut events = Vec::new();
        self.settle_heat(sight, &mut events);
        self.warn(&mut events);
        self.day += 1;
        self.today = stash::DayBook { day: self.day, ..Default::default() };
        self.returns(&mut events);
        self.pay_tills(&mut events);
        let wages = self.wages() + self.guard_wages() + self.book_wage();
        self.today.wages += wages;
        if wages > 0 {
            events.push(Event::Wages { amount: wages });
        }
        self.produce(&mut events);
        self.plan_books(&mut events);
        self.chief_leak(sight, &mut events);
        events
    }

    /// One game hour, from 0 to 23. Hired couriers drive their routes at 10 and at 18; warrants count down and raids take their
    /// next stage.
    pub fn hour(&mut self, hour: u8, sight: &Sight) -> Vec<Event> {
        let mut events = Vec::new();
        self.courier_runs(hour, sight, &mut events);
        self.police_hour(sight, &mut events);
        self.warn(&mut events);
        events
    }
}

/// What happened, for the notices, the police and the account. `Wages` and `Washed` clean money are paid by the plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A criminal place is ours.
    Owned { place: String, name: String },
    /// Today's production into a pool. `full` when the pool is at its ceiling.
    Produced { place: String, amount: i64, full: bool },
    /// A wash: `clean` goes to the account at once.
    Washed { front: String, dirty: i64, clean: i64, loss: i64 },
    /// Dirty money put through the books at a front: `clean` waits in its till until `Paid` (the next morning).
    Put { front: String, dirty: i64, clean: i64, loss: i64 },
    /// A front's till is paid out into the account.
    Paid { front: String, clean: i64 },
    /// A route starts: a courier or the player drives it with `dirty` in the bag. The world acts it out where the player can see it.
    /// `bag` is the courier's bag, which stays on the road until it is delivered; the player's own route has none and washes at once.
    Sent { from: String, to: String, dirty: i64, courier: bool, bag: Option<u32> },
    /// A patrol stopped a courier and took the bag.
    Stopped { front: String, dirty: i64 },
    /// A rival took the bag.
    Rival { front: String, dirty: i64 },
    /// A courier gave up before the front: the bag went back to its place, undelivered. Nothing was washed.
    Returned { from: String, dirty: i64 },
    /// A patrol saw a courier. Heat +10.
    Seen { front: String },
    /// A route did not run, and why.
    Idle { from: String, to: String, why: Refusal },
    /// Heat reached 40: a letter from the tax office.
    Letter { front: String, heat: i64 },
    /// Heat reached 60: a plain car outside by day, and a detective at the door.
    Watched { front: String },
    /// Heat reached 80 (two hours), or 100 (`hours` 0: now).
    Warrant { front: String, hours: u8 },
    /// A tip came in, and the heat went up by 10.
    Tip { front: String },
    /// One stage of a raid. The police act it out, one hour apart.
    Raid { front: String, stage: Stage },
    /// What a raid took while the player was away: the pools of the routes into the front (dirty), and one day's takings (clean,
    /// which the economy must take out of today's takings).
    Seized { front: String, dirty: i64, clean: i64 },
    /// Stars for the police to add to the player.
    Stars { n: u32 },
    /// A route is gone, because its front was raided or sold.
    RouteGone { from: String, to: String },
    /// Wages for the couriers for today. Clean money.
    Wages { amount: i64 },
    /// A chief's leak: a raid with no warning.
    Leak { front: String },
    /// An officer was paid, refused, or reported the player.
    Bribe { officer: Officer, front: String, outcome: Outcome, dirty: i64, clean: i64 },
    /// The group came back to a place with no guard: it is theirs again, and its pool is gone.
    Back { place: String, name: String, lost: i64 },
    /// The books were burned at a front, for `clean` money.
    Burned { front: String, clean: i64 },
    /// An officer searched the pocket, and took this much dirty money.
    Searched { dirty: i64 },
    /// The bookkeeper stopped a front at its highest heat: its routes there are moved on.
    Halted { front: String, heat: i64 },
}

/// Why something cannot be done. [`Refusal::text`] says it in plain words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    NoPlace(String),
    NotOwned(String),
    NotYours(String),
    AlreadyOwned,
    NotCleared,
    NoKeyMoney { need: i64, have: i64 },
    NoFitOut { need: i64, have: i64 },
    NoFront(String),
    Closed(String),
    Full(String),
    Empty,
    NothingToWash,
    Short { need: i64, have: i64 },
    NotWithDirty(Use),
    Duplicate,
    NoCourierForHours,
    NoHours,
    BadHour,
    NoCourier,
    CourierNotReady,
    CourierBusy,
    NotYet,
    NoDetective,
    NoWarrant,
    NothingToStore,
    AlreadyHired,
    BadWage,
    NoBookkeeper,
}

impl Refusal {
    /// The words the player reads. Dry and friendly.
    pub fn text(&self) -> String {
        match self {
            Refusal::NoPlace(id) => format!("There is no place called {id}."),
            Refusal::NotOwned(name) => format!("{name} is not yours yet."),
            Refusal::AlreadyOwned => "You already run this place.".into(),
            Refusal::NotCleared => "Somebody still holds it. Drive them out first: it is marked on the map.".into(),
            Refusal::NoKeyMoney { need, have } => {
                format!("The key money is {}, all in dirty cash. You have {}.", dollars(*need), dollars(*have))
            }
            Refusal::NoFitOut { need, have } => {
                format!("The fit-out is {}, in clean money. You have {}.", dollars(*need), dollars(*have))
            }
            Refusal::NoFront(name) => format!("{name} is not a business you own."),
            Refusal::NotYours(name) => format!("{name} is not yours."),
            Refusal::Closed(name) => format!("{name} is closed after a raid for now."),
            Refusal::Full(name) => format!("{name} has used up its wash for today. Try tomorrow."),
            Refusal::Empty => "Nothing in the pool to collect.".into(),
            Refusal::NothingToWash => "There is no dirty money to wash.".into(),
            Refusal::Short { need, have } => format!("That needs {}. You have {}.", dollars(*need), dollars(*have)),
            Refusal::NotWithDirty(u) => match purse::USES.iter().find(|(x, _, _)| x == u) {
                Some((_, _, why)) => (*why).to_string(),
                None => "Not with that.".into(),
            },
            Refusal::Duplicate => "That route is already planned.".into(),
            Refusal::NoCourierForHours => "Only a courier runs at set hours. Hire one, or drive it yourself.".into(),
            Refusal::NoHours => "A courier needs at least one hour: 10 or 18.".into(),
            Refusal::BadHour => "A courier drives at 10 or at 18.".into(),
            Refusal::NoCourier => "No courier is on that route.".into(),
            Refusal::CourierNotReady => "The courier starts tomorrow.".into(),
            Refusal::CourierBusy => "That courier already drives two routes.".into(),
            Refusal::NotYet => "The chief will not talk yet. Two warrants, or the mission first.".into(),
            Refusal::NoDetective => "No detective will come until the heat is at 60.".into(),
            Refusal::NoWarrant => "Nothing to burn yet. The books are only worth burning once a warrant is out.".into(),
            Refusal::NothingToStore => "There is no dirty money in the purse to put away.".into(),
            Refusal::AlreadyHired => "You already have a bookkeeper.".into(),
            Refusal::BadWage => "A bookkeeper asks between $60 and $400 a day.".into(),
            Refusal::NoBookkeeper => "Nobody keeps the books for you yet.".into(),
        }
    }
}

/// Whole dollars with a comma: `$1,234`.
pub fn dollars(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::from(if n < 0 { "-$" } else { "$" });
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}
