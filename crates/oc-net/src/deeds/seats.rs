//! My person in a car that another player keeps, and theirs in mine. The keeper decides who gets a seat. At the wheel nobody sits
//! down before the car has changed hands: core leaves the request alone, this asks for the car, and asks core again when it is ours.
//! A driver of the city's is pulled out first, by the keeper: the car is asked for once nobody is at the wheel.

use super::*;
use std::collections::HashMap;

/// So long the keeper has to hand a car over, and so long to get a driver out of it.
const PATIENCE: f32 = 2.0;
const JACKING: f32 = 8.0;
/// So long a seat stays promised to whoever was let in, while they walk round and climb aboard.
const PROMISED: f64 = 6.0;
/// So long after a refusal somebody who was already on the way in is put out again.
const PUT_OUT: f32 = 8.0;
/// Faster than this nobody gets in.
const ROLLING: f32 = 1.0;

struct Wish {
    car: Entity,
    seat: u8,
    force: bool,
    /// Somebody is being pulled out: the car is asked for when they are gone.
    jacking: bool,
    /// The car was between two keepers when the key was pressed: nobody has been asked yet.
    unasked: bool,
    waited: f32,
}

#[derive(Resource, Default)]
pub(super) struct Seats {
    /// I wait for this car to be mine.
    wish: Option<Wish>,
    /// The car of another's that my person is in, or on the way into.
    aboard: Option<Entity>,
    /// Refused: get out of this one as soon as I am in, for so long.
    out: Option<(Entity, f32)>,
    /// Seats of mine that are promised: to whom, and until when.
    promised: HashMap<(Entity, u8), (u8, f64)>,
}

fn notice(out: &mut MessageWriter<Notice>, text: impl Into<String>) {
    out.write(Notice { text: text.into(), big: false, answer: true });
}

#[derive(SystemParam)]
pub(super) struct Ask<'w> {
    get_in: MessageWriter<'w, GetIn>,
    get_out: MessageWriter<'w, GetOut>,
    notice: MessageWriter<'w, Notice>,
}

pub(super) fn hear(
    mut heard: MessageReader<HeardWord>,
    names: Names,
    (clock, time): (Res<Clock>, Res<Time<Real>>),
    mut seats: ResMut<Seats>,
    cars: Query<(&Vehicle, &Body)>,
    (seated, dead): (Query<&Seated>, Query<(), With<Dead>>),
    mut ask: Ask,
    mut send: MessageWriter<SendWord>,
) {
    let now = clock.seconds;
    seats.promised.retain(|_, p| p.1 > now);
    for h in heard.read() {
        match &h.what {
            &Word::GetIn { car, seat, force } => {
                let Some(e) = names.entity(car) else { continue };
                let Some(who) = names.person_of(h.from) else { continue };
                let refuse = |why: &str| SendWord { to: Some(h.from), what: Word::Refused { what: car, why: why.into() } };
                let Ok((vehicle, body)) = cars.get(e) else {
                    send.write(refuse("That is not there any more."));
                    continue;
                };
                let inside = vehicle.seats.get(seat as usize).copied().flatten().filter(|i| *i != who);
                let taken =
                    inside.is_some_and(|i| !force || names.player(i)) || seats.promised.get(&(e, seat)).is_some_and(|p| p.0 != h.from);
                let why = if names.afar(e) {
                    "It has just changed hands."
                } else if seat >= 4 || vehicle.shape <= 0.0 {
                    "There is no getting into that."
                } else if taken {
                    "That seat is taken."
                } else if body.velocity.length() > ROLLING {
                    "It is moving."
                } else {
                    seats.promised.insert((e, seat), (h.from, now + PROMISED));
                    ask.get_in.write(GetIn { who, car: e, seat, force });
                    continue;
                };
                send.write(refuse(why));
            }
            &Word::GetOut { car, dive } => {
                let Some(e) = names.entity(car) else { continue };
                seats.promised.retain(|k, p| k.0 != e || p.0 != h.from);
                if let Some(who) = names.person_of(h.from) {
                    ask.get_out.write(GetOut { who, dive });
                }
            }
            Word::Refused { what, why } => {
                notice(&mut ask.notice, why.clone());
                let Some(e) = names.entity(*what) else { continue };
                if seats.wish.as_ref().is_some_and(|w| w.car == e) {
                    seats.wish = None;
                }
                if seats.aboard == Some(e) {
                    (seats.aboard, seats.out) = (None, Some((e, 0.0)));
                }
            }
            _ => {}
        }
    }
    let Some(me) = names.me() else { return };
    let dt = time.delta_secs();
    let seats = &mut *seats;
    if let Some(wish) = &mut seats.wish {
        wish.waited += dt;
        let empty = cars.get(wish.car).is_ok_and(|c| c.0.seats[0].is_none_or(|d| d == me || dead.contains(d)));
        // A passenger who has been sent on to the keeper waits for nothing more.
        let mut passed_on = false;
        if wish.unasked
            && let Some((what, keeper)) = names.theirs(wish.car)
        {
            wish.unasked = false;
            if wish.seat == 0 {
                word(&mut send, Some(keeper), Word::Want { what });
            } else {
                word(&mut send, Some(keeper), Word::GetIn { car: what, seat: wish.seat, force: false });
                (seats.aboard, passed_on) = (Some(wish.car), true);
            }
        }
        if wish.jacking && empty && names.afar(wish.car) {
            (wish.jacking, wish.waited) = (false, 0.0);
            if let Some((what, keeper)) = names.theirs(wish.car) {
                word(&mut send, Some(keeper), Word::Want { what });
            }
        }
        if passed_on {
            seats.wish = None;
        } else if !names.afar(wish.car) && cars.contains(wish.car) {
            // A passenger is on the way in already: only the wheel had to wait.
            if wish.seat == 0 {
                ask.get_in.write(GetIn { who: me, car: wish.car, seat: 0, force: wish.force });
            }
            seats.wish = None;
        } else if wish.waited > if wish.jacking { JACKING } else { PATIENCE } || !cars.contains(wish.car) {
            notice(&mut ask.notice, "No answer about that car. Try again.");
            seats.wish = None;
        }
    }
    if let Some((car, waited)) = &mut seats.out {
        *waited += dt;
        if seated.get(me).is_ok_and(|s| s.car == *car) {
            ask.get_out.write(GetOut { who: me, dive: false });
            seats.out = None;
        } else if *waited > PUT_OUT {
            seats.out = None;
        }
    }
}

pub(super) fn tell(
    names: Names,
    mut seats: ResMut<Seats>,
    mut get_in: MessageReader<GetIn>,
    mut get_out: MessageReader<GetOut>,
    cars: Query<&Vehicle>,
    (seated, dead): (Query<&Seated>, Query<(), With<Dead>>),
    mut send: MessageWriter<SendWord>,
    mut told: MessageWriter<Notice>,
) {
    let Some(me) = names.me() else { return };
    for g in get_in.read().filter(|g| g.who == me) {
        let Some((what, keeper)) = names.theirs(g.car) else {
            // Not ours and nobody's to ask just now: it is changing hands, perhaps to us. The key is not forgotten.
            if !names.afar(g.car) {
                seats.wish = None;
            } else if seats.wish.as_ref().is_none_or(|w| w.car != g.car || w.seat != g.seat) {
                seats.wish = Some(Wish { car: g.car, seat: g.seat, force: g.force, jacking: false, unasked: true, waited: 0.0 });
            }
            continue;
        };
        if g.seat == 0 {
            let driver = cars.get(g.car).ok().and_then(|v| v.seats[0]).filter(|d| *d != me && !dead.contains(*d));
            if driver.is_some_and(|d| names.player(d) || !g.force) {
                notice(&mut told, "Somebody is at the wheel.");
            } else if seats.wish.as_ref().is_none_or(|w| w.car != g.car) {
                let jacking = driver.is_some();
                seats.wish = Some(Wish { car: g.car, seat: 0, force: g.force, jacking, unasked: false, waited: 0.0 });
                let ask = if jacking { Word::GetIn { car: what, seat: 0, force: true } } else { Word::Want { what } };
                word(&mut send, Some(keeper), ask);
            }
        } else {
            seats.aboard = Some(g.car);
            // A passenger pulls nobody out.
            word(&mut send, Some(keeper), Word::GetIn { car: what, seat: g.seat, force: false });
        }
    }
    for g in get_out.read().filter(|g| g.who == me) {
        seats.wish = None;
        let car = seated.get(me).ok().map(|s| s.car).or(seats.aboard);
        seats.aboard = None;
        if let Some((car, keeper)) = car.and_then(|c| names.theirs(c)) {
            word(&mut send, Some(keeper), Word::GetOut { car, dive: g.dive });
        }
    }
    if let Ok(s) = seated.get(me)
        && names.afar(s.car)
    {
        seats.aboard = Some(s.car);
    }
}
