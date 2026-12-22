//! What the hunter asks for: the first hunt, a boar in the fields, an old stag nobody has got, and a poacher.

use crate::{
    kinds::{CROP_BOAR, OLD_STAG},
    lodge::{COUNTER, Hide, Places},
    wants::{Hero, News, See, Told, Who},
    way::{Luck, ahead, between, flat, lift, turn, yaw_of},
};
use glam::{Vec2, Vec3};

pub const FIRST_PAYS: i64 = 100;
pub const BOAR_PAYS: i64 = 220;
pub const POACHER_PAYS: i64 = 240;
pub const STAG_PAYS: i64 = 400;
/// Days until the fields or the poachers are trouble again.
const AGAIN: f64 = 3.0;
/// So many sold before the hunter trusts somebody with these.
pub const TRUST: [u32; 2] = [2, 3];
/// Before anybody speaks of the stag.
const TALES: u32 = 4;

/// West of the farm, where its last field ends.
pub const FIELD: Vec3 = Vec3::new(-1052.0, 0.0, 470.0);
pub const BOAR_SIZE: f32 = 1.25;
pub const STAG_SIZE: f32 = 1.3;
/// The stag is seen at one of these, on some days, early and late.
const GLADES: [(Vec3, &str); 4] = [
    (Vec3::new(-150.0, 0.0, -1130.0), "far out, north-west of the high seats"),
    (Vec3::new(34.0, 0.0, -1190.0), "north of the high seats"),
    (Vec3::new(-570.0, 0.0, -880.0), "by the blind in the west"),
    (Vec3::new(-1240.0, 0.0, -560.0), "out west, past the airfield"),
];
const SEEN: f32 = 0.4;

/// How fast the poacher runs, and from where on one can take them by the collar.
pub const RUNS: f32 = 4.0;
const COLLAR: f32 = 1.9;
const SLIPS: f32 = 130.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Boar,
    Poacher,
}

/// The first hunt, a step at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum First {
    #[default]
    Unasked,
    /// With the licence paid: something to shoot with is wanted.
    Weapon,
    /// Out to a high seat.
    Wait,
    /// Something lies there: bring it.
    Bring,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Thief {
    /// Bends over a wire.
    Busy {
        notice: f32,
    },
    Runs {
        way: f32,
        stuck: f32,
        last: Vec2,
    },
    Caught,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Tasks {
    pub first: First,
    /// What was asked for and is not done, and since when the last ones are.
    pub on: Option<Job>,
    pub done: [Option<f64>; 2],
    pub stag: bool,
    pub thief: Option<Thief>,
    /// Seconds without a sign of them, although they are meant to be there.
    pub(crate) gone: f32,
    /// The advice for the first wait is given.
    pub(crate) hinted: bool,
    /// The day on which the poacher got away or was not there: not before the next.
    pub(crate) missed: Option<u32>,
}

/// The place where the poacher is tonight, by the hides there are.
fn snare(places: &Places, day: u32) -> Option<Vec3> {
    let hide: Hide = *places.hides.get(Luck(u64::from(day) * 31 + 7).below(places.hides.len()))?;
    Some(hide.at + lift(ahead(hide.yaw) * 17.0, 0.0))
}

/// Where the stag is this day: on many days nowhere.
pub fn glade(day: u32) -> Option<(Vec3, &'static str)> {
    let mut luck = Luck(u64::from(day) * 1009 + 3);
    (luck.unit() < SEEN).then(|| GLADES[luck.below(GLADES.len())])
}
fn early_or_late(hour: f32) -> bool {
    between(hour, 4.8, 8.2) || between(hour, 17.5, 21.0)
}

impl Tasks {
    /// Whether the hunter offers this one now: only one at a time.
    pub fn offers(&self, job: Job, sold: u32, now: f64) -> bool {
        let rested = self.done[job as usize].is_none_or(|d| now - d >= AGAIN || now < d);
        self.on.is_none() && self.first == First::Done && sold >= TRUST[job as usize] && rested
    }
    pub fn tales(&self, sold: u32) -> bool {
        !self.stag && sold >= TALES
    }

    /// The animals that are wanted now: kind, number, size and place.
    pub fn special(&self, s: &See, sold: u32, licensed: bool) -> Vec<(&'static str, u32, f32, Vec3)> {
        let mut all = Vec::new();
        if licensed && self.on == Some(Job::Boar) && between(s.hour, 17.0, 8.0) {
            all.push(("boar", CROP_BOAR, BOAR_SIZE, FIELD));
        }
        if licensed
            && self.tales(sold)
            && early_or_late(s.hour)
            && let Some((at, _)) = glade(s.day)
        {
            all.push(("deer", OLD_STAG, STAG_SIZE, at));
        }
        all
    }

    /// Where the map shows the way.
    pub fn mark(&self, places: &Places, s: &See, lies: Option<Vec3>, licensed: bool) -> Option<Vec3> {
        match self.first {
            First::Wait => return places.hides.first().map(|h| h.at),
            First::Bring => return Some(if lies.is_some_and(|at| flat(at - COUNTER).length() > 25.0) { lies? } else { COUNTER }),
            _ => {}
        }
        match self.on? {
            // Nobody may shoot it without one: first back to the counter.
            Job::Boar if !licensed => Some(COUNTER),
            Job::Boar => Some(FIELD),
            Job::Poacher => snare(places, night(s)).filter(|_| self.missed != Some(night(s))),
        }
    }

    /// Advice, once, for somebody who sits in a hide for the first time.
    pub fn advise(&mut self, places: &Places, s: &See, told: &mut Told) {
        if self.first == First::Wait && !self.hinted && s.hero.is_some_and(|h| places.inside(h.at).is_some()) {
            self.hinted = true;
            told.tell("Sit still, and mind the wind. {block} calls, {crouch} and {block} puts out maize.");
        }
    }

    /// Whether the player can take the poacher by the collar.
    pub fn collar(&self, s: &See) -> bool {
        let at = s.folk[Who::Poacher as usize];
        let near = |h: Hero| at.is_some_and(|at| h.on_foot && !h.busy && h.at.distance(at) < COLLAR);
        matches!(self.thief, Some(Thief::Busy { .. } | Thief::Runs { .. })) && s.hero.is_some_and(near)
    }
    pub fn catch(&mut self, now: f64, told: &mut Told) {
        (self.thief, self.on) = (Some(Thief::Caught), None);
        self.done[Job::Poacher as usize] = Some(now);
        told.speak(Who::Poacher, "All right, all right! I was only untangling it.");
        told.tell("The ranger comes for the poacher and the wires.");
        told.pay(POACHER_PAYS, "Poacher caught");
    }
    /// The night is over for the poacher, one way or another.
    pub fn send_off(&mut self, told: &mut Told) {
        if self.thief.take().is_some() {
            told.add(News::Go(Who::Poacher));
        }
        self.gone = 0.0;
    }

    /// The poacher's evening: comes unseen, listens, runs, and is caught or not. Says how they want to walk: which way, how fast,
    /// and where to look.
    pub fn poach(&mut self, places: &Places, s: &See, told: &mut Told) -> Option<(Vec2, f32, Option<f32>)> {
        let (dark, tonight) = (between(s.hour, 21.0, 4.5), night(s));
        let Some(thief) = self.thief else {
            let hero = s.hero?;
            let at = snare(places, tonight)?;
            let far = flat(hero.at - at).length();
            if self.on == Some(Job::Poacher) && dark && self.missed != Some(tonight) && far < 115.0 && s.hidden(at) {
                let seed = Luck(u64::from(tonight) + 71).roll();
                told.add(News::Come { who: Who::Poacher, seed, at, yaw: yaw_of(flat(hero.at - at)) + 2.4 });
                (self.thief, self.gone) = (Some(Thief::Busy { notice: 0.0 }), 0.0);
            }
            return None;
        };
        let Some(at) = s.folk[Who::Poacher as usize] else {
            self.gone += s.dt;
            if self.gone > 2.0 {
                if thief != Thief::Caught {
                    told.speak(Who::Hunter, "I said catch, not hurt. We are done with that job.");
                    (self.on, self.done[Job::Poacher as usize]) = (None, Some(s.now()));
                }
                self.send_off(told);
            }
            return None;
        };
        self.gone = 0.0;
        let hero = s.hero?;
        let to = flat(hero.at - at);
        let (far, back) = (to.length(), yaw_of(-to));
        match thief {
            Thief::Busy { notice } => {
                if !dark {
                    self.send_off(told);
                    return None;
                }
                let speed = flat(hero.velocity).length();
                let mut hears = 4.0 + speed * if hero.low { 1.6 } else { 5.0 };
                if !hero.on_foot {
                    hears = 45.0;
                }
                if !s.held.is_empty() && hero.low {
                    // Something always rattles.
                    hears += 1.0;
                }
                let notice = if far < hears { notice + s.dt * 1.4 } else { (notice - s.dt * 0.2).max(0.0) };
                self.thief = Some(if notice >= 1.0 {
                    told.speak(Who::Poacher, "I am a birdwatcher! A birdwatcher!");
                    Thief::Runs { way: back, stuck: 0.0, last: flat(at) }
                } else {
                    Thief::Busy { notice }
                });
                Some((Vec2::ZERO, 0.0, None))
            }
            Thief::Runs { mut way, mut stuck, last } => {
                if far > SLIPS {
                    told.tell("The poacher got away. Another night, then.");
                    self.missed = Some(tonight);
                    self.send_off(told);
                    return None;
                }
                let stands = flat(at).distance(last) < 0.35 * RUNS * s.dt;
                stuck = if stands { stuck + s.dt } else { 0.0 };
                if stuck > 0.4 {
                    (way, stuck) = (way + 1.2, 0.0);
                } else {
                    way += turn(way, back) * (0.7 * s.dt).min(1.0);
                }
                self.thief = Some(Thief::Runs { way, stuck, last: flat(at) });
                Some((ahead(way), RUNS, None))
            }
            Thief::Caught => {
                if far > 55.0 {
                    self.send_off(told);
                    return None;
                }
                Some((Vec2::ZERO, 0.0, Some(yaw_of(to))))
            }
        }
    }
}

/// A night belongs to the day on which it began.
pub fn night(s: &See) -> u32 {
    if s.hour < 12.0 { s.day.saturating_sub(1) } else { s.day }
}
