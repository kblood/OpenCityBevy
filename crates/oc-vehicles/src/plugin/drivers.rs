//! Drivers in traffic who see a gun or were rammed.

use super::*;
use crate::drivers::{AIM_REACH, AIM_WIDTH, Answer, End, Fright, MOST, RAM, SHOT_REACH, Scene, Sense, answer};

/// The scene a driver plays; the car is ours meanwhile.
#[derive(Component)]
pub(super) struct Scared {
    scene: Scene,
    driver: Entity,
}

const HURRY: f32 = 9.0;

type Hero<'w, 's> = Query<'w, 's, (Entity, &'static Body, Option<&'static Seated>), With<Player>>;

type Traffic<'w, 's> =
    Query<'w, 's, (Entity, &'static Body, &'static Vehicle, &'static mut Track, &'static Owner, Option<&'static mut Scared>)>;
type Scenes<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Body,
        &'static mut Vehicle,
        &'static mut Pedals,
        &'static mut Motion,
        &'static mut Track,
        &'static Owner,
        &'static mut Scared,
    ),
>;

/// Is the player's gun on it?
fn aimed(held: Option<&Held>, view: Option<&View>, hero: &Body, at: Vec3) -> bool {
    let (Some(held), Some(view)) = (held, view) else { return false };
    if !held.aiming || held.weapon.is_empty() || hero.at.distance(at) > AIM_REACH {
        return false;
    }
    let way = at + Vec3::Y * 0.9 - view.eye;
    let along = way.dot(view.forward);
    along > 0.0 && (way - view.forward * along).length() < AIM_WIDTH
}

pub(super) fn frighten(
    mut commands: Commands,
    clock: Res<Clock>,
    held: Option<Res<Held>>,
    view: Option<Res<View>>,
    hero: Hero,
    mut alarms: MessageReader<Alarm>,
    mut cars: Traffic,
    people: Query<&Person, Without<Player>>,
    mut hurry: MessageWriter<Hurry>,
    mut release: MessageWriter<Release>,
) {
    let Ok((me, hero, _)) = hero.single() else { return };
    let now = clock.seconds;
    let shots: Vec<Vec3> = alarms.read().filter(|a| a.kind == AlarmKind::Gunshot).map(|a| a.at).collect();
    let mut scenes = cars.iter().filter(|c| c.5.is_some()).count();
    for (id, body, car, mut track, owner, scared) in &mut cars {
        let rammed = track.rammed.take().filter(|(speed, by)| *speed >= RAM && *by == me);
        if shots.iter().any(|at| at.distance(body.at) < SHOT_REACH) {
            track.shot_at = Some(now);
        }
        let shot = track.shot_at.is_some_and(|t| now - t < 0.5);
        let fright = if shot {
            Fright::Shot
        } else if aimed(held.as_deref(), view.as_deref(), hero, body.at) {
            Fright::Aimed
        } else if rammed.is_some() {
            Fright::Rammed
        } else {
            continue;
        };
        let Some((driver, person)) = car.seats[0].and_then(|d| people.get(d).ok().map(|p| (d, p))) else { continue };
        if person.role != Role::Civilian {
            continue;
        }
        if let Some(mut scared) = scared {
            scared.scene.frighten(person.seed, fright);
            continue;
        }
        if owner.0 != TRAFFIC || now < track.calm_until {
            continue;
        }
        track.calm_until = now + f64::from(HURRY);
        match answer(person.seed, fright) {
            Answer::Floor => {
                hurry.write(Hurry { car: id, seconds: HURRY });
            }
            // When too much is going on already, everybody else just gets away.
            _ if scenes >= MOST => {
                hurry.write(Hurry { car: id, seconds: HURRY });
            }
            other => {
                scenes += 1;
                release.write(Release { entity: id, to: VEHICLES });
                commands.entity(id).try_insert(Scared { scene: Scene::new(other), driver });
            }
        }
    }
}

pub(super) fn act(
    mut commands: Commands,
    clock: Res<Clock>,
    held: Option<Res<Held>>,
    view: Option<Res<View>>,
    hero: Hero,
    mut cars: Scenes,
    mut acts: Query<&mut Act>,
    mut hurry: MessageWriter<Hurry>,
    mut out: Out,
) {
    let Ok((_, hero, seated)) = hero.single() else { return };
    for (id, body, mut car, mut pedals, mut motion, mut track, owner, mut scared) in &mut cars {
        // Pulled out, shot, or somebody else took the car.
        if car.seats[0] != Some(scared.driver) {
            commands.entity(id).remove::<Scared>();
            car.horn = false;
            track.left = true;
            continue;
        }
        // Core hands the car over in a moment.
        if owner.0 != VEHICLES {
            continue;
        }
        motion.set_if_neq(Motion::Free);
        let speed = body.velocity.length();
        let recent = track.shot_at.is_some_and(|t| clock.seconds - t < 1.0);
        let sense = Sense {
            speed,
            threat: recent || aimed(held.as_deref(), view.as_deref(), hero, body.at),
            player: hero.at.distance(body.at),
            player_on_foot: seated.is_none(),
        };
        let order = scared.scene.step(sense, clock.dt);
        *pedals = Pedals { drive: if order.brake && speed > 1.0 { -1.0 } else { 0.0 }, steer: 0.0, handbrake: speed <= 1.0 };
        if car.horn != order.horn {
            car.horn = order.horn;
        }
        if let Ok(mut act) = acts.get_mut(scared.driver) {
            act.set_if_neq(if order.hands_up { Act::HandsUp } else { Act::Sit });
        }
        let Some(end) = order.end else { continue };
        commands.entity(id).remove::<Scared>();
        car.horn = false;
        match end {
            End::Ran => {
                for who in car.seats.iter().flatten() {
                    out.get_out.write(GetOut { who: *who, dive: false });
                    out.release.write(Release { entity: *who, to: PEOPLE });
                }
                *pedals = Pedals { handbrake: true, ..default() };
                track.left = true;
            }
            End::DriveOn(fast) => {
                track.calm_until = clock.seconds + f64::from(HURRY);
                out.release.write(Release { entity: id, to: TRAFFIC });
                if fast {
                    hurry.write(Hurry { car: id, seconds: HURRY });
                }
            }
        }
    }
}
