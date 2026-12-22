//! Who gets on and off, the horses' steps, whom they meet, and where their riders sit.

use super::*;
use crate::{
    left,
    places::{FENCE_HALF, FENCES, hard},
    pose::{beside, joints, saddle},
    ride::{News, STEP, THROWN},
};
use oc_city::collide::rects;

/// Reach from the feet to a horse's side.
pub(super) const REACH: f32 = 1.5;
/// One gets on and off below this speed.
const GETS_OFF: f32 = 2.4;
/// The rails stand this long on the ground.
const LAID: f32 = 20.0;
/// From the feet of a figure to its hips when it sits.
const HIP: f32 = 0.85;

pub(super) type Folk<'w, 's> = Query<
    'w,
    's,
    (&'static mut Body, &'static mut Act, &'static mut Motion, Option<&'static Seated>, Has<Player>, Has<Dead>),
    With<Person>,
>;
type Saddled<'w, 's> = Query<'w, 's, (&'static mut Mount, &'static mut Vehicle, &'static mut Pedals), Without<Person>>;

/// Eyes look over a fence at this height, and not over a wall.
const EYES: f32 = 1.4;
/// Whether somebody on their feet can climb onto the horse: over a fence perhaps, but not through a wall.
pub(super) fn in_reach(h: &Horse, feet: Vec3, solids: &Solids) -> bool {
    let d = flat(feet) - flat(h.at);
    let (f, l, half) = (ahead(h.yaw), left(ahead(h.yaw)), h.half());
    let side = l * d.dot(l).clamp(-half.x, half.x) + f * d.dot(f).clamp(-half.y, half.y);
    // The last bit is the horse itself, which is solid where it stands.
    let far = (side - d).length() - 0.1;
    far <= 0.0 || solids.sweep(feet + Vec3::Y * EYES, lift((side - d).normalize(), 0.0), far, 0.05) >= far
}
/// Whether nothing stands between the horse's side and a place beside it, not even a fence.
fn way_down(m: &Mount, to: Vec3, solids: &Solids) -> bool {
    let h = &m.horse;
    let d = flat(to) - flat(h.at);
    let (f, l, half) = (ahead(h.yaw), left(ahead(h.yaw)), h.half());
    let (way, far) = (d.normalize_or(l), d.length());
    // From where the line leaves the horse, or a little within: right after getting on it is still solid itself.
    let edge = (half.x / way.dot(l).abs().max(1e-4)).min(half.y / way.dot(f).abs().max(1e-4));
    let from = if m.wait > 0.0 { edge + 0.02 } else { edge - 0.1 };
    let room = far - from;
    room <= 0.0 || solids.sweep(h.at + lift(way * from, 0.8), lift(way, 0.0), room, 0.1) >= room
}

/// Takes somebody out of the saddle: beside the horse, or through the air with this velocity.
fn put_off(
    who: Entity,
    flies: Option<Vec3>,
    (m, vehicle, pedals): (&mut Mount, &mut Vehicle, &mut Pedals),
    (solids, stable, now): (&Solids, &mut Stable, f64),
    people: &mut Folk,
    commands: &mut Commands,
) {
    if vehicle.seats[0] == Some(who) {
        vehicle.seats[0] = None;
    }
    *pedals = Pedals::default();
    (m.leaving, m.empty) = (None, 0.0);
    commands.entity(who).try_remove::<(Seated, Rider)>();
    let Ok((mut body, mut act, mut motion, _, _, dead)) = people.get_mut(who) else { return };
    motion.set_if_neq(Motion::Free);
    *act = if dead { Act::Limp } else { Act::Move };
    body.yaw = m.horse.yaw;
    if let Some(change) = flies {
        // Over the ears or off the side, and only a little inside the horse.
        let way = flat(change).normalize_or(ahead(m.horse.yaw));
        let high = m.horse.kind().back * 0.55;
        let room = if m.wait > 0.0 { 0.5 } else { solids.sweep(m.horse.at + Vec3::Y * high, lift(way, 0.0), 0.5, 0.3) };
        body.at = m.horse.at + lift(way * room, high);
        body.velocity = Vec3::ZERO;
        stable.knocks.push((who, now + 2.0));
        if !dead {
            let spin = if (now * 7.0) as i64 % 2 == 0 { 2.5 } else { -2.5 };
            stable.thrown.push(Thrown { who, change, spin });
        }
        return;
    }
    let free = |p: &Vec3| {
        let y = solids.ground(flat(*p), p.y + 0.6, 0.0);
        (y - p.y).abs() < 0.7 && solids.slide(flat(*p), 0.32, y + 0.4, y + 1.7).1.is_none() && way_down(m, *p, solids)
    };
    let at = beside(&m.horse).into_iter().find(free).unwrap_or(m.horse.at + Vec3::Y * 0.1);
    (body.at, body.velocity) = (at.with_y(solids.ground(flat(at), at.y + 0.6, 0.0).max(at.y - 0.7)), Vec3::ZERO);
}

/// Core puts people elsewhere; horses are put here.
pub(super) fn answer_teleport(mut asked: MessageReader<Teleport>, town: Res<Town>, mut mounts: Query<(&mut Mount, &mut Body)>) {
    for t in asked.read() {
        let Ok((mut m, mut body)) = mounts.get_mut(t.who) else { continue };
        let at = t.at.with_y(town.solids.ground(flat(t.at), t.at.y + 0.6, 0.0));
        m.horse = Horse { breath: m.horse.breath, ..Horse::new(m.looks.build, at, t.yaw) };
        (m.wait, m.leaving) = (0.1, None);
        m.mind.set(Task::Waits);
        (body.at, body.yaw, body.velocity) = (at, t.yaw, Vec3::ZERO);
    }
}

pub(super) fn answer_get_in(
    mut asked: MessageReader<GetIn>,
    (clock, town): (Res<Clock>, Res<Town>),
    mut stable: ResMut<Stable>,
    mut mounts: Saddled,
    mut people: Folk,
    owners: Query<&Owner>,
    mut commands: Commands,
    (mut got_in, mut got_out): (MessageWriter<GotIn>, MessageWriter<GotOut>),
) {
    let all: Vec<GetIn> = asked.read().copied().collect();
    for g in &all {
        // One key, a car and a horse at hand: the prompt named the car.
        if all.iter().any(|o| o.who == g.who && !mounts.contains(o.car)) {
            continue;
        }
        let Ok((m, vehicle, _)) = mounts.get(g.car) else { continue };
        let Ok((body, _, _, seated, _, false)) = people.get(g.who) else { continue };
        // Who was made together with the horse gets on at once.
        let crew = || owners.get(g.car).is_ok_and(|o| o.0 != "core" && owners.get(g.who).is_ok_and(|w| w == o));
        let h = &m.horse;
        let near = h.gap(flat(body.at)) < REACH + 0.8
            && (body.at.y - h.at.y).abs() < 1.6
            && h.speed.abs() < GETS_OFF + 2.0
            && in_reach(h, body.at, &town.solids);
        let there = vehicle.seats[0];
        let ready = h.doing == Doing::Goes && !h.aloft;
        if g.seat != 0 || !ready || !(near || crew()) || there == Some(g.who) || there.is_some() && !g.force {
            continue;
        }
        if let Some(from) = seated.copied() {
            // From horse to horse; out of a car they get by themselves.
            let Ok((_, mut old, mut pedals)) = mounts.get_mut(from.car) else { continue };
            old.seats[0] = None;
            *pedals = Pedals::default();
            got_out.write(GotOut { who: g.who, car: from.car });
        }
        let Ok((mut m, mut vehicle, mut pedals)) = mounts.get_mut(g.car) else { continue };
        if let Some(old) = there {
            // Pulled down on the far side.
            let way = flat(m.horse.at) - people.get(g.who).map_or(Vec2::ZERO, |p| flat(p.0.at));
            let off = lift(way.normalize_or(left(ahead(m.horse.yaw))) * 2.6, 1.8);
            let world = (&*town.solids, &mut *stable, clock.seconds);
            put_off(old, Some(off), (&mut m, &mut vehicle, &mut pedals), world, &mut people, &mut commands);
            got_out.write(GotOut { who: old, car: g.car });
        }
        vehicle.seats[0] = Some(g.who);
        *pedals = Pedals::default();
        // The key that is down now jumps only when it is pressed anew.
        (m.held, m.leaving, m.reins) = ([true; 2], None, Reins::default());
        commands.entity(g.who).try_insert(Seated { car: g.car, seat: 0 });
        if let Ok((_, mut act, mut motion, ..)) = people.get_mut(g.who) {
            *act = Act::Sit;
            motion.set_if_neq(Motion::Free);
        }
        got_in.write(GotIn { who: g.who, car: g.car, seat: 0, pulled_out: there });
    }
}

/// At speed the horse is stopped first; whoever asks to roll off does so at once.
pub(super) fn answer_get_out(
    mut asked: MessageReader<GetOut>,
    (clock, town): (Res<Clock>, Res<Town>),
    mut stable: ResMut<Stable>,
    mut mounts: Query<(Entity, &mut Mount, &mut Vehicle, &mut Pedals), Without<Person>>,
    mut people: Folk,
    mut commands: Commands,
    mut told: MessageWriter<GotOut>,
) {
    for g in asked.read() {
        let Ok((.., Some(&sits), _, _)) = people.get(g.who) else { continue };
        let Ok((_, mut m, vehicle, _)) = mounts.get_mut(sits.car) else { continue };
        if vehicle.seats[0] == Some(g.who) && m.leaving.is_none() {
            // A roll has no patience.
            m.leaving = Some((g.who, if g.dive { 0.0 } else { 5.0 }));
        }
    }
    for (car, mut m, mut vehicle, mut pedals) in &mut mounts {
        let Some((who, left)) = m.leaving else { continue };
        if vehicle.seats[0] != Some(who) {
            m.leaving = None;
            continue;
        }
        let slow = m.horse.speed.abs() < GETS_OFF && !m.horse.aloft && !matches!(m.horse.doing, Doing::Rears(_));
        if !slow && left > 0.0 {
            m.leaving = Some((who, left - clock.dt));
            continue;
        }
        let flies = (!slow).then(|| m.horse.velocity() * 0.7 + lift(crate::left(ahead(m.horse.yaw)) * 1.5, 1.5));
        let world = (&*town.solids, &mut *stable, clock.seconds);
        put_off(who, flies, (&mut m, &mut vehicle, &mut pedals), world, &mut people, &mut commands);
        told.write(GotOut { who, car });
    }
}

/// Seats of people who were taken away by others: moved, or gone. The dead slide off.
pub(super) fn tidy_seats(
    (clock, town): (Res<Clock>, Res<Town>),
    mut stable: ResMut<Stable>,
    mut mounts: Query<(Entity, &mut Mount, &mut Vehicle, &mut Pedals), Without<Person>>,
    seated: Query<(&Seated, Has<Dead>)>,
    mut people: Folk,
    mut commands: Commands,
    mut told: MessageWriter<GotOut>,
) {
    for (car, mut m, mut vehicle, mut pedals) in &mut mounts {
        let Some(who) = vehicle.seats[0] else { continue };
        match seated.get(who) {
            Ok((s, false)) if s.car == car => {}
            Ok((s, true)) if s.car == car => {
                let off = lift(left(ahead(m.horse.yaw)) * 1.2, 0.0);
                let world = (&*town.solids, &mut *stable, clock.seconds);
                put_off(who, Some(off), (&mut m, &mut vehicle, &mut pedals), world, &mut people, &mut commands);
                told.write(GotOut { who, car });
            }
            _ => {
                vehicle.seats[0] = None;
                *pedals = Pedals::default();
            }
        }
    }
}

/// Core's steps between two pictures are not ours: a horse is drawn a little ahead of its last one.
fn shown(h: &Horse, owed: f32) -> (Vec3, f32) {
    let on = if h.aloft { h.velocity() } else { h.velocity().with_y(0.0) };
    (h.at + on * owed, h.yaw + h.spin * owed)
}

#[derive(SystemParam)]
pub(super) struct Heard<'w> {
    out: Out<'w>,
    hurt: MessageWriter<'w, Hurt>,
    crash: MessageWriter<'w, Crash>,
    effect: MessageWriter<'w, Effect>,
    got_out: MessageWriter<'w, GotOut>,
    thrown: MessageWriter<'w, Thrown>,
}

pub(super) fn move_horses(
    (clock, town, view): (Res<Clock>, Res<Town>, Res<View>),
    mut stable: ResMut<Stable>,
    mut mounts: Query<(Entity, &mut Mount, &mut Vehicle, &mut Pedals, &mut Body), Without<Person>>,
    mut people: Folk,
    mut commands: Commands,
    mut heard: Heard,
    mut news: Local<Vec<News>>,
) {
    let stable = &mut *stable;
    // Whoever left the saddle in the last frame flies now.
    for t in stable.thrown.drain(..) {
        heard.thrown.write(t);
    }
    stable.knocks.retain(|k| k.1 > clock.seconds);
    for r in &mut stable.rails {
        *r = (*r - clock.dt).max(0.0);
    }
    stable.owed += clock.dt;
    let steps = (stable.owed / STEP + 1e-4) as u32;
    stable.owed = (stable.owed - steps as f32 * STEP).max(0.0);
    let owed = stable.owed;

    for (car, mut m, mut vehicle, mut pedals, mut body) in &mut mounts {
        let m = &mut *m;
        // A shot or a blast took it off its feet in the last frame.
        news.extend(m.throws.take().map(News::Throws));
        let ridden = vehicle.seats[0].is_some();
        let mine = vehicle.seats[0].is_some_and(|who| people.get(who).is_ok_and(|p| p.4));
        // A horn is a pull at the reins, lamps are nothing, and nobody sets fire to a horse.
        let keys = [pedals.handbrake, vehicle.horn];
        if vehicle.horn || vehicle.lights || vehicle.on_fire || vehicle.siren || vehicle.blinker != 0 || vehicle.shape != 1.0 {
            (vehicle.horn, vehicle.lights, vehicle.siren, vehicle.on_fire) = (false, false, false, false);
            (vehicle.blinker, vehicle.shape) = (0, 1.0);
        }
        m.jump |= keys[0] && !m.held[0];
        if keys[1] && !m.held[1] {
            if m.horse.speed.abs() < 1.0 {
                m.rear = true;
            } else {
                heard.out.sound("neigh", Some(m.horse.at + Vec3::Y * 1.8), 0.8, pitch(m.looks.build));
            }
        }
        m.held = keys;
        let mut reins = if ridden { Reins { drive: pedals.drive, steer: pedals.steer, ..default() } } else { m.reins };
        if m.leaving.is_some() {
            reins.drive = -0.4;
        }

        // Asleep: nothing asks anything of it.
        let h = &m.horse;
        let quiet = !ridden && reins == Reins::default() && h.speed == 0.0 && !h.aloft && h.push == Vec2::ZERO && h.lies == 0.0;
        let still = quiet && h.spin.abs() < 0.01 && h.fright <= 0.0 && h.bolt <= 0.0 && h.doing == Doing::Goes;
        if still {
            m.horse.spin = 0.0;
            m.horse.breath = (m.horse.breath + clock.dt / m.horse.kind().rest).min(1.0);
            m.horse.spent &= m.horse.breath <= 0.35;
        }
        m.wait = if m.solid { 0.12 } else { (m.wait - clock.dt).max(0.0) };
        // It is still in its own way among the solids: see `bulk`.
        if !still && m.wait <= 0.0 {
            for _ in 0..steps {
                reins.jump = std::mem::take(&mut m.jump) && ridden;
                reins.rear = std::mem::take(&mut m.rear) && ridden;
                m.horse.step(&reins, &town.solids, ridden, &mut news);
                if m.horse.aloft {
                    rails(&m.horse, &mut stable.rails, &mut stable.event, mine, &mut heard);
                }
            }
        }
        let (at, yaw) = shown(&m.horse, owed);
        if body.at != at || body.yaw != yaw {
            (body.at, body.yaw) = (at, yaw);
        }
        body.velocity = m.horse.velocity();

        let mouth = m.horse.at + Vec3::Y * m.horse.kind().back;
        let near = view.eye.distance(m.horse.at) < 60.0;
        let tone = pitch(m.looks.build);
        for n in news.drain(..) {
            match n {
                News::Beat if near => {
                    let on = if hard(flat(m.horse.at)) { "hoof_hard" } else { "hoof_soft" };
                    let loud = [0.3, 0.35, 0.55, 0.75, 1.0][m.horse.gait as usize];
                    let by = 1.0 + 0.05 * (m.horse.phase * 37.0).sin();
                    heard.out.sound(on, Some(m.horse.at), loud, tone * by);
                }
                News::Beat => {}
                News::Leaps => heard.out.sound("snort", Some(mouth), 0.6, tone),
                News::Lands(speed) => {
                    heard.out.sound("hoof_soft", Some(m.horse.at), 1.0, tone * 0.8);
                    let size = (speed / 9.0).clamp(0.3, 0.8);
                    heard.effect.write(Effect { kind: Fx::Dust, at: m.horse.at, way: Vec3::Y, size });
                }
                News::Bumps { speed, at } if speed > 2.5 => {
                    heard.crash.write(Crash { car, other: None, speed, at });
                }
                News::Bumps { .. } => {}
                News::Balks(_) => heard.out.sound("snort", Some(mouth), 0.9, tone),
                News::Rears | News::Bolts => heard.out.sound("neigh", Some(mouth), 1.0, tone),
                News::Spent if mine => heard.out.tell(format!("{} NEEDS TO CATCH A BREATH", m.name), false),
                News::Spent => {}
                News::Throws(change) => {
                    let Some(who) = vehicle.seats[0] else { continue };
                    let world = (&*town.solids, &mut *stable, clock.seconds);
                    put_off(who, Some(change), (&mut *m, &mut vehicle, &mut pedals), world, &mut people, &mut commands);
                    heard.got_out.write(GotOut { who, car });
                    fall(who, change, m.horse.at, &mut heard);
                }
            }
        }
    }
}

/// What a fall from the saddle costs: never a life by itself.
fn fall(who: Entity, change: Vec3, at: Vec3, heard: &mut Heard) {
    let amount = (4.0 + flat(change).length() * 1.1).min(18.0);
    heard.hurt.write(Hurt { who, by: None, amount, how: Harm::Fall, at: at + Vec3::Y, push: Vec3::ZERO });
}

/// Rails that a jumping horse is about to touch fall before it does: they lie loose on their cups.
fn rails(h: &Horse, down: &mut [f32; FENCES.len()], event: &mut Event, mine: bool, heard: &mut Heard) {
    const SOON: f32 = 0.09;
    let trunk = h.half().y * 0.6;
    for (i, f) in FENCES.iter().enumerate().filter(|(_, f)| f.at.distance_squared(flat(h.at)) < 30.0) {
        let (beyond, aside) = f.seen_from(flat(h.at));
        let on = ahead(h.yaw).dot(ahead(f.yaw)) * h.speed;
        // The nearest it comes to the rail from now until then.
        let ends = [beyond, beyond + on * SOON];
        let meets = ends[0].min(ends[1]) - trunk < 0.12 && ends[0].max(ends[1]) + trunk > -0.12;
        let low = h.at.y.min(h.at.y + h.up * SOON - 7.0 * SOON * SOON) + 0.35;
        if down[i] <= 0.0 && meets && aside.abs() < FENCE_HALF + h.half().x && low < f.high {
            down[i] = LAID;
            heard.out.sound("rail", Some(lift(f.at, f.high)), 1.0, 1.0);
            if mine && let Event::Course(c) = event {
                c.rail_fell();
            }
        }
    }
}

/// Horses and cars: whoever comes too fast hurts nobody for good, but the horse goes down and the rider flies.
pub(super) fn meet_cars(
    (clock, town): (Res<Clock>, Res<Town>),
    mut stable: ResMut<Stable>,
    mut mounts: Query<(Entity, &mut Mount, &mut Vehicle, &mut Pedals), Without<Person>>,
    cars: Query<(Entity, &Body), (With<Vehicle>, Without<Mount>, Without<Person>)>,
    mut people: Folk,
    mut commands: Commands,
    mut heard: Heard,
    mut jolt: MessageWriter<Jolt>,
) {
    let plan = |h: &Horse| (flat(h.at), left(ahead(h.yaw)), ahead(h.yaw), h.half());
    for (car, body) in &cars {
        for (e, mut m, mut vehicle, mut pedals) in &mut mounts {
            let near = body.at.distance_squared(m.horse.at) < (body.half.z + 2.0) * (body.half.z + 2.0);
            if !near || m.solid || (body.at.y - m.horse.at.y).abs() > 1.8 {
                continue;
            }
            let way = ahead(body.yaw);
            let theirs = (flat(body.at), left(way), way, Vec2::new(body.half.x, body.half.z));
            let Some(c) = rects(plan(&m.horse), theirs) else { continue };
            let m = &mut *m;
            let blow = (flat(body.velocity) - flat(m.horse.velocity())).dot(c.normal);
            let out = c.normal * (c.depth + 1e-3);
            let to = town.solids.slide(flat(m.horse.at) + out, m.horse.half().x, m.horse.at.y + 0.5, m.horse.at.y + 1.4).0;
            (m.horse.at.x, m.horse.at.z) = (to.x, to.y);
            if m.horse.doing != Doing::Goes {
                continue;
            }
            if blow > 4.0 {
                let faster = flat(body.velocity).length() > m.horse.speed.abs();
                let at = lift(c.point, m.horse.at.y + 0.9);
                heard.crash.write(Crash { car: if faster { car } else { e }, other: Some(if faster { e } else { car }), speed: blow, at });
                jolt.write(Jolt { car, change: lift(-c.normal * (blow * 0.22).min(4.0), 0.0) });
                if faster || blow > THROWN {
                    let push = if faster { flat(body.velocity) * 0.55 } else { c.normal * 2.0 };
                    let before = m.horse.velocity();
                    m.horse.fell(6.0, push);
                    if let Some(who) = vehicle.seats[0] {
                        let change = before * 0.6 + lift(push * 0.7, 3.0);
                        let world = (&*town.solids, &mut *stable, clock.seconds);
                        put_off(who, Some(change), (&mut *m, &mut vehicle, &mut pedals), world, &mut people, &mut commands);
                        heard.got_out.write(GotOut { who, car: e });
                        fall(who, change, m.horse.at, &mut heard);
                    }
                    continue;
                }
            }
            let front = -ahead(m.horse.yaw).dot(c.normal);
            if front > 0.5 && blow > 0.0 {
                (m.horse.speed, m.horse.level) = (0.0, m.horse.level.min(1.0));
            }
        }
    }
    // And each other: they give way like people in a corridor, but not in the aisle, where one waits for the other's box.
    let mut pairs = mounts.iter_combinations_mut::<2>();
    while let Some([(_, mut a, ..), (_, mut b, ..)]) = pairs.fetch_next() {
        if a.horse.at.distance_squared(b.horse.at) > 9.0 || a.solid && b.solid {
            continue;
        }
        let indoors = |m: &Mount| matches!(m.mind.task, Task::Leads(..) | Task::Home(..));
        if indoors(&a) && indoors(&b) {
            continue;
        }
        let Some(c) = rects(plan(&a.horse), plan(&b.horse)) else { continue };
        let (fixed_a, fixed_b) = (a.solid || a.horse.aloft, b.solid || b.horse.aloft);
        let by = c.normal * (c.depth.min(0.25) * if fixed_a || fixed_b { 1.0 } else { 0.5 });
        if !fixed_a {
            a.horse.at += lift(by, 0.0);
        }
        if !fixed_b {
            b.horse.at -= lift(by, 0.0);
        }
    }
}

/// People give way to a horse, and are knocked over by one that comes fast.
pub(super) fn meet_people(
    clock: Res<Clock>,
    mut stable: ResMut<Stable>,
    mounts: Query<(Entity, &Mount), Without<Person>>,
    mut people: Query<(Entity, &mut Body), (With<Person>, Without<Seated>, Without<Dead>)>,
    mut struck: MessageWriter<Struck>,
) {
    if mounts.iter().all(|m| m.1.solid) {
        return;
    }
    for (who, mut body) in &mut people {
        for (car, m) in mounts.iter().filter(|m| !m.1.solid) {
            let h = &m.horse;
            let d = flat(body.at) - flat(h.at);
            if d.length_squared() > 4.0 || body.at.y > h.at.y + 1.6 || body.at.y + 1.5 < h.at.y + 0.3 || h.lies > 0.3 {
                continue;
            }
            let (f, l) = (ahead(h.yaw), left(ahead(h.yaw)));
            let (x, z) = (d.dot(l), d.dot(f));
            let half = h.half() + 0.3;
            let (deep_x, deep_z) = (half.x - x.abs(), half.y - z.abs());
            if deep_x <= 0.0 || deep_z <= 0.0 {
                continue;
            }
            let known = stable.knocks.iter().any(|k| k.0 == who);
            let blow = (flat(m.horse.velocity()) - flat(body.velocity)).dot(d.normalize_or(f));
            if blow > 3.0 && !known {
                // As hard as a horse that tries not to.
                struck.write(Struck { who, car, speed: blow.min(6.0), at: body.at + Vec3::Y * 1.2 });
                stable.knocks.push((who, clock.seconds + 1.2));
            }
            let by = if deep_x < deep_z { l * deep_x * x.signum() } else { f * deep_z * z.signum() };
            body.at += lift(by.clamp_length_max(0.2), 0.0);
        }
    }
}

/// Riders sit where their horses are.
pub(super) fn seat_riders(
    clock: Res<Clock>,
    mut drawer: ResMut<Drawer>,
    mounts: Query<(&Mount, &Body), Without<Person>>,
    mut people: Query<(Entity, &Seated, &mut Body, &mut Act, Option<&mut Rider>, Has<Dead>), With<Person>>,
    fallen: Query<Entity, (With<Rider>, Without<Seated>)>,
    mut commands: Commands,
) {
    for (who, seated, mut body, mut act, rider, dead) in &mut people {
        let Ok((m, now)) = mounts.get(seated.car) else {
            if rider.is_some() {
                // Into a car, say.
                commands.entity(who).try_remove::<Rider>();
            }
            continue;
        };
        let h = Horse { at: now.at, yaw: now.yaw, ..m.horse };
        let s = saddle(&h, &joints(&h, &m.mind.head, drawer.0.model(m.looks), (clock.seconds % 3600.0) as f32));
        body.at = s.hip - Vec3::Y * HIP;
        (body.yaw, body.velocity) = (h.yaw, now.velocity);
        if !dead && *act == Act::Move {
            *act = Act::Sit;
        }
        let new = Rider { hip: s.hip, turn: s.turn, hands: s.hands, feet: s.feet, lean: s.lean };
        match rider {
            Some(mut r) => *r = new,
            None => drop(commands.entity(who).try_insert(new)),
        }
    }
    for who in &fallen {
        commands.entity(who).try_remove::<Rider>();
    }
}

/// Horses that stand near the player are as solid as walls; the rest are met one by one. And the rails of the course.
pub(super) fn bulk(
    mut stable: ResMut<Stable>,
    player: Query<&Body, (With<Player>, Without<Mount>)>,
    mut mounts: Query<(Entity, &mut Mount, &Vehicle)>,
    mut bulk: ResMut<Bulk>,
    mut new: Local<Vec<(u32, Obb)>>,
) {
    new.clear();
    let me = player.iter().next().map(|b| b.at);
    for (e, mut m, vehicle) in &mut mounts {
        let h = &m.horse;
        let still = h.speed == 0.0 && !h.aloft && h.push == Vec2::ZERO && h.lies == 0.0;
        // One that is afraid has to be able to run.
        let calm = still && h.doing == Doing::Goes && h.bolt <= 0.0 && h.fright <= 0.0;
        let stands = calm && vehicle.seats[0].is_none() && m.reins == Reins::default() && h.spin.abs() < 0.01;
        let near = me.is_some_and(|p| p.distance_squared(h.at) < 40.0 * 40.0);
        // Nobody is walled in.
        let free = m.solid || me.is_none_or(|p| h.gap(flat(p)) > 0.36);
        let solid = stands && near && free;
        if m.solid != solid {
            m.solid = solid;
        }
        if solid {
            new.push((e.index_u32() % 100_000 + 100, block(&m.horse)));
        }
    }
    // Whoever is near the course needs its rails.
    if me.is_some_and(|p| crate::places::off_grounds(flat(p)) < 60.0) {
        let stable = &mut *stable;
        for (i, f) in FENCES.iter().enumerate() {
            // It rises again when nobody would be in the way.
            if stable.rails[i] > 0.0 && stable.rails[i] < 1.0 && mounts.iter().any(|m| flat(m.1.horse.at).distance(f.at) < 5.0) {
                stable.rails[i] = 1.0;
            }
            if stable.rails[i] <= 0.0 {
                new.push((i as u32, f.rail()));
            }
        }
    }
    let same = |a: &(u32, Obb), b: &(u32, Obb)| {
        a.0 == b.0 && a.1.centre.distance_squared(b.1.centre) < 1e-4 && a.1.axes.z_axis.dot(b.1.axes.z_axis) > 0.9999
    };
    if new.len() != bulk.0.len() || !new.iter().zip(&bulk.0).all(|(a, b)| same(a, b)) {
        bulk.0.clone_from(&new);
    }
}
