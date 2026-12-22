//! Music for sequences: four short pieces of our own that go round without a seam. A soft chord that breathes, a low note under
//! it, and a small tune on something between a bell and a string.

use crate::synth::RATE;
use std::f32::consts::TAU;

const R: f32 = RATE as f32;
/// Samples of a millisecond.
const BLOCK: usize = 24;

struct Piece {
    /// Seconds of a bar.
    bar: f32,
    /// Each bar: the low note, the chord, and the tune in eighths. Notes are keys of a piano (69 is 440 Hz), 0 is a rest.
    bars: &'static [(u8, [u8; 4], [u8; 8])],
    /// How strongly the low note beats in eighths; 0 lets it lie.
    beat: f32,
    /// How bright the chord is.
    bright: f32,
}

/// These are long, so they are made when a sequence wants one, and dropped with it.
pub const KIND: &str = "score_";
pub const NAMES: [&str; 4] = ["score_dawn", "score_work", "score_low", "score_end"];

const PIECES: [Piece; 4] = [
    // A morning on the water, in D.
    Piece {
        bar: 4.0,
        bars: &[
            (38, [57, 62, 66, 69], [0, 0, 81, 0, 78, 0, 0, 74]),
            (35, [54, 59, 62, 69], [0, 0, 76, 78, 0, 0, 0, 0]),
            (43, [55, 59, 62, 66], [0, 0, 78, 0, 74, 0, 71, 0]),
            (45, [57, 61, 64, 71], [73, 0, 0, 0, 76, 0, 0, 0]),
            (42, [57, 61, 66, 69], [0, 0, 81, 0, 85, 0, 0, 81]),
            (43, [55, 62, 66, 71], [0, 83, 0, 81, 0, 0, 78, 0]),
            (40, [55, 59, 64, 66], [0, 0, 79, 0, 78, 0, 74, 0]),
            (45, [57, 62, 64, 69], [76, 0, 0, 0, 0, 0, 73, 0]),
            (38, [57, 62, 66, 73], [74, 0, 0, 78, 0, 81, 0, 0]),
            (43, [55, 59, 62, 69], [83, 0, 81, 0, 78, 0, 0, 0]),
            (40, [55, 59, 62, 66], [0, 79, 0, 78, 0, 74, 0, 0]),
            (45, [57, 61, 64, 67], [0, 0, 76, 0, 73, 0, 0, 0]),
        ],
        beat: 0.35,
        bright: 0.5,
    },
    // Something is being planned, in E minor.
    Piece {
        bar: 2.4,
        bars: &[
            (40, [55, 59, 64, 66], [76, 0, 0, 79, 0, 0, 78, 0]),
            (40, [55, 59, 64, 67], [0, 0, 74, 0, 71, 0, 0, 0]),
            (36, [55, 60, 64, 67], [76, 0, 0, 79, 0, 0, 83, 0]),
            (38, [54, 57, 62, 66], [0, 0, 81, 0, 78, 0, 0, 0]),
            (40, [55, 59, 62, 67], [76, 0, 0, 79, 0, 0, 78, 0]),
            (45, [57, 60, 64, 67], [0, 0, 74, 0, 72, 0, 71, 0]),
            (43, [55, 59, 62, 66], [74, 0, 0, 71, 0, 0, 0, 0]),
            (47, [54, 57, 63, 66], [75, 0, 0, 78, 0, 0, 0, 0]),
        ],
        beat: 1.0,
        bright: 0.35,
    },
    // The bill, in C minor: almost only the low note.
    Piece {
        bar: 4.5,
        bars: &[
            (36, [55, 60, 63, 67], [0, 0, 0, 0, 75, 0, 74, 0]),
            (36, [56, 60, 63, 68], [0, 0, 0, 0, 72, 0, 0, 0]),
            (41, [56, 60, 65, 68], [0, 0, 0, 0, 75, 0, 72, 0]),
            (43, [55, 59, 62, 65], [0, 0, 71, 0, 0, 0, 0, 0]),
            (32, [56, 60, 63, 67], [0, 0, 0, 0, 79, 0, 75, 0]),
            (43, [55, 60, 62, 67], [0, 0, 74, 0, 0, 0, 0, 0]),
        ],
        beat: 0.0,
        bright: 0.15,
    },
    // Afterwards, in F: slow and with room.
    Piece {
        bar: 4.8,
        bars: &[
            (41, [57, 60, 64, 67], [72, 0, 0, 0, 76, 0, 0, 0]),
            (38, [57, 60, 65, 69], [0, 0, 77, 0, 0, 0, 74, 0]),
            (46, [58, 62, 65, 69], [0, 0, 0, 0, 74, 0, 72, 0]),
            (36, [55, 60, 64, 67], [0, 0, 67, 0, 0, 0, 0, 0]),
            (45, [57, 60, 64, 67], [72, 0, 0, 0, 76, 0, 79, 0]),
            (36, [55, 58, 62, 64], [0, 0, 74, 0, 72, 0, 0, 0]),
        ],
        beat: 0.0,
        bright: 0.3,
    },
];

/// How long a piece lasts before it begins again.
pub fn seconds(piece: usize) -> f32 {
    PIECES[piece].bar * PIECES[piece].bars.len() as f32
}

fn hz(key: u8) -> f32 {
    440.0 * 2f32.powf((key as f32 - 69.0) / 12.0)
}

/// Adds a tone with its overtones; what lasts longer than the piece goes on at its beginning. `shape` is the strength at a moment.
fn tone(out: &mut [f32], at: f32, long: f32, hz: f32, overtones: &[(f32, f32)], shape: impl Fn(f32) -> f32) {
    let (start, length) = ((at * R) as usize, (long * R) as usize);
    for &(times, share) in overtones {
        let step = hz * times * TAU / R;
        // Turning a pointer is cheaper than a sine for each sample.
        let (turn_s, turn_c) = step.sin_cos();
        let (mut s, mut c) = (0.0f32, 1.0f32);
        let mut loud = 0.0;
        // The strength changes slowly: a new one every millisecond, and a straight line between.
        for block in 0..length / BLOCK {
            let (from, goal) = (loud, share * shape(((block + 1) * BLOCK) as f32 / R));
            for k in 0..BLOCK {
                let i = (start + block * BLOCK + k) % out.len();
                loud += (goal - from) / BLOCK as f32;
                out[i] += s * loud;
                (s, c) = (s * turn_c + c * turn_s, c * turn_c - s * turn_s);
            }
        }
    }
}

fn play(piece: usize) -> Vec<f32> {
    let p = &PIECES[piece];
    let mut wave = vec![0.0; (seconds(piece) * R) as usize];
    let eighth = p.bar / 8.0;
    for (b, (low, chord, tune)) in p.bars.iter().enumerate() {
        let at = b as f32 * p.bar;
        // Each chord swells before the last one is gone.
        let long = p.bar * 1.5;
        let swell = |t: f32| (t / (p.bar * 0.45)).min(1.0) * ((long - t) / (p.bar * 0.5)).min(1.0);
        for (i, key) in chord.iter().enumerate() {
            // Two voices a little apart make it wide.
            for off in [0.9985, 1.0017] {
                let parts = [(1.0, 0.05), (2.0, 0.02 * p.bright), (3.0, 0.012 * p.bright)];
                tone(&mut wave, at, long, hz(*key) * off, &parts, |t| swell(t) * (1.0 - 0.1 * i as f32));
            }
        }
        if p.beat > 0.0 {
            for k in 0..8 {
                let strong = if k % 4 == 0 { 1.0 } else { 0.55 };
                let hit = |t: f32| (t / 0.01).min(1.0) * (-t * 5.0).exp() * strong * p.beat;
                tone(&mut wave, at + k as f32 * eighth, 0.9, hz(*low), &[(1.0, 0.16), (2.0, 0.05)], hit);
            }
        }
        tone(&mut wave, at, long, hz(*low), &[(1.0, 0.1), (2.0, 0.03)], swell);
        for (k, key) in tune.iter().enumerate().filter(|(_, key)| **key > 0) {
            let ring = |t: f32| (t / 0.006).min(1.0) * (-t * 1.7).exp() * ((3.0 - t) / 0.3).min(1.0);
            tone(&mut wave, at + k as f32 * eighth, 3.0, hz(*key), &[(1.0, 0.13), (2.0, 0.035), (3.01, 0.018)], ring);
        }
    }
    let peak = wave.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    wave.iter_mut().for_each(|x| *x *= 0.8 / peak);
    wave
}

pub fn dawn() -> Vec<f32> {
    play(0)
}
pub fn work() -> Vec<f32> {
    play(1)
}
pub fn low() -> Vec<f32> {
    play(2)
}
pub fn end() -> Vec<f32> {
    play(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_goes_round_without_a_seam_and_is_never_silent() {
        for (i, name) in NAMES.iter().enumerate() {
            assert!(crate::table::sound(name).is_some_and(|s| s.looped && s.name == *name), "{name}");
            assert!((15.0..50.0).contains(&seconds(i)), "{name}: {} s", seconds(i));
        }
        let wave = low();
        assert!((wave[0] - wave[wave.len() - 1]).abs() < 0.08);
        let loud = |part: &[f32]| (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).sqrt();
        assert!(wave.chunks(RATE as usize).all(|s| loud(s) > 0.02));
    }
}
