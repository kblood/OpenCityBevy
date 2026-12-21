//! Keyboard, mouse and gamepad. The switches of the picture are always core's; the game's own keys are read here only until the
//! HUD's bindings do it ([`Fallbacks::keys`](crate::stage::Fallbacks)).

use bevy::{input::mouse::AccumulatedMouseMotion, prelude::*};
use oc_contract::{Action, Focus, Pressed};

/// One frame of the keys that are not game actions.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Controls {
    pub pause: bool,
    pub confirm: bool,
    pub up: bool,
    pub down: bool,
    pub pixels: bool,
    pub snap: bool,
    pub dither: bool,
    pub hour: bool,
    pub unstuck: bool,
    pub hud: bool,
    pub fullscreen: bool,
}

const MOUSE: f32 = 0.0025;
const STICK: f32 = 2.6;

/// Our keys for the actions, a pad button for most of them.
const KEYS: [(Action, &[KeyCode], Option<GamepadButton>); 12] = [
    (Action::EnterCar, &[KeyCode::KeyF, KeyCode::Enter], Some(GamepadButton::North)),
    (Action::Interact, &[KeyCode::KeyE], Some(GamepadButton::DPadUp)),
    (Action::Jump, &[KeyCode::Space], Some(GamepadButton::South)),
    (Action::Handbrake, &[KeyCode::Space], Some(GamepadButton::South)),
    (Action::Run, &[KeyCode::ShiftLeft, KeyCode::ShiftRight], Some(GamepadButton::LeftThumb)),
    (Action::Crouch, &[KeyCode::KeyC], None),
    (Action::Reload, &[KeyCode::KeyR], Some(GamepadButton::West)),
    (Action::NextWeapon, &[KeyCode::KeyX], Some(GamepadButton::RightTrigger)),
    (Action::Melee, &[KeyCode::KeyQ], Some(GamepadButton::East)),
    (Action::Horn, &[KeyCode::KeyG], None),
    (Action::Headlights, &[KeyCode::KeyL], None),
    (Action::Back, &[KeyCode::Backspace], None),
];

pub fn read(keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, mut out: ResMut<Controls>) {
    use KeyCode::*;
    let mut c = Controls {
        pause: keys.just_pressed(Escape),
        confirm: keys.any_just_pressed([Enter, Space]),
        up: keys.any_just_pressed([ArrowUp, KeyW]),
        down: keys.any_just_pressed([ArrowDown, KeyS]),
        pixels: keys.just_pressed(KeyP),
        snap: keys.just_pressed(KeyV),
        dither: keys.just_pressed(KeyB),
        hour: keys.just_pressed(KeyN),
        unstuck: keys.just_pressed(KeyU),
        hud: keys.just_pressed(KeyH),
        fullscreen: keys.just_pressed(F11),
    };
    for pad in &pads {
        c.pause |= pad.just_pressed(GamepadButton::Start);
        c.confirm |= pad.just_pressed(GamepadButton::South);
        c.up |= pad.just_pressed(GamepadButton::DPadUp);
        c.down |= pad.just_pressed(GamepadButton::DPadDown);
    }
    *out = c;
}

/// Fills [`Pressed`].
pub fn play_keys(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    pads: Query<&Gamepad>,
    time: Res<Time<Real>>,
    mut out: ResMut<Pressed>,
) {
    use KeyCode::*;
    let axis = |plus: [KeyCode; 2], minus: [KeyCode; 2]| keys.any_pressed(plus) as i32 as f32 - keys.any_pressed(minus) as i32 as f32;
    let mut step = Vec2::new(axis([KeyD, ArrowRight], [KeyA, ArrowLeft]), axis([KeyW, ArrowUp], [KeyS, ArrowDown]));
    let mut look = Vec2::new(motion.delta.x, -motion.delta.y) * MOUSE;
    let (mut down, mut just) = (Vec::new(), Vec::new());
    for (action, codes, button) in KEYS {
        let on_pad = |f: fn(&Gamepad, GamepadButton) -> bool| button.is_some_and(|b| pads.iter().any(|p| f(p, b)));
        if keys.any_pressed(codes.iter().copied()) || on_pad(|p, b| p.pressed(b)) {
            down.push(action);
        }
        if keys.any_just_pressed(codes.iter().copied()) || on_pad(|p, b| p.just_pressed(b)) {
            just.push(action);
        }
    }
    for (action, button) in [(Action::Fire, MouseButton::Left), (Action::Aim, MouseButton::Right)] {
        if buttons.pressed(button) {
            down.push(action);
        }
        if buttons.just_pressed(button) {
            just.push(action);
        }
    }
    for pad in &pads {
        let dead = |v: Vec2| if v.length() < 0.16 { Vec2::ZERO } else { v };
        let (stick, turn) = (dead(pad.left_stick()), dead(pad.right_stick()));
        let pull = |b: GamepadButton| pad.get(b).unwrap_or(0.0);
        step += stick;
        // The triggers are the pedals.
        step.y += pull(GamepadButton::RightTrigger2) - pull(GamepadButton::LeftTrigger2);
        look += turn * turn.length() * STICK * time.delta_secs() * Vec2::new(1.0, 0.7);
    }
    let focus = out.focus;
    *out = Pressed { down, just, step: step.clamp(Vec2::NEG_ONE, Vec2::ONE), look, focus };
    if focus != Focus::Game {
        (out.step, out.look) = (Vec2::ZERO, Vec2::ZERO);
    }
}
