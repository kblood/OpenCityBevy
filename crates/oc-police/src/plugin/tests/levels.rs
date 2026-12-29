//! Police cars on a hill and under a bridge, in the made-up town of the roads tests: the hill lane runs east from
//! x = -100 at 0 m to x = 100 at 16 m, and the road and the bridge deck run beside it.

use super::*;
use crate::{
    drive,
    roads::{Roads, tests::hill_and_bridge},
};
use bevy::ecs::system::RunSystemOnce;
use std::f32::consts::FRAC_PI_2;

/// The height of the hill lane at `x`: 8%, from 0 m at x = -100.
fn hill_height(x: f32) -> f32 {
    (x + 100.0) * 0.08
}

#[test]
fn a_patrol_car_climbs_the_hill_on_its_road_and_catches_up_with_a_car_ahead() {
    let mut g = Game::new(vec![]);
    g.app.world_mut().resource_mut::<Police>().roads = Roads::parse(&hill_and_bridge()).unwrap();
    let make = move |mut commands: Commands, mut out: Out, mut police: ResMut<Police>, clock: Res<Clock>| {
        make_unit(&mut commands, &mut out, &mut police, Vec2::new(-100.0, 0.0), FRAC_PI_2, Duty::Patrol, 0, false, None, clock.seconds)
    };
    let car = g.app.world_mut().run_system_once(make).unwrap();
    // Spawns the car body; the patrol's own thinking stays out from here, and the test drives it.
    g.run(0.2);
    let dt = 0.05;
    g.app.world_mut().resource_mut::<Clock>().dt = dt;
    let (mut caught, mut top_speed) = (None, 0.0_f32);
    for step in 1..=800 {
        g.app.world_mut().get_mut::<Unit>(car).unwrap().order = drive::Order { speed: 11.2, curve: 0.0 };
        g.app.world_mut().run_system_once(crate::plugin::units::roll).unwrap();
        let body = *g.app.world().get::<Body>(car).unwrap();
        // On the road the whole way: at the height of the hill lane, never on the deck above or the road below.
        assert!((body.at.y - hill_height(body.at.x)).abs() < 0.05 || body.at.x > 100.0, "step {step}: {body:?}");
        // The car ahead drives at 9 m/s up the hill from x = -60, and stops at the end of the lane.
        let ahead_x = (-60.0 + 9.0 * dt * step as f32).min(100.0);
        if caught.is_none() && (ahead_x - body.at.x).abs() < 5.0 && step > 1 {
            caught = Some(step as f32 * dt);
        }
        if body.at.x > -10.0 && body.at.x < 10.0 {
            top_speed = top_speed.max(g.app.world().get::<Unit>(car).unwrap().speed);
        }
        if caught.is_some() && body.at.x > 0.0 {
            break;
        }
    }
    let seconds = caught.expect("the patrol car never caught the car ahead on the hill");
    assert!(seconds < 30.0, "caught up only after {seconds} s");
    assert!(top_speed > 6.0, "the patrol car is still at {top_speed} m/s in the middle of the hill");
}
