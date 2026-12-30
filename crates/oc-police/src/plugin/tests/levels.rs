//! Police cars on a hill, in the made-up town of `tests/data/hill-town/graph.json`: the hill lane `hill:0` runs east
//! from x = -587 at 1 m to x = -413 at 15 m, 8 %.

use super::*;
use crate::{
    drive,
    roads::{Roads, tests::hill_and_bridge},
};
use bevy::ecs::system::RunSystemOnce;
use std::f32::consts::FRAC_PI_2;

/// The height of the hill lane at `x`: 8 %, from 0 m at x = -600.
fn hill_height(x: f32) -> f32 {
    (x + 600.0) * 0.08
}

#[test]
fn a_patrol_car_climbs_the_hill_on_its_road_and_catches_up_with_a_car_ahead() {
    let mut g = Game::new(vec![]);
    g.app.world_mut().resource_mut::<Police>().roads = Roads::parse(&hill_and_bridge()).unwrap();
    let make = move |mut commands: Commands, mut out: Out, mut police: ResMut<Police>, clock: Res<Clock>| {
        make_unit(&mut commands, &mut out, &mut police, Vec2::new(-587.0, -100.0), FRAC_PI_2, Duty::Patrol, 0, false, None, clock.seconds)
    };
    // The player is the car ahead, stopped on the hill 137 m ahead of the patrol: near enough for the crew to know it.
    let ahead = -450.0;
    g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = Vec3::new(ahead, hill_height(ahead), -100.0);
    let car = g.app.world_mut().run_system_once(make).unwrap();
    // Spawns the car body; the patrol's own thinking stays out from here, and the test drives it.
    g.run(0.2);
    let dt = 0.05;
    g.app.world_mut().resource_mut::<Clock>().dt = dt;
    let mut caught = None;
    for step in 1..=800 {
        g.app.world_mut().get_mut::<Unit>(car).unwrap().order = drive::Order { speed: 11.2, curve: 0.0 };
        g.app.world_mut().run_system_once(crate::plugin::units::roll).unwrap();
        let body = *g.app.world().get::<Body>(car).unwrap();
        // On the road the whole way up: at the height of the hill lane, never on the road beside it or the deck above.
        assert!((body.at.y - hill_height(body.at.x)).abs() < 0.05, "step {step}: {body:?}");
        if (body.at.x - ahead).abs() < 5.0 {
            caught = Some(step as f32 * dt);
            break;
        }
    }
    let seconds = caught.expect("the patrol car never caught the car ahead on the hill");
    assert!(seconds < 30.0, "caught up only after {seconds} s");
}
