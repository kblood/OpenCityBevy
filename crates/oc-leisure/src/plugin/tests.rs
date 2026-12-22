//! The plugin with a few lines of core and economy round it, on a mole in the sea.

use super::*;
use crate::fish::Catch;
use bevy::ecs::message::Messages;
use oc_city::{
    collide::{Kind, Obb, Shore, World as Solids},
    export::City,
};
use std::sync::Arc;

const DT: f32 = 0.05;

struct Test {
    app: App,
    me: Entity,
}

fn small_core(
    mut commands: Commands,
    mut people: MessageReader<MakePerson>,
    mut teleport: MessageReader<Teleport>,
    mut pay: MessageReader<Pay>,
    mut wallet: ResMut<Wallet>,
    mut bodies: Query<(&mut Body, &Walk)>,
) {
    for m in people.read() {
        let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(0.3, 0.9, 0.3), ..default() };
        commands.entity(m.entity).insert((body, Person { role: m.role, seed: m.seed }, Owner(m.owner), Act::Move, Walk::default()));
    }
    for t in teleport.read() {
        if let Ok((mut b, _)) = bodies.get_mut(t.who) {
            (b.at, b.yaw) = (t.at, t.yaw);
        }
    }
    for (mut b, w) in &mut bodies {
        b.at += over(w.way * w.speed * DT, 0.0);
        b.yaw = w.face.unwrap_or(b.yaw);
    }
    wallet.cash += pay.read().map(|p| p.amount).sum::<i64>();
}

macro_rules! messages {
    ($app:ident: $($m:ty),*) => { $($app.add_message::<$m>();)* };
}

impl Test {
    fn new(at: Vec3, cash: i64) -> Test {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        messages!(app: MakePerson, Teleport, Pay, Notice, Say, PlaySound, Effect, Hurt, Alarm, Setback, Saving, Restored);
        use Phase::*;
        app.configure_sets(Update, (Input, Think, Move, Contact, React, Show).chain());
        app.init_resource::<Held>().init_resource::<Pressed>().init_resource::<Prompt>().init_resource::<Menu>();
        app.init_resource::<Wanted>().init_resource::<Blips>().init_resource::<SaveParts>();
        app.insert_resource(Wallet { cash });
        app.insert_resource(View { eye: at + Vec3::Y * 1.6, forward: Vec3::NEG_Z });
        app.insert_resource(Clock { seconds: 0.0, dt: DT, day: 2, hour: 13.0 });
        let mole = Obb::new(Vec3::new(630.0, 0.31, -150.0), Vec3::new(30.0, 0.62, 6.0), 0.0, 0.0, Kind::Solid);
        let mut solids = Solids::from_boxes(vec![mole]);
        solids.shore = Some(Shore { bed: |p| if p.x > 612.0 { -8.0 } else { 0.0 }, wheels: |p, _| p });
        let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(solids), folder: "".into() });
        app.add_plugins(LeisurePlugin);
        let tick = |mut p: ResMut<Prompt>, mut c: ResMut<Clock>| {
            *p = Prompt::default();
            c.seconds += f64::from(c.dt);
        };
        app.add_systems(Update, (tick.in_set(Input), small_core.in_set(Move)));
        app.add_systems(Update, (|mut p: ResMut<Pressed>| p.just.clear()).after(Show));
        let body = Body { at, half: Vec3::new(0.3, 0.9, 0.3), ..default() };
        let me = app.world_mut().spawn((Player, body, Person { role: Role::Player, seed: 1 }, Act::Move, Walk::default())).id();
        let mut test = Test { app, me };
        test.run(5);
        test
    }
    fn run(&mut self, frames: u32) {
        (0..frames).for_each(|_| self.app.update());
    }
    /// Pressed for so many frames, and one more without it.
    fn tap(&mut self, action: Action, frames: u32) {
        let mut p = self.get_mut::<Pressed>();
        (p.down, p.just) = (vec![action], vec![action]);
        self.run(frames);
        self.get_mut::<Pressed>().down.clear();
        self.run(1);
    }
    fn send<M: Message>(&mut self, m: M) {
        self.get_mut::<Messages<M>>().write(m);
        self.run(1);
    }
    fn get<R: Resource>(&self) -> &R {
        self.app.world().resource()
    }
    fn get_mut<R: Resource<Mutability = bevy::ecs::component::Mutable>>(&mut self) -> Mut<'_, R> {
        self.app.world_mut().resource_mut()
    }
    fn plays(&self) -> (bool, Focus) {
        let on = self.get::<Leisure>().session.is_some();
        assert_eq!(on, self.get::<Playing>().on);
        (on, self.get::<Pressed>().focus)
    }
    fn act(&self) -> Act {
        *self.app.world().get(self.me).unwrap()
    }
}

#[test]
fn fishing_lends_the_keys_and_gives_them_back() {
    let mut t = Test::new(PIERS[0].at, 10);
    assert!(t.get::<Prompt>().text.contains("FISH"), "{}", t.get::<Prompt>().text);
    t.tap(Action::Interact, 1);
    assert_eq!((t.plays(), t.get::<Wallet>().cash, t.act()), ((true, Focus::Play), 8, Act::Block));
    // A look at the pause page does not end it.
    t.get_mut::<Pressed>().focus = Focus::Paused;
    t.run(1);
    t.get_mut::<Pressed>().focus = Focus::Game;
    t.run(1);
    assert_eq!(t.plays(), (true, Focus::Play));
    t.tap(Action::Fire, 6);
    assert_eq!(t.get::<Playing>().text, "Out it goes.");
    t.tap(Action::Interact, 1);
    assert_eq!((t.plays(), t.get::<Wallet>().cash, t.act()), ((false, Focus::Game), 8, Act::Move));
    // Somebody else's menu takes the keys, and keeps them.
    t.tap(Action::Interact, 1);
    assert!(t.plays().0);
    t.get_mut::<Menu>().owner = "shop".into();
    t.get_mut::<Pressed>().focus = Focus::Menu;
    t.run(1);
    assert_eq!(t.plays(), (false, Focus::Menu));
}

#[test]
fn the_fish_buyer_pays_sells_a_rod_and_both_are_saved() {
    let mut t = Test::new(over(places::STALL, 0.0), 20);
    assert!(t.get_mut::<Leisure>().book.keep(Catch { kind: 4, kg: 5.0 }));
    t.tap(Action::Interact, 1);
    assert_eq!((t.get::<Menu>().owner.as_str(), t.get::<Pressed>().focus), (OWNER, Focus::Menu));
    t.tap(Action::Accept, 1);
    assert_eq!((t.get::<Wallet>().cash, t.get::<Leisure>().book.basket.len()), (55, 0));
    t.tap(Action::Down, 1);
    t.tap(Action::Accept, 1);
    assert_eq!((t.get::<Wallet>().cash, t.get::<Leisure>().book.rod), (30, true));
    t.tap(Action::Back, 1);
    assert_eq!((t.get::<Menu>().owner.as_str(), t.get::<Pressed>().focus), ("", Focus::Game));
    t.send(Saving);
    t.get_mut::<Leisure>().book = Book::default();
    t.send(Restored);
    assert!(t.get::<Leisure>().book.rod);
}

#[test]
fn golf_starts_at_the_tee_and_ends_when_the_police_come() {
    let mut t = Test::new(over(places::GOLF_DESK, 0.0), 4);
    t.tap(Action::Interact, 1);
    assert!(!t.plays().0, "four dollars are not enough");
    t.get_mut::<Wallet>().cash = 5;
    t.tap(Action::Interact, 1);
    t.run(3);
    assert_eq!((t.plays().0, t.get::<Wallet>().cash), (true, 0));
    let at = t.app.world().get::<Body>(t.me).unwrap().at;
    assert!(flat(at).distance(golf::HOLES[0].tee) < 0.8 && t.get::<Playing>().camera.is_some(), "{at}");
    let ball = |t: &mut Test| {
        let world = t.app.world_mut();
        let mut all = world.query::<(&Prop, &Visibility)>();
        assert!(all.iter(world).count() <= MOST_PROPS);
        all.iter(world).any(|(p, v)| *p == Prop::GolfBall && *v == Visibility::Visible)
    };
    assert!(ball(&mut t));
    t.get_mut::<Wanted>().stars = 1;
    t.run(2);
    assert_eq!(t.plays(), (false, Focus::Game));
    assert!(!ball(&mut t));
}
