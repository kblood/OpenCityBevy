//! The mission files themselves: each is played by a scripted player in a made-up world, and its places are looked up in the city.

use crate::{
    emergency, map,
    map::{Anchor, Map, heading},
    mission::{Mission, Place, What},
    race::{Course, Race},
    run::*,
    taxi,
};
use glam::Vec2;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/missions")
}
fn missions() -> BTreeMap<String, Mission> {
    Mission::read_all(&assets()).expect("mission files")
}
fn jobs() -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(assets().join("work/jobs.json")).unwrap()).unwrap()
}

/// Streets of the small town, and every named place somewhere far from the next.
fn made_up(mission: &Mission) -> Map {
    let mut map = map::small();
    for (n, (_, place, _)) in mission.places().into_iter().enumerate() {
        if let Place::Named(name) = place {
            let position = [150.0 * n as f32, 0.0, 700.0];
            map.anchors.insert(name.clone(), Anchor { name: name.clone(), kind: "walk".into(), position, yaw: 0.0 });
        }
    }
    map
}

/// A world with a player who does what each goal asks.
struct World {
    map: Map,
    run: Run,
    s: Sight,
    goals: Vec<usize>,
    /// Which row of every choice, and whether whoever is on watch hears them.
    way: Way,
}
type Way = (usize, bool);
const WAYS: [Way; 4] = [(0, false), (1, false), (0, true), (1, true)];
impl World {
    fn new(mission: &Mission, way: Way) -> World {
        let map = made_up(mission);
        let run = Run::new(Arc::new(mission.clone()), &map, []).expect("all places");
        // Not in the ring itself: a first goal at the giver's feet would be over at once.
        let at = mission.start.at(&map).unwrap() + Vec2::Y * 30.0;
        World { map, run, s: Sight { dt: 0.25, at, ..Sight::default() }, goals: Vec::new(), way }
    }

    fn step(&mut self) -> Vec<Event> {
        let events = self.run.step(&self.s);
        self.hear(&events);
        events
    }
    /// The cast comes, and the police.
    fn hear(&mut self, events: &[Event]) {
        for event in events {
            match event {
                Event::Goal(n) => {
                    self.goals.push(*n);
                    self.cast(*n);
                }
                Event::Stars(n) => self.s.stars = *n,
                _ => {}
            }
        }
    }
    fn cast(&mut self, goal: usize) {
        let m = self.run.mission.clone();
        let from_afar = self.s.at + Vec2::new(60.0, 0.0);
        for (id, c) in m.cars.iter().filter(|(id, c)| c.from <= goal && self.run.needs_car(id)) {
            let at = c.at.as_ref().map_or(from_afar, |p| p.at(&self.map).unwrap());
            self.s.cars.entry(id.clone()).or_insert(SeenCar { at, yaw: c.yaw, shape: 1.0 });
        }
        for (id, p) in m.people.iter().filter(|(id, p)| p.from <= goal && self.run.needs_person(id)) {
            let at = p.at.as_ref().map_or(from_afar, |p| p.at(&self.map).unwrap());
            self.s.people.entry(id.clone()).or_insert(Seen { at, ..Seen::default() });
        }
    }

    /// Does what the present goal asks, a step's worth of it.
    fn play(&mut self) {
        let goal = self.run.now().clone();
        let spot = self.run.spots().first().copied().unwrap_or_default();
        self.s.chosen = matches!(goal.what, What::Choice { .. }).then_some(self.way.0);
        self.s.alarm = self.way.1 && !goal.secret && !goal.watchers.is_empty();
        match &goal.what {
            What::Go { car, .. } | What::Deliver { car, .. } => {
                if let Some(id) = car {
                    self.s.driving = Some(id.clone());
                    self.s.cars.get_mut(id).unwrap().at = spot;
                }
                self.s.at = spot;
            }
            What::Enter { car } => {
                self.s.at = self.s.cars[car].at;
                self.s.driving = Some(car.clone());
            }
            What::Follow { who, .. } => {
                self.s.people.get_mut(who).unwrap().at = spot;
                self.s.at = spot + Vec2::X * 3.0;
            }
            What::Chase { who, .. } => self.s.at = self.s.people[who].at,
            What::Eliminate { who } | What::Protect { against: who, .. } => {
                who.iter().for_each(|id| self.s.people.get_mut(id).unwrap().dead = true);
            }
            What::Escape { from, .. } => {
                self.s.at = spot;
                self.s.people.get_mut(from).unwrap().at = spot + Vec2::X * 400.0;
            }
            What::LoseWanted { .. } => self.s.stars = 0,
            What::Collect { .. } => {
                let next = (0..self.run.spots().len()).find(|n| !self.run.is_taken(*n));
                self.s.at = next.map_or(self.s.at, |n| self.run.spots()[n]);
            }
            What::Survive { .. } | What::Choice { .. } => {}
            What::Talk { with, .. } => {
                let who = with.first().map(|id| self.s.people[id].at);
                self.s.at = who.or(self.run.spots().first().copied()).unwrap_or(self.s.at);
            }
            What::Shadow { who, .. } => {
                let end = *self.run.spots().last().unwrap();
                self.s.people.get_mut(who).unwrap().at = end;
                self.s.at = end + Vec2::X * 20.0;
            }
            What::Take { .. } => self.s.at = spot,
        }
    }
    /// Plays on until this goal starts, or the mission is over.
    fn play_to(&mut self, goal: usize) {
        self.step();
        for _ in 0..4000 {
            if self.run.state != State::Playing || self.run.goal >= goal {
                return;
            }
            self.play();
            self.step();
        }
        panic!("{}: goal {} does not end: {:?}", self.run.mission.id, self.run.goal + 1, self.run.now());
    }
    fn failed(&mut self, seconds: f32) -> Option<String> {
        for _ in 0..(seconds / self.s.dt) as usize {
            self.step();
            if let State::Failed(why) = &self.run.state {
                return Some(why.clone());
            }
        }
        None
    }
}

#[test]
fn every_mission_can_be_won() {
    for (id, mission) in missions() {
        let mut played = BTreeSet::new();
        for way in WAYS {
            let mut world = World::new(&mission, way);
            world.play_to(usize::MAX);
            assert_eq!(world.run.state, State::Won, "{id}");
            assert!(world.goals.is_sorted(), "{id}");
            played.extend(world.goals);
            let run = &world.run;
            assert!(mission.people.keys().all(|p| !run.needs_person(p)) && mission.cars.keys().all(|c| !run.needs_car(c)), "{id}");
        }
        assert_eq!(played.len(), mission.goals.len(), "{id}: only {played:?} can come");
    }
}

/// Every goal of every mission, lost in every way it can be, and won after a retry from that same goal.
#[test]
fn every_goal_can_be_lost_and_tried_again() {
    type Loss = (String, f32, Box<dyn Fn(&mut World)>);
    for (id, mission) in missions() {
        for (n, goal) in mission.goals.iter().enumerate() {
            let mut losses: Vec<Loss> =
                vec![(HOSPITAL.into(), 1.0, Box::new(|w| w.s.down = true)), (ARRESTED.into(), 1.0, Box::new(|w| w.s.arrested = true))];
            if let Some(limit) = goal.limit {
                // Dawdling near by: too far off would be another loss.
                losses.push((TIME.into(), limit + 1.0, Box::new(|w| w.s.at -= Vec2::splat(20.0))));
            }
            if let What::Go { car: Some(car), .. } | What::Deliver { car: Some(car), .. } | What::Enter { car } = &goal.what {
                let id = car.clone();
                losses.push((LOST_CAR.into(), 1.0, Box::new(move |w| w.s.cars.get_mut(&id).unwrap().shape = 0.0)));
                let id = car.clone();
                losses.push((LOST_CAR.into(), 8.0, Box::new(move |w| w.s.cars.retain(|car, _| *car != id))));
            }
            if let Some((car, least)) = goal.shape.clone() {
                let why = format!("{} took too much damage.", capital(&mission.cars[&car].name));
                losses.push((why, 1.0, Box::new(move |w| w.s.cars.get_mut(&car).unwrap().shape = least - 0.01)));
            }
            let mut friends = goal.needs.clone();
            match &goal.what {
                What::Follow { who, .. } | What::Protect { who, .. } | What::Shadow { who, .. } => friends.push(who.clone()),
                What::Talk { with, .. } => friends.extend(with.iter().cloned()),
                _ => {}
            }
            if let What::Shadow { who, .. } = &goal.what {
                let why = format!("You lost {}.", capital(&mission.people[who].name));
                losses.push((why, 10.0, Box::new(|w| w.s.at = Vec2::new(-900.0, -900.0))));
            }
            let looks = if let What::Shadow { who, .. } = &goal.what { Some(who) } else { goal.watchers.first().filter(|_| goal.secret) };
            if let Some(who) = looks.cloned() {
                let why = format!("{} saw you.", capital(&mission.people[&who].name));
                let lose = move |w: &mut World| {
                    let person = w.s.people.get_mut(&who).unwrap();
                    (person.yaw, person.clear) = (0.0, true);
                    w.s.at = person.at + Vec2::Y * 3.0;
                };
                losses.push((why, 2.0, Box::new(lose)));
            }
            for who in friends {
                let why = format!("{} is dead.", capital(&mission.people[&who].name));
                losses.push((why, 1.0, Box::new(move |w| w.s.people.get_mut(&who).unwrap().dead = true)));
            }
            if let What::Chase { who, .. } = &goal.what {
                let why = format!("{} got away.", capital(&mission.people[who].name));
                losses.push((why, 10.0, Box::new(|w| w.s.at = Vec2::new(-900.0, -900.0))));
            }

            for (why, seconds, lose) in losses {
                let to_it = |way: &Way| {
                    let mut world = World::new(&mission, *way);
                    world.play_to(n);
                    (world.run.goal == n && world.run.state == State::Playing).then_some(world)
                };
                let mut world = WAYS.iter().find_map(to_it).unwrap_or_else(|| panic!("{id}: no way to goal {}", n + 1));
                let check = world.run.check.clone();
                lose(&mut world);
                assert_eq!(world.failed(seconds), Some(why.clone()), "{id}, goal {}", n + 1);
                assert!(world.step().is_empty(), "a lost mission stands still");

                // As the plugin does: the player goes back, everybody else comes anew.
                world.s = Sight { dt: 0.25, at: check.at, yaw: check.yaw, driving: check.driving, ..Sight::default() };
                world.cast(n);
                world.goals.clear();
                let sight = world.s.clone();
                let events = world.run.retry(&sight);
                assert!(events.contains(&Event::Goal(n)), "{id}: {events:?}");
                world.hear(&events);
                world.play_to(usize::MAX);
                assert_eq!(world.run.state, State::Won, "{id}, again from goal {} after {why:?}", n + 1);
                assert_eq!(world.goals[0], n);
            }
        }
    }
}

#[test]
fn too_far_away_is_a_warning_before_it_is_the_end() {
    let all = missions();
    let mission = all.values().find(|m| m.goals.iter().any(|g| matches!(g.what, What::Follow { .. }))).expect("one with a walk");
    let n = mission.goals.iter().position(|g| matches!(g.what, What::Follow { .. })).unwrap();
    let mut world = World::new(mission, WAYS[0]);
    world.play_to(n);
    let near = world.s.at;
    world.s.at += Vec2::X * 300.0;
    assert_eq!(world.failed(6.0), None);
    assert!(world.run.warning.as_ref().is_some_and(|w| w.contains("catch up")), "{:?}", world.run.warning);
    world.s.at = near;
    world.step();
    assert_eq!(world.run.warning, None, "back in time");
    world.s.at += Vec2::X * 300.0;
    assert!(world.failed(9.0).is_some_and(|why| why.starts_with("You lost ")));
}

#[test]
fn what_was_chosen_and_seen_changes_the_goals_and_the_pay() {
    let mission = &missions()["courtesy-call"];
    let play = |way| {
        let mut world = World::new(mission, way);
        world.play_to(usize::MAX);
        let last = world.goals.pop().unwrap();
        (last, world.goals.contains(&3), mission.pay(0) + world.run.bonus())
    };
    assert_eq!(play((0, true)), (7, true, 500), "seen, and all of it given back");
    assert_eq!(play((1, false)), (8, false, 1050), "unseen, and kept");
}

#[test]
fn a_scene_waits_for_the_player_and_can_be_hurried() {
    let mut world = World::new(&missions()["courtesy-call"], WAYS[0]);
    let says = |events: Vec<Event>| events.iter().filter(|e| matches!(e, Event::Say(..))).count();
    let far: usize = (0..40).map(|_| says(world.step())).sum();
    assert_eq!((far, world.run.goal), (0, 0));
    world.s.at = world.s.people["odo"].at;
    let near: usize = (0..24).map(|_| says(world.step())).sum();
    assert_eq!((near, world.run.goal), (2, 0), "one line after the other");
    world.s.skip = true;
    world.step();
    world.step();
    assert_eq!(world.run.goal, 1);
}

#[test]
fn lines_fit_the_picture() {
    let long = "One short sentence. Then another one that goes on for quite a while, as people do. And a third, after which it is enough.";
    let split = parts(long);
    assert!(split.len() == 2 && split.iter().all(|p| p.chars().count() <= LINE), "{split:?}");
    assert_eq!(split.join(" "), long);
    let endless = "word ".repeat(40);
    assert!(parts(&endless).len() == 3 && parts(&endless).iter().all(|p| p.chars().count() <= LINE));
    for (id, m) in missions() {
        let scenes = m.goals.iter().flat_map(|g| if let What::Talk { lines, .. } = &g.what { lines.iter() } else { [].iter() });
        for line in m.goals.iter().flat_map(|g| &g.says).chain(scenes).chain(&m.call) {
            let (who, text) = line.split_once(": ").unwrap_or_else(|| panic!("{id}: nobody says {line:?}"));
            assert!(!who.is_empty() && text.chars().count() <= LINE, "{id}: too long: {line}");
        }
        assert!(m.call.len() <= 6, "{id}: more than the HUD keeps");
    }
}

/// A mistyped key of a goal would be ignored silently; and nobody's work may wait for itself.
#[test]
fn the_files_say_nothing_unknown_and_all_can_be_reached() {
    let known = "goal text says limit shape needs stars stars_again to radius car who hold seconds from hint at against \
        with lines far thing hideout ask picks watchers secret when gives";
    let known: BTreeSet<&str> = known.split(' ').collect();
    for id in missions().keys() {
        let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(assets().join(format!("{id}.json"))).unwrap()).unwrap();
        for goal in file["goals"].as_array().unwrap() {
            let odd: Vec<_> = goal.as_object().unwrap().keys().filter(|k| !known.contains(k.as_str())).collect();
            assert!(odd.is_empty(), "{id}: {odd:?}");
        }
    }
    let all = missions();
    let mut done = BTreeMap::new();
    for _ in 0..all.len() {
        let open: Vec<_> = all.values().filter(|m| m.open(&done)).map(|m| m.id.clone()).collect();
        done.extend(open.into_iter().map(|id| (id, 1)));
    }
    assert_eq!(done.len(), all.len(), "only {done:?} can be reached");
    assert!(
        Mission::parse(
            r#"{"id":"x","name":"X","giver":"A","giver_seed":1,"about":"","pays":1,"start":[0,0],
        "goals":[{"goal":"eliminate","who":["nobody"],"text":"Go."}]}"#
        )
        .is_err_and(|e| e.contains("nobody is called nobody"))
    );
}

/// Needs the exported city, which is not in the repository: `OC_CITY`, or `assets/imported/city-export`.
#[test]
fn every_place_exists_and_can_be_reached() {
    let folder = std::env::var_os("OC_CITY").map_or(assets().join("../imported/city-export"), PathBuf::from);
    if !folder.join("anchors.json").is_file() {
        eprintln!("skipped: no city at {}", folder.display());
        return;
    }
    let map = Map::read(&folder).unwrap();
    let city = oc_city::export::City::read(&folder).unwrap();
    let solids = oc_city::collide::World::from_city(&city);
    let mut wrong = Vec::new();
    let mut check = |what: String, found: Result<(), String>| wrong.extend(found.err().map(|why| format!("{what}: {why}")));

    for (id, m) in missions() {
        let start = m.start.at(&map).unwrap_or_default();
        for (what, place, car) in m.places() {
            let Some(p) = place.at(&map) else {
                check(format!("{id}, {what}"), Err(format!("no anchor {place:?}")));
                continue;
            };
            let there = if car { map.by_car(&solids, p) } else { map.on_foot(&solids, p) };
            check(format!("{id}, {what} at {p}"), there);
            let way = map.nearest_lane(start, None).zip(map.nearest_lane(p, None)).and_then(|(a, b)| map.road(a, b));
            check(format!("{id}, {what} at {p}"), way.map(drop).ok_or("no road from the start".into()));
        }
        for (car, c) in m.cars.iter().filter(|(_, c)| c.at.is_some()) {
            check(format!("{id}, {car} stands"), map::fits(&solids, c.at.as_ref().unwrap().at(&map).unwrap_or_default(), c.yaw));
        }
    }
    let jobs = jobs();
    let named =
        jobs["cab"]["stops"].as_array().unwrap().iter().map(|s| &s[1]).chain(jobs["depots"].as_array().unwrap().iter().map(|d| &d["at"]));
    for name in named.map(|n| n.as_str().unwrap()) {
        let place = map.anchors.get(name).ok_or("no such anchor".to_string());
        check(format!("work at {name}"), place.and_then(|a| map.by_car(&solids, map.nearest_lane(a.at(), None).ok_or("no lane")?.at)));
    }
    for course in serde_json::from_value::<Vec<Course>>(jobs["races"].clone()).unwrap() {
        let name = course.name.clone();
        let Some(race) = Race::new(course, &map) else {
            check(name, Err("no such lane".into()));
            continue;
        };
        let stands = [race.grid, race.stand(0), race.stand(1)].into_iter().chain((0..4).map(|n| race.gate_at(n)));
        for p in stands {
            check(format!("{name} at {p}"), map::fits(&solids, p, heading(race.way)));
        }
    }
    let fares = taxi::fares(&map);
    let calls = emergency::sites(&map, map.anchors["hospital-1"].at());
    assert!(fares.len() >= 6 && calls.len() >= 4, "{} fares, {} calls", fares.len(), calls.len());
    for p in fares.iter().flat_map(|f| [f.pickup, f.drop]).chain(calls) {
        check(format!("work at {p}"), map.by_car(&solids, p));
    }
    for f in &fares {
        check(format!("a fare waits at {}", f.hailer), map.on_foot(&solids, f.hailer));
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
