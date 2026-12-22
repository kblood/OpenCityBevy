//! Hooves, voices and a falling rail, made from sums like everything in [`synth`](crate::synth).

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
fn noise(dice: &mut Chance) -> f32 {
    dice.unit() * 2.0 - 1.0
}

/// A hoof on earth: a dull thump and a little grass.
pub fn hoof_soft() -> Vec<f32> {
    let mut dice = Chance(401);
    let (mut a, mut b) = (0.0, 0.0);
    make(0.17, |t| {
        a += (noise(&mut dice) - a) * 0.22;
        b += (a - b) * 0.05;
        // The tone falls as the ground gives way.
        let thump = (TAU * (78.0 * t + 1.1 * (1.0 - (-t * 38.0).exp()))).sin() * (-t * 27.0).exp();
        (thump * 0.75 + (a - b) * 0.9 * (-t * 34.0).exp()) * hill(t, 0.17, 0.002, 0.04)
    })
}

/// A shoe on stone: hollow, with iron in it.
pub fn hoof_hard() -> Vec<f32> {
    let mut dice = Chance(402);
    let mut a = 0.0;
    make(0.14, |t| {
        let n = noise(&mut dice);
        a += (n - a) * 0.5;
        let hollow = (TAU * 640.0 * t).sin() * (-t * 62.0).exp() + 0.6 * (TAU * 1130.0 * t).sin() * (-t * 85.0).exp();
        let iron = 0.16 * (TAU * 3150.0 * t).sin() * (-t * 45.0).exp();
        (hollow * 0.5 + iron + a * 0.5 * (-t * 150.0).exp()) * hill(t, 0.14, 0.001, 0.04)
    })
}

/// A neigh: it starts high, shakes, and falls into the chest.
pub fn neigh() -> Vec<f32> {
    const LONG: f32 = 1.45;
    let mut dice = Chance(403);
    let (mut phase, mut a) = (0.0f32, 0.0);
    make(LONG, |t| {
        a += (noise(&mut dice) - a) * 0.4;
        let base = 620.0 + 420.0 * (t / 0.16).min(1.0) - 640.0 * ((t - 0.2) / (LONG - 0.2)).max(0.0);
        // The shaking gets slower and deeper.
        let shake = (TAU * (11.5 * t - 1.6 * t * t)).sin();
        phase = (phase + base * (1.0 + 0.09 * shake * (t / 0.25).min(1.0)) / R).fract();
        let p = phase * TAU;
        let tone = (1.5 * (p.sin() + 0.55 * (2.0 * p).sin() + 0.4 * (3.0 * p).sin() + 0.2 * (4.0 * p).sin())).tanh();
        (tone * 0.5 * (0.78 + 0.22 * shake) + a * 0.22) * hill(t, LONG, 0.05, 0.55)
    })
}

/// Breath through loose lips.
pub fn snort() -> Vec<f32> {
    let mut dice = Chance(404);
    let (mut a, mut b) = (0.0, 0.0);
    make(0.6, |t| {
        a += (noise(&mut dice) - a) * 0.3;
        b += (a - b) * 0.04;
        let lips = 0.55 + 0.45 * (TAU * (27.0 - 11.0 * t) * t).sin();
        (a - b) * 1.7 * lips * (-t * 3.2).exp() * hill(t, 0.6, 0.02, 0.18)
    })
}

/// A wooden pole that falls off its cups and jumps once.
pub fn rail() -> Vec<f32> {
    let mut dice = Chance(405);
    let mut a = 0.0;
    let knock = |t: f32, hz: f32| {
        if t < 0.0 { 0.0 } else { ((TAU * hz * t).sin() + 0.5 * (TAU * hz * 2.7 * t).sin()) * (-t * 21.0).exp() * (t * 900.0).min(1.0) }
    };
    make(0.85, |t| {
        a += (noise(&mut dice) - a) * 0.3;
        let wood = knock(t, 415.0) + 0.8 * knock(t - 0.27, 265.0) + 0.45 * knock(t - 0.46, 285.0) + 0.25 * knock(t - 0.57, 300.0);
        let ground = a * 0.5 * if t > 0.27 { (-(t - 0.27) * 18.0).exp() } else { 0.0 };
        (wood * 0.52 + ground) * hill(t, 0.85, 0.001, 0.12)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_loud_enough_and_ends_softly() {
        for (i, voice) in [hoof_soft, hoof_hard, neigh, snort, rail].into_iter().enumerate() {
            let wave = voice();
            let peak = wave.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let offset = wave.iter().sum::<f32>() / wave.len() as f32;
            assert!((0.15..=1.0).contains(&peak), "sound {i} has its peak at {peak}");
            assert!(offset.abs() < 0.05, "sound {i} is off centre by {offset}");
            assert!(wave.last().is_some_and(|s| s.abs() < 0.03), "sound {i} breaks off");
        }
    }
}
