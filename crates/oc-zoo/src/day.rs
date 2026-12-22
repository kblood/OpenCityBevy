//! What happens when: opening hours, feeding times, dusk. Hours count from 0 to 24; one of them lasts two minutes.

use crate::layout::*;

pub const OPENS: f32 = 8.0;
pub const CLOSES: f32 = 20.0;
/// Visitors leave from here on, and the turnstile lets everybody out.
pub const LAST_CALL: f32 = 19.5;
pub const GONE: f32 = 20.6;

pub fn is_open(hour: f32) -> bool {
    (OPENS..CLOSES).contains(&hour)
}
/// Everybody is on the way out.
pub fn is_closing(hour: f32) -> bool {
    (LAST_CALL..GONE).contains(&hour)
}
/// The animals that sleep at night sleep.
pub fn is_night(hour: f32) -> bool {
    !(6.0..21.0).contains(&hour)
}
/// The lion roars.
pub fn is_dusk(hour: f32) -> bool {
    (18.9..20.2).contains(&hour)
}

pub struct Meal {
    pub pen: usize,
    pub hour: f32,
    /// What the keeper says, and what it is.
    pub says: &'static str,
}
/// How long a feeding lasts, and how long before it the keeper sets out; in hours.
pub const LASTS: f32 = 0.5;
pub const EARLY: f32 = 0.4;

pub const MEALS: [Meal; 6] = [
    Meal { pen: PENGUINS, hour: 10.0, says: "Herring, one each. They have counted, so we count too." },
    Meal { pen: SEALS, hour: 11.5, says: "The clapping is not for us. It's for the bucket." },
    Meal { pen: ELEPHANTS, hour: 13.0, says: "Eighty kilos of hay before lunch. This is the starter." },
    Meal { pen: HIPPOS, hour: 14.5, says: "Whole melons. Stand back, he doesn't do pips." },
    Meal { pen: PLAIN, hour: 16.0, says: "Acacia for the tall ones. The striped ones get what falls." },
    Meal { pen: LIONS, hour: 18.0, says: "Beef. He'll get up for it. Watch closely, it's the only time." },
];

/// The meal that is served now.
pub fn serving(hour: f32) -> Option<&'static Meal> {
    MEALS.iter().find(|m| (m.hour..m.hour + LASTS).contains(&hour))
}
/// The meal the keeper and the crowd walk to, or stand at.
pub fn coming(hour: f32) -> Option<&'static Meal> {
    MEALS.iter().find(|m| (m.hour - EARLY..m.hour + LASTS).contains(&hour))
}
