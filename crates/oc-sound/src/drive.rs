//! What a vehicle sounds like: engines from recorded loops by revs and load, horns, sirens, sliding tyres and crashes.

use glam::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Make {
    #[default]
    Car,
    Motorcycle,
    Bicycle,
    /// These two have no wheels to hear; their engines come as a `Hum`.
    Boat,
    Aircraft,
    /// Its steps come from its own system.
    Horse,
}
impl Make {
    pub fn of(model: &str) -> Make {
        let is = |words: &[&str]| words.iter().any(|w| model.contains(w));
        if model.starts_with("horse") {
            Make::Horse
        } else if is(&["boat", "jetski", "harbour_", "trawler", "sloop", "heron_cruiser"]) {
            Make::Boat
        } else if is(&["_heli", "plane", "swift_stunt", "courier_twin", "ultralight"]) {
            Make::Aircraft
        } else if is(&["tallow", "bicycle"]) {
            Make::Bicycle
        } else if is(&["basalt", "motorcycle", "motorbike", "scooter", "roadster", "chopper"]) {
            Make::Motorcycle
        } else {
            Make::Car
        }
    }
}

fn army(model: &str) -> bool {
    model.starts_with("army_")
}

/// Whether a starter is heard when somebody takes the wheel. An aircraft's rotor or propeller speaks for itself.
pub fn starts(model: &str) -> bool {
    match Make::of(model) {
        Make::Car | Make::Motorcycle => true,
        Make::Boat => !model.contains("sloop") && !model.contains("rowboat"),
        Make::Bicycle | Make::Aircraft | Make::Horse => false,
    }
}

pub fn has_radio(model: &str) -> bool {
    Make::of(model) == Make::Car && !army(model)
}

/// The pitch of a door: the army's are thick.
pub fn door(model: &str) -> f32 {
    if army(model) { 0.72 } else { 1.0 }
}

/// The hum of a boat or an aircraft by its model, whatever it asked for, and what its pitch is multiplied by.
pub fn voice(model: &str, asked: &'static str) -> (&'static str, f32) {
    let is = |word: &str| model.contains(word);
    let (own, pitch) = match Make::of(model) {
        // The water lane drives borrowed sounds, each with a range of pitches of its own.
        Make::Boat if is("rowboat") => ("oars", 0.83),
        Make::Boat if is("sloop") => ("sail", 0.83),
        Make::Boat if is("airboat") => ("airboat", 0.6),
        Make::Boat if is("jetski") => ("jetski", 0.8),
        Make::Boat if is("trawler") => ("diesel", 0.75),
        Make::Boat if is("cruiser") => ("diesel", 1.0),
        Make::Boat if is("patrol") => ("diesel", 1.3),
        Make::Boat => ("outboard", 1.0),
        Make::Aircraft if asked == "propeller" => {
            let pitch = if is("ultralight") {
                1.5
            } else if is("stunt") {
                1.15
            } else if is("twin") {
                0.9
            } else {
                1.0
            };
            return (asked, pitch);
        }
        _ => return (asked, 1.0),
    };
    // Somebody who already asks for the right one has the right pitch too.
    (own, if own == asked { 1.0 } else { pitch })
}

/// How much of a helicopter at this distance is only its thumping.
pub fn far_share(distance: f32) -> f32 {
    smooth(60.0, 260.0, distance)
}

/// Nobody tells sound the gear and the revs, so they are worked out from the speed with the vehicle kit's gearbox.
struct Box5 {
    ratios: &'static [f32],
    last: f32,
    radius: f32,
    idle: f32,
    launch: f32,
    top: f32,
    up: f32,
    down: f32,
    torque: &'static [(f32, f32)],
}
const CAR: Box5 = Box5 {
    ratios: &[3.48, 2.08, 1.43, 1.08, 0.82],
    last: 3.62,
    radius: 0.34,
    idle: 800.0,
    launch: 1700.0,
    top: 6600.0,
    up: 5650.0,
    down: 2450.0,
    torque: &[(800.0, 142.0), (1700.0, 207.0), (3200.0, 258.0), (4600.0, 246.0), (5800.0, 198.0), (6600.0, 0.0)],
};
const MOTORCYCLE: Box5 = Box5 {
    ratios: &[2.75, 2.0, 1.6, 1.35, 1.18, 1.05],
    last: 6.0,
    radius: 0.31,
    idle: 1250.0,
    launch: 2600.0,
    top: 9500.0,
    up: 8600.0,
    down: 3600.0,
    torque: &[(1250.0, 38.0), (3000.0, 55.0), (6500.0, 68.0), (8500.0, 62.0), (9500.0, 30.0)],
};

fn torque(curve: &[(f32, f32)], rpm: f32) -> f32 {
    let after = curve.iter().position(|(r, _)| *r > rpm);
    match after {
        None => 0.0,
        Some(0) => curve[0].1,
        Some(i) => {
            let ((r0, t0), (r1, t1)) = (curve[i - 1], curve[i]);
            t0 + (t1 - t0) * (rpm - r0) / (r1 - r0)
        }
    }
}

/// An engine as sound follows it.
#[derive(Clone, Copy, Debug)]
pub struct Engine {
    pub gear: usize,
    pub rpm: f32,
    /// Smoothed throttle, 0 to 1.
    pub load: f32,
    /// Seconds left of the quiet moment of a gear change.
    shift: f32,
    /// Seconds since it was started.
    pub running: f32,
}
impl Default for Engine {
    fn default() -> Self {
        Engine { gear: 0, rpm: 0.0, load: 0.0, shift: 0.0, running: 10.0 }
    }
}
impl Engine {
    pub fn start(&mut self) {
        *self = Engine { running: 0.0, ..Engine::default() };
    }

    /// `speed` is forward, negative in reverse; `throttle` 0 to 1.
    pub fn step(&mut self, make: Make, speed: f32, throttle: f32, dt: f32) {
        let g = if make == Make::Motorcycle { &MOTORCYCLE } else { &CAR };
        let wheel = speed.abs() / g.radius * 30.0 / PI * g.last;
        let before = self.gear;
        if speed < -0.5 {
            self.gear = 0;
        } else {
            let now = wheel * g.ratios[self.gear];
            // Up at the limit, or earlier once the next gear pulls at least as hard.
            let earlier = g.ratios.get(self.gear + 1).is_some_and(|next| {
                let then = wheel * next;
                now > g.up || (then >= g.down && torque(g.torque, then) * next >= torque(g.torque, now) * g.ratios[self.gear])
            });
            if earlier {
                self.gear += 1;
            } else if now < g.down && self.gear > 0 {
                self.gear -= 1;
            }
        }
        if self.gear > before {
            self.shift = 0.12;
        }
        let goal = (wheel * g.ratios[self.gear]).max(g.idle + (g.launch - g.idle) * throttle).min(g.top);
        self.rpm = if self.rpm == 0.0 { goal } else { self.rpm + (goal - self.rpm) * (1.0 - (-dt / 0.08).exp()) };
        self.load += (throttle.clamp(0.0, 1.0) - self.load) * (1.0 - (-dt / 0.12f32).exp());
        self.shift -= dt;
        self.running += dt;
    }

    /// The whole engine's strength: louder under load, a dip in a gear change, soft until the starter has caught.
    pub fn gain(&self) -> f32 {
        let caught = ((self.running - 0.55) / 0.6).clamp(0.0, 1.0);
        let caught = 0.2 + 0.8 * caught * caught * (3.0 - 2.0 * caught);
        (0.23 + 0.27 * self.load) * if self.shift > 0.0 { 0.44 } else { 1.0 } * caught
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Layer {
    pub name: &'static str,
    pub gain: f32,
    pub pitch: f32,
}

/// Loops with the revs they were recorded at. The first of each chain is the car's idle.
const ON: [(&str, f32); 3] = [("on_low", 2500.0), ("on_mid", 3500.0), ("on_high", 4800.0)];
const OFF: [(&str, f32); 3] = [("off_low", 2700.0), ("off_mid", 3600.0), ("off_high", 4500.0)];
const PITCH: (f32, f32) = (0.77, 1.3);

/// The idle loop and how much higher or lower the whole engine sounds.
fn voice_of(model: &str) -> ((&'static str, f32), f32) {
    let (a, b) = (("idle_a", 820.0), ("idle_b", 1080.0));
    match model {
        "halden_suv" | "linden_saloon" => (a, 0.9),
        "vireo_coupe" => (b, 1.0),
        "skarv_gt" => (b, 1.1),
        "sirel_sport" => (b, 1.18),
        "marlow_cabrio" => (b, 0.94),
        "bobbin_city" => (a, 1.2),
        "harrow_pickup" | "merrow_sedan" | "carter_van" | "tarn_offroad" => (a, 0.86),
        "brannock_muscle" => (a, 0.76),
        "tolvan_box" | "army_scout" => (a, 0.8),
        "army_truck" | "city_bus" => (a, 0.72),
        "army_tracked" | "burdock_tractor" => (a, 0.62),
        "ambulance_van" | "tow_truck" => (a, 0.82),
        "fire_engine" => (a, 0.7),
        _ => (a, 1.0),
    }
}

/// Equal-power shares of a chain of loops: the two on either side of `rpm` share it by where it lies between them.
pub fn shares(rpm: f32, natives: [f32; 4]) -> [f32; 4] {
    let mut out = [0.0; 4];
    let above = natives.iter().position(|n| rpm <= *n);
    match above {
        Some(0) => out[0] = 1.0,
        None => out[3] = 1.0,
        Some(i) => {
            let x = (rpm / natives[i - 1]).ln() / (natives[i] / natives[i - 1]).ln();
            out[i - 1] = (x * FRAC_PI_2).cos();
            out[i] = (x * FRAC_PI_2).sin();
        }
    }
    out
}

/// A car engine's seven loops: idle, three under load, three without. Together they always have the same power.
pub fn car_layers(model: &str, rpm: f32, load: f32) -> [Layer; 7] {
    let (idle, scale) = voice_of(model);
    let rpm = (rpm * scale).max(1.0);
    let chain = |loops: [(&'static str, f32); 3]| shares(rpm, [idle.1, loops[0].1, loops[1].1, loops[2].1]);
    let (on, off) = (chain(ON), chain(OFF));
    let (a, b) = (load.sqrt(), (1.0 - load).max(0.0).sqrt());
    let mut out = [Layer::default(); 7];
    let layer = |(name, native): (&'static str, f32), gain| Layer { name, gain, pitch: (rpm / native).clamp(PITCH.0, PITCH.1) };
    out[0] = layer(idle, a * on[0] + b * off[0]);
    for i in 0..3 {
        out[1 + i] = layer(ON[i], a * on[1 + i]);
        out[4 + i] = layer(OFF[i], b * off[1 + i]);
    }
    let power = out.iter().map(|l| l.gain * l.gain).sum::<f32>().max(1e-6).sqrt();
    for l in &mut out {
        l.gain /= power;
    }
    out
}

/// The engine's revs, 0 at idle to 1 at the top, of the car's rpm: the same scale the haptic mixer uses for the pad.
pub fn revs(rpm: f32) -> f32 {
    ((rpm - CAR.idle) / (CAR.top - CAR.idle)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod revs_tests {
    use super::*;

    #[test]
    fn revs_run_from_idle_to_the_top_and_stop_there() {
        assert_eq!(revs(CAR.idle), 0.0);
        assert_eq!(revs(CAR.top), 1.0);
        assert_eq!(revs(0.0), 0.0);
        assert_eq!(revs(20_000.0), 1.0);
        assert!(revs(3000.0) > revs(2000.0));
    }
}

/// The one loop of a heavy diesel vehicle, or `None` for the others. Its strength is multiplied by the engine's like the rest.
pub fn heavy_layer(model: &str, rpm: f32) -> Option<Layer> {
    let deep = match model {
        "army_truck" => 1.0,
        "city_bus" => 0.95,
        "army_scout" => 1.15,
        "army_tracked" => 0.8,
        "fire_engine" | "burdock_tractor" => 0.9,
        "tow_truck" => 1.1,
        _ => return None,
    };
    let revs = ((rpm - CAR.idle) / (CAR.top - CAR.idle)).clamp(0.0, 1.0);
    Some(Layer { name: "diesel", gain: 2.0, pitch: deep * (0.6 + 0.95 * revs) })
}

fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The motorcycle's four loops, from the two-wheel sound table.
pub fn motorcycle_layers(rpm: f32, throttle: f32) -> [Layer; 4] {
    // The recorded engines turn slower than ours for the same feeling.
    let slow = 1250.0 * (rpm / 1250.0).max(0.1).powf(0.72);
    let u = ((slow - 1500.0) / 1400.0).clamp(0.0, 1.0) * FRAC_PI_2;
    let v = ((slow - 3600.0) / 650.0).clamp(0.0, 1.0) * FRAC_PI_2;
    let load = 0.55 + 0.45 * throttle;
    let closed = if throttle < 0.15 { 1.0 } else { 1.0 - throttle };
    let layer = |name, native: f32, gain| Layer { name, gain, pitch: (slow / native).clamp(PITCH.0, PITCH.1) };
    [
        layer("bike_idle", 1250.0, u.cos()),
        layer("bike_low", 3600.0, u.sin() * v.cos() * load),
        layer("bike_high", 4250.0, v.sin() * load),
        layer("bike_overrun", 3800.0, 0.6 * closed * smooth(1800.0, 3500.0, rpm) * (1.0 - smooth(7500.0, 9500.0, rpm))),
    ]
}

/// A bicycle: the freewheel ticks when nobody pedals, else the chain runs. Pedalling is guessed from the pedals.
pub fn bicycle_layers(speed: f32, pedalling: f32) -> [Layer; 2] {
    let speed = speed.abs();
    let coasting = pedalling < 0.02;
    let wheel = speed / (2.0 * PI * 0.35) * 60.0;
    let cadence = (speed * 11.0).min(100.0);
    [
        Layer {
            name: "freewheel",
            gain: if coasting { (speed / 1.5).min(1.0) * 0.7 } else { 0.0 },
            pitch: (wheel / 180.0).clamp(0.3, 3.0),
        },
        Layer {
            name: "chain",
            gain: if coasting { 0.0 } else { (cadence / 40.0).min(1.0) * (0.5 + 0.5 * pedalling) * 0.35 },
            pitch: (cadence / 80.0).clamp(0.3, 2.5),
        },
    ]
}

/// Rolling tyres, or tracks.
pub fn roll(model: &str, speed: f32) -> Layer {
    let speed = speed.abs();
    if model == "army_tracked" {
        return Layer { name: "tracks", gain: (speed / 9.0).min(1.0).powf(0.7), pitch: (0.45 + speed / 14.0).min(1.6) };
    }
    Layer { name: "tyre_roll", gain: (speed / 12.0).min(1.0).powf(0.8) * 0.8, pitch: (speed / 8.0).clamp(0.4, 3.0) }
}

/// Water along a hull or a float.
pub fn wash(speed: f32) -> Layer {
    let speed = speed.abs();
    Layer { name: "wash", gain: (speed / 12.0).min(1.0).powf(0.8), pitch: (0.75 + speed / 40.0).min(1.4) }
}

/// How hard the tyres slide, 0 to 1.
pub fn skid(velocity: Vec3, yaw: f32, drive: f32, handbrake: bool, wet: f32) -> f32 {
    let forward = Vec3::new(yaw.sin(), 0.0, yaw.cos());
    let along = velocity.dot(forward);
    let aside = (velocity - forward * along - Vec3::Y * velocity.y).length();
    let slide = ((aside - 2.0) / 6.0).clamp(0.0, 1.0);
    let locked = if handbrake { ((along.abs() - 2.0) / 10.0).clamp(0.0, 0.8) } else { 0.0 };
    let braking = if drive < -0.8 { ((along - 9.0) / 25.0).clamp(0.0, 0.5) } else { 0.0 };
    // Wet tyres hiss instead of squealing.
    slide.max(locked).max(braking) * (1.0 - 0.7 * wet.clamp(0.0, 1.0))
}

/// The horn of a model: name, pitch and strength.
pub fn horn(model: &str) -> (&'static str, f32, f32) {
    if Make::of(model) == Make::Bicycle {
        return ("bike_bell", if model.ends_with("sprint") { 1.12 } else { 1.0 }, 0.8);
    }
    match model.rsplit('_').next().unwrap_or_default() {
        "hatch" | "roadster" | "city" | "scooter" => ("horn_high", 1.0, 0.85),
        "coupe" | "gt" | "cabrio" | "sport" => ("horn_dual", 1.0, 0.9),
        "suv" | "sedan" | "pickup" | "offroad" => ("horn_deep", 1.0, 1.0),
        "van" => ("horn_deep", 0.9, 1.0),
        "truck" | "box" | "bus" | "scout" | "tracked" => ("horn_deep", 0.82, 1.0),
        "trawler" | "cruiser" | "patrol" => ("horn_deep", 0.7, 1.0),
        // A fire engine.
        "engine" => ("horn_deep", 0.62, 1.0),
        _ => ("horn_dual", 0.94, 0.9),
    }
}

/// A tap on the horn still sounds this long, so that it is a beep and not a click.
pub const SHORTEST_HORN: f32 = 0.14;

/// The pitch of a siren at `t` seconds: a wail, a yelp and a two-tone horn for five seconds each.
pub fn siren_sweep(t: f64) -> f32 {
    let sweep = match (t / 5.0).rem_euclid(3.0) as u32 {
        0 => 1.18 + 0.52 * (3.2 * t).sin(),
        1 => 1.18 + 0.52 * (19.0 * t).sin(),
        _ if (6.0 * t).sin() > 0.0 => 1.58,
        _ => 1.0,
    };
    (sweep / 1.18) as f32
}

/// What a tow truck has instead of a siren.
pub const BEEPER: &str = "beeper";

/// The siren of a model at `t` seconds: its sound and pitch.
pub fn siren(model: &str, t: f64) -> (&'static str, f32) {
    match model {
        "ambulance_van" => ("siren_hospital", 1.0),
        // Up and down once in five seconds.
        "fire_engine" => ("siren_fire", 1.0 + 0.3 * (t * std::f64::consts::TAU / 5.0).sin() as f32),
        "tow_truck" => (BEEPER, 1.0),
        _ => ("siren", siren_sweep(t)),
    }
}

/// The sounds of a crash at `speed` metres a second into the obstacle, each with its strength and pitch.
pub fn crash(speed: f32, make: Make) -> Vec<(&'static str, f32, f32)> {
    let gain = (speed / 12.0).min(1.0) * 0.9 + 0.1;
    if speed < 1.2 {
        return vec![];
    }
    match (make, speed) {
        (Make::Motorcycle | Make::Bicycle, _) => vec![("bike_crash", gain, 1.0)],
        (Make::Horse, _) => vec![("body", gain, 0.8)],
        (Make::Boat, ..8.0) => vec![("hull", gain, 1.0)],
        (Make::Boat, _) => vec![("hull", gain, 0.85), ("crunch", gain * 0.6, 1.1)],
        (_, ..5.0) => vec![("metal_light", gain, 0.8), ("crunch", gain * 0.4, 1.3)],
        (_, ..11.0) => vec![("metal_medium", gain, 0.7), ("crunch", gain * 0.8, 1.05)],
        _ => vec![("metal_hard", gain, 0.6), ("crunch", gain, 0.8), ("glass_large", gain * 0.6, 0.9)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_engine_climbs_through_its_gears_and_back() {
        for (make, top) in [(Make::Car, 4), (Make::Motorcycle, 5)] {
            let mut e = Engine::default();
            let mut highest = 0.0f32;
            for i in 0..1200 {
                e.step(make, i as f32 * 0.05, 1.0, 1.0 / 60.0);
                highest = highest.max(e.rpm);
            }
            assert_eq!(e.gear, top, "{make:?}");
            assert!(highest < 9501.0 && highest > 3500.0, "{highest}");
            for i in (0..1200).rev() {
                e.step(make, i as f32 * 0.05, 0.0, 1.0 / 60.0);
            }
            assert_eq!(e.gear, 0);
            assert!(e.rpm < 1400.0, "{}", e.rpm);
        }
        let mut e = Engine::default();
        e.start();
        e.step(Make::Car, 0.0, 0.0, 0.1);
        let starting = e.gain();
        e.step(Make::Car, 0.0, 0.0, 2.0);
        assert!(starting < 0.1 && e.gain() > 0.2);
    }

    #[test]
    fn engine_loops_share_the_revs() {
        for rpm in [300.0, 820.0, 1500.0, 2600.0, 3500.0, 4700.0, 6600.0] {
            for load in [0.0, 0.4, 1.0] {
                let layers = car_layers("mote_hatch", rpm, load);
                let power: f32 = layers.iter().map(|l| l.gain * l.gain).sum();
                assert!((power - 1.0).abs() < 1e-3);
                assert!(layers.iter().all(|l| (0.77..=1.3).contains(&l.pitch)));
            }
        }
        let loudest = |l: &[Layer]| l.iter().copied().max_by(|a, b| a.gain.total_cmp(&b.gain)).unwrap().name;
        assert_eq!(loudest(&car_layers("vireo_coupe", 800.0, 0.0)), "idle_b");
        assert_eq!(loudest(&car_layers("mote_hatch", 4800.0, 1.0)), "on_high");
        assert_eq!(loudest(&car_layers("mote_hatch", 3600.0, 0.0)), "off_mid");
        assert_eq!(loudest(&motorcycle_layers(1250.0, 0.0)), "bike_idle");
        assert_eq!(loudest(&motorcycle_layers(9000.0, 1.0)), "bike_high");
    }

    #[test]
    fn boats_aircraft_and_the_army_have_their_own_voices() {
        let hum = |model, asked| voice(model, asked).0;
        for (model, asked, own) in [
            ("skerry_speedboat", "bike_low", "outboard"),
            ("harbour_rib", "bike_low", "outboard"),
            ("gannet_jetski", "bike_low", "jetski"),
            ("reed_airboat", "rotor", "airboat"),
            ("cormorant_trawler", "idle_b", "diesel"),
            ("harbour_patrol", "idle_b", "diesel"),
            ("tern_sloop", "water", "sail"),
            ("otter_rowboat", "water", "oars"),
        ] {
            assert_eq!((Make::of(model), hum(model, asked)), (Make::Boat, own));
            assert_eq!(voice(model, own), (own, 1.0));
        }
        for model in ["kestrel_heli", "osprey_heli", "plover_plane", "swift_stunt", "pelican_seaplane", "courier_twin", "drift_ultralight"]
        {
            assert_eq!(Make::of(model), Make::Aircraft, "{model}");
            assert!(!starts(model) && !has_radio(model));
        }
        assert!(starts("harbour_rib") && !starts("tern_sloop") && !starts("bicycle"));
        assert_eq!((Make::of("army_scout"), Make::of("police_saloon")), (Make::Car, Make::Car));
        assert!(Make::of("horse_pony") == Make::Horse && !starts("horse_pony") && !has_radio("horse_pony"));
        assert!(has_radio("mote_hatch") && !has_radio("army_truck"));
        assert_eq!((roll("army_tracked", 5.0).name, roll("army_truck", 5.0).name), ("tracks", "tyre_roll"));
        assert!(heavy_layer("army_scout", 3000.0).unwrap().pitch > heavy_layer("army_tracked", 3000.0).unwrap().pitch);
        assert_eq!((far_share(20.0), far_share(300.0)), (0.0, 1.0));
    }

    #[test]
    fn the_rescue_services_are_told_apart_by_ear() {
        let names = ["police_saloon", "ambulance_van", "fire_engine", "tow_truck"].map(|m| siren(m, 1.0).0);
        assert_eq!(names, ["siren", "siren_hospital", "siren_fire", BEEPER]);
        let fire: Vec<f32> = (0..50).map(|i| siren("fire_engine", i as f64 * 0.1).1).collect();
        assert!(fire.iter().all(|p| (0.69..=1.31).contains(p)) && fire.iter().any(|p| *p > 1.25) && fire.iter().any(|p| *p < 0.75));
        assert!(heavy_layer("fire_engine", 2000.0).unwrap().pitch < heavy_layer("tow_truck", 2000.0).unwrap().pitch);
        assert!(heavy_layer("ambulance_van", 2000.0).is_none());
        assert_eq!((horn("fire_engine"), horn("tow_truck").0), (("horn_deep", 0.62, 1.0), "horn_deep"));
        assert_eq!([horn("tallow_city").0, horn("tallow_sprint").0, horn("bobbin_city").0], ["bike_bell", "bike_bell", "horn_high"]);
    }

    #[test]
    fn tyres_squeal_only_when_they_slide() {
        let forward = Vec3::Z * 20.0;
        assert_eq!(skid(forward, 0.0, 1.0, false, 0.0), 0.0);
        let sideways = skid(forward, 0.6, 0.0, false, 0.0);
        assert!(sideways > 0.9, "{sideways}");
        assert!(skid(forward, 0.6, 0.0, false, 1.0) < 0.35);
        assert!(skid(forward, 0.0, 0.0, true, 0.0) > 0.7);
    }
}
