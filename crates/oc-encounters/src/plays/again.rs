//! The driver from before, whose car still runs. Mostly.

use super::{drive_to, road::push};
use crate::{
    memory::Feeling,
    set::somewhere,
    show::{Beat, Does, Drives, HERO, Order, Pose, Scene, Seat, Show, Sign},
    ways::length,
};
use glam::Vec2;

/// Whether the car will die on the way, in [`Show::sum`].
const SOUND: i64 = 1;
const SICK: i64 = 2;
/// Beside the driver.
const SEAT: u8 = 1;
/// Nobody is driven round the corner.
const NEAR: f32 = 70.0;

/// Where to, and what the choice says.
fn whither(w: &mut Show, s: &Scene, from: Vec2) -> Option<(Vec2, &'static str)> {
    let far = |p: &Vec2| p.distance(from) > NEAR;
    if let Some(mark) = s.lay.marker.filter(far) {
        return Some((mark, "RIDE ALONG TO YOUR MARK"));
    }
    let shop = s.lay.workshops.iter().copied().filter(far).min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
    let to = shop.or(w.goal).or_else(|| somewhere(s.ways, from, (200.0, 500.0), &mut w.dice))?;
    w.goal = Some(to);
    Some((to, "RIDE ALONG TO THE WORKSHOP"))
}

pub fn again(w: &mut Show, s: &Scene) {
    let (car, t) = (s.car(0), w.t(s));
    let ours = s.hero.ride.filter(|r| r.ours == Some(0));
    if ours.is_some_and(|r| r.drives) {
        w.hush();
        w.say(s, 0, "I offered you a SEAT! Not THE seat!");
        return w.finish_with("took the car", 0, Feeling::Grudge, 0.8);
    }
    if car.gone || car.shape < 0.3 {
        w.say(s, 0, "Now it is really dead. I shall buy a bicycle.");
        return w.finish("the car was wrecked");
    }
    w.does[0] = Does::Sit { car: 0, seat: 0 };
    if s.person(0).seat != Seat::Own(0, 0) {
        if t > 12.0 && ours.is_none() {
            w.finish("got out");
        }
        return;
    }
    let stands = car.speed.abs() < 1.0;
    match w.beat {
        // Up to the player, wherever they have got to.
        Beat::Open => {
            w.point(car.at, Sign::Someone);
            let off = car.at.distance(s.hero.at);
            if w.lines == 0 || stands && car.left < 6.0 && off > 22.0 && w.clock > 4.0 && w.lines < 6 {
                w.clock = 0.0;
                if !drive_to(w, s, s.hero.at, 9.5) {
                    return w.finish("no road");
                }
            }
            w.clock += s.dt;
            if off < 22.0 && (stands || car.left < 6.0) && w.clock > 1.0 && s.hero.on_foot() {
                w.sound("honk", car.at);
                w.chat(
                    s,
                    &[(0, "It is you! And look: it still runs!"), (0, "Get in, I owe you one. The brakes are new. Newish. Do you dare?")],
                );
                w.to(s, Beat::Ask);
            } else if t > 100.0 {
                w.finish("did not catch up");
            }
        }
        Beat::Ask => {
            w.drives[0] = Drives::Hazard;
            w.point(car.at, Sign::Someone);
            let near = s.hero.on_foot() && car.at.distance(s.hero.at) < 5.5;
            let Some((to, text)) = whither(w, s, car.at) else { return w.finish("no road") };
            if near && w.tap(s, text) {
                w.goal = Some(to);
                if w.sum == 0 {
                    w.sum = if w.dice.chance(0.3) { SICK } else { SOUND };
                }
                w.out.push(Order::Board { car: 0, seat: SEAT });
                w.to(s, Beat::Round);
            } else if near && w.hold(s, "NOT TODAY") || t > 50.0 || car.at.distance(s.hero.at) > 60.0 {
                w.say(s, 0, "Another day, then. If it lives that long.");
                w.drives[0] = Drives::Rest;
                w.finish_with("no lift today", 0, Feeling::Thanks, 0.4);
            }
        }
        // Getting in.
        Beat::Round => {
            w.drives[0] = Drives::Hazard;
            if ours.is_some() {
                let goal = w.goal.unwrap_or(car.at);
                if !drive_to(w, s, goal, 12.5) {
                    w.say(s, 0, "I do not know the way. I never do. Out, please.");
                    return w.to(s, Beat::Wait);
                }
                // Half of the way, for whoever has to walk the rest.
                w.clock = 0.0;
                w.bumps = length(&w.line) as u32 / 2;
                w.flag = false;
                w.beat = Beat::Ride;
                w.since = s.now;
            } else if t > 12.0 {
                w.to(s, Beat::Ask);
            }
        }
        Beat::Ride => {
            if let Some(goal) = w.goal {
                w.point(goal, Sign::Goal);
            }
            w.drives[0] = Drives::Line { pace: 12.5, stop: true };
            w.clock = if ours.is_some() { 0.0 } else { w.clock + s.dt };
            if w.clock > 1.0 {
                w.hush();
                w.say(s, 0, "Here? Well. It is a nice enough here.");
                return w.finish_with("got out on the way", 0, Feeling::Thanks, 0.6);
            }
            if t > 5.0 && !w.flag {
                w.flag = true;
                w.chat(
                    s,
                    &[
                        (0, "My cousin has looked at it. He says it is not a car, it is a habit."),
                        (HERO, "What is that noise?"),
                        (0, "Which one? The one like a duck is normal."),
                        (0, "When it stops, that is when one worries."),
                    ],
                );
            }
            if w.sum == SICK && t > 8.0 && car.left < w.bumps as f32 {
                w.sum = SOUND;
                w.hush();
                w.say(s, 0, "No. No, no, no. The duck has stopped.");
                w.notice("Get out, stand behind the car, hold the key and walk.");
                w.work = 0.0;
                w.to(s, Beat::Work);
            } else if car.left < 7.0 && stands && t > 3.0 || t > 260.0 {
                w.hush();
                w.say(s, 0, "Here we are! Both of us, and most of the car!");
                w.to(s, Beat::Wait);
            }
        }
        Beat::Work => {
            w.drives[0] = Drives::Hazard;
            if ours.is_some() {
                w.point(car.at, Sign::Someone);
            } else if push(w, s) {
                w.say(s, 0, "The duck! Get in, before it changes its mind!");
                w.to(s, Beat::Ask);
            }
            if t > 110.0 {
                w.say(s, 0, "Leave it. I shall sit here with it for a while.");
                w.stand(0, s.hero.at, Pose::Plain);
                w.set.people[0].home = None;
                if ours.is_some() {
                    w.out.push(Order::Alight);
                }
                w.finish_with("left it standing", 0, Feeling::Thanks, 0.5);
            }
        }
        // Until the player has got out.
        _ => {
            w.drives[0] = Drives::Hazard;
            if ours.is_none() {
                if t > 1.0 {
                    w.say(s, 0, "Now we are even. No, wait. Now YOU owe ME one.");
                    w.drives[0] = Drives::Rest;
                    w.finish_with("was given a lift", 0, Feeling::Thanks, 0.6);
                }
            } else if t > 14.0 && !w.flag || t > 24.0 && w.clock < 1.0 {
                w.clock = if w.flag { 1.0 } else { 0.0 };
                w.flag = true;
                w.say(s, 0, "I have to be somewhere. Would you? The door sticks. Kick it.");
                w.out.push(Order::Alight);
            }
        }
    }
}
