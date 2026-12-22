//! Sounds made from sums instead of recordings, all seeded, so they are the same in every run. Sirens, whistles, fire and blast
//! follow the Unity version's recipes.

use std::f32::consts::TAU;

pub const RATE: u32 = 24_000;
const R: f32 = RATE as f32;

/// Small seeded chance (SplitMix64, as `oc_contract::Dice`, which the plain rules do not see).
#[derive(Clone, Copy, Debug)]
pub struct Chance(pub u64);
impl Chance {
    pub fn roll(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 32) as u32
    }
    /// From 0 up to, but not including, 1.
    pub fn unit(&mut self) -> f32 {
        (self.roll() >> 8) as f32 / (1u32 << 24) as f32
    }
    fn noise(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

fn make(seconds: f32, mut at: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..(seconds * R) as usize).map(|i| at(i as f32 / R).clamp(-1.0, 1.0)).collect()
}

fn sine(hz: f32, t: f32) -> f32 {
    (TAU * (hz * t).fract()).sin()
}

/// Up in `rise` seconds, down over the last `fall`.
fn envelope(t: f32, length: f32, rise: f32, fall: f32) -> f32 {
    (t / rise).min((length - t) / fall).clamp(0.0, 1.0)
}

/// Joins the end of a loop to its start: the last `fade` seconds are laid over the first ones.
fn seam(mut wave: Vec<f32>, fade: f32) -> Vec<f32> {
    let n = (fade * R) as usize;
    let keep = wave.len() - n;
    for i in 0..n {
        let w = i as f32 / n as f32;
        // Equal power: the two ends are unrelated noise.
        wave[i] = wave[i] * w.sqrt() + wave[keep + i] * (1.0 - w).sqrt();
    }
    wave.truncate(keep);
    wave
}

/// One second at 640 and 1280 Hz, whole cycles; the sweep is done by the pitch.
pub fn siren() -> Vec<f32> {
    make(1.0, |t| (sine(640.0, t) + 0.32 * sine(1280.0, t)) * 0.42)
}

/// Two short beeps with a little hiss: a police radio.
pub fn scanner() -> Vec<f32> {
    let mut dice = Chance(5);
    make(0.22, |t| {
        let tone = if t < 0.07 {
            sine(1900.0, t)
        } else if t > 0.11 && t < 0.18 {
            sine(1450.0, t)
        } else {
            0.0
        };
        (tone * 0.5 + dice.noise() * 0.08) * envelope(t, 0.22, 0.005, 0.01)
    })
}

/// Two trilled blasts near 3 kHz.
pub fn whistle() -> Vec<f32> {
    make(0.62, |t| {
        let (local, length) = if t < 0.24 { (t, 0.2) } else { (t - 0.28, 0.32) };
        // The pea's flutter: 28 Hz, 160 Hz to each side.
        let phase = TAU * 2950.0 * t - 160.0 / 28.0 * (TAU * 28.0 * t).cos();
        (phase.sin() * 0.7 + (2.0 * phase).sin() * 0.12) * 0.38 * envelope(local, length, 0.012, 0.03)
    })
}

/// Low thumps eleven times a second over a turbine's whine and the wind.
pub fn rotor() -> Vec<f32> {
    let mut dice = Chance(58);
    let (mut low, mut wind) = (0.0, 0.0);
    let wave = make(2.1, |t| {
        let noise = dice.noise();
        low += (noise - low) * 0.02;
        wind += (noise - wind) * 0.12;
        let thump = (-(t * 11.0).fract() * 14.0).exp() * (sine(52.0, t) * 0.8 + low * 2.4);
        thump * 0.7 + wind * 0.18 + sine(1320.0, t) * 0.025
    });
    // A tenth of a second is not a whole beat, so cut at two seconds: 22 beats.
    wave[..2 * RATE as usize].to_vec()
}

/// A low roar with random crackles.
pub fn fire() -> Vec<f32> {
    let mut dice = Chance(42);
    let (mut low, mut roar) = (0.0, 0.0);
    let mut wave = make(3.1, |_| {
        low += (dice.noise() - low) * 0.03;
        roar += (low - roar) * 0.2;
        roar * 2.6
    });
    for _ in 0..105 {
        let at = (dice.unit() * wave.len() as f32) as usize;
        let length = 40 + (dice.unit() * 160.0) as usize;
        let loud = 0.15 + 0.45 * dice.unit();
        for k in 0..length.min(wave.len() - at) {
            wave[at + k] += dice.noise() * loud * (-(k as f32) / (length as f32 * 0.25)).exp();
        }
    }
    seam(wave, 0.1).into_iter().map(|s| (s * 0.8).clamp(-1.0, 1.0)).collect()
}

/// A thump under a crack, with a long rumbling tail.
pub fn blast() -> Vec<f32> {
    let mut dice = Chance(41);
    let (mut low, mut mid, mut rumble) = (0.0, 0.0, 0.0);
    make(2.6, |t| {
        let white = dice.noise();
        low += (white - low) * 0.02;
        mid += (white - mid) * 0.25;
        rumble += (low - rumble) * 0.08;
        let thump = sine(38.0 + 50.0 * (-t * 9.0).exp(), t) * (-t * 5.0).exp();
        let crack = mid * (-t * 14.0).exp() * (t * 900.0).min(1.0);
        let tail = rumble * 9.0 * (-t * 1.6).exp() * (t * 30.0).min(1.0);
        (thump * 0.9 + crack * 0.8 + tail * 0.7) * envelope(t, 2.6, 0.003, 0.05)
    })
}

/// Two detuned tones on and off, a car alarm; loops each second.
pub fn car_alarm() -> Vec<f32> {
    make(1.0, |t| {
        let on = envelope(t % 0.5, 0.3, 0.01, 0.02);
        (2.2 * (sine(420.0, t) + sine(520.0, t))).tanh() * 0.42 * on
    })
}

/// Two short blasts of an impatient driver.
pub fn honk() -> Vec<f32> {
    make(0.78, |t| {
        let (local, length) = if t < 0.3 { (t, 0.26) } else { (t - 0.36, 0.38) };
        ((3.0 * sine(415.0, t)).tanh() + (3.0 * sine(520.0, t)).tanh()) * 0.22 * envelope(local, length, 0.012, 0.02)
    })
}

/// The hiss between two stations.
pub fn radio_static() -> Vec<f32> {
    let mut dice = Chance(0x5eed);
    make(0.3, |t| dice.noise() * envelope(t, 0.3, 0.01, 0.05) * (-t / 0.12).exp())
}

/// Slow gusts of soft noise.
pub fn wind() -> Vec<f32> {
    let mut dice = Chance(77);
    let (mut a, mut b) = (0.0, 0.0);
    let wave = make(11.0, |t| {
        let gust = 0.6 + 0.25 * (TAU * t / 5.0).sin() + 0.15 * (TAU * t / 2.0 + 1.0).sin();
        a += (dice.noise() - a) * (0.03 + 0.05 * gust);
        b += (a - b) * 0.12;
        b * 2.6 * gust
    });
    seam(wave, 1.0)
}

/// Waves against a quay, one every five seconds.
pub fn water() -> Vec<f32> {
    let mut dice = Chance(78);
    let (mut a, mut b) = (0.0, 0.0);
    let wave = make(11.0, |t| {
        let swell = (0.5 + 0.5 * (TAU * t / 5.0).sin()).powi(2);
        let noise = dice.noise();
        a += (noise - a) * 0.05;
        b += (noise - b) * 0.35;
        a * 1.2 * (0.4 + swell) + (b - a) * 0.22 * swell
    });
    seam(wave, 1.0)
}

/// Tyres that slide: a squeal that wavers, with grit under it.
pub fn skid() -> Vec<f32> {
    let mut dice = Chance(31);
    let (mut phase, mut waver, mut grit) = (0.0f32, 0.0, 0.0);
    let wave = make(1.6, |_| {
        waver += (dice.noise() - waver) * 0.004;
        phase = (phase + (880.0 + 2600.0 * waver) / R).fract();
        grit += (dice.noise() - grit) * 0.4;
        ((TAU * phase).sin() + 0.45 * (2.0 * TAU * phase).sin() + 0.25 * (3.0 * TAU * phase).sin()) * 0.3 + grit * 0.22
    });
    seam(wave, 0.1)
}

/// Metal folding: a low thump and a burst that crackles as it dies.
pub fn crunch() -> Vec<f32> {
    let mut dice = Chance(19);
    let (mut body, mut bump) = (0.0, 1.0f32);
    make(0.7, |t| {
        if dice.unit() < 0.008 {
            bump = 0.3 + 0.7 * dice.unit();
        }
        body += (dice.noise() - body) * 0.3;
        let thump = sine(46.0 + 50.0 * (-t * 25.0).exp(), t) * (-t * 11.0).exp();
        (thump * 0.8 + body * 1.1 * bump * (-t * 7.5).exp()) * envelope(t, 0.7, 0.002, 0.05)
    })
}

/// A car door: the thud of the panel and the click of the lock.
pub fn door() -> Vec<f32> {
    let mut dice = Chance(23);
    let mut body = 0.0;
    make(0.3, |t| {
        body += (dice.noise() - body) * 0.12;
        let click = if t > 0.018 { sine(1700.0, t) * (-(t - 0.018) * 160.0).exp() * 0.22 } else { 0.0 };
        (sine(82.0, t) * (-t * 26.0).exp() * 0.75 + body * 1.4 * (-t * 34.0).exp() + click) * envelope(t, 0.3, 0.002, 0.03)
    })
}

/// A tyre that gives up: a bang and the air after it.
pub fn burst() -> Vec<f32> {
    let mut dice = Chance(47);
    let mut a = 0.0;
    make(0.6, |t| {
        let noise = dice.noise();
        a += (noise - a) * 0.3;
        (sine(110.0, t) * (-t * 40.0).exp() * 0.6 + a * (-t * 45.0).exp() + (noise - a) * 0.22 * (-t * 7.0).exp())
            * envelope(t, 0.6, 0.001, 0.1)
    })
}

/// A garage door that rolls up: its slats go by one after another.
pub fn shutter() -> Vec<f32> {
    let mut dice = Chance(53);
    let mut a = 0.0;
    make(1.5, |t| {
        a += (dice.noise() - a) * 0.25;
        let slat = (-(t * 17.0).fract() * 7.0).exp();
        (a * (0.25 + 0.9 * slat) + sine(96.0, t) * 0.12) * 0.7 * envelope(t, 1.5, 0.08, 0.15)
    })
}

/// A can of paint.
pub fn spray() -> Vec<f32> {
    let mut dice = Chance(59);
    let mut a = 0.0;
    make(0.9, |t| {
        let noise = dice.noise();
        a += (noise - a) * 0.4;
        (noise - a) * 0.4 * envelope(t, 0.9, 0.04, 0.12)
    })
}

pub fn whoosh() -> Vec<f32> {
    let mut dice = Chance(29);
    let (mut a, mut b) = (0.0, 0.0);
    make(0.24, |t| {
        let swell = (std::f32::consts::PI * t / 0.24).sin().powi(2);
        a += (dice.noise() - a) * (0.08 + 0.3 * swell);
        b += (a - b) * 0.05;
        (a - b) * 0.8 * swell
    })
}

pub fn splash() -> Vec<f32> {
    let mut dice = Chance(37);
    let (mut a, mut b) = (0.0, 0.0);
    make(0.8, |t| {
        a += (dice.noise() - a) * (0.15 + 0.4 * (-t * 5.0).exp());
        b += (a - b) * 0.06;
        (a - b) * 0.9 * (-t * 5.5).exp() * envelope(t, 0.8, 0.008, 0.1)
    })
}

/// A foot in a puddle, laid over the normal step.
pub fn wet_step() -> Vec<f32> {
    let mut dice = Chance(43);
    let mut a = 0.0;
    make(0.16, |t| {
        let noise = dice.noise();
        a += (noise - a) * 0.35;
        (noise - a) * 0.5 * (-t * 30.0).exp() * envelope(t, 0.16, 0.006, 0.03)
    })
}

/// Notes one after another, each dying away: `(start, hertz)`.
fn notes(length: f32, fade: f32, tune: &[(f32, f32)]) -> Vec<f32> {
    make(length, |t| {
        let sum: f32 = tune
            .iter()
            .filter(|(start, _)| t >= *start)
            .map(|(start, hz)| {
                let local = t - start;
                (sine(*hz, t) + 0.3 * sine(hz * 2.0, t)) * (-local * fade).exp() * (local / 0.004).min(1.0)
            })
            .sum();
        sum * 0.3 * envelope(t, length, 0.002, 0.02)
    })
}

pub fn click() -> Vec<f32> {
    notes(0.05, 70.0, &[(0.0, 1250.0)])
}
pub fn accept() -> Vec<f32> {
    notes(0.18, 22.0, &[(0.0, 880.0), (0.06, 1320.0)])
}
pub fn back() -> Vec<f32> {
    notes(0.18, 22.0, &[(0.0, 880.0), (0.06, 587.0)])
}
pub fn denied() -> Vec<f32> {
    notes(0.26, 14.0, &[(0.0, 196.0), (0.1, 165.0)])
}
pub fn cash() -> Vec<f32> {
    notes(0.45, 9.0, &[(0.0, 1568.0), (0.07, 2093.0), (0.14, 2637.0)])
}
pub fn chime() -> Vec<f32> {
    notes(0.7, 6.0, &[(0.0, 659.0), (0.12, 988.0)])
}
pub fn won() -> Vec<f32> {
    notes(1.6, 3.5, &[(0.0, 523.0), (0.14, 659.0), (0.28, 784.0), (0.42, 1047.0), (0.42, 659.0)])
}
pub fn lost() -> Vec<f32> {
    notes(1.6, 3.0, &[(0.0, 440.0), (0.25, 349.0), (0.5, 262.0), (0.5, 131.0)])
}
/// A weapon with nothing in it.
pub fn dry_fire() -> Vec<f32> {
    notes(0.06, 90.0, &[(0.0, 2100.0), (0.02, 900.0)])
}
/// Two rings of a phone.
pub fn phone() -> Vec<f32> {
    make(1.4, |t| {
        let on = envelope(t % 0.7, 0.4, 0.01, 0.03);
        let tone = if (t * 16.0).fract() < 0.5 { 1175.0 } else { 1397.0 };
        sine(tone, t) * 0.25 * on
    })
}

/// A station's four notes, then the wordless murmur of somebody reading `text`: a buzz through two vowel tones for each
/// letter that sounds, and a rest for each space and full stop. The words themselves are shown as a subtitle.
pub fn talk(text: &str, station: u32) -> Vec<f32> {
    let mut dice = Chance(station as u64);
    let scale = [392.0, 440.0, 523.0, 587.0, 659.0, 784.0];
    let mut tune = [(0.0, 0.0); 4];
    for (i, note) in tune.iter_mut().enumerate() {
        *note = (i as f32 * 0.16, scale[dice.roll() as usize % scale.len()]);
    }
    let mut wave = notes(1.3, 5.0, &tune);
    let voice = 95.0 + 110.0 * dice.unit();
    let count = text.chars().count().max(1) as f32;
    let mut phase = 0.0f32;
    for (i, letter) in text.chars().enumerate() {
        let letter = letter.to_ascii_lowercase();
        let (seconds, first, second) = match letter {
            'a' => (0.075, 750.0, 1250.0),
            'e' => (0.07, 530.0, 1850.0),
            'i' | 'y' => (0.065, 320.0, 2250.0),
            'o' => (0.08, 500.0, 950.0),
            'u' | 'w' => (0.075, 330.0, 850.0),
            'm' | 'n' | 'l' | 'r' => (0.045, 280.0, 1100.0),
            ',' => (0.13, 0.0, 0.0),
            '.' | '!' | '?' | ':' => (0.28, 0.0, 0.0),
            ' ' => (0.03, 0.0, 0.0),
            _ => (0.03, 0.0, 1.0),
        };
        // The voice falls through the line, with a little life in it.
        let pitch = voice * (1.12 - 0.2 * i as f32 / count + 0.1 * dice.unit());
        // Each harmonic's strength is the same for the whole letter.
        let mut strength = [0.0f32; 16];
        if first > 0.0 {
            for (h, s) in strength.iter_mut().enumerate() {
                let hz = pitch * (h + 1) as f32;
                *s = ((-((hz - first) / 170.0).powi(2)).exp() + 0.6 * (-((hz - second) / 260.0).powi(2)).exp() + 0.02)
                    / (1.0 + h as f32 * 0.25);
            }
        }
        for k in 0..(seconds * R) as usize {
            let t = k as f32 / R;
            phase = (phase + pitch / R).fract();
            let sound = if first > 0.0 {
                strength.iter().enumerate().map(|(h, s)| (TAU * (phase * (h + 1) as f32).fract()).sin() * s).sum::<f32>() * 0.42
            } else {
                dice.noise() * second * 0.07
            };
            wave.push((sound * envelope(t, seconds, 0.012, 0.018)).clamp(-1.0, 1.0));
        }
    }
    wave
}
