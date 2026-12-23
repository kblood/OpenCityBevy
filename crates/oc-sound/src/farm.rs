//! Voices of the farm, made from sums like those in [`animals`](crate::animals).

use crate::synth::{Chance, RATE};
use std::f32::consts::TAU;

const R: f32 = RATE as f32;

fn make(seconds: f32, mut at: impl FnMut(f32) -> f32) -> Vec<f32> {
    let wave = (0..(seconds * R) as usize).map(|i| at(i as f32 / R).clamp(-1.0, 1.0));
    wave.collect()
}
fn hill(t: f32, length: f32, rise: f32, fall: f32) -> f32 {
    (t / rise).min((length - t) / fall).clamp(0.0, 1.0)
}
/// Smoothly from 0 to 1 between two moments.
fn ease(t: f32, from: f32, to: f32) -> f32 {
    let x = ((t - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A tone whose pitch moves: keeps its phase, so that nothing clicks.
#[derive(Default)]
struct Voice(f32);
impl Voice {
    fn next(&mut self, hz: f32) -> f32 {
        self.0 = (self.0 + hz / R).fract();
        self.0 * TAU
    }
}
fn noise(dice: &mut Chance) -> f32 {
    dice.unit() * 2.0 - 1.0
}
/// A tone with overtones: `open` 0 is a closed mouth, 1 an open one.
fn throat(p: f32, open: f32) -> f32 {
    let over = 0.7 * (2.0 * p).sin() + 0.6 * (3.0 * p).sin() + 0.4 * (4.0 * p).sin() + 0.25 * (6.0 * p).sin();
    p.sin() + open * over
}

/// A cow: closed at first, then open, up and slowly down again.
pub fn moo() -> Vec<f32> {
    let mut dice = Chance(311);
    let (mut voice, mut a) = (Voice::default(), 0.0);
    make(1.7, |t| {
        a += (noise(&mut dice) - a) * 0.1;
        let open = ease(t, 0.18, 0.5) * (1.0 - 0.7 * ease(t, 1.2, 1.7));
        let hz = 128.0 + 52.0 * ease(t, 0.1, 0.6) - 46.0 * ease(t, 0.9, 1.7) + 2.5 * (TAU * 5.0 * t).sin();
        let p = voice.next(hz);
        ((1.3 * throat(p, open)).tanh() * (0.32 + 0.28 * open) + a * 0.35 * open) * hill(t, 1.7, 0.1, 0.4)
    })
}

/// A sheep, or with a higher voice a goat: a flat tone that trembles.
pub fn baa() -> Vec<f32> {
    let mut dice = Chance(312);
    let (mut voice, mut a) = (Voice::default(), 0.0);
    make(0.95, |t| {
        a += (noise(&mut dice) - a) * 0.4;
        let shake = 0.62 + 0.38 * (TAU * 8.5 * t).sin();
        let p = voice.next(330.0 - 50.0 * t + 14.0 * (TAU * 8.5 * t).sin());
        ((1.6 * throat(p, 0.9)).tanh() * 0.5 + a * 0.14) * shake * hill(t, 0.95, 0.04, 0.25)
    })
}

/// Two grunts: beats of rough air, the second one higher.
pub fn oink() -> Vec<f32> {
    let mut dice = Chance(313);
    let (mut a, mut b, mut voice) = (0.0, 0.0, Voice::default());
    make(0.62, |t| {
        let (local, length, hz) = if t < 0.27 { (t, 0.22, 58.0) } else { (t - 0.27, 0.34, 78.0 + 150.0 * (t - 0.27)) };
        a += (noise(&mut dice) - a) * 0.3;
        b += (a - b) * 0.06;
        let p = voice.next(hz);
        let beat = 0.5 + 0.5 * p.sin();
        ((a - b) * 1.5 * beat * beat + (2.0 * throat(p, 1.0)).tanh() * 0.3) * hill(local, length, 0.025, 0.1)
    })
}

/// A hen: three short ones and a longer one.
pub fn cluck() -> Vec<f32> {
    let mut voice = Voice::default();
    make(0.95, |t| {
        let (local, length, hz) = match t {
            ..0.17 => (t, 0.07, 620.0),
            ..0.34 => (t - 0.17, 0.07, 600.0),
            ..0.5 => (t - 0.34, 0.07, 640.0),
            _ => (t - 0.5, 0.4, 780.0),
        };
        let p = voice.next(hz - 700.0 * local.min(0.3));
        (1.4 * throat(p, 0.5)).tanh() * 0.45 * hill(local, length, 0.008, 0.6 * length)
    })
}

/// A rooster: three short calls that climb, and a long one that falls.
pub fn crow() -> Vec<f32> {
    let mut dice = Chance(314);
    let (mut voice, mut a) = (Voice::default(), 0.0);
    make(1.95, |t| {
        a += (noise(&mut dice) - a) * 0.5;
        let (local, length, from, to) = match t {
            ..0.2 => (t, 0.17, 520.0, 610.0),
            ..0.38 => (t - 0.2, 0.15, 700.0, 740.0),
            ..0.72 => (t - 0.38, 0.32, 780.0, 960.0),
            _ => (t - 0.72, 1.2, 900.0, 520.0),
        };
        let p = voice.next(from + (to - from) * (local / length).clamp(0.0, 1.0));
        ((1.5 * throat(p, 0.8)).tanh() * 0.5 + a * 0.1) * hill(local, length, 0.02, 0.3 * length)
    })
}

/// A donkey: in with a squeak, out with a roar, three times, each weaker. Higher it is a zebra.
pub fn donkey() -> Vec<f32> {
    let mut dice = Chance(316);
    let (mut voice, mut a) = (Voice::default(), 0.0);
    make(2.75, |t| {
        a += (noise(&mut dice) - a) * 0.45;
        let n = (t / 0.92).floor().min(2.0);
        let (local, loud) = (t - n * 0.92, 1.0 - 0.22 * n);
        if local < 0.36 {
            let p = voice.next(610.0 + 420.0 * local);
            ((1.2 * throat(p, 0.5)).tanh() * 0.3 + a * 0.34) * loud * hill(local, 0.34, 0.05, 0.08)
        } else {
            let out = local - 0.38;
            let p = voice.next(262.0 - 95.0 * out.max(0.0));
            // The breath flutters in the throat.
            let flutter = 0.72 + 0.28 * (TAU * 27.0 * t).sin();
            ((1.8 * throat(p, 1.0)).tanh() * 0.52 + a * 0.18) * flutter * loud * hill(out, 0.5, 0.04, 0.2)
        }
    })
}

/// A goose calls twice through the nose.
pub fn gaggle() -> Vec<f32> {
    let mut dice = Chance(315);
    let (mut voice, mut a) = (Voice::default(), 0.0);
    make(0.66, |t| {
        a += (noise(&mut dice) - a) * 0.5;
        let (local, length, hz) = if t < 0.32 { (t, 0.25, 400.0) } else { (t - 0.32, 0.32, 440.0) };
        // The voice breaks upwards and falls back.
        let p = voice.next(hz + 130.0 * ease(local, 0.02, 0.08) - 190.0 * local);
        let nose = 0.5 * p.sin() + (2.0 * p).sin() + 0.8 * (3.0 * p).sin() + 0.6 * (5.0 * p).sin();
        ((1.5 * nose).tanh() * 0.45 + a * 0.12) * hill(local, length, 0.015, 0.12)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_voice_is_loud_enough_and_ends_softly() {
        for (i, voice) in [moo, baa, oink, cluck, crow, donkey, gaggle].into_iter().enumerate() {
            let wave = voice();
            let peak = wave.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let offset = wave.iter().sum::<f32>() / wave.len() as f32;
            assert!((0.15..=1.0).contains(&peak), "voice {i} has its peak at {peak}");
            assert!(offset.abs() < 0.05, "voice {i} is off centre by {offset}");
            assert!(wave.last().is_some_and(|s| s.abs() < 0.03), "voice {i} breaks off");
        }
    }
}
