//! Keys, mouse and joystick of an Amiga for the game, which gets them as if they came from a window of Bevy's.

use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyCode, KeyboardFocusLost, KeyboardInput},
        mouse::{MouseButtonInput, MouseMotion, MouseScrollUnit, MouseWheel},
        touch::TouchPhase,
    },
    prelude::*,
};
use oc_contract::{Focus, Player, Pressed, Seated};
use opencity_bevy::game::Game;

/// Keys by their number on an Amiga keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Key(u8, bool),
    /// 0 left, 1 right, 2 middle.
    Button(u8, bool),
    /// To the right and down.
    Moved(i32, i32),
    /// The joystick as `ReadJoyPort` tells it, only typed.
    Stick(u32),
    /// Another window has the keys now. Only an Amiga tells it.
    #[cfg_attr(not(target_os = "amigaos"), allow(dead_code))]
    Left,
}
use self::Event::{Button, Key as Raw, Moved};

const ESCAPE: u8 = 0x45;
const RETURN: u8 = 0x44;
const SPACE: u8 = 0x40;
const SHIFT: u8 = 0x60;
const W: u8 = 0x11;
const E: u8 = 0x12;
const A: u8 = 0x20;
const S: u8 = 0x21;
const D: u8 = 0x22;
const F: u8 = 0x23;
const H: u8 = 0x25;
const UP: u8 = 0x4C;
const DOWN: u8 = 0x4D;
const RIGHT: u8 = 0x4E;
const LEFT: u8 = 0x4F;

/// The key that lies at the same place on a PC's keyboard.
fn key(code: u8) -> Option<KeyCode> {
    use KeyCode::*;
    #[rustfmt::skip]
    const ROWS: [(u8, &[KeyCode]); 11] = [
        (0x00, &[Backquote, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0, Minus, Equal, Backslash]),
        (0x0F, &[Numpad0, KeyQ, KeyW, KeyE, KeyR, KeyT, KeyY, KeyU, KeyI, KeyO, KeyP, BracketLeft, BracketRight]),
        (0x1D, &[Numpad1, Numpad2, Numpad3, KeyA, KeyS, KeyD, KeyF, KeyG, KeyH, KeyJ, KeyK, KeyL, Semicolon, Quote]),
        (0x2D, &[Numpad4, Numpad5, Numpad6]),
        (0x31, &[KeyZ, KeyX, KeyC, KeyV, KeyB, KeyN, KeyM, Comma, Period, Slash]),
        (0x3D, &[Numpad7, Numpad8, Numpad9, Space, Backspace, Tab, NumpadEnter, Enter, Escape, Delete]),
        (0x4C, &[ArrowUp, ArrowDown, ArrowRight, ArrowLeft]),
        // F1 and F2 are the wheel, see below.
        (0x52, &[F3, F4, F5, F6, F7, F8, F9, F10]),
        (0x5F, &[F11]),
        (0x60, &[ShiftLeft, ShiftRight, CapsLock, ControlLeft, AltLeft, AltRight, SuperLeft, SuperRight]),
        (0x68, &[]),
    ];
    ROWS.iter().rev().find(|r| r.0 <= code).and_then(|(first, keys)| keys.get((code - first) as usize).copied())
}

/// Few mice there have a wheel, which the game changes weapons with: F1 and F2 do it too. The other two numbers are a wheel's.
fn wheel(code: u8) -> Option<f32> {
    match code {
        0x50 | 0x7A => Some(1.0),
        0x51 | 0x7B => Some(-1.0),
        _ => None,
    }
}

/// A joystick, or a pad with more buttons, as keys and mouse.
#[derive(Default)]
struct Stick {
    held: Vec<Event>,
    menu: bool,
    /// Buttons that were down when a menu opened or closed. They say nothing until they are let go, or the button that chose
    /// "Save" would strike a blow as well.
    stale: u32,
}
impl Stick {
    /// `state` as `ReadJoyPort` tells it.
    fn read(&mut self, state: u32, menu: bool, seated: bool) -> Vec<Event> {
        if menu != self.menu {
            (self.menu, self.stale) = (menu, state & 0x00FE_0000);
        }
        self.stale &= state;
        let state = state & !self.stale;
        let is = |bit: u32| state >> bit & 1 != 0;
        // Right, left, down, up; then play, back, forward, green, yellow, red (the button of a joystick) and blue.
        let [right, left, down, up] = [0, 1, 2, 3].map(is);
        let [play, back, forward, green, yellow, red, blue] = [17, 18, 19, 20, 21, 22, 23].map(is);
        let mut now = Vec::new();
        let mut on = |yes: bool, e: Event| now.extend(yes.then_some(e));
        if menu {
            for (yes, code) in [(up, UP), (down, DOWN), (left, LEFT), (right, RIGHT), (red, RETURN), (blue || play, ESCAPE)] {
                on(yes, Raw(code, true));
            }
        } else {
            for (yes, code) in [(up, W), (down, S), (blue, F), (green, E), (play, ESCAPE)] {
                on(yes, Raw(code, true));
            }
            if seated {
                for (yes, code) in [(left, A), (right, D), (red, SPACE), (yellow, H)] {
                    on(yes, Raw(code, true));
                }
                on(forward, Button(0, true));
            } else {
                on(red, Button(0, true));
                on(yellow, Raw(SPACE, true));
                on(forward, Raw(SHIFT, true));
            }
            on(back, Button(1, true));
        }
        let up = |e: &Event| match *e {
            Raw(code, _) => Raw(code, false),
            Button(n, _) => Button(n, false),
            other => other,
        };
        let mut all: Vec<Event> = self.held.iter().filter(|e| !now.contains(e)).map(up).collect();
        all.extend(now.iter().filter(|e| !self.held.contains(e)));
        if !menu && !seated && left != right {
            // About a turn in five seconds.
            all.push(Moved(if left { -100 } else { 100 }, 0));
        }
        self.held = now;
        all
    }
}

/// For trying it without anybody at the keys: `turn event length`, by turns of the rules since the game was there.
#[derive(Clone, Copy, Debug)]
struct Typed {
    at: u32,
    what: Event,
    long: u32,
}

#[derive(Resource, Default)]
pub struct Hands {
    typed: Vec<Typed>,
    turn: u32,
    stick: Stick,
    /// What is in the joystick port, as last told.
    #[cfg(target_os = "amigaos")]
    kind: u32,
    /// Its buttons that `peek` saw since the last turn.
    #[cfg(target_os = "amigaos")]
    seen: u32,
}
impl Hands {
    /// `10:44,20:11*25,50:b0,60:m300/0`: at turn 10 Return, from turn 20 on W for 25 turns, then the left button, then the mouse
    /// 300 to the right. Numbers of keys are hexadecimal; with `*0` the key goes down and up within one turn. `jur*30` is the
    /// joystick up and to the right for 30 turns: `u`, `d`, `l`, `r`, `1` its red button and `2` the blue one.
    pub fn typing(list: &str) -> Option<Hands> {
        let one = |part: &str| -> Option<Typed> {
            let (at, what) = part.trim().split_once(':')?;
            let (what, long) = what.split_once('*').map_or(Some((what, 1)), |(w, n)| Some((w, n.parse().ok()?)))?;
            let what = if let Some(n) = what.strip_prefix('b') {
                Button(n.parse().ok()?, true)
            } else if let Some((x, y)) = what.strip_prefix('m').and_then(|m| m.split_once('/')) {
                Moved(x.parse().ok()?, y.parse().ok()?)
            } else if let Some(held) = what.strip_prefix('j') {
                let bit = |c| Some(1 << [('r', 0), ('l', 1), ('d', 2), ('u', 3), ('1', 22), ('2', 23)].iter().find(|b| b.0 == c)?.1);
                Event::Stick(held.chars().map(bit).sum::<Option<u32>>()?)
            } else {
                Raw(u8::from_str_radix(what, 16).ok()?, true)
            };
            Some(Typed { at: at.parse().ok()?, what, long })
        };
        Some(Hands { typed: list.split(',').map(one).collect::<Option<_>>()?, ..Hands::default() })
    }

    /// What is typed in this turn, and the joystick.
    fn typed(&mut self) -> (Vec<Event>, u32) {
        self.turn += 1;
        let mut stick = 0;
        let mut all = Vec::new();
        for t in &self.typed {
            if let Event::Stick(held) = t.what {
                stick |= if (t.at..t.at + t.long).contains(&self.turn) { held } else { 0 };
                continue;
            }
            if self.turn == t.at || matches!(t.what, Moved(..)) && (t.at..t.at + t.long).contains(&self.turn) {
                all.push(t.what);
            }
            if self.turn == t.at + t.long {
                match t.what {
                    Raw(code, _) => all.push(Raw(code, false)),
                    Button(n, _) => all.push(Button(n, false)),
                    _ => {}
                }
            }
        }
        (all, stick)
    }
}

/// Runs several times in a turn: a short press between two turns would be lost otherwise.
#[cfg(target_os = "amigaos")]
pub fn peek(mut hands: ResMut<Hands>, picture: Res<crate::draw::Picture>) {
    if let Some(stage) = picture.stage() {
        hands.seen |= stage.stick().0 & 0x00FE_0000;
    }
}

pub fn hands(
    mut hands: ResMut<Hands>,
    #[cfg(target_os = "amigaos")] (picture, progress): (Res<crate::draw::Picture>, Res<crate::progress::Progress>),
    bot: Option<Res<opencity_bevy::bot::Bot>>,
    (game, pressed): (Option<Res<Game>>, Res<Pressed>),
    seated: Query<(), (With<Player>, With<Seated>)>,
    mut keys: MessageWriter<KeyboardInput>,
    mut lost: MessageWriter<KeyboardFocusLost>,
    mut buttons: MessageWriter<MouseButtonInput>,
    mut mouse: MessageWriter<MouseMotion>,
    mut wheels: MessageWriter<MouseWheel>,
    mut exit: MessageWriter<AppExit>,
) {
    let (mut all, mut state) = (Vec::new(), 0);
    #[cfg(target_os = "amigaos")]
    if let Some(stage) = picture.stage() {
        all.extend(crate::card::events(stage));
        let kind;
        (state, kind) = stage.stick();
        state |= std::mem::take(&mut hands.seen);
        if kind != hands.kind {
            hands.kind = kind;
            progress
                .say(&format!("joystick port: {}", ["nothing", "a pad", "a mouse", "a joystick"].get(kind as usize).unwrap_or(&"unknown")));
        }
    }
    let loaded = game.is_some_and(|g| g.ready);
    if bot.is_some() || !loaded {
        // Escape ends a run of the bot, and the loading.
        if all.contains(&Raw(ESCAPE, true)) {
            #[cfg(target_os = "amigaos")]
            progress.say("ended with Escape");
            exit.write(AppExit::Success);
        }
        return;
    }
    // The left button of a joystick that nobody holds, and the like, say nothing.
    state &= 0x00FF_FFFF;
    let (typed, held) = hands.typed();
    state |= held;
    all.extend(hands.stick.read(state, pressed.focus != Focus::Game, !seated.is_empty()));
    all.extend(typed);

    let window = Entity::PLACEHOLDER;
    let state = |down| if down { ButtonState::Pressed } else { ButtonState::Released };
    let mut moved = Vec2::ZERO;
    for event in all {
        match event {
            Raw(code, down) => {
                if let Some(y) = wheel(code).filter(|_| down) {
                    wheels.write(MouseWheel { unit: MouseScrollUnit::Line, x: 0.0, y, window, phase: TouchPhase::Moved });
                } else if let Some(key_code) = key(code) {
                    let logical_key = Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified);
                    keys.write(KeyboardInput { key_code, logical_key, state: state(down), text: None, repeat: false, window });
                }
            }
            Button(n, down) => {
                let button = [MouseButton::Left, MouseButton::Right, MouseButton::Middle][n as usize % 3];
                buttons.write(MouseButtonInput { button, state: state(down), window });
            }
            Event::Stick(_) => {}
            Moved(x, y) => moved += Vec2::new(x as f32, y as f32),
            Event::Left => {
                lost.write(KeyboardFocusLost);
                for button in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] {
                    buttons.write(MouseButtonInput { button, state: ButtonState::Released, window });
                }
            }
        }
    }
    if moved != Vec2::ZERO {
        mouse.write(MouseMotion { delta: moved });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_that_chose_in_a_menu_does_nothing_in_the_street() {
        let mut stick = Stick::default();
        let red = 1 << 22;
        assert_eq!(stick.read(red, true, false), []);
        assert_eq!(stick.read(0, true, false), []);
        assert_eq!(stick.read(red, true, false), [Raw(RETURN, true)]);
        assert_eq!(stick.read(red, false, false), [Raw(RETURN, false)]);
        assert_eq!(stick.read(0, false, false), []);
        assert_eq!(stick.read(red, false, false), [Button(0, true)]);
    }
}
