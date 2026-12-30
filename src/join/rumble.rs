//! The pad shakes when the player's car hits something, when the player is hurt, and with every shot. Only while a pad is in use,
//! and only when the setting allows it.

use crate::{game::Game, join::feelmix};
use bevy::{
    input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest},
    prelude::*,
};
use oc_contract::*;
use oc_hud::wants::{OnPad, Settings};
use std::time::Duration;

/// The heavy and the light motor, 0 to 1, and seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feel {
    pub heavy: f32,
    pub light: f32,
    pub seconds: f32,
}

/// A hit at so many metres a second. Below walking pace nothing is felt.
pub fn crash(speed: f32) -> Option<Feel> {
    let hard = ((speed - 1.5) / 14.0).clamp(0.0, 1.0);
    (hard > 0.0).then_some(Feel { heavy: 0.3 + 0.7 * hard, light: 0.2 + 0.5 * hard, seconds: 0.12 + 0.35 * hard })
}

/// A wound that costs so much health.
pub fn hurt(amount: f32) -> Option<Feel> {
    let hard = (amount / 40.0).clamp(0.0, 1.0);
    (amount > 0.5).then_some(Feel { heavy: 0.25 + 0.6 * hard, light: 0.4, seconds: 0.12 + 0.2 * hard })
}

pub const SHOT: Feel = Feel { heavy: 0.12, light: 0.45, seconds: 0.07 };

pub fn rumble(
    (game, on_pad, settings): (Res<Game>, Res<OnPad>, Res<Settings>),
    (mut crashes, mut wounds, mut shots): (MessageReader<Crash>, MessageReader<Hurt>, MessageReader<Fired>),
    pads: Query<Entity, With<Gamepad>>,
    mut ask: MessageWriter<GamepadRumbleRequest>,
    dualsense: Res<DualSense>,
    mixed: Res<feelmix::Feel>,
) {
    // A DualSense takes its motors from the fine path in `dualsense`, with the same hits: two paths would shake it twice.
    if dualsense.connected {
        return;
    }
    let mine = |c: &&Crash| game.at_wheel.is_some_and(|m| c.car == m || c.other == Some(m));
    let hits = crashes.read().filter(mine).filter_map(|c| crash(c.speed));
    let wounds = wounds.read().filter(|h| h.who == game.me).filter_map(|h| hurt(h.amount));
    let shots = shots.read().filter(|f| f.by == game.me).map(|_| SHOT);
    // The world's mix, as this frame's rumble: the same motors the pad gets, and silent when nothing is heard.
    let (light, heavy) = mixed.motors;
    let world = Feel { heavy: heavy as f32 / 255.0, light: light as f32 / 255.0, seconds: 0.1 };
    let world = Some(world).filter(|f| f.heavy > 0.0 || f.light > 0.0);
    // Only the strongest of a frame: they would add up in the pad.
    let felt = hits.chain(wounds).chain(shots).chain(world).max_by(|a, b| a.heavy.total_cmp(&b.heavy));
    let Some(f) = felt.filter(|_| on_pad.0 && settings.rumble) else { return };
    // The controller feel scales the plain rumble the same as the DualSense's motors.
    let k = settings.feel as f32 / 10.0;
    let intensity = GamepadRumbleIntensity { strong_motor: f.heavy * k, weak_motor: f.light * k };
    for gamepad in &pads {
        ask.write(GamepadRumbleRequest::Add { duration: Duration::from_secs_f32(f.seconds), intensity, gamepad });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harder_blows_are_felt_more_and_a_touch_not_at_all() {
        assert_eq!((crash(1.0), hurt(0.1)), (None, None));
        let (soft, hard) = (crash(4.0).unwrap(), crash(30.0).unwrap());
        assert!(soft.heavy < hard.heavy && soft.seconds < hard.seconds && hard.heavy <= 1.0 && hard.light <= 1.0);
        assert!(hurt(5.0).unwrap().heavy < hurt(500.0).unwrap().heavy && hurt(500.0).unwrap().heavy <= 1.0);
    }
}
