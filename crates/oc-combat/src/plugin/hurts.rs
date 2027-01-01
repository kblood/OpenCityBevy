//! Accidents become [`Hurt`], and [`Hurt`] becomes lost health, falls, crimes and death.

use super::*;
use crate::{
    health::{self, Reaction},
    trace::flat,
};

const GRAVITY: f32 = 15.0;
/// The same car hurts the same person again only after this long.
const SAME_CAR: f64 = 1.0;
/// Somebody who was hit first may hit back this long without it being assault.
const DEFENCE: f64 = 30.0;

/// Another player's machine keeps it: see [`AFAR`].
fn afar(owners: &Query<&Owner>, who: Entity) -> bool {
    owners.get(who).is_ok_and(|o| o.0 == AFAR)
}

/// Cars that hit people, crashes, jumps out of a moving car and long drops. The water does its own harm. With friends, what a car does
/// to somebody is for the machine that keeps the car to say, and a fall is for the one that keeps whoever falls.
pub fn accidents(
    clock: Res<Clock>,
    mut struck: MessageReader<Struck>,
    mut crashes: MessageReader<Crash>,
    mut left: MessageReader<DivedOut>,
    mut moved: MessageReader<Teleport>,
    mut folk: Folk,
    cars: Cars,
    owners: Query<&Owner>,
    mut out: Out,
) {
    let now = clock.seconds;
    for hit in struck.read() {
        let Ok(mut p) = folk.get_mut(hit.who) else { continue };
        if p.dead.is_some() || p.seated.is_some() || afar(&owners, hit.car) {
            continue;
        }
        let Some((amount, push, lie)) = health::run_over(hit.speed) else { continue };
        if !Combatant::once(&mut p.fight.cars, hit.car, now, SAME_CAR) {
            continue;
        }
        let car = cars.get(hit.car).ok();
        let way = car.map(|(_, b, ..)| b.velocity.normalize_or_zero()).unwrap_or_default();
        p.fight.down_until = p.fight.down_until.max(now + f64::from(lie));
        p.fight.drop_everything(now + f64::from(lie));
        out.sound("hit_blunt", hit.at, 1.0);
        out.hurt.write(Hurt {
            who: hit.who,
            by: car.and_then(|(_, _, v, _)| v.seats[0]),
            amount,
            how: Harm::Car,
            at: hit.at,
            push: (way + Vec3::Y * 0.35) * push,
        });
    }
    for crash in crashes.read() {
        let amount = health::crash(crash.speed);
        let Ok((_, _, vehicle, _)) = cars.get(crash.car) else { continue };
        if amount <= 0.0 || afar(&owners, crash.car) {
            continue;
        }
        for who in vehicle.seats.iter().flatten() {
            if let Ok(mut p) = folk.get_mut(*who)
                && p.dead.is_none()
                && Combatant::once(&mut p.fight.cars, crash.car, now, SAME_CAR)
            {
                out.hurt.write(Hurt { who: *who, by: None, amount, how: Harm::Car, at: crash.at, push: Vec3::ZERO });
            }
        }
    }
    for exit in left.read() {
        let Ok(mut p) = folk.get_mut(exit.who) else { continue };
        if p.dead.is_some() || afar(&owners, exit.who) {
            continue;
        }
        let Some((amount, lie)) = health::bail_out(exit.speed) else { continue };
        p.fight.down_until = p.fight.down_until.max(now + f64::from(lie));
        // The vehicles system hurts the rider who comes off a bike.
        if !exit.bike {
            out.hurt.write(Hurt { who: exit.who, by: None, amount, how: Harm::Fall, at: p.body.at, push: Vec3::ZERO });
        }
    }
    for m in moved.read() {
        if let Ok(mut p) = folk.get_mut(m.who) {
            p.fight.fall = 0.0;
        }
    }
    for mut p in &mut folk {
        if p.dead.is_some() || afar(&owners, p.id) {
            continue;
        }
        let (at, velocity) = (p.body.at, p.body.velocity);
        let f = &mut *p.fight;
        let drop = if p.seated.is_some() { 0.0 } else { (-velocity.y).max(0.0) };
        if drop + 1.0 < f.fall {
            let amount = health::landing(f.fall, GRAVITY);
            if amount > 0.0 {
                out.sound("hit_blunt", at, 0.8);
                out.hurt.write(Hurt { who: p.id, by: None, amount, how: Harm::Fall, at, push: Vec3::ZERO });
                f.down_until = f.down_until.max(now + 1.5);
            }
            f.fall = drop;
        } else {
            f.fall = f.fall.max(drop);
        }
    }
}

pub fn suffer(
    mut commands: Commands,
    clock: Res<Clock>,
    away: Res<trip::Away>,
    mut hurts: MessageReader<Hurt>,
    mut died: MessageWriter<Died>,
    mut folk: Folk,
    mut alarms: MessageWriter<Alarm>,
    mut crimes: MessageWriter<Crime>,
    owners: Query<&Owner>,
    shielded: Query<(), With<Shielded>>,
) {
    let now = clock.seconds;
    let mut gone: Vec<Entity> = vec![];
    for h in hurts.read() {
        let by = h.by.filter(|by| *by != h.who).and_then(|by| folk.get(by).ok().map(|b| (by, b.person.role, b.body.at)));
        let Ok(mut p) = folk.get_mut(h.who) else { continue };
        if p.dead.is_some() || gone.contains(&h.who) || (p.player && away.is_away()) {
            continue;
        }
        let role = p.person.role;
        let at = p.body.at;
        let f = &mut *p.fight;
        // Another machine keeps them and takes their health off; the blow is still a crime of whoever struck it here.
        if afar(&owners, h.who) {
            if let Some((b, by_role, _)) = by.filter(|b| !afar(&owners, b.0))
                && !shielded.contains(h.who)
                && Combatant::once(&mut f.accused, b, now, 10.0)
                && let Some(kind) = crime_of(by_role, role, false, h.how, false)
            {
                crimes.write(Crime { kind, by: b, victim: Some(h.who), at });
            }
            continue;
        }
        let mut amount = h.amount;
        if let (Some((wall, share)), Some((_, _, from)), Harm::Shot) = (f.shield, by, h.how)
            && flat(from - at).normalize_or_zero().dot(-wall) > 0.2
        {
            amount *= share;
        }
        let armour_helps = !matches!(h.how, Harm::Fall | Harm::Fire);
        (p.health.now, p.health.armour) = health::take(p.health.now, p.health.armour, amount, armour_helps);
        f.hurt_at = now;
        let dead = p.health.now <= 0.0;

        if h.push != Vec3::ZERO && p.seated.is_none() {
            // Newton seconds on about 70 kg would hardly show; this is the push of the old game.
            let shove =
                if dead || f.down(now) || h.how == Harm::Car { (h.push * 0.25).clamp_length_max(9.0) } else { h.push.with_y(0.0) * 0.06 };
            p.body.velocity += shove;
        }
        if dead {
            gone.push(h.who);
            // What was in the hand; if nothing was drawn, the first gun that is holstered.
            f.fell_with = f.arms.held().or_else(|| f.arms.all().iter().find(|c| c.gun().is_some())).map(|c| (c.weapon.id, c.rounds.loaded));
            f.drop_everything(now);
            f.arms.draw(None, now);
            commands.entity(h.who).try_insert(Dead { since: now, by: h.by });
            died.write(Died { who: h.who, by: h.by, how: h.how });
            alarms.write(Alarm { at, kind: AlarmKind::Body, by: h.by, reach: 40.0 });
        } else if p.seated.is_none() {
            let footing = match h.how {
                Harm::Shot | Harm::Blast if !p.player => Some(health::SHOT),
                Harm::Fist | Harm::Blunt | Harm::Blade if !p.player => Some(health::BRAWLER),
                // Bullets do not knock the player down, or a fight with two officers would be over at the first shot.
                Harm::Blast | Harm::Fist | Harm::Blunt | Harm::Blade => Some(health::PLAYER),
                // Cars and drops have said already how long they lie.
                Harm::Shot | Harm::Car | Harm::Fall | Harm::Fire => None,
            };
            if let Some(footing) = footing.filter(|_| h.push != Vec3::ZERO && !f.down(now)) {
                let stun = if p.player { 0.21 } else { 0.24 };
                match f.balance.push(h.push.length(), footing, now) {
                    Reaction::Flinch => f.flinch_until = now + stun,
                    Reaction::Stagger(t) => f.stagger_until = now + f64::from(t),
                    Reaction::Fall(t) => {
                        f.down_until = now + f64::from(t);
                        f.drop_everything(f.down_until);
                    }
                }
                if h.how != Harm::Shot {
                    f.fighter.stop(now + stun);
                }
            }
        }
        if (dead || f.down(now))
            && p.seated.is_none()
            && let Some(motion) = &mut p.motion
        {
            motion.set_if_neq(Motion::Free);
        }

        let Some((b, by_role, _)) = by else { continue };
        f.foes.retain(|(e, at)| *e != b && now - at < DEFENCE);
        f.foes.push((b, now));
        let melee_hit = matches!(h.how, Harm::Fist | Harm::Blunt | Harm::Blade);
        if melee_hit && now - f.fight_told_at > 2.0 {
            f.fight_told_at = now;
            alarms.write(Alarm { at, kind: AlarmKind::Fight, by: Some(b), reach: 14.0 });
        }
        let new = Combatant::once(&mut f.accused, b, now, 10.0);
        // The victim struck this one first: that is defence.
        let defended = folk.get(b).is_ok_and(|a| a.fight.foes.iter().any(|(e, at)| *e == h.who && now - at < DEFENCE));
        // Another player's crimes are for their own police.
        if let Some(kind) = crime_of(by_role, role, dead, h.how, defended)
            && (new || dead)
            && !afar(&owners, b)
        {
            crimes.write(Crime { kind, by: b, victim: Some(h.who), at });
        }
    }
}

/// Health comes back to half; the dead go on frightening people for a minute.
pub fn mend(clock: Res<Clock>, mut folk: Folk, mut alarms: MessageWriter<Alarm>) {
    const EVERY: f64 = 5.0;
    let (now, dt) = (clock.seconds, clock.dt);
    for mut p in &mut folk {
        if let Some(dead) = p.dead {
            let lain = now - dead.since;
            if lain < 60.0 && (lain / EVERY).floor() > ((lain - f64::from(dt)) / EVERY).floor() && lain > 1.0 {
                alarms.write(Alarm { at: p.body.at, kind: AlarmKind::Body, by: None, reach: 14.0 });
            }
        } else if p.player {
            let better = health::mend(p.health.now, p.health.full, (now - p.fight.hurt_at) as f32, dt);
            if better != p.health.now {
                p.health.now = better;
            }
        }
    }
}
