//! The DualSense (PS5) pad: its adaptive triggers, its motors and its light bar, through `oc-dualsense`. It works only while a
//! DualSense is plugged in, over USB or Bluetooth; without one nothing here does anything and no HID device is written to.
//! Native builds only: the web build has no HID.

use crate::{
    game::Game,
    join::{feelmix, rumble},
};
use bevy::{prelude::*, window::PrimaryWindow};
use oc_contract::*;
use oc_dualsense::audio::Fine;
use oc_dualsense::{
    device::Pad,
    feel::{self, Drive, Hand, Level, Pulse, Scene, Surface, Weapon},
    haptic::Mix,
    report::Output,
};
use oc_hud::wants::{OnPad, Settings};

/// The open pad. Dropped at exit, which leaves it at rest and waits for its thread. There from the start, still empty: a resource that
/// comes later moves the order of all that comes after it, see `LATE` in `tests/same_run.rs`.
#[derive(Resource, Default)]
pub struct PadLink(Option<Pad>);

/// The pad's own audio device for the fine haptics, open only while "Fine vibration" is on. Dropped when it is off.
#[derive(Resource, Default)]
pub struct FinePad(pub Option<Fine>);

/// The motor pulses still going, each with the time it began on the clock of [`Time`].
#[derive(Resource, Default)]
pub struct Shakes(pub Vec<(Pulse, f32)>);

/// The ground the game's footsteps know, as the pad's kinds. Water and the bare ground are not roads, so a car on them is on a road.
fn surface(ground: oc_sound::steps::Ground) -> Surface {
    use oc_sound::steps::Ground;
    match ground {
        Ground::Pavement => Surface::Pavement,
        Ground::Grass => Surface::Grass,
        Ground::Wood => Surface::Wood,
        Ground::Road | Ground::Water => Surface::Road,
    }
}

fn pulse(f: rumble::Feel) -> Pulse {
    Pulse { weak: f.light, strong: f.heavy, seconds: f.seconds }
}

/// Opens the pad the first frame, whether or not a DualSense is there: the thread looks for one and says so.
pub fn open(mut pad: ResMut<PadLink>) {
    if pad.0.is_none() {
        pad.0 = Some(Pad::open());
    }
}

/// Why the pad and its coils must be quiet at once, this frame. Any one of them silences everything and drops what is queued.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quiet {
    /// The pause menu, a page or the map has the keys: the game stands still and so does the pad.
    pub paused: bool,
    /// The window is not in focus: nothing may go on shaking in the hands of a player who is looking elsewhere.
    pub unfocused: bool,
    /// Health is gone: a dead player feels nothing.
    pub dead: bool,
    /// No DualSense is there: the thread has nothing to write to, and a pad plugged in later starts from rest.
    pub unplugged: bool,
    /// No game is running (the title, loading): there is nothing to feel.
    pub no_game: bool,
}

impl Quiet {
    pub fn any(self) -> bool {
        self.paused || self.unfocused || self.dead || self.unplugged || self.no_game
    }
}

/// What this frame asks of the pad and of its coils.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub output: Output,
    /// The mix the coils play, or silence when the setting is off (the device is then let go).
    pub coils: Option<Mix>,
}

/// Decides this frame. When something is quiet, or the player has just left the car, the queued shakes are dropped, and when something
/// is quiet the pad gets the rest state and the coils are silent. Otherwise `normal` gives what the game asks, and the coils play the mix.
pub fn plan(quiet: Quiet, left_car: bool, fine_on: bool, coils: Mix, shakes: &mut Shakes, normal: impl FnOnce(&Shakes) -> Output) -> Plan {
    if quiet.any() || left_car {
        shakes.0.clear();
    }
    let output = if quiet.any() { Output::REST } else { normal(shakes) };
    let coils = fine_on.then(|| if quiet.any() { Mix::default() } else { coils });
    Plan { output, coils }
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
    (healths, cars): (Query<&Health>, Query<(&Pedals, &Vehicle, &Body, Has<Stalled>, Has<Unstarted>)>),
    (town, mut fine): (Option<Res<Town>>, ResMut<FinePad>),
    (windows, mut driving): (Query<&Window, With<PrimaryWindow>>, ResMut<Driving>),
) {
    let Some(pad) = pad.0.as_mut() else {
        link.connected = false;
        shakes.0.clear();
        silence(&mut fine);
        return;
    };
    let now = time.elapsed_secs();
    link.connected = pad.connected();
    let game = game.as_deref();
    let in_car = game.is_some_and(|g| g.at_wheel.is_some());
    // Leaving the car drops what is still going in the hands: the kick of the last shot, the crash.
    let left_car = driving.0 && !in_car;
    driving.0 = in_car;
    let health = game.and_then(|g| healths.get(g.me).ok()).map(|h| if h.full > 0.0 { (h.now / h.full).clamp(0.0, 1.0) } else { 1.0 });
    let quiet = Quiet {
        paused: pressed.as_deref().is_some_and(|p| p.focus == Focus::Paused),
        unfocused: !windows.single().map(|w| w.focused).unwrap_or(true),
        dead: health.is_some_and(|h| h <= 0.0),
        unplugged: !link.connected,
        no_game: game.is_none(),
    };
    // The motors of the hits this frame, with the same thresholds as the pad's own rumble. Only while the pad is in use and nothing is quiet.
    match game {
        Some(game) if on_pad.0 && settings.rumble && !quiet.any() => {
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
        }
        _ => {
            crashes.clear();
            wounds.clear();
            shots.clear();
        }
    }
    shakes.0.retain(|(p, t)| now < t + p.seconds);

    let level = match settings.adaptive {
        0 => Level::Off,
        1 => Level::Light,
        _ => Level::Full,
    };
    let fine_on = settings.fine;
    let plan = plan(quiet, left_car, fine_on, mixed.mix, &mut shakes, |shakes| {
        // `game` is present here: `no_game` is one of the quiet reasons.
        let Some(game) = game else { return Output::REST };
        let on_foot = game.driving.is_none();
        let hand = on_foot.then(|| {
            let h = held.as_deref();
            Hand { weapon: h.and_then(|h| Weapon::of(&h.weapon)), loaded: h.map_or(0, |h| h.loaded) }
        });
        // Wrecked: the car's shape is 1 when new and 0 when it is done for.
        let drive = game.at_wheel.and_then(|car| cars.get(car).ok()).map(|(pedals, vehicle, body, stalled, unstarted)| {
            let speed = body.velocity.length();
            let brake = (-pedals.drive).max(0.0);
            Drive {
                throttle: pedals.drive.max(0.0),
                brake,
                engine_off: stalled || unstarted,
                wrecked: vehicle.shape <= 0.2,
                speed,
                // The game has no wheels to lock: hard braking at speed, or the handbrake at speed, is taken as the wheels locking.
                locked: speed > 6.0 && (brake >= 0.9 || pedals.handbrake),
                surface: town.as_ref().map_or(Surface::Road, |t| surface(oc_sound::steps::ground(&t.city, body.at))),
            }
        });
        let scene = Scene { hand, drive, health: health.unwrap_or(1.0), wanted: wanted.is_some_and(|w| w.stars > 0 && w.seen) };
        // The mix of the world (engine, traffic, road, rotor, thunder, blasts, steps) is one more pulse, as long as this frame.
        let mut pulses = shakes.0.clone();
        if on_pad.0 && settings.rumble {
            let (light, heavy) = mixed.motors;
            pulses.push((Pulse { weak: light as f32 / 255.0, strong: heavy as f32 / 255.0, seconds: 0.1 }, now));
        }
        feel::output(&scene, level, settings.controller_light, !settings.no_flash, &pulses, now, settings.feel as f32 / 10.0)
    });
    pad.set(plan.output);
    // The voice coils play on the pad's own audio device, only while the setting is on; the device is let go when it is off.
    match plan.coils {
        Some(coils) => fine.0.get_or_insert_with(Fine::open).set(coils),
        None => fine.0 = None,
    }
}

/// Nothing to play: the coils go quiet at once, and the device stays open only while the setting is on.
fn silence(fine: &mut FinePad) {
    if let Some(f) = fine.0.as_ref() {
        f.set(Default::default());
    }
}

/// Closing the game: the pad goes back to its own lights and loose triggers, and the coils are let go. Dropping the pad leaves it at
/// rest and waits for its thread.
pub fn close(pad: &mut PadLink, fine: &mut FinePad) {
    silence(fine);
    fine.0 = None;
    pad.0 = None;
}

/// At exit the pad goes back to its own lights and loose triggers: the link is dropped, which waits for the thread to write that.
pub fn leave(mut exits: MessageReader<AppExit>, mut pad: ResMut<PadLink>, mut fine: ResMut<FinePad>) {
    if exits.read().next().is_some() {
        close(&mut pad, &mut fine);
    }
}

/// Whether the last frame had the player in a car at the wheel: leaving it drops what is still going in the hands.
#[derive(Resource, Default)]
pub struct Driving(pub bool);

pub struct DualSenseJoin;

impl Plugin for DualSenseJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PadLink>()
            .init_resource::<Shakes>()
            .init_resource::<FinePad>()
            .init_resource::<Driving>()
            .add_systems(Update, open)
            .add_systems(Update, drive.in_set(Phase::Show).before(rumble::rumble))
            .add_systems(Last, leave);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pad as the game last asked, read back from the fake pad's receiver.
    fn said(pad: &mut Pad, rx: &std::sync::mpsc::Receiver<Output>, o: Output) -> Output {
        pad.set(o);
        rx.recv_timeout(std::time::Duration::from_secs(5)).expect("the pad was told")
    }

    /// A shake going in the hands, and the plan for one frame with the given quiet reasons.
    fn shaking(quiet: Quiet, left_car: bool) -> (Plan, Shakes) {
        let mut shakes = Shakes(vec![(Pulse { weak: 1.0, strong: 1.0, seconds: 5.0 }, 0.0)]);
        let plan = plan(quiet, left_car, true, Mix::default(), &mut shakes, |_| Output { weak: 200, ..Output::REST });
        (plan, shakes)
    }

    #[test]
    fn with_the_pad_in_use_the_game_asks_for_its_own_output() {
        let (mut pad, rx) = Pad::fake();
        let (plan, shakes) = shaking(Quiet::default(), false);
        assert_eq!(plan.output.weak, 200);
        assert_eq!(said(&mut pad, &rx, plan.output).weak, 200);
        assert_eq!(shakes.0.len(), 1, "a shake still going stays while the game is in hand");
    }

    #[test]
    fn paused_the_pad_goes_to_rest_and_the_shakes_stop() {
        let (mut pad, rx) = Pad::fake();
        let (plan, shakes) = shaking(Quiet { paused: true, ..Quiet::default() }, false);
        assert_eq!(said(&mut pad, &rx, plan.output), Output::REST);
        assert!(shakes.0.is_empty());
    }

    #[test]
    fn a_lost_window_focus_stops_the_pad_at_once() {
        let (mut pad, rx) = Pad::fake();
        let (plan, shakes) = shaking(Quiet { unfocused: true, ..Quiet::default() }, false);
        assert_eq!(said(&mut pad, &rx, plan.output), Output::REST);
        assert!(shakes.0.is_empty());
    }

    #[test]
    fn dying_stops_the_pad_at_once() {
        let (mut pad, rx) = Pad::fake();
        let (plan, shakes) = shaking(Quiet { dead: true, ..Quiet::default() }, false);
        assert_eq!(said(&mut pad, &rx, plan.output), Output::REST);
        assert!(shakes.0.is_empty());
    }

    #[test]
    fn leaving_the_car_stops_what_is_going_in_the_hands() {
        let (mut pad, rx) = Pad::fake();
        let (plan, shakes) = shaking(Quiet::default(), true);
        assert_eq!(plan.output.weak, 200, "the pad is still in use, only the shakes go");
        assert_eq!(said(&mut pad, &rx, plan.output).weak, 200);
        assert!(shakes.0.is_empty());
    }

    #[test]
    fn unplugging_the_pad_stops_it_and_its_coils_at_once() {
        let (mut pad, rx) = Pad::fake();
        let (plan, shakes) = shaking(Quiet { unplugged: true, ..Quiet::default() }, false);
        assert_eq!(said(&mut pad, &rx, plan.output), Output::REST);
        assert!(shakes.0.is_empty());
        assert_eq!(plan.coils, Some(Mix::default()), "the coils are silent too");
    }

    #[test]
    fn closing_the_game_leaves_the_pad_at_rest_and_the_coils_let_go() {
        let (pad, rx) = Pad::fake();
        let mut link = PadLink(Some(pad));
        let mut fine = FinePad(None);
        close(&mut link, &mut fine);
        assert!(link.0.is_none() && fine.0.is_none());
        let told: Vec<Output> = rx.iter().collect();
        assert_eq!(told.last(), Some(&Output::REST), "the last thing the pad hears is the rest state");
    }

    #[test]
    fn a_crash_becomes_a_pulse_with_the_motors_the_same_way_round() {
        let f = rumble::crash(20.0).unwrap();
        let p = pulse(f);
        assert_eq!((p.weak, p.strong, p.seconds), (f.light, f.heavy, f.seconds));
        assert!(p.strong > p.weak, "the strong motor is the heavy one");
    }
}
