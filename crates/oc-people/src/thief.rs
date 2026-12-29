//! Car thieves. Now and then one of the street's criminals takes a car that is not theirs: a parked one, after a good look round, or
//! one that stands in the traffic, over its driver. Never two at a time, seldom, and not while the player has other things to do.

use crate::{
    crowd::Crowd,
    lights::Car,
    mind::{Deed, Doing, Id, Kind, Luck, Mind, Scene, Speech, walkable},
    population::{Birth, Eye},
    streets::{Streets, in_solid, right, yaw_of},
};
use glam::Vec2;

/// Seconds until the first one, between two, and after one that came to nothing.
const FIRST: (f32, f32) = (120.0, 260.0);
const BETWEEN: (f32, f32) = (300.0, 600.0);
const FAILED: (f32, f32) = (120.0, 240.0);
/// When it is time but nobody and nothing fits, they look again after so long.
const LOOKS: f64 = 2.0;
/// So long after the player's last other business it stays quiet.
const QUIET: f64 = 20.0;
/// So many of them wait for a driver first, and so many looks long.
const JACKS: f32 = 0.35;
const WAITS: u32 = 20;
/// After so many looks at the parked cars a thief comes from elsewhere.
const SENT_FOR: u32 = 4;
/// And after so many looks it is off for this time.
const GIVES_UP: u32 = 60;
/// The player should have a chance to see it, and to come too late.
const FROM_PLAYER: (f32, f32) = (9.0, 75.0);
/// So far a thief walks to a car, and so near they must be to one with a driver.
const WALK: f32 = 26.0;
const GRAB: f32 = 5.5;
/// Not with an officer or trouble this near.
const POLICE: f32 = 45.0;
const TROUBLE: f32 = 30.0;
/// Before and behind a parked car there must be so much room together, or nobody gets it out of the row.
const TO_GET_OUT: f32 = 1.4;
/// A newcomer appears at least so far from the player, and so near to the car.
const COMES: f32 = 30.0;

/// Where to stand beside a car, and where to go by first if there is something between.
type Way = (Vec2, Option<Vec2>);

/// A car that could be stolen now.
#[derive(Clone, Copy, Debug)]
pub struct Prize {
    pub car: Car,
    /// It stands in the traffic with somebody at the wheel.
    pub driven: bool,
}

pub struct Thefts {
    next: Option<f64>,
    luck: Luck,
    /// Who is at it, and how often they have looked for a car this time.
    who: Option<Id>,
    looks: u32,
    /// They would rather have one with a driver this time; and somebody has been sent for.
    pub(crate) jacks: bool,
    sent: bool,
    /// What came of the last look or the last thief, for the log.
    last: &'static str,
}

impl Thefts {
    pub fn new(seed: u64) -> Thefts {
        Thefts { next: None, luck: Luck(seed), who: None, looks: 0, jacks: false, sent: false, last: "nobody yet" }
    }

    /// The next one is due at once: for the play tool and for tests.
    pub fn soon(&mut self) {
        (self.next, self.looks, self.jacks, self.sent) = (Some(0.0), 0, false, false);
    }

    /// Who is at a car now.
    pub fn thief(&self) -> Option<Id> {
        self.who
    }

    /// Seconds until somebody looks for a car again.
    pub fn waits(&self, now: f64) -> f64 {
        self.next.map_or(0.0, |next| (next - now).max(0.0))
    }

    /// Why nobody is at a car now, in words: for the log.
    pub fn tells(&self, now: f64) -> String {
        format!("{}; looked {} times, next look in {:.0} s", self.last, self.looks, self.waits(now))
    }

    /// Somebody of the street drives off in a car that is not theirs.
    pub fn done(&mut self, now: f64) {
        self.last = "the last one got a car";
        self.rest(now, BETWEEN);
    }

    fn rest(&mut self, now: f64, seconds: (f32, f32)) {
        self.next = Some(now + f64::from(self.luck.between(seconds.0, seconds.1)));
        (self.who, self.looks, self.sent) = (None, 0, false);
        self.jacks = self.luck.unit() < JACKS;
    }

    /// `quiet`: the player is hunted by nobody, in no mission and in no film. `prizes` is only asked when one is due. Gives a thief who
    /// should come from round the corner, if nobody in the street fits.
    pub fn step(
        &mut self,
        crowd: &mut Crowd,
        s: &Scene,
        streets: &Streets,
        eye: &Eye,
        quiet: bool,
        prizes: &dyn Fn() -> Vec<Prize>,
    ) -> Option<Birth> {
        if self.next.is_none() {
            self.rest(s.now, FIRST);
        }
        if let Some(who) = self.who {
            self.last = crowd.get(who).map_or("the last one is gone", |m| m.gave_up);
            match crowd.get_mut(who).map(|m| (m.doing, m)) {
                Some((Doing::Breaks(_), m)) if !quiet => m.start(Doing::Walk, s.now, 0.0),
                Some((Doing::Breaks(_) | Doing::GetsIn(_), _)) => return None,
                _ => {}
            }
            self.rest(s.now, FAILED);
        }
        if !quiet {
            self.next = self.next.map(|next| next.max(s.now + QUIET));
            self.last = "the player has other things to do";
            return None;
        }
        if self.next.is_some_and(|next| s.now < next) {
            return None;
        }
        self.next = Some(s.now + LOOKS);
        self.looks += 1;
        if self.looks > GIVES_UP {
            self.rest(s.now, FAILED);
            return None;
        }
        let all = prizes();
        self.last = if all.is_empty() { "no car that fits" } else { "nobody who can walk to a car" };
        if self.jacks && self.looks <= WAITS {
            if let Some((who, car)) = jack(crowd, s, streets, &all) {
                self.who = Some(who);
                crowd.deeds.push(Deed::Says { who, line: Speech::OutOfTheCar });
                crowd.get_mut(who)?.get_in(car, s.now);
                crowd.deeds.push(Deed::TakesCar { who, car });
            }
            return None;
        }
        if let Some((who, car, way)) = parked(crowd, s, streets, &all) {
            self.who = Some(who);
            crowd.get_mut(who)?.go_for(car, way, s.now);
            return None;
        }
        let waited = self.looks - if self.jacks { WAITS } else { 0 };
        if self.sent || waited < SENT_FOR {
            return None;
        }
        let birth = newcomer(crowd, s, streets, eye, &all, &mut self.luck);
        self.sent = birth.is_some();
        birth
    }
}

/// Nobody who could stop them, and nothing that keeps people away.
fn calm(crowd: &Crowd, p: Vec2) -> bool {
    let police = crowd.near.all.iter().any(|o| o.kind == Kind::Officer && o.at.distance(p) < POLICE);
    !police && crowd.trouble.around(p, TROUBLE).is_none()
}

/// The criminals who have nothing else to do.
fn free<'a>(crowd: &'a Crowd, s: &'a Scene, streets: &'a Streets) -> impl Iterator<Item = &'a Mind> {
    crowd.minds.iter().filter(move |m| {
        let idle = m.criminal && matches!(m.doing, Doing::Walk | Doing::Idle) && s.now >= m.hot_until && m.call.is_none();
        let far = m.at.distance(s.player.at);
        idle && (FROM_PLAYER.0..FROM_PLAYER.1).contains(&far) && !m.on_crossing(streets) && calm(crowd, m.at)
    })
}

fn jack(crowd: &Crowd, s: &Scene, streets: &Streets, all: &[Prize]) -> Option<(Id, Id)> {
    let near = |m: &Mind| {
        let mut cars = all.iter().filter(|p| p.driven && p.car.gap(m.at) < GRAB);
        cars.find(|p| crate::mind::sees(s.solids, m.at, m.y, p.car.at, m.y)).map(|p| (m.id, p.car.id))
    };
    free(crowd, s, streets).find_map(near)
}

fn parked(crowd: &Crowd, s: &Scene, streets: &Streets, all: &[Prize]) -> Option<(Id, Id, Way)> {
    let mut best: Option<(f32, Id, Id, Way)> = None;
    for m in free(crowd, s, streets) {
        for p in all.iter().filter(|p| !p.driven && gets_out(&p.car, s.cars)) {
            let far = p.car.at.distance(m.at);
            if far > WALK || best.is_some_and(|b| b.0 <= far) {
                continue;
            }
            if let Some(way) = beside(s, streets, &p.car, m.at, m.y) {
                best = Some((far, m.id, p.car.id, way));
            }
        }
    }
    best.map(|b| (b.1, b.2, b.3))
}

/// Whether the cars before and behind a parked one leave it room to drive off.
pub(crate) fn gets_out(car: &Car, others: &[Car]) -> bool {
    let (mut before, mut behind) = (TO_GET_OUT, TO_GET_OUT);
    for o in others.iter().filter(|o| o.id != car.id) {
        let to = car.local(o.at);
        if to.x.abs() < car.half.x + o.half.x {
            let gap = (to.y.abs() - car.half.y - o.half.y).max(0.0);
            let side = if to.y > 0.0 { &mut before } else { &mut behind };
            *side = side.min(gap);
        }
    }
    before + behind >= TO_GET_OUT
}

/// Where somebody who comes from `from` stands at the side of a car, off the road, and how they get there past whatever is low.
fn beside(s: &Scene, streets: &Streets, car: &Car, from: Vec2, y: f32) -> Option<Way> {
    let side = right(car.way);
    let toward = if (from - car.at).dot(side) < 0.0 { -1.0 } else { 1.0 };
    let spots =
        [toward, -toward].into_iter().flat_map(|to| [0.5, 1.0, 1.6].map(|out| (car.at + side * to * (car.half.x + out), side * to)));
    let clear = |p: &Vec2| {
        !streets.on_road(*p, 0.16) && !in_solid(s.solids, *p, y) && s.cars.iter().all(|c| c.at.distance(*p) > 8.0 || c.gap(*p) > 0.35)
    };
    spots.filter(|(spot, _)| clear(spot)).find_map(|(spot, out)| {
        if walkable(streets, s, from, y, spot) {
            return Some((spot, None));
        }
        // Along the pavement first, and then straight to the door.
        let mut bends = [1.0, 2.0, 3.0].into_iter().map(|far| spot + out * far);
        let via = bends.find(|via| walkable(streets, s, *via, y, spot) && walkable(streets, s, from, y, *via))?;
        Some((spot, Some(via)))
    })
}

/// Somebody who comes round the corner to one of the parked cars, where nobody sees them come.
fn newcomer(crowd: &Crowd, s: &Scene, streets: &Streets, eye: &Eye, all: &[Prize], luck: &mut Luck) -> Option<Birth> {
    for p in all.iter().filter(|p| !p.driven && p.car.at.distance(s.player.at) < FROM_PLAYER.1 && gets_out(&p.car, s.cars)) {
        let Some(id) = streets.nearest(p.car.at).filter(|n| n.2 < 8.0).map(|n| n.0) else { continue };
        let link = streets.link(id);
        if link.crossing.is_some() {
            continue;
        }
        let along = link.place(p.car.at).0;
        for step in [8.0, -8.0, 14.0, -14.0, 20.0, -20.0] {
            let there = along + step;
            if !(0.0..=link.length).contains(&there) {
                continue;
            }
            let at = link.point(there, 0.0);
            let y = s.solids.ground(at, 1.0, 0.0);
            let far = at.distance(s.player.at);
            let crowded = |p: Vec2| p.distance_squared(at) < 2.4 * 2.4;
            let open = (COMES..FROM_PLAYER.1).contains(&far)
                && !streets.on_road(at, 0.3)
                && !in_solid(s.solids, at, y)
                && !crowd.minds.iter().any(|m| crowded(m.at))
                && !s.others.iter().any(|o| crowded(o.at))
                && calm(crowd, at)
                && beside(s, streets, &p.car, at, y).is_some()
                && eye.misses(s.solids, at, y);
            if open {
                let seed = (luck.unit() * 16_777_216.0) as u32;
                let (link, yaw) = if step > 0.0 { (id ^ 1, yaw_of(-link.way)) } else { (id, yaw_of(link.way)) };
                return Some(Birth { seed, criminal: true, at, y, yaw, link, jogs: false, plays: None, visitor: None, route: Vec::new() });
            }
        }
    }
    None
}
