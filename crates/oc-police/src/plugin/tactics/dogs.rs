//! The dog team: one dog in a hunt, which came in the car of a crew that is out looking for somebody on foot. It follows the trail
//! with its handler behind, is let go after a warning, and holds the player by the sleeve.

use crate::{
    ahead,
    dog::{self, Grip, Held},
    flat, force, nav, officer,
    plugin::{Cop, Duty, Out, POLICE, Police, Unit, boats::Aboard, line, officers},
    wants::{Dog, PlayerHeld},
    yaw_of,
};
use bevy::prelude::*;
use oc_city::collide::clouded;
use oc_contract::{
    Action, Body, Clock, Cue, Dead, Focus, Harm, Health, Hurt, Notice, Owner, Player, Pressed, Prompt, Seated, Town, View, Walk,
};

/// The crew is this near to the last known place, and the trail begins this near to it.
const CREW: f32 = 45.0;
const BEGINS: f32 = 14.0;
/// It tells its handler this often where the trail leads.
const TELLS: f64 = 4.0;
/// The crew does not go back to the car sooner than this after the dog stopped.
const STAYS: f64 = 10.0;
/// A shot this near frightens it.
const SCARES: f32 = 16.0;
/// Two points of a trail are never farther apart.
const LEAP: f32 = 8.0;
/// No use following a trail older than this.
const COLD: f64 = 110.0;
/// It tries this long to get to the next point of a trail: that may lie on a roof, or behind a door somebody shut.
const GIVES_UP: f64 = 20.0;
/// After this long on the way to the car it is taken away as soon as nobody looks.
const BOARDS: f64 = 15.0;
/// Farther than this from somebody it no longer has them by the sleeve.
const SLIPS: f32 = 3.0;
/// An officer who sees them from this near comes with the handcuffs, and the dog waits for that.
const COMES: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mood {
    /// With its handler, at least until then.
    Heel(f64),
    /// Nose down, to the next point of the trail.
    Track(Vec2),
    /// The handler warns, since then.
    Warns(f64),
    /// Let go, since then.
    Chase(f64),
    Holds,
    /// They gave up there. It has let go and watches them, since an officer last had them in sight; `armed` with a weapon in the
    /// hand from the beginning.
    Guards {
        from: Vec2,
        since: f64,
        armed: bool,
    },
    /// Back into the car.
    Home,
}

#[derive(Component)]
pub struct Hound {
    unit: Entity,
    handler: Entity,
    mood: Mood,
    /// When it gives up the way to the next point, or to its car.
    until: f64,
    /// How old the trail is where it stands: when the suspect was there.
    scent: f64,
    told_at: f64,
    bark_at: f64,
    look_at: f64,
    sees: bool,
    /// Until then no shot frightens it, and nobody calls it back.
    bold: f64,
    grip: Grip,
    way: Vec2,
    speed: f32,
    face: Option<f32>,
    walker: nav::Walker,
    /// The handler's own way behind it.
    leash: nav::Walker,
}

impl Hound {
    /// The handler says it every time before the dog is let go.
    fn warns(&mut self, now: f64, out: &mut Out) {
        (self.mood, self.bark_at) = (Mood::Warns(now), now);
        out.threat("Stop, or I let the dog go!");
        out.voice(self.handler, Cue::LastWarning);
    }
}

/// What the rest of the police know of the dog.
#[derive(Default)]
pub struct Kennel {
    at: Option<Vec2>,
    used: bool,
    look_at: f64,
    held: Option<Entity>,
    /// They gave up to it once, and did not mean it.
    fooled: bool,
}
impl Kennel {
    pub fn holds(&self) -> bool {
        self.held.is_some()
    }
    /// Where the dog is: officers leave it some room.
    pub fn at(&self) -> Option<Vec2> {
        self.at
    }
}

/// Lets the dog out, and decides what it does.
pub fn dogs(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    view: Option<Res<View>>,
    mut police: ResMut<Police>,
    mut out: Out,
    mut units: Query<&mut Unit>,
    mut cops: Query<(Entity, &Body, &Cop, &mut Walk), (Without<Dead>, Without<Seated>, Without<Aboard>)>,
    mut dogs: Query<(Entity, &Body, &mut Hound)>,
) {
    let p = &mut *police;
    let now = clock.seconds;
    p.tactics.dog.at = dogs.iter().next().map(|d| flat(d.1.at));
    let Some(mark) = &p.mark else { return };
    let (there, on_foot) = (mark.at, mark.car.is_none() && !mark.flies && !mark.swims && !mark.dives && !mark.dead);
    let hunted = p.level.stars() >= dog::FROM_STARS
        && p.busted.is_none()
        && !mark.dead
        && now >= p.quiet_until
        && !force::embattled(&p.fronts, flat(there));
    let yields = mark.gave_up || p.arrest.is_some();
    let (armed, aiming, rides) = (mark.armed, mark.aiming, mark.car.is_some());
    let shot = now - p.shot_at < 0.4;
    if dogs.is_empty() {
        let kennel = &p.tactics.dog;
        let lost = !p.level.identified() && now - p.tactics.seen_at > dog::AFTER;
        if !hunted || kennel.used || !lost || now < kennel.look_at {
            return;
        }
        p.tactics.dog.look_at = now + 1.0;
        let Some(lead) = p.level.last_known() else { return };
        // Only with something to smell: whoever drove off left nothing.
        let Some((at, when)) = p.tactics.trail.scent(flat(lead), BEGINS).filter(|s| now - s.1 < COLD) else { return };
        // The team has other work.
        for (who, body, cop, _) in cops.iter().filter(|c| !p.tactics.crews.is_team(c.2.unit)) {
            let Some(unit) = units.get(cop.unit).ok().filter(|u| u.duty == Duty::Respond && u.out && now - u.since > 3.0) else { continue };
            let outside = unit.crew.iter().filter(|c| p.person(**c).is_some_and(|f| !f.dead && f.car.is_none())).count();
            let Some(car) = p.car(cop.unit) else { continue };
            // One goes with the dog, the other does not have to.
            if outside < 2 || flat(body.at).distance(flat(lead)) > CREW {
                continue;
            }
            let behind = car.plan.at - ahead(car.plan.yaw) * (car.plan.half.y + 0.7);
            let start = if nav::stands(&town.solids, body.at.y, behind, &[]) { behind } else { flat(body.at) };
            let place = Vec3::new(start.x, body.at.y, start.y);
            let hound = Hound {
                unit: cop.unit,
                handler: who,
                mood: Mood::Track(at),
                // The way from the car to where the trail begins is longer than from one point to the next.
                until: now + GIVES_UP + f64::from(start.distance(at) / dog::TRACKS),
                scent: when,
                told_at: now,
                bark_at: now + 2.0,
                look_at: 0.0,
                sees: false,
                bold: 0.0,
                grip: Grip::default(),
                way: Vec2::ZERO,
                speed: 0.0,
                face: None,
                walker: nav::Walker::default(),
                leash: nav::Walker::default(),
            };
            let own = Body { at: place, yaw: car.plan.yaw, velocity: Vec3::ZERO, half: Vec3::new(0.16, 0.35, 0.5) };
            commands.spawn((own, Owner(POLICE), Dog::default(), hound));
            p.tactics.dog.used = true;
            out.shout("Find them!");
            out.noise("bark", place);
            out.notice.write(Notice {
                text: "A POLICE DOG FOLLOWS YOUR TRAIL. A CAR OR WATER BREAKS IT".into(),
                big: false,
                answer: false,
            });
            return;
        }
        return;
    }
    let (eye, forward) = view.map_or((there, Vec3::Z), |v| (v.eye, v.forward));
    let cars = officers::outlines(&p.cars);
    for (me, body, mut hound) in &mut dogs {
        let h = &mut *hound;
        let here = flat(body.at);
        let far = here.distance(flat(there));
        if !cops.contains(h.handler) {
            // Another one of the crew takes it.
            let next = cops.iter().find(|c| c.2.unit == h.unit).map(|c| c.0);
            h.handler = next.unwrap_or(h.handler);
        }
        let handler = cops.get(h.handler).ok().map(|c| c.1.at);
        // Whoever has the suspect in sight runs to them, and the dog comes along instead of waiting for its leash.
        let runs = cops.get(h.handler).is_ok_and(|c| c.2.eye.sees);
        let working = units.get(h.unit).is_ok_and(|u| u.out && u.duty == Duty::Respond) && !force::embattled(&p.fronts, here);
        if !(hunted && working && handler.is_some()) {
            if h.mood != Mood::Home {
                (h.mood, h.until) = (Mood::Home, now + BOARDS);
            }
        } else if h.mood == Mood::Home {
            h.mood = Mood::Heel(now + 2.0);
        }
        if let Ok(mut unit) = units.get_mut(h.unit)
            && !matches!(h.mood, Mood::Home | Mood::Heel(_))
        {
            // The crew stays out as long as the dog has something to follow.
            unit.since = unit.since.max(now - STAYS);
            if let Some(search) = &mut unit.search {
                search.1 = search.1.max(now + STAYS);
            }
        }
        let chases = matches!(h.mood, Mood::Warns(_) | Mood::Chase(_) | Mood::Holds);
        let bold = now < h.bold && matches!(h.mood, Mood::Chase(_));
        let scared = shot && far < SCARES && !matches!(h.mood, Mood::Home | Mood::Guards { .. });
        if !bold && (scared || chases && (yields || !on_foot)) {
            h.mood = Mood::Heel(now + dog::RESTS);
        }
        if now >= h.look_at {
            h.look_at = now + 0.2;
            let (from, to) = (body.at + Vec3::Y * 0.6, there + Vec3::Y);
            h.sees = on_foot && far < dog::LETS_GO + 5.0 && line(&town.solids, from, to) && !clouded(&p.smokes, from, to);
        }
        let near = h.sees && far < dog::LETS_GO && !yields;
        let master = handler.map_or(here, flat);
        let mut goal = None;
        (h.face, h.speed) = (None, 0.0);
        match h.mood {
            Mood::Heel(until) => {
                if here.distance(master) > 1.8 {
                    goal = Some((master, dog::RETURNS));
                }
                // Not once more to where it lost the trail before.
                let news = |s: &(Vec2, f64)| now - s.1 < COLD && s.1 > h.scent;
                if now > until && near {
                    h.warns(now, &mut out);
                } else if now > until
                    && !p.level.identified()
                    && let Some((at, when)) = p.tactics.trail.scent(here, dog::NOSE).filter(news)
                {
                    (h.mood, h.scent, h.until) = (Mood::Track(at), when, now + GIVES_UP);
                }
            }
            Mood::Track(_) if near => h.warns(now, &mut out),
            Mood::Track(_) if now > h.until => {
                // All that is left of this trail lies behind the same wall: only what is fresher counts from here on.
                (h.mood, h.scent) = (Mood::Heel(now + dog::RESTS), now);
                out.shout("The dog has lost the trail.");
            }
            Mood::Track(at) => {
                if runs || here.distance(master) < dog::LEASH {
                    goal = Some((at, if runs { dog::SPRINTS * 0.7 } else { dog::TRACKS }));
                }
                if here.distance(at) < 0.8 {
                    if now - h.told_at > TELLS {
                        h.told_at = now;
                        p.level.told(Vec3::new(at.x, body.at.y, at.y), None, h.scent);
                    }
                    let trail = &p.tactics.trail;
                    // Only if it goes on from here, not where they got out of a car again.
                    if let Some((next, when)) = trail.after(h.scent).filter(|n| n.0.distance(at) < LEAP) {
                        (h.mood, h.scent, h.until) = (Mood::Track(next), when, now + GIVES_UP);
                    } else if trail.scent(here, dog::NOSE).is_none() {
                        // It ends here: they got into a car, or into the water.
                        h.mood = Mood::Heel(now + dog::RESTS);
                        out.shout("The dog has lost the trail.");
                    }
                }
            }
            Mood::Warns(since) => {
                h.face = Some(yaw_of(flat(there) - here));
                if now - since > dog::WARNING {
                    h.mood = if far < dog::LETS_GO + 5.0 { Mood::Chase(now) } else { Mood::Heel(now) };
                }
            }
            Mood::Chase(since) => {
                goal = Some((flat(there), dog::SPRINTS));
                // Its mouth and their sleeve: a thin wall or a shut door may be between them.
                let free = || line(&town.solids, body.at + Vec3::Y * 0.7, there + Vec3::Y * 0.9);
                if on_foot && far < dog::REACHES && (there.y - body.at.y).abs() < 1.2 && free() {
                    (h.mood, h.grip) = (Mood::Holds, Grip::default());
                    p.tactics.dog.held = Some(me);
                    let suspect = p.mark.as_ref().map(|m| m.suspect()).unwrap_or_default();
                    p.level.identify(&suspect, now);
                    out.shout("Hold still, and it will not hurt you!");
                } else if now - since > dog::TIRES {
                    h.mood = Mood::Heel(now + dog::RESTS);
                }
            }
            // They were taken somewhere else.
            Mood::Holds if far > SLIPS => h.mood = Mood::Heel(now + dog::RESTS),
            Mood::Holds => h.face = Some(yaw_of(flat(there) - here)),
            Mood::Guards { from, since, armed: before } => {
                h.face = Some(yaw_of(flat(there) - here));
                let comes = |c: &Cop, at: Vec3| c.eye.sees && now >= c.down_until && at.distance(there) < COMES;
                let arrested = p.arrest.is_some();
                if !arrested && (flat(there).distance(from) > dog::MOVES || aiming || armed && !before || shot || rides) {
                    // At once, and never again on their word.
                    (h.mood, h.bold) = (Mood::Chase(now), now + dog::TIRES);
                    (p.surrender, p.tactics.dog.fooled) = (false, true);
                    out.order("They are running! Get them!");
                } else if arrested || cops.iter().any(|c| comes(c.2, c.1.at)) {
                    h.mood = Mood::Guards { from, since: now, armed };
                } else if now - since > dog::GUARDS {
                    (h.mood, h.scent) = (Mood::Heel(now + dog::RESTS), now);
                    out.shout("Nobody comes. Here, leave them!");
                }
            }
            Mood::Home => {
                // It does not run after a car that drives off, but trots away.
                let stands = p.car(h.unit).filter(|c| c.velocity.length() < 2.0);
                let car = stands.map(|c| c.plan.at - ahead(c.plan.yaw) * (c.plan.half.y + 0.7));
                let hidden = far > 40.0 && !force::in_picture(eye, forward, here, 240.0);
                if car.is_some_and(|c| here.distance(c) < 1.4) || (car.is_none() || now > h.until) && hidden {
                    commands.entity(me).try_despawn();
                    continue;
                }
                let away = here + (here - flat(there)).normalize_or(Vec2::Y) * 20.0;
                goal = Some(car.map_or((away, dog::RETURNS), |c| (c, dog::SPRINTS * 0.7)));
            }
        }
        if h.mood != Mood::Holds && p.tactics.dog.held == Some(me) {
            p.tactics.dog.held = None;
        }
        h.way = Vec2::ZERO;
        if let Some((to, speed)) = goal {
            h.way = h.walker.way(&town.solids, &cars, body.at, to, now, clock.dt, &mut 1);
            h.speed = speed;
        }
        let loud = matches!(h.mood, Mood::Warns(_) | Mood::Chase(_) | Mood::Holds);
        if now >= h.bark_at && (loud || matches!(h.mood, Mood::Track(_) | Mood::Guards { .. })) {
            h.bark_at = now + if loud { 0.7 } else { 6.0 };
            out.noise("bark", body.at + Vec3::Y * 0.5);
        }
        // The handler stays behind it, unless they have the suspect in sight themselves.
        if matches!(h.mood, Mood::Track(_) | Mood::Warns(_) | Mood::Holds | Mood::Guards { .. })
            && let Ok((_, own, cop, mut walk)) = cops.get_mut(h.handler)
            && !cop.eye.sees
            && !force::embattled(&p.fronts, flat(own.at))
        {
            let gap = flat(own.at).distance(here);
            *walk = Walk { face: Some(yaw_of(here - flat(own.at))), ..Walk::default() };
            if gap > 2.5 {
                walk.way = h.leash.way(&town.solids, &cars, own.at, here, now, clock.dt, &mut 1);
                (walk.speed, walk.face) = (if gap > 5.0 { officer::RUN } else { dog::TRACKS }, None);
            }
        }
    }
}

/// The dog has the player: they cannot walk, and work at getting loose.
pub fn holds(
    clock: Res<Clock>,
    pressed: Option<Res<Pressed>>,
    prompt: Option<ResMut<Prompt>>,
    mut police: ResMut<Police>,
    mut held: ResMut<PlayerHeld>,
    mut out: Out,
    player: Query<&Health, With<Player>>,
    mut dogs: Query<&mut Hound>,
) {
    let p = &mut *police;
    let Some(dog) = p.tactics.dog.held else { return };
    let (Some(mark), Ok(mut h)) = (&p.mark, dogs.get_mut(dog)) else {
        p.tactics.dog.held = None;
        return;
    };
    if p.arrest.is_some() || p.surrender || p.busted.is_some() || h.mood != Mood::Holds {
        return;
    }
    held.by = Some(dog);
    let playing = pressed.filter(|k| k.focus == Focus::Game);
    let trusts = !p.tactics.dog.fooled;
    if trusts && playing.as_ref().is_some_and(|k| k.now(Action::Reload)) {
        p.surrender = true;
        h.mood = Mood::Guards { from: flat(mark.at), since: clock.seconds, armed: mark.armed };
        (p.tactics.dog.held, held.by) = (None, None);
        out.shout("Let go! Good dog. And you, stay where you are!");
        out.voice(h.handler, Cue::Stop);
        out.notice.write(Notice { text: "THE DOG GUARDS YOU. MOVE AWAY AND IT ATTACKS".into(), big: false, answer: false });
        return;
    }
    let keys = [Action::Interact, Action::Jump, Action::EnterCar];
    let presses = playing.map_or(0, |k| k.just.iter().filter(|a| keys.contains(a)).count() as u32);
    if let Some(mut prompt) = prompt {
        let loose = (h.grip.loose * 100.0).min(99.0);
        let or = if trusts { "     R  GIVE UP" } else { "" };
        prompt.offer(80, format!("PRESS E FAST TO SHAKE OFF THE DOG  {loose:.0} %{or}"));
    }
    match h.grip.step(clock.dt, presses, player.single().map_or(100.0, |h| h.now)) {
        Held::Holds => {}
        Held::Bites(amount) => {
            let (who, at) = (mark.who, mark.at + Vec3::Y * 0.6);
            out.hurt.write(Hurt { who, by: Some(h.handler), amount, how: Harm::Blunt, at, push: Vec3::ZERO });
        }
        Held::LetsGo => {
            h.mood = Mood::Heel(clock.seconds + dog::RESTS);
            (p.tactics.dog.held, held.by) = (None, None);
        }
    }
}

/// Moves the dog, round walls and cars.
pub fn run(clock: Res<Clock>, town: Res<Town>, police: Res<Police>, mut dogs: Query<(&mut Body, &Hound, &mut Dog)>) {
    let dt = clock.dt;
    if dt <= 0.0 {
        return;
    }
    for (mut body, h, mut dog) in &mut dogs {
        let from = flat(body.at);
        let mut to = from + h.way * h.speed * dt;
        if h.mood == Mood::Holds
            && let Some(mark) = &police.mark
        {
            // It hangs on to the sleeve.
            let there = flat(mark.at);
            to = there + (from - there).normalize_or(Vec2::Y) * 0.7;
        }
        to = town.solids.slide(to, 0.28, body.at.y + 0.25, body.at.y + 0.8).0;
        let blocked = |q: Vec2| police.cars.iter().any(|c| c.plan.holds(q, 0.25));
        if !town.solids.walks(to, 0.0) || blocked(to) && !blocked(from) {
            to = from;
        }
        let v = (to - from) / dt;
        body.velocity = Vec3::new(v.x, 0.0, v.y);
        body.at = Vec3::new(to.x, town.solids.ground(to, body.at.y + 0.6, 0.0), to.y);
        let yaw = h.face.unwrap_or(if v.length() > 0.3 { yaw_of(v) } else { body.yaw });
        body.yaw += crate::wrap(yaw - body.yaw) * (dt * 9.0).min(1.0);
        dog.set_if_neq(Dog { speed: v.length().min(dog::SPRINTS), holds: h.mood == Mood::Holds });
    }
}
