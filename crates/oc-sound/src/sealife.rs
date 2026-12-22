//! What is heard in the sea, made from sums like everything in [`synth`](crate::synth).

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

/// Three long calls, each on its own slide, with the bay as an echo.
pub fn whale_song() -> Vec<f32> {
    // From, length, and the pitch at the start, in the middle and at the end.
    const CALLS: [(f32, f32, [f32; 3]); 3] =
        [(0.0, 1.9, [170.0, 330.0, 290.0]), (2.1, 1.3, [440.0, 380.0, 150.0]), (3.6, 1.7, [120.0, 210.0, 235.0])];
    let mut turn = 0.0f32;
    let mut wave = make(6.4, |t| {
        let Some((from, length, hz)) = CALLS.into_iter().find(|c| t >= c.0 && t < c.0 + c.1) else { return 0.0 };
        let (local, k) = (t - from, (t - from) / length * 2.0);
        let hz = if k < 1.0 { hz[0] + (hz[1] - hz[0]) * k } else { hz[1] + (hz[2] - hz[1]) * (k - 1.0) };
        turn = (turn + hz * (1.0 + 0.012 * (TAU * 5.0 * t).sin()) / R).fract();
        let p = turn * TAU;
        (p.sin() + 0.32 * (2.0 * p).sin() + 0.12 * (3.0 * p).sin()) * 0.42 * hill(local, length, 0.22, 0.4)
    });
    for (seconds, share) in [(0.31, 0.35), (0.74, 0.22)] {
        let late = (seconds * R) as usize;
        for i in late..wave.len() {
            wave[i] += wave[i - late] * share;
        }
    }
    let end = wave.len() as f32 / R;
    wave.iter_mut().enumerate().for_each(|(i, w)| *w = (*w * 0.8).clamp(-1.0, 1.0) * hill(i as f32 / R, end, 0.01, 0.5));
    wave
}

/// A great breath out through a narrow hole, and a hollow one in.
pub fn whale_blow() -> Vec<f32> {
    let mut dice = Chance(341);
    let (mut a, mut b, mut c) = (0.0, 0.0, 0.0);
    make(2.3, |t| {
        a += (noise(&mut dice) - a) * 0.45;
        b += (a - b) * 0.03;
        c += (a - c) * 0.09;
        let out = (t / 0.05).min(1.0) * (-t * 2.6).exp();
        let back = hill(t - 1.3, 0.8, 0.3, 0.4) * 0.35;
        ((a - b) * 1.5 * out + (c - b) * 2.2 * back) * hill(t, 2.3, 0.004, 0.15)
    })
}

/// Hundreds of small fish at the surface at once: rain from below.
pub fn boil() -> Vec<f32> {
    let mut dice = Chance(342);
    let (mut a, mut b, mut drop, mut beat) = (0.0, 0.0, 0.0f32, 0.0f32);
    make(3.0, |t| {
        a += (noise(&mut dice) - a) * 0.4;
        b += (a - b) * 0.06;
        // Some forty slaps a second, none like the other.
        if dice.unit() < 40.0 / R {
            drop = 0.4 + 0.6 * dice.unit();
        }
        drop *= 1.0 - 38.0 / R;
        beat += (drop - beat) * 0.02;
        (a - b) * (0.18 + 1.3 * beat) * hill(t, 3.0, 0.5, 1.2)
    })
}

/// Shrimps by the thousand, snapping: a reef at rest sounds like bacon.
pub fn reef_crackle() -> Vec<f32> {
    let mut dice = Chance(343);
    let (mut snap, mut a, mut was) = (0.0f32, 0.0f32, 0.0f32);
    make(2.7, |t| {
        if dice.unit() < 45.0 / R {
            // Most of them are far away.
            snap = dice.unit().powi(4).max(0.05);
        }
        snap *= 1.0 - 700.0 / R;
        let n = noise(&mut dice) * snap;
        // Only what is high of it, or it would be steps on gravel.
        a = 0.6 * (a + n - was);
        was = n;
        a * 1.3 * hill(t, 2.7, 0.15, 0.3)
    })
}

/// Two small squeaks from a very large animal.
pub fn manatee() -> Vec<f32> {
    let mut turn = 0.0f32;
    make(0.75, |t| {
        let (local, length, hz) = if t < 0.34 { (t, 0.3, 1150.0) } else { (t - 0.34, 0.38, 1350.0) };
        let k = (local / length).clamp(0.0, 1.0);
        turn = (turn + (hz + 520.0 * (k * 3.1).sin()) / R).fract();
        let p = turn * TAU;
        (p.sin() + 0.4 * (2.0 * p).sin() + 0.15 * (3.0 * p).sin()) * 0.34 * hill(local, length, 0.04, 0.12)
    })
}
