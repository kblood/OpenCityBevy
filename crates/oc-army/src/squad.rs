//! How a small team fights: one part keeps the enemy's head down while the other goes round, behind smoke, and then they change.
//! And how one soldier does their part.

use crate::{ahead, yaw_of};
use glam::Vec2;

/// Seconds between the first shout and the first shot. An armed enemy who shoots gets no more time.
pub const WARNED: f64 = 3.0;
/// They stay this far away: soldiers stop somebody, they do not arrest them.
pub const KEEP: f32 = 13.0;
pub const RUN: f32 = 4.7;
pub const CAREFUL: f32 = 2.3;
/// No more than this many soldiers of the whole army take aimed shots at the same moment.
pub const AIMED: usize = 3;
const SETTLE: f64 = 4.0;
const MOVE: f64 = 9.0;
const SMOKE_GAP: f64 = 28.0;
pub const SMOKE_TIME: f64 = 13.0;
pub const SMOKE_RADIUS: f32 = 4.5;
/// How far off the direct line the flankers come from.
const ROUND: f32 = 1.35;
const FLANK_REACH: f32 = 19.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Job {
    /// Fire from cover, also at the place where the enemy went down.
    Suppress,
    /// Go there, then fire.
    Flank(Vec2),
}

#[derive(Clone, Copy, Debug)]
pub struct Member {
    pub id: u64,
    pub at: Vec2,
}

/// A cry of the team, once each time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cry {
    /// Throw it down. They do not shoot yet.
    Warn,
    Moving,
    /// Smoke comes with it.
    Smoke,
    Flanking,
    ManDown,
}
impl Cry {
    pub fn words(self, n: u32) -> &'static str {
        let all: [&str; 2] = match self {
            Cry::Warn => ["Army! Weapon down, on the ground, now!", "Halt! Drop it or we open fire!"],
            Cry::Moving => ["Cover me, moving up!", "Keep their head down!"],
            Cry::Smoke => ["Smoke out!", "Smoke, go behind it!"],
            Cry::Flanking => ["Going round the side!", "Second pair, swing wide!"],
            Cry::ManDown => ["Man down! Hold your ground!", "We lost one! Stay in cover!"],
        };
        all[n as usize % 2]
    }
}

#[derive(Clone, Debug, Default)]
pub struct Squad {
    warned: Option<f64>,
    /// The enemy shot first.
    hot: bool,
    /// Which half moves, since when, and to which side.
    leg: u32,
    since: f64,
    moving: bool,
    smokes: u8,
    next_smoke: f64,
    strength: usize,
}
impl Squad {
    /// `smokes` is all the smoke they carry.
    pub fn new(smokes: u8) -> Squad {
        Squad { smokes, ..Squad::default() }
    }
    pub fn may_fire(&self, now: f64) -> bool {
        self.warned.is_some_and(|t| self.hot || now - t >= WARNED)
    }
    pub fn provoked(&mut self) {
        self.hot = true;
    }
    /// They lost sight for good, and will warn again next time.
    pub fn calm(&mut self) {
        (self.warned, self.hot, self.moving) = (None, false, false);
    }

    /// The jobs for this moment, what they shout, and where a smoke grenade goes. `members` are those on their feet; the enemy
    /// is at `enemy`, and `fast` when they drive.
    pub fn step(&mut self, now: f64, members: &[Member], enemy: Vec2, fast: bool) -> (Vec<(u64, Job)>, Option<Cry>, Option<Vec2>) {
        let (mut cry, mut smoke) = (None, None);
        if members.is_empty() {
            return (vec![], None, None);
        }
        if self.warned.is_none() {
            (self.warned, self.since) = (Some(now), now);
            cry = Some(Cry::Warn);
        }
        if members.len() < self.strength {
            // They pull themselves together before anybody moves again.
            (self.moving, self.since) = (false, now);
            cry = Some(Cry::ManDown);
        }
        self.strength = members.len();
        let middle = members.iter().map(|m| m.at).sum::<Vec2>() / members.len() as f32;
        let can_move = members.len() >= 2 && !fast && self.may_fire(now);
        if self.moving && (now - self.since > MOVE || !can_move) {
            (self.moving, self.since, self.leg) = (false, now, self.leg + 1);
        } else if !self.moving && can_move && now - self.since > SETTLE {
            (self.moving, self.since) = (true, now);
            cry = Some(if self.leg.is_multiple_of(2) { Cry::Flanking } else { Cry::Moving });
            if self.smokes > 0 && now >= self.next_smoke && enemy.distance(middle) > 16.0 {
                (self.smokes, self.next_smoke) = (self.smokes - 1, now + SMOKE_GAP);
                cry = Some(Cry::Smoke);
                // Between the enemy and the way round, not between the enemy and those who fire.
                let round = self.spot(enemy, middle, 0);
                smoke =
                    Some(enemy + ((round + middle) / 2.0 - enemy).normalize_or_zero() * (enemy.distance(middle) * 0.4).clamp(8.0, 16.0));
            }
        }
        let mut order: Vec<&Member> = members.iter().collect();
        order.sort_by_key(|m| m.id);
        let half = members.len() / 2;
        let jobs = order.iter().enumerate().map(|(i, m)| {
            // The two halves take turns.
            let goes = self.moving && (if self.leg.is_multiple_of(2) { i < half } else { i >= members.len() - half });
            (m.id, if goes { Job::Flank(self.spot(enemy, middle, i % half.max(1))) } else { Job::Suppress })
        });
        (jobs.collect(), cry, smoke)
    }

    /// The place beside the enemy where the flankers go, for the `i`th of them.
    fn spot(&self, enemy: Vec2, middle: Vec2, i: usize) -> Vec2 {
        let side = if (self.leg / 2).is_multiple_of(2) { 1.0 } else { -1.0 };
        let from = yaw_of(middle - enemy) + side * (ROUND + 0.14 * i as f32);
        enemy + ahead(from) * FLANK_REACH.min(enemy.distance(middle).max(KEEP + 2.0))
    }
}

/// What one soldier knows this frame.
#[derive(Clone, Copy, Debug)]
pub struct Sense {
    pub now: f64,
    pub distance: f32,
    pub sees: bool,
    /// Nobody else is in the way of the shot.
    pub clear: bool,
    /// Seconds since anybody saw the enemy.
    pub unseen: f32,
    pub may_fire: bool,
    /// The enemy lies down with hands up, or is being cuffed.
    pub gave_up: bool,
    pub job: Job,
    /// At the cover, or there is none to be had.
    pub placed: bool,
    pub hurt: bool,
    /// Few enough others take aimed shots now.
    pub free_gun: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    /// Into cover, or stay in it.
    Cover,
    /// Out of cover far enough to see.
    Peek,
    To(Vec2),
    /// Too near: backwards, still facing the enemy.
    Back,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fire {
    No,
    /// Gun up, no shot.
    Aim,
    /// At the enemy, with this skill.
    Shoot(f32),
    /// At where they went down, to keep them there.
    Suppress,
}

/// One soldier's rhythm: up, a second to aim, a few bursts, down again.
#[derive(Clone, Copy, Debug, Default)]
pub struct Soldier {
    up_since: Option<f64>,
    down_until: f64,
    sees_since: Option<f64>,
    beat: u32,
}
const AIM_TIME: f64 = 0.8;
const UP: f64 = 3.2;
const DOWN: f64 = 1.7;
/// Suppressing fire lasts this long after the last look at the enemy.
const PIN: f32 = 6.0;
pub const FAR: f32 = 85.0;
/// Those who go round shoot from here on.
pub const CLOSE: f32 = 22.0;

impl Soldier {
    /// Up again as soon as they are in their place.
    pub fn ready(&mut self, now: f64) {
        (self.up_since, self.down_until) = (None, now);
    }
    pub fn step(&mut self, s: &Sense) -> (Move, Fire) {
        self.sees_since = if s.sees { self.sees_since.or(Some(s.now)) } else { None };
        let aimed = self.sees_since.is_some_and(|t| s.now - t > AIM_TIME);
        if s.hurt {
            // Down at once.
            (self.up_since, self.down_until) = (None, s.now + DOWN);
        }
        if s.gave_up {
            return (if s.distance < KEEP * 0.6 { Move::Back } else { Move::Peek }, Fire::Aim);
        }
        let shot = |calm: f32| {
            // The nearer, the surer, but never sure.
            let skill = (0.52 - s.distance * 0.0035).clamp(0.2, 0.45) * calm;
            match () {
                _ if !s.may_fire || !s.clear || s.distance > FAR => Fire::Aim,
                _ if aimed && s.free_gun => Fire::Shoot(skill),
                // The others only make noise near the enemy.
                _ if aimed => Fire::Suppress,
                _ => Fire::Aim,
            }
        };
        if let Job::Flank(spot) = s.job {
            // Only at close range do they shoot on the move.
            let fire = if s.sees && s.distance < CLOSE { shot(0.7) } else { Fire::No };
            return (if s.distance < KEEP * 0.7 { Move::Back } else { Move::To(spot) }, fire);
        }
        if s.distance < KEEP * 0.5 && s.sees {
            return (Move::Back, shot(0.8));
        }
        if !s.placed {
            return (Move::Cover, if s.sees && s.distance < 25.0 { shot(0.7) } else { Fire::No });
        }
        match self.up_since {
            None if s.now >= self.down_until => {
                (self.up_since, self.beat) = (Some(s.now), self.beat + 1);
                (Move::Peek, Fire::Aim)
            }
            None => (Move::Cover, Fire::No),
            Some(t) if s.now - t > UP + (self.beat % 3) as f64 * 0.5 => {
                (self.up_since, self.down_until) = (None, s.now + DOWN + (self.beat % 4) as f64 * 0.35);
                (Move::Cover, Fire::No)
            }
            Some(_) if s.sees => (Move::Peek, shot(1.0)),
            Some(t) if s.may_fire && s.unseen < PIN && s.now - t > 0.5 => (Move::Peek, Fire::Suppress),
            Some(_) => (Move::Peek, Fire::Aim),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn team(n: u64) -> Vec<Member> {
        (0..n).map(|id| Member { id, at: Vec2::new(id as f32 * 2.0, 0.0) }).collect()
    }

    #[test]
    fn a_team_warns_then_one_half_fires_while_the_other_goes_round_behind_smoke() {
        let (enemy, team) = (Vec2::new(0.0, 40.0), team(4));
        let mut squad = Squad::new(1);
        let (mut cries, mut smokes, mut most, mut went, mut now) = (vec![], vec![], 0, [false; 4], 0.0);
        while now < 60.0 {
            let (jobs, cry, smoke) = squad.step(now, &team, enemy, false);
            let moving: Vec<_> = jobs.iter().filter_map(|(id, j)| if let Job::Flank(p) = j { Some((*id, *p)) } else { None }).collect();
            assert!(squad.may_fire(now) == (now >= WARNED) && (squad.may_fire(now) || moving.is_empty()));
            for (id, p) in &moving {
                went[*id as usize] = true;
                assert!(p.distance(enemy) > KEEP);
                // Well off the line of fire of those who stay.
                assert!((*p - enemy).normalize().dot((Vec2::new(3.0, 0.0) - enemy).normalize()) < 0.6);
            }
            most = most.max(moving.len());
            cries.extend(cry);
            smokes.extend(smoke);
            now += 0.1;
        }
        assert_eq!((most, went, smokes.len(), cries[0]), (2, [true; 4], 1, Cry::Warn));
        assert!(cries.contains(&Cry::Smoke) && cries.contains(&Cry::Moving) && smokes[0].distance(enemy) < 20.0);
        // Somebody falls: they hold for a while.
        let (jobs, cry, _) = squad.step(now, &team[..3], enemy, false);
        assert!(cry == Some(Cry::ManDown) && jobs.iter().all(|j| j.1 == Job::Suppress));
        // Nobody walks round a car that drives.
        assert!((0..300).all(|i| squad.step(now + i as f64 * 0.1, &team, enemy, true).0.iter().all(|j| j.1 == Job::Suppress)));
    }

    #[test]
    fn a_soldier_fires_in_bursts_from_cover_and_not_before_the_warning_nor_at_somebody_who_gave_up() {
        let base = Sense {
            now: 0.0,
            distance: 30.0,
            sees: true,
            clear: true,
            unseen: 0.0,
            may_fire: true,
            gave_up: false,
            job: Job::Suppress,
            placed: true,
            hurt: false,
            free_gun: true,
        };
        let play = |s: Sense| {
            let (mut me, mut shots, mut covered, mut pinned) = (Soldier::default(), 0, 0, 0);
            for i in 0..600 {
                let (go, fire) = me.step(&Sense { now: i as f64 * 0.05, ..s });
                shots += usize::from(matches!(fire, Fire::Shoot(k) if k <= 0.45));
                pinned += usize::from(fire == Fire::Suppress);
                covered += usize::from(go == Move::Cover);
            }
            (shots, covered, pinned)
        };
        let (shots, covered, _) = play(base);
        assert!((150..450).contains(&shots) && covered > 120, "{shots} {covered}");
        for quiet in [
            Sense { may_fire: false, ..base },
            Sense { gave_up: true, ..base },
            Sense { clear: false, ..base },
            Sense { free_gun: false, ..base },
        ] {
            assert_eq!(play(quiet).0, 0);
        }
        // Out of sight a moment ago: they keep the place under fire. Long ago: they do not.
        assert!(play(Sense { sees: false, unseen: 2.0, ..base }).2 > 100);
        assert_eq!(play(Sense { sees: false, unseen: 20.0, ..base }).2, 0);
    }
}
