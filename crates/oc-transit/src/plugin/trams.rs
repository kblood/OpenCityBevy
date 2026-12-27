//! The Hangline: its clock, the platforms, and the player in a car.

use super::*;
use crate::{
    minutes,
    tram::{self, CAR, CAR_MIDDLE, FARE, STATIONS, Station, TRACK},
    wants::Hangs,
};
use oc_contract::{Action, Motion, Wallet, Wanted};

/// Cars at least this far away may skip ahead unseen.
const AWAY: f32 = 160.0;

/// Where a passenger's feet are.
fn stand(car: usize, clock: f32) -> Vec3 {
    Vec3::new(tram::car(car, clock).x + 0.6, CAR_MIDDLE - CAR.y / 2.0 + 0.14, tram::side(car) * TRACK)
}
/// Seconds until this car stands at a station, whichever way it goes from there.
fn comes(car: usize, clock: f32, station: usize) -> f32 {
    tram::wait(car, clock, station, true).min(tram::wait(car, clock, station, false))
}

/// Lets the cars run, and the player get on, wait, skip ahead and get off.
pub(super) fn tickets(
    (clock, pressed, wallet, wanted): (Res<Clock>, Res<Pressed>, Res<Wallet>, Res<Wanted>),
    mut office: ResMut<Office>,
    mut hang: ResMut<Hangline>,
    mut prompt: Offers,
    mut commands: Commands,
    mut motions: Query<&mut Motion, With<Player>>,
    mut out: Out,
) {
    if !hang.open {
        return;
    }
    hang.clock = (hang.clock + clock.dt) % tram::period();
    let Some(me) = office.me else { return };
    let tap = me.free && pressed.now(Action::Interact);
    if let Some(car) = office.hangs {
        let now = tram::car(car, hang.clock);
        if let Some((station, left)) = now.at {
            let s = &STATIONS[station];
            let text = format!("{} · E  GET OFF · NEXT {}", s.name.to_uppercase(), STATIONS[now.next].name.to_uppercase());
            if me.free && press(&mut prompt, 21, text, tap) {
                office.hangs = None;
                commands.entity(me.who).try_remove::<Hangs>();
                if let Ok(mut motion) = motions.get_mut(me.who) {
                    motion.set_if_neq(Motion::Free);
                }
                out.teleport.write(Teleport { who: me.who, at: s.off(tram::side(car)), yaw: s.up * -std::f32::consts::FRAC_PI_2 });
                out.sound("tram_door", None, 1.0, 1.0);
            } else if left < clock.dt * 1.5 {
                out.sound("tram_door", None, 1.0, 1.0);
            }
            return;
        }
        // With the police after them it would be a way to vanish.
        let skip = if wanted.stars == 0 { " · E  SKIP TO IT" } else { "" };
        let text = format!("HANGLINE · NEXT {}{skip}", STATIONS[now.next].name.to_uppercase());
        if me.free && press(&mut prompt, 21, text, tap) && wanted.stars == 0 {
            hang.clock = (hang.clock + comes(car, hang.clock, now.next) + 0.2) % tram::period();
            out.sound("chime", None, 0.4, 1.2);
        }
        return;
    }
    if !me.walks() || me.at.z.abs() > 4.0 {
        return;
    }
    let (station, far) = Station::near(flat(me.at));
    let s = &STATIONS[station];
    if !s.holds(me.at) {
        if (me.at.x - s.foot).abs() < 4.0 && me.at.y < 1.0 && far < 30.0 {
            prompt.offer(3, format!("HANGLINE {} · UP THE STAIRS - ${FARE} A RIDE", s.name.to_uppercase()));
        }
        return;
    }
    // Of two cars the one whose side they stand on.
    let here = |car: &usize| tram::car(*car, hang.clock).at.is_some_and(|(at, left)| at == station && left > 0.6);
    let car = (0..2).filter(here).min_by(|a, b| (tram::side(*b) * me.at.z).total_cmp(&(tram::side(*a) * me.at.z)));
    if let Some(car) = car {
        let next = STATIONS[tram::car(car, hang.clock).next].name.to_uppercase();
        if wallet.funds() < FARE {
            prompt.offer(21, format!("HANGLINE TO {next} · A RIDE IS ${FARE}"));
            return;
        }
        if press(&mut prompt, 21, format!("E  RIDE THE HANGLINE TO {next} - ${FARE}"), tap) {
            (office.hangs, office.held) = (Some(car), me.at);
            commands.entity(me.who).insert(Hangs { car });
            if let Ok(mut motion) = motions.get_mut(me.who) {
                motion.set_if_neq(Motion::Guided);
            }
            out.fare(FARE, "Hangline");
        }
        return;
    }
    let (_, seconds, east) = tram::first(hang.clock, station);
    let toward = if east { STATIONS[STATIONS.len() - 1].name } else { STATIONS[0].name };
    let can_wait = seconds > 25.0 && (0..2).all(|c| (tram::car(c, hang.clock).x - me.at.x).abs() > AWAY);
    let wait = if can_wait { " · E  WAIT" } else { "" };
    if press(&mut prompt, 6, format!("HANGLINE TO {} · {}{wait}", toward.to_uppercase(), minutes(seconds)), tap) && can_wait {
        hang.clock = (hang.clock + seconds - 14.0) % tram::period();
    }
}

/// Whoever rides goes with the car, unless somebody else has moved them since: the hospital, the police, a mission, a saved game. Those are
/// answered just before this, and have the last word.
pub(super) fn carry(
    mut office: ResMut<Office>,
    hang: Res<Hangline>,
    mut commands: Commands,
    mut player: Query<(Entity, &mut Body, &Act, &mut Motion, Has<Seated>), With<Player>>,
) {
    let Some(car) = office.hangs else { return };
    let Ok((me, mut body, act, mut motion, sits)) = player.single_mut() else { return };
    if sits || body.at.distance(office.held) > 1.0 {
        office.hangs = None;
        commands.entity(me).try_remove::<Hangs>();
        motion.set_if_neq(Motion::Free);
        return;
    }
    let now = tram::car(car, hang.clock);
    let way = if now.speed != 0.0 { now.speed } else { STATIONS[now.next].x() - now.x };
    (body.at, body.yaw, body.velocity) = (stand(car, hang.clock), way.signum() * std::f32::consts::FRAC_PI_2, Vec3::ZERO);
    office.held = body.at;
    // Core gets those up again who have been knocked down, but only while they are free.
    motion.set_if_neq(if *act == Act::Limp { Motion::Free } else { Motion::Guided });
}
