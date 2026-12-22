//! What a hunter is heard with: a crossbow, two calls of wood and reed, and maize out of a bag. Made from sums.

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

/// The string slaps against the stops, and the bow hums after it.
pub fn crossbow() -> Vec<f32> {
    let (mut dice, mut a) = (Chance(371), 0.0);
    make(0.42, |t| {
        a += (noise(&mut dice) - a) * 0.45;
        let slap = a * 1.5 * (-t * 95.0).exp();
        let knock = (TAU * 215.0 * t).sin() * 0.55 * (-t * 38.0).exp();
        let hum = (TAU * 96.0 * t).sin() * (1.0 + 0.4 * (TAU * 31.0 * t).sin()) * 0.3 * (-t * 13.0).exp();
        (slap + knock + hum) * hill(t, 0.42, 0.001, 0.06)
    })
}

/// A reed in a tube: "meh", twice, the second one shorter and more hopeful.
pub fn deer_call() -> Vec<f32> {
    let mut turn = 0.0f32;
    make(1.15, |t| {
        let (local, long) = if t < 0.62 { (t, 0.52) } else { (t - 0.62, 0.42) };
        let hz = 392.0 + 60.0 * (local / long * std::f32::consts::PI).sin() + 9.0 * (TAU * 23.0 * local).sin();
        turn = (turn + hz / R).fract();
        let reed: f32 = (1..6).map(|k| (TAU * turn * k as f32).sin() / (k as f32).powf(1.2)).sum();
        reed * 0.32 * hill(local, long, 0.03, 0.14)
    })
}

/// Three grunts through a wooden box.
pub fn boar_call() -> Vec<f32> {
    let (mut dice, mut turn, mut a) = (Chance(372), 0.0f32, 0.0);
    make(1.02, |t| {
        let local = t % 0.34;
        turn = (turn + (92.0 - 60.0 * local) / R).fract();
        a += (noise(&mut dice) - a) * 0.12;
        // The voice comes in puffs, as a snore does.
        let puff = 0.55 + 0.45 * (TAU * 27.0 * local).sin();
        let box_ = (TAU * turn).sin() + 0.6 * (TAU * turn * 3.0).sin() + 0.4 * (TAU * turn * 5.0).sin();
        (box_ * 0.36 + a * 0.8) * puff * hill(local, 0.25, 0.015, 0.09)
    })
}

/// Hard grains on dry ground: many small ticks, fewer and fewer.
pub fn maize() -> Vec<f32> {
    let mut dice = Chance(373);
    let (mut hit, mut pitch) = (0.0f32, 2600.0f32);
    make(0.8, |t| {
        if dice.unit() < (0.8 - t) * 0.0022 {
            hit = 0.35 + 0.5 * dice.unit();
            pitch = 1900.0 + 2300.0 * dice.unit();
        }
        hit *= 0.9965;
        (TAU * pitch * t).sin() * hit * hit * hill(t, 0.8, 0.004, 0.15)
    })
}
