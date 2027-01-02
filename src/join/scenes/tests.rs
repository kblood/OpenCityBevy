use super::*;
use bevy::{ecs::system::RunSystemOnce, time::TimeUpdateStrategy};
use oc_figures::figure::Cabin;
use oc_missions::mission::Mission;
use oc_scenes::scene::{Scene, read_all};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
}
fn scenes() -> Vec<Scene> {
    let (scenes, wrong) = read_all(&assets().join("scenes"));
    assert_eq!(wrong, Vec::<String>::new());
    scenes
}

#[test]
fn every_name_in_a_sequence_exists() {
    let mut wrong = vec![];
    let there = |folders: &[&str], id: &str| folders.iter().any(|f| assets().join(f).join(format!("{id}.json")).exists());
    for s in scenes() {
        for (who, part) in &s.cast {
            let known = match part.kind().unwrap() {
                Kind::You | Kind::Person(_) => true,
                Kind::Car(id) => there(&["cars", "vehicles", "army"], id),
                Kind::Boat(id) => oc_water::berths::BOATS.contains(&id),
                Kind::Plane(id) => IDS.contains(&id),
            };
            if !known {
                wrong.push(format!("{}: {who} is of no known kind", s.id));
            }
        }
        if s.music.as_ref().is_some_and(|m| !table::sound(m).is_some_and(|t| t.looped)) {
            wrong.push(format!("{}: no such music", s.id));
        }
        for name in s.shots.iter().flat_map(|s| &s.sounds).map(|n| n.parts().1) {
            // A lasting one has no end of its own.
            if table::sound(name).is_none_or(|t| t.looped) {
                wrong.push(format!("{}: no such sound as {name}", s.id));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn every_sequence_has_its_moment_and_its_length() {
    let scenes = scenes();
    let missions = Mission::read_all(&assets().join("missions")).unwrap();
    let mut used: HashSet<&str> = [INTRO].into();
    for (id, m) in &missions {
        for (moment, film) in &m.films {
            assert!(scenes.iter().any(|s| s.id == *film), "{id} asks for {film}, which is not there");
            let goal = moment.parse::<usize>().is_ok_and(|n| (1..=m.goals.len()).contains(&n));
            assert!(goal || moment == "start" || moment == "end" || moment.starts_with("end/"), "{id}: {moment} never comes");
            used.insert(film);
        }
    }
    for s in &scenes {
        assert!(used.contains(s.id.as_str()), "nobody plays {}", s.id);
        let seconds = s.seconds(false);
        let (least, most) = if s.id == INTRO { (60.0, 90.0) } else { (8.0, 45.0) };
        assert!((least..=most).contains(&seconds), "{} lasts {seconds} s", s.id);
        assert!(s.shots.iter().any(|shot| shot.short), "nothing is left of {} when it is short", s.id);
        assert!(s.seconds(true) <= seconds * 0.7 || seconds < 16.0, "{} is hardly shorter when it is short", s.id);
    }
    let intro = scenes.iter().find(|s| s.id == INTRO).expect("no intro");
    assert!(intro.cover && intro.shots.last().is_some_and(|s| s.camera.home.is_some() && s.short), "it ends in the game");
    assert!(intro.shots.iter().any(|s| s.card.as_ref().is_some_and(|c| c.title)), "it says the game's name");
}

#[test]
fn the_camera_ends_where_the_player_looks_from() {
    let mut own = Game::new(Default::default()).eye.clone();
    (own.place, own.yaw, own.pitch, own.fov) = (Vec3::new(5.0, 2.0, 1.0), 3.0, 0.2, 0.9);
    let mut picture = Picture { eye: Vec3::ZERO, look: Vec3::new(-1.0, 0.0, -1.0), lens: 0.5, ..default() };
    let (at, yaw, pitch, fov) = eye_of(&picture, &own);
    assert!(at == Vec3::ZERO && (yaw + 2.356).abs() < 1e-3 && pitch == 0.0 && fov == 0.5, "{yaw} {pitch}");
    picture.home = 0.5;
    // The short way round, over the north.
    assert!((eye_of(&picture, &own).1 + 2.82).abs() < 0.01, "{}", eye_of(&picture, &own).1);
    picture.home = 1.0;
    let (at, yaw, pitch, fov) = eye_of(&picture, &own);
    assert!(at.distance(own.place) < 1e-5 && turn(yaw, own.yaw).abs() < 1e-5);
    assert!((pitch - own.pitch).abs() < 1e-5 && (fov - own.fov).abs() < 1e-5);
}

#[test]
fn a_close_picture_is_sharp_at_whom_it_shows() {
    let with = |metres: f32, lens: f32, home: f32| {
        let picture = Picture { eye: Vec3::Y * 1.4, look: Vec3::new(0.0, 1.4, metres), lens: lens.to_radians(), home, ..default() };
        sharp(&picture, &[])
    };
    let near = with(2.5, 35.0, 0.0).unwrap();
    assert!(near.at == Some(2.5) && (0.022..=0.025).contains(&near.wide), "{near:?}");
    assert!(with(5.0, 35.0, 0.0).unwrap().wide < near.wide && with(2.5, 60.0, 0.0).unwrap().wide < near.wide);
    assert_eq!([with(30.0, 45.0, 0.0), with(2.5, 35.0, 1.0)], [None; 2], "neither a street nor what the player sees");
}

#[test]
fn clothes_change_what_the_file_names_and_no_more() {
    assert_eq!(dressed(7, &Made::default()), None);
    let own = Looks::new(Figure::Civilian, 7);
    let made = Made { coat: Some("#30303a".into()), hat: Some("#e07020".into()), ..default() };
    let looks = dressed(7, &made).unwrap();
    assert_eq!((looks.top, looks.cloth, looks.under, looks.skin), (Top::Coat, 0x30303a, own.under, own.skin));
    assert_eq!(looks.hat.map(|h| h.colour), Some(0xe07020));
}

#[test]
fn the_setting_counts_unless_a_script_plays() {
    let with = |films: usize, off: bool| version(&FilmsOff(off), &Settings { films, ..default() });
    assert_eq!([0, 1, 2].map(|f| with(f, false)), [Version::Full, Version::Short, Version::Off]);
    assert_eq!([0, 1, 2].map(|f| with(f, true)), [Version::Off; 3]);
}

/// The player as the sequences see them, in an app that has only that.
fn asks(body: Body, act: Act) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins).insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)));
    let mut game = Game::new(Arc::default());
    game.ready = true;
    app.insert_resource(game).init_resource::<AtTitle>().init_resource::<FilmKeys>().init_resource::<Pressed>().init_resource::<Menu>();
    app.init_resource::<FilmsOff>().init_resource::<Settings>().init_resource::<Levers>().add_systems(Update, levers);
    let me = app.world_mut().spawn((Player, body, act)).id();
    app.update();
    app.update();
    (app, me)
}

#[test]
fn it_waits_until_the_player_stands_but_not_for_ever() {
    let free = |app: &App| app.world().resource::<Levers>().free;
    let falls = Body { velocity: Vec3::new(0.0, -9.0, 0.0), ..default() };
    for (what, body, act) in [
        ("falls", falls, Act::Move),
        ("lies", Body::default(), Act::Limp),
        ("gets into a car", Body::default(), Act::GetIn),
        ("has their hands up", Body::default(), Act::HandsUp),
    ] {
        let (mut app, me) = asks(body, act);
        assert!(!free(&app), "a sequence begins while the player {what}");
        app.world_mut().entity_mut(me).insert((Body::default(), Act::Move));
        app.update();
        assert!(free(&app), "it does not begin after the player {what}");
        app.world_mut().entity_mut(me).insert((body, act));
        app.update();
        assert!(!free(&app));
        (0..65).for_each(|_| app.update());
        assert!(free(&app), "the player {what}, and it never begins");
    }
    // At a wheel or a stick, and in the water, one goes up and down all the time.
    let (mut app, me) = asks(falls, Act::Sit);
    app.world_mut().entity_mut(me).insert(Seated { car: Entity::PLACEHOLDER, seat: 0 });
    app.update();
    assert!(free(&app));
    // Dead, or with a menu open, there is none however long it takes.
    app.world_mut().entity_mut(me).insert(Dead { since: 0.0, by: None });
    (0..80).for_each(|_| app.update());
    assert!(!free(&app));
}

#[test]
fn what_hangs_in_the_air_is_left_out_and_is_there_again() {
    let mut app = App::new();
    let game = Game::new(Arc::default());
    let own = Own {
        eye: game.eye.clone(),
        view: View::default(),
        clock: Clock::default(),
        weather: Weather::default(),
        bodies: vec![],
        hidden: vec![],
    };
    app.insert_resource(game).init_resource::<View>().init_resource::<Clock>().init_resource::<Weather>();
    app.insert_resource(Lent(Some(own))).insert_resource(Filming { on: true, live: true });
    let world = app.world_mut();
    let heli = world.spawn((Body::default(), Visibility::Visible)).id();
    let part = world.spawn((Body::default(), Visibility::Inherited, ChildOf(heli))).id();
    let torch = world.spawn((Moves, Visibility::Inherited)).id();
    let unused = world.spawn((Moves, Visibility::Hidden)).id();
    let [farm, zoo] = [world.spawn((FarmMesh, Visibility::Visible)).id(), world.spawn((ZooMesh, Visibility::Visible)).id()];
    let house = world.spawn(Visibility::Visible).id();
    let cast = world.spawn((Body::default(), Cast, Visibility::Visible)).id();
    let gone = world.spawn((Body::default(), Visibility::Visible)).id();
    let all = [heli, part, torch, unused, farm, zoo, house, cast];
    let seen = |app: &App| all.map(|e| *app.world().get::<Visibility>(e).unwrap());
    let before = seen(&app);
    app.world_mut().run_system_once(leave_out).unwrap();
    assert_eq!(seen(&app), before, "in the last shot everybody is there");
    app.insert_resource(Filming { on: true, live: false });
    app.world_mut().run_system_once(leave_out).unwrap();
    use Visibility::*;
    assert_eq!(seen(&app), [Hidden, Inherited, Hidden, Hidden, Hidden, Hidden, Visible, Visible]);
    app.world_mut().despawn(gone);
    app.world_mut().run_system_once(give_back).unwrap();
    assert_eq!(seen(&app), before);
}

/// Every shot of every sequence, with the cars that are in them: what goes has somebody at the wheel, and what is parked has nobody of ours.
#[test]
fn no_car_of_a_sequence_drives_by_itself() {
    let models = ["city_bus", "halden_suv", "tolvan_box", "tow_truck", "army_truck", "army_scout", "army_tracked"];
    let models = models.map(|id| crate::car::Model::read(&crate::game::car_file(&assets(), id, "json")).unwrap());
    let fleet = Fleet { models: Arc::new(models.into()) };
    let world = oc_city::collide::World::default();
    let (mut wrong, mut buses) = (vec![], 0);
    for (number, scene) in scenes().iter().enumerate() {
        let film = oc_scenes::film::Film::settle_in(scene, false, &|_| Some(Vec3::ZERO), &world).unwrap().unwrap();
        let mut app = App::new();
        app.insert_resource(fleet.clone()).init_resource::<Troupe>().init_resource::<CastReady>();
        app.insert_resource(Pressed { focus: Focus::Paused, ..default() }).add_systems(Update, (gather, play).chain());
        let cast = film.scene.cast.values().cloned().collect();
        app.insert_resource(Showing { on: true, frozen: true, number: number as u32 + 1, cast, ..default() });
        for _ in 0..60 {
            app.update();
        }
        assert!(app.world().resource::<CastReady>().0, "{} never begins", scene.id);
        for (shot, cut) in film.cuts.iter().enumerate() {
            let mut showing = app.world_mut().resource_mut::<Showing>();
            (showing.shot, showing.dt, showing.picture) = (shot, 0.05, Some(default()));
            cut.poses(cut.shot.seconds / 2.0, &world, &mut showing.poses);
            let poses = showing.poses.clone();
            app.update();
            app.update();
            let world = app.world();
            let troupe = world.resource::<Troupe>();
            let ours = &troupe.all[troupe.cast..];
            for pose in &poses {
                let Who::Cast(part) = pose.who else { continue };
                let (Kind::Car(model), at) = (film.scene.cast[&film.cast[part]].kind().unwrap(), format!("{} {shot}", scene.id)) else {
                    continue;
                };
                let car = troupe.all[part];
                let driver = world.get::<Vehicle>(car).unwrap().seats[0];
                if !pose.goes {
                    if driver.is_some_and(|d| ours.contains(&d)) {
                        wrong.push(format!("{at}: somebody sits in the parked {model}"));
                    }
                } else if !CLOSED.contains(&model) {
                    buses += usize::from(model == "city_bus");
                    let sits = |d: Entity| {
                        let near = world.get::<Body>(d).unwrap().at.distance(world.get::<Body>(car).unwrap().at) < 7.0;
                        near && world.get::<Cabin>(d).is_some() && world.get::<Seated>(d).is_some_and(|s| (s.car, s.seat) == (car, 0))
                    };
                    if !driver.is_some_and(sits) {
                        wrong.push(format!("{at}: nobody drives the {model}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(buses >= 3, "the bus that Remy comes with, and the one of nineteen minutes: {buses}");
}

/// A named person a scene file dresses is in what the file says: the top, the legs, and a cap only when the file names one.
#[test]
fn a_scene_file_dresses_a_named_person_as_written() {
    let mut wrong = vec![];
    for s in scenes() {
        for (who, part) in &s.cast {
            let (Ok(Kind::Person(seed)), Part::Made(made)) = (part.kind(), part) else { continue };
            let Some(looks) = dressed(seed, made) else { continue };
            let want = |text: &Option<String>| text.as_deref().and_then(colour);
            let (top, coat, legs, hat) = (want(&made.top), want(&made.coat), want(&made.legs), want(&made.hat));
            if let Some(c) = coat.or(top) {
                if looks.cloth != c {
                    wrong.push(format!("{}: {who} has top {:#08x}, the file says {c:#08x}", s.id, looks.cloth));
                }
            }
            if let Some(c) = legs.filter(|c| looks.leg_cloth != *c) {
                wrong.push(format!("{}: {who} has legs {:#08x}, the file says {c:#08x}", s.id, looks.leg_cloth));
            }
            let clothed = [top, coat, legs, hat].iter().any(Option::is_some);
            match hat {
                Some(c) if looks.hat.map(|h| h.colour) != Some(c) => {
                    wrong.push(format!("{}: {who} has cap {:?}, the file says {c:#08x}", s.id, looks.hat.map(|h| h.colour)));
                }
                None if clothed && looks.hat.is_some() => {
                    wrong.push(format!("{}: {who} wears a cap the file does not name", s.id));
                }
                _ => {}
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
