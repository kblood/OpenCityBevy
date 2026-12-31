//! The whole plugin on bare ground with only the lines' own lanes, and a small stand-in for core and the water.

use super::*;
use crate::{
    depot::{CLERK, STANDS},
    ferry::LANDINGS,
    from_frame, shift,
    tram::STATIONS,
    wants::{Hangs, Shows, Steer},
};
use oc_city::{collide::World as Solids, export::City};
use oc_contract::{Action, Crash, Held, Motion, Owner, Pedals, Role, Walk, Wallet, Wanted};
use std::{collections::BTreeMap, sync::Arc};

/// A short lane at every stop, and a straight way from each to the next of its line.
fn graph() -> String {
    let point = |p: Vec2| format!("[{},{}]", p.x, p.y);
    let name = |p: Place| format!("{}:{}", p.stop().lane, p.stop().way);
    let mut rows = BTreeMap::new();
    for p in Place::all() {
        let s = p.stop();
        let next = Place { stop: (p.stop + 1) % LINES[p.line].stops.len(), ..p };
        let (a, b, c) = (s.lane - s.way * 10.0, s.lane + s.way * 15.0, next.stop().lane - next.stop().way * 10.0);
        let mut row = |kind: &str, from: String, to: String, a: Vec2, b: Vec2| {
            let text = format!(r#"{{"kind":"{kind}","from":"{from}","to":"{to}","path":[{},{}]}}"#, point(a), point(b));
            rows.insert(from + &to, text);
        };
        row("lane", format!("{}<", name(p)), format!("{}>", name(p)), a, b);
        row("connector", format!("{}>", name(p)), format!("{}<", name(next)), b, c);
    }
    format!(r#"{{"lanes":[{}]}}"#, rows.into_values().collect::<Vec<_>>().join(","))
}

/// What core and the water do, as far as this crate notices.
fn stand_in(
    mut commands: Commands,
    mut clock: ResMut<Clock>,
    mut asked: ParamSet<(
        MessageReader<MakePerson>,
        MessageReader<MakeCar>,
        MessageReader<GetIn>,
        MessageReader<GetOut>,
        MessageReader<Teleport>,
        MessageReader<Release>,
    )>,
    mut cars: Query<(&mut Body, &mut Vehicle, Option<&Steer>), Without<Person>>,
    mut people: Query<(&mut Body, Option<&Seated>, Entity), With<Person>>,
    mut told: MessageWriter<GotIn>,
    mut left: MessageWriter<GotOut>,
) {
    clock.dt = 0.05;
    clock.seconds += 0.05;
    for m in asked.p0().read() {
        let body = Body { at: m.at, yaw: m.yaw, velocity: Vec3::ZERO, half: Vec3::new(0.3, 0.9, 0.3) };
        commands.entity(m.entity).insert((body, Person { role: m.role, seed: m.seed }, Walk::default(), Act::Move, Owner(m.owner)));
    }
    for m in asked.p1().read() {
        let half = if m.model == crate::ferry::MODEL { Vec3::new(1.7, 1.0, 4.5) } else { HALF };
        let vehicle = Vehicle { model: m.model.clone(), paint: m.paint, keeper: m.keeper, shape: 1.0, ..Vehicle::default() };
        commands.entity(m.entity).insert((
            Body { at: m.at, yaw: m.yaw, velocity: Vec3::ZERO, half },
            vehicle,
            m.motion,
            Pedals::default(),
            Owner(m.owner),
        ));
    }
    for m in asked.p2().read() {
        let Ok((_, mut car, _)) = cars.get_mut(m.car) else { continue };
        if car.seats[m.seat as usize].is_none() {
            car.seats[m.seat as usize] = Some(m.who);
            commands.entity(m.who).insert(Seated { car: m.car, seat: m.seat });
            told.write(GotIn { who: m.who, car: m.car, seat: m.seat, pulled_out: None });
        }
    }
    let outs: Vec<(Entity, Option<Seated>, Option<Vec3>)> = asked
        .p3()
        .read()
        .map(|m| {
            let sits = people.get(m.who).ok().and_then(|p| p.1.copied());
            (m.who, sits, sits.and_then(|s| cars.get(s.car).ok()).map(|c| from_frame(c.0.at, c.0.yaw, BESIDE)))
        })
        .collect();
    let mut stands = |who: Entity, at: Option<Vec3>, sits: Option<Seated>, commands: &mut Commands| {
        if let Some(s) = sits {
            if let Ok((_, mut car, _)) = cars.get_mut(s.car) {
                car.seats[s.seat as usize] = None;
            }
            commands.entity(who).remove::<Seated>();
            left.write(GotOut { who, car: s.car });
        }
        if let (Some(at), Ok((mut body, ..))) = (at, cars.get_mut(who)) {
            body.at = at;
        }
    };
    for (who, sits, beside) in outs {
        stands(who, None, sits, &mut commands);
        if let (Some(beside), Ok((mut body, ..))) = (beside, people.get_mut(who)) {
            body.at = beside;
        }
    }
    for m in asked.p4().read() {
        let sits = people.get(m.who).ok().and_then(|p| p.1.copied());
        stands(m.who, Some(m.at), sits, &mut commands);
        if let Ok((mut body, ..)) = people.get_mut(m.who) {
            body.at = m.at;
        }
    }
    for m in asked.p5().read() {
        commands.entity(m.entity).insert(Owner(m.to));
    }
    for (mut body, _, steer) in &mut cars {
        let Some(steer) = steer else { continue };
        let way = Vec3::new(steer.to.x, body.at.y, steer.to.y) - body.at;
        let step = way.clamp_length_max(0.6);
        (body.at, body.velocity) = (body.at + step, if way.length() > 1.0 { step / 0.05 } else { Vec3::ZERO });
    }
    for (mut body, seated, who) in &mut people {
        if let Some(s) = seated
            && let Ok((car, vehicle, _)) = cars.get(s.car)
            && vehicle.seats[s.seat as usize] == Some(who)
        {
            body.at = car.at;
        }
    }
}

/// On the pavement before the front door of a bus.
const BESIDE: Vec3 = Vec3::new(-1.9, 0.0, 4.75);

struct Game {
    app: App,
    me: Entity,
    paid: Vec<i64>,
}
impl Game {
    fn new(at: Vec3, forward: Vec3) -> Game {
        let mut app = App::new();
        app.configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain());
        app.add_message::<MakePerson>().add_message::<MakeCar>().add_message::<GetIn>().add_message::<GetOut>().add_message::<Release>();
        app.add_message::<Teleport>().add_message::<Pay>().add_message::<Say>().add_message::<PlaySound>().add_message::<Notice>();
        app.add_message::<GotIn>().add_message::<GotOut>().add_message::<Crime>().add_message::<Alarm>().add_message::<Crash>();
        app.init_resource::<Blips>().init_resource::<Prompt>().init_resource::<Pressed>().init_resource::<Held>().init_resource::<Wanted>();
        app.insert_resource(Clock { hour: 12.0, ..Clock::default() }).insert_resource(Wallet { cash: 100, ..default() });
        app.insert_resource(View { eye: at + Vec3::Y * 2.0, forward });
        let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(vec![])), folder: "none".into() });
        app.add_plugins(TransitPlugin).add_systems(Update, stand_in.after(Phase::Think).before(Phase::Move));
        let routes = lines::routes(&Roads::parse(&graph()).unwrap()).unwrap();
        let mut lights = Lights::default();
        let mut office = app.world_mut().resource_mut::<Office>();
        office.loaded = true;
        office.open(routes, &mut lights);
        app.insert_resource(lights).insert_resource(Hangline { clock: 0.0, open: true });
        let body = Body { at, yaw: 0.0, velocity: Vec3::ZERO, half: Vec3::new(0.3, 0.9, 0.3) };
        let me = app
            .world_mut()
            .spawn((body, Person { role: Role::Player, seed: 1 }, Walk::default(), Act::Move, Motion::Free, Player, Owner("core")))
            .id();
        Game { app, me, paid: vec![] }
    }
    /// One frame, with E pressed or not. Gives the prompt.
    fn tick(&mut self, tap: bool) -> String {
        let world = self.app.world_mut();
        *world.resource_mut::<Prompt>() = Prompt::default();
        world.resource_mut::<Pressed>().just = if tap { vec![Action::Interact] } else { vec![] };
        self.app.update();
        let world = self.app.world_mut();
        self.paid.extend(world.resource_mut::<Messages<Pay>>().drain().map(|p| p.amount));
        world.resource::<Prompt>().text.clone()
    }
    /// Until the prompt has these words. Waits with E where that is offered.
    fn until(&mut self, words: &str, seconds: u32) {
        let mut text = String::new();
        for _ in 0..seconds * 20 {
            text = self.tick(text.contains("E  WAIT") && !text.contains(words));
            if text.contains(words) {
                return;
            }
        }
        panic!("no \"{words}\" in {seconds} s, but \"{text}\"");
    }
    fn at(&self) -> Vec3 {
        self.app.world().get::<Body>(self.me).unwrap().at
    }
    fn get<C: Component>(&self, who: Entity) -> &C {
        self.app.world().get::<C>(who).unwrap()
    }
    fn stars(&mut self, stars: u8) {
        self.app.world_mut().resource_mut::<Wanted>().stars = stars;
    }
    /// As the hospital, the police, a mission or a saved game do it.
    fn sent_to(&mut self, at: Vec3) {
        let who = self.me;
        self.app.world_mut().write_message(Teleport { who, at, yaw: 0.0 });
        (0..4).for_each(|_| _ = self.tick(false));
    }
    fn has<C: Component>(&self) -> bool {
        self.app.world().get::<C>(self.me).is_some()
    }
}

#[test]
fn a_bus_comes_and_takes_the_player_along_until_it_is_stolen() {
    let stop = &LINES[0].stops[1];
    let at = stop.shelter + stop.way * 3.0 - crate::right(crate::yaw_of(stop.way)) * 1.5;
    let mut g = Game::new(Vec3::new(at.x, 0.16, at.y), Vec3::Z);
    g.until("E  RIDE LINE 10 LAKE ROAD", 240);
    g.tick(true);
    // They pay at the seat.
    g.tick(false);
    assert!(g.has::<Seated>() && g.paid == [-3], "{:?}", g.paid);
    g.until("NEXT LEDGER HIGH · E  SKIP TO IT", 1);
    // It sets off by itself.
    let from = g.at();
    (0..200).for_each(|_| _ = g.tick(false));
    assert!(g.at().distance(from) > 5.0, "it stands");
    g.tick(true);
    let to = LINES[0].stops[2].lane;
    assert!(flat(g.at()).distance(to) < 8.0, "{} is not {to}", g.at());
    g.until("F  GET OFF", 1);
    // The player takes the wheel, as core tells it.
    let bus = g.app.world().get::<Seated>(g.me).unwrap().car;
    assert_eq!(g.app.world().get::<Shows>(bus), Some(&Shows(10)));
    let driver = g.app.world().get::<Vehicle>(bus).unwrap().seats[0].unwrap();
    g.app.world_mut().get_mut::<Vehicle>(bus).unwrap().seats[..2].copy_from_slice(&[Some(g.me), None]);
    g.app.world_mut().entity_mut(bus).insert(Owner("core"));
    g.app.world_mut().entity_mut(driver).remove::<Seated>();
    let out = from_frame(g.get::<Body>(bus).at, g.get::<Body>(bus).yaw, BESIDE);
    g.app.world_mut().get_mut::<Body>(driver).unwrap().at = out;
    let me = g.me;
    g.app.world_mut().entity_mut(me).insert(Seated { car: bus, seat: 0 });
    (0..40).for_each(|_| _ = g.tick(false));
    let world = g.app.world();
    assert_eq!(world.get::<Owner>(driver), Some(&Owner("people")), "the driver goes home");
    let office = world.resource::<Office>();
    assert!(office.fleet.iter().all(|c| c.real.as_ref().is_none_or(|r| r.car != bus)));
    assert_eq!(office.fleet.iter().filter(|c| c.away > world.resource::<Clock>().seconds + 100.0).count(), 1);
}

#[test]
fn whoever_waits_beside_the_shelter_gets_on() {
    for (at, line) in [([-13.8, -32.0], "10 LAKE ROAD"), ([295.4, 478.2], "20 QUAYSIDE"), ([-88.4, 13.8], "30 IBIS AVENUE")] {
        let mut g = Game::new(Vec3::new(at[0], 0.16, at[1]), Vec3::Z);
        g.until(&format!("E  RIDE LINE {line}"), 240);
        let text = g.tick(true);
        assert!(!text.contains("F  TAKE"), "the door is too far for that: {text}");
        g.tick(false);
        assert!(g.has::<Seated>() && g.paid == [-3], "{line}: {:?}", g.paid);
    }
}

#[test]
fn a_bus_takes_passengers_again_after_the_driver_lowers_their_hands() {
    let stop = &LINES[0].stops[1];
    let at = stop.shelter + stop.way * 3.0 - crate::right(crate::yaw_of(stop.way)) * 1.5;
    let mut g = Game::new(Vec3::new(at.x, 0.16, at.y), Vec3::Z);
    g.until("E  RIDE LINE 10 LAKE ROAD", 240);
    let world = g.app.world_mut();
    let now = world.resource::<Clock>().seconds;
    let driver = {
        let Office { fleet, routes, .. } = world.resource_mut::<Office>().into_inner();
        let coach = fleet.iter_mut().find(|c| c.run.line == 0 && c.real.is_some() && c.run.halted(&routes[0]) == Some(1)).unwrap();
        coach.empty = true;
        let real = coach.real.as_mut().unwrap();
        real.robbed = now + 0.15;
        real.driver
    };
    world.entity_mut(driver).insert(Act::Sit);
    assert!(g.tick(false).contains("THE DRIVER WILL NOT LET YOU ON"));
    assert_eq!(*g.get::<Act>(driver), Act::HandsUp);
    (0..5).for_each(|_| _ = g.tick(false));
    assert_eq!(*g.get::<Act>(driver), Act::Sit);
    assert!(g.tick(true).contains("E  RIDE LINE 10 LAKE ROAD"));
    assert!(g.has::<Seated>());
}

#[test]
fn a_bus_that_cannot_appear_in_view_comes_from_farther_back() {
    // They look at the stop while a bus stands there that has no body yet, and then go and wait beside it.
    let mut g = Game::new(Vec3::new(-13.0, 0.16, -80.0), Vec3::Z);
    let mut office = g.app.world_mut().resource_mut::<Office>();
    let s = office.routes[0].stops[1];
    let coach = office.fleet.iter_mut().find(|c| c.run.line == 0).unwrap();
    (coach.run.s, coach.run.stands) = (s, 9.0);
    g.tick(false);
    let me = g.me;
    g.app.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::new(-13.8, 0.16, -32.0);
    // Without E: the bus is on its way. The one behind it is minutes away.
    assert!((0..50 * 20).any(|_| g.tick(false).contains("E  RIDE LINE 10 LAKE ROAD")), "no bus in 50 s");
}

#[test]
fn the_player_rides_the_hangline() {
    let s = &STATIONS[2];
    let mut g = Game::new(s.off(1.0), Vec3::X);
    g.until("E  RIDE THE HANGLINE TO", 400);
    g.tick(true);
    g.tick(false);
    assert!(g.has::<Hangs>() && g.paid == [-2]);
    g.until("E  SKIP TO IT", 20);
    (0..60).for_each(|_| _ = g.tick(false));
    assert!((g.at().x - s.x()).abs() > 3.0 && g.at().y > 5.0);
    g.tick(true);
    g.until("E  GET OFF", 1);
    g.tick(true);
    // Over the sill on their own feet, a small step at a time.
    for _ in 0..50 {
        let was = g.at();
        g.tick(false);
        assert!(g.at().distance(was) < 0.12, "{was} to {}", g.at());
    }
    let there = STATIONS.iter().position(|s| s.holds(g.at()));
    assert!(there == Some(1) || there == Some(3), "{}", g.at());
    assert!(!g.has::<Hangs>() && g.app.world().get::<Motion>(g.me) == Some(&Motion::Free));
    // Somebody else moves the player in the middle of a ride.
    g.until("E  RIDE THE HANGLINE TO", 400);
    g.tick(true);
    g.tick(false);
    let me = g.me;
    g.app.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::new(300.0, 0.0, 300.0);
    g.tick(false);
    assert!(!g.has::<Hangs>() && g.at().x == 300.0);
}

#[test]
fn the_ferry_carries_the_player_to_the_next_landing() {
    let mut g = Game::new(LANDINGS[0].deck(), Vec3::NEG_X);
    g.until("E  FERRY TO HARBOR PIER - $4", 300);
    g.tick(true);
    g.tick(false);
    assert!(g.has::<Seated>() && g.paid == [-4], "{:?}", g.paid);
    g.until("FERRY TO HARBOR PIER · E  SKIP TO IT", 40);
    (0..40).for_each(|_| _ = g.tick(false));
    assert!(g.at().z > LANDINGS[0].berth.y + 5.0, "it does not sail");
    g.tick(true);
    g.until("HARBOR PIER · F  GET OFF", 1);
    let me = g.me;
    g.app.world_mut().write_message(GetOut { who: me, dive: false });
    (0..3).for_each(|_| _ = g.tick(false));
    // From here on it is the water that lets them walk: nobody puts them anywhere.
    assert!(g.at().distance(LANDINGS[1].deck()) > 0.5 && !g.has::<Seated>(), "{}", g.at());
    g.sent_to(LANDINGS[1].deck());
    // Without its skipper it is no ferry any more.
    let boat = g.app.world().resource::<Office>().ferries[0].boat.unwrap();
    g.app.world_mut().get_mut::<Vehicle>(boat.car).unwrap().seats[0] = None;
    g.tick(false);
    assert!(g.app.world().resource::<Office>().ferries[0].boat.is_none());
    g.until("NO FERRY FOR NOW", 1);
}

/// There the water once answered the key itself, and the ferry left it alone.
#[test]
fn the_ferry_is_boarded_from_close_to_its_hull_too() {
    let mut g = Game::new(LANDINGS[0].deck(), Vec3::NEG_X);
    g.until("E  FERRY TO HARBOR PIER - $4", 300);
    let boat = g.app.world().resource::<Office>().ferries[0].boat.unwrap().car;
    let side = g.get::<Body>(boat).at.x - 1.7;
    let me = g.me;
    g.app.world_mut().get_mut::<Body>(me).unwrap().at.x = side - 0.6;
    assert!(g.tick(false).contains("E  FERRY TO HARBOR PIER"));
    g.tick(true);
    g.tick(false);
    assert!(g.has::<Seated>() && g.paid == [-4], "{:?}", g.paid);
}

#[test]
fn no_ferry_is_announced_that_has_no_body() {
    // They stand on the stage and look at the berth, or along the coast, while by the timetable it lies there or is about to.
    for (landing, look) in [(0, Vec3::X), (1, Vec3::X), (1, Vec3::Z), (1, Vec3::NEG_Z), (2, Vec3::X), (2, Vec3::NEG_Z)] {
        for early in [2.0, 40.0] {
            let mut g = Game::new(LANDINGS[landing].deck(), look);
            let trip = &mut g.app.world_mut().resource_mut::<Office>().ferries[0].trip;
            while !(trip.lies() && trip.from() == landing) {
                trip.pass(0.1, false);
            }
            (0..early as i32).for_each(|_| trip.back(1.0));
            let (mut said, mut came) = (None, false);
            for n in 0..60 * 20 {
                let text = g.tick(false);
                if text.contains("FERRY NOW") {
                    said.get_or_insert(n);
                }
                came = text.contains("E  FERRY TO");
                if came {
                    let early = n - said.unwrap_or(n);
                    assert!(early < 14 * 20, "{landing} {look}: NOW is said {} s too early", early / 20);
                    break;
                }
            }
            assert!(came, "{landing} {look}: no ferry in a minute");
        }
    }
}

#[test]
fn whoever_missed_the_ferry_can_wait_for_it_while_it_still_sails_away() {
    let mut g = Game::new(LANDINGS[0].deck(), Vec3::X);
    g.until("E  FERRY TO HARBOR PIER - $4", 300);
    let boat = g.app.world().resource::<Office>().ferries[0].boat.unwrap();
    // Up on the pontoon they do not hold it: it leaves without them.
    g.sent_to(LANDINGS[0].deck() - Vec3::X * 10.0);
    g.app.world_mut().resource_mut::<Office>().ferries[0].trip.stands = 0.01;
    g.tick(false);
    g.sent_to(LANDINGS[0].deck());
    assert!(!g.tick(false).contains("WAIT"), "it is just leaving");
    g.until("E  WAIT", 15);
    g.until("E  FERRY TO HARBOR PIER - $4", 30);
    let now = g.app.world().resource::<Office>().ferries[0].boat.unwrap();
    assert_eq!((now.car, now.skipper), (boat.car, boat.skipper), "the same boat");
}

const HOSPITAL: Vec3 = Vec3::new(-40.0, 0.2, 170.0);

/// On board of a car of the Hangline that is between two stations.
fn under_way() -> Game {
    let mut g = Game::new(STATIONS[2].off(1.0), Vec3::X);
    g.until("E  RIDE THE HANGLINE TO", 400);
    g.tick(true);
    g.until("E  SKIP TO IT", 20);
    g
}

#[test]
fn whoever_is_sent_elsewhere_from_the_hangline_stays_there() {
    let mut g = under_way();
    g.sent_to(HOSPITAL);
    assert!(g.at() == HOSPITAL && !g.has::<Hangs>(), "{}", g.at());
    assert_eq!(g.get::<Motion>(g.me), &Motion::Free);
}

#[test]
fn the_hangline_leaves_the_dead_and_the_fallen_as_they_are() {
    let mut g = under_way();
    let me = g.me;
    g.app.world_mut().entity_mut(me).insert(Act::Limp);
    let text = g.tick(false);
    let from = g.at().x;
    let text = text + &g.tick(true);
    assert!(text.is_empty(), "nobody presses E lying down: {text}");
    assert!(g.get::<Act>(me) == &Act::Limp && g.get::<Motion>(me) == &Motion::Free, "core can get them up again");
    assert!(g.has::<Hangs>() && g.at().x != from && g.at().y > 5.0, "they lie in the car, which goes on");
    g.app.world_mut().entity_mut(me).insert(Act::Move);
    assert!(g.tick(false).contains("HANGLINE"));
    assert_eq!(g.get::<Motion>(me), &Motion::Guided);
}

#[test]
fn nobody_skips_ahead_with_the_police_after_them() {
    let mut g = under_way();
    g.stars(2);
    let from = g.at();
    let text = g.tick(true);
    assert!(text.contains("HANGLINE") && !text.contains("SKIP"), "{text}");
    g.tick(false);
    assert!(g.at().distance(from) < 3.0, "{} {from}", g.at());
    g.stars(0);
    g.until("E  SKIP TO IT", 1);
}

#[test]
fn whoever_is_sent_elsewhere_from_the_ferry_stays_there_and_pays_for_the_next_ride() {
    let mut g = Game::new(LANDINGS[0].deck(), Vec3::NEG_X);
    g.until("E  FERRY TO HARBOR PIER - $4", 300);
    g.tick(true);
    g.tick(false);
    assert!(g.has::<Seated>());
    g.sent_to(HOSPITAL);
    assert!(g.at() == HOSPITAL && !g.has::<Seated>(), "{}", g.at());
    // Back again they pay again. With the police after them nobody takes them along.
    g.sent_to(LANDINGS[0].deck());
    g.until("E  FERRY TO", 600);
    g.stars(1);
    let text = g.tick(true);
    g.tick(false);
    assert!(text.contains("NO RIDE") && !g.has::<Seated>() && g.paid == [-4], "{text}");
    g.stars(0);
    g.until("E  FERRY TO", 1);
    g.tick(true);
    g.tick(false);
    assert_eq!(g.paid, [-4, -4]);
    // The skipper dies: the ferry goes no farther, and nobody lies at the helm.
    let boat = g.app.world().resource::<Office>().ferries[0].boat.unwrap();
    assert!(g.get::<Steer>(boat.car).to == LANDINGS[0].berth, "it is held at the pier");
    g.app.world_mut().entity_mut(boat.skipper).insert(Dead { since: 0.0, by: None });
    (0..3).for_each(|_| _ = g.tick(false));
    let office = g.app.world().resource::<Office>();
    assert!(office.ferries[0].boat.is_none() && !office.ferries[0].paid);
    assert!(g.get::<Vehicle>(boat.car).seats[0].is_none() && g.app.world().get::<Steer>(boat.car).is_none());
}

#[test]
fn a_thief_has_the_time_to_pull_the_driver_out() {
    let stop = &LINES[0].stops[1];
    let at = stop.shelter + stop.way * 3.0 - crate::right(crate::yaw_of(stop.way)) * 1.5;
    let mut g = Game::new(Vec3::new(at.x, 0.16, at.y), Vec3::Z);
    g.until("E  RIDE LINE 10 LAKE ROAD", 240);
    let office = g.app.world().resource::<Office>();
    let real = office.fleet.iter().filter_map(|c| c.real.as_ref()).min_by_key(|r| r.rig.pose().0.distance(at) as i32).unwrap();
    let (bus, driver) = (real.car, real.driver);
    // Core gives the bus to the thief as soon as they go for the door.
    g.app.world_mut().entity_mut(bus).insert(Owner("core"));
    (0..80).for_each(|_| _ = g.tick(false));
    assert_eq!(g.get::<Vehicle>(bus).seats[0], Some(driver), "still at the wheel after four seconds");
    (0..100).for_each(|_| _ = g.tick(false));
    assert!(g.get::<Vehicle>(bus).seats[0].is_none() && g.get::<Owner>(driver) == &Owner("people"));
}

#[test]
fn a_bus_whose_driver_is_shot_or_gone_rolls_out_with_the_brakes_on() {
    for shot in [true, false] {
        let stop = &LINES[0].stops[1];
        let at = stop.shelter + stop.way * 3.0 - crate::right(crate::yaw_of(stop.way)) * 1.5;
        let mut g = Game::new(Vec3::new(at.x, 0.16, at.y), Vec3::Z);
        g.until("E  RIDE LINE 10 LAKE ROAD", 240);
        let office = g.app.world().resource::<Office>();
        let real = office.fleet.iter().filter_map(|c| c.real.as_ref()).min_by_key(|r| r.rig.pose().0.distance(at) as i32).unwrap();
        let (bus, driver) = (real.car, real.driver);
        let mut ticks = 0;
        while g.get::<Body>(bus).velocity.length() < 2.0 {
            g.tick(false);
            ticks += 1;
            assert!(ticks < 1200, "it never goes on");
        }
        assert_eq!((g.get::<Vehicle>(bus).seats[0], g.get::<Motion>(bus)), (Some(driver), &Motion::Guided));
        if shot {
            g.app.world_mut().entity_mut(driver).insert(Dead { since: 0.0, by: None });
        } else {
            g.app.world_mut().get_mut::<Vehicle>(bus).unwrap().seats[0] = None;
            g.app.world_mut().entity_mut(driver).remove::<Seated>();
        }
        (0..3).for_each(|_| _ = g.tick(false));
        assert_eq!(g.get::<Motion>(bus), &Motion::Free, "shot: {shot}");
        assert!(g.get::<Pedals>(bus).handbrake && g.get::<Pedals>(bus).drive == 0.0, "shot: {shot}");
        assert_eq!(g.get::<Owner>(bus), &Owner("core"), "shot: {shot}");
    }
}

#[test]
fn a_press_is_for_what_is_shown() {
    let mut prompt = Prompt::default();
    prompt.offer(60, "E  STOP CALL");
    assert!(!press(&mut prompt, 21, "E  RIDE", true) && prompt.rank == 60);
    let mut prompt = Prompt::default();
    prompt.offer(5, "E  SHOP");
    assert!(!press(&mut prompt, 21, "E  RIDE", false) && press(&mut prompt, 21, "E  RIDE", true));
    // As core has it, the frame before counts: the call was still shown when the key came.
    prompt.offer(60, "E  STOP CALL");
    prompt.begin();
    assert!(!press(&mut prompt, 21, "E  RIDE", true) && prompt.text == "E  RIDE");
    prompt.begin();
    prompt.offer(60, "E  STOP CALL");
    assert!(press(&mut prompt, 21, "E  RIDE", true));
}

#[test]
fn a_concrete_barrier_is_in_the_way_and_a_post_or_a_beam_is_not() {
    use oc_city::collide::Kind;
    let solid = |at: [f32; 3], size: [f32; 3]| barrier(&Obb::new(at.into(), size.into(), 0.4, 0.0, Kind::Solid));
    let b = solid([8.0, 0.475, 3.0], [2.2, 0.95, 0.6]).unwrap();
    assert!((b.yaw - 0.4).abs() < 1e-4 && b.half.distance(Vec2::new(1.1, 0.3)) < 1e-5 && b.at == Vec2::new(8.0, 3.0));
    assert!(solid([0.0, 2.0, 0.0], [0.14, 4.0, 0.14]).is_none() && solid([0.0, 8.7, 0.0], [20.0, 0.8, 0.4]).is_none());
    assert!(solid([0.0, 0.02, 0.0], [3.0, 0.04, 3.0]).is_none());
}

// ---- work in a bus --------------------------------------------------------------------------------------------------------

/// At the wheel of the bus of a stand, as core puts the player there.
fn at_the_wheel(stand: usize) -> (Game, Entity) {
    let from = STANDS[stand].at - Vec2::Y * 60.0;
    // They look the other way while it is put there.
    let mut g = Game::new(Vec3::new(from.x, 0.16, from.y), Vec3::NEG_Z);
    (0..3).for_each(|_| _ = g.tick(false));
    let (bus, _) = g.duty().parked[stand].expect("a bus stands ready");
    let me = g.me;
    let world = g.app.world_mut();
    world.get_mut::<Vehicle>(bus).unwrap().seats[0] = Some(me);
    world.entity_mut(bus).insert((Owner("core"), Motion::Free));
    world.entity_mut(me).insert(Seated { car: bus, seat: 0 });
    g.tick(false);
    (g, bus)
}
impl Game {
    fn duty(&self) -> &shifts::Duty {
        &self.app.world().resource::<Office>().duty
    }
    fn shift(&mut self) -> &mut shifts::Shift {
        self.app.world_mut().resource_mut::<Office>().into_inner().duty.shift.as_mut().expect("a shift")
    }
    /// Puts the bus of the shift where it has to stand for its next stop.
    fn halt(&mut self) {
        let (car, line, next) = (self.shift().car, self.shift().line, self.shift().next);
        let stop = &LINES[line].stops[next];
        let at = shift::spot(stop);
        let mut body = self.app.world_mut().get_mut::<Body>(car).unwrap();
        (body.at, body.yaw, body.velocity) = (Vec3::new(at.x, 0.0, at.y), crate::yaw_of(stop.way), Vec3::ZERO);
        (0..10).for_each(|_| _ = self.tick(false));
    }
    /// Opens the doors, and whoever waits is before the front door at once. They get on one after the other. Gives how many did.
    fn take_on(&mut self) -> usize {
        self.until("E  OPEN THE DOORS", 1);
        self.tick(true);
        self.until("E  CLOSE THE DOORS", 8);
        let folk: Vec<Entity> = self.shift().folk.iter().map(|w| w.who).collect();
        let bus = *self.get::<Body>(self.duty().shift.as_ref().unwrap().car);
        for who in &folk {
            self.app.world_mut().get_mut::<Body>(*who).unwrap().at = from_frame(bus.at, bus.yaw, BESIDE);
        }
        (0..90).for_each(|_| _ = self.tick(false));
        folk.len() - self.shift().folk.len()
    }
}

#[test]
fn a_shift_goes_from_stop_to_stop_and_pays_for_care() {
    let (mut g, bus) = at_the_wheel(0);
    assert_eq!(g.app.world().get::<Shows>(bus), Some(&Shows(10)));
    g.until("E  START A SHIFT ON LINE 10", 1);
    g.tick(true);
    let office = g.app.world().resource::<Office>();
    let coach = office.duty.shift.as_ref().unwrap().coach;
    assert!(office.fleet[coach].off && office.fleet.iter().filter(|c| c.off).count() == 1, "it drives in the place of one of the line");
    g.tick(false);
    let aim = g.app.world().resource::<WorkGoal>().0.clone().unwrap();
    assert!(aim.text.starts_with("Line 10: Ledger High, ") && aim.count == Some((0, 8)) && aim.left.is_none(), "{aim:?}");
    // The first stop, by day: somebody waits, gets on and pays.
    g.halt();
    let on = g.take_on();
    assert!((1..=3).contains(&on) && g.paid == vec![3; on], "{on} {:?}", g.paid);
    assert!(g.get::<Vehicle>(bus).seats[3].is_some());
    g.tick(true);
    assert_eq!(g.paid.last(), Some(&15), "on time and soft");
    assert_eq!((g.shift().served, g.shift().next), (1, 6));
    // At the next one somebody gets off, on the pavement.
    let first = g.shift().riders[0].who;
    g.shift().riders.iter_mut().for_each(|r| r.to = 7);
    g.shift().riders[0].to = 6;
    g.halt();
    g.take_on();
    assert!(g.app.world().get::<Seated>(first).is_none() && g.get::<Owner>(first) == &Owner("people"));
    let stop = &LINES[0].stops[6];
    assert!(flat(g.get::<Body>(first).at).distance(stop.shelter) < 6.0);
    g.tick(true);
    assert_eq!(g.paid.last(), Some(&15));
    // Much later the third one is too late, and still paid.
    g.app.world_mut().resource_mut::<Clock>().seconds += 100.0;
    g.halt();
    assert!(g.app.world().resource::<WorkGoal>().0.as_ref().unwrap().text.contains(" s late"));
    g.take_on();
    g.tick(true);
    assert_eq!(g.paid.last(), Some(&10));
    assert!(g.app.world().resource::<Office>().fleet[coach].real.is_none(), "the line's own bus keeps away");
}

#[test]
fn a_whole_shift_ends_with_a_bonus() {
    let (mut g, _) = at_the_wheel(2);
    g.until("E  START A SHIFT ON LINE 20", 1);
    g.tick(true);
    for n in 0..5 {
        g.halt();
        let on = g.take_on();
        assert!(n < 4 || on == 0, "nobody gets on at the last stop");
        g.tick(true);
    }
    assert!(g.duty().shift.is_none());
    let extra: Vec<i64> = g.paid.iter().copied().filter(|p| *p != 3).collect();
    assert_eq!(extra, [15, 15, 15, 15, 15, 40]);
    // Everybody gets off, and the next shift can begin.
    (0..60).for_each(|_| _ = g.tick(false));
    let bus = g.app.world().get::<Seated>(g.me).unwrap().car;
    assert!(g.get::<Vehicle>(bus).seats[1..].iter().all(Option::is_none));
    g.until("E  START A SHIFT ON LINE 20", 1);
}

#[test]
fn leaving_the_bus_ends_the_shift() {
    let (mut g, bus) = at_the_wheel(1);
    g.until("E  START A SHIFT ON LINE 30", 1);
    g.tick(true);
    g.halt();
    assert!(g.take_on() > 0);
    let rider = g.shift().riders[0].who;
    let who = g.me;
    g.app.world_mut().write_message(GetOut { who, dive: false });
    (0..60).for_each(|_| _ = g.tick(false));
    assert!(g.duty().shift.is_none() && g.app.world().resource::<WorkGoal>().0.is_none());
    assert!(!g.app.world().resource::<Work>().on);
    assert!(g.get::<Vehicle>(bus).seats.iter().all(Option::is_none), "the passengers get off, too");
    assert_eq!(g.get::<Owner>(rider), &Owner("people"));
    let world = g.app.world();
    let (office, now) = (world.resource::<Office>(), world.resource::<Clock>().seconds);
    assert!(office.fleet.iter().all(|c| !c.off));
    assert_eq!(office.fleet.iter().filter(|c| c.away > now + 30.0).count(), 1, "the line's own bus comes back in a while");
}

#[test]
fn whoever_drives_wildly_drives_alone() {
    let (mut g, bus) = at_the_wheel(1);
    g.until("E  START A SHIFT", 1);
    g.tick(true);
    g.halt();
    let on = g.take_on();
    g.tick(true);
    assert!(on > 0 && g.shift().riders.len() == on);
    g.app.world_mut().get_mut::<Body>(bus).unwrap().velocity = Vec3::X * 10.0;
    g.app.world_mut().write_message(Crash { car: bus, other: None, speed: 20.0, at: Vec3::ZERO });
    (0..5).for_each(|_| _ = g.tick(false));
    assert!(g.shift().fled && g.shift().riders.len() == on, "nobody jumps off while it rolls");
    g.app.world_mut().get_mut::<Body>(bus).unwrap().velocity = Vec3::ZERO;
    (0..5).for_each(|_| _ = g.tick(false));
    assert!(g.shift().riders.is_empty() && g.shift().walkouts == 1);
    // The second time the control room has had enough.
    g.shift().fled = true;
    g.tick(false);
    assert!(g.duty().shift.is_none());
}

#[test]
fn no_shift_with_the_police_or_other_work_about() {
    let (mut g, _) = at_the_wheel(0);
    g.stars(1);
    assert!(g.tick(true).contains("NO SHIFT WITH THE POLICE"));
    g.stars(0);
    g.app.world_mut().resource_mut::<Elsewhere>().0 = true;
    assert!(g.tick(true).contains("OTHER WORK") && g.duty().shift.is_none());
    g.app.world_mut().resource_mut::<Elsewhere>().0 = false;
    g.until("E  START A SHIFT", 1);
    g.tick(true);
    assert!(g.duty().shift.is_some());
    // The phone ends it.
    g.app.world_mut().write_message(AskWork);
    g.tick(false);
    assert!(g.duty().shift.is_none());
    g.until("E  START A SHIFT", 1);
    g.tick(true);
    g.stars(2);
    g.tick(false);
    assert!(g.duty().shift.is_none());
}

#[test]
fn the_depot_has_its_buses_and_somebody_to_ask() {
    let (mut g, _) = at_the_wheel(0);
    // The bay stays empty for a while. The others are full.
    (0..100).for_each(|_| _ = g.tick(false));
    let there: Vec<bool> = g.duty().parked.iter().map(Option::is_some).collect();
    assert_eq!(there, [false, true, true, false, false]);
    let who = g.me;
    g.sent_to(Vec3::new(CLERK.x, 0.0, CLERK.y - 1.6));
    assert!(g.tick(true).contains("E  ASK ABOUT DRIVING A BUS") && g.duty().asked == 1);
    // The phone shows the way, until it is asked again.
    g.app.world_mut().write_message(AskWork);
    g.tick(false);
    let aim = g.app.world().resource::<WorkGoal>().0.clone().unwrap();
    assert!(aim.text.starts_with("Take the bus of line 20 at the depot"), "{aim:?}");
    g.app.world_mut().write_message(AskWork);
    g.tick(false);
    assert!(g.app.world().resource::<WorkGoal>().0.is_none());
    // Shots drive the clerk away.
    let at = g.at();
    g.app.world_mut().write_message(Alarm { at, kind: oc_contract::AlarmKind::Gunshot, by: Some(who), reach: 100.0 });
    (0..2).for_each(|_| _ = g.tick(false));
    assert!(g.duty().clerk.is_none());
}

#[test]
fn the_same_bus_has_another_full_fare_box_after_four_minutes() {
    let stop = &LINES[0].stops[1];
    let at = stop.shelter + stop.way * 3.0 - crate::right(crate::yaw_of(stop.way)) * 1.5;
    let mut g = Game::new(Vec3::new(at.x, 0.16, at.y), Vec3::Z);
    g.until("E  RIDE LINE 10 LAKE ROAD", 240);
    let office = g.app.world().resource::<Office>();
    let bus = office
        .fleet
        .iter()
        .filter(|c| c.run.line == 0 && c.run.halted(&office.routes[0]) == Some(1))
        .find_map(|c| c.real.as_ref())
        .unwrap()
        .car;
    let body = g.get::<Body>(bus);
    let target = from_frame(body.at, body.yaw, crate::bus::TO_DRIVER) + Vec3::Y * 1.2;
    let eye = target + Vec3::X * 2.0;
    g.app.insert_resource(View { eye, forward: Vec3::NEG_X });
    g.app.insert_resource(Held { aiming: true, weapon: "pistol".into(), ..default() });
    g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = eye.with_y(0.16);
    let at = g.app.world().resource::<Clock>().seconds;
    assert!(g.tick(true).contains("DEMAND THE FARE BOX"));
    let [first] = g.paid[..] else { panic!("fare box did not pay") };
    assert!(first > 0);

    // The driver is still at the stop in the test, with the time advanced independently of motion.
    g.app.world_mut().resource_mut::<Clock>().seconds = at + 239.0;
    assert!(!g.tick(true).contains("DEMAND THE FARE BOX"));
    assert_eq!(g.paid, [first]);
    g.app.world_mut().resource_mut::<Clock>().seconds = at + 240.0;
    assert!(g.tick(true).contains("DEMAND THE FARE BOX"));
    assert_eq!(g.paid, [first, first]);
}

#[test]
fn a_bus_at_its_stand_is_not_taken_from_under_a_friend() {
    let stand = &crate::depot::STANDS[0];
    let beside = Vec3::new(stand.at.x, 0.0, stand.at.y);
    let mut g = Game::new(beside + Vec3::Z * 100.0, Vec3::Z);
    let parked = |g: &Game| g.app.world().resource::<Office>().duty.parked[0].map(|p| p.0);
    (0..40).for_each(|_| _ = g.tick(false));
    let bus = parked(&g).expect("a bus at the stand");
    g.app.insert_resource(Turf { me: beside + Vec3::X * 1000.0, others: vec![(beside, 0.0)] });
    g.sent_to(beside + Vec3::X * 1000.0);
    (0..100).for_each(|_| _ = g.tick(false));
    assert!(parked(&g) == Some(bus) && g.app.world().get_entity(bus).is_ok(), "the bus went with a friend beside it");
    g.app.world_mut().remove_resource::<Turf>();
    (0..10).for_each(|_| _ = g.tick(false));
    assert!(g.app.world().get_entity(bus).is_err());
}

#[test]
fn a_bus_on_its_route_is_not_taken_from_under_a_friend() {
    let stop = &LINES[0].stops[1];
    let at = stop.shelter + stop.way * 3.0 - crate::right(crate::yaw_of(stop.way)) * 1.5;
    let mut g = Game::new(Vec3::new(at.x, 0.16, at.y), Vec3::Z);
    g.until("E  RIDE LINE 10 LAKE ROAD", 240);
    let office = g.app.world().resource::<Office>();
    let real = office.fleet.iter().filter_map(|c| c.real.as_ref()).min_by_key(|r| r.rig.pose().0.distance(at) as i32).unwrap();
    let bus = real.car;
    let there = g.get::<Body>(bus).at;
    g.app.insert_resource(Turf { me: there + Vec3::X * 1000.0, others: vec![(there, 0.0)] });
    g.sent_to(there + Vec3::X * 1000.0);
    (0..100).for_each(|_| _ = g.tick(false));
    assert!(g.app.world().get_entity(bus).is_ok(), "the bus went with a friend beside it");
    g.app.world_mut().remove_resource::<Turf>();
    (0..10).for_each(|_| _ = g.tick(false));
    assert!(g.app.world().get_entity(bus).is_err());
}
