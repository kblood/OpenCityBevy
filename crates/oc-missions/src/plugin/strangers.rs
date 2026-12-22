//! Strangers with a side story: they stand in the street, call out when the player comes near, and never ring.
//!
//! At most one of them is in the city at a time, and who that is is looked up twice a second.

use super::{
    Desk,
    cast::{Job, NewPerson},
    stage::{Hero, Stage},
};
use crate::{map::heading, mission::Mission, run::line_seconds, wants::RadioNews};
use oc_contract::*;
use std::collections::BTreeSet;

const LOOK: f32 = 0.5;
/// They come when the player is within the first, and go beyond the second.
const COMES: f32 = 90.0;
const GOES: f32 = 125.0;
/// Farther off than this somebody may appear in plain sight.
const UNNOTICED: f32 = 60.0;
/// From how far they call out to a walker, and to a driver.
const CALLS: f32 = 14.0;
const CALLS_CAR: f32 = 24.0;
/// Whoever drives by faster hears nothing of it.
const TOO_FAST: f32 = 13.0;
/// The first word about them on the radio, and the time to the next.
const FIRST_NEWS: f32 = 40.0;
const NEWS: f32 = 150.0;

#[derive(Default)]
pub struct Street {
    since: f32,
    /// The mission of whoever stands there, and their name in its file.
    here: Option<(String, String)>,
    /// Who called out already, and of whom the radio spoke. Once each until a save is loaded.
    pub(super) hailed: BTreeSet<String>,
    aired: BTreeSet<String>,
    /// Since the last word on the radio, or since the start.
    silent: f32,
    talks_until: f64,
    /// Whoever came to harm there. The mission is not offered until the player has been away.
    fallen: Option<String>,
}

pub fn think(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    if desk.story.is_some() || desk.work.is_some() || desk.replay.is_some() {
        step_aside(desk, st);
        return;
    }
    desk.street.silent += st.dt();
    desk.street.since += st.dt();
    if desk.street.since >= LOOK {
        desk.street.since = 0.0;
        come_and_go(desk, st, hero);
        air(desk, st);
    }
    stand(desk, st, hero);
}

/// Everything of it is forgotten; the troupe is cleared by the caller.
pub fn reset(desk: &mut Desk) {
    if let Some(id) = std::mem::take(&mut desk.street).fallen {
        desk.shut.remove(&id);
    }
}

/// A mission or a job has begun: whoever gives it takes part in it, anybody else goes.
fn step_aside(desk: &mut Desk, st: &mut Stage) {
    let Some((mission, who)) = desk.street.here.take() else { return };
    if desk.story.as_ref().is_some_and(|s| s.playing() && s.run.mission.id == mission) {
        // Before its first goal looks for them, so that they are not made twice.
        if let Some(e) = desk.troupe.get_mut(Job::Street, &who) {
            e.job = Job::Story;
        }
    } else {
        desk.troupe.dismiss(Job::Street, st.now());
    }
}

fn come_and_go(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    let Desk { map, missions, done, shut, troupe, street, .. } = desk;
    // Those who wait, and how far off the player is.
    let off = |id: &String| missions.get(id).and_then(|m| m.start.at(map)).map_or(f32::INFINITY, |at| hero.off(at));
    if let Some(id) = street.fallen.take_if(|id| off(id) > GOES) {
        shut.remove(&id);
    }
    if let Some((id, who)) = &street.here {
        let waits = missions.get(id).is_some_and(|m| m.open(done)) && !shut.contains(id);
        if waits && off(id) < GOES && troupe.get(Job::Street, who).is_some() {
            return;
        }
        troupe.dismiss(Job::Street, st.now());
        street.here = None;
    }
    let waiting = missions.values().filter(|m| m.in_the_street() && m.open(done) && !shut.contains(&m.id));
    let near = waiting.map(|m| (off(&m.id), m)).filter(|(off, _)| *off < COMES).min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, mission)) = near else { return };
    let Some(who) = mission.side.as_ref().and_then(|s| s.who.as_ref()) else { return };
    let actor = &mission.people[who];
    let Some(at) = actor.at.as_ref().and_then(|p| p.at(map)) else { return };
    // Not while the same person still walks away from an earlier try.
    let still_there = troupe.list.iter().any(|e| !e.car && e.id == *who);
    if still_there || (hero.off(at) < UNNOTICED && st.sees(at)) {
        return;
    }
    let new = NewPerson { id: who, role: Role::Story, seed: actor.seed, at, height: None, yaw: actor.yaw, weapon: None };
    troupe.person(Job::Street, new, st);
    street.here = Some((mission.id.clone(), who.clone()));
}

/// They look at the player, call out once, and may come to harm like anybody.
fn stand(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    let Desk { missions, shut, troupe, street, phone, .. } = desk;
    let Some((id, who)) = &street.here else { return };
    let Some(e) = troupe.get_mut(Job::Street, who).filter(|e| e.there) else { return };
    let Some(at) = st.at(e.entity) else { return };
    if st.is_dead(e.entity) {
        shut.insert(id.clone());
        street.fallen = Some(id.clone());
        troupe.dismiss(Job::Street, st.now());
        street.here = None;
        return;
    }
    let off = hero.off(at);
    let reach = if hero.car.is_some() { CALLS_CAR } else { CALLS };
    if off < reach
        && hero.pose.speed.abs() < TOO_FAST
        && !hero.dead
        && st.wanted.stars == 0
        && phone.call.is_none()
        && !street.hailed.contains(id)
    {
        street.hailed.insert(id.clone());
        street.talks_until = st.now();
        for line in missions.get(id).and_then(|m| m.side.as_ref()).into_iter().flat_map(|s| &s.hails) {
            if let Some((name, text)) = line.split_once(": ") {
                st.speak(name, text);
                street.talks_until += f64::from(line_seconds(text));
            }
        }
    }
    let act = if st.now() < street.talks_until { Act::Talk } else { Act::Move };
    let yaw = if off < reach { heading(hero.at() - at) } else { e.yaw };
    e.stand(st, yaw, act);
}

/// One word on the radio about somebody who waits.
fn air(desk: &mut Desk, st: &mut Stage) {
    let Desk { missions, done, shut, street, .. } = desk;
    let pause = if street.aired.is_empty() { FIRST_NEWS } else { NEWS };
    if street.silent < pause {
        return;
    }
    let unheard = |m: &&Mission| m.in_the_street() && m.open(done) && !shut.contains(&m.id) && !street.aired.contains(&m.id);
    let Some(mission) = missions.values().find(unheard) else { return };
    street.silent = 0.0;
    street.aired.insert(mission.id.clone());
    for (station, text) in mission.side.as_ref().into_iter().flat_map(|s| &s.radio) {
        st.news.write(RadioNews { station: station.clone(), text: text.clone() });
    }
}
