//! The side stories of `docs/SIDESTORIES.md`: how they are found, what the choices change, and every combination of the two robberies.

use super::*;
use crate::{
    mission::Goal,
    phone::{Facts, Phone},
};

const STRANGERS: [(&str, &str, &[&str]); 5] = [
    ("Halvard Quill", "high-water", &["nothing-to-keep", "second-hand-brass", "a-light-and-somebody", "the-night-boat"]),
    ("Honoria Thwaite", "light-fingers", &["contempt-of-kerb", "exhibit-b", "time-served"]),
    ("Ottoline Vesper", "courtesy-call", &["dead-centre", "a-speaking-part", "curtain"]),
    ("Wendeline Moor", "ground-school", &["light-winds", "a-pinch-of-salt", "partly-true"]),
    ("Tove Brannock", "standing-guard", &["proof", "bread-and-water", "three-tiers", "opening-day"]),
];
const HOUSE: [&str; 4] = ["contents-insured", "hired-hands", "the-way-home", "house-contents"];
const WAGES: [&str; 4] = ["flight-plan", "second-chair", "soft-landing", "dead-weight"];
const STATIONS: [&str; 5] = ["low-tide", "quiet-hours", "rustline", "chrome-hours", "sol-y-asfalto"];

/// The end of every stranger: the choice that pays more, and the kinder one.
const ENDS: [(&str, &str, &str); 5] = [
    ("the-night-boat", "office", "secret"),
    ("time-served", "street", "station"),
    ("curtain", "series", "line"),
    ("partly-true", "wrong", "true"),
    ("opening-day", "sold", "name"),
];

/// Plays a mission after these earlier choices: the goals that came, and the whole pay.
fn play(mission: &Mission, before: &[String], row: usize, seen: bool) -> (Vec<usize>, i64) {
    let map = made_up(mission);
    let run = Run::new(Arc::new(mission.clone()), &map, before.iter().cloned()).expect("all places");
    let at = mission.start.at(&map).unwrap() + Vec2::Y * 30.0;
    let mut world = World { map, run, s: Sight { dt: 0.25, at, ..Sight::default() }, goals: Vec::new(), way: (row, seen, 0) };
    world.play_to(usize::MAX);
    assert_eq!(world.run.state, State::Won, "{} after {before:?}", mission.id);
    (world.goals, mission.pay(0) + world.run.bonus())
}

fn row_of(mission: &Mission, tag: &str) -> usize {
    let rows = |g: &Goal| if let What::Choice { picks, .. } = &g.what { picks.iter().position(|p| p.tag == tag) } else { None };
    mission.goals.iter().find_map(rows).unwrap_or_else(|| panic!("{}: no {tag}", mission.id))
}

#[test]
fn five_strangers_and_two_robberies_each_in_one_chain() {
    let all = missions();
    let mut known = BTreeSet::new();
    for (giver, first, chain) in STRANGERS {
        let mut before = first;
        for &id in chain {
            let m = &all[id];
            assert_eq!((m.giver.as_str(), m.after.as_slice()), (giver, &[before.to_string()][..]), "{id}");
            assert_eq!(m.in_the_street(), id == chain[0], "{id}: only the first is found in the street");
            before = id;
            known.insert(id);
        }
    }
    let mut before = "quay-credit-job";
    for id in HOUSE.into_iter().chain(WAGES) {
        let m = &all[id];
        assert_eq!((m.giver.as_str(), m.after[0].as_str(), m.in_the_street()), ("Philippa Crane", before, false), "{id}");
        before = id;
        known.insert(id);
    }
    let side: BTreeSet<&str> = all.values().filter(|m| m.side.is_some()).map(|m| m.id.as_str()).collect();
    assert_eq!((side.len(), &side), (25, &known));
}

#[test]
fn the_main_story_waits_for_no_side_story() {
    let all = missions();
    let side = |id: &str| all.get(id).is_some_and(|m| m.side.is_some());
    for m in all.values().filter(|m| m.side.is_none()) {
        assert!(!m.after.iter().flat_map(|a| a.split('|')).any(side), "{}", m.id);
        assert!(!m.next.as_deref().is_some_and(side), "{}", m.id);
        let tags = m.goals.iter().flat_map(|g| g.conditions()).filter_map(|c| c.trim_start_matches('!').split_once('/'));
        assert!(!tags.map(|(id, _)| id).any(side), "{}", m.id);
    }
}

#[test]
fn whoever_waits_in_the_street_can_be_heard_and_reached() {
    let map = map::small();
    let mut places: Vec<Vec2> = Vec::new();
    for m in missions().values().filter(|m| m.in_the_street()) {
        let side = m.side.as_ref().unwrap();
        let actor = &m.people[side.who.as_ref().unwrap()];
        let (start, at) = (m.start.at(&map).unwrap(), actor.at.as_ref().unwrap().at(&map).unwrap());
        assert!((1.5..5.0).contains(&start.distance(at)), "{}: beside the ring, not in it", m.id);
        assert!(places.iter().all(|p| p.distance(at) > 130.0), "{}: one at a time", m.id);
        places.push(at);
        assert!(
            !side.hails.is_empty() && side.hails.iter().all(|l| l.starts_with(&format!("{}: ", actor.name)) && l.len() < 85),
            "{}",
            m.id
        );
        let (station, text) = side.radio.iter().next().expect("a word on the radio");
        assert!(STATIONS.contains(&station.as_str()) && side.radio.len() == 1 && text.len() < 160, "{}", m.id);
        // The mission begins with a talk with them, right there.
        assert!(matches!(&m.goals[0].what, What::Talk { with, .. } if with.first() == side.who.as_ref()), "{}", m.id);
    }
    assert_eq!(places.len(), 5);
}

#[test]
fn every_stranger_ends_as_the_player_decides_and_the_kinder_end_pays_less() {
    let all = missions();
    for (id, richer, kinder) in ENDS {
        let m = &all[id];
        let end = |tag: &str| play(m, &[], row_of(m, tag), false);
        let ((rich, more), (kind, less)) = (end(richer), end(kinder));
        assert!(more >= less + 100, "{id}: {more} and {less}");
        assert_ne!(rich.last(), kind.last(), "{id}: another last scene");
        let news: Vec<_> = m.picks().map(|p| &p.news).collect();
        assert!(news.len() == 2 && news.iter().all(|n| !n.is_empty()) && news[0] != news[1], "{id}: the radio tells which");
        assert!(news.iter().flat_map(|n| n.keys()).all(|s| STATIONS.contains(&s.as_str())), "{id}");
    }
}

/// The choices of three preparations, each as its place in the list.
fn plans(first: [&str; 2], second: [&str; 2], third: [&str; 2]) -> Vec<([usize; 3], Vec<String>)> {
    (0..8)
        .map(|n| [n & 1, (n >> 1) & 1, n >> 2])
        .map(|n| (n, [first[n[0]], second[n[1]], third[n[2]]].map(String::from).to_vec()))
        .collect()
}

#[test]
fn the_show_home_goes_as_it_was_prepared() {
    let all = missions();
    let m = &all["house-contents"];
    let ways = plans(
        ["contents-insured/front", "contents-insured/garden"],
        ["hired-hands/bastian", "hired-hands/ines"],
        ["the-way-home/road", "the-way-home/water"],
    );
    for ([way_in, crew, way_out], before) in ways {
        for (row, seen) in [(0, false), (1, false), (0, true), (1, true)] {
            let (goals, pay) = play(m, &before, row, seen);
            let has = |n: usize| goals.contains(&n);
            let why = format!("{before:?}, row {row}, seen {seen}: {goals:?}");
            assert_eq!(
                [has(1), has(2), has(3), has(4), has(5)],
                [way_in == 0, way_in == 0, way_in == 0, way_in == 1, way_in == 0],
                "{why}"
            );
            assert_eq!([has(6), has(7), has(8), has(9)], [crew == 0, crew == 0, crew == 0 && row == 0, crew == 1], "{why}");
            assert_eq!([has(10), has(12), has(13), has(15)], [seen, way_out == 0, way_out == 0, way_out == 1], "{why}");
            let sideboard = if crew == 0 && row == 0 { 900 } else { 0 };
            // By the front door the alarm goes in any case: nothing for being quiet.
            let quiet = if way_in == 1 && !seen { 500 } else { 0 };
            assert_eq!(pay, 3300 + sideboard + quiet, "{why}");
        }
    }
}

#[test]
fn the_wages_go_as_they_were_prepared() {
    let all = missions();
    let m = &all["dead-weight"];
    let ways = plans(
        ["flight-plan/road", "flight-plan/apron"],
        ["second-chair/gus", "second-chair/dot"],
        ["soft-landing/air", "soft-landing/road"],
    );
    for ([way_in, crew, way_out], before) in ways {
        for (row, alarm) in [(0, false), (1, false), (0, true), (1, true)] {
            let (goals, pay) = play(m, &before, row, alarm);
            let has = |n: usize| goals.contains(&n);
            // Only on the apron does anybody watch.
            let seen = alarm && way_in == 1;
            let why = format!("{before:?}, row {row}, seen {seen}: {goals:?}");
            assert_eq!([has(1), has(2), has(3), has(10)], [way_in == 0, way_in == 0, way_in == 1, seen], "{why}");
            assert_eq!([has(4), has(5), has(6)], [crew == 0; 3], "{why}");
            assert_eq!([has(7), has(8), has(9)], [crew == 1, crew == 1, crew == 1 && row == 0], "{why}");
            assert_eq!([has(12), has(14)], [way_out == 0, way_out == 1], "{why}");
            let lost_bag = if crew == 1 && row == 1 { 700 } else { 0 };
            let quiet = if way_in == 1 && !seen { 500 } else { 0 };
            assert_eq!(pay, 3900 - lost_bag + quiet, "{why}");
        }
    }
}

#[test]
fn a_preparation_costs_what_it_makes_easier() {
    let all = missions();
    let pay = |id: &str, tag: &str| {
        let m = &all[id];
        play(m, &[], row_of(m, tag), false).1
    };
    assert_eq!(pay("contents-insured", "garden") - pay("contents-insured", "front"), 500);
    assert_eq!(pay("hired-hands", "bastian") - pay("hired-hands", "ines"), 350);
    assert_eq!(pay("flight-plan", "apron") - pay("flight-plan", "road"), 500);
    assert_eq!(pay("second-chair", "gus") - pay("second-chair", "dot"), 400);
    assert_eq!(pay("the-way-home", "road"), pay("the-way-home", "water"));
    assert_eq!(pay("soft-landing", "air"), pay("soft-landing", "road"));
}

/// Whether somebody or a car of the mission has a part from this goal on, whatever was chosen before it.
fn has_part(m: &Mission, id: &str, goal: usize) -> bool {
    let chosen: Vec<String> =
        m.goals.iter().flat_map(|g| g.conditions()).filter(|c| !c.starts_with('!') && *c != SEEN).map(String::from).collect();
    [chosen, Vec::new()].into_iter().any(|tags| {
        let mut run = Run::new(Arc::new(m.clone()), &made_up(m), tags).expect("all places");
        run.goal = goal;
        run.needs_person(id)
    })
}

/// Whoever has no part walks off at the next goal: at once, or in the middle of what they say.
#[test]
fn nobody_comes_for_nothing_or_leaves_while_they_speak() {
    let plain = |name: &str| {
        let name = name.to_lowercase();
        name.strip_prefix("the ").or(name.strip_prefix("a ")).unwrap_or(&name).to_string()
    };
    let mut wrong = Vec::new();
    for m in missions().values().filter(|m| m.side.is_some()) {
        let idle = m.people.iter().filter(|(id, p)| !has_part(m, id, p.from));
        wrong.extend(idle.map(|(id, _)| format!("{}: {id} comes for nothing", m.id)));
        for (n, g) in m.goals.iter().enumerate() {
            let What::Talk { lines, .. } = &g.what else { continue };
            if g.text.starts_with("Call ") {
                continue;
            }
            let speakers: BTreeSet<String> = lines.iter().filter_map(|l| l.split_once(": ")).map(|l| plain(l.0)).collect();
            for who in speakers {
                let mut there = m.people.iter().filter(|(_, p)| plain(&p.name) == who && p.from <= n).peekable();
                if there.peek().is_some() && !there.any(|(id, _)| has_part(m, id, n)) {
                    wrong.push(format!("{}: {who} speaks in goal {} and leaves", m.id, n + 1));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Nobody has lost whom they are to follow before the first step.
#[test]
fn whoever_is_to_be_followed_is_in_sight_at_the_start() {
    let mut walks = 0;
    for (id, m) in missions() {
        for (n, g) in m.goals.iter().enumerate() {
            let What::Shadow { who, far, .. } = &g.what else { continue };
            let last = m.goals[..n].iter().rev().find_map(|g| match &g.what {
                What::Talk { with, .. } => with.first().and_then(|w| m.people[w].at.as_ref()),
                What::Go { to, .. } | What::Deliver { to, .. } | What::Lead { to, .. } | What::Take { at: to, .. } => Some(to),
                _ => None,
            });
            let (Some(Place::Point(from)), Some(Place::Point(at))) = (last, &m.people[who].at) else { continue };
            let off = Vec2::from(*from).distance(Vec2::from(*at));
            assert!(off <= *far, "{id}, goal {}: {off} m away, and {far} is too far", n + 1);
            walks += 1;
        }
    }
    assert!(walks >= 3, "{walks}");
}

/// Against the table of `docs/ECONOMY.md`: worth the way, and no better than the story.
#[test]
fn side_stories_pay_no_better_than_the_story() {
    let all = missions();
    let most = |id: &str| all[id].pays + all[id].quiet + all[id].picks().map(|p| p.pays).max().unwrap_or(0).max(0);
    for (_, _, chain) in STRANGERS {
        assert!(chain.iter().all(|id| (300..=1500).contains(&most(id))), "{chain:?}");
        assert!(all[chain[0]].pays < all[chain[chain.len() - 1]].pays, "{chain:?}: the last pays best");
    }
    for robbery in [HOUSE, WAGES] {
        let sum: i64 = robbery.iter().map(|id| most(id)).sum();
        assert!((4000..=5500).contains(&sum), "{robbery:?}: {sum}");
    }
}

#[test]
fn strangers_never_ring_and_side_stories_ring_last() {
    let all = missions();
    let done = |ids: &[&str]| ids.iter().map(|id| (id.to_string(), 1)).collect::<BTreeMap<_, _>>();
    let rings = |done: BTreeMap<String, u32>| {
        let facts = Facts { missions: Some(&all), done, ..Facts::default() };
        let mut phone = Phone::default();
        let mut order = Vec::new();
        // Everybody who rings, one after another, and none of them answered.
        for _ in 0..200 {
            if phone.ring(&facts, 26.0) {
                order.extend(phone.call.as_ref().map(|c| c.id.clone()));
            }
        }
        order
    };
    let mains: Vec<&str> = all.values().filter(|m| m.side.is_none()).map(|m| m.id.as_str()).collect();
    let order = rings(done(&mains));
    assert_eq!(order.iter().filter(|id| all[*id].side.is_some()).collect::<Vec<_>>(), ["contents-insured"], "{order:?}");
    // With the story still open, its givers come first.
    let mut met = done(&["high-water", "quay-credit-job"]);
    met.insert("nothing-to-keep".into(), 1);
    let order = rings(met);
    let first_side = order.iter().position(|id| all[id].side.is_some() && !all[id].again).expect("side stories ring too");
    let last_main = order.iter().rposition(|id| all[id].side.is_none() && !all[id].again).expect("the story rings");
    assert!(last_main < first_side, "{order:?}");
    assert!(order.contains(&"second-hand-brass".to_string()) && !order.contains(&"nothing-to-keep".to_string()));
}

#[test]
fn a_stranger_who_cannot_stand_there_is_an_error() {
    let file = |side: &str, person: &str| {
        Mission::parse(&format!(
            r#"{{"id":"a","name":"A","giver":"Ada Bell","giver_seed":1,"about":"Work.","pays":100,"start":[0,0],"side":{side},
            "people":{{"ada":{{"name":"Ada","seed":1,"does":"waits"{person}}}}},"goals":[{{"goal":"talk","with":["ada"],"lines":["Ada: One."],"text":"Go."}}]}}"#
        ))
    };
    let here = r#","at":[0,3]"#;
    let fine = file(r#"{"who":"ada","hails":["Ada: You!"],"radio":{"low-tide":"Hm."}}"#, here).unwrap();
    assert!(fine.in_the_street() && fine.side.is_some_and(|s| s.hails.len() == 1 && s.radio.len() == 1));
    assert!(!file("{}", here).unwrap().in_the_street(), "a side story whose giver rings");
    for (side, person) in [
        (r#"{"who":"bo"}"#, here),
        (r#"{"who":"ada","hails":["You!"]}"#, here),
        (r#"{"who":"ada","shouts":[]}"#, here),
        (r#"{"who":"ada"}"#, ""),
        (r#"{"who":"ada"}"#, r#","at":[0,3],"from":1"#),
    ] {
        assert!(file(side, person).is_err(), "{side} {person}");
    }
}
