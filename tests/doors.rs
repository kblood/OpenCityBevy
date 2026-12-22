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

/// The last thing the player was told in big or small letters.
#[derive(Resource, Default)]
struct Told(String);
fn hear(mut news: MessageReader<Notice>, mut told: ResMut<Told>) {
    if let Some(n) = news.read().last() {
        told.0.clone_from(&n.text);
    }
}

/// Behind the parked car, before and behind it, and squeezed in between: whatever the prompt names, the player gets into, or reads why
/// not; and close to the truck it is the truck that is offered.
#[test]
fn what_the_prompt_offers_beside_a_parked_car_comes_true() {
    let read = |id: &str| Model::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/cars/{id}.json"))).unwrap();
    let models = Arc::new(vec![read("tolvan_box"), read("mote_hatch")]);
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
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, CorePlugin))
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(16_666_667)))
                .insert_resource(Game::new(models.clone()))
                .insert_resource(Fleet { models: models.clone() })
                .insert_resource(Town { city: Arc::new(City::default()), solids: default(), folder: default() })
                .init_resource::<Told>()
                .add_systems(Last, hear);
            app.update();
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
            app.world_mut().resource_mut::<Pressed>().just = vec![Action::EnterCar];
            run(&mut app, 7.0);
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
