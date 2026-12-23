//! The player of a script with a gamepad: what a step would do with keys and mouse it then does with the buttons, triggers and sticks
//! that stand for them, through the same messages as a real pad. So every step there is can be played without a keyboard.

use super::*;
use bevy::input::gamepad::{
    GamepadAxis, GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent, RawGamepadButtonChangedEvent, RawGamepadEvent,
};
use oc_hud::{
    bindings::{Bindings, MENU, Side},
    devices,
    plugin::{Ways, lean_for},
    wants::{PageNow, Settings},
};

const AXES: [GamepadAxis; 4] = [GamepadAxis::LeftStickX, GamepadAxis::LeftStickY, GamepadAxis::RightStickX, GamepadAxis::RightStickY];

/// The messages of a pad.
#[derive(SystemParam)]
pub(super) struct Plug<'w> {
    there: MessageWriter<'w, GamepadConnectionEvent>,
    raw: MessageWriter<'w, RawGamepadEvent>,
}

/// Which of the player's keys and buttons count at the moment.
#[derive(SystemParam)]
pub(super) struct Eyes<'w, 's> {
    ways: Ways<'w, 's>,
    bindings: Res<'w, Bindings>,
    settings: Res<'w, Settings>,
    pressed: Res<'w, Pressed>,
    /// The HUD's own page that is open.
    pub(super) page: Res<'w, PageNow>,
}
impl Eyes<'_, '_> {
    fn place(&self, menu: &Menu) -> u8 {
        let open = !menu.owner.is_empty() || matches!(self.pressed.focus, Focus::Menu | Focus::Paused);
        if open { MENU } else { self.ways.place() }
    }

    /// What the button for `id` is called on the pad.
    pub(super) fn called(&self, id: &str) -> String {
        self.bindings.label(id, Side::Pad)
    }
}

#[derive(Default)]
pub(super) struct Pad {
    /// The steps' keys go through it.
    pub(super) on: bool,
    id: Option<Entity>,
    down: Vec<&'static str>,
    axes: [f32; 4],
}
impl Pad {
    /// Plugs it in when it is first needed, and sends what changed since the last frame.
    pub(super) fn send(&mut self, hands: &Hands, eyes: &Eyes, menu: &Menu, dt: f32, plug: &mut Plug, commands: &mut Commands) {
        let Some(id) = self.id else {
            if self.on || !hands.pad.is_empty() || hands.stick != Vec2::ZERO {
                let id = commands.spawn_empty().id();
                let connection = GamepadConnection::Connected { name: "the script's".into(), vendor_id: None, product_id: None };
                plug.there.write(GamepadConnectionEvent::new(id, connection));
                self.id = Some(id);
            }
            return;
        };
        let (mut down, mut stick, mut turn) = (Vec::new(), Vec2::ZERO, Vec2::ZERO);
        if self.on {
            let keys = hands.keys.iter().filter_map(|k| devices::key(*k));
            let buttons = hands.buttons.iter().filter_map(|b| devices::button(*b));
            (down, stick) = translate(&eyes.bindings, eyes.place(menu), keys.chain(buttons));
            turn = lean_for(-hands.turn, &eyes.settings, dt);
        }
        down.extend(&hands.pad);
        stick = (stick + hands.stick).clamp_length_max(1.0);
        for (button, name) in devices::PAD {
            let (was, is) = (self.down.contains(&name), down.contains(&name));
            if was != is {
                plug.raw.write(RawGamepadButtonChangedEvent::new(id, button, f32::from(u8::from(is))).into());
            }
        }
        let axes = [stick.x, stick.y, turn.x, turn.y];
        for (axis, (was, is)) in AXES.into_iter().zip(self.axes.into_iter().zip(axes)) {
            if was != is {
                plug.raw.write(RawGamepadAxisChangedEvent::new(id, axis, is).into());
            }
        }
        (self.down, self.axes) = (down, axes);
    }
}

/// The buttons and the left stick that do in `place` what these keys do there.
fn translate(bindings: &Bindings, place: u8, keys: impl Iterator<Item = &'static str>) -> (Vec<&'static str>, Vec2) {
    let (mut down, mut stick) = (Vec::new(), Vec2::ZERO);
    for key in keys {
        let Some((id, chord)) = bindings.on_pad(key, place) else { continue };
        if chord.is_none() {
            stick += match id {
                "forward" => Vec2::Y,
                "back" => Vec2::NEG_Y,
                "left" => Vec2::NEG_X,
                "right" => Vec2::X,
                _ => Vec2::ZERO,
            };
        }
        down.extend([chord.with, chord.control].into_iter().filter(|c| !c.is_empty()));
    }
    (down, stick.clamp_length_max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_hud::bindings::{CAR, Chord, FOOT, RIDE, SWIM};

    #[test]
    fn the_keys_of_a_step_have_their_buttons_everywhere() {
        let mut b = Bindings::default();
        let does = |b: &Bindings, place: u8, keys: &[&'static str]| translate(b, place, keys.iter().copied());
        assert_eq!(does(&b, FOOT, &["W", "Shift"]), (vec!["Pad.LB"], Vec2::Y));
        assert_eq!(does(&b, RIDE, &["W", "Shift"]), (vec!["Pad.LB"], Vec2::Y));
        assert_eq!(does(&b, CAR, &["W", "A"]), (vec!["Pad.RT"], Vec2::NEG_X), "gas and steering");
        assert_eq!(does(&b, CAR, &["S", "Space"]).0, ["Pad.LT", "Pad.South"]);
        assert_eq!(does(&b, SWIM, &["C"]).0, ["Pad.RB"]);
        assert_eq!(does(&b, FOOT, &["Z"]).0, ["Pad.West", "Pad.Up"], "two together");
        assert_eq!(does(&b, FOOT, &["Tab"]).0, ["Pad.Right"], "held, it opens the wheel");
        assert_eq!(does(&b, FOOT, &["Mouse.Left", "Escape", "F5"]).0, ["Pad.RT", "Pad.Start"], "no button saves");
        assert_eq!(does(&b, MENU, &["Escape", "Enter", "Down"]).0, ["Pad.East", "Pad.South", "Pad.Down"]);
        // After the player has put it elsewhere the script finds it there.
        b.set("enter", Side::Pad, Chord::parse("Pad.West+Pad.South").unwrap());
        assert_eq!(does(&b, FOOT, &["F"]).0, ["Pad.West", "Pad.South"]);
    }
}
