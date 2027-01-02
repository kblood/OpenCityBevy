//! Two and three games in one process. Words are passed by hand, and every game has its own mirrors and stand-ins, as the other
//! parts would make them.

use super::*;
use crate::{
    protocol::{Friend, Place, ShownPerson},
    seam::{Friends, GiveMoney, Scoreboard},
};
use std::time::Duration;

const DT: f32 = 0.05;

/// All the messages of a kind that a game has had, its own and the net's.
#[derive(Resource)]
struct Log<M>(Vec<M>);

fn keep<M: Message + Clone>(app: &mut App) {
    app.insert_resource(Log::<M>(Vec::new()));
    app.add_systems(Last, |mut new: MessageReader<M>, mut log: ResMut<Log<M>>| log.0.extend(new.read().cloned()));
}

struct Game {
    app: App,
    number: u8,
    /// Everything this game has said, for the tests to look at.
    said: Vec<SendWord>,
}

/// Games of the host and of guests, each with its own player, who stands `apart` metres east of the one before.
fn games(count: u8, apart: f32) -> Vec<Game> {
    let friend =
        |n: u8| Friend { number: n, name: format!("F{n}"), ping: 0, at: Vec3::X * apart * f32::from(n), yaw: 0.0, group: n, look: 0.0 };
    let mut all: Vec<Game> = (0..count)
        .map(|number| {
            let mut app = App::new();
            app.add_plugins(DeedsPlugin);
            app.configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain());
            app.insert_resource(if number == 0 { Side::Host } else { Side::Guest(number) });
            app.insert_resource(Friends((0..count).map(friend).collect()));
            app.insert_resource(Clock { seconds: 100.0, dt: DT, day: 1, hour: 12.0 });
            app.init_resource::<Time<Real>>().init_resource::<Weather>().init_resource::<Wallet>();
            app.init_resource::<Goal>().init_resource::<Blips>().init_resource::<Wanted>();
            if number > 0 {
                app.world_mut().resource_mut::<Wallet>().cash = OWN;
            }
            keep::<Hurt>(&mut app);
            keep::<Crash>(&mut app);
            keep::<Fired>(&mut app);
            keep::<Effect>(&mut app);
            keep::<PlaySound>(&mut app);
            keep::<GetIn>(&mut app);
            keep::<GetOut>(&mut app);
            keep::<Notice>(&mut app);
            keep::<Chatted>(&mut app);
            Game { app, number, said: vec![] }
        })
        .collect();
    // Everybody's own person, and everybody else's as a stand-in.
    for g in &mut all {
        for n in 0..count {
            let mine = n == g.number;
            let e = g.thing(NetId { maker: n, count: 0 }, n, mine);
            let at = friend(n).at;
            g.app.world_mut().entity_mut(e).insert((Person { role: Role::Player, seed: 1 }, Body { at, ..Body::default() }));
            if mine {
                g.app.world_mut().entity_mut(e).insert(Player);
            }
            g.mirror(NetId { maker: n, count: 0 }).insert(person(Some(n)));
        }
    }
    all
}

fn person(player: Option<u8>) -> ShownPerson {
    let (role, act) = (Role::Player, Act::Move);
    ShownPerson {
        role,
        seed: 1,
        act,
        pastime: None,
        seat: None,
        holds: String::new(),
        dead: false,
        player,
        wears: None,
        diver: None,
        lead: None,
    }
}

impl Game {
    /// A game entity with its mirror; kept here, or a stand-in for another's.
    fn thing(&mut self, id: NetId, keeper: u8, mine: bool) -> Entity {
        let world = self.app.world_mut();
        world.spawn((id, Kept(keeper), Place::default()));
        world.spawn((Numbered(id), Owner(if mine { "core" } else { AFAR }))).id()
    }
    fn mirror(&mut self, id: NetId) -> EntityWorldMut<'_> {
        let world = self.app.world_mut();
        let e = world.query::<(Entity, &NetId)>().iter(world).find(|m| *m.1 == id).map(|m| m.0).unwrap();
        world.entity_mut(e)
    }
    fn entity(&mut self, id: NetId) -> Entity {
        let world = self.app.world_mut();
        world.query::<(Entity, &Numbered)>().iter(world).find(|n| n.1.0 == id).map(|n| n.0).unwrap()
    }
    fn me(&mut self) -> Entity {
        self.entity(NetId { maker: self.number, count: 0 })
    }
    fn tell<M: Message>(&mut self, message: M) {
        self.app.world_mut().write_message(message);
    }
    /// What has been had of a kind since the last look.
    fn take<M: Message>(&mut self) -> Vec<M> {
        std::mem::take(&mut self.app.world_mut().resource_mut::<Log<M>>().0)
    }
    fn words(&self) -> impl Iterator<Item = &Word> {
        self.said.iter().map(|s| &s.what)
    }
}

/// The car `count` of player `keeper`, in every game, standing by the keeper.
fn car(all: &mut [Game], keeper: u8, count: u32) -> (NetId, Vec<Entity>) {
    let id = NetId { maker: keeper, count };
    let cars = all
        .iter_mut()
        .map(|g| {
            let e = g.thing(id, keeper, g.number == keeper);
            g.app.world_mut().entity_mut(e).insert((Vehicle { shape: 1.0, ..Vehicle::default() }, Body::default()));
            e
        })
        .collect();
    (id, cars)
}

/// One frame of every game, and then the words go where they are addressed.
fn frame(all: &mut [Game]) {
    let mut post: Vec<(u8, SendWord)> = vec![];
    for g in all.iter_mut() {
        g.app.world_mut().resource_mut::<Time<Real>>().advance_by(Duration::from_secs_f32(DT));
        g.app.update();
        let said: Vec<SendWord> = g.app.world_mut().resource_mut::<Messages<SendWord>>().drain().collect();
        g.said.extend(said.iter().cloned());
        post.extend(said.into_iter().map(|w| (g.number, w)));
    }
    for (from, word) in post {
        for g in all.iter_mut().filter(|g| g.number != from && word.to.is_none_or(|to| to == g.number)) {
            g.tell(HeardWord { from, what: word.what.clone() });
        }
    }
}

fn frames(all: &mut [Game], n: usize) {
    (0..n).for_each(|_| frame(all));
}

fn hurt(who: Entity, by: Option<Entity>, how: Harm) -> Hurt {
    Hurt { who, by, amount: 10.0, how, at: Vec3::ZERO, push: Vec3::ZERO }
}

fn count<F: Fn(&Word) -> bool>(game: &Game, is: F) -> usize {
    game.words().filter(|w| is(w)).count()
}

// ---- harm and crashes ---------------------------------------------------------------------------------------------------

#[test]
fn harm_to_a_stand_in_goes_to_its_keeper_once() {
    let mut all = games(3, 10.0);
    let stranger = NetId { maker: 1, count: 7 };
    let on: Vec<Entity> = all.iter_mut().map(|g| g.thing(stranger, 1, g.number == 1)).collect();
    let shooter = all[2].me();
    all[2].tell(hurt(on[2], Some(shooter), Harm::Shot));
    // A fall is the keeper's own to see.
    all[2].tell(hurt(on[2], None, Harm::Fall));
    frames(&mut all, 4);
    let got = all[1].take::<Hurt>();
    assert!(got.len() == 1 && got[0].who == on[1] && got[0].by == Some(all[1].entity(NetId { maker: 2, count: 0 })));
    assert!(all[0].take::<Hurt>().is_empty());
    assert_eq!(count(&all[2], |w| matches!(w, Word::Hurt { .. })), 1);
    assert_eq!(count(&all[1], |w| matches!(w, Word::Hurt { .. })), 0, "no echo");
    assert_eq!(all[2].said.iter().find(|s| matches!(s.what, Word::Hurt { .. })).unwrap().to, Some(1));

    let mut all = games(2, 10.0);
    let on: Vec<Entity> = all.iter_mut().map(|g| g.thing(stranger, 1, g.number == 1)).collect();
    all[0].tell(hurt(on[0], None, Harm::Fire));
    frame(&mut all);
    frame(&mut all);
    let got = all[1].take::<Hurt>();
    assert!(got.len() == 1 && got[0].who == on[1] && got[0].amount == 10.0);
    assert_eq!(count(&all[1], |w| matches!(w, Word::Hurt { .. })), 0);
}

#[test]
fn friends_hurt_each_other_only_when_they_have_said_so() {
    for friendly_fire in [false, true] {
        let mut all = games(2, 10.0);
        all.iter_mut().for_each(|g| g.app.world_mut().resource_mut::<Rules>().friendly_fire = friendly_fire);
        let (me, friend) = (all[0].me(), all[0].entity(NetId { maker: 1, count: 0 }));
        // The host's rule reaches the guest.
        frames(&mut all, 10);
        for how in [Harm::Shot, Harm::Fist, Harm::Car] {
            all[0].tell(hurt(friend, Some(me), how));
        }
        frames(&mut all, 2);
        assert_eq!(all[1].take::<Hurt>().len(), 3 * usize::from(friendly_fire), "{friendly_fire}");
        assert_eq!(all[0].app.world().get::<Shielded>(friend).is_some(), !friendly_fire);
    }
}

#[test]
fn a_crash_between_two_keepers_counts_once_on_each_side() {
    let crash = |car, other| Crash { car, other: Some(other), speed: 9.0, at: Vec3::ZERO };
    for both_see_it in [false, true] {
        let mut all = games(2, 10.0);
        let (_, a) = car(&mut all, 0, 1);
        let (_, b) = car(&mut all, 1, 1);
        // Core puts the faster one first; here that is the stand-in.
        all[0].tell(crash(b[0], a[0]));
        if both_see_it {
            all[1].tell(crash(b[1], a[1]));
        }
        frames(&mut all, 5);
        let theirs = all[1].take::<Crash>();
        // Its own message, where it saw the crash, or else one for its car from the word.
        assert_eq!(theirs.len(), 1, "{both_see_it}");
        if !both_see_it {
            assert!(theirs[0].car == b[1] && theirs[0].other == Some(a[1]));
            assert_eq!(count(&all[1], |w| matches!(w, Word::Crash { .. })), 0, "no echo");
        }
        assert_eq!(count(&all[0], |w| matches!(w, Word::Crash { .. })), 1);
    }
}

// ---- seen and heard -----------------------------------------------------------------------------------------------------

#[test]
fn what_is_near_a_friend_is_shown_there_once_and_not_sent_back() {
    let mut all = games(3, 120.0);
    let me = all[0].me();
    // The budget fills.
    frames(&mut all, 10);
    all[0].said.clear();
    all[0].tell(Fired { by: me, from: Vec3::ZERO, to: Vec3::Z * 20.0, hit: None });
    all[0].tell(PlaySound { name: "door".into(), at: Some(Vec3::X * 100.0), volume: 1.0, pitch: 1.0 });
    all[0].tell(PlaySound { name: "click".into(), at: None, volume: 1.0, pitch: 1.0 });
    all[0].tell(Effect { kind: Fx::Dust, at: Vec3::X * 80.0, way: Vec3::Y, size: 1.0 });
    all[0].tell(Utter { who: me, what: Cue::Hello });
    frames(&mut all, 2);
    // Player 1 is 120 m off: hears the shot and the door beside them, sees the dust, but not the voice 120 m away. Player 2 is at
    // 240 m: nothing.
    let to = |n| {
        let shown = all[0].said.iter().filter(|s| s.to == Some(n) && !matches!(s.what, Word::Shared(_)));
        shown.map(|s| s.what.clone()).collect::<Vec<_>>()
    };
    let near = to(1);
    assert_eq!(near.len(), 3, "{near:?}");
    assert!(near.iter().any(|w| matches!(w, Word::Sound { name, .. } if name == "door")));
    assert!(to(2).is_empty());
    assert_eq!((all[1].take::<Fired>().len(), all[1].take::<PlaySound>().len(), all[1].take::<Effect>().len()), (1, 1, 1));
    frames(&mut all, 3);
    assert!(all[1].said.iter().all(|s| !matches!(s.what, Word::Shot { .. } | Word::Sound { .. } | Word::Effect { .. })), "no echo");
    // Its own money, said once as it joined, is all it has had to say.
    assert!(all[2].said.iter().all(|s| matches!(s.what, Word::Brings { .. })), "no echo");
}

#[test]
fn shots_of_a_stand_in_are_not_sent_and_one_noise_is_not_heard_twice() {
    let mut all = games(2, 5.0);
    let friend = all[0].entity(NetId { maker: 1, count: 0 });
    all[0].tell(Fired { by: friend, from: Vec3::ZERO, to: Vec3::Z, hit: None });
    frame(&mut all);
    assert_eq!(count(&all[0], |w| matches!(w, Word::Shot { .. })), 0);
    // Both machines hear the same crash of their own.
    for g in &mut all {
        g.tell(PlaySound { name: "crash".into(), at: Some(Vec3::ONE), volume: 1.0, pitch: 1.0 });
    }
    frame(&mut all);
    all.iter_mut().for_each(|g| _ = g.take::<PlaySound>());
    frames(&mut all, 2);
    assert!(all[0].take::<PlaySound>().is_empty() && all[1].take::<PlaySound>().is_empty());
}

#[test]
fn at_most_about_forty_a_second_and_the_near_and_loud_win() {
    let mut all = games(2, 5.0);
    for _ in 0..20 {
        for far in 0..10 {
            let at = Some(Vec3::new(5.0 + 6.0 * far as f32, 0.0, 0.0));
            all[0].tell(PlaySound { name: format!("s{far}"), at, volume: 1.0, pitch: 1.0 });
        }
        frame(&mut all);
    }
    // One second.
    let sounds: Vec<&String> = all[0]
        .words()
        .filter_map(|w| match w {
            Word::Sound { name, .. } => Some(name),
            _ => None,
        })
        .collect();
    assert!((35..=48).contains(&sounds.len()), "{}", sounds.len());
    assert!(sounds.iter().filter(|s| **s == "s0").count() == 20 && !sounds.iter().any(|s| **s == "s9"));
}

// ---- seats --------------------------------------------------------------------------------------------------------------

#[test]
fn a_passenger_asks_the_keeper_and_only_one_gets_the_seat() {
    let mut all = games(3, 2.0);
    let (_, cars) = car(&mut all, 0, 1);
    for n in [1, 2] {
        let me = all[n].me();
        let c = cars[n];
        all[n].tell(GetIn { who: me, car: c, seat: 1, force: false });
    }
    frames(&mut all, 2);
    let let_in = all[0].take::<GetIn>();
    assert!(let_in.len() == 1 && let_in[0].who == all[0].entity(NetId { maker: 1, count: 0 }));
    assert_eq!(count(&all[0], |w| matches!(w, Word::Refused { why, .. } if why == "That seat is taken.")), 1);
    let refused = all[0].said.iter().find(|s| matches!(s.what, Word::Refused { .. })).unwrap().to;
    assert_eq!(refused, Some(2));
    frames(&mut all, 1);
    let notices: Vec<Notice> = all[2].take();
    assert!(notices.iter().any(|n| n.text == "That seat is taken." && n.answer));
    // Core has sat the refused one down nevertheless: out again.
    let me = all[2].me();
    let c = cars[2];
    all[2].app.world_mut().entity_mut(me).insert(Seated { car: c, seat: 1 });
    frame(&mut all);
    assert!(all[2].take::<GetOut>().iter().any(|g| g.who == me));
    // The first one gets out again, and the keeper shows it.
    let me = all[1].me();
    let c = cars[1];
    all[1].app.world_mut().entity_mut(me).insert(Seated { car: c, seat: 1 });
    frame(&mut all);
    all[1].tell(GetOut { who: me, dive: false });
    frames(&mut all, 2);
    assert_eq!(count(&all[1], |w| matches!(w, Word::GetOut { .. })), 1);
}

#[test]
fn the_keeper_lets_the_guests_person_in_and_out() {
    let mut all = games(2, 2.0);
    let (_, cars) = car(&mut all, 0, 1);
    let (me, c) = (all[1].me(), cars[1]);
    all[1].tell(GetIn { who: me, car: c, seat: 2, force: false });
    frame(&mut all);
    let guest = all[0].entity(NetId { maker: 1, count: 0 });
    all[0].app.update();
    let got: Vec<GetIn> = all[0].take();
    assert!(got.len() == 1 && got[0].who == guest && got[0].car == cars[0] && got[0].seat == 2);
    all[1].tell(GetOut { who: me, dive: true });
    frame(&mut all);
    all[0].app.update();
    let got: Vec<GetOut> = all[0].take();
    assert!(got.len() == 1 && got[0].who == guest && got[0].dive);
    assert_eq!(count(&all[0], |w| matches!(w, Word::GetIn { .. } | Word::GetOut { .. })), 0, "no echo");
}

#[test]
fn at_the_wheel_one_asks_for_the_car_and_climbs_in_when_it_is_ours() {
    let mut all = games(2, 2.0);
    let (id, cars) = car(&mut all, 0, 1);
    let (me, c) = (all[1].me(), cars[1]);
    all[1].tell(GetIn { who: me, car: c, seat: 0, force: true });
    frame(&mut all);
    assert_eq!(count(&all[1], |w| matches!(w, Word::Want { what } if *what == id)), 1);
    all[1].take::<GetIn>();
    frames(&mut all, 5);
    assert!(all[1].take::<GetIn>().is_empty());
    // The mirrors have changed hands.
    all[1].app.world_mut().entity_mut(c).insert(Owner("core"));
    frame(&mut all);
    let got: Vec<GetIn> = all[1].take();
    assert!(got.len() == 1 && got[0].car == c && got[0].seat == 0 && got[0].force);
    frames(&mut all, 2);
    assert_eq!(count(&all[1], |w| matches!(w, Word::Want { .. } | Word::GetIn { .. })), 1);
}

#[test]
fn without_an_answer_the_wish_is_dropped_after_two_seconds() {
    let mut all = games(2, 2.0);
    let (_, cars) = car(&mut all, 0, 1);
    let (me, c) = (all[1].me(), cars[1]);
    all[1].tell(GetIn { who: me, car: c, seat: 0, force: false });
    frames(&mut all, 30);
    assert!(all[1].take::<Notice>().is_empty());
    frames(&mut all, 20);
    assert_eq!(all[1].take::<Notice>().len(), 1);
    all[1].take::<GetIn>();
    all[1].app.world_mut().entity_mut(c).insert(Owner("core"));
    frame(&mut all);
    assert!(all[1].take::<GetIn>().is_empty());
}

#[test]
fn a_press_while_the_car_is_between_two_keepers_is_not_lost() {
    let mut all = games(2, 2.0);
    let (id, cars) = car(&mut all, 0, 1);
    let (me, c) = (all[1].me(), cars[1]);
    // The old keeper's mirror has gone, and the word that hands the car over is still on the way.
    all[1].mirror(id).despawn();
    all[1].tell(GetIn { who: me, car: c, seat: 0, force: true });
    frames(&mut all, 2);
    all[1].take::<GetIn>();
    all[1].app.world_mut().entity_mut(c).insert(Owner("core"));
    frame(&mut all);
    let got: Vec<GetIn> = all[1].take();
    assert!(got.len() == 1 && got[0].car == c && got[0].seat == 0, "the press is lost: {}", got.len());
}

#[test]
fn a_passengers_press_while_the_car_is_between_two_keepers_is_asked_later_or_answered() {
    let mut all = games(2, 2.0);
    let (id, cars) = car(&mut all, 0, 1);
    let (me, c) = (all[1].me(), cars[1]);
    all[1].mirror(id).despawn();
    all[1].tell(GetIn { who: me, car: c, seat: 1, force: false });
    frames(&mut all, 2);
    assert_eq!(count(&all[1], |w| matches!(w, Word::GetIn { .. })), 0);
    // The new keeper's mirror is here.
    all[1].app.world_mut().spawn((id, Kept(0), Place::default()));
    frames(&mut all, 2);
    assert_eq!(count(&all[1], |w| matches!(w, Word::GetIn { car, seat: 1, .. } if *car == id)), 1, "the press is lost");
    assert!(all[1].take::<Notice>().is_empty());
}

#[test]
fn a_press_that_waits_for_a_keeper_in_vain_is_answered() {
    for seat in [0, 1] {
        let mut all = games(2, 2.0);
        let (id, cars) = car(&mut all, 0, 1);
        let (me, c) = (all[1].me(), cars[1]);
        all[1].mirror(id).despawn();
        all[1].tell(GetIn { who: me, car: c, seat, force: false });
        frames(&mut all, 50);
        assert_eq!(all[1].take::<Notice>().len(), 1, "seat {seat}");
    }
}

#[test]
fn a_friend_at_the_wheel_stays_there() {
    let mut all = games(2, 2.0);
    let (_, cars) = car(&mut all, 0, 1);
    let driver = all[1].entity(NetId { maker: 0, count: 0 });
    let (me, c) = (all[1].me(), cars[1]);
    all[1].app.world_mut().get_mut::<Vehicle>(c).unwrap().seats[0] = Some(driver);
    all[1].tell(GetIn { who: me, car: c, seat: 0, force: true });
    frame(&mut all);
    assert_eq!(count(&all[1], |w| matches!(w, Word::Want { .. })), 0);
    assert_eq!(all[1].take::<Notice>().len(), 1);
}

#[test]
fn a_driver_of_the_citys_is_pulled_out_before_the_car_is_asked_for() {
    let mut all = games(2, 2.0);
    let (id, cars) = car(&mut all, 0, 1);
    let citizen = NetId { maker: 0, count: 2 };
    let there: Vec<Entity> = all.iter_mut().map(|g| g.thing(citizen, 0, g.number == 0)).collect();
    for n in 0..2 {
        all[n].app.world_mut().get_mut::<Vehicle>(cars[n]).unwrap().seats[0] = Some(there[n]);
    }
    let (me, c) = (all[1].me(), cars[1]);
    all[1].tell(GetIn { who: me, car: c, seat: 0, force: true });
    frames(&mut all, 2);
    let got = all[0].take::<GetIn>();
    assert!(got.len() == 1 && got[0].force && got[0].seat == 0 && got[0].car == cars[0], "{got:?}");
    frames(&mut all, 60);
    assert_eq!(count(&all[1], |w| matches!(w, Word::Want { .. })), 0, "still at the wheel");
    all[1].app.world_mut().get_mut::<Vehicle>(c).unwrap().seats[0] = None;
    frames(&mut all, 2);
    assert_eq!(count(&all[1], |w| matches!(w, Word::Want { what } if *what == id)), 1);
    assert!(all[1].take::<Notice>().is_empty());
}

// ---- the host's ---------------------------------------------------------------------------------------------------------

#[test]
fn the_guest_shows_the_hosts_time_weather_purse_goal_and_marks() {
    let mut all = games(2, 5.0);
    all[0].app.world_mut().resource_mut::<Rules>().shared_purse = true;
    let host = all[0].app.world_mut();
    *host.resource_mut::<Clock>() = Clock { seconds: 900.0, dt: DT, day: 3, hour: 22.5 };
    host.resource_mut::<Weather>().rain = 0.7;
    host.resource_mut::<Wallet>().cash = 500;
    host.resource_mut::<Goal>().text = "Get to the quay".into();
    let blip = |icon| Blip { at: Vec3::ONE, icon, far: true };
    host.resource_mut::<Blips>().0.insert("missions/goal".into(), blip(BlipIcon::Goal));
    host.resource_mut::<Blips>().0.insert("lately".into(), blip(BlipIcon::Car));
    all[1].app.world_mut().resource_mut::<Blips>().0.insert("shop".into(), blip(BlipIcon::Shop));
    frames(&mut all, 10);
    let guest = all[1].app.world();
    let clock = *guest.resource::<Clock>();
    assert!((clock.seconds - 900.0).abs() < 1.0 && clock.day == 3 && (clock.hour - 22.5).abs() < 0.01, "{clock:?}");
    assert_eq!(guest.resource::<Weather>().rain, 0.7);
    assert_eq!(guest.resource::<Wallet>().cash, 500);
    assert_eq!(guest.resource::<Goal>().text, "Get to the quay");
    assert_eq!(guest.resource::<Blips>().0.keys().collect::<Vec<_>>(), ["missions/goal", "shop"]);
    // Both go away again.
    let host = all[0].app.world_mut();
    host.resource_mut::<Goal>().text.clear();
    host.resource_mut::<Blips>().0.clear();
    frames(&mut all, 10);
    assert!(all[1].app.world().resource::<Goal>().text.is_empty());
    assert_eq!(all[1].app.world().resource::<Blips>().0.len(), 1);
    // Once a second, and at a change, but not every frame.
    all[0].said.clear();
    frames(&mut all, 100);
    let n = count(&all[0], |w| matches!(w, Word::Shared(_)));
    assert!((4..=7).contains(&n), "{n} to the one guest");
}

#[test]
fn the_guests_clock_catches_up_without_jumps() {
    let mut all = games(2, 5.0);
    frames(&mut all, 10);
    let at = |g: &Game| g.app.world().resource::<Clock>().seconds;
    all[0].app.world_mut().resource_mut::<Clock>().seconds = at(&all[1]) + 2.0;
    let mut last = at(&all[1]);
    for _ in 0..40 {
        frame(&mut all);
        // The host's core would count on; here the test does it.
        all[0].app.world_mut().resource_mut::<Clock>().seconds += f64::from(DT);
        all[1].app.world_mut().resource_mut::<Clock>().seconds += f64::from(DT);
        let step = at(&all[1]) - last;
        last = at(&all[1]);
        assert!(step <= f64::from(DT) * 1.11 && step >= f64::from(DT) * 0.89, "{step}");
    }
    let off = at(&all[0]) - at(&all[1]);
    assert!(off > 0.0 && off < 2.0, "{off}");
}

#[test]
fn the_guest_pays_out_of_the_shared_purse_and_is_refused_when_it_is_empty() {
    let mut all = games(2, 5.0);
    all[0].app.world_mut().resource_mut::<Rules>().shared_purse = true;
    all[0].app.world_mut().resource_mut::<Wallet>().cash = 100;
    frames(&mut all, 10);
    // A shop on the guest takes its price there and then.
    wallet(&mut all[1]).cash -= 30;
    frames(&mut all, 40);
    assert_eq!((wallet(&mut all[0]).cash, wallet(&mut all[1]).cash), (70, 70));
    assert_eq!(count(&all[1], |w| matches!(w, Word::Pay { amount: 30, .. })), 1);
    // Earned: into the same purse.
    wallet(&mut all[1]).cash += 5;
    frames(&mut all, 40);
    assert_eq!(wallet(&mut all[0]).cash, 75);
    // Somebody else spends it first.
    wallet(&mut all[0]).cash = 10;
    wallet(&mut all[1]).cash -= 50;
    frames(&mut all, 40);
    assert_eq!((wallet(&mut all[0]).cash, wallet(&mut all[1]).cash), (10, 10));
    assert!(all[1].take::<Notice>().iter().any(|n| n.text.starts_with("The shared purse")));
}

/// What a guest of these tests has when it comes.
const OWN: i64 = 500;

fn wallet(game: &mut Game) -> Mut<'_, Wallet> {
    game.app.world_mut().resource_mut::<Wallet>()
}

fn saved(host: &Game, name: &str) -> Wallet {
    purse::of(host.app.world().resource::<SaveParts>(), name)
}

#[test]
fn everybody_has_a_purse_of_their_own_that_the_host_keeps() {
    let mut all = games(3, 5.0);
    wallet(&mut all[0]).cash = 9000;
    frames(&mut all, 10);
    assert_eq!([0, 1, 2].map(|n| wallet(&mut all[n]).cash), [9000, OWN, OWN]);
    wallet(&mut all[1]).cash -= 200;
    // Into the bank at a cash machine, and some of it out again.
    let mut w = wallet(&mut all[2]);
    (w.cash, w.account) = (100, 400);
    frames(&mut all, 40);
    wallet(&mut all[2]).cash += 50;
    wallet(&mut all[2]).account -= 50;
    frames(&mut all, 40);
    assert_eq!(wallet(&mut all[0]).cash, 9000);
    assert_eq!((wallet(&mut all[1]).cash, saved(&all[0], "F1").cash), (300, 300));
    let two = saved(&all[0], "F2");
    assert_eq!((two.cash, two.account), (150, 350));
    assert_eq!((wallet(&mut all[2]).cash, wallet(&mut all[2]).account), (150, 350));
    assert_eq!(count(&all[2], |w| matches!(w, Word::Pay { .. })), 0, "moving is not paying");
    // More than there is.
    wallet(&mut all[1]).cash -= 1000;
    frames(&mut all, 40);
    assert_eq!(wallet(&mut all[1]).cash, 300);
    assert!(all[1].take::<Notice>().iter().any(|n| n.text.starts_with("Your purse")));
    // Leaves, and comes back: the same purse, under the same name.
    let parts = all[0].app.world().resource::<SaveParts>().clone();
    let mut again = games(2, 5.0);
    again[0].app.insert_resource(parts);
    frames(&mut again, 10);
    assert_eq!(wallet(&mut again[1]).cash, 300);
}

#[test]
fn a_guests_dirty_money_is_kept_apart_and_saved() {
    let mut all = games(2, 5.0);
    wallet(&mut all[0]).dirty = 70;
    frames(&mut all, 10);
    assert_eq!(wallet(&mut all[1]).dirty, 0);
    wallet(&mut all[1]).dirty += 900;
    frames(&mut all, 40);
    wallet(&mut all[1]).dirty -= 300;
    frames(&mut all, 40);
    let kept = saved(&all[0], "F1");
    assert_eq!((kept.dirty, kept.cash, wallet(&mut all[0]).dirty), (600, OWN, 70));
    assert_eq!(wallet(&mut all[1]).dirty, 600);
    let parts = all[0].app.world().resource::<SaveParts>().clone();
    let mut again = games(2, 5.0);
    again[0].app.insert_resource(parts);
    frames(&mut again, 10);
    assert_eq!(wallet(&mut again[1]).dirty, 600);
}

#[test]
fn money_is_given_from_one_player_to_another() {
    let mut all = games(3, 5.0);
    wallet(&mut all[0]).cash = 100;
    frames(&mut all, 10);
    all[1].tell(GiveMoney { to: 2, amount: 200 });
    frames(&mut all, 40);
    all[2].tell(GiveMoney { to: 0, amount: 50 });
    all[0].tell(GiveMoney { to: 1, amount: 30 });
    // Too much, and less than nothing.
    all[1].tell(GiveMoney { to: 0, amount: 5000 });
    all[1].tell(GiveMoney { to: 0, amount: -5 });
    frames(&mut all, 40);
    assert_eq!([0, 1, 2].map(|n| wallet(&mut all[n]).cash), [120, OWN - 200 + 30, OWN + 200 - 50]);
    assert!(all[2].take::<Notice>().iter().any(|n| n.text == "F1 gave you $200."));
    assert!(all[1].take::<Notice>().iter().any(|n| n.text == "You have not got $5000 to give."));
}

#[test]
fn the_hosts_score_line_is_on_every_screen() {
    let mut all = games(3, 5.0);
    let score = Scoreboard { rows: vec![(0, "F0 1".into()), (2, "F2 3".into())], seconds_left: Some(60.0) };
    *all[0].app.world_mut().resource_mut::<Scoreboard>() = score.clone();
    frames(&mut all, 3);
    assert!(all[1..].iter().all(|g| *g.app.world().resource::<Scoreboard>() == score));
    // The seconds run: told once a second, not every frame.
    all[0].said.clear();
    for _ in 0..100 {
        let mut board = all[0].app.world_mut().resource_mut::<Scoreboard>();
        board.seconds_left = board.seconds_left.map(|s| s - DT);
        frame(&mut all);
    }
    let n = count(&all[0], |w| matches!(w, Word::Score { .. }));
    assert!((4..=6).contains(&n), "{n}");
    *all[0].app.world_mut().resource_mut::<Scoreboard>() = Scoreboard::default();
    frames(&mut all, 25);
    assert!(all[1].app.world().resource::<Scoreboard>().rows.is_empty());
}

// ---- stars, words and alone ---------------------------------------------------------------------------------------------

#[test]
fn stars_and_chat_reach_everybody_and_change_nobody_elses() {
    let mut all = games(3, 5.0);
    all[1].app.world_mut().resource_mut::<Wanted>().stars = 3;
    all[2].tell(Chat("Here!".into()));
    frames(&mut all, 3);
    for g in &mut all {
        if g.number != 1 {
            assert_eq!(g.app.world().resource::<TheirStars>().0.get(&1), Some(&3));
            assert_eq!(g.app.world().resource::<Wanted>().stars, 0);
        }
        if g.number != 2 {
            let chat: Vec<Chatted> = g.take();
            assert!(chat.len() == 1 && chat[0].name == "F2" && chat[0].text == "Here!");
        }
    }
    assert_eq!(count(&all[1], |w| matches!(w, Word::Stars(_))), 1);
    all[1].app.world_mut().resource_mut::<Wanted>().stars = 0;
    frames(&mut all, 2);
    assert!(all[0].app.world().resource::<TheirStars>().0.is_empty());
}

#[test]
fn the_hosts_mission_speaks_to_guests_who_are_near() {
    let mut all = games(3, 100.0);
    all[0].tell(Say { who: "Pell".into(), text: "Go on.".into(), seconds: 2.0, kind: Spoken::Mission });
    all[0].tell(Say { who: "Passer-by".into(), text: "Lovely day.".into(), seconds: 2.0, kind: Spoken::Street });
    all[0].app.world_mut().resource_mut::<Aloud>().0.push(("Follow the van".into(), true));
    frames(&mut all, 3);
    let to = |n| all[0].said.iter().filter(|s| s.to == Some(n) && !matches!(s.what, Word::Shared(_))).count();
    assert_eq!((to(1), to(2)), (2, 0));
    assert!(all[1].take::<Notice>().iter().any(|n| n.text == "Follow the van" && n.big));
    assert!(all[1].said.iter().all(|s| !matches!(s.what, Word::Say { .. } | Word::Notice { .. })));
}

#[test]
fn alone_nothing_is_said() {
    let mut all = games(2, 5.0);
    all[0].app.insert_resource(Side::Alone);
    let friend = all[0].entity(NetId { maker: 1, count: 0 });
    all[0].tell(hurt(friend, None, Harm::Shot));
    all[0].tell(PlaySound { name: "door".into(), at: Some(Vec3::ZERO), volume: 1.0, pitch: 1.0 });
    all[0].app.world_mut().resource_mut::<Wanted>().stars = 2;
    frames(&mut all, 30);
    assert!(all[0].said.is_empty());
}

#[test]
fn a_guest_brings_its_own_money_and_coming_again_gives_nothing() {
    let mut all = games(2, 5.0);
    let mut own = wallet(&mut all[1]);
    (own.cash, own.account, own.dirty) = (350, 40, 7);
    frames(&mut all, 40);
    let guest = wallet(&mut all[1]);
    assert_eq!((guest.cash, guest.account, guest.dirty), (350, 40, 7), "what is on the screen does not change");
    assert_eq!(saved(&all[0], "F1").cash, 350);
    wallet(&mut all[1]).cash -= 300;
    frames(&mut all, 40);
    // Leaves, and comes again with its own saved game's money: the purse is as it was left, and nothing is added to it.
    let parts = all[0].app.world().resource::<SaveParts>().clone();
    let mut again = games(2, 5.0);
    again[0].app.insert_resource(parts);
    wallet(&mut again[1]).cash = 900;
    frames(&mut again, 40);
    assert_eq!((wallet(&mut again[1]).cash, saved(&again[0], "F1").cash), (50, 50));
}
