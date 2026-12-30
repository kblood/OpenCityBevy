//! What the pad feels like, as pure functions of what the game knows. Quiet rather than loud: a trigger pushes back a little, a motor
//! buzzes for a tenth of a second, and nothing is felt at all when there is nothing to tell. The table with reasons is in
//! `docs/DUALSENSE.md`.

use crate::{
    report::{NORMAL_PLAYERS, Output},
    trigger::Trigger,
};

/// The setting "Adaptive triggers": off, light (softer resistance, no kick in the triggers) or full.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    Off,
    Light,
    #[default]
    Full,
}

/// A gun in the hand, by its kind, which sets how the trigger clicks and how hard it kicks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weapon {
    Pistol,
    Rifle,
    Shotgun,
    /// Fires for as long as the trigger is held: no click, a buzz at the rate of fire instead.
    Automatic,
}

impl Weapon {
    /// By the weapon's id. Bare hands, smoke cans and flares are no weapon (`None`): nothing pushes back for them.
    pub fn of(id: &str) -> Option<Weapon> {
        match id {
            "" | "smoke" | "flare" => None,
            id if id.contains("shot") => Some(Weapon::Shotgun),
            id if id.contains("auto") || id.contains("machine") || id.contains("lmg") => Some(Weapon::Automatic),
            id if id.contains("rifle") || id.contains("carbine") || id.contains("smg") => Some(Weapon::Rifle),
            _ => Some(Weapon::Pistol),
        }
    }

    /// The click's strength, 1 to 8. The automatic has no click: it buzzes (see `triggers`).
    fn click(self) -> u8 {
        match self {
            Weapon::Pistol | Weapon::Automatic => 4,
            Weapon::Rifle => 5,
            Weapon::Shotgun => 7,
        }
    }

    /// The kick of one shot in the hand: weak and strong motor (0 to 1), and seconds. Each shot is a thump in the grip, at the
    /// moment of the shot.
    pub fn kick(self) -> Pulse {
        match self {
            Weapon::Pistol => Pulse { weak: 0.2, strong: 0.45, seconds: 0.07 },
            Weapon::Rifle => Pulse { weak: 0.25, strong: 0.55, seconds: 0.08 },
            Weapon::Shotgun => Pulse { weak: 0.4, strong: 0.9, seconds: 0.16 },
            Weapon::Automatic => Pulse { weak: 0.15, strong: 0.3, seconds: 0.05 },
        }
    }
}

/// On foot: the gun in the hand, if any, and how many rounds are loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hand {
    pub weapon: Option<Weapon>,
    pub loaded: u32,
}

/// In a car on its wheels: the pedals (0 to 1), and whether the engine is off (no fuel, or nobody has started it) or the car is wrecked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive {
    pub throttle: f32,
    pub brake: f32,
    pub engine_off: bool,
    pub wrecked: bool,
}

/// What the game knows about the player at this moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scene {
    pub hand: Option<Hand>,
    pub drive: Option<Drive>,
    /// Health, 0 to 1 of full.
    pub health: f32,
    /// Police who see the player, with at least one star.
    pub wanted: bool,
}

/// One short shake of the motors, from `started` seconds on the clock, lasting `seconds`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pulse {
    pub weak: f32,
    pub strong: f32,
    pub seconds: f32,
}

/// The motors of the pulses that are still going at `now`, the strongest of them: they would add up in the pad.
/// `started` is when each began on the same clock as `now`.
pub fn motors(pulses: &[(Pulse, f32)], now: f32) -> (u8, u8) {
    let mut weak = 0f32;
    let mut strong = 0f32;
    for &(p, started) in pulses {
        if now >= started && now < started + p.seconds {
            weak = weak.max(p.weak);
            strong = strong.max(p.strong);
        }
    }
    (to_byte(weak), to_byte(strong))
}

fn to_byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The two triggers for this scene, at this setting. Light keeps springs at strength 2 or less and clicks at 3 or less.
pub fn triggers(scene: &Scene, level: Level) -> (Trigger, Trigger) {
    let (right, left) = match (scene.hand, scene.drive) {
        (_, Some(d)) if d.engine_off || d.wrecked => (Trigger::Off, Trigger::Off),
        (_, Some(_)) => (
            // The accelerator is lightly springy; the brake is firmer, and nothing more than that: no speed is known here yet.
            Trigger::Feedback { zone: 6, strength: 2 },
            Trigger::Feedback { zone: 4, strength: 4 },
        ),
        (Some(Hand { weapon: Some(w), loaded }), None) => {
            // An empty magazine is slack: the trigger goes loose, as a gun does when it clicks on nothing.
            let right = match (loaded, w) {
                (0, _) => Trigger::Off,
                (_, Weapon::Automatic) => Trigger::Vibration { zone: 3, amplitude: 4, frequency: 20 },
                _ => Trigger::Weapon { start: 3, end: 7, strength: w.click() },
            };
            (right, Trigger::Off)
        }
        _ => (Trigger::Off, Trigger::Off),
    };
    match level {
        Level::Off => (Trigger::Off, Trigger::Off),
        Level::Full => (right, left),
        Level::Light => (soften(right), soften(left)),
    }
}

fn soften(t: Trigger) -> Trigger {
    match t {
        Trigger::Feedback { zone, strength } => Trigger::Feedback { zone, strength: strength.min(2) },
        Trigger::Weapon { start, end, strength } => Trigger::Weapon { start, end, strength: strength.min(3) },
        Trigger::Vibration { zone, amplitude, frequency } => Trigger::Vibration { zone, amplitude: amplitude.min(2), frequency },
        other => other,
    }
}

/// The steady buzz of a bad state: a heartbeat when hurt. Silent above 30 per cent of health; a faster and stronger beat the lower it goes.
pub fn heartbeat(health: f32, now: f32) -> (u8, u8) {
    if health >= 0.3 {
        return (0, 0);
    }
    let low = ((0.3 - health.max(0.0)) / 0.3).clamp(0.0, 1.0);
    let bpm = 60.0 + 90.0 * low;
    let period = 60.0 / bpm;
    let phase = now.rem_euclid(period);
    let strong = if phase < 0.10 {
        0.5 * low
    } else if (0.18..0.26).contains(&phase) {
        0.3 * low
    } else {
        0.0
    };
    (to_byte(strong * 0.5), to_byte(strong))
}

/// The light bar: the colour of the player's health (blue while it is above half, then sliding to a dim red at no health), and,
/// when the police want the player and the setting for flashing lights allows it, red and blue flashes, one of each a second at most.
pub fn light(scene: &Scene, flashing_allowed: bool, now: f32) -> [u8; 3] {
    let base = health_light(scene.health);
    if !scene.wanted || !flashing_allowed {
        return base;
    }
    match now.rem_euclid(1.0) {
        p if p < 0.2 => [255, 0, 0],
        p if (0.5..0.7).contains(&p) => [0, 0, 255],
        _ => base,
    }
}

/// Blue at full health and below half it slides towards dim red: the pad shows how badly hurt the player is, without a word.
pub fn health_light(health: f32) -> [u8; 3] {
    let low = ((0.5 - health) / 0.5).clamp(0.0, 1.0);
    let mix = |from: f32, to: f32| (from + (to - from) * low).round() as u8;
    [mix(0.0, 160.0), 0, mix(255.0, 20.0)]
}

/// The whole output for this moment. `light_on` is the setting "Controller light"; off keeps the light normal. `feel` is the
/// setting "Controller feel", 0 to 1: it scales the motors and the trigger effects, and not the light.
pub fn output(scene: &Scene, level: Level, light_on: bool, flashing_allowed: bool, pulses: &[(Pulse, f32)], now: f32, feel: f32) -> Output {
    let k = feel.clamp(0.0, 1.0);
    let (right, left) = triggers(scene, level);
    let (mut weak, mut strong) = motors(pulses, now);
    let (w, s) = heartbeat(scene.health, now);
    weak = weak.max(w);
    strong = strong.max(s);
    Output {
        weak: (weak as f32 * k).round() as u8,
        strong: (strong as f32 * k).round() as u8,
        right: scale_trigger(right, k),
        left: scale_trigger(left, k),
        light: light_on.then(|| light(scene, flashing_allowed, now)),
        players: light_on.then_some(NORMAL_PLAYERS),
    }
}

/// A trigger effect at `k` of its strength: at 0 it is off, and any other effect keeps at least strength 1 so that it is felt.
fn scale_trigger(t: Trigger, k: f32) -> Trigger {
    if k <= 0.0 {
        return Trigger::Off;
    }
    let s = |v: u8| ((v as f32 * k).round() as u8).max(1);
    match t {
        Trigger::Feedback { zone, strength } => Trigger::Feedback { zone, strength: s(strength) },
        Trigger::Weapon { start, end, strength } => Trigger::Weapon { start, end, strength: s(strength) },
        Trigger::Vibration { zone, amplitude, frequency } => Trigger::Vibration { zone, amplitude: s(amplitude), frequency },
        Trigger::Off => Trigger::Off,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::NORMAL_LIGHT;

    fn foot(weapon: Option<Weapon>, loaded: u32) -> Scene {
        Scene { hand: Some(Hand { weapon, loaded }), health: 1.0, ..Scene::default() }
    }

    fn car(throttle: f32, brake: f32, engine_off: bool, wrecked: bool) -> Scene {
        Scene { drive: Some(Drive { throttle, brake, engine_off, wrecked }), health: 1.0, ..Scene::default() }
    }

    #[test]
    fn a_gun_clicks_and_an_empty_magazine_is_slack() {
        let (right, left) = triggers(&foot(Some(Weapon::Rifle), 12), Level::Full);
        assert_eq!((right, left), (Trigger::Weapon { start: 3, end: 7, strength: 5 }, Trigger::Off));
        assert_eq!(triggers(&foot(Some(Weapon::Rifle), 0), Level::Full).0, Trigger::Off);
        assert_eq!(triggers(&foot(None, 0), Level::Full).0, Trigger::Off, "bare hands push back at nothing");
    }

    #[test]
    fn a_stalled_or_wrecked_car_is_slack_and_the_pedals_push_back_while_it_runs() {
        assert_eq!(triggers(&car(0.5, 0.0, true, false), Level::Full), (Trigger::Off, Trigger::Off));
        assert_eq!(triggers(&car(0.5, 0.0, false, true), Level::Full), (Trigger::Off, Trigger::Off));
        let (accelerator, brake) = triggers(&car(0.0, 0.0, false, false), Level::Full);
        assert!(matches!(accelerator, Trigger::Feedback { strength: 2, .. }));
        assert!(matches!(brake, Trigger::Feedback { strength: 4, .. }));
    }

    #[test]
    fn an_automatic_buzzes_instead_of_clicking_and_each_kind_kicks_differently() {
        assert_eq!(Weapon::of("machine_gun"), Some(Weapon::Automatic));
        assert_eq!(Weapon::of("autorifle"), Some(Weapon::Automatic));
        assert_eq!(Weapon::of("rifle"), Some(Weapon::Rifle));
        assert!(matches!(triggers(&foot(Some(Weapon::Automatic), 30), Level::Full).0, Trigger::Vibration { .. }));
        assert!(matches!(triggers(&foot(Some(Weapon::Automatic), 30), Level::Light).0, Trigger::Vibration { amplitude: 2, .. }));
        let kicks = [Weapon::Pistol, Weapon::Rifle, Weapon::Shotgun, Weapon::Automatic].map(|w| w.kick().strong);
        assert!(kicks[2] > kicks[1] && kicks[1] > kicks[0] && kicks[0] > kicks[3], "shotgun > rifle > pistol > automatic");
    }

    #[test]
    fn light_halves_the_resistance_and_off_gives_nothing() {
        assert_eq!(triggers(&foot(Some(Weapon::Shotgun), 9), Level::Light).0, Trigger::Weapon { start: 3, end: 7, strength: 3 });
        assert_eq!(triggers(&foot(Some(Weapon::Shotgun), 9), Level::Off), (Trigger::Off, Trigger::Off));
    }

    #[test]
    fn the_heart_is_silent_until_thirty_per_cent_and_beats_faster_when_worse() {
        assert_eq!(heartbeat(0.31, 0.05), (0, 0));
        // Count the thumps: each beat has two (lub and dub), so 120 beats a minute is 12 thumps in three seconds.
        let beats = |health: f32| {
            let mut count = 0;
            let mut was = false;
            for i in 0..3000 {
                let on = heartbeat(health, i as f32 / 1000.0).1 > 0;
                if on && !was {
                    count += 1;
                }
                was = on;
            }
            count
        };
        let (hurt, worse) = (beats(0.1), beats(0.02));
        assert!((11..=13).contains(&hurt) && worse > hurt, "beats in three seconds: {hurt} and {worse}");
    }

    #[test]
    fn the_light_bar_shows_health_blue_when_well_and_red_when_near_death() {
        assert_eq!(health_light(1.0), NORMAL_LIGHT);
        assert_eq!(health_light(0.5), NORMAL_LIGHT);
        let (half, dying) = (health_light(0.25), health_light(0.0));
        assert!(half[0] > 0 && half[2] < 255, "sliding towards red at a quarter");
        assert!(dying[0] > half[0] && dying[2] < half[2] && dying[0] > dying[2], "red at no health: {dying:?}");
        // Police override the health colour in their flashes, and not between them.
        let hurt_and_wanted = Scene { wanted: true, health: 0.0, ..Scene::default() };
        assert_eq!(light(&hurt_and_wanted, true, 0.1), [255, 0, 0]);
        assert_eq!(light(&hurt_and_wanted, true, 0.4), health_light(0.0));
    }

    #[test]
    fn police_flash_at_most_twice_a_second_and_only_when_allowed() {
        let wanted = Scene { wanted: true, health: 1.0, ..Scene::default() };
        let mut flashes = 0;
        let mut last = NORMAL_LIGHT;
        for i in 0..1000 {
            let c = light(&wanted, true, i as f32 / 100.0);
            if c != last && c != NORMAL_LIGHT {
                flashes += 1;
            }
            last = c;
        }
        assert!(flashes <= 20, "{flashes} flashes in ten seconds");
        assert_eq!(light(&wanted, false, 0.1), NORMAL_LIGHT);
        assert_eq!(light(&Scene { health: 1.0, ..Scene::default() }, true, 0.1), NORMAL_LIGHT);
    }

    #[test]
    fn a_pulse_shakes_for_its_time_only_and_the_strongest_wins() {
        let pulses = [(Pulse { weak: 0.2, strong: 0.5, seconds: 0.1 }, 1.0), (Pulse { weak: 0.9, strong: 0.1, seconds: 0.5 }, 1.0)];
        assert_eq!(motors(&pulses, 1.05), (230, 128));
        assert_eq!(motors(&pulses, 1.6), (0, 0));
        assert_eq!(motors(&pulses, 0.5), (0, 0), "not before it began");
    }

    #[test]
    fn output_is_rest_when_nothing_is_going_on_and_the_light_is_handed_back_when_its_setting_is_off() {
        let o = output(&Scene { health: 1.0, ..Scene::default() }, Level::Full, true, true, &[], 3.0, 1.0);
        assert_eq!((o.weak, o.strong, o.right, o.left), (0, 0, Trigger::Off, Trigger::Off));
        assert_eq!(o.light, Some(NORMAL_LIGHT));
        let wanted = Scene { wanted: true, health: 1.0, ..Scene::default() };
        let off = output(&wanted, Level::Full, false, true, &[], 0.1, 1.0);
        assert_eq!((off.light, off.players), (None, None));
        assert_eq!(Output::REST, output(&Scene { health: 1.0, ..Scene::default() }, Level::Off, false, true, &[], 3.0, 1.0));
    }

    #[test]
    fn controller_feel_scales_the_motors_and_the_triggers_and_zero_is_rest() {
        let wanted = Scene { hand: Some(Hand { weapon: Some(Weapon::Shotgun), loaded: 4 }), wanted: true, health: 1.0, drive: None };
        let shot = [(Weapon::Shotgun.kick(), 0.0)];
        let full = output(&wanted, Level::Full, true, true, &shot, 0.05, 1.0);
        let half = output(&wanted, Level::Full, true, true, &shot, 0.05, 0.5);
        assert!(half.strong < full.strong && half.strong > 0, "half the thump");
        assert!(matches!(half.right, Trigger::Weapon { strength: 4, .. }), "half the click, at least 1");
        assert_eq!(half.light, full.light, "the light is not feel");
        let none = output(&wanted, Level::Full, true, true, &shot, 0.05, 0.0);
        assert_eq!((none.weak, none.strong, none.right, none.left), (0, 0, Trigger::Off, Trigger::Off));
    }
}
