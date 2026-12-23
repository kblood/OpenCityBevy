//! A hunt without a game around it.

use crate::{
    bag::{Handle, Lies, Shot, hold},
    hunt::{Deed, Hunting, LOANS},
    kinds::{CROP_BOAR, GAME, OLD_STAG, game},
    law::{BAN, FEE, FINE, LASTS, Law, OVER, Verdict},
    lodge::{self, COUNTER, FLOOR, HIDES, HUNTER, Hide, LODGE, Places},
    model::Batch,
    shop::Row,
    tasks::{self, BOAR_PAYS, First, Job, POACHER_PAYS, STAG_PAYS, Thief, glade},
    trail::{LASTS as FADE, MOST, Shapes, Trail},
    wants::{Car, Hero, Hold, News, See, Told, Who},
    way::{ahead, compass, flat, turn, yaw_of},
};
use glam::{Vec2, Vec3};
use oc_city::collide::World;

const DT: f32 = 1.0 / 30.0;
const ALL: [&str; 2] = ["crossbow", "marksman"];

/// What a test sets and changes.
struct Scene {
    world: World,
    hero: Hero,
    cars: Vec<Car>,
    day: u32,
    hour: f32,
    seconds: f64,
    wind: Vec2,
    cash: i64,
    held: &'static str,
    arms: Vec<&'static str>,
    folk: [Option<Vec3>; 2],
    hunting: Hunting,
    told: Told,
}

fn places() -> Places {
    Places { lodge: true, hides: HIDES.to_vec() }
}

impl Scene {
    /// Somebody with a licence and a crossbow, in the open.
    fn new() -> Scene {
        let mut hunting = Hunting::new(places());
        hunting.law.until = 100.0;
        hunting.law.dawn(3);
        hunting.tasks.first = First::Done;
        let hero = Hero { at: Vec3::new(0.0, 0.0, -870.0), yaw: std::f32::consts::PI, on_foot: true, ..Hero::default() };
        Scene {
            world: World::default(),
            hero,
            cars: Vec::new(),
            day: 3,
            hour: 7.0,
            seconds: 1000.0,
            wind: Vec2::ZERO,
            cash: 1000,
            held: "crossbow",
            arms: ALL.to_vec(),
            folk: [Some(HUNTER), None],
            hunting,
            told: Told::default(),
        }
    }
    fn with<T>(&mut self, act: impl FnOnce(&mut Hunting, &See, &mut Told) -> T) -> T {
        let s = See {
            solids: &self.world,
            hero: Some(self.hero),
            cars: &self.cars,
            eye: self.hero.at + Vec3::Y * 1.7,
            forward: Vec3::new(self.hero.yaw.sin(), 0.0, self.hero.yaw.cos()),
            day: self.day,
            hour: self.hour,
            seconds: self.seconds,
            dt: DT,
            wind: self.wind,
            rain: 0.0,
            cash: self.cash,
            held: self.held,
            arms: Some(&self.arms),
            stars: 0,
            folk: self.folk,
        };
        act(&mut self.hunting, &s, &mut self.told)
    }
    fn hit(&mut self, kind: &str, id: u32) {
        let at = self.hero.at + Vec3::NEG_Z;
        self.with(|h, s, told| h.hit(kind, id, at, s, told));
    }
    /// The police learn of what was done so many seconds ago.
    fn reported(&mut self, ago: f64) {
        let began = self.seconds - ago;
        self.with(|h, s, told| h.reported(began, s, told));
    }
    /// One shot, dead at once.
    fn shoot(&mut self, kind: &str, id: u32) {
        let (at, long) = (self.hero.at + Vec3::NEG_Z, game(kind).map_or(1.0, |g| g.long));
        self.hit(kind, id);
        self.with(|h, s, told| h.fell(kind, id, long, at, s, told));
    }
    /// What was paid since the last look.
    fn paid(&mut self) -> Vec<i64> {
        self.told.0.drain(..).filter_map(|n| if let News::Pay { amount, .. } = n { Some(amount) } else { None }).collect()
    }
    fn did(&self, what: impl Fn(&News) -> bool) -> bool {
        self.told.0.iter().any(what)
    }
    fn run(&mut self, seconds: f32) -> Option<(Vec2, f32, Option<f32>)> {
        let mut way = None;
        for _ in 0..(seconds / DT) as usize {
            self.seconds += f64::from(DT);
            way = self.with(|h, s, told| h.advance(s, told));
            self.with(|h, s, told| h.bag.follow(s, told));
        }
        way
    }
}

#[test]
fn a_licence_lasts_a_week_and_only_one_more_can_be_bought_ahead() {
    let mut law = Law::default();
    assert!(!law.licensed(2.0) && law.renew(2.0) && law.licensed(2.0 + LASTS - 0.1) && !law.licensed(2.0 + LASTS));
    assert!(law.renew(3.0) && !law.renew(3.0), "a third week at once");
    assert_eq!(law.until, 2.0 + 2.0 * LASTS);
}

#[test]
fn the_law_knows_game_limits_and_what_is_protected() {
    let mut law = Law { until: 9.0, ..Law::default() };
    law.dawn(1);
    assert_eq!(law.judge("deer", false, 1.5, 0.0), Verdict::Fair);
    (0..GAME[0].limit).for_each(|_| law.count(0));
    assert_eq!(law.judge("deer", true, 1.5, 1.0), Verdict::Fair, "one that is asked for does not count");
    assert_eq!(law.judge("deer", false, 1.5, 2.0), Verdict::OneTooMany);
    assert_eq!(law.judge("deer", false, 1.5, 5.0), Verdict::Known, "one warning for one mistake");
    law.dawn(2);
    assert_eq!(law.left(0), GAME[0].limit);
    for (i, kind) in ["panther", "otter", "bear", "pony", "crocodile", "mother alligator", "fox"].into_iter().enumerate() {
        let mut law = Law { until: 9.0, ..Law::default() };
        assert_eq!(law.judge(kind, false, 2.0, 100.0 * i as f64), Verdict::Protected { licensed: true }, "{kind}");
        assert!(law.licensed(2.1), "nobody has reported the {kind} yet");
        law.lose(2.0);
        assert!(!law.licensed(2.1) && law.banned(2.0 + BAN - 0.1) && !law.renew(2.5) && law.renew(2.0 + BAN), "{kind}");
    }
}

#[test]
fn a_fine_never_makes_debts_and_no_licence_means_a_crime() {
    let mut s = Scene::new();
    s.cash = 90;
    s.hit("bear", 1001);
    assert!(s.did(|n| matches!(n, News::Crime(_))));
    s.reported(0.0);
    assert_eq!(s.paid(), [-90]);
    let mut s = Scene::new();
    s.hit("otter", 1001);
    s.reported(0.0);
    assert_eq!(s.paid(), [-FINE]);
    s.seconds += 60.0;
    s.hit("deer", 1002);
    assert!(s.did(|n| matches!(n, News::Crime(_))) && s.paid().is_empty(), "the licence was gone");
    assert!(s.hunting.bag.all.is_empty() && s.with(|h, s, _| h.season(s)).is_empty());
}

#[test]
fn a_protected_shot_costs_the_licence_only_when_the_police_hear_of_it() {
    let mut s = Scene::new();
    s.hit("pony", 1001);
    assert!(s.did(|n| matches!(n, News::Crime(_))) && s.paid().is_empty());
    s.seconds += 5.0;
    // The second shot is told to the police as well, though the player is not told again.
    s.hit("pony", 1001);
    assert!(s.did(|n| matches!(n, News::Crime(_))) && !s.did(|n| matches!(n, News::Tell(_))));
    s.seconds += 20.0;
    // They hear of something else, before, between and after the two.
    for ago in [40.0, 23.0, 10.0] {
        s.reported(ago);
    }
    assert!(s.paid().is_empty() && s.hunting.law.licensed(3.5));
    // Now of the second one, which began with the noise of the shot. And whoever phones next changes nothing.
    s.reported(20.5);
    s.reported(20.5);
    s.reported(25.0);
    assert!(s.paid() == [-FINE] && !s.hunting.law.licensed(3.5) && s.hunting.law.banned(3.3 + BAN - 0.1));
    // Nor does a call about another game.
    let mut s = Scene::new();
    s.hit("pony", 1001);
    s.with(|h, _, told| h.load(h.keep(), told));
    s.reported(0.0);
    assert!(s.paid().is_empty() && s.hunting.law.licensed(3.5));
}

#[test]
fn one_clean_shot_pays_best_and_a_burst_worst() {
    let mut s = Scene::new();
    s.shoot("deer", 1001);
    s.hit("deer", 1002);
    s.seconds += 9.0;
    s.with(|h, s, told| h.fell("deer", 1002, 1.4, s.eye, s, told));
    let worth: Vec<_> = s.hunting.bag.all.iter().map(|c| (c.shot, c.worth())).collect();
    assert_eq!(worth, [(Shot::Clean, 132), (Shot::Second, 92)]);
    s.held = "smg";
    s.shoot("boar", 1003);
    assert_eq!(s.hunting.bag.get(("boar", 1003)).unwrap().worth(), 60, "half of 119");
    // The same number of another kind is another animal.
    s.shoot("alligator", 1003);
    assert_eq!(s.hunting.bag.all.len(), 4);
}

#[test]
fn the_season_closes_kind_by_kind_and_opens_in_the_morning() {
    let mut s = Scene::new();
    assert_eq!(s.with(|h, s, _| h.season(s)), GAME.map(|g| g.name));
    s.shoot("deer", 1001);
    s.shoot("deer", 1002);
    assert_eq!(s.with(|h, s, _| h.season(s)), ["boar", "rabbit", "alligator"]);
    s.told.0.clear();
    s.shoot("deer", 1003);
    assert!(s.paid().is_empty(), "fined, and nobody saw it");
    assert_eq!(s.hunting.bag.get(("deer", 1003)).unwrap().worth(), 0);
    s.day += 1;
    s.run(0.1);
    assert_eq!(s.with(|h, s, _| h.season(s)).len(), GAME.len());
}

/// A saloon that looks north.
fn saloon(at: Vec3) -> Car {
    let half = Vec3::new(0.9, 0.7, 2.2);
    Car { id: 7, at, yaw: std::f32::consts::PI, velocity: Vec3::ZERO, half, hold: hold("linden_saloon", half) }
}

#[test]
fn a_deer_is_dragged_to_a_boot_driven_home_and_paid_once() {
    let mut s = Scene::new();
    s.shoot("deer", 1001);
    let (_, text, deed) = s.with(|h, s, _| h.offer(s)).unwrap();
    assert_eq!((text.as_str(), deed), ("HOLD E  DRAG THE DEER", Deed::Game(Handle::Drag(("deer", 1001)))));
    s.with(|h, s, told| h.act(deed, s, told));
    assert!(s.hunting.bag.pace().is_some_and(|p| (0.75..1.55).contains(&p)));
    // Its nose is away from the hunter: one loads it 2.55 m south of its middle.
    s.cars = vec![saloon(Vec3::new(0.0, 0.0, -890.0))];
    for _ in 0..600 {
        s.hero.at.z = (s.hero.at.z - 1.2 * DT).max(-887.0);
        s.run(DT * 1.01);
    }
    let deer = *s.hunting.bag.dragged().unwrap();
    assert!((1.0..1.2).contains(&flat(deer.at - s.hero.at).length()), "{} m behind", deer.at.distance(s.hero.at));
    s.with(|h, s, told| h.let_go(s, told));
    assert_eq!(s.hunting.bag.all[0].lies, Lies::Car(7));
    // Off it goes, to the yard.
    s.cars[0].at = COUNTER + Vec3::Z * 9.0;
    s.hero.at = COUNTER;
    s.told.0.clear();
    s.run(0.2);
    assert_eq!(s.with(|h, s, told| h.sell(s, told)), 132);
    assert!(s.did(|n| matches!(n, News::Taken { kind: "deer", id: 1001, .. })));
    assert_eq!(s.with(|h, s, told| h.sell(s, told)), 0);
    assert_eq!((s.hunting.records.sold, s.hunting.records.trophies), (1, 1));
}

#[test]
fn small_game_hangs_on_the_belt_three_at_most() {
    let mut s = Scene::new();
    for id in 1001..=1004 {
        s.shoot("rabbit", id);
        s.told.0.clear();
        let deed = s.with(|h, s, _| h.offer(s)).unwrap().2;
        s.with(|h, s, told| h.act(deed, s, told));
        assert_eq!(s.did(|n| matches!(n, News::Reply(text) if text.contains("full"))), id == 1004);
    }
    // A deer a little farther off can be had, and the rabbit cannot.
    s.shoot("deer", 1005);
    s.hunting.bag.all[4].at = s.hero.at + Vec3::Z * 1.4;
    assert_eq!(s.with(|h, s, _| h.offer(s)).unwrap().2, Deed::Game(Handle::Drag(("deer", 1005))));
    s.hero.at += Vec3::X * 40.0;
    s.run(0.1);
    let near = s.hunting.bag.all.iter().filter(|c| c.at.distance(s.hero.at) < 1.0).count();
    assert_eq!(near, 3);
}

#[test]
fn vehicles_hold_what_one_would_think() {
    let half = Vec3::new(0.9, 0.7, 2.2);
    let room = |model: &str| hold(model, half).room;
    assert_eq!((room("linden_saloon"), room("vireo_coupe"), room("halden_suv"), room("skarv_gt")), (2, 1, 4, 0));
    assert!(hold("reed_airboat", half) == Hold { room: 3, open: Some(0.35) } && room("gannet_jetski") == 0);
    let mut s = Scene::new();
    s.shoot("deer", 1001);
    s.with(|h, _, told| h.bag.handle(Handle::Drag(("deer", 1001)), told));
    s.cars = vec![Car { hold: Hold::default(), ..saloon(s.hero.at + Vec3::NEG_Z * 2.6) }];
    s.with(|h, s, told| h.let_go(s, told));
    assert!(s.hunting.bag.all[0].lies == Lies::Ground && s.did(|n| *n == News::Reply("No room in there.".into())));
}

#[test]
fn the_wind_carries_the_smell_and_the_sign_says_where() {
    let mut s = Scene::new();
    s.wind = Vec2::new(0.0, -4.0);
    let feel = s.with(|h, s, _| h.feel(s));
    assert!((feel.scent - Vec2::new(0.0, -38.0)).length() < 1e-3 && feel.shown == 1.0);
    // The hunter looks north, and so does the wind; then turned to the four sides.
    for (yaw, word) in [(std::f32::consts::PI, "AHEAD"), (0.0, "BEHIND YOU"), (1.571, "LEFT"), (-1.571, "RIGHT")] {
        s.hero.yaw = yaw;
        let (text, _) = s.with(|h, s, _| h.sign(s)).unwrap();
        assert!(text.ends_with(word), "yaw {yaw}: {text}");
    }
    s.hero.velocity = Vec3::X * 4.5;
    let runs = s.with(|h, s, _| h.sign(s)).unwrap().1;
    (s.hero.velocity, s.hero.low) = (Vec3::X * 0.9, true);
    assert!(s.with(|h, s, _| h.sign(s)).unwrap().1 < 0.4 && runs > 0.9);
    // In a high seat it goes over their heads, and nobody looks up. A camera smells of nothing.
    s.hero.at = HIDES[0].top();
    let up = s.with(|h, s, _| h.feel(s));
    assert!(up.scent.length() < 16.0 && up.shown < 0.2);
    s.hunting.law.until = 0.0;
    let plain = s.with(|h, s, _| h.feel(s));
    assert!(plain.scent == Vec2::ZERO && plain.shown == 1.0 && s.with(|h, s, _| h.sign(s)).is_none());
}

#[test]
fn calls_and_maize_lure_but_not_without_an_end() {
    let mut s = Scene::new();
    s.with(|h, s, told| h.lure(s, told));
    assert!(s.hunting.baits.is_empty(), "nobody has a call yet");
    s.hunting.kit.call = true;
    for n in 0..5 {
        s.with(|h, s, told| h.lure(s, told));
        assert_eq!(s.hunting.baits.len(), usize::from(n < 3), "call {n}");
        s.run(4.0);
    }
    s.run(75.0);
    // Whoever has read a boar's tracks calls boar.
    s.hunting.trail.tread("boar", s.hero.at, 0.0, false, 5.0);
    let deed = s.with(|h, s, _| h.offer(s)).unwrap().2;
    s.with(|h, s, told| h.act(deed, s, told));
    s.with(|h, s, told| h.lure(s, told));
    assert_eq!(s.hunting.baits[0].kinds, ["boar"]);
    (s.hero.low, s.hunting.kit.feed) = (true, 3);
    for _ in 0..4 {
        s.hero.at.x += 5.0;
        s.with(|h, s, told| h.lure(s, told));
    }
    assert!(s.hunting.kit.feed == 0 && s.hunting.baits.iter().filter(|b| b.heap).count() == 2);
}

#[test]
fn tracks_are_read_fade_and_never_grow_too_many() {
    let mut t = Trail::default();
    let at = Vec3::new(3.0, 0.0, 4.0);
    t.tread("deer", at, 0.0, false, 60.0);
    // Yaw 0 looks to +z, which is south.
    assert_eq!(t.read(at).unwrap(), "Deer, a minute or two old, going south.");
    t.tread("deer", at, 0.0, false, 0.0);
    assert!(t.here(at).is_none(), "asked again at the next step");
    t.tread("deer", at, 0.0, true, 0.0);
    t.advance(4.0);
    assert!(t.read(at).unwrap().contains("limping"));
    for i in 0..3 * MOST {
        t.tread("boar", Vec3::X * i as f32, 0.0, false, 0.0);
    }
    assert_eq!(t.all().len(), MOST);
    t.advance(FADE + 1.0);
    assert!(t.all().is_empty());
}

#[test]
fn the_hides_are_solid_and_can_be_climbed() {
    let mut world = World::default();
    let p = Places::find(&world);
    assert_eq!(p, places());
    world.add(p.solids());
    for h in &p.hides {
        assert!(!h.holds(h.foot()) && h.holds(h.top()) == h.high);
        if h.high {
            assert!((world.ground(flat(h.at), FLOOR + 0.3, 0.3) - FLOOR).abs() < 0.01, "a floor under {}", h.at);
            // Nobody walks off the edge.
            let to = world.slide(flat(h.at) + ahead(h.yaw) * 0.7, 0.3, FLOOR + 0.3, FLOOR + 1.6).0;
            assert!(h.holds(Vec3::new(to.x, FLOOR, to.y)));
        }
        let free = world.slide(flat(h.foot()), 0.3, 0.3, 1.6).0;
        assert!(free.distance(flat(h.foot())) < 0.01, "the foot of the one at {} is inside something", h.at);
    }
    for at in [HUNTER, COUNTER] {
        assert!(world.slide(flat(at), 0.3, 0.3, 1.6).0.distance(flat(at)) < 0.01, "{at} is not free");
    }
    assert!(!Places::find(&world).lodge, "a second one in the same place");
}

#[test]
fn climbing_goes_up_and_down_again() {
    let mut s = Scene::new();
    let seat: Hide = HIDES[0];
    s.hero.at = seat.foot();
    let deed = s.with(|h, s, _| h.offer(s)).unwrap().2;
    s.with(|h, s, told| h.act(deed, s, told));
    let up = s.told.0.iter().find_map(|n| if let News::Place { at, .. } = n { Some(*at) } else { None }).unwrap();
    assert!(seat.holds(up));
    s.hero.at = up;
    assert_eq!(s.with(|h, s, _| h.offer(s)).unwrap().2, Deed::Down(seat));
}

#[test]
fn the_counter_sells_what_can_be_paid_and_the_first_hunt_goes_step_by_step() {
    let mut s = Scene::new();
    (s.hunting, s.arms, s.held, s.hero.at) = (Hunting::new(places()), Vec::new(), "", COUNTER);
    s.cash = FEE - 1;
    assert!(!s.with(|h, s, told| h.choose(Row::Licence, s, told)), "too poor");
    s.cash = 500;
    assert!(s.with(|h, s, told| h.choose(Row::Licence, s, told)) && s.paid() == [-FEE]);
    assert_eq!(s.hunting.tasks.first, First::Weapon);
    assert!(!s.with(|h, s, told| h.choose(Row::Work(Job::Boar), s, told)), "work before the first hunt");
    assert!(s.with(|h, s, told| h.choose(Row::Borrow(0), s, told)));
    assert!(s.did(|n| matches!(n, News::Give { weapon: "crossbow", .. })) && s.paid() == [-20]);
    (s.arms, s.held) = (vec!["crossbow"], "crossbow");
    s.run(0.1);
    assert_eq!(s.hunting.tasks.first, First::Wait);
    s.shoot("rabbit", 1001);
    assert_eq!(s.hunting.tasks.first, First::Bring);
    s.told.0.clear();
    assert!(s.with(|h, s, told| h.choose(Row::Sell, s, told)));
    assert_eq!(s.paid(), [15, tasks::FIRST_PAYS]);
    assert_eq!(s.hunting.tasks.first, First::Done);
}

#[test]
fn a_loan_costs_every_day_and_goes_back_when_nobody_pays() {
    let mut s = Scene::new();
    s.hunting.kit.lent[0] = Some(3.5);
    s.run(1.0);
    assert!(s.paid().is_empty());
    (s.day, s.hour) = (6, 7.0);
    s.run(1.0);
    assert_eq!(s.paid(), [-20], "one day, however long nobody asked");
    (s.day, s.cash) = (8, 5);
    s.run(0.1);
    assert!(s.did(|n| *n == News::TakeBack("crossbow")) && s.hunting.kit.lent[0].is_none());
    // Thrown away or taken by the police: a bill, once, for a new one.
    (s.hunting.kit.lent[1], s.cash, s.arms) = (Some(20.0), 2000, vec!["crossbow"]);
    s.told.0.clear();
    s.run(8.0);
    assert!(s.paid() == [-LOANS[1].2] && s.hunting.kit.lent[1].is_none());
    s.run(8.0);
    assert!(s.paid().is_empty());
}

#[test]
fn two_lost_loans_take_what_is_there_and_no_more() {
    let mut s = Scene::new();
    (s.hunting.kit.lent, s.cash, s.arms) = ([Some(20.0); 2], 500, Vec::new());
    s.run(8.0);
    assert_eq!(s.paid(), [-340, -160]);
}

#[test]
fn the_boar_of_the_fields_and_the_old_stag_pay_once() {
    let mut s = Scene::new();
    s.hunting.records.sold = 5;
    assert!(s.with(|h, s, told| h.choose(Row::Work(Job::Boar), s, told)));
    s.hour = 18.0;
    let special = s.with(|h, s, _| h.special(s));
    assert!(special.iter().any(|x| x.0 == "boar" && x.1 == CROP_BOAR));
    s.shoot("boar", CROP_BOAR);
    assert!(s.paid() == [BOAR_PAYS] && s.hunting.law.left(1) == GAME[1].limit && s.hunting.tasks.on.is_none());
    assert!(!s.with(|h, s, told| h.choose(Row::Work(Job::Boar), s, told)), "the same boar again");
    s.shoot("deer", OLD_STAG);
    assert_eq!(s.paid(), [STAG_PAYS]);
    s.day = (0..60).find(|d| glade(*d).is_some()).unwrap();
    assert!(s.with(|h, s, _| h.special(s)).is_empty(), "there was only one");
    let days = (0..100).filter(|d| glade(*d).is_some()).count();
    assert!((20..60).contains(&days), "seen on {days} of 100 days");
}

/// The place of tonight's poacher, with the player sent there.
fn poacher(s: &mut Scene) -> Vec3 {
    (s.hunting.tasks.on, s.hour) = (Some(Job::Poacher), 22.0);
    let at = s.with(|h, s, _| h.marks(s))[1].1.expect("no place for the poacher");
    // Not looking that way.
    (s.hero.at, s.hero.yaw) = (at + Vec3::Z * 60.0, 0.0);
    s.run(0.1);
    assert!(s.did(|n| matches!(n, News::Come { who: Who::Poacher, .. })), "nobody came");
    s.folk[1] = Some(at);
    at
}

#[test]
fn whoever_creeps_comes_near_enough_to_catch_the_poacher() {
    let mut s = Scene::new();
    let at = poacher(&mut s);
    (s.hero.low, s.hero.yaw, s.hero.velocity) = (true, std::f32::consts::PI, Vec3::NEG_Z);
    while s.hero.at.z > at.z + 1.5 {
        s.hero.at.z -= DT;
        s.run(DT * 1.01);
        assert!(matches!(s.hunting.thief(), Some(Thief::Busy { .. })) || s.hero.at.z < at.z + 7.0, "heard at {}", s.hero.at.z - at.z);
    }
    let (_, _, deed) = s.with(|h, s, _| h.offer(s)).unwrap();
    assert_eq!(deed, Deed::Collar);
    s.told.0.clear();
    s.with(|h, s, told| h.act(deed, s, told));
    assert!(s.hunting.thief() == Some(Thief::Caught) && s.hunting.tasks.on.is_none());
    assert_eq!(s.paid(), [POACHER_PAYS]);
}

#[test]
fn a_poacher_who_hears_somebody_run_is_gone_for_tonight() {
    let mut s = Scene::new();
    let at = poacher(&mut s);
    (s.hero.at, s.hero.velocity) = (at + Vec3::Z * 12.0, Vec3::NEG_Z * 4.5);
    let (way, speed, _) = s.run(1.0).unwrap();
    assert!(speed > 3.0 && way.y < -0.9, "runs {way} from somebody in the south");
    s.folk[1] = Some(at + Vec3::NEG_Z * 200.0);
    s.run(0.1);
    assert!(s.hunting.thief().is_none() && s.did(|n| *n == News::Go(Who::Poacher)));
    assert!(s.with(|h, s, _| h.marks(s))[1].1.is_none() && s.hunting.tasks.on == Some(Job::Poacher));
    s.day += 1;
    assert!(s.with(|h, s, _| h.marks(s))[1].1.is_some(), "tomorrow is another night");
}

#[test]
fn the_hunter_keeps_hours_and_comes_and_goes_unseen() {
    let mut s = Scene::new();
    (s.folk, s.hero.at, s.hour) = ([None; 2], COUNTER + Vec3::Z * 50.0, 23.0);
    // Looks at the lodge the whole time.
    s.run(5.0);
    assert!(!s.did(|n| matches!(n, News::Come { .. })), "at night");
    s.hour = 9.0;
    s.run(1.0);
    assert!(!s.did(|n| matches!(n, News::Come { .. })), "out of thin air");
    s.hero.yaw = 0.0;
    s.run(0.1);
    assert!(s.did(|n| matches!(n, News::Come { who: Who::Hunter, .. })));
    s.folk[0] = Some(HUNTER);
    s.hour = 21.5;
    s.run(0.1);
    assert!(s.did(|n| *n == News::Go(Who::Hunter)));
}

#[test]
fn the_picture_is_small_and_changes_only_when_something_does() {
    let mut s = Scene::new();
    let shapes = (lodge::Shapes::default(), Shapes::default());
    assert!(shapes.0.corners() < 9_000, "{} corners", shapes.0.corners());
    let eye = LODGE + Vec3::new(0.0, 1.7, 20.0);
    let was = s.hunting.look(eye, 5.0);
    assert_eq!(was, s.hunting.look(eye + Vec3::X * 2.0, 9.0), "nothing moves there");
    s.hunting.trail.tread("deer", eye, 0.0, false, 0.0);
    assert_ne!(was, s.hunting.look(eye, 5.0));
    let mut batch = Batch::default();
    s.hunting.draw(&shapes, eye, &mut batch);
    assert!(batch.indices.iter().all(|i| (*i as usize) < batch.positions.len()));
    assert!([batch.normals.len(), batch.uvs.len(), batch.colours.len()] == [batch.positions.len(); 3]);
    let mut far = Batch::default();
    s.hunting.draw(&shapes, Vec3::new(0.0, 2.0, 600.0), &mut far);
    assert!(far.indices.is_empty());
}

#[test]
fn small_helpers_agree_with_the_map() {
    assert_eq!([Vec2::NEG_Y, Vec2::X, Vec2::Y, Vec2::NEG_X].map(compass), ["north", "east", "south", "west"]);
    assert!((turn(3.0, -3.0) - 0.283).abs() < 0.01 && (yaw_of(ahead(1.2)) - 1.2).abs() < 1e-5);
}

/// How strongly a thing is offered, and what.
fn offered(s: &mut Scene) -> (u8, Deed) {
    s.with(|h, s, _| h.offer(s)).map(|o| (o.0, o.2)).expect("nothing is offered")
}

#[test]
fn a_seat_goes_before_a_dead_animal_and_that_before_tracks_and_all_before_a_cars_door() {
    let mut s = Scene::new();
    s.hunting.trail.tread("deer", s.hero.at, 0.0, false, 5.0);
    let (tracks, deed) = offered(&mut s);
    assert_eq!(deed, Deed::Read);
    s.shoot("deer", 1001);
    let (dead, deed) = offered(&mut s);
    assert!(matches!(deed, Deed::Game(Handle::Drag(_))), "tracks hide the deer: {deed:?}");
    // The same deer at the foot of the high seat.
    s.hero.at = HIDES[0].foot();
    s.hunting.bag.all[0].at = s.hero.at;
    let (climb, deed) = offered(&mut s);
    assert_eq!(deed, Deed::Up(HIDES[0]));
    // Below 4 is core's.
    assert!(4 <= tracks && tracks < dead && dead < climb && climb < 18, "{tracks} {dead} {climb}");
    // The door of a car has 20 and its boot 22: what is held or lies behind it goes before both.
    s.hero.at = Vec3::new(0.0, 0.0, -870.0);
    s.hunting.bag.all[0].at = s.hero.at + Vec3::NEG_Z;
    s.cars = vec![saloon(s.hero.at + Vec3::NEG_Z * 2.6)];
    assert!((23..26).contains(&offered(&mut s).0));
    s.with(|h, _, told| h.bag.handle(Handle::Drag(("deer", 1001)), told));
    let (rank, deed) = offered(&mut s);
    assert!((23..26).contains(&rank) && deed == Deed::Game(Handle::Load(7)), "{rank} {deed:?}");
    s.hunting.bag.all.clear();
    assert_eq!(offered(&mut s), (tracks, Deed::Read), "nobody reads tracks instead of getting in");
}

#[test]
fn what_was_begun_by_the_rules_may_be_ended() {
    let mut s = Scene::new();
    s.hit("deer", 1001);
    s.shoot("deer", 1002);
    s.shoot("deer", 1003);
    s.told.0.clear();
    // The limit is reached meanwhile, but this one runs with a bolt in it.
    s.seconds += 5.0;
    s.hit("deer", 1001);
    assert!(!s.did(|n| matches!(n, News::Crime(_))), "a crime to end it");
    s.reported(0.0);
    assert!(s.paid().is_empty(), "fined for ending it");
    s.hit("deer", 1004);
    s.reported(0.0);
    assert_eq!(s.paid(), [-OVER]);
}

#[test]
fn one_too_many_is_fined_when_the_police_hear_of_it_and_once_for_each_animal() {
    let mut s = Scene::new();
    s.shoot("deer", 1001);
    s.shoot("deer", 1002);
    s.reported(0.0);
    assert!(!s.did(|n| matches!(n, News::Crime(_))) && s.paid().is_empty(), "these two were allowed");
    s.seconds += 20.0;
    s.hit("deer", 1003);
    assert!(s.did(|n| matches!(n, News::Crime(_))) && s.did(|n| matches!(n, News::Tell(text) if text.contains("enough deer"))));
    s.reported(15.0);
    assert!(s.paid().is_empty(), "they heard of something else");
    s.reported(0.0);
    s.reported(0.0);
    assert!(s.paid() == [-OVER] && s.hunting.law.licensed(3.5), "it costs no licence");
    // The same one again, and then two others in one act with a pony.
    s.seconds += 20.0;
    s.hit("deer", 1003);
    s.reported(0.0);
    assert!(s.paid().is_empty(), "twice for the same animal");
    s.seconds += 20.0;
    for (kind, id) in [("deer", 1004), ("deer", 1004), ("deer", 1005), ("pony", 1006)] {
        s.hit(kind, id);
    }
    s.reported(0.0);
    assert!(s.paid() == [-FINE, -OVER, -OVER] && !s.hunting.law.licensed(3.5));
}

#[test]
fn a_small_fine_does_not_cover_a_great_one() {
    let mut law = Law { until: 9.0, ..Law::default() };
    law.dawn(1);
    (0..GAME[0].limit).for_each(|_| law.count(0));
    assert_eq!(law.judge("deer", false, 1.5, 0.0), Verdict::OneTooMany);
    assert_eq!(law.judge("bear", false, 1.5, 3.0), Verdict::Protected { licensed: true });
    assert_eq!(law.judge("bear", false, 1.5, 5.0), Verdict::Known);
}

#[test]
fn whoever_dies_drops_the_belt_into_the_grass() {
    let mut s = Scene::new();
    s.shoot("rabbit", 1001);
    s.with(|h, _, told| h.bag.handle(Handle::PickUp(("rabbit", 1001)), told));
    s.run(0.1);
    assert!(s.hunting.bag.all[0].at.y > 0.5);
    s.told.0.clear();
    s.with(|h, s, told| h.bag.follow(&See { hero: None, ..*s }, told));
    let c = s.hunting.bag.all[0];
    assert!(c.lies == Lies::Ground && c.at.y.abs() < 0.01, "{:?} at {}", c.lies, c.at);
    assert!(s.did(|n| matches!(n, News::Haul { id: 1001, at, .. } if *at == c.at)), "nobody was told");
}

#[test]
fn the_police_keep_what_was_on_the_player_and_search_no_car() {
    let mut s = Scene::new();
    s.hunting.tasks.first = First::Bring;
    for id in 1001..=1005 {
        s.shoot("rabbit", id);
    }
    s.hunting.bag.all.iter_mut().zip([Lies::Belt, Lies::Dragged, Lies::Ground, Lies::Ground, Lies::Car(7)]).for_each(|(c, l)| c.lies = l);
    s.hunting.bag.all[3].at += Vec3::X * 30.0;
    s.with(|h, s, told| h.advance(s, told));
    // Told when they stand before the police station already.
    s.hero.at += Vec3::new(400.0, 0.0, 900.0);
    s.told.0.clear();
    s.with(|h, _, told| h.arrested(told));
    assert_eq!(s.hunting.bag.all.iter().map(|c| c.id).collect::<Vec<_>>(), [1004, 1005]);
    let taken = s.told.0.iter().filter(|n| matches!(n, News::Taken { .. })).count();
    assert!(taken == 3 && s.did(|n| matches!(n, News::Tell(_))));
    s.told.0.clear();
    s.with(|h, _, told| h.arrested(told));
    assert!(s.told.0.is_empty(), "nothing was taken, and they say so");
}

#[test]
fn a_first_deer_that_is_lost_is_not_the_end_of_the_first_hunt() {
    let mut s = Scene::new();
    s.hunting.tasks.first = First::Wait;
    s.shoot("deer", 1001);
    s.run(0.1);
    assert_eq!(s.hunting.tasks.first, First::Bring);
    let lies = s.hunting.bag.all[0].at;
    assert_eq!(s.with(|h, s, _| h.marks(s))[1].1, Some(lies));
    // In a boot it is no place to go to any more: the counter is.
    s.hunting.bag.all[0].lies = Lies::Car(7);
    assert_eq!(s.with(|h, s, _| h.marks(s))[1].1, Some(COUNTER));
    assert_eq!(s.with(|h, _, told| h.bag.car_gone(|_| false, told)), 1);
    s.run(0.1);
    assert_eq!((s.hunting.tasks.first, s.with(|h, s, _| h.marks(s))[1].1), (First::Wait, Some(HIDES[0].at)));
    // A rifle of one's own is as good as a loan.
    (s.hunting.tasks.first, s.arms) = (First::Weapon, vec!["rifle"]);
    s.run(0.1);
    assert_eq!(s.hunting.tasks.first, First::Wait);
}

#[test]
fn the_boar_of_the_fields_waits_for_a_licence_and_for_the_last_one() {
    let mut s = Scene::new();
    (s.hunting.records.sold, s.hour) = (5, 18.0);
    assert!(s.with(|h, s, told| h.choose(Row::Work(Job::Boar), s, told)));
    let until = std::mem::take(&mut s.hunting.law.until);
    assert!(s.with(|h, s, _| h.special(s)).is_empty() && s.with(|h, s, _| h.marks(s))[1].1 == Some(COUNTER));
    s.hunting.law.until = until;
    assert_eq!(s.with(|h, s, _| h.marks(s))[1].1, Some(tasks::FIELD));
    s.shoot("boar", CROP_BOAR);
    assert!(s.hunting.tasks.on.is_none());
    // Days later the first one is still in the pickup.
    s.day += 4;
    assert!(!s.with(|h, s, told| h.choose(Row::Work(Job::Boar), s, told)), "a second one with the same number");
    s.hunting.bag.all.clear();
    s.hunting.law.until = 0.0;
    assert!(!s.with(|h, s, told| h.choose(Row::Work(Job::Boar), s, told)), "a job nobody may do");
    s.hunting.law.until = until;
    assert!(s.with(|h, s, told| h.choose(Row::Work(Job::Boar), s, told)));
}

#[test]
fn far_prints_cost_nothing() {
    let mut s = Scene::new();
    let eye = s.hero.at;
    s.hunting.trail.tread("deer", eye + Vec3::X * 60.0, 0.0, false, 0.0);
    assert_eq!(s.hunting.look(eye, 5.0), s.hunting.look(eye, 9.0), "drawn again for nobody");
    assert_ne!(s.hunting.look(eye + Vec3::X * 50.0, 5.0), s.hunting.look(eye + Vec3::X * 50.0, 9.0));
}
