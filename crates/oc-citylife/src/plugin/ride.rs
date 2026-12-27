//! The big wheel: it turns while the fair is open or somebody is in it, takes its passengers round, and lets the player ride.

use super::{guests::EAST, *};
use crate::poses;
use std::f32::consts::TAU;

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
    /// Where they were put last.
    at: Vec3,
    /// So far they have gone round, in radians.
    turned: f32,
    leaves: bool,
}

/// Where one stands on the platform.
pub(super) fn gate(foot: f32) -> Vec3 {
    Vec3::new(wheel::GATE.x, foot + wheel::PLATFORM, wheel::GATE.y)
}

/// The prompts at the platform and in the cabin.
pub(super) fn board(
    mut wheel: ResMut<Wheel>,
    places: Res<Places>,
    (pressed, held, wallet): (Res<Pressed>, Res<Held>, Res<Wallet>),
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
        if ride.leaves {
            prompt.offer(RANK_WHEEL, "Off at the bottom");
        } else {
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
    match wheel::waiting(angle).filter(|c| !taken(*c)) {
        None => prompt.offer(RANK_WHEEL, format!("RIDE THE WHEEL · ${} · wait for a free cabin", wheel::FARE)),
        Some(_) if wallet.funds() < wheel::FARE => {
            prompt.offer(RANK_WHEEL, format!("RIDE THE WHEEL · ${} · not enough money", wheel::FARE))
        }
        Some(cabin) => {
            prompt.offer(RANK_WHEEL, format!("E  RIDE THE WHEEL · ${}", wheel::FARE));
            if uses {
                pay.write(Pay { amount: -wheel::FARE, why: "Big wheel".into() });
                wheel.ride = Some(Riding { cabin, at: body.at, turned: 0.0, leaves: false });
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
    mut rider: ResMut<Rider>,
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
    wheel.speed = wheel::speed(wheel.speed, runs, clock.dt);
    let step = wheel.speed * clock.dt;
    wheel.angle = (wheel.angle + step).rem_euclid(TAU);
    let (angle, speed) = (wheel.angle, wheel.speed);
    let foot = Vec3::new(wheel::FOOT.x, places.foot, wheel::FOOT.y);

    for (g, mut body, motion) in &mut guests {
        if *motion == Motion::Guided
            && let Some(c) = cabin_of(g)
        {
            (body.at, body.yaw) = (foot + wheel::floor(c, angle), EAST);
            body.velocity = wheel::velocity(c, angle, speed);
        }
    }

    let Some(ride) = &mut wheel.ride else {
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
    // Shot, arrested, or somewhere else by some other way: then the ride is over.
    let lost = dead || seated || matches!(act, Act::Limp | Act::Cuffed) || body.at.distance(ride.at) > 1.5;
    let off = (ride.leaves || ride.turned > wheel::TURNS * TAU) && wheel::at_gate(ride.cabin, angle);
    if lost || off {
        if !lost {
            (body.at, body.velocity) = (gate(places.foot), Vec3::ZERO);
        }
        *motion = Motion::Free;
        commands.entity(me).try_remove::<Posture>();
        rider.0 = None;
        wheel.ride = None;
        return;
    }
    let first = *motion != Motion::Guided;
    *motion = Motion::Guided;
    if first {
        commands.entity(me).try_insert(poses::cabin());
    }
    (body.at, body.yaw) = (foot + wheel::floor(ride.cabin, angle), EAST);
    body.velocity = wheel::velocity(ride.cabin, angle, speed);
    ride.at = body.at;
    rider.0 = Some(Seat { at: body.at, yaw: EAST, velocity: body.velocity });
}
