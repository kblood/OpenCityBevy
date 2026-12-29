//! Goes through the pad's effects, two seconds each, with the name of each in the console, then leaves the pad at rest.
//! Run it with a DualSense plugged in: `cargo run -p oc-dualsense --example feel --features hid`.
//! It stops by itself after about twenty seconds whatever happens, and it writes to nothing but a DualSense.

use oc_dualsense::{
    device::Pad,
    feel::{Level, Pulse, Scene, Weapon, Hand, Drive, output},
    report::Output,
    trigger::Trigger,
};
use std::{thread, time::{Duration, Instant}};

/// The whole run may not take longer than this.
const LIMIT: Duration = Duration::from_secs(20);
const STEP: Duration = Duration::from_secs(2);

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
        ("right trigger: buzzing at 30 hertz", Output { right: Trigger::Vibration { zone: 0, amplitude: 4, frequency: 30 }, ..Output::REST }),
        ("weak motor: a shot from a pistol", Output { weak: 51, strong: 115, ..Output::REST }),
        ("strong motor: a crash", Output { weak: 120, strong: 200, ..Output::REST }),
        ("both motors: a heartbeat at low health", Output { weak: 20, strong: 80, ..Output::REST }),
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
    // The same effects, computed by the game's own functions, for a last check of the whole picture.
    let scene = Scene { hand: Some(Hand { weapon: Some(Weapon::Pistol), loaded: 6 }), health: 1.0, ..Scene::default() };
    println!("a pistol in the hand, loaded: the feel as the game would send it");
    pad.set(output(&scene, Level::Full, true, true, &[(Pulse { weak: 0.2, strong: 0.45, seconds: 0.07 }, 0.0)], 0.01));
    thread::sleep(STEP);
    let _ = Drive { throttle: 0.0, brake: 0.0, engine_off: false, wrecked: false };
    println!("Done: the pad goes back to rest, with its own lights."); 
    pad.set(Output::REST);
    thread::sleep(Duration::from_millis(200));
    drop(pad);
}
