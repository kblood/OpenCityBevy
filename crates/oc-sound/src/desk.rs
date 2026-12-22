//! The mixing desk: takes voices and gives stereo samples. It runs on the sound device's thread, so it only does sums and
//! never waits.

use std::{f32::consts::TAU, sync::Arc};

/// Samples a second of the finished sound.
pub const RATE: u32 = 48_000;
/// Volumes and pitches move once every this many frames.
pub const BLOCK: usize = 128;
/// A low-pass above this lets everything through.
pub const OPEN: f32 = 18_000.0;

/// A decoded sound.
#[derive(Debug, Default)]
pub struct Clip {
    pub samples: Vec<i16>,
    /// 1 or 2.
    pub channels: usize,
    pub rate: u32,
}
impl Clip {
    pub fn new(wave: impl IntoIterator<Item = f32>, channels: usize, rate: u32) -> Clip {
        Clip { samples: wave.into_iter().map(|s| (s.clamp(-1.0, 1.0) * 32767.0) as i16).collect(), channels, rate }
    }
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1)
    }
    pub fn seconds(&self) -> f32 {
        self.frames() as f32 / self.rate.max(1) as f32
    }
}

/// How a voice sounds right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub left: f32,
    pub right: f32,
    pub pitch: f32,
    /// Low-pass, hertz.
    pub cutoff: f32,
}

#[derive(Clone, Debug)]
pub enum Command {
    Start {
        id: u32,
        clip: Arc<Clip>,
        tone: Tone,
        looped: bool,
        /// Seconds into the clip.
        from: f32,
        /// Seconds until it is heard.
        delay: f32,
        /// High-pass, hertz; 0 for none.
        thin: f32,
        /// Comes in softly.
        soft: bool,
        /// Goes on while the game is paused.
        always: bool,
    },
    Set {
        id: u32,
        tone: Tone,
    },
    Stop {
        id: u32,
        /// Seconds.
        fade: f32,
    },
    /// The world stands still; radio and menus go on.
    Freeze(bool),
    /// Everything ends at once.
    Quiet,
}

struct Playing {
    id: u32,
    clip: Arc<Clip>,
    /// Frame of the clip.
    at: f64,
    now: Tone,
    to: Tone,
    /// Share of the way to `to` that a block covers.
    ease: f32,
    ending: bool,
    looped: bool,
    wait: usize,
    thin: f32,
    always: bool,
    low: [[f32; 2]; 2],
    high: [f32; 2],
}

fn ease(seconds: f32) -> f32 {
    1.0 - (-(BLOCK as f32) / RATE as f32 / seconds.max(1e-3)).exp()
}

/// The share of the way a one-pole filter goes in one sample.
fn pole(hz: f32) -> f32 {
    1.0 - (-TAU * hz / RATE as f32).exp()
}

/// Leaves quiet sound alone and bends loud sound, so that a sum over 1 does not crackle.
pub fn soften(x: f32) -> f32 {
    const KNEE: f32 = 0.7;
    if x.abs() <= KNEE { x } else { x.signum() * (KNEE + (1.0 - KNEE) * ((x.abs() - KNEE) / (1.0 - KNEE)).tanh()) }
}

#[derive(Default)]
pub struct Desk {
    voices: Vec<Playing>,
    frozen: bool,
}

impl Desk {
    pub fn playing(&self) -> usize {
        self.voices.len()
    }

    pub fn obey(&mut self, command: Command) {
        match command {
            Command::Start { id, clip, tone, looped, from, delay, thin, soft, always } => {
                let frames = clip.frames();
                let mut at = from.max(0.0) as f64 * clip.rate as f64;
                if looped && frames > 0 {
                    at %= frames as f64;
                }
                if at >= frames as f64 {
                    return;
                }
                let now = if soft { Tone { left: 0.0, right: 0.0, ..tone } } else { tone };
                let wait = (delay.max(0.0) * RATE as f32) as usize;
                let (low, high) = Default::default();
                self.voices.push(Playing {
                    id,
                    clip,
                    at,
                    now,
                    to: tone,
                    ease: ease(0.012),
                    ending: false,
                    looped,
                    wait,
                    thin,
                    always,
                    low,
                    high,
                });
            }
            Command::Set { id, tone } => {
                if let Some(v) = self.voices.iter_mut().find(|v| v.id == id && !v.ending) {
                    v.to = tone;
                }
            }
            Command::Stop { id, fade } => {
                if let Some(v) = self.voices.iter_mut().find(|v| v.id == id && !v.ending) {
                    v.to = Tone { left: 0.0, right: 0.0, ..v.now };
                    v.ease = ease(fade / 4.0);
                    v.ending = true;
                }
            }
            Command::Freeze(on) => self.frozen = on,
            Command::Quiet => *self = Desk::default(),
        }
    }

    /// Fills `out` with left and right samples in turn.
    pub fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        let frozen = self.frozen;
        for part in out.chunks_mut(BLOCK * 2) {
            self.voices.retain_mut(|v| (frozen && !v.always) || v.add_to(part));
        }
        for sample in out {
            *sample = soften(*sample);
        }
    }
}

impl Playing {
    /// Adds a block; false when the voice is done.
    fn add_to(&mut self, out: &mut [f32]) -> bool {
        let frames = out.len() / 2;
        if self.wait >= frames {
            self.wait -= frames;
            return !self.ending;
        }
        let first = std::mem::take(&mut self.wait);
        let count = (frames - first) as f32;
        let to = |now: f32, to: f32| now + (to - now) * self.ease;
        let next = Tone {
            left: to(self.now.left, self.to.left),
            right: to(self.now.right, self.to.right),
            pitch: to(self.now.pitch, self.to.pitch),
            cutoff: to(self.now.cutoff, self.to.cutoff),
        };
        let clip = &self.clip;
        let (channels, length) = (clip.channels, clip.frames());
        let speed = clip.rate as f64 / RATE as f64 * next.pitch.clamp(0.05, 4.0) as f64;
        let low = pole(next.cutoff.max(20.0));
        let filter = next.cutoff < OPEN;
        let high = pole(self.thin);
        let (mut left, mut right) = (self.now.left, self.now.right);
        let (step_left, step_right) = ((next.left - left) / count, (next.right - right) / count);
        for frame in out[first * 2..].chunks_exact_mut(2) {
            let mut i = self.at as usize;
            if i >= length {
                if !self.looped {
                    return false;
                }
                self.at %= length as f64;
                i = self.at as usize;
            }
            let j = if i + 1 < length {
                i + 1
            } else if self.looped {
                0
            } else {
                i
            };
            let part = self.at.fract() as f32;
            let mut heard = [0.0f32; 2];
            for (c, heard) in heard.iter_mut().enumerate().take(channels) {
                let (a, b) = (clip.samples[i * channels + c] as f32, clip.samples[j * channels + c] as f32);
                let mut s = (a + (b - a) * part) / 32768.0;
                if filter {
                    // Two poles: a wall takes more than one would.
                    self.low[0][c] += (s - self.low[0][c]) * low;
                    self.low[1][c] += (self.low[0][c] - self.low[1][c]) * low;
                    s = self.low[1][c];
                }
                if self.thin > 0.0 {
                    self.high[c] += (s - self.high[c]) * high;
                    s -= self.high[c];
                }
                *heard = s;
            }
            if channels == 1 {
                heard[1] = heard[0];
            }
            left += step_left;
            right += step_right;
            frame[0] += heard[0] * left;
            frame[1] += heard[1] * right;
            self.at += speed;
        }
        self.now = next;
        !(self.ending && next.left.max(next.right) < 5e-4)
    }
}
