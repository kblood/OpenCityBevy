//! What the player has done so far: how far they went, what they earned, what the police know, how it ended. Counted from the
//! contract's facts, kept in the save, and shown on the statistics page of the pause menu.

use serde::{Deserialize, Serialize};

#[cfg(feature = "game")]
pub mod plugin;

/// How somebody gets about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Foot,
    Wheels,
    /// Beside a driver.
    Lift,
    Boat,
    Air,
}

/// Everything since the new game. A field that an old save lacks starts at nothing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
#[serde(default)]
pub struct Tally {
    pub seconds: f64,
    /// Metres by [`By`].
    pub way: [f64; 5],
    /// The fastest on wheels, m/s.
    pub fastest: f32,
    pub earned: i64,
    pub spent: i64,
    pub jobs_won: u32,
    pub jobs_lost: u32,
    pub cars_taken: u32,
    pub shots: u32,
    /// Shots that hit somebody.
    pub hits: u32,
    pub deaths: u32,
    pub arrests: u32,
    pub most_stars: u8,
    /// Times the police gave up.
    pub escapes: u32,
}

/// Faster than this nobody goes in this game: such a step is a jump to another place.
const SANE: f32 = 150.0;

impl Tally {
    pub fn moved(&mut self, by: By, speed: f32, dt: f32) {
        self.seconds += f64::from(dt);
        if !(0.05..SANE).contains(&speed) {
            return;
        }
        self.way[by as usize] += f64::from(speed * dt);
        if by == By::Wheels {
            self.fastest = self.fastest.max(speed);
        }
    }

    pub fn money(&mut self, change: i64) {
        if change > 0 {
            self.earned = self.earned.saturating_add(change);
        } else {
            self.spent = self.spent.saturating_add(change.saturating_neg());
        }
    }

    /// The stars before and now. They also go when the player is caught or dies; that is no escape.
    pub fn stars(&mut self, before: u8, now: u8, caught: bool) {
        self.most_stars = self.most_stars.max(now);
        if before > 0 && now == 0 && !caught {
            self.escapes += 1;
        }
    }

    /// The page, line by line.
    pub fn rows(&self) -> Vec<(String, String)> {
        let minutes = (self.seconds / 60.0) as u64;
        let way = |by: By| far(self.way[by as usize]);
        let mut rows = vec![
            ("Time played", format!("{}:{:02} h", minutes / 60, minutes % 60)),
            ("On foot", way(By::Foot)),
            ("At the wheel", way(By::Wheels)),
        ];
        let seldom = [("As a passenger", By::Lift), ("By boat", By::Boat), ("In the air", By::Air)];
        rows.extend(seldom.into_iter().filter(|s| self.way[s.1 as usize] >= 1.0).map(|s| (s.0, way(s.1))));
        rows.extend([
            ("Fastest", format!("{:.0} km/h", self.fastest * 3.6)),
            ("Earned", dollars(self.earned)),
            ("Spent or lost", dollars(self.spent)),
            ("Jobs done", self.jobs_won.to_string()),
            ("Jobs failed", self.jobs_lost.to_string()),
            ("Cars taken", self.cars_taken.to_string()),
            ("Shots fired", self.shots.to_string()),
            (
                "Shots that hit",
                if self.shots == 0 { "-".into() } else { format!("{} %", u64::from(self.hits) * 100 / u64::from(self.shots)) },
            ),
            ("Most stars", self.most_stars.to_string()),
            ("Escapes", self.escapes.to_string()),
            ("Arrests", self.arrests.to_string()),
            ("In hospital", self.deaths.to_string()),
        ]);
        rows.into_iter().map(|(a, b)| (a.to_string(), b)).collect()
    }
}

fn far(metres: f64) -> String {
    if metres < 1000.0 { format!("{metres:.0} m") } else { format!("{:.1} km", metres / 1000.0) }
}

fn dollars(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::from(if n < 0 { "-$" } else { "$" });
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(t: &Tally, name: &str) -> String {
        t.rows().into_iter().find(|r| r.0 == name).map_or("(none)".into(), |r| r.1)
    }

    #[test]
    fn the_way_is_counted_by_what_one_goes_with_and_jumps_do_not_count() {
        let mut t = Tally::default();
        for _ in 0..100 {
            t.moved(By::Foot, 2.0, 0.1);
            t.moved(By::Wheels, 20.0, 0.1);
        }
        t.moved(By::Wheels, 9000.0, 0.1);
        t.moved(By::Foot, f32::NAN, 0.1);
        assert_eq!((shown(&t, "On foot"), shown(&t, "At the wheel")), ("20 m".into(), "200 m".into()));
        assert_eq!((shown(&t, "Fastest"), shown(&t, "By boat")), ("72 km/h".into(), "(none)".into()));
        t.way[By::Boat as usize] = 12_340.0;
        assert_eq!(shown(&t, "By boat"), "12.3 km");
    }

    #[test]
    fn money_stars_and_shots() {
        let mut t = Tally::default();
        t.money(1_234_567);
        t.money(-950);
        assert_eq!((shown(&t, "Earned"), shown(&t, "Spent or lost")), ("$1,234,567".into(), "$950".into()));
        t.stars(0, 3, false);
        t.stars(3, 0, false);
        t.stars(2, 0, true);
        t.stars(0, 0, false);
        assert_eq!((t.most_stars, t.escapes), (3, 1));
        assert_eq!(shown(&t, "Shots that hit"), "-");
        (t.shots, t.hits) = (8, 2);
        assert_eq!(shown(&t, "Shots that hit"), "25 %");
    }

    #[test]
    fn an_old_save_without_some_numbers_can_be_read() {
        let t: Tally = serde_json::from_str(r#"{"seconds": 5400.0, "arrests": 2, "gone": 1}"#).unwrap();
        assert_eq!((shown(&t, "Time played"), t.arrests, t.shots), ("1:30 h".into(), 2, 0));
        let again: Tally = serde_json::from_value(serde_json::to_value(&t).unwrap()).unwrap();
        assert_eq!(again, t);
    }
}
