//! The indicators and hazard lights of the player's car. An indicator goes out by itself after the turn, as in a real car.
//! Sky draws the lamps and sound clicks from [`Vehicle::blinker`], as they do for the traffic.

use bevy::prelude::*;
use oc_contract::*;
use std::f32::consts::{PI, TAU};

/// As in `Vehicle::blinker`.
const LEFT: i8 = -1;
const RIGHT: i8 = 1;
const BOTH: i8 = 2;
/// Once the car has turned this far, and the wheel is let go, the indicator goes out.
const TURNED: f32 = 0.9;

/// What a key makes of the lamps: the same key again puts them out.
pub fn pressed(now: i8, key: i8) -> i8 {
    if now == key { 0 } else { key }
}

/// Whether the turn that was shown is over. `turned` and `steer` are positive to the left.
pub fn over(blinker: i8, turned: f32, steer: f32) -> bool {
    let side = if blinker == LEFT { 1.0 } else { -1.0 };
    blinker.abs() == 1 && turned * side > TURNED && steer * side < 0.1
}

pub(crate) fn blinkers(
    keys: Res<Pressed>,
    player: Query<(&Seated, Has<Dead>), With<Player>>,
    mut cars: Query<(&Body, &Pedals, &mut Vehicle), Without<OffRoad>>,
    mut set: Local<Option<(Entity, f32)>>,
) {
    let seat = player.single().ok().filter(|p| p.0.seat == 0 && !p.1).map(|p| p.0.car);
    let Some(car) = seat else {
        // Who gets out does not leave an indicator on; hazard lights stay.
        if let Some((_, _, mut v)) = set.take().and_then(|(car, _)| cars.get_mut(car).ok())
            && v.blinker.abs() == 1
        {
            v.blinker = 0;
        }
        return;
    };
    let Ok((body, pedals, mut vehicle)) = cars.get_mut(car) else { return };
    let asked = [(Action::SignalLeft, LEFT), (Action::SignalRight, RIGHT), (Action::Hazards, BOTH)];
    let key = asked.iter().find(|a| keys.focus == Focus::Game && keys.now(a.0)).map(|a| a.1);
    let start = match *set {
        Some((of, start)) if of == car => start,
        _ => body.yaw,
    };
    let turned = (body.yaw - start + PI).rem_euclid(TAU) - PI;
    if let Some(key) = key {
        vehicle.blinker = pressed(vehicle.blinker, key);
        *set = Some((car, body.yaw));
    } else if over(vehicle.blinker, turned, pedals.steer) {
        vehicle.blinker = 0;
    } else {
        *set = Some((car, start));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_key_puts_them_out_and_another_changes_them() {
        let all = [pressed(0, LEFT), pressed(LEFT, LEFT), pressed(LEFT, RIGHT), pressed(RIGHT, BOTH), pressed(BOTH, BOTH)];
        assert_eq!(all, [LEFT, 0, RIGHT, BOTH, 0]);
    }

    #[test]
    fn an_indicator_goes_out_after_its_own_turn_only() {
        assert!(over(LEFT, 1.3, 0.0) && over(RIGHT, -1.3, 0.0));
        assert!(!over(LEFT, 1.3, 1.0), "still in the turn");
        assert!(!over(LEFT, 0.3, 0.0), "only a lane changed");
        assert!(!over(LEFT, -1.3, 0.0), "the other way");
        assert!(!over(BOTH, 1.3, 0.0), "hazard lights stay on");
    }
}
