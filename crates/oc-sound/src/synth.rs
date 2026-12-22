//! Sounds made from sums instead of recordings, all seeded, so they are the same in every run. Sirens, whistles, fire and blast
//! follow the Unity version's recipes.

pub mod things;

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

/// Two trilled blasts near 3 kHz: a police whistle.
pub fn pea_whistle() -> Vec<f32> {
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
/// A clockwork cricket of tin: two quick trills and the spring's last tick.
pub fn tin_cricket() -> Vec<f32> {
    notes(
        0.62,
        34.0,
        &[(0.0, 3136.0), (0.045, 3322.0), (0.09, 3136.0), (0.135, 3322.0), (0.3, 3136.0), (0.345, 3322.0), (0.39, 3136.0), (0.47, 1568.0)],
    )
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

// ---- lasting sounds of engines, boats and water -------------------------------------------------------------------------

/// Noise between two one-pole filters: `fast` and `slow` are their shares for each sample.
fn band(seed: u64, fast: f32, slow: f32) -> impl FnMut() -> f32 {
    let mut dice = Chance(seed);
    let (mut a, mut b) = (0.0, 0.0);
    move || {
        a += (dice.noise() - a) * fast;
        b += (a - b) * slow;
        a - b
    }
}

/// A loop without a seam: `at` gets the time and a noise that closes on itself. Its tones must run whole cycles in `seconds`.
fn around(seconds: f32, noise: impl FnMut() -> f32, at: impl FnMut(f32, f32) -> f32) -> Vec<f32> {
    around_uncut(seconds, noise, at).into_iter().map(|s| s.clamp(-1.0, 1.0)).collect()
}
/// The same for what [`lift`] brings down afterwards.
fn around_uncut(seconds: f32, mut noise: impl FnMut() -> f32, mut at: impl FnMut(f32, f32) -> f32) -> Vec<f32> {
    const FADE: f32 = 0.25;
    let long = (0..((seconds + FADE) * R).round() as usize).map(|_| noise()).collect();
    seam(long, FADE).into_iter().enumerate().map(|(i, n)| at(i as f32 / R, n)).collect()
}

/// A tone with its overtones, each with its strength.
fn buzz(hz: f32, t: f32, strengths: &[f32]) -> f32 {
    strengths.iter().enumerate().map(|(i, s)| s * sine(hz * (i + 1) as f32, t)).sum()
}

/// Smooth beats from 0 to 1, `hz` a second; the higher `sharp`, the shorter.
fn pulse(hz: f32, t: f32, sharp: f32) -> f32 {
    (0.5 + 0.5 * (TAU * (hz * t).fract()).cos()).powf(sharp)
}

/// Something struck at time 0 that rings at `hz`.
fn ring(hz: f32, t: f32, fade: f32) -> f32 {
    if t < 0.0 { 0.0 } else { sine(hz, t) * (-t * fade).exp() }
}

/// Air that rises through water: each `(start, hertz)` is a bubble whose note slides up.
fn bubbles(t: f32, list: &[(f32, f32)]) -> f32 {
    let one = |&(start, hz): &(f32, f32)| {
        let local = t - start;
        if local < 0.0 { 0.0 } else { (TAU * hz * (local + 3.0 * local * local)).sin() * (-local * 22.0).exp() * (local * 300.0).min(1.0) }
    };
    list.iter().map(one).sum()
}

/// Wood or rope under strain, from time 0 for a third of a second.
fn creak(t: f32) -> f32 {
    if !(0.0..0.34).contains(&t) {
        return 0.0;
    }
    pulse(34.0, t + 0.6 * t * t, 5.0) * buzz(310.0, t, &[1.0, 0.6, 0.5]) * envelope(t, 0.34, 0.06, 0.12)
}

/// A two-stroke at the stern, half of it under water. Pitch 1 is about three quarters of full throttle.
pub fn outboard() -> Vec<f32> {
    around(1.0, band(101, 0.3, 0.03), |t, n| {
        let engine = buzz(72.0, t, &[0.5, 0.9, 0.7, 0.55, 0.6, 0.35, 0.3, 0.2, 0.15, 0.1]) * (0.8 + 0.2 * sine(36.0, t));
        (engine * 0.9).tanh() * 0.4 + n * (0.25 + 0.6 * pulse(36.0, t, 2.0))
    })
}

/// Higher and sharper, with the jet's hiss.
pub fn jetski() -> Vec<f32> {
    around(1.0, band(102, 0.6, 0.12), |t, n| {
        let engine = buzz(118.0, t, &[0.8, 0.7, 0.8, 0.5, 0.45, 0.4, 0.25, 0.2]) * (0.85 + 0.15 * sine(59.0, t));
        (engine * 0.9).tanh() * 0.36 + n * 0.32
    })
}

/// The big fan of an airboat: blades that tear the air over a car engine.
pub fn airboat() -> Vec<f32> {
    around(1.0, band(103, 0.25, 0.01), |t, n| {
        let blades = buzz(88.0, t, &[1.0, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3, 0.25]);
        let engine = buzz(44.0, t, &[0.5, 0.0, 0.6, 0.0, 0.4]);
        ((blades + engine) * 0.8).tanh() * 0.42 + n * (0.25 + 0.8 * pulse(88.0, t, 3.0))
    })
}

/// A light aeroplane's propeller and engine, 90 beats a second.
pub fn propeller() -> Vec<f32> {
    around(1.0, band(104, 0.2, 0.01), |t, n| {
        let blades = buzz(90.0, t, &[1.0, 0.7, 0.55, 0.4, 0.3, 0.2, 0.12]);
        let engine = buzz(45.0, t, &[0.35, 0.0, 0.3, 0.0, 0.2]);
        ((blades + engine) * 0.8).tanh() * 0.45 + n * (0.2 + 0.4 * pulse(90.0, t, 2.0))
    })
}

/// A big slow diesel: 25 knocks a second from four uneven cylinders, and the exhaust. For ships and heavy vehicles.
pub fn diesel() -> Vec<f32> {
    around(1.6, band(105, 0.15, 0.01), |t, n| {
        let beat = t * 25.0;
        let (local, strength) = (beat.fract() / 25.0, [1.0, 0.78, 0.92, 0.7][beat as usize % 4]);
        let knock = ring(75.0, local, 40.0) + 0.45 * ring(190.0, local, 75.0) + 0.2 * ring(870.0, local, 150.0);
        (knock * strength * 1.1 + 0.25 * sine(50.0, t) + 0.15 * sine(100.0, t)) * 0.47 + n * (0.12 + 0.47 * pulse(25.0, t, 2.0))
    })
}

/// Cloth in the wind, and a boom that creaks.
pub fn sail() -> Vec<f32> {
    around(4.0, band(106, 0.1, 0.01), |t, n| {
        let wind = 0.7 + 0.3 * sine(0.25, t) + 0.3 * pulse(1.25, t, 6.0) * pulse(9.0, t, 1.0);
        n * wind * 1.1 + (creak(t - 1.1) + 0.7 * creak(t - 2.9)) * 0.2
    })
}

/// A pull on the oars every 2.4 seconds: the rowlocks, the blades, the drops.
pub fn oars() -> Vec<f32> {
    around(2.4, band(107, 0.3, 0.06), |t, n| {
        let pull = envelope(t - 0.25, 0.8, 0.12, 0.6).powi(2);
        let drops = bubbles(t, &[(1.32, 900.0), (1.47, 1150.0), (1.6, 820.0), (1.81, 1020.0)]);
        n * (0.06 + 1.1 * pull) + (creak(t - 0.1) + 0.8 * creak(t - 1.15)) * 0.25 + drops * 0.12
    })
}

/// Water torn open by a hull or a float.
pub fn wash() -> Vec<f32> {
    around(2.0, band(108, 0.45, 0.05), |t, n| n * (0.8 + 0.15 * sine(1.5, t) + 0.12 * sine(3.5, t)))
}

/// Water round somebody who swims or treads water.
pub fn swim() -> Vec<f32> {
    around(3.0, band(109, 0.18, 0.03), |t, n| {
        let laps = 0.25 + pulse(1.0, t, 3.0) + 0.6 * pulse(1.0, t + 0.37, 6.0);
        n * laps * 0.9 + bubbles(t, &[(0.6, 420.0), (1.5, 520.0), (1.62, 610.0), (2.4, 380.0)]) * 0.08
    })
}

/// What is left of the world with the head under water: a dull pressure and bubbles.
pub fn underwater() -> Vec<f32> {
    let list =
        [(0.3, 260.0), (0.42, 340.0), (0.5, 300.0), (1.7, 210.0), (1.79, 280.0), (2.9, 330.0), (3.0, 240.0), (3.09, 390.0), (3.2, 290.0)];
    around(4.0, band(110, 0.02, 0.002), move |t, n| n * 3.0 * (0.85 + 0.15 * sine(0.5, t)) + bubbles(t, &list) * 0.2)
}

/// The same beat as [`rotor`], as it comes from far away: only the thumps.
pub fn rotor_far() -> Vec<f32> {
    around(2.0, band(111, 0.03, 0.005), |t, n| {
        // The thump is felt; the slap of the blades is what a city lets through.
        let slap = sine(264.0, t) + 0.8 * sine(352.0, t) + 0.6 * sine(440.0, t);
        pulse(11.0, t, 6.0) * (0.5 * sine(44.0, t) + 0.22 * sine(88.0, t) + 0.14 * slap + n * 1.6) + n * 0.4
    })
}

/// Steel tracks: links over the wheels, a squeal, and the ground under them.
pub fn tracks() -> Vec<f32> {
    around(1.0, band(112, 0.12, 0.01), |t, n| {
        let beat = t * 14.0;
        let (local, strength) = (beat.fract() / 14.0, 0.6 + 0.4 * ((beat as usize * 5) % 7) as f32 / 6.0);
        let link = ring(1240.0, local, 90.0) + 0.7 * ring(2130.0, local, 130.0) + 1.6 * ring(140.0, local, 60.0);
        link * strength * 0.3 + buzz(760.0, t, &[1.0, 0.4]) * pulse(2.0, t, 4.0) * 0.07 + n * (0.7 + 0.6 * pulse(14.0, t, 2.0))
    })
}

/// One rising howl a second.
fn howl(t: f32) -> f32 {
    let local = t.fract();
    // The note climbs from 380 to 760 Hz in 0.85 seconds.
    let phase = TAU * (380.0 * local + 0.5 * 380.0 / 0.85 * local * local);
    (2.5 * phase.sin()).tanh() * 0.42 * envelope(local, 0.86, 0.015, 0.04)
}
/// The alarm of a guarded place, for as long as it lasts.
pub fn klaxon() -> Vec<f32> {
    make(1.0, howl)
}
/// The same as one call of six seconds.
pub fn alarm() -> Vec<f32> {
    make(6.0, howl)
}

// ---- short ones ---------------------------------------------------------------------------------------------------------

/// Something heavy falls into the water.
pub fn plunge() -> Vec<f32> {
    let mut spray = band(121, 0.45, 0.04);
    let mut deep = band(122, 0.06, 0.004);
    make(1.8, |t| {
        let thump = sine(42.0 + 40.0 * (-t * 12.0).exp(), t) * (-t * 9.0).exp();
        let fall = envelope(t - 0.25, 1.3, 0.2, 1.1).powi(2);
        (thump * 0.5 + deep() * 1.7 * (-t * 5.0).exp() + spray() * (0.8 * (-t * 7.0).exp() + 0.35 * fall)) * envelope(t, 1.8, 0.006, 0.1)
    })
}

/// An arm through the water, or a leg.
pub fn stroke() -> Vec<f32> {
    let mut water = band(123, 0.3, 0.05);
    make(0.5, |t| {
        let swell = (std::f32::consts::PI * (t / 0.5).sqrt()).sin().max(0.0).powi(2);
        water() * 1.1 * swell + bubbles(t, &[(0.2, 540.0), (0.27, 700.0)]) * 0.12 * envelope(t, 0.5, 0.01, 0.1)
    })
}

/// Under the surface: the water closes over the ears.
pub fn dive() -> Vec<f32> {
    let mut deep = band(124, 0.07, 0.005);
    let list = [(0.12, 240.0), (0.2, 330.0), (0.27, 280.0), (0.36, 420.0), (0.47, 350.0), (0.6, 470.0), (0.74, 390.0)];
    make(1.2, |t| (deep() * 2.6 * (-t * 5.0).exp() + bubbles(t, &list) * 0.3) * envelope(t, 1.2, 0.02, 0.2))
}

/// The blood in the ears of somebody who holds their breath too long: two dull knocks.
pub fn heartbeat() -> Vec<f32> {
    let knock = |t: f32, hz: f32| {
        if t < 0.0 { 0.0 } else { sine(hz * (1.0 - 0.25 * t.min(0.2) / 0.2), t) * (-t * 20.0).exp() * (t * 120.0).min(1.0) }
    };
    make(0.5, |t| (knock(t, 62.0) * 0.9 + knock(t - 0.18, 52.0) * 0.65) * envelope(t, 0.5, 0.004, 0.08))
}

/// One drop.
pub fn drip() -> Vec<f32> {
    make(0.16, |t| bubbles(t, &[(0.0, 950.0), (0.05, 1300.0)]) * 0.5 * envelope(t, 0.16, 0.002, 0.03))
}

/// Air at last: breath drawn in through an open mouth. Only air, no voice.
pub fn gasp() -> Vec<f32> {
    let (mut mouth, mut chest) = (band(125, 0.5, 0.18), band(126, 0.2, 0.05));
    make(0.95, |t| {
        let (draw, out) = (envelope(t, 0.45, 0.3, 0.06), envelope(t - 0.52, 0.42, 0.05, 0.35));
        mouth() * 0.9 * draw * draw + chest() * 0.6 * out * out
    })
}

/// The reed of a stall warning; asked for every 0.45 seconds it does not break off.
pub fn stall() -> Vec<f32> {
    make(0.46, |t| (buzz(540.0, t, &[1.0, 0.7, 0.55, 0.4, 0.3]) * 1.2).tanh() * 0.4 * envelope(t, 0.46, 0.01, 0.015))
}

/// The crack and the body of a heavy machine gun.
pub fn heavy_crack() -> Vec<f32> {
    let mut air = band(127, 0.8, 0.12);
    make(0.16, |t| (air() * 1.1 * (-t * 55.0).exp() + ring(1900.0, t, 160.0) * 0.2) * envelope(t, 0.16, 0.0005, 0.03))
}
pub fn heavy_body() -> Vec<f32> {
    let mut low = band(128, 0.12, 0.008);
    make(0.5, |t| {
        let thump = sine(58.0 + 70.0 * (-t * 45.0).exp(), t) * (-t * 14.0).exp();
        (thump * 0.6 + low() * 1.6 * (-t * 16.0).exp()) * envelope(t, 0.5, 0.001, 0.08)
    })
}

/// The gun of a tracked vehicle: a hard bang, the barrel ringing, the echo rolling away.
pub fn cannon() -> Vec<f32> {
    let (mut air, mut low) = (band(129, 0.6, 0.06), band(130, 0.04, 0.003));
    make(2.6, |t| {
        let thump = sine(40.0 + 75.0 * (-t * 18.0).exp(), t) * (-t * 6.5).exp();
        let barrel = (ring(212.0, t, 7.0) + 0.6 * ring(347.0, t, 9.0)) * 0.12;
        let roll = low() * 2.4 * (-t * 1.7).exp() * (t * 12.0).min(1.0);
        (thump * 0.55 + air() * 0.8 * (-t * 22.0).exp() + barrel + roll) * envelope(t, 2.6, 0.001, 0.1)
    })
}

/// A smoke grenade: it lands, pops and blows off.
pub fn smoke() -> Vec<f32> {
    let mut air = band(131, 0.6, 0.12);
    make(5.0, |t| {
        let can = [0.0, 0.16, 0.27].map(|at| ring(1450.0, t - at, 60.0) + 0.6 * ring(2310.0, t - at, 80.0));
        let pop = ring(130.0, t - 0.5, 30.0) * 0.5;
        let blow = envelope(t - 0.5, 4.5, 0.03, 3.2);
        (can[0] + 0.5 * can[1] + 0.25 * can[2]) * 0.25 * (t * 800.0).min(1.0) + pop + air() * 0.42 * blow
    })
}

/// A safe gives in: the bolts, the handle, the thick door.
pub fn safe() -> Vec<f32> {
    let mut air = band(132, 0.1, 0.01);
    make(1.3, |t| {
        let bolt = |at: f32| ring(170.0, t - at, 28.0) * 0.6 + ring(980.0, t - at, 90.0) * 0.25 + ring(2300.0, t - at, 140.0) * 0.12;
        let door = ring(68.0, t - 0.85, 11.0) * 0.6 + if t > 0.85 { air() * 1.3 * (-(t - 0.85) * 16.0).exp() } else { 0.0 };
        (bolt(0.0) + 0.7 * bolt(0.13) + creak(t - 0.42) * 0.16 + door) * envelope(t, 1.3, 0.001, 0.1)
    })
}

/// The dial of a safe, three marks further.
pub fn safe_dial() -> Vec<f32> {
    notes(0.26, 130.0, &[(0.0, 1900.0), (0.08, 1750.0), (0.16, 1950.0)])
}

/// Somebody whistles through their lips to be noticed: up, then down.
pub fn whistle() -> Vec<f32> {
    let (mut phase, mut air) = (0.0f32, band(133, 0.7, 0.3));
    make(0.78, |t| {
        let (hz, loud) = if t < 0.32 {
            (1300.0 + 650.0 * (t / 0.32), envelope(t, 0.31, 0.03, 0.05))
        } else {
            (1950.0 - 520.0 * ((t - 0.38) / 0.4).max(0.0), envelope(t - 0.38, 0.4, 0.03, 0.12))
        };
        phase = (phase + (hz + 12.0 * sine(6.0, t)) / R).fract();
        ((TAU * phase).sin() + 0.08 * (2.0 * TAU * phase).sin() + air() * 0.12) * 0.42 * loud
    })
}

/// A foot on planks.
pub fn wood_step() -> Vec<f32> {
    let mut sole = band(134, 0.2, 0.02);
    make(0.2, |t| {
        (ring(128.0, t, 34.0) * 0.55 + ring(265.0, t, 55.0) * 0.2 + sole() * 1.2 * (-t * 60.0).exp()) * envelope(t, 0.2, 0.002, 0.03)
    })
}

/// A boat's hollow side against something.
pub fn hull() -> Vec<f32> {
    let mut rub = band(135, 0.2, 0.02);
    make(0.6, |t| {
        let side = ring(88.0, t, 12.0) * 0.6 + ring(203.0, t, 18.0) * 0.3 + ring(431.0, t, 30.0) * 0.12;
        (side + rub() * 1.3 * (-t * 20.0).exp()) * 0.8 * envelope(t, 0.6, 0.002, 0.08)
    })
}

/// The radio's news: a wire that ticks, then three notes.
pub fn jingle() -> Vec<f32> {
    notes(1.6, 5.0, &[(0.0, 784.0), (0.1, 784.0), (0.2, 784.0), (0.34, 1175.0), (0.54, 988.0), (0.74, 1319.0), (0.74, 659.0)])
}

/// The station's notes before somebody talks, in seconds.
const NOTES: f32 = 1.3;

/// How long a letter sounds, and the two tones of its vowel; the first is 0 for noise and rests.
fn letter(letter: char) -> (f32, f32, f32) {
    match letter.to_ascii_lowercase() {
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
    }
}

/// How long [`talk`] takes, in seconds.
pub fn talk_seconds(text: &str) -> f64 {
    let samples = |seconds: f32| (seconds * R) as usize;
    (samples(NOTES) + text.chars().map(|c| samples(letter(c).0)).sum::<usize>()) as f64 / RATE as f64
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
    let mut wave = notes(NOTES, 5.0, &tune);
    let voice = 95.0 + 110.0 * dice.unit();
    let count = text.chars().count().max(1) as f32;
    let mut phase = 0.0f32;
    for (i, c) in text.chars().enumerate() {
        let (seconds, first, second) = letter(c);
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

// ---- rooms, street life and divers --------------------------------------------------------------------------------------

/// Makes the loudest moment `peak`.
fn lift(mut wave: Vec<f32>, peak: f32) -> Vec<f32> {
    let now = wave.iter().fold(1e-6f32, |p, x| p.max(x.abs()));
    wave.iter_mut().for_each(|x| *x *= peak / now);
    wave
}

/// A room's tone lasts this long before it comes again.
const ROOM: f32 = 12.0;

/// A grill that sizzles now and then, a refrigerator, a few cups.
pub fn room_diner() -> Vec<f32> {
    let mut fat = band(141, 0.7, 0.25);
    let cups = [(1.3, 2350.0), (1.42, 2790.0), (4.9, 3120.0), (8.2, 2510.0), (8.31, 2940.0), (10.4, 2230.0)];
    let wave = around(ROOM, band(140, 0.08, 0.006), move |t, n| {
        let cooler = buzz(60.0, t, &[0.2, 0.5, 0.15, 0.25]) * 0.05 * (0.9 + 0.1 * sine(0.25, t));
        let grill = fat() * 0.1 * envelope(t - 3.0, 6.5, 1.0, 4.0).powi(2);
        let cup: f32 = cups.iter().map(|(at, hz)| ring(*hz, t - at, 20.0) + 0.4 * ring(hz * 1.51, t - at, 35.0)).sum();
        n * 0.5 + cooler + grill + cup * 0.05
    });
    lift(wave, 0.5)
}

/// Air from a vent, and a clock on the wall.
pub fn room_bank() -> Vec<f32> {
    let wave = around(ROOM, band(142, 0.1, 0.008), |t, n| {
        let local = t.fract();
        let tick = ring(if (t as i32) % 2 == 0 { 1900.0 } else { 1640.0 }, local, 170.0) + 0.6 * ring(620.0, local, 120.0);
        n * 0.7 + tick * (local * 900.0).min(1.0) * 0.12
    });
    lift(wave, 0.5)
}

/// Clippers for a while, then a pair of scissors.
pub fn room_barber() -> Vec<f32> {
    let mut blades = band(144, 0.85, 0.4);
    let snips = [7.6, 7.95, 8.32, 8.6, 9.4, 9.72, 10.1];
    let wave = around(ROOM, band(143, 0.09, 0.008), move |t, n| {
        let hand = envelope(t - 1.0, 4.8, 0.15, 0.2) * (0.75 + 0.25 * sine(0.75, t));
        let clippers = buzz(120.0, t, &[0.5, 0.45, 0.4, 0.3, 0.25, 0.2, 0.12]) * hand * 0.07;
        let edge = blades();
        let snip: f32 =
            snips.iter().filter(|at| t >= **at).map(|at| (-(t - at) * 70.0).exp() + 0.7 * (-(t - at - 0.07).abs() * 90.0).exp()).sum();
        n * 0.6 + clippers + edge * snip * 0.22
    });
    lift(wave, 0.5)
}

/// A tube of light that hums, a tap that drips, iron that ticks as it cools.
pub fn room_garage() -> Vec<f32> {
    let wave = around(ROOM, band(145, 0.04, 0.004), |t, n| {
        let tube = buzz(120.0, t, &[0.3, 0.5, 0.2, 0.35, 0.1, 0.22, 0.05, 0.12]) * 0.06;
        let drops = bubbles(t, &[(2.1, 1150.0), (6.4, 1080.0), (10.7, 1210.0)]) * 0.12;
        let iron = ring(1480.0, t - 4.3, 45.0) + 0.7 * ring(1390.0, t - 8.9, 45.0) + 0.5 * ring(2610.0, t - 8.9, 70.0);
        n * 0.7 + tube + drops + iron * 0.06
    });
    lift(wave, 0.5)
}

/// Coolers along the wall.
pub fn room_shop() -> Vec<f32> {
    let wave = around(ROOM, band(146, 0.12, 0.01), |t, n| {
        // Two compressors that are never quite together.
        let coolers = buzz(60.0, t, &[0.2, 0.6, 0.2, 0.35, 0.1, 0.15]) + 0.6 * buzz(59.5, t, &[0.1, 0.5, 0.1, 0.3]);
        n * 0.5 + coolers * 0.07
    });
    lift(wave, 0.5)
}

/// One person claps a few times, not in time with anybody.
pub fn clapping() -> Vec<f32> {
    let mut palms = band(147, 0.42, 0.14);
    let claps = [0.0, 0.27, 0.52, 0.8, 1.05, 1.36, 1.7];
    make(2.0, |t| {
        let palm = palms();
        let one = |(i, at): (usize, &f32)| {
            let local = t - at;
            let loud = 1.0 - 0.09 * i as f32;
            // The hollow of the hands under the smack.
            if local < 0.0 {
                0.0
            } else {
                loud * (palm * 1.6 * (-local * 75.0).exp() + ring(920.0, local, 110.0) * 0.18) * (local * 1500.0).min(1.0)
            }
        };
        claps.iter().enumerate().map(one).sum::<f32>() * envelope(t, 2.0, 0.001, 0.1)
    })
}

/// Three coins into the lining of a guitar case.
pub fn coins() -> Vec<f32> {
    let mut felt = band(148, 0.1, 0.01);
    let coins = [(0.0, 4150.0, 1.0), (0.09, 4720.0, 0.7), (0.24, 3880.0, 0.8), (0.29, 4720.0, 0.4)];
    make(0.7, |t| {
        let soft = felt();
        let one = |&(at, hz, loud): &(f32, f32, f32)| {
            let local: f32 = t - at;
            let metal = ring(hz, local, 26.0) + 0.7 * ring(hz * 1.43, local, 34.0) + 0.4 * ring(hz * 2.09, local, 48.0);
            if local < 0.0 { 0.0 } else { loud * (metal * 0.2 + soft * 1.2 * (-local * 60.0).exp()) * (local * 2000.0).min(1.0) }
        };
        coins.iter().map(one).sum::<f32>() * envelope(t, 0.7, 0.001, 0.1)
    })
}

/// Rain on the taut cloth of an umbrella.
pub fn patter() -> Vec<f32> {
    let mut dice = Chance(149);
    let (mut drop, mut cloth, mut slow) = (0.0f32, 0.0, 0.0);
    let drops = move || {
        if dice.unit() < 55.0 / R {
            drop = 0.3 + 0.7 * dice.unit();
        }
        drop *= 0.992;
        cloth += (dice.noise() * (drop + 0.03) - cloth) * 0.2;
        slow += (cloth - slow) * 0.05;
        cloth - slow
    };
    lift(around(4.0, drops, |_, n| n), 0.6)
}

/// Breath through a diver's valve: in with a hiss, a rest, out as a stream of bubbles past the ears.
pub fn breath_tank() -> Vec<f32> {
    let (mut valve, mut dice) = (band(151, 0.5, 0.16), Chance(150));
    // About fifteen bubbles a second, larger ones first.
    let list: Vec<(f32, f32)> =
        (0..28).map(|i| (2.15 + 0.066 * i as f32 + 0.04 * dice.unit(), 170.0 + 5.0 * i as f32 + 190.0 * dice.unit())).collect();
    let wave = around(4.8, band(152, 0.14, 0.02), move |t, n| {
        let (draw, out) = (envelope(t - 0.12, 1.45, 0.25, 0.3), envelope(t - 2.1, 1.95, 0.12, 0.9));
        let flutter = 0.55 + 0.45 * sine(17.5, t) * sine(5.0, t);
        valve() * draw * (0.9 + 0.1 * sine(30.0, t))
            + ring(480.0, t - 1.6, 90.0) * 0.12
            + n * 1.1 * out * flutter
            + bubbles(t, &list) * 0.22
    });
    lift(wave, 0.7)
}

/// Something small lifted off the sea floor: a dull clink, two soft notes, the bubbles after it.
pub fn treasure() -> Vec<f32> {
    let mut sand = band(153, 0.12, 0.02);
    make(1.1, |t| {
        let notes = ring(587.0, t - 0.05, 7.0) + 0.8 * ring(880.0, t - 0.19, 6.0) + 0.25 * ring(1760.0, t - 0.19, 12.0);
        let clink = ring(1310.0, t, 40.0) * (t * 800.0).min(1.0) * 0.12;
        let up = bubbles(t, &[(0.3, 330.0), (0.38, 420.0), (0.49, 380.0), (0.63, 510.0)]) * 0.14;
        (notes * 0.26 + clink + up + sand() * 0.8 * (-t * 14.0).exp()) * envelope(t, 1.1, 0.004, 0.2)
    })
}

// ---- music of places ----------------------------------------------------------------------------------------------------

/// The time since a note at `at` in a loop of `long` seconds, counted around its end, and a soft start for it.
fn since(t: f32, at: f32, long: f32) -> (f32, f32) {
    let local = (t - at).rem_euclid(long);
    (local, (local * 400.0).min(1.0))
}

/// A big drum whose note falls: `t` seconds after the stroke.
fn drum(t: f32) -> f32 {
    (TAU * (48.0 * t + 2.2 * (1.0 - (-28.0 * t).exp()))).sin() * (-t * 9.0).exp()
}

/// Music to dance to, as a room gives it out: eight beats at 120 a minute.
pub fn dance() -> Vec<f32> {
    const LONG: f32 = 4.0;
    const BASS: [f32; 8] = [55.0, 55.0, 65.41, 55.0, 43.65, 43.65, 49.0, 49.0];
    const CHORDS: [[f32; 3]; 2] = [[220.0, 261.63, 329.63], [174.61, 220.0, 261.63]];
    let wave = around(LONG, band(160, 0.95, 0.5), |t, n| {
        let beat = ((t * 2.0) as usize).min(7);
        let (on, _) = since(t, beat as f32 * 0.5, LONG);
        let kick = drum(on) * 0.8;
        // Everything else answers between the beats.
        let (off, soft) = since(on, 0.25, 0.5);
        let hat = n * (-off * 45.0).exp() * 0.22;
        // Before the half beat the last one still sounds.
        let from = if on < 0.25 { (beat + 7) % 8 } else { beat };
        let bass = buzz(BASS[from], off, &[0.5, 0.3, 0.12]) * (-off * 7.0).exp() * soft * 0.8;
        let chord: f32 = CHORDS[from / 4].iter().map(|hz| buzz(*hz, off, &[0.5, 0.25, 0.12]) * (-off * 11.0).exp()).sum();
        let clap = if beat % 2 == 1 { n * (-on * 24.0).exp() * 0.3 } else { 0.0 };
        kick + hat + bass + chord * soft * 0.2 + clap
    });
    lift(wave, 0.8)
}

/// A band on a stage: drums, a bass and strummed chords, eight beats at 100 a minute.
pub fn band_plays() -> Vec<f32> {
    const BEAT: f32 = 0.6;
    const LONG: f32 = 8.0 * BEAT;
    const ROOTS: [f32; 4] = [65.41, 49.0, 55.0, 43.65];
    const CHORDS: [[f32; 3]; 4] = [[261.63, 329.63, 392.0], [246.94, 293.66, 392.0], [261.63, 329.63, 440.0], [261.63, 349.23, 440.0]];
    // Half beats with a stroke over the strings, and how hard.
    const STRUMS: [(f32, f32); 6] = [(0.0, 1.0), (1.0, 0.55), (1.5, 0.7), (2.0, 0.9), (3.0, 0.6), (3.5, 0.75)];
    const TUNE: [(f32, f32); 7] = [(0.0, 659.26), (1.0, 587.33), (1.5, 523.25), (3.0, 587.33), (4.0, 523.25), (5.5, 440.0), (6.0, 523.25)];
    let wave = around(LONG, band(161, 0.9, 0.3), |t, n| {
        let mut sum = 0.0;
        for (bar, (root, chord)) in ROOTS.iter().zip(&CHORDS).enumerate() {
            let start = bar as f32 * 2.0 * BEAT;
            let (local, soft) = since(t, start, LONG);
            sum += drum(local) * 0.7 + buzz(*root, local, &[0.5, 0.35, 0.2]) * (-local * 3.2).exp() * soft * 0.5;
            let (snare, _) = since(t, start + BEAT, LONG);
            sum += (n * 0.45 + sine(190.0, snare) * 0.2) * (-snare * 18.0).exp() * (snare * 900.0).min(1.0);
            for (half, hard) in STRUMS {
                let (local, soft) = since(t, start + half * BEAT * 0.5, LONG);
                let strings: f32 = chord.iter().map(|hz| buzz(*hz, local, &[0.4, 0.3, 0.18, 0.1])).sum();
                sum += strings * (-local * 6.5).exp() * soft * hard * 0.16;
            }
        }
        for (beat, hz) in TUNE {
            let (local, soft) = since(t, beat * BEAT, LONG);
            sum += buzz(hz, local, &[0.5, 0.2, 0.15]) * (-local * 4.0).exp() * soft * 0.3;
        }
        sum
    });
    lift(wave, 0.8)
}
