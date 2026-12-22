//! Every shot of the frame, once the bodies have moved.

use super::*;
use crate::{
    aim,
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
    let cars = all_cars(&cars);
    let people = everybody(&folk, &cars, now);
    let scene = Scene { solids: &town.solids, people: &people, cars: &cars };
    for id in shooters {
        let speed_of = |who: Option<Entity>| who.and_then(|w| folk.get(w).ok()).map_or(0.0, |t| t.body.velocity.length());
        let Ok(me) = folk.get(id) else { continue };
        let (at, role, player, skill) = (me.body.at, me.person.role, me.player, me.fight.order.map_or(0.5, |o| o.skill));
        let (blind, aim_at, foe, shots) = (me.fight.blind, me.fight.aim_at, me.fight.foe, me.fight.shots);
        let foe_speed = speed_of(foe);
        let Some(gun) = me.fight.arms.gun() else { continue };
        let chest = at + Vec3::Y * CHEST;
        let start = blind.unwrap_or(chest);

        // Where the shot goes, before the spread.
        let way = if player {
            let ahead = view.forward.normalize_or(forward(me.body.yaw));
            if blind.is_some() {
                ahead
            } else {
                // What the view points at, looking past the player's own back; then from the chest to there.
                let eye = view.eye + ahead * (chest - view.eye).dot(ahead).max(0.0);
                let bent = aim::bend(eye, ahead, gun.range, help.0, &super::orders::targets(&scene, id, eye, gun.range));
                let mark = scene.shoot(&[id], eye, bent, gun.range).at;
                (mark - start).normalize_or(ahead)
            }
        } else {
            let Some(target) = aim_at else { continue };
            // Never through a wall or somebody else.
            if !scene.clear(&[id], start, target, foe) {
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
            spread(distance, foe_speed, shots % 8, skill).max(gun.aimed)
        };
        let (kick, kick_side) = f.recoil.shot(gun, luck.0.unit());
        if player {
            let more = if blind.is_some() { 1.5 } else { 1.0 };
            out.turn.write(TurnView { yaw: kick_side * more, pitch: kick * more });
        }
        let tell = answers_to_the_law(role) && now - f.shot_told_at > 1.0;
        if tell {
            f.shot_told_at = now;
        }

        // The pellets; what they do to one person counts as one hit.
        let muzzle = if blind.is_some() { start } else { chest + way * 0.5 };
        let mut people_hit: Vec<(Entity, Harmed)> = vec![];
        let mut cars_hit: Vec<(Entity, f32, Vec3)> = vec![];
        let mut first: Option<Hit<Entity>> = None;
        for pellet in 0..gun.pellets {
            let flies = scatter(way, wide, luck.0.unit(), luck.0.unit());
            let hit = scene.shoot(&[id], start, flies, gun.range);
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
        for (car, amount, at) in cars_hit {
            out.car.write(ShotCar { car, by: Some(id), amount, at, way });
        }
        for (who, harm) in &people_hit {
            let mut amount = harm.amount;
            if let Ok(victim) = folk.get(*who)
                && victim.player
            {
                amount *= PLAYER_SHARE * if victim.seated.is_some() { IN_CAR } else { 1.0 };
            }
            out.hurt.write(Hurt { who: *who, by: Some(id), amount, how: Harm::Shot, at: harm.at, push: harm.push });
        }
        let to = first.map_or(start + way * gun.range, |h| h.at);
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
