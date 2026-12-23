//! The tables against the mission files, and the rules of a talk, of opinions and of the phone.

use crate::{
    life::*,
    people::{Does, Favour, PEOPLE, Person, SCENES, Spot, find, part_of, who_asks},
    phone::{Page, Press},
    scenes::{self, When},
    talk::{Ask, Come, Facts, NOTE, Talk, hello},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const LINE: usize = 84;

fn file(id: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/missions").join(format!("{id}.json"));
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
}
fn tags(file: &Value) -> BTreeSet<String> {
    let id = file["id"].as_str().unwrap();
    let picks = file["goals"].as_array().unwrap().iter().flat_map(|g| g["picks"].as_array().into_iter().flatten());
    picks.map(|p| format!("{id}/{}", p["tag"].as_str().unwrap())).collect()
}
fn everybody() -> impl Iterator<Item = &'static Person> {
    PEOPLE.iter().copied()
}

/// Somebody's quests as the missions tell it: this many are done.
fn quests(p: &Person, done: usize) -> Quests {
    let ids = |r: &mut dyn Iterator<Item = &crate::people::Quest>| r.map(|q| q.id.to_string()).collect::<BTreeSet<_>>();
    Quests { done: ids(&mut p.quests.iter().take(done)), open: ids(&mut p.quests.iter().skip(done).take(1)), busy: false }
}

#[test]
fn every_quest_is_a_mission_that_they_ask_for_one_after_the_other() {
    let mut ids = BTreeSet::new();
    for p in everybody() {
        assert!((2..=3).contains(&p.quests.len()), "{}", p.id);
        let mut before: Option<&str> = None;
        for q in p.quests {
            assert!(ids.insert(q.id), "{} twice", q.id);
            let m = file(q.id);
            assert_eq!((m["name"].as_str(), m["giver"].as_str()), (Some(q.name), Some(p.name)), "{}", q.id);
            assert_eq!((m["asked_by"].as_str(), m["giver_seed"].as_u64()), (Some(p.id), Some(p.seed.into())), "{}", q.id);
            let after: Vec<&str> = m["after"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            assert_eq!(after, before.into_iter().collect::<Vec<_>>(), "{}", q.id);
            assert_eq!(who_asks(q.id), Some(p));
            before = Some(q.id);
        }
    }
    // And no mission file asks for somebody who is not here.
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/missions");
    for path in std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "json")) {
        let id = path.file_stem().unwrap().to_string_lossy().into_owned();
        assert_eq!(file(&id).get("asked_by").is_some(), ids.contains(id.as_str()), "{id}");
    }
}

/// Everything that is said about a choice belongs to a choice that there is, and no choice goes unsaid.
#[test]
fn every_choice_is_remembered_and_seen_in_the_city() {
    for (p, scenes) in everybody().zip(SCENES) {
        let known: BTreeSet<String> = p.quests.iter().flat_map(|q| tags(&file(q.id)).into_iter().chain([q.id.to_string()])).collect();
        let choices: BTreeSet<&String> = known.iter().filter(|k| k.contains('/')).collect();
        assert!(!choices.is_empty(), "{} has nothing to decide", p.id);
        let after = p.after.iter().map(|a| a.0).chain(p.minds.iter().map(|m| m.0)).chain(p.moved.iter().map(|m| m.0));
        let ends = p.quests.iter().flat_map(|q| q.ends).map(|e| e.0);
        let seen = scenes.iter().filter_map(|s| if let When::After(what) = s.when { Some(what) } else { None });
        for what in after.chain(ends).chain(seen.clone()) {
            assert!(known.contains(what), "{}: nobody can have done {what}", p.id);
        }
        for c in choices {
            let c = c.as_str();
            assert!(p.after.iter().any(|a| a.0 == c), "{c}: they do not mention it");
            assert!(p.minds.iter().any(|m| m.0 == c), "{c}: they do not mind");
            assert!(seen.clone().any(|s| s == c), "{c}: nothing to be seen of it");
            assert!(p.quests.iter().flat_map(|q| q.ends).any(|e| e.0 == c), "{c}: the phone does not say");
        }
        for q in p.quests {
            assert!(p.after.iter().any(|a| a.0.split('/').next() == Some(q.id)), "{}: they have forgotten it", q.id);
            assert!(!q.ends.is_empty(), "{}", q.id);
        }
        for s in scenes.iter() {
            if let When::During(id, from, to) = s.when {
                let goals = file(id)["goals"].as_array().unwrap().len();
                assert!(p.quests.iter().any(|q| q.id == id) && from <= to && to < goals, "{}: {} goals", s.id, goals);
            }
        }
    }
}

#[test]
fn what_they_say_fits_and_everybody_is_told_of_by_two_others() {
    let mut told: BTreeMap<&str, usize> = BTreeMap::new();
    let mut said = BTreeSet::new();
    for p in everybody() {
        let notes = p.hello.iter().chain(p.how).chain(&p.favour_lines).chain([&p.gone, &p.about]);
        let notes = notes.chain(p.after.iter().chain(p.knows).map(|l| &l.1)).chain(p.quests.iter().map(|q| &q.offer));
        for line in notes {
            assert!((8..=NOTE).contains(&line.chars().count()), "{}: {} letters: {line}", p.id, line.chars().count());
            assert!(said.insert(*line), "twice: {line}");
        }
        assert!(p.hail.len() <= LINE && p.how.len() >= 3 && p.knows.len() == 3, "{}", p.id);
        assert!(p.quests.iter().flat_map(|q| q.ends).all(|e| e.1.len() <= 100), "{}", p.id);
        for (id, line) in p.knows {
            let other = find(id).unwrap_or_else(|| panic!("{} knows {id}", p.id));
            assert!(other != p && line.contains(other.name), "{}: whom does \"{line}\" mean?", p.id);
            *told.entry(id).or_default() += 1;
        }
    }
    for p in everybody() {
        assert!(told.get(p.id).is_some_and(|n| *n >= 2), "nobody tells of {}", p.id);
    }
}

#[test]
fn they_live_all_over_the_map_and_have_a_day() {
    let at = |s: &Spot| glam::Vec2::from(s.at);
    for p in everybody() {
        let places: BTreeSet<String> = p.day.iter().map(|s| format!("{:?}", s.at)).collect();
        assert!(places.len() >= 3, "{} stands about", p.id);
        assert!(p.spots().all(|s| s.words.len() > 8), "{}", p.id);
        // At no hour do two of them stand in one place.
        for q in everybody().filter(|q| *q != p) {
            for (a, b) in p.day.iter().zip(&q.day) {
                assert!(at(a).distance(at(b)) > 12.0, "{} and {}", p.id, q.id);
            }
            assert!(p.name != q.name && p.seed != q.seed && p.first() != q.first());
        }
    }
    assert_eq!([0.0, 5.9, 6.0, 10.9, 11.0, 16.9, 17.0, 21.9, 22.0, 23.9].map(part_of), [3, 3, 0, 0, 1, 1, 2, 2, 3, 3]);
}

#[test]
fn boxes_are_few_and_nobody_stands_in_one() {
    let mut ids = BTreeSet::new();
    let mut boxes = 0;
    for s in scenes::all() {
        assert!(ids.insert(s.id), "{} twice", s.id);
        assert!(s.bricks.len() <= 16 && s.folk.len() <= 3 && !(s.bricks.is_empty() && s.folk.is_empty()), "{}", s.id);
        boxes += s.bricks.len();
        let middle = glam::Vec2::from(s.at);
        for b in s.bricks {
            assert!(middle.distance(b.at.into()) < 110.0, "{}: far from its own middle", s.id);
            assert!(b.size.iter().all(|n| (0.03..=9.0).contains(n)) && (-0.5..5.0).contains(&b.up), "{}: {b:?}", s.id);
        }
        for e in s.folk {
            assert!(middle.distance(e.at.into()) < 110.0 && !e.says.is_empty(), "{}", s.id);
            assert!(e.says.iter().all(|l| l.len() <= NOTE), "{}", s.id);
        }
        let people = s.folk.iter().map(|e| (e.name, e.at)).chain(everybody().flat_map(|p| p.spots().map(|t| (p.name, t.at))));
        for (name, at) in people {
            for b in scenes::all().flat_map(|s| s.bricks).filter(|b| b.solid && b.up < 1.8) {
                let to = glam::Vec2::from_angle(b.yaw).rotate(glam::Vec2::from(at) - glam::Vec2::from(b.at)).abs();
                let clear = to.x > b.size[0] / 2.0 + 0.35 || to.y > b.size[2] / 2.0 + 0.35;
                assert!(clear, "{name} stands in {b:?}");
            }
        }
    }
    assert!(boxes < 500, "{boxes}");
}

/// They are said to stand on the pavement, opposite the diner or near the market: not in the shops behind it.
#[test]
fn pell_and_abel_stand_out_in_the_street() {
    // Ledger High Street's shops and Wren Plaza Row, as in oc-interiors.
    let shops: [[f32; 4]; 2] = [[40.6, 140.7, 117.6, 157.0], [47.0, 100.5, 111.0, 118.8]];
    let indoors = |p: glam::Vec2| shops.iter().any(|&[x0, z0, x1, z1]| p.x > x0 && p.x < x1 && p.y > z0 && p.y < z1);
    let pell = everybody().find(|p| p.id == "pell").unwrap();
    assert!(pell.spots().all(|s| !indoors(s.at.into())));
    for s in scenes::all() {
        assert!(!s.folk.iter().map(|e| e.at).chain(s.bricks.iter().map(|b| b.at)).any(|at| indoors(at.into())), "{}", s.id);
    }
    for id in pell.quests.iter().map(|q| q.id) {
        let m = file(id);
        for (who, p) in m["people"].as_object().unwrap() {
            assert!(!indoors(point(&p["at"]).unwrap()), "{id}: {who}");
        }
        assert!(!all_goals(&m).filter_map(|g| point(&g["to"])).any(indoors), "{id}");
    }
}

#[test]
fn a_scene_stands_while_it_should() {
    let done: BTreeSet<String> = ["whose-bay/swimmers".to_string()].into();
    let on = |id: &str, playing| scenes::all().find(|s| s.id == id).unwrap().is_on(&done, playing);
    assert!(on("swimmers", None) && !on("hire", None));
    assert!(!on("swan", None) && on("swan", Some(("deep-end", 1))) && on("swan", Some(("deep-end", 2))));
    assert!(!on("swan", Some(("deep-end", 0))) && !on("swan", Some(("deep-end", 3))) && !on("swan", Some(("whose-bay", 1))));
}

#[test]
fn opinions_remember_and_a_bad_one_wears_off() {
    let mut l = Life::default();
    l.deed(Deed::Quest, 0.0);
    l.deed(Deed::Choice(1), 0.0);
    assert_eq!((l.opinion(0.0), l.opinion(9000.0)), (3, 3), "a good one stays");
    l.deed(Deed::Hurt, 10.0);
    assert!(l.opinion(10.0) == -1 && l.is_cold(10.0) && l.is_cold(33.0) && !l.is_cold(35.0));
    l.deed(Deed::Hurt, 35.0);
    assert_eq!([35.0, 60.0, 84.0, 400.0].map(|t| l.opinion(t)), [-4, -3, -2, 0]);
    assert!(l.is_cold(60.0) && !l.is_cold(84.0));
    let mut t = Life::default();
    t.deed(Deed::Threat, 5.0);
    assert!(t.is_cold(7.0) && !t.is_cold(8.5) && t.opinion(8.5) == -2);
    t.deed(Deed::Threat, 9.0);
    t.deed(Deed::Sorry, 9.0);
    assert!(t.is_cold(9.0), "one word is not enough for two guns");
    t.deed(Deed::Sorry, 9.0);
    assert!(!t.is_cold(9.0));
}

#[test]
fn what_is_known_comes_back_from_the_save_and_rubbish_does_not() {
    let mut ledger = Ledger::default();
    let p = PEOPLE[0];
    ledger.of(p).met = true;
    ledger.of(p).tried = p.quests[0].id.into();
    ledger.of(p).deed(Deed::Hurt, 30.0);
    ledger.of(PEOPLE[1]).told = true;
    ledger.of(PEOPLE[2]).gone = true;
    let saved = ledger.save();
    assert_eq!(Ledger::load(Some(&saved)), ledger);
    assert!(saved.to_string().len() < 400, "{saved}");
    let mut broken = saved.clone();
    broken[p.id] = "?".into();
    broken["nobody"] = saved[p.id].clone();
    let loaded = Ledger::load(Some(&broken));
    assert!(loaded.get(p.id) == &Life::default() && loaded.get(PEOPLE[1].id).told && loaded.get(PEOPLE[2].id).gone);
    assert_eq!(Ledger::load(None), Ledger::default());
}

/// Through everybody's whole story, as the menu and the missions tell it.
#[test]
fn everybodys_quests_are_offered_one_by_one_and_then_the_favour() {
    for p in everybody() {
        let mut ledger = Ledger::default();
        for n in 0..p.quests.len() {
            let quests = quests(p, n);
            let facts = Facts { ledger: &ledger, quests: &quests, now: 30.0 };
            let mut talk = Talk::new(p, &facts, n);
            assert_eq!(talk.rows(&facts)[0], Ask::Quest, "{}", p.id);
            assert!(!talk.rows(&facts).contains(&Ask::Favour));
            assert_eq!(talk.take(&facts), Come::Stays);
            assert_eq!(talk.note, p.quests[n].offer);
            // Not now, and once more.
            talk.step(true, &facts);
            assert_eq!((talk.take(&facts), talk.take(&facts)), (Come::Stays, Come::Stays));
            assert_eq!(talk.take(&facts), Come::Begins(p.quests[n].id));
            let mut done = quests.done.clone();
            done.insert(p.quests[n].id.into());
            ledger.won(p, p.quests[n].id, &done, 30.0);
        }
        let quests = quests(p, p.quests.len());
        let facts = Facts { ledger: &ledger, quests: &quests, now: 30.0 };
        assert_eq!(standing(p, &ledger, &quests), Standing::Done);
        assert!(next_quest(p, &ledger, &quests).is_none() && !ledger.get(p.id).is_cold(30.0));
        let talk = Talk::new(p, &facts, 0);
        assert_eq!(talk.rows(&facts).contains(&Ask::Favour), !p.favour.always(), "{}", p.id);
    }
}

/// Whatever is chosen, they are not so angry that the favour is lost.
#[test]
fn no_choice_costs_the_favour() {
    for p in everybody() {
        for worst in [false, true] {
            let mut ledger = Ledger::default();
            let mut done = BTreeSet::new();
            for q in p.quests {
                let mut picks: Vec<(&str, i8)> = p.minds.iter().filter(|m| m.0.starts_with(&format!("{}/", q.id))).copied().collect();
                picks.sort_by_key(|m| if worst { m.1 } else { -m.1 });
                done.extend(picks.first().map(|m| m.0.to_string()));
                done.insert(q.id.to_string());
                ledger.won(p, q.id, &done, 5.0);
            }
            let quests = Quests { done, ..Quests::default() };
            assert!(!ledger.get(p.id).is_cold(5.0), "{}", p.id);
            assert_eq!(refuses(p, &ledger, &quests, 5.0), p.favour.always().then_some(None), "{}", p.id);
        }
    }
}

#[test]
fn whoever_was_hurt_wants_to_hear_sorry_first() {
    let p = PEOPLE[1];
    let quests = quests(p, 0);
    let mut ledger = Ledger::default();
    ledger.of(p).deed(Deed::Threat, 1.0);
    let facts = Facts { ledger: &ledger, quests: &quests, now: 1.0 };
    assert_eq!(hello(p, &facts), p.hello[0]);
    let mut talk = Talk::new(p, &facts, 0);
    assert_eq!(talk.rows(&facts), [Ask::Sorry, Ask::Bye]);
    assert_eq!(talk.take(&facts), Come::Sorry);
    ledger.of(p).deed(Deed::Sorry, 1.0);
    let facts = Facts { ledger: &ledger, quests: &quests, now: 1.0 };
    assert_eq!(talk.rows(&facts)[0], Ask::Quest);
}

#[test]
fn one_thing_at_a_time() {
    let p = PEOPLE[0];
    let quests = Quests { busy: true, ..quests(p, 0) };
    let ledger = Ledger::default();
    let facts = Facts { ledger: &ledger, quests: &quests, now: 0.0 };
    let mut talk = Talk::new(p, &facts, 0);
    assert!(talk.text(Ask::Quest, &facts).2, "greyed");
    assert_eq!((talk.take(&facts), talk.rows(&facts).len()), (Come::Stays, 4), "and nothing is offered");
}

#[test]
fn they_tell_first_of_those_who_are_not_known_and_nobody_sends_to_the_dead() {
    let p = everybody().next().unwrap();
    let quests = quests(p, 0);
    let mut ledger = Ledger::default();
    ledger.of(find(p.knows[0].0).unwrap()).met = true;
    ledger.of(find(p.knows[1].0).unwrap()).gone = true;
    let facts = Facts { ledger: &ledger, quests: &quests, now: 0.0 };
    let mut talk = Talk::new(p, &facts, 0);
    talk.chosen = talk.rows(&facts).iter().position(|r| *r == Ask::WhoElse).unwrap();
    assert_eq!(talk.take(&facts), Come::Tells(find(p.knows[2].0).unwrap()));
    ledger.of(find(p.knows[2].0).unwrap()).told = true;
    let facts = Facts { ledger: &ledger, quests: &quests, now: 0.0 };
    assert_eq!(talk.take(&facts), Come::Stays);
    assert_eq!(talk.note, find(p.knows[1].0).unwrap().gone);
}

#[test]
fn a_favour_is_done_once_a_day_and_not_for_enemies() {
    let p = everybody().find(|p| p.favour == Favour::Calm).unwrap();
    let quests = quests(p, p.quests.len());
    let mut ledger = Ledger::default();
    let no = |ledger: &Ledger, now| refuses(p, ledger, &quests, now).is_some();
    assert!(!no(&ledger, 30.0));
    ledger.of(p).used = day_of(30.0);
    assert!(no(&ledger, 47.0) && !no(&ledger, 48.5));
    ledger.of(p).deed(Deed::Hurt, 48.5);
    assert!(no(&ledger, 80.0) && !no(&ledger, 97.0));
    ledger.of(p).gone = true;
    assert!(no(&ledger, 500.0));
}

#[test]
fn what_is_always_there_is_there_when_all_is_done() {
    let all: BTreeSet<String> = everybody().flat_map(|p| p.quests).map(|q| q.id.to_string()).collect();
    let mut ledger = Ledger::default();
    assert_eq!(gifts(&ledger, &Quests::default(), 0.0), (false, 0));
    let quests = Quests { done: all, ..Quests::default() };
    let rebate = everybody().find_map(|p| if let Favour::Rebate(n) = p.favour { Some((p, n)) } else { None });
    assert_eq!(gifts(&ledger, &quests, 0.0), (true, rebate.map_or(0, |r| r.1)));
    if let Some((p, _)) = rebate {
        ledger.of(p).deed(Deed::Hurt, 0.0);
        assert_eq!(gifts(&ledger, &quests, 0.0), (true, 0), "not for whoever hurt them");
    }
}

#[test]
fn the_phone_lists_whom_one_knows_and_what_was_done() {
    let p = PEOPLE[1];
    let mut quests = quests(p, 1);
    let mut ledger = Ledger::default();
    fn facts<'a>(ledger: &'a Ledger, quests: &'a Quests) -> Facts<'a> {
        Facts { ledger, quests, now: 9.0 }
    }
    let empty = Page::default().rows(&facts(&ledger, &quests), 9.0);
    assert!(empty.len() == 1 && empty[0].greyed);
    ledger.of(p).told = true;
    assert_eq!(Page::default().rows(&facts(&ledger, &quests), 9.0)[0].right, "not met");
    assert_eq!(Page::front(&facts(&ledger, &quests)).0, "");
    ledger.of(p).met = true;
    let f = facts(&ledger, &quests);
    let list = Page::default().rows(&f, 9.0);
    assert_eq!((list[0].right.as_str(), list[0].does), ("1 of 3", Press::Open(p)));
    assert_eq!(Page::front(&f).0, "1 open");
    let page = Page { of: Some(p), chosen: 0 };
    let rows: Vec<(String, String)> = page.rows(&f, 9.0).into_iter().map(|r| (r.text, r.right)).collect();
    assert_eq!(rows[0].0, "Show on the map");
    assert_eq!(rows[1..], [(p.quests[0].name.to_string(), "done".to_string()), (p.quests[1].name.to_string(), "open".to_string())]);
    // All done: they can be rung. And dead: nothing but what was.
    quests.done.extend(p.quests.iter().map(|q| q.id.to_string()));
    quests.done.insert(p.quests[2].ends[0].0.into());
    assert!(page.rows(&facts(&ledger, &quests), 9.0).iter().any(|r| r.does == Press::Ring(p)));
    ledger.of(p).gone = true;
    let rows = page.rows(&facts(&ledger, &quests), 9.0);
    assert!(rows[0].note == p.gone && rows.iter().all(|r| r.does == Press::Nothing) && rows.len() == 4);
}

fn all_goals(m: &Value) -> impl Iterator<Item = &Value> {
    m["goals"].as_array().unwrap().iter()
}
fn point(v: &Value) -> Option<glam::Vec2> {
    let n = |i: usize| Some(v.get(i)?.as_f64()? as f32);
    Some(glam::Vec2::new(n(0)?, n(1)?))
}

/// Whoever `waits` turns to the player, however quietly they come: nobody would ever get behind them.
#[test]
fn a_secret_can_be_kept() {
    let mut watched = 0;
    for q in everybody().flat_map(|p| p.quests) {
        let m = file(q.id);
        for g in all_goals(&m).filter(|g| g["secret"] == true) {
            for who in g["watchers"].as_array().unwrap() {
                let w = &m["people"][who.as_str().unwrap()];
                assert_eq!(w["does"], "watches", "{}: {who} turns to the player", q.id);
                watched += 1;
                if g["goal"] == "look" {
                    continue;
                }
                // What is taken lies behind their back.
                let (yaw, way) = (w["yaw"].as_f64().unwrap() as f32, point(&g["at"]).unwrap() - point(&w["at"]).unwrap());
                let ahead = glam::Vec2::new(yaw.sin(), yaw.cos()).dot(way.normalize());
                assert!(ahead < 0.3, "{}: {who} looks at {}", q.id, g["thing"]);
            }
        }
    }
    assert!(watched >= 6, "{watched}");
}

/// Heights count from the water or the boards: what lies lower is under them, and nobody can look at it.
#[test]
fn what_is_looked_at_is_not_under_the_ground() {
    for q in everybody().flat_map(|p| p.quests) {
        for g in all_goals(&file(q.id)).filter(|g| g["goal"] == "look") {
            assert!(g["height"].as_f64().is_some_and(|h| (0.05..4.0).contains(&h)), "{}: {}", q.id, g["height"]);
        }
    }
}

/// The city parks its own cars there. At the kerb of a street they give way to a quest's car, which `oc-missions` tests with all of
/// these quests; in driveways and car parks nobody has looked whether that is enough.
#[test]
fn no_quest_car_stands_in_a_driveway_or_car_park() {
    const KERB: f32 = 0.0;
    let text = include_str!("../../../assets/economy/parking.txt");
    let place = |l: &str| {
        let n: Vec<f32> = l.split_whitespace().map_while(|w| w.parse().ok()).collect();
        (n.len() == 5 && n[3] != KERB).then(|| glam::Vec2::new(n[0], n[1]) / 100.0)
    };
    let places: Vec<glam::Vec2> = text.lines().filter_map(place).collect();
    assert!(places.len() > 1000);
    for q in everybody().flat_map(|p| p.quests) {
        for (id, car) in file(q.id)["cars"].as_object().into_iter().flatten() {
            let Some(at) = point(&car["at"]) else { continue };
            let off = places.iter().map(|p| p.distance(at)).fold(f32::MAX, f32::min);
            assert!(off > 3.5, "{}: {id} is {off} m from the middle of one", q.id);
        }
    }
}

/// Exactly in one of the city's places it fits between its neighbours, and only the one car there has to go.
#[test]
fn a_car_that_somebody_lends_stands_in_a_place_at_the_kerb() {
    let places: Vec<Vec<f32>> = include_str!("../../../assets/economy/parking.txt")
        .lines()
        .map(|l| l.split_whitespace().map_while(|w| w.parse().ok()).collect())
        .filter(|n: &Vec<f32>| n.len() == 5 && n[3] == 0.0)
        .collect();
    let boat = |model: &str| model.ends_with("boat") || model.ends_with("_rib");
    let mut cars = 0;
    for p in everybody() {
        let Favour::Lend(model, _, at, yaw) = p.favour else { continue };
        if boat(model) {
            continue;
        }
        cars += 1;
        let at = glam::Vec2::from(at);
        let place = places.iter().find(|n| glam::Vec2::new(n[0], n[1]).distance(at * 100.0) < 5.0);
        let place = place.unwrap_or_else(|| panic!("{}: {at} is not one of them", p.id));
        assert!((place[2] / 1000.0 - yaw).abs() < 0.01, "{}: it stands across", p.id);
    }
    assert_eq!(cars, 1);
}

#[test]
fn nobody_stands_there_and_eats_while_they_sleep() {
    // The night's place is for standing or a word on the phone: nobody plays the guitar at three in the morning.
    assert!(everybody().all(|p| matches!(p.day[3].does, Does::Stand | Does::Call | Does::Umbrella)));
}
