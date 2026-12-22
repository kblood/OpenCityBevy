//! A security van on its round: three stops, two guards with pistols, and more money than anywhere else in the street.

use super::{beaten, brawl, drive_off, held_up};
use crate::{
    forward,
    set::{VAN_HALF, errand},
    show::{Beat, Does, Drives, Pose, Scene, Seat, Show, Sign, Who, Wrong},
};

const DRIVER: usize = 0;
const GUARD: usize = 1;
/// What is in the bag, and what is in the van.
pub const BAG: i64 = 380;
pub const SAFE: i64 = 780;
/// Seconds of work at the doors: in the street, and where nobody disturbs.
const FORCE: f32 = 9.0;
const QUIETLY: f32 = 4.0;
const STOPS: u32 = 3;
const HOLD_OUT: f32 = 95.0;

// `sum` holds what has been taken: 1 the bag, 2 the safe.

pub fn van(w: &mut Show, s: &Scene) {
    let (car, t) = (s.car(0), w.t(s));
    if car.hero && w.beat != Beat::Chase {
        w.hush();
        w.notice("The van is yours. Take it where nobody looks, get out and force the back doors.");
        w.goal = Some(car.at);
        w.to(s, Beat::Chase);
        return;
    }
    if !matches!(w.beat, Beat::Fight | Beat::Chase) {
        let rear = car.at - forward(car.yaw) * (VAN_HALF + 0.7);
        let robs = guard_robbed(w, s);
        let forces = s.hero.on_foot() && car.speed.abs() < 1.0 && s.hero.at.distance(rear) < 1.6;
        if forces {
            w.hold(s, "FORCE THE DOORS");
            w.work = if s.hero.holding { w.work + s.dt } else { 0.0 };
        }
        if robs || w.work > 0.8 || beaten(s, DRIVER) || beaten(s, GUARD) || car.shape < 0.6 {
            w.hush();
            w.say(s, if s.out(GUARD) { DRIVER } else { GUARD }, "Robbery! Get down! Hit the alarm!");
            return w.to(s, Beat::Fight);
        }
    }
    match w.beat {
        // Out with the bag.
        Beat::Open => {
            let door = errand(s.ways, car.at, forward(car.yaw), 15.0);
            w.does[DRIVER] = Does::Sit { car: 0, seat: 0 };
            w.does[GUARD] = Does::Go { to: door, speed: 1.3 };
            w.point(car.at, Sign::Someone);
            if !w.flag && s.off(GUARD) < 14.0 {
                w.flag = true;
                w.say(s, GUARD, "Two metres, please. Nothing in here but paper.");
            }
            if s.person(GUARD).at.distance(door) < 1.2 || t > 25.0 {
                w.to(s, Beat::Work);
            }
        }
        Beat::Work => {
            let me = s.person(GUARD).at;
            w.stand(GUARD, me - w.spot.road, Pose::Plain);
            w.point(car.at, Sign::Someone);
            if t > 7.0 {
                w.to(s, Beat::Carry);
            }
        }
        // And back.
        Beat::Carry => {
            w.does[GUARD] = Does::Sit { car: 0, seat: 1 };
            w.point(car.at, Sign::Someone);
            let in_van = s.person(GUARD).seat == Seat::Own(0, 1);
            if in_van || t > 35.0 {
                w.count += 1;
                let last = w.count >= STOPS;
                let off = if last { (300.0, 800.0) } else { (150.0, 420.0) };
                if in_van && drive_off(w, s, off, 11.0, !last) && !last {
                    w.to(s, Beat::Round);
                } else {
                    w.finish("the round was done");
                }
            }
        }
        // To the next stop.
        Beat::Round => {
            w.point(car.at, Sign::Someone);
            if car.left < 6.0 && car.speed.abs() < 0.8 {
                w.drives[0] = Drives::Rest;
                w.to(s, Beat::Open);
            } else if t > 130.0 {
                w.finish("the round was done");
            }
        }
        Beat::Chase => stolen(w, s),
        _ => fight(w, s),
    }
}

/// The guard is on foot with the bag, and the player wants it.
fn guard_robbed(w: &mut Show, s: &Scene) -> bool {
    if !matches!(w.beat, Beat::Open | Beat::Work | Beat::Carry) || s.person(GUARD).seat != Seat::None {
        return false;
    }
    let near = s.close(GUARD, 2.3) && (s.hero.armed || held_up(s, GUARD));
    if near && w.tap(s, "TAKE THE BAG") {
        take_bag(w, s);
        return true;
    }
    false
}
fn take_bag(w: &mut Show, s: &Scene) {
    w.sum |= 1;
    w.crime(Wrong::Robbery, Who::Hero, Some(GUARD));
    w.sound("whoosh", s.person(GUARD).at);
    w.pay(BAG, "A bag full of paper");
}

fn fight(w: &mut Show, s: &Scene) {
    let car = s.car(0);
    w.drives[0] = if w.t(s) < 40.0 { Drives::Howl } else { Drives::Hazard };
    let quiet = brawl(w, s, &[GUARD, DRIVER], 0.55);
    if s.hero.on_foot() {
        let guard = s.person(GUARD);
        if w.sum & 1 == 0 && s.out(GUARD) && guard.seat == Seat::None && s.off(GUARD) < 2.2 {
            if w.tap(s, "TAKE THE BAG") {
                take_bag(w, s);
            }
        } else {
            doors(w, s, FORCE);
        }
    }
    if quiet && w.sum & 2 == 0 {
        w.point(car.at, Sign::Goal);
    }
    let off = car.at.distance(s.hero.at);
    if off > HOLD_OUT || w.sum == 3 && quiet || w.t(s) > 200.0 {
        w.finish(if w.sum == 0 { "the guards won" } else { "got away with it" });
    }
}

/// Holding the key at the back of the van.
fn doors(w: &mut Show, s: &Scene, seconds: f32) {
    let car = s.car(0);
    let rear = car.at - forward(car.yaw) * (VAN_HALF + 0.7);
    if w.sum & 2 != 0 || car.speed.abs() > 1.0 || s.hero.at.distance(rear) > 1.7 {
        return;
    }
    w.hold(s, format!("FORCE THE DOORS  {}%", (w.work / seconds * 100.0).clamp(0.0, 99.0) as u32));
    if !s.hero.holding {
        return;
    }
    // A knock now and then, so that one hears it goes on.
    if (w.work / 1.4).floor() != ((w.work + s.dt) / 1.4).floor() {
        w.sound("metal_light", rear);
    }
    w.work += s.dt;
    if w.work > seconds {
        w.sum |= 2;
        w.crime(Wrong::Burglary, Who::Hero, None);
        w.sound("cash", rear);
        w.notice(format!("The boxes hold ${SAFE}."));
        w.pay(SAFE, "The inside of a van");
    }
}

/// The player drove off with it.
fn stolen(w: &mut Show, s: &Scene) {
    let car = s.car(0);
    let far = w.goal.is_none_or(|from| from.distance(car.at) > 150.0);
    for i in [DRIVER, GUARD] {
        w.does[i] = if s.off(i) < 60.0 && !far && !s.out(i) { Does::Fight { skill: 0.5 } } else { Does::Leave };
    }
    if w.sum & 2 != 0 {
        return w.finish("got away with the van");
    }
    if s.hero.on_foot() {
        w.point(car.at, Sign::Goal);
        doors(w, s, if far { QUIETLY } else { FORCE });
    }
    if car.gone || car.shape < 0.15 || car.at.distance(s.hero.at) > 180.0 || w.t(s) > 300.0 {
        w.finish("left the van");
    }
}
