//! The vehicle's fields: what a vehicle has to offer the one ring (F6), each with the doing it acts through, its name, its short name on a
//! plate, and whether it acts while held. Nothing in here is a second implementation: a field puts the same doing into the keys as the
//! key itself does. The ring itself is `crate::one_ring`; `docs/RING.md` says who offers what.

use crate::bindings::{AIR, CAR, RIDE};
use crate::wants::{Craft, Fitted};
use glam::Vec2;

/// Within this much of the middle the pointer points at nothing.
const MIDDLE: f32 = 0.09;

/// One thing a vehicle has. `id` is the doing it acts through; `hold` is for those that act for as long as the button is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub id: &'static str,
    /// The name in the card and in the middle of the ring.
    pub name: &'static str,
    /// The name on its plate, short enough for the ring.
    pub short: &'static str,
    pub hold: bool,
}

const fn field(id: &'static str, name: &'static str, short: &'static str, hold: bool) -> Field {
    Field { id, name, short, hold }
}

/// What this vehicle has, clockwise from the top. Each id is one that the bindings give to the same place the vehicle is in.
pub fn fields(craft: Craft, fitted: &Fitted) -> Vec<Field> {
    let (driver, boost) = (fitted.driving, fitted.boost);
    let mut out = Vec::with_capacity(14);
    match craft {
        Craft::Road => {
            if fitted.radio {
                out.push(field("radio", "Radio: next station", "Radio: next", false));
                out.push(field("last-radio", "Radio: back to the last station", "Radio: back", false));
            }
            if driver {
                out.push(field("lights", "Headlights", "Lights", false));
                out.push(field("signal-left", "Indicate left", "Left", false));
                out.push(field("signal-right", "Indicate right", "Right", false));
                out.push(field("hazards", "Hazard lights", "Hazards", false));
                out.push(field("horn", "Horn", "Horn", true));
                out.push(field("handbrake", "Handbrake", "Brake", true));
                if boost {
                    out.push(field("boost", "Boost", "Boost", true));
                }
            }
            out.push(field("car-look-behind", "Look behind", "Look back", true));
            out.push(field("camera", "Camera", "Camera", false));
            out.push(field("car-weapon", "Weapon", "Weapon", false));
            out.push(field("enter", "Get out", "Out", false));
        }
        Craft::Boat => {
            if driver && fitted.sail {
                out.push(field("forward", "Sail up", "Sail up", true));
                out.push(field("back", "Sail down", "Sail down", true));
            }
            if driver {
                out.push(field("lights", "Lights", "Lights", false));
                out.push(field("horn", "Horn", "Horn", true));
                out.push(field("handbrake", "Anchor", "Anchor", true));
            }
            out.push(field("car-look-behind", "Look behind", "Look back", true));
            out.push(field("camera", "Camera", "Camera", false));
            out.push(field("car-weapon", "Weapon", "Weapon", false));
            out.push(field("enter", "Leave the wheel", "Out", false));
        }
        Craft::Bike => {
            if driver {
                out.push(field("lights", "Headlights", "Lights", false));
                out.push(field("horn", "Horn", "Horn", true));
            }
            out.push(field("camera", "Camera", "Camera", false));
            out.push(field("enter", "Get off", "Off", false));
        }
        Craft::Air => {
            out.push(field("car-weapon", "Weapon", "Weapon", false));
            out.push(field("camera", "Camera", "Camera", false));
            out.push(field("enter", "Get out", "Out", false));
        }
        Craft::Nothing => {}
    }
    out
}

/// The shortest name of a field, for a plate on a small picture, where the short one does not fit beside its key.
pub fn tiny(field: &Field) -> &'static str {
    match field.id {
        "radio" => "Next",
        "last-radio" => "Back",
        "hazards" => "Hazard",
        "signal-left" => "Left",
        "signal-right" => "Right",
        "car-look-behind" => "Look",
        "handbrake" if field.name == "Anchor" => "Anchor",
        "handbrake" => "Brake",
        "forward" => "Sail up",
        "back" => "Sail dn",
        "enter" if field.name == "Get off" => "Off",
        "enter" => "Out",
        "car-weapon" => "Weapon",
        _ => field.short,
    }
}

/// The place a craft's ring works in, for the bindings.
pub fn place(craft: Craft) -> u8 {
    match craft {
        Craft::Road | Craft::Boat => CAR,
        // A motor bike is driven as a car is (its place is CAR); a pedal bike and a horse are ridden (RIDE).
        Craft::Bike => RIDE | CAR,
        Craft::Air => AIR,
        Craft::Nothing => 0,
    }
}

/// Which field a direction points at, of `n`, clockwise from the top; `None` near the middle.
pub fn pointed(way: Vec2, n: usize) -> Option<usize> {
    if n == 0 || way.length_squared() < MIDDLE {
        return None;
    }
    let turn = way.x.atan2(way.y) / std::f32::consts::TAU * n as f32;
    Some(turn.round().rem_euclid(n as f32) as usize % n)
}

/// The card of a vehicle: its first line is the ring, and then each field with the key that is bound to it. The words in braces are
/// doings: the bindings put the keys in.
pub fn card(craft: Craft, fields: &[Field]) -> (&'static str, String) {
    let title = match craft {
        Craft::Road => "In the car",
        Craft::Boat => "At the wheel",
        Craft::Bike => "On the bike",
        Craft::Air => "In the aircraft",
        Craft::Nothing => "",
    };
    let mut text = String::from("{ring}: everything in this vehicle");
    for f in fields {
        text += &format!("\n{{{}}}: {}", f.id, f.name.to_lowercase());
    }
    text += "\n{car-keys}: this list again";
    (title, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(craft: Craft, radio: bool, sail: bool) -> Vec<Field> {
        let fitted = Fitted { craft, driving: true, radio, sail, boost: true, cold: false };
        fields(craft, &fitted)
    }

    #[test]
    fn the_radio_plates_say_what_the_key_does_and_fit_a_small_picture() {
        let radio: Vec<Field> = all(Craft::Road, true, false).into_iter().filter(|f| f.id.contains("radio")).collect();
        assert_eq!(radio.iter().map(|f| f.short).collect::<Vec<_>>(), ["Radio: next", "Radio: back"]);
        // On a plate of a 320 x 180 picture a short name must stay short: the plate is about 50 dots wide.
        assert!(radio.iter().all(|f| f.short.len() <= 12), "{radio:?}");
        // With its key, the plate says "Period Next" or "Comma Back"; without room for that, the word alone.
        assert_eq!(radio.iter().map(tiny).collect::<Vec<_>>(), ["Next", "Back"]);
    }

    #[test]
    fn every_tiny_name_is_a_whole_word_short_enough_for_a_small_plate() {
        for craft in [Craft::Road, Craft::Boat, Craft::Bike, Craft::Air] {
            for boost in [false, true] {
                let fitted = Fitted { craft, driving: true, radio: true, sail: true, boost, cold: false };
                for f in fields(craft, &fitted) {
                    assert!(tiny(&f).len() <= 8, "{f:?} has {:?}", tiny(&f));
                }
            }
        }
    }

    #[test]
    fn a_motor_bike_opens_its_ring_where_the_keys_are_the_car_s() {
        // Ways gives CAR to a motor bike and RIDE to a pedal bike or a horse: the ring must open in both.
        assert!(place(Craft::Bike) & CAR != 0 && place(Craft::Bike) & RIDE != 0);
    }

    #[test]
    fn a_car_has_its_radio_and_every_control_of_the_driver() {
        let ids: Vec<&str> = all(Craft::Road, true, false).iter().map(|f| f.id).collect();
        assert_eq!(
            ids,
            [
                "radio",
                "last-radio",
                "lights",
                "signal-left",
                "signal-right",
                "hazards",
                "horn",
                "handbrake",
                "boost",
                "car-look-behind",
                "camera",
                "car-weapon",
                "enter"
            ]
        );
    }

    #[test]
    fn a_passenger_has_no_controls_of_the_wheel() {
        let fitted = Fitted { craft: Craft::Road, driving: false, radio: true, sail: false, boost: true, cold: false };
        let ids: Vec<&str> = fields(Craft::Road, &fitted).iter().map(|f| f.id).collect();
        assert_eq!(ids, ["radio", "last-radio", "car-look-behind", "camera", "car-weapon", "enter"]);
    }

    #[test]
    fn a_boat_has_its_sail_and_anchor_and_no_radio() {
        let ids: Vec<&str> = all(Craft::Boat, false, true).iter().map(|f| f.id).collect();
        assert_eq!(ids, ["forward", "back", "lights", "horn", "handbrake", "car-look-behind", "camera", "car-weapon", "enter"]);
        let names: Vec<&str> = all(Craft::Boat, false, false).iter().map(|f| f.name).collect();
        assert!(!names.contains(&"Sail up"), "{names:?}");
        assert!(names.contains(&"Anchor"));
    }

    #[test]
    fn an_aircraft_has_weapon_camera_and_getting_out() {
        let ids: Vec<&str> = all(Craft::Air, true, false).iter().map(|f| f.id).collect();
        assert_eq!(ids, ["car-weapon", "camera", "enter"]);
    }

    #[test]
    fn a_motorbike_has_no_radio_and_no_boost() {
        let fitted = Fitted { craft: Craft::Bike, driving: true, radio: false, sail: false, boost: false, cold: false };
        let ids: Vec<&str> = fields(Craft::Bike, &fitted).iter().map(|f| f.id).collect();
        assert_eq!(ids, ["lights", "horn", "camera", "enter"]);
    }

    #[test]
    fn every_field_is_a_doing_of_the_place_its_vehicle_is_in() {
        for craft in [Craft::Road, Craft::Boat, Craft::Bike, Craft::Air] {
            for f in all(craft, true, true) {
                let doing = crate::bindings::doing(f.id).unwrap_or_else(|| panic!("{} is no doing", f.id));
                assert!(doing.place & place(craft) != 0, "{} is not in {craft:?}", f.id);
            }
        }
    }

    #[test]
    fn the_pointer_picks_the_field_it_points_at_clockwise_from_the_top() {
        assert_eq!(pointed(Vec2::new(0.0, 1.0), 8), Some(0));
        assert_eq!(pointed(Vec2::new(1.0, 0.0), 8), Some(2));
        assert_eq!(pointed(Vec2::new(0.0, -1.0), 8), Some(4));
        assert_eq!(pointed(Vec2::new(-1.0, 0.0), 8), Some(6));
        assert_eq!(pointed(Vec2::new(0.01, 0.01), 8), None);
    }

    #[test]
    fn the_card_begins_with_the_ring_and_lists_each_field() {
        let fields = all(Craft::Boat, false, true);
        let (title, text) = card(Craft::Boat, &fields);
        assert_eq!(title, "At the wheel");
        assert!(text.starts_with("{ring}: everything in this vehicle\n"), "{text}");
        assert_eq!(text.lines().count(), fields.len() + 2);
    }
}
