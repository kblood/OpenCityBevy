//! The rules without the game: a flat city, a lake and a bay with nobody in them but who the test puts there.

use crate::{
    batch::{Batch, Eye, Shapes},
    bay::{BITE, Bay, Mood},
    birds::{Birds, MOST as BIRDS, Mode},
    breeds,
    creature::{Creature, Kind, Luck, flat, lift, off_line, turn},
    fauna::{Fauna, STEP, spare},
    model::{Model, Part},
    pets::{CATS, DOGS, Mind, Pet, Pets},
    places::{Class, POND, Places, SEA, Site, Wall, ring},
    signs,
    walks::{LEAD, MOST as WALKS, Walks},
    wants::{Din, Hero, Leg, Mover, News, Senses, Told},
};
use glam::{Vec2, Vec3};
use oc_city::{
    collide::{Kind as Solid, Obb, QUAY, Shore, World},
    export::City,
};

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

struct Scene {
    world: World,
    movers: Vec<Mover>,
    hero: Option<Hero>,
    eye: Vec3,
    hour: f32,
}
impl Scene {
    fn new(world: World, eye: Vec3) -> Scene {
        Scene { world, movers: Vec::new(), hero: None, eye, hour: 12.0 }
    }
    fn senses(&self) -> Senses<'_> {
        Senses {
            solids: &self.world,
            movers: &self.movers,
            hero: self.hero,
            eye: self.eye,
            forward: Vec3::Z,
            hour: self.hour,
            rain: 0.0,
            swell: &still,
        }
    }
}

fn person(at: Vec3, velocity: Vec3) -> Mover {
    Mover { at, velocity, ..Default::default() }
}
fn hero(at: Vec3, swims: bool) -> Hero {
    Hero { at, on_foot: true, swims, ..Default::default() }
}
fn steps(seconds: f32) -> usize {
    (seconds / STEP) as usize
}
fn site(class: Class, at: Vec3) -> Site {
    let spots = (0..12).map(|i| at + Vec3::new((i % 4) as f32 - 1.5, 0.0, (i / 4) as f32 - 1.0)).collect();
    Site { class, at, spots }
}
fn pigeons(scene: &Scene, places: &Places) -> Birds {
    let mut birds = Birds::new(5);
    birds.plan(&scene.senses(), places, true);
    assert_eq!(birds.flocks.len(), 1);
    assert!(birds.flocks[0].settled() && birds.flocks[0].birds.len() >= 7);
    birds
}

#[test]
fn pigeons_mind_a_runner_and_come_down_again() {
    let mut scene = Scene::new(World::default(), Vec3::new(0.0, 2.0, -24.0));
    let mut places = Places { sites: vec![site(Class::Ground, Vec3::ZERO)], ..Default::default() };
    let mut birds = pigeons(&scene, &places);
    places.sites.push(site(Class::Ground, Vec3::new(50.0, 0.0, 0.0)));
    let mut told = Told::default();

    // Somebody who stands there, and a parked car.
    let car = Mover { at: Vec3::new(8.0, 0.0, 0.0), half: Vec3::new(0.9, 0.7, 2.2), ..Default::default() };
    scene.movers = vec![person(Vec3::new(-7.0, 0.0, 0.0), Vec3::ZERO), car];
    for _ in 0..steps(8.0) {
        birds.step(&scene.senses(), &places, &mut told, STEP);
        assert!(birds.flocks[0].settled());
    }

    let mut runner = person(Vec3::new(0.0, 0.0, -14.0), Vec3::Z * 5.0);
    for _ in 0..steps(3.0) {
        runner.at += runner.velocity * STEP;
        scene.movers = vec![runner];
        birds.step(&scene.senses(), &places, &mut told, STEP);
    }
    assert!(!birds.flocks[0].settled());
    assert!(birds.all().filter(|b| b.at.y > 2.0).count() >= 6, "they are not up");

    scene.movers.clear();
    let landed = (0..steps(150.0)).any(|_| {
        birds.step(&scene.senses(), &places, &mut told, STEP);
        birds.flocks[0].settled()
    });
    assert!(landed && birds.all().all(|b| b.at.y < 0.1), "they never come down");
}

#[test]
fn a_shot_sends_birds_up_from_a_roof_and_a_horn_does_not() {
    let scene = Scene::new(World::default(), Vec3::new(0.0, 2.0, -24.0));
    let places = Places { sites: vec![site(Class::Roof, Vec3::Y * 12.0)], ..Default::default() };
    let (mut birds, mut told) = (pigeons(&scene, &places), Told::default());
    birds.hear(Vec3::Z * 6.0, Din::Horn, &places, &mut told);
    assert!(birds.flocks[0].settled());
    birds.hear(Vec3::Z * 40.0, Din::Shot, &places, &mut told);
    assert!(!birds.flocks[0].settled());
    assert!(matches!(told.0[0], News::Sound { name: "flutter", .. }));
}

#[test]
fn pigeons_stay_for_strollers_and_for_the_traffic() {
    let mut scene = Scene::new(World::default(), Vec3::new(0.0, 2.0, -24.0));
    let places = Places { sites: vec![site(Class::Ground, Vec3::ZERO)], ..Default::default() };
    let mut told = Told::default();

    // Through the middle of them, at a walk.
    let mut birds = pigeons(&scene, &places);
    let mut stroller = person(Vec3::Z * -7.0, Vec3::Z * 1.3);
    for _ in 0..steps(11.0) {
        stroller.at += stroller.velocity * STEP;
        scene.movers = vec![stroller];
        birds.step(&scene.senses(), &places, &mut told, STEP);
        assert!(birds.flocks[0].settled(), "they go up for somebody at {}", stroller.at);
    }
    // The player means more to them.
    scene.movers = vec![Mover { player: true, ..person(birds.flocks[0].birds[0].body.at + Vec3::X, Vec3::ZERO) }];
    birds.step(&scene.senses(), &places, &mut told, STEP);
    assert!(!birds.flocks[0].settled());

    // One car after another along the kerb, and horns in the street beside it.
    scene.movers.clear();
    let mut birds = pigeons(&scene, &places);
    let half = Vec3::new(0.9, 0.7, 2.2);
    for i in 0..steps(9.0) {
        let z = (i % steps(3.0)) as f32 * STEP * 14.0 - 21.0;
        // They walk at most 1.4 m from their places, which end at 1.5 m.
        scene.movers = vec![Mover { at: Vec3::new(5.2, 0.0, z), velocity: Vec3::Z * 14.0, half, ..Default::default() }];
        if i % 45 == 0 {
            birds.hear(Vec3::X * 12.0, Din::Horn, &places, &mut told);
            birds.hear(Vec3::X * 9.0, Din::Siren, &places, &mut told);
        }
        birds.step(&scene.senses(), &places, &mut told, STEP);
        assert!(birds.flocks[0].settled(), "they go up for a car that goes past");
    }
}

#[test]
fn from_high_up_nothing_small_is_kept() {
    let places = Places { sites: vec![site(Class::Ground, Vec3::ZERO)], alleys: vec![Vec3::X * 20.0], ..Default::default() };
    let mut scene = Scene::new(World::default(), Vec3::new(0.0, 2.0, -24.0));
    let (mut fauna, mut told) = (Fauna::new(3, places, block(), Vec::new()), Told::default());
    fauna.advance(&scene.senses(), STEP, &mut told);
    assert!(fauna.all().count() > 8);
    scene.eye.y = 260.0;
    (0..steps(2.0)).for_each(|_| fauna.advance(&scene.senses(), STEP, &mut told));
    assert_eq!(fauna.all().count(), 0);
}

#[test]
fn a_bird_that_is_hit_is_only_stunned() {
    let scene = Scene::new(World::default(), Vec3::new(0.0, 2.0, -24.0));
    let places = Places { sites: vec![site(Class::Ground, Vec3::ZERO)], ..Default::default() };
    let (mut birds, mut told) = (pigeons(&scene, &places), Told::default());
    let many = birds.all().count();
    let at = birds.flocks[0].birds[0].body.middle();
    assert!(!birds.shot(at + Vec3::Y * 9.0 - Vec3::X * 9.0, at + Vec3::Y * 9.0 + Vec3::X * 9.0, &mut told));
    assert!(birds.shot(at - Vec3::Z * 9.0, at, &mut told));
    let stunned = |birds: &Birds| birds.flocks[0].birds.iter().filter(|b| matches!(b.mode, Mode::Stunned(_))).count();
    assert!(stunned(&birds) > 0 && told.0.iter().any(|n| matches!(n, News::Dust { .. })));
    (0..steps(20.0)).for_each(|_| birds.step(&scene.senses(), &places, &mut told, STEP));
    assert_eq!((stunned(&birds), birds.all().count()), (0, many));
}

/// A block of forty metres with its pavement in both directions.
pub fn block() -> Vec<Leg> {
    let corners = [Vec2::new(-20.0, -20.0), Vec2::new(20.0, -20.0), Vec2::new(20.0, 20.0), Vec2::new(-20.0, 20.0)];
    let sides = (0..4).flat_map(|i| {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let (on, back) = ((2 * i as u32 + 2) % 8, (2 * i as u32 + 7) % 8);
        [Leg { a, b, next: vec![on] }, Leg { a: b, b: a, next: vec![back] }]
    });
    sides.collect()
}

/// Stands in for the people of the game: goes where the order says.
fn follow(walks: &mut Walks, at: &mut Vec<(u32, Vec3)>, told: &mut Told) {
    for news in told.0.drain(..) {
        if let News::MakeWalker { id, at: start, .. } = news {
            at.push((id, start));
        }
    }
    for (id, at) in at {
        let Some(order) = walks.list.iter().find(|w| w.id == *id).map(|w| w.order) else { continue };
        let velocity = lift(order.way * order.speed, 0.0);
        *at += velocity * STEP;
        walks.person(*id, Some((*at, velocity, true)));
    }
}

#[test]
fn a_dog_on_a_lead_goes_round_the_block() {
    let scene = Scene::new(World::default(), Vec3::Y * 2.0);
    let (mut walks, mut told, mut people) = (Walks::new(3, block()), Told::default(), Vec::new());
    walks.plan(&scene.senses(), true, &mut told);
    assert_eq!(walks.list.len(), 1);
    let mut gone = 0.0;
    for _ in 0..steps(90.0) {
        follow(&mut walks, &mut people, &mut told);
        walks.step(&scene.senses(), &mut told, STEP);
        let (w, at) = (&walks.list[0], people[0].1);
        gone += w.order.speed * STEP;
        // Beside the line round the block, and not in the street.
        let off = (at.x.abs().max(at.z.abs()) - 20.0).abs();
        assert!(off < 1.6, "{off} m from the pavement");
        let lead = flat(w.dog.at).distance(flat(at));
        assert!(lead < LEAD + 0.4, "the lead is {lead} m long");
    }
    assert!(gone > 45.0, "only {gone} m");

    // Their person is hurt: the crowd's rules take over. Later there is nobody any more, and the dog is a stray.
    let (id, at) = people[0];
    walks.person(id, Some((at, Vec3::ZERO, false)));
    walks.step(&scene.senses(), &mut told, STEP);
    assert!(told.0.contains(&News::FreeWalker(id)));
    walks.person(id, None);
    assert_eq!(walks.plan(&scene.senses(), false, &mut told).len(), 1);
}

/// One walk whose person is there.
fn walking(scene: &Scene, told: &mut Told) -> (Walks, Vec<(u32, Vec3)>) {
    let (mut walks, mut people) = (Walks::new(3, block()), Vec::new());
    walks.plan(&scene.senses(), true, told);
    for _ in 0..30 {
        follow(&mut walks, &mut people, told);
        walks.step(&scene.senses(), told, STEP);
    }
    told.0.clear();
    assert!(walks.list.len() == 1 && walks.list[0].person.is_some());
    (walks, people)
}

#[test]
fn who_walks_a_dog_minds_a_fight_and_the_dog_does_not_bark_for_ever() {
    let scene = Scene::new(World::default(), Vec3::Y * 2.0);
    let mut told = Told::default();
    let (mut walks, mut people) = walking(&scene, &mut told);
    let mut barks = 0;
    for i in 0..steps(9.0) {
        if i % 45 == 0 {
            let at = walks.list[0].dog.at;
            walks.hear(at + Vec3::X * 5.0, Din::Horn, &mut told);
        }
        walks.step(&scene.senses(), &mut told, STEP);
        barks += told.0.iter().filter(|n| matches!(n, News::Sound { name: "bark", .. })).count();
        follow(&mut walks, &mut people, &mut told);
    }
    assert!((1..=2).contains(&barks), "{barks} barks");

    let (id, at) = people[0];
    walks.threat(at + Vec3::X * 16.0, 14.0, &mut told);
    assert!(!walks.list[0].freed);
    walks.threat(at + Vec3::X * 8.0, 14.0, &mut told);
    assert!(walks.list[0].freed && told.0 == [News::FreeWalker(id)]);
}

#[test]
fn nobody_comes_out_with_a_dog_while_there_is_shooting() {
    let scene = Scene::new(World::default(), Vec3::Y * 2.0);
    let (mut told, mut walks) = (Told::default(), Walks::new(3, block()));
    walks.stay_in(4.5);
    for second in 0..7 {
        walks.plan(&scene.senses(), true, &mut told);
        assert_eq!(walks.list.is_empty(), second < 5, "after {second} s");
        (0..steps(1.0)).for_each(|_| walks.step(&scene.senses(), &mut told, STEP));
    }
}

#[test]
fn words_for_the_player_need_a_player_who_is_near_and_free() {
    let mut scene = Scene::new(World::default(), Vec3::Y * 2.0);
    let spoken = |told: &Told| told.0.iter().any(|n| matches!(n, News::Speak(_)));
    // Somebody drives over the dog.
    for (far, heard) in [(60.0, false), (9.0, true)] {
        let mut told = Told::default();
        let (mut walks, people) = walking(&scene, &mut told);
        let car = walks.list[0].dog.at - Vec3::Z * 2.0;
        scene.movers = vec![Mover { at: car, velocity: Vec3::Z * 9.0, half: Vec3::new(0.9, 0.7, 2.2), ..Default::default() }];
        scene.hero = Some(hero(people[0].1 + Vec3::X * far, false));
        walks.step(&scene.senses(), &mut told, STEP);
        assert!(told.0.iter().any(|n| matches!(n, News::Sound { name: "yelp", .. })), "the car misses the dog");
        assert_eq!(spoken(&told), heard);
        (scene.movers, scene.hero) = (Vec::new(), None);
    }
    // Nobody chats with who is on a mission.
    for busy in [true, false] {
        let mut told = Told::default();
        let (mut walks, people) = walking(&scene, &mut told);
        scene.hero = Some(Hero { busy, ..hero(people[0].1 + Vec3::X * 2.0, false) });
        walks.step(&scene.senses(), &mut told, STEP);
        assert_eq!(spoken(&told), !busy);
        scene.hero = None;
    }
}

#[test]
fn nobody_with_a_dog_begins_inside_something() {
    let middles = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].map(|way| way * 20.0 + Vec3::Y);
    let stalls = middles.map(|at| Obb::new(at, Vec3::new(3.0, 2.0, 3.0), 0.0, 0.0, Solid::Solid));
    let mut scene = Scene::new(World::from_boxes(stalls.to_vec()), Vec3::Y * 2.0);
    let mut told = Told::default();
    let mut walks = Walks::new(3, block());
    (0..20).for_each(|_| _ = walks.plan(&scene.senses(), true, &mut told));
    assert!(walks.list.is_empty() && told.0.is_empty());
    // Nor where somebody stands.
    scene.world = World::default();
    scene.movers = middles.map(|at| person(at - Vec3::Y, Vec3::ZERO)).to_vec();
    (0..20).for_each(|_| _ = walks.plan(&scene.senses(), true, &mut told));
    assert!(walks.list.is_empty() && told.0.is_empty());
}

fn alone(kind: Kind, at: Vec3) -> Pets {
    let mut pets = Pets::new(9);
    let mut pet = Pet::new(kind, at, 0.0, &mut Luck(4));
    pet.body.coat = 1;
    pets.list.push(pet);
    pets
}

#[test]
fn a_whistle_brings_a_stray_or_makes_it_bark_and_means_nothing_to_a_cat() {
    let (scene, places) = (Scene::new(World::default(), Vec3::Y * 2.0), Places::default());
    let mut pets = alone(Kind::Dog, Vec3::Z * 10.0);
    let (mut came, mut barked) = (0, 0);
    for _ in 0..16 {
        let mut told = Told::default();
        let p = &mut pets.list[0];
        (p.body.at, p.mind, p.fear) = (Vec3::Z * 10.0, Mind::Rests(9.0), 0.0);
        pets.whistled(Vec3::ZERO, &places, &mut told);
        let barks = told.0.iter().any(|n| matches!(n, News::Sound { name: "bark", .. }));
        let comes = matches!(pets.list[0].mind, Mind::Roams(to) if (to.length() - 1.7).abs() < 0.01);
        assert!(barks != comes, "{:?}", pets.list[0].mind);
        (came, barked) = (came + usize::from(comes), barked + usize::from(barks));
        (0..steps(1.2)).for_each(|_| pets.step(&scene.senses(), &places, &mut told, STEP));
    }
    assert!(came > 0 && barked > 0, "{came} came, {barked} barked");
    let p = &mut pets.list[0];
    (p.mind, p.friend) = (Mind::Rests(9.0), 60.0);
    pets.whistled(Vec3::ZERO, &places, &mut Told::default());
    assert_eq!(pets.list[0].mind, Mind::Follows);
    let (mut cat, mut told) = (alone(Kind::Cat, Vec3::Z * 3.0), Told::default());
    let was = cat.list[0].mind;
    cat.whistled(Vec3::ZERO, &places, &mut told);
    assert!(cat.list[0].mind == was && told.0.is_empty());
}

#[test]
fn a_stray_can_be_stroked_and_comes_along() {
    let mut scene = Scene::new(World::default(), Vec3::Y * 2.0);
    let (mut pets, mut told, places) = (alone(Kind::Dog, Vec3::Z * 10.0), Told::default(), Places::default());
    let mut me = hero(Vec3::Z * 8.5, false);
    assert_eq!(pets.offer(&hero(Vec3::Z * 5.0, false)), None);
    assert_eq!(pets.offer(&me), Some("E  STROKE THE DOG"));
    pets.stroke(&me, &mut told);
    assert!(pets.list[0].mind == Mind::Follows && told.0.iter().any(|n| matches!(n, News::Reply(_))));
    for _ in 0..steps(12.0) {
        me.velocity = Vec3::X * 2.0;
        me.at += me.velocity * STEP;
        scene.hero = Some(me);
        scene.movers = vec![Mover { at: me.at, velocity: me.velocity, player: true, ..Default::default() }];
        pets.step(&scene.senses(), &places, &mut told, STEP);
    }
    let far = pets.list[0].body.at.distance(me.at);
    assert!(pets.list[0].friend > 0.0 && far < 5.0, "it is {far} m away");
}

#[test]
fn a_stray_runs_from_who_runs_at_it() {
    let mut scene = Scene::new(World::default(), Vec3::Y * 2.0);
    let (mut pets, mut told, places) = (alone(Kind::Dog, Vec3::Z * 14.0), Told::default(), Places::default());
    let (mut runner, mut bolted) = (person(Vec3::ZERO, Vec3::Z * 5.0), false);
    for i in 0..steps(8.0) {
        if i < steps(3.0) {
            runner.at += runner.velocity * STEP;
        } else {
            runner.velocity = Vec3::ZERO;
        }
        scene.movers = vec![runner];
        pets.step(&scene.senses(), &places, &mut told, STEP);
        bolted |= matches!(pets.list[0].mind, Mind::Bolts { .. });
    }
    let far = pets.list[0].body.at.distance(runner.at);
    assert!(bolted && far > 8.0, "it is {far} m away");
}

#[test]
fn a_stray_leaves_the_street_even_at_night() {
    let mut scene = Scene::new(World::default(), Vec3::Y * 2.0);
    scene.hour = 23.0;
    // Two streets that cross.
    let roads = vec![(Vec2::new(-6.0, -80.0), Vec2::new(6.0, 80.0)), (Vec2::new(-80.0, -7.0), Vec2::new(80.0, 7.0))];
    let places = Places { roads, ..Default::default() };
    let kerb = places.kerb(Vec2::new(1.0, 0.5));
    assert!(!places.on_road(kerb) && kerb.length() < 12.0, "{kerb}");
    assert_eq!(places.kerb(Vec2::splat(20.0)), Vec2::splat(20.0));

    let (mut pets, mut told) = (alone(Kind::Dog, Vec3::new(1.0, 0.0, 0.5)), Told::default());
    (0..steps(75.0)).for_each(|_| pets.step(&scene.senses(), &places, &mut told, STEP));
    let at = flat(pets.list[0].body.at);
    assert!(!places.on_road(at) && matches!(pets.list[0].mind, Mind::Rests(_)), "it is at {at}");
}

#[test]
fn a_cat_leaps_on_a_wall_from_a_shot() {
    let wall = Obb::new(Vec3::new(0.0, 1.0, 3.0), Vec3::new(8.0, 2.0, 0.3), 0.0, 0.0, Solid::Solid);
    let scene = Scene::new(World::from_boxes(vec![wall]), Vec3::Y * 2.0);
    let top = Wall { a: Vec3::new(-3.7, 2.0, 3.0), b: Vec3::new(3.7, 2.0, 3.0) };
    let places = Places { walls: vec![top], ..Default::default() };
    let (mut pets, mut told) = (alone(Kind::Cat, Vec3::Z * 1.5), Told::default());
    pets.hear(Vec3::Z * -8.0, Din::Shot, &mut told);
    (0..steps(3.0)).for_each(|_| pets.step(&scene.senses(), &places, &mut told, STEP));
    assert!((pets.list[0].body.at - Vec3::new(0.0, 2.0, 3.0)).length() < 0.6, "it is at {}", pets.list[0].body.at);
}

#[test]
fn a_dog_gets_out_of_the_way_of_a_car() {
    let mut scene = Scene::new(World::default(), Vec3::Y * 2.0);
    let (mut pets, mut told, places) = (alone(Kind::Dog, Vec3::X * 0.3), Told::default(), Places::default());
    let mut car = Mover { at: Vec3::Z * -30.0, velocity: Vec3::Z * 12.0, half: Vec3::new(0.9, 0.7, 2.2), ..Default::default() };
    for _ in 0..steps(5.0) {
        car.at += car.velocity * STEP;
        scene.movers = vec![car];
        pets.step(&scene.senses(), &places, &mut told, STEP);
        assert!(!pets.list[0].stunned(), "it is run over");
    }
    assert!(pets.list[0].body.at.x > 1.0);
}

#[test]
fn the_shark_leaves_who_is_busy_alone() {
    let mut scene = Scene::new(wild(vec![]), Vec3::new(790.0, -1.0, 0.0));
    let (mut bay, mut told) = (shark(&scene), Told::default());
    scene.hero = Some(Hero { busy: true, ..hero(Vec3::new(790.0, -3.4, 0.0), true) });
    (0..steps(60.0)).for_each(|_| bay.step(&scene.senses(), &mut told, STEP));
    assert!(!told.0.iter().any(|n| matches!(n, News::Bite { .. } | News::Tell(_))));
}

#[test]
fn the_shark_leaves_a_diver_deep_down_alone() {
    let mut scene = Scene::new(wild(vec![]), Vec3::new(790.0, -1.0, 0.0));
    let (mut bay, mut told) = (shark(&scene), Told::default());
    scene.hero = Some(hero(Vec3::new(790.0, -3.4, 0.0), true));
    (0..steps(16.0)).for_each(|_| bay.step(&scene.senses(), &mut told, STEP));
    assert!(matches!(bay.shark.unwrap().mood, Mood::Circles(_)));
    scene.hero = Some(hero(Vec3::new(790.0, -19.0, 0.0), true));
    (0..steps(60.0)).for_each(|_| bay.step(&scene.senses(), &mut told, STEP));
    assert!(matches!(bay.shark.unwrap().mood, Mood::Prowls) && !told.0.iter().any(|n| matches!(n, News::Bite { .. })));
}

/// A shark near the player, who is out in the bay.
fn shark(scene: &Scene) -> Bay {
    let mut bay = Bay::new(2);
    let came = (0..200).any(|_| {
        bay.plan(&scene.senses(), false);
        bay.shark.is_some()
    });
    assert!(came);
    bay
}

#[test]
fn the_shark_gives_time_to_leave() {
    let mut scene = Scene::new(wild(vec![]), Vec3::new(790.0, -1.0, 0.0));
    let (mut bay, mut told) = (shark(&scene), Told::default());
    scene.hero = Some(hero(Vec3::new(790.0, -3.4, 0.0), true));
    let (mut words, mut bitten) = (Vec::new(), None);
    for i in 0..steps(120.0) {
        bay.step(&scene.senses(), &mut told, STEP);
        for news in told.0.drain(..) {
            match news {
                News::Tell(_) => words.push(i),
                News::Bite { amount: BITE, .. } => bitten = bitten.or(Some(i)),
                _ => {}
            }
        }
        if bitten.is_some() {
            break;
        }
    }
    let bitten = bitten.expect("whoever stays is bitten");
    assert_eq!(words.len(), 2);
    assert!(bitten > words[0] + steps(20.0) && bitten > words[1] + steps(8.0));
    assert!(matches!(bay.shark.unwrap().mood, Mood::Leaves(_)));

    // Whoever swims to the shore at once gets there.
    let mut bay = shark(&scene);
    for _ in 0..steps(100.0) {
        let me = scene.hero.as_mut().unwrap();
        me.velocity = Vec3::X * -1.5;
        me.at += me.velocity * STEP;
        bay.step(&scene.senses(), &mut told, STEP);
    }
    assert!(!told.0.iter().any(|n| matches!(n, News::Bite { .. })));
}

#[test]
fn a_shark_that_is_struck_turns_away() {
    let mut scene = Scene::new(wild(vec![]), Vec3::new(790.0, -1.0, 0.0));
    let (mut bay, mut told) = (shark(&scene), Told::default());
    scene.hero = Some(hero(Vec3::new(790.0, -3.4, 0.0), true));
    (0..steps(16.0)).for_each(|_| bay.step(&scene.senses(), &mut told, STEP));
    assert!(matches!(bay.shark.unwrap().mood, Mood::Circles(_)));
    let at = bay.shark.unwrap().body.at;
    assert!(!bay.blow(at + Vec3::Y * 9.0, 1.0, &mut told));
    assert!(bay.blow(at + Vec3::Y * 0.5, 1.0, &mut told));
    (0..steps(60.0)).for_each(|_| bay.step(&scene.senses(), &mut told, STEP));
    assert!(!told.0.iter().any(|n| matches!(n, News::Bite { .. })));
}

#[test]
fn dolphins_leap_and_stay_in_deep_water() {
    let scene = Scene::new(wild(vec![]), Vec3::new(640.0, 2.0, 300.0));
    let (mut bay, mut told) = (Bay::new(8), Told::default());
    for i in 0..steps(120.0) {
        if i % 24 == 0 {
            bay.plan(&scene.senses(), false);
        }
        bay.step(&scene.senses(), &mut told, STEP);
        for c in bay.all() {
            assert!(c.at.x > QUAY + 47.0 && (-20.0..3.0).contains(&c.at.y), "{} at {}", c.kind.name(), c.at);
        }
    }
    assert!(bay.all().filter(|c| c.kind == Kind::Dolphin).count() >= 3);
    assert!(told.0.iter().any(|n| matches!(n, News::Splash { .. })), "none leaps");
}

#[test]
fn nothing_swims_through_an_island() {
    use oc_city::outland::{ISLES, isle};
    let mut world = wild(vec![]);
    world.shore = Some(Shore { bed: |p| bed(p).max(isle(p)), wheels: |p, _| p });
    let mut scene = Scene::new(world, Vec3::ZERO);
    let mut near = 0;
    for i in &ISLES {
        // From a boat off the beach, so that their rounds lead over the island.
        scene.eye = lift(i.at_ring(i.at, 1.2), 0.0);
        let (mut bay, mut told) = (Bay::new(8), Told::default());
        for k in 0..steps(400.0) {
            if k % 24 == 0 {
                bay.plan(&scene.senses(), false);
            }
            bay.step(&scene.senses(), &mut told, STEP);
            for c in bay.all() {
                let off = -i.inland(flat(c.at));
                assert!(off > 13.5 && c.at.y < 3.0, "{} at {}, {off} m off the beach", c.kind.name(), c.at);
                let floor = isle(flat(c.at));
                assert!(floor < SEA - 3.0 && c.at.y > floor + 0.5, "{} at {} over {floor}", c.kind.name(), c.at);
                near += usize::from(off < 16.0);
            }
        }
    }
    assert!(near > 0, "none ever comes near an island");
}

#[test]
fn a_swimmer_who_makes_for_an_island_is_let_go() {
    use oc_city::outland::LIGHTHOUSE;
    let mut scene = Scene::new(wild(vec![]), lift(LIGHTHOUSE.at + Vec2::new(-120.0, 0.0), -1.0));
    let (mut bay, mut told) = (shark(&scene), Told::default());
    scene.hero = Some(hero(scene.eye - Vec3::Y * 2.4, true));
    for _ in 0..steps(45.0) {
        let me = scene.hero.as_mut().unwrap();
        me.velocity = Vec3::X * 1.4;
        me.at += me.velocity * STEP;
        bay.step(&scene.senses(), &mut told, STEP);
    }
    assert!(!told.0.iter().any(|n| matches!(n, News::Bite { .. })));
}

/// Half a minute through a city full of places. Returns all that can be told of the animals.
fn stroll(seed: u64) -> (Vec<Vec3>, usize) {
    let grid = |step: f32| (0..100).map(move |i| Vec3::new((i % 10) as f32 - 4.5, 0.0, (i / 10) as f32 - 4.5) * step);
    let mut sites: Vec<Site> = grid(30.0).map(|at| site(Class::Ground, at)).collect();
    sites.extend(grid(34.0).map(|at| site(Class::Roof, at + Vec3::Y * 9.0)));
    let walls = grid(23.0).map(|at| Wall { a: at + Vec3::Y * 1.8, b: at + Vec3::new(4.0, 1.8, 0.0) }).collect();
    let places = Places { sites, walls, alleys: grid(27.0).collect(), ..Default::default() };
    let mut fauna = Fauna::new(seed, places, block(), Vec::new());
    let mut scene = Scene::new(World::default(), Vec3::new(-60.0, 2.0, -60.0));
    let (mut told, mut people, mut news) = (Told::default(), Vec::new(), 0);
    for i in 0..steps(30.0) {
        scene.eye += Vec3::new(4.0, 0.0, 4.0) * STEP;
        let at = Vec3::new(scene.eye.x, 0.0, scene.eye.z);
        scene.hero = Some(hero(at, false));
        scene.movers = vec![Mover { player: true, ..person(at, Vec3::new(4.0, 0.0, 4.0)) }];
        if i % 200 == 199 {
            fauna.hear(at + Vec3::X * 20.0, Din::Shot, &mut told);
        }
        news += told.0.len();
        follow(&mut fauna.walks, &mut people, &mut told);
        fauna.advance(&scene.senses(), STEP, &mut told);
        assert!(fauna.birds.all().count() <= BIRDS);
        assert!(fauna.walks.list.len() <= WALKS && fauna.pets.list.len() <= DOGS + CATS + WALKS);
    }
    (fauna.all().map(|c| c.at).collect(), news)
}

#[test]
fn there_are_only_a_few_and_the_same_seed_gives_the_same() {
    let one = stroll(11);
    assert!(one.0.len() > 8, "only {} animals", one.0.len());
    assert_eq!(one, stroll(11));
    assert_ne!(one.0, stroll(12).0);
}

#[test]
fn shapes_look_outward_and_stay_small() {
    for (a, b) in [(Vec3::ZERO, Vec3::Z), (Vec3::ZERO, Vec3::Y), (Vec3::X, Vec3::ZERO), (Vec3::Y, Vec3::new(0.1, 0.2, 0.0))] {
        let mut part = Part::default();
        part.bar(a, Vec2::new(0.1, 0.2), b, Vec2::new(0.1, 0.1), [0; 3]);
        assert_eq!(part.verts.len(), 24);
        for face in part.verts.chunks(4) {
            let middle = face.iter().map(|v| Vec3::from(v.at)).sum::<Vec3>() / 4.0;
            let normal = Vec3::from(face[0].normal);
            assert!(normal.dot(middle - (a + b) / 2.0) > 0.0, "a face of {a} to {b} looks inward");
            // Both triangles go round the way the normal says.
            let at = |i: usize| Vec3::from(face[i].at);
            assert!((at(1) - at(0)).cross(at(2) - at(0)).dot(normal) > 0.0);
        }
    }
    // The shapes of dogs and cats are those of the kit.
    for kind in Kind::ALL.into_iter().filter(|k| breeds::of(*k, 0).is_none()) {
        let model = Model::new(kind, 0);
        let count = |parts: &[Part]| parts.iter().map(|p| p.verts.len()).sum::<usize>();
        let (near, far) = (count(&model.near), count(&model.far));
        assert!(near <= 700 && (24..=240).contains(&far) && far < near, "{}: {near} and {far}", kind.name());
    }
}

#[test]
fn only_what_is_in_sight_is_drawn() {
    let (shapes, eye) = (Shapes::default(), Eye { at: Vec3::Y, forward: Vec3::Z, time: 0.0 });
    let drawn = |kind: Kind, z: f32| {
        let mut out = Batch::default();
        shapes.draw(&Creature::new(kind, Vec3::Z * z, 0.0, &mut Luck(1)), &eye, &mut out);
        out
    };
    for kind in Kind::ALL {
        let near = drawn(kind, 10.0);
        let n = near.positions.len();
        assert!(n > 0 && near.normals.len() == n && near.uvs.len() == n && near.colours.len() == n, "{}", kind.name());
        assert!(near.indices.iter().all(|i| (*i as usize) < n) && near.positions.iter().flatten().all(|v| v.is_finite()));
        let far = drawn(kind, 50.0).positions.len();
        assert!(far < n && drawn(kind, 400.0).indices.is_empty() && drawn(kind, -20.0).indices.is_empty());
    }
}

#[test]
fn pelicans_rest_between_moored_boats_but_not_beside_people() {
    let spots: Vec<Vec3> =
        [(621.0, 53.44), (621.0, 56.56), (636.0, 53.44), (651.0, 53.44), (651.0, 56.56)].map(|(x, z)| Vec3::new(x, 0.1, z)).into();
    let at = Vec3::new(636.0, 0.1, 54.7);
    let places = Places { sites: vec![Site { class: Class::Harbour, at, spots }], ..Default::default() };
    let mut scene = Scene::new(wild(vec![]), Vec3::new(640.0, 0.0, 61.0));
    let boat = Mover { at: Vec3::new(639.4, -2.0, 57.6), half: Vec3::new(0.6, 0.6, 1.6), ..Default::default() };
    let seller = person(Vec3::new(640.2, -1.4, 54.5), Vec3::ZERO);
    let kinds = |scene: &Scene| {
        let mut birds = Birds::new(5);
        birds.plan(&scene.senses(), &places, true);
        birds.flocks.iter().map(|f| f.kind).collect::<Vec<_>>()
    };
    scene.movers = vec![boat, seller];
    assert_eq!(kinds(&scene), [Kind::Pelican]);
    // They stay there, too.
    let mut birds = Birds::new(5);
    birds.plan(&scene.senses(), &places, true);
    for _ in 0..steps(5.0) {
        birds.step(&scene.senses(), &places, &mut Told::default(), STEP);
    }
    assert!(birds.flocks[0].settled());
    scene.movers = vec![Mover { velocity: Vec3::X * 6.0, ..boat }];
    assert!(kinds(&scene).is_empty(), "a boat comes in");
    scene.movers = vec![person(Vec3::new(637.0, -1.4, 55.0), Vec3::ZERO)];
    assert!(kinds(&scene).is_empty(), "somebody stands at the pile");
}

#[test]
fn a_weak_machine_has_one_flock_of_a_kind() {
    let scene = Scene::new(wild(vec![]), Vec3::ZERO);
    let sites = [25.0, 45.0, 65.0, 85.0].map(|x| site(Class::Ground, Vec3::new(x, 0.0, 0.0)));
    let places = Places { sites: sites.into(), ..Default::default() };
    let flocks = |few| {
        let mut birds = Birds::new(5);
        birds.few = few;
        (0..6).for_each(|_| birds.plan(&scene.senses(), &places, true));
        birds.flocks.iter().filter(|f| f.kind == Kind::Pigeon).count()
    };
    assert_eq!((flocks(true), flocks(false)), (1, 3));
}

#[test]
fn cats_come_where_there_is_no_garden_wall_too() {
    let scene = Scene::new(wild(vec![]), Vec3::ZERO);
    let alleys = (0..8).map(|i| Vec3::new(i as f32 * 15.0 - 52.5, 0.0, 30.0)).collect();
    let mut places = Places { alleys, ..Default::default() };
    let cats = |places: &Places, seed: u64| {
        let mut pets = Pets::new(seed);
        (0..CATS).for_each(|_| pets.plan(&scene.senses(), places, true));
        pets.list.iter().filter(|p| p.body.kind == Kind::Cat).map(|p| p.body.at.y).collect::<Vec<_>>()
    };
    assert!((1..9).all(|seed| cats(&places, seed).len() == CATS));
    // One out of reach changes nothing, and on one beside them they do sit.
    let wall = |z: f32| Wall { a: Vec3::new(-2.0, 1.8, z), b: Vec3::new(2.0, 1.8, z) };
    places.walls = vec![wall(90.0)];
    assert!((1..9).all(|seed| cats(&places, seed).len() == CATS));
    places.walls = vec![wall(-20.0)];
    assert!((1..9).flat_map(|seed| cats(&places, seed)).any(|y| y > 1.0));
}

#[test]
fn harbour_banks_and_boards_have_their_places() {
    let world = wild(vec![]);
    let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
    let places = Places::find(&city, &world);
    let count = |class: Class| places.sites.iter().filter(|s| s.class == class).count();
    assert!(count(Class::Bank) >= 20 && count(Class::Harbour) >= 8);
    let boards = signs::plan(&world);
    assert!(boards.len() >= 6, "{} boards", boards.len());
    for b in &boards {
        let front = Vec3::new(b.yaw.sin(), 0.0, b.yaw.cos()) * 1.2;
        assert!(b.is_read_from(b.at + front) && !b.is_read_from(b.at - front) && !b.is_read_from(b.at + front * 4.0));
    }
}

#[test]
fn a_bite_never_kills() {
    assert_eq!([spare(100.0, 18.0), spare(20.0, 18.0), spare(8.0, 18.0)], [18.0, 10.0, 0.0]);
    assert!((turn(3.0, -3.0) - 0.2832).abs() < 1e-3);
    assert_eq!(off_line(Vec3::Y, Vec3::ZERO, Vec3::X * 4.0), 1.0);
}
