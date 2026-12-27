//! Every way a case about somebody else than the player can end, from the first word on, in the same made-up city.

use super::*;
use crate::{
    course::{Answer, Deed, Outcome, Stage},
    roads::Path,
    wants::{Aid, Cases, HandsOff, HoldCar, Kneels, Medics, NeedsMedic, Rehearsal, WalkOn, Writes},
};
use bevy::ecs::system::RunSystemOnce;
use std::f32::consts::FRAC_PI_2;

/// A patrol drives east towards the player with its crew aboard, and this is how its next case goes.
fn patrol(answer: Answer, outcome: Outcome, check: Option<Deed>) -> (Game, Entity) {
    patrol_between(vec![], answer, outcome, check)
}
fn patrol_between(walls: Vec<Obb>, answer: Answer, outcome: Outcome, check: Option<Deed>) -> (Game, Entity) {
    let mut g = Game::new(walls);
    let make = move |mut commands: Commands, mut out: Out, mut police: ResMut<Police>, clock: Res<Clock>| {
        let at = Vec2::new(-24.0, -98.0);
        make_unit(&mut commands, &mut out, &mut police, at, FRAC_PI_2, Duty::Patrol, 2, false, None, clock.seconds)
    };
    let unit = g.app.world_mut().run_system_once(make).unwrap();
    g.app.insert_resource(Rehearsal { answer: Some(answer), outcome: Some(outcome), caught: Some(true), check });
    (g, unit)
}
/// Somebody did that near the player, and a witness has just told the police.
fn criminal(g: &mut Game, kind: CrimeKind) -> Entity {
    criminal_at(g, kind, 16.0)
}
fn criminal_at(g: &mut Game, kind: CrimeKind, x: f32) -> Entity {
    let who = Game::put(&mut g.app, Role::Criminal, Vec3::new(x, 0.0, -92.0), 0.0);
    let witness = Game::put(&mut g.app, Role::Civilian, Vec3::new(40.0, 0.0, -86.0), 0.0);
    g.run(0.1);
    let crime = g.crime(kind, who);
    g.send(Report { who: witness, crime, calls_in_seconds: 0.0 });
    who
}
fn now(g: &Game) -> f64 {
    g.app.world().resource::<Clock>().seconds
}
fn owner(g: &Game, who: Entity) -> &'static str {
    g.app.world().get::<Owner>(who).unwrap().0
}
fn contact(g: &Game) -> Entity {
    g.app.world().resource::<Cases>().0[0].by
}
fn dies(g: &mut Game, who: Entity) {
    let since = now(g);
    g.app.world_mut().entity_mut(who).insert(Dead { since, by: None });
}
/// The player goes far away and looks elsewhere.
fn turn_away(g: &mut Game) {
    let me = g.me;
    g.place(me, Vec3::new(0.0, 0.0, -400.0));
    g.app.insert_resource(View { eye: Vec3::new(0.0, 2.0, -400.0), forward: -Vec3::Z });
}

/// What was seen of a case.
#[derive(Debug, Default)]
struct Seen {
    stages: Vec<Stage>,
    said: String,
    /// Since the first word.
    seconds: f64,
    walk_on: usize,
    held: usize,
    knelt: bool,
    wrote: bool,
    /// Each officer: where they last were, which way they went, how far, and how often they turned round.
    ways: Vec<(Entity, Vec2, Vec2, f32, u32)>,
}
impl Seen {
    /// Watches until the case is in that stage, or over for `None`.
    fn until(&mut self, g: &mut Game, who: Entity, stage: Option<Stage>, most: f32) {
        let mut alone = 0.0;
        for _ in 0..(most / 0.05) as u32 {
            g.run(0.051);
            let now = now(g);
            let world = g.app.world_mut();
            for s in world.resource_mut::<Messages<Say>>().drain() {
                self.said = std::mem::take(&mut self.said) + &s.text + "\n";
            }
            self.walk_on += world.resource_mut::<Messages<WalkOn>>().drain().count();
            self.held += world.resource_mut::<Messages<HoldCar>>().drain().count();
            self.knelt |= world.get::<Kneels>(who).is_some();
            self.wrote |= world.query::<&Writes>().iter(world).count() > 0;
            let case = world.resource::<Cases>().0.iter().find(|c| c.who == who).copied();
            let mut cops = world.query_filtered::<(Entity, &Body), (With<Cop>, Without<Dead>, Without<Seated>)>();
            let cops: Vec<_> = cops.iter(world).map(|(e, b)| (e, flat(b.at))).collect();
            if let Some(case) = case {
                self.seconds += 0.05;
                if self.stages.last() != Some(&case.stage) {
                    self.stages.push(case.stage);
                }
                for (e, at) in &cops {
                    let Some(way) = self.ways.iter_mut().find(|w| w.0 == *e) else {
                        self.ways.push((*e, *at, Vec2::ZERO, 0.0, 0));
                        continue;
                    };
                    let step = *at - way.1;
                    if step.length() > 1.5 {
                        let to = step.normalize();
                        *way = (*e, *at, to, way.3 + step.length(), way.4 + u32::from(to.dot(way.2) < -0.5));
                    }
                }
            }
            // Nobody in handcuffs is left to themselves.
            if let (Some(act), Some(body), None) = (world.get::<Act>(who), world.get::<Body>(who), world.get::<Seated>(who)) {
                let beside = cops.iter().any(|c| c.1.distance(flat(body.at)) < 6.0);
                alone = if *act == Act::Cuffed && !beside { alone + 0.05 } else { 0.0 };
                assert!(alone < 3.0, "in handcuffs and alone: {self:?}");
            }
            if stage.is_some() && case.map(|c| c.stage) == stage || stage.is_none() && case.is_none() && !self.stages.is_empty() {
                return;
            }
            // An eye is kept on them until officers are there.
            g.police().cases.iter_mut().filter(|c| c.course.is_none()).for_each(|c| c.seen_at = now);
        }
        panic!("it never came to {stage:?}: {self:?}");
    }
    /// No officer walks far or runs back and forth.
    fn no_loop(&self) {
        for (_, _, _, far, turns) in &self.ways {
            assert!(*far < 90.0 && *turns <= 3, "{self:?}");
        }
        assert!(self.ways.len() <= 4, "{self:?}");
    }
}

#[test]
fn somebody_who_crossed_at_red_gets_a_word_or_a_slip_and_walks_on() {
    for outcome in [Outcome::Warning, Outcome::Fine, Outcome::LetGo] {
        let (mut g, unit) = patrol(Answer::Argues, outcome, Some(Deed::Small));
        let who = Game::put(&mut g.app, Role::Civilian, Vec3::new(14.0, 0.0, -92.0), 0.0);
        let mut seen = Seen::default();
        seen.until(&mut g, who, Some(Stage::Order), 40.0);
        g.app.world_mut().resource_mut::<Rehearsal>().check = None;
        seen.until(&mut g, who, None, 60.0);
        seen.no_loop();
        assert!(seen.stages.contains(&Stage::Argue) && seen.stages.contains(&Stage::Talk), "{seen:?}");
        assert_eq!(seen.stages.contains(&Stage::Write), outcome == Outcome::Fine, "{seen:?}");
        assert_eq!((seen.wrote, seen.walk_on, g.arrested), (outcome == Outcome::Fine, 1, 0), "{seen:?}");
        assert!(seen.said.contains("[To a passer-by] ") && seen.seconds < 60.0, "{seen:?}");
        g.run(0.2);
        assert_eq!((owner(&g, who), *g.app.world().get::<Act>(who).unwrap()), ("people", Act::Move));
        // And the officers back on their round.
        g.run(30.0);
        assert_eq!(g.app.world().get::<Unit>(unit).unwrap().duty, Duty::Patrol);
        assert!(g.police().cases.is_empty() && g.app.world().get::<Vehicle>(unit).unwrap().seats[0].is_some());
    }
}

#[test]
fn a_patrol_makes_its_checks_while_a_criminal_is_at_large_far_away() {
    let (mut g, _) = patrol(Answer::Complies, Outcome::Warning, Some(Deed::Small));
    let who = Game::put(&mut g.app, Role::Civilian, Vec3::new(14.0, 0.0, -92.0), 0.0);
    let at = Vec3::new(0.0, 0.0, -600.0);
    let robber = Game::put(&mut g.app, Role::Criminal, at, 0.0);
    g.run(0.1);
    let since = now(&g);
    g.police().cases.push(Case::new(robber, Deed::Robbery, false, at, since));
    Seen::default().until(&mut g, who, Some(Stage::Order), 40.0);
    assert_eq!(g.app.world().resource::<Cases>().0[0].deed, Deed::Small);
    assert!(g.police().cases.iter().any(|c| c.who == robber));
}

/// Somebody of the traffic at the wheel of a car that stands in the lane of the patrol: who, and their car.
fn driver(g: &mut Game, x: f32) -> (Entity, Entity) {
    let car = g.app.world_mut().spawn_empty().id();
    let (at, model) = (Vec3::new(x, 0.0, -98.0), "mote_hatch".into());
    g.send(MakeCar {
        entity: car,
        owner: "traffic",
        model,
        paint: 1,
        keeper: Keeper::Civilian,
        at,
        yaw: FRAC_PI_2,
        motion: Motion::Guided,
    });
    g.run(0.1);
    let who = Game::put(&mut g.app, Role::Civilian, at, 0.0);
    g.app.world_mut().entity_mut(who).insert(Owner("traffic"));
    g.send(GetIn { who, car, seat: 0, force: false });
    (who, car)
}

#[test]
fn a_patrol_stops_the_next_driver_ahead_and_nobody_behind_others() {
    let (mut g, _) = patrol(Answer::Complies, Outcome::Fine, None);
    let _further = driver(&mut g, 8.0);
    let (next, _) = driver(&mut g, -4.0);
    g.run(0.1);
    g.app.world_mut().resource_mut::<Rehearsal>().check = Some(Deed::Driving);
    for _ in 0..50 {
        g.run(0.1);
        if !g.police().cases.is_empty() {
            break;
        }
    }
    assert_eq!(g.police().cases.iter().map(|c| c.who).collect::<Vec<_>>(), [next]);
}

#[test]
fn a_driver_is_talked_to_at_the_window_and_drives_on() {
    let (mut g, _) = patrol(Answer::Complies, Outcome::Fine, Some(Deed::Driving));
    let (who, car) = driver(&mut g, 12.0);
    let mut seen = Seen::default();
    seen.until(&mut g, who, Some(Stage::Order), 40.0);
    g.app.world_mut().resource_mut::<Rehearsal>().check = None;
    seen.until(&mut g, who, None, 60.0);
    seen.no_loop();
    assert!(seen.wrote && seen.held > 5 && seen.said.contains("[To a driver] "), "{seen:?}");
    assert_eq!((g.app.world().get::<Seated>(who).map(|s| s.car), owner(&g, who), g.arrested), (Some(car), "traffic", 0), "{seen:?}");
    g.run(3.0);
    g.app.world_mut().resource_mut::<Messages<HoldCar>>().clear();
    g.run(3.0);
    assert_eq!(g.app.world().resource::<Messages<HoldCar>>().len(), 0, "the car is free again");
}

/// Four walls round (-30, -80), and a place within them.
fn cell() -> (Vec<Obb>, Vec3) {
    let wall = |x: f32, z: f32, w: f32, d: f32| Obb::new(Vec3::new(x, 2.0, z), Vec3::new(w, 4.0, d), 0.0, 0.0, Kind::Solid);
    let all = vec![wall(-30.0, -78.0, 4.4, 0.4), wall(-30.0, -82.0, 4.4, 0.4), wall(-28.0, -80.0, 0.4, 4.4), wall(-32.0, -80.0, 0.4, 4.4)];
    (all, Vec3::new(-30.0, 0.0, -80.0))
}

#[test]
fn an_officer_who_does_not_get_to_the_window_is_relieved_by_the_other_one() {
    let (mut g, _) = patrol(Answer::Complies, Outcome::Fine, Some(Deed::Driving));
    let (walls, inside) = cell();
    g.app.world_mut().resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(walls));
    let (who, _) = driver(&mut g, 12.0);
    let mut seen = Seen::default();
    seen.until(&mut g, who, Some(Stage::Approach), 40.0);
    let first = contact(&g);
    g.place(first, inside);
    seen.until(&mut g, who, Some(Stage::Talk), 25.0);
    assert!(contact(&g) != first && seen.stages.starts_with(&[Stage::Approach, Stage::Order]), "{seen:?}");
}

#[test]
fn a_driver_whom_no_officer_gets_to_is_left_in_peace() {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Fine, Some(Deed::Driving));
    let (walls, inside) = cell();
    g.app.world_mut().resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(walls));
    let (who, _) = driver(&mut g, 12.0);
    let mut seen = Seen::default();
    seen.until(&mut g, who, Some(Stage::Approach), 40.0);
    let crew = g.app.world().get::<Unit>(unit).unwrap().crew.clone();
    crew.iter().for_each(|cop| g.place(*cop, inside));
    seen.until(&mut g, who, None, 20.0);
    assert_eq!(seen.stages, [Stage::Approach]);
    // They get in again behind the same driver, and look for somebody else.
    let car = g.app.world().get::<Body>(unit).unwrap().at;
    crew.iter().zip([-1.9, 1.9]).for_each(|(cop, side)| g.place(*cop, car + Vec3::Z * side));
    for _ in 0..200 {
        g.run(0.1);
        assert!(g.police().cases.is_empty(), "the same driver again");
    }
    let (unit, vehicle) = (g.app.world().get::<Unit>(unit).unwrap(), g.app.world().get::<Vehicle>(unit).unwrap());
    assert!(unit.duty == Duty::Patrol && vehicle.seats[0].is_some() && vehicle.seats[1].is_some());
}

#[test]
fn a_robber_is_cuffed_led_to_the_car_and_taken_away() {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
    let who = criminal(&mut g, CrimeKind::Robbery);
    let mut seen = Seen::default();
    seen.until(&mut g, who, Some(Stage::Rides), 130.0);
    seen.no_loop();
    use Stage::*;
    assert_eq!(seen.stages, [Order, Yield, Cuffs, Led, Loads, Rides], "{seen:?}");
    assert!(seen.knelt && seen.seconds < 90.0 && seen.said.contains("[To a crook] "), "{seen:?}");
    assert_eq!((g.arrested, g.attacks, g.stars()), (1, 0, 0));
    let seat = *g.app.world().get::<Seated>(who).unwrap();
    assert!(seat.car == unit && seat.seat >= 2);
    // The crew gets in and drives off with them, and far from the player they are gone.
    let from = g.app.world().get::<Body>(unit).unwrap().at;
    let (mut far, mut seconds) = (0.0, 0);
    while let Some(body) = g.app.world().get::<Body>(unit) {
        far = body.at.distance(from);
        assert!(g.app.world().get::<Seated>(who).is_some_and(|s| s.car == unit) && seconds < 90, "{far} m after {seconds} s");
        g.run(1.0);
        seconds += 1;
    }
    assert!(far > 60.0, "{far} m");
    assert!(g.app.world().get_entity(who).is_err() && g.police().cases.is_empty());
}

#[test]
fn a_thief_who_runs_is_caught_once_or_lost() {
    for caught in [true, false] {
        let (mut g, _) = patrol(Answer::Runs, Outcome::Arrest, None);
        g.app.world_mut().resource_mut::<Rehearsal>().caught = Some(caught);
        let who = criminal(&mut g, CrimeKind::CarTheft);
        let mut seen = Seen::default();
        seen.until(&mut g, who, caught.then_some(Stage::Rides), 240.0);
        assert_eq!(seen.stages.iter().filter(|s| **s == Stage::Flight).count(), 1, "{seen:?}");
        assert_eq!((g.arrested, seen.walk_on), (usize::from(caught), 0), "{seen:?}");
        if !caught {
            g.run(0.2);
            assert_eq!(owner(&g, who), "people");
        }
    }
}

#[test]
fn losing_the_police_car_closes_the_case_while_the_prisoner_waits_for_an_exit() {
    #[derive(Resource, Default)]
    struct Doors {
        blocked: bool,
        attempts: usize,
    }

    let (mut g, car) = patrol(Answer::Complies, Outcome::Arrest, None);
    let who = criminal(&mut g, CrimeKind::Robbery);
    Seen::default().until(&mut g, who, Some(Stage::Rides), 130.0);
    g.app.insert_resource(Doors { blocked: true, attempts: 0 });
    g.app.add_systems(
        Update,
        (move |mut doors: ResMut<Doors>, mut exits: ResMut<Messages<GetOut>>| {
            if doors.blocked {
                doors.attempts += exits.drain().filter(|exit| exit.who == who).count();
            }
        })
        .after(Phase::Think)
        .before(Phase::Move),
    );
    g.app.world_mut().entity_mut(car).insert(Owner("core"));
    g.run(5.0);
    assert!(g.police().cases.iter().all(|c| c.who != who));
    assert!(g.app.world().get::<Seated>(who).is_some());
    assert!(g.app.world().resource::<Doors>().attempts >= 2);

    g.app.world_mut().resource_mut::<Doors>().blocked = false;
    g.run(3.0);
    assert!(g.app.world().get::<Seated>(who).is_none());
    assert_eq!(owner(&g, who), "people");
}

#[test]
fn without_a_free_seat_or_with_a_wreck_another_car_comes() {
    for wreck in [false, true] {
        let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
        if !wreck {
            let others = [2, 3].map(|_| g.app.world_mut().spawn_empty().id());
            g.run(0.1);
            let mut car = g.app.world_mut().get_mut::<Vehicle>(unit).unwrap();
            (car.seats[2], car.seats[3]) = (Some(others[0]), Some(others[1]));
        }
        let who = criminal(&mut g, CrimeKind::Robbery);
        let mut seen = Seen::default();
        seen.until(&mut g, who, Some(Stage::Led), 100.0);
        if wreck {
            g.app.world_mut().get_mut::<Vehicle>(unit).unwrap().shape = 0.0;
        }
        seen.until(&mut g, who, Some(Stage::Rides), 180.0);
        assert!(seen.stages.contains(&Stage::Waits) && seen.said.contains("Another car is coming"), "{seen:?}");
        let car = g.app.world().get::<Seated>(who).unwrap().car;
        assert!(car != unit && g.arrested == 1, "{seen:?}");
    }
}

#[test]
fn nobody_is_led_to_a_car_that_stands_in_a_junction() {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
    let others = [2, 3].map(|_| g.app.world_mut().spawn_empty().id());
    g.run(0.1);
    let mut car = g.app.world_mut().get_mut::<Vehicle>(unit).unwrap();
    (car.seats[2], car.seats[3]) = (Some(others[0]), Some(others[1]));
    let who = criminal_at(&mut g, CrimeKind::Robbery, 70.0);
    let mut seen = Seen::default();
    seen.until(&mut g, who, Some(Stage::Waits), 130.0);
    g.run(1.0);
    // The other car has come as far as the junction, near enough to walk to.
    let car = g.police().cases[0].course.as_ref().unwrap().fetch.unwrap();
    let world = g.app.world_mut();
    let mut unit = world.get_mut::<Unit>(car).unwrap();
    (unit.speed, unit.park, unit.go) = (0.0, None, drive::Follower::default());
    *world.get_mut::<Motion>(car).unwrap() = Motion::Guided;
    let mut body = world.get_mut::<Body>(car).unwrap();
    (body.at, body.yaw, body.velocity) = (Vec3::new(95.0, 0.0, -102.0), -FRAC_PI_2, Vec3::ZERO);
    let stands = |g: &mut Game| {
        let plan = junction::outline(g.app.world().get::<Body>(car).unwrap());
        (plan.at, g.police().roads.junction(&plan))
    };
    assert!(stands(&mut g).1);
    seen.until(&mut g, who, Some(Stage::Led), 60.0);
    let (at, shuts) = stands(&mut g);
    assert!(!shuts, "at {at}");
    // And there it waits for them.
    seen.until(&mut g, who, Some(Stage::Rides), 60.0);
    assert!(stands(&mut g).0.distance(at) < 1.0 && g.app.world().get::<Seated>(who).unwrap().car == car, "{seen:?}");
}

#[test]
fn somebody_hurt_waits_for_the_medics_and_then_goes_with_whom_they_can() {
    // What the medics say in the end; nothing means that nobody ever comes.
    for (health, what) in [(40.0, Some(Aid::Patched)), (10.0, Some(Aid::Taken)), (40.0, Some(Aid::NoWay)), (40.0, None)] {
        let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
        let who = criminal(&mut g, CrimeKind::Robbery);
        g.app.world_mut().entity_mut(who).insert(Health { now: health, full: 100.0, armour: 0.0 });
        let mut seen = Seen::default();
        seen.until(&mut g, who, Some(Stage::Medics), 100.0);
        g.run(0.1);
        let asked = |g: &Game| g.app.world().get::<NeedsMedic>(who).map(|n| n.badly);
        assert_eq!(asked(&g), Some(health < 25.0));
        if let Some(what) = what {
            g.send(Medics { who, what: Aid::Begun });
            seen.until(&mut g, who, Some(Stage::Treated), 1.0);
            g.run(4.0);
            // The officer makes room, and stays.
            let place = |e: Entity| g.app.world().get::<Body>(e).unwrap().at;
            let far = place(contact(&g)).distance(place(who));
            assert!((2.3..3.7).contains(&far) && asked(&g).is_some() && seen.knelt, "{far} m, {seen:?}");
            g.send(Medics { who, what });
        } else {
            seen.until(&mut g, who, Some(Stage::Aid), 91.0);
            assert_eq!(asked(&g), None);
            continue;
        }
        if what == Some(Aid::Taken) {
            g.app.world_mut().despawn(who);
            seen.until(&mut g, who, None, 1.0);
            g.run(20.0);
            assert_eq!((seen.walk_on, g.arrested, g.police().cases.len()), (0, 1, 0), "{seen:?}");
            assert_eq!(g.app.world().get::<Unit>(unit).unwrap().duty, Duty::Patrol);
            continue;
        }
        seen.until(&mut g, who, Some(Stage::Rides), 200.0);
        assert_eq!(seen.stages.contains(&Stage::Aid), what != Some(Aid::Patched), "{seen:?}");
        assert_eq!((asked(&g), g.arrested), (None, 1), "{seen:?}");
        seen.no_loop();
    }
}

#[test]
fn when_the_officer_falls_the_other_goes_on_and_without_either_they_run() {
    for fall in [1, 2] {
        let (mut g, _) = patrol(Answer::Complies, Outcome::Arrest, None);
        let who = criminal(&mut g, CrimeKind::Robbery);
        let mut seen = Seen::default();
        seen.until(&mut g, who, Some(Stage::Led), 100.0);
        // The other one stands by.
        let of = |c: &course::Course| (c.contact, c.cover);
        let (by, cover) = g.police().cases[0].course.as_ref().map(of).unwrap();
        let place = |g: &Game, e: Entity| g.app.world().get::<Body>(e).unwrap().at;
        assert!(cover.is_some_and(|c| c != by && place(&g, c).distance(place(&g, who)) < 6.0), "{seen:?}");
        for _ in 0..fall {
            let by = contact(&g);
            dies(&mut g, by);
            g.run(0.2);
        }
        if fall == 1 {
            seen.until(&mut g, who, Some(Stage::Rides), 180.0);
            continue;
        }
        g.run(0.3);
        assert!(g.app.world().resource::<Cases>().0.is_empty());
        assert_eq!((owner(&g, who), *g.app.world().get::<Act>(who).unwrap()), ("people", Act::Move));
    }
}

#[test]
fn with_stars_on_the_player_a_small_case_ends_and_somebody_in_handcuffs_stays_in_hand() {
    let (mut g, _) = patrol(Answer::Complies, Outcome::Warning, Some(Deed::Small));
    let who = Game::put(&mut g.app, Role::Civilian, Vec3::new(14.0, 0.0, -92.0), 0.0);
    let mut seen = Seen::default();
    seen.until(&mut g, who, Some(Stage::Talk), 60.0);
    g.send(SetStars { stars: 1 });
    seen.until(&mut g, who, None, 1.0);
    assert_eq!(seen.walk_on, 1, "{seen:?}");

    let (mut g, _) = patrol(Answer::Complies, Outcome::Arrest, None);
    g.app.insert_resource(HandsOff(true));
    let who = criminal(&mut g, CrimeKind::Robbery);
    let mut seen = Seen::default();
    seen.until(&mut g, who, Some(Stage::Led), 100.0);
    g.send(SetStars { stars: 1 });
    seen.until(&mut g, who, Some(Stage::Rides), 180.0);
    assert_eq!(g.arrested, 1, "{seen:?}");
}

#[test]
fn whoever_takes_the_police_car_sets_them_free_and_whoever_stands_close_is_told_to_step_back() {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
    let who = criminal(&mut g, CrimeKind::Robbery);
    let me = g.me;
    let mut seen = Seen::default();
    seen.until(&mut g, who, Some(Stage::Cuffs), 100.0);
    let there = g.app.world().get::<Body>(who).unwrap().at;
    g.place(me, there + Vec3::new(0.8, 0.0, 0.8));
    seen.until(&mut g, who, Some(Stage::Led), 10.0);
    assert_eq!(seen.said.matches("Step back").count(), 1, "{seen:?}");
    g.place(me, Vec3::new(0.0, 0.0, -90.0));
    seen.until(&mut g, who, Some(Stage::Rides), 120.0);
    g.send(GetIn { who: me, car: unit, seat: 0, force: true });
    g.run(4.0);
    assert!(g.app.world().resource::<Cases>().0.is_empty() && g.app.world().get::<Seated>(who).is_none());
    assert_eq!((owner(&g, who), *g.app.world().get::<Act>(who).unwrap()), ("people", Act::Move));
}

#[test]
fn far_from_the_player_it_is_only_decided_how_it_ends() {
    let (mut g, _) = patrol(Answer::Complies, Outcome::Arrest, None);
    let who = criminal(&mut g, CrimeKind::Robbery);
    Seen::default().until(&mut g, who, Some(Stage::Yield), 100.0);
    turn_away(&mut g);
    g.run(1.0);
    assert!(g.app.world().get_entity(who).is_err() && g.arrested == 1 && g.police().cases.is_empty());
}

/// Somebody in handcuffs is about to be led off: sets them and both officers down somewhere else, and the player beside them.
fn cuffed_at(at: Vec3) -> (Game, Entity, Entity, Seen) {
    cuffed_for(CrimeKind::Robbery, Answer::Complies, at)
}
fn cuffed_for(what: CrimeKind, answer: Answer, at: Vec3) -> (Game, Entity, Entity, Seen) {
    let (mut g, unit) = patrol(answer, Outcome::Arrest, None);
    let who = criminal(&mut g, what);
    let mut seen = Seen::default();
    seen.until(&mut g, who, Some(Stage::Led), 100.0);
    let crew = g.app.world().get::<Unit>(unit).unwrap().crew.clone();
    g.place(who, at);
    crew.iter().zip([1.0, -2.6]).for_each(|(cop, side)| g.place(*cop, at + Vec3::X * side));
    let me = g.me;
    g.place(me, at + Vec3::new(8.0, 0.0, 8.0));
    g.app.insert_resource(View { eye: at + Vec3::new(8.0, 2.0, 8.0), forward: -Vec3::Z });
    seen.said.clear();
    (g, unit, who, seen)
}
fn far_from(g: &Game, a: Entity, b: Entity) -> f32 {
    let at = |e: Entity| flat(g.app.world().get::<Body>(e).unwrap().at);
    at(a).distance(at(b))
}

#[test]
fn their_own_car_sixty_metres_away_is_near_enough_to_walk_to() {
    let (mut g, unit, who, mut seen) = cuffed_at(Vec3::new(10.0, 0.0, -38.0));
    let far = far_from(&g, who, unit);
    assert!((55.0..70.0).contains(&far), "{far} m");
    seen.until(&mut g, who, Some(Stage::Rides), 120.0);
    assert!(!seen.stages.contains(&Stage::Waits), "{seen:?}");
    assert_eq!((g.app.world().get::<Seated>(who).unwrap().car, g.arrested, seen.walk_on), (unit, 1, 0), "{seen:?}");
}

#[test]
fn when_no_car_gets_through_they_walk_to_their_own_however_far() {
    let (mut g, unit, who, mut seen) = cuffed_at(Vec3::new(10.0, 0.0, 0.0));
    let far = far_from(&g, who, unit);
    assert!((92.0..110.0).contains(&far), "{far} m");
    seen.until(&mut g, who, Some(Stage::Waits), 1.0);
    g.run(0.2);
    // Walls all round the one that is sent, in the picture, so that nobody takes it back.
    let car = g.police().cases[0].course.as_ref().unwrap().fetch.unwrap();
    let at = g.app.world().get::<Body>(car).unwrap().at;
    let wall = |x: f32, z: f32, w: f32, d: f32| Obb::new(at + Vec3::new(x, 2.0, z), Vec3::new(w, 4.0, d), 0.0, 0.0, Kind::Solid);
    let pen = vec![wall(0.0, -5.0, 10.4, 0.4), wall(0.0, 5.0, 10.4, 0.4), wall(-5.0, 0.0, 0.4, 10.4), wall(5.0, 0.0, 0.4, 10.4)];
    g.app.world_mut().resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(pen));
    let eye = g.app.world().resource::<View>().eye;
    g.app.insert_resource(View { eye, forward: (at - eye).normalize() });
    seen.until(&mut g, who, Some(Stage::Rides), 260.0);
    assert!(g.app.world().get::<Body>(car).unwrap().at.distance(at) < 5.0, "it got through");
    assert_eq!((g.app.world().get::<Seated>(who).unwrap().car, g.arrested, seen.walk_on), (unit, 1, 0), "{seen:?}");
    use Stage::*;
    assert!(seen.stages.ends_with(&[Waits, Led, Loads, Rides]) && seen.said.contains("We walk to ours"), "{seen:?}");
}

/// No car comes, theirs is a wreck, and they set out for the station, 40 m away.
fn on_foot_to_the_station() -> (Game, Entity, Entity) {
    // No street leads near there, so the car that is sent never comes near enough.
    let (mut g, unit, who, mut seen) = cuffed_at(crate::wants::STATION.0 + Vec3::new(-30.0, 0.0, 0.0));
    g.app.world_mut().get_mut::<Vehicle>(unit).unwrap().shape = 0.0;
    seen.until(&mut g, who, Some(Stage::Waits), 1.0);
    seen.until(&mut g, who, Some(Stage::Led), 92.0);
    assert!(seen.said.contains("Another car is coming"), "{seen:?}");
    (g, unit, who)
}
/// The player stands this far before the door of the station, with the face to it or away from it.
fn before_the_station(g: &mut Game, far: f32, looks: bool) {
    let door = crate::wants::STATION_ROOM.0.outside;
    let (me, at) = (g.me, Vec3::new(door.x, 0.0, door.y + far));
    g.place(me, at);
    g.app.insert_resource(View { eye: at + Vec3::Y * 2.0, forward: if looks { -Vec3::Z } else { Vec3::Z } });
}
/// Until nobody deals with them any more: where they were last, and how many seconds they were within 8 m of the door.
fn brought_in(g: &mut Game, who: Entity) -> (Vec2, f32) {
    let (mut at, mut there) = (Vec2::ZERO, 0.0);
    for _ in 0..2600 {
        if g.police().cases.is_empty() {
            return (at, there);
        }
        at = flat(g.app.world().get::<Body>(who).unwrap().at);
        there += if at.distance(crate::wants::STATION_ROOM.0.outside) < 8.0 { 0.05 } else { 0.0 };
        g.run(0.051);
    }
    panic!("still at {at} after {there} s there");
}

#[test]
fn without_any_car_they_walk_to_the_station_and_go_in_also_when_somebody_looks() {
    let room = crate::wants::STATION_ROOM.0;
    for looks in [true, false] {
        let (mut g, _, who) = on_foot_to_the_station();
        before_the_station(&mut g, if looks { 15.0 } else { 40.0 }, looks);
        let (at, there) = brought_in(&mut g, who);
        // Seen by nobody they are gone at the door, else in the room.
        assert!(if looks { room.holds(at) } else { at.distance(room.outside) < 1.1 }, "{looks}: last at {at}");
        assert!(there < 20.0, "{looks}: {there} s before the door");
        assert!(g.app.world().get_entity(who).is_err() && g.arrested == 1, "{looks}: they are not brought in");
    }
}

/// A pavement in a straight line north of the station's door, 450 m long, with a crossing with a light at z = -150.
const PAVEMENT: f32 = 234.0;
const CROSSES: (f32, f32) = (-150.0, -138.0);
const FAR: Vec3 = Vec3::new(PAVEMENT, 0.0, -330.0);

/// Somebody in handcuffs at the far end of a pavement. No car gets there, and their own is as far away as the station.
fn far_from_the_station(what: CrimeKind, answer: Answer, points: &[(f32, f32)]) -> (Game, Entity, Entity, Seen) {
    let first = Vec3::new(points[0].0, 0.0, points[0].1);
    let (mut g, unit, who, seen) = cuffed_for(what, answer, first);
    let nodes = points.iter().map(|(x, z)| format!(r#"{{"id":"{x}:{z}","x":{x},"z":{z}}}"#)).collect::<Vec<_>>().join(",");
    let line = |w: &[(f32, f32)]| {
        let kind = if (w[0].1, w[1].1) == CROSSES { "crossing" } else { "sidewalk" };
        format!(r#"{{"kind":"{kind}","a":"{}:{}","b":"{}:{}","junction":"lights"}}"#, w[0].0, w[0].1, w[1].0, w[1].1)
    };
    let lines = points.windows(2).map(line).collect::<Vec<_>>().join(",");
    let text = format!(r#"{{"intersections":[{{"id":"lights","mode":"signal"}}],"walk":{{"nodes":[{nodes}],"edges":[{lines}]}}}}"#);
    g.police().walks = crate::walks::Walks::parse(&text, &[]).unwrap();
    (g, unit, who, seen)
}
/// The player keeps beside them for a moment. Where they are, as long as anybody deals with them.
fn follows(g: &mut Game, who: Entity) -> Option<Vec2> {
    g.run(0.051);
    if g.police().cases.is_empty() {
        return None;
    }
    let (at, me) = (g.app.world().get::<Body>(who)?.at, g.me);
    let beside = at + Vec3::new(9.0, 0.0, 0.0);
    g.place(me, beside);
    g.app.insert_resource(View { eye: beside + Vec3::Y * 2.0, forward: Vec3::NEG_X });
    Some(flat(at))
}
fn lights(g: &mut Game, walk: bool) {
    g.app.insert_resource(crate::wants::WalkSigns([("lights".into(), [false, walk])].into()));
}

#[test]
fn a_robber_is_walked_to_the_station_however_far_it_is_and_across_the_street_at_green() {
    let points = [(PAVEMENT, FAR.z), (PAVEMENT, CROSSES.0), (PAVEMENT, CROSSES.1), (PAVEMENT, 121.0)];
    let (mut g, _, who, mut seen) = far_from_the_station(CrimeKind::Robbery, Answer::Complies, &points);
    lights(&mut g, false);
    seen.until(&mut g, who, Some(Stage::Waits), 1.0);
    seen.until(&mut g, who, Some(Stage::Led), 95.0);
    let (mut last, mut waits, mut seconds) = (flat(FAR), 0.0, 0.0);
    while let Some(at) = follows(&mut g, who) {
        seconds += 0.05;
        assert!(seconds < 480.0, "still at {at}");
        assert!(at.y > 115.0 || (at.x - PAVEMENT).abs() < 2.0, "beside the pavement at {at}");
        if waits < 60.0 {
            assert!(at.y < CROSSES.0 + 0.5, "in the street at red, after {waits} s, at {at}");
            waits += if at.y > CROSSES.0 - 1.5 { 0.05 } else { 0.0 };
            lights(&mut g, waits >= 60.0);
        }
        last = at;
    }
    assert!(waits >= 60.0 && crate::wants::STATION_ROOM.0.holds(last), "last at {last} after {seconds} s");
    assert!(g.app.world().get_entity(who).is_err() && g.arrested == 1, "they are not brought in");
}

#[test]
fn so_far_from_the_station_only_whoever_did_worse_or_ran_is_walked_there() {
    use Answer::*;
    for (what, answer, walks) in [
        (CrimeKind::Assault, Complies, false),
        (CrimeKind::Assault, Runs, true),
        (CrimeKind::CarTheft, Complies, true),
        (CrimeKind::Murder, Complies, true),
    ] {
        let (mut g, _, who, mut seen) = far_from_the_station(what, answer, &[(PAVEMENT, FAR.z), (PAVEMENT, 121.0)]);
        seen.until(&mut g, who, Some(Stage::Waits), 1.0);
        for _ in 0..2100 {
            g.run(0.051);
        }
        let on_foot = g.police().cases.iter().any(|c| c.course.as_ref().is_some_and(|c| c.on_foot()));
        assert_eq!((on_foot, owner(&g, who) == POLICE), (walks, walks), "{what:?}, {answer:?}: {seen:?}");
    }
}

#[test]
fn a_car_that_becomes_free_still_comes_for_somebody_who_is_on_foot_to_the_station() {
    // Past the block: its street is 30 m beside them from z = -90 on.
    let points = [(130.0, FAR.z), (130.0, 121.0), (234.0, 121.0)];
    let (mut g, unit, who, mut seen) = far_from_the_station(CrimeKind::Robbery, Answer::Complies, &points);
    seen.until(&mut g, who, Some(Stage::Waits), 1.0);
    seen.until(&mut g, who, Some(Stage::Led), 95.0);
    // The one that was sent for them does not get through.
    if let Some(car) = g.police().cases[0].course.as_ref().unwrap().fetch {
        let crew = g.app.world().get::<Unit>(car).map_or(vec![], |u| u.crew.clone());
        crew.into_iter().chain([car]).for_each(|e| _ = g.app.world_mut().despawn(e));
    }
    let mut free = None;
    for _ in 0..8000 {
        let Some(at) = follows(&mut g, who) else { panic!("over at last") };
        if free.is_none() && at.y > -110.0 {
            let make = move |mut commands: Commands, mut out: Out, mut police: ResMut<Police>, clock: Res<Clock>| {
                let at = Vec2::new(98.0, -20.0);
                make_unit(&mut commands, &mut out, &mut police, at, 0.0, Duty::Patrol, 2, false, None, clock.seconds)
            };
            free = Some(g.app.world_mut().run_system_once(make).unwrap());
        }
        if let Some(seat) = g.app.world().get::<Seated>(who) {
            assert!(Some(seat.car) == free && seat.car != unit && at.y < 100.0, "at {at}");
            return;
        }
    }
    panic!("nobody took them along");
}

#[test]
fn nobody_vanishes_in_plain_sight_before_a_station_that_is_shut() {
    let (mut g, _, who) = on_foot_to_the_station();
    let door = crate::wants::STATION_ROOM.0.outside;
    let shut = Obb::new(Vec3::new(door.x, 2.0, door.y - 4.0), Vec3::new(24.0, 4.0, 16.0), 0.0, 0.0, Kind::Solid);
    g.app.world_mut().resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(vec![shut]));
    before_the_station(&mut g, 20.0, true);
    let (at, _) = brought_in(&mut g, who);
    assert!((3.5..8.0).contains(&at.distance(door)), "last at {at}");
    g.run(0.2);
    assert_eq!((owner(&g, who), *g.app.world().get::<Act>(who).unwrap()), ("people", Act::Move));
}

#[test]
fn officers_without_a_car_stay_with_somebody_in_handcuffs_until_they_are_brought_in() {
    let (mut g, unit, who) = on_foot_to_the_station();
    assert!(g.app.world().get::<Unit>(unit).is_none_or(|u| u.duty == Duty::Lost));
    let crew = g.police().cases[0].course.as_ref().map(|c| [c.contact, c.cover.unwrap()]).unwrap();
    // So far away, and with the back to them, officers whose car is lost are taken out of the world.
    before_the_station(&mut g, 90.0, false);
    g.run(5.0);
    assert!(crew.iter().all(|c| g.app.world().get_entity(*c).is_ok()) && g.police().cases.len() == 1);
    brought_in(&mut g, who);
    assert!(g.app.world().get_entity(who).is_err() && g.arrested == 1);
    g.run(1.0);
    assert!(crew.iter().all(|c| g.app.world().get_entity(*c).is_err()), "nothing keeps them now");
}

#[test]
fn somebody_in_handcuffs_stays_in_hand_when_the_player_wakes_up_elsewhere_or_loads_a_game() {
    for loads in [false, true] {
        let (mut g, unit, who, mut seen) = cuffed_at(Vec3::new(10.0, 0.0, -38.0));
        if loads {
            g.send(Restored);
        } else {
            g.send(Setback { arrested: false });
        }
        g.run(0.5);
        assert_eq!((owner(&g, who), *g.app.world().get::<Act>(who).unwrap()), (POLICE, Act::Cuffed), "{loads}");
        seen.until(&mut g, who, Some(Stage::Rides), 120.0);
        assert_eq!((g.app.world().get::<Seated>(who).unwrap().car, seen.walk_on), (unit, 0), "{loads}: {seen:?}");
    }
}

/// A patrol on its way east, with cars that stand in these rows, and then somebody has robbed somebody at `x`.
fn called_in_a_full_street(rows: &[(f32, f32)], x: f32) -> (Game, Entity) {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
    for (z, from) in rows {
        for i in 0..9 {
            g.make_car(Vec3::new(from + 6.0 * i as f32, 0.0, *z), if *z < -100.0 { -FRAC_PI_2 } else { FRAC_PI_2 }, 1);
        }
    }
    g.run(1.5);
    let who = criminal_at(&mut g, CrimeKind::Robbery, x);
    g.run(0.3);
    assert_eq!(g.app.world().get::<Unit>(unit).unwrap().duty, Duty::Case(who));
    (g, unit)
}

#[test]
fn a_crew_whose_call_is_behind_it_drives_on_to_the_junction_when_the_other_lane_is_full() {
    let (mut g, unit) = called_in_a_full_street(&[(-102.0, -34.0)], -80.0);
    for _ in 0..500 {
        g.run(0.051);
        let (body, unit) = (g.app.world().get::<Body>(unit).unwrap(), g.app.world().get::<Unit>(unit).unwrap());
        if body.at.x > 80.0 {
            assert!(unit.onward > 0.0, "it never wanted to turn");
            return;
        }
        assert!(body.yaw.sin() > 0.85 && !unit.go.turning() && !unit.go.backing(), "across the street at {}", body.at);
    }
    panic!("it stands at {}", g.app.world().get::<Body>(unit).unwrap().at);
}

#[test]
fn a_crew_with_a_call_stays_in_the_queue_when_it_cannot_get_past() {
    let (mut g, unit) = called_in_a_full_street(&[(-102.0, -20.0), (-98.0, 12.0), (-94.8, -14.0)], 75.0);
    for _ in 0..300 {
        g.run(0.051);
        let (body, unit) = (g.app.world().get::<Body>(unit).unwrap(), g.app.world().get::<Unit>(unit).unwrap());
        assert!((body.at.z + 98.0).abs() < 0.8 && !unit.go.backing() && !unit.out, "out of the queue at {}", body.at);
    }
    let x = g.app.world().get::<Body>(unit).unwrap().at.x;
    assert!((0.0..8.0).contains(&x), "it stands at {x}");
}

/// Where a car was left in the lane of those who come from the other side, so that nobody gets past one that stands beside it.
const LEFT_AT: Vec3 = Vec3::new(-2.0, 0.0, -102.0);

/// In new-cars the crew found no place at the kerb because of such a car, and got out right beside it. The street was shut for a minute.
#[test]
fn a_crew_does_not_get_out_where_its_car_would_shut_the_street() {
    // Nobody sees over the wall, so there is time.
    let wall = Obb::new(Vec3::new(0.0, 2.0, -86.0), Vec3::new(24.0, 4.0, 0.5), 0.0, 0.0, Kind::Solid);
    let (mut g, unit) = patrol_between(vec![wall], Answer::Complies, Outcome::Arrest, None);
    g.make_car(LEFT_AT, -FRAC_PI_2, 1);
    let who = Game::put(&mut g.app, Role::Criminal, Vec3::new(6.0, 0.0, -80.0), 0.0);
    let witness = Game::put(&mut g.app, Role::Civilian, Vec3::new(40.0, 0.0, -80.0), 0.0);
    g.run(0.1);
    let crime = g.crime(CrimeKind::Robbery, who);
    g.send(Report { who: witness, crime, calls_in_seconds: 0.0 });
    for _ in 0..800 {
        g.run(0.051);
        if g.app.world().get::<Unit>(unit).unwrap().out {
            let at = g.app.world().get::<Body>(unit).unwrap().at;
            assert!((at.x - LEFT_AT.x).abs() > 18.0, "it shuts the street at {at}");
            assert!((at.z + 98.0).abs() < 1.0, "it is not at its kerb but at {at}");
            return;
        }
    }
    let world = g.app.world();
    panic!("nobody got out at {}: {:?}", world.get::<Body>(unit).unwrap().at, world.get::<Unit>(unit).unwrap().duty);
}

/// The same when it stood there before, once nobody has to hold somebody any more.
#[test]
fn an_officer_drives_the_car_on_that_shuts_the_street_while_the_other_one_leads_somebody() {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
    let who = criminal(&mut g, CrimeKind::Robbery);
    let mut seen = Seen::default();
    seen.until(&mut g, who, Some(Stage::Led), 130.0);
    g.make_car(LEFT_AT - Vec3::X * 20.0, -FRAC_PI_2, 1);
    let there = Vec3::new(LEFT_AT.x - 20.0, 0.0, -98.0);
    let world = g.app.world_mut();
    let mut body = world.get_mut::<Body>(unit).unwrap();
    (body.at, body.yaw, body.velocity) = (there, FRAC_PI_2, Vec3::ZERO);
    let mut mine = world.get_mut::<Unit>(unit).unwrap();
    assert!(mine.out);
    (mine.speed, mine.park, mine.go) = (0.0, None, drive::Follower::default());
    let at = |g: &Game| g.app.world().get::<Body>(unit).unwrap().at;
    let far = (0..400).map(|_| (g.run(0.051), at(&g).distance(there)).1).fold(0.0, f32::max);
    assert!(far > 18.0, "it still shuts the street at {}", at(&g));
    seen.until(&mut g, who, Some(Stage::Rides), 90.0);
    assert!(g.app.world().get::<Seated>(who).unwrap().car == unit, "{seen:?}");
}

/// In end-keys it was a patrol that waited in the queue of the other lane with its crew in it. The car at the kerb was sent away because
/// of that, and turned round into a garden.
#[test]
fn a_police_car_that_waits_in_the_other_lane_does_not_send_the_parked_one_away() {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
    let who = criminal(&mut g, CrimeKind::Robbery);
    let mut seen = Seen::default();
    seen.until(&mut g, who, Some(Stage::Led), 130.0);
    let there = Vec3::new(LEFT_AT.x - 20.0, 0.0, -98.0);
    for x in [there.x - 7.0, there.x - 13.0, there.x + 7.0] {
        driven(&mut g, Vec3::new(x, 0.0, LEFT_AT.z), -FRAC_PI_2);
    }
    let make = move |mut commands: Commands, mut out: Out, mut police: ResMut<Police>, clock: Res<Clock>| {
        let at = Vec2::new(there.x, LEFT_AT.z);
        make_unit(&mut commands, &mut out, &mut police, at, -FRAC_PI_2, Duty::Patrol, 2, false, None, clock.seconds)
    };
    let other = g.app.world_mut().run_system_once(make).unwrap();
    let world = g.app.world_mut();
    let mut body = world.get_mut::<Body>(unit).unwrap();
    (body.at, body.yaw, body.velocity) = (there, FRAC_PI_2, Vec3::ZERO);
    let mut mine = world.get_mut::<Unit>(unit).unwrap();
    assert!(mine.out);
    (mine.speed, mine.park, mine.go) = (0.0, None, drive::Follower::default());
    let at = |g: &Game, car: Entity| g.app.world().get::<Body>(car).unwrap().at;
    for i in 0..160 {
        g.run(0.051);
        // An officer has to walk back to it first.
        let sent = g.app.world().get::<Unit>(unit).unwrap().stand.leaves.is_some();
        assert!(!sent && at(&g, unit).distance(there) < 0.5, "it is sent away after {i} steps, at {}", at(&g, unit));
        let waits = at(&g, other);
        assert!(waits.distance(there) < 9.0, "the other one does not wait there any more but at {waits}");
    }
}

/// In end-keys it began to turn round beside that queue, got stuck across the street and drove over the pavement into a garden.
#[test]
fn a_car_that_is_sent_away_does_not_turn_round_beside_a_full_lane() {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
    let who = criminal(&mut g, CrimeKind::Robbery);
    let mut seen = Seen::default();
    seen.until(&mut g, who, Some(Stage::Led), 130.0);
    // Against the traffic, so near the crossing that the street is no use, with an empty car beside it.
    let there = Vec3::new(-72.0, 0.0, -98.0);
    g.make_car(Vec3::new(there.x, 0.0, LEFT_AT.z), -FRAC_PI_2, 1);
    for x in [-7.0, 7.0, 13.0] {
        driven(&mut g, Vec3::new(there.x + x, 0.0, LEFT_AT.z), -FRAC_PI_2);
    }
    // The player looks at it, so that nobody just puts it aside.
    g.app.insert_resource(View { eye: Vec3::new(0.0, 2.0, -97.0), forward: Vec3::NEG_X });
    let world = g.app.world_mut();
    let mut body = world.get_mut::<Body>(unit).unwrap();
    (body.at, body.yaw, body.velocity) = (there, -FRAC_PI_2, Vec3::ZERO);
    let mut mine = world.get_mut::<Unit>(unit).unwrap();
    assert!(mine.out);
    (mine.speed, mine.park, mine.go) = (0.0, None, drive::Follower::default());
    let (mut sent, mut far) = (false, 0.0f32);
    // An officer walks back to it first, 90 m.
    for i in 0..1600 {
        g.run(0.051);
        let (body, mine) = (g.app.world().get::<Body>(unit).unwrap(), g.app.world().get::<Unit>(unit).unwrap());
        sent |= mine.stand.leaves.is_some();
        far = far.max(body.at.distance(there));
        if far > 25.0 {
            break;
        }
        let road = (-106.0..-94.0).contains(&body.at.z) || body.at.x < -88.0;
        assert!(road && !mine.go.turning(), "after {i} steps at {} heading {:.2}", body.at, body.yaw);
    }
    assert!(sent && far > 10.0, "sent away: {sent}, it got {far} m far");
}

/// Every lane before the crossing in the west is full of cars that stand.
const FULL: [(f32, f32); 3] = [(-102.0, -78.0), (-98.0, -78.0), (-94.8, -78.0)];

/// In that crossing, behind them.
const CROSSING: Vec3 = Vec3::new(-85.5, 0.0, -98.0);

fn stands_in_the_crossing(g: &mut Game, unit: Entity) {
    let world = g.app.world_mut();
    let mut body = world.get_mut::<Body>(unit).unwrap();
    (body.at, body.yaw, body.velocity) = (CROSSING, FRAC_PI_2, Vec3::ZERO);
    let mut mine = world.get_mut::<Unit>(unit).unwrap();
    (mine.speed, mine.park, mine.planned_at, mine.go) = (0.0, None, 0.0, drive::Follower::default());
    let plan = junction::outline(g.app.world().get::<Body>(unit).unwrap());
    assert!(g.police().roads.junction(&plan));
}

/// Whether it gets away from there within so many seconds.
fn gets_out_of_the_crossing(g: &mut Game, unit: Entity, seconds: f32) -> bool {
    (0..(seconds / 0.051) as u32).any(|_| {
        g.run(0.051);
        g.app.world().get::<Body>(unit).unwrap().at.distance(CROSSING) > 3.0
    })
}

/// A car with somebody at the wheel, who waits.
fn driven(g: &mut Game, at: Vec3, yaw: f32) -> Entity {
    let car = g.make_car(at, yaw, 1);
    g.app.world_mut().get_mut::<Vehicle>(car).unwrap().keeper = Keeper::Civilian;
    *g.app.world_mut().get_mut::<Motion>(car).unwrap() = Motion::Guided;
    car
}

#[test]
fn a_crew_with_a_call_does_not_wait_in_line_in_a_junction() {
    let (mut g, unit) = called_in_a_full_street(&FULL, 75.0);
    stands_in_the_crossing(&mut g, unit);
    assert!(gets_out_of_the_crossing(&mut g, unit, 6.0));
}

#[test]
fn a_patrol_on_its_round_does_not_wait_for_long_in_a_junction() {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
    for (z, from) in FULL {
        for i in 0..9 {
            driven(&mut g, Vec3::new(from + 6.0 * i as f32, 0.0, z), if z < -100.0 { -FRAC_PI_2 } else { FRAC_PI_2 });
        }
    }
    assert_eq!(g.app.world().get::<Unit>(unit).unwrap().duty, Duty::Patrol);
    // The player looks at it, so that nobody just puts it aside.
    g.app.insert_resource(View { eye: Vec3::new(0.0, 2.0, -97.0), forward: Vec3::NEG_X });
    stands_in_the_crossing(&mut g, unit);
    // In a queue it waits a while, like everybody else.
    assert!(!gets_out_of_the_crossing(&mut g, unit, 10.0));
    assert!(gets_out_of_the_crossing(&mut g, unit, 12.0));
}

/// It went round a car that turned right, into those who came from the other side, and shut the crossing for 40 s.
#[test]
fn a_patrol_in_a_junction_waits_for_somebody_who_turns_before_it() {
    // Nearly across already, and when it has only just begun but is a bit to the side.
    for (z, yaw) in [(-97.5, 0.3), (-96.1, 0.9)] {
        let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
        let turns = driven(&mut g, Vec3::new(-79.6, 0.0, z), yaw);
        g.run(1.0);
        stands_in_the_crossing(&mut g, unit);
        for _ in 0..160 {
            g.run(0.051);
            let (body, unit) = (g.app.world().get::<Body>(unit).unwrap(), g.app.world().get::<Unit>(unit).unwrap());
            let stays = body.at.distance(CROSSING) < 2.0 && !unit.go.backing();
            assert!(stays, "{z}: it does not wait at {}", body.at);
        }
        g.app.world_mut().despawn(turns);
        assert!(gets_out_of_the_crossing(&mut g, unit, 5.0), "{z}");
    }
}

#[test]
fn seconds_in_a_junction_count_on_until_the_car_is_out_of_it() {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
    g.app.world_mut().resource_scope(|world, p: Mut<Police>| {
        let mut unit = world.get_mut::<Unit>(unit).unwrap();
        let mut goes = |x: f32, speed: f32| {
            unit.speed = speed;
            let car = Plan { at: Vec2::new(x, -98.0), yaw: FRAC_PI_2, half: Vec2::new(0.9, 2.2) };
            junction::watch(&p, &mut unit, &car, false, 0.0, 1.0);
            unit.stand.seconds
        };
        let there = [(-85.5, 0.0), (-83.0, 6.0), (-84.0, -3.0), (-85.5, 0.0), (-60.0, 6.0)];
        assert_eq!(there.map(|(x, speed)| goes(x, speed)), [1.0, 1.0, 1.0, 2.0, 0.0]);
    });
}

/// It went round somebody on the side of the kerb, and then stood behind the parked cars there with its own lane free beside it.
#[test]
fn a_patrol_comes_back_to_its_lane_before_the_parked_cars_when_that_is_free() {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
    for i in 0..6 {
        g.make_car(Vec3::new(-8.0 + 6.0 * i as f32, 0.0, -94.8), FRAC_PI_2, 1);
    }
    // On the other side there is even less room.
    g.make_car(Vec3::new(-16.0, 0.0, -101.6), -FRAC_PI_2, 1);
    g.run(1.0);
    let world = g.app.world_mut();
    let mut body = world.get_mut::<Body>(unit).unwrap();
    (body.at, body.yaw, body.velocity) = (Vec3::new(-26.0, 0.0, -98.0), FRAC_PI_2, Vec3::ZERO);
    let mut mine = world.get_mut::<Unit>(unit).unwrap();
    (mine.speed, mine.planned_at, mine.go) = (0.0, 0.0, drive::Follower::default());
    // It has just backed off, and goes on beside its lane.
    mine.go.pass();
    g.run(12.0);
    let at = g.app.world().get::<Body>(unit).unwrap().at;
    assert!(at.x > 0.0 && (at.z + 98.0).abs() < 0.6, "it stands at {at}");
}

/// With the kerb full it went round on the other side, and stood nose to nose with those who came from there.
#[test]
fn a_patrol_does_not_go_round_into_somebody_who_comes_towards_it() {
    for (comes, goes_out) in [(true, false), (false, true)] {
        let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
        for i in 0..4 {
            g.make_car(Vec3::new(-18.0 + 6.0 * i as f32, 0.0, -94.8), FRAC_PI_2, 1);
        }
        driven(&mut g, Vec3::new(-17.0, 0.0, -98.0), FRAC_PI_2);
        if comes {
            driven(&mut g, Vec3::new(-4.0, 0.0, -102.0), -FRAC_PI_2);
        }
        g.run(1.0);
        let world = g.app.world_mut();
        let mut body = world.get_mut::<Body>(unit).unwrap();
        (body.at, body.yaw, body.velocity) = (Vec3::new(-26.0, 0.0, -98.0), FRAC_PI_2, Vec3::ZERO);
        let mut mine = world.get_mut::<Unit>(unit).unwrap();
        (mine.speed, mine.planned_at, mine.go) = (0.0, 0.0, drive::Follower::default());
        mine.go.pass();
        let out = (0..200).any(|_| {
            g.run(0.051);
            g.app.world().get::<Body>(unit).unwrap().at.z < -99.5
        });
        assert_eq!(out, goes_out, "somebody comes: {comes}, it is at {}", g.app.world().get::<Body>(unit).unwrap().at);
    }
}

/// The player at the wheel of a car that was parked, so it is nobody's by its keeper.
fn own(g: &mut Game, at: Vec3, yaw: f32) {
    let car = g.make_car(at, yaw, 1);
    g.app.world_mut().get_mut::<Vehicle>(car).unwrap().keeper = Keeper::Nobody;
    g.send(GetIn { who: g.me, car, seat: 0, force: true });
}

/// The patrol stands at x = -26 in its lane, on its way east.
fn stands_in_its_lane(g: &mut Game, unit: Entity) {
    let world = g.app.world_mut();
    let mut body = world.get_mut::<Body>(unit).unwrap();
    (body.at, body.yaw, body.velocity) = (Vec3::new(-26.0, 0.0, -98.0), FRAC_PI_2, Vec3::ZERO);
    let mut mine = world.get_mut::<Unit>(unit).unwrap();
    (mine.speed, mine.planned_at, mine.go) = (0.0, 0.0, drive::Follower::default());
}

#[test]
fn a_patrol_does_not_go_round_into_the_player_in_a_car_that_was_parked() {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
    for i in 0..4 {
        g.make_car(Vec3::new(-18.0 + 6.0 * i as f32, 0.0, -94.8), FRAC_PI_2, 1);
    }
    driven(&mut g, Vec3::new(-17.0, 0.0, -98.0), FRAC_PI_2);
    own(&mut g, Vec3::new(-4.0, 0.0, -102.0), -FRAC_PI_2);
    g.run(1.0);
    stands_in_its_lane(&mut g, unit);
    g.app.world_mut().get_mut::<Unit>(unit).unwrap().go.pass();
    for _ in 0..200 {
        g.run(0.051);
        let at = g.app.world().get::<Body>(unit).unwrap().at;
        assert!(at.z > -99.5, "it goes round into the player at {at}");
    }
}

#[test]
fn a_patrol_waits_behind_the_player_in_a_car_that_was_parked() {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
    own(&mut g, Vec3::new(-16.0, 0.0, -98.0), FRAC_PI_2);
    g.run(1.0);
    stands_in_its_lane(&mut g, unit);
    let backs = |g: &mut Game, seconds: f32| {
        (0..(seconds / 0.051) as u32).any(|_| {
            g.run(0.051);
            g.app.world().get::<Unit>(unit).unwrap().go.backing()
        })
    };
    assert!(!backs(&mut g, 6.5), "it has no patience with the player");
    assert!(backs(&mut g, 8.0), "it never goes round");
}

/// The player stood before it a bit to its right, somebody behind it, and it tried to go round on that side again and again.
#[test]
fn a_patrol_nose_to_nose_with_the_player_in_a_junction_goes_round_on_the_other_side() {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
    // Three metres from bumper to bumper, enough to turn out, and the road beside the way is free on both sides.
    own(&mut g, Vec3::new(-77.7, 0.0, -97.2), -FRAC_PI_2);
    driven(&mut g, Vec3::new(-90.5, 0.0, -98.0), FRAC_PI_2);
    g.run(1.0);
    stands_in_the_crossing(&mut g, unit);
    let on = Path::new([Vec2::new(CROSSING.x, CROSSING.z), Vec2::new(60.0, CROSSING.z)]);
    g.app.world_mut().get_mut::<Unit>(unit).unwrap().go.set(on);
    assert!(gets_out_of_the_crossing(&mut g, unit, 9.0), "it does not get past");
    assert!(g.app.world().get::<Body>(unit).unwrap().at.z < CROSSING.z);
}

/// Others have to know it before it drives out into their lane.
#[test]
fn a_patrol_shows_on_which_side_it_goes_round_before_it_does() {
    let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
    for i in 0..4 {
        g.make_car(Vec3::new(-18.0 + 6.0 * i as f32, 0.0, -94.8), FRAC_PI_2, 1);
    }
    driven(&mut g, Vec3::new(-17.0, 0.0, -98.0), FRAC_PI_2);
    g.run(1.0);
    stands_in_its_lane(&mut g, unit);
    g.run(0.2);
    let shows = |g: &Game| g.app.world().get::<Vehicle>(unit).unwrap().blinker;
    assert_eq!(shows(&g), 0);
    g.app.world_mut().get_mut::<Unit>(unit).unwrap().go.pass();
    g.run(0.3);
    assert_eq!(shows(&g), -1);
    assert!(g.app.world().get::<Body>(unit).unwrap().at.z > -98.5, "it is out already");
}

/// Without a siren any more it backed off before those who came, further than where its way began. It drove straight at that then, and
/// stood nose to nose with them again, with its own lane free beside it.
#[test]
fn a_patrol_that_backed_off_in_the_wrong_lane_goes_back_to_its_own() {
    for comes in [false, true] {
        let (mut g, unit) = patrol(Answer::Complies, Outcome::Arrest, None);
        if comes {
            driven(&mut g, Vec3::new(-10.0, 0.0, -102.0), -FRAC_PI_2);
        }
        g.run(1.0);
        stands_in_its_lane(&mut g, unit);
        let world = g.app.world_mut();
        world.get_mut::<Body>(unit).unwrap().at.z = -100.7;
        world.get_mut::<Unit>(unit).unwrap().go.set(Path::new([Vec2::new(0.0, -98.0), Vec2::new(88.0, -98.0)]));
        let mut at = Vec3::ZERO;
        let gets_on = (0..200).any(|_| {
            g.run(0.051);
            at = g.app.world().get::<Body>(unit).unwrap().at;
            at.x > -10.0
        });
        assert!(gets_on && (at.z + 98.0).abs() < 0.8, "somebody comes: {comes}, it is at {at}");
    }
}

/// On the route a crew stood across the lane of those who came for a minute. It took itself for one of the queue in its own lane, and
/// there was room behind that.
#[test]
fn a_crew_in_the_wrong_lane_does_not_wait_there_for_the_queue_in_its_own() {
    let (mut g, unit) = called_in_a_full_street(&[(-98.0, 12.0), (-102.0, 8.0)], 75.0);
    let from = Vec3::new(1.0, 0.0, -101.2);
    let world = g.app.world_mut();
    let mut body = world.get_mut::<Body>(unit).unwrap();
    (body.at, body.yaw, body.velocity) = (from, FRAC_PI_2, Vec3::ZERO);
    let mut mine = world.get_mut::<Unit>(unit).unwrap();
    (mine.speed, mine.park, mine.planned_at, mine.go) = (0.0, None, 0.0, drive::Follower::default());
    mine.go.set(Path::new([flat(from), Vec2::new(from.x, -98.0), Vec2::new(88.0, -98.0)]));
    // It has tried on both sides already.
    (0..4).for_each(|_| mine.go.pass());
    let mut last = (from, 0.0);
    let back = (0..300).any(|_| {
        g.run(0.051);
        let body = g.app.world().get::<Body>(unit).unwrap();
        last = (body.at, body.yaw);
        (body.at.z + 98.0).abs() < 0.8 && (body.yaw - FRAC_PI_2).abs() < 0.3
    });
    assert!(back, "it stands at {}, heading {}", last.0, last.1);
}

/// It backed off six metres, the other came after it, and so on for half a minute, with a queue in its own lane.
#[test]
fn a_crew_nose_to_nose_in_the_wrong_lane_backs_off_to_behind_the_queue_in_its_own() {
    let (mut g, unit) = called_in_a_full_street(&[(-98.0, -2.0)], 75.0);
    let from = Vec3::new(14.0, 0.0, -102.0);
    let other = driven(&mut g, Vec3::new(21.5, 0.0, -102.0), -FRAC_PI_2);
    let world = g.app.world_mut();
    let mut body = world.get_mut::<Body>(unit).unwrap();
    (body.at, body.yaw, body.velocity) = (from, FRAC_PI_2, Vec3::ZERO);
    let mut mine = world.get_mut::<Unit>(unit).unwrap();
    (mine.speed, mine.park, mine.planned_at, mine.go) = (0.0, None, 0.0, drive::Follower::default());
    mine.go.set(Path::new([flat(from), Vec2::new(from.x, -98.0), Vec2::new(88.0, -98.0)]));
    let (mut at, mut yaw) = (from, 0.0);
    let back = (0..360).any(|_| {
        g.run(0.051);
        let body = g.app.world().get::<Body>(unit).unwrap();
        (at, yaw) = (body.at, body.yaw);
        // No corner of it is in the way of the other any more.
        let reach = body.half.z * yaw.cos().abs() + body.half.x * yaw.sin().abs();
        let clear = at.z - reach > -100.8;
        // The other comes after it whenever there is room.
        let mut them = g.app.world_mut().get_mut::<Body>(other).unwrap();
        let stands = at.z < -99.8 && (0.0..7.5).contains(&(them.at.x - at.x));
        them.velocity = if stands { Vec3::ZERO } else { Vec3::new(-5.0, 0.0, 0.0) };
        them.at.x += them.velocity.x * 0.05;
        clear
    });
    assert!(back && at.x < -6.0, "it stands at {at}, heading {yaw}");
}
