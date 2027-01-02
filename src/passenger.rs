//! Riding along: the player asks a driver who stands still for a lift, sits beside them, says where to stop, and can take the
//! wheel once nobody holds it. The driver goes on in the lanes as before; traffic moves the car, core only fills the seat.

use crate::{
    car::left,
    core::Fleet,
    doors::{Cars, Entering, seize},
    game::Game,
};
use bevy::prelude::*;
use oc_contract::*;
use oc_net::puppets::FriendName;
use oc_traffic::wants::{TRAFFIC, WaitThere};
use oc_vehicles::facts;

/// A driver only talks to somebody at the window while the car stands.
const STANDS: f32 = 0.6;
/// How long the car waits for the player to get in, and at most for them to get out.
const GETTING_IN: f32 = 5.0;
const GETTING_OUT: f32 = 10.0;
/// An empty driver's seat can be taken over up to this speed.
const SLIDE: f32 = 6.0;
/// A driver who was about to stop and is this much faster again has been frightened and forgot about it.
const FORGETS: f32 = 1.5;

/// The hints. All of them fit the smallest picture, which the name of the car beside them would not.
const ALONG: &str = "F  STEAL · E  RIDE ALONG";
/// At a friend's car, which is not to be stolen and whose driver is not asked.
const FRIEND: &str = "E  RIDE ALONG";
const STOP: &str = "E  ASK TO STOP · F  GET OUT";
const WHEEL: &str = "E  TAKE THE WHEEL · F  GET OUT";

const YES: [&str; 4] = [
    "Sure, hop in. No idea where I'm going anyway.",
    "Get in, but keep your shoes off the seats.",
    "Alright. You pick when we stop.",
    "Company! Mind the shopping.",
];
const NO: [&str; 4] = ["Not today, friend.", "I don't know you. Try the bus.", "Sorry, I'm in a hurry.", "Hands off the door, please."];

/// The same driver always gives the same answer: six of ten take a stranger along, and nobody takes one the police want.
pub fn agrees(seed: u32, stars: u8) -> bool {
    stars == 0 && Dice(seed as u64 ^ 0x7269_6465).unit() < 0.6
}

/// Which seat somebody standing here would take: beside the driver from the right, behind the driver from the left.
pub fn seat_from(side: f32, seats: usize) -> Option<u8> {
    match side < 0.0 {
        true if seats > 1 => Some(1),
        false if seats > 2 => Some(2),
        _ => None,
    }
}

/// E does what the player reads. While the last picture showed one of the hints above, the key is meant for this and for nobody
/// else; otherwise it is not meant for this.
#[derive(Resource, Default)]
pub(crate) struct Key {
    shown: bool,
    pressed: bool,
}

/// Before anybody thinks: takes the key away from the others.
pub(crate) fn takes_the_key(mut pressed: ResMut<Pressed>, mut key: ResMut<Key>) {
    key.pressed = std::mem::take(&mut key.shown) && pressed.focus == Focus::Game && pressed.now(Action::Interact);
    if key.pressed {
        pressed.just.retain(|a| *a != Action::Interact);
    }
}

/// After everybody has offered their hints.
pub(crate) fn sees_the_hint(prompt: Res<Prompt>, mut key: ResMut<Key>) {
    key.shown = [ALONG, FRIEND, STOP, WHEEL].contains(&prompt.text.as_str());
}

#[derive(Default)]
pub(crate) struct Lift {
    /// Drivers who said no; only the last few are remembered.
    refused: [Option<Entity>; 8],
    count: usize,
    /// The car the player asked to stop, how long ago, and its lowest speed since.
    stopping: Option<(Entity, f32, f32)>,
    /// The car whose dead driver the player pushes out to take the wheel.
    pushing: Option<Entity>,
}

pub(crate) fn rides_along(
    (pressed, key, clock, wanted): (Res<Pressed>, Res<Key>, Res<Clock>, Res<Wanted>),
    fleet: Res<Fleet>,
    mut game: ResMut<Game>,
    mut prompt: ResMut<Prompt>,
    mut lift: Local<Lift>,
    police: Option<Res<oc_police::wants::PlayerHeld>>,
    mut player: Query<(Entity, &Body, Option<&mut Seated>, Has<Entering>, Has<Dead>), With<Player>>,
    mut cars: Cars,
    others: Query<(&Person, Has<FriendName>), Without<Dead>>,
    corpses: Query<(), (With<Person>, With<Dead>)>,
    mut get: ParamSet<(MessageWriter<GetIn>, MessageWriter<GetOut>, MessageWriter<GotIn>)>,
    mut say: MessageWriter<Say>,
    mut wait: MessageWriter<WaitThere>,
) {
    let Ok((me, body, seated, entering, dead)) = player.single_mut() else { return };
    if dead || entering || pressed.focus != Focus::Game || police.is_some_and(|p| p.by.is_some()) {
        (lift.stopping, lift.pushing) = (None, None);
        return;
    }
    let tap = key.pressed;
    let mut speak = |text: &str| {
        say.write(Say { who: "Driver".into(), text: text.into(), seconds: 3.0, kind: Spoken::Street });
    };

    if let Some(mut seated) = seated {
        let Ok((entity, car, built, mut vehicle, pedals, motion, owner)) = cars.get_mut(seated.car) else { return };
        if seated.seat == 0 {
            (lift.stopping, lift.pushing) = (None, None);
            return;
        }
        let speed = car.velocity.length();
        if vehicle.seats[0].is_some_and(|d| others.contains(d)) {
            // Only the drivers of the traffic stop when asked; the cab of a mission has its own hints and its own way to end.
            if owner.0 != TRAFFIC {
                return;
            }
            if let Some((_, since, least)) = lift.stopping.filter(|s| s.0 == entity) {
                lift.stopping = Some((entity, since + clock.dt, least.min(speed)));
                if speed < STANDS {
                    get.p1().write(GetOut { who: me, dive: false });
                    lift.stopping = None;
                    return;
                }
                if since < GETTING_OUT && speed < least + FORGETS {
                    return;
                }
                // They can be asked again at once.
                lift.stopping = None;
            }
            prompt.offer(21, STOP);
            if tap {
                wait.write(WaitThere { car: entity, seconds: GETTING_OUT, hazards: false });
                speak("Here? Alright, mind the traffic.");
                lift.stopping = Some((entity, 0.0, speed));
            }
        } else if speed < SLIDE && vehicle.shape > 0.0 && vehicle.seats[0].is_none_or(|d| corpses.contains(d)) {
            prompt.offer(21, WHEEL);
            if let Some(dead) = vehicle.seats[0] {
                if tap {
                    get.p1().write(GetOut { who: dead, dive: false });
                    lift.pushing = Some(entity);
                }
            } else if tap || lift.pushing == Some(entity) {
                lift.pushing = None;
                vehicle.seats[seated.seat as usize & 3] = None;
                vehicle.seats[0] = Some(me);
                seated.seat = 0;
                seize(&mut (built, vehicle, pedals, motion, owner));
                game.sitting = 0.0;
                get.p2().write(GotIn { who: me, car: entity, seat: 0, pulled_out: None });
            }
        }
        return;
    }
    (lift.stopping, lift.pushing) = (None, None);

    let Some((entity, car, built, vehicle, _, motion, owner)) = game.reach.and_then(|e| cars.get(e).ok()) else { return };
    let model = &fleet.models[built.model];
    let Some((driver, friend)) = vehicle.seats[0].and_then(|d| others.get(d).ok()) else { return };
    let to = Vec2::new(body.at.x - car.position.x, body.at.z - car.position.z);
    let side = to.dot(left(car.yaw));
    if friend {
        // Any free seat will do, the one on the side one stands on first.
        let seats = facts::of(&model.id).seats.len();
        let free = |n: u8| (n as usize) < seats && vehicle.seats[n as usize].is_none();
        let seat = seat_from(side, seats).into_iter().chain(1..4).find(|&n| free(n));
        let Some(seat) = seat.filter(|_| car.velocity.length() < STANDS && model.bike.is_none()) else { return };
        prompt.offer(22, FRIEND);
        if tap {
            get.p0().write(GetIn { who: me, car: entity, seat, force: false });
        }
        return;
    }
    let stands = *motion == Motion::Guided && car.velocity.length() < STANDS;
    if !stands || owner.0 != TRAFFIC || vehicle.keeper != Keeper::Civilian || model.bike.is_some() || lift.refused.contains(&Some(entity)) {
        return;
    }
    let Some(seat) = seat_from(side, facts::of(&model.id).seats.len()) else { return };
    if vehicle.seats[seat as usize].is_some() || ![&prompt.text, &prompt.beside].iter().any(|t| t.starts_with("F  STEAL")) {
        return;
    }
    prompt.offer(21, ALONG);
    if !tap {
        return;
    }
    let line = driver.seed as usize % 4;
    if agrees(driver.seed, wanted.stars) {
        speak(YES[line]);
        wait.write(WaitThere { car: entity, seconds: GETTING_IN, hazards: false });
        get.p0().write(GetIn { who: me, car: entity, seat, force: false });
    } else {
        speak(NO[line]);
        let i = lift.count % lift.refused.len();
        lift.refused[i] = Some(entity);
        lift.count += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn most_drivers_take_somebody_along_but_nobody_the_police_want() {
        let yes = (0..1000).filter(|s| agrees(*s, 0)).count();
        assert!((520..680).contains(&yes), "{yes}");
        assert!((0..1000).all(|s| !agrees(s, 1)));
    }

    #[test]
    fn the_hints_fit_the_smallest_picture() {
        let room = oc_hud::view::Places::of(320, 180).prompt.w - 8;
        for hint in [ALONG, FRIEND, STOP, WHEEL] {
            assert!(oc_hud::canvas::width(hint) <= room, "{hint}: {} of {room}", oc_hud::canvas::width(hint));
        }
    }

    #[test]
    fn the_seat_is_the_one_at_hand() {
        assert_eq!((seat_from(-1.4, 4), seat_from(1.4, 4)), (Some(1), Some(2)));
        assert_eq!((seat_from(-1.4, 2), seat_from(1.4, 2)), (Some(1), None));
    }
}
