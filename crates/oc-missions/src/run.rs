//! One mission being played: which goal is on, whether it is reached or lost, and what a retry goes back to.

use crate::{
    map::Map,
    mission::{ESCAPE_RADIUS, FOLLOW_RADIUS, Goal, Mission, STOPPED, What},
};
use glam::Vec2;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// What the rules see of the world in one frame.
#[derive(Clone, Debug, Default)]
pub struct Sight {
    pub dt: f32,
    pub at: Vec2,
    pub yaw: f32,
    /// Of the player, or of the car they are in.
    pub speed: f32,
    pub down: bool,
    pub arrested: bool,
    pub stars: u8,
    /// The mission car the player drives.
    pub driving: Option<String>,
    /// People and cars of the mission that are in the world. One that is missing here is gone.
    pub people: BTreeMap<String, Seen>,
    pub cars: BTreeMap<String, SeenCar>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    pub at: Vec2,
    pub dead: bool,
    pub fleeing: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeenCar {
    pub at: Vec2,
    pub yaw: f32,
    pub shape: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// This goal starts, for the first time or again.
    Goal(usize),
    Say(String, String),
    /// The police are after the player with this many stars; 0 sends them home.
    Stars(u8),
    /// The nth thing of a `collect` goal was picked up.
    Collected(usize),
    Won,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Playing,
    Won,
    Failed(String),
}

/// Where a retry starts: how things stood when the goal began.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Check {
    pub at: Vec2,
    pub yaw: f32,
    pub driving: Option<String>,
    pub cars: BTreeMap<String, (Vec2, f32)>,
    /// The living.
    pub people: BTreeMap<String, Vec2>,
}

/// What the map shows for a goal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Place(Vec2),
    Car(Vec2),
    Friend(Vec2),
    Enemy(Vec2),
}

pub struct Run {
    pub mission: Arc<Mission>,
    pub state: State,
    pub goal: usize,
    pub check: Check,
    /// Something the player should do at once, such as catching up.
    pub warning: Option<String>,
    /// The places of each goal.
    places: Vec<Vec<Vec2>>,
    began: bool,
    spent: f32,
    clear_for: f32,
    /// How long the player has been too far away, or a victim out of reach.
    apart: f32,
    /// How long a runner has been within reach.
    held: f32,
    /// How long somebody who should be there has been missing.
    missing: f32,
    heat_seen: bool,
    met: BTreeSet<String>,
    fallen: BTreeSet<String>,
    taken: Vec<bool>,
}

const CLEAR_SECONDS: f32 = 0.1;
/// People and cars get this long to appear.
const CAST_GRACE: f32 = 6.0;
const LOSE_SECONDS: f32 = 8.0;
const LOSE_LEAST: f32 = 45.0;
const VICTIM_AWAY: f32 = 95.0;
const VICTIM_SECONDS: f32 = 3.0;
/// Without a star after this long, there is nobody to shake off.
const QUIET_SECONDS: f32 = 6.0;

pub const HOSPITAL: &str = "You were hospitalized.";
pub const ARRESTED: &str = "You were arrested.";
pub const TIME: &str = "Time ran out.";
pub const LOST_CAR: &str = "The mission vehicle was lost.";
pub const NO_CONTACT: &str = "The mission contact is unavailable.";

impl Run {
    /// `None` when the city lacks one of the places.
    pub fn new(mission: Arc<Mission>, map: &Map) -> Option<Run> {
        let places = mission
            .goals
            .iter()
            .map(|goal| match &goal.what {
                What::Go { to, .. } | What::Deliver { to, .. } | What::Follow { to, .. } | What::Escape { to, .. } => {
                    Some(vec![to.at(map)?])
                }
                What::LoseWanted { hint: Some(to) } => Some(vec![to.at(map)?]),
                What::Chase { to, .. } | What::Collect { at: to, .. } => to.iter().map(|p| p.at(map)).collect(),
                _ => Some(Vec::new()),
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Run {
            mission,
            state: State::Playing,
            goal: 0,
            check: Check::default(),
            warning: None,
            places,
            began: false,
            spent: 0.0,
            clear_for: 0.0,
            apart: 0.0,
            held: 0.0,
            missing: 0.0,
            heat_seen: false,
            met: BTreeSet::new(),
            fallen: BTreeSet::new(),
            taken: Vec::new(),
        })
    }

    pub fn now(&self) -> &Goal {
        &self.mission.goals[self.goal.min(self.mission.goals.len() - 1)]
    }
    /// The places of the present goal.
    pub fn spots(&self) -> &[Vec2] {
        &self.places[self.goal.min(self.places.len() - 1)]
    }
    pub fn is_taken(&self, n: usize) -> bool {
        self.taken.get(n).copied().unwrap_or(false)
    }

    pub fn seconds_left(&self) -> Option<f32> {
        let whole = match &self.now().what {
            What::Survive { seconds } | What::Protect { seconds, .. } => Some(*seconds),
            _ => self.now().limit,
        };
        whole.map(|w| (w - self.spent).max(0.0))
    }

    pub fn count(&self) -> Option<(u32, u32)> {
        let (done, all) = match &self.now().what {
            What::Eliminate { who } | What::Protect { against: who, .. } => {
                (who.iter().filter(|id| self.fallen.contains(*id)).count(), who.len())
            }
            What::Collect { at, .. } => (self.taken.iter().filter(|t| **t).count(), at.len()),
            _ => return None,
        };
        (all > 1).then_some((done as u32, all as u32))
    }

    /// Whether this person or car still has a part to play from the present goal on.
    pub fn needs_person(&self, id: &str) -> bool {
        self.mission.goals[self.goal..].iter().any(|g| {
            g.needs.iter().any(|n| n == id)
                || match &g.what {
                    What::Follow { who, .. } | What::Chase { who, .. } | What::Escape { from: who, .. } => who == id,
                    What::Eliminate { who } => who.iter().any(|w| w == id),
                    What::Protect { who, against, .. } => who == id || against.iter().any(|w| w == id),
                    _ => false,
                }
        })
    }
    pub fn needs_car(&self, id: &str) -> bool {
        let driver = self.mission.people.iter().any(|(who, p)| p.drives.as_deref() == Some(id) && self.needs_person(who));
        driver
            || self.mission.goals[self.goal..].iter().any(|g| match &g.what {
                What::Go { car, .. } | What::Deliver { car, .. } => car.as_deref() == Some(id),
                What::Enter { car } => car == id,
                _ => false,
            })
    }

    /// Everything the map should show for the present goal.
    pub fn marks(&self, s: &Sight) -> Vec<Mark> {
        let person = |id: &String| s.people.get(id).filter(|p| !p.dead).map(|p| p.at);
        let car = |id: &String| s.cars.get(id).map(|c| c.at);
        let spots = self.spots();
        match &self.now().what {
            // First back into the car, then on.
            What::Go { car: Some(id), .. } | What::Deliver { car: Some(id), .. } if s.driving.as_ref() != Some(id) => {
                car(id).map(Mark::Car).into_iter().collect()
            }
            What::Enter { car: id } => car(id).map(Mark::Car).into_iter().collect(),
            What::Go { .. } | What::Deliver { .. } | What::LoseWanted { .. } => spots.iter().copied().map(Mark::Place).collect(),
            What::Follow { who, .. } => person(who).map(Mark::Friend).into_iter().collect(),
            What::Chase { who, .. } => person(who).map(Mark::Enemy).into_iter().collect(),
            What::Eliminate { who } => who.iter().filter_map(person).map(Mark::Enemy).collect(),
            What::Escape { from, .. } => {
                spots.iter().copied().map(Mark::Place).chain(person(from).map(Mark::Enemy)).collect()
            }
            What::Survive { .. } => Vec::new(),
            What::Collect { .. } => {
                spots.iter().enumerate().filter(|(n, _)| !self.is_taken(*n)).map(|(_, p)| Mark::Place(*p)).collect()
            }
            What::Protect { who, against, .. } => {
                person(who).map(Mark::Friend).into_iter().chain(against.iter().filter_map(person).map(Mark::Enemy)).collect()
            }
        }
    }

    pub fn step(&mut self, s: &Sight) -> Vec<Event> {
        let mut out = Vec::new();
        if self.state != State::Playing {
            return out;
        }
        if !self.began {
            self.begin(s, false, &mut out);
        }
        self.warning = None;
        self.heat_seen |= s.stars > 0;
        for (id, person) in &s.people {
            self.met.insert(id.clone());
            if person.dead {
                self.fallen.insert(id.clone());
            }
        }
        if let Some(why) = self.failure(s) {
            self.state = State::Failed(why.clone());
            out.push(Event::Failed(why));
            return out;
        }

        self.spent += s.dt;
        self.clear_for = if self.reached(s, &mut out) { self.clear_for + s.dt } else { 0.0 };
        if self.clear_for >= CLEAR_SECONDS {
            self.goal += 1;
            if self.goal == self.mission.goals.len() {
                self.state = State::Won;
                out.push(Event::Won);
            } else {
                self.begin(s, false, &mut out);
            }
        } else if self.now().limit.is_some_and(|l| self.spent >= l) && self.clear_for == 0.0 {
            self.state = State::Failed(TIME.into());
            out.push(Event::Failed(TIME.into()));
        }
        out
    }

    /// Tries the lost goal again. The caller puts the player, people and cars back to [`Run::check`] first.
    pub fn retry(&mut self, s: &Sight) -> Vec<Event> {
        let mut out = Vec::new();
        if matches!(self.state, State::Failed(_)) {
            self.state = State::Playing;
            out.push(Event::Stars(0));
            self.begin(s, true, &mut out);
        }
        out
    }

    fn begin(&mut self, s: &Sight, again: bool, out: &mut Vec<Event>) {
        (self.began, self.spent, self.clear_for, self.apart, self.held, self.missing) = (true, 0.0, 0.0, 0.0, 0.0, 0.0);
        self.warning = None;
        if again {
            // Whoever comes back is alive again; who fell for an earlier goal stays down.
            self.met.clear();
            self.fallen.clear();
        } else {
            let cars = s.cars.iter().map(|(id, c)| (id.clone(), (c.at, c.yaw))).collect();
            let people = s.people.iter().filter(|(_, p)| !p.dead).map(|(id, p)| (id.clone(), p.at)).collect();
            self.check = Check { at: s.at, yaw: s.yaw, driving: s.driving.clone(), cars, people };
        }
        self.taken = vec![false; self.spots().len()];
        out.push(Event::Goal(self.goal));
        let goal = self.now().clone();
        for line in &goal.says {
            if let Some((who, text)) = line.split_once(": ") {
                out.push(Event::Say(who.into(), text.into()));
            }
        }
        let stars = if again { goal.stars.max(goal.stars_again) } else { goal.stars };
        if stars > 0 {
            self.heat_seen = false;
            out.push(Event::Stars(stars));
        }
    }

    fn reached(&mut self, s: &Sight, out: &mut Vec<Event>) -> bool {
        let spot = self.spots().first().copied().unwrap_or_default();
        let what = &self.mission.goals[self.goal].what;
        let at = |id: &str| s.people.get(id).filter(|p| !p.dead).map(|p| p.at);
        let drives = |car: &Option<String>| car.is_none() || s.driving == *car;
        let down = |id: &String| self.fallen.contains(id);
        match what {
            What::Go { radius, car, .. } => drives(car) && s.at.distance(spot) <= *radius,
            What::Enter { car } => s.driving.as_ref() == Some(car),
            What::Deliver { radius, car, .. } => drives(car) && s.at.distance(spot) <= *radius && s.speed.abs() < STOPPED,
            What::Follow { who, radius, .. } => {
                at(who).is_some_and(|p| p.distance(spot) <= FOLLOW_RADIUS && p.distance(s.at) <= *radius)
            }
            What::Chase { who, radius, hold, .. } => {
                self.held = if at(who).is_some_and(|p| p.distance(s.at) <= *radius) { self.held + s.dt } else { 0.0 };
                down(who) || (self.held > 0.0 && self.held >= *hold)
            }
            What::Eliminate { who } => who.iter().all(down),
            What::Survive { seconds } => self.spent >= *seconds,
            What::Escape { from, radius, .. } => {
                s.at.distance(spot) <= ESCAPE_RADIUS && at(from).is_none_or(|p| p.distance(s.at) > *radius)
            }
            What::LoseWanted { .. } => s.stars == 0 && (self.heat_seen || self.spent > QUIET_SECONDS),
            What::Collect { radius, .. } => {
                for n in 0..self.places[self.goal].len() {
                    if !self.taken[n] && self.places[self.goal][n].distance(s.at) <= *radius {
                        self.taken[n] = true;
                        out.push(Event::Collected(n));
                    }
                }
                self.taken.iter().all(|t| *t)
            }
            What::Protect { seconds, against, .. } => self.spent >= *seconds && against.iter().all(down),
        }
    }

    fn failure(&mut self, s: &Sight) -> Option<String> {
        if s.down {
            return Some(HOSPITAL.into());
        }
        if s.arrested {
            return Some(ARRESTED.into());
        }
        let mission = self.mission.clone();
        let goal = &mission.goals[self.goal];

        // A car that this or a later goal needs.
        let mut gone = false;
        for id in mission.goals[self.goal..].iter().filter_map(|g| match &g.what {
            What::Go { car, .. } | What::Deliver { car, .. } => car.as_ref(),
            What::Enter { car } => Some(car),
            _ => None,
        }) {
            match s.cars.get(id) {
                Some(car) if car.shape <= 0.0 => return Some(LOST_CAR.into()),
                None if mission.cars[id].from <= self.goal => gone = true,
                _ => {}
            }
        }
        if let Some((id, least)) = &goal.shape
            && s.cars.get(id).is_some_and(|c| c.shape < *least)
        {
            return Some(format!("{} took too much damage.", capital(&mission.cars[id].name)));
        }

        let needed: Vec<&String> = match &goal.what {
            What::Follow { who, .. } | What::Protect { who, .. } => goal.needs.iter().chain([who]).collect(),
            _ => goal.needs.iter().collect(),
        };
        for id in needed {
            match s.people.get(id) {
                Some(p) if p.dead => return Some(format!("{} is dead.", capital(&mission.people[id].name))),
                Some(_) => {}
                None => gone = true,
            }
        }
        // Somebody to go for who never came. One who has been met and is gone was taken away after the fight.
        let targets: Vec<&String> = match &goal.what {
            What::Eliminate { who } | What::Protect { against: who, .. } => who.iter().collect(),
            What::Chase { who, .. } => vec![who],
            _ => Vec::new(),
        };
        for id in targets.iter().filter(|id| !s.people.contains_key(**id) && !self.fallen.contains(**id)) {
            gone |= !self.met.contains(*id);
            if self.met.contains(*id) {
                return Some(got_away(&mission.people[*id].name));
            }
        }
        self.missing = if gone { self.missing + s.dt } else { 0.0 };
        if self.missing > CAST_GRACE {
            let car = mission.cars.iter().any(|(id, c)| c.from <= self.goal && !s.cars.contains_key(id));
            return Some(if car { LOST_CAR } else { NO_CONTACT }.into());
        }

        self.distance(goal, s)
    }

    /// Too far from somebody for too long.
    fn distance(&mut self, goal: &Goal, s: &Sight) -> Option<String> {
        let at = |id: &str| s.people.get(id).filter(|p| !p.dead);
        let name = |id: &String| capital(&self.mission.people[id].name);
        let (far, seconds, lost, hint) = match &goal.what {
            What::Follow { who, radius, .. } => {
                let far = at(who)?.at.distance(s.at) > LOSE_LEAST.max(radius * 3.0);
                (far, LOSE_SECONDS, format!("You lost {}.", name(who)), format!("Too far from {}", name(who)))
            }
            What::Protect { who, .. } => {
                let far = at(who)?.at.distance(s.at) > LOSE_LEAST;
                (far, LOSE_SECONDS, format!("You left {} alone.", name(who)), format!("Too far from {}", name(who)))
            }
            What::Chase { who, .. } => {
                let runner = at(who)?.at;
                let drives = self.mission.people[who].drives.is_some();
                if self.spots().last().is_some_and(|p| p.distance(runner) < if drives { 9.0 } else { 3.0 }) && self.held == 0.0 {
                    return Some(got_away(&self.mission.people[who].name));
                }
                let far = runner.distance(s.at) > if drives { 150.0 } else { 70.0 };
                (far, LOSE_SECONDS, got_away(&self.mission.people[who].name), format!("{} is getting away", name(who)))
            }
            What::Eliminate { who } => {
                let away = |id: &&String| at(id).is_some_and(|p| p.fleeing && p.at.distance(s.at) > VICTIM_AWAY);
                let runner = who.iter().find(away);
                let name = runner.map_or(String::new(), |id| self.mission.people[id].name.clone());
                (runner.is_some(), VICTIM_SECONDS, got_away(&name), format!("{} is getting away", capital(&name)))
            }
            _ => return None,
        };
        self.apart = if far { self.apart + s.dt } else { 0.0 };
        if self.apart > seconds {
            return Some(lost);
        }
        if far {
            self.warning = Some(format!("{hint} - catch up - {:.0}s", (seconds - self.apart).ceil()));
        }
        None
    }
}

fn got_away(name: &str) -> String {
    format!("{} got away.", capital(name))
}

/// "the guard" at the start of a sentence.
pub fn capital(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map(|c| c.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
}
