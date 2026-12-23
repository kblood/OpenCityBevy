//! Every shot of the frame, once the bodies have moved.

use super::{
    aboard::{aboard, own},
    *,
};
use crate::{
    aim,
    arsenal::{self, Load},
    driveby,
    health::Part,
    trace::{CHEST, Hit, Scene, Struck, forward},
    weapons::{Trigger, scatter},
};

/// How much of a hit by the police or a criminal the player feels, on foot and in a car.
const PLAYER_SHARE: f32 = 0.21;
const IN_CAR: f32 = 0.7;
/// A gun held out blind.
const BLIND_SPREAD: f32 = 3.5;

/// The spread of somebody who is not the player, in radians: the distance, the target's speed, and shots already fired at it.
fn spread(distance: f32, target_speed: f32, shots: u32, skill: f32) -> f32 {
    let degrees = (1.0 + 0.16 * distance + 2.0 * target_speed.min(4.0)) * (1.0 - 0.07 * shots as f32).max(0.8);
    degrees.to_radians() * (1.5 - skill)
}

#[derive(Default)]
struct Harmed {
    amount: f32,
    push: Vec3,
    at: Vec3,
}

pub fn shoot(
    clock: Res<Clock>,
    town: Res<Town>,
    view: Res<View>,
    help: Res<AimHelp>,
    mut folk: Folk,
    cars: Cars,
    mut luck: ResMut<Luck>,
    mut out: Out,
) {
    let now = clock.seconds;
    let mut shooters = vec![];
    for mut p in &mut folk {
        let Some(gun) = p.fight.arms.gun() else { continue };
        let at = p.body.at;
        let f = &mut *p.fight;
        f.recoil.settle(gun, clock.dt);
        if let Some(c) = f.arms.held_mut()
            && c.rounds.reloading()
            && c.rounds.update(gun, now) > 0
        {
            out.sound(if gun.by_round { "shell_in" } else { "reload_in" }, at, 0.6);
        }
        if f.trigger.is_some() {
            shooters.push(p.id);
        }
    }
    if shooters.is_empty() {
        return;
    }
    let bodies = all_cars(&cars);
    let people = everybody(&folk, &bodies, now);
    let scene = Scene { solids: &town.solids, people: &people, cars: &bodies };
    for id in shooters {
        let Ok(me) = folk.get(id) else { continue };
        let (at, role, player, skill) = (me.body.at, me.person.role, me.player, me.fight.order.map_or(0.5, |o| o.skill));
        let (blind, aim_at, foe, shots) = (me.fight.blind, me.fight.aim_at, me.fight.foe, me.fight.shots);
        // In a car: how fast the target goes as seen from there.
        let ride = aboard(me.seated, me.body, &cars);
        let drift = ride.map_or(Vec3::ZERO, |r| r.velocity);
        let foe_speed = foe.and_then(|w| folk.get(w).ok()).map_or(0.0, |t| (t.body.velocity - drift).length());
        let foe_car = foe.and_then(|foe| people.iter().find(|p| p.id == foe)).and_then(|p| p.car);
        let own = own(id, ride.map(|r| r.car), &people);
        let Some(gun) = me.fight.arms.gun() else { continue };
        let chest = ride.map_or(at + Vec3::Y * CHEST, |r| r.seat.shoulder());
        // Out of the window, unless a wall or another car is right beside it.
        let window = ride.map(|r| r.seat.muzzle()).filter(|m| scene.clear(&own, chest, *m, None));
        let start = blind.or(window).unwrap_or(chest);

        // Where the shot goes, before the spread.
        let way = if player {
            let ahead = view.forward.normalize_or(forward(me.body.yaw));
            if blind.is_some() {
                ahead
            } else {
                // What the view points at, looking past the player's own back; then from the chest to there.
                let eye = view.eye + ahead * (chest - view.eye).dot(ahead).max(0.0);
                // With one eye on the road the help is twice as strong.
                let magnet = if ride.is_some() { (help.0.magnet * 2.0).min(1.0) } else { help.0.magnet };
                let help = aim::Help { magnet, ..help.0 };
                let bent = aim::bend(eye, ahead, gun.range, help, &super::orders::targets(&scene, &own, eye, gun.range));
                let mark = scene.shoot(&own, eye, bent, gun.range).at;
                let way = (mark - start).normalize_or(ahead);
                match &ride {
                    None => way,
                    Some(r) => {
                        let Some(way) = r.seat.aim(way) else {
                            if let Ok(mut me) = folk.get_mut(id) {
                                me.fight.trigger = None;
                            }
                            continue;
                        };
                        way
                    }
                }
            }
        } else {
            let Some(target) = aim_at else { continue };
            // Never through a wall or somebody else. The door of the car the target sits in is worth a shot.
            let open = |to: Option<Entity>| scene.clear(&own, start, target, to);
            if !(open(foe) || foe_car.is_some() && open(foe_car)) {
                let way = target - start;
                let hit = scene.shoot(&own, start, way.normalize_or(Vec3::Z), way.length());
                let _ = std::io::Write::write_fmt(
                    &mut std::io::stderr(),
                    format_args!(
                        "DROP {id} {role:?} from {start:.1} to {target:.1} foe {foe:?} hit {:?} at {:.1} after {:.1} of {:.1}\n",
                        hit.what,
                        hit.at,
                        hit.distance,
                        way.length()
                    ),
                );
                if let Ok(mut me) = folk.get_mut(id) {
                    me.fight.trigger = None;
                }
                continue;
            }
            (target - start).normalize_or(Vec3::Z)
        };

        let Ok(mut me) = folk.get_mut(id) else { continue };
        let f = &mut *me.fight;
        let fresh = f.trigger.take().unwrap_or(false);
        let raised = f.raised;
        let Some(c) = f.arms.held_mut() else { continue };
        if !player {
            c.rounds.add(gun, gun.magazine);
        }
        let empty_before = c.rounds.loaded == 0;
        let load = arsenal::load(c.weapon.id);
        match c.rounds.trigger(gun, now, fresh) {
            Trigger::Waiting => {
                // An automatic held on an empty magazine changes it by itself.
                if empty_before && !c.rounds.reloading() && c.rounds.reload(gun, now) {
                    out.sound("reload_out", at, 0.6);
                }
                continue;
            }
            Trigger::Dry => {
                f.press_until = 0.0;
                let sound = if c.rounds.reload(gun, now) { "reload_out" } else { "dry_fire" };
                out.sound(sound, at, 0.6);
                continue;
            }
            Trigger::Fired => {}
        }
        f.press_until = 0.0;
        f.last_shot = now;
        f.shots = f.shots.wrapping_add(1);
        let wide = if player {
            f.recoil.spread(gun, if raised > 0.9 { 1.0 } else { 0.0 }) * if blind.is_some() { BLIND_SPREAD } else { 1.0 }
        } else {
            let distance = aim_at.map_or(10.0, |a| a.distance(start));
            // The two darts of a stunner fly apart only a little, or it would be no warning but a lottery.
            let sure = if load == Load::Stun { 0.35 } else { 1.0 };
            (spread(distance, foe_speed, shots % 8, skill) * sure).max(gun.aimed)
        };
        let wide = ride.map_or(wide, |r| driveby::spread(wide, r.velocity.length(), f.shake.now, r.seat.seat == 0));
        let (kick, kick_side) = f.recoil.shot(gun, luck.0.unit());
        if player {
            let more = if blind.is_some() { 1.5 } else { 1.0 };
            out.turn.write(TurnView { yaw: kick_side * more, pitch: kick * more });
        }
        let tell = answers_to_the_law(role) && load != Load::Stun && now - f.shot_told_at > 1.0;
        if tell {
            f.shot_told_at = now;
        }

        // The pellets; what they do to one person counts as one hit.
        let muzzle = if blind.is_some() || ride.is_some() { start } else { chest + way * 0.5 };
        let mut people_hit: Vec<(Entity, Harmed)> = vec![];
        let mut cars_hit: Vec<(Entity, f32, Vec3)> = vec![];
        let mut first: Option<Hit<Entity>> = None;
        let flying = if let Load::Flies(thing) = load { Some(thing) } else { None };
        if let Some(thing) = flying {
            let velocity = scatter(way, wide, luck.0.unit(), luck.0.unit()) * thing.ways().speed;
            out.launch.write(super::throw::Launch {
                thing,
                at: start,
                velocity,
                by: id,
                own: ride.map(|r| r.car),
                harm: gun.damage,
                fuse: None,
                mark: None,
            });
        }
        let pellets = if flying.is_some() { 0 } else { gun.pellets };
        for pellet in 0..pellets {
            let flies = scatter(way, wide, luck.0.unit(), luck.0.unit());
            let hit = scene.shoot(&own, start, flies, gun.range);
            let amount = gun.damage_at(hit.distance);
            if let Struck::Car(car) = hit.what {
                add(&mut cars_hit, car, amount, hit.at);
            } else if let Some(car) = hit.through {
                add(&mut cars_hit, car, amount * 0.3, hit.at);
            }
            if let Struck::Person(who, part) = hit.what {
                let i = people_hit.iter().position(|(e, _)| *e == who).unwrap_or_else(|| {
                    people_hit.push((who, Harmed::default()));
                    people_hit.len() - 1
                });
                let harm = &mut people_hit[i].1;
                harm.amount += amount * Part::damage(part);
                harm.push += flies * gun.push * part.balance();
                harm.at = hit.at;
            }
            if pellet < 3 {
                out.effect(Fx::Tracer, muzzle, hit.at - muzzle, 1.0);
                match hit.what {
                    Struck::Wall => out.effect(Fx::Dust, hit.at, -flies, 0.35),
                    Struck::Car(_) => out.effect(Fx::Spark, hit.at, -flies, 0.35),
                    Struck::Person(..) | Struck::Nothing => {}
                }
            }
            first.get_or_insert(hit);
        }
        for (car, amount, at) in cars_hit.into_iter().filter(|c| c.1 > 0.0) {
            out.car.write(ShotCar { car, by: Some(id), amount, at, way });
        }
        for (who, harm) in &people_hit {
            let (mut amount, mut push) = (harm.amount, harm.push);
            if let Ok(victim) = folk.get(*who)
                && victim.player
            {
                amount *= PLAYER_SHARE * if victim.seated.is_some() { IN_CAR } else { 1.0 };
                if load == Load::Stun && victim.body.at.y > at.y + crate::foes::UP {
                    push = way.with_y(0.0).normalize_or_zero() * -crate::foes::TOPPLES;
                }
            }
            out.hurt.write(Hurt { who: *who, by: Some(id), amount, how: Harm::Shot, at: harm.at, push });
            if load == Load::Stun
                && let Ok(mut victim) = folk.get_mut(*who)
            {
                out.effect(Fx::Spark, harm.at, -way, 0.3);
                let seconds = if victim.player { crate::foes::PLAYER_LIES } else { arsenal::STUNS };
                victim.fight.sleep_until(now + seconds);
                victim.fight.drop_everything(now + seconds);
            }
        }
        // What flies has not hit anything yet: nobody is to look at the end of its range.
        let to = first.map_or(if flying.is_some() { muzzle + way } else { start + way * gun.range }, |h| h.at);
        out.fired.write(Fired { by: id, from: muzzle, to, hit: people_hit.first().map(|(who, _)| *who) });
        out.effect(Fx::Muzzle, muzzle, way, if gun.pellets > 1 { 1.4 } else { 1.0 });
        out.alarm.write(Alarm { at, kind: AlarmKind::Gunshot, by: Some(id), reach: gun.loud });
        if tell {
            out.crime.write(Crime { kind: CrimeKind::ShotFired, by: id, victim: None, at });
        }
    }
}

fn add(list: &mut Vec<(Entity, f32, Vec3)>, car: Entity, amount: f32, at: Vec3) {
    if let Some(have) = list.iter_mut().find(|c| c.0 == car) {
        have.1 += amount;
    } else {
        list.push((car, amount, at));
    }
}

#[test]
fn a_running_target_far_away_is_hard_to_hit() {
    assert!(spread(5.0, 0.0, 0, 0.5) < 0.04);
    assert!(spread(30.0, 4.0, 0, 0.5) > 3.0 * spread(8.0, 0.0, 4, 0.5));
    assert!(spread(20.0, 0.0, 0, 1.0) < spread(20.0, 0.0, 0, 0.0));
}
