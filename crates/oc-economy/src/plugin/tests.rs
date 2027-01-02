//! The plugin in a small made-up world, with a few lines of core: it makes people and cars, and lets people out.

use super::*;
use crate::{
    craft, dealer,
    estate::{BUSINESSES, End, HOMES, ROOF, TOWER},
    garage::{GARAGES, Place, TOW_SPOT},
    house::{self, Does, HOUSES},
    save::{SaveFile, Turn},
    tests::Folder,
};
use bevy::ecs::{message::Messages, system::RunSystemOnce};
use oc_city::{collide::World as Solids, export::City};
use std::sync::Arc;

struct Game {
    app: App,
    me: Entity,
    _folder: Folder,
}

#[derive(Resource, Default)]
struct Heard {
    crimes: Vec<Crime>,
    calls: usize,
    told: Option<Vec3>,
    cleared: usize,
    notices: Vec<String>,
    /// Those of them that answer the player.
    answers: Vec<String>,
    weapons: Vec<GiveWeapon>,
    dress: Vec<wants::Dress>,
    clock: Option<(u32, f32)>,
}

fn small_core(
    mut commands: Commands,
    mut people: MessageReader<MakePerson>,
    mut cars: MessageReader<MakeCar>,
    mut release: MessageReader<Release>,
    mut out: MessageReader<GetOut>,
    mut teleport: MessageReader<Teleport>,
    seated: Query<&Seated>,
    mut vehicles: Query<&mut Vehicle>,
    mut bodies: Query<&mut Body>,
    (clock, walks): (Res<Clock>, Query<(Entity, &Walk), With<Player>>),
) {
    for (who, walk) in &walks {
        let mut b = bodies.get_mut(who).unwrap();
        b.at += Vec3::new(walk.way.x, 0.0, walk.way.y) * walk.speed * clock.dt;
        b.yaw = walk.face.unwrap_or(b.yaw);
    }
    for m in people.read() {
        let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(0.3, 0.9, 0.3), ..default() };
        let health = Health { now: 100.0, full: 100.0, armour: 0.0 };
        let who = Person { role: m.role, seed: m.seed };
        commands.entity(m.entity).insert((body, who, health, Owner(m.owner), Act::Move, Walk::default()));
    }
    for m in cars.read() {
        let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(0.9, 0.7, 2.2), ..default() };
        let v = Vehicle { model: m.model.clone(), paint: m.paint, keeper: m.keeper, shape: 1.0, ..default() };
        commands.entity(m.entity).insert((body, v, m.motion, Owner(m.owner)));
    }
    for r in release.read() {
        commands.entity(r.entity).insert(Owner(r.to));
    }
    for o in out.read() {
        // Nobody opens the door of a car that drives fast.
        if let Ok(s) = seated.get(o.who)
            && bodies.get(s.car).unwrap().velocity.length() < 4.0
        {
            vehicles.get_mut(s.car).unwrap().seats[0] = None;
            commands.entity(o.who).remove::<Seated>();
        }
    }
    for t in teleport.read() {
        if let Ok(s) = seated.get(t.who) {
            vehicles.get_mut(s.car).unwrap().seats[0] = None;
            commands.entity(t.who).remove::<Seated>();
        }
        let mut b = bodies.get_mut(t.who).unwrap();
        (b.at, b.yaw) = (t.at, t.yaw);
    }
}

fn listen(
    mut heard: ResMut<Heard>,
    mut crimes: MessageReader<Crime>,
    mut calls: MessageReader<wants::Witnessed>,
    mut cleared: MessageReader<wants::ClearWanted>,
    mut notices: MessageReader<Notice>,
    mut weapons: MessageReader<GiveWeapon>,
    mut dress: MessageReader<wants::Dress>,
    mut clock: MessageReader<wants::SetClock>,
    mut saving: MessageReader<Saving>,
    mut parts: ResMut<SaveParts>,
) {
    heard.crimes.extend(crimes.read().copied());
    for call in calls.read() {
        heard.calls += 1;
        heard.told = Some(call.crime.at);
    }
    heard.cleared += cleared.read().count();
    for n in notices.read() {
        heard.notices.push(n.text.clone());
        if n.answer {
            heard.answers.push(n.text.clone());
        }
    }
    heard.weapons.extend(weapons.read().cloned());
    heard.dress.extend(dress.read().copied());
    heard.clock = clock.read().last().map(|c| (c.day, c.hour)).or(heard.clock);
    // Another system's part of the save.
    for _ in saving.read() {
        parts.0.insert("radio".into(), serde_json::json!({ "station": 3 }));
    }
}

macro_rules! messages {
    ($app:ident: $($m:ty),*) => { $($app.add_message::<$m>();)* };
}

impl Game {
    fn new(name: &str, at: Vec2) -> Game {
        let folder = Folder::new(name);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        messages!(app: MakePerson, MakeCar, Release, GetOut, Teleport, Pay, GiveWeapon, Attack, Notice, Say, PlaySound, Effect, SaveRequest);
        messages!(app: GetIn, GotIn, GotOut, Crash, Alarm, Crime, MissionStarted, MissionEnded, Saving, Restored);
        use Phase::*;
        app.configure_sets(Update, (Input, Think, Move, Contact, React, Show).chain());
        app.init_resource::<Wanted>().init_resource::<Held>().init_resource::<View>().init_resource::<Pressed>();
        app.init_resource::<Prompt>().init_resource::<Menu>().init_resource::<Blips>().init_resource::<Heard>().init_resource::<Weather>();
        app.insert_resource(Clock { seconds: 0.0, dt: 0.05, day: 2, hour: 12.0 });
        let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(Vec::new())), folder: "".into() });
        app.add_plugins(EconomyPlugin { saves: Some(Store::new(&folder.0)) });
        app.insert_resource(ParkCars(false));
        app.add_systems(Update, (small_core.in_set(Move), listen.in_set(React)));
        app.add_systems(
            Update,
            (|mut p: ResMut<Prompt>, mut c: ResMut<Clock>| {
                *p = Prompt::default();
                c.seconds += c.dt as f64;
            })
            .in_set(Input),
        );
        app.add_systems(Update, (|mut p: ResMut<Pressed>| p.just.clear()).after(Show));
        let health = Health { now: 40.0, full: 100.0, armour: 0.0 };
        let body = Body { at: Vec3::new(at.x, 0.0, at.y), half: Vec3::new(0.3, 0.9, 0.3), ..default() };
        let me = app.world_mut().spawn((Player, body, Person { role: Role::Player, seed: 1 }, health, Act::Move, Walk::default())).id();
        let mut game = Game { app, me, _folder: folder };
        game.run(0.2);
        game
    }
    /// Here the disk is always quick enough: a file that was on its way is written when the next frame begins.
    fn run(&mut self, seconds: f32) {
        let store = Store::new(&self._folder.0);
        for _ in 0..(seconds / 0.05).ceil() as i32 {
            store.wait();
            self.app.update();
        }
    }
    /// Asks for a slot and lets the game go on, however slow the disk is.
    fn ask(&mut self, slot: u8, load: bool, frames: usize) {
        self.app.world_mut().write_message(wants::SaveSlot { slot, load });
        (0..frames).for_each(|_| self.app.update());
    }
    fn press(&mut self, actions: &[Action]) {
        for a in actions {
            self.app.world_mut().resource_mut::<Pressed>().just = vec![*a];
            self.app.update();
        }
    }
    /// Chooses this row of the list and confirms it.
    fn pick(&mut self, id: &str) {
        let row =
            self.res::<Desk>().open.as_ref().and_then(|(_, d)| d.row(id)).unwrap_or_else(|| panic!("no {id} in {:?}", self.res::<Menu>()));
        self.res_mut::<Menu>().chosen = row;
        self.press(&[Action::Accept]);
        self.run(0.1);
    }
    fn res<R: Resource>(&self) -> &R {
        self.app.world().resource::<R>()
    }
    fn res_mut<R: Resource<Mutability = bevy::ecs::component::Mutable>>(&mut self) -> Mut<'_, R> {
        self.app.world_mut().resource_mut::<R>()
    }
    fn cash(&self) -> i64 {
        self.res::<Wallet>().cash
    }
    fn walk_to(&mut self, p: Vec2) {
        self.app.world_mut().get_mut::<Body>(self.me).unwrap().at = Vec3::new(p.x, 0.0, p.y);
        self.run(0.2);
    }
    /// Puts him at the wheel, as core does.
    fn drive(&mut self, car: Entity, to: Vec2) {
        let me = self.me;
        let world = self.app.world_mut();
        world.get_mut::<Vehicle>(car).unwrap().seats[0] = Some(me);
        world.entity_mut(me).insert(Seated { car, seat: 0 });
        world.write_message(GotIn { who: me, car, seat: 0, pulled_out: None });
        self.app.update();
        for who in [car, me] {
            self.app.world_mut().get_mut::<Body>(who).unwrap().at = Vec3::new(to.x, 0.0, to.y);
        }
        self.run(1.0);
    }
    /// A car of the traffic.
    fn stranger(&mut self, model: &str, at: Vec2) -> Entity {
        let v = Vehicle { model: model.into(), shape: 1.0, paint: 0x111111, ..default() };
        let body = Body { at: Vec3::new(at.x, 0.0, at.y), half: Vec3::new(0.9, 0.7, 2.2), ..default() };
        self.app.world_mut().spawn((v, body, Owner("traffic"))).id()
    }
    fn mine(&mut self) -> Vec<(Entity, u32)> {
        self.app.world_mut().run_system_once(|q: Query<(Entity, &Mine)>| q.iter().map(|(e, m)| (e, m.0)).collect::<Vec<_>>()).unwrap()
    }
    fn place(&self) -> &Place {
        &self.res::<Garaged>().fleet.cars[0].place
    }
    fn clock(&mut self, day: u32, hour: f32) {
        let mut c = self.res_mut::<Clock>();
        (c.day, c.hour) = (day, hour);
        self.run(0.1);
    }
    fn end(&mut self, end: End) {
        self.res_mut::<wants::StoryEnd>().0 = end;
    }
    /// Boats and aircraft of this model: where they are and who keeps them.
    fn craft(&mut self, model: &str) -> Vec<(Entity, Vec3, Keeper)> {
        let all = |q: Query<(Entity, &Body, &Vehicle)>| q.iter().map(|(e, b, v)| (e, v.model.clone(), b.at, v.keeper)).collect::<Vec<_>>();
        let all = self.app.world_mut().run_system_once(all).unwrap();
        all.into_iter().filter(|c| c.1 == model).map(|c| (c.0, c.2, c.3)).collect()
    }
    fn heard(&self, text: &str) -> bool {
        self.res::<Heard>().notices.iter().any(|n| n.contains(text))
    }
}
fn counter_of(id: &str) -> Vec2 {
    SHOPS.iter().find(|s| s.id == id).unwrap().counter
}

#[test]
fn he_buys_by_menu_and_pays_once() {
    use Action::*;
    let mut g = Game::new("buy", counter_of("market"));
    assert_eq!(g.cash(), money::STARTING_CASH);
    assert!(g.res::<Prompt>().text.contains("Wren Corner Market"), "{:?}", g.res::<Prompt>());
    g.press(&[Interact]);
    assert_eq!((g.res::<Menu>().owner.as_str(), g.res::<Pressed>().focus), (OWNER, Focus::Menu));
    // First aid: choose, confirm, into the pocket. A third press only asks again.
    g.press(&[Accept, Accept, Accept]);
    let health = |g: &Game| *g.app.world().get::<Health>(g.me).unwrap();
    assert_eq!((g.cash(), health(&g).now, g.res::<Pockets>().0.items.len()), (325, 40.0, 1));
    g.press(&[Back, Back]);
    assert_eq!((g.res::<Menu>().owner.as_str(), g.res::<Pressed>().focus), ("", Focus::Game));
    // Clothes are chosen before the wardrobe's mirror; the gun shop hands over a gun.
    g.walk_to(counter_of("outfitter"));
    g.press(&[Interact, Accept]);
    assert_eq!((g.res::<Heard>().dress.as_slice(), g.res::<Menu>().owner.as_str(), g.cash()), (&[wants::Dress::Clothes][..], "", 325));
    g.walk_to(counter_of("armory"));
    g.press(&[Interact, Accept, Accept]);
    assert_eq!((g.res::<Heard>().weapons[0].weapon.as_str(), g.cash()), ("pistol", 230));
    // What they point at lies on the counter, between them and the keeper.
    let on = g.res::<wants::Looked>().0.expect("the pistol on the counter");
    let shop = SHOPS.iter().find(|s| s.id == "armory").unwrap();
    assert!(on.weapon == "pistol" && flat(on.at).distance(shop.keeper) < shop.counter.distance(shop.keeper), "{on:?}");
    // Too dear, then he walks off with the menu open.
    g.press(&[Down, Accept, Accept]);
    assert_eq!((g.cash(), g.res::<Heard>().weapons.len()), (230, 1));
    g.walk_to(Vec2::ZERO);
    assert_eq!((g.res::<Pressed>().focus, g.res::<wants::Looked>().0), (Focus::Game, None));
    // Bills from elsewhere take what there is.
    g.app.world_mut().write_message(Pay { amount: -1000, why: "Hospital".into() });
    g.run(0.1);
    assert_eq!(g.cash(), 0);
    assert!(g.heard("-$230 · Hospital"));
    g.res_mut::<Clock>().hour = 3.0;
    g.walk_to(counter_of("market"));
    assert!(g.res::<Prompt>().text.contains("opens 07:00"));
}

/// Before the goods of this name in this shop.
fn before(shop: &str, good: &str) -> Vec2 {
    let shop = SHOPS.iter().find(|s| s.id == shop).unwrap();
    let floor = shop.floor().unwrap();
    shop.stand(floor, floor.spots.iter().find(|s| s.good == good).unwrap()).0
}

#[test]
fn he_takes_goods_off_the_shelf_and_pays_at_the_counter() {
    use Action::*;
    let mut g = Game::new("shelf", before("market", "sandwich"));
    assert_eq!(g.res::<Prompt>().text, "E  TAKE · SANDWICH · $5");
    g.press(&[Interact]);
    assert_eq!(g.res::<Living>().does(), Some(Does::Take));
    g.run(1.5);
    g.press(&[Interact]);
    g.run(1.5);
    g.walk_to(before("market", "apple"));
    g.press(&[Interact]);
    g.run(1.5);
    let pocket = |g: &Game| g.res::<Pockets>().0.clone();
    assert_eq!((pocket(&g).items.len(), pocket(&g).due("market"), g.cash()), (3, 11, 350));
    // Nobody eats before paying.
    g.press(&[Eat]);
    assert_eq!(g.res::<Living>().does(), None);
    assert!(g.heard("Pay for it first"));
    g.walk_to(counter_of("market"));
    assert_eq!(g.res::<Prompt>().text, "E  PAY $11 · 2 X SANDWICH, APPLE");
    g.press(&[Interact]);
    assert_eq!((g.cash(), pocket(&g).due("market"), g.res::<Menu>().owner.as_str()), (339, 0, ""));
    // Outside it is theirs, and eating takes its time.
    g.walk_to(counter_of("market") - Vec2::new(0.0, 12.0));
    assert!(g.res::<Heard>().crimes.is_empty());
    assert!(g.res::<Prompt>().text.starts_with("G  EAT · SANDWICH"), "{:?}", g.res::<Prompt>().text);
    g.press(&[Eat]);
    g.run(1.0);
    assert_eq!((g.app.world().get::<Health>(g.me).unwrap().now, pocket(&g).items.len()), (40.0, 3));
    g.run(4.0);
    assert_eq!((g.app.world().get::<Health>(g.me).unwrap().now, pocket(&g).items.len()), (54.0, 2));
    // The pocket is in the save.
    g.ask(1, false, 4);
    g.run(0.5);
    g.res_mut::<Pockets>().0 = Default::default();
    g.ask(1, true, 4);
    g.run(0.5);
    assert_eq!(pocket(&g).items.len(), 2);
}

#[test]
fn with_empty_hands_and_pockets_he_puts_it_back() {
    let mut g = Game::new("no-money", before("market", "sandwich"));
    g.res_mut::<Wallet>().cash = 0;
    g.press(&[Action::Interact]);
    g.run(1.5);
    g.walk_to(counter_of("market"));
    assert_eq!(g.res::<Prompt>().text, "E  PUT IT BACK · SANDWICH");
    g.press(&[Action::Interact]);
    assert!(g.res::<Pockets>().0.items.is_empty() && g.res::<Heard>().crimes.is_empty());
    // No more than a pocket holds.
    g.walk_to(before("market", "sandwich"));
    for _ in 0..8 {
        g.press(&[Action::Interact]);
        g.run(1.5);
    }
    assert_eq!(g.res::<Pockets>().0.items.len(), crate::pocket::ROOM);
    assert!(g.res::<Prompt>().text.contains("pockets are full"));
}

#[test]
fn who_leaves_without_paying_is_seen_and_owes_it() {
    let mut g = Game::new("lifter", before("market", "sandwich"));
    g.press(&[Action::Interact]);
    g.run(1.5);
    g.walk_to(counter_of("market") - Vec2::new(0.0, 0.5));
    g.walk_to(counter_of("market") - Vec2::new(0.0, 9.0));
    let crime = g.res::<Heard>().crimes[0];
    assert_eq!((crime.kind, crime.by, g.res::<Heard>().crimes.len()), (CrimeKind::Shoplifting, g.me, 1));
    assert_eq!((g.res::<Heard>().calls, g.res::<Pockets>().0.unpaid()), (1, None));
    assert!(g.heard("SEEN · You owe Wren Corner Market $5"));
    // They serve them again when that is paid.
    g.run(10.0);
    g.walk_to(counter_of("market"));
    assert_eq!(g.res::<Prompt>().text, "E  PAY $5 · WHAT YOU OWE HERE");
    g.press(&[Action::Interact]);
    g.run(0.1);
    assert!(g.cash() == 345 && g.res::<Prompt>().text.contains("Wren Corner Market"), "{:?}", g.res::<Prompt>().text);
}

#[test]
fn nobody_sees_a_thief_where_nobody_keeps_the_shop() {
    let mut g = Game::new("unseen", before("market", "bread_loaf"));
    g.press(&[Action::Interact]);
    g.run(1.5);
    let staff = |q: Query<(Entity, &Person)>| q.iter().filter(|p| p.1.role == Role::Shopkeeper).map(|p| p.0).collect::<Vec<_>>();
    for who in g.app.world_mut().run_system_once(staff).unwrap() {
        g.app.world_mut().entity_mut(who).insert(Dead { since: 0.0, by: None });
    }
    g.walk_to(counter_of("market") - Vec2::new(0.0, 9.0));
    assert_eq!((g.res::<Heard>().crimes.len(), g.res::<Heard>().calls), (1, 0));
    assert!(g.heard("NOT PAID FOR · BREAD") && g.res::<Pockets>().0.owes.is_empty());
}

#[test]
fn a_till_is_robbed_with_a_gun_and_the_keeper_phones_later() {
    let mut g = Game::new("rob", counter_of("gas-1"));
    let staff =
        |q: Query<(Entity, &Body, &Person)>| q.iter().find(|(_, _, p)| p.role == Role::Shopkeeper).map(|(e, b, _)| (e, b.at)).unwrap();
    let (keeper, at) = g.app.world_mut().run_system_once(staff).unwrap();
    let eye = g.app.world().get::<Body>(g.me).unwrap().at + Vec3::Y * 1.6;
    *g.res_mut::<View>() = View { eye, forward: (at + Vec3::Y * 1.4 - eye).normalize() };
    *g.res_mut::<Held>() = Held { weapon: "pistol".into(), aiming: true, ..default() };
    g.run(1.0);
    assert_eq!(g.app.world().get::<Act>(keeper), Some(&Act::HandsUp));
    let crime = g.res::<Heard>().crimes[0];
    assert_eq!((crime.kind, crime.victim, crime.by), (CrimeKind::Robbery, Some(keeper), g.me));
    g.run(6.0);
    let cash = g.cash();
    assert!(cash > 350 + 50, "{cash}");
    g.res_mut::<Held>().aiming = false;
    // No shopping after that.
    g.press(&[Action::Interact]);
    assert_eq!(g.res::<Menu>().owner, "");
    let before = g.res::<Heard>().calls;
    g.walk_to(counter_of("gas-1") + Vec2::new(120.0, 0.0));
    g.run(10.0);
    assert_eq!((g.res::<Heard>().calls, g.res::<Heard>().crimes.len(), g.cash()), (1, 1, cash));
    assert!(before <= 1);
    // They tell where they saw the robber last, and not where one is by now.
    let told = g.res::<Heard>().told.expect("where");
    assert!(Vec2::new(told.x, told.z).distance(counter_of("gas-1")) < 27.0, "{told}");

    // A game from before it is loaded: they know nothing of it, and trade again.
    g.app.world_mut().write_message(Restored);
    g.walk_to(counter_of("gas-1"));
    g.run(4.0);
    let keeper = g.app.world_mut().run_system_once(staff).unwrap().0;
    assert_eq!(g.app.world().get::<Act>(keeper), Some(&Act::Move));
    g.press(&[Action::Interact]);
    assert_ne!(g.res::<Menu>().owner, "");
}

#[test]
fn nobody_gives_the_till_away_for_a_smoke_can_or_a_flare() {
    let mut g = Game::new("can", counter_of("gas-1"));
    let staff =
        |q: Query<(Entity, &Body, &Person)>| q.iter().find(|(_, _, p)| p.role == Role::Shopkeeper).map(|(e, b, _)| (e, b.at)).unwrap();
    let (keeper, at) = g.app.world_mut().run_system_once(staff).unwrap();
    let eye = g.app.world().get::<Body>(g.me).unwrap().at + Vec3::Y * 1.6;
    *g.res_mut::<View>() = View { eye, forward: (at + Vec3::Y * 1.4 - eye).normalize() };
    let cash = g.cash();
    for weapon in ["smoke", "flare"] {
        *g.res_mut::<Held>() = Held { weapon: weapon.into(), aiming: true, ..default() };
        g.run(2.0);
        assert_ne!(g.app.world().get::<Act>(keeper), Some(&Act::HandsUp), "{weapon}");
        assert_eq!((g.res::<Heard>().crimes.len(), g.res::<Heard>().calls, g.cash()), (0, 0, cash), "{weapon}");
    }
}

#[test]
fn a_bought_car_is_kept_saved_and_loaded() {
    use Action::*;
    let mut g = Game::new("car", counter_of("dealer"));
    g.press(&[Interact, Accept, Accept, Accept]);
    assert_eq!(g.cash(), 110, "one hatch for $240, not two");
    g.press(&[Back, Back]);
    assert!(matches!(g.place(), Place::Street { .. }));
    g.run(0.3);
    assert!(g.heard("Autosaved"));
    let [(car, id)] = g.mine()[..] else { panic!("one car") };
    // Into the lock-up: the car stays where he has parked it, and he gets out and walks out himself.
    let garage = &GARAGES[2];
    g.drive(car, garage.point(0.0, 3.0));
    assert!(g.heard("Stored · Cinder Row Garage"));
    assert_eq!(g.place(), &Place::Garage { id: garage.id.into(), bay: 0 });
    g.run(0.5);
    assert_eq!(g.app.world().get::<Seated>(g.me).map(|s| s.car), Some(car), "nobody is thrown out of the car");
    g.app.world_mut().write_message(GetOut { who: g.me, dive: false });
    g.run(0.3);
    let here = garage.point(0.0, -4.6);
    assert_eq!(g.res::<cars::Shutters>().open(2), 1.0, "he is still inside");
    g.walk_to(here);
    g.run(2.0);
    assert_eq!(g.res::<cars::Shutters>().open(2), 0.0, "shut behind him");
    let [(kept, same)] = g.mine()[..] else { panic!("still one car") };
    assert_eq!((kept, same, flat(g.app.world().get::<Body>(kept).unwrap().at)), (car, id, garage.point(0.0, 3.0)));
    assert_eq!(g.res::<Heard>().answers, ["Stored · Cinder Row Garage"], "not that it was saved by itself");
    // The key for a quick save always has an answer.
    g.app.world_mut().write_message(SaveRequest { load: false });
    g.run(0.3);
    assert_eq!(g.res::<Heard>().answers[1..], ["Game saved"]);
    g.app.world_mut().write_message(MissionStarted { id: "m1".into() });
    g.run(0.1);
    g.app.world_mut().write_message(SaveRequest { load: false });
    g.run(0.1);
    assert_eq!(g.res::<Heard>().answers[2..], ["Can't save during a mission"]);
    g.app.world_mut().write_message(wants::SaveSlot { slot: 2, load: false });
    g.run(0.2);
    assert!(g.heard("Can't save during a mission"));
    g.app.world_mut().write_message(MissionEnded { id: "m1".into(), won: true });
    g.app.world_mut().write_message(wants::SaveSlot { slot: 2, load: false });
    g.run(0.3);
    assert!(g.heard("Game saved · Slot 2"));

    // Everything changes, and comes back.
    g.res_mut::<Wallet>().cash = 7;
    g.res_mut::<SaveParts>().0.clear();
    g.app.world_mut().get_mut::<Health>(g.me).unwrap().now = 3.0;
    let stolen = g.stranger("skarv_gt", Vec2::ZERO);
    g.drive(stolen, Vec2::new(5.0, 5.0));
    g.app.world_mut().write_message(wants::SaveSlot { slot: 2, load: true });
    g.run(0.5);
    assert!(g.heard("Loaded"));
    assert_eq!((g.cash(), g.res::<Heard>().clock, g.res::<Heard>().cleared), (110, Some((2, 12.0)), 1));
    assert_eq!(g.res::<SaveParts>().0["radio"]["station"], 3);
    assert!(g.res::<saving::Disk>().missions.contains("m1"));
    let me = g.app.world().entity(g.me);
    assert!(me.get::<Seated>().is_none() && flat(me.get::<Body>().unwrap().at).distance(here) < 0.1);
    assert_eq!(me.get::<Health>().unwrap().now, 40.0);
    assert_eq!((g.mine().len(), g.place()), (1, &Place::Garage { id: garage.id.into(), bay: 0 }));
}

#[test]
fn a_story_handoff_keeps_saves_locked_until_the_second_mission_ends() {
    let mut g = Game::new("handoff", Vec2::ZERO);
    let start = |id: &str| MissionStarted { id: id.into() };
    let win = |id: &str| MissionEnded { id: id.into(), won: true };
    g.app.world_mut().write_message(start("the-ledger"));
    g.run(0.1);
    g.app.world_mut().write_message(win("the-ledger"));
    g.app.world_mut().write_message(start("fine-print"));
    g.run(0.2);
    g.app.world_mut().write_message(wants::SaveSlot { slot: 2, load: false });
    g.run(0.2);
    assert!(g.heard("Can't save during a mission"));
    let store = Store::new(&g._folder.0);
    assert!(store.read(0).is_err());
    assert!(store.read(2).is_err());

    g.app.world_mut().write_message(win("fine-print"));
    g.app.world_mut().write_message(wants::SaveSlot { slot: 2, load: false });
    g.run(0.3);
    assert_eq!(store.read(2).unwrap().missions, ["fine-print", "the-ledger"]);
}

#[test]
fn a_guest_never_writes_the_players_own_saved_games() {
    let mut g = Game::new("guest", Vec2::ZERO);
    let store = Store::new(&g._folder.0);
    g.app.world_mut().write_message(wants::SaveSlot { slot: 1, load: false });
    g.run(0.3);
    let before = store.read(1).unwrap();
    g.res_mut::<saving::Disk>().visit();
    g.res_mut::<Wallet>().cash = 999_999;
    // A win saves by itself, and so does the pause menu's order and a chosen slot.
    g.app.world_mut().write_message(MissionEnded { id: "fine-print".into(), won: true });
    g.app.world_mut().write_message(SaveRequest { load: false });
    for slot in 0..3 {
        g.app.world_mut().write_message(wants::SaveSlot { slot, load: false });
        g.run(0.3);
    }
    assert_eq!(store.read(1).unwrap().cash, before.cash);
    assert!(matches!(store.read(0), Err(crate::save::Bad::Missing)) && matches!(store.read(2), Err(crate::save::Bad::Missing)));
    // Nor does a quick load bring the own game into the friend's city.
    g.res_mut::<saving::Disk>().share(true);
    g.app.world_mut().write_message(SaveRequest { load: true });
    g.run(0.3);
    assert_eq!(g.res::<Wallet>().cash, 999_999);
    // Back at home a loaded game may be saved again.
    g.res_mut::<saving::Disk>().share(false);
    g.app.world_mut().write_message(wants::SaveSlot { slot: 1, load: true });
    g.run(0.3);
    g.app.world_mut().write_message(wants::SaveSlot { slot: 2, load: false });
    g.run(0.3);
    assert_eq!(store.read(2).unwrap().cash, before.cash);
}

#[test]
fn clicking_a_save_slot_saves_to_the_selected_slot() {
    let mut g = Game::new("clicked-slot", Vec2::ZERO);
    let open = |g: &mut Game| {
        g.res_mut::<Pressed>().focus = Focus::Paused;
        g.app.world_mut().write_message(SaveRequest { load: false });
        g.run(0.1);
        assert_eq!(g.res::<Menu>().title, "Save game");
    };
    let click = |g: &mut Game, selected| {
        g.res_mut::<Menu>().chosen = selected;
        g.press(&[Action::Accept]);
    };
    open(&mut g);
    click(&mut g, 1);
    g.run(0.3);
    let store = Store::new(&g._folder.0);
    assert!(matches!(store.read(1), Err(crate::save::Bad::Missing)));
    assert_eq!(store.read(2).unwrap().cash, 350);

    g.res_mut::<Wallet>().cash = 7;
    open(&mut g);
    click(&mut g, 1);
    assert!(g.res::<Menu>().note.contains("Press again"));
    click(&mut g, 2);
    g.run(0.3);
    assert_eq!(store.read(2).unwrap().cash, 350);
    assert_eq!(store.read(3).unwrap().cash, 7);
}

#[test]
fn a_car_he_was_given_waits_where_he_left_it() {
    let mut g = Game::new("given", Vec2::ZERO);
    let car = g.stranger("skarv_gt", Vec2::new(4.0, 0.0));
    let v = g.app.world().get::<Vehicle>(car).unwrap().clone();
    let mine = g.res_mut::<Garaged>().give(&v, Vec3::new(4.0, 0.0, 0.0), 0.0);
    g.app.world_mut().entity_mut(car).insert(mine);
    g.app.world_mut().write_message(Release { entity: car, to: OWNER });
    g.run(0.3);
    assert!(g.mine() == [(car, mine.0)] && matches!(g.place(), Place::Street { .. }));
    // Its body goes when he is far away, and is there again when he comes back.
    g.walk_to(Vec2::new(500.0, 0.0));
    assert!(g.app.world().get_entity(car).is_err() && matches!(g.place(), Place::Street { .. }));
    g.walk_to(Vec2::ZERO);
    let [(again, id)] = g.mine()[..] else { panic!("one car") };
    assert!(again != car && id == mine.0 && !g.heard("towed"));
}

/// The car on this stand, once it stands there.
fn on_stand(g: &mut Game, n: usize) -> Entity {
    g.res::<cars::Lot>().stands[n].expect("it stands there")
}

#[test]
fn a_car_is_tried_before_it_is_bought() {
    let mut g = Game::new("trial", dealer::stand(1).0 + Vec2::new(-1.6, 0.0));
    g.res_mut::<Wallet>().cash = 1_000;
    g.run(0.5);
    let car = on_stand(&mut g, 1);
    let past = dealer::past(1, 0);
    assert_eq!(g.app.world().get::<Vehicle>(car).unwrap().shape, past.shape);
    assert_eq!(g.app.world().get::<wants::Bent>(car), Some(&wants::Bent(past.bent)));
    assert!(g.res::<Prompt>().text.contains("TRY THE VIREO"), "{}", g.res::<Prompt>().text);
    g.press(&[Action::Interact]);
    assert!(g.app.world().get::<trial::Trial>(car).is_some());
    // Out of the lot and back: it is nobody's theft.
    g.drive(car, Vec2::new(214.0, 200.0));
    assert!(g.res::<Heard>().crimes.is_empty() && g.app.world().get::<OnStand>(car).is_some());
    g.drive(car, Vec2::new(214.0, 272.0));
    let me = g.me;
    g.app.world_mut().write_message(GetOut { who: me, dive: false });
    g.run(0.3);
    let world = g.app.world();
    assert!(world.get::<trial::Trial>(car).is_none() && world.get::<trial::Tried>(car).is_some());
    assert_eq!((world.get::<Owner>(car).unwrap().0, world.get::<Vehicle>(car).unwrap().keeper), (OWNER, Keeper::Civilian));
    assert_eq!(g.cash(), 1_000, "it has no new dents");
    // It is bought where it stands.
    g.walk_to(Vec2::new(212.4, 272.0));
    assert!(g.res::<Prompt>().text.contains("BUY THE VIREO"), "{}", g.res::<Prompt>().text);
    g.press(&[Action::Interact]);
    g.run(0.2);
    assert_eq!(g.cash(), 1_000 - dealer::asks(1, 0));
    assert_eq!(g.mine().len(), 1);
    assert_eq!(g.res::<Garaged>().fleet.cars[0].bent, past.bent);
    // A workshop straightens it.
    g.app.world_mut().write_message(wants::Fix { car, paint: None });
    g.run(0.2);
    assert!(g.app.world().get::<wants::Bent>(car).is_none() && g.res::<Garaged>().fleet.cars[0].bent == 0.0);
}

#[test]
fn who_keeps_the_car_he_tried_has_stolen_it() {
    let mut g = Game::new("kept", dealer::stand(0).0 + Vec2::new(-1.6, 0.0));
    g.run(0.5);
    let car = on_stand(&mut g, 0);
    g.press(&[Action::Interact]);
    g.drive(car, Vec2::new(214.0, 200.0));
    g.run(dealer::TRIAL_SECONDS - 20.0);
    assert!(g.heard("wants his car back") && g.res::<Heard>().crimes.is_empty());
    g.run(25.0);
    assert!(matches!(g.res::<Heard>().crimes[..], [Crime { kind: CrimeKind::CarTheft, .. }]));
    assert!(g.app.world().get::<OnStand>(car).is_none());
    // They are far away: the next one has come already, with a past of its own.
    assert_eq!(g.res::<keepers::Staff>().gone[0], 1);
}

#[test]
fn every_workshop_works_under_its_own_name() {
    use Action::*;
    let mut g = Game::new("works", counter_of("dealer"));
    let car = g.stranger("linden_saloon", Vec2::new(228.0, 250.0));
    g.res_mut::<Wallet>().cash = 1_000;
    for (i, works) in respray::all().iter().enumerate() {
        g.drive(car, works.bay.at);
        assert_eq!(g.res::<Menu>().title, works.name);
        // The next colour each time.
        g.press(&vec![Down; i + 1]);
        g.press(&[Accept, Accept]);
        assert_eq!(g.app.world().get::<Vehicle>(car).unwrap().paint, respray::PAINTS[i].1, "{}", works.name);
        assert!(g.res::<Blips>().0.contains_key(&format!("economy/{}", works.key)));
        g.drive(car, Vec2::new(228.0, 250.0));
    }
}

#[test]
fn a_stolen_car_sells_for_half_and_a_respray_loses_the_police() {
    use Action::*;
    let mut g = Game::new("sell", counter_of("dealer"));
    let car = g.stranger("linden_saloon", Vec2::new(228.0, 250.0));
    *g.res_mut::<Wanted>() = Wanted { stars: 2, seen: true, ..default() };
    g.drive(car, respray::BAY.at);
    assert_eq!(g.res::<Menu>().title, respray::NAME);
    g.press(&[Down, Accept, Accept]);
    assert_eq!((g.cash(), g.res::<Heard>().cleared), (350, 0), "not while they look");
    g.res_mut::<Wanted>().seen = false;
    // The menu shows the new state a frame later.
    g.run(0.1);
    g.press(&[Accept, Accept]);
    assert_eq!((g.cash(), g.res::<Heard>().cleared), (230, 1));
    assert_eq!(g.app.world().get::<Vehicle>(car).unwrap().paint, respray::PAINTS[0].1);
    *g.res_mut::<Wanted>() = Wanted::default();
    g.drive(car, Vec2::new(228.0, 250.0));
    g.drive(car, dealer::SELL_BAY.at);
    g.press(&[Accept, Accept, Accept, Accept]);
    g.run(0.5);
    assert_eq!(g.cash(), 230 + 190);
    // They got out beside it, and it still stands there while they look. Nobody buys it a second time.
    let me = g.app.world().entity(g.me);
    assert!(me.get::<Seated>().is_none() && flat(me.get::<Body>().unwrap().at).distance(dealer::SELL_BAY.at) < 4.0);
    assert!(g.app.world().get_entity(car).is_ok(), "it vanished before their eyes");
    g.drive(car, Vec2::new(228.0, 250.0));
    g.drive(car, dealer::SELL_BAY.at);
    g.press(&[Interact, Accept, Accept, Accept, Accept]);
    g.run(0.5);
    assert_eq!(g.cash(), 230 + 190);
    let me = g.me;
    g.app.world_mut().write_message(GetOut { who: me, dive: false });
    g.run(0.2);
    g.app.world_mut().write_message(Release { entity: car, to: OWNER });
    // A few steps away it still stands there, until they turn their back.
    let at = dealer::SELL_BAY.at + Vec2::new(0.0, -20.0);
    let eye = Vec3::new(at.x, 2.0, at.y);
    *g.res_mut::<View>() = View { eye, forward: Vec3::Z };
    g.walk_to(at);
    g.run(0.3);
    assert!(g.app.world().get_entity(car).is_ok(), "it vanished before their eyes");
    g.res_mut::<View>().forward = Vec3::NEG_Z;
    g.run(0.3);
    assert!(g.app.world().get_entity(car).is_err(), "nobody drove it off");
}

#[test]
fn a_registered_car_is_the_players_but_the_dealer_knows_its_papers() {
    use Action::*;
    let mut g = Game::new("register", counter_of("dealer"));
    let car = g.stranger("linden_saloon", Vec2::new(228.0, 250.0));
    g.drive(car, respray::BAY.at);
    // Before the tuning and the way out.
    let rows = g.res::<Menu>().rows.len();
    assert!(g.res::<Menu>().rows[rows - 3].text.starts_with("Register"));
    let down = vec![Down; rows - 3];
    g.press(&down);
    g.press(&[Accept, Accept]);
    g.run(0.1);
    let fee = respray::fee(dealer::list_price("linden_saloon"));
    assert_eq!(g.cash(), 350 - fee);
    let [(same, id)] = g.mine()[..] else { panic!("one car") };
    assert!(same == car && g.app.world().get::<Yours>(car).is_some());
    let kept = g.res::<Garaged>().fleet.get(id).unwrap().clone();
    assert!(kept.yours() && kept.stolen);
    let mine = g.app.world().get::<Mine>(car).copied();
    assert!(!cars::papers(mine.as_ref(), g.res::<Garaged>()), "no gain in it");
}

#[test]
fn a_lost_car_is_fetched_for_a_fee() {
    use Action::*;
    let mut g = Game::new("tow", Vec2::new(0.0, 0.0));
    let at = Vec3::new(20.0, 0.0, 0.0);
    g.res_mut::<Garaged>().fleet.add("mote_hatch", 5, 0.5, Place::Street { at, yaw: 1.0 });
    g.run(0.3);
    let [(car, _)] = g.mine()[..] else { panic!("one car") };
    assert_eq!(g.app.world().get::<Vehicle>(car).unwrap().shape, 0.5, "as worn as it was");
    // Far away the body goes and the car stays his; a body somebody else removed is towed.
    g.walk_to(Vec2::new(500.0, 0.0));
    assert!(g.mine().is_empty() && matches!(g.place(), Place::Street { .. }));
    g.walk_to(Vec2::ZERO);
    let [(car, _)] = g.mine()[..] else { panic!("back again") };
    g.app.world_mut().despawn(car);
    g.run(0.2);
    assert_eq!(g.place(), &Place::Towed);
    g.walk_to(counter_of("tow-lot"));
    g.press(&[Interact, Accept, Accept, Accept, Accept]);
    g.run(0.2);
    assert_eq!(g.cash(), 350 - 150);
    let [(car, _)] = g.mine()[..] else { panic!("on the lot") };
    assert!(flat(g.app.world().get::<Body>(car).unwrap().at).distance(TOW_SPOT.at) < 0.1);
}

#[test]
fn a_car_he_has_driven_is_still_his_when_he_walks_away() {
    let mut g = Game::new("left", Vec2::ZERO);
    g.res_mut::<Garaged>().fleet.add("mote_hatch", 5, 1.0, Place::Street { at: Vec3::new(20.0, 0.0, 0.0), yaw: 1.0 });
    g.run(0.3);
    let [(car, _)] = g.mine()[..] else { panic!("one car") };
    let owner = |g: &Game| g.app.world().get::<Owner>(car).unwrap().0;
    // As core does it: the car is core's from the first grip, and rolls out when he has left it.
    g.app.world_mut().entity_mut(car).insert((Owner("core"), Motion::Free));
    g.drive(car, Vec2::new(40.0, 0.0));
    assert_eq!(owner(&g), "core", "not while he drives");
    let who = g.me;
    g.app.world_mut().write_message(GetOut { who, dive: false });
    g.run(0.3);
    assert_eq!(owner(&g), "core", "not while it rolls");
    g.app.world_mut().entity_mut(car).insert(Motion::Still);
    g.run(0.3);
    assert_eq!(owner(&g), OWNER);
    g.walk_to(Vec2::new(500.0, 0.0));
    assert!(g.mine().is_empty() && matches!(g.place(), Place::Street { at, .. } if at.x == 40.0), "{:?}", g.place());
    g.walk_to(Vec2::ZERO);
    assert_eq!(g.mine().len(), 1, "where he left it");
}

#[test]
fn a_game_is_loaded_out_of_a_car_at_full_speed() {
    let mut g = Game::new("fast", Vec2::new(5.0, 5.0));
    g.app.world_mut().write_message(wants::SaveSlot { slot: 1, load: false });
    g.run(0.3);
    let car = g.stranger("skarv_gt", Vec2::new(90.0, 0.0));
    g.drive(car, Vec2::new(90.0, 0.0));
    g.app.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::X * 30.0;
    g.app.world_mut().write_message(wants::SaveSlot { slot: 1, load: true });
    g.run(1.0);
    let me = g.app.world().entity(g.me);
    assert!(me.get::<Seated>().is_none() && flat(me.get::<Body>().unwrap().at) == Vec2::new(5.0, 5.0));
    g.app.world_mut().write_message(wants::SaveSlot { slot: 2, load: false });
    g.run(0.3);
    assert!(g.heard("Game saved · Slot 2") && !g.heard("Can't save now"), "{:?}", g.res::<Heard>().notices);
}

#[test]
fn a_broken_save_changes_nothing() {
    let mut g = Game::new("bad", Vec2::ZERO);
    let store = Store::new(&g._folder.0);
    std::fs::create_dir_all(&g._folder.0).unwrap();
    std::fs::write(store.path(1), "{ \"schema\": \"opencity-bevy.save\", \"version\": 1, ").unwrap();
    for (slot, text) in [(1, "Slot 1 cannot be loaded"), (3, "Slot 3 is empty")] {
        g.app.world_mut().write_message(wants::SaveSlot { slot, load: true });
        g.run(0.2);
        assert!(g.heard(text), "{:?}", g.res::<Heard>().notices);
    }
    assert_eq!(g.cash(), 350);
    assert!(g.app.world().resource::<Messages<Restored>>().is_empty());
    // From the pause menu: our slots, where only a full one can be loaded.
    g.res_mut::<Pressed>().focus = Focus::Paused;
    g.app.world_mut().write_message(SaveRequest { load: false });
    g.press(&[Action::Phone]);
    assert_eq!((g.res::<Menu>().title.as_str(), g.res::<Pressed>().focus), ("Save game", Focus::Paused));
    // An empty one asks nothing, a full one does.
    assert_eq!(g.res::<Menu>().rows[1].text, "Save to Slot 2 (empty)");
    g.press(&[Action::Down, Action::Accept]);
    g.run(0.3);
    assert_eq!(g.res::<Pressed>().focus, Focus::Game);
    assert!(g.heard("Game saved · Slot 2"));
    assert_eq!(store.read(2).map(|f: SaveFile| f.cash), Ok(350));
}

/// The disk is free again a moment later, while the game waits for it.
fn soon(disk: Turn) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(50));
        drop(disk);
    })
}

#[test]
fn the_game_goes_on_while_a_slow_disk_saves_one_file_after_the_other() {
    let mut g = Game::new("slow", Vec2::ZERO);
    let store = Store::new(&g._folder.0);
    let disk = Turn::take(&g._folder.0);
    g.ask(1, false, 6);
    g.res_mut::<Wallet>().cash = 7;
    g.ask(2, false, 6);
    assert!(g.res::<Heard>().notices.is_empty(), "it is not saved yet: {:?}", g.res::<Heard>().notices);
    assert!(store.is_writing() && !store.path(1).exists() && !store.path(2).exists());
    drop(disk);
    g.run(0.1);
    assert_eq!(g.res::<Heard>().answers, ["Game saved · Slot 1", "Game saved · Slot 2"]);
    assert_eq!([1, 2].map(|slot| store.read(slot).map(|f| f.cash)), [Ok(350), Ok(7)]);
    // What goes wrong over there is told as well, and the old file stays.
    g.res_mut::<Wallet>().cash = -1;
    g.ask(1, false, 3);
    g.run(0.1);
    assert_eq!(g.res::<Heard>().answers[2..], ["Save failed"]);
    assert_eq!(store.read(1).map(|f| f.cash), Ok(350));
}

#[test]
fn a_load_right_after_a_save_brings_the_new_file() {
    let mut g = Game::new("at-once", Vec2::ZERO);
    g.ask(1, false, 3);
    g.run(0.1);
    g.res_mut::<Wallet>().cash = 500;
    let disk = Turn::take(&g._folder.0);
    g.ask(1, false, 3);
    g.res_mut::<Wallet>().cash = 7;
    let free = soon(disk);
    g.ask(1, true, 2);
    free.join().unwrap();
    assert_eq!(g.cash(), 500);
    assert_eq!(g.res::<Heard>().answers, ["Game saved · Slot 1", "Game saved · Slot 1", "Loaded"]);
}

#[test]
fn whoever_leaves_at_once_has_his_save() {
    let mut g = Game::new("leave", Vec2::ZERO);
    let path = Store::new(&g._folder.0).path(3);
    let disk = Turn::take(&g._folder.0);
    g.ask(3, false, 3);
    assert!(!path.exists());
    g.app.world_mut().write_message(AppExit::Success);
    let free = soon(disk);
    g.app.update();
    // Not through the store, which would wait for it.
    let text = std::fs::read_to_string(&path).expect("it is there when the last frame is over");
    assert_eq!(SaveFile::parse(&text).map(|f| f.cash), Ok(350));
    assert_eq!(std::fs::read_dir(&g._folder.0).unwrap().count(), 1, "nothing is left lying about");
    free.join().unwrap();
}

#[test]
fn cars_stand_at_the_kerb_and_complain_when_broken_into() {
    let mut g = Game::new("kerb", Vec2::new(130.0, 122.0));
    g.res_mut::<ParkCars>().0 = true;
    g.run(6.0);
    let list = |g: &mut Game| {
        let q = |q: Query<(Entity, &parked::Parked, &Body)>| q.iter().map(|(e, p, b)| (e, p.alarmed, b.at)).collect::<Vec<_>>();
        g.app.world_mut().run_system_once(q).unwrap()
    };
    let cars = list(&mut g);
    assert!((40..=crate::parking::MOST).contains(&cars.len()), "{}", cars.len());
    let close = cars.iter().enumerate().any(|(i, a)| cars[..i].iter().any(|b| a.2.distance(b.2) < 4.5));
    assert!(!close, "two cars in one place");
    let (car, _, at) = *cars.iter().find(|c| c.1).expect("some car has an alarm");
    g.drive(car, flat(at));
    assert_eq!(g.app.world().get::<Vehicle>(car).unwrap().blinker, 2);
    g.app.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::Z * 5.0;
    g.run(5.0);
    let v = g.app.world().get::<Vehicle>(car).unwrap();
    assert!(v.blinker == 0 && !v.horn, "it gives up when driven");
    // Far away the street is empty again, but for the car he took.
    g.walk_to(Vec2::new(5000.0, 0.0));
    g.run(1.0);
    assert!(list(&mut g).is_empty());
}

#[test]
fn parked_cars_follow_the_quality_where_nobody_looks() {
    let me = Vec2::new(130.0, 122.0);
    let mut g = Game::new("kerbs-by-quality", me);
    g.res_mut::<ParkCars>().0 = true;
    let view = View { eye: Vec3::new(me.x, 2.0, me.y), forward: Vec3::X };
    g.app.insert_resource(view);
    g.run(6.0);
    let list = |g: &mut Game| {
        let q = |q: Query<(&parked::Parked, &Body)>| q.iter().map(|(p, b)| (p.slot, b.at)).collect::<Vec<_>>();
        g.app.world_mut().run_system_once(q).unwrap()
    };
    let seen = |at: Vec3| (at - view.eye).normalize().dot(Vec3::X) > 0.45;
    let usual = list(&mut g);
    // Lower: the ones he sees stay, and so do those near him; of the others about half.
    g.app.insert_resource(Plenty(0));
    g.run(40.0);
    let low = list(&mut g);
    let left = |c: &&(usize, Vec3)| low.iter().any(|l| l.0 == c.0);
    assert!(usual.iter().filter(|c| seen(c.1) || flat(c.1).distance(me) < 40.0).all(|c| left(&c)));
    assert!(low.len() + 8 < usual.len() && low.iter().all(|l| usual.contains(l)), "{} of {}", low.len(), usual.len());
    // Higher again, and he looks the other way: the same cars come back, but for those he would see coming.
    g.app.insert_resource(View { forward: Vec3::NEG_X, ..view });
    g.app.insert_resource(Plenty(1));
    g.run(10.0);
    let back = list(&mut g);
    assert!(back.iter().all(|b| low.contains(b) || (b.1 - view.eye).normalize().x > -0.45), "a car comes before his eyes");
    assert!(back.iter().all(|b| usual.iter().any(|u| u.0 == b.0)));
    g.app.insert_resource(view);
    g.run(10.0);
    assert!(list(&mut g).len() + 2 >= usual.len());
}

#[test]
fn a_shop_of_his_own_pays_every_day_and_is_robbed_when_he_is_away() {
    use Action::*;
    let mut g = Game::new("shop", counter_of("barber"));
    assert_eq!(g.res::<Prompt>().text, "E  Barber · business for sale, $900");
    g.res_mut::<Wallet>().cash = 1000;
    g.press(&[Interact, Down, Accept, Accept]);
    assert!(g.heard("YOURS · Barber"));
    assert_eq!(g.cash(), 100);
    // The morning pays the takings into the account by itself, and nothing is left to collect at the counter.
    g.clock(3, 12.0);
    assert!(g.heard("Your businesses paid $300 into your account"));
    assert_eq!((g.cash(), g.res::<Wallet>().account), (100, 300), "once");
    g.press(&[Back, Back]);

    // Twice somebody comes while he is far away. The first time he goes there, the second time he does not.
    let shop = &BUSINESSES[0];
    let days: Vec<(u32, f32)> = (10..200).filter_map(|day| Some((day, shop.raid_hour(day)?))).collect();
    let till = |g: &Game| g.res::<Holdings>().0.tills["barber"];
    for (n, (day, hour)) in [days[0], *days.iter().find(|d| d.0 > days[0].0 + 1).unwrap()].into_iter().enumerate() {
        g.walk_to(Vec2::new(-200.0, 0.0));
        g.clock(day - 1, 0.0);
        // The morning banks yesterday's takings first, so the till is filled once the day has begun.
        g.clock(day, 0.0);
        g.res_mut::<Holdings>().0.tills.insert("barber".into(), 1000);
        g.clock(day, hour - 0.1);
        assert!(!g.res::<Blips>().0.contains_key("economy/raid"));
        g.clock(day, hour + 0.1);
        assert!(g.heard("Barber is being robbed") && g.res::<Blips>().0.contains_key("economy/raid"));
        if n == 0 {
            g.walk_to(counter_of("barber"));
            assert!(g.heard("They ran"), "{:?}", g.res::<Heard>().notices);
            assert_eq!(till(&g), 1000, "they ran before anything was taken");
        } else {
            g.res_mut::<Clock>().dt = 5.0;
            g.run(2.0);
            assert!(g.heard("Barber was robbed") && (400..=750).contains(&till(&g)), "{}", till(&g));
        }
        assert!(!g.res::<Blips>().0.contains_key("economy/raid"));
    }
}

#[test]
fn a_home_is_a_bed_a_save_and_a_garage() {
    use Action::*;
    let (home, garage) = (&HOMES[1], crate::garage::find("wren-flat").unwrap());
    let mut g = Game::new("home", home.door);
    assert!(g.res::<Prompt>().text.contains("Wren Flat · for sale, $4,500"), "{:?}", g.res::<Prompt>());
    g.press(&[Interact, Accept, Accept]);
    assert!(g.res::<Holdings>().0.homes.is_empty(), "too dear");
    g.res_mut::<Wallet>().cash = 5000;
    g.press(&[Accept, Accept]);
    g.run(0.3);
    assert!(g.cash() == 500 && g.heard("YOURS · Wren Flat"));
    g.press(&[Accept]);
    assert_eq!((g.app.world().get::<Health>(g.me).unwrap().now, g.res::<Menu>().title.as_str()), (100.0, "Save game"));
    g.press(&[Accept]);
    g.run(0.3);
    assert!(g.heard("Game saved · Slot 1") && g.res::<Pressed>().focus == Focus::Game);
    // One sleeps at the door of a flat too, in the dark. The new day begins while nobody can see.
    let slept = |g: &mut Game| {
        let mut darkest = 0.0f32;
        for _ in 0..100 {
            g.run(0.05);
            darkest = darkest.max(g.res::<wants::Dark>().0);
        }
        (darkest, g.res::<wants::Dark>().0, g.res::<Heard>().clock)
    };
    g.press(&[Interact]);
    g.pick("sleep");
    assert_eq!(slept(&mut g), (1.0, 0.0, Some((3, house::WAKES))));
    // His garage takes a stolen car, which has no papers for that. Somebody else's stays shut.
    let car = g.stranger("skarv_gt", Vec2::ZERO);
    g.drive(car, garage.point(0.0, 3.0));
    g.run(0.5);
    assert!(g.heard("Stored · Wren Flat Garage") && g.res::<Garaged>().fleet.cars[0].stolen);
    let other = g.stranger("mote_hatch", Vec2::ZERO);
    g.drive(other, crate::garage::find("alder").unwrap().point(0.0, 3.0));
    assert_eq!(g.res::<Garaged>().fleet.cars.len(), 1);
    // A new game has nothing, the save has the flat.
    g.res_mut::<SaveParts>().0.clear();
    g.app.world_mut().write_message(Restored);
    g.run(0.2);
    assert!(g.res::<Holdings>().0.homes.is_empty());
    g.app.world_mut().write_message(wants::SaveSlot { slot: 1, load: true });
    g.run(0.3);
    assert!(g.res::<Holdings>().0.homes.contains("wren-flat"));
}

#[test]
fn a_house_is_lived_in() {
    use Action::*;
    let i = HOUSES.iter().position(|h| h.id == "gull-cabin").unwrap();
    let h = &HOUSES[i];
    let home = HOMES.iter().find(|m| m.id == h.id).unwrap();
    let mut g = Game::new("house", home.door);
    let thing = |does| h.things().into_iter().find(|t| t.does == does).unwrap();
    let to = |g: &mut Game, does| g.walk_to(h.reach(&thing(does)));
    let act = |g: &Game| *g.app.world().get::<Act>(g.me).unwrap();
    let health = |g: &Game| g.app.world().get::<Health>(g.me).unwrap().now;
    // Nobody lives in a house that is not theirs.
    to(&mut g, Does::Coffee);
    assert!(!g.res::<Prompt>().text.contains("COFFEE"));
    g.walk_to(home.door);
    g.res_mut::<Wallet>().cash = 4000;
    g.press(&[Interact, Accept, Accept]);
    g.run(0.3);
    assert!(g.heard("YOURS · Gull Cabin") && g.res::<Pressed>().focus == Focus::Game);
    // Its door opens by itself and has no list any more.
    g.run(1.0);
    assert_eq!(g.res::<living::Living>().door(i), 1.0);
    assert!(!g.res::<Prompt>().text.contains("Gull Cabin"), "{:?}", g.res::<Prompt>());

    // Nothing to eat before there are groceries.
    to(&mut g, Does::Fridge);
    assert!(g.res::<Prompt>().text.contains("Empty"), "{:?}", g.res::<Prompt>());
    g.press(&[Interact]);
    assert_eq!(g.res::<living::Living>().does(), None);
    g.walk_to(counter_of("market"));
    g.press(&[Interact]);
    g.pick("groceries");
    g.press(&[Accept, Back, Back]);
    assert_eq!((g.res::<Holdings>().0.meals, g.cash()), (6, 4000 - 3200 - 24));
    to(&mut g, Does::Fridge);
    g.app.world_mut().get_mut::<Health>(g.me).unwrap().now = 20.0;
    g.press(&[Interact]);
    g.run(3.0);
    assert!(g.app.world().get::<Pastime>(g.me).is_some() && health(&g) == 20.0, "it takes its time");
    g.run(5.0);
    assert_eq!((health(&g), g.res::<Holdings>().0.meals), (20.0 + house::MEAL, 5));
    assert!(g.app.world().get::<Pastime>(g.me).is_none());

    // Fish they carry can go in, as many meals as there is room for.
    g.res_mut::<wants::FreshFood>().0 = 9;
    g.run(0.1);
    assert!(g.res::<Prompt>().text.contains("PUT YOUR FISH IN · 7 meals"), "{:?}", g.res::<Prompt>());
    g.press(&[Reload]);
    assert_eq!(g.app.world_mut().resource_mut::<Messages<wants::StoreFood>>().drain().map(|s| s.room).collect::<Vec<_>>(), [7]);
    g.res_mut::<wants::FreshFood>().0 = 0;

    // Whoever walks off has not drunk their coffee.
    to(&mut g, Does::Coffee);
    g.press(&[Interact]);
    g.run(2.0);
    g.res_mut::<Pressed>().step = Vec2::Y;
    g.run(0.1);
    g.res_mut::<Pressed>().step = Vec2::ZERO;
    g.run(6.0);
    assert_eq!((g.res::<living::Living>().does(), health(&g)), (None, 50.0));

    // They sit down on the bed, sleep, and get up again.
    to(&mut g, Does::Bed);
    g.press(&[Interact]);
    g.pick("sleep");
    g.run(2.0);
    assert_eq!(act(&g), Act::Sit);
    let sits = flat(g.app.world().get::<Body>(g.me).unwrap().at);
    assert!(sits.distance(h.spot(&thing(Does::Bed)).0) < 0.15, "{sits}");
    g.run(5.0);
    assert_eq!((act(&g), health(&g), g.res::<wants::Dark>().0), (Act::Move, 100.0, 0.0));
    assert_eq!(g.res::<Heard>().clock, Some((3, house::WAKES)));

    // Nobody sleeps the days away.
    g.clock(3, house::WAKES + 1.0);
    g.press(&[Interact]);
    g.pick("sleep");
    assert_eq!((g.res::<living::Living>().does(), g.res::<Menu>().note.as_str()), (None, "You have only just got up"));
    g.press(&[Back, Back]);

    // The television has something to say while they sit before it, and lets them go.
    to(&mut g, Does::Tv);
    g.press(&[Interact]);
    g.run(3.0);
    assert_eq!((act(&g), g.res::<Menu>().title.as_str()), (Act::Sit, "Television"));
    g.pick("weather");
    assert!(!g.res::<Menu>().note.is_empty());
    g.press(&[Back, Back]);
    g.run(0.5);
    assert_eq!((act(&g), g.res::<Pressed>().focus), (Act::Move, Focus::Game));

    // Not while the police look for them.
    g.res_mut::<Wanted>().stars = 2;
    to(&mut g, Does::Bed);
    g.press(&[Interact]);
    g.pick("sleep");
    assert_eq!(g.res::<living::Living>().does(), None);
}

#[test]
fn life_goes_on_after_both_endings() {
    use Action::*;
    let mut g = Game::new("end", counter_of("diner-1"));
    g.end(End::Burnt);
    g.run(0.1);
    // A hot meal is eaten there: the list goes away, and it does them good when they are through.
    g.press(&[Interact, Accept, Accept]);
    assert_eq!((g.res::<Living>().does(), g.res::<Menu>().owner.as_str()), (Some(Does::Eat), ""));
    g.run(5.0);
    assert_eq!((g.cash(), g.app.world().get::<Health>(g.me).unwrap().now), (350, 74.0), "on the house");
    g.walk_to(counter_of("bank-1"));
    assert!(g.res::<Prompt>().text.contains("Closed for lunch"), "{:?}", g.res::<Prompt>());
    let door = HOMES.iter().find(|h| h.id == TOWER).unwrap().door;
    g.walk_to(door);
    assert_eq!(g.res::<Prompt>().text, "", "the tower is not his");

    g.end(End::Signed);
    g.clock(3, 12.0);
    // The rent is not at the counter any more: it is paid into the account the morning after.
    assert_eq!((g.cash(), g.res::<Wallet>().account), (350, 0));
    g.clock(4, 12.0);
    assert_eq!((g.cash(), g.res::<Wallet>().account), (350, crate::estate::RENT));
    // The lift to the roof is on his door's list.
    g.press(&[Interact]);
    g.run(2.5);
    let [(_, at, Keeper::Player)] = g.craft("kestrel_heli")[..] else { panic!("his helicopter") };
    g.pick("up");
    g.run(0.3);
    let here = g.app.world().get::<Body>(g.me).unwrap().at;
    assert!(here.distance(ROOF.0) < 0.1 && here.distance(at) < 12.0, "{here}");
    assert!(g.res::<Prompt>().text.contains("LIFT"));
    g.press(&[Interact, Accept]);
    g.run(0.3);
    assert!(flat(g.app.world().get::<Body>(g.me).unwrap().at).distance(door) < 0.1);
    // Food costs money again, and nobody says a word.
    g.walk_to(counter_of("diner-1"));
    g.press(&[Interact]);
    assert_eq!(g.res::<Menu>().rows[0].right, "$10");
}

#[test]
fn who_sells_at_a_stall_does_not_vanish_in_plain_sight() {
    let counter = counter_of("stall-beach");
    let mut g = Game::new("stall", counter + Vec2::new(35.0, 0.0));
    let sells = |g: &mut Game| {
        let there = move |q: Query<(&Body, &Person)>| {
            q.iter().filter(|(b, p)| p.role == Role::Shopkeeper && flat(b.at).distance(counter) < 2.5).count()
        };
        g.app.world_mut().run_system_once(there).unwrap()
    };
    g.res_mut::<wants::Stalls>().0 = vec!["stall-beach"];
    g.run(0.3);
    assert_eq!(sells(&mut g), 1);
    // It closes, thirty-five metres before his eyes.
    g.res_mut::<wants::Stalls>().0.clear();
    g.run(0.3);
    assert_eq!(sells(&mut g), 1);
    g.walk_to(counter + Vec2::new(75.0, 0.0));
    g.run(0.3);
    assert_eq!(sells(&mut g), 0);
}

#[test]
fn at_a_stall_somebody_sells_however_the_player_got_there() {
    let counter = counter_of("stall-beach");
    let near = counter + Vec2::new(8.0, 0.0);
    let sells = |g: &Game| {
        let i = SHOPS.iter().position(|s| s.id == "stall-beach").unwrap();
        g.res::<keepers::Staff>().posts[i].keeper.is_some()
    };
    // A cab lets the player out eight metres before it.
    let mut g = Game::new("stall-cab", counter + Vec2::new(300.0, 0.0));
    g.res_mut::<wants::Stalls>().0 = vec!["stall-beach"];
    g.run(3.0);
    assert!(!sells(&g));
    g.walk_to(near);
    assert!(sells(&g));

    // It opens while the player waits there: nobody appears before their eyes, but as soon as they look away.
    let mut g = Game::new("stall-opens", near);
    let eye = Vec3::new(near.x + 4.0, 2.0, near.y);
    *g.res_mut::<View>() = View { eye, forward: Vec3::NEG_X };
    g.run(3.0);
    g.res_mut::<wants::Stalls>().0 = vec!["stall-beach"];
    g.run(1.0);
    assert!(!sells(&g));
    g.res_mut::<View>().forward = Vec3::X;
    g.run(0.2);
    assert!(sells(&g));
}

#[test]
fn the_broker_brings_boats_and_aircraft() {
    use Action::*;
    let mut g = Game::new("broker", counter_of("broker"));
    g.res_mut::<Wallet>().cash = 10_000;
    g.press(&[Interact, Accept, Accept]);
    g.run(0.2);
    let [(_, at, Keeper::Player)] = g.craft("gannet_jetski")[..] else { panic!("one boat") };
    assert!(g.cash() == 9_100 && flat(at).distance(craft::BERTHS[0].place(0.61)) < 0.1);
    g.press(&[Down; 7]);
    g.press(&[Accept, Accept, Accept]);
    assert_eq!(g.cash(), 4_300, "one is enough");
    g.run(2.5);
    let model = "drift_ultralight";
    let stand = craft::stands(&g.res::<Holdings>().0, End::Open)[0];
    let [(plane, at, Keeper::Player)] = g.craft(model)[..] else { panic!("one aircraft") };
    assert_eq!(at, stand.at);
    // A mission may borrow it and put it elsewhere.
    let borrow = |g: &mut Game, keeper| g.app.world_mut().get_mut::<Vehicle>(plane).unwrap().keeper = keeper;
    borrow(&mut g, Keeper::Story);
    g.app.world_mut().get_mut::<Body>(plane).unwrap().at = stand.at + Vec3::X * 22.0;
    g.run(2.5);
    assert!(g.app.world().get_entity(plane).is_ok(), "the mission needs it");
    borrow(&mut g, Keeper::Player);
    // Left somewhere far away it is back on its place.
    g.app.world_mut().get_mut::<Body>(plane).unwrap().at = Vec3::new(0.0, 0.0, 300.0);
    g.run(2.5);
    let [(other, at, _)] = g.craft(model)[..] else { panic!("still one") };
    assert!(other != plane && at == stand.at);
}

#[test]
fn the_dealer_orders_from_his_catalogue() {
    use Action::*;
    let mut g = Game::new("catalogue", counter_of("dealer"));
    g.press(&[Interact]);
    let first = g.res::<Menu>().rows.iter().position(|r| r.text == "Order Bobbin").expect("it is on the list");
    g.press(&vec![Down; first]);
    g.press(&[Accept, Accept]);
    assert_eq!(g.cash(), 350 - 190);
    g.press(&[Back, Back]);
    g.run(0.3);
    let [(car, _)] = g.mine()[..] else { panic!("one car") };
    assert!(flat(g.app.world().get::<Body>(car).unwrap().at).distance(dealer::DELIVERY.at) < 0.1, "it stands in the yard");
    assert_eq!(g.app.world().get::<Vehicle>(car).unwrap().model, "bobbin_city");
    // The next one has no room before this one is gone.
    g.press(&[Interact]);
    g.press(&vec![Down; first + 1]);
    g.press(&[Accept, Accept]);
    assert_eq!((g.cash(), g.mine().len()), (160, 1));
}

#[test]
fn the_respray_bay_leads_to_the_workshop() {
    use Action::*;
    let mut g = Game::new("workshop", counter_of("dealer"));
    let car = g.stranger("linden_saloon", Vec2::new(228.0, 250.0));
    g.drive(car, respray::BAY.at);
    // The last row but "Leave".
    g.press(&[Up, Up, Accept]);
    let asked = g.res::<Messages<wants::Workshop>>();
    assert!(!asked.is_empty() && g.res::<Menu>().owner.is_empty(), "our menu makes room for its page");
    assert_eq!(g.cash(), 350, "looking costs nothing");
}

fn order(g: &mut Game, order: wants::LayAside) {
    g.app.world_mut().write_message(order);
    g.run(0.3);
}

#[test]
fn what_is_played_while_the_game_lies_aside_does_not_count() {
    let home = Vec2::new(5.0, 5.0);
    let mut g = Game::new("aside", home);
    let store = Store::new(&g._folder.0);
    let at = Vec3::new(20.0, 0.0, 0.0);
    g.res_mut::<Garaged>().fleet.add("mote_hatch", 5, 0.5, Place::Street { at, yaw: 1.0 });
    g.run(0.3);
    order(&mut g, wants::LayAside::Keep);
    assert!(g.res::<saving::Disk>().laid_aside() && store.read(0).is_err());
    assert!(g.res::<Heard>().notices.is_empty(), "nobody is told of it: {:?}", g.res::<Heard>().notices);

    // The mission is won, the money is gone, the car is wrecked, and he is somewhere else.
    g.app.world_mut().write_message(MissionStarted { id: "m1".into() });
    g.run(0.1);
    g.app.world_mut().write_message(MissionEnded { id: "m1".into(), won: true });
    let [(car, _)] = g.mine()[..] else { panic!("one car") };
    g.app.world_mut().get_mut::<Vehicle>(car).unwrap().shape = 0.0;
    g.res_mut::<Wallet>().cash = 7;
    g.res_mut::<SaveParts>().0.clear();
    g.app.world_mut().get_mut::<Health>(g.me).unwrap().now = 3.0;
    g.clock(4, 3.0);
    g.walk_to(Vec2::new(90.0, 0.0));
    assert!(g.res::<Garaged>().fleet.cars.is_empty() && g.res::<Garaged>().wrecks() == ["Mote Hatch"]);
    assert!(g.res::<saving::Disk>().missions.is_empty() && store.read(0).is_err(), "no save by itself");
    g.app.world_mut().write_message(SaveRequest { load: false });
    g.run(0.3);
    assert_eq!(g.res::<Heard>().answers, ["Can't save during a mission"]);
    assert!(store.read(0).is_err());

    order(&mut g, wants::LayAside::Back);
    let me = g.app.world().entity(g.me);
    assert_eq!((flat(me.get::<Body>().unwrap().at), me.get::<Health>().unwrap().now), (home, 40.0));
    assert_eq!((g.cash(), g.res::<Heard>().clock.map(|c| c.0), g.res::<Heard>().cleared), (350, Some(2), 1));
    assert_eq!(g.res::<SaveParts>().0["radio"]["station"], 3);
    let garaged = g.res::<Garaged>();
    assert!(garaged.fleet.cars.len() == 1 && garaged.fleet.cars[0].shape == 0.5 && garaged.wrecks().is_empty());
    assert!(!g.res::<saving::Disk>().laid_aside() && !g.heard("Loaded"));
    // What he asked for in between is saved now, and it is the game he had before.
    g.run(0.3);
    assert_eq!(store.read(0).map(|f: SaveFile| (f.cash, f.missions.len())), Ok((350, 0)));
}

#[test]
fn a_game_is_laid_aside_only_when_it_could_be_saved_and_can_be_forgotten() {
    use wants::LayAside::*;
    let mut g = Game::new("forget", Vec2::ZERO);
    let aside = |g: &Game| g.res::<saving::Disk>().laid_aside();
    g.res_mut::<Wanted>().stars = 2;
    order(&mut g, Keep);
    assert!(!aside(&g) && g.res::<Heard>().notices.is_empty(), "whoever asked waits, and he is told nothing");
    g.res_mut::<Wanted>().stars = 0;
    g.app.world_mut().write_message(wants::SaveSlot { slot: 1, load: false });
    g.run(0.3);

    order(&mut g, Keep);
    assert!(aside(&g));
    order(&mut g, wants::LayAside::Drop);
    g.res_mut::<Wallet>().cash = 7;
    order(&mut g, Back);
    assert!(!aside(&g) && g.cash() == 7 && g.res::<Heard>().cleared == 0, "there is nothing to come back");

    // Another save is loaded: what lay aside is of no use any more.
    order(&mut g, Keep);
    assert!(aside(&g));
    g.app.world_mut().write_message(wants::SaveSlot { slot: 1, load: true });
    g.run(0.3);
    assert!(!aside(&g) && g.cash() == 350 && g.heard("Loaded"));
}

/// Has one of his cars set down, and tells what came of it.
fn fetch(g: &mut Game, id: u32, x: f32, to: Option<&'static str>) -> Option<Entity> {
    g.app.world_mut().write_message(wants::FetchCar { id, at: Vec3::new(x, 0.0, 0.0), yaw: 0.5, to });
    g.app.update();
    let answers = g.res::<Messages<wants::CarFetched>>();
    let answer = answers.iter_current_update_messages().last().expect("always an answer");
    assert_eq!(answer.id, id);
    answer.body
}

#[test]
fn his_car_is_set_down_where_somebody_wants_it() {
    let mut g = Game::new("fetch", Vec2::ZERO);
    let id = g.res_mut::<Garaged>().fleet.add("mote_hatch", 5, 0.5, Place::Street { at: Vec3::new(20.0, 0.0, 0.0), yaw: 1.0 });
    g.run(0.3);
    let [(car, _)] = g.mine()[..] else { panic!("one car") };
    // It stands near by already: the same body, awake and lent out.
    assert_eq!(fetch(&mut g, id, 60.0, Some("missions")), Some(car));
    let look = |g: &Game, car: Entity| {
        let e = g.app.world().entity(car);
        (e.get::<Owner>().unwrap().0, *e.get::<Motion>().unwrap(), e.get::<Body>().unwrap().at.x)
    };
    assert_eq!(look(&g, car), ("missions", Motion::Free, 60.0));
    g.run(1.0);
    assert_eq!((g.mine(), look(&g, car).0), (vec![(car, id)], "missions"), "theirs until they are done");
    g.app.world_mut().write_message(Release { entity: car, to: OWNER });
    g.run(0.2);

    // He is far away, and it has no body: it gets one there, as worn as it was, and there is still only one.
    g.walk_to(Vec2::new(500.0, 0.0));
    assert!(g.mine().is_empty());
    let other = fetch(&mut g, id, 520.0, None).expect("a new body");
    g.run(0.3);
    assert_eq!((g.mine(), look(&g, other)), (vec![(other, id)], (OWNER, Motion::Still, 520.0)));
    assert_eq!(g.app.world().get::<Vehicle>(other).unwrap().shape, 0.5);
    assert!(matches!(g.place(), Place::Street { at, .. } if at.x == 520.0) && !g.heard("towed"));
}

#[test]
fn a_car_that_cannot_be_fetched_stays_where_it_is() {
    let mut g = Game::new("no-fetch", Vec2::ZERO);
    let lost = g.res_mut::<Garaged>().fleet.add("mote_hatch", 5, 1.0, Place::Towed);
    let near = g.res_mut::<Garaged>().fleet.add("mote_hatch", 5, 1.0, Place::Street { at: Vec3::new(20.0, 0.0, 0.0), yaw: 1.0 });
    g.run(0.3);
    let [(car, _)] = g.mine()[..] else { panic!("one car") };
    assert_eq!((fetch(&mut g, lost, 60.0, None), fetch(&mut g, 99, 60.0, None)), (None, None));
    assert_eq!(g.place(), &Place::Towed);
    g.drive(car, Vec2::new(30.0, 0.0));
    assert_eq!(fetch(&mut g, near, 60.0, Some("missions")), None, "he sits in it");
    assert_eq!(g.app.world().get::<Body>(car).unwrap().at.x, 30.0);
}

#[test]
fn what_somebody_else_left_in_the_lane_is_not_towed() {
    use oc_city::export::{Bounds, Rect, Tile};
    let mut g = Game::new("brought", Vec2::ZERO);
    let bounds = Bounds { min_x: -100.0, min_z: -100.0, max_x: 100.0, max_z: 100.0 };
    let asphalt = Rect { x0: -50.0, z0: -50.0, x1: 100.0, z1: 50.0, kind: 0 };
    let tile = Tile {
        key: "0,0".into(),
        bounds,
        roads: vec![asphalt],
        slabs: vec![],
        houses: vec![],
        known: vec![],
        flats: vec![],
        boxes: vec![],
        trees: vec![],
        facades: vec![],
        sites: 0,
        props: vec![],
        lamps: vec![],
        signal_poles: vec![],
    };
    let city = City { tiles: vec![tile], parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
    g.app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(Vec::new())), folder: "".into() });
    let id = g.res_mut::<Garaged>().fleet.add("mote_hatch", 5, 1.0, Place::Street { at: Vec3::new(20.0, 0.0, 0.0), yaw: 1.0 });
    g.run(0.3);
    let car = fetch(&mut g, id, 30.0, None).expect("it stands there");
    g.walk_to(Vec2::new(500.0, 0.0));
    assert!(g.mine().is_empty() && matches!(g.place(), Place::Street { .. }) && !g.heard("towed"), "he did not leave it there");
    // The same place, but now he has driven it there himself.
    g.walk_to(Vec2::ZERO);
    let [(again, _)] = g.mine()[..] else { panic!("back again") };
    assert!(again != car);
    g.drive(again, Vec2::new(30.0, 0.0));
    g.app.world_mut().write_message(GetOut { who: g.me, dive: false });
    g.run(0.3);
    g.walk_to(Vec2::new(500.0, 0.0));
    assert!(g.place() == &Place::Towed && g.heard("Your Mote Hatch was towed"));
}

/// From now on the player has this before their eyes when they press a key.
fn reads(g: &mut Game, line: &str) {
    let line = line.to_string();
    let read = move |mut p: ResMut<Prompt>| p.was = Some([line.clone(), String::new()]);
    g.app.add_systems(Update, read.after(Phase::Input).before(Phase::Think));
}
const OTHER: &str = "E  START THE LONG WAY HOME";

#[test]
fn a_door_opens_only_to_whoever_has_read_its_line() {
    for (i, at) in [counter_of("market"), HOMES[1].door].into_iter().enumerate() {
        for shown in [false, true] {
            let mut g = Game::new(&format!("read-{i}-{shown}"), at);
            let own = g.res::<Prompt>().text.clone();
            assert!(own.starts_with("E  "), "{own}");
            reads(&mut g, if shown { &own } else { OTHER });
            g.press(&[Action::Interact]);
            assert_eq!(g.res::<Menu>().owner == OWNER, shown, "{own}");
        }
    }
}

#[test]
fn a_car_in_the_bay_is_not_painted_again_for_another_key() {
    for shown in [false, true] {
        let mut g = Game::new(&format!("again-{shown}"), counter_of("dealer"));
        let car = g.stranger("linden_saloon", Vec2::new(228.0, 250.0));
        g.drive(car, respray::BAY.at);
        assert_eq!(g.res::<Menu>().title, respray::NAME, "whoever drives in is asked");
        g.press(&[Action::Back, Action::Back]);
        g.run(0.2);
        assert_eq!(g.res::<Menu>().owner, "");
        let own = g.res::<Prompt>().text.clone();
        assert_eq!(own, format!("E  {}", respray::NAME));
        reads(&mut g, if shown { &own } else { OTHER });
        g.press(&[Action::Interact]);
        assert_eq!(g.res::<Menu>().owner == OWNER, shown);
    }
}

#[test]
fn the_bag_is_taken_early_only_by_whoever_has_read_that_line() {
    for shown in [false, true] {
        let mut g = Game::new(&format!("bag-{shown}"), counter_of("gas-1"));
        let staff = |q: Query<(&Body, &Person)>| q.iter().find(|(_, p)| p.role == Role::Shopkeeper).map(|(b, _)| b.at).unwrap();
        let at = g.app.world_mut().run_system_once(staff).unwrap();
        let eye = g.app.world().get::<Body>(g.me).unwrap().at + Vec3::Y * 1.6;
        *g.res_mut::<View>() = View { eye, forward: (at + Vec3::Y * 1.4 - eye).normalize() };
        *g.res_mut::<Held>() = Held { weapon: "pistol".into(), aiming: true, ..default() };
        g.run(1.5);
        let own = g.res::<Prompt>().text.clone();
        assert!(own.starts_with("E  TAKE THE BAG · "), "{own}");
        let cash = g.cash();
        reads(&mut g, if shown { &own } else { OTHER });
        g.press(&[Action::Interact]);
        g.run(0.1);
        assert_eq!(g.cash() > cash, shown, "{own}");
    }
}

#[test]
fn a_parked_car_is_not_taken_from_under_a_friend() {
    let me = Vec2::new(130.0, 122.0);
    let mut g = Game::new("kerbs-friend", me);
    g.res_mut::<ParkCars>().0 = true;
    g.run(6.0);
    let list = |g: &mut Game| {
        let q = |q: Query<Entity, With<parked::Parked>>| q.iter().collect::<std::collections::BTreeSet<_>>();
        g.app.world_mut().run_system_once(q).unwrap()
    };
    let before = list(&mut g);
    // The friend is nearer to every place, and there is no camera: nothing here is looked at.
    let here = Vec3::new(me.x, 0.0, me.y);
    g.app.insert_resource(Turf { me: here + Vec3::X * 1000.0, others: vec![(here, 0.0)] });
    g.run(30.0);
    assert!(before.is_subset(&list(&mut g)), "cars went with a friend beside them");
    // I leave, and the friend stays: so do the cars.
    g.walk_to(me + Vec2::new(300.0, 0.0));
    g.run(10.0);
    assert!(before.is_subset(&list(&mut g)), "cars went as I left, with a friend beside them");
    // Nobody stays: the street is cleared.
    g.walk_to(me + Vec2::new(2000.0, 0.0));
    g.app.insert_resource(Turf { me: here + Vec3::X * 2000.0, others: vec![(here - Vec3::X * 2000.0, 0.0)] });
    g.run(5.0);
    assert!(before.is_disjoint(&list(&mut g)));
}

/// The master of a group parks the cars of a mate's street, where the mate does not look; a follower parks none.
#[test]
fn only_the_master_of_a_group_parks_cars() {
    let me = Vec2::new(130.0, 122.0);
    for follows in [false, true] {
        let mut g = Game::new("kerbs-group", me);
        let here = Vec3::new(me.x, 0.0, me.y);
        // A mate nearer to every place than this player, looking away from them all.
        g.app.insert_resource(Turf { me: here + Vec3::X * 150.0, others: vec![(here, 0.0)] });
        g.app.insert_resource(PlayGroup { mates: vec![here], looks: vec![std::f32::consts::PI], follows });
        g.res_mut::<ParkCars>().0 = true;
        g.run(8.0);
        let q = |q: Query<Entity, With<parked::Parked>>| q.iter().count();
        let parked = g.app.world_mut().run_system_once(q).unwrap();
        assert_eq!(parked > 0, !follows, "follows {follows}: {parked} parked");
    }
}

#[test]
fn a_car_on_the_lot_is_not_taken_from_under_a_friend() {
    let stand = dealer::stand(1).0;
    let mut g = Game::new("lot-friend", stand + Vec2::new(-1.6, 0.0));
    g.run(0.5);
    let car = on_stand(&mut g, 1);
    let friend = Vec3::new(stand.x, 0.0, stand.y);
    g.app.insert_resource(Turf { me: friend + Vec3::X * 1000.0, others: vec![(friend, 0.0)] });
    g.walk_to(stand + Vec2::new(1000.0, 0.0));
    g.run(2.0);
    assert!(g.app.world().get_entity(car).is_ok(), "the car went with a friend beside it");
    // The friend leaves too.
    g.app.world_mut().remove_resource::<Turf>();
    g.run(1.0);
    assert!(g.app.world().get_entity(car).is_err());
}
