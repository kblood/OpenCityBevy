//! The puppets against a stand-in for core: it makes what is asked for and writes down the rest.

use super::*;
use crate::{
    mirrors::Thing,
    protocol::{Bond, Friend, ShownThing, ShownTie, ThingKind, Word},
    seam::{Friends, HeardWord, Numbered},
};
use bevy::time::TimeUpdateStrategy;
use oc_figures::wants::{Wears, Wields};
use std::{f32::consts::FRAC_PI_2, time::Duration};

const DT: f64 = 1.0 / 60.0;

#[derive(Resource, Default)]
struct Heard {
    get_in: Vec<GetIn>,
    get_out: Vec<GetOut>,
    teleport: Vec<Teleport>,
    release: Vec<Release>,
    made: usize,
    /// Core answers `GetIn` at once, as it does for whoever stands in the car.
    seats: bool,
    /// Frames it takes to walk round and climb in.
    slow: u32,
    entering: Vec<(GetIn, u32)>,
    /// How often somebody sat down.
    sat: usize,
}

fn core(
    mut commands: Commands,
    mut heard: ResMut<Heard>,
    (mut people, mut cars): (MessageReader<MakePerson>, MessageReader<MakeCar>),
    (mut get_in, mut get_out): (MessageReader<GetIn>, MessageReader<GetOut>),
    (mut teleport, mut release): (MessageReader<Teleport>, MessageReader<Release>),
    mut bodies: Query<(&mut Body, &mut Act)>,
    mut owners: Query<&mut Owner>,
    mut vehicles: Query<&mut Vehicle>,
    seated: Query<&Seated>,
) {
    for m in people.read() {
        heard.made += 1;
        let half = Vec3::new(0.35, 0.9, 0.35);
        commands.entity(m.entity).insert((
            Person { role: m.role, seed: m.seed },
            Body { at: m.at, yaw: m.yaw, velocity: Vec3::ZERO, half },
            Owner(m.owner),
            (Motion::Free, Walk::default(), Act::Move, Health { now: 100.0, full: 100.0, armour: 0.0 }),
            Visibility::default(),
        ));
    }
    for m in cars.read() {
        heard.made += 1;
        commands.entity(m.entity).insert((
            Vehicle { model: m.model.clone(), paint: m.paint, keeper: m.keeper, shape: 1.0, ..default() },
            Body { at: m.at, yaw: m.yaw, velocity: Vec3::ZERO, half: Vec3::new(0.9, 0.7, 2.2) },
            Owner(m.owner),
            Pedals::default(),
            m.motion,
        ));
    }
    for g in get_in.read() {
        heard.get_in.push(*g);
        // As core does: nothing for whoever is in a seat or on the way, and no seat that is taken.
        let free = vehicles.get(g.car).is_ok_and(|c| c.seats[g.seat as usize].is_none() && !c.seats.contains(&Some(g.who)));
        if heard.seats && free && !seated.contains(g.who) && !heard.entering.iter().any(|e| e.0.who == g.who) {
            let slow = heard.slow;
            heard.entering.push((*g, slow));
        }
    }
    let mut entering = std::mem::take(&mut heard.entering);
    entering.retain_mut(|(g, left)| {
        let (Ok(mut car), Ok((_, mut act))) = (vehicles.get_mut(g.car), bodies.get_mut(g.who)) else { return false };
        if *left > 0 {
            *left -= 1;
            *act = Act::GetIn;
            return true;
        }
        if car.seats[g.seat as usize].is_none() {
            car.seats[g.seat as usize] = Some(g.who);
            *act = Act::Sit;
            commands.entity(g.who).insert(Seated { car: g.car, seat: g.seat });
            heard.sat += 1;
        }
        false
    });
    heard.entering = entering;
    for g in get_out.read() {
        heard.get_out.push(*g);
        if heard.seats
            && let Ok(s) = seated.get(g.who)
            && let Ok(mut car) = vehicles.get_mut(s.car)
        {
            car.seats[s.seat as usize] = None;
            commands.entity(g.who).remove::<Seated>();
        }
    }
    for t in teleport.read() {
        heard.teleport.push(*t);
        if let Ok((mut body, _)) = bodies.get_mut(t.who) {
            body.at = t.at;
        }
    }
    for r in release.read() {
        heard.release.push(*r);
        if let Ok(mut owner) = owners.get_mut(r.entity) {
            owner.0 = r.to;
        }
    }
}

/// The host's game, with friend 1 sending.
fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, PuppetsPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(DT)))
        .insert_resource(Side::Host)
        .init_resource::<Heard>()
        .configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::React).chain())
        .add_systems(Update, core.after(Phase::Think).before(Phase::Move));
    app.update();
    app
}

fn id(count: u32) -> NetId {
    NetId { maker: 1, count }
}
fn place(at: Vec3, when: f64) -> Place {
    Place { at, yaw: 0.0, velocity: Vec3::ZERO, when }
}
fn shown() -> ShownPerson {
    ShownPerson {
        role: Role::Civilian,
        seed: 7,
        act: Act::Move,
        pastime: None,
        seat: None,
        holds: String::new(),
        dead: false,
        player: None,
        wears: None,
        diver: None,
        lead: None,
    }
}
fn car() -> ShownVehicle {
    ShownVehicle {
        model: "mote_hatch".into(),
        paint: 0x123456,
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
fn person_mirror(app: &mut App, n: u32, at: Vec3, person: ShownPerson) -> Entity {
    app.world_mut().spawn((id(n), Kept(1), place(at, 1.0), person)).id()
}
fn car_mirror(app: &mut App, n: u32, at: Vec3) -> Entity {
    app.world_mut().spawn((id(n), Kept(1), place(at, 1.0), car())).id()
}
fn run(app: &mut App, seconds: f64) {
    for _ in 0..(seconds / DT).round() as usize {
        app.update();
    }
}
fn puppet(app: &App, n: u32) -> Entity {
    app.world().resource::<Known>().entity(id(n)).expect("no puppet")
}
fn get<T: Component + Clone>(app: &App, e: Entity) -> T {
    app.world().get::<T>(e).unwrap_or_else(|| panic!("{e} has no {}", std::any::type_name::<T>())).clone()
}
fn has<T: Component>(app: &App, e: Entity) -> bool {
    app.world().get::<T>(e).is_some()
}
fn change<T: Component<Mutability = bevy::ecs::component::Mutable>>(app: &mut App, e: Entity, f: impl FnOnce(&mut T)) {
    f(&mut app.world_mut().get_mut::<T>(e).unwrap());
}
fn heard(app: &App) -> &Heard {
    app.world().resource::<Heard>()
}
/// Looking along +z from the origin: what is behind is out of view.
fn looking(app: &mut App) {
    app.insert_resource(View { eye: Vec3::new(0.0, 1.7, 0.0), forward: Vec3::Z });
}

#[test]
fn a_mirror_gets_a_puppet_that_looks_and_does_as_it_says_and_goes_with_it() {
    let mut app = app();
    let person = ShownPerson { role: Role::Officer, act: Act::Aim(0.2), pastime: Some(Pastime::Jog), holds: "pistol".into(), ..shown() };
    let p = person_mirror(&mut app, 1, Vec3::new(1.0, 0.0, 2.0), person);
    let c = car_mirror(&mut app, 2, Vec3::new(9.0, 0.0, 2.0));
    run(&mut app, 0.1);
    let (who, what) = (puppet(&app, 1), puppet(&app, 2));
    assert_eq!((get::<Owner>(&app, who).0, get::<Owner>(&app, what).0), (NET, NET));
    assert_eq!((get::<Motion>(&app, who), get::<Motion>(&app, what)), (Motion::Guided, Motion::Guided));
    assert_eq!((get::<Person>(&app, who).role, get::<Person>(&app, who).seed), (Role::Officer, 7));
    assert_eq!((get::<Act>(&app, who), get::<Pastime>(&app, who), get::<Wields>(&app, who).0), (Act::Aim(0.2), Pastime::Jog, "pistol"));
    assert_eq!(get::<Vehicle>(&app, what).paint, 0x123456);

    change::<ShownPerson>(&mut app, p, |s| (s.dead, s.pastime, s.holds) = (true, None, String::new()));
    change::<ShownVehicle>(&mut app, c, |s| {
        (s.paint, s.shape, s.on_fire, s.lights) = (5, 0.3, true, true);
        (s.siren, s.horn, s.blinker, s.off_road) = (true, true, 2, Some(OffRoad::Horse));
    });
    run(&mut app, 0.1);
    assert!(has::<Dead>(&app, who) && get::<Health>(&app, who).now == 0.0 && get::<Act>(&app, who) == Act::Limp);
    assert!(!has::<Pastime>(&app, who) && get::<Wields>(&app, who).0.is_empty());
    let v = get::<Vehicle>(&app, what);
    assert_eq!((v.paint, v.shape, v.on_fire, v.lights, v.siren, v.horn, v.blinker), (5, 0.3, true, true, true, true, 2));
    assert_eq!(get::<OffRoad>(&app, what), OffRoad::Horse);

    // Harm done here is not kept, and a friend who gets up again is up.
    change::<ShownPerson>(&mut app, p, |s| s.dead = false);
    change::<Health>(&mut app, who, |h| h.now = 10.0);
    run(&mut app, 0.1);
    assert!(!has::<Dead>(&app, who) && get::<Health>(&app, who).now == 100.0);

    app.world_mut().despawn(p);
    app.world_mut().despawn(c);
    run(&mut app, 0.8);
    assert!(app.world().get_entity(who).is_ok() && app.world().get_entity(what).is_ok(), "they may be changing hands");
    run(&mut app, 0.4);
    assert!(app.world().get_entity(who).is_err() && app.world().get_entity(what).is_err());
    assert_eq!(app.world().resource::<Known>().entity(id(1)), None);
}

#[test]
fn one_handed_to_us_stays_ours_while_the_old_mirror_is_still_here() {
    let mut app = app();
    let mirror = person_mirror(&mut app, 1, Vec3::new(3.0, 0.0, 0.0), shown());
    run(&mut app, 0.5);
    let walker = puppet(&app, 1);
    // As a hand-over does, and the crowd takes them in the same frame.
    let mut taken = app.world_mut().entity_mut(walker);
    taken.insert(Owner("people"));
    let_be(&mut taken);
    run(&mut app, 0.5);
    assert_eq!(get::<Owner>(&app, walker).0, "people");
    app.world_mut().despawn(mirror);
    run(&mut app, 2.0);
    assert!(app.world().get_entity(walker).is_ok());
}

#[test]
fn only_what_another_keeps_is_shown_and_alone_nothing_is() {
    let mut app = app();
    let ours = app.world_mut().spawn((id(1), Kept(0), place(Vec3::ZERO, 1.0), shown(), SeenBy(2))).id();
    app.world_mut().spawn((id(2), Kept(0), place(Vec3::ZERO, 1.0), shown()));
    run(&mut app, 0.1);
    assert_eq!(heard(&app).made, 0);
    app.world_mut().despawn(ours);
    person_mirror(&mut app, 3, Vec3::ZERO, shown());
    app.insert_resource(Side::Alone);
    run(&mut app, 0.1);
    assert_eq!(heard(&app).made, 0);
    app.insert_resource(Side::Guest(2));
    run(&mut app, 0.1);
    assert_eq!(heard(&app).made, 2, "friend 1's, and the host's own");
    // The session ends: every puppet goes.
    let who = puppet(&app, 3);
    app.insert_resource(Side::Alone);
    run(&mut app, 0.1);
    assert!(app.world().get_entity(who).is_err());
}

#[test]
fn a_thing_that_becomes_ours_stays_and_one_that_becomes_theirs_is_not_made_twice() {
    let mut app = app();
    let mirror = car_mirror(&mut app, 1, Vec3::ZERO);
    run(&mut app, 0.1);
    let car = puppet(&app, 1);
    // Ours now: our own mirror of it, and theirs is gone.
    app.world_mut().despawn(mirror);
    let own = app.world_mut().spawn((id(1), Kept(0), place(Vec3::ZERO, 2.0), self::car(), SeenBy(2))).id();
    run(&mut app, 0.1);
    assert!(app.world().get_entity(car).is_ok() && !has::<Puppet>(&app, car));
    assert_eq!((get::<Owner>(&app, car).0, get::<Motion>(&app, car)), ("core", Motion::Free));
    // And given away again, as the mirrors do it: the same entity follows.
    app.world_mut().despawn(own);
    change::<Owner>(&mut app, car, |o| o.0 = NET);
    car_mirror(&mut app, 1, Vec3::ZERO);
    run(&mut app, 0.1);
    assert_eq!((puppet(&app, 1), heard(&app).made, get::<Owner>(&app, car).0), (car, 1, NET));
    assert!(has::<Puppet>(&app, car));
}

#[test]
fn what_is_not_net_is_ours_and_is_neither_moved_nor_removed() {
    let mut app = app();
    let c = car_mirror(&mut app, 1, Vec3::ZERO);
    let p = person_mirror(&mut app, 2, Vec3::new(5.0, 0.0, 0.0), shown());
    run(&mut app, 0.2);
    let (car, who) = (puppet(&app, 1), puppet(&app, 2));
    for e in [car, who] {
        change::<Owner>(&mut app, e, |o| o.0 = "core");
        change::<Motion>(&mut app, e, |m| *m = Motion::Free);
        change::<Body>(&mut app, e, |b| b.at.z = 3.0);
    }
    // Their mirrors linger, and still say something.
    change::<ShownPerson>(&mut app, p, |s| s.act = Act::Limp);
    run(&mut app, 0.5);
    assert_eq!((get::<Act>(&app, who), get::<Body>(&app, who).at.z, get::<Body>(&app, car).at.z), (Act::Move, 3.0, 3.0));
    app.world_mut().despawn(c);
    app.world_mut().despawn(p);
    run(&mut app, 2.0);
    for e in [car, who] {
        assert!(app.world().get_entity(e).is_ok() && !has::<Puppet>(&app, e));
        assert_eq!(get::<Owner>(&app, e).0, "core");
    }
}

#[test]
fn a_new_keeper_with_another_clock_is_followed() {
    let mut app = app();
    let old = app.world_mut().spawn((id(1), Kept(1), place(Vec3::ZERO, 900.0), car())).id();
    run(&mut app, 0.5);
    let car_is = puppet(&app, 1);
    let new = app.world_mut().spawn((id(1), Kept(2), place(Vec3::X * 2.0, 3.0), car())).id();
    run(&mut app, 0.3);
    app.world_mut().despawn(old);
    run(&mut app, 1.5);
    assert_eq!((puppet(&app, 1), heard(&app).made), (car_is, 1));
    assert!((get::<Body>(&app, car_is).at.x - 2.0).abs() < 1e-3);
    change::<Place>(&mut app, new, |p| (p.at.x, p.when) = (3.0, 4.6));
    run(&mut app, 2.0);
    assert!((get::<Body>(&app, car_is).at.x - 3.0).abs() < 1e-3);
}

#[test]
fn a_car_with_the_own_player_in_it_is_not_taken_from_under_them() {
    let mut app = app();
    let mirror = car_mirror(&mut app, 1, Vec3::ZERO);
    run(&mut app, 0.1);
    let car = puppet(&app, 1);
    let me = app.world_mut().spawn(Player).id();
    change::<Vehicle>(&mut app, car, |v| v.seats[1] = Some(me));
    app.world_mut().despawn(mirror);
    run(&mut app, 0.1);
    assert!(app.world().get_entity(car).is_ok() && !has::<Puppet>(&app, car));
}

#[test]
fn a_friend_has_a_name_is_nobodys_player_and_stays_ours() {
    let mut app = app();
    app.insert_resource(Friends(vec![Friend { number: 1, name: "Ada".into(), ping: 20, at: Vec3::ZERO, yaw: 0.0, group: 1, look: 0.0 }]));
    person_mirror(&mut app, 1, Vec3::ZERO, ShownPerson { role: Role::Player, player: Some(1), ..shown() });
    run(&mut app, 0.1);
    let who = puppet(&app, 1);
    assert_eq!(get::<FriendName>(&app, who), FriendName { player: 1, name: "Ada".into() });
    assert!(!has::<Player>(&app, who) && get::<Person>(&app, who).role == Role::Player);
    // A crowd that is handed them does not keep them.
    app.world_mut().write_message(Release { entity: who, to: "people" });
    run(&mut app, 0.1);
    assert_eq!(get::<Owner>(&app, who).0, NET);
    // Removed all the same: made again.
    app.world_mut().despawn(who);
    run(&mut app, 0.1);
    assert_ne!(puppet(&app, 1), who);
    assert_eq!(heard(&app).made, 2);
}

#[test]
fn a_changed_seat_is_asked_for_in_the_usual_way_and_left_again() {
    let mut app = app();
    app.world_mut().resource_mut::<Heard>().seats = true;
    car_mirror(&mut app, 2, Vec3::ZERO);
    let p = person_mirror(&mut app, 1, Vec3::new(2.0, 0.0, 0.0), shown());
    run(&mut app, 0.5);
    assert!(heard(&app).get_in.is_empty());
    let (who, car) = (puppet(&app, 1), puppet(&app, 2));
    change::<ShownPerson>(&mut app, p, |s| (s.seat, s.act) = (Some((id(2), 1)), Act::Sit));
    run(&mut app, 0.2);
    let asked = heard(&app).get_in[0];
    assert_eq!((asked.who, asked.car, asked.seat, asked.force), (who, car, 1, false));
    assert_eq!((get::<Seated>(&app, who).seat, heard(&app).get_in.len()), (1, 1));
    change::<ShownPerson>(&mut app, p, |s| (s.seat, s.act) = (None, Act::GetOut));
    run(&mut app, 0.2);
    assert!(!has::<Seated>(&app, who) && !heard(&app).get_out[0].dive);
    change::<ShownPerson>(&mut app, p, |s| s.act = Act::Move);
    run(&mut app, 4.0);
    assert_eq!((get::<Motion>(&app, who), heard(&app).teleport.len()), (Motion::Guided, 0));
}

#[test]
fn far_from_the_door_they_walk_there_first() {
    let mut app = app();
    car_mirror(&mut app, 2, Vec3::ZERO);
    let p = person_mirror(&mut app, 1, Vec3::new(20.0, 0.0, 0.0), shown());
    run(&mut app, 0.5);
    let who = puppet(&app, 1);
    change::<ShownPerson>(&mut app, p, |s| s.seat = Some((id(2), 0)));
    run(&mut app, 0.2);
    let walk = get::<Walk>(&app, who);
    assert!(walk.speed > 2.0 && walk.way.x < -0.9 && get::<Motion>(&app, who) == Motion::Free, "{walk:?}");
    assert!(heard(&app).get_in.is_empty());
    // Core has walked them near.
    change::<Body>(&mut app, who, |b| b.at = Vec3::new(3.0, 0.0, 0.0));
    run(&mut app, 0.1);
    assert_eq!(heard(&app).get_in.len(), 1);
    assert_eq!(get::<Walk>(&app, who).speed, 0.0);
}

#[test]
fn a_seat_not_reached_in_three_seconds_is_taken_at_once_only_out_of_view() {
    for (z, seen) in [(20.0, true), (-40.0, false)] {
        let mut app = app();
        looking(&mut app);
        car_mirror(&mut app, 2, Vec3::new(0.0, 0.0, z));
        let p = person_mirror(&mut app, 1, Vec3::new(2.0, 0.0, z), shown());
        run(&mut app, 0.5);
        change::<ShownPerson>(&mut app, p, |s| s.seat = Some((id(2), 0)));
        run(&mut app, 2.8);
        assert!(heard(&app).teleport.is_empty(), "too early");
        run(&mut app, 0.6);
        assert_eq!(heard(&app).teleport.is_empty(), seen, "z {z}");
        assert!(heard(&app).get_in.len() >= 5, "asked again and again");
    }
}

#[test]
fn whoever_sits_in_a_car_that_is_not_here_yet_waits_unseen() {
    let mut app = app();
    app.world_mut().resource_mut::<Heard>().seats = true;
    let at = Vec3::new(30.0, 0.0, 4.0);
    person_mirror(&mut app, 1, at, ShownPerson { seat: Some((id(2), 0)), act: Act::Sit, ..shown() });
    run(&mut app, 0.5);
    assert_eq!(heard(&app).made, 0);
    car_mirror(&mut app, 2, at);
    run(&mut app, 0.2);
    let who = puppet(&app, 1);
    assert!(get::<Body>(&app, who).at.distance(at) < 0.1 && has::<Seated>(&app, who));

    // One who was on foot, and sits down in a car we have not got, is hidden until it comes.
    let p = person_mirror(&mut app, 3, Vec3::ZERO, shown());
    run(&mut app, 0.2);
    let walker = puppet(&app, 3);
    change::<ShownPerson>(&mut app, p, |s| s.seat = Some((id(4), 0)));
    run(&mut app, 0.2);
    assert_eq!(get::<Visibility>(&app, walker), Visibility::Hidden);
    car_mirror(&mut app, 4, Vec3::new(1.5, 0.0, 0.0));
    run(&mut app, 0.2);
    assert_eq!(get::<Visibility>(&app, walker), Visibility::Inherited);
    assert!(has::<Seated>(&app, walker));
}

#[test]
fn one_who_was_made_with_their_car_is_not_seen_on_foot_while_it_rolls_on() {
    let mut app = app();
    let car = car_mirror(&mut app, 2, Vec3::ZERO);
    person_mirror(&mut app, 1, Vec3::ZERO, ShownPerson { seat: Some((id(2), 0)), act: Act::Sit, ..shown() });
    run(&mut app, 0.1);
    let who = puppet(&app, 1);
    // Core has not sat them yet, and the car is away.
    change::<Place>(&mut app, car, |p| *p = place(Vec3::new(0.0, 0.0, 12.0), p.when + 0.5));
    run(&mut app, 0.7);
    assert_eq!(get::<Visibility>(&app, who), Visibility::Hidden);
    assert!(get::<Walk>(&app, who).speed == 0.0, "nor do they run after it");
    app.world_mut().resource_mut::<Heard>().seats = true;
    run(&mut app, 0.7);
    assert!(has::<Seated>(&app, who));
    assert_eq!(get::<Visibility>(&app, who), Visibility::Inherited);
}

#[test]
fn what_is_pushed_here_slides_back_and_who_is_knocked_down_here_is_left_to_get_up() {
    let mut app = app();
    car_mirror(&mut app, 1, Vec3::ZERO);
    let p = person_mirror(&mut app, 2, Vec3::new(5.0, 0.0, 0.0), shown());
    run(&mut app, 0.5);
    let (car, who) = (puppet(&app, 1), puppet(&app, 2));
    // A crash here: core frees the car and shoves it.
    change::<Motion>(&mut app, car, |m| *m = Motion::Free);
    change::<Body>(&mut app, car, |b| b.at.x += 1.0);
    app.update();
    let first = get::<Body>(&app, car).at.x;
    assert!(first > 0.8 && first < 1.0 && get::<Motion>(&app, car) == Motion::Guided, "{first}");
    run(&mut app, 0.25);
    assert!(get::<Body>(&app, car).at.x.abs() < 1e-3);

    // Core lays somebody down who was struck: the keeper has not said so.
    change::<Act>(&mut app, who, |a| *a = Act::Limp);
    change::<Body>(&mut app, who, |b| b.at.x = 7.0);
    run(&mut app, 0.3);
    assert_eq!((get::<Motion>(&app, who), get::<Act>(&app, who), get::<Body>(&app, who).at.x), (Motion::Free, Act::Limp, 7.0));
    change::<Act>(&mut app, who, |a| *a = Act::Move);
    run(&mut app, 0.4);
    assert_eq!(get::<Motion>(&app, who), Motion::Guided);
    assert!((get::<Body>(&app, who).at.x - 5.0).abs() < 1e-3);
    // The keeper lays them down: they lie where the keeper has them.
    change::<ShownPerson>(&mut app, p, |s| s.act = Act::Limp);
    run(&mut app, 0.1);
    assert_eq!((get::<Motion>(&app, who), get::<Act>(&app, who)), (Motion::Guided, Act::Limp));
}

#[test]
fn a_car_somebody_here_goes_for_is_left_to_them() {
    let mut app = app();
    car_mirror(&mut app, 1, Vec3::ZERO);
    run(&mut app, 0.2);
    let car = puppet(&app, 1);
    let me = app.world_mut().spawn(Player).id();
    // Core's way of taking the wheel from whoever had it.
    change::<Owner>(&mut app, car, |o| o.0 = "core");
    change::<Motion>(&mut app, car, |m| *m = Motion::Free);
    change::<Vehicle>(&mut app, car, |v| v.seats[0] = Some(me));
    change::<Body>(&mut app, car, |b| b.at.x = 4.0);
    run(&mut app, 10.0);
    assert_eq!((get::<Motion>(&app, car), get::<Owner>(&app, car).0, get::<Body>(&app, car).at.x), (Motion::Free, "core", 4.0));
    // Left, and never taken over: after a while it is its keeper's again.
    change::<Vehicle>(&mut app, car, |v| v.seats[0] = None);
    run(&mut app, 0.5);
    assert_eq!(get::<Motion>(&app, car), Motion::Guided);
}

// ---- even motion ----------------------------------------------------------------------------------------------------------

/// Straight along +z, a quarter circle to the left (towards +x), and straight again.
#[derive(Clone, Copy)]
struct Road {
    straight: f32,
    radius: f32,
}
impl Road {
    /// The place and heading after `s` metres.
    fn at(self, s: f32) -> (Vec3, f32) {
        let arc = self.radius * FRAC_PI_2;
        if s <= self.straight {
            (Vec3::new(0.0, 0.0, s), 0.0)
        } else if s <= self.straight + arc {
            let a = (s - self.straight) / self.radius;
            (Vec3::new(self.radius * (1.0 - a.cos()), 0.0, self.straight + self.radius * a.sin()), a)
        } else {
            let on = s - self.straight - arc;
            (Vec3::new(self.radius + on, 0.0, self.straight + self.radius), FRAC_PI_2)
        }
    }
    /// The nearest point from `from` metres on: how far along, and how far off.
    fn nearest(self, p: Vec3, from: f32) -> (f32, f32) {
        (0..6000).map(|n| from - 10.0 + n as f32 * 0.005).map(|s| (s, self.at(s).0.distance(p))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap()
    }
}

struct Report {
    sideways: f32,
    step: f32,
    /// The largest step backwards along the road.
    back: f32,
    behind: f32,
}

/// 20 places a second, each 30 ms and up to `jitter` more on the way, `loss` in a hundred lost. The keeper's clock is another one.
fn drive(road: Road, speed: f32, seconds: f64, jitter: f32, loss: f32, person: bool) -> Report {
    let mut app = app();
    let mut dice = Dice(5);
    let mut sent: Vec<(f64, Place)> = Vec::new();
    for n in 0..(seconds * 20.0) as u32 {
        let when = f64::from(n) * 0.05;
        let (at, yaw) = road.at(speed * when as f32);
        let velocity = Vec3::new(yaw.sin(), 0.0, yaw.cos()) * speed;
        let late = f64::from(0.03 + dice.between(0.0, jitter));
        if dice.unit() * 100.0 >= loss {
            sent.push((500.0 + when + late, Place { at, yaw, velocity, when }));
        }
    }
    sent.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut mirror = None;
    let mut due = sent.into_iter().peekable();
    let mut report = Report { sideways: 0.0, step: 0.0, back: 0.0, behind: 0.0 };
    let (mut last, mut along) = (None, 0.0);
    // Our clock starts at 0 and the first place was sent at 500 of ours: run the gap away.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(0.2)));
    while app.world().resource::<Time<Real>>().elapsed_secs_f64() < 499.9 {
        app.update();
    }
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(DT)));
    let mut measured = 0;
    while app.world().resource::<Time<Real>>().elapsed_secs_f64() < 500.0 + seconds {
        let now = app.world().resource::<Time<Real>>().elapsed_secs_f64() + DT;
        let mut newest: Option<Place> = None;
        while let Some((_, p)) = due.next_if(|s| s.0 <= now) {
            if newest.is_none_or(|n| p.when > n.when) {
                newest = Some(p);
            }
        }
        if let Some(p) = newest {
            match mirror {
                None if person => mirror = Some(app.world_mut().spawn((id(1), Kept(1), p, shown())).id()),
                None => mirror = Some(app.world_mut().spawn((id(1), Kept(1), p, car())).id()),
                // As the wire: only what is newer is written over it.
                Some(m) if p.when > get::<Place>(&app, m).when => change::<Place>(&mut app, m, |old| *old = p),
                Some(_) => {}
            }
        }
        app.update();
        let Some(who) = app.world().resource::<Known>().entity(id(1)) else { continue };
        let Some(body) = app.world().get::<Body>(who) else { continue };
        let (s, off) = road.nearest(body.at, along);
        measured += 1;
        // The first second is for the two clocks to get to know each other.
        if measured > 60 {
            report.sideways = report.sideways.max(off);
            report.step = report.step.max(body.at.distance(last.unwrap()));
            report.back = report.back.max(along - s);
            report.behind = report.behind.max(speed * (now - 500.0) as f32 - s);
        }
        (last, along) = (Some(body.at), s);
    }
    report
}

#[test]
fn a_fast_car_round_a_bend_moves_evenly_through_jitter_and_loss() {
    let r = drive(Road { straight: 90.0, radius: 60.0 }, 30.0, 8.0, 0.08, 5.0, false);
    println!(
        "car 30 m/s: sideways {:.3} m, largest step {:.3} m (even 0.500), backwards {:.4} m, behind {:.1} m",
        r.sideways, r.step, r.back, r.behind
    );
    assert!(r.sideways < 0.3 && r.step < 0.75 && r.back < 0.006);
}

#[test]
fn a_walking_person_moves_evenly_through_jitter_and_loss() {
    let r = drive(Road { straight: 8.0, radius: 5.0 }, 1.5, 14.0, 0.08, 5.0, true);
    println!(
        "walker 1.5 m/s: sideways {:.3} m, largest step {:.4} m (even 0.0250), backwards {:.4} m, behind {:.2} m",
        r.sideways, r.step, r.back, r.behind
    );
    assert!(r.sideways < 0.05 && r.step < 0.04 && r.back < 0.006);
}

#[test]
fn a_late_place_is_slid_to_and_only_a_far_one_or_an_unseen_one_jumps() {
    // Metres off when the word comes, whether anybody looks that way, and whether it jumps.
    for (off, z, jumps) in [(3.0f32, 20.0f32, false), (20.0, 20.0, true), (3.0, -40.0, true)] {
        let mut app = app();
        looking(&mut app);
        let m = car_mirror(&mut app, 1, Vec3::new(0.0, 0.0, z));
        run(&mut app, 1.0);
        let car = puppet(&app, 1);
        // Nothing for a second, then it turns out to have been off to the side all along.
        change::<Place>(&mut app, m, |p| (p.at.x, p.when) = (off, 1.01));
        let mut steps = Vec::new();
        for _ in 0..30 {
            let was = get::<Body>(&app, car).at;
            app.update();
            steps.push(get::<Body>(&app, car).at.distance(was));
        }
        let largest = steps.iter().copied().fold(0.0, f32::max);
        assert!((get::<Body>(&app, car).at.x - off).abs() < 1e-3, "{off} {z}");
        assert_eq!(largest > off * 0.9, jumps, "{off} {z}: {steps:?}");
    }
}

// ---- with the deeds -------------------------------------------------------------------------------------------------------

/// A car of friend 1's doing `speed`, with the own player near, and at its wheel a figure of that role or nobody.
fn car_of_a_friend(speed: Vec3, driver: Option<Role>) -> (App, Entity, [Option<Entity>; 2], Entity) {
    let mut app = app();
    app.world_mut().resource_mut::<Heard>().seats = true;
    let half = Vec3::new(0.35, 0.9, 0.35);
    let me = app.world_mut().spawn((Player, Body { at: Vec3::X * 20.0, half, ..Body::default() })).id();
    let moving = Place { velocity: speed, ..place(Vec3::ZERO, 1.0) };
    let mirror = app.world_mut().spawn((id(2), Kept(1), moving, car())).id();
    let driver = driver.map(|role| {
        let player = (role == Role::Player).then_some(1);
        let person = ShownPerson { role, player, seat: Some((id(2), 0)), act: Act::Sit, ..shown() };
        app.world_mut().spawn((id(0), Kept(1), place(Vec3::ZERO, 1.0), person)).id()
    });
    run(&mut app, 0.5);
    let car = puppet(&app, 2);
    (app, car, [Some(mirror), driver], me)
}

#[test]
fn a_car_left_by_a_lost_friend_rolls_on_only_when_the_traffic_takes_its_driver() {
    let speed = Vec3::Z * 9.0;
    let cases = [(None, "core", Vec3::ZERO), (Some(Role::Player), "core", Vec3::ZERO), (Some(Role::Civilian), "traffic", speed)];
    for (driver, heir, kept) in cases {
        let (mut app, car, mirrors, _) = car_of_a_friend(speed, driver);
        assert_eq!(get::<Vehicle>(&app, car).seats[0].is_some(), driver.is_some(), "{driver:?}");
        for mirror in mirrors.into_iter().flatten() {
            app.world_mut().despawn(mirror);
        }
        run(&mut app, 4.0);
        assert_eq!((get::<Owner>(&app, car).0, get::<Motion>(&app, car)), (heir, Motion::Free), "{driver:?}");
        assert_eq!(get::<Body>(&app, car).velocity, kept, "{driver:?}");
        let to: Vec<&str> = heard(&app).release.iter().filter(|r| r.entity == car).map(|r| r.to).collect();
        assert_eq!(to, [heir], "{driver:?}");
    }
}

#[test]
fn a_car_taken_over_with_the_own_player_at_its_wheel_keeps_a_speed_a_vehicle_can_have() {
    for (sent, kept) in [(Vec3::Z * 9.0, Vec3::Z * 9.0), (Vec3::Z * 5000.0, Vec3::Z * 100.0), (Vec3::Z * f32::NAN, Vec3::ZERO)] {
        let (mut app, car, [mirror, _], me) = car_of_a_friend(sent, None);
        app.world_mut().get_mut::<Vehicle>(car).unwrap().seats[0] = Some(me);
        app.world_mut().despawn(mirror.unwrap());
        run(&mut app, 0.2);
        assert_eq!(get::<Body>(&app, car).velocity, kept, "sent {sent}");
        assert_eq!(get::<Motion>(&app, car), Motion::Free);
    }
}

/// The host with its own car, and the people of friends 1 and 2 beside it.
fn two_at_my_car() -> (App, Entity, [Entity; 2]) {
    let mut app = app();
    app.add_plugins((crate::mirrors::MirrorsPlugin, crate::deeds::DeedsPlugin));
    app.configure_sets(Update, (Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain());
    app.init_resource::<Weather>().init_resource::<Wallet>().init_resource::<Goal>();
    app.init_resource::<Blips>().init_resource::<Wanted>();
    {
        let mut heard = app.world_mut().resource_mut::<Heard>();
        (heard.seats, heard.slow) = (true, 90);
    }
    let mine = NetId { maker: 0, count: 1 };
    let vehicle = Vehicle { shape: 1.0, ..default() };
    let body = Body { half: Vec3::new(0.9, 0.7, 2.2), ..default() };
    let car = app.world_mut().spawn((vehicle, body, Owner("core"))).id();
    // The mirrors number what is kept here.
    app.world_mut().resource_mut::<Friends>().0 = [1, 2].map(|number| Friend { number, ..friend_at_origin() }).to_vec();
    let mirrors = [1u8, 2].map(|n| {
        let at = Vec3::new(if n == 1 { -2.0 } else { 2.0 }, 0.0, 0.0);
        let person = ShownPerson { role: Role::Player, player: Some(n), ..shown() };
        app.world_mut().spawn((NetId { maker: n, count: 0 }, Kept(n), place(at, 1.0), person)).id()
    });
    run(&mut app, 0.2);
    assert_eq!(app.world().get::<Numbered>(car).map(|n| n.0), Some(mine));
    (app, car, mirrors)
}
fn friend_at_origin() -> Friend {
    Friend { number: 0, name: String::new(), ping: 0, at: Vec3::ZERO, yaw: 0.0, group: 0, look: 0.0 }
}
fn friend(app: &App, n: u8) -> Entity {
    app.world().resource::<Known>().entity(NetId { maker: n, count: 0 }).expect("no puppet")
}
fn says(app: &mut App, from: u8, what: Word) {
    app.world_mut().write_message(HeardWord { from, what });
}
fn seats(app: &App, car: Entity) -> [Option<Entity>; 4] {
    get::<Vehicle>(app, car).seats
}

#[test]
fn two_players_get_into_one_car_and_each_sits_down_once_and_stays() {
    let (mut app, car, mirrors) = two_at_my_car();
    let (one, two) = (friend(&app, 1), friend(&app, 2));
    assert_eq!((get::<Numbered>(&app, one).0, get::<Numbered>(&app, two).0.maker), (NetId { maker: 1, count: 0 }, 2));
    let id = NetId { maker: 0, count: 1 };
    says(&mut app, 1, Word::GetIn { car: id, seat: 1, force: false });
    says(&mut app, 2, Word::GetIn { car: id, seat: 2, force: false });
    // Core is walking them in, and their keepers say nothing of it yet: they are left to core.
    run(&mut app, 0.5);
    for who in [one, two] {
        assert_eq!((get::<Motion>(&app, who), get::<Act>(&app, who)), (Motion::Free, Act::GetIn));
    }
    run(&mut app, 3.0);
    assert_eq!(seats(&app, car), [None, Some(one), Some(two), None], "not put out while the keeper is late to say so");
    // Now they say it.
    for (m, seat) in mirrors.into_iter().zip([1, 2]) {
        change::<ShownPerson>(&mut app, m, |s| (s.seat, s.act) = (Some((id, seat)), Act::Sit));
    }
    run(&mut app, 10.0);
    assert_eq!(seats(&app, car), [None, Some(one), Some(two), None]);
    assert_eq!((heard(&app).sat, heard(&app).get_out.len()), (2, 0), "once each, and nobody moved");

    // One asks to get out before the mirror says they are out: they are not put back.
    says(&mut app, 1, Word::GetOut { car: id, dive: false });
    run(&mut app, 1.0);
    assert_eq!(seats(&app, car), [None, None, Some(two), None]);
    change::<ShownPerson>(&mut app, mirrors[0], |s| (s.seat, s.act) = (None, Act::Move));
    run(&mut app, 3.0);
    assert_eq!((seats(&app, car)[1], heard(&app).sat), (None, 2));

    // The same seat: refused, and even a mirror that claims it moves nobody.
    says(&mut app, 1, Word::GetIn { car: id, seat: 2, force: false });
    change::<ShownPerson>(&mut app, mirrors[0], |s| (s.seat, s.act) = (Some((id, 2)), Act::Sit));
    run(&mut app, 3.0);
    assert_eq!(seats(&app, car), [None, None, Some(two), None]);
    assert!(!has::<Seated>(&app, one) && get::<Seated>(&app, two).seat == 2);
    assert_eq!(heard(&app).sat, 2);
}

#[test]
fn a_seat_asked_for_that_the_keeper_never_says_is_left_after_a_while() {
    let (mut app, car, _) = two_at_my_car();
    let one = friend(&app, 1);
    says(&mut app, 1, Word::GetIn { car: NetId { maker: 0, count: 1 }, seat: 1, force: false });
    run(&mut app, 6.0);
    assert_eq!(seats(&app, car)[1], Some(one));
    run(&mut app, 4.0);
    assert_eq!(seats(&app, car)[1], None);
}

#[test]
fn a_friend_is_dressed_as_they_dressed_themselves() {
    use oc_figures::looks::{Kind, Looks};
    let mut app = app();
    let mut looks = Looks::new(Kind::Player, 0);
    looks.cloth = 0x2233aa;
    let person = ShownPerson { role: Role::Player, player: Some(1), wears: Some(Box::new(looks)), ..shown() };
    let mirror = person_mirror(&mut app, 1, Vec3::ZERO, person);
    run(&mut app, 0.1);
    let who = puppet(&app, 1);
    assert_eq!(get::<Wears>(&app, who).0, looks);
    looks.cloth = 0xaa3322;
    change::<ShownPerson>(&mut app, mirror, |p| p.wears = Some(Box::new(looks)));
    run(&mut app, 0.1);
    assert_eq!(get::<Wears>(&app, who).0, looks);
}

#[test]
fn a_puppet_car_is_told_of_the_dents_and_of_new_ones() {
    let mut app = app();
    let c = car_mirror(&mut app, 2, Vec3::new(9.0, 0.0, 2.0));
    let marks = crate::protocol::Marks { glass: [true, false, false, false], held: 1, ..default() };
    change::<ShownVehicle>(&mut app, c, |s| s.marks = Some(Box::new(marks.clone())));
    run(&mut app, 0.1);
    let what = puppet(&app, 2);
    assert_eq!(get::<crate::mirrors::Marked>(&app, what).0, marks);
    change::<ShownVehicle>(&mut app, c, |s| s.marks.as_mut().unwrap().held = 0);
    run(&mut app, 0.1);
    assert_eq!(get::<crate::mirrors::Marked>(&app, what).0.held, 0);
}

#[test]
fn what_a_friend_who_is_gone_kept_near_us_is_ours_and_the_friend_is_not() {
    for playing in [true, false] {
        let mut app = app();
        app.insert_resource(Friends(vec![Friend {
            number: 1,
            name: "Ada".into(),
            ping: 20,
            at: Vec3::ZERO,
            yaw: 0.0,
            group: 1,
            look: 0.0,
        }]));
        app.world_mut().spawn((Player, Body::default()));
        let walker = person_mirror(&mut app, 1, Vec3::new(20.0, 0.0, 0.0), shown());
        let ada = person_mirror(&mut app, 2, Vec3::ZERO, ShownPerson { role: Role::Player, player: Some(1), ..shown() });
        let far = car_mirror(&mut app, 3, Vec3::new(900.0, 0.0, 0.0));
        run(&mut app, 0.2);
        let (who, she, car) = (puppet(&app, 1), puppet(&app, 2), puppet(&app, 3));
        // The line is cut: no word, only silence.
        app.insert_resource(Friends::default());
        if !playing {
            app.insert_resource(Side::Alone);
        }
        for m in [walker, ada, far] {
            app.world_mut().despawn(m);
        }
        run(&mut app, 2.0);
        assert!(app.world().get_entity(who).is_ok() && !has::<Puppet>(&app, who), "playing: {playing}");
        assert_eq!((get::<Owner>(&app, who).0, get::<Motion>(&app, who)), ("people", Motion::Free));
        assert!(app.world().get_entity(she).is_err() && app.world().get_entity(car).is_err());
    }
}

#[test]
fn what_was_given_away_and_is_never_heard_of_again_goes() {
    let mut app = app();
    let mirror = car_mirror(&mut app, 1, Vec3::ZERO);
    run(&mut app, 0.1);
    let heard_of = puppet(&app, 1);
    let lost = app.world_mut().spawn((Numbered(id(2)), Owner(NET))).id();
    run(&mut app, 2.0);
    assert!(app.world().get_entity(lost).is_ok(), "the word may still be on its way");
    run(&mut app, 1.5);
    assert!(app.world().get_entity(lost).is_err());
    assert!(app.world().get_entity(heard_of).is_ok() && app.world().get_entity(mirror).is_ok());
}

#[test]
fn whoever_lies_on_a_thing_is_part_of_it_and_no_longer_a_person_of_their_own() {
    let mut app = app();
    person_mirror(&mut app, 1, Vec3::new(1.0, 0.0, 2.0), shown());
    let tie = ShownTie { bond: Bond::Lies, who: Some(id(1)), share: 5, looks: None };
    let thing = ShownThing { kind: ThingKind::Stretcher { covered: false }, tie: Some(tie) };
    let mirror = app.world_mut().spawn((id(2), Kept(1), place(Vec3::new(1.0, 0.0, 2.5), 1.0), thing)).id();
    run(&mut app, 0.1);
    let (who, on) = (puppet(&app, 1), puppet(&app, 2));
    assert_eq!(get::<Owner>(&app, on).0, NET);
    assert!(!has::<Motion>(&app, on), "the game would draw it over what draws a thing");
    let tie = get::<Thing>(&app, on).tie.unwrap();
    assert_eq!((tie.bond, tie.who, tie.share), (Bond::Lies, Some(who), 5), "still on the way onto it");

    // All the way on: the person goes in the same frame as the stretcher says so, and the keeper's mirror of them after.
    change::<ShownThing>(&mut app, mirror, |t| t.tie.as_mut().unwrap().share = ShownTie::WHOLE);
    run(&mut app, DT);
    assert!(app.world().get_entity(who).is_err(), "the patient is still there beside the stretcher");
    assert!(app.world().resource::<Known>().entity(id(1)).is_none());
    run(&mut app, 0.5);
    assert!(app.world().resource::<Known>().entity(id(1)).is_none(), "and is not made again");

    // Off it again.
    change::<ShownThing>(&mut app, mirror, |t| t.tie = None);
    run(&mut app, 0.1);
    puppet(&app, 1);
    assert_eq!(get::<Thing>(&app, on).tie, None);

    app.world_mut().despawn(mirror);
    run(&mut app, 1.5);
    assert!(app.world().get_entity(on).is_err());
}
