//! Voices of the small and wild animals, made from sums like everything in [`synth`](crate::synth).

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

/// A raccoon, a squirrel or an otter has an opinion: seven quick hoarse chirps.
pub fn chitter() -> Vec<f32> {
    let (mut voice, mut dice, mut a) = (Voice::default(), Chance(331), 0.0);
    make(0.62, |t| {
        let (n, local) = ((t / 0.08).floor(), t % 0.08);
        a += (noise(&mut dice) - a) * 0.5;
        let p = voice.next(1250.0 + 160.0 * (n * 2.1).sin() - 5200.0 * local);
        let tone = p.sin() + 0.5 * (2.0 * p).sin();
        if n > 6.0 { 0.0 } else { (tone * 0.36 + a * 0.2) * hill(local, 0.06, 0.006, 0.03) * (1.0 - 0.07 * n) }
    })
}

/// Air through a broad nose: a deer, a boar or a pony.
pub fn snort() -> Vec<f32> {
    let (mut dice, mut a, mut b) = (Chance(332), 0.0, 0.0);
    make(0.45, |t| {
        a += (noise(&mut dice) - a) * 0.38;
        b += (a - b) * 0.06;
        let lips = 0.6 + 0.4 * (TAU * (46.0 - 40.0 * t) * t).sin();
        (a - b) * 1.35 * lips * (-t * 4.0).exp() * hill(t, 0.45, 0.012, 0.18)
    })
}

/// A bear blows, twice, with a deep voice under it.
pub fn huff() -> Vec<f32> {
    let (mut dice, mut voice) = (Chance(333), Voice::default());
    let (mut a, mut b) = (0.0, 0.0);
    make(1.15, |t| {
        a += (noise(&mut dice) - a) * 0.2;
        b += (a - b) * 0.03;
        let (local, long) = if t < 0.45 { (t, 0.42) } else { (t - 0.45, 0.7) };
        let p = voice.next(74.0 - 16.0 * local);
        let deep = (2.0 * (p.sin() + 0.6 * (2.0 * p).sin() + 0.4 * (3.0 * p).sin())).tanh();
        ((a - b) * 1.2 + deep * 0.29) * hill(local, long, 0.05, 0.26)
    })
}

/// A frog: a row of clicks through a round throat.
pub fn croak() -> Vec<f32> {
    let mut voice = Voice::default();
    make(0.5, |t| {
        let beat = (t * 34.0).fract();
        let p = voice.next(560.0 + 120.0 * (t / 0.5));
        let throat = (-beat * 5.0).exp() * (beat * 16.0).min(1.0);
        (p.sin() + 0.5 * (2.0 * p).sin()) * 0.5 * throat * hill(t, 0.5, 0.04, 0.12)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_voice_is_loud_enough_and_ends_softly() {
        for (i, voice) in [chitter, snort, huff, croak].into_iter().enumerate() {
            let wave = voice();
            let peak = wave.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            // At 1 it would be cut off, and that crackles.
            assert!((0.15..0.99).contains(&peak), "voice {i} has its peak at {peak}");
            assert!(wave.last().is_some_and(|s| s.abs() < 0.03), "voice {i} breaks off");
        }
    }
}
