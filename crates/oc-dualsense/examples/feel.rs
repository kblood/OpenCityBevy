//! Goes through the pad's effects, two seconds each, with the name of each in the console, then leaves the pad at rest.
//! Run it with a DualSense plugged in: `cargo run -p oc-dualsense --example feel --features hid`.
//! It stops by itself after about forty seconds whatever happens, and it writes to nothing but a DualSense.
//! The engine, the passing lorry and the gun go through the fine-haptics mixer, as plain motors: the voice coils need the sound device,
//! which the game opens and this example does not.

use oc_dualsense::{
    device::Pad,
    feel::{Hand, Level, Pulse, Scene, Weapon, output},
    haptic::{self, Engine, Passing, World, limit, raw, scaled},
    report::Output,
    trigger::Trigger,
};
use std::{
    thread,
    time::{Duration, Instant},
};

/// The whole run may not take longer than this.
const LIMIT: Duration = Duration::from_secs(40);
const STEP: Duration = Duration::from_secs(2);

/// The world as the mixer hears it, as plain motors (the Bluetooth way), at the full controller feel.
fn mixed(w: &World) -> Output {
    let (weak, strong) = haptic::motors(&scaled(limit(raw(w)), 1.0));
    Output { weak, strong, ..Output::REST }
}

fn main() {
    let mut pad = Pad::open();
    // A moment for the thread to find the pad.
    let found = Instant::now();
    while !pad.connected() && found.elapsed() < Duration::from_secs(3) {
        thread::sleep(Duration::from_millis(50));
    }
    if !pad.connected() {
        println!("No DualSense found: plug one in (USB, or paired over Bluetooth) and run this again.");
        return;
    }
    println!("DualSense found. Each effect runs for two seconds; the pad is left at rest at the end.");
    let started = Instant::now();
    let steps: Vec<(&str, Output)> = vec![
        ("light bar: normal blue, middle player light", Output { light: Some([0, 0, 255]), players: Some(0b00100), ..Output::REST }),
        ("light bar: red", Output { light: Some([255, 0, 0]), players: Some(0b00100), ..Output::REST }),
        ("light bar: police flash (red then blue)", Output { light: Some([255, 0, 0]), players: Some(0b00100), ..Output::REST }),
        ("right trigger: a rifle's click", Output { right: Trigger::Weapon { start: 3, end: 7, strength: 5 }, ..Output::REST }),
        ("right trigger: a pistol's click", Output { right: Trigger::Weapon { start: 3, end: 7, strength: 4 }, ..Output::REST }),
        ("right trigger: springy, as the accelerator", Output { right: Trigger::Feedback { zone: 6, strength: 2 }, ..Output::REST }),
        ("left trigger: firmer, as the brake", Output { left: Trigger::Feedback { zone: 4, strength: 4 }, ..Output::REST }),
        (
            "right trigger: buzzing at 30 hertz",
            Output { right: Trigger::Vibration { zone: 0, amplitude: 4, frequency: 30 }, ..Output::REST },
        ),
        ("weak motor: a shot from a pistol", Output { weak: 51, strong: 115, ..Output::REST }),
        ("strong motor: a crash", Output { weak: 120, strong: 200, ..Output::REST }),
        ("both motors: a heartbeat at low health", Output { weak: 20, strong: 80, ..Output::REST }),
        (
            "engine idling (the mixer, as motors)",
            mixed(&World { engine: Some(Engine { revs: 0.05, load: 0.1, ..Engine::default() }), ..World::default() }),
        ),
        (
            "engine at the top, under load",
            mixed(&World { engine: Some(Engine { revs: 1.0, load: 1.0, ..Engine::default() }), ..World::default() }),
        ),
        (
            "engine hurt and stumbling on the last of the fuel",
            mixed(&World { engine: Some(Engine { revs: 0.5, load: 0.6, damage: 0.8, low_fuel: true, shift: 0.0 }), ..World::default() }),
        ),
        (
            "a lorry passing on the right, 3 metres off at 15 metres a second",
            mixed(&World { passing: Some(Passing { distance: 3.0, speed: 15.0, heavy: true, lateral: 6.0 }), ..World::default() }),
        ),
        (
            "a car passing on the left, 5 metres off",
            mixed(&World { passing: Some(Passing { distance: 5.0, speed: 12.0, heavy: false, lateral: -5.0 }), ..World::default() }),
        ),
        ("a shotgun's shot, at the same moment as its click", mixed(&World { shot: 1.0, ..World::default() })),
    ];
    for (name, o) in steps {
        if started.elapsed() > LIMIT {
            println!("Time is up.");
            break;
        }
        println!("{name}");
        pad.set(o);
        thread::sleep(STEP);
    }
    // One step through the game's own feel function, the way the game sends it.
    let scene = Scene { hand: Some(Hand { weapon: Some(Weapon::Pistol), loaded: 6 }), health: 1.0, ..Scene::default() };
    println!("a pistol in the hand, loaded: the feel as the game would send it");
    pad.set(output(&scene, Level::Full, true, true, &[(Pulse { weak: 0.2, strong: 0.45, seconds: 0.07 }, 0.0)], 0.01, 1.0));
    thread::sleep(STEP);
    println!("Done: the pad goes back to rest, with its own lights.");
    pad.set(Output::REST);
    thread::sleep(Duration::from_millis(200));
    drop(pad);
}
