//! The dispatcher: how many cars come, when, and with how many officers. Each incident has a fixed number of cars; the dead are
//! not replaced for ever.

use crate::{flat, roads::Roads};
use glam::{Vec2, Vec3};

/// The first car is sent this long after the report, the next ones at this distance.
pub const FIRST: f64 = 4.0;
pub const NEXT: f64 = 2.5;
/// A new car for a lost one takes longer.
pub const REINFORCE: f64 = 10.0;
/// Cars come into the city this far away, unseen.
const RING: (f32, f32) = (40.0, 190.0);
const BEST: f32 = 96.0;

/// Cars at work at the same time. At five stars the army comes as well, so the police send no more than at four.
pub fn units(stars: u8) -> u32 {
    [0, 1, 2, 4, 5, 5][stars.min(5) as usize]
}
/// Cars that may come later for lost ones, in the whole incident.
pub fn reserves(stars: u8) -> u32 {
    [0, 1, 2, 3, 4, 4][stars.min(5) as usize]
}
pub fn crew(stars: u8) -> u8 {
    match stars {
        0..=3 => 2,
        _ => 3,
    }
}

#[derive(Clone, Debug, Default)]
pub struct Dispatcher {
    next: Option<f64>,
    sent: u32,
    worst: u8,
    live: u32,
    /// Cars somebody asked for, beyond what the stars bring.
    extra: u32,
}
impl Dispatcher {
    /// Whether to send a car now. `live` counts the cars that still have an officer at work.
    pub fn step(&mut self, now: f64, stars: u8, live: u32) -> bool {
        if stars == 0 {
            *self = Dispatcher::default();
            return false;
        }
        self.worst = self.worst.max(stars);
        let next = self.next.get_or_insert(now + FIRST);
        if live < self.live {
            *next = next.max(now + REINFORCE);
        }
        self.live = live;
        now >= *next && live < units(stars) + self.extra && self.sent < units(self.worst) + reserves(self.worst) + self.extra
    }
    /// A car is on its way.
    pub fn sent(&mut self, now: f64) {
        self.sent += 1;
        self.live += 1;
        self.next = Some(now + NEXT);
    }
    /// Officers ask for one more car, which takes as long as one for a lost car. Whether they get it: once in an incident.
    pub fn help(&mut self, now: f64) -> bool {
        let first = self.extra == 0;
        if first {
            (self.extra, self.next) = (1, Some(self.next.unwrap_or(now).max(now + REINFORCE)));
        }
        first
    }
    /// A whole car with its crew was taken back unhurt, so another may come instead.
    pub fn back(&mut self) {
        self.sent = self.sent.saturating_sub(1);
        self.live = self.live.saturating_sub(1);
    }
    pub fn cars_sent(&self) -> u32 {
        self.sent
    }
}

/// How far from the army's fight the police stand.
const CORDON: f32 = 14.0;
/// And how far from whom the army fights, who may be at the edge of the circle: bullets go past them.
const ASIDE: f32 = 20.0;
/// The ways out of a circle are so far apart, and always the same: were they to turn with whoever walks, they would lead elsewhere
/// at every step, and between obstacles nobody would come to a decision.
const WAY_OUT: f32 = std::f32::consts::TAU / 18.0;

/// Where soldiers fight the police stay out: the place to wait instead of `to`, on the side where `at` is. `fronts` are circles.
pub fn hold_back(fronts: &[(Vec2, f32)], at: Vec2, to: Vec2) -> Option<Vec2> {
    hold_further(fronts, at, to, 0.0)
}

/// The same, `more` metres further out.
pub fn hold_further(fronts: &[(Vec2, f32)], at: Vec2, to: Vec2, more: f32) -> Option<Vec2> {
    let (middle, radius) = fronts.iter().find(|(c, r)| c.distance(to) < *r)?;
    Some(*middle + (at - *middle).normalize_or(Vec2::Y) * (radius + CORDON + more))
}

/// Where an officer without a car goes when the army fights at `spot` or where they stand themselves: out of all `fronts` by the
/// nearest way that ends at a `good` place, if there is one straight along an `open` way that leads no deeper in. Whoever is out
/// already stays there. Nothing when it does not concern them.
pub fn make_way(fronts: &[(Vec2, f32)], at: Vec2, spot: Vec2, good: impl Fn(Vec2) -> bool, open: impl Fn(Vec2) -> bool) -> Option<Vec2> {
    let target = fronts.iter().any(|(c, r)| c.distance(spot) < *r).then_some((spot, ASIDE));
    let inside = |p: Vec2, more: f32| fronts.iter().copied().chain(target).find(|(c, r)| c.distance(p) < r + more);
    let Some((middle, radius)) = inside(at, CORDON * 0.5) else { return target.map(|_| at) };
    let nearest = (crate::yaw_of((at - middle).normalize_or(Vec2::Y)) / WAY_OUT).round();
    let out = |turn: f32| middle + crate::ahead((nearest + turn) * WAY_OUT) * (radius + CORDON);
    let mut ways = (0..=8).flat_map(|i| [1.0, -1.0].map(|side| out(i as f32 * side)));
    let fine = |q: &Vec2| inside(*q, CORDON * 0.5).is_none() && good(*q);
    let straight = ways.clone().find(|q| (*q - at).dot(at - middle) >= 0.0 && fine(q) && open(*q));
    Some(straight.or_else(|| ways.find(fine)).unwrap_or(out(0.0)))
}

/// Whether the camera could see something appear at `p`.
pub fn in_picture(eye: Vec3, forward: Vec3, p: Vec2, reach: f32) -> bool {
    let to = p - flat(eye);
    let far = to.length();
    far < 12.0 || (far < reach && to.dot(flat(forward).normalize_or_zero()) > far * 0.55)
}

/// Whether `at` is in the army's fight or too near to it. Officers leave there or stay out by themselves, and nobody leads them back.
pub fn embattled(fronts: &[(Vec2, f32)], at: Vec2) -> bool {
    fronts.iter().any(|(c, r)| c.distance(at) < r + CORDON * 0.5)
}

/// A place on a lane for a new car: out of the picture and free, at a good distance from `goal`. Returns the point and heading.
pub fn entry(roads: &Roads, goal: Vec2, usable: impl Fn(Vec2, f32) -> bool, mut chance: impl FnMut() -> f32) -> Option<(Vec2, f32)> {
    let mut best: Option<(f32, Vec2, f32)> = None;
    for e in roads.edges.iter().filter(|e| e.lane && e.path.length() > 14.0) {
        let mut s = 7.0;
        while s < e.path.length() - 6.0 {
            let (p, yaw) = e.path.sample(s);
            s += 15.0;
            let far = p.distance(goal);
            if !(RING.0..=RING.1).contains(&far) {
                continue;
            }
            // Rather heading there than away.
            let toward = crate::ahead(yaw).dot(goal - p) / far;
            let score = (far - BEST).abs() - 25.0 * toward + 40.0 * chance();
            if best.is_none_or(|b| score < b.0) && usable(p, yaw) {
                best = Some((score, p, yaw));
            }
        }
    }
    best.map(|(_, p, yaw)| (p, yaw))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::{Roads, tests::block};

    #[test]
    fn the_first_car_takes_time_and_the_number_is_bounded_for_ever() {
        for stars in 1..=5u8 {
            let mut d = Dispatcher::default();
            let (mut live, mut first, mut last_loss) = (0, None, 0.0);
            for i in 0..60 * 60 * 10 {
                let now = i as f64 * 0.1;
                // Somebody shoots a whole crew every eight seconds, for an hour.
                if live > 0 && now - last_loss > 8.0 {
                    (live, last_loss) = (live - 1, now);
                }
                if d.step(now, stars, live) {
                    d.sent(now);
                    live += 1;
                    first.get_or_insert(now);
                    assert!(live <= units(stars));
                }
            }
            assert!(first.unwrap() >= FIRST);
            assert_eq!(d.cars_sent(), units(stars) + reserves(stars));
            assert!(d.cars_sent() * crew(stars) as u32 <= 40);
            d.step(4000.0, 0, 0);
            assert!(!d.step(4000.0, stars, 0) && d.step(4000.0 + FIRST, stars, 0), "a new incident starts afresh");
        }
    }

    #[test]
    fn who_asks_for_help_gets_one_car_once_and_not_at_once() {
        let mut d = Dispatcher::default();
        let mut live = 0;
        let mut send = |d: &mut Dispatcher, from: u32, to: u32| {
            for now in from..to {
                if d.step(f64::from(now), 2, live) {
                    d.sent(f64::from(now));
                    live += 1;
                }
            }
            live
        };
        assert_eq!(send(&mut d, 0, 40), units(2));
        assert!(d.help(40.0) && !d.help(41.0));
        assert_eq!(send(&mut d, 41, 50), units(2), "it takes its time");
        assert!(!d.help(50.0));
        assert_eq!(send(&mut d, 50, 200), units(2) + 1);
    }

    #[test]
    fn new_cars_start_out_of_sight() {
        let roads = Roads::parse(&block()).unwrap();
        let (eye, forward) = (Vec3::new(0.0, 2.0, -98.0), Vec3::X);
        let hidden = |p: Vec2, _: f32| !in_picture(eye, forward, p, 90.0);
        let mut n = 0u32;
        for _ in 0..20 {
            let (p, _) = entry(&roads, Vec2::new(0.0, -98.0), hidden, || {
                n = n.wrapping_mul(1664525).wrapping_add(1013904223);
                (n >> 16) as f32 / 65536.0
            })
            .unwrap();
            assert!(p.distance(flat(eye)) >= 40.0 && hidden(p, 0.0));
        }
    }

    #[test]
    fn the_police_wait_outside_where_soldiers_fight() {
        let fronts = [(Vec2::new(100.0, 0.0), 40.0)];
        let wait = hold_back(&fronts, Vec2::new(-50.0, 0.0), Vec2::new(110.0, 5.0)).unwrap();
        assert!((wait - Vec2::new(46.0, 0.0)).length() < 0.1, "{wait}");
        assert_eq!(hold_back(&fronts, Vec2::ZERO, Vec2::new(30.0, 0.0)), None);
        // On foot: out of both circles, not into a wall, and not back in.
        let fronts = [(Vec2::new(100.0, 0.0), 40.0), (Vec2::new(40.0, 0.0), 30.0)];
        let (at, spot) = (Vec2::new(80.0, 0.0), Vec2::new(100.0, 0.0));
        let to = make_way(&fronts, at, spot, |q| q.y < 0.0, |_| true).unwrap();
        assert!(to.y < 0.0 && fronts.iter().all(|(c, r)| c.distance(to) > *r), "{to}");
        assert_eq!(make_way(&fronts, to, spot, |_| true, |_| true), Some(to));
        assert_eq!(make_way(&fronts, to, Vec2::new(300.0, 0.0), |_| true, |_| true), None);
        // The suspect at the edge of the circle: nobody stays right behind them, where the bullets go.
        let (fronts, at) = ([(Vec2::new(19.0, 0.0), 24.0)], Vec2::new(-13.0, 0.0));
        let to = make_way(&fronts, at, Vec2::ZERO, |_| true, |_| true).unwrap();
        assert!(to.length() > ASIDE + 5.0 && to.distance(fronts[0].0) > 30.0, "{to}");
        assert_eq!(make_way(&fronts, to, Vec2::ZERO, |_| true, |_| true), Some(to));
        // A wall on the one side: out on the other, not round it through the fight.
        let to = make_way(&fronts, at, Vec2::ZERO, |_| true, |q| q.y < 0.0).unwrap();
        assert!(to.y < 0.0 && (to - at).dot(at - fronts[0].0) >= 0.0, "{to}");
        // No open way at all: some way is better than none.
        assert!(make_way(&fronts, at, Vec2::ZERO, |_| true, |_| false).unwrap().distance(fronts[0].0) > 30.0);
        assert_eq!((units(5), crew(5), reserves(5)), (units(4), crew(4), reserves(4)), "the army comes instead of more police");
    }

    #[test]
    fn two_officers_who_leave_a_fight_come_to_rest() {
        // A house on the one side and a wall on the other, as `good` and `open` tell of them.
        let good = |q: Vec2| !(q.x > 20.0 && q.y.abs() < 12.0);
        let open = |at: Vec2, q: Vec2| good(q) && (at.x > -9.0) == (q.x > -9.0);
        let spot = Vec2::new(-4.0, 6.0);
        for (middle, radius) in [(Vec2::ZERO, 26.0), (Vec2::new(18.0, 4.0), 24.0)] {
            let fronts = [(middle, radius)];
            for i in 0..90 {
                // Side by side, and across the fight from each other, where the ways of the two cross.
                let start = middle + Vec2::from_angle(i as f32 * 2.4) * (1.0 + 0.25 * i as f32);
                let mut pair = [start, if i % 2 == 0 { start + Vec2::X * 0.7 } else { 2.0 * middle - start }];
                let mut rests = 0;
                for _ in 0..600 {
                    let before = pair;
                    for at in &mut pair {
                        if let Some(to) = make_way(&fronts, *at, spot, good, |q| open(*at, q)) {
                            *at += (to - *at).clamp_length_max(0.3);
                        }
                    }
                    rests = if pair == before { rests + 1 } else { 0 };
                }
                assert!(rests > 300, "from {start}: still on the way, {pair:?}");
                assert!(pair.iter().all(|at| !embattled(&fronts, *at)), "from {start}: {pair:?}");
            }
        }
    }
}
