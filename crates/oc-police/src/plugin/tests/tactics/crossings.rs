//! Police cars that stopped in a junction. The one at the corner (100, -100) of the block; the player stands 95 m west of it.

use super::*;

/// In the junction, on the way straight on from the lane that comes from the west.
const MIDDLE: Vec2 = Vec2::new(95.0, -98.0);

impl Game {
    fn outline(&self, car: Entity) -> Plan {
        junction::outline(self.app.world().get::<Body>(car).unwrap())
    }
    fn shuts(&mut self, car: Entity) -> bool {
        let plan = self.outline(car);
        self.police().roads.junction(&plan)
    }
    fn is_out(&self, car: Entity) -> bool {
        self.app.world().get::<Unit>(car).unwrap().out
    }
    fn speed(&self, car: Entity) -> f32 {
        self.app.world().get::<Body>(car).unwrap().velocity.length()
    }
    fn looks(&mut self, forward: Vec3) {
        self.app.world_mut().insert_resource(View { eye: Vec3::new(0.0, 2.0, -97.0), forward });
    }
    /// A car of the hunt whose crew has just got out in the junction.
    fn left_in_the_junction(&mut self) -> Entity {
        let car = self.car_of_the_hunt(MIDDLE, PI / 2.0);
        self.run(1.5);
        self.gets_out(car);
        let world = self.app.world_mut();
        let mut unit = world.get_mut::<Unit>(car).unwrap();
        // They do not mind the way.
        (unit.speed, unit.park, unit.left_at) = (0.0, None, 100.0);
        unit.go = drive::Follower::default();
        *world.get_mut::<Motion>(car).unwrap() = Motion::Guided;
        let mut body = world.get_mut::<Body>(car).unwrap();
        (body.at, body.yaw, body.velocity) = (Vec3::new(MIDDLE.x, 0.0, MIDDLE.y), PI / 2.0, Vec3::ZERO);
        assert!(self.shuts(car));
        car
    }
}

#[test]
fn a_car_left_in_a_junction_is_driven_to_the_side_of_a_street() {
    let mut g = Game::hunt(1);
    // The player looks at it, so it cannot just be gone.
    g.looks(Vec3::X);
    let car = g.left_in_the_junction();
    let (mut seconds, mut at) = (0.0, g.outline(car).at);
    while g.shuts(car) || g.speed(car) > 0.1 {
        g.run(0.5);
        seconds += 0.5;
        let next = g.outline(car).at;
        assert!(next.distance(at) < 8.0, "it jumped from {at} to {next}");
        assert!(seconds < 25.0, "still at {next}");
        at = next;
    }
    assert!(at.distance(MIDDLE) > 10.0 && g.count::<Cop>() == 2, "at {at}");
    // Whoever drove goes back to the others.
    g.run(3.0);
    let world = g.app.world();
    let seat = world.get::<Vehicle>(car).unwrap().seats[0];
    assert!(seat.is_none() || !g.is_out(car));
}

/// In end-keys they were called back while the car stood across the pavement, and it waited for the second one there.
#[test]
fn nobody_is_called_back_to_a_car_that_somebody_drives_out_of_the_way() {
    let mut g = Game::hunt(1);
    g.looks(Vec3::X);
    let car = g.left_in_the_junction();
    // The player is too far off for them to go on foot.
    g.app.world_mut().get_mut::<Unit>(car).unwrap().left_at = 10.0;
    let mut seconds = 0.0;
    while g.is_out(car) {
        g.run(0.1);
        seconds += 0.1;
        assert!(seconds < 25.0, "nobody calls them at all");
    }
    assert!(!g.shuts(car), "called to {} after {seconds} s", g.outline(car).at);
}

#[test]
fn a_car_in_a_garden_is_not_out_of_the_way_yet() {
    let mut g = Game::hunt(1);
    let car = g.car_of_the_hunt(Vec2::new(0.0, -98.0), PI / 2.0);
    // The car is only there after a step.
    g.run(0.1);
    let is_out = |g: &mut Game, z: f32| {
        let look = move |police: Res<Police>, mut units: Query<(&Body, &mut Unit)>| {
            let (body, mut unit) = units.get_mut(car).unwrap();
            let plan = Plan { at: Vec2::new(0.0, z), ..junction::outline(body) };
            (unit.speed, unit.park) = (0.0, None);
            unit.go.set(crate::roads::Path::new([plan.at, Vec2::new(0.0, -98.0), Vec2::new(60.0, -98.0)]));
            // It did not get on.
            unit.go.pass();
            junction::is_out(&police, &mut unit, &plan, false)
        };
        g.app.world_mut().run_system_once(look).unwrap()
    };
    assert!(is_out(&mut g, -97.0) && !is_out(&mut g, -90.0));
}

#[test]
fn a_car_nobody_can_drive_out_of_a_junction_is_put_aside_only_while_nobody_looks() {
    for (forward, stays) in [(Vec3::X, true), (Vec3::Z, false)] {
        let mut g = Game::hunt(1);
        g.looks(forward);
        let car = g.left_in_the_junction();
        g.dazed();
        g.run(12.0);
        assert!(g.shuts(car));
        g.run(6.0);
        assert_eq!(g.shuts(car), stays, "at {}", g.outline(car).at);
        assert_eq!((g.count::<Unit>(), g.count::<Cop>()), (1, 2), "the police are as strong as before");
    }
}

#[test]
fn a_car_stays_in_a_junction_while_the_suspect_is_right_there() {
    let mut g = Game::hunt(1);
    let car = g.left_in_the_junction();
    g.dazed();
    g.place(g.me, Vec3::new(80.0, 0.0, -92.0));
    for _ in 0..20 {
        g.send(Spotted);
        g.run(1.0);
    }
    assert!(g.outline(car).at.distance(MIDDLE) < 0.1 && g.is_out(car));
}

#[test]
fn a_crew_that_looks_for_somebody_at_a_corner_stops_beside_the_street() {
    let mut g = Game::hunt(1);
    g.place(g.me, Vec3::new(0.0, 0.0, 60.0));
    let corner = Vec3::new(100.0, 0.0, -100.0);
    for _ in 0..5 {
        g.heard(corner);
        g.run(1.0);
    }
    let car = g.car_of_the_hunt(Vec2::new(0.0, -98.0), PI / 2.0);
    let mut seconds = 0;
    while !g.is_out(car) {
        g.heard(corner);
        g.run(1.0);
        seconds += 1;
        assert!(seconds < 45, "at {}", g.outline(car).at);
    }
    g.run(1.0);
    assert!(!g.shuts(car), "at {}", g.outline(car).at);
}

/// One such car stood in the city for six minutes with its crew aboard.
#[test]
fn a_crew_that_got_out_while_the_car_backed_off_drives_on_later() {
    let mut g = Game::hunt(1);
    let far = Vec3::new(0.0, 0.0, 98.0);
    g.place(g.me, far);
    let car = g.car_of_the_hunt(Vec2::new(-40.0, -98.0), PI / 2.0);
    g.heard(far);
    g.run(3.0);
    g.gets_out(car);
    g.app.world_mut().get_mut::<Unit>(car).unwrap().go.pass();
    let mut seconds = 0;
    while g.is_out(car) || g.speed(car) < 2.0 {
        g.heard(far);
        g.run(1.0);
        seconds += 1;
        assert!(seconds < 25, "it stands at {}", g.outline(car).at);
    }
}

/// A crew that goes back before whoever comes does not do so before the one they hunt.
#[test]
fn a_crew_makes_way_for_others_but_not_for_the_suspect() {
    let mut g = Game::hunt(1);
    let (at, nose) = (Vec2::new(14.0, -102.0), Vec2::X);
    let car = g.car_of_the_hunt(at, PI / 2.0);
    let other = g.make_car(Vec3::new(21.5, 0.0, -102.0), -PI / 2.0, 1);
    g.send(GetIn { who: g.me, car: other, seat: 0, force: true });
    g.run(0.1);
    let suspects = g.police().mark.as_ref().unwrap().car;
    assert_eq!(suspects, Some(other));
    let way = |g: &mut Game, suspects| units::nose_to_nose(&g.police(), car, at, nose, suspects);
    assert!(way(&mut g, None) && !way(&mut g, suspects));
}
