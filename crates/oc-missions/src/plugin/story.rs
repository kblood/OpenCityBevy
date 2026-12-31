//! The mission that is on: its people and cars, what they do for each goal, and every way it can end.

use super::{
    Desk, Heard, MISSIONS, again,
    cast::{Extra, Job, NewCar, NewPerson},
    den::Den,
    scene,
    stage::{GOAL, Hero, START, Stage},
};
use crate::{
    drive::runs_at,
    map::{Map, heading},
    mission::{Actor, Does, Mission, START_RADIUS, What},
    phone,
    run::{Check, Event, Mark, Run, SEEN, Seen, SeenCar, Sight, State, capital, line_seconds},
    sea,
    stealth::{Pace, RUNNING},
    wants::{AirCall, Lent, RadioNews, SetWanted},
};
use bevy::prelude::*;
use oc_contract::*;
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// A failed mission waits this long to be tried again.
const SECOND_CHANCE: f64 = 90.0;
/// How often places at the kerb are looked after, and from how far. The city parks its cars from 150 m on.
const PREPARES: f64 = 0.5;
const PREPARES_FROM: f32 = 170.0;
/// Below this speed a car may start a mission by standing in its ring.
const SLOW: f32 = 4.0;
/// A rival's boat leaves the player a chance.
const RIVAL_PACE: f32 = 0.7;
/// How long somebody on watch stands at each end of the round, and somebody who is followed looks back.
const WATCH_SECONDS: f32 = 3.0;
const LOOK_BACK_SECONDS: f32 = 2.4;

pub struct Story {
    pub run: Run,
    failed_at: f64,
    retry: Option<Retry>,
    /// Who says something, and until when.
    talks: Option<(String, f64)>,
    warned: bool,
    den: Den,
    /// Where the player walked last, for those who come after them.
    trail: Vec<Vec2>,
    /// When the next of those who go for a friend of the player strikes.
    blow_at: f64,
    /// The police have taken what the player had, and nothing was handed out since.
    disarmed: bool,
    /// The goals that have handed out what they give.
    gave: BTreeSet<usize>,
    /// How often somebody who is adrift has called out.
    called: usize,
}
/// How far apart the points of the trail are, and how many are kept.
const CRUMB: f32 = 1.5;
const CRUMBS: usize = 60;
/// The steps of a retry: the player is back, the cast is back, the player sits again.
#[derive(Clone, Copy)]
struct Retry {
    since: f64,
    asked: f64,
    /// What the player sat in when they asked for it.
    sat: Option<Entity>,
}

impl Story {
    pub fn playing(&self) -> bool {
        self.run.state == State::Playing
    }
    /// Ends what it holds outside its cast. True when it was still being played.
    pub fn close(&mut self, st: &mut Stage) -> bool {
        scene::close(st);
        self.den.leave(&self.run, st);
        self.playing()
    }
}

/// Whether a choice may open: on foot, or in a car or aircraft that stands still (under half a metre a second).
pub fn choice_open(riding: bool, speed: f32) -> bool {
    !riding || speed < 0.5
}

#[cfg(test)]
mod choice_rule {
    use super::choice_open;

    #[test]
    fn a_choice_waits_for_the_car_to_stand_still() {
        assert!(choice_open(false, 3.0), "on foot it opens");
        assert!(choice_open(true, 0.0), "in a car at rest it opens");
        assert!(!choice_open(true, 8.0), "in a car at speed it waits");
        assert!(!choice_open(true, 0.5), "a car at half a metre a second still waits");
    }
}

pub fn think(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    let Some(mut story) = desk.story.take() else {
        rings(desk, st, hero);
        return;
    };
    story.disarmed |= desk.heard.setback == Some(true);
    if story.retry.is_some() {
        if retry(&mut story, desk, st, hero) {
            desk.story = Some(story);
        }
        return;
    }
    if !story.playing() {
        if second_chance(&mut story, st, hero) {
            desk.story = Some(story);
        } else {
            story.close(st);
            leave(desk, st);
        }
        return;
    }

    // Only what the player and their friends do: in the streets the police shoot at others all day.
    let ours = friends(&story.run, desk, hero);
    desk.heard.shots.retain(|(by, ..)| ours.contains(by));
    desk.heard.blasts.retain(|(by, ..)| ours.contains(by));
    let Desk { troupe, heard, .. } = &mut *desk;
    for e in troupe.list.iter_mut().filter(|e| e.job == Job::Story && !e.car) {
        let car = st.seat(e.entity).map(|s| s.car);
        e.harmed |= heard.hurts.iter().any(|(by, who)| *who == e.entity && ours.contains(by));
        e.harmed |= heard.rams.iter().any(|(by, on, speed)| *speed > RAM && hero.wheel() == Some(*by) && car == Some(*on));
    }
    story.den.hear(&mut story.run, &mut desk.troupe, &desk.heard, st);
    save_cars(&story.run, desk, st);
    let mut sight = look(&story, desk, st, hero);
    sight.hand = gives_a_hand(&story.run, &sight, st);
    sight.skip = scene::skips(&story.run, st, hero, std::mem::take(&mut desk.skipped));
    // A menu is only opened on foot, or in a car that stands still: a key for driving would move its row.
    sight.chosen = if choice_open(sight.riding, sight.speed) {
        scene::choice(&story.run, story.run.mission.pay(desk.done.get(&story.run.mission.id).copied().unwrap_or(0)), st)
    } else {
        None
    };
    let events = story.run.step(&sight);
    for event in events {
        happen(&mut story, desk, st, hero, event);
    }
    match &story.run.state {
        State::Playing => {
            if story.trail.last().is_none_or(|p| hero.off(*p) > CRUMB) {
                if story.trail.len() == CRUMBS {
                    story.trail.remove(0);
                }
                story.trail.push(hero.at());
            }
            act(&mut story, desk, st, hero);
            show(&mut story, st, &sight);
            if story.run.now().air {
                st.air.0 = Some(AirCall { at: hero.at(), velocity: crate::map::forward(hero.pose.yaw) * hero.pose.speed });
            }
            desk.story = Some(story);
        }
        State::Failed(why) => {
            let why = why.clone();
            scene::close(st);
            story.failed_at = st.now();
            let mission = &story.run.mission;
            st.tell(format!("Mission failed - {why}"), true);
            st.play("mission_failed");
            st.ended.write(MissionEnded { id: mission.id.clone(), won: false });
            if desk.replay.is_none() {
                desk.phone.inbox.add(&mission.giver, phone::sorry(&why));
            }
            desk.troupe.dismiss(Job::Story, st.now());
            desk.story = Some(story);
        }
        State::Won => won(&mut story, desk, st),
    }
}

/// Where missions can be started, on the map and on the ground.
fn rings(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    if desk.work.is_some() || desk.replay.is_some() || hero.dead {
        return;
    }
    let mut start = None;
    for m in desk.missions.values().filter(|m| m.asked_by.is_none() && m.open(&desk.done) && !desk.shut.contains(&m.id)) {
        let Some(at) = m.start.at(&desk.map) else { continue };
        let tracked = desk.tracked.as_ref() == Some(&m.id);
        st.blip(&m.id, at, if tracked { BlipIcon::Goal } else { BlipIcon::Mission }, tracked);
        let off = hero.off(at);
        if off < 90.0 {
            st.ring(at, START_RADIUS, if tracked { GOAL } else { START });
        }
        // A car stops at the kerb beside it.
        let reach = if hero.car.is_some() { 7.0 } else { START_RADIUS };
        if off < reach && start.as_ref().is_none_or(|(o, _)| off < *o) {
            start = Some((off, m.id.clone()));
        }
    }
    if let Some(m) = desk.tracked.as_ref().and_then(|id| desk.missions.get(id)) {
        let to = m.start.at(&desk.map).unwrap_or_default();
        st.goal.text = format!("Meet {} in {}", m.first_name(), desk.map.district(to));
    }
    let Some(m) = start.and_then(|(_, id)| desk.missions.get(&id)).cloned() else { return };
    if st.wanted.stars > 0 {
        st.prompt.offer(30, format!("{} waits until you lose the police", m.first_name()));
    } else if hero.pose.speed.abs() > SLOW {
        st.prompt.offer(30, format!("Stop in the ring · {}", m.name));
    } else if st.offer(30, &format!("Start {}", m.name)) {
        begin(desk, st, m);
    }
}

/// Begins what somebody of the city has asked for, as soon as they are ours.
pub fn asked(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    let Some((ask, since)) = desk.asked.take() else { return };
    let mission = desk.missions.get(&ask.id).filter(|m| m.asked_by.is_some() && desk.offers(&m.id)).cloned();
    let free = desk.story.is_none() && desk.work.is_none() && desk.replay.is_none();
    let Some(mission) = mission.filter(|_| free && !hero.dead && st.wanted.stars == 0) else {
        return give_up(ask.who, st);
    };
    let ours = ask.who.filter(|(e, _)| st.bodies.get(*e).is_ok_and(|b| b.5.is_some_and(|o| o.0 == MISSIONS)));
    if ours.is_none() && st.now() - since < ASKED_SECONDS {
        desk.asked = Some((ask, since));
        return;
    }
    let who = mission.asked_by.clone().unwrap_or_default();
    begin(desk, st, mission);
    if desk.story.is_none() {
        give_up(ask.who, st);
    } else if let Some(them) = ours {
        let yaw = st.pose(them.0).map_or(0.0, |p| p.yaw);
        desk.troupe.adopt(Job::Story, &who, them, yaw, st.now());
    }
}
/// So long somebody who is lent may take to become ours, and the player to be set down.
const ASKED_SECONDS: f64 = 0.6;

fn give_up(who: Option<(Entity, &'static str)>, st: &mut Stage) {
    st.release.write_batch(who.map(|(entity, to)| Release { entity, to }));
}

pub fn begin(desk: &mut Desk, st: &mut Stage, mission: Mission) {
    let chosen = desk.done.keys().filter(|k| k.contains('/')).cloned();
    let Some(run) = Run::new(Arc::new(mission), &desk.map, chosen) else {
        st.answer("Nobody is here.", false);
        return;
    };
    desk.tracked = None;
    desk.sent = None;
    // What an earlier try left on the street goes first.
    desk.troupe.clear(Some(Job::Story), st);
    desk.troupe.forget_old();
    st.tell(run.mission.name.clone(), true);
    st.play("mission");
    st.started.write(MissionStarted { id: run.mission.id.clone() });
    st.film(&run.mission, "start");
    let mut den = Den::default();
    den.ask(&run, st);
    desk.story = Some(Story {
        run,
        failed_at: 0.0,
        retry: None,
        talks: None,
        warned: false,
        den,
        trail: Vec::new(),
        blow_at: 0.0,
        disarmed: false,
        gave: BTreeSet::new(),
        called: 0,
    });
}

fn won(story: &mut Story, desk: &mut Desk, st: &mut Stage) {
    story.close(st);
    if desk.replay.is_some() {
        return again::won(story, desk, st);
    }
    let m = &story.run.mission;
    let times = desk.done.entry(m.id.clone()).or_default();
    let pay = m.pay(*times) + story.run.bonus();
    *times += 1;
    let picked: Vec<_> = m.picks().filter(|p| story.run.tags.contains(&p.tag)).collect();
    for pick in &picked {
        desk.done.insert(format!("{}/{}", m.id, pick.tag), 1);
    }
    if story.run.tags.contains(SEEN) {
        desk.done.insert(format!("{}/{SEEN}", m.id), 1);
    }
    for (station, text) in picked.iter().flat_map(|p| &p.news).chain(&m.news) {
        st.news.write(RadioNews { station: station.clone(), text: text.clone() });
    }
    // No more than there is to take, and people in stories take no card.
    let pay = pay.max(-st.wallet.cash);
    st.give(pay, m.name.clone());
    let sum = if pay < 0 { format!("you paid ${}", -pay) } else { format!("${pay}") };
    st.tell(format!("Mission passed - {} - {sum}", m.name), true);
    st.play("mission_passed");
    desk.phone.inbox.add(&m.giver, phone::thanks(m, pay));
    leave(desk, st);
    st.ended.write(MissionEnded { id: m.id.clone(), won: true });
    st.film(m, &end(&story.run));
    if let Some(next) = m.next.as_ref().and_then(|id| desk.missions.get(id)).cloned()
        && !desk.shut.contains(&next.id)
        && next.open(&desk.done)
    {
        begin(desk, st, next);
    }
}

/// The moment of the sequence that ends it, by what was chosen.
pub fn end(run: &Run) -> String {
    let mut picked = run.mission.picks().filter(|p| run.tags.contains(&p.tag)).map(|p| format!("end/{}", p.tag));
    picked.find(|e| run.mission.films.contains_key(e)).unwrap_or_else(|| "end".into())
}

/// The player gives it up. Pays nothing.
pub fn abandon(desk: &mut Desk, st: &mut Stage) {
    if desk.replay.is_some() {
        return again::leave(desk, st);
    }
    let Some(mut story) = desk.story.take() else { return };
    let playing = story.close(st);
    let m = &story.run.mission;
    if playing {
        st.ended.write(MissionEnded { id: m.id.clone(), won: false });
    }
    desk.phone.inbox.add(&m.giver, phone::WALKED_AWAY);
    st.answer(format!("{} abandoned", m.name), false);
    leave(desk, st);
}

/// The one way out of a mission, whatever the end was: nobody and nothing of it stays.
pub fn leave(desk: &mut Desk, st: &mut Stage) {
    desk.troupe.dismiss(Job::Story, st.now());
}

/// A failed mission can be tried again from its last goal. False when the time for that is over.
fn second_chance(story: &mut Story, st: &mut Stage, hero: &Hero) -> bool {
    let State::Failed(why) = &story.run.state else { return false };
    if st.now() - story.failed_at > SECOND_CHANCE {
        return false;
    }
    st.goal.text = format!("{} failed - {why}", story.run.mission.name);
    if !hero.dead && !hero.cuffed && st.now() - story.failed_at > 1.5 && st.offer(3, &format!("Try {} again", story.run.mission.name)) {
        again(story, st, hero);
    }
    true
}

/// Asked for by the phone.
pub fn try_again(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    if let Some(mut story) = desk.story.take() {
        if matches!(story.run.state, State::Failed(_)) && !hero.dead && !hero.cuffed {
            again(&mut story, st, hero);
        }
        desk.story = Some(story);
    }
}

fn again(story: &mut Story, st: &mut Stage, hero: &Hero) {
    story.run.rewind();
    story.trail.clear();
    story.called = 0;
    let check = &story.run.check;
    // Everybody of the failed try goes at once, then the player is put back, then the cast comes anew.
    let mut at = st.ground(check.at);
    at.y = at.y.max(check.height);
    st.teleport.write(Teleport { who: hero.id, at, yaw: check.yaw });
    st.heat.write(SetWanted { stars: 0, at });
    story.retry = Some(Retry { since: st.now(), asked: -10.0, sat: hero.car });
}

/// False when the mission has to be given up.
fn retry(story: &mut Story, desk: &mut Desk, st: &mut Stage, hero: &Hero) -> bool {
    let Some(mut step) = story.retry else { return true };
    let waited = st.now() - step.since;
    let check = story.run.check.clone();
    if waited < 0.1 {
        return true;
    }
    if step.asked < 0.0 {
        desk.troupe.spare_laden(st);
        desk.troupe.clear(Some(Job::Story), st);
        story.den.ask(&story.run, st);
        enter(&story.run, desk, st, hero, Some((&check, step.sat)));
        step.asked = 0.0;
        story.retry = Some(step);
        return true;
    }
    // Back at the wheel, if that is where the goal began.
    if let Some(car) = check.driving.as_ref().and_then(|id| desk.troupe.get(Job::Story, id)).filter(|_| waited < 6.0)
        && hero.wheel() != Some(car.entity)
    {
        if car.there && st.now() - step.asked > 1.0 {
            step.asked = st.now();
            st.get_in.write(GetIn { who: hero.id, car: car.entity, seat: 0, force: true });
            story.retry = Some(step);
        }
        return true;
    }
    story.retry = None;
    st.started.write(MissionStarted { id: story.run.mission.id.clone() });
    let sight = look(story, desk, st, hero);
    for event in story.run.retry(&sight) {
        happen(story, desk, st, hero, event);
    }
    true
}

/// Brings the people and cars that belong to the present goal. For a second try, with its check and the car the player sat in, also
/// those of earlier goals who are still needed.
fn enter(run: &Run, desk: &mut Desk, st: &mut Stage, hero: &Hero, again: Option<(&Check, Option<Entity>)>) {
    let check = again.map(|a| a.0);
    let m = run.mission.clone();
    // Whoever was to come with a goal that did not take place comes with the next one.
    let missed = |from: usize| from < run.goal && m.goals[from..run.goal].iter().all(|g| !g.fits(&run.tags));
    let comes = |from: usize, needed: bool| match from.cmp(&run.goal) {
        Ordering::Greater => false,
        Ordering::Equal => check.is_none() || needed,
        Ordering::Less => needed && (check.is_some() || missed(from)),
    };
    let Desk { map, troupe, .. } = desk;
    for (id, car) in m.cars.iter().filter(|(id, c)| comes(c.from, run.needs_car(id))) {
        if troupe.get(Job::Story, id).is_some() {
            continue;
        }
        let kept = check.and_then(|c| c.cars.get(id)).copied();
        let driver = m.people.values().find(|p| p.drives.as_ref() == Some(id));
        // Who has yet to drive off does so from the start; who was caught earlier is still where that was.
        let came_before = car.from < run.goal && !missed(car.from);
        let (at, yaw) = if let Some(kept) = kept.filter(|_| driver.is_none() || came_before) {
            kept
        } else if let Some(at) = car.at.as_ref().and_then(|p| p.at(map)) {
            (troupe.make_room(map, at, car.yaw, st), car.yaw)
        } else if let Some(spot) = arrival(map, st, hero) {
            spot
        } else {
            continue;
        };
        let expected = m.people.values().any(|p| p.wheels(0).any(|c| c == id));
        let keeper = if expected || car.locked { Keeper::Story } else { Keeper::Nobody };
        let new = NewCar { id, model: &car.model, paint: car.colour(), keeper, at, yaw, motion: Motion::Free };
        let old = again.and_then(|(_, sat)| troupe.old_car(&new, sat, st));
        let entity = old.unwrap_or_else(|| troupe.car(Job::Story, new, st));
        if car.lent {
            st.commands.entity(entity).try_insert(Lent);
        } else {
            st.commands.entity(entity).try_remove::<Lent>();
        }
        let opened = m.goals[..run.goal].iter().any(|g| matches!(&g.what, What::Enter { car } if car == id));
        troupe.list.last_mut().expect("just made").alarmed = car.locked && !opened;
        for (who, p) in m.people.iter().filter(|(_, p)| p.drives.as_ref() == Some(id)) {
            let new = NewPerson { id: who, role: Role::Story, seed: p.seed, at, height: None, yaw, weapon: p.weapon.as_deref() };
            troupe.person(Job::Story, new, st);
            troupe.list.last_mut().expect("just made").seat = Some((entity, 0));
        }
    }
    for (id, p) in m.people.iter().filter(|(id, p)| p.drives.is_none() && comes(p.from, run.needs_person(id))) {
        if troupe.get(Job::Story, id).is_some() {
            continue;
        }
        let kept = check.filter(|_| p.from < run.goal && !missed(p.from)).map(|c| c.people.get(id).copied());
        // A passenger comes with the car.
        let car = p.aboard().and_then(|car| Some((car, m.cars.get(car)?.at.as_ref()?.at(map)?)));
        // Whoever fell for an earlier goal does not come back.
        let Some(at) = kept.unwrap_or_else(|| p.at.as_ref().and_then(|a| a.at(map)).or(car.map(|c| c.1))) else { continue };
        // A hideout may lie on a roof. Who walked away from there since is on the street.
        let home = p.at.as_ref().filter(|a| kept.is_none() || a.at(map).is_some_and(|a| a.distance(at) < 12.0));
        let height = home.and_then(|a| if p.does == Does::Adrift { Some(sea::SEA + AFLOAT) } else { st.floor(a) });
        let new = NewPerson { id, role: Role::Story, seed: p.seed, at, height, yaw: p.yaw, weapon: p.weapon.as_deref() };
        troupe.person(Job::Story, new, st);
        if let Some((car, _)) = car
            && let Some(entity) = troupe.get(Job::Story, car).map(|e| e.entity)
        {
            let before = m.people.iter().take_while(|(other, _)| *other != id).filter(|(_, o)| o.aboard() == Some(car)).count();
            troupe.list.last_mut().expect("just made").seat = Some((entity, 1 + before as u8));
        }
    }
}

/// The parked cars go that stand where cars of ours will: those of the missions that can be begun near by, of later goals of this one,
/// and of the depots. From as far as cars are parked at all, so that the player hardly ever sees one go.
pub fn prepare(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    if st.now() < desk.prepared {
        return;
    }
    desk.prepared = st.now() + PREPARES;
    let Desk { map, missions, done, shut, story, work, stands, troupe, .. } = desk;
    let mut places: Vec<(Vec2, f32)> = Vec::new();
    let mut add = |m: &Mission, from: &dyn Fn(usize) -> bool| {
        let cars = m.cars.values().filter(|c| from(c.from));
        places.extend(cars.filter_map(|c| Some((c.at.as_ref()?.at(map)?, c.yaw))));
    };
    if let Some(story) = story {
        let goal = story.run.goal;
        add(&story.run.mission, &|from| from > goal);
    } else if work.is_none() {
        let open = |m: &&Mission| !shut.contains(&m.id) && m.open(done);
        let near = |m: &&Mission| m.start.at(map).is_some_and(|p| hero.off(p) < PREPARES_FROM);
        missions.values().filter(near).filter(open).for_each(|m| add(m, &|from| from == 0));
    }
    // Both towns' stands: only the ones near the player are prepared, so the other town's never are.
    places.extend(stands.iter().flat_map(|s| s.1.iter().flat_map(|town| town.iter().flatten().copied())));
    for (at, yaw) in places.into_iter().filter(|p| hero.off(p.0) < PREPARES_FROM) {
        troupe.prepare(map, at, yaw, st);
    }
}

/// Where a rival's car comes from: out of sight, a short way by road from the player.
fn arrival(map: &Map, st: &Stage, hero: &Hero) -> Option<(Vec2, f32)> {
    let taken = |p: Vec2| st.sees(p) || st.car_near(p, 7.0);
    // By road, not as the crow flies: from the far side of a block they would come a minute late.
    let spot = map.comes_from(hero.at(), 45.0, 110.0, 90.0, taken).or_else(|| {
        // Nowhere hidden: then at least farther off.
        map.out_of_sight(hero.at(), 90.0, 200.0, 120.0, |p| st.car_near(p, 7.0))
    })?;
    Some((spot.at, heading(spot.way)))
}

/// A tough car that burns or falls apart drives on, a few times.
fn save_cars(run: &Run, desk: &mut Desk, st: &mut Stage) {
    // While the game waits nobody would put the fire out.
    if st.dt() <= 0.0 {
        return;
    }
    for (id, car) in run.mission.cars.iter().filter(|(_, car)| car.tough > 0) {
        if let Some(e) = desk.troupe.get_mut(Job::Story, id)
            && e.there
            && e.saved < car.tough
            && st.vehicles.get(e.entity).is_ok_and(|v| v.on_fire || v.shape < SPENT)
            && let Ok(mut v) = st.vehicles.get_mut(e.entity)
        {
            e.saved += 1;
            // More than it has now puts the fire out.
            v.shape = (v.shape + 0.05).clamp(SAVED, 1.0);
        }
    }
}
const SPENT: f32 = 0.25;
const SAVED: f32 = 0.6;

/// Metres a second at which a car of the player hurts who sits in the other.
const RAM: f32 = 7.0;

/// What the rules see this frame.
fn look(story: &Story, desk: &Desk, st: &Stage, hero: &Hero) -> Sight {
    let mut s = Sight {
        dt: st.dt(),
        at: hero.at(),
        yaw: hero.pose.yaw,
        speed: hero.pose.speed,
        riding: hero.car.is_some(),
        height: st.height(hero.car.unwrap_or(hero.id)),
        looking: looks(story, st),
        down: hero.dead || desk.heard.setback == Some(false),
        arrested: hero.cuffed || desk.heard.setback == Some(true),
        stars: st.wanted.stars,
        pace: match () {
            () if hero.car.is_none() && st.pressed.is(Action::Crouch) => Pace::Quiet,
            () if hero.pose.speed.abs() > RUNNING => Pace::Run,
            () => Pace::Walk,
        },
        alarm: story.den.alarm() || story.run.mission.depot && desk.heard.depot,
        hacked: desk.heard.hacked.clone(),
        thing: story.den.thing(&story.run, st),
        ..default()
    };
    let aloft = |car: Entity| st.vehicles.get(car).is_ok_and(|v| sea::is_aircraft(&v.model));
    let below = st.town.solids.ground(hero.at(), s.height + 0.5, 0.0).max(st.ground(hero.at()).y).max(sea::SEA);
    s.flying = hero.car.is_some_and(aloft) && s.height > below + 1.5;
    let watchers: Vec<&String> = story.run.watchers().collect();
    for e in desk.troupe.of(Job::Story).filter(|e| e.there) {
        let Some(pose) = st.pose(e.entity) else { continue };
        if e.car {
            s.cars.insert(e.id.clone(), SeenCar { at: pose.at, yaw: pose.yaw, shape: st.shape(e.entity) });
            if hero.wheel() == Some(e.entity) {
                s.driving = Some(e.id.clone());
            }
        } else if story.run.mission.people.contains_key(&e.id) {
            let dead = st.is_dead(e.entity);
            let watches = !dead && watchers.contains(&&e.id);
            s.alarm |= watches && (e.alarmed || alarmed(e, st, hero, &desk.heard));
            let clear = watches && hero.off(pose.at) < 20.0 && st.clear(pose.at, hero.at());
            let hurt = e.harmed;
            if hero.car.is_some() && st.seat(e.entity).map(|s| s.car) == hero.car {
                s.aboard.insert(e.id.clone());
            }
            // The talk with somebody who was fetched from the water is ashore, not on the way there.
            let ashore = match &story.run.now().what {
                What::Talk { with, .. } if with.contains(&e.id) => {
                    story.run.mission.people.get(&e.id).and_then(|p| p.lands.as_ref()).and_then(|p| p.at(&desk.map))
                }
                _ => None,
            };
            s.people.insert(
                e.id.clone(),
                Seen { at: ashore.unwrap_or(pose.at), height: st.height(e.entity), yaw: pose.yaw, clear, dead, hurt, fleeing: e.fleeing },
            );
        }
    }
    s
}

/// How near one has to be to give somebody in the water a hand.
const HAND: f32 = 3.5;
/// Whether the player gives whoever swims beside them a hand. It is offered all the time, asked for or not: from a boat only when they ask,
/// or nobody could get off it beside them.
fn gives_a_hand(run: &Run, s: &Sight, st: &mut Stage) -> bool {
    let What::Follow { who, swim: Some(_), .. } = &run.now().what else { return false };
    let asks = run.swimming.asks.is_some();
    let near = s.people.get(who).is_some_and(|p| !p.dead && p.height < sea::SEA - 0.8 && p.at.distance(s.at) < HAND);
    if !near || !asks && (s.riding || run.tags.contains(crate::mission::HELPED)) {
        return false;
    }
    let name = &run.mission.people[who].name;
    st.offer(if asks { 28 } else { 4 }, &format!("Give {name} a hand"))
}

/// The player has what a `look` goal is about in the middle of the picture, and nothing is in between.
fn looks(story: &Story, st: &Stage) -> bool {
    let What::Look { height, .. } = &story.run.now().what else { return false };
    let ground = st.ground(story.run.spots()[0]);
    // A boat lies on the water, not on the ground below it.
    let to = ground.with_y(ground.y.max(sea::SEA) + *height) - st.view.eye;
    let off = to.length().max(0.1);
    let way = to / off;
    // A hand's width at arm's length, and what is looked at may be solid itself.
    way.dot(st.view.forward) > 0.985 && st.town.solids.sweep(st.view.eye, way, off, 0.05) > off - 2.5
}

fn happen(story: &mut Story, desk: &mut Desk, st: &mut Stage, hero: &Hero, event: Event) {
    match event {
        Event::Goal(n) => {
            if n > 0 {
                st.play("checkpoint");
            }
            story.talks = None;
            enter(&story.run, desk, st, hero, None);
            // Who has no part any more goes; the others start the goal afresh.
            let run = &story.run;
            let over: Vec<String> = desk
                .troupe
                .of(Job::Story)
                .filter(|e| if e.car { !run.needs_car(&e.id) } else { !run.needs_person(&e.id) })
                .map(|e| e.id.clone())
                .collect();
            for id in over {
                desk.troupe.dismiss_one(Job::Story, &id, st.now());
            }
            // Not who walks a round: they would turn on their heel in the moment something is taken behind their back.
            let on_round = |id: &str| {
                let shadowed = matches!(&run.now().what, What::Shadow { who, .. } if who == id);
                !shadowed && run.mission.people.get(id).is_some_and(|p| p.does == Does::Watches)
            };
            for e in desk.troupe.list.iter_mut().filter(|e| e.job == Job::Story && !on_round(&e.id)) {
                (e.leg, e.pause) = (0, 0.0);
            }
            if story.run.now().guards.is_some() {
                story.den.tell(&story.run, st);
            }
            let mut gives = story.run.now().gives.clone();
            let first = story.gave.insert(story.run.goal) && !gives.is_empty();
            if story.disarmed {
                gives.extend(story.run.handed_out());
            }
            story.disarmed &= gives.is_empty();
            // On a second try only what is missing of it.
            let gives = if first { gives } else { lacks(gives, &st.armed.0) };
            for (weapon, rounds) in gives {
                st.arm.write(GiveWeapon { who: hero.id, weapon, rounds });
            }
        }
        Event::Say(who, text) => {
            // Lines of one goal come one after another.
            st.speak(&who, &text);
            story.talks = Some((who, st.now() + f64::from(line_seconds(&text))));
        }
        Event::Stars(stars) => {
            let at = st.ground(hero.at());
            st.heat.write(SetWanted { stars, at });
        }
        Event::Collected(_) => {
            st.play("pickup");
            if let Some((done, all)) = story.run.count()
                && done < all
            {
                st.tell(format!("{done} of {all}"), false);
            }
        }
        Event::Photo => st.play("camera_shutter"),
        Event::Noticed => {
            st.play("notice");
            st.tell("They know you are here.", false);
        }
        // Handled where the state is read.
        Event::Won | Event::Failed(_) => {}
    }
}

/// What is missing to have as many rounds as all of these together. Nobody has to give any back.
pub fn lacks(gives: Vec<(String, u32)>, has: &[(String, u32)]) -> Vec<(String, u32)> {
    let mut all: Vec<(String, u32)> = Vec::new();
    for (weapon, rounds) in gives {
        match all.iter_mut().find(|a| a.0 == weapon) {
            Some(known) => known.1 += rounds,
            None => all.push((weapon, rounds)),
        }
    }
    all.retain_mut(|(weapon, rounds)| {
        let had = has.iter().find(|h| h.0 == *weapon).map(|h| h.1);
        *rounds = rounds.saturating_sub(had.unwrap_or(0));
        had.is_none() || *rounds > 0
    });
    all
}

/// Everybody of the mission does their part.
fn act(story: &mut Story, desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    let Desk { map, troupe, heard, .. } = desk;
    let run = &story.run;
    let goal = &run.now().what;
    // Whoever is in a scene looks at the first of it, and the first at the second, or at the player.
    let place = |id: &String| troupe.get(Job::Story, id).and_then(|e| st.at(e.entity));
    let scene: BTreeMap<String, Option<Vec2>> = match goal {
        What::Talk { with, .. } => with.iter().map(|id| (id.clone(), with.iter().find(|o| *o != id).and_then(place))).collect(),
        _ => BTreeMap::new(),
    };
    let talks = story.talks.as_ref().filter(|(_, until)| st.now() < *until).map(|(who, _)| who.clone());
    let ids: BTreeMap<String, Entity> = troupe.of(Job::Story).map(|e| (e.id.clone(), e.entity)).collect();

    // A locked car is opened the hard way.
    for e in troupe.list.iter_mut().filter(|e| e.job == Job::Story && e.car && e.alarmed) {
        if hero.wheel() == Some(e.entity) {
            e.alarmed = false;
            let at = st.at(e.entity).unwrap_or(hero.at());
            let window = st.ground(at) + Vec3::Y;
            st.effect.write(Effect { kind: Fx::Glass, at: window, way: Vec3::Y, size: 1.0 });
            st.play_at("glass", at);
            st.crime.write(Crime { kind: CrimeKind::CarTheft, by: hero.id, victim: None, at: window });
        }
    }

    let (mut lost, mut landed) = (Vec::new(), Vec::new());
    for i in 0..troupe.list.len() {
        let e = &mut troupe.list[i];
        if e.job != Job::Story || e.car || !e.there || st.is_dead(e.entity) {
            continue;
        }
        let Some(actor) = run.mission.people.get(&e.id) else { continue };
        let Some(at) = st.at(e.entity) else { continue };
        let to_hero = heading(hero.at() - at);

        let wheel = actor.wheel(run.goal).and_then(|c| ids.get(c)).copied();
        if !actor.later.is_empty() {
            // Out of the one, and into the next.
            e.seat = wheel.map(|car| (car, 0));
            if st.seat(e.entity).is_some_and(|s| Some(s.car) != wheel && hero.car != Some(s.car)) {
                e.climb_out(st);
                continue;
            }
        }
        if let Some(car) = wheel {
            let id = e.id.clone();
            let Some(car) = troupe.list.iter_mut().find(|c| c.entity == car && c.there) else { continue };
            if !car.has_driver(st, ids[&id]) {
                continue;
            }
            match (actor.does, goal) {
                (_, What::Collect { rival: Some(rival), .. }) if *rival == id => {
                    // From the other end of the row.
                    let next = (0..run.spots().len()).rev().find(|n| !run.is_taken(*n));
                    car.drive(st, map, run.spots()[next.unwrap_or(0)], RIVAL_PACE, false);
                }
                (Does::Hunts, What::Escape { .. }) => {
                    if car.hunt_failed(st, hero) {
                        lost.push((id, car.id.clone()));
                    } else {
                        car.hunt(st, map, hero);
                    }
                }
                (Does::Flees, What::Chase { who, stay, lawful, .. }) if *who == id => {
                    let legs = run.spots();
                    let to = legs[car.leg.min(legs.len() - 1)];
                    let last = car.leg + 1 >= legs.len();
                    car.rushes = !*lawful;
                    car.drive(st, map, to, runs_at(hero.off(at), *stay), last);
                    if !last && st.at(car.entity).is_some_and(|p| p.distance(to) < 14.0) {
                        car.leg += 1;
                    }
                }
                _ => car.brake(st),
            }
            continue;
        }

        if actor.does == Does::Adrift {
            let seat = actor.rides.as_ref().and_then(|c| ids.get(c)).copied();
            match adrift(e, run, &mut story.called, actor, seat, st, hero, map) {
                Adrift::Ashore => {}
                Adrift::AtSea => continue,
                Adrift::Lands(at) => {
                    landed.push((e.id.clone(), at));
                    continue;
                }
            }
        }

        let talking = talks.as_deref().is_some_and(|t| actor.name.contains(t));
        // One who came along does not stay behind when the player gets into a car before the talk is over.
        let left = hero.car.is_some() && follows(run, &e.id);
        if let Some(other) = scene.get(&e.id).filter(|_| !left && st.seat(e.entity).is_none()) {
            let to = other.unwrap_or(hero.at());
            e.stand(st, heading(to - at), if talking { Act::Talk } else { Act::Move });
            continue;
        }
        if let What::Shadow { who, .. } = goal
            && *who == e.id
        {
            let legs = run.spots();
            let to = legs[e.leg.min(legs.len() - 1)];
            if e.pause > 0.0 {
                e.pause -= st.dt();
                e.stand(st, e.yaw, Act::Move);
            } else if e.go(st, map, to, 1.5) && e.leg + 1 < legs.len() {
                (e.leg, e.pause) = (e.leg + 1, LOOK_BACK_SECONDS);
                e.yaw += std::f32::consts::PI;
            }
            continue;
        }

        if follows(run, &e.id) {
            come_along(e, story, st, map, hero);
            continue;
        }
        match actor.does {
            Does::Waits => waits(e, story, st, map, hero, &ids, talking),
            Does::Guards => {
                e.alarmed |= alarmed(e, st, hero, heard);
                if e.alarmed {
                    e.flee(st, hero.at(), 4.0);
                } else {
                    let yaw = if hero.off(at) < 8.0 { to_hero } else { actor.yaw };
                    e.stand(st, yaw, Act::Move);
                }
            }
            Does::Fights => {
                let sees = hero.off(at) < 20.0 && !hero.dead && st.clear(at, hero.at());
                e.alarmed |= sees || alarmed(e, st, hero, heard);
                if e.alarmed && !hero.dead {
                    e.fight(st, map, hero.id, reach(actor.weapon.as_deref()), 0.35);
                } else {
                    e.stand(st, actor.yaw, Act::Move);
                }
            }
            Does::Watches => {
                // Whom the player is still to follow knows nothing of what others saw.
                let awaited = run.is_awaited(&e.id);
                e.alarmed |= run.tags.contains(SEEN) && !awaited || alarmed(e, st, hero, heard);
                if e.alarmed && !hero.dead {
                    e.fight(st, map, hero.id, reach(actor.weapon.as_deref()), 0.3);
                } else if run.notice > 0.45 && hero.off(at) < 18.0 && st.clear(at, hero.at()) {
                    // "Is somebody there?"
                    e.stand(st, to_hero, Act::Move);
                } else if actor.round.is_empty() || awaited {
                    e.stand(st, actor.yaw, Act::Move);
                } else {
                    let to = actor.round[e.leg % actor.round.len()].at(map).unwrap_or(at);
                    if e.go(st, map, to, 1.2) {
                        e.pause += st.dt();
                    }
                    if e.pause > WATCH_SECONDS {
                        (e.leg, e.pause) = (e.leg + 1, 0.0);
                    }
                }
            }
            Does::Attacks => {
                let friend = match goal {
                    What::Protect { who, .. } => ids.get(who).copied().filter(|f| !st.is_dead(*f)),
                    _ => None,
                };
                // Whoever the player hurts, or who has nobody else to go for, turns on the player.
                e.alarmed |= st.is_hurt(e.entity);
                match friend.filter(|_| !(e.alarmed && hero.off(at) < 14.0)) {
                    Some(friend) => e.threaten(st, map, friend, reach(actor.weapon.as_deref()), 0.3, &mut story.blow_at),
                    None => e.fight(st, map, hero.id, reach(actor.weapon.as_deref()), 0.3),
                }
            }
            Does::Flees => {
                if let What::Chase { who, .. } = goal
                    && *who == e.id
                {
                    let legs = run.spots();
                    let to = legs[e.leg.min(legs.len() - 1)];
                    e.fleeing = true;
                    // A little slower than the player runs, and they look round when nobody is behind them.
                    let speed = if hero.off(at) > 45.0 { 2.6 } else { 3.9 };
                    if e.go(st, map, to, speed) && e.leg + 1 < legs.len() {
                        e.leg += 1;
                    }
                } else {
                    e.stand(st, to_hero, Act::HandsUp);
                }
            }
            Does::Hunts => e.fight(st, map, hero.id, reach(actor.weapon.as_deref()), 0.3),
            Does::Adrift => e.stand(st, to_hero, Act::Move),
        }
    }
    // As somebody new, for they were wet and sat in a boat.
    for (id, at) in landed {
        let Some(old) = troupe.list.iter().position(|e| e.job == Job::Story && !e.car && e.id == id) else { continue };
        st.commands.entity(troupe.list.remove(old).entity).try_despawn();
        let p = &run.mission.people[&id];
        let new = NewPerson { id: &id, role: Role::Story, seed: p.seed, at, height: None, yaw: p.yaw, weapon: None };
        troupe.person(Job::Story, new, st);
    }
    // A rival who fell too far behind comes back into the game from another street.
    for (driver, car) in lost {
        if let Some((at, yaw)) = arrival(map, st, hero) {
            let ids = [&driver, &car].map(|id| troupe.get(Job::Story, id).map(|e| e.entity));
            if let [Some(_), Some(car_entity)] = ids {
                let place = st.ground(at);
                st.teleport.write(Teleport { who: car_entity, at: place, yaw });
                if let Some(e) = troupe.get_mut(Job::Story, &car) {
                    e.forget_way();
                    e.driver = default();
                }
            }
        }
    }
}

/// How far over still water somebody who is adrift has their feet: inside what they float on, so that they sit on it.
const AFLOAT: f32 = 0.1;
/// They stand and wave until the player is so near, and call out from here on.
const WAVES: f32 = 22.0;
const CALLS: f32 = 110.0;
/// Nobody comes over to a boat that has gone on farther than this.
const REACH: f32 = 14.0;
/// Whoever has got this near without a swim steps aboard.
const BESIDE: f32 = 1.4;

enum Adrift {
    AtSea,
    /// Gone from the boat, and here from now on.
    Lands(Vec2),
    Ashore,
}

/// Somebody who floats about in the bay: they wave, come over into `seat` when the goal says so, ride along, and are ashore as soon
/// as the player has left the boat and does not look, or is nearly ashore too.
#[expect(clippy::too_many_arguments)]
fn adrift(
    e: &mut Extra,
    run: &Run,
    called: &mut usize,
    actor: &Actor,
    seat: Option<Entity>,
    st: &mut Stage,
    hero: &Hero,
    map: &Map,
) -> Adrift {
    let lands = actor.lands.as_ref().and_then(|p| p.at(map));
    let (Some(at), Some(lands)) = (st.at(e.entity), lands) else { return Adrift::AtSea };
    let off = hero.off(at);
    if matches!(&run.now().what, What::Talk { with, .. } if with.contains(&e.id)) {
        let left = hero.car.is_none() && (off > 6.0 && !st.sees(at) || off > 35.0);
        return match () {
            () if at.distance(lands) < 3.0 => Adrift::Ashore,
            () if left || hero.off(lands) < 30.0 => Adrift::Lands(lands),
            () => Adrift::AtSea,
        };
    }
    let mut call = |n: usize, st: &mut Stage| {
        if *called <= n
            && let Some((who, text)) = actor.calls.get(n).and_then(|l| l.split_once(": "))
        {
            *called = n + 1;
            st.speak(who, text);
        }
    };
    if run.comes_over(&e.id) {
        let boat = seat.and_then(|car| Some((car, st.pose(car)?)));
        if let Some((car, boat)) = boat
            && st.seat(e.entity).is_none()
            && boat.speed.abs() < SLOW
            && boat.at.distance(at) < REACH
        {
            call(1, st);
            // Off what they float on and into the water, over to the boat, and up into it: the water crate has them swim and climb.
            if let Ok((mut walk, mut act)) = st.limbs.get_mut(e.entity) {
                *walk = Walk { way: (boat.at - at).normalize_or_zero(), speed: 2.2, ..default() };
                act.set_if_neq(Act::Move);
            }
            let swims = st.height(e.entity) < sea::SEA - 0.5;
            if (swims || boat.at.distance(at) < BESIDE) && st.now() - e.asked > 0.5 {
                e.asked = st.now();
                st.get_in.write(GetIn { who: e.entity, car, seat: 1, force: false });
            }
        }
        return Adrift::AtSea;
    }
    if matches!(run.now().what, What::Take { .. }) && off < CALLS {
        call(0, st);
    }
    // The boat left without them: back to what they float on.
    let home = actor.at.as_ref().and_then(|p| p.at(map)).unwrap_or(at);
    if home.distance(at) > 1.2 {
        if let Ok((mut walk, mut act)) = st.limbs.get_mut(e.entity) {
            *walk = Walk { way: (home - at).normalize_or_zero(), speed: 2.2, ..default() };
            act.set_if_neq(Act::Move);
        }
        return Adrift::AtSea;
    }
    // Up on it again. It may also have come after them, or been away for a moment.
    if st.height(e.entity) < sea::SEA - 0.2 && st.now() - e.asked > 1.0 {
        e.asked = st.now();
        let up = Vec3::new(at.x, sea::SEA + AFLOAT, at.y);
        st.teleport.write(Teleport { who: e.entity, at: up, yaw: e.yaw });
    }
    if off > WAVES {
        // An arrow of rings over their head, to be seen from the beach.
        for (up, radius) in [(3.4, 0.5), (4.3, 1.1), (5.2, 1.7)] {
            st.ring_at(Vec3::new(at.x, sea::SEA + up, at.y), radius, GOAL);
        }
    }
    if let Ok((mut walk, mut act)) = st.limbs.get_mut(e.entity)
        && matches!(*act, Act::Move | Act::Talk | Act::Cower | Act::HandsUp | Act::Sit)
    {
        *walk = Walk { face: Some(heading(hero.at() - at)), ..default() };
        act.set_if_neq(if off > WAVES { Act::HandsUp } else { Act::Sit });
    }
    Adrift::AtSea
}

fn waits(e: &mut Extra, story: &Story, st: &mut Stage, map: &Map, hero: &Hero, ids: &BTreeMap<String, Entity>, talking: bool) {
    let run = &story.run;
    let Some(at) = st.at(e.entity) else { return };
    let off = hero.off(at);
    if let What::Follow { who, radius, swim, .. } = &run.now().what
        && *who == e.id
    {
        let to = run.spots()[0];
        if swim.is_some() {
            let t = run.swimming;
            let on = off <= radius + 5.0 && t.asks.is_none() && t.rocks <= 0.0 && at.distance(to) > 1.0;
            let way = if on { (to - at).normalize_or_zero() } else { Vec2::ZERO };
            let face = (!on).then(|| heading(hero.at() - at));
            if let Ok((mut walk, mut act)) = st.limbs.get_mut(e.entity) {
                *walk = Walk { way, speed: if on { 1.35 } else { 0.0 }, face, ..default() };
                act.set_if_neq(Act::Move);
            }
            return;
        }
        // They wait for the player before they are out of reach, and look back.
        if off > radius + 5.0 {
            e.stand(st, heading(hero.at() - at), Act::Move);
        } else {
            e.go(st, map, to, 1.35);
        }
        return;
    }
    if run.mission.people.get(&e.id).is_some_and(|p| p.aboard().is_some()) {
        return;
    }
    let followed = run.mission.goals[..run.goal].iter().any(|g| matches!(&g.what, What::Follow { who, .. } if *who == e.id));
    let rides = run.mission.people.get(&e.id).and_then(|p| p.rides.as_ref());
    let car = rides.and_then(|id| ids.get(id)).copied().filter(|c| followed && hero.wheel() == Some(*c));
    if let Some(car) = car {
        e.seat = Some((car, 1));
        return;
    }
    if st.seat(e.entity).is_some() {
        return;
    }
    e.seat = None;
    if let What::Protect { who, .. } = &run.now().what
        && *who == e.id
    {
        e.stand(st, e.yaw, Act::Cower);
    } else if off < 14.0 {
        e.stand(st, heading(hero.at() - at), if talking { Act::Talk } else { Act::Move });
    } else {
        e.stand(st, e.yaw, if talking { Act::Talk } else { Act::Move });
    }
}

/// Whether this person comes after the player now: in a `lead` goal, and after it as long as a goal needs them or has them talk.
fn follows(run: &Run, id: &String) -> bool {
    let led = |what: &What| matches!(what, What::Lead { who, .. } if who.contains(id));
    let now = run.now();
    let talks = matches!(&now.what, What::Talk { with, .. } if with.contains(id));
    led(&now.what) || ((talks || now.needs.contains(id)) && run.mission.goals[..run.goal].iter().any(|g| led(&g.what)))
}

/// Behind the player on their trail, and into a free seat of whatever they drive.
fn come_along(e: &mut Extra, story: &Story, st: &mut Stage, map: &Map, hero: &Hero) {
    let Some(at) = st.at(e.entity) else { return };
    let seat = st.seat(e.entity);
    if let Some(car) = hero.car {
        if seat.is_some_and(|s| s.car != car) {
            e.climb_out(st);
        } else if seat.is_none() {
            let mine = e.seat.filter(|s| s.0 == car).map(|s| s.1);
            let free = |v: &Vehicle| (1..4u8).find(|n| v.seats[usize::from(*n)].is_none());
            let taken = |n: u8| st.vehicles.get(car).is_ok_and(|v| v.seats[usize::from(n)].is_some());
            let seat = mine.filter(|n| !taken(*n)).or(st.vehicles.get(car).ok().and_then(free));
            e.seat = seat.map(|n| (car, n));
            // Core walks them to the door from near by.
            if hero.off(at) > 7.0 {
                e.go(st, map, hero.at(), FOLLOWS);
            }
        }
        return;
    }
    e.seat = None;
    if seat.is_some() {
        e.climb_out(st);
        return;
    }
    if hero.off(at) < 2.6 {
        e.stand(st, heading(hero.at() - at), Act::Move);
        return;
    }
    // As far as a body gets, and where it is too tight for that, as far as one sees.
    let next = onward(&story.trail, at, |p| st.leads(at, p) && st.no_step(at, p));
    let next = next.or_else(|| onward(&story.trail, at, |p| st.leads(at, p))).unwrap_or(hero.at());
    let speed = if hero.off(at) > 6.0 { FOLLOWS } else { 1.6 };
    e.go(st, map, next, speed);
}
const FOLLOWS: f32 = 4.4;

/// The newest place on the trail that can be seen from here: through a house nobody finds the way by the streets. Who is there already
/// goes for the first one after it that they do not stand at as well, for a doorpost may hide that one from the very place before the
/// door. Between two such places Bram counted as arrived at both and stood there until the player was gone.
pub(super) fn onward(trail: &[Vec2], at: Vec2, clear: impl Fn(Vec2) -> bool) -> Option<Vec2> {
    let seen = trail.iter().rposition(|p| clear(*p))?;
    let next = trail[seen..].iter().find(|p| p.distance(at) >= THERE);
    next.or(trail.last()).copied()
}
/// A little more than what counts as arrived in [`Extra::go`].
const THERE: f32 = 1.0;

/// The player and whoever is on their side.
fn friends(run: &Run, desk: &Desk, hero: &Hero) -> Vec<Entity> {
    let with =
        |e: &&Extra| run.mission.people.get(&e.id).is_some_and(|p| matches!(p.does, Does::Waits | Does::Adrift)) || follows(run, &e.id);
    desk.troupe.of(Job::Story).filter(with).map(|e| e.entity).chain([hero.id]).collect()
}

/// Shots or an explosion of [`friends`] near by, a gun that points at them, or a wound.
fn alarmed(e: &Extra, st: &Stage, hero: &Hero, heard: &Heard) -> bool {
    let Some(at) = st.at(e.entity) else { return false };
    let shot = heard
        .shots
        .iter()
        .any(|(_, from, to, loud)| from.distance(at) < *loud || to.distance(at) < 20.0 || crate::drive::near(at, *from, *to) < 6.0);
    // Far off it is only a bang in the city.
    let blast = heard.blasts.iter().any(|(_, place, reach)| place.distance(at) < reach * 0.5);
    let way = Vec2::new(st.view.forward.x, st.view.forward.z).normalize_or_zero();
    let aimed = st.held.threatens() && hero.off(at) < 35.0 && way.dot((at - hero.at()).normalize_or_zero()) > 0.985;
    shot || blast || st.is_hurt(e.entity) || (aimed && st.clear(hero.at(), at))
}

/// From how far a weapon is used.
fn reach(weapon: Option<&str>) -> f32 {
    match weapon {
        None => 1.5,
        Some(id) if Hands::of(id) == Hands::Melee => 1.5,
        Some("shotgun" | "sawnoff") => 12.0,
        _ => 22.0,
    }
}

/// The goal line, the map and the rings.
fn show(story: &mut Story, st: &mut Stage, sight: &Sight) {
    let run = &story.run;
    let mission = &run.mission;
    let goal = run.now();
    // Out of the car the goal needs, the way back to it is the goal.
    let car = match &goal.what {
        What::Go { car, .. } | What::Deliver { car, .. } | What::Collect { car, .. } => {
            car.as_ref().filter(|c| sight.driving.as_ref() != Some(*c))
        }
        What::Take { who: Some(who), .. } => mission.people[who].rides.as_ref().filter(|c| sight.driving.as_ref() != Some(*c)),
        _ => None,
    };
    let text = match (&run.warning, car) {
        (Some(warning), _) => warning.clone(),
        (None, Some(car)) => format!("Get back into {}.", mission.cars[car].name),
        (None, None) => run.hold(sight).unwrap_or(&goal.text).clone(),
    };
    *st.goal = Goal { text, seconds_left: run.seconds_left(), count: run.count() };
    st.noticed.0 = run.notice;
    let warned = run.warning.is_some();
    if warned && !story.warned {
        st.play("notice");
    }
    if let What::Escape { from, radius, .. } = &goal.what
        && let Some(rival) = sight.people.get(from).filter(|p| !p.dead)
    {
        let off = rival.at.distance(sight.at);
        if off < *radius {
            st.goal.text = format!("{} is on you - {off:.0} m", capital(&mission.people[from].name));
        }
    }
    if goal.fire
        && let What::Take { radius, .. } = &goal.what
    {
        burn(story, st, sight, *radius);
    }
    let radius = match &goal.what {
        What::Go { radius, .. } | What::Deliver { radius, .. } if goal.level.is_some_and(|l| l[0] > 0.0) => *radius,
        What::Go { radius, .. } | What::Deliver { radius, .. } | What::Lead { radius, .. } => radius.min(5.0),
        What::Collect { radius, .. } | What::Take { radius, .. } => *radius,
        _ => 3.0,
    };
    let marks = if goal.unmarked { Vec::new() } else { run.marks(sight) };
    for (n, mark) in marks.into_iter().enumerate() {
        match mark {
            Mark::Place(at) => {
                st.blip(format!("goal{n}"), at, BlipIcon::Goal, true);
                match goal.level {
                    // Not over the sea bed, and in the air where it can be flown through.
                    Some([low, high]) if high < 0.0 => st.ring_at(Vec3::new(at.x, sea::bottom(at).max(low), at.y), radius, GOAL),
                    // On an upper floor it lies at the player's feet.
                    Some([low, high]) if low > 0.0 => {
                        let y = if !sight.flying && (low..=high).contains(&sight.height) { sight.height } else { low };
                        st.ring_at(Vec3::new(at.x, y, at.y), radius, GOAL);
                    }
                    _ if !matches!(goal.what, What::Look { .. }) => st.ring(at, radius, GOAL),
                    _ => {}
                }
            }
            Mark::Car(at) => st.blip(format!("goal{n}"), at, BlipIcon::Car, true),
            Mark::Friend(at) => st.blip(format!("goal{n}"), at, BlipIcon::Goal, true),
            Mark::Enemy(at) => st.blip(format!("goal{n}"), at, BlipIcon::Enemy, true),
        }
    }
    story.warned = warned;
}

/// Paper burns in a pot beside the place.
fn burn(story: &Story, st: &mut Stage, sight: &Sight, radius: f32) {
    let at = story.run.spots()[0];
    let beat = |t: f64| (t * 7.0).floor();
    if sight.at.distance(at) > radius || beat(st.now()) == beat(st.now() - f64::from(st.dt())) {
        return;
    }
    let pot = Vec3::new(at.x + POT.x, sight.height + POT.y, at.y + POT.z);
    st.effect.write(Effect { kind: Fx::Flame, at: pot, way: Vec3::Y, size: 0.5 });
    st.effect.write(Effect { kind: Fx::Smoke, at: pot + Vec3::Y * 0.6, way: Vec3::Y, size: 0.8 });
}
/// The flower pot on the roof of Sawgrass Tower, seen from its mark.
const POT: Vec3 = Vec3::new(-1.4, 1.3, 0.0);

/// The name and state for the phone.
pub fn running(desk: &Desk) -> Option<phone::Running> {
    let story = desk.story.as_ref()?;
    let name = story.run.mission.name.clone();
    Some(match &story.run.state {
        State::Failed(why) => phone::Running::Failed(name, why.clone()),
        _ => phone::Running::Playing(name),
    })
}
