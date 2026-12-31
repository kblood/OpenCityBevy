//! The plugin with a few lines of core and of the missions.

use super::*;
use crate::people::{Favour, PEOPLE};
use bevy::ecs::message::Messages;
use oc_city::{
    collide::{Kind, Obb, World as Solids},
    export::City,
};
use std::sync::Arc;

const DT: f32 = 0.05;

#[derive(Resource, Default)]
struct Heard {
    made: Vec<(Entity, u32)>,
    cars: Vec<Entity>,
    begun: Vec<Begin>,
    released: Vec<(Entity, &'static str)>,
    blocks: BTreeMap<String, usize>,
    favours: Vec<Favoured>,
    told: Vec<String>,
    said: Vec<String>,
    marks: Vec<Vec2>,
}
struct Game {
    app: App,
    me: Entity,
}

fn small_core(
    mut commands: Commands,
    (mut people, mut cars, mut release): (MessageReader<MakePerson>, MessageReader<MakeCar>, MessageReader<Release>),
    mut teleport: MessageReader<Teleport>,
    mut bodies: Query<(&mut Body, Option<&Walk>)>,
    mut heard: ResMut<Heard>,
) {
    for m in people.read() {
        heard.made.push((m.entity, m.seed));
        let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(0.3, 0.9, 0.3), ..default() };
        commands.entity(m.entity).insert((
            body,
            oc_contract::Person { role: m.role, seed: m.seed },
            Owner(m.owner),
            Act::Move,
            Walk::default(),
        ));
    }
    for m in cars.read() {
        heard.cars.push(m.entity);
        let v = Vehicle { model: m.model.clone(), keeper: m.keeper, shape: 1.0, ..default() };
        commands.entity(m.entity).insert((Body { at: m.at, yaw: m.yaw, half: Vec3::new(1.0, 0.6, 2.2), ..default() }, v, Owner(m.owner)));
    }
    for m in release.read() {
        heard.released.push((m.entity, m.to));
        commands.entity(m.entity).insert(Owner(m.to));
    }
    for m in teleport.read() {
        if let Ok((mut b, _)) = bodies.get_mut(m.who) {
            b.at = m.at;
        }
    }
    for (mut b, w) in &mut bodies {
        if let Some(w) = w {
            b.at += Vec3::new(w.way.x, 0.0, w.way.y) * w.speed * DT;
        }
    }
}

type News<'w, 's> = (
    MessageReader<'w, 's, Begin>,
    MessageReader<'w, 's, Blocks>,
    MessageReader<'w, 's, Favoured>,
    MessageReader<'w, 's, Notice>,
    MessageReader<'w, 's, Say>,
    MessageReader<'w, 's, MarkMap>,
);
fn hear(mut h: ResMut<Heard>, (mut begin, mut blocks, mut favours, mut notices, mut says, mut marks): News) {
    h.begun.extend(begin.read());
    h.blocks.extend(blocks.read().map(|b| (b.key.clone(), b.blocks.len())));
    h.favours.extend(favours.read());
    h.told.extend(notices.read().map(|n| n.text.clone()));
    h.said.extend(says.read().map(|s| s.text.clone()));
    h.marks.extend(marks.read().map(|m| m.0));
}

macro_rules! messages {
    ($app:ident: $($m:ty),*) => { $($app.add_message::<$m>();)* };
}

/// Where somebody stands at two in the afternoon.
fn noon(p: &Person) -> Vec2 {
    p.day[1].at.into()
}

impl Game {
    /// The player stands far from everybody, and nothing is done yet.
    fn new() -> Game {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        messages!(app: MakePerson, MakeCar, Release, GetOut, Teleport, Hurt, Died, Alarm, Notice, Say, PlaySound);
        messages!(app: MissionStarted, MissionEnded, Saving, Restored);
        use Phase::*;
        app.configure_sets(Update, (Input, Think, Move, Contact, React, Show).chain());
        app.init_resource::<Held>().init_resource::<Pressed>().init_resource::<Prompt>().init_resource::<Blips>().init_resource::<Menu>();
        app.init_resource::<SaveParts>().init_resource::<Wanted>().init_resource::<Heard>();
        app.insert_resource(View { eye: Vec3::new(0.0, 2.0, 2000.0), forward: Vec3::X });
        app.insert_resource(Clock { seconds: 0.0, dt: DT, day: 1, hour: 14.0 });
        let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(Vec::new())), folder: "no".into() });
        app.add_plugins(ErrandsPlugin);
        app.add_systems(Update, (small_core.in_set(Move), hear.in_set(Show)));
        let tick = |mut p: ResMut<Prompt>, mut c: ResMut<Clock>| {
            *p = Prompt::default();
            c.seconds += f64::from(c.dt);
        };
        app.add_systems(Update, tick.in_set(Input));
        app.add_systems(Update, (|mut p: ResMut<Pressed>| p.just.clear()).after(Show));
        let body = Body { at: Vec3::new(0.0, 0.0, 2000.0), half: Vec3::new(0.3, 0.9, 0.3), ..default() };
        let health = Health { now: 40.0, full: 100.0, armour: 0.0 };
        let me = app
            .world_mut()
            .spawn((Player, body, oc_contract::Person { role: Role::Player, seed: 1 }, Act::Move, Walk::default(), health))
            .id();
        let mut game = Game { app, me };
        game.offers(&[], None);
        game.run(0.6);
        game
    }
    fn run(&mut self, seconds: f32) {
        (0..(seconds / DT).ceil() as i32).for_each(|_| self.app.update());
    }
    fn send<M: Message>(&mut self, m: M) {
        self.app.world_mut().resource_mut::<Messages<M>>().write(m);
    }
    fn res<R: Resource>(&self) -> &R {
        self.app.world().resource()
    }
    fn set<R: Resource<Mutability = bevy::ecs::component::Mutable>>(&mut self) -> Mut<'_, R> {
        self.app.world_mut().resource_mut()
    }
    fn press(&mut self, actions: &[Action]) {
        for a in actions {
            self.set::<Pressed>().just.push(*a);
            self.app.update();
        }
    }
    /// What the missions tell: these are done, the next of everybody is open.
    fn offers(&mut self, done: &[&str], playing: Option<(&str, usize)>) {
        let done: std::collections::BTreeSet<String> = done.iter().map(|d| d.to_string()).collect();
        let open = PEOPLE.iter().filter_map(|p| p.quests.iter().find(|q| !done.contains(q.id))).map(|q| q.id.to_string()).collect();
        let quests = Quests { done, open, busy: playing.is_some() };
        *self.set::<Story>() = Story { quests, playing: playing.map(|p| (p.0.into(), p.1)) };
    }
    fn go(&mut self, to: Vec2) {
        self.set::<View>().eye = Vec3::new(to.x, 2.0, to.y);
        let me = self.me;
        self.app.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::new(to.x, 0.0, to.y);
        self.run(0.7);
    }
    /// Beside somebody; their body.
    fn meets(&mut self, p: &Person) -> Entity {
        self.go(noon(p) + Vec2::new(1.2, 0.0));
        self.out(p).unwrap_or_else(|| panic!("{} is not there", p.id))
    }
    /// All their quests are done, and nothing else.
    fn owes(&mut self, p: &Person) {
        let done: Vec<&str> = p.quests.iter().map(|q| q.id).collect();
        self.offers(&done, None);
    }
    /// Asks somebody who stands there for their favour.
    fn asks_favour(&mut self, p: &Person) {
        self.press(&[Action::Interact]);
        let row = self.res::<Menu>().rows.iter().position(|r| r.text == p.favour.text() || r.text == p.favour_lines[0]);
        (0..row.unwrap_or(0)).for_each(|_| self.press(&[Action::Down]));
        self.press(&[Action::Accept]);
    }
    fn out(&self, p: &Person) -> Option<Entity> {
        self.res::<Errands>().out.get(p.id).map(|o| o.who)
    }
    fn life(&self, p: &Person) -> life::Life {
        self.res::<Errands>().ledger.get(p.id).clone()
    }
    fn exists(&self, e: Entity) -> bool {
        self.app.world().get::<Body>(e).is_some()
    }
}

/// The bonnet of a car is offered at 21 (src/inspect.rs): beside Ambrose or Agatha, E talks to them, not the car.
#[test]
fn the_talk_is_read_before_the_bonnet_beside_it() {
    let mut prompt = Prompt::default();
    prompt.offer(21, "E  OPEN THE BONNET");
    prompt.offer(menus::RANK, format!("{}AGATHA", menus::HINT));
    assert_eq!(prompt.text, "E  TALK TO AGATHA");
    let mut other = Prompt::default();
    other.offer(menus::RANK, format!("{}AGATHA", menus::HINT));
    other.offer(21, "E  OPEN THE BONNET");
    assert_eq!(other.text, "E  TALK TO AGATHA", "the order of the offers does not matter");
}

#[test]
fn everybody_is_where_their_day_says_and_only_when_the_player_is_near() {
    let mut game = Game::new();
    assert!(game.res::<Heard>().made.is_empty());
    for p in PEOPLE {
        let who = game.meets(p);
        assert!(game.res::<Heard>().made.contains(&(who, p.seed)) && game.app.world().get::<Looks>(who) == Some(&Looks(p.looks)));
        assert!(game.res::<Prompt>().text == format!("{}{}", menus::HINT, p.first().to_uppercase()), "{}", game.res::<Prompt>().text);
        assert!(game.res::<Blips>().0.contains_key(&format!("errands/{}", p.id)) && !game.res::<Marks>().0.is_empty());
        assert!(game.res::<Heard>().said.iter().any(|s| s == p.hail), "{}", p.id);
        assert!(game.res::<Errands>().out.len() + game.res::<Errands>().extras.len() <= MOST);
    }
    game.go(Vec2::new(0.0, 2000.0));
    assert!(game.res::<Errands>().out.is_empty() && game.res::<Blips>().0.is_empty() && game.res::<Marks>().0.is_empty());
    let world = game.app.world_mut();
    assert_eq!(world.query::<&Owner>().iter(world).count(), 0, "nobody is left behind");
}

#[test]
fn nobody_is_talked_to_through_a_wall() {
    let p = &PEOPLE[0];
    let mut game = Game::new();
    let hinted = |game: &Game| game.res::<Prompt>().text.starts_with(menus::HINT);
    // Beside them is the player's place, 1.2 m off; the wall stands half way.
    let wall = |game: &mut Game, high: f32| {
        let at = noon(p) + Vec2::new(0.6, 0.0);
        let wall = Obb::new(Vec3::new(at.x, high * 0.5, at.y), Vec3::new(0.2, high, 6.0), 0.0, 0.0, Kind::Solid);
        game.set::<Town>().solids = Arc::new(Solids::from_boxes(vec![wall]));
        game.run(0.2);
    };
    game.meets(p);
    assert!(hinted(&game), "in the open");
    wall(&mut game, 3.0);
    assert!(!hinted(&game), "through a wall");
    game.press(&[Action::Interact]);
    assert!(game.res::<Menu>().owner.is_empty() && !game.life(p).met, "the key opens no talk through a wall");
    wall(&mut game, 0.9);
    assert!(hinted(&game), "over a counter");
}

#[test]
fn nobody_comes_or_goes_in_plain_sight() {
    let mut game = Game::new();
    let p = PEOPLE[1];
    let who = game.meets(p);
    // The day goes on; the player steps back and looks.
    game.set::<Clock>().hour = 3.0;
    let me = noon(p) + Vec2::new(12.0, 0.0);
    game.app.world_mut().get_mut::<Body>(game.me).unwrap().at = Vec3::new(me.x, 0.0, me.y);
    *game.set::<View>() = View { eye: Vec3::new(me.x + 3.0, 2.0, me.y), forward: Vec3::NEG_X };
    game.run(2.0);
    assert!(game.exists(who), "gone while the player looks");
    *game.set::<View>() = View { eye: Vec3::new(me.x + 20.0, 2.0, me.y), forward: Vec3::X };
    game.run(1.0);
    assert!(!game.exists(who), "behind the player's back they go");
}

#[test]
fn a_talk_begins_a_quest_with_their_own_body() {
    let mut game = Game::new();
    let p = PEOPLE[0];
    let who = game.meets(p);
    game.press(&[Action::Interact]);
    let menu = game.res::<Menu>().clone();
    assert_eq!((menu.owner.as_str(), menu.title.as_str(), menu.note.as_str()), (OWNER, p.name, p.hello[1]));
    assert!(game.res::<Pressed>().focus == Focus::Menu && game.life(p).met);
    game.press(&[Action::Accept]);
    assert_eq!(game.res::<Menu>().note, p.quests[0].offer);
    game.press(&[Action::Accept]);
    let heard = game.res::<Heard>();
    assert_eq!(
        (heard.begun.as_slice(), heard.released.as_slice()),
        (&[Begin { quest: p.quests[0].id, who }][..], &[(who, "missions")][..])
    );
    assert!(game.res::<Menu>().owner.is_empty() && game.res::<Pressed>().focus == Focus::Game);

    // The mission has them, and nobody stands there a second time.
    game.offers(&[], Some((p.quests[0].id, 0)));
    game.send(MissionStarted { id: p.quests[0].id.into() });
    game.run(1.5);
    assert_eq!((game.res::<Heard>().made.iter().filter(|m| m.1 == p.seed).count(), game.exists(who)), (1, true));
    // Won, and back again with a word about it.
    let id = p.quests[0].id;
    game.send(MissionEnded { id: id.into(), won: true });
    game.app.world_mut().entity_mut(who).insert(Owner(OWNER));
    game.offers(&[id], None);
    game.run(1.0);
    // Two for a quest that ended well.
    assert_eq!((game.life(p).opinion(38.0), game.out(p)), (2, Some(who)));
    game.press(&[Action::Interact]);
    assert_eq!(game.res::<Menu>().note, p.after.iter().find(|a| a.0 == id).unwrap().1);
}

#[test]
fn clicking_goodbye_to_an_errand_contact_leaves_the_conversation() {
    let mut game = Game::new();
    game.meets(PEOPLE[0]);
    game.press(&[Action::Interact]);
    let goodbye = game.res::<Menu>().rows.iter().position(|row| row.text == "Goodbye.").unwrap();
    game.set::<Menu>().chosen = goodbye;
    game.press(&[Action::Accept]);
    assert!(game.res::<Menu>().owner.is_empty());
    assert_eq!(game.res::<Pressed>().focus, Focus::Game);
}

#[test]
fn the_talk_ends_when_the_player_walks_off_or_the_police_come() {
    let mut game = Game::new();
    let p = PEOPLE[2];
    game.meets(p);
    game.press(&[Action::Interact]);
    game.app.world_mut().get_mut::<Body>(game.me).unwrap().at.x += 6.0;
    game.run(0.1);
    assert!(game.res::<Menu>().owner.is_empty() && game.res::<Pressed>().focus == Focus::Game);
    game.meets(p);
    game.set::<Wanted>().stars = 1;
    game.run(0.1);
    game.press(&[Action::Interact]);
    assert!(game.res::<Menu>().owner.is_empty(), "nobody chats with the police behind the player");
}

#[test]
fn who_is_hurt_runs_and_remembers() {
    let mut game = Game::new();
    let p = PEOPLE[1];
    let who = game.meets(p);
    let by = Some(game.me);
    let body = *game.app.world().get::<Body>(who).unwrap();
    game.send(Hurt { who, by, amount: 5.0, how: Harm::Fist, at: body.at, push: Vec3::X });
    game.run(1.0);
    assert!(flat(game.app.world().get::<Body>(who).unwrap().at).distance(flat(body.at)) > 2.0, "they run");
    assert!(game.life(p).opinion(38.0) == -4 && game.res::<Prompt>().text.is_empty());
}

#[test]
fn the_dead_stay_dead_and_their_quests_are_closed() {
    let mut game = Game::new();
    let p = PEOPLE[1];
    let who = game.meets(p);
    game.press(&[Action::Interact, Action::Back]);
    let by = Some(game.me);
    game.app.world_mut().entity_mut(who).insert(Dead { since: 0.0, by });
    game.send(Died { who, by, how: Harm::Shot });
    game.run(0.2);
    assert!(game.life(p).gone && game.res::<Heard>().told.iter().any(|t| t == &format!("{} is dead", p.name)));
    game.go(Vec2::new(0.0, 2000.0));
    game.go(noon(p));
    assert!(game.out(p).is_none() && !game.res::<Blips>().0.contains_key(&format!("errands/{}", p.id)));
    // Somebody whom the traffic hit is back after two days.
    let p = PEOPLE[2];
    let who = game.meets(p);
    game.send(Died { who, by: None, how: Harm::Car });
    game.app.world_mut().entity_mut(who).insert(Dead { since: 0.0, by: None });
    game.run(0.7);
    assert!(!game.life(p).gone && game.out(p).is_none());
    game.set::<Clock>().day += 3;
    game.go(Vec2::new(0.0, 2000.0));
    game.meets(p);
}

/// Whoever falls in their own quest is there again for a second try, and is mourned when there is none.
#[test]
fn who_falls_in_a_mission_may_come_back_with_the_second_try() {
    for tries_again in [true, false] {
        let mut game = Game::new();
        let p = PEOPLE[0];
        let id = p.quests[0].id;
        let who = game.meets(p);
        game.press(&[Action::Interact, Action::Accept, Action::Accept]);
        game.offers(&[], Some((id, 0)));
        game.send(MissionStarted { id: id.into() });
        game.run(0.2);
        let by = Some(game.me);
        game.send(Died { who, by, how: Harm::Shot });
        game.run(0.2);
        assert!(!game.life(p).gone, "not yet");
        game.send(MissionEnded { id: id.into(), won: false });
        game.offers(&[], None);
        if tries_again {
            game.send(MissionStarted { id: id.into() });
        }
        game.set::<Clock>().seconds += LATE + 1.0;
        game.run(0.2);
        assert_eq!(game.life(p).gone, !tries_again);
    }
}

#[test]
fn what_a_choice_built_stands_there_and_goes_with_an_old_save() {
    let mut game = Game::new();
    game.offers(&["whose-bay", "whose-bay/swimmers"], None);
    let scene = crate::scenes::all().find(|s| s.id == "swimmers").unwrap();
    game.go(scene.at.into());
    assert_eq!(game.res::<Heard>().blocks.get("errands/loot/swimmers"), Some(&scene.bricks.len()));
    assert!(!game.res::<Heard>().blocks.contains_key("errands/loot/hire"));
    game.offers(&[], None);
    game.send(Restored);
    game.go(Vec2::new(0.0, 2000.0));
    assert_eq!(game.res::<Heard>().blocks["errands/loot/swimmers"], 0);
}

#[test]
fn the_phone_marks_somebody_and_rings_a_friend() {
    let mut game = Game::new();
    let p = PEOPLE.iter().copied().find(|p| p.favour == Favour::Calm).unwrap();
    let who = game.meets(p);
    assert!(game.exists(who));
    game.press(&[Action::Interact, Action::Back]);
    let done: Vec<&str> = p.quests.iter().map(|q| q.id).collect();
    game.offers(&done, None);
    game.go(Vec2::new(0.0, 2000.0));
    assert!(!game.res::<PhoneRow>().note.is_empty());
    game.send(OpenPhone);
    game.run(DT);
    assert_eq!((game.res::<Menu>().owner.as_str(), game.res::<Menu>().rows[0].text.as_str()), (PAGES, p.name));
    game.press(&[Action::Accept, Action::Accept]);
    assert_eq!(game.res::<Heard>().marks, [noon(p)]);
    let ring = game.res::<Menu>().rows.iter().position(|r| r.text.contains("Ring") || r.text.contains(p.first())).expect("nobody to ring");
    (0..ring).for_each(|_| game.press(&[Action::Down]));
    game.press(&[Action::Accept]);
    assert!(game.res::<Heard>().favours.is_empty(), "nobody is after the player: it is saved for later");
    game.set::<Wanted>().stars = 2;
    game.press(&[Action::Accept]);
    assert_eq!(game.res::<Heard>().favours, [Favoured::Calm]);
    game.press(&[Action::Accept]);
    assert_eq!(game.res::<Heard>().favours.len(), 1, "once a day");
    game.press(&[Action::Back, Action::Back]);
    assert!(game.res::<Menu>().owner.is_empty() && game.res::<Pressed>().focus == Focus::Game);
}

#[test]
fn clicking_a_person_on_the_errands_page_opens_their_details() {
    let mut game = Game::new();
    for who in PEOPLE.iter().copied().take(2) {
        game.meets(who);
        game.press(&[Action::Interact, Action::Back]);
    }
    game.send(OpenPhone);
    game.run(DT);
    let name = game.res::<Menu>().rows[1].text.clone();
    game.set::<Menu>().chosen = 1;
    game.press(&[Action::Accept]);
    assert_eq!(game.res::<Menu>().title, name);
}

#[test]
fn a_borrowed_boat_is_there_once() {
    let mut game = Game::new();
    let p = PEOPLE.iter().copied().find(|p| matches!(p.favour, Favour::Lend(..))).unwrap();
    game.owes(p);
    game.meets(p);
    for day in 0..2 {
        game.asks_favour(p);
        game.press(&[Action::Back, Action::Back]);
        assert_eq!(game.res::<Heard>().cars.len(), 1, "day {day}");
        game.set::<Clock>().day += 1;
        game.run(0.2);
    }
    let car = game.res::<Heard>().cars[0];
    assert_eq!(game.app.world().get::<Vehicle>(car).map(|v| v.keeper), Some(Keeper::Story), "nobody calls it stolen");
}

/// The city has a car in every place at this kerb. The player looks at it or not, and gets the red one all the same; only the car
/// in its place goes, and never before their eyes at once.
#[test]
fn a_borrowed_car_gets_its_place_at_a_full_kerb() {
    let p = people::find("leopoldine").unwrap();
    let place = loan::Lent::of(p.favour).unwrap().at;
    let kerb = |game: &mut Game, owner: &'static str| -> Vec<Entity> {
        let text = include_str!("../../../../assets/economy/parking.txt");
        let numbers = |l: &str| -> Vec<f32> { l.split_whitespace().map_while(|w| w.parse().ok()).collect() };
        let near = text.lines().map(numbers).filter(|n| n.len() == 5 && n[3] == 0.0);
        let mut near: Vec<(Vec2, f32)> = near.map(|n| (Vec2::new(n[0], n[1]) / 100.0, n[2] / 1000.0)).collect();
        near.retain(|n| n.0.distance(place) < 60.0);
        near.sort_by(|a, b| a.0.distance(place).total_cmp(&b.0.distance(place)));
        assert!(near.len() > 5 && near[0].0.distance(place) < 0.1);
        let car = |(i, &(at, yaw)): (usize, &(Vec2, f32))| {
            // As long as a pickup, the longest that parks there.
            let body = Body { at: Vec3::new(at.x, 0.0, at.y), yaw, half: Vec3::new(1.03, 0.77, 2.8), ..default() };
            let v = Vehicle { model: "harrow_pickup".into(), keeper: Keeper::Civilian, shape: 1.0, ..default() };
            game.app.world_mut().spawn((body, v, Owner(if i == 0 { owner } else { "economy" }))).id()
        };
        near.iter().enumerate().map(car).collect()
    };
    let look = |game: &mut Game, towards: f32| {
        let to = (place - noon(p)).normalize() * towards;
        game.set::<View>().forward = Vec3::new(to.x, 0.0, to.y);
    };
    let there = |game: &Game, cars: &[Entity]| cars.iter().filter(|c| game.exists(**c)).count();

    // Before the eyes of the player it takes a moment.
    let mut game = Game::new();
    game.owes(p);
    let cars = kerb(&mut game, "economy");
    look(&mut game, 1.0);
    game.meets(p);
    assert_eq!(there(&game, &cars), cars.len(), "nothing vanishes while the player looks");
    game.asks_favour(p);
    assert_eq!(game.res::<Menu>().note, p.favour_lines[1]);
    game.run(1.0);
    assert!(there(&game, &cars) == cars.len() && game.res::<Heard>().cars.is_empty(), "not yet");
    game.run(3.0);
    assert!(!game.exists(cars[0]) && there(&game, &cars) == cars.len() - 1, "only the one in its place goes");
    assert_eq!((game.res::<Heard>().cars.len(), game.res::<Heard>().released.as_slice()), (1, &[(cars[0], OWNER)][..]));
    let red = *game.app.world().get::<Body>(game.res::<Heard>().cars[0]).unwrap();
    assert!(flat(red.at).distance(place) < 0.01);

    // Behind the player's back there is room before they ask, and it comes at once.
    let mut game = Game::new();
    game.owes(p);
    let cars = kerb(&mut game, "economy");
    look(&mut game, -1.0);
    game.meets(p);
    game.run(0.6);
    assert!(!game.exists(cars[0]) && there(&game, &cars) == cars.len() - 1);
    assert!(game.res::<Heard>().cars.is_empty(), "nobody has asked for it yet");
    game.asks_favour(p);
    game.run(0.1);
    assert_eq!(game.res::<Heard>().cars.len(), 1);

    // What the player has left there is not ours to take away.
    let mut game = Game::new();
    game.owes(p);
    let cars = kerb(&mut game, "core");
    look(&mut game, -1.0);
    game.meets(p);
    game.asks_favour(p);
    assert!(game.res::<Menu>().note.starts_with("Something stands in its place"), "{}", game.res::<Menu>().note);
    game.run(5.0);
    assert!(there(&game, &cars) == cars.len() && game.res::<Heard>().cars.is_empty());
}

#[test]
fn what_is_known_is_saved_and_comes_back() {
    let mut game = Game::new();
    let p = PEOPLE[3];
    game.meets(p);
    game.press(&[Action::Interact, Action::Back]);
    game.send(Saving);
    game.run(0.1);
    assert!(game.res::<SaveParts>().0.contains_key(OWNER));
    let mut other = Game::new();
    let parts = game.res::<SaveParts>().0.clone();
    other.set::<SaveParts>().0 = parts;
    other.send(Restored);
    other.run(0.1);
    assert_eq!(other.life(p), game.life(p));
    assert!(other.life(p).met);
}
