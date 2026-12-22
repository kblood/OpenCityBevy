//! Voices and wings of animals, made from sums like everything in [`synth`](crate::synth).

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

/// Wings that beat quickly and get away.
pub fn flutter() -> Vec<f32> {
    let mut dice = Chance(301);
    let (mut a, mut b) = (0.0, 0.0);
    make(0.75, |t| {
        a += (noise(&mut dice) - a) * 0.3;
        b += (a - b) * 0.05;
        let beat = (-(t * 13.0).fract() * 5.0).exp() * ((t * 13.0).fract() * 14.0).min(1.0);
        (a - b) * 1.5 * beat * (1.0 - t / 0.75) * hill(t, 0.75, 0.005, 0.1)
    })
}

/// Three cries of a gull, each falling.
pub fn gull() -> Vec<f32> {
    let mut voice = Voice::default();
    make(1.25, |t| {
        let (n, local) = ((t / 0.4) as i32, t % 0.4);
        let up = (local / 0.05).min(1.0);
        let hz = (900.0 + 520.0 * up - 1100.0 * (local - 0.05).max(0.0)) * (1.0 - 0.06 * n as f32);
        let p = voice.next(hz);
        let harsh = p.sin() + 0.55 * (2.0 * p).sin() + 0.3 * (3.0 * p).sin();
        if n > 2 { 0.0 } else { harsh * 0.3 * hill(local, 0.33, 0.02, 0.16) * (1.0 - 0.2 * n as f32) }
    })
}

/// Coo, low and round: two short ones and a long one.
pub fn coo() -> Vec<f32> {
    let mut voice = Voice::default();
    make(1.2, |t| {
        let (local, length, hz) = match t {
            ..0.22 => (t, 0.2, 370.0),
            ..0.44 => (t - 0.22, 0.2, 395.0),
            _ => (t - 0.44, 0.7, 380.0),
        };
        let roll = 1.0 + 0.35 * (TAU * 24.0 * t).sin();
        let p = voice.next(hz - 45.0 * local / length);
        (p.sin() + 0.18 * (2.0 * p).sin()) * 0.33 * roll * hill(local, length, 0.05, 0.09)
    })
}

/// One bark: a hoarse tone that drops, with breath in it.
pub fn bark() -> Vec<f32> {
    let mut dice = Chance(302);
    let (mut voice, mut a) = (Voice::default(), 0.0);
    make(0.26, |t| {
        a += (noise(&mut dice) - a) * 0.35;
        let p = voice.next(330.0 + 260.0 * (-t * 26.0).exp() - 380.0 * t);
        let tone = (1.8 * (p.sin() + 0.6 * (2.0 * p).sin() + 0.45 * (3.0 * p).sin())).tanh();
        (tone * 0.62 + a * 0.5) * hill(t, 0.26, 0.012, 0.16)
    })
}

/// A short high cry.
pub fn yelp() -> Vec<f32> {
    let mut voice = Voice::default();
    make(0.38, |t| {
        let p = voice.next(780.0 + 620.0 * (t / 0.09).min(1.0) - 1900.0 * (t - 0.12).max(0.0));
        (p.sin() + 0.4 * (2.0 * p).sin()) * 0.42 * hill(t, 0.38, 0.02, 0.2)
    })
}

/// A cat that wants to be left alone.
pub fn hiss() -> Vec<f32> {
    let mut dice = Chance(303);
    let (mut a, mut b) = (0.0, 0.0);
    make(0.7, |t| {
        let n = noise(&mut dice);
        a += (n - a) * 0.75;
        b += (a - b) * 0.35;
        (a - b) * 0.7 * hill(t, 0.7, 0.05, 0.4)
    })
}

/// Twenty-five soft beats a second, in and out.
pub fn purr() -> Vec<f32> {
    let mut dice = Chance(304);
    let mut a = 0.0;
    make(2.0, |t| {
        a += (noise(&mut dice) - a) * 0.12;
        let beat = (-(t * 25.0).fract() * 6.0).exp() * ((t * 25.0).fract() * 12.0).min(1.0);
        let breath = 0.65 + 0.35 * (TAU * 0.9 * t).sin();
        (a * 1.6 + (TAU * 110.0 * t).sin() * 0.35) * beat * breath * hill(t, 2.0, 0.15, 0.3)
    })
}

/// An alligator: a hiss over a growl one feels more than hears.
pub fn gator() -> Vec<f32> {
    let mut dice = Chance(305);
    let (mut a, mut b, mut voice) = (0.0, 0.0, Voice::default());
    make(1.7, |t| {
        let n = noise(&mut dice);
        a += (n - a) * 0.45;
        b += (a - b) * 0.12;
        let p = voice.next(62.0 + 7.0 * (TAU * 1.1 * t).sin());
        let growl = (2.4 * (p.sin() + 0.7 * (2.0 * p).sin() + 0.5 * (3.0 * p).sin())).tanh() * (0.7 + 0.3 * (TAU * 19.0 * t).sin());
        (growl * 0.42 + (a - b) * 0.34) * hill(t, 1.7, 0.12, 0.7)
    })
}

/// A cat that wants something: opens up, and closes again.
pub fn meow() -> Vec<f32> {
    let mut dice = Chance(307);
    let (mut voice, mut a) = (Voice::default(), 0.0);
    make(0.72, |t| {
        a += (noise(&mut dice) - a) * 0.5;
        // From "m" over "ee" to "ow": the overtones come and go with the mouth.
        let open = (t / 0.16).min(1.0) * (1.0 - ((t - 0.4) / 0.32).clamp(0.0, 1.0));
        let p = voice.next(560.0 + 250.0 * (std::f32::consts::PI * (t / 0.62).min(1.0)).sin() + 9.0 * (TAU * 6.0 * t).sin());
        let tone = p.sin() + open * (0.75 * (2.0 * p).sin() + 0.5 * (3.0 * p).sin() + 0.25 * (4.0 * p).sin());
        ((1.1 * tone).tanh() * 0.5 + a * 0.06 * open) * hill(t, 0.72, 0.06, 0.2)
    })
}

/// A dolphin breathes out at the surface.
pub fn blow() -> Vec<f32> {
    let mut dice = Chance(306);
    let (mut a, mut b) = (0.0, 0.0);
    make(0.55, |t| {
        a += (noise(&mut dice) - a) * 0.4;
        b += (a - b) * 0.07;
        (a - b) * 0.95 * (-t * 5.0).exp() * hill(t, 0.55, 0.02, 0.15)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_voice_is_loud_enough_and_ends_softly() {
        for (i, voice) in [flutter, gull, coo, bark, yelp, hiss, meow, purr, gator, blow].into_iter().enumerate() {
            let wave = voice();
            let peak = wave.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let offset = wave.iter().sum::<f32>() / wave.len() as f32;
            assert!((0.15..=1.0).contains(&peak), "voice {i} has its peak at {peak}");
            assert!(offset.abs() < 0.05, "voice {i} is off centre by {offset}");
            assert!(wave.last().is_some_and(|s| s.abs() < 0.03), "voice {i} breaks off");
        }
    }
}
