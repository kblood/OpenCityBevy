//! One frame of what the player wants, from keyboard, mouse and gamepad.

use bevy::{input::mouse::AccumulatedMouseMotion, prelude::*};

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Controls {
    /// x right, y forward.
    pub step: Vec2,
    /// Radians: x right, y up.
    pub look: Vec2,
    pub run: bool,
    pub jump: bool,
    pub handbrake: bool,
    pub enter: bool,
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

pub fn read(
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    pads: Query<&Gamepad>,
    time: Res<Time>,
    mut out: ResMut<Controls>,
) {
    use KeyCode::*;
    let axis = |plus: [KeyCode; 2], minus: [KeyCode; 2]| keys.any_pressed(plus) as i32 as f32 - keys.any_pressed(minus) as i32 as f32;
    let mut c = Controls {
        step: Vec2::new(axis([KeyD, ArrowRight], [KeyA, ArrowLeft]), axis([KeyW, ArrowUp], [KeyS, ArrowDown])),
        look: Vec2::new(motion.delta.x, -motion.delta.y) * MOUSE,
        run: keys.any_pressed([ShiftLeft, ShiftRight]),
        jump: keys.just_pressed(Space),
        handbrake: keys.pressed(Space),
        enter: keys.any_just_pressed([KeyF, Enter]),
        pause: keys.just_pressed(Escape),
        confirm: keys.any_just_pressed([Enter, Space]),
        up: keys.any_just_pressed([ArrowUp, KeyW]),
        down: keys.any_just_pressed([ArrowDown, KeyS]),
        pixels: keys.just_pressed(KeyP),
        snap: keys.just_pressed(KeyV),
        dither: keys.just_pressed(KeyB),
        hour: keys.just_pressed(KeyN),
        unstuck: keys.just_pressed(KeyR),
        hud: keys.just_pressed(KeyH),
        fullscreen: keys.just_pressed(F11),
    };
    for pad in &pads {
        let dead = |v: Vec2| if v.length() < 0.16 { Vec2::ZERO } else { v };
        let (move_, look) = (dead(pad.left_stick()), dead(pad.right_stick()));
        let pull = |b: GamepadButton| pad.get(b).unwrap_or(0.0);
        c.step += move_;
        // The triggers are the pedals.
        c.step.y += pull(GamepadButton::RightTrigger2) - pull(GamepadButton::LeftTrigger2);
        c.look += look * look.length() * STICK * time.delta_secs() * Vec2::new(1.0, 0.7);
        c.run |= pad.pressed(GamepadButton::LeftTrigger) || pad.pressed(GamepadButton::LeftThumb);
        c.jump |= pad.just_pressed(GamepadButton::South);
        c.handbrake |= pad.pressed(GamepadButton::South);
        c.enter |= pad.just_pressed(GamepadButton::North);
        c.pause |= pad.just_pressed(GamepadButton::Start);
        c.confirm |= pad.just_pressed(GamepadButton::South);
        c.up |= pad.just_pressed(GamepadButton::DPadUp);
        c.down |= pad.just_pressed(GamepadButton::DPadDown);
        c.pixels |= pad.just_pressed(GamepadButton::DPadRight);
        c.hour |= pad.just_pressed(GamepadButton::DPadLeft);
    }
    c.step = c.step.clamp(Vec2::NEG_ONE, Vec2::ONE);
    *out = c;
}
