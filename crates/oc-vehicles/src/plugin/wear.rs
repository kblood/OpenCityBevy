//! Damage to vehicles, fire, blasts, and what becomes of wrecks.

use super::*;
use crate::{
    bike::{Bike, Fall},
    blast,
    damage::{News, Stage},
    facts::Facts,
};

/// Seconds a wreck and a broken-down car stay, how long nobody may have looked, and how far away the player must be.
const WRECK_STAYS: f32 = 60.0;
const CAR_STAYS: f32 = 20.0;
const UNSEEN: f32 = 3.0;
const FAR: f32 = 40.0;
/// Smoke and flames are only made this near.
const EFFECTS: f32 = 130.0;
/// The owner of the tow trucks.
const RESCUE: &str = "rescue";

/// New vehicles get their damage; a `shape` below 1 is a used car. Boats leak instead of burning, and see to it themselves;
/// horses do neither. On a bicycle there is nothing that burns, leaks or splinters: it has no damage, only a rider to lose.
pub(super) fn fit(mut commands: Commands, mut cars: Query<(Entity, &mut Vehicle, Option<&OffRoad>), (Without<Damage>, Without<Track>)>) {
    for (id, mut car, _) in cars.iter_mut().filter(|c| !matches!(c.2, Some(OffRoad::Boat | OffRoad::Horse))) {
        if car.shape <= 0.0 {
            car.shape = 1.0;
        }
        let track = Track { shape: car.shape, ..default() };
        if car.pedalled() {
            commands.entity(id).try_insert((Handling::default(), track));
            continue;
        }
        let damage = Damage::used(facts::of(&car.model), car.shape);
        commands.entity(id).try_insert((damage, Handling::default(), track));
    }
}

type Cars<'w, 's> = Query<'w, 's, (Entity, &'static Body, &'static Vehicle, &'static mut Damage, &'static mut Track)>;

fn tell(news: &[News], body: &Body, out: &mut Out) {
    for n in news {
        match *n {
            News::Glass(at) => {
                let at = outside(body, at);
                out.effect(Fx::Glass, at, Vec3::Y, 1.0);
                out.sound("glass_large", at, 0.7, 1.1);
            }
            News::Lamp(at) => out.effect(Fx::Glass, outside(body, at), Vec3::Y, 0.4),
            News::Tyre(at) => {
                let at = outside(body, at);
                out.effect(Fx::Dust, at, Vec3::Y, 0.6);
                out.sound("tyre_burst", at, 0.9, 1.0);
            }
            News::Leaking => out.sound("metal_light", body.at, 0.5, 1.4),
            News::Fire => out.sound("fire_start", body.at, 0.9, 1.0),
            News::Exploded => {}
        }
    }
}

/// Where a contact point lies on the body, and the direction into it.
fn face(facts: &Facts, p: Vec3) -> (Vec3, Vec3) {
    let half = facts.half();
    let (x, z) = (p.x, p.z - facts.middle());
    let way = if x.abs() / half.x > z.abs() / half.z { Vec3::new(-x.signum(), 0.0, 0.0) } else { Vec3::new(0.0, 0.0, -z.signum()) };
    let y = p.y.clamp(facts.belly + 0.15, facts.belt.max(facts.belly + 0.2));
    (Vec3::new(x.clamp(-half.x, half.x), y, z.clamp(-half.z, half.z) + facts.middle()), way)
}

pub(super) fn crashes(mut crashes: MessageReader<Crash>, mut cars: Cars, players: Query<(), With<Player>>, mut out: Out) {
    for crash in crashes.read() {
        let look = |cars: &Cars, id: Entity| cars.get(id).ok().map(|(_, _, v, _, _)| (facts::of(&v.model), v.seats[0]));
        let Some((own, own_driver)) = look(&cars, crash.car) else { continue };
        let other = crash.other.and_then(|id| look(&cars, id).map(|o| (id, o)));
        // Both feel the same push; the lighter one changes its speed more.
        let share = |me: &Facts, it: Option<&Facts>| it.map_or(1.0, |it| it.mass / (it.mass + me.mass));
        let mut one = |id: Entity, facts: &Facts, share: f32, from: Option<Entity>| {
            let Ok((_, body, _, mut damage, mut track)) = cars.get_mut(id) else { return };
            let (at, way) = face(facts, inside(body, crash.at));
            // A wall takes all of the speed, an equal car half of it.
            let news = damage.crash(facts, at, way, crash.speed * share);
            bevy::log::info!(
                "PROBE crash {id} by {from:?} speed {:.1} share {share:.2} way {way:.1} health {:.2} engine {:.2} stage {:?} news {news:?}",
                crash.speed,
                damage.health,
                damage.engine,
                damage.stage
            );
            if let Some(by) = from {
                track.by = Some(by);
                if players.contains(by) {
                    track.rammed = Some((crash.speed, by));
                }
            }
            tell(&news, body, &mut out);
        };
        one(crash.car, own, share(own, other.map(|(_, (f, _))| f)), other.and_then(|(_, (_, d))| d).or(own_driver));
        if let Some((id, (facts, driver))) = other {
            one(id, facts, share(facts, Some(own)), own_driver.or(driver));
        }
        if crash.speed > 6.0 {
            out.alarm.write(Alarm { at: crash.at, kind: AlarmKind::Crash, by: own_driver, reach: 20.0 + crash.speed });
        }
    }
}

pub(super) fn shots(clock: Res<Clock>, mut hits: MessageReader<HitCar>, mut cars: Cars, players: Query<(), With<Player>>, mut out: Out) {
    for hit in hits.read() {
        let Ok((_, body, car, mut damage, mut track)) = cars.get_mut(hit.car) else { continue };
        let turn = Quat::from_rotation_y(-body.yaw);
        let news = damage.shot(facts::of(&car.model), inside(body, hit.at), turn * hit.way, hit.amount);
        bevy::log::info!(
            "PROBE shot {} by {:?} amount {:.0} health {:.2} engine {:.2} stage {:?} news {news:?}",
            hit.car,
            hit.by,
            hit.amount,
            damage.health,
            damage.engine,
            damage.stage
        );
        tell(&news, body, &mut out);
        out.effect(Fx::Spark, hit.at, -hit.way, 0.5);
        track.shot_at = Some(clock.seconds);
        track.by = hit.by.or(track.by);
        let Some(by) = hit.by.filter(|by| players.contains(*by) && car.keeper != Keeper::Player) else { continue };
        if track.told_at.is_none_or(|t| clock.seconds - t > 10.0) {
            track.told_at = Some(clock.seconds);
            out.crime.write(Crime { kind: CrimeKind::Damage, by, victim: car.seats[0], at: body.at });
        }
    }
}

type Folk<'w, 's> = Query<'w, 's, (Entity, &'static Body, Has<Player>, Option<&'static Seated>), (With<Person>, Without<Dead>)>;

pub(super) fn blasts(
    town: Res<Town>,
    mut blasts: MessageReader<Blast>,
    mut of_cars: MessageReader<CarBlast>,
    clock: Res<Clock>,
    mut cars: Cars,
    folk: Folk,
    players: Query<(), With<Player>>,
    things: Option<ResMut<street::Things>>,
    mut out: Out,
    mut solids: MessageWriter<ChangeSolids>,
) {
    let mut things = things;
    let of_cars: Vec<CarBlast> = of_cars.read().copied().collect();
    for (b, id) in blasts.read_with_id() {
        let middle = b.at + Vec3::Y * 0.5;
        out.effect(Fx::Blast, b.at, Vec3::Y, b.size);
        out.sound("explosion", b.at, 1.0, 1.0 / b.size.clamp(0.5, 1.5).sqrt());
        out.alarm.write(Alarm { at: b.at, kind: AlarmKind::Blast, by: b.by, reach: 140.0 });
        let mut near_cars = Vec::new();
        for (id, body, car, damage, _) in &cars {
            let facts = facts::of(&car.model);
            // From the skin of the car, not its middle.
            let local = inside(body, b.at);
            let half = facts.half();
            let near = Vec3::new(local.x.clamp(-half.x, half.x), local.y, local.z.clamp(facts.z[0], facts.z[1]));
            let mut f = blast::strength(local.distance(near), b.size);
            if f <= 0.0 || damage.stage == Stage::Wreck {
                continue;
            }
            f *= blast::passes(&town.solids, middle, body.at + Vec3::Y, blast::sheltered);
            if f <= 0.0 {
                continue;
            }
            near_cars.push((id, local, f, damage.catches(facts, f)));
        }
        // The nearest burn first. A car's blast lights only as many as its chain has left; any other lights all it can.
        near_cars.sort_by(|a, b| b.2.total_cmp(&a.2));
        let limit = of_cars.iter().find(|c| c.blast == id).map(|c| c.sparks);
        let could = near_cars.iter().filter(|c| c.3).count();
        let fires = limit.map_or(could, |n| could.min(n.into()));
        let left = limit.map_or(blast::SPARKS, |n| n - fires as u8);
        let mut lit = 0;
        // What the player threw or fired at cars is a crime as shots at them are, one for each blast. A burning car's own is not.
        let mut culprit = b.by.filter(|by| limit.is_none() && players.contains(*by));
        for (id, local, f, catches) in near_cars {
            let Ok((_, body, car, mut damage, mut track)) = cars.get_mut(id) else { continue };
            let facts = facts::of(&car.model);
            let sparks = (catches && lit < fires).then(|| blast::share(left, fires, lit));
            lit += usize::from(sparks.is_some());
            let news = if limit.is_some() {
                damage.blast_of_car(facts, local, f, sparks)
            } else {
                let news = damage.blast(facts, local, f);
                if news.contains(&News::Fire) {
                    damage.sparks = sparks.unwrap_or(0);
                }
                news
            };
            tell(&news, body, &mut out);
            track.by = b.by.or(track.by);
            if f >= blast::BREAKS
                && car.keeper != Keeper::Player
                && let Some(by) = culprit.take()
            {
                track.told_at = Some(clock.seconds);
                out.crime.write(Crime { kind: CrimeKind::Damage, by, victim: car.seats[0], at: body.at });
            }
            out.shove.write(Shove { who: id, change: blast::throw(b.at, body.at, f, Some(facts.mass)), spin: 0.0 });
        }
        for (who, body, player, seated) in &folk {
            let at = body.at + Vec3::Y;
            let mut f = blast::strength(at.distance(middle), b.size);
            if f <= 0.0 {
                continue;
            }
            f *= blast::passes(&town.solids, middle, at, blast::covered);
            if f <= 0.0 {
                continue;
            }
            // The metal of a car takes half.
            if seated.is_some() {
                f *= 0.5;
            }
            let amount = f * if player { blast::HURTS_PLAYER } else { blast::HURTS };
            let way = (flat(body.at) - flat(b.at)).normalize_or(Vec2::Y);
            let push = Vec3::new(way.x, 0.45, way.y) * (8.0 + 40.0 * f);
            out.hurt.write(Hurt { who, by: b.by, amount, how: Harm::Blast, at, push });
        }
        if let Some(things) = &mut things {
            things.blast(b, &mut solids);
        }
    }
}

/// Riders who came off their bike.
pub(super) fn falls(mut bikes: Query<(&Bike, &Body, &Vehicle, &mut Track)>, mut out: Out) {
    for (bike, body, car, mut track) in &mut bikes {
        let speed = track.speed.max(body.velocity.length());
        if bike.fall.is_some() && !track.thrown {
            for who in car.seats.iter().flatten() {
                let amount = match bike.fall {
                    Some(Fall::Hit) => (speed - 4.0) * 3.0,
                    _ => (speed - 3.0) * 1.6,
                };
                out.get_out.write(GetOut { who: *who, dive: true });
                let push = body.velocity * 1.5 + Vec3::Y * 4.0;
                out.hurt.write(Hurt { who: *who, by: None, amount: amount.clamp(2.0, 90.0), how: Harm::Fall, at: body.at, push });
            }
        }
        track.thrown = bike.fall.is_some();
        if car.pedalled() {
            // The others hear of their speed with their damage.
            track.speed = body.velocity.length();
        }
    }
}

/// Smoke, fire, the blast at its end, and how the car drives now.
pub(super) fn burn(
    clock: Res<Clock>,
    view: Option<Res<View>>,
    mut ticks: Local<u32>,
    mut cars: Query<(Entity, &Body, &mut Vehicle, &mut Damage, &mut Handling, &mut Track, &Owner)>,
    players: Query<(), With<Player>>,
    mut explosions: MessageWriter<Blast>,
    mut of_cars: MessageWriter<CarBlast>,
    mut out: Out,
) {
    let dt = clock.dt;
    if dt <= 0.0 {
        return;
    }
    *ticks = ticks.wrapping_add(1);
    let eye = view.map_or(Vec3::ZERO, |v| v.eye);
    for (id, body, mut car, mut damage, mut handling, mut track, owner) in &mut cars {
        let facts = facts::of(&car.model);
        if car.shape > track.shape + 0.005 {
            // Somebody repaired it, or set how used it is.
            let version = damage.version + 1;
            *damage = Damage::used(facts, car.shape);
            damage.version = version;
            track.shape = car.shape;
            (track.idle, track.left) = (0.0, false);
        }
        track.speed = body.velocity.length();
        let damage = damage.bypass_change_detection();
        let news = damage.step(facts, track.speed, dt);
        tell(&news, body, &mut out);
        handling.set_if_neq(damage.handling(facts, *ticks));

        let engine = outside(body, facts.engine);
        track.puff -= dt;
        if track.puff <= 0.0 && damage.stage > Stage::Clean && eye.distance(body.at) < EFFECTS {
            let up = Vec3::Y * 1.6 + body.velocity * 0.4;
            match damage.stage {
                Stage::Light => out.effect(Fx::Smoke, engine, up, 0.5),
                Stage::Dark => out.effect(Fx::Smoke, engine, up, 1.0),
                Stage::Fire => {
                    out.effect(Fx::Flame, engine, up, 1.0);
                    out.effect(Fx::Smoke, engine + Vec3::Y * 0.6, up, 1.4);
                }
                // A wreck burns on for a while, and smokes for longer.
                _ if track.idle < 10.0 => out.effect(Fx::Flame, engine, up, 0.7),
                _ if track.idle < 40.0 => out.effect(Fx::Smoke, engine, up, 0.9),
                _ => {}
            }
            track.puff = if damage.stage == Stage::Fire { 0.12 } else { 0.28 };
        }
        if damage.leaking() && (*ticks).is_multiple_of(24) && eye.distance(body.at) < 40.0 {
            out.effect(Fx::Splash, outside(body, facts.tank), Vec3::NEG_Y, 0.15);
        }

        if track.left && car.seats.iter().flatten().any(|w| players.contains(*w)) {
            // Taken by the player after all.
            (track.left, track.idle) = (false, 0.0);
        }
        let exploded = news.contains(&News::Exploded);
        if exploded {
            let blast = explosions.write(Blast { at: body.at + Vec3::Y * 0.6, by: track.by, size: 1.0 });
            of_cars.write(CarBlast { blast, sparks: damage.sparks });
            // It hops on the spot, and whoever is inside is thrown out.
            out.shove.write(Shove { who: id, change: Vec3::Y * 3.2, spin: 0.0 });
            for who in car.seats.iter().flatten() {
                let amount = if players.contains(*who) { blast::HURTS_PLAYER } else { blast::HURTS };
                out.get_out.write(GetOut { who: *who, dive: true });
                out.hurt.write(Hurt { who: *who, by: track.by, amount, how: Harm::Blast, at: engine, push: Vec3::Y * 30.0 });
            }
            (track.idle, track.left) = (0.0, false);
            (car.lights, car.siren, car.horn, car.blinker) = (false, false, false, 0);
        }
        // Nobody stays in a burning or a dead car but the player.
        let give_up = damage.on_fire() || damage.dead() && track.speed < 1.0;
        if give_up && !exploded && !track.left && car.seats.iter().flatten().any(|w| !players.contains(*w)) {
            for who in car.seats.iter().flatten().filter(|w| !players.contains(**w)) {
                out.get_out.write(GetOut { who: *who, dive: track.speed > 4.0 });
                if owner.0 == TRAFFIC || owner.0 == VEHICLES {
                    out.release.write(Release { entity: *who, to: PEOPLE });
                }
            }
            track.left = true;
        }
        if damage.dead() || track.left {
            // Wrecks are ours whoever made the car. A dead car goes only when it was traffic: others may still want theirs.
            let ours = damage.stage == Stage::Wreck || owner.0 == TRAFFIC;
            // The tow truck keeps what hangs on its hook.
            if ours && owner.0 != VEHICLES && owner.0 != RESCUE {
                out.release.write(Release { entity: id, to: VEHICLES });
            }
            track.idle += dt;
        }
        let shape = damage.shape();
        if (car.shape - shape).abs() > 0.001 || car.on_fire != damage.on_fire() {
            (car.shape, car.on_fire) = (shape, damage.on_fire());
        }
        track.shape = car.shape;
    }
}

/// Takes wrecks and empty broken cars away while nobody looks and no tow truck comes for them.
pub(super) fn tow(
    mut commands: Commands,
    clock: Res<Clock>,
    view: Option<Res<View>>,
    player: Query<&Body, With<Player>>,
    mut fetched: MessageReader<Fetched>,
    mut cars: Query<(Entity, &Body, &Vehicle, &Damage, &mut Track, &Owner)>,
) {
    let fetched: Vec<Entity> = fetched.read().map(|f| f.car).collect();
    let (Some(view), Ok(player)) = (view, player.single()) else { return };
    for (id, body, car, damage, mut track, owner) in &mut cars {
        if owner.0 != VEHICLES || !(track.left || damage.dead()) {
            continue;
        }
        track.unseen = if seen(&view, body.at) || fetched.contains(&id) { 0.0 } else { track.unseen + clock.dt };
        let stays = if damage.stage == Stage::Wreck { WRECK_STAYS } else { CAR_STAYS };
        let empty = car.seats.iter().all(Option::is_none);
        let kept = damage.stage != Stage::Wreck && matches!(car.keeper, Keeper::Player | Keeper::Story);
        if empty && !kept && track.idle > stays && track.unseen > UNSEEN && body.at.distance(player.at) > FAR {
            commands.entity(id).despawn();
        }
    }
}
