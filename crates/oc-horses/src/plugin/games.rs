//! The race, the course and the trail in the game: who rides, what is said and what is paid.

use super::*;
use crate::{
    course::{self, COURSE_ENTRY, FAULT, FIELD, LAPS, PRIZES, PURSE, RACE_ENTRY, Race, Stage, Told, grid, paid, place, prize, time},
    places::{FENCES, LAP, LOOKOUT, TRACK_HALF, on_track, track_at},
};

/// Out of the saddle for so long, and it is over.
const REMOUNT: f32 = 20.0;
/// Rivals that are not at the line after so long are put there.
const LATE: f32 = 16.0;

pub(super) fn begin(stable: &mut Stable, event: Event, out: &mut Out) {
    stable.stop();
    let line = match &event {
        Event::Race(_) => "TO THE START LINE. THE OTHERS ARE ON THEIR WAY.",
        Event::Course(_) => "OVER THE WHITE LINE, THEN ONE TO EIGHT IN ORDER",
        Event::Trail(_) => "FOLLOW THE POSTS OF LIGHT. NO HURRY. THE VIEW WAITS.",
        Event::None => return,
    };
    if matches!(event, Event::Course(_)) {
        // Everything on its cups, but nothing under a horse: see `moves::bulk`.
        stable.rails.iter_mut().for_each(|r| *r = r.min(0.5));
    }
    out.tell(line, true);
    out.click("menu-yes");
    if matches!(event, Event::Race(_)) {
        stable.over = None;
    }
    stable.event = event;
}

/// Where the player has to go next.
pub(super) fn mark(stable: &Stable) -> Option<Vec3> {
    match &stable.event {
        Event::None => None,
        Event::Race(r) => Some(lift(r.mark(), 0.0)),
        Event::Course(c) => Some(lift(c.mark(), 0.0)),
        Event::Trail(t) => course::stops().get(t.next).copied(),
    }
}

pub(super) fn games(
    clock: Res<Clock>,
    mut stable: ResMut<Stable>,
    me: Me,
    mut started: MessageReader<MissionStarted>,
    mut setback: MessageReader<Setback>,
    mut mounts: Mounts,
    mut commands: Commands,
    mut make: MessageWriter<MakePerson>,
    mut out: Out,
    mut told: Local<Vec<Told>>,
) {
    let stable = &mut *stable;
    let busy = started.read().count() + setback.read().count() > 0;
    stable.lasted += clock.dt;
    if matches!(stable.event, Event::None) {
        after_race(stable, &me, &mut mounts, &mut commands);
        return;
    }
    let player = me.single().ok();
    if busy || player.is_none() {
        stable.call_off(&mut out);
        return;
    }
    let Some((_, body, seated, _)) = player else { return };
    let horse = seated.and_then(|s| mounts.get(s.car).ok()).map(|m| m.1.horse);
    let dt = clock.dt;
    if horse.is_none() {
        if stable.afoot == 0.0 {
            out.tell("BACK INTO THE SADDLE, THE CLOCK RUNS", false);
        }
        stable.afoot += dt;
        if stable.afoot > REMOUNT {
            out.tell("IT WENT ON WITHOUT YOU", false);
            stable.call_off(&mut out);
            return;
        }
    } else {
        stable.afoot = 0.0;
    }
    let at = horse.map_or(body.at, |h| h.at);

    told.clear();
    if matches!(stable.event, Event::Race(_)) {
        rivals(stable, &mut mounts, &mut commands, &mut make);
    }
    match &mut stable.event {
        Event::None => {}
        Event::Race(race) => {
            // Only the horse gets on: on foot and in a car the player stays where they left the saddle.
            let me = if horse.is_some() { flat(at) } else { on_track(race.field[0].gone, 0.0).0 };
            let mut all = [me; FIELD];
            let mut ready = horse.is_some();
            for (i, spot) in all.iter_mut().enumerate().skip(1) {
                let m = stable.slots[RIDERS + i - 1].and_then(|e| mounts.get_mut(e).ok());
                let Some((_, mut m, vehicle, ..)) = m else {
                    // Until it is there it stands where it began.
                    *spot = race.rest(i);
                    ready = false;
                    continue;
                };
                let (to, yaw) = grid(i);
                let there = flat(m.horse.at).distance(to) < 0.9 && m.horse.speed.abs() < 0.3;
                if let Stage::Gathers(t) = race.stage
                    && t > LATE
                    && !there
                {
                    m.horse = Horse { breath: 1.0, ..Horse::new(m.looks.build, lift(to, 0.0), yaw) };
                }
                ready &= there && vehicle.seats[0].is_some();
                *spot = flat(m.horse.at);
            }
            race.step(all, ready, dt, &mut told);
        }
        // On foot nobody jumps a course.
        Event::Course(c) => {
            if horse.is_some() {
                c.step(flat(at), dt, &mut told);
            }
        }
        Event::Trail(t) => {
            if horse.is_some() {
                t.step(at, &course::stops(), dt, &mut told);
            }
        }
    }
    for t in told.drain(..) {
        answer(t, stable, at, clock.day, &mut out);
    }
}

fn answer(told: Told, stable: &mut Stable, at: Vec3, day: u32, out: &mut Out) {
    let better = |old: Option<f32>, new: f32| old.is_none_or(|o| new < o);
    match told {
        Told::Big(text) => {
            out.big(text);
            out.click("menu-move");
        }
        Told::Line(text) => out.tell(text, true),
        Told::Bell => out.sound("chime", Some(at + Vec3::Y * 2.0), 1.0, 1.5),
        Told::Raced(n, t) => {
            let again = stable.book.race_day == Some(day);
            let purse = PURSE.get(n - 1).map_or(0, |p| paid(*p, again, RACE_ENTRY));
            let best = better(stable.book.race, t);
            if best {
                stable.book.race = Some(t);
            }
            stable.book.won += (n == 1) as u32;
            if purse > 0 {
                stable.book.race_day = Some(day);
                out.pay.write(Pay { amount: purse, why: format!("{} IN THE RACE", place(n)) });
            }
            out.big(if n == 1 { "YOU WON".to_string() } else { format!("{} OF {FIELD}", place(n)) });
            out.tell(format!("{} FOR {} LAPS{}", time(t), LAPS as u32, if best { ", YOUR BEST" } else { "" }), false);
            if n == FIELD {
                out.say(KEEPER, "Somebody has to be last. You did it very well.");
            }
            stable.stop();
        }
        Told::Jumped(t, faults) => {
            let again = stable.book.course_day == Some(day);
            let best = better(stable.book.course, t);
            if best {
                stable.book.course = Some(t);
            }
            out.big(if faults == 0 { "A CLEAR ROUND".to_string() } else { format!("{faults} DOWN") });
            let added = if faults > 0 { format!(" WITH {} S FOR RAILS", (faults as f32 * FAULT) as u32) } else { String::new() };
            out.tell(format!("{}{added}{}", time(t), if best { ", YOUR BEST" } else { "" }), false);
            match prize(t) {
                Some((i, purse)) => {
                    stable.book.course_day = Some(day);
                    out.pay.write(Pay {
                        amount: paid(purse, again, COURSE_ENTRY),
                        why: ["GOLD ROSETTE", "SILVER ROSETTE", "BRONZE ROSETTE"][i].into(),
                    });
                }
                None => out.tell(format!("A ROSETTE TAKES {}", time(PRIZES[2].0)), false),
            }
            stable.stop();
        }
        Told::Lookout => {
            out.big("THE VIEW");
            out.tell("THE WHOLE CITY, AND NOT ONE OF THEM CAN RING YOU UP HERE", false);
        }
        Told::Trailed => {
            out.big("ONCE ROUND");
            out.tell("THE HORSE KNEW THE WAY. DO NOT TELL ANYBODY.", false);
            stable.stop();
        }
        Told::Stopped(why) => {
            out.tell(why, false);
            stable.call_off(out);
        }
    }
}
const KEEPER: &str = office::KEEPER_NAME;

/// Brings the three others: the horses with their riders come up the straight behind the line. Who lost their rider gets another as
/// long as nobody has started, and goes out of the way after that.
fn rivals(stable: &mut Stable, mounts: &mut Mounts, commands: &mut Commands, make: &mut MessageWriter<MakePerson>) {
    let gathers = matches!(&stable.event, Event::Race(r) if matches!(r.stage, Stage::Gathers(_)));
    for i in 1..FIELD {
        let slot = RIDERS + i - 1;
        let (p, yaw) = on_track(LAP - 36.0 - 8.0 * i as f32, -3.9 + 2.6 * i as f32);
        let from = (lift(p, 0.0), yaw, Task::Waits);
        match stable.slots[slot] {
            None => {
                stable.spawn(slot, from, commands);
                stable.man(slot, from.0, yaw, commands, make);
            }
            Some(e) => {
                // In the first frame there is no horse yet.
                let Ok((_, mut m, vehicle, ..)) = mounts.get_mut(e) else { continue };
                // Somebody else has taken it: then there are only two.
                let taken = vehicle.seats[0].is_some() && vehicle.seats[0] != stable.riders[slot - RIDERS];
                if taken {
                    continue;
                }
                if m.rival != Some(i) {
                    m.rival = Some(i);
                    commands.entity(e).try_remove::<Guide>();
                    if flat(m.horse.at).distance(p) > 1.0 {
                        m.horse = Horse::new(m.looks.build, from.0, yaw);
                        m.mind.set(Task::Waits);
                    }
                }
                let lone = vehicle.seats[0].is_none() && stable.riders[slot - RIDERS].is_none() && !m.horse.wild();
                let at = m.horse.at;
                if lone && gathers {
                    stable.man(slot, at, m.horse.yaw, commands, make);
                } else if lone && m.mind.task == Task::Waits {
                    let (along, out) = track_at(flat(at));
                    if out < TRACK_HALF - 1.6 {
                        let (aside, yaw) = on_track(along + 9.0, TRACK_HALF - 0.8);
                        m.mind.send(vec![aside], yaw, false);
                    }
                }
            }
        }
    }
}

/// When nobody looks the riders are back on the trail.
fn after_race(stable: &mut Stable, me: &Me, mounts: &mut Mounts, commands: &mut Commands) {
    if stable.over.is_none() {
        return;
    }
    let me = me.single().ok().map(|p| p.1.at);
    let mut left = false;
    for slot in RIDERS..HORSES {
        let Some((e, mut m, ..)) = stable.slots[slot].and_then(|e| mounts.get_mut(e).ok()) else { continue };
        if m.rival.is_none() {
            continue;
        }
        if me.is_some_and(|p| p.distance(m.horse.at) < 130.0) {
            left = true;
            continue;
        }
        m.rival = None;
        let along = (slot - RIDERS) as f32 * trail_length() / 3.0 + 200.0;
        let (at, yaw, _) = on_trail(along);
        m.horse = Horse::new(m.looks.build, lift(at, 0.0), yaw);
        commands.entity(e).try_insert(trail_guide(at));
    }
    if !left {
        stable.over = None;
    }
}

/// The two posts of light at the next mark, and how far apart.
pub(super) fn gate(stable: &Stable) -> Option<([Vec2; 2], f32)> {
    let at = mark(stable)?;
    let (way, half) = match &stable.event {
        Event::Course(c) if c.started => (FENCES[c.next.min(FENCES.len() - 1)].yaw, 3.3),
        Event::Course(_) => (-std::f32::consts::FRAC_PI_2, 3.2),
        Event::Race(_) => (crate::places::track_at(flat(at)).0, 0.0),
        _ if at == LOOKOUT => (std::f32::consts::FRAC_PI_2, 2.2),
        _ => (0.0, 2.6),
    };
    if let Event::Race(_) = &stable.event {
        // Across the track.
        let (_, yaw) = on_track(way, 0.0);
        return Some((course::posts(flat(at), yaw, 5.8), at.y));
    }
    Some((course::posts(flat(at), way, half), at.y))
}

impl Race {
    /// Where a rival is while it has no horse yet.
    fn rest(&self, i: usize) -> Vec2 {
        grid(i).0
    }
}
