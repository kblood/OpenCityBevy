//! Who drives past a vehicle of ours that stands in the street, and who waits behind it. Only for the log, which shows by that whether
//! it shuts its lane.

use crate::{Plan, wrap};
use glam::Vec2;

/// Cars are followed from this far behind it, and as long as they are within so many metres to its left and right.
const BEHIND: f32 = 30.0;
const BESIDE: f32 = 8.0;
const LOST: f32 = 40.0;
/// It is in the way of whoever would get nearer to it than this.
const MARGIN: f32 = 0.3;
/// Whoever has stood behind it for so many seconds is told of.
const WAITS: f64 = 15.0;
/// The other side of the road is free when nobody is on it from here to there, along the road and to the left of the vehicle. Somebody
/// who comes from further off is not there yet when a car has got past.
const ALONG: (f32, f32) = (-10.0, 90.0);
const ACROSS: (f32, f32) = (0.9, 5.5);

/// A car with somebody at the wheel.
#[derive(Clone, Copy, Debug)]
pub struct Car {
    pub who: u64,
    pub plan: Plan,
    pub speed: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// It is past, so many metres to the left of it, after standing for so many seconds. `shut` when it was in this car's way.
    Past { who: u64, left: f32, shut: bool, waited: f64 },
    /// It still waits, `gap` metres behind it, as number `place` in the queue. For `free` seconds of that the other side was free.
    Waits { who: u64, gap: f32, place: usize, free: f64 },
}

#[derive(Clone, Copy, Debug)]
struct Behind {
    who: u64,
    shut: bool,
    waited: f64,
    free: f64,
    told: bool,
}

/// One of our vehicles for as long as it stands.
#[derive(Clone, Debug)]
pub struct Stood {
    pub van: Plan,
    pub since: f64,
    now: f64,
    behind: Vec<Behind>,
    /// How many drove past, how many of those who waited were told of, and how many it was in the way of went elsewhere.
    pub past: u32,
    pub waited: u32,
    pub elsewhere: u32,
    /// The longest anybody waited.
    pub longest: f64,
    /// Seconds with any car near it: without one this says nothing about the lane.
    pub about: f64,
}
impl Stood {
    pub fn new(van: Plan, now: f64) -> Stood {
        Stood { van, since: now, now, behind: vec![], past: 0, waited: 0, elsewhere: 0, longest: 0.0, about: 0.0 }
    }

    /// Called a few times a second with every car that is driven, but for the vehicle itself.
    pub fn step(&mut self, now: f64, cars: impl IntoIterator<Item = Car>) -> Vec<News> {
        let dt = (now - self.now).clamp(0.0, 1.0);
        self.now = now;
        let van = self.van;
        let near = |q: Vec2| q.x.abs() < BESIDE && (-LOST..ALONG.1).contains(&q.y);
        let seen: Vec<(Car, Vec2)> = cars.into_iter().map(|c| (c, van.local(c.plan.at))).filter(|c| near(c.1)).collect();
        let in_way = |c: &Car, q: Vec2| q.y < 0.0 && q.x.abs() < van.half.x + c.plan.half.x + MARGIN;
        let elsewhere = &mut self.elsewhere;
        self.behind.retain(|b| {
            let here = seen.iter().any(|c| c.0.who == b.who);
            *elsewhere += u32::from(!here && b.shut);
            here
        });
        if seen.iter().any(|c| c.1.y < LOST) {
            self.about += dt;
        }
        let mut news = vec![];
        for &(car, q) in &seen {
            let who = car.who;
            let touch = van.half.y + car.plan.half.y;
            let i = match self.behind.iter().position(|b| b.who == who) {
                Some(i) => i,
                None => {
                    let follows = wrap(car.plan.yaw - van.yaw).abs() < 0.8 && (-BEHIND..-touch).contains(&q.y);
                    if !follows {
                        continue;
                    }
                    self.behind.push(Behind { who, shut: false, waited: 0.0, free: 0.0, told: false });
                    self.behind.len() - 1
                }
            };
            if q.y > touch {
                let b = self.behind.swap_remove(i);
                self.past += 1;
                news.push(News::Past { who, left: -q.x, shut: b.shut, waited: b.waited });
                continue;
            }
            let b = &mut self.behind[i];
            b.shut |= in_way(&car, q);
            if !b.shut || car.speed > 0.5 {
                continue;
            }
            b.waited += dt;
            let taken = |q: Vec2| (ALONG.0..ALONG.1).contains(&q.y) && (van.half.x + ACROSS.0..van.half.x + ACROSS.1).contains(&-q.x);
            if !seen.iter().any(|c| c.0.who != who && taken(c.1)) {
                b.free += dt;
            }
            self.longest = self.longest.max(b.waited);
            if b.waited >= WAITS && !b.told {
                b.told = true;
                self.waited += 1;
                let place = 1 + seen.iter().filter(|o| o.0.who != who && o.1.y > q.y && in_way(&o.0, o.1)).count();
                news.push(News::Waits { who, gap: -q.y - touch, place, free: b.free });
            }
        }
        news
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ahead, right};
    use std::f32::consts::{FRAC_PI_2, PI};

    /// It stands in its lane, and points east.
    fn stands() -> Stood {
        Stood::new(Plan { at: Vec2::new(100.0, 50.0), yaw: FRAC_PI_2, half: Vec2::new(1.1, 3.15) }, 0.0)
    }
    /// A car so far to the right of it and so far before it.
    fn car(who: u64, x: f32, y: f32, speed: f32) -> Car {
        let at = Vec2::new(100.0, 50.0) + right(FRAC_PI_2) * x + ahead(FRAC_PI_2) * y;
        Car { who, plan: Plan { at, yaw: FRAC_PI_2, half: Vec2::new(0.95, 2.2) }, speed }
    }
    fn towards(mut c: Car) -> Car {
        c.plan.yaw += PI;
        c
    }

    /// The only news: who is past, how many tenths of a metre to the left, whether it was in their way, and how long they stood.
    fn past(news: Vec<News>) -> (u64, i32, bool, f64) {
        match news[..] {
            [News::Past { who, left, shut, waited }] => (who, (left * 10.0).round() as i32, shut, waited),
            _ => panic!("{news:?}"),
        }
    }

    #[test]
    fn whoever_turns_out_and_gets_by_has_driven_past() {
        let mut s = stands();
        assert!(s.step(0.5, [car(1, -0.6, -20.0, 9.0)]).is_empty());
        for i in 2..10 {
            assert!(s.step(i as f64 * 0.5, [car(1, -0.6, -8.0, 0.0)]).is_empty());
        }
        // Beside it is not past it.
        assert!(s.step(5.0, [car(1, -3.3, 2.0, 5.0)]).is_empty());
        assert_eq!(past(s.step(5.5, [car(1, -3.3, 6.0, 5.0)])), (1, 33, true, 4.0));
        assert!(s.step(6.0, [car(1, -0.6, 12.0, 9.0)]).is_empty(), "only once");
        assert_eq!((s.past, s.waited, s.elsewhere, s.longest), (1, 0, 0, 4.0));
    }

    #[test]
    fn beside_the_lane_it_is_in_nobodys_way() {
        let mut s = stands();
        s.step(0.5, [car(1, -2.9, -20.0, 9.0), towards(car(2, -6.0, 20.0, 9.0))]);
        // A red light further on, not the vehicle.
        for i in 2..60 {
            assert!(s.step(i as f64 * 0.5, [car(1, -2.9, -8.0, 0.0), towards(car(2, -6.0, -20.0, 9.0))]).is_empty());
        }
        assert_eq!(past(s.step(30.0, [car(1, -2.9, 6.0, 9.0)])), (1, 29, false, 0.0));
        assert_eq!((s.past, s.elsewhere), (1, 0), "whoever comes towards it does not count");
    }

    #[test]
    fn a_queue_behind_it_is_told_of_once_with_how_long_the_other_side_was_free() {
        let mut s = stands();
        let mut told = vec![];
        for i in 1..=40 {
            let now = i as f64 * 0.5;
            // For the first five seconds somebody comes towards them.
            let other = towards(car(3, -3.9, if now <= 5.0 { 80.0 } else { 100.0 }, 9.0));
            told.extend(s.step(now, [car(2, 0.0, -14.35, 0.0), car(1, 0.0, -7.35, 0.0), other]).into_iter().map(|n| (now, n)));
        }
        assert_eq!(told.len(), 2, "{told:?}");
        for (now, news) in told {
            let News::Waits { who, gap, place, free } = news else { panic!("{news:?}") };
            assert_eq!((now, place as u64, free), (15.0, who, 10.0));
            assert!((gap - if who == 1 { 2.0 } else { 9.0 }).abs() < 0.01, "{gap}");
        }
        assert_eq!((s.waited, s.longest), (2, 20.0));
        // One turns round and is gone, and then the other.
        s.step(20.5, [car(1, 0.0, -7.35, 0.0)]);
        assert_eq!((s.past, s.elsewhere), (0, 1));
        s.step(21.0, []);
        assert_eq!((s.elsewhere, s.about), (2, 20.5));
    }
}
