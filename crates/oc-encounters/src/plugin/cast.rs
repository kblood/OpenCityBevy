//! One of our people or cars: how they do what the scene asks, and how they go when it is over.

use super::{
    US,
    stage::{Me, Stage, flat, is_gun},
};
use crate::{
    dice::Dice,
    drive::{Driver, Feet, Pose as Stance, halt, pushed},
    forward, heading, left,
    show::{CarSeen, Does, Drives, Pose, Seat, Seen},
    ways::Ways,
};
use bevy::prelude::*;
use oc_contract::*;

/// As near as this to another player, somebody or some car that leaves is not taken away.
const WATCHED: f32 = 70.0;

/// Who owns whoever is being cuffed.
const POLICE: &str = "police";
/// A body that has not appeared after this long never will.
const PATIENCE: f64 = 8.0;
/// Seconds between two looks at whether somebody can go.
const LOOK: f64 = 0.4;
/// Whoever leaves walks like this, and drives like that.
const WALK: f32 = 1.35;
const PACE: f32 = 9.5;
/// So long they wait in the car for the others.
const WAIT: f64 = 14.0;

/// What became of a car that is on its way out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fate {
    Here,
    /// Somebody else has it, or it is no more.
    Lost,
    /// Nobody sees it: it can go, with all who sit in it.
    Done,
}

/// What both have.
#[derive(Clone, Copy, Debug)]
pub(super) struct Life {
    pub entity: Entity,
    since: f64,
    there: bool,
    gone: bool,
    /// Somebody else owns it now.
    lost: bool,
    /// The police have them for now. They may get loose, and then they are ours again.
    held: bool,
    asked: f64,
    /// Over for them since then.
    leaving: Option<f64>,
    look: f64,
}
impl Life {
    pub fn is_there(&self) -> bool {
        self.there && !self.gone
    }
    fn new(entity: Entity, now: f64) -> Life {
        Life { entity, since: now, there: false, gone: false, lost: false, held: false, asked: -10.0, leaving: None, look: 0.0 }
    }
    /// Not more often than that.
    fn may_ask(&mut self, now: f64, every: f64) -> bool {
        let may = now - self.asked >= every;
        if may {
            self.asked = now;
        }
        may
    }
    /// Notices that a body has come or gone. True while there is one.
    fn check(&mut self, body: bool, owner: Option<&Owner>, now: f64) -> bool {
        if body {
            self.there = true;
            self.lost = owner.is_some_and(|o| o.0 != US);
            self.held = owner.is_some_and(|o| o.0 == POLICE);
        } else if self.there || now - self.since > PATIENCE {
            self.gone = true;
        }
        body
    }
    /// Time for another look at whether it can go.
    fn looks(&mut self, now: f64) -> bool {
        let looks = now >= self.look;
        if looks {
            self.look = now + LOOK;
        }
        looks
    }
}

pub(super) struct Actor {
    pub life: Life,
    /// The seed of their face, by which they are remembered.
    pub face: u32,
    pub seen: Seen,
    pub does: Does,
    /// Goes back to this car of ours when it is over.
    pub home: Option<(Entity, u8)>,
    /// Stays where they are until nobody looks.
    pub stays: bool,
    weapon: Option<&'static str>,
    /// They were given one that reaches far.
    gun: bool,
    guitar: bool,
    hero: Vec2,
    path: Vec<Vec2>,
    path_to: Vec2,
    planned: f64,
    stood: f32,
    side: f32,
    /// Where they run to, and until when they do not think about it again.
    run: (Vec2, f64),
}

pub(super) struct Wagon {
    pub life: Life,
    pub seen: CarSeen,
    pub half: f32,
    /// A boat: the water moves it, and nobody of ours is at its helm.
    afloat: bool,
    driver: Driver,
    line: u32,
    /// Somebody alive at the wheel who is not the player.
    driven: bool,
}

/// Sets an act without undoing a fall, a fight or a car door.
fn calm(act: &mut Act, to: Act) {
    if matches!(*act, Act::Move | Act::Talk | Act::CallPhone | Act::Cower | Act::HandsUp) && *act != to {
        *act = to;
    }
}

impl Actor {
    pub fn new(entity: Entity, face: u32, weapon: Option<&'static str>, at: Vec2, yaw: f32, now: f64) -> Actor {
        Actor {
            life: Life::new(entity, now),
            face,
            seen: Seen { at, yaw, ..Seen::default() },
            does: Does::Leave,
            home: None,
            stays: false,
            weapon,
            gun: weapon.is_some_and(is_gun),
            guitar: false,
            hero: Vec2::ZERO,
            path: Vec::new(),
            path_to: Vec2::INFINITY,
            planned: -10.0,
            stood: 0.0,
            side: 1.0,
            run: (Vec2::ZERO, 0.0),
        }
    }

    /// Where they are now, and how they are.
    pub fn sense(&mut self, st: &mut Stage, me: &Me, cars: &[Wagon]) {
        let now = st.now();
        self.hero = me.hero.at;
        let body = st.bodies.get(self.life.entity).ok();
        if self.life.check(body.is_some(), body.and_then(|b| b.5), now)
            && let Some((_, body, _, seated, dead, _)) = body
        {
            let seat = seated.map_or(Seat::None, |s| {
                let ours = cars.iter().position(|c| c.life.entity == s.car);
                match ours {
                    // The player may ride along with us.
                    Some(i) if me.car != Some(s.car) || cars[i].seen.guest => Seat::Own(i, s.seat),
                    _ if me.car == Some(s.car) => Seat::Guest,
                    _ => Seat::None,
                }
            });
            self.seen = Seen { at: flat(body.at), yaw: body.yaw, dead, seat, ..self.seen };
            // Whoever is in other hands takes no part any more, and only those hands move them.
            self.seen.down = self.life.lost || st.limbs.get(self.life.entity).is_ok_and(|l| *l.1 == Act::Limp);
        }
        (self.seen.there, self.seen.gone) = (self.life.there, self.life.gone);
        if self.life.there
            && let Some(weapon) = self.weapon.filter(|_| now - self.life.since > 0.3)
            && self.life.may_ask(now, 0.3)
        {
            // Once. What they hold afterwards is up to combat.
            self.weapon = None;
            st.arm.write(GiveWeapon { who: self.life.entity, weapon: weapon.into(), rounds: if self.gun { 60 } else { 1 } });
        }
    }

    fn limbs(&self, st: &mut Stage, walk: Walk, to: Act) {
        if let Ok((mut now, mut act)) = st.limbs.get_mut(self.life.entity) {
            *now = walk;
            calm(&mut act, to);
        }
    }
    fn stand(&self, st: &mut Stage, face: Vec2, act: Act) {
        let to = face - self.seen.at;
        let face = if to.length() > 0.1 { heading(to) } else { self.seen.yaw };
        self.limbs(st, Walk { face: Some(face), ..Walk::default() }, act);
    }
    fn guitar(&mut self, st: &mut Stage, plays: bool) {
        if plays != self.guitar {
            self.guitar = plays;
            let mut me = st.commands.entity(self.life.entity);
            if plays {
                me.try_insert(Pastime::Guitar);
            } else {
                me.try_remove::<Pastime>();
            }
        }
    }

    /// Does what it is told for this frame.
    pub fn act(&mut self, st: &mut Stage, ways: &Ways, me: &Me, others: &[(Entity, Vec2)], cars: &[Wagon]) {
        if !self.life.there || self.life.gone || self.seen.dead || self.seen.down {
            return;
        }
        self.guitar(st, matches!(self.does, Does::Stand { pose: Pose::Guitar, .. }));
        let now = st.now();
        // Where they want to sit, if anywhere.
        let seat = match self.does {
            Does::Ride => me.car.zip(me.hero.ride.and_then(|r| r.free)),
            Does::Sit { car, seat } => {
                cars.get(car).filter(|c| (!c.seen.hero || c.seen.guest) && !c.life.gone).map(|c| (c.life.entity, seat))
            }
            _ => None,
        };
        let sits = st.bodies.get(self.life.entity).ok().and_then(|b| b.3.copied());
        if let Some(sits) = sits {
            let stays = match self.does {
                Does::Ride => me.car == Some(sits.car),
                _ => seat.is_some_and(|s| s.0 == sits.car),
            };
            let slow = st.bodies.get(sits.car).is_ok_and(|b| flat(b.1.velocity).length() < 2.2);
            if !stays && slow && self.life.may_ask(now, 0.8) {
                st.get_out.write(GetOut { who: self.life.entity, dive: false });
            }
            return;
        }
        match self.does {
            Does::Ride | Does::Sit { .. } => match seat {
                Some((car, seat)) => self.board(st, ways, car, seat),
                None => self.stand(st, me.hero.at, Act::Move),
            },
            Does::Stand { face, pose } => {
                let act = match pose {
                    Pose::Plain | Pose::Guitar => Act::Move,
                    Pose::Talk => Act::Talk,
                    Pose::Phone => Act::CallPhone,
                    Pose::HandsUp => Act::HandsUp,
                    Pose::Cower => Act::Cower,
                };
                self.stand(st, face, act);
            }
            Does::Go { to, speed } => _ = self.go(st, ways, to, speed),
            Does::Follow { gap, speed, sway } => {
                let off = self.seen.at.distance(me.hero.at);
                if off < gap {
                    self.stand(st, me.hero.at, Act::Move);
                } else {
                    let speed = if off > gap + 6.0 { speed * 1.35 } else { speed };
                    self.go(st, ways, me.hero.at, speed);
                    if sway {
                        self.sway(st, now);
                    }
                }
            }
            Does::Flee { speed } => self.flee(st, me.hero.at, speed),
            Does::Fight { skill } => {
                let high = if me.hero.on_foot() { 1.2 } else { 0.8 };
                self.fight(st, ways, me.hero.at, me.height + high, skill, 0.25);
            }
            Does::Brawl { with } => {
                if let Some(&(_, at)) = others.get(with) {
                    let high = st.ground(at).y + 1.2;
                    self.fight(st, ways, at, high, 0.12, 0.6);
                }
            }
            Does::Leave => self.stroll(st, ways),
        }
    }

    /// To the car's door and in.
    fn board(&mut self, st: &mut Stage, ways: &Ways, car: Entity, seat: u8) {
        let Ok(at) = st.bodies.get(car).map(|b| flat(b.1.at)) else { return };
        let off = self.seen.at.distance(at);
        // From farther off core would put somebody into a seat right away.
        if off < 5.5 {
            if self.life.may_ask(st.now(), 0.7) {
                st.get_in.write(GetIn { who: self.life.entity, car, seat, force: false });
            }
            if off > 3.2 {
                self.go(st, ways, at, 1.8);
            } else {
                self.stand(st, at, Act::Move);
            }
        } else {
            self.go(st, ways, at, if off > 14.0 { 3.0 } else { 2.0 });
        }
    }

    /// Walks or runs there over pavements and crossings. True on arrival.
    fn go(&mut self, st: &mut Stage, ways: &Ways, to: Vec2, speed: f32) -> bool {
        let (at, now, dt) = (self.seen.at, st.now(), st.dt());
        if at.distance(to) < 0.7 {
            self.stand(st, to, Act::Move);
            return true;
        }
        // Straight there when it is near and free, else over the pavements; not thought about more often than needed.
        let moved = self.path_to.distance(to);
        if self.path.is_empty() || moved > 2.5 && now - self.planned > 0.7 {
            self.planned = now;
            self.path = if at.distance(to) < 26.0 && st.clear(at, to) { vec![to] } else { ways.walk(at, to) };
            self.path_to = to;
        }
        if self.path.len() == 1 {
            self.path[0] = to;
        }
        while self.path.len() > 1 && self.path[0].distance(at) < 0.9 {
            self.path.remove(0);
        }
        let mut way = (self.path[0] - at).normalize_or(forward(self.seen.yaw));
        let pace = st.bodies.get(self.life.entity).map_or(0.0, |b| flat(b.1.velocity).length());
        self.stood = if pace < speed * 0.25 { self.stood + dt } else { (self.stood - dt).max(0.0) };
        if self.stood > 0.8 {
            // Something stands in the way: round it, by the other side the next time.
            way = (way * 0.3 + left(way) * self.side).normalize();
            if self.stood > 2.2 {
                (self.stood, self.side) = (0.0, -self.side);
            }
        }
        self.limbs(st, Walk { way, speed, ..Walk::default() }, Act::Move);
        false
    }
    /// Not quite in a straight line.
    fn sway(&self, st: &mut Stage, now: f64) {
        if let Ok((mut walk, _)) = st.limbs.get_mut(self.life.entity) {
            let lean = (now * 1.9).sin() as f32 * 0.55;
            walk.way = (walk.way + left(walk.way) * lean).clamp_length_max(1.0);
            walk.speed *= 0.85 + 0.15 * (now * 1.1).cos() as f32;
        }
    }

    /// Runs from the player, along the way with the most free space.
    fn flee(&mut self, st: &mut Stage, from: Vec2, speed: f32) {
        let (at, now) = (self.seen.at, st.now());
        if now >= self.run.1 {
            let away = (at - from).normalize_or(forward(self.seen.yaw));
            let ahead = if self.run.0 == Vec2::ZERO { away } else { self.run.0 };
            let eye = st.ground(at) + Vec3::Y * 1.1;
            let score = |turned: f32| {
                let way = forward(heading(away) + turned);
                let free = st.town.solids.sweep(eye, Vec3::new(way.x, 0.0, way.y), 14.0, 0.35);
                let wet = st.ground(at + way * 5.0).y < -0.4 || st.ground(at + way * 10.0).y < -0.4;
                // Rather go on than turn about, and never into the water.
                free / 14.0 + 0.6 * turned.cos() + 0.35 * way.dot(ahead) - if wet { 5.0 } else { 0.0 }
            };
            let turns = (0..12).map(|n| n as f32 * std::f32::consts::TAU / 12.0);
            let best = turns.map(|t| (score(t), t)).max_by(|a, b| a.0.total_cmp(&b.0)).map_or(0.0, |b| b.1);
            self.run = (forward(heading(away) + best), now + 0.25);
        }
        self.limbs(st, Walk { way: self.run.0, speed, ..Walk::default() }, Act::Move);
    }

    fn fight(&mut self, st: &mut Stage, ways: &Ways, at: Vec2, high: f32, skill: f32, every: f64) {
        let (reach, off) = (if self.gun { 22.0 } else { 1.6 }, self.seen.at.distance(at));
        if off < reach && (reach < 3.0 || st.clear(self.seen.at, at)) {
            self.stand(st, at, Act::Move);
            if self.life.may_ask(st.now(), every) {
                st.attack.write(Attack { who: self.life.entity, target: Vec3::new(at.x, high, at.y), skill });
            }
        } else {
            self.go(st, ways, at, if off > reach + 2.0 { 3.9 } else { 2.4 });
        }
    }

    /// On along the street.
    fn stroll(&mut self, st: &mut Stage, ways: &Ways) {
        let at = self.seen.at;
        let near = self.path_to.distance(at) < 2.0;
        if self.path.is_empty() || near {
            let way = (at - self.hero).normalize_or(forward(self.seen.yaw));
            let way = if self.life.leaving.is_some() && !near { way } else { forward(self.seen.yaw) };
            self.path.clear();
            self.path_to = ways.stroll(at, way);
        }
        let to = self.path_to;
        if self.path.is_empty() {
            self.path.push(to);
        }
        self.go(st, ways, to, WALK);
    }

    /// The scene is over for them.
    pub fn dismiss(&mut self, now: f64) {
        self.life.leaving = Some(now);
        self.path.clear();
        self.path_to = Vec2::INFINITY;
    }
    /// On the way out. False when they are gone from our books.
    pub fn leave(&mut self, st: &mut Stage, ways: &Ways, me: &Me, others: &[(Entity, Vec2)], cars: &[Wagon]) -> bool {
        let now = st.now();
        self.sense(st, me, cars);
        if self.life.gone {
            st.commands.entity(self.life.entity).try_despawn();
        }
        if self.life.gone || self.life.lost {
            return self.life.held && !self.life.gone;
        }
        let since = now - self.life.leaving.unwrap_or(now);
        let in_ours = matches!(self.seen.seat, Seat::Own(..));
        let off = self.seen.at.distance(me.hero.at);
        // Hidden from this player is not hidden from a friend who stands there.
        let watched = Turf::friend_within(st.turf.as_deref(), self.seen.at, WATCHED);
        let alone = self.seen.seat == Seat::None && self.life.there && off > 18.0 && !watched;
        if alone && self.life.looks(now) && st.hidden(self.seen.at, 1.8) {
            st.commands.entity(self.life.entity).try_despawn();
            return false;
        }
        // The dead stay in their seat, and nobody clears away a car with somebody in it.
        if self.seen.dead && self.seen.seat == Seat::Guest {
            if me.hero.speed < 2.2 && self.life.may_ask(now, 0.8) {
                st.get_out.write(GetOut { who: self.life.entity, dive: false });
            }
            return true;
        }
        // The one who ran slows down; the one who has a car goes to it.
        let runs = matches!(self.does, Does::Flee { .. }) && since < 14.0;
        if !runs && !self.stays {
            let home = self.home.and_then(|(car, seat)| {
                let i = cars.iter().position(|c| c.life.entity == car)?;
                let c = &cars[i];
                let free = in_ours || st.wheels.get(car).is_ok_and(|w| w.0.seats[usize::from(seat)].is_none());
                let ready = free && !c.seen.hero && !c.life.gone && !c.life.lost && c.seen.shape > 0.2;
                (ready && c.seen.at.distance(self.seen.at) < 45.0).then_some(Does::Sit { car: i, seat })
            });
            let next = home.unwrap_or(Does::Leave);
            if std::mem::discriminant(&next) != std::mem::discriminant(&self.does) {
                self.path.clear();
            }
            self.does = next;
        }
        self.act(st, ways, me, others, cars);
        true
    }
}

impl Wagon {
    pub fn new(entity: Entity, half: f32, afloat: bool, at: Vec2, yaw: f32, now: f64) -> Wagon {
        let seen = CarSeen { at, yaw, shape: 1.0, ..CarSeen::default() };
        Wagon { life: Life::new(entity, now), seen, half, afloat, driver: Driver::default(), line: 0, driven: false }
    }

    pub fn sense(&mut self, st: &Stage, me: &Me) {
        let body = st.bodies.get(self.life.entity).ok();
        if self.life.check(body.is_some(), body.and_then(|b| b.5), st.now())
            && let Some((_, body, ..)) = body
        {
            let speed = flat(body.velocity).dot(forward(body.yaw));
            let (seats, shape) = st.wheels.get(self.life.entity).map_or(([None; 4], 1.0), |w| (w.0.seats, w.0.shape));
            self.driven = seats[0].is_some_and(|d| d != me.id && st.bodies.get(d).is_ok_and(|b| !b.4));
            let hero = seats.contains(&Some(me.id));
            self.seen = CarSeen { at: flat(body.at), yaw: body.yaw, speed, shape, hero, guest: hero && self.driven, ..self.seen };
        }
        (self.seen.there, self.seen.gone, self.seen.left) = (self.life.there, self.life.gone, self.driver.left());
    }
    fn stance(&self) -> Stance {
        Stance { at: self.seen.at, yaw: self.seen.yaw, speed: self.seen.speed }
    }

    fn feet(&self, st: &mut Stage, feet: Feet) {
        if let Ok((_, mut pedals)) = st.wheels.get_mut(self.life.entity) {
            *pedals = Pedals { drive: feet.drive, steer: feet.steer, handbrake: feet.handbrake };
        }
    }
    fn lamps(&self, st: &mut Stage, horn: bool, blinker: i8, lights: bool) {
        if let Ok((mut v, _)) = st.wheels.get_mut(self.life.entity)
            && (v.horn, v.blinker, v.lights) != (horn, blinker, lights)
        {
            (v.horn, v.blinker, v.lights) = (horn, blinker, lights);
        }
    }

    /// A new road from the scene.
    pub fn take(&mut self, line: &[Vec2], count: u32) {
        if self.line != count {
            (self.line, self.driver) = (count, Driver::new(line.to_vec()));
        }
    }
    pub fn act(&mut self, st: &mut Stage, ways: &Ways, drives: Drives) {
        if !self.life.there
            || self.life.gone
            || self.life.lost
            || self.seen.hero && !self.seen.guest
            || self.afloat
            || self.seen.shape <= 0.0
        {
            return;
        }
        let now = st.now();
        let night = st.clock.hour < 6.5 || st.clock.hour > 19.0;
        let howls = drives == Drives::Howl && (now * 1.7).fract() < 0.5;
        let blinker = if matches!(drives, Drives::Hazard | Drives::Howl) { 2 } else { 0 };
        self.lamps(st, howls, blinker, self.driven && night);
        match drives {
            Drives::Pushed => self.feet(st, pushed(self.stance())),
            Drives::Line { pace, stop } if self.driven => self.follow(st, ways, pace, stop),
            // Nobody holds it, or somebody holds it still.
            _ => self.feet(st, halt(self.stance())),
        }
    }
    fn follow(&mut self, st: &mut Stage, ways: &Ways, pace: f32, stop: bool) {
        if self.driver.is_stuck()
            && let Some(&end) = self.driver.line.last()
            && let (Some(from), Some(to)) = (ways.lane(self.seen.at, Some(self.seen.yaw)), ways.lane(end, None))
        {
            self.driver = Driver::new(ways.road(from, to).unwrap_or_else(|| vec![self.seen.at, end]));
        }
        let gap = st.gap(self.life.entity, self.stance());
        let feet = self.driver.step(self.stance(), pace, gap, stop, st.dt());
        self.feet(st, feet);
    }

    pub fn dismiss(&mut self, now: f64) {
        self.life.leaving = Some(now);
    }
    /// On the way out. `waits` while somebody still comes to it.
    pub fn leave(&mut self, st: &mut Stage, ways: &Ways, me: &Me, waits: bool, dice: &mut Dice) -> Fate {
        let now = st.now();
        self.sense(st, me);
        if self.life.gone {
            st.commands.entity(self.life.entity).try_despawn();
            return Fate::Lost;
        }
        if self.seen.guest && !self.life.lost {
            // Stops, and lets the player out in their own time.
            self.act(st, ways, Drives::Rest);
            return Fate::Here;
        }
        if self.seen.hero || self.life.lost {
            // Nobody else puts out our warning lights, or the horn of an alarm.
            if let Ok((mut v, _)) = st.wheels.get_mut(self.life.entity)
                && (v.horn || v.blinker != 0)
            {
                (v.horn, v.blinker) = (false, 0);
            }
            // The player's now: core keeps what is used and takes away what nobody sees.
            if !self.life.lost {
                st.release.write(Release { entity: self.life.entity, to: "core" });
            }
            return Fate::Lost;
        }
        if !self.life.there {
            return Fate::Here;
        }
        let since = now - self.life.leaving.unwrap_or(now);
        let far = if self.driven { 38.0 } else { 55.0 };
        let off = self.seen.at.distance(me.hero.at);
        // Core has a hand in it while somebody opens a door, so not at once.
        let watched = Turf::friend_within(st.turf.as_deref(), self.seen.at, WATCHED);
        if off > far && !watched && since > 1.0 && self.life.looks(now) && st.car_hidden(self.seen.at, self.seen.yaw, self.half) {
            return Fate::Done;
        }
        let goes = self.driven && (!waits || since > WAIT);
        if goes && self.driver.left() < 12.0 && self.life.may_ask(now, 1.0) {
            match ways.away(self.seen.at, self.seen.yaw, (220.0, 900.0), dice) {
                Some(line) => self.driver = Driver::new(line),
                None => self.driver = Driver::default(),
            }
        }
        self.act(st, ways, if goes { Drives::Line { pace: PACE, stop: true } } else { Drives::Rest });
        Fate::Here
    }
}
