//! The whole plugin in a made-up city of one block, with a small stand-in for core.

use super::*;
use crate::{
    roads::tests::block,
    wants::{Aid, Bar, Cared, Fetches, Kneels, Nozzle, Overturned, Patient, Shove, StepAside, Stretcher},
};
use oc_city::export::City;
use oc_contract::{
    Act, Action, Body, Clock, Dead, Died, Fired, Harm, Health, Hurt, Owner, Pedals, Person, Player, Pressed, Seated, Vehicle, View, Walk,
    Wallet,
};
use std::sync::Arc;

/// What core does, as far as we notice.
fn stand_in(
    mut commands: Commands,
    mut clock: ResMut<Clock>,
    mut news: ParamSet<(MessageReader<MakePerson>, MessageReader<MakeCar>, MessageReader<GetIn>, MessageReader<GetOut>)>,
    mut release: MessageReader<Release>,
    mut cars: Query<(&Body, &mut Vehicle), Without<Person>>,
    mut people: Query<(Entity, &mut Body, &Walk, Option<&Seated>, Has<Dead>), With<Person>>,
) {
    (clock.dt, clock.seconds) = (0.05, clock.seconds + 0.05);
    for m in release.read() {
        commands.entity(m.entity).try_insert(Owner(m.to));
    }
    for m in news.p0().read() {
        commands.entity(m.entity).try_insert(person(m.role, m.owner, m.at));
    }
    for m in news.p1().read() {
        let kind = crate::service::KINDS.iter().find(|k| k.model == m.model).unwrap();
        commands.entity(m.entity).try_insert(car(&m.model, m.owner, m.keeper, m.at, m.yaw, kind.half, 1.0, m.motion));
    }
    for m in news.p2().read().copied().collect::<Vec<_>>() {
        if let Ok((_, mut car)) = cars.get_mut(m.car)
            && car.seats[m.seat as usize].is_none()
        {
            assert!(!m.force, "that would take the car away from ourselves");
            car.seats[m.seat as usize] = Some(m.who);
            commands.entity(m.who).insert(Seated { car: m.car, seat: m.seat });
        }
    }
    for m in news.p3().read().copied().collect::<Vec<_>>() {
        let Ok((_, mut body, _, Some(seated), _)) = people.get_mut(m.who) else { continue };
        let Ok((car, mut vehicle)) = cars.get_mut(seated.car) else { continue };
        vehicle.seats[seated.seat as usize] = None;
        let side = if seated.seat.is_multiple_of(2) { -2.0 } else { 2.0 };
        let out = crate::right(car.yaw) * side + crate::ahead(car.yaw) * 2.0;
        body.at = car.at + Vec3::new(out.x, 0.0, out.y);
        commands.entity(m.who).remove::<Seated>();
    }
    for (_, mut body, walk, seated, dead) in &mut people {
        if seated.is_some() || dead {
            continue;
        }
        body.velocity = Vec3::new(walk.way.x, 0.0, walk.way.y) * walk.speed;
        let step = body.velocity * 0.05;
        body.at += step;
        if walk.way.length() > 0.1 || walk.face.is_some() {
            body.yaw = walk.face.unwrap_or(crate::yaw_of(walk.way));
        }
    }
}

fn person(role: Role, owner: &'static str, at: Vec3) -> impl Bundle {
    let body = Body { at, yaw: 0.0, velocity: Vec3::ZERO, half: Vec3::new(0.3, 0.9, 0.3) };
    (body, Person { role, seed: 1 }, Walk::default(), Act::Move, Owner(owner), Health { now: 100.0, full: 100.0, armour: 0.0 })
}
fn car(
    model: &str,
    owner: &'static str,
    keeper: Keeper,
    at: Vec3,
    yaw: f32,
    half: Vec2,
    shape: f32,
    motion: Motion,
) -> impl Bundle + use<> {
    let vehicle = Vehicle { model: model.into(), keeper, shape, ..Vehicle::default() };
    (Body { at, yaw, velocity: Vec3::ZERO, half: Vec3::new(half.x, 1.0, half.y) }, vehicle, motion, Pedals::default(), Owner(owner))
}

struct Game {
    app: App,
    me: Entity,
    shoved: Vec<Entity>,
    paid: i64,
    healed: u32,
    cared: Vec<Aid>,
}
/// The player stands beside the road here, looking into the block.
const HERE: Vec3 = Vec3::new(0.0, 0.0, -94.0);
const EAST: f32 = std::f32::consts::FRAC_PI_2;

impl Game {
    fn new() -> Game {
        let mut app = App::new();
        app.configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain());
        app.add_message::<MakePerson>().add_message::<MakeCar>().add_message::<GetIn>().add_message::<GetOut>().add_message::<Release>();
        app.add_message::<GiveWeapon>().add_message::<Pay>().add_message::<Say>().add_message::<PlaySound>().add_message::<Effect>();
        app.add_message::<Alarm>().add_message::<Fired>().add_message::<Died>().add_message::<Hurt>();
        app.insert_resource(Clock { hour: 12.0, ..Clock::default() }).init_resource::<Pressed>();
        app.insert_resource(Wallet { cash: 500, ..default() });
        app.insert_resource(View { eye: Vec3::new(0.0, 2.0, -97.0), forward: Vec3::Z });
        let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(vec![])), folder: "none".into() });
        app.add_plugins(RescuePlugin).add_systems(Update, stand_in.in_set(Phase::Move));
        let mut rescue = app.world_mut().resource_mut::<Rescue>();
        (rescue.roads, rescue.loaded) = (roads::Roads::parse(&block()).unwrap(), true);
        let me = app.world_mut().spawn((person(Role::Player, "core", HERE), Player)).id();
        Game { app, me, shoved: vec![], paid: 0, healed: 0, cared: vec![] }
    }
    fn put(&mut self, role: Role, x: f32, z: f32) -> Entity {
        self.app.world_mut().spawn(person(role, PEOPLE, Vec3::new(x, 0.0, z))).id()
    }
    /// Somebody who lies there, and the news of it.
    fn body(&mut self, role: Role, x: f32, z: f32) -> Entity {
        let who = self.put(role, x, z);
        self.app.world_mut().entity_mut(who).insert((Dead { since: 0.0, by: None }, Act::Limp));
        self.app.world_mut().get_mut::<Health>(who).unwrap().now = 0.0;
        self.app.world_mut().write_message(Died { who, by: None, how: Harm::Fist });
        who
    }
    fn parked(&mut self, owner: &'static str, x: f32, z: f32, shape: f32) -> Entity {
        let half = Vec2::new(0.95, 2.2);
        let car = car("mote_hatch", owner, Keeper::Nobody, Vec3::new(x, 0.0, z), EAST, half, shape, Motion::Still);
        self.app.world_mut().spawn(car).id()
    }
    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / 0.05) as u32 {
            self.app.update();
            let world = self.app.world_mut();
            self.shoved.extend(world.resource_mut::<Messages<Shove>>().drain().map(|s| s.who));
            self.paid += world.resource_mut::<Messages<Pay>>().drain().map(|p| p.amount).sum::<i64>();
            self.healed += world.resource_mut::<Messages<GiveWeapon>>().drain().map(|g| g.rounds).sum::<u32>();
            self.cared.extend(world.resource_mut::<Messages<Cared>>().drain().map(|c| c.what));
        }
    }
    /// Runs until something is so, at most `seconds`. Says whether it came.
    fn until(&mut self, seconds: f32, mut so: impl FnMut(&mut Game) -> bool) -> bool {
        (0..(seconds * 4.0) as u32).any(|_| {
            self.run(0.25);
            so(self)
        })
    }
    fn count<T: Component>(&mut self) -> usize {
        self.app.world_mut().query::<&T>().iter(self.app.world()).count()
    }
    fn units(&mut self) -> Vec<(Need, Duty, Vec2)> {
        let world = self.app.world_mut();
        world.query::<(&Unit, &Body)>().iter(world).map(|(u, b)| (u.kind.need, u.duty, flat(b.at))).collect()
    }
    fn works(&mut self) -> bool {
        self.units().iter().any(|u| u.1 == Duty::Work)
    }
    fn there(&self, who: Entity) -> bool {
        self.app.world().get_entity(who).is_ok()
    }
}

/// Two medics are at a patient who will get up, whatever the dice say about somebody who has lain there for so long.
fn both_kneel(g: &mut Game) -> bool {
    let world = g.app.world_mut();
    for mut unit in world.query::<&mut Unit>().iter_mut(world) {
        if let Work::Care(c) = &mut unit.work {
            c.gets_up();
        }
    }
    g.count::<Kneels>() == 2
}

#[test]
fn an_ambulance_comes_only_after_a_call_and_the_patient_gets_up() {
    let mut g = Game::new();
    let hurt = g.body(Role::Civilian, 12.0, -93.0);
    g.run(20.0);
    assert!(g.units().is_empty(), "nobody saw it");
    g.put(Role::Civilian, 22.0, -90.0);
    g.run(5.0);
    assert!(g.units().is_empty(), "still on the phone");
    g.run(5.0);
    assert_eq!(g.units().iter().map(|u| u.0).collect::<Vec<_>>(), [Need::Medic]);
    assert!(g.until(60.0, both_kneel), "{:?}", g.units());
    assert!(g.until(12.0, |g| g.app.world().get::<Dead>(hurt).is_none()));
    g.run(3.0);
    let world = g.app.world();
    assert_eq!((world.get::<Owner>(hurt).unwrap().0, world.get::<Health>(hurt).unwrap().now), (PEOPLE, 45.0));
    assert!(g.until(150.0, |g| g.units().is_empty()), "it does not go home: {:?}", g.units());
    assert_eq!(g.count::<Hand>(), 0);
}

/// Somebody dead at the wheel of a car that stands in the lane.
fn at_the_wheel(g: &mut Game, keeper: Keeper) -> (Entity, Entity) {
    let hurt = g.body(Role::Civilian, 12.0, -98.0);
    let half = Vec2::new(0.95, 2.2);
    let auto = car("mote_hatch", TRAFFIC, keeper, Vec3::new(12.0, 0.0, -98.0), EAST, half, 1.0, Motion::Free);
    let world = g.app.world_mut();
    let auto = world.spawn(auto).id();
    world.get_mut::<Vehicle>(auto).unwrap().seats[0] = Some(hurt);
    world.entity_mut(hurt).insert((Owner(TRAFFIC), Seated { car: auto, seat: 0 }));
    (hurt, auto)
}

#[test]
fn a_driver_who_died_at_the_wheel_is_lifted_out_and_gets_up_as_one_of_the_crowd() {
    let mut g = Game::new();
    let (hurt, auto) = at_the_wheel(&mut g, Keeper::Civilian);
    g.put(Role::Civilian, 22.0, -90.0);
    assert!(g.until(80.0, both_kneel), "{:?}", g.units());
    assert!(g.app.world().get::<Vehicle>(auto).unwrap().seats[0].is_none() && g.app.world().get::<Seated>(hurt).is_none());
    assert!(g.until(12.0, |g| g.app.world().get::<Dead>(hurt).is_none()));
    g.run(3.0);
    assert_eq!(g.app.world().get::<Owner>(hurt).unwrap().0, PEOPLE);
}

#[test]
fn they_come_for_whom_others_let_go_but_not_for_whom_others_need() {
    for (owner, comes) in [(CORE, true), ("animals", true), ("missions", false)] {
        let mut g = Game::new();
        let hurt = g.body(Role::Civilian, 12.0, -93.0);
        g.app.world_mut().entity_mut(hurt).insert(Owner(owner));
        g.put(Role::Civilian, 22.0, -90.0);
        g.run(15.0);
        assert_eq!(!g.units().is_empty(), comes, "{owner}");
    }
    // Nor for what the player drives about with.
    let mut g = Game::new();
    at_the_wheel(&mut g, Keeper::Player);
    g.put(Role::Civilian, 22.0, -90.0);
    g.run(15.0);
    assert!(g.units().is_empty());
}

/// No street leads to the middle of the block here, and the crew has a long way in and out again.
#[test]
fn medics_walk_into_a_yard_and_the_ambulance_waits_for_them() {
    let mut g = Game::new();
    let mut world = Solids::from_boxes(vec![]);
    world.yards.push(oc_city::collide::Yard { stop: |p| (p.length() < 60.0).then_some(Vec2::new(0.0, -97.0)), next: |_, to| to });
    g.app.world_mut().resource_mut::<Town>().solids = Arc::new(world);
    let hurt = g.body(Role::Civilian, 0.0, 10.0);
    g.put(Role::Civilian, 8.0, 14.0);
    assert!(g.until(120.0, both_kneel), "{:?}", g.units());
    assert!(g.until(12.0, |g| g.app.world().get::<Dead>(hurt).is_none()));
    let mut lost = false;
    assert!(
        g.until(220.0, |g| {
            lost |= g.units().iter().any(|u| u.1 == Duty::Lost);
            g.units().is_empty()
        }),
        "it does not go home: {:?}",
        g.units()
    );
    assert!(!lost && g.count::<Hand>() == 0);
}

/// A tow driver looks like anybody in the street.
#[test]
fn one_of_our_own_who_gets_up_again_stays_ours() {
    let mut g = Game::new();
    let hurt = g.body(Role::Civilian, 12.0, -93.0);
    let hand = Hand { unit: g.me, seat: 0, task: Task::Stand, walker: nav::Walker::default(), ask_at: 0.0, dead_since: None };
    g.app.world_mut().entity_mut(hurt).insert((Owner(RESCUE), hand));
    g.put(Role::Civilian, 22.0, -90.0);
    g.run(2.0);
    assert!(g.app.world().get::<Hand>(hurt).unwrap().dead_since.is_some());
    assert!(g.until(70.0, both_kneel), "{:?}", g.units());
    assert!(g.until(12.0, |g| g.app.world().get::<Dead>(hurt).is_none()));
    g.run(2.0);
    let world = g.app.world();
    assert_eq!((world.get::<Owner>(hurt).unwrap().0, world.get::<Hand>(hurt).unwrap().dead_since), (RESCUE, None));
}

#[test]
fn a_criminal_is_taken_away_on_the_stretcher() {
    let mut g = Game::new();
    let hurt = g.body(Role::Criminal, 12.0, -93.0);
    g.put(Role::Civilian, 22.0, -90.0);
    assert!(g.until(90.0, |g| g.count::<Stretcher>() == 1), "{:?}", g.units());
    let ahead = known_ahead(&mut g, hurt, true);
    assert!(ahead > 1.0, "who it is was known {ahead} s before they went");
    let world = g.app.world_mut();
    assert!(world.query::<&Stretcher>().iter(world).all(|s| s.loaded), "nobody vanishes without being on it");
    assert!(g.until(45.0, |g| g.count::<Stretcher>() == 0));
    assert!(g.until(150.0, |g| g.units().is_empty()), "{:?}", g.units());
}

#[test]
fn medics_wait_outside_while_shots_are_fired() {
    let mut g = Game::new();
    g.body(Role::Civilian, 12.0, -93.0);
    let caller = g.put(Role::Civilian, 22.0, -90.0);
    let mut nearest = f32::INFINITY;
    for _ in 0..50 {
        g.app.world_mut().write_message(Fired { by: caller, from: HERE, to: Vec3::X, hit: None });
        g.run(1.0);
        nearest = g.units().iter().map(|u| u.2.distance(flat(HERE))).fold(nearest, f32::min);
    }
    assert!(!g.works() && nearest.is_finite() && nearest > 45.0, "{nearest} m: {:?}", g.units());
    assert!(g.until(70.0, Game::works), "they never came: {:?}", g.units());
}

#[test]
fn a_fire_engine_puts_out_a_wreck_and_a_tow_truck_takes_it_away() {
    let mut g = Game::new();
    let wreck = g.parked(VEHICLES, 30.0, -98.0, 0.0);
    g.put(Role::Civilian, 36.0, -90.0);
    assert!(g.until(80.0, |g| g.count::<Nozzle>() == 1), "{:?}", g.units());
    let out = |g: &mut Game| g.app.world().resource::<Rescue>().blazes.get(&wreck).is_some_and(|b| b.out);
    assert!(!out(&mut g) && g.until(40.0, out));
    let blaze = g.app.world().resource::<Rescue>().blazes[&wreck];
    assert!(blaze.wet > 5.0, "it burnt down by itself: {blaze:?}");
    // Somebody sees the wreck in the road and calls again.
    let hooked = |g: &mut Game| {
        let world = g.app.world_mut();
        world.query::<&Unit>().iter(world).any(|u| u.tow.as_ref().is_some_and(|t| t.car == wreck && t.settled))
    };
    assert!(g.until(150.0, hooked), "{:?}", g.units());
    // The play script finds what hangs there by this.
    assert_eq!(g.app.world().get::<Owner>(wreck).unwrap().0, RESCUE);
    assert!(g.until(150.0, |g| !g.there(wreck)), "{:?}", g.units());
    assert!(g.until(150.0, |g| g.units().is_empty()) && g.count::<Bar>() == 0 && g.count::<Hand>() == 0);
}

#[test]
fn the_jet_pushes_over_whoever_walks_into_it() {
    let mut g = Game::new();
    g.parked(VEHICLES, 30.0, -98.0, 0.0);
    g.put(Role::Civilian, 40.0, -86.0);
    let open = |g: &mut Game| {
        let world = g.app.world_mut();
        world.query::<(&Nozzle, &Body)>().iter(world).find(|n| n.0.open).map(|n| n.1.at)
    };
    assert!(g.until(90.0, |g| open(g).is_some()), "{:?}", g.units());
    let from = open(&mut g).unwrap();
    let half = from.lerp(Vec3::new(30.0, from.y, -98.0), 0.4);
    g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = Vec3::new(half.x, 0.0, half.z);
    g.run(1.0);
    assert_eq!(g.shoved, [g.me]);
}

#[test]
fn a_car_left_in_a_lane_is_in_the_way_but_one_beside_the_road_is_not() {
    let mut g = Game::new();
    let (inside, beside) = (g.parked(TRAFFIC, 40.0, -98.0, 1.0), g.parked("core", 40.0, -93.0, 1.0));
    // The driver of this one stands beside it and comes back.
    let looks = g.parked(TRAFFIC, 64.0, -98.0, 1.0);
    g.app.world_mut().get_mut::<Vehicle>(looks).unwrap().keeper = Keeper::Civilian;
    // No truck can pull away what lies on its side.
    let over = g.parked("core", 52.0, -98.0, 1.0);
    g.app.world_mut().entity_mut(over).insert(Overturned);
    g.put(Role::Civilian, 36.0, -88.0);
    g.run(20.0);
    assert!(g.units().is_empty());
    g.run(20.0);
    let calls = &g.app.world().resource::<Rescue>().calls;
    assert!(calls.find(inside.to_bits(), Need::Tow).is_some_and(|i| i.known) && calls.find(beside.to_bits(), Need::Tow).is_none());
    assert!([over, looks].iter().all(|car| calls.find(car.to_bits(), Need::Tow).is_none()));
    assert_eq!(g.units().len(), 1);
}

/// A row stood behind one for minutes, and no truck ever came.
#[test]
fn a_parked_car_that_was_pushed_into_a_lane_is_fetched_and_one_at_the_kerb_is_not() {
    let mut g = Game::new();
    let [pushed, parked] = [(40.0, -98.0), (60.0, -95.1)].map(|(x, z)| g.parked("economy", x, z, 1.0));
    for car in [pushed, parked] {
        g.app.world_mut().get_mut::<Vehicle>(car).unwrap().keeper = Keeper::Civilian;
    }
    g.put(Role::Civilian, 36.0, -88.0);
    g.run(40.0);
    let calls = &g.app.world().resource::<Rescue>().calls;
    assert!(calls.find(pushed.to_bits(), Need::Tow).is_some_and(|i| i.known) && calls.find(parked.to_bits(), Need::Tow).is_none());
    assert_eq!(g.units().len(), 1);
}

/// The player's car pushed one on and on, and nobody on foot came past.
#[test]
fn a_driver_who_is_held_up_reports_an_empty_car_that_others_push() {
    for queue in [false, true] {
        let mut g = Game::new();
        let left = g.parked(TRAFFIC, 40.0, -98.0, 1.0);
        if queue {
            let half = Vec2::new(0.95, 2.2);
            let behind = car("mote_hatch", TRAFFIC, Keeper::Civilian, Vec3::new(32.0, 0.0, -98.0), EAST, half, 1.0, Motion::Guided);
            let behind = g.app.world_mut().spawn(behind).id();
            let who = g.put(Role::Civilian, 32.0, -98.0);
            g.app.world_mut().get_mut::<Vehicle>(behind).unwrap().seats[0] = Some(who);
            g.app.world_mut().entity_mut(who).insert((Owner(TRAFFIC), Seated { car: behind, seat: 0 }));
        }
        for _ in 0..3 {
            g.run(11.0);
            g.app.world_mut().get_mut::<Body>(left).unwrap().at.x += 1.5;
        }
        g.run(15.0);
        let call = g.app.world().resource::<Rescue>().calls.find(left.to_bits(), Need::Tow).map(|i| i.known);
        assert_eq!(call, Some(queue));
    }
}

/// Who stands at the cable: how far along it, from the crane to the car, and whether they step aside when they are asked.
#[derive(Clone, Copy)]
struct Crowd<'a> {
    places: &'a [f32],
    polite: bool,
    /// The player stands with them, at this place.
    me: Option<f32>,
    /// They only come when the winch pulls already.
    late: bool,
}
const NOBODY: Crowd = Crowd { places: &[], polite: false, me: None, late: false };

#[test]
fn getting_back_into_a_car_clears_the_tow_call_while_the_driver_is_at_work() {
    let mut g = Game::new();
    let left = g.parked("core", 30.0, -98.0, 1.0);
    g.put(Role::Civilian, 36.0, -90.0);
    truck_from_the_west(&mut g);
    assert!(g.until(60.0, |g| {
        let world = g.app.world_mut();
        world.query::<&Unit>().iter(world).any(|u| matches!(u.work, Work::Haul(_)))
    }));

    let world = g.app.world_mut();
    assert!(world.resource::<Rescue>().calls.find(left.to_bits(), Need::Tow).is_some_and(|c| c.taken));
    world.get_mut::<Vehicle>(left).unwrap().seats[0] = Some(g.me);
    world.entity_mut(g.me).insert(Seated { car: left, seat: 0 });
    g.run(0.05);
    let world = g.app.world_mut();
    assert!(world.query::<&Unit>().iter(world).all(|u| u.job.is_none()));
    assert!(world.resource::<Rescue>().calls.find(left.to_bits(), Need::Tow).is_none());
}

/// Seconds from when the driver kneels down until the winch starts, from then until the car hangs, and how often people were asked.
fn tows(crowd: Crowd) -> (f32, f32, usize) {
    let mut g = Game::new();
    let left = g.parked("core", 30.0, -98.0, 1.0);
    let caller = g.put(Role::Civilian, 36.0, -90.0);
    truck_from_the_west(&mut g);
    let kneels = |g: &mut Game| {
        let world = g.app.world_mut();
        world.query::<&Hand>().iter(world).any(|h| matches!(h.task, Task::Kneel { .. }))
    };
    assert!((0..1800).any(|_| {
        g.run(0.05);
        kneels(&mut g)
    }));
    g.app.world_mut().despawn(caller);
    g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = Vec3::new(0.0, 0.0, -60.0);
    let mut asked = g.app.world().resource::<Messages<StepAside>>().get_cursor_current();
    let (mut folk, mut came, mut asks) = (vec![], false, 0);
    let (mut start, mut pull) = (0.0, 0.0);
    for _ in 0..1600 {
        let world = g.app.world_mut();
        let (truck, tow) = world.query::<(&Body, &Unit)>().iter(world).map(|(b, u)| (*b, u.tow.clone())).next().unwrap();
        if tow.as_ref().is_some_and(|t| t.settled) {
            break;
        }
        *(if tow.is_some() { &mut pull } else { &mut start }) += 0.05;
        let car = *world.get::<Body>(left).unwrap();
        let plan = |b: &Body| Plan { at: flat(b.at), yaw: b.yaw, half: Vec2::new(b.half.x, b.half.z) };
        let [from, to] = haul::cable(truck.at, &plan(&truck), &plan(&car), car.at.y, None);
        let at = |t: f32| from.lerp(to, t).with_y(0.0);
        if !came && crowd.late == tow.is_some() {
            came = true;
            if let Some(t) = crowd.me {
                g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = at(t);
            }
            folk = crowd.places.iter().map(|t| g.put(Role::Civilian, at(*t).x, at(*t).z)).collect();
        }
        g.run(0.05);
        let now = asked.read(g.app.world().resource()).count();
        asks += now;
        if now > 0 && crowd.polite {
            for who in &folk {
                let way = flat(to - from).perp().normalize();
                *g.app.world_mut().get_mut::<Walk>(*who).unwrap() = Walk { way, speed: 1.1, ..Walk::default() };
            }
        }
    }
    assert!(pull > 1.0 && pull < 79.0, "it never hangs: {start} s, {pull} s");
    assert!(g.shoved.is_empty());
    (start, pull, asks)
}

#[test]
fn a_tow_driver_does_not_wait_at_a_clear_cable() {
    let (start, _, asks) = tows(NOBODY);
    assert!((2.9..3.3).contains(&start) && asks == 0, "{start} s, asked {asks} times");
    // Right under the crane it is above everybody's head.
    let (start, _, asks) = tows(Crowd { places: &[0.1], ..NOBODY });
    assert!((2.9..3.3).contains(&start) && asks == 0, "{start} s, asked {asks} times");
}

#[test]
fn a_tow_driver_waits_until_somebody_has_stepped_away_from_the_cable() {
    let (start, _, asks) = tows(Crowd { places: &[0.7], polite: true, ..NOBODY });
    assert!((3.4..5.0).contains(&start) && (1..3).contains(&asks), "{start} s, asked {asks} times");
}

#[test]
fn a_crowd_that_stays_at_the_cable_does_not_stop_the_tow_truck() {
    let (clear, pulls, _) = tows(NOBODY);
    let crowd = Crowd { places: &[0.5, 0.6, 0.7, 0.8, 0.9], ..NOBODY };
    // Neither before the winch starts nor while it pulls, and the player alone counts as well.
    for crowd in [crowd, Crowd { late: true, ..crowd }, Crowd { places: &[], me: Some(0.7), ..crowd }] {
        let (start, pull, asks) = tows(crowd);
        let (before, during) = (start - clear, pull - pulls);
        assert!((5.8..6.3).contains(&(before + during)), "it waits {before} s and {during} s");
        assert!((if crowd.late { before } else { during }).abs() < 0.2 && (6..8).contains(&asks), "{before} s, {during} s, {asks}");
    }
}

/// Waits for the tow truck and sets it down in the lane to the east, 60 m before the middle of the block.
fn truck_from_the_west(g: &mut Game) {
    from_the_west(g, Need::Tow);
}
/// The same for any of them.
fn from_the_west(g: &mut Game, need: Need) {
    assert!(g.until(45.0, |g| g.units().iter().any(|u| u.0 == need)));
    // The driver takes the seat first.
    g.run(1.0);
    let world = g.app.world_mut();
    let mut units = world.query::<(&mut Body, &mut Unit)>();
    let (mut body, mut unit) = units.single_mut(world).unwrap();
    (body.at, body.yaw) = (Vec3::new(-60.0, 0.0, -98.0), EAST);
    (unit.park, unit.planned_at, unit.speed) = (None, 0.0, 0.0);
    unit.go.set(crate::roads::Path::default());
}

/// In how many frames of so many seconds it is said that a truck comes for this car.
fn fetched(g: &mut Game, car: Entity, seconds: f32) -> usize {
    let said = |_: &u32| {
        g.run(0.05);
        g.app.world_mut().resource_mut::<Messages<Fetches>>().drain().any(|f| f.car == car)
    };
    (0..(seconds * 20.0) as u32).filter(said).count()
}

/// The vehicles took a wreck away before the truck was there. It stays until it hangs on the truck, but not for one that never comes.
#[test]
fn it_is_known_which_car_a_tow_truck_comes_for_until_it_gives_up() {
    for end in ["hangs", "too long", "wrecked", "far away"] {
        let mut g = Game::new();
        let left = g.parked("core", 30.0, -98.0, 1.0);
        g.put(Role::Civilian, 36.0, -90.0);
        assert_eq!(fetched(&mut g, left, 1.0), 0, "nobody comes yet");
        truck_from_the_west(&mut g);
        assert_eq!(fetched(&mut g, left, 2.0), 40);
        let me = g.me;
        let world = g.app.world_mut();
        match end {
            "too long" => world.query::<&mut Unit>().single_mut(world).unwrap().watch.driven = 1000.0,
            "wrecked" => world.query_filtered::<&mut Vehicle, With<Unit>>().single_mut(world).unwrap().shape = 0.0,
            "far away" => world.get_mut::<Body>(me).unwrap().at.z = -700.0,
            _ => {
                let hangs = |g: &Game| g.app.world().get::<Owner>(left).unwrap().0 == RESCUE;
                let mut frames = 0;
                while !hangs(&g) && frames < 3400 {
                    assert_eq!(fetched(&mut g, left, 0.05), 1, "after {frames} frames: {:?}", g.units());
                    frames += 1;
                }
                assert!(hangs(&g), "{:?}", g.units());
                continue;
            }
        }
        g.run(4.0);
        assert_eq!(fetched(&mut g, left, 4.0), 0, "{end}: {:?}", g.units());
    }
}

/// Both lanes are taken there, and the first free place at the kerb is further away than the cable reaches.
#[test]
fn a_tow_truck_drives_on_until_it_reaches_the_car_and_leaves_the_players_alone() {
    let mut g = Game::new();
    let left = g.parked("core", 30.0, -98.0, 1.0);
    let mine = g.parked("core", 18.0, -102.6, 1.0);
    let me = g.me;
    let mut car = g.app.world_mut().get_mut::<Vehicle>(mine).unwrap();
    (car.keeper, car.seats[0]) = (Keeper::Player, Some(me));
    g.put(Role::Civilian, 36.0, -90.0);
    truck_from_the_west(&mut g);
    assert!(g.until(60.0, Game::works), "{:?}", g.units());
    let truck = g.units()[0].2;
    assert!(truck.distance(Vec2::new(30.0, -98.0)) < haul::REACH, "at {truck}");
    let hooked = |g: &mut Game| {
        let world = g.app.world_mut();
        world.query::<&Unit>().iter(world).any(|u| u.tow.as_ref().is_some_and(|t| t.car == left && t.settled))
    };
    assert!(g.until(110.0, hooked), "{:?}", g.units());
    assert!(g.there(mine) && g.app.world().get::<Owner>(mine).unwrap().0 == CORE);
}

/// A car in the junction reached into its bend. It went round on the right, where cars were parked, then on the left, where others
/// waited for the light, and so on for a minute, with its own lane free all the time.
#[test]
fn a_tow_truck_waits_for_a_car_in_its_bend_and_does_not_drive_at_the_parked_ones() {
    for (place, seconds) in [((100.0, -94.0), 9.0), ((100.5, -92.0), 11.0), ((100.3, -92.5), 13.0)] {
        let mut g = Game::new();
        let me = g.me;
        g.app.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::new(85.0, 0.0, -25.0);
        let left = g.parked("core", 98.0, -20.0, 1.0);
        g.app.world_mut().get_mut::<Body>(left).unwrap().yaw = 0.0;
        g.put(Role::Civilian, 90.0, -16.0);
        from_the_west(&mut g, Need::Tow);
        let world = g.app.world_mut();
        world.query_filtered::<&mut Body, With<Unit>>().single_mut(world).unwrap().at.x = 60.0;
        for z in [-80.0, -74.0, -68.0] {
            let car = g.parked("economy", 95.0, z, 1.0);
            g.app.world_mut().get_mut::<Body>(car).unwrap().yaw = 0.0;
        }
        let [turns, ..] = [place, (102.0, -86.0), (102.0, -79.0)].map(|(x, z)| {
            let (at, half) = (Vec3::new(x, 0.0, z), Vec2::new(0.95, 2.2));
            let auto = car("mote_hatch", TRAFFIC, Keeper::Civilian, at, std::f32::consts::PI, half, 1.0, Motion::Guided);
            let auto = g.app.world_mut().spawn(auto).id();
            g.app.world_mut().get_mut::<Vehicle>(auto).unwrap().seats[0] = Some(me);
            auto
        });
        g.run(seconds);
        assert!(van(&mut g).at.z < -88.0, "{place:?}: it was not in the way of {:?}", van(&mut g));
        g.app.world_mut().despawn(turns);
        assert!(g.until(15.0, |g| van(g).at.z > -64.0), "{place:?}: {:?}", van(&mut g));
    }
}

/// A low wall, `long` along the road.
fn wall(x: f32, z: f32, long: f32, wide: f32) -> oc_city::collide::Obb {
    oc_city::collide::Obb::new(Vec3::new(x, 0.4, z), Vec3::new(long, 0.8, wide), 0.0, 0.0, oc_city::collide::Kind::Solid)
}

/// It gave up for good on a wreck that it could have pulled out from the other side, and no other came.
#[test]
fn a_tow_truck_without_room_before_the_car_drives_on_to_its_other_side() {
    let mut g = Game::new();
    // On this side of the wreck there are walls on both sides of the lane: the truck fits in between, but nothing beside it.
    let walls = vec![wall(9.0, -95.2, 30.0, 0.1), wall(9.0, -100.8, 30.0, 0.1)];
    g.app.world_mut().resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(walls));
    let left = g.parked(VEHICLES, 30.0, -90.0, 0.0);
    let burnt_out = Blaze { out: true, ..Blaze::new(0.0) };
    g.app.world_mut().resource_mut::<Rescue>().blazes.insert(left, burnt_out);
    g.put(Role::Civilian, 36.0, -86.0);
    truck_from_the_west(&mut g);
    let hooked = |g: &mut Game| {
        let world = g.app.world_mut();
        world.query::<&Unit>().iter(world).any(|u| u.tow.as_ref().is_some_and(|t| t.car == left && t.settled))
    };
    assert!(g.until(100.0, hooked), "{:?}", g.units());
    assert!(g.units()[0].2.x > 36.0 && g.app.world().resource::<Rescue>().number == 1, "{:?}", g.units());
}

#[test]
fn a_car_the_truck_cannot_take_is_given_up_for_good_and_goes_when_nobody_looks() {
    let mut g = Game::new();
    // Walls all round it: it can be pulled out neither to the side nor lengthways.
    let walls = vec![wall(20.0, -95.9, 12.0, 0.2), wall(20.0, -100.1, 12.0, 0.2), wall(14.0, -98.0, 0.2, 4.2), wall(26.0, -98.0, 0.2, 4.2)];
    g.app.world_mut().resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(walls));
    let left = g.parked("core", 20.0, -98.0, 1.0);
    g.put(Role::Civilian, 26.0, -90.0);
    truck_from_the_west(&mut g);
    // Another truck tries it, too.
    let over = |g: &mut Game| {
        let home = g.units().iter().all(|u| u.1 == Duty::Leave);
        let rescue = g.app.world().resource::<Rescue>();
        home && rescue.number == 2 && rescue.calls.find(left.to_bits(), Need::Tow).is_some_and(|i| i.taken)
    };
    assert!(g.until(300.0, over), "{:?}", g.units());
    // Pushed a little it is in the way anew, but nobody phones again.
    g.app.world_mut().get_mut::<Body>(left).unwrap().at.x += 2.0;
    g.run(40.0);
    let rescue = g.app.world().resource::<Rescue>();
    assert!(rescue.calls.find(left.to_bits(), Need::Tow).is_some_and(|i| i.taken) && rescue.number == 2);
    assert!(g.there(left), "it vanished before the player's eyes");
    let me = g.me;
    g.app.world_mut().get_mut::<Body>(me).unwrap().at.x = -60.0;
    g.run(5.0);
    assert!(!g.there(left));
}

#[test]
fn a_car_that_nobody_reports_does_not_stand_in_the_road_for_ever() {
    let mut g = Game::new();
    let (inside, beside) = (g.parked("core", 40.0, -98.0, 1.0), g.parked("core", 40.0, -93.0, 1.0));
    let mine = g.parked("core", 60.0, -98.0, 1.0);
    g.app.world_mut().get_mut::<Vehicle>(mine).unwrap().keeper = Keeper::Player;
    g.run(60.0);
    assert!(g.there(inside));
    g.run(45.0);
    assert!(!g.there(inside) && g.there(beside) && g.there(mine));
    assert!(g.units().is_empty());
}

#[test]
fn nobody_is_sent_into_the_wetland_where_no_lane_leads() {
    let mut g = Game::new();
    let me = g.me;
    g.app.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::new(205.0, 0.0, -812.0);
    let (hurt, wreck) = (g.body(Role::Civilian, 208.0, -806.0), g.parked("core", 200.0, -806.0, 0.0));
    g.put(Role::Civilian, 205.0, -802.0);
    g.run(20.0);
    let calls = &g.app.world().resource::<Rescue>().calls;
    assert!(calls.find(hurt.to_bits(), Need::Medic).is_none() && calls.find(wreck.to_bits(), Need::Fire).is_none());
    assert!(g.units().is_empty());
}

#[test]
fn whoever_steals_the_ambulance_keeps_it_and_no_other_comes_at_once() {
    let mut g = Game::new();
    g.body(Role::Criminal, 12.0, -93.0);
    g.put(Role::Civilian, 22.0, -90.0);
    assert!(g.until(90.0, Game::works));
    g.run(2.0);
    let world = g.app.world_mut();
    let van = world.query_filtered::<Entity, With<Unit>>().single(world).unwrap();
    assert_eq!(*world.get::<Motion>(van).unwrap(), Motion::Still, "with nobody inside it is an empty car");
    world.get_mut::<Vehicle>(van).unwrap().seats[0] = Some(g.me);
    world.entity_mut(van).insert(Owner("core"));
    world.entity_mut(g.me).insert(Seated { car: van, seat: 0 });
    g.run(60.0);
    assert!(g.there(van) && g.units().is_empty(), "{:?}", g.units());
}

/// It lay there with its siren on, and as long as it was on its errand no other came.
#[test]
fn an_ambulance_on_its_side_is_given_up_and_another_comes() {
    let mut g = Game::new();
    g.body(Role::Criminal, 12.0, -93.0);
    g.put(Role::Civilian, 22.0, -90.0);
    assert!(g.until(30.0, |g| !g.units().is_empty()));
    g.run(2.0);
    let world = g.app.world_mut();
    let van = world.query_filtered::<Entity, With<Unit>>().single(world).unwrap();
    assert!(world.get::<Vehicle>(van).unwrap().siren);
    // It fell over at speed, right before the player's eyes.
    world.entity_mut(van).insert((Overturned, Motion::Free));
    world.get_mut::<Body>(van).unwrap().at = Vec3::new(4.0, 0.0, -80.0);
    g.run(5.0);
    let world = g.app.world();
    assert_eq!(world.get::<Unit>(van).unwrap().duty, Duty::Lost);
    assert_eq!(*world.get::<Motion>(van).unwrap(), Motion::Free, "it is not led along its path while it lies");
    assert!(!world.get::<Vehicle>(van).unwrap().siren && world.get::<Pedals>(van).unwrap().handbrake);
    assert!(g.until(100.0, |g| g.units().iter().any(|u| u.1 != Duty::Lost)), "{:?}", g.units());
    assert!(g.there(van), "not while somebody looks");
}

#[test]
fn a_medic_patches_the_player_up_for_money() {
    let mut g = Game::new();
    g.app.world_mut().get_mut::<Health>(g.me).unwrap().now = 40.0;
    g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = Vec3::new(25.0, 0.0, 60.0);
    g.app.world_mut().resource_mut::<View>().eye = Vec3::new(25.0, 2.0, 62.0);
    g.run(1.5);
    let world = g.app.world_mut();
    let medic = world.query_filtered::<&Body, With<crew::AtTheDoor>>().single(world).unwrap().at;
    g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = medic + Vec3::Z * 1.5;
    g.run(0.3);
    assert_eq!(g.app.world().resource::<Prompt>().text, "E  GET PATCHED UP  $80");
    g.app.world_mut().resource_mut::<Pressed>().just = vec![Action::Interact];
    g.run(1.0);
    assert_eq!((g.paid, g.healed), (-80, 60), "once, however long the key is down");
    assert!(g.app.world().resource::<Blips>().0.contains_key("rescue-hospital-1"));
}

#[test]
fn a_medic_takes_no_money_for_a_press_that_was_for_something_else() {
    for (line, paid) in [("E  START THE LONG WAY HOME", 0), ("E  GET PATCHED UP  $80", -80)] {
        let mut g = Game::new();
        g.app.world_mut().get_mut::<Health>(g.me).unwrap().now = 40.0;
        g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = Vec3::new(25.0, 0.0, 60.0);
        g.app.world_mut().resource_mut::<View>().eye = Vec3::new(25.0, 2.0, 62.0);
        g.run(1.5);
        let world = g.app.world_mut();
        let medic = world.query_filtered::<&Body, With<crew::AtTheDoor>>().single(world).unwrap().at;
        g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = medic + Vec3::Z * 1.5;
        let read = move |mut p: ResMut<Prompt>| p.was = Some([line.into(), String::new()]);
        g.app.add_systems(Update, read.after(Phase::Input).before(Phase::Think));
        g.app.world_mut().resource_mut::<Pressed>().just = vec![Action::Interact];
        g.run(0.3);
        assert_eq!(g.paid, paid, "{line}");
        let left = g.app.world().resource::<Pressed>().now(Action::Interact);
        assert_eq!(left, paid == 0, "whoever is paid has used the press up");
    }
}

#[test]
fn there_are_never_more_than_one_of_each() {
    let mut g = Game::new();
    for i in 0..6 {
        g.body(Role::Civilian, -50.0 + i as f32 * 20.0, -92.0);
        g.put(Role::Civilian, -48.0 + i as f32 * 20.0, -88.0);
        g.parked(VEHICLES, -60.0 + i as f32 * 20.0, -104.0, 0.0);
    }
    for _ in 0..30 {
        g.run(3.0);
        let units = g.units();
        for need in Need::ALL {
            let count = |home: bool| units.iter().filter(|u| u.0 == need && u.1 != Duty::Lost && (u.1 == Duty::Leave) == home).count();
            assert!(count(false) <= 1 && count(true) <= 2, "{units:?}");
        }
    }
    assert!(!g.units().is_empty());
}

/// The next one was only sent when the last was out of sight: 59 s after the call.
#[test]
fn an_ambulance_that_only_drives_home_holds_no_other_up() {
    let mut g = Game::new();
    g.body(Role::Civilian, 12.0, -93.0);
    g.put(Role::Civilian, 22.0, -90.0);
    assert!(g.until(60.0, both_kneel), "{:?}", g.units());
    assert!(g.until(60.0, |g| g.units()[0].1 == Duty::Leave), "{:?}", g.units());
    g.body(Role::Civilian, 12.0, -90.0);
    // The player stays near the first, so that it does not vanish.
    let follow = |g: &mut Game| {
        let first = g.units().iter().find(|u| u.1 == Duty::Leave).map(|u| u.2).expect("it vanished before the player's eyes");
        let me = g.me;
        g.app.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::new(first.x, 0.0, first.y + 25.0);
        g.units().iter().any(|u| u.1 == Duty::Go)
    };
    assert!(!g.until(12.0, follow), "a pause there is: {:?}", g.units());
    assert!(g.until(12.0, follow), "{:?}", g.units());
}

/// A car stood right beside the passenger's door: the medic never got there, and the ambulance waited its full 22 s.
#[test]
fn a_medic_gets_in_on_the_other_side_when_a_car_stands_beside_the_door() {
    let mut g = Game::new();
    g.body(Role::Civilian, 12.0, -89.0);
    g.put(Role::Civilian, 22.0, -90.0);
    assert!(g.until(60.0, both_kneel), "{:?}", g.units());
    let world = g.app.world_mut();
    let van = *world.query_filtered::<&Body, With<Unit>>().single(world).unwrap();
    let car = flat(van.at) + crate::right(van.yaw) * 2.35 + crate::ahead(van.yaw) * 1.75;
    g.parked(VEHICLES, car.x, car.y, 1.0);
    assert!(g.until(60.0, |g| g.units()[0].1 == Duty::Pack), "{:?}", g.units());
    assert!(g.until(14.0, |g| g.units()[0].1 == Duty::Leave), "{:?}", g.units());
    assert_eq!(g.count::<Seated>(), 2, "nobody is left behind");
}

/// Three cars one behind the other from `ahead` metres before the engine, in its lane and on both sides of it. Somebody sits in each.
fn jam(g: &mut Game, ahead: f32) -> Vec<Entity> {
    let me = g.me;
    let world = g.app.world_mut();
    let go = world.query::<&Unit>().iter(world).min_by_key(|u| u.kind.need != Need::Fire).unwrap().go.clone();
    let places = (0..9).map(|i| {
        let (on, yaw) = go.path.sample(go.s + ahead + (i / 3) as f32 * 7.0);
        (on + crate::right(yaw) * [0.0, -4.0, 3.4][i % 3], yaw)
    });
    let cars = places.map(|(at, yaw)| {
        let half = Vec2::new(0.95, 2.2);
        let car = car("mote_hatch", "traffic", Keeper::Civilian, Vec3::new(at.x, 0.0, at.y), yaw, half, 1.0, Motion::Guided);
        let id = world.spawn(car).id();
        world.get_mut::<Vehicle>(id).unwrap().seats[0] = Some(me);
        id
    });
    cars.collect()
}
/// Nobody sits in them any more: no queue, but something to get past.
fn left_there(g: &mut Game, cars: Vec<Entity>) {
    for car in cars {
        let mut vehicle = g.app.world_mut().get_mut::<Vehicle>(car).unwrap();
        (vehicle.seats[0], vehicle.keeper) = (None, Keeper::Nobody);
    }
}
fn fire_engine(g: &mut Game) -> Option<(Duty, Vec2)> {
    g.units().into_iter().find(|u| u.0 == Need::Fire).map(|u| (u.1, u.2))
}

#[test]
fn an_engine_waits_in_a_queue_like_the_others_and_does_not_turn_away() {
    let mut waited = 0;
    for seed in 0..6 {
        let mut g = Game::new();
        g.app.world_mut().resource_mut::<Rescue>().dice = Dice(seed);
        g.parked(VEHICLES, 30.0, -98.0, 0.0);
        g.put(Role::Civilian, 36.0, -90.0);
        assert!(g.until(20.0, |g| fire_engine(g).is_some()));
        g.run(0.5);
        let from = fire_engine(&mut g).unwrap().1;
        let cars = jam(&mut g, 18.0);
        // From here they would run there.
        let near = from.distance(Vec2::new(30.0, -98.0)) < 80.0;
        for _ in 0..50 {
            g.run(1.0);
            let (duty, at) = fire_engine(&mut g).unwrap();
            assert!(near || duty == Duty::Go && at.distance(from) < 20.0, "{seed}: {duty:?} at {at}, from {from}");
        }
        waited += u32::from(!near);
        cars.into_iter().for_each(|c| _ = g.app.world_mut().despawn(c));
        assert!(near || g.until(60.0, |g| g.count::<Nozzle>() == 1), "{seed}: {:?}", g.units());
    }
    assert!(waited >= 2, "{waited}");
}

/// It turns round in the road, or a driver tries to get it back into its lane: that takes the room before our bumper.
#[test]
fn an_engine_gives_a_car_across_the_road_room_to_turn() {
    for seed in 0..3 {
        let mut g = Game::new();
        g.app.world_mut().resource_mut::<Rescue>().dice = Dice(seed);
        g.parked(VEHICLES, 30.0, -98.0, 0.0);
        g.put(Role::Civilian, 36.0, -90.0);
        assert!(g.until(20.0, |g| fire_engine(g).is_some()));
        g.run(0.5);
        let me = g.me;
        let world = g.app.world_mut();
        let go = world.query::<&Unit>().iter(world).find(|u| u.kind.need == Need::Fire).unwrap().go.clone();
        let (on, yaw) = go.path.sample(go.s + 20.0);
        let side = yaw + std::f32::consts::FRAC_PI_2;
        let turns =
            car("mote_hatch", "traffic", Keeper::Civilian, Vec3::new(on.x, 0.0, on.y), side, Vec2::new(0.95, 2.2), 1.0, Motion::Guided);
        let turns = world.spawn(turns).id();
        world.get_mut::<Vehicle>(turns).unwrap().seats[0] = Some(me);
        let far = |g: &mut Game| fire_engine(g).unwrap().1.distance(on);
        assert!(g.until(8.0, |g| far(g) < 11.0), "{seed}: {}", far(&mut g));
        assert!(g.until(8.0, |g| far(g) > 12.5), "{seed}: still {} m from it", far(&mut g));
        // It waits there and does not come back at once.
        for _ in 0..4 {
            g.run(1.0);
            assert!(far(&mut g) > 12.0, "{seed}: {}", far(&mut g));
        }
        g.app.world_mut().despawn(turns);
        assert!(g.until(60.0, |g| g.count::<Nozzle>() == 1), "{seed}: {:?}", g.units());
    }
}

#[test]
fn a_crew_stuck_in_a_queue_near_the_fire_gets_out_and_runs() {
    let mut g = Game::new();
    let fire = Vec2::new(30.0, -98.0);
    let wreck = g.parked(VEHICLES, fire.x, fire.y, 0.0);
    g.put(Role::Civilian, 36.0, -90.0);
    // Already on the straight that leads there.
    let close = |g: &mut Game| fire_engine(g).is_some_and(|u| (62.0..70.0).contains(&u.1.distance(fire)) && (u.1.y + 98.0).abs() < 6.0);
    assert!(g.until(60.0, close), "{:?}", g.units());
    jam(&mut g, 36.0);
    let out = |g: &mut Game| g.app.world().resource::<Rescue>().blazes.get(&wreck).is_some_and(|b| b.out && b.wet > 5.0);
    assert!(g.until(70.0, out), "{:?}", g.units());
}

#[test]
fn a_crew_that_finds_no_way_through_walks_the_rest_soon() {
    let mut g = Game::new();
    let fire = Vec2::new(30.0, -98.0);
    g.parked(VEHICLES, fire.x, fire.y, 0.0);
    g.put(Role::Civilian, 36.0, -90.0);
    let close = |g: &mut Game| fire_engine(g).is_some_and(|u| (62.0..70.0).contains(&u.1.distance(fire)) && (u.1.y + 98.0).abs() < 6.0);
    assert!(g.until(60.0, close), "{:?}", g.units());
    let cars = jam(&mut g, 24.0);
    left_there(&mut g, cars);
    assert!(g.until(35.0, |g| fire_engine(g).is_some_and(|u| u.0 == Duty::Work)), "{:?}", g.units());
}

/// An ambulance stood 80 m from somebody, behind cars it could not pass, and its medics never got out.
#[test]
fn medics_run_a_long_way_when_their_ambulance_is_stuck() {
    for role in [Role::Civilian, Role::Criminal] {
        let mut g = Game::new();
        let hurt = g.body(role, 45.0, -93.0);
        g.put(Role::Civilian, 52.0, -90.0);
        from_the_west(&mut g, Need::Medic);
        g.run(1.0);
        let cars = jam(&mut g, 24.0);
        left_there(&mut g, cars);
        // The dice alone would hardly let anybody get up again after this.
        g.app.world_mut().resource_mut::<Rescue>().fallen.get_mut(&hurt).unwrap().cause = crate::care::Cause::Blast;
        let out = g.until(40.0, Game::works);
        let far = g.units()[0].2.distance(Vec2::new(45.0, -93.0));
        if role == Role::Criminal {
            // Somebody who has to go on the stretcher is not fetched from so far.
            assert!(!out || far < 72.0, "{far} m: {:?}", g.units());
            continue;
        }
        assert!(out && far > 75.0, "{far} m: {:?}", g.units());
        // On its own side of the road, not where it tried to get past them.
        let van = van(&mut g);
        assert!(van.at.z > -98.9 && crate::wrap(van.yaw - EAST).abs() < 0.35, "{van:?}");
        assert!(g.until(50.0, |g| g.app.world().get::<Dead>(hurt).is_none()), "{:?}", g.units());
        // They had the stretcher with them, and it goes back into the ambulance empty.
        let bed = stretcher(&mut g).expect("it is still in the ambulance").0;
        assert!(bed.distance(Vec2::new(45.0, -93.0)) < 4.0, "{bed}");
        assert!(g.until(50.0, |g| stretcher(g).is_none()), "{:?}", stretcher(&mut g));
        let world = g.app.world_mut();
        assert_eq!((world.query::<&Unit>().single(world).unwrap().carried, world.resource::<Rescue>().litter.len()), (0, 0));
        // And it waits until both are back.
        assert!(g.until(60.0, |g| g.units()[0].1 == Duty::Leave), "{:?}", g.units());
        let world = g.app.world_mut();
        assert_eq!(world.query::<&Unit>().single(world).unwrap().crew.len(), 2);
    }
}

/// The ambulance comes to a stand in the street here, between cars so many metres before it and behind it, and is to pull over.
fn stuck_at(g: &mut Game, x: f32, cars: &[f32]) -> Vec<Entity> {
    g.body(Role::Civilian, 45.0, -93.0);
    g.put(Role::Civilian, 52.0, -90.0);
    from_the_west(g, Need::Medic);
    let me = g.me;
    let world = g.app.world_mut();
    let mut vans = world.query_filtered::<&mut Body, With<Unit>>();
    let mut body = vans.single_mut(world).unwrap();
    body.at.x = x;
    let mut others = vec![];
    for far in cars {
        let half = Vec2::new(0.95, 2.2);
        let auto = car("mote_hatch", TRAFFIC, Keeper::Civilian, Vec3::new(x + far, 0.0, -98.0), EAST, half, 1.0, Motion::Guided);
        let auto = world.spawn(auto).id();
        world.get_mut::<Vehicle>(auto).unwrap().seats[0] = Some(me);
        others.push(auto);
    }
    // It looks for its way from there.
    g.run(0.2);
    let world = g.app.world_mut();
    let now = world.resource::<Clock>().seconds;
    let mut units = world.query::<&mut Unit>();
    let mut unit = units.single_mut(world).unwrap();
    assert!(unit.go.path.length() > 100.0 && unit.duty == Duty::Go);
    unit.go.give_up();
    (unit.aside, unit.park, unit.park_at) = (Some(now), None, now);
    others
}

/// It stood across the end of a street for a minute while its crew was away. The lanes of this one begin at -90.
#[test]
fn an_ambulance_that_is_stuck_in_a_junction_drives_out_of_it_first() {
    let mut g = Game::new();
    let cars = stuck_at(&mut g, -95.0, &[5.2, -6.5]);
    g.run(4.0);
    assert!(!g.works(), "in the junction: {:?}", van(&mut g));
    g.app.world_mut().despawn(cars[0]);
    assert!(g.until(25.0, Game::works), "{:?}", van(&mut g));
    let at = van(&mut g).at;
    // Far enough into the street for others to turn in behind it.
    assert!(at.x > -78.0 && (at.z + 98.0).abs() < 3.0, "{at}");
}

#[test]
fn nor_does_it_back_into_one() {
    let mut g = Game::new();
    stuck_at(&mut g, -84.0, &[8.0]);
    assert!(g.until(13.0, Game::works), "{:?}", van(&mut g));
    let at = van(&mut g).at;
    assert!(at.x > -87.8, "{at}");
}

/// For how long one can see who will lie on the stretcher, and whether their face is covered, while they are still there. They go.
fn known_ahead(g: &mut Game, who: Entity, covered: bool) -> f32 {
    let mut known = None;
    let gone = g.until(120.0, |g| {
        let now = g.app.world().resource::<Clock>().seconds;
        let world = g.app.world_mut();
        let beds: Vec<Stretcher> = world.query::<&Stretcher>().iter(world).copied().collect();
        if beds.contains(&Stretcher { loaded: false, who: Some(who), covered }) {
            known.get_or_insert(now);
        }
        let there = g.there(who);
        assert!(there || beds.contains(&Stretcher { loaded: true, who: Some(who), covered }), "{beds:?}");
        !there
    });
    assert!(gone, "{:?}", g.units());
    let now = g.app.world().resource::<Clock>().seconds;
    known.map_or(0.0, |since| (now - since) as f32)
}

fn stretcher(g: &mut Game) -> Option<(Vec2, bool)> {
    let world = g.app.world_mut();
    world.query::<(&Body, &Stretcher)>().iter(world).map(|(b, s)| (flat(b.at), s.loaded)).next()
}

/// Beside somebody who lay in the lane it stood in the way of those who wanted to drive past.
#[test]
fn the_stretcher_comes_to_the_pavement_side_of_somebody_who_lies_in_the_lane() {
    let mut g = Game::new();
    let hurt = g.body(Role::Criminal, 30.0, -98.0);
    g.put(Role::Civilian, 38.0, -90.0);
    from_the_west(&mut g, Need::Medic);
    let (mut out, mut beside) = (f32::INFINITY, false);
    let taken = g.until(90.0, |g| {
        let near = |at: Vec2| at.distance(Vec2::new(30.0, -98.0)) < 3.0;
        beside |= stretcher(g).is_some_and(|s| near(s.0));
        let world = g.app.world_mut();
        for body in world.query_filtered::<&Body, With<Hand>>().iter(world).filter(|b| near(flat(b.at))) {
            out = out.min(body.at.z);
        }
        world.get_entity(hurt).is_err()
    });
    assert!(taken && beside, "{:?}", g.units());
    // The other lane begins at -100.
    assert!(out > -99.4, "somebody stood at {out}");
}

/// The medic ran the whole way back for it: somebody lay there for 50 s with a medic beside them.
#[test]
fn medics_far_from_their_ambulance_have_the_stretcher_with_them() {
    let mut g = Game::new();
    let hurt = g.body(Role::Criminal, 8.0, -93.0);
    g.put(Role::Civilian, 16.0, -90.0);
    from_the_west(&mut g, Need::Medic);
    g.run(1.0);
    let cars = jam(&mut g, 24.0);
    left_there(&mut g, cars);
    assert!(g.until(40.0, Game::works), "{:?}", g.units());
    let far = van(&mut g).at.distance(Vec3::new(8.0, 0.0, -93.0));
    assert!((40.0..72.0).contains(&far), "{far}");
    assert!(g.until(40.0, |g| g.count::<Kneels>() > 0), "{:?}", g.units());
    assert!(g.until(12.0, |g| !g.there(hurt)), "{:?}", stretcher(&mut g));
    // Pushed all the way to the ambulance: it does not leap there.
    let (mut last, loaded) = stretcher(&mut g).unwrap();
    assert!(loaded);
    let mut leaps = 0.0f32;
    let gone = g.until(70.0, |g| {
        let Some((at, _)) = stretcher(g) else { return true };
        leaps = leaps.max(at.distance(last));
        last = at;
        false
    });
    assert!(gone && leaps < 2.5, "{leaps} m at once, now at {last}");
    let world = g.app.world_mut();
    assert_eq!(world.query::<&Unit>().single(world).unwrap().carried, 1);
}

#[test]
fn it_is_known_who_gets_past_an_ambulance_that_stands() {
    let mut g = Game::new();
    g.body(Role::Civilian, 12.0, -93.0);
    g.put(Role::Civilian, 22.0, -90.0);
    assert!(g.until(60.0, both_kneel), "{:?}", g.units());
    let van = van(&mut g);
    let (on, left) = (crate::ahead(van.yaw), -crate::right(van.yaw));
    let place = |to: Vec2| van.at + Vec3::new(to.x, 0.0, to.y);
    let half = Vec2::new(0.95, 2.2);
    let auto = car("mote_hatch", TRAFFIC, Keeper::Civilian, place(on * -9.0), van.yaw, half, 1.0, Motion::Guided);
    let auto = g.app.world_mut().spawn(auto).id();
    g.app.world_mut().get_mut::<Vehicle>(auto).unwrap().seats[0] = Some(g.me);
    let seen = |g: &mut Game| {
        let world = g.app.world_mut();
        world.query::<&Unit>().single(world).unwrap().others.as_ref().map(|s| (s.past, s.longest > 1.0))
    };
    g.run(3.0);
    assert_eq!(seen(&mut g), Some((0, true)));
    g.app.world_mut().get_mut::<Body>(auto).unwrap().at = place(on * 9.0 + left * 3.3);
    g.run(1.0);
    assert_eq!(seen(&mut g), Some((1, true)));
    assert!(g.until(60.0, |g| g.units()[0].1 == Duty::Leave), "{:?}", g.units());
    g.run(1.0);
    assert_eq!(seen(&mut g), None);
}

fn van(g: &mut Game) -> Body {
    let world = g.app.world_mut();
    *world.query_filtered::<&Body, With<Unit>>().single(world).unwrap()
}

/// It stood in the middle of the road for a minute, and three cars behind and before it.
#[test]
fn an_ambulance_whose_crew_walks_on_leaves_the_road_to_the_others() {
    let mut g = Game::new();
    g.app.world_mut().resource_mut::<Rescue>().strips = vec![(Vec2::new(-80.0, -95.1), Vec2::new(80.0, -95.1))];
    g.body(Role::Civilian, 45.0, -93.0);
    g.put(Role::Civilian, 52.0, -90.0);
    from_the_west(&mut g, Need::Medic);
    g.run(1.0);
    let cars = jam(&mut g, 24.0);
    left_there(&mut g, cars);
    let gives_up = |g: &mut Game| {
        let world = g.app.world_mut();
        world.query::<&Unit>().single(world).unwrap().aside.is_some()
    };
    assert!(g.until(40.0, gives_up), "{:?}", g.units());
    // As far out as when it tried to get past them on the left.
    let world = g.app.world_mut();
    world.query_filtered::<&mut Body, With<Unit>>().single_mut(world).unwrap().at.z = -100.2;
    assert!(g.until(16.0, Game::works), "{:?}", g.units());
    // Most of it stands in the parking strip: further in than the kerb without one.
    let van = van(&mut g);
    assert!(van.at.z > -97.2 && crate::wrap(van.yaw - EAST).abs() < 0.6, "{van:?}");
}

/// Cars on both sides had pulled over for it, and it stopped before them.
#[test]
fn an_ambulance_drives_through_between_two_rows_that_have_pulled_over() {
    let mut g = Game::new();
    g.body(Role::Civilian, 45.0, -93.0);
    g.put(Role::Civilian, 52.0, -90.0);
    from_the_west(&mut g, Need::Medic);
    let me = g.me;
    for (x, z, yaw) in [(-22.0, -97.1, EAST), (-19.0, -102.7, -EAST), (-12.0, -102.7, -EAST)] {
        let half = Vec2::new(0.95, 2.2);
        let car = car("mote_hatch", "traffic", Keeper::Civilian, Vec3::new(x, 0.0, z), yaw, half, 1.0, Motion::Guided);
        let car = g.app.world_mut().spawn(car).id();
        g.app.world_mut().get_mut::<Vehicle>(car).unwrap().seats[0] = Some(me);
    }
    assert!(g.until(14.0, |g| van(g).at.x > 0.0), "{:?}", van(&mut g));
}

#[test]
fn an_ambulance_knows_on_which_side_there_is_room() {
    use oc_city::collide::{Kind, Obb};
    let mut g = Game::new();
    g.body(Role::Civilian, 45.0, -93.0);
    g.put(Role::Civilian, 52.0, -90.0);
    from_the_west(&mut g, Need::Medic);
    g.run(0.5);
    let side = |g: &mut Game| {
        g.run(0.25);
        let world = g.app.world_mut();
        let mut units = world.query::<(Entity, &Body, &Unit)>();
        let (me, body, unit) = units.single(world).unwrap();
        units::only_side(world.resource::<Rescue>(), &world.resource::<Town>().solids, me, body, unit, me, 24.0)
    };
    assert_eq!(side(&mut g), 0.0);
    // A row of parked cars beside the lane.
    let row = [-46.0, -40.0].map(|x| g.parked("economy", x, -95.0, 1.0));
    assert_eq!(side(&mut g), -1.0);
    for car in row {
        g.app.world_mut().despawn(car);
    }
    // People on the other lane.
    let who = g.put(Role::Civilian, -42.0, -100.7);
    assert_eq!(side(&mut g), 1.0);
    g.app.world_mut().despawn(who);
    // A pavement.
    let kerb = Obb::new(Vec3::new(-20.0, 0.08, -93.2), Vec3::new(100.0, 0.16, 6.4), 0.0, 0.0, Kind::Solid);
    g.app.world_mut().resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(vec![kerb]));
    assert_eq!(side(&mut g), -1.0);
}

#[test]
fn an_ambulance_waits_a_while_for_whoever_stands_on_the_road() {
    let mut g = Game::new();
    g.body(Role::Civilian, 45.0, -93.0);
    g.put(Role::Civilian, 52.0, -90.0);
    from_the_west(&mut g, Need::Medic);
    g.put(Role::Civilian, -35.0, -98.0);
    let tried = |g: &mut Game| {
        let world = g.app.world_mut();
        world.query::<&Unit>().single(world).unwrap().go.tried()
    };
    assert!(!g.until(9.0, tried), "{:?}", g.units());
    assert!(g.units()[0].2.x < -38.0, "{:?}", g.units());
    assert!(g.until(15.0, tried), "{:?}", g.units());
}

#[test]
fn an_engine_takes_another_street_when_one_is_shut() {
    let mut other = 0;
    for seed in 0..6 {
        let mut g = Game::new();
        g.app.world_mut().resource_mut::<Rescue>().dice = Dice(seed);
        let fire = Vec2::new(30.0, -98.0);
        g.parked(VEHICLES, fire.x, fire.y, 0.0);
        g.put(Role::Civilian, 36.0, -90.0);
        assert!(g.until(20.0, |g| fire_engine(g).is_some()));
        g.run(0.5);
        let from = fire_engine(&mut g).unwrap().1;
        let cars = jam(&mut g, 24.0);
        left_there(&mut g, cars);
        // From nearer they walk.
        if from.distance(fire) < 100.0 {
            continue;
        }
        other += 1;
        let shut = |g: &mut Game| {
            let world = g.app.world_mut();
            world.query::<&Unit>().iter(world).any(|u| u.kind.need == Need::Fire && !u.shut.is_empty())
        };
        assert!(g.until(50.0, shut), "{seed}: {:?}", g.units());
        assert!(g.until(30.0, |g| fire_engine(g).is_some_and(|u| u.1.distance(from) > 20.0)), "{seed}: {:?} from {from}", g.units());
    }
    assert!(other > 0);
}

#[test]
fn nobody_has_an_ambulance_towed_away_while_its_medics_are_at_work() {
    let mut g = Game::new();
    g.body(Role::Civilian, 12.0, -93.0);
    g.put(Role::Civilian, 22.0, -90.0);
    assert!(g.until(90.0, |g| g.works()), "{:?}", g.units());
    g.run(3.0);
    let world = g.app.world_mut();
    let (car, at) = world.query::<(Entity, &Unit, &Body)>().iter(world).map(|(e, _, b)| (e, flat(b.at))).next().unwrap();
    // As if it had stood in the road for long.
    let long = Standing { at, since: -1000.0, in_lane: Some(true), seen: world.resource::<Clock>().seconds };
    world.resource_mut::<Rescue>().standing.insert(car, long);
    g.run(1.5);
    assert!(g.works() && g.app.world().resource::<Rescue>().calls.find(car.to_bits(), Need::Tow).is_none());
}

/// Where scripts/play/rescue-fire.txt burns a car: in a parking lot, about 20 m beside the street.
#[test]
fn the_engine_and_the_tow_truck_get_to_a_wreck_in_a_parking_lot_of_the_real_city() {
    let folder = oc_city::export::folder();
    if !folder.join("graph.json").is_file() {
        eprintln!("skipped: no city at {}", folder.display());
        return;
    }
    let city = Arc::new(City::read(&folder).unwrap());
    let solids = Arc::new(Solids::from_city(&city));
    for seed in 0..5 {
        let mut g = Game::new();
        g.app.insert_resource(Town { city: city.clone(), solids: solids.clone(), folder: folder.clone() });
        g.app.insert_resource(View { eye: Vec3::new(227.7, 2.0, 288.0), forward: Vec3::NEG_Z });
        let mut rescue = g.app.world_mut().resource_mut::<Rescue>();
        (rescue.loaded, rescue.dice) = (false, Dice(seed));
        let me = g.me;
        g.app.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::new(227.7, 0.0, 284.0);
        let wreck = g.parked(VEHICLES, 227.7, 268.0 - seed as f32 * 1.5, 0.0);
        // Along the street it is harder to pull out from between the trees.
        g.app.world_mut().get_mut::<Body>(wreck).unwrap().yaw = if seed % 2 == 0 { 0.0 } else { EAST };
        for (x, z) in [(225.0, 288.0), (231.0, 290.0), (219.0, 283.0)] {
            g.put(Role::Civilian, x, z);
        }
        let near = |g: &mut Game| g.units().iter().any(|u| u.0 == Need::Fire && u.2.distance(Vec2::new(227.7, 284.0)) < 55.0);
        assert!(g.until(45.0, near), "{seed}: {:?}", g.units());
        assert!(g.until(35.0, |g| g.count::<Nozzle>() == 1), "{seed}: {:?}", g.units());
        let out = |g: &mut Game| g.app.world().resource::<Rescue>().blazes.get(&wreck).is_some_and(|b| b.out && b.wet > 5.0);
        assert!(g.until(25.0, out), "{seed}: {:?}", g.units());
        let hooked = |g: &mut Game| {
            let world = g.app.world_mut();
            world.query::<&Unit>().iter(world).any(|u| u.tow.as_ref().is_some_and(|t| t.car == wreck && t.settled))
        };
        assert!(g.until(100.0, hooked), "{seed}: {:?}", g.units());
    }
}

// ---- somebody attacks the crew --------------------------------------------------------------------------------------------

impl Game {
    fn crew(&mut self) -> Vec<Entity> {
        let world = self.app.world_mut();
        let mut all: Vec<(u8, Entity)> = world.query::<(Entity, &Hand)>().iter(world).map(|(e, h)| (h.seat, e)).collect();
        all.sort();
        all.into_iter().map(|c| c.1).collect()
    }
    /// The player hits one of them, and what core does then when they die of it.
    fn hit(&mut self, who: Entity, how: Harm, dies: bool) {
        let (by, world) = (Some(self.me), self.app.world_mut());
        let at = world.get::<Body>(who).unwrap().at;
        world.write_message(Hurt { who, by, amount: 40.0, how, at, push: Vec3::ZERO });
        if dies {
            world.entity_mut(who).insert((Dead { since: 0.0, by }, Act::Limp));
            world.get_mut::<Health>(who).unwrap().now = 0.0;
            world.write_message(Died { who, by, how });
        }
    }
    fn stands_at(&mut self, x: f32, z: f32) {
        let me = self.me;
        self.app.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::new(x, 0.0, z);
    }
    fn van(&mut self) -> Entity {
        let world = self.app.world_mut();
        world.query_filtered::<Entity, With<Unit>>().single(world).unwrap()
    }
    fn duty(&mut self) -> Option<Duty> {
        self.units().first().map(|u| u.1)
    }
    fn tasks(&mut self, is: impl Fn(&Task) -> bool) -> usize {
        let world = self.app.world_mut();
        world.query_filtered::<&Hand, Without<Seated>>().iter(world).filter(|h| is(&h.task)).count()
    }
}

/// What a crew is doing when it is attacked.
const DOING: [&str; 7] = ["drives there", "gets out", "walks", "kneels", "the stretcher", "the hose", "the cable"];

/// A crew that is doing this. The player looks on from the middle of the block, further from the vehicle than any of them.
fn crew_that(doing: &str) -> Game {
    let mut g = Game::new();
    match doing {
        "the hose" => _ = g.parked(VEHICLES, 30.0, -98.0, 0.0),
        "the cable" => _ = g.parked("core", 30.0, -98.0, 1.0),
        "the stretcher" => _ = g.body(Role::Criminal, 12.0, -90.0),
        _ => _ = g.body(Role::Civilian, 12.0, -90.0),
    }
    g.put(Role::Civilian, 36.0, -86.0);
    if doing == "the cable" {
        truck_from_the_west(&mut g);
    }
    let so = |g: &mut Game| match doing {
        "drives there" => g.duty() == Some(Duty::Go) && g.count::<Seated>() == 2,
        "gets out" => g.works() && g.count::<Seated>() == 1,
        "walks" => g.tasks(|t| matches!(t, Task::Go { .. } | Task::Kneel { .. })) == 2 && g.count::<Kneels>() == 0,
        "kneels" => g.count::<Kneels>() > 0,
        "the stretcher" => g.count::<Stretcher>() == 1 && g.tasks(|t| matches!(t, Task::Handle { .. })) > 0,
        "the hose" => g.count::<Nozzle>() == 1,
        _ => g.tasks(|t| matches!(t, Task::Kneel { .. })) == 1,
    };
    let came = (0..2400).any(|_| {
        g.run(0.05);
        so(&mut g)
    });
    assert!(came, "{doing}: {:?}", g.units());
    g.stands_at(12.0, -40.0);
    g
}

/// They knelt on at their patient, and walked past whoever had just shot at them.
#[test]
fn a_crew_that_is_attacked_drops_everything_and_drives_away() {
    for doing in DOING {
        for how in [Harm::Shot, Harm::Fist] {
            let mut g = crew_that(doing);
            let (crew, van) = (g.crew(), g.van());
            g.hit(*crew.last().unwrap(), how, false);
            g.run(0.5);
            assert!(!g.works() && g.duty() != Some(Duty::Go), "{doing} {how:?}: {:?}", g.units());
            // An empty stretcher stays where they let go of it until nobody looks.
            assert_eq!(g.count::<Kneels>() + g.count::<Nozzle>() + g.count::<Bar>(), 0, "{doing} {how:?}");
            // All of them are in, or out of sight with it already.
            let away = |g: &mut Game| !g.there(van) || g.duty() == Some(Duty::Leave) && g.count::<Seated>() == crew.len();
            assert!(g.until(30.0, away), "{doing} {how:?}: {:?}", g.units());
            assert!(g.until(60.0, |g| !g.there(van)), "{doing} {how:?}: {:?}", g.units());
            assert!(crew.iter().all(|c| !g.there(*c)), "{doing} {how:?}: somebody is left behind");
        }
    }
}

#[test]
fn the_one_who_is_left_does_not_go_on_beside_a_dead_mate() {
    for doing in ["gets out", "walks", "kneels", "the stretcher", "the hose"] {
        for dies in 0..2 {
            let mut g = crew_that(doing);
            let (crew, van) = (g.crew(), g.van());
            if doing == "gets out" {
                g.run(1.0);
            }
            g.hit(crew[dies], Harm::Shot, true);
            g.run(0.5);
            assert!(!g.works(), "{doing}: {:?}", g.units());
            // Whoever is left takes the wheel.
            let other = crew[1 - dies];
            let drives = |g: &mut Game| g.app.world().get::<Vehicle>(van).is_none_or(|v| v.seats[0] == Some(other));
            assert!(g.until(30.0, drives), "{doing}: {:?}", g.units());
            assert!(g.until(60.0, |g| !g.there(van)), "{doing}: {:?}", g.units());
        }
    }
}

/// With nobody left it stood there for ever, as long as somebody looked, and as one of ours no truck came for it.
#[test]
fn a_vehicle_whose_crew_is_dead_becomes_a_car_that_is_towed_away() {
    for doing in ["drives there", "kneels", "the hose", "the cable"] {
        let mut g = crew_that(doing);
        g.stands_at(20.0, -90.0);
        let van = g.van();
        for who in g.crew() {
            g.hit(who, Harm::Shot, true);
        }
        let mut body = g.app.world_mut().get_mut::<Body>(van).unwrap();
        (body.at, body.velocity) = (Vec3::new(44.0, 0.0, -98.0), Vec3::ZERO);
        g.app.world_mut().entity_mut(van).insert(Motion::Free);
        g.run(12.0);
        let world = g.app.world();
        assert!(world.get::<Unit>(van).is_none() && world.get::<Owner>(van).unwrap().0 == VEHICLES, "{doing}");
        assert!(!world.get::<Vehicle>(van).unwrap().siren && world.get::<Pedals>(van).unwrap().handbrake, "{doing}");
        // Those who died at the wheel are lifted out by others; here they are just gone.
        g.app.world_mut().get_mut::<Vehicle>(van).unwrap().seats = default();
        let known = |g: &mut Game| {
            let calls = &g.app.world().resource::<Rescue>().calls;
            calls.find(van.to_bits(), Need::Tow).is_some_and(|i| i.known)
        };
        assert!(g.until(60.0, known), "{doing}: nobody phones about it");
        assert!(g.there(van), "{doing}: it vanished before the player's eyes");
        g.stands_at(20.0, -40.0);
        assert!(g.until(20.0, |g| !g.there(van)), "{doing}");
    }
}

#[test]
fn whoever_drives_off_with_a_vehicle_that_was_given_up_keeps_it() {
    let mut g = crew_that("kneels");
    g.stands_at(20.0, -90.0);
    let van = g.van();
    for who in g.crew() {
        g.hit(who, Harm::Shot, true);
    }
    g.run(12.0);
    let me = g.me;
    let world = g.app.world_mut();
    world.get_mut::<Vehicle>(van).unwrap().seats[0] = Some(me);
    world.entity_mut(van).insert(Owner("core"));
    g.stands_at(20.0, -40.0);
    g.run(20.0);
    assert!(g.there(van));
}

#[test]
fn another_ambulance_comes_for_a_patient_whose_medics_were_chased_away() {
    let mut g = crew_that("kneels");
    let first = g.van();
    let medic = g.crew()[0];
    g.hit(medic, Harm::Fist, false);
    g.stands_at(12.0, -60.0);
    g.run(60.0);
    assert!(!g.units().iter().any(|u| u.1 == Duty::Go), "not at once: {:?}", g.units());
    g.stands_at(0.0, -94.0);
    assert!(g.until(120.0, |g| g.count::<Kneels>() > 0), "{:?}", g.units());
    assert!(!g.there(first));
}

/// Between them and their ambulance they do not run into the arms of whoever attacks them.
#[test]
fn a_medic_runs_from_an_attacker_who_stands_between_them_and_the_ambulance() {
    let mut g = crew_that("kneels");
    let (van, crew) = (g.van(), g.crew());
    let place = |g: &Game, who: Entity| flat(g.app.world().get::<Body>(who).unwrap().at);
    let half = place(&g, van).lerp(place(&g, crew[0]), 0.7);
    g.stands_at(half.x, half.y);
    let before = crew.iter().map(|c| place(&g, *c).distance(half)).fold(f32::INFINITY, f32::min);
    g.hit(crew[0], Harm::Fist, false);
    g.run(5.0);
    for who in crew {
        let seated = g.app.world().get::<Seated>(who).is_some();
        assert!(seated || place(&g, who).distance(half) > before + 6.0, "{} m, {before} m", place(&g, who).distance(half));
    }
}

/// Whom a car knocks over gets up again and goes on, as people in the street do.
#[test]
fn a_medic_who_was_knocked_over_by_a_car_goes_on() {
    let mut g = crew_that("kneels");
    let medic = g.crew()[0];
    g.hit(medic, Harm::Car, false);
    g.app.world_mut().entity_mut(medic).insert(Act::Limp);
    g.run(1.5);
    assert!(g.works(), "{:?}", g.units());
    g.app.world_mut().entity_mut(medic).insert(Act::Move);
    g.run(2.0);
    assert!(g.works(), "{:?}", g.units());
}

#[test]
fn the_medic_at_the_hospital_door_runs_from_an_attacker_and_comes_back() {
    for how in [Harm::Shot, Harm::Fist] {
        let mut g = Game::new();
        g.stands_at(25.0, 60.0);
        g.app.world_mut().resource_mut::<View>().eye = Vec3::new(25.0, 2.0, 62.0);
        g.run(1.5);
        let world = g.app.world_mut();
        let (medic, home) = world.query_filtered::<(Entity, &Body), With<crew::AtTheDoor>>().single(world).map(|m| (m.0, m.1.at)).unwrap();
        g.stands_at(home.x + 1.5, home.z);
        g.run(1.0);
        let off = |g: &Game| g.app.world().get::<Body>(medic).unwrap().at.distance(home);
        assert!(off(&g) < 1.0);
        g.hit(medic, how, false);
        g.run(5.0);
        assert!(off(&g) > 12.0, "{how:?}: {} m", off(&g));
        g.stands_at(25.0, 60.0);
        assert!(g.until(60.0, |g| off(g) < 1.0), "{how:?}: {} m", off(&g));
    }
}

// ---- somebody alive in custody --------------------------------------------------------------------------------------------

impl Game {
    /// Officers keep somebody hurt here until medics come. Nobody else is about.
    fn custody(&mut self, x: f32, z: f32, health: f32, badly: bool) -> Entity {
        let who = self.put(Role::Criminal, x, z);
        let world = self.app.world_mut();
        world.entity_mut(who).insert((Owner(POLICE), Patient { badly }));
        world.get_mut::<Health>(who).unwrap().now = health;
        who
    }
    /// They are still with the police, alive and with so much health, to the nearest whole.
    fn kept(&self, who: Entity) -> f32 {
        let world = self.app.world();
        assert!(world.get::<Owner>(who).unwrap().0 == POLICE && world.get::<Dead>(who).is_none());
        world.get::<Health>(who).unwrap().now.round()
    }
    fn home(&mut self) {
        assert!(self.until(150.0, |g| g.units().is_empty()), "it does not go home: {:?}", self.units());
        assert_eq!(self.count::<Hand>() + self.count::<Stretcher>(), 0);
    }
}
fn kneels(g: &mut Game) -> bool {
    g.count::<Kneels>() > 0
}

#[test]
fn medics_patch_up_somebody_in_custody_who_stays_with_the_police() {
    for (health, after) in [(30.0, 60.0), (80.0, 80.0)] {
        let mut g = Game::new();
        let hurt = g.custody(12.0, -93.0, health, false);
        assert!(g.until(5.0, |g| !g.units().is_empty()), "nobody has to phone");
        assert!(g.until(90.0, |g| g.kept(hurt) == health && kneels(g)), "{:?}", g.units());
        assert_eq!(g.cared, [Aid::Begun]);
        assert!(g.until(12.0, |g| g.kept(hurt) >= after && g.cared.len() == 2));
        g.home();
        // The police have not taken the wish off yet, and nobody comes a second time.
        g.run(30.0);
        assert_eq!((g.kept(hurt), g.units().len(), g.count::<Stretcher>()), (after, 0, 0));
        assert_eq!(g.cared, [Aid::Begun, Aid::Patched]);
    }
}

#[test]
fn the_face_of_somebody_alive_is_not_covered_on_the_stretcher() {
    let mut g = Game::new();
    let hurt = g.custody(12.0, -93.0, 10.0, true);
    let ahead = known_ahead(&mut g, hurt, false);
    assert!(ahead > 1.0, "who it is was known {ahead} s before they went");
}

#[test]
fn the_badly_hurt_are_with_the_police_until_they_lie_on_the_stretcher() {
    let mut g = Game::new();
    let hurt = g.custody(12.0, -93.0, 10.0, true);
    let taken = |g: &mut Game| {
        let gone = !g.there(hurt);
        assert_eq!(gone, g.cared.contains(&Aid::Taken));
        gone || g.kept(hurt) != 10.0
    };
    assert!(g.until(120.0, taken), "{:?}", g.units());
    let world = g.app.world_mut();
    assert!(world.query::<&Stretcher>().iter(world).filter(|s| s.loaded).count() == 1, "nobody vanishes without being on it");
    g.home();
    assert_eq!(g.cared, [Aid::Begun, Aid::Taken]);
}

/// The ambulance had to stop 60 m away, and they were patched up and led to the police car. The police wait only so long once a medic is
/// there, so it is known here how long it takes until they lie on the stretcher.
#[test]
fn the_badly_hurt_in_custody_are_pushed_a_long_way_to_an_ambulance_that_is_stuck() {
    for (role, x, away, taken) in
        [(Role::Criminal, 25.0, 60.0..75.0, true), (Role::Civilian, 42.0, 72.0..90.0, true), (Role::Civilian, 66.0, 90.0..120.0, false)]
    {
        let mut g = Game::new();
        let hurt = g.custody(x, -93.0, 10.0, true);
        g.app.world_mut().get_mut::<Person>(hurt).unwrap().role = role;
        from_the_west(&mut g, Need::Medic);
        g.run(1.0);
        let cars = jam(&mut g, 24.0);
        left_there(&mut g, cars);
        assert!(g.until(60.0, Game::works), "{x}: {:?}", g.units());
        let far = van(&mut g).at.distance(Vec3::new(x, 0.0, -93.0));
        assert!(away.contains(&far), "{x}: {far} m");
        assert!(g.until(50.0, |g| g.cared == [Aid::Begun]), "{x}: {:?}", g.units());
        assert!(g.until(15.0, |g| g.cared.len() == 2), "{x}: {:?}", g.units());
        assert_eq!((g.cared[1] == Aid::Taken, g.there(hurt)), (taken, !taken), "{x}: {:?}", g.cared);
        assert!(g.until(90.0, |g| stretcher(g).is_none()), "{x}: {:?}", stretcher(&mut g));
        let world = g.app.world_mut();
        let carried = world.query::<&Unit>().single(world).unwrap().carried;
        assert_eq!((carried, world.resource::<Rescue>().litter.len()), (u8::from(taken), 0), "{x}");
    }
    // From where it has to be fetched first.
    let mut g = Game::new();
    g.custody(12.0, -93.0, 10.0, true);
    assert!(g.until(90.0, |g| g.cared == [Aid::Begun]), "{:?}", g.units());
    assert!(g.until(30.0, |g| g.cared.len() == 2) && g.cared[1] == Aid::Taken, "{:?}", g.cared);
}

/// The second medic stood between the ambulance and a parked car and found no way out. Half a minute later the stretcher was at the
/// patient all by itself, and nobody pushed it. Here a car stands beside their door, in their very place, or right behind the ambulance.
#[test]
fn a_stretcher_never_goes_anywhere_without_a_medic() {
    for (place, side, along, taken) in [("beside", 3.3, 2.0, 25.0), ("around", 2.0, 2.0, 55.0), ("behind", 0.0, -5.65, 30.0)] {
        let mut g = Game::new();
        let hurt = g.custody(8.0, -93.0, 10.0, true);
        from_the_west(&mut g, Need::Medic);
        g.run(1.0);
        let cars = jam(&mut g, 24.0);
        left_there(&mut g, cars);
        assert!(g.until(60.0, Game::works), "{place}: {:?}", g.units());
        let world = g.app.world_mut();
        let mut vans = world.query_filtered::<&mut Body, With<Unit>>();
        let mut body = vans.single_mut(world).unwrap();
        body.yaw = EAST;
        let van = *body;
        let at = flat(van.at) + crate::right(EAST) * side + crate::ahead(EAST) * along;
        assert!(flat(van.at).distance(Vec2::new(8.0, -93.0)) > 40.0, "{place}: {van:?}");
        g.parked(VEHICLES, at.x, at.y, 1.0);
        let (mut last, mut since) = (None::<Vec2>, None);
        let gone = g.until(180.0, |g| {
            let now = g.app.world().resource::<Clock>().seconds;
            if g.cared.contains(&Aid::Begun) {
                since.get_or_insert(now);
            }
            assert!(!g.there(hurt) || since.is_none_or(|s| now - s < taken), "{place}: {:?} after {taken} s", stretcher(g));
            let Some((bed, loaded)) = stretcher(g) else { return last.is_some() };
            let leap = last.map_or(0.0, |p| p.distance(bed));
            assert!(leap < 2.5, "{place}: {leap} m at once to {bed}");
            last = Some(bed);
            let world = g.app.world_mut();
            let near = world.query_filtered::<&Body, With<Hand>>().iter(world).map(|b| flat(b.at).distance(bed)).fold(9.0, f32::min);
            assert!(!loaded || near < 3.0, "{place}: nobody at the stretcher at {bed}");
            false
        });
        assert!(gone && g.cared == [Aid::Begun, Aid::Taken], "{place}: {:?}, last at {last:?}", g.cared);
        let world = g.app.world_mut();
        assert_eq!(world.query::<&Unit>().single(world).unwrap().carried, 1, "{place}");
    }
}

/// It was held a fixed way ahead of the medic, and went through the cars whose corners they walked round. Here cars stand across their
/// way, where the stretcher would wait beside the patient, and close behind the ambulance.
#[test]
fn the_stretcher_goes_round_parked_cars_and_not_through_them() {
    let ways: [(&[(f32, f32, f32)], bool); 4] = [
        (&[(-12.0, -94.6, 0.0), (-4.0, -94.0, 0.6)], false),
        (&[(-10.0, -94.4, 0.0)], false),
        (&[(-12.0, -94.6, 0.5), (-5.0, -93.6, -0.5), (9.6, -95.0, 0.0)], false),
        (&[(-10.0, -94.4, 0.0)], true),
    ];
    // Empty and with somebody on it: how deep it was in a car at most, and in how many frames it was close to one of ours.
    let (mut deepest, mut close, mut leaps) = ([[0.0f32; 2]; 4], [0u32; 2], [0.0f32; 4]);
    for (n, (cars, behind)) in ways.into_iter().enumerate() {
        let mut g = Game::new();
        g.custody(8.0, -93.0, 10.0, true);
        from_the_west(&mut g, Need::Medic);
        g.run(1.0);
        let queue = jam(&mut g, 24.0);
        left_there(&mut g, queue);
        assert!(g.until(60.0, Game::works), "{n}: {:?}", g.units());
        let mut parked = vec![];
        for (x, z, yaw) in cars {
            let car = g.parked(VEHICLES, *x, *z, 1.0);
            g.app.world_mut().get_mut::<Body>(car).unwrap().yaw = *yaw;
            parked.push(car);
        }
        if behind {
            let van = van(&mut g);
            let at = flat(van.at) - crate::ahead(van.yaw) * 5.65;
            let car = g.parked(VEHICLES, at.x, at.y, 1.0);
            g.app.world_mut().get_mut::<Body>(car).unwrap().yaw = van.yaw;
        }
        let mut last = None::<Vec2>;
        let gone = (0..3600).any(|_| {
            g.run(0.05);
            let world = g.app.world_mut();
            let Some((bed, loaded)) = world.query::<(&Body, &Stretcher)>().iter(world).map(|(b, s)| (*b, s.loaded)).next() else {
                return last.is_some();
            };
            let plan = |b: &Body, grow: f32| Plan { at: flat(b.at), yaw: b.yaw, half: Vec2::new(b.half.x + grow, b.half.z + grow) };
            let deep = |b: &Body, grow: f32| plan(&bed, 0.0).out_of(&plan(b, grow)).length();
            for body in world.query_filtered::<&Body, With<Vehicle>>().iter(world) {
                let worst = &mut deepest[n][usize::from(loaded)];
                *worst = worst.max(deep(body, 0.0));
            }
            close[usize::from(loaded)] += u32::from(parked.iter().any(|c| deep(world.get::<Body>(*c).unwrap(), 0.3) > 0.0));
            leaps[n] = leaps[n].max(last.map_or(0.0, |p| p.distance(flat(bed.at))));
            last = Some(flat(bed.at));
            false
        });
        assert!(gone && g.cared == [Aid::Begun, Aid::Taken], "{n}: {:?}, last at {last:?}", g.cared);
    }
    println!("empty and loaded, metres in a car: {deepest:?}, frames close to one: {close:?}, metres at once: {leaps:?}");
    assert!(close.iter().all(|c| *c > 20), "it was near none of the cars: {close:?}");
    assert!(deepest.iter().flatten().all(|d| *d < 0.05), "through a car, empty and loaded: {deepest:?}");
    // To where it waits beside the patient, and behind the doors.
    assert!(leaps.iter().all(|l| *l < 2.5), "{leaps:?}");
}

#[test]
fn when_the_police_no_longer_wait_the_medics_let_them_be() {
    for works in [false, true] {
        let mut g = Game::new();
        let hurt = g.custody(12.0, -93.0, 10.0, true);
        assert!(g.until(90.0, |g| if works { kneels(g) } else { !g.units().is_empty() }), "{:?}", g.units());
        g.app.world_mut().entity_mut(hurt).remove::<Patient>();
        g.run(2.0);
        assert!(!kneels(&mut g) && g.units().iter().all(|u| u.1 != Duty::Go), "{:?}", g.units());
        g.home();
        assert_eq!((g.kept(hurt), g.cared.len()), (10.0, usize::from(works)));
    }
}

#[test]
fn officers_are_told_once_that_nobody_comes() {
    // The medics are attacked beside them.
    let mut g = Game::new();
    let hurt = g.custody(12.0, -93.0, 10.0, true);
    assert!(g.until(90.0, kneels), "{:?}", g.units());
    g.stands_at(12.0, -40.0);
    let medic = g.crew()[0];
    g.hit(medic, Harm::Shot, false);
    g.run(1.5);
    assert_eq!(g.cared, [Aid::Begun, Aid::NoWay]);
    g.home();
    g.run(60.0);
    assert_eq!((g.kept(hurt), g.units().len(), g.cared.len()), (10.0, 0, 2));
    // For a new wish they come again.
    g.app.world_mut().entity_mut(hurt).remove::<Patient>();
    g.run(3.0);
    g.app.world_mut().entity_mut(hurt).insert(Patient { badly: false });
    assert!(g.until(90.0, |g| g.cared.last() == Some(&Aid::Patched)), "{:?}", (g.cared.clone(), g.units()));

    // Too far from the player, and where no ambulance can drive.
    let mut g = Game::new();
    g.custody(12.0, 200.0, 10.0, true);
    g.run(1.0);
    assert_eq!(g.cared, [Aid::NoWay]);
    let mut g = Game::new();
    g.app.world_mut().resource_mut::<Rescue>().roads = roads::Roads::default();
    g.custody(12.0, -93.0, 10.0, true);
    g.run(55.0);
    assert!(g.cared.is_empty());
    g.run(10.0);
    assert!(g.cared == [Aid::NoWay] && g.units().is_empty());
}

#[test]
fn medics_driven_back_by_shots_come_again_to_somebody_in_custody() {
    let mut g = Game::new();
    let hurt = g.custody(12.0, -93.0, 30.0, false);
    assert!(g.until(90.0, kneels), "{:?}", g.units());
    let by = g.me;
    g.app.world_mut().write_message(Fired { by, from: HERE, to: Vec3::X, hit: None });
    g.run(2.0);
    assert!(!g.works() && g.kept(hurt) == 30.0 && g.cared == [Aid::Begun], "{:?}", (g.cared.clone(), g.units()));
    assert!(g.until(90.0, |g| g.kept(hurt) == 60.0), "{:?}", g.units());
    assert_eq!(g.cared, [Aid::Begun, Aid::Begun, Aid::Patched]);
}

#[test]
fn medics_follow_somebody_in_custody_who_had_to_get_away_from_there() {
    let mut g = Game::new();
    let hurt = g.custody(12.0, -93.0, 30.0, false);
    assert!(g.until(90.0, kneels), "{:?}", g.units());
    let there = Vec3::new(20.0, 0.0, -90.0);
    g.app.world_mut().get_mut::<Body>(hurt).unwrap().at = there;
    assert!(g.until(30.0, |g| g.kept(hurt) == 60.0), "{:?}", g.units());
    let crew = g.crew();
    assert!(crew.iter().any(|c| g.app.world().get::<Body>(*c).unwrap().at.distance(there) < 2.0));
}

/// The way to them and the work went on for somebody who no longer was in custody, or ended for good.
#[test]
fn whoever_dies_before_the_medics_are_done_is_looked_after_like_others_who_lie_there() {
    for works in [false, true] {
        for badly in [false, true] {
            let mut g = Game::new();
            let hurt = g.custody(12.0, -93.0, 10.0, badly);
            assert!(g.until(90.0, |g| if works { kneels(g) } else { !g.units().is_empty() }), "{:?}", g.units());
            g.hit(hurt, Harm::Fist, true);
            g.app.world_mut().entity_mut(hurt).remove::<Patient>();
            let vans = g.units().len();
            // A criminal who died does not get up again.
            assert!(g.until(120.0, |g| !g.there(hurt)), "{works} {badly}: {:?}", g.units());
            assert_eq!((vans, g.units().len()), (1, 1), "the same ambulance");
            assert_eq!(g.cared.len(), usize::from(works), "{:?}", g.cared);
            g.home();
        }
    }
}

#[test]
fn an_engine_that_a_friend_is_near_is_not_cleared_away() {
    let mut g = Game::new();
    g.parked("core", 20.0, -98.0, 1.0);
    g.put(Role::Civilian, 26.0, -90.0);
    truck_from_the_west(&mut g);
    assert!(g.until(120.0, |g| g.units().iter().any(|u| u.1 == Duty::Leave)), "{:?}", g.units());
    let trucks = g.units().len();
    // Somebody is near wherever it is: a friend every 200 m. Set now, so that it has no say in who was made here.
    let others = (-15..=15).flat_map(|x| (-15..=15).map(move |z| (Vec3::new(x as f32 * 200.0, 0.0, z as f32 * 200.0), 0.0))).collect();
    g.app.insert_resource(oc_contract::Turf { me: Vec3::ZERO, others });
    let me = g.me;
    g.app.world_mut().get_mut::<Body>(me).unwrap().at.x = -2000.0;
    g.run(60.0);
    assert_eq!(g.units().len(), trucks, "it went from before the friend");
}
