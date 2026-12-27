//! The plugin on an empty plain, with a few lines of core, traffic and the keeper of the boxes.

use super::{
    crew::{PEOPLE, TRAFFIC},
    *,
};
use crate::{
    boot::{self, Sort},
    cut::{
        Plan,
        tests::{saloon, shell},
    },
    rescue,
    tip::Lie,
};
use bevy::ecs::message::Messages;
use std::sync::Arc;

const DT: f32 = 0.05;

struct Game {
    app: App,
    me: Entity,
}
#[derive(Resource, Default)]
struct Heard(Vec<String>);
/// How far a car was pushed.
#[derive(Component, Default)]
struct Pushed(f32);

fn small_core(
    mut commands: Commands,
    mut heave: MessageReader<Heave>,
    mut release: MessageReader<Release>,
    mut get_in: MessageReader<GetIn>,
    mut get_out: MessageReader<GetOut>,
    mut cars: Query<(&Body, &mut Vehicle, &mut Pushed)>,
    mut people: Query<(&mut Body, &Walk, Has<Seated>), Without<Vehicle>>,
) {
    for h in heave.read() {
        let (.., mut pushed) = cars.get_mut(h.car).unwrap();
        pushed.0 += h.rate * DT;
        if pushed.0 > 1.5 {
            commands.entity(h.car).remove::<Lying>();
        }
    }
    for r in release.read() {
        commands.entity(r.entity).insert(Owner(r.to));
        // The traffic gives the driver away with the car.
        if r.to == OWNER
            && let Ok((_, v, _)) = cars.get(r.entity)
            && let Some(driver) = v.seats[0]
        {
            commands.entity(driver).insert(Owner(r.to));
        }
    }
    for m in get_in.read() {
        cars.get_mut(m.car).unwrap().1.seats[m.seat as usize] = Some(m.who);
        commands.entity(m.who).insert(Seated { car: m.car, seat: m.seat });
    }
    for m in get_out.read() {
        for (car, mut v, _) in &mut cars {
            for seat in v.seats.iter_mut().filter(|s| **s == Some(m.who)) {
                *seat = None;
                people.get_mut(m.who).unwrap().0.at = car.at - Vec3::X * 1.7;
            }
        }
        commands.entity(m.who).remove::<Seated>();
    }
    for (mut b, w, _) in people.iter_mut().filter(|p| !p.2) {
        b.at += Vec3::new(w.way.x, 0.0, w.way.y) * w.speed * DT;
    }
}

fn keeper(mut asked: MessageReader<Haul>, mut boxes: ResMut<Boxes>) {
    for m in asked.read() {
        match m.clone() {
            Haul::Into(car) => {
                let (name, worth) = boxes.carried.take().unwrap();
                boxes.stowed.push((car, name, worth));
            }
            Haul::OutOf(car) => {
                let i = boxes.stowed.iter().rposition(|b| b.0 == car).unwrap();
                let (_, name, worth) = boxes.stowed.remove(i);
                boxes.carried = Some((name, worth));
            }
            Haul::New { car: Some(car), name, worth } => boxes.stowed.push((car, name, worth)),
            Haul::New { car: None, name, worth } => boxes.carried = Some((name, worth)),
            Haul::Over { from, to: Some(to) } => boxes.stowed.iter_mut().filter(|b| b.0 == from).for_each(|b| b.0 = to),
            Haul::Over { from, to: None } => boxes.stowed.retain(|b| b.0 != from),
        }
    }
}

fn hear<M: Message + std::fmt::Debug>(mut news: MessageReader<M>, mut heard: ResMut<Heard>) {
    heard.0.extend(news.read().map(|m| format!("{m:?}")));
}

macro_rules! messages {
    ($app:ident: $($m:ty),*) => { $($app.add_message::<$m>();)* };
}

impl Game {
    fn new(at: Vec3) -> Game {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        messages!(app: Release, GetIn, GetOut, Pay, GiveWeapon, Crime, Crash, Notice, Say, PlaySound, Effect, Alarm, Saving, Restored);
        use Phase::*;
        app.configure_sets(Update, (Input, Think, Move, Contact, React, Show).chain());
        app.init_resource::<Pressed>().init_resource::<Prompt>().init_resource::<SaveParts>().init_resource::<Heard>();
        app.insert_resource(Clock { seconds: 0.0, dt: DT, day: 1, hour: 12.0 });
        app.insert_resource(Town { city: Arc::default(), solids: Arc::default(), folder: "".into() });
        app.add_plugins(BodyworkPlugin);
        let (mesh, doors) = saloon();
        let plan = Arc::new(Plan::of(&shell(&mesh, &doors)));
        let mut shapes = app.world_mut().resource_mut::<Shapes>();
        for (model, kilograms) in [("saloon", 1500.0), ("van", 4000.0)] {
            shapes.0.insert(model.into(), Shape { plan: plan.clone(), middle: 0.0, kilograms });
        }
        app.add_systems(Update, small_core.in_set(Move));
        app.add_systems(Update, keeper.in_set(Contact));
        app.add_systems(Update, (hear::<GetIn>, hear::<GetOut>, hear::<Catch>, hear::<Crime>, hear::<Notice>).chain().in_set(Show));
        let tick = |mut p: ResMut<Prompt>, mut c: ResMut<Clock>| {
            *p = Prompt::default();
            c.seconds += f64::from(c.dt);
        };
        app.add_systems(Update, tick.in_set(Input));
        app.add_systems(Update, (|mut p: ResMut<Pressed>| p.just.clear()).after(Show));
        let me = app.world_mut().spawn((Player, person(at, Role::Player, "core"))).id();
        let mut game = Game { app, me };
        // Long enough that nobody waits for the first time to look round.
        game.run(1.0);
        game
    }
    fn run(&mut self, seconds: f32) {
        (0..(seconds / DT).ceil() as i32).for_each(|_| self.app.update());
    }
    fn hold(&mut self, seconds: f32) {
        let mut p = self.app.world_mut().resource_mut::<Pressed>();
        (p.down, p.just) = (vec![Action::Interact], vec![Action::Interact]);
        self.run(seconds);
        self.app.world_mut().resource_mut::<Pressed>().down.clear();
        self.run(2.0 * DT);
    }
    /// A car at the origin that looks along z, whose seed is `seed`.
    fn car(&mut self, model: &str, owner: &'static str, seed: u32) -> Entity {
        let body = Body { half: Vec3::new(0.9, 0.7, 2.2), ..default() };
        let car = self.app.world_mut().spawn((body, Owner(owner), Motion::Free, Pushed::default())).id();
        // A paint and a number of its own that come to it, and nothing of the entity.
        let paint = 0x1c_2f4a;
        self.add(car, Vehicle { model: model.into(), paint, own: paint ^ seed, shape: 1.0, ..default() });
        car
    }
    fn add(&mut self, to: Entity, what: impl Bundle) {
        self.app.world_mut().entity_mut(to).insert(what);
    }
    fn send<M: Message>(&mut self, m: M) {
        self.app.world_mut().resource_mut::<Messages<M>>().write(m);
    }
    fn get<C: Component>(&self, who: Entity) -> Option<&C> {
        self.app.world().get(who)
    }
    fn prompt(&self) -> &str {
        &self.app.world().resource::<Prompt>().text
    }
    /// When something like this was heard first.
    fn heard(&self, what: &str) -> Option<usize> {
        self.app.world().resource::<Heard>().0.iter().position(|h| h.starts_with(what))
    }
}

fn person(at: Vec3, role: Role, owner: &'static str) -> impl Bundle {
    (Body { at, ..default() }, Person { role, seed: 1 }, Owner(owner), Act::Move, Walk::default())
}
/// Its roof points to its left.
fn lying(lie: Lie) -> Lying {
    Lying { lie, still: true, side: 1.0, half: Vec2::new(0.8, 2.2) }
}

#[test]
fn a_passer_by_helps_the_player_with_a_heavy_one() {
    let mut game = Game::new(Vec3::X * 1.5);
    let car = game.car("van", "vehicles", 1);
    game.add(car, lying(Lie::Side));
    let other = game.app.world_mut().spawn(person(Vec3::new(8.0, 0.0, 1.0), Role::Civilian, PEOPLE)).id();
    game.run(0.2);
    assert_eq!(game.prompt(), "HOLD E  PUSH. IT TAKES MORE THAN ONE");
    assert!(game.get::<Owner>(other).unwrap().0 == PEOPLE, "nobody comes unasked");
    game.hold(1.0);
    assert!(game.get::<Owner>(other).unwrap().0 == OWNER && game.get::<Pushed>(car).unwrap().0 == 0.0);
    game.hold(20.0);
    assert!(game.get::<Lying>(car).is_none(), "pushed {}", game.get::<Pushed>(car).unwrap().0);
    assert_eq!((game.get::<Act>(game.me), game.get::<Act>(other)), (Some(&Act::Move), Some(&Act::Move)));
    assert!(game.get::<Owner>(other).unwrap().0 == PEOPLE && game.prompt().is_empty());
    assert!(game.get::<crew::Rescue>(car).is_none());
}

#[test]
fn a_driver_climbs_out_sets_the_car_upright_and_drives_on() {
    let mut game = Game::new(Vec3::Z * 30.0);
    let car = game.car("saloon", TRAFFIC, 1);
    let driver = game.app.world_mut().spawn((person(Vec3::ZERO, Role::Civilian, TRAFFIC), Seated { car, seat: 0 })).id();
    game.app.world_mut().get_mut::<Vehicle>(car).unwrap().seats[0] = Some(driver);
    game.add(car, lying(Lie::Side));
    game.run(1.0);
    assert!(game.get::<Owner>(car).unwrap().0 == OWNER && game.heard("GetOut").is_none(), "the traffic lets go of it");
    game.run(8.0);
    assert!(game.heard("GetOut").is_some() && game.get::<Pushed>(car).unwrap().0 == 0.0);
    game.run(30.0);
    assert!(game.get::<Lying>(car).is_none(), "the driver is at {}", game.get::<Body>(driver).unwrap().at);
    assert!(game.heard("GetOut") < game.heard("GetIn") && game.get::<Seated>(driver).is_some());
    assert!([car, driver].iter().all(|e| game.get::<Owner>(*e).unwrap().0 == TRAFFIC));
    assert!(game.get::<crew::Rescue>(car).is_none() && game.get::<crew::Helps>(driver).is_none());
}

#[test]
fn petrol_burns_after_a_hard_crash_on_the_roof_but_not_without_a_warning() {
    for hard in [true, false] {
        let mut game = Game::new(Vec3::X * 12.0);
        let seed = (0..).find(|s| rescue::burns(*s, 30.0).is_some()).unwrap();
        let car = game.car("saloon", "vehicles", seed as u32);
        if hard {
            game.send(Crash { car, other: None, speed: 30.0, at: Vec3::ZERO });
        }
        game.run(0.2);
        game.add(car, lying(Lie::Roof));
        game.run(20.0);
        assert_eq!(game.heard("Catch").is_some(), hard);
        assert_eq!(game.heard("Notice { text: \"PETROL").is_some(), hard);
        assert!(!hard || game.heard("Notice") < game.heard("Catch"));
    }
}

#[test]
fn what_lies_in_a_boot_can_be_taken_put_back_and_is_kept_in_the_players_own_car() {
    let seed = (0..).find(|s| matches!(boot::find(*s, Sort::Private), Some(boot::Find::Goods(..)))).unwrap();
    let Some(boot::Find::Goods(name, worth)) = boot::find(seed, Sort::Private) else { unreachable!() };
    let mut game = Game::new(Vec3::X * 20.0);
    let car = game.car("saloon", "vehicles", seed as u32);
    let lock = game.app.world().resource::<Shapes>().0["saloon"].plan.boot_at().unwrap();
    game.app.world_mut().get_mut::<Body>(game.me).unwrap().at = Vec3::new(0.0, 0.0, lock.z - 0.9);
    game.run(DT);
    assert_eq!(game.prompt(), "E  OPEN THE BOOT");
    game.hold(DT);
    let label = name.to_uppercase();
    assert_eq!(game.prompt(), format!("E  TAKE THE {label}"));
    game.hold(DT);
    let carried = |game: &Game| game.app.world().resource::<Boxes>().carried.clone();
    assert!(carried(&game) == Some((name.into(), worth)) && game.heard("Crime { kind: Burglary").is_some());
    assert_eq!(game.prompt(), format!("E  PUT THE {label} IN THE BOOT"));
    game.run(0.3);
    assert!(game.get::<Panels>(car).unwrap().shows()[BOOT], "it stands open");
    game.hold(DT);
    let stowed = |game: &Game| game.app.world().resource::<Boxes>().stowed.clone();
    assert_eq!((carried(&game), stowed(&game)), (None, vec![(car, name.to_string(), worth)]));
    game.app.world_mut().get_mut::<Body>(game.me).unwrap().at.z -= 10.0;
    game.run(2.0);
    assert!(game.prompt().is_empty() && game.get::<Panels>(car).is_none(), "it fell shut");

    // The street is empty for a while, then another car stands in the same place: nothing in it, also after loading the game.
    let again = |game: &mut Game| {
        let next = game.car("saloon", "economy", seed as u32);
        game.app.world_mut().get_mut::<Body>(game.me).unwrap().at.z += 10.0;
        game.run(2.0 * DT);
        assert_eq!(game.prompt(), "E  OPEN THE BOOT");
        game.hold(DT);
        assert_eq!(game.prompt(), "E  SHUT THE BOOT");
        game.app.world_mut().get_mut::<Body>(game.me).unwrap().at.z -= 10.0;
        game.app.world_mut().entity_mut(next).despawn();
        game.run(DT);
    };
    let mut parked = *game.get::<Body>(car).unwrap();
    parked.at.x += 40.0;
    game.add(car, parked);
    again(&mut game);
    game.send(Saving);
    game.run(DT);
    game.app.insert_resource(boots::Boots::default());
    game.send(Restored);
    game.run(1.0);
    again(&mut game);

    // Now it is the player's.
    game.app.insert_resource(Fleet(vec![7]));
    game.add(car, Owned(7));
    game.run(1.0);
    game.send(Saving);
    game.run(DT);
    let saved = game.app.world().resource::<SaveParts>().0["boots"].clone();
    assert_eq!(saved, serde_json::json!({ "7": [[name, worth]] }));
    // Another day: the car comes out of the garage again.
    game.app.world_mut().entity_mut(car).despawn();
    game.app.insert_resource(Boxes::default());
    game.app.insert_resource(boots::Boots::default());
    game.send(Restored);
    game.run(1.0);
    let car = game.car("saloon", "economy", 5);
    game.add(car, Owned(7));
    game.run(2.0);
    assert_eq!(stowed(&game), [(car, name.to_string(), worth)], "once");
}

#[test]
fn the_boot_is_the_same_in_all_cars_of_the_players_own() {
    let mut game = Game::new(Vec3::X * 60.0);
    let stowed = |game: &Game| game.app.world().resource::<Boxes>().stowed.clone();
    let [one, two, stolen] = [0.0, 30.0, 90.0].map(|x| {
        let car = game.car("saloon", "economy", 5);
        let mut at = *game.get::<Body>(car).unwrap();
        at.at.x += x;
        game.add(car, at);
        car
    });
    game.app.insert_resource(Fleet(vec![9]));
    game.add(one, Owned(SHARED));
    game.add(stolen, Owned(9));
    let own = |car: Entity, name: &str| Haul::New { car: Some(car), name: name.into(), worth: 60 };
    game.run(1.0);
    game.send(own(one, "toolbox"));
    game.send(own(stolen, "laptop"));
    game.run(1.0);
    // Another one is bought, and he walks to it.
    game.add(two, Owned(SHARED));
    let lies = |game: &Game, car: Entity| stowed(game).iter().filter(|b| b.0 == car).map(|b| b.1.clone()).collect::<Vec<_>>();
    game.app.world_mut().get_mut::<Body>(game.me).unwrap().at.x = 28.0;
    game.run(1.0);
    assert_eq!((lies(&game, one), lies(&game, two), lies(&game, stolen)), (vec![], vec!["toolbox".to_string()], vec!["laptop".into()]));
    // The stolen one gets papers: what is in it comes to the rest.
    game.add(stolen, Owned(SHARED));
    game.app.insert_resource(Fleet::default());
    game.app.world_mut().get_mut::<Body>(game.me).unwrap().at.x = 88.0;
    game.run(1.0);
    assert_eq!(lies(&game, stolen).len(), 2, "{:?}", stowed(&game));
    // It is sold, and nothing of it goes with it.
    game.app.world_mut().entity_mut(stolen).remove::<Owned>();
    game.run(1.0);
    assert!(lies(&game, stolen).is_empty());
    assert_eq!(stowed(&game).len(), 2, "{:?}", stowed(&game));
    // Both others are lost: the next one has it all the same.
    for car in [one, two] {
        game.app.world_mut().entity_mut(car).despawn();
    }
    game.app.insert_resource(Boxes::default());
    game.run(1.0);
    let next = game.car("saloon", "economy", 5);
    game.add(next, Owned(SHARED));
    game.run(1.0);
    assert_eq!(lies(&game, next).len(), 2);
}

#[test]
fn e_opens_no_boot_that_was_not_offered_nor_at_a_shop_and_nobody_else_hears_it() {
    let mut game = Game::new(Vec3::X * 20.0);
    game.car("saloon", "vehicles", 1);
    let lock = game.app.world().resource::<Shapes>().0["saloon"].plan.boot_at().unwrap();
    let at = Vec3::new(0.0, 0.0, lock.z - 0.9);
    game.app.world_mut().get_mut::<Body>(game.me).unwrap().at = at;
    #[derive(Resource, Default)]
    struct Others(usize, bool);
    game.app.init_resource::<Others>();
    let others = |p: Res<Pressed>, mut o: ResMut<Others>, mut prompt: ResMut<Prompt>| {
        o.0 += usize::from(p.now(Action::Interact));
        if o.1 {
            prompt.offer(60, "E  STEP IN");
        }
    };
    game.app.add_systems(Update, others.in_set(Phase::Think));
    // Something more important is there.
    game.app.world_mut().resource_mut::<Others>().1 = true;
    game.run(0.1);
    game.hold(DT);
    assert!(game.app.world().resource::<Busy>().open.is_none() && game.app.world().resource::<Others>().0 == 1);
    // A shop.
    game.app.world_mut().resource_mut::<Others>().1 = false;
    game.app.insert_resource(KeptClear(vec![(Vec2::new(at.x, at.z + 1.0), 1.8)]));
    game.run(0.1);
    assert!(game.prompt().is_empty());
    game.hold(DT);
    assert!(game.app.world().resource::<Busy>().open.is_none() && game.app.world().resource::<Others>().0 == 2);
    game.app.insert_resource(KeptClear::default());
    game.run(0.1);
    game.hold(DT);
    assert!(game.app.world().resource::<Busy>().open.is_some() && game.app.world().resource::<Others>().0 == 2);
}

#[test]
fn only_cars_that_nobody_owns_are_set_upright_unseen() {
    let mut game = Game::new(Vec3::Z * 200.0);
    game.app.insert_resource(View { eye: Vec3::Z * 200.0, forward: Vec3::Z });
    let cars = ["vehicles", "vehicles", "missions", "vehicles"].map(|owner| game.car("saloon", owner, 1));
    game.add(cars[1], Owned(3));
    game.app.world_mut().get_mut::<Vehicle>(cars[3]).unwrap().keeper = Keeper::Player;
    for car in cars {
        game.add(car, lying(Lie::Side));
    }
    game.run(15.0);
    let righted: Vec<bool> = {
        let asked: Vec<Entity> = game.app.world_mut().resource_mut::<Messages<Upright>>().drain().map(|u| u.0).collect();
        cars.iter().map(|c| asked.contains(c)).collect()
    };
    assert_eq!(righted, [true, false, false, false]);
}

#[test]
fn doors_swing_tear_off_and_a_repair_makes_them_whole() {
    let mut game = Game::new(Vec3::X * 20.0);
    let car = game.car("saloon", "vehicles", 1);
    for slot in [0, 2] {
        game.send(OpenPanel { car, slot, seconds: 0.5 });
    }
    game.run(0.3);
    assert_eq!(game.get::<Panels>(car).unwrap().shows(), [true, false, false, false, false, false, false], "it has no rear doors");
    game.run(2.0);
    assert!(game.get::<Panels>(car).is_none());
    game.add(car, Bruises([0.1, 1.6, 0.0, 0.0, 0.0]));
    game.run(1.0);
    let all = game.get::<Panels>(car).unwrap().all;
    assert!(all[BOOT].hold == swing::Hold::Torn && all[BONNET].hold == swing::Hold::Shut);
    game.app.world_mut().entity_mut(car).remove::<Bruises>();
    game.run(0.2);
    assert!(game.get::<Panels>(car).is_none());
}
