//! A resident's day: a short plan of legs, each one a stay in a place or a walk, and where they are at an hour.
//!
//! The plan of a day is built from the resident's fixed choices and a few minutes of daily jitter, leg by leg, in order. It is never
//! stepped through hour by hour: [`where_is`] builds the day's legs (about a dozen) and looks up the one the hour falls in. A walk is
//! a walk at [`WALK`] metres a second along the pavement, so a minute later the person is a minute's walk further on.
//!
//! Day 0 is a Monday. Hours are from 0 to 24, and nothing crosses midnight: a night shift that began the day before is the first
//! leg of today, and a shift that runs past midnight stays at work until 24.

use crate::{
    people::{Habit, Resident, Shift, roll, unit},
    world::{Lives, WALK},
};
use glam::Vec2;
use oc_people::temper::Sort;

const END: f32 = 24.0;

/// Salts for what happens on a day. Each is combined with the day, so it changes from one day to the next.
mod daily {
    pub const WAKE: u32 = 30;
    pub const SHIFT: u32 = 31;
    pub const END: u32 = 32;
    pub const LUNCH: u32 = 33;
    pub const PAPER: u32 = 34;
    pub const JOG: u32 = 35;
    pub const SHOP: u32 = 36;
    pub const OUT: u32 = 37;
    pub const CAFE: u32 = 38;
    pub const BED: u32 = 39;
}

/// One leg of the day: a stay in `start` (when `start == end`, and not walking) or a walk from `start` to `end`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub from: f32,
    pub until: f32,
    pub start: u32,
    pub end: u32,
    pub walk: bool,
}

/// The legs of one day, covering the whole of it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Itinerary {
    pub legs: Vec<Leg>,
}

/// Where somebody is. Inside a place they are at its door, which is where they come out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Where {
    Inside { place: u32, at: Vec2 },
    Outdoors { place: u32, at: Vec2 },
    Walking { from: u32, to: u32, at: Vec2, heading: Vec2, along: f32 },
}

impl Where {
    /// The point on the pavement or at the door: the same at the moment somebody goes in or comes out.
    pub fn at(&self) -> Vec2 {
        match *self {
            Where::Inside { at, .. } | Where::Outdoors { at, .. } | Where::Walking { at, .. } => at,
        }
    }
    /// Out of doors: standing outside a place, or walking.
    pub fn outdoors(&self) -> bool {
        !matches!(self, Where::Inside { .. })
    }
}

/// Builds the day's legs, one after another.
struct Plan<'a> {
    lives: &'a Lives,
    legs: Vec<Leg>,
    here: u32,
    now: f32,
}

impl Plan<'_> {
    fn stay_until(&mut self, t: f32) {
        let t = t.min(END);
        if t > self.now {
            self.legs.push(Leg { from: self.now, until: t, start: self.here, end: self.here, walk: false });
            self.now = t;
        }
    }

    /// Stays until `at` (not before now), then walks to `to`. A walk that would run past midnight is not begun.
    fn go(&mut self, to: u32, at: f32) {
        if to == self.here {
            return;
        }
        self.stay_until(at);
        let arrive = self.now + self.lives.walk_hours(self.here, to);
        if arrive > END - 0.05 {
            return;
        }
        self.legs.push(Leg { from: self.now, until: arrive, start: self.here, end: to, walk: true });
        self.now = arrive;
        self.here = to;
    }

    fn finish(mut self) -> Itinerary {
        self.stay_until(END);
        Itinerary { legs: self.legs }
    }
}

/// The plan of a resident's day. Pure: the same number, day and city give the same plan.
pub fn plan(lives: &Lives, r: &Resident, day: u32) -> Itinerary {
    let seed = lives.seed;
    let n = r.number;
    // Some minutes either way, different each day.
    let jig = |s: u32| (unit(seed, n, day.wrapping_mul(64).wrapping_add(s)) - 0.5) * 0.2;
    let pick = |list: &[u32], s: u32| -> Option<u32> {
        (!list.is_empty()).then(|| list[roll(seed, n, day.wrapping_mul(64).wrapping_add(s)) as usize % list.len()])
    };
    let lists = &lives.lists[r.home as usize];
    let night_job = |day: u32| -> Option<u32> {
        let job = r.job?;
        (job.shift == Shift::Night && lives.works(r, day)).then_some(job.place)
    };
    let mut p = Plan { lives, legs: Vec::new(), here: r.home, now: 0.0 };

    // The night shift that began yesterday ends this morning: they walk home from the job.
    if let Some(job) = day.checked_sub(1).and_then(night_job) {
        let end = 6.0 + (unit(seed, n, (day - 1).wrapping_mul(64).wrapping_add(daily::END)) - 0.5) * 0.2;
        p.here = job;
        p.stay_until(end);
        p.go(r.home, end);
    }

    // Waking: night workers sleep through the day, others by the early hours.
    let wake = match (r.job.map(|j| j.shift), r.sort) {
        (Some(Shift::Night), _) => 12.5 + 1.5 * unit(seed, n, daily::WAKE),
        (_, Sort::Student) => 9.0 + 2.0 * unit(seed, n, daily::WAKE),
        _ => 6.0 + 2.5 * unit(seed, n, daily::WAKE),
    } + jig(daily::WAKE);
    p.stay_until(wake);

    let has = |h: Habit| r.habits.contains(&h);
    if lives.works(r, day) {
        if let Some(job) = r.job {
            match job.shift {
                Shift::Night => {
                    let start = 22.0 + 0.5 * unit(seed, n, daily::SHIFT) + jig(daily::SHIFT);
                    p.go(job.place, start - 0.3);
                    p.stay_until(END);
                    return p.finish();
                }
                Shift::Day | Shift::Evening => {
                    let base =
                        if job.shift == Shift::Day { 8.0 + 1.5 * unit(seed, n, daily::SHIFT) } else { 14.0 + unit(seed, n, daily::SHIFT) };
                    let start = base + jig(daily::SHIFT);
                    let end = start + 8.0;
                    if let Some(shop) = pick(&lists.shops, daily::PAPER).filter(|_| has(Habit::Paper)) {
                        p.go(shop, start - 0.7);
                        p.stay_until(p.now + 0.2);
                    }
                    p.go(job.place, start - 0.3);
                    if job.shift == Shift::Day {
                        let lunch = pick(&lists.cafes, daily::LUNCH).or(pick(&lists.shops, daily::LUNCH));
                        if let Some(spot) = lunch.filter(|&s| s != job.place) {
                            let at = 12.0 + 0.5 * unit(seed, n, daily::LUNCH);
                            if p.now < at + 0.3 {
                                p.go(spot, at);
                                p.stay_until(p.now + 0.4);
                                p.go(job.place, p.now);
                            }
                        }
                    }
                    p.stay_until(end);
                    if let Some(shop) =
                        pick(&lists.shops, daily::SHOP).filter(|_| unit(seed, n, day.wrapping_mul(64).wrapping_add(daily::SHOP)) < 0.5)
                    {
                        p.go(shop, end + 0.1);
                        p.stay_until(p.now + 0.25);
                    }
                    if has(Habit::Coffee) || unit(seed, n, day.wrapping_mul(64).wrapping_add(daily::CAFE)) < 0.2 {
                        let spot = pick(&lists.cafes, daily::CAFE).or(pick(&lists.outdoors, daily::CAFE));
                        if let Some(spot) = spot {
                            p.go(spot, p.now.max(end + 0.3));
                            p.stay_until(p.now + 0.8);
                        }
                    }
                    // Home straight from work, in the evening; the rest of the evening is at home.
                    p.go(r.home, p.now);
                    p.stay_until(END);
                    return p.finish();
                }
            }
        }
    } else {
        let weekend = day % 7 >= 5;
        if let Some(out) = pick(&lists.outdoors, daily::JOG).filter(|_| has(Habit::Jogs) && !weekend) {
            p.go(out, wake + 0.4);
            p.stay_until(p.now + 0.3);
        }
        if let Some(shop) = pick(&lists.shops, daily::SHOP)
            .filter(|_| has(Habit::Shops) || unit(seed, n, day.wrapping_mul(64).wrapping_add(daily::SHOP)) < 0.4)
        {
            p.go(shop, 10.5 + jig(daily::SHOP));
            p.stay_until(p.now + 0.3);
        }
        if let Some(out) = pick(&lists.outdoors, daily::OUT)
            .filter(|_| has(Habit::Parks) || weekend && unit(seed, n, day.wrapping_mul(64).wrapping_add(daily::OUT)) < 0.6)
        {
            p.go(out, 14.0 + 2.0 * unit(seed, n, daily::OUT) + jig(daily::OUT));
            p.stay_until(p.now + 1.0);
        }
        if let Some(spot) = pick(&lists.cafes, daily::CAFE)
            .filter(|_| has(Habit::Coffee) || unit(seed, n, day.wrapping_mul(64).wrapping_add(daily::CAFE)) < 0.25)
        {
            p.go(spot, 18.0 + 2.0 * unit(seed, n, daily::CAFE) + jig(daily::CAFE));
            p.stay_until(p.now + 0.7);
        }
    }
    // Home by the evening, to bed.
    let bed = 21.0 + 1.5 * unit(seed, n, day.wrapping_mul(64).wrapping_add(daily::BED)) + jig(daily::BED);
    p.go(r.home, bed.max(p.now));
    p.finish()
}

/// Where the resident is at an hour of the day, in a day's plan.
pub fn locate(lives: &Lives, it: &Itinerary, hour: f32) -> Where {
    let h = hour.rem_euclid(END);
    let Some(leg) = it.legs.iter().find(|l| l.from <= h && h < l.until) else {
        // Only a plan with a gap would get here; the last place is then where they are.
        let last = it.legs.last().map_or(0, |l| l.end);
        return at_door(lives, last);
    };
    if !leg.walk {
        return at_door(lives, leg.start);
    }
    let route = lives.route(leg.start, leg.end);
    let along = (h - leg.from) * WALK * 3600.0;
    let mut walked = 0.0;
    for w in route.windows(2) {
        let len = w[0].distance(w[1]);
        if len <= 0.0 {
            continue;
        }
        if walked + len >= along {
            let at = w[0].lerp(w[1], (along - walked) / len);
            let heading = (w[1] - w[0]) / len;
            return Where::Walking { from: leg.start, to: leg.end, at, heading, along };
        }
        walked += len;
    }
    let last = route.len().saturating_sub(2);
    Where::Walking {
        from: leg.start,
        to: leg.end,
        at: route.last().copied().unwrap_or(Vec2::ZERO),
        heading: route.get(last).zip(route.last()).map_or(Vec2::ZERO, |(a, b)| (*b - *a).normalize_or_zero()),
        along,
    }
}

fn at_door(lives: &Lives, place: u32) -> Where {
    let p = lives.place(place);
    if p.kind.indoors() { Where::Inside { place, at: p.door } } else { Where::Outdoors { place, at: p.door } }
}

/// Where resident `r` is on `day` at `hour`, worked out from that day's plan.
pub fn where_is(lives: &Lives, r: &Resident, day: u32, hour: f32) -> Where {
    locate(lives, &plan(lives, r, day), hour)
}
