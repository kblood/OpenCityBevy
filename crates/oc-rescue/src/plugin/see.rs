//! What is going on in the streets: who lies there, what burns, what stands in the way, who phones, and where it is dangerous.

use super::{
    ATTACKS, Asked, Attacked, CarSeen, Duty, Fallen, Folk, Hand, Out, RESCUE, Rescue, Standing, TRAFFIC, Unit, VEHICLES, crew::AtTheDoor,
    line,
};
use crate::{
    Plan,
    calls::{Need, Passer},
    care::Cause,
    flat, over_water, roads,
    wants::{Aid, Fronts, Lies, Overturned, Patient, PhoneStopped, Phoned},
    water::Blaze,
};
use bevy::prelude::*;
use oc_contract::{
    Act, Alarm, AlarmKind, Body, Clock, Dead, Died, Fired, Fx, Harm, Hurt, Keeper, OffRoad, Owner, Person, Player, Role, Seated, Town,
    Vehicle, View,
};

/// Seconds between two looks at everybody while none of us is about.
const LOOK: f64 = 0.2;
const SCAN: f64 = 0.5;
/// An empty car may stand in a lane for so long.
const IN_THE_WAY: f64 = 25.0;
/// So long it has to stand still again after a push.
const PUSHED: f64 = 5.0;
/// Then the drivers who stand this near to it wait for so long before one of them phones.
const HELD_UP: (f32, f64) = (16.0, 8.0);
/// It stands in a lane when it is this near to the middle of one.
const LANE: f32 = 1.6;
/// For so many newly parked cars we look up in one scan whether they stand in a lane.
const LOOK_UP: usize = 3;
/// Farther than this from the player nothing is looked after: nobody would see it.
const AROUND: f32 = 260.0;
/// Officers are told after so many seconds that no ambulance can be sent.
const NONE_FREE: f64 = 60.0;
/// The vehicles show the fire of a new wreck themselves for so long; then it is ours.
const THEIRS: f64 = 9.0;
const FLAMES: usize = 4;
const SEEN_FROM: f32 = 130.0;

/// Reads the graph once, and takes a picture of everybody for this frame's systems.
pub fn observe(
    clock: Res<Clock>,
    town: Res<Town>,
    fronts: Res<Fronts>,
    mut rescue: ResMut<Rescue>,
    people: Query<(Entity, &Body, &Person, Option<&Owner>, Has<Dead>, Option<&Seated>, Option<&Act>, Option<&Lies>, Has<Player>)>,
    cars: Query<(Entity, &Body, &Vehicle, &Owner, Has<OffRoad>, Has<Overturned>)>,
    cleared: Option<Res<oc_contract::Cleared>>,
) {
    let r = &mut *rescue;
    if let Some(c) = cleared.filter(|c| c.is_changed()) {
        r.held.clone_from(&c);
    }
    if !r.loaded {
        r.loaded = true;
        r.strips = town.city.parking.iter().map(|s| (s.from.into(), s.to.into())).collect();
        let text = oc_platform::fs::read_to_string(town.folder.join("graph.json")).map_err(|e| e.to_string());
        match text.and_then(|t| roads::Roads::parse(&t)) {
            Ok(roads) => r.roads = roads,
            Err(e) => warn!("no roads for the ambulance: {e}"),
        }
    }
    if fronts.is_changed() {
        r.danger.fronts.clone_from(&fronts.0);
    }
    if r.out == 0 && clock.seconds < r.look_at {
        return;
    }
    r.look_at = clock.seconds + LOOK;
    r.cars.clear();
    r.cars.extend(cars.iter().map(|(who, body, car, owner, off_road, lies)| CarSeen {
        who,
        plan: Plan { at: flat(body.at), yaw: body.yaw, half: Vec2::new(body.half.x, body.half.z) },
        y: body.at.y,
        velocity: flat(body.velocity),
        keeper: car.keeper,
        owner: owner.0,
        empty: car.seats.iter().all(Option::is_none),
        wreck: car.shape <= 0.0,
        on_fire: car.on_fire,
        off_road,
        lies,
    }));
    r.folk.clear();
    r.folk.extend(people.iter().map(|(who, body, person, owner, dead, seated, act, lies, player)| {
        let car = seated.map(|s| s.car);
        let place = car.and_then(|c| cars.get(c).ok()).map_or(body.at, |c| c.1.at);
        let limp = act.is_some_and(|a| *a == Act::Limp);
        let at = lies.filter(|l| (dead || limp) && l.0.distance(place) < 12.0).map_or(place, |l| l.0);
        Folk { who, at, role: person.role, dead, car, limp, owner: owner.map_or("core", |o| o.0), player }
    }));
}

/// Twice a second: what is there to do, and who saw it.
pub fn notice(
    clock: Res<Clock>,
    town: Res<Town>,
    view: Option<Res<View>>,
    mut rescue: ResMut<Rescue>,
    mut phoned: MessageReader<Phoned>,
    mut stopped: MessageReader<PhoneStopped>,
    units: Query<&Unit>,
    kept: Query<(Entity, &Patient)>,
    mut out: Out,
) {
    let r = &mut *rescue;
    let now = clock.seconds;
    for p in phoned.read() {
        r.calls.phoned(p.who.to_bits(), p.at, now + p.in_seconds as f64);
    }
    for s in stopped.read() {
        r.calls.hung_up(s.who.to_bits());
    }
    // After the loading of another game the clock may be behind.
    if now < r.scan_at && r.scan_at - now < 2.0 * SCAN {
        return;
    }
    r.scan_at = now + SCAN;
    let Some(here) = r.player().map(|p| flat(p.at)) else { return };
    let near = |p: Vec2| p.distance(here) < AROUND && !over_water(p);

    let Rescue { folk, cars, calls, fallen, asked, blazes, standing, roads, danger, .. } = r;
    danger.step(now, |at| folk.iter().any(|f| f.role == Role::Officer && !f.dead && flat(f.at).distance(at) < 25.0));
    asked.retain(|a| {
        let stays = kept.contains(a.who);
        // Whoever died meanwhile lies there like others, and whoever is on the way to them still comes.
        if !stays && !folk.iter().any(|f| f.who == a.who && f.dead) {
            calls.forget(a.who.to_bits(), Need::Medic);
        }
        stays
    });
    for (who, _) in &kept {
        let Some(f) = folk.iter().find(|f| f.who == who && !f.dead) else { continue };
        let n = asked.iter().position(|a| a.who == who).unwrap_or_else(|| {
            asked.push(Asked { who, since: now, over: false });
            asked.len() - 1
        });
        let (a, what) = (&mut asked[n], who.to_bits());
        if a.over {
            continue;
        }
        if calls.find(what, Need::Medic).is_some_and(|i| i.taken) {
            a.since = now;
        }
        let ours = f.car.is_none() && !f.player && f.role != Role::Story && near(flat(f.at));
        // Until a second ambulance were there, the officers would have waited too long.
        if !ours || calls.tried(what, Need::Medic) || now - a.since > NONE_FREE {
            a.over = true;
            calls.forget(what, Need::Medic);
            out.aid(who, Aid::NoWay);
        } else {
            calls.there(what, Need::Medic, f.at, now);
            calls.radioed(what, Need::Medic);
        }
    }
    // The picture of everybody may be a moment older than the news of a death.
    fallen.retain(|who, f| now - f.since < 2.0 || folk.iter().any(|f| f.who == *who && f.dead));
    for f in folk.iter().filter(|f| f.dead && f.in_reach(cars) && !f.player && f.role != Role::Story && near(flat(f.at))) {
        fallen.entry(f.who).or_insert(Fallen { cause: Cause::Shot, since: now });
        if f.anyones() {
            calls.there(f.who.to_bits(), Need::Medic, f.at, now);
        }
    }

    blazes.retain(|who, _| cars.iter().any(|c| c.who == *who && c.wreck));
    standing.retain(|_, s| now - s.seen < 3.0 * SCAN);
    let mut look_up = LOOK_UP;
    for c in cars.iter().filter(|c| !c.off_road && c.keeper != Keeper::Story && near(c.plan.at)) {
        let at = Vec3::new(c.plan.at.x, c.y, c.plan.at.y);
        if c.wreck {
            let blaze = blazes.entry(c.who).or_insert(Blaze::new(now));
            blaze.step(now, calls.find(c.who.to_bits(), Need::Fire).is_some_and(|i| i.taken));
            if !blaze.out {
                calls.there(c.who.to_bits(), Need::Fire, at, now);
            } else if !c.lies && c.velocity.length() < 0.3 && c.owner == VEHICLES {
                calls.there(c.who.to_bits(), Need::Tow, at, now);
            }
            continue;
        }
        if c.on_fire {
            calls.there(c.who.to_bits(), Need::Fire, at, now);
            continue;
        }
        let ownerless = match c.owner {
            // Its driver only got out for a look, or to shout, as long as it is not nobody's.
            TRAFFIC => c.keeper == Keeper::Nobody,
            // A parked car too, once somebody has pushed it into a lane.
            "core" | "economy" | VEHICLES | RESCUE => c.keeper != Keeper::Player,
            _ => false,
        };
        // One on its side has to be set up first: no truck could pull it away like that.
        // Nor is one in the way whose crew is at work beside it.
        let at_work = units.get(c.who).is_ok_and(|u| u.duty != Duty::Lost);
        if !c.empty || !ownerless || at_work || c.lies {
            continue;
        }
        if c.velocity.length() > 0.2 {
            // Somebody pushes it: it is still the same one in the way.
            if let Some(s) = standing.get_mut(&c.who) {
                s.seen = now;
            }
            continue;
        }
        let s = standing.entry(c.who).or_insert(Standing { at: c.plan.at, since: now, in_lane: None, seen: now });
        s.seen = now;
        if s.at.distance(c.plan.at) > 1.0 {
            (s.at, s.since, s.in_lane) = (c.plan.at, s.since.max(now + PUSHED - IN_THE_WAY), None);
        }
        if now - s.since > IN_THE_WAY {
            if s.in_lane.is_none() && look_up > 0 {
                look_up -= 1;
                s.in_lane = Some(roads.nearest(c.plan.at, None, false).is_some_and(|l| l.off < LANE));
                if s.in_lane == Some(true) {
                    info!("{now:.1} an empty car of {} is in the way at {:.0}, {:?}", c.owner, c.plan.at, c.keeper);
                }
            }
            if s.in_lane == Some(true) {
                calls.there(c.who.to_bits(), Need::Tow, at, now);
                let stands = |car: Entity| cars.iter().any(|o| o.who == car && o.velocity.length() < 0.5);
                let held_up = |f: &Folk| !f.dead && !f.player && f.car.is_some_and(stands) && f.at.distance(at) < HELD_UP.0;
                if now - s.since > IN_THE_WAY + HELD_UP.1 && folk.iter().any(held_up) {
                    calls.reported(c.who.to_bits(), Need::Tow);
                }
            }
        }
    }

    if calls.list.is_empty() {
        return;
    }
    let able = |f: &&Folk| {
        !f.dead && !f.limp && !f.player && f.car.is_none() && matches!(f.role, Role::Civilian | Role::Shopkeeper | Role::Officer)
    };
    let passers: Vec<Passer> = folk.iter().filter(able).map(|f| Passer { who: f.who.to_bits(), at: f.at }).collect();
    let begin = calls.step(&passers, now, |what, eye| line(&town.solids, eye + Vec3::Y * 1.6, what + Vec3::Y * 0.8));
    let ear = view.map(|v| v.eye);
    for (who, need) in begin {
        info!("{now:.1} somebody phones: {need:?}");
        let at = passers.iter().find(|p| p.who == who).map(|p| p.at);
        if at.zip(ear).is_some_and(|(a, e)| a.distance(e) < 22.0) {
            let text = match need {
                Need::Medic => "Hello? Somebody is hurt here. Send an ambulance!",
                Need::Fire => "Hello? A car is burning in the street!",
                Need::Tow => "Hello? There is a car in the way that nobody moves.",
            };
            out.says("Passer-by", text);
        }
    }
    if r.news_at.is_none() && calls.list.iter().any(|i| i.known) {
        r.news_at = Some(now);
        let text = "The city's medics, fire crews and tow drivers are out again today. Give way to the sirens, and stay off the hoses. \
                    If you need patching up yourself: there is a medic at the doors of every hospital, for a fee.";
        out.news.write(crate::wants::News(text.into()));
    }
}

/// Shots and explosions, and what brought somebody down.
pub fn hear(
    clock: Res<Clock>,
    mut rescue: ResMut<Rescue>,
    mut fired: MessageReader<Fired>,
    mut alarms: MessageReader<Alarm>,
    mut died: MessageReader<Died>,
    mut hurts: MessageReader<Hurt>,
    ours: Query<(&Body, Option<&Hand>), Or<(With<Hand>, With<AtTheDoor>)>>,
) {
    let (r, now) = (&mut *rescue, clock.seconds);
    fired.read().for_each(|f| r.danger.shot(flat(f.from), now));
    alarms.read().filter(|a| a.kind == AlarmKind::Blast).for_each(|a| r.danger.blast(flat(a.at), now));
    let attacked = |who: Entity, by: Option<Entity>| {
        let (body, hand) = ours.get(who).ok()?;
        Some(Attacked { unit: hand.map_or(who, |h| h.unit), by: by.filter(|by| *by != who), at: flat(body.at), now })
    };
    // Whom a car only knocked over gets up and goes on.
    let hurts = hurts.read().filter(|h| h.how != Harm::Car && h.by.is_some_and(|by| by != h.who));
    r.attacks.extend(hurts.filter_map(|h| attacked(h.who, h.by)));
    for d in died.read() {
        r.attacks.extend(attacked(d.who, d.by));
        let cause = match d.how {
            Harm::Fist => Cause::Fist,
            Harm::Blunt => Cause::Blunt,
            Harm::Blade => Cause::Blade,
            Harm::Car => Cause::Car,
            Harm::Fall => Cause::Fall,
            Harm::Fire => Cause::Fire,
            Harm::Blast => Cause::Blast,
            Harm::Shot => Cause::Shot,
        };
        r.fallen.insert(d.who, Fallen { cause, since: now });
    }
    // The last one counts for each vehicle.
    let mut seen: Vec<Entity> = vec![];
    if r.attacks.len() > 1 {
        r.attacks.reverse();
        r.attacks.retain(|a| {
            seen.len() < ATTACKS && !seen.contains(&a.unit) && {
                seen.push(a.unit);
                true
            }
        });
        r.attacks.reverse();
    }
}

/// Whoever phones has the phone at the ear. The crowd takes their pose back when we stop.
pub fn callers(clock: Res<Clock>, rescue: Res<Rescue>, mut people: Query<&mut Act>) {
    for who in rescue.calls.talking(clock.seconds) {
        if let Some(who) = Entity::try_from_bits(who)
            && let Ok(mut act) = people.get_mut(who)
            && matches!(*act, Act::Move | Act::Talk)
        {
            *act = Act::CallPhone;
        }
    }
}

/// Wrecks burn on until somebody puts them out. The nearest few are seen.
pub fn fires(clock: Res<Clock>, view: Option<Res<View>>, mut rescue: ResMut<Rescue>, mut out: Out) {
    let Some(view) = view else { return };
    let (r, now) = (&mut *rescue, clock.seconds);
    if r.blazes.is_empty() || now < r.flame_at && r.flame_at - now < 1.0 {
        return;
    }
    r.flame_at = now + 0.28;
    let burning = |c: &&CarSeen| r.blazes.get(&c.who).is_some_and(|b| !b.out && now - b.since > THEIRS);
    let mut seen = 0;
    for c in r.cars.iter().filter(burning) {
        let at = Vec3::new(c.plan.at.x, c.y, c.plan.at.y);
        if at.distance(view.eye) > SEEN_FROM || seen == FLAMES {
            continue;
        }
        seen += 1;
        let size = r.blazes.get(&c.who).map_or(0.0, Blaze::size);
        let nose = crate::ahead(c.plan.yaw) * c.plan.half.y * 0.55;
        let engine = at + Vec3::new(nose.x, 0.85, nose.y);
        out.fx(Fx::Flame, engine, Vec3::Y * 1.6, 0.4 + 0.6 * size);
        out.fx(Fx::Smoke, engine + Vec3::Y * 0.6, Vec3::Y * 1.8, 1.2);
    }
}
