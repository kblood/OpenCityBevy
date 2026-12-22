//! The Hangline: its clock, the platforms, and the player in a car.

use super::*;
use crate::{
    minutes,
    tram::{self, CAR, CAR_MIDDLE, FARE, STATIONS, Station, TRACK},
    wants::Hangs,
};
use oc_contract::{Action, Motion, Wallet};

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
    (clock, pressed, wallet): (Res<Clock>, Res<Pressed>, Res<Wallet>),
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
    let before = hang.clock;
    hang.clock = (before + clock.dt) % tram::period();
    let Some(me) = office.me else { return };
    let tap = me.free && pressed.now(Action::Interact);
    if let Some(car) = office.hangs {
        let mut end = |office: &mut Office| {
            office.hangs = None;
            commands.entity(me.who).try_remove::<Hangs>();
            if let Ok(mut motion) = motions.get_mut(me.who) {
                motion.set_if_neq(Motion::Free);
            }
        };
        // Somebody else has moved them: the hospital, the police, a mission, a saved game.
        if me.seat.is_some() || me.at.distance(stand(car, before)) > 4.0 {
            end(&mut office);
            return;
        }
        let now = tram::car(car, hang.clock);
        if let Some((station, left)) = now.at {
            let s = &STATIONS[station];
            prompt.offer(21, format!("{} · E  GET OFF · NEXT {}", s.name.to_uppercase(), STATIONS[now.next].name.to_uppercase()));
            if tap {
                end(&mut office);
                out.teleport.write(Teleport { who: me.who, at: s.off(tram::side(car)), yaw: s.up * -std::f32::consts::FRAC_PI_2 });
                out.sound("door", None, 0.5, 1.2);
            } else if left < clock.dt * 1.5 {
                out.sound("chime", None, 0.4, 1.2);
            }
            return;
        }
        prompt.offer(21, format!("HANGLINE · NEXT {} · E  SKIP TO IT", STATIONS[now.next].name.to_uppercase()));
        if tap {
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
            prompt.offer(4, format!("HANGLINE {} · UP THE STAIRS - ${FARE} A RIDE", s.name.to_uppercase()));
        }
        return;
    }
    // Of two cars the one whose side they stand on.
    let here = |car: &usize| tram::car(*car, hang.clock).at.is_some_and(|(at, left)| at == station && left > 0.6);
    let car = (0..2).filter(here).min_by(|a, b| (tram::side(*b) * me.at.z).total_cmp(&(tram::side(*a) * me.at.z)));
    if let Some(car) = car {
        let next = STATIONS[tram::car(car, hang.clock).next].name.to_uppercase();
        if wallet.cash < FARE {
            prompt.offer(21, format!("HANGLINE TO {next} · A RIDE IS ${FARE}"));
            return;
        }
        prompt.offer(21, format!("E  RIDE THE HANGLINE TO {next} - ${FARE}"));
        if tap {
            office.hangs = Some(car);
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
    prompt.offer(6, format!("HANGLINE TO {} · {}{wait}", toward.to_uppercase(), minutes(seconds)));
    if tap && can_wait {
        hang.clock = (hang.clock + seconds - 14.0) % tram::period();
    }
}

/// Whoever rides goes with the car.
pub(super) fn carry(office: Res<Office>, hang: Res<Hangline>, mut player: Query<(&mut Body, &mut Act, &mut Motion), With<Player>>) {
    let Some(car) = office.hangs else { return };
    let Ok((mut body, mut act, mut motion)) = player.single_mut() else { return };
    let now = tram::car(car, hang.clock);
    let way = if now.speed != 0.0 { now.speed } else { STATIONS[now.next].x() - now.x };
    (body.at, body.yaw, body.velocity) = (stand(car, hang.clock), way.signum() * std::f32::consts::FRAC_PI_2, Vec3::ZERO);
    act.set_if_neq(Act::Move);
    motion.set_if_neq(Motion::Guided);
}
