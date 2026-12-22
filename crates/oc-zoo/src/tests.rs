//! The rules without the game. People's bodies, which the game moves, are moved here in the simplest way.

use crate::{
    Luck, ahead,
    batch::{Batch, Eye, Shapes},
    beasts::{Beast, Fauna, Mood, Perch, plate},
    build::{Gate, solids},
    flat,
    kind::Kind,
    lamps,
    layout::*,
    lift,
    people::{COUNTER, Fate, Folks, Job, MOST, SHOWN_OUT, SNACKS},
    pose::{Look, Pose},
    tasks::*,
    wants::{Hero, News, Senses},
    yaw_of,
    zoo::{Deed, GATE_KEYS, Zoo},
};
use glam::{Vec2, Vec3};
use oc_city::collide::World;
use std::{collections::HashSet, sync::LazyLock};

const DT: f32 = 1.0 / 30.0;
/// Between a person's knees and head.
const BODY: (f32, f32) = (0.4, 1.7);

static WORLD: LazyLock<World> = LazyLock::new(|| World::from_boxes(solids().collect()));

fn hero(at: Vec2) -> Hero {
    Hero {
        at: lift(at, 0.0),
        velocity: Vec3::ZERO,
        yaw: 0.0,
        on_foot: true,
        bucket: false,
        busy: false,
        hunted: false,
        cash: 100,
        spare: 90.0,
    }
}

struct Scene {
    zoo: Zoo,
    hero: Option<Hero>,
    hour: f32,
    day: u32,
    rain: f32,
    time: f32,
    news: Vec<News>,
}
impl Scene {
    /// Day 0 has no open gates.
    fn new(hour: f32, hero: Option<Hero>) -> Scene {
        Scene { zoo: Zoo::new(7), hero, hour, day: 0, rain: 0.0, time: 0.0, news: Vec::new() }
    }
    fn senses(&self) -> Senses<'static> {
        Senses { hour: self.hour, day: self.day, rain: self.rain, time: self.time, hero: self.hero, cars: &[], solids: &WORLD }
    }
    /// So many seconds; the clock of the day stands still. `each` sees every step.
    fn run(&mut self, secs: f32, mut each: impl FnMut(&mut Scene, &[News])) {
        for _ in 0..(secs / DT) as usize {
            if let Some(h) = &mut self.hero {
                h.bucket = self.zoo.tasks.bucket();
            }
            let mut news = Vec::new();
            self.zoo.think(&self.senses(), DT, &mut news);
            walk(&mut self.zoo.folks);
            self.time += DT;
            each(self, &news);
            self.news.append(&mut news);
        }
    }
    fn paid(&self) -> i64 {
        self.news.iter().map(|n| if let News::Pay { amount, .. } = n { *amount } else { 0 }).sum()
    }
}

/// Stands in for core: everybody goes where they want to, but not through walls.
fn walk(folks: &mut Folks) {
    for f in folks.list.iter_mut() {
        let o = f.order;
        f.at = WORLD.slide(f.at + o.way * o.speed * DT, 0.3, BODY.0, BODY.1).0;
        f.yaw = o.face.unwrap_or(if o.speed > 0.1 { yaw_of(o.way) } else { f.yaw });
    }
    folks.list.retain(|f| f.fate == Fate::Here);
}

fn meet(a: Rect, b: Rect) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

#[test]
fn pens_houses_and_paths_lie_beside_each_other_inside_the_hedge() {
    let mut all: Vec<(String, Rect)> = PENS.iter().map(|p| (p.id.to_string(), p.rect)).collect();
    all.extend([("yard".into(), YARD), ("cafe".into(), CAFE), ("office".into(), OFFICE)]);
    for (i, (name, r)) in all.iter().enumerate() {
        // The ticket office is part of the hedge.
        assert!(r[0] > GROUNDS[0] && r[2] < GROUNDS[2] && r[1] > GROUNDS[1] && r[3] < GROUNDS[3] + 3.0, "{name}");
        for (other, q) in &all[i + 1..] {
            assert!(!meet(*r, *q), "{name} lies on {other}");
        }
        for w in WAYS.iter().filter(|w| w.2 == Way::Path) {
            let (low, high) = (NODES[w.0].min(NODES[w.1]) - PATH_HALF, NODES[w.0].max(NODES[w.1]) + PATH_HALF);
            assert!(!meet(*r, [low.x, low.y, high.x, high.y]), "{name} lies on the path from {} to {}", w.0, w.1);
        }
    }
    let many: usize = PENS.iter().flat_map(|p| p.kinds).map(|k| k.1).sum();
    assert_eq!(Fauna::new(1).list.len(), many);
    assert!(Kind::ALL.iter().all(|k| PENS.iter().any(|p| p.kinds.iter().any(|q| q.0 == *k))));
}

#[test]
fn one_can_walk_from_the_street_to_every_pen_and_stand_where_there_is_something_to_do() {
    let free = |p: Vec2, r: f32| WORLD.slide(p, r, BODY.0, BODY.1).0.distance(p) < 0.01;
    let mut wrong = Vec::new();
    let mut check = |what: &str, from: Vec2, to: Vec2, wide: bool, r: f32| {
        let mut at = from;
        for next in route(from, to, wide) {
            let n = (at.distance(next) / 0.4).ceil().max(1.0);
            if let Some(p) = (0..=n as i32).map(|i| at.lerp(next, i as f32 / n)).find(|p| !free(*p, r)) {
                wrong.push(format!("{what}: something stands at {p}"));
                return;
            }
            at = next;
        }
        if at.distance(to) > 0.01 {
            wrong.push(format!("{what}: ends at {at}"));
        }
    };
    let street = NODES[17];
    for p in PENS.iter() {
        check(p.id, street, p.server(), false, 0.3);
        check(p.id, street, p.gate_out(), true, 0.85);
        check(p.id, p.gate_out(), p.gate_out(), true, 0.85);
    }
    for (what, to) in [("tickets", COUNTER), ("café", SNACKS), ("way out", SHOWN_OUT), ("yard", BUCKETS + v(1.5, 0.0))] {
        check(what, street, to, false, 0.3);
    }
    // Through the open gate and over the moat, as an elephant goes.
    for p in PENS.iter().filter(|p| p.id != "snakes") {
        let (a, b) = (p.gate_out(), p.gate_in());
        if (0..=20).any(|i| !free(a.lerp(b, i as f32 / 20.0), 0.85)) {
            wrong.push(format!("{}: the gate is too narrow", p.id));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Eight minutes at noon with nobody there.
#[test]
fn each_kind_does_what_its_sign_says_and_stays_in_its_pen() {
    let mut fauna = Fauna::new(11);
    let (mut seen, mut news, mut wrong) = (HashSet::new(), Vec::new(), Vec::new());
    let (mut swam, mut galloped) = (HashSet::new(), HashSet::new());
    let (mut asleep, mut steps) = (0, 0);
    for n in 0..8 * 60 * 30 {
        let time = n as f32 * DT;
        fauna.step(&Senses { hour: 12.0, day: 0, rain: 0.0, time, hero: None, cars: &[], solids: &WORLD }, &mut news);
        steps += 1;
        for (i, b) in fauna.list.iter().enumerate() {
            seen.insert((b.kind(), b.look.pose as u32));
            if b.kind() == Kind::Penguin && b.look.pose == Pose::Swim {
                swam.insert(i);
            }
            if b.kind() == Kind::Zebra && b.look.speed > 2.5 {
                galloped.insert(i);
            }
            asleep += usize::from(b.kind() == Kind::Lion && matches!(b.look.pose, Pose::Sleep | Pose::Sprawl));
            if n % 30 == 0 && wrong.len() < 9 {
                let (pen, p) = (&PENS[b.pen], b.place());
                if !b.look.at.is_finite() || !pen.holds(p) {
                    wrong.push(format!("{:?} is out at {p}", b.kind()));
                }
                let stuck = pen.blocks().any(|r| pen.own(p).distance(r.at) < r.r - 0.4);
                if b.perch == Perch::Ground && stuck {
                    wrong.push(format!("{:?} is in a rock or a tree at {p}", b.kind()));
                }
            }
        }
    }
    let kept = [
        (Kind::Elephant, Pose::Shower),
        (Kind::Giraffe, Pose::Browse),
        (Kind::Bear, Pose::Rear),
        (Kind::Monkey, Pose::Climb),
        (Kind::Monkey, Pose::Hang),
        (Kind::Kangaroo, Pose::Box),
        (Kind::Flamingo, Pose::OneLeg),
        (Kind::Flamingo, Pose::Dance),
        (Kind::Hippo, Pose::Swim),
        (Kind::Seal, Pose::Swim),
        (Kind::Crocodile, Pose::Call),
        (Kind::Tortoise, Pose::Graze),
        (Kind::Gorilla, Pose::Sit),
    ];
    wrong.extend(kept.iter().filter(|k| !seen.contains(&(k.0, k.1 as u32))).map(|k| format!("never {k:?}")));
    if swam.len() < 9 || galloped.len() < 4 {
        wrong.push(format!("{} penguins swam and {} zebras galloped", swam.len(), galloped.len()));
    }
    // Nearly always; he may have had to walk to his rock.
    if asleep * 2 < steps {
        wrong.push(format!("the lion slept {asleep} of {steps}"));
    }
    if !news.iter().any(|n| matches!(n, News::Splash { at, .. } if at.y > 1.2)) {
        wrong.push("no elephant had water on its back".into());
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_lion_roars_at_dusk_and_they_sleep_at_night() {
    let mut s = Scene::new(19.0, None);
    s.run(90.0, |_, _| {});
    let roars = s.news.iter().filter(|n| matches!(n, News::Sound { name: "roar", volume, .. } if *volume > 0.95)).count();
    assert!((1..=9).contains(&roars), "{roars}");

    // Under their roofs, or in their pools.
    let mut s = Scene::new(23.0, None);
    s.run(150.0, |_, _| {});
    let up: Vec<_> = s.zoo.fauna.list.iter().filter(|b| b.kind().is_big() && b.look.pose == Pose::Stand).map(Beast::kind).collect();
    assert!(up.len() <= 2, "{up:?} are still about");
}

#[test]
fn at_the_hour_the_keeper_comes_and_they_stand_at_their_plates() {
    let pen = &PENS[ELEPHANTS];
    let mut s = Scene::new(13.0, Some(hero(pen.at(6.0, -2.0))));
    s.run(50.0, |_, _| {});
    for b in s.zoo.fauna.list.iter().filter(|b| b.pen == ELEPHANTS) {
        let build = b.kind().build();
        let plate = plate(ELEPHANTS, b.slot, build.girth * b.look.size, build.long * b.look.size);
        assert!(b.place().distance(plate) < 1.6, "elephant {} is at {}, its hay at {plate}", b.slot, b.place());
    }
    let mut hay = 0;
    s.zoo.items(s.time, None, |i| hay += usize::from(i.thing == crate::batch::Thing::Hay));
    let said = s.news.iter().filter(|n| matches!(n, News::Say { who: "Keeper", .. })).count();
    assert!(hay >= 4 && said >= 1 && s.zoo.folks.thrower().is_some(), "{hay} heaps, {said} lines");
    // Once for each meal, not again and again.
    s.zoo.fauna.meals[ELEPHANTS] = 0.0;
    s.run(0.2, |_, _| {});
    assert_eq!(s.zoo.fauna.meals[ELEPHANTS], 0.0);
}

#[test]
fn a_rhino_warns_before_it_runs_and_leaves_somebody_alive() {
    let mut s = Scene::new(12.0, None);
    let rhino = s.zoo.fauna.list.iter().position(|b| b.kind() == Kind::Rhino).unwrap();
    let (at, middle) = (s.zoo.fauna.list[rhino].place(), PENS[RHINOS].at(0.0, 35.0));
    s.hero = Some(Hero { spare: 5.0, ..hero(at + (middle - at).clamp_length_max(6.0)) });
    let (mut first, mut threat) = (None, false);
    s.run(30.0, |s, news| {
        threat |= s.zoo.fauna.list[rhino].look.pose == Pose::Threat;
        for n in news {
            if let News::Knock { harm, kind, .. } = n {
                assert!(*harm <= 5.0 && *kind == Kind::Rhino && threat);
                first.get_or_insert(s.time);
            }
        }
    });
    assert!(first.is_some_and(|t| t > 2.0), "{first:?}");

    // Outside the rail nobody is run over.
    let mut s = Scene::new(12.0, Some(hero(PENS[RHINOS].at(0.0, -2.0))));
    s.run(20.0, |_, _| {});
    assert!(!s.news.iter().any(|n| matches!(n, News::Knock { .. })));
}

#[test]
fn whoever_is_shot_or_run_over_gets_up_again_and_the_player_has_to_go() {
    let mut s = Scene::new(12.0, None);
    s.zoo.tasks.season = true;
    let mut news = Vec::new();
    let lion = s.zoo.fauna.list.iter().position(|b| b.kind() == Kind::Lion).unwrap();
    let at = s.zoo.fauna.list[lion].look.at;
    let senses = s.senses();
    s.zoo.shot(at + Vec3::Y * 4.0, at, true, &senses, &mut news);
    assert!(matches!(s.zoo.fauna.list[lion].mood, Mood::Down(_)));
    assert!(!s.zoo.fauna.strike(lion, flat(at), &mut news), "it lies there already");
    assert!(!s.zoo.tasks.admitted(0) && s.zoo.tasks.admitted(1));
    assert!(!news.iter().any(|n| matches!(n, News::Pay { .. })), "nobody pays for that");

    // The first of the list, so that no other one can be meant.
    let at = s.zoo.fauna.list[0].place();
    let car = Vec3::new(0.9, 0.7, 2.2);
    s.zoo.rams(at, v(0.0, 2.0), car, true, &senses, &mut news);
    assert!(!matches!(s.zoo.fauna.list[0].mood, Mood::Down(_)), "a slow car pushes nobody over");
    s.zoo.rams(at, v(0.0, 12.0), car, true, &senses, &mut news);
    assert!(matches!(s.zoo.fauna.list[0].mood, Mood::Down(_)));
    s.run(25.0, |_, _| {});
    assert!(s.zoo.fauna.list.iter().all(|b| !matches!(b.mood, Mood::Down(_))));
}

#[test]
fn a_monkey_takes_ten_dollars_and_gives_nine_back() {
    let mut s = Scene::new(12.0, Some(hero(PENS[MONKEYS].at(0.0, -1.5))));
    s.run(100.0, |_, _| {});
    let at = |what: &News| s.news.iter().position(|n| n == what);
    assert!(at(&News::Stole).is_some() && at(&News::Stole) < at(&News::Returned), "{:?} {:?}", at(&News::Stole), at(&News::Returned));
    assert_eq!(s.paid(), -1);
}

#[test]
fn the_gates_stand_open_only_when_the_player_can_help() {
    let out = |day: u32, hour: f32, rain: f32, hero: Hero| {
        let mut s = Scene { day, rain, ..Scene::new(hour, Some(hero)) };
        s.run(0.1, |_, _| {});
        s.zoo.tasks.loose.is_some()
    };
    let near = hero(GATE + v(0.0, 60.0));
    assert!(out(1, 10.0, 0.0, near) && out(4, 16.0, 0.0, near));
    assert!(!out(2, 10.0, 0.0, near) && !out(1, 18.0, 0.0, near) && !out(1, 10.0, 0.9, near));
    assert!(!out(1, 10.0, 0.0, Hero { busy: true, ..near }) && !out(1, 10.0, 0.0, Hero { hunted: true, ..near }));
    assert!(!out(1, 10.0, 0.0, hero(GATE + v(0.0, 400.0))));
}

#[test]
fn the_horn_sends_them_all_home_and_that_pays() {
    let mut s = Scene::new(12.0, None);
    let mut news = Vec::new();
    s.zoo.lets_out(0, &mut news);
    let all = s.zoo.fauna.strays().count();
    assert!(all >= 6 && news.iter().any(|n| matches!(n, News::Radio(_))));
    s.run(260.0, |s, _| {
        let places: Vec<Vec2> = s.zoo.fauna.strays().map(|(_, b, _)| b.place()).collect();
        places.iter().for_each(|p| s.zoo.fauna.horn(*p));
    });
    let left: Vec<_> = s.zoo.fauna.strays().map(|(_, b, t)| (b.kind(), b.place(), t.leg)).collect();
    assert!(left.is_empty() && s.zoo.tasks.loose.is_none(), "still out: {left:?}");
    assert_eq!(s.paid(), EACH * all as i64 + ALL_HOME);
    // Not twice a day.
    let mut s = Scene { day: 1, zoo: s.zoo, ..Scene::new(12.0, Some(hero(GATE))) };
    s.zoo.tasks.fled = Some(1);
    s.run(0.1, |_, _| {});
    assert!(s.zoo.tasks.loose.is_none());
}

#[test]
fn a_giraffe_follows_the_bucket_home() {
    let mut s = Scene::new(12.0, None);
    s.zoo.lets_out(0, &mut Vec::new());
    s.zoo.tasks.takes_lure(&mut Vec::new());
    let giraffe = |z: &Zoo| z.fauna.strays().find(|b| b.1.kind() == Kind::Giraffe).map(|b| b.1.place());
    let from = giraffe(&s.zoo).unwrap();
    let mut way = route(from, PENS[PLAIN].gate_out(), true);
    way.reverse();
    s.hero = Some(hero(from + v(3.0, 0.0)));
    s.run(130.0, |s, _| {
        // At a walk, along the paths.
        let (Some(h), Some(to)) = (&mut s.hero, way.last()) else { return };
        let d = *to - flat(h.at);
        h.at += lift(d.clamp_length_max(1.6 * DT), 0.0);
        if d.length() < 0.3 {
            way.pop();
        }
    });
    assert!(s.news.contains(&News::Home(Kind::Giraffe)), "it is at {:?}", giraffe(&s.zoo));
}

#[test]
fn whoever_goes_away_leaves_no_animal_in_the_street() {
    let mut s = Scene::new(12.0, None);
    s.zoo.lets_out(0, &mut Vec::new());
    s.zoo.leave();
    assert!(s.zoo.fauna.strays().count() == 0 && s.zoo.tasks.loose.is_none());
    assert!(s.zoo.fauna.list.iter().all(|b| PENS[b.pen].holds(b.place())));
    // The keepers have less patience than one would think.
    s.zoo.lets_out(0, &mut Vec::new());
    let senses = s.senses();
    assert!(!s.zoo.tasks.tick(&senses, 60.0, &mut Vec::new()) && s.zoo.tasks.tick(&senses, 700.0, &mut Vec::new()));
}

#[test]
fn a_ticket_opens_the_turnstile_for_a_day() {
    let bar = GATE_KEYS + Gate::Bar.key() as u32;
    let shut = |s: &Scene| s.zoo.solids(STILE).iter().any(|b| b.0 == bar);
    let mut s = Scene::new(12.0, Some(hero(COUNTER)));
    s.run(0.1, |_, _| {});
    assert_eq!(s.zoo.offer.as_ref().map(|o| o.0), Some(Deed::Ticket));
    // Without money there is only advice.
    let (mut news, senses) = (Vec::new(), s.senses());
    s.zoo.does(&Senses { hero: s.hero.map(|h| Hero { cash: 3, ..h }), ..senses }, &mut news);
    assert!(matches!(news[..], [News::Reply(_)]) && !s.zoo.tasks.admitted(0));

    s.hero = Some(hero(STILE + v(0.0, 1.5)));
    s.run(1.0, |_, _| {});
    assert!(shut(&s));
    s.hero = Some(hero(COUNTER));
    s.run(0.1, |_, _| {});
    let senses = s.senses();
    s.zoo.does(&senses, &mut s.news);
    assert_eq!(s.paid(), -PRICE);
    assert!(s.zoo.tasks.admitted(0) && !s.zoo.tasks.admitted(1));
    s.hero = Some(hero(STILE + v(0.0, 1.5)));
    s.run(1.0, |_, _| {});
    assert!(!shut(&s) && s.zoo.offer.is_none());

    // At night it is shut, but whoever climbed in gets out again.
    let mut s = Scene::new(2.0, Some(hero(STILE + v(0.0, 1.5))));
    s.zoo.tasks.season = true;
    s.run(1.0, |_, _| {});
    assert!(shut(&s));
    s.hero = Some(hero(STILE - v(0.0, 1.5)));
    s.run(1.0, |_, _| {});
    assert!(!shut(&s));
}

#[test]
fn the_feeding_round_goes_to_four_pens_and_pays_more_in_time() {
    let mut s = Scene::new(9.0, Some(hero(BUCKETS + v(1.2, 0.0))));
    s.run(0.1, |_, _| {});
    assert_eq!(s.zoo.offer.as_ref().map(|o| o.0), Some(Deed::Round));
    let senses = s.senses();
    s.zoo.does(&senses, &mut s.news);
    let mut pens = HashSet::new();
    while let Some(to) = s.zoo.tasks.stop() {
        assert!(s.zoo.marks().any(|m| m.1 == to));
        s.hero = Some(hero(to));
        s.run(0.1, |_, _| {});
        assert_eq!(s.zoo.offer.as_ref().map(|o| o.0), Some(Deed::TipOut));
        let senses = s.senses();
        s.zoo.does(&senses, &mut s.news);
        pens.insert(PENS.iter().position(|p| p.server() == to).unwrap());
        assert!(pens.len() <= STOPS);
    }
    assert!(pens.len() == STOPS && pens.iter().all(|p| s.zoo.fauna.meals[*p] > 0.0));
    assert!(s.paid() > TIP * STOPS as i64 && !s.zoo.tasks.bucket());
}

#[test]
fn ten_kinds_in_the_picture_are_a_season_ticket() {
    let s = Scene::new(12.0, Some(hero(GATE)));
    let (mut tasks, mut news) = (Tasks::default(), Vec::new());
    for kind in Kind::ALL.into_iter().take(CARD as usize - 1).chain([Kind::ALL[0]]) {
        tasks.snaps(kind, &s.senses(), &mut news);
    }
    assert!(!tasks.season);
    let count = |news: &[News]| news.iter().filter(|n| matches!(n, News::Pay { .. })).count();
    assert_eq!(count(&news), CARD as usize - 1, "the same one counts once");
    tasks.snaps(Kind::Seal, &s.senses(), &mut news);
    assert!(tasks.season && tasks.admitted(99));
    tasks.snaps(Kind::Snake, &s.senses(), &mut news);
    assert_eq!(count(&news), CARD as usize);

    // What is in the middle of the picture counts, and only that.
    let giraffe = s.zoo.fauna.list.iter().find(|b| b.kind() == Kind::Giraffe).unwrap();
    let at = giraffe.look.at + Vec3::Y * giraffe.kind().build().back * 0.6 * giraffe.look.size;
    assert_eq!(s.zoo.fauna.framed(at - Vec3::Z * 8.0, Vec3::Z), Some(Kind::Giraffe));
    assert_eq!(s.zoo.fauna.framed(at, Vec3::Y), None);
}

#[test]
fn the_watchman_shows_somebody_out() {
    let mut s = Scene::new(23.0, Some(hero(v(-320.0, -834.0))));
    let mut led = None;
    s.run(200.0, |_, news| {
        led = led.or(news.iter().find_map(|n| if let News::Lead(to, _) = n { Some(*to) } else { None }));
    });
    assert_eq!(led, Some(SHOWN_OUT));
    assert!(s.zoo.folks.list.iter().all(|f| f.job == Job::Night), "nobody else is there at night");
    assert!(s.news.iter().any(|n| matches!(n, News::Say { who: "Night watchman", .. })));
}

#[test]
fn visitors_come_are_few_and_go_home() {
    let mut s = Scene::new(12.0, None);
    let (mut most, mut places) = (0, HashSet::new());
    s.run(60.0, |s, _| {
        let all = s.zoo.folks.list.iter().filter(|f| f.job == Job::Visitor);
        most = most.max(all.clone().count());
        places.extend(all.map(|f| (f.at / 12.0).as_ivec2()));
    });
    assert!((8..=MOST).contains(&most) && places.len() > 12, "{most} visitors in {} places", places.len());
    assert_eq!(s.zoo.folks.list.iter().filter(|f| f.job != Job::Visitor).count(), 4);
    // Only the people: what the animals do meanwhile does not matter.
    s.hour = 19.6;
    let cast = crate::people::Cast { loose: false, paid: true, stray: None };
    for _ in 0..450 * 30 {
        let senses = s.senses();
        s.zoo.folks.think(&senses, &cast, DT, &mut Vec::new());
        walk(&mut s.zoo.folks);
    }
    let left: Vec<Vec2> = s.zoo.folks.list.iter().filter(|f| f.job == Job::Visitor).map(|f| f.at).collect();
    assert!(left.is_empty(), "still there: {left:?}");
}

#[test]
fn every_kind_is_drawn_whole_in_every_pose() {
    use Pose::*;
    let poses = [
        Stand, Graze, Browse, Drink, Stoop, Sit, Lie, Sleep, Sprawl, Rear, Call, Threat, Shower, Swim, Climb, Hang, OneLeg, Clap, Dance,
        Box, Tuck, Eat, Down,
    ];
    let shapes = Shapes::default();
    let eye = Eye { at: Vec3::new(0.0, 1.6, -7.0), forward: Vec3::Z, time: 3.3 };
    for kind in Kind::ALL {
        for (i, pose) in poses.into_iter().enumerate() {
            let look =
                Look { pose, was: poses[(i + 5) % poses.len()], mix: 0.6, speed: 1.0, phase: 2.0, ..Look::new(kind, Vec3::ZERO, 0.7) };
            let mut out = Batch::default();
            shapes.draw(&look, &eye, &mut out);
            assert!(!out.indices.is_empty() && out.indices.iter().all(|i| (*i as usize) < out.positions.len()));
            assert!(out.positions.len() == out.normals.len() && out.positions.len() == out.colours.len());
            let good = out.positions.iter().all(|p| Vec3::from_array(*p).length() < 9.0);
            assert!(good, "{kind:?} falls apart in {pose:?}");
        }
        let behind = Look::new(kind, Vec3::new(0.0, 0.0, -40.0), 0.0);
        let mut out = Batch::default();
        shapes.draw(&behind, &eye, &mut out);
        assert!(out.indices.is_empty(), "{kind:?} is drawn behind the camera");
    }
}

#[test]
fn far_away_there_is_no_lamp_and_nothing_solid_and_the_same_seed_gives_the_same_zoo() {
    assert!(lamps::near(Vec3::new(0.0, 2.0, 0.0)).count() == 0 && lamps::near(lift(GATE, 2.0)).count() >= 4);
    let run = || {
        let mut s = Scene::new(12.0, None);
        s.run(20.0, |_, _| {});
        s
    };
    let (a, b) = (run(), run());
    assert!(a.zoo.solids(Vec2::ZERO).is_empty());
    assert!(a.zoo.fauna.list.iter().zip(&b.zoo.fauna.list).all(|(a, b)| a.look.at == b.look.at && a.look.pose == b.look.pose));
    assert!(ahead(yaw_of(Vec2::X)).distance(Vec2::X) < 1e-5 && Luck(1).roll() == oc_contract::Dice(1).roll());
}
