use crate::{
    batch::{Batch, Eye, Shapes},
    beast::{Kind, ahead, flat, lift},
    farm::{Farm, Key, Me, Now, Word},
    herd::{Doing, HURT_FOR, Herds, Hero, News, STEP, Senses, Wheels},
    jobs::{DOORS, Job, PIECE, SQUARE, When, Who, Work},
    places::{self, BULL_FIELD, DOORSTEP, GATES, LAND, NESTS, NOTES, PEN, PEN_DOOR, ROAD, SITES, gap, inside},
    rooms::{self, Herd, IN_BARN, MEADOW},
    solids,
};
use glam::{Vec2, Vec3};

const SEED: u64 = 7;

fn noon(hero: Option<Hero>, cars: &[Wheels]) -> Senses<'_> {
    Senses { hour: 12.0, rain: 0.0, hero, cars, eye: Vec3::new(-800.0, 2.0, 420.0) }
}
fn on_foot(at: Vec2) -> Hero {
    Hero { at, velocity: Vec2::ZERO, on_foot: true, free: true, feed: false }
}
/// Goes on for some seconds and gives what happened.
fn lives(herds: &mut Herds, s: &Senses, seconds: f32) -> Vec<News> {
    let mut out = Vec::new();
    (0..(seconds / STEP) as usize).for_each(|_| herds.advance(s, STEP, 0.0, &mut out));
    out
}
fn first(herds: &Herds, kind: Kind) -> usize {
    herds.list.iter().position(|b| b.f.kind == kind).unwrap()
}
fn when(seconds: f64) -> When {
    When { seconds, hours: 10.0 + seconds / 120.0 }
}

/// The farm with a player in it.
struct Play {
    farm: Farm,
    at: Vec2,
    seconds: f64,
    van: Wheels,
    tractor: Wheels,
    words: Vec<Word>,
}
impl Play {
    fn new() -> Play {
        let wheels = |(at, yaw): (Vec3, f32)| Wheels { at: flat(at), velocity: Vec2::ZERO, yaw, half: Vec2::new(1.0, 2.3), player: false };
        let (van, tractor) = (wheels(places::VAN), wheels(places::TRACTOR));
        Play { farm: Farm::new(SEED), at: Vec2::new(-780.0, 420.0), seconds: 1.0, van, tractor, words: Vec::new() }
    }
    fn now(&self) -> Now<'static> {
        let drives = self.van.player || self.tractor.player;
        Now {
            dt: STEP,
            when: when(self.seconds),
            hour: 10.0,
            rain: 0.0,
            me: Some(Me { at: lift(self.at, 0.0), yaw: 0.0, velocity: Vec2::ZERO, on_foot: !drives, free: true }),
            cars: &[],
            eye: lift(self.at, 2.0),
            mission: false,
            stars: 0,
            folk: Who::ALL.map(|w| Some(w.stands().0)),
            van: Some(self.van),
            tractor: Some(self.tractor),
        }
    }
    fn step(&mut self) {
        self.seconds += f64::from(STEP);
        self.farm.step(&self.now(), &mut self.words);
    }
    fn press(&mut self) -> Option<Key> {
        let key = self.farm.offer(&self.now())?.0;
        self.farm.press(key, &self.now(), &mut self.words);
        Some(key)
    }
    /// Asks until this is offered, and takes it.
    fn takes(&mut self, job: Job) {
        self.at = flat(job.who().stands().0) + Vec2::new(0.0, 1.0);
        for _ in 0..4 {
            if self.farm.offer(&self.now()).map(|o| o.0) == Some(Key::Take(job)) {
                break;
            }
            self.farm.work.offer = self.farm.work.offer.filter(|o| o.0 == job);
            if let Some(other) = job.who().jobs().iter().find(|j| **j != job) {
                self.farm.work.again[*other as usize] = 1e9;
            }
            self.press();
        }
        assert_eq!(self.press(), Some(Key::Take(job)));
        assert!(self.farm.work.on(job).is_some());
    }
    fn paid(&self) -> i64 {
        self.words.iter().map(|w| if let Word::Pay { amount, .. } = w { *amount } else { 0 }).sum()
    }
}

#[test]
fn work_pays_modestly_and_is_back_after_some_hours() {
    let mut work = Work::new(1);
    let mut all = 0;
    for job in Job::ALL {
        assert!(job.who().jobs().contains(&job));
        work.take(job);
        let paid = work.end(true, when(0.0)).unwrap();
        assert!((36..=95).contains(&paid), "{job:?} {paid}");
        all += paid;
    }
    // All of it together, which takes a good quarter of an hour.
    assert!(all < 330, "{all}");
    let said = work.talk(Who::Lowell, when(0.0), None);
    assert!(work.offered(Who::Lowell, when(0.0)).is_none() && !said.is_empty());
    let later = When { seconds: 900.0, hours: 16.5 };
    work.talk(Who::Lowell, later, Some("busy"));
    assert!(work.offered(Who::Lowell, later).is_none());
    work.talk(Who::Lowell, later, None);
    assert_eq!(work.offered(Who::Lowell, later), Some(Job::Sheep));
    // The eggs need a night.
    work.talk(Who::Agda, later, None);
    assert_eq!(work.offered(Who::Agda, later), Some(Job::Stray));
    work.talk(Who::Agda, later, None);
    assert_eq!(work.offered(Who::Agda, later), Some(Job::Stray));
}

#[test]
fn nothing_stands_where_people_stand_drive_and_look_for_eggs() {
    let free = |p: Vec2, room: f32| {
        let hit = places::solid().find(|b| {
            let (x, d) = (Vec2::new(b.yaw.cos(), -b.yaw.sin()), p - flat(b.at));
            let on = Vec2::new(d.dot(x), d.dot(ahead(b.yaw))).abs() - Vec2::new(b.size.x, b.size.z) / 2.0;
            on.max(Vec2::ZERO).length() < room && on.max_element() < room && b.at.y - b.size.y / 2.0 < 1.7 && b.at.y + b.size.y / 2.0 > 0.35
        });
        assert!(hit.is_none(), "{p} {:?}", hit.map(|b| (b.at, b.size)));
    };
    for w in Who::ALL {
        free(flat(w.stands().0), 0.35);
    }
    NOTES.iter().for_each(|n| free(n.0, 0.35));
    free(DOORSTEP, 0.35);
    free(flat(places::VAN.0), 1.1);
    free(flat(places::TRACTOR.0), 1.1);
    // From the street to the middle of the yard.
    (0..175).for_each(|i| free(Vec2::new(-608.0 - i as f32, 420.2), 1.6));
    // Everything stands on the farm's own land or beside its road, in the strip that the game's own test keeps free of the city.
    for b in places::solid() {
        assert!(gap(flat(b.at), &LAND) == 0.0 || gap(flat(b.at), &ROAD) < 10.0, "{}", b.at);
    }
    assert!(solids::solids().len() < 260 && SITES.iter().map(|s| s.shape.triangles()).sum::<usize>() < 24_000);
}

#[test]
fn rooms_are_joined_and_nobody_leaves_them() {
    for herd in Herd::ALL {
        let all = herd.rooms();
        for r in all.iter().skip(1) {
            assert!(inside(r.inner, &r.plot), "{herd:?} {}", r.inner);
            assert!(gap(r.outer, &all[r.up].plot) <= r.half + 0.1, "{herd:?} {}", r.outer);
        }
        let far = rooms::keep(all, Vec2::new(500.0, 500.0));
        assert!(gap(far, &LAND).min(gap(far, &ROAD)) < 2.0 && rooms::keep(all, far).distance(far) < 0.01);
    }
}

#[test]
fn the_clock_and_the_rain_move_the_herds() {
    let mut herds = Herds::new(SEED);
    let cows = |h: &Herds, room: usize| h.list.iter().filter(|b| b.herd == Herd::Cows && b.room == room).count();
    assert_eq!(cows(&herds, MEADOW), 13);
    herds.settle(23.0, 0.0);
    assert_eq!(cows(&herds, IN_BARN), 13);
    assert_eq!(herds.list.iter().filter(|b| b.doing == Doing::Away).count(), 10);
    assert!(herds.list.iter().filter(|b| b.herd == Herd::Sheep).all(|b| b.at().y > 590.0));
    herds.settle(15.0, 0.8);
    assert_eq!(cows(&herds, IN_BARN), 13);
}

#[test]
fn cows_walk_home_in_the_evening() {
    let mut herds = Herds::new(SEED);
    let s = Senses { hour: 20.0, ..noon(None, &[]) };
    // Awake already, so nobody is simply put there.
    herds.awake = true;
    lives(&mut herds, &s, 230.0);
    let home = herds.list.iter().filter(|b| b.herd == Herd::Cows && b.room == IN_BARN).count();
    assert!(home >= 9, "{home}");
}

#[test]
fn heads_go_up_at_a_horn_and_the_grazing_goes_on() {
    let mut herds = Herds::new(SEED);
    let s = noon(None, &[]);
    lives(&mut herds, &s, 0.2);
    let (cow, dog, time) = (first(&herds, Kind::Cow), first(&herds, Kind::Dog), herds.time);
    let b = &mut herds.list[cow];
    (b.doing, b.goal, b.until, b.f.down, b.f.speed) = (Doing::Graze, None, time + 60.0, 1.0, 0.0);
    // To her left.
    let at = b.at() + ahead(b.f.yaw + 0.8) * 20.0;
    let mut out = Vec::new();
    herds.heed(at, 35.0, &mut out);
    assert!(!out.iter().any(|n| matches!(n, News::Sound { name: "bark", .. })), "the dog is far away");
    lives(&mut herds, &s, 1.5);
    let b = &herds.list[cow];
    assert!(b.f.down < 0.05 && b.f.look > 0.6 && b.doing == Doing::Graze, "{} {} {:?}", b.f.down, b.f.look, b.doing);
    let down = (0..12).any(|_| {
        lives(&mut herds, &s, 1.0);
        herds.list[cow].f.down > 0.9
    });
    assert!(down, "back to the grass");
    let at = herds.list[dog].at() + Vec2::X * 9.0;
    (0..3).for_each(|_| herds.heed(at, 35.0, &mut out));
    let barks = out.iter().filter(|n| matches!(n, News::Sound { name: "bark", .. })).count();
    assert_eq!(barks, 1);
}

#[test]
fn the_bull_warns_and_then_knocks_over_whoever_stays_and_nobody_outside() {
    let mut herds = Herds::new(SEED);
    let i = first(&herds, Kind::Bull);
    herds.awake = true;
    let bull = herds.list[i].at();
    let outside = on_foot(Vec2::new(bull.x, BULL_FIELD.0.y - 1.0));
    let calm = lives(&mut herds, &noon(Some(outside), &[]), 8.0);
    assert!(!calm.iter().any(|n| matches!(n, News::Knock { .. })));
    let middle = (BULL_FIELD.0 + BULL_FIELD.1) / 2.0;
    let near = herds.list[i].at() + (middle - herds.list[i].at()).normalize_or(Vec2::X) * 7.0;
    let s = noon(Some(on_foot(near)), &[]);
    let warned = lives(&mut herds, &s, 1.0);
    assert!(herds.list[i].doing == Doing::Paw && !warned.iter().any(|n| matches!(n, News::Knock { .. })));
    let hit = lives(&mut herds, &s, 4.0);
    let knocks: Vec<_> =
        hit.iter().filter_map(|n| if let News::Knock { amount, push, .. } = n { Some((*amount, *push)) } else { None }).collect();
    assert!(knocks.len() == 1 && knocks[0].0 < 30.0 && knocks[0].1.length() > 5.0, "{knocks:?}");
}

#[test]
fn whoever_lies_down_or_sits_in_a_car_is_left_alone() {
    let mut herds = Herds::new(SEED);
    herds.awake = true;
    let knocks = |news: &[News]| news.iter().filter(|n| matches!(n, News::Knock { .. })).count();
    for (kind, near) in [(Kind::Bull, 5.0), (Kind::Goose, 1.5)] {
        let i = first(&herds, kind);
        let middle = if kind == Kind::Bull { (BULL_FIELD.0 + BULL_FIELD.1) / 2.0 } else { places::POND };
        let me = herds.list[i].at() + (middle - herds.list[i].at()).normalize_or(Vec2::X) * near;
        for hero in [Hero { free: false, ..on_foot(me) }, Hero { on_foot: false, ..on_foot(me) }] {
            let news = lives(&mut herds, &noon(Some(hero), &[]), 5.0);
            assert_eq!(knocks(&news), 0, "{kind:?}");
        }
    }
    // An angry goose gives up when its enemy gets into a car.
    let i = first(&herds, Kind::Goose);
    let me = on_foot(herds.list[i].at() + (places::POND - herds.list[i].at()).normalize_or(Vec2::X) * 3.0);
    lives(&mut herds, &noon(Some(me), &[]), 0.2);
    assert_eq!(herds.list[i].doing, Doing::Follow);
    lives(&mut herds, &noon(Some(Hero { on_foot: false, ..me }), &[]), 0.2);
    assert_ne!(herds.list[i].doing, Doing::Follow);
}

#[test]
fn a_cow_that_somebody_leans_on_goes_aside_and_a_slow_car_pushes_her() {
    let mut herds = Herds::new(SEED);
    herds.awake = true;
    let (at, yaw) = (herds.list[0].at(), herds.list[0].f.yaw);
    let me = on_foot(at + Vec2::new(yaw.cos(), -yaw.sin()) * 0.7);
    (herds.list[0].doing, herds.list[0].goal, herds.list[0].until) = (Doing::Lie, None, 999.0);
    lives(&mut herds, &noon(Some(me), &[]), 1.5);
    assert!(herds.list[0].at().distance(at) < 0.5);
    lives(&mut herds, &noon(Some(me), &[]), 6.0);
    assert!(herds.list[0].at().distance(me.at) > 1.3, "{}", herds.list[0].at().distance(me.at));
    let sheep = first(&herds, Kind::Sheep);
    let car = [Wheels { at: herds.list[sheep].at(), velocity: Vec2::Y, yaw: 0.0, half: Vec2::new(1.0, 2.2), player: true }];
    lives(&mut herds, &noon(None, &car), 0.5);
    let off = (herds.list[sheep].at() - car[0].at).abs();
    assert!(off.x > 1.2 || off.y > 2.4, "{off}");
}

#[test]
fn a_bucket_brings_the_herd_and_geese_defend_their_pond() {
    let mut herds = Herds::new(SEED);
    herds.awake = true;
    let cow = herds.list[0].at();
    let me = cow + (Vec2::new(-931.0, 403.0) - cow).clamp_length_max(8.0);
    lives(&mut herds, &noon(Some(Hero { feed: true, ..on_foot(me) }), &[]), 25.0);
    let come = herds.list.iter().filter(|b| b.herd == Herd::Cows && b.at().distance(me) < 7.0).count();
    assert!(come >= 3, "{come}");
    let goose = herds.list[first(&herds, Kind::Goose)].at();
    let news = lives(&mut herds, &noon(Some(on_foot(goose + Vec2::new(0.0, -2.0))), &[]), 12.0);
    let bites: Vec<f32> = news.iter().filter_map(|n| if let News::Knock { amount, .. } = n { Some(*amount) } else { None }).collect();
    assert!(!bites.is_empty() && bites.iter().all(|b| *b <= 2.0), "{bites:?}");
}

#[test]
fn whoever_is_hit_falls_and_gets_up_again() {
    let mut herds = Herds::new(SEED);
    herds.awake = true;
    let mut out = Vec::new();
    let cow = herds.list[0].f.at;
    herds.shot(cow + Vec3::new(30.0, 1.0, 0.0), cow + Vec3::new(0.6, 0.9, 0.0), true, &mut out);
    assert_eq!(out.iter().filter(|n| matches!(n, News::Harmed { player: true, .. })).count(), 1);
    assert_eq!(herds.list.iter().filter(|b| b.doing == Doing::Down).count(), 1);
    lives(&mut herds, &noon(None, &[]), HURT_FOR + 3.0);
    assert!(herds.list.iter().all(|b| b.up()));
    // A fist only makes a cow leave. A car throws her over, but not at a walking pace.
    let at = herds.list[1].f.at;
    herds.blow(at + Vec3::Y * 0.8, 0.2, true, true, &mut out);
    assert_eq!(herds.list[1].doing, Doing::Flee);
    let sheep = first(&herds, Kind::Sheep);
    let car = |at: Vec2, speed: f32| [Wheels { at, velocity: Vec2::Y * speed, yaw: 0.0, half: Vec2::new(1.0, 2.2), player: true }];
    let harmed = |news: &[News]| news.iter().any(|n| matches!(n, News::Harmed { .. }));
    for (speed, hit) in [(1.5, false), (9.0, true)] {
        let near = car(herds.list[sheep].at(), speed);
        assert_eq!(harmed(&lives(&mut herds, &noon(None, &near), STEP * 1.5)), hit, "{speed}");
    }
}

#[test]
fn far_away_nothing_happens_and_near_little_is_solid() {
    let mut herds = Herds::new(SEED);
    let mut out = Vec::new();
    let before: Vec<Vec2> = herds.list.iter().map(|b| b.at()).collect();
    (0..60).for_each(|_| herds.advance(&noon(None, &[]), STEP, 400.0, &mut out));
    assert!(out.is_empty() && !herds.awake && herds.list.iter().map(|b| b.at()).eq(before));
    assert_eq!(herds.bulk(Vec2::new(-931.0, 403.0)).count(), 0);
    herds.settle(23.0, 0.0);
    herds.awake = true;
    let solid = herds.bulk(Vec2::new(-850.0, 420.0)).count();
    assert!((8..=14).contains(&solid), "{solid}");
    assert_eq!(herds.bulk(Vec2::new(-700.0, 420.0)).count(), 0);
}

#[test]
fn the_same_seed_lives_the_same_day() {
    let day = |seed: u64| {
        let mut herds = Herds::new(seed);
        lives(&mut herds, &noon(Some(on_foot(Vec2::new(-800.0, 420.0))), &[]), 20.0);
        herds.list.iter().map(|b| b.at()).collect::<Vec<_>>()
    };
    assert_eq!(day(3), day(3));
    assert_ne!(day(3), day(4));
}

#[test]
fn the_dog_brings_nine_sheep_into_the_pen_in_time() {
    for seed in SEED..SEED + 3 {
        let mut play = Play::new();
        play.farm = Farm::new(seed);
        play.takes(Job::Sheep);
        play.at = Vec2::new(PEN.0.x - 2.0, PEN_DOOR[0] - 4.5);
        while play.farm.work.task.is_some() && play.seconds < 200.0 {
            if matches!(play.farm.offer(&play.now()), Some((Key::Dog(true), _))) {
                play.press();
            }
            play.step();
        }
        let (penned, all) = play.farm.herds.penned();
        assert!(penned == all && all == 9 && play.paid() >= 55, "{seed}: {penned} of {all} after {} s", play.seconds);
        // The gate does not shut in whoever went in with them, and falls shut when they have left.
        play.at = (PEN.0 + PEN.1) / 2.0;
        (0..60).for_each(|_| play.step());
        assert_eq!(play.farm.gates[5], (true, 1.0));
        play.at = PEN.0 - Vec2::new(4.0, 0.0);
        (0..60).for_each(|_| play.step());
        assert_eq!(play.farm.gates[5], (false, 0.0));
    }
}

#[test]
fn a_stray_cow_follows_the_bucket_home() {
    let mut play = Play::new();
    play.takes(Job::Stray);
    let cow = play.farm.herds.list[play.farm.herds.stray.unwrap()].at();
    assert!(inside(cow, &ROAD));
    // Slowly along the road in front of her.
    play.at = cow - Vec2::X * 3.0;
    while play.farm.work.task.is_some() && play.seconds < 200.0 {
        play.step();
        if play.at.x > -800.0 {
            play.at.x -= 1.1 * STEP;
        }
    }
    assert_eq!(play.paid(), 40, "{:?}", play.words.last());
}

#[test]
fn eight_eggs_are_found() {
    let mut play = Play::new();
    play.takes(Job::Eggs);
    for (i, nest) in NESTS.iter().enumerate() {
        play.at = flat(*nest);
        assert_eq!(play.press(), Some(Key::Egg(i)));
        play.step();
    }
    assert_eq!(play.paid(), 36);
}

#[test]
fn milk_goes_to_three_doors_and_a_knock_costs() {
    let mut play = Play::new();
    play.takes(Job::Milk);
    assert!(play.farm.lends_van());
    play.van.player = true;
    play.step();
    play.farm.knocked(3.0, &mut play.words);
    play.farm.knocked(9.0, &mut play.words);
    for (i, door) in DOORS.iter().enumerate() {
        (play.van.at, play.at) = (flat(door.1), flat(door.1));
        assert_eq!(play.press(), Some(Key::Unload(i)));
        play.step();
    }
    assert!(play.paid() == 89 && !play.farm.lends_van(), "{}", play.paid());
}

#[test]
fn the_tractor_darkens_the_field() {
    let mut play = Play::new();
    play.takes(Job::Field);
    let corner = play.farm.work.on(Job::Field).unwrap().corner;
    assert!(inside(corner, &places::PLOUGH_FIELD) && inside(corner + Vec2::new(24.0, 40.0), &places::PLOUGH_FIELD));
    (play.tractor.player, play.tractor.velocity, play.tractor.yaw) = (true, Vec2::Y * 4.0, 0.0);
    'field: for x in 0..PIECE[0] {
        for z in 0..PIECE[1] * 4 {
            play.tractor.at = corner + Vec2::new((x as f32 + 0.5) * SQUARE, z as f32 + 2.5);
            play.at = play.tractor.at;
            play.step();
            if play.farm.work.task.is_none() {
                break 'field;
            }
        }
    }
    assert_eq!(play.paid(), 75);
    assert!(play.farm.work.harrowed.is_some());
}

#[test]
fn work_needs_its_vehicle_and_no_key_gives_it_up_at_once() {
    let mut play = Play::new();
    play.at = flat(Who::Pim.stands().0) + Vec2::Y;
    let home = play.van.at;
    (play.van.at, play.tractor.at) = (Vec2::new(0.0, 0.0), Vec2::new(-500.0, 420.0));
    play.step();
    assert_eq!(play.press(), Some(Key::Talk(Who::Pim)));
    assert!(
        play.farm.work.offer.is_none() && matches!(play.words.last(), Some(Word::Say { text, .. }) if text.contains("gone for a drive"))
    );
    play.van.at = home;
    play.step();
    play.press();
    assert_eq!(play.press(), Some(Key::Take(Job::Milk)));
    // The key is still down, or pressed twice.
    play.step();
    assert_eq!(play.press(), None);
    (0..120).for_each(|_| play.step());
    assert_eq!(play.press(), Some(Key::GiveUp));
    assert!(play.farm.work.task.is_none() && play.paid() == 0);
    // The tractor goes up in flames.
    play.tractor.at = flat(places::TRACTOR.0);
    play.step();
    play.takes(Job::Field);
    let mut now = play.now();
    now.tractor = None;
    (0..120).for_each(|_| play.farm.step(&now, &mut play.words));
    let again = play.farm.work.again[Job::Field as usize];
    assert!(play.farm.work.task.is_none() && again > now.when.hours + 5.0 && play.paid() == 0, "{again}");
}

#[test]
fn who_hurts_an_animal_before_witnesses_gets_no_work() {
    let mut play = Play::new();
    play.takes(Job::Eggs);
    play.farm.news.push(News::Harmed { at: Vec2::new(-990.0, 340.0), player: true });
    play.step();
    assert!(play.farm.work.task.is_some());
    play.farm.news.push(News::Harmed { at: play.at, player: true });
    play.step();
    assert!(play.farm.work.task.is_none() && play.paid() == 0);
    play.at = flat(Who::Pim.stands().0) + Vec2::Y;
    assert_eq!(play.press(), Some(Key::Talk(Who::Pim)));
    assert!(play.farm.work.offer.is_none());
}

#[test]
fn gates_open_and_never_shut_on_anybody() {
    let mut play = Play::new();
    let g = GATES[2];
    play.at = (g.post + g.end) / 2.0 - Vec2::Y;
    assert_eq!(solids::gates(&play.farm).count(), 6);
    assert_eq!(play.press(), Some(Key::Gate(2)));
    play.step();
    assert_eq!(solids::gates(&play.farm).count(), 5);
    (0..40).for_each(|_| play.step());
    assert_eq!(play.farm.gates[2], (true, 1.0));
    // Now it hangs beside the way in.
    let (at, half, _) = play.farm.wing(2);
    assert!((at - (g.post + g.end) / 2.0).length() > half);
    play.at = g.post + (g.end - g.post) * 0.3;
    play.press();
    assert!(play.farm.gates[2].0);
    play.at = g.post - Vec2::Y;
    play.press();
    assert!(!play.farm.gates[2].0);
    // Somebody walks into it while it swings: it waits, and nobody stands in a solid.
    play.at = (g.post + g.end) / 2.0;
    (0..60).for_each(|_| play.step());
    assert!(!play.farm.gates[2].0 && play.farm.gates[2].1 > 0.0 && solids::gates(&play.farm).all(|s| s.0 != 2));
    play.at.y -= 2.0;
    (0..5).for_each(|_| play.step());
    assert_eq!(play.farm.gates[2], (false, 0.0));
}

#[test]
fn the_picture_stays_small() {
    let play = Play::new();
    let at = Vec3::new(-925.0, 2.0, 345.0);
    let eye = Eye { at, forward: Vec3::Z, time: 1.0 };
    let mut batch = Batch::default();
    play.farm.draw(&Shapes::default(), &eye, None, 1.0, &mut batch);
    assert!(!batch.indices.is_empty() && batch.indices.len() < 3 * 26_000, "{}", batch.indices.len() / 3);
    assert_eq!(batch.positions.len(), batch.colours.len());
}
