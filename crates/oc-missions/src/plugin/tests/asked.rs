//! Missions that somebody of the city asks for: with their own body, and back again.

use super::*;

const ASKED: &str = r##"{ "id": "job", "name": "The Swan", "giver": "Ada Bell", "giver_seed": 1, "about": "Bring it.", "pays": 60,
    "start": [-60, 7], "asked_by": "ada",
    "people": { "ada": { "name": "Ada", "seed": 1, "at": [-60, 9], "does": "waits" } },
    "goals": [ { "goal": "talk", "with": ["ada"], "lines": ["Ada: One."], "text": "Listen to Ada." },
               { "goal": "go", "to": [60, 7], "radius": 3, "unmarked": true, "text": "Go where the swan went." } ] }"##;

impl Game {
    /// Ada stands beside the player, looked after by somebody else, and asks.
    fn asks(&mut self) -> Entity {
        self.put(self.hero, -60.0, 7.5);
        let entity = self.app.world_mut().spawn_empty().id();
        let at = Vec3::new(-60.0, 0.0, 9.0);
        self.send(MakePerson { entity, owner: "errands", role: Role::Civilian, seed: 1, at, yaw: 0.0 });
        self.wait(0.2);
        self.send(Release { entity, to: MISSIONS });
        self.send(Begin { id: "job".into(), who: Some((entity, "errands")) });
        self.wait(0.4);
        entity
    }
    fn owner(&self, who: Entity) -> Option<&'static str> {
        self.app.world().get::<Owner>(who).map(|o| o.0)
    }
}

#[test]
fn whoever_asks_takes_part_with_their_own_body_and_goes_back() {
    let mut game = Game::with(ASKED);
    game.put(game.hero, -60.0, 7.0);
    game.wait(0.2);
    assert!(game.res::<Prompt>().text.is_empty() && !game.res::<Blips>().0.contains_key("missions/job"), "no ring in the street");
    let ada = game.asks();
    assert_eq!((game.res::<Step>().goal, game.ours(), game.extra("ada")), (0, 1, ada), "nobody comes twice");
    assert!(game.res::<Desk>().is_busy());
    assert!(game.until(12.0, |g| g.res::<Step>().goal == 1), "{}", game.res::<Goal>().text);
    game.wait(0.3);
    assert_eq!((game.owner(ada), game.ours()), (Some("errands"), 0), "her part is over");
    assert!(game.res::<Rings>().0.is_empty() && !game.res::<Blips>().0.keys().any(|k| k.contains("goal")), "to be searched for");
    game.put(game.hero, 60.0, 7.0);
    game.wait(0.5);
    assert_eq!((game.res::<Log>().ended.as_slice(), game.res::<Log>().paid.as_slice()), (&[true][..], &[60][..]));
    assert!(!game.res::<Desk>().is_busy() && !game.res::<Desk>().offers("job") && game.at(ada) == Vec2::new(-60.0, 9.0));
}

#[test]
fn who_is_lent_comes_back_when_nothing_begins() {
    let mut game = Game::with(ASKED);
    game.app.world_mut().resource_mut::<Wanted>().stars = 1;
    let ada = game.asks();
    assert_eq!((game.owner(ada), game.res::<Step>().mission.as_str()), (Some("errands"), ""), "not with the police about");
    // And one that nobody asks for does not begin that way.
    let mut game = Game::new();
    let ada = game.asks();
    assert_eq!((game.owner(ada), game.res::<Step>().mission.as_str()), (Some("errands"), ""));
}

#[test]
fn walking_away_gives_them_back_and_a_second_try_brings_them_anew() {
    let mut game = Game::with(ASKED);
    let ada = game.asks();
    game.send(Setback { arrested: false });
    game.wait(0.3);
    assert_eq!((game.res::<Log>().ended.as_slice(), game.owner(ada)), (&[false][..], Some("errands")));
    game.wait(2.0);
    assert!(game.res::<Prompt>().text.contains("TRY THE SWAN AGAIN"), "{}", game.res::<Prompt>().text);
    game.press(&[Action::Interact]);
    game.wait(1.0);
    assert_eq!((game.res::<Step>().goal, game.ours()), (0, 1));
    assert!(game.extra("ada") != ada, "the missions' own one, as whoever lent her has put theirs away");
}

#[test]
fn a_script_begins_it_without_anybody_who_asks() {
    let mut game = Game::with(ASKED);
    game.send(StartAt { id: "job".into(), tags: Vec::new() });
    game.wait(1.5);
    assert_eq!(game.ours(), 1);
    assert_eq!(game.res::<Step>().mission, "job");
}
