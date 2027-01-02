//! The whole plugin in a made-up city of one block, with a small stand-in for core.

mod custody;
mod hide;
mod levels;
mod stops;
mod tactics;
mod talk;

use super::*;
use crate::{
    SEA,
    course::{Answer, Outcome},
    roads::tests::block,
    wants::{AirCall, Arrested, ClearStars, Cuffed, Helicopter, Learned, Report, ReportStopped, SendAir, SetStars, SpikeStrip, Spotted},
};
use oc_city::{
    collide::{Kind, Obb},
    export::City,
};
use oc_contract::{
    AlarmKind, Blips, Crash, CrimeKind, Died, Fired, GotIn, GotOut, Health, OffRoad, Owner, Pedals, Prompt, Release, Restored, View, Walk,
    Weather,
};
use std::sync::Arc;

/// What core and combat do, as far as the police notice.
fn stand_in(
    mut commands: Commands,
    mut clock: ResMut<Clock>,
    mut news: ParamSet<(MessageReader<MakePerson>, MessageReader<MakeCar>, MessageReader<GetIn>, MessageReader<GetOut>)>,
    mut release: MessageReader<Release>,
    mut cars: Query<(&mut Body, &mut Vehicle, &Pedals, &Motion), Without<Person>>,
    mut people: Query<(Entity, &mut Body, &Walk, Option<&Seated>, Has<Dead>), With<Person>>,
) {
    clock.dt = 0.05;
    clock.seconds += 0.05;
    let dt = clock.dt;
    for m in release.read() {
        commands.entity(m.entity).insert(Owner(m.to));
    }
    for m in news.p0().read() {
        let half = Vec3::new(0.3, 0.9, 0.3);
        commands.entity(m.entity).insert((
            Body { at: m.at, yaw: m.yaw, velocity: Vec3::ZERO, half },
            oc_contract::Pitch::default(),
            Person { role: m.role, seed: m.seed },
            (Walk::default(), Act::Move, Owner(m.owner), Health { now: 100.0, full: 100.0, armour: 0.0 }),
        ));
    }
    for m in news.p1().read() {
        let half = Vec3::new(1.158, 0.87, 2.383);
        let vehicle = Vehicle { model: m.model.clone(), paint: m.paint, keeper: m.keeper, shape: 1.0, ..Vehicle::default() };
        commands.entity(m.entity).insert((
            Body { at: m.at, yaw: m.yaw, velocity: Vec3::ZERO, half },
            oc_contract::Pitch::default(),
            vehicle,
            m.motion,
            Pedals::default(),
            Owner(m.owner),
        ));
    }
    for m in news.p2().read().copied().collect::<Vec<_>>() {
        if let Ok((_, mut car, ..)) = cars.get_mut(m.car)
            && car.seats[m.seat as usize].is_none_or(|s| m.force || s == m.who || people.get(s).is_ok_and(|p| p.4))
        {
            if let Some(old) = car.seats[m.seat as usize].replace(m.who).filter(|old| *old != m.who) {
                commands.entity(old).remove::<Seated>();
            }
            commands.entity(m.who).insert(Seated { car: m.car, seat: m.seat });
            if m.force {
                // As core does.
                commands.entity(m.car).insert(Owner("core"));
            }
        }
    }
    for m in news.p3().read().copied().collect::<Vec<_>>() {
        let Ok((_, mut body, _, Some(seated), _)) = people.get_mut(m.who) else { continue };
        let Ok((car, mut vehicle, ..)) = cars.get_mut(seated.car) else { continue };
        vehicle.seats[seated.seat as usize] = None;
        let side = if seated.seat.is_multiple_of(2) { -1.9 } else { 1.9 };
        let out = crate::right(car.yaw) * side;
        body.at = car.at + Vec3::new(out.x, 0.0, out.y);
        commands.entity(m.who).remove::<Seated>();
    }
    for (mut body, _, pedals, motion) in &mut cars {
        if *motion == Motion::Free {
            let speed = flat(body.velocity).dot(crate::ahead(body.yaw)) + pedals.drive * 6.0 * dt;
            body.yaw += pedals.steer * speed * dt / drive::TURN_RADIUS;
            let v = crate::ahead(body.yaw) * if pedals.handbrake { 0.0 } else { speed };
            body.velocity = Vec3::new(v.x, 0.0, v.y);
            let step = body.velocity * dt;
            body.at += step;
        }
    }
    for (_, mut body, walk, seated, dead) in &mut people {
        if seated.is_some() || dead {
            continue;
        }
        body.velocity = Vec3::new(walk.way.x, 0.0, walk.way.y) * walk.speed;
        let step = body.velocity * dt;
        body.at += step;
        if walk.way.length() > 0.1 || walk.face.is_some() {
            body.yaw = walk.face.unwrap_or(crate::yaw_of(walk.way));
        }
    }
}

struct Game {
    app: App,
    me: Entity,
    attacks: usize,
    /// Who attacked, and how near to the line of fire anybody else ever was.
    shooters: Vec<Entity>,
    closest: f32,
    /// Shots of the gunner in the helicopter.
    rounds: usize,
    cuffed: usize,
    arrested: usize,
}
impl Game {
    /// The player stands beside the road at (0, -94), looking into the block.
    fn new(walls: Vec<Obb>) -> Game {
        let mut app = App::new();
        app.configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain());
        app.add_message::<MakePerson>().add_message::<MakeCar>().add_message::<GetIn>().add_message::<GetOut>().add_message::<GiveWeapon>();
        app.add_message::<Attack>().add_message::<Say>().add_message::<PlaySound>().add_message::<Notice>().add_message::<Alarm>();
        app.add_message::<Teleport>()
            .add_message::<Setback>()
            .add_message::<Restored>()
            .add_message::<Crime>()
            .add_message::<Fired>()
            .add_message::<oc_contract::Rocket>()
            .init_resource::<oc_contract::Aircraft>();
        app.add_message::<Died>().add_message::<Crash>().add_message::<GotIn>().add_message::<GotOut>().add_message::<Release>();
        app.add_message::<Effect>().add_message::<Hurt>();
        app.insert_resource(Clock { hour: 12.0, ..Clock::default() }).init_resource::<Weather>().init_resource::<Pressed>();
        app.init_resource::<Held>().init_resource::<Prompt>().init_resource::<Blips>();
        app.insert_resource(View { eye: Vec3::new(0.0, 2.0, -97.0), forward: Vec3::Z });
        let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(walls)), folder: "none".into() });
        app.add_plugins(PolicePlugin).add_systems(Update, stand_in.in_set(Phase::Move));
        let mut police = app.world_mut().resource_mut::<Police>();
        (police.roads, police.loaded) = (roads::Roads::parse(&block()).unwrap(), true);
        // No patrols: they would make the tests a matter of luck.
        police.next_patrol = f64::INFINITY;
        let me = Game::put(&mut app, Role::Player, Vec3::new(0.0, 0.0, -94.0), 0.0);
        app.world_mut().entity_mut(me).insert(Player);
        Game { app, me, attacks: 0, shooters: vec![], closest: f32::INFINITY, rounds: 0, cuffed: 0, arrested: 0 }
    }
    fn put(app: &mut App, role: Role, at: Vec3, yaw: f32) -> Entity {
        let body = Body { at, yaw, velocity: Vec3::ZERO, half: Vec3::new(0.3, 0.9, 0.3) };
        app.world_mut().spawn((body, Person { role, seed: 1 }, Walk::default(), Act::Move, Owner("people"))).id()
    }
    /// An officer on foot whose car is gone.
    fn officer(&mut self, at: Vec3, yaw: f32) -> Entity {
        let world = self.app.world_mut();
        let unit = world.spawn_empty().id();
        let who = Game::put(&mut self.app, Role::Officer, at, yaw);
        self.app.world_mut().entity_mut(who).insert(Cop::new(1, unit, 0, None));
        who
    }
    fn send<M: Message>(&mut self, m: M) {
        self.app.world_mut().write_message(m);
    }
    fn crime(&mut self, kind: CrimeKind, by: Entity) -> Crime {
        let at = self.app.world().get::<Body>(by).unwrap().at;
        Crime { kind, by, victim: None, at }
    }
    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / 0.05) as u32 {
            self.app.update();
            let world = self.app.world_mut();
            let attacks: Vec<Attack> = world.resource_mut::<Messages<Attack>>().drain().collect();
            self.attacks += attacks.len();
            for a in attacks {
                self.shooters.push(a.who);
                let from = flat(world.get::<Body>(a.who).unwrap().at);
                let (dir, far) = ((flat(a.target) - from).normalize(), from.distance(flat(a.target)));
                let mut others = world.query_filtered::<(Entity, &Body), (With<Person>, Without<Seated>, Without<Dead>, Without<Player>)>();
                for (_, body) in others.iter(world).filter(|o| o.0 != a.who) {
                    let d = flat(body.at) - from;
                    if (0.3..far + 15.0).contains(&d.dot(dir)) {
                        self.closest = self.closest.min(d.perp_dot(dir).abs());
                    }
                }
            }
            let shots: Vec<Fired> = world.resource_mut::<Messages<Fired>>().drain().collect();
            self.rounds += shots.iter().filter(|s| world.get::<Helicopter>(s.by).is_some()).count();
            self.cuffed += world.resource_mut::<Messages<Cuffed>>().drain().count();
            self.arrested += world.resource_mut::<Messages<Arrested>>().drain().count();
        }
    }
    fn stars(&self) -> u8 {
        self.app.world().resource::<Wanted>().stars
    }
    fn police(&mut self) -> Mut<'_, Police> {
        self.app.world_mut().resource_mut::<Police>()
    }
    /// The helicopters, and whether each is a wreck.
    fn helis(&mut self) -> Vec<(Entity, Vec3, bool)> {
        let world = self.app.world_mut();
        world.query::<(Entity, &Body, &Helicopter)>().iter(world).map(|(e, b, h)| (e, b.at, h.wreck)).collect()
    }
    fn place(&mut self, who: Entity, at: Vec3) {
        self.app.world_mut().get_mut::<Body>(who).unwrap().at = at;
    }
    fn make_car(&mut self, at: Vec3, yaw: f32, paint: u32) -> Entity {
        let entity = self.app.world_mut().spawn_empty().id();
        let (keeper, motion) = (Keeper::Player, Motion::Free);
        self.send(MakeCar { entity, owner: "x", model: "mote_hatch".into(), paint, keeper, at, yaw, motion });
        // It is there before anybody gets in.
        self.run(0.1);
        entity
    }
    fn count<T: Component>(&mut self) -> usize {
        self.app.world_mut().query::<&T>().iter(self.app.world()).count()
    }
}

#[test]
fn an_officer_sees_a_crime_only_in_front_and_not_through_a_wall() {
    let wall = Obb::new(Vec3::new(0.0, 2.0, -84.0), Vec3::new(12.0, 4.0, 0.5), 0.0, 0.0, Kind::Solid);
    let back = std::f32::consts::PI;
    for (walls, yaw, stars) in [(vec![], back, 1), (vec![], 0.0, 0), (vec![wall], back, 0)] {
        let mut g = Game::new(walls);
        let officer = g.officer(Vec3::new(0.0, 0.0, -74.0), yaw);
        // On a post, or a stray officer would turn and walk off.
        g.app.world_mut().get_mut::<Cop>(officer).unwrap().post = Some(Vec2::new(0.0, -74.0));
        g.run(0.2);
        let crime = g.crime(CrimeKind::Assault, g.me);
        g.send(crime);
        g.run(0.6);
        assert_eq!(g.stars(), stars, "looking {yaw}");
    }
}

#[test]
fn a_call_brings_one_car_after_a_delay_and_the_officers_cuff_a_quiet_suspect() {
    let mut g = Game::new(vec![]);
    let witness = Game::put(&mut g.app, Role::Civilian, Vec3::new(20.0, 0.0, -90.0), 0.0);
    let crime = g.crime(CrimeKind::Assault, g.me);
    g.send(crime);
    g.send(Report { who: witness, crime, calls_in_seconds: 6.0 });
    g.run(3.0);
    g.send(ReportStopped { who: witness });
    g.run(20.0);
    assert_eq!((g.stars(), g.count::<Unit>()), (0, 0), "a call that was stopped brings nobody");
    g.send(crime);
    g.send(Report { who: witness, crime, calls_in_seconds: 6.0 });
    g.run(5.5);
    assert_eq!((g.stars(), g.count::<Unit>()), (0, 0));
    g.run(1.0);
    assert_eq!((g.stars(), g.count::<Unit>()), (1, 0), "stars first, the car later");
    g.run(5.0);
    assert_eq!((g.count::<Unit>(), g.count::<Cop>()), (1, 2));
    g.run(60.0);
    assert_eq!((g.cuffed, g.attacks), (1, 0), "arrested without a shot");
    // Nobody answers `Cuffed` here, so the police bring the player to the station themselves.
    assert_eq!((g.stars(), g.app.world().resource::<PlayerHeld>().by), (0, None));
}

#[test]
fn others_hear_of_small_things_too_but_only_once_somebody_has_told_the_police() {
    // The crime, then a report or none, stopped or not: how often the police say that they know.
    for (reports, stops, times) in [(false, false, 0), (true, true, 0), (true, false, 1)] {
        let mut g = Game::new(vec![]);
        let witness = Game::put(&mut g.app, Role::Civilian, Vec3::new(20.0, 0.0, -90.0), 0.0);
        g.run(0.1);
        let (crime, at) = (g.crime(CrimeKind::Damage, g.me), g.app.world().resource::<Clock>().seconds);
        g.send(crime);
        if reports {
            g.send(Report { who: witness, crime, calls_in_seconds: 2.0 });
        }
        let mut known = vec![];
        for i in 0..60 {
            if stops && i == 20 {
                g.send(ReportStopped { who: witness });
            }
            g.run(0.05);
            known.extend(g.app.world_mut().resource_mut::<Messages<Learned>>().drain().map(|l| l.began));
            assert!(i > 35 || known.is_empty(), "before the call was over");
        }
        assert!(known.len() == times && known.iter().all(|t| (t - at).abs() < 0.11), "{known:?} at {at}");
        assert_eq!(g.stars(), 0);
    }
}

/// Walls round the middle of the block, with an opening far to one side that only the yard knows of.
#[test]
fn officers_walk_through_the_gate_of_a_yard_no_street_leads_to() {
    fn within(p: Vec2) -> bool {
        p.abs().max_element() < 60.0
    }
    let wall = |x: f32, z: f32, w: f32, d: f32| Obb::new(Vec3::new(x, 2.0, z), Vec3::new(w, 4.0, d), 0.0, 0.0, Kind::Solid);
    let front = [wall(-11.0, -60.0, 98.0, 0.5), wall(51.0, -60.0, 18.0, 0.5)];
    let mut world = Solids::from_boxes(
        [&front[..], &[wall(0.0, 60.0, 120.0, 0.5), wall(-60.0, 0.0, 0.5, 120.0), wall(60.0, 0.0, 0.5, 120.0)]].concat(),
    );
    world.yards.push(oc_city::collide::Yard {
        stop: |p| within(p).then_some(Vec2::new(40.0, -97.0)),
        next: |from, to| match (within(from), within(to)) {
            (false, true) if (from.x - 40.0).abs() < 2.0 && from.y > -66.0 => Vec2::new(40.0, -55.0),
            (false, true) => Vec2::new(40.0, -64.0),
            _ => to,
        },
    });
    let mut g = Game::new(vec![]);
    g.app.world_mut().resource_mut::<Town>().solids = Arc::new(world);
    g.place(g.me, Vec3::ZERO);
    let witness = Game::put(&mut g.app, Role::Civilian, Vec3::new(20.0, 0.0, 5.0), 0.0);
    let crime = g.crime(CrimeKind::Assault, g.me);
    g.send(crime);
    g.send(Report { who: witness, crime, calls_in_seconds: 2.0 });
    let mut seconds = 0;
    while g.cuffed == 0 && seconds < 150 {
        g.run(1.0);
        seconds += 1;
    }
    assert_eq!((g.cuffed, g.attacks), (1, 0), "nobody came in");
}

#[test]
fn the_dispatcher_says_what_was_stolen() {
    for (off_road, words) in [
        (None, "Stolen car"),
        (Some(OffRoad::Boat), "Stolen boat"),
        (Some(OffRoad::Aircraft), "Stolen aircraft"),
        (Some(OffRoad::Horse), "Stolen horse"),
    ] {
        let mut g = Game::new(vec![]);
        let witness = Game::put(&mut g.app, Role::Civilian, Vec3::new(20.0, 0.0, -90.0), 0.0);
        let car = g.app.world_mut().spawn_empty().id();
        if let Some(kind) = off_road {
            g.app.world_mut().entity_mut(car).insert(kind);
        }
        g.app.world_mut().entity_mut(g.me).insert(Seated { car, seat: 0 });
        g.run(0.1);
        let crime = g.crime(CrimeKind::CarTheft, g.me);
        g.send(crime);
        g.send(Report { who: witness, crime, calls_in_seconds: 0.2 });
        let mut said = String::new();
        for _ in 0..20 {
            g.run(0.05);
            said.extend(g.app.world_mut().resource_mut::<Messages<Say>>().drain().map(|s| s.text));
        }
        assert!(said.starts_with(words), "{said}");
    }
}

/// Near by it is a star, and only one; from farther off, where a stolen car would be, nobody looks up.
#[test]
fn a_stolen_bicycle_is_noticed_less_but_counts() {
    // The theft of what, how far from the officer, and the stars.
    for (model, far, stars) in [("tallow_city", 8.0, 1), ("tallow_city", 30.0, 0), ("mote_hatch", 30.0, 1)] {
        let mut g = Game::new(vec![]);
        let at = Vec3::new(0.0, 0.0, -94.0 + far);
        let officer = g.officer(at, std::f32::consts::PI);
        g.app.world_mut().get_mut::<Cop>(officer).unwrap().post = Some(flat(at));
        let car = g.app.world_mut().spawn(Vehicle { model: model.into(), shape: 1.0, ..default() }).id();
        g.app.world_mut().entity_mut(g.me).insert(Seated { car, seat: 0 });
        g.run(0.1);
        let crime = g.crime(CrimeKind::CarTheft, g.me);
        g.send(crime);
        g.run(0.6);
        assert_eq!(g.stars(), stars, "{model} at {far} m");
    }
}

#[test]
fn an_armed_suspect_is_shot_at_until_the_hands_go_up() {
    let mut g = Game::new(vec![]);
    *g.app.world_mut().resource_mut::<Held>() = Held { weapon: "pistol".into(), aiming: true, ..Held::default() };
    g.send(SetStars { stars: 3 });
    g.run(45.0);
    assert!(g.attacks > 5, "{} shots", g.attacks);
    g.app.world_mut().resource_mut::<Held>().aiming = false;
    g.app.world_mut().resource_mut::<Police>().surrender = true;
    g.run(0.2);
    g.attacks = 0;
    g.run(20.0);
    assert_eq!((g.attacks, g.cuffed), (0, 1));
}

#[test]
fn an_order_is_spoken_by_the_officer_who_gives_it() {
    let mut g = Game::new(vec![]);
    g.police().next_try = f64::INFINITY;
    g.officer(Vec3::new(0.0, 0.0, -60.0), 0.0);
    let near = g.officer(Vec3::new(0.0, 0.0, -82.0), std::f32::consts::PI);
    g.send(SetStars { stars: 1 });
    let mut first = None;
    for _ in 0..300 {
        g.run(0.051);
        let world = g.app.world_mut();
        let uttered: Vec<_> = world.resource_mut::<Messages<Utter>>().drain().map(|u| (u.who, u.what)).collect();
        let mut said = world.resource_mut::<Messages<Say>>();
        if let Some(order) = said.drain().find(|s| s.who == "Officer" && s.kind == Spoken::Warning) {
            first = Some((order.text, uttered));
            break;
        }
    }
    assert_eq!(first, Some(("Police! Stop!".into(), vec![(near, Cue::Stop)])));
}

#[test]
fn a_smoke_can_or_a_flare_in_the_hand_is_no_weapon_to_the_police() {
    for (weapon, harmless) in [("smoke", true), ("flare", true), ("pistol", false), ("grenade", false)] {
        let mut g = Game::new(vec![]);
        g.police().next_try = f64::INFINITY;
        *g.app.world_mut().resource_mut::<Held>() = Held { weapon: weapon.into(), ..Held::default() };
        g.officer(Vec3::new(0.0, 0.0, -84.0), std::f32::consts::PI);
        g.send(SetStars { stars: 2 });
        g.run(15.0);
        assert_eq!((g.attacks == 0, g.cuffed > 0), (harmless, harmless), "{weapon}: {} shots, {} cuffed", g.attacks, g.cuffed);
    }
}

#[test]
fn an_officer_behind_somebody_never_fires_past_them_but_steps_aside_first() {
    for before in ["a colleague", "a soldier", "a bystander"] {
        let mut g = Game::new(vec![]);
        g.police().next_try = f64::INFINITY;
        *g.app.world_mut().resource_mut::<Held>() = Held { weapon: "pistol".into(), aiming: true, ..Held::default() };
        let (at, back) = (Vec3::new(0.0, 0.0, -82.0), std::f32::consts::PI);
        match before {
            "a colleague" => g.officer(at, back),
            "a soldier" => Game::put(&mut g.app, Role::Officer, at, back),
            _ => Game::put(&mut g.app, Role::Civilian, at, back),
        };
        let behind = g.officer(Vec3::new(0.0, 0.0, -77.0), back);
        g.send(SetStars { stars: 3 });
        g.run(15.0);
        assert!(g.shooters.contains(&behind), "silent for ever behind {before}");
        assert!(g.closest > 0.6, "{} m past {before}", g.closest);
    }
}

#[test]
fn officers_make_way_for_the_army_and_come_back_for_somebody_who_gives_up() {
    let mut g = Game::new(vec![]);
    *g.app.world_mut().resource_mut::<Held>() = Held { weapon: "pistol".into(), aiming: true, ..Held::default() };
    g.send(SetStars { stars: 3 });
    let on_foot = |g: &mut Game| {
        let world = g.app.world_mut();
        let mut all = world.query_filtered::<&Body, (With<Cop>, Without<Seated>)>();
        all.iter(world).map(|b| flat(b.at)).collect::<Vec<Vec2>>()
    };
    let mut seconds = 0;
    while on_foot(&mut g).len() < 3 {
        g.run(1.0);
        seconds += 1;
        assert!(seconds < 60, "nobody got out");
    }
    g.police().next_try = f64::INFINITY;
    // One of them has lost the car.
    g.officer(Vec3::new(3.0, 0.0, -86.0), 0.0);
    let (here, units) = (flat(Vec3::new(0.0, 0.0, -94.0)), g.count::<Unit>());
    g.app.world_mut().resource_mut::<wants::ArmyFront>().0 = vec![(here + Vec2::X * 10.0, 25.0)];
    g.run(25.0);
    let near = on_foot(&mut g);
    assert!(!near.is_empty() && near.iter().all(|q| q.distance(here + Vec2::X * 10.0) > 25.0), "in the line of fire: {near:?}");
    assert!(near.iter().all(|q| q.distance(here) > 20.0), "beside whom the army fights: {near:?}");
    assert_eq!(g.count::<Unit>(), units, "a crew lost its car by getting into it");
    g.send(Spotted);
    g.app.world_mut().resource_mut::<Held>().aiming = false;
    g.police().surrender = true;
    g.run(60.0);
    assert_eq!(g.cuffed, 1, "nobody came for them");
}

#[test]
fn cars_that_wait_in_a_full_street_leave_a_lane_open() {
    let mut g = Game::new(vec![]);
    let here = Vec3::new(0.0, 0.0, -94.0);
    g.app.world_mut().resource_mut::<wants::ArmyFront>().0 = vec![(flat(here), 45.0)];
    g.send(SetStars { stars: 5 });
    for _ in 0..30 {
        g.run(3.0);
        let now = g.app.world().resource::<Clock>().seconds;
        let mut police = g.police();
        police.level.at_least(5, here, now);
        let suspect = police.mark.as_ref().unwrap().suspect();
        police.level.identify(&suspect, now);
    }
    let world = g.app.world_mut();
    let units: Vec<(Plan, bool)> = world
        .query::<(&Body, &Unit)>()
        .iter(world)
        .map(|(b, u)| (Plan { at: flat(b.at), yaw: b.yaw, half: Vec2::new(b.half.x, b.half.z) }, u.parked()))
        .collect();
    assert!(units.iter().filter(|u| u.1).count() >= 4, "{units:?}");
    assert!(units.iter().all(|u| u.0.at.distance(flat(here)) > 45.0), "{units:?}");
    // The lanes on the four sides of the block, 98 and 102 m from its middle.
    let place = |side: u8, along: i32, lane: f32| match side {
        0 => Vec2::new(along as f32, -lane),
        1 => Vec2::new(along as f32, lane),
        2 => Vec2::new(-lane, along as f32),
        _ => Vec2::new(lane, along as f32),
    };
    for (side, along) in (0..4).flat_map(|side| (-88..=88).map(move |along| (side, along))) {
        let shut = |lane: f32| (-4..=4).any(|d| units.iter().any(|u| u.0.holds(place(side, along + d, lane), 1.4)));
        assert!(!(shut(98.0) && shut(102.0)), "nobody gets past {} in {units:?}", place(side, along, 100.0));
    }
}

#[test]
fn nobody_offers_or_shouts_anything_right_after_the_hospital() {
    let mut g = Game::new(vec![]);
    g.officer(Vec3::new(0.0, 0.0, -82.0), std::f32::consts::PI);
    g.send(SetStars { stars: 2 });
    g.run(1.0);
    let offered = |g: &mut Game| std::mem::take(&mut *g.app.world_mut().resource_mut::<Prompt>()).text.contains("GIVE UP");
    assert!(offered(&mut g));
    g.app.world_mut().entity_mut(g.me).insert(Dead { since: 0.0, by: None });
    g.run(1.0);
    offered(&mut g);
    // Up again; the news of the hospital comes a frame later.
    g.app.world_mut().entity_mut(g.me).remove::<Dead>();
    g.app.world_mut().resource_mut::<Messages<Say>>().clear();
    g.run(0.05);
    g.send(Setback { arrested: false });
    g.run(5.0);
    assert!(!offered(&mut g));
    assert_eq!((g.stars(), g.app.world().resource::<Messages<Say>>().len()), (0, 0));
}

#[test]
fn a_horn_at_an_officer_earns_a_word_and_never_a_star() {
    let mut g = Game::new(vec![]);
    g.officer(Vec3::new(0.0, 0.0, -82.0), std::f32::consts::PI);
    let car = g.make_car(Vec3::new(0.0, 0.0, -94.0), 0.0, 0);
    g.send(GetIn { who: g.me, car, seat: 0, force: false });
    g.run(0.5);
    let blow = |g: &mut Game, by: Entity| {
        g.send(Alarm { at: Vec3::new(0.0, 1.0, -94.0), kind: AlarmKind::Horn, by: Some(by), reach: 35.0 });
        g.app.world_mut().resource_mut::<Messages<Say>>().clear();
        g.run(0.05);
        let said = g.app.world_mut().resource_mut::<Messages<Say>>().drain().filter(|s| s.who == "Officer").count();
        g.run(0.5);
        said
    };
    let stranger = g.app.world_mut().spawn_empty().id();
    let strange: usize = (0..6).map(|_| blow(&mut g, stranger)).sum();
    assert_eq!(strange, 0, "other people's horns are none of the player's");
    let said: Vec<usize> = (0..12).map(|_| blow(&mut g, car)).collect();
    // The third is one too many; then the officer has said it, for a while.
    assert_eq!(said, [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(g.stars(), 0);
    // Once more after a while, but with a bell.
    g.run(10.0);
    g.app.world_mut().get_mut::<Vehicle>(car).unwrap().model = "tallow_city".into();
    assert_eq!((0..4).map(|_| blow(&mut g, car)).sum::<usize>(), 0, "a bell is no nuisance");
}

#[test]
fn a_car_left_far_behind_does_not_use_up_the_cars_that_may_come() {
    let mut g = Game::new(vec![]);
    let look = |g: &mut Game, z: f32, forward: Vec3| {
        g.place(g.me, Vec3::new(0.0, 0.0, z));
        g.app.insert_resource(View { eye: Vec3::new(0.0, 2.0, z - 3.0 * forward.z), forward });
    };
    g.send(SetStars { stars: 1 });
    g.run(5.0);
    assert_eq!((g.count::<Unit>(), g.police().force.cars_sent()), (1, 1));
    look(&mut g, -1100.0, Vec3::NEG_Z);
    g.run(0.2);
    assert_eq!((g.count::<Unit>(), g.count::<Cop>(), g.police().force.cars_sent()), (0, 0, 0), "it was not beaten");
    g.run(5.0);
    assert_eq!((g.stars(), g.count::<Unit>()), (1, 0), "and none comes only to be taken back");
    look(&mut g, -94.0, Vec3::Z);
    g.run(1.0);
    assert_eq!((g.count::<Unit>(), g.police().force.cars_sent()), (1, 1));
}

#[test]
fn killing_officers_for_ever_does_not_bring_officers_for_ever() {
    let mut g = Game::new(vec![]);
    g.send(SetStars { stars: 5 });
    let mut made = std::collections::HashSet::new();
    let mut most = 0;
    for _ in 0..80 {
        g.run(3.0);
        let now = g.app.world().resource::<Clock>().seconds;
        let world = g.app.world_mut();
        let alive: Vec<Entity> = world.query_filtered::<Entity, (With<Cop>, Without<Dead>)>().iter(world).collect();
        made.extend(alive.iter().copied());
        most = most.max(alive.len());
        // One falls every three seconds. The player keeps being seen.
        if let Some(who) = alive.first() {
            world.entity_mut(*who).insert(Dead { since: now, by: None });
        }
        let mut police = world.resource_mut::<Police>();
        police.level.at_least(5, Vec3::new(0.0, 0.0, -94.0), now);
        let suspect = police.mark.as_ref().unwrap().suspect();
        police.level.identify(&suspect, now);
        (police.arrest, police.no_grab_until) = (None, f64::INFINITY);
    }
    let cap = ((force::units(5) + force::reserves(5)) * force::crew(5) as u32) as usize;
    assert!(made.len() > 12 && made.len() <= cap, "{} officers", made.len());
    assert!(most <= (force::units(5) * force::crew(5) as u32) as usize);
}

#[test]
fn five_stars_bring_a_roadblock_that_goes_when_it_is_over() {
    let mut g = Game::new(vec![]);
    let (at, yaw) = (Vec3::new(-85.0, 0.0, -98.0), std::f32::consts::FRAC_PI_2);
    g.app.world_mut().insert_resource(View { eye: at, forward: Vec3::NEG_X });
    let car = g.make_car(at, yaw, 1);
    g.send(GetIn { who: g.me, car, seat: 0, force: true });
    g.send(SetStars { stars: 5 });
    g.run(0.2);
    let now = g.app.world().resource::<Clock>().seconds;
    let mut police = g.app.world_mut().resource_mut::<Police>();
    let look = Some(CarLook { model: "mote_hatch".into(), paint: 1 });
    police.level.identify(&Suspect { at, heading: Some(yaw), car: look, wears: None }, now);
    g.run(1.0);
    assert_eq!(g.count::<SpikeStrip>(), 1);
    assert_eq!(g.app.world().resource::<RedLanes>().0.len(), 2);

    // Over the spikes.
    let strip = g.app.world().resource::<Police>().blocks[0].plan.strip.at;
    let mut body = g.app.world_mut().get_mut::<Body>(car).unwrap();
    (body.at, body.velocity) = (Vec3::new(strip.x - 3.0, 0.0, strip.y), Vec3::new(12.0, 0.0, 0.0));
    g.run(0.5);
    assert_eq!(g.app.world().resource::<Police>().spiked, [car]);
    let mut body = g.app.world_mut().get_mut::<Body>(car).unwrap();
    (body.at, body.velocity) = (Vec3::new(-98.0, 0.0, 400.0), Vec3::ZERO);
    g.app.world_mut().insert_resource(View { eye: Vec3::new(-98.0, 2.0, 400.0), forward: Vec3::Z });
    g.send(ClearStars);
    g.run(60.0);
    assert_eq!((g.stars(), g.count::<SpikeStrip>(), g.count::<Helicopter>()), (0, 0, 0));
    assert_eq!((g.count::<Unit>(), g.count::<Cop>()), (0, 0));
    assert!(g.app.world().resource::<RedLanes>().0.is_empty());
}

/// A hunt without cars: whatever the police see, they see from above.
fn hunted_from_above(walls: Vec<Obb>) -> Game {
    let mut g = Game::new(walls);
    g.police().next_try = f64::INFINITY;
    g
}

#[test]
fn a_helicopter_comes_at_three_stars_and_loses_whoever_changes_cars_under_a_roof() {
    let roof = Obb::new(Vec3::new(0.0, 6.0, -50.0), Vec3::new(40.0, 0.5, 40.0), 0.0, 0.0, Kind::Solid);
    let (street, under) = (Vec3::new(0.0, 0.0, -94.0), Vec3::new(0.0, 0.0, -50.0));
    let mut g = hunted_from_above(vec![roof]);
    let (red, blue) = (g.make_car(street, 0.0, 1), g.make_car(under, 0.0, 2));
    g.send(GetIn { who: g.me, car: red, seat: 0, force: true });
    g.send(SetStars { stars: 2 });
    g.run(20.0);
    assert_eq!(g.helis().len(), 0, "not at two stars");
    g.send(SetStars { stars: 3 });
    g.run(10.0);
    assert_eq!(g.helis().len(), 0, "it takes time");
    let mut seconds = 0.0;
    while g.helis().is_empty() {
        g.run(0.1);
        seconds += 0.1;
        assert!(seconds < 5.0);
    }
    assert!(g.helis()[0].1.distance(street) > 250.0, "never out of nothing over the player");
    g.run(25.0);
    assert!(g.police().from_above && g.police().level.identified(), "nobody else is there to see them");
    g.place(red, under);
    g.run(6.0);
    assert!(!g.police().level.identified() && !g.app.world().resource::<Wanted>().seen, "not through the roof");
    g.send(GetIn { who: g.me, car: blue, seat: 0, force: true });
    g.run(0.1);
    g.place(blue, street);
    g.run(6.0);
    assert!(!g.police().from_above && g.stars() == 3, "nobody looks for a blue one");
    g.place(red, street);
    g.send(GetIn { who: g.me, car: red, seat: 0, force: true });
    g.run(10.0);
    assert!(g.police().from_above, "but for the red one they do");
    g.app.world_mut().insert_resource(crate::wants::Concealed { under_water: true, ..default() });
    g.run(1.0);
    assert!(!g.police().from_above, "nor under water");
    g.send(ClearStars);
    g.app.world_mut().insert_resource(View { eye: street, forward: Vec3::NEG_Z });
    g.run(60.0);
    assert_eq!(g.helis().len(), 0, "home again");
}

/// As the car rolls, for so long, with a story that sends the air unit to it or none. Gives the helicopters that were there at each
/// step, how far off, and whether their crew sees the player.
fn flees(g: &mut Game, car: Entity, seconds: f32, story: bool) -> Vec<Vec<(Entity, f32, bool)>> {
    let step = |g: &mut Game| {
        let body = *g.app.world().get::<Body>(car).unwrap();
        let call = AirCall { at: flat(body.at), velocity: flat(body.velocity) };
        g.app.insert_resource(SendAir(story.then_some(call)));
        g.app.insert_resource(View { eye: body.at + Vec3::new(0.0, 4.0, -8.0), forward: Vec3::Z });
        g.run(0.05);
        let world = g.app.world_mut();
        world.query::<(Entity, &Body, &Helicopter)>().iter(world).map(|(e, b, h)| (e, b.at.distance(body.at), h.sees)).collect()
    };
    (0..(seconds / 0.05) as usize).map(|_| step(g)).collect()
}
/// By night at 15 m/s down the road.
fn flight() -> (Game, Entity) {
    let mut g = hunted_from_above(vec![]);
    g.app.world_mut().resource_mut::<Clock>().hour = 22.0;
    let car = g.make_car(Vec3::new(0.0, 0.0, -94.0), 0.0, 1);
    g.send(GetIn { who: g.me, car, seat: 0, force: true });
    g.run(0.1);
    g.app.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::Z * 15.0;
    (g, car)
}

/// Won, the stars are cleared; lost or left, they stay for the police to see to. Home it flies in any case.
#[test]
fn a_story_calls_the_air_unit_which_holds_the_stars_by_sight_and_goes_home_with_the_story() {
    for won in [true, false] {
        let (mut g, car) = flight();
        g.send(SetStars { stars: 3 });
        let seen = flees(&mut g, car, 50.0, true);
        let first = seen.iter().position(|s| !s.is_empty()).unwrap();
        let (it, far, _) = seen[first][0];
        assert!(first < 10 && far > 150.0, "at once, but not out of nothing: {first}, {far} m");
        let there = seen.iter().position(|s| s.iter().any(|h| h.2)).expect("never saw the player");
        assert!(there < 200, "{} s", there as f32 * 0.05);
        assert!(seen[there..].iter().all(|s| s.len() == 1 && s[0].0 == it && s[0].2 && s[0].1 < 100.0), "always one, and with them");
        assert_eq!((g.stars(), g.police().level.identified(), g.police().level.cooling()), (3, true, 0.0));
        assert_eq!((g.rounds, g.police().helis), (0, 0), "no shot, and the hunt has its own ones still");
        if won {
            g.send(ClearStars);
        }
        g.run(0.1);
        let after = flees(&mut g, car, 20.0, false);
        assert!(after[5..].iter().flatten().all(|h| h.0 != it || !h.2), "it still looks for them");
        assert!(after.last().unwrap().iter().all(|h| h.0 != it || h.1 > 250.0), "it stays");
        g.app.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::ZERO;
        g.app.insert_resource(View { eye: Vec3::new(0.0, 2.0, 1500.0), forward: Vec3::Z });
        g.run(90.0);
        assert!(g.helis().iter().all(|h| h.0 != it), "won {won}: home again");
    }
}

#[test]
fn one_that_is_near_answers_the_story_and_one_at_the_other_end_of_the_city_is_no_use() {
    for (wait, same) in [(13.5, false), (45.0, true)] {
        let (mut g, car) = flight();
        g.app.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::ZERO;
        g.send(SetStars { stars: 3 });
        let before = flees(&mut g, car, wait, false).pop().unwrap();
        assert_eq!(before.len(), 1, "after {wait} s, at {before:?}");
        let after = flees(&mut g, car, 12.0, true);
        assert!(after.iter().all(|s| s.len() <= 1), "never two");
        let now = after.last().unwrap()[0];
        assert_eq!((now.0 == before[0].0, now.2, g.police().helis), (same, true, 1), "{before:?} {now:?}");
    }
    // The story asks for no more than there is: at two stars nobody comes.
    let (mut g, car) = flight();
    g.send(SetStars { stars: 2 });
    assert!(flees(&mut g, car, 10.0, true).iter().all(Vec::is_empty));
}

#[test]
fn the_gunner_waits_for_four_stars_and_a_lost_helicopter_is_replaced_only_once() {
    let mut g = hunted_from_above(vec![]);
    g.send(SetStars { stars: 3 });
    g.run(50.0);
    assert!(g.police().from_above);
    assert_eq!(g.rounds, 0, "at three stars it only watches");
    g.send(SetStars { stars: 4 });
    g.run(4.0);
    assert_eq!(g.rounds, 0, "a warning first");
    g.run(12.0);
    assert!((5..60).contains(&g.rounds), "{} rounds", g.rounds);
    g.police().surrender = true;
    g.run(0.1);
    g.rounds = 0;
    g.run(8.0);
    assert_eq!(g.rounds, 0, "hands up");
    g.police().surrender = false;
    let here = Vec3::new(0.0, 0.0, -94.0);
    let mut made = std::collections::HashSet::new();
    for _ in 0..130 {
        let helis = g.helis();
        made.extend(helis.iter().map(|h| h.0));
        assert!(helis.iter().filter(|h| !h.2).count() <= 1, "one at a time, also at five stars");
        for (_, at, wreck) in helis {
            assert!(!wreck || at.distance(here) > 8.0, "it fell on the player");
            if !wreck {
                let from = here + Vec3::Y * 1.4;
                let by = g.me;
                g.send(Fired { by, from, to: at + (at - from) * 0.5, hit: None });
            }
        }
        g.run(2.0);
        let now = g.app.world().resource::<Clock>().seconds;
        let mut police = g.police();
        police.level.at_least(5, here, now);
        let suspect = police.mark.as_ref().unwrap().suspect();
        police.level.identify(&suspect, now);
    }
    assert_eq!(made.len(), crate::heli::PER_HUNT as usize);
}

#[test]
fn what_soldiers_see_the_police_know_and_only_then() {
    let mut g = Game::new(vec![]);
    g.police().next_try = f64::INFINITY;
    g.send(Spotted);
    g.run(0.5);
    assert!(g.stars() == 0 && !g.app.world().resource::<Wanted>().seen, "nobody is wanted");
    g.send(SetStars { stars: 1 });
    for _ in 0..60 {
        g.send(Spotted);
        g.run(1.0);
    }
    assert!(g.stars() == 1 && g.police().level.identified() && g.app.world().resource::<Wanted>().seen);
    g.run(3.0);
    assert!(!g.police().level.identified() && !g.app.world().resource::<Wanted>().seen);
}

#[test]
fn a_patrol_arrests_a_criminal_it_sees() {
    let mut g = Game::new(vec![]);
    g.app.insert_resource(wants::Rehearsal { answer: Some(Answer::Complies), outcome: Some(Outcome::Arrest), ..Default::default() });
    g.app.world_mut().resource_mut::<Police>().next_patrol = 0.0;
    g.run(3.0);
    assert_eq!(g.count::<Unit>(), 1);
    g.app.world_mut().resource_mut::<Police>().next_patrol = f64::INFINITY;
    let thief = Game::put(&mut g.app, Role::Criminal, Vec3::new(30.0, 0.0, -94.0), 0.0);
    let witness = Game::put(&mut g.app, Role::Civilian, Vec3::new(20.0, 0.0, -90.0), 0.0);
    let crime = g.crime(CrimeKind::Robbery, thief);
    g.send(Report { who: witness, crime, calls_in_seconds: 0.0 });
    for _ in 0..12 {
        // Somebody keeps an eye on the thief until the car is there.
        g.run(3.0);
        let now = g.app.world().resource::<Clock>().seconds;
        g.app.world_mut().resource_mut::<Police>().cases.iter_mut().for_each(|c| c.seen_at = now);
    }
    assert_eq!((g.arrested, g.stars()), (1, 0));
    // In hand, on the way to the station, or there already.
    assert!(g.app.world().get::<Owner>(thief).is_none_or(|o| o.0 == POLICE));
}

#[test]
fn with_friends_in_town_a_crime_waits_longer_for_a_free_patrol() {
    for (friends, waits) in [(false, 0), (true, 1)] {
        let mut g = Game::new(vec![]);
        if friends {
            g.app.insert_resource(oc_contract::Turf { me: Vec3::ZERO, others: vec![] });
        }
        g.police().next_patrol = f64::INFINITY;
        let thief = Game::put(&mut g.app, Role::Criminal, Vec3::new(30.0, 0.0, -94.0), 0.0);
        let witness = Game::put(&mut g.app, Role::Civilian, Vec3::new(20.0, 0.0, -90.0), 0.0);
        let crime = g.crime(CrimeKind::Robbery, thief);
        g.send(Report { who: witness, crime, calls_in_seconds: 0.0 });
        g.run(40.0);
        assert_eq!(g.police().cases.len(), waits, "friends: {friends}");
    }
}

/// Everybody who saw it calls, and the last of them once it is all over.
#[test]
fn late_calls_about_somebody_in_custody_bring_nobody_back() {
    let mut g = Game::new(vec![]);
    g.app.insert_resource(wants::Rehearsal { answer: Some(Answer::Complies), outcome: Some(Outcome::Arrest), ..Default::default() });
    g.police().next_patrol = 0.0;
    g.run(3.0);
    g.police().next_patrol = f64::INFINITY;
    let thief = Game::put(&mut g.app, Role::Criminal, Vec3::new(30.0, 0.0, -94.0), 0.0);
    let witness = Game::put(&mut g.app, Role::Civilian, Vec3::new(20.0, 0.0, -90.0), 0.0);
    let crime = g.crime(CrimeKind::Robbery, thief);
    for calls_in_seconds in [0.0, 5.0, 60.0, 75.0] {
        g.send(Report { who: witness, crime, calls_in_seconds });
    }
    for _ in 0..55 {
        g.run(1.0);
        let now = g.app.world().resource::<Clock>().seconds;
        g.police().cases.iter_mut().for_each(|c| c.seen_at = now);
    }
    assert_eq!(g.arrested, 1);
    for _ in 0..30 {
        g.run(1.0);
        assert!(g.police().cases.iter().all(|c| c.course.is_some()), "a second case about somebody in cuffs");
    }
    assert_eq!(g.arrested, 1);
}

#[test]
fn an_officer_whom_medics_bring_round_is_not_cleared_away() {
    let mut g = Game::new(vec![]);
    let who = g.officer(Vec3::new(4.0, 0.0, -90.0), 0.0);
    g.app.world_mut().entity_mut(who).insert(Dead { since: 0.0, by: None });
    g.run(1.0);
    assert!(g.app.world().get::<Cop>(who).unwrap().dead_since.is_some());
    g.app.world_mut().entity_mut(who).remove::<Dead>();
    g.run(0.1);
    assert!(g.app.world().get::<Cop>(who).unwrap().dead_since.is_none());
}

/// They were gone after half a minute, and the ambulance that was on its way to one of them turned back.
#[test]
fn an_officer_who_died_behind_the_player_lies_there_until_an_ambulance_can_have_come() {
    let mut g = Game::new(vec![]);
    let falls = |g: &mut Game, x: f32, z: f32| {
        let who = g.officer(Vec3::new(x, 0.0, z), 0.0);
        g.app.world_mut().entity_mut(who).insert(Dead { since: 0.0, by: None });
        who
    };
    let near = falls(&mut g, 0.0, -170.0);
    let far = falls(&mut g, 0.0, -220.0);
    let lies = |g: &Game, who: Entity| g.app.world().get_entity(who).is_ok();
    let later = |g: &mut Game, seconds: f64| {
        g.run(0.2);
        g.app.world_mut().resource_mut::<Clock>().seconds += seconds;
        g.run(0.2);
    };
    later(&mut g, 100.0);
    assert!(lies(&g, near) && !lies(&g, far), "no ambulance is sent so far out");
    later(&mut g, 90.0);
    assert!(!lies(&g, near));
    // After a battle only a few of them stay.
    let all: Vec<Entity> = (0..9).map(|i| falls(&mut g, i as f32 * 2.0, -170.0)).collect();
    later(&mut g, 40.0);
    assert_eq!(all.iter().filter(|w| lies(&g, **w)).count(), 6);
}

#[test]
fn when_the_driver_falls_the_other_takes_the_wheel_and_an_empty_crew_rolls_no_further() {
    let mut g = Game::new(vec![]);
    g.app.world_mut().resource_mut::<Police>().next_patrol = 0.0;
    g.run(4.0);
    // No second patrol.
    g.app.world_mut().resource_mut::<Police>().next_patrol = f64::INFINITY;
    let world = g.app.world_mut();
    let (car, driver, other) = {
        let (car, unit) = world.query::<(Entity, &Unit)>().single(world).unwrap();
        (car, unit.crew[0], unit.crew[1])
    };
    assert_eq!(world.get::<Vehicle>(car).unwrap().seats[0], Some(driver));
    world.entity_mut(driver).insert(Dead { since: 0.0, by: None });
    g.run(20.0);
    assert_eq!(g.app.world().get::<Vehicle>(car).unwrap().seats[0], Some(other));
    assert!(g.app.world().get::<Body>(car).unwrap().velocity.length() > 1.0);
    g.app.world_mut().entity_mut(other).insert(Dead { since: 0.0, by: None });
    g.run(4.0);
    assert!(g.app.world().get::<Body>(car).unwrap().velocity.length() < 0.1);
    assert!(g.count::<Cop>() <= 2, "nobody comes for the dead");
}

#[test]
fn the_crew_of_a_tipped_car_waits_beside_it_and_drives_on_and_in_a_hunt_another_car_comes() {
    let mut g = Game::new(vec![]);
    g.police().next_patrol = 0.0;
    g.run(4.0);
    g.police().next_patrol = f64::INFINITY;
    let world = g.app.world_mut();
    let (car, crew) = {
        let (car, unit) = world.query::<(Entity, &Unit)>().single(world).unwrap();
        (car, unit.crew.clone())
    };
    // The player stands behind it and looks on.
    let tip = |g: &mut Game| {
        let body = *g.app.world().get::<Body>(car).unwrap();
        let back = crate::ahead(body.yaw) * -25.0;
        let at = body.at + Vec3::new(back.x, 0.0, back.y);
        g.place(g.me, at);
        g.app.world_mut().insert_resource(View { eye: at + Vec3::Y * 2.0, forward: -Vec3::new(back.x, 0.0, back.y).normalize() });
        g.app.world_mut().entity_mut(car).insert(wants::Overturned);
        g.run(5.0);
    };
    let aboard = |g: &Game| crew.iter().filter(|c| g.app.world().get::<Seated>(**c).is_some()).count();
    let duty = |g: &Game| g.app.world().get::<Unit>(car).unwrap().duty;
    tip(&mut g);
    assert_eq!((aboard(&g), duty(&g)), (0, Duty::Lost));
    g.run(15.0);
    let at = g.app.world().get::<Body>(car).unwrap().at;
    assert!(crew.iter().all(|c| g.app.world().get::<Body>(*c).unwrap().at.distance(at) < 6.5), "near enough to push it");
    g.app.world_mut().entity_mut(car).remove::<wants::Overturned>();
    g.run(12.0);
    assert_eq!((aboard(&g), duty(&g), g.count::<Cop>()), (2, Duty::Patrol, 2), "the same two");
    assert!(g.app.world().get::<Body>(car).unwrap().velocity.length() > 1.0);
    // In a hunt it is missed, and its crew goes after the player on foot.
    tip(&mut g);
    g.send(SetStars { stars: 1 });
    g.run(5.5);
    assert_eq!((g.count::<Unit>(), duty(&g), aboard(&g)), (2, Duty::Lost, 0));
}

/// Boats go where they are told to. Everything beyond the quay is deep.
fn sail(mut boats: Query<(&mut Body, &wants::Course)>) {
    for (mut body, course) in &mut boats {
        let way = course.to - flat(body.at);
        let speed = (way.length() - course.stop).clamp(0.0, 21.0 * course.pace);
        let step = way.normalize_or_zero() * speed;
        body.velocity = Vec3::new(step.x, 0.0, step.y);
        body.yaw = if speed > 0.1 { crate::yaw_of(way) } else { body.yaw };
        let step = body.velocity * 0.05;
        body.at += step;
    }
}

/// A swimmer far out, and no police but boats.
fn hunted_in_the_bay() -> Game {
    let mut g = hunted_from_above(vec![]);
    g.app.add_systems(Update, sail.in_set(Phase::Move));
    let at = Vec3::new(950.0, SEA - 0.9, 0.0);
    g.place(g.me, at);
    let world = g.app.world_mut();
    world.insert_resource(View { eye: at + Vec3::Y * 3.0, forward: Vec3::X });
    let bed = |p: Vec2| if p.x > QUAY { -9.0 } else { 0.0 };
    Arc::make_mut(&mut world.resource_mut::<Town>().solids).shore =
        Some(oc_city::collide::Shore { bed, wheels: oc_city::collide::stay_in_world });
    g
}

#[test]
fn a_patrol_boat_comes_at_two_stars_and_takes_a_quiet_swimmer_aboard() {
    let mut g = hunted_in_the_bay();
    g.send(SetStars { stars: 1 });
    g.run(10.0);
    assert_eq!(g.count::<boats::Launch>(), 0, "not at one star");
    g.send(SetStars { stars: 2 });
    let mut seconds = 0.0;
    while g.count::<boats::Launch>() == 0 {
        g.run(0.1);
        seconds += 0.1;
        assert!(seconds < 10.0);
    }
    let me = g.app.world().get::<Body>(g.me).unwrap().at;
    let world = g.app.world_mut();
    let (body, vehicle) = world.query_filtered::<(&Body, &Vehicle), With<boats::Launch>>().single(world).unwrap();
    assert!(seconds > 6.0 && body.at.distance(me) > 150.0 && vehicle.model == "harbour_patrol", "{seconds} {body:?}");
    for _ in 0..90 {
        if g.cuffed == 0 {
            g.run(0.5);
        }
    }
    assert_eq!((g.cuffed, g.count::<boats::Launch>()), (1, 1));
    g.run(1.0);
    assert_eq!(g.app.world().resource::<wants::Watch>().free, None, "nothing left to break free from");
    let world = g.app.world_mut();
    let boat = world.query_filtered::<Entity, With<boats::Launch>>().single(world).unwrap();
    assert_eq!(world.get::<Seated>(g.me).map(|s| (s.car, s.seat)), Some((boat, 1)), "lifted aboard");
}

#[test]
fn a_boat_warns_before_its_crew_may_shoot_and_only_so_many_ever_come() {
    let mut g = hunted_in_the_bay();
    g.app.world_mut().resource_mut::<Held>().aiming = true;
    g.app.world_mut().resource_mut::<Held>().weapon = "pistol".into();
    g.send(SetStars { stars: 3 });
    let mut hailed = None;
    let mut now = 0.0;
    for _ in 0..1200 {
        g.run(0.05);
        now = g.app.world().resource::<Clock>().seconds;
        let hail = g.app.world_mut().resource_mut::<Messages<Say>>().drain().any(|s| s.who == "Patrol boat");
        hailed = hailed.or(hail.then_some(now));
        if g.count::<boats::Launch>() > 0 && g.count::<wants::Holds>() == 0 {
            break;
        }
    }
    assert!(hailed.is_some_and(|h| (3.9..6.0).contains(&(now - h))), "hailed {hailed:?}, may shoot {now}");
    let (mut made, mut boats) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    for _ in 0..60 {
        g.run(3.0);
        let now = g.app.world().resource::<Clock>().seconds;
        let world = g.app.world_mut();
        boats.extend(world.query_filtered::<Entity, With<boats::Launch>>().iter(world));
        let alive: Vec<Entity> = world.query_filtered::<Entity, (With<Cop>, Without<Dead>)>().iter(world).collect();
        made.extend(alive.iter().copied());
        if let Some(who) = alive.first() {
            world.entity_mut(*who).insert(Dead { since: now, by: None });
        }
        let mut police = g.police();
        let mark = police.mark.clone().unwrap();
        police.level.at_least(3, mark.at, now);
        police.level.identify(&mark.suspect(), now);
        (police.arrest, police.no_grab_until) = (None, f64::INFINITY);
    }
    assert_eq!((made.len(), boats.len()), (6, 2));
}

#[test]
fn a_police_car_that_a_friend_is_near_is_not_taken_back() {
    let mut g = Game::new(vec![]);
    g.send(SetStars { stars: 1 });
    g.run(5.0);
    assert_eq!(g.count::<Unit>(), 1);
    // Somebody is near wherever it is: a friend every 200 m. Set now, so that it has no say in who was made here.
    let others = (-15..=15).flat_map(|x| (-15..=15).map(move |z| (Vec3::new(x as f32 * 200.0, 0.0, z as f32 * 200.0), 0.0))).collect();
    g.app.insert_resource(oc_contract::Turf { me: Vec3::ZERO, others });
    g.place(g.me, Vec3::new(0.0, 0.0, -1100.0));
    g.app.insert_resource(View { eye: Vec3::new(0.0, 2.0, -1097.0), forward: Vec3::NEG_Z });
    g.run(0.2);
    assert_eq!(g.count::<Unit>(), 1, "it went from before the friend");
}

/// A police car standing on the road at `at` (x, z), with its unit made the way a hand-over or a dispatch makes it.
/// A police car standing on the road at `at` (x, z), with one officer seated in it and its unit made the way a hand-over or
/// a dispatch makes it. The officer is a real crew member (`Cop.unit` is the car), so the clean-up does not take them away.
fn police_car_at(g: &mut Game, duty: Duty, at: Vec2) -> Entity {
    let body = Body { at: Vec3::new(at.x, 0.0, at.y), yaw: 0.0, velocity: Vec3::ZERO, half: Vec3::new(1.0, 0.8, 2.2) };
    let car = g.app.world_mut().spawn((body, Vehicle { shape: 1.0, ..default() }, Owner(POLICE))).id();
    let officer = g.officer(Vec3::new(at.x, 0.0, at.y), 0.0);
    g.app.world_mut().entity_mut(officer).insert(Cop::new(90, car, 1, None));
    g.app.world_mut().get_mut::<Vehicle>(car).unwrap().seats[1] = Some(officer);
    // `out`: not stuck on the road, so only the distance rule applies to it.
    let unit = unit_for(90, duty, vec![officer], at, 0.0, true);
    g.app.world_mut().entity_mut(car).insert(unit);
    g.run(0.1);
    car
}

#[test]
fn a_patrol_car_is_kept_out_to_260_m_and_taken_back_beyond_it() {
    // The player is at (0, -94) looking into the block; the cars stand behind them, out of the picture, so only distance counts.
    let mut g = Game::new(vec![]);
    let far = police_car_at(&mut g, Duty::Patrol, Vec2::new(0.0, -94.0 - 300.0));
    let near = police_car_at(&mut g, Duty::Patrol, Vec2::new(0.0, -94.0 - 250.0));
    g.run(0.2);
    assert!(g.app.world().get::<Unit>(far).is_none(), "beyond 260 m it is taken back");
    assert!(g.app.world().get::<Unit>(near).is_some(), "at 250 m it is still on patrol");
}

#[test]
fn a_leaving_car_is_taken_back_at_110_m_while_the_player_has_stars() {
    let mut g = Game::new(vec![]);
    g.send(SetStars { stars: 1 });
    g.run(5.0);
    let far = police_car_at(&mut g, Duty::Leave, Vec2::new(0.0, -94.0 - 120.0));
    let near = police_car_at(&mut g, Duty::Leave, Vec2::new(0.0, -94.0 - 100.0));
    g.run(0.2);
    assert!(g.app.world().get::<Unit>(far).is_none(), "at 120 m a leaving car is taken back");
    assert!(g.app.world().get::<Unit>(near).is_some(), "at 100 m it is still leaving");
    assert_eq!(g.app.world().get::<Unit>(near).map(|u| u.duty), Some(Duty::Leave));
}

#[test]
fn a_leaving_car_with_no_stars_and_too_few_patrols_goes_on_patrol_and_is_kept_at_120_m() {
    let mut g = Game::new(vec![]);
    let car = police_car_at(&mut g, Duty::Leave, Vec2::new(0.0, -94.0 - 120.0));
    g.run(0.2);
    let unit = g.app.world().get::<Unit>(car).expect("it is not taken back: it becomes a patrol car first");
    assert_eq!(unit.duty, Duty::Patrol, "no stars and fewer than two patrols: it goes back on patrol");
}

/// The officer seated in a police car made by `police_car_at`.
fn crew_of(g: &Game, car: Entity) -> Entity {
    g.app.world().get::<Unit>(car).unwrap().crew[0]
}

#[test]
fn a_paid_officer_sends_the_car_back_for_them_and_is_no_longer_in_the_chase() {
    let mut g = Game::new(vec![]);
    let car = police_car_at(&mut g, Duty::Respond, Vec2::new(0.0, -94.0 - 20.0));
    let officer = crew_of(&g, car);
    // The bribe has taken the stars away before the officer is told.
    g.send(SetStars { stars: 0 });
    g.send(oc_contract::Bribed { who: officer });
    g.run(0.2);
    assert!(g.app.world().get::<oc_contract::PaidOff>(officer).is_some(), "the officer is paid off");
    let unit = g.app.world().get::<Unit>(car).expect("the car is still here");
    assert!(!unit.out, "the car is not out on the road: its crew walk back to it and get in");
    assert_ne!(unit.duty, Duty::Respond, "the car is not sent after the player");
}

#[test]
fn a_new_star_takes_the_paid_off_mark_away() {
    let mut g = Game::new(vec![]);
    let car = police_car_at(&mut g, Duty::Leave, Vec2::new(0.0, -94.0 - 20.0));
    let officer = crew_of(&g, car);
    g.send(SetStars { stars: 0 });
    g.send(oc_contract::Bribed { who: officer });
    g.run(0.2);
    assert!(g.app.world().get::<oc_contract::PaidOff>(officer).is_some());
    // A new crime in front of them: the player gets a star again.
    g.send(SetStars { stars: 1 });
    g.run(0.2);
    assert!(g.app.world().get::<oc_contract::PaidOff>(officer).is_none(), "a new star ends the leave");
}

#[test]
fn a_paid_officer_whose_car_is_gone_stays_paid_off_and_does_not_break_the_game() {
    let mut g = Game::new(vec![]);
    let car = police_car_at(&mut g, Duty::Leave, Vec2::new(0.0, -94.0 - 20.0));
    let officer = crew_of(&g, car);
    g.send(SetStars { stars: 0 });
    g.send(oc_contract::Bribed { who: officer });
    g.app.world_mut().despawn(car);
    g.run(0.5);
    assert!(g.app.world().get::<oc_contract::PaidOff>(officer).is_some(), "still paid off, on foot");
}
