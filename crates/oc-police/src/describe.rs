//! What the police were told to look for: clothes and a car. It is known at once where somebody saw the suspect, reaches the others
//! over the radio, and fades when nobody has seen them for long.

#[cfg(feature = "game")]
use crate::wants::{Sign, SignOf};
use crate::{
    likeness::{Clothes, FITS},
    wanted::CarLook,
};
use glam::Vec2;

/// Officers this near hear it themselves; the others wait for the radio.
const NEAR: f32 = 60.0;
pub const RADIO: f64 = 6.0;
/// After this long unseen nobody recognises the suspect from afar any more.
pub const FADES: f64 = 150.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    /// `None` as long as nobody goes by clothes.
    pub clothes: Option<Clothes>,
    pub car: Option<CarLook>,
}

#[derive(Clone, Debug, Default)]
pub struct Word {
    look: Option<Look>,
    from: Vec2,
    told_at: f64,
    seen_at: f64,
}
impl Word {
    /// Somebody told the police, or an officer sees them now.
    pub fn saw(&mut self, look: &Look, at: Vec2, now: f64) {
        if self.look.as_ref() != Some(look) {
            (self.look, self.told_at) = (Some(look.clone()), now);
        }
        (self.from, self.seen_at) = (at, now);
    }
    pub fn look(&self) -> Option<&Look> {
        self.look.as_ref()
    }
    /// When this description was new.
    pub fn since(&self) -> f64 {
        self.told_at
    }
    /// Whether an officer at `who` has heard it. Without a description they go by the place alone.
    pub fn reached(&self, who: Vec2, now: f64) -> bool {
        self.look.is_none() || now - self.told_at >= RADIO || who.distance(self.from) < NEAR
    }
    /// Whether the suspect as they are now is still who everybody looks for.
    pub fn fits(&self, now_worn: &Look, now: f64) -> bool {
        let Some(told) = &self.look else { return true };
        // Behind the wheel nobody sees the clothes.
        !self.faded(now) && (now_worn.car.is_some() || told.clothes.zip(now_worn.clothes).is_none_or(|(a, b)| a.like(&b) >= FITS))
    }
    /// Too long ago to go by.
    pub fn faded(&self, now: f64) -> bool {
        self.look.is_some() && now - self.seen_at > FADES
    }
    pub fn forget(&mut self) {
        *self = Word::default();
    }
}

/// What the police go by, car first, and whether each of it is still so. Behind the wheel nobody sees the clothes, and on foot the
/// car they look for may still be the right one: neither counts against the other.
#[cfg(feature = "game")]
pub fn signs((car, clothes): (Option<&CarLook>, Option<&Clothes>), now: &Look) -> Vec<Sign> {
    let sign = |of, rgb, fits| Sign { of, colour: colour(rgb), fits };
    let car = car.map(|c| sign(SignOf::Car(c.model.clone()), c.paint, now.car.as_ref().is_none_or(|n| n == c)));
    let mut out: Vec<Sign> = car.into_iter().collect();
    if let Some(told) = clothes {
        let worn = now.clothes.filter(|_| now.car.is_none());
        let [top, legs, head] = worn.map_or([true; 3], |w| w.parts_like(told));
        out.push(sign(SignOf::Top, told.top.0, top));
        out.push(sign(SignOf::Legs, told.legs.0, legs));
        if told.masked {
            out.push(Sign { of: SignOf::Mask, colour: "", fits: worn.is_none_or(|w| w.masked) });
        } else {
            out.push(sign(SignOf::Head, told.head.0, head));
        }
    }
    out
}

/// The word for a colour, as somebody on the radio would say it. `rgb` is 0xrrggbb.
pub fn colour(rgb: u32) -> &'static str {
    let [_, r, g, b] = rgb.to_be_bytes().map(f32::from);
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let spread = high - low;
    if spread < 0.16 * high.max(60.0) {
        return match high {
            0.0..70.0 => "black",
            70.0..190.0 => "grey",
            _ => "white",
        };
    }
    let hue = if high == r {
        ((g - b) / spread).rem_euclid(6.0)
    } else if high == g {
        (b - r) / spread + 2.0
    } else {
        (r - g) / spread + 4.0
    } * 60.0;
    match hue {
        _ if high < 60.0 => "dark",
        15.0..45.0 if high < 170.0 => "brown",
        0.0..15.0 | 340.0.. => "red",
        15.0..45.0 => "orange",
        45.0..70.0 => "yellow",
        70.0..165.0 => "green",
        165.0..260.0 => "blue",
        260.0..300.0 => "purple",
        _ => "pink",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Top and trousers of one colour.
    fn in_all(colour: u32) -> Look {
        Look { clothes: Some(Clothes { top: (colour, 0), legs: (colour, 0), ..Clothes::default() }), car: None }
    }

    #[test]
    fn other_clothes_or_a_long_time_unseen_break_the_description() {
        let (mut word, red) = (Word::default(), in_all(0xb8453a));
        let blue = in_all(0x2f4f9a);
        assert!(word.fits(&blue, 0.0), "nobody told them anything");
        word.saw(&red, Vec2::ZERO, 10.0);
        assert!(word.fits(&red, 11.0) && !word.fits(&blue, 11.0));
        let car = Some(CarLook { model: "mote_hatch".into(), paint: 1 });
        assert!(word.fits(&Look { car, ..blue.clone() }, 11.0), "in a car only the car counts, which `Level` looks at");
        assert!(word.fits(&red, 10.0 + FADES) && !word.fits(&red, 10.1 + FADES));
        word.saw(&blue, Vec2::ZERO, 200.0);
        assert!(word.fits(&blue, 201.0), "seen in the new clothes");
        word.forget();
        assert!(word.fits(&red, 500.0));
    }

    #[cfg(feature = "game")]
    #[test]
    fn what_no_longer_fits_is_told_from_what_still_does() {
        let old = Clothes { top: (0xd98a2b, 0), legs: (0x3c5a99, 0), head: (0x1c1c20, 0), masked: false };
        let car = CarLook { model: "mote_hatch".into(), paint: 0xb8453a };
        let say = |now: &Look| -> Vec<(&str, bool)> { signs((Some(&car), Some(&old)), now).iter().map(|s| (s.colour, s.fits)).collect() };
        let new = Clothes { top: (0x1c1c20, 1), ..old };
        let walks = Look { clothes: Some(new), car: None };
        assert_eq!(say(&walks), [("red", true), ("orange", false), ("blue", true), ("black", true)]);
        let drives = Look { clothes: Some(new), car: Some(CarLook { paint: 0x3c5a99, ..car.clone() }) };
        assert_eq!(say(&drives), [("red", false), ("orange", true), ("blue", true), ("black", true)]);
        let hidden = Clothes { masked: true, ..old };
        let bare = Look { clothes: Some(old), car: None };
        assert!(signs((None, Some(&hidden)), &bare).iter().any(|s| s.of == SignOf::Mask && !s.fits));
        assert!(signs((None, None), &bare).is_empty());
    }

    #[test]
    fn the_radio_takes_a_moment_to_reach_everybody() {
        let mut word = Word::default();
        assert!(word.reached(Vec2::new(500.0, 0.0), 0.0));
        let look = in_all(0xb8453a);
        word.saw(&look, Vec2::ZERO, 100.0);
        assert!(word.reached(Vec2::new(50.0, 0.0), 100.0) && !word.reached(Vec2::new(90.0, 0.0), 105.0));
        // Seeing the same again is no news.
        word.saw(&look, Vec2::ZERO, 105.0);
        assert!(word.reached(Vec2::new(90.0, 0.0), 106.0));
    }

    #[test]
    fn colours_have_their_everyday_names() {
        for (rgb, name) in [
            (0xb8453a, "red"),
            (0xd98a2b, "orange"),
            (0xe2c04c, "yellow"),
            (0x6f9a4a, "green"),
            (0x3c5a99, "blue"),
            (0x6a4f9a, "purple"),
            (0x8a5a3c, "brown"),
            (0xdfe5ea, "white"),
            (0x7d7f80, "grey"),
            (0x1c1c20, "black"),
        ] {
            assert_eq!(colour(rgb), name, "{rgb:06x}");
        }
    }
}
