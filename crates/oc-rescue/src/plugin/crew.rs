//! The crews on foot: out of the vehicle, to their work, and back in. And the medic at the hospital, who treats the player for money.

use super::{Duty, Hand, Out, RESCUE, Rescue, Task, Unit, spot};
use crate::{
    Plan, ahead, care, flat, nav, right, roads,
    service::Kind,
    wants::{Kneels, RescueVehicle},
    yaw_of,
};
use bevy::prelude::*;
use oc_contract::{
    Act, Action, Blip, BlipIcon, Blips, Body, Clock, Dead, GetIn, GetOut, GiveWeapon, Health, MakePerson, Pay, Player, Pressed, Prompt,
    Role, Seated, Town, View, Walk, Wallet, Wanted,
};

/// Ways that may be searched in one frame, for everybody together.
const PLANS: u32 = 1;
const RUN: f32 = 3.6;
const STROLL: f32 = 1.55;
/// Whoever is not in after so many seconds tries the other side of the vehicle.
const OTHER_SIDE: f64 = 8.0;
/// A medic treats whoever stands this near.
const CARE: f32 = 2.4;
/// The medic at the door runs so far from an attacker, and finds the way back from further than that.
const RUNS: f32 = 30.0;
/// The two hospitals, each with a door on both sides, at `x` and plus or minus `z`: where one wakes up. That of Larkhaven has the one
/// door, which looks to +z.
const HOSPITALS: [(f32, f32); 2] = [(25.0, 13.65), (-567.28, 13.65)];
const ACROSS: (f32, f32) = (2151.72, -171.9);

/// Every hospital's door for somebody at `here`, and which way along z it looks.
fn hospitals(here: Vec2) -> impl Iterator<Item = (Vec2, f32)> {
    let side = if here.y < 0.0 { -1.0 } else { 1.0 };
    HOSPITALS.into_iter().map(move |(x, z)| (Vec2::new(x, z * side), side)).chain([(ACROSS.into(), 1.0)])
}

const FLOOR: f32 = 0.16;
/// The medic is at the door while the player is this near, and comes unseen or at least this far away.
const NEAR: f32 = 120.0;
const COMES: f32 = 40.0;

/// Beside the front door of a seat; the driver's is on the left.
pub fn door(car: &Plan, kind: &Kind, seat: u8) -> Vec2 {
    let side = if seat.is_multiple_of(2) { -1.0 } else { 1.0 };
    car.at + right(car.yaw) * side * (kind.half.x + 0.75) + ahead(car.yaw) * kind.door
}

pub fn act(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    rescue: Res<Rescue>,
    mut out: Out,
    units: Query<(&Body, &Unit), Without<Hand>>,
    mut hands: Query<(Entity, &Body, &mut Hand, &mut Walk, &mut Act, Option<&Seated>, Has<Dead>, Has<Kneels>), Without<RescueVehicle>>,
) {
    if hands.is_empty() {
        return;
    }
    let (now, dt) = (clock.seconds, clock.dt);
    let mut plans = PLANS;
    let mut outlines: Vec<Plan> = vec![];
    if hands.iter().any(|h| h.5.is_none()) {
        outlines.extend(rescue.cars.iter().filter(|c| c.velocity.length() < 3.0 && !c.off_road).map(|c| c.plan));
    }
    for (me, body, mut hand, mut walk, mut act, seated, dead, kneels) in &mut hands {
        let hand = &mut *hand;
        let at = flat(body.at);
        let unit = units.get(hand.unit).ok().filter(|u| u.1.crew.contains(&me));
        let duty = unit.map_or(Duty::Lost, |u| u.1.duty);
        let works = duty == Duty::Work && seated.is_none() && !dead;
        let down = works && matches!(hand.task, Task::Kneel { to, .. } if at.distance(to) < 1.0);
        if down != kneels {
            if down {
                commands.entity(me).try_insert(Kneels);
            } else {
                commands.entity(me).try_remove::<Kneels>();
            }
        }
        *walk = Walk::default();
        if dead || *act == Act::Limp {
            continue;
        }
        if seated.is_some() {
            let first = unit.is_none_or(|u| now - u.1.since > 0.4 * hand.seat as f64);
            if matches!(duty, Duty::Work | Duty::Lost) && now >= hand.ask_at && first {
                hand.ask_at = now + 1.0;
                hand.task = Task::Stand;
                out.get_out.write(GetOut { who: me, dive: false });
            }
            continue;
        }
        let mut go = |walk: &mut Walk, to: Vec2, speed: f32, near: f32| {
            let to = town.solids.ashore(to);
            if at.distance(to) < near {
                return true;
            }
            // They slow down for the last steps.
            let speed = speed.min(1.2 + at.distance(to) * 1.5);
            (walk.way, walk.speed) = (hand.walker.way(&town.solids, &outlines, body.at, to, now, dt, &mut plans), speed);
            false
        };
        let threat = rescue.threat(hand.unit, now);
        // To the vehicle, unless the attacker is nearer to it than they are.
        let cut_off = |car: Vec2| duty == Duty::Pack && threat.is_some_and(|t| t.distance(car) < at.distance(car));
        let (Some((car, unit)), true) = (unit.filter(|u| !cut_off(flat(u.0.at))), duty != Duty::Lost) else {
            // Left behind: off along the street, away from the player, or from whoever attacks them.
            let from = threat.or_else(|| rescue.player().map(|p| flat(p.at))).unwrap_or(at);
            let speed = if threat.is_some() { RUN } else { STROLL };
            go(&mut walk, at + (at - from).normalize_or(Vec2::Y) * 15.0, speed, 0.5);
            act.set_if_neq(Act::Move);
            continue;
        };
        if duty == Duty::Work {
            let mut wants = Act::Move;
            match hand.task {
                Task::Stand => {}
                Task::Go { to, run } => {
                    if go(&mut walk, to, if run { RUN } else { STROLL }, 0.35) {
                        walk.face = Some(body.yaw);
                    }
                }
                Task::Kneel { to, facing } | Task::Handle { to, facing } => {
                    if go(&mut walk, to, STROLL, 0.5) {
                        walk.face = Some(yaw_of(facing - at));
                        wants = Act::Talk;
                    }
                }
            }
            act.set_if_neq(wants);
            continue;
        }
        // Back in. Somebody has to drive: the first who still can.
        act.set_if_neq(Act::Move);
        if unit.crew.iter().find(|c| rescue.alive(**c)) == Some(&me) {
            hand.seat = 0;
        }
        let van = Plan { at: flat(car.at), yaw: car.yaw, half: unit.kind.half };
        // With a car right beside their own door they get in on the other side, over the other seat.
        let sides = if now - unit.since > OTHER_SIDE { [hand.seat ^ 1, hand.seat] } else { [hand.seat, hand.seat ^ 1] };
        let doors = sides.map(|s| door(&van, unit.kind, s));
        let free = |p: &&Vec2| nav::stands(&town.solids, body.at.y, **p, &outlines);
        let to = *doors.iter().find(free).unwrap_or(&doors[0]);
        if go(&mut walk, to, RUN, 1.3) {
            walk.face = Some(yaw_of(van.at - at));
            if now >= hand.ask_at {
                hand.ask_at = now + 1.0;
                out.get_in.write(GetIn { who: me, car: hand.unit, seat: hand.seat, force: false });
            }
        }
    }
}

/// The medic at the doors of a hospital.
#[derive(Component)]
pub struct AtTheDoor {
    home: Vec2,
    yaw: f32,
    walker: nav::Walker,
    /// Ran from somebody, and has to find the way back.
    fled: bool,
}

/// One medic stands at the hospital door that is nearest to the player, as long as they are about. All hospitals are on the map.
pub fn duty_medic(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    view: Option<Res<View>>,
    mut rescue: ResMut<Rescue>,
    mut blips: ResMut<Blips>,
    mut out: Out,
    mut look_at: Local<f64>,
    mut medics: Query<(Entity, &Body, &mut AtTheDoor, &mut Walk, &mut Act, Has<Dead>)>,
) {
    let now = clock.seconds;
    // Pushed aside, they go back to their place.
    let mut plans = PLANS;
    for (who, body, mut door, mut walk, mut act, dead) in &mut medics {
        if dead || *act == Act::Limp {
            continue;
        }
        let at = flat(body.at);
        let way = door.home - at;
        let threat = rescue.threat(who, now).filter(|t| t.distance(at) < RUNS);
        door.fled |= threat.is_some();
        let far = way.length();
        *walk = if let Some(from) = threat {
            let to = town.solids.ashore(at + (at - from).normalize_or(Vec2::Y) * 15.0);
            Walk { way: door.walker.way(&town.solids, &[], body.at, to, now, clock.dt, &mut plans), speed: RUN, ..Walk::default() }
        } else if far > 12.0 && door.fled {
            let to = door.home;
            Walk { way: door.walker.way(&town.solids, &[], body.at, to, now, clock.dt, &mut plans), speed: STROLL, ..Walk::default() }
        } else if far > 0.5 && far < 12.0 {
            Walk { way: way.normalize_or_zero(), speed: STROLL, ..Walk::default() }
        } else {
            Walk { face: Some(door.yaw), ..Walk::default() }
        };
        act.set_if_neq(Act::Move);
    }
    if now < *look_at && *look_at - now < 1.0 {
        return;
    }
    *look_at = now + 0.5;
    let r = &mut *rescue;
    let Some(here) = r.player().map(|p| flat(p.at)) else { return };
    let mut best: Option<(f32, Vec2, f32)> = None;
    for (i, (door, side)) in hospitals(here).enumerate() {
        let (key, at) = (format!("rescue-hospital-{i}"), Vec3::new(door.x, FLOOR, door.y));
        if blips.0.get(&key).is_none_or(|b| b.at != at) {
            blips.0.insert(key, Blip { at, icon: BlipIcon::Shop, far: false });
        }
        let far = door.distance(here);
        if far < NEAR && best.is_none_or(|b| far < b.0) {
            best = Some((far, door, side));
        }
    }
    let (eye, forward) = view.map_or((Vec3::new(here.x, 1.7, here.y), Vec3::Z), |v| (v.eye, v.forward));
    let seen = |p: Vec2| roads::in_picture(eye, forward, p, 200.0) && p.distance(here) < 200.0;
    let mut there = false;
    for (who, body, door, _, _, dead) in &medics {
        let wanted = best.is_some_and(|b| b.1.distance(door.home) < 8.0);
        if (dead || !wanted) && !seen(flat(body.at)) && body.at.distance(Vec3::new(here.x, body.at.y, here.y)) > 25.0 {
            commands.entity(who).try_despawn();
        } else {
            there |= wanted;
        }
    }
    let Some((far, door, side)) = best.filter(|_| !there) else { return };
    if seen(door) && far < COMES {
        return;
    }
    // Beside the door, not in it, looking to the street.
    let spot = [2.4, -2.4, 3.4, -3.4].into_iter().map(|x| door + Vec2::new(x, 0.9 * side)).find(|p| {
        let feet = town.solids.ground(*p, FLOOR + 0.6, 0.0);
        nav::stands(&town.solids, feet, *p, &[])
    });
    let Some(home) = spot else { return };
    let yaw = yaw_of(Vec2::new(0.0, side));
    let who = commands.spawn_empty().id();
    let at = super::upon(&town.solids, home, FLOOR);
    out.make_person.write(MakePerson { entity: who, owner: RESCUE, role: Role::Medic, seed: r.dice.roll(), at, yaw });
    commands.entity(who).try_insert(AtTheDoor { home, yaw, walker: nav::Walker::default(), fled: false });
}

/// Any medic on their feet patches the player up for money.
pub fn treat(
    pressed: Option<ResMut<Pressed>>,
    wallet: Option<Res<Wallet>>,
    wanted: Res<Wanted>,
    clock: Res<Clock>,
    rescue: Res<Rescue>,
    mut prompt: ResMut<Prompt>,
    mut out: Out,
    mut busy: Local<f64>,
    player: Query<(Entity, &Body, &Health), (With<Player>, Without<Seated>, Without<Dead>)>,
    medics: Query<(Entity, &Act, Option<&Hand>), Or<(With<Hand>, With<AtTheDoor>)>>,
) {
    let (Some(mut pressed), Some(wallet), Ok((me, body, health))) = (pressed, wallet, player.single()) else { return };
    let Some(price) = care::price(health.now, health.full) else { return };
    let ready = |(who, act, hand): (Entity, &Act, Option<&Hand>)| {
        let free = hand.is_none_or(|h| !matches!(h.task, Task::Kneel { .. }));
        let medic = rescue.person(who).is_some_and(|f| f.role == Role::Medic && !f.dead && !f.limp && f.car.is_none());
        let near = spot(&rescue, who).is_some_and(|p| p.distance(flat(body.at)) < CARE);
        free && medic && near && *act != Act::Limp
    };
    if clock.seconds < *busy && *busy - clock.seconds < 2.0 || !medics.iter().any(ready) {
        return;
    }
    if wanted.stars > 0 {
        prompt.offer(29, "The medics keep away from you while the police are after you");
        return;
    }
    if wallet.funds() < price {
        prompt.offer(29, format!("A medic would patch you up for ${price}"));
        return;
    }
    let line = format!("E  GET PATCHED UP  ${price}");
    prompt.offer(29, line.as_str());
    if pressed.takes(Action::Interact, &prompt, &line) {
        *busy = clock.seconds + 1.5;
        out.pay.write(Pay { amount: -price, why: "Medic".into() });
        let rounds = (health.full - health.now).ceil() as u32;
        out.give.write(GiveWeapon { who: me, weapon: "medkit".into(), rounds });
        out.noise("medkit", body.at);
        out.says("Medic", "Hold still... There. Take it easy for a while.");
    }
}
