//! What is heard of alligators besides their hiss, made from sums like everything in [`synth`](crate::synth).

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

/// An old one tells the marsh that it is still there: three long rattling notes, felt more than heard.
pub fn bellow() -> Vec<f32> {
    let mut dice = Chance(361);
    let (mut turn, mut low) = (0.0f32, 0.0f32);
    make(3.6, |t| {
        let (local, length) =
            [(0.0, 1.0), (1.15, 1.05), (2.35, 1.2)].into_iter().find(|n| t >= n.0 && t < n.0 + n.1).map_or((0.0, 1.0), |n| (t - n.0, n.1));
        let k = local / length;
        turn = (turn + (52.0 + 26.0 * (k * 3.0).sin()) / R).fract();
        // A slack string: many overtones, and it beats against itself.
        let voice: f32 = (1..=9).map(|n| (TAU * turn * n as f32).sin() / n as f32).sum();
        low += (noise(&mut dice) - low) * 0.05;
        let rattle = 0.55 + 0.45 * (TAU * 17.0 * t).sin();
        (voice * 0.42 + low * 0.7) * rattle * hill(local, length, 0.2, 0.35)
    })
}

/// "Umph", five times, from somebody as long as a hand: they call for their mother.
pub fn hatchling() -> Vec<f32> {
    let mut turn = 0.0f32;
    make(1.5, |t| {
        let local = (t / 0.28).fract() * 0.28;
        let k = (local / 0.13).min(1.0);
        turn = (turn + (620.0 - 330.0 * k) / R).fract();
        let p = turn * TAU;
        (p.sin() + 0.45 * (2.0 * p).sin() + 0.2 * (3.0 * p).sin()) * 0.4 * hill(local, 0.14, 0.012, 0.08) * hill(t, 1.5, 0.01, 0.4)
    })
}

/// Air that rises from something that lets it out slowly.
pub fn bubbles() -> Vec<f32> {
    let mut dice = Chance(362);
    let (mut turn, mut hz, mut loud) = (0.0f32, 300.0f32, 0.0f32);
    make(1.4, |t| {
        if dice.unit() < 16.0 / R {
            (hz, loud) = (240.0 + 420.0 * dice.unit(), 0.35 + 0.4 * dice.unit());
        }
        // Each one's note climbs while it closes.
        hz *= 1.0 + 7.0 / R;
        loud *= 1.0 - 26.0 / R;
        turn = (turn + hz / R).fract();
        (turn * TAU).sin() * loud * hill(t, 1.4, 0.03, 0.3)
    })
}

/// Two boards with teeth that meet.
pub fn snap() -> Vec<f32> {
    let mut dice = Chance(363);
    let (mut a, mut b) = (0.0f32, 0.0f32);
    make(0.42, |t| {
        let n = noise(&mut dice);
        a += (n - a) * 0.5;
        b += (a - b) * 0.08;
        let clap = (a - b) * 1.3 * (-t * 90.0).exp();
        let hollow = (TAU * 128.0 * t).sin() * 0.75 * (-t * 17.0).exp();
        let wood = (TAU * 610.0 * t).sin() * 0.35 * (-t * 45.0).exp();
        (clap + hollow + wood) * hill(t, 0.42, 0.001, 0.1)
    })
}

/// Tape pulled off its roll, twice round and torn.
pub fn tape() -> Vec<f32> {
    let mut dice = Chance(364);
    let (mut a, mut was) = (0.0f32, 0.0f32);
    make(1.1, |t| {
        let pull = hill(t, 0.42, 0.03, 0.05).max(hill(t - 0.5, 0.38, 0.03, 0.05));
        let tear = 1.4 * hill(t - 0.96, 0.1, 0.004, 0.08);
        // It sticks and lets go, some hundred times a second, faster toward the end of each pull.
        let teeth = 0.35 + 0.65 * (TAU * (95.0 + 90.0 * t) * t).sin().max(0.0);
        let n = noise(&mut dice);
        a = 0.72 * (a + n - was);
        was = n;
        a * 0.62 * (pull * teeth + tear) * hill(t, 1.1, 0.004, 0.03)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_voice_is_loud_enough_and_ends_softly() {
        for (i, voice) in [bellow, hatchling, bubbles, snap, tape].into_iter().enumerate() {
            let wave = voice();
            let peak = wave.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let offset = wave.iter().sum::<f32>() / wave.len() as f32;
            assert!((0.15..=1.0).contains(&peak), "voice {i} has its peak at {peak}");
            assert!(offset.abs() < 0.05, "voice {i} is off centre by {offset}");
            assert!(wave.last().is_some_and(|s| s.abs() < 0.03), "voice {i} breaks off");
        }
    }
}
