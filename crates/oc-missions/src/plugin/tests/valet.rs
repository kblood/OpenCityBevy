//! Somebody brings one of the player's own cars, with a stand-in for the economy that sets it down.

use super::*;
use crate::phone::{VALET, VALET_FEE};
use oc_city::outland;

#[derive(Resource, Default)]
struct Garage {
    refuses: bool,
    asked: Vec<FetchCar>,
    car: Option<Entity>,
}

fn garage(
    mut commands: Commands,
    mut garage: ResMut<Garage>,
    mut asked: MessageReader<FetchCar>,
    mut make: MessageWriter<MakeCar>,
    mut fetched: MessageWriter<CarFetched>,
) {
    for f in asked.read() {
        garage.asked.push(*f);
        let body = (!garage.refuses).then(|| commands.spawn_empty().id());
        if let Some(entity) = body {
            let (owner, motion) = if f.driven { (MISSIONS, Motion::Free) } else { ("economy", Motion::Still) };
            make.write(MakeCar {
                entity,
                owner,
                model: "mote_hatch".into(),
                paint: 1,
                keeper: Keeper::Player,
                at: f.at,
                yaw: f.yaw,
                motion,
            });
            garage.car = body;
        }
        fetched.write(CarFetched { car: f.car, body });
    }
}

impl Game {
    fn with_car(job: &str, stands: Stands) -> Game {
        let mut game = Game::with(job);
        game.app.init_resource::<Garage>().add_systems(Update, garage.in_set(Phase::React));
        game.app.insert_resource(OwnCars(vec![OwnCar { id: 3, name: "Mote Hatch".into(), stands }]));
        game.put(game.hero, -60.0, -7.0);
        game.wait(0.1);
        game
    }
    /// Contacts, the one after Ada, and the first car.
    fn calls_for_it(&mut self) {
        self.press(&[Action::Phone, Action::Accept, Action::Down, Action::Accept]);
        assert_eq!(self.res::<Menu>().title, format!("{VALET} - bring me"));
        self.press(&[Action::Accept]);
    }
    fn car(&self) -> Entity {
        self.res::<Garage>().car.expect("a car")
    }
    fn whose(&self) -> &'static str {
        self.app.world().get::<Owner>(self.car()).expect("it is still there").0
    }
}
const FAR: Stands = Stands::At(Vec2::new(100.0, 110.0));

#[test]
fn the_players_car_is_driven_up_and_left_at_the_kerb() {
    let mut game = Game::with_car(JOB, FAR);
    let hero = game.hero;
    game.calls_for_it();
    game.wait(0.1);
    assert!(game.told("Ivo Dunnet is on the way with your Mote Hatch"), "{:?}", game.res::<Log>().told);
    let from = game.res::<Garage>().asked[0];
    assert!(from.driven && flat(from.at).distance(game.at(hero)) > 60.0, "out of sight: {}", from.at);
    game.wait(5.0);
    assert!(game.res::<Log>().paid.is_empty() && game.res::<Blips>().0.contains_key("missions/valet"));
    assert_eq!((game.whose(), game.ours()), (MISSIONS, 2), "the car and somebody at its wheel");
    assert!(game.until(120.0, |g| g.told("has parked your Mote Hatch")), "it stands at {}", game.at(game.car()));
    game.wait(0.3);
    let at = game.at(game.car());
    assert!(at.distance(game.at(hero)) < 20.0, "{at}");
    assert_eq!((game.whose(), game.res::<Log>().paid.as_slice()), ("core", &[-VALET_FEE][..]), "paid once, and the player's again");
    // Whoever drove it goes, and the car stays however far away the player is.
    game.put(hero, 7.0, 200.0);
    game.wait(5.0);
    assert_eq!((game.ours(), game.whose()), (0, "core"));
    assert!(game.res::<Desk>().valet.is_none() && game.at(game.car()).distance(at) < 1.0);
}

#[test]
fn where_no_road_goes_it_is_set_down_out_of_sight() {
    let mut game = Game::with_car(JOB, FAR);
    game.put(game.hero, 300.0, 300.0);
    game.wait(0.1);
    game.calls_for_it();
    game.wait(0.3);
    assert!(game.told("Ivo Dunnet has left your Mote Hatch near you"), "{:?}", game.res::<Log>().told);
    let f = game.res::<Garage>().asked[0];
    assert!(!f.driven && (20.0..70.0).contains(&flat(f.at).distance(Vec2::new(300.0, 300.0))), "{}", f.at);
    assert_eq!((game.whose(), game.ours()), ("economy", 0));
    assert_eq!(game.res::<Log>().paid, [-VALET_FEE]);
}

#[test]
fn the_page_says_why_nobody_can_bring_it() {
    type Set = fn(&mut Game);
    let cases: [(Stands, Set, &str); 7] = [
        (Stands::Towed, |_| {}, "It is in the tow lot. They want their money first."),
        (Stands::Wrecked, |_| {}, "It is a wreck. There is nothing left to bring."),
        (Stands::At(Vec2::new(-50.0, -7.0)), |_| {}, "It is just round the corner."),
        (FAR, |g| g.app.world_mut().resource_mut::<Wallet>().cash = 10, "That is $60, and you do not have it."),
        (FAR, |g| g.app.world_mut().resource_mut::<Wanted>().stars = 1, "Not with the police after you. Lose them first."),
        (FAR, |g| g.put(g.hero, outland::MANOR.at.x, outland::MANOR.at.y), "No road goes there."),
        // The first one is on the road by then.
        (FAR, |g| g.calls_for_it(), "One of them is on its way already."),
    ];
    for (stands, set, why) in cases {
        let mut game = Game::with_car(JOB, stands);
        set(&mut game);
        game.wait(0.1);
        let before = game.res::<Garage>().asked.len();
        game.calls_for_it();
        assert_eq!(game.res::<Menu>().note, why);
        game.wait(0.2);
        assert_eq!(game.res::<Garage>().asked.len(), before, "{why}");
    }
}

#[test]
fn a_mission_may_forbid_it() {
    for (forbids, note) in [(true, "Not during The Job."), (false, "")] {
        let job = JOB.replace(r#""start": [-60, 7]"#, &format!(r#""start": [-60, 7], "no_cars": {forbids}"#));
        let mut game = Game::with_car(&job, FAR);
        game.start();
        // The first icon leaves the mission.
        game.press(&[Action::Phone, Action::Right, Action::Accept, Action::Down, Action::Accept, Action::Accept]);
        assert_eq!(game.res::<Menu>().note, note);
        game.wait(0.1);
        assert_eq!(game.told("Ivo Dunnet is on the way"), !forbids);
    }
}

#[test]
fn whatever_comes_between_the_car_is_never_lost() {
    // The police: it is left where it is, and costs nothing.
    let mut game = Game::with_car(JOB, FAR);
    game.calls_for_it();
    game.wait(3.0);
    game.app.world_mut().resource_mut::<Wanted>().stars = 2;
    assert!(game.until(8.0, |g| g.told("has left your Mote Hatch in Ledger Heights")), "{:?}", game.res::<Log>().told);
    game.wait(0.2);
    assert_eq!((game.whose(), game.res::<Log>().paid.len()), ("core", 0));

    // A game is loaded: the economy puts its cars where they belong, and whoever drove is gone.
    let mut game = Game::with_car(JOB, FAR);
    game.calls_for_it();
    game.wait(3.0);
    game.send(Restored);
    game.wait(0.3);
    assert_eq!((game.whose(), game.ours()), ("core", 0));
    assert!(game.res::<Desk>().valet.is_none());

    // It cannot be had.
    let mut game = Game::with_car(JOB, FAR);
    game.app.world_mut().resource_mut::<Garage>().refuses = true;
    game.calls_for_it();
    game.wait(0.3);
    assert!(game.told("cannot get at your Mote Hatch just now") && game.res::<Desk>().valet.is_none());
    assert_eq!((game.res::<Log>().paid.len(), game.ours()), (0, 0));
}
