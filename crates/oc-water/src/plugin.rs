//! Joins the water to the game. In `Phase::Think` the sea, traffic, prompts; in `Phase::Move` (the set [`Water::Moves`]) who gets in
//! and out, boats, swimmers; in `Phase::React` damage, saves and gauges; in `Phase::Show` ([`Water::Drawn`]) the drawing.
//!
//! A boat is a contract `Vehicle` with [`Craft`] instead of core's car: seats, pedals, paint, keeper and requests are the same.

use crate::{
    aboard,
    berths::{self, BERTHS, ROUTES, Whose},
    boat::{self, Boat, Drive, Helm, Landing, Model, Rider, Solid},
    deep::{self, Dive},
    gear::{self, Gear},
    pilot::pilot,
    swim::{self, Hull, Swimmer, Way, Wish},
    wants::*,
    water::{self, Sea, WayOut, bottom, flat, hold, is_basin, still},
};
use bevy::{ecs::query::QueryData, pbr::PbrPlugin, prelude::*};
use oc_contract::*;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, f32::consts::PI, path::PathBuf, sync::Arc};

mod below;
mod cleft;
mod dive;
mod draw;
mod names;
#[cfg(test)]
mod tests;

/// Owner of all boats and of the people who sail them.
pub const OWNER: &str = "water";
/// Cars use 20.
const RANK: u8 = 22;
/// The longest hints, for checking the smallest picture. This one stands for a boat with a long name.
pub const RIDE_HINT: &str = "F  BOARD WWWWWWWWWW · E  NAME";
const OFF_HINT: &str = "F  GET OFF";
pub const SHEET_HINT: &str = "F  GET OFF · UP AND DOWN: SAIL";
/// On the deck of a boat that is big enough to walk about on.
pub const HELM_HINT: &str = "F  TAKE THE HELM";
pub const DECK_HINT: &str = "F  TAKE THE HELM · E  GO ASHORE";
pub const SIDE_HINT: &str = "F  TAKE THE HELM · E  JUMP IN";
/// Any of these on the player's own boat, where a locker is too.
pub fn on_own_deck(line: &str) -> String {
    format!("{} · {{reload}}  LOCKER", line.replace("TAKE THE HELM", "HELM").replace("GO ASHORE", "ASHORE"))
}
/// Before it is really short of air, a find (24, 25) or a shark (23) may be read first.
const AIR_HINT: &str = "SPACE  COME UP FOR AIR";
const GASPS: u8 = 35;

#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Water {
    /// In `Phase::Move`: boats, swimmers and [`Footing`] are done after it.
    Moves,
    /// In `Phase::Show`: after core has written [`Shine`].
    Drawn,
    /// In `PostUpdate`: after core has written [`Shades`].
    Shaded,
}

pub struct WaterPlugin {
    /// The game's `assets` folder; the boats are in its `boats`.
    pub assets: PathBuf,
}
impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Yard::read(&self.assets.join("boats")))
            .init_resource::<Sea>()
            .init_resource::<SeaSwell>()
            .init_resource::<Bay>()
            .init_resource::<names::Editor>()
            .init_resource::<Writing>()
            .init_resource::<Footing>()
            .init_resource::<Gauges>()
            .init_resource::<Shine>()
            .init_resource::<Shades>()
            .init_resource::<Murk>()
            .init_resource::<OwnHelm>()
            .init_resource::<Rings>()
            .init_resource::<Dive>()
            .init_resource::<Lungs>()
            .init_resource::<below::Air>()
            .init_resource::<below::Beasts>()
            .init_resource::<cleft::Doors>()
            .init_resource::<cleft::Sounds>()
            .configure_sets(Update, (Water::Moves.in_set(Phase::Move), Water::Drawn.in_set(Phase::Show)))
            .add_message::<AskLocker>()
            .add_systems(
                Update,
                (
                    set_sea,
                    (keep_boats, crew, traffic, names::edit, prompts, cleft::doors, cleft::bottles, dive::hands, dive::gear)
                        .chain()
                        .run_if(resource_exists::<Town>),
                )
                    .chain()
                    .in_set(Phase::Think),
            )
            .add_systems(
                Update,
                (
                    (answer_make, answer_teleport, answer_get_in, answer_get_out, tidy_seats).chain(),
                    (move_boats, set_footing, fall_in, swim, haul, step_over, drift, seat_riders, afloat).chain(),
                )
                    .chain()
                    .in_set(Water::Moves)
                    .run_if(resource_exists::<Town>),
            )
            .add_systems(
                Update,
                (below::breathe, below::prowl, cleft::groans).after(dive::hands).in_set(Phase::Think).run_if(resource_exists::<Town>),
            )
            .add_systems(
                Update,
                (damage, (save, restore).chain(), (dive::save, dive::restore).chain(), (cleft::sound_out, gauges).chain(), blip, drones)
                    .in_set(Phase::React),
            )
            // Not in a phase: photo mode moves the camera while the world stands still.
            .add_systems(Update, murk.after(Phase::React).before(Phase::Show).run_if(resource_exists::<Town>));
        if app.is_plugin_added::<PbrPlugin>() {
            app.add_plugins(draw::DrawPlugin);
        }
    }
}

/// One kind of boat.
pub struct Kind {
    pub model: Model,
    /// The skin's PNG file.
    pub skin: Vec<u8>,
    solids: Arc<[Solid]>,
}
/// The kinds of boats whose files were there.
#[derive(Resource, Clone)]
pub struct Yard(pub Arc<Vec<Kind>>);
impl Yard {
    pub fn read(folder: &std::path::Path) -> Yard {
        let one = |id: &str| -> Result<Kind, String> {
            let file = |end: &str| {
                let path = folder.join(format!("{id}.{end}"));
                oc_platform::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
            };
            let text = String::from_utf8(file("json")?).map_err(|e| format!("{id}: {e}"))?;
            let model = Model::read(&text)?;
            let solids = model.solids.clone().into();
            Ok(Kind { model, skin: file("png")?, solids })
        };
        let kinds = berths::BOATS.iter().filter_map(|id| one(id).map_err(|e| warn!("no boat {e}")).ok());
        Yard(Arc::new(kinds.collect()))
    }
    fn find(&self, id: &str) -> Option<usize> {
        self.0.iter().position(|k| k.model.id == id)
    }
}

/// On every boat: how it moves. `Body` and `Vehicle` are copies for the others.
#[derive(Component, Clone, Debug)]
pub struct Craft {
    pub boat: Boat,
    /// Registry name, including any change by its owner.
    pub name: String,
    pub kind: usize,
    /// The berth it still belongs to.
    home: Option<usize>,
    /// Which round it sails, the next point, and who sails it.
    course: Option<(usize, usize, Entity)>,
    /// Seconds since it went down.
    down: f32,
    /// The player's own, also while a mission has it.
    yours: bool,
}
impl Craft {
    /// A boat of a sequence, which is nobody's: whoever moves it writes `boat`, and `Body` with it.
    pub fn staged(yard: &Yard, model: &str, paint: u32, at: Vec3) -> Option<impl Bundle + use<>> {
        let kind = yard.0.iter().position(|s| s.model.id == model)?;
        let m = &yard.0[kind].model;
        let boat = Boat { at, shape: 1.0, sheet: 0.8, ..default() };
        let vehicle = Vehicle { model: m.id.clone(), paint, keeper: Keeper::Story, shape: boat.shape, ..default() };
        let body = Body { at, half: m.half(), ..default() };
        let name = names::launch(model, flat(at), paint);
        Some((
            vehicle,
            body,
            Pedals::default(),
            OffRoad::Boat,
            Craft { boat, name, kind, home: None, course: None, down: 0.0, yours: false },
        ))
    }
}

/// When a boat was made that somebody asked for.
#[derive(Component)]
struct Made(f64);

/// On somebody in the water who was told to get into a boat that is still too far off: they swim to it.
#[derive(Component)]
struct Boards {
    car: Entity,
    until: f64,
}

/// Where somebody goes who comes aboard, walks over the deck or leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Goal {
    Seat(usize),
    /// To stand and walk about.
    Deck,
    /// Dry land, which lies still in the world.
    Ashore(Vec3),
}
impl Goal {
    fn seat(self) -> Option<usize> {
        if let Goal::Seat(seat) = self { Some(seat) } else { None }
    }
}

/// On somebody who climbs out of the water into a boat, until they sit or stand there.
#[derive(Component)]
struct Hauls {
    car: Entity,
    goal: Goal,
    /// Which of the model's places to board, and where the feet were when they took hold of it, in the boat's frame.
    over: Vec3,
    from: Vec3,
    t: f32,
    /// Somebody sits there, who has to go when they arrive.
    takes: bool,
}
/// Taking hold of the edge, and then up over it, in seconds.
const GRABS: f32 = 0.5;
const HAULS: f32 = 1.2;
/// So fast they swim along the side to that place, in m/s.
const ALONG: f32 = 1.8;

/// On somebody who steps from a quay, a beach or another boat into this one, or out of it onto dry land, until they are there.
#[derive(Component)]
struct Steps {
    car: Entity,
    goal: Goal,
    /// Feet, in the boat's frame. Ashore the last step goes on from there to the goal.
    way: Vec<Vec3>,
    /// Which of these is the edge, where a foot is lifted over.
    edge: Option<usize>,
    /// And which way they look at the end.
    yaw: f32,
    t: f32,
    seconds: f32,
    /// Somebody sits there, who has to go when they arrive.
    takes: bool,
}
/// So fast, in m/s, and never quicker than so many seconds.
const STEPS: f32 = 1.7;
const STEP: f32 = 0.7;
/// So fast the feet come up on something, in m/s.
const RISES: f32 = 2.5;
/// Hips over the feet of somebody who stands.
const HIPS: f32 = 0.93;

#[derive(Resource)]
struct Bay {
    owed: f32,
    berths: [Option<Entity>; BERTHS.len()],
    routes: [Option<Entity>; ROUTES.len()],
    wait: f32,
    open: bool,
}
impl Default for Bay {
    fn default() -> Bay {
        Bay { owed: 0.0, berths: [None; BERTHS.len()], routes: [None; ROUTES.len()], wait: 0.0, open: false }
    }
}

/// Rings on the water, for the drawing: the newest [`crate::mesh::RINGS`].
#[derive(Resource, Default)]
struct Rings(Vec<crate::mesh::Ring>);
impl Rings {
    fn add(&mut self, at: Vec3, size: f32, now: f64) {
        if self.0.len() >= crate::mesh::RINGS {
            self.0.remove(0);
        }
        self.0.push(crate::mesh::Ring { at: flat(at), size, born: now });
    }
}

// ---- the sea, the berths and the traffic --------------------------------------------------------------------------------

/// The season's swell factor on the sea (see `oc_sky::season::swell`). 1 is the usual sea.
#[derive(Resource, Clone, Copy, Debug)]
pub struct SeaSwell(pub f32);
impl Default for SeaSwell {
    fn default() -> SeaSwell {
        SeaSwell(1.0)
    }
}

fn set_sea(clock: Res<Clock>, weather: Res<Weather>, swell: Res<SeaSwell>, mut sea: ResMut<Sea>) {
    *sea = Sea::new(clock.seconds, weather.wind, weather.rain, swell.0);
}

impl Craft {
    fn new(kind: usize, at: Vec2, yaw: f32, sea: &Sea, name: String) -> Craft {
        let boat = Boat { tied: Some((at, yaw)), sheet: 0.0, ..Boat::new(at, yaw, sea) };
        Craft { boat, name, kind, home: None, course: None, down: 0.0, yours: false }
    }

    /// Everything a boat entity has.
    fn bundle(self, yard: &Yard, paint: u32, keeper: Keeper, owner: &'static str) -> impl Bundle + use<> {
        let m = &yard.0[self.kind].model;
        (
            Vehicle { model: m.id.clone(), paint, keeper, shape: self.boat.shape, ..default() },
            Body { at: self.boat.at, yaw: self.boat.yaw, velocity: Vec3::ZERO, half: m.half() },
            Owner(owner),
            Pedals::default(),
            Motion::Guided,
            OffRoad::Boat,
            self,
        )
    }
}

/// Farther away than this from the player boats come and go.
const UNSEEN: f32 = 170.0;

/// Fills empty berths and rounds while nobody is near, and clears away what is sunk or left behind. What a mission has or made is
/// the mission's to clear away.
fn keep_boats(
    mut commands: Commands,
    (clock, sea, yard): (Res<Clock>, Res<Sea>, Res<Yard>),
    mut bay: ResMut<Bay>,
    (player, turf): (Query<&Body, With<Player>>, Option<Res<Turf>>),
    others: Query<Has<Dead>, (With<Person>, Without<Player>)>,
    mut boats: Query<(Entity, &mut Craft, &Vehicle, &Owner, Has<Spared>)>,
    mut make: MessageWriter<MakePerson>,
) {
    bay.wait -= clock.dt;
    if bay.wait > 0.0 && bay.open {
        return;
    }
    bay.wait = 1.0;
    let first = !std::mem::replace(&mut bay.open, true);
    let me = player.iter().next().map(|b| flat(b.at));
    let far = |p: Vec2| first || me.is_none_or(|m| m.distance(p) > UNSEEN);

    let mut taken: Vec<Vec2> = Vec::new();
    let mut yours = false;
    for (entity, mut craft, vehicle, owner, lately) in &mut boats {
        let at = flat(craft.boat.at);
        let lent = vehicle.keeper == Keeper::Story;
        if !lent {
            craft.yours = vehicle.keeper == Keeper::Player;
        }
        // The dead sit where they were shot, and go with the boat.
        let empty = vehicle.seats.iter().flatten().all(|who| others.get(*who) == Ok(true));
        let away = |k: usize| at.distance(BERTHS[k].place(&yard.0[craft.kind].model)) > 15.0;
        if craft.home.is_some_and(away) {
            craft.home = None;
        }
        let theirs = match owner.0 {
            OWNER => lent,
            // Left behind by a mission, with somebody in it or not.
            "core" => false,
            _ => true,
        };
        let kept = craft.home.is_some() || craft.course.is_some() || craft.yours || lately;
        if !theirs && empty && (craft.down > 12.0 || !kept && far(at) && !Turf::friend_within(turf.as_deref(), at, UNSEEN)) {
            commands.entity(entity).try_despawn();
            for who in vehicle.seats.iter().flatten() {
                commands.entity(*who).try_despawn();
            }
        } else {
            taken.push(at);
            yours |= craft.yours;
        }
    }

    for (k, berth) in BERTHS.iter().enumerate() {
        let Some(kind) = yard.find(berth.boat) else { continue };
        let at = berth.place(&yard.0[kind].model);
        let lies = bay.berths[k].is_some_and(|e| boats.get(e).is_ok_and(|b| b.1.home == Some(k) && b.1.down == 0.0));
        let free = taken.iter().all(|p| p.distance(at) > yard.0[kind].model.half().z + 2.0);
        if lies || !far(at) || !free || berth.whose == Whose::Yours && yours {
            continue;
        }
        let keeper = match berth.whose {
            Whose::Yours => Keeper::Player,
            Whose::Somebodys => Keeper::Civilian,
            Whose::Police => Keeper::Police,
        };
        let craft = Craft { home: Some(k), ..Craft::new(kind, at, berth.yaw, &sea, names::regular(k)) };
        bay.berths[k] = Some(commands.spawn(craft.bundle(&yard, berth.paint, keeper, OWNER)).id());
    }

    for (r, route) in ROUTES.iter().enumerate() {
        let Some(kind) = yard.find(route.boat) else { continue };
        if bay.routes[r].is_some_and(|e| boats.get(e).is_ok_and(|b| b.1.course.is_some())) {
            continue;
        }
        // At the point farthest from the player, on the way to the next.
        let gap = |i: &usize| me.map_or(0.0, |m| m.distance(route.points[*i]));
        let start = (0..route.points.len()).max_by(|a, b| gap(a).total_cmp(&gap(b))).unwrap_or(0);
        let at = route.points[start];
        if !far(at) || taken.iter().any(|p| p.distance(at) < 25.0) {
            continue;
        }
        let next = (start + 1) % route.points.len();
        let way = route.points[next] - at;
        let yaw = way.x.atan2(way.y);
        let who = commands.spawn_empty().id();
        make.write(MakePerson {
            entity: who,
            owner: OWNER,
            role: Role::Civilian,
            seed: 0x5ea0 + r as u32,
            at: Vec3::new(at.x, 1.0, at.y),
            yaw,
        });
        let craft = Craft { course: Some((r, next, who)), ..Craft::new(kind, at, yaw, &sea, names::regular(BERTHS.len() + r)) };
        bay.routes[r] = Some(commands.spawn(craft.bundle(&yard, route.paint, Keeper::Civilian, OWNER)).id());
    }
}

/// Puts the new skippers aboard, and takes boats off their round when the skipper is gone.
fn crew(
    mut boats: Query<(Entity, &mut Craft, &Vehicle, &mut Pedals)>,
    people: Query<(Has<Person>, Has<Dead>, Has<Swimmer>)>,
    mut commands: Commands,
    mut get_in: MessageWriter<GetIn>,
    mut release: MessageWriter<Release>,
) {
    for (car, mut craft, vehicle, mut pedals) in &mut boats {
        let Some((_, _, who)) = craft.course else { continue };
        // A mission took it before the skipper was aboard.
        let lent = vehicle.keeper == Keeper::Story;
        match people.get(who) {
            // Core has not made them yet.
            Ok((false, ..)) => {}
            Ok((true, false, false)) if vehicle.seats[0] == Some(who) => {}
            // They may have begun to swim before anybody took them aboard.
            Ok((true, false, _)) if !lent && vehicle.seats[0].is_none() && craft.boat.tied.is_some() => {
                get_in.write(GetIn { who, car, seat: 0, force: false });
            }
            Err(_) if !lent && vehicle.seats[0].is_none() && craft.boat.tied.is_some() => commands.entity(car).try_despawn(),
            seen => {
                craft.course = None;
                *pedals = Pedals::default();
                if seen.is_ok() {
                    // Core lets them walk off and removes them when nobody looks.
                    release.write(Release { entity: who, to: "core" });
                }
            }
        }
    }
}

fn traffic(
    mut boats: Query<(Entity, &mut Craft, &Vehicle, &mut Pedals, Option<&Sail>)>,
    swimmers: Query<&Body, With<Swimmer>>,
    player: Query<Entity, With<Player>>,
    aircraft: Query<(&Body, &OffRoad)>,
    (stepping, hauling): (Query<&Steps>, Query<&Hauls>),
    yard: Res<Yard>,
    mut others: Local<Vec<(Entity, berths::Other)>>,
) {
    others.clear();
    others.extend(boats.iter().map(|(e, c, ..)| (e, (flat(c.boat.at), flat(c.boat.velocity), yard.0[c.kind].model.half().z))));
    others.extend(swimmers.iter().map(|b| (Entity::PLACEHOLDER, (flat(b.at), flat(b.velocity), 1.5))));
    // A seaplane at its dock or taxiing: as wide as its wings.
    let afloat = aircraft.iter().filter(|(b, kind)| **kind == OffRoad::Aircraft && b.at.y < 0.0 && still(flat(b.at)).is_some());
    others.extend(afloat.map(|(b, _)| (Entity::PLACEHOLDER, (flat(b.at), flat(b.velocity), 6.5))));
    let mut near = Vec::new();
    for (entity, mut craft, vehicle, mut pedals, sail) in &mut boats {
        let sail = sail.filter(|_| vehicle.seats[0].is_some_and(|who| !player.contains(who)));
        let course = craft.course.filter(|_| craft.boat.tied.is_none());
        if sail.is_none() && course.is_none() {
            continue;
        }
        near.clear();
        near.extend(others.iter().filter(|o| o.0 != entity).map(|o| o.1));
        // Round the islands too.
        near.extend(oc_city::outland::shores(flat(craft.boat.at), 80.0).map(|p| (p, Vec2::ZERO, 4.0)));
        let model = &yard.0[craft.kind].model;
        let helm = if let Some(sail) = sail {
            pilot(sail, &craft.boat, model, &near)
        } else if let Some((route, mut next, who)) = course {
            let helm = berths::sail_on(&ROUTES[route], &mut next, &craft.boat, model, &near);
            craft.course = Some((route, next, who));
            helm
        } else {
            continue;
        };
        // Nobody sails on while somebody comes for the helm.
        let taken = stepping.iter().any(|s| s.takes && s.car == entity) || hauling.iter().any(|h| h.takes && h.car == entity);
        let helm = if taken { Helm { drive: 0.0, steer: 0.0, brake: false } } else { helm };
        *pedals = Pedals { drive: helm.drive, steer: helm.steer, handbrake: helm.brake };
    }
}

// ---- the player's keys --------------------------------------------------------------------------------------------------

/// Reach from the feet to a boat's side: on foot, and from the water.
const REACH: f32 = 1.7;

type Me<'w, 's> = Query<'w, 's, (Entity, &'static Body, Option<&'static Seated>, Option<&'static Swimmer>), (With<Player>, Without<Dead>)>;

fn prompts(
    mut pressed: ResMut<Pressed>,
    yard: Res<Yard>,
    mut prompt: ResMut<Prompt>,
    (mut editor, mut menu, mut writing): (ResMut<names::Editor>, ResMut<Menu>, ResMut<Writing>),
    (me, busy): (Me, Query<(), Or<(With<Steps>, With<Hauls>)>>),
    acts: Query<&Act>,
    boats: Query<(Entity, &Craft, &Vehicle)>,
    (sea, dive): (Res<Sea>, Res<Dive>),
    mut commands: Commands,
    (wanted, lawful): (Option<Res<Wanted>>, Query<(), With<Lawful>>),
    (mut get_in, mut locker): (MessageWriter<GetIn>, MessageWriter<AskLocker>),
) {
    let Ok((who, body, seated, swimmer)) = me.single() else { return };
    // Whoever is being arrested boards nothing: the same keys break them free.
    let held = acts.get(who).is_ok_and(|a| matches!(a, Act::HandsUp | Act::Cuffed));
    if held || pressed.focus != Focus::Game || busy.contains(who) {
        return;
    }
    let own = seated.and_then(|s| boats.get(s.car).ok());
    if seated.is_some() && own.is_none() {
        return;
    }
    if let Some((_, craft, _)) = own {
        if craft.boat.velocity.length() > boat::BOARDS {
            return;
        }
        let sail = yard.0[craft.kind].model.drive == Drive::Sail && seated.is_some_and(|s| s.seat == 0);
        prompt.offer(4, if sail { SHEET_HINT } else { OFF_HINT });
    }
    // In the last eight seconds before it hurts nothing else counts: no find, no shark, no boat overhead.
    let gasps = swimmer.is_some_and(|s| s.way == Way::Under && s.want() > 0.25);
    if gasps {
        prompt.offer(GASPS, AIR_HINT);
    }
    if let Some(s) = swimmer.filter(|s| s.way == Way::Under) {
        let deep = sea.surface(flat(body.at)).map_or(0.0, |s| s.height - body.at.y - 1.2);
        if s.want() == 0.0 && deep > dive.worn().deepest() - gear::WARNS {
            prompt.offer(
                GASPS - 1,
                if dive.worn().has(Gear::Suit) { "SPACE  TOO DEEP FOR ANYBODY" } else { "SPACE  TOO DEEP WITHOUT A SUIT" },
            );
        }
    }
    // On a deck: to the helm, or off. With somebody else at the helm it is as from the quay.
    let on = |b: &(Entity, &Craft, &Vehicle)| {
        let m = &yard.0[b.1.kind].model;
        aboard::roomy(m) && b.1.down == 0.0 && aboard::on_board(m, b.1.boat.turned().inverse() * (body.at - b.1.boat.at))
    };
    let deck = boats.iter().find(on).filter(|b| seated.is_none() && swimmer.is_none() && b.2.seats[0].is_none());
    if let Some(deck @ (car, craft, _)) = deck {
        let m = &yard.0[craft.kind].model;
        let here = craft.boat.turned().inverse() * (body.at - craft.boat.at);
        let calm = craft.boat.velocity.length() < boat::BOARDS;
        // Onto land where there is some, else into the water.
        let land = if calm { aboard::ashore(&craft.boat, m, here, &sea) } else { None };
        let line = if land.is_some() { DECK_HINT } else { SIDE_HINT };
        let off = land.or_else(|| aboard::overboard(&craft.boat, m, here));
        let line = if off.is_some() { line } else { HELM_HINT };
        // Weapons and clothes lie in a locker, as in the boot of a car.
        let line = if deck.2.keeper == Keeper::Player { on_own_deck(line) } else { line.into() };
        let line = line.as_str();
        prompt.offer(RANK, line);
        if deck.2.keeper == Keeper::Player && menu.owner.is_empty() && pressed.takes(Action::Reload, &prompt, line) {
            locker.write(AskLocker);
            return;
        }
        let helm = |f: &str| "TAKE THE HELM".starts_with(f) || f == "HELM";
        if pressed.now(Action::EnterCar) && prompt.read_f().is_none_or(helm) {
            pressed.just.retain(|a| *a != Action::EnterCar);
            get_in.write(GetIn { who, car, seat: 0, force: true });
            return;
        }
        if let Some((way, lands)) = off
            && pressed.takes(Action::Interact, &prompt, line)
        {
            commands.entity(who).try_insert(Steps::ashore(car, &craft.boat, here, way, lands));
        }
        return;
    }
    let half = own.map_or(0.0, |o| yard.0[o.1.kind].model.half().x);
    let gap = |c: &Craft| {
        c.boat.gap(&yard.0[c.kind].model, at_the_side(body.at, half, &c.boat) + Vec3::Y * if swimmer.is_some() { 1.3 } else { 0.0 })
    };
    let near = boats
        .iter()
        .filter(|b| own.is_none_or(|o| o.0 != b.0) && b.1.down == 0.0 && b.1.boat.velocity.length() < boat::BOARDS + 1.5)
        .map(|b| (gap(b.1), b))
        .filter(|(d, _)| *d < REACH)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, (car, craft, vehicle))) = near {
        let m = &yard.0[craft.kind].model;
        let name = &craft.name;
        let skipper = vehicle.seats[0].is_some();
        let refused = lawful.contains(car) && wanted.is_some_and(|w| w.stars > 0);
        let free = (1..m.seats.len()).find(|s| vehicle.seats[*s].is_none() && !refused);
        // From boat to boat one steps with E, since F means off.
        let key = if own.is_some() { "E" } else { "F" };
        // One may walk about on it first. It is theirs until one takes the helm.
        let roomy = aboard::roomy(m) && !skipper && own.is_none();
        let verb = match vehicle.keeper {
            _ if skipper => "TAKE OVER THE",
            _ if roomy => "BOARD THE",
            Keeper::Player | Keeper::Nobody | Keeper::Story => "BOARD THE",
            _ => "STEAL THE",
        };
        let rename = vehicle.keeper == Keeper::Player && own.is_none() && swimmer.is_none() && !skipper;
        let ride = skipper && own.is_none() && vehicle.keeper != Keeper::Police && free.is_some();
        let line = if rename || ride {
            // One's own boat goes by its name alone, or the widest names are too long for the smallest picture.
            let the = if !rename && name.len() <= 10 { " THE" } else { "" };
            let (verb, other) = if rename { ("BOARD", "NAME") } else { ("TAKE", "RIDE") };
            format!("F  {verb}{the} {name} · E  {other}")
        } else {
            format!("{key}  {verb} {name}")
        };
        prompt.offer(RANK + u8::from(ride), line.as_str());
        // F boards also where another line hides this one, but not where it stood for a car or an aircraft.
        let ours = |f: &str| f == "TAKE OVER" || f == "TAKE THE BOAT" || line[3..].split(" · ").next() == Some(f);
        let boards = if own.is_some() {
            pressed.takes(Action::Interact, &prompt, &line)
        } else {
            pressed.now(Action::EnterCar) && prompt.read_f().is_none_or(ours)
        };
        if boards {
            pressed.just.retain(|a| *a != Action::EnterCar);
            if roomy {
                come_aboard(&mut commands, who, car, craft, m, body.at, swimmer.is_some());
            } else {
                get_in.write(GetIn { who, car, seat: 0, force: true });
            }
        } else if (rename || ride) && pressed.takes(Action::Interact, &prompt, &line) {
            if rename {
                editor.open(car, name, &mut menu, &mut pressed, &mut writing);
            } else if let Some(seat) = free {
                get_in.write(GetIn { who, car, seat: seat as u8, force: false });
            }
        }
    } else if let Some(s) = swimmer {
        if s.way == Way::Under && s.breath < 0.35 {
            prompt.offer(RANK, AIR_HINT);
        } else if s.way == Way::Surface && hold(flat(body.at)).is_some() {
            prompt.offer(RANK, "SPACE  CLIMB OUT");
        } else if s.way == Way::Surface && s.velocity.length() < 0.6 {
            prompt.offer(3, "CROUCH: DIVE · RUN: SWIM FASTER");
        }
    }
}

// ---- in and out ---------------------------------------------------------------------------------------------------------

/// From a seat it counts from the side of that boat, half so wide, or two broad ones beside each other are too far apart.
fn at_the_side(from: Vec3, half: f32, to: &Boat) -> Vec3 {
    from + (to.at - from).with_y(0.0).clamp_length_max(half)
}

/// Onto the deck from a quay or out of the water, to stand there.
fn come_aboard(commands: &mut Commands, who: Entity, car: Entity, craft: &Craft, m: &Model, at: Vec3, swims: bool) {
    let from = craft.boat.turned().inverse() * (at - craft.boat.at);
    let (over, inside) = aboard::over(m, from);
    if swims {
        commands.entity(who).try_insert(Hauls { car, goal: Goal::Deck, over, from, t: 0.0, takes: false });
    } else {
        commands.entity(who).try_insert(Steps::new(
            car,
            Goal::Deck,
            vec![from, over, aboard::foot(over, inside), inside],
            Some(1),
            craft.boat.yaw,
        ));
    }
}

type Afloat<'w, 's> = Query<'w, 's, (&'static mut Craft, &'static mut Vehicle, &'static mut Pedals), Without<Person>>;
type Folk<'w, 's> = Query<
    'w,
    's,
    (&'static mut Body, &'static mut Act, &'static mut Motion, Option<&'static Seated>, Has<Player>, Has<Dead>),
    With<Person>,
>;

/// Takes somebody out of a boat and puts them ashore or into the water.
fn put_off(
    who: Entity,
    seat: usize,
    dive: bool,
    (craft, vehicle, pedals): (&mut Craft, &mut Vehicle, &mut Pedals),
    (yard, sea): (&Yard, &Sea),
    people: &mut Folk,
    commands: &mut Commands,
) {
    if vehicle.seats[seat] == Some(who) {
        vehicle.seats[seat] = None;
    }
    if seat == 0 {
        *pedals = Pedals::default();
    }
    commands.entity(who).try_remove::<(Seated, Rider)>();
    let Ok((mut body, mut act, mut motion, _, _, dead)) = people.get_mut(who) else { return };
    let m = &yard.0[craft.kind].model;
    *act = if dead { Act::Limp } else { Act::Move };
    let mut at = craft.boat.leave(m, seat, sea);
    if dive && let Landing::Ashore(p) = at {
        at = Landing::Ashore(p + Vec3::Y * 0.1);
    }
    body.yaw = craft.boat.yaw;
    match at {
        Landing::Ashore(p) => {
            (body.at, body.velocity) = (p, Vec3::ZERO);
            motion.set_if_neq(Motion::Free);
        }
        Landing::Water(p) => {
            (body.at, body.velocity) = (p, craft.boat.velocity * 0.7 - Vec3::Y);
            if !dead {
                commands.entity(who).try_insert(Swimmer::new(body.velocity));
            }
            motion.set_if_neq(Motion::Guided);
        }
    }
}

/// A boat somebody asks for. Its owner stays who asked, and it lies at anchor where it is put.
fn answer_make(mut asked: MessageReader<MakeCar>, (yard, sea, clock): (Res<Yard>, Res<Sea>, Res<Clock>), mut commands: Commands) {
    for m in asked.read() {
        let (Some(kind), at) = (yard.find(&m.model), flat(m.at)) else { continue };
        if still(at).is_none() {
            warn!("no water for the {} at {at}", m.model);
        } else if let Ok(mut e) = commands.get_entity(m.entity) {
            e.try_insert(Craft::new(kind, at, m.yaw, &sea, names::launch(&m.model, at, m.paint)).bundle(&yard, m.paint, m.keeper, m.owner))
                .try_insert(Made(clock.seconds));
        }
    }
}

fn answer_get_in(
    mut asked: MessageReader<GetIn>,
    (yard, sea, clock): (Res<Yard>, Res<Sea>, Res<Clock>),
    mut boats: Afloat,
    mut people: Folk,
    swimmers: Query<Option<&Hauls>, With<Swimmer>>,
    steppers: Query<&Steps>,
    (owners, made): (Query<&Owner>, Query<&Made>),
    mut commands: Commands,
    mut got_in: MessageWriter<GotIn>,
    mut got_out: MessageWriter<GotOut>,
) {
    for g in asked.read() {
        let Ok((craft, vehicle, _)) = boats.get(g.car) else { continue };
        let Ok((body, act, _, seated, player, false)) = people.get(g.who) else { continue };
        let (m, seat) = (&yard.0[craft.kind].model, g.seat as usize);
        // A crew that was made together with its boat takes its places at once.
        let crew = || owners.get(g.car).is_ok_and(|o| o.0 != "core" && owners.get(g.who).is_ok_and(|w| w == o));
        let from = seated.filter(|s| s.car != g.car).and_then(|s| boats.get(s.car).ok()).map_or(0.0, |b| yard.0[b.0.kind].model.half().x);
        let near = craft.boat.gap(m, at_the_side(body.at, from, &craft.boat) + Vec3::Y * 0.6) < REACH + 1.2
            && craft.boat.velocity.length() < boat::BOARDS + 2.0;
        // They are put down in its very middle, and slide off its side before they can sit. An empty boat would be taken for one
        // that is free.
        let new = near && made.get(g.car).is_ok_and(|m| clock.seconds - m.0 < 3.0);
        // The police haul whoever they have cuffed over the side, also from a little farther off.
        let lifted = *act == Act::Cuffed;
        let own = craft.course.is_some_and(|c| c.2 == g.who) || new && crew() || vehicle.keeper == Keeper::Police && crew();
        let there = vehicle.seats.get(seat).copied().flatten();
        // Beside the seat by now, and whoever sits there has to go.
        let arrived = steppers.get(g.who).is_ok_and(|s| s.car == g.car && s.goal == Goal::Seat(seat) && s.t >= s.seconds)
            || swimmers.get(g.who).is_ok_and(|h| h.is_some_and(|h| h.car == g.car && h.goal == Goal::Seat(seat) && h.t >= GRABS + HAULS));
        let own = own || arrived;
        let near = near || lifted && vehicle.keeper == Keeper::Police;
        if !near && !own && !player && swimmers.contains(g.who) && body.at.distance(craft.boat.at) < 40.0 {
            // Asked again and again until they sit.
            commands.entity(g.who).try_insert(Boards { car: g.car, until: clock.seconds + 1.0 });
        }
        if seat >= m.seats.len() || !(own || near) || craft.down > 0.0 || there == Some(g.who) || there.is_some() && !g.force {
            continue;
        }
        let place = m.seats[seat].at;
        let yaw = craft.boat.yaw + m.seats[seat].yaw;
        // From another boat, or another seat of this one, over the decks.
        if let Some(from) = seated.copied().filter(|_| !own)
            && let Ok((old, sits, _)) = boats.get(from.car)
            && old.down <= 0.0
            && craft.boat.velocity.length().max(old.boat.velocity.length()) < boat::BOARDS + 2.0
        {
            let (was, om) = (from.seat as usize & 3, &yard.0[old.kind].model);
            debug_assert!(sits.seats[was].is_none_or(|w| w == g.who));
            let steps = if from.car == g.car {
                let way = if aboard::roomy(m) {
                    let mut way = aboard::from_seat(m, was);
                    way.extend(aboard::to_seat(m, way[1], seat));
                    way
                } else {
                    vec![m.seats[was].at.with_y(m.deck_y), place.with_y(m.deck_y)]
                };
                Steps::new(g.car, Goal::Seat(seat), way, None, yaw)
            } else {
                let mut way = off_the_seat(&old.boat, om, was, craft.boat.at);
                way.iter_mut().for_each(|p| *p = craft.boat.turned().inverse() * (*p - craft.boat.at));
                let last = way[way.len() - 1];
                let edge = way.len();
                way.extend(onto_the_seat(m, last, seat));
                Steps::new(g.car, Goal::Seat(seat), way, Some(edge), yaw)
            };
            let starts = craft.boat.place(steps.way[0]);
            let Ok((_, mut vehicle, mut pedals)) = boats.get_mut(from.car) else { continue };
            vehicle.seats[was] = None;
            if was == 0 {
                *pedals = Pedals::default();
            }
            if let Ok((mut body, mut act, mut motion, ..)) = people.get_mut(g.who) {
                (body.at, body.velocity, *act) = (starts, Vec3::ZERO, Act::Move);
                motion.set_if_neq(Motion::Guided);
            }
            commands.entity(g.who).try_insert(Steps { takes: there.is_some(), ..steps }).try_remove::<(Seated, Rider)>();
            got_out.write(GotOut { who: g.who, car: from.car });
            continue;
        }
        let afoot = seated.is_none() && !swimmers.contains(g.who);
        if afoot && !own {
            if steppers.get(g.who).is_ok_and(|s| s.car == g.car && s.goal == Goal::Seat(seat)) {
                continue;
            }
            let from = craft.boat.turned().inverse() * (body.at - craft.boat.at);
            let mut way = vec![from];
            let on = aboard::roomy(m) && aboard::on_board(m, from);
            way.extend(if on { aboard::to_seat(m, from, seat) } else { onto_the_seat(m, from, seat) });
            let steps = Steps::new(g.car, Goal::Seat(seat), way, (!on).then_some(1), yaw);
            commands.entity(g.who).try_insert(Steps { takes: there.is_some(), ..steps });
            continue;
        }
        if let (Ok(hauls), false) = (swimmers.get(g.who), own) {
            // Out of the water it takes a while.
            if hauls.is_none() {
                let (to, from) = (m.seats[seat].at, craft.boat.turned().inverse() * (body.at - craft.boat.at));
                let over = if aboard::roomy(m) { aboard::over(m, from).0 } else { edge(m, from, to) };
                commands.entity(g.who).try_insert(Hauls { car: g.car, goal: Goal::Seat(seat), over, from, t: 0.0, takes: there.is_some() });
            }
            continue;
        }
        if let Some(from) = seated.copied() {
            // From another boat, or another seat of this one; out of a car they get by themselves.
            let Ok((_, mut old, mut pedals)) = boats.get_mut(from.car) else { continue };
            old.seats[from.seat as usize & 3] = None;
            if from.seat == 0 {
                *pedals = Pedals::default();
            }
            got_out.write(GotOut { who: g.who, car: from.car });
        }
        let Ok((mut craft, mut vehicle, mut pedals)) = boats.get_mut(g.car) else { continue };
        if let Some(old) = there {
            // Where there is a deck they have to walk to the side, and jump there.
            let m = &yard.0[craft.kind].model;
            let way = aboard::roomy(m).then(|| aboard::overboard(&craft.boat, m, aboard::from_seat(m, seat)[1])).flatten();
            if let Some((way, lands)) = way
                && let Ok((mut body, mut act, mut motion, _, _, false)) = people.get_mut(old)
            {
                let here = aboard::from_seat(m, seat)[0];
                (body.at, body.velocity, *act) = (craft.boat.place(here), Vec3::ZERO, Act::Move);
                motion.set_if_neq(Motion::Guided);
                *pedals = Pedals::default();
                commands.entity(old).try_insert(Steps::ashore(g.car, &craft.boat, here, way, lands)).try_remove::<(Seated, Rider)>();
            } else {
                put_off(old, seat, true, (&mut craft, &mut vehicle, &mut pedals), (&yard, &sea), &mut people, &mut commands);
            }
            got_out.write(GotOut { who: old, car: g.car });
        }
        if seat == 0 {
            craft.boat.tied = None;
        }
        vehicle.seats[seat] = Some(g.who);
        commands.entity(g.who).try_insert(Seated { car: g.car, seat: g.seat }).try_remove::<(Swimmer, Boards, Hauls, Steps)>();
        if let Ok((_, mut act, mut motion, ..)) = people.get_mut(g.who) {
            *act = Act::Sit;
            motion.set_if_neq(Motion::Free);
        }
        got_in.write(GotIn { who: g.who, car: g.car, seat: g.seat, pulled_out: there });
    }
}

fn answer_get_out(
    mut asked: MessageReader<GetOut>,
    (yard, sea, pressed): (Res<Yard>, Res<Sea>, Res<Pressed>),
    mut boats: Afloat,
    mut people: Folk,
    mut commands: Commands,
    mut told: MessageWriter<GotOut>,
) {
    for g in asked.read() {
        let Ok((.., Some(&sits), _, _)) = people.get(g.who) else { continue };
        let Ok((mut craft, mut vehicle, mut pedals)) = boats.get_mut(sits.car) else { continue };
        let seat = sits.seat as usize & 3;
        // A second request in the same frame.
        if vehicle.seats[seat] != Some(g.who) {
            continue;
        }
        // Where there is a deck they walk: the player from the helm to beside it, everybody else off the boat. A player who came along
        // as a passenger goes ashore too, and stays on the deck where there is only water beside it.
        let m = &yard.0[craft.kind].model;
        let calm = craft.down <= 0.0 && craft.boat.velocity.length() < boat::BOARDS + 2.0;
        if aboard::roomy(m)
            && calm
            && !g.dive
            && let Ok((mut body, mut act, mut motion, _, player, false)) = people.get_mut(g.who)
        {
            let boat = craft.boat;
            let from = aboard::from_seat(m, seat);
            let asked = player && pressed.now(Action::EnterCar);
            let way = if asked && seat == 0 { None } else { aboard::ashore(&boat, m, from[1], &sea) };
            let steps = match way {
                Some((way, lands)) => Some(Steps::ashore(sits.car, &boat, from[0], way, lands)),
                None => asked.then(|| Steps::new(sits.car, Goal::Deck, from.clone(), None, boat.yaw + PI)),
            };
            if let Some(steps) = steps {
                vehicle.seats[seat] = None;
                if seat == 0 {
                    *pedals = Pedals::default();
                }
                (body.at, body.velocity, *act) = (boat.place(from[0]), Vec3::ZERO, Act::Move);
                motion.set_if_neq(Motion::Guided);
                commands.entity(g.who).try_insert(steps).try_remove::<(Seated, Rider)>();
                told.write(GotOut { who: g.who, car: sits.car });
                continue;
            }
        }
        let (sat, before) = (yard.0[craft.kind].model.seats[seat].at, craft.boat);
        put_off(g.who, seat, g.dive, (&mut craft, &mut vehicle, &mut pedals), (&yard, &sea), &mut people, &mut commands);
        told.write(GotOut { who: g.who, car: sits.car });
        // Over the side and onto the quay, step by step. Whoever goes into the water falls there.
        if let Ok((mut body, _, mut motion, _, _, false)) = people.get_mut(g.who)
            && *motion == Motion::Free
            && !g.dive
        {
            let m = &yard.0[craft.kind].model;
            let ashore = body.at;
            let to = before.turned().inverse() * (ashore - before.at);
            let over = edge(m, to, sat);
            let from = beside(over, sat);
            body.at = before.place(from);
            motion.set_if_neq(Motion::Guided);
            let steps = Steps::new(sits.car, Goal::Ashore(ashore), vec![from, over, to], Some(1), body.yaw);
            commands.entity(g.who).try_insert(steps);
        }
    }
}

/// From the side of a boat to one of its seats, in its frame, for somebody beside it.
fn onto_the_seat(m: &Model, from: Vec3, seat: usize) -> Vec<Vec3> {
    let to = m.seats[seat].at;
    if aboard::roomy(m) {
        let (over, inside) = aboard::over(m, from);
        let mut way = vec![over, aboard::foot(over, inside)];
        way.extend(aboard::to_seat(m, inside, seat));
        return way;
    }
    let over = edge(m, from, to);
    vec![over, beside(over, to)]
}

/// From a seat to the side of the boat that is nearest to a place, in the world.
fn off_the_seat(boat: &Boat, m: &Model, seat: usize, to: Vec3) -> Vec<Vec3> {
    let to = boat.turned().inverse() * (to - boat.at);
    let mut way = if aboard::roomy(m) {
        let (over, inside) = aboard::over(m, to);
        let mut way = aboard::to_seat(m, inside, seat);
        way.reverse();
        way.extend([aboard::foot(over, inside), over]);
        way
    } else {
        let over = edge(m, to, m.seats[seat].at);
        vec![beside(over, m.seats[seat].at), over]
    };
    way.iter_mut().for_each(|p| *p = boat.place(*p));
    way
}

/// Where the feet are of somebody who is about to sit down in a small boat.
fn beside(over: Vec3, seat: Vec3) -> Vec3 {
    (over + (seat - over) * 0.7).with_y(over.y + (seat.y - HIPS - over.y).clamp(-0.45, 0.0))
}

/// The model's place to board that is least out of the way between these two.
fn edge(m: &Model, from: Vec3, to: Vec3) -> Vec3 {
    let far = |p: &Vec3| 2.0 * flat(*p).distance(flat(from)) + flat(*p).distance(flat(to));
    m.board.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(to)
}

impl Steps {
    fn new(car: Entity, goal: Goal, way: Vec<Vec3>, edge: Option<usize>, yaw: f32) -> Steps {
        let seconds = (aboard::length(&way) / STEPS).max(STEP);
        Steps { car, goal, way, edge, yaw, t: 0.0, seconds, takes: false }
    }

    /// Over the deck and the edge, which ends the way, and onto dry land.
    fn ashore(car: Entity, boat: &Boat, here: Vec3, mut way: Vec<Vec3>, lands: Vec3) -> Steps {
        way.insert(0, here);
        let edge = way.len() - 1;
        way.push(boat.turned().inverse() * (lands - boat.at));
        let out = flat(lands - boat.place(way[edge]));
        Steps::new(car, Goal::Ashore(lands), way, Some(edge), out.x.atan2(out.y))
    }
}

/// Aboard and ashore on their own feet. The boat may drift and rock meanwhile; they go with it.
fn step_over(
    (clock, yard): (Res<Clock>, Res<Yard>),
    mut boats: Query<(&mut Craft, &Body, &mut Vehicle), Without<Person>>,
    mut people: Query<(Entity, &mut Steps, &mut Body, &mut Act, &mut Motion, Has<Dead>, Has<Seated>), With<Person>>,
    mut commands: Commands,
    (mut got_in, mut get_in): (MessageWriter<GotIn>, MessageWriter<GetIn>),
) {
    for (who, mut s, mut body, mut act, mut motion, dead, seated) in &mut people {
        let boat = boats.get_mut(s.car).ok().filter(|(craft, now, vehicle)| {
            let still = craft.down <= 0.0 && now.velocity.length() < boat::BOARDS + 2.0;
            s.goal.seat().is_none_or(|seat| still && (s.takes || vehicle.seats[seat].is_none()))
        });
        let gone = dead || seated || *act == Act::Limp;
        let Some((mut craft, now, mut vehicle)) = boat.filter(|_| !gone) else {
            // Left standing where they are; those on the way out are set down where they were going.
            if let (Goal::Ashore(lands), false) = (s.goal, gone) {
                body.at = lands;
            }
            if !seated {
                motion.set_if_neq(Motion::Free);
            }
            commands.entity(who).try_remove::<Steps>();
            continue;
        };
        motion.set_if_neq(Motion::Guided);
        s.t += clock.dt;
        let boat = Boat { at: now.at, yaw: now.yaw, ..craft.boat };
        let k = (s.t / s.seconds).min(1.0);
        let (long, m) = (aboard::length(&s.way), &yard.0[craft.kind].model);
        let gone = k * long;
        let half = s.edge.map(|e| aboard::length(&s.way[..=e]));
        let before = body.at;
        let (mut feet, _) = aboard::along(&s.way, gone);
        if aboard::roomy(m) && half.is_none_or(|h| (gone > h) != matches!(s.goal, Goal::Ashore(_))) {
            // Up on a bench or a sill takes a moment.
            let was = (boat.turned().inverse() * (before - boat.at)).y;
            feet.y = aboard::treads(m, feet).y.clamp(was - RISES * clock.dt, was + RISES * clock.dt);
        }
        let mut at = boat.place(feet);
        if let (Goal::Ashore(lands), Some(h)) = (s.goal, half)
            && gone > h
        {
            // The land lies still while the boat rocks.
            at = boat.place(s.way[s.way.len() - 2]).lerp(lands, (gone - h) / (long - h).max(0.01));
        }
        // A foot is lifted over the edge.
        body.at = at + Vec3::Y * half.map_or(0.0, |h| 0.12 * (1.0 - ((gone - h) / 0.35).abs()).max(0.0));
        let pace = if clock.dt > 0.0 { (body.at - before) / clock.dt } else { Vec3::ZERO };
        body.velocity = pace.with_y(0.0).clamp_length_max(STEPS * 1.5);
        let ahead = flat(pace - now.velocity);
        let ends = long - gone < 0.35;
        let look = if ends { s.yaw } else { ahead.x.atan2(ahead.y) };
        if ends || ahead.length() > 0.2 {
            body.yaw += boat::turn_to(body.yaw, look) * (1.0 - (-9.0 * clock.dt).exp());
        }
        if k < 1.0 {
            continue;
        }
        body.velocity = Vec3::ZERO;
        if let Goal::Seat(seat) = s.goal
            && vehicle.seats[seat].is_some()
        {
            get_in.write(GetIn { who, car: s.car, seat: seat as u8, force: true });
            continue;
        }
        motion.set_if_neq(Motion::Free);
        commands.entity(who).try_remove::<(Steps, Boards)>();
        if let Goal::Seat(seat) = s.goal {
            if seat == 0 {
                craft.boat.tied = None;
            }
            vehicle.seats[seat] = Some(who);
            *act = Act::Sit;
            commands.entity(who).try_insert(Seated { car: s.car, seat: seat as u8 });
            got_in.write(GotIn { who, car: s.car, seat: seat as u8, pulled_out: None });
        }
    }
}

/// Core puts people elsewhere; boats are put here.
fn answer_teleport(
    mut asked: MessageReader<Teleport>,
    sea: Res<Sea>,
    mut boats: Query<(&mut Craft, &mut Body)>,
    mut people: Query<(&mut Motion, Has<Swimmer>, Has<Player>), (With<Person>, Without<Craft>)>,
    mut commands: Commands,
) {
    for t in asked.read() {
        if let Ok((mut craft, mut body)) = boats.get_mut(t.who) {
            if still(flat(t.at)).is_none() {
                warn!("a boat cannot be put on land at {}", t.at);
                continue;
            }
            let new = Boat::new(flat(t.at), t.yaw, &sea);
            craft.boat = Boat { shape: craft.boat.shape, tied: Some((flat(t.at), t.yaw)), ..new };
            (body.at, body.yaw, body.velocity) = (craft.boat.at, t.yaw, Vec3::ZERO);
        } else if let Ok((mut motion, swims, player)) = people.get_mut(t.who)
            && (swims || player)
        {
            // Out of the water, or up from where the dead float.
            motion.set_if_neq(Motion::Free);
            commands.entity(t.who).try_remove::<(Swimmer, Hauls, Steps)>();
        }
    }
}

/// Seats of people who were taken away by others: moved, or gone.
fn tidy_seats(mut boats: Query<(Entity, &mut Vehicle), With<Craft>>, people: Query<&Seated>) {
    for (car, mut vehicle) in &mut boats {
        for seat in 0..4 {
            if vehicle.seats[seat].is_some_and(|who| people.get(who).is_ok_and(|s| s.car == car && s.seat == seat as u8)) {
                continue;
            }
            if vehicle.seats[seat].is_some() {
                vehicle.seats[seat] = None;
            }
        }
    }
}

// ---- boats --------------------------------------------------------------------------------------------------------------

const TICK: f32 = 1.0 / 60.0;
/// Empty boats at their lines farther away than this lie still.
const ASLEEP: f32 = 150.0;

struct Run {
    entity: Entity,
    kind: usize,
    boat: Boat,
    helm: Helm,
    riders: [bool; 4],
    awake: bool,
    news: Vec<boat::News>,
}

#[allow(clippy::too_many_arguments)]
fn move_boats(
    (clock, weather, yard, now, swell): (Res<Clock>, Res<Weather>, Res<Yard>, Res<Sea>, Res<SeaSwell>),
    mut bay: ResMut<Bay>,
    mut boats: Query<(Entity, &mut Craft, &mut Vehicle, &mut Pedals, &mut Body), Without<Person>>,
    mut people: Folk,
    mut commands: Commands,
    mut runs: Local<Vec<Run>>,
    mut rings: ResMut<Rings>,
    (mut crash, mut effect, mut sound, mut notice, mut told): (
        MessageWriter<Crash>,
        MessageWriter<Effect>,
        MessageWriter<PlaySound>,
        MessageWriter<Notice>,
        MessageWriter<GotOut>,
    ),
) {
    bay.owed += clock.dt;
    let eye = people.iter().find(|p| p.4).map(|p| p.0.at);
    runs.clear();
    let mut weighed = false;
    for (entity, craft, vehicle, pedals, _) in &boats {
        let mut boat = craft.boat;
        // Somebody else may have mended or hurt it.
        boat.shape = vehicle.shape;
        let empty = vehicle.seats.iter().all(Option::is_none);
        let awake = !(empty && boat.tied.is_some() && eye.is_none_or(|e| e.distance(boat.at) > ASLEEP));
        let steered = vehicle.seats[0].is_some_and(|who| people.get(who).is_ok_and(|p| !p.5));
        let mine = steered && vehicle.seats[0].is_some_and(|who| people.get(who).is_ok_and(|p| p.4));
        let helm = if steered { Helm { drive: pedals.drive, steer: pedals.steer, brake: pedals.handbrake } } else { Helm::default() };
        // Lets go when the skipper wants to; ties up or anchors when it lies still without one, or when they hold the brake.
        if boat.tied.is_some() && (helm.drive != 0.0 || helm.steer != 0.0) {
            boat.tied = None;
            weighed |= mine && !berths::alongside(flat(boat.at));
        } else if boat.tied.is_none() && (!steered || helm.brake) && flat(boat.velocity).length() < 0.5 && !boat.sunk {
            boat.tied = Some((flat(boat.at), boat.yaw));
            if mine && helm.brake && !berths::alongside(flat(boat.at)) {
                notice.write(Notice { text: "ANCHOR DOWN".into(), big: false, answer: true });
                let [.., bow] = yard.0[craft.kind].model.lanterns();
                let at = boat.at + boat.turned() * bow.with_y(0.0);
                effect.write(Effect { kind: Fx::Splash, at, way: Vec3::Y * 2.0, size: 0.4 });
                sound.write(PlaySound { name: "plunge".into(), at: Some(at), volume: 0.5, pitch: 1.5 });
            }
        }
        let riders = vehicle.seats.map(|s| s.is_some());
        runs.push(Run { entity, kind: craft.kind, boat, helm, riders, awake, news: Vec::new() });
    }

    if weighed {
        notice.write(Notice { text: "ANCHOR UP".into(), big: false, answer: true });
    }

    while bay.owed > TICK - 1e-6 {
        bay.owed -= TICK;
        let sea = Sea::new(clock.seconds - bay.owed as f64, weather.wind, weather.rain, swell.0);
        for r in runs.iter_mut().filter(|r| r.awake) {
            let m = &yard.0[r.kind].model;
            for _ in 0..2 {
                r.boat.step(m, &r.helm, r.riders, &sea, &mut r.news);
            }
        }
        for i in 1..runs.len() {
            let (before, rest) = runs.split_at_mut(i);
            let b = &mut rest[0];
            for a in before.iter_mut().filter(|a| a.awake || b.awake) {
                let (ma, mb) = (&yard.0[a.kind].model, &yard.0[b.kind].model);
                boat::collide(&mut a.boat, ma, &mut b.boat, mb, [&mut a.news, &mut b.news]);
            }
        }
    }

    for r in runs.iter_mut() {
        let Ok((entity, mut craft, mut vehicle, mut pedals, mut body)) = boats.get_mut(r.entity) else { continue };
        craft.boat = r.boat;
        if vehicle.shape != r.boat.shape {
            vehicle.shape = r.boat.shape;
        }
        let ahead = bay.owed;
        body.at = r.boat.at + r.boat.velocity * ahead;
        (body.yaw, body.velocity) = (r.boat.yaw + r.boat.turn * ahead, r.boat.velocity);
        craft.down = if r.boat.sunk { craft.down + clock.dt } else { 0.0 };
        let mine = vehicle.seats.iter().flatten().any(|s| people.get(*s).is_ok_and(|p| p.4));
        for n in r.news.drain(..) {
            match n {
                boat::News::Hit { speed, at } if speed > 2.0 => {
                    crash.write(Crash { car: entity, other: None, speed, at });
                    effect.write(Effect { kind: Fx::Splash, at, way: Vec3::Y * 2.0, size: (speed / 8.0).min(1.5) });
                }
                boat::News::Hit { .. } => {}
                boat::News::Slap { at, size } => {
                    effect.write(Effect { kind: Fx::Splash, at, way: Vec3::Y * 2.0, size });
                    rings.add(at, 2.0 + size, clock.seconds);
                }
                boat::News::Leaks if mine => {
                    notice.write(Notice { text: "THE BOAT IS TAKING IN WATER".into(), big: false, answer: false });
                }
                boat::News::Leaks => {}
                boat::News::Sunk => {
                    for seat in 0..4 {
                        let Some(who) = vehicle.seats[seat] else { continue };
                        put_off(who, seat, false, (&mut craft, &mut vehicle, &mut pedals), (&yard, &now), &mut people, &mut commands);
                        told.write(GotOut { who, car: entity });
                    }
                    rings.add(r.boat.at, 5.0, clock.seconds);
                    sound.write(PlaySound { name: "plunge".into(), at: Some(r.boat.at), volume: 1.0, pitch: 0.7 });
                    if mine {
                        notice.write(Notice { text: "THE BOAT IS GONE".into(), big: false, answer: false });
                    }
                }
            }
        }
    }
}

/// People in boats sit where the boat is.
fn seat_riders(
    yard: Res<Yard>,
    boats: Query<(&Craft, &Body, &Vehicle), Without<Person>>,
    mut people: Query<(Entity, &Seated, &mut Body, &mut Act, Option<&mut Rider>, Has<Dead>), With<Person>>,
    left: Query<Entity, (With<Rider>, Without<Seated>)>,
    mut commands: Commands,
) {
    for (who, seated, mut body, mut act, rider, dead) in &mut people {
        let Ok((craft, now, vehicle)) = boats.get(seated.car) else { continue };
        let m = &yard.0[craft.kind].model;
        let boat = Boat { at: now.at, yaw: now.yaw, ..craft.boat };
        let seat = &m.seats[(seated.seat as usize).min(m.seats.len() - 1)];
        body.at = boat.place(Vec3::new(seat.at.x, m.deck_y.min(seat.at.y), seat.at.z));
        (body.yaw, body.velocity) = (boat.yaw + seat.yaw, boat.velocity);
        if !dead && *act == Act::Move {
            *act = Act::Sit;
        }
        let new = boat.rider(m, seated.seat as usize, vehicle.seats[0].is_some());
        match rider {
            Some(mut r) => *r = new,
            None => drop(commands.entity(who).try_insert(new)),
        }
    }
    for who in &left {
        commands.entity(who).try_remove::<Rider>();
    }
}

fn set_footing(sea: Res<Sea>, yard: Res<Yard>, boats: Query<&Craft>, mut footing: ResMut<Footing>) {
    footing.sea = *sea;
    footing.decks.clear();
    footing.decks.extend(boats.iter().filter(|c| c.boat.flood < 0.6).map(|c| {
        let kind = &yard.0[c.kind];
        Deck::of(&c.boat, &kind.model, kind.solids.clone())
    }));
}

// ---- people in the water ------------------------------------------------------------------------------------------------

type Dry = (With<Person>, Without<Swimmer>, Without<Seated>, Without<Steps>, Without<Dead>);

/// Who is in too deep begins to swim.
fn fall_in(
    (sea, clock): (Res<Sea>, Res<Clock>),
    mut people: Query<(Entity, &Body, &mut Motion), Dry>,
    mut commands: Commands,
    mut effect: MessageWriter<Effect>,
    mut rings: ResMut<Rings>,
) {
    for (who, body, mut motion) in &mut people {
        if !is_basin(flat(body.at)) || !swim::must_swim(&sea, body.at) {
            continue;
        }
        commands.entity(who).try_insert(Swimmer::new(body.velocity));
        motion.set_if_neq(Motion::Guided);
        splash(body.at, (-body.velocity.y / 6.0).clamp(0.3, 1.5), &sea, clock.seconds, &mut effect, &mut rings);
    }
}

fn splash(at: Vec3, size: f32, sea: &Sea, now: f64, effect: &mut MessageWriter<Effect>, rings: &mut Rings) {
    let y = sea.surface(flat(at)).map_or(at.y, |s| s.height);
    effect.write(Effect { kind: Fx::Splash, at: Vec3::new(at.x, y, at.z), way: Vec3::Y * 2.5, size });
    rings.add(at, 0.8 + size, now);
}

#[derive(QueryData)]
#[query_data(mutable)]
struct InWater {
    who: Entity,
    person: &'static Person,
    body: &'static mut Body,
    state: &'static mut Swimmer,
    motion: &'static mut Motion,
    walk: Option<&'static Walk>,
    boards: Option<&'static Boards>,
    bathes: Has<Bather>,
    player: Has<Player>,
    dead: Has<Dead>,
}

#[allow(clippy::too_many_arguments)]
fn swim(
    (clock, sea, yard, pressed, view, dive, lungs, doors): (
        Res<Clock>,
        Res<Sea>,
        Res<Yard>,
        Res<Pressed>,
        Res<View>,
        Res<Dive>,
        Res<Lungs>,
        Res<cleft::Doors>,
    ),
    boats: Query<(Entity, &Craft), Without<Swimmer>>,
    mut people: Query<InWater, Without<Hauls>>,
    mut commands: Commands,
    mut rings: ResMut<Rings>,
    (mut hurt, mut effect, mut struck, mut sound): (
        MessageWriter<Hurt>,
        MessageWriter<Effect>,
        MessageWriter<Struck>,
        MessageWriter<PlaySound>,
    ),
    mut hulls: Local<Vec<(Entity, Hull)>>,
    mut knocks: Local<HashMap<Entity, f64>>,
) {
    if people.is_empty() {
        return;
    }
    hulls.clear();
    hulls.extend(boats.iter().map(|(e, c)| (e, c.boat.hull(&yard.0[c.kind].model))));
    knocks.retain(|_, t| clock.seconds - *t < 1.0);
    let (mut near, mut news) = (Vec::new(), Vec::new());
    let worn = dive.worn();
    for InWaterItem { who, person, mut body, mut state, mut motion, walk, boards, bathes, player, dead } in &mut people {
        if dead {
            commands.entity(who).try_remove::<Swimmer>();
            continue;
        }
        let here = flat(body.at);
        near.clear();
        for (car, hull) in hulls.iter().filter(|(_, h)| h.at.distance(here) < h.half.y + 6.0) {
            near.push(*hull);
            let blow = (hull.velocity - flat(state.velocity)).length();
            let high = body.at.y + 1.6 > hull.low && body.at.y + 0.9 < hull.high;
            if blow > 3.0 && high && hull.push(here, 0.45).is_some() && !knocks.contains_key(&who) {
                knocks.insert(who, clock.seconds);
                struck.write(Struck { who, car: *car, speed: blow, at: body.at + Vec3::Y * 1.3 });
            }
        }
        near.extend(deep::solids_near(here));
        near.extend(crate::cleft::shut(&doors.0, here));
        (state.air, state.fins) = if player { (worn.air(lungs.0), worn.pace()) } else { (1.0, 1.0) };
        let boat = boards.filter(|b| clock.seconds < b.until).and_then(|b| boats.get(b.car).ok());
        let wish = match boat {
            _ if player => players_wish(&pressed, &view, walk),
            Some((_, craft)) => {
                let way = (flat(craft.boat.at) - here).normalize_or_zero();
                Wish { way, sprint: true, rise: true, ..default() }
            }
            None if bathes || person.role == Role::Story => {
                walk.map_or_else(|| swim::escape(body.at), |w| swim::led(body.at, w.way, w.speed > 2.5))
            }
            None => swim::escape(body.at),
        };
        let before = state.stroke;
        let body = &mut *body;
        news.clear();
        state.advance(&mut body.at, &mut body.yaw, &wish, &sea, &near, clock.dt, &mut news);
        body.velocity = state.velocity;
        // The chest's depth, twice a second.
        let deep = sea.surface(flat(body.at)).map_or(0.0, |s| s.height - body.at.y - 1.2);
        let crush = if player && state.way == Way::Under { worn.crush(deep) } else { 0.0 };
        if crush > 0.0 && (clock.seconds * 2.0).floor() > ((clock.seconds - f64::from(clock.dt)) * 2.0).floor() {
            let at = body.at + Vec3::Y * 1.5;
            hurt.write(Hurt { who, by: None, amount: crush * 0.5, how: Harm::Fall, at, push: Vec3::ZERO });
        }
        if state.stroke < before && state.way == Way::Surface {
            if state.effort > 0.7 {
                splash(body.at, 0.3, &sea, clock.seconds, &mut effect, &mut rings);
            } else {
                rings.add(body.at, 0.7, clock.seconds);
            }
        }
        for n in &news {
            match *n {
                // Small: the dive itself is heard anyway.
                swim::News::Dived => splash(body.at, 0.4, &sea, clock.seconds, &mut effect, &mut rings),
                swim::News::Surfaced(gasps) => {
                    rings.add(body.at, 1.0, clock.seconds);
                    if gasps {
                        sound.write(PlaySound { name: "gasp".into(), at: Some(body.at + Vec3::Y * 1.6), volume: 0.8, pitch: 1.0 });
                    }
                }
                swim::News::Drowning(amount) => {
                    let at = body.at + Vec3::Y * 1.5;
                    // Dry harm: no wound, no blame.
                    hurt.write(Hurt { who, by: None, amount, how: Harm::Fall, at, push: Vec3::ZERO });
                }
                swim::News::Climbs(_) => {}
                swim::News::Out => {
                    body.velocity = Vec3::ZERO;
                    motion.set_if_neq(Motion::Free);
                    commands.entity(who).try_remove::<Swimmer>();
                }
            }
        }
    }
}

/// Up over the side of a boat and onto a seat. The boat may drift and rock meanwhile; they go with it.
fn haul(
    (clock, yard, sea): (Res<Clock>, Res<Yard>, Res<Sea>),
    mut boats: Query<(&Craft, &Body, &mut Vehicle), Without<Person>>,
    mut people: Query<(Entity, &mut Hauls, &mut Swimmer, &mut Body, &mut Act, &mut Motion, Has<Dead>), With<Person>>,
    mut commands: Commands,
    (mut got_in, mut get_in, mut effect, mut rings): (MessageWriter<GotIn>, MessageWriter<GetIn>, MessageWriter<Effect>, ResMut<Rings>),
) {
    for (who, mut h, mut state, mut body, mut act, mut motion, dead) in &mut people {
        let boat = boats.get_mut(h.car).ok().filter(|(craft, now, vehicle)| {
            !dead
                && craft.down <= 0.0
                && now.velocity.length() < boat::BOARDS + 2.0
                && h.goal.seat().is_none_or(|s| h.takes || vehicle.seats[s].is_none())
        });
        let Some((craft, now, mut vehicle)) = boat else {
            // Back into the water; whoever sent them may ask again.
            (state.climb, state.way) = (None, Way::Surface);
            commands.entity(who).try_remove::<Hauls>();
            continue;
        };
        let (m, boat) = (&yard.0[craft.kind].model, Boat { at: now.at, yaw: now.yaw, ..craft.boat });
        // Over the side of a big one they stand on the deck, and walk on from there.
        let inside = aboard::roomy(m).then(|| aboard::over(m, h.over).1);
        let seat = inside.map_or_else(|| m.seats[h.goal.seat().unwrap_or(0)].at, |p| p + Vec3::Y * HIPS);
        let left = hangs(h.over, seat) - h.from;
        if h.t == 0.0 && flat(left).length() > 0.5 {
            // Along the side to where one gets up, swimming.
            let way = Vec3::new(left.x, 0.0, left.z).normalize_or_zero() * ALONG;
            h.from += way * clock.dt;
            (body.at, body.velocity) = (boat.place(h.from), now.velocity + boat.turned() * way);
            let ahead = flat(boat.turned() * way);
            body.yaw += boat::turn_to(body.yaw, ahead.x.atan2(ahead.y)) * (1.0 - (-6.0 * clock.dt).exp());
            (state.climb, state.way, state.velocity) = (None, Way::Surface, body.velocity);
            continue;
        }
        if h.t == 0.0 {
            splash(body.at, 0.4, &sea, clock.seconds, &mut effect, &mut rings);
        }
        h.t += clock.dt;
        let (at, land) = hauled(h.over, h.from, seat, h.t);
        (body.at, body.velocity) = (boat.place(at), now.velocity);
        let (land, inwards) = (boat.place(land), flat(boat.place(land) - boat.place(h.over)));
        if inwards != Vec2::ZERO {
            let turn = boat::turn_to(body.yaw, inwards.x.atan2(inwards.y));
            body.yaw += turn * (1.0 - (-9.0 * clock.dt).exp());
        }
        let edge = WayOut { water: flat(boat.place(h.over)), land, ladder: false };
        (state.climb, state.way, state.velocity) = (Some((edge, body.at, h.t)), Way::Climb, Vec3::ZERO);
        if h.t < GRABS + HAULS {
            continue;
        }
        if let Some(inside) = inside {
            let mut way = vec![at, inside];
            if let Goal::Seat(seat) = h.goal {
                way.extend(aboard::to_seat(m, inside, seat));
            }
            let steps = Steps { takes: h.takes, ..Steps::new(h.car, h.goal, way, None, body.yaw) };
            commands.entity(who).try_insert(steps).try_remove::<(Swimmer, Boards, Hauls)>();
            continue;
        }
        let Goal::Seat(seat) = h.goal else { continue };
        if vehicle.seats[seat].is_some() {
            get_in.write(GetIn { who, car: h.car, seat: seat as u8, force: true });
            continue;
        }
        vehicle.seats[seat] = Some(who);
        *act = Act::Sit;
        motion.set_if_neq(Motion::Free);
        commands.entity(who).try_insert(Seated { car: h.car, seat: seat as u8 }).try_remove::<(Swimmer, Boards, Hauls)>();
        got_in.write(GotIn { who, car: h.car, seat: seat as u8, pulled_out: None });
    }
}

/// Where the feet of somebody are who holds on to the edge at `over`, the body in the water beside it. In the boat's frame.
fn hangs(over: Vec3, seat: Vec3) -> Vec3 {
    let inwards = Vec3::new(seat.x - over.x, 0.0, seat.z - over.z).normalize_or(Vec3::Z);
    (over - inwards * 0.35).with_y(over.y - 1.6)
}

/// Where the feet are `t` seconds after somebody took hold of the edge at `over`, and where they would stand if they went on:
/// the figure takes its pose from how far they are below that. All in the boat's frame. It ends with the hips as high as on the
/// seat, one foot over the edge.
fn hauled(over: Vec3, from: Vec3, seat: Vec3, t: f32) -> (Vec3, Vec3) {
    let inwards = Vec3::new(seat.x - over.x, 0.0, seat.z - over.z).normalize_or(Vec3::Z);
    let land = over + inwards * 0.5;
    let hangs = hangs(over, seat);
    let up = (seat.y - HIPS - over.y).clamp(-0.45, 0.0);
    let ends = (over + inwards * 0.3).with_y(over.y + up);
    let ease = |a: f32, b: f32| crate::water::smooth(a, b, t);
    let at = from.lerp(hangs, ease(0.0, GRABS));
    // First up, then forward.
    let (rise, on) = (ease(GRABS * 0.8, GRABS + HAULS), ease(GRABS + HAULS * 0.4, GRABS + HAULS));
    let level = at.lerp(ends, on);
    (level.with_y(at.y + (ends.y - at.y) * rise), land)
}

fn players_wish(pressed: &Pressed, view: &View, walk: Option<&Walk>) -> Wish {
    if pressed.focus != Focus::Game {
        return Wish::default();
    }
    let way = walk.map_or(Vec2::ZERO, |w| w.way);
    Wish {
        way,
        sprint: pressed.is(Action::Run),
        dive: pressed.is(Action::Crouch),
        rise: pressed.is(Action::Jump),
        climb: pressed.now(Action::Jump),
        // The camera looks down a little by itself.
        tilt: (view.forward.y + 0.19).min(1.0) * way.dot(flat(view.forward).normalize_or_zero()),
    }
}

/// The dead lie on the water and move with it.
fn drift(
    (footing, clock): (Res<Footing>, Res<Clock>),
    mut people: Query<(&mut Body, &mut Motion), (With<Dead>, With<Person>, Without<Seated>)>,
) {
    for (mut body, mut motion) in &mut people {
        if let Some((at, velocity)) = footing.float(body.at, clock.dt) {
            motion.set_if_neq(Motion::Guided);
            (body.at, body.velocity) = (at, velocity);
        }
    }
}

/// Tells who has water under or round them.
fn afloat(
    (footing, town): (Res<Footing>, Res<Town>),
    mut people: Query<(Entity, &Body, Has<Seated>, Has<Hauls>, Option<&mut Floats>), With<Person>>,
    mut commands: Commands,
) {
    for (who, body, seated, hauls, floats) in &mut people {
        let p = flat(body.at);
        let surface = if seated || !is_basin(p) {
            None
        } else if hauls {
            // The deck they climb onto is under them already.
            footing.sea.surface(p).map(|s| s.height)
        } else {
            footing.afloat(town.solids.ground(p, body.at.y + 0.35, 0.0), body.at)
        };
        match (surface, floats) {
            (Some(surface), Some(mut f)) => drop(f.set_if_neq(Floats { surface })),
            (Some(surface), None) => drop(commands.entity(who).try_insert(Floats { surface })),
            (None, Some(_)) => drop(commands.entity(who).try_remove::<Floats>()),
            (None, None) => {}
        }
    }
}

// ---- what follows -------------------------------------------------------------------------------------------------------

/// Shots and blasts make holes. Crashes were counted while moving.
fn damage(mut fired: MessageReader<Fired>, mut alarms: MessageReader<Alarm>, mut boats: Query<(&Craft, &mut Vehicle)>) {
    for shot in fired.read() {
        if let Some((_, mut v)) = shot.hit.and_then(|e| boats.get_mut(e).ok()) {
            v.shape = (v.shape - 0.025).max(0.0);
        }
    }
    for blast in alarms.read().filter(|a| a.kind == AlarmKind::Blast) {
        for (craft, mut v) in &mut boats {
            let far = craft.boat.at.distance(blast.at);
            if far < 9.0 {
                v.shape = (v.shape - 0.9 * (1.0 - far / 9.0)).max(0.0);
            }
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    model: String,
    #[serde(default)]
    name: serde_json::Value,
    paint: u32,
    at: Vec2,
    yaw: f32,
    shape: f32,
}
const KEY: &str = "water";

/// Only the player's boats and where they lie.
fn save(mut asked: MessageReader<Saving>, boats: Query<(&Craft, &Vehicle)>, mut parts: ResMut<SaveParts>) {
    if asked.read().count() == 0 {
        return;
    }
    let own = boats.iter().filter(|(c, v)| (c.yours || v.keeper == Keeper::Player) && !c.boat.sunk);
    let list: Vec<Saved> = own
        .map(|(c, v)| Saved {
            model: v.model.clone(),
            name: c.name.clone().into(),
            paint: v.paint,
            at: flat(c.boat.at),
            yaw: c.boat.yaw,
            shape: v.shape,
        })
        .collect();
    match serde_json::to_value(list) {
        Ok(v) => drop(parts.0.insert(KEY.into(), v)),
        Err(e) => error!("water: not saved: {e}"),
    }
}

fn restore(
    mut told: MessageReader<Restored>,
    parts: Res<SaveParts>,
    (yard, sea): (Res<Yard>, Res<Sea>),
    boats: Query<(Entity, &Vehicle, &Craft)>,
    mut bay: ResMut<Bay>,
    mut commands: Commands,
) {
    if told.read().count() == 0 {
        return;
    }
    // A new game, or a save from before there was water, has no part: then the boat lies at its first place.
    let list = parts.0.get(KEY).map_or(Ok(Vec::new()), Vec::<Saved>::deserialize).unwrap_or_else(|e| {
        warn!("water: its part of the save is not readable: {e}");
        Vec::new()
    });
    bay.open = false;
    let own = |v: &Vehicle, c: &Craft| c.yours || v.keeper == Keeper::Player;
    for (e, ..) in boats.iter().filter(|(_, v, c)| own(v, c) && v.seats.iter().all(Option::is_none)) {
        commands.entity(e).try_despawn();
    }
    for s in list {
        let Some(kind) = yard.find(&s.model) else { continue };
        if still(s.at).is_none() || !s.at.is_finite() || !s.yaw.is_finite() {
            continue;
        }
        let name = s.name.as_str().filter(|n| names::valid(n)).map_or_else(|| names::launch(&s.model, s.at, s.paint), str::to_owned);
        let mut craft = Craft::new(kind, s.at, s.yaw, &sea, name);
        craft.boat.shape = s.shape.clamp(0.4, 1.0);
        commands.spawn(craft.bundle(&yard, s.paint, Keeper::Player, OWNER));
    }
}

fn gauges(
    (yard, sea, dive, sounds): (Res<Yard>, Res<Sea>, Res<Dive>, Res<cleft::Sounds>),
    boats: Query<&Craft>,
    me: Me,
    mut gauges: ResMut<Gauges>,
) {
    let mut new = Gauges::default();
    if let Ok((_, body, seated, swimmer)) = me.single() {
        if let Some(s) = swimmer {
            new.breath = (s.breath < 0.999).then_some(s.breath);
            new.strength = Some(s.strength);
            if s.way == Way::Under && dive.worn().tank {
                let deep = sea.surface(flat(body.at)).map_or(0.0, |s| s.height - body.at.y - 1.2);
                new.diver = Some((s.left() as u16, deep.max(0.0) as u16));
            }
        }
        if let Some(craft) = seated.and_then(|s| boats.get(s.car).ok()) {
            let sail = yard.0[craft.kind].model.drive == Drive::Sail;
            let b = &craft.boat;
            new.boat = Some(BoatGauge { speed: b.speed(), shape: b.shape, flood: b.flood, sheet: sail.then_some(b.sheet) });
            new.echo = sounds.echo.map(|e| EchoGauge {
                deep: e.deep.round() as u16,
                far: e.far.map(|(far, way)| (far.round() as u16, cleft::bearing(b.yaw, way))),
            });
        }
    }
    gauges.set_if_neq(new);
}

fn blip(clock: Res<Clock>, me: Me, boats: Query<(&Craft, &Vehicle)>, dive: Res<deep::Dive>, mut blips: ResMut<Blips>) {
    let Ok((_, body, seated, _)) = me.single() else { return };
    if !blips.0.contains_key("water.gear") {
        let at = (water::RACK[0] + water::RACK[1]) / 2.0;
        blips.0.insert("water.gear".into(), Blip { at, icon: BlipIcon::Shop, far: false });
    }
    // The wrecks they know of, the cross of their chart, and a bottle they could see from here.
    let afloat = |p: Vec2| Vec3::new(p.x, water::SEA, p.y);
    let mut mark = |key: String, at: Option<Vec3>, far: bool| match at {
        Some(at) if blips.0.get(&key).is_none_or(|b| b.at != at) => drop(blips.0.insert(key, Blip { at, icon: BlipIcon::Find, far })),
        None if blips.0.contains_key(&key) => drop(blips.0.remove(&key)),
        _ => {}
    };
    for (k, w) in deep::WRECKS.iter().enumerate() {
        mark(format!("water.wreck.{k}"), dive.knows(k).then(|| afloat(w.at)), false);
    }
    mark("water.chart".into(), dive.chart.map(|k| afloat(flat(deep::FINDS[k as usize].at()))), true);
    let bottle = dive.bottle(clock.day).filter(|p| p.distance(flat(body.at)) < 80.0);
    mark("water.bottle".into(), bottle.map(afloat), false);
    let own = boats.iter().filter(|(c, v)| v.keeper == Keeper::Player && !c.boat.sunk).map(|b| b.0.boat.at);
    let nearest = own.min_by(|a, b| a.distance_squared(body.at).total_cmp(&b.distance_squared(body.at)));
    match nearest.filter(|_| seated.is_none()) {
        Some(at) => drop(blips.0.insert("water.boat".into(), Blip { at, icon: BlipIcon::Car, far: false })),
        None => drop(blips.0.remove("water.boat")),
    }
}

/// What is heard of a boat at this throttle and speed, in the words of the **sound** crate. The wash along the hull, blows
/// against it and everything about swimmers are heard without being asked for.
pub fn voice(model: &Model, pull: f32, speed: f32) -> Drone {
    let along = (speed / 4.0).min(0.8);
    let (sound, volume, pitch) = match model.drive {
        Drive::Outboard => ("outboard", 0.45 + 0.45 * pull, 0.55 + 0.6 * pull),
        Drive::Jet => ("jetski", 0.4 + 0.45 * pull, 0.56 + 0.72 * pull),
        Drive::Airprop => ("airboat", 0.4 + 0.6 * pull, 0.66 + 0.54 * pull),
        // The heavier the boat, the lower its engine.
        Drive::Inboard => ("diesel", 0.6 + 0.4 * pull, (0.5 + 0.6 * pull) * (5600.0 / model.mass).powf(0.3)),
        Drive::Sail => ("sail", along, 1.0),
        Drive::Oars => ("oars", along, 1.0),
    };
    Drone { sound, volume, pitch }
}

fn drones(
    yard: Res<Yard>,
    boats: Query<(Entity, &Craft, &Vehicle, Option<&Drone>)>,
    living: Query<(), (With<Person>, Without<Dead>)>,
    mut commands: Commands,
) {
    for (entity, craft, vehicle, drone) in &boats {
        let m = &yard.0[craft.kind].model;
        let works = vehicle.seats[0].is_some_and(|who| living.contains(who)) && craft.boat.flood < 0.75;
        if works {
            let new = voice(m, craft.boat.throttle.abs(), craft.boat.speed().abs());
            if drone != Some(&new) {
                commands.entity(entity).try_insert(new);
            }
        } else if drone.is_some() {
            commands.entity(entity).try_remove::<Drone>();
        }
    }
}

fn murk((sea, view, clock, dive): (Res<Sea>, Res<View>, Res<Clock>, Res<Dive>), me: Me, mut murk: ResMut<Murk>) {
    let p = flat(view.eye);
    let deep = sea.surface(p).map(|s| s.height - view.eye.y).filter(|d| *d > 0.0 && view.eye.y > bottom(p) - 1.0);
    // Held at the brow, and pointed where the player looks.
    let diver = deep.and_then(|_| me.single().ok()).filter(|m| m.3.is_some_and(|s| s.way == Way::Under));
    let want = deep.and_then(|_| me.single().ok()?.3).map_or(0.0, Swimmer::want);
    let lamp = diver.filter(|_| dive.worn().has(Gear::Lamp)).map(|m| (m.1.at + Vec3::Y * 1.3 + view.forward * 0.6, view.forward));
    // The free camera of photo mode does not turn it.
    let lamp = if clock.dt == 0.0 { murk.lamp } else { lamp };
    murk.set_if_neq(Murk { deep, lamp, want, stirred: sea.foam });
}
