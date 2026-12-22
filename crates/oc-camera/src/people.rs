//! Who minds being filmed, and who holds up the own phone when the player does something worth it.

use crate::{lines::Temper, luck::Luck};

/// How somebody of this kind takes it. The same person always the same way.
pub fn temper(officer: bool, criminal: bool, seed: u32) -> Temper {
    if officer {
        return Temper::Officer;
    }
    if criminal {
        return Temper::Criminal;
    }
    [Temper::Friendly, Temper::Friendly, Temper::Shy, Temper::Grumpy, Temper::Busy, Temper::Vain][Luck::of(&[seed.into(), 0xFACE]).below(6)]
}

/// Seconds the phone points at somebody before they mind.
const MINDS_AFTER: f64 = 1.1;
/// Between two of them, and before the same one speaks again.
const QUIET: f64 = 5.0;
const AGAIN: f64 = 60.0;

/// Whom the phone points at, and who has said something about it.
#[derive(Clone, Debug, Default)]
pub struct Gaze {
    on: Option<(u64, f64)>,
    spoke: Vec<(u64, f64)>,
}

impl Gaze {
    /// Call it a few times a second with whoever is in the middle of the picture. Returns whoever reacts now.
    pub fn look(&mut self, who: Option<u64>, now: f64) -> Option<u64> {
        let who = match (who, self.on) {
            (None, _) => {
                self.on = None;
                return None;
            }
            (Some(who), Some((on, _))) if on == who => who,
            (Some(who), _) => {
                self.on = Some((who, now));
                return None;
            }
        };
        self.spoke.retain(|s| now - s.1 < AGAIN && now >= s.1);
        let since = self.on?.1;
        let ready = now - since >= MINDS_AFTER && self.spoke.iter().all(|s| s.0 != who && now - s.1 >= QUIET);
        ready.then(|| {
            self.spoke.push((who, now));
            who
        })
    }
}

/// At most this many film the player at a time.
pub const FILMERS: usize = 2;
/// From here to there: nearer they rather run, further away nothing can be seen.
pub const REACH: (f32, f32) = (9.0, 45.0);
/// The player comes this near: the phone goes down, and with it the report.
pub const SCARED: f32 = 6.0;
/// One and the same player is not filmed anew within this time.
pub const NEXT: f64 = 12.0;

/// Whether this bystander is one who films. `act` numbers the crimes, so that it is not always the same people.
pub fn films(seed: u32, act: u32, away: f32) -> bool {
    (REACH.0..REACH.1).contains(&away) && Luck::of(&[seed.into(), act.into(), 0xF11]).unit() < 0.55
}

/// How long they film, and after how many seconds the police have it.
pub fn takes(seed: u32) -> (f64, f32) {
    let seconds = Luck::of(&[seed.into(), 0x5EC]).between(6.0, 9.0);
    (f64::from(seconds) + 1.0, seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_mind_after_a_while_and_only_once_a_minute() {
        let mut gaze = Gaze::default();
        let mut said = Vec::new();
        for n in 0..200 {
            let now = f64::from(n) * 0.5;
            // Ten seconds one, ten seconds another, and so on.
            let who = 1 + u64::from(n as u32 / 20 % 2);
            said.extend(gaze.look(Some(who), now).map(|w| (w, now)));
        }
        assert_eq!(said, [(1, 1.5), (2, 11.5), (1, 61.5), (2, 71.5)]);
        // A glance is not filming.
        let mut gaze = Gaze::default();
        assert!((0..50).all(|n| gaze.look((n % 2 == 0).then_some(1), f64::from(n)).is_none()));
    }

    #[test]
    fn about_half_film_and_only_from_a_good_distance() {
        let many = (0..1000).filter(|s| films(*s, 1, 20.0)).count();
        assert!((480..620).contains(&many), "{many}");
        assert!((0..100).all(|s| !films(s, 1, 4.0) && !films(s, 1, 80.0)));
        let (films, calls) = takes(7);
        assert!(films > f64::from(calls) && (6.0..9.0).contains(&calls));
        assert_eq!((temper(true, false, 3), temper(false, true, 3)), (Temper::Officer, Temper::Criminal));
        assert_eq!(temper(false, false, 11), temper(false, false, 11));
    }
}
