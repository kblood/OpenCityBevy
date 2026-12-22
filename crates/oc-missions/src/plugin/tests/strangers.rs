//! A stranger in the street: comes, calls once, takes part in their own mission, and never rings.

use super::*;

const STRANGER: &str = r##"{ "id": "job", "name": "The Job", "giver": "Ada Bell", "giver_seed": 1, "about": "A walk.", "pays": 100,
    "start": [-60, 7],
    "side": { "who": "ada", "hails": ["Ada: You there!"], "radio": { "low-tide": "Somebody waits." } },
    "people": { "ada": { "name": "Ada", "seed": 1, "at": [-60, 9], "does": "waits" } },
    "goals": [ { "goal": "talk", "with": ["ada"], "lines": ["Ada: One.", "Ada: Two."], "text": "Listen." },
               { "goal": "go", "to": [60, 7], "radius": 3, "needs": ["ada"], "text": "Go." } ] }"##;

fn offered(game: &Game) -> bool {
    game.res::<Blips>().0.contains_key("missions/job")
}
fn hailed(game: &Game) -> usize {
    game.res::<Desk>().street.hailed.len()
}

#[test]
fn a_stranger_calls_once_and_is_the_same_person_in_the_mission() {
    let mut game = Game::with(STRANGER);
    game.wait(1.0);
    assert_eq!((game.ours(), hailed(&game), offered(&game)), (1, 0, true), "there, but too far off to call");
    let (hero, ada) = (game.hero, game.extra("ada"));
    game.put(hero, -60.0, 20.0);
    game.wait(0.2);
    assert_eq!(hailed(&game), 1);
    game.put(hero, -60.0, 7.0);
    game.wait(0.1);
    assert_eq!(game.res::<Prompt>().text, "E  START THE JOB");
    game.press(&[Action::Interact]);
    game.wait(0.5);
    assert_eq!((game.ours(), game.extra("ada")), (1, ada), "nobody is there twice");
    assert_eq!(game.res::<Goal>().text, "Listen.");
    assert!(game.until(20.0, |g| g.res::<Goal>().text == "Go."), "the scene goes on with them");
    game.put(hero, 60.0, 7.0);
    game.wait(4.0);
    assert_eq!(game.res::<Log>().ended, [true]);
    assert_eq!((game.ours(), offered(&game)), (0, false), "done, and nobody waits");
}

#[test]
fn strangers_go_when_the_player_does() {
    let mut game = Game::with(STRANGER);
    game.wait(1.0);
    assert_eq!(game.ours(), 1);
    let hero = game.hero;
    game.put(hero, -60.0, 190.0);
    game.wait(2.0);
    assert_eq!((game.ours(), game.res::<Desk>().troupe.list.len()), (0, 0));
    game.put(hero, -60.0, 60.0);
    game.wait(1.0);
    assert_eq!(game.ours(), 1, "and come back");
}

#[test]
fn whoever_came_to_harm_offers_nothing_until_the_player_was_away() {
    let mut game = Game::with(STRANGER);
    game.wait(1.0);
    let (hero, ada) = (game.hero, game.extra("ada"));
    game.app.world_mut().entity_mut(ada).insert(Dead { since: 0.0, by: None });
    game.wait(1.5);
    assert!(!offered(&game), "a body gives no work");
    game.put(hero, -60.0, 190.0);
    game.wait(2.0);
    assert!(offered(&game));
    game.put(hero, -60.0, 50.0);
    game.wait(1.5);
    assert_ne!(game.extra("ada"), ada);
    assert_eq!(game.ours(), 1);
}

#[test]
fn the_radio_speaks_of_a_stranger_once_and_the_phone_never_rings() {
    let mut game = Game::with(STRANGER);
    game.wait(30.0);
    assert!(game.res::<Log>().news.is_empty());
    game.wait(12.0);
    assert_eq!(game.res::<Log>().news, [RadioNews { station: "low-tide".into(), text: "Somebody waits.".into() }]);
    game.wait(160.0);
    assert_eq!(game.res::<Log>().news.len(), 1);
    assert!(game.res::<Desk>().phone.call.is_none());
}

#[test]
fn a_stranger_walks_off_after_an_abandoned_mission_and_waits_again() {
    let mut game = Game::with(STRANGER);
    game.wait(1.0);
    let hero = game.hero;
    game.start_guest();
    game.press(&[Action::Phone, Action::Accept, Action::Accept]);
    game.wait(0.2);
    assert_eq!(game.res::<Log>().ended, [false]);
    game.put(hero, -60.0, 70.0);
    game.wait(3.0);
    assert_eq!((game.ours(), offered(&game)), (1, true));
    game.app.world_mut().resource_mut::<SaveParts>().0.insert(MISSIONS.into(), serde_json::json!({ "job": 1 }));
    game.send(Restored);
    game.wait(1.0);
    assert_eq!((game.ours(), offered(&game)), (0, false), "a save where it is done");
}
