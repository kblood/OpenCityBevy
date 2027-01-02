//! Hidden in a car: whether the police connect the person in a car with the one they look for. An unknown car hides its people from an
//! officer unless the officer is near enough, with a free line through the glass, to look in. Open cars, motorbikes and bicycles hide
//! nobody. A car is made known by being seen getting in, by shooting from it, or by driving like a fool; a car the police describe is
//! known too.

use crate::wanted::CarLook;

/// The glass the police look through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glass {
    /// No roof or glass worth the name: an open car, a motorbike, a bicycle. Nothing is hidden.
    Open,
    /// Ordinary glass.
    Clear,
    /// Tinted: from the front only, through the windscreen.
    Tinted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Day,
    Night,
}

/// Where the officer stands when they look in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Angle {
    Front,
    Side,
    Back,
}

/// Clear glass by day, from the side or the front, in metres.
pub const DAY: f32 = 12.0;
/// Clear glass at night.
pub const NIGHT: f32 = 6.0;
/// Clear glass when the person stands still beside the officer, for longer.
pub const STILL: f32 = 20.0;
/// Clear glass from behind: hardly.
pub const BACK: f32 = 2.0;
/// Tinted glass, through the windscreen only.
pub const TINTED: f32 = 4.0;
/// Seconds an officer needs the free look before the car is known.
pub const RECOGNISE: f32 = 2.0;

/// How far an officer can look in and know who sits in the car, in metres; None when the car shows nothing (an open car): the
/// ordinary look applies then.
pub fn look_in(glass: Glass, angle: Angle, light: Light, still_beside: bool) -> Option<f32> {
    Some(match glass {
        Glass::Open => return None,
        Glass::Tinted if angle == Angle::Front => TINTED,
        Glass::Tinted => 0.0,
        Glass::Clear if angle == Angle::Back => BACK,
        Glass::Clear if still_beside => STILL,
        Glass::Clear if light == Light::Day => DAY,
        Glass::Clear => NIGHT,
    })
}

/// Whether the car hides its people from an officer this far away. A known car hides nobody.
pub fn hides(known: bool, glass: Glass, angle: Angle, light: Light, still_beside: bool, distance: f32) -> bool {
    if known {
        return false;
    }
    look_in(glass, angle, light, still_beside).is_some_and(|reach| distance > reach)
}

/// Whether the car is one the police describe: the same model in the same paint.
pub fn is_described(car: &CarLook, told: Option<&CarLook>) -> bool {
    told.is_some_and(|t| t == car)
}

/// Whether the car is made known by what was seen of it: getting in in sight of somebody, shooting from it, or reckless driving.
pub fn made_known(seen_getting_in: bool, shot_from: bool, reckless: bool) -> bool {
    seen_getting_in || shot_from || reckless
}

/// What the small sign near the stars says about the car.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarSign {
    /// The police know the car.
    Known,
    /// Nobody has a free look into it.
    NotKnown,
    /// An officer has the free look, and is about to recognise it.
    AboutToBeRecognised,
}

/// The sign for a car. `looked` is how many seconds an officer has had a free look into it; None when nobody has one.
pub fn sign(known: bool, looked: Option<f32>) -> CarSign {
    if known || looked.is_some_and(|s| s >= RECOGNISE) {
        CarSign::Known
    } else if looked.is_some() {
        CarSign::AboutToBeRecognised
    } else {
        CarSign::NotKnown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_cars_hide_nobody() {
        assert_eq!(look_in(Glass::Open, Angle::Side, Light::Day, false), None);
        assert!(!hides(false, Glass::Open, Angle::Side, Light::Day, false, 40.0));
    }

    #[test]
    fn clear_glass_reaches_12_m_by_day_6_m_at_night_and_hardly_from_behind() {
        assert!(!hides(false, Glass::Clear, Angle::Side, Light::Day, false, 11.0), "seen at 11 m by day");
        assert!(hides(false, Glass::Clear, Angle::Side, Light::Day, false, 13.0), "hidden at 13 m by day");
        assert!(!hides(false, Glass::Clear, Angle::Front, Light::Night, false, 5.0), "seen at 5 m at night");
        assert!(hides(false, Glass::Clear, Angle::Front, Light::Night, false, 7.0), "hidden at 7 m at night");
        assert!(hides(false, Glass::Clear, Angle::Back, Light::Day, false, 3.0), "hidden from behind at 3 m");
        assert!(!hides(false, Glass::Clear, Angle::Back, Light::Day, false, 1.5), "seen from behind at 1.5 m");
    }

    #[test]
    fn standing_still_beside_the_car_gives_the_officer_20_m() {
        assert!(!hides(false, Glass::Clear, Angle::Side, Light::Night, true, 18.0));
        assert!(hides(false, Glass::Clear, Angle::Side, Light::Night, true, 21.0));
    }

    #[test]
    fn tinted_glass_shows_only_through_the_windscreen() {
        assert!(!hides(false, Glass::Tinted, Angle::Front, Light::Day, false, 3.0));
        assert!(hides(false, Glass::Tinted, Angle::Front, Light::Day, false, 5.0));
        assert!(hides(false, Glass::Tinted, Angle::Side, Light::Day, false, 1.0), "tinted from the side: hidden at 1 m");
    }

    #[test]
    fn a_known_car_hides_nobody() {
        assert!(!hides(true, Glass::Tinted, Angle::Side, Light::Night, false, 30.0));
    }

    #[test]
    fn a_described_car_is_known_and_a_made_known_one_too() {
        let car = CarLook { model: "mote_hatch".into(), paint: 0x3c5a99 };
        assert!(is_described(&car, Some(&car)));
        assert!(!is_described(&car, None));
        assert!(!is_described(&car, Some(&CarLook { paint: 1, ..car.clone() })));
        assert!(made_known(false, true, false), "shooting from it makes it known");
        assert!(made_known(true, false, false), "being seen getting in makes it known");
        assert!(made_known(false, false, true), "reckless driving makes it known");
        assert!(!made_known(false, false, false));
    }

    #[test]
    fn the_sign_is_not_known_then_about_to_be_recognised_then_known() {
        assert_eq!(sign(false, None), CarSign::NotKnown);
        assert_eq!(sign(false, Some(1.0)), CarSign::AboutToBeRecognised);
        assert_eq!(sign(false, Some(RECOGNISE)), CarSign::Known);
        assert_eq!(sign(true, None), CarSign::Known);
    }
}
