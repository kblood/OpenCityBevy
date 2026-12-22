//! The car radio. Every station runs by the wall clock whether anyone listens or not: tune away and back, or quit the game and
//! return, and its programme has gone on. After each track somebody says a line.

use crate::synth;
use crate::wants::RadioNews;
use serde::Deserialize;
use std::collections::VecDeque;

/// A breath between the last word of a break and the next track, in seconds.
const BREATH: f64 = 0.15;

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
    /// How long the break after each track is, until tracks and lines meet in the same way again: as long as its words take.
    #[serde(skip)]
    breaks: Vec<f64>,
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
    let mut stations = serde_json::from_str::<File>(text).expect("our own stations.json is valid").stations;
    for s in &mut stations {
        let (tracks, lines) = (s.tracks.len(), s.lines.len().max(1));
        let count = (1..=lines).map(|n| n * tracks).find(|n| n % lines == 0).expect("the last one always fits");
        // The hour and the weather change the words a little; the longest ones decide.
        let words =
            |n: usize, sky: &str| s.words(&OnAir { part: 0, track: n % tracks, line: Some(n % lines), at: 0.0, left: 0.0 }, 23.99, sky);
        let seconds = |n: usize| SKIES.iter().map(|sky| synth::talk_seconds(&words(n, sky))).fold(0.0, f64::max) + BREATH;
        s.breaks = (0..count).map(seconds).collect();
    }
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
        let count = self.tracks.len();
        let programme = || self.breaks.iter().enumerate().map(move |(n, pause)| (n, n % count, *pause));
        let cycle: f64 = programme().map(|(_, track, pause)| self.tracks[track].seconds + pause).sum();
        // Stations do not start their first tracks together.
        let t = clock + hash(&self.id) as f64 / 4_294_967_296.0 * cycle;
        let round = (t / cycle).floor();
        let mut at = t - round * cycle;
        let first = round as u64 * self.breaks.len() as u64 * 2;
        for (n, track, pause) in programme() {
            let (part, seconds) = (first + n as u64 * 2, self.tracks[track].seconds);
            if at < seconds {
                return OnAir { part, track, line: None, at, left: seconds - at };
            }
            at -= seconds;
            if at < pause || n + 1 == self.breaks.len() {
                let line = Some(n % self.lines.len().max(1));
                return OnAir { part: part + 1, track, line, at, left: (pause - at).max(1e-3) };
            }
            at -= pause;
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

/// News that wait, and the one that is read now: while its words are on the screen the music steps back, with a jingle first.
#[derive(Debug, Default)]
pub struct News {
    waiting: VecDeque<RadioNews>,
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

/// The weather as it is said on the air.
const SKIES: [&str; 5] = ["Heavy rain", "Light rain", "Fog", "Clouds", "Clear skies"];

/// One word for the weather, said on the air.
pub fn sky(rain: f32, fog: f32, cloud: f32) -> &'static str {
    let which = if rain > 0.5 {
        0
    } else if rain > 0.05 {
        1
    } else if fog > 0.4 {
        2
    } else if cloud > 0.6 {
        3
    } else {
        4
    };
    SKIES[which]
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
    fn a_break_ends_with_its_words() {
        for s in stations() {
            assert_ne!(s.colour(), 0xffffff);
            assert!(s.breaks.len() % s.lines.len() == 0 && s.breaks.len() % s.tracks.len() == 0);
            for (n, pause) in s.breaks.iter().enumerate() {
                let air = OnAir { part: 1, track: n % s.tracks.len(), line: Some(n % s.lines.len()), at: 0.0, left: *pause };
                for (hour, sky) in SKIES.iter().flat_map(|sky| [(0.5, sky), (23.99, sky)]) {
                    let words = s.words(&air, hour, sky);
                    assert!(!words.contains('{'), "{words}");
                    // It was up to eight seconds when every break took eleven.
                    let silence = pause - synth::talk_seconds(&words);
                    assert!((0.1..0.7).contains(&silence) && *pause > 3.0, "{silence} s of {pause}: {words}");
                }
            }
            let words = "Fog, and it is 9:05! Next up?";
            assert!((synth::talk_seconds(words) - synth::talk(words, 1).len() as f64 / synth::RATE as f64).abs() < 1e-9);
        }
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
