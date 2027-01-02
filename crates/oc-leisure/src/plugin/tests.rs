//! The plugin with a few lines of core and economy round it, on a mole in the sea.

use super::*;
use crate::{fish::Catch, golf::HOLES, yaw_of};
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
        app.insert_resource(Wallet { cash, ..default() });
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
    fn place(&mut self, prop: Prop) -> Option<Transform> {
        let world = self.app.world_mut();
        let mut all = world.query::<(&Prop, &Transform, &Visibility)>();
        all.iter(world).find(|(p, _, v)| **p == prop && **v == Visibility::Visible).map(|x| *x.1)
    }
    fn all(&mut self, prop: Prop) -> Vec<Transform> {
        let world = self.app.world_mut();
        let mut all = world.query::<(&Prop, &Transform, &Visibility)>();
        all.iter(world).filter(|(p, _, v)| **p == prop && **v == Visibility::Visible).map(|x| *x.1).collect()
    }
    /// Both fists are round a long thing, one behind the other.
    fn holds(&mut self, prop: Prop) {
        let thing = self.place(prop).unwrap();
        let grip = self.get::<Playing>().hands.unwrap();
        let at = self.app.world().get::<Body>(self.me).unwrap().at;
        let own = |p: Vec3| Quat::from_rotation_y(-grip.yaw) * (p - at);
        let (from, way) = (own(thing.translation), own(at + thing.rotation * Vec3::Z));
        let far = grip.at.map(|palm| (palm - from).dot(way));
        for (palm, far) in grip.at.into_iter().zip(far) {
            assert!(palm.distance(from + way * far) < 0.01, "{prop:?}: a hand beside it, {palm}");
        }
        assert!(grip.fists && (far[1] - far[0]).abs() > 0.07, "{prop:?}: {far:?}");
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
    assert_eq!((t.plays(), t.get::<Wallet>().cash, t.act()), ((true, Focus::Play), 8, Act::Move));
    t.run(10);
    t.holds(Prop::Rod);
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
    t.tap(Action::Down, 1);
    t.tap(Action::Accept, 1);
    assert_eq!((t.get::<Wallet>().cash, t.get::<Leisure>().book.rod), (30, true));
    // Worms are behind the two better rods, which are too dear.
    for _ in 0..2 {
        t.tap(Action::Down, 1);
        t.tap(Action::Accept, 1);
        assert_eq!((t.get::<Wallet>().cash, t.get::<Leisure>().book.gear), (30, 0));
    }
    t.tap(Action::Down, 1);
    t.tap(Action::Accept, 1);
    assert_eq!((t.get::<Wallet>().cash, t.get::<Leisure>().book.worms), (18, 10));
    // What is wanted today is taken out of the box.
    let order = Order::of(2);
    assert!(t.get_mut::<Leisure>().book.keep(Catch { kind: order.kind, kg: order.kg }));
    for _ in 0..4 {
        t.tap(Action::Up, 1);
    }
    t.tap(Action::Accept, 1);
    assert_eq!((t.get::<Wallet>().cash, t.get::<Leisure>().book.basket.len()), (18 + order.pays, 0));
    // The book is the last row; back leads to the counter first.
    t.tap(Action::Up, 1);
    t.tap(Action::Up, 1);
    t.tap(Action::Accept, 1);
    assert_eq!((t.get::<Menu>().title.as_str(), t.get::<Menu>().rows.len()), ("Catch book", SPECIES.len()));
    assert!(t.get::<Menu>().note.contains("o'clock"), "{}", t.get::<Menu>().note);
    t.tap(Action::Back, 1);
    assert_eq!(t.get::<Menu>().title, "Fish buyer");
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
    t.run(120);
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
    t.run(10);
    t.holds(Prop::Club);
    assert!(t.get::<Playing>().hands.unwrap().bent);
    t.get_mut::<Wanted>().stars = 1;
    t.run(2);
    assert_eq!(t.plays(), (false, Focus::Game));
    assert!(!ball(&mut t));
}

#[test]
fn the_key_is_ours_only_while_our_prompt_is_read() {
    let mut t = Test::new(PIERS[0].at, 10);
    // Somebody more urgent, who asks after us in the frame.
    #[derive(Resource)]
    struct Urgent(bool);
    t.app.insert_resource(Urgent(true));
    let asks = |mut p: ResMut<Prompt>, on: Res<Urgent>| {
        if on.0 {
            p.offer(30, "E  START");
        }
    };
    t.app.add_systems(Update, asks.in_set(Phase::React));
    t.run(2);
    t.tap(Action::Interact, 1);
    assert_eq!((t.plays(), t.get::<Wallet>().cash), ((false, Focus::Game), 10));
    t.get_mut::<Urgent>().0 = false;
    // With a box in the arms nobody fishes, and the key is free to put it down.
    t.get_mut::<Laden>().0 = true;
    t.run(2);
    assert_eq!(t.get::<Prompt>().text, "");
    t.tap(Action::Interact, 1);
    assert!(!t.plays().0);
    t.get_mut::<Laden>().0 = false;
    t.run(2);
    t.tap(Action::Interact, 1);
    assert!(t.plays().0);
}

#[test]
fn a_boat_lies_still_while_one_fishes_from_it() {
    let at = Vec3::new(700.0, -1.6, -150.0);
    let mut t = Test::new(at, 0);
    t.get_mut::<Leisure>().book.rod = true;
    let sails = Vehicle { model: SLOOP.into(), ..default() };
    let body = Body { at, velocity: Vec3::X, ..default() };
    let boat = t.app.world_mut().spawn((sails, body, OffRoad::Boat, Pedals::default())).id();
    t.app.world_mut().entity_mut(t.me).insert(Seated { car: boat, seat: 0 });
    t.run(2);
    let text = t.get::<Prompt>().text.clone();
    assert!(text.contains("FISH") && text.contains("GET OFF") && text.contains("SAIL"), "{text}");
    t.tap(Action::Reload, 1);
    assert!(t.plays().0);
    let pedals = |t: &Test| *t.app.world().get::<Pedals>(boat).unwrap();
    assert!(pedals(&t).handbrake && pedals(&t).drive < 0.0, "the sheet goes out first");
    t.app.world_mut().get_mut::<Body>(boat).unwrap().velocity = Vec3::X * 0.2;
    t.run(2);
    assert!(pedals(&t).handbrake && pedals(&t).drive == 0.0);
    // The rod goes where one looks, whichever way the boat lies.
    t.get_mut::<View>().forward = Vec3::X;
    t.run(2);
    t.holds(Prop::Rod);
    assert!((t.place(Prop::Rod).unwrap().rotation * Vec3::Z).x > 0.5);
    // It is held as high as the seat is.
    let high = |t: &mut Test| t.place(Prop::Rod).unwrap().translation.y - at.y;
    let bench = high(&mut t);
    t.get_mut::<Hips>().0 += 0.9;
    t.run(1);
    assert!((high(&mut t) - bench - 0.9).abs() < 0.01 && (0.45..0.8).contains(&bench), "{bench}");
    // With the line out they face the float, and the player looks where they like.
    t.tap(Action::Fire, 6);
    t.run(30);
    t.get_mut::<View>().forward = Vec3::NEG_X;
    t.run(5);
    let (float, grip) = (t.place(Prop::Float).unwrap(), t.get::<Playing>().hands.unwrap());
    assert!((float.translation.y + 2.0).abs() < 0.2 && float.translation.x > at.x + 5.0, "{}", float.translation);
    assert!(crate::turn_to(grip.yaw, FRAC_PI_2).abs() < 0.1, "{}", grip.yaw);
    t.holds(Prop::Rod);
    // The rod does not hide the float from the camera behind them, and points to their right.
    let rod = t.place(Prop::Rod).unwrap();
    let long = |p: &Transform| p.rotation * Vec3::Z * p.scale.z;
    let aside = (Quat::from_rotation_y(-grip.yaw) * long(&rod)).x;
    assert!((-0.8..-0.4).contains(&aside), "{aside}");
    // The line runs from the tip to the float, and is a thread to an eye right beside it as well.
    let tip = rod.translation + long(&rod);
    let eye = tip.lerp(float.translation, 0.3) + Vec3::Z * 0.2;
    t.get_mut::<View>().eye = eye;
    t.run(1);
    let line = t.all(Prop::Line);
    let whole: f32 = line.iter().map(|p| p.scale.z).sum();
    assert!(line.len() > 3 && (whole - tip.distance(float.translation)).abs() < 0.2, "{} pieces, {whole} m", line.len());
    for p in &line {
        let near = p.translation.distance(eye).min((p.translation + long(p)).distance(eye));
        assert!(p.scale.x <= (near * 0.0031).max(0.0011) && p.scale.y == p.scale.x, "{} thick, {near} m away", p.scale.x);
    }
    // Something tows it away.
    t.app.world_mut().get_mut::<Body>(boat).unwrap().velocity = Vec3::X * 5.0;
    t.run(2);
    assert_eq!(t.plays(), (false, Focus::Game));
}

#[test]
fn a_ball_is_between_the_hands_and_the_cabinet_keeps_the_eyes() {
    let mut t = Test::new(over(hoops::SPOTS[0], 0.0), 5);
    t.tap(Action::Interact, 1);
    t.run(20);
    let (ball, grip) = (t.place(Prop::Basketball).unwrap().translation, t.get::<Playing>().hands.unwrap());
    let body = *t.app.world().get::<Body>(t.me).unwrap();
    let palms = grip.at.map(|p| body.at + Quat::from_rotation_y(body.yaw) * p);
    assert!(((palms[0] + palms[1]) / 2.0).distance(ball) < 0.03 && !grip.fists, "{palms:?} {ball}");
    assert!((palms[0].distance(palms[1]) / 2.0 - hoops::BALL).abs() < 0.02);

    let mut t = Test::new(over(CABINETS[1] + Vec2::Y * PLAYS, 0.0), 5);
    t.tap(Action::Interact, 1);
    t.run(80);
    assert!(t.plays().0);
    // Looking to the east, which the mouse did, they are turned to the left again, to the north.
    t.get_mut::<View>().forward = Vec3::X;
    t.run(1);
    assert!(t.get::<Playing>().turn.x > 0.05, "{}", t.get::<Playing>().turn);
}

#[test]
fn whoever_cannot_get_to_the_ball_is_put_there_once() {
    let mut t = Test::new(over(places::GOLF_DESK, 0.0), 5);
    t.tap(Action::Interact, 1);
    t.run(3);
    // Stuck behind something.
    t.app.world_mut().entity_mut(t.me).remove::<Walk>();
    t.app.world_mut().get_mut::<Body>(t.me).unwrap().at = over(golf::HOLES[0].tee + Vec2::new(3.0, 3.0), 0.0);
    let mut put = Vec::new();
    for _ in 0..400 {
        t.run(1);
        put.extend(t.get_mut::<Messages<Teleport>>().drain());
    }
    assert!(t.plays().0);
    assert_eq!(put.len(), 1, "{put:?}");
    assert!(flat(put[0].at).distance(golf::HOLES[0].tee) < 0.7, "{put:?}");
}

#[test]
fn tennis_goes_on_as_long_as_somebody_is_there() {
    use crate::wants::{Court, Turn};
    let middle = Vec3::new(300.0, 0.0, 300.0);
    // The court runs to the east; the player comes to the side of the second.
    let mut t = Test::new(middle + Vec3::new(8.0, 0.0, 4.0), 0);
    let one = |t: &mut Test, x: f32| {
        let body = Body { at: middle + Vec3::X * x, half: Vec3::new(0.3, 0.9, 0.3), ..default() };
        t.app.world_mut().spawn((body, Person { role: Role::Civilian, seed: 3 }, Act::Move, Walk::default())).id()
    };
    let two = [one(&mut t, -12.0), one(&mut t, 12.0)];
    let court = |players| Courts(vec![Court { id: 7, at: middle, yaw: FRAC_PI_2, players }]);
    *t.get_mut::<Courts>() = court(None);
    t.run(2);
    assert_eq!(t.get::<Prompt>().text, "Nobody to play with now");
    t.tap(Action::Interact, 1);
    assert!(!t.plays().0);
    *t.get_mut::<Courts>() = court(Some(two));
    t.run(2);
    assert!(t.get::<Prompt>().text.contains("PLAY TENNIS"), "{}", t.get::<Prompt>().text);
    t.tap(Action::Interact, 1);
    assert_eq!(t.plays(), (true, Focus::Play));
    // They walk to the line by themselves, and look over the net.
    t.get_mut::<View>().forward = Vec3::NEG_X;
    let rival = |t: &mut Test| {
        let Turn { id, side, goal, .. } = t.get::<Match>().0.unwrap();
        assert_eq!((id, side), (7, 1));
        t.app.world_mut().get_mut::<Body>(two[0]).unwrap().at = over(goal, 0.0);
        t.run(1);
    };
    (0..120).for_each(|_| rival(&mut t));
    let me = *t.app.world().get::<Body>(t.me).unwrap();
    assert!((me.at.x - middle.x - 12.1).abs() < 0.3 && crate::turn_to(me.yaw, -FRAC_PI_2).abs() < 0.01, "{} {}", me.at, me.yaw);
    assert!(t.get::<Playing>().text.contains("serve"), "{}", t.get::<Playing>().text);
    let palm = t.get::<Playing>().hands.unwrap().at[1];
    let racket = t.place(Prop::Racket).unwrap().translation;
    assert!(racket.distance(me.at + Quat::from_rotation_y(me.yaw) * palm) < 0.01);
    // A service: the ball goes over the net to the other side.
    t.tap(Action::Fire, 13);
    let mut far = 99.0f32;
    for _ in 0..20 {
        rival(&mut t);
        far = far.min(t.place(Prop::TennisBall).unwrap().translation.x - middle.x);
    }
    assert!(far < -3.0, "{far}");
    // Then the other one runs away.
    *t.get_mut::<Courts>() = court(None);
    t.run(1);
    assert_eq!((t.plays(), *t.get::<Match>()), ((false, Focus::Game), Match(None)));
    assert!(t.place(Prop::Racket).is_none());
}

#[test]
fn every_table_plays_its_game_to_the_end() {
    use super::tables::POINT;
    use crate::{
        places::{HOST, PLAYER, TABLES, THEY},
        pool::Side,
        wants::Partner,
    };
    for (which, key) in ["four", "pairs", "cards"].into_iter().enumerate() {
        let mut t = Test::new(over(TABLES[which] + PLAYER + Vec2::Y * 0.2, 0.0), 15);
        t.run(5);
        let before = t.get::<Wallet>().cash;
        t.tap(Action::Interact, 1);
        let paid = if which == 2 { FEE } else { 0 };
        assert_eq!((t.plays().0, t.get::<Wallet>().cash), (true, before - paid));
        let rival = t.get::<Leisure>().posts[HOST].who().unwrap();
        let mut turns = [0; 2];
        for n in 0..60_000 {
            assert!(n < 59_999, "{key} never ends: {turns:?}");
            let (over, turn, ready, target, hand) = {
                let l = t.get::<Leisure>();
                let Some(Session { game: Game::Table(seat), .. }) = &l.session else { panic!("it is gone") };
                let table = &seat.table;
                // Always the first that is free.
                let target = (0..table.places()).find(|i| table.can(*i)).map(|i| table.at(i));
                (table.over, table.turn, table.ready(), target, seat.hand)
            };
            if over.is_some() {
                break;
            }
            let there = flat(t.app.world().get::<Body>(rival).unwrap().at).distance(TABLES[which] + THEY) < 0.2;
            if let (true, true, Some(to)) = (ready && there, turn == Side::Me, target) {
                let to = Vec2::new(to.x, if which == 0 { hand.y } else { to.z });
                let off = to - hand;
                if off.length() > 0.02 {
                    // The mouse moves the pointer, as a person's does: a small look each frame, and the camera does not turn.
                    assert!(t.get::<Playing>().still, "{key}: the camera is free to turn while the pointer goes");
                    t.get_mut::<Pressed>().look = Vec2::new(off.x, -off.y).clamp_length_max(0.02) / POINT;
                    t.run(1);
                    t.get_mut::<Pressed>().look = Vec2::ZERO;
                } else {
                    t.tap(Action::Fire, 1);
                    turns[0] += 1;
                }
            } else {
                turns[1] += usize::from(ready && there);
            }
            assert_eq!(t.get::<Partner>().0.map(|p| p.0), Some(rival));
            t.run(1);
        }
        assert!(turns[0] >= 2 && turns[1] > 20, "{key}: {turns:?}");
        t.run(2);
        let won = t.get::<Wallet>().cash - (before - paid);
        assert!([0, FEE, 2 * FEE].contains(&won), "{won}");
        assert_eq!(won > 0, t.get::<Leisure>().book.best(key).is_some());
        let shown = match &t.get::<Leisure>().session {
            Some(Session { game: Game::Table(seat), .. }) if which > 0 => Prop::Card(seat.table.cards[0].face),
            _ => Prop::Disc(1),
        };
        assert!(t.place(shown).is_some());
        t.tap(Action::Interact, 1);
        assert_eq!((t.plays().0, t.get::<Partner>().0), (false, None));
    }
}

/// Where the card player's pointer is.
fn table_hand(t: &Test) -> Vec2 {
    match &t.get::<Leisure>().session {
        Some(Session { game: Game::Table(seat), .. }) => seat.hand,
        _ => panic!("no table game"),
    }
}

#[test]
fn a_push_of_the_keys_or_the_pad_moves_the_pointer_to_the_next_card_once() {
    use crate::places::{PLAYER, TABLES};
    let mut t = Test::new(over(TABLES[1] + PLAYER + Vec2::Y * 0.2, 0.0), 15);
    t.run(5);
    t.tap(Action::Interact, 1);
    assert!(t.plays().0);
    // The rival comes, or the player stands long enough for the game to begin.
    t.run(400);
    let before = table_hand(&t);
    // One push right, as the arrow key or the left stick does it: the pointer lands on the card that lies that way.
    t.get_mut::<Pressed>().step = Vec2::X;
    t.run(1);
    t.get_mut::<Pressed>().step = Vec2::ZERO;
    t.run(1);
    let once = table_hand(&t);
    assert!(once.x > before.x + 0.05, "{before} -> {once}: the push went nowhere");
    // Held down, it does not run on to the far side: one push, until the stick rests.
    t.get_mut::<Pressed>().step = Vec2::X;
    t.run(20);
    t.get_mut::<Pressed>().step = Vec2::ZERO;
    t.run(1);
    let held = table_hand(&t);
    assert!(held.x - once.x < 0.2, "held down, the pointer ran from {once} to {held}");
    // The camera stays where it is while the pointer goes about: the mouse does not turn it.
    assert!(t.get::<Playing>().still);
}

/// Lets the first press fall when the game asks for it, and lets go at this power.
fn charged(t: &mut Test, on: bool, power: f32, want: f32) {
    if !on {
        let mut p = t.get_mut::<Pressed>();
        (p.down, p.just) = (vec![Action::Fire], vec![Action::Fire]);
    } else if power >= want {
        t.get_mut::<Pressed>().down.clear();
    }
    t.run(1);
}

#[test]
fn a_duel_on_the_court_goes_by_turns_and_pays_once() {
    use crate::wants::Partner;
    let mut t = Test::new(over(places::KEEPERS[places::SHOOTER].at + Vec2::Y, 0.0), 0);
    t.run(5);
    assert!(t.get::<Prompt>().text.contains("AGAINST"), "{}", t.get::<Prompt>().text);
    t.tap(Action::Interact, 1);
    let (mut theirs, mut held) = (0, 0);
    for n in 0..20_000 {
        assert!(n < 19_999, "it never ends");
        let (on, power, want, mine, yaw) = {
            let Some(Session { game: Game::Hoops(g), result, .. }) = &t.get::<Leisure>().session else { panic!("it is gone") };
            if result.is_some() {
                break;
            }
            let yaw = yaw_of(flat(hoops::RIM) - g.spot());
            theirs += usize::from(g.they_throw());
            let want = hoops::power_of(hoops::needed(hoops::hands(g.spot(), yaw)));
            (g.charge.on(), g.charge.power(), want, g.shot.is_none() && !g.they_throw(), yaw)
        };
        held += usize::from(t.get::<Partner>().0.is_some());
        t.get_mut::<View>().forward = over(ahead(yaw), 0.0);
        let there = t.get::<Leisure>().session.as_ref().unwrap().waited == 0.0;
        if mine && there { charged(&mut t, on, power, want) } else { t.run(1) }
    }
    assert!(theirs > 100 && held > 100, "{theirs} {held}");
    let wins = t.get::<Leisure>().book.best("hoops-duel");
    assert_eq!(t.get::<Wallet>().cash, if wins == Some(1) { 10 } else { 0 });
    t.tap(Action::Interact, 1);
    assert_eq!((t.plays().0, t.get::<Partner>().0), (false, None));
}

#[test]
fn both_go_round_the_six_holes_on_foot() {
    let mut t = Test::new(over(places::KEEPERS[places::PUTTER].at + Vec2::Y, 0.0), 5);
    t.run(5);
    t.tap(Action::Interact, 1);
    assert_eq!((t.plays().0, t.get::<Wallet>().cash), (true, 0));
    t.get_mut::<Messages<Teleport>>().clear();
    let (mut both, mut put, mut dark) = (0, 0, 0.0f32);
    let mut last = flat(t.app.world().get::<Body>(t.me).unwrap().at);
    for n in 0..60_000 {
        assert!(n < 59_999, "it never ends");
        let (on, power, still, way) = {
            let Some(Session { game: Game::Golf(g, Some(r)), result, .. }) = &t.get::<Leisure>().session else { panic!("it is gone") };
            if result.is_some() {
                assert_eq!((g.card.len(), r.game.card.len()), (6, 6));
                break;
            }
            assert_eq!(g.hole, r.game.hole);
            (g.charge.on(), g.charge.power(), !g.rolls() && g.done.is_none(), HOLES[g.hole].cup - g.ball)
        };
        t.get_mut::<View>().forward = over(way.normalize_or(Vec2::NEG_Y), 0.0);
        both += usize::from(t.place(Prop::GolfBall).is_some() && t.place(Prop::TheirBall).is_some());
        if still {
            charged(&mut t, on, power, 0.55)
        } else {
            t.run(1)
        }
        let moved = t.get_mut::<Messages<Teleport>>().drain().count();
        put += moved;
        dark = dark.max(t.app.world().resource::<crate::wants::Fade>().0);
        // Nobody hops: a step in a frame, and no more. Only a cut to the next tee puts them somewhere else, in the dark.
        let at = flat(t.app.world().get::<Body>(t.me).unwrap().at);
        if moved == 0 {
            assert!(at.distance(last) < 4.3 * DT, "from {last} to {at}");
        }
        last = at;
    }
    assert!(both > 200, "{both}");
    assert!((2..=12).contains(&put) && dark > 0.9, "{put} teleports, dark {dark}");
    t.run(1);
    assert_eq!(t.app.world().resource::<crate::wants::Fade>().0, 0.0);
    assert!([0, FEE, 3 * FEE].contains(&t.get::<Wallet>().cash));
}

#[test]
fn balls_go_into_the_crate_with_the_lamp() {
    use crate::lights::Lamp;
    let mut t = Test::new(over(toss::STAND, 0.0), 0);
    t.run(3);
    // From here one also sees the lamps of the range.
    let ours = |l: &&Transform| flat(l.translation).distance(toss::STAND) < 12.0;
    assert_eq!(t.all(Prop::Lamp(Lamp::Off)).iter().filter(ours).count(), 5);
    t.tap(Action::Interact, 1);
    for n in 0..4000 {
        assert!(n < 3999, "it never ends");
        let (on, power, (yaw, want), holds) = {
            let Some(Session { game: Game::Toss(g), result, .. }) = &t.get::<Leisure>().session else { panic!("it is gone") };
            if result.is_some() {
                break;
            }
            (g.charge.on(), g.charge.power(), g.right(), g.holds())
        };
        assert!(t.all(Prop::Lamp(Lamp::On)).len() <= 1);
        t.get_mut::<View>().forward = over(ahead(yaw), 0.0);
        if holds { charged(&mut t, on, power, want) } else { t.run(1) }
    }
    t.run(1);
    let hits = t.get::<Leisure>().book.best("toss").unwrap();
    assert!(hits >= toss::GOOD, "{hits}");
    assert_eq!(t.get::<Wallet>().cash, 10);
}

#[test]
fn the_lights_of_the_range_are_followed_for_a_prize() {
    use crate::lights::{ALL, Lamp, PRIZE};
    let mut t = Test::new(over(places::LIGHTS_DESK, 0.0), 15);
    t.run(5);
    assert!(t.get::<Prompt>().text.contains("FOLLOW THE LIGHTS"), "{}", t.get::<Prompt>().text);
    t.tap(Action::Interact, 1);
    assert_eq!((t.plays().0, t.get::<Wallet>().cash), (true, 15));
    let mut lit = 0;
    for n in 0..6000 {
        assert!(n < 5999, "it never ends");
        let aim = {
            let Some(Session { game: Game::Lights(g), result, .. }) = &t.get::<Leisure>().session else { panic!("it is gone") };
            if result.is_some() {
                assert_eq!(g.total, ALL);
                break;
            }
            g.left().map(|_| g.boards[g.order[g.hit]].at)
        };
        lit += t.all(Prop::Lamp(Lamp::On)).len();
        let floor = t.get::<Leisure>().floors.range;
        let Some(to) = aim else {
            t.run(1);
            continue;
        };
        let mut view = t.get_mut::<View>();
        view.forward = (to + Vec3::Y * floor - view.eye).normalize();
        t.tap(Action::Fire, 1);
    }
    t.run(2);
    // Each lamp for 0.6 seconds.
    assert!(lit as f32 * DT > ALL as f32 * 0.5, "{lit}");
    assert_eq!((t.get::<Wallet>().cash, t.get::<Leisure>().book.best("lights")), (15 + PRIZE, Some(ALL)));
    assert_eq!(t.all(Prop::Target).len(), crate::range::BOARDS);
    t.tap(Action::Interact, 1);
    assert!(!t.plays().0);
}

#[test]
fn darts_go_by_turns_until_somebody_has_nothing_left() {
    use crate::{
        darts::{FROM, field, wants},
        places::{BOARD, OCHE, POOL, RIVAL},
        pool::Side,
        wants::Partner,
    };
    let mut t = Test::new(over(POOL + OCHE + Vec2::X * 0.4, 0.0), 15);
    t.run(5);
    assert!(t.get::<Prompt>().text.contains("DARTS FOR $5"), "{}", t.get::<Prompt>().text);
    t.tap(Action::Interact, 1);
    assert_eq!((t.plays().0, t.get::<Wallet>().cash), (true, 10));
    let rival = t.get::<Leisure>().posts[RIVAL].who().unwrap();
    let (mut both, mut stood) = ([0; 2], 0);
    let floor = t.get::<Leisure>().floors.pool;
    for n in 0..60_000 {
        assert!(n < 59_999, "it never ends: {both:?}");
        let (turn, ready, left, darts, turned) = {
            let Some(Session { game: Game::Darts(m), result, face, .. }) = &t.get::<Leisure>().session else { panic!("it is gone") };
            if result.is_some() {
                break;
            }
            (m.game.turn, m.game.ready(), m.game.left, m.game.stuck.len(), face.is_none())
        };
        assert!(left[0] <= FROM && left[1] <= FROM && darts <= 3);
        let throws = if turn == Side::Me { t.me } else { rival };
        let at = flat(t.app.world().get::<Body>(throws).unwrap().at) - POOL;
        if at.distance(OCHE) < 0.2 && ready {
            stood += 1;
            // Only once the camera has turned to the board: a throw before that is refused.
            if turn == Side::Me && stood > 2 && turned {
                let (n, times) = if left[0] > 60 { (20, 1) } else { wants(left[0]) };
                let p = field(n, times);
                let mut view = t.get_mut::<View>();
                view.eye = over(POOL + OCHE, floor + 1.6);
                view.forward = (BOARD + Vec3::new(0.0, floor + p.y, -p.x) - view.eye).normalize();
                t.tap(Action::Fire, 1);
                // The throw waits a moment for the camera to settle on the board, so give it a few seconds of frames.
                let mut thrown = false;
                for _ in 0..180 {
                    t.run(1);
                    let Some(Session { game: Game::Darts(m), .. }) = &t.get::<Leisure>().session else { panic!("it is gone") };
                    if m.game.stuck.len() > darts || m.game.turn != turn {
                        thrown = true;
                        break;
                    }
                }
                assert!(thrown, "the click was never thrown");
                assert!(t.place(Prop::Dart).is_some());
                both[0] += 1;
                stood = 0;
            }
        } else if darts > 0 && turn == Side::Rival {
            both[1] += 1;
        }
        assert_eq!(t.get::<Partner>().0.map(|p| p.0), Some(rival));
        t.run(1);
    }
    assert!(both[0] > 5 && both[1] > 5, "{both:?}");
    t.run(2);
    let cash = t.get::<Wallet>().cash;
    assert!(cash == 10 || cash == 20, "{cash}");
    t.tap(Action::Interact, 1);
    assert_eq!((t.plays().0, t.get::<Partner>().0), (false, None));
}

#[test]
fn a_game_of_pool_is_played_to_its_end_by_both() {
    use crate::{
        places::{POOL, RIVAL},
        pool::{HALF, RAIL, Side},
        wants::Partner,
    };
    let mut t = Test::new(over(POOL + Vec2::new(0.7, 2.05), 0.0), 15);
    t.run(5);
    assert!(t.get::<Prompt>().text.contains("POOL FOR $10"), "{}", t.get::<Prompt>().text);
    t.tap(Action::Interact, 1);
    assert_eq!((t.plays().0, t.get::<Wallet>().cash), (true, 5));
    let rival = t.get::<Leisure>().posts[RIVAL].who().unwrap();
    let (mut both, mut longest) = ([0; 2], 0);
    let mut chance = Chance(3);
    let mut quiet = 0;
    for n in 0..60_000 {
        assert!(n < 59_999, "it never ends: {both:?}");
        let (turn, plan, rolls) = {
            let l = t.get::<Leisure>();
            let Some(Session { game: Game::Pool(table), result, .. }) = &l.session else { panic!("it is gone") };
            if result.is_some() {
                break;
            }
            let g = &table.game;
            (g.turn, (g.turn == Side::Me).then(|| g.think(Side::Me, 1.0, &mut chance)), g.rolling)
        };
        quiet = if rolls { 0 } else { quiet + 1 };
        longest = longest.max(quiet);
        for who in [t.me, rival] {
            let at = flat(t.app.world().get::<Body>(who).unwrap().at) - POOL;
            assert!(at.abs().cmpge(HALF + Vec2::splat(RAIL + 0.2)).any(), "{at} is in the table");
        }
        if let (Some((aim, power)), false) = (plan, rolls) {
            t.get_mut::<View>().forward = over(aim, -0.9);
            if quiet == 1 {
                t.run(150);
                assert!(t.get::<Playing>().hands.unwrap().bent, "at the ball by now");
                t.holds(Prop::Cue);
                // Once more from the same place, for it has not changed; the way was only looked for again.
                let frames = (power * 1.2 / DT).ceil().max(1.0) as u32;
                t.tap(Action::Fire, frames);
                both[0] += 1;
            }
        } else if turn == Side::Rival && quiet == 1 {
            both[1] += 1;
        }
        assert_eq!(t.get::<Partner>().0.map(|p| p.0), Some(rival));
        t.run(1);
    }
    assert!(both[0] > 2 && both[1] > 1, "{both:?}");
    assert!(longest < 260, "somebody waits for {longest} frames");
    t.run(2);
    let cash = t.get::<Wallet>().cash;
    assert!(cash == 5 || cash == 25, "{cash}");
    t.tap(Action::Interact, 1);
    assert_eq!((t.plays().0, t.get::<Partner>().0), (false, None));
}

#[test]
fn a_pot_goes_down_from_the_mole_and_comes_up_full() {
    let pier = &PIERS[0];
    let mut t = Test::new(pier.at, 20);
    t.get_mut::<View>().forward = Vec3::Z;
    t.get_mut::<Leisure>().book = Book { rod: true, pots: 1, ..default() };
    t.run(3);
    t.tap(Action::Interact, 1);
    t.run(3);
    assert!(t.get::<Playing>().text.contains("set a pot (1 left)"), "{}", t.get::<Playing>().text);
    t.tap(Action::Aim, 1);
    t.run(1);
    assert!(t.place(Prop::Pot).is_some() && t.get::<Playing>().hands.is_some());
    let mut last = t.place(Prop::Pot).unwrap().translation;
    // It goes down without a jump, and the buoy swims where it was set.
    for _ in 0..60 {
        t.run(1);
        if let Some(now) = t.place(Prop::Pot).map(|p| p.translation) {
            assert!(now.distance(last) < 0.45, "{last} to {now}");
            last = now;
        }
    }
    t.run(20);
    let book = &t.get::<Leisure>().book;
    assert_eq!((book.pots, book.set.len()), (0, 1));
    let place = book.set[0].at;
    assert!(flat(t.place(Prop::Buoy).unwrap().translation).distance(place) < 0.1);
    assert_eq!(t.get::<Blips>().0["leisure/pot-0"].at, over(place, places::SEA));
    // They go on fishing, and leave.
    assert!(t.place(Prop::Rod).is_some());
    t.tap(Action::Interact, 1);
    t.run(2);
    assert!(t.get::<Prompt>().text.contains("TAKE UP THE EMPTY POT"), "{}", t.get::<Prompt>().text);
    t.get_mut::<Clock>().day += 1;
    t.run(2);
    assert!(t.get::<Prompt>().text.contains("HAUL THE POT · 4 in it"), "{}", t.get::<Prompt>().text);
    t.tap(Action::Reload, 1);
    t.run(70);
    assert!(t.place(Prop::Pot).is_some() && t.get::<Playing>().text.contains(" kg"), "{}", t.get::<Playing>().text);
    assert!(t.place(Prop::Fish(19)).is_some() || t.place(Prop::Fish(20)).is_some());
    t.run(80);
    assert!(!t.plays().0 && t.place(Prop::Buoy).is_none());
    let book = &t.get::<Leisure>().book;
    assert_eq!((book.pots, book.set.len(), book.basket.len()), (1, 0, 4));
    assert!(!t.get::<Blips>().0.contains_key("leisure/pot-0"));
}

#[test]
fn the_trawler_tows_a_net_and_brings_it_in() {
    let mut t = Test::new(Vec3::new(700.0, -1.0, 0.0), 0);
    let half = Vec3::new(2.5, 1.5, 7.0);
    let hull = Body { at: Vec3::new(700.0, -2.0, 0.0), half, velocity: Vec3::Z * 4.0, ..default() };
    let trawler = Vehicle { model: crate::sea::TRAWLER.into(), ..default() };
    let boat = t.app.world_mut().spawn((hull, trawler, OffRoad::Boat, Pedals::default())).id();
    t.app.world_mut().entity_mut(t.me).insert(Seated { car: boat, seat: 0 }).remove::<Walk>();
    let sail = |t: &mut Test, frames: u32| {
        for _ in 0..frames {
            let mut b = t.app.world_mut().get_mut::<Body>(boat).unwrap();
            let way = b.velocity * DT;
            b.at += way;
            t.run(1);
        }
    };
    sail(&mut t, 3);
    assert!(t.get::<Prompt>().text.contains("LET OUT THE NET"), "{}", t.get::<Prompt>().text);
    t.tap(Action::Reload, 1);
    sail(&mut t, 90);
    assert!(t.get::<Prompt>().text.contains("HAUL THE NET"), "{}", t.get::<Prompt>().text);
    let stern = t.app.world().get::<Body>(boat).unwrap().at.z - half.z;
    let corks = t.all(Prop::Float);
    assert!(corks.len() == 7 && corks.iter().all(|c| (15.0..25.0).contains(&(stern - c.translation.z))));
    sail(&mut t, 900);
    let n = t.get::<Leisure>().towed.as_ref().unwrap().net.fish.len();
    assert!((4..=10).contains(&n), "{n} on 180 m");
    t.tap(Action::Reload, 1);
    sail(&mut t, 130);
    let l = t.get::<Leisure>();
    assert!(l.towed.is_none() && l.book.hold.len() >= n && l.book.basket.is_empty());
    assert!(t.all(Prop::Float).is_empty());
    // Whoever leaves the wheel does not lose it.
    t.run(2);
    t.tap(Action::Reload, 1);
    sail(&mut t, 100);
    assert!(t.get::<Leisure>().towed.is_some());
    t.app.world_mut().entity_mut(t.me).remove::<Seated>();
    sail(&mut t, 130);
    assert!(t.get::<Leisure>().towed.is_none());
}

#[test]
fn the_phone_tells_where_they_bite_and_marks_it() {
    let mut t = Test::new(Vec3::new(300.0, 0.0, 300.0), 0);
    assert_eq!(*t.get::<OnPhone>(), OnPhone(None));
    t.get_mut::<Leisure>().book.rod = true;
    t.run(2);
    assert_eq!(*t.get::<OnPhone>(), OnPhone(Some((0, SPECIES.len()))));
    t.send(OpenApp);
    let menu = t.get::<Menu>().clone();
    assert_eq!((menu.title.as_str(), menu.rows.len()), ("Fishing", 1 + 6 + 1));
    assert!(menu.rows[1].text == "The mole" && menu.rows[1].right.contains("erring"), "{:?}", menu.rows);
    assert_eq!(super::app::bites(1, 23.0)[0], "Sturgeon");
    let tap = |t: &mut Test, action| {
        t.get_mut::<Pressed>().just = vec![action];
        t.run(1);
    };
    tap(&mut t, Action::Down);
    tap(&mut t, Action::Accept);
    let marks: Vec<_> = t.get_mut::<Messages<MarkMap>>().drain().map(|m| m.0).collect();
    assert_eq!(marks, [flat(PIERS[0].at)]);
    tap(&mut t, Action::Up);
    tap(&mut t, Action::Up);
    tap(&mut t, Action::Accept);
    assert_eq!((t.get::<Menu>().title.as_str(), t.get::<Menu>().rows.len()), ("Catch book", SPECIES.len()));
    tap(&mut t, Action::Back);
    assert_eq!(t.get::<Menu>().title, "Fishing");
    tap(&mut t, Action::Back);
    assert!(t.get::<Menu>().owner.is_empty() && t.get::<Pressed>().focus == Focus::Game);
    assert_eq!(t.get_mut::<Messages<AppShut>>().drain().count(), 1);
}

#[test]
fn a_mug_goes_along_the_table_until_somebody_has_three() {
    use crate::{
        places::{HOST, MUGS, MUGS_END},
        pool::Side,
        wants::Partner,
    };
    let mut t = Test::new(over(MUGS + Vec2::Y * (MUGS_END + 0.2), 0.0), 15);
    t.run(5);
    assert!(t.get::<Prompt>().text.contains("MUG"), "{}", t.get::<Prompt>().text);
    assert!(t.place(Prop::Mug(0)).is_some() && t.place(Prop::Mug(1)).is_some());
    let cash = t.get::<Wallet>().cash;
    let me = t.app.world_mut().query_filtered::<Entity, With<Player>>().single(t.app.world()).unwrap();
    let full = Health { now: 50.0, full: 100.0, armour: 0.0 };
    t.app.world_mut().entity_mut(me).insert(full);
    t.tap(Action::Interact, 1);
    let rival = t.get::<Leisure>().posts[HOST].who().unwrap();
    let mut bars = 0;
    for n in 0..60_000 {
        assert!(n < 59_999, "it never ends");
        let (over, mine, on, power) = {
            let Some(Session { game: Game::Mugs(b), .. }) = &t.get::<Leisure>().session else { panic!("it is gone") };
            let m = &b.mugs;
            (m.over, m.ready() && m.turn == Side::Me, m.charge.on(), m.charge.power())
        };
        if over {
            break;
        }
        assert_eq!(t.get::<Partner>().0.map(|p| p.0), Some(rival));
        bars += usize::from(t.get::<Playing>().bar.is_some());
        if mine { charged(&mut t, on, power, 0.67) } else { t.run(1) }
    }
    t.run(2);
    let won = t.get::<Leisure>().book.best("mugs").is_some();
    assert!(bars > 20 && t.get::<Playing>().text.contains(if won { "You win" } else { "They win" }));
    assert_eq!(t.get::<Wallet>().cash, cash);
    assert_eq!(t.app.world().get::<Health>(me).unwrap().now, if won { 60.0 } else { 50.0 });
}

#[test]
fn a_parcel_goes_from_the_desk_to_a_shop() {
    use crate::{
        courier::{Door, LATE, PAY},
        places::COURIER_DESK,
        wants::{Arms, Doors, Errand, Parcel},
    };
    let mut t = Test::new(over(COURIER_DESK, 0.0), 0);
    let asked = |t: &mut Test| t.get_mut::<Messages<Parcel>>().drain().collect::<Vec<_>>();
    t.run(5);
    t.tap(Action::Interact, 1);
    assert!(asked(&mut t).is_empty() && t.get::<Leisure>().run.is_none(), "no shop is open");
    let shop = over(COURIER_DESK + Vec2::X * 300.0, 0.0);
    *t.get_mut::<Doors>() = Doors(vec![Door { name: "The Shop".into(), at: flat(shop) }]);
    for (late, pays) in [(false, PAY), (true, LATE)] {
        let me = t.me;
        t.app.world_mut().get_mut::<Body>(me).unwrap().at = over(COURIER_DESK, 0.0);
        t.run(20);
        assert!(t.get::<Prompt>().text.contains("TAKE A PARCEL"), "{}", t.get::<Prompt>().text);
        t.tap(Action::Interact, 1);
        assert_eq!(asked(&mut t), [Parcel::New]);
        *t.get_mut::<Arms>() = Arms(Some(true));
        t.run(3);
        assert!(t.get::<Errand>().0.as_ref().is_some_and(|e| e.2) && t.get::<Blips>().0.contains_key("leisure/parcel"));
        assert!(t.get::<Prompt>().text.contains("BACK"), "{}", t.get::<Prompt>().text);
        if late {
            t.get_mut::<Leisure>().run.as_mut().unwrap().left = 0.01;
        }
        t.app.world_mut().get_mut::<Body>(me).unwrap().at = shop;
        *t.get_mut::<Arms>() = Arms(None);
        t.run(3);
        let cash = t.get::<Wallet>().cash;
        t.tap(Action::Interact, 1);
        assert!(asked(&mut t).is_empty() && t.get::<Leisure>().run.is_some(), "it lies in the car");
        *t.get_mut::<Arms>() = Arms(Some(true));
        t.run(3);
        t.tap(Action::Interact, 1);
        assert_eq!((asked(&mut t), t.get::<Wallet>().cash), (vec![Parcel::Handed], cash + pays));
        *t.get_mut::<Arms>() = Arms(None);
        t.run(2);
        assert!(t.get::<Errand>().0.is_none() && !t.get::<Blips>().0.contains_key("leisure/parcel"));
    }
    assert_eq!(t.get::<Leisure>().book.best("courier"), Some(2));
}

/// A friend beside the player, whom core moves to where the game wants them.
fn brings(t: &mut Test, at: Vec3) -> Entity {
    let body = Body { at, half: Vec3::new(0.3, 0.9, 0.3), ..default() };
    let who = t.app.world_mut().spawn((body, Person { role: Role::Story, seed: 9 }, Act::Move, Walk::default())).id();
    t.get_mut::<wants::Friend>().0 = Some(Mate { who, name: "Kim", skill: [0.5; 4] });
    let walks = move |goes: Res<FriendGoes>, mut folk: Query<(&Body, &mut Walk)>| {
        let Ok((body, mut walk)) = folk.get_mut(who) else { return };
        *walk = goes.0.map_or(Walk::default(), |(to, face, _)| {
            let off = to - flat(body.at);
            Walk { way: off.normalize_or_zero(), speed: (off.length() * 5.0).min(3.6), face: Some(face), jump: false }
        });
    };
    t.app.add_systems(Update, walks.after(Phase::Think).before(Phase::Move));
    t.run(2);
    who
}

#[test]
fn a_friend_plays_pool_for_nothing_and_the_regular_makes_room() {
    use crate::{
        places::{KEEPERS, POOL, RIVAL},
        pool::Side,
        wants::Partner,
    };
    let mut t = Test::new(over(POOL + Vec2::new(0.7, 2.05), 0.0), 3);
    let kim = brings(&mut t, over(POOL + Vec2::new(2.0, 3.0), 0.0));
    let text = t.get::<Prompt>().text.clone();
    assert!(text.contains("POOL FOR $10") && text.contains("AGAINST KIM"), "{text}");
    // There is no money for a game with the regular, but none is asked for here.
    t.tap(Action::Reload, 1);
    assert_eq!((t.plays().0, t.get::<Wallet>().cash), (true, 3));
    t.run(60);
    assert_eq!(t.get::<Partner>().0.map(|p| p.0), Some(kim));
    assert!(t.get::<Playing>().title.contains("Kim"), "{}", t.get::<Playing>().title);
    let regular = t.get::<Leisure>().posts[RIVAL].who().unwrap();
    let off = flat(t.app.world().get::<Body>(regular).unwrap().at).distance(KEEPERS[RIVAL].at);
    assert!(off > 2.0, "in the way: {off}");
    // It is their turn.
    if let Some(Session { game: Game::Pool(table), .. }) = &mut t.get_mut::<Leisure>().session {
        table.game.turn = Side::Rival;
    }
    let mut strikes = false;
    for _ in 0..600 {
        t.run(1);
        let l = t.get::<Leisure>();
        strikes |= matches!(&l.session, Some(Session { game: Game::Pool(p), .. }) if p.game.rolling);
    }
    assert!(strikes, "Kim never plays");
    // They are called away: the game is over, and nothing is paid back.
    t.app.world_mut().despawn(kim);
    t.run(2);
    assert_eq!((t.plays().0, t.get::<Wallet>().cash, t.get::<FriendGoes>().0), (false, 3, None));
}

#[test]
fn a_duel_with_a_friend_ends_without_money_and_is_told() {
    let mut t = Test::new(over(places::KEEPERS[places::SHOOTER].at + Vec2::Y, 0.0), 20);
    brings(&mut t, over(places::COURT, 0.0));
    t.tap(Action::Reload, 1);
    assert!(t.plays().0);
    t.run(5);
    // Kim throws, and the player lets every ball of theirs fall short.
    let mut told = 0;
    for _ in 0..20_000 {
        t.tap(Action::Fire, 1);
        told += t.get_mut::<Messages<wants::Friendly>>().drain().count();
        if t.get::<Leisure>().session.as_ref().is_none_or(|s| s.result.is_some()) {
            break;
        }
    }
    let result = t.get::<Leisure>().session.as_ref().and_then(|s| s.result.clone()).unwrap();
    assert!(told == 1 && result.contains("Kim wins"), "{told}: {result}");
    assert_eq!((t.get::<Wallet>().cash, t.get::<Leisure>().book.best("hoops-duel")), (20, None));
}

#[test]
fn two_friends_have_an_empty_court_to_themselves() {
    let middle = Vec3::new(300.0, 0.0, 300.0);
    let mut t = Test::new(middle + Vec3::new(8.0, 0.0, 4.0), 0);
    let kim = brings(&mut t, middle + Vec3::new(10.0, 0.0, 4.0));
    *t.get_mut::<Courts>() = Courts(vec![wants::Court { id: 7, at: middle, yaw: FRAC_PI_2, players: None }]);
    t.run(2);
    assert!(t.get::<Prompt>().text.contains("PLAY AGAINST KIM"), "{}", t.get::<Prompt>().text);
    t.tap(Action::Interact, 1);
    assert!(!t.plays().0, "there is nobody else");
    t.run(2);
    t.tap(Action::Reload, 1);
    t.run(160);
    assert_eq!(t.plays(), (true, Focus::Play));
    assert!(t.get::<Match>().0.unwrap().guest);
    // On the other side, looking at the net, and both have a racket.
    let b = t.app.world().get::<Body>(kim).unwrap();
    assert!(b.at.x < middle.x - 6.0 && crate::turn_to(b.yaw, FRAC_PI_2).abs() < 0.1, "{} {}", b.at, b.yaw);
    assert_eq!(t.all(Prop::Racket).len(), 2);
}
