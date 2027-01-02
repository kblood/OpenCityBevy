//! Joins the rules to the game through `oc-contract`.

use crate::{
    crowd::{Crowd, Seen},
    lights::{Car, Lamp, own_cycle},
    mind::{Deed, Doing, Entry, Id, Kind, Mind, Orders, Player as Hero, Pose, Scene, Seat, Someone, Speech},
    population::{Eye, LEVELS, OUT, Piles, Population},
    streets::Streets,
    temper::{Fright, hash},
    thief::{Prize, Thefts},
    trouble::{AIMED, ARMOUR, BLOCK, CLEARED, IMPACT, Trouble},
    wants::{CallStopped, CrossingCall, DropCash, Masked, Meeting, Opened, StepAside, StolenCash, StrollOn, Treat, WalkLights, Witnessed},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;
use oc_platform::time::Instant;
use std::time::Duration;

/// Our name in [`Owner`] and [`Release`]. Whoever is released to it walks on as one of the crowd, in a hurry to get away.
pub const PEOPLE: &str = "people";
/// Who drives through the city: a thief with somebody else's car is theirs until they lose it.
const TRAFFIC: &str = "traffic";
/// Whose the parked cars are.
const PARKED: &str = "economy";
/// So near to the player cars are worth a look for a thief, and nothing shorter or wider than these half sizes.
const STOLEN_WITHIN: f32 = 85.0;
const TOO_NARROW: f32 = 0.6;
const TOO_LONG: f32 = 3.2;
/// So long after they have lost a stolen car nobody minds what is done to a thief, and they keep their hands off others.
const LIES_LOW: f64 = 90.0;
/// Nobody farther off than this looks round at a whistle.
const WHISTLE: f32 = 14.0;
/// Nobody farther off than this matters to the crowd.
const NEAR: f32 = 140.0;
/// How long a body may take to appear.
const PATIENCE: f64 = 5.0;
/// Models that empty a street by being there, whoever drives them.
const ARMOURED: [&str; 2] = ["army_scout", "army_tracked"];
const TRUCK: &str = "army_truck";
/// From this many stars on, police and army vehicles that stand on a road close it to people.
const HUNTED: u8 = 3;
/// A warning that carries this far is meant for everybody in the street.
const SHOUTED: f32 = 40.0;
/// How near the player steps in at a mugging.
const STEP_IN: f32 = 4.0;
/// How far a line is heard, and a cry for help.
const HEARD: f32 = 20.0;
const CRY: f32 = 35.0;

pub struct PeoplePlugin;

impl Plugin for PeoplePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Witnessed>().add_message::<CallStopped>().add_message::<CrossingCall>().add_message::<DropCash>();
        app.add_message::<StrollOn>().add_message::<Whistled>().add_message::<Utter>();
        app.add_message::<Treat>().add_message::<StepAside>().init_resource::<Meeting>();
        app.init_resource::<WalkLights>().init_resource::<Masked>().init_resource::<Lying>();
        let ready = resource_exists::<Pavement>;
        app.add_systems(Update, open.in_set(Phase::Think).run_if(resource_exists::<Town>.and_then(not(ready))));
        app.add_systems(Update, think.in_set(Phase::Think).run_if(resource_exists::<Town>.and_then(ready)));
        app.add_systems(Update, sit.in_set(Phase::Move));
        let ready = resource_exists::<Town>.and_then(ready);
        app.add_systems(Update, ((treat, hear).chain().run_if(ready), pick_up).chain().in_set(Phase::React));
        app.add_message::<Saving>().add_message::<Restored>();
        app.add_systems(Update, lives_saves.in_set(Phase::React));
    }
}

/// The street network. A test or another tool may insert its own before the city is loaded.
#[derive(Resource)]
pub struct Pavement(pub std::sync::Arc<Streets>);

impl People {
    /// Who is on their way through the city's day: residents who come into the street and go in at their doors.
    pub fn set_feed(&mut self, feed: Box<dyn crate::population::Feed>) {
        self.population.set_feed(feed);
    }
}

/// The save key for the residents who died in the street.
const LIVES_KEY: &str = "lives.dead";

/// The residents who died stay dead across saves.
fn lives_saves(
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    parts: Option<ResMut<SaveParts>>,
    people: Option<ResMut<People>>,
) {
    let (Some(mut parts), Some(mut people)) = (parts, people) else { return };
    if saving.read().count() > 0 {
        parts.0.insert(LIVES_KEY.into(), serde_json::json!(people.population.dead()));
    }
    if restored.read().count() > 0 {
        let dead = parts.0.get(LIVES_KEY).and_then(|v| serde_json::from_value::<Vec<u32>>(v.clone()).ok()).unwrap_or_default();
        people.population.restore_dead(dead);
    }
}

/// The minds of the street.
#[derive(Resource)]
pub struct People {
    pub crowd: Crowd,
    population: Population,
    pub thefts: Thefts,
    /// People from other systems who join as soon as they stand in the street.
    joining: Vec<Joining>,
    crimes: Vec<Known>,
    count: u32,
    lamps: Vec<Option<[Lamp; 2]>>,
    /// Some junction has no lights of the traffic, so its lamps change with the time alone.
    own_lamps: bool,
    /// When to look round for trouble again, and where the player was the last time.
    watch: (f64, Vec2),
    /// How long the last frame of the crowd took, and this one until now.
    pub took: Duration,
    taking: Duration,
}
struct Joining {
    who: Entity,
    since: f64,
    /// Who pulled them out of their car.
    from: Option<Entity>,
    crime: Option<Seen>,
    /// Nothing happened to them: they walk on.
    calm: bool,
}
struct Known {
    number: u32,
    crime: Crime,
    at: f64,
}

/// On each of ours: what the rules asked of the body last.
#[derive(Component, Default)]
pub struct Mine {
    pose: Pose,
    /// Since when another system shows something else on the body.
    odd: Option<f64>,
    /// Where they are to sit, and where they do.
    seat: Option<Seat>,
    sits: Option<Seat>,
    /// The glide of the body to the seat, or up from it, while it is on its way.
    glide: Option<Glide>,
    pastime: Option<Pastime>,
}

/// Seconds a sitter takes to glide between the standing spot and the seat: the sit and stand clips.
const GLIDE: f32 = 0.6;

/// The body glides from one spot and yaw to another, eased in and out, so that sitting down and getting up are seen, not a jump.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Glide {
    from: Vec2,
    to: Vec2,
    from_yaw: f32,
    to_yaw: f32,
    /// Getting up rather than sitting down.
    rising: bool,
    t: f32,
}

impl Glide {
    /// Where the body is after `dt` more seconds, its yaw, and whether the glide is over.
    fn step(&mut self, dt: f32) -> (Vec2, f32, bool) {
        self.t += dt;
        let k = (self.t / GLIDE).clamp(0.0, 1.0);
        let eased = k * k * (3.0 - 2.0 * k);
        // The short way round: from 3.1 to -3.1 turns by 0.08 rad, not by almost a full turn.
        let turn = shortest_turn(self.from_yaw, self.to_yaw);
        let yaw = wrap_yaw(self.from_yaw + turn * eased);
        (self.from.lerp(self.to, eased), yaw, k >= 1.0)
    }
}

/// The shortest turn from one yaw to another, in radians.
fn shortest_turn(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

/// A yaw brought back into (-PI, PI].
fn wrap_yaw(yaw: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (yaw + PI).rem_euclid(TAU) - PI
}

#[derive(Resource, Default)]
struct Lying(Piles);

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
fn entity(id: Id) -> Entity {
    Entity::from_bits(id)
}

fn open(town: Res<Town>, mut commands: Commands) {
    let streets = Streets::read(&town.folder, &town.city, &town.solids).unwrap_or_else(|why| {
        error!("no people in the street: {why}");
        Streets::default()
    });
    commands.insert_resource(Pavement(std::sync::Arc::new(streets)));
    commands.insert_resource(People {
        crowd: Crowd::default(),
        population: Population::new(0x00C1_7E57),
        thefts: Thefts::new(0x00CA_57E7),
        joining: Vec::new(),
        crimes: Vec::new(),
        count: 0,
        lamps: Vec::new(),
        own_lamps: true,
        watch: (0.0, Vec2::ZERO),
        took: Duration::ZERO,
        taking: Duration::ZERO,
    });
}

type OnOther = (Entity, &'static Body, &'static Person, Has<Dead>, Has<Seated>, Option<&'static Act>);
type OnPlayer = (Entity, &'static Body, Option<&'static Seated>, Has<Dead>);
type OnCar =
    (Entity, &'static Body, Has<OffRoad>, &'static Vehicle, Option<&'static Motion>, Option<&'static Owner>, Option<&'static Opened>);
type AfootPlayer = (With<Player>, Without<Seated>, Without<Dead>);

/// What the crowd sees of the game.
#[derive(SystemParam)]
struct Around<'w, 's> {
    clock: Res<'w, Clock>,
    town: Res<'w, Town>,
    pavement: Res<'w, Pavement>,
    lights: Res<'w, WalkLights>,
    masked: Res<'w, Masked>,
    weather: Option<Res<'w, Weather>>,
    view: Option<Res<'w, View>>,
    turf: Option<Res<'w, Turf>>,
    together: Option<Res<'w, PlayGroup>>,
    held: Option<Res<'w, Held>>,
    wallet: Option<Res<'w, Wallet>>,
    wanted: Option<Res<'w, Wanted>>,
    pressed: Option<Res<'w, Pressed>>,
    plenty: Option<Res<'w, Plenty>>,
    folk: Query<'w, 's, OnOther, Without<Mine>>,
    strays: Query<'w, 's, (), With<Strays>>,
    owners: Query<'w, 's, &'static Owner>,
    cars: Query<'w, 's, OnCar>,
    goal: Option<Res<'w, Goal>>,
    filming: Option<Res<'w, Filming>>,
    player: Query<'w, 's, OnPlayer, With<Player>>,
}

/// What the crowd does to the game.
#[derive(SystemParam)]
struct Out<'w, 's> {
    commands: Commands<'w, 's>,
    make: MessageWriter<'w, MakePerson>,
    attack: MessageWriter<'w, Attack>,
    get_in: MessageWriter<'w, GetIn>,
    crime: MessageWriter<'w, Crime>,
    witnessed: MessageWriter<'w, Witnessed>,
    stopped: MessageWriter<'w, CallStopped>,
    button: MessageWriter<'w, CrossingCall>,
    cash: MessageWriter<'w, DropCash>,
    pay: MessageWriter<'w, Pay>,
    say: MessageWriter<'w, Say>,
    utter: MessageWriter<'w, Utter>,
    arms: MessageWriter<'w, GiveWeapon>,
    blips: Option<ResMut<'w, Blips>>,
    prompt: Option<ResMut<'w, Prompt>>,
}

type OnMine = (&'static Body, &'static Owner, &'static mut Walk, &'static mut Act, Option<&'static Dead>, &'static mut Mine);

fn think(around: Around, mut people: ResMut<People>, mut meeting: ResMut<Meeting>, mut mine: Query<OnMine>, mut out: Out) {
    let began = Instant::now();
    let (now, streets, solids) = (around.clock.seconds, &around.pavement.0, &*around.town.solids);
    let Ok((hero, hero_body, hero_car, hero_dead)) = around.player.single() else {
        // The lights may change before there is a player again.
        people.lamps.clear();
        return;
    };
    let people = &mut *people;
    people.took = std::mem::take(&mut people.taking);
    sync(people, &around, &mut mine, &mut out.commands, hero);

    // The world as they see it.
    let on_foot = hero_car.is_none() && !hero_dead;
    let hero_body = hero_car.and_then(|s| around.cars.get(s.car).ok()).map_or(hero_body, |c| c.1);
    let centre = flat(hero_body.at);
    let weapon = around.held.as_deref().map_or("", |h| h.weapon.as_str());
    let hands = Hands::of(weapon);
    let gun = hands.is_gun();
    let aims = gun && around.held.as_deref().is_some_and(|h| h.aiming);
    let player = Hero {
        id: hero.to_bits(),
        at: centre,
        y: hero_body.at.y,
        velocity: flat(hero_body.velocity),
        on_foot,
        armed: !weapon.is_empty(),
        masked: around.masked.0,
        long_gun: hands == Hands::Long,
        aim: around.view.as_deref().filter(|_| aims).map(|v| (v.eye, v.forward)),
        cash: around.wallet.as_deref().map_or(0, |w| w.cash),
        stars: around.wanted.as_deref().map_or(0, |w| w.stars),
    };
    // People who were left beside a friend see what is round them there too.
    let known = |at: Vec2| at.distance(centre) < NEAR || Turf::friend_within(around.turf.as_deref(), at, NEAR);
    let others: Vec<Someone> = around
        .folk
        .iter()
        .filter(|(who, body, _, _, seated, _)| !seated && (*who != hero || on_foot) && known(flat(body.at)))
        .map(|(who, body, person, dead, ..)| {
            let kind = match person.role {
                _ if who == hero => Kind::Player,
                Role::Officer => Kind::Officer,
                _ => Kind::Other,
            };
            Someone { id: who.to_bits(), at: flat(body.at), velocity: flat(body.velocity), kind, talks_to: None, busy: false, down: dead }
        })
        .collect();
    let cars: Vec<Car> = around
        .cars
        .iter()
        // What flies over them frightens nobody.
        .filter(|(_, body, off_road, ..)| known(flat(body.at)) && (!off_road || body.at.y < 3.0))
        .map(|(car, body, .., open)| {
            Car {
                id: car.to_bits(),
                at: flat(body.at),
                way: Vec2::new(body.yaw.sin(), body.yaw.cos()),
                velocity: flat(body.velocity),
                half: flat(body.half),
                roof: body.half.y * 2.0,
            }
            .opened(open.copied().unwrap_or_default())
        })
        .collect();
    // The traffic changes its lights now and then, and each crossing is looked up by name.
    if people.own_lamps || people.lamps.len() != streets.crossings.len() || around.lights.is_changed() || around.pavement.is_changed() {
        people.lamps.clear();
        let mut own = false;
        people.lamps.extend(streets.crossings.iter().enumerate().map(|(i, c)| {
            // All crossings of one junction are one entry, so they share a cycle.
            c.signalled.then(|| {
                around.lights.0.get(&c.id).copied().unwrap_or_else(|| {
                    own = true;
                    own_cycle(i as u32, now)
                })
            })
        }));
        people.own_lamps = own;
    }
    let scene = Scene {
        now,
        hour: around.clock.hour,
        // Falling snow drives them off the benches and opens umbrellas, but nobody runs from it.
        rain: around.weather.as_deref().map_or(0.0, |w| w.rain.max(w.snow * 0.45)),
        solids,
        cars: &cars,
        others: &others,
        player,
        lamps: &people.lamps,
    };

    // The player walks up to a caller.
    let caller = people.crowd.caller_near(centre, player.y, 4.0).filter(|_| on_foot);
    if let Some(id) = caller
        && let Some(keys) = around.pressed.as_deref().filter(|p| p.focus == Focus::Game)
    {
        if let Some(prompt) = &mut out.prompt {
            prompt.offer(60, "E  STOP CALL");
        }
        if keys.now(Action::Interact) && out.prompt.as_ref().is_none_or(|p| p.read("E  STOP CALL")) {
            people.crowd.hush(&scene, streets, id);
        }
    }
    // Or up to a mugger at work.
    if let Some(id) = people.crowd.mugger_near(centre, player.y, STEP_IN).filter(|_| on_foot && caller.is_none())
        && let Some(keys) = around.pressed.as_deref().filter(|p| p.focus == Focus::Game)
    {
        if let Some(prompt) = &mut out.prompt {
            prompt.offer(60, "E  STEP IN");
        }
        if keys.now(Action::Interact) && out.prompt.as_ref().is_none_or(|p| p.read("E  STEP IN")) {
            people.crowd.step_in(now, streets, &scene.player, id);
        }
    }

    // Once a second is enough, and at once after a jump, before anybody is put there.
    if now >= people.watch.0 || people.watch.1.distance(centre) > 30.0 {
        people.watch = (now + 1.0, centre);
        watch(&mut people.crowd.trouble, &around, centre, player.stars);
    }
    people.crowd.step(&scene, streets);
    let looks = Vec2::new(hero_body.yaw.sin(), hero_body.yaw.cos());
    meeting.set_if_neq(Meeting(people.crowd.nearby(&player, looks, streets)));
    let eye = around
        .view
        .as_deref()
        .map_or(Eye { at: hero_body.at + Vec3::Y * 2.0, forward: Vec3::ZERO }, |v| Eye { at: v.eye, forward: v.forward });
    people.population.full = around.plenty.as_deref().copied().unwrap_or_default().of(LEVELS);
    people.population.day = around.clock.day;
    people.population.friends = around.turf.as_deref().map_or_else(Vec::new, |t| t.others.iter().map(|o| o.0).collect());
    let group = PlayGroup::grouped(around.together.as_deref());
    people.population.mates = group.map_or_else(Vec::new, |t| t.mates.clone());
    people.population.looks = group.map_or_else(Vec::new, |t| t.looks.clone());
    people.population.follows = group.is_some_and(|t| t.follows);
    // The walkers of mates, seen here as puppets. Whoever sits in a car is no part of the crowd.
    people.population.theirs = group.map_or_else(Vec::new, |t| {
        let walks = around.folk.iter().filter(|(_, _, person, dead, seated, _)| !seated && !dead && person.role == Role::Civilian);
        let near = |at: Vec2| PlayGroup::away(Some(t), centre, at) <= OUT;
        let seen = walks.filter(|(who, body, ..)| around.owners.get(*who).is_ok_and(|o| o.0 == "net") && near(flat(body.at)));
        seen.map(|(_, body, ..)| flat(body.at)).collect()
    });
    let mut births = people.population.step(&mut people.crowd, &scene, streets, &eye);
    for line in people.population.told.drain(..) {
        info!("coop: passer-by taken away: {line}");
    }
    let busy = around.goal.as_deref().is_some_and(|g| !g.text.is_empty()) || around.filming.as_deref().is_some_and(|f| f.on);
    let quiet = !busy && !hero_dead && player.stars == 0;
    births.extend(people.thefts.step(&mut people.crowd, &scene, streets, &eye, quiet, &|| around.prizes(centre)));
    // A friend who stands nearer fills that part of the street, or the master of the group fills all of it.
    births.retain(|b| PlayGroup::fills_flat(around.together.as_deref(), around.turf.as_deref(), b.at));
    for b in births {
        // Runners wear their clothes from the start.
        let pastime = b.jogs.then_some(Pastime::Jog);
        let mut new = out.commands.spawn(Mine { pastime, ..default() });
        if let Some(p) = pastime {
            new.insert(p);
        }
        let who = new.id();
        let role = if b.criminal { Role::Criminal } else { Role::Civilian };
        out.make.write(MakePerson { entity: who, owner: PEOPLE, role, seed: b.seed, at: Vec3::new(b.at.x, b.y, b.at.y), yaw: b.yaw });
        let mut mind = Mind::new(who.to_bits(), b.seed, b.criminal, b.at, b.y, b.link, now);
        (mind.jogs, mind.plays) = (b.jogs, b.plays);
        if let Some(v) = &b.visit {
            // A resident on their way walks the rest of the route; one who comes out of their house walks out of the door first.
            mind.route = v.route[1..].iter().copied().collect();
            if let (true, Some((out, inside))) = (v.leaving, v.door) {
                // Out of the door, then over the yard the way back to the pavement.
                let mut points = vec![inside];
                if inside != out {
                    points.push(out);
                }
                points.extend(v.yard.iter().rev().copied());
                points.push(v.route.first().map(|&l| streets.link(l).a).unwrap_or(out));
                mind.entry = Some(Entry::new(points, 0.0, now));
            }
            people.population.arrived(mind.id, v);
        }
        people.crowd.add(mind);
    }

    for m in &people.crowd.minds {
        if let Ok((.., mut walk, mut act, dead, mut mine)) = mine.get_mut(entity(m.id)) {
            wear(m, dead.is_some(), now, &mut walk, &mut act, &mut mine);
            let pastime = pastime(m).filter(|_| dead.is_none());
            if pastime != std::mem::replace(&mut mine.pastime, pastime) {
                let mut who = out.commands.entity(entity(m.id));
                _ = if let Some(p) = pastime { who.try_insert(p) } else { who.try_remove::<Pastime>() };
            }
        }
    }
    let deeds = std::mem::take(&mut people.crowd.deeds);
    for deed in deeds {
        carry_out(deed, people, &around, &mine, &mut out);
    }
    people.crimes.retain(|k| now - k.at < 60.0);

    // Who is on the phone, for the map.
    if let Some(blips) = &mut out.blips
        && (blips.0.keys().any(|k| k.starts_with("caller ")) || people.crowd.minds.iter().any(|m| m.doing == Doing::Call))
    {
        blips.0.retain(|k, _| !k.starts_with("caller "));
        for m in people.crowd.minds.iter().filter(|m| m.doing == Doing::Call) {
            blips.0.insert(format!("caller {}", m.id), Blip { at: Vec3::new(m.at.x, m.y, m.at.y), icon: BlipIcon::Enemy, far: false });
        }
    }
    people.taking += began.elapsed();
}

/// What makes a street dangerous before the first shot: armour, a roadblock, a gun held on somebody.
fn watch(trouble: &mut Trouble, around: &Around, centre: Vec2, stars: u8) {
    let now = around.clock.seconds;
    for (_, body, off_road, car, ..) in &around.cars {
        let at = flat(body.at);
        // On a road only: not in a yard or a car park.
        if off_road || at.distance(centre) > NEAR || !around.pavement.0.on_road(at, 0.0) {
            continue;
        }
        let (model, hunted) = (car.model.as_str(), stars >= HUNTED);
        if ARMOURED.contains(&model) && car.shape > 0.0 && (hunted || car.seats.iter().any(Option::is_some)) {
            trouble.note(now, at, ARMOUR);
        } else if hunted && (car.keeper == Keeper::Police || model == TRUCK) && body.velocity.length() < 0.5 {
            trouble.note(now, at, BLOCK);
        }
    }
    for (_, body, person, dead, seated, act) in &around.folk {
        // Whom the player holds up stays; and people of a mission may only pose.
        let threat = !dead && !seated && !matches!(person.role, Role::Player | Role::Story);
        if threat && matches!(act, Some(Act::Aim(_) | Act::Fire(_))) && flat(body.at).distance(centre) < NEAR {
            trouble.note(now, flat(body.at), AIMED);
        }
    }
}

/// Bodies to minds: where everybody is, who was taken over by another system, who joins.
fn sync(people: &mut People, around: &Around, mine: &mut Query<OnMine>, commands: &mut Commands, hero: Entity) {
    let now = around.clock.seconds;
    let streets = &around.pavement.0;
    let (mut lost, mut fell) = (Vec::new(), Vec::new());
    for m in &mut people.crowd.minds {
        let who = entity(m.id);
        let Ok((body, owner, _, act, dead, _)) = mine.get(who) else {
            // Core has not finished them yet; or somebody took them out of the world.
            if now - m.born > PATIENCE {
                lost.push((m.id, true));
            }
            continue;
        };
        if owner.0 != PEOPLE {
            lost.push((m.id, false));
            continue;
        }
        (m.at, m.y, m.velocity) = (flat(body.at), body.at.y, flat(body.velocity));
        match *act {
            _ if dead.is_some() => {
                if !m.dead() {
                    fell.push((m.id, dead.map(|d| d.by == Some(hero))));
                }
            }
            // Core lays people down and picks them up again.
            Act::Limp if m.doing != Doing::Down => fell.push((m.id, None)),
            Act::Limp => m.until = now + 0.1,
            Act::Cuffed => {
                (m.orders, m.next) = (Orders::default(), now + 1.0);
                m.call = None;
            }
            _ => {}
        }
    }
    for (id, dead) in fell {
        if let Some(by_player) = dead {
            people.crowd.died(now, streets, id, by_player);
        } else {
            people.crowd.knock_down(now, id, 0.5);
        }
    }
    for (id, remove) in lost {
        let mind = people.crowd.remove(id);
        let sat = mind.as_ref().is_some_and(|m| m.orders.seat.is_some());
        if let Some(amount) = mind.map(|m| m.from_player).filter(|a| *a > 0 && !remove) {
            commands.entity(entity(id)).try_insert(StolenCash(amount));
        }
        if remove {
            commands.entity(entity(id)).try_despawn();
        } else {
            commands.entity(entity(id)).try_remove::<(Mine, Pastime)>();
            if sat {
                // Off the bench: nobody else would let them move again.
                commands.entity(entity(id)).try_insert(Motion::Free);
            }
        }
    }

    let People { joining, crowd, .. } = people;
    joining.retain_mut(|j| {
        let id = j.who.to_bits();
        let folk = around.folk.get(j.who);
        if now - j.since > PATIENCE && around.ours(j.who) && folk.as_ref().is_ok_and(|f| f.4 && !f.3) {
            // No room at the doors, or the car still rolled: they try again, or they would sit there for ever.
            j.since = now;
            commands.write_message(GetOut { who: j.who, dive: false });
        }
        if crowd.has(id) || j.who == hero || now - j.since > PATIENCE {
            return false;
        }
        let Ok((_, body, person, dead, seated, _)) = folk else { return true };
        if !matches!(person.role, Role::Civilian | Role::Criminal) && !around.strays.contains(j.who) {
            // The mark may come a frame after the release.
            return now - j.since < 0.5;
        }
        if seated || !around.ours(j.who) {
            return true;
        }
        let at = flat(body.at);
        let link = streets.nearest(at).map_or(0, |n| n.0);
        if streets.links.is_empty() {
            return false;
        }
        let mut mind = Mind::new(id, person.seed, person.role == Role::Criminal, at, body.at.y, link, now);
        if dead {
            // A body that somebody gives back lies here like any other, until nobody looks. Their pockets are empty.
            (mind.doing, mind.until, mind.robbed) = (Doing::Down, f64::INFINITY, true);
        }
        crowd.add(mind);
        commands.entity(j.who).try_insert(Mine::default());
        if dead {
            return false;
        }
        // Out of a car, or handed over by somebody: they do not stay to look.
        let from = j.from.and_then(|f| around.folk.get(f).ok()).map(|(_, b, ..)| flat(b.at));
        if let Some(m) = crowd.get_mut(id) {
            m.robbed = j.from.is_some();
            if m.criminal {
                (m.hot_until, m.ready_at) = (now + LIES_LOW, now + LIES_LOW);
            }
            if crate::temper::hits_back(m.sort, m.nerve - 0.3) && j.from.is_some() {
                m.start(Doing::Fight(j.from.map_or(0, Entity::to_bits)), now, 7.0);
            } else if !j.calm {
                m.flee(from.unwrap_or(at - Vec2::X), streets, now);
            }
        }
        if let Some(crime) = &j.crime {
            crowd.crime(now, &around.town.solids, crime);
        }
        false
    });
}

/// What the figure shows besides the act.
fn pastime(m: &Mind) -> Option<Pastime> {
    match m.doing {
        _ if m.orders.pose == Pose::Film => Some(Pastime::Film { both: m.seed.is_multiple_of(2) }),
        _ if m.orders.pose == Pose::Play => Some(Pastime::Guitar),
        _ if m.under_umbrella() => Some(Pastime::Umbrella { colour: (m.seed >> 4) as u8 % 4 }),
        Doing::Sit { .. } if m.eats => Some(Pastime::Meal { table: false }),
        Doing::Walk | Doing::Wait if m.jogs => Some(Pastime::Jog),
        _ => None,
    }
}

/// Orders to the body. Other systems show things on it too (a flinch, a punch): theirs stands for a while.
fn wear(m: &Mind, dead: bool, now: f64, walk: &mut Walk, act: &mut Act, mine: &mut Mine) {
    let o = &m.orders;
    mine.seat = o.seat.filter(|_| !dead);
    if !dead && matches!(m.doing, Doing::GetsIn(_)) {
        // Core walks them to the door and in.
        return;
    }
    if dead || m.doing == Doing::Down || matches!(act, Act::Cuffed | Act::Limp) {
        if walk.speed != 0.0 {
            *walk = Walk::default();
        }
        return;
    }
    let speed = o.velocity.length();
    *walk = Walk { way: o.velocity.normalize_or_zero(), speed, face: o.face, jump: false };
    let want = match o.pose {
        Pose::Move | Pose::Play => Act::Move,
        Pose::Talk => Act::Talk,
        Pose::Phone | Pose::Film => Act::CallPhone,
        Pose::Sit => Act::Sit,
        Pose::Cower => Act::Cower,
        Pose::HandsUp => Act::HandsUp,
        Pose::Threaten => Act::Aim(0.0),
    };
    if *act == want {
        mine.odd = None;
    } else if mine.pose != o.pose || mine.odd.is_some_and(|since| now - since > 1.5) {
        *act = want;
        mine.odd = None;
    } else if !matches!(m.doing, Doing::Fight(_)) {
        mine.odd.get_or_insert(now);
    }
    mine.pose = o.pose;
}

/// Puts sitters on their bench and back on their feet: the body glides to the seat and from it, over `GLIDE` seconds.
fn sit(mut sitters: Query<(&mut Body, &mut Motion, &mut Mine)>, clock: Res<Clock>) {
    for (mut body, mut motion, mut mine) in &mut sitters {
        // Knocked off the bench (a hit turns the motion Free): the glide is over, and they may sit again later.
        if mine.sits.is_some() && *motion != Motion::Guided {
            mine.sits = None;
            mine.glide = None;
        }
        let here = Vec2::new(body.at.x, body.at.z);
        let rising = mine.glide.is_some_and(|g| g.rising);
        match (mine.seat, mine.sits) {
            (None, None) => continue,
            // Sitting down: a glide from where they stand to the seat.
            (Some(seat), None) => {
                *motion = Motion::Guided;
                mine.sits = Some(seat);
                mine.glide = Some(Glide { from: here, to: seat.at, from_yaw: body.yaw, to_yaw: seat.yaw, rising: false, t: 0.0 });
            }
            // A seat given again while getting up: the rise stops and a new glide starts from where the body is now.
            (Some(seat), Some(_)) if rising => {
                mine.sits = Some(seat);
                mine.glide = Some(Glide { from: here, to: seat.at, from_yaw: body.yaw, to_yaw: seat.yaw, rising: false, t: 0.0 });
            }
            (Some(seat), Some(_)) => mine.sits = Some(seat),
            // Getting up: from the seat to the standing spot, then they walk on from there.
            (None, Some(seat)) => {
                if !rising {
                    mine.glide = Some(Glide { from: here, to: seat.up, from_yaw: body.yaw, to_yaw: body.yaw, rising: true, t: 0.0 });
                }
            }
        }
        let Some(sits) = mine.sits else { continue };
        let (at, yaw, over) = match mine.glide.as_mut() {
            Some(g) => g.step(clock.dt),
            None => (sits.at, sits.yaw, true),
        };
        (body.at.x, body.at.z, body.yaw, body.velocity) = (at.x, at.y, yaw, Vec3::ZERO);
        if over {
            mine.glide = None;
            if mine.seat.is_none() {
                mine.sits = None;
                *motion = Motion::Free;
            }
        }
    }
}

impl Around<'_, '_> {
    fn ours(&self, who: Entity) -> bool {
        self.owners.get(who).is_ok_and(|o| o.0 == PEOPLE)
    }

    /// The cars near the player that a thief could take: parked and empty, or in the traffic and standing, with a driver only.
    fn prizes(&self, centre: Vec2) -> Vec<Prize> {
        let prize = |(id, body, off_road, v, motion, owner, _): bevy::ecs::query::QueryItem<OnCar>| {
            let (at, owner) = (flat(body.at), owner?.0);
            let fits = (TOO_NARROW..).contains(&body.half.x) && body.half.z < TOO_LONG && v.shape > 0.5 && !v.on_fire;
            let stands = body.velocity.length_squared() < 0.09;
            if off_road || !fits || !stands || v.keeper != Keeper::Civilian || at.distance(centre) > STOLEN_WITHIN {
                return None;
            }
            let driven = match *motion? {
                Motion::Still if owner == PARKED && v.seats == [None; 4] => false,
                Motion::Guided if owner == TRAFFIC && v.seats[0].is_some() && v.seats[1..].iter().all(Option::is_none) => true,
                _ => return None,
            };
            let way = Vec2::new(body.yaw.sin(), body.yaw.cos());
            Some(Prize {
                car: Car { id: id.to_bits(), at, way, velocity: Vec2::ZERO, half: flat(body.half), roof: body.half.y * 2.0 },
                driven,
            })
        };
        self.cars.iter().filter_map(prize).collect()
    }
}

/// What is heard of a line; the others are only read. The owner of a car calls from a window: whoever `Deed::Says` names there is
/// the thief.
fn voice(line: Speech) -> Option<Cue> {
    Some(match line {
        Speech::Demand | Speech::StayOut | Speech::WalkOn | Speech::OutOfTheCar | Speech::ComeHere => Cue::Threat,
        Speech::Thanks => Cue::Goodbye,
        Speech::Refused | Speech::NotWorthIt | Speech::WrongCar => Cue::Leaves,
        Speech::TakeIt | Speech::PutsPhoneAway => Cue::Surrenders,
        Speech::FightsBack => Cue::Defies,
        Speech::Help => Cue::Help,
        Speech::Saved => Cue::Thanks,
        Speech::Hey(_) => Cue::Bumped,
        // "Did you see that?"
        Speech::Films(n) if n % 3 == 2 => Cue::Shocked,
        Speech::Films(_) | Speech::Honked(_) | Speech::Likes(_) | Speech::KeepRunning | Speech::KeptWatch | Speech::MyCar(_) => {
            return None;
        }
    })
}

fn carry_out(deed: Deed, people: &mut People, around: &Around, mine: &Query<OnMine>, out: &mut Out) {
    let feet = |id: Id| {
        let who = entity(id);
        mine.get(who).map(|b| b.0.at).or_else(|_| around.folk.get(who).map(|f| f.1.at)).ok()
    };
    let hero = around.player.single().map_or(Vec3::ZERO, |p| p.1.at);
    match deed {
        Deed::Attack { who, whom, skill } => {
            if let Some(at) = feet(whom) {
                out.attack.write(Attack { who: entity(who), target: at + Vec3::Y * 1.2, skill });
            }
        }
        Deed::Robbed { by, victim, at } => {
            let y = feet(by).map_or(0.0, |f| f.y);
            out.crime.write(Crime { kind: CrimeKind::Robbery, by: entity(by), victim: Some(entity(victim)), at: Vec3::new(at.x, y, at.y) });
        }
        Deed::Phones { who, crime, seconds } => {
            if let Some(known) = people.crimes.iter().find(|k| k.number == crime) {
                out.witnessed.write(Witnessed { who: entity(who), crime: known.crime, calls_in_seconds: seconds });
            }
        }
        Deed::HangsUp { who } => {
            out.stopped.write(CallStopped { who: entity(who) });
        }
        Deed::Drops { at, amount } => {
            let y = around.town.solids.ground(at, hero.y + 1.0, 0.0);
            out.cash.write(DropCash { at: Vec3::new(at.x, y, at.y), amount });
        }
        Deed::Takes { amount, .. } => {
            out.pay.write(Pay { amount: -amount, why: "Mugged".into() });
        }
        Deed::Rewards { amount } => {
            out.pay.write(Pay { amount, why: "Reward".into() });
        }
        Deed::Says { who, line } => {
            let reach = if matches!(line, Speech::Help | Speech::MyCar(_)) { CRY } else { HEARD };
            if feet(who).is_none_or(|f| f.distance(hero) > reach) {
                return;
            }
            let (name, text) = match line {
                Speech::Demand => ("Mugger", "Your cash. Now. Nice and slow."),
                Speech::Thanks => ("Mugger", "Pleasure doing business."),
                Speech::Refused => ("Mugger", "Forget it. You're not worth it."),
                Speech::TakeIt => ("Passer-by", "Take it! Just don't hurt me!"),
                Speech::FightsBack => ("Passer-by", "You picked the wrong one!"),
                Speech::PutsPhoneAway => ("Passer-by", "Okay, okay! I'm hanging up!"),
                Speech::Help => ("Passer-by", "Help! Somebody! He's robbing me!"),
                Speech::Saved => ("Passer-by", "You saved my skin. Here, take this."),
                Speech::StayOut => ("Mugger", "You should have kept walking."),
                Speech::NotWorthIt => ("Mugger", "Forget this. I'm gone."),
                Speech::WalkOn => ("Car thief", "Walk on. This is not your car."),
                Speech::WrongCar => ("Car thief", "Oh, is it not mine? Then I'm off."),
                Speech::KeptWatch => ("Car owner", "I saw that from the window. Thanks for watching my car!"),
                Speech::OutOfTheCar => ("Car thief", "Out of the car! Now!"),
                Speech::MyCar(n) => {
                    let lines = ["My car! Somebody stop that thief!", "Thief! That's my car!", "Hey! Come back with my car!"];
                    ("Car owner", lines[n as usize % lines.len()])
                }
                Speech::Hey(n) => {
                    let lines = ["Hey! Watch it!", "Eyes open, pal!", "Excuse you!", "In a hurry, are we?", "I'm walking here!"];
                    ("Passer-by", lines[n as usize % lines.len()])
                }
                Speech::Honked(n) => {
                    let lines = ["All right, all right!", "I've got legs, not wheels!", "Where's the fire?", "I'm going, I'm going!"];
                    ("Passer-by", lines[n as usize % lines.len()])
                }
                Speech::ComeHere => ("Passer-by", "That's it. Come here!"),
                Speech::KeepRunning => ("Passer-by", "Yeah, you keep running!"),
                Speech::Likes(n) => {
                    let lines = ["Nice tune.", "Now that's music.", "Beats the radio."];
                    ("Passer-by", lines[n as usize % lines.len()])
                }
                Speech::Films(n) => {
                    let lines = ["Are you getting this?", "This is going online.", "Did you see that?"];
                    ("Passer-by", lines[n as usize % lines.len()])
                }
            };
            let kind = if matches!(line, Speech::Demand) { Spoken::Warning } else { Spoken::Street };
            out.say.write(Say { who: name.into(), text: text.into(), seconds: 2.5, kind });
            if let Some(what) = voice(line) {
                out.utter.write(Utter { who: entity(who), what });
            }
        }
        Deed::TakesCar { who, car } => {
            out.get_in.write(GetIn { who: entity(who), car: entity(car), seat: 0, force: true });
        }
        Deed::Presses { crossing, axis } => {
            out.button.write(CrossingCall { junction: around.pavement.0.crossings[crossing as usize].id.clone(), axis });
        }
        Deed::Arms { who } => {
            // One in five has more than a knife.
            let gun = people.crowd.get(who).is_some_and(|m| hash(m.seed ^ 0xA2).is_multiple_of(5));
            let (weapon, rounds) = if gun { ("pistol", 12) } else { ("knife", 0) };
            out.arms.write(GiveWeapon { who: entity(who), weapon: weapon.into(), rounds });
        }
        Deed::Leaves { who } => out.commands.entity(entity(who)).try_despawn(),
    }
}

/// Everything that reaches the street this frame.
#[derive(SystemParam)]
struct News<'w, 's> {
    got_in: MessageReader<'w, 's, GotIn>,
    release: MessageReader<'w, 's, Release>,
    stroll: MessageReader<'w, 's, StrollOn>,
    struck: MessageReader<'w, 's, Struck>,
    hurt: MessageReader<'w, 's, Hurt>,
    died: MessageReader<'w, 's, Died>,
    alarm: MessageReader<'w, 's, Alarm>,
    fired: MessageReader<'w, 's, Fired>,
    crash: MessageReader<'w, 's, Crash>,
    crime: MessageReader<'w, 's, Crime>,
    whistled: MessageReader<'w, 's, Whistled>,
    aside: MessageReader<'w, 's, StepAside>,
}

/// What the player's words did to them.
fn treat(
    clock: Res<Clock>,
    pavement: Res<Pavement>,
    mut people: ResMut<People>,
    mut asked: MessageReader<Treat>,
    player: Query<(Entity, &Body), With<Player>>,
) {
    let Ok((hero, body)) = player.single() else { return };
    for t in asked.read() {
        people.crowd.treat(clock.seconds, &pavement.0, (hero.to_bits(), flat(body.at)), t.who.to_bits(), t.how);
    }
}

fn hear(
    clock: Res<Clock>,
    town: Res<Town>,
    pavement: Res<Pavement>,
    mut people: ResMut<People>,
    mut news: News,
    known: Query<(&Body, Option<&Person>, Has<Player>)>,
    quiet: Query<&Muffled>,
    (riders, vehicles): (Query<&Seated>, Query<&Vehicle>),
    // Not a writer: this system reads the same messages.
    mut commands: Commands,
) {
    let began = Instant::now();
    let (now, streets, solids) = (clock.seconds, &pavement.0, &*town.solids);
    let people = &mut *people;
    let place = |who: Option<Entity>, at: Vec3| who.and_then(|w| known.get(w).ok()).map_or(at, |k| Vec3::new(at.x, k.0.at.y, at.z));

    for e in news.got_in.read() {
        if let Some(who) = e.pulled_out {
            // The driver of a car that somebody took belongs to the street from now on.
            commands.write_message(Release { entity: who, to: PEOPLE });
            people.joining.push(Joining { who, since: now, from: Some(e.who), crime: None, calm: false });
        }
        // One of ours at the wheel of a car that is not theirs: from here on they are one more car in the traffic.
        let id = e.who.to_bits();
        if let Some(thief) = people.crowd.get(id).filter(|m| m.criminal && e.seat == 0) {
            let kind = if e.pulled_out.is_some() { CrimeKind::CarJacking } else { CrimeKind::CarTheft };
            let (at, seed) = (Vec3::new(thief.at.x, thief.y, thief.at.y), thief.seed);
            commands.write_message(Crime { kind, by: e.who, victim: e.pulled_out, at });
            commands.write_message(Release { entity: e.who, to: TRAFFIC });
            commands.write_message(Release { entity: e.car, to: TRAFFIC });
            people.crowd.deeds.push(Deed::Says { who: id, line: Speech::MyCar(seed) });
            people.thefts.done(now);
        }
    }
    let calm: Vec<Entity> = news.stroll.read().map(|s| s.who).collect();
    for e in news.release.read().filter(|e| e.to == PEOPLE) {
        if !people.joining.iter().any(|j| j.who == e.entity) && !people.crowd.has(e.entity.to_bits()) {
            people.joining.push(Joining { who: e.entity, since: now, from: None, crime: None, calm: calm.contains(&e.entity) });
        }
    }
    for e in news.struck.read() {
        // Core lays them down (`Act::Limp`) and picks them up.
        let at = place(Some(e.who), e.at);
        people.crowd.alarm(now, solids, streets, Fright::RunOver, flat(at), at.y, Some(e.who.to_bits()), 25.0);
    }
    for e in news.hurt.read() {
        let (id, by) = (e.who.to_bits(), e.by.map(Entity::to_bits));
        people.crowd.hurt(now, streets, id, by, e.how != Harm::Fist);
        if matches!(e.how, Harm::Fist | Harm::Blunt | Harm::Blade) {
            let at = place(Some(e.who), e.at);
            people.crowd.alarm(now, solids, streets, Fright::Fight, flat(at), at.y, by, 18.0);
        }
    }
    for e in news.died.read() {
        let by_player = e.by.and_then(|b| known.get(b).ok()).is_some_and(|k| k.2);
        people.crowd.died(now, streets, e.who.to_bits(), by_player);
        if let Ok((body, ..)) = known.get(e.who) {
            people.crowd.alarm(now, solids, streets, Fright::Body, flat(body.at), body.at.y, Some(e.who.to_bits()), 20.0);
        }
    }
    for e in news.fired.read() {
        let at = place(Some(e.by), e.from);
        people.crowd.alarm(
            now,
            solids,
            streets,
            Fright::Shot,
            flat(at),
            at.y,
            Some(e.by.to_bits()),
            Muffled::reach(quiet.get(e.by).ok(), 80.0),
        );
        // Where it lands is no better, unless it goes into the sky.
        if e.to.y < at.y + 6.0 && flat(e.to).distance(flat(at)) > 20.0 {
            people.crowd.trouble.note(now, flat(e.to), IMPACT);
        }
    }
    for e in news.crash.read().filter(|e| e.speed > 4.0) {
        people.crowd.alarm(now, solids, streets, Fright::Crash, flat(e.at), 0.0, None, (15.0 + e.speed).min(45.0));
    }
    for e in news.alarm.read() {
        let fright = match e.kind {
            AlarmKind::Gunshot => Fright::Shot,
            AlarmKind::WeaponDrawn => Fright::Weapon,
            AlarmKind::Fight => Fright::Fight,
            AlarmKind::Crash => Fright::Crash,
            AlarmKind::Body => Fright::Body,
            AlarmKind::Blast => Fright::Blast,
            AlarmKind::Siren => Fright::Siren,
            AlarmKind::Horn => Fright::Horn,
        };
        let at = place(e.by, e.at);
        if e.kind == AlarmKind::WeaponDrawn && e.reach >= SHOUTED {
            people.crowd.trouble.note(now, flat(at), CLEARED);
        }
        people.crowd.alarm(now, solids, streets, fright, flat(at), at.y, e.by.map(Entity::to_bits), e.reach);
        // Somebody sits at that horn: it is a car, and it wants to go on.
        if e.kind == AlarmKind::Horn
            && let Some((body, None, _)) = e.by.and_then(|by| known.get(by).ok())
        {
            people.crowd.honked(now, streets, flat(body.at), Vec2::new(body.yaw.sin(), body.yaw.cos()));
        }
    }
    for e in news.aside.read() {
        people.crowd.step_aside(now, streets, flat(e.from), flat(e.to), e.to.y);
    }
    for e in news.whistled.read() {
        // Some look round.
        people.crowd.alarm(now, solids, streets, Fright::Horn, flat(e.at), e.at.y, Some(e.by.to_bits()), e.reach.min(WHISTLE));
    }
    for crime in news.crime.read() {
        // The police break no law here, and one crime is one story: not each shot of a burst.
        let officer = known.get(crime.by).is_ok_and(|k| k.1.is_some_and(|p| p.role == Role::Officer));
        let same = |k: &Known| k.crime.kind == crime.kind && k.crime.by == crime.by && k.crime.victim == crime.victim;
        if officer || people.crimes.iter().any(|k| same(k) && now - k.at < 4.0 && k.crime.at.distance(crime.at) < 15.0) {
            continue;
        }
        people.count += 1;
        people.crimes.push(Known { number: people.count, crime: *crime, at: now });
        let at = place(Some(crime.by), crime.at);
        let (grave, talk) = weight(crime.kind);
        let seen = Seen {
            number: people.count,
            by: crime.by.to_bits(),
            victim: crime.victim.map(Entity::to_bits),
            at: flat(at),
            y: at.y,
            grave,
            talk,
            loud: crime.kind == CrimeKind::ShotFired && !quiet.contains(crime.by),
            trifle: crime.kind == CrimeKind::CarTheft
                && riders.get(crime.by).ok().and_then(|s| vehicles.get(s.car).ok()).is_some_and(Vehicle::pedalled),
            // A shot is over in a blink; a lock being picked takes a while, and a witness needs a while to take it in.
            span: match crime.kind {
                CrimeKind::ShotFired => 0.4,
                CrimeKind::CarTheft | CrimeKind::Burglary => 1.5,
                _ => 1.0,
            },
            need: match crime.kind {
                CrimeKind::CarTheft | CrimeKind::Burglary => 1.0,
                _ => 0.3,
            },
            unaimed: crime.kind == CrimeKind::WeaponShown,
        };
        // Whoever was pulled out of the car reports it once they are on their feet.
        let waits = people.joining.iter_mut().find(|j| Some(j.who) == crime.victim);
        if let Some(j) = waits {
            j.crime = Some(seen);
        } else if !(crime.kind == CrimeKind::Assault && people.crowd.caught(now, seen.victim)) {
            // Nobody reports whoever goes for a mugger.
            people.crowd.crime(now, solids, &seen);
        }
        let shock = match crime.kind {
            CrimeKind::Robbery | CrimeKind::WeaponShown => Some(Fright::Weapon),
            CrimeKind::CarJacking | CrimeKind::Assault | CrimeKind::OfficerHurt => Some(Fright::Fight),
            _ => None,
        };
        if let Some(fright) = shock {
            people.crowd.alarm(now, solids, streets, fright, flat(at), at.y, Some(crime.by.to_bits()), 16.0);
        }
    }
    people.taking += began.elapsed();
}

/// How grave a crime is, and how long it takes to explain on the phone.
fn weight(kind: CrimeKind) -> (u8, f32) {
    match kind {
        CrimeKind::OfficerKilled => (9, 4.2),
        CrimeKind::Murder => (8, 4.2),
        CrimeKind::OfficerHurt => (7, 3.8),
        CrimeKind::ShotFired => (6, 3.0),
        CrimeKind::CarJacking => (5, 3.8),
        CrimeKind::Robbery => (5, 3.6),
        CrimeKind::HitAndRun => (4, 3.6),
        CrimeKind::Assault => (3, 3.4),
        CrimeKind::WeaponShown => (2, 3.0),
        CrimeKind::CarTheft | CrimeKind::Burglary => (2, 3.4),
        CrimeKind::Damage | CrimeKind::Shoplifting => (1, 3.2),
    }
}

/// Cash on the ground: a small green stack until the player walks over it.
fn pick_up(
    clock: Res<Clock>,
    mut lying: ResMut<Lying>,
    mut drops: MessageReader<DropCash>,
    player: Query<&Body, AfootPlayer>,
    view: Option<Res<View>>,
    mut look: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>)>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut pay: MessageWriter<Pay>,
    mut sound: MessageWriter<PlaySound>,
    mut commands: Commands,
) {
    if look.is_none()
        && let (Some(mut meshes), Some(mut materials)) = (meshes, materials)
    {
        let green = StandardMaterial { base_color: Color::srgb(0.25, 0.55, 0.28), perceptual_roughness: 0.9, ..default() };
        *look = Some((meshes.add(Cuboid::new(0.32, 0.07, 0.16)), materials.add(green)));
    }
    for d in drops.read() {
        let mut pile =
            commands.spawn(Transform::from_translation(d.at + Vec3::Y * 0.04).with_rotation(Quat::from_rotation_y(d.at.x * 7.0)));
        if let Some((mesh, material)) = &*look {
            pile.insert((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone())));
        }
        lying.0.drop(clock.seconds, d.at, d.amount, pile.id().to_bits());
    }
    if lying.0.0.is_empty() {
        return;
    }
    // It does not go before the player's eyes.
    if let Some(view) = &view {
        for pile in lying.0.0.iter_mut().filter(|c| clock.seconds + 0.5 > c.until) {
            let to = pile.at - view.eye;
            if to.length() < 6.0 || to.length() < 45.0 && to.dot(view.forward) > to.length() * 0.4 {
                pile.until = clock.seconds + 1.0;
            }
        }
    }
    let (amount, gone) = lying.0.step(clock.seconds, player.single().ok().map(|b| b.at));
    for id in gone {
        commands.entity(entity(id)).try_despawn();
    }
    if amount > 0 {
        pay.write(Pay { amount, why: "Picked up".into() });
        sound.write(PlaySound { name: "cash".into(), at: None, volume: 0.6, pitch: 1.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Stands in for core: makes people, moves them, keeps the time.
    fn core(mut clock: ResMut<Clock>, mut make: MessageReader<MakePerson>, mut release: MessageReader<Release>, mut commands: Commands) {
        clock.dt = 1.0 / 30.0;
        clock.seconds += 1.0 / 30.0;
        for p in make.read() {
            let body = Body { at: p.at, yaw: p.yaw, half: Vec3::new(0.28, 0.9, 0.28), ..default() };
            let person = Person { role: p.role, seed: p.seed };
            commands.entity(p.entity).insert((body, person, Owner(p.owner), Motion::Free, Walk::default(), Act::Move));
        }
        for r in release.read() {
            commands.entity(r.entity).insert(Owner(r.to));
        }
    }
    fn go(mut walkers: Query<(&mut Body, &Walk, &Motion)>, clock: Res<Clock>) {
        for (mut body, walk, _) in walkers.iter_mut().filter(|w| *w.2 == Motion::Free) {
            body.velocity = Vec3::new(walk.way.x, 0.0, walk.way.y) * walk.speed;
            let step = body.velocity * clock.dt;
            body.at += step;
        }
    }

    fn game() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.configure_sets(Update, (Phase::Think, Phase::Move, Phase::Contact, Phase::React).chain());
        app.add_message::<MakePerson>().add_message::<Release>().add_message::<Attack>().add_message::<Crime>().add_message::<Pay>();
        app.add_message::<Say>().add_message::<GiveWeapon>().add_message::<PlaySound>().add_message::<GotIn>().add_message::<Struck>();
        app.add_message::<GetOut>()
            .add_message::<Hurt>()
            .add_message::<Died>()
            .add_message::<Alarm>()
            .add_message::<Fired>()
            .add_message::<Crash>()
            .add_message::<GetIn>();
        app.init_resource::<Clock>().init_resource::<Blips>().init_resource::<Prompt>().init_resource::<Pressed>().init_resource::<Held>();
        app.world_mut().resource_mut::<Clock>().hour = 12.0;
        app.add_plugins(PeoplePlugin);
        app.add_systems(Update, core.before(Phase::Think)).add_systems(Update, go.in_set(Phase::Move));
        let (streets, solids) = crate::tests::town();
        let city = oc_city::export::City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(solids), folder: "nowhere".into() });
        // The made-up streets take the place of the ones that cannot be read.
        app.update();
        app.insert_resource(Pavement(std::sync::Arc::new(streets)));
        let body = Body { at: Vec3::new(70.0, 0.0, 8.5), ..default() };
        let hero = app.world_mut().spawn((Player, body, Person { role: Role::Player, seed: 0 }, Owner("core"))).id();
        (app, hero)
    }
    fn ours(app: &mut App) -> Vec<Entity> {
        app.world_mut().query_filtered::<Entity, (With<Mine>, With<Body>)>().iter(app.world()).collect()
    }

    use crate::population::GONE;

    /// Those of them in the near street, round where the player stands.
    fn near(app: &App, people: Vec<Entity>) -> Vec<Entity> {
        let here = Vec3::new(70.0, 0.0, 8.5);
        people.into_iter().filter(|&e| app.world().get::<Body>(e).unwrap().at.distance(here) <= GONE).collect()
    }

    #[test]
    fn a_street_fills_flees_and_lets_go() {
        let (mut app, hero) = game();
        (0..90).for_each(|_| app.update());
        let people = ours(&mut app);
        assert!(people.len() > 70, "{} people", people.len());
        let walking = |app: &App, people: &[Entity], fast: f32| {
            people.iter().filter(|e| app.world().get::<Walk>(**e).is_some_and(|w| w.speed > fast)).count()
        };
        assert!(walking(&app, &people, 0.5) > 40);

        // A shot: they run. One dies, and stays where it is.
        let victim = near(&app, people.clone())[0];
        app.world_mut().write_message(Fired { by: hero, from: Vec3::new(70.0, 1.4, 8.5), to: Vec3::ZERO, hit: Some(victim) });
        app.world_mut().write_message(Died { who: victim, by: Some(hero), how: Harm::Shot });
        app.world_mut().entity_mut(victim).insert(Dead { since: 3.0, by: Some(hero) });
        (0..20).for_each(|_| app.update());
        assert!(walking(&app, &people, 2.5) > 25);
        assert_eq!(app.world().get::<Walk>(victim).unwrap().speed, 0.0);

        // Another system takes somebody: the crowd forgets them and leaves the entity alone.
        let far = |app: &App, e: Entity| app.world().get::<Body>(e).unwrap().at.distance(Vec3::new(70.0, 0.0, 8.5));
        let left = ours(&mut app).into_iter().filter(|e| *e != victim);
        let taken = left.min_by(|a, b| far(&app, *a).total_cmp(&far(&app, *b))).unwrap();
        app.world_mut().write_message(Release { entity: taken, to: "police" });
        (0..3).for_each(|_| app.update());
        assert!(!app.world().resource::<People>().crowd.has(taken.to_bits()));
        assert!(app.world().get::<Body>(taken).is_some() && app.world().get::<Mine>(taken).is_none());
    }

    #[test]
    fn who_is_asked_to_step_aside_does() {
        let (mut app, hero) = game();
        (0..60).for_each(|_| app.update());
        let place = |app: &App, e: Entity| app.world().get::<Body>(e).unwrap().at;
        let from = place(&app, hero);
        let near = |app: &App, e: Entity| place(app, e).distance(from);
        let who = ours(&mut app).into_iter().min_by(|a, b| near(&app, *a).total_cmp(&near(&app, *b))).unwrap();
        let at = place(&app, who);
        app.world_mut().write_message(StepAside { from: at - Vec3::X * 3.0, to: at + Vec3::X * 3.0 });
        app.update();
        let doing = app.world().resource::<People>().crowd.get(who.to_bits()).unwrap().doing;
        assert!(matches!(doing, crate::mind::Doing::BackOff(_)), "{doing:?}");
    }

    #[test]
    fn a_call_is_stopped_only_by_whoever_has_read_that_they_can() {
        use crate::mind::{Call, Doing};
        for (line, height, stops) in
            [("E  GIVE UP", 0.0, false), ("E  STOP CALL", 0.0, true), ("E  STOP CALL", 6.0, false), ("E  STOP CALL", -6.0, false)]
        {
            let (mut app, hero) = game();
            (0..60).for_each(|_| app.update());
            let now = app.world().resource::<Clock>().seconds;
            let mut people = app.world_mut().resource_mut::<People>();
            let m = &mut people.crowd.minds[0];
            let (id, at, y) = (m.id, m.at, m.y);
            m.start(Doing::Call, now, 30.0);
            m.call = Some(Call { crime: 1, by: 0, grave: 1, at, ready: now, seconds: 30.0, begun: true });
            app.world_mut().get_mut::<Body>(hero).unwrap().at = Vec3::new(at.x + 1.5, y + height, at.y);
            let read = move |mut p: ResMut<Prompt>| p.was = Some([line.into(), String::new()]);
            app.add_systems(Update, read.before(Phase::Think));
            app.world_mut().resource_mut::<Pressed>().just = vec![Action::Interact];
            app.update();
            assert_eq!(app.world().resource::<Prompt>().text.contains("STOP CALL"), height == 0.0);
            assert_eq!(app.world().resource::<People>().crowd.get(id).unwrap().call.is_none(), stops, "{line} at {height} m");
        }
    }

    #[test]
    fn the_crowd_sees_every_change_of_the_lights() {
        let (mut app, hero) = game();
        let crossings = app.world().resource::<Pavement>().0.crossings.clone();
        assert!(crossings.iter().any(|c| c.signalled));
        let sees = |app: &App, lamp: Lamp| {
            let lamps = &app.world().resource::<People>().lamps;
            assert_eq!(lamps.len(), crossings.len());
            lamps.iter().zip(&crossings).all(|(l, c)| *l == c.signalled.then_some([lamp, Lamp::Stop]))
        };
        let set = |app: &mut App, lamp: Lamp| {
            let all = crossings.iter().map(|c| (c.id.clone(), [lamp, Lamp::Stop])).collect();
            app.world_mut().resource_mut::<WalkLights>().0 = all;
        };
        for lamp in [Lamp::Walk, Lamp::Clear, Lamp::Stop] {
            set(&mut app, lamp);
            for _ in 0..3 {
                app.update();
                assert!(sees(&app, lamp), "{lamp:?}");
            }
        }
        // They change while there is no player to look for.
        app.world_mut().entity_mut(hero).remove::<Player>();
        set(&mut app, Lamp::Walk);
        app.update();
        app.world_mut().entity_mut(hero).insert(Player);
        app.update();
        assert!(sees(&app, Lamp::Walk));
        // Without the traffic's lights they go by their own, and those change with the time.
        app.world_mut().resource_mut::<WalkLights>().0.clear();
        for seconds in [100.0, 110.0, 125.0] {
            app.world_mut().resource_mut::<Clock>().seconds = seconds;
            app.update();
            let now = app.world().resource::<Clock>().seconds;
            let lamps = &app.world().resource::<People>().lamps;
            let own = crossings.iter().enumerate().map(|(i, c)| c.signalled.then(|| own_cycle(i as u32, now)));
            assert!(lamps.iter().copied().eq(own), "at {seconds}");
        }
    }

    #[test]
    fn a_low_quality_has_fewer_people() {
        let [low, usual] = [0, 1].map(|level| {
            let (mut app, _) = game();
            app.insert_resource(Plenty(level));
            (0..90).for_each(|_| app.update());
            let all = ours(&mut app);
            near(&app, all).len()
        });
        assert!((30..70).contains(&low) && usual > low + 20, "{low} and {usual}");
    }

    #[test]
    fn a_body_that_is_given_back_does_not_lie_there_for_ever() {
        let (mut app, hero) = game();
        let at = Vec3::new(60.0, 0.0, 8.5);
        let lies = (Body { at, ..default() }, Person { role: Role::Civilian, seed: 3 }, Motion::Free, Walk::default(), Act::Limp);
        let who = app.world_mut().spawn((lies, Owner("rescue"), Dead { since: 0.0, by: Some(hero) })).id();
        app.world_mut().write_message(Release { entity: who, to: PEOPLE });
        (0..5).for_each(|_| app.update());
        let mind = app.world().resource::<People>().crowd.get(who.to_bits()).map(|m| (m.dead(), m.loot));
        assert_eq!((mind, app.world().get::<Act>(who)), (Some((true, 0)), Some(&Act::Limp)));
        // The player walks away.
        app.world_mut().get_mut::<Body>(hero).unwrap().at.x += 300.0;
        (0..60).for_each(|_| app.update());
        assert!(app.world().get_entity(who).is_err());
    }

    #[test]
    fn somebody_in_uniform_joins_the_crowd_only_when_marked_as_a_stray() {
        for stray in [false, true] {
            let (mut app, _) = game();
            let body = Body { at: Vec3::new(60.0, 0.0, 8.5), ..default() };
            let stands = (body, Person { role: Role::Officer, seed: 3 }, Owner(PEOPLE), Motion::Free, Walk::default(), Act::Move);
            let who = app.world_mut().spawn(stands).id();
            app.world_mut().write_message(Release { entity: who, to: PEOPLE });
            app.update();
            if stray {
                app.world_mut().entity_mut(who).insert(Strays);
            }
            (0..60).for_each(|_| app.update());
            assert_eq!(app.world().get::<Mine>(who).is_some(), stray);
        }
    }

    #[test]
    fn whoever_is_taken_from_a_bench_can_move_again() {
        let (mut app, _) = game();
        (0..60).for_each(|_| app.update());
        let who = ours(&mut app)[0];
        let at = flat(app.world().get::<Body>(who).unwrap().at);
        app.world_mut().entity_mut(who).insert(Motion::Guided);
        let mut people = app.world_mut().resource_mut::<People>();
        people.crowd.get_mut(who.to_bits()).unwrap().orders.seat = Some(crate::mind::Seat { at, yaw: 0.0, up: at });
        app.world_mut().write_message(Release { entity: who, to: "police" });
        (0..3).for_each(|_| app.update());
        assert!(app.world().get::<Mine>(who).is_none());
        assert_eq!(*app.world().get::<Motion>(who).unwrap(), Motion::Free);
    }

    #[test]
    fn one_who_cannot_get_out_yet_is_not_forgotten_in_the_car() {
        let (mut app, _) = game();
        let car = app.world_mut().spawn_empty().id();
        let body = Body { at: Vec3::new(60.0, 0.0, 8.5), ..default() };
        let person = Person { role: Role::Civilian, seed: 3 };
        let sits = (body, person, Owner(PEOPLE), Motion::Free, Walk::default(), Act::Sit, Seated { car, seat: 0 });
        let who = app.world_mut().spawn(sits).id();
        app.world_mut().write_message(Release { entity: who, to: PEOPLE });
        let mut asked = 0;
        for _ in 0..360 {
            app.update();
            asked += app.world().resource::<Messages<GetOut>>().iter_current_update_messages().count();
        }
        assert!(asked >= 2 && app.world().get::<Mine>(who).is_none(), "{asked}");
        app.world_mut().entity_mut(who).remove::<Seated>();
        (0..5).for_each(|_| app.update());
        assert!(app.world().get::<Mine>(who).is_some());
    }

    /// Whoever shoots, aims or drives it: the player does nothing at all here.
    #[test]
    fn guns_and_armour_of_others_empty_the_street() {
        let calm = |app: &App, at: Vec2, reach: f32| {
            let minds = &app.world().resource::<People>().crowd.minds;
            minds.iter().filter(|m| m.at.distance(at) < reach && m.doing.at_ease()).count()
        };
        let officer = |app: &mut App, at: Vec3, act: Act| {
            let person = Person { role: Role::Officer, seed: 3 };
            app.world_mut().spawn((Body { at, ..default() }, person, Owner("police"), act)).id()
        };
        let wait = |app: &mut App, seconds: f32| (0..(seconds * 30.0) as i32).for_each(|_| app.update());

        // An officer or a soldier shoots: near them, and where it lands.
        let (mut app, _) = game();
        wait(&mut app, 3.0);
        let at = Vec3::new(100.0, 0.0, 8.5);
        assert!(calm(&app, flat(at), 30.0) > 2);
        let by = officer(&mut app, at, Act::Move);
        app.world_mut().write_message(Fired { by, from: at + Vec3::Y * 1.4, to: Vec3::new(35.0, 0.5, 8.5), hit: None });
        wait(&mut app, 0.7);
        assert_eq!((calm(&app, flat(at), 45.0), calm(&app, Vec2::new(35.0, 8.5), 22.0)), (0, 0));

        // One who only aims, and one who does not.
        for (act, empty) in [(Act::Aim(0.0), true), (Act::Move, false)] {
            let (mut app, _) = game();
            officer(&mut app, at, act);
            wait(&mut app, 4.0);
            assert_eq!(calm(&app, flat(at), if empty { 18.0 } else { 30.0 }) == 0, empty);
        }

        // Armour in the road; in a yard it frightens nobody. A police car that stands in the road does from three stars on.
        let (road, yard) = (Vec3::new(35.0, 0.0, 0.0), Vec3::new(35.0, 0.0, 14.0));
        for (model, at, stars, empty) in
            [("army_tracked", road, 0, true), ("army_tracked", yard, 0, false), ("patrol", road, 3, true), ("patrol", road, 1, false)]
        {
            let (mut app, _) = game();
            app.insert_resource(Wanted { stars, ..default() });
            let driver = app.world_mut().spawn_empty().id();
            let car =
                Vehicle { model: model.into(), keeper: Keeper::Police, shape: 1.0, seats: [Some(driver), None, None, None], ..default() };
            app.world_mut().spawn((car, Body { at, half: Vec3::new(1.0, 0.8, 2.4), ..default() }));
            wait(&mut app, 4.0);
            assert_eq!(calm(&app, flat(at), if empty { 22.0 } else { 35.0 }) == 0, empty, "{model} at {at}, {stars} stars");
        }
    }

    #[derive(Resource, Default)]
    struct Calls(Vec<Witnessed>);
    fn listen(mut calls: ResMut<Calls>, mut heard: MessageReader<Witnessed>) {
        calls.0.extend(heard.read().copied());
    }

    #[test]
    fn a_driver_who_was_pulled_out_joins_the_street() {
        let (mut app, hero) = game();
        app.init_resource::<Calls>().add_systems(Update, listen.after(Phase::React));
        (0..60).for_each(|_| app.update());
        let body = Body { at: Vec3::new(72.0, 0.0, 9.5), ..default() };
        let person = Person { role: Role::Civilian, seed: 5 };
        let driver = app.world_mut().spawn((body, person, Owner("traffic"), Motion::Free, Walk::default(), Act::GetOut)).id();
        let car = app.world_mut().spawn_empty().id();
        app.world_mut().write_message(GotIn { who: hero, car, seat: 0, pulled_out: Some(driver) });
        app.world_mut().write_message(Crime { kind: CrimeKind::CarJacking, by: hero, victim: Some(driver), at: body.at });
        (0..5).for_each(|_| app.update());
        assert_eq!(app.world().get::<Owner>(driver).unwrap().0, PEOPLE);
        assert!(app.world().resource::<People>().crowd.has(driver.to_bits()));
        (0..400).for_each(|_| app.update());
        // A mugger of the street may be at work meanwhile: that is another crime, with callers of its own.
        let calls = &app.world().resource::<Calls>().0;
        let all: Vec<_> = calls.iter().map(|c| (c.crime.kind, c.crime.by, c.who)).collect();
        let about: Vec<&Witnessed> = calls.iter().filter(|c| c.crime.kind == CrimeKind::CarJacking).collect();
        assert!((1..=2).contains(&about.len()), "the player is {hero}, the driver {driver}; kind, culprit, caller: {all:?}");
        assert!(about.iter().all(|c| c.crime.by == hero && c.calls_in_seconds > 3.0), "{about:?}");
        assert!(about.len() < 2 || about[0].who != about[1].who, "one caller, two calls: {all:?}");
    }

    #[test]
    fn whoever_has_a_caption_speaks_it_but_a_thief_not_the_words_of_the_owner() {
        let (mut app, hero) = game();
        (0..60).for_each(|_| app.update());
        let from = app.world().get::<Body>(hero).unwrap().at;
        let far = |app: &App, e: Entity| app.world().get::<Body>(e).unwrap().at.distance(from);
        let who = ours(&mut app).into_iter().min_by(|a, b| far(&app, *a).total_cmp(&far(&app, *b))).unwrap();
        assert!(far(&app, who) < HEARD - 2.0);
        let mut heard = app.world().resource::<Messages<Utter>>().get_cursor_current();
        for (line, cue) in [(Speech::FightsBack, Some(Cue::Defies)), (Speech::WalkOn, Some(Cue::Threat)), (Speech::MyCar(0), None)] {
            app.world_mut().resource_mut::<People>().crowd.deeds.push(Deed::Says { who: who.to_bits(), line });
            app.update();
            let cues: Vec<_> = heard.read(app.world().resource()).filter(|u| u.who == who).map(|u| u.what).collect();
            assert_eq!(cues, Vec::from_iter(cue), "{line:?}");
        }
    }

    #[test]
    fn a_stolen_car_and_its_thief_go_to_the_traffic_and_somebody_shouts() {
        let (mut app, _) = game();
        // Few people, and cars at both kerbs of the player's street.
        app.insert_resource(Plenty(0));
        let mut parked = vec![];
        for x in [20.0, 30.0, 40.0, 100.0, 110.0, 120.0] {
            let body = Body { at: Vec3::new(x, 0.0, 4.9), yaw: std::f32::consts::FRAC_PI_2, half: Vec3::new(0.9, 0.7, 2.2), ..default() };
            let car = Vehicle { model: "mote_hatch".into(), keeper: Keeper::Civilian, shape: 1.0, ..default() };
            parked.push(app.world_mut().spawn((body, car, Motion::Still, Owner(PARKED))).id());
        }
        (0..30).for_each(|_| app.update());
        let at_mission = Goal { text: "Somewhere else".into(), ..default() };
        app.insert_resource(at_mission);
        app.world_mut().resource_mut::<People>().thefts.soon();
        (0..90).for_each(|_| app.update());
        assert!(app.world().resource::<People>().thefts.thief().is_none(), "not in a mission");
        app.insert_resource(Goal::default());
        app.world_mut().resource_mut::<People>().thefts.soon();
        let asked = (0..2400).find_map(|_| {
            app.update();
            app.world().resource::<Messages<GetIn>>().iter_current_update_messages().next().copied()
        });
        let asked = asked.expect("a thief at one of six cars");
        assert!(parked.contains(&asked.car) && asked.force && asked.seat == 0);
        assert_eq!(app.world().get::<Person>(asked.who).unwrap().role, Role::Criminal);

        app.world_mut().write_message(GotIn { who: asked.who, car: asked.car, seat: 0, pulled_out: None });
        let mut crime = app.world().resource::<Messages<Crime>>().get_cursor_current();
        let mut say = app.world().resource::<Messages<Say>>().get_cursor_current();
        let (mut crimes, mut shouts) = (vec![], 0);
        for _ in 0..6 {
            app.update();
            crimes.extend(crime.read(app.world().resource()).filter(|c| c.by == asked.who).map(|c| c.kind));
            shouts += say.read(app.world().resource()).filter(|s| s.who == "Car owner").count();
        }
        assert_eq!(crimes, [CrimeKind::CarTheft]);
        let near = app.world().get::<Body>(asked.who).unwrap().at.distance(Vec3::new(70.0, 0.0, 8.5)) < CRY;
        assert_eq!(shouts, usize::from(near));
        for e in [asked.who, asked.car] {
            assert_eq!(app.world().get::<Owner>(e).unwrap().0, TRAFFIC);
        }
        let people = app.world().resource::<People>();
        assert!(!people.crowd.has(asked.who.to_bits()) && people.thefts.thief().is_none());
    }
}

#[cfg(test)]
mod sit_tests {
    use super::*;
    use crate::mind::Seat;
    use bevy::ecs::system::RunSystemOnce;

    fn seat(at: Vec2, yaw: f32) -> Seat {
        Seat { at, yaw, up: at + Vec2::new(0.0, 0.7) }
    }

    /// A world with one person standing still on the ground, ready to be given a seat.
    fn person() -> (World, Entity) {
        let mut world = World::new();
        world.insert_resource(Clock { seconds: 0.0, dt: 0.1, day: 0, hour: 12.0 });
        let body = Body { at: Vec3::new(1.0, 0.0, 2.0), yaw: 0.0, velocity: Vec3::ZERO, half: Vec3::splat(0.3) };
        let id = world.spawn((body, Motion::Free, Mine::default())).id();
        (world, id)
    }

    fn run(world: &mut World, frames: usize) {
        for _ in 0..frames {
            world.run_system_once(sit).unwrap();
        }
    }

    fn set_seat(world: &mut World, id: Entity, seat: Option<Seat>) {
        world.get_mut::<Mine>(id).unwrap().seat = seat;
    }

    fn state(world: &World, id: Entity) -> (Option<Seat>, Option<Glide>, Motion) {
        let m = world.get::<Mine>(id).unwrap();
        (m.sits, m.glide, *world.get::<Motion>(id).unwrap())
    }

    /// 1: a glide from 3.1 to -3.1 rad turns the short way, through pi, not back through zero.
    #[test]
    fn yaw_turns_the_short_way_round() {
        let mut g = Glide { from: Vec2::ZERO, to: Vec2::ZERO, from_yaw: 3.1, to_yaw: -3.1, rising: false, t: 0.0 };
        let mut mid = None;
        let mut last = 0.0;
        for _ in 0..20 {
            let (_, yaw, _) = g.step(0.03);
            if mid.is_none() && g.t >= GLIDE / 2.0 {
                mid = Some(yaw);
            }
            last = yaw;
        }
        // Halfway the body faces backwards (near pi), never near zero: the turn is 0.08 rad, not 6.2.
        let mid = mid.expect("a midway step");
        assert!(mid.abs() > 3.0, "midway yaw {mid} turned the long way");
        assert!((last + 3.1).abs() < 0.01, "ends at -3.1, got {last}");
    }

    /// 2: someone knocked off the bench (motion Free, no seat) loses the seat and the glide, and can sit again.
    #[test]
    fn knocked_off_the_bench_can_sit_again() {
        let (mut world, id) = person();
        set_seat(&mut world, id, Some(seat(Vec2::new(1.0, 2.0), 0.0)));
        run(&mut world, 10);
        assert_eq!(state(&world, id).2, Motion::Guided, "sitting down");
        // Hit hard: the motion turns Free and the seat goes.
        set_seat(&mut world, id, None);
        *world.get_mut::<Motion>(id).unwrap() = Motion::Free;
        run(&mut world, 1);
        let (sits, glide, motion) = state(&world, id);
        assert!(sits.is_none() && glide.is_none(), "stuck: sits {sits:?} glide {glide:?}");
        assert_eq!(motion, Motion::Free);
        // And they can sit down again.
        let again = seat(Vec2::new(4.0, 4.0), 1.0);
        set_seat(&mut world, id, Some(again));
        run(&mut world, 10);
        let (sits, glide, motion) = state(&world, id);
        assert_eq!(sits, Some(again));
        assert!(glide.is_none(), "glide finished after 1 s");
        assert_eq!(motion, Motion::Guided);
        let body = world.get::<Body>(id).unwrap();
        assert!((flat(body.at) - again.at).length() < 0.01, "on the seat, at {:?}", body.at);
    }

    /// 3: a new seat given while getting up starts a new glide from where the body is, not the old rise to the end.
    #[test]
    fn new_seat_while_rising_starts_from_where_the_body_is() {
        let (mut world, id) = person();
        let first = seat(Vec2::new(1.0, 2.0), 0.0);
        set_seat(&mut world, id, Some(first));
        run(&mut world, 10);
        // Getting up: the rise starts from the seat.
        set_seat(&mut world, id, None);
        run(&mut world, 2);
        let risen_from = world.get::<Body>(id).unwrap().at;
        let (_, glide, _) = state(&world, id);
        assert!(glide.is_some_and(|g| g.rising), "rising now");
        // A new seat is given half way up.
        let second = seat(Vec2::new(5.0, 5.0), 2.0);
        set_seat(&mut world, id, Some(second));
        run(&mut world, 1);
        let (sits, glide, motion) = state(&world, id);
        let g = glide.expect("a new glide");
        assert!(!g.rising, "the rise was stopped");
        assert_eq!(g.to, second.at);
        assert!((g.from - flat(risen_from)).length() < 0.1, "starts from {:?}, body at {risen_from:?}", g.from);
        assert_eq!(sits, Some(second));
        assert_eq!(motion, Motion::Guided);
        run(&mut world, 10);
        let body = world.get::<Body>(id).unwrap();
        assert!((flat(body.at) - second.at).length() < 0.01, "ends on the new seat, at {:?}", body.at);
        assert!(state(&world, id).1.is_none());
    }

    /// 0.6 s rise: the body is at its standing spot, within a decimetre, when it becomes free, and it does not move before that
    /// (the mind walks on from that spot, so it must not be ahead of the body).
    #[test]
    fn rising_ends_within_a_decimetre_of_the_standing_spot() {
        let (mut world, id) = person();
        let sitting = seat(Vec2::new(1.0, 2.0), 0.0);
        set_seat(&mut world, id, Some(sitting));
        run(&mut world, 10);
        set_seat(&mut world, id, None);
        let mut frames = 0;
        while state(&world, id).2 == Motion::Guided && frames < 20 {
            run(&mut world, 1);
            frames += 1;
            assert_eq!(world.get::<Body>(id).unwrap().velocity, Vec3::ZERO, "the body is still while it rises");
        }
        assert_eq!(state(&world, id).2, Motion::Free);
        let body = world.get::<Body>(id).unwrap();
        assert!(flat(body.at).distance(sitting.up) < 0.1, "at {:?}, standing spot {:?}", body.at, sitting.up);
        assert!(frames >= 6, "rose in {frames} frames of 0.1 s: 0.6 s");
    }
}
