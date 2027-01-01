//! Cars at the kerbs, in driveways and on car parks near the player, after the plan in `parking`; and their alarms.

use super::*;
use crate::{
    buildings::kept_clear,
    parking::{self, HYSTERESIS, LEVELS, NEAR, SLOTS},
};
use std::collections::HashSet;

const CHECK_EVERY: f64 = 0.5;
const PER_CHECK: usize = 24;
/// After the quality has changed, a quarter of the places is looked at in each check, and so many cars go in one, from so far on.
const TURNS: usize = 4;
const GO: usize = 3;
const GO_FROM: f32 = 40.0;
const ALARM: f64 = 20.0;
/// An alarm gives up this long after the car was driven off.
const DRIVEN: f64 = 4.0;

/// A car nobody has touched, in a parking place.
#[derive(Component, Clone, Copy, Debug)]
pub struct Parked {
    pub locked: bool,
    pub alarmed: bool,
    /// Its place among [`SLOTS`].
    pub slot: usize,
}
/// It is hooting and flashing.
#[derive(Component, Default)]
pub struct Blare {
    from: f64,
    until: f64,
    driven: bool,
}
#[derive(Resource)]
pub struct Kerbs {
    /// Places already decided, with or without a car; forgotten when the player is far from them.
    decided: HashSet<usize>,
    next: f64,
    clear: Vec<(Vec2, f32)>,
    /// One of [`LEVELS`], and the places near the player that a higher one has added: their cars come unseen.
    level: Option<(usize, f32)>,
    waiting: HashSet<usize>,
    turn: usize,
}
impl Default for Kerbs {
    fn default() -> Self {
        Kerbs { decided: HashSet::new(), next: 0.0, clear: kept_clear(), level: None, waiting: HashSet::new(), turn: 0 }
    }
}

/// A car there is outside of the picture, or behind something solid. Without a camera nobody sees anything.
fn unseen(view: Option<&View>, town: &Town, at: Vec2) -> bool {
    let Some(view) = view else { return true };
    let to = grounded(town, at) + Vec3::Y * 1.2 - view.eye;
    if to.normalize_or_zero().dot(view.forward) < 0.35 {
        return true;
    }
    let aside = Vec3::new(-to.z, 0.0, to.x).normalize_or_zero() * 2.5;
    [Vec3::ZERO, aside, -aside].into_iter().all(|p| {
        let ray = to + p;
        town.solids.sweep(view.eye, ray.normalize_or_zero(), ray.length(), 0.0) < ray.length() - 4.0
    })
}

/// Its body comes a frame later than the entity.
type Standing = (Entity, &'static Parked, Option<(&'static Body, &'static Vehicle, &'static Owner)>);

pub(super) fn park(
    mut commands: Commands,
    mut kerbs: ResMut<Kerbs>,
    (on, clock, town, garaged): (Res<ParkCars>, Res<Clock>, Res<Town>, Res<Garaged>),
    (view, plenty, turf, together): (Option<Res<View>>, Option<Res<Plenty>>, Option<Res<Turf>>, Option<Res<PlayGroup>>),
    player: Query<&Body, With<Player>>,
    parked: Query<Standing, Without<Blare>>,
    cars: Query<&Body, With<Vehicle>>,
    mut make: MessageWriter<MakeCar>,
) {
    let Ok(me) = player.single() else { return };
    if !on.0 || clock.seconds < kerbs.next {
        return;
    }
    kerbs.next = clock.seconds + CHECK_EVERY;
    let me = flat(me.at);
    let group = PlayGroup::grouped(together.as_deref());
    // Metres from the nearest of the group.
    let from = |at: Vec2| PlayGroup::away(group, me, at);
    let kerbs = &mut *kerbs;
    let level @ (most, share) = plenty.as_deref().copied().unwrap_or_default().of(LEVELS);
    if kerbs.level.replace(level).is_some_and(|old| level > old) {
        let near = SLOTS.iter().enumerate().filter(|(i, s)| from(s.at) < NEAR && !kerbs.decided.contains(i));
        kerbs.waiting.extend(near.map(|(i, _)| i));
    }
    kerbs.turn = (kerbs.turn + 1) % TURNS;
    let (mut count, mut gone) = (0, 0);
    for (entity, p, body) in &parked {
        let away = body.filter(|(_, v, o)| o.0 == OWNER && v.seats.iter().all(Option::is_none)).map(|(b, ..)| flat(b.at));
        // A friend keeps a street as full as I do: their machine makes no car where mine stands.
        let friend = |at: Vec2| Turf::friend_within(turf.as_deref(), at, NEAR + HYSTERESIS);
        let far = away.is_some_and(|at| at.distance(me) > NEAR + HYSTERESIS && !friend(at));
        // The quality was lowered.
        let spare = !far
            && gone < GO
            && p.slot % TURNS == kerbs.turn
            && !parking::used(p.slot, share)
            && away.is_some_and(|at| at.distance(me) > GO_FROM && !friend(at) && unseen(view.as_deref(), &town, at));
        if far || spare {
            commands.entity(entity).despawn();
        }
        if spare {
            kerbs.decided.remove(&p.slot);
            gone += 1;
        } else if !far {
            count += 1;
        }
    }
    kerbs.decided.retain(|&i| from(SLOTS[i].at) < NEAR + HYSTERESIS);
    kerbs.waiting.retain(|&i| from(SLOTS[i].at) < NEAR + HYSTERESIS);

    let ours = |i: usize| PlayGroup::fills_flat(together.as_deref(), turf.as_deref(), SLOTS[i].at);
    // What a nearer friend's machine fills comes here later, unseen, if it is ours after all.
    if turf.as_ref().is_some_and(|t| !t.others.is_empty()) {
        let near = SLOTS.iter().enumerate().filter(|(i, s)| from(s.at) < NEAR && !kerbs.decided.contains(i) && !ours(*i));
        kerbs.waiting.extend(near.map(|(i, _)| i));
    }
    let open = |d: f32, i: usize| {
        let waits = i % TURNS != kerbs.turn && kerbs.waiting.contains(&i);
        d < NEAR && !kerbs.decided.contains(&i) && parking::used(i, share) && !waits
    };
    let open = |d: f32, i: usize| open(d, i) && ours(i);
    let mut new: Vec<(f32, usize)> = SLOTS.iter().enumerate().map(|(i, s)| (from(s.at), i)).filter(|(d, i)| open(*d, *i)).collect();
    if new.is_empty() {
        return;
    }
    new.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut standing: Vec<Vec2> = cars.iter().map(|b| flat(b.at)).collect();
    standing.extend(garaged.fleet.cars.iter().filter_map(|c| c.stands()).map(|(p, _)| p));
    let mut made = 0;
    // Over a group the usual number is for all that it sees.
    let most = (most as f32 * spread(me, group.map_or(&[], |g| &g.mates), NEAR)).round() as usize;
    for (away, i) in new {
        if made == PER_CHECK {
            break;
        }
        if count >= most {
            // Too late for this one: no car may appear before his eyes.
            if away < 60.0 {
                kerbs.decided.insert(i);
            }
            continue;
        }
        let car = parking::plan(&SLOTS[i], i, clock.day, clock.hour);
        if car.is_some() && kerbs.waiting.contains(&i) && !(away > GO_FROM - 1.0 && unseen(view.as_deref(), &town, SLOTS[i].at)) {
            continue;
        }
        // Nothing appears where a mate's camera might see it. It waits.
        let mate_sees = PlayGroup::watchers(group, SLOTS[i].at).any(|eye| {
            let to = grounded(&town, SLOTS[i].at) + Vec3::Y - eye;
            let length = to.length().max(0.01);
            town.solids.sweep(eye, to / length, length, 0.1) >= length - 2.0
        });
        if car.is_some() && mate_sees {
            continue;
        }
        kerbs.decided.insert(i);
        let Some(car) = car else { continue };
        let free = away > 3.0
            && !blocked(&town, car.at, car.yaw)
            && standing.iter().all(|p| p.distance(car.at) > 4.5)
            && kerbs.clear.iter().all(|(p, r)| p.distance(car.at) > *r);
        if !free {
            continue;
        }
        let entity = commands.spawn(Parked { locked: car.locked, alarmed: car.alarmed, slot: i }).id();
        make.write(MakeCar {
            entity,
            owner: OWNER,
            model: car.model.into(),
            paint: car.paint,
            keeper: Keeper::Civilian,
            at: grounded(&town, car.at),
            yaw: car.yaw,
            motion: Motion::Still,
        });
        standing.push(car.at);
        (count, made) = (count + 1, made + 1);
    }
}

/// A lamp, a bin or a wall reaches into the parking place.
fn blocked(town: &Town, at: Vec2, yaw: f32) -> bool {
    let ground = grounded(town, at).y;
    town.solids.rect_contact(at, Vec2::new(yaw.sin(), yaw.cos()), Vec2::new(0.9, 2.3), ground + 0.3, ground + 1.4).is_some()
}

/// A locked door means a broken window, and some cars complain loudly. So they do when somebody drives into them.
pub(super) fn broken_into(
    mut commands: Commands,
    clock: Res<Clock>,
    (mut got_in, mut crashes, mut rings): (MessageReader<GotIn>, MessageReader<Crash>, MessageReader<wants::Ring>),
    mut parked: Query<(&Body, &mut Parked)>,
    bodies: Query<&Body, With<Vehicle>>,
    (mut alarm, mut effect): (MessageWriter<Alarm>, MessageWriter<Effect>),
    mut out: Out,
) {
    let mut wake = |commands: &mut Commands, car: Entity, at: Vec3, by: Option<Entity>| {
        commands.entity(car).try_insert(Blare { from: clock.seconds, until: clock.seconds + ALARM, driven: false });
        alarm.write(Alarm { at, kind: AlarmKind::Horn, by, reach: 45.0 });
    };
    for r in rings.read() {
        if let Ok(body) = bodies.get(r.car) {
            wake(&mut commands, r.car, body.at, r.by);
        }
    }
    for e in got_in.read() {
        let Ok((body, p)) = parked.get(e.car) else { continue };
        if p.locked {
            let at = body.at + Vec3::Y * 1.1;
            effect.write(Effect { kind: Fx::Glass, at, way: Vec3::Y, size: 0.5 });
            out.play("glass", at);
        }
        if p.alarmed {
            wake(&mut commands, e.car, body.at, Some(e.who));
        }
        commands.entity(e.car).remove::<Parked>().try_insert(Loose);
    }
    for c in crashes.read().filter(|c| c.speed > 2.5) {
        for car in [Some(c.car), c.other].into_iter().flatten() {
            if let Ok((body, mut p)) = parked.get_mut(car)
                && std::mem::take(&mut p.alarmed)
            {
                wake(&mut commands, car, body.at, None);
            }
        }
    }
}

/// Lamps and horn of a car with its alarm on.
pub(super) fn blare(
    mut commands: Commands,
    clock: Res<Clock>,
    mut cars: Query<(Entity, &Body, &mut Vehicle, &mut Blare, Option<&mut Parked>)>,
) {
    for (entity, body, mut v, mut b, parked) in &mut cars {
        if !b.driven && v.seats[0].is_some() && body.velocity.length() > 1.0 {
            (b.driven, b.until) = (true, b.until.min(clock.seconds + DRIVEN));
        }
        let t = clock.seconds - b.from;
        let on = clock.seconds < b.until;
        let beat = |every: f64| on && ((t / every) as u64).is_multiple_of(2);
        (v.lights, v.horn, v.blinker) = (beat(0.34), beat(0.62), if on { 2 } else { 0 });
        if !on {
            commands.entity(entity).remove::<Blare>();
            // Still shut, it is ready for the next one.
            if let Some(mut p) = parked.filter(|p| p.locked) {
                p.alarmed = true;
            }
        }
    }
}
