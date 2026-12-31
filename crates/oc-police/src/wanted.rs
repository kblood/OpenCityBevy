//! The player's wanted level: calls on their way, heat and stars, and what the police know.
//!
//! The police know only what somebody reported or an officer sees. A report sends them to the place. An officer who recognises the
//! suspect makes it a pursuit. Unseen, they search an area round the last lead that grows and drifts the way the suspect went.
//! Round it lies a wider ring: nobody searches there, but police who are there know the suspect when they see them, and then both circles
//! move to that place. Away from both the trail goes cold, and then all stars go together.

use crate::{
    crimes::{Act, MAX_HEAT, Offence, STARS_AT, stars},
    flat,
    likeness::{Clothes, FITS},
};
use glam::{Vec2, Vec3};
use std::collections::VecDeque;

/// The city's blocks are this much bigger than those the ranges were made for.
const SCALE: f32 = 2.2;
/// Radius of the searched area at a fresh lead, its growth a second, and its limit.
const AREA: (f32, f32, f32) = (40.0 * SCALE, 0.6 * SCALE, 100.0 * SCALE);
/// The ring outside it reaches this much further than the area itself.
const WIDE: f32 = 1.6;
/// The area's middle drifts along the last heading: metres a second, and at most this share of the radius.
const DRIFT: (f32, f32) = (2.5 * SCALE, 0.45);
/// A recognition holds this long after the last look.
const HOLD: f64 = 0.35;
/// Without a car at the scene a report turns into a search after this.
const REPORT_STALE: f64 = 30.0;
/// The trail goes cold after this many seconds, and one more for every 20 of heat.
const QUIET: f32 = 12.0;
const COOL_RATE: f32 = 20.0;
/// Hiding inside the searched area works as well, but only after this long, and four times slower.
const HIDE_AFTER: f64 = 30.0;
/// How fast the trail goes cold in the ring round the area, where they may still come past; beyond it at 1.
const RING_RATE: f32 = 0.6;
/// An officer needs this long to call in what they saw.
pub const OFFICER_CALL: f64 = 0.32;
pub const MAX_CALLS: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Clear,
    /// Somebody called; cars drive to the place.
    Reported,
    Search,
    Pursuit,
    Cooling,
}

/// A car as a witness describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarLook {
    pub model: String,
    pub paint: u32,
}

/// The suspect as they are now, whether or not anybody sees them.
#[derive(Clone, Debug, Default)]
pub struct Suspect {
    pub at: Vec3,
    pub heading: Option<f32>,
    pub car: Option<CarLook>,
    /// Of somebody on foot; unknown in a car.
    pub wears: Option<Clothes>,
}

/// Somebody on their way to telling the police. It counts when it `lands`.
#[derive(Clone, Debug)]
pub struct Call {
    pub who: u64,
    pub offence: Offence,
    pub at: Vec3,
    pub began: f64,
    pub lands: f64,
    /// From an officer: it cannot be stopped.
    pub official: bool,
    act: u32,
    look: Suspect,
}
impl Call {
    pub fn progress(&self, now: f64) -> f32 {
        (((now - self.began) / (self.lands - self.began).max(0.01)) as f32).clamp(0.0, 1.0)
    }
}

#[derive(Default)]
pub struct Level {
    heat: f32,
    state: State,
    calls: Vec<Call>,
    acts: VecDeque<Act>,
    next_act: u32,
    lead: Option<Vec3>,
    heading: Option<f32>,
    lead_at: f64,
    reported_at: Option<f64>,
    on_scene: bool,
    identified_at: Option<f64>,
    car: Option<CarLook>,
    wears: Option<Clothes>,
    /// Somebody saw the face to these clothes.
    face: bool,
    broken: bool,
    /// Nobody has seen anybody: they know the car alone, from its tracker.
    only_car: bool,
    cooling: f32,
    now: f64,
    /// When an officer was paid: what was done before it is squared (see [`Level::square`]).
    squared: Option<f64>,
}

/// For how long what was done before a bribe is squared.
pub const SQUARED_FOR: f64 = 60.0;

impl Level {
    pub fn heat(&self) -> f32 {
        self.heat
    }
    pub fn stars(&self) -> u8 {
        stars(self.heat)
    }
    pub fn state(&self) -> State {
        self.state
    }
    /// They look for the car alone: a tracker told of it, and nobody has seen who drives.
    pub fn only_car(&self) -> bool {
        self.only_car
    }
    /// The car and the clothes the police go by.
    pub fn goes_by(&self) -> (Option<&CarLook>, Option<&Clothes>) {
        (self.car.as_ref(), self.wears.as_ref())
    }
    pub fn calls(&self) -> &[Call] {
        &self.calls
    }
    pub fn cooling(&self) -> f32 {
        self.cooling
    }
    /// The last place the police know of.
    pub fn last_known(&self) -> Option<Vec3> {
        self.lead.filter(|_| self.stars() > 0)
    }
    pub fn heading(&self) -> Option<f32> {
        self.heading
    }
    /// An officer has the suspect in sight and knows who it is.
    pub fn identified(&self) -> bool {
        self.stars() > 0 && self.identified_at.is_some_and(|t| self.now - t <= HOLD)
    }
    /// The suspect changed cars or clothes unseen.
    pub fn broken(&self) -> bool {
        self.broken
    }
    /// The searched area: middle and radius.
    pub fn area(&self) -> Option<(Vec2, f32)> {
        let lead = self.last_known()?;
        let age = (self.now - self.lead_at).max(0.0) as f32;
        let radius = (AREA.0 + AREA.1 * age).min(AREA.2);
        let drift = self.heading.map_or(Vec2::ZERO, |h| crate::ahead(h) * (DRIFT.0 * age).min(DRIFT.1 * radius));
        Some((flat(lead) + drift, radius))
    }
    pub fn in_area(&self, at: Vec3) -> bool {
        self.area().is_some_and(|(c, r)| c.distance(flat(at)) <= r)
    }
    /// How far from its middle the police keep their eyes open without searching.
    pub fn wide(&self) -> Option<f32> {
        self.area().map(|a| a.1 * WIDE)
    }
    /// In the area or in the ring round it.
    pub fn in_wide(&self, at: Vec3) -> bool {
        self.area().is_some_and(|(c, r)| c.distance(flat(at)) <= r * WIDE)
    }
    /// Whether what an officer sees fits what the police know.
    pub fn fits(&self, suspect: &Suspect) -> bool {
        if self.only_car && suspect.car.is_none() {
            return false;
        }
        match (&self.car, &suspect.car) {
            (Some(told), Some(seen)) => told == seen,
            _ => self.likeness(suspect) >= FITS,
        }
    }
    /// How well the clothes fit the description, 0 to 1; 1 as long as one of the two is unknown.
    pub fn likeness(&self, suspect: &Suspect) -> f32 {
        self.wears.zip(suspect.wears).map_or(1.0, |(told, seen)| told.like(&seen))
    }
    /// Nobody can tell by the face: it is hidden now, or was whenever they were seen.
    pub fn faceless(&self, suspect: &Suspect) -> bool {
        suspect.wears.is_some_and(|w| w.masked) || (self.wears.is_some() && !self.face)
    }
    fn described(&mut self, wears: Option<Clothes>) {
        if wears.is_some() {
            self.wears = wears;
            self.face |= wears.is_some_and(|w| !w.masked);
        }
    }

    /// They have a picture of whoever they look for.
    pub fn pictured(&mut self, wears: Clothes) {
        if self.stars() > 0 {
            self.described(Some(wears));
        }
    }

    /// The suspect did something. Nobody knows yet: only [`Level::call`] tells the police.
    pub fn commit(&mut self, offence: Offence, now: f64) -> u32 {
        let open = self.acts.back().is_some_and(|a| now - a.began < crate::crimes::ONE_ACT && !self.past(a.began, now));
        if let Some(act) = self.acts.back_mut()
            && open
        {
            if !act.offences.contains(&offence) {
                act.offences.push(offence);
            }
            return act.id;
        }
        self.next_act += 1;
        let mut act = Act::new(self.next_act, now);
        act.offences.push(offence);
        self.acts.push_back(act);
        if self.acts.len() > 32 {
            self.acts.pop_front();
        }
        self.next_act
    }

    /// The act a late report is about.
    pub fn act_of(&mut self, offence: Offence, now: f64) -> u32 {
        let known = self.acts.iter().rev().find(|a| now - a.began < 30.0 && a.offences.contains(&offence)).map(|a| a.id);
        known.unwrap_or_else(|| self.commit(offence, now))
    }

    /// `who` starts to tell the police and is done in `seconds`. Calling again about the same thing can only make it sooner.
    pub fn call(&mut self, who: u64, act: u32, offence: Offence, at: Vec3, now: f64, seconds: f64, official: bool, suspect: &Suspect) {
        let lands = now + seconds.max(0.0);
        if let Some(same) = self.calls.iter_mut().find(|c| c.who == who && c.offence == offence && c.act == act) {
            same.lands = same.lands.min(lands);
            return;
        }
        if self.calls.len() < MAX_CALLS {
            self.calls.push(Call { who, offence, at, began: now, lands, official, act, look: suspect.clone() });
        }
    }

    /// When those acts began of which the police learn in the step to `now`. Ask before [`Level::tick`].
    pub fn landing(&self, now: f64) -> impl Iterator<Item = f64> + '_ {
        let landed = self.calls.iter().filter(move |c| c.lands <= now);
        landed.filter_map(move |c| self.acts.iter().find(|a| a.id == c.act)).map(|a| a.began)
    }

    /// The caller was scared off, hurt or lost. Whether there was a call to stop.
    pub fn stop(&mut self, who: u64) -> bool {
        let before = self.calls.len();
        self.calls.retain(|c| c.who != who || c.official);
        self.calls.len() < before
    }

    /// An officer recognises the suspect right now. Call it as long as that lasts.
    pub fn identify(&mut self, suspect: &Suspect, now: f64) {
        if self.stars() == 0 {
            return;
        }
        (self.identified_at, self.only_car) = (Some(now), false);
        self.car.clone_from(&suspect.car);
        self.described(suspect.wears);
        self.lead_to(suspect.at, suspect.heading, now);
    }

    /// Somebody of the police saw the suspect go into hiding there: from there they do not get far.
    pub fn went_in(&mut self, at: Vec3, now: f64) {
        if self.stars() > 0 {
            self.lead_to(at, None, now);
        }
    }

    /// The police heard a shot or a crash.
    pub fn heard(&mut self, at: Vec3, now: f64) {
        if self.stars() > 0 && !self.identified() {
            self.lead_to(at, None, now);
        }
    }

    /// Somebody, or a dog, showed where the suspect was at `when`. It counts only if it is news.
    pub fn told(&mut self, at: Vec3, heading: Option<f32>, when: f64) -> bool {
        if self.stars() == 0 || self.identified() || when <= self.lead_at + 1.0 {
            return false;
        }
        let cooling = self.cooling;
        self.lead_to(at, heading, when);
        // The trail is warmer again, not fresh.
        self.cooling = cooling * 0.5;
        true
    }

    /// The tracker of a stolen car tells where that is. One star, if they looked for nobody; never more than there are. Whoever has left
    /// the car leaves the trail as cold as it was. Whether anything came of it.
    pub fn traced(&mut self, look: CarLook, at: Vec3, driven: bool, now: f64) -> bool {
        if self.identified() || self.stars() == 0 && !driven {
            return false;
        }
        if self.stars() == 0 {
            (self.heat, self.now, self.only_car) = (STARS_AT[0], now, true);
            (self.car, self.on_scene) = (Some(look), false);
            self.reported_at = Some(now);
        } else if self.car.as_ref().is_some_and(|c| *c != look) && !self.only_car {
            // They are after somebody in another one.
            return false;
        } else {
            self.car = Some(look);
        }
        let cooling = self.cooling;
        self.lead_to(at, None, now);
        self.cooling = if driven { 0.0 } else { cooling };
        true
    }

    /// They go after somebody else, whom they take for the suspect. The trail of the player gets no warmer for it.
    pub fn lured(&mut self, at: Vec3, now: f64) -> bool {
        if self.stars() == 0 || self.identified() {
            return false;
        }
        let cooling = self.cooling;
        self.lead_to(at, None, now);
        (self.cooling, self.on_scene) = (cooling, true);
        true
    }

    /// A car reached the reported place.
    pub fn on_scene(&mut self) {
        self.on_scene = true;
    }

    fn lead_to(&mut self, at: Vec3, heading: Option<f32>, now: f64) {
        self.lead = Some(at);
        self.heading = heading;
        self.lead_at = now;
        self.cooling = 0.0;
    }

    /// One step. Returns the offences the police just learned of.
    pub fn tick(&mut self, now: f64, dt: f32, suspect: &Suspect) -> Vec<Offence> {
        self.now = now;
        let mut learned = vec![];
        let mut i = 0;
        while i < self.calls.len() {
            if self.calls[i].lands > now {
                i += 1;
                continue;
            }
            let call = self.calls.remove(i);
            let Some(act) = self.acts.iter_mut().find(|a| a.id == call.act) else { continue };
            // What was done before the officers were paid is squared: a call about it opens nothing.
            if self.squared.is_some_and(|s| now < s + SQUARED_FOR && act.began < s) {
                continue;
            }
            self.heat = act.count(call.offence, self.heat).min(MAX_HEAT);
            learned.push(call.offence);
            if !self.identified() {
                self.lead_to(call.at, call.look.heading, now);
                if call.look.car.is_some() || self.car.is_none() {
                    self.car = call.look.car;
                }
                self.described(call.look.wears);
                self.only_car = false;
                self.reported_at = Some(now);
                self.on_scene = false;
            }
        }
        if self.stars() == 0 {
            // Small things are forgotten.
            self.heat = (self.heat - 0.5 * dt).max(0.0);
            if self.heat == 0.0 {
                // So is the car somebody saw, or the next report would be about it.
                self.car = None;
            }
            self.state = State::Clear;
            return learned;
        }
        self.know(now, dt, suspect);
        learned
    }

    fn know(&mut self, now: f64, dt: f32, suspect: &Suspect) {
        if self.identified() {
            (self.state, self.broken, self.reported_at) = (State::Pursuit, false, None);
            return;
        }
        self.broken = !self.fits(suspect);
        if !self.on_scene && self.reported_at.is_some_and(|t| now - t < REPORT_STALE) {
            self.state = State::Reported;
            return;
        }
        let away = !self.in_area(suspect.at);
        let unseen = now - self.lead_at;
        let rate = match (away, self.broken) {
            (true, true) => 2.0,
            (true, false) if self.in_wide(suspect.at) => RING_RATE,
            (true, false) | (false, true) => 1.0,
            _ if unseen > HIDE_AFTER => 0.25,
            _ => 0.0,
        };
        self.state = if rate > 0.0 { State::Cooling } else { State::Search };
        self.cooling += rate * dt / (QUIET + self.heat / COOL_RATE);
        if self.cooling >= 1.0 {
            self.clear();
        }
    }

    /// Everything is forgotten, also the calls on their way. A squaring stays.
    pub fn clear(&mut self) {
        *self = Level { next_act: self.next_act, now: self.now, squared: self.squared, ..Level::default() };
    }

    /// Squares what was done before `paid` (an officer was paid then): the stars and the calls about it go, and for [`SQUARED_FOR`]
    /// seconds nobody raises a star for it. Whatever is done after `paid` counts at once. Asking again with the same time does nothing.
    pub fn square(&mut self, paid: f64) {
        if self.squared == Some(paid) {
            return;
        }
        self.clear();
        self.squared = Some(paid);
    }

    /// Whether an act that began at `began` is past and squared at `now`.
    fn past(&self, began: f64, now: f64) -> bool {
        self.squared.is_some_and(|s| now < s + SQUARED_FOR && began < s)
    }

    /// At least this many stars, for missions; the police start from `at`.
    pub fn at_least(&mut self, stars: u8, at: Vec3, now: f64) {
        if stars > self.stars() {
            self.heat = STARS_AT[stars.min(5) as usize - 1];
            self.now = now;
            self.lead_to(at, None, now);
            self.reported_at = Some(now);
            self.on_scene = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32) -> Suspect {
        Suspect { at: Vec3::new(x, 0.0, 0.0), ..Suspect::default() }
    }
    fn run(level: &mut Level, from: f64, seconds: f32, who: &Suspect) -> f64 {
        let steps = (seconds * 20.0) as u32;
        (1..=steps).for_each(|i| {
            level.tick(from + i as f64 * 0.05, 0.05, who);
        });
        from + steps as f64 * 0.05
    }

    #[test]
    fn new_clothes_out_of_sight_cool_the_trail_and_a_mask_leaves_no_face() {
        let old = Clothes { top: (0xd98a2b, 3), legs: (0x35496b, 0), head: (0x3a2a22, 0), masked: true };
        let wearing = |wears: Clothes| Suspect { wears: Some(wears), ..at(0.0) };
        let mut l = Level::default();
        l.at_least(2, Vec3::ZERO, 0.0);
        assert!(l.fits(&wearing(old)) && !l.faceless(&wearing(Clothes { masked: false, ..old })), "nobody described anything");
        l.identify(&wearing(old), 0.0);
        let bare = wearing(Clothes { masked: false, ..old });
        assert!(l.fits(&bare) && l.faceless(&bare), "known by the clothes only");
        let new = wearing(Clothes { top: (0x2c323c, 1), legs: (0xc9b78f, 0), head: (0x3a2a22, 0), masked: false });
        assert!(!l.fits(&new));
        let now = run(&mut l, 0.0, 5.0, &new);
        assert!(l.broken() && l.cooling() > 0.0, "cools even inside the area");
        // Somebody sees both.
        l.identify(&new, now);
        assert!(l.fits(&new) && !l.faceless(&new));
    }

    #[test]
    fn whoever_is_led_astray_looks_there_and_forgets_the_player_sooner() {
        let mut l = Level::default();
        assert!(!l.lured(Vec3::ZERO, 0.0), "nobody looks for anybody");
        l.at_least(2, Vec3::ZERO, 0.0);
        l.identify(&at(0.0), 0.0);
        assert!(!l.lured(Vec3::X * 900.0, 0.1), "they see the player");
        let now = run(&mut l, 0.1, 5.0, &at(0.0));
        assert!(l.lured(Vec3::X * 900.0, now) && !l.in_area(Vec3::ZERO));
        run(&mut l, now, 5.0, &at(0.0));
        assert!(l.cooling() > 0.0);
    }

    #[test]
    fn a_tracker_gives_away_the_car_and_not_who_drives_it() {
        let look = |paint| CarLook { model: "skarv_gt".into(), paint };
        let drives = |paint| Suspect { car: Some(look(paint)), ..at(0.0) };
        let mut l = Level::default();
        assert!(!l.traced(look(1), Vec3::ZERO, false, 0.0) && l.stars() == 0, "it stands there, and nobody drives");
        assert!(l.traced(look(1), Vec3::ZERO, true, 0.0));
        assert_eq!(l.stars(), 1);
        assert!(l.fits(&drives(1)) && !l.fits(&drives(2)) && !l.fits(&at(0.0)));
        // Left behind, the car draws them to itself, and the trail of its thief goes cold all the same.
        let mut now = 0.0;
        for _ in 0..12 {
            now = run(&mut l, now, 5.0, &at(900.0));
            l.traced(look(1), Vec3::ZERO, false, now);
        }
        assert_eq!(l.stars(), 0);
        // Whoever stays in it is told of again and again.
        l.traced(look(1), Vec3::ZERO, true, now);
        for _ in 0..12 {
            now = run(&mut l, now, 5.0, &drives(1));
            l.traced(look(1), Vec3::ZERO, true, now);
        }
        assert_eq!(l.stars(), 1, "and never more than that");
        // Seen, they are known.
        l.identify(&drives(1), now);
        assert!(l.fits(&at(0.0)));
    }

    #[test]
    fn a_paid_officer_squares_what_was_done_before_and_not_what_comes_after() {
        let mut l = Level::default();
        let act = l.commit(Offence::Assault, 0.0);
        l.call(7, act, Offence::Assault, Vec3::ZERO, 0.0, 1.0, false, &at(0.0));
        // Paid at 0.5 s, before the call lands at 1 s: the call is squared.
        l.square(0.5);
        let now = run(&mut l, 0.5, 2.0, &at(0.0));
        assert_eq!(l.stars(), 0, "the call about the past opens nothing");
        // Another officer in sight calls about the same act: still nothing.
        l.call(8, act, Offence::Assault, Vec3::ZERO, now, 1.0, false, &at(0.0));
        let now = run(&mut l, now, 2.0, &at(0.0));
        assert_eq!(l.stars(), 0, "nobody raises a star for what is already past");
        // Hit somebody after the payment: a new act, and a star.
        let new = l.commit(Offence::Assault, now);
        assert_ne!(new, act, "a new crime is a new act");
        l.call(9, new, Offence::Assault, Vec3::ZERO, now, 1.0, false, &at(0.0));
        run(&mut l, now, 2.0, &at(0.0));
        assert_eq!(l.stars(), 1, "a crime after the payment counts");
    }

    #[test]
    fn an_unseen_crime_gives_nothing() {
        let mut l = Level::default();
        l.commit(Offence::Murder, 1.0);
        run(&mut l, 1.0, 60.0, &at(0.0));
        assert_eq!((l.stars(), l.heat(), l.state()), (0, 0.0, State::Clear));
    }

    #[test]
    fn a_call_counts_only_when_it_is_finished_and_can_be_stopped() {
        let mut l = Level::default();
        let act = l.commit(Offence::Assault, 0.0);
        l.call(7, act, Offence::Assault, Vec3::ZERO, 0.0, 8.0, false, &at(0.0));
        let now = run(&mut l, 0.0, 7.5, &at(0.0));
        assert_eq!(l.stars(), 0);
        run(&mut l, now, 1.0, &at(0.0));
        assert_eq!((l.stars(), l.state()), (1, State::Reported));

        let mut l = Level::default();
        let act = l.commit(Offence::Assault, 0.0);
        l.call(7, act, Offence::Assault, Vec3::ZERO, 0.0, 8.0, false, &at(0.0));
        assert!(l.stop(7));
        run(&mut l, 0.0, 20.0, &at(0.0));
        assert_eq!(l.stars(), 0);
        // An officer's own word cannot be stopped.
        let act = l.commit(Offence::Assault, 20.0);
        l.call(8, act, Offence::Assault, Vec3::ZERO, 20.0, OFFICER_CALL, true, &at(0.0));
        assert!(!l.stop(8));
        run(&mut l, 20.0, 1.0, &at(0.0));
        assert_eq!(l.stars(), 1);
    }

    #[test]
    fn one_act_never_jumps_stars_however_many_crimes_and_callers() {
        let mut l = Level::default();
        for before in 0..5u8 {
            let now = before as f64 * 10.0;
            // One bullet: a shot, a wound, a death, told by six people.
            for offence in [Offence::ShotFired, Offence::OfficerHurt, Offence::OfficerKilled, Offence::Robbery] {
                let act = l.commit(offence, now);
                (0..6).for_each(|who| l.call(who, act, offence, Vec3::ZERO, now, 0.3, true, &at(0.0)));
            }
            run(&mut l, now, 5.0, &at(0.0));
            assert_eq!(l.stars(), before + 1);
        }
    }

    #[test]
    fn the_search_ends_away_from_the_area_and_also_when_hiding_in_it() {
        for (x, longest) in [(400.0, 60.0), (5.0, 150.0)] {
            let mut l = Level::default();
            l.at_least(3, Vec3::ZERO, 0.0);
            l.on_scene();
            l.identify(&at(0.0), 0.0);
            let now = run(&mut l, 0.0, 5.0, &at(x));
            assert_eq!(l.stars(), 3, "not at once");
            run(&mut l, now, longest, &at(x));
            assert_eq!((l.stars(), l.state(), l.last_known()), (0, State::Clear, None));
        }
    }

    #[test]
    fn in_the_ring_they_can_be_found_and_then_both_circles_move_there() {
        let mut l = Level::default();
        l.at_least(2, Vec3::ZERO, 0.0);
        l.on_scene();
        l.identify(&at(0.0), 0.0);
        let now = run(&mut l, 0.0, 2.0, &at(0.0));
        let (radius, wide) = (l.area().unwrap().1, l.wide().unwrap());
        let ring = (radius + wide) / 2.0;
        assert!(!l.in_area(at(ring).at) && l.in_wide(at(ring).at) && !l.in_wide(at(wide + 1.0).at));
        // It goes cold there, but not as fast as further away.
        let cold = |x: f32| {
            let mut l = Level::default();
            l.at_least(2, Vec3::ZERO, 0.0);
            l.on_scene();
            run(&mut l, 0.0, 2.0, &at(x));
            l.cooling()
        };
        assert!(cold(ring) > 0.0 && cold(ring) < cold(wide + 60.0));
        l.identify(&at(ring), now);
        let now = run(&mut l, now, 1.0, &at(ring));
        assert!(l.area().unwrap().0.distance(Vec2::new(ring, 0.0)) < 1.0, "both moved, {now}");
        assert!(l.wide().unwrap() > l.area().unwrap().1);
    }

    #[test]
    fn being_seen_again_keeps_the_stars_and_a_new_car_helps() {
        let mut l = Level::default();
        let red = Suspect { car: Some(CarLook { model: "a".into(), paint: 1 }), ..at(300.0) };
        l.at_least(2, Vec3::ZERO, 0.0);
        l.identify(&red, 0.0);
        let now = run(&mut l, 0.0, 10.0, &at(0.0));
        assert!(l.cooling() > 0.0);
        l.identify(&red, now);
        assert_eq!(l.cooling(), 0.0);
        let blue = Suspect { car: Some(CarLook { model: "a".into(), paint: 2 }), ..red.clone() };
        assert!(l.fits(&red) && !l.fits(&blue));
        run(&mut l, now, 5.0, &blue);
        assert!(l.broken() && l.cooling() > 0.0, "cools even inside the area");
    }

    #[test]
    fn a_car_from_a_forgotten_trifle_is_forgotten_too() {
        let mut l = Level::default();
        let car = |paint| Suspect { car: Some(CarLook { model: "a".into(), paint }), ..at(0.0) };
        let act = l.commit(Offence::Damage, 0.0);
        l.call(1, act, Offence::Damage, Vec3::ZERO, 0.0, 0.0, false, &car(1));
        let now = run(&mut l, 0.0, 1.0, &car(1));
        assert!(l.stars() == 0 && l.heat() > 0.0 && !l.fits(&car(2)), "still remembered");
        let now = run(&mut l, now, 15.0, &car(1));
        assert_eq!(l.heat(), 0.0);
        // Then something on foot, and away in another car.
        let act = l.commit(Offence::Assault, now);
        l.call(2, act, Offence::Assault, Vec3::ZERO, now, 0.0, false, &at(0.0));
        run(&mut l, now, 1.0, &car(2));
        assert!(l.stars() == 1 && l.fits(&car(2)) && !l.broken(), "nobody described a car this time");
    }
}
