use crate::{
    crowd::{Crowd, Seen},
    lights::{Car, Lamp, may_cross, own_cycle},
    mind::*,
    population::{Birth, Eye, FULL, LEVELS, Piles, Population, wanted},
    streets::*,
    temper::*,
    thief::{Prize, Thefts, gets_out},
    trouble::{AIMED, BLOCK, IMPACT, MOST, SHOT, Trouble},
    witness,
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
    // A bus stop on another one: walls at the back and at both ends.
    let stop = Vec3::new(110.0, 1.2, 61.3);
    boxes.push(Obb::new(stop - Vec3::Z * 0.9, Vec3::new(4.2, 2.4, 0.08), 0.0, 0.0, Solid::Solid));
    for side in [-2.1, 2.1] {
        boxes.push(Obb::new(stop + Vec3::new(side, 0.0, -0.17), Vec3::new(0.08, 2.4, 1.45), 0.0, 0.0, Solid::Solid));
    }
    let mut streets = Streets::build(nodes, &lines, roads.collect(), &signals);
    streets.benches.push(Bench { at: Vec2::new(35.0, 8.75), y: 0.0, front: Vec2::Y });
    let solids = World::from_boxes(boxes);
    streets.shelters.push(Shelter::new(Vec2::new(stop.x, stop.z), Vec2::Y, 0.0, &solids));
    // Room for a musician in front of a house.
    streets.stages.extend(streets.stage(Vec2::new(105.0, 8.5), 0.0, &solids, &[]));
    (streets, solids)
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
    rain: f32,
    cars: Vec<Car>,
    player: Player,
    lamps: Vec<Option<[Lamp; 2]>>,
    deeds: Vec<Deed>,
}
impl Sim {
    fn new() -> Sim {
        let (streets, solids) = town();
        let player = Player { id: HERO, at: Vec2::new(35.0, -9.0), on_foot: false, ..Default::default() };
        Sim {
            streets,
            solids,
            crowd: Crowd::default(),
            now: 0.0,
            hour: 12.0,
            rain: 0.0,
            cars: vec![],
            player,
            lamps: vec![],
            deeds: vec![],
        }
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
    /// Turns them to face `toward`: the witness rule needs the deed in their view.
    fn face(&mut self, id: Id, toward: Vec2) {
        let m = self.crowd.get_mut(id).unwrap();
        m.facing = (toward - m.at).normalize_or_zero();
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
            rain: self.rain,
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
        self.crowd.crime(
            self.now,
            &self.solids,
            &Seen { number: 1, by, victim, at, y: 0.0, grave: 5, talk: 3.6, loud, trifle: false, span: 1.0, need: 0.3, unaimed: false },
        );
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

/// A driver who left the car in the middle of the road, on the far side of it.
#[test]
fn somebody_in_the_road_walks_round_the_car_beside_them() {
    for x in [34.2, 35.6] {
        let mut s = Sim::new();
        let car = Car { id: 77, at: Vec2::new(35.0, 3.0), way: Vec2::X, velocity: Vec2::ZERO, half: Vec2::new(1.0, 2.1), roof: 1.5 };
        s.cars.push(car);
        let id = s.add(Vec2::new(x, 1.6), |_| true, false);
        for _ in 0..240 {
            s.step(1.0 / 30.0);
            // Core keeps people outside the metal.
            let m = s.crowd.get_mut(id).unwrap();
            let out = m.at - m.at.clamp(car.at - Vec2::new(2.1, 1.0), car.at + Vec2::new(2.1, 1.0));
            if out.length() < RADIUS {
                m.at += out.normalize_or(Vec2::NEG_Y) * (RADIUS - out.length());
            }
        }
        assert!(!s.streets.on_road(s.at(id), 0.0), "from {x}: still at {}", s.at(id));
    }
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
            roof: 1.5,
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
    // A mask makes them wary; nobody runs.
    assert_eq!([r(Sort::Shopper, Mask, 5.0), r(Sort::Regular, Mask, 5.0), r(Sort::Shopper, Mask, 9.5)], [BackOff, Look, Ignore]);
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

/// Somebody who cowers beside the player keeps everybody else from shooting.
#[test]
fn whoever_cowers_beside_the_player_gets_out_of_the_way() {
    let mut s = Sim::new();
    let at = Vec2::new(35.0, 8.0);
    s.player.at = at;
    let id = s.add(at + Vec2::X * 3.0, |_| true, false);
    s.alarm(Fright::Shot, at, None);
    s.crowd.get_mut(id).unwrap().start(Doing::Cower, s.now, 5.0);
    s.run(3.5);
    assert!(s.at(id).distance(at) > 8.0, "{:?} at {}", s.doing(id), s.at(id));

    // At the end of a pavement there is only open ground.
    let line = Line { a: 0, b: 1, kind: LineKind::Pavement, width: 4.0, id: "end".into() };
    let streets = Streets::build(vec![Vec2::ZERO, Vec2::X * 20.0], &[line], vec![], &[]);
    let mut s = Sim { streets, solids: World::from_boxes(vec![]), ..Sim::new() };
    let at = Vec2::X * 10.0;
    s.player.at = at;
    let id = s.add(Vec2::X * 17.0, |_| true, false);
    s.alarm(Fright::Shot, at, None);
    s.crowd.get_mut(id).unwrap().start(Doing::Cower, s.now, 5.0);
    s.run(5.0);
    assert!(s.at(id).distance(at) > 14.0, "{:?} at {}", s.doing(id), s.at(id));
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
    assert!(t.places.len() <= MOST);
    let open: Vec<_> = (0..100).filter(|&i| t.around(Vec2::Y * 60.0 * i as f32, 0.0).is_none()).collect();
    assert!(open.is_empty(), "forgotten while they last: {open:?}");
    t.step(500.0);
    assert!(t.places.is_empty());
    // A small one that is over sooner goes with the big one round it; one that lasts longer stays.
    t.note(500.0, Vec2::X * 20.0, AIMED);
    t.note(500.0, Vec2::ZERO, SHOT);
    assert_eq!(t.places.len(), 1);
    t.note(520.0, Vec2::X * 20.0, IMPACT);
    t.note(521.0, Vec2::X * -20.0, AIMED);
    assert_eq!(t.places.len(), 2, "{:?}", t.places);
}

#[test]
fn a_drawn_weapon_is_noticed_once() {
    let mut s = Sim::new();
    let id = s.sort(Vec2::new(30.0, -8.5), Sort::Commuter);
    s.player = Player { at: Vec2::new(24.0, -8.5), on_foot: true, armed: true, ..s.player };
    s.face(id, s.player.at);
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
    s.face(id, s.player.at);
    s.crime(HERO, None, s.player.at, false);
    s.run(1.0);
    assert!(s.deeds.iter().all(|d| !matches!(d, Deed::Phones { .. })), "nobody phones at once");
    s.run(3.0);
    let call = s.deeds.iter().find_map(|d| if let Deed::Phones { who, seconds, .. } = d { Some((*who, *seconds)) } else { None });
    let (who, seconds) = call.expect("a call");
    assert_eq!(who, id);
    assert!((5.0..8.5).contains(&seconds), "{seconds}");
    assert_eq!(s.crowd.caller_near(s.at(id), 0.0, 4.0), Some(id));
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
        let id = s.sort(Vec2::new(x, 9.5), Sort::Shopper);
        s.face(id, Vec2::new(35.0, 11.5));
    }
    s.crime(HERO, None, Vec2::new(35.0, 11.5), false);
    assert_eq!(s.crowd.minds.iter().filter(|m| m.call.is_some()).count(), 2);
}

/// The same street, a bicycle and a car: whoever stands far off tells of the car only.
#[test]
fn few_people_call_about_a_bicycle() {
    let (mut near, mut far, mut cars) = (0, 0, 0);
    for seed in 0..40 {
        for (x, trifle, calls) in [(43.0, true, &mut near), (52.0, true, &mut far), (43.0, false, &mut cars)] {
            let mut s = Sim::new();
            let id = s.add(Vec2::new(x, 9.5), |m| m.sort == Sort::Shopper, false);
            s.crowd.get_mut(id).unwrap().luck = Luck(seed * 977 + 5);
            let at = Vec2::new(35.0, 11.5);
            s.face(id, at);
            let theft = Seen {
                number: 1,
                by: HERO,
                victim: None,
                at,
                y: 0.0,
                grave: 2,
                talk: 3.4,
                loud: false,
                trifle,
                span: 1.0,
                need: 0.3,
                unaimed: false,
            };
            s.crowd.crime(s.now, &s.solids, &theft);
            *calls += s.crowd.minds.iter().filter(|m| m.call.is_some()).count();
        }
    }
    assert_eq!(far, 0);
    assert!((8..=30).contains(&near) && cars > near, "{near} near, {cars} for a car");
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
    s.cars.push(Car { id: 77, at: Vec2::new(12.0, 1.8), way: Vec2::X, velocity: Vec2::X * 12.0, half: Vec2::new(0.9, 2.2), roof: 1.5 });
    let mut gap = f32::MAX;
    for _ in 0..90 {
        s.step(1.0 / 30.0);
        gap = gap.min(s.cars[0].gap(s.at(id)));
    }
    assert!(gap > 0.1, "the car came within {gap} m");
}

#[test]
fn who_is_in_front_of_a_horn_steps_aside_and_others_stay() {
    // A car on the pavement: two before it, then one across the road, one behind it and one far ahead.
    let car = (Vec2::new(18.0, 8.5), Vec2::X);
    let mut s = Sim::new();
    let places = [Vec2::new(27.0, 9.1), Vec2::new(30.0, 7.9), Vec2::new(27.0, -8.5), Vec2::new(13.0, 8.5), Vec2::new(45.0, 8.5)];
    let ids = places.map(|at| s.sort(at, Sort::Regular));
    s.crowd.honked(s.now, &s.streets, car.0, car.1);
    let steps = ids.map(|id| matches!(s.doing(id), Doing::BackOff(_)));
    assert_eq!(steps, [true, true, false, false, false]);
    let says = |s: &Sim| s.crowd.deeds.iter().filter(|d| matches!(d, Deed::Says { line: Speech::Honked(_), .. })).count();
    assert_eq!(says(&s), 1, "one of them says something");
    // Again at once: nobody begins anew, and nobody repeats themselves.
    s.crowd.honked(s.now + 0.5, &s.streets, car.0, car.1);
    assert_eq!(says(&s), 1);
    s.run(1.8);
    let (a, b) = (s.at(ids[0]), s.at(ids[1]));
    assert!(a.y > 9.7 && b.y < 7.3, "each to their own side: {a} {b}");
}

#[test]
fn who_stands_at_a_tight_cable_steps_aside_and_others_stay() {
    // Along the pavement: two at the cable, one across the road, one beyond its end.
    let (from, to) = (Vec2::new(20.0, 8.5), Vec2::new(31.0, 8.5));
    let mut s = Sim::new();
    let places = [Vec2::new(24.0, 8.9), Vec2::new(28.0, 8.1), Vec2::new(24.0, -8.5), Vec2::new(35.0, 8.5)];
    let ids = places.map(|at| s.sort(at, Sort::Regular));
    let steps = |s: &Sim| ids.map(|id| matches!(s.doing(id), Doing::BackOff(_)));
    s.crowd.step_aside(s.now, &s.streets, from, to, 6.0);
    assert_eq!(steps(&s), [false; 4], "it hangs on a bridge");
    s.crowd.step_aside(s.now, &s.streets, from, to, 0.5);
    assert_eq!(steps(&s), [true, true, false, false]);
    s.run(1.8);
    let (a, b) = (s.at(ids[0]), s.at(ids[1]));
    assert!(a.y > 9.6 && b.y < 7.4, "each to their own side: {a} {b}");
}

#[test]
fn who_stands_in_the_road_walks_off_it_at_a_horn() {
    let mut s = Sim::new();
    let id = s.sort(Vec2::new(30.0, 1.0), Sort::Regular);
    let now = s.now;
    s.crowd.get_mut(id).unwrap().start(Doing::Look(Vec2::new(18.0, 0.0)), now, 60.0);
    s.crowd.honked(now, &s.streets, Vec2::new(18.0, 0.0), Vec2::X);
    assert_eq!(s.doing(id), Doing::Walk);
    s.run(4.0);
    assert!(!s.streets.on_road(s.at(id), 0.0), "still at {}", s.at(id));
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

/// A lower quality takes people away behind the player's back only, and a higher one brings them the same way.
#[test]
fn the_quality_changes_the_crowd_unseen() {
    let mut s = Sim::new();
    s.player = Player { at: Vec2::new(70.0, 8.5), on_foot: true, ..s.player };
    let eye = Eye { at: Vec3::new(66.0, 2.0, 8.5), forward: Vec3::X };
    let mut population = Population::new(5);
    let mut run = |s: &mut Sim, full: f32, steps: u32, dt: f64, watched: bool| {
        population.full = full;
        for _ in 0..steps {
            let before: Vec<(Id, Vec2, f32)> = s.crowd.minds.iter().map(|m| (m.id, m.at, m.y)).collect();
            let scene =
                Scene { now: s.now, hour: 12.0, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
            for b in population.step(&mut s.crowd, &scene, &s.streets, &eye) {
                assert!(!watched || eye.misses(&s.solids, b.at, b.y), "{b:?} comes in sight");
                let id = s.now.to_bits() ^ u64::from(b.seed);
                s.crowd.add(Mind::new(id, b.seed, b.criminal, b.at, b.y, b.link, s.now));
            }
            for (id, at, y) in before {
                let far = at.distance(s.player.at) > 40.0;
                assert!(s.crowd.has(id) || far && eye.misses(&s.solids, at, y), "somebody at {at} goes in sight");
            }
            s.now += dt;
        }
        s.crowd.minds.iter().filter(|m| !m.criminal && m.at.distance(s.player.at) <= 110.0).count()
    };
    let usual = run(&mut s, FULL, 60, 1.0 / 30.0, false);
    let low = run(&mut s, LEVELS[0], 60, 0.5, true);
    let high = run(&mut s, LEVELS[2], 120, 0.5, true);
    note(format!("{usual} people, {low} in low and {high} in high quality"));
    assert!(usual > 75 && low as f32 <= LEVELS[0] * 1.1 + 1.0 && low > 40 && high > usual, "{usual}, {low}, {high}");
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
    let near = |s: &Sim| s.crowd.minds.iter().filter(|m| m.at.distance(at) <= 110.0).count();
    let few = near(&s);
    (0..64).for_each(|_| step(&mut s, 0.5));
    let soon = near(&s);
    (0..180).for_each(|_| step(&mut s, 0.5));
    let late = near(&s);
    note(format!("{few} people round a fight, {soon} nine seconds after it, {late} at last"));
    assert!((5..60).contains(&few) && soon < 80 && late > 75 && late > few + 20, "{few}, {soon}, {late}");
}

/// The far band: thinner than the near street, nobody beyond where they go, and nobody springs up in sight.
#[test]
fn people_are_thinly_about_far_off() {
    let mut s = Sim::new();
    let at = Vec2::new(70.0, 8.5);
    s.player = Player { at, on_foot: true, ..s.player };
    let eye = Eye { at: Vec3::new(66.0, 2.0, 8.5), forward: Vec3::X };
    let mut population = Population::new(5);
    let mut far_born = 0;
    for turn in 0..300 {
        s.now += if turn < 60 { 1.0 / 30.0 } else { 0.5 };
        let scene = Scene { now: s.now, hour: 12.0, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
        for b in population.step(&mut s.crowd, &scene, &s.streets, &eye) {
            if turn >= 60 {
                assert!(eye.misses(&s.solids, b.at, b.y), "{b:?} comes in sight");
                far_born += usize::from(b.at.distance(at) > 110.0);
            }
            let id = s.now.to_bits() ^ u64::from(b.seed);
            s.crowd.add(Mind::new(id, b.seed, b.criminal, b.at, b.y, b.link, s.now));
        }
    }
    let count = |from: f32, to: f32| s.crowd.minds.iter().filter(|m| !m.criminal && (from..to).contains(&m.at.distance(at))).count();
    let (near, far, beyond) = (count(0.0, 110.0), count(110.0, 215.0), count(240.0, f32::MAX));
    note(format!("{near} near, {far} far, {far_born} born there"));
    assert!(near > 75 && far > 10 && far < near && beyond == 0, "{near} near, {far} far, {beyond} beyond");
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
    let folder = oc_city::export::folder();
    if !folder.exists() {
        return note("no city export here: skipped".into());
    }
    let city = oc_city::export::City::read(&folder).unwrap();
    let solids = World::from_city(&city);
    let streets = Streets::read(&folder, &city, &solids).unwrap();
    note(format!("{} links, {} crossings, {} benches", streets.links.len(), streets.crossings.len(), streets.benches.len()));
    let roomy = streets.shelters.iter().filter(|s| s.places.len() > 4 && streets.on_road(s.at + s.front * 4.0, 0.0)).count();
    assert!(roomy >= 15, "{roomy} of {} bus stops can be used", streets.shelters.len());
    assert!(streets.links.len() > 2000 && streets.benches.len() > 40);
    for stage in &streets.stages {
        note(format!("a musician at {} looks {}, {} listeners", stage.at, stage.front, stage.places.len()));
    }
    assert_eq!(streets.stages.len(), 3);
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

fn line(a: usize, b: usize, kind: LineKind) -> Line {
    Line { a, b, kind, width: 3.0, id: format!("{a}-{b}") }
}

/// A park beside a pavement, with a wall behind it.
#[test]
fn a_path_joins_the_pavement_where_nothing_is_in_the_way() {
    use oc_city::fill::{Kind, Walk};
    let walk = Walk {
        kind: Kind::Park,
        places: vec![[50.0, 10.0], [50.0, 3.0], [50.0, 17.0]],
        ways: vec![(0, 1), (0, 2)],
        mouths: vec![(1, [0.0, -1.0]), (2, [0.0, 1.0])],
    };
    let ground = || {
        (
            vec![Vec2::ZERO, Vec2::new(100.0, 0.0), Vec2::new(0.0, 20.0), Vec2::new(100.0, 20.0)],
            vec![line(0, 1, LineKind::Pavement), line(2, 3, LineKind::Pavement)],
        )
    };
    // The straight way is shut too, so one goes a little aside.
    let free = |a: Vec2, b: Vec2| a.y.max(b.y) < 18.0 && b.x != 50.0;
    let (mut nodes, mut lines) = ground();
    tie(&mut nodes, &mut lines, &walk, &free);
    let streets = Streets::build(nodes, &lines, vec![], &[]);
    // The first pavement is in two parts now, and between them the path goes off; nothing leads to the wall.
    let corner = streets.nodes.iter().position(|n| *n == Vec2::new(51.0, 0.0)).unwrap();
    let to: Vec<Vec2> = streets.out[corner].iter().map(|l| streets.link(*l).b).collect();
    assert_eq!(to, [Vec2::ZERO, Vec2::new(100.0, 0.0), Vec2::new(50.0, 3.0)]);
    assert!(!streets.links.iter().any(|l| l.a.y > 16.0 && l.a.y < 18.0), "a path ends at the wall");
    assert_eq!(streets.nearest(Vec2::new(50.0, 9.0)).unwrap().2, 0.0);
    // Without any way in there is no path at all.
    let (mut nodes, mut lines) = ground();
    tie(&mut nodes, &mut lines, &walk, &|_, _| false);
    assert_eq!((nodes.len(), lines.len()), (4, 2));
}

/// In the real city people walk through a new park, none of them gets stuck there, and its benches are for sitting on.
#[test]
fn people_walk_through_the_new_parks() {
    use oc_city::fill::{self, Kind};
    let folder = oc_city::export::folder();
    if !folder.exists() {
        return note("no city export here: skipped".into());
    }
    let city = oc_city::export::City::read(&folder).unwrap();
    let solids = World::from_city(&city);
    let streets = Streets::read(&folder, &city, &solids).unwrap();
    let inside = |r: [f32; 4], p: Vec2| p.x > r[0] && p.x < r[2] && p.y > r[1] && p.y < r[3];
    let parks: Vec<[f32; 4]> =
        fill::lots().iter().filter(|l| matches!(l.kind, Kind::Park | Kind::Garden | Kind::Grove)).map(|l| l.rect()).collect();
    let reached = parks.iter().filter(|r| streets.links.iter().any(|l| inside(**r, l.point(l.length / 2.0, 0.0)))).count();
    let near = |b: &&Bench| streets.nearest(b.at).is_some_and(|n| n.2 < 4.0);
    let benches = streets.benches.iter().filter(|b| parks.iter().any(|r| inside(*r, b.at))).filter(near).count();
    note(format!("{reached} of {} parks have a way in, {benches} benches", parks.len()));
    assert!(reached >= 25 && benches >= 25, "{reached} parks, {benches} benches");
    // At every metre of a path there is a free place for somebody.
    for (id, l) in streets.links.iter().enumerate().step_by(2) {
        if !parks.iter().any(|r| inside(*r, l.point(l.length / 2.0, 0.0))) {
            continue;
        }
        for along in 0..=l.length as i32 {
            let side = streets.clear_side(&solids, id as u32, along as f32, 0.0);
            assert!(!in_solid(&solids, l.point(along as f32, side), 0.0), "no way past {}", l.point(along as f32, side));
        }
    }
    let park = [16.0, 455.0, 76.0, 495.0];
    let mut s = Sim { streets, solids, ..Sim::new() };
    // Beside it, so that nobody is kept from being born there.
    s.player.at = Vec2::new(46.0, 440.0);
    let eye = Eye { at: Vec3::new(46.0, 2.0, 440.0), forward: Vec3::NEG_Z };
    let mut population = Population::new(5);
    let (mut visitors, mut sat, mut stuck) = (std::collections::HashSet::new(), 0, 0);
    for frame in 0..2700 {
        s.step(1.0 / 15.0);
        let scene = Scene { now: s.now, hour: 12.0, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
        for b in population.step(&mut s.crowd, &scene, &s.streets, &eye) {
            s.crowd.add(Mind::new(1000 + frame * 100 + u64::from(b.seed % 100), b.seed, false, b.at, b.y, b.link, s.now));
        }
        for m in s.crowd.minds.iter().filter(|m| inside(park, m.at)) {
            visitors.insert(m.id);
            sat += u32::from(matches!(m.doing, Doing::Sit { .. }));
            stuck += u32::from(m.stuck == 5);
        }
    }
    note(format!("{} people in the park, {sat} frames on its benches, stuck {stuck}", visitors.len()));
    assert!(visitors.len() >= 3 && stuck < 100, "{} people, stuck {stuck}", visitors.len());
}

// ---- small life ---------------------------------------------------------------------------------------------------------------

#[test]
fn others_join_two_who_talk() {
    let mut s = Sim::new();
    s.player.at = Vec2::new(30.0, -9.0);
    let ids: Vec<Id> = [30.0, 31.2, 32.5, 28.5].map(|x| s.sort(Vec2::new(x, -8.5), Sort::Commuter)).into();
    s.step(0.03);
    for (who, doing) in ids.iter().zip([Doing::Talk(ids[1]), Doing::Talk(ids[0]), Doing::Idle, Doing::Idle]) {
        s.crowd.get_mut(*who).unwrap().start(doing, s.now, 40.0);
    }
    s.run(12.0);
    let circle: Vec<Vec2> = s.crowd.minds.iter().filter(|m| matches!(m.doing, Doing::Talk(_))).map(|m| m.at).collect();
    assert!(circle.len() >= 3, "{} talk", circle.len());
    for (i, a) in circle.iter().enumerate() {
        assert!(circle[..i].iter().all(|b| (0.6..3.2).contains(&a.distance(*b))), "{circle:?}");
    }
    // One gets a fright, and it is over for them all.
    s.crowd.get_mut(ids[0]).unwrap().start(Doing::Walk, s.now, 0.0);
    s.run(0.5);
    assert!(!s.crowd.minds.iter().any(|m| m.doing == Doing::Talk(ids[0])));
}

#[test]
fn people_stand_under_a_roof_in_the_rain_and_wait_for_the_bus() {
    let mut s = Sim::new();
    let at = Vec2::new(110.0, 61.3);
    s.player.at = at;
    let under = |s: &Sim| s.crowd.minds.iter().filter(|m| matches!(m.doing, Doing::Shelter { .. }) && m.at.distance(at) < 2.3).count();
    s.rain = 1.0;
    let folk = [90.0, 92.0, 95.0, 98.0, 121.0, 124.0, 127.0, 129.0].map(|x| s.sort(Vec2::new(x, 61.5), Sort::Regular));
    let mut most = 0;
    for _ in 0..120 {
        s.run(0.25);
        most = most.max(under(&s));
        for id in folk {
            assert!(depth(&s.solids, s.at(id), 0.0) < 0.05, "{:?} in the wall at {}", s.doing(id), s.at(id));
        }
    }
    assert!(most >= 3, "only {most} came in out of the rain");
    let dry = under(&s);
    s.run(40.0);
    assert!(under(&s) >= dry, "somebody walks out into the rain");
    s.rain = 0.0;
    s.run(100.0);
    assert!(under(&s) <= 3, "{} still wait", under(&s));
    // On a dry day some wait for the bus. When somebody shoots there they run.
    s.fill(70);
    most = 0;
    for _ in 0..240 {
        s.run(0.5);
        most = most.max(under(&s));
        if most >= 2 {
            break;
        }
    }
    assert!(most >= 1, "nobody waits for the bus");
    s.alarm(Fright::Shot, at + Vec2::Y * 9.0, None);
    s.run(3.0);
    assert_eq!(s.crowd.minds.iter().filter(|m| matches!(m.doing, Doing::Shelter { .. })).count(), 0);
}

#[test]
fn joggers_run_by_day_and_do_not_stop_to_chat() {
    let mut s = Sim::new();
    let id = s.sort(Vec2::new(20.0, -8.5), Sort::Student);
    s.crowd.get_mut(id).unwrap().jogs = true;
    let (mut way, mut moving, mut last) = (0.0, 0, s.at(id));
    for _ in 0..1200 {
        s.step(1.0 / 20.0);
        let doing = s.doing(id);
        assert!(matches!(doing, Doing::Walk | Doing::Wait), "{doing:?}");
        if doing == Doing::Walk {
            (way, moving) = (way + s.at(id).distance(last), moving + 1);
        }
        last = s.at(id);
    }
    let speed = way / (moving as f32 / 20.0);
    assert!((2.0..3.3).contains(&speed), "{speed} m/s");
    assert!(jogging("suburb", 8.0, 0.0) > jogging("downtown", 8.0, 0.0));
    assert_eq!((jogging("suburb", 2.0, 0.0), jogging("suburb", 8.0, 1.0)), (0.0, 0.0));
}

#[test]
fn some_film_an_accident_and_nobody_films_a_gunfight() {
    for shots in [false, true] {
        let mut s = Sim::new();
        let at = Vec2::new(35.0, 1.0);
        for i in 0..12 {
            let id = s.sort(Vec2::new(18.0 + i as f32 * 3.0, 9.8), Sort::Student);
            s.face(id, at);
        }
        if shots {
            s.crowd.trouble.note(s.now, at, SHOT);
        }
        s.alarm(Fright::Crash, at, None);
        s.run(7.0);
        let film: Vec<&Mind> = s.crowd.minds.iter().filter(|m| m.orders.pose == Pose::Film).collect();
        assert!(if shots { film.is_empty() } else { (3..=6).contains(&film.len()) }, "{} film", film.len());
        assert!(film.iter().all(|m| m.at.distance(at) < 14.0 && !s.streets.on_road(m.at, 0.0)));
        assert_eq!(s.deeds.iter().any(|d| matches!(d, Deed::Says { line: Speech::Films(_), .. })), !shots);
        s.run(28.0);
        assert!(!s.crowd.minds.iter().any(|m| matches!(m.doing, Doing::Film(_))));
    }
}

#[test]
fn whoever_is_pushed_answers() {
    // Runs into them once and stops.
    fn push(s: &mut Sim, id: Id, speed: f32) {
        s.player = Player { at: s.at(id) - Vec2::X * 0.7, velocity: Vec2::X * speed, on_foot: true, ..s.player };
        s.step(1.0 / 30.0);
        s.player.velocity = Vec2::ZERO;
    }
    let says = |s: &Sim, line: Speech| s.deeds.iter().any(|d| matches!(d, Deed::Says { line: l, .. } if *l == line));
    let mut s = Sim::new();
    let id = s.add(Vec2::new(30.0, -8.5), |m| m.sort == Sort::Regular && (0.4..0.6).contains(&m.nerve), false);
    s.run(0.3);
    push(&mut s, id, 1.9);
    assert!(s.deeds.is_empty(), "walking past is no push: {:?}", s.deeds);
    push(&mut s, id, 4.5);
    assert_eq!(s.doing(id), Doing::Speak(HERO));
    assert!(says(&s, Speech::Hey(s.crowd.get(id).unwrap().seed)));
    s.run(4.0);
    assert!(s.doing(id).at_ease(), "{:?}", s.doing(id));
    push(&mut s, id, 4.5);
    assert_eq!(s.doing(id), Doing::Fight(HERO));
    // He comes after the player, who gets away.
    let from = s.at(id);
    s.player.at += Vec2::X * 8.0;
    s.run(1.5);
    assert!(s.at(id).x > from.x + 3.0 && says(&s, Speech::ComeHere));
    s.player.at += Vec2::X * 14.0;
    s.run(0.3);
    assert!(says(&s, Speech::KeepRunning) && !matches!(s.doing(id), Doing::Fight(_)));

    let mut s = Sim::new();
    let id = s.sort(Vec2::new(30.0, -8.5), Sort::Shopper);
    s.run(0.3);
    push(&mut s, id, 4.5);
    assert!(matches!(s.doing(id), Doing::BackOff(_)), "{:?}", s.doing(id));
}

#[test]
fn the_player_can_stop_a_mugging_or_let_it_be() {
    // A robbery that has just begun, 6 m from the player.
    let robbery = || {
        let mut s = Sim::new();
        s.player = Player { at: Vec2::new(46.0, -8.5), on_foot: true, ..s.player };
        let victim = s.sort(Vec2::new(40.0, -8.5), Sort::Commuter);
        let mugger = s.add(Vec2::new(36.0, -8.5), |_| true, true);
        s.step(0.03);
        s.crowd.get_mut(mugger).unwrap().start(Doing::Stalk(victim), s.now, 18.0);
        for _ in 0..240 {
            s.step(1.0 / 30.0);
            if s.doing(victim) == Doing::HandsUp(mugger) {
                break;
            }
        }
        assert_eq!(s.doing(mugger), Doing::Rob(victim));
        assert!(s.deeds.contains(&Deed::Says { who: victim, line: Speech::Help }));
        assert_eq!(s.crowd.mugger_near(s.at(mugger), 0.0, 4.0), Some(mugger));
        s.run(3.0);
        (s, victim, mugger)
    };
    let reward =
        |s: &Sim| s.crowd.deeds.iter().chain(&s.deeds).find_map(|d| if let Deed::Rewards { amount } = d { Some(*amount) } else { None });
    for fists in [false, true] {
        let (mut s, victim, mugger) = robbery();
        if fists {
            s.crowd.hurt(s.now, &s.streets, mugger, Some(HERO), false);
        } else {
            s.crowd.step_in(s.now, &s.streets, &s.player, mugger);
        }
        assert!((10..60).contains(&reward(&s).unwrap_or(0)), "{:?}", reward(&s));
        assert_eq!(s.doing(victim), Doing::Speak(HERO));
        assert!(matches!(s.doing(mugger), Doing::Fight(HERO) | Doing::Flee(_)), "{:?}", s.doing(mugger));
        assert_eq!(s.crowd.get(mugger).unwrap().loot, 0);
        assert!(s.crowd.caught(s.now, Some(mugger)) && !s.crowd.caught(s.now, Some(victim)));
    }
    let (mut s, victim, mugger) = robbery();
    s.run(5.0);
    assert!(reward(&s).is_none() && s.crowd.get(mugger).unwrap().loot > 0);
    assert!(matches!(s.doing(victim), Doing::Flee(_)), "{:?}", s.doing(victim));
}

#[test]
fn other_people_at_other_hours_and_places() {
    let mut population = Population::new(3);
    let mut share = |who: Sort, district: &str, hour: f32| {
        (0..1500).filter(|_| Sort::of(population.somebody(district, hour)) == who).count() as f32 / 1500.0
    };
    assert!(share(Sort::Shopper, "downtown", 13.0) > 3.0 * share(Sort::Shopper, "downtown", 1.0));
    assert!(share(Sort::Commuter, "downtown", 8.0) > 1.3 * share(Sort::Commuter, "midrise", 13.0));
    assert!(share(Sort::Regular, "corridor", 13.0) > 1.3 * share(Sort::Regular, "downtown", 13.0));
}

#[test]
fn people_stop_to_listen_to_a_musician() {
    let mut s = Sim::new();
    let stage = s.streets.stages[0].clone();
    s.player.at = stage.at + Vec2::X * 12.0;
    let id = s.sort(stage.at, Sort::Student);
    s.crowd.get_mut(id).unwrap().plays = Some(0);
    s.fill(70);
    let listeners = |s: &Sim| {
        let near = |m: &&Mind| matches!(m.doing, Doing::Band { place: 1.., .. }) && m.at.distance(stage.at) < 3.5;
        s.crowd.minds.iter().filter(near).count()
    };
    let mut most = 0;
    for _ in 0..240 {
        s.run(0.5);
        most = most.max(listeners(&s));
        if most >= 2 {
            break;
        }
    }
    assert!((2..=5).contains(&most), "{most} listen");
    let m = s.crowd.get(id).unwrap();
    assert!(m.orders.pose == Pose::Play && m.at.distance(stage.at) < 0.6, "{:?} at {}", m.doing, m.at);
    // He gets a fright and is back when it is over. Rain ends it.
    s.crowd.get_mut(id).unwrap().start(Doing::Look(stage.at + Vec2::X), s.now, 2.0);
    s.run(4.0);
    assert_eq!(s.doing(id), Doing::Band { stage: 0, place: 0 });
    s.rain = 1.0;
    s.run(1.0);
    assert!(!s.crowd.minds.iter().any(|m| matches!(m.doing, Doing::Band { .. })) && s.crowd.get(id).unwrap().plays.is_none());
}

#[test]
fn one_musician_comes_by_day_when_it_is_dry() {
    let mut s = Sim::new();
    let stage = s.streets.stages[0].clone();
    s.player = Player { at: stage.at - Vec2::X * 40.0, on_foot: true, ..s.player };
    let eye = Eye { at: Vec3::new(s.player.at.x, 2.0, s.player.at.y), forward: -Vec3::X };
    let come = |hour: f32, rain: f32| {
        let mut population = Population::new(5);
        let mut crowd = Crowd::default();
        let mut players = 0;
        for i in 0..300 {
            let now = f64::from(i) * 0.5;
            let scene = Scene { now, hour, rain, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
            for b in population.step(&mut crowd, &scene, &s.streets, &eye) {
                players += u32::from(b.plays.is_some());
                let mut mind = Mind::new(crowd.minds.len() as Id + 1, b.seed, b.criminal, b.at, b.y, b.link, now);
                mind.plays = b.plays;
                crowd.add(mind);
            }
        }
        players
    };
    assert_eq!((come(12.0, 0.0), come(3.0, 0.0), come(12.0, 1.0)), (1, 0, 0));
}

#[test]
fn some_open_an_umbrella_and_nobody_flees_with_it() {
    let mut s = Sim::new();
    s.fill(100);
    s.run(0.5);
    let open = |s: &Sim| s.crowd.minds.iter().filter(|m| m.under_umbrella()).count();
    assert_eq!(open(&s), 0);
    s.rain = 0.22;
    s.run(0.5);
    let few = open(&s);
    s.rain = 1.0;
    s.run(0.5);
    let many = open(&s);
    assert!(few > 5 && few < many && (25..55).contains(&many), "{few}, then {many} of 100");
    for x in [0.0, 70.0, 140.0] {
        s.alarm(Fright::Shot, Vec2::new(x, 70.0), None);
        s.run(0.4);
    }
    let flee = s.crowd.minds.iter().filter(|m| matches!(m.doing, Doing::Flee(_)));
    assert!(flee.clone().count() > 5 && flee.clone().all(|m| !m.under_umbrella()));
    s.rain = 0.0;
    s.run(0.5);
    assert_eq!(open(&s), 0);
}

#[test]
fn some_eat_on_a_bench_at_noon() {
    let eats = |hour: f32, seconds: i32| {
        let mut s = Sim { hour, ..Sim::new() };
        s.fill(90);
        (0..seconds).any(|_| {
            s.run(1.0);
            s.crowd.minds.iter().any(|m| m.eats && m.orders.pose == Pose::Sit)
        })
    };
    assert!(eats(12.5, 300) && !eats(15.0, 60));
}

#[test]
fn the_player_can_talk_overhear_and_be_noticed() {
    use crate::meet::How;
    let mut s = Sim::new();
    let ids: Vec<Id> = [30.0, 31.2, 40.0].map(|x| s.sort(Vec2::new(x, -8.5), Sort::Commuter)).into();
    s.player = Player { at: Vec2::new(30.0, -10.0), on_foot: true, ..s.player };
    s.step(0.03);
    for (who, with) in [(ids[0], ids[1]), (ids[1], ids[0])] {
        s.crowd.get_mut(who).unwrap().start(Doing::Talk(with), s.now, 40.0);
    }
    let near = s.crowd.nearby(&s.player, Vec2::Y, &s.streets);
    assert_eq!(near.facing.map(|m| m.id), Some(ids[0]));
    assert_eq!(near.pair.map(|(a, b)| (a.id, b.id)), Some((ids[0], ids[1])));
    assert_eq!((near.listens, near.ahead), (None, None));
    // Not behind the player's back, and not from a car.
    assert_eq!(s.crowd.nearby(&s.player, -Vec2::Y, &s.streets).facing, None);
    let driving = Player { on_foot: false, ..s.player };
    assert_eq!(s.crowd.nearby(&driving, Vec2::Y, &s.streets), Default::default());

    // One turns to the player and stands; then goes on.
    let hero = (HERO, s.player.at);
    s.crowd.treat(s.now, &s.streets, hero, ids[0], How::Listen(20.0));
    s.run(2.0);
    assert_eq!(s.crowd.nearby(&s.player, Vec2::Y, &s.streets).listens, Some(ids[0]));
    // Sirens go by, and they go on listening.
    for _ in 0..20 {
        s.alarm(Fright::Siren, s.player.at + Vec2::X * 20.0, None);
        s.run(0.4);
    }
    assert_eq!(s.doing(ids[0]), Doing::Speak(HERO));
    s.crowd.treat(s.now, &s.streets, hero, ids[0], How::Leave);
    assert_eq!(s.doing(ids[0]), Doing::Walk);
    // Rude words have their price, but not for somebody who is running already.
    s.crowd.treat(s.now, &s.streets, hero, ids[0], How::ComeAt);
    assert_eq!(s.doing(ids[0]), Doing::Fight(HERO));
    s.crowd.treat(s.now, &s.streets, hero, ids[0], How::Leave);
    assert_eq!(s.doing(ids[0]), Doing::Fight(HERO));

    // Somebody who walks, with the player two metres behind at the same pace.
    let m = s.crowd.get_mut(ids[2]).unwrap();
    m.start(Doing::Walk, s.now, 0.0);
    m.velocity = Vec2::X * 1.3;
    let at = m.at;
    let behind = Player { at: at - Vec2::X * 2.0, velocity: Vec2::X * 1.3, ..s.player };
    assert_eq!(s.crowd.nearby(&behind, Vec2::X, &s.streets).ahead.map(|m| m.id), Some(ids[2]));
    let stands = Player { velocity: Vec2::ZERO, ..behind };
    assert_eq!(s.crowd.nearby(&stands, Vec2::X, &s.streets).ahead, None);
}

// ---- car thieves --------------------------------------------------------------------------------------------------------------

const TAKEN: Id = 700;

/// The player is in a car down the street, a thief on the pavement, and a car beside it.
fn thief_and_car(z: f32) -> (Sim, Thefts, Id) {
    let mut s = Sim::new();
    s.player.at = Vec2::new(70.0, -8.5);
    let id = s.add(Vec2::new(30.0, -8.5), |_| true, true);
    s.cars.push(Car { id: TAKEN, at: Vec2::new(34.0, z), way: Vec2::X, velocity: Vec2::ZERO, half: Vec2::new(0.9, 2.2), roof: 1.5 });
    let mut t = Thefts::new(5);
    t.soon();
    (s, t, id)
}
fn thieving(s: &mut Sim, t: &mut Thefts, quiet: bool, driven: bool, seconds: f32) -> Vec<Birth> {
    let mut births = vec![];
    for _ in 0..(seconds * 30.0) as i32 {
        s.step(1.0 / 30.0);
        let scene = Scene {
            now: s.now,
            hour: s.hour,
            rain: s.rain,
            solids: &s.solids,
            cars: &s.cars,
            others: &[],
            player: s.player,
            lamps: &s.lamps,
        };
        let prizes = || -> Vec<Prize> { s.cars.iter().map(|&car| Prize { car, driven }).collect() };
        births.extend(t.step(&mut s.crowd, &scene, &s.streets, &Eye::default(), quiet, &prizes));
    }
    births
}

#[test]
fn a_thief_looks_round_before_taking_a_parked_car() {
    let (mut s, mut t, id) = thief_and_car(-4.9);
    thieving(&mut s, &mut t, true, false, 0.5);
    assert_eq!((s.doing(id), t.thief()), (Doing::Breaks(TAKEN), Some(id)));
    let mut stood = 0.0;
    for _ in 0..200 {
        thieving(&mut s, &mut t, true, false, 0.1);
        if s.doing(id) != Doing::Breaks(TAKEN) {
            break;
        }
        stood += if s.crowd.get(id).unwrap().at_lock() { 0.1 } else { 0.0 };
    }
    assert_eq!(s.doing(id), Doing::GetsIn(TAKEN), "at {}", s.at(id));
    assert!((3.0..5.0).contains(&stood) && s.cars[0].gap(s.at(id)) < 1.2, "{stood} s, at {}", s.at(id));
    thieving(&mut s, &mut t, true, false, 0.1);
    assert!(s.deeds.contains(&Deed::TakesCar { who: id, car: TAKEN }));
    // Nobody lets them in: they run, and it is quiet for a while.
    thieving(&mut s, &mut t, true, false, 9.5);
    assert!(matches!(s.doing(id), Doing::Flee(_)) && t.thief().is_none(), "{:?}", s.doing(id));
}

#[test]
fn no_car_is_stolen_while_the_player_has_other_things_to_do_or_there_is_trouble() {
    let (mut s, mut t, id) = thief_and_car(-4.9);
    thieving(&mut s, &mut t, false, false, 3.0);
    assert_eq!(t.thief(), None);
    t.soon();
    thieving(&mut s, &mut t, true, false, 0.2);
    assert_eq!(t.thief(), Some(id));
    thieving(&mut s, &mut t, false, false, 0.2);
    assert!(t.thief().is_none() && !matches!(s.doing(id), Doing::Breaks(_)));

    let (mut s, mut t, _) = thief_and_car(-4.9);
    s.crowd.trouble.note(s.now, Vec2::new(40.0, -8.5), SHOT);
    thieving(&mut s, &mut t, true, false, 3.0);
    assert_eq!(t.thief(), None);
}

#[test]
fn nobody_steals_a_car_that_cannot_get_out_of_its_row() {
    // Along +x, 4.4 m long, with one before and one behind it that have the same length.
    let car =
        |id: u64, x: f32, z: f32| Car { id, at: Vec2::new(x, z), way: Vec2::X, velocity: Vec2::ZERO, half: Vec2::new(0.9, 2.2), roof: 1.5 };
    let row = |before: f32, behind: f32| [car(1, 0.0, 0.0), car(2, 4.4 + before, 0.1), car(3, -4.4 - behind, -0.1)];
    for (before, behind, out) in [(0.8, 0.8, true), (0.2, 1.5, true), (1.5, 0.2, true), (0.6, 0.6, false), (0.2, 0.9, false)] {
        let row = row(before, behind);
        assert_eq!(gets_out(&row[0], &row), out, "{before} m before and {behind} m behind");
    }
    // One in the lane beside it is in nobody's way for long.
    assert!(gets_out(&car(1, 0.0, 0.0), &[car(2, 0.0, 3.0), car(3, 4.5, 0.0)]));
}

#[test]
fn a_thief_walks_round_a_flower_box_and_leaves_a_car_alone_that_is_behind_a_long_one() {
    let low = |at: Vec2, size: Vec2| Obb::new(Vec3::new(at.x, 0.3, at.y), Vec3::new(size.x, 0.6, size.y), 0.0, 0.0, Solid::Solid);
    let (mut s, mut t, id) = thief_and_car(-4.9);
    // Right on the straight line to the door.
    s.solids.add([low(Vec2::new(32.0, -7.4), Vec2::ONE)]);
    for _ in 0..150 {
        thieving(&mut s, &mut t, true, false, 0.1);
        if s.doing(id) == Doing::GetsIn(TAKEN) {
            break;
        }
    }
    assert_eq!(s.doing(id), Doing::GetsIn(TAKEN), "at {}, {}", s.at(id), t.tells(s.now));

    let (mut s, mut t, _) = thief_and_car(-4.9);
    s.solids.add([low(Vec2::new(34.0, -7.2), Vec2::new(8.0, 0.6))]);
    thieving(&mut s, &mut t, true, false, 3.0);
    assert_eq!(t.thief(), None);
    assert!(t.tells(s.now).starts_with("nobody who can walk to a car; looked 2 times"), "{}", t.tells(s.now));
}

#[test]
fn a_driver_in_a_queue_is_told_to_get_out() {
    let (mut s, mut t, id) = thief_and_car(-3.0);
    t.jacks = true;
    s.cars[0].at.x = 31.0;
    thieving(&mut s, &mut t, true, true, 0.3);
    assert_eq!(s.doing(id), Doing::GetsIn(TAKEN));
    assert!(s.deeds.contains(&Deed::TakesCar { who: id, car: TAKEN }));
    assert!(s.deeds.contains(&Deed::Says { who: id, line: Speech::OutOfTheCar }));
}

#[test]
fn a_player_who_steps_in_saves_the_car_and_its_owner_is_grateful() {
    let (mut s, mut t, id) = thief_and_car(-4.9);
    for _ in 0..150 {
        thieving(&mut s, &mut t, true, false, 0.1);
        if s.crowd.get(id).unwrap().at_lock() {
            break;
        }
    }
    s.player = Player { at: s.at(id) - Vec2::X * 2.0, on_foot: true, ..s.player };
    thieving(&mut s, &mut t, true, false, 0.1);
    assert_eq!(s.crowd.mugger_near(s.player.at, s.player.y, 4.0), Some(id));
    s.crowd.step_in(s.now, &s.streets, &s.player, id);
    let paid = s.crowd.deeds.iter().filter(|d| matches!(d, Deed::Rewards { amount } if *amount > 0)).count();
    assert!(paid == 1 && matches!(s.doing(id), Doing::Flee(_) | Doing::Fight(HERO)), "{paid}, {:?}", s.doing(id));
    assert_eq!(s.crowd.mugger_near(s.player.at, s.player.y, 4.0), None);
}

#[test]
fn a_thief_comes_round_the_corner_when_none_is_in_the_street() {
    let (mut s, mut t, id) = thief_and_car(-4.9);
    s.crowd.remove(id);
    s.player.at.x = 75.0;
    let births = thieving(&mut s, &mut t, true, false, 20.0);
    assert_eq!(births.len(), 1, "{births:?}");
    let b = births[0].clone();
    assert!(
        b.criminal && !s.streets.on_road(b.at, 0.0) && b.at.distance(s.cars[0].at) < 22.0 && b.at.distance(s.player.at) >= 30.0,
        "{b:?}"
    );
}

#[test]
fn cars_are_stolen_seldom() {
    let mut s = Sim::new();
    let mut t = Thefts::new(9);
    let mut times: Vec<f64> = vec![];
    for second in 0..3600 {
        let now = f64::from(second);
        let scene = Scene { now, hour: 12.0, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
        let asked = std::cell::Cell::new(false);
        let prizes = || -> Vec<Prize> {
            asked.set(true);
            vec![]
        };
        t.step(&mut s.crowd, &scene, &s.streets, &Eye::default(), true, &prizes);
        if asked.get() {
            times.push(now);
            t.done(now);
        }
    }
    assert!(times[0] >= 120.0 && (5..=13).contains(&times.len()), "{times:?}");
    assert!(times.windows(2).all(|w| w[1] - w[0] >= 299.0), "{times:?}");
}

/// An open boot is part of the car behind it, an open door on its own side, and the other sides stay where they were.
#[cfg(feature = "game")]
#[test]
fn open_doors_make_a_car_larger_on_their_side() {
    let car = Car { id: 1, at: Vec2::new(10.0, 20.0), way: Vec2::Y, velocity: Vec2::ZERO, half: Vec2::new(0.9, 2.2), roof: 1.5 };
    let r = right(Vec2::Y);
    let (behind, ahead) = (car.at - Vec2::Y * 2.7, car.at + Vec2::Y * 2.7);
    let open = car.opened(crate::wants::Opened { right: 0.8, left: 0.0, behind: 0.7 });
    assert!(car.gap(behind) > 0.4 && open.gap(behind) < 0.0);
    assert!((open.gap(ahead) - car.gap(ahead)).abs() < 1e-4);
    assert!(open.gap(car.at + r * 1.5) < 0.0 && (open.gap(car.at - r * 1.5) - 0.6).abs() < 1e-4);
}

/// Hands the street the same visitors each time it asks; counts the times it is asked for a way on.
#[derive(Default)]
struct Fake {
    visitors: Vec<crate::population::Visitor>,
    way: Option<crate::population::Visitor>,
    asked: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}
impl crate::population::Feed for Fake {
    /// Each visitor is handed out once: a resident who has gone in is not asked for again.
    fn visitors(&mut self, _: &Streets, _: Vec2, _: u32, _: f32) -> Vec<crate::population::Visitor> {
        std::mem::take(&mut self.visitors)
    }
    fn way_on(&mut self, _: &Streets, _: u32, _: Vec2, _: u32, _: f32) -> Option<crate::population::Visitor> {
        self.asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.way.clone()
    }
}

fn visitor(number: u32, at: Vec2, route: Vec<u32>) -> crate::population::Visitor {
    crate::population::Visitor { number, seed: 9, at, route, door: None, yard: Vec::new(), glass: false, leaving: false }
}

/// A pavement point near the end of a link, out of sight of the eye, a few tens of metres from the player: (link, point, ground).
fn hidden_end(s: &Sim, eye: &Eye) -> Option<(u32, Vec2, f32)> {
    s.streets.links.iter().enumerate().step_by(2).find_map(|(i, l)| {
        let p = l.point((l.length - 1.5).max(0.0), 0.0);
        let y = s.solids.ground(p, 1.0, 0.0);
        let d = p.distance(s.player.at);
        (d > 35.0 && d < 90.0 && eye.misses(&s.solids, p, y)).then_some((i as u32, p, y))
    })
}

/// A link that starts where another ends, and is not its way back: two links of one walk.
fn two_links(s: &Sim) -> Option<(u32, u32)> {
    s.streets.links.iter().enumerate().find_map(|(i, l)| {
        let next =
            s.streets.links.iter().enumerate().find(|(j, m)| *j as u32 != (i as u32 ^ 1) && m.from == l.to && m.crossing.is_none())?;
        (l.crossing.is_none()).then_some((i as u32, next.0 as u32))
    })
}

fn town_sim() -> Sim {
    let mut s = Sim::new();
    s.player = Player { at: Vec2::new(70.0, 8.5), on_foot: true, ..s.player };
    s
}

/// Steps the crowd and the population together for `seconds`.
fn live(s: &mut Sim, population: &mut Population, eye: &Eye, seconds: f32) -> Vec<Birth> {
    live_with(s, population, eye, seconds, |_| {}).0
}

/// As [`live`], and `watch` sees the street after the crowd has moved and before the population has its say.
/// Also gives the ids of the visitors who came in.
fn live_with(s: &mut Sim, population: &mut Population, eye: &Eye, seconds: f32, mut watch: impl FnMut(&Sim)) -> (Vec<Birth>, Vec<u64>) {
    let mut born = Vec::new();
    let mut ids = Vec::new();
    for _ in 0..(seconds * 30.0) as i32 {
        s.step(1.0 / 30.0);
        watch(s);
        let scene = Scene { now: s.now, hour: 12.0, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
        let births = population.step(&mut s.crowd, &scene, &s.streets, eye);
        for b in &births {
            let id = s.now.to_bits() ^ u64::from(b.seed);
            let mut mind = Mind::new(id, b.seed, b.criminal, b.at, b.y, b.link, s.now);
            if let Some(v) = &b.visit {
                mind.route = v.route[1..].iter().copied().collect();
                population.arrived(id, v);
                ids.push(id);
            }
            s.crowd.add(mind);
        }
        born.extend(births);
    }
    (born, ids)
}

#[test]
fn visitors_come_in_unseen_on_their_way() {
    let mut s = town_sim();
    let eye = Eye { at: Vec3::new(66.0, 2.0, 8.5), forward: Vec3::X };
    let (link, at, _) = hidden_end(&s, &eye).expect("a pavement out of sight");
    let mut population = Population::new(5);
    population.day = 3;
    population.set_feed(Box::new(Fake { visitors: vec![visitor(7, at, vec![link])], ..Default::default() }));
    let scene = Scene { now: s.now, hour: 12.0, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
    let births = population.step(&mut s.crowd, &scene, &s.streets, &eye);
    let b = births.iter().find(|b| b.visit.as_ref().is_some_and(|v| v.number == 7)).expect("the visitor comes in");
    assert_eq!((b.link, b.at), (link, at));
}

#[test]
fn the_dead_do_not_come_back_and_are_kept_for_the_save() {
    let mut s = town_sim();
    let eye = Eye { at: Vec3::new(66.0, 2.0, 8.5), forward: Vec3::X };
    let (link, at, _) = hidden_end(&s, &eye).expect("a pavement out of sight");
    let mut population = Population::new(5);
    population.day = 3;
    population.restore_dead([7]);
    assert_eq!(population.dead(), vec![7]);
    population.set_feed(Box::new(Fake { visitors: vec![visitor(7, at, vec![link]), visitor(8, at, vec![link])], ..Default::default() }));
    let scene = Scene { now: s.now, hour: 12.0, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
    let births = population.step(&mut s.crowd, &scene, &s.streets, &eye);
    assert!(births.iter().all(|b| b.visit.as_ref().is_none_or(|v| v.number != 7)), "{births:?}");
    assert!(births.iter().any(|b| b.visit.as_ref().is_some_and(|v| v.number == 8)), "{births:?}");
}

#[test]
fn visitors_follow_every_link_of_their_route() {
    // The walker is the visitor: their own mind (by the seed of their birth), not anybody on the last link. The limit is the route
    // at 1.1 m/s plus 15 s for the crossing between the two links. Seed 4 is left out on purpose: at 29 s a mugger holds that walker
    // up, they fight, then flee off the route to another link (by design, crowd.rs HandsUp/Fight/Flee), then wait 33 s at a signal
    // (the lamp of that street shows clear or stop for 51 of each 58 s, lights.rs own_cycle) before walking on. It is not a walker that stands still.
    for seed in [1u64, 2, 3, 5, 6] {
        let mut s = town_sim();
        let eye = Eye { at: Vec3::new(66.0, 2.0, 8.5), forward: Vec3::X };
        let Some((first, second)) = two_links(&s) else { return };
        let (a, end) = (s.streets.link(first).a, s.streets.link(second).b);
        let route = s.streets.link(first).length + s.streets.link(second).length;
        let limit = route / 1.1 + 15.0;
        let mut population = Population::new(seed);
        population.day = 3;
        population.set_feed(Box::new(Fake { visitors: vec![visitor(7, a, vec![first, second])], ..Default::default() }));
        let mut mine = None;
        let mut arrived = false;
        for _ in 0..(limit * 30.0) as i32 {
            let births = live(&mut s, &mut population, &eye, 1.0 / 30.0);
            if mine.is_none() {
                mine = births.iter().find(|b| b.visit.as_ref().is_some_and(|v| v.number == 7)).map(|b| b.seed);
            }
            if let Some(k) = mine {
                arrived |= s.crowd.minds.iter().any(|m| m.seed == k && m.link == second && m.at.distance(end) < 2.5);
            }
            if arrived {
                break;
            }
        }
        assert!(arrived, "seed {seed}: the visitor did not reach the end of the {route:.0} m route within {limit:.0} s");
    }
}

#[test]
fn a_visitor_walks_to_the_door_and_is_gone_unseen() {
    let mut s = town_sim();
    let eye = Eye { at: Vec3::new(66.0, 2.0, 8.5), forward: Vec3::X };
    let (link, at, _) = hidden_end(&s, &eye).expect("a pavement out of sight");
    let end = s.streets.link(link).b;
    let mut population = Population::new(5);
    population.day = 3;
    // The door is at the end of the last link: outside and inside.
    let door = crate::population::Visitor { door: Some((end, end)), ..visitor(7, at, vec![link]) };
    population.set_feed(Box::new(Fake { visitors: vec![door], ..Default::default() }));
    let (_, ids) = live_with(&mut s, &mut population, &eye, 6.0, |_| {});
    assert_eq!(ids.len(), 1, "the visitor never came in");
    let still: Vec<_> = ids.iter().filter_map(|&id| s.crowd.get(id)).map(|m| m.at).collect();
    assert!(still.is_empty(), "the visitor is still in the street: {still:?}");
}

#[test]
fn a_visitor_at_a_house_without_a_door_stands_a_moment_then_goes() {
    let mut s = town_sim();
    let eye = Eye { at: Vec3::new(66.0, 2.0, 8.5), forward: Vec3::X };
    let (link, at, _) = hidden_end(&s, &eye).expect("a pavement out of sight");
    let mut population = Population::new(5);
    population.day = 3;
    population.set_feed(Box::new(Fake { visitors: vec![visitor(7, at, vec![link])], ..Default::default() }));
    let mut arrived_at = None;
    let (_, ids) = live_with(&mut s, &mut population, &eye, 10.0, |s| {
        if arrived_at.is_none() && s.crowd.minds.iter().any(|m| m.entry.as_ref().is_some_and(|e| e.done.is_some())) {
            arrived_at = Some(s.now);
        }
    });
    assert!(arrived_at.is_some(), "the visitor never got to the house");
    let still: Vec<_> = ids.iter().filter_map(|&id| s.crowd.get(id)).map(|m| m.entry.clone()).collect();
    assert!(still.is_empty(), "the visitor is still in the street: {still:?}");
}

#[test]
fn a_frightened_visitor_is_asked_the_way_on_once_calm() {
    let mut s = town_sim();
    let eye = Eye { at: Vec3::new(66.0, 2.0, 8.5), forward: Vec3::X };
    let (link, at, _) = hidden_end(&s, &eye).expect("a pavement out of sight");
    let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let way = Some(visitor(7, at, vec![link]));
    let mut population = Population::new(5);
    population.day = 3;
    population.set_feed(Box::new(Fake { visitors: vec![visitor(7, at, vec![link])], way, asked: asked.clone() }));
    let (_, ids) = live_with(&mut s, &mut population, &eye, 0.5, |_| {});
    let id = *ids.first().expect("the visitor came in");
    s.crowd.get_mut(id).expect("in the street").doing = Doing::Flee(at);
    live(&mut s, &mut population, &eye, 60.0);
    assert!(asked.load(std::sync::atomic::Ordering::SeqCst) > 0, "nobody asked the way on");
}

/// Hands the street two residents at a time, each on a pavement out of the eye's sight.
struct Spots {
    spots: Vec<(u32, Vec2)>,
    next: u32,
}
impl crate::population::Feed for Spots {
    fn visitors(&mut self, _: &Streets, _: Vec2, _: u32, _: f32) -> Vec<crate::population::Visitor> {
        (0..2)
            .map(|_| {
                let (link, at) = self.spots[self.next as usize % self.spots.len()];
                self.next += 1;
                crate::population::Visitor {
                    number: 100 + self.next,
                    seed: 9 + self.next,
                    at,
                    route: vec![link],
                    door: None,
                    yard: Vec::new(),
                    glass: false,
                    leaving: false,
                }
            })
            .collect()
    }
}

/// Every pavement point 25 to 100 m from the player that the eye cannot see: (link, point).
fn hidden_spots(s: &Sim, eye: &Eye) -> Vec<(u32, Vec2)> {
    s.streets
        .links
        .iter()
        .enumerate()
        .step_by(2)
        .filter_map(|(i, l)| {
            let p = l.point((l.length - 1.5).max(0.0), 0.0);
            let d = p.distance(s.player.at);
            (d > 25.0 && d < 100.0 && eye.misses(&s.solids, p, s.solids.ground(p, 1.0, 0.0))).then_some((i as u32, p))
        })
        .collect()
}

#[test]
fn no_resident_appears_or_vanishes_in_sight() {
    let mut s = town_sim();
    let eye = Eye { at: Vec3::new(66.0, 2.0, 8.5), forward: Vec3::X };
    let spots = hidden_spots(&s, &eye);
    assert!(spots.len() > 10, "too few hidden pavements: {}", spots.len());
    let mut population = Population::new(5);
    population.day = 3;
    population.set_feed(Box::new(Spots { spots, next: 0 }));

    let mut prev: std::collections::HashMap<u64, Vec2> = s.crowd.minds.iter().map(|m| (m.id, m.at)).collect();
    let (mut arrivals, mut gone, mut appeared) = (0usize, 0usize, 0usize);
    for _ in 0..(900.0 * 30.0) as i32 {
        s.step(1.0 / 30.0);
        let scene = Scene { now: s.now, hour: 12.0, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
        let births = population.step(&mut s.crowd, &scene, &s.streets, &eye);
        let mut born = std::collections::HashMap::new();
        for b in &births {
            let id = s.now.to_bits() ^ u64::from(b.seed);
            let mut mind = Mind::new(id, b.seed, b.criminal, b.at, b.y, b.link, s.now);
            if let Some(v) = &b.visit {
                mind.route = v.route[1..].iter().copied().collect();
                population.arrived(id, v);
                arrivals += 1;
            }
            born.insert(id, (b.at, b.y));
            s.crowd.add(mind);
        }
        let now: std::collections::HashMap<u64, Vec2> = s.crowd.minds.iter().map(|m| (m.id, m.at)).collect();
        // The first 1.5 s are the initial fill, which places strangers without the sight rule (see `Population::step`): the watch
        // begins when it is over. Tracking runs from the first frame, so that nobody is taken for new then.
        let watch = s.now >= 1.5;
        for (id, at) in &prev {
            if !now.contains_key(id) && watch {
                gone += 1;
                let y = s.solids.ground(*at, 1.0, 0.0);
                assert!(eye.misses(&s.solids, *at, y), "resident {id} vanished in sight at {at:?}");
            }
        }
        for id in now.keys().filter(|id| !prev.contains_key(id)) {
            if watch {
                appeared += 1;
                let (at, y) = *born.get(id).expect("a resident appeared that nobody was born");
                assert!(eye.misses(&s.solids, at, y), "resident {id} appeared in sight at {at:?}");
            }
        }
        prev = now;
    }
    println!("sight test: {arrivals} visitors came in, {appeared} appeared, {gone} vanished, all out of sight");
    // The street's room is full most of the time, so few visitors are let in; the rule is checked on every appearance and vanishing.
    assert!(appeared >= 100, "too few appearances to tell: {appeared}");
    assert!(arrivals >= 10, "too few visitors came in to tell: {arrivals}");
}

/// Two players 500 m apart: who a friend sees is not taken away, and the count still comes back under its cap.
#[test]
fn a_friend_keeps_whom_they_see_and_the_count_stays_down() {
    let mut s = Sim::new();
    let was = Vec2::new(70.0, 8.5);
    s.player = Player { at: was, on_foot: true, ..s.player };
    let friend = Vec3::new(was.x, 0.0, was.y);
    let mut population = Population::new(5);
    let step = |s: &mut Sim, population: &mut Population, dt: f64| {
        s.now += dt;
        let at = s.player.at;
        let eye = Eye { at: Vec3::new(at.x - 4.0, 2.0, at.y), forward: Vec3::X };
        let scene = Scene { now: s.now, hour: 12.0, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
        for b in population.step(&mut s.crowd, &scene, &s.streets, &eye) {
            let id = s.now.to_bits() ^ u64::from(b.seed);
            s.crowd.add(Mind::new(id, b.seed, b.criminal, b.at, b.y, b.link, s.now));
        }
    };
    (0..60).for_each(|_| step(&mut s, &mut population, 1.0 / 30.0));
    let near = |s: &Sim, at: Vec2| s.crowd.minds.iter().filter(|m| !m.criminal && m.at.distance(at) <= 110.0).count();
    let full = near(&s, was);
    assert!(full > 70, "{full}");
    // The friend stays; this player goes 500 m along.
    population.friends = vec![friend];
    s.player.at = was + Vec2::X * 500.0;
    // Watched: close by whatever stands between, or farther off with nothing between.
    let seen = |s: &Sim, m: &Mind| {
        let head = Vec3::new(m.at.x, m.y + 1.4, m.at.y);
        m.at.distance(was) < 90.0 || (m.at.distance(was) < 215.0 && s.solids.is_clear(friend + Vec3::Y * 1.6, head, |_| false))
    };
    let watched: Vec<Id> = s.crowd.minds.iter().filter(|m| seen(&s, m)).map(|m| m.id).collect();
    assert!(watched.len() > 10, "{}", watched.len());
    step(&mut s, &mut population, 0.5);
    assert!(watched.iter().all(|&id| s.crowd.has(id)), "somebody goes in front of the friend");
    (0..600).for_each(|_| step(&mut s, &mut population, 0.5));
    let cap = full + full / 10 + 1;
    let left = s.crowd.minds.iter().filter(|m| !m.criminal && m.at.distance(was) <= 250.0).count();
    let in_sight = s.crowd.minds.iter().filter(|m| !m.criminal && seen(&s, m)).count();
    note(format!("{} there, {left} left beside the friend ({in_sight} in sight), {} here", full, near(&s, s.player.at)));
    assert!(left <= in_sight + 2 && near(&s, s.player.at) <= cap, "{left} left, {in_sight} in sight, {} here", near(&s, s.player.at));
    // The friend goes too.
    population.friends = vec![Vec3::new(-2000.0, 0.0, 0.0)];
    (0..20).for_each(|_| step(&mut s, &mut population, 0.5));
    let total = s.crowd.minds.iter().filter(|m| !m.criminal).count();
    assert!(total <= cap, "{total} for a cap of {cap}");
}

#[test]
fn nobody_goes_near_a_friend_even_behind_a_wall() {
    let mut s = Sim::new();
    let friend = Vec3::new(70.0, 0.0, 8.5);
    s.player = Player { at: Vec2::new(70.0, 68.5), on_foot: true, ..s.player };
    // A wall between the friend's body and the two of them.
    s.solids = World::from_boxes(vec![Obb::new(Vec3::new(80.0, 3.0, 8.5), Vec3::new(1.0, 6.0, 20.0), 0.0, 0.0, Solid::Solid)]);
    let mut population = Population::new(5);
    population.friends = vec![friend];
    for (id, x) in [(1, 155.0), (2, 172.0)] {
        let mut stuck = Mind::new(id, 7, false, Vec2::new(x, 8.5), 0.0, 0, 0.0);
        stuck.stuck = 8;
        s.crowd.add(stuck);
    }
    // Nobody looks their way from here.
    let eye = Eye { at: Vec3::new(70.0, 2.0, 72.0), forward: Vec3::Z };
    let at = s.player.at;
    let player = Player { at, ..s.player };
    let scene = Scene { now: 1.0, hour: 12.0, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player, lamps: &[] };
    population.step(&mut s.crowd, &scene, &s.streets, &eye);
    assert!(s.crowd.has(1), "85 m from the friend, behind the wall: stays");
    assert!(!s.crowd.has(2), "102 m from the friend, behind the wall: goes");
    assert_eq!(population.told.len(), 1, "{:?}", population.told);
}

/// Two players 150 m apart, each with a street full round them: neither side piles up past the cap.
#[test]
fn two_players_150_m_apart_stay_under_the_cap() {
    let mut s = Sim::new();
    let was = Vec2::new(70.0, 8.5);
    s.player = Player { at: was, on_foot: true, ..s.player };
    let friend = Vec3::new(was.x, 0.0, was.y);
    let mut population = Population::new(5);
    let step = |s: &mut Sim, population: &mut Population, dt: f64| {
        s.now += dt;
        let at = s.player.at;
        let eye = Eye { at: Vec3::new(at.x - 4.0, 2.0, at.y), forward: Vec3::X };
        let scene = Scene { now: s.now, hour: 12.0, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
        for b in population.step(&mut s.crowd, &scene, &s.streets, &eye) {
            let id = s.now.to_bits() ^ u64::from(b.seed);
            s.crowd.add(Mind::new(id, b.seed, b.criminal, b.at, b.y, b.link, s.now));
        }
    };
    (0..60).for_each(|_| step(&mut s, &mut population, 1.0 / 30.0));
    let living = |s: &Sim| s.crowd.minds.iter().filter(|m| !m.criminal && !m.dead()).count();
    let full = living(&s);
    population.friends = vec![friend];
    s.player.at = was + Vec2::X * 150.0;
    let mut most = 0;
    for _ in 0..600 {
        step(&mut s, &mut population, 0.5);
        most = most.max(living(&s));
    }
    let cap = full + full / 10 + 1;
    let beside = s.crowd.minds.iter().filter(|m| !m.criminal && m.at.distance(was) < 90.0).count();
    note(format!("{full} alone, at most {most} with two, {beside} beside the friend"));
    // The friend's street is kept on top of this player's own, but it does not grow without end.
    assert!(most <= cap + cap / 4, "{most} for a cap of {cap}");
    assert!(living(&s) <= cap + beside, "{} with {beside} beside the friend, cap {cap}", living(&s));
}

/// The glass check: a point in the view, nearer than `FACES`, is seen whatever the solids say (a glass front would count as a wall in
/// the sweep); a point to the side or past `FACES` is not. `misses` still says true behind a solid wall in the view.
#[test]
fn glass_check_sees_the_view_and_misses_stay_for_walls() {
    use crate::population::{Eye, FACES};
    let wall = Obb::new(Vec3::new(0.0, 1.5, 5.0), Vec3::new(10.0, 3.0, 0.2), 0.0, 0.0, Solid::Solid);
    let solids = World::from_boxes(vec![wall]);
    let eye = Eye { at: Vec3::new(0.0, 2.3, 0.0), forward: Vec3::Z };
    // Ten metres ahead, behind the wall: faces, so a leaver is not born there.
    assert!(eye.faces(Vec2::new(0.0, 10.0)), "in the view");
    // To the side: not in the view.
    assert!(!eye.faces(Vec2::new(10.0, 0.0)), "to the side");
    // Past the reach of the view.
    assert!(!eye.faces(Vec2::new(0.0, FACES + 1.0)), "too far");
    // Ten metres ahead behind a solid wall: the sweep still hides it, so house births keep `misses`.
    assert!(eye.misses(&solids, Vec2::new(0.0, 10.0), 0.0), "a wall hides it");
    assert!(!eye.misses(&World::from_boxes(Vec::new()), Vec2::new(0.0, 10.0), 0.0), "nothing in the way: seen");
}

/// A house's wood door, shut, is solid: from the view a point just inside it is missed by the sweep, so a house leaver (no glass)
/// is not born in sight. Only glass leavers get [`Eye::faces`].
#[test]
fn a_shut_house_door_hides_its_inside_from_the_view() {
    use crate::population::Eye;
    let door = Obb::new(Vec3::new(0.0, 1.2, 5.0), Vec3::new(0.5, 1.2, 0.05), 0.0, 0.0, Solid::Solid);
    let solids = World::from_boxes(vec![door]);
    let eye = Eye { at: Vec3::new(0.0, 1.6, 0.0), forward: Vec3::Z };
    assert!(eye.misses(&solids, Vec2::new(0.0, 6.0), 0.0), "behind a shut door");
    assert!(!eye.misses(&World::from_boxes(Vec::new()), Vec2::new(0.0, 6.0), 0.0), "with no door in the way");
}

/// Two players of one group, 150 m apart: the master fills both streets and counts over both, a follower makes nobody, and nobody
/// springs up before a mate or goes near one.
#[test]
fn the_master_of_a_group_fills_for_all_of_it_and_a_follower_for_nobody() {
    for follows in [false, true] {
        let mut s = Sim::new();
        let was = Vec2::new(70.0, 8.5);
        s.player = Player { at: was, on_foot: true, ..s.player };
        let mate = Vec3::new(was.x + 150.0, 0.0, was.y);
        let there = Vec2::new(mate.x, mate.z);
        let mut population = Population::new(5);
        let mut before_the_mate = 0;
        let mut beside_him_gone = 0;
        let mut births_by_him = 0;
        let mut step = |s: &mut Sim, population: &mut Population, dt: f64| {
            s.now += dt;
            let at = s.player.at;
            let eye = Eye { at: Vec3::new(at.x - 4.0, 2.0, at.y), forward: Vec3::X };
            let scene =
                Scene { now: s.now, hour: 12.0, rain: 0.0, solids: &s.solids, cars: &[], others: &[], player: s.player, lamps: &[] };
            let near: Vec<Id> = s.crowd.minds.iter().filter(|m| m.at.distance(there) < 110.0).map(|m| m.id).collect();
            let births = population.step(&mut s.crowd, &scene, &s.streets, &eye);
            if !population.mates.is_empty() {
                beside_him_gone += near.iter().filter(|&&id| !s.crowd.has(id)).count();
            }
            for b in births {
                let head = Vec3::new(b.at.x, b.y + 1.4, b.at.y);
                let mut eyes = oc_contract::watchers(&population.mates, &population.looks, b.at);
                let sight = eyes.any(|eye| s.solids.is_clear(eye, head, |_| false));
                before_the_mate += usize::from(sight && !population.mates.is_empty());
                births_by_him +=
                    usize::from(!population.mates.is_empty() && b.at.distance(there) < 95.0 && b.at.distance(there) < b.at.distance(at));
                let id = s.now.to_bits() ^ u64::from(b.seed);
                s.crowd.add(Mind::new(id, b.seed, b.criminal, b.at, b.y, b.link, s.now));
            }
        };
        (0..60).for_each(|_| step(&mut s, &mut population, 1.0 / 30.0));
        let full = s.crowd.minds.iter().filter(|m| !m.criminal).count();
        // The mate looks to one side: half of what is round them is out of their picture.
        let looks = vec![std::f32::consts::PI];
        (population.friends, population.mates, population.looks, population.follows) = (vec![mate], vec![mate], looks, follows);
        (0..1200).for_each(|_| step(&mut s, &mut population, 0.5));
        let all = s.crowd.minds.iter().filter(|m| !m.criminal && !m.dead()).count();
        note(format!("follows {follows}: {full} alone, {all} after, {births_by_him} made by the mate, {before_the_mate} in their sight"));
        assert_eq!((before_the_mate, beside_him_gone), (0, 0), "follows {follows}");
        if follows {
            assert!(births_by_him == 0 && all <= full, "{all} after {full}");
        } else {
            assert!(births_by_him > 10 && all > full + full / 4, "{all} after {full}, {births_by_him} by the mate");
            assert!(all <= full * 2 + full / 5, "{all} after {full}");
        }
    }
}

/// A street door at `at`: its visitor is offered once, to a street asked from within `reach` of it, and to no other.
struct Door {
    at: Vec2,
    reach: f32,
    v: crate::population::Visitor,
    given: bool,
}
impl crate::population::Feed for Door {
    fn visitors(&mut self, _: &Streets, centre: Vec2, _: u32, _: f32) -> Vec<crate::population::Visitor> {
        if centre.distance(self.at) <= self.reach && !std::mem::replace(&mut self.given, true) { vec![self.v.clone()] } else { Vec::new() }
    }
}

/// Two players together: the visitor at a door by the mate comes in once for the master, and never for a follower. Once they part,
/// the visitor at the player's own door comes in once for each of them.
#[test]
fn a_visitor_comes_in_once_for_the_master_of_a_group_and_never_for_a_follower() {
    for follows in [false, true] {
        let mut s = town_sim();
        let eye = Eye { at: Vec3::new(66.0, 2.0, 8.5), forward: Vec3::X };
        let (link, at, _) = hidden_end(&s, &eye).expect("a pavement out of sight");
        let player = s.player.at;
        assert!(player.distance(at) > 12.0, "the mate's door is out of the player's reach: {:.1} m", player.distance(at));
        let mate = Vec3::new(at.x, 0.0, at.y);
        let mut population = Population::new(5);
        population.day = 3;
        (population.friends, population.mates, population.looks, population.follows) =
            (vec![mate], vec![mate], vec![std::f32::consts::PI], follows);
        population.set_feed(Box::new(Door { at, reach: 12.0, v: visitor(7, at, vec![link]), given: false }));
        let together = live(&mut s, &mut population, &eye, 60.0);
        let came = |births: &[Birth], number: u32| births.iter().filter(|b| b.visit.as_ref().is_some_and(|v| v.number == number)).count();
        let by_the_mate = came(&together, 7);
        note(format!("follows {follows}: {by_the_mate} came in at the mate's door"));
        if follows {
            assert_eq!(by_the_mate, 0, "a follower brings nobody in");
        } else {
            assert_eq!(by_the_mate, 1, "the master brings the visitor in once");
        }
        // They part: each machine asks round its own player only, and the visitor at the player's own door comes in once.
        (population.friends, population.mates, population.follows) = (Vec::new(), Vec::new(), false);
        population.set_feed(Box::new(Door { at: player, reach: 12.0, v: visitor(8, at, vec![link]), given: false }));
        let apart = live(&mut s, &mut population, &eye, 60.0);
        let own = came(&apart, 8);
        note(format!("follows {follows}, apart: {own} came in at the player's own door"));
        assert_eq!(own, 1, "apart, the player's own visitor comes in once");
    }
}

/// Offers the same visitor every time the street asks: a leaver who is refused is asked for again, as a resident still inside is.
struct Again(crate::population::Visitor);
impl crate::population::Feed for Again {
    fn visitors(&mut self, _: &Streets, _: Vec2, _: u32, _: f32) -> Vec<crate::population::Visitor> {
        vec![self.0.clone()]
    }
}

/// A leaver from a glass front (a lobby) in the view of a player 20 m away: nobody comes out while the player looks at the door,
/// and somebody does as soon as they look away. Nothing in the building has another way out: the lobby's only exit is its door.
#[test]
fn a_leaver_from_a_glass_door_comes_out_when_the_player_looks_away() {
    const SEED: u32 = 4242;
    let mut s = town_sim();
    // A point 20 m ahead of the eye along +X that is open ground, with the eye's own spot open too.
    let eye_at = (30..120)
        .map(|x| Vec2::new(x as f32, 8.5))
        .find(|p| !in_solid(&s.solids, *p, 0.0) && !in_solid(&s.solids, *p + Vec2::X * 20.0, 0.0))
        .expect("open ground 20 m ahead");
    let door = eye_at + Vec2::X * 20.0;
    let link = s.streets.nearest(eye_at).unwrap().0;
    let visitor = crate::population::Visitor {
        number: 7,
        seed: SEED,
        at: door,
        route: vec![link],
        door: Some((door - Vec2::X, door)),
        yard: Vec::new(),
        glass: true,
        leaving: true,
    };
    let mut population = Population::new(5);
    population.day = 3;
    population.set_feed(Box::new(Again(visitor)));
    let looking = Eye { at: Vec3::new(eye_at.x, 1.6, eye_at.y), forward: Vec3::X };
    let (born, _) = live_with(&mut s, &mut population, &looking, 120.0, |_| {});
    let in_view = born.iter().filter(|b| b.visit.is_some() && b.seed == SEED).count();
    assert_eq!(in_view, 0, "somebody appeared in view of the glass door");
    let away = Eye { forward: -Vec3::X, ..looking };
    let (born, _) = live_with(&mut s, &mut population, &away, 20.0, |_| {});
    let out = born.iter().filter(|b| b.visit.is_some() && b.seed == SEED).count();
    assert!(out >= 1, "nobody came out of the glass door once the player looked away");
}

/// The witness rule: who sees a deed, and who only hears it.
fn deed_at(at: Vec2, loud: bool, unaimed: bool) -> Seen {
    Seen { number: 7, by: HERO, victim: None, at, y: 0.0, grave: 5, talk: 3.6, loud, trifle: false, span: 1.0, need: 0.3, unaimed }
}

/// How many of 40 shoppers at `at`, facing `facing`, call about the deed: they differ in luck only.
fn callers(at: Vec2, facing: Vec2, deed: Seen, setup: impl Fn(&mut Sim)) -> usize {
    let mut n = 0;
    for seed in 0..40 {
        let mut s = Sim::new();
        let id = s.sort(at, Sort::Shopper);
        let m = s.crowd.get_mut(id).unwrap();
        m.luck = Luck(seed * 977 + 5);
        m.facing = facing;
        setup(&mut s);
        s.run(0.1);
        // Walking turns them to the way they go: they keep the facing the test gave them.
        s.crowd.get_mut(id).unwrap().facing = facing;
        s.crowd.crime(s.now, &s.solids, &deed);
        n += s.crowd.minds.iter().filter(|m| m.call.is_some()).count();
    }
    n
}

fn van(at: Vec2) -> Car {
    Car { id: 77, at, way: Vec2::X, velocity: Vec2::ZERO, half: Vec2::new(0.9, 2.2), roof: 2.95 }
}

#[test]
fn a_back_turned_at_ten_metres_does_not_see_the_deed() {
    let (at, deed) = (Vec2::new(30.0, 0.0), Vec2::new(20.0, 0.0));
    assert_eq!(callers(at, Vec2::X, deed_at(deed, false, false), |_| {}), 0, "their back is to it");
    assert!(callers(at, Vec2::NEG_X, deed_at(deed, false, false), |_| {}) >= 30, "facing it they see it");
}

#[test]
fn a_van_blocks_the_view_and_a_car_bonnet_does_not() {
    let (at, deed) = (Vec2::new(30.0, 0.0), Vec2::new(20.0, 0.0));
    let in_the_way = |roof: f32| move |s: &mut Sim| s.cars.push(Car { roof, ..van(Vec2::new(25.0, 0.0)) });
    assert_eq!(callers(at, Vec2::NEG_X, deed_at(deed, false, false), in_the_way(2.95)), 0, "a van blocks");
    assert!(callers(at, Vec2::NEG_X, deed_at(deed, false, false), in_the_way(1.48)) >= 30, "a car's bonnet does not");
}

#[test]
fn one_who_only_heard_a_shot_becomes_a_witness_once_they_see_it() {
    let (at, deed) = (Vec2::new(30.0, 0.0), Vec2::new(20.0, 0.0));
    let (mut before, mut after) = (0, 0);
    for seed in 0..40 {
        let mut s = Sim::new();
        let id = s.sort(at, Sort::Shopper);
        let m = s.crowd.get_mut(id).unwrap();
        m.luck = Luck(seed * 977 + 5);
        m.facing = Vec2::NEG_X;
        s.cars.push(van(Vec2::new(25.0, 0.0)));
        s.run(0.1);
        let m = s.crowd.get_mut(id).unwrap();
        (m.facing, m.velocity) = (Vec2::NEG_X, Vec2::ZERO);
        s.crowd.crime(s.now, &s.solids, &deed_at(deed, true, false));
        before += s.crowd.minds.iter().filter(|m| m.call.is_some()).count();
        // The van drives off: now they have a clear view of where the shot was.
        s.cars.clear();
        let m = s.crowd.get_mut(id).unwrap();
        (m.facing, m.velocity) = (Vec2::NEG_X, Vec2::ZERO);
        s.run(1.0 / 30.0);
        after += s.crowd.minds.iter().filter(|m| m.id == id && m.call.is_some()).count();
    }
    assert_eq!(before, 0, "heard through a van, nobody calls at once");
    assert!(after >= 30, "{after} of 40 call once they see it");
}

#[test]
fn a_gun_held_but_not_aimed_is_phoned_by_few_and_never_from_close_by() {
    let aimed = callers(Vec2::new(30.0, 0.0), Vec2::NEG_X, deed_at(Vec2::new(20.0, 0.0), false, false), |_| {});
    let unaimed = callers(Vec2::new(30.0, 0.0), Vec2::NEG_X, deed_at(Vec2::new(20.0, 0.0), false, true), |_| {});
    assert!((3..=25).contains(&unaimed) && unaimed < aimed, "{unaimed} of 40 unaimed, {aimed} aimed");
    let close = callers(Vec2::new(25.0, 0.0), Vec2::NEG_X, deed_at(Vec2::new(20.0, 0.0), false, true), |_| {});
    assert_eq!(close, 0, "five metres off is no safe place");
}

/// The numbers of the witness rule, as a harness (not a play): 20 runs of each deed, in a busy and in a quiet street.
/// Prints the table with `--nocapture`.
#[test]
fn witness_numbers() {
    let at = Vec2::new(20.0, -8.5);
    let deeds: [(&str, Seen); 4] = [
        ("shot in the street", Seen { span: 0.4, need: 0.3, ..deed_at(at, true, false) }),
        ("gun in hand", Seen { span: 1.0, need: 0.3, ..deed_at(at, false, true) }),
        ("car lock", Seen { grave: 2, talk: 3.4, span: 1.5, need: 1.0, ..deed_at(at, false, false) }),
        ("punch", Seen { grave: 3, span: 0.5, need: 0.3, ..deed_at(at, false, false) }),
    ];
    let streets = [("busy", 60usize, 6usize), ("quiet", 6, 2)];
    let mut rows = vec![String::from("| deed | street | reported | seconds to the first call | callers with a free line |"), String::from("|---|---|---|---|---|")];
    let mut reported_share = std::collections::HashMap::new();
    for (name, deed) in &deeds {
        for (street, crowd, extra) in streets {
            let (mut reported, mut seconds, mut free) = (0, 0.0f64, 0usize);
            for seed in 0..20u64 {
                let mut s = Sim::new();
                s.fill(crowd);
                for dx in [-12.0f32, -8.0, -4.0, 4.0, 8.0, 12.0].iter().take(extra) {
                    s.sort(at + Vec2::new(*dx, 0.0), Sort::Shopper);
                }
                let mut luck = Luck(seed * 7919 + 11);
                for m in &mut s.crowd.minds {
                    m.facing = Vec2::from_angle(luck.unit() * std::f32::consts::TAU);
                }
                s.run(0.1);
                let start = s.now;
                s.crowd.crime(s.now, &s.solids, deed);
                free += s.crowd.minds.iter().filter(|m| m.call.is_some() && witness::in_view(m.facing, m.at, at) && witness::line(&s.solids, &s.cars, m.at, m.y, at, 0.0)).count();
                let mut first = None;
                for _ in 0..(12.0 * 30.0) as i32 {
                    s.step(1.0 / 30.0);
                    if first.is_none() && s.deeds.iter().any(|d| matches!(d, Deed::Phones { crime, .. } if *crime == deed.number)) {
                        first = Some(s.now - start);
                    }
                    s.deeds.retain(|d| !matches!(d, Deed::Phones { .. }));
                }
                if let Some(t) = first {
                    reported += 1;
                    seconds += t;
                }
            }
            let share = reported as f32 / 20.0;
            reported_share.insert((*name, street), share);
            let mean = if reported > 0 { seconds / reported as f64 } else { 0.0 };
            rows.push(format!("| {name} | {street} | {}/20 | {mean:.1} | {:.1} |", reported, free as f32 / 20.0));
        }
    }
    eprintln!("{}", rows.join("\n"));
    assert!(reported_share[&("shot in the street", "busy")] >= 0.9, "a shot in a busy street is reported almost always");
    assert!(reported_share[&("gun in hand", "busy")] < reported_share[&("shot in the street", "busy")], "a gun held is phoned less than a shot");
}
