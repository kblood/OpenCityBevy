//! Joins the rules to the game through `oc-contract`.
//!
//! Every traffic car is an [`Auto`]. In its lane it is `Guided`: [`Street`] drives it and we write its `Body`. A hard hit
//! makes it `Free`; then its driver decides what to do, and drives it back with `Pedals`, or leaves it.

use crate::{
    dice::Dice,
    fleet::{self, MODELS, PAINTS},
    graph::Graph,
    pilot::{Pilot, Pose},
    signals::Pole,
    street::{Event, Kind, Street, Thing},
    temper::{AfterCrash, Fright, Rest, Wear, after_crash, at_gun},
    wants::{CallWalk, ClosedStreet, PEOPLE, Signals, TRAFFIC},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use glam::Vec2;
use oc_contract::*;

/// Traffic cars round the player.
const CARS: usize = 26;
const ACTIVE: usize = 3;
/// Shots this near to a car are meant for its driver.
const CLOSE: f32 = 14.0;
const ANGRY_SECONDS: f64 = 4.5;
const MAX_LEFT: usize = 6;

pub struct TrafficPlugin;
impl Plugin for TrafficPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Signals>()
            .init_resource::<ClosedStreet>()
            .add_message::<CallWalk>()
            .add_systems(Update, open.in_set(Phase::Think).run_if(resource_exists::<Town>).before(see))
            .add_systems(Update, (see, think, fill).chain().in_set(Phase::Think).run_if(resource_exists::<Traffic>))
            .add_systems(Update, place.in_set(Phase::Move).run_if(resource_exists::<Traffic>))
            .add_systems(Update, (hear, crash).chain().in_set(Phase::React).run_if(resource_exists::<Traffic>));
    }
}

/// What an auto is doing.
#[derive(Clone, Copy, Debug)]
enum State {
    /// In its lane, as this car of the [`Street`].
    Lane(u32),
    /// Hit, and still rolling.
    Loose(Rest),
    /// The driver stands beside it and shakes a fist, until then.
    Angry { until: f64 },
    /// The driver gets back in.
    GetsIn { since: f64 },
    /// Drives back to its lane.
    Back(Pilot),
    /// Nobody will drive it again.
    Left { since: f64 },
}

#[derive(Clone, Debug)]
struct Auto {
    car: Entity,
    driver: Option<Entity>,
    model: usize,
    state: State,
    fright: Option<(Fright, f64)>,
    wear: Wear,
    /// The last hit: how hard, and was it the player.
    hit: (f32, bool),
    /// Core has made the car.
    made: bool,
    asked: f64,
    horn_until: f64,
    y: f32,
}

#[derive(Resource)]
pub struct Traffic {
    pub street: Street,
    autos: Vec<Auto>,
    dice: Dice,
    fill_at: f64,
    /// Both ends of the crossings with lights: the junction's place in [`Signals`], and the axis.
    kerbs: Vec<(Vec2, usize, usize)>,
    // What `see` found for this frame.
    things: Vec<Thing>,
    walkers: Vec<(usize, usize)>,
    player: Option<Vec3>,
    on_foot: bool,
}
impl Traffic {
    /// The traffic of a city: its graph, and its corner poles for the lamps.
    pub fn new(graph: Graph, poles: &[Pole], seed: u64) -> Traffic {
        let street = Street::new(graph, poles, seed);
        let kerbs = street
            .graph
            .crossings
            .iter()
            .filter_map(|c| {
                let id = &street.graph.junctions[c.junction?].id;
                let j = street.lights.shown.junctions.iter().position(|j| j.id == *id)?;
                Some([(c.a, j, c.along as usize), (c.b, j, c.along as usize)])
            })
            .flatten()
            .collect();
        Traffic {
            street,
            autos: vec![],
            dice: Dice(seed ^ 0x51),
            fill_at: 0.0,
            kerbs,
            things: vec![],
            walkers: vec![],
            player: None,
            on_foot: true,
        }
    }
    /// How many cars drive in the lanes now.
    pub fn driving(&self) -> usize {
        self.street.cars.len()
    }
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
fn ahead(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}

/// Reads the lanes once the city is there.
fn open(mut commands: Commands, town: Res<Town>, old: Option<Res<Traffic>>, mut signals: ResMut<Signals>) {
    if old.is_some() {
        return;
    }
    let file = town.folder.join("graph.json");
    let graph = std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| Graph::read(&t));
    let graph = graph.unwrap_or_else(|e| {
        warn!("no traffic: {e}");
        Graph::default()
    });
    let poles: Vec<Pole> = town
        .city
        .tiles
        .iter()
        .flat_map(|t| &t.signal_poles)
        .map(|p| Pole { junction: p.intersection.clone(), foot: Vec2::new(p.x, p.z), arm: Vec2::new(p.dx, p.dz) })
        .collect();
    let traffic = Traffic::new(graph, &poles, 7);
    *signals = traffic.street.lights.shown.clone();
    commands.insert_resource(traffic);
}

type OnStreet = Or<(With<Vehicle>, With<Person>)>;
type Seen<'a> = (Entity, &'a Body, Option<&'a Vehicle>, Option<&'a Person>, Has<Player>, Option<&'a Seated>);

/// Everything on the street that is not driven by us in its lane.
fn see(
    mut traffic: ResMut<Traffic>,
    bodies: Query<Seen, OnStreet>,
    view: Option<Res<View>>,
    mut calls: MessageReader<CallWalk>,
    shut: Res<ClosedStreet>,
) {
    let t = &mut *traffic;
    t.street.shut = shut.0;
    t.things.clear();
    t.walkers.clear();
    let player = bodies.iter().find(|b| b.4);
    t.on_foot = player.is_none_or(|p| p.5.is_none());
    t.player = player.map(|p| p.1.at).or(view.map(|v| v.eye));
    let ride = player.and_then(|p| p.5).map(|s| s.car);
    let centre = t.player.map(flat).unwrap_or_default();
    for (entity, body, vehicle, person, is_player, seated) in &bodies {
        let at = flat(body.at);
        if at.distance_squared(centre) > 220.0 * 220.0 || (person.is_some() && seated.is_some()) {
            continue;
        }
        if t.autos.iter().any(|a| a.car == entity && matches!(a.state, State::Lane(_))) {
            continue;
        }
        let kind = match vehicle {
            Some(v) if v.keeper == Keeper::Player || ride == Some(entity) => Kind::PlayerCar,
            Some(_) => Kind::Car,
            None if is_player => Kind::Player,
            None => Kind::Walker,
        };
        let person = vehicle.is_none();
        t.things.push(Thing {
            id: entity.to_bits(),
            kind,
            at,
            forward: ahead(body.yaw),
            half: if person { Vec2::splat(0.3) } else { Vec2::new(body.half.x, body.half.z).max(Vec2::splat(0.3)) },
            velocity: flat(body.velocity),
            siren: vehicle.is_some_and(|v| v.siren),
            on_road: !person || body.at.y < 0.1,
        });
        if person && body.velocity.length_squared() < 0.25 && body.at.y > 0.1 {
            let near = t.kerbs.iter().filter(|k| k.0.distance_squared(at) < 2.2 * 2.2);
            t.walkers.extend(near.map(|k| (k.1, k.2)));
        }
    }
    for call in calls.read() {
        let j = t.street.lights.shown.junctions.iter().position(|j| j.id == call.junction);
        t.walkers.extend(j.map(|j| (j, call.along as usize)));
    }
}

#[derive(SystemParam)]
struct Out<'w> {
    get_in: MessageWriter<'w, GetIn>,
    get_out: MessageWriter<'w, GetOut>,
    release: MessageWriter<'w, Release>,
    alarm: MessageWriter<'w, Alarm>,
    say: MessageWriter<'w, Say>,
}

type CarParts<'a> = (&'a Body, &'a mut Vehicle, &'a mut Motion, Option<&'a mut Pedals>);
type PersonParts<'a> = (&'a Body, Option<&'a mut Act>, Option<&'a mut Walk>, Has<Seated>, Has<Dead>);

/// Steps the traffic and the minds of its drivers.
fn think(
    mut traffic: ResMut<Traffic>,
    mut signals: ResMut<Signals>,
    (clock, weather, town): (Res<Clock>, Option<Res<Weather>>, Res<Town>),
    mut cars: Query<CarParts, With<Vehicle>>,
    mut people: Query<PersonParts, (With<Person>, Without<Vehicle>)>,
    mut out: Out,
) {
    let (now, dt) = (clock.seconds, clock.dt);
    if dt <= 0.0 {
        return;
    }
    let t = &mut *traffic;
    // Cars that core has let go, or that are gone, leave the lanes before anybody plans round them.
    let mut gone = vec![];
    for a in &mut t.autos {
        match cars.get(a.car) {
            Ok((body, _, motion, _)) => {
                a.made = true;
                if let State::Lane(id) = a.state
                    && *motion != Motion::Guided
                {
                    t.street.take(id);
                    a.state = State::Loose(Rest::default());
                    a.y = body.at.y;
                }
            }
            Err(_) if a.made => gone.push(a.car),
            Err(_) => {}
        }
        if a.driver.is_some_and(|d| people.get(d).is_ok_and(|p| p.4)) {
            // Dead at the wheel: the car stays where it is.
            a.driver = None;
        }
    }
    for car in gone {
        forget(t, car);
    }
    t.street.step(dt, &t.things, &t.walkers);
    for (shown, new) in signals.bypass_change_detection().junctions.iter_mut().zip(&t.street.lights.shown.junctions) {
        (shown.lamps, shown.walk) = (new.lamps, new.walk);
    }
    for event in t.street.events.clone() {
        if let Event::Honk(id) = event
            && let Some(a) = t.autos.iter_mut().find(|a| matches!(a.state, State::Lane(l) if l == id))
        {
            a.horn_until = now + 0.7;
            let at = t.street.car(id).map_or(Vec2::ZERO, |c| c.at);
            out.alarm.write(Alarm { at: Vec3::new(at.x, a.y + 1.0, at.y), kind: AlarmKind::Horn, by: Some(a.car), reach: 35.0 });
        }
    }

    let dark = clock.hour < 6.5 || clock.hour > 19.0 || weather.is_some_and(|w| w.rain > 0.3 || w.fog > 0.4);
    let player = t.player;
    let Traffic { street, autos, dice, things, on_foot, .. } = t;
    for a in autos.iter_mut() {
        let Ok((body, mut vehicle, mut motion, mut pedals)) = cars.get_mut(a.car) else { continue };
        let to_player = player.map_or(f32::MAX, |p| p.distance(body.at));
        let speed = flat(body.velocity).dot(ahead(body.yaw));
        let seated = a.driver.is_some_and(|d| people.get(d).is_ok_and(|p| p.3));
        let mut blinker = 0;
        let mut controls = crate::pilot::Controls { handbrake: true, ..Default::default() };

        // The driver takes the seat as soon as both are there.
        if let Some(d) = a.driver
            && !seated
            && matches!(a.state, State::Lane(_) | State::GetsIn { .. })
            && vehicle.seats[0].is_none()
            && now >= a.asked
            && people.contains(d)
        {
            a.asked = now + 1.0;
            out.get_in.write(GetIn { who: d, car: a.car, seat: 0, force: false });
        }

        let mut leave = false;
        match &mut a.state {
            State::Lane(id) => {
                let id = *id;
                blinker = street.car(id).map_or(0, |c| c.blinker);
                if let Some((fright, since)) = a.fright {
                    match fright {
                        Fright::HandsUp => {
                            street.halt(id, 3.0);
                            act(&mut people, a.driver, Act::HandsUp);
                            if *on_foot && to_player < 2.4 && speed.abs() < 0.5 {
                                a.fright = Some((Fright::BailOut, now));
                            } else if now - since > 10.0 && to_player > 9.0 {
                                act(&mut people, a.driver, Act::Sit);
                                a.fright = None;
                                street.flee(id, player.map_or(Vec2::ZERO, flat), 12.0, 6.0);
                            }
                        }
                        Fright::BailOut => {
                            street.halt(id, 3.0);
                            leave = speed.abs() < 0.5 && now - since > 0.25;
                        }
                        Fright::FloorIt => a.fright = None,
                    }
                }
                if leave {
                    street.take(id);
                    *motion = Motion::Free;
                }
                leave |= vehicle.on_fire;
                if vehicle.on_fire && street.take(id).is_some() {
                    *motion = Motion::Free;
                }
            }
            State::Loose(rest) => {
                blinker = 2;
                if rest.step(dt, body.velocity.length()) {
                    let after = after_crash(dice.unit(), a.hit.0, a.hit.1);
                    a.hit = (0.0, false);
                    if a.wear.wreck() || vehicle.shape < 0.25 || vehicle.on_fire || !seated || after == AfterCrash::RunAway {
                        leave = true;
                    } else if after == AfterCrash::Angry && *on_foot && to_player < 30.0 {
                        if let Some(d) = a.driver {
                            out.get_out.write(GetOut { who: d, dive: false });
                        }
                        a.horn_until = now + 0.8;
                        a.state = State::Angry { until: now + 1.5 + ANGRY_SECONDS };
                    } else {
                        a.horn_until = now + 0.6;
                        a.state = State::Back(Pilot::default());
                    }
                }
            }
            State::Angry { until } => {
                blinker = 2;
                if let Some(d) = a.driver
                    && !seated
                    && let (Some(p), Ok((at, act, walk, ..))) = (player, people.get_mut(d))
                {
                    if let Some(mut walk) = walk {
                        *walk = Walk { face: Some((p.x - at.at.x).atan2(p.z - at.at.z)), ..Walk::default() };
                    }
                    if let Some(mut act) = act
                        && *act != Act::Talk
                    {
                        *act = Act::Talk;
                        let lines = ["Are you blind?", "Look at my car!", "Who taught you to drive?", "You pay for that!"];
                        let text = lines[dice.below(lines.len())].into();
                        out.say.write(Say { who: "Driver".into(), text, seconds: 2.5 });
                    }
                }
                if now >= *until || to_player > 40.0 {
                    act(&mut people, a.driver, Act::Move);
                    a.state = State::GetsIn { since: now };
                }
            }
            State::GetsIn { since } => {
                blinker = 2;
                if seated {
                    a.state = State::Back(Pilot::default());
                } else if now - *since > 12.0 {
                    leave = true;
                }
            }
            State::Back(pilot) => {
                let (at, forward) = (flat(body.at), ahead(body.yaw));
                let half = Vec2::new(body.half.x, body.half.z) + 0.15;
                let me = a.car.to_bits();
                let free = |p: Vec2| {
                    let side = Vec2::new(forward.y, -forward.x);
                    let plan = (p, side, forward, half);
                    town.solids.rect_contact(p, forward, half, body.at.y + 0.35, body.at.y + 1.4).is_none()
                        && !things.iter().filter(|o| o.id != me && o.at.distance_squared(p) < 144.0).any(|o| {
                            let theirs = (o.at, Vec2::new(o.forward.y, -o.forward.x), o.forward, o.half);
                            oc_city::collide::rects(plan, theirs).is_some()
                        })
                        && !street.cars.iter().filter(|o| o.at.distance_squared(p) < 144.0).any(|o| {
                            let theirs = (o.at, Vec2::new(o.forward.y, -o.forward.x), o.forward, o.half);
                            oc_city::collide::rects(plan, theirs).is_some()
                        })
                };
                let m = &MODELS[a.model];
                let pose = Pose { at, forward, speed, half_length: m.half.1, wheelbase: m.wheelbase };
                controls = pilot.step(&street.graph, pose, dt, &free);
                if !seated || vehicle.on_fire || pilot.time > 30.0 {
                    leave = true;
                } else if speed > 0.5
                    && let Some(id) = street.put(a.model, at, forward, speed)
                {
                    *motion = Motion::Guided;
                    controls = Default::default();
                    a.state = State::Lane(id);
                } else if *motion == Motion::Still {
                    *motion = Motion::Free;
                }
            }
            State::Left { since } => {
                blinker = if a.wear.wreck() { 2 } else { 0 };
                if vehicle.seats[0].is_some() {
                    // Somebody drives it now; the pedals are theirs.
                    *since = now;
                    continue;
                }
            }
        }
        if leave {
            if let Some(d) = a.driver.take() {
                act(&mut people, Some(d), Act::Move);
                out.get_out.write(GetOut { who: d, dive: false });
                out.release.write(Release { entity: d, to: PEOPLE });
            }
            a.fright = None;
            a.state = State::Left { since: now };
            vehicle.keeper = Keeper::Nobody;
        }
        if !matches!(a.state, State::Lane(_))
            && let Some(pedals) = &mut pedals
        {
            **pedals = Pedals { drive: controls.drive, steer: controls.steer, handbrake: controls.handbrake };
        }
        let horn = now < a.horn_until;
        let lights = dark && !matches!(a.state, State::Left { .. });
        if vehicle.blinker != blinker || vehicle.horn != horn || vehicle.lights != lights {
            (vehicle.blinker, vehicle.horn, vehicle.lights) = (blinker, horn, lights);
        }
    }
}

fn act(people: &mut Query<PersonParts, (With<Person>, Without<Vehicle>)>, who: Option<Entity>, want: Act) {
    if let Some(who) = who
        && let Ok((_, Some(mut act), ..)) = people.get_mut(who)
        && *act != want
    {
        *act = want;
    }
}

/// We no longer know this car. Returns its driver.
fn forget(t: &mut Traffic, car: Entity) -> Option<Auto> {
    let i = t.autos.iter().position(|a| a.car == car)?;
    let auto = t.autos.swap_remove(i);
    if let State::Lane(id) = auto.state {
        t.street.take(id);
    }
    Some(auto)
}
fn remove(t: &mut Traffic, commands: &mut Commands, car: Entity) {
    if let Some(auto) = forget(t, car) {
        for e in [Some(auto.car), auto.driver].into_iter().flatten() {
            commands.entity(e).try_despawn();
        }
    }
}

/// Brings cars into the streets round the player where nobody looks, and takes the far ones away.
fn fill(
    mut commands: Commands,
    mut traffic: ResMut<Traffic>,
    clock: Res<Clock>,
    town: Res<Town>,
    view: Option<Res<View>>,
    bodies: Query<&Body, With<Vehicle>>,
    mut make_car: MessageWriter<MakeCar>,
    mut make_person: MessageWriter<MakePerson>,
) {
    let t = &mut *traffic;
    let Some(player) = t.player else { return };
    if clock.dt <= 0.0 || clock.seconds < t.fill_at {
        return;
    }
    t.fill_at = clock.seconds + 0.75;
    let near = flat(player);
    let hidden = |p: Vec2| {
        let far = p.distance(near);
        let Some(view) = &view else { return far > 28.0 };
        let eye = flat(view.eye);
        let to = p - eye;
        let look = flat(view.forward).normalize_or_zero();
        // Behind the camera, too far to tell, or behind a house.
        if far > 122.0 || (far > 28.0 && to.normalize_or_zero().dot(look) < 0.55) {
            return true;
        }
        let ray = Vec3::new(p.x, 1.2, p.y) - view.eye;
        far > 28.0 && town.solids.sweep(view.eye, ray.normalize_or_zero(), ray.length(), 0.1) < ray.length() - 4.0
    };
    for id in t.street.surplus(near, &hidden) {
        if let Some(car) = t.autos.iter().find(|a| matches!(a.state, State::Lane(l) if l == id)).map(|a| a.car) {
            remove(t, &mut commands, car);
        } else {
            t.street.take(id);
        }
    }
    // Cars nobody will drive again go when nobody looks: after a while, and sooner when there are many.
    let left = |a: &&Auto| matches!(a.state, State::Left { .. });
    let mut spare = t.autos.iter().filter(left).count().saturating_sub(MAX_LEFT);
    let mut towed = vec![];
    for a in &t.autos {
        let (State::Left { since }, Ok(body)) = (a.state, bodies.get(a.car)) else { continue };
        let (stood, at) = (clock.seconds - since, flat(body.at));
        let far = at.distance(near);
        if (stood > 15.0 && (far > 90.0 || (far > 30.0 && hidden(at)))) || (spare > 0 && stood > 1.0 && far > 60.0) {
            spare = spare.saturating_sub(1);
            towed.push(a.car);
        }
    }
    for car in towed {
        remove(t, &mut commands, car);
    }
    // At once after the start or a jump across the city, then a few at a time.
    let most = if t.street.cars.len() < 4 { CARS } else { 3 };
    let away = t.autos.iter().filter(|a| !matches!(a.state, State::Lane(_) | State::Left { .. })).count();
    for id in t.street.populate(near, CARS.saturating_sub(away), most, &hidden) {
        let Some(c) = t.street.car(id) else { continue };
        let (car, driver) = (commands.spawn_empty().id(), commands.spawn_empty().id());
        let y = town.solids.ground(c.at, 1.0, 0.2);
        let (at, yaw) = (Vec3::new(c.at.x, y, c.at.y), c.forward.x.atan2(c.forward.y));
        let model = c.model;
        make_car.write(MakeCar {
            entity: car,
            owner: TRAFFIC,
            model: MODELS[model].id.into(),
            paint: PAINTS[t.dice.below(PAINTS.len())],
            keeper: Keeper::Civilian,
            at,
            yaw,
            motion: Motion::Guided,
        });
        make_person.write(MakePerson { entity: driver, owner: TRAFFIC, role: Role::Civilian, seed: t.dice.roll(), at, yaw });
        t.autos.push(Auto { y, ..auto(car, Some(driver), model, State::Lane(id)) });
    }
}
fn auto(car: Entity, driver: Option<Entity>, model: usize, state: State) -> Auto {
    Auto {
        car,
        driver,
        model,
        state,
        fright: None,
        wear: Wear::default(),
        hit: (0.0, false),
        made: false,
        asked: 0.0,
        horn_until: 0.0,
        y: 0.0,
    }
}

/// Writes where the guided cars are.
fn place(mut traffic: ResMut<Traffic>, clock: Res<Clock>, town: Res<Town>, mut cars: Query<(&mut Body, &Motion), With<Vehicle>>) {
    if clock.dt <= 0.0 {
        return;
    }
    let Traffic { street, autos, .. } = &mut *traffic;
    for a in autos {
        let State::Lane(id) = a.state else { continue };
        if let (Some(c), Ok((mut body, Motion::Guided))) = (street.car(id), cars.get_mut(a.car)) {
            a.y = town.solids.ground(c.at, a.y + 0.6, 0.2);
            body.at = Vec3::new(c.at.x, a.y, c.at.y);
            body.yaw = c.forward.x.atan2(c.forward.y);
            body.velocity = Vec3::new(c.forward.x, 0.0, c.forward.y) * c.speed;
        }
    }
}

/// Shots, thefts and cars that change hands.
fn hear(
    mut traffic: ResMut<Traffic>,
    clock: Res<Clock>,
    vehicles: Query<&Vehicle>,
    seated: Query<&Seated>,
    mut alarms: MessageReader<Alarm>,
    mut got_in: MessageReader<GotIn>,
    mut releases: ParamSet<(MessageReader<Release>, MessageWriter<Release>)>,
) {
    let t = &mut *traffic;
    let now = clock.seconds;
    let heard: Vec<Release> = releases.p0().read().copied().collect();
    let mut release = releases.p1();
    for r in heard {
        if r.to == TRAFFIC {
            // A car handed to us: its driver takes it to a lane.
            if let Ok(v) = vehicles.get(r.entity)
                && v.seats[0].is_some()
                && !t.autos.iter().any(|a| a.car == r.entity)
            {
                t.autos.push(auto(r.entity, v.seats[0], fleet::find(&v.model), State::Back(Pilot::default())));
            }
            continue;
        }
        if let Some(a) = t.autos.iter_mut().find(|a| a.driver == Some(r.entity)) {
            a.driver = None;
        }
        if let Some(a) = forget(t, r.entity)
            && let Some(driver) = a.driver
        {
            // One who still sits in it goes with the car; one who was pulled out runs.
            let to = if seated.get(driver).is_ok_and(|s| s.car == a.car) { r.to } else { PEOPLE };
            release.write(Release { entity: driver, to });
        }
    }
    for g in got_in.read().filter(|g| g.seat == 0) {
        let Some(i) = t.autos.iter().position(|a| a.car == g.car && a.driver != Some(g.who)) else { continue };
        if let State::Lane(id) = t.autos[i].state {
            t.street.take(id);
        }
        let a = &mut t.autos[i];
        (a.state, a.fright) = (State::Left { since: now }, None);
        if let Some(driver) = a.driver.take() {
            release.write(Release { entity: driver, to: PEOPLE });
        }
    }
    for alarm in alarms.read() {
        let near = match alarm.kind {
            AlarmKind::Gunshot | AlarmKind::Blast => CLOSE,
            AlarmKind::WeaponDrawn => 7.0,
            _ => continue,
        };
        let from = flat(alarm.at);
        // Somebody on foot can walk up to a driver; shots from a car only scare.
        let on_foot = alarm.by.is_none_or(|by| seated.get(by).is_err()) && alarm.kind != AlarmKind::Blast;
        for i in 0..t.autos.len() {
            let State::Lane(id) = t.autos[i].state else { continue };
            let Some(at) = t.street.car(id).map(|c| c.at) else { continue };
            let far = at.distance(from);
            if t.autos[i].fright.is_some() || alarm.by == Some(t.autos[i].car) || t.autos[i].driver.is_none() {
                continue;
            }
            let active = t.autos.iter().filter(|a| a.fright.is_some()).count();
            if far < near && on_foot && active < ACTIVE {
                match at_gun(t.dice.unit()) {
                    Fright::FloorIt => t.street.flee(id, from, 12.0, 6.0),
                    fright => t.autos[i].fright = Some((fright, now)),
                }
            } else if alarm.kind != AlarmKind::WeaponDrawn && far < alarm.reach.min(60.0) {
                t.street.flee(id, from, 12.0, 6.0);
            }
        }
    }
}

/// Hits: how much they wear a car, and a light touch that only stops it for a moment.
fn crash(mut traffic: ResMut<Traffic>, clock: Res<Clock>, cars: Query<(&Motion, &Vehicle)>, mut crashes: MessageReader<Crash>) {
    let t = &mut *traffic;
    for c in crashes.read() {
        for (mine, other) in [(Some(c.car), c.other), (c.other, Some(c.car))] {
            let Some(a) = t.autos.iter_mut().find(|a| Some(a.car) == mine) else { continue };
            let by_player = other.is_some_and(|o| cars.get(o).is_ok_and(|v| v.1.keeper == Keeper::Player));
            // Two cars share a blow; a wall gives all of it back.
            a.wear.hit(if other.is_some() { c.speed * 0.6 } else { c.speed });
            if c.speed > a.hit.0 || by_player {
                a.hit = (c.speed.max(a.hit.0), by_player || a.hit.1);
            }
            let guided = cars.get(a.car).is_ok_and(|m| *m.0 == Motion::Guided);
            if let State::Lane(id) = a.state
                && guided
                && c.speed > 1.0
            {
                t.street.halt(id, 1.5);
                a.horn_until = clock.seconds + 0.6;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_town;
    use std::sync::Arc;

    /// The parts of core this needs: makes what is asked for, and seats who asks.
    fn core(
        mut commands: Commands,
        mut cars: MessageReader<MakeCar>,
        mut people: MessageReader<MakePerson>,
        mut get_in: MessageReader<GetIn>,
        mut vehicles: Query<&mut Vehicle>,
    ) {
        for m in cars.read() {
            let half = MODELS[fleet::find(&m.model)].half;
            let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(half.0, 0.7, half.1), ..Body::default() };
            let vehicle = Vehicle { model: m.model.clone(), keeper: m.keeper, shape: 1.0, ..Vehicle::default() };
            commands.entity(m.entity).insert((body, vehicle, m.motion, Pedals::default(), Owner(m.owner)));
        }
        for m in people.read() {
            let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(0.3, 0.9, 0.3), ..Body::default() };
            let person = Person { role: m.role, seed: m.seed };
            commands.entity(m.entity).insert((body, person, Act::Move, Walk::default(), Owner(m.owner)));
        }
        for g in get_in.read() {
            if let Ok(mut v) = vehicles.get_mut(g.car) {
                v.seats[0] = Some(g.who);
                commands.entity(g.who).insert(Seated { car: g.car, seat: 0 });
            }
        }
    }

    fn game() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain());
        app.add_message::<MakeCar>().add_message::<MakePerson>().add_message::<GetIn>().add_message::<GetOut>();
        app.add_message::<Release>().add_message::<Alarm>().add_message::<Say>().add_message::<GotIn>();
        app.add_message::<Crash>();
        let city = oc_city::export::City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town {
            city: Arc::new(city),
            solids: Arc::new(oc_city::collide::World::from_boxes(vec![])),
            folder: "none".into(),
        });
        app.insert_resource(Traffic::new(test_town::grid(), &[], 3));
        app.insert_resource(Clock { dt: 0.05, hour: 22.0, ..Clock::default() });
        app.world_mut().spawn((
            Player,
            Person { role: Role::Player, seed: 0 },
            Body { at: Vec3::new(30.0, 0.16, 30.0), half: Vec3::new(0.3, 0.9, 0.3), ..Body::default() },
        ));
        app.add_plugins(TrafficPlugin).add_systems(Update, core.in_set(Phase::Contact));
        app
    }
    fn run(app: &mut App, seconds: f32) {
        for _ in 0..(seconds / 0.05) as usize {
            app.world_mut().resource_mut::<Clock>().seconds += 0.05;
            app.update();
        }
    }
    fn ours(app: &mut App) -> Vec<(Entity, Body, Motion, Vehicle)> {
        let mut q = app.world_mut().query::<(Entity, &Body, &Motion, &Vehicle, &Owner)>();
        let all = q.iter(app.world()).filter(|c| c.4.0 == TRAFFIC);
        all.map(|c| (c.0, *c.1, *c.2, c.3.clone())).collect()
    }

    #[test]
    fn cars_come_with_drivers_and_drive_with_lights_at_night() {
        let mut app = game();
        run(&mut app, 8.0);
        let before = ours(&mut app);
        assert!(before.len() > 8, "{} cars", before.len());
        assert!(before.iter().all(|c| c.3.seats[0].is_some() && c.3.lights && c.2 == Motion::Guided));
        run(&mut app, 8.0);
        let after = ours(&mut app);
        let moved = before.iter().filter(|b| after.iter().any(|a| a.0 == b.0 && a.1.at.distance(b.1.at) > 5.0)).count();
        assert!(moved * 2 > before.len(), "{moved} of {} moved", before.len());
    }

    #[test]
    fn a_hit_car_is_let_go_and_a_released_one_is_forgotten() {
        let mut app = game();
        run(&mut app, 4.0);
        let cars = ours(&mut app);
        let (hit, stolen) = (cars[0].0, cars[1].0);
        *app.world_mut().get_mut::<Motion>(hit).unwrap() = Motion::Free;
        app.world_mut().get_mut::<Body>(hit).unwrap().velocity = Vec3::ZERO;
        app.world_mut().write_message(Crash { car: hit, other: None, speed: 25.0, at: cars[0].1.at });
        app.world_mut().write_message(Release { entity: stolen, to: "somebody" });
        run(&mut app, 0.1);
        let t = app.world().resource::<Traffic>();
        assert!(t.autos.iter().any(|a| a.car == hit && matches!(a.state, State::Loose(_))));
        assert!(!t.autos.iter().any(|a| a.car == stolen));
        run(&mut app, 1.0);
        // A wreck: the driver has left it to stand there.
        let t = app.world().resource::<Traffic>();
        let wreck = t.autos.iter().find(|a| a.car == hit).unwrap();
        assert!(matches!(wreck.state, State::Left { .. }) && wreck.driver.is_none());
        assert!(!t.autos.iter().any(|a| a.car == stolen));
        assert!(app.world().get::<Pedals>(hit).unwrap().handbrake);
        assert_eq!(app.world().get::<Vehicle>(hit).unwrap().blinker, 2);
    }

    #[test]
    fn a_shot_close_by_frightens_drivers() {
        let mut app = game();
        run(&mut app, 4.0);
        let car = ours(&mut app)[0].clone();
        app.world_mut().write_message(Alarm { at: car.1.at, kind: AlarmKind::Gunshot, by: None, reach: 80.0 });
        app.update();
        let now = app.world().resource::<Clock>().seconds;
        let t = app.world().resource::<Traffic>();
        let a = t.autos.iter().find(|a| a.car == car.0).unwrap();
        let State::Lane(id) = a.state else { panic!("it left its lane") };
        assert!(a.fright.is_some_and(|f| f.1 == now) || t.street.flees(id));
    }
}
