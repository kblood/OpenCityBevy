//! Voices of the smaller birds, made from sums like everything in [`synth`](crate::synth). Each is played higher or lower for
//! several kinds.

use crate::synth::{Chance, RATE};
use std::f32::consts::TAU;

const R: f32 = RATE as f32;

fn make(seconds: f32, mut at: impl FnMut(f32) -> f32) -> Vec<f32> {
    let wave = (0..(seconds * R) as usize).map(|i| at(i as f32 / R).clamp(-1.0, 1.0));
    wave.collect()
}
/// Up, along and down again; silent before and after.
fn hill(t: f32, length: f32, rise: f32, fall: f32) -> f32 {
    (t / rise).min((length - t) / fall).clamp(0.0, 1.0)
}
/// A tone whose pitch moves: keeps its phase, so that nothing clicks.
fn step(phase: &mut f32, hz: f32) -> f32 {
    *phase = (*phase + hz / R).fract();
    *phase * TAU
}

/// Two short notes that fall.
pub fn chirp() -> Vec<f32> {
    let mut phase = 0.0;
    make(0.24, |t| {
        let (local, high) = if t < 0.11 { (t, 4300.0) } else { (t - 0.12, 3700.0) };
        let p = step(&mut phase, high - 9000.0 * local.max(0.0));
        (p.sin() + 0.15 * (2.0 * p).sin()) * 0.45 * hill(local, 0.1, 0.012, 0.06)
    })
}

/// A phrase as at dawn: whistles, a trill, and a last long one. Each note begins, ends and lasts: seconds and hertz.
pub fn birdsong() -> Vec<f32> {
    const NOTES: [(f32, f32, f32, f32); 9] = [
        (0.0, 0.16, 2900.0, 3700.0),
        (0.2, 0.16, 2900.0, 3700.0),
        (0.42, 0.1, 4300.0, 3300.0),
        (0.56, 0.06, 3900.0, 4500.0),
        (0.63, 0.06, 3900.0, 4500.0),
        (0.7, 0.06, 3900.0, 4500.0),
        (0.77, 0.06, 3900.0, 4500.0),
        (0.9, 0.12, 3100.0, 2700.0),
        (1.06, 0.34, 3500.0, 2500.0),
    ];
    let mut phase = 0.0;
    make(1.45, |t| {
        let Some((from, long, a, b)) = NOTES.into_iter().rfind(|n| n.0 <= t) else { return 0.0 };
        let local = t - from;
        let p = step(&mut phase, a + (b - a) * (local / long).min(1.0));
        p.sin() * 0.42 * hill(local, long, 0.015, 0.04)
    })
}

/// A crow: hoarse, and sure of it.
pub fn caw() -> Vec<f32> {
    let mut dice = Chance(341);
    let (mut phase, mut breath) = (0.0, 0.0);
    make(0.46, |t| {
        breath += (dice.unit() * 2.0 - 1.0 - breath) * 0.4;
        let up = (t / 0.07).min(1.0);
        let p = step(&mut phase, 560.0 + 260.0 * up - 420.0 * (t - 0.12).max(0.0));
        let tone = (1.6 * (p.sin() + 0.7 * (2.0 * p).sin() + 0.5 * (3.0 * p).sin())).tanh();
        let rasp = 0.7 + 0.3 * (TAU * 88.0 * t).sin();
        (tone * 0.5 * rasp + breath * 0.3) * hill(t, 0.46, 0.025, 0.2)
    })
}

/// A hawk, high up: one long, hoarse cry that falls.
pub fn hawk_cry() -> Vec<f32> {
    let mut dice = Chance(343);
    let (mut phase, mut breath) = (0.0, 0.0);
    make(1.15, |t| {
        breath += (dice.unit() * 2.0 - 1.0 - breath) * 0.7;
        let hz = 2300.0 + 750.0 * (t / 0.09).min(1.0) - 1050.0 * (t - 0.12).max(0.0);
        let p = step(&mut phase, hz * (1.0 + 0.012 * (TAU * 58.0 * t).sin()));
        let rasp = 0.72 + 0.28 * (TAU * 105.0 * t).sin();
        ((p.sin() + 0.4 * (2.0 * p).sin()) * 0.36 * rasp + breath * 0.14) * hill(t, 1.15, 0.04, 0.55)
    })
}

/// A parrot, twice: harsh and high.
pub fn squawk() -> Vec<f32> {
    let mut dice = Chance(342);
    let (mut phase, mut breath) = (0.0, 0.0);
    make(0.52, |t| {
        breath += (dice.unit() * 2.0 - 1.0 - breath) * 0.6;
        let local = if t < 0.24 { t } else { t - 0.26 };
        let p = step(&mut phase, 1500.0 + 700.0 * (local / 0.05).clamp(0.0, 1.0) - 2600.0 * (local - 0.07).max(0.0));
        let tone = (1.5 * (p.sin() + 0.5 * (2.0 * p).sin())).tanh();
        let rasp = 0.6 + 0.4 * (TAU * 120.0 * t).sin();
        (tone * 0.42 * rasp + breath * 0.22) * hill(local, 0.23, 0.015, 0.12)
    })
}

/// A duck, once. Geese and swans say it lower.
pub fn quack() -> Vec<f32> {
    let mut phase = 0.0;
    make(0.27, |t| {
        let p = step(&mut phase, 330.0 + 130.0 * (t / 0.04).min(1.0) - 420.0 * (t - 0.06).max(0.0));
        // Through the nose: the third to the fifth tone are the loud ones.
        let nose = 0.35 * p.sin() + 0.4 * (2.0 * p).sin() + 0.7 * (3.0 * p).sin() + 0.6 * (4.0 * p).sin() + 0.35 * (5.0 * p).sin();
        (1.3 * nose).tanh() * 0.55 * hill(t, 0.27, 0.012, 0.14)
    })
}

/// An owl: one, two short ones, and one that lasts.
pub fn hoot() -> Vec<f32> {
    let mut phase = 0.0;
    make(2.1, |t| {
        let (local, long) = match t {
            ..0.55 => (t, 0.42),
            ..0.78 => (t - 0.55, 0.18),
            ..1.05 => (t - 0.8, 0.18),
            _ => (t - 1.1, 0.95),
        };
        let p = step(&mut phase, 345.0 + 22.0 * (local / 0.08).clamp(0.0, 1.0) - 30.0 * (local - 0.1).max(0.0));
        (p.sin() + 0.12 * (2.0 * p).sin()) * 0.5 * hill(local, long, 0.06, 0.12)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_voice_is_loud_enough_and_ends_softly() {
        for (i, voice) in [chirp, birdsong, caw, hawk_cry, squawk, quack, hoot].into_iter().enumerate() {
            let wave = voice();
            let peak = wave.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let offset = wave.iter().sum::<f32>() / wave.len() as f32;
            assert!((0.15..=1.0).contains(&peak), "voice {i} has its peak at {peak}");
            assert!(offset.abs() < 0.05, "voice {i} is off centre by {offset}");
            assert!(wave.last().is_some_and(|s| s.abs() < 0.03), "voice {i} breaks off");
        }
    }
}
