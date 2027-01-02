//! `--bot`: a player that wanders by itself. It only sees what a player could see and only acts through [`Pressed`], so it walks,
//! steals cars, drives in the lanes, shoots, and presses odd keys the way people do. A seed gives the same choices again.

use crate::{
    car::{Car, forward},
    game::Game,
};
use bevy::prelude::*;
use oc_city::graph::{Lane, read_lanes};
use oc_contract::*;
use std::{collections::BTreeMap, f32::consts::PI};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Plan {
    Walk(Vec2),
    /// To a car, and into it.
    Steal(Entity),
    Drive {
        until: f32,
    },
    /// Out of the car, in a dive or after stopping.
    Leave {
        dive: bool,
    },
    Fight(Entity),
}

#[derive(Resource)]
pub struct Bot {
    dice: Dice,
    plan: Plan,
    /// Seconds in this plan.
    t: f32,
    held: Vec<Action>,
    lanes: Vec<Lane>,
    lane: Option<usize>,
    /// Where it was a moment ago, to notice that it is stuck.
    mark: (Vec3, f32),
    stuck: u32,
    back_off: f32,
    odd: f32,
    /// `--pace`: on foot only, back and forth along the kerb 20 m either way from where it started.
    pub pace: bool,
    /// `--spot`: where the pace walk is, instead of a kerb from the dice.
    pub spot: Option<Vec2>,
    origin: Option<Vec2>,
    leg: u32,
    /// What it did, for the report.
    pub did: BTreeMap<&'static str, u32>,
    pub walked: f32,
    pub driven: f32,
}

impl Bot {
    pub fn new(seed: u64) -> Bot {
        Bot {
            dice: Dice(seed),
            plan: Plan::Walk(Vec2::splat(f32::NAN)),
            t: 0.0,
            held: Vec::new(),
            lanes: Vec::new(),
            lane: None,
            mark: (Vec3::ZERO, 0.0),
            stuck: 0,
            back_off: 0.0,
            odd: 3.0,
            pace: false,
            spot: None,
            origin: None,
            leg: 0,
            did: BTreeMap::new(),
            walked: 0.0,
            driven: 0.0,
        }
    }

    fn start(&mut self, plan: Plan) {
        let name = match plan {
            Plan::Walk(_) => "walks",
            Plan::Steal(_) => "cars wanted",
            Plan::Drive { .. } => "drives",
            Plan::Leave { dive: true } => "dives",
            Plan::Leave { dive: false } => "stops",
            Plan::Fight(_) => "fights",
        };
        *self.did.entry(name).or_default() += 1;
        (self.plan, self.t, self.stuck, self.back_off) = (plan, 0.0, 0, 0.0);
    }
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(2.0 * PI) - PI
}

/// The nearest point of a lane, its number, and how far along the lane it is.
fn on_lane(lane: &Lane, p: Vec2) -> (f32, f32) {
    let (mut best, mut gone) = ((f32::MAX, 0.0), 0.0);
    for pair in lane.path.windows(2) {
        let way = pair[1] - pair[0];
        let length = way.length().max(1e-3);
        let s = ((p - pair[0]).dot(way) / length).clamp(0.0, length);
        let d = p.distance(pair[0] + way / length * s);
        if d < best.0 {
            best = (d, gone + s);
        }
        gone += length;
    }
    best
}

fn length(lane: &Lane) -> f32 {
    lane.path.windows(2).map(|p| p[0].distance(p[1])).sum()
}

fn along(lane: &Lane, mut s: f32) -> Vec2 {
    for pair in lane.path.windows(2) {
        let l = pair[0].distance(pair[1]);
        if s <= l {
            return pair[0].lerp(pair[1], s / l.max(1e-3));
        }
        s -= l;
    }
    *lane.path.last().unwrap_or(&Vec2::ZERO)
}

/// Where to steer, and how fast to go there.
fn road(bot: &mut Bot, car: &Car) -> (Vec2, f32) {
    let p = flat(car.position);
    let ahead = forward(car.yaw);
    let good = |l: &Lane| {
        let (d, s) = on_lane(l, p);
        let way = (along(l, s + 4.0) - along(l, (s - 1.0).max(0.0))).normalize_or_zero();
        d + 6.0 * (1.0 - way.dot(ahead))
    };
    if bot.lane.is_none_or(|i| on_lane(&bot.lanes[i], p).0 > 9.0) {
        bot.lane = (0..bot.lanes.len())
            .filter(|&i| !bot.lanes[i].turn && !bot.lanes[i].path.is_empty())
            .min_by(|&a, &b| good(&bot.lanes[a]).total_cmp(&good(&bot.lanes[b])));
    }
    let Some(i) = bot.lane else { return (p + ahead * 10.0, 6.0) };
    let (_, s) = on_lane(&bot.lanes[i], p);
    let (whole, look) = (length(&bot.lanes[i]), 6.0 + car.velocity.length() * 0.7);
    if s + look > whole {
        let next = bot.lanes[i].next.clone();
        let ways: Vec<usize> = next.iter().copied().filter(|&n| !bot.lanes[n].u_turn).collect();
        let ways = if ways.is_empty() { next } else { ways };
        if !ways.is_empty() {
            let n = ways[bot.dice.roll() as usize % ways.len()];
            if whole - s < 3.0 || s + look > whole + 2.0 {
                bot.lane = Some(n);
            }
            let limit = if bot.lanes[n].turn { 7.0 } else { bot.lanes[n].limit };
            return (along(&bot.lanes[n], (s + look - whole).max(0.5)), limit.min(9.0));
        }
    }
    (along(&bot.lanes[i], s + look), (bot.lanes[i].limit * 1.15).min(18.0))
}

type Me = (&'static Body, &'static Act, Option<&'static Seated>, Has<Dead>);

fn play(
    mut bot: ResMut<Bot>,
    clock: Res<Clock>,
    town: Option<Res<Town>>,
    game: Option<Res<Game>>,
    mut pressed: ResMut<Pressed>,
    view: Res<View>,
    me: Query<Me, With<Player>>,
    others: Query<(Entity, &Body), (With<Person>, Without<Player>, Without<Dead>, Without<Seated>)>,
    cars: Query<&Vehicle>,
) {
    let (Some(town), Some(game)) = (town, game) else { return };
    let Ok((body, act, seated, dead)) = me.single() else { return };
    let bot = &mut *bot;
    if bot.lanes.is_empty() {
        bot.lanes = read_lanes(&town.folder).unwrap_or_else(|e| {
            error!("{e}");
            Vec::new()
        });
    }
    let dt = clock.dt;
    bot.t += dt;
    let (mut down, mut step, mut look): (Vec<Action>, Vec2, Vec2) = default();
    let p = flat(body.at);
    // Taps last a tenth of a second and come again after half a one.
    let tap = |t: f32| t % 0.5 < 0.1;
    let aim_at = |look: &mut Vec2, to: Vec3| {
        let d = to - view.eye;
        let off = turn(game.eye.yaw, d.x.atan2(d.z));
        let pitch = -(d.y / flat(d).length().max(0.1)).atan();
        *look = Vec2::new((-off).clamp(-5.0 * dt, 5.0 * dt), (game.eye.pitch - pitch).clamp(-3.0 * dt, 3.0 * dt));
        off.abs()
    };

    if bot.t - bot.mark.1 > 1.0 || bot.t < bot.mark.1 {
        let still = body.at.distance(bot.mark.0) < 0.35;
        bot.stuck = if still { bot.stuck + 1 } else { 0 };
        bot.mark = (body.at, bot.t);
    }
    let gone = body.velocity.length() * dt;

    if pressed.focus != Focus::Game {
        // It opened something: look at it for a moment, then leave.
        down.extend(tap(clock.seconds as f32 + bot.t).then_some(Action::Back));
    } else if dead || matches!(act, Act::Cuffed | Act::HandsUp | Act::Limp) {
        bot.t = 0.0;
    } else if let Some(seated) = seated {
        bot.driven += gone;
        if !matches!(bot.plan, Plan::Drive { .. } | Plan::Leave { .. }) {
            let until = bot.dice.between(15.0, 50.0);
            bot.start(Plan::Drive { until });
            bot.lane = None;
        }
        let Some(car) = game.vehicles.iter().find(|v| v.entity == seated.car).map(|v| &v.car) else { return };
        let speed = car.speed();
        match bot.plan {
            Plan::Leave { dive } => {
                step.y = if dive { 0.6 } else { -speed.clamp(-1.0, 1.0) };
                if (dive && speed > 6.0 || !dive && speed.abs() < 1.0) && tap(bot.t) {
                    down.push(Action::EnterCar);
                }
                if bot.t > 8.0 {
                    bot.start(Plan::Drive { until: 15.0 });
                }
            }
            Plan::Drive { until } => {
                let (to, limit) = road(bot, car);
                let d = to - flat(car.position);
                let off = turn(car.yaw + car.yaw_rate * 0.2, d.x.atan2(d.y));
                bot.back_off -= dt;
                if bot.back_off > 0.0 {
                    step = Vec2::new(off.signum() * 0.8, -0.8);
                } else {
                    let want = if off.abs() > 0.6 { 4.5 } else { limit };
                    step = Vec2::new((-off * 2.2).clamp(-1.0, 1.0), if speed < want { 0.8 } else { -((speed - want) / 4.0).min(1.0) });
                    if bot.stuck > 2 {
                        *bot.did.entry("backed off").or_default() += 1;
                        (bot.back_off, bot.mark.1) = (1.8, bot.t);
                    }
                }
                let wreck = cars.get(seated.car).is_ok_and(|v| v.shape <= 0.05 || v.on_fire);
                if bot.t > until || wreck || bot.stuck > 12 {
                    let dive = !wreck && bot.dice.unit() < 0.3;
                    bot.start(Plan::Leave { dive });
                }
            }
            _ => {}
        }
    } else {
        bot.walked += gone;
        let mut go = |look: &mut Vec2, to: Vec2, run: bool| {
            let off = aim_at(look, Vec3::new(to.x, view.eye.y - 0.3, to.y));
            if off < 0.5 {
                step = Vec2::Y;
                if run {
                    down.push(Action::Run);
                }
                if bot.stuck > 0 {
                    // Round whatever is in the way.
                    step = Vec2::new(if bot.stuck.is_multiple_of(2) { 1.0 } else { -1.0 }, 0.4);
                }
            }
        };
        let next = match bot.plan {
            Plan::Walk(to) => {
                if to.is_finite() {
                    go(&mut look, to, false);
                }
                !to.is_finite() || p.distance(to) < 2.0 || bot.t > 25.0 || bot.stuck > 5
            }
            Plan::Steal(car) => match game.vehicles.iter().find(|v| v.entity == car) {
                Some(v) if bot.t < 25.0 && bot.stuck < 6 => {
                    if game.reach.is_some() {
                        // Tap for a standing car; held on for one that rolls away.
                        if v.car.speed() > 4.0 || tap(bot.t) {
                            down.push(Action::EnterCar);
                        }
                    } else {
                        go(&mut look, flat(v.car.position), true);
                    }
                    false
                }
                _ => true,
            },
            Plan::Fight(who) => match others.get(who) {
                Ok((_, other)) if bot.t < 7.0 => {
                    let d = other.at.distance(body.at);
                    let off = aim_at(&mut look, other.at + Vec3::Y * 1.2);
                    if d > 12.0 {
                        go(&mut look, flat(other.at), true);
                    } else {
                        down.push(Action::Aim);
                        if off < 0.1 && tap(bot.t) {
                            down.push(Action::Fire);
                            if d < 2.0 {
                                down.push(Action::Melee);
                            }
                        } else if d > 1.6 {
                            step = Vec2::Y;
                        }
                    }
                    false
                }
                _ => true,
            },
            Plan::Drive { .. } | Plan::Leave { .. } => true,
        };
        if next {
            let dice = bot.dice.unit();
            let car = game
                .vehicles
                .iter()
                .filter(|v| v.car.position.distance(body.at) < 70.0 && Some(v.entity) != game.last_car)
                .min_by(|a, b| a.car.position.distance(body.at).total_cmp(&b.car.position.distance(body.at)));
            let person = others.iter().filter(|o| o.1.at.distance(body.at) < 35.0).min_by(|a, b| a.0.cmp(&b.0));
            let plan = if bot.pace {
                // On foot and never in a car: the kerb 20 m either way from where it started, in turn.
                // Where it starts is the seed's: a kerb 15 to 45 m off, from the dice.
                let origin = match bot.origin {
                    Some(o) => o,
                    None => {
                        let way = Vec2::from_angle(bot.dice.between(0.0, 2.0 * PI)) * bot.dice.between(15.0, 45.0);
                        let at = bot.spot.unwrap_or(p + way);
                        let o = game.nearest_lane(at).map_or(at, |l| l.0);
                        bot.origin = Some(o);
                        o
                    }
                };
                bot.leg += 1;
                let to = origin + Vec2::new(if bot.leg.is_multiple_of(2) { 0.0 } else { 20.0 }, 0.0);
                Plan::Walk(game.nearest_lane(to).map_or(to, |l| l.0))
            } else {
                match (car, person) {
                    (Some(v), _) if dice < 0.6 => Plan::Steal(v.entity),
                    (_, Some(o)) if dice < 0.8 => Plan::Fight(o.0),
                    _ => {
                        let way = Vec2::from_angle(bot.dice.between(0.0, 2.0 * PI)) * bot.dice.between(15.0, 45.0);
                        // To the nearest street, or it would spend its life in front of a wall.
                        Plan::Walk(game.nearest_lane(p + way).map_or(p + way, |l| l.0))
                    }
                }
            };
            bot.start(plan);
        }
    }

    // Odd keys now and then.
    bot.odd -= dt;
    if !bot.pace && bot.odd < 0.0 {
        if bot.odd < -0.1 {
            bot.odd = bot.dice.between(2.0, 6.0);
        }
        use Action::*;
        let odd = [Jump, Interact, Reload, NextWeapon, LastWeapon, Crouch, Cover, Horn, Headlights, RadioNext, Phone, Map, Block, Accept];
        down.push(odd[(clock.seconds * 0.7) as usize % odd.len()]);
    }

    let just = down.iter().copied().filter(|a| !bot.held.contains(a)).collect();
    let focus = pressed.focus;
    bot.held.clone_from(&down);
    *pressed = Pressed { down, just, step, look, fly: Vec2::ZERO, focus };
}

pub struct BotPlugin {
    pub seed: u64,
    pub pace: bool,
    pub spot: Option<Vec2>,
}

impl Plugin for BotPlugin {
    fn build(&self, app: &mut App) {
        let mut bot = Bot::new(self.seed);
        bot.pace = self.pace;
        bot.spot = self.spot;
        app.insert_resource(bot).add_systems(Update, play.after(Phase::Input).before(oc_camera::plugin::Hands));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bot_follows_a_lane_into_the_next_one() {
        let lane = |a: Vec2, b: Vec2, next: Vec<usize>| Lane { path: vec![a, b], next, limit: 12.0, turn: false, u_turn: false };
        let mut bot = Bot::new(1);
        bot.lanes = vec![
            lane(Vec2::ZERO, Vec2::new(0.0, 60.0), vec![1]),
            lane(Vec2::new(0.0, 60.0), Vec2::new(60.0, 60.0), vec![]),
            // The other direction is nearer, but the car looks the other way.
            lane(Vec2::new(-1.0, 60.0), Vec2::new(-1.0, 0.0), vec![]),
        ];
        let mut car = Car::new(Vec3::new(-0.8, 0.0, 20.0), 0.0);
        let (to, speed) = road(&mut bot, &car);
        assert!(bot.lane == Some(0) && (to - Vec2::new(0.0, 26.0)).length() < 0.1 && speed > 10.0, "{to} {speed}");
        car.position.z = 58.0;
        let (to, speed) = road(&mut bot, &car);
        assert!(to.x > 2.0 && to.y > 59.0 && speed <= 9.0, "{to} {speed}");
        assert_eq!(bot.lane, Some(1));
    }
}
