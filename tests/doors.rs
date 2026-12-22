//! A truck in the second row: the car parked beside it stands before the door towards the pavement, as in front of the bank.

use bevy::{prelude::*, time::TimeUpdateStrategy};
use oc_contract::*;
use opencity_bevy::{
    car::Model,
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

/// Beside the parked car, a few steps from the cab, the player gets in or reads why not; and what the prompt offers comes true.
#[test]
fn a_parked_car_before_the_door_does_not_shut_the_player_out() {
    let read = |id: &str| Model::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/cars/{id}.json"))).unwrap();
    let models = Arc::new(vec![read("tolvan_box"), read("mote_hatch")]);
    let cab = seat_place(&models[0], 0).z;
    let (mut told, mut wrong) = (Vec::new(), 0);
    // How far the parked car stands from the truck, and how far along it the player stands from the cab's door.
    for slot in [0.25, 0.6, 1.0] {
        for along in [-1.5, 0.0, 1.5] {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, CorePlugin))
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(16_666_667)))
                .insert_resource(Game::new(models.clone()))
                .insert_resource(Fleet { models: models.clone() })
                .insert_resource(Town { city: Arc::new(City::default()), solids: default(), folder: default() });
            app.update();
            let me = app.world().resource::<Game>().me;
            let truck = park(&mut app, "tolvan_box", Vec3::new(20.0, 0.0, 0.0));
            // To the right of a car that looks along +z is -x.
            let beside = 20.0 - models[0].half().x - slot - models[1].half().x;
            park(&mut app, "mote_hatch", Vec3::new(beside, 0.0, cab));
            run(&mut app, 0.1);
            let at = Vec3::new(beside - models[1].half().x - 0.45, 0.0, cab + along);
            app.world_mut().write_message(Teleport { who: me, at, yaw: std::f32::consts::FRAC_PI_2 });
            run(&mut app, 0.3);
            let prompt = app.world().resource::<Prompt>().text.clone();
            let offered = app.world().resource::<Game>().reach == Some(truck);
            app.world_mut().resource_mut::<Pressed>().just = vec![Action::EnterCar];
            run(&mut app, 10.0);
            let inside = app.world().get::<Seated>(me).is_some_and(|s| s.car == truck);
            wrong += usize::from(!inside);
            let end = app.world().get::<Body>(me).unwrap().at;
            told.push(format!("slot {slot}, {along} m along: '{prompt}', offered {offered}, inside {inside}, ends at {end:.1}"));
        }
    }
    assert_eq!(wrong, 0, "\n{}", told.join("\n"));
}
