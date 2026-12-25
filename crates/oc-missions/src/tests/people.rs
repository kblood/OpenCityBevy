//! What the people of `docs/PEOPLE.md` ask for: found by talking to them, never in the way of anything else, and never without whoever
//! speaks.

use super::*;
use crate::mission::Goal;

#[test]
fn the_lighthouse_goals_only_advance_from_the_gallery() {
    let catalogue = asked();
    for id in ["fog-duty", "a-hundred-and-nine-steps"] {
        let mission = &catalogue[id];
        let take = mission.goals.iter().position(|g| matches!(g.what, What::Take { .. })).unwrap();
        let mut world = World::new(mission, WAYS[0]);
        world.play_to(take);
        assert_eq!(world.run.goal, take);
        world.s.at = world.run.spots()[0];
        world.s.height = 2.6;
        assert_eq!(world.failed(20.0), None);
        assert_eq!(world.run.goal, take, "{id}: at the foot of the tower");

        world.s.height = 22.85;
        for _ in 0..80 {
            world.step();
            if world.run.goal != take {
                break;
            }
        }
        assert_eq!(world.run.goal, take + 1, "{id}: on the gallery");
    }
}

#[test]
fn lesson_one_keeps_and_checks_the_school_hatchback_after_the_player_boards() {
    let catalogue = asked();
    let mut world = World::new(&catalogue["lesson-one"], WAYS[0]);
    world.play_to(2);
    assert_eq!(world.run.goal, 2);
    assert!(world.run.needs_car("hatch"), "keep the hatchback for the driving lesson and its retries");
    world.s.cars.remove("hatch");
    assert_eq!(world.failed(8.0).as_deref(), Some(LOST_CAR));

    world.run.rewind();
    world.cast(world.run.goal);
    world.run.retry(&world.s.clone());
    world.s.cars.get_mut("hatch").unwrap().shape = 0.7;
    assert_eq!(world.failed(1.0).as_deref(), Some("The school hatchback took too much damage."));
}

fn asked() -> BTreeMap<String, Mission> {
    missions().into_iter().filter(|(_, m)| m.asked_by.is_some()).collect()
}
fn seconds(goal: &Goal) -> f32 {
    match &goal.what {
        What::Protect { seconds, .. } | What::Survive { seconds } => *seconds,
        _ => 0.0,
    }
}

/// The last word of a name, so that "the man with the notebook" is found as "Man with the notebook".
fn same(name: &str, speaker: &str) -> bool {
    let words = |t: &str| t.to_lowercase().split(' ').filter(|w| *w != "the").map(String::from).collect::<Vec<_>>();
    words(name) == words(speaker)
}

#[test]
fn whoever_asks_begins_it_with_a_talk_where_they_stand() {
    for (id, m) in asked() {
        let who = m.asked_by.as_ref().unwrap();
        let p = &m.people[who];
        assert!(m.giver.starts_with(&p.name) && m.giver_seed == p.seed, "{id}: another {}", p.name);
        assert!(matches!(&m.goals[0].what, What::Talk { with, .. } if with[..] == [who.clone()]), "{id}");
        let (Some(Place::Point(at)), Place::Point(start)) = (&p.at, &m.start) else { panic!("{id}: numbers, please") };
        assert!((1.5..5.0).contains(&Vec2::from(*at).distance(Vec2::from(*start))), "{id}: beside them, not in them");
        assert!(m.call.is_empty() && m.side.is_none() && !m.again && m.next.is_none() && m.hideout.is_none(), "{id}");
        assert!(m.goals.iter().all(|g| g.stars == 0 && g.stars_again == 0 && !g.called_off), "{id}: the police are left alone");
        // Whoever stands for the same person looks the same.
        for q in m.people.values() {
            assert!(q.name != p.name || q.seed == p.seed, "{id}: two faces of {}", p.name);
        }
    }
}

#[test]
fn nothing_of_the_story_waits_for_them_and_they_wait_for_nothing_of_the_story() {
    let ours = asked();
    for (id, m) in missions() {
        let after = m.after.iter().flat_map(|a| a.split('|'));
        let tags = m.goals.iter().flat_map(|g| g.conditions()).map(|c| c.trim_start_matches('!')).filter(|c| c.contains('/'));
        for other in after.chain(tags) {
            let other = other.split('/').next().unwrap();
            assert_eq!(ours.contains_key(other), ours.contains_key(&id), "{id} and {other}");
        }
    }
}

/// Everybody who speaks in a scene stands there, and whoever calls out during a goal is somebody in the file or on the phone.
#[test]
fn every_speaker_is_there() {
    let mut wrong = Vec::new();
    for (id, m) in asked() {
        for (n, g) in m.goals.iter().enumerate() {
            let named = |speaker: &str, who: &str| same(&m.people[who].name, speaker);
            for line in &g.says {
                let speaker = line.split_once(": ").unwrap().0;
                if speaker != "Remy" && !m.people.keys().any(|p| named(speaker, p)) {
                    wrong.push(format!("{id}, goal {}: who is {speaker}?", n + 1));
                }
            }
            let What::Talk { with, lines, .. } = &g.what else { continue };
            let call = with.is_empty();
            if call != g.text.starts_with("Call ") {
                wrong.push(format!("{id}, goal {}: a scene, or a call?", n + 1));
            }
            let said: BTreeSet<&str> = lines.iter().map(|l| l.split_once(": ").unwrap().0).collect();
            for speaker in said.iter().filter(|s| **s != "Remy") {
                let there = if call { m.people.keys().any(|p| named(speaker, p)) } else { with.iter().any(|p| named(speaker, p)) };
                if !there {
                    wrong.push(format!("{id}, goal {}: {speaker} speaks and is not there", n + 1));
                }
            }
            for silent in with.iter().filter(|w| !said.iter().any(|s| named(s, w))) {
                wrong.push(format!("{id}, goal {}: {silent} says nothing", n + 1));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Both sides of every choice lead somewhere else, say so on the radio, and the one that pays more is not free of a price.
#[test]
fn both_sides_of_every_choice_are_played_to_their_own_end() {
    let mut choices = 0;
    for (id, m) in asked() {
        let picks: Vec<_> = m.picks().collect();
        if picks.is_empty() {
            continue;
        }
        choices += 1;
        assert_eq!(picks.len(), 2, "{id}");
        let ends = [0, 1].map(|row| {
            let mut world = World::new(&m, (row, false, 0));
            world.play_to(usize::MAX);
            assert_eq!(world.run.state, State::Won, "{id}");
            assert!(world.run.tags.contains(&picks[row].tag), "{id}");
            world.goals
        });
        assert_ne!(ends[0].last(), ends[1].last(), "{id}: another last scene");
        assert!(picks.iter().all(|p| !p.news.is_empty() && !p.note.is_empty() && p.pays >= 0), "{id}");
        assert_ne!(picks[0].news, picks[1].news, "{id}");
        assert!((0..=100).contains(&(picks[0].pays - picks[1].pays).abs()), "{id}");
    }
    assert!(choices >= 4, "{choices}");
}

/// The taxi brings $210 in ten minutes without any danger, and a quest takes three to eight. Whoever is shot at gets a little more.
#[test]
fn they_pay_less_than_the_taxi() {
    let all = asked();
    assert!(all.len() >= 12, "{}", all.len());
    for (id, m) in &all {
        let most = m.pays + m.picks().map(|p| p.pays).max().unwrap_or(0);
        let danger = m.goals.iter().any(|g| matches!(g.what, What::Protect { .. } | What::Eliminate { .. }) || g.level.is_some());
        assert!((50..=if danger { 250 } else { 200 }).contains(&most), "{id}: {most}");
        assert!((4..=12).contains(&m.goals.len()) && m.goals.iter().all(|g| seconds(g) <= 60.0), "{id}: {} goals", m.goals.len());
    }
    // They are not the same errand again and again: no kind of goal makes up more than a third beside talking.
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut sum = 0;
    for g in all.values().flat_map(|m| &m.goals).filter(|g| !matches!(g.what, What::Talk { .. })) {
        let kind = format!("{:?}", g.what);
        *kinds.entry(kind.split(' ').next().unwrap_or_default().into()).or_default() += 1;
        sum += 1;
    }
    assert!(kinds.len() >= 10 && kinds.values().all(|n| n * 3 <= sum), "{kinds:?}");
}

/// Nobody of the main story, no stranger and nobody else has the face or the name of one of them.
#[test]
fn nobody_shares_a_name_or_a_face() {
    let mut names: BTreeMap<String, u32> = BTreeMap::new();
    for (id, m) in missions() {
        for p in m.people.values().filter(|p| m.asked_by.is_some() || p.name.chars().next().is_some_and(char::is_uppercase)) {
            let seed = *names.entry(p.name.to_lowercase()).or_insert(p.seed);
            assert!(m.asked_by.is_none() || seed == p.seed, "{id}: another {}", p.name);
        }
    }
    let ours: Vec<(String, u32)> =
        asked().values().flat_map(|m| m.people.values().map(|p| (p.name.clone(), p.seed)).collect::<Vec<_>>()).collect();
    for (name, seed) in &ours {
        assert!(ours.iter().all(|(n, s)| (n == name) == (s == seed)), "{name} and somebody else have one face");
    }
}

/// Where a goal is reached on the way, and from how far.
fn stops(what: &What) -> Option<(Vec<&Place>, f32)> {
    match what {
        What::Go { to, radius, .. } | What::Deliver { to, radius, .. } | What::Lead { to, radius, .. } => Some((vec![to], *radius)),
        What::Take { at, radius, .. } => Some((vec![at], *radius)),
        What::Collect { at, radius, .. } => Some((at.iter().collect(), *radius)),
        _ => None,
    }
}

/// The lanes on both sides of the street from which a place is reached.
fn sides(map: &Map, p: Vec2, radius: f32) -> Vec<map::Spot> {
    let near = map.nearest_lane(p, None).expect("a lane");
    let across = map.nearest_lane(p, Some(heading(-near.way)));
    let across = across.filter(|s| s.lane != near.lane && s.off < radius.max(near.off + 8.0));
    std::iter::once(near).chain(across).collect()
}

/// Nobody has to break the law: the way over the lanes at 8 m/s, and 15 s more. Only a race may ask for more than that, and then its
/// text says that it is one, and so may the drill in Getaway Arithmetic, where Remy measures what the police need. At sea the way is
/// straight, and what is close by is walked to.
#[test]
fn a_careful_driver_has_time_enough() {
    let Some(folder) = exported() else { return };
    let map = Map::read(&folder).unwrap();
    let (mut wrong, mut timed) = (Vec::new(), 0);
    for (id, m) in missions() {
        let mut at = m.start.at(&map).unwrap();
        let (mut from, mut afloat) = (sides(&map, at, 8.0), false);
        for (n, g) in m.goals.iter().enumerate() {
            if let What::Enter { car } = &g.what {
                let car = &m.cars[car];
                at = car.at.as_ref().and_then(|p| p.at(&map)).unwrap_or(at);
                (from, afloat) = (map.nearest_lane(at, Some(car.yaw)).into_iter().collect(), sea::is_boat(&car.model));
                continue;
            }
            let Some((places, radius)) = stops(&g.what) else { continue };
            // A place in a hideout is not on the map, and no such goal has a limit.
            let places: Option<Vec<Vec2>> = places.into_iter().map(|p| p.at(&map)).collect();
            let Some(places) = places else {
                assert!(g.limit.is_none(), "{id}, goal {}: how far is that?", n + 1);
                continue;
            };
            let last = places[places.len() - 1];
            let straight = map::length(&std::iter::once(at).chain(places.iter().copied()).collect::<Vec<_>>());
            at = last;
            let metres = if afloat || straight < 60.0 {
                from = sides(&map, last, radius);
                straight
            } else {
                // The shortest way to each side of the street, from stop to stop.
                let mut ways: Vec<(f32, map::Spot)> = from.iter().map(|s| (0.0, *s)).collect();
                for p in places {
                    let shortest = |to: map::Spot| {
                        let all = ways.iter().filter_map(|(before, s)| Some(before + map::length(&map.road(*s, to)?)));
                        all.min_by(f32::total_cmp).map(|metres| (metres, to))
                    };
                    ways = sides(&map, p, radius).into_iter().filter_map(shortest).collect();
                }
                let Some((metres, end)) = ways.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)) else {
                    assert!(g.limit.is_none(), "{id}, goal {}: no road goes there", n + 1);
                    from = sides(&map, last, radius);
                    continue;
                };
                from = vec![end];
                metres
            };
            let Some(limit) = g.limit else { continue };
            timed += 1;
            let text = g.text.to_lowercase();
            let race = text.split(|c: char| !c.is_alphabetic()).any(|w| w == "race" || w == "beat") || id == "getaway-arithmetic";
            let fair = metres / 8.0 + 15.0;
            if limit < fair && !race {
                wrong.push(format!("{id}, goal {}: {metres:.0} m take {fair:.0} s, not {limit}", n + 1));
            }
        }
    }
    assert!(wrong.is_empty() && timed >= 25, "{timed} with a limit\n{}", wrong.join("\n"));
}
