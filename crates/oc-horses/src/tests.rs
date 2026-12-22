//! The rules without the game: open ground, a rail, a wall, and the grounds of the stable.

use crate::{
    batch::{Batch, Eye, Looks, Shapes, built},
    breed::{Build, Coat, RESIDENTS},
    course::{COURSE_ENTRY, Course, Event, FIELD, PRIZES, PURSE, RACE_ENTRY, Race, Stage, Told, Trail, paid, stops},
    flat, lift,
    mind::{Guide, Mind, Sees, Task, hiding, room},
    places::*,
    pose::Head,
    ride::{Doing, Gait, Horse, News, REARS, Reins, STEP, drive_for},
    stable::{Book, Deed, Own, Page, Rent, price, rows},
    turn,
};
use glam::{Vec2, Vec3};
use oc_city::collide::{Kind, Obb, World};

fn steps(seconds: f32) -> usize {
    (seconds / STEP).round() as usize
}
fn at_gait(gait: Gait) -> Reins {
    Reins { drive: drive_for(gait), ..Reins::default() }
}
/// Rides for a while and tells what happened, without the hooves.
fn ride(h: &mut Horse, reins: Reins, world: &World, seconds: f32) -> Vec<News> {
    let mut news = Vec::new();
    (0..steps(seconds)).for_each(|_| h.step(&reins, world, true, &mut news));
    news.retain(|n| *n != News::Beat);
    news
}
fn grounds() -> World {
    let mut world = World::default();
    world.add(solids());
    world
}
fn new(build: Build) -> Horse {
    Horse::new(build, Vec3::ZERO, 0.0)
}

#[test]
fn the_gait_follows_the_reins_and_the_speed_the_gait() {
    let world = World::default();
    for build in Build::ALL {
        for (i, gait) in [Gait::Walk, Gait::Trot, Gait::Canter, Gait::Gallop].into_iter().enumerate() {
            let mut h = new(build);
            assert!(ride(&mut h, at_gait(gait), &world, 14.0).is_empty(), "{build:?} {gait:?}");
            assert_eq!(h.gait, gait, "{build:?} at {}", h.speed);
            assert!((h.speed - h.kind().pace[i + 1]).abs() < 0.05, "{build:?} {gait:?} {}", h.speed);
            ride(&mut h, Reins::default(), &world, 8.0);
            assert_eq!((h.gait, h.speed), (Gait::Stand, 0.0));
        }
    }
    let gallop = |b: Build| b.kind().pace[4];
    assert!(gallop(Build::Riding) > gallop(Build::Heavy) && gallop(Build::Heavy) > gallop(Build::Pony));
}

#[test]
fn a_fast_horse_turns_wide_and_leans_into_it() {
    let world = World::default();
    let spin = |gait: Gait| {
        let mut h = new(Build::Riding);
        ride(&mut h, at_gait(gait), &world, 9.0);
        ride(&mut h, Reins { steer: 1.0, ..at_gait(gait) }, &world, 1.5);
        (h.spin, h.lean, h.yaw)
    };
    let (walk, gallop) = (spin(Gait::Walk), spin(Gait::Gallop));
    assert!(walk.0 > 2.0 * gallop.0 && gallop.0 > 0.4, "{walk:?} {gallop:?}");
    // To the left, both the turn and the lean.
    assert!(gallop.1 > 0.3 && gallop.2 > 0.3 && walk.1 < 0.25, "{walk:?} {gallop:?}");
}

#[test]
fn a_gallop_ends_when_the_breath_does_and_comes_back() {
    let world = World::default();
    let mut h = Horse::new(Build::Riding, Vec3::new(0.0, 0.0, -300.0), 0.0);
    let gallop = at_gait(Gait::Gallop);
    assert_eq!(ride(&mut h, gallop, &world, 34.0), [News::Spent]);
    ride(&mut h, gallop, &world, 6.0);
    assert!(h.spent && h.gait == Gait::Trot, "{:?} {}", h.gait, h.speed);
    ride(&mut h, at_gait(Gait::Walk), &world, 12.0);
    assert!(!h.spent && h.breath > 0.5);
    // A canter it can hold for good.
    assert!(ride(&mut h, at_gait(Gait::Canter), &world, 40.0).is_empty());
}

#[test]
fn it_jumps_a_fence_when_asked_and_stops_before_it_when_not() {
    let fence = Fence { at: Vec2::new(0.0, 30.0), yaw: 0.0, high: 0.95 };
    let world = World::from_boxes(vec![fence.rail()]);
    let canter = at_gait(Gait::Canter);
    for build in Build::ALL {
        // Early, and late: the horse takes off where it should.
        for press in [24.6, 26.0] {
            let (mut h, mut news, mut pressed) = (new(build), Vec::new(), false);
            for _ in 0..steps(9.0) {
                let jump = !pressed && h.at.z > press;
                pressed |= jump;
                h.step(&Reins { jump, ..canter }, &world, true, &mut news);
            }
            assert!(news.contains(&News::Leaps) && h.at.z > 33.0, "{build:?} from {press}: {}", h.at);
            let bad = news.iter().find(|n| matches!(n, News::Bumps { .. } | News::Throws(_) | News::Balks(_)));
            assert!(bad.is_none(), "{build:?} from {press}: {bad:?}");
        }
        let mut h = new(build);
        let news = ride(&mut h, canter, &world, 9.0);
        assert!(h.at.z < 29.2 && !news.iter().any(|n| matches!(n, News::Leaps | News::Throws(_))), "{build:?} {} {news:?}", h.at);
        assert!(news.iter().any(|n| matches!(n, News::Balks(_))));
    }
}

#[test]
fn a_wall_throws_who_gallops_into_it_and_nobody_who_trots() {
    let world = World::from_boxes(vec![Obb::new(Vec3::new(0.0, 1.5, 60.0), Vec3::new(9.0, 3.0, 0.5), 0.0, 0.0, Kind::Solid)]);
    let thrown = |gait: Gait| {
        let mut h = new(Build::Riding);
        let news = ride(&mut h, at_gait(gait), &world, 20.0);
        assert!(h.at.z < 60.0 && h.speed.abs() < 1.0, "{} {}", h.at, h.speed);
        news.iter().any(|n| matches!(n, News::Throws(way) if way.z > 3.0 && way.y > 1.0))
    };
    assert!(thrown(Gait::Gallop) && !thrown(Gait::Trot));
}

#[test]
fn fright_makes_it_rear_bolt_or_throw_and_a_heavy_one_shrug() {
    let world = World::default();
    let scared = |build: Build, much: f32, reins: Reins, seconds: f32| {
        let mut h = new(build);
        h.scare(much, Vec2::new(0.0, -5.0));
        let news = ride(&mut h, reins, &world, seconds);
        (h, news)
    };
    let (_, some) = scared(Build::Riding, 0.6, Reins::default(), 1.0);
    assert_eq!(some, [News::Rears, News::Bolts]);
    let (_, much) = scared(Build::Riding, 1.1, Reins::default(), 1.0);
    assert!(matches!(much[..], [News::Rears, News::Throws(_)]), "{much:?}");
    let (h, none) = scared(Build::Heavy, 1.1, Reins::default(), 1.0);
    assert!(none.is_empty() && !h.wild());

    // Held in, it is over sooner: 1.5 s on two legs, and then 2.2 s or less than half of that.
    let held = Reins { drive: -0.3, ..Reins::default() };
    assert!(scared(Build::Riding, 0.6, Reins::default(), 2.8).0.wild() && !scared(Build::Riding, 0.6, held, 2.8).0.wild());

    // Without a rider it runs from what it heard.
    let (mut h, mut news) = (new(Build::Riding), Vec::new());
    h.scare(0.6, Vec2::new(0.0, -5.0));
    (0..steps(3.5)).for_each(|_| h.step(&Reins::default(), &world, false, &mut news));
    assert!(h.at.z > 8.0 && !news.iter().any(|n| matches!(n, News::Throws(_) | News::Rears)), "{}", h.at);
}

#[test]
fn a_horse_that_is_knocked_over_gets_up_again() {
    let (world, mut h) = (World::default(), new(Build::Pony));
    h.fell(6.0, Vec2::X * 4.0);
    ride(&mut h, at_gait(Gait::Gallop), &world, 3.0);
    assert!(h.lies > 0.9 && matches!(h.doing, Doing::Down(_)));
    ride(&mut h, Reins::default(), &world, 6.0);
    assert_eq!((h.lies, h.doing, h.at.y), (0.0, Doing::Goes, 0.0));
}

#[test]
fn it_does_not_go_over_an_edge() {
    let world = World::from_boxes(vec![Obb::new(Vec3::Y * 1.5, Vec3::new(20.0, 3.0, 20.0), 0.0, 0.0, Kind::Floor)]);
    let mut h = Horse::new(Build::Riding, Vec3::Y * 3.0, 0.0);
    let news = ride(&mut h, at_gait(Gait::Gallop), &world, 8.0);
    assert!(h.at.y > 2.9 && h.at.z < 10.0, "{}", h.at);
    assert!(news.iter().any(|n| matches!(n, News::Balks(_))));
}

#[test]
fn every_horse_finds_its_way_out_of_its_box_and_home() {
    let world = grounds();
    let sees = Sees { hour: 12.0, me: None, aside: Vec2::ZERO, back: Vec2::ZERO, dt: STEP };
    for (i, r) in RESIDENTS.iter().enumerate() {
        let (at, yaw) = stall(i);
        let (mut h, mut mind, mut news) = (Horse::new(r.build, at, yaw), Mind::new(i as u64, Task::Waits), Vec::new());
        let way = way_out(i, i % 2 == 0);
        let mut home = way.to_vec();
        home.reverse();
        for (to, yaw, home) in [(way[1..].to_vec(), 0.0, false), (home, yaw, true)] {
            let end = to[to.len() - 1];
            mind.send(to, yaw, home);
            for _ in 0..steps(45.0) {
                if !matches!(mind.task, Task::Leads(..)) {
                    break;
                }
                let reins = mind.think(&h, &world, &sees);
                h.step(&reins, &world, false, &mut news);
            }
            assert!(flat(h.at).distance(end) < 0.7, "{} is at {}, not at {end}", r.name, h.at);
            assert!(turn(h.yaw, yaw).abs() < 0.2, "{} looks along {}", r.name, h.yaw);
        }
        assert!(matches!(mind.task, Task::Home(..)));
        assert!(news.iter().all(|n| *n == News::Beat), "{} runs into something", r.name);
    }
}

#[test]
fn whoever_waits_somewhere_has_room_there() {
    let world = grounds();
    let free = |at: Vec3, radius: f32| {
        world.slide(flat(at), radius, at.y + 0.6, at.y + 1.7).1.is_none() && world.ground(flat(at), at.y + 0.3, 0.0) > at.y - 0.3
    };
    for (at, _) in RAIL.into_iter().chain((0..HORSES).map(stall)).chain((0..HORSES).map(pasture)).chain((0..FIELD).map(|i| {
        let (p, yaw) = crate::course::grid(i);
        (lift(p, 0.0), yaw)
    })) {
        assert!(free(at, 0.5), "{at}");
    }
    for at in [KEEPER.0, GATE, TRAILHEAD, LOOKOUT] {
        assert!(free(at, 0.4), "{at}");
    }
}

#[test]
fn a_track_is_measured_the_way_it_is_laid() {
    for i in 0..40 {
        let (along, out) = (LAP * i as f32 / 40.0 + 0.3, (i % 9) as f32 - 4.0);
        let (p, _) = on_track(along, out);
        let (a, o) = track_at(p);
        assert!((a - along).abs() < 0.02 && (o - out).abs() < 0.02, "{along} {out} is {a} {o}");
    }
}

#[test]
fn a_race_is_run_to_its_end_and_a_good_rider_can_win_it() {
    let world = grounds();
    let mut race = Race::new();
    let builds = [Build::Riding, RESIDENTS[7].build, RESIDENTS[8].build, RESIDENTS[9].build];
    let mut field = [0, 1, 2, 3].map(|i| {
        let (p, yaw) = on_track(LAP - 36.0 - 8.0 * i as f32, -3.9 + 2.6 * i as f32);
        Horse::new(builds[i], lift(p, 0.0), yaw)
    });
    let (mut told, mut news) = (Vec::new(), Vec::new());
    for _ in 0..steps(200.0) {
        for i in 0..FIELD {
            let own = field[i];
            let others = field.iter().map(|h| h.at).filter(|p| p.distance_squared(own.at) > 0.01).collect::<Vec<_>>();
            let mut reins = race.reins(i, &own, room(&own, others.into_iter()));
            if i == 0 && own.breath < 0.15 {
                reins.drive = reins.drive.min(0.75);
            }
            field[i].step(&reins, &world, true, &mut news);
        }
        let ready = (1..FIELD).all(|i| flat(field[i].at).distance(crate::course::grid(i).0) < 0.9 && field[i].speed.abs() < 0.3);
        race.step(field.map(|h| flat(h.at)), ready, STEP, &mut told);
        if matches!(told.last(), Some(Told::Raced(..) | Told::Stopped(_))) {
            break;
        }
    }
    let Some(Told::Raced(place, time)) = told.last() else { panic!("{:?}", told.last()) };
    assert!(*place <= 2 && (75.0..100.0).contains(time), "{place} after {time} s");
    // The others are close behind: it is a race.
    assert!(race.field[1..].iter().all(|r| r.gone > 0.8 * 2.0 * LAP), "{:?}", race.field);
    assert!(!news.iter().any(|n| matches!(n, News::Throws(_) | News::Bumps { .. })));
}

#[test]
fn the_course_counts_its_fences_in_order() {
    let over = |c: &mut Course, i: usize, told: &mut Vec<Told>| {
        let way = crate::ahead(FENCES[i].yaw) * 3.0;
        c.step(FENCES[i].at - way, 1.0, told);
        c.step(FENCES[i].at + way, 1.0, told);
    };
    let begin = || {
        let (mut c, mut told) = (Course::default(), Vec::new());
        c.step(COURSE_START + Vec2::X * 3.0, 1.0, &mut told);
        c.step(COURSE_START - Vec2::X * 3.0, 1.0, &mut told);
        assert!(c.started && told == [Told::Bell]);
        (c, told)
    };
    let (mut c, mut told) = begin();
    (0..FENCES.len()).for_each(|i| over(&mut c, i, &mut told));
    assert_eq!(told.last(), Some(&Told::Jumped(16.0, 0)));

    let (mut c, mut told) = begin();
    over(&mut c, 2, &mut told);
    assert_eq!((c.next, told.last()), (0, Some(&Told::Line("THAT WAS 3. YOU WANT 1.".into()))));
    c.rail_fell();
    (0..FENCES.len()).for_each(|i| over(&mut c, i, &mut told));
    assert_eq!(told.last(), Some(&Told::Jumped(22.0, 1)));
}

#[test]
fn the_trail_goes_round_and_up_the_hill() {
    let world = grounds();
    let (mut trail, stops, mut told, mut news) = (Trail::default(), stops(), Vec::new(), Vec::new());
    let mut h = Horse::new(Build::Heavy, lift(TRAIL[0], 0.0), 1.0);
    // As the path is drawn: round to the turning, up to the bench, down again and home.
    let down = CLIMB.iter().rev().skip(1);
    let way = TRAIL[1..=CLIMB_AT].iter().chain(&CLIMB).chain(down).chain(&TRAIL[CLIMB_AT + 1..]).copied();
    let mut guide = Guide::new(way.chain([flat(TRAILHEAD)]).collect(), Gait::Walk, false);
    for _ in 0..steps(900.0) {
        let reins = guide.reins(&h, &world, 12.0, STEP);
        h.step(&reins, &world, true, &mut news);
        trail.step(h.at, &stops, STEP, &mut told);
        if told.last() == Some(&Told::Trailed) {
            break;
        }
    }
    assert_eq!(told, [Told::Lookout, Told::Trailed], "at {}, stop {}", h.at, trail.next);
    assert!(!news.iter().any(|n| matches!(n, News::Throws(_))));
}

#[test]
fn every_build_gets_up_to_the_view_and_down_again() {
    let world = grounds();
    let rides = |build: Build, way: Vec<Vec2>, gait: Gait| {
        let (mut h, mut guide) = (Horse::new(build, lift(TRAIL[CLIMB_AT], 0.0), 0.0), Guide::new(way, gait, false));
        let (mut top, mut news) = (0.0f32, Vec::new());
        for _ in 0..steps(120.0) {
            if guide.done() {
                break;
            }
            let reins = guide.reins(&h, &world, 12.0, STEP);
            h.step(&reins, &world, true, &mut news);
            top = top.max(h.at.y);
        }
        assert!(guide.done() && top > 8.7, "{build:?} at a {gait:?} gets up to {top} m and is at {}", h.at);
        let bad = news.iter().find(|n| matches!(n, News::Throws(_) | News::Balks(_) | News::Bumps { .. }));
        assert!(bad.is_none(), "{build:?} at a {gait:?}: {bad:?}");
    };
    for build in Build::ALL {
        rides(build, CLIMB.iter().chain(CLIMB.iter().rev().skip(1)).copied().collect(), Gait::Trot);
        // A ramp is no drop, however fast one comes.
        rides(build, CLIMB.to_vec(), Gait::Gallop);
    }
}

#[test]
fn no_horse_sinks_into_the_hill() {
    let world = grounds();
    for (build, seed) in Build::ALL.into_iter().flat_map(|b| (0..10).map(move |s| (b, s))) {
        // Somebody rides this way and that over the banks.
        let mut luck = crate::Luck(seed);
        let p = Vec2::new(luck.between(-985.0, -890.0), luck.between(690.0, 734.0));
        let mut h = Horse::new(build, lift(p, world.ground(p, 20.0, 0.0)), luck.between(-3.0, 3.0));
        let (mut reins, mut news) = (Reins::default(), Vec::new());
        for i in 0..steps(25.0) {
            if i % 40 == 0 {
                (reins.steer, reins.drive) = (luck.between(-1.0, 1.0), luck.between(0.2, 1.0));
            }
            h.step(&reins, &world, true, &mut news);
            let p = flat(h.at);
            if p.cmpgt(Vec2::new(-990.0, 686.0)).all() && p.cmplt(Vec2::new(-888.0, 738.0)).all() {
                let deep = world.ground(p, 20.0, 0.0) - h.at.y;
                assert!(deep < 0.6, "{build:?} {seed}: {deep} m under the grass at {}", h.at);
            }
        }
    }
}

#[test]
fn whoever_comes_again_the_same_day_earns_nothing() {
    assert_eq!(PURSE.map(|p| paid(p, true, RACE_ENTRY)), [50, 30, 15]);
    assert_eq!(PRIZES.map(|p| paid(p.1, true, COURSE_ENTRY)), [20, 20, 10]);
    assert_eq!(PURSE.map(|p| paid(p, false, RACE_ENTRY)), PURSE);
}

#[test]
fn only_what_has_not_begun_is_paid_back() {
    let mut race = Race::new();
    assert_eq!(Event::Race(race.clone()).owes(), Some((RACE_ENTRY, "RACE")));
    race.stage = Stage::Counts(1.0);
    assert!(Event::Race(race.clone()).owes().is_some());
    race.stage = Stage::Runs(0.0);
    assert!(Event::Race(race).owes().is_none());
    let (mut begun, mut told) = (Course::default(), Vec::new());
    begun.step(COURSE_START + Vec2::X, 0.1, &mut told);
    begun.step(COURSE_START - Vec2::X, 0.1, &mut told);
    assert_eq!(Event::Course(Course::default()).owes(), Some((COURSE_ENTRY, "JUMPING COURSE")));
    assert!([Event::Course(begun), Event::Trail(Trail::default()), Event::None].iter().all(|e| e.owes().is_none()));
}

#[test]
fn no_horse_is_called_onto_a_roof_or_through_a_ceiling() {
    let slab = |y: f32, wide: f32| World::from_boxes(vec![Obb::new(Vec3::Y * y, Vec3::new(wide, 0.2, wide), 0.0, 0.0, Kind::Solid)]);
    let comes = |world: &World, me: Vec3| (0..12).filter(|seed| hiding(world, me, Vec2::Y, *seed).is_some()).count();
    // On a roof, deep in a house, and in a wide hall however high it is.
    assert_eq!(comes(&slab(2.9, 200.0), Vec3::Y * 3.0), 0);
    assert_eq!(comes(&slab(3.1, 20.0), Vec3::ZERO), 0);
    assert_eq!(comes(&slab(20.0, 200.0), Vec3::ZERO), 0);
    // Just inside the door it is well enough.
    assert_eq!(comes(&slab(3.1, 20.0), Vec3::Z * 9.0), 12);
}

#[test]
fn the_keepers_list_knows_whose_a_horse_is() {
    let nobody = [false; HORSES];
    let deeds =
        |book: &Book, page: Page, cash: i64| rows(book, page, cash, &nobody).into_iter().map(|r| (r.deed, r.greyed)).collect::<Vec<_>>();
    let mut book = Book::default();
    // Seven are for sale, the riders' own are not; a poor man may look.
    let shop = deeds(&book, Page::Buy, 2000);
    assert_eq!(shop.len(), 8);
    assert_eq!((shop[0], shop[2]), ((Deed::Buy(0, 3400), true), (Deed::Buy(2, 1800), false)));

    book.own = Some(Own { slot: 0, name: Some(2), out: Some((Vec3::new(5.0, 0.0, 6.0), 1.0)) });
    book.rent = Some(Rent { slot: 2, until: 30.0 });
    assert_eq!((price(&book, 2), price(&book, 1)), (100, 1200));
    assert_eq!((book.name(0), book.name(2)), ("TAX REFUND", "CRUMB"));
    assert!(book.may(0) && book.may(2) && !book.may(1));
    let main = deeds(&book, Page::Main, 0);
    assert!([Deed::Bring(0), Deed::Bring(2), Deed::GiveBack].iter().all(|d| main.contains(&(*d, false))));
    assert!(deeds(&book, Page::Rent, 100).iter().all(|d| !matches!(d.0, Deed::Rent(0 | 2 | 7..))));

    // A save without a rent is well, and nonsense in one does no harm.
    let text = serde_json::to_string(&book).unwrap();
    let back: Book = serde_json::from_str(&text).unwrap();
    assert_eq!(back.sound(), book);
    let old: Book = serde_json::from_str(r#"{"won":2}"#).unwrap();
    assert_eq!(old.sound(), Book { won: 2, ..Book::default() });
    let rents = |slot: usize, until: f64| Book { rent: Some(Rent { slot, until }), ..book.clone() }.sound().rent.is_some();
    assert!(rents(2, 30.0) && !rents(0, 30.0) && !rents(7, 30.0) && !rents(99, 30.0) && !rents(2, f64::NAN));
    let odd = |slot: usize, name: usize| {
        Book { own: Some(Own { slot, name: Some(name), out: Some((Vec3::NAN, 0.0)) }), ..Book::default() }.sound().own
    };
    assert_eq!((odd(8, 0), odd(99, 0), odd(1, 99)), (None, None, Some(Own { slot: 1, name: None, out: None })));
}

#[test]
fn a_called_horse_begins_behind_the_player() {
    let world = World::default();
    for seed in 0..20 {
        let (at, yaw) = hiding(&world, Vec3::ZERO, Vec2::Y, seed).unwrap();
        assert!(at.z < -30.0 && crate::ahead(yaw).dot(-flat(at)) > 0.0, "{at}");
        let (mut h, mut mind, mut news) = (Horse::new(Build::Riding, at, yaw), Mind::new(seed, Task::Comes), Vec::new());
        let sees = Sees { hour: 12.0, me: Some(Vec3::ZERO), aside: Vec2::X, back: Vec2::NEG_Y, dt: STEP };
        for _ in 0..steps(20.0) {
            let reins = mind.think(&h, &world, &sees);
            h.step(&reins, &world, false, &mut news);
        }
        // It stops beside them and does not run them over.
        assert!(mind.task == Task::Waits && (1.2..3.5).contains(&h.at.length()), "{}", h.at);
    }
}

#[test]
fn a_called_horse_stops_beside_the_player_and_not_before_the_camera() {
    // The player looks along z, and the camera over their right shoulder: x is to their left.
    let come = |world: &World, from: f32, far: f32| {
        let at = crate::ahead(from) * far;
        let (mut h, mut mind, mut news) =
            (Horse::new(Build::Riding, lift(at, 0.0), crate::yaw_of(-at)), Mind::new(3, Task::Comes), Vec::new());
        let sees = Sees { hour: 12.0, me: Some(Vec3::ZERO), aside: Vec2::X, back: Vec2::NEG_Y, dt: STEP };
        let mut least = f32::MAX;
        for _ in 0..steps(20.0) {
            let reins = mind.think(&h, world, &sees);
            h.step(&reins, world, false, &mut news);
            least = least.min(h.gap(Vec2::ZERO));
        }
        assert_eq!(mind.task, Task::Waits);
        (h, least)
    };
    // How near its body comes to the line from the player back to the camera, half a metre to the right of them.
    let off_line = |h: &Horse| (0..=20).map(|i| h.gap(Vec2::new(-0.5, -0.2 * i as f32))).fold(f32::MAX, f32::min);
    let open = World::default();
    for i in 0..24 {
        for far in [60.0, 9.0] {
            let (h, least) = come(&open, i as f32 * 15f32.to_radians(), far);
            assert!(h.at.x > 0.9 && h.gap(Vec2::ZERO) < 1.45 && off_line(&h) > 0.8, "{i} {far}: {} {}", h.at, h.yaw);
            // It goes round them.
            assert!(least > 0.3, "{i} {far}: {least}");
        }
    }
    // A wall on that side: it takes the other. Walls on both: it stops where it came from, but not before the camera.
    let wall = |x: f32| Obb::new(Vec3::new(x, 1.5, 0.0), Vec3::new(0.3, 3.0, 8.0), 0.0, 0.0, Kind::Solid);
    let (h, _) = come(&World::from_boxes(vec![wall(1.6)]), std::f32::consts::PI, 60.0);
    assert!(h.at.x < -0.9 && h.gap(Vec2::ZERO) < 1.45, "{}", h.at);
    let (h, _) = come(&World::from_boxes(vec![wall(1.6), wall(-1.6)]), std::f32::consts::PI, 60.0);
    assert!(h.at.x.abs() < 0.9 && (6.5..9.0).contains(&-h.at.z), "{}", h.at);
    let (h, _) = come(&World::from_boxes(vec![wall(1.6), wall(-1.6)]), 0.0, 60.0);
    assert!(h.at.x.abs() < 0.9 && (1.2..3.5).contains(&h.at.z), "{}", h.at);
}

#[test]
fn the_same_reins_give_the_same_ride() {
    let world = grounds();
    let once = || {
        let mut luck = crate::Luck(11);
        let (mut h, mut news) = (Horse::new(Build::Pony, lift(TRAIL[4], 0.0), 0.3), Vec::new());
        for i in 0..steps(40.0) {
            let jump = i % 130 == 0;
            h.step(&Reins { drive: luck.between(-0.2, 1.2), steer: luck.between(-1.0, 1.0), jump, rear: false }, &world, true, &mut news);
        }
        (h.at.to_array().map(f32::to_bits), h.yaw.to_bits(), news.len())
    };
    assert_eq!(once(), once());
}

#[test]
fn every_shape_is_whole_in_every_pose() {
    let mut shapes = Shapes::default();
    let eye = Eye { at: Vec3::new(6.0, 2.0, 0.0), forward: Vec3::NEG_X, time: 3.0 };
    let whole = |b: &Batch| {
        assert!(b.positions.iter().flatten().all(|v| v.is_finite()));
        assert!(b.indices.iter().all(|i| (*i as usize) < b.positions.len()));
        assert!(b.normals.len() == b.positions.len() && b.uvs.len() == b.positions.len() && b.colours.len() == b.positions.len());
    };
    for build in Build::ALL {
        for coat in Coat::ALL {
            let mut h = Horse::new(build, Vec3::ZERO, 0.4);
            for (doing, speed, lies) in
                [(Doing::Goes, 0.0, 0.0), (Doing::Goes, 12.0, 0.0), (Doing::Rears(REARS / 2.0), 0.0, 0.0), (Doing::Down(3.0), 0.0, 1.0)]
            {
                (h.doing, h.speed, h.lies) = (doing, speed, lies);
                let mut b = Batch::default();
                shapes.draw(&h, &Head { grazes: 0.7, ..Head::default() }, Looks { build, coat, cloth: 1 }, true, None, &eye, &mut b);
                whole(&b);
                assert!((900..2600).contains(&b.positions.len()), "{} points", b.positions.len());
                let (low, high) = b.positions.iter().fold((9.0f32, 0.0f32), |(l, h), p| (l.min(p[1]), h.max(p[1])));
                assert!(low > -0.35 && high < 3.8, "{build:?} {doing:?} from {low} to {high}");
            }
        }
    }
    // Far away it is simple, and behind the eye it is not there.
    let count = |at: Vec3, shapes: &mut Shapes| {
        let mut b = Batch::default();
        let looks = Looks { build: Build::Riding, coat: Coat::Bay, cloth: 1 };
        shapes.draw(&Horse::new(Build::Riding, at, 0.0), &Head::default(), looks, true, None, &eye, &mut b);
        b.positions.len()
    };
    assert!((1..600).contains(&count(Vec3::X * -100.0, &mut shapes)));
    assert_eq!((count(Vec3::X * 40.0, &mut shapes), count(Vec3::X * -400.0, &mut shapes)), (0, 0));

    let pieces = built();
    pieces.iter().for_each(|p| whole(&p.0));
    let all = pieces.iter().map(|p| p.0.positions.len()).sum::<usize>();
    assert!(pieces.len() < 20 && all < 90_000, "{} pieces with {all} points", pieces.len());
}
