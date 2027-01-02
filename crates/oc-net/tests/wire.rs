//! The wire between two, three and five apps in one process, over connections in memory. No window, no sound, no network card.

#![cfg(feature = "wire")]

use bevy::prelude::*;
use oc_contract::{Act, Keeper, Role};
use oc_figures::looks::{Kind, Looks};
use oc_net::protocol::{Bond, Kept, NetId, PROTOCOL, Place, SeenBy, ShownPerson, ShownThing, ShownTie, ShownVehicle, ThingKind, Word};
use oc_net::seam::{Came, Cut, Friends, HeardWord, Join, Leave, Open, SendWord, Side, Went};
use oc_net::wire::{Conditioner, MemoryHub, WirePlugin, WireSettings};
use std::time::{Duration, Instant};

#[derive(Resource, Default)]
struct Log {
    came: Vec<(u8, String)>,
    went: Vec<u8>,
    cut: Vec<String>,
    heard: Vec<(u8, Word)>,
}

fn note(
    mut log: ResMut<Log>,
    mut came: MessageReader<Came>,
    mut went: MessageReader<Went>,
    mut cut: MessageReader<Cut>,
    mut heard: MessageReader<HeardWord>,
) {
    log.came.extend(came.read().map(|c| (c.number, c.name.clone())));
    log.went.extend(went.read().map(|w| w.number));
    log.cut.extend(cut.read().map(|c| c.why.clone()));
    log.heard.extend(heard.read().map(|h| (h.from, h.what.clone())));
}

const BAD: Conditioner = Conditioner { delay: Duration::from_millis(100), jitter: Duration::from_millis(10), loss: 0.05 };

fn app(hub: &MemoryHub, conditioner: Option<Conditioner>) -> App {
    let mut app = App::new();
    // With a task pool, as in the game: systems may run on any thread.
    app.add_plugins((bevy::app::TaskPoolPlugin::default(), WirePlugin))
        .init_resource::<Log>()
        .add_systems(Update, note)
        .insert_resource(WireSettings { conditioner, memory: Some(hub.clone()), ..default() });
    app
}

fn step(apps: &mut [App]) {
    for app in apps.iter_mut() {
        app.update();
    }
    std::thread::sleep(Duration::from_millis(10));
}

fn run(apps: &mut [App], seconds: f32) {
    let start = Instant::now();
    while start.elapsed().as_secs_f32() < seconds {
        step(apps);
    }
}

#[track_caller]
fn until(apps: &mut [App], seconds: f32, what: &str, done: impl Fn(&mut [App]) -> bool) {
    let start = Instant::now();
    while !done(apps) {
        assert!(start.elapsed().as_secs_f32() < seconds, "never: {what}");
        step(apps);
    }
}

fn side(app: &App) -> Side {
    *app.world().resource::<Side>()
}

fn log(app: &App) -> &Log {
    app.world().resource::<Log>()
}

/// The host and as many guests, all in.
fn game(guests: usize, conditioner: Option<Conditioner>) -> (MemoryHub, Vec<App>) {
    let hub = MemoryHub::default();
    let mut apps = vec![app(&hub, conditioner)];
    apps[0].world_mut().write_message(Open { port: 47800, name: "Hanne".into() });
    step(&mut apps);
    assert_eq!(side(&apps[0]), Side::Host);
    for i in 1..=guests {
        apps.push(app(&hub, conditioner));
        apps[i].world_mut().write_message(Join { address: "somewhere".into(), name: format!("Guest {i}") });
        until(&mut apps, 8.0, "a guest gets in", |apps| side(&apps[i]) == Side::Guest(i as u8));
    }
    until(&mut apps, 8.0, "everybody knows everybody", |apps| apps.iter().all(|a| a.world().resource::<Friends>().0.len() == guests + 1));
    (hub, apps)
}

fn person(number: u8) -> ShownPerson {
    ShownPerson {
        role: Role::Civilian,
        seed: 7,
        act: Act::Move,
        pastime: None,
        seat: None,
        holds: String::new(),
        dead: false,
        player: Some(number),
        wears: None,
        diver: None,
        lead: None,
    }
}

fn car() -> ShownVehicle {
    ShownVehicle {
        model: "saloon".into(),
        paint: 3,
        keeper: Keeper::Civilian,
        shape: 1.0,
        on_fire: false,
        lights: false,
        siren: false,
        horn: false,
        blinker: 0,
        off_road: None,
        marks: None,
    }
}

fn place(x: f32, when: f64) -> Place {
    Place { at: Vec3::new(x, 0.0, 5.0), when, ..default() }
}

/// The entities with this number, each with whether it is a mirror of this machine's own.
fn mirrors(app: &mut App, id: NetId) -> Vec<(Entity, bool)> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &NetId, Has<SeenBy>)>();
    query.iter(world).filter(|m| *m.1 == id).map(|m| (m.0, m.2)).collect()
}

fn copy(app: &mut App, id: NetId) -> Option<Entity> {
    mirrors(app, id).iter().find(|m| !m.1).map(|m| m.0)
}

fn part<T: Component + Clone>(app: &mut App, id: NetId) -> Option<T> {
    let entity = copy(app, id)?;
    app.world().get::<T>(entity).cloned()
}

fn keep(app: &mut App, id: NetId, x: f32, seen_by: u8) -> Entity {
    let me = id.maker;
    app.world_mut().spawn((id, Kept(me), place(x, 1.0), car(), SeenBy(seen_by))).id()
}

const fn id(maker: u8, count: u32) -> NetId {
    NetId { maker, count }
}

#[test]
fn coming_going_and_friends() {
    let (_hub, mut apps) = game(2, None);
    assert_eq!(log(&apps[0]).came, [(1, "Guest 1".into()), (2, "Guest 2".into())]);
    assert_eq!(log(&apps[1]).came, [(0, "Hanne".into()), (2, "Guest 2".into())]);
    assert_eq!(log(&apps[2]).came, [(0, "Hanne".into()), (1, "Guest 1".into())]);

    // Where everybody is, also far away, without anybody seeing anybody.
    for (i, app) in apps.iter_mut().enumerate() {
        let n = i as u8;
        app.world_mut().spawn((id(n, 1), Kept(n), place(1000.0 * i as f32, 1.0), person(n), SeenBy(0)));
    }
    until(&mut apps, 4.0, "everybody's place is known", |apps| {
        apps.iter().all(|a| {
            let friends = &a.world().resource::<Friends>().0;
            friends.iter().enumerate().all(|(i, f)| f.number == i as u8 && (f.at.x - 1000.0 * i as f32).abs() < 0.1)
        })
    });
    let ping = |app: &App, n: usize| app.world().resource::<Friends>().0[n].ping;
    run(&mut apps, 1.2);
    assert!(ping(&apps[0], 1) < 200 && ping(&apps[2], 1) < 200);

    // One says goodbye.
    apps[1].world_mut().write_message(Leave);
    until(&mut apps, 3.0, "the others hear of it", |apps| log(&apps[0]).went == [1] && log(&apps[2]).went == [1]);
    assert_eq!(side(&apps[1]), Side::Alone);
    assert!(log(&apps[1]).cut.is_empty());
    assert!(apps[1].world().resource::<Friends>().0.is_empty());

    // The host closes: it is over for all.
    apps[0].world_mut().write_message(Leave);
    until(&mut apps, 3.0, "the guest is told", |apps| side(&apps[2]) == Side::Alone);
    assert_eq!(log(&apps[2]).cut, ["The host closed the game."]);
    assert_eq!(log(&apps[2]).went, [1, 0]);
    assert_eq!(side(&apps[0]), Side::Alone);
}

#[test]
fn a_guest_is_shown_the_line_to_the_host() {
    let (_hub, mut apps) = game(1, Some(BAD));
    let ping = |apps: &[App], on: usize, of: usize| apps[on].world().resource::<Friends>().0[of].ping;
    // A hundred milliseconds each way.
    until(&mut apps, 6.0, "the guest's page tells the line to the host", |apps| ping(apps, 1, 0) > 150);
    assert!(ping(&apps, 0, 1) > 150);
}

#[test]
fn a_full_game_and_another_version_say_why() {
    let (hub, mut apps) = game(3, None);
    apps.push(app(&hub, None));
    apps[4].world_mut().write_message(Join { address: "somewhere".into(), name: "Fifth".into() });
    until(&mut apps, 8.0, "the fifth is turned away", |apps| !log(&apps[4]).cut.is_empty());
    assert!(log(&apps[4]).cut[0].contains("full"), "{:?}", log(&apps[4]).cut);
    assert_eq!(side(&apps[4]), Side::Alone);
    assert_eq!(log(&apps[0]).came.len(), 3);

    // Guests of 0.5.86 or earlier, of 0.5.87, 0.5.88 or 0.5.89, of 0.5.90, of 0.5.91 (the protocol before this one), and one from later on:
    // all are told at once, each by its own version.
    let older = [
        (1, "you have 0.5.86 or earlier"),
        (2, "you have 0.5.87"),
        (3, "you have 0.5.88 or 0.5.89"),
        (4, "you have 0.5.90"),
        (PROTOCOL - 1, "you have 0.5.91"),
    ];
    for (protocol, yours) in older.into_iter().chain([(PROTOCOL + 1, "you have a newer one")]) {
        let (hub, mut apps) = game(0, None);
        apps[0].world_mut().resource_mut::<WireSettings>().game = "0.5.87".into();
        apps.push(app(&hub, None));
        apps[1].world_mut().resource_mut::<WireSettings>().protocol = protocol;
        apps[1].world_mut().write_message(Join { address: "somewhere".into(), name: "Other".into() });
        until(&mut apps, 8.0, "the other version is turned away", |apps| !log(&apps[1]).cut.is_empty());
        let why = &log(&apps[1]).cut[0];
        assert!(why.contains("The host has 0.5.87") && why.contains(yours), "{why}");
        assert!(log(&apps[0]).came.is_empty());
    }
}

#[test]
fn nobody_there() {
    let hub = MemoryHub::default();
    let mut apps = vec![app(&hub, None)];
    apps[0].world_mut().resource_mut::<WireSettings>().trying = 15.0;
    apps[0].world_mut().write_message(Join { address: "somewhere".into(), name: "Alone".into() });
    until(&mut apps, 25.0, "giving up", |apps| !log(&apps[0]).cut.is_empty());
    assert!(log(&apps[0]).cut[0].contains("No answer"), "{:?}", log(&apps[0]).cut);
    assert_eq!(side(&apps[0]), Side::Alone);
    assert!(log(&apps[0]).went.is_empty());
}

#[test]
fn a_lost_connection_is_noticed_on_both_sides() {
    let (_hub, mut apps) = game(1, None);
    keep(&mut apps[1], id(1, 1), 3.0, 0b001);
    until(&mut apps, 3.0, "the copy", |apps| copy(&mut apps[0], id(1, 1)).is_some());
    // The guest stops answering.
    let start = Instant::now();
    until(&mut apps[..1], 25.0, "the host notices", |apps| log(&apps[0]).went == [1]);
    assert!(start.elapsed() < Duration::from_millis(21500), "{:?}", start.elapsed());
    assert!(copy(&mut apps[0], id(1, 1)).is_none());

    // The other guest is told who went, also when nothing was said.
    let (_hub, mut apps) = game(2, None);
    let _ = apps.remove(1);
    until(&mut apps, 25.0, "the other guest hears", |apps| log(&apps[1]).went == [1]);

    let (_hub, mut apps) = game(1, None);
    // The host stops answering.
    let start = Instant::now();
    until(&mut apps[1..], 25.0, "the guest notices", |apps| !log(&apps[0]).cut.is_empty());
    assert!(start.elapsed() < Duration::from_millis(21500), "{:?}", start.elapsed());
    assert!(log(&apps[1]).cut[0].contains("lost"));
    assert_eq!(side(&apps[1]), Side::Alone);
}

/// A stretcher with somebody on it from the host, a bag on somebody's back from the guest.
#[test]
fn what_is_carried_or_lain_on_is_told_both_ways() {
    let (_hub, mut apps) = game(1, None);
    let stretcher = ShownThing {
        kind: ThingKind::Stretcher { covered: false },
        tie: Some(ShownTie {
            bond: Bond::Lies,
            who: Some(id(0, 7)),
            share: ShownTie::WHOLE,
            looks: Some(Box::new(Looks::new(Kind::Civilian, 3))),
        }),
    };
    let bag = ShownThing {
        kind: ThingKind::Loose("bag".into()),
        tie: Some(ShownTie { bond: Bond::Carries, who: Some(id(0, 7)), share: ShownTie::WHOLE, looks: None }),
    };
    for (n, thing) in [(0, &stretcher), (1, &bag)] {
        apps[n].world_mut().spawn((id(n as u8, 1), Kept(n as u8), place(3.0, 1.0), thing.clone(), SeenBy(0b11 & !(1 << n))));
    }
    until(&mut apps, 3.0, "both are told", |apps| {
        part::<ShownThing>(&mut apps[1], id(0, 1)).is_some() && part::<ShownThing>(&mut apps[0], id(1, 1)).is_some()
    });
    assert_eq!(part::<ShownThing>(&mut apps[1], id(0, 1)), Some(stretcher));
    assert_eq!(part::<ShownThing>(&mut apps[0], id(1, 1)), Some(bag));
}

#[test]
fn a_game_that_stands_still_for_ten_seconds_stays() {
    let (_hub, mut apps) = game(1, None);
    // First the host stands still, then the guest.
    for (still, going) in [(0, 1), (1, 0)] {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            apps[going].update();
            std::thread::sleep(Duration::from_millis(10));
        }
        run(&mut apps, 1.0);
        assert_eq!((side(&apps[0]), side(&apps[1])), (Side::Host, Side::Guest(1)), "after {still} stood still");
        assert!(log(&apps[0]).went.is_empty() && log(&apps[1]).cut.is_empty());
    }
}

#[test]
fn words_arrive_in_order_from_who_really_said_them() {
    for conditioner in [None, Some(BAD)] {
        let (_hub, mut apps) = game(2, conditioner);
        for i in 0..40 {
            let chat = |to| SendWord { to, what: Word::Chat(format!("{i}")) };
            // To all, to one guest through the host, and to the host.
            apps[1].world_mut().write_message(chat(None));
            apps[2].world_mut().write_message(chat(Some(1)));
            apps[0].world_mut().write_message(chat(Some(2)));
            step(&mut apps);
        }
        run(&mut apps, 1.5);
        let heard = |app: &App, from: u8| -> Vec<String> {
            log(app)
                .heard
                .iter()
                .filter(|h| h.0 == from)
                .map(|h| match &h.1 {
                    Word::Chat(s) => s.clone(),
                    other => panic!("{other:?}"),
                })
                .collect()
        };
        let all: Vec<String> = (0..40).map(|i| format!("{i}")).collect();
        assert_eq!(heard(&apps[0], 1), all);
        assert_eq!(heard(&apps[2], 1), all);
        assert_eq!(heard(&apps[1], 2), all);
        assert_eq!(heard(&apps[2], 0), all);
        assert!(heard(&apps[1], 0).is_empty() && heard(&apps[1], 1).is_empty());
        assert!(heard(&apps[0], 2).is_empty());
    }
}

#[test]
fn words_said_while_leaving_still_arrive_first() {
    let (_hub, mut apps) = game(2, None);
    for who in [1, 0] {
        let bye = |to| SendWord { to, what: Word::Chat(format!("bye from {who}")) };
        apps[who].world_mut().write_message(bye(None));
        apps[who].world_mut().write_message(Leave);
        until(&mut apps, 3.0, &format!("the word of {who} arrives"), |apps| {
            let said = (who as u8, Word::Chat(format!("bye from {who}")));
            log(&apps[2]).heard.contains(&said)
        });
    }
}

#[test]
fn mirrors_go_both_ways_and_between_guests() {
    for conditioner in [None, Some(BAD)] {
        let (_hub, mut apps) = game(2, conditioner);
        let (host_car, one, two) = (id(0, 1), id(1, 1), id(2, 1));
        let h = keep(&mut apps[0], host_car, 10.0, 0b110);
        let a = keep(&mut apps[1], one, 20.0, 0b101);
        keep(&mut apps[2], two, 30.0, 0b010);
        until(&mut apps, 4.0, "all copies", |apps| {
            copy(&mut apps[1], host_car).is_some()
                && copy(&mut apps[2], host_car).is_some()
                && copy(&mut apps[0], one).is_some()
                && copy(&mut apps[2], one).is_some()
                && copy(&mut apps[1], two).is_some()
        });
        run(&mut apps, 0.5);
        // Only to those in `SeenBy`, one copy each, and never back to the keeper.
        assert!(mirrors(&mut apps[0], two).is_empty());
        assert_eq!(mirrors(&mut apps[2], one).len(), 1);
        assert_eq!(mirrors(&mut apps[0], host_car).len(), 1);
        assert_eq!(part::<ShownVehicle>(&mut apps[2], one), Some(car()));
        assert_eq!(part::<Kept>(&mut apps[2], one), Some(Kept(1)));
        assert_eq!(part::<Place>(&mut apps[2], one).unwrap().at.x, 20.0);

        // Places move, `Shown` changes and `Kept` changes, host and guest keepers alike.
        for (app, entity) in [(0, h), (1, a)] {
            let world = apps[app].world_mut();
            world.entity_mut(entity).insert((place(99.0, 2.0), ShownVehicle { siren: true, ..car() }));
        }
        apps[1].world_mut().entity_mut(a).insert(Kept(0));
        until(&mut apps, 4.0, "the changes", |apps| {
            part::<Place>(&mut apps[2], one).unwrap().at.x == 99.0
                && part::<Place>(&mut apps[1], host_car).unwrap().at.x == 99.0
                && part::<ShownVehicle>(&mut apps[2], one).unwrap().siren
                && part::<Kept>(&mut apps[2], one) == Some(Kept(0))
        });

        // Leaving `SeenBy` takes the copy away, coming back brings it again, and so does despawning.
        apps[1].world_mut().entity_mut(a).insert(SeenBy(0b001));
        until(&mut apps, 4.0, "gone from one", |apps| copy(&mut apps[2], one).is_none());
        assert!(copy(&mut apps[0], one).is_some());
        apps[1].world_mut().entity_mut(a).insert(SeenBy(0b101));
        until(&mut apps, 4.0, "back again", |apps| copy(&mut apps[2], one).is_some());
        apps[1].world_mut().despawn(a);
        until(&mut apps, 4.0, "despawned everywhere", |apps| copy(&mut apps[0], one).is_none() && copy(&mut apps[2], one).is_none());

        // A player leaves: all their mirrors go.
        apps[2].world_mut().write_message(Leave);
        until(&mut apps, 4.0, "their car goes", |apps| copy(&mut apps[1], two).is_none() && copy(&mut apps[2], host_car).is_none());
        assert!(copy(&mut apps[1], host_car).is_some());
        // Their own mirror is the game's and stays.
        assert_eq!(mirrors(&mut apps[2], two).len(), 1);
    }
}

#[test]
fn a_thing_changes_hands() {
    let (_hub, mut apps) = game(2, Some(BAD));
    let thing = id(1, 9);
    let old = keep(&mut apps[1], thing, 1.0, 0b101);
    until(&mut apps, 4.0, "copies", |apps| copy(&mut apps[0], thing).is_some() && copy(&mut apps[2], thing).is_some());
    // The host takes it: its copy becomes its own mirror, and the guest lets go.
    let taken = copy(&mut apps[0], thing).unwrap();
    apps[0].world_mut().entity_mut(taken).insert((Kept(0), SeenBy(0b110), place(2.0, 500.0)));
    apps[1].world_mut().despawn(old);
    run(&mut apps, 2.0);
    assert_eq!(mirrors(&mut apps[0], thing), [(taken, true)]);
    for i in [1, 2] {
        assert_eq!(mirrors(&mut apps[i], thing).len(), 1);
        assert_eq!(part::<Kept>(&mut apps[i], thing), Some(Kept(0)));
        assert_eq!(part::<Place>(&mut apps[i], thing).unwrap().at.x, 2.0);
    }
}

#[test]
fn alone_nothing_runs() {
    let hub = MemoryHub::default();
    let mut apps = vec![app(&hub, None)];
    apps[0].world_mut().spawn((id(0, 1), Kept(0), place(1.0, 1.0), car(), SeenBy(0b10)));
    apps[0].world_mut().write_message(SendWord { to: None, what: Word::Chat("hello?".into()) });
    run(&mut apps, 0.2);
    assert_eq!(side(&apps[0]), Side::Alone);
    assert_eq!(oc_net::wire::stats(apps[0].world()).sent_bytes, 0);
    assert!(log(&apps[0]).heard.is_empty());
}
