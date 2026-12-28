//! The sounds of single things: special weapons, the rescue services, the camera, a meal, games, fireworks and public transport.
//! Every recipe is our own and seeded; nothing is recorded.

use super::{around_uncut as around, *};

/// As that of `synth`, but nothing is cut off at 1: struck metal is a sum of loud tones, and [`lift`] brings its loudest moment down.
fn make(seconds: f32, mut at: impl FnMut(f32) -> f32) -> Vec<f32> {
    (0..(seconds * R) as usize).map(|i| at(i as f32 / R)).collect()
}

/// Things struck one after another: each `(start, strength)` calls `one` with the seconds since then.
fn struck(t: f32, list: &[(f32, f32)], one: impl Fn(f32) -> f32) -> f32 {
    list.iter().filter(|(at, _)| t >= *at).map(|(at, loud)| loud * one(t - at)).sum()
}

// ---- weapons ------------------------------------------------------------------------------------------------------------

/// A shot through a silencer: a cough of gas.
pub fn silenced() -> Vec<f32> {
    let (mut puff, mut hiss) = (band(201, 0.35, 0.04), band(202, 0.6, 0.2));
    let wave = make(0.24, |t| {
        let thump = sine(90.0 + 70.0 * (-t * 40.0).exp(), t) * (-t * 38.0).exp();
        (puff() * 1.4 * (-t * 45.0).exp() + thump * 0.45 + hiss() * 0.4 * (-t * 17.0).exp()) * envelope(t, 0.24, 0.0015, 0.05)
    });
    lift(wave, 0.75)
}

/// Current that jumps between two wires, about sixty times a second.
pub fn stun() -> Vec<f32> {
    let mut air = band(203, 0.9, 0.3);
    let wave = make(0.6, |t| {
        let beat = (t * 62.0).fract() / 62.0;
        let snap = (-beat * 700.0).exp();
        (air() * 1.3 * snap + sine(2350.0, t) * 0.2 * snap) * (0.7 + 0.3 * sine(9.0, t)) * envelope(t, 0.6, 0.002, 0.12)
    });
    lift(wave, 0.7)
}

/// A hollow pop, and the flare hisses away.
pub fn flare_shot() -> Vec<f32> {
    let (mut air, mut hiss) = (band(204, 0.4, 0.05), band(205, 0.75, 0.3));
    let wave = make(0.9, |t| {
        let tube = ring(205.0, t, 24.0) * 0.7 + ring(410.0, t, 36.0) * 0.25;
        (tube + air() * 1.2 * (-t * 40.0).exp() + hiss() * 0.55 * (-t * 4.5).exp()) * envelope(t, 0.9, 0.0015, 0.2)
    });
    lift(wave, 0.95)
}

/// A flare that burns: a bright, uneven hiss.
pub fn flare() -> Vec<f32> {
    let wave = around(3.0, band(206, 0.75, 0.25), |t, n| n * (0.72 + 0.16 * sine(17.0, t) * sine(5.0, t) + 0.12 * sine(29.0, t)));
    lift(wave, 0.6)
}

/// The fuse of a grenade: one double tick.
pub fn fuse() -> Vec<f32> {
    let wave = make(0.09, |t| {
        let tick = |local: f32| ring(3100.0, local, 180.0) + 0.6 * ring(5200.0, local, 260.0);
        struck(t, &[(0.0, 1.0), (0.035, 0.6)], tick) * envelope(t, 0.09, 0.0004, 0.02)
    });
    lift(wave, 0.8)
}

// ---- rescue -------------------------------------------------------------------------------------------------------------

/// Water under pressure out of a nozzle.
pub fn hose() -> Vec<f32> {
    let wave = around(3.0, band(207, 0.55, 0.012), |t, n| n * (0.85 + 0.09 * sine(11.0, t) * sine(3.0, t) + 0.06 * sine(23.0, t)));
    lift(wave, 0.7)
}

/// The coupling of a hose, or a chain: brass on steel, twice.
pub fn clang() -> Vec<f32> {
    let mut air = band(208, 0.6, 0.1);
    let wave = make(0.7, |t| {
        let metal =
            |s: f32| 0.6 * ring(620.0, s, 16.0) + 0.8 * ring(1483.0, s, 22.0) + 0.5 * ring(2217.0, s, 30.0) + 0.3 * ring(3391.0, s, 44.0);
        let hits = [(0.0, 1.0), (0.13, 0.55), (0.19, 0.3)];
        let noise = air();
        (struck(t, &hits, metal) + struck(t, &hits, |s| (-s * 120.0).exp()) * noise * 0.8) * envelope(t, 0.7, 0.001, 0.1)
    });
    lift(wave, 0.95)
}

/// A winch that takes in its cable: the motor under load and the pawl over its teeth.
pub fn winch() -> Vec<f32> {
    let mut air = band(209, 0.25, 0.03);
    let wave = make(4.2, |t| {
        let motor = buzz(96.0, t, &[0.5, 0.35, 0.45, 0.2, 0.25, 0.12]) * (0.85 + 0.15 * sine(4.0, t));
        let tooth = (t * 8.0).fract() / 8.0;
        let pawl = ring(1650.0, tooth, 130.0) + 0.7 * ring(740.0, tooth, 90.0);
        (motor * 0.5 + pawl * 0.5 + air() * 0.5) * envelope(t, 4.2, 0.18, 0.35)
    });
    lift(wave, 0.69)
}

/// A bag of bandages: the zip, then a strip of tape.
pub fn medkit() -> Vec<f32> {
    let (mut zip, mut tape) = (band(210, 0.8, 0.35), band(211, 0.6, 0.15));
    let wave = make(0.95, |t| {
        let teeth = pulse(95.0 + 60.0 * t, t, 3.0);
        let rip = 0.4 + 0.6 * pulse(140.0, t, 2.0);
        zip() * teeth * envelope(t, 0.4, 0.05, 0.08) + tape() * 0.8 * rip * envelope(t - 0.55, 0.3, 0.02, 0.12)
    });
    lift(wave, 0.6)
}

/// Something small is taken up: cloth, and a tap when it goes into the bag.
pub fn pickup() -> Vec<f32> {
    const TAP: [(f32, f32); 1] = [(0.17, 1.0)];
    let (mut cloth, mut air) = (band(212, 0.4, 0.1), band(213, 0.3, 0.05));
    let wave = make(0.34, |t| {
        let bag = struck(t, &TAP, |s| ring(265.0, s, 55.0) + 0.5 * ring(540.0, s, 80.0));
        let tap = air() * struck(t, &TAP, |s| (-s * 90.0).exp());
        (cloth() * 0.7 * envelope(t, 0.2, 0.05, 0.1) + bag + tap) * envelope(t, 0.34, 0.001, 0.05)
    });
    lift(wave, 0.7)
}

/// Handcuffs: the teeth run through, and it locks.
pub fn cuffs() -> Vec<f32> {
    const TEETH: [(f32, f32); 10] = [
        (0.0, 0.4),
        (0.045, 0.45),
        (0.085, 0.5),
        (0.12, 0.5),
        (0.152, 0.55),
        (0.182, 0.55),
        (0.21, 0.6),
        (0.236, 0.6),
        (0.26, 0.65),
        (0.4, 1.0),
    ];
    let mut air = band(214, 0.7, 0.2);
    let wave = make(0.62, |t| {
        let tooth = |s: f32| ring(2650.0, s, 130.0) + 0.6 * ring(4100.0, s, 190.0) + 0.4 * ring(1240.0, s, 90.0);
        (struck(t, &TEETH, tooth) + air() * 0.6 * struck(t, &TEETH, |s| (-s * 260.0).exp())) * envelope(t, 0.62, 0.0006, 0.08)
    });
    lift(wave, 0.8)
}

/// An ambulance: a high and a low note in turn, 0.6 seconds each.
pub fn siren_hospital() -> Vec<f32> {
    let wave = make(1.2, |t| {
        let hz = if t < 0.6 { 960.0 } else { 720.0 };
        (1.6 * buzz(hz, t, &[1.0, 0.35, 0.3])).tanh()
    });
    lift(wave, 0.55)
}

/// A fire engine: a rough, low note of one second. The wail is done by the pitch.
pub fn siren_fire() -> Vec<f32> {
    let wave = make(1.0, |t| (1.8 * buzz(430.0, t, &[1.0, 0.55, 0.4, 0.2])).tanh() * (0.86 + 0.14 * sine(43.0, t)));
    lift(wave, 0.58)
}

/// A tow truck at work or on its way has no siren, only a beeper.
pub fn beeper() -> Vec<f32> {
    let wave = make(1.0, |t| buzz(1150.0, t, &[1.0, 0.0, 0.25]) * envelope(t, 0.42, 0.008, 0.02));
    lift(wave, 0.5)
}

// ---- the camera, a meal and small things in the hand --------------------------------------------------------------------

/// The mirror up, the curtain, the mirror down.
pub fn camera_shutter() -> Vec<f32> {
    let mut air = band(212, 0.7, 0.2);
    let wave = make(0.2, |t| {
        let noise = air();
        let click = |s: f32| (-s * 260.0).exp() * noise * 1.6 + ring(1850.0, s, 170.0) * 0.35;
        struck(t, &[(0.0, 0.8), (0.018, 0.5), (0.085, 1.0)], click) * envelope(t, 0.2, 0.0005, 0.05)
    });
    lift(wave, 0.87)
}

/// Paper and cloth: a parcel, a wallet or a bag that is picked up.
pub fn rustle() -> Vec<f32> {
    let mut dice = Chance(213);
    let (mut fold, mut a, mut b) = (0.0f32, 0.0, 0.0);
    let wave = make(0.55, |t| {
        if dice.unit() < 85.0 / R {
            fold = 0.35 + 0.65 * dice.unit();
        }
        fold *= 0.996;
        a += (dice.noise() * (fold + 0.05) - a) * 0.55;
        b += (a - b) * 0.12;
        (a - b) * envelope(t, 0.55, 0.03, 0.2)
    });
    lift(wave, 0.55)
}

/// A fork on a plate now and then, and a cup that is put down.
pub fn meal() -> Vec<f32> {
    let china = |s: f32| ring(2640.0, s, 30.0) + 0.6 * ring(4130.0, s, 42.0) + 0.3 * ring(5870.0, s, 60.0);
    let cup = |s: f32| ring(1180.0, s, 45.0) + 0.9 * ring(210.0, s, 60.0);
    let forks = [(0.5, 0.5), (0.68, 0.3), (1.1, 0.7), (3.4, 0.6), (3.55, 0.35), (4.6, 0.45), (7.3, 0.55), (7.42, 0.3)];
    let wave = make(9.0, |t| (struck(t, &forks, china) * 0.6 + struck(t, &[(6.1, 0.9)], cup)) * envelope(t, 9.0, 0.01, 0.2));
    lift(wave, 0.75)
}

// ---- games --------------------------------------------------------------------------------------------------------------

/// A rod that whips and a line that runs off the reel.
pub fn cast() -> Vec<f32> {
    let (mut whip, mut line) = (band(214, 0.35, 0.06), band(215, 0.8, 0.35));
    let wave = make(1.0, |t| {
        let swing = envelope(t, 0.24, 0.13, 0.1).powi(2);
        let runs = envelope(t - 0.16, 0.8, 0.05, 0.65);
        whip() * 1.5 * swing + line() * runs * (0.45 + 0.35 * pulse(74.0 - 30.0 * t, t, 2.0))
    });
    lift(wave, 0.6)
}

/// A float that is pulled under, or a bait that lands.
pub fn plop() -> Vec<f32> {
    let mut spray = band(216, 0.3, 0.05);
    let wave = make(0.42, |t| {
        let deep = bubbles(t, &[(0.0, 260.0), (0.06, 390.0), (0.15, 520.0), (0.21, 610.0)]);
        (deep * 0.8 + spray() * 0.7 * (-t * 22.0).exp()) * envelope(t, 0.42, 0.002, 0.08)
    });
    lift(wave, 0.65)
}

/// One tooth of a fishing reel.
pub fn reel() -> Vec<f32> {
    let wave = make(0.07, |t| {
        let tooth = |s: f32| ring(2250.0, s, 190.0) + 0.5 * ring(3700.0, s, 240.0);
        struck(t, &[(0.0, 1.0), (0.028, 0.45)], tooth) * envelope(t, 0.07, 0.0004, 0.015)
    });
    lift(wave, 0.6)
}

/// A basketball on the ground: the skin, the air inside and the slap.
pub fn ball() -> Vec<f32> {
    let mut slap = band(217, 0.4, 0.06);
    let wave = make(0.32, |t| {
        let body = sine(92.0 + 40.0 * (-t * 60.0).exp(), t) * (-t * 26.0).exp();
        let air = ring(247.0, t, 34.0) * 0.4 + ring(655.0, t, 48.0) * 0.18;
        (body * 0.8 + air + slap() * 0.7 * (-t * 95.0).exp()) * envelope(t, 0.32, 0.001, 0.05)
    });
    lift(wave, 0.95)
}

/// The iron ring of a basket.
pub fn rim() -> Vec<f32> {
    let wave = make(0.8, |t| {
        let iron = 0.8 * ring(412.0, t, 9.0) + 0.6 * ring(1037.0, t, 13.0) + 0.45 * ring(1691.0, t, 19.0) + 0.2 * ring(2843.0, t, 28.0);
        (iron * (0.8 + 0.2 * sine(23.0, t)) + ring(130.0, t, 40.0) * 0.5) * envelope(t, 0.8, 0.001, 0.15)
    });
    lift(wave, 0.95)
}

/// A ball through the net.
pub fn net() -> Vec<f32> {
    let mut cord = band(218, 0.55, 0.12);
    let wave = make(0.4, |t| cord() * (0.6 + 0.4 * pulse(38.0, t, 2.0)) * envelope(t, 0.4, 0.05, 0.28).powi(2));
    lift(wave, 0.55)
}

/// A putter against a golf ball.
pub fn putt() -> Vec<f32> {
    let wave =
        make(0.1, |t| (ring(1720.0, t, 75.0) + 0.5 * ring(2960.0, t, 110.0) + 0.6 * ring(330.0, t, 90.0)) * envelope(t, 0.1, 0.0006, 0.02));
    lift(wave, 0.95)
}

/// A golf ball that falls into the cup and comes to rest.
pub fn cup() -> Vec<f32> {
    let wave = make(0.7, |t| {
        let knock = |s: f32| ring(540.0, s, 42.0) + 0.6 * ring(1310.0, s, 70.0);
        struck(t, &[(0.0, 1.0), (0.11, 0.7), (0.2, 0.5), (0.27, 0.35), (0.32, 0.25), (0.36, 0.15)], knock) * envelope(t, 0.7, 0.0008, 0.1)
    });
    lift(wave, 0.92)
}

/// An air rifle: a puff and its spring.
pub fn air_rifle() -> Vec<f32> {
    let mut puff = band(219, 0.6, 0.1);
    let wave = make(0.26, |t| {
        let spring = ring(870.0, t - 0.01, 38.0) + 0.5 * ring(1420.0, t - 0.01, 50.0);
        (puff() * 1.5 * (-t * 55.0).exp() + spring * 0.22) * envelope(t, 0.26, 0.0008, 0.05)
    });
    lift(wave, 0.65)
}

/// A small steel target.
pub fn plate() -> Vec<f32> {
    let wave = make(0.8, |t| {
        let steel = 0.9 * ring(2310.0, t, 9.0) + 0.6 * ring(3745.0, t, 14.0) + 0.35 * ring(5480.0, t, 22.0);
        (steel + 0.4 * ring(480.0, t, 60.0)) * envelope(t, 0.8, 0.0005, 0.15)
    });
    lift(wave, 0.95)
}

/// The square notes of an old cabinet: `(start, length, hertz)`.
fn blips(length: f32, list: &[(f32, f32, f32)]) -> Vec<f32> {
    let note = |t: f32, &(start, long, hz): &(f32, f32, f32)| (6.0 * sine(hz, t)).tanh() * envelope(t - start, long, 0.003, 0.012);
    lift(make(length, |t| list.iter().map(|n| note(t, n)).sum()), 0.4)
}
pub fn arcade_good() -> Vec<f32> {
    blips(0.2, &[(0.0, 0.08, 784.0), (0.08, 0.1, 1175.0)])
}
pub fn arcade_bad() -> Vec<f32> {
    blips(0.36, &[(0.0, 0.11, 330.0), (0.11, 0.11, 262.0), (0.22, 0.13, 196.0)])
}
pub fn arcade_level() -> Vec<f32> {
    blips(0.5, &[(0.0, 0.09, 523.0), (0.09, 0.09, 659.0), (0.18, 0.09, 784.0), (0.27, 0.22, 1047.0)])
}
/// Noise in steps, as the old chips made it.
pub fn arcade_crash() -> Vec<f32> {
    let mut dice = Chance(220);
    let (mut held, mut left) = (0.0, 0.0);
    let wave = make(0.6, |t| {
        if left <= 0.0 {
            held = if dice.unit() < 0.5 { 1.0 } else { -1.0 };
            left += 1.0 + 9.0 * t;
        }
        left -= 1.0;
        held * (-t * 5.0).exp() * envelope(t, 0.6, 0.002, 0.1)
    });
    lift(wave, 0.45)
}

// ---- the beach ----------------------------------------------------------------------------------------------------------

/// Two hands under a light ball.
pub fn volley() -> Vec<f32> {
    let mut slap = band(221, 0.35, 0.05);
    let wave = make(0.2, |t| {
        (ring(168.0, t, 38.0) * 0.8 + ring(395.0, t, 55.0) * 0.3 + slap() * 0.9 * (-t * 80.0).exp()) * envelope(t, 0.2, 0.001, 0.04)
    });
    lift(wave, 0.76)
}

/// A rocket that leaves its tube: a thud, then a hiss with a rising whistle.
pub fn rocket() -> Vec<f32> {
    let mut fire = band(222, 0.6, 0.12);
    let wave = make(1.5, |t| {
        let whistle = (TAU * (900.0 * t + 0.5 * 700.0 * t * t)).sin();
        let climbs = envelope(t - 0.04, 1.4, 0.1, 1.1);
        (sine(75.0, t) * (-t * 28.0).exp() * 0.8 + (fire() * 0.75 + whistle * 0.13) * climbs) * envelope(t, 1.5, 0.002, 0.1)
    });
    lift(wave, 0.7)
}

/// A firework that opens, and its stars crackle as they fall.
pub fn firework() -> Vec<f32> {
    let (mut dice, mut deep) = (Chance(223), band(224, 0.1, 0.006));
    let (mut star, mut a) = (0.0f32, 0.0);
    let wave = make(2.6, |t| {
        let thump = sine(48.0 + 55.0 * (-t * 10.0).exp(), t) * (-t * 6.0).exp();
        let shower = envelope(t - 0.25, 2.2, 0.35, 1.5);
        if dice.unit() < 55.0 * shower / R {
            star = 0.3 + 0.7 * dice.unit();
        }
        star *= 0.988;
        a += (dice.noise() * star - a) * 0.6;
        // The bang bends at the top instead of making the stars after it quiet.
        crate::desk::soften((thump * 0.8 + deep() * 2.6 * (-t * 5.0).exp() + a * 0.75) * envelope(t, 2.6, 0.002, 0.2))
    });
    lift(wave, 0.9)
}

/// A big wheel: its motor, its chain and a seat that creaks.
pub fn big_wheel() -> Vec<f32> {
    let wave = around(6.0, band(225, 0.12, 0.01), |t, n| {
        let motor = buzz(58.0, t, &[0.6, 0.5, 0.3, 0.2]) * (0.85 + 0.15 * sine(0.5, t));
        let link = (t * 5.0).fract() / 5.0;
        motor * 0.4 + ring(690.0, link, 70.0) * 0.16 + n * 0.5 + (creak(t - 1.3) + 0.7 * creak(t - 4.4)) * 0.16
    });
    lift(wave, 0.5)
}

// ---- public transport ---------------------------------------------------------------------------------------------------

/// The doors of a bus: air out of the cylinder, the leaves, the rubber.
pub fn bus_door() -> Vec<f32> {
    let (mut air, mut leaf) = (band(226, 0.7, 0.2), band(227, 0.15, 0.02));
    let wave = make(1.1, |t| {
        let hiss = air() * envelope(t, 0.75, 0.015, 0.55).powi(2);
        let end = t - 0.78;
        let thud = if end > 0.0 { (ring(88.0, end, 24.0) + leaf() * 1.5 * (-end * 40.0).exp()) * (end * 600.0).min(1.0) } else { 0.0 };
        (hiss + thud * 0.55) * envelope(t, 1.1, 0.002, 0.1)
    });
    lift(wave, 0.6)
}

/// The bell for the next stop.
pub fn bus_bell() -> Vec<f32> {
    let wave =
        make(1.1, |t| (ring(1318.0, t, 4.5) + 0.35 * ring(2637.0, t, 8.0) + 0.2 * ring(3560.0, t, 14.0)) * envelope(t, 1.1, 0.002, 0.2));
    lift(wave, 0.66)
}

/// The bell on a handlebar, as long as the thumb works it: a small clapper that goes round, eight strokes a second. Each stroke still
/// rings under the next ones, so the loop closes on itself.
pub fn bike_bell() -> Vec<f32> {
    const EVERY: f32 = 0.125;
    let stroke = |t: f32| (ring(2210.0, t, 9.0) + 0.6 * ring(3340.0, t, 13.0) + 0.3 * ring(5120.0, t, 30.0)) * (t * 1500.0).min(1.0);
    let wave = make(4.0 * EVERY, |t| (0..8).map(|k| stroke(t % EVERY + k as f32 * EVERY)).sum());
    lift(wave, 0.6)
}

/// A hanging tram under way: electric motors and steel wheels on a rail.
pub fn tram() -> Vec<f32> {
    let wave = around(2.0, band(228, 0.18, 0.02), |t, n| {
        let motor = buzz(122.0, t, &[0.5, 0.3, 0.35, 0.0, 0.15]) + 0.16 * sine(733.0, t) * (0.7 + 0.3 * sine(3.0, t));
        motor * 0.35 + n * (0.8 + 0.5 * pulse(3.0, t, 5.0))
    });
    lift(wave, 0.55)
}

/// Two soft notes, and the doors of the tram slide.
pub fn tram_door() -> Vec<f32> {
    let (mut slide, mut stop) = (band(229, 0.25, 0.04), band(230, 0.12, 0.01));
    let wave = make(1.5, |t| {
        let notes = ring(880.0, t, 7.0) + 0.9 * ring(698.0, t - 0.22, 6.0);
        let end = t - 1.2;
        let thud = if end > 0.0 { stop() * 3.0 * (-end * 45.0).exp() * (end * 500.0).min(1.0) } else { 0.0 };
        (notes * 0.35 + slide() * 0.8 * envelope(t - 0.5, 0.72, 0.1, 0.1) + thud) * envelope(t, 1.5, 0.003, 0.1)
    });
    lift(wave, 0.55)
}

/// The motor of a lift far up, and the rails that go by.
pub fn lift_hum() -> Vec<f32> {
    let wave = around(2.0, band(241, 0.12, 0.015), |t, n| {
        let motor = buzz(58.0, t, &[0.6, 0.35, 0.2, 0.1]) + 0.1 * sine(349.0, t);
        motor * 0.4 + n * (0.7 + 0.6 * pulse(1.5, t, 6.0))
    });
    lift(wave, 0.5)
}
/// One clear note: it is there.
pub fn lift_bell() -> Vec<f32> {
    let wave = make(1.4, |t| (ring(1175.0, t, 3.6) + 0.35 * ring(2350.0, t, 6.0)) * envelope(t, 1.4, 0.003, 0.2));
    lift(wave, 0.5)
}
/// Knuckles on a door, three times.
pub fn knock() -> Vec<f32> {
    let mut wood = band(242, 0.2, 0.02);
    let wave = make(0.9, |t| {
        let hits = [0.02, 0.22, 0.42].map(|at| {
            let since = t - at;
            if since > 0.0 { (-since * 38.0).exp() * (since * 900.0).min(1.0) } else { 0.0 }
        });
        let hit: f32 = hits.iter().sum();
        (sine(168.0, t) * 0.7 + sine(411.0, t) * 0.25 + wood() * 1.6) * hit
    });
    lift(wave, 0.6)
}

/// A small ferry says that it leaves.
pub fn ferry_horn() -> Vec<f32> {
    let mut breath = band(231, 0.2, 0.03);
    let wave = make(1.9, |t| {
        let reeds = buzz(147.0, t, &[0.7, 0.6, 0.55, 0.35, 0.25, 0.15]) + 0.8 * buzz(185.0, t, &[0.7, 0.55, 0.45, 0.3, 0.2]);
        ((reeds * 1.1).tanh() + breath() * 0.4) * envelope(t, 1.9, 0.09, 0.35)
    });
    lift(wave, 0.84)
}

/// Frogs in the reeds at night: a deep one, two that answer, and small ones that peep.
pub fn frogs() -> Vec<f32> {
    let croak = |t: f32, hz: f32, long: f32| pulse(41.0, t, 4.0) * buzz(hz, t, &[1.0, 0.7, 0.35]) * envelope(t, long, 0.03, 0.08);
    let list = [(0.3, 330.0, 0.34, 0.9), (0.8, 330.0, 0.3, 0.7), (2.1, 470.0, 0.22, 0.6), (2.5, 510.0, 0.2, 0.6), (4.4, 330.0, 0.36, 0.8)];
    let peeps = [(1.2, 0.4), (1.55, 0.35), (3.1, 0.4), (3.45, 0.3), (3.8, 0.35), (5.3, 0.4)];
    let wave = around(6.0, band(232, 0.05, 0.01), |t, n| {
        let deep: f32 = list.iter().filter(|c| t >= c.0).map(|&(at, hz, long, loud)| loud * croak(t - at, hz, long)).sum();
        let peep = struck(t, &peeps, |s| sine(2350.0, s) * envelope(s, 0.09, 0.02, 0.04));
        deep * 0.5 + peep * 0.35 + n * 0.12
    });
    lift(wave, 0.55)
}
