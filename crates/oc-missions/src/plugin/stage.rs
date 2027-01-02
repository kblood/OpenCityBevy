//! What this crate sees of the game and can do to it.

use super::{MISSIONS, flat};
use crate::{
    drive::{Block, Driver, Pose},
    map::{Map, Standing, forward},
    mission::{Mission, Place},
    run::{line_seconds, parts},
    sea,
    wants::{
        AirUnit, Along, AppOpened, Armed, BackToPhone, Caught, DepotRules, Douse, FareDone, FetchCar, Film, Hideouts, Ignite, Kept, Laden,
        MapMark, Memory, Noticed, Occupied, OwnCars, PhoneApps, PlaceThing, RadioNews, Reserve, Ring, Rings, SetAlarm, SetTruce, SetWanted,
        Step, StopLines, StoryEnd, Unarmed, Unreserve,
    },
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;

type Bodies =
    (Entity, &'static Body, Option<&'static Person>, Option<&'static Seated>, Has<Dead>, Option<&'static Owner>, Option<&'static Health>);

#[derive(SystemParam)]
pub struct Stage<'w, 's> {
    pub commands: Commands<'w, 's>,
    pub clock: Res<'w, Clock>,
    pub town: Res<'w, Town>,
    pub view: Res<'w, View>,
    pub wanted: Res<'w, Wanted>,
    pub wallet: Res<'w, Wallet>,
    pub held: Res<'w, Held>,
    pub pressed: ResMut<'w, Pressed>,
    pub menu: ResMut<'w, Menu>,
    pub prompt: ResMut<'w, Prompt>,
    pub blips: ResMut<'w, Blips>,
    pub goal: ResMut<'w, Goal>,
    pub rings: ResMut<'w, Rings>,
    pub saves: Res<'w, SaveParts>,
    pub noticed: ResMut<'w, Noticed>,
    pub air: ResMut<'w, AirUnit>,
    pub unarmed: ResMut<'w, Unarmed>,
    pub depot: ResMut<'w, DepotRules>,
    pub end: ResMut<'w, StoryEnd>,
    pub step: ResMut<'w, Step>,
    pub hideouts: Res<'w, Hideouts>,
    pub map_mark: Res<'w, MapMark>,
    pub apps: Res<'w, PhoneApps>,
    pub occupied: Res<'w, Occupied>,
    pub lines: Res<'w, StopLines>,
    /// Only with friends in the city.
    pub aloud: Option<ResMut<'w, Aloud>>,
    pub caught: Res<'w, Caught>,
    pub filming: Option<Res<'w, Filming>>,
    pub kept: Res<'w, Kept>,
    pub own_cars: Res<'w, OwnCars>,
    pub laden: Res<'w, Laden>,
    pub armed: Res<'w, Armed>,
    pub along: Res<'w, Along>,
    /// Only with friends in the city.
    pub turf: Option<Res<'w, Turf>>,

    pub bodies: Query<'w, 's, Bodies>,
    pub vehicles: Query<'w, 's, &'static mut Vehicle>,
    pub off_road: Query<'w, 's, &'static OffRoad>,
    pub motions: Query<'w, 's, &'static Motion>,
    pub limbs: Query<'w, 's, (&'static mut Walk, &'static mut Act)>,
    pub pedals: Query<'w, 's, &'static mut Pedals>,
    pub player: Query<'w, 's, Entity, With<Player>>,

    pub make_person: MessageWriter<'w, MakePerson>,
    pub make_car: MessageWriter<'w, MakeCar>,
    pub release: MessageWriter<'w, Release>,
    pub get_in: MessageWriter<'w, GetIn>,
    pub get_out: MessageWriter<'w, GetOut>,
    pub teleport: MessageWriter<'w, Teleport>,
    pub pay: MessageWriter<'w, Pay>,
    pub arm: MessageWriter<'w, GiveWeapon>,
    pub attack: MessageWriter<'w, Attack>,
    pub notice: MessageWriter<'w, Notice>,
    pub say: MessageWriter<'w, Say>,
    pub sound: MessageWriter<'w, PlaySound>,
    pub effect: MessageWriter<'w, Effect>,
    pub crime: MessageWriter<'w, Crime>,
    pub save: MessageWriter<'w, SaveRequest>,
    pub opened: MessageWriter<'w, AppOpened>,
    pub back: MessageReader<'w, 's, BackToPhone>,
    pub started: MessageWriter<'w, MissionStarted>,
    pub ended: MessageWriter<'w, MissionEnded>,
    pub heat: MessageWriter<'w, SetWanted>,
    pub ignite: MessageWriter<'w, Ignite>,
    pub douse: MessageWriter<'w, Douse>,
    pub news: MessageWriter<'w, RadioNews>,
    pub reserve: MessageWriter<'w, Reserve>,
    pub unreserve: MessageWriter<'w, Unreserve>,
    pub films: MessageWriter<'w, Film>,
    pub place: MessageWriter<'w, PlaceThing>,
    pub set_alarm: MessageWriter<'w, SetAlarm>,
    pub set_truce: MessageWriter<'w, SetTruce>,
    pub memory: MessageWriter<'w, Memory>,
    pub fetch: MessageWriter<'w, FetchCar>,
    pub fare: MessageWriter<'w, FareDone>,
}

/// The player in this frame.
#[derive(Clone, Copy, Debug)]
pub struct Hero {
    pub id: Entity,
    /// Of the player, or of the car they are in.
    pub pose: Pose,
    pub car: Option<Entity>,
    /// At the wheel of `car`.
    pub drives: bool,
    pub dead: bool,
    pub health: f32,
    /// The arrest is complete, before the trip to the station.
    pub cuffed: bool,
    /// In the hands of the police, or with their own up. See [`Caught`].
    pub caught: bool,
}
impl Hero {
    pub fn at(&self) -> Vec2 {
        self.pose.at
    }
    pub fn off(&self, p: Vec2) -> f32 {
        self.pose.at.distance(p)
    }
    /// The car they drive.
    pub fn wheel(&self) -> Option<Entity> {
        self.car.filter(|_| self.drives)
    }
}

pub const GOAL: u32 = 0xf2_c1_4e;
pub const START: u32 = 0x5e_b8_ff;

/// Who the cars belong to that stand parked all over the city.
pub const PARKED: &str = "economy";

impl Stage<'_, '_> {
    pub fn now(&self) -> f64 {
        self.clock.seconds
    }
    pub fn dt(&self) -> f32 {
        self.clock.dt
    }

    pub fn hero(&self) -> Option<Hero> {
        let id = self.player.single().ok()?;
        let (_, body, _, seated, dead, _, health) = self.bodies.get(id).ok()?;
        let car = seated.filter(|s| self.bodies.contains(s.car));
        let pose =
            car.and_then(|s| self.pose(s.car)).unwrap_or(Pose { at: flat(body.at), yaw: body.yaw, speed: flat(body.velocity).length() });
        // A horse is ridden, not driven: no fares, no street races.
        let drives = car.is_some_and(|s| s.seat == 0 && !matches!(self.off_road.get(s.car), Ok(OffRoad::Horse)));
        let cuffed = self.limbs.get(id).is_ok_and(|(_, act)| *act == Act::Cuffed);
        Some(Hero {
            id,
            pose,
            car: car.map(|s| s.car),
            drives,
            dead,
            health: health.map_or(100.0, |h| h.now),
            cuffed,
            caught: self.caught.0,
        })
    }

    pub fn pose(&self, e: Entity) -> Option<Pose> {
        let body = self.bodies.get(e).ok()?.1;
        Some(Pose { at: flat(body.at), yaw: body.yaw, speed: flat(body.velocity).dot(forward(body.yaw)) })
    }
    pub fn at(&self, e: Entity) -> Option<Vec2> {
        self.bodies.get(e).ok().map(|b| flat(b.1.at))
    }
    pub fn height(&self, e: Entity) -> f32 {
        self.bodies.get(e).map_or(0.0, |b| b.1.at.y)
    }
    pub fn is_dead(&self, e: Entity) -> bool {
        self.bodies.get(e).is_ok_and(|b| b.4)
    }
    pub fn is_hurt(&self, e: Entity) -> bool {
        self.bodies.get(e).is_ok_and(|b| b.6.is_some_and(|h| h.now < h.full))
    }
    pub fn seat(&self, e: Entity) -> Option<Seated> {
        self.bodies.get(e).ok()?.3.copied()
    }
    /// 0 when it is wrecked or gone.
    pub fn shape(&self, car: Entity) -> f32 {
        self.vehicles.get(car).map_or(0.0, |v| v.shape)
    }

    /// The street, or the water where it is lower.
    pub fn ground(&self, p: Vec2) -> Vec3 {
        let street = self.town.solids.ground(p, 1.2, 0.0);
        let water = sea::still(p).unwrap_or(if street < 0.0 { sea::SEA } else { 0.0 });
        // Beaches, boards and docks lie lower than the street and higher than the water; 0 may also be a town that knows of no sea.
        let dry = street > 0.0 || street < 0.0 && street > water;
        Vec3::new(p.x, if dry { street } else { water }, p.y)
    }

    /// How high the floor of a named place in a hideout is.
    pub fn floor(&self, place: &Place) -> Option<f32> {
        let Place::Named(name) = place else { return None };
        let id = name.strip_prefix("hideout/")?;
        self.hideouts.0.iter().find(|(h, _)| h == id).map(|(_, at)| at.y)
    }

    /// The nearest boat or aircraft of this model that nobody else is in.
    pub fn free_craft(&self, model: &str, at: Vec2) -> Option<Entity> {
        let me = self.player.single().ok();
        let free =
            |v: &Vehicle| v.model == model && v.keeper != Keeper::Story && v.shape > 0.5 && v.seats.iter().all(|s| s.is_none() || *s == me);
        let all = self.vehicles_at().filter(|(e, _)| self.vehicles.get(*e).is_ok_and(free));
        all.min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at))).map(|(e, _)| e)
    }

    /// Whether the camera can see something of about a person's height there.
    pub fn sees(&self, p: Vec2) -> bool {
        let to = Vec3::new(p.x, 1.2, p.y) - self.view.eye;
        let off = to.length();
        if off < 6.0 {
            return true;
        }
        let way = to / off;
        off < 220.0 && way.dot(self.view.forward) > 0.45 && self.town.solids.sweep(self.view.eye, way, off, 0.1) > off - 2.0
    }
    /// Nothing solid between two people.
    pub fn clear(&self, from: Vec2, to: Vec2) -> bool {
        let (a, b) = (self.ground(from) + Vec3::Y * 1.5, self.ground(to) + Vec3::Y * 1.2);
        let off = a.distance(b);
        off < 0.5 || self.town.solids.sweep(a, (b - a) / off, off, 0.1) > off - 0.4
    }

    /// The same for whoever walks there: the doors on the way open for them.
    pub fn leads(&self, from: Vec2, to: Vec2) -> bool {
        let (a, b) = (self.ground(from) + Vec3::Y * 1.5, self.ground(to) + Vec3::Y * 1.2);
        let off = a.distance(b);
        off < 0.5 || self.town.solids.passes(a, (b - a) / off, off, 0.1) > off - 0.4
    }

    /// Nor anything low to walk against, such as a counter or a crate.
    pub fn no_step(&self, from: Vec2, to: Vec2) -> bool {
        let (a, b) = (self.ground(from) + Vec3::Y * 0.6, self.ground(to) + Vec3::Y * 0.6);
        let off = a.distance(b);
        off < 0.5 || self.town.solids.passes(a, (b - a) / off, off, 0.3) > off - 0.4
    }

    /// Free metres in front of a car: other cars, and people on their feet. In a bend the nose points at the cars that wait beside
    /// the way: those do not count.
    pub fn gap(&self, me: Entity, pose: Pose, driver: &Driver) -> (f32, Option<Block>) {
        let passes = driver.passes();
        let way = forward(pose.yaw);
        let mine = self.bodies.get(me).map_or(2.2, |b| b.1.half.z);
        let mut best = (99.0f32, None);
        for (e, body, person, seated, dead, ..) in &self.bodies {
            if e == me || seated.is_some() || (dead && person.is_some()) {
                continue;
            }
            let at = flat(body.at);
            if passes.is_some_and(|p| p.distance(at) < 1.0) {
                continue;
            }
            let to = at - pose.at;
            let along = to.dot(way);
            let reach = if person.is_some() { 0.4 } else { body.half.z.min(1.8) };
            if (0.0..45.0).contains(&along) && (to - way * along).length() < 1.1 + body.half.x {
                let free = along - mine - reach;
                let clear = |(off, way): (f32, Vec2)| {
                    let across = forward(body.yaw).perp_dot(way).abs();
                    let wide = if person.is_some() { body.half.x } else { body.half.x + (body.half.z - body.half.x) * across };
                    off > 1.5 + wide
                };
                if free < best.0 && !(free > 1.0 && passes.is_none() && driver.beside(at).is_some_and(clear)) {
                    let manned = |v: &Vehicle| v.seats[0].is_some_and(|d| !self.is_dead(d));
                    let block = self.vehicles.get(e).ok().map(|v| Block { at, half: body.half.x, manned: manned(v) });
                    best = (free, block);
                }
            }
        }
        best
    }

    /// Whether a car stands at the kerb where another is to pull in and stop, on the way in or at the place itself.
    pub fn row_taken(&self, me: Entity, at: Vec2, way: Vec2) -> bool {
        self.vehicles_at().any(|(e, p)| e != me && (-13.0..6.5).contains(&(p - at).dot(way)) && (p - at).perp_dot(way).abs() < 1.5)
    }
    /// A car stands within `metres` of this place.
    pub fn car_near(&self, p: Vec2, metres: f32) -> bool {
        self.vehicles_at().any(|(_, at)| at.distance(p) < metres)
    }
    /// One of the city's parked cars, which nobody has touched.
    pub fn parked(&self, car: Entity) -> bool {
        let untouched = |v: &Vehicle| v.keeper == Keeper::Civilian && v.seats.iter().all(Option::is_none);
        self.bodies.get(car).is_ok_and(|b| b.5.is_some_and(|o| o.0 == PARKED))
            && self.motions.get(car).is_ok_and(|m| *m == Motion::Still)
            && self.vehicles.get(car).is_ok_and(untouched)
    }
    /// Somebody sits in it who does not belong to us.
    pub fn somebody_in(&self, car: Entity) -> bool {
        let other = |who: &Entity| self.bodies.get(*who).is_ok_and(|b| b.5.is_none_or(|o| o.0 != MISSIONS));
        self.vehicles.get(car).is_ok_and(|v| v.seats.iter().flatten().any(other))
    }
    /// Whether the player could see a parked car vanish. Far off nobody notices.
    pub fn sees_car(&self, car: Entity) -> bool {
        let Ok((_, body, ..)) = self.bodies.get(car) else { return false };
        let (at, end) = (flat(body.at), forward(body.yaw) * body.half.z);
        self.view.eye.distance(body.at) < 110.0 && [at, at + end, at - end].into_iter().any(|p| self.sees(p))
    }
    /// Where a new car can stand at the kerb, and which parked cars have to go first. See [`Map::room`].
    pub fn room(&self, map: &Map, p: Vec2, yaw: f32) -> (Vec2, Vec<Entity>) {
        let near = self.bodies.iter().filter(|b| b.2.is_none() && self.vehicles.contains(b.0) && flat(b.1.at).distance(p) < 80.0);
        let (ids, cars): (Vec<Entity>, Vec<Standing>) = near
            .map(|(e, body, ..)| {
                let half = Vec2::new(body.half.x, body.half.z);
                (e, Standing { at: flat(body.at), way: forward(body.yaw), half, parked: self.parked(e) })
            })
            .unzip();
        let (place, gone) = map.room(&self.town.solids, p, forward(yaw), &cars);
        (place, gone.into_iter().map(|i| ids[i]).collect())
    }
    pub fn vehicles_at(&self) -> impl Iterator<Item = (Entity, Vec2)> {
        self.bodies.iter().filter(|b| b.2.is_none() && self.vehicles.contains(b.0)).map(|b| (b.0, flat(b.1.at)))
    }

    pub fn blip(&mut self, key: impl std::fmt::Display, at: Vec2, icon: BlipIcon, far: bool) {
        self.blips.0.insert(format!("{MISSIONS}/{key}"), Blip { at: Vec3::new(at.x, 0.0, at.y), icon, far });
    }
    pub fn ring(&mut self, at: Vec2, radius: f32, colour: u32) {
        self.ring_at(self.ground(at), radius, colour);
    }
    pub fn ring_at(&mut self, at: Vec3, radius: f32, colour: u32) {
        self.rings.0.push(Ring { at, radius, colour });
    }
    /// A goal on the map and on the ground.
    pub fn mark(&mut self, at: Vec2, radius: f32) {
        self.blip("goal", at, BlipIcon::Goal, true);
        self.ring(at, radius, GOAL);
    }

    /// The sequence that a mission has for this moment, if it has one.
    pub fn film(&mut self, mission: &Mission, moment: &str) {
        if let Some(id) = mission.films.get(moment) {
            self.films.write(Film(id.clone()));
        }
    }

    pub fn tell(&mut self, text: impl Into<String>, big: bool) {
        let text = text.into();
        if let Some(aloud) = &mut self.aloud {
            aloud.0.push((text.clone(), big));
        }
        self.notice.write(Notice { text, big, answer: false });
    }
    /// What came of something the player just did.
    pub fn answer(&mut self, text: impl Into<String>, big: bool) {
        self.notice.write(Notice { text: text.into(), big, answer: true });
    }
    pub fn speak(&mut self, who: &str, text: &str) {
        // As one line, so that nothing comes between its parts. The HUD splits it again.
        let seconds = parts(text).iter().map(|p| line_seconds(p)).sum();
        self.say.write(Say { who: who.into(), text: text.into(), seconds, kind: Spoken::Mission });
    }
    pub fn play(&mut self, name: &str) {
        self.sound.write(PlaySound { name: name.into(), at: None, volume: 0.7, pitch: 1.0 });
    }
    pub fn play_at(&mut self, name: &str, at: Vec2) {
        let at = self.ground(at) + Vec3::Y;
        self.sound.write(PlaySound { name: name.into(), at: Some(at), volume: 1.0, pitch: 1.0 });
    }
    pub fn give(&mut self, amount: i64, why: impl Into<String>) {
        self.pay.write(Pay { amount, why: why.into() });
        if amount > 0 {
            self.play("cash");
        }
    }

    /// The player pressed this in the street, not in a menu.
    pub fn pressed(&self, action: Action) -> bool {
        self.pressed.focus == Focus::Game && self.pressed.now(action)
    }
    /// Offers something under the use key; true when the player takes it. It is taken only when this is what they have read.
    pub fn offer(&mut self, rank: u8, text: &str) -> bool {
        if self.pressed.focus != Focus::Game {
            return false;
        }
        let line = format!("E  {}", text.to_uppercase());
        self.prompt.offer(rank, line.as_str());
        self.pressed.takes(Action::Interact, &self.prompt, &line)
    }
}
