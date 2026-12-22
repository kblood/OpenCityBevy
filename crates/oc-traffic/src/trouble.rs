//! Where it is dangerous now: shots, blasts, soldiers, roadblocks. One short list; cars do not appear there, do not turn into a
//! street that leads there, and stop and turn round before they get there.

use glam::Vec2;

/// A circle to keep out of.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub at: Vec2,
    pub radius: f32,
    pub until: f64,
    /// Those who are in it get out as fast as they can.
    pub hot: bool,
}

/// How far cars keep away, for how many seconds after the last time, and whether it is hot.
pub type Size = (f32, f32, bool);
pub const SHOT: Size = (45.0, 28.0, true);
/// Where a bullet from afar lands.
pub const IMPACT: Size = (25.0, 26.0, true);
pub const BLAST: Size = (55.0, 33.0, true);
/// Soldiers and their vehicles in the street.
pub const SOLDIERS: Size = (40.0, 28.0, false);
/// A vehicle across the road to stop somebody.
pub const BLOCK: Size = (25.0, 28.0, false);

const MOST: usize = 16;
/// Two places this near each other are one.
const SAME: f32 = 12.0;

#[derive(Default)]
pub struct Trouble {
    pub places: Vec<Place>,
}
impl Trouble {
    pub fn note(&mut self, now: f64, at: Vec2, (radius, seconds, hot): Size) {
        let until = now + f64::from(seconds);
        if let Some(p) = self.places.iter_mut().find(|p| p.at.distance_squared(at) < SAME * SAME) {
            *p = Place { at: p.at.lerp(at, 0.3), radius: p.radius.max(radius), until: p.until.max(until), hot: p.hot || hot };
            return;
        }
        if self.places.len() >= MOST {
            // The one that is over first makes room.
            let first = (0..self.places.len()).min_by(|&a, &b| self.places[a].until.total_cmp(&self.places[b].until));
            match first.filter(|&i| self.places[i].until <= until) {
                Some(i) => _ = self.places.swap_remove(i),
                None => return,
            }
        }
        self.places.push(Place { at, radius, until, hot });
    }
    /// Forgets what is over.
    pub fn step(&mut self, now: f64) {
        self.places.retain(|p| now < p.until);
    }
    /// Is this place known already, for some seconds to come?
    pub fn knows(&self, now: f64, at: Vec2, seconds: f64) -> bool {
        self.places.iter().any(|p| p.until > now + seconds && p.at.distance_squared(at) < SAME * SAME)
    }
    /// The place that `p` is in, or less than `more` metres outside of.
    pub fn around(&self, p: Vec2, more: f32) -> Option<&Place> {
        self.places.iter().find(|q| q.at.distance_squared(p) < (q.radius + more).powi(2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_stays_short_and_forgets() {
        let mut t = Trouble::default();
        for n in 0..40 {
            t.note(f64::from(n), Vec2::X * 100.0 * n as f32, SHOT);
            // The same fight goes on.
            t.note(f64::from(n), Vec2::X * (100.0 * n as f32 + 5.0), SHOT);
        }
        assert_eq!(t.places.len(), MOST);
        assert!(t.around(Vec2::X * 3900.0, 0.0).is_some() && t.around(Vec2::X * 100.0, 0.0).is_none());
        t.step(39.0 + 27.0);
        assert!(t.around(Vec2::X * 3900.0, 0.0).is_some_and(|p| p.hot) && t.knows(66.0, Vec2::X * 3900.0, 0.5));
        t.step(39.0 + 29.0);
        assert!(t.places.is_empty());
    }
}
