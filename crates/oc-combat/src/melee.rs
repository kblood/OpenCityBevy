//! Fists, bats and knives: the blows and their timing, combos, guard, wind, and whose turn it is to strike. Numbers from our own
//! GameSystems melee package.

use crate::weapons::Club;
use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blow {
    Jab,
    Cross,
    Hook,
    /// The heavy one.
    Kick,
    /// With the butt of a gun.
    Butt,
    /// On somebody who lies on the ground.
    Finish,
    /// From behind, on somebody who does not know: puts them to sleep.
    Hold,
}

#[derive(Clone, Copy, Debug)]
pub struct Move {
    pub time: f32,
    /// It can land between these.
    pub open: f32,
    pub close: f32,
    /// Wind it takes.
    pub cost: f32,
    pub reach: f32,
    /// Cosine of the widest angle off the facing.
    pub arc: f32,
    pub damage: f32,
    pub push: f32,
    /// Above the feet of the attacker.
    pub height: f32,
}

impl Blow {
    /// The bare move, then as a weapon changes it.
    pub fn with(self, club: Option<&Club>) -> Move {
        let m =
            |time, open, close, cost, reach, arc, damage, push, height| Move { time, open, close, cost, reach, arc, damage, push, height };
        let mut m = match self {
            Blow::Jab => m(0.42, 0.145, 0.218, 9.0, 1.24, 0.81, 11.0, 3.8, 1.30),
            Blow::Cross => m(0.52, 0.195, 0.282, 14.0, 1.32, 0.78, 16.0, 5.1, 1.28),
            Blow::Hook => m(0.64, 0.268, 0.36, 21.0, 1.19, 0.51, 22.0, 6.9, 1.36),
            Blow::Kick => m(0.81, 0.335, 0.437, 28.0, 1.58, 0.77, 25.0, 8.6, 0.95),
            Blow::Butt => m(0.59, 0.25, 0.334, 19.0, 1.21, 0.59, 20.0, 6.5, 1.27),
            Blow::Finish => m(0.94, 0.36, 0.44, 24.0, 1.16, 0.60, 16.0, 4.0, 0.64),
            Blow::Hold => m(1.6, 1.0, 1.1, 24.0, 1.16, 0.60, 0.0, 0.0, 1.35),
        };
        if let Some(club) = club.filter(|_| matches!(self, Blow::Jab | Blow::Cross | Blow::Hook | Blow::Finish)) {
            (m.time, m.open, m.close) = (m.time / club.speed, m.open / club.speed, m.close / club.speed);
            m.reach += 0.8 * club.reach;
            m.damage *= 1.0 + 2.0 * club.damage;
            m.push *= 1.0 + 0.5 * club.damage;
        }
        m
    }

    /// For the figure: which punch or swing.
    pub fn number(self) -> u8 {
        self as u8
    }
}

const WIND: f32 = 100.0;
const WIND_BACK: f32 = 30.0;
const WIND_WAIT: f64 = 0.42;
const COMBO: f64 = 1.1;
/// A press this soon before the last blow is over still counts.
const BUFFER: f64 = 0.17;
/// Stepping aside: this long, this fast.
pub const DODGE: f64 = 0.265;
pub const DODGE_SPEED: f32 = 2.4;

#[derive(Clone, Copy, Debug)]
pub struct Swing {
    pub blow: Blow,
    pub what: Move,
    pub since: f64,
    /// One blow hits one person once.
    landed: bool,
}

/// One person's fists.
#[derive(Clone, Copy, Debug)]
pub struct Fighter {
    pub wind: f32,
    wind_back_at: f64,
    swing: Option<Swing>,
    combo: u8,
    combo_until: f64,
    waiting: Option<(Blow, f64)>,
    pub guard: bool,
    /// Cannot strike or guard until then.
    pub open_until: f64,
    dodge_until: f64,
}
impl Default for Fighter {
    fn default() -> Self {
        let (wind_back_at, combo_until, open_until, dodge_until) = (0.0, 0.0, 0.0, 0.0);
        Fighter { wind: WIND, wind_back_at, swing: None, combo: 0, combo_until, waiting: None, guard: false, open_until, dodge_until }
    }
}

/// What came through a guard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guarded {
    pub share: f32,
    pub broken: bool,
}

impl Fighter {
    pub fn swing(&self) -> Option<&Swing> {
        self.swing.as_ref()
    }
    pub fn dodging(&self, now: f64) -> bool {
        now < self.dodge_until
    }

    /// The next light blow of the combo.
    pub fn light(&self, now: f64) -> Blow {
        [Blow::Jab, Blow::Cross, Blow::Hook][if now < self.combo_until { usize::from(self.combo) } else { 0 }]
    }

    /// Whether a blow would start now.
    pub fn ready(&self, blow: Blow, now: f64) -> bool {
        now >= self.open_until && !self.dodging(now) && self.swing.is_none() && self.wind >= blow.with(None).cost * 0.5
    }

    /// Starts a blow, or remembers it when the last one is nearly over. True when it starts now.
    pub fn strike(&mut self, blow: Blow, club: Option<&Club>, now: f64) -> bool {
        if now < self.open_until || self.dodging(now) {
            return false;
        }
        if let Some(s) = &self.swing {
            if s.since + f64::from(s.what.time) - now <= BUFFER {
                self.waiting = Some((blow, now + BUFFER));
            }
            return false;
        }
        let what = blow.with(club);
        if self.wind < what.cost * 0.5 {
            return false;
        }
        self.wind = (self.wind - what.cost).max(0.0);
        self.wind_back_at = now + f64::from(what.time) + WIND_WAIT;
        self.guard = false;
        self.waiting = None;
        self.combo = match blow {
            Blow::Jab => 1,
            Blow::Cross => 2,
            _ => 0,
        };
        self.combo_until = now + f64::from(what.time) + COMBO;
        self.swing = Some(Swing { blow, what, since: now, landed: false });
        true
    }

    /// Ends blows that are over and gets the wind back. True when a remembered blow starts.
    pub fn update(&mut self, club: Option<&Club>, now: f64, dt: f32) -> bool {
        if now >= self.wind_back_at && !self.guard {
            self.wind = (self.wind + WIND_BACK * dt).min(WIND);
        }
        if self.swing.is_some_and(|s| now >= s.since + f64::from(s.what.time)) {
            self.swing = None;
            if let Some((_, until)) = self.waiting.take()
                && now < until + 0.1
            {
                return self.strike(self.light(now), club, now);
            }
        }
        false
    }

    /// The blow that can land right now.
    pub fn live(&self, now: f64) -> Option<Swing> {
        self.swing.filter(|s| !s.landed && (f64::from(s.what.open)..=f64::from(s.what.close) + 0.05).contains(&(now - s.since)))
    }
    pub fn landed(&mut self) {
        if let Some(s) = &mut self.swing {
            s.landed = true;
        }
    }

    /// Being hit breaks off the own blow.
    pub fn stop(&mut self, until: f64) {
        (self.swing, self.waiting, self.guard) = (None, None, false);
        self.open_until = self.open_until.max(until);
    }

    pub fn dodge(&mut self, now: f64) -> bool {
        const COST: f32 = 16.0;
        if self.swing.is_some() || now < self.open_until || self.dodging(now) || self.wind < COST {
            return false;
        }
        self.wind -= COST;
        self.wind_back_at = now + WIND_WAIT;
        self.dodge_until = now + DODGE;
        true
    }

    /// A blow meets this fighter. `front` is the cosine between the facing and the way to the attacker.
    pub fn meet(&mut self, damage: f32, front: f32, now: f64) -> Guarded {
        const CONE: f32 = 0.36;
        const LEAK: f32 = 0.12;
        const STAGGER: f64 = 0.64;
        if self.dodging(now) {
            return Guarded { share: 0.0, broken: false };
        }
        if !self.guard || front < CONE {
            return Guarded { share: 1.0, broken: false };
        }
        self.wind -= 8.0 + 0.92 * damage;
        self.wind_back_at = now + WIND_WAIT;
        if self.wind > 0.0 {
            return Guarded { share: LEAK, broken: false };
        }
        self.wind = 0.0;
        self.stop(now + STAGGER);
        Guarded { share: 0.72, broken: true }
    }
}

/// Is `at` in reach of a blow from `from` that faces `facing`?
pub fn reaches(what: &Move, from: Vec3, facing: f32, at: Vec3, radius: f32) -> bool {
    let to = Vec2::new(at.x - from.x, at.z - from.z);
    let gap = to.length();
    (at.y - from.y).abs() < 1.0
        && gap - radius <= what.reach
        && (gap < 0.35 || to.dot(Vec2::new(facing.sin(), facing.cos())) / gap >= what.arc)
}

/// How good a target for the fists somebody is; lower is better, `None` out of the question.
pub fn target_cost(from: Vec3, way: Vec2, at: Vec3) -> Option<f32> {
    let to = Vec2::new(at.x - from.x, at.z - from.z);
    let gap = to.length();
    if gap > 4.0 || (at.y - from.y).abs() > 0.75 {
        return None;
    }
    let angle = way.angle_to(to).abs();
    (gap < 0.4 || angle < 1.15).then_some(gap + 1.8 * angle)
}

/// Does somebody at `from` stand behind a person at `at` that faces `yaw`?
pub fn behind(from: Vec3, at: Vec3, yaw: f32) -> bool {
    let to = Vec2::new(from.x - at.x, from.z - at.z).normalize_or_zero();
    to.dot(Vec2::new(yaw.sin(), yaw.cos())) < -0.5
}

/// Is somebody who knows nothing in place for the hold: standing at `at`, with the back to `from` and near?
pub fn holds(from: Vec3, at: Vec3, yaw: f32) -> bool {
    Vec2::new(at.x - from.x, at.z - from.z).length() < 1.6 && behind(from, at, yaw)
}

/// Group manners: only one at a time strikes the same person, with a breath between them.
#[derive(Clone, Debug)]
pub struct Turns<K>(Vec<Turn<K>>);
#[derive(Clone, Copy, Debug)]
struct Turn<K> {
    target: K,
    holder: Option<(K, f64)>,
    free_at: f64,
}
impl<K> Default for Turns<K> {
    fn default() -> Self {
        Turns(vec![])
    }
}
impl<K: Copy + PartialEq> Turns<K> {
    const GAP: f64 = 0.15;
    const AFTER_HIT: f64 = 0.45;
    const TIMEOUT: f64 = 1.6;

    fn of(&mut self, target: K) -> &mut Turn<K> {
        let i = self.0.iter().position(|t| t.target == target).unwrap_or_else(|| {
            self.0.push(Turn { target, holder: None, free_at: 0.0 });
            self.0.len() - 1
        });
        &mut self.0[i]
    }

    /// May `who` strike `target` now? Holds the turn if so.
    pub fn ask(&mut self, target: K, who: K, now: f64) -> bool {
        let t = self.of(target);
        if let Some((holder, since)) = t.holder {
            if holder != who && now - since < Self::TIMEOUT {
                return false;
            }
            if holder == who && now - since < Self::TIMEOUT {
                return true;
            }
        }
        if now < t.free_at {
            return false;
        }
        t.holder = Some((who, now));
        true
    }

    pub fn done(&mut self, who: K, now: f64) {
        for t in self.0.iter_mut().filter(|t| t.holder.is_some_and(|(h, _)| h == who)) {
            (t.holder, t.free_at) = (None, t.free_at.max(now + Self::GAP));
        }
    }

    /// Nobody strikes `target` before `now + seconds`.
    pub fn spare(&mut self, target: K, now: f64, seconds: f64) {
        let t = self.of(target);
        t.free_at = t.free_at.max(now + seconds);
    }
    pub fn hit(&mut self, target: K, now: f64) {
        self.spare(target, now, Self::AFTER_HIT);
    }

    pub fn keep(&mut self, alive: impl Fn(K) -> bool) {
        self.0.retain(|t| alive(t.target));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapons::find;

    #[test]
    fn a_blow_lands_once_and_only_in_its_window() {
        let mut f = Fighter::default();
        assert!(f.strike(Blow::Jab, None, 0.0));
        assert!(!f.strike(Blow::Jab, None, 0.1), "one blow at a time");
        assert!(f.live(0.1).is_none());
        assert!(f.live(0.18).is_some());
        f.landed();
        assert!(f.live(0.19).is_none(), "no second hit from the same blow");
        // Pressed just before the end: the combo goes on by itself.
        assert!(!f.strike(f.light(0.3), None, 0.3));
        assert!(f.update(None, 0.43, 0.01));
        assert_eq!(f.swing().unwrap().blow, Blow::Cross);
        f.update(None, 1.0, 0.01);
        assert_eq!((f.light(1.1), f.light(9.0)), (Blow::Hook, Blow::Jab));
    }

    #[test]
    fn a_bat_hits_harder_further_and_slower() {
        let bat = find("bat").unwrap().club();
        let (bare, with) = (Blow::Cross.with(None), Blow::Cross.with(bat));
        assert!((with.damage - 16.0 * 3.7).abs() < 1e-3 && with.reach > bare.reach && with.time > bare.time);
        assert_eq!(Blow::Kick.with(bat).damage, Blow::Kick.with(None).damage);
    }

    #[test]
    fn a_guard_holds_from_the_front_until_the_wind_is_gone() {
        let mut f = Fighter { guard: true, ..Fighter::default() };
        assert_eq!(f.meet(22.0, -0.5, 1.0).share, 1.0, "not from behind");
        let mut held = 0;
        while !f.meet(22.0, 1.0, 1.0).broken {
            held += 1;
        }
        assert_eq!(held, 3);
        assert!(!f.guard && !f.strike(Blow::Jab, None, 1.2));
    }

    #[test]
    fn a_group_strikes_one_at_a_time() {
        let mut turns = Turns::default();
        assert!(turns.ask(0, 1, 10.0) && turns.ask(0, 1, 10.1));
        assert!(!turns.ask(0, 2, 10.2));
        assert!(turns.ask(5, 2, 10.2), "somebody else is free");
        turns.hit(0, 10.3);
        turns.done(1, 10.4);
        assert!(!turns.ask(0, 2, 10.6), "a breath after a hit");
        assert!(turns.ask(0, 2, 10.8));
        assert!(turns.ask(0, 3, 12.5), "a turn that is not used runs out");
    }

    #[test]
    fn behind_is_behind() {
        assert!(behind(Vec3::new(0.0, 0.0, -1.0), Vec3::ZERO, 0.0));
        assert!(!behind(Vec3::new(0.0, 0.0, 1.0), Vec3::ZERO, 0.0) && !behind(Vec3::X, Vec3::ZERO, 0.0));
        let jab = Blow::Jab.with(None);
        assert!(reaches(&jab, Vec3::ZERO, 0.0, Vec3::new(0.0, 0.0, 1.4), 0.3));
        assert!(!reaches(&jab, Vec3::ZERO, 0.0, Vec3::new(0.0, 0.0, -1.0), 0.3));
        assert!(!reaches(&jab, Vec3::ZERO, 0.0, Vec3::new(0.0, 2.0, 1.0), 0.3), "not a floor up");
    }
}
