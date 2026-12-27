//! Slant Motor Works: a repair, or a respray with the repair in it.

use crate::{dialog::Row, places::Bay};

pub const NAME: &str = "Slant Motor Works";
pub const BAY: Bay = Bay::new(220.719, 122.6, 3.6, 2.4, 0.0);
pub const REPAIR: i64 = 90;
pub const RESPRAY: i64 = 120;

pub const PAINTS: [(&str, u32); 6] =
    [("Sea glass", 0x34776d), ("Dune", 0xb49565), ("Mulberry", 0x81475e), ("Slate", 0x4b596a), ("Brick", 0x9a3a2c), ("Pitch", 0x1f2326)];

#[derive(Clone, Copy, Debug)]
pub struct Car {
    /// 1 new, 0 wrecked.
    pub shape: f32,
    pub paint: u32,
    pub stars: u8,
    /// The police see the player now.
    pub seen: bool,
    pub papers: Papers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Papers {
    /// It is his: nothing to register.
    Yours,
    /// They can be had for so much.
    For(i64),
    /// Nobody registers this: the city's vehicles, and what has no engine.
    Never,
}

/// The row that makes a car his own.
pub const REGISTER: &str = "register";
/// Papers and a plate, for a car that costs so much new: two fifths of that, in steps of $5. It pays to keep the car more than to
/// sell it again.
pub fn fee(list_price: i64) -> i64 {
    ((list_price * 2 + 24) / 25 * 5).max(80)
}

/// The row that leads to the workshop's own page.
pub const TUNING: &str = "workshop";

/// Why the mechanics touch nothing.
pub fn refusal(car: &Car) -> Option<&'static str> {
    if car.shape <= 0.0 {
        return Some("Past repair");
    }
    (car.stars > 0 && car.seen).then_some("Not with the cops watching")
}

/// A new colour while nobody looks: the police search for a car that is no more.
pub fn loses_police(car: &Car) -> bool {
    car.stars > 0 && refusal(car).is_none()
}

pub fn rows(car: &Car) -> Vec<Row> {
    let no = refusal(car);
    let fix = no.or((car.shape >= 0.995).then_some("Nothing to fix"));
    let note = if loses_police(car) { "The police lose you" } else { "Repair included" };
    let mut rows = vec![Row::new("repair", "Repair", REPAIR).refused(fix)];
    rows.extend(PAINTS.iter().map(|&(name, paint)| {
        Row::new(name, format!("Respray {name}"), RESPRAY).note(note).refused(no.or((car.paint == paint).then_some("Current colour")))
    }));
    let busy = no.or((car.stars > 0).then_some("Lose the police first"));
    let register = |price| Row::new(REGISTER, "Register the car", price);
    match car.papers {
        Papers::Yours => rows.push(register(0).note("It is registered to you").refused(Some("It is yours already"))),
        Papers::For(price) => rows.push(register(price).note("Papers and a new plate: the car is yours to keep").refused(busy)),
        Papers::Never => {}
    }
    rows.push(Row::new(TUNING, "Tuning", 0).note("Engine, brakes, tyres, two colours, plates and more").easy().refused(busy));
    rows
}
