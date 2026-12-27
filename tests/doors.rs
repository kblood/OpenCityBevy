//! A truck in the second row: the car parked beside it stands before the door towards the pavement, as in front of the bank.

use bevy::{prelude::*, time::TimeUpdateStrategy};
use oc_contract::*;
use opencity_bevy::{
    car::Model,
    collide::{Kind, Obb, World as Solids},
    core::{CORE, CorePlugin, Fleet},
    doors::seat_place,
    export::City,
    game::Game,
};
use std::{path::Path, sync::Arc, time::Duration};

fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        app.update();
        app.world_mut().resource_mut::<Pressed>().just.clear();
    }
}
fn park(app: &mut App, model: &str, at: Vec3) -> Entity {
    let entity = app.world_mut().spawn_empty().id();
    let (owner, keeper, motion) = (CORE, Keeper::Nobody, Motion::Still);
    app.world_mut().write_message(MakeCar { entity, owner, model: model.into(), paint: 0xffffff, keeper, at, yaw: 0.0, motion });
    entity
}

/// The last thing the player was told in big or small letters.
#[derive(Resource, Default)]
struct Told(String);
fn hear(mut news: MessageReader<Notice>, mut told: ResMut<Told>) {
    if let Some(n) = news.read().last() {
        told.0.clone_from(&n.text);
    }
}

fn models() -> Arc<Vec<Model>> {
    let read = |id: &str| Model::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/cars/{id}.json"))).unwrap();
    Arc::new(vec![read("tolvan_box"), read("mote_hatch")])
}
fn street(models: &Arc<Vec<Model>>, solids: Solids) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, CorePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(16_666_667)))
        .insert_resource(Game::new(models.clone()))
        .insert_resource(Fleet { models: models.clone() })
        .insert_resource(Town { city: Arc::new(City::default()), solids: Arc::new(solids), folder: default() })
        .init_resource::<Told>()
        .add_systems(Last, hear);
    app.update();
    app
}
fn tap(app: &mut App, seconds: f32) {
    app.world_mut().resource_mut::<Pressed>().just = vec![Action::EnterCar];
    run(app, seconds);
}

/// Behind the parked car, before and behind it, and squeezed in between: whatever the prompt names, the player gets into, or reads why
/// not; and close to the truck it is the truck that is offered.
#[test]
fn what_the_prompt_offers_beside_a_parked_car_comes_true() {
    let models = models();
    let (cab, wide, small) = (seat_place(&models[0], 0).z, models[0].half(), models[1].half());
    let (mut all, mut wrong, mut trucks) = (Vec::new(), 0, 0);
    // How far the parked car stands from the truck.
    for slot in [0.25, 0.6, 1.0] {
        let side = 20.0 - wide.x;
        let beside = side - slot - small.x;
        let outside = [-1.5, 0.0, 1.5].map(|z| (beside - small.x - 0.45, cab + z));
        // At the truck's side, so far from the parked car's tail, and before its nose.
        let tail = [0.5, 1.2, 2.0].map(|z| (side - 0.5, cab - small.y - z));
        let nose = [0.5, 1.2].map(|z| (side - 0.5, cab + small.y + z));
        for (x, z) in outside.into_iter().chain(tail).chain(nose) {
            let mut app = street(&models, default());
            let me = app.world().resource::<Game>().me;
            let truck = park(&mut app, "tolvan_box", Vec3::new(20.0, 0.0, 0.0));
            // To the right of a car that looks along +z is -x.
            park(&mut app, "mote_hatch", Vec3::new(beside, 0.0, cab));
            run(&mut app, 0.1);
            app.world_mut().write_message(Teleport { who: me, at: Vec3::new(x, 0.0, z), yaw: std::f32::consts::FRAC_PI_2 });
            run(&mut app, 0.3);
            let from = app.world().get::<Body>(me).unwrap().at;
            let prompt = app.world().resource::<Prompt>().text.clone();
            let offered = app.world().resource::<Game>().reach;
            trucks += usize::from(offered == Some(truck));
            tap(&mut app, 7.0);
            let inside = app.world().get::<Seated>(me).map(|s| s.car);
            let told = &app.world().resource::<Told>().0;
            let right = inside == offered || !told.is_empty();
            wrong += usize::from(!right);
            let end = app.world().get::<Body>(me).unwrap().at;
            all.push(format!(
                "{} slot {slot}, at {:.1} {:.1}: '{prompt}', truck {}, inside {}, told '{told}', ends at {end:.1}",
                if right { "ok   " } else { "WRONG" },
                from.x - side,
                from.z - cab,
                offered == Some(truck),
                inside.is_some(),
            ));
        }
    }
    assert!(wrong == 0 && trucks > 3, "{wrong} wrong, {trucks} times the truck\n{}", all.join("\n"));
}

/// A car in a gap just as wide as itself, seen from behind.
#[test]
fn a_car_nobody_gets_into_is_not_offered() {
    let models = models();
    let wall = |x: f32| Obb::new(Vec3::new(x, 2.0, 0.0), Vec3::new(0.3, 4.0, 9.0), 0.0, 0.0, Kind::Solid);
    let mut app = street(&models, Solids::from_boxes(vec![wall(18.7), wall(21.3)]));
    let me = app.world().resource::<Game>().me;
    park(&mut app, "mote_hatch", Vec3::new(20.0, 0.0, 0.0));
    run(&mut app, 0.1);
    app.world_mut().write_message(Teleport { who: me, at: Vec3::new(20.0, 0.0, -models[1].half().y - 0.6), yaw: 0.0 });
    run(&mut app, 0.3);
    let prompt = app.world().resource::<Prompt>().text.clone();
    assert!(prompt.starts_with("NO ROOM TO GET INTO"), "'{prompt}'");
    assert_eq!(app.world().resource::<Game>().reach, None);
    tap(&mut app, 0.1);
    assert_eq!(app.world().resource::<Told>().0, "NO ROOM TO GET IN");
    run(&mut app, 2.0);
    assert!(app.world().get::<Seated>(me).is_none());
}

/// The driver's door is blocked: somebody else goes round the truck to the other one, and through no car.
#[test]
fn others_take_the_other_door_too() {
    let models = models();
    let (cab, wide, small) = (seat_place(&models[0], 0).z, models[0].half(), models[1].half());
    let mut app = street(&models, default());
    let truck = park(&mut app, "tolvan_box", Vec3::new(20.0, 0.0, 0.0));
    let parked = Vec3::new(20.0 + wide.x + 0.25 + small.x, 0.0, cab);
    park(&mut app, "mote_hatch", parked);
    let who = app.world_mut().spawn_empty().id();
    let at = Vec3::new(20.0 + wide.x + 0.6, 0.0, 0.0);
    app.world_mut().write_message(MakePerson { entity: who, owner: "people", role: Role::Civilian, seed: 3, at, yaw: 0.0 });
    run(&mut app, 0.2);
    app.world_mut().write_message(GetIn { who, car: truck, seat: 0, force: false });
    for _ in 0..80 {
        run(&mut app, 0.101);
        if app.world().get::<Seated>(who).is_some() {
            break;
        }
        if *app.world().get::<Act>(who).unwrap() == Act::GetIn {
            // From the door to the seat.
            continue;
        }
        let at = app.world().get::<Body>(who).unwrap().at;
        for (middle, half) in [(Vec3::new(20.0, 0.0, 0.0), wide), (parked, small)] {
            let off = (at - middle).abs();
            assert!(off.x > half.x || off.z > half.y, "through a car at {at}");
        }
    }
    assert_eq!(app.world().get::<Seated>(who).map(|s| s.car), Some(truck));
}

/// Out by a door as one gets in; with both blocked only on a second press, and then over an end.
#[test]
fn getting_out_with_both_doors_blocked_takes_a_second_press() {
    let models = models();
    let (cab, wide, small) = (seat_place(&models[0], 0).z, models[0].half(), models[1].half());
    let mut app = street(&models, default());
    let me = app.world().resource::<Game>().me;
    let truck = park(&mut app, "tolvan_box", Vec3::new(20.0, 0.0, 0.0));
    run(&mut app, 0.1);
    app.world_mut().write_message(Teleport { who: me, at: Vec3::new(20.0 + wide.x + 0.6, 0.0, cab), yaw: 0.0 });
    run(&mut app, 0.3);
    tap(&mut app, 4.0);
    assert_eq!(app.world().get::<Seated>(me).map(|s| s.car), Some(truck));
    for side in [1.0, -1.0] {
        park(&mut app, "mote_hatch", Vec3::new(20.0 + side * (wide.x + 0.25 + small.x), 0.0, cab));
    }
    run(&mut app, 0.2);
    tap(&mut app, 1.0);
    let told = app.world().resource::<Told>().0.clone();
    assert!(app.world().get::<Seated>(me).is_some() && told.starts_with("NO ROOM AT THE DOORS"), "'{told}'");
    tap(&mut app, 0.1);
    assert!(app.world().get::<Seated>(me).is_none(), "out of the seat at once");
    // And a moment later on their feet.
    run(&mut app, 0.8);
    let at = app.world().get::<Body>(me).unwrap().at;
    assert!(at.z.abs() > wide.y, "{at}");
}

/// What a car's lots are drawn with does not hang on what else is in the world.
#[test]
fn cars_get_the_same_numbers_with_more_things_about() {
    let models = models();
    let numbers = |others: usize| {
        let mut app = street(&models, default());
        (0..others).for_each(|_| {
            app.world_mut().spawn_empty();
        });
        let cars = [10.0, 20.0, 30.0].map(|x| park(&mut app, "mote_hatch", Vec3::new(x, 0.0, 0.0)));
        run(&mut app, 0.1);
        cars.map(|car| (app.world().get::<Vehicle>(car).unwrap().own, car.index_u32()))
    };
    let (few, more) = (numbers(0), numbers(7));
    assert_eq!(few.map(|n| n.0), [1, 2, 3]);
    assert_eq!(few.map(|n| n.0), more.map(|n| n.0));
    assert_ne!(few.map(|n| n.1), more.map(|n| n.1), "their entities are others");
}
