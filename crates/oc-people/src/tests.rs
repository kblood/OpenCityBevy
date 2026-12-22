use crate::{
    crowd::{Crowd, Seen},
    lights::{Car, Lamp, may_cross, own_cycle},
    mind::*,
    population::{Eye, FULL, Piles, Population, wanted},
    streets::*,
    temper::*,
    trouble::{BLOCK, SHOT, Trouble},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{Kind as Solid, Obb, World};
use std::{io::Write, time::Instant};

const PITCH: f32 = 70.0;
const N: i32 = 3;
const HERO: Id = 9_000_000;

/// Nine junctions, 70 m apart: roads 12 m wide, pavements 6 m, a house in each block. Even junctions have lights.
pub(crate) fn town() -> (Streets, World) {
    let mut nodes = Vec::new();
    for i in 0..N {
        for j in 0..N {
            for (sx, sz) in [(-8.5, -8.5), (8.5, -8.5), (-8.5, 8.5), (8.5, 8.5)] {
                nodes.push(Vec2::new(i as f32 * PITCH + sx, j as f32 * PITCH + sz));
            }
        }
    }
    let node = |i: i32, j: i32, corner: usize| ((i * N + j) * 4) as usize + corner;
    let mut lines = Vec::new();
    let mut signals = Vec::new();
    for i in 0..N {
        for j in 0..N {
            let id = format!("j{i}{j}");
            if (i + j) % 2 == 0 {
                signals.push(id.clone());
            }
            for (a, b) in [(0, 1), (2, 3), (0, 2), (1, 3)] {
                lines.push(Line { a: node(i, j, a), b: node(i, j, b), kind: LineKind::Crossing, width: 3.0, id: id.clone() });
            }
            let mut pavement = |a, b| lines.push(Line { a, b, kind: LineKind::Pavement, width: 4.0, id: "walk".into() });
            if i + 1 < N {
                pavement(node(i, j, 1), node(i + 1, j, 0));
                pavement(node(i, j, 3), node(i + 1, j, 2));
            }
            if j + 1 < N {
                pavement(node(i, j, 2), node(i, j + 1, 0));
                pavement(node(i, j, 3), node(i, j + 1, 1));
            }
        }
    }
    let (low, high) = (-30.0, PITCH * (N - 1) as f32 + 30.0);
    let roads = (0..N).flat_map(|i| {
        let c = i as f32 * PITCH;
        [[low, c - 6.0, high, c + 6.0], [c - 6.0, low, c + 6.0, high]]
    });
    let mut boxes = Vec::new();
    for i in 0..N - 1 {
        for j in 0..N - 1 {
            let centre = Vec3::new((i as f32 + 0.5) * PITCH, 5.0, (j as f32 + 0.5) * PITCH);
            boxes.push(Obb::new(centre, Vec3::new(PITCH - 24.0, 10.0, PITCH - 24.0), 0.0, 0.0, Solid::Solid));
        }
    }
    // A bench in the middle of a pavement, right beside the walk line.
    boxes.push(Obb::new(Vec3::new(35.0, 0.42, 8.75), Vec3::new(1.8, 0.85, 0.6), 0.0, 0.0, Solid::Solid));
    let mut streets = Streets::build(nodes, &lines, roads.collect(), &signals);
    streets.benches.push(Bench { at: Vec2::new(35.0, 8.75), y: 0.0, front: Vec2::Y });
    (streets, World::from_boxes(boxes))
}

/// Straight to the log, also when the test passes.
fn note(text: String) {
    let _ = writeln!(std::io::stderr(), "people: {text}");
}

struct Sim {
    streets: Streets,
    solids: World,
    crowd: Crowd,
    now: f64,
    hour: f32,
    cars: Vec<Car>,
    player: Player,
    lamps: Vec<Option<[Lamp; 2]>>,
    deeds: Vec<Deed>,
}
impl Sim {
    fn new() -> Sim {
        let (streets, solids) = town();
        let player = Player { id: HERO, at: Vec2::new(35.0, -9.0), on_foot: false, ..Default::default() };
        Sim { streets, solids, crowd: Crowd::default(), now: 0.0, hour: 12.0, cars: vec![], player, lamps: vec![], deeds: vec![] }
    }
    /// Somebody of this sort (and nerve) on the pavement nearest to `at`.
    fn add(&mut self, at: Vec2, fits: impl Fn(&Mind) -> bool, criminal: bool) -> Id {
        let id = self.crowd.minds.len() as Id + 1;
        let link = self.streets.nearest(at).unwrap().0;
        let of = |seed| Mind::new(id, seed, criminal, at, 0.0, link, self.now);
        let mind = (id as u32 * 1000..).map(of).find(|m| fits(m)).unwrap();
        self.crowd.add(mind);
        id
    }
    fn sort(&mut self, at: Vec2, sort: Sort) -> Id {
        self.add(at, |m| m.sort == sort, false)
    }
    fn fill(&mut self, count: usize) {
        let mut luck = Luck(4);
        while self.crowd.minds.len() < count {
            let link = (luck.unit() * self.streets.links.len() as f32) as usize;
            let l = self.streets.links[link];
            let at = l.point(luck.between(0.0, l.length), luck.between(-1.0, 1.0));
            if l.crossing.is_none() && !in_solid(&self.solids, at, 0.0) {
                let id = self.crowd.minds.len() as Id + 1;
                self.crowd.add(Mind::new(id, id as u32, false, at, 0.0, link as u32, self.now));
            }
        }
    }
    fn step(&mut self, dt: f32) {
        self.now += f64::from(dt);
        let now = self.now;
        self.lamps = self.streets.crossings.iter().enumerate().map(|(i, c)| c.signalled.then(|| own_cycle(i as u32, now))).collect();
        let hero = Someone { id: HERO, at: self.player.at, velocity: self.player.velocity, kind: Kind::Player, ..Default::default() };
        let others = [hero];
        let scene = Scene {
            now,
            hour: self.hour,
            rain: 0.0,
            solids: &self.solids,
            cars: &self.cars,
            others: if self.player.on_foot { &others } else { &[] },
            player: self.player,
            lamps: &self.lamps,
        };
        self.crowd.step(&scene, &self.streets);
        self.deeds.append(&mut self.crowd.deeds);
        for m in &mut self.crowd.minds {
            let before = m.at;
            if let Some(seat) = m.orders.seat {
                m.at = seat.at;
                m.velocity = Vec2::ZERO;
                continue;
            }
            m.at = self.solids.slide(m.at + m.orders.velocity * dt, RADIUS, LOW, HIGH).0;
            m.velocity = (m.at - before) / dt;
        }
        for car in &mut self.cars {
            car.at += car.velocity * dt;
        }
    }
    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds * 30.0) as i32 {
            self.step(1.0 / 30.0);
        }
    }
    fn alarm(&mut self, fright: Fright, at: Vec2, by: Option<Id>) {
        self.crowd.alarm(self.now, &self.solids, &self.streets, fright, at, 0.0, by, 80.0);
    }
    fn crime(&mut self, by: Id, victim: Option<Id>, at: Vec2, loud: bool) {
        self.crowd.crime(self.now, &self.solids, &Seen { number: 1, by, victim, at, y: 0.0, grave: 5, talk: 3.6, loud });
    }
    fn doing(&self, id: Id) -> Doing {
        self.crowd.get(id).unwrap().doing
    }
    fn at(&self, id: Id) -> Vec2 {
        self.crowd.get(id).unwrap().at
    }
    /// The player stands 5 m from `id` and points a gun at them.
    fn aim_at(&mut self, id: Id) {
        let at = self.at(id);
        self.player.at = at - Vec2::X * 5.0;
        let eye = Vec3::new(at.x - 5.0, 1.5, at.y);
        let forward = (Vec3::new(at.x, 1.15, at.y) - eye).normalize();
        self.player = Player { on_foot: true, armed: true, aim: Some((eye, forward)), ..self.player };
    }
}

/// On a carriageway, and not within reach of a crossing's strip.
fn astray(streets: &Streets, p: Vec2) -> bool {
    streets.on_road(p, -0.05)
        && !streets.links.iter().filter(|l| l.crossing.is_some()).any(|l| {
            let (along, side) = l.place(p);
            along > -0.6 && along < l.length + 0.6 && side.abs() < 2.0
        })
}

/// Forty people for ten minutes: the road only on crossings and only with the light, and everybody gets about.
#[test]
fn ten_minutes_in_the_street() {
    let mut s = Sim::new();
    s.fill(40);
    let mut walked = [0.0f32; 40];
    let mut last: Vec<Vec2> = s.crowd.minds.iter().map(|m| m.at).collect();
    let (mut crossed, mut sat, mut talked, mut worst) = (0, 0, 0, 0);
    for _ in 0..9000 {
        s.step(1.0 / 15.0);
        for (i, m) in s.crowd.minds.iter().enumerate() {
            assert!(!astray(&s.streets, m.at), "{} at {:?} walks in the road at {:.1} s, {:?}", m.id, m.at, s.now, m.doing);
            let (was, is) = (s.streets.on_road(last[i], 0.0), s.streets.on_road(m.at, 0.0));
            if is && !was {
                crossed += 1;
                let link = s.streets.link(m.link);
                let lamp = link.crossing.and_then(|c| s.lamps[c as usize]).map(|l| l[link.axis()]);
                assert_ne!(lamp, Some(Lamp::Stop), "{} steps out at red", m.id);
            }
            walked[i] += last[i].distance(m.at);
            last[i] = m.at;
            worst = worst.max(m.stuck);
            sat += u32::from(m.orders.seat.is_some());
            talked += u32::from(matches!(m.doing, Doing::Talk(_)));
        }
    }
    let least = walked.iter().copied().fold(f32::MAX, f32::min);
    note(format!("{crossed} crossings, least walked {least:.0} m, worst stuck {worst}, sat {sat}, talked {talked}"));
    assert!(worst < 6, "somebody was stuck {worst} times in a row");
    assert!(least > 120.0, "somebody walked only {least} m");
    assert!(crossed > 60);
    assert!(sat > 0 && talked > 0, "nobody used the bench, or nobody talked");
}

#[test]
fn two_people_pass_each_other() {
    let mut s = Sim::new();
    let z = -8.5;
    let (a, b) = (s.sort(Vec2::new(20.0, z), Sort::Commuter), s.sort(Vec2::new(44.0, z), Sort::Commuter));
    let l = s.streets.nearest(Vec2::new(30.0, z)).unwrap().0;
    let east = if s.streets.link(l).way.x > 0.0 { l } else { l ^ 1 };
    s.crowd.get_mut(a).unwrap().link = east;
    s.crowd.get_mut(b).unwrap().link = east ^ 1;
    let mut closest = f32::MAX;
    for _ in 0..450 {
        s.step(1.0 / 30.0);
        closest = closest.min(s.at(a).distance(s.at(b)));
    }
    assert!(closest > 0.5, "they came within {closest} m");
    assert!(s.at(a).x > s.at(b).x + 3.0, "they did not get past: {} and {}", s.at(a), s.at(b));
}

#[test]
fn walkers_go_round_a_bench() {
    let (streets, solids) = town();
    let (id, ..) = streets.nearest(Vec2::new(33.0, 8.5)).unwrap();
    for id in [id, id ^ 1] {
        let link = streets.link(id);
        let along = link.place(Vec2::new(35.0, 8.5)).0 - 1.5;
        let side = streets.clear_side(&solids, id, along, 0.0);
        assert!(side.abs() > 0.3 && side.abs() < 1.5, "side {side}");
        assert!(!in_solid(&solids, link.point(along + 1.5, side), 0.0));
        assert_eq!(streets.clear_side(&solids, id, 5.0, 0.0), 0.0);
    }
}

#[test]
fn crossings_wait_for_the_light_and_for_cars() {
    let (streets, _) = town();
    let of = |signalled: bool| {
        streets.links.iter().find(|l| l.crossing.is_some_and(|c| streets.crossings[c as usize].signalled == signalled)).unwrap()
    };
    let (lit, dark) = (of(true), of(false));
    let car = |link: &Link, seconds: f32| {
        let way = right(link.way);
        Car {
            at: link.point(link.length * 0.5, 0.0) - way * (seconds * 10.0 + 3.5),
            way,
            velocity: way * 10.0,
            half: Vec2::new(0.9, 2.2),
            id: 1,
        }
    };
    let go = |link, lamp, cars: &[Car], waited| may_cross(&streets, link, lamp, cars, 1.4, waited);
    assert!(go(lit, Some(Lamp::Walk), &[], 0.0));
    assert!(!go(lit, Some(Lamp::Clear), &[], 99.0) && !go(lit, Some(Lamp::Stop), &[], 99.0));
    assert!(!go(lit, Some(Lamp::Walk), &[car(lit, 0.5)], 0.0), "a car runs the light");
    assert!(go(dark, None, &[], 0.0));
    assert!(!go(dark, None, &[car(dark, 5.0)], 0.0));
    assert!(go(dark, None, &[car(dark, 5.0)], 15.0), "cars brake for those who waited");
    assert!(!go(dark, None, &[car(dark, 1.0)], 15.0));
    for t in 0..600 {
        let [x, z] = own_cycle(3, f64::from(t) * 0.1);
        assert!(x == Lamp::Stop || z == Lamp::Stop, "both ways at {t}");
    }
}

#[test]
fn tempers_differ() {
    use Fright::*;
    use Reaction::*;
    let r = |who, fright, d| react(who, 0.5, fright, d, 0.5);
    assert_eq!(r(Sort::Shopper, Weapon, 8.0), Flee);
    assert_eq!(react(Sort::Shopper, 0.1, Weapon, 3.0, 0.5), Cower);
    assert_eq!(r(Sort::Commuter, Weapon, 8.0), BackOff);
    assert_eq!(r(Sort::Student, Weapon, 12.0), Look);
    assert_eq!(react(Sort::Regular, 0.9, Weapon, 8.0, 0.5), Look);
    for who in [Sort::Commuter, Sort::Student, Sort::Regular, Sort::Shopper] {
        assert_eq!(r(who, Shot, 20.0), Flee);
        assert_eq!(react(who, 0.5, Shot, 5.0, 0.01), Cower);
        assert_eq!(r(who, Crash, 50.0), Ignore);
        assert_eq!(r(who, Crash, 4.0), BackOff);
    }
    assert!(hits_back(Sort::Regular, 0.5) && !hits_back(Sort::Commuter, 0.5) && !hits_back(Sort::Shopper, 1.0));
    assert_eq!(held_up(Sort::Regular, false), Outcome::Fight);
    assert_eq!(held_up(Sort::Regular, true), Outcome::Pay);
}

#[test]
fn shots_empty_the_street() {
    let mut s = Sim::new();
    s.player.at = Vec2::new(35.0, 8.0);
    s.fill(80);
    s.run(5.0);
    let at = Vec2::new(35.0, 8.0);
    let gap = |s: &Sim| s.crowd.minds.iter().filter(|m| m.at.distance(at) < 25.0).count();
    let before = gap(&s);
    s.alarm(Fright::Shot, at, None);
    s.run(1.0);
    // Round the corner it is heard half as far.
    let ears: Vec<&Mind> = s.crowd.minds.iter().filter(|m| m.at.distance(at) < 35.0).collect();
    let scared = ears.iter().filter(|m| matches!(m.doing, Doing::Flee(_) | Doing::Cower)).count();
    assert!(ears.len() > 8 && scared * 10 >= ears.len() * 8, "{scared} of {} are scared", ears.len());
    s.run(9.0);
    assert!(gap(&s) * 2 <= before, "{before} were near, {} still are", gap(&s));
    assert!(s.crowd.minds.iter().all(|m| !astray(&s.streets, m.at)), "nobody flees into the road");
    s.run(40.0);
    let calm = s.crowd.minds.iter().filter(|m| m.doing.rank() == 0).count();
    assert!(calm > 68, "{calm} are calm again");
}

/// The shooting goes on for a minute: nobody within 48 m goes about their business, stays to chat or strolls in. Then they come back.
#[test]
fn while_the_shooting_lasts_everybody_keeps_away() {
    let mut s = Sim::new();
    let at = Vec2::new(35.0, 8.0);
    s.player.at = at;
    s.fill(80);
    s.run(5.0);
    let calm = |s: &Sim, reach: f32| s.crowd.minds.iter().filter(|m| m.at.distance(at) < reach && m.doing.at_ease()).count();
    let before = calm(&s, 48.0);
    assert!(before > 8, "{before}");
    let mut left = 0;
    for i in 0..60 {
        // Two who shoot at each other.
        s.alarm(Fright::Shot, at + Vec2::X * (i % 2) as f32 * 15.0, None);
        for _ in 0..30 {
            s.step(1.0 / 30.0);
            assert!(s.crowd.minds.iter().all(|m| !astray(&s.streets, m.at)), "somebody runs in the road");
            let here = s.crowd.minds.iter().find(|m| i > 0 && m.at.distance(at) < 48.0 && m.doing.at_ease());
            assert!(here.is_none(), "{:?} at {:?} after {i} s", here.unwrap().doing, here.unwrap().at);
        }
        left = s.crowd.minds.iter().filter(|m| m.at.distance(at) < 30.0).count();
    }
    note(format!("{before} calm people near before the shots, {left} within 30 m after a minute of them"));
    assert!(left * 3 <= before, "{left} of {before} are still near");
    s.run(15.0);
    assert_eq!(calm(&s, 48.0), 0, "back too soon");
    s.run(75.0);
    assert!(calm(&s, 48.0) > 3 && calm(&s, 999.0) > 70, "{} came back, {} are calm", calm(&s, 48.0), calm(&s, 999.0));
}

/// Guns all round the player, and a shot every half second: whoever lies beside the player gets up and runs, between the guns.
#[test]
fn nobody_stays_in_everybodys_line_of_fire() {
    // Halfway along a pavement, and at a corner.
    for at in [Vec2::new(35.0, 8.0), Vec2::new(61.5, 8.5)] {
        let mut s = Sim::new();
        s.player.at = at;
        let folk: Vec<Id> = [-6.0, -4.5, -3.0, -1.5, 1.0, 2.0].map(|x| s.add(at + Vec2::X * x, |_| true, false)).into();
        s.run(1.0);
        for id in &folk {
            let m = s.crowd.get_mut(*id).unwrap();
            m.frighten(Reaction::Cower, at, &s.streets, s.now);
        }
        for i in 0..30 {
            s.alarm(Fright::Shot, at + Vec2::from_angle(i as f32 * 2.4) * 25.0, None);
            s.run(0.5);
            let near = s.crowd.minds.iter().filter(|m| m.at.distance(at) < 5.0).count();
            assert!(i < 16 || near == 0, "{near} people beside the player at {at} after {} s", i / 2);
        }
        assert!(s.crowd.minds.iter().all(|m| !astray(&s.streets, m.at)));
    }
}

#[test]
fn nobody_walks_into_a_roadblock() {
    let mut s = Sim::new();
    s.fill(80);
    let at = Vec2::new(70.0, 35.0);
    let near = |s: &Sim, reach: f32| s.crowd.minds.iter().filter(|m| m.at.distance(at) < reach).count();
    s.run(5.0);
    assert!(near(&s, 26.0) > 0);
    for i in 0..90 {
        s.crowd.trouble.note(s.now, at, BLOCK);
        s.run(1.0);
        assert!(i < 40 || near(&s, 25.0) == 0, "{} people after {i} s", near(&s, 25.0));
    }
    // They go about their day everywhere else.
    let calm = s.crowd.minds.iter().filter(|m| m.doing.at_ease()).count();
    assert!(calm > 60, "{calm}");
}

#[test]
fn trouble_is_a_short_list() {
    let mut t = Trouble::default();
    t.note(0.0, Vec2::ZERO, SHOT);
    t.note(1.0, Vec2::X * 8.0, SHOT);
    assert_eq!(t.places.len(), 1);
    assert!(t.around(Vec2::X * 49.0, 0.0).is_some() && t.around(Vec2::X * 60.0, 0.0).is_none() && t.around(Vec2::X * 60.0, 20.0).is_some());
    // Past it on both sides, but through the middle.
    let (a, b) = (Vec2::new(-80.0, 10.0), Vec2::new(80.0, 10.0));
    assert!(t.bars(a, b).is_some() && t.bars(a, Vec2::new(-60.0, 90.0)).is_none());
    for i in 0..100 {
        t.note(2.0 + f64::from(i), Vec2::Y * 60.0 * i as f32, SHOT);
    }
    assert!(t.places.len() <= 16 && t.around(Vec2::Y * 60.0 * 99.0, 0.0).is_some());
    t.step(500.0);
    assert!(t.places.is_empty());
}

#[test]
fn a_drawn_weapon_is_noticed_once() {
    let mut s = Sim::new();
    let id = s.sort(Vec2::new(30.0, -8.5), Sort::Commuter);
    s.player = Player { at: Vec2::new(24.0, -8.5), on_foot: true, armed: true, ..s.player };
    s.run(1.0);
    assert!(matches!(s.doing(id), Doing::BackOff(_)), "{:?}", s.doing(id));
    let behind_the_house = s.sort(Vec2::new(30.0, 78.5), Sort::Shopper);
    s.run(4.5);
    assert!(s.at(id).x > 32.0, "backs away: {}", s.at(id));
    assert!(!s.doing(id).busy(), "walks on: {:?}", s.doing(id));
    assert!(!s.doing(behind_the_house).busy());
}

#[test]
fn a_witness_calls_after_a_while_and_can_be_stopped() {
    let mut s = Sim::new();
    s.player = Player { at: Vec2::new(20.0, -8.5), on_foot: true, ..s.player };
    let willing = |m: &Mind| m.sort == Sort::Shopper && Luck(m.luck.0).unit() < 0.9;
    let id = s.add(Vec2::new(34.0, -8.5), willing, false);
    s.crime(HERO, None, s.player.at, false);
    s.run(1.0);
    assert!(s.deeds.iter().all(|d| !matches!(d, Deed::Phones { .. })), "nobody phones at once");
    s.run(3.0);
    let call = s.deeds.iter().find_map(|d| if let Deed::Phones { who, seconds, .. } = d { Some((*who, *seconds)) } else { None });
    let (who, seconds) = call.expect("a call");
    assert_eq!(who, id);
    assert!((5.0..8.5).contains(&seconds), "{seconds}");
    assert_eq!(s.crowd.caller_near(s.at(id), 4.0), Some(id));
    s.aim_at(id);
    s.run(0.2);
    assert!(s.deeds.contains(&Deed::HangsUp { who: id }));
    assert!(matches!(s.doing(id), Doing::Flee(_) | Doing::HandsUp(_)));
}

#[test]
fn nobody_calls_about_what_nobody_saw() {
    let mut s = Sim::new();
    // The house stands between.
    for x in [30.0, 35.0, 40.0] {
        s.sort(Vec2::new(x, 61.5), Sort::Shopper);
    }
    s.crime(HERO, None, Vec2::new(35.0, 8.5), false);
    assert!(s.crowd.minds.iter().all(|m| m.call.is_none()));
    // Out in the open two call, not three.
    for x in [20.0, 25.0, 27.0, 30.0, 32.0, 40.0, 45.0, 48.0] {
        s.sort(Vec2::new(x, 9.5), Sort::Shopper);
    }
    s.crime(HERO, None, Vec2::new(35.0, 11.5), false);
    assert_eq!(s.crowd.minds.iter().filter(|m| m.call.is_some()).count(), 2);
}

#[test]
fn held_up_people_pay_or_fight() {
    let mut s = Sim::new();
    let id = s.sort(Vec2::new(30.0, -8.5), Sort::Commuter);
    for _ in 0..90 {
        s.aim_at(id);
        s.step(1.0 / 30.0);
    }
    assert!(s.deeds.iter().any(|d| matches!(d, Deed::Robbed { by: HERO, .. })), "{:?}", s.deeds);
    let cash: i64 = s.deeds.iter().map(|d| if let Deed::Drops { amount, .. } = d { *amount } else { 0 }).sum();
    assert!((20..90).contains(&cash), "{cash}");
    assert!(matches!(s.doing(id), Doing::Flee(_)));

    // Nobody has more to give a second time, and a bold one swings at a pistol.
    let mut s = Sim::new();
    let id = s.sort(Vec2::new(30.0, -8.5), Sort::Regular);
    s.run(0.2);
    for _ in 0..90 {
        s.aim_at(id);
        s.step(1.0 / 30.0);
    }
    assert_eq!(s.doing(id), Doing::Fight(HERO));
    s.player.aim = None;
    s.run(3.0);
    assert!(s.deeds.iter().any(|d| matches!(d, Deed::Attack { whom: HERO, .. })));
    assert!(!s.deeds.iter().any(|d| matches!(d, Deed::Drops { .. })));
}

#[test]
fn muggers_rob_the_player_and_lose_it_again() {
    let mut s = Sim::new();
    s.player = Player { at: Vec2::new(40.0, -8.5), on_foot: true, cash: 500, ..s.player };
    let id = s.add(Vec2::new(26.0, -8.5), |_| true, true);
    let mut taken = 0;
    // He makes up his mind now and then; the player just stands there.
    for _ in 0..240 {
        s.crowd.get_mut(id).unwrap().ready_at = s.crowd.get(id).unwrap().ready_at.min(s.now + 1.0);
        s.run(0.5);
        taken = s.deeds.iter().map(|d| if let Deed::Takes { amount, .. } = d { *amount } else { 0 }).sum();
        if taken > 0 {
            break;
        }
    }
    assert!((30..=120).contains(&taken), "{taken}, {:?} at {}", s.doing(id), s.at(id));
    assert!(s.deeds.contains(&Deed::Says { who: id, line: Speech::Demand }) && s.deeds.contains(&Deed::Arms { who: id }));
    s.crowd.died(s.now, &s.streets, id, true);
    assert!(s.crowd.deeds.iter().any(|d| matches!(d, Deed::Drops { amount, .. } if *amount > taken)));
}

#[test]
fn muggers_rob_passers_by_but_not_beside_a_policeman() {
    let rob = |officer: bool| {
        let mut s = Sim::new();
        s.player.at = Vec2::new(35.0, -60.0);
        s.sort(Vec2::new(40.0, -8.5), Sort::Shopper);
        let id = s.add(Vec2::new(30.0, -8.5), |_| true, true);
        s.crowd.get_mut(id).unwrap().ready_at = 0.0;
        if officer {
            s.player = Player { at: Vec2::new(35.0, -12.0), on_foot: true, ..s.player };
        }
        let near = |s: &mut Sim| {
            for _ in 0..600 {
                if officer {
                    // The hero wears a badge for once.
                    s.now += 1.0 / 30.0;
                    let cop = [Someone { id: HERO, at: s.player.at, kind: Kind::Officer, ..Default::default() }];
                    let lamps = vec![None; s.streets.crossings.len()];
                    let scene = Scene {
                        now: s.now,
                        hour: 12.0,
                        rain: 0.0,
                        solids: &s.solids,
                        cars: &[],
                        others: &cop,
                        player: Player::default(),
                        lamps: &lamps,
                    };
                    s.crowd.step(&scene, &s.streets);
                    s.deeds.append(&mut s.crowd.deeds);
                } else {
                    s.step(1.0 / 30.0);
                }
            }
        };
        near(&mut s);
        s.deeds.iter().any(|d| matches!(d, Deed::Robbed { by, .. } if *by == id))
    };
    assert!(rob(false));
    assert!(!rob(true));
}

#[test]
fn people_jump_aside_for_a_car() {
    let mut s = Sim::new();
    let id = s.sort(Vec2::new(30.0, 2.0), Sort::Commuter);
    s.cars.push(Car { id: 77, at: Vec2::new(12.0, 1.8), way: Vec2::X, velocity: Vec2::X * 12.0, half: Vec2::new(0.9, 2.2) });
    let mut gap = f32::MAX;
    for _ in 0..90 {
        s.step(1.0 / 30.0);
        gap = gap.min(s.cars[0].gap(s.at(id)));
    }
    assert!(gap > 0.1, "the car came within {gap} m");
}

#[test]
fn fewer_at_night_and_in_rain() {
    assert!(out_walking(12.0, 0.0) > 0.98);
    assert!((0..24).all(|h| out_walking(h as f32, 0.0) >= out_walking(2.0, 0.0) - 0.05));
    assert!(out_walking(2.0, 0.0) < 0.45 && out_walking(12.0, 1.0) < 0.8);
    let (streets, _) = town();
    assert_eq!(wanted(&streets, Vec2::ZERO, 12.0, 0.0), FULL as usize);
    let mut sorts = [0; 4];
    (0..4000).for_each(|seed| sorts[Sort::of(seed) as usize] += 1);
    assert!(sorts.iter().zip([1400, 800, 800, 1000]).all(|(&n, want): (&i32, i32)| (n - want).abs() < 150), "{sorts:?}");
}

#[test]
fn people_come_and_go_unseen() {
    let mut s = Sim::new();
    s.player = Player { at: Vec2::new(70.0, 8.5), on_foot: true, ..s.player };
    let eye = Eye { at: Vec3::new(66.0, 2.0, 8.5), forward: Vec3::X };
    let mut population = Population::new(5);
    let mut step = |s: &mut Sim| {
        let scene = Scene { now: s.now, hour: s.hour, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
        let births = population.step(&mut s.crowd, &scene, &s.streets, &eye);
        for b in &births {
            let id = s.now.to_bits() ^ u64::from(b.seed);
            s.crowd.add(Mind::new(id, b.seed, b.criminal, b.at, b.y, b.link, s.now));
        }
        births
    };
    // At once when the city opens, later only where nobody looks.
    for _ in 0..60 {
        step(&mut s);
        s.now += 1.0 / 30.0;
    }
    let full = s.crowd.minds.len();
    assert!(full > 70, "{full}");
    let ids: Vec<Id> = s.crowd.minds.iter().map(|m| m.id).collect();
    ids[..40].iter().for_each(|&id| drop(s.crowd.remove(id)));
    let mut born = 0;
    for _ in 0..40 {
        for b in step(&mut s) {
            born += 1;
            assert!(eye.misses(&s.solids, b.at, b.y) && b.at.distance(s.player.at) >= 30.0, "{b:?}");
        }
        s.now += 0.5;
    }
    assert!(born > 5, "{born}");
    s.hour = 3.0;
    for _ in 0..40 {
        step(&mut s);
        s.now += 0.5;
    }
    assert!(s.crowd.minds.len() < full * 3 / 4, "{} at night, {full} by day", s.crowd.minds.len());
}

/// Newcomers appear outside of a fight, there are fewer of them, and the street fills again bit by bit.
#[test]
fn the_street_empties_and_fills_again() {
    let mut s = Sim::new();
    let at = Vec2::new(70.0, 8.5);
    s.player = Player { at, on_foot: true, ..s.player };
    let eye = Eye { at: Vec3::new(66.0, 2.0, 8.5), forward: Vec3::X };
    let mut population = Population::new(5);
    let mut step = |s: &mut Sim, dt: f64| {
        s.now += dt;
        s.crowd.trouble.step(s.now);
        let scene = Scene { now: s.now, hour: 12.0, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
        for b in population.step(&mut s.crowd, &scene, &s.streets, &eye) {
            assert!(s.crowd.trouble.around(b.at, 10.0).is_none(), "somebody appears at {} in a fight", b.at);
            let id = s.now.to_bits() ^ u64::from(b.seed);
            s.crowd.add(Mind::new(id, b.seed, b.criminal, b.at, b.y, b.link, s.now));
        }
    };
    s.crowd.trouble.note(s.now, at, SHOT);
    (0..60).for_each(|_| step(&mut s, 1.0 / 30.0));
    let few = s.crowd.minds.len();
    (0..64).for_each(|_| step(&mut s, 0.5));
    let soon = s.crowd.minds.len();
    (0..180).for_each(|_| step(&mut s, 0.5));
    let late = s.crowd.minds.len();
    note(format!("{few} people round a fight, {soon} nine seconds after it, {late} at last"));
    assert!((5..60).contains(&few) && soon < 80 && late > 75 && late > few + 20, "{few}, {soon}, {late}");
}

#[test]
fn cash_waits_for_the_player() {
    let mut piles = Piles::default();
    piles.drop(0.0, Vec3::ZERO, 40, 1);
    piles.drop(0.0, Vec3::X * 9.0, 25, 2);
    assert_eq!(piles.step(1.0, Some(Vec3::Z * 3.0)), (0, vec![]));
    assert_eq!(piles.step(1.0, Some(Vec3::Z * 0.5)), (40, vec![1]));
    assert_eq!(piles.step(36.0, None), (0, vec![2]));
}

/// 150 minds have a budget of 1 ms a frame. The best of a few runs, as the machine is shared.
#[test]
fn a_full_street_is_cheap() {
    let mut s = Sim::new();
    s.fill(150);
    s.run(1.0);
    let best = (0..6)
        .map(|_| {
            let start = Instant::now();
            s.run(1.0);
            start.elapsed().as_secs_f64() * 1000.0 / 30.0
        })
        .fold(f64::MAX, f64::min);
    note(format!("150 minds: {best:.3} ms a frame at 30 frames a second"));
    assert!(best < 1.0, "{best:.3} ms a frame");
}

/// The real city, where it has been fetched.
#[test]
fn the_real_city() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/imported/city-export");
    if !folder.exists() {
        return note("no city export here: skipped".into());
    }
    let city = oc_city::export::City::read(&folder).unwrap();
    let solids = World::from_city(&city);
    let streets = Streets::read(&folder, &city, &solids).unwrap();
    note(format!("{} links, {} crossings, {} benches", streets.links.len(), streets.crossings.len(), streets.benches.len()));
    assert!(streets.links.len() > 2000 && streets.benches.len() > 40);
    let at = Vec2::new(city.spawn[0], city.spawn[2]);
    let mut s = Sim { streets, solids, ..Sim::new() };
    s.player.at = at;
    let eye = Eye { at: Vec3::new(at.x, 2.0, at.y), forward: Vec3::X };
    let mut population = Population::new(5);
    let (mut astray_for, mut stuck, mut inside) = (0, 0, 0);
    for frame in 0..1800 {
        s.step(1.0 / 15.0);
        let scene = Scene { now: s.now, hour: 12.0, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
        for b in population.step(&mut s.crowd, &scene, &s.streets, &eye) {
            s.crowd.add(Mind::new(1000 + frame * 100 + u64::from(b.seed % 100), b.seed, false, b.at, b.y, b.link, s.now));
        }
        for m in &s.crowd.minds {
            astray_for += u32::from(astray(&s.streets, m.at));
            inside += u32::from(m.orders.seat.is_none() && in_solid(&s.solids, m.at, m.y));
            if m.stuck == 5 {
                stuck += 1;
                note(format!("stuck at {:?} on {:?} {:?}", m.at, s.streets.link(m.link), m.doing));
            }
        }
    }
    note(format!("{} people; frames in the road {astray_for}, stuck {stuck}, inside {inside}", s.crowd.minds.len()));
    assert!(s.crowd.minds.len() > 80);
    assert!(astray_for < 200 && stuck < 200);
}
