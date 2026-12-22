//! A street musician's guitar: three calm pieces of our own, picked on six modelled nylon strings.

use crate::synth::{Chance, RATE};
use std::f32::consts::TAU;

const R: f32 = RATE as f32;
/// Frets from the low E string to the high one; -1 is not played.
type Chord = [i8; 6];
/// The open strings, as numbers of keys on a piano (69 is 440 Hz).
const STRINGS: [i32; 6] = [40, 45, 50, 55, 59, 64];

struct Piece {
    /// Seconds from one note to the next.
    step: f32,
    /// What the hand plucks in each step of a bar: the chord's (B)ass, its (A)lternate bass, or a string counted from the top.
    pick: &'static [u8],
    /// The chord of each bar and the tune over it: digits are frets on the top string, letters those of the second, from `a` for
    /// the open one. The last chord is struck once and rings.
    bars: &'static [(Chord, &'static [u8])],
}

const G: Chord = [3, 2, 0, 0, 0, 3];
const G_B: Chord = [-1, 2, 0, 0, 3, 3];
const GMAJ7: Chord = [3, -1, 0, 0, 0, 2];
const C: Chord = [-1, 3, 2, 0, 1, 0];
const CADD9: Chord = [-1, 3, 2, 0, 3, 0];
const D: Chord = [-1, -1, 0, 2, 3, 2];
const DSUS4: Chord = [-1, -1, 0, 2, 3, 3];
const DMAJ7: Chord = [-1, -1, 0, 2, 2, 2];
const DADD9: Chord = [-1, -1, 0, 2, 3, 0];
const DM: Chord = [-1, -1, 0, 2, 3, 1];
const EM7: Chord = [0, 2, 2, 0, 3, 0];
const E7: Chord = [0, 2, 0, 1, 0, 0];
const E7SUS4: Chord = [0, 2, 0, 2, 0, 0];
const FMAJ7: Chord = [-1, -1, 3, 2, 1, 0];
const FSM7: Chord = [2, -1, 2, 2, 2, 0];
const AM: Chord = [-1, 0, 2, 2, 1, 0];
const AM7: Chord = [-1, 0, 2, 0, 1, 0];
const A7: Chord = [-1, 0, 2, 0, 2, 0];
const A7SUS4: Chord = [-1, 0, 2, 0, 3, 0];
const BM7: Chord = [-1, 2, 0, 2, 0, 2];

const PIECES: [Piece; 3] = [
    // An unhurried morning in G.
    Piece {
        step: 0.33,
        pick: b"B324A323",
        bars: &[
            (G, b"3......."),
            (G_B, b"..2.0..."),
            (CADD9, b"0...d..."),
            (D, b"....2..."),
            (EM7, b"3...2.0."),
            (C, b"d.....b."),
            (AM7, b"..b.a.b."),
            (DSUS4, b"3...2..."),
            (EM7, b"3.5.7..."),
            (CADD9, b"5...3..."),
            (AM7, b"..0.3..."),
            (D, b"2.....0."),
            (G, b""),
        ],
    },
    // A slow waltz in A minor.
    Piece {
        step: 0.3,
        pick: b"B32123",
        bars: &[
            (AM, b"5..3.."),
            (FMAJ7, b"0....."),
            (C, b"3..0.."),
            (G_B, b"d....."),
            (AM, b"b..d.."),
            (DM, b"1..0.."),
            (E7SUS4, b"..d.a."),
            (E7, b"4....."),
            (FMAJ7, b"5..7.."),
            (C, b"8....."),
            (DM, b"5.3.1."),
            (AM, b"0....."),
            (FMAJ7, b"b..0.."),
            (E7, b"4..0.."),
            (AM, b"5..0.."),
            (AM, b""),
        ],
    },
    // Evening light in D.
    Piece {
        step: 0.3,
        pick: b"B231A323",
        bars: &[
            (DMAJ7, b"..2...0."),
            (GMAJ7, b"d......."),
            (DMAJ7, b"..2.5..."),
            (GMAJ7, b"7.5.2..."),
            (BM7, b"..5...2."),
            (EM7, b"3...0..."),
            (A7SUS4, b"d...0..."),
            (A7, b"c......."),
            (GMAJ7, b"..7...5."),
            (FSM7, b"2.....0."),
            (EM7, b"..0.3.2."),
            (A7SUS4, b"0......."),
            (DADD9, b""),
        ],
    },
];

pub const COUNT: usize = PIECES.len();
/// The names of the pieces in the table.
pub const NAMES: [&str; COUNT] = ["guitar_1", "guitar_2", "guitar_3"];
/// Before the first note, and for the last chord to die away.
const LEAD: f32 = 0.05;
const LAST: f32 = 4.5;

/// How long a piece lasts.
pub fn seconds(piece: usize) -> f32 {
    let p = &PIECES[piece];
    LEAD + ((p.bars.len() - 1) * p.pick.len()) as f32 * p.step + LAST
}

struct Note {
    string: usize,
    fret: i8,
    at: f32,
    /// 0 is a finger that leaves the string.
    loud: f32,
}

/// The hands: every touch of a string.
fn notes(piece: &Piece, dice: &mut Chance) -> Vec<Note> {
    let mut notes = vec![];
    let mut held: Chord = piece.bars[0].0;
    for (b, (chord, tune)) in piece.bars.iter().enumerate() {
        let start = LEAD + (b * piece.pick.len()) as f32 * piece.step;
        let changed = (0..6).filter(|s| held[*s] != chord[*s]);
        notes.extend(changed.map(|string| Note { string, fret: 0, at: start - 0.012, loud: 0.0 }));
        held = *chord;
        let sounding: Vec<usize> = (0..6).filter(|s| chord[*s] >= 0).collect();
        if tune.is_empty() {
            let strike = |(i, s): (usize, &usize)| Note { string: *s, fret: chord[*s], at: start + 0.035 * i as f32, loud: 0.7 };
            notes.extend(sounding.iter().enumerate().map(strike));
            break;
        }
        for (i, (pick, sung)) in piece.pick.iter().zip(*tune).enumerate() {
            // Nobody plays like a clock.
            let at = start + i as f32 * piece.step + (dice.unit() - 0.5) * 0.014;
            let sung = match sung {
                b'0'..=b'9' => Some((5, sung - b'0')),
                b'a'..=b'h' => Some((4, sung - b'a')),
                _ => None,
            };
            if let Some((string, fret)) = sung {
                held[string] = fret as i8;
                notes.push(Note { string, fret: fret as i8, at, loud: 1.0 });
            }
            let (string, loud) = match pick {
                b'B' => (sounding[0], 0.68),
                b'A' => (sounding[1], 0.58),
                n => (6 - (n - b'0') as usize, 0.46),
            };
            if held[string] >= 0 && sung.is_none_or(|(s, _)| s != string) {
                notes.push(Note { string, fret: held[string], at, loud: loud * (0.88 + 0.24 * dice.unit()) });
            }
        }
    }
    notes.sort_by(|a, b| a.at.total_cmp(&b.at));
    notes
}

/// Adds a string plucked with a fingertip (Karplus and Strong): a line as long as the wave, whose end runs back into its start and
/// loses a little on the way.
fn pluck(out: &mut [f32], hz: f32, loud: f32, dice: &mut Chance) {
    let period = R / hz;
    // The mean of two samples takes half a sample, and an all-pass the rest, so that the string is in tune.
    let n = (period - 0.6) as usize;
    let rest = period - 0.5 - n as f32;
    let tune = (1.0 - rest) / (1.0 + rest);
    let mut shape = |i: usize| {
        let side = if i * 5 < n { 0.8 } else { -0.2 };
        side + 0.08 * (dice.unit() * 2.0 - 1.0)
    };
    let mut line: Vec<f32> = (0..n).map(&mut shape).collect();
    for _ in 0..2 {
        let mut soft = line[n - 1];
        for x in &mut line {
            soft += (*x - soft) * 0.35;
            *x = soft;
        }
    }
    let keep = 10f32.powf(-3.0 * hz.sqrt() / (hz * 60.0));
    let (mut last, mut before, mut after) = (0.0, 0.0, 0.0);
    let length = out.len() as f32;
    for (k, sample) in out.iter_mut().enumerate() {
        let x = line[k % n];
        let mean = 0.5 * (x + last) * keep;
        last = x;
        after = tune * (mean - after) + before;
        before = mean;
        line[k % n] = after;
        // The finger leaves within 3 ms, and stops the string within 12.
        *sample += x * loud * (k as f32 / (0.003 * R)).min(1.0) * ((length - k as f32) / (0.012 * R)).min(1.0);
    }
}

/// The air and the top of the guitar's body sing along.
fn body(wave: &mut [f32]) {
    let mut parts = [(108.0, 0.9), (212.0, 0.6), (430.0, 0.25)].map(|(hz, share)| {
        let turn = TAU * hz / R;
        let alpha = turn.sin() / 10.0;
        (share, alpha / (1.0 + alpha), -2.0 * turn.cos() / (1.0 + alpha), (1.0 - alpha) / (1.0 + alpha), [0.0f32; 4])
    });
    for sample in wave {
        let x = *sample;
        for (share, b, a1, a2, past) in &mut parts {
            let y = *b * (x - past[1]) - *a1 * past[2] - *a2 * past[3];
            *past = [x, past[0], y, past[2]];
            *sample += *share * y;
        }
    }
}

fn play(index: usize) -> Vec<f32> {
    let piece = &PIECES[index];
    let mut dice = Chance(200 + index as u64);
    let notes = notes(piece, &mut dice);
    let length = (seconds(index) * R) as usize;
    let mut wave = vec![0.0; length];
    for (i, note) in notes.iter().enumerate().filter(|(_, n)| n.loud > 0.0) {
        // A string sounds until it is touched again.
        let end = notes[i + 1..].iter().find(|n| n.string == note.string).map_or(length, |n| (n.at * R) as usize);
        let hz = 440.0 * 2f32.powf((STRINGS[note.string] + note.fret as i32 - 69) as f32 / 12.0);
        pluck(&mut wave[(note.at * R) as usize..end], hz, note.loud, &mut dice);
    }
    body(&mut wave);
    let peak = wave.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    for (i, x) in wave.iter_mut().enumerate() {
        *x *= 0.8 / peak * ((length - i) as f32 / (1.5 * R)).min(1.0);
    }
    wave
}

pub fn first() -> Vec<f32> {
    play(0)
}
pub fn second() -> Vec<f32> {
    play(1)
}
pub fn third() -> Vec<f32> {
    play(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strings_are_in_tune_and_every_piece_fits_its_bars() {
        for hz in [82.4, 196.0, 329.6, 523.3] {
            let mut wave = vec![0.0; RATE as usize * 2];
            pluck(&mut wave, hz, 1.0, &mut Chance(1));
            let strength = |cents: i32| {
                let turn = TAU as f64 * hz as f64 * 2f64.powf(cents as f64 / 1200.0) / R as f64;
                let sum = wave.iter().enumerate().fold((0.0, 0.0), |(a, b), (i, x)| {
                    let (s, c) = (turn * i as f64).sin_cos();
                    (a + *x as f64 * s, b + *x as f64 * c)
                });
                sum.0.hypot(sum.1)
            };
            let best = (-6..=6).map(|c| c * 3).max_by(|a, b| strength(*a).total_cmp(&strength(*b))).unwrap();
            assert!(best.abs() <= 3, "{hz} Hz is {best} cents off");
        }
        for (i, piece) in PIECES.iter().enumerate() {
            let (last, others) = piece.bars.split_last().unwrap();
            assert!(last.1.is_empty() && others.iter().all(|(_, tune)| tune.len() == piece.pick.len()), "piece {i}");
            assert!((25.0..40.0).contains(&seconds(i)), "piece {i} lasts {} s", seconds(i));
        }
    }
}
