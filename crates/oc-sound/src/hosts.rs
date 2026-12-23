//! The hosts of the radio: what they have recorded, and which of it they say between two songs. A break is made of a few lines: about
//! the song that was, about the hour, the weather or what the player has done, and about the song that comes.

use crate::radio::Station;
use crate::synth::Chance;
use serde::Deserialize;
use std::{
    collections::{HashMap, VecDeque},
    sync::OnceLock,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum About {
    /// The song that is over, and the one that comes.
    After,
    Next,
    /// The station's name.
    Ident,
    Chat,
    Hour,
    Sky,
    Deed,
}

#[derive(Debug, Deserialize)]
pub struct Line {
    pub about: About,
    /// Which song, weather or deed.
    #[serde(default)]
    pub of: String,
    /// The hours of the day at which it makes sense, from and to.
    #[serde(default)]
    pub hours: Option<(f32, f32)>,
    /// In plain letters, which is all the font of the captions has.
    pub text: String,
    /// Where it stands in the strip.
    pub from: usize,
    pub frames: usize,
}
impl Line {
    pub fn seconds(&self) -> f32 {
        self.frames as f32 / rate() as f32
    }
}

/// One file with all lines of a host, one after the other.
#[derive(Debug, Deserialize)]
pub struct Host {
    /// In `assets/sound/radio/`.
    pub file: String,
    pub lines: Vec<Line>,
}

#[derive(Deserialize)]
struct Book {
    rate: u32,
    hosts: HashMap<String, Host>,
}

fn book() -> &'static Book {
    static BOOK: OnceLock<Book> = OnceLock::new();
    // Written by tools/hosts/make.py.
    BOOK.get_or_init(|| serde_json::from_str(include_str!("../../../assets/sound/radio/hosts.json")).expect("our own hosts.json is valid"))
}

/// The host of a station, by its id.
pub fn host(station: &str) -> Option<&'static Host> {
    book().hosts.get(station)
}

/// Samples a second of every strip.
pub fn rate() -> u32 {
    book().rate
}

/// The weather as the hosts know it.
pub const SKIES: [&str; 5] = ["storm", "rain", "fog", "cloud", "clear"];

pub fn sky(rain: f32, fog: f32, cloud: f32) -> &'static str {
    let fits = [rain > 0.5, rain > 0.05, fog > 0.4, cloud > 0.6];
    SKIES[fits.into_iter().position(|f| f).unwrap_or(4)]
}

/// What the player has done, as far as a radio station hears of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    LostPolice,
    /// Half the police are behind them right now.
    Chase,
    Arrested,
    Hospital,
    JobDone,
    JobLost,
    Crashes,
    Blast,
    CarTaken,
    Robbery,
}
impl Deed {
    pub const ALL: [Deed; 10] = {
        use Deed::*;
        [LostPolice, Chase, Arrested, Hospital, JobDone, JobLost, Crashes, Blast, CarTaken, Robbery]
    };

    /// Its name in `hosts.json`.
    pub fn name(self) -> &'static str {
        match self {
            Deed::LostPolice => "lost_police",
            Deed::Chase => "chase",
            Deed::Arrested => "arrested",
            Deed::Hospital => "hospital",
            Deed::JobDone => "job_done",
            Deed::JobLost => "job_lost",
            Deed::Crashes => "crashes",
            Deed::Blast => "blast",
            Deed::CarTaken => "car_taken",
            Deed::Robbery => "robbery",
        }
    }
}

/// The hosts talk of what happened in the last ten minutes.
const FRESH: f64 = 600.0;
/// So many hard knocks within so many seconds are worth a word.
const KNOCKS: usize = 3;
const WITHIN: f64 = 60.0;

/// What the stations have heard of the player. Each of them tells it once.
#[derive(Debug, Default)]
pub struct Gossip {
    deeds: Vec<(Deed, f64, Vec<String>)>,
    /// The most stars of this hunt.
    stars: u8,
    knocks: VecDeque<f64>,
    /// The hunt ended badly, and its stars may still be there for a moment.
    caught: bool,
}
impl Gossip {
    pub fn heard(&mut self, deed: Deed, now: f64) {
        self.deeds.retain(|(d, at, _)| *d != deed && now - at < FRESH);
        self.deeds.push((deed, now, vec![]));
    }

    fn forget(&mut self, deed: Deed) {
        self.deeds.retain(|(d, ..)| *d != deed);
    }

    /// Every frame.
    pub fn stars(&mut self, stars: u8, now: f64) {
        if self.caught {
            self.caught = stars > 0;
            return;
        }
        if stars >= 3 && self.stars < 3 {
            self.heard(Deed::Chase, now);
        }
        if stars == 0 && self.stars > 0 {
            self.forget(Deed::Chase);
            if self.stars >= 2 {
                self.heard(Deed::LostPolice, now);
            }
            self.stars = 0;
        }
        self.stars = self.stars.max(stars);
    }

    /// The player was caught or died: whoever loses the stars that way has shaken nobody off.
    pub fn setback(&mut self, arrested: bool, now: f64) {
        self.deeds.retain(|(d, at, _)| *d != Deed::Chase && (*d != Deed::LostPolice || now - at > 10.0));
        (self.stars, self.caught) = (0, true);
        self.heard(if arrested { Deed::Arrested } else { Deed::Hospital }, now);
    }

    /// The player's car hit something hard.
    pub fn knock(&mut self, now: f64) {
        self.knocks.retain(|t| now - t < WITHIN);
        self.knocks.push_back(now);
        if self.knocks.len() >= KNOCKS {
            self.knocks.clear();
            self.heard(Deed::Crashes, now);
        }
    }

    /// The oldest first.
    #[cfg(test)]
    pub fn known(&self) -> Vec<Deed> {
        self.deeds.iter().map(|(d, ..)| *d).collect()
    }

    /// The latest that this station has not told yet; from now on it has.
    fn tell(&mut self, station: &str, now: f64) -> Option<Deed> {
        let news = |(_, at, told): &&mut (Deed, f64, Vec<String>)| now - *at < FRESH && !told.iter().any(|s| s == station);
        let (deed, _, told) = self.deeds.iter_mut().rev().find(news)?;
        told.push(station.into());
        Some(*deed)
    }
}

/// What is so when a break begins.
pub struct Now<'a> {
    pub clock: f64,
    pub hour: f32,
    pub sky: &'a str,
    /// The titles of the song that is over and of the one that comes.
    pub was: &'a str,
    pub next: &'a str,
    /// How long the break is.
    pub seconds: f32,
}

/// A line of a break and when it begins, in seconds from the start of the break.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// Which of the host's.
    pub line: usize,
    pub at: f32,
}

/// The music under the words is alone for so long at the start and at the end, and there is a breath between two lines.
const START: f32 = 0.9;
const END: f32 = 0.8;
const BREATH: f32 = 0.4;
/// So many lines of a host are not said again, as long as there is another that fits.
const REMEMBERED: usize = 24;
/// Without another one, it takes at least so many lines in between: more than two breaks have.
const BETWEEN: usize = 10;

/// What each host has said lately, the last line first.
#[derive(Debug, Default)]
pub struct Memory {
    said: HashMap<String, VecDeque<usize>>,
    /// The weather each has spoken of.
    skies: HashMap<String, String>,
}

impl Memory {
    /// The lines of the next break.
    pub fn talk(&mut self, station: &Station, host: &Host, now: &Now, gossip: &mut Gossip, dice: &mut Chance) -> Vec<Part> {
        let said = self.said.entry(station.id.clone()).or_default();
        let mut left = now.seconds - START - END;
        let mood = dice.roll() % 4;
        let mut pick = |about: About, of: &str, left: &mut f32| {
            let line = choose(host, said, about, of, now.hour, *left, dice)?;
            *left -= host.lines[line].seconds() + BREATH;
            said.push_front(line);
            said.truncate(REMEMBERED);
            Some(line)
        };
        let sky = self.skies.entry(station.id.clone()).or_default();
        let topic = if let Some(deed) = gossip.tell(&station.id, now.clock) {
            pick(About::Deed, deed.name(), &mut left)
        } else if sky != now.sky {
            *sky = now.sky.into();
            pick(About::Sky, now.sky, &mut left)
        } else {
            match mood {
                0 => pick(About::Sky, now.sky, &mut left),
                1 => pick(About::Hour, "", &mut left),
                _ => pick(About::Chat, "", &mut left),
            }
        };
        let topic = topic.or_else(|| pick(About::Chat, "", &mut left));
        let next = pick(About::Next, now.next, &mut left);
        let was = pick(About::After, now.was, &mut left);
        // What is left is enough for the name of the station, or for a word about the day.
        let more = pick(About::Ident, "", &mut left);
        let hour = pick(About::Hour, "", &mut left);
        let mut at = START;
        let order = [was, more, topic, hour, next];
        let parts = order.into_iter().flatten().map(|line| {
            let part = Part { line, at };
            at += host.lines[line].seconds() + BREATH;
            part
        });
        parts.collect()
    }
}

/// A line that fits and was not said lately; if all were, the one that was said longest ago, but not one of the last two breaks.
fn choose(host: &Host, said: &VecDeque<usize>, about: About, of: &str, hour: f32, left: f32, dice: &mut Chance) -> Option<usize> {
    let fits = |l: &Line| {
        let now = l.hours.is_none_or(|(from, to)| (from..to).contains(&hour));
        l.about == about && (of.is_empty() || l.of == of) && now && l.seconds() <= left
    };
    let all: Vec<usize> = (0..host.lines.len()).filter(|i| fits(&host.lines[*i])).collect();
    let new: Vec<usize> = all.iter().copied().filter(|i| !said.contains(i)).collect();
    if new.is_empty() {
        let ago = |i: &usize| said.iter().position(|s| s == i);
        return all.into_iter().max_by_key(ago).filter(|i| ago(i) >= Some(BETWEEN));
    }
    Some(new[dice.roll() as usize % new.len()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::radio::stations;
    use std::collections::HashSet;

    #[test]
    fn every_host_has_a_word_for_everything() {
        for s in stations() {
            let h = host(&s.id).unwrap_or_else(|| panic!("nobody speaks on {}", s.name));
            let has = |about: About, of: &str, hour: f32| {
                h.lines.iter().any(|l| l.about == about && l.of == of && l.hours.is_none_or(|(a, b)| (a..b).contains(&hour)))
            };
            assert!(s.tracks.iter().all(|t| has(About::After, &t.title, 0.0) && has(About::Next, &t.title, 0.0)), "{}", s.name);
            assert!(SKIES.iter().all(|sky| has(About::Sky, sky, 0.0)) && Deed::ALL.iter().all(|d| has(About::Deed, d.name(), 0.0)));
            assert!(
                (0..24).all(|hour| has(About::Hour, "", hour as f32 + 0.99)) && has(About::Ident, "", 0.0) && has(About::Chat, "", 0.0)
            );
            // The songs, skies and deeds in the file are ones that there are.
            for l in &h.lines {
                let known = match l.about {
                    About::After | About::Next => s.tracks.iter().any(|t| t.title == l.of),
                    About::Sky => SKIES.contains(&l.of.as_str()),
                    About::Deed => Deed::ALL.iter().any(|d| d.name() == l.of),
                    _ => l.of.is_empty(),
                };
                assert!(known && l.text.is_ascii() && (0.4..9.0).contains(&l.seconds()), "{}: {l:?}", s.name);
            }
        }
    }

    /// Breaks one after the other, two minutes apart.
    fn day(id: &str, count: usize, mut each: impl FnMut(usize, &mut Gossip, &mut Now)) -> Vec<Vec<&'static Line>> {
        let station = stations().into_iter().find(|s| s.id == id).unwrap();
        let (host, mut memory, mut gossip, mut dice) = (host(id).unwrap(), Memory::default(), Gossip::default(), Chance(5));
        let breaks = (0..count).map(|i| {
            let title = |n: usize| station.tracks[n % station.tracks.len()].title.as_str();
            let clock = i as f64 * 120.0;
            let mut now = Now { clock, hour: 12.0, sky: "clear", was: title(i), next: title(i + 1), seconds: station.pause as f32 };
            each(i, &mut gossip, &mut now);
            let parts = memory.talk(&station, host, &now, &mut gossip, &mut dice);
            // One after the other, and over before the next song.
            let mut end = 0.5;
            for p in &parts {
                assert!(p.at >= end, "{parts:?}");
                end = p.at + host.lines[p.line].seconds();
            }
            assert!(end <= now.seconds - 0.7 && !parts.is_empty(), "{end} {parts:?}");
            parts.iter().map(|p| &host.lines[p.line]).collect()
        });
        breaks.collect()
    }

    #[test]
    fn no_host_repeats_themselves_and_a_break_is_full_of_words() {
        for s in stations() {
            let breaks = day(&s.id, 300, |i, _, now| (now.hour, now.sky) = (i as f32 / 3.0 % 24.0, SKIES[i / 20 % 5]));
            let all: Vec<&Line> = breaks.iter().flatten().copied().collect();
            assert!(all.windows(2).all(|w| w[0].from != w[1].from), "{} says the same twice running", s.name);
            for pair in breaks.windows(2) {
                let texts: HashSet<&str> = pair[0].iter().map(|l| l.text.as_str()).collect();
                assert!(pair[1].iter().all(|l| !texts.contains(l.text.as_str())), "{}: {pair:?}", s.name);
            }
            let spoken: f32 = all.iter().map(|l| l.seconds()).sum::<f32>() / breaks.len() as f32;
            assert!(spoken > s.pause as f32 * 0.5, "{} speaks for {spoken} s of {}", s.name, s.pause);
            // Everything but the deeds is heard in the long run.
            let heard: HashSet<usize> = all.iter().map(|l| l.from).collect();
            let never: Vec<_> = host(&s.id).unwrap().lines.iter().filter(|l| l.about != About::Deed && !heard.contains(&l.from)).collect();
            assert!(never.len() <= 3, "{}: never heard {never:?}", s.name);
        }
    }

    #[test]
    fn they_speak_of_the_weather_the_hour_and_the_right_songs() {
        let breaks = day("low-tide", 60, |i, _, now| {
            now.sky = if i < 30 { "clear" } else { "fog" };
            now.hour = 23.0;
        });
        assert!(breaks[0].iter().any(|l| l.of == "clear") && breaks[30].iter().any(|l| l.of == "fog"), "{:?}", breaks[30]);
        assert!(breaks[31..].iter().flatten().all(|l| l.about != About::Sky || l.of == "fog"));
        assert!(breaks.iter().flatten().all(|l| l.about != About::Hour || l.hours == Some((22.0, 24.0))));
        let tracks = &stations().into_iter().find(|s| s.id == "low-tide").unwrap().tracks;
        for (i, b) in breaks.iter().enumerate() {
            let next = &tracks[(i + 1) % tracks.len()].title;
            assert!(b.iter().filter(|l| l.about == About::Next).all(|l| l.of == *next));
        }
    }

    #[test]
    fn what_the_player_did_is_told_once_and_soon() {
        let breaks = day("rustline", 12, |i, gossip, now| match i {
            1 => {
                // Four stars, and then nobody after them any more.
                gossip.stars(4, now.clock);
                gossip.stars(0, now.clock);
            }
            4 => {
                gossip.stars(3, now.clock);
                gossip.stars(0, now.clock);
                gossip.setback(true, now.clock);
            }
            5 => {
                // The stars go a moment after the arrest, and nobody was shaken off.
                gossip.stars(3, now.clock);
                gossip.stars(0, now.clock);
            }
            6 => (0..3).for_each(|k| gossip.knock(now.clock - k as f64)),
            8 => gossip.stars(5, now.clock),
            _ => {}
        });
        let deeds: Vec<(usize, &str)> = breaks
            .iter()
            .enumerate()
            .flat_map(|(i, b)| b.iter().filter(|l| l.about == About::Deed).map(move |l| (i, l.of.as_str())))
            .collect();
        assert_eq!(deeds, [(1, "lost_police"), (4, "arrested"), (6, "crashes"), (8, "chase")]);
        // Too late to be news.
        let mut gossip = Gossip::default();
        gossip.heard(Deed::Blast, 0.0);
        assert_eq!((gossip.tell("a", 10.0), gossip.tell("a", 11.0), gossip.tell("b", 700.0)), (Some(Deed::Blast), None, None));
    }

    #[test]
    fn the_sky_has_a_name() {
        assert_eq!([sky(0.9, 0.0, 1.0), sky(0.1, 0.0, 1.0), sky(0.0, 0.8, 1.0), sky(0.0, 0.0, 0.9), sky(0.0, 0.0, 0.2)], SKIES);
    }
}
