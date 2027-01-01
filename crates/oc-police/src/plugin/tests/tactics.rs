//! What the police do together, in the same made-up city.

mod crossings;

use super::*;
use crate::{
    chase::{self, Side},
    deals,
    describe::Look,
    perch::Step,
    plugin::tactics::{cars::box_in, described, torchlit},
    wants::{
        Appearance, ArmyFront, Clothes, Dog, HandsOff, HoldDoor, Kneels, Lenient, OutOfReach, PlainClothes, Room, Rooms, Shield, Shields,
        Tactical, TeamSmoke, Torch, Unseen,
    },
};
use bevy::ecs::system::RunSystemOnce;
use oc_contract::{Action, Pay, Wallet};
use std::f32::consts::PI;

impl Game {
    fn now(&self) -> f64 {
        self.app.world().resource::<Clock>().seconds
    }
    /// A hunt to which only those cars come that the test makes itself.
    fn hunt(stars: u8) -> Game {
        let mut g = Game::new(vec![]);
        g.police().next_try = f64::INFINITY;
        g.send(SetStars { stars });
        g.run(0.1);
        assert_eq!(g.stars(), stars);
        g
    }
    /// One more car of the hunt, with two officers.
    fn car_of_the_hunt(&mut self, at: Vec2, yaw: f32) -> Entity {
        let now = self.now();
        let make = move |mut commands: Commands, mut out: Out, mut police: ResMut<Police>| {
            let car = make_unit(&mut commands, &mut out, &mut police, at, yaw, Duty::Respond, 2, false, None, now);
            police.force.sent(now);
            car
        };
        self.app.world_mut().run_system_once(make).unwrap()
    }
    fn gets_out(&mut self, car: Entity) {
        let now = self.now();
        let mut unit = self.app.world_mut().get_mut::<Unit>(car).unwrap();
        (unit.out, unit.since) = (true, now);
    }
    /// Officers who see nothing and stay where they are, but for what they are led to.
    fn dazed(&mut self) {
        let world = self.app.world_mut();
        world.query::<&mut Cop>().iter_mut(world).for_each(|mut c| c.down_until = f64::INFINITY);
    }
    fn holder(&self) -> Option<Entity> {
        self.app.world().resource::<PlayerHeld>().by
    }
    fn dog(&mut self) -> Entity {
        let world = self.app.world_mut();
        world.query_filtered::<Entity, With<Dog>>().single(world).unwrap()
    }
    /// Four thin walls, each this far from the middle.
    fn fence(&mut self, at: Vec2, half: f32) {
        let wall = |off: Vec2, size: Vec3| Obb::new(Vec3::new(at.x + off.x, 1.5, at.y + off.y), size, 0.0, 0.0, Kind::Solid);
        let (long, high, thin) = (half * 2.0 + 0.1, 3.0, 0.1);
        let sides = [Vec2::X, -Vec2::X].map(|s| wall(s * half, Vec3::new(thin, high, long)));
        let ends = [Vec2::Y, -Vec2::Y].map(|s| wall(s * half, Vec3::new(long, high, thin)));
        self.app.world_mut().resource_mut::<Town>().solids = Arc::new(Solids::from_boxes([sides, ends].concat()));
    }
    /// The hunt goes on around there.
    fn heard(&mut self, at: Vec3) {
        let now = self.now();
        self.police().level.heard(at, now);
    }
    fn soldiers_fight(&mut self, at: Vec2, radius: f32) {
        self.app.world_mut().resource_mut::<ArmyFront>().0 = vec![(at, radius)];
    }
    /// The player drives a new car.
    fn drives(&mut self, at: Vec3, yaw: f32) -> Entity {
        let car = self.make_car(at, yaw, 1);
        self.send(GetIn { who: self.me, car, seat: 0, force: true });
        self.run(0.1);
        car
    }
    /// Cars (which, where, its yaw and its speed along that) do the same again and again, in plain sight, until the others know
    /// their sides. The cars of the police stand where they are.
    fn chase(&mut self, cars: &[(Entity, Vec2, f32, f32)]) {
        for i in 0..30 {
            if i % 10 == 0 {
                self.send(Spotted);
            }
            for &(car, at, yaw, speed) in cars {
                let way = crate::ahead(yaw) * speed;
                let mut body = self.app.world_mut().get_mut::<Body>(car).unwrap();
                (body.at, body.yaw, body.velocity) = (Vec3::new(at.x, 0.0, at.y), yaw, Vec3::new(way.x, 0.0, way.y));
                if let Some(mut unit) = self.app.world_mut().get_mut::<Unit>(car) {
                    unit.speed = 0.0;
                }
            }
            self.run(0.051);
        }
    }
    fn side(&mut self, car: Entity) -> Option<Side> {
        self.police().tactics.pack.side(car)
    }
    fn offered(&mut self) -> String {
        std::mem::take(&mut *self.app.world_mut().resource_mut::<Prompt>()).text
    }
    /// What was said and what hurt, in so many seconds.
    fn listen(&mut self, seconds: f32) -> (String, f32) {
        let (mut said, mut hurt) = (String::new(), 0.0);
        for _ in 0..(seconds / 0.05) as u32 {
            self.run(0.051);
            let world = self.app.world_mut();
            for s in world.resource_mut::<Messages<Say>>().drain() {
                said = said + &s.text + "\n";
            }
            hurt += world.resource_mut::<Messages<Hurt>>().drain().map(|h| h.amount).sum::<f32>();
        }
        (said, hurt)
    }
}

/// The player walked away along the pavement and stands 40 m further; the dog has come out of the car behind them.
fn followed_by_a_dog() -> Game {
    followed_past(&[])
}
/// The same with cars parked along the kerb there.
fn followed_past(parked: &[Vec3]) -> Game {
    let mut g = Game::hunt(2);
    parked.iter().for_each(|at| _ = g.make_car(*at, PI / 2.0, 1));
    let car = g.car_of_the_hunt(Vec2::new(0.0, -74.0), 0.0);
    g.run(0.1);
    g.gets_out(car);
    g.dazed();
    for i in 1..=40 {
        g.place(g.me, Vec3::new(i as f32, 0.0, -94.0));
        g.run(0.2);
    }
    assert_eq!(g.count::<Dog>(), 1, "one dog, once they were lost for a while");
    g
}

#[test]
fn a_dog_follows_the_trail_warns_and_holds_without_hurting_much() {
    let mut g = followed_by_a_dog();
    let mut said = String::new();
    for _ in 0..60 {
        if g.holder().is_none() {
            said += &g.listen(0.5).0;
        }
    }
    let world = g.app.world_mut();
    let dog = world.query_filtered::<Entity, With<Dog>>().single(world).unwrap();
    assert_eq!(g.holder(), Some(dog), "{said}");
    assert!(said.contains("let the dog go"), "{said}");
    let (_, hurt) = g.listen(4.0);
    assert!((1.0..12.0).contains(&hurt), "{hurt}");
    assert!(g.offered().contains("SHAKE OFF THE DOG"));
    // Shaken off, it leaves them alone for a while.
    for _ in 0..30 {
        g.app.world_mut().resource_mut::<Pressed>().just = vec![Action::Interact];
        g.run(0.051);
        g.app.world_mut().resource_mut::<Pressed>().just.clear();
        g.run(0.051);
    }
    assert_eq!(g.holder(), None);
    g.run(5.0);
    assert_eq!((g.holder(), g.count::<Dog>()), (None, 1));
}

/// The same, until it has them by the sleeve. Also the dog.
fn caught_by_a_dog() -> (Game, Entity) {
    let mut g = followed_by_a_dog();
    let dog = g.dog();
    for _ in 0..600 {
        if g.holder().is_none() {
            g.run(0.051);
        }
    }
    assert_eq!(g.holder(), Some(dog));
    (g, dog)
}

#[test]
fn a_dog_goes_round_parked_cars() {
    // Bumper to bumper between the police car and the pavement with the trail.
    let mut g = followed_past(&[-1.0, 3.2, 7.4, 11.6].map(|x| Vec3::new(x, 0.0, -85.5)));
    let mut said = String::new();
    for _ in 0..60 {
        if !said.contains("let the dog go") {
            said += &g.listen(0.5).0;
        }
    }
    assert!(said.contains("let the dog go") && !said.contains("lost the trail"), "{said}");
}

impl Game {
    /// What was said and what hurt before that is forgotten.
    fn press(&mut self, action: Action) {
        self.app.world_mut().resource_mut::<Pressed>().just = vec![action];
        self.listen(0.051);
        self.app.world_mut().resource_mut::<Pressed>().just.clear();
    }
}

#[test]
fn whoever_gives_up_to_the_dog_is_guarded_until_an_officer_comes() {
    let (mut g, _) = caught_by_a_dog();
    assert!(g.offered().contains("R  GIVE UP"));
    g.press(Action::Reload);
    let (_, hurt) = g.listen(5.0);
    assert_eq!((g.holder(), hurt, g.cuffed), (None, 0.0, 0));
    assert!(g.app.world().resource::<PlayerHeld>().hands_up);
    // A step or two does no harm.
    g.place(g.me, Vec3::new(41.5, 0.0, -94.0));
    g.run(2.0);
    assert_eq!(g.holder(), None);
    let world = g.app.world_mut();
    world.query::<&mut Cop>().iter_mut(world).for_each(|mut c| c.down_until = 0.0);
    for _ in 0..40 {
        if g.cuffed == 0 {
            g.run(0.5);
        }
    }
    assert_eq!(g.cuffed, 1);
}

#[test]
fn whoever_does_not_mean_it_has_the_dog_on_them_at_once_and_is_not_believed_again() {
    for trick in ["runs", "draws", "drives"] {
        let (mut g, dog) = caught_by_a_dog();
        let car = g.make_car(Vec3::new(43.0, 0.0, -94.0), PI, 1);
        g.press(Action::Reload);
        g.run(1.0);
        assert_eq!(g.holder(), None, "{trick}");
        match trick {
            "runs" => g.place(g.me, Vec3::new(40.0, 0.0, -98.0)),
            "draws" => g.app.world_mut().resource_mut::<Held>().weapon = "pistol".into(),
            _ => {
                g.send(GetIn { who: g.me, car, seat: 0, force: true });
                g.run(1.0);
                assert_eq!(g.holder(), None, "not through the door");
                g.send(GetOut { who: g.me, dive: false });
            }
        }
        let mut said = String::new();
        for _ in 0..40 {
            if g.holder().is_none() {
                said += &g.listen(0.051).0;
            }
        }
        assert_eq!(g.holder(), Some(dog), "{trick}: {said}");
        assert!(!said.contains("let the dog go"), "{trick}: {said}");
        g.offered();
        g.run(0.051);
        let offered = g.offered();
        assert!(offered.contains("SHAKE OFF THE DOG") && !offered.contains("GIVE UP"), "{trick}: {offered}");
        g.press(Action::Reload);
        g.run(0.2);
        assert_eq!(g.holder(), Some(dog), "{trick}");
        // It is over with the stars.
        g.send(ClearStars);
        g.run(0.2);
        assert_eq!(g.holder(), None);
    }
}

#[test]
fn where_no_officer_comes_the_dog_guards_for_a_while_and_then_they_leave() {
    let (mut g, _) = caught_by_a_dog();
    g.press(Action::Reload);
    let (said, hurt) = g.listen(18.0);
    assert!(!said.contains("Nobody comes") && hurt == 0.0, "{said}");
    assert!(g.listen(4.0).0.contains("Nobody comes"));
    let world = g.app.world_mut();
    let car = world.query_filtered::<Entity, With<Unit>>().single(world).unwrap();
    let back = |g: &mut Game| (g.run(0.5), g.app.world().get::<Unit>(car).is_none_or(|u| !u.out)).1;
    assert!((0..60).any(|_| back(&mut g)), "they stand round there for ever");
    assert_eq!(g.holder(), None);
}

#[test]
fn nobody_of_the_team_leads_the_dog() {
    let mut g = Game::hunt(4);
    g.police().helis = crate::heli::PER_HUNT;
    let crew = |g: &mut Game, x: f32| {
        let car = g.car_of_the_hunt(Vec2::new(x, -74.0), 0.0);
        g.run(0.1);
        g.gets_out(car);
        g.dazed();
    };
    crew(&mut g, 0.0);
    for i in 1..=40 {
        g.place(g.me, Vec3::new(i as f32, 0.0, -94.0));
        g.run(0.2);
    }
    assert_eq!((g.count::<Tactical>(), g.count::<Dog>()), (3, 0));
    crew(&mut g, 8.0);
    g.run(5.0);
    assert_eq!((g.count::<Tactical>(), g.count::<Dog>()), (3, 1));
}

#[test]
fn the_dog_never_bites_through_a_wall() {
    let mut g = followed_by_a_dog();
    let (dog, mut warned) = (g.dog(), false);
    for _ in 0..600 {
        warned = warned || g.listen(0.051).0.contains("let the dog go");
        if warned {
            break;
        }
    }
    assert!(warned);
    // A shed with thin walls round the player, and the dog outside, right behind the boards.
    g.fence(Vec2::new(40.0, -94.0), 1.5);
    for _ in 0..200 {
        g.place(g.me, Vec3::new(40.0, 0.0, -92.9));
        g.place(dog, Vec3::new(40.0, 0.0, -92.12));
        g.run(0.051);
        assert_eq!(g.holder(), None);
    }
}

#[test]
fn a_dog_comes_along_when_its_handler_sees_them_first() {
    let mut g = followed_by_a_dog();
    // On a post where nobody gets at them, so that the officers do not end it.
    let post = Obb::new(Vec3::new(41.0, 1.6, -94.0), Vec3::new(0.6, 3.2, 0.6), 0.0, 0.0, Kind::Solid);
    g.app.world_mut().resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(vec![post]));
    let up = Vec3::new(41.0, 3.2, -94.0);
    g.place(g.me, up);
    // The crew ran ahead and stands before it, farther from the dog than its leash is long.
    let world = g.app.world_mut();
    let crew: Vec<Entity> = world.query_filtered::<Entity, With<Cop>>().iter(world).collect();
    world.query::<&mut Cop>().iter_mut(world).for_each(|mut c| c.down_until = 0.0);
    for (i, who) in crew.iter().enumerate() {
        g.place(*who, Vec3::new(36.0, 0.0, -93.0 - i as f32 * 2.0));
    }
    g.heard(up);
    let mut said = String::new();
    for _ in 0..50 {
        if !said.contains("let the dog go") {
            said += &g.listen(0.5).0;
        }
    }
    assert!(said.contains("let the dog go") && !said.contains("lost the trail"), "{said}");
}

#[test]
fn a_dog_that_cannot_go_on_gives_up_and_so_does_its_crew() {
    let mut g = followed_by_a_dog();
    // Part of the way lies behind walls now, as if they had climbed over.
    g.fence(Vec2::new(20.0, -94.0), 3.0);
    let mut said = String::new();
    for _ in 0..80 {
        if !said.contains("lost the trail") {
            g.heard(Vec3::new(17.0, 0.0, -94.0));
            said += &g.listen(0.5).0;
        }
    }
    assert!(said.contains("lost the trail") && g.holder().is_none(), "{said}");
    let world = g.app.world_mut();
    let car = world.query_filtered::<Entity, With<Unit>>().single(world).unwrap();
    let back = |g: &mut Game| (g.run(0.5), g.app.world().get::<Unit>(car).is_none_or(|u| !u.out)).1;
    assert!((0..60).any(|_| back(&mut g)), "they look for the same trail for ever");
}

#[test]
fn a_dog_that_cannot_get_into_its_car_is_not_left_in_the_street() {
    let mut g = followed_by_a_dog();
    g.run(4.0);
    g.send(ClearStars);
    g.fence(Vec2::new(0.0, -74.0), 6.0);
    // The player is far away and looks elsewhere.
    g.place(g.me, Vec3::new(200.0, 0.0, -94.0));
    g.app.insert_resource(View { eye: Vec3::new(200.0, 2.0, -94.0), forward: Vec3::X });
    g.run(1.0);
    assert_eq!(g.count::<Dog>(), 1, "it tries to get in first");
    g.run(20.0);
    assert_eq!(g.count::<Dog>(), 0);
}

#[test]
fn a_dog_lets_go_of_somebody_who_was_taken_elsewhere() {
    let (mut g, dog) = caught_by_a_dog();
    let far = Vec3::new(40.0, 0.0, 60.0);
    g.place(g.me, far);
    g.run(0.2);
    assert_eq!(g.holder(), None);
    let at = g.app.world().get::<Body>(dog).unwrap().at;
    assert!(at.distance(far) > 100.0, "it came along to {at}");
}

#[test]
fn a_dog_that_was_shaken_off_is_let_go_again_only_after_a_warning() {
    let (mut g, _) = caught_by_a_dog();
    let mut said = String::new();
    // It lets go by itself, rests, and comes again.
    while g.holder().is_some() {
        g.run(0.051);
    }
    for _ in 0..60 {
        if g.holder().is_none() {
            let now = g.now();
            let world = g.app.world_mut();
            world.query::<&mut Unit>().iter_mut(world).for_each(|mut u| u.since = now);
            said += &g.listen(0.5).0;
        }
    }
    assert!(g.holder().is_some() && said.contains("let the dog go"), "{said}");
}

#[test]
fn a_car_takes_the_trail_from_the_dog() {
    let mut g = followed_by_a_dog();
    let car = g.make_car(Vec3::new(41.0, 0.0, -94.0), 0.0, 1);
    g.send(GetIn { who: g.me, car, seat: 0, force: true });
    g.run(0.1);
    g.app.world_mut().get_mut::<Body>(car).unwrap().at = Vec3::new(41.0, 0.0, 120.0);
    let (said, _) = g.listen(15.0);
    assert!(said.contains("lost the trail"), "{said}");
    assert_eq!(g.holder(), None);
}

/// The player went round the corner before an officer looked up, and somebody saw where to.
fn passer_by() -> (Game, Entity) {
    let mut g = Game::hunt(1);
    let officer = g.officer(Vec3::new(10.0, 0.0, -80.0), PI);
    g.app.world_mut().get_mut::<Cop>(officer).unwrap().down_until = 3.0;
    let witness = Game::put(&mut g.app, Role::Civilian, Vec3::new(25.0, 0.0, -90.0), 0.0);
    g.place(g.me, Vec3::new(20.0, 0.0, -94.0));
    g.run(2.5);
    // Round the corner and away, before the officer looks up.
    g.place(g.me, Vec3::new(0.0, 0.0, 400.0));
    (g, witness)
}

#[test]
fn a_passer_by_who_saw_more_than_the_police_points_the_way() {
    let (mut g, witness) = passer_by();
    let mut said = String::new();
    for _ in 0..30 {
        if !said.contains("that way") {
            said += &g.listen(0.5).0;
        }
    }
    assert!(said.contains("They ran that way!"), "{said}");
    assert_eq!(g.app.world().get::<Owner>(witness).unwrap().0, POLICE, "stands still for the officer");
    g.run(3.0);
    let lead = g.police().level.last_known().unwrap();
    assert!(lead.distance(Vec3::new(20.0, 0.0, -94.0)) < 1.0, "{lead}");
    assert_eq!(g.app.world().get::<Owner>(witness).unwrap().0, "people", "and may go on");
}

#[test]
fn a_witness_nobody_gets_to_is_left_out_and_the_next_one_is_asked() {
    let mut g = Game::hunt(1);
    let officer = g.officer(Vec3::new(10.0, 0.0, -80.0), PI);
    g.app.world_mut().get_mut::<Cop>(officer).unwrap().down_until = 3.0;
    let [near, far] = [16.0, 30.0].map(|x| Game::put(&mut g.app, Role::Civilian, Vec3::new(x, 0.0, -90.0), 0.0));
    g.place(g.me, Vec3::new(20.0, 0.0, -94.0));
    g.run(2.5);
    g.place(g.me, Vec3::new(0.0, 0.0, 400.0));
    let mut asked = vec![];
    for i in 0..70 {
        // The hunt goes on somewhere else, and for the first while the officer gets no nearer to anybody.
        g.heard(Vec3::new(10.0, 0.0, -60.0));
        if i < 38 {
            g.place(officer, Vec3::new(10.0, 0.0, -80.0));
        }
        g.run(0.5);
        let owner = |who| g.app.world().get::<Owner>(who).unwrap().0;
        asked.extend([near, far].into_iter().filter(|w| owner(*w) == POLICE));
    }
    asked.dedup();
    assert_eq!((g.stars(), asked), (1, vec![far]));
}

#[test]
fn the_second_car_is_a_plain_one_until_its_crew_gets_out_and_four_stars_bring_a_team() {
    let mut g = Game::hunt(2);
    let first = g.car_of_the_hunt(Vec2::new(60.0, -98.0), PI / 2.0);
    let second = g.car_of_the_hunt(Vec2::new(-60.0, 98.0), PI / 2.0);
    g.dazed();
    g.run(0.2);
    let siren = |g: &Game, car| g.app.world().get::<Vehicle>(car).unwrap().siren;
    assert_eq!((siren(&g, first), siren(&g, second)), (true, false));
    assert_eq!(g.count::<PlainClothes>(), 3, "the car and both officers");
    assert!(!g.app.world().get::<PlainClothes>(second).unwrap().shown);
    g.gets_out(second);
    g.run(0.1);
    assert!(g.app.world().get::<PlainClothes>(second).unwrap().shown);
    g.send(SetStars { stars: 4 });
    g.run(0.1);
    g.car_of_the_hunt(Vec2::new(98.0, 0.0), 0.0);
    g.run(0.1);
    g.car_of_the_hunt(Vec2::new(98.0, 40.0), 0.0);
    g.run(0.1);
    assert_eq!((g.count::<Tactical>(), g.count::<PlainClothes>()), (3, 3), "one of each in a hunt");
}

#[test]
fn an_officer_bandages_a_wounded_one() {
    let mut g = Game::new(vec![]);
    let wounded = g.officer(Vec3::new(0.0, 0.0, -80.0), 0.0);
    g.officer(Vec3::new(8.0, 0.0, -80.0), 0.0);
    g.officer(Vec3::new(16.0, 0.0, -80.0), 0.0);
    g.app.world_mut().entity_mut(wounded).insert(Health { now: 20.0, full: 100.0, armour: 0.0 });
    let mut knelt = 0;
    for _ in 0..28 {
        g.run(0.5);
        knelt = knelt.max(g.count::<Kneels>());
    }
    assert_eq!((knelt, g.count::<Kneels>()), (1, 0));
    let health = g.app.world().get::<Health>(wounded).unwrap().now;
    assert!((health - 60.0).abs() < 0.01, "{health}");
}

#[test]
fn a_tired_officer_who_is_alone_takes_money_or_does_not() {
    for takes in [true, false] {
        let mut g = Game::hunt(1);
        g.app.insert_resource(Wallet { cash: 1000, ..default() });
        g.officer(Vec3::new(0.0, 0.0, -87.0), PI);
        // Officer number one is tired at noon.
        assert!(deals::tired(1, 12.0));
        let price = deals::price(1);
        let offer = format!("OFFER ${price}");
        let offers = |g: &mut Game| (0..40).any(|_| (g.run(0.051), g.offered().contains(&offer)).1);
        assert!(offers(&mut g));
        let seed = (0..200).find(|s| deals::takes(Dice(*s).unit(), 1) == takes).unwrap();
        g.police().dice = Dice(seed);
        g.app.world_mut().resource_mut::<Pressed>().just = vec![Action::Reload];
        g.run(0.051);
        g.app.world_mut().resource_mut::<Pressed>().just.clear();
        let paid: Vec<i64> = g.app.world_mut().resource_mut::<Messages<Pay>>().drain().map(|p| p.amount).collect();
        assert_eq!(paid, if takes { vec![-price] } else { vec![] });
        g.offered();
        g.run(0.6);
        assert_eq!(g.stars() == 0, takes);
        assert!(!offers(&mut g), "one offer in a hunt");
    }
}

#[test]
fn nobody_pays_an_officer_without_having_read_the_price() {
    for shown in [false, true] {
        let mut g = Game::hunt(1);
        g.app.insert_resource(Wallet { cash: 1000, ..default() });
        g.officer(Vec3::new(0.0, 0.0, -87.0), PI);
        let price = deals::price(1);
        let offers = |g: &mut Game| (0..40).map(|_| (g.run(0.051), g.offered()).1).find(|text| text.contains("OFFER $"));
        let own = offers(&mut g).expect("tired at noon");
        g.police().dice = Dice((0..200).find(|s| deals::takes(Dice(*s).unit(), 1)).unwrap());
        let line = if shown { own } else { "E  TALK TO PELL".to_string() };
        let read = move |mut p: ResMut<Prompt>| p.was = Some([line.clone(), String::new()]);
        g.app.add_systems(Update, read.after(Phase::Input).before(Phase::Think));
        g.app.world_mut().resource_mut::<Pressed>().just = vec![Action::Reload];
        g.run(0.051);
        let paid: Vec<i64> = g.app.world_mut().resource_mut::<Messages<Pay>>().drain().map(|p| p.amount).collect();
        assert_eq!(paid, if shown { vec![-price] } else { vec![] });
    }
}

#[test]
fn giving_up_counts_unless_the_police_were_attacked() {
    for (hands_up, hostile, mild) in [(true, false, true), (false, false, false), (true, true, false)] {
        let mut g = Game::hunt(1);
        g.officer(Vec3::new(0.0, 0.0, -87.0), PI);
        g.police().hostile = hostile;
        g.police().surrender = hands_up;
        for _ in 0..60 {
            if g.cuffed == 0 {
                g.run(0.5);
            }
        }
        g.run(0.1);
        assert_eq!((g.cuffed, g.app.world().resource::<Lenient>().0), (1, mild), "{hands_up} {hostile}");
        // The bail is paid only some seconds later. It stays what it was if the stars go out before.
        g.send(ClearStars);
        g.run(1.0);
        assert_eq!((g.stars(), g.app.world().resource::<Lenient>().0), (0, mild), "{hands_up} {hostile}");
        g.send(Setback { arrested: true });
        g.run(0.2);
        assert!(!g.app.world().resource::<Lenient>().0, "{hands_up} {hostile}");
    }
}

#[test]
fn torches_come_out_at_night_and_light_whoever_is_in_the_beam() {
    let mut g = Game::new(vec![]);
    let officer = g.officer(Vec3::new(0.0, 0.0, -80.0), PI);
    g.run(0.1);
    assert_eq!(g.count::<Torch>(), 0);
    g.app.world_mut().resource_mut::<Clock>().hour = 23.0;
    g.run(0.1);
    assert_eq!(g.count::<Torch>(), 1);
    let mark = g.police().mark.clone().unwrap();
    let body = |z: f32, yaw: f32| Body { at: Vec3::new(0.0, 0.0, z), yaw, ..*g.app.world().get::<Body>(officer).unwrap() };
    assert_eq!(torchlit(&body(-80.0, PI), &mark, 1.0), 0.0);
    assert_eq!((torchlit(&body(-80.0, 0.0), &mark, 1.0), torchlit(&body(-60.0, PI), &mark, 1.0)), (1.0, 1.0));
}

#[test]
fn a_burning_lamp_on_a_gun_shows_the_player_to_an_officer_far_off_at_night() {
    let mut g = Game::new(vec![]);
    g.app.world_mut().resource_mut::<Clock>().hour = 23.0;
    // Farther than they see by night, nearer than by day.
    let post = Vec3::new(0.0, 0.0, -49.0);
    let officer = g.officer(post, PI);
    g.app.world_mut().get_mut::<Cop>(officer).unwrap().post = Some(flat(post));
    let sees = |g: &Game| g.app.world().get::<Cop>(officer).unwrap().eye.sees;
    g.run(0.3);
    assert!(!sees(&g));
    g.app.world_mut().entity_mut(g.me).insert(oc_contract::Shines);
    g.run(0.4);
    assert!(sees(&g));
}

#[test]
fn other_clothes_put_on_unseen_are_not_what_the_police_look_for() {
    let mut g = Game::hunt(1);
    g.officer(Vec3::new(0.0, 0.0, -70.0), PI);
    g.run(2.0);
    let known = |g: &mut Game| {
        let now = g.now();
        g.police().tactics.known(now)
    };
    let wears = |g: &mut Game, colour| {
        let clothes = Clothes { top: (colour, 0), legs: (colour, 0), ..Clothes::default() };
        g.app.world_mut().resource_mut::<Appearance>().0 = Some(clothes);
    };
    assert!(g.police().level.identified());
    // Under their eyes it does not help.
    wears(&mut g, 0xb8453a);
    g.run(0.2);
    assert!(known(&mut g));
    g.place(g.me, Vec3::new(0.0, 0.0, 400.0));
    g.run(0.5);
    wears(&mut g, 0x2f4f9a);
    g.run(0.1);
    assert!(!known(&mut g));
}

#[test]
fn soldiers_have_the_place_to_themselves_and_the_dog_goes_home() {
    let mut g = followed_by_a_dog();
    g.soldiers_fight(Vec2::new(40.0, -94.0), 20.0);
    // Nobody looks where the car stands.
    g.app.insert_resource(View { eye: Vec3::new(40.0, 2.0, -97.0), forward: Vec3::X });
    let mut left = false;
    for _ in 0..60 {
        g.heard(Vec3::new(40.0, 0.0, -94.0));
        g.run(0.5);
        assert_eq!(g.holder(), None);
        left = left || g.count::<Dog>() == 0;
    }
    assert!(left && g.stars() == 2 && g.count::<Dog>() == 0, "{} stars", g.stars());
}

#[test]
fn nobody_kneels_down_or_asks_around_where_soldiers_fight() {
    let mut g = Game::new(vec![]);
    let wounded = g.officer(Vec3::new(0.0, 0.0, -80.0), 0.0);
    g.officer(Vec3::new(8.0, 0.0, -80.0), 0.0);
    g.app.world_mut().entity_mut(wounded).insert(Health { now: 20.0, full: 100.0, armour: 0.0 });
    g.soldiers_fight(Vec2::new(0.0, -80.0), 60.0);
    for _ in 0..24 {
        g.run(0.5);
        assert_eq!(g.count::<Kneels>(), 0);
    }
    let (mut g, _) = passer_by();
    g.soldiers_fight(Vec2::new(20.0, -90.0), 60.0);
    let (said, _) = g.listen(15.0);
    assert!(!said.contains("that way"), "{said}");
}

#[test]
fn a_witness_whom_a_mission_took_meanwhile_stays_with_it() {
    let (mut g, witness) = passer_by();
    let owner = |g: &Game| g.app.world().get::<Owner>(witness).unwrap().0;
    for _ in 0..300 {
        if owner(&g) != POLICE {
            g.run(0.051);
        }
    }
    assert_eq!(owner(&g), POLICE);
    g.app.world_mut().entity_mut(witness).insert(Owner("missions"));
    g.run(12.0);
    assert_eq!(owner(&g), "missions");
}

#[test]
fn the_team_has_two_clouds_of_smoke_and_uses_none_among_soldiers() {
    for soldiers in [false, true] {
        let mut g = Game::hunt(4);
        // They look for the suspect in there, who long since dives in the lake.
        g.place(g.me, Vec3::new(-190.0, 0.0, 600.0));
        g.app.world_mut().resource_mut::<wants::Concealed>().under_water = true;
        let middle = Vec3::new(0.0, 0.0, -94.0);
        let place = Room { at: middle, radius: 10.0, doors: vec![Vec3::new(0.0, 0.0, -84.0)] };
        let car = g.car_of_the_hunt(Vec2::new(0.0, -70.0), 0.0);
        g.run(0.1);
        assert_eq!(g.count::<Tactical>(), 3, "the car and both officers");
        g.gets_out(car);
        g.run(1.0);
        if soldiers {
            g.soldiers_fight(Vec2::new(0.0, -94.0), 30.0);
        }
        let (mut said, mut thick) = (String::new(), 0);
        for _ in 0..3 {
            g.app.world_mut().resource_mut::<Rooms>().0.clear();
            let world = g.app.world_mut();
            for (i, mut body) in world.query_filtered::<&mut Body, With<Cop>>().iter_mut(world).enumerate() {
                body.at = Vec3::new(i as f32 * 2.0 - 1.0, 0.0, -76.0);
            }
            g.run(0.2);
            g.app.world_mut().resource_mut::<Rooms>().0.push(place.clone());
            for _ in 0..36 {
                g.heard(middle);
                let now = g.now();
                let mut unit = g.app.world_mut().get_mut::<Unit>(car).unwrap();
                (unit.out, unit.since) = (true, now);
                said += &g.listen(0.5).0;
                thick = thick.max(g.app.world().resource::<TeamSmoke>().0.len());
            }
        }
        let times = |text| said.matches(text).count();
        let right = if soldiers { (0, 0, 0) } else { (3, 2, 1) };
        assert_eq!((times("Go, go, go!"), times("Smoke in!"), thick), right, "{said}");
    }
}

#[test]
fn the_radio_never_calls_a_boat_a_car() {
    let says = |kind: Option<OffRoad>| {
        let mut g = Game::hunt(3);
        let ride = g.drives(Vec3::new(-85.0, 0.0, -98.0), 0.0);
        if let Some(kind) = kind {
            g.app.world_mut().entity_mut(ride).insert(kind);
        }
        g.run(0.1);
        let car = g.police().mark.as_ref().unwrap().look.clone();
        described(&Look { clothes: None, car })
    };
    assert!(says(None).is_some_and(|s| s.starts_with("Suspect drives a") && s.ends_with(" car.")));
    assert_eq!(says(Some(OffRoad::Boat)).as_deref(), Some("Suspect is in a boat."));
    assert_eq!([OffRoad::Aircraft, OffRoad::Horse].map(|kind| says(Some(kind))), [None, None]);
}

#[test]
fn a_car_beside_the_quay_never_boxes_in_through_the_water() {
    for (off, yaw, may) in [(1.0, PI / 4.0, false), (7.0, -PI / 4.0, true)] {
        let mut g = Game::hunt(2);
        let (lane, quay) = (oc_city::collide::QUAY - 4.0, oc_city::collide::QUAY);
        let suspect = g.drives(Vec3::new(lane, 0.0, 0.0), 0.0);
        let car = g.car_of_the_hunt(Vec2::new(quay - off, -12.0), yaw);
        g.run(0.1);
        g.chase(&[(suspect, Vec2::new(lane, 0.0), 0.0, 10.0), (car, Vec2::new(quay - off, -12.0), yaw, 0.0)]);
        assert_eq!(g.side(car), Some(Side::Behind));
        let ask = move |police: Res<Police>, town: Res<Town>, units: Query<(&Body, &Unit)>| {
            let (body, unit) = units.get(car).unwrap();
            box_in(&police, &town.solids, car, body, unit).is_some()
        };
        assert_eq!(g.app.world_mut().run_system_once(ask).unwrap(), may);
    }
}

#[test]
fn a_patrol_car_that_meets_a_driver_turns_round_and_stays_behind_them() {
    let mut g = Game::hunt(3);
    let suspect = g.drives(Vec3::new(-85.0, 0.0, -98.0), PI / 2.0);
    let car = g.car_of_the_hunt(Vec2::new(-25.0, -102.0), -PI / 2.0);
    g.run(0.1);
    g.app.world_mut().get_mut::<Body>(suspect).unwrap().velocity = Vec3::X * 8.0;
    g.app.world_mut().get_mut::<Unit>(car).unwrap().speed = 17.0;
    // Somebody tells them, and from then on it is their own eyes.
    g.send(Spotted);
    let from_behind = |g: &Game| {
        let at = |who| g.app.world().get::<Body>(who).unwrap().at.x;
        at(suspect) - at(car)
    };
    let (mut met, mut follows) = (false, 0);
    // Before the end of that road.
    for _ in 0..200 {
        g.run(0.1);
        let behind = from_behind(&g);
        let plan = |who| {
            let body = g.app.world().get::<Body>(who).unwrap();
            Plan { at: flat(body.at), yaw: body.yaw, half: Vec2::new(body.half.x, body.half.z) }
        };
        assert!(!crate::turn::overlap(&plan(car), &plan(suspect)), "{:?} touches {:?}", plan(car), plan(suspect));
        met |= behind > 0.0;
        follows += i32::from(met && (4.0..chase::NEAR).contains(&behind) && g.side(car) == Some(Side::Behind));
    }
    assert!(met && follows > 10, "{follows} times, at last {} m behind", from_behind(&g));
}

#[test]
fn nobody_shoots_at_a_burning_car_or_stays_beside_it() {
    let mut g = Game::hunt(3);
    let suspect = g.drives(Vec3::new(0.0, 0.0, -98.0), PI / 2.0);
    let car = g.car_of_the_hunt(Vec2::new(-9.0, -102.0), PI / 2.0);
    g.run(0.1);
    g.gets_out(car);
    g.send(Spotted);
    g.run(1.5);
    g.app.world_mut().get_mut::<Vehicle>(suspect).unwrap().on_fire = true;
    g.run(0.1);
    let shots = g.attacks;
    let mut said = String::new();
    for _ in 0..8 {
        g.send(Spotted);
        said += &g.listen(0.5).0;
    }
    assert_eq!(g.attacks, shots, "shots into a fire");
    assert!(said.contains(crate::officer::BURNS), "{said}");
    let world = g.app.world_mut();
    let near: Vec<f32> =
        world.query_filtered::<&Body, With<Cop>>().iter(world).map(|b| flat(b.at).distance(Vec2::new(0.0, -98.0))).collect();
    assert!(near.len() == 2 && near.iter().all(|d| *d > 10.5), "{near:?} m from it");
}

#[test]
fn a_patrol_car_turns_round_between_parked_cars_and_touches_neither_them_nor_somebody_on_foot() {
    let mut g = Game::hunt(3);
    // Both sides of the road are full.
    let places: Vec<Vec2> = (0..12).flat_map(|i| [-94.8, -105.2].map(|z| Vec2::new(-30.0 - 6.0 * i as f32, z))).collect();
    places.iter().for_each(|q| _ = g.make_car(Vec3::new(q.x, 0.0, q.y), PI / 2.0, 1));
    let stands = Vec2::new(-74.0, -96.7);
    Game::put(&mut g.app, Role::Civilian, Vec3::new(stands.x, 0.0, stands.y), 0.0);
    let suspect = g.drives(Vec3::new(-85.0, 0.0, -98.0), PI / 2.0);
    let car = g.car_of_the_hunt(Vec2::new(-25.0, -102.0), -PI / 2.0);
    g.run(0.1);
    g.app.world_mut().get_mut::<Body>(suspect).unwrap().velocity = Vec3::X * 8.0;
    g.app.world_mut().get_mut::<Unit>(car).unwrap().speed = 17.0;
    g.send(Spotted);
    let (mut steps, mut turned) = (0, false);
    for _ in 0..400 {
        g.run(0.051);
        let world = g.app.world();
        let (body, unit) = (world.get::<Body>(car).unwrap(), world.get::<Unit>(car).unwrap());
        let plan = Plan { at: flat(body.at), yaw: body.yaw, half: Vec2::new(body.half.x, body.half.z) };
        let near = places.iter().find(|q| crate::turn::overlap(&plan, &Plan { at: **q, yaw: PI / 2.0, ..plan }));
        assert!(near.is_none() && !plan.holds(stands, 0.2), "{plan:?} touches {near:?} or who stands at {stands}");
        turned = steps > 0 && !unit.go.turning();
        if turned {
            break;
        }
        steps += i32::from(unit.go.turning());
    }
    let yaw = g.app.world().get::<Body>(car).unwrap().yaw;
    assert!(turned && steps < 220 && yaw.sin() > 0.8, "after {steps} steps it heads along {yaw}");
}

#[test]
fn whoever_drove_out_of_sight_is_looked_for_further_along_the_road_and_not_on_foot() {
    let mut g = Game::hunt(3);
    let (from, east) = (Vec2::new(-60.0, -98.0), PI / 2.0);
    let suspect = g.drives(Vec3::new(from.x, 0.0, from.y), east);
    let car = g.car_of_the_hunt(Vec2::new(98.0, 40.0), 0.0);
    g.run(0.1);
    g.chase(&[(suspect, from, east, 11.0), (car, Vec2::new(98.0, 40.0), 0.0, 0.0)]);
    // They drive on until the word of others is old, and are gone.
    g.run(1.5);
    let mut body = g.app.world_mut().get_mut::<Body>(suspect).unwrap();
    (body.at, body.velocity) = (Vec3::new(0.0, 0.0, 400.0), Vec3::ZERO);
    g.run(3.0);
    let lead = g.police().level.last_known().unwrap().x;
    let unit = g.app.world().get::<Unit>(car).unwrap();
    assert!((8.0..70.0).contains(&(unit.goal.x - lead)) && !unit.out, "to {} after {lead}", unit.goal);
    // Nobody knows for ever where that must have brought them.
    g.run(14.0);
    assert!(g.police().tactics.pack.trail().is_none());
}

#[test]
fn only_a_driver_whom_a_crew_saw_leave_is_followed() {
    let from = Vec3::new(-60.0, 0.0, -98.0);
    for waits in [true, false] {
        let mut g = Game::new(vec![]);
        g.police().next_try = f64::INFINITY;
        let suspect = g.drives(from, PI / 2.0);
        g.send(SetStars { stars: 3 });
        g.run(0.1);
        let car = g.car_of_the_hunt(Vec2::new(60.0, -102.0), -PI / 2.0);
        let lead = |g: &mut Game| g.police().level.last_known().unwrap();
        if waits {
            for _ in 0..150 {
                if !g.police().level.identified() {
                    g.run(0.1);
                }
            }
            assert!(g.police().level.identified(), "the crew finds them where they were reported");
            g.app.world_mut().get_mut::<Body>(suspect).unwrap().velocity = Vec3::X * 11.0;
            g.run(3.0);
            let (lead, goal) = (lead(&mut g), g.app.world().get::<Unit>(car).unwrap().goal);
            assert!(lead.x > from.x + 15.0 && goal.x > from.x + 10.0, "last known at {lead}, the car goes to {goal}");
            continue;
        }
        // Gone before anybody came: nobody can know where to.
        g.place(suspect, Vec3::new(0.0, 0.0, 300.0));
        g.run(12.0);
        assert!(lead(&mut g).distance(from) < 1.0 && g.police().tactics.pack.trail().is_none());
        let at = g.app.world().get::<Body>(car).unwrap().at;
        assert!(at.distance(from) < 35.0, "they look where the call was from, not at {at}");
        g.run(60.0);
        assert_eq!(g.stars(), 0, "and lose them");
    }
}

#[test]
fn whoever_goes_backwards_is_followed_from_the_other_side_and_soldiers_are_left_to_it() {
    let mut g = Game::hunt(2);
    let suspect = g.drives(Vec3::ZERO, 0.0);
    let cars = [Vec2::new(0.0, 12.0), Vec2::new(0.0, -12.0)].map(|at| (g.car_of_the_hunt(at, 0.0), at, 0.0, 0.0));
    g.run(0.1);
    let sides = |g: &mut Game| cars.map(|c| g.side(c.0));
    g.chase(&[(suspect, Vec2::ZERO, 0.0, 8.0), cars[0], cars[1]]);
    assert_eq!(sides(&mut g), [Some(Side::Left), Some(Side::Behind)]);
    g.chase(&[(suspect, Vec2::ZERO, 0.0, -8.0), cars[0], cars[1]]);
    assert_eq!(sides(&mut g), [Some(Side::Behind), Some(Side::Left)]);
    g.soldiers_fight(Vec2::ZERO, 10.0);
    g.chase(&[(suspect, Vec2::ZERO, 0.0, 8.0), cars[0], cars[1]]);
    assert_eq!(sides(&mut g), [None, None]);
}

/// The player stands in the middle of a block with this height and half width, and a crew has come for them.
fn up_there(high: f32, half: f32) -> Game {
    let mut g = Game::hunt(2);
    let block = Obb::new(Vec3::new(0.0, high / 2.0, -94.0), Vec3::new(half * 2.0, high, half * 2.0), 0.0, 0.0, Kind::Solid);
    g.app.world_mut().resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(vec![block]));
    g.place(g.me, Vec3::new(0.0, high, -94.0));
    let car = g.car_of_the_hunt(Vec2::new(0.0, -80.0), 0.0);
    g.run(0.1);
    g.gets_out(car);
    g
}
impl Game {
    /// Runs until the police do that about somebody out of reach, and returns what was said.
    fn until(&mut self, step: Step) -> String {
        let mut said = String::new();
        for _ in 0..90 {
            if self.police().perch.now() != step {
                said += &self.listen(0.5).0;
            }
        }
        assert_eq!(self.police().perch.now(), step, "{said}");
        said
    }
    fn stunner(&self) -> bool {
        self.app.world().resource::<OutOfReach>().0
    }
}

#[test]
fn who_stays_out_of_reach_is_for_the_stunner_after_the_orders() {
    let mut g = up_there(1.96, 1.0);
    g.run(5.0);
    assert!(!g.stunner(), "orders first");
    assert!(g.until(Step::Stun).contains("Get on the ground!"));
    g.run(3.0);
    assert!(g.stunner());
    let world = g.app.world_mut();
    let far: Vec<f32> =
        world.query_filtered::<&Body, With<Cop>>().iter(world).map(|b| flat(b.at).distance(Vec2::new(0.0, -94.0))).collect();
    assert!(far.len() == 2 && far.iter().all(|d| (3.3..6.3).contains(d)), "they stand back for a clear line: {far:?}");
    // Combat shoots, and the player falls off.
    g.place(g.me, Vec3::new(0.0, 0.0, -90.0));
    g.run(10.0);
    assert_eq!((g.cuffed, g.attacks, g.stunner()), (1, 0, false));
}

#[test]
fn nobody_puts_handcuffs_on_somebody_who_still_falls() {
    // Hardly up at all: everybody gets at them.
    let mut g = up_there(0.1, 0.1);
    let me = g.me;
    let lies = |g: &mut Game, velocity: Vec3| {
        let world = g.app.world_mut();
        *world.get_mut::<Act>(me).unwrap() = Act::Limp;
        world.get_mut::<Body>(me).unwrap().velocity = velocity;
        g.run(0.051);
        g.police().arrest.is_some()
    };
    assert!(!(0..400).any(|_| lies(&mut g, Vec3::new(1.5, 0.0, 0.0))), "they roll");
    assert!((0..200).any(|_| lies(&mut g, Vec3::ZERO)), "and then lie still");
}

#[test]
fn two_officers_go_right_up_to_somebody_and_the_others_leave_them_room() {
    let mut g = up_there(0.1, 0.1);
    let second = g.car_of_the_hunt(Vec2::new(8.0, -80.0), 0.0);
    g.run(0.1);
    g.gets_out(second);
    g.police().no_grab_until = f64::INFINITY;
    g.run(20.0);
    let middle = Vec2::new(0.0, -94.0);
    let world = g.app.world_mut();
    let mut far: Vec<f32> = world.query_filtered::<&Body, With<Cop>>().iter(world).map(|b| flat(b.at).distance(middle)).collect();
    far.sort_by(f32::total_cmp);
    assert!(far.len() == 4 && far[1] < 2.2 && far[2] > 2.0, "{far:?}");
}

#[test]
fn one_officer_climbs_where_the_wall_is_low_enough() {
    let mut g = up_there(1.5, 1.0);
    g.until(Step::Climb);
    let mut jumps = vec![];
    for _ in 0..150 {
        if jumps.is_empty() {
            g.run(0.051);
            let world = g.app.world_mut();
            jumps = world.query_filtered::<(Entity, &Walk), With<Cop>>().iter(world).filter(|c| c.1.jump).map(|c| c.0).collect();
        }
    }
    assert_eq!(jumps.len(), 1, "one, and the others keep watch");
    // Core brings them up.
    g.place(jumps[0], Vec3::new(0.7, 1.5, -94.0));
    g.run(6.0);
    assert_eq!((g.cuffed, g.attacks), (1, 0));
}

#[test]
fn too_high_up_they_ask_for_help_once_and_it_costs_no_star() {
    let mut g = up_there(3.2, 0.3);
    let mut said = g.until(Step::Wait);
    said += &g.listen(40.0).0;
    assert_eq!(said.matches("out of reach").count(), 1, "{said}");
    assert_eq!((g.stars(), g.attacks, g.cuffed), (2, 0, 0));
}

#[test]
fn nobody_on_the_ground_holds_somebody_on_a_box_of_two_metres() {
    // So narrow that an officer stands right below them.
    let mut g = up_there(1.96, 0.3);
    let said = g.until(Step::Wait);
    assert!(said.contains("Get on the ground!") && !said.contains("Hands behind your back!"), "{said}");
    assert_eq!((g.stars(), g.attacks, g.cuffed), (2, 0, 0));
}

#[test]
fn from_the_ground_they_hold_somebody_on_a_step_or_a_car() {
    for high in [0.15, 0.7, 1.49] {
        let mut g = up_there(high, 0.3);
        for _ in 0..40 {
            if g.cuffed == 0 {
                g.run(0.5);
            }
        }
        assert_eq!((g.cuffed, g.attacks, g.stars()), (1, 0, 2), "{high} m up");
    }
}

#[test]
fn whoever_gives_up_on_a_box_is_told_to_come_down_and_arrested_below_without_a_shot() {
    let mut g = up_there(1.96, 1.0);
    g.until(Step::Stun);
    g.run(0.1);
    assert!(g.stunner());
    g.police().surrender = true;
    g.run(0.1);
    assert!(!g.stunner(), "at raised hands");
    let (said, _) = g.listen(12.0);
    assert!(said.contains("Come down slowly!"), "{said}");
    // They run off the edge, which would get anybody else shot at.
    g.app.world_mut().resource_mut::<Pressed>().step = Vec2::Y;
    for i in 1..=20 {
        let far = i as f32 * 0.2;
        let mut body = g.app.world_mut().get_mut::<Body>(g.me).unwrap();
        body.at = Vec3::new(0.0, (1.96 - (far - 1.2).max(0.0) * 1.5).max(0.0), -94.0 + far);
        body.velocity = Vec3::Z * 4.0;
        g.run(0.051);
        assert!(!g.stunner() && g.police().mark.as_ref().unwrap().gave_up, "after {far} m");
    }
    g.app.world_mut().resource_mut::<Pressed>().step = Vec2::ZERO;
    g.app.world_mut().get_mut::<Body>(g.me).unwrap().velocity = Vec3::ZERO;
    for _ in 0..40 {
        if g.cuffed == 0 {
            g.run(0.5);
        }
    }
    g.run(0.1);
    assert_eq!((g.cuffed, g.attacks, g.stars()), (1, 0, 2));
    assert!(g.app.world().resource::<Lenient>().0, "they gave up");
}

#[test]
fn whoever_only_says_they_come_down_and_runs_or_aims_has_not_given_up() {
    for aims in [false, true] {
        let mut g = up_there(1.96, 1.0);
        g.until(Step::Stun);
        g.police().surrender = true;
        g.run(0.1);
        g.app.world_mut().resource_mut::<Pressed>().step = Vec2::Y;
        g.run(0.1);
        let gave_up = |g: &mut Game| g.police().mark.as_ref().unwrap().gave_up;
        assert!(gave_up(&mut g));
        if aims {
            g.app.world_mut().resource_mut::<Pressed>().down = vec![Action::Aim];
        } else {
            g.place(g.me, Vec3::new(7.0, 0.0, -94.0));
        }
        g.run(0.1);
        assert!(!gave_up(&mut g), "aims: {aims}");
    }
}

#[test]
fn an_officer_on_the_same_box_holds_them() {
    let mut g = up_there(1.96, 1.0);
    g.run(5.0);
    assert_eq!(g.cuffed, 0, "not from below");
    let world = g.app.world_mut();
    let one = world.query_filtered::<Entity, (With<Cop>, Without<Seated>)>().iter(world).next().expect("they got out");
    g.place(one, Vec3::new(0.7, 1.96, -94.0));
    g.run(6.0);
    assert_eq!((g.cuffed, g.attacks), (1, 0));
}

#[test]
fn a_play_script_can_keep_their_hands_off_and_it_costs_no_star() {
    let mut g = up_there(0.1, 0.1);
    g.app.world_mut().resource_mut::<HandsOff>().0 = true;
    let (said, _) = g.listen(15.0);
    assert!(said.contains("Get on the ground!") && !said.contains("Hands behind your back!"), "{said}");
    assert_eq!((g.stars(), g.attacks, g.cuffed), (2, 0, 0));
    g.app.world_mut().resource_mut::<HandsOff>().0 = false;
    g.run(8.0);
    assert_eq!(g.cuffed, 1, "and afterwards all is as ever");
}

#[test]
fn nor_do_they_pull_the_player_out_of_a_car_then() {
    let mut g = up_there(0.1, 0.1);
    let car = g.make_car(Vec3::new(0.0, 0.0, -94.0), 0.0, 0);
    g.send(GetIn { who: g.me, car, seat: 0, force: true });
    g.app.world_mut().resource_mut::<HandsOff>().0 = true;
    g.run(15.0);
    assert!(g.app.world().get::<Seated>(g.me).is_some());
    g.app.world_mut().resource_mut::<HandsOff>().0 = false;
    g.run(8.0);
    assert!(g.app.world().get::<Seated>(g.me).is_none(), "and afterwards all is as ever");
}

#[test]
fn a_play_script_can_hide_the_player_from_everybody_but_the_dog() {
    let mut g = Game::hunt(2);
    g.app.world_mut().resource_mut::<Unseen>().0 = true;
    let car = g.car_of_the_hunt(Vec2::new(0.0, -74.0), 0.0);
    g.run(0.1);
    g.gets_out(car);
    // Along an open street, before everybody's eyes.
    let mut said = String::new();
    for i in 1..=40 {
        g.place(g.me, Vec3::new(i as f32, 0.0, -94.0));
        said += &g.listen(0.2).0;
    }
    assert_eq!(g.count::<Dog>(), 1, "{said}");
    for _ in 0..60 {
        if g.holder().is_none() {
            said += &g.listen(0.5).0;
        }
    }
    assert!(g.holder().is_some() && said.contains("let the dog go"), "{said}");
    assert!(!said.contains("Get on the ground!") && !g.app.world().resource::<Wanted>().seen, "{said}");
    g.app.world_mut().resource_mut::<Unseen>().0 = false;
    g.run(3.0);
    assert!(g.app.world().resource::<Wanted>().seen, "and afterwards all is as ever");
}

#[test]
fn whoever_stands_still_between_a_wall_and_a_bin_is_arrested_after_a_few_orders() {
    let mut g = Game::hunt(2);
    let block = |at: Vec3, size: Vec3| Obb::new(at.with_y(size.y / 2.0), size, 0.0, 0.0, Kind::Solid);
    let house = block(Vec3::new(0.0, 0.0, -97.0), Vec3::new(30.0, 9.0, 3.0));
    let bin = block(Vec3::new(2.75, 0.0, -93.4), Vec3::new(4.0, 1.96, 1.9));
    g.app.world_mut().resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(vec![house, bin]));
    let crews = [0.0, 8.0].map(|x| g.car_of_the_hunt(Vec2::new(x, -80.0), 0.0));
    g.run(0.1);
    crews.iter().for_each(|c| g.gets_out(*c));
    let mut said = String::new();
    for _ in 0..40 {
        if g.cuffed == 0 {
            said += &g.listen(0.5).0;
        }
    }
    assert_eq!((g.cuffed, g.attacks, g.stars()), (1, 0, 2), "{said}");
    let orders = said.matches("Get on the ground!").count();
    assert!((1..=6).contains(&orders), "{orders} times: {said}");
}

#[test]
fn a_robber_who_runs_is_soon_arrested_and_the_player_gets_no_orders() {
    let mut g = Game::new(vec![]);
    g.app.insert_resource(wants::Rehearsal { answer: Some(Answer::Complies), outcome: Some(Outcome::Arrest), ..Default::default() });
    let car = g.car_of_the_hunt(Vec2::new(0.0, -74.0), 0.0);
    g.run(0.1);
    let robber = Game::put(&mut g.app, Role::Criminal, Vec3::new(0.0, 0.0, -86.0), 0.0);
    let witness = Game::put(&mut g.app, Role::Civilian, Vec3::new(-20.0, 0.0, -90.0), 0.0);
    let crime = g.crime(CrimeKind::Robbery, robber);
    g.send(Report { who: witness, crime, calls_in_seconds: 0.0 });
    g.run(0.3);
    g.gets_out(car);
    let mut lines = vec![];
    for _ in 0..600 {
        let world = g.app.world_mut();
        if world.get::<Owner>(robber).unwrap().0 != POLICE {
            // Nearly as fast as an officer.
            *world.get_mut::<Walk>(robber).unwrap() = Walk { way: Vec2::X, speed: 3.6, ..Walk::default() };
        }
        g.run(0.051);
        lines.extend(g.app.world_mut().resource_mut::<Messages<Say>>().drain().filter(|s| s.who == "Officer"));
    }
    assert_eq!((g.arrested, g.attacks, g.stars()), (1, 0, 0), "{lines:?}");
    // Each thing once, and it says to whom.
    assert!((1..=4).contains(&lines.len()), "{lines:?}");
    assert!(lines.iter().all(|l| l.kind == Spoken::Street && l.text.starts_with("[To a crook] ")), "{lines:?}");
}

/// A police car with its front doors as core tells of them, its nose to the player, and one officer of its crew beside it.
fn at_the_car(stars: u8, armed: bool) -> (Game, Entity, Entity) {
    let mut g = Game::new(vec![]);
    g.police().next_try = f64::INFINITY;
    if armed {
        *g.app.world_mut().resource_mut::<Held>() = Held { weapon: "pistol".into(), aiming: true, ..Held::default() };
    }
    let car = g.make_car(Vec3::new(0.0, 0.0, -76.0), std::f32::consts::PI, 0);
    let door = |side: f32| Some(Shield { hinge: Vec2::new(0.86 * side, 0.95), edge: Vec2::new(1.85 * side, 0.5) });
    g.app.world_mut().entity_mut(car).insert(Shields([door(-1.0), door(1.0)]));
    g.app.world_mut().get_mut::<Vehicle>(car).unwrap().keeper = Keeper::Police;
    let officer = g.officer(Vec3::new(2.2, 0.0, -74.5), std::f32::consts::PI);
    g.send(SetStars { stars });
    (g, car, officer)
}

#[test]
fn from_three_stars_on_an_officer_goes_down_behind_the_open_door_and_comes_up_to_fire() {
    let (mut g, car, officer) = at_the_car(3, true);
    let (mut held, mut low, mut high, mut spots) = (0, 0, 0, vec![]);
    for i in 0..300 {
        g.run(0.051);
        let world = g.app.world_mut();
        let asked: Vec<_> = world.resource_mut::<Messages<HoldDoor>>().drain().collect();
        assert!(asked.iter().all(|h| h.car == car && h.side == 1), "the door on their side: {asked:?}");
        held += asked.len();
        if world.get::<Kneels>(officer).is_some() {
            low += 1;
        } else if i > 90 {
            high += 1;
        }
        if i > 90 {
            spots.push(flat(world.get::<Body>(officer).unwrap().at));
        }
    }
    assert!(held > 200, "the door stays open: {held}");
    assert!(low > 60 && high > 100, "down {low}, up {high}");
    assert!(g.attacks > 5 && g.shooters.iter().all(|s| *s == officer), "{} shots", g.attacks);
    // Beside the car, behind the door, and no step nearer.
    let strays: Vec<_> = spots.iter().enumerate().filter(|(_, s)| !(s.x.abs() > 1.2 && s.x.abs() < 2.2 && s.y > -77.0)).collect();
    assert!(strays.is_empty(), "{strays:?}");
}

#[test]
fn at_two_stars_or_when_the_hands_go_up_nobody_hides_behind_a_door() {
    let (mut g, _, officer) = at_the_car(2, true);
    let mut down = 0;
    for _ in 0..200 {
        g.run(0.051);
        down += usize::from(g.app.world().get::<Kneels>(officer).is_some());
    }
    assert_eq!((down, g.app.world_mut().resource_mut::<Messages<HoldDoor>>().drain().count()), (0, 0));
    // Alone and nobody threatens: they come and use the cuffs, however many stars.
    let (mut g, ..) = at_the_car(4, false);
    g.run(25.0);
    assert_eq!(g.cuffed, 1);
}

/// Who went up with a lift is followed: they call it, step in when it opens, are let out up there, and come down when it is over.
#[test]
fn they_take_the_lift_after_somebody() {
    use crate::wants::{Lift, Lifts, Rides, Stop};
    let stop = |y: f32| Stop {
        cabin: Vec3::new(0.0, y, -76.0),
        before: Vec3::new(0.0, y, -78.0),
        street: None,
        hall: (Vec2::new(-5.0, -80.0), Vec2::new(5.0, -75.0)),
    };
    let mut g = Game::hunt(2);
    g.app.insert_resource(HandsOff(true));
    g.app.insert_resource(Lifts(vec![Lift { stops: vec![stop(0.0), stop(20.0)], at: 0, open: None }]));
    let roof = Obb::new(Vec3::new(0.0, 19.5, -82.0), Vec3::new(30.0, 1.0, 30.0), 0.0, 0.0, Kind::Solid);
    g.app.world_mut().resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(vec![roof]));
    g.place(g.me, Vec3::new(3.0, 20.0, -82.0));
    let car = g.car_of_the_hunt(Vec2::new(0.0, -92.0), 0.0);
    g.run(0.1);
    g.gets_out(car);
    let feet = |g: &mut Game| -> Vec<(Entity, Vec3)> {
        let world = g.app.world_mut();
        world.query_filtered::<(Entity, &Body), With<Cop>>().iter(world).map(|(e, b)| (e, b.at)).collect()
    };
    let rides = |g: &mut Game| -> Vec<Rides> {
        let world = g.app.world_mut();
        world.query::<&Rides>().iter(world).copied().collect()
    };
    let me = g.me;
    let seen = |g: &mut Game| {
        g.send(SetStars { stars: 2 });
        g.send(Spotted);
        g.app.world_mut().get_mut::<Body>(me).unwrap().velocity = Vec3::ZERO;
    };
    for _ in 0..30 {
        seen(&mut g);
        g.run(0.5);
    }
    assert_eq!(rides(&mut g), vec![Rides { lift: 0, from: 0, to: 1 }; 2]);
    let at = feet(&mut g);
    assert!(at.iter().all(|f| flat(f.1).distance(Vec2::new(0.0, -78.0)) < 2.0), "before its door: {at:?}");
    g.app.world_mut().resource_mut::<Lifts>().0[0].open = Some(0);
    for _ in 0..10 {
        seen(&mut g);
        g.run(0.5);
    }
    let at = feet(&mut g);
    assert!(at.iter().all(|f| flat(f.1).distance(Vec2::new(0.0, -76.0)) < 0.9), "in it: {at:?}");
    // Core lets it go.
    g.app.world_mut().resource_mut::<Lifts>().0[0].open = Some(1);
    for (who, at) in at {
        g.place(who, at + Vec3::Y * 20.0);
    }
    seen(&mut g);
    g.run(6.0);
    let at = feet(&mut g);
    assert!(at.iter().any(|f| f.1.distance(Vec3::new(3.0, 20.0, -82.0)) < 4.0), "out after the suspect: {at:?}");
    assert!(rides(&mut g).is_empty());
    g.send(ClearStars);
    g.place(me, Vec3::new(60.0, 0.0, -94.0));
    g.run(1.0);
    assert_eq!(rides(&mut g), vec![Rides { lift: 0, from: 1, to: 0 }; 2], "down again");
}
