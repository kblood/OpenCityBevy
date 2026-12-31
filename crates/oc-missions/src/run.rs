//! One mission being played: which goal is on, whether it is reached or lost, and what a retry goes back to.

use crate::{
    map::{Map, forward},
    mission::{ASKED, Does, ESCAPE_RADIUS, FOLLOW_RADIUS, Goal, Guards, HELPED, Mission, STOPPED, What, holds},
    stealth::{Pace, notices, suspicion},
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
    /// Of the player's feet, or of what they are in.
    pub height: f32,
    /// In an aircraft that is off the ground.
    pub flying: bool,
    /// The player sits in something, whatever it is.
    pub riding: bool,
    /// The player gave whoever swims beside them a hand.
    pub hand: bool,
    /// At what a `look` goal is about, with nothing in between.
    pub looking: bool,
    pub down: bool,
    pub arrested: bool,
    pub stars: u8,
    /// The mission car the player drives.
    pub driving: Option<String>,
    /// People and cars of the mission that are in the world. One that is missing here is gone.
    pub people: BTreeMap<String, Seen>,
    /// Those of them who sit in the car with the player.
    pub aboard: BTreeSet<String>,
    pub cars: BTreeMap<String, SeenCar>,
    pub pace: Pace,
    /// The player has had enough of a scene.
    pub skip: bool,
    /// The pick of a choice.
    pub chosen: Option<usize>,
    /// Somebody on watch was shot at or hurt, or an alarm went off.
    pub alarm: bool,
    /// The hacks that went in this frame: the target and the act's name.
    pub hacked: Vec<(u32, &'static str)>,
    /// Where the thing of a `take` goal lies in a hideout that answers.
    pub thing: Option<Thing>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Thing {
    pub at: Vec2,
    pub taken: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    pub at: Vec2,
    /// Of their feet.
    pub height: f32,
    pub yaw: f32,
    /// Nothing solid between them and the player. Only filled in for whoever could notice the player.
    pub clear: bool,
    pub dead: bool,
    pub hurt: bool,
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
    /// The look of a `photo` goal was long enough.
    Photo,
    /// Those on watch know that the player is there.
    Noticed,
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
    /// Not always the lost goal: nobody can be put back into the middle of a flight.
    pub goal: usize,
    pub at: Vec2,
    pub height: f32,
    pub yaw: f32,
    pub driving: Option<String>,
    /// The mission's car that was driven last, in it or not.
    pub drove: Option<String>,
    pub cars: BTreeMap<String, (Vec2, f32)>,
    /// The living.
    pub people: BTreeMap<String, Vec2>,
    pub tags: BTreeSet<String>,
}

/// What the map shows for a goal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    Place(Vec2),
    Car(Vec2),
    Friend(Vec2),
    Enemy(Vec2),
}

/// How somebody who has only just learnt to swim gets on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swimming {
    /// 1 at ease, 0 has had enough of it.
    pub breath: f32,
    /// They stay where they are and ask for a hand, for so many seconds now.
    pub asks: Option<f32>,
    /// They tread water because of the waves, for so many seconds yet.
    pub rocks: f32,
    /// How far it was, once they are in the water.
    whole: f32,
    said: usize,
    waves: bool,
}
impl Default for Swimming {
    fn default() -> Self {
        Swimming { breath: 1.0, asks: None, rocks: 0.0, whole: 0.0, said: 0, waves: false }
    }
}
/// Seconds of waves until they ask for a hand, and of calm water until they are at ease again.
const PUTS_OFF: f32 = 5.0;
const RESTS: f32 = 20.0;
/// So long they wait for a hand.
const WAITS: f32 = 40.0;
/// Waves of a boat and of a swimmer reach so far.
const WAKE: [f32; 2] = [25.0, 5.0];
/// Feet lower than this are in water that is deep enough to swim.
const AFLOAT: f32 = crate::sea::SEA - 0.8;

pub struct Run {
    pub swimming: Swimming,
    pub mission: Arc<Mission>,
    pub state: State,
    pub goal: usize,
    pub check: Check,
    /// Something the player should do at once, such as catching up.
    pub warning: Option<String>,
    /// What was chosen here and in other missions (`mission/tag`), and `seen`.
    pub tags: BTreeSet<String>,
    /// How sure somebody is that the player is there; at 1 they know.
    pub notice: f32,
    /// A hideout with its own guards is used, so the stand-ins stay away.
    pub hideout: bool,
    /// How many lines of a scene were said, and how long the last one still takes.
    line: usize,
    line_left: f32,
    /// Where the scene is and how near the player must be; anywhere for a call.
    scene_at: Option<(Vec2, f32)>,
    /// The places of each goal.
    places: Vec<Vec<Vec2>>,
    began: bool,
    spent: f32,
    clear_for: f32,
    /// How long the player has been too far away, or a victim out of reach.
    apart: f32,
    /// How long a runner has been within reach.
    held: f32,
    /// The hack this goal waits for has gone in. It is an event that lasts one frame, so it is kept until the goal is done.
    hacked: bool,
    /// How long somebody who should be there has been missing.
    missing: f32,
    heat_seen: bool,
    /// Stars of the present goal that are still to come.
    due: Option<u8>,
    met: BTreeSet<String>,
    fallen: BTreeSet<String>,
    taken: Vec<bool>,
    /// The mission's car that the player drove last.
    drove: Option<String>,
}

/// The most letters of a line that the smallest picture shows.
pub const LINE: usize = 84;
/// So long before the end of a `take` goal somebody who is adrift lets go of what they sit on.
const OVER: f32 = 1.5;
/// The tag of a mission in which the player was noticed. It is kept as a choice is, as `mission/seen`.
pub const SEEN: &str = "seen";

/// How long a spoken line takes to read.
pub fn line_seconds(text: &str) -> f32 {
    (1.4 + text.chars().count() as f32 * 0.055).clamp(2.2, 6.5)
}

/// A long speech in parts that fit the picture, broken after a sentence where that is possible.
pub fn parts(text: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut add = |piece: &str| {
        let last = parts.last_mut().expect("never empty");
        if last.is_empty() || last.chars().count() + piece.chars().count() < LINE {
            last.push_str(if last.is_empty() { "" } else { " " });
            last.push_str(piece);
        } else {
            parts.push(piece.into());
        }
    };
    for sentence in text.split_inclusive(['.', '!', '?']).map(str::trim).filter(|s| !s.is_empty()) {
        if sentence.chars().count() > LINE { sentence.split_whitespace().for_each(&mut add) } else { add(sentence) }
    }
    parts
}

const CLEAR_SECONDS: f32 = 0.1;
/// People and cars get this long to appear.
const CAST_GRACE: f32 = 6.0;
const LOSE_SECONDS: f32 = 8.0;
const LOSE_LEAST: f32 = 45.0;
/// What a new goal says stands at least so long.
const READ_SECONDS: f32 = 7.0;
/// Metres up or down from which nobody can be talked to any more: two floors.
const FLOORS: f32 = 6.0;
/// A rival's boat has one of the things when it is this near.
const RIVAL_REACH: f32 = 6.0;
const VICTIM_AWAY: f32 = 95.0;
/// This near behind a car that has come to the end of its flight, nobody has lost it yet.
const BEHIND: f32 = 60.0;
const VICTIM_SECONDS: f32 = 3.0;
/// Without a star after this long, there is nobody to shake off.
const QUIET_SECONDS: f32 = 6.0;

/// On a long drive the retry comes along: every so many metres, while nobody is after the player.
const ROLLS: f32 = 250.0;

pub const HOSPITAL: &str = "You were hospitalized.";
pub const ARRESTED: &str = "You were arrested.";
pub const TIME: &str = "Time ran out.";
pub const LOST_CAR: &str = "The mission vehicle was lost.";
pub const NO_CONTACT: &str = "The mission contact is unavailable.";

impl Run {
    /// `None` when the city lacks one of the places. `chosen` are the picks of earlier missions, as `mission/tag`.
    pub fn new(mission: Arc<Mission>, map: &Map, chosen: impl IntoIterator<Item = String>) -> Option<Run> {
        let places = mission
            .goals
            .iter()
            .map(|goal| match &goal.what {
                What::Go { to, .. } | What::Deliver { to, .. } | What::Follow { to, .. } | What::Escape { to, .. } => {
                    Some(vec![to.at(map)?])
                }
                What::Lead { to, .. } | What::Look { at: to, .. } | What::Hack { at: to, .. } => Some(vec![to.at(map)?]),
                What::LoseWanted { hint: Some(to), .. } => Some(vec![to.at(map)?]),
                What::Talk { to: Some(to), .. } | What::Take { at: to, .. } => Some(vec![to.at(map)?]),
                What::Chase { to, .. } | What::Collect { at: to, .. } | What::Shadow { to, .. } => to.iter().map(|p| p.at(map)).collect(),
                _ => Some(Vec::new()),
            })
            .collect::<Option<Vec<_>>>()?;
        let tags: BTreeSet<String> = chosen.into_iter().collect();
        Some(Run {
            swimming: Swimming::default(),
            goal: mission.goals.iter().position(|g| g.fits(&tags))?,
            mission,
            state: State::Playing,
            tags,
            notice: 0.0,
            hideout: false,
            line: 0,
            line_left: 0.0,
            scene_at: None,
            check: Check::default(),
            warning: None,
            places,
            began: false,
            spent: 0.0,
            clear_for: 0.0,
            apart: 0.0,
            held: 0.0,
            hacked: false,
            missing: 0.0,
            heat_seen: false,
            due: None,
            met: BTreeSet::new(),
            fallen: BTreeSet::new(),
            taken: Vec::new(),
            drove: None,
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
            What::Survive { seconds } | What::Protect { seconds, .. } | What::LoseWanted { seconds: Some(seconds), .. } => Some(*seconds),
            // While somebody comes over the time for the way runs on. Theirs would look like the last seconds of it.
            What::Take { seconds, who: None, .. } | What::Look { seconds, .. } if self.held > 0.0 => {
                return Some((seconds - self.held).max(0.0));
            }
            _ => self.now().limit,
        };
        whole.map(|w| (w - self.spent).max(0.0))
    }

    /// What the player is asked to do while somebody comes over to them.
    pub fn hold(&self, s: &Sight) -> Option<&String> {
        let What::Take { hold, radius, .. } = &self.now().what else { return None };
        hold.as_ref().filter(|_| self.held > 0.0 && s.at.distance(self.spots()[0]) <= *radius)
    }
    /// Whether this person, who was adrift, leaves their place now or has left it.
    pub fn comes_over(&self, id: &str) -> bool {
        let fetched = |g: &Goal| matches!(&g.what, What::Take { who: Some(who), .. } if who == id);
        let there = matches!(&self.now().what, What::Take { seconds, .. } if self.held > (seconds - OVER).max(0.0));
        fetched(self.now()) && there || self.mission.goals[..self.goal].iter().any(fetched)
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

    /// The goals from the present one on that can still come, whatever is chosen.
    fn ahead(&self) -> impl Iterator<Item = &Goal> {
        let goals = &self.mission.goals[self.goal..];
        let may_change = move |condition: &str| {
            let tag = condition.trim_start_matches('!');
            let open = goals.iter().any(|g| matches!(&g.what, What::Choice { picks, .. } if picks.iter().any(|p| p.tag == tag)));
            open || (tag == SEEN && !self.tags.contains(SEEN))
        };
        goals.iter().filter(move |g| g.conditions().all(|c| holds(c, &self.tags) || may_change(c)))
    }
    /// The goal after the present one.
    fn next(&self) -> usize {
        let goals = &self.mission.goals;
        (self.goal + 1..goals.len()).find(|n| goals[*n].fits(&self.tags)).unwrap_or(goals.len())
    }
    /// What is paid beside the mission's own payment, for the picks and for not being seen.
    pub fn bonus(&self) -> i64 {
        let picked: i64 = self.mission.picks().filter(|p| self.tags.contains(&p.tag)).map(|p| p.pays).sum();
        picked + if self.unseen() { self.mission.quiet } else { 0 }
    }
    /// Whether the player came by somebody without being noticed. Where nobody watches, or the alarm goes in any case, that is
    /// nothing to be paid for.
    fn unseen(&self) -> bool {
        let m = &self.mission;
        let any = |so: fn(&Goal) -> bool| m.goals.iter().any(|g| g.fits(&self.tags) && so(g));
        let watched = m.hideout.is_some() || m.depot || any(|g| !g.watchers.is_empty() || matches!(g.what, What::Shadow { .. }));
        watched && !self.tags.contains(SEEN) && !any(|g| g.guards == Some(Guards::Alarm))
    }
    /// Everybody who can notice the player during the present goal.
    pub fn watchers(&self) -> impl Iterator<Item = &String> {
        let who = if let What::Shadow { who, .. } = &self.now().what { Some(who) } else { None };
        self.now().watchers.iter().chain(who)
    }

    /// Whether the player is still to follow this one. Until then they wait where they are: their round begins behind it.
    pub fn is_awaited(&self, id: &str) -> bool {
        self.ahead().any(|g| matches!(&g.what, What::Shadow { who, .. } if who == id))
    }

    /// Whether this person or car still has a part to play from the present goal on.
    pub fn needs_person(&self, id: &str) -> bool {
        if self.hideout && self.mission.people.get(id).is_some_and(|p| p.stand_in) {
            return false;
        }
        // Whoever comes to attack does so for the goal they come with, named there or not.
        if self.mission.people.get(id).is_some_and(|p| p.does == Does::Attacks && p.from == self.goal) {
            return true;
        }
        self.ahead().any(|g| {
            g.needs.iter().chain(&g.watchers).any(|n| n == id)
                || match &g.what {
                    What::Shadow { who, .. } => who == id,
                    What::Talk { with, .. } => with.iter().any(|w| w == id),
                    What::Follow { who, .. } | What::Chase { who, .. } | What::Escape { from: who, .. } => who == id,
                    What::Eliminate { who } | What::Lead { who, .. } => who.iter().any(|w| w == id),
                    What::Collect { rival, .. } => rival.as_deref() == Some(id),
                    What::Protect { who, against, .. } => who == id || against.iter().any(|w| w == id),
                    _ => false,
                }
        })
    }
    pub fn needs_car(&self, id: &str) -> bool {
        let rider = self
            .mission
            .people
            .iter()
            .any(|(who, p)| (p.wheels(self.goal).any(|c| c == id) || p.aboard().is_some_and(|c| c == id)) && self.needs_person(who));
        let spare = self.mission.cars.get(id).is_some_and(|c| c.spare) && self.goal < self.mission.goals.len();
        // What the player came in stays, named or not, until another is to be got into: the next goal may be too far to walk.
        let goals = &self.mission.goals;
        let came_in = self.drove.as_deref() == Some(id) && goals.get(self.goal).is_some_and(|g| !matches!(g.what, What::Enter { .. }));
        rider
            || spare
            || came_in
            || self.ahead().any(|g| {
                g.shape.as_ref().is_some_and(|(car, _)| car == id)
                    || match &g.what {
                        What::Go { car, .. } | What::Deliver { car, .. } | What::Collect { car, .. } => car.as_deref() == Some(id),
                        What::Enter { car } => car == id,
                        _ => false,
                    }
            })
    }

    /// Everything the map should show for the present goal.
    pub fn marks(&self, s: &Sight) -> Vec<Mark> {
        let person = |id: &String| s.people.get(id).filter(|p| !p.dead).map(|p| p.at);
        let car = |id: &String| s.cars.get(id).map(|c| c.at);
        let spots = self.spots();
        match &self.now().what {
            // First back into the car, then on.
            What::Go { car: Some(id), .. } | What::Deliver { car: Some(id), .. } | What::Collect { car: Some(id), .. }
                if s.driving.as_ref() != Some(id) =>
            {
                car(id).map(Mark::Car).into_iter().collect()
            }
            What::Enter { car: id } => car(id).map(Mark::Car).into_iter().collect(),
            What::Go { .. }
            | What::Deliver { .. }
            | What::Lead { .. }
            | What::Look { .. }
            | What::Hack { .. }
            | What::LoseWanted { .. } => spots.iter().copied().map(Mark::Place).collect(),
            What::Follow { who, .. } => person(who).map(Mark::Friend).into_iter().collect(),
            What::Chase { who, stay: true, .. } => person(who).map(Mark::Friend).into_iter().collect(),
            What::Chase { who, .. } => person(who).map(Mark::Enemy).into_iter().collect(),
            What::Eliminate { who } => who.iter().filter_map(person).map(Mark::Enemy).collect(),
            What::Escape { from, .. } => spots.iter().copied().map(Mark::Place).chain(person(from).map(Mark::Enemy)).collect(),
            What::Shadow { who, .. } => person(who).map(Mark::Friend).into_iter().collect(),
            What::Talk { with, .. } => {
                with.first().and_then(person).map(Mark::Friend).into_iter().chain(spots.iter().copied().map(Mark::Place)).collect()
            }
            What::Take { .. } => vec![Mark::Place(s.thing.map_or(spots[0], |t| t.at))],
            What::Survive { .. } | What::Choice { .. } => Vec::new(),
            What::Collect { rival, .. } => {
                let left = spots.iter().enumerate().filter(|(n, _)| !self.is_taken(*n)).map(|(_, p)| Mark::Place(*p));
                left.chain(rival.as_ref().and_then(person).map(Mark::Enemy)).collect()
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
        if s.driving.is_some() {
            self.drove.clone_from(&s.driving);
        }
        self.heat_seen |= s.stars > 0;
        for (id, person) in &s.people {
            self.met.insert(id.clone());
            if person.dead {
                self.fallen.insert(id.clone());
            }
        }
        let lost = self.failure(s).or_else(|| self.watch(s, &mut out));
        if let Some(why) = lost {
            self.state = State::Failed(why.clone());
            out.push(Event::Failed(why));
            return out;
        }

        self.spent += s.dt;
        if self.spent >= self.now().stars_in {
            out.extend(self.due.take().map(Event::Stars));
        }
        // To hold out against nobody is no feat: whoever shakes the police off is found again.
        let holds_out = matches!(self.now().what, What::Survive { .. }) && self.now().stars > 0;
        if holds_out && self.heat_seen && s.stars == 0 {
            self.heat_seen = false;
            out.push(Event::Stars(self.now().stars));
        }
        self.scene(s, &mut out);
        self.swim(s, &mut out);
        self.roll(s);
        self.level_hint(s);
        let hit = match &self.now().what {
            What::Hack { target, act, .. } => s.hacked.iter().any(|&(t, a)| t == *target && a == act.as_str()),
            _ => false,
        };
        self.hacked |= hit;
        self.clear_for = if self.reached(s, &mut out) { self.clear_for + s.dt } else { 0.0 };
        if self.clear_for >= CLEAR_SECONDS {
            self.goal = self.next();
            if self.goal == self.mission.goals.len() {
                self.state = State::Won;
                out.push(Event::Won);
            } else {
                // Whoever was quicker than the police has them after them all the same.
                out.extend(self.due.take().map(Event::Stars));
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
            self.rewind();
            self.state = State::Playing;
            out.push(Event::Stars(0));
            self.begin(s, true, &mut out);
        }
        out
    }

    /// Back to the goal where the retry starts. Before its people and cars are asked for.
    pub fn rewind(&mut self) {
        self.goal = self.check.goal;
        self.drove.clone_from(&self.check.drove);
    }

    fn begin(&mut self, s: &Sight, again: bool, out: &mut Vec<Event>) {
        (self.began, self.spent, self.clear_for, self.apart, self.held, self.missing) = (true, 0.0, 0.0, 0.0, 0.0, 0.0);
        self.hacked = false;
        (self.line, self.line_left, self.scene_at, self.notice) = (0, 0.0, None, 0.0);
        self.swimming = Swimming::default();
        self.warning = None;
        if again {
            self.tags = self.check.tags.clone();
            // Whoever comes back is alive again; who fell for an earlier goal stays down.
            self.met.clear();
            let mut fallen = std::mem::take(&mut self.fallen);
            fallen.retain(|id| self.stays_down(id));
            self.fallen = fallen;
        } else if !s.flying {
            self.keep(s);
        }
        self.taken = vec![false; self.spots().len()];
        out.push(Event::Goal(self.goal));
        let goal = self.now().clone();
        for line in &goal.says {
            if let Some((who, text)) = line.split_once(": ") {
                out.push(Event::Say(who.into(), text.into()));
            }
        }
        if goal.called_off {
            out.push(Event::Stars(0));
        }
        let stars = if again { goal.stars.max(goal.stars_again) } else { goal.stars };
        self.due = None;
        if stars > 0 {
            self.heat_seen = false;
            if goal.stars_in > 0.0 {
                self.due = Some(stars);
            } else {
                out.push(Event::Stars(stars));
            }
        }
    }

    /// Whether a retry does without this one, who was there before the goal and did not live to see it.
    fn stays_down(&self, id: &str) -> bool {
        let person = &self.mission.people[id];
        let came_before = person.from < self.goal && self.mission.goals[person.from..self.goal].iter().any(|g| g.fits(&self.tags));
        came_before && person.drives.is_none() && !self.check.people.contains_key(id)
    }

    fn keep(&mut self, s: &Sight) {
        let cars = s.cars.iter().map(|(id, c)| (id.clone(), (c.at, c.yaw))).collect();
        // Whoever is to come along is beside the player after a retry, however far away they were left.
        let brought = if let What::Lead { who, .. } = &self.now().what { who.as_slice() } else { &[] };
        let behind = s.at - forward(s.yaw) * if s.driving.is_some() { 3.5 } else { 1.0 };
        let place = |id: &String, at: Vec2| if brought.contains(id) && at.distance(s.at) > LOSE_LEAST { behind } else { at };
        let people = s.people.iter().filter(|(_, p)| !p.dead).map(|(id, p)| (id.clone(), place(id, p.at))).collect();
        let (driving, drove, tags) = (s.driving.clone(), s.driving.clone().or(self.drove.clone()), self.tags.clone());
        self.check = Check { goal: self.goal, at: s.at, height: s.height, yaw: s.yaw, driving, drove, cars, people, tags };
    }

    /// Nobody drives a long way twice.
    fn roll(&mut self, s: &Sight) {
        let goal = self.now();
        let car = match (&goal.what, &s.driving) {
            (What::Go { car: Some(car), .. } | What::Deliver { car: Some(car), .. }, _) | (What::Lead { .. }, Some(car)) => car,
            _ => return,
        };
        let calm = goal.limit.is_none() && goal.stars == 0 && s.stars == 0 && !s.flying;
        let sound = s.cars.get(car).is_some_and(|c| c.shape > 0.5);
        if calm && sound && s.driving.as_ref() == Some(car) && self.check.goal == self.goal && s.at.distance(self.check.at) > ROLLS {
            self.keep(s);
        }
    }

    /// What earlier goals handed out for the fight that begins now, when it brings nothing itself. An arrest takes it away.
    pub fn handed_out(&self) -> Vec<(String, u32)> {
        let now = self.now();
        if !now.gives.is_empty() || !matches!(now.what, What::Eliminate { .. } | What::Protect { .. }) {
            return Vec::new();
        }
        self.mission.goals[..self.goal].iter().filter(|g| g.fits(&self.tags)).flat_map(|g| g.gives.iter().cloned()).collect()
    }

    /// What the guards of the hideout were told last.
    pub fn guards(&self) -> Option<Guards> {
        let told = self.mission.goals[..=self.goal.min(self.mission.goals.len() - 1)].iter().rev();
        told.filter(|g| g.fits(&self.tags)).find_map(|g| g.guards).or(self.mission.truce.then_some(Guards::Truce))
    }

    /// At the right place, but not at the right height.
    fn high_enough(&self, s: &Sight) -> bool {
        self.now().level.is_none_or(|[low, high]| (low..=high).contains(&s.height))
    }
    fn level_hint(&mut self, s: &Sight) {
        let near = self.spots().iter().enumerate().any(|(n, p)| !self.is_taken(n) && p.distance(s.at) < 40.0);
        let flies = matches!(
            &self.now().what,
            What::Go { car: Some(_), .. } | What::Deliver { car: Some(_), .. } | What::Collect { car: Some(_), .. }
        );
        let on_foot = !flies && !s.flying;
        // The goal's own words come first, or nobody would ever read them.
        let read = self.spent > READ_SECONDS;
        if let Some([low, high]) = self.now().level.filter(|_| read && near && !self.high_enough(s)) {
            let hint = match () {
                () if high < 0.0 => "Dive. Hold {crouch}.",
                () if on_foot && s.height < low => "It is higher up. Take the lift or the stairs.",
                () if on_foot => "Go down to the street.",
                () if s.height < low => "Fly higher.",
                () => "Fly lower.",
            };
            self.warning = Some(hint.into());
        } else if near && s.flying && matches!(self.now().what, What::Deliver { .. }) {
            self.warning = Some("Set it down.".into());
        }
    }

    /// Near enough to a scene for it to go on.
    pub fn in_scene(&self, at: Vec2) -> bool {
        self.scene_at.is_none_or(|(p, radius)| p.distance(at) <= radius)
    }

    /// Says the lines of a scene, one after the other, while the player is near.
    fn scene(&mut self, s: &Sight, out: &mut Vec<Event>) {
        let What::Talk { with, radius, lines, .. } = &self.mission.goals[self.goal].what else { return };
        // Nobody is heard through a tower: who stands far above or below is not there yet.
        let hears = |p: &&Seen| (p.height - s.height).abs() < FLOORS;
        let who = with.first().map(|id| s.people.get(id).filter(hears).map_or(Vec2::INFINITY, |p| p.at));
        self.scene_at = who.or(self.spots().first().copied()).map(|p| (p, *radius));
        if !self.in_scene(s.at) {
            return;
        }
        if s.skip {
            (self.line, self.line_left) = (lines.len(), 0.0);
        }
        self.line_left -= s.dt;
        if self.line_left <= 0.0 && self.line < lines.len() {
            if let Some((who, text)) = lines[self.line].split_once(": ") {
                out.push(Event::Say(who.into(), text.into()));
                self.line_left = line_seconds(text);
            }
            self.line += 1;
        }
    }

    /// Somebody swims beside the player: what the waves do to them, what they say, and whether they get a hand.
    fn swim(&mut self, s: &Sight, out: &mut Vec<Event>) {
        let mission = self.mission.clone();
        let What::Follow { who, swim: Some(rules), .. } = &mission.goals[self.goal].what else { return };
        let Some(p) = s.people.get(who).filter(|p| !p.dead && p.height < AFLOAT) else { return };
        let mut say = |line: &String| out.extend(line.split_once(": ").map(|(who, text)| Event::Say(who.into(), text.into())));
        let name = &mission.people[who].name;
        let left = p.at.distance(self.spots()[0]);
        let t = &mut self.swimming;
        t.whole = t.whole.max(left).max(1.0);
        t.rocks -= s.dt;
        if let Some(waited) = &mut t.asks {
            *waited += s.dt;
            if s.hand {
                (t.asks, t.breath) = (None, 1.0);
                self.tags.insert(ASKED.into());
                say(&rules.thanks);
            } else {
                self.warning = Some(format!("{name} asks for a hand"));
            }
            return;
        }
        if s.hand && !self.tags.contains(HELPED) {
            self.tags.insert(HELPED.into());
            say(&rules.unasked);
            return;
        }
        if s.speed.abs() > rules.calm && p.at.distance(s.at) < WAKE[usize::from(!s.riding)] {
            (t.breath, t.rocks) = (t.breath - s.dt / PUTS_OFF, 1.0);
            if !std::mem::replace(&mut t.waves, true) {
                say(&rules.waves);
            }
            self.warning = Some(format!("Slower. Your waves go over {name}"));
        } else {
            t.breath = (t.breath + s.dt / RESTS).min(1.0);
        }
        if t.breath <= 0.0 {
            t.asks = Some(0.0);
            say(&rules.asks);
            return;
        }
        // The first one before they have got far, the last one before they are there.
        let done = 1.0 - left / t.whole;
        if t.said < rules.says.len() && done > (t.said as f32 + 0.3) / rules.says.len() as f32 {
            say(&rules.says[t.said]);
            t.said += 1;
        }
    }

    /// Whoever is on watch. Returns why it is over when it had to stay a secret.
    fn watch(&mut self, s: &Sight, out: &mut Vec<Event>) -> Option<String> {
        let goal = &self.mission.goals[self.goal];
        let secret = goal.secret || matches!(goal.what, What::Shadow { .. });
        if self.tags.contains(SEEN) && !secret {
            self.notice = 0.0;
            return None;
        }
        let best = self
            .watchers()
            .filter_map(|id| Some((id, s.people.get(id).filter(|p| !p.dead)?)))
            .map(|(id, p)| (id, notices(p.at, p.yaw, s.at, s.pace, p.clear)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let name = best.map(|(id, _)| capital(&self.mission.people[id].name));
        self.notice = suspicion(self.notice, best.map_or(0.0, |b| b.1), s.dt);
        if self.notice < 1.0 && !s.alarm {
            if let Some(name) = name.filter(|_| self.notice > 0.3) {
                self.warning = Some(format!("{name} is looking this way."));
            }
            return None;
        }
        if secret {
            return Some(format!("{} saw you.", name.unwrap_or("Somebody".into())));
        }
        self.tags.insert(SEEN.into());
        out.push(Event::Noticed);
        None
    }

    fn reached(&mut self, s: &Sight, out: &mut Vec<Event>) -> bool {
        let spot = self.spots().first().copied().unwrap_or_default();
        let what = &self.mission.goals[self.goal].what;
        let at = |id: &str| s.people.get(id).filter(|p| !p.dead).map(|p| p.at);
        let drives = |car: &Option<String>| car.is_none() || s.driving == *car;
        let down = |id: &String| self.fallen.contains(id);
        match what {
            What::Go { radius, car, .. } => drives(car) && s.at.distance(spot) <= *radius && self.high_enough(s),
            What::Enter { car } => s.driving.as_ref() == Some(car),
            What::Deliver { radius, car, .. } => {
                // A helicopter that hangs still just above the ground has not been put down.
                let stands = s.speed.abs() < STOPPED && !s.flying;
                drives(car) && s.at.distance(spot) <= *radius && stands && self.high_enough(s)
            }
            What::Lead { who, radius, .. } => {
                let there = |id: &String| at(id).is_some_and(|p| p.distance(spot) <= *radius + 4.0);
                s.at.distance(spot) <= *radius && who.iter().all(there)
            }
            What::Look { far, seconds, photo, .. } => {
                if s.looking && s.at.distance(spot) <= *far && self.held < *seconds {
                    self.held += s.dt;
                    if *photo && self.held >= *seconds {
                        out.push(Event::Photo);
                    }
                }
                self.held >= *seconds
            }
            What::Hack { .. } => self.hacked,
            What::Follow { who, radius, .. } => at(who).is_some_and(|p| p.distance(spot) <= FOLLOW_RADIUS && p.distance(s.at) <= *radius),
            What::Chase { who, radius, stay: true, .. } => {
                let runner = at(who);
                self.at_the_end(who, runner) && runner.is_some_and(|p| p.distance(s.at) <= *radius)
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
            What::LoseWanted { seconds, .. } => {
                s.stars == 0 && (self.heat_seen || self.spent > QUIET_SECONDS) || seconds.is_some_and(|t| self.spent >= t)
            }
            What::Collect { radius, car, .. } => {
                let able = drives(car) && self.high_enough(s);
                for n in 0..self.places[self.goal].len() {
                    if able && !self.taken[n] && self.places[self.goal][n].distance(s.at) <= *radius {
                        self.taken[n] = true;
                        out.push(Event::Collected(n));
                    }
                }
                self.taken.iter().all(|t| *t)
            }
            What::Protect { seconds, against, .. } => self.spent >= *seconds && against.iter().all(down),
            What::Talk { lines, .. } => self.line == lines.len() && self.line_left <= 0.0,
            What::Shadow { who, .. } => {
                let end = self.spots().last().copied().unwrap_or_default();
                at(who).is_some_and(|p| p.distance(end) <= FOLLOW_RADIUS)
            }
            What::Take { .. } if !self.high_enough(s) => false,
            What::Take { seconds, radius, who, .. } => match s.thing {
                Some(thing) => thing.taken,
                None => {
                    let seat = who.as_ref().and_then(|id| self.mission.people[id].rides.as_ref());
                    if s.at.distance(spot) <= *radius && (seat.is_none() || s.driving.as_ref() == seat) {
                        self.held += s.dt;
                    }
                    self.held >= *seconds && who.as_ref().is_none_or(|id| s.aboard.contains(id))
                }
            },
            What::Choice { picks, .. } => {
                let tag = s.chosen.and_then(|n| picks.get(n)).map(|p| p.tag.clone());
                let made = picks.iter().any(|p| self.tags.contains(&p.tag));
                if let Some(tag) = tag.filter(|_| !made) {
                    self.tags.insert(tag);
                    return true;
                }
                made
            }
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
        let cars: Vec<String> = self
            .ahead()
            .filter_map(|g| match &g.what {
                What::Go { car, .. } | What::Deliver { car, .. } | What::Collect { car, .. } => car.clone(),
                What::Enter { car } => Some(car.clone()),
                _ => None,
            })
            .collect();
        for id in &cars {
            match s.cars.get(id) {
                Some(car) if car.shape <= 0.0 => return Some(LOST_CAR.into()),
                None if mission.cars[id].from <= self.goal => gone = true,
                _ => {}
            }
        }
        if let Some((id, least)) = &goal.shape {
            match s.cars.get(id) {
                Some(car) if car.shape < *least => return Some(format!("{} took too much damage.", capital(&mission.cars[id].name))),
                None => gone = true,
                _ => {}
            }
        }

        if let What::Chase { who, stay: true, .. } = &goal.what
            && s.people.get(who).is_some_and(|p| p.hurt && !p.dead)
        {
            return Some(format!("You hurt {}.", capital(&mission.people[who].name)));
        }
        if let What::Follow { who, .. } = &goal.what
            && self.swimming.asks.is_some_and(|t| t > WAITS)
        {
            return Some(format!("{} asked, and nobody came.", capital(&mission.people[who].name)));
        }
        // Whoever a later goal needs is missed at once: at that goal it would be too late, a retry brings back only the living.
        for id in self.ahead().flat_map(friends) {
            if s.people.get(id).is_some_and(|p| p.dead) {
                return Some(format!("{} is dead.", capital(&mission.people[id].name)));
            }
        }
        gone |= friends(goal).any(|id| !s.people.contains_key(id));
        // Somebody to go for who never came. One who has been met and is gone was taken away after the fight.
        let targets: Vec<&String> = match &goal.what {
            What::Eliminate { who } | What::Protect { against: who, .. } => who.iter().collect(),
            What::Chase { who, .. } => vec![who],
            What::Collect { rival: Some(rival), .. } => vec![rival],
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

    /// Whoever runs or drives away has come to the last place.
    fn at_the_end(&self, who: &str, runner: Option<Vec2>) -> bool {
        let near = if self.mission.people[who].wheel(self.goal).is_some() { 14.0 } else { 2.0 };
        self.spots().last().zip(runner).is_some_and(|(end, p)| end.distance(p) < near)
    }

    /// Too far from somebody for too long.
    fn distance(&mut self, goal: &Goal, s: &Sight) -> Option<String> {
        let at = |id: &str| s.people.get(id).filter(|p| !p.dead);
        // "the guard" within a sentence, "The guard" at its start.
        let plain = |id: &String| self.mission.people[id].name.as_str();
        let name = |id: &String| capital(plain(id));
        let (far, seconds, lost, hint) = match &goal.what {
            What::Follow { who, radius, .. } => {
                let far = at(who)?.at.distance(s.at) > LOSE_LEAST.max(radius * 3.0);
                (far, LOSE_SECONDS, format!("You lost {}.", plain(who)), format!("Too far from {}", plain(who)))
            }
            What::Shadow { who, far, .. } => {
                let far = at(who)?.at.distance(s.at) > *far;
                (far, LOSE_SECONDS, format!("You lost {}.", plain(who)), format!("Too far from {}", plain(who)))
            }
            What::Protect { who, .. } => {
                let far = at(who)?.at.distance(s.at) > LOSE_LEAST;
                (far, LOSE_SECONDS, format!("You left {} alone.", plain(who)), format!("Too far from {}", plain(who)))
            }
            What::Lead { who, .. } => {
                let away = who.iter().find(|id| at(id).is_some_and(|p| p.at.distance(s.at) > LOSE_LEAST));
                let name = away.map_or("", plain);
                (away.is_some(), LOSE_SECONDS, format!("You left {name} behind."), format!("Too far from {name}"))
            }
            What::Collect { rival: Some(rival), .. } => {
                let there = at(rival)?.at;
                let first = (0..self.spots().len()).any(|n| !self.is_taken(n) && self.spots()[n].distance(there) < RIVAL_REACH);
                return first.then(|| format!("{} was faster.", name(rival)));
            }
            What::Chase { who, stay, .. } => {
                let runner = at(who)?.at;
                let drives = self.mission.people[who].wheel(self.goal).is_some();
                let ends = self.spots().last().is_some_and(|p| p.distance(runner) < if drives { 9.0 } else { 3.0 });
                // In a car they stop there, and whoever is right behind them has them.
                let behind = drives && runner.distance(s.at) < BEHIND;
                if !stay && ends && self.held == 0.0 && !behind {
                    return Some(got_away(&self.mission.people[who].name));
                }
                // The same when they have stopped at the end: whoever stands there gets away from nobody who is still coming.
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

/// Those without whom a goal cannot be done.
fn friends(goal: &Goal) -> impl Iterator<Item = &String> {
    let who = match &goal.what {
        What::Follow { who, .. } | What::Protect { who, .. } | What::Shadow { who, .. } | What::Chase { who, stay: true, .. } => {
            std::slice::from_ref(who)
        }
        What::Talk { with, .. } | What::Lead { who: with, .. } => with.as_slice(),
        _ => &[],
    };
    goal.needs.iter().chain(who)
}

fn got_away(name: &str) -> String {
    format!("{} got away.", capital(name))
}

/// "the guard" at the start of a sentence.
pub fn capital(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map(|c| c.to_uppercase().collect::<String>() + letters.as_str()).unwrap_or_default()
}
