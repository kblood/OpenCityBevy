//! Keyboard, mouse and pads by the names the bindings use.

use crate::bindings::{Brand, Controls, Side};
use bevy::prelude::*;

/// Where a stick counts as pushed all the way: worn ones never reach the rim.
pub const RIM: f32 = 0.95;
/// So far a stick must lean to count as a menu key.
const LEAN: f32 = 0.6;

#[derive(Default)]
pub struct Devices {
    pub keys: Controls,
    pub pad: Controls,
    /// Left and right stick, y up.
    pub stick: Vec2,
    pub turn: Vec2,
    /// The pad that was used last, whose it is, and whether it was lost this frame.
    used: Option<Entity>,
    pub brand: Brand,
    pub lost: bool,
    triggers: Vec2,
    leaning: [bool; 4],
}

impl Devices {
    /// Reads everything; tells which side the player used, if any. A stick rests until it leans further than `dead`.
    pub fn read<'a>(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        mouse: &ButtonInput<MouseButton>,
        moved: Vec2,
        wheel: f32,
        pads: impl Iterator<Item = (Entity, &'a Gamepad)>,
        dead: f32,
    ) -> Option<Side> {
        self.keys.clear();
        self.pad.clear();
        fill(&mut self.keys, keys.get_pressed().chain(keys.get_just_pressed()).copied().filter_map(key), |c| &mut c.down);
        fill(&mut self.keys, keys.get_just_pressed().copied().filter_map(key), |c| &mut c.just);
        fill(&mut self.keys, keys.get_just_released().copied().filter_map(key), |c| &mut c.up);
        fill(&mut self.keys, mouse.get_pressed().chain(mouse.get_just_pressed()).copied().filter_map(button), |c| &mut c.down);
        fill(&mut self.keys, mouse.get_just_pressed().copied().filter_map(button), |c| &mut c.just);
        fill(&mut self.keys, mouse.get_just_released().copied().filter_map(button), |c| &mut c.up);
        if wheel != 0.0 {
            let notch = if wheel > 0.0 { "Wheel.Up" } else { "Wheel.Down" };
            self.keys.down.push(notch);
            self.keys.just.push(notch);
        }
        // From nothing at the edge of the dead zone, so that small steps and turns are possible.
        let live = |v: Vec2| v.normalize_or_zero() * ((v.length() - dead) / (RIM - dead)).clamp(0.0, 1.0);
        let mut there = false;
        (self.stick, self.turn, self.triggers) = (Vec2::ZERO, Vec2::ZERO, Vec2::ZERO);
        for (entity, pad) in pads {
            there |= self.used == Some(entity);
            for (b, name) in PAD {
                fill(&mut self.pad, (pad.pressed(b) || pad.just_pressed(b)).then_some(name).into_iter(), |c| &mut c.down);
                fill(&mut self.pad, pad.just_pressed(b).then_some(name).into_iter(), |c| &mut c.just);
                fill(&mut self.pad, pad.just_released(b).then_some(name).into_iter(), |c| &mut c.up);
            }
            let (stick, turn) = (live(pad.left_stick()), live(pad.right_stick()));
            if stick != Vec2::ZERO || turn != Vec2::ZERO || pad.get_just_pressed().next().is_some() {
                (self.used, self.brand, there) = (Some(entity), Brand::of(pad.vendor_id()), true);
            }
            self.stick += stick;
            self.turn += turn;
            let depth = |b| pad.get(b).unwrap_or(0.0);
            self.triggers = self.triggers.max(Vec2::new(depth(GamepadButton::LeftTrigger2), depth(GamepadButton::RightTrigger2)));
        }
        self.lost = self.used.is_some() && !there;
        if self.lost {
            self.used = None;
        }
        if !self.pad.just.is_empty() || self.stick != Vec2::ZERO || self.turn != Vec2::ZERO {
            Some(Side::Pad)
        } else if !self.keys.just.is_empty() || moved.length_squared() > 4.0 {
            Some(Side::Keys)
        } else {
            None
        }
    }

    fn leans(&self) -> [(bool, &'static str); 4] {
        let s = self.stick;
        [(s.y > LEAN, "Pad.Up"), (s.y < -LEAN, "Pad.Down"), (s.x < -LEAN, "Pad.Left"), (s.x > LEAN, "Pad.Right")]
    }

    /// A menu opens while the player walks or steers: the keys that the left stick holds already.
    pub fn stick_held(&mut self) -> impl Iterator<Item = &'static str> + use<> {
        let leans = self.leans();
        self.leaning = leans.map(|(on, _)| on);
        leans.into_iter().filter(|(on, _)| *on).map(|(_, name)| name)
    }

    /// In menus the left stick is four more keys.
    pub fn stick_as_keys(&mut self) {
        for (i, (on, name)) in self.leans().into_iter().enumerate() {
            if on && !self.pad.down.contains(&name) {
                self.pad.down.push(name);
                if !self.leaning[i] {
                    self.pad.just.push(name);
                }
            }
            self.leaning[i] = on;
        }
    }

    /// How far a trigger is pulled; `None` for a control that is only on or off.
    pub fn depth(&self, control: &str) -> Option<f32> {
        match control {
            "Pad.LT" => Some(self.triggers.x),
            "Pad.RT" => Some(self.triggers.y),
            _ => None,
        }
    }

    pub fn held(&self) -> Vec<&'static str> {
        let old = |c: &Controls| c.down.iter().filter(|x| !c.just.contains(x)).copied().collect::<Vec<_>>();
        [old(&self.keys), old(&self.pad)].concat()
    }

    /// Controls that were already down when the place changed do nothing until they are let go.
    pub fn without(&mut self, held: &mut Vec<&'static str>) {
        held.retain(|h| self.keys.down.contains(h) || self.pad.down.contains(h));
        for c in [&mut self.keys, &mut self.pad] {
            c.down.retain(|x| !held.contains(x));
        }
    }
}

fn fill(c: &mut Controls, names: impl Iterator<Item = &'static str>, list: fn(&mut Controls) -> &mut Vec<&'static str>) {
    let list = list(c);
    for name in names {
        if !list.contains(&name) {
            list.push(name);
        }
    }
}

/// The buttons of a pad by the names the bindings use.
pub const PAD: [(GamepadButton, &str); 16] = [
    (GamepadButton::South, "Pad.South"),
    (GamepadButton::East, "Pad.East"),
    (GamepadButton::West, "Pad.West"),
    (GamepadButton::North, "Pad.North"),
    (GamepadButton::LeftTrigger, "Pad.LB"),
    (GamepadButton::RightTrigger, "Pad.RB"),
    (GamepadButton::LeftTrigger2, "Pad.LT"),
    (GamepadButton::RightTrigger2, "Pad.RT"),
    (GamepadButton::LeftThumb, "Pad.L3"),
    (GamepadButton::RightThumb, "Pad.R3"),
    (GamepadButton::DPadUp, "Pad.Up"),
    (GamepadButton::DPadDown, "Pad.Down"),
    (GamepadButton::DPadLeft, "Pad.Left"),
    (GamepadButton::DPadRight, "Pad.Right"),
    (GamepadButton::Start, "Pad.Start"),
    (GamepadButton::Select, "Pad.Select"),
];

pub fn button(b: MouseButton) -> Option<&'static str> {
    Some(match b {
        MouseButton::Left => "Mouse.Left",
        MouseButton::Right => "Mouse.Right",
        MouseButton::Middle => "Mouse.Middle",
        MouseButton::Forward => "Mouse.Forward",
        MouseButton::Back => "Mouse.Back",
        MouseButton::Other(_) => return None,
    })
}

#[rustfmt::skip]
pub fn key(k: KeyCode) -> Option<&'static str> {
    use KeyCode::*;
    Some(match k {
        KeyA => "A", KeyB => "B", KeyC => "C", KeyD => "D", KeyE => "E", KeyF => "F", KeyG => "G", KeyH => "H", KeyI => "I",
        KeyJ => "J", KeyK => "K", KeyL => "L", KeyM => "M", KeyN => "N", KeyO => "O", KeyP => "P", KeyQ => "Q", KeyR => "R",
        KeyS => "S", KeyT => "T", KeyU => "U", KeyV => "V", KeyW => "W", KeyX => "X", KeyY => "Y", KeyZ => "Z",
        Digit0 | Numpad0 => "0", Digit1 | Numpad1 => "1", Digit2 | Numpad2 => "2", Digit3 | Numpad3 => "3",
        Digit4 | Numpad4 => "4", Digit5 | Numpad5 => "5", Digit6 | Numpad6 => "6", Digit7 | Numpad7 => "7",
        Digit8 | Numpad8 => "8", Digit9 | Numpad9 => "9",
        F1 => "F1", F2 => "F2", F3 => "F3", F4 => "F4", F5 => "F5", F6 => "F6", F7 => "F7", F8 => "F8", F9 => "F9",
        F10 => "F10", F11 => "F11", F12 => "F12",
        ShiftLeft | ShiftRight => "Shift", ControlLeft | ControlRight => "Ctrl", AltLeft | AltRight => "Alt",
        CapsLock => "CapsLock", Space => "Space", Enter | NumpadEnter => "Enter", Escape => "Escape",
        Backspace => "Backspace", Tab => "Tab", Comma => "Comma", Period => "Period", Slash => "Slash",
        Backslash => "Backslash", Semicolon => "Semicolon", Quote => "Quote", BracketLeft => "LeftBracket",
        BracketRight => "RightBracket", Minus => "Minus", Equal => "Equals", Backquote => "Backquote",
        ArrowUp => "Up", ArrowDown => "Down", ArrowLeft => "Left", ArrowRight => "Right", PageUp => "PageUp",
        PageDown => "PageDown", Home => "Home", End => "End", Insert => "Insert", Delete => "Delete",
        _ => return None,
    })
}
