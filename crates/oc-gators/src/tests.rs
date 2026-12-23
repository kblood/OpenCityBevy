//! The rules without the game: the wetland's own ground, a hollow with the park lake, and nobody but who the test puts there.

use crate::{
    draw::{self, Light},
    mind::{BITE, Does, GAPES, Gator, HOLDS, LOOKS, PRESSES, RUNS, WARNS},
    model,
    pack::{Models, Pack},
    places::{DENS, FIRST, Home, Kind, MAUD, Part, SITES, bed as ground, boards, lets_go, nest, put_down},
    tasks::{Deed, Done, EYES, Job, Leg, Tasks},
    wants::{Hero, Mover, News, Senses, Snapped, Told},
};
use glam::{Vec2, Vec3};
use oc_beasts::{
    Batch, Eye, STEP,
    luck::{ahead, flat, lift, yaw_of},
    picture::faults,
};
use oc_city::{
    collide::{Kind as Solid, LAKE, Obb, Shore, World},
    outland::{self, LANDING, SEA, marsh},
};

const POND: f32 = -0.25;

fn ring(p: Vec2) -> f32 {
    ((p - LAKE.0) / LAKE.1).length()
}
/// Streets, the lake's hollow, the wetland, and deep sea round the islands.
pub fn bed(p: Vec2) -> f32 {
    if marsh(p) || p.x > 660.0 { outland::bed(p, -20.0) } else { -2.0 * (1.0 - ring(p)).max(0.0) }
}
pub fn still(p: Vec2) -> f32 {
    if marsh(p) || p.x > 660.0 {
        SEA
    } else if ring(p) < 1.0 {
        POND
    } else {
        -100.0
    }
}
pub fn wild() -> World {
    let mut world = World::from_boxes(Vec::new());
    world.shore = Some(Shore { bed, wheels: |p, _| p });
    world
}

struct Scene {
    world: World,
    models: Models,
    pack: Pack,
    tasks: Tasks,
    hero: Option<Hero>,
    movers: Vec<Mover>,
    flames: Vec<Vec3>,
    eye: Vec3,
    day: u32,
    hour: f32,
}
impl Scene {
    fn new(eye: Vec2) -> Scene {
        let world = wild();
        let mut pack = Pack::new(7);
        pack.settle(&world);
        Scene {
            world,
            models: Models::default(),
            pack,
            tasks: Tasks::default(),
            hero: None,
            movers: Vec::new(),
            flames: Vec::new(),
            eye: lift(eye, 4.0),
            day: 1,
            hour: 14.0,
        }
    }
    /// One of them on its bank or in its water, with nobody near.
    fn with(den: usize, wet: bool) -> Scene {
        let mut s = Scene::new(DENS[den].land + Vec2::new(0.0, 40.0));
        s.run(0.1);
        let home = s.sensed(|s| DENS[den].home(s)).expect("it has no home");
        let d = DENS[den];
        let id = FIRST + den as u32;
        let new = Gator::new(id, d.kind, d.part, d.length, home, wet, &mut s.pack.luck);
        *s.pack.get_mut(id).expect("it is not there") = new;
        s
    }
    fn sensed<T>(&self, f: impl FnOnce(&Senses) -> T) -> T {
        f(&self.senses())
    }
    fn senses(&self) -> Senses<'_> {
        Senses {
            solids: &self.world,
            water: &still,
            eye: self.eye,
            hero: self.hero,
            movers: &self.movers,
            flames: &self.flames,
            day: self.day,
            hour: self.hour,
            rain: 0.0,
            cloud: 0.0,
        }
    }
    fn step(&mut self, told: &mut Told) {
        let s = Senses {
            solids: &self.world,
            water: &still,
            eye: self.eye,
            hero: self.hero,
            movers: &self.movers,
            flames: &self.flames,
            day: self.day,
            hour: self.hour,
            rain: 0.0,
            cloud: 0.0,
        };
        self.tasks.step(&s, &mut self.pack, None, told);
        self.pack.step(&self.models, &s, told, STEP);
    }
    /// What happened, and in which step.
    fn run(&mut self, seconds: f32) -> Vec<(usize, News)> {
        let mut all = Vec::new();
        for i in 0..steps(seconds) {
            let mut told = Told::default();
            self.step(&mut told);
            all.extend(told.0.into_iter().map(|n| (i, n)));
        }
        all
    }
    fn until(&mut self, seconds: f32, fits: impl Fn(&Scene) -> bool) -> bool {
        (0..steps(seconds)).any(|_| {
            self.step(&mut Told::default());
            fits(self)
        })
    }
    fn den(&self, i: usize) -> &Gator {
        self.pack.get(FIRST + i as u32).expect("it is gone")
    }
    fn stands(&self, p: Vec2) -> Hero {
        let at = lift(p, self.world.ground(p, 3.0, 0.0));
        Hero { at, yaw: 0.0, on_foot: true, swims: false, busy: false, cuffed: false }
    }
    /// On the land side of one, so far from its middle.
    fn before(&self, den: usize, far: f32) -> Hero {
        let home = self.den(den).home;
        self.stands(flat(home.bank) + inland(&home) * far)
    }
    fn talks(&mut self) -> Vec<News> {
        self.hero = Some(Hero { at: MAUD + Vec3::Z, ..self.stands(flat(MAUD)) });
        self.eye = MAUD;
        self.does(Deed::Talk)
    }
    /// The key, if the prompt offers this.
    fn does(&mut self, deed: Deed) -> Vec<News> {
        let offered = self.sensed(|s| self.tasks.offer(s, &self.pack, true));
        assert_eq!(offered.map(|o| o.2), Some(deed));
        let mut told = Told::default();
        let Scene { world, tasks, pack, .. } = self;
        let s = Senses {
            solids: world,
            water: &still,
            eye: self.eye,
            hero: self.hero,
            movers: &self.movers,
            flames: &self.flames,
            day: self.day,
            hour: self.hour,
            rain: 0.0,
            cloud: 0.0,
        };
        tasks.act(deed, &s, pack, &mut told);
        told.0
    }
}
fn inland(home: &Home) -> Vec2 {
    (flat(home.bank) - home.water).normalize()
}
fn steps(seconds: f32) -> usize {
    (seconds / STEP) as usize
}
fn swims(p: Vec2) -> Hero {
    Hero { at: lift(p, SEA - 1.2), yaw: 0.0, on_foot: true, swims: true, busy: false, cuffed: false }
}
fn first(all: &[(usize, News)], fits: impl Fn(&News) -> bool) -> Option<usize> {
    all.iter().find(|n| fits(&n.1)).map(|n| n.0)
}
fn bites(n: &News) -> bool {
    matches!(n, News::Bite { .. })
}
fn tells(n: &News) -> bool {
    matches!(n, News::Tell(_))
}
fn paid(all: &[News]) -> i64 {
    all.iter().map(|n| if let News::Pay { amount, .. } = n { *amount } else { 0 }).sum()
}
fn boat(at: Vec2, yaw: f32, speed: f32) -> Mover {
    let half = Vec3::new(1.2, 0.8, 2.6);
    Mover { at: lift(at, SEA), yaw, velocity: ahead(yaw) * speed, half, boat: true, lamps: true, player: true }
}

// ---- where they are -----------------------------------------------------------------------------------------------------

#[test]
fn each_has_a_bank_and_water_and_none_is_where_people_bathe() {
    let s = Scene::new(Vec2::ZERO);
    for (i, d) in DENS.iter().enumerate() {
        let home = s.sensed(|s| d.home(s)).unwrap_or_else(|| panic!("den {i} has no home"));
        assert!(home.bank.y > home.level && home.bank.y < home.level + 0.8, "den {i} lies at {}", home.bank);
        assert!(ground(&s.world, home.water, home.level) < home.level - 0.2, "den {i} has no water");
        let p = home.water;
        let fresh = ring(p) < 1.0 || marsh(p) && p.x < 540.0;
        let salt = marsh(p) && p.x > 500.0 || p.x > 760.0;
        assert!(if d.kind == Kind::Alligator { fresh } else { salt }, "den {i} is in the wrong water");
        // The beach and the bay before it, south of the wetland.
        let bay = (600.0..760.0).contains(&p.x) && p.y > -690.0 - home.leash;
        assert!(!bay, "den {i} is at the beach");
    }
    let of = |part| DENS.iter().filter(|d| d.part == part).count();
    assert_eq!((of(Part::Landlord), of(Part::Mother), of(Part::Stray)), (1, 1, 0));
}

#[test]
fn boards_stand_dry_and_are_read_from_the_front_only() {
    let world = wild();
    let all = boards(&world);
    assert_eq!(all.len(), 7);
    for b in &all {
        assert!(b.at.y > SEA + 0.25, "{} stands in the water at {}", b.words, b.at);
        let front = lift(ahead(b.yaw), 0.0) * 1.5;
        assert!(b.is_read_from(b.at + front) && !b.is_read_from(b.at - front));
    }
}

#[test]
fn they_come_with_the_player_and_are_the_same_each_time() {
    let mut far = Scene::new(Vec2::ZERO);
    assert!(far.run(2.0).is_empty() && far.pack.all.is_empty());
    let track = || {
        let mut s = Scene::new(Vec2::new(176.0, -900.0));
        s.hero = Some(s.stands(Vec2::new(150.0, -935.0)));
        s.run(20.0);
        s.pack.all.iter().map(|g| (g.id, g.beast.at)).collect::<Vec<_>>()
    };
    let one = track();
    assert!(one.len() >= 6 && one == track());
    let mut s = Scene::new(DENS[8].land);
    s.run(0.1);
    let (at, _) = s.pack.nest.expect("the mother has no nest");
    assert!(at.y > SEA + 0.2 && at == nest(&s.den(8).home, &s.world));
    s.eye = Vec3::ZERO;
    s.run(1.0);
    assert!(s.pack.all.is_empty() && s.pack.nest.is_none());
}

// ---- danger, and its signs ----------------------------------------------------------------------------------------------

#[test]
fn on_land_it_hisses_first_and_then_bites_once() {
    let mut s = Scene::with(5, false);
    s.hero = Some(s.before(5, 9.0));
    assert!(!s.run(4.0).iter().any(|n| tells(&n.1)), "nobody is near");
    s.hero = Some(s.before(5, 2.5));
    let all = s.run(6.0);
    let hiss = first(&all, |n| matches!(n, News::Sound { name: "gator", .. })).expect("no hiss");
    let (warned, bitten) = (first(&all, tells).expect("no words"), first(&all, bites).expect("no bite"));
    assert!(bitten - warned.max(hiss) >= steps(WARNS), "{bitten} comes too soon after {warned}");
    let [News::Bite { amount, last: false, push, .. }] = all.iter().map(|n| n.1.clone()).filter(bites).collect::<Vec<_>>()[..] else {
        panic!("one bite, and not the last")
    };
    assert!(amount == BITE && push.length() > 2.0);
}

#[test]
fn who_runs_gets_away_and_it_is_out_of_breath() {
    let mut s = Scene::with(5, false);
    s.hero = Some(s.before(5, 2.6));
    assert!(s.until(6.0, |s| s.den(5).does == Does::Lunges));
    let (from, way) = (s.den(5).here(), inland(&s.den(5).home));
    let mut far: f32 = 0.0;
    for _ in 0..steps(6.0) {
        let p = flat(s.hero.unwrap().at) + way * 7.0 * STEP;
        s.hero = Some(s.stands(p));
        let mut told = Told::default();
        s.step(&mut told);
        assert!(!told.0.iter().any(bites));
        far = far.max(s.den(5).here().distance(from));
        if s.den(5).does == Does::Winded {
            break;
        }
    }
    assert!(s.den(5).does == Does::Winded && far > 4.0 && far < RUNS + 1.0, "it ran {far} m");
}

#[test]
fn in_the_water_there_are_bubbles_birds_and_a_hiss_before_it_comes() {
    let mut s = Scene::with(5, true);
    let water = s.den(5).home.water;
    s.hero = Some(swims(water + Vec2::X * 5.0));
    let all = s.run(25.0);
    let bitten = first(&all, bites).expect("a swimmer is left alone");
    let sound = |name| first(&all, |n| matches!(n, News::Sound { name: x, .. } if *x == name)).unwrap_or(usize::MAX);
    assert!(sound("bubbles") + steps(LOOKS + GAPES) <= bitten + 2, "too soon after the bubbles");
    assert!(sound("flutter") < bitten && sound("gator") + steps(GAPES) <= bitten + 2);
    assert!(first(&all, tells).is_some_and(|t| t + steps(LOOKS) < bitten));
}

#[test]
fn the_struggle_ends_with_the_key_or_with_time() {
    for presses in [PRESSES, 0] {
        let mut s = Scene::with(5, true);
        let water = s.den(5).home.water;
        s.hero = Some(swims(water + Vec2::X * 5.0));
        assert!(s.until(25.0, |s| s.pack.holder().is_some()));
        let mut told = Told::default();
        (0..presses).for_each(|_| s.pack.press(&mut told));
        assert_eq!(s.pack.holder().is_none(), presses > 0);
        let all = s.run(HOLDS + 0.3);
        assert!(s.pack.holder().is_none(), "it never lets go");
        let hurt: f32 = all.iter().map(|n| if let News::Bite { amount, .. } = n.1 { amount } else { 0.0 }).sum();
        assert!(if presses > 0 { hurt == 0.0 } else { (9.0..20.0).contains(&hurt) }, "{hurt}");
        assert!(!all.iter().any(|n| matches!(n.1, News::Bite { last: true, .. })), "the first time is a warning");
        // Time to get out.
        assert!(!s.run(10.0).iter().any(|n| bites(&n.1)));
    }
}

#[test]
fn who_is_busy_or_up_on_a_deck_or_in_a_boat_is_safe() {
    let mut s = Scene::with(5, false);
    s.hero = Some(Hero { busy: true, ..s.before(5, 2.5) });
    assert!(!s.run(8.0).iter().any(|n| bites(&n.1)));
    for change in [|h: &mut Hero| h.at.y = SEA + 1.1, |h: &mut Hero| h.on_foot = false, |h: &mut Hero| h.busy = true] {
        let mut s = Scene::with(5, true);
        let mut h = swims(s.den(5).home.water + Vec2::X * 4.0);
        h.swims = false;
        change(&mut h);
        s.hero = Some(h);
        assert!(!s.run(30.0).iter().any(|n| bites(&n.1)));
    }
}

#[test]
fn a_blow_a_boat_a_flare_and_a_shot_drive_it_off() {
    for way in 0..4 {
        let mut s = Scene::with(5, false);
        s.hero = Some(s.before(5, 4.2));
        s.run(1.0);
        assert_eq!(s.den(5).does, Does::Warns);
        let (snout, here) = (s.den(5).snout(), s.den(5).here());
        let mut told = Told::default();
        match way {
            0 => {
                assert!(s.pack.blow(snout, false, &mut told) && s.den(5).does == Does::Warns);
                assert!(s.pack.blow(snout, false, &mut told));
            }
            1 => s.movers = vec![boat(here + Vec2::new(0.0, 5.0), 1.6, 8.0)],
            2 => s.flames = vec![snout + Vec3::Z * 5.0],
            _ => _ = s.pack.shot(snout + Vec3::Y * 9.0, snout, |_| false, 1, &mut told),
        }
        assert!(s.until(12.0, |s| s.den(5).in_water()), "{way} does not drive it off");
        s.movers.clear();
        s.flames.clear();
        s.hero = Some(swims(s.den(5).home.water + Vec2::X * 5.0));
        assert!(!s.run(15.0).iter().any(|n| bites(&n.1)), "{way} is forgotten at once");
    }
}

#[test]
fn crocodiles_and_small_ones_go_away_and_the_mother_does_not_go_far() {
    for den in [15, 6] {
        let mut s = Scene::with(den, false);
        s.hero = Some(s.before(den, 8.0));
        assert!(s.until(15.0, |s| s.den(den).in_water()), "den {den} stays");
        assert!(!s.run(20.0).iter().any(|n| bites(&n.1)));
    }
    let mut s = Scene::with(8, false);
    s.hero = Some(s.before(8, 5.0));
    let all = s.run(3.0);
    assert!(first(&all, |n| matches!(n, News::Tell(t) if t.contains("NEST"))).is_some());
    let bank = flat(s.den(8).home.bank);
    s.hero = Some(s.before(8, 30.0));
    for _ in 0..steps(8.0) {
        s.step(&mut Told::default());
        assert!(s.den(8).here().distance(bank) < 14.0);
    }
}

#[test]
fn it_is_slow_when_it_is_cool() {
    let mut s = Scene::new(Vec2::ZERO);
    let warm = s.senses().warm();
    s.hour = 4.0;
    let night = s.senses().warm();
    let rain = Senses { rain: 1.0, cloud: 1.0, ..s.senses() }.warm();
    assert!(warm > 0.95 && night < 0.75 && rain < night && rain >= 0.5);
}

// ---- the hunt -----------------------------------------------------------------------------------------------------------

#[test]
fn only_a_plain_alligator_in_the_season_dies() {
    let shoot = |den: usize, open: bool| {
        let mut s = Scene::with(den, false);
        let snout = s.den(den).snout();
        let hit = s.pack.shot(snout + Vec3::Y * 9.0, snout, |_| open, s.day, &mut Told::default()).expect("missed");
        assert_eq!((hit.id, hit.kind), (FIRST + den as u32, DENS[den].kind));
        (s, hit)
    };
    assert!(!shoot(5, false).1.dead);
    for den in [8, 10, 15] {
        let hit = shoot(den, true).1;
        // Even if somebody opened a season for crocodiles.
        assert!(!hit.dead && hit.defence == (den == 10), "den {den}");
        assert_eq!(hit.name == "alligator", den == 10, "the hunt takes den {den} for {}", hit.name);
    }
    let (mut s, hit) = shoot(5, true);
    assert!(hit.dead && !hit.defence);
    s.run(3.0);
    // Where the hunt puts it, and then it is gone for some days.
    let roof = lift(DENS[5].land, 3.0);
    s.pack.haul(hit.id, roof, 1.0, true);
    s.run(0.5);
    assert!(s.den(5).beast.at == roof && s.den(5).hidden);
    s.pack.taken(hit.id);
    s.run(2.0);
    assert!(s.pack.get(hit.id).is_none());
    s.day += 3;
    s.run(2.0);
    assert!(s.pack.get(hit.id).is_some());
}

#[test]
fn a_wounded_one_may_be_finished_after_the_season_until_it_has_healed() {
    // In the body, where a long one needs three.
    let shoot = |s: &mut Scene, open: bool| {
        let at = s.den(5).beast.at;
        s.pack.shot(at + Vec3::Y * 9.0, at, |_| open, s.day, &mut Told::default()).expect("missed").dead
    };
    let mut s = Scene::with(5, false);
    assert!(!shoot(&mut s, true) && !shoot(&mut s, false) && shoot(&mut s, false));
    let mut s = Scene::with(5, false);
    assert!(!shoot(&mut s, true));
    s.pack.get_mut(FIRST + 5).unwrap().heals = 0.05;
    s.run(0.2);
    assert!(s.den(5).wounds == 0 && (0..4).all(|_| !shoot(&mut s, false)), "it dies out of season");
}

#[test]
fn a_shot_in_need_is_no_poaching() {
    let mut s = Scene::with(5, true);
    s.hero = Some(swims(s.den(5).home.water + Vec2::X * 5.0));
    assert!(s.until(25.0, |s| s.pack.holder().is_some()));
    let middle = s.den(5).beast.at;
    let hit = s.pack.shot(middle + Vec3::Y * 5.0, middle, |_| true, 1, &mut Told::default()).expect("missed");
    assert!(hit.defence && !hit.dead && s.pack.holder().is_none());
}

// ---- the trapper --------------------------------------------------------------------------------------------------------

#[test]
fn a_stray_is_tired_taped_carried_and_let_go() {
    let mut s = Scene::new(flat(MAUD));
    s.hour = 10.0;
    s.talks();
    assert_eq!(s.tasks.mark(&s.pack), Some(SITES[0].at));
    s.hero = None;
    s.eye = lift(SITES[0].at + Vec2::X * 20.0, 2.0);
    s.run(0.5);
    let at = s.pack.all.iter().find(|g| g.part == Part::Stray).expect("nobody lies on the road").beast.at;
    s.hero = Some(s.stands(flat(at) + Vec2::X * 2.0));
    let tired = |s: &Scene| s.pack.all.iter().any(|g| g.part == Part::Stray && g.does == Does::Winded);
    assert!(s.until(12.0, tired), "it never gets tired");
    let p = s.pack.nearest("stray", at).unwrap();
    s.hero = Some(s.stands(flat(p) + Vec2::X * 1.2));
    s.does(Deed::Tape);
    s.run(0.3);
    s.does(Deed::Carry);
    // Put down on the way, and taken up again.
    s.run(0.3);
    s.does(Deed::PutDown);
    s.run(0.3);
    s.does(Deed::Carry);
    let mut round = (0..240).map(|i| LANDING.at + ahead(i as f32 * 0.26) * (6.0 + 0.1 * i as f32));
    let shore = round.find(|p| lets_go(&s.world, lift(*p, bed(*p))) && bed(*p) > SEA).expect("no shore");
    s.hero = Some(s.stands(shore));
    s.eye = s.hero.unwrap().at;
    s.run(0.3);
    assert!(s.pack.nearest("stray", at).unwrap().distance(s.eye) < 1.6, "it is not in their arms");
    let news = s.does(Deed::LetGo);
    assert_eq!((paid(&news), s.tasks.done.caught, &s.tasks.job), (160, 1, &Job::None));
    assert!(s.pack.all.iter().all(|g| g.part != Part::Stray));
    // Once a day is enough.
    s.talks();
    assert_eq!(s.tasks.job, Job::None);
    s.day += 1;
    s.talks();
    assert!(matches!(s.tasks.job, Job::Stray { site: 1, .. }));
}

#[test]
fn eyes_are_counted_by_boat_at_night_and_none_twice() {
    let mut s = Scene::new(flat(MAUD));
    s.hour = 22.0;
    s.talks();
    assert!(matches!(s.tasks.job, Job::Count { .. }));
    s.hero = None;
    let mut all = Vec::new();
    for den in [2, 3, 4, 5, 6, 7, 9, 13, 14] {
        s.eye = lift(DENS[den].water, 2.0);
        s.movers.clear();
        s.run(1.0);
        let Some(at) = s.pack.nearest("alligator", s.eye) else { panic!("nobody at den {den}") };
        let from = flat(at) - Vec2::Y * 12.0;
        let dark = Mover { lamps: false, ..boat(from, yaw_of(Vec2::Y), 0.0) };
        s.movers = vec![dark];
        let before = s.tasks.job.clone();
        s.run(0.4);
        assert_eq!(s.tasks.job, before, "without a lamp nobody sees them");
        s.movers[0].lamps = true;
        all.extend(s.run(0.8).into_iter().map(|n| n.1));
        if s.tasks.job == Job::None {
            break;
        }
    }
    assert_eq!((paid(&all), s.tasks.done.count_day), (190, Some(1)), "of {EYES}");

    let mut s = Scene::new(flat(MAUD));
    s.hour = 3.0;
    s.day = 5;
    s.talks();
    s.tasks.job = Job::Count { seen: vec![1002, 1003], night: 4 };
    s.hour = 6.0;
    let all: Vec<News> = s.run(0.2).into_iter().map(|n| n.1).collect();
    assert_eq!((paid(&all), s.tasks.done.count_day), (30, Some(4)));
}

#[test]
fn one_picture_of_the_landlord_is_paid_for() {
    let mut s = Scene::with(10, false);
    let mut told = Told::default();
    let eye = s.den(10).beast.at + Vec3::new(-15.0, 1.6, 0.0);
    // Its own body is a solid of the game, too.
    let bodies: Vec<_> = s.pack.solids(&s.models, eye).collect();
    bodies.into_iter().for_each(|(key, body)| s.world.put(u64::from(key), body));
    let picture = |forward: Vec3, fov: f32| Snapped { eye, forward, fov: fov.to_radians() };
    let good = picture(Vec3::X, 64.0);
    let beside = |degrees: f32| lift(ahead(yaw_of(Vec2::X) + degrees.to_radians()), 0.0);
    for (none, why) in [
        (picture(Vec3::NEG_X, 64.0), "behind the back"),
        (picture(beside(40.0), 64.0), "beside the frame"),
        (picture(beside(20.0), 20.0), "beside the frame of a longer lens"),
    ] {
        s.tasks.snapped(&none, &s.world, &s.pack, &s.models, &mut told);
        assert!(told.0.is_empty() && !s.tasks.done.giant, "{why}");
    }
    // From inside a cabin there is only its wall, near the camera or near the animal.
    for off in [1.5, 11.0] {
        s.world.put(1, Obb::new(eye + Vec3::X * off, Vec3::new(0.2, 5.0, 8.0), 0.0, 0.0, Solid::Solid));
        s.tasks.snapped(&good, &s.world, &s.pack, &s.models, &mut told);
        assert!(told.0.is_empty() && !s.tasks.done.giant, "through a wall at {off}");
        s.world.remove(1);
    }
    s.tasks.snapped(&good, &s.world, &s.pack, &s.models, &mut told);
    s.tasks.snapped(&good, &s.world, &s.pack, &s.models, &mut told);
    assert_eq!((paid(&told.0), s.tasks.done.giant), (150, true));
    let saved = serde_json::to_string(&s.tasks.done).unwrap();
    assert_eq!(serde_json::from_str::<Done>(&saved).unwrap(), s.tasks.done);
    assert_eq!(serde_json::from_str::<Done>("{}").unwrap(), Done::default());
}

// ---- the picture --------------------------------------------------------------------------------------------------------

#[test]
fn the_shapes_are_whole_in_every_pose() {
    let all = [
        ("alligator", model::alligator()),
        ("crocodile", model::crocodile()),
        ("giant", model::giant()),
        ("hatchling", model::hatchling()),
        ("egret", model::egret()),
        ("duck", model::duck()),
        ("boar", model::boar()),
    ];
    for (name, m) in &all {
        // What is eaten goes with a splash: nobody ever sees it lie there, or buck.
        let eaten = ["duck", "boar"].contains(name);
        let never = |f: &String| eaten && (f.starts_with("Limp") || f.starts_with("Buck"));
        let found: Vec<String> = faults(m).into_iter().filter(|f| !never(f)).collect();
        assert_eq!(found, Vec::<String>::new(), "{name}");
    }
    for m in [model::nest(), model::board()] {
        assert!(m.points().0 < 900 && m.points().1 > 0);
    }
    // The one has a broad snout, the other a narrow one.
    assert!(model::alligator_measures().snout > 1.8 * model::crocodile_measures().snout);
}

#[test]
fn a_lamp_finds_their_eyes_and_far_away_nothing_is_drawn() {
    let mut s = Scene::with(5, false);
    s.hour = 23.0;
    let (at, mut batch) = (s.den(5).beast.at, Batch::new(30_000));
    let from = flat(at) - Vec2::X * 14.0;
    let mut draws = |movers: &[Mover], eye: Vec3| {
        batch.clear();
        let eye = Eye { at: eye, forward: (at - eye).normalize(), time: 0.0 };
        draw::all(&s.pack, &s.models, &eye, &Light { dark: true, movers, on_foot: None }, 1.0, &mut batch);
        (batch.positions.len(), batch.colours.iter().filter(|c| c[3] == 13).count())
    };
    let near = lift(from, 1.0);
    let lit = draws(&[boat(from, yaw_of(Vec2::X), 0.0)], near);
    let dark = draws(&[], near);
    assert!(lit.1 >= 48 && dark.1 == 0 && dark.0 > 500, "{lit:?} {dark:?}");
    assert_eq!(draws(&[], Vec3::new(-900.0, 2.0, 900.0)).0, 0);
}

// ---- what went wrong once ------------------------------------------------------------------------------------------------

/// Has the player by the leg, in the camp's creek.
fn held() -> Scene {
    let mut s = Scene::with(5, true);
    s.hero = Some(swims(s.den(5).home.water + Vec2::X * 5.0));
    assert!(s.until(25.0, |s| s.pack.holder().is_some()));
    s
}

#[test]
fn after_a_run_inland_it_goes_back_to_its_water_and_later_lies_on_its_bank_again() {
    for den in [0, 4, 5, 12] {
        let mut s = Scene::with(den, false);
        s.hero = Some(s.before(den, 3.2));
        assert!(s.until(8.0, |s| s.den(den).does == Does::Lunges), "den {den}");
        let way = inland(&s.den(den).home);
        let run = |s: &mut Scene| {
            let p = flat(s.hero.unwrap().at) + way * 7.0 * STEP;
            s.hero = Some(s.stands(p));
            s.step(&mut Told::default());
            s.den(den).does == Does::Winded
        };
        assert!((0..steps(6.0)).any(|_| run(&mut s)), "den {den}");
        let bank = flat(s.den(den).home.bank);
        assert!(s.den(den).here().distance(bank) > 8.0, "den {den} did not run far enough for this test");
        s.hero = None;
        assert!(s.until(70.0, |s| s.den(den).in_water()), "den {den} stays on land");
        assert!(s.until(200.0, |s| s.den(den).does == Does::Basks), "den {den} never comes up again");
        assert!(s.den(den).here().distance(bank) < 1.0, "den {den}");
    }
}

#[test]
fn whoever_is_dead_led_away_or_elsewhere_is_let_go_without_a_word() {
    let there = |s: &Scene| s.hero.unwrap();
    let ways: [fn(Hero) -> Option<Hero>; 3] =
        [|_| None, |h| Some(Hero { busy: true, cuffed: true, ..h }), |h| Some(Hero { at: h.at + Vec3::X * 300.0, swims: false, ..h })];
    for (i, way) in ways.into_iter().enumerate() {
        let mut s = held();
        let before = there(&s);
        s.hero = way(before);
        let all = s.run(0.2);
        assert!(s.pack.holder().is_none() && s.pack.presses == 0, "{i}");
        assert!(!all.iter().any(|n| tells(&n.1) || bites(&n.1)), "{i}: {all:?}");
        // And who is back at once is not bitten at once.
        s.hero = Some(before);
        assert!(!s.run(9.0).iter().any(|n| bites(&n.1)), "{i}");
    }
}

#[test]
fn only_one_at_a_time_has_the_player_and_then_all_of_them_leave_off() {
    let mut s = held();
    let g = *s.den(5);
    for id in 1500..1503 {
        let mut other = g;
        (other.id, other.does) = (id, Does::Floats);
        other.beast.at.x += 3.0;
        s.pack.all.push(other);
    }
    for _ in 0..steps(HOLDS + 0.5) {
        s.step(&mut Told::default());
        assert!(s.pack.all.iter().filter(|g| g.does == Does::Holds).count() <= 1);
    }
    assert!(s.pack.holder().is_none());
    assert!(!s.run(9.0).iter().any(|n| bites(&n.1)), "no time to get out");
}

/// With the first stray in both arms, at the place where it lay.
fn carries() -> Scene {
    let mut s = Scene::new(SITES[0].at);
    s.tasks.job = Job::Stray { site: 0, leg: Leg::Waits(None) };
    s.run(0.2);
    let at = s.pack.nearest("stray", s.eye).expect("no stray");
    let g = s.pack.all.iter_mut().find(|g| g.part == Part::Stray).unwrap();
    g.does(Does::Taped);
    s.hero = Some(s.stands(flat(at) + Vec2::X));
    s.does(Deed::Carry);
    s.run(0.1);
    s
}

#[test]
fn a_stray_is_not_put_down_in_water_and_not_lost_with_its_bearer() {
    // In the park's lake, standing or swimming, nothing is offered.
    let mut s = carries();
    let lake = LAKE.0;
    for hero in [swims(lake), s.stands(lake)] {
        s.hero = Some(hero);
        assert_eq!(s.sensed(|s2| s.tasks.offer(s2, &s.pack, false)), None);
    }
    // Dead or led away on land: it lies there, and can be taken up again.
    for cuffed in [false, true] {
        let mut s = carries();
        let h = s.stands(Vec2::new(20.0, 300.0));
        s.eye = h.at;
        s.hero = Some(h);
        s.run(0.1);
        s.hero = cuffed.then_some(Hero { busy: true, cuffed, ..h });
        s.run(0.1);
        let Job::Stray { leg: Leg::Waits(Some(at)), .. } = s.tasks.job else { panic!("{:?}", s.tasks.job) };
        assert!(at.distance(h.at) < 3.0 && s.pack.all.iter().any(|g| g.does == Does::Taped));
        // Also when somebody comes back after a long way round.
        s.eye = Vec3::new(20.0, 2.0, -200.0);
        s.hero = None;
        s.run(1.0);
        assert!(s.pack.all.iter().all(|g| g.part != Part::Stray));
        s.eye = at;
        s.run(0.2);
        s.hero = Some(s.stands(flat(at) + Vec2::X));
        s.does(Deed::Carry);
    }
    // Drowned in the middle of the sea: it is back where it was found, and as wild as before.
    let mut s = carries();
    s.hero = Some(swims(Vec2::new(900.0, 300.0)));
    s.eye = s.hero.unwrap().at;
    s.run(0.1);
    s.hero = None;
    s.run(0.1);
    assert_eq!(s.tasks.job, Job::Stray { site: 0, leg: Leg::Waits(None) });
    s.eye = lift(SITES[0].at, 2.0);
    s.run(0.2);
    assert!(s.pack.all.iter().any(|g| g.part == Part::Stray && g.does == Does::Basks));
}

#[test]
fn what_is_put_down_at_an_edge_lies_behind_it() {
    let s = Scene::new(Vec2::ZERO);
    // At the rim of the hollow of the lake, looking over the water.
    let rim = LAKE.0 + Vec2::X * (LAKE.1.x + 0.2);
    let feet = lift(rim, s.world.ground(rim, 1.0, 0.0));
    let at = s.sensed(|s| put_down(s, feet, -std::f32::consts::FRAC_PI_2)).expect("nowhere");
    assert!(at.y > still(flat(at)) && at.distance(feet) < 1.2, "{at}");
    let mid = lift(LAKE.0, s.world.ground(LAKE.0, 1.0, 0.0));
    assert_eq!(s.sensed(|s| put_down(s, mid, 0.0)), None);
}

#[test]
fn a_stray_stops_at_the_water() {
    let mut s = Scene::new(SITES[2].at);
    // On the lawn, four metres from the lake.
    let shore = LAKE.0 - Vec2::Y * (LAKE.1.y + 4.0);
    s.pack.stray(1900, 1.8, lift(shore, 0.0));
    let mut p = shore + Vec2::Y * 2.2;
    s.hero = Some(s.stands(p));
    s.tasks.job = Job::Stray { site: 2, leg: Leg::Waits(Some(lift(shore, 0.0))) };
    let mut tired = false;
    for _ in 0..steps(30.0) {
        s.step(&mut Told::default());
        let g = s.pack.get(1900).unwrap();
        if g.does == Does::Lunges {
            p.y += 7.0 * STEP;
            s.hero = Some(s.stands(p));
        }
        tired |= g.does == Does::Winded;
        assert!(still(g.here()) < g.beast.at.y + 0.4, "it lies under water at {}", g.beast.at);
    }
    assert!(tired);
}

#[test]
fn whoever_sleeps_through_the_day_has_that_night_paid_and_the_next_one_free() {
    let mut s = Scene::new(flat(MAUD));
    (s.day, s.hour) = (5, 22.0);
    s.talks();
    let Job::Count { seen, night: 5 } = &mut s.tasks.job else { panic!("{:?}", s.tasks.job) };
    seen.push(1002);
    (s.day, s.hour) = (6, 21.5);
    let all: Vec<News> = s.run(0.1).into_iter().map(|n| n.1).collect();
    assert_eq!((paid(&all), s.tasks.done.count_day), (15, Some(5)));
    s.talks();
    assert_eq!(s.tasks.job, Job::Count { seen: Vec::new(), night: 6 });
}

#[test]
fn the_landlord_does_not_say_it_for_every_bullet() {
    let mut s = Scene::with(10, false);
    let mut told = Told::default();
    for _ in 0..30 {
        let at = s.den(10).beast.at;
        assert!(s.pack.shot(at + Vec3::Y * 9.0, at, |_| true, 1, &mut told).is_some_and(|h| h.defence && !h.dead));
    }
    assert_eq!(told.0.iter().filter(|n| tells(n)).count(), 1);
    assert!(told.0.len() <= 2, "{} sounds", told.0.len());
}

#[test]
fn a_dead_one_stays_as_long_as_the_hunt_may_want_it() {
    let mut s = Scene::with(5, false);
    let snout = s.den(5).snout();
    let hit = s.pack.shot(snout + Vec3::Y * 9.0, snout, |_| true, 1, &mut Told::default()).unwrap();
    assert!(hit.dead);
    // Left on the ground, and in a boot at the other end of the city.
    s.pack.get_mut(hit.id).unwrap().prize = true;
    s.eye = hit.at + Vec3::X * 400.0;
    s.run(1.0);
    assert!(s.pack.get(hit.id).is_some());
    s.pack.haul(hit.id, hit.at, 0.0, true);
    s.eye = Vec3::new(-900.0, 2.0, 900.0);
    s.run(1.0);
    assert!(s.pack.get(hit.id).is_some());
    s.pack.taken(hit.id);
    assert!(s.pack.get(hit.id).is_none());
    // What somebody else has shot, nobody asks for.
    let mut s = Scene::with(5, false);
    let hit = s.pack.shot(snout + Vec3::Y * 9.0, snout, |_| true, 1, &mut Told::default()).unwrap();
    s.eye = hit.at + Vec3::X * 250.0;
    s.run(1.0);
    assert!(hit.dead && s.pack.get(hit.id).is_none());
}
