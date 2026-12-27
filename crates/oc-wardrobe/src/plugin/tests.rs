//! The plugin in a world with a player and a car.

use super::*;

struct Game(App, Entity);

impl Game {
    fn new() -> Game {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_message::<Pay>().add_message::<PlaySound>().add_message::<Notice>().add_message::<Saving>().add_message::<Restored>();
        app.add_message::<MissionStarted>().add_message::<MissionEnded>();
        use Phase::*;
        app.configure_sets(Update, (Input, Think, Move, Contact, React, Show).chain());
        app.init_resource::<Menu>().init_resource::<Pressed>().init_resource::<Prompt>().init_resource::<Wanted>();
        app.init_resource::<Held>().init_resource::<SaveParts>().insert_resource(Wallet { cash: 100, ..default() });
        app.insert_resource(Clock { seconds: 10.0, dt: 0.05, day: 1, hour: 12.0 });
        app.add_plugins(WardrobePlugin);
        let begin = |mut p: ResMut<Prompt>, mut c: ResMut<Clock>| {
            *p = Prompt::default();
            c.seconds += 0.05;
        };
        app.add_systems(Update, begin.in_set(Input));
        app.add_systems(Update, (|mut p: ResMut<Pressed>| p.just.clear()).after(Show));
        let me = app.world_mut().spawn((Player, Body::default())).id();
        app.update();
        Game(app, me)
    }
    fn press(&mut self, actions: &[Action]) {
        for a in actions {
            self.0.world_mut().resource_mut::<Pressed>().just = vec![*a];
            self.0.update();
        }
    }
    fn send<M: Message>(&mut self, message: M) {
        self.0.world_mut().write_message(message);
        self.0.update();
    }
    fn goal(&mut self, mission: &str, goal: usize) {
        *self.0.world_mut().resource_mut::<Part>() = Part { mission: mission.into(), goal };
        self.0.update();
    }
    fn res<R: Resource>(&self) -> &R {
        self.0.world().resource::<R>()
    }
}

#[test]
fn bought_in_the_shop_worn_in_the_street_and_kept_in_the_save() {
    use Action::*;
    let mut g = Game::new();
    let first = g.res::<Worn>().0;
    g.send(Open::Shop);
    assert_eq!((g.res::<Menu>().owner.as_str(), g.res::<Pressed>().focus), (US, Focus::Menu));
    // The hats, and the first of them after "Nothing".
    g.press(&[Down, Down, Down, Down, Accept, Down]);
    assert!(g.res::<Mirror>().0.is_some_and(|t| t.near && t.shown.hat.is_some()));
    assert_eq!(g.res::<Worn>().0, first);
    g.press(&[Accept, Accept, Back, Back]);
    assert_eq!((g.res::<Pressed>().focus, g.res::<Mirror>().0), (Focus::Game, None));
    assert!(g.res::<Menu>().owner.is_empty() && g.res::<Worn>().0.hat.is_some());
    assert_eq!(g.res::<Impression>().marks.head.0, 0x1f2a3c);
    g.send(Saving);
    let part = g.res::<SaveParts>().0[US].clone();
    // A new game has no part of ours.
    g.0.world_mut().resource_mut::<SaveParts>().0.clear();
    g.send(Restored);
    assert_eq!(g.res::<Worn>().0, first);
    g.0.world_mut().resource_mut::<SaveParts>().0.insert(US.into(), part);
    g.send(Restored);
    assert!(g.res::<Worn>().0.hat.is_some());
}

#[test]
fn the_boot_of_an_own_car_opens_the_wardrobe_unless_the_police_look() {
    let mut g = Game::new();
    // It points away from the player, who stands right behind it.
    let body = Body { at: Vec3::new(0.0, 0.0, 2.7), half: Vec3::new(0.9, 0.7, 2.2), ..default() };
    let car = g.0.world_mut().spawn((body, Vehicle::default())).id();
    let wait = |g: &mut Game| (0..6).for_each(|_| g.0.update());
    wait(&mut g);
    assert!(g.res::<Prompt>().text.is_empty(), "somebody else's car");
    g.0.world_mut().get_mut::<Vehicle>(car).unwrap().keeper = Keeper::Player;
    wait(&mut g);
    assert_eq!(g.res::<Prompt>().text, "E  CHANGE CLOTHES");
    *g.0.world_mut().resource_mut::<Wanted>() = Wanted { stars: 1, seen: true, ..default() };
    g.press(&[Action::Interact]);
    assert!(g.res::<Menu>().owner.is_empty());
    g.0.world_mut().resource_mut::<Wanted>().seen = false;
    g.press(&[Action::Interact]);
    assert_eq!(g.res::<Menu>().title, "Wardrobe · Police know this look");
    // Whoever is carried off has no page.
    let me = g.1;
    g.0.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::X * 9.0;
    g.0.update();
    assert!(g.res::<Menu>().owner.is_empty() && g.res::<Pressed>().focus == Focus::Game);
}

#[test]
fn a_boot_that_opens_by_hand_keeps_its_key_and_clothes_have_another() {
    let mut g = Game::new();
    #[derive(Resource)]
    struct Hint(&'static str);
    g.0.insert_resource(Hint("E  OPEN THE BOOT"));
    let lid = |h: Res<Hint>, mut p: ResMut<Prompt>| p.offer(LID, h.0);
    g.0.add_systems(Update, lid.after(Phase::Input).before(Phase::Think));
    let body = Body { at: Vec3::new(0.0, 0.0, 2.7), half: Vec3::new(0.9, 0.7, 2.2), ..default() };
    g.0.world_mut().spawn((body, Vehicle { keeper: Keeper::Player, ..default() }));
    (0..6).for_each(|_| g.0.update());
    assert_eq!((g.res::<Prompt>().text.as_str(), g.res::<Prompt>().rank), ("E  OPEN THE BOOT · {reload}  CHANGE CLOTHES", LID));
    g.press(&[Action::Interact]);
    assert!(g.res::<Menu>().owner.is_empty(), "E is for the boot");
    g.press(&[Action::Reload]);
    assert_eq!(g.res::<Menu>().title, "Wardrobe");
    g.press(&[Action::Back]);
    // Nobody changes clothes at a car that lies on its side.
    g.0.insert_resource(Hint("HOLD E  PUSH IT UPRIGHT"));
    g.press(&[Action::Reload]);
    assert_eq!((g.res::<Prompt>().text.as_str(), g.res::<Menu>().owner.is_empty()), ("HOLD E  PUSH IT UPRIGHT", true));
}

#[test]
fn a_uniform_is_put_on_for_its_goals_and_the_old_clothes_come_back() {
    let mut g = Game::new();
    let first = g.res::<Worn>().0;
    g.goal("completion-day", 6);
    g.goal("completion-day", 9);
    assert_eq!(g.res::<Worn>().0, first);
    g.goal("the-ledger", 0);
    g.goal("the-ledger", 2);
    assert_eq!(g.res::<Worn>().0.top.main, 0xe8e8e2);
    g.goal("the-ledger", 6);
    assert_eq!(g.res::<Worn>().0, first);
}

#[test]
fn no_uniform_stays_on_after_a_save_and_a_load() {
    let mut g = Game::new();
    let first = g.res::<Worn>().0;
    g.goal("completion-day", 6);
    g.goal("completion-day", 9);
    g.goal("the-ledger", 2);
    g.send(Saving);
    assert_eq!(g.res::<Worn>().0.top.main, 0xe8e8e2, "saving changes nothing");
    // The mission of the old game ends only after the load.
    g.send(Restored);
    assert_eq!(g.res::<Worn>().0, first);
    g.goal("", 0);
    assert_eq!(g.res::<Worn>().0, first);
    g.goal("the-ledger", 1);
    assert_eq!(g.res::<Worn>().0.top.main, 0xe8e8e2, "it is still owned");
}

#[test]
fn nobody_changes_in_the_hands_of_the_police() {
    let mut g = Game::new();
    let me = g.1;
    for act in [Act::HandsUp, Act::Cuffed, Act::Limp] {
        g.0.world_mut().entity_mut(me).insert(Act::Move);
        g.send(Open::Home);
        assert_eq!(g.res::<Menu>().owner, US);
        g.0.world_mut().entity_mut(me).insert(act);
        g.0.update();
        // The keys are the player's again, to break free with.
        assert_eq!((g.res::<Menu>().owner.as_str(), g.res::<Pressed>().focus, g.res::<Mirror>().0), ("", Focus::Game, None), "{act:?}");
        g.send(Open::Home);
        assert!(g.res::<Menu>().owner.is_empty(), "{act:?}");
    }
}

#[test]
fn of_two_own_cars_the_nearer_boot_counts() {
    let mut g = Game::new();
    for (x, z) in [(1.6, 2.7), (0.2, 2.7), (-1.6, 2.7)] {
        let body = Body { at: Vec3::new(x, 0.0, z), half: Vec3::new(0.7, 0.7, 2.2), ..default() };
        g.0.world_mut().spawn((body, Vehicle { keeper: Keeper::Player, ..default() }));
    }
    (0..6).for_each(|_| g.0.update());
    assert_eq!(g.res::<Prompt>().text, "E  CHANGE CLOTHES");
}

#[test]
fn the_hint_about_new_clothes_goes_by_what_the_police_know() {
    const OTHER: &str = "They look for other clothes now";
    const MORE: &str = "Change more than that, or they will know you";
    let mut g = Game::new();
    // At a mirror, puts one piece on, and hears what is said on leaving.
    let change = |g: &mut Game, id: &str, colour: usize| {
        g.send(Open::Home);
        let on = On { piece: find(id).unwrap(), colour };
        g.0.world_mut().resource_mut::<Wardrobe>().closet.style.wear(on);
        g.0.world_mut().resource_mut::<Messages<Notice>>().clear();
        g.press(&[Action::Back]);
        let said: Vec<String> = g.0.world_mut().resource_mut::<Messages<Notice>>().drain().map(|n| n.text).collect();
        said.into_iter().find(|t| t == OTHER || t == MORE)
    };
    assert_eq!(change(&mut g, "zip", 0), None);
    *g.0.world_mut().resource_mut::<Wanted>() = Wanted { stars: 2, ..default() };
    // One piece, and at another mirror a second one.
    assert_eq!(change(&mut g, "zip", 1).as_deref(), Some(MORE));
    assert_eq!(change(&mut g, "jeans", 4).as_deref(), Some(OTHER));
    // An officer passes by and knows nobody: they still look for the old clothes.
    let seen = |g: &mut Game, last_known: Vec3| {
        *g.0.world_mut().resource_mut::<Wanted>() = Wanted { stars: 2, seen: true, last_known: Some(last_known), ..default() };
        g.0.update();
        g.0.world_mut().resource_mut::<Wanted>().seen = false;
    };
    seen(&mut g, Vec3::X * 50.0);
    assert_eq!(change(&mut g, "jeans", 0).as_deref(), Some(MORE));
    assert_eq!(change(&mut g, "jeans", 4).as_deref(), Some(OTHER));
    // One who does know them has seen the new ones.
    seen(&mut g, Vec3::X);
    assert_eq!(change(&mut g, "jeans", 0).as_deref(), Some(MORE));
}
