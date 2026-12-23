//! The plain rules.

use crate::{
    moment::{AFTER, BEFORE, HARD, Kind, LONGEST, Moment, OFFER, Watcher},
    shots::{Reel, Scene, Shot, Stand, plan},
    tape::{CARS, CarAt, Nearest, PersonAt, RATE, SECONDS, Tape},
};
use glam::Vec3;
use std::f32::consts::TAU;

const STEP: f64 = 1.0 / RATE as f64;

fn car(who: u64, z: f32) -> CarAt {
    CarAt { who, at: Vec3::Z * z, ..Default::default() }
}

#[test]
fn the_tape_never_grows_and_keeps_the_last_seconds() {
    let mut tape = Tape::<u8>::default();
    let size = tape.size();
    assert!(size < 1_000_000, "{size} bytes");
    for i in 0..1000 {
        let now = f64::from(i) * STEP;
        assert!(tape.due(now) && (i == 0 || !tape.due(now - STEP * 0.6)));
        let sample = tape.take(now);
        (0..CARS as u64 + 5).for_each(|who| sample.add_car(car(who, i as f32)));
        assert_eq!(sample.cars().len(), CARS, "what has no room is left out");
    }
    assert_eq!(tape.size(), size);
    let (first, last) = (tape.first().unwrap(), tape.last().unwrap().when);
    assert!((last - 999.0 * STEP).abs() < 1e-9 && (last - first - (SECONDS as f64 - STEP)).abs() < 1e-6, "{first} to {last}");
    assert!((tape.car(3, last - 1.5 * STEP).unwrap().at.z - 997.5).abs() < 0.01);
    let times: Vec<f64> = tape.between(last - 1.01, last - 0.49).map(|s| s.when).collect();
    assert!((15..=17).contains(&times.len()) && times.is_sorted(), "{times:?}");
    tape.clear();
    assert!(tape.is_empty() && tape.car(3, last).is_none() && tape.first().is_none());
}

#[test]
fn between_two_samples_angles_go_the_short_way_and_wheels_roll_forwards() {
    for speed in [20.0, 60.0, -8.0] {
        let mut tape = Tape::<u8>::default();
        let rolled = speed * STEP as f32 / 0.33;
        let from = CarAt { velocity: Vec3::Z * speed, yaw: 0.1, rolled: [6.0; 2], dents: 1, ..car(1, 0.0) };
        let to = CarAt { yaw: TAU - 0.1, rolled: [(6.0 + rolled) % TAU; 2], tip: Some(1.0), dents: 4, ..from };
        tape.take(0.0).add_car(from);
        tape.take(STEP).add_car(to);
        let half = tape.car(1, STEP / 2.0).unwrap();
        assert!(half.yaw.abs() < 1e-4, "yaw {}", half.yaw);
        assert!((half.rolled[0] - 6.0 - rolled / 2.0).abs() < 0.01, "at {speed} m/s: {} and not {}", half.rolled[0], 6.0 + rolled / 2.0);
        assert!((half.tip.unwrap() - 0.5).abs() < 1e-4);
        assert_eq!((half.dents, tape.car(1, STEP).unwrap().dents), (1, 4), "a dent is there from its own moment on");
    }
}

#[test]
fn who_comes_later_or_leaves_stands_still_meanwhile() {
    let mut tape = Tape::<u8>::default();
    for i in 0..10 {
        let sample = tape.take(f64::from(i) * STEP);
        if (3..7).contains(&i) {
            sample.add_person(PersonAt { who: 9, at: Vec3::X * i as f32, velocity: Vec3::X, act: i, ..Default::default() });
        }
    }
    let at = |i: f64| tape.person(9, i * STEP).map(|p| (p.at.x, p.velocity.x, p.act));
    assert_eq!([at(0.0), at(9.0)], [Some((3.0, 0.0, 3)), Some((6.0, 0.0, 6))]);
    let (x, speed, act) = at(4.5).unwrap();
    assert!((x - 4.5).abs() < 1e-3 && speed == 1.0 && act == 4);
    assert_eq!(tape.person(8, 0.0), None);
}

#[test]
fn the_nearest_few_in_their_order() {
    let mut near = Nearest::<u32, 3>::default();
    for (far, who) in [(5.0, 1), (2.0, 2), (9.0, 3), (1.0, 4), (3.0, 5), (7.0, 6)] {
        near.add(far, who);
    }
    assert_eq!(near.iter().collect::<Vec<_>>(), [4, 2, 5]);
}

/// Steps a second at sixty frames, for so long.
fn drive(watcher: &mut Watcher, now: &mut f64, seconds: f64, over: f32) {
    for _ in 0..(seconds * 60.0).round() as usize {
        *now += 1.0 / 60.0;
        watcher.step(*now, None, Some(over));
    }
}

#[test]
fn a_hard_crash_is_offered_when_it_is_over_and_not_for_long() {
    let (mut w, mut now) = (Watcher::default(), 100.0);
    w.step(now, Some(HARD - 1.0), Some(0.0));
    drive(&mut w, &mut now, 3.0, 0.0);
    assert_eq!(w.offered(now), None, "that was a dent");
    let at = now;
    w.step(at, Some(HARD + 4.0), Some(0.0));
    assert_eq!(w.offered(at + AFTER - 0.01), None);
    let m = w.offered(at + AFTER).expect("not offered");
    assert_eq!((m.kind, m.from, m.begun, m.at), (Kind::Crash, at - BEFORE, at, at));
    assert!(w.offered(at + AFTER + OFFER - 0.1).is_some() && w.offered(at + AFTER + OFFER + 0.1).is_none());
    w.forget();
    assert_eq!(w.offered(at + AFTER), None);
}

#[test]
fn of_two_hits_the_harder_one_counts() {
    let mut w = Watcher::default();
    w.step(10.0, Some(20.0), None);
    w.step(10.5, Some(12.0), None);
    let m = w.offered(12.0).unwrap();
    assert_eq!((m.at, m.hard, m.until), (10.0, 20.0, 10.5 + AFTER));
    w.step(10.9, Some(30.0), None);
    assert_eq!(w.offered(12.3).unwrap().at, 10.9);
    // One after another: it does not get longer and longer.
    for i in 0..30 {
        w.step(10.9 + f64::from(i) * 0.1, Some(15.0), None);
    }
    let m = w.offered(10.9 - BEFORE + LONGEST + 0.1).unwrap();
    assert!(m.until - m.from <= LONGEST + 1e-6);
}

#[test]
fn long_and_high_jumps_count_and_hops_do_not() {
    for (seconds, high, counts) in [(0.5, 0.8, false), (1.2, 0.8, true), (0.6, 2.6, true)] {
        let (mut w, mut now) = (Watcher::default(), 50.0);
        drive(&mut w, &mut now, 0.5, 0.02);
        let off = now;
        drive(&mut w, &mut now, seconds, high);
        assert_eq!(w.offered(now + AFTER), None, "it still flies");
        drive(&mut w, &mut now, AFTER + 0.1, 0.0);
        let m = w.offered(now);
        assert_eq!(m.is_some(), counts, "{seconds} s and {high} m");
        if let Some(m) = m {
            assert!(m.kind == Kind::Jump && (m.begun - off).abs() < 0.05 && (m.at - off - seconds).abs() < 0.05, "{m:?}");
        }
    }
    // Who jumps out on the way is no longer in it.
    let (mut w, mut now) = (Watcher::default(), 50.0);
    drive(&mut w, &mut now, 2.0, 3.0);
    w.step(now, None, None);
    drive(&mut w, &mut now, 2.0, 0.0);
    assert_eq!(w.offered(now), None);
}

#[test]
fn a_crash_that_throws_the_car_up_stays_a_crash_and_a_jump_into_a_wall_a_jump() {
    let (mut w, mut now) = (Watcher::default(), 50.0);
    w.step(now, Some(25.0), Some(0.0));
    drive(&mut w, &mut now, 1.2, 1.5);
    drive(&mut w, &mut now, 1.4, 0.0);
    let m = w.offered(now).unwrap();
    assert!(m.kind == Kind::Crash && m.at == 50.0 && m.until > 52.4, "{m:?}");

    let (mut w, mut now) = (Watcher::default(), 50.0);
    drive(&mut w, &mut now, 1.5, 2.0);
    now += 1.0 / 60.0;
    w.step(now, Some(18.0), Some(2.0));
    let m = w.offered(now + AFTER).unwrap();
    assert_eq!((m.kind, m.at, m.hard), (Kind::Jump, now, 18.0));
}

const CRASH: Moment = Moment { kind: Kind::Crash, from: 97.0, begun: 100.0, at: 100.0, until: 101.3, hard: 20.0 };
const JUMP: Moment = Moment { kind: Kind::Jump, from: 96.9, begun: 98.5, at: 100.0, until: 101.3, hard: 0.0 };

/// Along z at 20 m/s, until it hits something.
fn path(when: f64) -> Vec3 {
    Vec3::new(5.0, 0.0, (when.min(100.0) - 100.0) as f32 * 20.0)
}
fn planned(m: &Moment, first: f64, clear: &dyn Fn(Vec3, Vec3) -> bool) -> Vec<Shot> {
    plan(m, first, &Scene { path: &path, clear, floor: &|_| 0.0 })
}

#[test]
fn three_slow_shots_from_different_places() {
    for m in [CRASH, JUMP] {
        let shots = planned(&m, 0.0, &|_, _| true);
        assert_eq!(shots.len(), 3);
        for s in &shots {
            assert!(s.from >= m.from && s.to <= m.until && s.from < s.to && s.speed < 1.0, "{s:?}");
            assert!((1.0..=6.5).contains(&s.seconds()), "{s:?} takes {} s", s.seconds());
        }
        let whole: f64 = shots.iter().map(Shot::seconds).sum();
        assert!((8.0..=17.0).contains(&whole), "{whole} s");
        let at = path(m.at);
        let eyes: Vec<Vec3> = shots.iter().map(|s| s.eye(at)).collect();
        assert!(eyes[0].distance(eyes[1]) > 2.0 && eyes[1].distance(eyes[2]) > 2.0, "{eyes:?}");
        // The car does not turn round between the first two.
        assert!((eyes[0].x - at.x) * (eyes[1].x - at.x) > 0.0, "{eyes:?}");
        assert!(shots.iter().any(|s| s.from < m.at && s.to > m.at), "nobody sees the hit");
    }
    // Who has just got in has nothing before that.
    assert!(planned(&CRASH, 99.0, &|_, _| true).iter().all(|s| s.from >= 99.0));
}

#[test]
fn the_camera_goes_where_nothing_is_in_the_way() {
    // A row of houses on one side: the camera stands on the other.
    let open = |eye: Vec3, _: Vec3| eye.x < 7.0;
    for s in planned(&CRASH, 0.0, &open) {
        assert!(matches!(s.stand, Stand::Fixed(at) if at.x < 7.0), "{s:?}");
    }
    // In a tunnel it follows.
    for s in planned(&CRASH, 0.0, &|_, _| false) {
        let Stand::Beside(off) = s.stand else { panic!("{s:?}") };
        assert!(off.z < -5.0 && off.y > 1.0 && off.x.abs() < 0.1, "{off}");
    }
    // Uphill it does not stand in the ground.
    let hill = plan(&CRASH, 0.0, &Scene { path: &path, clear: &|_, _| true, floor: &|_| 4.0 });
    assert!(hill.iter().all(|s| s.eye(path(100.0)).y >= 4.4));
}

#[test]
fn the_reel_shows_all_of_each_shot_and_stops() {
    let shots = planned(&CRASH, 0.0, &|_, _| true);
    let whole: f64 = shots.iter().map(Shot::seconds).sum();
    let mut reel = Reel::new(shots.clone());
    let (mut real, mut before) = (0.0, None);
    while let Some(f) = reel.step(1.0 / 60.0) {
        real += 1.0 / 60.0;
        assert!(f.when >= f.shot.from && f.when <= f.shot.to);
        match before {
            Some((number, when)) if number == f.number => assert!(f.when > when),
            Some((number, _)) => assert!(f.number == number + 1 && f.when == shots[f.number].from),
            None => assert!(f.number == 0 && f.when == shots[0].from),
        }
        before = Some((f.number, f.when));
        assert!(real < whole + 1.0, "it does not end");
    }
    assert!((real - whole).abs() < 0.2 && before.is_some_and(|b| b.0 == 2), "{real} s and not {whole}");
    assert!(reel.step(0.1).is_none());
    // While the pause menu is open it stands.
    let mut reel = Reel::new(shots);
    let first = reel.step(0.0).unwrap();
    assert_eq!((reel.step(0.0).unwrap().when, first.dt), (first.when, 0.0));
}
