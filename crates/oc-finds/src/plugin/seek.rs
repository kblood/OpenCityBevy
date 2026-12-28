//! The crickets, and Odile who made them.

use super::*;
use crate::{
    crickets::{self, CRICKETS, ODILE, ODILE_AT, REWARDS, STORY},
    ramps::RAMPS,
    trials::{COURSES, Medal},
    wants::CRICKETS as DRAWN,
    yard,
};

/// Metres from which a cricket is drawn, and from which it is heard.
const SEEN: f32 = 90.0;
const HEARD: f32 = 35.0;
/// How far the hand reaches: from the feet, and from a swimmer's chest.
const REACH: f32 = 1.7;
const DIVER: f32 = 1.9;
/// Odile and the car come nearer than the first and go farther than the second.
const NEAR: f32 = 220.0;
const FAR: f32 = 300.0;
/// Nobody walks, drives or flies so far between two looks: the player was set down there, after loading or in hospital.
const LEAP: f32 = 80.0;
/// A ramp is on the map from here on, until it has been jumped.
const RAMP_SEEN: f32 = 500.0;
/// As a woman of seventy-five with grey hair in a bun and a coat.
const ODILE_SEED: u32 = 1564;

/// Under the marks and prompts of missions and shops.
const ON_FOOT: u8 = 13;
/// Over what the boats and the sea floor offer.
const SWIMMING: u8 = 25;

fn mark(blips: &mut Blips, kind: &str, was: &mut u64, now: u64, icon: BlipIcon, at: impl Fn(usize) -> Vec3) {
    let mut changed = std::mem::replace(was, now) ^ now;
    while changed != 0 {
        let k = changed.trailing_zeros() as usize;
        changed &= changed - 1;
        let key = format!("finds.{kind}{k}");
        if crickets::has(now, k) {
            blips.0.insert(key, Blip { at: at(k), icon, far: false });
        } else {
            blips.0.remove(&key);
        }
    }
}

/// Twice a second: what is near, what the map shows, and whether Odile and her car are there.
pub(crate) fn look_round(
    (mut now, book, mut scene, mut blips): (ResMut<Now>, Res<Book>, ResMut<Scene>, ResMut<Blips>),
    mine: Mine,
    bodies: Query<&Body>,
    mut commands: Commands,
    (mut person, mut car): (MessageWriter<MakePerson>, MessageWriter<MakeCar>),
) {
    now.look -= mine.clock.dt;
    if now.look > 0.0 {
        return;
    }
    let Some(me) = mine.at() else { return };
    now.look = 0.5;
    let first = now.marks[3] == 0 || now.was.distance(me) > LEAP;
    now.was = me;

    let mut near: Vec<(f32, usize)> = Vec::with_capacity(crickets::COUNT);
    near.extend((0..crickets::COUNT).filter(|k| !book.has(*k)).map(|k| (CRICKETS[k].at.distance(me), k)).filter(|n| n.0 < SEEN));
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let near = near.into_iter().take(DRAWN).map(|n| n.1);
    if !near.clone().eq(scene.crickets.iter().copied()) {
        scene.crickets = near.collect();
    }

    let bits = |n: usize, shown: &dyn Fn(usize) -> bool| (0..n).filter(|k| shown(*k)).fold(0u64, |all, k| all | 1 << k);
    let gap = |p: Vec3| crate::flat(p).distance(crate::flat(me));
    let foot = |k: usize| {
        let p = RAMPS[k].place(-RAMPS[k].length(), 0.0);
        Vec3::new(p.x, RAMPS[k].base, p.y)
    };
    let found = bits(crickets::COUNT, &|k| crickets::on_map(book.found, k, me));
    let ramps = bits(RAMPS.len(), &|k| !book.jumps.contains_key(&(k as u8)) && gap(foot(k)) < RAMP_SEEN);
    let trials = bits(COURSES.len(), &|k| book.medal(k) != Some(Medal::Gold));
    let now = &mut *now;
    mark(&mut blips, "cricket", &mut now.marks[0], found, BlipIcon::Find, |k| CRICKETS[k].at);
    mark(&mut blips, "ramp", &mut now.marks[1], ramps, BlipIcon::Sport, foot);
    mark(&mut blips, "trial", &mut now.marks[2], trials, BlipIcon::Sport, |k| COURSES[k].start());
    mark(&mut blips, "yard", &mut now.marks[4], 1, BlipIcon::Sport, |_| yard::place(yard::STARTS[0]));
    mark(&mut blips, "odile", &mut now.marks[3], 1, BlipIcon::Find, |_| ODILE_AT.0);

    // They come and go where nobody sees it.
    let mut keep = |what: &mut Option<Entity>, home: Vec3, wanted: bool| {
        if what.is_some_and(|e| commands.get_entity(e).is_err()) {
            *what = None;
        }
        match *what {
            Some(e) if gap(home) > FAR && bodies.get(e).map_or(true, |b| gap(b.at) > NEAR) || !wanted => {
                if let Some(e) = what.take() {
                    commands.entity(e).try_despawn();
                }
                None
            }
            None if wanted && gap(home) < NEAR && (first || gap(home) > 40.0) => {
                *what = Some(commands.spawn_empty().id());
                *what
            }
            _ => None,
        }
    };
    let (at, yaw) = ODILE_AT;
    if let Some(entity) = keep(&mut now.odile, at, true) {
        person.write(MakePerson { entity, owner: US, role: Role::Story, seed: ODILE_SEED, at, yaw });
    }
    let (at, yaw) = crickets::CAR_AT;
    if let Some(entity) = keep(&mut now.car, at, book.count() == crickets::COUNT as u32 && !book.car) {
        let (model, paint) = (crickets::CAR.into(), crickets::CAR_PAINT);
        car.write(MakeCar { entity, owner: US, model, paint, keeper: Keeper::Player, at, yaw, motion: Motion::Still });
    }
}

/// The nearest cricket chirps, and the player takes it.
pub(crate) fn hands(mut now: ResMut<Now>, mut book: ResMut<Book>, mut scene: ResMut<Scene>, mut mine: Mine, mut tell: Tell) {
    now.chirp -= mine.clock.dt;
    let Some(&k) = scene.crickets.first() else { return };
    let Ok((_, body, seated)) = mine.me.single() else { return };
    let (at, seated) = (body.at, seated.is_some());
    let cricket = &CRICKETS[k];
    if now.chirp <= 0.0 {
        if cricket.at.distance(at) < HEARD {
            // Never quite in time: it is only a tin one.
            now.chirps = now.chirps.wrapping_add(1);
            now.chirp = 2.4 + (now.chirps * 7 % 10) as f32 * 0.17;
            let pitch = 0.96 + (k % 5) as f32 * 0.02;
            tell.sound.write(PlaySound { name: "tin_cricket".into(), at: Some(cricket.at + Vec3::Y * 0.1), volume: 1.0, pitch });
        } else {
            now.chirp = 0.5;
        }
    }
    let swims = mine.facts.swims;
    let (from, reach) = if swims { (at + Vec3::Y * 1.2, DIVER) } else { (at, REACH) };
    // The list is as old as the last look.
    let near = |k: &usize| CRICKETS[*k].at.distance(from) < reach;
    let Some(k) = scene.crickets.iter().copied().find(near).filter(|k| !seated && !book.has(*k)) else { return };
    if !mine.takes(if swims { SWIMMING } else { ON_FOOT }, "E  TAKE THE TIN CRICKET") {
        return;
    }
    let reward = book.take(k);
    scene.crickets.retain(|c| *c != k);
    tell.sound.write(PlaySound { name: "treasure".into(), at: None, volume: 0.7, pitch: 1.0 });
    let count = book.count();
    tell.note(format!("TIN CRICKET {count} OF {}", crickets::COUNT), true);
    tell.line("On its belly", CRICKETS[k].line);
    if count == 1 && !book.met {
        tell.note("SOMEBODY MADE IT: ASK ODILE TANSY ON THE QUAY", false);
    }
    if let Some(r) = reward {
        tell.note(r.text, true);
        tell.pay(r.pays, "Lantern Row");
    }
}

/// Talking with Odile at her cart.
pub(crate) fn odile(
    mut now: ResMut<Now>,
    mut book: ResMut<Book>,
    mut mine: Mine,
    mut her: Query<(&Body, &mut Act, &mut Walk), (Without<Player>, Without<Dead>)>,
    mut tell: Tell,
) {
    let Some(entity) = now.odile else { return };
    let (Some(me), Ok((body, mut act, mut walk))) = (mine.at(), her.get_mut(entity)) else { return };
    let gap = body.at.distance(me);
    if gap > 12.0 {
        return;
    }
    let talks = mine.clock.seconds < now.talks;
    // Only what is hers to say: somebody who falls or cowers does not chat.
    if matches!(*act, Act::Move | Act::Talk) {
        act.set_if_neq(if talks { Act::Talk } else { Act::Move });
    }
    let to = me - body.at;
    let face = Some(if gap < 5.0 { to.x.atan2(to.z) } else { ODILE_AT.1 });
    if walk.face != face {
        walk.face = face;
    }
    let alone = mine.me.single().is_ok_and(|m| m.2.is_none());
    if gap > 2.4 || talks || !alone || !mine.takes(ON_FOOT, "E  TALK TO ODILE TANSY") {
        return;
    }
    let lines: Vec<String> = if !std::mem::replace(&mut book.met, true) {
        STORY.iter().map(|l| (*l).into()).collect()
    } else {
        let count = book.count();
        let next = REWARDS.iter().find(|r| r.at > count);
        match next {
            None if book.car => vec!["All forty. Hear that? The whole Row is home.".into()],
            None => vec!["All forty. The whole Row is home. The car over there is yours now.".into()],
            Some(r) => {
                let so_far = match count {
                    0 => format!("None yet? {} doors to wake. Start with the nearest:", crickets::COUNT),
                    n => format!("{n} of forty. {} more and I have something for you.", r.at - n),
                };
                [so_far].into_iter().chain(crickets::hint(book.found, me)).collect()
            }
        }
    };
    now.talks = mine.clock.seconds + lines.iter().map(|l| 1.6 + l.len() as f64 * 0.055).sum::<f64>();
    for l in lines {
        tell.line(ODILE, l);
    }
}
