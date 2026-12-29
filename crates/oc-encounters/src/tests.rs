//! The scenes in a made-up town, with people and cars that do at once what they are told.

use crate::{
    dice::Dice,
    director::{Director, Now},
    drive::{Driver, Pose as Stance},
    forward, heading, left,
    memory::{Feeling, Known, MOST, Memory},
    place::{self, BY_CAR, ON_FOOT, Spot},
    plays,
    set::{self, CARS, PEOPLE, cup_place},
    show::*,
    tale::{ALL, Tale},
    turn,
    ways::{District, On, Shop, Side, Ways, along, length, onto},
};
use glam::Vec2;
use oc_city::graph::Lane;
use std::sync::OnceLock;

// ---- the town: one road round a park, 900 by 400 metres -----------------------------------------------------------------

const WIDE: f32 = 900.0;
const DEEP: f32 = 400.0;

/// Points round the park every hundred metres, so far inside the middle of the road.
fn round(inside: f32) -> Vec<Vec2> {
    let (w, d) = (WIDE - inside, DEEP - inside);
    let corners = [Vec2::splat(inside), Vec2::new(w, inside), Vec2::new(w, d), Vec2::new(inside, d)];
    let mut all = Vec::new();
    for (i, n) in [9, 4, 9, 4].into_iter().enumerate() {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        all.extend((0..n).map(|k| a.lerp(b, k as f32 / n as f32)));
    }
    all
}

/// The cars keep to the right: those round the inside go with the points, the others against them.
pub(crate) fn town() -> Ways {
    let mut lanes = Vec::new();
    for (inside, back) in [(2.0, false), (-2.0, true)] {
        let mut points = round(inside);
        if back {
            points.reverse();
        }
        let (first, n) = (lanes.len(), points.len());
        for i in 0..n {
            let path = vec![points[i], points[(i + 1) % n]];
            lanes.push(Lane { path, next: vec![first + (i + 1) % n], limit: 14.0, turn: false, u_turn: false });
        }
    }
    let (mut nodes, mut sides) = (round(7.0), Vec::new());
    let n = nodes.len();
    nodes.extend(round(-7.0));
    for i in 0..n {
        for row in [0, n] {
            sides.push(Side { a: row + i, b: row + (i + 1) % n, crossing: false, width: 3.0 });
        }
    }
    for corner in [0, 9, 13, 22] {
        sides.push(Side { a: corner, b: corner + n, crossing: true, width: 3.0 });
    }
    let lights = [0.0, 300.0, 400.0, 600.0, WIDE].map(|x| Vec2::new(x, 0.0)).to_vec();
    // Their doors look out over the pavement on the inside.
    let shops = [240.0, 330.0, 420.0, 510.0, 590.0].map(|x| Shop { door: Vec2::new(x, 9.2), out: Vec2::NEG_Y });
    let third = |a: f32, b: f32| (Vec2::new(a, -20.0), Vec2::new(b, DEEP + 20.0));
    let areas =
        [(District::Downtown, third(-20.0, 300.0)), (District::Midrise, third(300.0, 600.0)), (District::Suburb, third(600.0, 920.0))];
    Ways::new(nodes, sides, lanes, lights, shops.to_vec(), areas.map(|(d, (a, b))| (d, a, b)).to_vec())
}
fn ways() -> &'static Ways {
    static WAYS: OnceLock<Ways> = OnceLock::new();
    WAYS.get_or_init(town)
}

// ---- the toy ------------------------------------------------------------------------------------------------------------

const DT: f32 = 0.1;
const START: i64 = 1000;

struct Toy {
    show: Show,
    people: Vec<Seen>,
    cars: Vec<CarSeen>,
    hero: Hero,
    now: f64,
    along: f32,
    lines: u32,
    said: Vec<String>,
    crimes: Vec<(Wrong, Who)>,
    reported: bool,
    lay: Lay,
}

fn somebody(feeling: Feeling) -> Known {
    Known { tale: Tale::Purse, seed: 4, looks: 77, feeling, wait: 0.0, place: None }
}

impl Toy {
    /// The player starts where the scene does not see them yet.
    fn new(tale: Tale, by_car: bool, seed: u64) -> Toy {
        let dice = Dice(seed);
        let hero = match tale {
            Tale::Adrift => Vec2::new(590.0, 20.0),
            // Eighty metres from one of the machines, which hang in the real city.
            Tale::Cashpoint => Vec2::new(487.0, -52.0),
            _ => Vec2::new(450.0, 7.0),
        };
        let old = tale.has_past().then(|| tale.stranger(4, 77));
        Toy::with(tale, by_car, dice, hero, seed, old)
    }
    fn with(tale: Tale, by_car: bool, mut dice: Dice, hero: Vec2, seed: u64, old: Option<Known>) -> Toy {
        let ring = if by_car { BY_CAR } else { ON_FOOT };
        // As the plugin does: when one place does not do, another.
        let found = (0..60).find_map(|_| {
            let spot = place::find(ways(), tale.rule().needs, set::width(tale), hero, None, ring, &mut dice)?;
            Some((spot, set::build(tale, spot, ways(), old.as_ref(), &mut dice)?))
        });
        let (spot, set) = found.unwrap_or_else(|| panic!("no place for {tale:?}"));
        let seat = |p: &set::Part| p.sits.map_or(Seat::None, |s| Seat::Own(s.0, s.1));
        let people = set.people.iter().map(|p| Seen { there: true, at: p.at, yaw: p.yaw, seat: seat(p), ..Seen::default() }).collect();
        let cars = set.cars.iter().map(|c| CarSeen { there: true, at: c.at, yaw: c.yaw, shape: 1.0, ..CarSeen::default() }).collect();
        let ride = by_car.then_some(Ride { wheels: true, drives: true, free: Some(1), ours: None });
        Toy {
            show: Show::new(tale, spot, set, old, 0, seed, 0.0),
            people,
            cars,
            hero: Hero { at: hero, cash: START, ride, ..Hero::default() },
            now: 0.0,
            along: 0.0,
            lines: 0,
            said: Vec::new(),
            crimes: Vec::new(),
            reported: false,
            lay: Lay::default(),
        }
    }

    fn step(&mut self) {
        self.now += f64::from(DT);
        self.show.step(&Scene {
            now: self.now,
            dt: DT,
            hero: self.hero,
            people: &self.people,
            cars: &self.cars,
            ways: ways(),
            lay: &self.lay,
        });
        (self.hero.press, self.hero.holding, self.hero.speed) = (Press::None, false, 0.0);
        for order in std::mem::take(&mut self.show.out) {
            match order {
                Order::Say { text, .. } => self.said.push(text),
                Order::Pay { amount, .. } => self.hero.cash += amount,
                Order::Crime { wrong, by, .. } => self.crimes.push((wrong, by)),
                Order::Report => self.reported = true,
                Order::Board { car, .. } => {
                    self.hero.ride = Some(Ride { wheels: true, drives: false, free: None, ours: Some(car) });
                    (self.cars[car].hero, self.cars[car].guest) = (true, true);
                }
                Order::Alight => {
                    self.hero.ride = None;
                    self.cars.iter_mut().for_each(|c| (c.hero, c.guest) = (false, false));
                }
                Order::Notice(_) | Order::Sound(..) | Order::Loose(_) => {}
            }
        }
        if self.show.lines != self.lines {
            (self.lines, self.along) = (self.show.lines, 0.0);
        }
        for i in 0..self.cars.len() {
            self.car(i);
        }
        for i in 0..self.people.len() {
            self.person(i);
        }
    }
    fn car(&mut self, i: usize) {
        let c = &mut self.cars[i];
        if c.hero && !c.guest {
            (c.at, c.speed) = (self.hero.at, self.hero.speed);
            return;
        }
        c.speed = match self.show.drives[i] {
            Drives::Pushed => 1.2,
            Drives::Line { pace, .. } if self.along < length(&self.show.line) - 2.0 => pace,
            _ => 0.0,
        };
        if let Drives::Line { .. } = self.show.drives[i] {
            self.along += c.speed * DT;
            let line = &self.show.line;
            c.at = along(line, self.along);
            c.yaw = heading(onto(line, c.at).2);
            c.left = (length(line) - self.along).max(0.0);
        } else {
            c.at += forward(c.yaw) * c.speed * DT;
        }
        if c.guest {
            (self.hero.at, self.hero.speed) = (c.at, c.speed);
        }
    }
    fn person(&mut self, i: usize) {
        let (hero, p) = (self.hero, &mut self.people[i]);
        if p.dead || p.down {
            return;
        }
        let walk = |p: &mut Seen, to: Vec2, speed: f32| {
            let way = to - p.at;
            p.at += way.clamp_length_max(speed * DT);
        };
        let does = self.show.does[i];
        match p.seat {
            Seat::Guest if matches!(does, Does::Ride) => return p.at = hero.at,
            Seat::Own(car, _) if matches!(does, Does::Sit { .. }) => return p.at = self.cars[car].at,
            Seat::None => {}
            _ => p.seat = Seat::None,
        }
        match does {
            Does::Go { to, speed } => walk(p, to, speed),
            Does::Follow { gap, speed, .. } if p.at.distance(hero.at) > gap => walk(p, hero.at, speed),
            Does::Fight { .. } if p.at.distance(hero.at) > 1.5 => walk(p, hero.at, 3.9),
            Does::Flee { speed } => p.at += (p.at - hero.at).normalize_or(Vec2::X) * speed * DT,
            Does::Ride if hero.drives() && hero.speed < 2.5 && p.at.distance(hero.at) < 9.0 => p.seat = Seat::Guest,
            Does::Ride => walk(p, hero.at, 2.0),
            Does::Sit { car, seat } => {
                if p.at.distance(self.cars[car].at) < 3.5 {
                    p.seat = Seat::Own(car, seat);
                } else {
                    walk(p, self.cars[car].at, 2.0);
                }
            }
            _ => {}
        }
    }

    // What the player does.

    /// Until this is true. False when the scene ended before, or it took too long.
    fn until(&mut self, seconds: f32, mut act: impl FnMut(&mut Toy) -> bool) -> bool {
        for _ in 0..(seconds / DT) as usize {
            if self.show.end.is_some() {
                return false;
            }
            if act(self) {
                return true;
            }
            self.step();
        }
        false
    }
    fn towards(&mut self, to: Vec2, speed: f32, near: f32) -> bool {
        let way = to - self.hero.at;
        if way.length() <= near {
            return true;
        }
        self.hero.at += way.clamp_length_max((speed * DT).min(way.length()));
        self.hero.speed = speed;
        false
    }
    fn go(&mut self, to: Vec2, speed: f32) {
        assert!(self.until(400.0, |g| g.towards(to, speed, 0.05)), "{:?} ended on the way: {:?}", self.show.tale, self.show.end);
    }
    fn go_to(&mut self, who: usize, near: f32) {
        let there = self.until(200.0, |g| {
            let at = g.people[who].at;
            g.towards(at, 5.5, near)
        });
        assert!(there, "{:?} ended before the player was there: {:?}", self.show.tale, self.show.end);
    }
    /// Waits until this is offered, and takes it.
    fn press(&mut self, text: &str) {
        let has = |t: &Option<String>| t.as_ref().is_some_and(|t| t.contains(text));
        let offered = self.until(60.0, |g| has(&g.show.tap) || has(&g.show.hold));
        assert!(offered, "{:?} does not offer {text}: {:?} {:?} {:?}", self.show.tale, self.show.tap, self.show.hold, self.show.end);
        self.hero.press = if has(&self.show.tap) { Press::Tap } else { Press::Hold };
        self.step();
    }
    fn wait(&mut self, seconds: f32) {
        self.until(seconds, |_| false);
    }
    /// How it ends when the player stands there and does nothing more.
    fn ends(&mut self) -> &'static str {
        self.wait(500.0);
        self.how()
    }
    fn how(&self) -> &'static str {
        self.show.end.as_ref().unwrap_or_else(|| panic!("{:?} goes on in {:?}", self.show.tale, self.show.beat)).how
    }
    fn feels(&self) -> Option<Feeling> {
        self.show.end.as_ref()?.from.map(|f| f.1)
    }
    fn earned(&self) -> i64 {
        self.hero.cash - START
    }
    fn did(&self, wrong: Wrong) -> bool {
        self.crimes.contains(&(wrong, Who::Hero))
    }
}

/// Plays it with several seeds, until one of them has ended like this.
fn some(mut play: impl FnMut(u64) -> Toy, wanted: impl Fn(&Toy) -> bool) -> Toy {
    (1..40).map(&mut play).find(wanted).expect("no seed ends like that")
}

// ---- all of them --------------------------------------------------------------------------------------------------------

#[test]
fn every_tale_finds_a_place_and_has_its_people() {
    for tale in ALL {
        for seed in 1..6 {
            let toy = Toy::new(tale, false, seed);
            let set = &toy.show.set;
            assert!((1..=PEOPLE).contains(&set.people.len()) && set.cars.len() <= CARS, "{tale:?}");
            for (i, p) in set.people.iter().enumerate() {
                assert!(set.people[..i].iter().all(|q| q.name != p.name && (q.at.distance(p.at) > 0.6 || p.sits.is_some())), "{tale:?}");
                assert!(p.sits.or(p.home).is_none_or(|(car, seat)| car < set.cars.len() && seat < 4), "{tale:?}");
            }
            assert_eq!(Tale::by_id(tale.id()), Some(tale));
        }
    }
}

#[test]
fn whoever_does_nothing_loses_nothing_and_it_ends() {
    for tale in ALL {
        for by_car in [false, true] {
            // From afar.
            let mut far = Toy::new(tale, by_car, 3);
            far.hero.at = Vec2::new(450.0, 1000.0);
            if tale == Tale::Bag {
                // That one is on their own back seat.
                assert_eq!((far.ends(), far.earned()), ("left it lying", 0));
                continue;
            }
            if tale == Tale::Again {
                // And that one looks for them.
                assert_eq!((far.ends(), far.earned()), ("nobody came", 0));
                continue;
            }
            assert_eq!(far.ends(), "nobody came", "{tale:?}");
            assert!(far.said.is_empty() && !far.show.met, "{tale:?}");
            // And close by, looking on.
            let mut near = Toy::new(tale, by_car, 5);
            near.hero.at = near.people[0].at + near.show.spot.road * 7.0;
            near.ends();
            assert_eq!(near.earned(), 0, "{tale:?}");
            assert!(near.show.met && near.crimes.iter().all(|c| c.1 != Who::Hero), "{tale:?}");
        }
    }
}

#[test]
fn a_driver_may_go_the_long_way_round() {
    for (by_car, off, stays) in [(false, 190.0, true), (false, 260.0, false), (true, 260.0, true), (true, 340.0, false)] {
        let mut toy = Toy::new(Tale::Racer, by_car, 2);
        toy.hero.at = toy.people[0].at + Vec2::Y * off;
        toy.wait(3.0);
        assert_eq!(toy.show.end.is_none(), stays, "by car {by_car}, {off} m away");
    }
}

#[test]
fn who_has_done_nothing_does_not_stay_to_be_hurt() {
    let play = |seed| {
        let mut toy = Toy::new(Tale::Busker, false, seed);
        toy.go_to(0, 3.0);
        toy.people[0].hits += 1;
        toy.step();
        toy
    };
    let toy = some(play, |t| t.feels() == Some(Feeling::Grudge));
    assert_eq!(toy.how(), "the player turned on them");
    assert!(matches!(toy.show.does[0], Does::Flee { .. }) && toy.show.tap.is_none());

    let mut toy = Toy::new(Tale::Shakedown, false, 2);
    toy.go_to(0, 4.0);
    toy.show.call_off();
    assert_eq!((toy.how(), toy.earned()), ("called off", 0));
    assert!(toy.show.does.iter().all(|d| *d == Does::Leave));
}

#[test]
fn a_busker_reacts_to_a_held_aim_without_accumulating_separate_glances() {
    let mut toy = Toy::new(Tale::Busker, false, 2);
    toy.go_to(0, 3.0);
    for _ in 0..4 {
        toy.hero.aims = Some(0);
        toy.wait(0.2);
        toy.hero.aims = None;
        toy.wait(0.2);
        assert!(toy.show.end.is_none());
    }
    toy.hero.aims = Some(0);
    toy.wait(0.7);
    assert_eq!(toy.how(), "the player turned on them");
}

// ---- one by one ---------------------------------------------------------------------------------------------------------

#[test]
fn the_bag_goes_back_or_it_does_not() {
    let play = |seed, back: bool| {
        let mut toy = Toy::new(Tale::Purse, false, seed);
        toy.go_to(0, 12.0);
        assert!(toy.until(60.0, |g| g.show.beat == Beat::Chase), "nobody was robbed");
        assert_eq!(toy.crimes, [(Wrong::Robbery, Who::One(1))]);
        toy.go_to(1, 1.0);
        toy.press("GRAB THE BAG");
        toy.go_to(0, 2.0);
        toy.press(if back { "GIVE THE BAG BACK" } else { "KEEP THE BAG" });
        toy
    };
    let good = some(|seed| play(seed, true), |t| t.feels() == Some(Feeling::Thanks));
    assert!(good.how() == "gave it back" && (35..=60).contains(&good.earned()) && !good.did(Wrong::Robbery));
    let bad = some(|seed| play(seed, false), |t| t.feels() == Some(Feeling::Grudge));
    assert!(bad.how() == "kept it" && (22..=70).contains(&bad.earned()) && bad.did(Wrong::Robbery));
}

#[test]
fn money_from_the_machine_changes_hands() {
    let near = |seed| {
        let mut toy = Toy::new(Tale::Cashpoint, false, seed);
        toy.go_to(0, 12.0);
        assert!(toy.until(20.0, |g| g.show.beat == Beat::Wait), "nobody is held up");
        assert!(matches!(toy.show.does[0], Does::Stand { .. }) && toy.crimes.is_empty());
        toy
    };
    // Somebody steps in while the hands are up.
    let mut toy = near(1);
    toy.wait(1.0);
    toy.people[1].hits += 1;
    toy.step();
    assert_eq!((toy.how(), toy.earned()), ("prevented", 25));
    assert!(toy.crimes.is_empty() && matches!(toy.show.does[1], Does::Flee { .. }));

    // Or comes too late, and has to run.
    for back in [true, false] {
        let mut toy = near(2);
        assert!(toy.until(10.0, |g| g.show.beat == Beat::Chase), "nobody was robbed");
        assert_eq!(toy.crimes, [(Wrong::Robbery, Who::One(1))]);
        toy.go_to(1, 1.0);
        toy.press("GRAB THE CASH");
        toy.go_to(0, 2.0);
        toy.press(if back { "GIVE THE CASH BACK" } else { "KEEP THE CASH" });
        let range = if back { 30..=50 } else { 60..=100 };
        assert!(range.contains(&toy.earned()) && toy.did(Wrong::Robbery) != back, "{}", toy.earned());
    }
}

#[test]
fn a_dead_car_wants_a_push_or_a_lift() {
    let mut toy = Toy::new(Tale::Stranded, false, 1);
    toy.go_to(0, 2.5);
    toy.press("PUSH THE CAR");
    assert!(toy.until(20.0, |g| g.people[0].seat == Seat::Own(0, 0)), "nobody steers");
    let from = toy.cars[0].at;
    toy.until(60.0, |g| {
        g.hero.at = g.cars[0].at - forward(g.cars[0].yaw) * 3.1;
        g.hero.holding = true;
        false
    });
    assert_eq!((toy.how(), toy.earned()), ("pushed it", 30));
    assert!(toy.cars[0].at.distance(from) > 12.0);

    let mut toy = Toy::new(Tale::Stranded, true, 1);
    toy.go_to(0, 6.0);
    toy.press("OFFER A LIFT");
    toy.wait(4.0);
    let goal = toy.show.goal.expect("a cousin");
    toy.until(200.0, |g| g.towards(goal, 14.0, 8.0));
    toy.wait(1.0);
    assert_eq!((toy.how(), toy.earned()), ("gave a lift", 40));
}

#[test]
fn a_car_thief_is_stopped_shares_or_gets_away() {
    let near = |seed| {
        let mut toy = Toy::new(Tale::Thief, false, seed);
        toy.go_to(0, 2.0);
        toy
    };
    let caught = |seed| {
        let mut toy = near(seed);
        toy.press("STOP THIS");
        if toy.show.beat == Beat::Fight {
            toy.wait(2.0);
            toy.people[0].down = true;
        }
        toy.wait(30.0);
        toy
    };
    // With a fight, and without one.
    for fights in [true, false] {
        let toy = some(caught, |t| t.people[0].down == fights && t.feels() == Some(Feeling::Thanks));
        assert_eq!(toy.how(), "saved the car");
        assert!([45, 90].contains(&toy.earned()));
    }
    let shares = |seed| {
        let mut toy = near(seed);
        toy.press("ASK FOR A SHARE");
        toy.ends();
        toy
    };
    let toy = some(shares, |t| t.how() == "shared with the thief");
    assert_eq!(toy.earned(), 60);
    assert!(toy.crimes.contains(&(Wrong::CarTheft, Who::One(0))) && !toy.did(Wrong::CarTheft));

    let mut toy = near(2);
    assert_eq!(toy.ends(), "got away");
    assert!(toy.cars[0].at.distance(toy.hero.at) > 100.0);
}

#[test]
fn two_drivers_can_be_calmed_paid_or_judged() {
    let near = |seed| {
        let mut toy = Toy::new(Tale::Quarrel, false, seed);
        toy.go_to(0, 2.0);
        toy
    };
    let mut toy = near(1);
    toy.press("PAY FOR THE DENT");
    assert_eq!((toy.how(), toy.earned()), ("paid for the dent", -30));

    let mut toy = near(1);
    assert!(toy.until(60.0, |g| g.show.beat == Beat::Work), "they never come to blows");
    toy.go_to(0, 2.0);
    toy.press("PULL THEM APART");
    assert_eq!((toy.how(), toy.earned()), ("made peace", 25));

    let judge = |seed| {
        let mut toy = near(seed);
        toy.press("SIDE WITH");
        toy
    };
    assert_eq!(some(judge, |t| t.show.end.is_some()).how(), "took a side");
    let mut toy = some(judge, |t| t.show.beat == Beat::Fight);
    let foe = toy.show.count as usize;
    toy.people[foe].hits += 2;
    toy.people[foe].down = true;
    toy.step();
    assert_eq!((toy.how(), toy.earned()), ("took a side and won", 20));
}

#[test]
fn a_race_is_won_or_lost_for_the_stake() {
    use plays::stake;
    assert_eq!([0, 1, 4, 9].map(stake), [100, 150, 300, 300]);
    let race = |speed: f32| {
        // One whose dice find a finish on the lanes that go the same way round the park.
        let mut toy = Toy::new(Tale::Racer, true, 5);
        toy.go_to(0, 9.0);
        toy.press("RACE FOR $100");
        assert!(toy.until(10.0, |g| g.show.beat == Beat::Race), "it never starts");
        let goal = toy.show.goal.expect("a finish");
        toy.until(200.0, |g| {
            g.towards(goal, speed, 0.5);
            false
        });
        toy
    };
    let jump = |back: bool| {
        let mut toy = Toy::new(Tale::Racer, true, 5);
        toy.go_to(0, 9.0);
        toy.press("RACE FOR $100");
        toy.wait(1.5);
        let line = toy.hero.at;
        toy.hero.at += Vec2::Y * 6.0;
        toy.wait(0.2);
        assert_eq!((toy.show.beat, toy.show.end.is_none()), (Beat::Round, true), "a false start");
        toy.wait(4.0);
        assert_eq!(toy.show.beat, Beat::Round, "nobody drives before the player is back");
        if back {
            toy.hero.at = line;
            assert!(toy.until(5.0, |g| g.show.beat == Beat::Race), "counted down anew");
        } else {
            toy.hero.at = line;
            toy.wait(1.5);
            toy.hero.at += Vec2::Y * 6.0;
            toy.wait(0.2);
            assert_eq!((toy.how(), toy.earned()), ("jumped the start twice", 0));
        }
    };
    jump(true);
    jump(false);
    let won = race(28.0);
    assert_eq!((won.how(), won.earned()), ("won", 100));
    let lost = race(1.0);
    assert_eq!((lost.how(), lost.earned()), ("lost", -100));
}

#[test]
fn guests_pay_for_a_good_drive_only() {
    let ride = |tale, seed, wait: f32, knocks: u32| {
        let mut toy = Toy::new(tale, true, seed);
        toy.go_to(0, 6.0);
        toy.press("THEM");
        toy.wait(3.0);
        assert_eq!(toy.people[0].seat, Seat::Guest, "{tale:?}");
        toy.hero.knocks += knocks;
        toy.wait(wait);
        let goal = toy.show.goal.expect("a place to go");
        toy.until(200.0, |g| g.towards(goal, 16.0, 6.0));
        toy.wait(1.0);
        toy
    };
    let toy = ride(Tale::Late, 1, 0.0, 0);
    assert!(toy.how() == "in time" && (41..=80).contains(&toy.earned()), "{}", toy.earned());
    let toy = ride(Tale::Late, 1, 160.0, 0);
    assert_eq!((toy.how(), toy.earned()), ("too late", 10));
    let toy = ride(Tale::Late, 1, 0.0, 9);
    assert_eq!((toy.how(), toy.earned()), ("drove badly", 0));

    let toy = some(|seed| ride(Tale::Hitcher, seed, 0.0, 0), |t| t.show.end.is_some());
    assert_eq!((toy.how(), toy.earned()), ("brought them there", 24));
    // One of three wants money instead.
    let mut toy = some(|seed| ride(Tale::Hitcher, seed, 0.0, 0), |t| t.show.beat == Beat::Ask);
    toy.press("HAND OVER $60");
    assert_eq!((toy.how(), toy.earned()), ("paid the toll", -60));
}

#[test]
fn somebody_drunk_gets_home_on_foot() {
    let near = |seed| {
        let mut toy = Toy::new(Tale::Drunk, false, seed);
        toy.go_to(0, 2.0);
        toy
    };
    let mut toy = near(1);
    toy.press("TAKE THEM HOME");
    let home = toy.show.goal.expect("a bed");
    toy.until(330.0, |g| {
        g.towards(home, 1.2, 0.5);
        false
    });
    assert_eq!(toy.how(), "home safe");
    assert!((25..=40).contains(&toy.earned()));

    let mut toy = near(1);
    toy.press("TAKE THE WALLET");
    assert!(toy.how() == "took the wallet" && toy.did(Wrong::Robbery) && toy.earned() >= 25);
}

#[test]
fn what_is_lost_can_be_found() {
    for (tale, take, give, reward) in
        [(Tale::Parcel, "PICK UP THE PARCEL", "HAND OVER THE PARCEL", 40), (Tale::Wallet, "PICK UP THE WALLET", "GIVE THE WALLET BACK", 30)]
    {
        let mut toy = Toy::new(tale, false, 2);
        let lies = toy.show.goal.expect("something lies there");
        toy.go(lies, 5.0);
        toy.press(take);
        toy.go_to(0, 2.5);
        toy.press(give);
        assert_eq!(toy.earned(), reward, "{tale:?}");
    }
    let mut toy = Toy::new(Tale::Wallet, false, 2);
    let lies = toy.show.goal.expect("a wallet");
    toy.go(lies, 5.0);
    toy.press("PICK UP THE WALLET");
    toy.press("KEEP THE $45");
    assert_eq!((toy.how(), toy.earned()), ("kept it", 45));
    // Nobody was near enough to see it.
    assert!(!toy.did(Wrong::Robbery));
}

#[test]
fn nobody_beats_the_cups_twice() {
    let play = |seed| {
        let mut toy = Toy::new(Tale::Cups, false, seed);
        let (table, spot) = (toy.show.goal.expect("a table"), toy.show.spot);
        for round in 0..5 {
            toy.go(table + spot.road, 5.0);
            toy.press("BET $");
            assert!(toy.until(20.0, |g| g.show.beat == Beat::Wait), "round {round}");
            assert!((0..3).all(|p| toy.show.places.contains(&p)), "a cup is lost");
            // Always the right one: whoever watches closely can know it.
            let place = toy.show.places[1];
            toy.go(cup_place(table, spot, place as f32) + spot.road, 5.0);
            let before = toy.hero.cash;
            toy.press(["THE LEFT CUP", "THE MIDDLE CUP", "THE RIGHT CUP"][place]);
            let gets = toy.hero.cash - before;
            assert!(if round == 0 { gets == 40 } else { round == 1 && gets == 80 || gets == 0 }, "round {round}: {gets}");
        }
        assert_eq!(toy.how(), "played to the end");
        assert!([-100, -180].contains(&toy.earned()), "{}", toy.earned());
    };
    (1..7).for_each(play);

    // The sleeve is the way to win.
    let mut toy = Toy::new(Tale::Cups, false, 1);
    let (table, spot) = (toy.show.goal.expect("a table"), toy.show.spot);
    toy.go(table + spot.road, 5.0);
    toy.press("BET $20");
    toy.press("CUP");
    let before = toy.hero.cash;
    toy.press("LOOK IN THE SLEEVE");
    assert_eq!(toy.hero.cash - before, 60);
}

#[test]
fn a_van_goes_its_round_or_is_robbed() {
    let mut toy = Toy::new(Tale::Van, false, 1);
    let from = toy.cars[0].at;
    toy.hero.at = from + toy.show.spot.road * 12.0;
    assert!(toy.until(90.0, |g| g.show.beat == Beat::Round), "it never drives on: {:?}", toy.show.end);
    assert!(toy.crimes.is_empty());

    let mut toy = Toy::new(Tale::Van, false, 1);
    toy.hero.armed = true;
    toy.hero.at = toy.people[1].at + toy.show.spot.road * 20.0;
    toy.go_to(1, 1.8);
    toy.press("TAKE THE BAG");
    assert_eq!((toy.show.beat, toy.earned()), (Beat::Fight, plays::BAG));
    toy.wait(3.0);
    assert!(toy.show.does[..2].iter().all(|d| matches!(d, Does::Fight { .. })));
    toy.people.iter_mut().for_each(|p| p.down = true);
    let rear = toy.cars[0].at - forward(toy.cars[0].yaw) * (set::VAN_HALF + 0.7);
    toy.go(rear, 5.0);
    let start = toy.now;
    toy.until(30.0, |g| {
        g.hero.holding = true;
        false
    });
    assert!(toy.now - start > 8.0, "that was too easy");
    assert_eq!((toy.how(), toy.earned()), ("got away with it", plays::BAG + plays::SAFE));
    assert!(toy.did(Wrong::Robbery) && toy.did(Wrong::Burglary));
}

#[test]
fn a_boat_comes_home_or_goes_for_good() {
    for (kept, how, money) in [(false, "brought it back", 90), (true, "kept the boat", 0)] {
        let mut toy = Toy::new(Tale::Adrift, false, 1);
        let shore = toy.people[0].at;
        toy.go(shore, 6.0);
        toy.wait(2.0);
        toy.hero.at = toy.cars[0].at;
        toy.hero.ride = Some(Ride { wheels: false, drives: true, free: Some(1), ours: Some(0) });
        toy.cars[0].hero = true;
        toy.wait(1.0);
        let to = if kept { shore + Vec2::X * 400.0 } else { toy.show.goal.expect("a pole") };
        toy.until(120.0, |g| {
            g.towards(to, 8.0, 1.0);
            false
        });
        assert_eq!((toy.how(), toy.earned()), (how, money));
        assert_eq!(toy.did(Wrong::CarTheft), kept);
    }
}

#[test]
fn collectors_photographers_and_old_friends() {
    let mut toy = Toy::new(Tale::Shakedown, false, 1);
    toy.go_to(0, 4.0);
    toy.press("STEP IN");
    toy.wait(2.0);
    toy.people[1].down = true;
    toy.people[2].hits += 1;
    toy.wait(20.0);
    assert_eq!((toy.how(), toy.earned()), ("chased them off", 45));

    let mut toy = Toy::new(Tale::Photo, false, 1);
    toy.go_to(0, 3.0);
    assert_eq!(toy.ends(), "rang the police");
    assert!(toy.reported);
    let mut toy = Toy::new(Tale::Photo, false, 1);
    toy.go_to(0, 3.0);
    toy.press("PAY $80");
    assert!(!toy.reported && toy.earned() == -80);

    let mut toy = Toy::new(Tale::Thanks, false, 1);
    assert_eq!((toy.show.set.people[0].seed, toy.show.name(0)), (77, set::name(4)));
    toy.go_to(0, 3.0);
    toy.press("TAKE THE THANKS");
    assert!((45..=120).contains(&toy.earned()));
    let mut toy = Toy::new(Tale::Grudge, false, 1);
    toy.go_to(0, 3.0);
    toy.press("SAY SORRY");
    assert_eq!((toy.how(), toy.earned()), ("made up for it", -60));
}

/// Up to the car that has come for the player, and in. Whoever has to go all the way round the park does not come in time.
fn picked_up(seed: u64, text: &str, lay: Lay) -> Toy {
    let mut toy = Toy::new(Tale::Again, false, seed);
    toy.lay = lay;
    if !toy.until(90.0, |g| g.show.beat == Beat::Ask) {
        return toy;
    }
    let at = toy.cars[0].at;
    toy.go(at + Vec2::Y * 2.0, 5.0);
    toy.press(text);
    assert!(toy.until(5.0, |g| g.show.beat == Beat::Ride), "{:?}", toy.show.end);
    toy
}

#[test]
fn the_car_that_was_pushed_comes_back_and_takes_the_player_along() {
    let known = Tale::Again.stranger(4, 77);
    // The same car as on the day it died.
    let toy = Toy::new(Tale::Again, false, 1);
    let (model, paint) = set::own_car(Tale::Stranded, known.looks);
    assert_eq!((toy.show.set.cars[0].model, toy.show.set.cars[0].paint), (model, paint));

    let mark = Vec2::new(200.0, 0.0);
    let lay = Lay { marker: Some(mark), ..Lay::default() };
    let ride = |seed| {
        let mut toy = picked_up(seed, "TO YOUR MARK", lay.clone());
        toy.until(300.0, |g| matches!(g.show.beat, Beat::Wait | Beat::Work));
        toy
    };
    let mut toy = some(ride, |t| t.show.beat == Beat::Wait);
    assert!(toy.hero.at.distance(mark) < 25.0, "{}", toy.hero.at);
    // Out by themselves, if the player does not.
    assert_eq!(toy.ends(), "was given a lift");
    assert!(toy.hero.on_foot() && toy.earned() == 0);

    // It dies on the way, and wants to be pushed again.
    let mut toy = some(ride, |t| t.show.beat == Beat::Work);
    toy.hero.ride = None;
    (toy.cars[0].hero, toy.cars[0].guest) = (false, false);
    toy.until(60.0, |g| {
        g.hero.at = g.cars[0].at - forward(g.cars[0].yaw) * 3.1;
        g.hero.holding = true;
        g.show.beat == Beat::Ask
    });
    assert_eq!(toy.show.beat, Beat::Ask, "{:?}", toy.show.end);

    // To the workshop without a mark; and somebody else's wheel is not the player's.
    let lay = Lay { workshops: vec![mark], ..Lay::default() };
    let mut toy = picked_up(2, "TO THE WORKSHOP", lay);
    toy.hero.ride = Some(Ride { wheels: true, drives: true, free: None, ours: Some(0) });
    toy.step();
    assert_eq!(toy.how(), "took the car");
}

#[test]
fn a_racer_wants_another_go() {
    let goal = Vec2::new(100.0, 398.0);
    let again = |feeling, seed| {
        let old = Known { place: Some(goal), feeling, ..Tale::Rematch.stranger(4, 77) };
        let mut toy = Toy::with(Tale::Rematch, true, Dice(seed), Vec2::new(450.0, 7.0), seed, Some(old));
        toy.show.times = 1;
        toy
    };
    let mut toy = again(Feeling::Rival, 5);
    toy.go_to(0, 9.0);
    // For the same money as the last time, and to the same place.
    toy.press("RACE FOR $100");
    assert!(toy.show.goal.is_some_and(|g| g.distance(goal) < 12.0), "{:?}", toy.show.goal);

    // The one who won lets the player choose, and may race for nothing at all.
    let mark = Vec2::new(150.0, 400.0);
    let mut toy = again(Feeling::Victor, 5);
    toy.lay.marker = Some(mark);
    toy.go_to(0, 9.0);
    toy.press("HONOUR");
    let end = toy.show.goal.expect("a finish");
    assert!(end.distance(mark) < 12.0, "{end}");
    assert!(toy.until(10.0, |g| g.show.beat == Beat::Race), "it never starts");
    toy.until(200.0, |g| {
        g.towards(end, 28.0, 0.5);
        false
    });
    assert_eq!((toy.how(), toy.earned()), ("won", 0));
    assert!(matches!(toy.feels(), None | Some(Feeling::Rival)));
}

#[test]
fn a_guitar_catches_the_ferry_or_does_not() {
    let ride = |leaves: f32, knocks: u32| {
        let mut toy = Toy::new(Tale::Ferry, true, 3);
        toy.lay = Lay { leaves: [leaves; 2], round: 290.0, ..Lay::default() };
        toy.go_to(0, 6.0);
        toy.press("TO THE FERRY");
        toy.wait(3.0);
        toy.hero.knocks += knocks;
        toy.wait(0.5);
        toy
    };
    let there = |toy: &mut Toy| {
        let goal = toy.show.goal.expect("a quay");
        toy.until(200.0, |g| g.towards(goal, 16.0, 6.0));
        toy.wait(30.0);
    };
    for (knocks, pay) in [(0, 70), (2, 46)] {
        let mut toy = ride(200.0, knocks);
        there(&mut toy);
        assert_eq!((toy.how(), toy.earned()), ("caught the ferry", pay));
    }
    // A boat that leaves before anybody could be there is not the one: the next one is.
    let toy = ride(10.0, 0);
    assert!((280.0..300.0).contains(&toy.show.work), "{}", toy.show.work);
    let mut toy = ride(200.0, 0);
    let first = toy.show.goal;
    assert!(toy.until(230.0, |g| g.show.beat == Beat::Ask), "{:?}", toy.show.end);
    toy.press("ANOTHER SKIPPER");
    assert_ne!(toy.show.goal, first);
    there(&mut toy);
    assert_eq!((toy.how(), toy.earned()), ("found another boat", 35));
}

#[test]
fn what_lay_on_the_back_seat() {
    let mut toy = Toy::new(Tale::Bag, true, 1);
    toy.press("RING");
    toy.go_to(0, 5.0);
    toy.press("HAND OVER THE BAG");
    assert_eq!((toy.how(), toy.earned()), ("brought the bag", plays::FOUND));
    let mut toy = Toy::new(Tale::Bag, true, 1);
    toy.press("KEEP THE BAG");
    assert!((60..=180).contains(&toy.earned()) && toy.how() == "kept the bag");
}

// ---- who remembers, and when something happens --------------------------------------------------------------------------

#[test]
fn a_few_people_are_remembered_and_saved() {
    let mut memory = Memory::default();
    for i in 0..MOST as u32 + 2 {
        let feeling = if i % 2 == 0 { Feeling::Thanks } else { Feeling::Grudge };
        memory.add(Known { tale: Tale::Drunk, seed: i, looks: i, feeling, wait: 10.0 * i as f32, place: None });
    }
    assert_eq!(memory.known.len(), MOST);
    assert!(memory.due(Feeling::Thanks).is_none());
    memory.tick(25.0);
    assert_eq!(memory.due(Feeling::Thanks).map(|k| k.looks), Some(2));
    // Nobody holds two feelings.
    memory.add(Known { feeling: Feeling::Grudge, ..memory.known[0] });
    assert_eq!(memory.known.len(), MOST);
    assert!(memory.due(Feeling::Thanks).is_none());

    assert_eq!(Memory::load(Some(&memory.save())), memory);
    assert_eq!(Memory::load(None), Memory::default());
    assert_eq!(Memory::load(Some(&serde_json::json!({ "nonsense": 1 }))), Memory::default());
}

const NOW: Now =
    Now { hour: 14.0, rain: 0.0, district: District::Downtown, by_car: false, free: true, mission: false, stars: 0, broke: false };

#[test]
fn something_happens_now_and_then_and_never_the_same_twice() {
    let (mut d, mut memory) = (Director::new(9), Memory::default());
    let (mut last, mut count) = (None, [0; ALL.len()]);
    let mut waited = 0.0;
    let mut pauses = Vec::new();
    let places = [District::Downtown, District::Midrise, District::Corridor, District::Suburb, District::Edge];
    for i in 0..400_000_u32 {
        // One second a step; now by car and now on foot, all over the town, by day and by night.
        let at = i / 700;
        let now = Now { hour: (i % 1440) as f32 / 60.0, by_car: at.is_multiple_of(2), district: places[at as usize % 5], ..NOW };
        waited += 1.0;
        if !d.tick(&now, 1.0) {
            continue;
        }
        let Some(tale) = d.pick(&now, &memory) else { continue };
        assert!(d.may(tale, &now, &memory) && last != Some(tale));
        assert!(!tale.has_past() && tale != Tale::Photo, "nobody has a reason for {tale:?}");
        d.begun(tale);
        d.ended(true, false);
        last = Some(tale);
        count[ALL.iter().position(|t| *t == tale).unwrap()] += 1;
        pauses.push(std::mem::take(&mut waited));
    }
    assert!(pauses[0] >= 99.0 && pauses[1..].iter().all(|p| *p >= 149.0));
    for (tale, n) in ALL.into_iter().zip(count) {
        assert_eq!(n == 0, tale.has_past() || tale == Tale::Photo, "{tale:?} {n} times");
    }
    memory.add(somebody(Feeling::Grudge));
    assert!(d.may(Tale::Grudge, &NOW, &memory) && !d.may(Tale::Thanks, &NOW, &memory));
}

#[test]
fn nothing_begins_in_a_mission_or_while_the_police_are_near() {
    let (mut d, memory) = (Director::new(1), Memory::default());
    let hunted = Now { stars: 2, ..NOW };
    for busy in [Now { mission: true, ..NOW }, hunted, Now { free: false, ..NOW }] {
        assert!((0..2000).all(|_| !d.tick(&busy, 1.0)) && d.pick(&busy, &memory).is_none());
    }
    // Somebody took a picture, but only as long as people still speak of it.
    assert!(!d.tick(&hunted, 1.0) && !d.tick(&NOW, 1.0));
    assert!(d.may(Tale::Photo, &NOW, &memory));
    (0..300).for_each(|_| _ = d.tick(&NOW, 1.0));
    assert!(!d.may(Tale::Photo, &NOW, &memory) && d.tick(&NOW, 1.0));

    let rain = Now { rain: 0.8, ..NOW };
    assert!(d.may(Tale::Busker, &NOW, &memory) && !d.may(Tale::Busker, &rain, &memory));
    let night = Now { hour: 2.0, ..NOW };
    assert!(d.may(Tale::Drunk, &night, &memory) && !d.may(Tale::Drunk, &NOW, &memory));
}

// ---- the way there ------------------------------------------------------------------------------------------------------

#[test]
fn ways_lead_over_pavements_and_lanes() {
    let w = ways();
    let (from, to) = (Vec2::new(850.0, 7.0), Vec2::new(893.0, 60.0));
    let path = w.walk(from, to);
    // Round the corner on the inside, and not through it.
    assert!(path.contains(&Vec2::new(893.0, 7.0)) && path.last().is_some_and(|p| p.distance(to) < 0.6), "{path:?}");
    // Over to the other side only at a corner.
    let over = w.walk(Vec2::new(450.0, 7.0), Vec2::new(450.0, -7.0));
    assert!(length(&over) > 400.0);

    // A car on the inside goes with the points; the place behind it is all the way round.
    let on = |x: f32| w.lane(Vec2::new(x, 2.0), Some(heading(Vec2::X))).expect("a lane");
    let there = length(&w.road(on(420.0), on(480.0)).expect("a road"));
    let back = length(&w.road(on(480.0), on(420.0)).expect("a road"));
    assert!((there - 60.0).abs() < 1.0 && back > 2000.0, "{there} {back}");
    assert!(w.kerbs.len() > 40);
    let spot = place::find(w, crate::tale::Needs::Kerb, 0.0, Vec2::new(450.0, 7.0), None, ON_FOOT, &mut Dice(1)).expect("a kerb");
    // The pavement is to the right of the cars.
    assert!((spot.walk - spot.at).dot(left(spot.way)) < -1.0 && spot.road.dot(left(spot.way)) > 0.99);
}

#[test]
fn a_driver_keeps_to_the_road_and_stops_at_its_end() {
    let w = ways();
    let from = w.lane(Vec2::new(620.0, 2.0), Some(heading(Vec2::X))).expect("a lane");
    let to = On { along: 50.0, ..w.lane(Vec2::new(860.0, 398.0), Some(heading(Vec2::NEG_X))).expect("a lane") };
    let to = On { at: along(&w.lanes[to.lane].path, 50.0), ..to };
    let line = w.road(from, to).expect("a road");
    let mut driver = Driver::new(line.clone());
    let mut pose = Stance { at: from.at, yaw: heading(from.way), speed: 0.0 };
    let (dt, mut t, mut fastest) = (0.05, 0.0, 0.0f32);
    while !driver.arrived(pose) {
        let feet = driver.step(pose, 13.0, 99.0, true, dt);
        let lock = 0.6 / (1.0 + (pose.speed.abs() / 15.0).powf(1.5));
        pose.yaw += pose.speed / 2.6 * (feet.steer * lock).tan() * dt;
        let push = if feet.drive < 0.0 { 9.0 } else { 5.0 };
        pose.speed = (pose.speed + feet.drive * push * dt).max(0.0);
        pose.at += forward(pose.yaw) * pose.speed * dt;
        (t, fastest) = (t + dt, fastest.max(pose.speed));
        assert!(onto(&line, pose.at).1.distance(pose.at) < 4.0, "off the road at {} after {t} s", pose.at);
        assert!(t < 120.0, "still {} m to go at {}", driver.left(), pose.at);
    }
    assert!(pose.at.distance(to.at) < 5.5 && fastest > 11.0 && fastest < 14.5, "{} {fastest}", pose.at);
    // It brakes for what stands in the way.
    let mut driver = Driver::new(line);
    let fast = Stance { at: from.at, yaw: heading(from.way), speed: 12.0 };
    assert!(driver.step(fast, 13.0, 6.0, true, dt).drive < -0.5);
    assert!((turn(3.0, -3.0) - (std::f32::consts::TAU - 6.0)).abs() < 1e-4);
}

#[test]
fn a_spot_knows_the_houses_from_the_road() {
    for seed in 1..30 {
        let needs = crate::tale::Needs::Pavement;
        // Not every draw hits the ring: the plugin asks again, too.
        let mut dice = Dice(seed);
        let mut draw = || place::find(ways(), needs, 2.0, Vec2::new(450.0, 7.0), Some(Vec2::X), ON_FOOT, &mut dice);
        let spot: Spot = (0..10).find_map(|_| draw()).expect("a place");
        let (_, middle, _) = onto(&[Vec2::ZERO, Vec2::new(WIDE, 0.0)], spot.at);
        assert!((middle - spot.at).normalize().dot(spot.road) > 0.99, "{spot:?}");
        assert!((ON_FOOT.0..ON_FOOT.1).contains(&spot.at.distance(Vec2::new(450.0, 7.0))));
    }
}

#[test]
fn the_dead_say_nothing() {
    for dead in [false, true] {
        let mut toy = Toy::new(Tale::Purse, false, 1);
        toy.go_to(0, 12.0);
        assert!(toy.until(60.0, |g| g.show.beat == Beat::Chase), "nobody was robbed");
        toy.said.clear();
        (toy.people[1].dead, toy.people[1].down) = (dead, true);
        toy.step();
        assert_eq!(toy.show.beat, Beat::Carry);
        assert_eq!(toy.said.iter().any(|t| t.starts_with("Take it!")), !dead);
    }
}

#[test]
fn a_long_way_home_is_not_cut_off() {
    let mut toy = Toy::new(Tale::Drunk, false, 1);
    toy.go_to(0, 2.0);
    toy.wait(150.0);
    toy.press("TAKE THEM HOME");
    let home = toy.show.goal.expect("a bed");
    // So slowly that the whole of it takes longer than a scene may last without the player.
    let speed = toy.hero.at.distance(home) / 400.0;
    toy.until(500.0, |g| {
        g.towards(home, speed, 0.5);
        false
    });
    assert_eq!(toy.how(), "home safe");
    assert!(toy.now > 420.0, "{}", toy.now);
}

// ---- the real city: what starts on a pavement starts in the town the player is in ---------------------------------------

/// Held against the exported city, both towns: a scene on a pavement begins beside the player, in Larkhaven when they stand there.
/// Without the exported city it passes by.
#[test]
fn a_pavement_scene_starts_in_the_town_the_player_is_in() {
    let folder = oc_city::export::folder();
    if !folder.join("graph.json").is_file() {
        eprintln!("skipped: no city at {}", folder.display());
        return;
    }
    let ways = Ways::read(&folder).unwrap();
    let heroes: Vec<Vec2> = ways.nodes.iter().copied().filter(|p| oc_city::outland::larkhaven(*p).is_some()).step_by(40).take(12).collect();
    assert!(heroes.len() >= 6, "{} heroes in Larkhaven", heroes.len());
    let (mut found, mut wrong) = (0, Vec::new());
    for hero in heroes {
        for seed in 0..40 {
            let mut dice = Dice(seed);
            if let Some(spot) = place::find(&ways, crate::tale::Needs::Pavement, 2.0, hero, None, (8.0, 24.0), &mut dice) {
                found += 1;
                if oc_city::outland::larkhaven(spot.at).is_none() {
                    wrong.push(format!("a scene for {hero} begins at {} in Port Wren", spot.at));
                }
            }
        }
    }
    assert!(found > 40, "only {found} scenes");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
