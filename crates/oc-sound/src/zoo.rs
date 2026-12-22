//! Voices of the zoo, made from sums like everything in [`synth`](crate::synth).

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

/// A tone whose pitch moves: keeps its phase, so that nothing clicks.
#[derive(Default)]
struct Voice(f32);
impl Voice {
    fn next(&mut self, hz: f32) -> f32 {
        self.0 = (self.0 + hz / R).fract();
        self.0 * TAU
    }
}

/// An elephant: brass with too much wind in it, up and away.
pub fn trumpet() -> Vec<f32> {
    let mut dice = Chance(311);
    let (mut voice, mut a) = (Voice::default(), 0.0);
    make(1.3, |t| {
        a += (noise(&mut dice) - a) * 0.5;
        let hz = 330.0 + 260.0 * (t / 0.18).min(1.0) + 90.0 * (t * 2.4).sin() - 260.0 * (t - 0.85).max(0.0);
        let p = voice.next(hz * (1.0 + 0.02 * (TAU * 31.0 * t).sin()));
        let brass = p.sin() + 0.8 * (2.0 * p).sin() + 0.7 * (3.0 * p).sin() + 0.5 * (4.0 * p).sin() + 0.35 * (5.0 * p).sin();
        ((1.3 * brass).tanh() * 0.6 + a * 0.22) * hill(t, 1.3, 0.05, 0.4)
    })
}

/// A lion: three breaths of gravel, the first the longest.
pub fn roar() -> Vec<f32> {
    let mut dice = Chance(312);
    let (mut voice, mut a, mut b) = (Voice::default(), 0.0, 0.0);
    make(3.4, |t| {
        let (local, length, loud) = match t {
            ..1.7 => (t, 1.65, 1.0),
            ..2.6 => (t - 1.7, 0.8, 0.7),
            _ => (t - 2.6, 0.7, 0.5),
        };
        a += (noise(&mut dice) - a) * 0.22;
        b += (a - b) * 0.02;
        let p = voice.next(74.0 + 58.0 * (std::f32::consts::PI * (local / length).min(1.0)).sin());
        let throat = (2.6 * (p.sin() + 0.8 * (2.0 * p).sin() + 0.6 * (3.0 * p).sin() + 0.4 * (5.0 * p).sin())).tanh();
        let rattle = 0.72 + 0.28 * (TAU * 27.0 * t).sin();
        (throat * 0.55 * rattle + (a - b) * 0.8) * loud * hill(local, length, 0.16, 0.45)
    })
}

/// A hippo laughs at something only it has heard: four grunts, falling.
pub fn grunt() -> Vec<f32> {
    let mut dice = Chance(313);
    let (mut voice, mut a) = (Voice::default(), 0.0);
    make(1.5, |t| {
        let n = (t / 0.36).floor().min(3.0);
        let local = t - n * 0.36;
        a += (noise(&mut dice) - a) * 0.12;
        let p = voice.next((118.0 - 9.0 * n) * (1.0 - 0.35 * local));
        let tone = (2.0 * (p.sin() + 0.7 * (2.0 * p).sin() + 0.4 * (3.0 * p).sin())).tanh();
        (tone * 0.62 + a * 0.6) * (1.0 - 0.15 * n) * hill(local, 0.33, 0.03, 0.17)
    })
}

/// Two hands on a big chest, a dozen quick beats.
pub fn drum() -> Vec<f32> {
    let mut dice = Chance(314);
    let (mut voice, mut a) = (Voice::default(), 0.0);
    make(1.35, |t| {
        let n = (t / 0.1).floor().min(11.0);
        let local = t - n * 0.1;
        a += (noise(&mut dice) - a) * 0.3;
        let hand = if n as i32 % 2 == 0 { 172.0 } else { 196.0 };
        let p = voice.next(hand * (1.0 + 0.5 * (-local * 90.0).exp()));
        let beat = (-local * 24.0).exp() * (local / 0.003).min(1.0);
        (p.sin() * 0.85 + a * 0.5 * (-local * 120.0).exp()) * beat * (0.6 + 0.4 * (n / 5.0).min(1.0)) * hill(t, 1.35, 0.002, 0.1)
    })
}

/// A monkey says what it thinks, quickly.
pub fn chatter() -> Vec<f32> {
    let mut voice = Voice::default();
    make(0.95, |t| {
        let n = (t / 0.105).floor().min(8.0);
        let local = t - n * 0.105;
        let top = 1250.0 + 240.0 * (n * 2.1).sin() + if n > 6.0 { 420.0 } else { 0.0 };
        let p = voice.next(top - 3800.0 * local);
        (p.sin() + 0.5 * (2.0 * p).sin() + 0.25 * (3.0 * p).sin()) * 0.42 * hill(local, 0.085, 0.008, 0.045) * hill(t, 0.95, 0.002, 0.03)
    })
}

/// A penguin, who sounds like a small donkey with a cold: in, and out.
pub fn bray() -> Vec<f32> {
    let mut dice = Chance(315);
    let (mut voice, mut a) = (Voice::default(), 0.0);
    make(1.0, |t| {
        let (local, length, hz) = if t < 0.38 { (t, 0.36, 560.0 + 260.0 * t) } else { (t - 0.38, 0.6, 400.0 - 130.0 * (t - 0.38)) };
        a += (noise(&mut dice) - a) * 0.5;
        let p = voice.next(hz * (1.0 + 0.05 * (TAU * 38.0 * t).sin()));
        let reed = (1.6 * (p.sin() + 0.7 * (2.0 * p).sin() + 0.6 * (3.0 * p).sin())).tanh();
        (reed * 0.5 + a * 0.2) * (0.75 + 0.25 * (TAU * 38.0 * t).sin()) * hill(local, length, 0.03, 0.14)
    })
}
