//! Couriers and routes. A route takes what is in a place's pool to a front, and washes what the front can take. A hired courier
//! drives at 10 and at 18 by itself, and one courier can drive two routes. The player may also drive a route at any time.

use crate::{Event, Laundry, Refusal, Sight, fronts::Front};
use serde::{Deserialize, Serialize};

/// Wages for each courier, each day, in clean money.
pub const WAGE: i64 = 60;
/// The hours a courier drives a route.
pub const RUN_HOURS: [u8; 2] = [10, 18];
/// How many routes one courier drives.
pub const ROUTES_PER_COURIER: usize = 2;
/// A patrol that sees a courier adds this much heat.
pub const SEEN_HEAT: i64 = 10;
/// A courier is stopped with this chance per run, when a patrol is near and the front's heat is above `STOP_HEAT`.
pub const STOP_PCT: u32 = 10;
pub const STOP_HEAT: i64 = 20;
/// A rival takes the bag with this chance per run, on a route from a tide place.
pub const RIVAL_PCT: u32 = 5;
/// The heat each route from a criminal place adds each day.
pub const ROUTE_HEAT: i64 = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Courier {
    pub id: u32,
    /// The day hired. A courier drives from the day after.
    pub hired: u32,
}

impl Courier {
    pub fn ready(&self, day: u32) -> bool {
        day > self.hired
    }
}

/// Where a bag is: with the courier on the road, or on the ground where the courier was knocked down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BagState {
    #[default]
    Carried,
    Ground,
}

/// The dirty money a courier carries on one route. It is washed at the front when it is delivered (`Laundry::deliver`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bag {
    pub id: u32,
    /// The place it left, and where what is not washed goes back to.
    pub from: String,
    /// The front it is taken to.
    pub front: String,
    pub dirty: i64,
    pub state: BagState,
    /// Whose money it is: the player who owns the place it left (see `stash::PLAYER`).
    #[serde(default = "crate::stash::player")]
    pub owner: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Route {
    /// A criminal place's id.
    pub from: String,
    /// A front's id.
    pub to: String,
    /// The hours a courier drives, from `RUN_HOURS`. Empty for a route the player drives.
    pub hours: Vec<u8>,
    /// The courier who drives it, if any.
    pub courier: Option<u32>,
    /// Planned by the bookkeeper: it is stopped when its front reaches the bookkeeper's highest heat.
    #[serde(default)]
    pub by_book: bool,
}

impl Laundry {
    pub fn courier(&self, id: u32) -> Option<&Courier> {
        self.couriers.iter().find(|c| c.id == id)
    }

    /// Hires a courier. The courier drives from tomorrow and costs `WAGE` a day.
    pub fn hire_courier(&mut self) -> u32 {
        let id = self.next_courier;
        self.next_courier += 1;
        self.couriers.push(Courier { id, hired: self.day });
        id
    }

    /// Lets a courier go. Its routes stay, but nobody drives them until another courier is given to them.
    pub fn let_go(&mut self, id: u32) {
        self.couriers.retain(|c| c.id != id);
        for r in self.routes.iter_mut().filter(|r| r.courier == Some(id)) {
            r.courier = None;
            r.hours.clear();
        }
    }

    /// Plans a route, and says why not when it cannot work. A route with a courier runs at the hours given; one without is
    /// the player's to drive. Returns its index.
    pub fn plan(&mut self, from: &str, to: &str, hours: &[u8], courier: Option<u32>) -> Result<usize, Refusal> {
        if self.stash(from).is_none() {
            let p = self.place(from).ok_or_else(|| Refusal::NoPlace(from.into()))?;
            if !p.owned {
                return Err(Refusal::NotOwned(p.name.clone()));
            }
        }
        let f = self.front(to).ok_or_else(|| Refusal::NoFront(to.into()))?;
        if f.closed(self.day) {
            return Err(Refusal::Closed(f.name.clone()));
        }
        if self.routes.iter().any(|r| r.from == from && r.to == to) {
            return Err(Refusal::Duplicate);
        }
        let mut hours: Vec<u8> = hours.to_vec();
        hours.sort_unstable();
        hours.dedup();
        match courier {
            None if !hours.is_empty() => return Err(Refusal::NoCourierForHours),
            Some(_) if hours.is_empty() => return Err(Refusal::NoHours),
            Some(_) if hours.iter().any(|h| !RUN_HOURS.contains(h)) => return Err(Refusal::BadHour),
            _ => {}
        }
        if let Some(id) = courier {
            let c = self.courier(id).ok_or(Refusal::NoCourier)?;
            if !c.ready(self.day) {
                return Err(Refusal::CourierNotReady);
            }
            if self.routes.iter().filter(|r| r.courier == Some(id)).count() >= ROUTES_PER_COURIER {
                return Err(Refusal::CourierBusy);
            }
        }
        self.routes.push(Route { from: from.into(), to: to.into(), hours, courier, by_book: false });
        Ok(self.routes.len() - 1)
    }

    pub fn unplan(&mut self, index: usize) {
        if index < self.routes.len() {
            self.routes.remove(index);
        }
    }

    /// Drives route `index` once: by a courier (`by_player` false) or by the player. Takes what the pool holds, up to the front's room.
    /// A patrol near a courier adds heat, and may stop the bag; a rival may take it from a tide place.
    pub fn run(&mut self, index: usize, by_player: bool, sight: &Sight) -> Vec<Event> {
        let Some(route) = self.routes.get(index).cloned() else { return Vec::new() };
        let idle = |why: Refusal| vec![Event::Idle { from: route.from.clone(), to: route.to.clone(), why }];
        if !by_player {
            match route.courier.and_then(|id| self.courier(id)) {
                None => return idle(Refusal::NoCourier),
                Some(c) if !c.ready(self.day) => return idle(Refusal::CourierNotReady),
                Some(_) => {}
            }
        }
        let Some(f) = self.front_index(&route.to) else {
            return idle(Refusal::NoPlace(route.to.clone()));
        };
        let Some(src) = self.source(&route.from) else {
            return idle(Refusal::NoPlace(route.from.clone()));
        };
        if !src.owned {
            return idle(Refusal::NotOwned(src.name.clone()));
        }
        if self.fronts[f].closed(self.day) {
            return idle(Refusal::Closed(self.fronts[f].name.clone()));
        }
        let room = self.fronts[f].room(self.day);
        let amount = src.pool.min(room);
        if amount <= 0 {
            return idle(if room <= 0 { Refusal::Full(self.fronts[f].name.clone()) } else { Refusal::Empty });
        }
        self.source_take(&route.from, amount);
        let front_id = self.fronts[f].id.clone();
        // A courier's bag stays on the road until it is delivered; the player's own route is washed at once.
        let bag = (!by_player).then(|| {
            self.last_bag += 1;
            self.last_bag
        });
        let mut events = vec![Event::Sent { from: route.from.clone(), to: route.to.clone(), dirty: amount, courier: !by_player, bag }];
        self.today.sent += amount;
        if !by_player && sight.patrols.contains(&front_id) {
            let stop_chance = self.fronts[f].heat > STOP_HEAT;
            self.fronts[f].heat = (self.fronts[f].heat + SEEN_HEAT).min(100);
            events.push(Event::Seen { front: front_id.clone() });
            if stop_chance && self.dice.percent(STOP_PCT) {
                self.books.taken += amount;
                events.push(Event::Stopped { front: front_id, dirty: amount });
                return events;
            }
        }
        if src.tide && self.dice.percent(RIVAL_PCT) {
            self.books.taken += amount;
            events.push(Event::Rival { front: front_id, dirty: amount });
            return events;
        }
        match bag {
            Some(id) => self.bags.push(Bag {
                id,
                from: route.from.clone(),
                front: front_id,
                dirty: amount,
                state: BagState::Carried,
                owner: crate::stash::PLAYER.into(),
            }),
            None => {
                let (clean, loss) = self.wash(f, amount);
                events.push(Event::Washed { front: self.fronts[f].id.clone(), dirty: amount, clean, loss });
            }
        }
        events
    }

    /// The hour's courier runs, for those routes that are due at `hour`.
    pub(crate) fn courier_runs(&mut self, hour: u8, sight: &Sight, events: &mut Vec<Event>) {
        for i in 0..self.routes.len() {
            if self.routes[i].courier.is_some() && self.routes[i].hours.contains(&hour) {
                events.extend(self.run(i, false, sight));
            }
        }
    }

    /// Routes that bring dirty money into a front each day, and so add heat.
    pub(crate) fn routes_into(&self, front: &Front) -> i64 {
        self.routes
            .iter()
            .filter(|r| r.to == front.id && (self.stash(&r.from).is_some() || self.place(&r.from).is_some_and(|p| p.owned)))
            .count() as i64
    }

    /// Wages for the couriers we have. Clean money.
    pub(crate) fn wages(&self) -> i64 {
        WAGE * self.couriers.len() as i64
    }
}

impl Laundry {
    fn take_bag(&mut self, id: u32) -> Option<Bag> {
        let k = self.bags.iter().position(|b| b.id == id)?;
        Some(self.bags.remove(k))
    }

    /// Puts money back where it came from: its place's pool, or the purse when that place is gone.
    fn give_back(&mut self, from: &str, amount: i64) {
        if amount <= 0 {
            return;
        }
        if !self.source_give(from, amount) {
            self.dirty += amount;
        }
    }

    /// The bag reaches its front. It is washed there as far as the front has room and is open; the rest goes back to its place.
    /// A bag that is not there (a stopped run, or one already settled) does nothing.
    pub fn deliver(&mut self, id: u32) -> Vec<Event> {
        let mut events = Vec::new();
        let Some(bag) = self.take_bag(id) else { return events };
        let Some(f) = self.front_index(&bag.front) else {
            self.give_back(&bag.from, bag.dirty);
            return events;
        };
        if self.fronts[f].closed(self.day) {
            self.give_back(&bag.from, bag.dirty);
            return events;
        }
        let amount = self.fronts[f].room(self.day).clamp(0, bag.dirty);
        self.give_back(&bag.from, bag.dirty - amount);
        if amount > 0 {
            let (clean, loss) = self.wash(f, amount);
            events.push(Event::Washed { front: self.fronts[f].id.clone(), dirty: amount, clean, loss });
        }
        events
    }

    /// The courier gave up before the front: the bag goes back to its place, undelivered. Nothing is washed.
    pub fn return_bag(&mut self, id: u32) -> Vec<Event> {
        let Some(bag) = self.take_bag(id) else { return Vec::new() };
        self.give_back(&bag.from, bag.dirty);
        vec![Event::Returned { from: bag.from, dirty: bag.dirty }]
    }

    /// The courier was knocked down or robbed: the bag lies on the ground where it stands, until it is picked up or lost.
    pub fn drop_bag(&mut self, id: u32) {
        if let Some(b) = self.bags.iter_mut().find(|b| b.id == id) {
            b.state = BagState::Ground;
        }
    }

    /// The player picks the bag up: its money is in the purse now. Returns how much.
    pub fn pick_up(&mut self, id: u32) -> i64 {
        match self.take_bag(id) {
            Some(b) => {
                self.dirty += b.dirty;
                b.dirty
            }
            None => 0,
        }
    }

    /// A stranger takes the bag and gets away with it: the money is gone. Returns how much.
    pub fn lose_bag(&mut self, id: u32) -> i64 {
        match self.take_bag(id) {
            Some(b) => {
                self.books.taken += b.dirty;
                b.dirty
            }
            None => 0,
        }
    }

    /// After loading a game: a bag on the road counts as delivered, a bag on the ground goes back to its place's pool.
    pub fn restore_bags(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        for bag in self.bags.clone() {
            match bag.state {
                BagState::Carried => events.extend(self.deliver(bag.id)),
                BagState::Ground => {
                    self.take_bag(bag.id);
                    self.give_back(&bag.from, bag.dirty);
                }
            }
        }
        events
    }
}
