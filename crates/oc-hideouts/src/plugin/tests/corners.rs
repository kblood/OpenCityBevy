//! The corners of the streets, with their people.

use super::*;
use crate::turf::{CORNERS, Corner, FRIENDS, Job, TALK, Task};

impl Game {
    /// Some metres before a corner, with its people there.
    fn corner(id: &str) -> (usize, Game) {
        let i = Corner::find(id).unwrap();
        let mut game = Game::made(CORNERS[i].place(0.0, 12.0), crate::tests::streets(), Ledger { day: 2, ..default() });
        game.run(0.3);
        (i, game)
    }
    fn arm(&mut self, weapon: &str) {
        self.app.world_mut().resource_mut::<Held>().weapon = weapon.into();
    }
    /// All of a group that still stand there.
    fn stand(&self, group: usize) -> Vec<Entity> {
        self.gangs().turf.crew().into_iter().filter(|c| c.1 == group && !c.2).map(|c| c.0).collect()
    }
    fn knock(&mut self, who: Vec<Entity>, by: Option<Entity>) {
        for who in who {
            self.send(Hurt { who, by, amount: 0.0, how: Harm::Fist, at: Vec3::ZERO, push: Vec3::ZERO });
        }
        self.run(0.2);
    }
    fn until(&mut self, seconds: f32, what: &str, done: impl Fn(&Game) -> bool) {
        for _ in 0..(seconds / DT) as i32 {
            if done(self) {
                return;
            }
            self.run(DT);
        }
        panic!("not within {seconds} seconds: {what}");
    }
    fn told(&self, text: &str) -> bool {
        self.heard().read.iter().any(|r| r == text)
    }
    fn prompt(&self) -> &str {
        &self.app.world().resource::<Prompt>().text
    }
    fn ground(&self, i: usize) -> (&'static str, usize) {
        let key = format!("hideouts/turf/{}/paint", CORNERS[i].id);
        (self.app.world().resource::<Grounds>().0[i].group, self.heard().blocks.iter().filter(|b| **b == key).count())
    }
    fn work(&mut self, group: usize, task: Task, to: usize) {
        let job = Job { group, task, to, until: 1000.0, pays: 120 };
        self.app.world_mut().resource_mut::<Gangs>().turf.take_job(job);
        self.go(job.at());
        self.run(0.5);
    }
}

#[test]
fn people_stand_at_a_corner_only_while_somebody_is_near() {
    let (i, mut game) = Game::corner("crate");
    assert!(CORNERS.iter().all(|c| game.heard().blocks.contains(&format!("hideouts/turf/{}", c.id))));
    assert_eq!((game.stand(1).len(), game.ground(i)), (3, ("The Tide", 1)));
    let one = game.stand(1)[0];
    for (plenty, many) in [(0, 2), (2, 4)] {
        game.go(CORNERS[i].place(0.0, 130.0));
        game.app.insert_resource(Plenty(plenty));
        game.run(DT);
        assert!(game.gangs().turf.crew().is_empty() && game.app.world().get_entity(one).is_err());
        game.go(CORNERS[i].place(0.0, 12.0));
        game.run(0.2);
        assert_eq!(game.stand(1).len(), many, "{plenty}");
    }
    // Nobody is there where nobody holds the ground.
    game.go(CORNERS[i].place(0.0, 130.0));
    game.run(DT);
    game.app.world_mut().resource_mut::<Gangs>().ledger.streets.give(i, None);
    game.go(CORNERS[i].place(0.0, 12.0));
    game.run(1.0);
    assert!(game.gangs().turf.crew().is_empty());
}

#[test]
fn a_weapon_is_warned_about_then_fought_and_two_friends_come_once() {
    let (i, mut game) = Game::corner("crate");
    game.run(3.0);
    assert!(game.heard().said.iter().all(|s| !TALK[1].weapon.contains(&s.as_str())));
    game.arm("pistol");
    game.run(1.0);
    assert!(game.heard().said.iter().any(|s| TALK[1].weapon.contains(&s.as_str())), "{:?}", game.heard().said);
    assert!(game.told("PUT THE WEAPON AWAY OR THE TIDE FIGHTS YOU"), "{:?}", game.heard().read);
    game.arm("");
    game.run(8.0);
    assert!(!game.gangs().turf.fights() && game.heard().attacks == 0, "who does as told is left alone");
    game.arm("pistol");
    game.run(6.5);
    assert!(game.gangs().turf.fights());
    game.until(25.0, "friends", |g| g.stand(1).len() == 3 + FRIENDS);
    game.run(20.0);
    assert!(game.stand(1).len() == 3 + FRIENDS && game.heard().attacks > 0);
    // They do not run after anybody through the whole city.
    game.go(CORNERS[i].place(0.0, 60.0));
    game.run(7.0);
    assert!(!game.gangs().turf.fights());
}

#[test]
fn one_of_those_who_stand_there_speaks_the_warning() {
    let (_, mut game) = Game::corner("crate");
    game.run(3.0);
    game.app.world_mut().resource_mut::<Messages<Utter>>().clear();
    game.arm("pistol");
    let mut uttered = vec![];
    for _ in 0..(1.0 / DT) as i32 {
        game.run(DT);
        uttered.extend(game.app.world_mut().resource_mut::<Messages<Utter>>().drain());
    }
    // The Tide warns without raising its voice: no exclamation mark on the screen, but heard all the same.
    assert!(matches!(uttered[..], [u] if u.what == Cue::Threat && game.stand(1).contains(&u.who)), "{uttered:?}");
}

#[test]
fn a_corner_that_was_won_stays_quiet_and_is_saved_so() {
    let (i, mut game) = Game::corner("crate");
    let (all, me) = (game.stand(1), game.me);
    game.knock(all, Some(me));
    game.run(0.2);
    assert!(game.told("CRATE CORNER IS NOBODY'S NOW"), "{:?}", game.heard().read);
    assert_eq!(game.ground(i), ("nobody", 2));
    assert_eq!(game.gangs().ledger.streets.standing, [0.0, -18.0, 0.0]);
    game.run(15.0);
    assert!(game.stand(1).is_empty() && game.gangs().turf.crew().len() == 3, "no more of them come");
    game.send(Saving);
    game.run(0.1);
    let before = game.gangs().ledger.clone();
    game.app.world_mut().resource_mut::<Gangs>().ledger = Ledger::default();
    game.send(Restored);
    game.run(1.0);
    assert!(game.gangs().ledger == before && game.gangs().turf.crew().is_empty());
    assert_eq!(game.ground(i).0, "nobody");
}

/// Another group is there, and they are at each other.
fn quarrel() -> (usize, Game) {
    let (i, mut game) = Game::corner("crate");
    game.app.world_mut().resource_mut::<Gangs>().turf.quarrel_now();
    game.until(10.0, "a quarrel", |g| g.gangs().turf.quarrels());
    assert_eq!((game.stand(1).len(), game.stand(2).len()), (3, 3));
    assert!(game.app.world().resource::<Blips>().0.contains_key("hideouts/quarrel"));
    game.until(45.0, "blows", |g| g.heard().attacks > 0);
    assert!(!game.gangs().turf.fights(), "the player is nothing to them");
    (i, game)
}

#[test]
fn sirens_end_a_quarrel_and_those_who_came_walk_on() {
    let (i, mut game) = quarrel();
    let came = game.stand(2);
    game.send(Alarm { at: CORNERS[i].at() + Vec3::X * 20.0, kind: AlarmKind::Siren, by: None, reach: 150.0 });
    game.run(0.2);
    assert!(!game.gangs().turf.quarrels() && game.stand(2).is_empty() && game.stand(1).len() == 3);
    assert!(came.iter().all(|e| game.heard().released.contains(&(*e, "people"))), "{:?}", game.heard().released);
    assert_eq!(game.ground(i).0, "The Tide");
    assert!(!game.app.world().resource::<Blips>().0.contains_key("hideouts/quarrel"));
}

#[test]
fn who_wins_a_quarrel_has_the_corner() {
    let (i, mut game) = quarrel();
    let all = game.stand(1);
    game.knock(all, None);
    game.run(0.2);
    assert!(game.told("THE CIVIC STEWARDS HOLD CRATE CORNER NOW"), "{:?}", game.heard().read);
    assert_eq!((game.ground(i), game.stand(2).len()), (("The Civic Stewards", 2), 3));
    assert_eq!(game.gangs().ledger.streets.standing, [0.0; 3], "it was not the player");
}

#[test]
fn work_is_asked_for_done_and_paid() {
    let (i, mut game) = Game::corner("crate");
    game.go(CORNERS[i].place(-0.9, 2.2));
    game.run(0.3);
    assert_eq!(game.prompt(), "E  ASK FOR WORK");
    game.hold(Action::Interact, DT);
    assert!(game.gangs().turf.given().is_some_and(|j| j.group == 1 && j.to != i));
    assert!(game.app.world().resource::<Work>().0.is_some() && game.prompt().is_empty());

    let quay = Corner::find("quay").unwrap();
    game.work(1, Task::Carry, quay);
    assert_eq!(game.prompt(), "E  LEAVE THE PARCEL");
    game.hold(Action::Interact, DT);
    assert_eq!((game.heard().paid, game.gangs().ledger.streets.standing), (120, [0.0, 12.0, 0.0]));
    assert!(game.app.world().resource::<Work>().0.is_none());

    // A picture of the Tide over the one of the Stewards, who do not like it.
    let depot = Corner::find("depot").unwrap();
    game.work(1, Task::Paint, depot);
    assert_eq!((game.prompt(), game.stand(2).len()), ("HOLD E  PAINT IT OVER", 3));
    game.hold(Action::Interact, 2.0);
    assert_eq!(game.heard().paid, 120, "it takes longer");
    game.hold(Action::Interact, 4.2);
    assert_eq!((game.heard().paid, game.gangs().ledger.streets.standing), (240, [0.0, 24.0, -12.0]));
    assert!(game.gangs().turf.fights() && game.gangs().turf.covered() == Some((depot, 1)));
    assert_eq!(game.ground(depot), ("The Civic Stewards", 2), "a picture is no ground");
    game.app.world_mut().resource_mut::<Clock>().day = 3;
    game.run(0.2);
    assert!(game.gangs().turf.covered().is_none() && game.ground(depot).1 == 3);
}

#[test]
fn work_ends_for_a_mission_and_for_whoever_strikes_them() {
    let (i, mut game) = Game::corner("crate");
    let quay = Corner::find("quay").unwrap();
    let job = Job { group: 1, task: Task::Carry, to: quay, until: 1000.0, pays: 120 };
    for strikes in [false, true] {
        game.app.world_mut().resource_mut::<Gangs>().turf.take_job(job);
        // Our own words on the screen are no mission.
        game.app.world_mut().resource_mut::<Goal>().text = job.text();
        game.run(0.2);
        assert!(game.gangs().turf.given().is_some() && !game.gangs().turf.kept(0));
        assert!(game.gangs().turf.kept(quay) && game.gangs().turf.kept(i));
        if strikes {
            let one = game.stand(1)[..1].to_vec();
            let me = game.me;
            game.knock(one, Some(me));
            assert!(game.gangs().turf.fights());
        } else {
            game.app.world_mut().resource_mut::<Goal>().text = "Drive to the harbour".into();
            game.run(0.1);
        }
        assert!(game.gangs().turf.given().is_none() && game.heard().paid == 0);
    }
}

#[test]
fn an_emptied_hideout_loosens_the_corner_next_to_it() {
    let (i, l) = site("show-home");
    let corner = Corner::find("show-home").unwrap();
    let mut game = Game::made(l.at + Vec3::Z * 60.0, crate::tests::world(), Ledger { day: 2, ..default() });
    game.wait(i);
    game.go(l.at + Vec3::Z * 45.0);
    game.run(0.2);
    let there = game.stand(2);
    assert_eq!((there.len(), game.ground(corner).0), (3, "The Civic Stewards"));
    game.all_asleep(i);
    game.run(0.3);
    assert_eq!(game.ground(corner).0, "nobody");
    assert!(game.stand(2).is_empty() && there.iter().all(|e| game.heard().released.contains(&(*e, "people"))));
}
