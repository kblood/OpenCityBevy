//! What everybody wants to do in the fight, just before the bodies move.

use super::{
    aboard::{aboard, own},
    *,
};
use crate::{
    aim,
    cover::{self, Fire, Wish},
    melee::{self, Blow},
    trace::{Scene, flat, forward, left},
    wants::CoverView,
    weapons::Weapon,
};
use oc_contract::Action;

/// Gives new people what a fight needs.
pub fn equip(mut commands: Commands, new: Query<(Entity, &Person, Has<Player>), Without<Combatant>>) {
    for (who, person, player) in &new {
        let fight = Combatant { arms: first_arms(if player { Role::Player } else { person.role }), ..Combatant::default() };
        let armour = if player { crate::health::MOST_ARMOUR } else { 0.0 };
        let health = Health { now: crate::health::FULL, full: crate::health::FULL, armour };
        commands.entity(who).try_insert_if_new((fight, health, Walk::default(), Act::default(), Wields::default(), Fitted::default()));
    }
}

fn yaw_to(from: Vec3, to: Vec3) -> f32 {
    (to.x - from.x).atan2(to.z - from.z)
}

fn yaw_of(way: Vec2) -> f32 {
    way.x.atan2(way.y)
}

/// So many metres nearer somebody who only stands by would have to be than who fights, for the player's blow to go to them.
const BYSTANDER: f32 = 1.5;
/// Seconds a request to attack stands.
const ORDER: f64 = 0.5;

/// People other than the player: turn [`Attack`] into aiming, shots and blows.
pub fn others(clock: Res<Clock>, mut attacks: MessageReader<Attack>, mut folk: Folk, cars: Cars, mut manners: ResMut<Manners>) {
    let now = clock.seconds;
    for a in attacks.read() {
        if let Ok(mut p) = folk.get_mut(a.who)
            && !p.player
        {
            p.fight.order = Some(Order { target: a.target, skill: a.skill.clamp(0.0, 1.0), until: now + ORDER, struck: false });
        }
    }
    for mut p in folk.iter_mut().filter(|p| p.busy && !p.player && p.fight.order.is_some()) {
        p.fight.order = None;
        p.fight.drop_everything(now);
        p.fight.sit(p.seated.is_some(), true, now);
    }
    let busy = |f: &Combatant| f.order.is_some() || f.guard.1 > now || f.fighter.swing().is_some();
    let fighters: Vec<Entity> = folk.iter().filter(|p| !p.player && !p.busy && p.dead.is_none() && busy(p.fight)).map(|p| p.id).collect();
    if fighters.is_empty() {
        return;
    }
    let people = everybody(&folk, &all_cars(&cars), now);
    let rising: Vec<Entity> = folk.iter().filter(|p| p.fight.rises(now)).map(|p| p.id).collect();
    for id in fighters {
        let Ok(mut p) = folk.get_mut(id) else { continue };
        let (at, seated) = (p.body.at, p.seated.is_some());
        let ride = aboard(p.seated, &p.body, &cars);
        let f = &mut *p.fight;
        f.sit(seated, false, now);
        f.trigger = None;
        let club = f.arms.club();
        f.fighter.update(club, now, clock.dt);
        f.fighter.guard = now >= f.guard.0 && now < f.guard.1 && f.fighter.swing().is_none() && now >= f.fighter.open_until;
        let Some(order) = f.order else { continue };
        if now > order.until + 8.0 {
            // The fight is over: put it away.
            f.arms.draw(None, now);
            f.order = None;
            continue;
        }
        let active = now < order.until && !f.down(now) && !f.staggered(now) && ride.is_some() == seated;
        let lower = |f: &mut Combatant| f.raised = (f.raised - clock.dt / 0.3).max(0.0);
        if !active {
            lower(f);
            continue;
        }
        if f.arms.held().is_none() {
            f.arms.draw_gun_among(now, if seated { Weapon::one_handed } else { |w| w.gun().is_some() });
        }
        // Who stands at the target: aim at the chest and not at the feet.
        let mates = own(id, ride.map(|r| r.car), &people);
        let gap = |s: &Someone<Entity>| flat(s.chest() - order.target).length();
        let target = people.iter().filter(|s| !mates.contains(&s.id) && gap(s) < 1.2).min_by(|a, b| gap(a).total_cmp(&gap(b)));
        f.foe = target.map(|t| t.id);
        let aim = target.map_or(order.target, Someone::chest);
        p.walk.face = Some(yaw_to(at, aim));
        if ride.is_some_and(|r| !r.seat.reaches(aim)) {
            // Not out of this window.
            lower(f);
            continue;
        }
        if let Some(gun) = f.arms.gun() {
            f.raised = (f.raised + clock.dt / gun.raise.max(0.22)).min(1.0);
            f.aim_at = Some(aim);
            // Single shots at a steady pace, an automatic in bursts of four.
            let pace = if gun.auto && !f.shots.is_multiple_of(4) { gun.interval.max(0.1) } else { gun.interval.max(0.55) };
            if f.raised >= 0.9 && now >= f.arms.ready_at && now - f.last_shot >= f64::from(pace) {
                f.trigger = Some(true);
            }
        } else if let Some(t) = target.filter(|t| matches!(t.pose, Pose::Standing | Pose::Kneeling) && !seated && !order.struck) {
            let blow = f.fighter.light(now);
            let near = melee::reaches(&blow.with(club), at, yaw_to(at, t.at), t.at, 0.3);
            if near && !rising.contains(&t.id) && f.fighter.swing().is_none() && now >= f.arms.ready_at && manners.0.ask(t.id, id, now) {
                f.fighter.strike(blow, club, now);
                f.order = Some(Order { struck: true, ..order });
            }
        }
    }
}

/// The player's keys on foot; [`super::aboard`] has the ones in a car.
pub fn player(
    clock: Res<Clock>,
    keys: Res<Pressed>,
    view: Res<View>,
    town: Res<Town>,
    help: Res<AimHelp>,
    (away, unarmed): (Res<trip::Away>, Res<Unarmed>),
    mut folk: Folk,
    cars: Cars,
    mut luck: ResMut<Luck>,
    (mut in_cover, mut hand, mut takedown): (ResMut<InCover>, ResMut<super::wheel::Hand>, ResMut<Takedown>),
    mut out: Out,
) {
    let (now, dt) = (clock.seconds, clock.dt);
    hand.drag = 1.0;
    *takedown = Takedown::default();
    let Some(id) = folk.iter().find(|p| p.player).map(|p| p.id) else { return };
    // Only a car that stands still is cover.
    let resting: Vec<Entity> = cars.iter().filter(|(_, b, ..)| b.velocity.length() < 0.5).map(|(id, ..)| id).collect();
    let ride = folk.get(id).ok().and_then(|p| aboard(p.seated, p.body, &cars));
    let cars = all_cars(&cars);
    let people = everybody(&folk, &cars, now);
    let scene = Scene { solids: &town.solids, people: &people, cars: &cars };
    let wary = |who: Entity, folk: &Folk| folk.get(who).is_ok_and(|v| v.fight.wary(now));

    // The nearest one to strike, picked before the player is borrowed.
    let Ok(me) = folk.get(id) else { return };
    let look = flat(view.forward).normalize_or(flat(forward(me.body.yaw)));
    let at = me.body.at;
    let striking = keys.focus == Focus::Game && (keys.now(Action::Melee) || keys.now(Action::Fire));
    // Whoever fights comes before whoever only stands by, such as the one that the player defends.
    let by = |s: &Someone<Entity>| if folk.get(s.id).is_ok_and(|v| v.fight.menaces(now)) { 0.0 } else { BYSTANDER };
    let cost = |s: &Someone<Entity>| melee::target_cost(at, look, s.at).filter(|_| s.id != id && s.car.is_none()).map(|c| (c + by(s), *s));
    let alive = |s: &(f32, Someone<Entity>)| folk.get(s.1.id).is_ok_and(|v| v.dead.is_none());
    let nearest = people.iter().filter_map(cost).filter(alive).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, s)| s);
    let target = nearest.filter(|_| striking);
    // Whom the hold would take, also while no key is pressed: the hint goes by the same answer.
    let open = |t: &Someone<Entity>| {
        let (hand, bare) = (Vec3::Y * Blow::Hold.with(None).height, Scene { solids: &town.solids, people: &[], cars: &cars });
        bare.clear(&[], at + hand, t.at + hand, None)
    };
    let unaware = nearest
        .filter(|t| matches!(t.pose, Pose::Standing | Pose::Kneeling) && !wary(t.id, &folk) && melee::holds(at, t.at, t.yaw) && open(t))
        .map(|t| t.id);

    let Ok(mut p) = folk.get_mut(id) else { return };
    let f = &mut *p.fight;
    (f.trigger, f.blind) = (None, None);
    let laden = unarmed.0 || p.busy && ride.is_none();
    f.sit(p.seated.is_some(), laden, now);
    let fit = p.dead.is_none() && !laden && !away.is_away() && !f.down(now);
    if !fit || p.seated.is_some() != ride.is_some() || matches!(*p.act, Act::GetIn | Act::GetOut | Act::Cuffed) {
        f.drop_everything(now);
        in_cover.set_if_neq(InCover(None));
        return;
    }
    if let Some(ride) = &ride {
        in_cover.set_if_neq(InCover(None));
        aboard::player(&mut p, ride, &scene, &clock, &keys, &view, help.0, &mut out);
        return;
    }
    let playing = keys.focus == Focus::Game;
    let (held, fresh) = (|a: Action| playing && keys.is(a), |a: Action| playing && keys.now(a));
    let steady = !f.staggered(now);

    // Weapons in and out.
    let before = f.arms.held().map(|c| c.weapon.id);
    if fresh(Action::NextWeapon) {
        f.arms.step(1, now);
    } else if fresh(Action::LastWeapon) {
        f.arms.step(-1, now);
    } else if fresh(Action::Aim) && f.arms.held().is_none() {
        f.arms.draw_gun(now);
    }
    if f.arms.held().map(|c| c.weapon.id) != before {
        f.raised = 0.0;
        out.sound("weapon_draw", at, 0.5);
    }
    if fresh(Action::Reload)
        && let Some(c) = f.arms.held_mut()
        && let Some(gun) = c.gun()
        && c.rounds.reload(gun, now)
    {
        out.sound("reload_out", at, 0.6);
    }

    // Cover.
    let (sideways, ahead) = (-left(yaw_of(look)), look);
    let step = if playing { (flat(sideways) * keys.step.x + ahead * keys.step.y).clamp_length_max(1.0) } else { Vec2::ZERO };
    let still: Vec<&Car<Entity>> = cars.iter().filter(|c| resting.contains(&c.id) && flat(c.at - at).length() < 8.0).collect();
    let cast = |from: Vec3, way: Vec3, max: f32| {
        let solid = town.solids.sweep(from, way, max, 0.0);
        still.iter().filter_map(|c| c.reach(from, way)).fold(solid, f32::min)
    };
    let gun = f.arms.gun();
    if fresh(Action::Cover) {
        f.cover = match f.cover {
            Some(_) => None,
            None => cover::find(&cast, at, if step.length() > 0.3 { step } else { look }).map(|w| Cover::enter(w, at, now)),
        };
    }
    if fresh(Action::Jump) || fresh(Action::Melee) || !steady {
        f.cover = None;
    }
    let mut stance = None;
    if let Some(cover) = &mut f.cover {
        let wish = Wish { step, look, aim: held(Action::Aim) && gun.is_some(), fire: held(Action::Fire) && gun.is_some() };
        stance = cover.step(&cast, at, wish, now, dt);
    }
    if stance.is_none() {
        f.cover = None;
    }
    (f.low, f.shield) = (None, None);
    let mut may_fire = steady;
    if let (Some(s), Some(cover)) = (stance, &f.cover) {
        f.low = s.low;
        f.shield = Some((cover.wall.normal, s.shield));
        f.blind = s.muzzle.filter(|_| s.fire == Fire::Blind);
        may_fire &= s.fire != Fire::No;
        p.walk.way = s.velocity.normalize_or_zero();
        p.walk.speed = s.velocity.length();
        p.walk.face = Some(s.face);
        p.walk.jump = false;
    }
    let view_of = |c: &Cover| CoverView {
        normal: c.wall.normal,
        low: !c.wall.tall,
        out: c.out,
        towards: c.towards(),
        round: matches!(c.peek, Some(cover::Peek::Side(..))),
    };
    in_cover.set_if_neq(InCover(f.cover.as_ref().map(view_of)));

    // Shooting: the gun comes up first, and a press is not lost meanwhile.
    let aiming = held(Action::Aim) && gun.is_some();
    if let Some(gun) = gun {
        if fresh(Action::Fire) {
            f.press_until = now + 0.5;
        }
        if held(Action::Fire) {
            f.raise_until = now + 0.8;
        }
        f.aim_at = Some(view.eye + view.forward * 30.0);
        let up = steady && (aiming || now < f.raise_until);
        f.raised = (f.raised + if up { dt / gun.raise.max(0.22) } else { -dt / 0.3 }).clamp(0.0, 1.0);
        let pressed = now < f.press_until;
        if may_fire && f.raised >= 0.5 && now >= f.arms.ready_at && (pressed || held(Action::Fire)) {
            f.trigger = Some(pressed);
        }
        if (aiming || up) && f.cover.is_none() {
            p.walk.face = Some(yaw_of(look));
            p.walk.speed = p.walk.speed.min(1.95);
        }
        p.walk.speed *= f.arms.held().map_or(1.0, |c| c.weapon.pace);
        if aiming && help.0.pull > 0.0 {
            let chests = targets(&scene, &[id], view.eye, gun.range);
            hand.drag = aim::drag(view.eye, view.forward, gun.range, help.0, &chests);
            let (yaw, pitch) = aim::pull(view.eye, view.forward, gun.range, help.0, &chests, dt);
            if yaw != 0.0 || pitch != 0.0 {
                out.turn.write(TurnView { yaw, pitch });
            }
        }
    } else if f.arms.thrown().is_none() {
        f.raised = 0.0;
    }

    // Fists, bat, knife.
    let club = f.arms.club();
    let guarding = held(Action::Block) && steady && f.cover.is_none();
    if guarding && fresh(Action::Jump) && f.fighter.dodge(now) {
        f.dodge = step.try_normalize().unwrap_or(-look);
    }
    let again = f.fighter.update(club, now, dt);
    let wants_blow = fresh(Action::Melee) || (gun.is_none() && f.arms.thrown().is_none() && fresh(Action::Fire));
    let mut started = again;
    if wants_blow && steady && now >= f.arms.ready_at {
        let blow = match target {
            Some(t) if t.pose == Pose::Lying => Blow::Finish,
            Some(t) if unaware == Some(t.id) => Blow::Hold,
            _ if gun.is_some() => Blow::Butt,
            _ if held(Action::Aim) => Blow::Kick,
            _ => f.fighter.light(now),
        };
        started |= f.fighter.strike(blow, club, now);
        f.foe = target.map(|t| t.id);
    }
    if started {
        out.sound("whoosh", at, if club.is_some() { 0.7 } else { 0.4 });
    }
    f.fighter.guard = guarding && f.fighter.swing().is_none() && now >= f.fighter.open_until;
    if let Some(swing) = f.fighter.swing().copied() {
        // Turn to the other one and step in; no walking about in the middle of a blow.
        let foe = f.foe.and_then(|foe| people.iter().find(|s| s.id == foe));
        let to = foe.map(|s| flat(s.at - at));
        p.walk.face = Some(yaw_of(to.unwrap_or(look)));
        let short = to.map_or(0.0, |t| t.length() - (swing.what.reach - 0.1));
        let stepping = now - swing.since < f64::from(swing.what.close) && short > 0.0 && short < 1.2;
        p.walk.way = if stepping { to.unwrap_or_default().normalize_or_zero() } else { p.walk.way * 0.3 };
        p.walk.speed = if stepping { 3.2 } else { p.walk.speed.min(1.95) };
        p.walk.jump = false;
    } else if f.fighter.dodging(now) {
        (p.walk.way, p.walk.speed, p.walk.jump) = (f.dodge, melee::DODGE_SPEED * 1.6, false);
        p.walk.face = Some(yaw_of(look));
    } else if f.fighter.guard {
        p.walk.face = Some(yaw_of(look));
        p.walk.speed = p.walk.speed.min(1.3);
        p.walk.jump = false;
    }

    let free = playing && steady && now >= f.arms.ready_at && f.fighter.ready(Blow::Hold, now);
    takedown.would = unaware.filter(|_| free);
    takedown.on = f.foe.filter(|_| f.fighter.swing().is_some_and(|s| s.blow == Blow::Hold));

    f.show_gun(id, at, &people, now, &mut out);

    // Somebody who is in a fight already sees the blow coming, now and then.
    if started
        && let Some(t) = target
        && let Ok(mut v) = folk.get_mut(t.id)
        && v.fight.wary(now)
        && v.fight.arms.gun().is_none()
    {
        let chance = if v.person.role == Role::Officer { 0.62 } else { 0.46 };
        if luck.0.unit() < chance {
            let from = now + 0.062 + f64::from(luck.0.unit()) * 0.14;
            v.fight.guard = (from, from + 0.5);
        }
    }
}

/// The chests in sight that aim help may look at. The dead and the lying are left alone, and so are the shooter's `own`.
pub fn targets(scene: &Scene<Entity>, own: &[Entity], eye: Vec3, range: f32) -> Vec<Vec3> {
    let near = |s: &&Someone<Entity>| !own.contains(&s.id) && s.pose != Pose::Lying && s.at.distance(eye) < range;
    scene.people.iter().filter(near).filter(|s| scene.clear(own, eye, s.chest(), Some(s.id))).map(Someone::chest).collect()
}

/// An officer or a criminal who lost the gun in a knock-out (`disarmed`) does not aim or fire with empty hands: it wakes and goes on
/// with them, or, once the gun lies in reach, picks it up again. Only those who lost it; the others are someone else's to draw.
/// Runs after every plan has set `Act`.
pub fn empty_hands(mut folk: Folk) {
    for mut p in &mut folk {
        if p.fight.arms.held().is_some() {
            p.fight.disarmed = false;
        } else if p.fight.disarmed
            && matches!(p.person.role, Role::Officer | Role::Criminal)
            && matches!(*p.act, Act::Aim(_) | Act::Fire(_) | Act::Reload)
        {
            *p.act = Act::Move;
        }
    }
}

/// The last word on how everybody stands and walks.
pub fn steer(clock: Res<Clock>, away: Res<trip::Away>, mut folk: Folk, cars: Cars, mut manners: ResMut<Manners>) {
    let now = clock.seconds;
    for mut p in &mut folk {
        let ride = aboard(p.seated, &p.body, &cars);
        let f = &mut *p.fight;
        if p.seated.is_some() {
            if let Some(r) = &ride {
                f.shake.feel(r.seat.at, r.velocity, clock.dt);
            }
            // Getting in and out, cuffs and the dead are not ours.
            let ours = p.dead.is_none() && matches!(*p.act, Act::Sit | Act::Move | Act::Aim(_) | Act::Fire(_) | Act::Reload);
            let limp = p.dead.is_none() && *p.act == Act::Limp;
            let sleeps = p.dead.is_none() && f.down(now) && !matches!(*p.act, Act::GetIn | Act::GetOut | Act::Cuffed);
            let act = match (f.aim_at, &ride) {
                // Hangs in the seat; whoever moves the car sees by this that nobody drives.
                _ if sleeps => Some(Act::Limp),
                _ if !ours => None,
                _ if f.arms.held().is_some_and(|c| c.rounds.reloading()) => Some(Act::Reload),
                (Some(aim), Some(r)) if f.raised > 0.1 => {
                    let to = aim - r.seat.muzzle();
                    let pitch = to.y.atan2(flat(to).length().max(0.1));
                    Some(if now - f.last_shot < 0.1 { Act::Fire(pitch) } else { Act::Aim(pitch) })
                }
                _ => None,
            };
            if let Some(act) = act {
                p.act.set_if_neq(act);
            } else if (ours || limp) && f.act.is_some_and(|mine| mine == *p.act) {
                *p.act = Act::Sit;
            }
            f.act = act;
            continue;
        }
        let limp = p.dead.is_some() || f.down(now);
        let act = if limp {
            Some(Act::Limp)
        } else if p.player && away.is_away() {
            Some(Act::Cuffed)
        } else if matches!(*p.act, Act::GetIn | Act::GetOut | Act::Cuffed) && f.act != Some(*p.act) {
            None
        } else if f.staggered(now) || now < f.flinch_until {
            Some(Act::Flinch)
        } else if let Some(swing) = f.fighter.swing() {
            Some(if f.arms.held().is_some() && swing.blow != Blow::Kick {
                Act::Swing(swing.blow.number())
            } else {
                Act::Punch(swing.blow.number())
            })
        } else if f.wind.is_some() || f.threw > 0.0 && now < f.threw + 0.3 {
            Some(Act::Swing(2))
        } else if f.fighter.guard {
            Some(Act::Block)
        } else if f.arms.held().is_some_and(|c| c.rounds.reloading()) {
            Some(Act::Reload)
        } else if f.raised > 0.1 && f.low.is_none() {
            let pitch = f.aim_at.map_or(0.0, |a| {
                let to = a - (p.body.at + Vec3::Y * crate::trace::CHEST);
                to.y.atan2(flat(to).length().max(0.1))
            });
            Some(if now - f.last_shot < 0.1 { Act::Fire(pitch) } else { Act::Aim(pitch) })
        } else if f.blind.is_some() && now - f.last_shot < 0.3 {
            Some(Act::Fire(0.0))
        } else if f.cover.is_some() {
            Some(Act::Cover)
        } else {
            None
        };
        if let Some(act) = act {
            p.act.set_if_neq(act);
        } else if f.act.is_some_and(|mine| mine == *p.act) {
            // Getting up from the ground: nobody strikes for a moment.
            if f.act == Some(Act::Limp) {
                manners.0.spare(p.id, now, 0.6);
            }
            *p.act = Act::Move;
        }
        f.act = act;
        if limp || (p.player && away.is_away()) {
            *p.walk = Walk { face: Some(p.body.yaw), ..Walk::default() };
        } else if f.staggered(now) {
            p.walk.speed *= 0.25;
            p.walk.jump = false;
        }
    }
}
