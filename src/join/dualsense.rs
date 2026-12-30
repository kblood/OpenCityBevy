//! The DualSense (PS5) pad: its adaptive triggers, its motors and its light bar, through `oc-dualsense`. It works only while a
//! DualSense is plugged in, over USB or Bluetooth; without one nothing here does anything and no HID device is written to.
//! Native builds only: the web build has no HID.

use crate::{
    game::Game,
    join::{feelmix, rumble},
};
use bevy::prelude::*;
use oc_contract::*;
use oc_dualsense::{
    device::Pad,
    feel::{self, Drive, Hand, Level, Pulse, Scene, Weapon},
    report::Output,
};
use oc_hud::wants::{OnPad, Settings};

/// The open pad. Dropped at exit, which leaves it at rest and waits for its thread. There from the start, still empty: a resource that
/// comes later moves the order of all that comes after it, see `LATE` in `tests/same_run.rs`.
#[derive(Resource, Default)]
pub struct PadLink(Option<Pad>);

/// The motor pulses still going, each with the time it began on the clock of [`Time`].
#[derive(Resource, Default)]
pub struct Shakes(pub Vec<(Pulse, f32)>);

fn pulse(f: rumble::Feel) -> Pulse {
    Pulse { weak: f.light, strong: f.heavy, seconds: f.seconds }
}

/// Opens the pad the first frame, whether or not a DualSense is there: the thread looks for one and says so.
pub fn open(mut pad: ResMut<PadLink>) {
    if pad.0.is_none() {
        pad.0 = Some(Pad::open());
    }
}

/// Each frame: what the game knows, as the pad should feel it. Sends only a change (the pad keeps the last one).
pub fn drive(
    time: Res<Time>,
    game: Option<Res<Game>>,
    settings: Res<Settings>,
    on_pad: Res<OnPad>,
    pressed: Option<Res<Pressed>>,
    held: Option<Res<Held>>,
    wanted: Option<Res<Wanted>>,
    mut pad: ResMut<PadLink>,
    mut link: ResMut<DualSense>,
    mut shakes: ResMut<Shakes>,
    mixed: Res<feelmix::Feel>,
    (mut crashes, mut wounds, mut shots): (MessageReader<Crash>, MessageReader<Hurt>, MessageReader<Fired>),
    healths: Query<&Health>,
    cars: Query<(&Pedals, &Vehicle, Has<Stalled>, Has<Unstarted>)>,
) {
    let Some(pad) = pad.0.as_mut() else {
        link.connected = false;
        return;
    };
    let now = time.elapsed_secs();
    link.connected = pad.connected();
    let Some(game) = game.as_deref() else {
        crashes.clear();
        wounds.clear();
        shots.clear();
        pad.set(Output::REST);
        return;
    };
    // The motors of the hits this frame, with the same thresholds as the pad's own rumble. Only while the pad is in use, as before.
    if on_pad.0 && settings.rumble {
        let mine = |c: &&Crash| game.at_wheel.is_some_and(|m| c.car == m || c.other == Some(m));
        for c in crashes.read().filter(mine) {
            if let Some(f) = rumble::crash(c.speed) {
                shakes.0.push((pulse(f), now));
            }
        }
        for h in wounds.read().filter(|h| h.who == game.me) {
            if let Some(f) = rumble::hurt(h.amount) {
                shakes.0.push((pulse(f), now));
            }
        }
        for _ in shots.read().filter(|f| f.by == game.me) {
            let kick = held.as_deref().and_then(|h| Weapon::of(&h.weapon)).map(Weapon::kick);
            shakes.0.push((kick.unwrap_or_else(|| pulse(rumble::SHOT)), now));
        }
    } else {
        crashes.clear();
        wounds.clear();
        shots.clear();
    }
    shakes.0.retain(|(p, t)| now < t + p.seconds);

    let level = match settings.adaptive {
        0 => Level::Off,
        1 => Level::Light,
        _ => Level::Full,
    };
    let paused = pressed.is_some_and(|p| p.focus == Focus::Paused);
    let output = if paused {
        Output::REST
    } else {
        let on_foot = game.driving.is_none();
        let hand = on_foot.then(|| {
            let h = held.as_deref();
            Hand { weapon: h.and_then(|h| Weapon::of(&h.weapon)), loaded: h.map_or(0, |h| h.loaded) }
        });
        // Wrecked: the car's shape is 1 when new and 0 when it is done for.
        let drive = game.at_wheel.and_then(|car| cars.get(car).ok()).map(|(pedals, vehicle, stalled, unstarted)| Drive {
            throttle: pedals.drive.max(0.0),
            brake: (-pedals.drive).max(0.0),
            engine_off: stalled || unstarted,
            wrecked: vehicle.shape <= 0.2,
        });
        let health = healths.get(game.me).map(|h| if h.full > 0.0 { (h.now / h.full).clamp(0.0, 1.0) } else { 1.0 }).unwrap_or(1.0);
        let scene = Scene { hand, drive, health, wanted: wanted.is_some_and(|w| w.stars > 0 && w.seen) };
        // The mix of the world (engine, traffic, road, rotor, thunder, blasts, steps) is one more pulse, as long as this frame.
        let mut pulses = shakes.0.clone();
        if on_pad.0 && settings.rumble {
            let (light, heavy) = mixed.motors;
            pulses.push((Pulse { weak: light as f32 / 255.0, strong: heavy as f32 / 255.0, seconds: 0.1 }, now));
        }
        feel::output(&scene, level, settings.controller_light, !settings.no_flash, &pulses, now, settings.feel as f32 / 10.0)
    };
    pad.set(output);
}

/// At exit the pad goes back to its own lights and loose triggers: the link is dropped, which waits for the thread to write that.
pub fn leave(mut exits: MessageReader<AppExit>, mut pad: ResMut<PadLink>) {
    if exits.read().next().is_some() {
        pad.0 = None;
    }
}

pub struct DualSenseJoin;

impl Plugin for DualSenseJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PadLink>()
            .init_resource::<Shakes>()
            .add_systems(Update, open)
            .add_systems(Update, drive.in_set(Phase::Show).before(rumble::rumble))
            .add_systems(Last, leave);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_becomes_a_pulse_with_the_motors_the_same_way_round() {
        let f = rumble::crash(20.0).unwrap();
        let p = pulse(f);
        assert_eq!((p.weak, p.strong, p.seconds), (f.light, f.heavy, f.seconds));
        assert!(p.strong > p.weak, "the strong motor is the heavy one");
    }
}
