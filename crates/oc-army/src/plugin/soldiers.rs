//! Soldiers on foot: what they see and hear, what their team does, and what each one does.

use super::{Army, Doing, GUARDS, Out, Ride, Trooper, dark, door};
use crate::{
    Plan, ahead, cover, flat, guns,
    squad::{self, Cry, Fire, Job, Member, Move, Sense},
    uniform,
    wants::{ArmyFront, HitAircraft, Spotted},
    yaw_of,
};
use bevy::prelude::*;
use oc_city::collide::World as Solids;
use oc_contract::{
    Act, Alarm, AlarmKind, Attack, Body, Clock, Cue, Dead, Fired, Fx, GetIn, GetOut, GiveWeapon, Health, Muffled, Restored, Role, Seated,
    Setback, Town, Walk,
};

/// Seconds between two looks of one soldier.
const LOOK: f64 = 0.25;
/// How far they see somebody by day; at night a good half of it. A guard on a round looks less far.
const SIGHT: f32 = 90.0;
const ROUND_SIGHT: f32 = 32.0;
/// Ways and covers that may be searched in one frame, for all soldiers together.
const PLANS: u32 = 2;
const COVERS: u32 = 2;
const COVER_REACH: f32 = 15.0;
/// Somebody in the line of fire for this long: they step aside. Then so long until they look again, and so long they stay there,
/// whatever their team does. This far apart, at least.
const BLOCKED: f64 = 0.6;
const ASIDE: (f64, f64) = (1.5, 8.0);
const APART: f32 = 1.6;
/// Whoever has not got a metre further for so long, between cars for instance, fights from there, at least as long as those who step
/// aside. Where they could not hit the player they look for another cover, and for so long not for the one they did not get to.
const HEMMED: f32 = 3.0;
const SHUNNED: f64 = 10.0;
/// Beyond the first distance they come nearer, up to the second.
const COME: (f32, f32) = (60.0, 42.0);
/// Soldiers of a roadblock stay behind it until the player is this near.
const POST: f32 = 60.0;
/// They stop firing at an empty place, and look for the player instead, after this long.
const SEARCH: f32 = 12.0;
/// Guards of the depot fight up to this far outside the fence.
const GUARD_REACH: f32 = 45.0;
const GUARD_WALK: f32 = 1.3;
const HOT: f64 = 6.0;
/// The first of each phrase to the people around, and the pause between two.
const PEOPLE: [&str; 3] = ["Civilians, off the street! Run!", "Get inside! Get away from here!", "Everybody out of this road, now!"];
const PEOPLE_AGAIN: f64 = 15.0;

pub fn look(
    clock: Res<Clock>,
    town: Res<Town>,
    mut army: ResMut<Army>,
    mut spotted: MessageWriter<Spotted>,
    mut troops: Query<(Entity, &Body, &mut Trooper, Has<Dead>, Option<&Seated>)>,
    mut rides: Query<(&Body, &mut Ride)>,
    ships: Query<&Body, With<super::extras::Ship>>,
) {
    let p = &mut *army;
    let now = clock.seconds;
    let Some(mark) = p.mark.filter(|m| !m.dead) else { return };
    // A lamp of one's own is seen as far as anybody by day.
    let far = SIGHT * (1.0 - if mark.shines { 0.0 } else { 0.45 * dark(&clock) });
    // Put somewhere else at once: what they saw a moment ago says nothing about the new place.
    let jumped = std::mem::replace(&mut p.before, mark.at).distance(mark.at) > 12.0;
    let mut any = (now - p.ship_saw < 0.5).then(|| ships.iter().next().map_or(Vec3::ZERO, |b| b.at));
    for (me, body, mut t, dead, seated) in &mut troops {
        if dead || seated.is_some() {
            t.sees = false;
            continue;
        }
        if now >= t.look_at || jumped {
            t.look_at = now + LOOK * (0.9 + 0.2 * (me.to_bits() % 5) as f64 / 5.0);
            let awake = t.guard.is_none() || p.watch.alarm || now < t.hot;
            let to = flat(mark.at) - flat(body.at);
            let (reach, wide) = if awake { (far, -0.3) } else { (ROUND_SIGHT.min(far), 0.45) };
            let d = to.length();
            t.sees = d < 3.0
                || d < reach
                    && to.dot(ahead(body.yaw)) > d * wide
                    && p.sight(&town.solids, body.at + Vec3::Y * 1.6, mark.at + Vec3::Y * if mark.car.is_some() { 1.0 } else { 1.3 });
        }
        t.sees &= !mark.sunk(body.at + Vec3::Y * 1.6);
        any = any.or(t.sees.then_some(body.at));
    }
    for (body, mut ride) in &mut rides {
        let manned = ride.crew.iter().any(|c| p.person(*c).is_some_and(|f| !f.dead && f.car.is_some()));
        let top = body.at + Vec3::Y * (ride.kind.facts().size.y - 0.3);
        if now >= ride.look_at || jumped {
            ride.look_at = now + LOOK;
            ride.sees = manned && top.distance(mark.at) < far * 1.1 && p.sight(&town.solids, top, mark.chest());
        }
        ride.sees &= !mark.sunk(top);
        any = any.or(ride.sees.then_some(body.at));
    }
    if let Some(from) = any {
        p.sighted(&mark, now);
        if now >= p.next_spotted {
            p.next_spotted = now + 1.0;
            spotted.write(Spotted { from, at: mark.at });
        }
    }
}

/// Shots, wounds, and the end of a chase that others decided.
pub fn hear(
    clock: Res<Clock>,
    mut army: ResMut<Army>,
    mut fired: MessageReader<Fired>,
    mut hits: MessageReader<HitAircraft>,
    mut setback: MessageReader<Setback>,
    mut restored: MessageReader<Restored>,
    ships: Query<&Body, With<super::extras::Ship>>,
    mut troops: Query<(Entity, &Body, &mut Trooper, &Health), Without<Dead>>,
    quiet: Query<&Muffled>,
) {
    let p = &mut *army;
    let now = clock.seconds;
    if setback.read().count() + restored.read().count() > 0 {
        p.hunt.stop(now);
        p.watch.alarm = false;
        p.teams.values_mut().for_each(|t| t.squad.calm());
    }
    p.heli_hurt += hits.read().map(|h| h.amount).sum::<f32>();
    let player = p.mark.map(|m| m.who);
    for f in fired.read() {
        let ours = troops.get(f.by).is_ok();
        if !ours && ships.iter().any(|s| crate::heli::passes(s.at, s.yaw, f.from, f.to) < 0.0) {
            p.heli_hurt += 26.0;
        }
        if Some(f.by) != player {
            continue;
        }
        let way = f.to - f.from;
        let heard = Muffled::reach(quiet.get(f.by).ok(), 110.0);
        for (who, body, mut t, _) in &mut troops {
            let chest = body.at + Vec3::Y * 1.2;
            if chest.distance(f.from) > heard && f.hit != Some(who) {
                continue;
            }
            // They hear where it came from; a shot at one of them is answered.
            (p.seen_at, p.spot) = (now, f.from.with_y(f.from.y - 1.4));
            let along = ((chest - f.from).dot(way) / way.length_squared().max(1e-3)).clamp(0.0, 1.0);
            if f.hit == Some(who) || chest.distance(f.from + way * along) < 4.0 {
                t.hot = now + HOT;
                if let Some(team) = p.teams.get_mut(&t.team) {
                    team.squad.provoked();
                }
            }
            p.noise |= t.guard.is_some();
        }
    }
    for (_, _, mut t, health) in &mut troops {
        let left = health.now + health.armour;
        if left < t.health - 0.5 {
            t.hurt_at = now;
            t.hot = now + HOT;
            p.noise |= t.guard.is_some();
        }
        t.health = left.min(uniform::HEALTH + uniform::ARMOUR);
    }
}

/// Whether a team is after the player now.
fn fights(p: &Army, guard: bool, now: f64) -> bool {
    let trail = p.unseen(now);
    match p.mark {
        Some(m) if m.dead => false,
        None => false,
        _ if guard => p.watch.alarm && trail < 30.0 && p.depot.off(flat(p.spot)) < GUARD_REACH,
        _ => p.hunt.on() && trail < crate::hunt::LOST,
    }
}

pub fn squads(
    clock: Res<Clock>,
    mut army: ResMut<Army>,
    mut out: Out,
    troops: Query<(Entity, &Body, &Trooper), (Without<Dead>, Without<Seated>)>,
) {
    let p = &mut *army;
    let now = clock.seconds;
    let Some(mark) = p.mark else { return };
    let trail = p.unseen(now);
    let spot = flat(p.spot);
    let fast = mark.car.is_some() && p.going.length() > 5.0;
    let ids: Vec<u32> = p.teams.keys().copied().collect();
    for id in ids {
        let members: Vec<Member> =
            troops.iter().filter(|(.., t)| t.team == id).map(|(_, b, t)| Member { id: t.number as u64, at: flat(b.at) }).collect();
        let on = fights(p, id == GUARDS, now);
        let near = members.iter().map(|m| m.at.distance(spot)).fold(f32::INFINITY, f32::min);
        let Some(mut team) = p.teams.remove(&id) else { continue };
        team.jobs.clear();
        if !on || trail > SEARCH {
            team.squad.calm();
        } else if !mark.gave_up && near < COME.0 + 10.0 {
            let (jobs, cry, smoke) = team.squad.step(now, &members, spot, fast);
            team.jobs = jobs;
            if let Some(cry) = cry {
                // The nearest to the player shouts at them, the next one at everybody else.
                let mut near: Vec<(f32, Entity)> =
                    troops.iter().filter(|(.., t)| t.team == id).map(|(who, b, _)| (flat(b.at).distance(spot), who)).collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                out.cry(p, near.first().map(|n| n.1), cry, now);
                if cry == Cry::Warn {
                    clear_street(p, &mut out, near.get(1).map(|n| n.1), members[0].at, now);
                }
            }
            if let Some(smoke) = smoke {
                p.smokes.push((Vec3::new(smoke.x, p.spot.y, smoke.y), now, 0.3));
                out.noise("smoke", Vec3::new(smoke.x, p.spot.y, smoke.y));
            }
        }
        p.teams.insert(id, team);
    }
}

/// Tells the police where to stay out: round each team and vehicle that fights, the player included, and round the roadblock.
pub fn fronts(
    clock: Res<Clock>,
    army: Res<Army>,
    mut front: ResMut<ArmyFront>,
    troops: Query<(&Body, &Trooper), (Without<Dead>, Without<Seated>)>,
    rides: Query<(&Body, &Ride)>,
) {
    let p = &*army;
    let now = clock.seconds;
    let spot = flat(p.spot);
    let mut next = ArmyFront::default();
    let mut add = |mut points: Vec<Vec2>| {
        points.retain(|q| q.distance(spot) < COME.0 + 10.0);
        if !points.is_empty() {
            points.push(spot);
            let middle = points.iter().sum::<Vec2>() / points.len() as f32;
            next.0.push((middle, points.iter().map(|q| q.distance(middle)).fold(0.0, f32::max) + 5.0));
        }
    };
    if p.unseen(now) <= SEARCH {
        for id in p.teams.keys().filter(|id| fights(p, **id == GUARDS, now)) {
            add(troops.iter().filter(|(_, t)| t.team == *id).map(|(b, _)| flat(b.at)).collect());
        }
        if p.hunt.on() {
            // The armoured ones fight from inside.
            rides.iter().filter(|(_, r)| r.sees && r.kind.facts().turret.is_some()).for_each(|(b, _)| add(vec![flat(b.at)]));
        }
    }
    next.0.extend(p.block.iter().map(|b| (b.plan.at, crate::ROADBLOCK)));
    front.set_if_neq(next);
}

/// They want everybody else out of the way. `who` says so.
pub fn clear_street(p: &mut Army, out: &mut Out, who: Option<Entity>, at: Vec2, now: f64) {
    let at = Vec3::new(at.x, p.spot.y, at.y);
    out.alarm.write(Alarm { at, kind: AlarmKind::WeaponDrawn, by: None, reach: 45.0 });
    if now >= p.next_people && p.folk.iter().any(|f| f.role == Role::Civilian && !f.dead && f.at.distance(at) < 40.0) {
        p.next_people = now + PEOPLE_AGAIN;
        let n = p.dice.roll() as usize % PEOPLE.len();
        out.say("Soldier", PEOPLE[n]);
        out.voice(who, Cue::MoveAlong);
    }
}

/// What all soldiers share in one frame.
struct Frame<'a> {
    solids: &'a Solids,
    cars: Vec<Plan>,
    /// Those nobody shoots over.
    tall: Vec<Plan>,
    now: f64,
    dt: f32,
    plans: u32,
    covers: u32,
}

/// Walks to `to` and says whether it is there.
fn go(f: &mut Frame, body: &Body, t: &mut Trooper, walk: &mut Walk, to: Vec2, speed: f32) -> bool {
    let to = f.solids.ashore(to);
    walk.way = t.walker.way(f.solids, &f.cars, body.at, to, f.now, f.dt, &mut f.plans);
    walk.speed = speed;
    flat(body.at).distance(to) < 0.6
}

pub fn act(
    clock: Res<Clock>,
    town: Res<Town>,
    mut army: ResMut<Army>,
    mut out: Out,
    rides: Query<&Ride>,
    mut troops: Query<(Entity, &Body, &mut Trooper, &mut Walk, &mut Act, Option<&Seated>), Without<Dead>>,
    mut fallen: Query<&mut Walk, (With<Trooper>, With<Dead>)>,
) {
    fallen.iter_mut().for_each(|mut walk| *walk = Walk::default());
    let p = &mut *army;
    let now = clock.seconds;
    let Some(mark) = p.mark else { return };
    let still = || p.cars.iter().filter(|c| c.velocity.length() < 2.0);
    let (cars, tall) = (still().map(|c| c.plan).collect(), still().filter(|c| c.tall).map(|c| c.plan).collect());
    let mut f = Frame { solids: &town.solids, cars, tall, now, dt: clock.dt, plans: PLANS, covers: COVERS };
    p.aimed.retain(|a| now - a.1 < 0.6);
    let mut taken: Vec<(u32, Vec2)> = troops.iter().filter_map(|t| Some((t.2.number, t.2.cover?.hide))).collect();
    for (me, body, mut t, mut walk, mut act, seated) in &mut troops {
        let t = &mut *t;
        *walk = Walk::default();
        if !t.armed {
            t.armed = true;
            out.give.write(GiveWeapon { who: me, weapon: "rifle".into(), rounds: 300 });
        }
        let ride = t.ride.and_then(|r| rides.get(r).ok());
        let outside = ride.is_none_or(|r| r.out);
        if let Some(seated) = seated {
            let first = ride.is_none_or(|r| now - r.since > 0.5 * t.seat as f64);
            if outside && first && now >= t.ask_at || t.ride != Some(seated.car) && now >= t.ask_at {
                t.ask_at = now + 1.0;
                out.get_out.write(GetOut { who: me, dive: false });
            }
            continue;
        }
        let hot = now < t.hot;
        let on = fights(p, t.guard.is_some(), now) || hot && !mark.dead;
        if !outside && !(hot && ride.is_some_and(|r| r.doing == Doing::Home) && t.sees) {
            act.set_if_neq(Act::Move);
            board(p, &mut f, me, body, t, &mut walk, &mut out, ride);
            continue;
        }
        if !on {
            act.set_if_neq(Act::Move);
            t.cover = None;
            idle(p, &mut f, body, t, &mut walk);
            continue;
        }
        let spot = flat(if t.sees { mark.at } else { p.spot });
        let far = flat(body.at).distance(spot);
        let trail = p.unseen(now);
        if let Some(post) = t.post {
            if far > POST && !hot {
                act.set_if_neq(Act::Move);
                if go(&mut f, body, t, &mut walk, post, squad::RUN) {
                    let face = p.block.as_ref().map(|b| crate::block::face(&b.plan, post));
                    *walk = Walk { face, ..Walk::default() };
                }
                continue;
            }
            if far <= POST {
                t.post = None;
            }
        }
        if trail > SEARCH {
            act.set_if_neq(Act::Aim(0.0));
            search(p, &mut f, body, t, &mut walk);
            continue;
        }
        fight(p, &mut f, &mut taken, me, body, t, &mut walk, &mut act, &mut out, spot, trail);
    }
}

/// In a cover, or leaning out of it.
fn near(at: Vec2, c: cover::Spot) -> bool {
    at.distance(c.hide).min(at.distance(c.peek)) < 0.9
}

fn fight(
    p: &mut Army,
    f: &mut Frame,
    taken: &mut Vec<(u32, Vec2)>,
    me: Entity,
    body: &Body,
    t: &mut Trooper,
    walk: &mut Walk,
    act: &mut Mut<Act>,
    out: &mut Out,
    spot: Vec2,
    trail: f32,
) {
    let Some(mark) = p.mark else { return };
    let now = f.now;
    let at = flat(body.at);
    let far = at.distance(spot);
    let enemy = Vec3::new(spot.x, if t.sees { mark.at.y } else { p.spot.y }, spot.y);
    let team = p.teams.get(&t.team);
    let job = team.and_then(|q| q.jobs.iter().find(|j| j.0 == t.number as u64)).map_or(Job::Suppress, |j| j.1);
    let mut job = if now < t.holds { Job::Suppress } else { job };
    let may_fire = team.is_some_and(|q| q.squad.may_fire(now)) || now < t.hot;
    let face = yaw_of(spot - at);
    if far > COME.0 && job == Job::Suppress {
        // Nearer first, not in a straight row.
        let side = ahead(yaw_of(at - spot) + ((t.number % 5) as f32 - 2.0) * 0.16);
        t.cover = None;
        go(f, body, t, walk, spot + side * COME.1, squad::RUN);
        act.set_if_neq(Act::Move);
        return;
    }
    // Seeing says nothing about vehicles, and one who does not see may stand behind a wall.
    let in_face = cover::in_face(f.solids, &f.tall, body.at, enemy, !t.sees);
    let nobody = p.free_line(me, at, spot, 0.6, guns::scatter(far));
    let clear = nobody && !in_face;
    let there = match job {
        Job::Suppress => t.cover.is_none_or(|c| near(at, c)),
        Job::Flank(to) => at.distance(to) < 1.0,
    };
    t.tried = if there || at.distance(t.tried.0) > 1.0 { (at, 0.0) } else { (t.tried.0, t.tried.1 + f.dt) };
    if t.tried.1 > HEMMED {
        (t.holds, t.tried) = (now + ASIDE.1, (at, 0.0));
        taken.retain(|o| o.0 != t.number);
        if cover::sees(f.solids, &f.tall, body.at, at, enemy) {
            (t.cover, t.cover_for, t.cover_at, t.stuck) = (Some(cover::Spot { hide: at, peek: at }), spot, now, true);
            t.brain.ready(now);
            taken.push((t.number, at));
        } else {
            // Nothing to be done from here: another cover, at once.
            t.shunned.retain(|s| now < s.1);
            t.shunned.extend(t.cover.take().filter(|_| job == Job::Suppress).map(|c| (c.hide, now + SHUNNED)));
            t.cover_at = f64::NEG_INFINITY;
        }
        job = Job::Suppress;
    }
    let useless = t.stuck && now >= t.holds && !(t.sees && clear);
    let stale = useless || t.cover.is_none_or(|_| t.cover_for.distance(spot) > 8.0);
    if job == Job::Suppress && stale && now - t.cover_at > 2.5 && f.covers > 0 {
        f.covers -= 1;
        (t.cover_at, t.cover_for, t.stuck) = (now, spot, false);
        t.shunned.retain(|s| now < s.1);
        let others: Vec<Vec2> = taken.iter().filter(|o| o.0 != t.number).map(|o| o.1).chain(t.shunned.iter().map(|s| s.0)).collect();
        // The player's own car is no cover from the player.
        let [cars, tall] = [&f.cars, &f.tall].map(|c| c.iter().copied().filter(|c| !c.holds(spot, 0.5)).collect::<Vec<Plan>>());
        t.cover = cover::find(f.solids, &cars, &tall, body.at, enemy, COVER_REACH, &others);
        taken.retain(|o| o.0 != t.number);
        taken.extend(t.cover.map(|c| (t.number, c.hide)));
    }
    let mut sense = Sense {
        now,
        distance: far,
        sees: t.sees,
        clear,
        unseen: trail,
        may_fire,
        gave_up: mark.gave_up,
        job,
        placed: t.cover.is_none_or(|c| near(at, c)),
        hurt: now - t.hurt_at < 0.1,
        free_gun: p.aimed.len() < squad::AIMED || p.aimed.iter().any(|a| a.0 == me),
    };
    let stands = if job == Job::Suppress { sense.placed } else { far < squad::CLOSE };
    // One who ducks behind a truck is where they should be; one who leans out and still has it before them is not.
    let out_of_cover = || t.cover.is_none_or(|c| c.hide == c.peek || at.distance(c.peek) < at.distance(c.hide));
    let hindered = !nobody || in_face && out_of_cover();
    let blocked = stands && t.sees && may_fire && hindered && !mark.gave_up && far <= squad::FAR;
    t.blocked = t.blocked.or(Some(now)).filter(|_| blocked);
    if t.blocked.is_some_and(|b| now - b > BLOCKED) && now - t.aside_at > ASIDE.0 && f.covers > 0 {
        f.covers -= 1;
        t.aside_at = now;
        let number = t.number;
        let others = || taken.iter().filter(move |o| o.0 != number).map(|o| o.1);
        let good = |q: Vec2| {
            others().all(|o| o.distance(q) > APART)
                && t.shunned.iter().all(|s| now >= s.1 || s.0.distance(q) > APART)
                && p.free_line(me, q, spot, 0.9, guns::scatter(q.distance(spot)))
                // Nor into the line of another soldier.
                && others().all(|o| guns::clear_of(o, spot, [q].into_iter(), 0.6, guns::scatter(o.distance(spot))))
                && crate::nav::stands(f.solids, body.at.y, q, &f.cars)
                && cover::sees(f.solids, &f.cars, body.at, q, enemy)
        };
        if let Some(q) = guns::aside(at, spot, squad::KEEP + 2.0, t.number.is_multiple_of(2), good) {
            (t.cover, t.cover_for, t.cover_at, t.stuck) = (Some(cover::Spot { hide: q, peek: q }), spot, now, false);
            (t.blocked, t.holds) = (None, now + ASIDE.1);
            t.brain.ready(now);
            (sense.job, sense.placed) = (Job::Suppress, false);
            taken.retain(|o| o.0 != t.number);
            taken.push((t.number, q));
        }
    }
    let (step, fire) = t.brain.step(&sense);
    let mut there = true;
    let calm = if fire == Fire::No { squad::RUN } else { squad::CAREFUL };
    match step {
        // From the cover to where they lean out is only a metre, so they go all the way.
        Move::Cover => {
            there = t.cover.is_none_or(|c| go(f, body, t, walk, c.hide, calm) && (c.hide == c.peek || at.distance(c.hide) < 0.3))
        }
        Move::Peek => {
            let lean = |c: cover::Spot| c.hide == c.peek || at.distance(c.peek) < 0.3;
            there = t.cover.is_none_or(|c| go(f, body, t, walk, c.peek, squad::CAREFUL) && lean(c));
        }
        Move::To(to) => there = go(f, body, t, walk, to, calm),
        Move::Back => {
            go(f, body, t, walk, at + (at - spot).normalize_or(Vec2::Y) * 4.0, squad::CAREFUL);
        }
    }
    if there && step != Move::Back {
        (walk.way, walk.speed) = (Vec2::ZERO, 0.0);
    }
    let low = step == Move::Cover && there && t.cover.is_some();
    walk.face = (fire != Fire::No || there).then_some(face);
    let chest = if t.sees { mark.chest() } else { enemy + Vec3::Y };
    let pitch = (chest.y - body.at.y - 1.45).atan2(far.max(0.5));
    // Bursts, each soldier in a time of their own.
    let burst = (now + t.number as f64 * 0.41) % 1.7 < 0.9;
    let mut shoot = |target: Vec3, skill: f32| {
        if burst && now >= t.attack_at {
            t.attack_at = now + 0.2;
            out.attack.write(Attack { who: me, target, skill });
        }
        if burst { Act::Fire(pitch) } else { Act::Aim(pitch) }
    };
    let show = match fire {
        Fire::Shoot(skill) => {
            p.aimed.retain(|a| a.0 != me);
            p.aimed.push((me, now));
            shoot(chest, skill)
        }
        // Never when somebody else is near where it goes.
        Fire::Suppress if clear => {
            let off = Vec3::new(p.dice.between(-1.3, 1.3), p.dice.between(-0.6, 0.5), p.dice.between(-1.3, 1.3));
            shoot(chest + off, 0.05)
        }
        Fire::Aim | Fire::Suppress => Act::Aim(pitch),
        Fire::No if low => Act::Cover,
        Fire::No => Act::Move,
    };
    act.set_if_neq(show);
}

/// Back into the vehicle. A seat whose soldier fell is left empty, but somebody has to drive.
fn board(p: &Army, f: &mut Frame, me: Entity, body: &Body, t: &mut Trooper, walk: &mut Walk, out: &mut Out, ride: Option<&Ride>) {
    let (Some(ride), Some(it)) = (ride, t.ride) else { return };
    let Some(car) = p.car(it) else { return };
    if ride.crew.iter().find(|c| p.alive(**c)) == Some(&me) {
        t.seat = 0;
    }
    (t.cover, t.post) = (None, None);
    let door = door(ride.kind, &car.plan, t.seat);
    if flat(body.at).distance(door) < 1.3 {
        walk.face = Some(yaw_of(car.plan.at - flat(body.at)));
        if f.now >= t.ask_at {
            t.ask_at = f.now + 1.0;
            // Never by force: core takes a car away from its owner when somebody takes the wheel by force.
            out.get_in.write(GetIn { who: me, car: it, seat: t.seat, force: false });
        }
    } else {
        go(f, body, t, walk, door, squad::RUN);
    }
}

/// Looks round where the player was, rifle up.
fn search(p: &Army, f: &mut Frame, body: &Body, t: &mut Trooper, walk: &mut Walk) {
    let spot = flat(p.spot);
    let turn = (f.now / 9.0).floor() as f32;
    let goal = spot + ahead(t.number as f32 * 2.4 + turn * 1.3) * (5.0 + (t.number % 4) as f32 * 4.0);
    let far = flat(body.at).distance(spot);
    t.cover = None;
    if go(f, body, t, walk, goal, if far > 30.0 { squad::RUN } else { squad::CAREFUL }) {
        *walk = Walk { face: Some(crate::wrap(goal.x + (f.now as f32 * 0.7).sin() * 1.4)), ..Walk::default() };
    }
}

/// Nothing to fight: guards walk their round, others go away from the player.
fn idle(p: &Army, f: &mut Frame, body: &Body, t: &mut Trooper, walk: &mut Walk) {
    let at = flat(body.at);
    let Some(guard) = t.guard else {
        let from = p.mark.map_or(at, |m| flat(m.at));
        go(f, body, t, walk, at + (at - from).normalize_or(Vec2::Y) * 20.0, 3.0);
        return;
    };
    let round = &p.depot.guards[guard];
    let point = round[t.leg % round.len()];
    if at.distance(point) < 0.7 || f.now < t.wait {
        if f.now >= t.wait && round.len() > 1 {
            // A look round at each corner.
            t.wait = f.now + 4.0;
            t.leg += 1;
        }
        // A post looks out of the gate, or down the yard.
        let out = if point.distance(p.depot.gate) < 12.0 { -std::f32::consts::FRAC_PI_2 } else { yaw_of(p.depot.middle() - at) };
        *walk = Walk { face: Some(out + (f.now as f32 * 0.5 + guard as f32).sin() * 0.7), ..Walk::default() };
    } else {
        go(f, body, t, walk, point, if at.distance(point) > 40.0 { squad::RUN } else { GUARD_WALK });
    }
}

/// How a soldier's shot looks on whatever a mounted round hit; shared with the guns on vehicles.
pub fn round_ends(p: &Army, out: &mut Out, by: Entity, from: Vec3, to: Vec3, hit: Option<Entity>, player_takes: f32) {
    let way = (to - from).normalize_or(Vec3::Z);
    out.more.fired.write(Fired { by, from, to, hit });
    out.effect(Fx::Muzzle, from, way, 1.4);
    out.effect(Fx::Tracer, from, to - from, 1.0);
    let Some(who) = hit else {
        let wet = to.y < crate::SEA;
        out.effect(if wet { Fx::Splash } else { Fx::Dust }, if wet { to.with_y(crate::SEA) } else { to }, -way, 0.8);
        return;
    };
    if p.car(who).is_some() {
        out.more.shot_car.write(crate::wants::ShotCar { car: who, by: Some(by), amount: guns::ROUND, at: to, way });
        out.effect(Fx::Spark, to, -way, 1.0);
    } else {
        let amount = if p.mark.is_some_and(|m| m.who == who) { player_takes } else { guns::ROUND };
        out.more.hurt.write(oc_contract::Hurt { who, by: Some(by), amount, how: oc_contract::Harm::Shot, at: to, push: way * 3.0 });
    }
}
