//! What blows do to an aircraft. The damage itself is counted by the vehicles crate through the contract's `Crash`, as for cars;
//! here a contact becomes such a crash, and the damage becomes an engine that coughs or stops.

use crate::flight::{Hit, Part, SOFT_LANDING};

/// The `Crash::speed` of a contact. Legs are made to take a landing, blades are not made to touch anything.
pub fn crash(hit: &Hit) -> f32 {
    match hit.part {
        // The first metres a second bend nothing that a car would notice.
        Part::Gear => (hit.speed - SOFT_LANDING) * 1.5 + SOFT_LANDING,
        Part::Hull => hit.speed * 1.25,
        Part::Rotor => 6.0 + hit.speed * 0.8,
    }
}

/// What the engine still gives, by the aircraft's shape: whole down to half, then less, then it coughs, then it is over.
pub fn power(shape: f32, on_fire: bool, seconds: f64) -> f32 {
    let runs = match shape {
        s if s <= 0.0 => 0.0,
        s if s < 0.25 => {
            // In and out: a second of push, half a second of silence.
            let beat = (seconds * 0.7).fract();
            if beat < 0.62 { 0.55 } else { 0.06 }
        }
        s => 0.55 + (s - 0.25) * 1.3,
    };
    runs.min(if on_fire { 0.45 } else { 1.0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn landings_are_free_and_walls_are_not() {
        let at = |part, speed| crash(&Hit { part, speed, at: Vec3::ZERO });
        assert!(at(Part::Gear, 4.5) < 5.0 && at(Part::Gear, 12.0) > 14.0);
        assert!(at(Part::Hull, 20.0) >= 25.0, "a dive into a house is the end");
        assert_eq!((power(1.0, false, 0.0), power(0.0, false, 0.0)), (1.0, 0.0));
        let coughs: Vec<f32> = (0..20).map(|i| power(0.1, false, i as f64 * 0.2)).collect();
        assert!(coughs.iter().any(|p| *p > 0.5) && coughs.iter().any(|p| *p < 0.1));
    }
}
