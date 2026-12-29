//! The fine haptics: a small mixer for the two voice-coil actuators in the pad's grips, and the same levels as plain rumble for
//! Bluetooth. Pure functions of what the game knows (a [`World`]), then a [`Mix`] after the limit, then samples. Nothing here opens
//! a device; the sound device is the game's business (see `docs/DUALSENSE.md`).
//!
//! Order of importance, enforced by the ceilings in [`limit`]: a shot, a crash or a blast is above the engine, the engine is above
//! the traffic, and the footsteps are barely there.

use std::f32::consts::{FRAC_PI_4, TAU};

/// The sample rate the mixer renders at, in hertz (the pad's audio runs at 48 kHz over USB; not yet checked on a pad).
pub const RATE: f32 = 48_000.0;

/// The engine of the player's car, as oc-sound's `Engine` has it: `revs` 0 at idle to 1 at the top, `load` 0 to 1 of the throttle
/// and the work, `damage` 0 to 1 (rough when hurt), and `low_fuel` when the tank is nearly empty (the engine stumbles).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Engine {
    pub revs: f32,
    pub load: f32,
    pub damage: f32,
    pub low_fuel: bool,
    /// A gear change right now, 0 to 1 (a clunk that passes in a moment).
    pub shift: f32,
}

/// A passing vehicle: its distance in metres, its speed in metres a second, whether it is heavy (a lorry or a bus), and where it
/// is across the road from the player (`lateral` metres, negative to the left).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Passing {
    pub distance: f32,
    pub speed: f32,
    pub heavy: bool,
    pub lateral: f32,
}

/// What the game knows at one moment. Every field is a plain number; a missing source is `None` or zero.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct World {
    pub engine: Option<Engine>,
    /// The player's speed on the road, metres a second (0 on foot).
    pub road_speed: f32,
    /// The nearest passing vehicle, if one is near enough to feel.
    pub passing: Option<Passing>,
    /// A train, by its distance in metres.
    pub train: Option<f32>,
    /// A helicopter overhead, by its distance in metres.
    pub helicopter: Option<f32>,
    /// Thunder, 0 to 1.
    pub thunder: f32,
    /// Explosions: (distance in metres, size 0 to 1) of the strongest one.
    pub blast: Option<(f32, f32)>,
    /// The player's own gun, 0 to 1 right after a shot and fading (see `feel::Weapon::kick`).
    pub shot: f32,
    /// A crash of the player's car, 0 to 1 right after it and fading.
    pub crash: f32,
    /// A footstep of the player, 0 to 1 at the step and fading. Always faint.
    pub step: f32,
}

/// The levels after the limit, per source, each 0 to 1 (the voice-coil gain). `traffic_pan` is -1 (left) to 1 (right).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mix {
    pub engine: f32,
    pub revs: f32,
    pub rough: f32,
    pub stumble: bool,
    pub road: f32,
    pub traffic: f32,
    pub traffic_pan: f32,
    /// Trains, helicopters and thunder: the low rumble of the far things.
    pub ambient: f32,
    /// Shots, crashes and blasts: the loudest, they are never ducked.
    pub impact: f32,
    pub step: f32,
}

/// The engine's tone in hertz: a deep 24 Hz at idle, 64 Hz at the top.
pub fn engine_hertz(revs: f32) -> f32 {
    24.0 + 40.0 * revs.clamp(0.0, 1.0)
}

/// The engine's level: quiet at idle, more with revs and load, a little more when hurt. Zero when there is no engine.
pub fn engine_level(e: Option<Engine>) -> f32 {
    let Some(e) = e else { return 0.0 };
    let revs = e.revs.clamp(0.0, 1.0);
    let load = e.load.clamp(0.0, 1.0);
    (0.10 + 0.55 * revs) * (0.5 + 0.5 * load) + 0.15 * e.damage.clamp(0.0, 1.0) + 0.2 * e.shift.clamp(0.0, 1.0)
}

/// The road under the wheels: faint from 0 to 20 metres a second, then no more. Zero when still.
pub fn road_level(speed: f32) -> f32 {
    if speed < 0.5 { 0.0 } else { (speed / 20.0).clamp(0.0, 1.0) * 0.3 }
}

/// A passing vehicle as a soft swell: louder when near, faster and heavier. A car gives about half what a lorry gives.
pub fn passing_level(p: Passing) -> f32 {
    let weight = if p.heavy { 1.0 } else { 0.55 };
    let speed = (p.speed / 18.0).clamp(0.0, 1.0);
    let distance = 1.0 / (1.0 + (p.distance.max(0.0) / 6.0).powi(2));
    weight * speed * distance * 0.6
}

/// Where a passing vehicle is across the road, -1 (left) to 1 (right), by its sideways distance in metres.
pub fn pass_pan(lateral: f32) -> f32 {
    (lateral / 10.0).clamp(-1.0, 1.0)
}

/// Equal-power gains for a pan of -1 (left) to 1 (right): the two gains together never fall as the pan moves.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let x = (pan.clamp(-1.0, 1.0) + 1.0) * FRAC_PI_4;
    (x.cos(), x.sin())
}

/// An explosion: its size (0 to 1) and distance; near is loud, far is a whisper.
pub fn blast_level(distance: f32, size: f32) -> f32 {
    size.clamp(0.0, 1.0) / (1.0 + (distance.max(0.0) / 6.0).powi(2))
}

/// A train a long way off: a slow rumble that grows as it comes.
pub fn train_level(distance: f32) -> f32 {
    0.7 / (1.0 + (distance.max(0.0) / 60.0).powi(2))
}

/// A helicopter overhead: a steady beat under everything, quiet when it is high.
pub fn helicopter_level(distance: f32) -> f32 {
    0.25 / (1.0 + (distance.max(0.0) / 120.0).powi(2))
}

/// The mix before the limit, from the world: each source at its own level.
pub fn raw(w: &World) -> Mix {
    let (traffic, traffic_pan) = match w.passing {
        Some(p) => (passing_level(p), pass_pan(p.lateral)),
        None => (0.0, 0.0),
    };
    let ambient = w.train.map_or(0.0, train_level).max(w.helicopter.map_or(0.0, helicopter_level)).max(w.thunder.clamp(0.0, 1.0));
    let impact = w.shot.max(w.crash).max(w.blast.map_or(0.0, |(d, s)| blast_level(d, s))).clamp(0.0, 1.0);
    Mix {
        engine: engine_level(w.engine),
        revs: w.engine.map_or(0.0, |e| e.revs.clamp(0.0, 1.0)),
        rough: w.engine.map_or(0.0, |e| e.damage.clamp(0.0, 1.0)),
        stumble: w.engine.is_some_and(|e| e.low_fuel),
        road: road_level(w.road_speed),
        traffic,
        traffic_pan,
        ambient,
        impact,
        step: w.step.clamp(0.0, 1.0) * 0.08,
    }
}

/// The limit: impacts are never ducked; they push the engine down by up to 40 per cent and the traffic and the far things by 60,
/// and the ceilings keep the order at the top: impact 1.0 > engine 0.8 > traffic 0.5 > steps 0.08.
pub fn limit(m: Mix) -> Mix {
    let duck = m.impact.clamp(0.0, 1.0);
    Mix {
        engine: m.engine.min(0.8) * (1.0 - 0.4 * duck),
        road: m.road.min(0.3) * (1.0 - 0.6 * duck),
        traffic: m.traffic.min(0.5) * (1.0 - 0.6 * duck),
        ambient: m.ambient.min(0.5) * (1.0 - 0.6 * duck),
        step: m.step.min(0.08),
        ..m
    }
}

/// The controller feel slider (0 to 1) scales every gain after the limit: nothing is added, so the order is kept.
pub fn scaled(m: Mix, feel: f32) -> Mix {
    let k = feel.clamp(0.0, 1.0);
    Mix {
        engine: m.engine * k,
        road: m.road * k,
        traffic: m.traffic * k,
        ambient: m.ambient * k,
        impact: m.impact * k,
        step: m.step * k,
        ..m
    }
}

/// The same mix as the plain rumble of a Bluetooth pad: the weak (light) motor takes the engine, the road, the traffic and the
/// steps; the strong (heavy) motor takes the impacts, the far rumble and half the engine. Each 0 to 255.
pub fn motors(m: &Mix) -> (u8, u8) {
    let light = m.engine * 0.6;
    let weak = light.max(m.road).max(m.traffic).max(m.step);
    let heavy = m.impact.max(m.ambient).max(m.engine * 0.5);
    (byte(weak), byte(heavy))
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Renders the mix into the two voice coils, sample by sample: left coil and right coil, each -1 to 1. The engine's two sides are
/// tuned 4 per cent apart; damage adds a rough buzz; a low tank makes it stumble at 2.5 times a second.
#[derive(Clone, Debug, Default)]
pub struct Voices {
    n: u64,
    phase: [f32; 6],
    noise: u32,
    low: f32,
}

impl Voices {
    pub fn new() -> Self {
        Voices { noise: 0x2545_f491, ..Voices::default() }
    }

    /// The next sample of white noise, -1 to 1 (a small xorshift, so the same input gives the same sound).
    fn white(&mut self) -> f32 {
        let mut x = self.noise;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn sine(&mut self, i: usize, hertz: f32) -> f32 {
        self.phase[i] = (self.phase[i] + hertz / RATE).fract();
        (TAU * self.phase[i]).sin()
    }

    /// Fills `out` with (left coil, right coil) samples for `mix` (already limited and scaled).
    pub fn render(&mut self, mix: &Mix, out: &mut [[f32; 2]]) {
        let f = engine_hertz(mix.revs);
        let (traffic_l, traffic_r) = pan_gains(mix.traffic_pan);
        for frame in out.iter_mut() {
            self.n += 1;
            let t = self.n as f32 / RATE;
            let stumble = if mix.stumble { (0.55 + 0.45 * (TAU * 2.5 * t).sin()).max(0.0) } else { 1.0 };
            // The left side and the right side of the engine, tuned a little apart: a sense of two cylinders banks.
            let el = self.sine(0, f) * mix.engine * stumble;
            let er = self.sine(1, f * 1.04) * mix.engine * stumble;
            let buzz = self.sine(2, f * 2.3) * mix.rough * mix.engine;
            // Road: noise, smoothed so that it is texture and not hiss.
            let w = self.white();
            self.low += 0.05 * (w - self.low);
            let road = self.low * mix.road * 3.0;
            let traffic = self.sine(3, 35.0) * mix.traffic;
            let ambient = self.sine(4, 30.0) * mix.ambient;
            let step = self.sine(5, 70.0) * mix.step;
            let left = el + buzz + road + traffic * traffic_l + ambient + step;
            let right = er + buzz + road + traffic * traffic_r + ambient + step;
            *frame = [left.clamp(-1.0, 1.0), right.clamp(-1.0, 1.0)];
        }
    }
}

/// The impact of a shot or a crash as the grip's thump: a short, strong pulse in the two coils, from the impact level.
pub fn thump(impact: f32) -> (f32, f32) {
    let k = impact.clamp(0.0, 1.0);
    (k * 0.8, k)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine(revs: f32, load: f32, damage: f32, low_fuel: bool) -> Engine {
        Engine { revs, load, damage, low_fuel, shift: 0.0 }
    }

    fn render(mix: &Mix, frames: usize) -> Vec<[f32; 2]> {
        let mut v = Voices::new();
        let mut out = vec![[0.0; 2]; frames];
        v.render(mix, &mut out);
        out
    }

    #[test]
    fn nothing_happening_is_silence() {
        let m = limit(raw(&World::default()));
        assert_eq!(m, Mix { traffic_pan: 0.0, ..Mix::default() });
        assert!(render(&m, 4800).iter().all(|f| *f == [0.0, 0.0]));
        assert_eq!(motors(&m), (0, 0));
    }

    #[test]
    fn the_engine_follows_the_revs_and_the_load() {
        assert!(engine_level(Some(engine(1.0, 1.0, 0.0, false))) > engine_level(Some(engine(0.0, 1.0, 0.0, false))));
        assert!(engine_level(Some(engine(0.5, 1.0, 0.0, false))) > engine_level(Some(engine(0.5, 0.0, 0.0, false))));
        assert_eq!(engine_level(None), 0.0);
        assert!((engine_hertz(0.0) - 24.0).abs() < 1e-6 && (engine_hertz(1.0) - 64.0).abs() < 1e-6);
    }

    #[test]
    fn the_two_sides_differ_and_a_hurt_engine_is_rougher() {
        let healthy = render(&limit(raw(&World { engine: Some(engine(0.5, 0.8, 0.0, false)), ..World::default() })), 9600);
        assert!(healthy.iter().any(|f| (f[0] - f[1]).abs() > 1e-3), "left and right are not the same");
        let hurt = limit(raw(&World { engine: Some(engine(0.5, 0.8, 1.0, false)), ..World::default() }));
        assert!(hurt.rough > 0.9);
        let rough = render(&hurt, 9600);
        let energy = |v: &[[f32; 2]]| v.iter().map(|f| f[0] * f[0]).sum::<f32>();
        assert!(energy(&rough) > energy(&healthy) * 0.9, "damage adds to the buzz");
    }

    #[test]
    fn a_low_tank_stumbles() {
        let steady = engine_level(Some(engine(0.5, 0.5, 0.0, false)));
        let dips = raw(&World { engine: Some(engine(0.5, 0.5, 0.0, true)), ..World::default() });
        assert!(dips.stumble && (dips.engine - steady).abs() < 1e-6, "the stumble is in the render, not the level");
        let a = render(&limit(dips), 48_000);
        // Peak per tenth of a second over one second: the stumble at 2.5 a second shows as a loud and a quiet tenth.
        let peaks: Vec<f32> = (0..10).map(|i| a[i * 4800..(i + 1) * 4800].iter().map(|f| f[0].abs()).fold(0f32, f32::max)).collect();
        let loud = peaks.iter().copied().fold(0f32, f32::max);
        let quiet = peaks.iter().copied().fold(1f32, f32::min);
        assert!(quiet < loud * 0.9, "quiet {quiet} loud {loud}");
    }

    #[test]
    fn a_passing_lorry_is_louder_than_a_car_and_nearer_is_louder() {
        let lorry = Passing { distance: 4.0, speed: 15.0, heavy: true, lateral: 3.0 };
        let car = Passing { heavy: false, ..lorry };
        assert!(passing_level(lorry) > passing_level(car));
        assert!(passing_level(lorry) > passing_level(Passing { distance: 30.0, ..lorry }));
        assert_eq!(passing_level(Passing { speed: 0.0, ..lorry }), 0.0, "a parked lorry is not passing");
    }

    #[test]
    fn the_swell_goes_to_the_side_it_passes_on() {
        let (l, r) = pan_gains(-1.0);
        assert!(l > 0.99 && r < 0.01);
        let (l, r) = pan_gains(1.0);
        assert!(r > 0.99 && l < 0.01);
        let (l, r) = pan_gains(0.0);
        assert!((l - r).abs() < 1e-5 && ((l * l + r * r) - 1.0).abs() < 1e-5, "equal power in the middle");
        assert_eq!(pass_pan(-30.0), -1.0);
        assert_eq!(pass_pan(4.0), 0.4);
        let right_pass =
            raw(&World { passing: Some(Passing { distance: 3.0, speed: 15.0, heavy: true, lateral: 6.0 }), ..World::default() });
        let out = render(&limit(right_pass), 4800);
        let (l, r) = out.iter().fold((0f32, 0f32), |(l, r), f| (l + f[0].abs(), r + f[1].abs()));
        assert!(r > l, "passing on the right is felt more on the right");
    }

    #[test]
    fn a_blast_is_loud_near_and_a_whisper_far() {
        assert!(blast_level(2.0, 1.0) > 0.7);
        assert!(blast_level(200.0, 1.0) < 0.01);
        assert_eq!(blast_level(2.0, 0.0), 0.0);
        assert!(train_level(10.0) > train_level(300.0) && helicopter_level(10.0) > helicopter_level(500.0));
    }

    #[test]
    fn the_limit_keeps_shot_above_engine_and_engine_above_traffic() {
        let full_engine = limit(Mix { engine: 1.0, ..Mix::default() }).engine;
        let full_traffic = limit(Mix { traffic: 1.0, ..Mix::default() }).traffic;
        let full_shot = limit(Mix { impact: 1.0, ..Mix::default() }).impact;
        assert!(full_shot > full_engine && full_engine > full_traffic);
        // A shot ducks the engine and the traffic, but never itself.
        let ducked = limit(Mix { engine: 1.0, traffic: 1.0, impact: 1.0, ..Mix::default() });
        assert!(ducked.engine < full_engine && ducked.traffic < full_traffic && ducked.impact == 1.0);
        assert!(limit(Mix { step: 1.0, ..Mix::default() }).step <= 0.08, "footsteps are barely there");
    }

    #[test]
    fn the_feel_slider_scales_everything_and_zero_is_silence() {
        let m = limit(Mix { engine: 0.6, traffic: 0.4, impact: 0.9, road: 0.2, ambient: 0.3, step: 0.05, ..Mix::default() });
        let half = scaled(m, 0.5);
        assert!((half.engine - m.engine * 0.5).abs() < 1e-6 && (half.impact - m.impact * 0.5).abs() < 1e-6);
        let off = scaled(m, 0.0);
        assert_eq!(motors(&off), (0, 0));
        assert!(render(&off, 1000).iter().all(|f| *f == [0.0, 0.0]));
    }

    #[test]
    fn bluetooth_gets_the_same_levels_as_two_motors() {
        let m = limit(raw(&World {
            engine: Some(engine(1.0, 1.0, 0.0, false)),
            shot: 1.0,
            passing: Some(Passing { distance: 3.0, speed: 15.0, heavy: true, lateral: 0.0 }),
            ..World::default()
        }));
        let (weak, strong) = motors(&m);
        assert!(strong > weak, "the shot is the heavy motor");
        let (weak_quiet, strong_quiet) = motors(&limit(raw(&World {
            passing: Some(Passing { distance: 3.0, speed: 15.0, heavy: true, lateral: 0.0 }),
            ..World::default()
        })));
        assert!(weak_quiet > 0 && strong_quiet == 0, "a lorry alone is the light motor only");
    }

    #[test]
    fn the_thump_follows_the_impact_and_is_never_above_it() {
        assert_eq!(thump(0.0), (0.0, 0.0));
        let (a, b) = thump(1.0);
        assert!(a <= 1.0 && b <= 1.0 && b > a);
    }
}
