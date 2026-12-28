//! The big wheel: it turns while the fair is open or somebody is in it, takes its passengers round, and lets the player ride.

use super::{guests::EAST, *};
use crate::poses;
use std::f32::consts::{PI, TAU};

#[derive(Resource, Default)]
pub(crate) struct Wheel {
    pub angle: f32,
    speed: f32,
    ride: Option<Riding>,
}
/// Half as wide, and as tall, as the player on foot.
const PLAYER: (f32, f32) = (0.34, 1.76);
/// The player in a cabin.
struct Riding {
    cabin: usize,
    /// Where they stood on the platform, and where they were put last.
    from: Vec3,
    at: Vec3,
    /// So far they have gone round, in radians.
    turned: f32,
    leaves: bool,
    stage: Stage,
    /// Seconds in this stage.
    time: f32,
    /// How far they have climbed in, from 0 on the platform to 1 on the seat.
    sits: f32,
    with: Option<Mate>,
}
/// Whoever comes along: the same of them.
struct Mate {
    who: Entity,
    from: Vec3,
    sits: f32,
}
/// The wheel stands while somebody climbs in or out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Boards,
    Rides,
    Leaves,
}
/// Seconds for climbing in or out; and so long the wheel waits for whoever comes along.
const CLIMBS: f32 = 1.1;
const WAITS: f32 = 12.0;
/// From here on the platform they climb in, and so far from the middle of the seat two sit.
const NEAR: f32 = 1.0;
const APART: f32 = 0.3;

/// Between the platform and the seat: over the sill at the side of the cabin, `t` from 0 to 1.
fn climbs(from: Vec3, seat: Vec3, t: f32) -> Vec3 {
    let sill = Vec3::new(seat.x + 0.28, seat.y.max(from.y), seat.z.max(wheel::FOOT.y) + 0.75);
    from.lerp(sill, t).lerp(sill.lerp(seat, t), t)
}
/// They climb in or out; whether that is over.
fn climb(sits: &mut f32, to: f32, dt: f32) -> bool {
    *sits += (to - *sits).clamp(-dt / CLIMBS, dt / CLIMBS);
    *sits == to
}

/// Where one stands on the platform.
pub(super) fn gate(foot: f32) -> Vec3 {
    Vec3::new(wheel::GATE.x, foot + wheel::PLATFORM, wheel::GATE.y)
}

/// The prompts at the platform and in the cabin.
pub(super) fn board(
    mut wheel: ResMut<Wheel>,
    places: Res<Places>,
    (pressed, held, wallet, company): (Res<Pressed>, Res<Held>, Res<Wallet>, Res<Company>),
    mut prompt: ResMut<Prompt>,
    me: Me,
    guests: Query<&Guest>,
    mut pay: MessageWriter<Pay>,
) {
    let Ok((_, body, false, false)) = me.single() else { return };
    if pressed.focus != Focus::Game {
        return;
    }
    // Not when the key answers something weightier, a policeman for instance.
    let uses = pressed.now(Action::Interact) && (prompt.text.is_empty() || prompt.rank < RANK_WHEEL);
    let angle = wheel.angle;
    if let Some(ride) = &mut wheel.ride {
        if ride.leaves && ride.stage == Stage::Rides {
            prompt.offer(RANK_WHEEL, "Off at the bottom");
        } else if ride.stage == Stage::Rides {
            prompt.offer(RANK_WHEEL, "E  GET OFF AT THE BOTTOM");
            ride.leaves = uses && ride.turned > 0.5;
        }
        return;
    }
    let platform = gate(places.foot);
    if held.aiming || flat(body.at).distance(flat(platform)) > 2.0 || (body.at.y - platform.y).abs() > 1.0 {
        return;
    }
    if !places.find("funfair").is_some_and(|l| l.open) {
        prompt.offer(RANK_WHEEL, "The wheel turns from 15:00 to 23:00, when it is dry");
        return;
    }
    let taken = |cabin: usize| {
        let sits = |g: &Guest| places.live[g.venue].venue.spots[g.spot].does == Does::Cabin(cabin as u8);
        guests.iter().any(sits)
    };
    // Two in one cabin, and the player pays for both.
    let fare = wheel::FARE * (1 + i64::from(company.0.is_some()));
    let price = if company.0.is_some() { format!("${fare} for two") } else { format!("${fare}") };
    match wheel::waiting(angle).filter(|c| !taken(*c)) {
        None => prompt.offer(RANK_WHEEL, format!("RIDE THE WHEEL · {price} · wait for a free cabin")),
        Some(_) if wallet.funds() < fare => prompt.offer(RANK_WHEEL, format!("RIDE THE WHEEL · {price} · not enough money")),
        Some(cabin) => {
            prompt.offer(RANK_WHEEL, format!("E  RIDE THE WHEEL · {price}"));
            if uses {
                pay.write(Pay { amount: -fare, why: "Big wheel".into() });
                wheel.ride = Some(Riding {
                    cabin,
                    from: body.at,
                    at: body.at,
                    turned: 0.0,
                    leaves: false,
                    stage: Stage::Boards,
                    time: 0.0,
                    sits: 0.0,
                    with: company.0.map(|who| Mate { who, from: Vec3::ZERO, sits: 0.0 }),
                });
            }
        }
    }
}

type Rides = (Entity, &'static mut Body, &'static mut Motion, &'static Act, Has<Seated>, Has<Dead>);

/// Turns the wheel, and everybody in it.
pub(super) fn turn(
    mut commands: Commands,
    clock: Res<Clock>,
    mut wheel: ResMut<Wheel>,
    places: Res<Places>,
    mut player: Query<Rides, (With<Player>, Without<Guest>)>,
    mut guests: Query<(&Guest, &mut Body, &mut Motion)>,
    mut friends: Query<Rides, (Without<Player>, Without<Guest>)>,
    (mut rider, mut shared): (ResMut<Rider>, ResMut<Shared>),
) {
    let cabin_of = |g: &Guest| match places.live.get(g.venue).map(|l| l.venue.spots[g.spot].does) {
        Some(Does::Cabin(c)) => Some(c as usize),
        _ => None,
    };
    let aboard = guests.iter().any(|(g, _, m)| *m == Motion::Guided && cabin_of(g).is_some());
    let runs = aboard || wheel.ride.is_some() || places.find("funfair").is_some_and(|l| l.open);
    if !runs && wheel.speed == 0.0 {
        return;
    }
    // It stands still while the player climbs in or out, and brakes for that sooner than when the fair shuts.
    let stands = wheel.ride.as_ref().is_some_and(|r| r.stage != Stage::Rides);
    wheel.speed = wheel::speed(wheel.speed, runs && !stands, if stands { clock.dt * 4.0 } else { clock.dt });
    let step = wheel.speed * clock.dt;
    wheel.angle = (wheel.angle + step).rem_euclid(TAU);
    let (angle, speed) = (wheel.angle, wheel.speed);
    let foot = Vec3::new(wheel::FOOT.x, places.foot, wheel::FOOT.y);

    for (g, mut body, motion) in &mut guests {
        if *motion == Motion::Guided
            && !g.climbs
            && let Some(c) = cabin_of(g)
        {
            (body.at, body.yaw) = (foot + wheel::floor(c, angle), EAST);
            body.velocity = wheel::velocity(c, angle, speed);
        }
    }

    let Some(ride) = &mut wheel.ride else {
        shared.set_if_neq(Shared::default());
        // The cabins go on and take whoever stands under the wheel with them, or push them out.
        if let Ok((_, mut body, motion, _, false, false)) = player.single_mut()
            && *motion == Motion::Free
            && flat(body.at).distance_squared(wheel::FOOT) < 13.0 * 13.0
            && let Some(at) = wheel::aside(body.at - foot, PLAYER.0, PLAYER.1, angle)
        {
            body.at = foot + at;
        }
        return;
    };
    let Ok((me, mut body, mut motion, act, seated, dead)) = player.single_mut() else { return };
    ride.turned += step;
    ride.time += clock.dt;
    let platform = gate(places.foot);
    let middle = foot + wheel::floor(ride.cabin, angle);
    let moves = wheel::velocity(ride.cabin, angle, speed);

    // Whoever comes along sits nearer to the platform: they get in last and out first.
    let two = ride.with.is_some();
    let there = ride.sits >= 1.0;
    let mut goes = None;
    let gone = ride.with.as_mut().is_some_and(|w| {
        let Ok((_, mut body, mut motion, act, seated, dead)) = friends.get_mut(w.who) else { return true };
        let held = *motion == Motion::Guided;
        if seated || dead || matches!(act, Act::Limp | Act::Cuffed) || w.sits > 0.0 && !held {
            if held {
                *motion = Motion::Free;
            }
            return true;
        }
        match ride.stage {
            Stage::Boards if w.sits == 0.0 => {
                let off = flat(body.at).distance(flat(platform));
                if ride.time > WAITS {
                    return true;
                }
                goes = Some(flat(platform));
                if !there || off > NEAR {
                    return false;
                }
                w.from = body.at;
                climb(&mut w.sits, 1.0, clock.dt);
            }
            Stage::Boards | Stage::Rides => _ = climb(&mut w.sits, 1.0, clock.dt),
            Stage::Leaves => {
                w.from = platform + Vec3::X * 0.95;
                if climb(&mut w.sits, 0.0, clock.dt) {
                    (body.at, body.velocity, *motion) = (w.from, Vec3::ZERO, Motion::Free);
                    commands.entity(w.who).try_remove::<Posture>();
                    return true;
                }
            }
        }
        *motion = Motion::Guided;
        sit(&mut commands, w.who, &mut body, (w.from, middle + Vec3::Z * APART, w.sits), moves, clock.dt);
        false
    });
    if gone && let Some(w) = ride.with.take() {
        commands.entity(w.who).try_remove::<Posture>();
    }
    let aboard = ride.with.as_ref().filter(|w| w.sits > 0.0);
    let now = Shared { goes, aboard: aboard.map(|w| w.who), high: aboard.is_some() && middle.y - foot.y > wheel::HUB + 4.0 };
    shared.set_if_neq(now);

    // Shot, arrested, or somewhere else by some other way: then the ride is over.
    let lost = dead || seated || matches!(act, Act::Limp | Act::Cuffed) || body.at.distance(ride.at) > 1.5;
    match ride.stage {
        Stage::Boards if ride.sits >= 1.0 && ride.with.as_ref().is_none_or(|w| w.sits >= 1.0) => {
            (ride.stage, ride.turned) = (Stage::Rides, 0.0);
        }
        Stage::Rides if (ride.leaves || ride.turned > wheel::TURNS * TAU) && wheel::from_bottom(ride.cabin, angle).abs() < 0.06 => {
            (ride.stage, ride.time) = (Stage::Leaves, 0.0);
            // Out on the platform, whoever pushed in from the side of it.
            ride.from = platform;
        }
        _ => {}
    }
    let out = match ride.stage {
        Stage::Leaves => ride.with.is_none() && climb(&mut ride.sits, 0.0, clock.dt),
        _ => {
            climb(&mut ride.sits, 1.0, clock.dt);
            false
        }
    };
    if lost || out {
        if !lost {
            (body.at, body.velocity) = (ride.from, Vec3::ZERO);
        }
        *motion = Motion::Free;
        commands.entity(me).try_remove::<Posture>();
        // Alone up there they come down with nobody looking after them: they stand on the platform.
        if let Some(w) = ride.with.take()
            && let Ok((_, mut body, mut motion, ..)) = friends.get_mut(w.who)
            && w.sits > 0.0
        {
            (body.at, body.velocity, *motion) = (platform, Vec3::ZERO, Motion::Free);
            commands.entity(w.who).try_remove::<Posture>();
        }
        rider.0 = None;
        wheel.ride = None;
        return;
    }
    motion.set_if_neq(Motion::Guided);
    let seat = middle - Vec3::Z * if two { APART } else { 0.0 };
    sit(&mut commands, me, &mut body, (ride.from, seat, ride.sits), moves, clock.dt);
    ride.at = body.at;
    rider.0 = Some(Seat { at: body.at, yaw: body.yaw, velocity: body.velocity });
}

/// Puts somebody on their way between the platform and the seat, or on it. They sit down in the last part of it.
fn sit(commands: &mut Commands, who: Entity, body: &mut Body, (from, seat, t): (Vec3, Vec3, f32), moves: Vec3, dt: f32) {
    let to = climbs(from, seat, t);
    body.velocity = if t < 1.0 { (to - body.at) / dt.max(1e-3) } else { moves };
    body.at = to;
    let way = flat(seat) - flat(from);
    let look = if t < 0.5 && way.length() > 0.2 { way.x.atan2(way.y) } else { EAST };
    let turn = (look - body.yaw + PI).rem_euclid(TAU) - PI;
    body.yaw += if t < 1.0 { turn * (dt * 9.0).min(1.0) } else { turn };
    if t > 0.7 {
        commands.entity(who).try_insert(poses::cabin());
    } else {
        commands.entity(who).try_remove::<Posture>();
    }
}
