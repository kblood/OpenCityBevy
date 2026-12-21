//! `--window-check [--out <dir>]`: starts the game with its real window for a few seconds, goes to borderless fullscreen and
//! back with F11, writes a picture and `window.json`, and quits. It is for test machines somebody is using, so it only runs on
//! a desktop that is not on the screen, never catches the mouse, and has a hard time limit of its own.

use crate::{game::Game, input::Controls, smoke};
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::{CursorGrabMode, CursorOptions, Monitor, PrimaryWindow, WindowMode},
};
use serde_json::{Value, json};
use std::{path::PathBuf, time::Duration};

/// Seconds after which the process ends whatever it is doing.
const HARD_LIMIT: u64 = 60;

/// The name of the desktop this thread draws on, or nothing when it is the one the user sees or cannot be told.
#[cfg(windows)]
fn hidden_desktop() -> Option<String> {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetThreadDesktop(thread: u32) -> *mut c_void;
        fn OpenInputDesktop(flags: u32, inherit: i32, access: u32) -> *mut c_void;
        fn CloseDesktop(desktop: *mut c_void) -> i32;
        fn GetUserObjectInformationW(object: *mut c_void, index: i32, info: *mut c_void, size: u32, needed: *mut u32) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
    }
    const NAME: i32 = 2;
    const READ_OBJECTS: u32 = 1;
    let name = |desktop: *mut c_void| {
        let mut text = [0u16; 256];
        // SAFETY: the buffer and its size in bytes belong together; a null or foreign handle makes the call fail.
        let ok = unsafe { GetUserObjectInformationW(desktop, NAME, text.as_mut_ptr().cast(), 512, std::ptr::null_mut()) } != 0;
        let end = text.iter().position(|c| *c == 0)?;
        (ok && end > 0).then(|| String::from_utf16_lossy(&text[..end]))
    };
    // SAFETY: plain queries; the handle of the thread's desktop is not to be closed, the opened one is closed once.
    unsafe {
        let own = name(GetThreadDesktop(GetCurrentThreadId()))?;
        let input = OpenInputDesktop(0, 0, READ_OBJECTS);
        let seen = if input.is_null() { None } else { name(input) };
        if !input.is_null() {
            CloseDesktop(input);
        }
        (!own.eq_ignore_ascii_case("default") && seen.is_some_and(|s| !s.eq_ignore_ascii_case(&own))).then_some(own)
    }
}

#[cfg(not(windows))]
fn hidden_desktop() -> Option<String> {
    None
}

/// Must be called before any window exists. Starts the clock of the hard limit.
pub fn allowed() -> Result<String, String> {
    let desktop = hidden_desktop().ok_or("--window-check only runs on a desktop that is not on the screen; no window was opened")?;
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(HARD_LIMIT));
        std::process::exit(4);
    });
    Ok(desktop)
}

/// In this mode the mouse stays free.
#[derive(Resource)]
pub struct FreeMouse;

pub struct WindowCheckPlugin {
    pub dir: PathBuf,
    pub desktop: String,
}

#[derive(Resource)]
struct Check {
    dir: PathBuf,
    desktop: String,
    /// Seconds since the game was ready, and which of `STEPS` are behind us.
    t: f32,
    step: usize,
    frames: u32,
    seen: Vec<Value>,
    mouse_caught: bool,
}

impl Plugin for WindowCheckPlugin {
    fn build(&self, app: &mut App) {
        let check = Check {
            dir: self.dir.clone(),
            desktop: self.desktop.clone(),
            t: 0.0,
            step: 0,
            frames: 0,
            seen: Vec::new(),
            mouse_caught: false,
        };
        // winit asks for the foreground with a made-up ALT key when a window says it is focused; this one never says so.
        app.insert_resource(FreeMouse).insert_resource(check).add_systems(First, steps).add_systems(
            PostUpdate,
            |mut w: Query<&mut Window>| {
                for mut window in &mut w {
                    if window.focused {
                        window.focused = false;
                    }
                }
            },
        );
    }
}

type MainWindow<'w, 's> = Single<'w, 's, (Entity, &'static Window, &'static CursorOptions), With<PrimaryWindow>>;

fn steps(
    time: Res<Time<Real>>,
    game: Option<Res<Game>>,
    controls: Option<Res<Controls>>,
    window: Option<MainWindow>,
    monitors: Query<&Monitor>,
    mut check: ResMut<Check>,
    mut keys: MessageWriter<KeyboardInput>,
    mut exit: MessageWriter<AppExit>,
    mut commands: Commands,
) {
    let (Some(game), Some(_), Some(window)) = (game, controls, window) else { return };
    if !game.ready {
        return;
    }
    let (entity, window, cursor) = window.into_inner();
    check.t += time.delta_secs();
    check.frames += 1;
    check.mouse_caught |= cursor.grab_mode != CursorGrabMode::None;
    let mut key = |state| {
        keys.write(KeyboardInput { key_code: KeyCode::F11, logical_key: Key::F11, state, text: None, repeat: false, window: entity });
    };
    let size = window.physical_size();
    let state = |name: &str| {
        let borderless = matches!(window.mode, WindowMode::BorderlessFullscreen(_));
        json!({ "at": name, "size": [size.x, size.y], "borderless": borderless, "scale": window.scale_factor() })
    };
    const TIMES: [f32; 7] = [2.0, 2.2, 5.0, 5.2, 7.5, 7.7, 9.0];
    if check.step >= TIMES.len() || check.t < TIMES[check.step] {
        return;
    }
    match check.step {
        0 => {
            check.seen.push(state("window"));
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(check.dir.join("window.png")));
        }
        1 | 3 => key(ButtonState::Pressed),
        2 => {
            key(ButtonState::Released);
            check.seen.push(state("fullscreen"));
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(check.dir.join("fullscreen.png")));
        }
        4 => key(ButtonState::Released),
        5 => check.seen.push(state("back")),
        6 => {
            let screens: Vec<[u32; 2]> = monitors.iter().map(|m| [m.physical_width, m.physical_height]).collect();
            let sizes: Vec<Value> = check.seen.iter().map(|s| s["size"].clone()).collect();
            let modes: Vec<bool> = check.seen.iter().map(|s| s["borderless"] == true).collect();
            let errors = smoke::errors();
            let checks = [
                ("window opens at 1280x720", sizes[0] == json!([1280, 720])),
                ("F11 fills the screen, borderless", modes[1] && screens.iter().any(|s| sizes[1] == json!(s))),
                ("F11 again brings the window back", !modes[0] && !modes[2] && sizes[2] == sizes[0]),
                ("the mouse was never caught", !check.mouse_caught),
                ("no errors", errors.is_empty()),
            ];
            let pass = checks.iter().all(|c| c.1);
            let report = json!({
                "schema": "opencity-bevy.window-check.v1", "pass": pass, "desktop": check.desktop, "screens": screens,
                "checks": checks.iter().map(|(name, ok)| json!({ "name": name, "ok": ok })).collect::<Vec<_>>(),
                "states": check.seen, "fps": check.frames as f32 / check.t, "errors": errors,
            });
            let written = std::fs::write(check.dir.join("window.json"), format!("{report:#}\n")).is_ok();
            exit.write(if pass && written { AppExit::Success } else { AppExit::from_code(1) });
        }
        _ => {}
    }
    check.step += 1;
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_desktop_on_the_screen_is_never_taken_for_a_hidden_one() {
        let found = super::hidden_desktop();
        println!("hidden desktop: {found:?}");
        assert!(found.is_none_or(|name| !name.eq_ignore_ascii_case("default")));
    }
}
