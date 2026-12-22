//! Cars at the kerbs, in driveways and on car parks near the player, after the plan in `parking`; and their alarms.

use super::*;
use crate::{
    buildings::kept_clear,
    parking::{self, HYSTERESIS, NEAR, SLOTS},
};
use std::collections::HashSet;

const CHECK_EVERY: f64 = 0.5;
const PER_CHECK: usize = 24;
const ALARM: f64 = 20.0;
/// An alarm gives up this long after the car was driven off.
const DRIVEN: f64 = 4.0;

/// A car nobody has touched, in a parking place.
#[derive(Component, Clone, Copy, Debug)]
pub struct Parked {
    pub locked: bool,
    pub alarmed: bool,
}
#[derive(Component)]
pub(super) struct Blare {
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
}
impl Default for Kerbs {
    fn default() -> Self {
        Kerbs { decided: HashSet::new(), next: 0.0, clear: kept_clear() }
    }
}

/// Its body comes a frame later than the entity.
type Standing = (Entity, Option<(&'static Body, &'static Vehicle, &'static Owner)>);

pub(super) fn park(
    mut commands: Commands,
    mut kerbs: ResMut<Kerbs>,
    (on, most, clock, town, garaged): (Res<ParkCars>, Res<MostParked>, Res<Clock>, Res<Town>, Res<Garaged>),
    player: Query<&Body, With<Player>>,
    parked: Query<Standing, (With<Parked>, Without<Blare>)>,
    cars: Query<&Body, With<Vehicle>>,
    mut make: MessageWriter<MakeCar>,
) {
    let Ok(me) = player.single() else { return };
    if !on.0 || clock.seconds < kerbs.next {
        return;
    }
    kerbs.next = clock.seconds + CHECK_EVERY;
    let me = flat(me.at);
    let mut count = 0;
    for (entity, body) in &parked {
        let far = body
            .is_some_and(|(b, v, o)| flat(b.at).distance(me) > NEAR + HYSTERESIS && o.0 == OWNER && v.seats.iter().all(Option::is_none));
        if far {
            commands.entity(entity).despawn();
        } else {
            count += 1;
        }
    }
    kerbs.decided.retain(|&i| SLOTS[i].at.distance(me) < NEAR + HYSTERESIS);

    let mut new: Vec<(f32, usize)> =
        SLOTS.iter().enumerate().map(|(i, s)| (s.at.distance(me), i)).filter(|(d, i)| *d < NEAR && !kerbs.decided.contains(i)).collect();
    if new.is_empty() {
        return;
    }
    new.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut standing: Vec<Vec2> = cars.iter().map(|b| flat(b.at)).collect();
    standing.extend(garaged.fleet.cars.iter().filter_map(|c| c.stands()).map(|(p, _)| p));
    let mut made = 0;
    for (away, i) in new {
        if made == PER_CHECK {
            break;
        }
        if count >= most.0 {
            // Too late for this one: no car may appear before his eyes.
            if away < 60.0 {
                kerbs.decided.insert(i);
            }
            continue;
        }
        kerbs.decided.insert(i);
        let Some(car) = parking::plan(&SLOTS[i], i, clock.day, clock.hour) else { continue };
        let free = away > 3.0
            && !blocked(&town, car.at, car.yaw)
            && standing.iter().all(|p| p.distance(car.at) > 4.5)
            && kerbs.clear.iter().all(|(p, r)| p.distance(car.at) > *r);
        if !free {
            continue;
        }
        let entity = commands.spawn(Parked { locked: car.locked, alarmed: car.alarmed }).id();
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
    (mut got_in, mut crashes): (MessageReader<GotIn>, MessageReader<Crash>),
    mut parked: Query<(&Body, &mut Parked)>,
    (mut alarm, mut effect): (MessageWriter<Alarm>, MessageWriter<Effect>),
    mut out: Out,
) {
    let mut wake = |commands: &mut Commands, car: Entity, at: Vec3, by: Option<Entity>| {
        commands.entity(car).try_insert(Blare { from: clock.seconds, until: clock.seconds + ALARM, driven: false });
        alarm.write(Alarm { at, kind: AlarmKind::Horn, by, reach: 45.0 });
    };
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
pub(super) fn blare(mut commands: Commands, clock: Res<Clock>, mut cars: Query<(Entity, &mut Vehicle, &mut Blare)>) {
    for (entity, mut v, mut b) in &mut cars {
        if !b.driven && v.seats[0].is_some() {
            (b.driven, b.until) = (true, b.until.min(clock.seconds + DRIVEN));
        }
        let t = clock.seconds - b.from;
        let on = clock.seconds < b.until;
        let beat = |every: f64| on && ((t / every) as u64).is_multiple_of(2);
        (v.lights, v.horn, v.blinker) = (beat(0.34), beat(0.62), if on { 2 } else { 0 });
        if !on {
            commands.entity(entity).remove::<Blare>();
        }
    }
}
