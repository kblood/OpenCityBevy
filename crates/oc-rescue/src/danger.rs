//! Where it is too dangerous for people without a weapon: they wait at a distance until it is over.

use glam::Vec2;

/// This far round a shot it is not safe, and there they wait.
const REACH: f32 = 45.0;
const WAIT_AT: f32 = 60.0;
/// Shots this near to each other are one shooting.
const SAME: f32 = 15.0;
/// Seconds without a shot until they go in: by themselves, and when the police are there.
const QUIET: f64 = 20.0;
const QUIET_WITH_POLICE: f64 = 8.0;
/// Something that blew up is not a shooting.
pub const BLAST: f64 = 8.0;
const MOST: usize = 12;

#[derive(Clone, Debug, Default)]
pub struct Danger {
    /// Where, and until when.
    shots: Vec<(Vec2, f64)>,
    /// Where soldiers fight.
    pub fronts: Vec<(Vec2, f32)>,
}

impl Danger {
    pub fn shot(&mut self, at: Vec2, now: f64) {
        self.note(at, now + QUIET);
    }
    pub fn blast(&mut self, at: Vec2, now: f64) {
        self.note(at, now + BLAST);
    }
    fn note(&mut self, at: Vec2, until: f64) {
        if let Some(s) = self.shots.iter_mut().find(|s| s.0.distance(at) < SAME) {
            *s = (at, s.1.max(until));
            return;
        }
        if self.shots.len() >= MOST
            && let Some(first) = (0..self.shots.len()).min_by(|a, b| self.shots[*a].1.total_cmp(&self.shots[*b].1))
        {
            self.shots.swap_remove(first);
        }
        self.shots.push((at, until));
    }
    /// Forgets what is over. `police` says whether an officer stands there.
    pub fn step(&mut self, now: f64, police: impl Fn(Vec2) -> bool) {
        self.shots.retain(|(at, until)| now < if police(*at) { until - (QUIET - QUIET_WITH_POLICE) } else { *until });
    }
    /// Whether `p` is a bad place to be, and the middle and the size of the danger.
    pub fn at(&self, p: Vec2) -> Option<(Vec2, f32)> {
        let shot = self.shots.iter().find(|s| s.0.distance(p) < REACH).map(|s| (s.0, WAIT_AT));
        shot.or_else(|| self.fronts.iter().find(|(c, r)| c.distance(p) < *r).map(|(c, r)| (*c, r + 14.0)))
    }
    /// Where to wait instead of going to `goal`, on the side where `from` is.
    pub fn wait_for(&self, from: Vec2, goal: Vec2) -> Option<Vec2> {
        let (middle, far) = self.at(goal)?;
        Some(middle + (from - middle).normalize_or(Vec2::Y) * far)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_wait_outside_until_the_shooting_is_over_and_the_police_make_it_shorter() {
        for (police, over) in [(false, 20.0), (true, 8.0)] {
            let mut d = Danger::default();
            d.shot(Vec2::ZERO, 0.0);
            let place = d.wait_for(Vec2::X * 200.0, Vec2::X * 5.0).unwrap();
            assert!((place - Vec2::X * 60.0).length() < 0.01 && d.at(place).is_none());
            assert!(d.at(Vec2::X * 50.0).is_none());
            d.step(over - 0.1, |_| police);
            assert!(d.at(Vec2::ZERO).is_some());
            d.step(over + 0.1, |_| police);
            assert!(d.at(Vec2::ZERO).is_none());
        }
        let d = Danger { fronts: vec![(Vec2::ZERO, 50.0)], ..Danger::default() };
        assert_eq!(d.wait_for(Vec2::Y * 90.0, Vec2::ZERO), Some(Vec2::Y * 64.0));
    }

    #[test]
    fn a_long_fight_takes_no_more_room() {
        let mut d = Danger::default();
        (0..500).for_each(|i| d.shot(Vec2::X * (i % 50) as f32 * 20.0, i as f64));
        assert!(d.shots.len() <= MOST);
        assert!(d.at(Vec2::X * 980.0).is_some(), "the last one counts");
    }
}
