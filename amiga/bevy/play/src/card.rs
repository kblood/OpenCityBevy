//! The picture on the screen of an Amiga: drawn by a 3D card through minigl.library, or by the processor if there is none.
//! Keys and mouse come from the same window.

use crate::{draw::every_model, progress::Progress};
use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
        mouse::{MouseButtonInput, MouseMotion},
    },
    prelude::*,
};
use oc_amiga_render::{city::City, fixed::Sines, front, front::Front, gl::Scene, overlay::Overlay};
use oc_minigl::{
    minigl::{MiniGl, Way, Wish},
    stage::{Event, Stage},
};

pub struct Card {
    pub gl: MiniGl,
    /// Of the city, by day or by night.
    scene: Scene,
    night: bool,
}

fn scene(city: &mut City, night: bool, gl: &mut MiniGl) -> Scene {
    let all = every_model(city);
    let now = std::mem::replace(&mut city.movers, all);
    let scene = Scene::new(city, night, gl);
    city.movers = now;
    scene
}

impl Card {
    pub fn open([width, height]: [i32; 2], city: &mut City) -> Result<Card, String> {
        let mut gl = MiniGl::open(&Wish { width, height, depth: 16, way: Way::Ours, window: false, wait: 0, input: true })?;
        Ok(Card { scene: scene(city, false, &mut gl), gl, night: false })
    }

    pub fn draw(&mut self, city: &mut City, view: &front::View, front: &Front, sines: &Sines, over: &mut Overlay) {
        let night = view.eye.night;
        if std::mem::replace(&mut self.night, night) != night {
            self.scene = scene(city, night, &mut self.gl);
        }
        self.scene.draw(city, view, front, sines, Some(over), &mut self.gl);
    }
}

pub fn show(stage: &Stage, pixels: &[u8], [w, h]: [i32; 2], palette: &[u8]) {
    let colours = std::array::from_fn(|i| u32::from_be_bytes([0, palette[i * 3], palette[i * 3 + 1], palette[i * 3 + 2]]));
    stage.show(pixels, w, h, &colours);
}

/// The key that lies at the same place on a PC's keyboard.
fn key(code: u8) -> Option<KeyCode> {
    use KeyCode::*;
    #[rustfmt::skip]
    const ROWS: [(u8, &[KeyCode]); 7] = [
        (0x00, &[Backquote, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0, Minus, Equal]),
        (0x10, &[KeyQ, KeyW, KeyE, KeyR, KeyT, KeyY, KeyU, KeyI, KeyO, KeyP, BracketLeft, BracketRight]),
        (0x20, &[KeyA, KeyS, KeyD, KeyF, KeyG, KeyH, KeyJ, KeyK, KeyL, Semicolon, Quote]),
        (0x31, &[KeyZ, KeyX, KeyC, KeyV, KeyB, KeyN, KeyM, Comma, Period, Slash]),
        (0x40, &[Space, Backspace, Tab, NumpadEnter, Enter, Escape, Delete]),
        (0x4C, &[ArrowUp, ArrowDown, ArrowRight, ArrowLeft, F1, F2, F3, F4, F5, F6, F7, F8, F9, F10]),
        (0x60, &[ShiftLeft, ShiftRight, CapsLock, ControlLeft, AltLeft, AltRight, SuperLeft, SuperRight]),
    ];
    ROWS.iter().rev().find(|r| r.0 <= code).and_then(|(first, keys)| keys.get((code - first) as usize).copied())
}

/// Hands the window's keys and mouse to the game. A bot plays without them, and Escape then ends the run.
pub fn hands(
    picture: Res<crate::draw::Picture>,
    progress: Res<Progress>,
    bot: Option<Res<opencity_bevy::bot::Bot>>,
    mut keys: MessageWriter<KeyboardInput>,
    mut buttons: MessageWriter<MouseButtonInput>,
    mut mouse: MessageWriter<MouseMotion>,
    mut exit: MessageWriter<AppExit>,
) {
    let window = Entity::PLACEHOLDER;
    let state = |down| if down { ButtonState::Pressed } else { ButtonState::Released };
    let mut moved = Vec2::ZERO;
    for event in picture.stage().map(Stage::events).unwrap_or_default() {
        match event {
            Event::Key(0x45, true) if bot.is_some() => {
                progress.say("ended with Escape");
                exit.write(AppExit::Success);
            }
            _ if bot.is_some() => {}
            Event::Key(code, down) => {
                if let Some(key_code) = key(code) {
                    let logical_key = Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified);
                    keys.write(KeyboardInput { key_code, logical_key, state: state(down), text: None, repeat: false, window });
                }
            }
            Event::Button(n, down) => {
                let button = [MouseButton::Left, MouseButton::Right, MouseButton::Middle][n as usize % 3];
                buttons.write(MouseButtonInput { button, state: state(down), window });
            }
            Event::Moved(x, y) => moved += Vec2::new(x as f32, y as f32),
            Event::Active(_) => {}
        }
    }
    if moved != Vec2::ZERO {
        mouse.write(MouseMotion { delta: moved });
    }
}
