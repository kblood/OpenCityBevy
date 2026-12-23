//! What the animals promise: they notice, warn, flee and get up again; the errands can be finished; and it all stays small.

use crate::{
    batch::{self, Batch, Eye, Shapes},
    bugs::{self, Air, Homes, MOST},
    creature::{Creature, Kind, Luck, Pose, flat, lift},
    jobs::{Chase, Job, SNAKE_PAY, WATCH_PAY, shop_at},
    life::{Life, STEP, spare, weak},
    places::{COUNTER, Line, Places, Site, Tree},
    rounds::{Album, BONUS, Round, SUBJECTS},
    small::{Doing as Does, Small, Smalls},
    station,
    wants::{Deed, Folk, Hero, Hunted, Mover, News, Senses, Told, Who},
    wild::{Doing, LEVELS, Wild},
};
use glam::{Vec2, Vec3};
use oc_city::{
    collide::{Kind as Stuff, LAKE, Obb, World},
    export::City,
    graph::Anchor,
};

/// Somewhere in the open country, level and empty.
const FIELD: Vec3 = Vec3::new(-1200.0, 0.0, 0.0);
fn sea(_: Vec2) -> f32 {
    -0.25
}

/// The world as the animals are told of it.
struct Scene {
    solids: World,
    movers: Vec<Mover>,
    hero: Option<Hero>,
    eye: Vec3,
    forward: Vec3,
    hour: f32,
    day: u32,
    rain: f32,
    hunt: Hunted,
}
impl Scene {
    fn new(eye: Vec3, forward: Vec3, hour: f32) -> Scene {
        let eye = eye + Vec3::Y * 2.0;
        Scene { solids: World::default(), movers: vec![], hero: None, eye, forward, hour, day: 1, rain: 0.0, hunt: Hunted::default() }
    }
    /// Puts the player there; the camera comes along.
    fn walk(&mut self, at: Vec3, velocity: Vec3, low: bool) {
        let yaw = if velocity == Vec3::ZERO { self.hero.map_or(0.0, |h| h.yaw) } else { velocity.x.atan2(velocity.z) };
        self.hero = Some(Hero { at, velocity, yaw, on_foot: true, swims: false, low, busy: false, weak: false });
        self.movers = vec![Mover { id: 1, at, velocity, yaw, player: true, low, ..Mover::default() }];
        self.eye = at + Vec3::Y * 2.0;
    }
    fn senses(&self) -> Senses<'_> {
        Senses {
            solids: &self.solids,
            movers: &self.movers,
            hero: self.hero,
            eye: self.eye,
            forward: self.forward,
            hour: self.hour,
            day: self.day,
            rain: self.rain,
            fog: 0.0,
            wet: self.rain,
            swell: &sea,
            hunt: &self.hunt,
        }
    }
}

/// One group of a kind at home there.
fn band(kind: Kind, at: Vec3, scene: &Scene) -> Wild {
    let mut wild = Wild::new(7);
    wild.asked = Some(Site { id: 1, kind, at: flat(at), range: 7.0, road: None });
    wild.plan(&scene.senses(), &Places::default(), false, 0.0);
    assert!(!wild.bands.is_empty() && !wild.bands[0].all.is_empty(), "no {}", kind.name());
    wild
}

#[test]
fn every_kind_has_a_shape_of_a_sensible_size() {
    let shapes = Shapes::default();
    let eye = Eye { at: Vec3::new(0.0, 1.0, -4.0), forward: Vec3::Z, time: 0.0 };
    for kind in Kind::ALL {
        let mut out = Batch::default();
        shapes.draw(&Creature::new(kind, Vec3::ZERO, 0.4, &mut Luck(3)), &eye, &mut out);
        let top = out.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!(top > 0.0 && top < 2.4, "{} is {top} m high", kind.name());
        assert!(out.positions.len() == out.colours.len() && out.positions.len() == out.normals.len());
        assert!(out.indices.iter().all(|i| (*i as usize) < out.positions.len()), "{}", kind.name());
        assert_eq!(Kind::of(kind.name()), Some(kind));
    }
}

#[test]
fn small_animals_far_away_are_drawn_larger_where_they_stand() {
    let shapes = Shapes::default();
    let size = |kind: Kind, away: f32| {
        let mut out = Batch::default();
        let eye = Eye { at: Vec3::new(3.0, 1.0, -away), forward: Vec3::Z, time: 0.0 };
        shapes.draw(&Creature::new(kind, Vec3::new(3.0, 0.5, 0.0), 0.4, &mut Luck(3)), &eye, &mut out);
        let of = |i: usize, pick: fn(f32, f32) -> f32| out.positions.iter().map(|p| p[i]).reduce(pick).unwrap();
        (of(1, f32::max) - of(1, f32::min), of(1, f32::min))
    };
    // Both times in the far shape, once with nothing to grow yet.
    for kind in [Kind::Rabbit, Kind::Squirrel, Kind::Raccoon] {
        assert_eq!((batch::grown(kind, 5.0), batch::grown(kind, 24.0), batch::grown(kind, 60.0)), (1.0, 1.4, 1.4));
        let ((a, low), (b, foot)) = (size(kind, 19.0), size(kind, 26.0));
        assert!(b > a * 1.02 && b < a * 1.2 && (low - foot).abs() < 0.03, "{} {a} {b}, on {low} {foot}", kind.name());
    }
    assert!([Kind::Deer, Kind::Fox, Kind::Bee, Kind::Snake].iter().all(|k| batch::grown(*k, 60.0) == 1.0));
}

/// The faces of a picture: their corners, normal and colour.
fn faces(b: &Batch) -> Vec<([Vec3; 4], [i8; 4], [u8; 4])> {
    assert!(b.indices.len() == b.positions.len() / 4 * 6 && b.uvs.len() == b.positions.len());
    let corners = |k: usize| std::array::from_fn(|i| Vec3::from(b.positions[k * 4 + i]));
    (0..b.positions.len() / 4).map(|k| (corners(k), b.normals[k * 4], b.colours[k * 4])).collect()
}

#[test]
fn only_what_is_turned_away_from_the_eye_is_left_out() {
    let (shapes, station) = (Shapes::default(), station::Station::default());
    let mut places = Places::default();
    for i in 0..5 {
        let foot = Vec3::new(i as f32 - 2.0, 0.0, 3.0);
        places.tufts.put(flat(foot), foot);
    }
    for at in [Vec3::new(0.3, 1.6, -4.0), Vec3::new(2.0, 0.2, -3.0), Vec3::new(-1.0, 4.0, -1.0)] {
        let eye = Eye { at, forward: Vec3::Z, time: 2.3 };
        let picture = |seen_from: Option<Vec3>| {
            let mut out = Batch { seen_from, ..Batch::default() };
            for (i, kind) in Kind::ALL.into_iter().enumerate() {
                let mut body = Creature::new(kind, Vec3::ZERO, i as f32, &mut Luck(i as u64));
                (body.loot, body.pose) = (i % 2 == 0, [Pose::Stand, Pose::Low, Pose::Curl, Pose::Limp][i % 4]);
                body.pitch = i as f32 * 0.1;
                shapes.draw(&body, &eye, &mut out);
            }
            station.sways(&station::swaying(&places, eye.at), &eye, &mut out);
            faces(&out)
        };
        let (all, seen) = (picture(None), picture(Some(at)));
        // In the same order, and nothing that was not there before.
        let mut left = seen.iter().peekable();
        for face in &all {
            if left.next_if_eq(&face).is_none() {
                let [a, b, c, d] = face.0;
                let normal = (c - a).cross(d - b).normalize_or_zero();
                assert!((at - a).dot(normal) < 0.0, "{face:?} is missing from {at}");
            }
        }
        assert!(left.next().is_none());
        assert!(seen.len() * 10 < all.len() * 7, "{} of {} faces", seen.len(), all.len());
    }
}

#[test]
fn who_stands_still_notices_soon_what_changes_under_it() {
    let mut solids = World::default();
    let mut deer = Creature::new(Kind::Deer, FIELD, 0.4, &mut Luck(3));
    (0..90).for_each(|_| deer.stay(&solids, STEP));
    let stood = deer.at;
    (0..30).for_each(|_| deer.stay(&solids, STEP));
    assert!(deer.at == stood && deer.velocity == Vec3::ZERO && stood.distance(FIELD) < 0.01, "{:?}", deer.at);

    // A step is pushed under it: within a second it stands on that.
    solids.put(1, Obb::new(FIELD + Vec3::Y * 0.1, Vec3::new(3.0, 0.2, 3.0), 0.0, 0.0, Stuff::Floor));
    (0..30).for_each(|_| deer.stay(&solids, STEP));
    assert!((deer.at.y - 0.2).abs() < 0.01, "{:?}", deer.at);

    // Whoever puts it somewhere else need not wake it.
    deer.at = FIELD + Vec3::new(20.0, 1.0, 0.0);
    deer.stay(&solids, STEP);
    assert!(deer.at.y < 1.0 && deer.velocity != Vec3::ZERO);
}

#[test]
fn no_insect_in_sight_is_missed_for_its_home_being_out_of_sight() {
    let mut luck = Luck(5);
    for i in 0..4000 {
        let kind = [Kind::Butterfly, Kind::Bee, Kind::Dragonfly, Kind::Firefly][i % 4];
        let home = lift(luck.round(Vec2::ZERO, 0.0, 30.0), 0.0);
        let time = luck.between(0.0, 3600.0);
        let eye = Eye { at: Vec3::Y * 1.6, forward: Vec3::new(0.0, -0.1, 1.0).normalize(), time };
        if let Some(body) = bugs::fly(kind, home, i % 3, time) {
            assert!(body.at.distance(home) <= bugs::strays(kind), "{} strays {} m", kind.name(), body.at.distance(home));
            assert!(eye.may_see(home, bugs::strays(kind)) || eye.sees(body.at, 60.0).is_none(), "{} at {home}", kind.name());
        }
    }
}

#[test]
fn who_creeps_gets_nearer_to_the_deer_than_who_walks() {
    let flee_at = |speed: f32, low: bool| {
        let mut scene = Scene::new(FIELD, Vec3::X, 8.0);
        let mut wild = band(Kind::Deer, FIELD, &scene);
        let mut x = 65.0;
        while x > 0.0 {
            x -= speed * STEP;
            scene.walk(FIELD + Vec3::X * x, Vec3::NEG_X * speed, low);
            wild.step(&scene.senses(), &Places::default(), &mut Told::default(), STEP);
            if wild.all().any(|b| b.doing == Doing::Flee) {
                break;
            }
        }
        // From the nearest of them.
        let me = flat(scene.hero.unwrap().at);
        wild.all().map(|b| b.body.here().distance(me)).fold(f32::MAX, f32::min)
    };
    let (walks, creeps) = (flee_at(2.0, false), flee_at(1.0, true));
    assert!(walks > 25.0 && creeps < 22.0 && creeps < walks - 8.0, "walking {walks} m, creeping {creeps} m");
}

/// Walks up to the boar until one of them warns; then goes on or goes back. Whether there was a warning, and a blow.
fn meets_boar(backs_off: bool) -> (bool, bool) {
    let mut scene = Scene::new(FIELD, Vec3::X, 18.0);
    let mut wild = band(Kind::Boar, FIELD, &scene);
    let (mut x, mut warned) = (30.0, false);
    for _ in 0..(40.0 / STEP) as usize {
        let speed = match (warned, backs_off) {
            (false, _) => -1.5,
            (true, false) => 0.0,
            (true, true) => 4.0,
        };
        x += speed * STEP;
        scene.walk(FIELD + Vec3::X * x, Vec3::X * speed, false);
        let mut told = Told::default();
        wild.step(&scene.senses(), &Places::default(), &mut told, STEP);
        if told.0.iter().any(|n| matches!(n, News::Knock { .. })) {
            return (warned, true);
        }
        warned |= wild.all().any(|b| b.doing == Doing::Bluff);
        if warned && x > 60.0 {
            break;
        }
    }
    (warned, false)
}

#[test]
fn a_boar_warns_before_it_knocks_somebody_over() {
    assert_eq!(meets_boar(false), (true, true), "whoever stays is knocked over after a warning");
    assert_eq!(meets_boar(true), (true, false), "whoever goes is left alone");
}

#[test]
fn nobody_is_hurt_for_good() {
    assert_eq!((spare(100.0, 26.0), spare(30.0, 26.0), spare(8.0, 26.0)), (26.0, 20.0, 0.0));
    let scene = Scene::new(FIELD + Vec3::X * 60.0, Vec3::NEG_X, 8.0);
    let mut wild = band(Kind::Deer, FIELD, &scene);
    let mut told = Told::default();
    let at = wild.all().next().unwrap().body.middle();
    assert!(wild.shot(at + Vec3::X * 20.0, at, &mut told).is_some());
    assert!(wild.all().any(|b| b.down()));
    for _ in 0..(12.0 / STEP) as usize {
        wild.step(&scene.senses(), &Places::default(), &mut told, STEP);
    }
    assert!(wild.all().all(|b| !b.down()), "it gets up again");
    assert!(!told.0.iter().any(|n| matches!(n, News::Pay { .. })));
}

#[test]
fn drivers_brake_for_a_deer_and_feel_the_one_they_hit() {
    let mut scene = Scene::new(FIELD + Vec3::X * 40.0, Vec3::NEG_X, 8.0);
    let mut wild = band(Kind::Deer, FIELD, &scene);
    let deer = wild.all().next().unwrap().body.at;
    let mut car = Mover { id: 77, at: deer - Vec3::Z * 12.0, velocity: Vec3::Z * 8.0, half: Vec3::new(0.9, 0.7, 2.2), ..Mover::default() };
    scene.movers = vec![car];
    let mut told = Told::default();
    wild.step(&scene.senses(), &Places::default(), &mut told, STEP);
    assert!(told.0.iter().any(|n| matches!(n, News::Brake { car: 77, .. })), "{:?}", told.0);
    assert!(!told.0.iter().any(|n| matches!(n, News::Bump { .. })));

    car.at = wild.all().next().unwrap().body.at;
    scene.movers = vec![car];
    wild.step(&scene.senses(), &Places::default(), &mut told, STEP);
    assert!(told.0.iter().any(|n| matches!(n, News::Bump { car: 77, .. })));
    assert!(wild.all().next().unwrap().down());

    // The next one waits for what lies there, and a third for a raccoon that crosses.
    let lies = wild.all().next().unwrap().body.at;
    (car.id, car.at) = (78, lies - Vec3::Z * 12.0);
    scene.movers = vec![car];
    wild.step(&scene.senses(), &Places::default(), &mut told, STEP);
    assert!(told.0.iter().any(|n| matches!(n, News::Brake { car: 78, .. })));
    (car.id, car.at) = (79, FIELD + Vec3::new(200.0, 0.0, -12.0));
    scene.movers = vec![car];
    wild.crossing(FIELD + Vec3::X * 200.0, &scene.senses(), &mut told);
    wild.crossing(FIELD + Vec3::X * 200.0, &scene.senses(), &mut told);
    assert_eq!(told.0.iter().filter(|n| matches!(n, News::Brake { car: 79, .. })).count(), 1);
}

#[test]
fn a_deer_is_solid_but_never_inside_somebody_or_right_before_a_fast_car() {
    let scene = Scene::new(FIELD + Vec3::X * 10.0, Vec3::NEG_X, 8.0);
    let wild = band(Kind::Deer, FIELD, &scene);
    let deer = wild.all().next().unwrap().body;
    let solid = |m: Mover| wild.bulk(scene.eye, &[m]).any(|b| flat(b.centre).distance(deer.here()) < 0.01);
    let person = |off: f32| Mover { at: deer.at + Vec3::X * off, ..Mover::default() };
    let car = |off: f32, speed: f32| {
        let (at, velocity) = (deer.at - Vec3::Z * off, Vec3::Z * speed);
        Mover { at, velocity, half: Vec3::new(0.9, 0.7, 2.2), ..Mover::default() }
    };
    assert!(solid(person(1.3)) && !solid(person(0.0)));
    assert!(solid(car(8.0, 0.0)) && solid(car(8.0, 2.0)), "whoever rolls up to it is stopped");
    assert!(!solid(car(8.0, 30.0)) && solid(car(16.0, 30.0)), "whoever comes fast knocks it over");
    assert!(!solid(car(0.0, 0.0)));
}

#[test]
fn a_boar_leaves_somebody_alone_who_can_hardly_stand() {
    let mut scene = Scene::new(FIELD, Vec3::X, 18.0);
    let mut wild = band(Kind::Boar, FIELD, &scene);
    scene.walk(FIELD + Vec3::X * 4.0, Vec3::ZERO, false);
    scene.hero.as_mut().unwrap().weak = true;
    let mut told = Told::default();
    for _ in 0..(12.0 / STEP) as usize {
        wild.step(&scene.senses(), &Places::default(), &mut told, STEP);
        assert!(!wild.all().any(|b| matches!(b.doing, Doing::Bluff | Doing::Charge)));
    }
    assert!(!told.0.iter().any(|n| matches!(n, News::Knock { .. } | News::Tell(_))));
    assert!(weak(10.0) && !weak(30.0));
}

#[test]
fn the_otters_of_the_lake_come_up_within_reach_of_the_camera() {
    let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
    let solids = World::default();
    let places = Places::find(&city, &solids, &[]);
    let site = places.sites.around(LAKE.0, 130.0).map(|s| s.1).find(|s| s.kind == Kind::Otter).unwrap();
    let bank = (0..80).map(|i| site.at - Vec2::Y * (0.5 * i as f32)).find(|p| solids.walks(*p, 0.4)).unwrap();
    let mut scene = Scene::new(lift(bank, 0.0), Vec3::Z, 9.0);
    scene.walk(lift(bank, 0.0), Vec3::ZERO, true);
    let mut wild = Wild::new(4);
    wild.asked = Some(site);
    wild.plan(&scene.senses(), &Places::default(), false, 0.0);
    assert!(wild.all().count() > 0 && wild.all().all(|b| b.body.at.y < -1.0), "nobody sees them appear");
    let near = SUBJECTS.iter().find(|s| s.kind == Kind::Otter).unwrap().near;
    let mut seen = 0;
    for _ in 0..(40.0 / STEP) as usize {
        wild.step(&scene.senses(), &Places::default(), &mut Told::default(), STEP);
        seen += u32::from(wild.all().any(|b| b.body.at.y > -0.5 && b.body.middle().distance(lift(bank, 0.0)) < near));
    }
    assert!(seen > 150, "for a picture there were {seen} steps");
}

#[test]
fn the_panther_is_seen_seldom_and_never_near() {
    let mut scene = Scene::new(FIELD, Vec3::Z, 19.0);
    let mut wild = Wild::new(5);
    let (mut seen, mut nearest) = (0, f32::MAX);
    for i in 0..(200.0 / STEP) as usize {
        // Whoever sees it runs there.
        let at = scene.eye - Vec3::Y * 2.0;
        let way = wild.panther.as_ref().map_or(Vec3::ZERO, |c| lift((c.body.here() - flat(at)).normalize_or_zero() * 6.0, 0.0));
        scene.walk(at + way * STEP, way, false);
        if i % 24 == 0 {
            wild.plan(&scene.senses(), &Places::default(), false, 24.0 * STEP);
        }
        wild.step(&scene.senses(), &Places::default(), &mut Told::default(), STEP);
        if let Some(cat) = &wild.panther {
            seen += 1;
            nearest = nearest.min(cat.body.at.distance(at));
        }
    }
    assert!(seen > 30, "it came for {seen} steps");
    assert!(nearest > 30.0, "somebody got as near as {nearest} m");
}

#[test]
fn an_iguana_lets_go_of_its_tree_when_it_is_cold() {
    let mut scene = Scene::new(FIELD, Vec3::NEG_X, 3.0);
    // The wind has been from the north since the evening of day 2.
    scene.day = 3;
    assert!(scene.senses().cold());
    let mut places = Places::default();
    let foot = FIELD + Vec3::X * 25.0;
    places.trees.put(flat(foot), Tree { foot, radius: 0.15, crown: 2.6 });
    let mut life = Life::new(3, places, false);
    let mut told = Told::default();
    life.advance(&scene.senses(), STEP, &mut told);
    let high = |life: &Life| life.smalls.list.iter().find(|b| b.body.kind == Kind::Iguana).map(|b| (b.body.at.y, b.body.pose));
    assert!(high(&life).unwrap().0 > 1.5);

    scene.walk(foot - Vec3::X * 5.0, Vec3::ZERO, false);
    (0..60).for_each(|_| life.advance(&scene.senses(), STEP, &mut told));
    let (y, pose) = high(&life).unwrap();
    assert!(y < 0.1 && pose == Pose::Limp, "{y} {pose:?}");
    assert!(told.0.iter().any(|n| matches!(n, News::Tell(t) if t.contains("let go"))));
}

#[test]
fn an_iguana_lies_in_the_sun_on_a_trunk_where_there_are_no_garden_walls() {
    let mut scene = Scene::new(FIELD, Vec3::NEG_X, 12.0);
    let mut life = Life::new(3, grove(), false);
    let mut told = Told::default();
    let all = |life: &Life| -> Vec<Vec3> { life.smalls.list.iter().filter(|b| b.body.kind == Kind::Iguana).map(|b| b.body.at).collect() };
    for _ in 0..90 * 30 {
        life.advance(&scene.senses(), STEP, &mut told);
        // Low enough to be seen, and never down on the street.
        assert!(all(&life).iter().all(|p| (0.7..1.7).contains(&p.y)), "{:?}", all(&life));
    }
    let first = *all(&life).first().expect("no iguana");

    // Whoever only passes by does not matter to it, nor does a car that stands or drives along the street.
    let beside = lift(flat(first), 0.0);
    let car = Mover { half: Vec3::new(0.95, 0.7, 2.2), ..Mover::default() };
    scene.movers = vec![
        Mover { id: 2, at: beside + Vec3::X * 1.2, velocity: Vec3::Z * 1.4, ..Mover::default() },
        Mover { id: 3, at: beside + Vec3::X * 2.5, ..car },
        Mover { id: 4, at: beside - Vec3::X * 3.5, velocity: Vec3::Z * 13.0, ..car },
    ];
    (0..90).for_each(|_| life.advance(&scene.senses(), STEP, &mut told));
    assert!(all(&life).iter().any(|p| flat(*p).distance(flat(first)) < 0.4 && p.y < 1.7), "{:?}", all(&life));

    // Somebody who comes too near sends it up; it comes down again when they have gone.
    scene.walk(lift(flat(first), 0.0) + Vec3::X * 1.5, Vec3::ZERO, false);
    (0..60).for_each(|_| life.advance(&scene.senses(), STEP, &mut told));
    assert!(all(&life).iter().any(|p| flat(*p).distance(flat(first)) < 0.6 && p.y > 2.0), "{:?}", all(&life));
    scene.walk(lift(flat(first), 0.0) + Vec3::X * 12.0, Vec3::ZERO, false);
    (0..40 * 30).for_each(|_| life.advance(&scene.senses(), STEP, &mut told));
    assert!(all(&life).iter().any(|p| flat(*p).distance(flat(first)) < 0.6 && p.y < 1.7), "{:?}", all(&life));
}

/// Trees in rows, and a bin in the middle.
fn grove() -> Places {
    let mut places = Places::default();
    for i in -8..=8 {
        for k in -8..=8 {
            let foot = FIELD + Vec3::new(i as f32 * 13.0 + 4.0, 0.0, k as f32 * 13.0 + 4.0);
            places.trees.put(flat(foot), Tree { foot, radius: 0.15, crown: 2.6 });
        }
    }
    places.bins.put(flat(FIELD), FIELD + Vec3::Y * 0.95);
    places
}

fn presses(life: &mut Life, scene: &Scene, told: &mut Told, words: &str) {
    let (_, text, deed) = life.offer(&scene.senses()).unwrap_or_else(|| panic!("nothing is offered instead of {words}"));
    assert_eq!(text, words);
    life.act(deed, &scene.hero.unwrap(), &scene.solids, told);
}
/// Stands before somebody or something and looks at it.
fn stand_by(scene: &mut Scene, at: Vec3) {
    scene.walk(at + Vec3::X * 1.4, Vec3::ZERO, false);
    scene.hero.as_mut().unwrap().yaw = -std::f32::consts::FRAC_PI_2;
}
fn paid(told: &Told, amount: i64) -> bool {
    told.0.iter().any(|n| matches!(n, News::Pay { amount: a, .. } if *a == amount))
}

#[test]
fn whoever_follows_the_raccoon_softly_finds_the_watch() {
    let mut scene = Scene::new(FIELD, Vec3::X, 22.0);
    scene.walk(FIELD + Vec3::X * 25.0, Vec3::ZERO, false);
    let mut life = Life::new(11, grove(), false);
    let mut told = Told::default();
    life.soon();
    for _ in 0..(30.0 / STEP) as usize {
        life.advance(&scene.senses(), STEP, &mut told);
        if !matches!(life.jobs.job, Job::None) {
            break;
        }
    }
    let Job::Theft(theft) = &life.jobs.job else { panic!("no theft") };
    let post = theft.post;
    assert!(told.0.iter().any(|n| matches!(n, News::Come { who: Who::Robbed, .. })));
    life.folk.0[Who::Robbed as usize] = Some(post);
    stand_by(&mut scene, post);
    presses(&mut life, &scene, &mut told, "E  OFFER TO FOLLOW IT");

    let mut end = None;
    for _ in 0..(200.0 / STEP) as usize {
        let Job::Theft(theft) = &life.jobs.job else { panic!("lost it: {:?}", told.0) };
        if theft.stage == Chase::Dropped {
            end = theft.way.last().copied();
            break;
        }
        let me = scene.hero.unwrap().at;
        let to = theft.body.at - me;
        let way = if to.length() > 11.0 { lift(flat(to).normalize() * 2.2, 0.0) } else { Vec3::ZERO };
        scene.walk(me + way * STEP, way, true);
        life.advance(&scene.senses(), STEP, &mut told);
    }
    let end = end.expect("it got nowhere");
    assert!(end.distance(FIELD) > 35.0);
    stand_by(&mut scene, end);
    presses(&mut life, &scene, &mut told, "E  PICK UP THE WATCH");
    stand_by(&mut scene, post);
    presses(&mut life, &scene, &mut told, "E  GIVE THE WATCH BACK");
    assert!(paid(&told, WATCH_PAY) && matches!(life.jobs.job, Job::None));
}

#[test]
fn whoever_runs_after_the_raccoon_loses_it() {
    let mut scene = Scene::new(FIELD, Vec3::X, 22.0);
    scene.walk(FIELD + Vec3::X * 25.0, Vec3::ZERO, false);
    let mut life = Life::new(11, grove(), false);
    let mut told = Told::default();
    life.soon();
    (0..(30.0 / STEP) as usize).for_each(|_| life.advance(&scene.senses(), STEP, &mut told));
    // Nobody has come to ask for help: the errand ends by itself.
    assert!(matches!(life.jobs.job, Job::None) && told.0.contains(&News::Go(Who::Robbed)));

    life.soon();
    (0..24).for_each(|_| life.advance(&scene.senses(), STEP, &mut told));
    let Job::Theft(theft) = &life.jobs.job else { panic!("no theft") };
    let post = theft.post;
    life.folk.0[Who::Robbed as usize] = Some(post);
    stand_by(&mut scene, post);
    presses(&mut life, &scene, &mut told, "E  OFFER TO FOLLOW IT");
    for _ in 0..(60.0 / STEP) as usize {
        let Job::Theft(theft) = &life.jobs.job else { break };
        let me = scene.hero.unwrap().at;
        let way = lift(flat(theft.body.at - me).normalize_or_zero() * 6.0, 0.0);
        scene.walk(me + way * STEP, way, false);
        life.advance(&scene.senses(), STEP, &mut told);
    }
    assert!(matches!(life.jobs.job, Job::None) && !paid(&told, WATCH_PAY));
}

#[test]
fn a_snake_is_carried_out_of_a_shop_by_whoever_is_slow() {
    let door = FIELD + Vec3::Z * 60.0;
    let mut scene = Scene::new(FIELD, Vec3::NEG_Z, 12.0);
    scene.walk(FIELD, Vec3::ZERO, false);
    let mut life = Life::new(2, Places { shops: vec![shop_at(door)], ..Places::default() }, false);
    let mut told = Told::default();
    life.soon();
    life.advance(&scene.senses(), STEP, &mut told);
    let Job::Guest(guest) = &life.jobs.job else { panic!("no snake") };
    let (stand, first) = (guest.shop.stand, guest.body.at);
    life.folk.0[Who::Keeper as usize] = Some(stand);

    // Too fast: it is somewhere else.
    scene.walk(first + Vec3::X * 1.5, Vec3::NEG_X * 4.0, false);
    life.advance(&scene.senses(), STEP, &mut told);
    assert!(life.offer(&scene.senses()).is_none());
    scene.walk(first + Vec3::X * 1.5, Vec3::ZERO, false);
    (0..90).for_each(|_| life.advance(&scene.senses(), STEP, &mut told));
    let Job::Guest(guest) = &life.jobs.job else { panic!("the snake is gone") };
    let now = guest.body.at;
    assert!(now.distance(first) > 1.5, "it stayed");
    stand_by(&mut scene, now);
    presses(&mut life, &scene, &mut told, "E  PICK UP THE SNAKE");

    // Not before the shop, and not on the bare ground beside it.
    for (off, good) in [(6.0, false), (20.0, false), (34.0, true)] {
        scene.walk(door + Vec3::Z * off, Vec3::ZERO, false);
        life.advance(&scene.senses(), STEP, &mut told);
        assert_eq!(life.offer(&scene.senses()).is_some(), good, "{off} m from the door");
    }
    presses(&mut life, &scene, &mut told, "E  LET THE SNAKE GO");
    stand_by(&mut scene, stand);
    presses(&mut life, &scene, &mut told, "E  SAY THAT IT IS GONE");
    assert!(paid(&told, SNAKE_PAY) && matches!(life.jobs.job, Job::None));
}

#[test]
fn a_snake_is_let_go_at_the_marked_tree_even_from_the_street_and_not_onto_it() {
    let door = FIELD + Vec3::Z * 60.0;
    // The tree stands at the kerb of a street that runs along the x axis; beyond the pavement there is another shop.
    let foot = door + Vec3::Z * 21.0;
    let street = (Vec2::new(foot.x - 60.0, foot.z + 1.0), Vec2::new(foot.x + 60.0, foot.z + 11.0));
    let mut places = Places { shops: vec![shop_at(door)], roads: vec![street], ..Places::default() };
    places.trees.put(flat(foot), Tree { foot, radius: 0.15, crown: 2.6 });
    let mut scene = Scene::new(FIELD, Vec3::NEG_Z, 12.0);
    scene.walk(FIELD, Vec3::ZERO, false);
    let mut life = Life::new(2, places, false);
    let mut told = Told::default();
    life.soon();
    life.advance(&scene.senses(), STEP, &mut told);
    let Job::Guest(guest) = &life.jobs.job else { panic!("no snake") };
    stand_by(&mut scene, guest.body.at);
    presses(&mut life, &scene, &mut told, "E  PICK UP THE SNAKE");
    assert_eq!(life.jobs.mark(), Some(foot));

    scene.walk(foot + Vec3::Z * 5.0, Vec3::ZERO, false);
    assert!(life.offer(&scene.senses()).is_none(), "in the middle of the street");
    scene.walk(foot + Vec3::Z * 2.0, Vec3::ZERO, false);
    presses(&mut life, &scene, &mut told, "E  LET THE SNAKE GO");
    let at = life.all().find(|c| c.kind == Kind::Snake).unwrap().here();
    assert!(!life.places.on_road(at) && at.distance(flat(foot)) < 1.5, "{at}");
}

#[test]
fn an_errand_waits_for_open_shops_and_says_when_it_is_over() {
    let door = FIELD + Vec3::Z * 60.0;
    let mut scene = Scene::new(FIELD, Vec3::NEG_Z, 9.5);
    scene.walk(FIELD, Vec3::ZERO, false);
    let mut life = Life::new(2, Places { shops: vec![shop_at(door)], ..Places::default() }, false);
    let mut told = Told::default();
    life.soon();
    (0..30).for_each(|_| life.advance(&scene.senses(), STEP, &mut told));
    assert!(matches!(life.jobs.job, Job::None), "not every shop is open yet");
    scene.hour = 12.0;
    life.soon();
    (0..30).for_each(|_| life.advance(&scene.senses(), STEP, &mut told));
    let Job::Guest(guest) = &life.jobs.job else { panic!("no snake") };
    // The player is asked; then something frightens the shopkeeper away.
    let stand = guest.shop.stand;
    scene.walk(stand + Vec3::X * 2.0, Vec3::ZERO, false);
    let told_so = |told: &Told| told.0.iter().any(|n| matches!(n, News::Tell(t) if t.contains("stopped waiting")));
    life.advance(&scene.senses(), STEP, &mut told);
    assert!(told.0.iter().any(|n| matches!(n, News::Speak { who: "Shopkeeper", .. })) && !told_so(&told));
    (0..150).for_each(|_| life.advance(&scene.senses(), STEP, &mut told));
    assert!(matches!(life.jobs.job, Job::None) && told_so(&told));
}

#[test]
fn a_shop_has_its_snake_away_from_the_counter_and_its_keeper_off_the_street() {
    let anchor = |name: &str, z: f32| Anchor { name: name.into(), kind: String::new(), position: [FIELD.x, 0.0, z], yaw: 0.0 };
    let anchors = [anchor("shop-a-door", 0.0), anchor("shop-a-counter", 5.2)];
    let roof = Obb::new(FIELD + Vec3::new(0.0, 4.0, 5.2), Vec3::new(12.0, 0.2, 10.0), 0.0, 0.0, Stuff::Solid);
    // The street begins three metres before the door.
    let street = (Vec2::new(FIELD.x - 50.0, -17.0), Vec2::new(FIELD.x + 50.0, -3.0));
    let places = Places { roads: vec![street], ..Places::default() };
    assert!(places.shop(&World::default(), &anchors, &anchors[0]).is_none(), "nobody waits in a shop without a roof");
    let shop = places.shop(&World::from_boxes(vec![roof]), &anchors, &anchors[0]).unwrap();
    assert!(!places.on_road(flat(shop.stand)) && shop.stand.z < -1.0, "{}", shop.stand);
    assert!(shop.floor.iter().all(|p| p.distance(anchors[1].at()) > COUNTER && p.z > 0.0), "{:?}", shop.floor);
}

#[test]
fn the_ranger_s_board_can_be_read_while_the_telephone_rings() {
    let before = Vec3::new(-27.4, 0.0, -629.8);
    let mut scene = Scene::new(before, Vec3::NEG_Z, 10.0);
    scene.walk(before, Vec3::ZERO, false);
    scene.hero.as_mut().unwrap().yaw = std::f32::consts::PI;
    let (rank, text, deed) = Life::new(1, Places::default(), true).offer(&scene.senses()).unwrap();
    // A call has the rank 4, and who comes first keeps the line.
    assert!(rank > 4 && deed == Deed::Board, "{rank} {text}");
}

#[test]
fn the_camera_is_lent_and_each_new_picture_is_paid_once() {
    let mut scene = Scene::new(FIELD, Vec3::Z, 19.0);
    scene.walk(FIELD, Vec3::ZERO, false);
    let (mut round, mut told) = (Round::default(), Told::default());
    let folk = Folk([Some(FIELD + Vec3::Z * 2.0), None, None]);
    let fox = |z: f32| Creature::new(Kind::Fox, FIELD + Vec3::new(0.0, 1.5, z), 0.0, &mut Luck(1));
    let deed = |round: &Round, scene: &Scene, folk: &Folk, z: f32| {
        round.offer(&scene.senses(), &scene.hero.unwrap(), folk, false, [fox(z)].iter()).map(|o| o.2)
    };
    assert_eq!(deed(&round, &scene, &Folk::default(), 10.0), None, "no picture without a camera");
    let act = |round: &mut Round, told: &mut Told, deed: Deed, scene: &Scene| round.act(deed, &scene.hero.unwrap(), true, told);
    assert_eq!(deed(&round, &scene, &folk, 10.0), Some(Deed::Borrow));
    act(&mut round, &mut told, Deed::Borrow, &scene);

    let i = SUBJECTS.iter().position(|s| s.kind == Kind::Fox).unwrap();
    assert_eq!(deed(&round, &scene, &Folk::default(), 10.0), Some(Deed::Snap(i)));
    assert_eq!(deed(&round, &scene, &Folk::default(), 30.0), None, "too far away");
    assert_eq!(deed(&round, &scene, &Folk::default(), -10.0), None, "behind the camera");
    scene.solids = World::from_boxes(vec![Obb::new(FIELD + Vec3::new(0.0, 1.5, 5.0), Vec3::new(6.0, 3.0, 0.3), 0.0, 0.0, Stuff::Solid)]);
    assert_eq!(deed(&round, &scene, &Folk::default(), 10.0), None, "behind a wall");
    scene.solids = World::default();

    act(&mut round, &mut told, Deed::Snap(i), &scene);
    assert_eq!(deed(&round, &scene, &Folk::default(), 10.0), None, "it is on the roll");
    assert_eq!(deed(&round, &scene, &folk, 10.0), Some(Deed::HandIn));
    act(&mut round, &mut told, Deed::HandIn, &scene);
    assert!(paid(&told, SUBJECTS[i].pay) && !paid(&told, BONUS));
    assert_eq!(deed(&round, &scene, &folk, 10.0), Some(Deed::Ask));

    // The other eleven.
    round.album = Album { roll: 0xfff & !round.album.paid, ..round.album };
    act(&mut round, &mut told, Deed::HandIn, &scene);
    assert!(paid(&told, BONUS) && round.album.full);
}

#[test]
fn the_hut_stands_only_where_there_is_room() {
    assert!(station::stands(&World::default()));
    let there = World::from_boxes(vec![Obb::new(station::HUT + Vec3::Y, Vec3::splat(2.0), 0.0, 0.0, Stuff::Solid)]);
    assert!(!station::stands(&there));
    assert_eq!((station::solids(false).len(), station::solids(true).len()), (2, 4));
}

#[test]
fn a_long_lorry_is_near_by_its_end_and_whoever_does_not_count_is_not() {
    let mut scene = Scene::new(FIELD, Vec3::Z, 12.0);
    let lorry = Mover { id: 5, at: FIELD + Vec3::Z * 14.0, half: Vec3::new(1.3, 1.6, 6.0), ..Mover::default() };
    scene.movers = vec![Mover { id: 6, at: FIELD + Vec3::X * 40.0, ..Mover::default() }, lorry];
    let near = |reach: f32, all: bool| scene.senses().nearest(flat(FIELD), reach, |m| all || !m.is_vehicle()).map(|(m, gap)| (m.id, gap));
    assert!(near(9.0, true).is_some_and(|(id, gap)| id == 5 && (gap - 8.0).abs() < 1e-3));
    assert_eq!((near(7.0, true), near(9.0, false)), (None, None));
}

#[test]
fn high_grass_is_in_one_of_the_two_pictures_and_only_near_in_the_one_with_wind() {
    let (from, station) = (FIELD + Vec3::Y * 2.0, station::Station::default());
    // How many corners there are in the picture that stands and in the one that moves, of a tuft so far ahead.
    let corners = |far: f32, time: f32| {
        let mut places = Places::default();
        let foot = FIELD + Vec3::Z * far;
        places.tufts.put(flat(foot), foot);
        let (mut still, mut sways) = (Batch::default(), Batch::default());
        station.still(&places, false, from, &mut still);
        // The camera has come nearer since the first picture was made.
        let eye = Eye { at: from + Vec3::Z * (station::STRAYS - 0.1), forward: Vec3::Z, time };
        station.sways(&station::swaying(&places, from), &eye, &mut sways);
        (still.positions, sways.positions)
    };
    for far in [6.5, 12.0, 17.8, 18.5, 30.0, 50.0] {
        let ((still, sways), (_, later)) = (corners(far, 0.3), corners(far, 1.3));
        assert!(still.is_empty() != sways.is_empty(), "{far} m: {} and {}", still.len(), sways.len());
        assert_eq!(sways != later, far < 15.0, "{far} m");
    }
    assert!(corners(70.0, 0.0).0.is_empty());
}

#[test]
fn insects_are_few_and_stay_at_home_in_the_rain() {
    let mut places = Places::default();
    (0..200).for_each(|i| places.flowers.put(Vec2::new(i as f32 % 20.0, 2.0 + (i / 20) as f32), Vec3::new(i as f32 % 20.0, 0.0, 2.0)));
    let (shapes, eye) = (Shapes::default(), Eye { at: Vec3::new(10.0, 1.0, -2.0), forward: Vec3::Z, time: 40.0 });
    let many = |air: Air| Homes::near(&places, eye.at).draw(&air, &eye, &shapes, &mut Batch::default());
    let fine = Air { hour: 12.0, rain: 0.0, wind: 0.0, cold: false };
    assert!((1..=MOST).contains(&many(fine)));
    assert_eq!((many(Air { rain: 0.5, ..fine }), many(Air { hour: 3.0, ..fine })), (0, 0));
    let at = |t: f32| bugs::fly(Kind::Bee, FIELD, 0, t).unwrap().at;
    assert!(at(3.0) == at(3.0) && at(3.0) != at(4.0) && at(3.0).distance(FIELD) < 6.0);
}

#[test]
fn the_insects_are_the_same_wherever_near_by_their_homes_were_looked_up() {
    let mut places = Places::default();
    let mut luck = Luck(8);
    for i in 0..90 {
        let home = lift(luck.round(Vec2::ZERO, 0.0, 60.0), 0.0);
        [&mut places.flowers, &mut places.tufts, &mut places.banks][i % 3].put(flat(home), home);
    }
    let shapes = Shapes::default();
    for (i, hour) in [9.0, 12.0, 20.0, 23.0].into_iter().enumerate() {
        let eye = Eye { at: Vec3::new(3.0, 1.6, -2.0), forward: Vec3::Z, time: i as f32 * 71.0 };
        let air = Air { hour, rain: 0.0, wind: 0.0, cold: false };
        let seen = |from: Vec3| {
            let mut out = Batch::default();
            let many = Homes::near(&places, from).draw(&air, &eye, &shapes, &mut out);
            (many, out.positions)
        };
        let here = seen(eye.at);
        assert!(here.0 > 0, "nobody at {hour}");
        for beside in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            assert!(seen(eye.at + beside * (station::STRAYS - 0.1)) == here, "{beside} at {hour}");
        }
    }
}

#[test]
fn a_small_animal_notices_somebody_within_a_tenth_of_a_second() {
    let mut scene = Scene::new(FIELD, Vec3::Z, 12.0);
    let (places, mut told) = (Places::default(), Told::default());
    let mut smalls = Smalls::new(3);
    for i in 0..4 {
        smalls.list.push(Small::new(Kind::Squirrel, FIELD + Vec3::new(i as f32, 0.0, 2.0), Does::Idle, &mut Luck(i)));
    }
    (0..5).for_each(|_| smalls.step(&scene.senses(), &places, &mut told, STEP));
    assert!(smalls.list.iter().all(|b| b.doing != Does::Flee));
    scene.walk(FIELD + Vec3::new(1.5, 0.0, 1.0), Vec3::ZERO, false);
    (0..3).for_each(|_| smalls.step(&scene.senses(), &places, &mut told, STEP));
    assert!(smalls.list.iter().all(|b| b.doing == Does::Flee), "{:?}", smalls.list.iter().map(|b| b.doing).collect::<Vec<_>>());
}

#[test]
fn fireflies_and_dragonflies_can_be_put_somewhere() {
    let shapes = Shapes::default();
    for (kind, hour) in [(Kind::Firefly, 21.0), (Kind::Dragonfly, 12.0), (Kind::Butterfly, 12.0)] {
        let mut life = Life::new(1, Places::default(), false);
        // Some homes have none.
        (0..12).for_each(|i| life.place(kind, FIELD + Vec3::new(i as f32 - 6.0, 0.0, 6.0)));
        let air = Air { hour, rain: 0.0, wind: 0.0, cold: false };
        let seen = |time: f32| {
            let eye = Eye { at: FIELD + Vec3::Y * 1.6, forward: Vec3::Z, time };
            Homes::near(&life.places, eye.at).draw(&air, &eye, &shapes, &mut Batch::default())
        };
        assert!((0..8).any(|t| seen(t as f32) > 0), "no {}", kind.name());
    }
}

#[test]
fn many_homes_give_few_animals_and_the_same_seed_the_same_ones() {
    let run = |most: (usize, usize), seconds: f32| {
        let mut places = grove();
        let kinds = [Kind::Deer, Kind::Boar, Kind::Rabbit, Kind::Pony, Kind::Fox, Kind::Armadillo];
        for i in 0..60u32 {
            let at = flat(FIELD) + Vec2::new((i % 10) as f32 * 30.0 - 150.0, (i / 10) as f32 * 40.0 - 120.0);
            places.sites.put(at, Site { id: i, kind: kinds[i as usize % 6], at, range: 12.0, road: None });
            let a = lift(at + Vec2::Y * 9.0, 1.2);
            places.walls.put(flat(a), Line { a, b: a + Vec3::X * 8.0 });
        }
        let mut scene = Scene::new(FIELD, Vec3::Z, 17.0);
        let mut life = Life::new(9, places, false);
        life.wild.most = most;
        let mut told = Told::default();
        for i in 0..(seconds / STEP) as usize {
            let way = Vec3::new(2.0, 0.0, 0.5);
            scene.walk(FIELD + way * (i as f32 * STEP) - Vec3::X * 90.0, way, false);
            life.advance(&scene.senses(), STEP, &mut told);
            assert!(life.wild.bands.len() <= most.0 && life.wild.all().count() <= most.1 + 1 && life.smalls.list.len() <= 23);
            assert!(life.bulk(scene.eye, &scene.movers).count() <= crate::wants::BACKS);
        }
        life.all().map(|c| (c.kind, c.at)).collect::<Vec<_>>()
    };
    let (a, b) = (run(LEVELS[1], 90.0), run(LEVELS[1], 90.0));
    assert!(a.len() > 4 && a == b);
    // A weak machine has fewer, and still some.
    assert!(!run(LEVELS[0], 20.0).is_empty());
}

#[test]
fn homes_keep_away_from_the_ground_of_others() {
    let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
    let places = Places::find(&city, &World::default(), &[]);
    let all: Vec<Site> = places.sites.around(Vec2::ZERO, 3000.0).map(|s| s.1).collect();
    assert!(all.len() > 60 && !places.marsh, "{} homes", all.len());
    // The farm, the horses, the zoo, the airfield, and the wetland, which is not there now.
    let others = [
        [-1000.0, 330.0, -700.0, 620.0],
        [-1000.0, 660.0, -700.0, 900.0],
        [-420.0, -960.0, -120.0, -710.0],
        [-965.0, -250.0, -740.0, 250.0],
        [84.0, -1000.0, 659.0, -700.0],
    ];
    for s in all {
        let inside = others.iter().any(|o| (o[0]..o[2]).contains(&s.at.x) && (o[1]..o[3]).contains(&s.at.y));
        let city = s.at.abs().max_element() < 620.0;
        assert!(!inside && (!city || s.kind == Kind::Otter), "a {} at {}", s.kind.name(), s.at);
    }
}

/// Shoots from high above, where nobody is in the way, at the first of them, or `beside` its middle, as a share of its width.
fn shoot(wild: &mut Wild, scene: &Scene, beside: f32, told: &mut Told) -> (u32, Option<(Vec3, bool)>) {
    let b = wild.bands[0].all[0];
    let to = b.body.middle() + Vec3::X * beside * b.body.kind.girth().0 * b.body.size;
    (b.id, wild.hunted(to + Vec3::Y * 40.0, to - Vec3::Y * 0.3, &scene.senses(), told))
}
fn shots(told: &Told, id: u32) -> Vec<bool> {
    let of = |n: &News| if let News::Shot { id: i, dead, .. } = n { (*i == id).then_some(*dead) } else { None };
    told.0.iter().filter_map(of).collect()
}

#[test]
fn a_clean_shot_in_season_ends_it_at_once_and_the_body_stays_until_it_is_taken() {
    let mut scene = Scene::new(FIELD, Vec3::X, 8.0);
    scene.hunt.open = vec![Kind::Deer];
    let (mut wild, mut told) = (band(Kind::Deer, FIELD, &scene), Told::default());
    let many = wild.bands[0].all.len();
    let (id, hit) = shoot(&mut wild, &scene, 0.0, &mut told);
    assert!(id >= 1000 && hit.is_some_and(|h| h.1));
    assert_eq!(shots(&told, id), [false, true]);
    assert_eq!((wild.dead.len(), wild.all().count()), (1, many - 1));
    // Nobody can take a picture of it, and it does not get up again.
    for _ in 0..600 {
        wild.step(&scene.senses(), &Places::default(), &mut told, STEP);
    }
    assert!(wild.dead[0].down() && wild.dead[0].body.pose == Pose::Limp && wild.all().all(|b| b.id != id));
    // In a car it goes along, however far.
    let far = FIELD + Vec3::Z * 900.0;
    wild.haul(id, far, 1.0, true);
    wild.plan(&scene.senses(), &Places::default(), false, 1.0);
    assert!(wild.dead[0].body.at == far && wild.dead[0].hidden);
    wild.take(id);
    assert!(wild.dead.is_empty());
}

#[test]
fn a_bad_shot_leaves_a_trail_and_the_animal_falls_later() {
    let mut scene = Scene::new(FIELD, Vec3::X, 8.0);
    scene.hunt.open = vec![Kind::Deer];
    let (mut wild, mut told) = (band(Kind::Deer, FIELD, &scene), Told::default());
    let from = wild.bands[0].all[0].body.at;
    let (id, _) = shoot(&mut wild, &scene, 0.8, &mut told);
    assert_eq!(shots(&told, id), [false]);
    for _ in 0..(16.0 / STEP) as u32 {
        wild.step(&scene.senses(), &Places::default(), &mut told, STEP);
    }
    assert_eq!(shots(&told, id), [false, true]);
    let trail = told.0.iter().filter(|n| matches!(n, News::Trod { hurt: true, .. })).count();
    let far = wild.dead[0].body.at.distance(from);
    assert!(trail > 6 && (15.0..160.0).contains(&far), "{trail} prints, {far} m");
}

#[test]
fn out_of_season_nothing_dies_and_it_is_reported() {
    let scene = Scene::new(FIELD, Vec3::X, 8.0);
    let (mut wild, mut told) = (band(Kind::Deer, FIELD, &scene), Told::default());
    let (id, hit) = shoot(&mut wild, &scene, 0.0, &mut told);
    assert!(hit.is_some_and(|h| !h.1) && wild.dead.is_empty() && wild.bands[0].all[0].doing == Doing::Stunned);
    assert_eq!(shots(&told, id), [false]);
}

#[test]
fn a_bear_that_is_shot_at_comes_for_the_hunter() {
    let mut scene = Scene::new(FIELD, Vec3::X, 20.0);
    let (mut wild, mut told) = (band(Kind::Bear, FIELD, &scene), Told::default());
    let at = wild.bands[0].all[0].body.at;
    scene.walk(at + Vec3::X * 15.0, Vec3::ZERO, false);
    let from = scene.hero.unwrap().at + Vec3::Y;
    assert!(wild.hunted(from, wild.bands[0].all[0].body.middle(), &scene.senses(), &mut told).is_some());
    assert_eq!(wild.bands[0].all[0].doing, Doing::Charge);
}

#[test]
fn deer_smell_who_stands_upwind_and_come_to_a_call() {
    let wary = |scent: Vec2| {
        let mut scene = Scene::new(FIELD, Vec3::X, 8.0);
        scene.hunt.scent = scent;
        let mut wild = band(Kind::Deer, FIELD, &scene);
        // Hidden and still, 40 m away: only the nose is left.
        scene.hunt.shown = 0.0;
        scene.walk(FIELD + Vec3::X * 40.0, Vec3::ZERO, true);
        (0..90).for_each(|_| wild.step(&scene.senses(), &Places::default(), &mut Told::default(), STEP));
        wild.all().map(|b| b.wary).fold(0.0, f32::max)
    };
    assert!(wary(Vec2::NEG_X * 70.0) > 0.3 && wary(Vec2::X * 70.0) == 0.0);

    let mut scene = Scene::new(FIELD, Vec3::X, 8.0);
    let to = flat(FIELD) + Vec2::Y * 45.0;
    scene.hunt.lures = vec![(Kind::Deer, to, 80.0)];
    let mut wild = band(Kind::Deer, FIELD, &scene);
    for _ in 0..(80.0 / STEP) as u32 {
        wild.step(&scene.senses(), &Places::default(), &mut Told::default(), STEP);
    }
    let near = wild.all().filter(|b| b.body.here().distance(to) < 14.0).count();
    assert!(near >= 3, "only {near} came");
}

#[test]
fn the_hunts_own_animal_comes_once_and_not_again() {
    let mut scene = Scene::new(FIELD + Vec3::Z * 60.0, Vec3::Z, 20.0);
    scene.hunt.open = vec![Kind::Boar];
    scene.hunt.special = vec![(Kind::Boar, 7, 1.3, flat(FIELD))];
    let mut wild = Wild::new(3);
    let mut told = Told::default();
    (0..3).for_each(|_| wild.plan(&scene.senses(), &Places::default(), true, 1.0));
    assert_eq!(wild.all().filter(|b| b.id == 7).count(), 1);
    assert_eq!(shoot(&mut wild, &scene, 0.0, &mut told).0, 7);
    (0..3).for_each(|_| wild.plan(&scene.senses(), &Places::default(), true, 1.0));
    assert_eq!((wild.dead.len(), wild.all().filter(|b| b.id == 7).count()), (1, 0));
}

#[test]
fn what_is_shot_waits_for_the_hunter_wherever_they_go() {
    let mut scene = Scene::new(FIELD, Vec3::X, 8.0);
    scene.hunt.open = vec![Kind::Deer];
    let (mut wild, mut told) = (band(Kind::Deer, FIELD, &scene), Told::default());
    let (id, _) = shoot(&mut wild, &scene, 0.8, &mut told);
    // The limit is reached by another one, and the hunter is far off before it falls.
    scene.hunt.open.clear();
    scene.eye += Vec3::Z * 240.0;
    for k in 0..(16.0 / STEP) as u32 {
        wild.step(&scene.senses(), &Places::default(), &mut told, STEP);
        if k.is_multiple_of(30) {
            wild.plan(&scene.senses(), &Places::default(), false, 1.0);
        }
    }
    assert_eq!(shots(&told, id), [false, true], "it vanished with the bolt in it");
    assert!(told.0.iter().any(|n| matches!(n, News::Trod { hurt: true, .. })), "no trail to follow");
    wild.plan(&scene.senses(), &Places::default(), false, 1.0);
    assert_eq!(wild.dead.len(), 1, "sold without a body");
    wild.take(id);
    assert!(wild.dead.is_empty());
}

#[test]
fn a_wounded_one_can_be_ended_when_the_season_is_over() {
    let mut scene = Scene::new(FIELD, Vec3::X, 8.0);
    scene.hunt.open = vec![Kind::Deer];
    let (mut wild, mut told) = (band(Kind::Deer, FIELD, &scene), Told::default());
    let (id, _) = shoot(&mut wild, &scene, 0.8, &mut told);
    scene.hunt.open.clear();
    let (again, hit) = shoot(&mut wild, &scene, 0.0, &mut told);
    assert!(again == id && hit.is_some_and(|h| h.1));
    assert_eq!(shots(&told, id), [false, false, true]);
}
