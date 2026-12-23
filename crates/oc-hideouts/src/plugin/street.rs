//! The street side: the one car with more people that a place can call, and the two who come after the player on another day.

use super::*;
use crate::{
    groups::{GROUPS, pick},
    sense::{wrap, yaw_to},
};

/// So long they look for a place to turn up at: nobody sees it, and no car stands there.
const SETS_OUT: f64 = 75.0;
/// So near the end no car turns up.
const APPROACH: f32 = 40.0;
/// Held up so long, for instance by a red light, they get out; within a few steps of the place sooner.
const HELD_UP: (f32, f32) = (8.0, 2.0);
/// Slower than this they are held up: far off, where they are faster on foot than in a queue, and near the place.
const CRAWL: (f32, f32) = (2.0, 0.7);
/// They sit in the car at most so long; then they walk.
const PATIENCE: f64 = 45.0;
/// The hunters give up after this many seconds, or metres.
const GIVE_UP: (f64, f32) = (75.0, 110.0);

/// Car, paint and weapons of those who are called.
fn help(group: &Group) -> (&'static str, u32, [&'static str; 3]) {
    match group.id {
        "tide" => ("tolvan_box", 0x2c3e5a, ["pistol", "smg", "knife"]),
        "stewards" => ("halden_suv", 0xe8e8e2, ["pistol", "pistol", "bat"]),
        _ => ("linden_saloon", 0xc9b78f, ["crowbar", "revolver", "bat"]),
    }
}

/// Where the car may turn up, the nearest first, so that no traffic is in its way: the place, the way it looks, and the point of the drive it goes to.
pub(super) fn starts(drive: &[Vec2]) -> Vec<(Vec2, f32, usize)> {
    let mut all = Vec::new();
    let mut left: f32 = drive.windows(2).map(|w| w[0].distance(w[1])).sum();
    for (k, w) in drive.windows(2).enumerate() {
        let (way, long) = (w[1] - w[0], w[0].distance(w[1]));
        // Not on the short legs, where it turns.
        let here = (0..).map(|n| n as f32 * 12.0).take_while(|d| (*d == 0.0 || *d < long - 8.0) && left - d > APPROACH);
        if long > 20.0 {
            all.extend(here.map(|d| (w[0] + way * (d / long), way.x.atan2(way.y), k + 1)));
        }
        left -= long;
    }
    all.reverse();
    all
}

/// Whether a car at `other` leaves room in the lane for one that turns up at `spot`. Those parked at the kerb stand beside it.
pub(super) fn leaves_room(spot: Vec2, yaw: f32, other: Vec2) -> bool {
    let (d, ahead) = (other - spot, Vec2::new(yaw.sin(), yaw.cos()));
    d.dot(ahead).abs() > 8.0 || d.perp_dot(ahead).abs() > 2.4
}

/// How long the car has been held up by now, and whether that is enough. A few metres on in a queue do not make up for the wait.
pub(super) fn waits(so_far: f32, speed: f32, to_go: f32, dt: f32) -> (f32, bool) {
    let (slow, enough) = if to_go < 30.0 { (CRAWL.1, HELD_UP.1) } else { (CRAWL.0, HELD_UP.0) };
    let crawls = speed < slow;
    let long = if crawls { so_far + dt } else { (so_far - dt).max(0.0) };
    (long, crawls && long > enough)
}

/// So far ahead on its way the car looks, and so far to see a bend coming.
const LOOKS: (f32, f32) = (4.0, 10.0);

/// How the car keeps to its way: the turn to where it should look, and how fast it may go. Moves `leg` on.
pub(super) fn keep_to(drive: &[Vec2], leg: &mut usize, at: Vec2, yaw: f32) -> (f32, f32) {
    let last = drive.len() - 1;
    // How far along the leg it is, and how long that is.
    let along = |leg: usize| {
        let (a, b) = (drive[leg - 1], drive[leg]);
        let long = a.distance(b);
        ((at - a).dot((b - a) / long).max(0.0), long)
    };
    while *leg < last && along(*leg).0 > along(*leg).1 - 0.3 {
        *leg += 1;
    }
    let point = |far: f32| {
        let (mut k, mut far) = (*leg, along(*leg).0 + far);
        while k < last && far > drive[k - 1].distance(drive[k]) {
            far -= drive[k - 1].distance(drive[k]);
            k += 1;
        }
        let (a, b) = (drive[k - 1], drive[k]);
        a + (b - a) * (far / a.distance(b)).min(1.0)
    };
    let turn = |to: Vec2| if to.distance(at) < 0.5 { 0.0 } else { wrap((to - at).x.atan2((to - at).y) - yaw) };
    let (near, far) = (turn(point(LOOKS.0)), turn(point(LOOKS.1)));
    let room = if *leg == last { (at.distance(drive[last]) - 2.0).clamp(0.0, 12.0) } else { 12.0 };
    (near, room.min(12.0 / (1.0 + near.abs().max(far.abs()) * 4.0)))
}

type Cars<'w, 's> = Query<'w, 's, (&'static Body, &'static Vehicle, Option<&'static mut Pedals>), Without<Uniform>>;

pub(crate) fn rides(mut gangs: ResMut<Gangs>, a: Around, mut cars: Cars, folk: Query<(&Body, Has<Seated>, Has<Dead>)>, mut out: Out) {
    let now = a.clock.seconds;
    for (l, site) in LAYOUTS.iter().zip(&mut gangs.sites) {
        let Some(ride) = &mut site.ride else { continue };
        let Some(squad) = &mut site.squad else { continue };
        let Some(car) = ride.car else {
            if now > ride.at + SETS_OUT || !squad.alarm {
                // Nobody comes. The call was the only one.
                site.ride = None;
            } else if now > ride.at {
                let on_road = |(p, yaw, leg): (Vec2, f32, usize)| (Vec3::new(p.x, a.solids().ground(p, 1.0, 0.0), p.y), yaw, leg);
                let me = a.me.single().map_or(Vec3::MAX, |m| m.1.at);
                let room = |p: Vec3, yaw: f32| p.distance(me) > 30.0 && cars.iter().all(|c| leaves_room(flat(p), yaw, flat(c.0.at)));
                let Some((spot, yaw, leg)) = starts(&l.drive).into_iter().map(on_road).find(|s| room(s.0, s.1) && a.hidden(s.0)) else {
                    continue;
                };
                let entity = out.commands.spawn_empty().id();
                let (model, paint, weapons) = help(l.group);
                let (keeper, motion) = (Keeper::Nobody, Motion::Free);
                out.car.write(MakeCar { entity, owner: US, model: model.into(), paint, keeper, at: spot, yaw, motion });
                (ride.car, ride.at, ride.leg) = (Some(entity), now, leg);
                for (k, weapon) in weapons.into_iter().enumerate() {
                    let beside = spot + Vec3::new(yaw.cos(), 0.0, -yaw.sin()) * 1.6 * if k == 1 { -1.0 } else { 1.0 };
                    site.souls.push(out.person(l.group, weapon, k as u32 * 13 + 400, beside, yaw, now));
                    squad.join(gun(weapon), beside, yaw);
                }
            }
            continue;
        };
        let mine = ride.first..site.souls.len();
        let seats = |k: usize| folk.get(site.souls[k].entity).is_ok_and(|f| f.1);
        let since = now - ride.at;
        let ask = now > ride.asked + 0.6;
        if ask {
            ride.asked = now;
        }
        if ride.out {
            for k in mine.filter(|k| ask && seats(*k)) {
                out.get_out.write(GetOut { who: site.souls[k].entity, dive: false });
            }
            continue;
        }
        let driver = site.souls[ride.first].entity;
        let gone = folk.get(driver).is_ok_and(|f| f.2) || (since > 1.0 && !cars.contains(car));
        if since < 4.0 {
            for (seat, k) in mine.clone().enumerate().filter(|(_, k)| ask && since > 0.1 && !seats(*k)) {
                out.get_in.write(GetIn { who: site.souls[k].entity, car, seat: seat as u8, force: false });
            }
        } else if !mine.clone().any(seats) {
            ride.out = true;
        }
        let (at, yaw, speed) = match cars.get(car) {
            Ok((b, ..)) => (flat(b.at), b.yaw, b.velocity.dot(Vec3::new(b.yaw.sin(), 0.0, b.yaw.cos()))),
            _ => (Vec2::ZERO, 0.0, 0.0),
        };
        let last = l.drive.len() - 1;
        let (turn, may) = keep_to(&l.drive, &mut ride.leg, at, yaw);
        // Something stands in the way.
        let ahead = Vec2::new(yaw.sin(), yaw.cos());
        let blocks = |p: Vec3| {
            let d = flat(p) - at;
            let far = d.dot(ahead);
            far > 1.0 && far < 5.5 + speed.max(0.0) && d.perp_dot(ahead).abs() < 1.6
        };
        let others = cars.iter().any(|c| blocks(c.0.at) && flat(c.0.at).distance(at) > 0.5);
        let blocked = others || a.me.single().is_ok_and(|m| blocks(m.1.at));
        let (held_up, enough) = if since > 5.0 { waits(ride.held_up, speed, at.distance(l.drive[last]), a.clock.dt) } else { (0.0, false) };
        ride.held_up = held_up;
        let there = ride.leg == last && at.distance(l.drive[last]) < 3.0 && since > 1.0;
        if gone || there || enough || since > PATIENCE {
            ride.out = true;
        }
        if let Ok((_, _, Some(mut pedals))) = cars.get_mut(car) {
            let want = if blocked || !seats(ride.first) { 0.0 } else { may };
            *pedals = if ride.out {
                Pedals { drive: 0.0, steer: 0.0, handbrake: true }
            } else {
                Pedals { drive: ((want - speed) * 0.45).clamp(-1.0, 1.0), steer: (turn * 1.6).clamp(-1.0, 1.0), handbrake: false }
            };
        }
    }
}

/// Two people of a group with a grudge.
pub(crate) struct Hunt {
    group: usize,
    souls: [Soul; 2],
    since: f64,
    said: Option<f64>,
    /// Where each saw the player last, how long nothing moved, and the side to go round.
    trail: [(Vec3, f32, f32); 2],
}

impl Hunt {
    pub(super) fn go_home(self, out: &mut Out) {
        for s in self.souls {
            out.commands.entity(s.entity).try_despawn();
        }
    }
}

/// Rumours come and hunters set out when the player has nothing else to do.
pub(crate) fn hunt(mut gangs: ResMut<Gangs>, a: Around, mut folk: Query<Folk, (With<Uniform>, Without<Player>)>, mut out: Out) {
    let g = &mut *gangs;
    let now = a.clock.seconds;
    let Ok((_, body, seated, dead)) = a.me.single() else { return };
    if let Some(h) = &mut g.hunt {
        let up = |s: &Soul| folk.get(s.entity).map_or(now < s.made + 1.0, |f| !f.3);
        let near = |s: &Soul| folk.get(s.entity).is_ok_and(|f| f.0.at.distance(body.at) < GIVE_UP.1);
        if dead || now > h.since + GIVE_UP.0 || !h.souls.iter().any(up) || (now > h.since + 1.0 && !h.souls.iter().any(near)) {
            for s in &h.souls {
                if let Ok((_, mut walk, ..)) = folk.get_mut(s.entity) {
                    *walk = Walk::default();
                    out.release.write(Release { entity: s.entity, to: "core" });
                }
            }
            g.hunt = None;
            return;
        }
        let group = &GROUPS[h.group];
        for (k, soul) in h.souls.iter_mut().enumerate() {
            let Ok((b, mut walk, _, false, false)) = folk.get_mut(soul.entity) else { continue };
            out.arm(soul);
            let (chest, eye) = (body.at + Vec3::Y * 1.1, b.at + Vec3::Y * sense::EYE);
            let sees = clear(a.solids(), eye, chest);
            let (last, still, side) = &mut h.trail[k];
            if sees {
                *last = body.at;
            }
            let (to, far) = (flat(*last - b.at), flat(body.at - b.at).length());
            if sees && far < 20.0 && h.said.is_none() {
                h.said = Some(now);
                let text = pick(group.lines.hunt, g.dice.roll()).unwrap_or_default().into();
                out.say.write(Say { who: group.name.into(), text, seconds: 3.0, kind: Spoken::Street });
                out.voice(Some(soul.entity), Cue::Threat);
            }
            let reach = if gun(soul.weapon) { 17.0 } else { 1.9 };
            // A word first, so that the player can turn round.
            if sees && far < reach && h.said.is_some_and(|t| now > t + 1.5) {
                *walk = Walk { way: Vec2::ZERO, speed: 0.0, face: Some(yaw_to(b.at, body.at)), jump: false };
                out.attack.write(Attack { who: soul.entity, target: chest, skill: group.skill });
                continue;
            }
            let mut way = to.normalize_or_zero();
            let slow = flat(b.velocity).length() < 0.4;
            *still = if slow { *still + a.clock.dt } else { (*still - a.clock.dt * 0.5).max(0.0) };
            if *still > 0.7 {
                (*still, *side) = (0.7, if *side == 0.0 { 1.0 } else { *side });
                way = (way * 0.4 + way.perp() * *side).normalize_or_zero();
            }
            let speed = if to.length() < 0.8 || h.said.is_some() && far < reach { 0.0 } else { 3.4 };
            *walk = Walk { way, speed, face: None, jump: false };
        }
        return;
    }

    let busy = a.goal.as_ref().is_some_and(|g| !g.text.is_empty()) || a.wanted.as_ref().is_some_and(|w| w.stars > 0);
    let visiting = g.sites.iter().any(|s| s.visit.is_some());
    if g.mornings.is_empty() || busy || visiting || dead || !a.free() {
        return;
    }
    if let Some(k) = g.mornings.iter().position(|m| matches!(m, Morning::Rumour(_)))
        && let Morning::Rumour(i) = g.mornings.remove(k)
    {
        let l = &LAYOUTS[i];
        if !std::mem::replace(&mut g.ledger.of(l.id).known, true) {
            let text = l.group.lines.rumour.replace("{}", l.name);
            out.sound.write(PlaySound { name: "phone".into(), at: None, volume: 0.5, pitch: 1.0 });
            out.notice(text.clone());
            out.rumour.write(Rumour { from: "Unknown number", text, hideout: l.id });
            g.told.push((i, What::Discovered));
        }
        return;
    }
    // On foot and outside, and only where they have a straight way.
    let Some(&Morning::Hunt(group)) = g.mornings.first() else { return };
    let turn = g.dice.unit() * 2.4 - 1.2 + (-a.view.forward.x).atan2(-a.view.forward.z);
    let p = flat(body.at) + Vec2::new(turn.sin(), turn.cos()) * (45.0 + 14.0 * g.dice.unit());
    let world = a.solids();
    let at = Vec3::new(p.x, world.ground(p, body.at.y + 1.0, 0.1), p.y);
    let stands = world.slide(p, 1.4, at.y + 0.4, at.y + 1.8).0.distance(p) < 0.01 && oc_city::collide::stay_in_world(p, 1.0) == p;
    let roof = world.ceiling(p, at.y + 1.9) < 30.0;
    if seated.is_some() || !stands || roof || (at.y - body.at.y).abs() > 1.0 {
        return;
    }
    if !a.hidden(at) || !clear(world, at + Vec3::Y * 1.6, body.at + Vec3::Y * 1.2) {
        return;
    }
    g.mornings.remove(0);
    let (yaw, side) = (yaw_to(at, body.at), Vec3::new(turn.cos(), 0.0, -turn.sin()) * 0.6);
    let weapons = help(&GROUPS[group]).2;
    let mut make = |k: usize, at: Vec3| out.person(&GROUPS[group], weapons[k], g.dice.roll(), at, yaw, now);
    let souls = [make(0, at + side), make(1, at - side)];
    g.hunt = Some(Hunt { group, souls, since: now, said: None, trail: [(body.at, 0.0, 1.0), (body.at, 0.0, -1.0)] });
}
