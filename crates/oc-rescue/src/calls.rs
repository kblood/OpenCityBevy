//! What is wrong in the streets, who saw it, and who phones about it. Nobody comes to what nobody reported.

use glam::Vec3;

/// Who is needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Medic,
    Fire,
    Tow,
}
impl Need {
    pub const ALL: [Need; 3] = [Need::Medic, Need::Fire, Need::Tow];

    /// How far away somebody notices it.
    fn noticed(self) -> f32 {
        if self == Need::Fire { SMOKE } else { NOTICES }
    }
}

/// Somebody notices what lies this near with nothing between, and flames and smoke from further away.
const NOTICES: f32 = 35.0;
const SMOKE: f32 = 70.0;
/// Seconds to understand it and dial, and to explain where.
const DIAL: f64 = 2.5;
const EXPLAIN: f64 = 5.0;
/// A caller who ran this much further away has hung up.
const LEAVES: f32 = 25.0;
/// The caller tells of everything this near to what they call about.
const TELLS: f32 = 30.0;
/// Seconds until another tries after a call that was cut off, or after nobody was found.
const AGAIN: f64 = 2.0;
/// What has not been seen by the scan for so long is no longer there.
const STALE: f64 = 2.5;
/// No more than this is kept in mind.
const MOST: usize = 24;
/// After so many tries in vain nobody comes any more.
const TRIES: u8 = 2;
/// A car that nobody has fetched for so many seconds goes by itself when nobody looks.
const LONG: f64 = 60.0;
/// So many cars that no truck comes for again are kept in mind.
const LET_BE: usize = 32;

/// Somebody who could phone.
#[derive(Clone, Copy, Debug)]
pub struct Passer {
    pub who: u64,
    pub at: Vec3,
}

#[derive(Clone, Copy, Debug)]
struct Call {
    who: u64,
    /// They talk from then on, and the call counts from `lands`.
    dials: f64,
    lands: f64,
}

#[derive(Clone, Debug)]
pub struct Incident {
    /// The person or the car.
    pub what: u64,
    pub need: Need,
    pub at: Vec3,
    pub since: f64,
    /// It was reported.
    pub known: bool,
    /// Officers asked for somebody who is alive: before all others.
    urgent: bool,
    /// Somebody is on the way or was here.
    pub taken: bool,
    call: Option<Call>,
    tries: u8,
    seen: f64,
    look: f64,
}

/// Calls to somebody else, the police, by people who also saw what happened to the victim.
#[derive(Clone, Copy, Debug)]
struct Other {
    who: u64,
    at: Vec3,
    lands: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Calls {
    pub list: Vec<Incident>,
    others: Vec<Other>,
    /// Cars given up for good: nobody phones about them again, wherever they are pushed.
    let_be: Vec<u64>,
    /// Whose line of sight is looked at next.
    turn: usize,
}

impl Calls {
    /// It is still there, at `at`. New ones are kept as long as there is room.
    pub fn there(&mut self, what: u64, need: Need, at: Vec3, now: f64) {
        if let Some(i) = self.list.iter_mut().find(|i| i.what == what && i.need == need) {
            (i.at, i.seen) = (at, now);
        } else if self.list.len() < MOST {
            let over = need == Need::Tow && self.let_be.contains(&what);
            let tries = if over { TRIES } else { 0 };
            self.list.push(Incident {
                what,
                need,
                at,
                since: now,
                known: over,
                urgent: false,
                taken: over,
                call: None,
                tries,
                seen: now,
                look: now,
            });
        }
    }

    /// Whoever is with them asks for help over the radio: nobody has to phone.
    pub fn radioed(&mut self, what: u64, need: Need) {
        self.list.iter_mut().filter(|i| i.what == what && i.need == need).for_each(|i| (i.known, i.urgent, i.call) = (true, true, None));
    }
    /// Those who cannot get past it have reported it.
    pub fn reported(&mut self, what: u64, need: Need) {
        self.list.iter_mut().filter(|i| i.what == what && i.need == need).for_each(|i| (i.known, i.call) = (true, None));
    }
    /// Nobody has to come any more, and nobody who is on the way.
    pub fn forget(&mut self, what: u64, need: Need) {
        self.list.retain(|i| i.what != what || i.need != need);
    }
    /// Somebody was on the way or there, and gave up.
    pub fn tried(&self, what: u64, need: Need) -> bool {
        self.find(what, need).is_some_and(|i| i.tries > 0)
    }

    /// A call about a crime begins, and counts from `lands`.
    pub fn phoned(&mut self, who: u64, at: Vec3, lands: f64) {
        self.others.retain(|o| o.who != who);
        self.others.push(Other { who, at, lands });
    }
    pub fn hung_up(&mut self, who: u64) {
        self.others.retain(|o| o.who != who);
    }

    /// One round: who sees what, and which calls count now. `sees` tells whether nothing is between a place and a passer-by; it is
    /// asked at most once for each incident. Returns those who begin to call, and what for.
    pub fn step(&mut self, passers: &[Passer], now: f64, mut sees: impl FnMut(Vec3, Vec3) -> bool) -> Vec<(u64, Need)> {
        self.list.retain(|i| now - i.seen < STALE);
        let mut told: Vec<Vec3> = vec![];
        self.others.retain(|o| {
            if now >= o.lands {
                told.push(o.at);
            }
            now < o.lands
        });
        self.turn = self.turn.wrapping_add(1);
        let mut begin = vec![];
        let busy: Vec<u64> = self.list.iter().filter_map(|i| Some(i.call?.who)).chain(self.others.iter().map(|o| o.who)).collect();
        for i in self.list.iter_mut().filter(|i| !i.known) {
            if let Some(call) = i.call {
                if passers.iter().any(|p| p.who == call.who && p.at.distance(i.at) < i.need.noticed() + LEAVES) {
                    if now >= call.lands {
                        told.push(i.at);
                    }
                } else {
                    (i.call, i.look) = (None, now + AGAIN);
                }
            } else if now >= i.look {
                let near = |p: &&Passer| p.at.distance(i.at) < i.need.noticed() && !busy.contains(&p.who);
                let count = passers.iter().filter(near).count();
                // Another one each time, so that somebody behind a wall does not keep the others from being asked.
                let Some(p) = (count > 0).then(|| passers.iter().filter(near).nth(self.turn % count)).flatten() else { continue };
                if sees(i.at, p.at) && !begin.iter().any(|b: &(u64, Need)| b.0 == p.who) {
                    i.call = Some(Call { who: p.who, dials: now + DIAL, lands: now + DIAL + EXPLAIN });
                    begin.push((p.who, i.need));
                }
            }
        }
        for at in told {
            for i in self.list.iter_mut().filter(|i| !i.known && i.at.distance(at) < TELLS) {
                (i.known, i.call) = (true, None);
            }
        }
        begin
    }

    /// Whoever has the phone at the ear now.
    pub fn talking(&self, now: f64) -> impl Iterator<Item = u64> + '_ {
        self.list.iter().filter_map(move |i| i.call.filter(|c| now >= c.dials).map(|c| c.who))
    }

    /// The oldest reported one that nobody looks after, or an urgent one.
    pub fn next(&self, need: Need) -> Option<&Incident> {
        self.next_where(need, |_| true)
    }
    /// The same among those at places that `ours` says are this machine's to serve.
    pub fn next_where(&self, need: Need, ours: impl Fn(Vec3) -> bool) -> Option<&Incident> {
        self.list
            .iter()
            .filter(|i| i.need == need && i.known && !i.taken && ours(i.at))
            .min_by(|a, b| (!a.urgent).cmp(&!b.urgent).then(a.since.total_cmp(&b.since)))
    }
    /// The nearest one to a crew that is there already: they see it themselves.
    pub fn beside(&self, need: Need, at: Vec3, reach: f32) -> Option<&Incident> {
        let near = self.list.iter().filter(|i| i.need == need && !i.taken && i.tries < TRIES && i.at.distance(at) < reach);
        near.min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
    }
    pub fn find(&self, what: u64, need: Need) -> Option<&Incident> {
        self.list.iter().find(|i| i.what == what && i.need == need)
    }
    pub fn take(&mut self, what: u64, need: Need) {
        self.list.iter_mut().filter(|i| i.what == what && i.need == need).for_each(|i| (i.known, i.taken) = (true, true));
    }
    /// They did not get to it: another try, or none after too many.
    pub fn give_up(&mut self, what: u64, need: Need) {
        for i in self.list.iter_mut().filter(|i| i.what == what && i.need == need) {
            i.tries = i.tries.saturating_add(1);
            i.taken = i.tries >= TRIES;
            if i.taken && need == Need::Tow && !self.let_be.contains(&what) {
                self.let_be.truncate(LET_BE - 1);
                self.let_be.insert(0, what);
            }
        }
    }
    /// They were there and it cannot be done: nobody comes again.
    pub fn give_up_for_good(&mut self, what: u64, need: Need) {
        self.list.iter_mut().filter(|i| i.what == what && i.need == need).for_each(|i| i.tries = TRIES);
        self.give_up(what, need);
    }
    /// Cars in the way that no truck comes for, or none has come for in a long time, and where they are.
    pub fn stay_behind(&self, now: f64) -> impl Iterator<Item = (u64, Vec3)> + '_ {
        let left = move |i: &&Incident| i.need == Need::Tow && (i.tries >= TRIES || !i.taken && now - i.since > LONG);
        self.list.iter().filter(left).map(|i| (i.what, i.at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(c: &mut Calls, passers: &[Passer], from: f64, to: f64, sees: bool) {
        let mut now = from;
        while now < to {
            c.there(7, Need::Medic, Vec3::ZERO, now);
            c.step(passers, now, |_, _| sees);
            now += 0.5;
        }
    }
    const NEAR: Passer = Passer { who: 1, at: Vec3::new(10.0, 0.0, 0.0) };

    #[test]
    fn nobody_comes_unless_somebody_saw_it_and_phoned_to_the_end() {
        // Nobody there, somebody behind a wall, somebody too far away.
        for (passers, sees) in [(vec![], true), (vec![NEAR], false), (vec![Passer { who: 1, at: Vec3::X * 40.0 }], true)] {
            let mut c = Calls::default();
            run(&mut c, &passers, 0.0, 30.0, sees);
            assert!(c.next(Need::Medic).is_none(), "{passers:?}");
        }
        let mut c = Calls::default();
        run(&mut c, &[NEAR], 0.0, 5.0, true);
        assert!(c.next(Need::Medic).is_none() && c.talking(4.0).eq([1]) && c.talking(1.0).next().is_none());
        // The caller is gone before the end; the next one is quick enough.
        run(&mut c, &[], 5.0, 20.0, true);
        assert!(c.next(Need::Medic).is_none());
        run(&mut c, &[NEAR], 20.0, 29.0, true);
        assert_eq!(c.next(Need::Medic).map(|i| i.what), Some(7));
        assert!(c.next(Need::Fire).is_none());
    }

    #[test]
    fn whom_officers_ask_for_comes_before_those_who_lay_there_earlier() {
        let mut c = Calls::default();
        run(&mut c, &[NEAR], 0.0, 10.0, true);
        c.there(8, Need::Medic, Vec3::X * 90.0, 10.0);
        assert_eq!(c.next(Need::Medic).map(|i| i.what), Some(7));
        c.radioed(8, Need::Medic);
        assert_eq!(c.next(Need::Medic).map(|i| i.what), Some(8));
        c.take(8, Need::Medic);
        assert!(!c.tried(8, Need::Medic));
        c.give_up(8, Need::Medic);
        assert!(c.tried(8, Need::Medic) && !c.tried(7, Need::Medic));
        c.forget(8, Need::Medic);
        assert!(c.find(8, Need::Medic).is_none() && c.next(Need::Medic).map(|i| i.what) == Some(7));
    }

    #[test]
    fn a_fire_is_seen_from_further_away_and_whoever_runs_from_it_still_phones() {
        let far = |x: f32| [Passer { who: 1, at: Vec3::X * x }];
        let after = |from: f32, to: f32| {
            let mut c = Calls::default();
            for i in 0..20 {
                let now = i as f64 * 0.5;
                c.there(7, Need::Fire, Vec3::ZERO, now);
                c.there(8, Need::Medic, Vec3::X * -100.0, now);
                c.step(&far(if now < 2.0 { from } else { to }), now, |_, _| true);
            }
            assert!(c.next(Need::Medic).is_none());
            c.next(Need::Fire).is_some()
        };
        assert!(after(60.0, 60.0) && after(20.0, 90.0));
        assert!(!after(75.0, 75.0) && !after(20.0, 100.0));
    }

    #[test]
    fn a_call_to_the_police_tells_of_the_victim_too() {
        let mut c = Calls::default();
        run(&mut c, &[], 0.0, 1.0, true);
        c.phoned(4, Vec3::X * 12.0, 6.0);
        c.phoned(5, Vec3::X * 12.0, 3.0);
        c.hung_up(5);
        run(&mut c, &[], 1.0, 5.0, true);
        assert!(c.next(Need::Medic).is_none());
        run(&mut c, &[], 5.0, 7.0, true);
        assert!(c.next(Need::Medic).is_some());
    }

    #[test]
    fn a_car_given_up_for_good_is_never_phoned_about_again() {
        let mut c = Calls::default();
        let look = |c: &mut Calls, from: f64, to: f64| {
            (0..)
                .map(|i| from + i as f64 * 0.5)
                .take_while(|now| *now < to)
                .map(|now| {
                    c.there(7, Need::Tow, Vec3::ZERO, now);
                    c.step(&[NEAR], now, |_, _| true).len()
                })
                .sum::<usize>()
        };
        assert_eq!(look(&mut c, 0.0, 10.0), 1);
        c.take(7, Need::Tow);
        assert_eq!(c.stay_behind(100.0).count(), 0, "a truck is on its way");
        c.give_up_for_good(7, Need::Tow);
        // Somebody pushes it, and it is out of sight for a while.
        c.step(&[NEAR], 20.0, |_, _| true);
        assert!(c.list.is_empty());
        assert_eq!(look(&mut c, 50.0, 70.0), 0);
        assert!(c.next(Need::Tow).is_none() && c.stay_behind(70.0).map(|i| i.0).eq([7]));
        // Another one is reported as ever, and does not stand there for ever when no truck is free.
        c.there(8, Need::Tow, Vec3::X, 70.0);
        assert_eq!((c.step(&[NEAR], 70.0, |_, _| true).len(), c.stay_behind(100.0).count(), c.stay_behind(131.0).count()), (1, 1, 2));
    }

    #[test]
    fn what_is_gone_is_forgotten_and_what_cannot_be_reached_is_given_up() {
        let mut c = Calls::default();
        run(&mut c, &[NEAR], 0.0, 10.0, true);
        for tries in 1..=2 {
            assert!(c.next(Need::Medic).is_some(), "try {tries}");
            c.take(7, Need::Medic);
            assert!(c.next(Need::Medic).is_none());
            c.give_up(7, Need::Medic);
        }
        assert!(c.next(Need::Medic).is_none() && c.beside(Need::Medic, Vec3::ZERO, 50.0).is_none());
        c.step(&[], 13.0, |_, _| true);
        assert!(c.list.is_empty());
    }
}
