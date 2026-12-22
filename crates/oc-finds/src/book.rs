//! What the player has found and done. All of it that lasts is saved, and nothing else.

use crate::{
    clock,
    crickets::{self, Reward},
    jumps::Jump,
    ramps::RAMPS,
    trials::{COURSES, Medal},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Dollars for each half turn of a clean first jump, for a longer jump off the same ramp, and for all ramps.
const HALF_TURN: i64 = 50;
const LONGER: i64 = 30;
pub const ALL_JUMPS: i64 = 2_500;
/// How much longer it has to be, in metres.
const BY: f32 = 1.0;

/// Metres and counts since the game began.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tally {
    pub foot: f64,
    pub car: f64,
    pub boat: f64,
    pub air: f64,
    pub crimes: u32,
    pub arrests: u32,
    pub hospital: u32,
    pub earned: i64,
}

#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    /// One bit for each of the crickets.
    pub found: u64,
    /// The longest clean jump off each ramp, in metres, and the best time on each course, in seconds.
    pub jumps: BTreeMap<u8, f32>,
    pub times: BTreeMap<u8, f32>,
    /// Odile has told her story.
    pub met: bool,
    /// Her car has been fetched.
    pub car: bool,
    pub tally: Tally,
}

/// What a clean jump brought.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Paid {
    pub dollars: i64,
    pub first: bool,
    /// It was the last ramp that was missing.
    pub all: bool,
}

/// The story as the missions know it: finished ones of all there are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Missions {
    pub done: u32,
    pub of: u32,
}

impl Book {
    pub fn count(&self) -> u32 {
        self.found.count_ones()
    }
    pub fn has(&self, k: usize) -> bool {
        crickets::has(self.found, k)
    }
    /// Takes a cricket; the second time it is not there.
    pub fn take(&mut self, k: usize) -> Option<&'static Reward> {
        if k >= crickets::COUNT || self.has(k) {
            return None;
        }
        self.found |= 1 << k;
        crickets::reward(self.count())
    }

    pub fn jumped(&mut self, jump: &Jump) -> Paid {
        let k = jump.ramp as u8;
        let far = (jump.far * 10.0).round() / 10.0;
        match self.jumps.get(&k).copied() {
            None => {
                self.jumps.insert(k, far);
                let all = self.jumps.len() == RAMPS.len();
                let dollars = RAMPS[jump.ramp].pays + HALF_TURN * jump.halves() + if all { ALL_JUMPS } else { 0 };
                Paid { dollars, first: true, all }
            }
            Some(best) if far >= best + BY => {
                self.jumps.insert(k, far);
                Paid { dollars: LONGER, ..Default::default() }
            }
            Some(_) => Paid::default(),
        }
    }

    pub fn medal(&self, course: usize) -> Option<Medal> {
        self.times.get(&(course as u8)).and_then(|t| COURSES[course].medal(*t))
    }
    /// Keeps the best time. The dollars for the medals that are new with it.
    pub fn timed(&mut self, course: usize, seconds: f32) -> i64 {
        let had = self.medal(course);
        let best = self.times.entry(course as u8).or_insert(f32::INFINITY);
        *best = best.min((seconds * 10.0).ceil() / 10.0);
        let has = self.medal(course);
        crate::trials::MEDALS.into_iter().filter(|m| Some(*m) > had && Some(*m) <= has).map(Medal::pays).sum()
    }

    /// Everything there is to do, in percent. 100 only when nothing is left.
    pub fn done(&self, missions: Missions) -> u32 {
        let part = |have: u32, of: u32| if of == 0 { 0.0 } else { f64::from(have.min(of)) / f64::from(of) };
        let medals: u32 = (0..COURSES.len()).filter_map(|c| self.medal(c)).map(|m| m as u32 + 1).sum();
        let all = [
            (40.0, part(missions.done, missions.of)),
            (25.0, part(self.count(), crickets::COUNT as u32)),
            (20.0, part(self.jumps.len() as u32, RAMPS.len() as u32)),
            (15.0, part(medals, 3 * COURSES.len() as u32)),
        ];
        (all.iter().map(|(weight, share)| weight * share).sum::<f64>() + 1e-6) as u32
    }

    /// The statistics page: what, and how much.
    pub fn page(&self, missions: Missions) -> Vec<(String, String)> {
        let t = &self.tally;
        let way = |metres: f64| if metres < 1000.0 { format!("{metres:.0} m") } else { format!("{:.1} km", metres / 1000.0) };
        let longest = self.jumps.values().copied().fold(0.0, f32::max);
        let mut page = vec![
            ("Game completed".into(), format!("{} %", self.done(missions))),
            ("Missions".into(), format!("{} of {}", missions.done, missions.of)),
            ("Tin crickets".into(), format!("{} of {}", self.count(), crickets::COUNT)),
            ("Stunt jumps".into(), format!("{} of {}", self.jumps.len(), RAMPS.len())),
            ("Longest jump".into(), if longest > 0.0 { format!("{longest:.0} m") } else { "-".into() }),
        ];
        for (i, c) in COURSES.iter().enumerate() {
            let best = self.times.get(&(i as u8)).map(|t| clock(*t, true));
            let medal = self.medal(i).map(|m| m.name().to_lowercase());
            let right = match (best, medal) {
                (Some(t), Some(m)) => format!("{t} {m}"),
                (Some(t), None) => t,
                _ => format!("gold {}", clock(c.time(Medal::Gold), false)),
            };
            page.push((c.name.into(), right));
        }
        page.extend([
            ("On foot".into(), way(t.foot)),
            ("On the road".into(), way(t.car)),
            ("By boat".into(), way(t.boat)),
            ("In the air".into(), way(t.air)),
            ("Money earned".into(), dollars(t.earned)),
            ("Crimes".into(), t.crimes.to_string()),
            ("Arrests".into(), t.arrests.to_string()),
            ("Taken to hospital".into(), t.hospital.to_string()),
        ]);
        page
    }

    /// As it is saved: whole metres.
    pub fn rounded(&self) -> Book {
        let mut book = self.clone();
        let t = &mut book.tally;
        for metres in [&mut t.foot, &mut t.car, &mut t.boat, &mut t.air] {
            *metres = metres.round();
        }
        book
    }

    /// Drops what no ramp, course or cricket of this game stands for, and numbers that make no sense.
    pub fn checked(mut self) -> Book {
        self.found &= (1 << crickets::COUNT) - 1;
        self.jumps.retain(|k, far| (*k as usize) < RAMPS.len() && far.is_finite() && *far > 0.0);
        self.times.retain(|k, time| (*k as usize) < COURSES.len() && time.is_finite() && *time > 0.0);
        let t = &mut self.tally;
        for metres in [&mut t.foot, &mut t.car, &mut t.boat, &mut t.air] {
            if !metres.is_finite() || *metres < 0.0 {
                *metres = 0.0;
            }
        }
        self
    }
}

/// `$12,000`.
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
