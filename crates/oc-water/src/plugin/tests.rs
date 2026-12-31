//! The plugin in a small app without a renderer: an empty town by the bay, and a stand-in for core that makes people.

use super::*;
use crate::{berths::BOATS, water::*};
use oc_city::{collide::World as Solids, export::City};
use std::path::Path;

fn make(mut asked: MessageReader<MakePerson>, mut commands: Commands) {
    for m in asked.read() {
        commands.entity(m.entity).insert(person(m.role, m.at));
    }
}
fn person(role: Role, at: Vec3) -> impl Bundle {
    let half = Vec3::new(0.34, 0.88, 0.34);
    (Person { role, seed: 1 }, Body { at, half, ..default() }, Motion::Free, Walk::default(), Act::Move)
}

#[derive(Resource, Default)]
struct Heard {
    pulled: usize,
    harm: f32,
    paid: i64,
    beats: usize,
}

/// The player stands on the first pontoon beside their rowing boat.
fn app() -> (App, Entity) {
    let mut app = App::new();
    let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
    let town = Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(Vec::new())), folder: PathBuf::new() };
    app.add_plugins(MinimalPlugins)
        .init_resource::<Clock>()
        .init_resource::<Weather>()
        .init_resource::<Pressed>()
        .init_resource::<Menu>()
        .add_message::<SaveRequest>()
        .init_resource::<View>()
        .init_resource::<Prompt>()
        .init_resource::<Blips>()
        .init_resource::<SaveParts>()
        .init_resource::<Heard>()
        .insert_resource(town)
        .add_message::<MakePerson>()
        .add_message::<MakeCar>()
        .add_message::<Release>()
        .add_message::<GetIn>()
        .add_message::<GetOut>()
        .add_message::<GotIn>()
        .add_message::<GotOut>()
        .add_message::<Teleport>()
        .add_message::<Crash>()
        .add_message::<Struck>()
        .add_message::<Hurt>()
        .add_message::<Effect>()
        .add_message::<Notice>()
        .add_message::<Pay>()
        .add_message::<GiveWeapon>()
        .add_message::<PlaySound>()
        .add_message::<Fired>()
        .add_message::<Alarm>()
        .add_message::<Saving>()
        .add_message::<Restored>()
        .configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain())
        .add_plugins(WaterPlugin { assets: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets") })
        .add_systems(Update, make.after(Phase::Think).before(Phase::Move))
        .add_systems(
            PostUpdate,
            |mut i: MessageReader<GotIn>,
             mut h: MessageReader<Hurt>,
             mut p: MessageReader<Pay>,
             mut s: MessageReader<PlaySound>,
             mut heard: ResMut<Heard>| {
                heard.paid += p.read().map(|p| p.amount).sum::<i64>();
                heard.beats += s.read().filter(|s| s.name == "heartbeat").count();
                heard.pulled += i.read().filter(|g| g.pulled_out.is_some()).count();
                heard.harm += h.read().map(|h| h.amount).sum::<f32>();
            },
        );
    let at = Vec3::new(633.6, SEA + 0.55, PONTOONS[0] + 1.0);
    let me = app.world_mut().spawn((Player, person(Role::Player, at))).id();
    run(&mut app, 3);
    (app, me)
}

fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        let mut clock = app.world_mut().resource_mut::<Clock>();
        clock.dt = 1.0 / 30.0;
        clock.seconds += 1.0 / 30.0;
        *app.world_mut().resource_mut::<Prompt>() = Prompt::default();
        app.update();
        app.world_mut().resource_mut::<Pressed>().just.clear();
    }
}
fn press(app: &mut App, action: Action) {
    app.world_mut().resource_mut::<Pressed>().just.push(action);
    run(app, 1);
}
fn body(app: &App, e: Entity) -> Body {
    *app.world().get::<Body>(e).unwrap()
}
/// Steps over the edge and to a seat, each frame a small bit of the way.
fn aboard(app: &mut App, who: Entity) {
    let mut before = body(app, who).at;
    for i in 0..30 * 4 {
        run(app, 1);
        if app.world().get::<Seated>(who).is_some() {
            assert!(i > 15, "aboard after {i} frames");
            return;
        }
        let now = body(app, who).at;
        assert!(now.distance(before) < 0.35, "{} m in one frame", now.distance(before));
        before = now;
    }
}
fn boats(app: &mut App) -> Vec<(Entity, Craft, Vehicle)> {
    app.world_mut().query::<(Entity, &Craft, &Vehicle)>().iter(app.world()).map(|(e, c, v)| (e, c.clone(), v.clone())).collect()
}

#[test]
fn the_player_boards_sails_out_jumps_in_and_climbs_aboard_again() {
    let (mut app, me) = app();
    assert_eq!(boats(&mut app).len(), BERTHS.len() + ROUTES.len());
    assert_eq!(app.world().resource::<Yard>().0.len(), BOATS.len());
    assert_eq!(app.world().resource::<Prompt>().text, "F  BOARD TIDE TABLE · E  NAME");
    press(&mut app, Action::EnterCar);
    aboard(&mut app, me);
    let car = app.world().get::<Seated>(me).expect("aboard").car;
    assert!(app.world().get::<Rider>(me).is_some());
    let start = body(&app, car).at;

    // To the right, clear of the boat that lies ahead, then straight on.
    *app.world_mut().get_mut::<Pedals>(car).unwrap() = Pedals { drive: 1.0, steer: -1.0, handbrake: false };
    run(&mut app, 45);
    app.world_mut().get_mut::<Pedals>(car).unwrap().steer = 0.0;
    run(&mut app, 30 * 13);
    let now = body(&app, car);
    assert!(now.at.distance(start) > 12.0 && now.at.z > start.z + 2.0, "{} to {}", start, now.at);
    assert!(body(&app, me).at.distance(now.at) < 1.5);
    assert!(app.world().resource::<Gauges>().boat.unwrap().speed > 1.0 && app.world().get::<Drone>(car).is_some());

    app.world_mut().write_message(GetOut { who: me, dive: false });
    run(&mut app, 20);
    assert!(app.world().get::<Swimmer>(me).is_some() && app.world().get::<Seated>(me).is_none());
    assert_eq!(*app.world().get::<Motion>(me).unwrap(), Motion::Guided);
    assert!(app.world().resource::<Gauges>().strength.is_some());

    app.world_mut().write_message(GetIn { who: me, car, seat: 0, force: true });
    aboard(&mut app, me);
    assert!(app.world().get::<Swimmer>(me).is_none() && app.world().get::<Seated>(me).is_some());

    // A wreck puts everybody into the water and is cleared away.
    app.world_mut().get_mut::<Vehicle>(car).unwrap().shape = 0.0;
    run(&mut app, 30 * 22);
    assert!(app.world().get::<Seated>(me).is_none() && app.world().get::<Swimmer>(me).is_some());
    run(&mut app, 30 * 14);
    assert!(app.world().get_entity(car).is_err());
}

#[test]
fn a_skipper_gives_a_ride_and_is_thrown_out_and_swims_ashore() {
    let (mut app, me) = app();
    run(&mut app, 30 * 3);
    let (car, _, vehicle) = boats(&mut app).into_iter().find(|b| b.2.model == "cormorant_trawler" && b.1.course.is_some()).unwrap();
    let skipper = vehicle.seats[0].expect("a skipper");
    // By the harbour wall, a short way from a ladder and clear of the pontoons: beside one the skipper only steps onto it.
    app.world_mut().write_message(Teleport { who: car, at: Vec3::new(622.0, SEA, 200.0), yaw: 0.0 });
    app.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::new(619.5, SEA, 200.0);
    // A public boat takes nobody along whom the police are after.
    app.world_mut().entity_mut(car).insert(Lawful);
    app.insert_resource(Wanted { stars: 1, ..default() });
    // The boat is there after the first frame, and the hint looks before that.
    run(&mut app, 2);
    assert!(app.world().resource::<Prompt>().text.starts_with("F  TAKE OVER THE"));
    press(&mut app, Action::Interact);
    run(&mut app, 1);
    assert!(app.world().get::<Seated>(me).is_none() && !app.world().resource::<Prompt>().text.contains("E  RIDE"));
    app.insert_resource(Wanted::default());
    // First the ordinary way: a ride along, and the skipper stays at the helm.
    run(&mut app, 1);
    press(&mut app, Action::Interact);
    aboard(&mut app, me);
    assert_eq!(app.world().get::<Seated>(me).map(|s| (s.car, s.seat)), Some((car, 1)));
    assert_eq!(app.world().get::<Vehicle>(car).unwrap().seats[0], Some(skipper));
    // Where there is water on both sides.
    app.world_mut().write_message(Teleport { who: car, at: Vec3::new(627.0, SEA, 200.0), yaw: 0.0 });
    run(&mut app, 2);
    // Over the deck to the helm, and there the skipper has to go: also on foot, to the side and into the water.
    app.world_mut().write_message(GetIn { who: me, car, seat: 0, force: true });
    run(&mut app, 5);
    assert!(app.world().get::<Seated>(me).is_none() && app.world().get::<Vehicle>(car).unwrap().seats[0] == Some(skipper));
    let mut before = [me, skipper].map(|e| body(&app, e).at);
    let mut swam = false;
    for _ in 0..30 * 12 {
        run(&mut app, 1);
        swam |= app.world().get::<Swimmer>(skipper).is_some();
        // Core lets them fall from the side.
        let off = app.world().get::<Seated>(skipper).is_none() && app.world().get::<Steps>(skipper).is_none();
        if off && !swam {
            app.world_mut().get_mut::<Body>(skipper).unwrap().at.y -= 0.1;
        }
        for (was, who) in before.iter_mut().zip([me, skipper]) {
            let now = body(&app, who).at;
            // The hips are put on the seat.
            assert!(now.distance(*was) < 1.1, "{} m in one frame", now.distance(*was));
            *was = now;
        }
    }
    assert_eq!(app.world().get::<Seated>(me).map(|s| (s.car, s.seat)), Some((car, 0)));
    assert_eq!(app.world().resource::<Heard>().pulled, 1);
    assert!(swam);
    run(&mut app, 30 * 60);
    assert!(app.world().get::<Swimmer>(skipper).is_none(), "still in the water at {}", body(&app, skipper).at);
    assert!(body(&app, skipper).at.y > -0.1);
    assert_eq!(app.world().resource::<Heard>().harm, 0.0);
}

#[test]
fn from_boat_to_boat_one_steps_over_both_sides() {
    let (mut app, me) = app();
    run(&mut app, 30 * 3);
    let all = boats(&mut app);
    let of = |model: &str| all.iter().find(|b| b.2.model == model && b.1.course.is_none()).unwrap_or_else(|| panic!("no {model}")).0;
    // Two broad ones, one of which has its helm in the middle.
    let [big, small] = ["heron_cruiser", "skerry_speedboat"].map(of);
    let wide = |e: Entity| app.world().get::<Body>(e).unwrap().half.x;
    let gap = wide(big) + wide(small) + 0.5;
    for (car, x) in [(big, 0.0), (small, gap)] {
        app.world_mut().write_message(Teleport { who: car, at: Vec3::new(630.0 + x, SEA, 200.0), yaw: 0.0 });
    }
    run(&mut app, 2);
    app.world_mut().get_mut::<Body>(me).unwrap().at = body(&app, small).at + Vec3::Y * 0.6;
    app.world_mut().write_message(GetIn { who: me, car: small, seat: 0, force: true });
    run(&mut app, 60);
    assert_eq!(app.world().get::<Seated>(me).map(|s| s.car), Some(small));
    // Offered from the seat, however broad the boats are.
    assert!(app.world().resource::<Prompt>().text.starts_with("E  STEAL THE"), "{}", app.world().resource::<Prompt>().text);
    for (from, to) in [(small, big), (big, small)] {
        app.world_mut().write_message(GetIn { who: me, car: to, seat: 0, force: true });
        let mut was = body(&app, me).at;
        for i in 0.. {
            run(&mut app, 1);
            let now = body(&app, me).at;
            assert!(now.distance(was) < 1.1, "{} m in one frame, {i}", now.distance(was));
            was = now;
            if app.world().get::<Seated>(me).is_some_and(|s| s.car == to) {
                assert!(i > 20, "over after {i} frames");
                break;
            }
            assert!(i < 30 * 12 && app.world().get::<Swimmer>(me).is_none(), "at {now}");
        }
        assert!(app.world().get::<Vehicle>(from).unwrap().seats[0].is_none());
    }
}

#[test]
fn a_boat_whose_skipper_is_shot_falls_silent_and_is_cleared_away_with_them() {
    let (mut app, me) = app();
    run(&mut app, 30 * 3);
    let on_round = |b: &(Entity, Craft, Vehicle)| b.2.model == "cormorant_trawler" && b.1.course.is_some();
    let (car, original, vehicle) = boats(&mut app).into_iter().find(on_round).unwrap();
    let original_name = original.name;
    let skipper = vehicle.seats[0].expect("a skipper");
    assert!(app.world().get::<Drone>(car).is_some());

    app.world_mut().get_mut::<Body>(me).unwrap().at = body(&app, car).at + Vec3::new(60.0, 30.0, 0.0);
    app.world_mut().entity_mut(skipper).insert(Dead { since: 0.0, by: None });
    run(&mut app, 45);
    assert!(app.world().get::<Drone>(car).is_none(), "nobody holds the throttle");
    assert_eq!(app.world().get::<Vehicle>(car).unwrap().seats[0], Some(skipper), "not taken away in view");

    app.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::new(-1500.0, 5.0, -1500.0);
    run(&mut app, 30 * 6);
    assert!(app.world().get_entity(car).is_err() && app.world().get_entity(skipper).is_err());
    let after = boats(&mut app);
    assert_eq!(after.iter().filter(|b| on_round(b)).count(), 1, "another sails the round");
    assert_eq!(after.iter().find(|b| on_round(b)).unwrap().1.name, original_name);
}

#[test]
fn who_comes_aboard_from_the_water_takes_hold_and_climbs_and_is_nowhere_at_once() {
    for (model, seat) in [("gannet_jetski", 1), ("otter_rowboat", 1), ("skerry_speedboat", 2), ("cormorant_trawler", 2)] {
        for by in [Vec3::new(5.0, 0.0, 2.0), Vec3::new(-4.0, 0.0, -5.0), Vec3::new(0.0, 0.0, 7.0)] {
            let (mut app, _) = app();
            let at = Vec3::new(850.0, 0.0, 100.0);
            let boat = app.world_mut().spawn_empty().id();
            let (keeper, motion) = (Keeper::Story, Motion::Free);
            app.world_mut().write_message(MakeCar {
                entity: boat,
                owner: "missions",
                model: model.into(),
                paint: 0,
                keeper,
                at,
                yaw: 1.0,
                motion,
            });
            let who = app.world_mut().spawn(person(Role::Story, (at + by).with_y(SEA - 1.46))).id();
            run(&mut app, 3);
            let (mut before, mut climbs, mut furthest) = (body(&app, who).at, 0, 0.0_f32);
            for i in 0..30 * 12 {
                if i % 15 == 0 {
                    app.world_mut().write_message(GetIn { who, car: boat, seat, force: false });
                }
                run(&mut app, 1);
                if app.world().get::<Seated>(who).is_some() {
                    break;
                }
                let now = body(&app, who).at;
                furthest = furthest.max(now.distance(before));
                before = now;
                climbs += usize::from(app.world().get::<Swimmer>(who).is_some_and(|s| s.climbs().is_some()));
            }
            let sits = app.world().get::<Seated>(who).map(|s| (s.car, s.seat));
            assert_eq!(sits, Some((boat, seat)), "{model} from {by}");
            assert_eq!(app.world().get::<Vehicle>(boat).unwrap().seats[seat as usize], Some(who));
            assert!(app.world().get::<Swimmer>(who).is_none() && app.world().get::<Hauls>(who).is_none());
            assert!((45..60).contains(&climbs), "{model} from {by}: {climbs} frames on the edge");
            // Thirty frames a second: nobody jumps, and the hips come to the seat from near by.
            assert!(furthest < 0.35, "{model} from {by}: {furthest} m in one frame");
            let hips = app.world().get::<Rider>(who).map_or(Vec3::ZERO, |r| r.hip);
            assert!((before.y + 0.93 - hips.y).abs() < 0.75, "{model} from {by}: hips from {} to {}", before.y + 0.93, hips.y);
        }
    }
}

#[test]
fn a_mission_has_a_yacht_made_that_people_reach_from_the_water_and_that_lies_at_anchor() {
    let (mut app, _) = app();
    let at = Vec3::new(850.0, 0.0, 100.0);
    let [yacht, on_land] = [at, Vec3::ZERO].map(|at| {
        let entity = app.world_mut().spawn_empty().id();
        let model = "heron_cruiser".into();
        let (keeper, motion) = (Keeper::Story, Motion::Free);
        app.world_mut().write_message(MakeCar { entity, owner: "missions", model, paint: 0xffffff, keeper, at, yaw: 1.0, motion });
        entity
    });
    // Feet well under the surface: nothing here lets people fall into the water.
    let crew = [Vec3::new(-10.0, SEA - 1.6, 0.0), Vec3::new(4.0, SEA - 1.6, 9.0)]
        .map(|by| app.world_mut().spawn(person(Role::Story, at + by)).id());
    let off = app.world_mut().spawn(person(Role::Story, at + Vec3::new(0.0, SEA - 1.6, 40.0))).id();
    app.world_mut().entity_mut(off).insert(Walk { way: Vec2::X, speed: 3.0, ..default() });
    // A mission asks until they sit.
    for _ in 0..25 {
        for (who, seat) in crew.into_iter().zip(0..) {
            app.world_mut().write_message(GetIn { who, car: yacht, seat, force: false });
        }
        run(&mut app, 18);
    }
    let vehicle = app.world().get::<Vehicle>(yacht).unwrap();
    assert_eq!((vehicle.seats, vehicle.keeper), ([Some(crew[0]), Some(crew[1]), None, None], Keeper::Story));
    assert_eq!(app.world().get::<Owner>(yacht).unwrap().0, "missions");
    assert!(app.world().get::<Craft>(on_land).is_none());
    assert!(body(&app, off).at.x > at.x + 12.0, "swims where it is sent: {}", body(&app, off).at);

    // The skipper holds the brake in a gale; and nobody puts a boat on land.
    app.world_mut().get_mut::<Pedals>(yacht).unwrap().handbrake = true;
    run(&mut app, 60);
    *app.world_mut().resource_mut::<Weather>() = Weather { wind: Vec2::new(-14.0, 12.0), rain: 1.0, ..default() };
    app.world_mut().write_message(Teleport { who: yacht, at: Vec3::ZERO, yaw: 0.0 });
    run(&mut app, 30 * 60);
    let lies = body(&app, yacht).at;
    assert!(flat(lies).distance(flat(at)) < 4.0, "drifts to {lies}");

    // What the mission leaves behind goes when nobody is near.
    for who in crew {
        app.world_mut().despawn(who);
    }
    app.world_mut().get_mut::<Owner>(yacht).unwrap().0 = "core";
    run(&mut app, 90);
    assert!(app.world().get_entity(yacht).is_err());
}

#[test]
fn a_police_crew_takes_its_seats_at_once_and_sails_where_it_is_sent() {
    let (mut app, me) = app();
    let place = |x: f32, z: f32| Vec3::new(x, -1.6, z);
    let boat = app.world_mut().spawn_empty().id();
    let crew = [place(900.0, 0.0), place(905.0, 60.0)].map(|at| app.world_mut().spawn((person(Role::Officer, at), Owner("army"))).id());
    let model = "harbour_patrol".into();
    let (keeper, motion, at) = (Keeper::Police, Motion::Free, place(900.0, 0.0));
    app.world_mut().write_message(MakeCar { entity: boat, owner: "army", model, paint: 0xffffff, keeper, at, yaw: 0.0, motion });
    for (who, seat) in crew.into_iter().zip([0, 2]) {
        app.world_mut().write_message(GetIn { who, car: boat, seat, force: false });
    }
    run(&mut app, 3);
    assert_eq!(app.world().get::<Vehicle>(boat).unwrap().seats, [Some(crew[0]), None, Some(crew[1]), None]);
    // Beside the police boat a key gives nobody a ride, nor when they are being arrested; the crew lifts whoever is cuffed aboard.
    let swimmer = body(&app, boat).at + Vec3::new(2.6, -1.0, 0.0);
    app.world_mut().get_mut::<Body>(me).unwrap().at = swimmer;
    press(&mut app, Action::Interact);
    app.world_mut().entity_mut(me).insert(Act::HandsUp);
    press(&mut app, Action::EnterCar);
    run(&mut app, 2);
    assert!(app.world().get::<Seated>(me).is_none());
    app.world_mut().entity_mut(me).insert(Act::Cuffed);
    app.world_mut().get_mut::<Body>(me).unwrap().at = swimmer + Vec3::X * 4.0;
    // Up over the side and to the bench, all of it seen.
    let mut was = body(&app, me).at;
    for i in 0.. {
        if app.world().get::<Seated>(me).is_none() {
            app.world_mut().write_message(GetIn { who: me, car: boat, seat: 1, force: false });
        }
        run(&mut app, 1);
        let now = body(&app, me).at;
        assert!(i < 4 || now.distance(was) < 1.1, "{} m in one frame, {i}", now.distance(was));
        was = now;
        if app.world().get::<Seated>(me).is_some_and(|s| s.car == boat && s.seat == 1) {
            assert!(i > 60, "aboard after {i} frames");
            break;
        }
        assert!(i < 30 * 12, "at {now}");
    }
    app.world_mut().entity_mut(boat).insert(Sail { to: Vec2::new(760.0, 90.0), pace: 1.0, stop: 12.0 });
    // A seaplane floats on the straight way there.
    let plane = place(830.0, 45.0);
    app.world_mut().spawn((Body { at: plane, ..default() }, OffRoad::Aircraft));
    let mut closest = f32::MAX;
    for _ in 0..200 {
        run(&mut app, 6);
        closest = closest.min(body(&app, boat).at.distance(plane));
    }
    assert!(closest > 8.0, "{closest} m from the seaplane");
    let now = body(&app, boat);
    assert!(flat(now.at).distance(Vec2::new(760.0, 90.0)) < 20.0 && now.velocity.length() < 1.5, "{} at {}", now.at, now.velocity);
}

/// The ferry. Were it empty for a moment, a mission that needs such a boat would take it for a free one.
#[test]
fn a_skipper_who_was_made_with_the_boat_is_at_the_helm_at_once() {
    let (mut app, _) = app();
    let at = Vec3::new(900.0, -1.6, 0.0);
    let skipper = app.world_mut().spawn((person(Role::Civilian, at), Owner("transit"))).id();
    let car = app.world_mut().spawn_empty().id();
    app.world_mut().write_message(MakeCar {
        entity: car,
        owner: "transit",
        model: "heron_cruiser".into(),
        paint: 0,
        keeper: Keeper::Civilian,
        at,
        yaw: 0.0,
        motion: Motion::Guided,
    });
    run(&mut app, 2);
    // Off the side of the hull, as the joined game does it in the first frame.
    app.world_mut().get_mut::<Body>(skipper).unwrap().at = at + Vec3::new(-1.92, -1.4, 0.0);
    run(&mut app, 1);
    app.world_mut().write_message(GetIn { who: skipper, car, seat: 0, force: false });
    run(&mut app, 2);
    assert_eq!(app.world().get::<Vehicle>(car).unwrap().seats[0], Some(skipper));
}

#[test]
fn from_a_deck_out_at_sea_one_jumps_over_the_side() {
    let (mut app, me) = app();
    let car = app.world_mut().spawn_empty().id();
    let (model, at) = ("heron_cruiser".into(), Vec3::new(900.0, -1.6, 0.0));
    let (keeper, motion) = (Keeper::Story, Motion::Free);
    app.world_mut().write_message(MakeCar { entity: car, owner: "missions", model, paint: 0, keeper, at, yaw: 0.4, motion });
    run(&mut app, 2);
    let craft = |app: &App| app.world().get::<Craft>(car).map(|c| (c.boat, c.kind)).unwrap();
    let (boat, kind) = craft(&app);
    let m = app.world().resource::<Yard>().0[kind].model.clone();
    app.world_mut().get_mut::<Body>(me).unwrap().at = boat.place(m.walk[0]);
    run(&mut app, 1);
    assert_eq!(app.world().resource::<Prompt>().read_f(), Some("TAKE THE HELM"));
    press(&mut app, Action::Interact);
    assert!(app.world().get::<Steps>(me).is_some());
    run(&mut app, 60 * 6);
    let (boat, _) = craft(&app);
    assert!(app.world().get::<Steps>(me).is_none());
    assert!(!aboard::on_board(&m, boat.turned().inverse() * (body(&app, me).at - boat.at)), "{}", body(&app, me).at);
}

#[test]
fn who_walks_off_the_quay_swims_and_the_save_keeps_the_boat_where_it_lies() {
    let (mut app, me) = app();
    let mine = |app: &mut App| boats(app).into_iter().filter(|b| b.2.keeper == Keeper::Player).collect::<Vec<_>>();
    let own = mine(&mut app)[0].0;
    app.world_mut().write_message(Teleport { who: own, at: Vec3::new(700.0, 0.0, 250.0), yaw: 1.0 });
    run(&mut app, 2);
    app.world_mut().write_message(Saving);
    run(&mut app, 1);
    app.world_mut().write_message(Teleport { who: own, at: Vec3::new(640.0, 0.0, 100.0), yaw: 0.0 });
    run(&mut app, 1);
    app.world_mut().write_message(Restored);
    run(&mut app, 2);
    let after = mine(&mut app);
    assert_eq!(after.len(), 1);
    assert!(after[0].0 != own && flat(after[0].1.boat.at).distance(Vec2::new(700.0, 250.0)) < 0.5, "{}", after[0].1.boat.at);

    *app.world_mut().get_mut::<Body>(me).unwrap() = Body { at: Vec3::new(614.0, -3.6, 200.0), velocity: Vec3::NEG_Y * 7.0, ..default() };
    run(&mut app, 1);
    let s = *app.world().get::<Swimmer>(me).expect("swims");
    assert_eq!(s.way, Way::Under);
    app.world_mut().resource_mut::<Pressed>().down.push(Action::Jump);
    run(&mut app, 90);
    assert_eq!(app.world().get::<Swimmer>(me).unwrap().way, Way::Surface);
}

#[test]
fn a_find_is_taken_with_a_key_paid_for_once_and_stays_away_after_loading() {
    let (mut app, me) = app();
    let find = &deep::FINDS[1];
    // First the tank, which lies on the pontoon.
    app.world_mut().get_mut::<Body>(me).unwrap().at = deep::TANK + Vec3::Z * 0.7;
    run(&mut app, 1);
    assert_eq!(app.world().resource::<Prompt>().text, "E  TAKE THE DIVING TANK");
    press(&mut app, Action::Interact);
    app.world_mut().get_mut::<Body>(me).unwrap().at = find.at() + Vec3::new(0.0, 0.1, 0.6);
    app.world_mut().resource_mut::<Pressed>().down.push(Action::Crouch);
    run(&mut app, 3);
    assert_eq!(app.world().resource::<Prompt>().text, "E  TAKE THE DROPPED BAG");
    assert_eq!(app.world().get::<Swimmer>(me).unwrap().air, deep::TANK_AIR);
    press(&mut app, Action::Interact);
    press(&mut app, Action::Interact);
    assert_eq!(app.world().resource::<Heard>().paid, find.pays);
    app.world_mut().write_message(Saving);
    run(&mut app, 1);
    *app.world_mut().resource_mut::<Dive>() = Dive::default();
    app.world_mut().write_message(Restored);
    run(&mut app, 2);
    let dive = app.world().resource::<Dive>();
    let day = app.world().resource::<Clock>().day;
    assert!(dive.tank && !dive.lies(1, day) && dive.lies(1, day + find.days));
    // A new game starts without.
    app.world_mut().resource_mut::<SaveParts>().0.clear();
    app.world_mut().write_message(Restored);
    run(&mut app, 2);
    assert_eq!(*app.world().resource::<Dive>(), Dive::default());
}

#[test]
fn gear_is_bought_from_the_board_and_put_on_and_off_at_the_water() {
    use crate::gear::Gear;
    let (mut app, me) = app();
    app.insert_resource(Wallet { cash: 100, ..default() });
    let before = |g: Gear| g.at() - Vec3::Z * 0.5;
    let marked = |app: &App| app.world().resource::<Blips>().0.contains_key("water.wreck.5");
    let mut deep = Dive::default();
    assert!(!marked(&app));
    deep.gets(Gear::Suit);
    app.insert_resource(deep);
    run(&mut app, 1);
    assert!(marked(&app), "who can get down to the wreck knows where it is");
    app.insert_resource(Dive::default());
    app.world_mut().get_mut::<Body>(me).unwrap().at = before(Gear::Suit);
    run(&mut app, 1);
    assert_eq!(app.world().resource::<Prompt>().text, "E  DIVING SUIT · $350");
    press(&mut app, Action::Interact);
    assert!(!app.world().resource::<Dive>().owns(), "too dear");
    app.world_mut().get_mut::<Body>(me).unwrap().at = before(Gear::Fins);
    run(&mut app, 1);
    press(&mut app, Action::Interact);
    assert!(app.world().resource::<Dive>().worn().has(Gear::Fins));
    assert_eq!(app.world().resource::<Heard>().paid, -Gear::Fins.price());
    // Off again, which takes a while.
    run(&mut app, 80);
    assert_eq!(app.world().resource::<Prompt>().text, "E  TAKE OFF THE DIVING GEAR");
    press(&mut app, Action::Interact);
    assert!(app.world().get::<Pastime>(me).is_some() && !app.world().resource::<Dive>().off);
    run(&mut app, 150);
    assert!(app.world().get::<Pastime>(me).is_none() && app.world().resource::<Dive>().off);
}

/// The murk is laid on last, on top of what quality, outlines and the camera's filters have put into the same rows.
#[test]
fn the_murk_leaves_alone_what_is_not_its_own() {
    let mut rows = [Vec4::splat(0.5); LOOK];
    (rows[8].w, rows[15].w, rows[27].w, rows[2].w, rows[3].w) = (2.0, 1.0, 6.0, 77.0, 1.0);
    let before = rows;
    Murk::default().dim(&mut rows);
    assert_eq!(rows, before, "in the air there is none");
    Murk { deep: Some(6.0), lamp: Some((Vec3::ONE, Vec3::Z)), want: 0.0, stirred: 0.0 }.dim(&mut rows);
    let own = |rows: &[Vec4; LOOK]| [rows[8].w, rows[15].w, rows[27].w, rows[2].w, rows[3].w];
    assert_eq!(own(&rows), own(&before), "the lamp shines, and the picture costs what it did");
    assert!(rows[8].truncate() == Vec3::Z && rows[4].w <= CLEAR);
    assert_eq!((rows[4].truncate(), rows[11].w), (rows[5].truncate(), 0.0), "one colour all round, no low sun in it");
}

#[test]
fn the_free_camera_dives_and_comes_up_while_time_stands_still() {
    let (mut app, _) = app();
    // As core has it: in a pause only the start and the end of a frame run.
    app.configure_sets(Update, Phase::React.run_if(|clock: Res<Clock>| clock.dt > 0.0));
    app.world_mut().resource_mut::<Clock>().dt = 0.0;
    for (y, under) in [(SEA + 6.0, false), (SEA - 3.0, true), (SEA + 6.0, false)] {
        app.world_mut().resource_mut::<View>().eye = Vec3::new(900.0, y, 100.0);
        app.update();
        assert_eq!(app.world().resource::<Murk>().deep.is_some(), under, "at {y}");
    }
}

#[test]
fn the_last_breath_is_heard_and_seen_and_the_moray_bites() {
    let (mut app, me) = app();
    let below = |app: &mut App, at: Vec3, breath: f32| {
        app.world_mut().get_mut::<Body>(me).unwrap().at = at;
        app.world_mut().resource_mut::<View>().eye = at + Vec3::new(0.0, 1.6, -2.0);
        app.world_mut().entity_mut(me).insert(Swimmer { way: Way::Under, breath, ..default() });
        let before = app.world().resource::<below::Air>().bubbles.len();
        run(app, 60);
        let murk = *app.world().resource::<Murk>();
        (app.world().resource::<below::Air>().bubbles.len() - before, app.world().resource::<Heard>().beats, murk.want)
    };
    app.world_mut().resource_mut::<Pressed>().down.push(Action::Crouch);
    let bed = Vec3::new(850.0, bottom(Vec2::new(850.0, 100.0)) + 0.2, 100.0);
    let (calm, none, light) = below(&mut app, bed, 1.0);
    assert!((1..4).contains(&calm) && none == 0 && light == 0.0, "{calm} {none} {light}");
    let (last, beats, dark) = below(&mut app, bed, 0.12);
    assert!(last > 8 && (2..6).contains(&beats) && dark > 0.6, "{last} {beats} {dark}");
    assert_eq!(app.world().resource::<Heard>().harm, 0.0);

    // Beside its hole, with air enough. The prompt says so first.
    let by = deep::WRECKS[0].place(crate::beasts::HOLE + Vec3::new(0.2, -0.4, 1.3));
    app.world_mut().get_mut::<Body>(me).unwrap().at = by;
    app.world_mut().entity_mut(me).insert(Swimmer { way: Way::Under, ..default() });
    run(&mut app, 30);
    assert!(app.world().resource::<Prompt>().text.starts_with("A MORAY"), "{:?}", app.world().resource::<Prompt>().text);
    run(&mut app, 60);
    assert!((5.0..12.0).contains(&app.world().resource::<Heard>().harm), "one bite: {}", app.world().resource::<Heard>().harm);
}

#[test]
fn short_of_air_one_reads_that_first_and_still_takes_the_find() {
    let find = &deep::FINDS[1];
    let moray = deep::WRECKS[0].place(crate::beasts::HOLE + Vec3::new(0.2, -0.4, 1.3));
    for (at, own) in [(find.at() + Vec3::new(0.0, 0.1, 0.6), "E  TAKE THE DROPPED BAG"), (moray, "A MORAY")] {
        // A third of a breath is ten seconds, a fifth is six. The hurt begins with none.
        for (breath, first) in [(0.33, own), (0.2, AIR_HINT)] {
            let (mut app, me) = app();
            app.world_mut().resource_mut::<Pressed>().down.push(Action::Crouch);
            app.world_mut().get_mut::<Body>(me).unwrap().at = at;
            app.world_mut().entity_mut(me).insert(Swimmer { way: Way::Under, breath, ..default() });
            run(&mut app, 30);
            let text = app.world().resource::<Prompt>().text.clone();
            assert!(text.starts_with(first), "{breath}: {text}");
            press(&mut app, Action::Interact);
            press(&mut app, Action::Interact);
            let pays = if own.starts_with('E') { find.pays } else { 0 };
            assert_eq!(app.world().resource::<Heard>().paid, pays, "{breath}: once, also under the line about the air");
        }
    }
}

#[test]
fn a_boat_is_not_boarded_where_the_key_stood_for_a_car() {
    for (line, boards) in [("F  STEAL THE HALDEN SUV", false), ("F  BOARD TIDE TABLE · E  NAME", true), ("E  STOP CALL", true)] {
        let (mut app, me) = app();
        let read = move |mut p: ResMut<Prompt>| p.was = Some([line.into(), String::new()]);
        app.add_systems(Update, read.after(Phase::Input).before(Phase::Think));
        press(&mut app, Action::EnterCar);
        aboard(&mut app, me);
        assert_eq!(app.world().get::<Seated>(me).is_some(), boards, "{line}");
    }
}

#[test]
fn on_a_big_boat_one_walks_about_before_one_takes_the_helm_and_goes_ashore_by_the_edge() {
    let (mut app, me) = app();
    let (car, craft, _) = boats(&mut app).into_iter().find(|b| b.2.model == "heron_cruiser" && b.1.home.is_some()).unwrap();
    let yard = app.world().resource::<Yard>().clone();
    let m = &yard.0[craft.kind].model;
    let quay = craft.boat.leave(m, 0, app.world().resource::<Sea>());
    let Landing::Ashore(quay) = quay else { panic!("no quay beside it") };
    app.world_mut().get_mut::<Body>(me).unwrap().at = quay;
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Prompt>().text, format!("F  BOARD THE {}", craft.name));
    // Never farther in one frame than a step, whatever they do.
    let walk = |app: &mut App, done: &dyn Fn(&App) -> bool| {
        let mut before = body(app, me).at;
        for _ in 0..30 * 12 {
            run(app, 1);
            let now = body(app, me).at;
            assert!(now.distance(before) < 0.5, "{} m in one frame, to {now}", now.distance(before));
            before = now;
            if done(app) {
                return;
            }
        }
        panic!("never there, at {before}");
    };
    let free = |app: &App| app.world().get::<Steps>(me).is_none();
    let local = |app: &App| {
        let boat = app.world().get::<Craft>(car).unwrap().boat;
        boat.turned().inverse() * (body(app, me).at - boat.at)
    };
    press(&mut app, Action::EnterCar);
    walk(&mut app, &free);
    assert!(app.world().get::<Seated>(me).is_none() && *app.world().get::<Motion>(me).unwrap() == Motion::Free);
    assert!(aboard::on_board(m, local(&app)) && (local(&app).y - m.deck_y).abs() < 0.1, "{}", local(&app));
    run(&mut app, 1);
    let line = app.world().resource::<Prompt>().line();
    assert!(line.contains("TAKE THE HELM") && line.contains("GO ASHORE"), "{line}");

    // On one's own there is a locker too.
    let keeper = app.world().get::<Vehicle>(car).unwrap().keeper;
    app.world_mut().get_mut::<Vehicle>(car).unwrap().keeper = Keeper::Player;
    run(&mut app, 1);
    let line = app.world().resource::<Prompt>().line();
    assert!(line.contains("HELM · ") && line.ends_with("LOCKER"), "{line}");
    press(&mut app, Action::Reload);
    assert_eq!(app.world().resource::<Messages<AskLocker>>().len(), 1);
    app.world_mut().get_mut::<Vehicle>(car).unwrap().keeper = keeper;

    // From the other end of the deck to the helm.
    app.world_mut().get_mut::<Body>(me).unwrap().at = app.world().get::<Craft>(car).unwrap().boat.place(Vec3::new(0.3, m.deck_y, -3.4));
    run(&mut app, 1);
    press(&mut app, Action::EnterCar);
    walk(&mut app, &|app| app.world().get::<Seated>(me).is_some());
    assert_eq!(app.world().get::<Vehicle>(car).unwrap().seats[0], Some(me));

    // F leaves the helm for the deck.
    run(&mut app, 30);
    app.world_mut().write_message(GetOut { who: me, dive: false });
    press(&mut app, Action::EnterCar);
    walk(&mut app, &free);
    assert!(app.world().get::<Seated>(me).is_none() && aboard::on_board(m, local(&app)), "{}", local(&app));
    assert_eq!(app.world().get::<Vehicle>(car).unwrap().seats[0], None);

    // And E goes ashore.
    run(&mut app, 1);
    press(&mut app, Action::Interact);
    walk(&mut app, &free);
    assert!(!aboard::on_board(m, local(&app)) && dry(flat(body(&app, me).at), 3.0).is_some(), "{}", local(&app));
    assert!(app.world().get::<Swimmer>(me).is_none());
}

#[test]
fn others_walk_all_the_way_to_the_helm_and_off_again_and_out_of_the_water_over_the_deck() {
    let (mut app, me) = app();
    let find = |app: &mut App, id: &str| boats(app).into_iter().find(|b| b.2.model == id && b.1.home.is_some()).unwrap();
    for id in ["tern_sloop", "cormorant_trawler"] {
        let (car, craft, _) = find(&mut app, id);
        let yard = app.world().resource::<Yard>().clone();
        let m = &yard.0[craft.kind].model;
        let Landing::Ashore(quay) = craft.boat.leave(m, 0, app.world().resource::<Sea>()) else { panic!("{id}: no quay") };
        let who = app.world_mut().spawn(person(Role::Story, quay)).id();
        app.world_mut().get_mut::<Body>(me).unwrap().at = quay + Vec3::Y * 20.0;
        let mut before = quay;
        let mut sat = false;
        for i in 0..30 * 24 {
            if !sat && i % 20 == 0 {
                app.world_mut().write_message(GetIn { who, car, seat: 0, force: false });
            }
            run(&mut app, 1);
            let now = body(&app, who).at;
            assert!(now.distance(before) < 0.8, "{id}: {} m in one frame after {i}, to {now}", now.distance(before));
            before = now;
            if !sat && app.world().get::<Seated>(who).is_some() {
                sat = true;
                run(&mut app, 5);
                before = body(&app, who).at;
                app.world_mut().write_message(GetOut { who, dive: false });
            }
        }
        assert!(sat && app.world().get::<Seated>(who).is_none(), "{id}: sat {sat}");
        assert!(app.world().get::<Swimmer>(who).is_none() && dry(flat(before), 3.0).is_some(), "{id}: at {before}");
    }
}

#[test]
fn a_new_name_is_on_the_prompt_and_in_the_save() {
    let (mut app, me) = app();
    press(&mut app, Action::Interact);
    assert_eq!(app.world().resource::<Pressed>().focus, Focus::Menu);
    press(&mut app, Action::Left);
    assert!(app.world().resource::<Menu>().title.contains("SIDE TABLE"));
    for action in [Action::Up, Action::Up, Action::Accept] {
        press(&mut app, action);
    }
    assert_eq!(app.world().resource::<Pressed>().focus, Focus::Game);
    assert!(app.world().resource::<Prompt>().text.contains("BOARD SIDE TABLE"));
    app.world_mut().write_message(Saving);
    run(&mut app, 1);
    assert_eq!(app.world().resource::<SaveParts>().0[KEY][0]["name"], "SIDE TABLE");
    app.world_mut().write_message(Restored);
    run(&mut app, 3);
    press(&mut app, Action::EnterCar);
    aboard(&mut app, me);
    let boat = app.world().get::<Seated>(me).unwrap().car;
    assert_eq!(app.world().get::<Craft>(boat).unwrap().name, "SIDE TABLE");
}

#[test]
fn backing_out_keeps_the_name_and_losing_ownership_closes_the_menu() {
    let (mut app, _) = app();
    let (boat, original, _) = boats(&mut app).into_iter().find(|b| b.2.keeper == Keeper::Player).unwrap();
    for action in [Action::Interact, Action::Left, Action::Back] {
        press(&mut app, action);
    }
    assert_eq!(app.world().get::<Craft>(boat).unwrap().name, original.name);
    press(&mut app, Action::Interact);
    app.world_mut().get_mut::<Vehicle>(boat).unwrap().keeper = Keeper::Civilian;
    run(&mut app, 1);
    assert!(app.world().resource::<Menu>().owner.is_empty());
    assert!(!app.world().resource::<Prompt>().text.contains("E  NAME"));
    press(&mut app, Action::Interact);
    assert_eq!(app.world().resource::<Pressed>().focus, Focus::Game);
}

#[test]
fn a_missing_or_invalid_name_does_not_cost_an_owned_boat() {
    let (mut app, _) = app();
    app.world_mut().write_message(Saving);
    run(&mut app, 1);
    let mut previous = None;
    for name in [None, Some(serde_json::json!(37)), Some(serde_json::json!("TOO LONG TO PRINT"))] {
        let mut parts = app.world_mut().resource_mut::<SaveParts>();
        let row = parts.0.get_mut(KEY).unwrap()[0].as_object_mut().unwrap();
        row.remove("name");
        if let Some(value) = name {
            row.insert("name".into(), value);
        }
        app.world_mut().write_message(Restored);
        run(&mut app, 2);
        let mine: Vec<_> = boats(&mut app).into_iter().filter(|b| b.2.keeper == Keeper::Player).collect();
        assert_eq!(mine.len(), 1);
        let name = &mine[0].1.name;
        assert!(names::valid(name));
        assert_eq!(previous.get_or_insert_with(|| name.clone()), name);
    }
}

#[test]
fn a_locked_door_asks_for_its_key_and_then_swings_open_and_stays_so() {
    let (mut app, me) = app();
    let foot = crate::cleft::DOORS[2].middle() + Vec3::new(0.0, -1.0, 0.9);
    let hold = |app: &mut App, frames: usize| {
        for _ in 0..frames {
            app.world_mut().get_mut::<Body>(me).unwrap().at = foot;
            run(app, 1);
        }
    };
    app.world_mut().resource_mut::<Pressed>().down.push(Action::Crouch);
    app.world_mut().resource_mut::<Dive>().gets(crate::gear::Gear::Suit);
    hold(&mut app, 3);
    assert_eq!(app.world().resource::<Prompt>().text, "LOCKED · THE KEY MUST BE ON BOARD");
    app.world_mut().resource_mut::<Pressed>().just.push(Action::Interact);
    hold(&mut app, 1);
    assert!(!app.world().resource::<Dive>().opened(2));
    app.world_mut().resource_mut::<Dive>().take(crate::cleft::KEY, 1);
    hold(&mut app, 1);
    assert_eq!(app.world().resource::<Prompt>().text, "E  UNLOCK THE ENGINE ROOM");
    app.world_mut().resource_mut::<Pressed>().just.push(Action::Interact);
    hold(&mut app, 2);
    let wide = |app: &App| app.world().resource::<cleft::Doors>().0[2];
    assert!(app.world().resource::<Dive>().opened(2) && wide(&app) < 0.1, "it takes a while: {}", wide(&app));
    hold(&mut app, 90);
    assert_eq!(wide(&app), 1.0);
    // And it is open for whoever loads the game.
    app.world_mut().write_message(Saving);
    run(&mut app, 1);
    *app.world_mut().resource_mut::<Dive>() = Dive::default();
    run(&mut app, 1);
    assert_eq!(wide(&app), 0.0);
    app.world_mut().write_message(Restored);
    run(&mut app, 90);
    assert_eq!(wide(&app), 1.0);
}

#[test]
fn a_bottle_puts_a_cross_on_the_map_until_what_it_tells_of_is_found() {
    let (mut app, me) = app();
    let marks = |app: &App| ["water.bottle", "water.chart"].map(|k| app.world().resource::<Blips>().0.contains_key(k));
    let p = Dive::default().bottle(app.world().resource::<Clock>().day).unwrap();
    app.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::new(p.x + 0.6, SEA - 1.0, p.y);
    run(&mut app, 4);
    assert_eq!(app.world().resource::<Prompt>().text, "E  PICK UP THE BOTTLE");
    assert_eq!(marks(&app), [true, false]);
    press(&mut app, Action::Interact);
    run(&mut app, 2);
    assert_eq!(marks(&app), [false, true]);
    let dive = app.world().resource::<Dive>().clone();
    let (k, day) = (dive.chart.unwrap() as usize, app.world().resource::<Clock>().day);
    assert!(dive.lies(k, day) && !Dive::default().lies(k, day), "it lies there only for who has the paper");
    app.world_mut().get_mut::<Body>(me).unwrap().at = deep::FINDS[k].at() + Vec3::new(0.0, 0.1, 0.6);
    app.world_mut().resource_mut::<Pressed>().down.push(Action::Crouch);
    run(&mut app, 3);
    press(&mut app, Action::Interact);
    run(&mut app, 2);
    assert_eq!(app.world().resource::<Heard>().paid, deep::FINDS[k].pays);
    assert_eq!(marks(&app), [false, false]);
}

#[test]
fn the_sounder_works_from_the_helm_and_puts_the_wreck_under_the_keel_on_the_map() {
    use crate::gear::Gear;
    let (mut app, me) = app();
    let (car, craft, _) = boats(&mut app).into_iter().find(|b| b.2.model == "heron_cruiser" && b.1.home.is_some()).unwrap();
    let echo = |app: &App| app.world().resource::<cleft::Sounds>().echo;
    let to = |app: &mut App, at: Vec2| {
        let mut craft = app.world_mut().get_mut::<Craft>(car).unwrap();
        (craft.boat.at.x, craft.boat.at.z) = (at.x, at.y);
        run(app, 2);
    };
    let deck = app.world().resource::<Yard>().0[craft.kind].model.deck_y;
    // Aboard, and from the deck to the helm.
    app.world_mut().get_mut::<Body>(me).unwrap().at = craft.boat.place(Vec3::new(0.3, deck, -3.4));
    run(&mut app, 2);
    press(&mut app, Action::EnterCar);
    run(&mut app, 30 * 8);
    assert_eq!(app.world().get::<Vehicle>(car).unwrap().seats[0], Some(me));
    let ship = &deep::WRECKS[crate::cleft::FREIGHTER];
    to(&mut app, ship.at + Vec2::X * 40.0);
    assert!(echo(&app).is_none(), "none on board");
    app.world_mut().resource_mut::<Dive>().gets(Gear::Sounder);
    to(&mut app, ship.at + Vec2::X * 40.0);
    assert!((echo(&app).unwrap().far.unwrap().0 - 40.0).abs() < 1.0, "{:?}", echo(&app));
    assert!(!app.world().resource::<Blips>().0.contains_key("water.wreck.6"));
    to(&mut app, ship.at + Vec2::X * 5.0);
    assert!(echo(&app).unwrap().deep > 30.0 && app.world().resource::<Dive>().knows(6));
    assert!(app.world().resource::<Blips>().0.contains_key("water.wreck.6"));
}

#[test]
fn a_drifting_boat_is_not_cleared_away_from_under_a_friend() {
    let (mut app, me) = app();
    // A boat that has left its berth and is going nowhere: nothing but somebody near it keeps it.
    let (car, mut craft, _) = boats(&mut app)
        .into_iter()
        .find(|(_, c, v)| c.home.is_some() && c.course.is_none() && v.seats.iter().all(Option::is_none))
        .unwrap();
    craft.boat.at.x += 40.0;
    craft.home = None;
    craft.yours = false;
    let at = craft.boat.at;
    app.world_mut().entity_mut(car).insert(craft);
    app.world_mut().get_mut::<Body>(me).unwrap().at = at + Vec3::X * 1000.0;
    app.insert_resource(Turf { me: at + Vec3::X * 1000.0, others: vec![(at + Vec3::Z * 20.0, 0.0)] });
    run(&mut app, 90);
    assert!(app.world().get_entity(car).is_ok(), "the boat went with a friend beside it");
    app.world_mut().remove_resource::<Turf>();
    run(&mut app, 60);
    assert!(app.world().get_entity(car).is_err());
}
