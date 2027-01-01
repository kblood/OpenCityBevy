//! The ring of a vehicle: Tab opens it in a car, a boat, a bike or an aircraft, and it shows what this vehicle has, each field with its
//! name, its state and the key that is bound to it. Nothing in it is a second implementation: a field puts the same doing into the
//! keys as the key itself does, so what it does is what that key does.
//!
//! Open, the ring takes the pointer (the mouse or the right stick, as the weapon wheel does), a click or the pad's south button acts on
//! the field pointed at, and the driving keys keep working. Keyboard: the ring is open while Tab is held. Pad: holding the button for
//! the next weapon in a vehicle opens it; it stays open until that button is pressed again.

use crate::bindings::{AIR, CAR, Did, RIDE};
use crate::latch::LONG;
use crate::wants::{Craft, Fitted};
use glam::Vec2;

/// Where the pointer goes for a full turn of the mouse or the stick: as the weapon wheel's.
const SHARP: f32 = 4.0;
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

/// The keys the ring takes while it is open: the pointer and the click that act on the field pointed at. Every other key keeps its
/// own doing, so that a plate's key does what it does without the ring (the lights stay on the lights key), and the driving keys and
/// the weapons keep working too. A pad's weapon button is taken by the ring itself, as `weapon_held` shows.
const BLOCKED: [&str; 6] = ["car-aim", "car-fire", "air-aim", "air-fire", "interact", "air-interact"];

/// Which field a direction points at, of `n`, clockwise from the top; `None` near the middle.
pub fn pointed(way: Vec2, n: usize) -> Option<usize> {
    if n == 0 || way.length_squared() < MIDDLE {
        return None;
    }
    let turn = way.x.atan2(way.y) / std::f32::consts::TAU * n as f32;
    Some(turn.round().rem_euclid(n as f32) as usize % n)
}

/// The state of the ring from one frame to the next.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ring {
    pub open: bool,
    /// Opened by the pad's button: it stays open after the button is let go.
    pub pad: bool,
    /// Where the pointer is, in a disc of radius 1.
    pub way: Vec2,
    /// The field pointed at.
    pub at: Option<usize>,
    /// The field that is acted on while its button is held.
    pub acting: Option<usize>,
    /// How long the pad's button for the next weapon has been held without the ring open.
    pub pad_held: f32,
}

/// What the ring needs to know from one frame.
pub struct Frame<'a> {
    /// The player sits in a vehicle with fields, and nothing else is on the screen.
    pub able: bool,
    /// The keys are the pad's.
    pub pad: bool,
    pub dt: f32,
    /// The look of this frame: the mouse, or the right stick.
    pub look: Vec2,
    pub fields: &'a [Field],
    /// The button that acts on the field pointed at was pressed this frame (a click, or the pad's south button); and whether it is down.
    pub act: (bool, bool),
}

impl Ring {
    pub fn close(&mut self) {
        *self = Ring::default();
    }

    /// Puts the ring into `did`: takes out what it blocks while it is open, and puts in what a field does. Returns whether the ring is
    /// open, which means that the look is the ring's and not the camera's.
    pub fn step(&mut self, did: &mut Did, frame: Frame) -> bool {
        if !frame.able || frame.fields.is_empty() {
            self.close();
            return false;
        }
        let weapon = "car-weapon";
        if frame.pad {
            if self.open && self.pad {
                // Pressed again, the pad's button closes the ring and does not cycle the weapon.
                let pressed = did.now(weapon);
                if did.is(weapon) {
                    did.down.retain(|d| *d != weapon);
                    did.just.retain(|d| *d != weapon);
                }
                if pressed {
                    self.close();
                }
            } else if !self.open {
                if did.is(weapon) {
                    // Held for the ring, not yet a press of the weapon.
                    did.down.retain(|d| *d != weapon);
                    did.just.retain(|d| *d != weapon);
                    self.pad_held += frame.dt;
                    if self.pad_held >= LONG {
                        self.open = true;
                        self.pad = true;
                        self.pad_held = 0.0;
                    }
                } else {
                    if self.pad_held > 0.0 {
                        // Let go too soon: it was a press of the weapon after all.
                        did.down.push(weapon);
                        did.just.push(weapon);
                    }
                    self.pad_held = 0.0;
                }
            }
        } else if !self.open && did.is("ring") {
            self.open = true;
            self.pad = false;
        } else if self.open && !self.pad && !did.is("ring") {
            self.close();
        }
        if !self.open {
            return false;
        }
        if self.pad != frame.pad {
            self.close();
            return false;
        }

        // Taken out first, so that what the ring puts in is not taken out again.
        let weapon_held = frame.pad && self.pad;
        did.down.retain(|d| !BLOCKED.contains(d) && !(weapon_held && *d == weapon));
        did.just.retain(|d| !BLOCKED.contains(d) && !(weapon_held && *d == weapon));

        self.way = (self.way + frame.look * SHARP).clamp_length_max(1.0);
        self.at = pointed(self.way, frame.fields.len());
        let (press, held) = frame.act;
        // A field's key may already be down for the same field: it is put in once, so that it acts once (the lights turn on once).
        if press && let Some(at) = self.at {
            let field = frame.fields[at];
            if field.hold {
                self.acting = Some(at);
            } else {
                if !did.just.contains(&field.id) {
                    did.just.push(field.id);
                }
                if !did.down.contains(&field.id) {
                    did.down.push(field.id);
                }
            }
        }
        match self.acting {
            Some(at) if held => {
                let id = frame.fields[at].id;
                if !did.down.contains(&id) {
                    did.down.push(id);
                }
            }
            _ => self.acting = None,
        }
        true
    }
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

    fn frame(fields: &[Field], act: (bool, bool), look: Vec2) -> Frame<'_> {
        Frame { able: true, pad: false, dt: 1.0 / 60.0, look, fields, act }
    }

    #[test]
    fn tab_opens_the_ring_and_its_release_closes_it() {
        let fields = all(Craft::Road, true, false);
        let mut ring = Ring::default();
        let mut did = Did { down: vec!["ring"], just: vec!["ring"] };
        assert!(ring.step(&mut did, frame(&fields, (false, false), Vec2::ZERO)));
        let mut did = Did::default();
        assert!(!ring.step(&mut did, frame(&fields, (false, false), Vec2::ZERO)));
        assert!(!ring.open);
    }

    #[test]
    fn while_open_the_keys_of_the_fields_act_as_they_do_without_the_ring_and_the_pointer_and_click_are_taken() {
        let fields = all(Craft::Road, true, false);
        let mut ring = Ring { open: true, ..Ring::default() };
        let mut did = Did { down: vec!["ring", "forward", "lights", "camera", "gas", "car-fire"], just: vec!["lights", "car-fire"] };
        assert!(ring.step(&mut did, frame(&fields, (false, false), Vec2::ZERO)));
        assert_eq!(did.down, ["ring", "forward", "lights", "camera", "gas"]);
        assert_eq!(did.just, ["lights"]);
    }

    #[test]
    fn l_with_the_ring_open_turns_the_lights_on_once_not_twice() {
        let fields = all(Craft::Road, true, false);
        let lights = fields.iter().position(|f| f.id == "lights").unwrap();
        let mut ring = Ring { open: true, ..Ring::default() };
        let mut did = Did { down: vec!["ring"], just: vec![] };
        ring.step(&mut did, frame(&fields, (false, false), Vec2::ZERO));
        // Pointed at the lights, with the click and the key L in the same frame: one press of the lights.
        let angle = (lights as f32 / fields.len() as f32) * std::f32::consts::TAU;
        ring.way = Vec2::new(angle.sin(), angle.cos());
        let mut did = Did { down: vec!["ring", "lights", "car-fire"], just: vec!["lights", "car-fire"] };
        ring.step(&mut did, frame(&fields, (true, true), Vec2::ZERO));
        assert_eq!(did.just.iter().filter(|d| **d == "lights").count(), 1, "{did:?}");
        assert_eq!(did.down.iter().filter(|d| **d == "lights").count(), 1, "{did:?}");
        // L alone, with the ring open and the pointer elsewhere: still once.
        let mut did = Did { down: vec!["ring", "lights"], just: vec!["lights"] };
        ring.step(&mut did, frame(&fields, (false, false), Vec2::ZERO));
        assert_eq!(did.just, ["lights"], "{did:?}");
    }

    #[test]
    fn a_click_on_the_pointed_field_acts_through_its_doing_as_the_key_does() {
        let fields = all(Craft::Road, true, false);
        let mut ring = Ring { open: true, ..Ring::default() };
        // Up from the middle: the first field, the station.
        let mut did = Did { down: vec!["ring"], just: vec![] };
        ring.step(&mut did, frame(&fields, (false, false), Vec2::new(0.0, 0.5)));
        assert_eq!(ring.at, Some(0));
        let mut did = Did { down: vec!["ring", "car-fire"], just: vec!["car-fire"] };
        ring.step(&mut did, frame(&fields, (true, true), Vec2::ZERO));
        assert!(did.just.contains(&"radio") && did.down.contains(&"radio"), "{did:?}");
    }

    #[test]
    fn a_hold_field_acts_while_the_button_is_held_and_stops_when_it_is_let_go() {
        let fields = all(Craft::Road, false, false);
        let horn = fields.iter().position(|f| f.id == "horn").unwrap();
        let mut ring = Ring { open: true, ..Ring::default() };
        let mut did = Did { down: vec!["ring"], just: vec![] };
        ring.step(&mut did, frame(&fields, (false, false), Vec2::ZERO));
        // Point at the horn directly.
        let angle = (horn as f32 / fields.len() as f32) * std::f32::consts::TAU;
        ring.way = Vec2::new(angle.sin(), angle.cos());
        let mut did = Did { down: vec!["ring", "car-fire"], just: vec!["car-fire"] };
        ring.step(&mut did, frame(&fields, (true, true), Vec2::ZERO));
        assert!(did.down.contains(&"horn"));
        let mut did = Did { down: vec!["ring", "car-fire"], just: vec![] };
        ring.step(&mut did, frame(&fields, (false, true), Vec2::ZERO));
        assert!(did.down.contains(&"horn"));
        let mut did = Did { down: vec!["ring"], just: vec![] };
        ring.step(&mut did, frame(&fields, (false, false), Vec2::ZERO));
        assert!(!did.down.contains(&"horn"));
    }

    #[test]
    fn the_ring_closes_when_nothing_is_left_to_drive() {
        let fields = all(Craft::Road, true, false);
        let mut ring = Ring { open: true, ..Ring::default() };
        let mut did = Did { down: vec!["ring"], just: vec![] };
        let closed = Frame { able: false, ..frame(&fields, (false, false), Vec2::ZERO) };
        assert!(!ring.step(&mut did, closed));
        assert!(!ring.open);
    }

    #[test]
    fn the_pad_holds_the_weapon_button_to_open_and_presses_it_again_to_close() {
        let fields = all(Craft::Road, true, false);
        let mut ring = Ring::default();
        // Held long enough: open.
        let mut open = false;
        for held in 0..40 {
            // Pressed on the first frame only, as a button is: later frames see it held and not pressed.
            let just = if held == 0 { vec!["car-weapon"] } else { vec![] };
            let mut did = Did { down: vec!["car-weapon"], just };
            open = ring.step(&mut did, Frame { pad: true, ..frame(&fields, (false, false), Vec2::ZERO) });
            assert!(!did.down.contains(&"car-weapon"), "a hold is not a press of the weapon");
        }
        assert!(open && ring.open && ring.pad);
        // Let go: stays open.
        let mut did = Did::default();
        assert!(ring.step(&mut did, Frame { pad: true, ..frame(&fields, (false, false), Vec2::ZERO) }));
        // Pressed again: closed, and the weapon is not cycled.
        let mut did = Did { down: vec!["car-weapon"], just: vec!["car-weapon"] };
        assert!(!ring.step(&mut did, Frame { pad: true, ..frame(&fields, (false, false), Vec2::ZERO) }));
        assert!(!ring.open);
        assert!(!did.just.contains(&"car-weapon"));
    }

    #[test]
    fn a_short_press_of_the_pad_button_is_still_the_weapon() {
        let fields = all(Craft::Road, true, false);
        let mut ring = Ring::default();
        let mut did = Did { down: vec!["car-weapon"], just: vec!["car-weapon"] };
        ring.step(&mut did, Frame { pad: true, ..frame(&fields, (false, false), Vec2::ZERO) });
        assert!(!ring.open);
        let mut did = Did::default();
        ring.step(&mut did, Frame { pad: true, ..frame(&fields, (false, false), Vec2::ZERO) });
        assert!(did.just.contains(&"car-weapon"), "{did:?}");
        assert!(!ring.open);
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
