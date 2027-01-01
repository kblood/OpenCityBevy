//! The corners of the streets: where they are, what they look like, and the rules about who holds them.

use super::*;
use crate::{
    dice::Dice,
    sense::clear,
    turf::{self, CORNERS, Deed, FRIENDS, Look, Mood, Regard, SPOTS, Streets, TALK, Task, Temper, Why, Word},
};

#[test]
fn corners_stand_free_on_the_pavement_and_everybody_has_room_there() {
    let bare = World::from_boxes(city(include_str!("../../tests/corners.txt")));
    let built = streets();
    for c in &CORNERS {
        for b in c.wall_blocks() {
            let (way, half) = (Vec2::new(b.yaw.sin(), b.yaw.cos()), Vec2::new(b.size.x, b.size.z) / 2.0);
            let hit = bare.rect_contact(flat(b.centre), way, half, b.centre.y - b.size.y / 2.0 + 0.01, b.centre.y + b.size.y / 2.0);
            assert!(hit.is_none(), "{}: the wall is in something at {}", c.id, b.centre);
        }
        let friends = [Vec2::new(1.6, 0.8), Vec2::new(-1.75, 0.8)];
        for s in SPOTS.into_iter().chain(friends).chain([Vec2::new(0.0, 0.8), Vec2::new(0.0, 2.0)]) {
            let p = c.place(s.x, s.y);
            assert!((built.ground(flat(p), 1.0, 0.0) - p.y).abs() < 0.02, "{}: no pavement at {p}", c.id);
            assert!(built.slide(flat(p), 0.3, 0.5, 1.9).0.distance(flat(p)) < 0.01, "{}: no room at {p}", c.id);
        }
        // The lamp shines on the picture and on whoever stands there.
        let bulb = c.bulb();
        assert!(clear(&built, bulb, c.place(0.0, 0.3)) && clear(&built, bulb, c.at() + Vec3::Y), "{}", c.id);
    }
}

#[test]
fn pictures_stay_on_their_wall_and_every_group_has_its_own() {
    let c = &CORNERS[1];
    let wall = c.wall_blocks()[0];
    let all: Vec<_> = [Some(0), Some(1), Some(2), None].map(|h| c.paint(h)).into_iter().collect();
    for (i, paint) in all.iter().enumerate() {
        assert!((3..140).contains(&paint.len()) && paint.iter().all(|b| !b.solid), "{i}: {}", paint.len());
        for b in paint {
            let off = b.centre - wall.centre;
            let along = off.x * c.yaw.cos() - off.z * c.yaw.sin();
            let out = off.x * c.yaw.sin() + off.z * c.yaw.cos();
            assert!(along.abs() + b.size.x / 2.0 < 1.8 && off.y.abs() + b.size.y / 2.0 < 1.15, "{i}: {b:?}");
            assert!((out - 0.12 - b.size.z / 2.0).abs() < 0.001, "{i}: not on the face of the wall: {out}");
        }
        assert!(all[..i].iter().all(|other| other != paint));
    }
    // One looks at it from the front: the first letter is on the left.
    let first = all[1].iter().skip(1).min_by(|a, b| b.centre.y.total_cmp(&a.centre.y)).unwrap();
    let left = c.place(-1.0, 0.0);
    assert!(first.centre.distance(left) < first.centre.distance(c.place(1.0, 0.0)));
}

#[test]
fn every_corner_has_a_rival_and_every_hideout_a_corner() {
    let streets = Streets::default();
    for (i, corner) in CORNERS.iter().enumerate() {
        assert!(streets.rival(i).is_some_and(|r| r != corner.home), "{}", corner.id);
    }
    for l in LAYOUTS.iter() {
        let mut streets = Streets::default();
        let change = streets.emptied(l).unwrap_or_else(|| panic!("{} holds nothing", l.id));
        assert_eq!((change.from, change.to), (Some(l.group.index()), None), "{}", l.id);
        assert!(CORNERS[change.corner].wall.distance(flat(l.at)) < 130.0 && streets.holder(change.corner).is_none());
    }
}

#[test]
fn standing_goes_up_by_work_and_down_by_robbing_and_hurting() {
    let mut s = Streets::default();
    assert_eq!([s.did(0, Deed::Job), s.did(0, Deed::Job), s.did(0, Deed::Job)], [None, None, Some(Regard::Friend)]);
    assert_eq!((s.did(1, Deed::Hurt), s.did(1, Deed::Killed)), (None, Some(Regard::Unwelcome)));
    assert_eq!((s.did(2, Deed::Robbed(false)), s.regard(2)), (None, Regard::Stranger), "nobody saw it");
    assert_eq!(s.did(2, Deed::Robbed(true)), Some(Regard::Unwelcome));
    assert_eq!(s.did(2, Deed::Robbed(true)), Some(Regard::Enemy));
    for _ in 0..9 {
        s.did(2, Deed::Killed);
    }
    assert_eq!(s.standing[2], -100.0);
    // Bad blood fades, friendship stays.
    let mut dice = Dice(4);
    for _ in 0..40 {
        s.morning(|_| true, &mut dice);
    }
    assert_eq!([0, 1, 2].map(|g| s.regard(g)), [Regard::Friend, Regard::Stranger, Regard::Stranger]);
}

#[test]
fn only_standing_and_who_holds_what_is_saved() {
    let mut book = Ledger::default();
    let text = |book: &Ledger| serde_json::to_string(&book.streets).unwrap();
    assert_eq!(text(&book), r#"{"standing":[0.0,0.0,0.0]}"#);
    book.streets.did(1, Deed::Job);
    let quay = turf::Corner::find("quay").unwrap();
    book.streets.give(quay, Some(2));
    book.streets.give(0, None);
    assert_eq!(text(&book), r#"{"standing":[0.0,12.0,0.0],"held":{"lock-up":"","quay":"stewards"}}"#);
    let back: Ledger = serde_json::from_str(&serde_json::to_string(&book).unwrap()).unwrap();
    assert!(back == book && back.streets.holder(quay) == Some(2) && back.streets.holder(0).is_none());
    // Back in the first hands there is nothing to say about it, and an older save has nothing at all.
    book.streets.give(quay, Some(1));
    assert_eq!(book.streets.held.len(), 1);
    let old: Ledger = serde_json::from_str(r#"{"places":{},"grudges":[0.0,1.0,0.0],"day":4}"#).unwrap();
    assert_eq!(old.streets, Streets::default());
}

#[test]
fn ground_changes_hands_slowly_and_nobody_loses_the_last_of_it() {
    let (mut s, mut dice, mut changes) = (Streets::default(), Dice(8), 0);
    s.give(4, None);
    for day in 0..600 {
        let before: Vec<_> = (0..CORNERS.len()).map(|i| s.holder(i)).collect();
        let change = s.morning(|i| i == 0, &mut dice);
        let other: Vec<usize> = (0..CORNERS.len()).filter(|i| s.holder(*i) != before[*i]).collect();
        assert_eq!(other, change.iter().map(|c| c.corner).collect::<Vec<_>>(), "day {day}");
        assert!((0..3).all(|g| (0..CORNERS.len()).any(|i| s.holder(i) == Some(g))), "day {day}");
        changes += other.len();
    }
    assert_eq!(s.holder(0), Some(0), "kept");
    assert!((60..200).contains(&changes) && s.holder(4).is_some(), "{changes} in 600 days");
    // The same dice, the same streets.
    let run = |seed: u64| {
        let (mut s, mut dice) = (Streets::default(), Dice(seed));
        (0..50).filter_map(|_| s.morning(|_| false, &mut dice)).map(|c| (c.corner, c.to)).collect::<Vec<_>>()
    };
    assert!(run(3) == run(3) && run(3) != run(4));
}

fn look(now: f64) -> Look {
    Look { now, far: 6.0, seen: true, armed: false, paints: false, regard: Regard::Stranger, busy: false, down: false }
}
/// What is said, and when, in tenths of a second.
fn says(mood: &mut Mood, from: f64, seconds: f64, look: Look) -> Vec<(i32, Word)> {
    let steps = (seconds * 10.0) as i32;
    (0..=steps).filter_map(|i| Some((i, mood.think(&Look { now: from + f64::from(i) / 10.0, ..look })?))).collect()
}

#[test]
fn a_weapon_brings_words_then_a_fight_then_friends_once() {
    let mut mood = Mood::default();
    assert!(says(&mut mood, 0.0, 30.0, look(0.0)).is_empty(), "nobody minds a stranger");
    let armed = Look { armed: true, ..look(0.0) };
    let said = says(&mut mood, 30.0, 20.0, armed);
    let words: Vec<Word> = said.iter().map(|s| s.1).collect();
    assert_eq!(words, [Word::Warned(Why::Weapon), Word::Again(1), Word::Again(2), Word::Fight, Word::Call]);
    assert!(said[3].0 >= 60, "six seconds to put it away: {said:?}");
    // Out of reach they give up, and in the next fight of the visit nobody is called.
    let away = says(&mut mood, 51.0, 10.0, Look { far: 60.0, armed: true, ..look(0.0) });
    assert!(away.len() == 1 && away[0].1 == Word::GaveUp && mood.temper == Temper::Easy, "{away:?}");
    let again = says(&mut mood, 62.0, 20.0, armed);
    assert!(again.iter().any(|s| s.1 == Word::Fight) && again.iter().all(|s| s.1 != Word::Call), "{again:?}");
    assert_eq!(FRIENDS, 2);
}

#[test]
fn whoever_does_as_told_is_left_alone() {
    for better in [look(0.0), Look { armed: true, far: 25.0, ..look(0.0) }, Look { armed: true, busy: true, ..look(0.0) }] {
        let mut mood = Mood::default();
        says(&mut mood, 0.0, 4.0, Look { armed: true, ..look(0.0) });
        assert!(matches!(mood.temper, Temper::Warns { .. }));
        assert_eq!(says(&mut mood, 4.1, 10.0, better).iter().map(|s| s.1).collect::<Vec<_>>(), [Word::Content]);
    }
}

#[test]
fn friends_may_carry_what_they_like_and_enemies_nothing_at_all() {
    let first = |look: Look| says(&mut Mood::default(), 0.0, 15.0, look);
    assert!(first(Look { armed: true, regard: Regard::Friend, ..look(0.0) }).is_empty());
    let fight = |said: Vec<(i32, Word)>| said.iter().find(|s| s.1 == Word::Fight).map(|s| s.0);
    let (unwelcome, enemy) =
        (fight(first(Look { regard: Regard::Unwelcome, ..look(0.0) })), fight(first(Look { regard: Regard::Enemy, ..look(0.0) })));
    assert!(unwelcome.is_some_and(|t| t >= 60) && enemy.is_some_and(|t| (10..30).contains(&t)), "{unwelcome:?} {enemy:?}");
    // Even a friend keeps the hands off the picture. Behind a wall nobody sees it.
    assert_eq!(first(Look { paints: true, regard: Regard::Friend, ..look(0.0) })[0].1, Word::Warned(Why::Paint));
    assert!(first(Look { seen: false, regard: Regard::Enemy, ..look(0.0) }).is_empty());
}

#[test]
fn work_leads_to_another_corner_in_time_and_pays() {
    let mut dice = Dice(6);
    let mut kinds = [0; 2];
    for (from, corner) in CORNERS.iter().enumerate() {
        for _ in 0..30 {
            let s = Streets::default();
            let job = s.job(from, 100.0, &mut dice).unwrap();
            let holder = s.holder(job.to);
            let own = holder == Some(job.group);
            assert!(job.to != from && job.group == corner.home && own == (job.task == Task::Carry), "{job:?}");
            let far = corner.wall.distance(CORNERS[job.to].wall);
            assert!(f64::from(far) / (job.until - 100.0) < 2.5, "nobody runs {far} m that fast");
            assert!((40..=300).contains(&job.pays) && job.pays % 10 == 0 && job.text().contains(CORNERS[job.to].name), "{job:?}");
            kinds[usize::from(own)] += 1;
        }
    }
    assert!(kinds.iter().all(|k| *k > 40), "{kinds:?}");
    // Who has nothing else sends the player to a rival; quiet ground gives no work.
    let mut s = Streets::default();
    for i in 3..8 {
        s.give(i, (i < 6).then_some(0));
    }
    assert!(s.job(6, 0.0, &mut dice).is_none() && s.job(8, 0.0, &mut dice).is_some_and(|j| j.task == Task::Paint));
}

#[test]
fn all_have_something_to_say_and_the_news_name_them_rightly() {
    for t in &TALK {
        for lines in [t.idle, t.friend, t.weapon, t.paint, t.grudge, t.again, t.fight, t.content, t.call, t.rival] {
            assert!(!lines.is_empty() && lines.iter().all(|l| (4..75).contains(&l.len())), "{lines:?}");
        }
        assert!(t.carries.contains("{}") && t.paints.contains("{}"));
    }
    let change = turf::Change { corner: 3, from: Some(1), to: Some(2) };
    assert_eq!(turf::changed(&change), "THE CIVIC STEWARDS HOLD QUAY CORNER NOW");
    assert_eq!(turf::changed(&turf::Change { to: None, ..change }), "QUAY CORNER IS NOBODY'S NOW");
    assert_eq!(turf::regarded(1, Regard::Enemy, false), "THE TIDE FIGHTS YOU ON SIGHT");
    assert_eq!(turf::regarded(2, Regard::Stranger, true), "THE CIVIC STEWARDS LET YOU BE AGAIN");
}
