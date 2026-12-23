//! The rules, in the real layouts among the city's real walls: `tests/around.txt` holds the boxes of the city near the hideouts
//! (kind, centre, size, yaw, pitch), so that the tests need no imported files.

use crate::{
    build::Block,
    groups::GROUPS,
    layout::{Bulb, LAYOUTS, Layout, What},
    mind::{Guard, Mind, News, Scene, Squad},
    nav::{Move, Nav},
    sense::{self, Noise, NoiseKind, Prey, flat, glimpse, hears, in_hand, light_at},
    stash::{BUYERS, Ledger, MOST_EXTRA, Morning, REFILL, Visit},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{Kind, Obb, World};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
    rc::Rc,
    sync::OnceLock,
};

mod turf;

fn city(text: &str) -> Vec<Obb> {
    let one = |line: &str| {
        let (kind, rest) = line.split_once(' ')?;
        let v: Vec<f32> = rest.split(' ').map(|n| n.parse().ok()).collect::<Option<_>>()?;
        let kind = match kind {
            "f" => Kind::Floor,
            "c" => Kind::Camera,
            _ => Kind::Solid,
        };
        Some(Obb::new(Vec3::new(v[0], v[1], v[2]), Vec3::new(v[3], v[4], v[5]), v[6], v[7], kind))
    };
    text.lines().map(|l| one(l).expect(l)).collect()
}
fn boxes(blocks: &[Block]) -> impl Iterator<Item = Obb> + '_ {
    blocks.iter().filter(|b| b.solid).map(|b| Obb::new(b.centre, b.size, b.yaw, 0.0, Kind::Solid))
}
/// The city with all hideouts in it, their safes shut and their loot in place.
pub(crate) fn world() -> World {
    let mut all = city(include_str!("../tests/around.txt"));
    for l in LAYOUTS.iter() {
        all.extend(boxes(&l.blocks));
        all.extend(boxes(&l.safe_blocks(false)));
        all.extend(boxes(&l.loot_blocks(|_| false)));
    }
    World::from_boxes(all)
}
/// The city round the corners of the streets, with their walls.
pub(crate) fn streets() -> World {
    let mut all = city(include_str!("../tests/corners.txt"));
    all.extend(crate::turf::CORNERS.iter().flat_map(|c| boxes(&c.wall_blocks()).collect::<Vec<_>>()));
    World::from_boxes(all)
}

struct Place {
    l: &'static Layout,
    world: World,
    nav: Nav,
}
/// Each place is worked out once.
fn place(id: &str) -> &'static Place {
    static ALL: [OnceLock<Place>; 8] = [const { OnceLock::new() }; 8];
    let i = Layout::find(id).unwrap();
    ALL[i].get_or_init(|| {
        let (l, world) = (&LAYOUTS[i], world());
        let mut nav = Nav::new(l, &world);
        nav.grow(&world, usize::MAX);
        Place { l, world, nav }
    })
}

/// A place at night, with its guards.
struct Play {
    p: &'static Place,
    squad: Squad,
    now: f64,
    news: Vec<News>,
}
const DT: f32 = 0.1;
impl Play {
    fn new(id: &str, extra: u8) -> Play {
        let p = place(id);
        let posts = p.l.guards.iter().enumerate().filter(|(_, g)| g.extra <= extra);
        let guard = |(i, g): (usize, &crate::layout::Post)| Guard::new(Some(i), g.weapon != "bat", g.boss, g.stops[0].at, g.stops[0].yaw);
        Play { p, squad: Squad::new(posts.map(guard).collect(), 7), now: 10.0, news: Vec::new() }
    }
    fn scene(&self, prey: Option<Prey>, hostile: bool) -> Scene<'static> {
        let Place { l, world, nav } = self.p;
        Scene { world, nav, layout: l, now: self.now, dt: DT, prey, hostile, fog: 0.0, smokes: &[] }
    }
    /// A small walker's world: they go where they want to and turn as fast as people do.
    fn step(&mut self, prey: Option<Prey>, hostile: bool) {
        self.now += f64::from(DT);
        let scene = self.scene(prey, hostile);
        self.squad.think(&scene, &mut self.news);
        for g in self.squad.guards.iter_mut().filter(|g| g.up()) {
            if let Some((at, yaw)) = g.steps_out.take() {
                (g.at, g.yaw) = (at, yaw);
            }
            let o = g.order;
            let q = flat(g.at) + o.way * o.speed * DT;
            let q = self.p.world.slide(q, 0.34, g.at.y + 0.35, g.at.y + 1.76).0;
            g.at = Vec3::new(q.x, self.p.world.ground(q, g.at.y + 0.35, 0.14), q.y);
            let want = o.face.unwrap_or(if o.speed > 0.0 { o.way.x.atan2(o.way.y) } else { g.yaw });
            g.yaw += sense::wrap(want - g.yaw).clamp(-7.0 * DT, 7.0 * DT);
        }
    }
    fn run(&mut self, seconds: f32, prey: Option<Prey>, hostile: bool) {
        (0..(seconds / DT) as u32).for_each(|_| self.step(prey, hostile));
    }
    /// Somebody crouching or standing in front of a guard.
    fn before(&self, i: usize, metres: f32) -> Prey {
        let g = &self.squad.guards[i];
        let at = g.at + Vec3::new(g.yaw.sin(), 0.0, g.yaw.cos()) * metres;
        Prey { at, speed: 0.0, crouched: false, in_car: false, light: 0.8 }
    }
    fn had(&self, what: News) -> bool {
        self.news.contains(&what)
    }
}

#[test]
fn eight_places_for_three_groups_each_with_a_boss_a_safe_and_two_ways_in() {
    assert_eq!(LAYOUTS.len(), 8);
    for (i, l) in LAYOUTS.iter().enumerate() {
        let loot = |w: What| l.loot.iter().filter(|x| x.what == w).count();
        assert_eq!((loot(What::Safe), l.guards.iter().filter(|g| g.boss).count()), (1, 1), "{}", l.id);
        assert!(l.ways.len() >= 2 && l.shelves.len() >= 2 && l.guards.iter().all(|g| !g.stops.is_empty()), "{}", l.id);
        assert!((1..=MOST_EXTRA).all(|n| l.guards.iter().any(|g| g.extra == n)), "{}", l.id);
        let ids: HashSet<&str> = l.loot.iter().map(|x| x.id).collect();
        assert_eq!(ids.len(), l.loot.len(), "{}", l.id);
        assert!(LAYOUTS[..i].iter().all(|m| m.at.distance(l.at) > 100.0), "{}", l.id);
    }
    assert!(GROUPS.iter().all(|g| LAYOUTS.iter().filter(|l| l.group.id == g.id).count() >= 2));
}

#[test]
fn nothing_of_ours_stands_in_a_wall_of_the_city() {
    let city = World::from_boxes(city(include_str!("../tests/around.txt")));
    for l in LAYOUTS.iter() {
        for b in l.blocks.iter().filter(|b| b.size.min_element() > 0.12) {
            let (half, y) = (b.size / 2.0 - 0.05, b.centre.y);
            let hit = city.rect_contact(flat(b.centre), Vec2::Y, Vec2::new(half.x, half.z), y - half.y, y + half.y);
            assert!(hit.is_none(), "{}: {b:?} stands in the city", l.id);
        }
    }
    for (name, at) in BUYERS {
        assert!(world().slide(flat(at), 0.34, at.y + 0.35, at.y + 1.76).1.is_none(), "{name}");
    }
}

/// All that can be reached from `from`, with jumps and drops.
fn reach(nav: &Nav, from: impl IntoIterator<Item = u32>, back: bool) -> HashSet<u32> {
    let mut before: Vec<Vec<u32>> = vec![Vec::new(); nav.nodes.len()];
    if back {
        for (i, n) in nav.nodes.iter().enumerate() {
            n.next.iter().for_each(|(m, _)| before[*m as usize].push(i as u32));
        }
    }
    let mut open: Vec<u32> = from.into_iter().collect();
    let mut seen: HashSet<u32> = open.iter().copied().collect();
    while let Some(n) = open.pop() {
        let next: Vec<u32> = if back { before[n as usize].clone() } else { nav.nodes[n as usize].next.iter().map(|x| x.0).collect() };
        open.extend(next.into_iter().filter(|m| seen.insert(*m)));
    }
    seen
}

#[test]
fn every_hideout_can_be_reached_and_left_and_nobody_gets_trapped() {
    for id in LAYOUTS.iter().map(|l| l.id) {
        let Place { l, nav, world } = place(id);
        let ways: Vec<u32> = l.ways.iter().map(|w| nav.nearest(w.1, 1.0).unwrap_or_else(|| panic!("{id}: {} is nowhere", w.0))).collect();
        let heart = nav.nearest(l.heart, 1.0).unwrap();
        for (w, name) in ways.iter().zip(&l.ways) {
            assert!(nav.route(*w, heart, true).is_some(), "{id}: not in by {}", name.0);
        }
        let from = reach(nav, ways.iter().copied(), false);
        let back = reach(nav, ways.iter().copied(), true);
        let trap = from.iter().find(|n| !back.contains(n) && l.holds(nav.nodes[**n as usize].at, 0.0));
        assert!(trap.is_none(), "{id}: no way out of {:?}", nav.nodes[*trap.unwrap() as usize].at - l.at);
        // Everything to take is in reach of somebody who stands where one can get to, with no wall in between.
        let near = |p: Vec3, r: f32| {
            let at = |n: &u32| nav.nodes[*n as usize].at;
            from.iter().any(|n| flat(at(n) - p).length() < r && (at(n).y - p.y).abs() < 1.3 && in_hand(world, at(n), p))
        };
        for x in &l.loot {
            assert!(near(x.at, 1.4), "{id}: {} is out of reach", x.id);
        }
        assert!(near(l.fuse, 0.8) && l.shelves.iter().all(|s| near(*s, 1.3)), "{id}: fuse box or a shelf is out of reach");
        for (name, p) in &l.marks {
            assert!(near(*p, 0.5), "{id}: nobody can stand at {name}");
        }
    }
}

#[test]
fn the_rooms_the_story_names_are_there() {
    for (id, name) in [("depot", "cell"), ("sunray-motel", "cell"), ("sunray-motel", "transmitter"), ("sawgrass-tower", "last door")] {
        let l = LAYOUTS.iter().find(|l| l.id == id).unwrap();
        assert!(l.marks.iter().any(|m| m.0 == name), "{id}/{name}");
    }
}

#[test]
fn guards_can_walk_their_rounds_and_the_car_has_a_free_way() {
    for id in LAYOUTS.iter().map(|l| l.id) {
        let Place { l, nav, world } = place(id);
        for (i, g) in l.guards.iter().enumerate() {
            for (a, b) in g.stops.iter().zip(g.stops.iter().cycle().skip(1)) {
                assert!(nav.path(world, a.at, b.at, false).is_some(), "{id}: guard {i} from {} to {}", a.at - l.at, b.at - l.at);
            }
            let upstairs = (g.stops[0].at.y - l.fuse.y).abs() > 2.0;
            assert!(nav.path(world, g.stops[0].at, l.fuse, false).is_some() || upstairs, "{id}: {i}");
        }
        for w in l.drive.windows(2) {
            let way = (w[1] - w[0]).normalize();
            let middle = (w[0] + w[1]) / 2.0;
            let hit = world.rect_contact(middle, way, Vec2::new(1.0, w[0].distance(w[1]) / 2.0), 0.6, 2.0);
            assert!(hit.is_none(), "{id}: something stands between {} and {}", w[0], w[1]);
        }
    }
}

// ---- unseen ----------------------------------------------------------------------------------------------------------------

/// Seconds at the safe.
const CRACK: u32 = 14;

/// Where every guard is, five times every half second, while nobody comes.
fn rounds(id: &str, seconds: u32) -> Vec<Vec<(Vec3, f32)>> {
    let mut play = Play::new(id, 0);
    let mut all = Vec::new();
    for _ in 0..seconds * 10 {
        all.push(play.squad.guards.iter().map(|g| (g.at, g.yaw)).collect());
        play.step(None, false);
    }
    assert!(play.news.is_empty(), "{id}: {:?}", play.news);
    all
}

struct Sneak<'a> {
    p: &'static Place,
    rounds: &'a [Vec<(Vec3, f32)>],
    light: HashMap<u32, f32>,
    known: HashMap<(u32, u32), bool>,
    far: HashMap<[u32; 3], Rc<Vec<u32>>>,
}
impl Sneak<'_> {
    fn prey(&mut self, n: u32) -> Prey {
        let (p, at) = (self.p, self.p.nav.nodes[n as usize].at);
        let light = *self.light.entry(n).or_insert_with(|| light_at(&p.world, &p.l.bulbs, 0.0, at));
        Prey { at, speed: 1.0, crouched: true, in_car: false, light }
    }
    fn unseen(&mut self, n: u32, t: u32) -> bool {
        if let Some(known) = self.known.get(&(n, t)) {
            return *known;
        }
        let prey = self.prey(n);
        // Outside the fence anybody may walk.
        let hidden = !self.p.l.holds(prey.at, 1.0)
            || self.rounds.get(t as usize * 5 - 4..=t as usize * 5).is_some_and(|half| {
                half.iter()
                    .flatten()
                    .all(|&(at, yaw)| at.distance(prey.at) > 1.5 && glimpse(&self.p.world, at, yaw, &prey, 1.0, 0.0) == 0.0)
            });
        self.known.insert((n, t), hidden);
        hidden
    }
    /// The first way through time and place on which nobody sees anything. It ends with `stay` half seconds at the goal.
    fn way(&mut self, start: (u32, u32), goal: Vec3, near: f32, stay: u32) -> Option<Vec<(u32, u32)>> {
        let (nodes, world) = (&self.p.nav.nodes, &self.p.world);
        // Straight steps of half a metre at a crouch; climbing takes longer, and so does the lift.
        let steps = |n: u32| {
            let here = nodes[n as usize].at;
            let near = move |m: &&(u32, Move)| m.1 == Move::Lift || flat(nodes[m.0 as usize].at - here).length() < 0.62;
            nodes[n as usize].next.iter().filter(near).map(|&(m, how)| match how {
                Move::Walk => (m, 1),
                Move::Climb => (m, 2),
                Move::Lift => (m, 4),
            })
        };
        let there = |n: u32| {
            let at = nodes[n as usize].at;
            flat(at - goal).length() < near && (at.y - goal.y).abs() < 0.8 && in_hand(world, at, goal)
        };
        let far = self.far.entry(goal.to_array().map(f32::to_bits)).or_insert_with(|| {
            // How long it takes from everywhere when nobody looks.
            let mut before: Vec<Vec<(u32, u32)>> = vec![Vec::new(); nodes.len()];
            (0..nodes.len() as u32).for_each(|n| steps(n).for_each(|(m, long)| before[m as usize].push((n, long))));
            let mut far = vec![u32::MAX; nodes.len()];
            let mut open: BinaryHeap<_> = (0..nodes.len() as u32).filter(|n| there(*n)).map(|n| Reverse((0, n))).collect();
            while let Some(Reverse((t, n))) = open.pop() {
                if t < far[n as usize] {
                    far[n as usize] = t;
                    open.extend(before[n as usize].iter().map(|(m, long)| Reverse((t + long, *m))));
                }
            }
            Rc::new(far)
        });
        let far = far.clone();
        if far[start.0 as usize] == u32::MAX {
            return None;
        }
        let mut open = BinaryHeap::from([Reverse((start.1 + far[start.0 as usize], start))]);
        let mut came: HashMap<(u32, u32), (u32, u32)> = HashMap::from([(start, start)]);
        while let Some(Reverse((_, s))) = open.pop() {
            let (n, t) = s;
            if far[n as usize] == 0 && (1..=stay).all(|k| self.unseen(n, t + k)) {
                let mut way: Vec<_> = (1..=stay).rev().map(|k| (n, t + k)).collect();
                let mut at = s;
                while at != start {
                    way.push(at);
                    at = came[&at];
                }
                way.push(start);
                way.reverse();
                return Some(way);
            }
            for (m, long) in steps(n).chain([(n, 1)]) {
                let next = (m, t + long);
                if far[m as usize] < u32::MAX && !came.contains_key(&next) && (1..=long).all(|k| self.unseen(m, t + k)) {
                    came.insert(next, s);
                    open.push(Reverse((next.1 + far[m as usize], next)));
                }
            }
        }
        None
    }
}

/// From each way in to the safe, seven seconds there, and out again: first planned on the guards' rounds, then really walked before
/// guards who think, look and listen.
fn sneak(id: &str) {
    let p = place(id);
    // The way from the roof of the tower to its street is long.
    let rounds = rounds(id, if p.l.lifts.is_empty() { 240 } else { 400 });
    let mut plan = Sneak { p, rounds: &rounds, light: HashMap::new(), known: HashMap::new(), far: HashMap::new() };
    let mut wrong = Vec::new();
    for (name, from) in &p.l.ways {
        let start = (p.nav.nearest(*from, 1.0).unwrap(), 0);
        let Some(mut way) = plan.way(start, p.l.safe, 1.5, CRACK) else {
            let stay = (0..CRACK).rev().find(|s| plan.way(start, p.l.safe, 1.5, *s).is_some());
            wrong.push(format!("no unseen way in by {name}; the longest stay is {stay:?}"));
            continue;
        };
        let in_there = *way.last().unwrap();
        let Some(out) = p.l.ways.iter().filter_map(|w| plan.way(in_there, w.1, 0.8, 0)).min_by_key(|w| w.len()) else {
            wrong.push(format!("in by {name}, but no unseen way out"));
            continue;
        };
        way.extend(out.into_iter().skip(1));

        let mut play = Play::new(id, 0);
        let mut most: f32 = 0.0;
        for pair in way.windows(2) {
            let (a, b) = (p.nav.nodes[pair[0].0 as usize].at, p.nav.nodes[pair[1].0 as usize].at);
            let ticks = (pair[1].1 - pair[0].1) * 5;
            // Out of the lift, and a moment to look around.
            let a = if flat(b - a).length() > 1.0 { b } else { a };
            for k in 1..=ticks {
                let at = a.lerp(b, k as f32 / ticks as f32);
                let speed = flat(b - a).length() / (ticks as f32 * DT);
                let light = light_at(&p.world, &p.l.bulbs, 0.0, at);
                if k % 4 == 0 {
                    let step = Noise { at, kind: NoiseKind::Step, reach: sense::steps(speed, true, 0.0) };
                    let scene = play.scene(None, false);
                    play.squad.hear(&scene, &step, &mut play.news);
                }
                play.step(Some(Prey { at, speed, crouched: true, in_car: false, light }), false);
                most = play.squad.guards.iter().fold(most, |m, g| m.max(g.notice));
                if !play.news.is_empty() {
                    wrong.push(format!("by {name}: noticed {most} at {}, {:?}", at - p.l.at, play.news));
                    play.news.clear();
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{id}: {wrong:#?}");
}
#[test]
fn unseen_through_the_lock_ups() {
    sneak("lock-ups");
}
#[test]
fn unseen_through_the_car_barn() {
    sneak("car-barn");
}
#[test]
fn unseen_through_the_net_shed() {
    sneak("net-shed");
}
#[test]
fn unseen_over_the_top_deck() {
    sneak("top-deck");
}
#[test]
fn unseen_through_the_depot() {
    sneak("depot");
}
#[test]
fn unseen_through_the_show_home() {
    sneak("show-home");
}
#[test]
fn unseen_through_the_motel() {
    sneak("sunray-motel");
}

#[test]
fn unseen_through_the_tower() {
    sneak("sawgrass-tower");
}

#[test]
fn the_tower_has_a_public_front_three_floors_and_room_for_a_helicopter() {
    let Place { l, world, nav } = place("sawgrass-tower");
    let mark = |name: &str| l.marks.iter().find(|m| m.0 == name).unwrap_or_else(|| panic!("{name}")).1;
    assert!(!l.holds(mark("lobby"), 1.0) && l.holds(mark("lobby"), 3.0) && l.holds(mark("lobby lift"), 0.0), "anybody may ask at the desk");
    let floors = ["lobby lift", "vault", "office"].map(|m| l.floor(mark(m).y));
    assert!(floors[0] < floors[1] && floors[1] < floors[2] && floors[2] == l.floor(mark("helipad").y));
    // Eleven metres square, flat and free to the sky.
    let pad = mark("helipad");
    let grid = (-11..=11).flat_map(|x| (-11..=11).map(move |z| Vec2::new(x as f32, z as f32) * 0.5));
    for p in grid.map(|d| flat(pad) + d) {
        assert!((world.ground(p, pad.y + 60.0, 0.0) - pad.y).abs() < 0.05, "something stands at {}", p - flat(pad));
    }
    // The largest rotor reaches 5.4 m; seven metres around the middle nothing is higher than one's hip.
    let round = (-14..=14).flat_map(|x| (-14..=14).map(move |z| Vec2::new(x as f32, z as f32) * 0.5)).filter(|d| d.length() <= 7.0);
    for d in round {
        assert!(world.ground(flat(pad) + d, pad.y + 60.0, 0.0) < pad.y + 1.0, "a rotor hits something at {d}");
    }
    // From floor to floor only the player goes by lift; the stairs to the roof are for everybody.
    let to = |a: &str, b: &str| nav.path(world, mark(a), mark(b), false).is_some();
    assert!(!to("lobby", "vault") && to("vault", "office") && to("office", "helipad"));
}

#[test]
fn each_searches_his_own_floor() {
    let mut play = Play::new("sawgrass-tower", 0);
    let (l, home) = (play.p.l, play.squad.guards.iter().map(|g| g.at.y).collect::<Vec<_>>());
    play.squad.raise(Some(l.heart), play.now, &mut play.news);
    let mut walked = vec![0.0; home.len()];
    for _ in 0..300 {
        let was: Vec<Vec3> = play.squad.guards.iter().map(|g| g.at).collect();
        play.step(None, false);
        play.squad.guards.iter().zip(was).zip(&mut walked).for_each(|((g, was), w)| *w += g.at.distance(was));
    }
    assert!(walked.iter().all(|w| *w > 6.0), "{walked:?}");
    assert!(
        play.squad.guards.iter().zip(&home).all(|(g, y)| y - l.at.y > 50.0 || (g.at.y - y).abs() < 0.5),
        "the lobby stays in the lobby"
    );
}

#[test]
fn help_from_outside_comes_up_by_lift_and_goes_down_again() {
    let mut play = Play::new("sawgrass-tower", 0);
    let l = play.p.l;
    let (posts, end) = (play.squad.guards.len(), *l.drive.last().unwrap());
    play.squad.raise(Some(l.heart), play.now, &mut play.news);
    for k in 0..3 {
        play.squad.join(true, Vec3::new(end.x + k as f32, l.at.y, end.y + 2.0), 0.0);
        play.squad.arrived(posts + k, play.now);
    }
    let up = |play: &Play| play.squad.guards[posts..].iter().filter(|g| g.at.y > l.at.y + 90.0).count();
    // The player shows up there now and then, so that they do not give up.
    let mut first = None;
    for t in 0..450 {
        play.squad.last_known = Some(l.heart);
        if t % 50 == 0 {
            play.squad.raise(Some(l.heart), play.now, &mut play.news);
        }
        play.step(None, false);
        first = first.or((up(&play) > 0).then_some(t));
    }
    assert!(up(&play) == 3 && first.is_some_and(|t| t > 100), "{} are up, the first after {first:?}", up(&play));
    play.run(150.0, None, false);
    assert!(!play.squad.alarm && up(&play) == 0, "{} are still up", up(&play));
}

#[test]
fn nobody_shoots_through_a_comrade() {
    // How often the one behind shoots, when the other stands so far beside the line.
    let shots = |aside: f32| {
        let mut play = Play::new("sawgrass-tower", 0);
        let at = play.p.l.at;
        let prey = Prey { at: at + Vec3::new(4.0, 0.0, -25.0), speed: 0.0, crouched: false, in_car: false, light: 1.0 };
        play.squad.raise(Some(prey.at), play.now, &mut play.news);
        let mut shot = 0;
        for _ in 0..30 {
            for (k, x, z) in [(0, -5.0, -25.0), (1, -1.0, -25.0 + aside)] {
                let g = &mut play.squad.guards[k];
                (g.at, g.yaw) = (at + Vec3::new(x, 0.0, z), std::f32::consts::FRAC_PI_2);
            }
            play.step(Some(prey), true);
            shot += u32::from(play.squad.guards[0].order.attack.is_some());
        }
        shot
    };
    assert_eq!(shots(0.0), 0);
    assert!(shots(2.0) > 10, "{}", shots(2.0));
}

#[test]
fn guards_come_out_into_the_street_after_somebody() {
    let mut play = Play::new("sunray-motel", 0);
    let prey = Prey { at: Vec3::new(-329.5, play.p.l.at.y, -225.0), speed: 0.0, crouched: false, in_car: false, light: 1.0 };
    assert!(play.p.nav.nearest(prey.at, 2.0).is_none() && play.p.l.holds(prey.at, 14.0), "beyond the grid, not too far away");
    play.squad.raise(Some(prey.at), play.now, &mut play.news);
    play.run(20.0, Some(prey), true);
    let near = play.squad.guards.iter().map(|g| flat(g.at - prey.at).length()).fold(f32::MAX, f32::min);
    assert!(near < 13.5 && play.squad.guards.iter().any(|g| g.sees), "{near}");
    assert!(play.squad.guards.iter().any(|g| !g.gun && flat(g.at - prey.at).length() < 3.0), "the bats go up to him");
}

#[test]
fn people_from_a_car_that_got_stuck_find_the_way_on_foot() {
    // On every leg of every way.
    for l in LAYOUTS.iter().filter(|l| !l.drive.is_empty()) {
        for w in l.drive.windows(2) {
            let mut play = Play::new(l.id, 0);
            let ahead = (w[1] - w[0]).normalize();
            let beside = w[0].midpoint(w[1]) + Vec2::new(ahead.y, -ahead.x) * 1.6;
            let at = Vec3::new(beside.x, l.at.y, beside.y);
            play.squad.join(false, at, 0.0);
            let who = play.squad.guards.len() - 1;
            play.squad.raise(Some(l.guards[0].stops[0].at), play.now, &mut play.news);
            play.squad.arrived(who, play.now);
            let there = (0..60).any(|t| {
                // The player shows up inside now and then, so that they do not give up.
                if t % 4 == 0 {
                    play.squad.raise(Some(l.guards[0].stops[0].at), play.now, &mut play.news);
                }
                play.run(1.0, None, false);
                l.away(play.squad.guards[who].at) < 0.5
            });
            assert!(there, "{} from {at}: got to {}", l.id, play.squad.guards[who].at);
        }
    }
}

#[test]
fn everybody_gets_a_turn_to_look_for_a_way() {
    let mut play = Play::new("sunray-motel", 2);
    let before: Vec<Vec3> = play.squad.guards.iter().map(|g| g.at).collect();
    let at = play.p.l.at + Vec3::new(8.0, 0.0, -6.0);
    for k in 0..30 {
        // Every time somewhere else, so that all want a new way.
        play.squad.raise(Some(at + Vec3::X * (k % 2) as f32 * 2.0), play.now, &mut play.news);
        play.step(None, false);
    }
    let still: Vec<usize> = (0..before.len()).filter(|i| play.squad.guards[*i].at.distance(before[*i]) < 1.5).collect();
    assert!(before.len() == 7 && still.len() <= 1, "{still:?} stand about");
}

// ---- eyes and ears ---------------------------------------------------------------------------------------------------------

#[test]
fn eyes_need_light_and_a_free_view_and_ears_hear_less_through_walls() {
    let open = World::from_boxes(Vec::new());
    let wall = Obb::new(Vec3::new(0.0, 1.5, 3.0), Vec3::new(8.0, 3.0, 0.2), 0.0, 0.0, Kind::Solid);
    let low = Obb::new(Vec3::new(0.0, 0.675, 3.0), Vec3::new(8.0, 1.35, 0.2), 0.0, 0.0, Kind::Solid);
    let (walled, fenced) = (World::from_boxes(vec![wall]), World::from_boxes(vec![low]));
    let prey = |z: f32, light: f32, crouched: bool| Prey { at: Vec3::new(0.0, 0.0, z), speed: 1.0, crouched, in_car: false, light };
    let see = |w: &World, p: Prey| glimpse(w, Vec3::ZERO, 0.0, &p, 1.0, 0.0);
    assert!(see(&open, prey(12.0, 1.0, false)) > 0.0 && see(&open, prey(12.0, 0.0, false)) == 0.0, "too dark");
    assert!(see(&open, prey(7.0, 0.0, false)) > 0.0 && see(&open, prey(7.0, 0.0, true)) == 0.0, "crouched in the dark");
    assert!(see(&open, prey(-3.0, 1.0, false)) == 0.0, "behind");
    assert!(see(&open, prey(2.0, 1.0, false)) > see(&open, prey(18.0, 1.0, false)) * 3.0, "near is faster");
    assert!(see(&walled, prey(6.0, 1.0, false)) == 0.0 && see(&fenced, prey(5.0, 1.0, true)) == 0.0, "cover");
    assert!(see(&fenced, prey(5.0, 1.0, false)) > 0.0, "over the fence");

    let noise = |z: f32, reach: f32| Noise { at: Vec3::new(0.0, 0.0, z), kind: NoiseKind::Step, reach };
    assert!(sense::steps(1.2, true, 0.0) < sense::steps(1.9, false, 0.0) && sense::steps(1.9, false, 0.0) < sense::steps(4.5, false, 0.0));
    assert!(hears(&open, Vec3::ZERO, &noise(8.0, 11.0)) && !hears(&walled, Vec3::ZERO, &noise(8.0, 11.0)));
    assert!(hears(&walled, Vec3::ZERO, &noise(5.0, 11.0)));

    let bulb = [Bulb { at: Vec3::new(0.0, 4.0, 0.0), reach: 8.0 }];
    assert!(light_at(&open, &bulb, 0.0, Vec3::Z) > 0.8 && light_at(&walled, &bulb, 0.0, Vec3::Z * 5.0) == 0.0);
}

// ---- minds -----------------------------------------------------------------------------------------------------------------

#[test]
fn seen_shouted_called_searched_and_calm_again() {
    let mut play = Play::new("net-shed", 0);
    let prey = play.before(0, 2.0);
    while !play.had(News::Seen) {
        play.step(Some(prey), true);
        assert!(play.now < 15.0);
    }
    assert!(!play.squad.alarm, "seen, but he has not shouted yet");
    play.run(2.0, Some(prey), true);
    assert!(play.had(News::Alarm) && play.squad.mood(play.now) == 3);
    assert!(play.squad.guards.iter().any(|g| g.order.attack.is_some()), "they fight");
    play.run(20.0, None, true);
    assert!(play.squad.mood(play.now) == 2 && play.had(News::Called), "they look, and somebody has called for help");
    play.run(70.0, None, false);
    assert!(play.had(News::Calm) && play.squad.mood(play.now) == 0);
    assert_eq!(play.news.iter().filter(|n| **n == News::Called).count(), 1);
}

#[test]
fn a_quick_hand_stops_the_shout() {
    let mut play = Play::new("net-shed", 0);
    let prey = play.before(0, 2.0);
    while !play.had(News::Seen) {
        play.step(Some(prey), true);
        assert!(play.now < 15.0);
    }
    let first: Vec<usize> = (0..play.squad.guards.len()).filter(|i| matches!(play.squad.guards[*i].mind, Mind::Fight)).collect();
    first.iter().for_each(|i| play.squad.fell(*i, false, play.now));
    // Nobody finds the sleepers this time.
    play.squad.guards.iter_mut().filter_map(|g| g.down.as_mut()).for_each(|d| d.found = true);
    play.run(4.0, None, false);
    assert!(!play.had(News::Alarm));
}

#[test]
fn the_courtesy_asks_a_stranger_to_leave_first() {
    let mut play = Play::new("lock-ups", 0);
    let prey = play.before(0, 5.0);
    let inside = play.p.l.holds(prey.at, 0.0);
    let prey = if inside { prey } else { Prey { at: play.squad.guards[0].at + Vec3::Z * 2.0, ..prey } };
    while !play.had(News::Seen) {
        play.step(Some(prey), false);
        assert!(play.now < 20.0, "{:?} {prey:?}", play.squad.guards[0]);
    }
    play.run(1.0, Some(prey), false);
    assert!(!play.squad.alarm && play.squad.guards.iter().all(|g| g.order.attack.is_none()), "they only talk");
    play.run(25.0, None, false);
    assert!(!play.had(News::Alarm) && play.squad.mood(play.now) == 0, "gone is good enough");
}

#[test]
fn a_sleeper_is_found_and_woken_and_a_dead_man_is_not() {
    let mut play = Play::new("net-shed", 0);
    // Right before the feet of the first one.
    let at = play.before(0, 2.5).at;
    play.squad.guards[1].at = at;
    play.squad.fell(1, false, play.now);
    play.run(25.0, None, false);
    assert!(play.had(News::Alarm) && play.had(News::Woke(1)) && play.squad.guards[1].up(), "{:?}", play.news);

    let mut play = Play::new("net-shed", 0);
    play.squad.guards[1].at = at;
    play.squad.fell(1, true, play.now);
    play.run(300.0, None, false);
    assert!(play.had(News::Alarm) && !play.squad.guards[1].up());
    assert_eq!(play.squad.standing(), play.squad.guards.len() - 1);
}

#[test]
fn a_whistle_calls_one_and_a_shot_calls_all() {
    let mut play = Play::new("depot", 0);
    let at = play.squad.guards[1].at;
    let scene = play.scene(None, false);
    play.squad.hear(&scene, &Noise { at, kind: NoiseKind::Whistle, reach: 15.0 }, &mut play.news);
    let looks = play.squad.guards.iter().filter(|g| matches!(g.mind, Mind::Look { .. })).count();
    assert_eq!((looks, play.squad.alarm), (1, false));
    play.run(30.0, None, false);
    assert_eq!(play.squad.mood(play.now), 0, "back at his post");
    play.squad.hear(&play.scene(None, false), &Noise { at, kind: NoiseKind::Shot, reach: 40.0 }, &mut play.news);
    assert!(play.squad.alarm);
}

#[test]
fn whoever_is_taken_from_behind_does_not_hear_that_step() {
    // Who is grabbed, whether they see the player already, and who turns round.
    for (grabbed, sees, turns) in [(None, false, 1), (Some(1), false, 0), (Some(1), true, 1)] {
        let mut play = Play::new("depot", 0);
        let at = play.squad.guards[1].at;
        play.squad.guards[0].at = at + Vec3::X * 0.5;
        play.squad.guards[1].sees = sees;
        play.squad.grabbed = grabbed;
        let scene = play.scene(None, false);
        play.squad.hear(&scene, &Noise { at, kind: NoiseKind::Step, reach: 1.2 }, &mut play.news);
        let looks: Vec<usize> = (0..play.squad.guards.len()).filter(|i| matches!(play.squad.guards[*i].mind, Mind::Look { .. })).collect();
        assert_eq!(looks, [turns], "{grabbed:?} sees: {sees}; somebody beside them hears it");
    }
    // Any other sound they hear, and whoever is alarmed goes by the step as well.
    let mut play = Play::new("depot", 0);
    let at = play.squad.guards[1].at;
    play.squad.grabbed = Some(1);
    let scene = play.scene(None, false);
    play.squad.hear(&scene, &Noise { at, kind: NoiseKind::Whistle, reach: 15.0 }, &mut play.news);
    assert!(matches!(play.squad.guards[1].mind, Mind::Look { .. }));
    play.squad.raise(None, play.now, &mut play.news);
    play.squad.guards[1].mind = Mind::Search { spot: None, there: None };
    play.squad.hear(&scene, &Noise { at, kind: NoiseKind::Step, reach: 1.2 }, &mut play.news);
    assert!(matches!(play.squad.guards[1].mind, Mind::Search { spot: Some(_), .. }));
}

#[test]
fn somebody_goes_and_puts_the_lights_on_again() {
    for id in LAYOUTS.iter().map(|l| l.id) {
        let mut play = Play::new(id, 0);
        play.squad.lights_out = true;
        play.run(60.0, None, false);
        assert!(!play.squad.lights_out && play.had(News::LightsOn) && !play.squad.alarm, "{id}");
    }
}

// ---- what lasts ------------------------------------------------------------------------------------------------------------

#[test]
fn a_robbed_place_is_weak_then_stronger_then_as_before() {
    let l = &LAYOUTS[0];
    let mut book = Ledger { day: 10, ..Default::default() };
    let mut dice = crate::dice::Dice(3);
    let normal = book.of(l.id).posts(l).len();
    let first = book.of(l.id).worth(1000, 1);
    book.of(l.id).taken.push("safe".into());
    assert_eq!(book.leave(l, &Visit { safe: true, worth: 1000, ..Default::default() }, 10), 400, "nobody saw it");
    book.of(l.id).empty = vec![0, 1];
    let mut night = |book: &mut Ledger, day: u32| book.mornings(&LAYOUTS, day, |_| false, &mut dice);
    night(&mut book, 10 + REFILL - 1);
    assert_eq!(book.of(l.id).posts(l).len(), normal - 2);
    night(&mut book, 10 + REFILL);
    let r = book.of(l.id).clone();
    assert_eq!((r.posts(l).len(), r.taken.len(), r.back_on), (normal + 1, 0, None));
    assert!(r.worth(1000, 1) as f32 > first as f32 * 0.9 && r.extra == 1);
    night(&mut book, 30);
    assert_eq!(book.of(l.id).extra, 0, "quiet days");
    let text = serde_json::to_string(&book).unwrap();
    assert_eq!(serde_json::from_str::<Ledger>(&text).unwrap(), book);
    assert!(text.len() < 800, "the save stays small: {text}");
}

#[test]
fn the_safe_is_not_full_tomorrow_because_something_small_went_first() {
    let l = &LAYOUTS[0];
    let mut book = Ledger { day: 10, ..Default::default() };
    book.leave(l, &Visit { worth: 100, ..Default::default() }, 10);
    assert_eq!(book.of(l.id).back_on, Some(11));
    book.leave(l, &Visit { safe: true, worth: 1000, ..Default::default() }, 10);
    assert_eq!((book.of(l.id).back_on, book.of(l.id).robbed), (Some(10 + REFILL), 10));
    // A look at the empty place changes nothing.
    book.leave(l, &Visit { worth: 100, ..Default::default() }, 11);
    assert_eq!(book.of(l.id).back_on, Some(10 + REFILL));
}

#[test]
fn a_group_that_was_robbed_and_saw_who_did_it_sends_somebody() {
    let l = &LAYOUTS[0];
    let seen = Visit { seen: true, alarm: true, safe: true, worth: 1000, ..Default::default() };
    let hunts = |visit: Visit| {
        let mut book = Ledger { day: 1, ..Default::default() };
        assert_eq!(book.leave(l, &visit, 1) > 0, !visit.seen);
        let mut dice = crate::dice::Dice(11);
        (2..30).flat_map(|d| book.mornings(&LAYOUTS, d, |_| false, &mut dice)).filter(|m| *m == Morning::Hunt(l.group.index())).count()
    };
    assert_eq!(hunts(Visit { seen: false, alarm: false, ..seen }), 0, "they do not know whom to look for");
    let after: usize = (0..4).map(|k| hunts(Visit { dead: k, ..seen })).sum();
    assert!((1..=8).contains(&after), "{after}");
}

#[test]
fn every_group_is_or_are_here() {
    let read = GROUPS.each_ref().map(|g| g.found_at("Net Shed"));
    assert_eq!(read, ["NET SHED: THE COURTESY IS HERE", "NET SHED: THE TIDE IS HERE", "NET SHED: THE CIVIC STEWARDS ARE HERE"]);
}

#[test]
fn nobody_stands_or_walks_where_a_helicopter_lands() {
    let mut play = Play::new("sawgrass-tower", 2);
    let Place { l, nav, world } = play.p;
    assert_eq!(l.pads, [(l.marks.iter().find(|m| m.0 == "helipad").unwrap().1, 7.0)]);
    let (pad, far) = l.pads[0];
    let gap = |p: Vec3| if (p.y - pad.y).abs() < 2.0 { flat(p - pad).length() } else { f32::MAX };
    let stops: Vec<Vec3> = l.guards.iter().flat_map(|g| g.stops.iter().map(|s| s.at)).filter(|p| gap(*p) < f32::MAX).collect();
    assert!(stops.len() > 5 && stops.iter().all(|p| gap(*p) > far + 1.0));
    // From every post up there to every other, and in from the middle, where somebody may be after a fight.
    for (a, b) in stops.iter().flat_map(|a| stops.iter().map(move |b| (*a, *b))) {
        let way = nav.path(world, a, b, false).unwrap();
        for w in way.windows(2) {
            let near = (0..=10).map(|t| gap(w[0].lerp(w[1], t as f32 / 10.0))).fold(f32::MAX, f32::min);
            assert!(near > far - 0.3, "{near} m from the middle, from {} to {}", a - l.at, b - l.at);
        }
    }
    assert!(nav.path(world, pad, stops[0], false).is_some());
    // Round after round, with the steps aside that they make for each other. The largest rotor reaches 5.4 m.
    play.squad.guards.retain(|g| gap(g.at) < f32::MAX);
    let mut met: HashSet<usize> = HashSet::new();
    for _ in 0..1500 {
        play.step(None, false);
        for g in &play.squad.guards {
            assert!(gap(g.at) > 6.3, "{} m from the middle", gap(g.at));
            met.extend(stops.iter().position(|s| s.distance(g.at) < 0.6));
        }
    }
    assert_eq!(met.len(), stops.len(), "they still go everywhere");
}
