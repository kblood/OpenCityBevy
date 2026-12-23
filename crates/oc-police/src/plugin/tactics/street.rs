//! People in the street and the police: whoever really saw where the suspect went tells an officer who asks, and now and then
//! somebody steps in the way of one.

use crate::{
    flat, force, nav, officer,
    plugin::{Cop, Out, POLICE, Police, boats::Aboard, line, officers},
    yaw_of,
};
use bevy::prelude::*;
use oc_city::collide::clouded;
use oc_contract::{Act, Body, Clock, Cue, Dead, Owner, Player, Release, Role, Say, Seated, Spoken, Town, Walk};

/// The system that has the people of the street.
const PEOPLE: &str = "people";
/// Seconds between two looks at who sees the suspect, how many are looked at, and how many the police could ask.
const LOOKS: f64 = 0.4;
const EYES: usize = 3;
const WITNESSES: usize = 16;
const SEES: f32 = 35.0;
/// They remember it for so long, and an officer asks somebody this near.
const REMEMBERS: f64 = 45.0;
const ASKS: f32 = 26.0;
/// From the question to the answer, and to the end.
const ANSWERS: f64 = 1.4;
const TOLD: f64 = 3.0;
const TRIES: f64 = 16.0;
/// Somebody gets in the way at most this often, this likely, and for so long.
const HINDERS: f64 = 35.0;
const LIKELY: f32 = 0.35;
const STANDS: f64 = 4.0;

/// What somebody saw.
#[derive(Clone, Copy, Debug)]
struct Seen {
    who: Entity,
    at: Vec3,
    heading: Option<f32>,
    drives: bool,
    when: f64,
}
#[derive(Clone, Copy, Debug)]
struct Chat {
    officer: Entity,
    seen: Seen,
    began: f64,
    asked: Option<f64>,
    pointed: bool,
}
#[derive(Clone, Copy, Debug)]
struct Hinder {
    officer: Entity,
    who: Entity,
    since: f64,
    said: bool,
}

#[derive(Default)]
pub struct Street {
    seen: Vec<Seen>,
    look_at: f64,
    turn: usize,
    chat: Option<Chat>,
    /// Who has told what they know, or could not be reached.
    asked: Vec<Entity>,
    hinder: Option<Hinder>,
    hinder_at: f64,
    walker: nav::Walker,
    /// People taken from their own system for a moment, and its name.
    lent: Vec<(Entity, &'static str)>,
}
impl Street {
    pub fn stand_down(&mut self) {
        // Whoever was borrowed is given back by the next look round.
        *self = Street { lent: std::mem::take(&mut self.lent), hinder_at: self.hinder_at, ..Street::default() };
    }
    fn busy(&self, who: Entity) -> bool {
        self.chat.is_some_and(|c| c.seen.who == who) || self.hinder.is_some_and(|h| h.who == who)
    }
}

pub fn street(
    clock: Res<Clock>,
    town: Res<Town>,
    mut police: ResMut<Police>,
    mut out: Out,
    mut release: MessageWriter<Release>,
    mut cops: Cops,
    mut people: People,
) {
    let p = &mut *police;
    let now = clock.seconds;
    let mut s = std::mem::take(&mut p.tactics.street);
    if p.level.stars() == 0 || p.busted.is_some() || p.mark.as_ref().is_none_or(|m| m.dead) {
        (s.chat, s.hinder) = (None, None);
        s.seen.clear();
    } else {
        if now >= s.look_at {
            s.look_at = now + LOOKS;
            witnesses(p, &mut s, &town, now);
            if s.chat.is_none() {
                s.chat = ask(p, &s, &cops, &people, now);
            }
            if s.hinder.is_none() && now >= s.hinder_at {
                s.hinder_at = now + 3.0;
                s.hinder = hinder(p, &s, &cops, &people, now);
                if s.hinder.is_some() {
                    s.hinder_at = now + HINDERS;
                }
            }
        }
        s.chat = s.chat.and_then(|c| talk(p, &mut s.walker, &mut s.asked, &town, c, &mut out, &mut cops, &mut people, &clock));
        s.hinder = s.hinder.and_then(|h| stand(p, h, &mut out, &mut cops, &mut people, now));
    }
    // They are taken over just before, and given back right after.
    let wanted = s.chat.filter(|c| c.asked.is_some()).map(|c| c.seen.who).into_iter().chain(s.hinder.map(|h| h.who));
    for who in wanted {
        if s.lent.iter().all(|l| l.0 != who)
            && let Ok((_, owner, ..)) = people.get(who)
            && owner.0 != POLICE
        {
            s.lent.push((who, owner.0));
            release.write(Release { entity: who, to: POLICE });
        }
    }
    let mut lent = std::mem::take(&mut s.lent);
    lent.retain(|(who, from)| {
        let keeps = s.busy(*who);
        // Not when somebody else has them by now, a mission for example. Whoever fell or sits is still ours.
        let taken = people.get(*who).is_ok_and(|q| q.1.0 != POLICE);
        if !keeps && !taken && p.person(*who).is_some() {
            release.write(Release { entity: *who, to: from });
        }
        keeps
    });
    s.lent = lent;
    p.tactics.street = s;
}

/// A few people at a time: who has the suspect in sight right now.
fn witnesses(p: &Police, s: &mut Street, town: &Town, now: f64) {
    s.seen.retain(|w| now - w.when < REMEMBERS);
    let Some(mark) = p.mark.as_ref().filter(|m| !m.dives) else { return };
    let near = || {
        let there = p.folk.iter().filter(|f| f.role == Role::Civilian && !f.dead && f.car.is_none());
        there.filter(|f| f.at.distance_squared(mark.at) < SEES * SEES)
    };
    let count = near().count();
    if count == 0 {
        return;
    }
    s.turn += EYES;
    for f in near().skip(s.turn % count).take(EYES) {
        let (from, to) = (f.at + Vec3::Y * 1.6, mark.at + Vec3::Y * 1.2);
        if !line(&town.solids, from, to) || clouded(&p.smokes, from, to) {
            continue;
        }
        let heading = (mark.velocity.length() > 1.0).then(|| yaw_of(mark.velocity));
        let seen = Seen { who: f.who, at: mark.at, heading, drives: mark.car.is_some(), when: now };
        if let Some(old) = s.seen.iter_mut().find(|w| w.who == f.who) {
            *old = seen;
        } else if s.seen.len() < WITNESSES {
            s.seen.push(seen);
        }
    }
}

type Cops<'w, 's> =
    Query<'w, 's, (Entity, &'static Body, &'static Cop, &'static mut Walk), (Without<Dead>, Without<Seated>, Without<Aboard>)>;
type People<'w, 's> = Query<
    'w,
    's,
    (&'static Body, &'static Owner, &'static mut Walk, &'static mut Act),
    (Without<Cop>, Without<Player>, Without<Dead>, Without<Seated>),
>;

/// An officer who searches, and somebody near who saw more than the police.
fn ask(p: &Police, s: &Street, cops: &Cops, people: &People, now: f64) -> Option<Chat> {
    if p.level.identified() {
        return None;
    }
    let news = |w: &&Seen| {
        let known = p.level.last_known().is_some_and(|l| l.distance(w.at) < 12.0);
        w.when > p.tactics.seen_at + 1.0 && !known && !s.asked.contains(&w.who) && !s.busy(w.who)
    };
    let mut best: Option<(f32, Chat)> = None;
    for w in s.seen.iter().filter(news) {
        let Ok((body, owner, ..)) = people.get(w.who) else { continue };
        if owner.0 != PEOPLE || force::embattled(&p.fronts, flat(body.at)) {
            continue;
        }
        for (officer, own, cop, _) in cops.iter().filter(|c| c.2.post.is_none() && now >= c.2.down_until) {
            if force::embattled(&p.fronts, flat(own.at)) {
                continue;
            }
            let far = own.at.distance(body.at);
            if far < ASKS && !cop.eye.sees && best.as_ref().is_none_or(|b| far < b.0) {
                best = Some((far, Chat { officer, seen: *w, began: now, asked: None, pointed: false }));
            }
        }
    }
    best.map(|b| b.1)
}

/// One step of asking somebody. `None` when it is over.
fn talk(
    p: &mut Police,
    walker: &mut nav::Walker,
    asked: &mut Vec<Entity>,
    town: &Town,
    mut c: Chat,
    out: &mut Out,
    cops: &mut Cops,
    people: &mut People,
    clock: &Clock,
) -> Option<Chat> {
    let now = clock.seconds;
    if p.level.identified() {
        return None;
    }
    if now - c.began > TRIES {
        // Nobody gets to them. The next one, then.
        asked.push(c.seen.who);
        return None;
    }
    let (_, own, cop, mut walk) = cops.get_mut(c.officer).ok()?;
    let (body, owner, mut legs, mut act) = people.get_mut(c.seen.who).ok()?;
    if now < cop.down_until || [body.at, own.at].iter().any(|q| force::embattled(&p.fronts, flat(*q))) {
        return None;
    }
    let to = flat(body.at) - flat(own.at);
    let Some(since) = c.asked else {
        if to.length() > 2.0 {
            let way = walker.way(&town.solids, &officers::outlines(&p.cars), own.at, flat(body.at), now, clock.dt, &mut 1);
            *walk = Walk { way, speed: if to.length() > 7.0 { officer::RUN } else { 2.4 }, ..Walk::default() };
        } else {
            c.asked = Some(now);
            out.shout("Did you see where they went?");
        }
        return Some(c);
    };
    if to.length() > 5.0 {
        // They walked on, and the officer lets them.
        asked.push(c.seen.who);
        return None;
    }
    *walk = Walk { face: Some(yaw_of(to)), ..Walk::default() };
    let points = now - since > ANSWERS;
    if owner.0 == POLICE {
        // They point where they saw them last.
        let face = if points { flat(c.seen.at) - flat(body.at) } else { -to };
        *legs = Walk { face: Some(yaw_of(face)), ..Walk::default() };
        act.set_if_neq(Act::Talk);
    }
    if points && !c.pointed {
        c.pointed = true;
        let text = if c.seen.drives { "They drove off that way!" } else { "They ran that way!" };
        out.say.write(Say { who: "Passer-by".into(), text: text.into(), seconds: 2.5, kind: Spoken::Street });
    }
    if now - since < TOLD {
        return Some(c);
    }
    asked.push(c.seen.who);
    p.level.told(c.seen.at, c.seen.heading, c.seen.when);
    None
}

/// Somebody who does not like what they see, between an officer and an unarmed player.
fn hinder(p: &mut Police, s: &Street, cops: &Cops, people: &People, now: f64) -> Option<Hinder> {
    let mark = p.mark.as_ref().filter(|m| !m.armed && m.car.is_none() && !m.gave_up)?;
    if p.level.stars() > 2 || !p.level.identified() || p.arrest.is_some() || p.hostile {
        return None;
    }
    let there = flat(mark.at);
    let chasing = cops.iter().filter(|c| c.2.eye.sees && now >= c.2.down_until);
    let (officer, own) = chasing.map(|c| (c.0, flat(c.1.at))).find(|c| (5.0..18.0).contains(&c.1.distance(there)))?;
    let between = own.lerp(there, 0.4);
    let near = p.folk.iter().filter(|f| f.role == Role::Civilian && !f.dead && f.car.is_none() && !s.busy(f.who));
    let who = near.filter(|f| flat(f.at).distance(between) < 6.0).map(|f| f.who).find(|w| {
        // Only those of the street, not somebody a mission needs.
        people.get(*w).is_ok_and(|q| q.1.0 == PEOPLE && matches!(q.3, Act::Move | Act::Talk))
    })?;
    (p.dice.unit() < LIKELY).then_some(Hinder { officer, who, since: now, said: false })
}

fn stand(p: &Police, mut h: Hinder, out: &mut Out, cops: &mut Cops, people: &mut People, now: f64) -> Option<Hinder> {
    let mark = p.mark.as_ref().filter(|m| !m.armed && m.car.is_none())?;
    let (_, own, _, mut walk) = cops.get_mut(h.officer).ok()?;
    let (body, owner, mut legs, mut act) = people.get_mut(h.who).ok()?;
    let (officer, here) = (flat(own.at), flat(body.at));
    let way = (flat(mark.at) - officer).normalize_or(Vec2::Y);
    if now - h.since > STANDS || officer.distance(flat(mark.at)) < 2.5 || p.arrest.is_some() || p.level.stars() > 2 {
        return None;
    }
    if owner.0 == POLICE {
        let to = officer + way * 1.5 - here;
        let step = if to.length() > 0.3 { to.normalize_or_zero() } else { Vec2::ZERO };
        *legs = Walk { way: step, speed: 3.0, face: Some(yaw_of(officer - here)), jump: false };
        act.set_if_neq(if to.length() > 1.0 { Act::Move } else { Act::Talk });
    }
    if officer.distance(here) < 2.2 && (here - officer).dot(way) > 0.0 {
        // Nobody is pushed over: the officer goes round slowly.
        walk.speed *= 0.3;
        if !h.said {
            h.said = true;
            out.say.write(Say { who: "Passer-by".into(), text: "Hey, leave them alone!".into(), seconds: 2.0, kind: Spoken::Street });
            out.shout("Step back, please!");
            out.voice(h.officer, Cue::MoveAlong);
        }
    }
    Some(h)
}
