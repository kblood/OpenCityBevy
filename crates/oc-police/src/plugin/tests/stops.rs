//! Traffic stops, in the same made-up city: the street along z = -100 has one lane east at z = -98 and one west at z = -102.

use super::*;
use crate::{
    stops::{CHANCE, Fault, fine},
    wants::{BrokeRule, NoStops, StopLine, StopLines},
};
use bevy::ecs::system::RunSystemOnce;
use oc_contract::{Goal, Wallet};
use std::f32::consts::FRAC_PI_2;

/// The player drives east at `x`, and a patrol is somewhere with its crew aboard.
fn street(x: f32, patrol: Vec2, yaw: f32) -> (Game, Entity, Entity) {
    let mut g = Game::new(vec![]);
    g.app.insert_resource(Wallet { cash: 500, ..default() }).init_resource::<Goal>();
    let car = g.make_car(Vec3::new(x, 0.0, -98.0), FRAC_PI_2, 1);
    g.send(GetIn { who: g.me, car, seat: 0, force: true });
    let make = move |mut commands: Commands, mut out: Out, mut police: ResMut<Police>, clock: Res<Clock>| {
        make_unit(&mut commands, &mut out, &mut police, patrol, yaw, Duty::Patrol, 2, false, None, clock.seconds)
    };
    let unit = g.app.world_mut().run_system_once(make).unwrap();
    g.run(0.8);
    assert_eq!(aboard(&mut g, unit), 2, "the crew is in");
    (g, car, unit)
}
fn aboard(g: &mut Game, unit: Entity) -> usize {
    let world = g.app.world_mut();
    world.query_filtered::<&Seated, With<Cop>>().iter(world).filter(|s| s.car == unit).count()
}
fn drive(g: &mut Game, car: Entity, speed: f32) {
    g.app.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::X * speed;
}
fn duty(g: &Game, unit: Entity) -> Duty {
    g.app.world().get::<Unit>(unit).unwrap().duty
}
fn siren(g: &Game, unit: Entity) -> bool {
    g.app.world().get::<Vehicle>(unit).unwrap().siren
}
/// Everything that is said and paid in so many seconds, or until `done`.
fn listen(g: &mut Game, seconds: f32, done: impl Fn(&str, i64) -> bool) -> (String, i64) {
    let (mut said, mut paid) = (String::new(), 0);
    for _ in 0..(seconds / 0.05) as u32 {
        g.run(0.051);
        let world = g.app.world_mut();
        for s in world.resource_mut::<Messages<Say>>().drain() {
            said = said + &s.text + "\n";
        }
        paid += world.resource_mut::<Messages<Pay>>().drain().map(|p| p.amount).sum::<i64>();
        if done(&said, paid) {
            break;
        }
    }
    (said, paid)
}

#[test]
fn a_driver_who_stops_pays_a_fine_and_the_officers_drive_on() {
    let (mut g, car, unit) = street(0.0, Vec2::new(-25.0, -98.0), FRAC_PI_2);
    // Not the first time: no mercy.
    g.police().stops.done = 1;
    drive(&mut g, car, 8.0);
    g.send(BrokeRule { car, fault: Fault::Speeding });
    let (said, _) = listen(&mut g, 1.0, |_, _| false);
    assert!(said.contains("Pull over"), "{said}");
    assert!(duty(&g, unit) == Duty::Stop && siren(&g, unit), "with its lamp on");
    drive(&mut g, car, 0.0);
    let (said, paid) = listen(&mut g, 44.0, |_, paid| paid != 0);
    assert_eq!(paid, -fine(Fault::Speeding), "{said}");
    assert!(said.contains("how fast") && said.contains("Drive carefully"), "{said}");
    assert!(!siren(&g, unit) && g.stars() == 0);
    // Back into the car, and on. The next fault is one too many so soon.
    g.send(BrokeRule { car, fault: Fault::Speeding });
    for _ in 0..40 {
        g.run(0.5);
        if aboard(&mut g, unit) == 2 {
            break;
        }
    }
    assert_eq!((aboard(&mut g, unit), duty(&g, unit), g.stars(), g.attacks), (2, Duty::Patrol, 0, 0));
}

#[test]
fn a_patrol_waits_at_a_red_light() {
    let (mut g, _, unit) = street(60.0, Vec2::new(-80.0, -98.0), FRAC_PI_2);
    let light = |g: &mut Game, green| {
        g.app.insert_resource(StopLines(vec![StopLine { at: Vec2::new(-40.0, -98.0), way: Vec2::X, green }]));
    };
    let at = |g: &Game| g.app.world().get::<Body>(unit).unwrap().at.x;
    light(&mut g, false);
    g.run(14.0);
    // Its nose is right before the line, and stays there.
    let stood = at(&g);
    assert!((-45.0..-42.3).contains(&stood), "at {stood}");
    g.run(6.0);
    assert!((at(&g) - stood).abs() < 0.1, "from {stood} to {}", at(&g));
    light(&mut g, true);
    g.run(5.0);
    assert!(at(&g) > -30.0, "at {}", at(&g));
}

/// It stood for half a minute right behind an ambulance whose crew was away, as in a queue, and held up the others.
#[test]
fn a_patrol_goes_round_what_was_left_in_its_lane_when_nobody_comes_and_waits_in_a_queue() {
    for (driven, second) in [(false, false), (false, true), (true, false)] {
        let (mut g, _, unit) = street(60.0, Vec2::new(-80.0, -98.0), FRAC_PI_2);
        let me = g.me;
        let mut stands = |x: f32, z: f32, velocity: Vec3, driver: Option<Entity>| {
            let yaw = if velocity.x < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 };
            let body = Body { at: Vec3::new(x, 0.0, z), yaw, velocity, half: Vec3::new(1.1, 1.3, 3.15) };
            let vehicle = Vehicle { keeper: Keeper::Civilian, shape: 1.0, seats: [driver, None, None, None], ..Vehicle::default() };
            let motion = if driver.is_some() { Motion::Guided } else { Motion::Still };
            g.app.world_mut().spawn((body, vehicle, motion, Pedals::default(), Owner("rescue"))).id()
        };
        let mut there = vec![stands(-30.0, -98.0, Vec3::ZERO, driven.then_some(me))];
        if second {
            there.push(stands(-20.0, -98.0, Vec3::ZERO, None));
        }
        let comes = stands(0.0, -102.0, Vec3::X * -8.0, Some(me));
        let plan = |g: &Game, who| {
            let body = g.app.world().get::<Body>(who).unwrap();
            Plan { at: flat(body.at), yaw: body.yaw, half: Vec2::new(body.half.x, body.half.z) }
        };
        g.run(11.0);
        let car = plan(&g, unit);
        let gap = -30.0 - 3.15 - car.at.x - car.half.y;
        assert!(if driven { gap < 4.0 } else { (6.0..10.0).contains(&gap) }, "{driven} {second}: {gap} m behind it");
        g.app.world_mut().despawn(comes);
        for _ in 0..80 {
            g.run(0.1);
            let car = plan(&g, unit);
            assert!(there.iter().all(|c| !crate::turn::overlap(&car, &plan(&g, *c))), "{second}: {car:?}");
        }
        let car = plan(&g, unit);
        if driven {
            assert!(car.at.x < -34.0, "{car:?}");
        } else {
            assert!(car.at.x > 0.0 && (car.at.y + 98.0).abs() < 1.0, "{second}: {car:?}");
        }
    }
}

#[test]
fn a_patrol_speaks_through_the_loudspeaker_of_its_own_car() {
    let (mut g, car, unit) = street(0.0, Vec2::new(-25.0, -98.0), FRAC_PI_2);
    drive(&mut g, car, 8.0);
    g.send(BrokeRule { car, fault: Fault::Speeding });
    let mut uttered = vec![];
    for _ in 0..20 {
        g.run(0.051);
        uttered.extend(g.app.world_mut().resource_mut::<Messages<Utter>>().drain().map(|u| (u.who, u.what)));
    }
    assert_eq!(uttered, [(unit, Cue::Stop)]);
}

#[test]
fn whoever_drives_on_after_a_clear_chance_gets_one_star() {
    let (mut g, car, unit) = street(-60.0, Vec2::new(-84.0, -98.0), FRAC_PI_2);
    drive(&mut g, car, 6.0);
    g.send(BrokeRule { car, fault: Fault::RedLight });
    let (said, _) = listen(&mut g, CHANCE - 2.0, |_, _| false);
    assert!(said.contains("last time") && g.stars() == 0, "still a chance: {said}");
    let (_, paid) = listen(&mut g, 4.0, |_, _| false);
    assert_eq!((g.stars(), paid, duty(&g, unit)), (1, 0, Duty::Respond));
}

#[test]
fn nobody_is_stopped_at_work_on_a_mission_too_soon_or_where_no_patrol_sees_it() {
    // What is so, and whether the patrol stops the player then.
    type Set = fn(&mut Game);
    let cases: [(&str, Set, bool); 5] = [
        ("an ordinary day", |_| {}, true),
        ("a mission", |g| g.app.world_mut().resource_mut::<Goal>().text = "Get to the harbour".into(), false),
        ("spared", |g| g.app.world_mut().resource_mut::<NoStops>().0 = true, false),
        ("too soon", |g| g.police().stops.next = f64::INFINITY, false),
        ("hunted", |g| g.send(SetStars { stars: 1 }), false),
    ];
    for (what, set, stops) in cases {
        let (mut g, car, unit) = street(0.0, Vec2::new(-25.0, -98.0), FRAC_PI_2);
        set(&mut g);
        g.run(0.15);
        g.send(BrokeRule { car, fault: Fault::WrongWay });
        g.run(0.2);
        assert_eq!(duty(&g, unit) == Duty::Stop, stops, "{what}");
        if stops {
            // A mission that begins meanwhile has the right of way.
            g.app.world_mut().resource_mut::<Goal>().text = "Get to the harbour".into();
            g.run(0.1);
            assert_eq!(duty(&g, unit), Duty::Patrol);
        }
    }
    // It drives away from the player, who is behind it.
    let (mut g, car, unit) = street(0.0, Vec2::new(-25.0, -102.0), -FRAC_PI_2);
    g.send(BrokeRule { car, fault: Fault::WrongWay });
    g.run(0.2);
    assert_eq!(duty(&g, unit), Duty::Patrol);
}
