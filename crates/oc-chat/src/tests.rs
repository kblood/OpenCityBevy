use crate::{
    gossip::{Ear, FIRST, LAST, Notices, Shadow},
    lines::*,
    talk::*,
};
use glam::Vec2;

fn stranger(kind: Kind, nerve: f32) -> Stranger {
    Stranger { kind, nerve, seed: 77 }
}
const DAY: Day = Day { hour: 12.0, rain: 0.0, stars: 0 };

#[test]
fn rude_words_are_taken_by_temper_and_remembered() {
    let mut memory = Memory::default();
    let mut insult = |kind, nerve, id| answer(Ask::Insult, &stranger(kind, nerve), id, &mut memory, &DAY, &[]).after;
    assert_eq!(insult(Kind::Bold, 0.6, 1), After::ComesAt);
    assert_eq!(insult(Kind::Bold, 0.1, 2), After::StepsBack);
    assert_eq!(insult(Kind::Curious, 0.5, 3), After::StepsBack);
    assert_eq!(insult(Kind::Careful, 0.9, 4), After::Goes);
    assert_eq!(insult(Kind::Timid, 0.9, 5), After::Flees);
    let s = stranger(Kind::Careful, 0.5);
    assert_eq!(refuses(&s, 4, &mut memory, &DAY).map(|a| a.after), Some(After::Goes));
    assert_eq!(refuses(&s, 6, &mut memory, &DAY), None);
    // Nobody talks with somebody the police are after.
    let hunted = Day { stars: 1, ..DAY };
    assert_eq!(refuses(&s, 6, &mut memory, &hunted).map(|a| a.after), Some(After::Flees));
    // Sixteen faces, no more; the first one is forgotten.
    for id in 100..120 {
        refuses(&s, id, &mut memory, &DAY);
    }
    assert_eq!(memory.len(), REMEMBERED);
    assert_eq!(refuses(&s, 4, &mut memory, &DAY), None);
}

#[test]
fn news_runs_out_and_a_kind_word_brings_more() {
    let tips = [1.0, 2.0, 3.0].map(|x| Tip { text: format!("Tip {x}"), at: Some(Vec2::splat(x)) });
    let (s, mut memory) = (stranger(Kind::Curious, 0.5), Memory::default());
    let mut ask = |what| answer(what, &s, 9, &mut memory, &DAY, &tips);
    let first = ask(Ask::News);
    assert!(first.mark.is_some() && first.after == After::Stays);
    assert_eq!(ask(Ask::News).mark, None);
    assert_eq!(ask(Ask::Praise).after, After::Stays);
    let second = ask(Ask::News);
    assert!(second.mark.is_some() && second.line != first.line);
    assert_eq!(ask(Ask::News).mark, None);
    // Too much of it.
    assert_eq!(ask(Ask::Praise).after, After::Goes);
}

#[test]
fn small_talk_fits_the_day_and_ends() {
    let s = stranger(Kind::Timid, 0.5);
    let first = |day: Day| answer(Ask::Small, &s, 1, &mut Memory::default(), &day, &[]).line;
    assert!(SMALL_RAIN.contains(&first(Day { rain: 0.6, ..DAY }).as_str()));
    assert!(SMALL_NIGHT.contains(&first(Day { hour: 1.0, ..DAY }).as_str()));
    assert!(SMALL_MORNING.contains(&first(Day { hour: 7.0, ..DAY }).as_str()));
    assert!(SMALL.contains(&first(DAY).as_str()));
    let mut memory = Memory::default();
    let ends: Vec<After> = (0..4).map(|_| answer(Ask::Small, &s, 1, &mut memory, &DAY, &[]).after).collect();
    assert_eq!(ends, [After::Stays, After::Stays, After::Stays, After::Goes]);
}

#[test]
fn the_way_is_told_and_marked() {
    assert_eq!(heading(Vec2::new(0.0, -10.0)), "North");
    assert_eq!(heading(Vec2::new(10.0, 0.0)), "East");
    assert_eq!(heading(Vec2::new(0.0, 10.0)), "South");
    assert_eq!(heading(Vec2::new(-10.0, 0.0)), "West");
    assert_eq!(heading(Vec2::new(-7.0, -7.0)), "North-west");
    let place = |want, name: &str, x| Place { want, name: name.into(), at: Vec2::new(x, 0.0) };
    let places = [place("Food", "Far Pie", 900.0), place("Hats", "Hat Hut", 5.0), place("Food", "Near Pie", 200.0)];
    let best = nearest(&places, Vec2::ZERO);
    assert_eq!(best.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Near Pie", "Hat Hut"]);
    // Most know it; some do not, and mark nothing.
    let answers: Vec<Answer> = (0..200).map(|seed| way_to(&Stranger { kind: Kind::Bold, nerve: 0.5, seed }, best[0], Vec2::ZERO)).collect();
    let marked = answers.iter().filter(|a| a.mark == Some(place("", "", 200.0).at)).count();
    assert!((150..200).contains(&marked), "{marked}");
    assert!(answers.iter().all(|a| a.after == After::Stays && a.mark.is_some() == a.line.contains("Near Pie")));
    assert!(answers.iter().any(|a| a.line == "Near Pie? East, a short walk. I'll show you on the map."));
}

#[test]
fn a_talk_is_overheard_turn_by_turn_and_then_it_is_quiet() {
    let mut ear = Ear::default();
    let pair = Some(((1, 2), 3));
    let mut heard = Vec::new();
    for i in 0..600 {
        heard.extend(ear.step(f64::from(i) * 0.05, pair));
    }
    // Thirty seconds are enough for one talk, whole and in order.
    assert_eq!(heard.iter().map(|h| h.1).collect::<Vec<_>>(), OVERHEARD[3]);
    assert!(heard.iter().enumerate().all(|(i, h)| h.0 == i % 2));
    // Another one after a rest, and whoever walks away misses the end.
    heard.clear();
    for i in 0..60 {
        heard.extend(ear.step(80.0 + f64::from(i) * 0.05, pair));
    }
    assert_eq!(heard.len(), 1);
    assert_eq!(ear.step(200.0, None), None);
    assert_eq!(ear.step(201.0, pair), None);
}

#[test]
fn whoever_is_followed_turns_round() {
    let mut shadow = Shadow::default();
    let mut walk = |seconds: f32, ahead| (0..(seconds * 10.0) as i32).filter_map(|_| shadow.step(0.1, ahead)).collect::<Vec<_>>();
    assert_eq!(walk(FIRST - 0.5, Some(5)), []);
    assert_eq!(walk(1.5, Some(5)), [Notices::First]);
    // Somebody in between for a second does not end it.
    assert_eq!(walk(1.0, None), []);
    assert_eq!(walk(LAST - FIRST + 1.5, Some(5)), [Notices::Last]);
    // Passing people is not following them.
    for who in 10..30 {
        assert_eq!(walk(2.0, Some(who)), []);
    }
}

#[test]
fn every_line_fits_the_small_picture() {
    let by_kind = [&HELLO, &PRAISED, &PRAISED_AGAIN, &INSULTED, &BYE, &BEHIND, &BEHIND_LAST];
    let plain = [CROSS, WANTED, LOST, NO_NEWS, SMALL, SMALL_RAIN, SMALL_NIGHT, SMALL_MORNING];
    let all = by_kind.iter().flat_map(|k| k.iter()).chain(&plain).chain(OVERHEARD);
    for list in all {
        assert!(!list.is_empty());
        assert!(list.iter().all(|l| l.len() <= 84), "{list:?}");
    }
    // What is overheard takes turns, and none is a speech.
    assert!(OVERHEARD.iter().all(|t| (2..=4).contains(&t.len())));
}

#[cfg(feature = "game")]
mod game {
    use crate::{plugin::ChatPlugin, talk::Kind, wants::*};
    use bevy::prelude::*;
    use oc_contract::*;

    fn app() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.configure_sets(Update, (Phase::Think, Phase::Show).chain());
        app.add_message::<Say>().add_message::<PlaySound>();
        app.init_resource::<Clock>().init_resource::<Menu>().init_resource::<Pressed>().init_resource::<Prompt>();
        app.add_plugins(ChatPlugin);
        let clear = |mut p: ResMut<Prompt>, mut c: ResMut<Clock>| {
            *p = Prompt::default();
            (c.dt, c.seconds, c.hour) = (0.1, c.seconds + 0.1, 12.0);
        };
        app.add_systems(Update, clear.before(Phase::Think));
        let me = app.world_mut().spawn((Player, Body::default())).id();
        let who = app.world_mut().spawn(Body { at: Vec3::new(0.0, 0.0, 1.5), ..default() }).id();
        let is = Stranger { kind: Kind::Timid, nerve: 0.4, seed: 5 };
        app.world_mut().resource_mut::<Street>().facing = Some(Someone { who, is });
        app.world_mut().resource_mut::<Known>().places = vec![Place { want: "Hats", name: "Hat Hut".into(), at: Vec2::new(300.0, 0.0) }];
        app.update();
        (app, me, who)
    }
    fn press(app: &mut App, action: Action) {
        app.world_mut().resource_mut::<Pressed>().just = vec![action];
        app.update();
        app.world_mut().resource_mut::<Pressed>().just.clear();
    }
    fn bids(app: &mut App) -> Vec<Order> {
        app.world_mut().resource_mut::<Messages<Bid>>().drain().map(|b| b.order).collect()
    }

    #[test]
    fn a_talk_from_the_first_word_to_the_last() {
        let (mut app, _, who) = app();
        assert_eq!(app.world().resource::<Prompt>().text, "E  TALK");
        press(&mut app, Action::Interact);
        assert_eq!(app.world().resource::<Pressed>().focus, Focus::Menu);
        assert_eq!(app.world().resource::<Menu>().rows.len(), 6);
        assert!(matches!(bids(&mut app)[..], [Order::Listen(_)]));
        app.world_mut().resource_mut::<Street>().listens = Some(who);

        // The way to the hats. Whoever has seed 5 knows it or does not; the menu is back at its first page.
        press(&mut app, Action::Accept);
        let menu = app.world().resource::<Menu>();
        assert_eq!((menu.rows[0].text.as_str(), menu.rows[0].right.as_str(), menu.rows.len()), ("Hats", "Hat Hut", 2));
        press(&mut app, Action::Accept);
        let menu = app.world().resource::<Menu>();
        assert_eq!(menu.rows.len(), 6);
        let knows = menu.note.contains("Hat Hut");
        assert_eq!(app.world_mut().resource_mut::<Messages<MarkMap>>().drain().count(), knows as usize);
        bids(&mut app);

        // Up from the first row are the goodbye and the rude words.
        press(&mut app, Action::Up);
        press(&mut app, Action::Up);
        assert_eq!(app.world().resource::<Menu>().chosen, 4);
        press(&mut app, Action::Accept);
        assert_eq!(app.world().resource::<Pressed>().focus, Focus::Game);
        assert!(app.world().resource::<Menu>().owner.is_empty());
        assert_eq!(bids(&mut app).last(), Some(&Order::Flee));
        assert_eq!(app.world_mut().resource_mut::<Messages<Say>>().drain().count(), 1);
    }

    #[test]
    fn the_talk_ends_when_somebody_goes() {
        let (mut app, _, _) = app();
        press(&mut app, Action::Interact);
        // They never stood still: the crowd had other plans for them.
        (0..6).for_each(|_| app.update());
        assert_eq!(app.world().resource::<Pressed>().focus, Focus::Game);
        assert!(app.world().resource::<Menu>().owner.is_empty());
        // No hint from a car, or for somebody who runs past.
        let me = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
        app.world_mut().get_mut::<Body>(me).unwrap().velocity = Vec3::X * 3.0;
        app.update();
        assert!(app.world().resource::<Prompt>().text.is_empty());
    }
}
