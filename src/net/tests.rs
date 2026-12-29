use super::*;
use oc_net::protocol::Friend;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(NetPlugin);
    app.init_resource::<Time<Real>>().init_resource::<Time>();
    app.init_resource::<AtTitle>().init_resource::<Settings>();
    app.add_message::<SaveRequest>().add_message::<NewGame>().add_message::<Notice>();
    app
}

fn friend(number: u8, name: &str, x: f32) -> Friend {
    Friend { number, name: name.into(), ping: 30, at: Vec3::new(x, 0.0, 0.0), yaw: 0.0 }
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
