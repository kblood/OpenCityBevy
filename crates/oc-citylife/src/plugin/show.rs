//! What one sees and hears of the places: how the people hold themselves, what they have in their hands, the ball, the wheel, the
//! fire and the fireworks. Nothing here changes what happens.

use super::{guests::game_on, *};
use crate::{
    fireworks::{self, CLIMB, EVERY, FLYING, REACH, shell},
    games::Game,
    poses, volley,
};
use std::f32::consts::FRAC_PI_2;

/// Nobody farther away is seen to move their hands.
const CLOSE: f32 = 110.0;

/// A tool, and who has it.
#[derive(Component)]
pub(super) struct HeldBy(Entity);

/// The time for moving hands: small enough for a fine step after hours of play.
fn beat(clock: &Clock) -> f32 {
    (clock.seconds % 3600.0) as f32
}

/// How somebody holds themselves now, if there is more to it than standing and walking.
fn posture(
    does: Does,
    g: &Guest,
    body: &Body,
    (now, t): (f64, f32),
    playing: bool,
    on_court: bool,
    joined: Option<Match>,
) -> Option<Posture> {
    match does {
        // They keep their seat until the cabin is down.
        Does::Cabin(_) => (g.held && !g.climbs).then(poses::cabin),
        _ if g.state != State::There => None,
        Does::Volley(who) => {
            let arms = volley::arms(who as usize, now);
            (playing && arms > 0.05).then(|| poses::reaching(arms))
        }
        Does::Play { who, .. } if joined.is_some_and(|m| m.id == g.venue) => {
            let arm = joined.filter(|m| !m.both && m.side != who).map(|m| m.arm)?;
            let stands = flat(body.velocity).length() < 1.2;
            arm.map(poses::swinging).or_else(|| stands.then(poses::ready))
        }
        // While they run, their legs do that.
        Does::Play { who, on } => on.posture(who, now).filter(|_| on_court && flat(body.velocity).length() < 1.2),
        Does::Skate { .. } => (flat(body.velocity).length() > 1.0).then(|| poses::skating(t + g.seed as f32 % 7.0)),
        Does::Sweep { .. } => (g.sweeps(now) && flat(body.velocity).length() < 0.3).then(|| poses::sweeping(t)),
        _ => poses::pose(does, t, g.seed),
    }
}

pub(super) fn people(
    mut commands: Commands,
    (clock, view): (Res<Clock>, Res<View>),
    (places, joined): (Res<Places>, Res<Joined>),
    guests: Query<&Guest>,
    mut bodies: Query<(Entity, &Guest, &Body, Option<&mut Posture>)>,
) {
    let (now, t) = (clock.seconds, beat(&clock));
    let playing = game_on(&places, &guests);
    for (e, g, body, held) in &mut bodies {
        let l = &places.live[g.venue];
        let does = l.venue.spots[g.spot].does;
        match (posture(does, g, body, (now, t), playing, l.playing, joined.0), held) {
            (Some(new), Some(mut held)) if body.at.distance(view.eye) < CLOSE => *held = new,
            (Some(new), None) => {
                commands.entity(e).try_insert(new);
            }
            (None, Some(_)) => {
                commands.entity(e).try_remove::<Posture>();
            }
            _ => {}
        }
    }
}

type Placed = (Entity, &'static Guest, &'static Body, Option<&'static Transform>, Option<&'static Posture>);

/// Brooms, brushes and boards follow whoever has them.
pub(super) fn tools(
    mut commands: Commands,
    view: Res<View>,
    places: Res<Places>,
    guests: Query<Placed>,
    mut held: Query<(Entity, &HeldBy, &Thing, &mut Transform), Without<Guest>>,
) {
    let tool = |g: &Guest, posture: Option<&Posture>| {
        let does = places.live[g.venue].venue.spots[g.spot].does;
        match (does, posture) {
            _ if g.state != State::There => None,
            // Carried from heap to heap, and beside the feet.
            (Does::Sweep { .. }, None) => Some((Gear::Broom, Vec3::new(-0.30, 1.52, 0.16), Quat::from_rotation_x(0.12))),
            (Does::Play { on, .. }, None) if on.game == Game::Tennis => {
                Some((Gear::Racket, Vec3::new(-0.30, 0.80, 0.06), Quat::from_rotation_x(-0.5)))
            }
            (Does::Skate { .. }, None) => Some((Gear::Board, Vec3::ZERO, Quat::IDENTITY)),
            (_, Some(p)) => poses::tool(does, p),
            _ => None,
        }
    };
    let mut have: Vec<Entity> = Vec::new();
    for (e, by, thing, mut at) in &mut held {
        let holds = guests.get(by.0).ok().filter(|(_, _, body, ..)| body.at.distance(view.eye) < CLOSE);
        let now = holds.and_then(|(_, g, body, placed, posture)| Some((body, placed, tool(g, posture)?)));
        let Some((body, placed, (_, place, turn))) = now.filter(|n| n.2.0 == thing.0) else {
            commands.entity(e).try_despawn();
            continue;
        };
        // Core has put them where they are drawn; without it their body will do.
        let (feet, yaw) = placed.map_or((body.at, Quat::from_rotation_y(body.yaw)), |t| (t.translation, t.rotation));
        *at = Transform::from_translation(feet + yaw * place).with_rotation(yaw * turn);
        have.push(by.0);
    }
    for (e, g, body, _, posture) in &guests {
        if body.at.distance(view.eye) < CLOSE
            && !have.contains(&e)
            && let Some((gear, ..)) = tool(g, posture)
        {
            commands.spawn((Thing(gear), HeldBy(e), Transform::from_translation(body.at - Vec3::Y * 5.0), Visibility::Inherited));
        }
    }
}

/// The volleyball flies while all four are there.
pub(super) fn ball(
    mut commands: Commands,
    (town, clock, view): (Res<Town>, Res<Clock>, Res<View>),
    places: Res<Places>,
    guests: Query<&Guest>,
    mut things: Query<&mut Transform, With<Thing>>,
    mut ball: Local<Option<Entity>>,
    mut touched: Local<u64>,
    mut play: MessageWriter<PlaySound>,
) {
    let near = places.find("beach").is_some_and(|l| l.near) && game_on(&places, &guests);
    if !near {
        if let Some(e) = ball.take() {
            commands.entity(e).try_despawn();
        }
        return;
    }
    let place = volley::ball(clock.seconds);
    let court = Vec3::new(places::COURT.x, town.solids.ground(places::COURT, 0.5, 0.0), places::COURT.y);
    let spin = Quat::from_rotation_x((clock.seconds % 100.0) as f32 * 5.0);
    let at = Transform::from_translation(court + place).with_rotation(spin);
    match *ball {
        None => *ball = Some(commands.spawn((Thing(Gear::Ball), at, Visibility::Inherited)).id()),
        Some(e) => {
            if let Ok(mut now) = things.get_mut(e) {
                *now = at;
            }
        }
    }
    let touch = (clock.seconds / volley::TOUCH as f64) as u64;
    if touch != *touched {
        *touched = touch;
        if view.eye.distance(at.translation) < 40.0 {
            play.write(PlaySound { name: "volley".into(), at: Some(at.translation), volume: 1.0, pitch: 1.0 });
        }
    }
}

/// The balls on the courts, where a game is on.
pub(super) fn courts(
    mut commands: Commands,
    (town, clock, view): (Res<Town>, Res<Clock>, Res<View>),
    (places, joined): (Res<Places>, Res<Joined>),
    mut things: Query<&mut Transform, With<Thing>>,
    // Of which place, and how often it was hit.
    mut balls: Local<Vec<(usize, Entity, u64)>>,
    mut play: MessageWriter<PlaySound>,
) {
    // The player's match has a ball of its own.
    let own = |i: usize| joined.0.is_some_and(|m| m.id == i);
    let on = |i: usize| places.live.get(i).filter(|l| l.playing && l.far < CLOSE && !own(i)).and_then(|l| l.venue.court());
    balls.retain(|(i, e, _)| {
        let stays = on(*i).is_some();
        if !stays {
            commands.entity(*e).try_despawn();
        }
        stays
    });
    for (i, court) in (0..places.live.len()).filter_map(|i| Some((i, on(i)?))) {
        let place = court.ball(clock.seconds) + Vec3::Y * town.solids.ground(court.at, 0.5, 0.0);
        let hits = court.hits(clock.seconds);
        let at = Transform::from_translation(place).with_rotation(Quat::from_rotation_x((clock.seconds % 100.0) as f32 * 5.0));
        let Some((_, e, had)) = balls.iter_mut().find(|b| b.0 == i) else {
            let gear = match court.game {
                Game::Tennis => Gear::TennisBall,
                Game::Football => Gear::Football,
                Game::Hoops => Gear::Basketball,
            };
            balls.push((i, commands.spawn((Thing(gear), at, Visibility::Inherited)).id(), hits));
            continue;
        };
        if let Ok(mut now) = things.get_mut(*e) {
            *now = at;
        }
        if std::mem::replace(had, hits) != hits && view.eye.distance(place) < 40.0 {
            let (volume, pitch) = match court.game {
                Game::Tennis => (0.7, 1.5),
                Game::Football => (0.7, 0.8),
                Game::Hoops => (0.8, 0.95),
            };
            play.write(PlaySound { name: "volley".into(), at: Some(place), volume, pitch });
        }
    }
}

/// The turning part of the wheel and its eight cabins.
pub(super) fn wheel(
    mut commands: Commands,
    (town, view): (Res<Town>, Res<View>),
    wheel: Res<ride::Wheel>,
    places: Res<Places>,
    mut parts: Local<Vec<Entity>>,
    mut drawn: Local<Option<f32>>,
    mut things: Query<&mut Transform, With<Thing>>,
) {
    let foot = Vec3::new(wheel::FOOT.x, places.foot, wheel::FOOT.y);
    if town.is_changed() {
        *drawn = None;
    }
    if *drawn == Some(wheel.angle) || drawn.is_some() && flat(view.eye).distance(wheel::FOOT) > 600.0 {
        return;
    }
    *drawn = Some(wheel.angle);
    // The first is the rim.
    let place = |i: usize| match i {
        0 => Transform::from_translation(foot + Vec3::Y * wheel::HUB).with_rotation(Quat::from_rotation_z(wheel.angle)),
        _ => Transform::from_translation(foot + wheel::floor(i - 1, wheel.angle)).with_rotation(Quat::from_rotation_y(FRAC_PI_2)),
    };
    if parts.is_empty() {
        let gear = |i: usize| if i == 0 { Gear::Rim } else { Gear::Cabin };
        parts.extend((0..=wheel::CABINS).map(|i| commands.spawn((Thing(gear(i)), place(i), Visibility::Inherited)).id()));
        return;
    }
    for (i, e) in parts.iter().enumerate() {
        if let Ok(mut at) = things.get_mut(*e) {
            *at = place(i);
        }
    }
}

/// What is in the air.
#[derive(Default)]
pub(super) struct Show {
    count: u64,
    next: f64,
    spark: f64,
    flame: f64,
    flying: Vec<(fireworks::Shell, f64)>,
}

/// The flames of the bonfire and the fireworks.
pub(super) fn sparks(
    (town, clock, view): (Res<Town>, Res<Clock>, Res<View>),
    places: Res<Places>,
    mut show: Local<Show>,
    mut effects: MessageWriter<Effect>,
    mut shells: MessageWriter<Shell>,
    mut play: MessageWriter<PlaySound>,
) {
    let (now, show) = (clock.seconds, &mut *show);
    if clock.dt == 0.0 {
        return;
    }
    if now >= show.flame && places.find("bonfire").is_some_and(|l| l.open && l.far < 120.0) {
        show.flame = now + 0.14;
        let sway = Vec3::new((now * 5.0).sin() as f32, 0.0, (now * 3.7).cos() as f32) * 0.18;
        let at = Vec3::new(places::FIRE.x, town.solids.ground(places::FIRE, 1.0, 0.0) + 0.1, places::FIRE.y);
        effects.write(Effect { kind: Fx::Flame, at: at + sway, way: Vec3::Y * 1.2, size: 0.9 });
    }

    let far = flat(view.eye).distance(fireworks::RACK);
    let lit = places.find("fireworks").is_some_and(|l| l.open) && far < REACH;
    if lit && now >= show.next && show.flying.len() < FLYING {
        let foot = Vec3::new(fireworks::RACK.x, town.solids.ground(fireworks::RACK, 2.0, 0.0) + 0.6, fireworks::RACK.y);
        show.flying.push((shell(clock.day, show.count, foot), now));
        (show.count, show.next) = (show.count + 1, now + EVERY as f64);
        if far < 160.0 {
            play.write(PlaySound { name: "rocket".into(), at: Some(foot), volume: 1.0, pitch: 1.0 });
        }
    }
    if show.flying.is_empty() {
        return;
    }
    let sparks = now >= show.spark;
    if sparks {
        show.spark = now + 0.06;
    }
    show.flying.retain(|(s, since)| {
        let t = (now - since) as f32;
        if t >= CLIMB {
            shells.write(Shell { at: s.to, colour: s.colour, size: s.size });
            play.write(PlaySound { name: "firework".into(), at: Some(s.to), volume: (0.7 * s.size).min(1.0), pitch: 1.15 - 0.15 * s.size });
            return false;
        }
        if sparks {
            shells.write(Shell { at: s.at(t), colour: 0xffd9a0, size: 0.12 });
        }
        true
    });
}
