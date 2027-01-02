//! The plugin with a stand-in for core: a street with one lamp, a few cars and people.

use super::*;
use crate::{damage::Stage, wants::Debris};
use oc_city::{collide::World as Solids, export};
use std::sync::Arc;

#[derive(Resource, Default)]
struct Heard {
    hurt: Vec<Hurt>,
    out: Vec<GetOut>,
    solids: Vec<ChangeSolids>,
    shoves: Vec<Shove>,
    crimes: Vec<Crime>,
    hurries: usize,
}

fn listen(
    mut heard: ResMut<Heard>,
    mut hurt: MessageReader<Hurt>,
    mut out: MessageReader<GetOut>,
    mut solids: MessageReader<ChangeSolids>,
    mut shoves: MessageReader<Shove>,
    mut crimes: MessageReader<Crime>,
    mut hurries: MessageReader<Hurry>,
) {
    heard.hurt.extend(hurt.read());
    heard.out.extend(out.read());
    heard.solids.extend(solids.read().cloned());
    heard.shoves.extend(shoves.read());
    heard.crimes.extend(crimes.read());
    heard.hurries += hurries.read().count();
}

/// Core's part: owners change, people leave their seats, brakes work.
fn core(
    mut clock: ResMut<Clock>,
    mut release: MessageReader<Release>,
    mut out: MessageReader<GetOut>,
    mut owners: Query<&mut Owner>,
    mut cars: Query<(&mut Vehicle, &mut Body, &Pedals)>,
    mut commands: Commands,
) {
    clock.dt = 0.05;
    clock.seconds += 0.05;
    for r in release.read() {
        if let Ok(mut o) = owners.get_mut(r.entity) {
            o.0 = r.to;
        }
    }
    let left: Vec<Entity> = out.read().map(|g| g.who).collect();
    for (mut car, mut body, pedals) in &mut cars {
        for seat in &mut car.seats {
            if seat.is_some_and(|who| left.contains(&who)) {
                commands.entity(seat.take().unwrap()).remove::<Seated>();
            }
        }
        if pedals.drive < 0.0 || pedals.handbrake {
            body.velocity *= 0.8;
        }
        let step = body.velocity * 0.05;
        body.at += step;
    }
}

fn game() -> (App, Entity) {
    let bounds = export::Bounds { min_x: -50.0, min_z: -50.0, max_x: 50.0, max_z: 50.0 };
    let tile = export::Tile {
        houses: Vec::new(),
        known: Vec::new(),
        key: "0".into(),
        bounds,
        roads: vec![],
        slabs: vec![],
        flats: vec![],
        boxes: vec![],
        trees: vec![],
        facades: vec![],
        sites: 0,
        props: vec![],
        lamps: vec![export::Lamp { x: 0.0, z: 30.0, bulb: [1.0, 5.2, 30.0] }],
        signal_poles: vec![],
    };
    let city = export::City { tiles: vec![tile], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
    let solids = Solids::from_city(&city);
    let mut app = App::new();
    app.add_plugins(MinimalPlugins);
    app.add_message::<Release>().add_message::<GetOut>().add_message::<Hurt>().add_message::<PlaySound>().add_message::<Effect>();
    app.add_message::<Crash>().add_message::<Alarm>().add_message::<Crime>();
    app.configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain());
    app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(solids), folder: Default::default() });
    app.init_resource::<Clock>().init_resource::<Heard>().init_resource::<Held>();
    app.insert_resource(View { eye: Vec3::new(0.0, 2.0, -4.0), forward: Vec3::Z });
    app.add_plugins(VehiclesPlugin);
    app.add_systems(Update, (core.in_set(Phase::Move), listen.in_set(Phase::Show)));
    let player = person(&mut app, Role::Player, Vec3::ZERO);
    app.world_mut().entity_mut(player).insert(Player);
    app.update();
    (app, player)
}

fn person(app: &mut App, role: Role, at: Vec3) -> Entity {
    app.world_mut().spawn((Person { role, seed: 1 }, Body { at, ..default() }, Act::Move, Owner("people"))).id()
}

fn car(app: &mut App, owner: &'static str, at: Vec3, velocity: Vec3, driver: Option<Entity>) -> Entity {
    let model = "mote_hatch".to_string();
    let vehicle = Vehicle { model, shape: 1.0, seats: [driver, None, None, None], ..default() };
    let id = app.world_mut().spawn((Body { at, velocity, ..default() }, vehicle, Motion::Free, Pedals::default(), Owner(owner))).id();
    if let Some(who) = driver {
        app.world_mut().entity_mut(who).insert(Seated { car: id, seat: 0 });
    }
    id
}

fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds / 0.05) as usize {
        app.update();
    }
}

#[test]
fn a_shot_car_burns_its_driver_leaves_and_the_blast_reaches_others() {
    let (mut app, player) = game();
    let driver = person(&mut app, Role::Civilian, Vec3::new(0.0, 0.0, 20.0));
    let burning = car(&mut app, "traffic", Vec3::new(0.0, 0.0, 20.0), Vec3::ZERO, Some(driver));
    let next = car(&mut app, "core", Vec3::new(3.0, 0.0, 20.0), Vec3::ZERO, None);
    let watcher = person(&mut app, Role::Civilian, Vec3::new(-4.0, 0.0, 20.0));
    app.update();
    // The first shot opens the tank, the second lights the fuel.
    let hit = HitCar { car: burning, by: Some(player), amount: 40.0, at: Vec3::new(0.0, 0.7, 18.03), way: Vec3::Z };
    app.world_mut().write_message(hit);
    app.update();
    assert!(!app.world().get::<Vehicle>(burning).unwrap().on_fire);
    app.world_mut().write_message(hit);
    run(&mut app, 1.0);
    assert!(app.world().get::<Vehicle>(burning).unwrap().on_fire);
    assert_eq!(app.world().get::<Vehicle>(burning).unwrap().seats[0], None, "the driver got out");
    assert_eq!(app.world().get::<Owner>(driver).unwrap().0, "people");
    assert_eq!(app.world().resource::<Heard>().crimes.len(), 1);
    run(&mut app, 5.0);
    let world = app.world();
    assert!(world.get::<Damage>(burning).unwrap().stage == Stage::Wreck && world.get::<Vehicle>(burning).unwrap().shape == 0.0);
    assert!(world.get::<Damage>(next).unwrap().stage >= Stage::Fire, "it spreads to the car beside it");
    let heard = world.resource::<Heard>();
    assert!(heard.hurt.iter().any(|h| h.who == watcher && h.by == Some(player) && h.how == Harm::Blast && h.amount > 20.0));
    // The wreck stays while somebody is about, then goes unseen.
    run(&mut app, 70.0);
    assert!(app.world().get_entity(burning).is_ok());
    app.world_mut().get_mut::<Body>(player).unwrap().at = Vec3::new(0.0, 0.0, -300.0);
    app.world_mut().resource_mut::<View>().eye = Vec3::new(0.0, 2.0, -304.0);
    run(&mut app, 4.0);
    assert!(app.world().get_entity(burning).is_err());
}

/// It was tidied away right before the tow truck that came for it, because the player looked elsewhere.
#[test]
fn a_wreck_stays_as_long_as_somebody_comes_for_it_and_no_longer() {
    let (mut app, player) = game();
    let wrecks = [0.0, -30.0].map(|x| (x, car(&mut app, "core", Vec3::new(x, 0.0, 20.0), Vec3::ZERO, None)));
    app.update();
    for (x, car) in wrecks {
        for _ in 0..2 {
            app.world_mut().write_message(HitCar { car, by: Some(player), amount: 40.0, at: Vec3::new(x, 0.7, 18.03), way: Vec3::Z });
            app.update();
        }
    }
    run(&mut app, 6.0);
    let [(_, fetched), (_, other)] = wrecks;
    assert!([fetched, other].iter().all(|c| app.world().get::<Damage>(*c).unwrap().stage == Stage::Wreck));
    app.world_mut().get_mut::<Body>(player).unwrap().at = Vec3::new(0.0, 0.0, -300.0);
    app.world_mut().resource_mut::<View>().eye = Vec3::new(0.0, 2.0, -304.0);
    for _ in 0..1400 {
        app.world_mut().write_message(Fetched { car: fetched });
        app.update();
    }
    let there = |app: &App, car: Entity| app.world().get_entity(car).is_ok();
    assert!(there(&app, fetched) && !there(&app, other));
    // Nobody comes any more.
    run(&mut app, 2.5);
    assert!(there(&app, fetched));
    run(&mut app, 1.5);
    assert!(!there(&app, fetched));
}

#[test]
fn a_car_takes_the_lamp_down_and_a_repair_makes_it_whole() {
    let (mut app, player) = game();
    let id = car(&mut app, "core", Vec3::new(0.0, 0.0, 20.0), Vec3::new(0.0, 0.0, 14.0), Some(player));
    run(&mut app, 1.0);
    let heard = app.world().resource::<Heard>();
    assert!(matches!(heard.solids[..], [ChangeSolids::Hide { at, .. }] if at == Vec2::new(0.0, 30.0)), "{:?}", heard.solids);
    assert!(heard.shoves.iter().any(|s| s.who == id && s.change.z < -1.0));
    assert_eq!(app.world_mut().query::<&Debris>().iter(app.world()).count(), 1);
    app.world_mut().write_message(Crash { car: id, other: None, speed: 15.0, at: Vec3::new(0.3, 0.6, 60.0) });
    app.world_mut().get_mut::<Body>(id).unwrap().at = Vec3::new(0.0, 0.0, 57.9);
    app.update();
    let car = app.world().get::<Vehicle>(id).unwrap();
    assert!(car.shape < 0.8 && app.world().get::<Handling>(id).unwrap().power < 1.0, "{}", car.shape);
    app.world_mut().get_mut::<Vehicle>(id).unwrap().shape = 1.0;
    app.update();
    let damage = app.world().get::<Damage>(id).unwrap();
    assert!(damage.dents.is_empty() && damage.version > 0 && app.world().get::<Vehicle>(id).unwrap().shape == 1.0);
}

#[test]
fn a_crash_uses_both_model_points_even_after_the_cars_have_moved() {
    let (mut app, _) = game();
    let a = car(&mut app, "core", Vec3::Z * 5.0, Vec3::ZERO, None);
    let b = car(&mut app, "core", Vec3::Z * 10.0, Vec3::ZERO, None);
    app.update();
    let world = app.world_mut();
    let id = world.write_message(Crash { car: b, other: Some(a), speed: 14.0, at: Vec3::ZERO }).unwrap();
    let f = facts::of("mote_hatch");
    let pair = f.z.map(|z| Vec3::new(0.3, 0.6, z));
    world.resource_mut::<CrashSites>().0.insert(id, pair);
    app.update();
    for (entity, point) in [(b, pair[0]), (a, pair[1])] {
        let hit = app.world().get::<Damage>(entity).unwrap().dents[0];
        assert_eq!(hit.at, point);
        assert_eq!(hit.way, -point.z.signum() * Vec3::Z);
    }
}

#[test]
fn a_scaled_turned_truck_takes_a_side_blow_at_the_correct_axle() {
    let f = facts::of("tolvan_box");
    let scale = Vec3::new(1.2, 0.9, 0.8);
    let body = Body { at: Vec3::new(45.0, 3.0, -31.0), yaw: 1.24, half: f.half() * scale, ..default() };
    for hub in f.wheels {
        let p = Vec3::new(hub.x.signum() * f.half().x, 0.6, hub.z);
        let at = body.at + Quat::from_rotation_y(body.yaw) * ((p - Vec3::Z * f.middle()) * scale);
        let (hit, way) = crate::dent::face(f, wear::on_model(f, &body, at));
        assert!(hit.distance(p) < 0.001 && way.x == -hub.x.signum(), "{hit:?} vs {p:?}");
    }
}

#[test]
fn a_breakable_lamp_marks_the_approaching_bumper_and_the_correct_corner() {
    for sign in [-1.0, 1.0] {
        let (mut app, _) = game();
        let f = facts::of("tolvan_box");
        let at = Vec3::new(-0.7, 0.0, 30.0 - sign * (f.half().z + 0.78));
        let id = car(&mut app, "core", at, Vec3::Z * (sign * 14.0), None);
        app.world_mut().get_mut::<Vehicle>(id).unwrap().model = f.id.into();
        app.update();
        let hit = app.world().get::<Damage>(id).unwrap().dents[0];
        assert_eq!(hit.way, -sign * Vec3::Z);
        assert!((hit.at.x - 0.7).abs() < 0.001 && hit.at.z == f.z[usize::from(sign > 0.0)], "{hit:?}");
    }
}

#[test]
fn a_car_above_a_lamp_passes_without_hitting_it() {
    let (mut app, player) = game();
    let id = car(&mut app, "core", Vec3::new(0.0, 8.0, 20.0), Vec3::Z * 14.0, Some(player));
    run(&mut app, 1.0);
    let heard = app.world().resource::<Heard>();
    assert!(heard.solids.is_empty(), "{:?}", heard.solids);
    assert!(heard.shoves.iter().all(|s| s.who != id));
}

#[derive(Resource, Default)]
struct Gone(Vec<Entity>);

/// Entity numbers are used again in the order in which they came free. Taken away in a random order, the loose parts would give
/// the next people other numbers in every run.
#[test]
fn loose_parts_go_in_the_order_in_which_they_came() {
    let (mut app, player) = game();
    let note = |mut gone: RemovedComponents<Debris>, mut all: ResMut<Gone>| all.0.extend(gone.read());
    app.init_resource::<Gone>().add_systems(Last, note);
    for i in 0..8 {
        let at = Vec3::new(i as f32 * 0.9 - 3.1, 0.0, 20.0);
        app.world_mut().write_message(AddBreakable { kind: crate::smash::Kind::Bin, at, yaw: 0.0 });
    }
    run(&mut app, 0.2);
    app.world_mut().write_message(Blast { at: Vec3::new(0.0, 0.5, 18.0), by: Some(player), size: 1.0 });
    run(&mut app, 10.0);
    let parts: Vec<Entity> = app.world_mut().query_filtered::<Entity, With<Debris>>().iter(app.world()).collect();
    assert_eq!(parts.len(), 8);
    app.world_mut().get_mut::<Body>(player).unwrap().at = Vec3::new(0.0, 0.0, -300.0);
    app.world_mut().resource_mut::<View>().eye = Vec3::new(0.0, 2.0, -304.0);
    run(&mut app, 4.0);
    assert_eq!(app.world().resource::<Gone>().0, parts);
}

#[test]
fn traffic_pushes_a_fallen_lamp_out_of_its_way() {
    let (mut app, player) = game();
    let id = car(&mut app, "core", Vec3::new(0.0, 0.0, 20.0), Vec3::new(0.0, 0.0, 14.0), Some(player));
    run(&mut app, 1.0);
    app.world_mut().get_mut::<Body>(id).unwrap().velocity = Vec3::ZERO;
    app.world_mut().get_mut::<Body>(id).unwrap().at = Vec3::new(20.0, 0.0, 20.0);
    run(&mut app, 12.0);
    let lies = match app.world().resource::<Heard>().solids.last() {
        Some(ChangeSolids::Put { solid, .. }) => solid.centre,
        other => panic!("{other:?}"),
    };
    let driver = person(&mut app, Role::Civilian, Vec3::ZERO);
    let at = Vec3::new(lies.x, 0.0, lies.z - 10.0);
    let next = car(&mut app, "traffic", at, Vec3::new(0.0, 0.0, 8.0), Some(driver));
    app.world_mut().get_mut::<Motion>(next).unwrap().set_if_neq(Motion::Guided);
    let shoves = app.world().resource::<Heard>().shoves.len();
    run(&mut app, 1.5);
    let heard = app.world().resource::<Heard>();
    assert!(matches!(heard.solids.last(), Some(ChangeSolids::Remove { .. })), "{:?}", heard.solids);
    assert_eq!(heard.shoves.len(), shoves, "it stays on its lane");
}

#[test]
fn a_gun_stops_traffic_one_way_or_the_other() {
    let (mut app, _) = game();
    *app.world_mut().resource_mut::<Held>() = Held { weapon: "pistol".into(), aiming: true, ..default() };
    let mut drivers = vec![];
    // One after the other, straight in the line of fire; each with a temper of its own.
    for seed in 0..12 {
        let who = person(&mut app, Role::Civilian, Vec3::ZERO);
        app.world_mut().get_mut::<Person>(who).unwrap().seed = seed;
        let id = car(&mut app, "traffic", Vec3::new(0.0, 0.0, 15.0), Vec3::new(0.0, 0.0, 6.0), Some(who));
        app.world_mut().get_mut::<Motion>(id).unwrap().set_if_neq(Motion::Guided);
        run(&mut app, 4.0);
        drivers.push((who, app.world().get::<Seated>(who).is_none(), *app.world().get::<Act>(who).unwrap()));
        app.world_mut().despawn(id);
    }
    let ran = drivers.iter().filter(|d| d.1).count();
    let hands = drivers.iter().filter(|d| d.2 == Act::HandsUp).count();
    let floored = app.world().resource::<Heard>().hurries;
    assert!(ran > 0 && hands > 0 && floored > 0 && ran + hands + floored >= 12, "{ran} {hands} {floored}");
}

/// A standing queue beside the lamp, all facing +z, with `gap` metres between the bumpers.
fn queue(app: &mut App, models: impl Iterator<Item = &'static str>, mut gap: impl FnMut() -> f32) -> Vec<Entity> {
    let mut end = 20.0;
    let mut place = |model: &str| {
        let z = facts::of(model).z;
        let at = Vec3::new(11.0, 0.0, end - z[0]);
        end = at.z + z[1] + gap();
        let id = car(app, "traffic", at, Vec3::ZERO, None);
        app.world_mut().get_mut::<Vehicle>(id).unwrap().model = model.into();
        id
    };
    let cars = models.map(&mut place).collect();
    app.update();
    cars
}

/// Runs on while thrown cars bump into their neighbours, and tells when each became a wreck.
fn burn_out(app: &mut App, cars: &[Entity], seconds: f32) -> Vec<Option<f32>> {
    let mut when = vec![None; cars.len()];
    for frame in 0..(seconds / 0.05) as usize {
        app.update();
        for s in std::mem::take(&mut app.world_mut().resource_mut::<Heard>().shoves) {
            let Some(i) = cars.iter().position(|c| *c == s.who) else { continue };
            let next = if s.change.z > 0.0 { i + 1 } else { i.wrapping_sub(1) };
            let Some(other) = cars.get(next).filter(|_| s.change.z.abs() > 0.5) else { continue };
            let middle = |id: Entity| app.world().get::<Body>(id).unwrap().at;
            let at = ((middle(s.who) + middle(*other)) / 2.0).with_y(0.6);
            app.world_mut().write_message(Crash { car: s.who, other: Some(*other), speed: s.change.z.abs(), at });
        }
        for (id, when) in cars.iter().zip(&mut when) {
            if when.is_none() && app.world().get::<Damage>(*id).unwrap().stage == Stage::Wreck {
                *when = Some(frame as f32 * 0.05);
            }
        }
    }
    when
}

#[test]
fn a_burning_car_in_a_queue_takes_two_more_at_most() {
    const MODELS: [&str; 5] = ["mote_hatch", "linden_saloon", "vireo_coupe", "halden_suv", "city_taxi"];
    let mut counts = vec![];
    for seed in 0..12u32 {
        let (mut app, player) = game();
        let mut n = seed * 100;
        let mut dice = || {
            n += 1;
            crate::chance(n, 7)
        };
        let models: Vec<_> = (0..10).map(|_| MODELS[(dice() * 5.0) as usize]).collect();
        // Every third queue stands bumper to bumper, the others as traffic does.
        let cars = queue(&mut app, models.iter().copied(), || if seed % 3 == 0 { 0.05 } else { 1.7 + 0.9 * dice() });
        let first = [0, 4, 9, 6][seed as usize % 4];
        let (facts, body) = (facts::of(models[first]), *app.world().get::<Body>(cars[first]).unwrap());
        let hit = HitCar { car: cars[first], by: Some(player), amount: 28.0, at: body.at + facts.tank.with_z(facts.z[0]), way: Vec3::Z };
        for _ in 0..12 {
            app.world_mut().write_message(hit);
            app.update();
        }
        let when = burn_out(&mut app, &cars, 60.0);
        let mut wrecks: Vec<f32> = when.iter().flatten().copied().collect();
        wrecks.sort_by(f32::total_cmp);
        assert!(when[first].is_some() && wrecks.len() <= 3, "{seed}: {when:?}");
        assert!(wrecks.windows(2).all(|w| w[1] - wrecks[0] > 10.0), "time to get away: {when:?}");
        counts.push(wrecks.len());
        for (i, id) in cars.iter().enumerate() {
            let d = app.world().get::<Damage>(*id).unwrap();
            if i.abs_diff(first) == 1 {
                assert!(d.shape() < 0.8 && !d.dents.is_empty() && d.glass.contains(&true), "{seed}: {d:?}");
            }
            assert!(when[i].is_some() || !d.on_fire() && !d.dead(), "{seed}: {d:?}");
        }
    }
    assert!(counts.contains(&3) && counts.iter().sum::<usize>() < 3 * counts.len(), "{counts:?}");
}

#[test]
fn a_shell_lights_all_it_reaches_and_their_chain_ends_too() {
    let (mut app, player) = game();
    let cars = queue(&mut app, ["mote_hatch"; 10].into_iter(), || 0.05);
    let at = app.world().get::<Body>(cars[4]).unwrap().at + Vec3::new(2.0, 0.6, 2.1);
    app.world_mut().write_message(Blast { at, by: Some(player), size: 1.5 });
    app.update();
    let burning = |app: &App| cars.iter().filter(|c| app.world().get::<Damage>(**c).unwrap().on_fire()).count();
    assert_eq!(burning(&app), 4, "more than a chain could light");
    let when = burn_out(&mut app, &cars, 60.0);
    assert_eq!(when.iter().flatten().filter(|t| **t < 5.5).count(), 4, "{when:?}");
    assert!(when.iter().flatten().count() <= 6, "{when:?}");
}

#[test]
fn a_lamp_post_keeps_off_only_a_part_of_a_blast() {
    let (mut app, player) = game();
    // As far on either side; the street's lamp stands before the first.
    let [behind, open] = [31.0, 23.0].map(|z| person(&mut app, Role::Civilian, Vec3::new(0.0, 0.0, z)));
    app.update();
    app.world_mut().write_message(Blast { at: Vec3::new(0.0, 0.0, 27.0), by: Some(player), size: 1.0 });
    run(&mut app, 0.1);
    let heard = app.world().resource::<Heard>();
    let [behind, open] = [behind, open].map(|who| heard.hurt.iter().filter(|h| h.who == who).map(|h| h.amount).sum::<f32>());
    assert!(open > 20.0 && (behind / open - 2.0 / 3.0).abs() < 0.01, "{behind} behind it, {open} in the open");
}

#[test]
fn cars_blown_up_are_a_crime_of_whoever_did_it() {
    let blow = |by_player: bool, his: bool, off: f32| {
        let (mut app, player) = game();
        let other = person(&mut app, Role::Criminal, Vec3::new(-30.0, 0.0, -30.0));
        for x in [11.0, 14.0] {
            let id = car(&mut app, "traffic", Vec3::new(x, 0.0, 20.0), Vec3::ZERO, None);
            if his {
                app.world_mut().get_mut::<Vehicle>(id).unwrap().keeper = Keeper::Player;
            }
        }
        app.update();
        let by = Some(if by_player { player } else { other });
        app.world_mut().write_message(Blast { at: Vec3::new(12.5, 0.3, 20.0 + off), by, size: 0.6 });
        // Longer than the cars burn: their own blasts are no new crimes.
        run(&mut app, 20.0);
        app.world().resource::<Heard>().crimes.iter().map(|c| (c.kind, c.by == player)).collect::<Vec<_>>()
    };
    assert_eq!(blow(true, false, 0.0), [(CrimeKind::Damage, true)]);
    assert!(blow(true, true, 0.0).is_empty(), "his own cars are his own business");
    assert!(blow(false, false, 0.0).is_empty());
    assert!(blow(true, false, 12.0).is_empty(), "too far off to harm them");
}
