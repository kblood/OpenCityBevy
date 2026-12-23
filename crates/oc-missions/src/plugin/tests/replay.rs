//! A finished mission once more, with a stand-in for the economy that lays the game aside: nothing of it counts, however it ends.

use super::*;

/// Where the player was, their money, and the parts of the other systems.
type Laid = (Vec3, i64, SaveParts);

#[derive(Resource, Default)]
struct Economy {
    refuses: bool,
    asked: Vec<Memory>,
    keeps: bool,
    aside: Option<Laid>,
}

fn economy(
    mut economy: ResMut<Economy>,
    mut asked: MessageReader<Memory>,
    (mut kept, mut wallet, mut parts): (ResMut<Kept>, ResMut<Wallet>, ResMut<SaveParts>),
    hero: Query<(Entity, &Body), With<Player>>,
    (mut saving, mut restored): (MessageWriter<Saving>, MessageWriter<Restored>),
    (mut out, mut teleport): (MessageWriter<GetOut>, MessageWriter<Teleport>),
) {
    let (who, body) = hero.single().unwrap();
    // Like the real one it runs before the frame's [`Phase::React`], and so the others have written their parts by now.
    if std::mem::take(&mut economy.keeps) {
        economy.aside = Some((body.at, wallet.cash, SaveParts(parts.0.clone())));
    }
    for m in asked.read() {
        economy.asked.push(*m);
        match m {
            Memory::Keep if !economy.refuses => {
                economy.keeps = true;
                saving.write(Saving);
            }
            Memory::Keep => {}
            Memory::Back => {
                if let Some((at, cash, old)) = economy.aside.take() {
                    (wallet.cash, *parts) = (cash, old);
                    out.write(GetOut { who, dive: false });
                    teleport.write(Teleport { who, at, yaw: 0.0 });
                    restored.write(Restored);
                }
            }
            Memory::Drop => economy.aside = None,
        }
    }
    kept.set_if_neq(Kept(economy.aside.is_some()));
}

const HOME: Vec2 = Vec2::new(40.0, -90.0);

impl Game {
    /// The job is done; Ada has another one, whose way the map shows, and the player stands somewhere in the south.
    fn finished(ids: &[&str]) -> Game {
        let mut game = Game::new();
        game.app.init_resource::<Economy>().add_systems(Update, economy.in_set(Phase::Think));
        let mut desk = game.app.world_mut().resource_mut::<Desk>();
        for id in ids {
            let mission = Mission::parse(&JOB.replace(r#""id": "job""#, &format!(r#""id": "{id}""#))).unwrap();
            desk.missions.insert(id.to_string(), mission);
            desk.done.insert(id.to_string(), 1);
        }
        let other = JOB.replace(r#""id": "job""#, r#""id": "other""#).replace(r#""start": [-60, 7]"#, r#""start": [60, 90]"#);
        desk.missions.insert("other".into(), Mission::parse(&other).unwrap());
        desk.tracked = Some("other".into());
        desk.phone.inbox.add("Bo Reed", "See you.");
        game.put(game.hero, HOME.x, HOME.y);
        game.wait(0.2);
        game
    }
    /// Play again, the first act, the first mission in it, and yes.
    fn plays_again(&mut self) {
        self.press(&[Action::Phone, Action::Down, Action::Down, Action::Down, Action::Down]);
        self.press(&[Action::Accept, Action::Accept, Action::Accept]);
        assert!(self.res::<Menu>().note.starts_with("Play The Job again?"), "{:?}", *self.res::<Menu>());
        self.press(&[Action::Accept]);
    }
    fn is_playing(&mut self) {
        assert!(self.until(3.0, |g| g.res::<Goal>().text == "Take the van."), "{:?}", self.res::<Log>().told);
        assert!(self.at(self.hero).distance(Vec2::new(-60.0, 7.0)) < 0.5, "brought to the start");
        self.wait(0.3);
    }
    /// Back in the same place, with the same phone, money and missions as before.
    fn is_back(&mut self, why: &str) {
        assert!(self.until(8.0, |g| g.told("You are back where you were.")), "{why}: {:?}", self.res::<Log>().told);
        self.wait(0.3);
        let (desk, log) = (self.res::<Desk>(), self.res::<Log>());
        assert_eq!(desk.done, BTreeMap::from([("job".to_string(), 1)]), "{why}");
        assert!(log.paid.is_empty() && log.news.is_empty() && self.res::<Wallet>().cash == 500, "{why}");
        assert_eq!((desk.tracked.as_deref(), desk.phone.inbox.0.len()), (Some("other"), 1), "{why}");
        assert!(!desk.is_busy() && desk.story.is_none(), "{why}");
        assert!(self.res::<Goal>().text.starts_with("Meet Ada"), "{why}: {}", self.res::<Goal>().text);
        assert_eq!((self.at(self.hero), self.ours()), (HOME, 0), "{why}");
        assert_eq!(self.res::<Economy>().asked, [Memory::Keep, Memory::Back], "{why}");
    }
}

#[test]
fn a_mission_that_is_passed_again_changes_nothing() {
    let mut game = Game::finished(&["job"]);
    game.plays_again();
    game.is_playing();
    game.steal();
    let (man, van) = (game.extra("man"), game.extra("van"));
    game.app.world_mut().entity_mut(man).insert(Dead { since: 0.0, by: None });
    game.wait(0.3);
    game.put(van, 1.7, -60.0);
    game.wait(0.5);
    assert!(game.told("The Job - passed again") && !game.told("Mission passed"), "{:?}", game.res::<Log>().told);
    assert_eq!((game.res::<Log>().ended.as_slice(), game.res::<Log>().films.len()), (&[true][..], 3), "with its sequences");
    assert!(game.res::<Desk>().is_busy() && game.res::<Rings>().0.is_empty(), "nothing else begins meanwhile");
    game.is_back("passed");
}

#[test]
fn however_it_is_left_the_player_is_back_where_they_were() {
    type Leave = (&'static str, fn(&mut Game));
    let ways: [Leave; 4] = [
        ("left on the phone", |g| g.press(&[Action::Phone, Action::Accept, Action::Accept])),
        ("lost and let go", |g| {
            g.send(Setback { arrested: true });
            g.wait(0.3);
            g.press(&[Action::Phone, Action::Down, Action::Accept]);
        }),
        ("lost and not tried again", |g| {
            g.send(Setback { arrested: false });
            g.wait(90.0);
        }),
        ("left at the wheel", |g| {
            g.steal();
            g.press(&[Action::Phone, Action::Accept, Action::Accept]);
        }),
    ];
    for (why, leave) in ways {
        let mut game = Game::finished(&["job"]);
        game.plays_again();
        game.is_playing();
        leave(&mut game);
        game.wait(0.1);
        assert_eq!(game.res::<Log>().ended, [false], "{why}");
        game.is_back(why);
    }
}

#[test]
fn a_game_that_is_loaded_meanwhile_is_a_new_life() {
    let mut game = Game::finished(&["job"]);
    game.plays_again();
    game.is_playing();
    game.app.world_mut().resource_mut::<SaveParts>().0.insert(MISSIONS.into(), serde_json::json!({ "job": 2 }));
    game.send(Restored);
    game.wait(0.3);
    let desk = game.res::<Desk>();
    assert!(desk.replay.is_none() && desk.story.is_none() && desk.tracked.is_none() && desk.phone.inbox.0.is_empty());
    assert_eq!(desk.done["job"], 2);
    // It says so until the game is gone.
    let asked = &game.res::<Economy>().asked;
    assert!(asked.len() > 1 && asked[0] == Memory::Keep && asked[1..].iter().all(|m| *m == Memory::Drop), "{asked:?}");
    assert!(!game.res::<Kept>().0 && !game.told("You are back"));
}

#[test]
fn nothing_begins_unless_the_game_lies_aside() {
    let mut game = Game::finished(&["job"]);
    game.app.world_mut().resource_mut::<Economy>().refuses = true;
    game.plays_again();
    game.wait(1.0);
    assert!(game.res::<Desk>().is_busy() && game.at(game.hero) == HOME);
    assert!(game.until(2.0, |g| g.told("Not now. Try again in a moment.")));
    let desk = game.res::<Desk>();
    assert_eq!((desk.is_busy(), desk.tracked.as_deref(), game.at(game.hero)), (false, Some("other"), HOME));
    assert!(game.res::<Log>().ended.is_empty() && game.ours() == 0);

    // Nor out of a car.
    let mut game = Game::finished(&["job"]);
    let at = Vec3::new(HOME.x, 0.0, HOME.y);
    let car = game.app.world_mut().spawn((Body { at, ..default() }, Vehicle { shape: 1.0, ..default() }, Pedals::default())).id();
    game.app.world_mut().entity_mut(game.hero).insert(Seated { car, seat: 0 });
    game.press(&[Action::Phone, Action::Down, Action::Down, Action::Down, Action::Down]);
    game.press(&[Action::Accept, Action::Accept, Action::Accept]);
    assert_eq!(game.res::<Menu>().note, "Get out first.");
    assert!(game.res::<Economy>().asked.is_empty());
}

#[test]
fn the_end_of_the_story_is_open_while_it_is_played_again() {
    let mut game = Game::finished(&["the-ledger", "fine-print"]);
    game.app.world_mut().resource_mut::<Desk>().done.insert("fine-print/burn".into(), 1);
    game.wait(0.2);
    assert_eq!(*game.res::<StoryEnd>(), StoryEnd::Burnt);
    game.plays_again();
    game.is_playing();
    assert_eq!(*game.res::<StoryEnd>(), StoryEnd::Open);
    assert!(game.res::<Log>().orders.contains(&"truce false".to_string()), "the tower is guarded again");
    game.press(&[Action::Phone, Action::Accept, Action::Accept]);
    assert!(game.until(8.0, |g| g.told("You are back where you were.")));
    game.wait(0.2);
    assert_eq!(*game.res::<StoryEnd>(), StoryEnd::Burnt);
}
