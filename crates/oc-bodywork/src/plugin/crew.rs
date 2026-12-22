//! Cars on their side or roof: people climb out, somebody pushes them upright, the petrol burns, or it is forgotten.

use super::*;
use crate::{
    rescue::{self, CREW, GATHER, NEAR_DRIVER, NEAR_PLAYER, SHOCK, WARNS},
    tip::Lie,
};

pub(super) const TRAFFIC: &str = "traffic";
pub(super) const PEOPLE: &str = "people";
const POLICE: &str = "police";
/// Wrecks and cars that nobody comes back to.
const VEHICLES: &str = "vehicles";
const MISSIONS: &str = "missions";
/// Passers-by who help at the same time, in the whole city.
const HELPERS: usize = 6;
/// Officers this near push their own car.
const OFFICERS: f32 = 7.0;

/// The hard hits of the last seconds: car, speed, time. Never more than [`HITS`].
#[derive(Resource, Default)]
pub(super) struct Shocks(Vec<(Entity, f32, f64)>);
const HITS: usize = 32;
const REMEMBERS: f64 = 10.0;

pub(super) fn shocks(clock: Res<Clock>, mut told: MessageReader<Crash>, mut shocks: ResMut<Shocks>) {
    let now = clock.seconds;
    shocks.0.retain(|s| now - s.2 < REMEMBERS);
    for c in told.read().filter(|c| c.speed > 10.0) {
        for car in [Some(c.car), c.other].into_iter().flatten() {
            if shocks.0.len() < HITS {
                shocks.0.push((car, c.speed, now));
            }
        }
    }
}

/// On a car from the moment it lies until its people are on their way again.
#[derive(Component, Default)]
pub(super) struct Rescue {
    since: f64,
    still: Option<f64>,
    /// When its people were last told to do something: get out, get in, look for help.
    asked: f64,
    looked: f64,
    /// It was a car of the traffic; it goes back there.
    ours: bool,
    driver: Option<Entity>,
    /// Petrol was looked at; the fire starts then.
    checked: bool,
    warned: bool,
    burns: Option<f64>,
    /// The player last pushed it then.
    called: Option<f64>,
    crew: Vec<Helper>,
    /// Everybody who came is there, or late.
    ready: Option<f64>,
    /// It stands again since then.
    up: Option<f64>,
}
struct Helper {
    who: Entity,
    there: bool,
}
impl Rescue {
    fn there(&self) -> usize {
        self.crew.iter().filter(|h| h.there).count()
    }
}

/// This person helps at that car, or drove it.
#[derive(Component)]
pub(super) struct Helps(Entity);

/// The player at a car that lies: E held pushes. Those inside are told how to get out.
pub(super) fn push(
    clock: Res<Clock>,
    mut pressed: ResMut<Pressed>,
    (shapes, boxes): (Res<Shapes>, Res<Boxes>),
    mut busy: ResMut<Busy>,
    mut prompt: ResMut<Prompt>,
    mut player: Query<(&Body, &mut Act, Option<&Seated>, Has<Dead>), With<Player>>,
    mut cars: Query<(Entity, &Body, &Vehicle, &Lying, Option<&mut Rescue>), Without<Player>>,
) {
    let pushed = busy.push.take();
    busy.offered = false;
    let Ok((body, mut act, seated, dead)) = player.single_mut() else { return };
    if seated.is_some_and(|s| cars.contains(s.car)) {
        prompt.offer(RANK + 1, "F  CLIMB OUT");
    }
    let able = seated.is_none() && !dead && pressed.focus == Focus::Game && boxes.carried.is_none();
    let able = able && (*act == Act::Move || pushed.is_some() && *act == Act::Block);
    let near = |at: &Body, l: &Lying| {
        let gap = (local(at, body.at).abs() - l.half).max(Vec2::ZERO).length();
        (gap < 1.1 && (at.at.y - body.at.y).abs() < 1.5).then_some(gap)
    };
    let mut best: Option<(f32, Entity)> = None;
    for (car, at, vehicle, lying, _) in cars.iter().filter(|_| able) {
        let known = pushed.is_some_and(|p| p.0 == car);
        if let Some(gap) = near(at, lying).filter(|gap| best.is_none_or(|b| *gap < b.0))
            && (lying.still || known)
            && !vehicle.on_fire
        {
            best = Some((gap, car));
        }
    }
    let found = match best {
        Some((_, car)) => cars.get_mut(car).ok(),
        None => None,
    };
    if let Some((car, at, vehicle, _, rescue)) = found {
        let mass = shapes.0.get(&vehicle.model).map_or(1500.0, |s| s.kilograms);
        let helpers = rescue.as_ref().map_or(0, |r| r.there());
        let can = rescue::rate(1 + helpers, mass).is_some();
        let held = pressed.is(Action::Interact) && (pushed.is_some() || pressed.now(Action::Interact) && busy.hinted);
        let text = match (held, can) {
            (false, true) => "HOLD E  PUSH IT UPRIGHT",
            (false, false) => "HOLD E  PUSH. IT TAKES MORE THAN ONE",
            (true, true) => "PUSHING",
            (true, false) => "TOO HEAVY ALONE. OTHERS ARE COMING TO HELP",
        };
        prompt.offer(RANK, text);
        busy.offered = true;
        if held && prompt.text == text {
            Busy::uses(&mut pressed);
            if let Some(mut r) = rescue {
                r.called = Some(clock.seconds);
            }
            let to = at.at - body.at;
            busy.push = Some((car, to.x.atan2(to.z)));
            act.set_if_neq(Act::Block);
            return;
        }
    }
    if pushed.is_some() && *act == Act::Block {
        *act = Act::Move;
    }
}

/// Whoever pushes stands and looks at the car.
pub(super) fn stand(busy: Res<Busy>, mut player: Query<&mut Walk, With<Player>>) {
    if let (Some((_, yaw)), Ok(mut walk)) = (busy.push, player.single_mut()) {
        *walk = Walk { face: Some(yaw), ..Walk::default() };
    }
}

type CarRow = (Entity, &'static Body, &'static Vehicle, &'static Owner, Option<&'static Lying>, Option<&'static mut Rescue>, Has<Owned>);
type Folk = (
    Entity,
    &'static Body,
    &'static Person,
    &'static Owner,
    &'static mut Walk,
    &'static mut Act,
    Option<&'static Seated>,
    Has<Dead>,
    Option<&'static Helps>,
);

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Out<'w> {
    release: MessageWriter<'w, Release>,
    get_in: MessageWriter<'w, GetIn>,
    get_out: MessageWriter<'w, GetOut>,
    heave: MessageWriter<'w, Heave>,
    upright: MessageWriter<'w, Upright>,
    catch: MessageWriter<'w, Catch>,
    say: MessageWriter<'w, Say>,
    notice: MessageWriter<'w, Notice>,
    effect: MessageWriter<'w, Effect>,
}

pub(super) fn crew(
    mut commands: Commands,
    clock: Res<Clock>,
    shapes: Res<Shapes>,
    (view, wanted): (Option<Res<View>>, Option<Res<Wanted>>),
    (busy, shocks): (Res<Busy>, Res<Shocks>),
    mut alarms: MessageReader<Alarm>,
    player: Query<(Entity, &Body), With<Player>>,
    mut cars: Query<CarRow, (Or<(With<Lying>, With<Rescue>)>, Without<Person>)>,
    mut folk: Query<Folk, Without<Player>>,
    helpers: Query<(Entity, &Helps)>,
    mut out: Out,
) {
    let now = clock.seconds;
    let danger: Vec<(Vec3, f32)> =
        (alarms.read()).filter(|a| matches!(a.kind, AlarmKind::Gunshot | AlarmKind::Blast)).map(|a| (a.at, a.reach.min(45.0))).collect();
    // Nobody waits at a car that is gone.
    for (who, helps) in &helpers {
        if !cars.get(helps.0).is_ok_and(|c| c.5.is_some_and(|r| r.driver == Some(who) || r.crew.iter().any(|h| h.who == who))) {
            dismiss(&mut commands, &mut folk, who, &mut out);
        }
    }
    let Ok((me, here)) = player.single() else { return };
    if clock.dt <= 0.0 {
        return;
    }
    let mut busy_people = helpers.iter().count();
    for (car, body, vehicle, owner, lying, rescue, owned) in &mut cars {
        let Some(mut rescue) = rescue else {
            let ours = owner.0 == TRAFFIC;
            let driver = vehicle.seats[0].filter(|_| ours);
            if ours {
                // From now on the car and its driver are ours. The traffic passes the driver on by itself.
                out.release.write(Release { entity: car, to: OWNER });
                if let Some(driver) = driver {
                    commands.entity(driver).try_insert(Helps(car));
                }
            }
            commands.entity(car).try_insert(Rescue { since: now, ours, driver, ..default() });
            continue;
        };
        let r = &mut *rescue;
        let lives = |folk: &Query<Folk, Without<Player>>, who: Entity| folk.get(who).is_ok_and(|p| !p.7);
        r.driver = r.driver.filter(|d| lives(&folk, *d));
        r.crew.retain(|h| lives(&folk, h.who));
        // Somebody else took it.
        if r.ours && now > r.since + 0.5 && owner.0 != OWNER && owner.0 != TRAFFIC {
            (r.ours, r.driver) = (false, None);
        }
        if danger.iter().any(|d| d.0.distance_squared(body.at) < d.1 * d.1) {
            r.crew.clear();
            r.ready = None;
            r.looked = now + 15.0;
            if r.driver.is_some_and(|d| !vehicle.seats.contains(&Some(d))) {
                r.driver = None;
            }
        }
        let far = here.at.distance(body.at);
        let Some(lying) = lying else {
            if leave(r, (car, body, vehicle), far, now, &mut folk, &mut out) {
                commands.entity(car).try_remove::<Rescue>();
            }
            continue;
        };
        r.up = None;
        if lying.still && r.still.is_none() {
            r.still = Some(now);
        }
        let quiet = r.still.map_or(0.0, |t| now - t);
        if quiet > SHOCK && now > r.asked + 2.0 {
            r.asked = now;
            for who in vehicle.seats.into_iter().flatten().filter(|w| *w != me) {
                if folk.get(who).is_ok_and(|p| !p.7 && p.2.role != Role::Story) {
                    out.get_out.write(GetOut { who, dive: false });
                }
            }
        }
        burn(r, (car, body, vehicle, lying), &shocks, far, now, &mut out);
        let safe = vehicle.shape > 0.0 && !vehicle.on_fire && r.burns.is_none_or(|at| now < at - WARNS);
        if !safe {
            r.crew.clear();
            if r.ours && quiet > SHOCK && vehicle.seats.iter().all(Option::is_none) {
                // Nobody drives this one home. Whoever tows wrecks has it now.
                out.release.write(Release { entity: car, to: VEHICLES });
                (r.ours, r.driver) = (false, None);
            }
            continue;
        }
        let seen = view.as_ref().is_some_and(|v| {
            let to = body.at - v.eye;
            to.dot(v.forward) > 0.35 * to.length()
        });
        // The player and the missions find theirs as they left it.
        let kept = owned || matches!(vehicle.keeper, Keeper::Player | Keeper::Story) || owner.0 == MISSIONS;
        if !kept && !vehicle.seats.contains(&Some(me)) && rescue::forgotten(now - r.since, far, seen) {
            out.upright.write(Upright(car));
            continue;
        }
        let pushes = busy.push.is_some_and(|p| p.0 == car);
        let called = r.called.is_some_and(|t| now - t < 1.5);
        let alone = r.ours && quiet > GATHER;
        if !alone && r.called.is_none_or(|t| now - t > 8.0) {
            // The player thought better of it.
            r.crew.clear();
            r.ready = None;
        }
        if (called || alone) && now > r.looked + 0.5 {
            r.looked = now;
            if let Some(d) = r.driver
                && !vehicle.seats.contains(&Some(d))
                && !r.crew.iter().any(|h| h.who == d)
            {
                r.crew.push(Helper { who: d, there: false });
            }
            let reach = if called { NEAR_PLAYER } else { NEAR_DRIVER };
            let most = if called { CREW - 1 } else { CREW };
            let mut near: Vec<(f32, Entity)> = folk
                .iter()
                .filter(|(_, at, person, owner, _, act, seated, dead, helps)| {
                    owner.0 == PEOPLE
                        && person.role == Role::Civilian
                        && **act == Act::Move
                        && !dead
                        && seated.is_none()
                        && helps.is_none()
                        && at.at.distance_squared(body.at) < reach * reach
                        && (at.at.y - body.at.y).abs() < 1.0
                })
                .map(|p| (p.1.at.distance_squared(body.at), p.0))
                .collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let free = most.saturating_sub(r.crew.len()).min(HELPERS.saturating_sub(busy_people));
            for (_, who) in near.into_iter().take(free) {
                busy_people += 1;
                out.release.write(Release { entity: who, to: OWNER });
                commands.entity(who).try_insert(Helps(car));
                r.crew.push(Helper { who, there: false });
            }
            if !r.crew.is_empty() && r.ready.is_none() {
                r.ready = Some(now);
            }
        }
        for (i, h) in r.crew.iter_mut().enumerate() {
            let Ok((_, at, _, _, mut walk, mut act, seated, ..)) = folk.get_mut(h.who) else { continue };
            if seated.is_some() || !matches!(*act, Act::Move | Act::Block) {
                h.there = false;
                continue;
            }
            // The player has the place in the middle.
            let i = if pushes { i + 1 } else { i };
            let place = rescue::place(i, lying.side, lying.half);
            let mine = local(body, at.at);
            h.there = mine.distance(place) < if h.there { 1.4 } else { 0.35 };
            let to = body.at - at.at;
            if h.there {
                *walk = Walk { face: Some(to.x.atan2(to.z)), ..Walk::default() };
                act.set_if_neq(if lying.still { Act::Block } else { Act::Move });
            } else {
                let way = world(body, rescue::way(mine, i, lying.side, lying.half)) - at.at;
                let left = mine.distance(place);
                *walk = Walk {
                    way: Vec2::new(way.x, way.z).normalize_or_zero(),
                    speed: if left > 4.0 { 2.6 } else { 1.3 },
                    face: None,
                    jump: false,
                };
                act.set_if_neq(Act::Move);
            }
        }
        // The police set their own car upright, unless they have other things to do.
        let calm = wanted.as_ref().is_none_or(|w| w.stars == 0);
        let officers = if owner.0 == POLICE && calm && quiet > GATHER {
            let near = |p: &Body| p.at.distance_squared(body.at) < OFFICERS * OFFICERS;
            folk.iter().filter(|p| p.2.role == Role::Officer && !p.7 && p.6.is_none() && near(p.1)).take(2).count()
        } else {
            0
        };
        let there = r.there();
        let all = there == r.crew.len() || r.ready.is_some_and(|t| now > t + 9.0);
        let theirs = if pushes || alone && all { there } else { 0 };
        let mass = shapes.0.get(&vehicle.model).map_or(1500.0, |s| s.kilograms);
        if let Some(rate) = rescue::rate(theirs + officers + usize::from(pushes), mass) {
            out.heave.write(Heave { car, rate });
        }
    }
}

/// Petrol that runs out of a car on its roof.
fn burn(
    r: &mut Rescue,
    (car, body, vehicle, lying): (Entity, &Body, &Vehicle, &Lying),
    shocks: &Shocks,
    far: f32,
    now: f64,
    out: &mut Out,
) {
    if lying.lie != Lie::Roof || vehicle.on_fire || vehicle.shape <= 0.0 {
        r.burns = None;
        return;
    }
    if lying.still && !r.checked {
        r.checked = true;
        let hardest = shocks.0.iter().filter(|s| s.0 == car).map(|s| s.1).fold(0.0, f32::max);
        r.burns = rescue::burns(seed(car, vehicle), hardest).map(|t| now + t as f64);
    }
    let Some(at) = r.burns else { return };
    if now > at - WARNS && !r.warned {
        r.warned = true;
        out.effect.write(Effect { kind: Fx::Smoke, at: body.at + Vec3::Y * 0.7, way: Vec3::Y, size: 1.0 });
        if far < 30.0 {
            out.notice.write(Notice { text: "PETROL RUNS OUT OF THE CAR. GET AWAY FROM IT".into(), big: false, answer: false });
        }
    }
    if now >= at {
        r.burns = None;
        out.catch.write(Catch(car));
    }
}

/// The car stands again: helpers go, the driver gets in and drives on. True when all is done.
fn leave(
    r: &mut Rescue,
    (car, body, vehicle): (Entity, &Body, &Vehicle),
    far: f32,
    now: f64,
    folk: &mut Query<Folk, Without<Player>>,
    out: &mut Out,
) -> bool {
    let up = *r.up.get_or_insert_with(|| {
        if !r.crew.is_empty() && far < 18.0 {
            let text = rescue::thanks(seed(car, vehicle) + r.since as u64).into();
            out.say.write(Say { who: "Passer-by".into(), text, seconds: 3.0, kind: Spoken::Street });
        }
        now
    });
    // Whoever is not on this list any more is sent on, see `crew`.
    r.crew.clear();
    if !r.ours {
        return true;
    }
    let sound = vehicle.shape > 0.0 && !vehicle.on_fire;
    let Some(driver) = r.driver.filter(|d| sound && (now < up + 20.0 || vehicle.seats[0] == Some(*d))) else {
        out.release.write(Release { entity: car, to: VEHICLES });
        return true;
    };
    if vehicle.seats[0] == Some(driver) {
        if now < up + 1.5 {
            return false;
        }
        out.release.write(Release { entity: driver, to: TRAFFIC });
        out.release.write(Release { entity: car, to: TRAFFIC });
        return true;
    }
    if now > up + 1.0 && now > r.asked + 2.0 && vehicle.seats[0].is_none() {
        r.asked = now;
        if let Ok((_, at, _, _, mut walk, mut act, ..)) = folk.get_mut(driver) {
            if *act == Act::Block {
                *act = Act::Move;
            }
            let to = body.at - at.at;
            *walk = if to.length() > 7.0 {
                Walk { way: Vec2::new(to.x, to.z).normalize_or_zero(), speed: 1.6, ..Walk::default() }
            } else {
                out.get_in.write(GetIn { who: driver, car, seat: 0, force: false });
                Walk::default()
            };
        }
    }
    false
}

/// Back into the crowd, unless somebody else has this person by now, or they drive on.
fn dismiss(commands: &mut Commands, folk: &mut Query<Folk, Without<Player>>, who: Entity, out: &mut Out) {
    let person = folk.get_mut(who).ok().filter(|p| p.3.0 == OWNER && !p.7);
    if person.as_ref().is_some_and(|p| p.6.is_some()) {
        // Somebody took the car with its driver in it. They are sent on when they are out.
        return;
    }
    commands.entity(who).try_remove::<Helps>();
    if let Some((_, _, _, _, mut walk, mut act, ..)) = person {
        if *act == Act::Block {
            *act = Act::Move;
        }
        *walk = Walk::default();
        out.release.write(Release { entity: who, to: PEOPLE });
    }
}
