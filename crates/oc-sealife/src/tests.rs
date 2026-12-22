use crate::{
    batch::{Batch, Eye, MOST},
    beach::Beach,
    body::{Detail, Pose, Shape, Shapes, bend, shape},
    geo::{Luck, flat, lift, within, wrap},
    kinds::{Kind, Kind::*, Waters},
    life::{Bulk, Life},
    loner::{Loner, Mind},
    places::*,
    reef::{HIGHEST, Reef, inside},
    roam::Roam,
    school::School,
    senses::{Guest, Hero, Hull, News, Senses, Threat, Told, open},
    tasks::{Aboard, Deed, Done, FARE, Leg, Tasks, list},
    whales::{Pod, track},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{Kind as Solid, Obb, Shore, World};

const DT: f32 = 1.0 / 30.0;

/// The bay's bed without its hollows and islands, and a lake like a tub.
pub fn bed(p: Vec2) -> f32 {
    if p.x <= QUAY {
        return if lake_ring(p) < 1.0 { -3.5 } else { 0.0 };
    }
    let shelf = -6.5 - 0.0185 * (p.x - EDGE).max(0.0);
    if p.y > MOLE {
        return shelf;
    }
    let sand = if p.x > 664.0 { -2.6 - 0.2 * (p.x - 664.0) } else { -0.05 * (p.x - QUAY) };
    sand.max(shelf)
}

struct Scene {
    eye: Vec3,
    forward: Vec3,
    hour: f32,
    day: u32,
    guests: Vec<Guest>,
    hulls: Vec<Hull>,
    hero: Option<Hero>,
    feeding: Vec<Vec3>,
    reef: Reef,
    /// A wall somewhere, for the camera.
    wall: Option<Obb>,
}
impl Scene {
    fn at(eye: Vec3) -> Scene {
        let reef = Reef::default();
        // A day without a net.
        Scene { eye, forward: Vec3::X, hour: 12.0, day: 2, guests: vec![], hulls: vec![], hero: None, feeding: vec![], reef, wall: None }
    }
    fn reef() -> Scene {
        Scene { reef: Reef::new(&bed), ..Scene::at(lift(REEF - Vec2::X * 20.0, -5.0)) }
    }
    fn diver(mut self, at: Vec3) -> Scene {
        self.guests = vec![Guest { at, velocity: Vec3::ZERO, player: true, swims: true }];
        self.hero = Some(Hero { at: at - Vec3::Y, swims: true, on_foot: true, busy: false });
        self
    }
    fn with<T>(&self, then: impl FnOnce(&Senses) -> T) -> T {
        let eye = Eye { at: self.eye, forward: self.forward };
        let clear = |from: Vec3, to: Vec3| {
            let mut solids = World::from_boxes(Vec::new());
            solids.shore = Some(Shore { bed, wheels: |p, _| p });
            self.wall.iter().for_each(|w| solids.put(1, *w));
            open(&solids, from, to)
        };
        then(&Senses {
            eye,
            day: self.day,
            hour: self.hour,
            rain: 0.0,
            guests: &self.guests,
            hulls: &self.hulls,
            hero: self.hero,
            bed: &bed,
            swell: &level,
            feeding: &self.feeding,
            loud: &[],
            reef: &self.reef,
            open: &clear,
        })
    }
}

fn run(one: &mut Loner, scene: &Scene, seconds: f32) -> Told {
    let mut told = Told::default();
    scene.with(|s| (0..(seconds / DT) as usize).for_each(|_| one.step(s, &[], DT, &mut told)));
    told
}

// ---- shapes -------------------------------------------------------------------------------------------------------------

#[test]
fn every_kind_has_a_shape_near_and_plainer_ones_far_away() {
    for kind in Kind::all() {
        let [near, far, speck] = [Detail::Near, Detail::Plain, Detail::Speck].map(|d| shape(kind, d));
        assert!(!speck.is_empty() && speck.len() <= far.len() && far.len() <= near.len(), "{kind:?}: {} and {}", near.len(), far.len());
        assert!(near.len() <= 240 && far.len() <= 130, "{kind:?}: {} and {}", near.len(), far.len());
        // Each point is bent once, and the faces are still the same.
        let drawn = Shape::new(&near);
        assert!(drawn.points.len() <= near.len() * 3, "{kind:?}: {} points", drawn.points.len());
        assert!(near.iter().zip(&drawn.sides).all(|(f, side)| f.at == side.at.map(|i| drawn.points[usize::from(i)].0)));
        for f in near {
            assert!(f.normal.is_normalized(), "{kind:?}");
            assert!(f.at.iter().all(|p| p.length() < 1.0), "{kind:?} reaches out to {:?}", f.at);
        }
    }
}

#[test]
fn a_stroke_bends_a_body_but_does_not_tear_it() {
    for kind in Kind::all() {
        let near = shape(kind, Detail::Near);
        for step in 0..12 {
            for spread in [0.0, 1.0] {
                let pose = Pose { phase: step as f32 * 0.55, spread, ..Pose::default() };
                for f in &near {
                    let to = f.at.map(|p| bend(kind, p, f.limb, &pose));
                    assert!(to.iter().all(|p| p.is_finite() && p.length() < 1.3), "{kind:?} at {step}");
                    // No side of a face becomes much longer than it was.
                    for (a, b) in [(0, 1), (1, 2)] {
                        assert!(to[a].distance(to[b]) < f.at[a].distance(f.at[b]) * 2.5 + 0.12, "{kind:?} is torn at {step}");
                    }
                }
            }
        }
    }
}

// ---- schools ------------------------------------------------------------------------------------------------------------

#[test]
fn a_school_turns_as_one() {
    let scene = Scene::at(Vec3::new(900.0, -5.0, 0.0));
    let home = Vec2::new(900.0, 0.0);
    let mut school = School::new(Mackerel, 24, lift(home, -6.0), home, 500.0, Luck(3));
    scene.with(|s| (0..30).for_each(|_| school.step(s, &[], DT)));
    let old = school.yaw;
    school.turn_to(old + 2.8);
    scene.with(|s| (0..36).for_each(|_| school.step(s, &[], DT)));
    assert!(wrap(school.yaw - old).abs() > 2.5);
    let astray = school.fish.iter().filter(|f| wrap(f.yaw - school.yaw).abs() > 0.45).count();
    assert_eq!(astray, 0, "of {}", school.fish.len());
}

#[test]
fn a_school_parts_round_a_diver_and_closes_again() {
    let scene = Scene::at(Vec3::new(900.0, -5.0, 0.0));
    let home = Vec2::new(900.0, 0.0);
    let mut school = School::new(Mackerel, 30, lift(home, -6.5), home, 500.0, Luck(5));
    let nearest = |k: &School| k.fish.iter().map(|f| f.at.distance(k.middle)).fold(f32::MAX, f32::min);
    scene.with(|s| {
        (0..30).for_each(|_| school.step(s, &[], DT));
        assert!(nearest(&school) < 2.0);
        for _ in 0..90 {
            let diver = Threat { at: school.middle, reach: 3.0, calm: true };
            school.step(s, &[diver], DT);
        }
        assert!(nearest(&school) > 0.9, "a fish is only {} away", nearest(&school));
        (0..240).for_each(|_| school.step(s, &[], DT));
        assert!(nearest(&school) < 2.0, "the hole stays open");
    });
}

#[test]
fn what_nobody_can_see_from_above_takes_long_steps() {
    let home = Vec2::new(1100.0, 0.0);
    let moves = |down: f32, eye: f32| {
        let scene = Scene::at(lift(home, eye));
        let mut school = School::new(Mackerel, 16, lift(home, SEA - down), home, 60.0, Luck(5));
        let mut moves = 0;
        scene.with(|s| {
            for _ in 0..30 {
                let before = school.fish[0].at;
                school.step(s, &[], DT);
                moves += usize::from(school.fish[0].at != before);
            }
        });
        moves
    };
    assert_eq!((moves(2.0, 2.0), moves(9.0, -6.0)), (30, 30), "a shadow near the boat, and a school beside a diver");
    assert!((9..=11).contains(&moves(9.0, 2.0)), "{} steps deep under a boat", moves(9.0, 2.0));
}

#[test]
fn nobody_swims_over_land_or_into_the_sand() {
    let home = Vec2::new(690.0, -300.0);
    let scene = Scene::at(lift(home, -3.0));
    let mut school = School::new(Herring, 16, lift(home, -4.0), home, 60.0, Luck(9));
    let mut cod = Loner::new(Cod, lift(home, -5.0), 40.0, Luck(10));
    let mut told = Told::default();
    scene.with(|s| {
        for _ in 0..3600 {
            school.step(s, &[], DT);
            cod.step(s, &[], DT, &mut told);
            assert!(s.deep(flat(school.middle), 0.5));
            assert!(s.deep(flat(cod.at), 0.4), "the cod is on the beach at {}", cod.at);
            for f in &school.fish {
                assert!(f.at.y < SEA && f.at.y > bed(flat(f.at)), "{}", f.at);
            }
        }
    });
}

// ---- those who live alone -----------------------------------------------------------------------------------------------

#[test]
fn the_moray_looks_out_and_goes_in_when_somebody_comes() {
    let hole = Vec3::new(900.0, -9.0, 0.0);
    let mut moray = Loner::moray(hole, 0.0, Luck(1));
    run(&mut moray, &Scene::at(hole), 6.0);
    assert!(moray.spread > 0.45, "{}", moray.spread);
    run(&mut moray, &Scene::at(hole).diver(hole + Vec3::Z), 1.5);
    assert!(moray.spread < 0.1, "{}", moray.spread);
}

#[test]
fn a_ray_lies_under_the_sand_until_it_is_nearly_stepped_on() {
    let home = Vec3::new(900.0, bed(Vec2::new(900.0, 0.0)), 0.0);
    let mut ray = Loner::new(Ray, home, 12.0, Luck(2));
    run(&mut ray, &Scene::at(home), 0.5);
    assert!(ray.mind == Mind::Hidden && ray.dye.1 > 0.7);
    let near = ray.at + Vec3::X;
    let told = run(&mut ray, &Scene::at(home).diver(near), 1.6);
    assert!(told.0.iter().any(|n| matches!(n, News::Dust { .. })));
    assert!(ray.at.y > bed(flat(ray.at)) + 0.25 && ray.dye.1 < 0.3, "{ray:?}");
    run(&mut ray, &Scene::at(home + Vec3::X * 90.0), 7.0);
    assert!(ray.mind == Mind::Hidden && ray.at.distance(home) > 0.5, "{ray:?}");
}

#[test]
fn an_octopus_is_a_stone_then_flashes_then_is_gone_behind_its_ink() {
    let home = Vec3::new(900.0, bed(Vec2::new(900.0, 0.0)), 0.0);
    let mut octopus = Loner::new(Octopus, home, 5.0, Luck(4));
    run(&mut octopus, &Scene::at(home), 3.0);
    assert!(octopus.at.distance(home) < 0.1 && octopus.dye.1 > 0.7);
    let scene = Scene::at(home).diver(home + Vec3::X * 1.5);
    run(&mut octopus, &scene, 0.3);
    assert_eq!(octopus.mind, Mind::Flash);
    let told = run(&mut octopus, &scene, 1.6);
    assert_eq!(told.0.iter().filter(|n| matches!(n, News::Ink { .. })).count(), 1);
    assert!(matches!(octopus.mind, Mind::Flee(_)) && octopus.spread < 0.2, "{octopus:?}");
    run(&mut octopus, &Scene::at(home), 5.0);
    assert!(octopus.mind == Mind::Hidden && octopus.at.distance(home) > 2.0, "{octopus:?}");
}

#[test]
fn a_reef_shark_keeps_to_itself() {
    let home = Vec3::new(900.0, -8.0, 0.0);
    let mut shark = Loner::new(ReefShark, home, 20.0, Luck(6));
    shark.at = home + Vec3::X * 14.0;
    let scene = Scene::at(home).diver(home);
    let mut told = Told::default();
    let mut nearest = f32::MAX;
    scene.with(|s| {
        for _ in 0..2700 {
            shark.step(s, &[], DT, &mut told);
            nearest = nearest.min(shark.at.distance(home));
        }
    });
    assert!(nearest > 2.5, "it came as near as {nearest}");
    assert!(told.0.is_empty());
}

#[test]
fn a_reef_shark_goes_over_the_corals_and_not_through_them() {
    let scene = Scene::reef();
    let rock = scene.reef.rocks[5];
    let mut shark = Loner::new(ReefShark, lift(rock.at, rock.top + 1.5), 27.0, Luck(3));
    let mut told = Told::default();
    let (mut over, mut highest, mut fastest, mut rocks) = (f32::MAX, f32::MIN, 0.0_f32, 0);
    scene.with(|s| {
        // Far from the camera it only moves with every third step: a tenth of a second at a time.
        for _ in 0..2400 {
            let before = shark.at.y;
            (0..3).for_each(|_| shark.step(s, &[], DT, &mut told));
            if let Some(top) = s.reef.top(flat(shark.at)) {
                (over, rocks) = (over.min(shark.at.y - top), rocks + 1);
            }
            highest = highest.max(shark.at.y);
            fastest = fastest.max((shark.at.y - before).abs() / (3.0 * DT));
        }
    });
    assert!(rocks > 100 && over > 0.6, "it was {over} over a rock, {rocks} times");
    assert!(highest < SEA - 1.2 && fastest < 2.2, "up to {highest}, with {fastest} m/s");
}

#[test]
fn a_turtle_comes_up_to_breathe() {
    let home = Vec3::new(900.0, -8.0, 0.0);
    let mut turtle = Loner::new(Turtle, home, 15.0, Luck(7));
    let scene = Scene::at(home + Vec3::X * 30.0);
    let mut told = Told::default();
    let mut highest = f32::MIN;
    scene.with(|s| {
        for _ in 0..(150.0 / DT) as usize {
            turtle.step(s, &[], DT, &mut told);
            highest = highest.max(turtle.at.y);
        }
    });
    assert!(highest > SEA - 0.4 && highest < SEA + 0.2, "{highest}");
    assert!(told.0.iter().any(|n| matches!(n, News::Sound { name: "blow", .. })));
}

#[test]
fn a_jellyfish_stings_a_little_and_not_all_the_time() {
    let at = Vec3::new(900.0, -5.0, 0.0);
    let mut jelly = Loner::new(Jelly, at, 5.0, Luck(8));
    let told = run(&mut jelly, &Scene::at(at).diver(at), 2.0);
    let stings: Vec<_> = told.0.iter().filter(|n| matches!(n, News::Sting { .. })).collect();
    assert_eq!(stings.len(), 1);
    assert!(matches!(stings[0], News::Sting { amount, .. } if *amount <= 5.0));
}

#[test]
fn the_beach_has_the_same_crabs_when_one_comes_back() {
    let scene = Scene::at(Vec3::new(640.0, 1.0, -400.0));
    let mut beach = Beach::default();
    let who = |b: &Beach| b.all.iter().map(|l| (l.kind, l.home)).collect::<Vec<_>>();
    scene.with(|s| beach.settle(s));
    let first = who(&beach);
    assert!(!first.is_empty() && first.len() <= 14);
    assert!(first.iter().all(|(_, p)| on_beach(flat(*p)) && (-2.7..-1.2).contains(&p.y)));
    // The crabs leave room for those at the water's edge.
    assert!([Crab, Starfish].iter().all(|k| first.iter().any(|(kind, _)| kind == k)), "{first:?}");
    Scene::at(Vec3::new(300.0, 1.0, -400.0)).with(|s| beach.settle(s));
    assert!(beach.all.is_empty());
    scene.with(|s| beach.settle(s));
    assert_eq!(who(&beach), first);
}

// ---- the reef -----------------------------------------------------------------------------------------------------------

#[test]
fn boats_pass_over_the_reef_and_everybody_has_a_place_on_it() {
    let reef = Reef::new(&bed);
    let (low, high) = reef.bounds();
    assert!(high.y <= HIGHEST + 0.05, "it reaches up to {}", high.y);
    assert!(low.x > REEF.x - 45.0 && high.x < REEF.x + 45.0 && low.z > REEF.y - 45.0 && high.z < REEF.y + 45.0);
    assert!(reef.faces.len() < 24_000, "{} faces", reef.faces.len());
    assert!(reef.holes.len() >= 6 && reef.seats.len() >= 5 && reef.sand.len() >= 22 && reef.fans.len() >= 11);
    assert!(reef.sand.iter().all(|p| !inside(&reef.rocks, lift(*p, bed(*p)), 0.5)));
    // The same seed, the same reef.
    assert_eq!(Reef::new(&bed).bounds(), (low, high));
}

#[test]
fn a_diver_does_not_swim_through_rocks_or_whales() {
    let reef = Reef::new(&bed);
    for r in &reef.rocks {
        let p = Life::keep_out(&reef, &[], lift(r.at, r.foot + 0.8), 0.35);
        let o = r.solid();
        let out = (o.axes.transpose() * (p - o.centre)).abs() - o.half;
        assert!(out.max_element() > 0.3, "still inside at {p}");
        // Nor does an animal beside the rock press anybody into it.
        let beside = Bulk { from: p + (p - o.centre) * 0.1, to: p + (p - o.centre) * 0.1, round: 0.4, heavy: false };
        let q = Life::keep_out(&reef, &[beside], p, 0.35);
        let out = (o.axes.transpose() * (q - o.centre)).abs() - o.half;
        assert!(out.max_element() > 0.3, "pressed into the rock at {q}");
    }
    let whale = Bulk { from: Vec3::ZERO, to: Vec3::X * 8.0, round: 1.2, heavy: true };
    let p = Life::keep_out(&Reef::default(), &[whale], Vec3::new(4.0, 0.2, 0.0), 0.35);
    assert!((p.y - 1.55).abs() < 1e-3 && (p.x - 4.0).abs() < 1e-3, "{p}");
    let free = Vec3::new(4.0, 3.0, 0.0);
    assert_eq!(Life::keep_out(&Reef::default(), &[whale], free, 0.35), free);
}

#[test]
fn the_whole_reef_lives_within_its_bounds_and_is_gone_from_afar() {
    let mut scene = Scene::reef();
    let mut life = Life::new(1);
    let mut told = Told::default();
    scene.with(|s| (0..90).for_each(|_| life.advance(s, DT, &mut told)));
    let fish: usize = life.schools.iter().map(|k| k.fish.len()).sum();
    assert!((60..=80).contains(&fish) && (30..=35).contains(&life.reef.len()), "{fish} and {}", life.reef.len());
    // Whatever is on the list can be found.
    for kind in list() {
        let at = life.nearest(kind, lift(REEF, -6.0)).unwrap_or_else(|| panic!("no {kind:?}"));
        // And seen from somewhere in free water.
        let eye = scene.reef.view(at, REEF, 2.5, &bed).unwrap_or_else(|| panic!("{kind:?} is hidden at {at}"));
        assert!(!inside(&scene.reef.rocks, eye, 0.5) && (2.0..8.0).contains(&eye.distance(at)), "{kind:?} at {at} from {eye}");
    }
    let mut batch = Batch::default();
    scene.with(|s| life.draw(&Shapes::default(), s, &mut batch));
    assert!(batch.positions.len() > 1000 && batch.positions.len() <= MOST);
    assert!(batch.indices.iter().all(|i| (*i as usize) < batch.positions.len()));

    scene.eye = Vec3::new(0.0, 2.0, 0.0);
    scene.with(|s| (0..5).for_each(|_| life.advance(s, DT, &mut told)));
    assert!(life.reef.is_empty() && life.schools.is_empty() && life.roam.schools.is_empty());
}

// ---- open water ---------------------------------------------------------------------------------------------------------

#[test]
fn whoever_bites_there_swims_there() {
    let mut roam = Roam::new(Luck(11));
    for _ in 0..200 {
        let k = roam.pick(Waters::Lake, 12.0, false).unwrap();
        assert!(matches!(k, Perch | Roach), "{k:?}");
        let k = roam.pick(Waters::Harbour, 12.0, false).unwrap();
        assert!(!matches!(k, Tuna | Perch | Roach), "{k:?}");
    }
    // With herring about, the next ones are others.
    roam.schools.push(School::new(Herring, 3, Vec3::ZERO, Vec2::ZERO, 9.0, Luck(1)));
    let herring = (0..200).filter(|_| roam.pick(Waters::Harbour, 12.0, false) == Some(Herring)).count();
    assert!((5..60).contains(&herring), "{herring}");
    let night = (0..200).filter(|_| roam.pick(Waters::Harbour, 23.0, true) == Some(Eel)).count();
    let noon = (0..200).filter(|_| roam.pick(Waters::Harbour, 12.0, true) == Some(Eel)).count();
    assert!(night > noon * 2, "{night} eels at night, {noon} at noon");
    assert!(within(23.5, (21.0, 5.0)) && within(1.0, (21.0, 5.0)) && !within(12.0, (21.0, 5.0)));
}

#[test]
fn there_are_fish_under_the_pontoon_but_never_too_many() {
    let scene = Scene::at(Vec3::new(655.0, 0.3, 55.0));
    let mut roam = Roam::new(Luck(12));
    let mut told = Told::default();
    scene.with(|s| {
        for _ in 0..900 {
            roam.step(s, &[], DT, &mut told);
            assert!(roam.schools.len() <= 3 && roam.singles.len() <= 4 && roam.boils.len() <= 2);
        }
    });
    assert!(roam.schools.len() >= 2 && roam.singles.len() >= 2, "{} and {}", roam.schools.len(), roam.singles.len());
}

#[test]
fn flying_fish_leave_before_a_fast_bow_and_birds_find_the_boil() {
    let mut scene = Scene::at(Vec3::new(900.0, 1.0, 0.0));
    let velocity = Vec2::X * 14.0;
    scene.hulls = vec![Hull { at: Vec3::new(900.0, SEA, 0.0), yaw: 1.57, velocity, half: Vec3::new(1.2, 1.0, 3.2), player: true }];
    let mut roam = Roam::new(Luck(13));
    let mut told = Told::default();
    let mut most = 0;
    scene.with(|s| {
        for _ in 0..130 {
            roam.step(s, &[], DT, &mut told);
            most = most.max(roam.flyers.len());
        }
    });
    assert!((4..=9).contains(&most), "{most}");
    scene.hulls.clear();
    scene.feeding = vec![Vec3::new(920.0, SEA, 15.0)];
    scene.with(|s| (0..150).for_each(|_| roam.step(s, &[], DT, &mut told)));
    assert!(roam.flyers.is_empty());
    assert!(roam.boils.iter().any(|b| b.at.distance(Vec2::new(920.0, 15.0)) < 0.1));
    assert!(told.0.iter().any(|n| matches!(n, News::Sound { name: "boil", .. })));
}

#[test]
fn the_whales_blow_dive_and_leap_where_there_is_water() {
    let scene = Scene::at(lift(WHALES, 3.0));
    let mut pod = Pod::new(Luck(14));
    let mut told = Told::default();
    let (mut highest, mut lowest) = (f32::MIN, f32::MAX);
    scene.with(|s| {
        for _ in 0..(700.0 / DT) as usize {
            pod.step(s, DT, &mut told);
            for b in &pod.beasts {
                highest = highest.max(b.at.y);
                lowest = lowest.min(b.at.y - bed(flat(b.at)));
            }
        }
    });
    let blows = told.0.iter().filter(|n| matches!(n, News::Mist { .. })).count();
    assert!(blows > 60, "{blows}");
    // One can tell where they will be.
    let there = pod.middle() + pod.drift() * 8.0;
    scene.with(|s| (0..240).for_each(|_| pod.step(s, DT, &mut told)));
    assert!(pod.middle().distance(there) < 3.0, "{} but {there}", pod.middle());
    assert!(highest > 0.0, "nobody leaps: {highest}");
    assert!(lowest > 1.0, "{lowest} over the bed");
    // Their way keeps clear of the islands and of the shore.
    for i in 0..60 {
        let p = track(i as f32 * 0.105).0;
        for (at, radii) in [((1090.0, -640.0), (46.0, 40.0)), ((1060.0, 760.0), (80.0, 62.0)), ((830.0, -800.0), (44.0, 34.0))] {
            assert!(((p - Vec2::from(at)) / Vec2::from(radii)).length() > 2.0);
        }
        assert!(p.x > 1000.0);
    }
}

// ---- things to do -------------------------------------------------------------------------------------------------------

fn paid(told: &Told) -> i64 {
    told.0.iter().map(|n| if let News::Pay { amount, .. } = n { *amount } else { 0 }).sum()
}

#[test]
fn the_survey_pays_for_each_kind_once_and_for_the_report() {
    let scene = Scene::at(FALK);
    let mut tasks = Tasks::default();
    let talk = |tasks: &mut Tasks| {
        let mut told = Told::default();
        scene.with(|s| tasks.act(Deed::Talk, s, 0, &mut told));
        paid(&told)
    };
    assert_eq!(list().count(), 16);
    assert_eq!((talk(&mut tasks), tasks.done.asked), (0, true));
    tasks.done.seen = Crab.bit() | Ray.bit();
    assert_eq!((talk(&mut tasks), talk(&mut tasks)), (40, 0));
    tasks.done.seen |= list().take(10).fold(0, |a, k| a | k.bit());
    let count = i64::from(tasks.done.count());
    assert_eq!(talk(&mut tasks), (count - 2) * 20 + 250);
    tasks.done.seen = list().fold(0, |a, k| a | k.bit());
    assert_eq!((talk(&mut tasks), talk(&mut tasks)), ((16 - count) * 20 + 400, 0));
    // All at once is worth as much.
    let mut other = Tasks::new(Done { asked: true, seen: tasks.done.seen, ..Done::default() });
    assert_eq!(talk(&mut other), 16 * 20 + 650);
}

#[test]
fn the_camera_takes_what_is_before_it() {
    let mut scene = Scene::reef();
    let mut life = Life::new(1);
    let mut told = Told::default();
    scene.with(|s| life.advance(s, DT, &mut told));
    let turtle = life.nearest(Turtle, Vec3::ZERO).unwrap();
    let from = turtle + Vec3::new(0.0, 0.3, -3.0);
    scene = Scene { reef: scene.reef, forward: Vec3::Z, ..Scene::at(from) }.diver(from);
    let mut tasks = Tasks::default();
    scene.with(|s| assert!(tasks.offer(s, &life, None, None).is_none(), "without a camera"));
    // Everything else is done already.
    tasks.done = Done { asked: true, seen: !Turtle.bit(), ..Done::default() };
    scene.with(|s| {
        let (_, text, deed) = tasks.offer(s, &life, None, None).unwrap();
        assert_eq!(text, "E  PHOTOGRAPH THE SEA TURTLE");
        tasks.act(deed, s, 0, &mut told);
        assert!(tasks.done.seen & Turtle.bit() != 0);
        assert!(tasks.offer(s, &life, None, None).is_none());
    });
    tasks = Tasks::new(Done { asked: true, seen: !Turtle.bit(), ..Done::default() });
    scene.wall = Some(Obb::new(from + Vec3::Z * 1.2, Vec3::new(6.0, 6.0, 0.4), 0.0, 0.0, Solid::Solid));
    scene.with(|s| assert!(tasks.offer(s, &life, None, None).is_none(), "through a rock"));
    scene.wall = None;
    scene.with(|s| assert!(tasks.offer(s, &life, None, None).is_some(), "the rock is gone"));
    scene.forward = Vec3::NEG_Z;
    scene.with(|s| assert!(tasks.offer(s, &life, None, None).is_none(), "behind the back"));
}

#[test]
fn a_turtle_and_a_whale_are_cut_free_once_a_day() {
    for (day, kind, pay, seconds) in [(3, Turtle, 60, 3.5), (4, Whale, 200, 8.0)] {
        let mut scene = Scene { day, ..Scene::reef() };
        let mut life = Life::new(1);
        let mut tasks = Tasks::default();
        let mut told = Told::default();
        scene.hero = Some(Hero { at: scene.eye, swims: true, on_foot: true, busy: false });
        for _ in 0..3 {
            scene.with(|s| {
                tasks.step(s, &mut life, DT, &mut told);
                life.advance(s, DT, &mut told);
            });
        }
        let calls = told.0.iter().filter(|n| matches!(n, News::Speak { .. })).count();
        assert_eq!(calls, 1, "the radio tells it once");
        let (who, at) = life.in_need().unwrap();
        assert_eq!(who, kind);
        scene = Scene { reef: scene.reef, day, ..Scene::at(at + Vec3::Y * 0.8) }.diver(at + Vec3::Y * 0.8);
        scene.with(|s| {
            let deed = tasks.offer(s, &life, None, None).unwrap().2;
            assert_eq!(deed, Deed::Cut(kind));
            // Whoever lets go loses some of it.
            assert!(!tasks.hold(Some(kind), s, &mut life, 1.0, &mut told));
            tasks.hold(None, s, &mut life, 1.0, &mut told);
            assert!((tasks.cut - 0.6).abs() < 1e-4);
            let steps = (0..400).take_while(|_| !tasks.hold(Some(kind), s, &mut life, DT, &mut told)).count();
            assert!((steps as f32 * DT - (seconds - 0.6)).abs() < 0.2, "{steps} steps");
            tasks.step(s, &mut life, DT, &mut told);
        });
        assert_eq!(paid(&told), pay);
        assert!(life.in_need().is_none() && tasks.done.net(day).is_none() && tasks.done.freed == 1);
    }
    assert_eq!(Done::default().net(5), None);
}

#[test]
fn the_whale_boat_goes_out_waits_and_comes_home() {
    let scene = Scene::at(lift(BERTH, 1.0));
    let life = Life::new(1);
    let mut tasks = Tasks::default();
    let mut told = Told::default();
    scene.with(|s| tasks.act(Deed::Book, s, FARE - 1, &mut told));
    assert_eq!((tasks.trip.leg, paid(&told)), (Leg::Ashore, 0));
    scene.with(|s| tasks.act(Deed::Book, s, FARE, &mut told));
    assert_eq!(paid(&told), -FARE);

    let mut boat = Aboard { boat: BERTH, speed: 0.0, skipper: true, player: true, robbed: false, fit: true };
    let (dt, mut nearest, mut seconds) = (0.1, f32::MAX, 0.0);
    while let Some(steer) = tasks.sail(&boat, &life, dt, &mut told) {
        let to = steer.to - boat.boat;
        let step = if to.length() < steer.stop { Vec2::ZERO } else { to.clamp_length_max(steer.pace * 13.0 * dt) };
        boat.boat += step;
        boat.speed = step.length() / dt;
        nearest = nearest.min(boat.boat.distance(life.pod.middle()));
        assert!(boat.boat.distance(REEF) > 50.0, "over the reef's divers at {}", boat.boat);
        seconds += dt;
        assert!(seconds < 500.0, "still {:?} at {}", tasks.trip.leg, boat.boat);
    }
    assert!((15.0..78.0).contains(&nearest), "{nearest} m from the whales");
    assert!(seconds > 120.0 && tasks.done.trips == 1 && boat.boat.distance(BERTH) < 6.0);

    // Who pays and does not come gets the money back.
    let mut told = Told::default();
    scene.with(|s| tasks.act(Deed::Book, s, FARE, &mut told));
    boat.player = false;
    let steps = (0..2000).take_while(|_| tasks.sail(&boat, &life, dt, &mut told).is_some()).count();
    assert!((700..800).contains(&steps) && paid(&told) == 0, "{steps} steps, {}", paid(&told));

    // So does who loses the skipper on the pontoon. Out there nobody steers without one, and nobody leaves a swimmer at once.
    tasks.trip.leg = Leg::Boarding(75.0);
    assert!(tasks.sail(&Aboard { fit: false, ..boat }, &life, dt, &mut told).is_none() && paid(&told) == FARE);
    // Booked anew, for the skipper counts how long somebody has been gone.
    scene.with(|s| tasks.act(Deed::Book, s, FARE, &mut told));
    tasks.trip.leg = Leg::Watch(0.0);
    let waits = tasks.sail(&boat, &life, dt, &mut told).unwrap();
    assert!(waits.pace == 0.0 && tasks.trip.leg == Leg::Watch(0.0));
    assert!(tasks.sail(&Aboard { skipper: false, ..boat }, &life, dt, &mut told).is_none() && tasks.trip.leg == Leg::Ashore);
    // Nor is there a trip without a boat.
    let near = Hero { at: lift(BERTH, -1.45), swims: false, on_foot: true, busy: false };
    let scene = Scene { hero: Some(near), ..scene };
    for (ready, deed) in [(true, Deed::Book), (false, Deed::Chat)] {
        tasks.ready = ready;
        scene.with(|s| assert_eq!(tasks.offer(s, &life, None, Some(near.at)).unwrap().2, deed));
    }
}
