//! The car radio. Every station runs by the wall clock whether anyone listens or not: tune away and back, or quit the game and
//! return, and its programme has gone on. After each track somebody says a line.

use serde::Deserialize;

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
