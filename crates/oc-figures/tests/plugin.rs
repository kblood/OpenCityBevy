//! The plugin on a small made-up street: no window, no renderer.
#![cfg(feature = "game")]

use bevy::prelude::*;
use oc_city::{
    collide::{Kind, Obb, World as Solids},
    export::City,
};
use oc_contract::*;
use oc_figures::{
    looks::{HatShape, Kind as Dress, Legs, Looks, Top},
    plugin::{Drawn, FiguresPlugin},
    wants::{Afloat, CarAim, Carries, Colours, Diver, Dragged, FieldDress, FigureMesh, Lies, Loose, Muzzle, Perch, Rides, Wields},
};
use std::{path::PathBuf, sync::Arc};

fn game() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins).init_resource::<Assets<Mesh>>();
    app.add_message::<Hurt>().add_message::<Fired>().add_message::<Attack>();
    let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
    let ground = Obb::new(Vec3::NEG_Y, Vec3::new(400.0, 2.0, 400.0), 0.0, 0.0, Kind::Solid);
    app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(vec![ground])), folder: PathBuf::new() })
        .insert_resource(Clock { dt: 1.0 / 60.0, ..default() })
        .insert_resource(View { eye: Vec3::new(0.0, 2.0, -6.0), forward: Vec3::Z })
        .add_plugins(FiguresPlugin);
    app
}

fn person(app: &mut App, role: Role, at: Vec3, act: Act) -> Entity {
    let body = Body { at, half: Vec3::new(0.3, 0.9, 0.3), ..default() };
    app.world_mut().spawn((Person { role, seed: 7 }, body, act)).id()
}

fn run(app: &mut App, frames: u32) {
    for _ in 0..frames {
        app.world_mut().resource_mut::<Clock>().seconds += 1.0 / 60.0;
        app.update();
    }
}

/// Triangles in the mesh of the crowd, or of the player.
fn triangles(app: &mut App, which: FigureMesh) -> usize {
    let mut on = app.world_mut().query::<(&FigureMesh, &Mesh3d)>();
    let mesh = on.iter(app.world()).find(|(w, _)| **w == which).unwrap().1.0.clone();
    app.world().resource::<Assets<Mesh>>().get(&mesh).unwrap().indices().unwrap().len() / 3
}

#[test]
fn people_in_sight_are_drawn_and_the_player_apart() {
    let mut app = game();
    run(&mut app, 2);
    assert_eq!(triangles(&mut app, FigureMesh::Crowd), 1, "nobody: one empty triangle");

    let player = person(&mut app, Role::Player, Vec3::ZERO, Act::Move);
    app.world_mut().entity_mut(player).insert(Player);
    let near = person(&mut app, Role::Officer, Vec3::new(1.0, 0.0, 4.0), Act::Move);
    person(&mut app, Role::Civilian, Vec3::new(0.0, 0.0, -60.0), Act::Move);
    run(&mut app, 3);
    let one = triangles(&mut app, FigureMesh::Crowd);
    assert!((250..=700).contains(&one), "one officer near, one civilian behind the camera: {one}");
    assert!(triangles(&mut app, FigureMesh::Player) >= 250);

    app.world_mut().get_mut::<Body>(near).unwrap().at.z = 70.0;
    run(&mut app, 8);
    let far = triangles(&mut app, FigureMesh::Crowd);
    assert!((30..=100).contains(&far), "the far shape: {far}");

    app.world_mut().get_mut::<Body>(near).unwrap().at.z = 4.0;
    app.world_mut().entity_mut(near).insert(oc_figures::wants::Inside);
    run(&mut app, 2);
    assert_eq!(triangles(&mut app, FigureMesh::Crowd), 1, "inside armour");

    app.world_mut().despawn(near);
    app.world_mut().spawn((Loose("pistol".into()), Transform::from_xyz(2.0, 0.0, 3.0)));
    run(&mut app, 1);
    assert!(triangles(&mut app, FigureMesh::Crowd) > 8, "a pistol on the ground");
}

#[test]
fn a_new_seed_is_a_new_outfit_on_the_same_figure() {
    let mut app = game();
    let who = person(&mut app, Role::Player, Vec3::ZERO, Act::Move);
    run(&mut app, 2);
    let before = *app.world().get::<Drawn>(who).unwrap().looks();
    run(&mut app, 2);
    assert!(before == *app.world().get::<Drawn>(who).unwrap().looks());
    app.world_mut().get_mut::<Person>(who).unwrap().seed = 8;
    run(&mut app, 2);
    assert!(before != *app.world().get::<Drawn>(who).unwrap().looks());
}

#[test]
fn the_shot_fall_and_get_up_and_guns_have_an_end() {
    let mut app = game();
    let who = person(&mut app, Role::Criminal, Vec3::ZERO, Act::Aim(0.0));
    app.world_mut().entity_mut(who).insert(Wields("pistol"));
    run(&mut app, 40);
    let muzzle = app.world().get::<Muzzle>(who).expect("a gun in hand has a muzzle").0;
    assert!(muzzle.z > 0.4 && (1.1..1.8).contains(&muzzle.y), "{muzzle}");

    let push = Vec3::new(0.0, 0.0, 6.0);
    app.world_mut().write_message(Hurt { who, by: None, amount: 100.0, how: Harm::Shot, at: Vec3::Y * 1.3, push });
    *app.world_mut().get_mut::<Act>(who).unwrap() = Act::Limp;
    run(&mut app, 2);
    assert!(app.world().get::<Muzzle>(who).is_none(), "the limp hold nothing");
    run(&mut app, 420);
    let lies = *app.world().get::<Lies>(who).expect("where the body is");
    assert!(lies.asleep && (0.0..0.4).contains(&lies.at.y), "{lies:?}");

    *app.world_mut().get_mut::<Act>(who).unwrap() = Act::Move;
    run(&mut app, 5);
    assert!(app.world().get::<Lies>(who).is_none(), "on the way up");
}

/// Far away a body is moved every third frame only. Which one must not hang on how many things were made before it: the medics go to `Lies`.
#[test]
fn the_far_fall_the_same_with_more_things_about() {
    let fall = |more: usize| {
        let mut app = game();
        for _ in 0..more {
            app.world_mut().spawn_empty();
        }
        let at = Vec3::Z * 50.0;
        let who = person(&mut app, Role::Criminal, at, Act::Move);
        run(&mut app, 10);
        let push = Vec3::new(2.0, 0.0, 6.0);
        app.world_mut().write_message(Hurt { who, by: None, amount: 100.0, how: Harm::Shot, at: at + Vec3::Y * 1.3, push });
        *app.world_mut().get_mut::<Act>(who).unwrap() = Act::Limp;
        let way = |app: &mut App| {
            run(app, 1);
            app.world().get::<Lies>(who).map(|l| l.at)
        };
        (0..90).map(|_| way(&mut app)).collect::<Vec<_>>()
    };
    let alone = fall(0);
    let (first, last) = (alone.iter().flatten().next().expect("it falls"), alone[89].unwrap());
    assert!(first.distance(last) > 0.3, "from {first} to {last}");
    for more in 1..3 {
        assert_eq!(alone, fall(more), "with {more} more");
    }
}

#[test]
fn guns_come_out_of_the_window_and_stay_out_of_the_water() {
    let mut app = game();
    let car = app.world_mut().spawn(Body { at: Vec3::Z * 2.0, half: Vec3::new(0.95, 0.7, 2.2), ..default() }).id();
    let hips = Vec3::new(0.36, 0.5, 2.0);
    let who = person(&mut app, Role::Criminal, hips, Act::Aim(0.0));
    let from = hips + Vec3::new(0.79, 0.55, 0.45);
    app.world_mut().entity_mut(who).insert((Wields("pistol"), Seated { car, seat: 0 }, CarAim { from, way: Vec3::X }));
    run(&mut app, 40);
    let muzzle = app.world().get::<Muzzle>(who).expect("a gun out of the window has a muzzle").0;
    assert!(muzzle.x > from.x, "{muzzle}");

    // Over to a boat, at the helm.
    let feet = [0.14f32, -0.14].map(|x| Vec3::new(x, 0.0, 2.0));
    let hands = [0.18f32, -0.18].map(|x| Vec3::new(x, 1.1, 2.4));
    let rides = Rides { pose: Perch::Stand, seat: Vec3::new(0.0, 0.93, 2.0), turn: Quat::IDENTITY, hands, feet, torso_lean: 0.0 };
    app.world_mut().entity_mut(who).remove::<CarAim>().insert((Act::Sit, rides));
    run(&mut app, 40);
    assert!(app.world().get::<Muzzle>(who).is_none(), "the gun is put away");

    app.world_mut().entity_mut(who).remove::<(Seated, Rides)>().insert((Act::Aim(0.0), Afloat { surface: 1.4, ..default() }));
    run(&mut app, 10);
    assert!(app.world().get::<Muzzle>(who).is_none(), "swimmers hold nothing");
}

#[test]
fn soldiers_and_gangs_bring_their_colours() {
    let mut app = game();
    let soldier = person(&mut app, Role::Officer, Vec3::ZERO, Act::Move);
    let guard = person(&mut app, Role::Criminal, Vec3::X, Act::Move);
    let dress = FieldDress {
        helmet: 0x6b7350,
        helmet_band: 0x3a3f2c,
        vest: 0x565e40,
        shirt: 0x9a9468,
        trousers: 0x8a855c,
        trim: 0xc9b98a,
        boots: 0x4a3b2a,
        soles: 0x1f1b16,
        pack: None,
        goggles: None,
    };
    let looks = |app: &App, who: Entity| *app.world().get::<Drawn>(who).unwrap().looks();
    run(&mut app, 2);
    assert_eq!(looks(&app, soldier).top, Top::Uniform);
    // They may come later than the person.
    app.world_mut().entity_mut(soldier).insert(dress);
    app.world_mut().entity_mut(guard).insert(Colours { top: 0xe8e8e2, legs: 0x2f4a38, hat: Some(0x4f8a57) });
    run(&mut app, 2);
    let (soldier, guard) = (looks(&app, soldier), looks(&app, guard));
    assert!(soldier.top == Top::Field && soldier.hat.is_some_and(|h| h.shape == HatShape::Field && h.colour == dress.helmet));
    assert!(guard.cloth == 0xe8e8e2 && guard.leg_cloth == 0x2f4a38 && guard.hat.is_some_and(|h| h.colour == 0x4f8a57));
}

#[test]
fn pastimes_show_until_the_act_wants_the_hands() {
    let mut app = game();
    let who = person(&mut app, Role::Civilian, Vec3::Z * 3.0, Act::Move);
    run(&mut app, 2);
    let bare = triangles(&mut app, FigureMesh::Crowd);
    let meal = |table: bool| (Pastime::Meal { table }, Act::Sit);
    for (pastime, act) in [
        (Pastime::Film { both: true }, Act::Move),
        (Pastime::Film { both: false }, Act::Talk),
        (Pastime::Umbrella { colour: 2 }, Act::Move),
        (Pastime::Guitar, Act::Move),
        meal(true),
        meal(false),
        (Pastime::Meal { table: false }, Act::Move),
    ] {
        app.world_mut().entity_mut(who).insert((pastime, act));
        run(&mut app, 2);
        let with = triangles(&mut app, FigureMesh::Crowd);
        assert!((bare + 12..bare + 130).contains(&with), "{pastime:?}: {with}, without {bare}");
        app.world_mut().entity_mut(who).insert(Act::Cower);
        run(&mut app, 2);
        assert_eq!(triangles(&mut app, FigureMesh::Crowd), bare, "{pastime:?}, but they cower");
    }

    // From afar only an umbrella is left of it.
    app.world_mut().get_mut::<Body>(who).unwrap().at.z = 70.0;
    app.world_mut().entity_mut(who).insert(Act::Move).remove::<Pastime>();
    run(&mut app, 8);
    let bare = triangles(&mut app, FigureMesh::Crowd);
    for (pastime, more) in [(Pastime::Guitar, 0), (Pastime::Umbrella { colour: 1 }, 14)] {
        app.world_mut().entity_mut(who).insert(pastime);
        run(&mut app, 8);
        assert_eq!(triangles(&mut app, FigureMesh::Crowd), bare + more, "{pastime:?} from afar");
    }
}

#[test]
fn who_comes_to_jog_is_dressed_for_it() {
    let mut app = game();
    let [jogger, late] = [0.0, 2.0].map(|x| person(&mut app, Role::Civilian, Vec3::X * x, Act::Move));
    let looks = |app: &App, who: Entity| *app.world().get::<Drawn>(who).unwrap().looks();
    app.world_mut().entity_mut(jogger).insert(Pastime::Jog);
    run(&mut app, 2);
    let before = looks(&app, late);
    assert!(looks(&app, jogger).legs == Legs::Shorts && looks(&app, jogger) != before);
    // Nobody changes clothes in the street.
    app.world_mut().entity_mut(jogger).remove::<Pastime>();
    app.world_mut().entity_mut(late).insert(Pastime::Jog);
    for who in [jogger, late] {
        app.world_mut().get_mut::<Person>(who).unwrap().set_changed();
    }
    run(&mut app, 2);
    assert!(looks(&app, jogger).legs == Legs::Shorts && looks(&app, late) == before);
}

#[test]
fn who_comes_in_the_cold_is_dressed_for_it() {
    let mut app = game();
    let looks = |app: &App, who: Entity| *app.world().get::<Drawn>(who).unwrap().looks();
    // Somebody in a skirt or in shorts.
    let seed = (0..40).find(|&s| Looks::new(Dress::Civilian, s).legs != Legs::Trousers).unwrap();
    let comes = |app: &mut App, role: Role, x: f32| {
        let who = person(app, role, Vec3::X * x, Act::Move);
        app.world_mut().get_mut::<Person>(who).unwrap().seed = seed;
        who
    };
    let early = comes(&mut app, Role::Civilian, 0.0);
    run(&mut app, 2);
    let summer = looks(&app, early);
    app.insert_resource(Weather { cold: 1.0, ..default() });
    let [late, player, story] = [(Role::Civilian, 1.0), (Role::Player, 2.0), (Role::Story, 3.0)].map(|(role, x)| comes(&mut app, role, x));
    app.world_mut().get_mut::<Person>(early).unwrap().set_changed();
    run(&mut app, 2);
    assert!(looks(&app, early) == summer, "nobody changes before the player's eyes");
    assert!(looks(&app, late) == summer.in_winter_clothes() && looks(&app, late).legs == Legs::Trousers);
    // The story's people are known by what they wear, and the player dresses as they like.
    let same = |app: &App| looks(app, story) == summer && looks(app, player) == Looks::new(Dress::Player, seed);
    assert!(same(&app));
    // Behind the player's back who was there already does, and back again when it has thawed.
    app.world_mut().resource_mut::<View>().forward = Vec3::NEG_Z;
    run(&mut app, 2);
    assert!(looks(&app, early) == summer.in_winter_clothes() && same(&app));
    app.insert_resource(Weather::default());
    app.world_mut().resource_mut::<View>().forward = Vec3::Z;
    run(&mut app, 2);
    assert!(looks(&app, early) == summer.in_winter_clothes() && looks(&app, late) == summer.in_winter_clothes());
    app.world_mut().resource_mut::<View>().forward = Vec3::NEG_Z;
    run(&mut app, 2);
    assert!(looks(&app, early) == summer && looks(&app, late) == summer && same(&app));
}

#[test]
fn passers_by_change_for_the_weather_where_nobody_sees_it() {
    let mut app = game();
    // Somebody in a skirt or in shorts, five times.
    let seed = (0..40).find(|&s| Looks::new(Dress::Civilian, s).legs != Legs::Trousers).unwrap();
    let mut comes = |role: Role, z: f32| {
        let who = person(&mut app, role, Vec3::Z * z, Act::Move);
        app.world_mut().get_mut::<Person>(who).unwrap().seed = seed;
        who
    };
    // The camera is at z -6 and looks along z: ahead and still to be seen, just behind it, farther behind it, and a few dots ahead.
    let [ahead, close, behind, far] = [50.0, -20.0, -40.0, 90.0].map(|z| comes(Role::Civilian, z));
    let story = comes(Role::Story, -41.0);
    let warm =
        |app: &App| [ahead, close, behind, far, story].map(|who| app.world().get::<Drawn>(who).unwrap().looks().legs == Legs::Trousers);
    run(&mut app, 2);
    assert_eq!(warm(&app), [false; 5]);
    app.insert_resource(Weather { cold: 1.0, ..default() });
    run(&mut app, 1);
    assert_eq!(warm(&app).iter().filter(|w| **w).count(), 1, "one a frame");
    run(&mut app, 5);
    assert_eq!(warm(&app), [false, true, true, true, false]);
    // Whoever is looked at keeps them on when it gets warm, until one looks away.
    app.world_mut().resource_mut::<View>().forward = Vec3::NEG_Z;
    app.insert_resource(Weather::default());
    run(&mut app, 5);
    assert_eq!(warm(&app), [false, true, true, false, false]);
    app.world_mut().resource_mut::<View>().forward = Vec3::Z;
    run(&mut app, 5);
    assert_eq!(warm(&app), [false; 5]);
}

#[test]
fn boxes_are_carried_and_the_limp_dragged() {
    let mut app = game();
    let player = person(&mut app, Role::Player, Vec3::ZERO, Act::Move);
    app.world_mut().entity_mut(player).insert(Player);
    let body = person(&mut app, Role::Criminal, Vec3::Z * 1.2, Act::Limp);
    run(&mut app, 240);
    let empty = triangles(&mut app, FigureMesh::Player);
    app.world_mut().entity_mut(player).insert(Carries::default());
    run(&mut app, 2);
    assert!(triangles(&mut app, FigureMesh::Player) >= empty + 12, "a box in the hands");
    app.world_mut().entity_mut(player).remove::<Carries>();
    app.world_mut().entity_mut(body).insert(Dragged { by: player });
    for _ in 0..300 {
        let mut on = app.world_mut().get_mut::<Body>(player).unwrap();
        on.velocity = Vec3::NEG_Z;
        on.at.z -= 1.0 / 60.0;
        run(&mut app, 1);
    }
    assert_eq!(triangles(&mut app, FigureMesh::Player), empty, "the box is gone");
    let lies = *app.world().get::<Lies>(body).unwrap();
    assert!(!lies.asleep && (-4.8..-3.2).contains(&lies.at.z), "five metres on: {lies:?}");
    app.world_mut().entity_mut(body).remove::<Dragged>();
    run(&mut app, 300);
    assert!(app.world().get::<Lies>(body).unwrap().asleep);
}

#[test]
fn a_diver_wears_the_tank_everywhere_but_in_cars() {
    let mut app = game();
    let who = person(&mut app, Role::Player, Vec3::ZERO, Act::Move);
    app.world_mut().entity_mut(who).insert(Player);
    run(&mut app, 3);
    let bare = triangles(&mut app, FigureMesh::Player);
    // A shadow on the ground comes and goes with less.
    let worn = |app: &mut App| {
        run(app, 3);
        (bare + 100..bare + 400).contains(&triangles(app, FigureMesh::Player))
    };
    assert!(!worn(&mut app));
    app.world_mut().entity_mut(who).insert(Diver { tank: true, ..Diver::default() });
    assert!(worn(&mut app));
    let car = app.world_mut().spawn(Body { half: Vec3::new(0.95, 0.7, 2.2), ..default() }).id();
    app.world_mut().entity_mut(who).insert(Seated { car, seat: 0 });
    assert!(!worn(&mut app), "no room in a car");
    app.world_mut().entity_mut(who).remove::<Seated>();
    *app.world_mut().get_mut::<Act>(who).unwrap() = Act::Limp;
    assert!(worn(&mut app), "it stays on whoever falls");
    app.world_mut().entity_mut(who).remove::<Diver>();
    assert!(!worn(&mut app));
}
