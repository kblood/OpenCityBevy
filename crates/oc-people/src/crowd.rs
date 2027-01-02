//! Everybody of the street together: they take turns to think, and answer what happens around them.

use crate::{
    lights::Car,
    mind::{Call, Ctx, Deed, Doing, Id, Luck, Mind, Near, Nudge, Player, Scene, Someone, Speech, sees},
    streets::{Streets, in_solid, right},
    temper::{Fright, Outcome, Reaction, Shoved, Sort, held_up, hits_back, react, shoved},
    trouble::{BLAST, SHOT, Trouble},
    witness,
};
use glam::Vec2;
use oc_city::collide::World;
use std::collections::HashMap;

/// A crime, as far as a witness cares.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    /// The host's number for it.
    pub number: u32,
    pub by: Id,
    pub victim: Option<Id>,
    pub at: Vec2,
    pub y: f32,
    /// A caller who has not begun yet tells the graver news.
    pub grave: u8,
    /// Seconds it takes to explain.
    pub talk: f32,
    /// Shots are heard, also behind a corner.
    pub loud: bool,
    /// A stolen bicycle: only those near it look up, and half of them shrug.
    pub trifle: bool,
    /// Seconds the deed lasts: a witness needs it long enough to follow (see [`witness`]).
    pub span: f32,
    /// Seconds a witness must have it in view to follow it.
    pub need: f32,
    /// A gun held but not aimed at anybody: most walk on, and few phone.
    pub unaimed: bool,
}

/// The player holds somebody up.
#[derive(Clone, Copy, Debug)]
struct HoldUp {
    whom: Id,
    aimed: f64,
    lost: f64,
    up: bool,
}

/// Share of the people who would call about a gun held but not aimed.
const UNAIMED: f32 = 0.33;

/// Whether `m` sees a deed at `event` at height `y`, within `range`.
fn seen_from(solids: &World, cars: &[Car], m: &Mind, event: Vec2, y: f32, range: f32) -> bool {
    m.at.distance(event) <= range && witness::in_view(m.facing, m.at, event) && witness::line(solids, cars, m.at, m.y, event, y)
}

#[derive(Default)]
pub struct Crowd {
    pub minds: Vec<Mind>,
    index: HashMap<Id, usize>,
    pub near: Near,
    /// What they all keep away from.
    pub trouble: Trouble,
    pub deeds: Vec<Deed>,
    nudges: Vec<Nudge>,
    seats: Vec<(u16, u8)>,
    stands: Vec<(u16, u8)>,
    band: Vec<(u16, u8)>,
    /// The player, and where he is.
    hero: (Id, Vec2),
    /// When the next angry word may fall.
    word_at: f64,
    hold: Option<HoldUp>,
    hold_ready: f64,
    chat_at: f64,
    look_at: f64,
    body_at: f64,
    body: usize,
    last: f64,
    luck: Luck,
    last_alarm: Option<(Fright, Vec2, f64)>,
    /// The cars as they are now, and how dark it is (see [`witness`]).
    cars: Vec<Car>,
    dark: f32,
    /// Witnesses who only heard a deed: they become callers once they have a clear view of it.
    heard: Vec<Heard>,
}

/// Somebody who heard a deed and has not seen it yet: they look for it, and are witnesses once they see it.
#[derive(Clone, Copy, Debug)]
pub struct Heard {
    pub id: Id,
    pub crime: Seen,
    pub range: f32,
    pub until: f64,
}

impl Default for Luck {
    fn default() -> Luck {
        Luck(0x5A5A_1234)
    }
}

/// How far away the player can hold somebody up, and stop a call at gunpoint.
const HOLD_UP: f32 = 10.0;
const HUSH: f32 = 15.0;
const LEVEL: f32 = 6.0;
/// A horn moves whoever is this far before the middle of the car at most, and this far beside its way.
const HONK_AHEAD: f32 = 16.0;
const HONK_WIDE: f32 = 2.0;
/// How near to something tight nobody stays.
const ASIDE: f32 = 1.3;
/// Witnesses look this far.
const WITNESS: f32 = 30.0;
/// The player runs into people faster than this, and this near.
const RUNS: f32 = 2.4;
const BUMP: f32 = 0.95;
/// Whoever is helped must see the player to thank him.
const THANKS: f32 = 15.0;
/// What a car's owner gives for that.
const KEPT_WATCH: i64 = 25;
/// This many people film one accident.
const FILMERS: usize = 6;
/// More phones than this about one culprit are no use to anybody.
const CALLERS: usize = 2;

impl Crowd {
    pub fn add(&mut self, mind: Mind) {
        if self.has(mind.id) {
            return;
        }
        self.index.insert(mind.id, self.minds.len());
        self.minds.push(mind);
    }
    pub fn has(&self, id: Id) -> bool {
        self.index.contains_key(&id)
    }
    pub fn get(&self, id: Id) -> Option<&Mind> {
        self.index.get(&id).map(|&i| &self.minds[i])
    }
    pub fn get_mut(&mut self, id: Id) -> Option<&mut Mind> {
        self.index.get(&id).map(|&i| &mut self.minds[i])
    }
    /// Forgets somebody. A call they were making ends.
    pub fn remove(&mut self, id: Id) -> Option<Mind> {
        let i = self.index.remove(&id)?;
        let mind = self.minds.swap_remove(i);
        if let Some(moved) = self.minds.get(i) {
            self.index.insert(moved.id, i);
        }
        if mind.call.is_some_and(|c| c.begun) {
            self.deeds.push(Deed::HangsUp { who: id });
        }
        Some(mind)
    }

    /// One frame. Bodies are where [`Mind::at`] says; whoever's turn it is thinks and leaves new orders.
    pub fn step(&mut self, s: &Scene, streets: &Streets) {
        self.near.clear();
        self.seats.clear();
        self.stands.clear();
        self.band.clear();
        self.hero = (s.player.id, s.player.at);
        self.trouble.step(s.now);
        self.cars.clear();
        self.cars.extend_from_slice(s.cars);
        self.dark = witness::dark(s.hour);
        for m in &mut self.minds {
            if m.velocity.length_squared() > 0.09 {
                m.facing = m.velocity.normalize();
            }
        }
        self.hear_again(s.now, s.solids);
        for m in &self.minds {
            self.near.add(m.someone());
            match m.doing {
                Doing::Sit { bench, seat } => self.seats.push((bench, seat)),
                Doing::Shelter { shelter, place } => self.stands.push((shelter, place)),
                Doing::Band { stage, place } => self.band.push((stage, place)),
                _ => {}
            }
        }
        for other in s.others {
            self.near.add(*other);
        }
        for m in self.minds.iter_mut().filter(|m| s.now >= m.next) {
            m.think(&mut Ctx {
                scene: s,
                streets,
                near: &self.near,
                trouble: &self.trouble,
                deeds: &mut self.deeds,
                nudges: &mut self.nudges,
                seats: &mut self.seats,
                stands: &mut self.stands,
                band: &mut self.band,
            });
        }
        for nudge in std::mem::take(&mut self.nudges) {
            match nudge {
                Nudge::HandsUp { who, by } => {
                    if let Some(m) = self.get_mut(who).filter(|m| m.doing != Doing::Down) {
                        m.start(Doing::HandsUp(by), s.now, 10.0);
                    }
                }
                Nudge::LetGo { who, by } => self.after_mugging(s, streets, who, by),
            }
        }
        self.player_aims(s, streets);
        self.player_pushes(s, streets);
        if s.player.armed && s.player.on_foot && s.now >= self.look_at {
            self.look_at = s.now + 0.4;
            let p = s.player;
            let reach = if p.aim.is_some() { 20.0 } else { 10.0 };
            self.alarm(s.now, s.solids, streets, Fright::Weapon, p.at, p.y, Some(p.id), reach);
        } else if s.player.masked && s.player.on_foot && s.now >= self.look_at {
            self.look_at = s.now + 0.4;
            let p = s.player;
            self.alarm(s.now, s.solids, streets, Fright::Mask, p.at, p.y, Some(p.id), 9.0);
        }
        // Passers-by find the dead, one body at a time.
        if s.now >= self.body_at {
            self.body_at = s.now + 0.8;
            self.body += 1;
            let dead: Vec<_> = self.minds.iter().filter(|m| m.dead()).map(|m| (m.at, m.y, m.id)).collect();
            if let Some(&(at, y, id)) = dead.get(self.body % dead.len().max(1)) {
                self.alarm(s.now, s.solids, streets, Fright::Body, at, y, Some(id), 12.0);
            }
        }
        self.chat(s, streets);
        self.last = s.now;
    }

    /// Somebody who stands about starts to talk with whoever is or comes near; others join them.
    fn chat(&mut self, s: &Scene, streets: &Streets) {
        if s.now < self.chat_at {
            return;
        }
        self.chat_at = s.now + 0.7;
        let talkers = self.minds.iter().filter(|m| matches!(m.doing, Doing::Talk(_))).count();
        if talkers >= 12 {
            return;
        }
        let trouble = &self.trouble;
        let free = |m: &Mind| {
            let near = m.at.distance(s.player.at) < 45.0 && trouble.around(m.at, 20.0).is_none();
            near && !m.criminal && !m.jogs && m.call.is_none() && s.now > m.since + 0.8
        };
        let beside = |p: Vec2, not: Id| {
            self.near
                .round(p)
                .filter(move |o| o.id != not && o.at.distance(p) < 3.5)
                .find_map(|o| self.get(o.id).filter(|b| matches!(b.doing, Doing::Idle | Doing::Walk) && free(b) && !b.on_crossing(streets)))
        };
        let idle = self.minds.iter().filter(|m| m.doing == Doing::Idle && free(m));
        let pair = idle.filter(|_| talkers < 8).find_map(|a| Some((a.id, beside(a.at, a.id)?.id)));
        let circle = self.minds.iter().find_map(|a| {
            let Doing::Talk(with) = a.doing else { return None };
            let b = self.near.find(with).filter(|b| b.talks_to == Some(a.id) && self.near.before(a.id, b.id) && s.now > a.since + 3.0)?;
            let more = self.near.round(a.at).filter(|o| o.talks_to == Some(a.id) || o.talks_to == Some(b.id)).count();
            // Three, sometimes four.
            let most = if a.seed.is_multiple_of(3) { 4 } else { 3 };
            if more >= most {
                return None;
            }
            let (middle, out) = (a.at.midpoint(b.at), right(b.at - a.at).normalize_or(Vec2::X) * 1.05);
            let open = |p: &Vec2| {
                !streets.on_road(*p, 0.4)
                    && !in_solid(s.solids, *p, a.y)
                    && self.near.round(*p).all(|o| o.at.distance(*p) > 0.6 || o.talks_to.is_none())
            };
            let spot = [middle + out, middle - out].into_iter().find(open)?;
            Some((beside(spot, a.id)?.id, a.id, spot))
        });
        if let Some((a, b)) = pair {
            let seconds = self.luck.between(9.0, 24.0);
            for (who, with) in [(a, b), (b, a)] {
                if let Some(m) = self.get_mut(who) {
                    m.start(Doing::Talk(with), s.now, seconds);
                }
            }
        }
        if let Some((who, with, spot)) = circle.filter(|c| pair.is_none_or(|p| p.0 != c.0 && p.1 != c.0))
            && let Some(m) = self.get_mut(who)
        {
            m.join(with, spot, s.now);
        }
    }

    // ---- the player among them ------------------------------------------------------------------------------------------------

    /// Whom the player runs into.
    fn player_pushes(&mut self, s: &Scene, streets: &Streets) {
        let p = &s.player;
        let speed = p.velocity.length();
        if !p.on_foot || speed < RUNS {
            return;
        }
        let hit = |o: &&Someone| {
            let to = o.at - p.at;
            !o.down && !o.busy && to.length_squared() < BUMP * BUMP && to.dot(p.velocity) > 0.5 * speed * to.length()
        };
        let hits: Vec<Id> = self.near.round(p.at).filter(hit).map(|o| o.id).take(3).collect();
        for id in hits {
            let quiet = s.now < self.word_at;
            let Some(m) = self.get_mut(id).filter(|m| s.now - m.pushed.1 > 1.5) else { continue };
            m.pushed = (if s.now - m.pushed.1 < 30.0 { m.pushed.0 + 1 } else { 1 }, s.now);
            let line = Speech::Hey(m.seed);
            let line = match shoved(m.sort, m.nerve, m.pushed.0) {
                // Nobody stops on a crossing.
                _ if m.on_crossing(streets) => line,
                Shoved::Shouts => {
                    m.start(Doing::Speak(p.id), s.now, 2.2);
                    line
                }
                Shoved::StepsBack => {
                    m.start(Doing::BackOff(p.at), s.now, 1.6);
                    line
                }
                Shoved::ComesAfter => {
                    m.start(Doing::Fight(p.id), s.now, 9.0);
                    Speech::ComeHere
                }
            };
            if !quiet || line == Speech::ComeHere {
                self.word_at = s.now + 2.5;
                self.deeds.push(Deed::Says { who: id, line });
            }
        }
    }

    /// The mugger within reach of the player who has a passer-by in his hands, or the thief at the lock of a car.
    pub fn mugger_near(&self, p: Vec2, y: f32, reach: f32) -> Option<Id> {
        let robs = |m: &&Mind| {
            (matches!(m.doing, Doing::Rob(v) if v != self.hero.0) || m.at_lock()) && (m.y - y).abs() < LEVEL && m.at.distance(p) < reach
        };
        self.minds.iter().filter(robs).min_by(|a, b| a.at.distance(p).total_cmp(&b.at.distance(p))).map(|m| m.id)
    }

    /// Whether that is somebody who has just robbed others.
    pub fn caught(&self, now: f64, who: Option<Id>) -> bool {
        who.and_then(|w| self.get(w)).is_some_and(|m| m.criminal && now < m.hot_until)
    }

    /// The player steps in: the mugger turns on him or runs.
    pub fn step_in(&mut self, now: f64, streets: &Streets, p: &Player, mugger: Id) {
        let at_lock = self.get(mugger).is_some_and(Mind::at_lock);
        self.saved(now, streets, mugger);
        let Some(m) = self.get_mut(mugger) else { return };
        let line = if m.nerve > 0.6 && !p.armed {
            m.start(Doing::Fight(p.id), now, 10.0);
            if at_lock { Speech::WalkOn } else { Speech::StayOut }
        } else {
            m.flee(p.at, streets, now);
            if at_lock { Speech::WrongCar } else { Speech::NotWorthIt }
        };
        self.deeds.push(Deed::Says { who: mugger, line });
    }

    /// The player has taken a mugger off somebody, who is grateful for it. Whoever calls this decides what the mugger does.
    fn saved(&mut self, now: f64, streets: &Streets, mugger: Id) {
        let (_, at) = self.hero;
        if let Some(m) = self.get_mut(mugger).filter(|m| m.at_lock() && m.at.distance(at) < THANKS) {
            // The owner has seen it from a window.
            m.flee(at, streets, now);
            self.deeds.push(Deed::Says { who: mugger, line: Speech::KeptWatch });
            self.deeds.push(Deed::Rewards { amount: KEPT_WATCH });
            return;
        }
        let Some(Doing::Rob(victim)) = self.get(mugger).map(|m| m.doing) else { return };
        let (hero, at) = self.hero;
        let Some(m) = self.get_mut(victim).filter(|m| m.doing == Doing::HandsUp(mugger) && m.at.distance(at) < THANKS) else { return };
        m.start(Doing::Speak(hero), now, 3.0);
        let amount = (purse(m, streets) / 2).max(10);
        self.deeds.push(Deed::Says { who: victim, line: Speech::Saved });
        self.deeds.push(Deed::Rewards { amount });
    }

    // ---- frights --------------------------------------------------------------------------------------------------------------

    /// Something happened at `at` that is seen or heard as far as `reach`. `by` is whoever did it; they do not mind.
    pub fn alarm(&mut self, now: f64, solids: &World, streets: &Streets, fright: Fright, at: Vec2, y: f32, by: Option<Id>, reach: f32) {
        // A burst of shots is one fright.
        if !lasting(fright) {
            if self.last_alarm.is_some_and(|(f, p, t)| f == fright && now - t < 0.3 && p.distance_squared(at) < 25.0) {
                return;
            }
            self.last_alarm = Some((fright, at, now));
        }
        match fright {
            // Nobody keeps away from a shot they could not have heard.
            Fright::Shot => self.trouble.note(now, at, (SHOT.0.min(reach), SHOT.1)),
            Fright::Blast => self.trouble.note(now, at, BLAST),
            _ => {}
        }
        // An accident, not an attack: some come nearer and film it.
        let sight = matches!(fright, Fright::Crash | Fright::RunOver | Fright::Body) && self.trouble.around(at, 20.0).is_none();
        let filming = self.minds.iter().filter(|m| matches!(m.doing, Doing::Film(p) if p.distance(at) < 15.0)).count();
        let mut room = if sight { FILMERS.saturating_sub(filming) } else { 0 };
        let (cars, range) = (&self.cars, witness::reach(reach, self.dark));
        for m in &mut self.minds {
            let distance = m.at.distance(at);
            if distance > range || by == Some(m.id) || m.doing == Doing::Down {
                continue;
            }
            let known = by.filter(|_| lasting(fright));
            if known.is_some() && m.used_to.is_some_and(|(who, until)| Some(who) == known && now < until) {
                continue;
            }
            // Somebody who holds people up is not frightened by a scream.
            if m.criminal && !matches!(fright, Fright::Shot | Fright::Blast) {
                continue;
            }
            let reaction = react(m.sort, m.nerve, fright, distance, m.luck.unit());
            let again = reaction >= Reaction::Cower && reaction as i32 == m.doing.rank() && now - m.since > 0.6;
            if reaction as i32 <= m.doing.rank() && !again {
                continue;
            }
            let unseen = !seen_from(solids, cars, m, at, y, range);
            if fright.needs_sight() && unseen || distance > reach * 0.5 && !sees(solids, m.at, m.y, at, y) {
                continue;
            }
            if let Some(who) = known {
                m.used_to = Some((who, now + if fright == Fright::Body { 60.0 } else { 12.0 }));
            }
            let curious = match m.sort {
                Sort::Student => 0.8,
                Sort::Regular => 0.35,
                _ => 0.0,
            };
            let films = room > 0 && !unseen && reaction == Reaction::Look && !m.jogs && !m.on_crossing(streets) && m.luck.unit() < curious;
            if films {
                m.film(at, solids, streets, now);
                if room == FILMERS {
                    self.deeds.push(Deed::Says { who: m.id, line: Speech::Films(m.seed) });
                }
                room -= 1;
            } else {
                m.frighten(reaction, at, streets, now);
            }
            // Nobody starts in the same instant.
            m.next = now + f64::from(m.luck.between(0.04, 0.35));
        }
    }

    /// A car that looks along `way` blows its horn: whoever stands or walks close before it steps out of its way, and one of them
    /// may say what they think of it. Everybody else only hears it, see [`Crowd::alarm`].
    pub fn honked(&mut self, now: f64, streets: &Streets, at: Vec2, way: Vec2) {
        let side = right(way);
        let mut word = None;
        for m in &mut self.minds {
            let to = m.at - at;
            let (ahead, off) = (to.dot(way), to.dot(side));
            if !(0.0..HONK_AHEAD).contains(&ahead) || off.abs() > HONK_WIDE || Reaction::BackOff as i32 <= m.doing.rank() {
                continue;
            }
            if streets.on_road(m.at, 0.0) {
                // Nobody stands about out here: they walk on, or off the road.
                if m.doing != Doing::Walk {
                    m.start(Doing::Walk, now, 0.0);
                }
                m.hurry_until = now + 8.0;
            } else {
                // Away from the middle of the car's way, to the side where they are.
                let middle = at + way * ahead - side * 0.5f32.copysign(off);
                m.frighten(Reaction::BackOff, middle, streets, now);
            }
            m.next = now + f64::from(m.luck.between(0.1, 0.4));
            word = word.or(Some((m.id, Speech::Honked(m.seed))));
        }
        if let Some((who, line)) = word.filter(|_| now >= self.word_at) {
            self.word_at = now + 6.0;
            self.deeds.push(Deed::Says { who, line });
        }
    }

    /// Whoever is at the line between these two points steps aside, each to their own side, as at a horn.
    pub fn step_aside(&mut self, now: f64, streets: &Streets, from: Vec2, to: Vec2, y: f32) {
        let way = to - from;
        let side = right(way.normalize_or(Vec2::Y));
        for m in &mut self.minds {
            let on = from + way * ((m.at - from).dot(way) / way.length_squared().max(1e-4)).clamp(0.0, 1.0);
            if m.at.distance(on) > ASIDE || (m.y - y).abs() > 2.5 || Reaction::BackOff as i32 <= m.doing.rank() {
                continue;
            }
            if streets.on_road(m.at, 0.0) {
                if m.doing != Doing::Walk {
                    m.start(Doing::Walk, now, 0.0);
                }
                m.hurry_until = now + 8.0;
            } else {
                m.frighten(Reaction::BackOff, on - side * 0.5f32.copysign((m.at - on).dot(side)), streets, now);
            }
            m.next = now + f64::from(m.luck.between(0.1, 0.4));
        }
    }

    /// Somebody of ours was hurt by `by`; `armed` when it was more than a fist.
    pub fn hurt(&mut self, now: f64, streets: &Streets, id: Id, by: Option<Id>, armed: bool) {
        let from = by.and_then(|b| self.near.find(b)).map(|b| b.at);
        if by == Some(self.hero.0) {
            self.saved(now, streets, id);
        }
        let Some(m) = self.get_mut(id).filter(|m| m.doing != Doing::Down) else { return };
        let bold = hits_back(m.sort, m.nerve) || m.criminal && m.nerve > 0.4;
        match by.filter(|&b| b != id) {
            Some(b) if bold && !armed && from.is_some() => {
                if m.doing != Doing::Fight(b) {
                    m.start(Doing::Fight(b), now, 9.0);
                }
            }
            _ => m.flee(from.unwrap_or(m.at + Vec2::X), streets, now),
        }
    }

    /// Knocked over: up again after `seconds`.
    pub fn knock_down(&mut self, now: f64, id: Id, seconds: f32) {
        if let Some(m) = self.get_mut(id).filter(|m| m.doing != Doing::Down) {
            m.start(Doing::Down, now, seconds);
            if m.call.take().is_some_and(|c| c.begun) {
                self.deeds.push(Deed::HangsUp { who: id });
            }
        }
    }

    /// Dead. What they had on them falls to the ground when the player did it.
    pub fn died(&mut self, now: f64, streets: &Streets, id: Id, by_player: bool) {
        if by_player && !self.get(id).is_some_and(Mind::at_lock) {
            self.saved(now, streets, id);
        }
        self.knock_down(now, id, 0.0);
        let Some(m) = self.get_mut(id) else { return };
        if m.dead() {
            return;
        }
        m.since = now;
        m.until = f64::INFINITY;
        let own = match m.criminal {
            true => m.luck.between(20.0, 80.0) as i64,
            false if m.robbed => 0,
            false => purse(m, streets),
        };
        let (at, amount) = (m.at, m.loot + own);
        (m.loot, m.from_player, m.robbed) = (0, 0, true);
        if by_player && amount > 0 {
            self.deeds.push(Deed::Drops { at, amount });
        }
    }

    // ---- witnesses ------------------------------------------------------------------------------------------------------------

    /// Finds those who saw a crime and mean to phone the police: the victim if they can, then the nearest who care.
    pub fn crime(&mut self, now: f64, solids: &World, c: &Seen) {
        let mut busy = 0;
        for call in self.minds.iter_mut().filter_map(|m| m.call.as_mut()).filter(|call| call.by == c.by) {
            busy += 1;
            if !call.begun && call.grave < c.grave {
                (call.crime, call.grave, call.at) = (c.number, c.grave, c.at);
            }
        }
        let able = |m: &Mind| m.id != c.by && !m.criminal && m.doing != Doing::Down && m.call.is_none();
        let call = |ready: f32, seconds: f32| {
            Some(Call { crime: c.number, by: c.by, grave: c.grave, at: c.at, ready: now + f64::from(ready), seconds, begun: false })
        };
        if busy < CALLERS
            && let Some(m) = c.victim.and_then(|v| self.get_mut(v)).filter(|m| able(m))
        {
            // Some of those who pay up are only glad that it is over.
            let willing = match m.doing {
                Doing::HandsUp(_) => held_up(m.sort, false) == Outcome::PayAndCall || m.luck.unit() < 0.3,
                _ => m.luck.unit() < 0.9,
            };
            if willing {
                let (a, b) = (m.luck.unit(), m.luck.unit());
                m.call = call(1.8 + 0.8 * a, 3.4 + 1.4 * b);
                busy += 1;
            }
        }
        if busy >= CALLERS {
            return;
        }
        let (reach, care) = if c.trifle { (WITNESS * 0.4, 0.5) } else { (WITNESS, 1.0) };
        let range = witness::reach(reach, self.dark);
        let long = witness::long_enough(c.span, c.need);
        let mut witnesses: Vec<(f32, usize)> = Vec::new();
        for (i, m) in self.minds.iter().enumerate() {
            let distance = m.at.distance(c.at);
            if distance > range || !able(m) || Some(m.id) == c.victim || matches!(m.doing, Doing::HandsUp(_) | Doing::Fight(_)) {
                continue;
            }
            if long && seen_from(solids, &self.cars, m, c.at, c.y, range) {
                witnesses.push((distance, i));
            } else if c.loud && distance < WITNESS * 0.5 && !self.heard.iter().any(|h| h.id == m.id && h.crime.number == c.number) {
                // Heard only: they look for it, and call once they have a clear view.
                self.heard.push(Heard { id: m.id, crime: *c, range, until: now + 30.0 });
            }
        }
        witnesses.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (distance, i) in witnesses {
            if busy >= CALLERS {
                break;
            }
            let m = &mut self.minds[i];
            // A gun held but not aimed: only a few phone, and only from a safe distance.
            let (share, safe) = if c.unaimed { (UNAIMED, distance >= 8.0) } else { (1.0, true) };
            if safe && m.luck.unit() < m.sort.calls() * care * share {
                let (a, b, far) = (m.luck.unit(), m.luck.unit(), distance / WITNESS);
                m.call = call(1.1 + 0.8 * a + far, 1.4 + 0.6 * a + c.talk + 1.2 * b + 1.5 * far);
                busy += 1;
            }
        }
    }

    /// Heard-only witnesses who now have a clear view of the deed become callers, from then on.
    fn hear_again(&mut self, now: f64, solids: &World) {
        let mut heard = std::mem::take(&mut self.heard);
        heard.retain(|h| {
            if now > h.until {
                return false;
            }
            let Some(&i) = self.index.get(&h.id) else { return false };
            let m = &mut self.minds[i];
            if m.call.is_some() || m.doing == Doing::Down || m.doing == Doing::Call {
                return true;
            }
            if !seen_from(solids, &self.cars, m, h.crime.at, h.crime.y, h.range) {
                return true;
            }
            let (a, b) = (m.luck.unit(), m.luck.unit());
            if m.luck.unit() < m.sort.calls() {
                let c = h.crime;
                m.call = Some(Call {
                    crime: c.number,
                    by: c.by,
                    grave: c.grave,
                    at: c.at,
                    ready: now + f64::from(1.1 + 0.8 * a),
                    seconds: 1.4 + 0.6 * a + c.talk + 1.2 * b,
                    begun: false,
                });
            }
            false
        });
        self.heard = heard;
    }

    /// The caller nearest to `p` within `reach`.
    pub fn caller_near(&self, p: Vec2, y: f32, reach: f32) -> Option<Id> {
        let calls = self.minds.iter().filter(|m| m.doing == Doing::Call && (m.y - y).abs() < LEVEL).map(|m| (m.at.distance(p), m.id));
        calls.filter(|c| c.0 < reach).min_by(|a, b| a.0.total_cmp(&b.0)).map(|c| c.1)
    }

    /// The player makes a caller put the phone away.
    pub fn hush(&mut self, s: &Scene, streets: &Streets, id: Id) {
        let Some(m) = self.get_mut(id) else { return };
        let Some(call) = m.call.take() else { return };
        m.flee(s.player.at, streets, s.now);
        m.used_to = Some((s.player.id, s.now + 12.0));
        if call.begun {
            self.deeds.push(Deed::HangsUp { who: id });
            self.deeds.push(Deed::Says { who: id, line: Speech::PutsPhoneAway });
        }
    }

    // ---- hold-ups -------------------------------------------------------------------------------------------------------------

    /// Whom the player aims at, out to [`HUSH`].
    fn aimed_at(&self, s: &Scene) -> Option<Id> {
        let p = &s.player;
        let (eye, forward) = p.aim.filter(|_| p.on_foot)?;
        let holds = self.hold.map(|h| h.whom);
        let on_line = self.minds.iter().filter(|m| m.doing != Doing::Down && m.at.distance(p.at) < HUSH).filter_map(|m| {
            let to = glam::Vec3::new(m.at.x, m.y + 1.15, m.at.y) - eye;
            let along = to.dot(forward);
            let off = (to - forward * along).length();
            let width = if holds == Some(m.id) { 1.2 } else { 0.85 };
            // The camera hangs behind the player: nobody between the two counts.
            let ahead = (m.at - p.at).dot(Vec2::new(forward.x, forward.z)) > 0.0;
            (along > 0.0 && ahead && off < width).then_some((off + m.at.distance(p.at) * 0.03, m))
        });
        let (_, m) = on_line.min_by(|a, b| a.0.total_cmp(&b.0))?;
        sees(s.solids, p.at, p.y, m.at, m.y).then_some(m.id)
    }

    fn player_aims(&mut self, s: &Scene, streets: &Streets) {
        let dt = (s.now - self.last).clamp(0.0, 0.1);
        let target = self.aimed_at(s);
        if let Some(id) = target
            && self.get(id).is_some_and(|m| m.doing == Doing::Call)
        {
            return self.hush(s, streets, id);
        }
        let distance = |m: &Mind| m.at.distance(s.player.at);
        let Some(mut hold) = self.hold else {
            let fits = |m: &&Mind| distance(m) < HOLD_UP && !matches!(m.doing, Doing::Fight(_) | Doing::HandsUp(_));
            if s.now >= self.hold_ready && target.and_then(|t| self.get(t)).filter(fits).is_some() {
                self.hold = target.map(|whom| HoldUp { whom, aimed: 0.0, lost: 0.0, up: false });
            }
            return;
        };
        let on = target == Some(hold.whom) && self.get(hold.whom).is_some_and(|m| distance(m) < HOLD_UP + 1.0);
        if on {
            (hold.aimed, hold.lost) = (hold.aimed + dt, 0.0);
        } else {
            hold.lost += dt;
        }
        self.hold = Some(hold);
        let player = s.player;
        if !hold.up && hold.aimed > 0.3 {
            self.saved(s.now, streets, hold.whom);
        }
        let Some(m) = self.index.get(&hold.whom).map(|&i| &mut self.minds[i]) else {
            self.hold = None;
            return;
        };
        if hold.lost > 0.35 || hold.up && m.doing != Doing::HandsUp(player.id) {
            // Let go: whoever stood with their hands up runs.
            if m.doing == Doing::HandsUp(player.id) {
                m.flee(player.at, streets, s.now);
            }
            self.hold = None;
            return;
        }
        if !hold.up && hold.aimed > 0.3 {
            if m.criminal || m.robbed {
                if m.criminal && m.nerve > 0.5 {
                    m.start(Doing::Fight(player.id), s.now, 10.0);
                } else {
                    m.flee(player.at, streets, s.now);
                }
                self.hold = None;
                self.hold_ready = s.now + 1.0;
                return;
            }
            if !m.on_crossing(streets) {
                m.start(Doing::HandsUp(player.id), s.now, 20.0);
                m.robbed = true;
                self.hold = Some(HoldUp { up: true, ..hold });
                self.deeds.push(Deed::Robbed { by: player.id, victim: hold.whom, at: player.at });
            }
        } else if hold.up && hold.aimed > 1.7 {
            (self.hold, self.hold_ready) = (None, s.now + 8.0);
            let (id, at) = (m.id, m.at);
            let outcome = held_up(m.sort, player.long_gun);
            match outcome {
                Outcome::Fight => m.start(Doing::Fight(player.id), s.now, 8.0),
                _ => m.flee(player.at, streets, s.now),
            }
            let line = match outcome {
                Outcome::Fight => Speech::FightsBack,
                Outcome::Flee => return,
                Outcome::Pay | Outcome::PayAndCall => {
                    // At their feet, on the player's side.
                    let at = at + (player.at - at).normalize_or_zero() * 0.5;
                    let amount = purse(m, streets);
                    self.deeds.push(Deed::Drops { at, amount });
                    Speech::TakeIt
                }
            };
            self.deeds.push(Deed::Says { who: id, line });
        }
    }

    /// A mugger of the street has had his moment with `who`.
    fn after_mugging(&mut self, s: &Scene, streets: &Streets, who: Id, by: Id) {
        let from = self.get(by).map(|b| b.at);
        let Some(m) = self.get_mut(who).filter(|m| m.doing == Doing::HandsUp(by)) else { return };
        let from = from.unwrap_or(m.at + Vec2::X);
        let first = !std::mem::replace(&mut m.robbed, true);
        let amount = purse(m, streets);
        match held_up(m.sort, false) {
            Outcome::Fight => return m.start(Doing::Fight(by), s.now, 6.0),
            Outcome::Flee => return m.flee(from, streets, s.now),
            Outcome::Pay | Outcome::PayAndCall => m.flee(from, streets, s.now),
        }
        // Whoever brings the mugger down finds it on him.
        if let Some(b) = self.get_mut(by).filter(|_| first) {
            b.loot += amount;
        }
    }
}

/// Something that goes on being there: each person notices it once in a while, not every time it is reported.
fn lasting(fright: Fright) -> bool {
    matches!(fright, Fright::Weapon | Fright::Mask | Fright::Body)
}

/// Dollars on them.
fn purse(m: &mut Mind, streets: &Streets) -> i64 {
    (m.sort.purse() * streets.wealth(m.at) * m.luck.between(0.6, 1.4)).round() as i64
}
