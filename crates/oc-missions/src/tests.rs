//! The mission files themselves: each is played by a scripted player in a made-up world, and its places are looked up in the city.

use crate::{
    drive::{Pose, sail, sail_after},
    emergency, map,
    map::{Anchor, Map, heading},
    mission::{Goal, Ground, Mission, Place, What},
    race::{Course, Race},
    run::*,
    sea, taxi,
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
/// Which of the picks of earlier missions it was, too.
type Way = (usize, bool, usize);
const WAYS: [Way; 8] = [(0, false, 0), (1, false, 0), (0, true, 0), (1, true, 0), (0, false, 1), (1, false, 1), (0, true, 1), (1, true, 1)];
impl World {
    fn new(mission: &Mission, way: Way) -> World {
        let map = made_up(mission);
        // One tag of each earlier mission that matters here.
        let mut earlier: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for tag in mission.goals.iter().flat_map(|g| g.conditions()) {
            if let Some((other, _)) = tag.trim_start_matches('!').split_once('/') {
                earlier.entry(other).or_default().insert(tag);
            }
        }
        let chosen: Vec<String> = earlier.values().filter_map(|t| t.iter().nth(way.2.min(t.len() - 1))).map(|t| t.to_string()).collect();
        let run = Run::new(Arc::new(mission.clone()), &map, chosen).expect("all places");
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
        self.s.height = goal.level.map_or(0.0, |[low, high]| (low + high) / 2.0);
        self.s.looking = matches!(goal.what, What::Look { .. });
        // The guards of a hideout raise the alarm too.
        let guarded = self.run.mission.hideout.is_some() && !self.run.mission.truce && !matches!(goal.what, What::Shadow { .. });
        self.s.alarm = self.way.1 && !goal.secret && (guarded || !goal.watchers.is_empty());
        match &goal.what {
            What::Lead { who, .. } => {
                who.iter().for_each(|id| self.s.people.get_mut(id).unwrap().at = spot);
                self.s.at = spot;
            }
            What::Look { .. } => self.s.at = spot + Vec2::X * 5.0,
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
            What::Follow { who, swim, .. } => {
                let friend = self.s.people.get_mut(who).unwrap();
                friend.at = spot;
                self.s.hand = false;
                if swim.is_some() {
                    // By themselves, with a hand when they ask for one, or with one before that.
                    friend.height = sea::SEA - 1.4;
                    if self.way.1 && !self.run.tags.contains(crate::mission::ASKED) {
                        friend.at -= Vec2::X * 30.0;
                        self.run.swimming.breath = -1.0;
                        self.s.hand = self.run.swimming.asks.is_some();
                    } else {
                        self.s.hand = !self.way.1 && self.way.2 == 1;
                    }
                }
                self.s.at = friend.at + Vec2::X * 3.0;
            }
            What::Chase { who, stay, .. } => {
                let runner = self.s.people.get_mut(who).unwrap();
                runner.at = if *stay { *self.run.spots().last().unwrap() } else { runner.at };
                self.s.at = runner.at;
            }
            What::Eliminate { who } | What::Protect { against: who, .. } => {
                who.iter().for_each(|id| self.s.people.get_mut(id).unwrap().dead = true);
            }
            What::Escape { from, .. } => {
                self.s.at = spot;
                self.s.people.get_mut(from).unwrap().at = spot + Vec2::X * 400.0;
            }
            What::LoseWanted { .. } => self.s.stars = 0,
            What::Collect { car, .. } => {
                self.s.driving = car.clone().or(self.s.driving.take());
                let next = (0..self.run.spots().len()).find(|n| !self.run.is_taken(*n));
                self.s.at = next.map_or(self.s.at, |n| self.run.spots()[n]);
            }
            What::Survive { .. } | What::Choice { .. } => {}
            What::Hack { target, act, .. } => {
                self.s.at = spot;
                let act = crate::mission::HACK_ACTS.into_iter().find(|a| *a == act.as_str()).unwrap();
                self.s.hacked.push((*target, act));
            }
            What::Talk { with, .. } => {
                // Whoever is to get into the car again after the talk has got out of it for the talk.
                let ahead = &self.run.mission.goals[self.run.goal..];
                let again = |car: &String| ahead.iter().any(|g| matches!(&g.what, What::Enter { car: c } if c == car));
                if self.s.driving.as_ref().is_some_and(again) {
                    self.s.driving = None;
                }
                let who = with.first().map(|id| self.s.people[id].at);
                self.s.at = who.or(self.run.spots().first().copied()).unwrap_or(self.s.at);
            }
            What::Shadow { who, .. } => {
                let end = *self.run.spots().last().unwrap();
                self.s.people.get_mut(who).unwrap().at = end;
                self.s.at = end + Vec2::X * 20.0;
            }
            What::Take { who, .. } => {
                self.s.at = spot;
                // On foot for the thing itself: nobody is at the wheel any more.
                self.s.driving = None;
                if let Some(who) = who {
                    self.s.driving = self.run.mission.people[who].rides.clone();
                    self.s.aboard.insert(who.clone());
                }
            }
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

/// The police helicopter is faster than the jet ski and the seaplane: whoever does not lose it holds out, and Stroud sends it home.
#[test]
fn the_regatta_keeps_the_yacht_until_the_last_conversation_aboard_is_over() {
    let m = missions().remove("the-regatta").expect("the mission");
    let talk =
        m.goals.iter().position(|g| matches!(&g.what, What::Talk { with, .. } if with.first().is_some_and(|p| p == "mara"))).unwrap();
    for way in [WAYS[0], WAYS[4]] {
        let mut world = World::new(&m, way);
        world.play_to(talk);
        assert_eq!(world.run.goal, talk);
        assert!(world.run.needs_car("yacht"), "the checkpoint must restore Mara and the yacht she sits in");
        world.play_to(talk + 1);
        assert!(!world.run.needs_car("yacht"), "the passengers have finished their scene");
    }
}

#[test]
fn nobody_has_to_outrun_the_helicopter_after_the_regatta() {
    let m = missions().remove("the-regatta").expect("the mission");
    let flight = m.goals.iter().position(|g| matches!(g.what, What::LoseWanted { .. })).expect("the flight");
    for way in [WAYS[0], WAYS[4]] {
        let mut world = World::new(&m, way);
        world.play_to(flight);
        assert_eq!((world.run.goal, world.s.stars), (flight, 3));
        let (mut seconds, mut said) = (0.0, vec![]);
        while world.run.goal == flight && seconds < 60.0 {
            said = world.step();
            seconds += world.s.dt;
        }
        assert!((39.0..45.0).contains(&seconds) && world.s.stars == 0, "{seconds} s, {} stars", world.s.stars);
        assert!(said.iter().any(|e| matches!(e, Event::Say(who, _) if who == "Stroud")), "{said:?}");
    }
}

/// After every choice that matters to this mission, and after none.
fn with_and_without(m: &Mission) -> [Run; 2] {
    let chosen = m.goals.iter().flat_map(|g| g.conditions()).filter(|c| !c.starts_with('!') && *c != SEEN).map(String::from).collect();
    [chosen, Vec::new()].map(|tags| Run::new(Arc::new(m.clone()), &made_up(m), tags).expect("all places"))
}

/// Whether somebody has a part from this goal on, whatever was chosen before it.
fn has_part(runs: &mut [Run], id: &str, goal: usize) -> bool {
    runs.iter_mut().any(|run| {
        run.goal = goal;
        run.needs_person(id)
    })
}

/// Whoever has no part walks off when a goal begins: at once, before they have fired a shot, or in the middle of what they say.
#[test]
fn whoever_speaks_or_is_armed_has_a_part() {
    let words = |name: &str| name.to_lowercase().split(' ').map(String::from).collect::<Vec<_>>();
    let mut wrong = Vec::new();
    for (id, m) in missions() {
        let mut runs = with_and_without(&m);
        for (who, p) in &m.people {
            if !has_part(&mut runs, who, p.from) {
                wrong.push(format!("{id}: {who} ({:?}, armed with {:?}) comes for nothing", p.does, p.weapon));
            }
        }
        for (n, g) in m.goals.iter().enumerate() {
            let What::Talk { with, to, lines, .. } = &g.what else { continue };
            // A talk with nobody, nowhere, is a call; only the side stories have scenes like that.
            if with.is_empty() && to.is_none() && (m.side.is_none() || g.text.starts_with("Call ")) {
                continue;
            }
            let said: Vec<(&str, &str)> = lines.iter().filter_map(|l| l.split_once(": ")).collect();
            for who in said.iter().map(|l| l.0).collect::<BTreeSet<_>>() {
                // Somebody may be on the phone in the middle of a scene, and says so.
                if said.iter().any(|(name, line)| *name == who && line.contains("phone")) {
                    continue;
                }
                let name = words(who).pop().unwrap_or_default();
                let named = m.people.iter().filter(|(_, p)| p.from <= n && words(&p.name).contains(&name));
                let there: Vec<&String> = named.map(|(id, _)| id).collect();
                if !there.is_empty() && !there.iter().any(|id| has_part(&mut runs, id, n)) {
                    wrong.push(format!("{id}: {who} speaks in goal {} and leaves", n + 1));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// A car that no goal and nobody asks for goes as soon as it has come. Tess's own was gone when she wanted to be driven home, and
/// the player had to steal one.
#[test]
fn every_car_that_comes_stays_until_it_is_wanted() {
    let mut wrong = Vec::new();
    for (id, m) in missions() {
        let mut runs = with_and_without(&m);
        for (car, c) in &m.cars {
            runs.iter_mut().for_each(|run| run.goal = c.from);
            if !runs.iter().any(|run| run.needs_car(car)) {
                wrong.push(format!("{id}: {} comes for nothing", c.name));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    // Nobody names these: they are there for a drive with a friend.
    let drives =
        [("paid-in-full", "hatch", "Drive Tess"), ("customer-survey", "wagon", "Drive Lem"), ("ground-school", "linden", "Drive Birdie")];
    for (id, car, text) in drives {
        let m = missions().remove(id).expect("the mission");
        let mut run = Run::new(Arc::new(m.clone()), &made_up(&m), Vec::new()).expect("all places");
        run.goal = m.goals.iter().position(|g| g.text.starts_with(text)).expect("the drive");
        assert!(run.needs_car(car), "{id}: {car} is gone before the drive");
    }
}

/// A picture is taken by looking for long enough, not with the camera of the phone. So the words say that, and these goals click.
#[test]
fn whoever_takes_a_picture_is_told_how() {
    let mut photos = Vec::new();
    for (id, m) in missions() {
        for (n, goal) in m.goals.iter().enumerate() {
            let What::Look { photo, .. } = &goal.what else { continue };
            let text = goal.text.to_lowercase();
            let how = text.contains("look") && text.contains("straight") && text.contains("until the camera clicks");
            assert_eq!(how, *photo, "{id}, goal {n}: {}", goal.text);
            assert!(!text.contains("photograph ") && !text.contains("picture"), "{id}, goal {n}: {}", goal.text);
            if *photo {
                photos.push(format!("{id} {n}"));
            }
        }
    }
    let known = [
        "a-good-likeness 1",
        "a-good-likeness 3",
        "check-out 4",
        "frogs-approximately 1",
        "short-measure 1",
        "the-ghost-of-number-four 1",
        "the-ghost-of-number-four 4",
        "the-hedge-treaty 1",
        "the-man-who-loses-things 3",
        "the-ninth-species 3",
        "whose-bay 1",
        "whose-bay 3",
    ];
    assert_eq!(photos, known);
}

/// Whose word it is for each car: at a lent one the prompt says GET IN, at every other one STEAL. A new car has to be put into one of
/// the lists. Boats and aircraft are not asked: their prompts say BOARD and FLY.
#[test]
fn every_car_is_known_to_be_lent_or_stolen() {
    // Somebody says so, the goal names the friend whose car it is, or it stands ready for whoever takes the job.
    let lent = "bread-and-water/van completion-day/linden customer-survey/wagon dead-air/linden dead-weight/linden \
        exhibit-b/halden fine-print/linden ground-school/linden house-contents/skarv house-contents/van if-it-rattles/truck \
        keys/suv last-address/halden left-luggage/bobbin lesson-one/hatch light-fingers/bobbin low-season/truck \
        night-round/pip one-look-at-the-sea/sedan paid-in-full/hatch partly-true/linden penmanship/roadster reserve-duty/van \
        return-to-sender/moped second-chair/hatch the-last-loaf/van the-ledger/linden the-way-home/skarv three-tiers/pip \
        time-served/halden harrow-row-run/cashvan slack-water/saloon twelve-deckchairs/van council-letter/bench";
    let stolen = "a-light-and-somebody/van cleaning-rota/van contempt-of-kerb/coupe dead-weight/van final-notice/mote \
        flight-plan/wages getaway-arithmetic/coupe getaway-arithmetic/hatch glass-invoice/vireo heavy-goods/truck \
        night-manifest/tolvan penmanship/hatch proof/van quay-credit-job/hatch quay-credit-job/skarv quay-credit-job/truck \
        quay-credit-job/van quiet-exit/linden reserve-duty/truck second-hand-brass/van soft-landing/van stewardship/dray \
        the-ledger/left the-ledger/right the-ledger/truck the-milk-round-record/float time-served/patrol";
    let known: Vec<(&str, bool)> =
        [(lent, true), (stolen, false)].iter().flat_map(|(l, is)| l.split_whitespace().map(|c| (c, *is))).collect();
    let mut wrong = Vec::new();
    let mut seen = BTreeSet::new();
    for (id, m) in missions() {
        let driven = |car: &String| m.people.values().any(|p| p.drives.as_ref() == Some(car));
        for (car, c) in m.cars.iter().filter(|(car, c)| !sea::is_boat(&c.model) && !sea::is_aircraft(&c.model) && !driven(car)) {
            let name = format!("{id}/{car}");
            match known.iter().filter(|k| k.0 == name).collect::<Vec<_>>()[..] {
                [(_, is)] if *is == c.lent => {}
                [_] => wrong.push(format!("{name}: the file says lent {}, the list does not", c.lent)),
                [] => wrong.push(format!("{name}: is {} lent to the player?", c.name)),
                _ => wrong.push(format!("{name} is listed twice")),
            }
            seen.insert(name);
        }
    }
    wrong.extend(known.iter().filter(|k| !seen.contains(k.0)).map(|k| format!("{}: there is no such car", k.0)));
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// The two with the pistols in Low Season come with the run to the boat, come again with a second try, and are gone on the water.
#[test]
fn whoever_attacks_stays_for_the_goal_they_come_with() {
    let m = missions().remove("low-season").expect("the mission");
    let mut run = Run::new(Arc::new(m.clone()), &made_up(&m), Vec::new()).expect("all places");
    let armed: Vec<&String> = m.people.iter().filter(|(_, p)| p.weapon.is_some()).map(|(id, _)| id).collect();
    assert_eq!(armed, ["sash", "torch"]);
    for (goal, there) in [(3, false), (4, true), (5, false)] {
        run.goal = goal;
        assert!(armed.iter().all(|id| run.needs_person(id) == there), "goal {}", goal + 1);
    }
}

/// No boat outruns the helicopter, and its lamp finds one at night: Low Season asks to hold out, and then the police are sent home.
#[test]
fn getaway_arithmetic_gives_directions_that_do_not_require_a_car_change() {
    let m = missions().remove("getaway-arithmetic").unwrap();
    let leg = &m.goals[10];
    assert!(matches!(leg.what, What::Go { car: None, .. }));
    assert_eq!((m.goals[9].limit, leg.limit), (Some(90.0), Some(120.0)));
    assert_eq!(leg.text, "From the yard to the quay before time runs out.");
    assert!(leg.says.iter().any(|line| line.starts_with("Pax: Straight to the quay!")));
}

#[test]
fn the_helicopter_over_the_bay_is_sent_home() {
    let m = missions().remove("low-season").expect("the mission");
    let n = m.goals.iter().position(|g| matches!(g.what, What::Survive { .. })).expect("the flight from the helicopter");
    assert_eq!((m.goals[n].stars_again, m.goals[n + 1].called_off), (3, true));
    assert!(m.goals.iter().all(|g| !matches!(g.what, What::LoseWanted { .. })));
}

/// The run to the orange boat takes some 42 seconds, and any patrol may stand by the pontoon at its end: the police come later, but
/// they come, also to whoever is quicker, and the same again after a retry.
#[test]
fn the_run_to_the_orange_boat_has_a_head_start() {
    let m = missions().remove("low-season").expect("the mission");
    let n = m.goals.iter().position(|g| g.stars > 0).expect("the run");
    let head_start = |world: &mut World| {
        assert_eq!((world.run.goal, world.s.stars), (n, 0));
        let mut seconds = 0.0;
        while world.s.stars == 0 && seconds < 60.0 {
            world.step();
            seconds += world.s.dt;
        }
        assert_eq!((world.run.goal, world.s.stars), (n, 3));
        seconds
    };
    let mut world = World::new(&m, WAYS[0]);
    world.play_to(n);
    let first = head_start(&mut world);
    assert!((42.0..50.0).contains(&first), "{first} s, and the run takes about 42");

    world.s.arrested = true;
    assert_eq!(world.failed(1.0).as_deref(), Some(ARRESTED));
    world.s = Sight { dt: 0.25, at: world.run.check.at, ..Sight::default() };
    world.cast(n);
    let events = world.run.retry(&world.s.clone());
    world.hear(&events);
    assert_eq!(head_start(&mut world), first, "again");

    let mut quick = World::new(&m, WAYS[0]);
    quick.play_to(n);
    quick.play_to(n + 1);
    assert_eq!((quick.run.goal, quick.s.stars), (n + 1, 3), "in the boat at once");
}

/// The police may lose the boat on the way out, and even in the middle of it: the helicopter comes all the same, once for each time.
#[test]
fn nobody_holds_out_under_an_empty_sky() {
    let m = missions().remove("low-season").expect("the mission");
    let n = m.goals.iter().position(|g| matches!(g.what, What::Survive { .. })).expect("the flight from the helicopter");
    let mut world = World::new(&m, WAYS[0]);
    world.play_to(n - 1);
    world.s.stars = 0;
    world.play_to(n);
    assert_eq!((world.run.goal, world.s.stars), (n, 3), "lost on the way out");
    world.step();
    world.s.stars = 0;
    let calls = |events: Vec<Event>| events.iter().filter(|e| matches!(e, Event::Stars(3))).count();
    assert_eq!(calls(world.step()), 1, "lost under way");
    // Until the police have answered nobody asks them twice.
    world.s.stars = 0;
    assert_eq!((calls(world.step()), calls(world.step())), (0, 0));
    world.play_to(n + 1);
    assert_eq!((world.run.goal, world.s.stars), (n + 1, 0), "sent home");
}

/// The step says that there is a helicopter, so one is called; and in no other step of any mission, unless its author means it.
#[test]
fn the_air_unit_is_called_for_the_step_that_speaks_of_it() {
    let all = missions();
    let calls = all.iter().flat_map(|(id, m)| m.goals.iter().filter(|g| g.air).map(move |g| (id.as_str(), g)));
    let calls: Vec<_> = calls.collect();
    assert!(matches!(calls[..], [("low-season", g)] if g.text.contains("helicopter") && matches!(g.what, What::Survive { .. })));
    let file = std::fs::read_to_string(assets().join("low-season.json")).unwrap();
    let few = file.replace(r#""stars": 3, "stars_again": 3, "air""#, r#""stars": 2, "stars_again": 2, "air""#);
    assert!(few != file && Mission::parse(&few).is_err_and(|e| e.contains("three stars")));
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
            if let What::Go { car: Some(car), .. }
            | What::Deliver { car: Some(car), .. }
            | What::Collect { car: Some(car), .. }
            | What::Enter { car } = &goal.what
            {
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
                What::Follow { who, .. } | What::Protect { who, .. } | What::Shadow { who, .. } | What::Chase { who, stay: true, .. } => {
                    friends.push(who.clone())
                }
                What::Talk { with, .. } | What::Lead { who: with, .. } => friends.extend(with.iter().cloned()),
                _ => {}
            }
            if let What::Lead { who, .. } = &goal.what {
                let why = format!("You left {} behind.", mission.people[&who[0]].name);
                losses.push((why, 10.0, Box::new(|w| w.s.at = Vec2::new(-900.0, -900.0))));
            }
            if let What::Collect { rival: Some(rival), .. } = &goal.what {
                let why = format!("{} was faster.", capital(&mission.people[rival].name));
                let rival = rival.clone();
                losses.push((why, 1.0, Box::new(move |w| w.s.people.get_mut(&rival).unwrap().at = *w.run.spots().last().unwrap())));
            }
            if let What::Shadow { who, .. } = &goal.what {
                let why = format!("You lost {}.", mission.people[who].name);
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
            if let What::Chase { who, stay: true, .. } = &goal.what {
                let (why, who) = (format!("You hurt {}.", capital(&mission.people[who].name)), who.clone());
                losses.push((why, 1.0, Box::new(move |w| w.s.people.get_mut(&who).unwrap().hurt = true)));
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

/// Whoever came in a car of the mission has it again after a retry, also when no goal speaks of it any more: a chase or a goal
/// with a time limit cannot be won on foot.
#[test]
fn the_car_the_player_came_in_is_there_again_after_a_retry() {
    let mut driven = BTreeSet::new();
    for (id, mission) in missions() {
        for way in WAYS {
            let mut world = World::new(&mission, way);
            world.play_to(0);
            while world.run.state == State::Playing {
                let n = world.run.goal;
                if let Some(car) = world.run.check.driving.clone().filter(|_| !matches!(mission.goals[n].what, What::Enter { .. })) {
                    world.s.arrested = true;
                    assert_eq!(world.failed(1.0).as_deref(), Some(ARRESTED), "{id}, goal {}", n + 1);
                    world.run.rewind();
                    assert!(world.run.needs_car(&car), "{id}: goal {} is tried again without {car}", n + 1);
                    world.s.arrested = false;
                    let events = world.run.retry(&world.s.clone());
                    world.hear(&events);
                    driven.insert((id.clone(), n));
                }
                world.play_to(n + 1);
            }
            assert_eq!(world.run.state, State::Won, "{id}");
        }
    }
    for (id, n) in [("keys", 3), ("getaway-arithmetic", 9), ("getaway-arithmetic", 10), ("left-luggage", 4)] {
        assert!(driven.contains(&(id.to_string(), n)), "{id}: nobody drives to goal {}", n + 1);
    }
}

/// Whoever attacks a friend takes their time, but the time alone never saves the friend: somebody has to deal with all of them.
#[test]
fn nobody_keeps_a_friend_from_harm_by_waiting() {
    let mut friends = 0;
    for (id, mission) in missions() {
        for (n, goal) in mission.goals.iter().enumerate() {
            let What::Protect { who, seconds, against } = &goal.what else { continue };
            let to_it = |way: &Way| {
                let mut world = World::new(&mission, *way);
                world.play_to(n);
                (world.run.goal == n && world.run.state == State::Playing).then_some(world)
            };
            let mut world = WAYS.iter().find_map(to_it).unwrap_or_else(|| panic!("{id}: no way to goal {}", n + 1));
            assert!(against.iter().all(|a| mission.people[a].weapon.is_some()), "{id}: they come with something in their hands");
            assert_eq!(world.failed(seconds * 5.0), None, "{id}");
            // All but one of them.
            against.iter().skip(1).for_each(|a| world.s.people.get_mut(a).unwrap().dead = true);
            assert_eq!(world.failed(5.0), None, "{id}");
            assert_eq!(world.run.goal, n, "{id}: over by waiting");
            world.s.people.get_mut(who).unwrap().dead = true;
            assert!(world.failed(1.0).is_some(), "{id}");
            friends += 1;
        }
    }
    assert_eq!(friends, 9);
}

/// Go here, go there, and then this goal with somebody who has been there from the start.
fn after_two_walks(goal: &str) -> World {
    let text = format!(
        r#"{{"id":"x","name":"X","giver":"A","giver_seed":1,"about":"","pays":1,"start":[0,0],
        "people":{{"bo":{{"name":"Bo","seed":2,"at":[60,0],"does":"waits"}}}},
        "goals":[{{"goal":"go","to":[50,0],"text":"Go."}},{{"goal":"go","to":[90,0],"text":"Go on."}},{goal}]}}"#
    );
    let mut world = World::new(&Mission::parse(&text).unwrap(), WAYS[0]);
    world.step();
    assert!(world.s.people.contains_key("bo"));
    world
}

#[test]
fn whoever_is_needed_later_is_missed_at_once() {
    let mut world = after_two_walks(r#"{"goal":"talk","with":["bo"],"lines":["Bo: Hello."],"text":"Talk."}"#);
    world.play_to(1);
    world.s.people.get_mut("bo").unwrap().dead = true;
    assert_eq!(world.failed(1.0).as_deref(), Some("Bo is dead."));
    // While there is still a retry that brings them back.
    assert!(world.run.check.goal == 1 && world.run.check.people.contains_key("bo"));
}

#[test]
fn whoever_was_left_far_behind_is_there_to_be_led_after_a_retry() {
    let mut world = after_two_walks(r#"{"goal":"lead","who":["bo"],"to":[400,0],"text":"Bring Bo."}"#);
    world.play_to(1);
    world.s.people.get_mut("bo").unwrap().at = Vec2::new(-300.0, 0.0);
    world.play_to(2);
    assert_eq!(world.failed(10.0).as_deref(), Some("You left Bo behind."));
    let check = world.run.check.clone();
    assert!(check.people["bo"].distance(check.at) < 5.0, "{} and {}", check.people["bo"], check.at);
    world.s.people.get_mut("bo").unwrap().at = check.people["bo"];
    world.s.at = check.at;
    world.run.retry(&world.s.clone());
    assert_eq!(world.failed(10.0), None, "lost again without a step");
    world.play_to(usize::MAX);
    assert_eq!(world.run.state, State::Won);
}

#[test]
fn whoever_fell_before_their_goal_stays_down_after_a_retry() {
    let mut world = after_two_walks(r#"{"goal":"eliminate","who":["bo"],"text":"Take Bo down."}"#);
    world.s.people.get_mut("bo").unwrap().dead = true;
    world.play_to(1);
    world.s.down = true;
    assert_eq!(world.failed(1.0).as_deref(), Some(HOSPITAL));
    // Nobody brings Bo back, so nobody can be asked to go for them.
    let there = Sight { dt: 0.25, at: Vec2::new(90.0, 0.0), ..Sight::default() };
    world.run.retry(&there);
    for _ in 0..60 {
        world.run.step(&there);
    }
    assert_eq!(world.run.state, State::Won);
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

/// Low, slow and in the right place is not yet down: the choice that comes next would be made with the keys that fly.
#[test]
fn a_helicopter_that_hangs_over_the_spot_has_not_landed() {
    let mission = &missions()["soft-landing"];
    let n = mission.goals.iter().position(|g| matches!(g.what, What::Deliver { .. })).unwrap();
    let mut world = World::new(mission, WAYS[0]);
    world.play_to(n);
    world.play();
    world.s.flying = true;
    (0..20).for_each(|_| drop(world.step()));
    assert_eq!(world.run.goal, n);
    assert_eq!(world.run.warning.as_deref(), Some("Set it down."));
    world.s.flying = false;
    (0..20).for_each(|_| drop(world.step()));
    assert!(world.run.goal > n);
}

/// Mr Pim swims to the buoy: undisturbed he gets there by himself; waves make him ask, and then he waits for a hand; one that he did not
/// ask for is remembered.
#[test]
fn whoever_swims_minds_the_waves_and_asks_for_a_hand() {
    let mission = &missions()["last-metres"];
    let n = mission.goals.iter().position(|g| matches!(g.what, What::Follow { swim: Some(_), .. })).unwrap();
    let begin = || {
        let mut world = World::new(mission, WAYS[0]);
        world.play_to(n);
        let to = world.run.spots()[0];
        let at = to - Vec2::X * 60.0;
        world.s.people.get_mut("pim").unwrap().at = at;
        world.s.people.get_mut("pim").unwrap().height = sea::SEA - 1.4;
        (world.s.at, world.s.dt, world.s.hand) = (at + Vec2::X * 3.0, 0.1, false);
        (world, to)
    };
    // One tenth of a second, with him so much farther on.
    let said = std::cell::RefCell::new(Vec::new());
    let step = |world: &mut World, on: f32| {
        world.s.people.get_mut("pim").unwrap().at.x += on;
        world.s.at.x += on;
        let events = world.run.step(&world.s);
        said.borrow_mut().extend(events.into_iter().filter_map(|e| if let Event::Say(_, text) = e { Some(text) } else { None }));
    };
    let end = |world: &World| world.run.now().when.clone().unwrap();

    let (mut world, _) = begin();
    for _ in 0..800 {
        if world.run.goal == n {
            step(&mut world, 0.12);
        }
    }
    assert_eq!(end(&world), "!helped & !asked");
    let What::Follow { swim: Some(rules), .. } = &mission.goals[n].what else { unreachable!() };
    assert!(rules.says.iter().all(|l| said.borrow().iter().any(|s: &String| l.ends_with(s.as_str()))), "{said:?}");

    let (mut world, to) = begin();
    (world.s.speed, world.s.riding) = (6.0, true);
    (0..60).for_each(|_| step(&mut world, 0.0));
    assert!(world.run.swimming.asks.is_some());
    let waiting = world.run.swimming;
    (world.s.speed, world.s.hand) = (0.0, true);
    step(&mut world, 0.0);
    world.s.hand = false;
    assert_eq!(world.run.swimming.asks, None);
    world.s.people.get_mut("pim").unwrap().at = to;
    world.s.at = to;
    (0..5).for_each(|_| step(&mut world, 0.0));
    assert_eq!(end(&world), "asked & !helped");

    let (mut world, _) = begin();
    world.run.swimming = waiting;
    (0..500).for_each(|_| step(&mut world, 0.0));
    assert!(matches!(&world.run.state, State::Failed(why) if why.contains("nobody came")), "{:?}", world.run.state);

    let (mut world, to) = begin();
    world.s.hand = true;
    step(&mut world, 0.0);
    world.s.people.get_mut("pim").unwrap().at = to;
    world.s.at = to;
    (0..5).for_each(|_| step(&mut world, 0.0));
    assert_eq!(end(&world), "helped");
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
    assert_eq!(play((0, true, 0)), (7, true, 500), "seen, and all of it given back");
    assert_eq!(play((1, false, 0)), (8, false, 1050), "unseen, and kept");
}

#[test]
fn an_errand_that_never_ends_pays_a_little_more_each_time_and_no_fortune() {
    let all = missions();
    let endless: Vec<_> = all.values().filter(|m| m.again).collect();
    assert!(!endless.is_empty());
    for m in endless {
        assert_eq!(m.pay(0), m.pays, "{}", m.id);
        assert!((0..10).all(|n| m.pay(n + 1) > m.pay(n)), "{}", m.id);
        assert!(m.pay(u32::MAX) < m.pays * 2, "{}: {}", m.id, m.pay(u32::MAX));
    }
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
        for line in m.goals.iter().flat_map(|g| &g.says).chain(scenes).chain(&m.call).chain(m.people.values().flat_map(|p| &p.calls)) {
            let (who, text) = line.split_once(": ").unwrap_or_else(|| panic!("{id}: nobody says {line:?}"));
            assert!(!who.is_empty() && text.chars().count() <= LINE, "{id}: too long: {line}");
        }
        assert!(m.call.len() <= 6, "{id}: more than the HUD keeps");
    }
}

/// Whoever was arrested comes with bare hands: a mission that asks for a fight with an armed man brings the weapon.
#[test]
fn nobody_must_fight_a_gun_with_bare_hands() {
    for (id, mission) in missions() {
        for (at, goal) in mission.goals.iter().enumerate() {
            let What::Eliminate { who } = &goal.what else { continue };
            let gun = who.iter().any(|w| mission.people[w].weapon.as_deref().is_some_and(|w| w != "bat"));
            let given = mission.goals[..=at].iter().any(|g| g.gives.iter().any(|(w, rounds)| w != "bat" && *rounds > 0));
            assert!(given || !gun, "{id}: goal {} needs a weapon", at + 1);
        }
    }
}

/// The police take every weapon, also what an earlier goal handed out for this fight: that comes again. A quiet exit stays as it is.
#[test]
fn what_was_handed_out_for_a_fight_comes_again_after_an_arrest() {
    let mut again = BTreeSet::new();
    for (id, mission) in missions() {
        for way in WAYS {
            let mut world = World::new(&mission, way);
            world.play_to(0);
            while world.run.state == State::Playing {
                let n = world.run.goal;
                let goal = &mission.goals[n];
                let more = world.run.handed_out();
                if let What::Eliminate { who: against } | What::Protect { against, .. } = &goal.what {
                    let gun = |weapon: &str| !["bat", "knife"].contains(&weapon);
                    let guns = against.iter().any(|w| mission.people[w].weapon.as_deref().is_some_and(gun));
                    let has_gun = goal.gives.iter().chain(&more).any(|(weapon, rounds)| gun(weapon) && *rounds > 0);
                    assert!(has_gun || !guns, "{id}: bare hands in goal {}", n + 1);
                }
                if !more.is_empty() {
                    again.insert((id.clone(), n + 1));
                }
                world.play_to(n + 1);
            }
        }
    }
    let known = [("dead-air", 5), ("dead-air", 6), ("quay-credit-job", 7), ("standing-guard", 3)];
    assert_eq!(again, known.map(|(id, n)| (id.to_string(), n)).into());
}

/// They have stopped at the end, and the player is still a queue behind: that is late, not lost.
#[test]
fn who_is_late_where_somebody_stopped_has_not_lost_them() {
    let mut seen = 0;
    for (id, mission) in missions() {
        for (n, goal) in mission.goals.iter().enumerate() {
            let What::Chase { who, radius, stay: true, .. } = &goal.what else { continue };
            let to_it = |way: &Way| {
                let mut world = World::new(&mission, *way);
                world.play_to(n);
                (world.run.goal == n && world.run.state == State::Playing).then_some(world)
            };
            let mut world = WAYS.iter().find_map(to_it).unwrap_or_else(|| panic!("{id}: no way to goal {}", n + 1));
            let end = *world.run.spots().last().unwrap();
            world.s.people.get_mut(who).unwrap().at = end;
            world.s.at = end + Vec2::X * (radius + 20.0);
            assert_eq!(world.failed(20.0), None, "{id}, goal {}", n + 1);
            assert_eq!(world.run.goal, n, "{id}: they are not there yet");
            world.s.at = end + Vec2::X * (radius - 2.0);
            world.step();
            assert!(world.run.goal != n || world.run.state == State::Won, "{id}: there at last");
            seen += 1;
        }
    }
    assert!(seen >= 5, "{seen}");
}

/// Who is followed and does not know it stops at red; who flees or is raced does not.
#[test]
fn the_followed_cars_keep_to_the_lights() {
    let mut lawful = Vec::new();
    for (id, mission) in missions() {
        for (at, goal) in mission.goals.iter().enumerate() {
            if let What::Chase { who, stay, lawful: true, .. } = &goal.what {
                assert!(*stay && mission.people[who].wheel(at).is_some(), "{id}: nobody follows a car there");
                lawful.push(id.clone());
            }
        }
    }
    assert_eq!(lawful, ["exhibit-b", "keys"]);
}

/// A mistyped key of a goal would be ignored silently; and nobody's work may wait for itself.
#[test]
fn the_files_say_nothing_unknown_and_all_can_be_reached() {
    let known = "goal text says limit shape needs stars stars_again to radius car who hold seconds from hint at against \
        stars_in with lines act target far thing hideout ask picks watchers secret when gives level rival height stay lawful guards called_off fire unmarked air photo swim";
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
        for id in open {
            done.extend(all[&id].picks().map(|p| (format!("{id}/{}", p.tag), 1)));
            done.insert(id, 1);
        }
    }
    let lost: Vec<_> = all.keys().filter(|id| !done.contains_key(*id)).collect();
    assert!(lost.is_empty(), "nobody ever offers {lost:?}");
    assert!(
        Mission::parse(
            r#"{"id":"x","name":"X","giver":"A","giver_seed":1,"about":"","pays":1,"start":[0,0],
        "goals":[{"goal":"eliminate","who":["nobody"],"text":"Go."}]}"#
        )
        .is_err_and(|e| e.contains("nobody is called nobody"))
    );
}

/// A rival who comes for the same crates leaves enough time for a middling driver, and has a free course.
#[test]
fn boats_have_room_and_a_rival_can_be_beaten() {
    const RIVAL: f32 = 25.0 * 0.8;
    const PLAYER: f32 = 14.0;
    let mut rivals = 0;
    for (id, m) in missions() {
        let point = |p: &Place| if let Place::Point(p) = p { Vec2::from(*p) } else { panic!("{id}: a boat needs a point") };
        let boats = |car: &Option<String>| car.as_ref().is_some_and(|c| sea::is_boat(&m.cars[c].model));
        let mut last: Option<Vec2> = None;
        for (n, g) in m.goals.iter().enumerate() {
            let runs = |who: &String| boats(&m.people[who].wheel(n).cloned());
            let spots: Vec<Vec2> = match &g.what {
                What::Collect { at, car, .. } if boats(car) => at.iter().map(point).collect(),
                What::Deliver { to, car, .. } | What::Go { to, car, .. } if boats(car) => vec![point(to)],
                What::Chase { to, who, .. } if runs(who) => to.iter().map(point).collect(),
                What::Escape { to, from, .. } if runs(from) => vec![point(to)],
                _ => Vec::new(),
            };
            let course: Vec<Vec2> = last.into_iter().chain(spots.iter().copied()).collect();
            for leg in course.windows(2) {
                let clear = (0..=40).all(|n| sea::floats(leg[0].lerp(leg[1], n as f32 / 40.0)));
                assert!(clear, "{id}: no water from {} to {}", leg[0], leg[1]);
            }
            if let What::Collect { rival: Some(rival), .. } = &g.what {
                rivals += 1;
                let from = point(m.cars[m.people[rival].drives.as_ref().unwrap()].at.as_ref().unwrap());
                let theirs = from.distance(*spots.last().unwrap()) / RIVAL;
                assert!(map::length(&course) / PLAYER < theirs, "{id}: {theirs} s is too short");
                assert!((0..=40).all(|n| sea::floats(from.lerp(*spots.last().unwrap(), n as f32 / 40.0))), "{id}: the rival runs aground");
            }
            last = spots.last().copied().or(last);
        }
    }
    assert_eq!(rivals, 2);
}

/// Steered as the plugin does it, a boat with a slow helm reaches one place after the other.
#[test]
fn a_boat_is_steered_from_place_to_place() {
    let (mut pose, mut turning, mut time) = (Pose { at: Vec2::new(1180.0, 640.0), yaw: 1.0, speed: 0.0 }, 0.0, 0.0);
    for to in [Vec2::new(960.0, -70.0), Vec2::new(900.0, 60.0), Vec2::new(820.0, 170.0)] {
        while pose.at.distance(to) > 6.0 {
            let feet = sail(pose, turning, to, 0.7);
            turning += (feet.steer * 0.8 - turning) * 0.05;
            pose.yaw += turning * 0.05;
            pose.speed += (feet.drive * 25.0 - pose.speed) * 0.03;
            pose.at += map::forward(pose.yaw) * pose.speed * 0.05;
            time += 0.05;
            assert!(time < 120.0, "still {} m from {to}", pose.at.distance(to));
        }
    }
}

/// Low Season's police launch from its place: seconds until it touches the player's boat, and how hard, if it does.
fn launch_after(mut player: Pose) -> Option<(f32, f32)> {
    let (mut pose, mut turning) = (Pose { at: Vec2::new(700.0, 560.0), yaw: 0.6, speed: 0.0 }, 0.0);
    for step in 0..800 {
        player.at += map::forward(player.yaw) * player.speed * 0.05;
        let way = player.at - pose.at;
        if way.length() < 7.5 {
            let blow = (map::forward(pose.yaw) * pose.speed - map::forward(player.yaw) * player.speed).dot(way.normalize());
            return Some((step as f32 * 0.05, blow));
        }
        let feet = sail_after(pose, turning, player, 0.8);
        turning += (feet.steer * 0.7 - turning) * 0.09;
        pose.yaw += turning * 0.05;
        let brake = if feet.handbrake { 0.7 } else { 0.0 };
        pose.speed += ((feet.drive * 21.0 - pose.speed) / 4.2 - pose.speed * brake) * 0.05;
        pose.at += map::forward(pose.yaw) * pose.speed * 0.05;
    }
    None
}

#[test]
fn a_launch_catches_a_boat_that_lies_still_and_does_not_sink_it_with_one_blow() {
    let (seconds, blow) = launch_after(Pose { at: Vec2::new(641.3, 417.9), yaw: 1.57, speed: 0.0 }).expect("it comes");
    assert!((10.0..25.0).contains(&seconds) && (2.0..6.5).contains(&blow), "{blow} m/s after {seconds} s");
    // Who sails off is not caught at once.
    assert_eq!(launch_after(Pose { at: Vec2::new(662.0, 436.0), yaw: 2.4, speed: 18.0 }), None);
}

/// Places that belong together: those who talk together, the stops of a round, and what is collected on one errand.
fn together(m: &Mission) -> Vec<(String, &Place, &Place)> {
    let rounds = m.people.iter().map(|(id, p)| (id.clone(), p.at.iter().chain(&p.round).collect()));
    let errands = m.goals.iter().filter_map(|g| match &g.what {
        What::Talk { with, .. } => Some(("a talk".to_string(), with.iter().filter_map(|id| m.people[id].at.as_ref()).collect())),
        What::Collect { at, car: None, .. } => Some(("what is collected".to_string(), at.iter().collect())),
        _ => None,
    });
    let all: Vec<(String, Vec<&Place>)> = rounds.chain(errands).collect();
    all.iter().flat_map(|(what, places)| places.windows(2).map(|p| (what.clone(), p[0], p[1])).collect::<Vec<_>>()).collect()
}

#[test]
fn people_find_the_door() {
    use oc_city::collide::{Kind, Obb, World};
    let wall = |x: f32, z: f32, w: f32, d: f32| Obb::new(glam::Vec3::new(x, 1.5, z), glam::Vec3::new(w, 3.0, d), 0.0, 0.0, Kind::Solid);
    // Two shops side by side, each with a door of 1.2 m to the pavement in the south.
    let shops = |door: f32| {
        let mut walls =
            vec![wall(0.0, 10.0, 22.0, 0.3), wall(-11.0, 5.0, 0.3, 10.0), wall(0.0, 5.0, 0.3, 10.0), wall(11.0, 5.0, 0.3, 10.0)];
        for x in [-5.5, 5.5] {
            walls.extend([-1.0, 1.0].map(|side| wall(x + side * (2.75 + door / 4.0), 0.0, 5.5 - door / 2.0, 0.3)));
        }
        World::from_boxes(walls)
    };
    let (from, to) = (Vec2::new(-9.0, 7.0), Vec2::new(9.0, 7.0));
    let way = map::way_round(&shops(1.2), from, 0.0, to, 45.0).expect("a way through both doors");
    assert_eq!(way.last(), Some(&to));
    assert!(way.len() < 12 && map::length(&way) < 30.0, "{way:?}");
    for x in [-5.5, 5.5] {
        let line: Vec<Vec2> = std::iter::once(from).chain(way.iter().copied()).collect();
        let near = line.windows(2).map(|p| crate::drive::near(Vec2::new(x, 0.0), p[0], p[1])).fold(f32::INFINITY, f32::min);
        assert!(near < 0.4, "not through the door at {x}: {way:?}");
    }
    assert!(map::way_round(&shops(0.0), from, 0.0, to, 45.0).is_none(), "through a wall");
    assert!(map::way_round(&shops(1.2), from, 0.0, to, 20.0).is_none(), "longer than allowed");
    assert_eq!(map::way_round(&shops(1.2), from, 0.0, from, 45.0), Some(vec![from]));
}

/// On the boards, the islands, the road or the track beyond the city, which its export knows nothing of. `src/join/wilds.rs` walks to
/// these places.
fn out_there(p: Vec2) -> bool {
    use oc_city::outland::{ROAD, ROAD_HALF, nearest_on, wet};
    wet(p) == Some(false) || p.y < -613.0 && nearest_on(&ROAD, p).distance(p) < ROAD_HALF + 2.0
}

/// Port Wren is west of the bay and Larkhaven east of it; the water between them is for boats and aircraft only.
fn east_of_bay(p: Vec2) -> bool {
    p.x > 1000.0
}

/// The first place of a mission that someone or something is on foot or by car, on the side of the bay that `east` says.
fn ashore(m: &Mission, map: &Map, east: bool) -> Option<Vec2> {
    m.places()
        .iter()
        .filter(|(_, _, on)| matches!(on, Ground::Foot | Ground::Car))
        .find_map(|(_, p, _)| p.at(map).filter(|q| east_of_bay(*q) == east))
}
/// Where a mission first comes by air or by sea to the side of the bay that `east` says, if it does.
fn landing(m: &Mission, map: &Map, east: bool) -> Option<Vec2> {
    m.places()
        .iter()
        .filter(|(_, _, on)| matches!(on, Ground::Air | Ground::Boat))
        .find_map(|(_, p, _)| p.at(map).filter(|q| east_of_bay(*q) == east))
}

/// The exported city, which is not in the repository: `OC_CITY`, or `assets/imported/city-export`.
fn exported() -> Option<PathBuf> {
    let folder = oc_city::export::folder();
    let there = folder.join("anchors.json").is_file();
    if !there {
        eprintln!("skipped: no city at {}", folder.display());
    }
    there.then_some(folder)
}

/// The nearest place out of sight was on the wrong side of the next street, 600 m away by road.
#[test]
fn a_cab_starts_where_the_way_is_short() {
    let Some(folder) = exported() else { return };
    let map = Map::read(&folder).unwrap();
    // On the pavement downtown, looking up the street.
    let hero = Vec2::new(161.0, 160.0);
    let seen = |p: Vec2| (p.x - 152.0).abs() < 12.0 && p.y > hero.y;
    let to = map.nearest_lane(hero, None).unwrap();
    let from = map.comes_from(hero, 70.0, 220.0, 130.0, seen).unwrap();
    let metres = map::length(&map.road(from, to).unwrap());
    assert!((90.0..200.0).contains(&metres) && !seen(from.at), "{metres:.0} m from {}", from.at);
    let told = map.by_road(&map.rest(to), from, to);
    assert!((told - metres).abs() < 5.0, "{told:.0} m counted, {metres:.0} m driven");
}

#[test]
fn every_place_exists_and_can_be_reached() {
    let Some(folder) = exported() else { return };
    let map = Map::read(&folder).unwrap();
    let city = oc_city::export::City::read(&folder).unwrap();
    let solids = oc_city::collide::World::from_city(&city);
    let hideouts: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(assets().join("../hideouts/hideouts.json")).unwrap()).unwrap();
    // Each by its id, and its marks as `id/mark`.
    let mut known = BTreeSet::new();
    for h in hideouts.as_array().unwrap() {
        let id = h["id"].as_str().unwrap();
        known.insert(id.to_string());
        known.extend(h["marks"].as_array().into_iter().flatten().map(|m| format!("{id}/{}", m[0].as_str().unwrap())));
    }
    let mut wrong = Vec::new();
    let mut check = |what: String, found: Result<(), String>| wrong.extend(found.err().map(|why| format!("{what}: {why}")));

    for (id, m) in missions() {
        let start = m.start.at(&map).unwrap_or_default();
        let places = m.places();
        let dens = places.iter().filter_map(|(_, p, _)| if let Place::Named(n) = p { n.strip_prefix("hideout/") } else { None });
        for id in dens.chain(m.hideout.as_deref()).filter(|id| !known.contains(*id)) {
            check(id.to_string(), Err("no such hideout".into()));
        }
        for (what, place, on) in m.places() {
            if matches!(place, Place::Named(n) if n.starts_with("hideout/")) {
                continue;
            }
            let Some(p) = place.at(&map) else {
                check(format!("{id}, {what}"), Err(format!("no anchor {place:?}")));
                continue;
            };
            let there = match on {
                Ground::Foot | Ground::Car | Ground::Air if sea::on_airfield(p) || sea::in_depot(p) => Ok(()),
                Ground::Foot | Ground::Car if out_there(p) => Ok(()),
                Ground::Car => map.by_car(&solids, p),
                Ground::Foot if sea::on_pontoon(p) => Ok(()),
                Ground::Foot => map.on_foot(&solids, p),
                Ground::Boat if sea::floats(p) || (m.cars.contains_key(&what) && sea::at_berth(p)) => Ok(()),
                Ground::Swim if sea::still(p).is_some_and(|y| y - sea::bottom(p) > 2.0) => Ok(()),
                Ground::Boat | Ground::Swim => Err("not enough water".into()),
                // Nothing in the city stands in the way at this height: checked with the goal's level below.
                Ground::Air | Ground::Anywhere => Ok(()),
            };
            check(format!("{id}, {what} at {p}"), there);
            // Across the bay one comes by air or by sea, so nothing on the water needs a road; what is on land on that shore needs one from
            // the first place of the mission that is on land there.
            let across = east_of_bay(p) != east_of_bay(start);
            if !across || matches!(on, Ground::Foot | Ground::Car) {
                let from = if across { ashore(&m, &map, east_of_bay(p)) } else { Some(start) };
                let way = match from {
                    Some(from) if from == p => Some(()),
                    Some(from) => map.nearest_lane(from, None).zip(map.nearest_lane(p, None)).and_then(|(a, b)| map.road(a, b)).map(drop),
                    None => None,
                };
                check(format!("{id}, {what} at {p}"), way.ok_or("no road from the start".into()));
            }
        }
        for (what, a, b) in together(&m) {
            let (Some(a), Some(b)) = (a.at(&map), b.at(&map)) else { continue };
            let off = a.distance(b);
            let ashore = |p: Vec2| !sea::floats(p) && !sea::on_pontoon(p) && !sea::on_airfield(p) && !sea::in_depot(p) && !out_there(p);
            if off < 40.0 && ashore(a) && ashore(b) && map::way_round(&solids, a, solids.ground(a, 1.0, 0.0), b, off * 1.3 + 4.0).is_none()
            {
                check(format!("{id}, {what}, {a} and {b}"), Err("a wall is in between".into()));
            }
        }
        for (n, g) in m.goals.iter().enumerate() {
            let (Some([low, high]), Some(p)) =
                (g.level, m.places().iter().find(|w| w.0 == format!("goal {}", n + 1)).and_then(|w| w.1.at(&map)))
            else {
                continue;
            };
            let top = solids.ground(p, 1000.0, 40.0);
            if low > 0.0 && low < top + 10.0 {
                check(format!("{id}, goal {}", n + 1), Err(format!("a roof is {top} m high there")));
            }
            if high < 0.0 && !(low..=high).contains(&(sea::bottom(p) + 0.5)) {
                check(format!("{id}, goal {}", n + 1), Err(format!("the bed lies at {}", sea::bottom(p))));
            }
        }
        let on_wheels = |c: &&crate::mission::Car| !sea::is_boat(&c.model) && !sea::is_aircraft(&c.model);
        for (car, c) in m.cars.iter().filter(|(_, c)| c.at.is_some() && on_wheels(c)) {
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

/// Every place a mission sends the player to on foot is reached on foot from the place before it, in the order the mission gives them:
/// round the walls and through the gaps and doors of the real city, by a walk of no more than three times the straight line and 20 m
/// over (a yard or a house is walked round). A place on the other side of the bay, or 40 m or more away, is not walked to from here,
/// and a place by water or air resets the chain.
#[test]
fn every_place_on_foot_is_reached_on_foot_from_the_one_before() {
    let Some(folder) = exported() else { return };
    let map = Map::read(&folder).unwrap();
    let city = oc_city::export::City::read(&folder).unwrap();
    let solids = oc_city::collide::World::from_city(&city);
    let ashore = |p: Vec2| !sea::floats(p) && !sea::on_pontoon(p) && !sea::on_airfield(p) && !sea::in_depot(p) && !out_there(p);
    let mut wrong = Vec::new();
    for (id, m) in missions() {
        let mut at = m.start.at(&map);
        for (what, place, on) in m.places() {
            if matches!(place, Place::Named(n) if n.starts_with("hideout/")) {
                at = None;
                continue;
            }
            let Some(p) = place.at(&map) else {
                at = None;
                continue;
            };
            let previous = at.take();
            // Only the places on foot, or in a car one gets out of, are walked to; the rest reset the chain.
            if !matches!(on, Ground::Foot | Ground::Car) {
                continue;
            }
            at = Some(p);
            if !matches!(on, Ground::Foot) {
                continue;
            }
            let Some(from) = previous else { continue };
            let off = from.distance(p);
            if off < 6.0 || off >= 40.0 || !ashore(from) || !ashore(p) || east_of_bay(from) != east_of_bay(p) {
                continue;
            }
            if map::way_round_in(&solids, from, solids.ground(from, 1.0, 0.0), p, off * 3.0 + 20.0, 400_000).is_none() {
                wrong.push(format!("{id}, {what}: {p} is not reached on foot from {from} ({off:.0} m)"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

fn point(v: &serde_json::Value) -> Vec2 {
    Vec2::new(v[0].as_f64().unwrap() as f32, v[1].as_f64().unwrap() as f32)
}

/// Larkhaven's side work is its own: fares, calls and the hospital are on its land, and its races are on its roads, which their lanes
/// of `towns/larkhaven/graph.json` hold, with no building in the way of the car.
#[test]
fn larkhaven_has_its_own_work_on_its_own_land() {
    let Some(folder) = exported() else { return };
    let map = Map::read(&folder).unwrap();
    let city = oc_city::export::City::read(&folder).unwrap();
    let solids = oc_city::collide::World::from_city(&city);
    let jobs = jobs();
    let land = |p: Vec2| map::settlement_at(p) == map::Settlement::Larkhaven;
    let mut wrong = Vec::new();

    // Fares: some in each town, and each one from Larkhaven ends in Larkhaven.
    let fares = taxi::fares(&map);
    let there = fares.iter().filter(|f| land(f.pickup)).count();
    assert!(there >= 3 && fares.iter().any(|f| !land(f.pickup)), "{there} fares in Larkhaven");
    for f in fares.iter().filter(|f| land(f.pickup)) {
        if !land(f.drop) {
            wrong.push(format!("a fare from Larkhaven ends at {}", f.drop));
        }
    }

    // The hospital: on a street, and reached by road from every call of each depot.
    let hospital = point(&jobs["larkhaven_hospital"]);
    assert!(land(hospital), "the hospital is at {hospital}");
    let to = map.nearest_lane(hospital, None).unwrap();
    if to.off > 15.0 {
        wrong.push(format!("the hospital is {} m from a street", to.off));
    }
    for depot in jobs["depots"].as_array().unwrap() {
        let at = point(&depot["larkhaven"]);
        let name = depot["name"].as_str().unwrap();
        if !land(at) {
            wrong.push(format!("{name} stands at {at}, not in Larkhaven"));
        }
        let calls = emergency::sites(&map, at);
        if calls.len() < 4 || !calls.iter().all(|p| land(*p)) {
            wrong.push(format!("{name}: {} calls, all in Larkhaven: {}", calls.len(), calls.iter().all(|p| land(*p))));
        }
        for call in &calls {
            let from = map.nearest_lane(*call, None).unwrap();
            if map.road(from, to).is_none() {
                wrong.push(format!("{name}: no road from {call} to the hospital"));
            }
        }
        match map.nearest_lane(at, None) {
            Some(spot) if spot.off < 20.0 => {}
            _ => wrong.push(format!("{name} is not beside a street")),
        }
    }

    // Races: on Larkhaven's own lanes, and the whole course is on the road and through no building.
    let graph: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../towns/larkhaven/graph.json")).unwrap(),
    )
    .unwrap();
    let lanes: BTreeSet<&str> = graph["lanes"].as_array().unwrap().iter().filter_map(|l| l["id"].as_str()).collect();
    let courses: Vec<Course> = serde_json::from_value(jobs["races"].clone()).unwrap();
    let mut held = 0;
    for course in courses.iter().filter(|c| c.lane.starts_with("lh.")) {
        held += 1;
        let name = course.name.clone();
        if !lanes.contains(course.lane.as_str()) {
            wrong.push(format!("{name}: no lane {} in towns/larkhaven/graph.json", course.lane));
            continue;
        }
        let race = Race::new(course.clone(), &map).unwrap();
        if !land(race.start) {
            wrong.push(format!("{name} starts at {}, not in Larkhaven", race.start));
        }
        // The track is on the lane itself; the grid is half a road to the left of it (see `Race::new`).
        let samples = (0..=120).map(|n| race.start + race.way * (n as f32 * 2.0));
        for p in samples.chain([race.stand(0), race.stand(1)]).map(|p| (p, 1.0)).chain([(race.grid, 4.0)]) {
            let (p, width) = p;
            if map.nearest_lane(p, None).is_none_or(|s| s.off > width) {
                wrong.push(format!("{name} at {p}: off the road"));
            }
            if let Err(why) = map::fits(&solids, p, heading(race.way)) {
                wrong.push(format!("{name} at {p}: {why}"));
            }
        }
    }
    assert!(held == 3, "{held} races of Larkhaven");
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Whoever gets out where roads cross leaves the car standing in everybody's way, with lights or without. To drive through is fine.
#[test]
fn nobody_has_to_stop_where_roads_cross() {
    let Some(folder) = exported() else { return };
    let map = Map::read(&folder).unwrap();
    let mut stops: Vec<(String, Vec2)> = Vec::new();
    for (id, m) in missions() {
        stops.extend(m.start.at(&map).map(|p| (format!("{id}, start"), p)));
        for (n, g) in m.goals.iter().enumerate() {
            let places = match &g.what {
                What::Go { to, .. } => {
                    // A checkpoint, when the way goes on from there.
                    let on = |g: &Goal| matches!(g.what, What::Go { .. } | What::Deliver { .. } | What::Chase { .. } | What::Escape { .. });
                    if m.goals.get(n + 1).is_some_and(on) { vec![] } else { vec![to] }
                }
                What::Deliver { to, .. } | What::Lead { to, .. } => vec![to],
                What::Take { at, .. } => vec![at],
                What::Collect { at, .. } => at.iter().collect(),
                _ => vec![],
            };
            stops.extend(places.into_iter().filter_map(|p| p.at(&map)).map(|p| (format!("{id}, goal {}", n + 1), p)));
        }
    }
    let of_missions = stops.len();
    for f in taxi::fares(&map) {
        stops.extend([f.pickup, f.drop].map(|p| (format!("a fare to {}", f.to), p)));
    }
    let hospital = map.anchors["hospital-1"].at();
    stops.extend(emergency::sites(&map, hospital).into_iter().map(|p| ("an emergency".to_string(), p)));
    stops.push(("the hospital".into(), emergency::beside(&map.nearest_lane(hospital, None).unwrap())));
    for stop in jobs()["cab"]["stops"].as_array().unwrap() {
        let at = map.anchors[stop[1].as_str().unwrap()].at();
        stops.push((format!("the cab to {}", stop[0]), map.nearest_lane(at, None).unwrap().at));
    }
    let wrong: Vec<String> = stops.iter().filter(|s| map.in_junction(s.1)).map(|(what, p)| format!("{what} at {p}")).collect();
    assert!(map.in_junction(Vec2::new(152.0, 253.0)) && of_missions > 100, "{of_missions} places of missions");
    assert!(wrong.is_empty(), "where roads cross:\n{}", wrong.join("\n"));
}

/// Cars of missions that stand on a street: whose, where and which way.
fn on_the_street(map: &Map) -> Vec<(String, Vec2, f32)> {
    let mut all = Vec::new();
    for (id, m) in missions() {
        for (car, c) in &m.cars {
            // Boats, planes and yards: there is no street to look along.
            if let Some(at) = c.at.as_ref().and_then(|p| p.at(map)).filter(|at| map.nearest_lane(*at, Some(c.yaw)).unwrap().off < 9.0) {
                all.push((format!("{id}, {car}"), at, c.yaw));
            }
        }
    }
    assert!(all.len() > 30, "{} cars on a street", all.len());
    all
}

#[test]
fn no_car_of_a_mission_stands_in_the_way() {
    let Some(folder) = exported() else { return };
    let mut map = Map::read(&folder).unwrap();
    map.bus_stops = map::bus_stops(&oc_city::export::City::read(&folder).unwrap());
    // The judge has it towed because it stands there.
    let meant = "contempt-of-kerb, coupe";
    let wrong: Vec<_> = on_the_street(&map).into_iter().filter(|(who, at, _)| map.in_the_way(*at) && who != meant).collect();
    assert!(wrong.is_empty(), "where roads cross, near a crossing or at a bus stop: {wrong:?}");
}

/// The street as full as the game parks it in the early afternoon. The Halden of Last Known Address found no place left there but
/// where two streets cross.
#[test]
fn between_the_parked_cars_of_an_afternoon_every_car_gets_its_place() {
    use map::Standing;
    use oc_economy::parking::{SLOTS, plan};
    let Some(folder) = exported() else { return };
    let mut map = Map::read(&folder).unwrap();
    let city = oc_city::export::City::read(&folder).unwrap();
    let solids = oc_city::collide::World::from_city(&city);
    map.bus_stops = map::bus_stops(&city);
    let half = Vec2::new(0.95, 2.3);
    let street = |at: Vec2, day: u32, parked: bool| -> Vec<Standing> {
        let near = SLOTS.iter().enumerate().filter(|(_, s)| s.at.distance(at) < 80.0);
        let cars = near.filter_map(|(i, s)| plan(s, i, day, 14.0));
        cars.map(|c| Standing { at: c.at, way: map::forward(c.yaw), half, parked }).collect()
    };

    let all = on_the_street(&map);
    // Those of the residents' quests too: `oc-errands` has them stand at the kerb because of this.
    let missions = missions();
    let resident = |who: &str| who.split_once(", ").is_some_and(|(id, _)| missions[id].asked_by.is_some());
    let theirs = all.iter().filter(|(who, ..)| resident(who)).count();
    assert!(theirs >= 9, "{theirs} cars of residents' quests");

    let mut gave_way = 0;
    for (who, at, yaw) in all {
        for day in 0..4 {
            let cars = street(at, day, true);
            let (place, gone) = map.room(&solids, at, map::forward(yaw), &cars);
            assert_eq!(place, at, "{who} on day {day}");
            assert!(gone.len() <= 4, "{} cars have to go for {who}", gone.len());
            let left = cars.iter().enumerate().filter(|(i, _)| !gone.contains(i)).map(|(_, c)| c.at.distance(at));
            let nearest = left.fold(f32::INFINITY, f32::min);
            assert!(nearest > 2.2, "one is left {nearest} m from {who}");
            gave_way += gone.len();
        }
    }
    assert!(gave_way > 40, "{gave_way} cars had to go: the streets are too empty for this test");

    // If nobody gave way it would stand in the way on some days, as it did.
    let (halden, north) = (Vec2::new(156.79, 279.0), Vec2::NEG_Y);
    let full = |day| map.room(&solids, halden, north, &street(halden, day, false)).0;
    assert!((0..12).any(|day| map.in_the_way(full(day))), "the street is not as full as it was");
    // What drives by in the lane takes nobody's place, but what stands in it does.
    let other = |x: f32| [Standing { at: halden + Vec2::new(x, 1.0), way: north, half, parked: false }];
    assert_eq!(map.room(&solids, halden, north, &other(2.875)).0, halden);
    assert!(map.room(&solids, halden, north, &other(0.0)).0.distance(halden) > 6.0);
}

/// A full kerb sent the Halden of Last Known Address 26 m down the street, to where two streets cross.
#[test]
fn a_full_kerb_sends_no_car_where_it_is_in_the_way() {
    let Some(folder) = exported() else { return };
    let mut map = Map::read(&folder).unwrap();
    let city = oc_city::export::City::read(&folder).unwrap();
    let solids = oc_city::collide::World::from_city(&city);
    map.bus_stops = map::bus_stops(&city);
    assert!(map.bus_stops.len() >= 15, "{} bus stops", map.bus_stops.len());

    let (halden, north) = (Vec2::new(156.79, 279.0), Vec2::NEG_Y);
    assert!(map.in_the_way(halden + north * 26.0), "the old place");
    let beside = |metres: f32| map.free_place(&solids, halden, north, |p| p.distance(halden) < metres);
    assert_eq!(beside(0.0), halden);
    assert!(beside(25.0).distance(halden - north * 26.0) < 0.1, "{}", beside(25.0));
    // Everything taken as far as it used to look: on past the crossing roads, along the same street.
    assert!(beside(26.1).distance(halden + north * 45.5) < 0.1, "{}", beside(26.1));
    // Everything taken: it still comes.
    assert_eq!(beside(1000.0), halden);

    let mut wrong = Vec::new();
    for (who, at, yaw) in on_the_street(&map) {
        for full in [6.0, 25.0, 26.1] {
            let p = map.free_place(&solids, at, map::forward(yaw), |p| p.distance(at) < full);
            if p.distance(at) < full || map.in_the_way(p) || map::fits(&solids, p, yaw).is_err() {
                wrong.push(format!("{who} from {at} to {p} with {full} m full"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

mod hacks;

/// Distance from `p` to the segment `a`-`b`.
fn segment_off(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let part = b - a;
    let along = ((p - a).dot(part) / part.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + part * along).distance(p)
}

/// The council letter's two places, measured on the city: Dorrit stands on the pavement, out of the talk's reach from every lane, and
/// the van stops at the kerb. Prints the nearest free places for Dorrit, to choose from.
#[test]
fn the_council_letter_places_are_on_the_pavement_and_the_kerb() {
    let Some(folder) = exported() else { return };
    let map = Map::read(&folder).unwrap();
    let city = oc_city::export::City::read(&folder).unwrap();
    let solids = oc_city::collide::World::from_city(&city);
    let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(assets().join("council-letter.json")).unwrap()).unwrap();
    let xz = |v: &serde_json::Value| Vec2::new(v[0].as_f64().unwrap() as f32, v[1].as_f64().unwrap() as f32);
    let dorrit = xz(&json["people"]["dorrit"]["at"]);
    let stop = json["goals"].as_array().unwrap().iter().find(|g| g["goal"] == "go" && g["car"] == "bench").map(|g| xz(&g["to"])).unwrap();
    // Off every lane's centre: the carriageway is within 3.5 m of it, and the talk's radius is 4 m.
    let lane_off = |p: Vec2| {
        map.lanes
            .iter()
            .filter(|l| !l.turn)
            .flat_map(|l| l.line.windows(2).map(|s| segment_off(p, s[0], s[1])))
            .fold(f32::INFINITY, f32::min)
    };
    let person_ok = |p: Vec2| {
        let pavement = map.pavement(p).map_or(f32::INFINITY, |(at, _, _)| at.distance(p));
        map.on_foot(&solids, p).is_ok() && pavement <= 2.0 && lane_off(p) >= 7.5
    };
    let yaw = -std::f32::consts::FRAC_PI_2;
    let van_ok = |p: Vec2| map.by_car(&solids, p).is_ok() && map::fits(&solids, p, yaw).is_ok() && lane_off(p) <= 4.0 && !map.in_the_way(p);
    let mut people = Vec::new();
    for i in -24..=24 {
        for j in -24..=24 {
            let p = dorrit + Vec2::new(i as f32, j as f32) * 0.5;
            if person_ok(p) {
                people.push(p);
            }
        }
    }
    let by_dorrit = |a: &Vec2, b: &Vec2| a.distance(dorrit).total_cmp(&b.distance(dorrit));
    people.sort_by(by_dorrit);
    eprintln!("dorrit now {dorrit:?} ok={} lane_off={:.1}; stop {stop:?} van_ok={}", person_ok(dorrit), lane_off(dorrit), van_ok(stop));
    eprintln!("nearest free places for Dorrit: {:?}", people.iter().take(8).collect::<Vec<_>>());
    let walk = |p: Vec2| map::way_round(&solids, stop, solids.ground(stop, 1.0, 0.0), p, 40.0).is_some();
    let mut wrong = Vec::new();
    if !person_ok(dorrit) {
        wrong.push(format!("Dorrit at {dorrit:?} is not on a free pavement out of the talk's reach"));
    }
    // The van that brought the player takes them back too: a second one beside it would look the same and not count.
    let vans = json["goals"].as_array().unwrap().iter().filter_map(|g| g["car"].as_str()).all(|car| car == "bench");
    if !vans || json["cars"].as_object().unwrap().len() != 1 {
        wrong.push("the letter has more than one van".to_string());
    }
    if !van_ok(stop) {
        wrong.push(format!("the stop {stop:?} is not a place a van can stand"));
    }
    if !walk(dorrit) {
        wrong.push("no free walk from the stop to Dorrit".to_string());
    }
    assert!(wrong.is_empty(), "{}", wrong.join("; "));
}

mod larkhaven;
mod people;
mod places;
mod side;
