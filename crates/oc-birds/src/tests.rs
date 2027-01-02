//! The rules without the game: a flat country, a lake and a bay, and only those people who a test puts there.

use crate::{
    aviary::{Aviary, FLOCKS, LEVELS, STEP, tenants, where_lives},
    batch::{Batch, Eye, Shapes},
    bird::{Bird, Pose},
    book::{Book, Gaze, PAGES, page_of, page_of_kind},
    frame::{Luck, flat, lift, off_line, turn},
    kinds::Kind,
    places::{Class, LOST, POND, Perch, Places, SEA, Site, ring},
    story::{Birding, HANDFULS, Offer},
    wants::{Din, Hero, Mover, News, Senses, Told},
    water::ON_THE_LAKE,
};
use glam::{Vec2, Vec3};
use oc_city::{
    collide::{Kind as Solid, LAKE, Obb, QUAY, Shore, World},
    export::{Bounds, BoxRow, City, Lamp, Prop, SOLID, Tile, Tree},
};
use std::collections::HashSet;

/// A beach along the whole quay, deep water behind it, and a round hollow with the lake.
fn bed(p: Vec2) -> f32 {
    if p.x > QUAY + 47.0 {
        -20.0
    } else if p.x > QUAY {
        -2.05 * (p.x - QUAY) / 43.5
    } else {
        -2.0 * (1.0 - ring(p)).max(0.0)
    }
}
fn still(p: Vec2) -> f32 {
    if p.x > QUAY + 1.0 {
        SEA
    } else if ring(p) < 1.0 {
        POND
    } else {
        -100.0
    }
}
fn wild(boxes: Vec<Obb>) -> World {
    let mut world = World::from_boxes(boxes);
    world.shore = Some(Shore { bed, wheels: |p, _| p });
    world
}
pub fn lake() -> World {
    wild(Vec::new())
}

struct Scene {
    world: World,
    places: Places,
    movers: Vec<Mover>,
    hero: Option<Hero>,
    eye: Vec3,
    hour: f32,
    rain: f32,
}
impl Scene {
    fn new(places: Places, eye: Vec3) -> Scene {
        Scene { world: lake(), places, movers: Vec::new(), hero: None, eye, hour: 12.0, rain: 0.0 }
    }
    fn senses(&self) -> Senses<'_> {
        Senses {
            solids: &self.world,
            movers: &self.movers,
            hero: self.hero,
            eye: self.eye,
            forward: Vec3::Z,
            hour: self.hour,
            day: 3,
            rain: self.rain,
            swell: &still,
        }
    }
    /// Lets so many seconds pass.
    fn run(&self, aviary: &mut Aviary, seconds: f32) -> Vec<News> {
        let mut told = Told::default();
        for _ in 0..(seconds / STEP) as usize {
            aviary.step(&self.senses(), &self.places, &mut told);
        }
        told.0
    }
    fn first(&self) -> Aviary {
        let mut aviary = Aviary::new(5);
        self.run(&mut aviary, 0.1);
        aviary
    }
}

/// A place with ten high perches in a row and four on the ground, where the kind lives by day.
fn home(class: Class, at: Vec3, kind: Kind) -> Site {
    let high = if matches!(class, Class::Marsh | Class::Beach) { 0 } else { 10 };
    let row = (0..10).map(|i| Perch { at: at + Vec3::X * 0.4 * i as f32, yaw: Some(0.0) });
    let floor = (0..4).map(|i| Perch { at: Vec3::new(at.x + i as f32, 0.0, at.z + 2.0), yaw: None });
    let perches: Vec<Perch> = if high == 0 { row.collect() } else { row.chain(floor).collect() };
    let site = Site { class, at, perches, high, clear: at.y + 2.5, luck: 0 };
    let lucky = (0..500).map(|luck| Site { luck, ..site.clone() });
    lucky.into_iter().find(|s| tenants(s, 12.0).is_some_and(|t| t.0 == kind)).expect("nobody of this kind lives in such a place")
}
fn only(site: Site) -> Places {
    Places { sites: vec![site], ..Places::default() }
}
fn walker(at: Vec3, velocity: Vec3) -> Mover {
    Mover { at, velocity, ..Mover::default() }
}
fn sitting(aviary: &Aviary) -> usize {
    aviary.all().filter(|b| !b.pose.flies() && !b.air).count()
}

#[test]
fn every_kind_has_its_facts_its_page_and_a_shape_of_its_size() {
    let names: HashSet<&str> = Kind::ALL.iter().map(|k| k.name()).collect();
    assert_eq!(names.len(), Kind::ALL.len());
    let shapes = Shapes::default();
    for (i, kind) in Kind::ALL.into_iter().enumerate() {
        let f = kind.facts();
        assert_eq!(kind as usize, i);
        assert!(Kind::named(f.name) == Some(kind) && page_of_kind(kind).is_some(), "{} is in no book", f.name);
        assert!(f.simple < f.drawn && f.known < f.drawn, "{} is known before it is seen", f.name);
        for near in [true, false] {
            let mut out = Batch::default();
            let b = Bird { size: 1.0, phase: 0.0, ..Bird::new(kind, Vec3::ZERO, 0.0, &mut Luck(1)) };
            shapes.pose(&b, near, 0.0, &mut out);
            assert!(!out.positions.is_empty() && out.positions.len().is_multiple_of(4));
            assert!(out.positions.iter().flatten().all(|x| x.is_finite()), "{} has holes", f.name);
            let high = out.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            assert!(high > f.girth.1 * 0.9 && high < 1.7, "{} is {high} m high", f.name);
            // Most of it is where a shot is looked for.
            let far = out.positions.iter().map(|p| Vec3::from(*p).distance(b.middle())).sum::<f32>() / out.positions.len() as f32;
            assert!(far < f.girth.0 * 1.8, "{} is {far} m round its middle", f.name);
        }
    }
    assert!(PAGES.iter().enumerate().all(|(i, p)| page_of(p.id) == Some(i)));
}

#[test]
fn perches_lie_on_what_the_city_has() {
    let row = |centre: [f32; 3], size: [f32; 3], flags: u8| BoxRow { centre, size, yaw: 0.0, pitch: 0.0, colour: 0, flags, facade: -1 };
    let edge = row([60.0, 8.0, 0.0], [12.0, 0.9, 0.25], SOLID);
    let wire = row([0.0, 4.3, 60.0], [12.0, 0.05, 0.05], 0);
    let prop = |kind: &str, x: f32| Prop { kind: kind.into(), x, y: 0.1, z: -40.0, yaw: 0.0 };
    let bounds = Bounds { min_x: -200.0, min_z: -200.0, max_x: 200.0, max_z: 200.0 };
    let tile = Tile {
        houses: Vec::new(),
        known: Vec::new(),
        key: "0,0".into(),
        bounds,
        roads: vec![],
        slabs: vec![],
        flats: vec![],
        boxes: vec![edge, wire, row([90.0, 2.6, -40.0], [5.0, 0.12, 2.0], 0)],
        trees: vec![Tree { x: -30.0, z: 10.0, scale: 1.0, yaw: 0.3, species: 0, crown: 0 }],
        facades: vec![],
        sites: 0,
        // The second bench stands in a bus shelter.
        props: vec![prop("bin", 30.0), prop("bench", -60.0), prop("bench", 90.0)],
        lamps: vec![Lamp { x: 10.0, z: 0.0, bulb: [11.0, 5.3, 0.0] }],
        signal_poles: vec![],
    };
    let city = City { tiles: vec![tile], ..City::default() };
    let roof = Obb::new(Vec3::from(edge.centre), Vec3::from(edge.size), 0.0, 0.0, Solid::Solid);
    let places = Places::find(&city, &wild(vec![roof]));
    let of = |class: Class| places.sites.iter().find(|s| s.class == class).unwrap_or_else(|| panic!("no {class:?}"));
    for (class, low, high) in [(Class::Crown, 1.5, 4.6), (Class::Wire, 4.32, 4.33), (Class::Edge, 8.44, 8.46), (Class::Lamp, 5.4, 5.5)] {
        let site = of(class);
        assert!(site.high >= 2 && site.clear > site.at.y);
        assert!(site.perches[..site.high].iter().all(|p| (low..high).contains(&p.at.y)), "{class:?}: {:?}", site.perches);
        assert!(site.perches[site.high..].iter().all(|p| p.at.y.abs() < 0.01));
    }
    assert!(of(Class::Wire).perches.iter().all(|p| p.at.x.abs() <= 6.0 && p.at.z == 60.0));
    assert_eq!(of(Class::Bin).high, 1);
    // A tub beside the bench, and Marten's corner at the lake; all of it is solid.
    assert!(places.watcher.is_some_and(|w| ring(flat(w.at)) > 1.0));
    assert_eq!((places.tubs.len(), places.solids().len()), (2, 4));
    assert!(places.sites.iter().any(|s| s.class == Class::Beach));
    // The parrot sits on the arm of a lamp: over the light nobody below would see it.
    assert_eq!(places.lost.len(), 3);
    assert!(places.lost.iter().all(|p| (10.2..10.7).contains(&p.at.x) && (5.4..5.5).contains(&p.at.y)), "{:?}", places.lost);
}

#[test]
fn a_flock_goes_up_from_a_runner_and_comes_back() {
    let site = home(Class::Edge, Vec3::new(30.0, 0.5, 0.0), Kind::Starling);
    let mut scene = Scene::new(only(site), Vec3::new(0.0, 2.0, -5.0));
    let mut aviary = scene.first();
    let many = aviary.all().count();
    assert!((5..=8).contains(&many) && sitting(&aviary) == many);
    // Somebody who strolls by far enough away means nothing.
    scene.movers = vec![walker(Vec3::new(30.0, 0.0, -9.0), Vec3::X)];
    scene.run(&mut aviary, 1.0);
    assert!(sitting(&aviary) > 0);
    scene.movers = vec![walker(Vec3::new(31.0, 0.0, -3.0), Vec3::X * 6.0)];
    let news = scene.run(&mut aviary, 1.5);
    assert_eq!(sitting(&aviary), 0);
    assert!(news.iter().any(|n| matches!(n, News::Sound { name: "flutter", .. })));
    scene.movers.clear();
    scene.run(&mut aviary, 25.0);
    assert!(sitting(&aviary) >= many - 2, "{} of {many} sit again", sitting(&aviary));
    assert_eq!(aviary.all().count(), many);
}

#[test]
fn shots_cars_and_helicopters_scare_but_what_stands_or_passes_below_does_not() {
    let kinds = [(Kind::Parrot, Class::Slim, 7.0), (Kind::Crow, Class::Edge, 9.0)];
    for (kind, class, high) in kinds {
        let at = Vec3::new(40.0, high, 0.0);
        let mut scene = Scene::new(only(home(class, at, kind)), Vec3::new(0.0, 2.0, 0.0));
        let car = Mover { at: Vec3::new(41.0, 0.7, 0.0), half: Vec3::new(1.0, 0.7, 2.2), ..Mover::default() };
        scene.movers = vec![car, walker(Vec3::new(41.0, 0.0, -2.0), Vec3::X * 1.4)];
        let mut aviary = scene.first();
        scene.run(&mut aviary, 1.0);
        assert!(sitting(&aviary) > 0, "{} goes up from a parked car", kind.name());
        scene.movers = vec![Mover { at: at + Vec3::Y * 25.0, velocity: Vec3::X * 20.0, flies: true, ..car }];
        scene.run(&mut aviary, 1.0);
        assert_eq!(sitting(&aviary), 0, "{} does not mind a helicopter", kind.name());

        scene.movers.clear();
        let mut aviary = scene.first();
        aviary.hear(at + Vec3::X * 84.0, Din::Shot);
        scene.run(&mut aviary, 1.0);
        assert_eq!(sitting(&aviary), 0, "{} does not hear a shot", kind.name());
    }
}

#[test]
fn birds_get_used_to_those_who_only_pass_by() {
    let site = home(Class::Edge, Vec3::new(30.0, 0.5, 0.0), Kind::Starling);
    let mut scene = Scene::new(only(site), Vec3::new(0.0, 2.0, -5.0));
    let mut aviary = scene.first();
    // Somebody walks past all the time, an arm's length from the flock.
    scene.movers = vec![walker(Vec3::new(31.0, 0.0, -1.5), Vec3::X * 1.4)];
    scene.run(&mut aviary, 1.0);
    assert_eq!(sitting(&aviary), 0);
    scene.run(&mut aviary, 120.0);
    let (mut flights, mut sat) = (0, 0);
    for _ in 0..60 {
        let news = scene.run(&mut aviary, 1.0);
        flights += news.iter().filter(|n| matches!(n, News::Sound { name: "flutter", .. })).count();
        sat += usize::from(sitting(&aviary) > 0);
    }
    assert!(flights <= 2 && sat >= 30, "{flights} flights, and somebody sits for {sat} s of 60");
    // A shot is a shot.
    aviary.hear(Vec3::new(40.0, 0.0, 0.0), Din::Shot);
    scene.run(&mut aviary, 1.0);
    assert_eq!(sitting(&aviary), 0);
}

#[test]
fn nobody_appears_before_the_eyes_of_whoever_flies_past() {
    let site = home(Class::Edge, Vec3::new(0.0, 6.0, 260.0), Kind::Sparrow);
    let mut scene = Scene::new(only(site), Vec3::Y * 9.0);
    let mut aviary = scene.first();
    // 90 metres a second, straight at them.
    while scene.eye.z < 235.0 {
        scene.eye.z += 3.0;
        scene.run(&mut aviary, STEP * 1.1);
        if aviary.all().count() > 0 {
            let far = 260.0 - scene.eye.z;
            assert!(far > 66.0, "they come at {far} m");
            return;
        }
    }
}

#[test]
fn after_a_jump_birds_sit_in_the_nearest_tree_too_but_none_comes_to_it_later() {
    let site = home(Class::Crown, Vec3::new(0.0, 7.0, 8.0), Kind::Cardinal);
    let mut scene = Scene::new(only(site), Vec3::new(0.0, 2.0, -92.0));
    let mut aviary = scene.first();
    // So fast that no flock has settled on the way: whoever then stands before the empty tree sees none come out of nothing.
    for _ in 0..4 {
        scene.eye.z += 23.0;
        scene.run(&mut aviary, STEP * 1.5);
    }
    scene.run(&mut aviary, 3.0);
    let there = |aviary: &Aviary| aviary.all().filter(|b| b.kind == Kind::Cardinal).count();
    assert_eq!(there(&aviary), 0);
    assert!(there(&scene.first()) > 0, "the tree in front is empty");
}

#[test]
fn few_are_near_and_nobody_is_far_away() {
    let sites = (0..200).map(|i| home(Class::Edge, Vec3::new(20.0 + (i % 20) as f32 * 4.0, 6.0, (i / 20) as f32 * 9.0), Kind::Sparrow));
    let mut scene = Scene::new(Places { sites: sites.collect(), ..Places::default() }, Vec3::new(0.0, 2.0, 40.0));
    let mut aviary = scene.first();
    scene.run(&mut aviary, 10.0);
    assert_eq!(aviary.groups(), FLOCKS);
    assert!(aviary.all().count() <= FLOCKS * 10);
    // For a weak machine there are fewer from the start.
    let mut few = Aviary::new(5);
    few.flocks = LEVELS[0];
    scene.run(&mut few, 10.0);
    assert_eq!(few.groups(), LEVELS[0]);
    // Out in the fields at noon, away from everything.
    scene.eye = Vec3::new(-1700.0, 2.0, -1500.0);
    scene.run(&mut aviary, 2.0);
    assert_eq!(aviary.groups(), 0);
}

#[test]
fn the_same_seed_gives_the_same_birds() {
    let scene = Scene::new(only(home(Class::Slim, Vec3::new(30.0, 6.0, 0.0), Kind::Parrot)), Vec3::Y * 2.0);
    let run = || {
        let mut aviary = scene.first();
        aviary.hear(Vec3::new(30.0, 0.0, 9.0), Din::Shot);
        let news = scene.run(&mut aviary, 20.0);
        (news.len(), aviary.all().map(|b| b.at).collect::<Vec<_>>())
    };
    assert_eq!(run(), run());
}

#[test]
fn a_bird_that_is_shot_falls_and_gets_up_again_and_nobody_gains() {
    let at = Vec3::new(30.0, 6.0, 0.0);
    let scene = Scene::new(only(home(Class::Edge, at, Kind::Hawk)), Vec3::Y * 2.0);
    let mut aviary = scene.first();
    let target = aviary.all().next().unwrap().middle();
    let mut told = Told::default();
    assert_eq!(aviary.shot(target - Vec3::Z * 20.0 + Vec3::Y * 4.0, target + Vec3::Z * 20.0 + Vec3::Y * 4.0, &mut told), None);
    // The shot flies on, but it is the bird's own place that counts.
    assert_eq!(aviary.shot(target - Vec3::Z * 20.0, target + Vec3::Z * 20.0, &mut told), Some((Kind::Hawk, target)));
    assert!(matches!(told.0[..], [News::Struck(_)]));
    let mut news = scene.run(&mut aviary, 4.0);
    let down = *aviary.all().next().unwrap();
    assert!(down.pose == Pose::Limp && down.at.y < 0.01, "it lies at {}", down.at);
    news.extend(scene.run(&mut aviary, 10.0));
    let up = *aviary.all().next().unwrap();
    assert!(up.stun <= 0.0 && up.at.y > 3.0, "it is at {}", up.at);
    assert!(!news.iter().any(|n| matches!(n, News::Pay { .. })));
}

#[test]
fn ducklings_keep_behind_their_mother_and_oats_bring_them_all() {
    let bank = Vec3::new(-215.0, 0.0, 566.0);
    let scene = Scene::new(Places::default(), bank + Vec3::Y * 2.0);
    let mut aviary = scene.first();
    scene.run(&mut aviary, 30.0);
    let row: Vec<Vec3> = aviary.all().take(6).map(|b| b.at).collect();
    assert_eq!(aviary.all().filter(|b| b.kind == Kind::Duckling).count(), 5);
    assert!(row.windows(2).all(|w| w[0].distance(w[1]) < 1.6), "the row is {row:?}");
    // Vultures go round over the hills behind.
    let lake: Vec<Vec3> = aviary.all().filter(|b| b.kind != Kind::Vulture).map(|b| b.at).collect();
    assert_eq!(lake.len(), ON_THE_LAKE);
    assert!(lake.iter().all(|at| ring(flat(*at)) < 0.9 && (at.y - POND).abs() < 0.01), "they are at {lake:?}");

    assert_eq!(aviary.feeding(Vec2::new(300.0, 0.0)), None);
    let oats = aviary.feeding(flat(bank)).expect("nobody wants oats");
    let away = |a: &Aviary| a.all().filter(|b| b.kind == Kind::Duck).map(|b| flat(b.at).distance(oats)).sum::<f32>();
    let before = away(&aviary);
    aviary.throw(oats);
    scene.run(&mut aviary, 20.0);
    assert!(away(&aviary) < before * 0.7, "{} m, and {before} m before", away(&aviary));
}

#[test]
fn sandpipers_are_on_the_beach_in_front_and_not_at_its_other_end() {
    let row = |z: f32| home(Class::Beach, Vec3::new(QUAY + 40.0, SEA, z), Kind::Sandpiper);
    let mut scene =
        Scene::new(Places { sites: vec![row(-540.0), row(-480.0), row(-420.0)], ..Places::default() }, Vec3::new(QUAY + 25.0, 1.0, -420.0));
    let mut aviary = scene.first();
    for z in [-420.0, -480.0, -540.0] {
        scene.eye.z = z;
        scene.run(&mut aviary, 0.1);
        let troop: Vec<f32> = aviary.all().filter(|b| b.kind == Kind::Sandpiper).map(|b| (b.at.z - z).abs()).collect();
        assert!(troop.len() == 8 && troop.iter().all(|far| *far < 15.0), "at {z}: {troop:?}");
    }
}

#[test]
fn sandpipers_keep_to_the_edge_of_the_water() {
    let line = Vec3::new(QUAY + 41.0, SEA + 0.05, -400.0);
    let scene = Scene::new(only(home(Class::Beach, line, Kind::Sandpiper)), Vec3::new(600.0, 1.0, -400.0));
    let mut aviary = scene.first();
    scene.run(&mut aviary, 20.0);
    assert_eq!(aviary.all().count(), 8);
    for b in aviary.all() {
        assert!((-0.3..0.4).contains(&(b.at.y - SEA)), "one stands at {}", b.at);
    }
    let before = aviary.all().next().unwrap().at.z;
    aviary.hear(Vec3::new(640.0, 0.0, -395.0), Din::Shot);
    scene.run(&mut aviary, 12.0);
    let after = aviary.all().next().unwrap();
    assert!((after.at.z - before).abs() > 15.0 && !after.pose.flies(), "from {before} to {}", after.at);
}

#[test]
fn cormorants_dive_and_dry_and_the_osprey_fishes() {
    // Two moles: one of them is the osprey's.
    let at = |z: f32| Vec3::new(630.0, 0.6, z);
    let mut sites = vec![home(Class::Harbour, at(0.0), Kind::Cormorant), home(Class::Harbour, at(60.0), Kind::Cormorant)];
    sites[1].luck += 1;
    let scene = Scene::new(Places { sites, ..Places::default() }, Vec3::new(600.0, 2.0, 30.0));
    let mut aviary = scene.first();
    let (mut splashes, mut dries, mut dived, mut stoops, mut eats) = (0, false, false, false, false);
    for _ in 0..900 {
        let news = scene.run(&mut aviary, 0.21);
        splashes += news.iter().filter(|n| matches!(n, News::Splash { .. })).count();
        for b in aviary.all() {
            assert!(b.at.is_finite());
            match b.kind {
                Kind::Osprey => {
                    stoops |= b.pose == Pose::Stoop;
                    eats |= b.holds && !b.air;
                }
                _ => {
                    dries |= b.pose == Pose::Dry;
                    dived |= b.hidden;
                }
            }
        }
    }
    assert!(splashes > 10 && dries && dived && stoops && eats, "{splashes} {dries} {dived} {stoops} {eats}");
}

#[test]
fn the_great_flock_turns_as_one_at_sunset_only() {
    let mut scene = Scene::new(Places::default(), Vec3::new(-190.0, 2.0, 450.0));
    let big = |a: &Aviary| a.all().filter(|b| b.kind == Kind::Starling).copied().collect::<Vec<_>>();
    assert!(big(&scene.first()).is_empty());
    scene.hour = 19.0;
    let mut aviary = scene.first();
    for _ in 0..60 {
        scene.run(&mut aviary, 0.5);
        let all = big(&aviary);
        assert!(all.len() > 50);
        let middle = all.iter().map(|b| b.at).sum::<Vec3>() / all.len() as f32;
        assert!(all.iter().all(|b| b.at.distance(middle) < 55.0 && b.at.y > 8.0));
        assert!(all.iter().all(|b| b.velocity.length() < 45.0), "one flies like a bullet");
    }
    // Night comes, and they go to bed.
    scene.hour = 21.0;
    scene.run(&mut aviary, 30.0);
    assert!(big(&aviary).is_empty());
}

#[test]
fn the_great_flock_gathers_and_leaves_bird_by_bird() {
    let mut scene = Scene::new(Places::default(), Vec3::new(-190.0, 2.0, 450.0));
    // Where those are that one can see.
    let seen = |a: &Aviary| a.all().filter(|b| b.kind == Kind::Starling && !b.hidden).map(|b| b.at).collect::<Vec<_>>();
    scene.hour = 17.9;
    let mut aviary = scene.first();
    // The sun goes down as it always does, and nobody looks away.
    scene.hour = 18.05;
    scene.run(&mut aviary, 3.0);
    let few = seen(&aviary).len();
    assert!((1..12).contains(&few), "{few} are there at once");
    scene.run(&mut aviary, 30.0);
    let all = seen(&aviary);
    assert_eq!(all.len(), 64);

    // A helicopter goes through it, and they open before it.
    let at = all.iter().sum::<Vec3>() / all.len() as f32;
    scene.movers = vec![Mover { at, velocity: Vec3::X * 20.0, half: Vec3::new(1.2, 1.4, 3.0), flies: true, ..Mover::default() }];
    for _ in 0..20 {
        scene.run(&mut aviary, 0.25);
        let near = seen(&aviary).iter().map(|b| b.distance(at + Vec3::Y * 1.4)).fold(f32::MAX, f32::min);
        assert!(near > 9.9, "one is {near} m from the helicopter");
    }
    scene.movers.clear();

    // Rain sends them to bed: they fly away, and do not turn round when it stops.
    scene.rain = 0.8;
    scene.run(&mut aviary, 2.0);
    scene.rain = 0.0;
    let before = seen(&aviary);
    scene.run(&mut aviary, 20.0);
    let after = seen(&aviary);
    assert!(after.len() == 64 && after[0].x < before[0].x - 60.0, "from {} to {}", before[0], after[0]);
}

#[test]
fn a_v_of_geese_goes_over_high_up_and_away() {
    let mut scene = Scene::new(Places::default(), Vec3::new(300.0, 2.0, 0.0));
    scene.hour = 17.0;
    let mut aviary = scene.first();
    let geese = |a: &Aviary| a.all().filter(|b| b.kind == Kind::Goose).copied().collect::<Vec<_>>();
    let far = |all: &[Bird]| all.iter().map(|b| flat(b.at).distance(flat(scene.eye))).fold(f32::MAX, f32::min);
    assert!(geese(&aviary).len() >= 9 && far(&geese(&aviary)) > 520.0, "they are seen to appear");
    scene.run(&mut aviary, 33.0);
    let over = geese(&aviary);
    assert!(far(&over) < 90.0 && over.iter().all(|b| b.at.y > 120.0));
    let yaw = over[0].yaw;
    assert!(over.iter().all(|b| turn(yaw, b.yaw).abs() < 0.5));
    scene.run(&mut aviary, 35.0);
    // The same hour has no second one.
    assert!(geese(&aviary).is_empty());
}

#[test]
fn night_belongs_to_owls_and_bats_and_rain_makes_all_silent() {
    let owl = home(Class::Crown, Vec3::new(30.0, 4.0, 0.0), Kind::Owl);
    let mut scene = Scene::new(Places { sites: vec![owl], lights: vec![Vec3::new(0.0, 5.3, 25.0)], ..Places::default() }, Vec3::Y * 2.0);
    let day = scene.first();
    assert!(day.all().all(|b| b.kind == Kind::Owl));
    scene.hour = 23.0;
    let mut night = scene.first();
    let news = scene.run(&mut night, 150.0);
    assert!(night.all().any(|b| b.kind == Kind::Bat));
    assert!(news.iter().any(|n| matches!(n, News::Sound { name: "hoot", .. })));
    assert!(night.all().filter(|b| b.kind == Kind::Bat).all(|b| b.at.distance(Vec3::new(0.0, 5.3, 25.0)) < 16.0));

    let mut scene = Scene::new(only(home(Class::Edge, Vec3::new(30.0, 5.0, 0.0), Kind::Sparrow)), Vec3::Y * 2.0);
    // So early that no geese are on their way yet.
    scene.hour = 6.0;
    let mut aviary = scene.first();
    assert!(scene.run(&mut aviary, 40.0).iter().any(|n| matches!(n, News::Sound { name: "birdsong", .. })));
    scene.rain = 0.8;
    scene.run(&mut aviary, 12.0);
    assert!(scene.run(&mut aviary, 40.0).is_empty());
}

#[test]
fn a_hawk_sits_for_half_a_minute_between_its_rounds() {
    let scene = Scene::new(only(home(Class::Edge, Vec3::new(40.0, 14.0, 0.0), Kind::Hawk)), Vec3::Y * 2.0);
    let mut aviary = scene.first();
    let (mut stays, mut stay) = (Vec::new(), 0);
    for _ in 0..240 {
        scene.run(&mut aviary, 1.0);
        // Down at its perches; from one to the next it hops.
        if aviary.all().all(|b| b.at.y < 17.0) {
            stay += 1;
        } else if stay > 0 {
            stays.push(std::mem::take(&mut stay));
        }
    }
    assert!(stays.len() >= 3 && stays.iter().all(|s| (25..50).contains(s)), "it was down for {stays:?} s");
}

#[test]
fn crows_open_a_bin_and_do_not_leave_a_hawk_alone() {
    let mut scene = Scene::new(only(home(Class::Bin, Vec3::new(20.0, 0.9, 0.0), Kind::Crow)), Vec3::Y * 2.0);
    // A bin has one lid.
    let bin = &mut scene.places.sites[0];
    bin.perches.drain(1..10);
    bin.high = 1;
    let mut aviary = scene.first();
    let news = scene.run(&mut aviary, 60.0);
    assert!(news.iter().any(|n| matches!(n, News::Dust { .. })), "the bin is still shut");

    let sites = vec![home(Class::Edge, Vec3::new(30.0, 9.0, 0.0), Kind::Crow), home(Class::Edge, Vec3::new(60.0, 14.0, 0.0), Kind::Hawk)];
    let scene = Scene::new(Places { sites, ..Places::default() }, Vec3::Y * 2.0);
    let mut aviary = scene.first();
    let mut near = f32::MAX;
    for _ in 0..240 {
        scene.run(&mut aviary, 0.21);
        let hawk = aviary.all().find(|b| b.kind == Kind::Hawk).unwrap().at;
        near = aviary.all().filter(|b| b.kind == Kind::Crow).map(|b| b.at.distance(hawk)).fold(near, f32::min);
    }
    assert!(near < 6.0, "no crow comes nearer than {near} m");
}

#[test]
fn a_page_is_filled_by_a_long_look_or_a_picture_and_paid_once() {
    let (duck, owl) = (page_of("duck").unwrap(), page_of("owl").unwrap());
    let gaze = Gaze { eye: Vec3::Y * 2.0, forward: Vec3::Z };
    let there = [(duck, Vec3::new(0.0, 1.5, 20.0)), (owl, Vec3::new(30.0, 2.0, 5.0))];
    let mut book = Book::default();
    let look = |book: &mut Book, world: &World, times: usize| {
        (0..times).filter_map(|_| book.watch(&gaze, world, there.into_iter(), 0.2)).collect::<Vec<_>>()
    };
    let wall = wild(vec![Obb::new(Vec3::new(0.0, 2.0, 10.0), Vec3::new(4.0, 4.0, 0.3), 0.0, 0.0, Solid::Solid)]);
    assert!(look(&mut book, &wall, 20).is_empty());
    assert!(look(&mut book, &lake(), 4).is_empty());
    // Out of sight for a moment, and it is still the same duck.
    assert!(look(&mut book, &wall, 1).is_empty());
    assert_eq!(look(&mut book, &lake(), 4), [duck]);
    // The owl is too far to the side for this picture, and too far away for the eye alone.
    assert_eq!(book.picture(&gaze, 1.0, &lake(), there.into_iter()), [duck]);
    let zoomed = Gaze { eye: gaze.eye, forward: Vec3::new(1.0, 0.0, 0.0) };
    let far = [(owl, Vec3::new(120.0, 2.0, 0.0))];
    assert!(book.picture(&zoomed, 1.0, &lake(), far.into_iter()).is_empty());
    assert_eq!(book.picture(&zoomed, 0.2, &lake(), far.into_iter()), [owl]);
    // Two pages and two pictures.
    assert_eq!((book.settle(), book.settle()), (60, 0));
    assert_eq!(Book::load(&book.kept()).seen, book.seen);
    for p in 0..PAGES.len() {
        let at = [(p, Vec3::new(0.0, 2.0, 5.0))];
        book.picture(&gaze, 1.0, &lake(), at.into_iter());
    }
    assert_eq!(book.settle(), 2 * 21 * 15 + 100 + 600);
    assert_eq!(book.missing(0), None);
}

/// Three lamps in a row, a tub and Marten.
fn errand() -> Scene {
    let post = Vec3::new(-206.0, 0.0, 560.0);
    let mut places = Places { tubs: vec![post + Vec3::X * 4.0], ..Places::default() };
    places.lost = (0..3).map(|i| Perch { at: Vec3::new(-150.0 + 40.0 * i as f32, 5.5, 470.0), yaw: None }).collect();
    let stand = crate::places::Stand { at: post, yaw: 0.0 };
    (places.watcher, places.telescope) = (Some(stand), Some(stand));
    let mut scene = Scene::new(places, post);
    scene.hero = Some(Hero { at: post, on_foot: true, ..Hero::default() });
    scene
}
fn go(scene: &mut Scene, story: &mut Birding, to: Vec3, seconds: f32) -> Vec<News> {
    scene.eye = to + Vec3::Y * 2.0;
    scene.hero = Some(Hero { at: to, on_foot: true, ..Hero::default() });
    let mut told = Told::default();
    (0..(seconds / STEP) as usize).for_each(|_| story.step(&scene.senses(), &scene.places, &mut told));
    told.0
}
fn does(scene: &Scene, story: &mut Birding, aviary: &mut Aviary) -> (Option<Offer>, Vec<News>) {
    let (hero, mut told) = (scene.hero.unwrap(), Told::default());
    let offer = story.offer(&hero, scene.places.watcher.map(|w| w.at), &scene.places, aviary);
    if let Some(offer) = offer {
        story.takes(offer, &hero, &scene.senses(), &scene.places, aviary, &mut told);
    }
    (offer, told.0)
}
fn paid(news: &[News]) -> i64 {
    news.iter().map(|n| if let News::Pay { amount, .. } = n { *amount } else { 0 }).sum()
}

#[test]
fn the_lost_parrot_is_led_home_and_what_it_said_is_true() {
    let (mut scene, mut story) = (errand(), Birding::default());
    let mut aviary = scene.first();
    let lamps: Vec<Vec3> = scene.places.lost.iter().map(|p| Vec3::new(p.at.x, 0.0, p.at.z + 1.0)).collect();
    // The flowers are flowers before one knows.
    let (post, tub) = (scene.places.watcher.unwrap().at, scene.places.tubs[0]);
    go(&mut scene, &mut story, tub, 0.1);
    assert_ne!(does(&scene, &mut story, &mut aviary).0, Some(Offer::Flowers));

    for (i, lamp) in lamps.iter().enumerate() {
        let news = go(&mut scene, &mut story, *lamp, 12.0);
        assert!(news.iter().any(|n| matches!(n, News::Speak { .. })), "it says nothing on lamp {i}");
        assert_eq!(does(&scene, &mut story, &mut aviary).0, Some(Offer::Arm), "lamp {i}");
        assert!(story.wanted(&scene.places).is_some());
    }
    go(&mut scene, &mut story, lamps[2], 4.0);
    let pet = story.pet.unwrap();
    assert!(!pet.air && (1.3..1.7).contains(&pet.at.y), "it is at {}", pet.at);

    // Water is nothing for it.
    scene.hero.as_mut().unwrap().swims = true;
    let mut told = Told::default();
    story.step(&scene.senses(), &scene.places, &mut told);
    assert!(told.0.iter().any(|n| matches!(n, News::Tell { .. })));
    go(&mut scene, &mut story, lamps[2], 10.0);
    assert_eq!(does(&scene, &mut story, &mut aviary).0, Some(Offer::Arm));

    go(&mut scene, &mut story, tub, 1.0);
    let (offer, news) = does(&scene, &mut story, &mut aviary);
    assert_eq!((offer, paid(&news)), (Some(Offer::Flowers), 120));
    go(&mut scene, &mut story, post, 1.0);
    // First the book, then the parrot; and it is paid for once.
    let gains: Vec<i64> = (0..5).map(|_| paid(&does(&scene, &mut story, &mut aviary).1)).collect();
    assert_eq!(gains, [0, 200, 0, 0, 0]);
    assert_eq!(story.wanted(&scene.places), None);
    let again = Birding::load(Some(&story.save()));
    assert_eq!((again.save(), again.has_book, again.oats), (story.save(), true, HANDFULS));
}

/// The play script goes to the lamps by itself; an arm reaches 3.4 m.
#[test]
fn the_play_script_goes_to_the_parrots_lamps() {
    let script = include_str!("../../../scripts/play/birds-parrot.txt");
    let steps = script.lines().filter_map(|l| l.strip_prefix("place "));
    let places: Vec<Vec2> = steps
        .map(|l| {
            let mut n = l.split(' ').map(|n| n.parse().unwrap());
            Vec2::new(n.next().unwrap(), n.next().unwrap())
        })
        .collect();
    for (lamp, at) in LOST.iter().zip(&places) {
        assert!(lamp.distance(*at) < 2.0, "the script stands at {at}, the lamp at {lamp}");
    }
    assert!(places.len() > LOST.len());
}

#[test]
fn the_parrot_is_seen_to_fly_away_and_rides_on_the_shoulder() {
    let (mut scene, mut story) = (errand(), Birding::default());
    let mut aviary = scene.first();
    // As far apart as the lamps of the city are.
    scene.places.lost[1].at.x = scene.places.lost[0].at.x + 190.0;
    let lamp = scene.places.lost[0].at.with_y(0.0);
    go(&mut scene, &mut story, lamp, 1.0);
    assert_eq!(does(&scene, &mut story, &mut aviary).0, Some(Offer::Arm));
    go(&mut scene, &mut story, lamp, 4.0);
    assert!(story.pet.is_some_and(|p| p.air && p.at.x > lamp.x + 10.0), "it is gone before one's eyes");
    go(&mut scene, &mut story, lamp, 30.0);
    assert!(story.pet.is_none(), "it is never too far away");
    let second = scene.places.lost[1].at;
    go(&mut scene, &mut story, second.with_y(0.0), 0.1);
    assert_eq!(does(&scene, &mut story, &mut aviary).0, Some(Offer::Arm));
    let third = scene.places.lost[2].at.with_y(0.0);
    go(&mut scene, &mut story, third, 60.0);
    assert_eq!(does(&scene, &mut story, &mut aviary).0, Some(Offer::Arm));
    go(&mut scene, &mut story, third, 5.0);
    // The player has gone on since the last step: it goes with them, into a car it does not, and it is not drawn on the dead.
    let on = third + Vec3::X * 0.3;
    let pet = story.drawn(0.5, Some((on, 0.0, true))).expect("it is not to be seen");
    assert!((pet.at - on - Vec3::new(0.19, 1.47, -0.03)).length() < 1e-3, "it is at {}", pet.at - on);
    assert!(story.drawn(0.5, Some((on, 0.0, false))).is_none() && story.drawn(0.5, None).is_none());
}

#[test]
fn the_flowers_are_reached_beside_marten() {
    let mut scene = errand();
    let mut aviary = scene.first();
    let post = scene.places.watcher.unwrap().at;
    scene.places.tubs[0] = post + Vec3::X * 2.1;
    let kept = serde_json::json!({ "has_book": true, "knows": true, "asked": true, "oats": 6 });
    let mut story = Birding::load(Some(&kept));
    go(&mut scene, &mut story, post + Vec3::X * 0.5, 0.1);
    assert_eq!(does(&scene, &mut story, &mut aviary).0, Some(Offer::Talk));
    go(&mut scene, &mut story, post + Vec3::X * 1.4, 0.1);
    let (offer, news) = does(&scene, &mut story, &mut aviary);
    assert_eq!((offer, paid(&news)), (Some(Offer::Flowers), 120));
    // Once, and after a save as well.
    let mut again = Birding::load(Some(&story.save()));
    go(&mut scene, &mut again, post + Vec3::X * 1.4, 0.1);
    assert_eq!(does(&scene, &mut again, &mut aviary).0, Some(Offer::Talk));
}

#[test]
fn oats_are_thrown_from_the_bank_and_run_out() {
    let (mut scene, mut story) = (errand(), Birding::default());
    let mut aviary = scene.first();
    let bank = Vec3::new(-225.0, 0.0, 566.0);
    go(&mut scene, &mut story, bank, 0.1);
    assert_eq!(does(&scene, &mut story, &mut aviary).0, None);
    (story.has_book, story.oats) = (true, HANDFULS);
    for left in (0..HANDFULS).rev() {
        assert_eq!((does(&scene, &mut story, &mut aviary).0, story.oats), (Some(Offer::Oats), left));
    }
    assert_eq!(does(&scene, &mut story, &mut aviary).0, None);
}

#[test]
fn marten_does_not_talk_to_whoever_shoots_at_birds() {
    let (scene, mut story) = (errand(), Birding::default());
    let mut aviary = scene.first();
    let mut told = Told::default();
    story.shot_a_bird(scene.eye + Vec3::X * 20.0, &scene.places, &scene.senses(), &mut told);
    does(&scene, &mut story, &mut aviary);
    assert!(!story.has_book);
}

#[test]
fn nothing_behind_the_eye_is_drawn_and_a_dive_hides() {
    let shapes = Shapes::default();
    let eye = Eye { at: Vec3::Y, forward: Vec3::Z, time: 0.0 };
    let drawn = |at: Vec3, hidden: bool| {
        let mut out = Batch::default();
        shapes.draw(&Bird { hidden, ..Bird::new(Kind::Crow, at, 0.0, &mut Luck(3)) }, &eye, &mut out);
        out.indices.len()
    };
    assert!(drawn(Vec3::Z * 10.0, false) > drawn(Vec3::Z * 60.0, false));
    assert!(drawn(Vec3::Z * 60.0, false) > 0);
    assert_eq!((drawn(Vec3::Z * -10.0, false), drawn(Vec3::Z * 400.0, false), drawn(Vec3::Z * 10.0, true)), (0, 0, 0));
    assert!(off_line(Vec3::X, Vec3::ZERO, Vec3::Z * 5.0) > 0.99);
}

#[test]
fn the_play_script_finds_each_kind_where_it_lives() {
    let sites = vec![
        home(Class::Slim, Vec3::new(300.0, 7.0, -200.0), Kind::Parrot),
        home(Class::Harbour, lift(Vec2::new(630.0, 0.0), 0.5), Kind::Cormorant),
    ];
    let places = Places { sites, ..Places::default() };
    assert_eq!(where_lives(&places, Kind::Parrot, 12.0, Vec3::ZERO).map(|p| p.x), Some(300.0));
    assert_eq!(where_lives(&places, Kind::Osprey, 12.0, Vec3::ZERO).map(|p| p.x), Some(630.0));
    assert_eq!(where_lives(&places, Kind::Egret, 12.0, Vec3::ZERO), None);
    assert!(where_lives(&places, Kind::Swan, 12.0, Vec3::ZERO).is_some_and(|p| ring(flat(p)) < 1.0 && p.x < LAKE.0.x));
}
