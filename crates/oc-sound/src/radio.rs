//! The car radio. Every station runs by the wall clock whether anyone listens or not: tune away and back, or quit the game and
//! return, and its programme has gone on. After each track somebody says a line.

use crate::wants::RadioNews;
use serde::Deserialize;
use std::collections::VecDeque;

/// Seconds for the station's notes and a spoken line after each track.
pub const TALK: f64 = 11.0;

#[derive(Debug, Deserialize)]
pub struct Station {
    pub id: String,
    pub name: String,
    pub frequency: String,
    /// `#rrggbb`.
    pub colour: String,
    pub gain: f32,
    pub tracks: Vec<Track>,
    /// Spoken lines, one a break in turn. `{title}` is the last track, `{next}` the coming one, `{time}` the game's clock and
    /// `{sky}` its weather.
    pub lines: Vec<String>,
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
    /// The line spoken in the break, or `None` during a track.
    pub line: Option<usize>,
    /// Seconds into this part, and until the next one.
    pub at: f64,
    pub left: f64,
}

pub fn stations() -> Vec<Station> {
    #[derive(Deserialize)]
    struct File {
        stations: Vec<Station>,
    }
    let text = include_str!("../../../assets/sound/radio/stations.json");
    serde_json::from_str::<File>(text).expect("our own stations.json is valid").stations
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
        let cycle: f64 = self.tracks.iter().map(|t| t.seconds + TALK).sum();
        // Stations do not start their first tracks together.
        let t = clock + hash(&self.id) as f64 / 4_294_967_296.0 * cycle;
        let round = (t / cycle).floor();
        let mut at = t - round * cycle;
        let mut part = round as u64 * self.tracks.len() as u64 * 2;
        for (track, piece) in self.tracks.iter().enumerate() {
            if at < piece.seconds {
                return OnAir { part, track, line: None, at, left: piece.seconds - at };
            }
            at -= piece.seconds;
            if at < TALK || track + 1 == self.tracks.len() {
                let line = (part / 2 % self.lines.len().max(1) as u64) as usize;
                return OnAir { part: part + 1, track, line: Some(line), at, left: TALK - at };
            }
            at -= TALK;
            part += 2;
        }
        unreachable!("a station has tracks")
    }

    /// The words of a break.
    pub fn words(&self, air: &OnAir, hour: f32, sky: &str) -> String {
        let next = (air.track + 1) % self.tracks.len();
        let minutes = (hour.rem_euclid(24.0) * 60.0) as u32;
        let line = air.line.and_then(|i| self.lines.get(i)).map_or("", String::as_str);
        line.replace("{title}", &self.tracks[air.track].title)
            .replace("{next}", &self.tracks[next].title)
            .replace("{time}", &format!("{}:{:02}", minutes / 60, minutes % 60))
            .replace("{sky}", sky)
    }
}

/// News that wait, and the one that is read now: the music fades down, a jingle, the words, and the music comes back.
#[derive(Debug, Default)]
pub struct News {
    waiting: VecDeque<RadioNews>,
    flash: Option<Flash>,
    /// Seconds of music before the next.
    rest: f32,
}
#[derive(Debug)]
struct Flash {
    news: RadioNews,
    at: f32,
    jingled: bool,
    said: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Cue {
    Jingle,
    /// The words and for how many seconds they stand on the screen.
    Words(String, f32),
}
/// Seconds into the news.
const FADED: f32 = 0.7;
const WORDS: f32 = FADED + 1.7;
/// How long the music takes to come back, and how much of it stays under the news.
const RETURN: f32 = 1.5;
const UNDER: f32 = 0.08;
/// Older ones are forgotten.
const KEPT: usize = 4;

fn reading(text: &str) -> f32 {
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

    /// The radio is no longer heard. News whose words had not come are kept for the next time.
    pub fn cut(&mut self) {
        if let Some(flash) = self.flash.take().filter(|f| !f.said) {
            self.waiting.push_front(flash.news);
        }
    }

    pub fn on(&self) -> bool {
        self.flash.is_some()
    }

    /// A frame in which the player hears `station`. `music` is how long its track goes on, 0 in a spoken break; `quiet` that
    /// nobody else's words are on the screen.
    pub fn step(&mut self, station: &str, music: f32, quiet: bool, dt: f32) -> Option<Cue> {
        let Some(flash) = &mut self.flash else {
            self.rest = (self.rest - dt).max(0.0);
            if self.rest == 0.0 && quiet && music > 20.0 && !self.waiting.is_empty() {
                let own = self.waiting.iter().position(|n| n.station == station).unwrap_or(0);
                self.flash = self.waiting.remove(own).map(|news| Flash { news, at: 0.0, jingled: false, said: false });
            }
            return None;
        };
        flash.at += dt;
        if !flash.jingled && flash.at >= FADED {
            flash.jingled = true;
            return Some(Cue::Jingle);
        }
        let seconds = reading(&flash.news.text);
        if !flash.said {
            flash.at = flash.at.min(WORDS);
            if music <= 0.0 {
                // Somebody talked for so long that the track is over.
                self.cut();
            } else if flash.at >= WORDS && quiet {
                flash.said = true;
                return Some(Cue::Words(flash.news.text.clone(), seconds));
            }
        } else if flash.at > WORDS + seconds + RETURN {
            self.flash = None;
            self.rest = 60.0;
        }
        None
    }

    /// How loud the music is meanwhile.
    pub fn level(&self) -> f32 {
        let Some(flash) = &self.flash else { return 1.0 };
        let down = 1.0 - flash.at / FADED;
        let back = if flash.said { (flash.at - WORDS - reading(&flash.news.text)) / RETURN } else { 0.0 };
        down.max(back).clamp(UNDER, 1.0)
    }
}

/// One word for the weather, said on the air.
pub fn sky(rain: f32, fog: f32, cloud: f32) -> &'static str {
    if rain > 0.5 {
        "Heavy rain"
    } else if rain > 0.05 {
        "Light rain"
    } else if fog > 0.4 {
        "Fog"
    } else if cloud > 0.6 {
        "Clouds"
    } else {
        "Clear skies"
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth;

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
                    assert!(air.at < 0.5 && air.line.is_some() != last.line.is_some());
                    heard.extend(air.line);
                }
                assert!(air.left > 0.0 && air.at >= 0.0);
                last = air;
            }
            assert!((0..s.lines.len()).all(|l| heard.contains(&l)), "{}: {heard:?}", s.name);
        }
        let (a, b) = (stations().remove(0), stations().remove(1));
        assert_ne!(a.on_air(0.0).at, b.on_air(0.0).at);
    }

    #[test]
    fn every_line_fits_its_break() {
        for s in stations() {
            assert_ne!(s.colour(), 0xffffff);
            for (line, track) in (0..s.lines.len()).flat_map(|l| (0..s.tracks.len()).map(move |t| (l, t))) {
                let air = OnAir { part: 1, track, line: Some(line), at: 0.0, left: TALK };
                let words = s.words(&air, 23.99, sky(1.0, 0.0, 1.0));
                assert!(!words.contains('{'), "{words}");
                let seconds = synth::talk(&words, hash(&s.id)).len() as f64 / synth::RATE as f64;
                assert!(seconds > 3.0 && seconds < TALK, "{seconds} s: {words}");
            }
        }
    }

    #[test]
    fn news_wait_for_a_listener_and_for_silence() {
        let mut news = News::default();
        for i in 0..6 {
            news.add(RadioNews { station: if i == 4 { "rustline" } else { "low-tide" }.into(), text: format!("news {i}") });
        }
        assert_eq!(news.waiting.len(), KEPT);
        // Until the next cue, at most `seconds`; tells when it came.
        let until = |news: &mut News, music: f32, quiet: bool, seconds: f32| {
            (0..(seconds * 20.0) as usize).find_map(|i| news.step("rustline", music, quiet, 0.05).map(|c| (c, i as f32 * 0.05)))
        };
        news.tuned();
        assert_eq!(until(&mut news, 0.0, true, 30.0), None);
        let (cue, at) = until(&mut news, 90.0, true, 10.0).unwrap();
        assert!(cue == Cue::Jingle && at > 0.5 && news.level() == UNDER, "{at}");
        // Turned off in the jingle: kept, and first in the row again.
        news.cut();
        assert!(!news.on() && news.level() == 1.0 && news.waiting.len() == KEPT);
        news.tuned();
        assert_eq!(until(&mut news, 90.0, true, 10.0).unwrap().0, Cue::Jingle);
        assert_eq!(until(&mut news, 90.0, false, 10.0), None);
        // This station's own come first.
        let Some((Cue::Words(text, seconds), _)) = until(&mut news, 90.0, true, 5.0) else { panic!() };
        assert_eq!((text.as_str(), seconds), ("news 4", 4.0));
        assert_eq!(until(&mut news, 90.0, true, 3.5), None);
        assert_eq!(news.level(), UNDER);
        // The music is back, and the next one waits a while.
        assert_eq!(until(&mut news, 90.0, true, 50.0), None);
        assert!(!news.on() && news.level() == 1.0);
        assert!(until(&mut news, 90.0, true, 30.0).is_some());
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
