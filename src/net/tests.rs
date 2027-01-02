use super::*;
use oc_contract::PlayGroup;
use oc_net::protocol::{Friend, NetId};

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(NetPlugin);
    app.init_resource::<Time<Real>>().init_resource::<Time>();
    app.init_resource::<AtTitle>().init_resource::<Settings>();
    app.add_message::<SaveRequest>().add_message::<NewGame>().add_message::<Notice>();
    // No test opens a socket to the network.
    app.world_mut().resource_mut::<NetAsk>().local = true;
    app
}

fn friend(number: u8, name: &str, x: f32) -> Friend {
    Friend { number, name: name.into(), ping: 30, at: Vec3::new(x, 0.0, 0.0), yaw: 0.0, group: number, look: 0.0 }
}

fn player(app: &mut App, x: f32) {
    app.world_mut().spawn((Player, Body { at: Vec3::new(x, 0.0, 0.0), ..default() }));
}

#[test]
fn alone_there_is_no_turf_and_nothing_is_marked() {
    let mut app = app();
    player(&mut app, 0.0);
    let keeper = app.world_mut().spawn((Person { role: oc_contract::Role::Shopkeeper, seed: 1 }, Owner("economy"))).id();
    app.update();
    assert!(app.world().get_resource::<Turf>().is_none() && app.world().get::<Fixture>(keeper).is_none());
}

#[test]
fn a_keeper_made_this_frame_is_marked_before_the_mirrors_look() {
    #[derive(Resource, Default)]
    struct Unmarked(usize);
    let mut app = app();
    app.init_resource::<Unmarked>().insert_resource(Side::Host);
    player(&mut app, 0.0);
    let make = |mut commands: Commands, mut made: Local<bool>| {
        if !std::mem::replace(&mut *made, true) {
            commands.spawn((Person { role: oc_contract::Role::Shopkeeper, seed: 1 }, Owner("economy")));
        }
    };
    let look = |people: Query<(), (With<Person>, Without<Fixture>, Without<Player>)>, mut unmarked: ResMut<Unmarked>| {
        unmarked.0 += people.iter().count();
    };
    app.add_systems(Update, make.in_set(oc_contract::Phase::Show));
    app.add_systems(Update, look.in_set(MirrorsSystems));
    app.update();
    app.update();
    assert_eq!(app.world().resource::<Unmarked>().0, 0);
}

#[test]
fn only_a_script_keeps_its_game_to_this_machine() {
    let mut app = app();
    for local in [false, true] {
        app.world_mut().resource_mut::<NetAsk>().local = local;
        app.update();
        assert_eq!(app.world().resource::<oc_net::wire::WireSettings>().local, local);
    }
    assert!(!NetAsk::default().local);
}

#[test]
fn every_place_belongs_to_exactly_one_of_two_players() {
    let both = [friend(0, "Ann", 0.0), friend(1, "Ben", 100.0)];
    let turf_of = |side: Side, x: f32| {
        let mut app = app();
        player(&mut app, x);
        app.insert_resource(side).insert_resource(Friends(both.to_vec()));
        app.update();
        app.world().resource::<Turf>().clone()
    };
    let (host, guest) = (turf_of(Side::Host, 0.0), turf_of(Side::Guest(1), 100.0));
    for step in -200..400 {
        let at = Vec3::new(step as f32 * 0.73, 0.0, 3.0);
        assert!(host.mine(at) != guest.mine(at), "{at}");
    }
    assert!(host.mine(Vec3::ZERO) && guest.mine(Vec3::new(100.0, 0.0, 0.0)));
}

#[test]
fn in_one_group_one_machine_is_the_master() {
    let together_of = |side: Side, group: u8| {
        let mut app = app();
        player(&mut app, 0.0);
        let both = [friend(0, "Ann", 0.0), Friend { group, look: 1.5, ..friend(1, "Ben", 50.0) }];
        app.insert_resource(side).insert_resource(Friends(both.to_vec()));
        app.update();
        app.world().resource::<PlayGroup>().clone()
    };
    let (host, guest) = (together_of(Side::Host, 0), together_of(Side::Guest(1), 0));
    assert_eq!((host.mates.len(), host.follows, host.looks[0]), (1, false, 1.5));
    assert_eq!((guest.mates.len(), guest.follows), (1, true));
    let apart = together_of(Side::Guest(1), 1);
    assert!(apart.mates.is_empty() && !apart.follows);
}

#[test]
fn the_host_chooses_the_rules_and_a_guest_cannot() {
    let mut app = app();
    app.world_mut().write_message(PartyOrder::SharedPurse(true));
    app.world_mut().write_message(PartyOrder::FriendlyFire(true));
    app.update();
    let rules = *app.world().resource::<Rules>();
    assert!(rules.shared_purse && rules.friendly_fire);
    app.insert_resource(Side::Guest(1));
    app.world_mut().write_message(PartyOrder::FriendlyFire(false));
    app.update();
    assert!(app.world().resource::<Rules>().friendly_fire);
}

#[test]
fn a_guest_goes_to_the_title_when_the_host_closes() {
    let mut app = app();
    app.world_mut().resource_mut::<AtTitle>().0 = true;
    app.insert_resource(Side::Guest(1)).insert_resource(Friends(vec![friend(0, "Ann", 0.0), friend(1, "Ben", 5.0)]));
    app.update();
    let party = app.world().resource::<Party>();
    assert!(party.state == PartyState::Joined && party.players.len() == 2 && party.players[1].me);
    assert!(!app.world().resource::<AtTitle>().0, "joining from the title page starts the city");
    app.world_mut().write_message(Cut { why: String::new() });
    app.insert_resource(Side::Alone).insert_resource(Friends::default());
    app.update();
    let party = app.world().resource::<Party>();
    assert!(app.world().resource::<AtTitle>().0 && party.trouble == CLOSED && party.state == PartyState::Alone);
}

#[test]
fn joining_and_opening_take_the_name_and_address_from_the_settings() {
    let mut app = app();
    {
        let mut settings = app.world_mut().resource_mut::<Settings>();
        (settings.player_name, settings.join_address) = ("Ben".into(), " 10.0.0.2 ".into());
    }
    app.world_mut().write_message(PartyOrder::Join);
    app.update();
    let asked: Vec<Join> = app.world_mut().resource_mut::<Messages<Join>>().drain().collect();
    assert_eq!((asked[0].address.as_str(), asked[0].name.as_str()), ("10.0.0.2", "Ben"));
    assert_eq!(app.world().resource::<Party>().state, PartyState::Looking);
}

#[test]
fn a_guest_who_comes_clears_the_street_it_made_alone_and_follows_the_host_at_once() {
    let mut app = app();
    player(&mut app, 0.0);
    let world = app.world_mut();
    let walker = world.spawn((Person { role: oc_contract::Role::Civilian, seed: 1 }, Owner("people"))).id();
    let officer = world.spawn((Person { role: oc_contract::Role::Officer, seed: 2 }, Owner("police"))).id();
    let driver = world.spawn((Person { role: oc_contract::Role::Civilian, seed: 3 }, Owner("traffic"))).id();
    let car = world.spawn((Vehicle { seats: [Some(driver), None, None, None], ..default() }, Owner("traffic"))).id();
    let me = world.query_filtered::<Entity, With<Player>>().single(world).unwrap();
    let mine = world.spawn((Vehicle { seats: [Some(me), None, None, None], ..default() }, Owner("traffic"))).id();
    app.update();
    assert!([walker, driver, car].iter().all(|&e| app.world().get_entity(e).is_ok()));
    // The host has not heard where the guest is yet, and its list still has the guest on its own.
    app.insert_resource(Side::Guest(1)).insert_resource(Friends(vec![friend(0, "Ann", 500.0), friend(1, "Ben", 0.0)]));
    app.update();
    app.update();
    assert!([walker, driver, car].iter().all(|&e| app.world().get_entity(e).is_err()));
    assert!([officer, mine, me].iter().all(|&e| app.world().get_entity(e).is_ok()));
    assert!(app.world().resource::<PlayGroup>().follows);
    // Behind a dark screen.
    assert_eq!(app.world().resource::<super::Newcomer>().dark(), 1.0);
}

#[test]
fn a_car_core_keeps_round_the_start_does_not_stand_twice_for_a_guest() {
    let mut app = app();
    player(&mut app, 0.0);
    app.insert_resource(Side::Guest(1));
    let car = |owner: &'static str, x: f32, model: &str| {
        (Vehicle { model: model.into(), ..default() }, Owner(owner), Body { at: Vec3::new(x, 0.0, 5.0), ..default() })
    };
    let numbered = || oc_net::seam::Numbered(oc_net::protocol::NetId { maker: 0, count: 7 });
    let world = app.world_mut();
    let mine = world.spawn(car("core", 10.0, "mote_hatch")).id();
    let beside = world.spawn(car("core", 20.0, "mote_hatch")).id();
    let theirs = world.spawn((car(oc_net::mirrors::NET, 10.0, "mote_hatch"), numbered())).id();
    app.update();
    let world = app.world();
    assert!(world.get_entity(mine).is_err());
    assert!([beside, theirs].iter().all(|&e| world.get_entity(e).is_ok()));
}

#[test]
fn a_guest_who_comes_wanted_keeps_its_police_and_is_seen_where_it_lands() {
    let mut app = app();
    player(&mut app, 0.0);
    app.insert_resource(oc_contract::Wanted { stars: 2, ..default() });
    let world = app.world_mut();
    let officer = world.spawn((Person { role: oc_contract::Role::Officer, seed: 2 }, Owner("police"))).id();
    let cruiser = world.spawn((Vehicle { seats: [Some(officer), None, None, None], ..default() }, Owner("police"))).id();
    app.update();
    app.insert_resource(Side::Guest(1)).insert_resource(Friends(vec![friend(0, "Ann", 500.0), friend(1, "Ben", 0.0)]));
    app.update();
    assert!(app.world().get_entity(cruiser).is_ok());
    let seen = |app: &App| !app.world().resource::<Messages<oc_police::wants::Spotted>>().is_empty();
    assert!(!seen(&app));
    for _ in 0..40 {
        app.world_mut().resource_mut::<Time<Real>>().advance_by(std::time::Duration::from_millis(100));
        app.update();
        if seen(&app) {
            return;
        }
    }
    panic!("the police were never told where it is");
}

#[test]
fn what_the_game_laid_out_for_good_is_not_told_of_and_anothers_is_drawn_without_being_takeable() {
    use oc_combat::{pickups::Loot, wants::Pickup};
    use oc_net::{mirrors::Thing, protocol::ThingKind};
    let mut app = App::new();
    let lying = |until| (Pickup { loot: Loot::Cash(40), until }, Transform::default());
    let dropped = app.world_mut().spawn((lying(Some(30.0)), Owner("combat"))).id();
    let laid = app.world_mut().spawn(lying(None)).id();
    let thing = Thing { at: Vec3::X, yaw: 0.0, kind: ThingKind::Loose("pistol".into()), tie: None };
    let other = app.world_mut().spawn((oc_net::puppets::Puppet { id: NetId { maker: 0, count: 1 } }, thing)).id();
    let given = app.world_mut().spawn((lying(Some(30.0)), Owner(oc_net::mirrors::NET))).id();
    app.add_systems(Update, (loose::write, loose::draw, loose::given_away));
    app.update();
    assert!(app.world().get::<Thing>(dropped).is_some_and(|t| t.kind == ThingKind::Loose("notes".into())));
    assert!(app.world().get::<Thing>(laid).is_none(), "every machine lays its own");
    assert!(app.world().get::<Pickup>(other).is_none() && app.world().get::<oc_figures::wants::Loose>(other).is_some());
    assert!(app.world().get::<Pickup>(given).is_none(), "what was given away cannot be walked over here");
}

#[test]
fn a_game_in_progress_is_saved_before_it_joins_a_friend() {
    let saved = |at_title: bool| {
        let mut app = app();
        app.insert_resource(AtTitle(at_title)).insert_resource(Settings { join_address: "127.0.0.1:1".into(), ..default() });
        app.add_message::<PartyOrder>();
        app.world_mut().write_message(PartyOrder::Join);
        app.update();
        !app.world().resource::<Messages<oc_economy::wants::SaveSlot>>().is_empty()
    };
    assert!(saved(false));
    assert!(!saved(true), "at the title page there is nothing of the player's going on");
}
