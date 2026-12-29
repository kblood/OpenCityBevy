use crate::{
    book::*,
    clock,
    crickets::*,
    jumps::{self, Jump, Sample, Watch, thrown},
    ramps::{self, RAMPS, SLOPE},
    reach,
    trials::{self, COURSES, Kind, Medal, Run},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{self, Obb, World};
use std::{collections::HashSet, f32::consts::PI};

const ALL: u64 = (1 << COUNT) - 1;

// ---- crickets -----------------------------------------------------------------------------------------------------------

#[test]
fn every_cricket_has_a_door_of_its_own() {
    let mut names = HashSet::new();
    for (k, c) in CRICKETS.iter().enumerate() {
        assert!(names.insert(c.name) && c.line.starts_with(&format!("No. {}. ", k + 1)), "{}", c.name);
        // The subtitles have room for two lines of this.
        assert!(c.line.chars().count() <= 84, "{}: {}", c.name, c.line.chars().count());
        let near = CRICKETS[..k].iter().find(|o| o.at.distance(c.at) < 25.0);
        assert!(near.is_none(), "{} is beside {}", c.name, near.unwrap().name);
        let told = hint(ALL & !(1 << k), ODILE_AT.0).unwrap();
        assert!(told.contains("metres") && told.len() <= 84, "{told}");
    }
    assert!(STORY.iter().all(|l| l.len() <= 84));
    let ways = |f: fn(&By) -> bool| CRICKETS.iter().filter(|c| f(&c.by)).count();
    assert_eq!(ways(|b| matches!(b, By::Air(_))), 7);
    assert_eq!(ways(|b| matches!(b, By::Dive | By::Tank)), 9);
}

#[test]
fn the_map_shows_more_the_more_one_has() {
    let here = CRICKETS[0].at;
    let shown = |found: u64| (0..COUNT).filter(|k| on_map(found, *k, here)).count();
    assert_eq!(shown(0x1ff << 30), 0);
    let some = shown(0x3ff << 30);
    assert!((1..20).contains(&some), "{some}");
    assert_eq!(shown((1 << 25) - 1), COUNT - 25);
    assert_eq!(REWARDS.map(|r| r.at), [10, 25, 40, 55]);
    assert!(reward(9).is_none() && reward(25).is_some_and(|r| r.pays == 4_500));

    let from = |x: f32, z: f32| bearing(Vec3::ZERO, Vec3::new(x, 0.0, z));
    assert_eq!([from(0.0, -9.0), from(9.0, 0.0), from(0.0, 9.0), from(-9.0, -9.0)], ["north", "east", "south", "north-west"]);
    assert!(hint(ALL, here).is_none() && nearest(1, here).is_some_and(|n| n.0 != 0));
}

fn block(at: [f32; 3], size: [f32; 3]) -> Obb {
    Obb::new(at.into(), size.into(), 0.0, 0.0, collide::Kind::Solid)
}

#[test]
fn a_walk_goes_round_walls_and_up_a_step_but_not_through() {
    let wall = |x: f32, z: f32, w: f32, d: f32| block([x, 1.5, z], [w, 3.0, d]);
    let room = [wall(0.0, -4.2, 9.0, 0.4), wall(0.0, 4.2, 9.0, 0.4), wall(-4.2, 0.0, 0.4, 9.0), wall(4.2, 0.0, 0.4, 9.0)];
    let more = [block([2.0, 0.15, 2.0], [2.0, 0.3, 2.0]), block([-2.0, 0.5, 2.0], [2.0, 1.0, 2.0]), wall(20.0, 0.0, 0.4, 12.0)];
    let world = World::from_boxes(room.into_iter().chain(more).collect());
    let from = Vec3::new(-2.0, 0.0, -2.0);
    assert!(reach::walk(&world, from, Vec3::new(2.0, 0.3, 2.0), 0.5).is_some(), "up a low step");
    assert!(reach::walk(&world, from, Vec3::new(-2.0, 1.0, 2.0), 0.5).is_none(), "up a high one");
    assert!(reach::walk(&world, from, Vec3::new(10.0, 0.0, 0.0), 0.5).is_none(), "out of a closed room");
    let round = reach::walk(&world, Vec3::new(17.0, 0.0, 0.0), Vec3::new(23.0, 0.0, 0.0), 0.5);
    assert!(round.is_some_and(|n| n > 20), "{round:?}");
}

// ---- ramps and jumps ----------------------------------------------------------------------------------------------------

#[test]
fn a_ramp_is_one_even_slope_with_closed_sides() {
    let world = World::from_boxes(ramps::solids().collect());
    for r in &RAMPS {
        let mut along = -r.length() + 0.1;
        while along < -0.05 {
            for left in [-2.2, 0.0, 2.2] {
                let y = world.ground(r.place(along, left), r.level(along) + 0.3, 0.0);
                assert!((y - r.level(along)).abs() < 0.02, "{} at {along}: {y}, not {}", r.name, r.level(along));
            }
            along += 0.1;
        }
        let middle = -r.length() / 2.0;
        let (y, side) = (r.level(middle), r.place(middle, 2.475));
        assert!(world.slide(side, 0.3, y - 0.05, y + 1.0).1.is_some(), "{}: no kerb", r.name);
        // From behind one meets the wall, and over the lip there is nothing.
        assert!(world.slide(r.place(0.0, 0.0), 0.3, r.base + 0.35, r.base + 1.7).1.is_some(), "{}: no wall", r.name);
        assert!(world.slide(r.place(0.0, 0.0), 0.3, r.base + 0.75, r.base + 4.0).1.is_none(), "{}", r.name);
        let p = r.place(-r.length() - 20.0, 0.0);
        assert_eq!(jumps::ahead(Vec3::new(p.x, r.base, p.y), r.yaw()).map(|k| RAMPS[k].name), Some(r.name));
    }
}

/// Drives over a ramp and flies as the game's cars do. `change` is given the seconds since the wheels left the boards.
fn leap(k: usize, speed: f32, bike: bool, change: impl Fn(f32, &mut Sample)) -> Vec<jumps::News> {
    const DT: f32 = 1.0 / 60.0;
    let r = &RAMPS[k];
    let (mut along, mut y, mut up) = (-r.length() - 15.0, r.base, None::<f32>);
    let (mut watch, mut news, mut air) = (Watch::default(), Vec::new(), 0.0);
    for _ in 0..(8.0 / DT) as u32 {
        along += speed * DT;
        let ground = if (-r.length()..0.0).contains(&along) { r.level(along) } else { r.base };
        match &mut up {
            None => y = ground,
            Some(up) => {
                *up -= 13.7 * DT;
                y = (y + *up * DT).max(ground);
                air += DT;
            }
        }
        let p = r.place(along, 0.0);
        let mut s = Sample {
            at: Vec3::new(p.x, y, p.y),
            yaw: r.yaw(),
            velocity: r.ahead() * speed,
            ground,
            nose: 1.3,
            bike,
            shape: 1.0,
            hit: false,
        };
        change(air, &mut s);
        if let Some(n) = watch.step(&s, DT) {
            if let jumps::News::Launch { up: u, .. } = n {
                up = Some(u);
            }
            news.push(n);
        }
    }
    news
}

#[test]
fn a_clean_jump_is_measured() {
    for (k, r) in RAMPS.iter().enumerate() {
        let news = leap(k, 20.0, false, |_, _| ());
        let [jumps::News::Launch { show: true, .. }, jumps::News::Clean(j)] = news[..] else { panic!("{}: {news:?}", r.name) };
        assert!(j.ramp == k && (18.0..30.0).contains(&j.far) && j.high > r.high && j.turns == 0.0, "{j:?}");
    }
    let news = leap(0, 20.0, false, |t, s| s.yaw += (t * 4.0).min(PI));
    let Some(jumps::News::Clean(j)) = news.last() else { panic!("backwards is fine: {news:?}") };
    assert!((j.turns - 0.5).abs() < 0.02 && j.halves() == 1 && j.words().ends_with("HALF A TURN"), "{j:?} {}", j.words());
}

#[test]
fn a_jump_is_spoiled_by_a_knock_or_a_slide_and_a_hop_is_none() {
    let why = |news: Vec<jumps::News>| match news[..] {
        [jumps::News::Launch { .. }, jumps::News::Spoiled(why)] => why,
        _ => panic!("{news:?}"),
    };
    assert!(why(leap(1, 20.0, false, |t, s| s.yaw += (t * 4.0).min(PI / 2.0))).contains("SIDEWAYS"));
    assert!(why(leap(1, 20.0, false, |t, s| s.hit = (0.5..0.6).contains(&t))).contains("HIT"));
    // Just after it came down: into something, or too hard for the car.
    assert!(why(leap(1, 20.0, false, |t, s| s.hit = (1.6..1.7).contains(&t))).contains("HIT"));
    assert!(why(leap(1, 20.0, false, |t, s| s.shape = if t > 1.5 { 0.8 } else { 1.0 })).contains("HIT"));
    assert!(matches!(leap(1, 20.0, false, |t, s| s.hit = t > 3.5)[..], [_, jumps::News::Clean(_)]), "later it does not matter");

    assert!(leap(1, 8.0, false, |_, _| ()).is_empty());
    assert!(matches!(leap(1, 9.2, false, |_, _| ())[..], [jumps::News::Launch { show: false, .. }]), "too short to count");
    let beside = |_: f32, s: &mut Sample| s.at += Vec3::new(5.0, 0.0, 0.0);
    assert!(leap(1, 20.0, false, beside).is_empty());
}

#[test]
fn nobody_jumps_who_is_blown_along_or_set_down_elsewhere() {
    let back = |s: &Sample| {
        let r = &RAMPS[1];
        r.local(crate::flat(s.at)).0
    };
    // Rolls up slowly, and something behind throws it over the lip.
    let blown = |_: f32, s: &mut Sample| {
        let part = if back(s) < -4.0 { 0.2 } else { 1.0 };
        s.velocity *= part;
    };
    assert!(leap(1, 20.0, false, blown).is_empty());
    // The same in the air.
    let news = leap(1, 20.0, false, |t, s| s.velocity *= if t > 0.5 { 1.3 } else { 1.0 });
    assert!(matches!(news[..], [jumps::News::Launch { .. }, jumps::News::Spoiled(_)]), "{news:?}");
    // A mission or a bed takes the player away in the middle of it: no jump of a kilometre.
    let away = |t: f32, s: &mut Sample| {
        if t > 0.5 {
            (s.at, s.ground, s.velocity) = (Vec3::new(700.0, 0.0, 300.0), 0.0, Vec2::ZERO);
        }
    };
    let news = leap(1, 20.0, false, away);
    assert!(matches!(news[..], [jumps::News::Launch { .. }]), "{news:?}");
}

#[test]
fn a_jump_is_told_in_proper_words() {
    let told = |turns| Jump { ramp: 0, far: 31.2, high: 4.0, turns }.words();
    assert_eq!(told(0.0), "31 M FAR · 4.0 M HIGH");
    assert!(told(1.0).ends_with(" · ONCE ROUND") && told(1.5).ends_with(" · ONCE ROUND") && told(2.0).ends_with(" · 2 TIMES ROUND"));
}

#[test]
fn a_bike_is_not_thrown_so_high_that_its_rider_falls_off() {
    for r in &RAMPS {
        for speed in [10.0, 20.0, 40.0] {
            let up = thrown(speed, true, r.high);
            let down = (up * up + 2.0 * 9.81 * r.high).sqrt();
            assert!(down < 7.4 && up > 0.5 && up <= thrown(speed, false, r.high), "{}: up {up}, down {down}", r.name);
        }
    }
    assert!(thrown(20.0, false, 2.0) > 20.0 * SLOPE && thrown(90.0, false, 2.0) == 9.0);
}

// ---- time trials --------------------------------------------------------------------------------------------------------

/// Goes along the line at a steady speed. The news, without the gates, and how many gates there were.
fn race(k: usize, speed: f32) -> (usize, trials::News) {
    let c = &COURSES[k];
    let (mut run, mut gates) = (Run::new(k, c.start()), 0);
    for leg in c.gates.windows(2) {
        let (a, b) = (Vec3::from(leg[0]), Vec3::from(leg[1]));
        let steps = (a.distance(b) / speed * 30.0).ceil();
        for i in 1..=steps as u32 {
            match run.step(a.lerp(b, i as f32 / steps), Some(c.kind), a.distance(b) / speed / steps) {
                None => {}
                Some(trials::News::Gate(_)) => gates += 1,
                Some(end) => return (gates, end),
            }
        }
    }
    panic!("{}: no end", c.name)
}

#[test]
fn each_pace_brings_its_medal() {
    for (k, c) in COURSES.iter().enumerate() {
        let [bronze, silver, gold] = c.pace;
        assert!(c.time(Medal::Bronze) > c.time(Medal::Silver) && c.time(Medal::Silver) > c.time(Medal::Gold));
        for (speed, want) in [
            (gold * 1.03, Some(Medal::Gold)),
            ((silver + gold) / 2.0, Some(Medal::Silver)),
            ((bronze + silver) / 2.0, Some(Medal::Bronze)),
            (bronze * 0.8, None),
        ] {
            let (gates, end) = race(k, speed);
            let trials::News::Done { medal, .. } = end else { panic!("{}: {end:?}", c.name) };
            assert_eq!((gates, medal), (c.gates.len() - 2, want), "{} at {speed} m/s", c.name);
        }
        // Everybody finds the start, but only in the right thing.
        assert_eq!(trials::at_start(c.kind, c.start()), Some(k));
        let other = if c.kind == Kind::Water { Kind::Land } else { Kind::Water };
        assert_eq!(trials::at_start(other, c.start()), None);
    }
    assert_eq!(trials::at_start(Kind::Swim, COURSES[8].start()), Some(8), "a swimmer may dive");
    for kind in [Kind::Land, Kind::Water, Kind::Air] {
        assert!(COURSES.iter().filter(|c| c.kind == kind).count() >= 2);
    }
}

#[test]
fn a_trial_ends_for_who_leaves_and_no_gate_is_jumped_over() {
    let c = &COURSES[0];
    let over = |news: Option<trials::News>| matches!(news, Some(trials::News::Over(_)));
    assert!(over(Run::new(0, c.start()).step(c.start(), None, 0.1)));
    assert!(over(Run::new(0, c.start()).step(c.start(), Some(Kind::Air), 0.1)));
    assert!(over(Run::new(0, c.start()).step(c.start() - Vec3::X * 300.0, Some(Kind::Land), 0.1)));
    let mut waits = Run::new(0, c.start());
    let seconds = (1..5000).find(|_| over(waits.step(c.start(), Some(Kind::Land), 1.0))).unwrap() as f32;
    assert!((seconds - 2.0 * c.time(Medal::Bronze)).abs() <= 2.0, "{seconds}");

    // Sixty metres in one step, right through the first ring.
    let k = COURSES.iter().position(|c| c.kind == Kind::Air).unwrap();
    let (gate, way) = (COURSES[k].gate(1), (COURSES[k].gate(1) - COURSES[k].start()).normalize());
    let mut run = Run::new(k, gate - way * 30.0);
    assert_eq!(run.step(gate + way * 30.0, Some(Kind::Air), 0.1), Some(trials::News::Gate(1)));
}

// ---- the book -----------------------------------------------------------------------------------------------------------

#[test]
fn everything_is_paid_for_once() {
    let mut book = Book::default();
    assert!(book.take(3).is_none() && book.has(3) && book.take(3).is_none() && book.count() == 1);
    let mut paid = Vec::new();
    for k in (0..COUNT).filter(|k| *k != 3) {
        paid.extend(book.take(k).map(|r| (book.count(), r.pays)));
    }
    assert_eq!(paid, [(10, 1_500), (25, 4_500), (40, 12_000), (55, 8_000)]);
    assert!(book.take(COUNT).is_none());

    let jump = |ramp, far, turns| Jump { ramp, far, high: 3.0, turns };
    assert_eq!(book.jumped(&jump(0, 20.0, 1.0)), Paid { dollars: RAMPS[0].pays + 100, first: true, all: false });
    assert_eq!(book.jumped(&jump(0, 20.5, 0.0)).dollars, 0);
    assert_eq!(book.jumped(&jump(0, 25.0, 0.0)), Paid { dollars: 30, first: false, all: false });
    let last = (1..RAMPS.len()).fold(Paid::default(), |_, k| book.jumped(&jump(k, 15.0, 0.0)));
    assert!(last.all && last.dollars == RAMPS[14].pays + ALL_JUMPS);

    let c = &COURSES[2];
    let time = |m| c.time(m) - 1.0;
    assert_eq!(book.timed(2, c.time(Medal::Bronze) + 20.0), 0);
    assert_eq!(book.timed(2, time(Medal::Bronze)), 200);
    assert_eq!(book.timed(2, time(Medal::Gold)), 900);
    assert_eq!((book.timed(2, time(Medal::Silver)), book.medal(2)), (0, Some(Medal::Gold)));
}

fn full() -> Book {
    let mut book = Book { found: ALL, met: true, car: true, ..Default::default() };
    book.jumps = (0..RAMPS.len() as u8).map(|k| (k, 23.4)).collect();
    book.times = (0u8..).zip(&COURSES).map(|(k, c)| (k, c.time(Medal::Gold) - 0.6)).collect();
    book.crimes = 12;
    book
}

#[test]
fn a_hundred_percent_is_everything_and_nothing_less() {
    let all = Missions { done: 33, of: 33 };
    assert_eq!((Book::default().done(Missions { done: 0, of: 33 }), full().done(all)), (0, 100));
    let mut less = full();
    less.found &= !1;
    assert_eq!(less.done(all), 99);
    less = full();
    less.times.insert(0, COURSES[0].time(Medal::Silver));
    assert_eq!(less.done(all), 99);
    assert_eq!(full().done(Missions { done: 32, of: 33 }), 98);

    let page = full().page(all);
    let row = |what: &str| page.iter().find(|r| r.0 == what).unwrap_or_else(|| panic!("{what}")).1.as_str();
    assert_eq!(
        [row("Game completed"), row("Tin crickets"), row("Stunt jumps"), row("Missions")],
        ["100 %", "55 of 55", "15 of 15", "33 of 33"]
    );
    assert_eq!((row("Crimes"), row("Longest jump")), ("12", "23 m"));
    assert!(row("The Grid Line").ends_with(" gold") && Book::default().page(all).iter().all(|r| !r.1.is_empty()));
}

#[test]
fn the_save_is_small_and_forgives_nonsense() {
    let book = full();
    let value = serde_json::to_value(&book).unwrap();
    assert!(value.to_string().len() < 1_000, "{}", value.to_string().len());
    assert_eq!(serde_json::from_value::<Book>(value).unwrap().checked(), book);
    assert_eq!(serde_json::from_str::<Book>("{}").unwrap(), Book::default());

    let odd = r#"{"found":18446744073709551615,"jumps":{"3":12.5,"99":20.0,"4":-3.0},"times":{"1":200.0,"40":1.0},"crimes":3,"tally":{"foot":-5.0}}"#;
    let book = serde_json::from_str::<Book>(odd).unwrap().checked();
    assert_eq!((book.count(), book.jumps.len(), book.times.len()), (55, 1, 1));
    assert_eq!(book.crimes, 3);
}

#[test]
fn times_and_dollars_read_well() {
    assert_eq!([clock(92.44, true), clock(59.96, false), clock(600.0, true)], ["1:32.4", "0:59", "10:00.0"]);
    assert_eq!([dollars(0), dollars(950), dollars(12_000), dollars(-1_234_567)], ["$0", "$950", "$12,000", "-$1,234,567"]);
}
