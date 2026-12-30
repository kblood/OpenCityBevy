//! Every blow of the frame: whom it meets, and what the guard leaves of it.

use super::*;
use crate::{
    melee::{Blow, reaches},
    trace::{Scene, flat, forward},
};

/// How much of a blow by somebody else the player feels.
const PLAYER_SHARE: f32 = 0.53;
const ASLEEP: f64 = 12.0;
/// So near the place that a blow is meant for stands whom it is meant for.
const AIMED: f32 = 0.35;

pub fn strike(
    clock: Res<Clock>,
    town: Res<Town>,
    mut folk: Folk,
    cars: Cars,
    mut manners: ResMut<Manners>,
    mut out: Out,
    mut striking: Local<Vec<Entity>>,
    // Other players' people: those who cannot be hurt now, and whose machine keeps each.
    others: Query<(Option<&Owner>, Has<Shielded>)>,
) {
    let now = clock.seconds;
    // Blows that are over give the turn to the next one.
    striking.retain(|id| {
        let still = folk.get(*id).is_ok_and(|p| p.fight.fighter.swing().is_some());
        if !still {
            manners.0.done(*id, now);
        }
        still
    });
    let mut live = vec![];
    for p in &folk {
        if p.fight.fighter.swing().is_some() && !striking.contains(&p.id) {
            striking.push(p.id);
        }
        if let Some(swing) = p.fight.fighter.live(now) {
            live.push((p.id, p.body.at, p.body.yaw, swing, p.fight.arms.held().map(|c| c.weapon), p.player));
        }
    }
    if live.is_empty() {
        return;
    }
    manners.0.keep(|who| folk.contains(who));
    let cars = all_cars(&cars);
    let people = everybody(&folk, &cars, now);
    let scene = Scene { solids: &town.solids, people: &[], cars: &cars };
    for (id, at, yaw, swing, weapon, player) in live {
        let what = &swing.what;
        let hand = at + Vec3::Y * what.height;
        let on_the_ground = swing.blow == Blow::Finish;
        let gap = |s: &Someone<Entity>| flat(s.at - at).length();
        // In a crowd the player's blow meets those who fight, and not the one they came for. Anybody else's meets whom they go for.
        let aim = folk.get(id).ok().and_then(|p| p.fight.order).map(|o| o.target);
        let aside = |s: &Someone<Entity>| match aim {
            _ if player => !folk.get(s.id).is_ok_and(|v| v.fight.menaces(now)),
            Some(aim) => flat(s.at - aim).length() > AIMED,
            None => false,
        };
        let met = people
            .iter()
            .filter(|s| s.id != id && s.car.is_none() && (s.pose == Pose::Lying) == on_the_ground)
            .filter(|s| reaches(what, at, yaw, s.at, if on_the_ground { 0.6 } else { 0.34 }))
            .filter(|s| folk.get(s.id).is_ok_and(|v| v.dead.is_none()))
            .filter(|s| scene.clear(&[], hand, s.at.with_y(s.at.y + what.height), None))
            .min_by(|a, b| aside(a).cmp(&aside(b)).then(gap(a).total_cmp(&gap(b))));
        let how = match weapon.and_then(|w| w.club()) {
            Some(club) if club.blade => Harm::Blade,
            Some(_) => Harm::Blunt,
            None if swing.blow == Blow::Butt => Harm::Blunt,
            None => Harm::Fist,
        };
        let Some(met) = met.copied() else {
            // Nobody there: perhaps a car, with something hard in the hand.
            let way = forward(yaw);
            if how != Harm::Fist
                && let Some((car, t)) =
                    cars.iter().filter_map(|c| c.reach(hand.with_y(at.y + 0.8), way).map(|t| (c.id, t))).min_by(|a, b| a.1.total_cmp(&b.1))
                && t <= what.reach
            {
                let hit = hand.with_y(at.y + 0.8) + way * t;
                out.car.write(ShotCar { car, by: Some(id), amount: what.damage, at: hit, way });
                out.effect(Fx::Spark, hit, -way, 0.3);
                out.sound("hit_blunt", hit, 0.8);
                if let Ok(mut me) = folk.get_mut(id) {
                    me.fight.fighter.landed();
                }
            }
            continue;
        };
        if let Ok(mut me) = folk.get_mut(id) {
            me.fight.fighter.landed();
        }
        let Ok(mut victim) = folk.get_mut(met.id) else { continue };
        let way = flat(met.at - at).normalize_or(flat(forward(yaw)));
        let push = Vec3::new(way.x, 0.0, way.y);
        let hit = met.at + Vec3::Y * what.height - push * 0.2;
        // A friend who cannot be hurt is not moved by it either.
        let (owner, shielded) = others.get(met.id).unwrap_or_default();
        if shielded {
            continue;
        }
        manners.0.hit(met.id, now);
        // Whether somebody of another machine lies down is for that machine to say: here it is an ordinary blow.
        if swing.blow == Blow::Hold && owner.is_none_or(|o| o.0 != AFAR) {
            // Asleep, not hurt; the message still tells the police.
            victim.fight.down_until = now + ASLEEP;
            victim.fight.drop_everything(now + ASLEEP);
            out.hurt.write(Hurt { who: met.id, by: Some(id), amount: 0.0, how: Harm::Fist, at: hit, push: Vec3::ZERO });
            out.sound("hold", hit, 0.5);
            continue;
        }
        let guarded = victim.fight.fighter.meet(what.damage, flat(forward(met.yaw)).dot(-way), now);
        if guarded.share == 0.0 {
            continue;
        }
        out.sound(
            match (guarded.share < 1.0, how) {
                (true, _) => "block",
                (_, Harm::Blade) => "hit_blade",
                (_, Harm::Blunt) => "hit_blunt",
                _ => "punch",
            },
            hit,
            0.8,
        );
        let share = guarded.share * if victim.player && !player { PLAYER_SHARE } else { 1.0 };
        out.hurt.write(Hurt {
            who: met.id,
            by: Some(id),
            amount: what.damage * share,
            how,
            at: hit,
            push: push * what.push * guarded.share,
        });
    }
}
