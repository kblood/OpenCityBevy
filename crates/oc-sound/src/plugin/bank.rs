//! Loads, decodes and makes the clips in the background.

use crate::desk::Clip;
use crate::table::{SOUNDS, Takes};
use crate::{score, synth};
use bevy::audio::{AudioSource, Decodable, Source};
use bevy::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use bevy::tasks::AsyncComputeTaskPool;
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};

enum Slot {
    Loading(Handle<AudioSource>),
    Busy(Arc<OnceLock<Arc<Clip>>>),
    Ready(Arc<Clip>),
}

/// Clips by their file in `assets/sound/`, or by name for made ones.
pub struct Bank {
    slots: HashMap<String, Slot>,
    /// Stands in for every clip when nothing may be heard: a second of silence.
    blank: Option<Arc<Clip>>,
}

pub fn decode(source: &AudioSource) -> Clip {
    let sound = source.decoder();
    let (channels, rate) = (sound.channels().get() as usize, sound.sample_rate().get());
    Clip::new(sound, channels, rate)
}

impl Bank {
    pub fn new(quiet: bool) -> Bank {
        let blank = quiet.then(|| Arc::new(Clip::new(vec![0.0; 8000], 1, 8000)));
        Bank { slots: HashMap::new(), blank }
    }

    /// Everything but the radio, which is loaded track by track, and the music of sequences.
    pub fn open(&mut self, server: &AssetServer) {
        for sound in SOUNDS {
            match sound.takes {
                Takes::Files(..) => sound.files().iter().for_each(|f| self.load(f, server)),
                Takes::Made(_) if sound.name.starts_with(score::KIND) => {}
                Takes::Made(make) => self.make(sound.name, move || Clip::new(make(), 1, synth::RATE)),
            }
        }
    }

    #[cfg(test)]
    pub fn put(&mut self, key: &str, clip: Arc<Clip>) {
        self.slots.insert(key.into(), Slot::Ready(clip));
    }

    pub fn load(&mut self, file: &str, server: &AssetServer) {
        if self.blank.is_none() && !self.slots.contains_key(file) {
            self.slots.insert(file.into(), Slot::Loading(server.load(format!("sound/{file}"))));
        }
    }

    pub fn make(&mut self, name: &str, work: impl FnOnce() -> Clip + Send + 'static) {
        if self.blank.is_none() && !self.slots.contains_key(name) {
            self.slots.insert(name.into(), busy(work));
        }
    }

    /// Moves loaded files on to decoding, and decoded ones to ready.
    pub fn step(&mut self, sources: Option<&Assets<AudioSource>>) {
        for slot in self.slots.values_mut() {
            let next = match slot {
                Slot::Loading(file) => sources.and_then(|s| s.get(&*file)).cloned().map(decoded),
                Slot::Busy(clip) => clip.get().cloned().map(Slot::Ready),
                Slot::Ready(_) => None,
            };
            if let Some(next) = next {
                *slot = next;
            }
        }
    }

    pub fn clip(&self, key: &str) -> Option<Arc<Clip>> {
        match self.slots.get(key) {
            Some(Slot::Ready(clip)) => Some(clip.clone()),
            _ => self.blank.clone(),
        }
    }

    /// Drops the clips whose key begins with one of `kinds`, but for those in `keep`.
    pub fn forget(&mut self, kinds: &[&str], keep: &[&str]) {
        self.slots.retain(|key, _| !kinds.iter().any(|k| key.starts_with(k)) || keep.contains(&key.as_str()));
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn decoded(source: AudioSource) -> Slot {
    busy(move || decode(&source))
}

/// The browser does it beside the game, unless it does not know the format.
#[cfg(target_arch = "wasm32")]
fn decoded(source: AudioSource) -> Slot {
    let done = Arc::new(OnceLock::new());
    let to = done.clone();
    oc_platform::page::decode(source.bytes.clone(), move |wave| {
        let clip = wave.map_or_else(|| decode(&source), |w| Clip::new(w.samples, w.channels, w.rate));
        drop(to.set(Arc::new(clip)));
    });
    Slot::Busy(done)
}

/// One after the other, with the browser's own work in between.
#[cfg(target_arch = "wasm32")]
fn busy(work: impl FnOnce() -> Clip + Send + 'static) -> Slot {
    let done = Arc::new(OnceLock::new());
    let to = done.clone();
    oc_platform::page::later(move || drop(to.set(Arc::new(work()))));
    Slot::Busy(done)
}

#[cfg(not(target_arch = "wasm32"))]
fn busy(work: impl FnOnce() -> Clip + Send + 'static) -> Slot {
    let done = Arc::new(OnceLock::new());
    let to = done.clone();
    AsyncComputeTaskPool::get().spawn(async move { drop(to.set(Arc::new(work()))) }).detach();
    Slot::Busy(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{hosts, radio};
    use std::path::Path;

    #[test]
    fn every_file_can_be_decoded() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/sound");
        let clip = |file: &str| decode(&AudioSource { bytes: std::fs::read(root.join(file)).unwrap().into() });
        std::thread::scope(|threads| {
            for sound in SOUNDS {
                let clip = &clip;
                threads.spawn(move || {
                    for file in sound.files() {
                        let c = clip(&file);
                        let peak = c.samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
                        assert!(c.channels <= 2 && c.seconds() > 0.02 && peak > 1500, "{file}: {} s, peak {peak}", c.seconds());
                    }
                });
            }
            for station in radio::stations() {
                let clip = &clip;
                threads.spawn(move || {
                    for t in station.tracks {
                        let seconds = clip(&format!("radio/{}", t.file)).seconds() as f64;
                        // The programme counts on the lengths in stations.json.
                        assert!((seconds - t.seconds).abs() < 0.2, "{}: {seconds} s, not {}", t.file, t.seconds);
                    }
                });
            }
            for station in radio::stations() {
                let clip = &clip;
                threads.spawn(move || {
                    // The break is as long as its music.
                    let bed = clip(&format!("radio/{}", station.bed));
                    assert!((bed.seconds() as f64 - station.pause).abs() < 0.2, "{}: {} s", station.bed, bed.seconds());
                    let host = hosts::host(&station.id).unwrap();
                    let strip = clip(&format!("radio/{}", host.file));
                    assert_eq!((strip.channels, strip.rate), (1, hosts::rate()), "{}", host.file);
                    for l in &host.lines {
                        let peak = strip.samples[l.from..l.from + l.frames].iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
                        assert!(peak > 6000, "{}: {}", host.file, l.text);
                    }
                });
            }
            for voice in crate::voices::voices() {
                let clip = &clip;
                threads.spawn(move || {
                    for strip in &voice.strips {
                        let c = clip(strip.file);
                        assert_eq!((c.channels, c.rate), (1, crate::voices::rate()), "{}", strip.file);
                        let peak = |from: usize, to: usize| {
                            c.samples[from..to.min(c.samples.len())].iter().map(|s| s.unsigned_abs()).max().unwrap_or(0)
                        };
                        let mut end = 0;
                        for l in &strip.lines {
                            let (from, to) = (l.from, l.from + l.frames);
                            assert!(from >= end && to <= c.samples.len(), "{}: {}", strip.file, l.text);
                            // Loud enough, and nothing of it in the silence after it.
                            assert!(peak(from, to) > 6000, "{}: {}", strip.file, l.text);
                            assert!(peak(to + 200, to + 1000) < 400, "{}: {}", strip.file, l.text);
                            end = to;
                        }
                    }
                });
            }
        });
        // An engine loop has no silence at its end that would be heard as a gap.
        assert!((clip("bikes/mc_engine_low.ogg").seconds() - 1.2).abs() < 0.005);
    }
}
