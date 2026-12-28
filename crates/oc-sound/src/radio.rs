//! The car radio. Every station runs by the wall clock whether anyone listens or not: tune away and back, or quit the game and
//! return, and its programme has gone on. After each track its host speaks for a while: see [`crate::hosts`].

use crate::wants::RadioNews;
use serde::Deserialize;
use std::collections::VecDeque;

#[derive(Debug, Deserialize)]
pub struct Station {
    pub id: String,
    pub name: String,
    pub frequency: String,
    /// `#rrggbb`.
    pub colour: String,
    pub gain: f32,
    pub tracks: Vec<Track>,
    /// The soft music under the host's words, in `assets/sound/radio/`.
    pub bed: String,
    /// How long the break after each track is, and its music.
    #[serde(skip)]
    pub pause: f64,
}
#[derive(Debug, Deserialize)]
pub struct Track {
    pub title: String,
    /// In `assets/sound/radio/`.
    pub file: String,
    pub seconds: f64,
}

/// What a station sends now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnAir {
    /// Counts tracks and breaks since the clock's zero.
    pub part: u64,
    /// The track, or the one just before the break.
    pub track: usize,
    /// The host speaks.
    pub talk: bool,
    /// Seconds into this part, and until the next one.
    pub at: f64,
    pub left: f64,
}

pub fn stations() -> Vec<Station> {
    #[derive(Deserialize)]
    struct File {
        break_seconds: f64,
        stations: Vec<Station>,
    }
    let text = include_str!("../../../assets/sound/radio/stations.json");
    let File { break_seconds, mut stations } = serde_json::from_str(text).expect("our own stations.json is valid");
    stations.iter_mut().for_each(|s| s.pause = break_seconds);
    stations
}

/// FNV-1a.
pub fn hash(text: &str) -> u32 {
    text.bytes().fold(2_166_136_261, |h, b| (h ^ b as u32).wrapping_mul(16_777_619))
}

impl Station {
    pub fn colour(&self) -> u32 {
        u32::from_str_radix(self.colour.trim_start_matches('#'), 16).unwrap_or(0xffffff)
    }

    /// The programme at `clock` seconds of wall time.
    pub fn on_air(&self, clock: f64) -> OnAir {
        let cycle: f64 = self.tracks.iter().map(|t| t.seconds + self.pause).sum();
        // Stations do not start their first tracks together.
        let t = clock + hash(&self.id) as f64 / 4_294_967_296.0 * cycle;
        let round = (t / cycle).floor();
        let mut at = t - round * cycle;
        let first = round as u64 * self.tracks.len() as u64 * 2;
        for (track, Track { seconds, .. }) in self.tracks.iter().enumerate() {
            let part = first + track as u64 * 2;
            if at < *seconds {
                return OnAir { part, track, talk: false, at, left: seconds - at };
            }
            at -= seconds;
            if at < self.pause || track + 1 == self.tracks.len() {
                return OnAir { part: part + 1, track, talk: true, at, left: (self.pause - at).max(1e-3) };
            }
            at -= self.pause;
        }
        unreachable!("a station has tracks")
    }

    /// The song after the one on the air.
    pub fn next(&self, air: &OnAir) -> &Track {
        &self.tracks[(air.track + 1) % self.tracks.len()]
    }
}

/// News that wait, and the one that is read now: while its words are on the screen the music steps back, with a jingle first.
#[derive(Debug, Default)]
pub struct News {
    waiting: VecDeque<RadioNews>,
    /// Who is looked for, see [`crate::wants::Bulletin`].
    pub sought: Option<String>,
    flash: Option<Flash>,
    /// Seconds of music before the next.
    rest: f32,
}
#[derive(Debug)]
struct Flash {
    at: f32,
    /// How long the words stand on the screen.
    seconds: f32,
}
/// How long the music takes to step back and to return, and how much of it stays under the news.
const FADE: f32 = 0.3;
const RETURN: f32 = 1.0;
const UNDER: f32 = 0.35;
/// Seconds of music before a bulletin, however short the time since the last news.
const SOON: f32 = 4.0;
/// Older ones are forgotten.
const KEPT: usize = 4;

/// Seconds it takes to read a text on the screen.
pub fn reading(text: &str) -> f32 {
    (2.0 + text.chars().count() as f32 * 0.055).clamp(4.0, 10.0)
}

impl News {
    pub fn add(&mut self, news: RadioNews) {
        self.waiting.push_back(news);
        if self.waiting.len() > KEPT {
            self.waiting.pop_front();
        }
    }

    /// The player just tuned in: some music first.
    pub fn tuned(&mut self) {
        self.cut();
        self.rest = self.rest.max(3.0);
    }

    /// The radio is no longer heard.
    pub fn cut(&mut self) {
        self.flash = None;
    }

    pub fn on(&self) -> bool {
        self.flash.is_some()
    }

    /// A frame in which the player hears `station`. `music` is how long its track goes on, 0 in a spoken break; `quiet` that
    /// nobody else's words are on the screen. Returns the words that come now and for how many seconds they are shown.
    pub fn step(&mut self, station: &str, music: f32, quiet: bool, dt: f32) -> Option<(String, f32)> {
        if let Some(flash) = &mut self.flash {
            flash.at += dt;
            if flash.at > flash.seconds + RETURN {
                self.flash = None;
                self.rest = 60.0;
            }
            return None;
        }
        self.rest = (self.rest - dt).max(0.0);
        // It would be old by the time the music has had its turn.
        if self.sought.is_some() && self.rest < 60.0 - SOON && quiet && music > 8.0 {
            let text = self.sought.take()?;
            let seconds = reading(&text);
            self.flash = Some(Flash { at: 0.0, seconds });
            return Some((text, seconds));
        }
        // The track must last until the music is back.
        if self.rest > 0.0 || !quiet || music < 20.0 || self.waiting.is_empty() {
            return None;
        }
        let own = self.waiting.iter().position(|n| n.station == station).unwrap_or(0);
        let text = self.waiting.remove(own)?.text;
        let seconds = reading(&text);
        self.flash = Some(Flash { at: 0.0, seconds });
        Some((text, seconds))
    }

    /// How loud the music is meanwhile.
    pub fn level(&self) -> f32 {
        let Some(flash) = &self.flash else { return 1.0 };
        let (down, back) = (1.0 - flash.at / FADE, (flash.at - flash.seconds) / RETURN);
        down.max(back).clamp(UNDER, 1.0)
    }
}

/// The dial is a ring: each station, then off.
pub fn turn(dial: Option<usize>, stations: usize) -> Option<usize> {
    match dial {
        None if stations > 0 => Some(0),
        Some(i) if i + 1 < stations => Some(i + 1),
        _ => None,
    }
}

/// The same ring the other way.
pub fn turn_back(dial: Option<usize>, stations: usize) -> Option<usize> {
    match dial {
        None => stations.checked_sub(1),
        Some(i) => i.checked_sub(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dial_goes_round_both_ways() {
        let mut dial = None;
        for _ in 0..4 {
            let next = turn(dial, 3);
            assert_eq!(turn_back(next, 3), dial);
            dial = next;
        }
        assert_eq!((dial, turn_back(None, 0), turn(None, 0)), (None, None, None));
    }

    #[test]
    fn a_station_goes_on_by_the_clock_while_nobody_listens() {
        for s in stations() {
            let now = 1_798_000_000.0;
            let (mut last, mut heard) = (s.on_air(now), vec![]);
            // An hour, listening every half second.
            for i in 1..7200 {
                let air = s.on_air(now + i as f64 * 0.5);
                if air.part == last.part {
                    assert!((air.at - last.at - 0.5).abs() < 1e-5);
                } else {
                    // The next part, near its start; tracks and talk take turns.
                    assert_eq!(air.part, last.part + 1);
                    assert!(air.at < 0.5 && air.talk != last.talk);
                    heard.push(air.track);
                }
                assert!(air.left > 0.0 && air.at >= 0.0);
                last = air;
            }
            assert!(s.tracks.len() >= 4 && (0..s.tracks.len()).all(|t| heard.contains(&t)), "{}: {heard:?}", s.name);
            assert!((8.0..20.0).contains(&s.pause) && s.colour() != 0xffffff);
            assert_eq!(s.next(&last).title, s.tracks[(last.track + 1) % s.tracks.len()].title);
        }
        let (a, b) = (stations().remove(0), stations().remove(1));
        assert_ne!(a.on_air(0.0).at, b.on_air(0.0).at);
    }

    #[test]
    fn news_wait_for_a_listener_and_the_music_steps_back_only_for_the_words() {
        let mut news = News::default();
        for i in 0..6 {
            news.add(RadioNews { station: if i == 4 { "rustline" } else { "low-tide" }.into(), text: format!("news {i}") });
        }
        assert_eq!(news.waiting.len(), KEPT);
        // Until the next words, at most `seconds`; tells when they came.
        let until = |news: &mut News, music: f32, quiet: bool, seconds: f32| {
            (0..(seconds * 20.0) as usize).find_map(|i| news.step("rustline", music, quiet, 0.05).map(|w| (w, i as f32 * 0.05)))
        };
        news.tuned();
        assert_eq!(until(&mut news, 0.0, true, 30.0), None);
        assert_eq!(until(&mut news, 90.0, false, 10.0), None);
        assert_eq!(news.level(), 1.0);
        // This station's own come first.
        let ((text, seconds), _) = until(&mut news, 90.0, true, 5.0).unwrap();
        assert_eq!((text.as_str(), seconds, news.level()), ("news 4", 4.0, 1.0));
        assert_eq!(until(&mut news, 90.0, true, 0.4), None);
        assert_eq!(news.level(), UNDER);
        assert_eq!(until(&mut news, 90.0, true, 3.5), None);
        assert_eq!(news.level(), UNDER);
        // The words are gone and the music is back; the next one waits a while.
        assert_eq!(until(&mut news, 90.0, true, 1.2), None);
        assert!(!news.on() && news.level() == 1.0);
        assert_eq!(until(&mut news, 90.0, true, 50.0), None);
        assert!(until(&mut news, 90.0, true, 30.0).is_some());
        // Turned off in the middle.
        news.cut();
        assert!(!news.on() && news.level() == 1.0);
        // Whoever is looked for does not wait for a minute of music, and is forgotten once nobody looks for them.
        news.add(RadioNews { station: "rustline".into(), text: "later".into() });
        news.rest = 60.0;
        news.sought = Some("red car".into());
        let ((text, _), after) = until(&mut news, 90.0, true, 10.0).unwrap();
        assert!(text == "red car" && (3.0..6.0).contains(&after) && news.sought.is_none(), "{after}");
        news.cut();
        assert!(!news.on() && news.level() == 1.0);
    }

    #[test]
    fn the_dial_goes_round_through_off() {
        let mut dial = None;
        let stops: Vec<_> = (0..4)
            .map(|_| {
                dial = turn(dial, 3);
                dial
            })
            .collect();
        assert_eq!(stops, [Some(0), Some(1), Some(2), None]);
    }
}
