//! The plugin with a few lines of core.

use super::*;
use bevy::ecs::message::Messages;
use oc_city::{collide::World as Solids, export::City};
use std::sync::Arc;

#[derive(Resource, Default)]
struct Heard {
    notices: Vec<String>,
    built: usize,
    line: String,
}
fn listens(
    (mut notices, mut blocks): (MessageReader<Notice>, MessageReader<Blocks>),
    (mut line, mut pressed): (ResMut<Prompt>, ResMut<Pressed>),
    mut heard: ResMut<Heard>,
) {
    heard.notices.extend(notices.read().map(|n| n.text.clone()));
    heard.built += blocks.read().count();
    heard.line = std::mem::take(&mut *line).text;
    pressed.just.clear();
}

struct Game {
    app: App,
    me: Entity,
}
impl Game {
    fn new(cash: i64) -> Game {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_message::<Notice>().add_message::<PlaySound>().add_message::<Saving>().add_message::<Restored>();
        use Phase::*;
        app.configure_sets(Update, (Input, Think, Move, Contact, React, Show).chain());
        app.init_resource::<Blips>().init_resource::<Heard>().init_resource::<SaveParts>().init_resource::<Held>();
        app.init_resource::<Prompt>().init_resource::<Pressed>().init_resource::<Menu>();
        app.insert_resource(Wallet { cash, ..default() });
        let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(Vec::new())), folder: "no".into() });
        app.add_plugins(CashPlugin);
        app.add_systems(Update, listens.in_set(Show));
        let me = app.world_mut().spawn((Player, Act::Move, Body::default())).id();
        let mut game = Game { app, me };
        game.go(MACHINES[2].stand());
        game
    }
    fn go(&mut self, p: Vec2) {
        self.app.world_mut().get_mut::<Body>(self.me).unwrap().at = Vec3::new(p.x, GROUND, p.y);
        self.app.update();
    }
    fn press(&mut self, actions: &[Action]) {
        for a in actions {
            self.app.world_mut().resource_mut::<Pressed>().just.push(*a);
            self.app.update();
        }
    }
    fn send<M: Message>(&mut self, m: M) {
        self.app.world_mut().resource_mut::<Messages<M>>().write(m);
        self.app.update();
    }
    /// In the pocket and in the bank.
    fn money(&self) -> (i64, i64) {
        let w = self.app.world();
        (w.resource::<Wallet>().cash, w.resource::<Wallet>().account)
    }
    fn menu(&self) -> &Menu {
        self.app.world().resource()
    }
    fn heard(&self) -> &Heard {
        self.app.world().resource()
    }
    fn focus(&self) -> Focus {
        self.app.world().resource::<Pressed>().focus
    }
}
use Action::{Accept, Back, Down, Interact, Up};

#[test]
fn money_is_paid_in_and_taken_out_again() {
    let mut g = Game::new(750);
    assert_eq!((g.heard().built, g.heard().line.as_str()), (MACHINES.len(), LINE));
    let marks = g.app.world().resource::<Blips>().0.values().filter(|b| b.icon == BlipIcon::Cash).count();
    assert_eq!(marks, MACHINES.len());
    g.press(&[Interact]);
    assert_eq!((g.menu().owner.as_str(), g.menu().title.as_str(), g.focus()), ("cash", "Account · $0", Focus::Menu));
    assert!(g.menu().rows[0].greyed, "there is nothing to take out");
    // Pay in 500, then all the rest.
    g.press(&[Down, Down, Down, Down, Accept]);
    assert_eq!(g.money(), (250, 500));
    assert_eq!(g.heard().notices, ["Paid in: $500 · $500 in the account"]);
    g.press(&[Down, Accept]);
    assert_eq!((g.money(), g.menu().title.as_str()), ((0, 750), "Account · $750"));
    // Nothing is left to pay in.
    g.press(&[Accept]);
    assert_eq!((g.money(), g.heard().notices.len()), ((0, 750), 2));
    g.press(&[Up, Up, Up, Up, Up, Accept, Back]);
    assert_eq!((g.money(), g.menu().owner.as_str(), g.focus()), ((100, 650), "", Focus::Game));
}

#[test]
fn clicking_a_cash_machine_row_uses_the_amount_on_that_row() {
    let mut g = Game::new(750);
    g.press(&[Interact]);
    let choose = |g: &mut Game, choice| {
        g.app.world_mut().resource_mut::<Menu>().chosen = CHOICES.iter().position(|c| *c == choice).unwrap();
        g.press(&[Accept]);
    };
    choose(&mut g, Choice::PayAll);
    assert_eq!(g.money(), (0, 750));
    choose(&mut g, Choice::Take(500));
    assert_eq!(g.money(), (500, 250));
    choose(&mut g, Choice::Leave);
    assert_eq!(g.focus(), Focus::Game);
}

#[test]
fn the_last_row_leaves_and_the_same_press_does_not_come_back() {
    let mut g = Game::new(10);
    g.press(&[Interact, Up, Accept]);
    assert_eq!((g.menu().owner.as_str(), g.focus(), g.money()), ("", Focus::Game, (10, 0)));
}

#[test]
fn only_somebody_who_stands_before_it_can_use_it() {
    let mut g = Game::new(10);
    g.press(&[Interact]);
    g.go(MACHINES[2].point(0.0, 5.0));
    assert_eq!((g.menu().owner.as_str(), g.focus()), ("", Focus::Game), "pushed away");
    g.press(&[Interact]);
    assert!(g.menu().owner.is_empty() && g.heard().line.is_empty());
    g.go(MACHINES[2].stand());
    g.app.world_mut().entity_mut(g.me).insert(Act::Cuffed);
    g.press(&[Interact]);
    assert!(g.menu().owner.is_empty());
    g.app.world_mut().entity_mut(g.me).insert(Act::Move);
    // Another menu is open, and is left alone.
    g.app.world_mut().resource_mut::<Menu>().owner = "phone".into();
    g.press(&[Interact]);
    assert_eq!(g.menu().owner, "phone");
}

#[test]
fn the_account_is_saved_and_nothing_else() {
    let mut g = Game::new(750);
    g.send(Saving);
    assert!(g.app.world().resource::<SaveParts>().0.is_empty(), "no account, nothing to save");
    g.press(&[Interact, Down, Down, Down, Accept, Back]);
    g.send(Saving);
    let saved = g.app.world().resource::<SaveParts>().0["cash"].clone();
    assert_eq!(saved, serde_json::json!({ "account": 100 }));
    g.app.world_mut().resource_mut::<Wallet>().account = 9999;
    g.send(Restored);
    assert_eq!(g.app.world().resource::<Wallet>().account, 100);
    g.app.world_mut().resource_mut::<SaveParts>().0.clear();
    g.send(Restored);
    assert_eq!(g.app.world().resource::<Wallet>().account, 0, "a new game begins without");
}
