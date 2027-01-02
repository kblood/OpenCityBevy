//! Residents on their way: the ones out walking near the player, handed to the street as visitors.
//!
//! A visitor appears where their walk is at that hour, walks the town's pavement to the door of where they go, and goes in there.
//! A resident who has just come out of their door appears in the doorway and walks out of it. Nothing is stored: the same number at
//! the same day and hour is the same walk every time.

use crate::{
    day::{Leg, Where, where_is},
    near::{Near, hour_for},
    people::{roll, salt},
    world::{Kind, Lives, Place, WALK},
};
use glam::Vec2;
use oc_people::{
    population::{Tally, Visitor},
    streets::Streets,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The town a point is in: 0 Port Wren, 1 Larkhaven.
pub fn town_at(p: Vec2) -> usize {
    oc_city::outland::larkhaven(p).is_some() as usize
}
/// How far from the player residents are looked for.
pub const RING: f32 = 95.0;
/// Within this many metres of their door, a walker has only just come out of it.
const OUT: f32 = 2.5;
/// How many minutes ahead a frightened visitor is looked for on their way.
const AHEAD: u32 = 120;
/// How far from a drawn door a place's own door may be, metres: the game's interior door it is taken to be.
const DRAWN_NEAR: f32 = 15.0;
/// The 45 seconds, in hours, with no door event after which the next new person is one.
const FALLBACK: f32 = 45.0 / 3600.0;

/// The rush hours, when one new person in two is a door event rather than one in three.
fn rush(h: f32) -> bool {
    (6.5..9.0).contains(&h) || (16.5..19.0).contains(&h)
}
/// A newcomer is born this far on foot from the door they go in at, metres, and at least this far from the player.
const ARRIVE_MIN: f32 = 40.0;
const ARRIVE_MAX: f32 = 90.0;
const BORN_FROM: f32 = 60.0;
/// A door is one the player can be near: within this many metres of them.
const DOOR_NEAR: f32 = 60.0;
/// A walk out of a door near the player is taken up for this many hours after the plan's own start (15 minutes): the resident comes out then.
const DEPART: f32 = 0.25;
/// Each indoor place of either town with its door in the game: the point outside the door and the point inside.
/// Places with no interior door in the game (the houses without one) are left out, and a visitor there stands and goes.
pub fn drawn_doors(lives: &Lives) -> HashMap<u32, (Vec2, Vec2)> {
    let doors = oc_interiors::doors::doors(&oc_interiors::rooms());
    let mut map = HashMap::new();
    for place in lives.places.iter().filter(|p| p.kind.indoors()) {
        let nearest = doors.iter().map(|d| (d, d.middle.distance(place.door))).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((d, _)) = nearest.filter(|(_, gap)| *gap <= DRAWN_NEAR) {
            let step = Vec2::new(0.0, d.out);
            map.insert(place.id, (d.middle + step, d.middle - step));
        }
    }
    map
}

/// A newcomer's trip: born at `birth`, walking `route` to `door` from hour `start`, for `hours`.
#[derive(Clone, Debug)]
pub struct Arrival {
    pub start: f32,
    pub hours: f32,
    pub birth: Vec2,
    pub route: Vec<u32>,
    pub door: (Vec2, Vec2),
    pub yard: Vec<Vec2>,
    /// The home they walk into.
    pub place: u32,
}

/// The door of a place: the game's interior door where it draws one, else the house's own wall, which is walked to and not into.
pub(crate) fn door_at(doors: &HashMap<u32, (Vec2, Vec2)>, lives: &Lives, id: u32) -> Option<(Vec2, Vec2)> {
    door_at_with(doors, lives, id, lives.street_shown)
}

/// [`door_at`] with the street doors' gate given. Off: the rule from before the street doors (the drawn door, else the house's own
/// wall point for a house with a facade), exactly as the game had it. On: the street door of a home that has one; otherwise
/// nothing, so that nobody is seen to come out of a home with no door.
pub(crate) fn door_at_with(doors: &HashMap<u32, (Vec2, Vec2)>, lives: &Lives, id: u32, shown: bool) -> Option<(Vec2, Vec2)> {
    doors.get(&id).copied().or_else(|| {
        let p = lives.place(id);
        if !shown {
            return p.facade.is_some().then_some((p.door, p.door));
        }
        // A home with a known entrance: the export's door, which its residents use in place of a street door.
        if let Some(k) = lives.known_doors.get(&id) {
            return Some(*k);
        }
        // A home's street door (see `oc_lives::entrances`): the walk ends outside it, and they go in through it.
        if let Some(e) = p.street.and_then(|i| lives.doors.get(i as usize)) {
            return Some((e.outside(), e.inside()));
        }
        // A home with no known entrance keeps the door it had before the street doors; it is used only while nobody sees it (see `unseen`).
        (p.kind == Kind::Home && p.facade.is_some()).then_some((p.door, p.door))
    })
}

/// The residents' feed for the street: who is walking near the player at the city's day and hour.
pub struct Residents {
    pub lives: Lives,
    near: Near,
    /// Each place's door in the city: the point outside it and the point inside. Places without one are not in it.
    pub doors: HashMap<u32, (Vec2, Vec2)>,
    /// The last question asked: where the player was, the day and the hour.
    pub last: Option<(Vec2, u32, f32)>,
    /// Debug: no resident comes into the street while this is set (the costs runs with and without them).
    pub off: bool,
    /// Newcomers on their way: by number, the trip is under way from `start` for `hours` (see [`Arrival`]).
    arrival: BTreeMap<u32, Arrival>,
    /// The pavement nodes of a town that are 40-90 m on foot from a door's node, by town and node: worked out once.
    birth_nodes: BTreeMap<(usize, usize), Vec<usize>>,
    /// Residents the player has been near: their days are theirs for good.
    met: HashSet<u32>,
    /// The hour of the last door event seen; with none for 45 seconds, the next new person is one.
    last_event: Option<f32>,
    /// Residents whose day has been moved, by hours: picked once, when they were due out of a door near the player.
    pub shifts: BTreeMap<u32, f32>,
    /// The homes without a known entrance whose door somebody sees now, by place. Set by the game each frame; none by default.
    pub watched: HashSet<u32>,
    /// Residents held at their door while it is watched, by the hour their walk stands at.
    held: BTreeMap<u32, f32>,
    /// Residents who have come out of their door this day, by (day, number): once a day, and their day is not moved for it.
    departed: BTreeSet<(u32, u32)>,
    /// The diagnostic counts of each hour (OC_CHAIN).
    pub tally: Tally,
}

impl Residents {
    pub fn new(lives: Lives) -> Residents {
        Residents {
            lives,
            near: Near::new(),
            doors: HashMap::new(),
            last: None,
            off: false,
            shifts: BTreeMap::new(),
            arrival: BTreeMap::new(),
            birth_nodes: BTreeMap::new(),
            met: HashSet::new(),
            last_event: None,
            watched: HashSet::new(),
            held: BTreeMap::new(),
            departed: BTreeSet::new(),
            tally: Tally::default(),
        }
    }

    /// The homes whose door is drawn from nothing but the house itself, with their door point: the ones [`Residents::watched`] is
    /// worked out for. Only with the street doors' gate on; with it off, every home is as it was before them.
    pub fn unseen_doors(&self) -> Vec<(u32, Vec2)> {
        (0..self.lives.places.len() as u32).filter(|&id| self.unseen(id)).map(|id| (id, self.lives.place(id).door)).collect()
    }

    /// A home with no known entrance: its door is used only while nobody sees it.
    fn unseen(&self, id: u32) -> bool {
        let p = self.lives.place(id);
        self.lives.street_shown
            && p.kind == Kind::Home
            && p.street.is_none()
            && !self.doors.contains_key(&id)
            && !self.lives.known_doors.contains_key(&id)
            && p.facade.is_some()
    }

    /// Whether a resident leaving `from` is held in: at the door of an unseen home that somebody sees. Held residents keep the hour
    /// their walk stood at, so they stay at the door and come out once it is no longer seen.
    fn held(&mut self, n: u32, from: u32, along: f32, h: f32) -> bool {
        if along > OUT || !self.unseen(from) || !self.watched.contains(&from) {
            self.held.remove(&n);
            return false;
        }
        let t0 = *self.held.entry(n).or_insert_with(|| hour_for(&self.shifts, n, h));
        self.shifts.insert(n, h - t0);
        true
    }

    /// The residents out of doors near `centre`, not standing at a door: (number, where, walking from, walking to, metres along).
    fn walking(&mut self, centre: Vec2, day: u32, hour: f32) -> Vec<(u32, Vec2, u32, u32, f32)> {
        let numbers = self.near.near_point(&self.lives, &self.shifts, centre, RING, day, hour);
        numbers
            .into_iter()
            .filter_map(|n| match where_is(&self.lives, &self.lives.resident(n), day, hour_for(&self.shifts, n, hour)) {
                Where::Walking { from, to, at, along, .. } => Some((n, at, from, to, along)),
                _ => None,
            })
            .collect()
    }

    /// The door of a place (see [`door_at`]).
    fn door(&self, id: u32) -> Option<(Vec2, Vec2)> {
        door_at(&self.doors, &self.lives, id)
    }

    /// A home with no door: nobody comes out of it or goes into it in the street.
    fn hidden(&self, id: u32) -> bool {
        self.lives.street_shown && self.lives.place(id).kind == Kind::Home && self.door(id).is_none()
    }

    /// The diagnostic line of each hour (OC_CHAIN): what the plans want in the hour that begins, and where the player stands.
    fn chain(&mut self, centre: Vec2, day: u32, hour: f32) {
        let Some((done, counts)) = self.tally.turn(hour) else { return };
        let homes60 = self.lives.places.iter().filter(|p| p.door.distance(centre) <= 60.0).count();
        eprintln!("CHAIN feed hour {done} player {:.0},{:.0} homes60 {homes60} {counts}", centre.x, centre.y);
        let start = hour.rem_euclid(24.0).floor();
        let (lives, plans) = (&self.lives, self.near.plans_for(&self.lives, day));
        let (mut wanted_out, mut wanted_in, mut trips120) = (0, 0, 0);
        for (_, it) in plans {
            let mut near = false;
            for l in it.legs.iter().filter(|l| l.walk) {
                let (from, to) = (lives.place(l.start).door, lives.place(l.end).door);
                near |= from.distance(centre) <= 120.0;
                if (start..start + 1.0).contains(&l.from) {
                    wanted_out += usize::from(from.distance(centre) <= 120.0);
                    wanted_in += usize::from(to.distance(centre) <= 120.0);
                }
            }
            trips120 += usize::from(near);
        }
        self.tally.add("wanted_out", wanted_out);
        self.tally.add("wanted_in", wanted_in);
        self.tally.add("trips120", trips120);
    }

    /// The new person, if any, this call: at most one. A resident the player has never been near, with a trip out of, or home to, a
    /// door within 60 m of them: the trip nearest the hour is taken and their day is moved so that it is now. One in two at the rush
    /// hours, else one in three; with `force` the first one takes it, whatever the roll. Nobody after dark. Their day is theirs from then on.
    fn picks(&mut self, centre: Vec2, day: u32, hour: f32, force: bool) {
        let town = town_at(centre);
        let h = hour.rem_euclid(24.0);
        if !(6.0..22.0).contains(&h) {
            return;
        }
        let share = if rush(h) { 2 } else { 3 };
        let (lives, doors, seed) = (&self.lives, &self.doors, self.lives.seed);
        let near_door =
            |id: u32| lives.place(id).town == town && door_at(doors, lives, id).is_some_and(|(out, _)| out.distance(centre) <= DOOR_NEAR);
        let mut pick: Option<(u32, f32, Option<Arrival>)> = None;
        let plans = self.near.plans_for(lives, day);
        for (n, it) in plans {
            if self.met.contains(n) || self.shifts.contains_key(n) || self.arrival.contains_key(n) {
                continue;
            }
            if !force && !roll(seed, *n, salt::SHIFT).is_multiple_of(share) {
                continue;
            }
            // The trip out of, or home to, a near door that is nearest the hour.
            let mut best: Option<(f32, Leg, bool)> = None;
            for l in it.legs.iter().filter(|l| l.walk) {
                let arrival = if near_door(l.start) {
                    false
                } else if near_door(l.end) {
                    true
                } else {
                    continue;
                };
                let dist = (l.from - h).abs();
                if best.as_ref().is_none_or(|b| dist < b.0) {
                    best = Some((dist, *l, arrival));
                }
            }
            let Some((_, leg, arrival)) = best else { continue };
            let shift = h - leg.from;
            if !arrival {
                pick = Some((*n, shift, None));
                break;
            }
            // Home from somewhere else: a newcomer born out of sight, 40-90 m on foot from the door, walks in.
            let dest = lives.place(leg.end);
            let Some(door) = door_at(doors, lives, leg.end) else { continue };
            let t = lives.town(leg.end);
            let spots = self
                .birth_nodes
                .entry((dest.town, dest.node))
                .or_insert_with(|| (0..t.node_count()).filter(|&i| (ARRIVE_MIN..=ARRIVE_MAX).contains(&t.metres(i, dest.node))).collect());
            let spots: Vec<usize> = spots.iter().copied().filter(|&i| t.node_at(i).distance(centre) >= BORN_FROM).collect();
            if spots.is_empty() {
                continue;
            }
            let at = spots[roll(seed, *n, salt::ARRIVE + 1) as usize % spots.len()];
            let Some(route) = t.links(at, dest.node).filter(|r| !r.is_empty()) else { continue };
            let hours = t.metres(at, dest.node) / (WALK * 3600.0);
            let arrival = Arrival { start: h, hours, birth: t.node_at(at), route, door, yard: dest.yard.clone(), place: leg.end };
            pick = Some((*n, shift, Some(arrival)));
            break;
        }
        if let Some((n, shift, arrival)) = pick {
            self.tally.add(if arrival.is_some() { "picked_in" } else { "picked_out" }, 1);
            self.shifts.insert(n, shift);
            if let Some(a) = arrival {
                self.arrival.insert(n, a);
            }
            self.near.forget();
        }
    }

    /// The newcomers born now: each walks from its birth point to its door while its walk lasts; the crowd takes them once.
    fn arrivals(&self, h: f32, walking: &HashSet<u32>) -> Vec<Visitor> {
        self.arrival
            .iter()
            .filter(|(n, a)| !walking.contains(n) && (h - a.start).rem_euclid(24.0) <= a.hours + 0.1)
            .filter(|(_, a)| !(self.unseen(a.place) && self.watched.contains(&a.place)))
            .map(|(n, a)| Visitor {
                number: *n,
                seed: roll(self.lives.seed, *n, salt::LOOK),
                at: a.birth,
                route: a.route.clone(),
                door: Some(a.door),
                yard: a.yard.clone(),
                glass: false,
                leaving: false,
            })
            .collect()
    }

    /// Residents whose walk out of a door near the player starts now (within [`DEPART`] of the plan's start): they come out of it in
    /// sight, on the walk their plan has. Their day is not moved and they are not "met" by this, so each one can come out once a day
    /// whoever has been near them before.
    fn departures(&mut self, centre: Vec2, day: u32, h: f32) -> Vec<Visitor> {
        let town = town_at(centre);
        let (lives, doors) = (&self.lives, &self.doors);
        let near_door =
            |id: u32| lives.place(id).town == town && door_at(doors, lives, id).is_some_and(|(out, _)| out.distance(centre) <= DOOR_NEAR);
        // A home with no known entrance whose door somebody sees now: nobody comes out of it (as in `visitor`).
        let watched_unseen = |id: u32| {
            let p = lives.place(id);
            lives.street_shown
                && p.kind == Kind::Home
                && p.street.is_none()
                && !doors.contains_key(&id)
                && !lives.known_doors.contains_key(&id)
                && self.watched.contains(&id)
        };
        let mut out = Vec::new();
        for (n, it) in self.near.plans_for(lives, day) {
            if self.departed.contains(&(day, *n)) {
                self.tally.add("dep_done_today", 1);
                continue;
            }
            for l in it.legs.iter().filter(|l| l.walk && l.from <= h && h < l.from + DEPART) {
                if !near_door(l.start) {
                    continue;
                }
                if lives.place(l.end).town != town {
                    self.tally.add("dep_other_town", 1);
                    continue;
                }
                if watched_unseen(l.start) || watched_unseen(l.end) {
                    self.tally.add("dep_unseen_watched", 1);
                    continue;
                }
                let (origin, dest) = (lives.place(l.start), lives.place(l.end));
                let Some(route) = lives.town(l.start).links(origin.node, dest.node).filter(|r| !r.is_empty()) else {
                    self.tally.add("dep_no_route", 1);
                    continue;
                };
                let Some(door) = door_at(doors, lives, l.start) else {
                    self.tally.add("dep_no_door", 1);
                    continue;
                };
                self.tally.add("dep_out", 1);
                out.push(Visitor {
                    number: *n,
                    seed: roll(lives.seed, *n, salt::LOOK),
                    at: door.1,
                    route,
                    door: Some(door),
                    yard: origin.yard.clone(),
                    glass: Self::is_glass(&origin.archetype),
                    leaving: true,
                });
                break;
            }
        }
        out
    }

    /// Whether a place's door is glass: a flat's or a lobby's, not a house's wood door (the same rule as the knock).
    pub fn is_glass(archetype: &str) -> bool {
        archetype.contains("apartment") || archetype.contains("flat")
    }

    /// The visitor for a walker, if their walk is on the game's streets.
    fn visitor(&self, streets: &Streets, town: usize, n: u32, at: Vec2, from: u32, to: u32, along: f32) -> Option<Visitor> {
        let dest = self.lives.place(to);
        // Nobody is brought up to a watched door: a walk home there waits until it is not seen (the crowd then takes them in unseen).
        if dest.town != town || self.hidden(from) || self.hidden(to) || self.unseen(to) && self.watched.contains(&to) {
            return None;
        }
        let seed = roll(self.lives.seed, n, salt::LOOK);
        // Just out of their door: they start inside it, come out, and walk on from the pavement of the house.
        if let Some((_, inside)) = self.door(from) {
            let origin = self.lives.place(from);
            if along <= OUT && origin.town == town {
                let route = self.lives.town(from).links(origin.node, dest.node).filter(|r| !r.is_empty())?;
                let door = self.door(from);
                return Some(Visitor {
                    number: n,
                    seed,
                    at: inside,
                    route,
                    door,
                    yard: origin.yard.clone(),
                    glass: Self::is_glass(&origin.archetype),
                    leaving: true,
                });
            }
        }
        let route = route(&self.lives, streets, at, dest)?;
        Some(Visitor { number: n, seed, at, route, door: self.door(to), yard: dest.yard.clone(), glass: false, leaving: false })
    }
}

impl oc_people::population::Feed for Residents {
    fn visitors(&mut self, streets: &Streets, centre: Vec2, day: u32, hour: f32) -> Vec<Visitor> {
        self.last = Some((centre, day, hour));
        if self.off {
            return Vec::new();
        }
        if std::env::var_os("OC_CHAIN").is_some() {
            self.chain(centre, day, hour);
        }
        let town = town_at(centre);
        // No door event for 45 seconds: the next new person is one.
        let h = hour.rem_euclid(24.0);
        let quiet = self.last_event.is_none_or(|t| (h - t).rem_euclid(24.0) >= FALLBACK);
        self.picks(centre, day, hour, quiet);
        self.arrival.retain(|_, a| (h - a.start).rem_euclid(24.0) <= a.hours + 0.1);
        let walking = self.walking(centre, day, hour);
        let numbers: HashSet<u32> = walking.iter().map(|w| w.0).collect();
        self.met.extend(numbers.iter().copied());
        // The crowd takes its new residents from the front of the list: those due out of a door, then the newcomers, then the walkers.
        let (events, rest): (Vec<_>, Vec<_>) =
            walking.into_iter().partition(|(_, _, from, _, along)| *along <= OUT && self.door(*from).is_some());
        let before = events.len();
        let events: Vec<_> = events.into_iter().filter(|&(n, _, from, _, along)| !self.held(n, from, along, h)).collect();
        self.tally.add("walk_held", before - events.len());
        let mut out: Vec<Visitor> = if (6.0..22.0).contains(&h) { self.departures(centre, day, h) } else { Vec::new() };
        let (n_events, n_rest) = (events.len(), rest.len());
        let got: Vec<Visitor> =
            events.into_iter().filter_map(|(n, at, from, to, along)| self.visitor(streets, town, n, at, from, to, along)).collect();
        self.tally.add("walk_refused", n_events - got.len());
        out.extend(got);
        let arriving = self.arrivals(h, &numbers);
        self.tally.add("arrivals", arriving.len());
        out.extend(arriving);
        let got: Vec<Visitor> =
            rest.into_iter().filter_map(|(n, at, from, to, along)| self.visitor(streets, town, n, at, from, to, along)).collect();
        self.tally.add("walk_refused", n_rest - got.len());
        out.extend(got);
        // Nobody is offered twice in one frame: a resident who has come out of their door is not also a walker in the street.
        let mut once = HashSet::new();
        out.retain(|v| once.insert(v.number));
        if out.iter().any(|v| v.door.is_some_and(|(d, _)| d.distance(centre) <= DOOR_NEAR)) {
            self.last_event = Some(h);
        }
        out
    }

    fn came_out(&mut self, number: u32, day: u32) {
        self.departed.insert((day, number));
    }

    fn way_on(&mut self, streets: &Streets, number: u32, at: Vec2, day: u32, hour: f32) -> Option<Visitor> {
        // Where their day takes them next: the walk they are on, or the first one that starts within the hour and a bit.
        let next = (0..=AHEAD).find_map(|k| {
            let h = hour_for(&self.shifts, number, hour + k as f32 / 60.0);
            match where_is(&self.lives, &self.lives.resident(number), day, h) {
                Where::Walking { to, .. } => Some(to),
                _ => None,
            }
        })?;
        if self.hidden(next) || self.unseen(next) && self.watched.contains(&next) {
            return None;
        }
        let dest = self.lives.place(next);
        if dest.town != town_at(at) {
            return None;
        }
        let route = route(&self.lives, streets, at, dest)?;
        let seed = roll(self.lives.seed, number, salt::LOOK);
        Some(Visitor { number, seed, at, route, door: self.door(next), yard: dest.yard.clone(), glass: false, leaving: false })
    }
}

/// The pavement links from where `at` is to the destination's pavement: the nearer way of the two that the link at `at` makes.
pub fn route(lives: &Lives, streets: &Streets, at: Vec2, dest: &Place) -> Option<Vec<u32>> {
    let town = lives.town(dest.id);
    let (id, _, _) = streets.nearest(at)?;
    let mut best: Option<(f32, Vec<u32>)> = None;
    for link in [id, id ^ 1] {
        let l = streets.link(link);
        let Some(to) = town.local(l.to as usize) else { continue };
        let Some(rest) = town.links(to, dest.node) else { continue };
        // The walk from here to the link's far end is part of the way, as much as the way on from there.
        let cost = l.b.distance(at) + town.metres(to, dest.node);
        if best.as_ref().is_none_or(|(c, _)| cost < *c) {
            let mut route = vec![link];
            route.extend(rest);
            best = Some((cost, route));
        }
    }
    best.map(|(_, route)| route)
}

/// The seed a resident is drawn with when they are in the street: the same number has the same look, as the visitor's.
pub fn look_seed(lives: &Lives, number: u32) -> u32 {
    roll(lives.seed, number, salt::LOOK)
}

/// The nearest resident within `radius` whose walk or place `want` takes, at the day and hour.
pub fn nearest_where(
    feed: &mut Residents,
    centre: Vec2,
    radius: f32,
    day: u32,
    hour: f32,
    want: impl Fn(&Where, &Lives) -> bool,
) -> Option<u32> {
    nearest_where_n(feed, centre, radius, day, hour, |_, here, lives| want(here, lives))
}

/// As [`nearest_where`], and `want` is told the resident's number too.
pub fn nearest_where_n(
    feed: &mut Residents,
    centre: Vec2,
    radius: f32,
    day: u32,
    hour: f32,
    want: impl Fn(u32, &Where, &Lives) -> bool,
) -> Option<u32> {
    let numbers = feed.near.near_point(&feed.lives, &feed.shifts, centre, radius, day, hour);
    let (lives, shifts) = (&feed.lives, &feed.shifts);
    let now = |n: u32| where_is(lives, &lives.resident(n), day, hour_for(shifts, n, hour));
    numbers.into_iter().filter(|n| want(*n, &now(*n), lives)).min_by(|a, b| {
        let at = |n: &u32| now(*n).at().distance(centre);
        at(a).total_cmp(&at(b))
    })
}

/// The nearest resident out of doors within `radius` of `centre`, now.
pub fn nearest(feed: &mut Residents, centre: Vec2, radius: f32, day: u32, hour: f32) -> Option<u32> {
    let numbers = feed.near.near_point(&feed.lives, &feed.shifts, centre, radius, day, hour);
    let (lives, shifts) = (&feed.lives, &feed.shifts);
    numbers.into_iter().min_by(|a, b| {
        let at = |n: &u32| where_is(lives, &lives.resident(*n), day, hour_for(shifts, *n, hour)).at().distance(centre);
        at(a).total_cmp(&at(b))
    })
}

/// Where a resident is now (x, z in metres) and the door they are going to or are at, with what they are doing.
pub fn describe(lives: &Lives, number: u32, day: u32, hour: f32) -> String {
    let r = lives.resident(number);
    let home = &lives.place(r.home).name;
    let job = match r.job {
        Some(j) => format!("{} ({:?}, {:?})", lives.place(j.place).name, lives.place(j.place).kind, j.shift),
        None => "none".to_string(),
    };
    let w = where_is(lives, &r, day, hour);
    let at = w.at();
    let (goes, now) = match w {
        Where::Inside { place, .. } => (place, format!("inside {}", lives.place(place).name)),
        Where::Outdoors { place, .. } => (place, format!("outside {}", lives.place(place).name)),
        Where::Walking { to, .. } => (to, format!("walking to {}", lives.place(to).name)),
    };
    let door = lives.place(goes).door;
    format!(
        "#{number} {} ({:?}, {}): at x {:.1} z {:.1}, {now}, door x {:.1} z {:.1}; home {home}; job {job}",
        r.name, r.group, r.age, at.x, at.y, door.x, door.y
    )
}

#[cfg(test)]
mod order {
    use super::*;

    /// Several arrivals under way at the same hour come out by number, whatever order they were put in: the crowd takes its newcomers
    /// from the front of this list, so an order that changes between two runs would bring different people in.
    #[test]
    fn arrivals_come_out_by_number() {
        let Some((mut feed, _streets)) = crate::tests::fresh_feed() else { return };
        let arrival = |start: f32| Arrival {
            start,
            hours: 1.0,
            birth: Vec2::ZERO,
            route: Vec::new(),
            door: (Vec2::ZERO, Vec2::X),
            yard: Vec::new(),
            place: 0,
        };
        for n in [907, 12, 455, 3, 288, 61] {
            feed.arrival.insert(n, arrival(10.0));
        }
        let got: Vec<u32> = feed.arrivals(10.5, &HashSet::new()).into_iter().map(|v| v.number).collect();
        assert_eq!(got, vec![3, 12, 61, 288, 455, 907]);
    }
}
