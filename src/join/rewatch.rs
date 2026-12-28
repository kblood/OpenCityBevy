//! Joins the crash replay. The tape gets what only core knows of a car: its wheels, its lean and its dents. And the replay gets its
//! stage: stand-ins drive the last seconds again, under the lens of photo mode, while the game stands still. Whatever is lent for a
//! picture is given back at the start of the next frame, and nobody of the game is moved, so it goes on exactly as it was. Only whoever
//! comes back into a car that burns has a little more time to get out of it.

use super::scenes::Movable;
use crate::{
    cab,
    car::{Car, Model},
    core::{self, Between, Built, Fleet, Moves},
    doors,
    game::Game,
    ride,
};
use bevy::prelude::*;
use oc_bodywork::tip::{self, Tip};
use oc_camera::{plugin::Hands, pose::angles, wants as camera};
use oc_contract::*;
use oc_figures::{
    plugin::Drawn,
    wants::{Cabin, Inside, Rides, Wears, Wields},
};
use oc_hud::{
    settings::Settings,
    wants::{self as hud, AtTitle, FilmKeys, LoadSlot, NewGame},
};
use oc_platform::time::Instant;
use oc_rewatch::{
    plugin::Rewatch,
    tape::{CarAt, PersonAt},
    wants::{Levers, Picture, Showing, Taken},
};
use oc_scenes::wants::Showing as Scene;
use oc_sound::drive::{self, Make};
use oc_vehicles::{bike::Bike, damage::Damage};
use oc_workshop::wants::Tuned;

const OWNER: &str = "rewatch";
/// So many of the cast are made in one frame, and so many frames they have to get their shapes, all behind the black.
const FEW: usize = 6;
const DRESSED: u8 = 4;
/// Whoever is not in the shot waits here, too far away for any eye or ear.
const AWAY: Vec3 = Vec3::new(0.0, -5000.0, 0.0);
/// At most so many cars and people come from the tape, and so many more that stand near by, so that the street is not empty.
const TAPED: [usize; 2] = [16, 24];
const NEAR: [usize; 2] = [16, 12];
const NEAR_BY: f32 = 80.0;
/// The front wheels turn so far, in radians, at full lock.
const LOCK: f32 = 0.6;
/// Whoever sits in a burning car when the replay is over has at least so many seconds before it blows up, and is told so. That goes
/// before almost every other line.
const ESCAPE: f32 = 6.0;
const ESCAPE_RANK: u8 = Prompt::URGENT;
const ESCAPE_LINE: &str = "{enter}  GET OUT, IT IS BURNING";

pub struct RewatchJoin;
impl Plugin for RewatchJoin {
    fn build(&self, app: &mut App) {
        let game = resource_exists::<Game>;
        app.init_resource::<Troupe>()
            .init_resource::<Lent>()
            // The lens has to be set before core's own frame begins: then the camera's join lends it the view.
            .configure_sets(Update, Rewatch::Direct.after(Phase::Input).after(Hands).before(Between::Begin))
            .add_systems(
                Update,
                (
                    (give_back, levers.run_if(game)).chain().after(Phase::Input).before(Rewatch::Direct),
                    look.after(Rewatch::Direct).before(Between::Begin),
                    details.run_if(game).in_set(Phase::React).after(Rewatch::Record),
                    (gather, play, lend).chain().run_if(game).after(Between::Begin).before(Phase::Think),
                    escape.in_set(Phase::Think),
                    // The sequences have put theirs away by then.
                    show.after(Phase::Think).before(Phase::Show),
                    leave_out.after(Phase::Show),
                ),
            );
    }
}

// ---- the tape -----------------------------------------------------------------------------------------------------------

type Shape<'a> = (&'a Car, Option<&'a Bike>, Option<&'a Damage>);

/// How a car stands and lies, `ahead` seconds after its last step: there it is drawn.
fn fill(to: &mut CarAt, (car, bike, damage): Shape, middle: Vec3, ahead: f32) {
    let on = car.velocity * ahead;
    to.at = middle + Vec3::new(on.x, 0.0, on.y);
    to.yaw = car.yaw + car.yaw_rate * ahead;
    let turned = bike.map_or_else(|| car.rotation(), Bike::turned);
    (_, to.pitch, to.roll) = turned.to_euler(EulerRot::YXZ);
    if car.tip.on() {
        to.tip = Some(car.tip.angle);
        to.roll -= car.tip.angle;
    }
    (to.steer, to.rolled, to.brakes) = bike.map_or((car.steer, car.wheel_turn, car.braking), |b| (b.steer, b.turn, b.braking));
    to.ground = car.wheel_height.map(|h| h - car.position.y);
    (to.crank, to.foot) = bike.map_or((0.0, false), |b| (b.crank, b.foot_down));
    to.dents = damage.map_or(0, |d| d.dents.len().min(u16::MAX as usize) as u16);
}

type OnTape<'w, 's> =
    Query<'w, 's, (&'static Car, &'static Built, &'static Motion, Option<&'static Bike>, Option<&'static Damage>), Without<Cast>>;

fn details((moves, fleet): (Res<Moves>, Res<Fleet>), cars: OnTape, mut taken: ResMut<Taken>) {
    if !taken.fresh {
        return;
    }
    let began = Instant::now();
    if let Some(sample) = taken.tape.last_mut() {
        for to in sample.cars_mut() {
            if let Ok((car, built, motion, bike, damage)) = cars.get(Entity::from_bits(to.who)) {
                let ahead = if *motion == Motion::Guided { 0.0 } else { moves.sim.ahead() };
                fill(to, (car, bike, damage), car.middle(&fleet.models[built.model]), ahead);
            }
        }
    }
    taken.took += began.elapsed();
}

// ---- when ---------------------------------------------------------------------------------------------------------------

fn levers(
    (game, title, keys, settings): (Res<Game>, Res<AtTitle>, Res<FilmKeys>, Res<Settings>),
    (lens, phone, scene): (Res<camera::Lens>, Res<camera::PhoneUp>, Res<Scene>),
    (mut new, mut load): (MessageReader<NewGame>, MessageReader<LoadSlot>),
    (troupe, showing): (Res<Troupe>, Res<Showing>),
    mut levers: ResMut<Levers>,
) {
    let other = new.read().count() + load.read().count() > 0;
    levers.set_if_neq(Levers {
        hint: settings.replays,
        // The lens that this replay has set itself is no reason.
        free: game.ready && !title.0 && !scene.on && !phone.0 && (showing.on || lens.0.is_none()),
        skip: keys.skip,
        paused: keys.paused,
        ready: troupe.number == showing.number && troupe.since > DRESSED,
        stop: other || title.0 || scene.on,
    });
}

/// The camera of photo mode, at the place that the replay wants.
fn look(showing: Res<Showing>, clock: Res<Clock>, mut lens: ResMut<camera::Lens>, mut ours: Local<bool>) {
    if let Some(p) = &showing.picture {
        let (yaw, pitch) = angles((p.look - p.eye).normalize_or(Vec3::Z));
        *ours = true;
        lens.0 = Some(camera::LensAt { eye: p.eye, yaw, pitch, tilt: 0.0, fov: p.fov, hour: Some(clock.hour), filter: 0, sharp: None });
    } else if std::mem::take(&mut *ours) {
        lens.0 = None;
    }
}

// ---- who ----------------------------------------------------------------------------------------------------------------

/// Those who play the last seconds again.
#[derive(Resource, Default)]
struct Troupe {
    number: u32,
    cars: Vec<Part<CarAt>>,
    people: Vec<Part<PersonAt<Act>>>,
    /// How many of them have been made, the cars first, and the frames since the last one.
    made: usize,
    since: u8,
    listed: bool,
}
struct Part<At> {
    /// Whom they play.
    who: Entity,
    /// `None` when they are gone from the city by now.
    e: Option<Entity>,
    /// Not on the tape: they stand here all the time.
    still: Option<At>,
    /// All the dents there are now, and how many of them can be seen.
    hurt: Option<Damage>,
    dents: u16,
    /// Lies on the ground when the shot begins. No figure can fall down in the middle of its fall, so they are not in it.
    out: bool,
}
impl<At> Part<At> {
    fn new(who: Entity, still: Option<At>) -> Self {
        Part { who, e: None, still, hurt: None, dents: 0, out: false }
    }
}

type Originals<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Vehicle, &'static Built, Shape<'static>, Option<&'static Tuned>),
    (Without<Cast>, Without<Person>, OnRoad),
>;
type Selves<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Person,
        &'static Body,
        &'static Act,
        Option<&'static Seated>,
        Option<&'static Drawn>,
        Option<&'static Pastime>,
        Option<&'static Wields>,
    ),
    (Without<Cast>, Without<Inside>),
>;

/// The cast is made behind the black, a few in each frame, once the game stands still; and it goes with the replay.
fn gather(
    mut commands: Commands,
    (showing, pressed, fleet, taken): (Res<Showing>, Res<Pressed>, Res<Fleet>, Res<Taken>),
    (cars, people): (Originals, Selves),
    mut troupe: ResMut<Troupe>,
) {
    if troupe.listed && (!showing.on || showing.number != troupe.number) {
        for e in troupe.cars.iter().filter_map(|p| p.e).chain(troupe.people.iter().filter_map(|p| p.e)) {
            commands.entity(e).try_despawn();
        }
        *troupe = Troupe::default();
    }
    // Nothing of the game may see them, so they come only when it does not look.
    if !showing.on || pressed.focus != Focus::Paused || troupe.since > DRESSED {
        return;
    }
    if !troupe.listed {
        list(&showing, &fleet, &taken, &cars, &people, &mut troupe);
    }
    let Troupe { cars: cast, people: folk, made, since, .. } = &mut *troupe;
    let all = cast.len() + folk.len();
    for i in (*made..all).take(FEW) {
        (*made, *since) = (i + 1, 0);
        if let Some(part) = cast.get_mut(i) {
            let Ok((_, vehicle, built, (.., damage), tuned)) = cars.get(part.who) else { continue };
            let bundle = core::car_bundle(&fleet, built.model, vehicle.paint, Keeper::Story, OWNER, AWAY, 0.0, Motion::Guided);
            let mut e = commands.spawn(bundle);
            core::as_bike(&mut e, &fleet, built.model, AWAY, 0.0);
            // The same lamps and sirens, but nobody in it yet, and nobody's: the pause menu can save the game over a replay.
            let bare = Vehicle { seats: [None; 4], horn: false, keeper: Keeper::Story, ..vehicle.clone() };
            e.try_insert((bare, Damage::default(), Cast));
            if let Some(tuned) = tuned {
                e.try_insert(tuned.clone());
            }
            (part.e, part.hurt) = (Some(e.id()), damage.cloned());
        } else if let Some(part) = folk.get_mut(i - cast.len()) {
            let Ok((_, person, .., drawn, pastime, wields)) = people.get(part.who) else { continue };
            let seen = (Transform::from_translation(AWAY), Visibility::default());
            let mut e =
                commands.spawn((person.clone(), Body { at: AWAY, ..default() }, Act::Move, Motion::Guided, Owner(OWNER), seen, Cast));
            if let Some(drawn) = drawn {
                e.try_insert(Wears(*drawn.looks()));
            }
            if let Some(pastime) = pastime {
                e.try_insert(*pastime);
            }
            if let Some(wields) = wields {
                e.try_insert(*wields);
            }
            part.e = Some(e.id());
        }
    }
    if *made == all {
        *since += 1;
    }
}

/// Everybody on that part of the tape, those first who were there first, and whoever stands still near by.
fn list(showing: &Showing, fleet: &Fleet, taken: &Taken, cars: &Originals, people: &Selves, troupe: &mut Troupe) {
    *troupe = Troupe { number: showing.number, listed: true, ..default() };
    for sample in taken.tape.between(showing.from, showing.to) {
        for car in sample.cars() {
            let who = Entity::from_bits(car.who);
            if troupe.cars.len() < TAPED[0] && !troupe.cars.iter().any(|p| p.who == who) {
                troupe.cars.push(Part::new(who, None));
            }
        }
        for person in sample.people() {
            let who = Entity::from_bits(person.who);
            if troupe.people.len() < TAPED[1] && !troupe.people.iter().any(|p| p.who == who) {
                troupe.people.push(Part::new(who, None));
            }
        }
    }
    let Some(lead) = taken.tape.car(showing.lead, showing.to) else { return };
    let mut near: Vec<(f32, Part<CarAt>)> = Vec::new();
    for (e, _, built, shape, _) in cars {
        let far = shape.0.position.distance(lead.at);
        if far < NEAR_BY && shape.0.velocity.length_squared() < 0.25 && !troupe.cars.iter().any(|p| p.who == e) {
            let mut at = CarAt { who: e.to_bits(), ..default() };
            fill(&mut at, shape, shape.0.middle(&fleet.models[built.model]), 0.0);
            near.push((far, Part::new(e, Some(at))));
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    troupe.cars.extend(near.into_iter().take(NEAR[0]).map(|n| n.1));
    let mut near: Vec<(f32, Part<PersonAt<Act>>)> = Vec::new();
    for (e, _, body, act, seated, ..) in people {
        let far = body.at.distance(lead.at);
        let stands = seated.is_none() && *act != Act::Limp && body.velocity.length_squared() < 0.1;
        if far < NEAR_BY && stands && !troupe.people.iter().any(|p| p.who == e) {
            let at = PersonAt { who: e.to_bits(), at: body.at, velocity: Vec3::ZERO, yaw: body.yaw, act: *act, seat: None };
            near.push((far, Part::new(e, Some(at))));
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    troupe.people.extend(near.into_iter().take(NEAR[1]).map(|n| n.1));
}

// ---- where, and doing what ----------------------------------------------------------------------------------------------

type Wheels<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Body,
        &'static mut Transform,
        &'static mut Vehicle,
        &'static mut Car,
        &'static Built,
        &'static mut Pedals,
        Option<&'static mut Bike>,
    ),
    (With<Cast>, Without<Person>),
>;
type Folk<'w, 's> =
    Query<'w, 's, (&'static mut Body, &'static mut Transform, &'static mut Act, Option<&'static Seated>), (With<Cast>, With<Person>)>;

/// Everybody goes to where they were at that moment.
fn play(
    mut commands: Commands,
    (showing, fleet, taken): (Res<Showing>, Res<Fleet>, Res<Taken>),
    mut troupe: ResMut<Troupe>,
    (mut wheels, mut folk): (Wheels, Folk),
    mut sounds: MessageWriter<PlaySound>,
    // The replay and the shot before.
    mut last: Local<Option<(u32, usize)>>,
) {
    let Some(picture) = &showing.picture else { return };
    let cut = *last != Some((showing.number, picture.shot));
    *last = Some((showing.number, picture.shot));
    let Troupe { cars, people, .. } = &mut *troupe;
    for part in cars.iter_mut() {
        let Some((e, (mut body, mut transform, mut vehicle, mut car, built, mut pedals, bike))) =
            part.e.and_then(|e| wheels.get_mut(e).ok().map(|w| (e, w)))
        else {
            continue;
        };
        let model = &fleet.models[built.model];
        let at = part.still.or_else(|| taken.tape.car(part.who.to_bits(), picture.when));
        let at = at.unwrap_or(CarAt { at: AWAY, ..default() });
        stand(&at, &mut car, model);
        if let Some(mut bike) = bike {
            lean(&at, &car, &mut bike);
        }
        (body.at, body.yaw, body.velocity) = (at.at, at.yaw, at.velocity);
        *transform = Transform::from_translation(at.at).with_rotation(Quat::from_rotation_y(at.yaw));
        let goes = at.velocity.length_squared() > 1.0 && !at.brakes;
        *pedals = Pedals { drive: if goes { 0.5 } else { 0.0 }, steer: (at.steer / LOCK).clamp(-1.0, 1.0), ..default() };
        if vehicle.seats != [None; 4] {
            vehicle.seats = [None; 4];
        }
        if let Some(hurt) = &part.hurt
            && at.dents != part.dents
        {
            part.dents = at.dents;
            commands.entity(e).try_insert(dented(hurt, at.dents));
        }
        if let Some((hard, speed)) = picture.hit
            && at.who == showing.lead
        {
            // Slow motion is deep.
            for (name, volume, pitch) in drive::crash(hard, Make::of(&vehicle.model)) {
                sounds.write(PlaySound { name: name.into(), at: Some(at.at), volume, pitch: pitch * (0.5 + 0.4 * speed) });
            }
        }
    }
    for part in people.iter_mut() {
        let Some((e, (mut body, mut transform, mut act, seated))) = part.e.and_then(|e| folk.get_mut(e).ok().map(|f| (e, f))) else {
            continue;
        };
        let at = part.still.or_else(|| taken.tape.person(part.who.to_bits(), picture.when));
        if cut {
            part.out = at.is_none_or(|p| p.act == Act::Limp && p.seat.is_none());
            // Who has fallen in the shot before stands on new legs.
            if *act == Act::Limp {
                commands.entity(e).try_remove::<Drawn>();
            }
        }
        let gone = PersonAt { at: AWAY, ..default() };
        let mut at = at.filter(|_| !part.out).unwrap_or(gone);
        let mut into = None;
        if let Some((car, seat)) = at.seat {
            let place = cars.iter().find(|c| c.who.to_bits() == car).and_then(|c| c.e);
            if let Some(there) = place
                && let Ok((_, _, mut vehicle, car, built, _, bike)) = wheels.get_mut(there)
            {
                let model = &fleet.models[built.model];
                if let Some(slot) = vehicle.seats.get_mut(seat as usize) {
                    *slot = Some(e);
                }
                let on = tip::inside(doors::seat_place(model, seat), car.tip.lie());
                (at.at, at.yaw) = (car.middle(model) + Quat::from_rotation_y(car.yaw) * on, car.yaw);
                at.velocity = Vec3::new(car.velocity.x, 0.0, car.velocity.y);
                if let (Some(bike), Some(parts)) = (bike, &model.bike) {
                    commands.entity(e).try_insert(ride::rides(&bike, parts.spec, seat, 0.0));
                } else if seated.is_none_or(|s| s.car != there || s.seat != seat) {
                    commands.entity(e).try_insert(cab::cabin(model, seat));
                }
                into = Some(Seated { car: there, seat });
            } else {
                // In something that has no part in it.
                at = gone;
            }
        }
        match (into, seated) {
            (Some(new), old) if old.is_none_or(|old| (old.car, old.seat) != (new.car, new.seat)) => {
                commands.entity(e).try_insert(new);
            }
            (None, Some(_)) => _ = commands.entity(e).try_remove::<(Seated, Rides, Cabin)>(),
            _ => {}
        }
        act.set_if_neq(at.act);
        (body.at, body.yaw, body.velocity) = (at.at, at.yaw, at.velocity);
        *transform = Transform::from_translation(at.at).with_rotation(Quat::from_rotation_y(at.yaw));
    }
}

fn stand(at: &CarAt, car: &mut Car, model: &Model) {
    car.set_middle(model, at.at, at.yaw);
    (car.velocity, car.yaw_rate) = (Vec2::new(at.velocity.x, at.velocity.z), 0.0);
    (car.pitch, car.roll, car.tip) = (at.pitch, at.roll, at.tip.map_or(Tip::default(), Tip::shown));
    (car.steer, car.wheel_turn, car.braking) = (at.steer, at.rolled, at.brakes);
    car.wheel_height = at.ground.map(|g| at.at.y + g);
}

fn lean(at: &CarAt, car: &Car, bike: &mut Bike) {
    (bike.at, bike.yaw, bike.velocity, bike.yaw_rate) = (car.position, car.yaw, car.velocity, 0.0);
    (bike.pitch, bike.lean) = (-at.pitch, -at.roll);
    (bike.steer, bike.turn, bike.braking) = (at.steer, at.rolled, at.brakes);
    (bike.crank, bike.foot_down) = (at.crank, at.foot);
}

/// The car with the first few of its dents. Another number of them is another version, and the body is built again.
fn dented(hurt: &Damage, dents: u16) -> Damage {
    if dents == 0 {
        return Damage::default();
    }
    let mut then = hurt.clone();
    then.version = u32::from(dents);
    then.dents.truncate(dents as usize);
    then
}

// ---- what is lent -------------------------------------------------------------------------------------------------------

/// The view and the hour are lent by the camera's join.
#[derive(Resource, Default)]
struct Lent {
    /// The game's own `dt` and `seconds`.
    clock: Option<(f32, f64)>,
    hidden: Vec<(Entity, Visibility)>,
    /// How long the replay has run, in seconds of the game.
    ran: f64,
}

fn lend(showing: Res<Showing>, mut clock: ResMut<Clock>, mut lent: ResMut<Lent>) {
    let Some(Picture { dt, .. }) = showing.picture else {
        lent.ran = 0.0;
        return;
    };
    lent.clock = Some((clock.dt, clock.seconds));
    lent.ran += f64::from(dt);
    // It never runs backwards, not even at a cut.
    (clock.dt, clock.seconds) = (dt, clock.seconds + lent.ran);
}

fn show(
    (showing, pressed): (Res<Showing>, Res<Pressed>),
    (mut film, mut filming): (ResMut<hud::Film>, ResMut<Filming>),
    mut ours: Local<bool>,
) {
    if showing.on {
        *ours = true;
        let plays = showing.picture.is_some();
        film.set_if_neq(hud::Film { on: true, black: showing.black, bars: 1.0, hint: plays, tap: true, ..default() });
        filming.set_if_neq(Filming { on: plays && pressed.focus == Focus::Paused, live: false });
    } else if std::mem::take(&mut *ours) {
        film.set_if_neq(hud::Film::default());
        filming.set_if_neq(Filming::default());
    }
}

/// Whoever draws has shown them again by then.
fn leave_out(showing: Res<Showing>, filming: Res<Filming>, mut lent: ResMut<Lent>, mut all: Query<(Entity, &mut Visibility), Movable>) {
    if showing.picture.is_none() || !filming.hides(false) {
        return;
    }
    for (e, mut seen) in all.iter_mut().filter(|(_, seen)| **seen != Visibility::Hidden) {
        lent.hidden.push((e, *seen));
        *seen = Visibility::Hidden;
    }
}

/// Before anything of the game reads any of it again.
fn give_back(mut lent: ResMut<Lent>, mut clock: ResMut<Clock>, mut seen: Query<&mut Visibility>) {
    if let Some(own) = lent.clock.take() {
        (clock.dt, clock.seconds) = own;
    }
    for (e, was) in lent.hidden.drain(..) {
        if let Ok(mut now) = seen.get_mut(e) {
            *now = was;
        }
    }
}

// ---- and out ------------------------------------------------------------------------------------------------------------

/// The first moment of the game after a replay, and then until the player is out of the burning car.
fn escape(
    showing: Res<Showing>,
    me: Query<&Seated, With<Player>>,
    mut cars: Query<&mut Damage, Without<Cast>>,
    mut prompt: ResMut<Prompt>,
    // The last replay that is over, and the car they were in then.
    (mut over, mut burning): (Local<u32>, Local<Option<Entity>>),
) {
    if showing.on {
        return;
    }
    let car = me.single().ok().map(|s| s.car);
    if *over != showing.number {
        (*over, *burning) = (showing.number, car);
        if let Some(mut damage) = car.and_then(|c| cars.get_mut(c).ok()).filter(|d| d.on_fire()) {
            damage.hold_off(ESCAPE);
        }
    }
    if burning.is_none() {
        return;
    }
    if *burning == car && car.is_some_and(|c| cars.get(c).is_ok_and(Damage::on_fire)) {
        prompt.offer(ESCAPE_RANK, ESCAPE_LINE);
    } else {
        *burning = None;
    }
}

#[cfg(test)]
mod tests;
