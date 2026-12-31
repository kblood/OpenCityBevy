//! Mission files: `assets/missions/*.json`, one mission each. A file says who and what takes part, where, and the goals in order.

use crate::{
    map::Map,
    places::{FILE, Places, city_anchors},
    run::SEEN,
    sea,
};
use glam::Vec2;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mission {
    pub id: String,
    pub name: String,
    /// The full name of whoever gives it; the first name is used in talk.
    pub giver: String,
    pub giver_seed: u32,
    /// What they say on the phone.
    pub about: String,
    pub pays: i64,
    /// May be done again, for a little more each time.
    #[serde(default)]
    pub again: bool,
    /// Missions that must be finished before the giver rings: all of them, and `a|b` is one of the two.
    #[serde(default)]
    pub after: Vec<String>,
    pub start: Place,
    #[serde(default)]
    pub people: BTreeMap<String, Actor>,
    #[serde(default)]
    pub cars: BTreeMap<String, Car>,
    pub goals: Vec<Goal>,
    /// What the giver writes afterwards.
    #[serde(default)]
    pub thanks: String,
    /// The talk on the phone when their call is answered; without it they say `about`.
    #[serde(default)]
    pub call: Vec<String>,
    /// Paid on top when nobody noticed the player.
    #[serde(default)]
    pub quiet: i64,
    /// What a radio station says about it afterwards, by the station's id.
    #[serde(default)]
    pub news: BTreeMap<String, String>,
    /// A hideout that is kept for it, also without a `take` goal there.
    #[serde(default)]
    pub hideout: Option<String>,
    /// The guards there let the player come and go.
    #[serde(default)]
    pub truce: bool,
    /// The player's weapons stay where they are while it is on.
    #[serde(default)]
    pub unarmed: bool,
    /// Nobody brings the player's own car while it is on.
    #[serde(default)]
    pub no_cars: bool,
    /// The army's depot takes the player for a guest until somebody notices them.
    #[serde(default)]
    pub depot: bool,
    /// The mission that goes on where this one ends, without a ring and whoever is after the player.
    #[serde(default)]
    pub next: Option<String>,
    /// Set for what stands beside the main story, see `docs/SIDESTORIES.md`.
    #[serde(default)]
    pub side: Option<Side>,
    /// Sequences of `assets/scenes`, by the moment they are for: `start`, `end`, `end/<tag>` instead of it after that choice, or the
    /// number of a goal, from 1. See `docs/SEQUENCES.md`.
    #[serde(default)]
    pub films: BTreeMap<String, String>,
    /// One of its `people`: a resident of the city, who asks for it in a talk. It has no mark, no ring and no call, and it begins
    /// with [`Begin`](crate::wants::Begin). See `docs/PEOPLE.md`.
    #[serde(default)]
    pub asked_by: Option<String>,
}

/// How a side story is found. Without `who` its giver rings, after everybody of the main story.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Side {
    /// One of its `people`, who stands in the street and never rings.
    pub who: Option<String>,
    /// What they call out when the player comes near.
    pub hails: Vec<String>,
    /// What a radio station says once while they wait, by the station's id.
    pub radio: BTreeMap<String, String>,
}

/// What the guards of the hideout are told when a goal starts. It holds until another goal says something else.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Guards {
    Truce,
    Alarm,
}

/// An anchor's name, a name from `places.json` (which gives its `[x, z]` and optionally a yaw), or a point `[x, z]`, resolved
/// when the mission is read. `hideout/<id>` is the heart of a hideout and `hideout/<id>/<mark>` a place in it, once the
/// hideouts are there.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Place {
    Named(String),
    Point([f32; 2]),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Actor {
    pub name: String,
    pub seed: u32,
    #[serde(default)]
    pub at: Option<Place>,
    /// Sits at the wheel of this car instead of standing somewhere.
    #[serde(default)]
    pub drives: Option<String>,
    /// From these goals on they are at the wheel of something else, or on their feet: `[[2, "hatch"], [3, null]]`.
    #[serde(default)]
    pub later: Vec<(usize, Option<String>)>,
    #[serde(default)]
    pub yaw: f32,
    /// After a followed walk they ride along in this car when the player drives it. Without a place of their own they are in it from
    /// the start.
    #[serde(default)]
    pub rides: Option<String>,
    pub does: Does,
    #[serde(default)]
    pub weapon: Option<String>,
    /// Comes when this goal starts.
    #[serde(default)]
    pub from: usize,
    /// Where they walk to and fro while they watch.
    #[serde(default)]
    pub round: Vec<Place>,
    /// Stays away when a hideout with guards of its own is used.
    #[serde(default)]
    pub stand_in: bool,
    /// Where one who was adrift is once they are ashore.
    #[serde(default)]
    pub lands: Option<Place>,
    /// Called out by one who is adrift: when the player comes near, and when they come over.
    #[serde(default)]
    pub calls: Vec<String>,
}
impl Actor {
    /// Whose wheel they are at during a goal.
    pub fn wheel(&self, goal: usize) -> Option<&String> {
        self.later.iter().rev().find(|(from, _)| *from <= goal).map_or(self.drives.as_ref(), |(_, car)| car.as_ref())
    }
    /// Everything they drive from this goal on.
    pub fn wheels(&self, goal: usize) -> impl Iterator<Item = &String> {
        self.wheel(goal).into_iter().chain(self.later.iter().filter(move |(from, _)| *from > goal).filter_map(|(_, car)| car.as_ref()))
    }
    /// The car they sit in as a passenger from the start.
    pub fn aboard(&self) -> Option<&String> {
        self.rides.as_ref().filter(|_| self.at.is_none() && self.drives.is_none())
    }
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Does {
    /// Stands or sits and waits; walks when a `follow` goal says so.
    Waits,
    /// Watches a spot; runs away when shot or aimed at.
    Guards,
    /// Watches a spot and shoots at the player who comes too near.
    Fights,
    /// Goes for whoever a `protect` goal is about, or else the player.
    Attacks,
    /// Hunts the player's car with their own.
    Hunts,
    /// Runs or drives for a place of a `chase` goal.
    Flees,
    /// Guards a place on a round and fights once the player is noticed.
    Watches,
    /// Sits on something that floats in the bay and waves, until a `take` goal has them come over into what they `rides`.
    Adrift,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Car {
    pub name: String,
    pub model: String,
    /// `#rrggbb`
    pub paint: String,
    /// Without a place the car arrives by road from out of sight.
    #[serde(default)]
    pub at: Option<Place>,
    #[serde(default)]
    pub yaw: f32,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub from: usize,
    /// Only there in case the player wants it; no goal asks for it.
    #[serde(default)]
    pub spare: bool,
    /// The story's own words lend or give it to the player: the prompt says GET IN, as at their own, and not STEAL.
    #[serde(default)]
    pub lent: bool,
    /// How many times it is saved from burning out: with four stars a tank is hit within seconds.
    #[serde(default)]
    pub tough: u8,
}
impl Car {
    pub fn colour(&self) -> u32 {
        u32::from_str_radix(self.paint.trim_start_matches('#'), 16).unwrap_or(0x80_80_80)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Goal {
    pub text: String,
    #[serde(flatten)]
    pub what: What,
    /// Said when the goal starts: `"Iona: The blue coupe ..."`.
    #[serde(default)]
    pub says: Vec<String>,
    /// Seconds until it is too late.
    #[serde(default)]
    pub limit: Option<f32>,
    /// Fails when the named car's shape falls below this.
    #[serde(default)]
    pub shape: Option<(String, f32)>,
    /// People who must stay alive and near.
    #[serde(default)]
    pub needs: Vec<String>,
    /// The police come when this goal starts: so many stars. While the player is to hold out, they come again if they lose them.
    #[serde(default)]
    pub stars: u8,
    /// Those stars when the goal is tried again; the first time they are left from the goal before.
    #[serde(default)]
    pub stars_again: u8,
    /// A head start: the stars come only so many seconds after the goal began, or when it is done, if that is sooner.
    #[serde(default)]
    pub stars_in: f32,
    /// The police's helicopter comes out over the player at once, and goes home when this goal ends, however it does.
    #[serde(default)]
    pub air: bool,
    /// Who can notice the player now. Then the tag `seen` is set and they fight.
    #[serde(default)]
    pub watchers: Vec<String>,
    /// To be noticed is the end of it.
    #[serde(default)]
    pub secret: bool,
    /// Only with this tag, or without it: `"loud"`, `"!seen"`, `"bank-plan/loud"` for a choice in another mission, and `"a & !b"`.
    #[serde(default)]
    pub when: Option<String>,
    /// Weapons and rounds the player gets when it starts.
    #[serde(default)]
    pub gives: Vec<(String, u32)>,
    /// The player has to be this high as well, from and to: under water, in the air, or on an upper floor.
    #[serde(default)]
    pub level: Option<[f32; 2]>,
    #[serde(default)]
    pub guards: Option<Guards>,
    /// Somebody who may do so sends the police home when it starts.
    #[serde(default)]
    pub called_off: bool,
    /// Something burns at its place while the player is there.
    #[serde(default)]
    pub fire: bool,
    /// Neither the map nor a ring on the ground shows where it is: the lines and the goal's text tell.
    #[serde(default)]
    pub unmarked: bool,
}
impl Goal {
    /// What has to be true for it: `"loud"`, `"!seen"`.
    pub fn conditions(&self) -> impl Iterator<Item = &str> {
        self.when.iter().flat_map(|w| w.split('&')).map(str::trim)
    }
    pub fn fits(&self, tags: &BTreeSet<String>) -> bool {
        self.conditions().all(|c| holds(c, tags))
    }
}
pub fn holds(condition: &str, tags: &BTreeSet<String>) -> bool {
    match condition.strip_prefix('!') {
        Some(not) => !tags.contains(not),
        None => tags.contains(condition),
    }
}

/// Somebody who has only just learnt to swim. Waves put them off, and a hand is there for when they ask for it. All lines are spoken by
/// somebody, `"Mr Pim: ..."`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Swim {
    /// Whoever moves faster than this beside them makes waves, m/s.
    pub calm: f32,
    /// Said along the way, spread evenly.
    pub says: Vec<String>,
    /// When the first waves come.
    pub waves: String,
    /// Asks for a hand.
    pub asks: String,
    /// Has got the hand that they asked for.
    pub thanks: String,
    /// Has got one that they did not ask for.
    pub unasked: String,
}
impl Swim {
    fn lines(&self) -> impl Iterator<Item = &String> {
        self.says.iter().chain([&self.waves, &self.asks, &self.thanks, &self.unasked])
    }
}
/// The tags of a mission in which somebody who swims asked for a hand, and in which they got one that they did not ask for.
pub const ASKED: &str = "asked";
pub const HELPED: &str = "helped";

/// One way to go on. The tag is kept with the finished mission, so that others can come `after` `mission/tag`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pick {
    pub text: String,
    pub tag: String,
    #[serde(default)]
    pub note: String,
    /// Added to the payment, or taken from it.
    #[serde(default)]
    pub pays: i64,
    /// What the radio says after this choice, as `news` of the mission.
    #[serde(default)]
    pub news: BTreeMap<String, String>,
}

/// The acts a `hack` goal may name: the same names as `oc_contract::HACK_ACTS`, which a test keeps equal (`oc-contract` is only there with the game).
pub const HACK_ACTS: [&str; 15] = [
    "watch",
    "loop",
    "wipe",
    "unlock",
    "lock",
    "alarm off",
    "divert",
    "lights out",
    "green",
    "all red",
    "payout",
    "start",
    "lure",
    "open boot",
    "stop",
];

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "goal", rename_all = "snake_case")]
pub enum What {
    /// Reach a place, in `car` when it is given.
    Go {
        to: Place,
        #[serde(default = "nine")]
        radius: f32,
        #[serde(default)]
        car: Option<String>,
    },
    /// Drive this car.
    Enter {
        car: String,
    },
    /// Stop at a place: with `car`, or on foot with what was collected.
    Deliver {
        to: Place,
        #[serde(default = "nine")]
        radius: f32,
        #[serde(default)]
        car: Option<String>,
    },
    /// Stay near somebody who walks to a place.
    Follow {
        who: String,
        to: Place,
        #[serde(default = "nine")]
        radius: f32,
        /// They swim there, straight on, and by themselves if they can.
        #[serde(default)]
        swim: Option<Swim>,
    },
    /// Catch somebody who runs or drives away: be within `radius` for `hold` seconds.
    Chase {
        who: String,
        to: Vec<Place>,
        #[serde(default = "nine")]
        radius: f32,
        #[serde(default)]
        hold: f32,
        /// They are not to be caught or hurt: the player stays with them as far as they go.
        #[serde(default)]
        stay: bool,
        /// They do not know that they are followed, so at the wheel they stop at red like everybody else.
        #[serde(default)]
        lawful: bool,
    },
    Eliminate {
        who: Vec<String>,
    },
    Survive {
        seconds: f32,
    },
    /// Get to a place with nobody within `radius`.
    Escape {
        from: String,
        to: Place,
        radius: f32,
    },
    /// No stars any more; or so many `seconds` have gone, where a helicopter may come that nobody can outrun. The goal after it says
    /// who calls the police off.
    LoseWanted {
        #[serde(default)]
        hint: Option<Place>,
        #[serde(default)]
        seconds: Option<f32>,
    },
    Collect {
        at: Vec<Place>,
        #[serde(default = "two")]
        radius: f32,
        /// From this car or boat.
        #[serde(default)]
        car: Option<String>,
        /// Somebody who comes for the same things from the other end. The first they get is the end of it.
        #[serde(default)]
        rival: Option<String>,
    },
    /// Bring people who come after the player to a place, on foot or in whatever the player drives.
    Lead {
        who: Vec<String>,
        to: Place,
        #[serde(default = "nine")]
        radius: f32,
    },
    /// Take a good look at something, `height` over the ground, from no farther than `far`.
    Look {
        at: Place,
        #[serde(default)]
        height: f32,
        #[serde(default = "thirty")]
        far: f32,
        seconds: f32,
        /// It is for a picture: a camera clicks when the look was long enough. The one on the phone has no part in it.
        #[serde(default)]
        photo: bool,
    },
    /// A hack goes in on a target of the city, with the Hacking app on the phone: `target` is its number and `act` one of
    /// `oc_contract::HACK_ACTS`, such as `loop` or `alarm off`. The goal is done in the frame the hack goes in; `at` is where it is.
    Hack {
        target: u32,
        act: String,
        at: Place,
    },
    /// Keep somebody alive until the time is over and their attackers are down.
    Protect {
        who: String,
        seconds: f32,
        against: Vec<String>,
    },
    /// A scene: lines one after the other, while the player is near the first of `with`, or near a place. With neither it is a
    /// call, and goes on anywhere.
    Talk {
        #[serde(default)]
        with: Vec<String>,
        #[serde(default)]
        to: Option<Place>,
        #[serde(default = "six")]
        radius: f32,
        lines: Vec<String>,
    },
    /// Go after somebody who walks from place to place and looks back at each, without being noticed.
    Shadow {
        who: String,
        to: Vec<Place>,
        #[serde(default = "far")]
        far: f32,
    },
    /// Stay at a place for so long, to take something or to work on something. In a hideout that answers it is a thing there.
    Take {
        thing: String,
        at: Place,
        seconds: f32,
        #[serde(default = "two")]
        radius: f32,
        /// A hideout's id; empty for the nearest that is free.
        #[serde(default)]
        hideout: Option<String>,
        /// It is somebody who is adrift: the goal is done when they sit in what they `rides`, with the player at its wheel.
        #[serde(default)]
        who: Option<String>,
        /// Shown instead of the goal's text while they come over.
        #[serde(default)]
        hold: Option<String>,
    },
    Choice {
        ask: String,
        picks: Vec<Pick>,
    },
}
fn six() -> f32 {
    6.0
}
fn thirty() -> f32 {
    30.0
}
fn far() -> f32 {
    45.0
}
fn nine() -> f32 {
    9.0
}
fn two() -> f32 {
    2.0
}

/// How near is near enough to start a mission in its ring.
pub const START_RADIUS: f32 = 2.5;
/// Below this a car, or a walker, has stopped at a delivery.
pub const STOPPED: f32 = 2.0;
/// A place of an escape or a followed walk counts as reached within this.
pub const ESCAPE_RADIUS: f32 = 18.0;
pub const FOLLOW_RADIUS: f32 = 2.0;
/// What a repeated errand brings more each time, and how often that is added. The top stays under twice the first pay: a bigger one made
/// an errand of two minutes without any risk the best paid work of the city.
const AGAIN_BONUS: i64 = 5;
const AGAIN_MOST: u32 = 20;

impl Mission {
    /// A mission with its names of places left as they are: anchors of the city, or hideouts.
    pub fn parse(text: &str) -> Result<Mission, String> {
        Mission::parse_with(text, &Places::default(), None)
    }

    /// A mission with its names of places turned into points. A name that is neither in `places` nor a hideout is an anchor of the
    /// city: with `anchors` given, it must be one of those, or it is an error.
    pub fn parse_with(text: &str, places: &Places, anchors: Option<&BTreeSet<String>>) -> Result<Mission, String> {
        let mut mission: Mission = serde_json::from_str(text).map_err(|e| e.to_string())?;
        mission.resolve(places, anchors)?;
        mission.check()?;
        Ok(mission)
    }

    /// Every name of a place in the file becomes its point; a yaw of the place goes to a person or car placed there without one.
    fn resolve(&mut self, places: &Places, anchors: Option<&BTreeSet<String>>) -> Result<(), String> {
        let name = |place: &mut Place| -> Result<Option<f32>, String> {
            let Place::Named(text) = place else { return Ok(None) };
            if let Some(entry) = places.get(text) {
                let yaw = entry.yaw;
                *place = Place::Point(entry.at);
                return Ok(yaw);
            }
            let known = text.starts_with("hideout/") || anchors.is_none_or(|all| all.contains(text.as_str()));
            if known { Ok(None) } else { Err(format!("no place or anchor called {text}")) }
        };
        name(&mut self.start)?;
        for p in self.people.values_mut() {
            if let Some(at) = p.at.as_mut()
                && let Some(yaw) = name(at)?
                && p.yaw == 0.0
            {
                p.yaw = yaw;
            }
            if let Some(lands) = p.lands.as_mut() {
                name(lands)?;
            }
            for r in &mut p.round {
                name(r)?;
            }
        }
        for c in self.cars.values_mut() {
            if let Some(at) = c.at.as_mut()
                && let Some(yaw) = name(at)?
                && c.yaw == 0.0
            {
                c.yaw = yaw;
            }
        }
        for goal in &mut self.goals {
            match &mut goal.what {
                What::Go { to, .. }
                | What::Deliver { to, .. }
                | What::Follow { to, .. }
                | What::Escape { to, .. }
                | What::Lead { to, .. }
                | What::Take { at: to, .. }
                | What::Look { at: to, .. }
                | What::Talk { to: Some(to), .. } => {
                    name(to)?;
                }
                What::LoseWanted { hint: Some(hint), .. } => {
                    name(hint)?;
                }
                What::Hack { at: to, act, .. } => {
                    if !HACK_ACTS.contains(&act.as_str()) {
                        return Err(format!("no hack is called {act}"));
                    }
                    name(to)?;
                }
                What::Chase { to, .. } | What::Shadow { to, .. } => {
                    for p in to {
                        name(p)?;
                    }
                }
                What::Collect { at, .. } => {
                    for p in at {
                        name(p)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// All missions of a folder, by id. A broken file is an error with its name. Its `places.json` is read first, and the names of
    /// the city's anchors are checked when the city export is there.
    pub fn read_all(folder: &Path) -> Result<BTreeMap<String, Mission>, String> {
        Self::read_dir_missions(folder, folder)
    }

    /// The hacking jobs, in `hacking/` under the missions folder. They are not in `read_all`, so nothing is given or offered
    /// them unless the caller asks, as it does only when the hacking is on.
    pub fn read_hacks(folder: &Path) -> Result<BTreeMap<String, Mission>, String> {
        Self::read_dir_missions(folder, &folder.join(HACKS))
    }

    /// Every mission, the hacking jobs too: for checks that must see them all, such as the places they name.
    pub fn read_with_hacks(folder: &Path) -> Result<BTreeMap<String, Mission>, String> {
        let mut all = Self::read_all(folder)?;
        all.extend(Self::read_hacks(folder)?);
        Ok(all)
    }

    /// Whether this mission is one of the hacking jobs.
    pub fn is_hack(&self) -> bool {
        self.goals.iter().any(|g| matches!(g.what, What::Hack { .. }))
    }
}

/// The folder of the hacking jobs, under the missions folder.
pub const HACKS: &str = "hacking";

impl Mission {
    fn read_dir_missions(folder: &Path, dir: &Path) -> Result<BTreeMap<String, Mission>, String> {
        let places = Places::read(folder)?;
        let anchors = city_anchors(folder);
        let mut all = BTreeMap::new();
        for entry in oc_platform::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            if path.file_name().is_some_and(|f| f == FILE) {
                continue;
            }
            let text = oc_platform::fs::read_to_string(&path).map_err(|e| format!("{name}: {e}"))?;
            let mission = Mission::parse_with(&text, &places, anchors.as_ref()).map_err(|e| format!("{name}: {e}"))?;
            if mission.id != name {
                return Err(format!("{name}: the id is {}", mission.id));
            }
            all.insert(name, mission);
        }
        for m in all.values() {
            let known = |id: &str| match id.split_once('/') {
                Some((other, tag)) => all.get(other).is_some_and(|o| {
                    o.picks().any(|p| p.tag == tag) || (tag == SEEN && o.goals.iter().any(|g| !g.watchers.is_empty() && !g.secret))
                }),
                None => all.contains_key(id),
            };
            if let Some(lost) =
                m.after.iter().flat_map(|a| a.split('|')).find(|id| !known(id) || id.split('/').next() == Some(m.id.as_str()))
            {
                return Err(format!("{}: comes after unknown mission {lost}", m.id));
            }
            let tags = m.goals.iter().flat_map(|g| g.conditions()).map(|w| w.trim_start_matches('!'));
            if let Some(lost) = tags.filter(|t| t.contains('/')).find(|t| !known(t)) {
                return Err(format!("{}: nobody can have chosen {lost}", m.id));
            }
            if m.next.as_ref().is_some_and(|n| all.get(n).is_none_or(|n| n.after != [m.id.clone()])) {
                return Err(format!("{}: what goes on after it does not come after it", m.id));
            }
        }
        Ok(all)
    }

    pub fn first_name(&self) -> &str {
        self.giver.split(' ').next().unwrap_or(&self.giver)
    }

    /// The payment, with `done` finished runs before this one.
    pub fn pay(&self, done: u32) -> i64 {
        self.pays + if self.again { done.min(AGAIN_MOST) as i64 * AGAIN_BONUS } else { 0 }
    }

    /// Every choice in it.
    pub fn picks(&self) -> impl Iterator<Item = &Pick> {
        self.goals.iter().flat_map(|g| if let What::Choice { picks, .. } = &g.what { picks.as_slice() } else { &[] })
    }

    /// Whether its giver waits in the street instead of ringing.
    pub fn in_the_street(&self) -> bool {
        self.side.as_ref().is_some_and(|s| s.who.is_some())
    }

    /// Whether the giver has it to offer.
    pub fn open(&self, done: &BTreeMap<String, u32>) -> bool {
        (self.again || !done.contains_key(&self.id)) && self.after.iter().all(|a| a.split('|').any(|id| done.contains_key(id)))
    }

    /// Everything a file can say wrongly without a city: unknown names, numbers that make no sense, goals out of order.
    fn check(&self) -> Result<(), String> {
        let person = |id: &String| self.people.get(id).map(|_| ()).ok_or(format!("nobody is called {id}"));
        let car = |id: &String| self.cars.get(id).map(|_| ()).ok_or(format!("no car is called {id}"));
        if self.goals.is_empty() || self.id.is_empty() || self.pays <= 0 {
            return Err("needs an id, a payment and goals".into());
        }
        for (id, c) in &self.cars {
            if c.paint.len() != 7 || u32::from_str_radix(&c.paint[1..], 16).is_err() {
                return Err(format!("{id}: paint {} is not #rrggbb", c.paint));
            }
            if c.at.is_none() && !self.people.values().any(|p| p.drives.as_ref() == Some(id)) {
                return Err(format!("{id} has no place and no driver"));
            }
            if c.lent && (c.locked || self.ground(id) != Ground::Car) {
                return Err(format!("{id} cannot be lent: it is locked, or no car"));
            }
        }
        for (id, p) in &self.people {
            match &p.drives {
                Some(c) => car(c)?,
                None if p.at.is_none() && p.rides.is_none() => return Err(format!("{id} has no place")),
                None => {}
            }
            for (goal, later) in p.later.iter().filter_map(|(n, c)| Some((n, c.as_ref()?))) {
                car(later)?;
                if self.cars[later].from > *goal || self.cars[later].at.is_none() {
                    return Err(format!("{id} cannot get into {later} yet"));
                }
            }
        }
        self.people.values().filter_map(|p| p.rides.as_ref()).try_for_each(car)?;
        for (id, p) in self.people.iter().filter(|(_, p)| p.does == Does::Adrift) {
            let fetched = self.goals.iter().any(|g| matches!(&g.what, What::Take { who: Some(who), .. } if who == id));
            if !fetched || p.at.is_none() || p.rides.is_none() || p.lands.is_none() {
                return Err(format!("{id} is adrift: that needs a place, somebody to fetch them, a boat and a place ashore"));
            }
            if p.calls.len() != 2 || p.calls.iter().any(|l| !l.contains(": ")) {
                return Err(format!("{id} is adrift and calls out twice"));
            }
        }
        if let Some(who) = self.side.as_ref().and_then(|s| s.who.as_ref()) {
            person(who)?;
            if self.people[who].at.is_none() || self.people[who].from > 0 {
                return Err(format!("{who} cannot stand in the street from the start"));
            }
        }
        if let Some(who) = &self.asked_by {
            person(who)?;
            if self.people[who].at.is_none() || self.people[who].from > 0 || self.side.is_some() {
                return Err(format!("{who} cannot ask for it"));
            }
        }
        if let Some(line) = self.side.iter().flat_map(|s| &s.hails).find(|l| !l.contains(": ")) {
            return Err(format!("nobody calls out \"{line}\""));
        }
        for (n, goal) in self.goals.iter().enumerate() {
            let wrong = |why: String| format!("goal {}: {why}", n + 1);
            if goal.text.is_empty() || goal.limit.is_some_and(|l| l < 5.0) {
                return Err(wrong("needs a text and at least 5 seconds".into()));
            }
            let late = goal.stars_in != 0.0;
            let sense = goal.stars_in > 0.0 && goal.stars.max(goal.stars_again) > 0 && !matches!(goal.what, What::LoseWanted { .. });
            if late && !sense {
                return Err(wrong("a head start needs seconds and stars, and something else to do than to lose them".into()));
            }
            if goal.air && goal.stars.max(goal.stars_again) < 3 {
                return Err(wrong("the helicopter only flies for three stars".into()));
            }
            let lines: &[String] = if let What::Talk { lines, .. } = &goal.what { lines } else { &[] };
            let swim = if let What::Follow { swim, .. } = &goal.what { swim.as_ref() } else { None };
            if let Some(line) = goal.says.iter().chain(lines).chain(swim.into_iter().flat_map(Swim::lines)).find(|l| !l.contains(": ")) {
                return Err(wrong(format!("nobody says \"{line}\"")));
            }
            let people: Vec<&String> = match &goal.what {
                What::Follow { who, .. } | What::Chase { who, .. } | What::Escape { from: who, .. } => vec![who],
                What::Eliminate { who } => who.iter().collect(),
                What::Protect { who, against, .. } => against.iter().chain([who]).collect(),
                What::Talk { with, .. } => with.iter().collect(),
                What::Shadow { who, .. } => vec![who],
                What::Lead { who, .. } => who.iter().collect(),
                What::Collect { rival: Some(rival), .. } => vec![rival],
                What::Take { who: Some(who), .. } => vec![who],
                _ => Vec::new(),
            };
            for tag in goal.conditions().map(|w| w.trim_start_matches('!')) {
                let chosen =
                    self.goals[..n].iter().any(|g| matches!(&g.what, What::Choice { picks, .. } if picks.iter().any(|p| p.tag == tag)));
                let swum = self.goals[..n].iter().any(|g| matches!(g.what, What::Follow { swim: Some(_), .. }));
                if tag != SEEN && !tag.contains('/') && !chosen && !(swum && [ASKED, HELPED].contains(&tag)) {
                    return Err(wrong(format!("nobody can have chosen {tag} yet")));
                }
            }
            for id in people.into_iter().chain(&goal.needs).chain(&goal.watchers) {
                person(id).map_err(wrong)?;
                if self.people[id].from > n {
                    return Err(wrong(format!("{id} is not there yet")));
                }
            }
            let used = match &goal.what {
                What::Go { car, .. } | What::Deliver { car, .. } | What::Collect { car, .. } => car.as_ref(),
                What::Enter { car } => Some(car),
                _ => None,
            };
            for id in used.into_iter().chain(goal.shape.as_ref().map(|s| &s.0)) {
                car(id).map_err(wrong)?;
                if self.cars[id].from > n {
                    return Err(wrong(format!("{id} is not there yet")));
                }
            }
            match &goal.what {
                What::Survive { seconds } | What::Protect { seconds, .. } | What::LoseWanted { seconds: Some(seconds), .. }
                    if *seconds <= 0.0 =>
                {
                    return Err(wrong("needs seconds".into()));
                }
                What::Collect { at, .. } if at.is_empty() => return Err(wrong("nothing to collect".into())),
                What::Eliminate { who } if who.is_empty() => return Err(wrong("nobody to eliminate".into())),
                What::Chase { to, .. } | What::Shadow { to, .. } if to.is_empty() => return Err(wrong("nowhere to run".into())),
                What::Talk { lines, .. } if lines.is_empty() => return Err(wrong("nobody says anything".into())),
                What::Lead { who, .. } if who.is_empty() => return Err(wrong("nobody to lead".into())),
                What::Take { seconds, .. } | What::Look { seconds, .. } if *seconds <= 0.0 => return Err(wrong("needs seconds".into())),
                What::Take { who: Some(who), .. } if self.people[who].does != Does::Adrift => {
                    return Err(wrong(format!("{who} is not adrift")));
                }
                What::Choice { picks, .. } if picks.len() < 2 => return Err(wrong("nothing to choose".into())),
                _ => {}
            }
        }
        if self.goals.last().is_some_and(|g| matches!(g.what, What::Choice { .. })) {
            return Err("a choice needs something after it".into());
        }
        Ok(())
    }

    /// What this car, boat or aircraft moves on.
    fn ground(&self, car: &str) -> Ground {
        match self.cars.get(car).map_or("", |c| c.model.as_str()) {
            m if sea::is_boat(m) => Ground::Boat,
            m if sea::is_aircraft(m) => Ground::Air,
            _ => Ground::Car,
        }
    }

    /// Every place in the file, with what it is for and how one gets there.
    pub fn places(&self) -> Vec<(String, &Place, Ground)> {
        let mut all = vec![("the start".to_string(), &self.start, Ground::Foot)];
        let on = |p: &Actor| if p.does == Does::Adrift { Ground::Boat } else { Ground::Foot };
        all.extend(self.people.iter().filter_map(|(id, p)| Some((id.clone(), p.at.as_ref()?, on(p)))));
        all.extend(self.people.iter().filter_map(|(id, p)| Some((format!("{id} ashore"), p.lands.as_ref()?, Ground::Foot))));
        all.extend(self.people.iter().flat_map(|(id, p)| p.round.iter().map(move |r| (format!("{id}'s round"), r, Ground::Foot))));
        all.extend(self.cars.iter().filter_map(|(id, c)| Some((id.clone(), c.at.as_ref()?, self.ground(id)))));
        // Whom one brings along, or what one takes, may be out on the water: then a boat has to get there.
        let sail = |p: &Place| matches!(p, Place::Point(p) if sea::floats(Vec2::from(*p)));
        let driven = |who: &String, goal: usize| self.people[who].wheel(goal).map(|car| self.ground(car));
        for (n, goal) in self.goals.iter().enumerate() {
            let name = format!("goal {}", n + 1);
            let foot = if goal.level.is_some_and(|l| l[1] < 0.0) { Ground::Swim } else { Ground::Foot };
            match &goal.what {
                What::Go { to, car, .. } | What::Deliver { to, car, .. } => {
                    all.push((name, to, car.as_ref().map_or(foot, |c| self.ground(c))));
                }
                What::Lead { to, .. } | What::Take { at: to, .. } if sail(to) => all.push((name, to, Ground::Boat)),
                What::Follow { to, swim: Some(_), .. } => all.push((name, to, Ground::Swim)),
                What::Follow { to, .. } | What::Lead { to, .. } => all.push((name, to, foot)),
                What::Escape { to, from, .. } => all.push((name, to, driven(from, n).unwrap_or(Ground::Car))),
                What::LoseWanted { hint: Some(to), .. } => all.push((name, to, Ground::Car)),
                What::Chase { to, who, .. } => {
                    let on = driven(who, n).unwrap_or(foot);
                    all.extend(to.iter().map(|p| (name.clone(), p, on)));
                }
                What::Talk { to: Some(to), .. } | What::Take { at: to, .. } => all.push((name, to, foot)),
                What::Hack { at, .. } => all.push((name, at, foot)),
                What::Look { at, .. } => all.push((name, at, Ground::Anywhere)),
                What::Shadow { to, .. } => all.extend(to.iter().map(|p| (name.clone(), p, foot))),
                What::Collect { at, car, .. } => {
                    let on = car.as_ref().map_or(foot, |c| self.ground(c));
                    all.extend(at.iter().map(|p| (name.clone(), p, on)));
                }
                _ => {}
            }
        }
        all
    }
}

/// How one gets to a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Foot,
    Car,
    Boat,
    Swim,
    Air,
    /// Only looked at.
    Anywhere,
}

impl Place {
    /// Where it is. `None` when there is no such anchor.
    pub fn at(&self, map: &Map) -> Option<Vec2> {
        match self {
            Place::Named(name) => map.anchors.get(name).map(|a| a.at()),
            Place::Point(p) => Some(Vec2::from(*p)),
        }
    }
}
