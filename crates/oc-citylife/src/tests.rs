//! The plain rules: hours, the game of volleyball, the wheel, and that everything stands where it may.

use crate::{
    crowd::{AT_ONE, CAP, Eye, LEVELS, LOOK, Progress, clear, shares, steer},
    fireworks::{self, CLIMB, RACK, shell},
    games::{self, Court, Game},
    hours::{Days, When, wet},
    places,
    places::*,
    poses, shapes, volley, wheel,
};
use glam::{Quat, Vec2, Vec3};
use oc_city::collide::{Kind, Obb, World};

/// Where missions, jobs and hideouts need their room, and the landing pad. At the end the owners of the boats that come loose, the
/// place off the beach where one is brought back to, and those who fish from the mole.
const TAKEN: [(f32, f32); 38] = [
    (540.0, -13.7),
    (605.0, 30.0),
    (608.0, 47.0),
    (611.0, 65.0),
    (605.0, 92.0),
    (611.0, 104.0),
    (608.0, 226.0),
    (608.0, 229.0),
    (608.0, 470.0),
    (72.0, 90.0),
    (60.0, 87.0),
    (69.0, 75.0),
    (76.0, 82.0),
    (84.0, 76.0),
    (99.0, 79.0),
    (113.0, 84.0),
    (128.0, 87.0),
    (142.0, 86.0),
    (668.0, -215.0),
    (690.0, -225.0),
    (662.0, -300.0),
    (608.0, -210.0),
    (585.0, -60.0),
    (585.0, -55.0),
    (580.0, -60.0),
    (195.0, 65.0),
    (200.0, 70.0),
    (490.0, 57.0),
    (495.0, 57.0),
    (69.0, -432.0),
    (75.0, -432.0),
    (227.7, 137.6),
    (606.0, 78.0),
    (606.0, 258.0),
    (604.0, -215.0),
    (656.0, -216.0),
    (624.0, -152.2),
    (637.0, -152.2),
];
/// Ground on which others have built, from corner to corner, x before z: it is theirs at every hour.
const BUILT: [(&str, [f32; 4]); 8] = [
    ("the mini golf", [30.0, 24.0, 71.5, 60.0]),
    ("its desk", [49.0, 62.5, 53.0, 67.6]),
    ("the arcade", [79.6, 57.1, 88.4, 63.0]),
    ("the basketball court", [103.6, 36.0, 120.4, 51.2]),
    ("balls into crates", [60.9, 60.3, 70.1, 70.2]),
    ("the range", [57.0, 186.0, 83.0, 220.0]),
    ("the fish stall", [606.0, 74.2, 610.9, 77.8]),
    ("the hanging tram", [-600.0, -3.2, 612.0, 3.2]),
];

fn solids(set: &shapes::Set) -> impl Iterator<Item = Obb> {
    set.parts.iter().filter(|p| p.solid).map(|p| Obb::new(p.at, p.size, p.yaw, p.pitch, Kind::Solid))
}
/// All that we build, everything set up at once, on flat ground.
fn world() -> World {
    World::from_boxes(shapes::sets(&|_| 0.0).iter().flat_map(solids).collect())
}
/// What stands there while this place is open: the market is never up beside the concert.
fn beside(v: &Venue) -> World {
    let hours = (0..14 * 48u32).map(|t| (t / 48, (t % 48) as f32 / 2.0));
    let hours: Vec<(u32, f32)> = hours.filter(|(day, hour)| v.when.open(*day, *hour)).collect();
    let all = venues();
    let up = |key: &str| all.iter().any(|o| o.set == Some(key) && hours.iter().any(|(day, hour)| o.when.open(*day, *hour)));
    World::from_boxes(shapes::sets(&|_| 0.0).iter().filter(|s| s.always || up(s.key)).flat_map(solids).collect())
}

#[test]
fn a_night_belongs_to_the_day_it_began() {
    let club = When::new(Days::Every, 21.0, 4.0);
    assert!(club.open(0, 22.0) && club.open(1, 3.9) && !club.open(1, 4.0) && !club.open(1, 20.9));
    assert!(!club.open(0, 3.0), "there was no evening before the first day");
    let friday = When::new(Days::Only(4), 21.0, 4.0);
    assert!(friday.open(5, 1.0) && !friday.open(4, 1.0) && !friday.open(5, 22.0));
}

#[test]
fn the_week_has_its_events() {
    let all = venues();
    let of = |id: &str| all.iter().find(|v| v.id == id).unwrap().when;
    let days = |id: &str, hour: f32| (0..14).filter(|d| of(id).open(*d, hour)).collect::<Vec<_>>();
    assert_eq!(days("market", 10.0), [5, 12]);
    assert_eq!(days("concert", 20.0), [4, 11]);
    assert_eq!(days("building site", 9.0).len(), 10);
    // Every Saturday, and a few more.
    assert_eq!(days("fireworks", 21.5), [5, 7, 12]);
    assert_eq!(of("market").until(0, 10.0), Some(118.0));
    assert_eq!(of("market").until(5, 9.0), Some(0.0));
    assert_eq!(of("market").until(5, 16.0), Some(160.0));
}

#[test]
fn people_know_what_is_on() {
    let all = venues();
    assert_eq!(what_is_on(&all, 0, 12.0, 0), "Funfair: today at 15:00. You should come.");
    assert_eq!(what_is_on(&all, 5, 10.0, 0), "Saturday market? Go and see, it is on until 15:00.");
    assert_eq!(what_is_on(&all, 5, 10.0, 1), "Funfair: today at 15:00. You should come.");
    assert_eq!(what_is_on(&[], 5, 10.0, 0), "Nothing much is on this week.");
}

#[test]
fn a_shower_does_not_send_everybody_to_and_fro() {
    let mut was = false;
    let felt: Vec<bool> = [0.0, 0.2, 0.3, 0.2, 0.12, 0.05, 0.2]
        .into_iter()
        .map(|rain| {
            was = wet(was, rain);
            was
        })
        .collect();
    assert_eq!(felt, [false, false, true, true, true, false, false]);
}

#[test]
fn the_cap_holds_and_the_nearest_place_comes_first() {
    let mut asks = [(0, 50.0, 23), (1, 10.0, 15), (2, 80.0, 5)];
    let got: Vec<_> = shares(&mut asks, (CAP, AT_ONE)).collect();
    assert_eq!(got, [(1, 15), (0, 15), (2, 0)]);
    let mut one = [(7, 0.0, 99)];
    assert_eq!(shares(&mut one, (CAP, AT_ONE)).collect::<Vec<_>>(), [(7, AT_ONE)]);
    // The far place gets what is left, also of a lower quality.
    let few: usize = shares(&mut asks, LEVELS[0]).map(|s| s.1).sum();
    assert_eq!((few, LEVELS[1]), (LEVELS[0].0, (CAP, AT_ONE)));
    assert!(LEVELS.iter().all(|l| l.1 <= l.0) && LEVELS.is_sorted());
}

#[test]
fn they_walk_round_what_stands_in_the_way() {
    let mut side = 0.0;
    assert_eq!(steer(Vec2::X, &mut side, |_| true), Vec2::X);
    let way = steer(Vec2::X, &mut side, |w| w.y.abs() > 0.5);
    assert!(way.y > 0.5 && way.x > 0.5 && side == 1.0);
    // Whoever passes on the other side stays there.
    side = -1.0;
    assert!(steer(Vec2::X, &mut side, |w| w.y.abs() > 0.5).y < -0.5);
    assert_eq!(steer(Vec2::X, &mut side, |_| false), Vec2::ZERO);
    assert_eq!(side, 1.0);

    let mut p = Progress::default();
    for (x, now, stuck) in [(0.0, 1.0, 0), (0.1, 5.0, 1), (0.1, 9.0, 2), (2.0, 9.1, 0)] {
        p.update(Vec2::new(x, 0.0), now);
        assert_eq!(p.stuck, stuck, "at {now}");
    }
}

#[test]
fn nobody_appears_before_the_players_eyes() {
    let wall = Obb::new(Vec3::new(0.0, 1.5, 10.0), Vec3::new(6.0, 5.0, 0.4), 0.0, 0.0, Kind::Solid);
    let world = World::from_boxes(vec![wall]);
    let eye = Eye { at: Vec3::new(0.0, 1.6, 0.0), forward: Vec3::Z };
    assert!(!eye.misses(&world, Vec3::new(0.0, 0.0, 6.0)), "in front of the wall");
    assert!(eye.misses(&world, Vec3::new(0.0, 0.0, 14.0)), "behind it");
    assert!(eye.misses(&world, Vec3::new(0.0, 0.0, -9.0)), "behind the camera");
    assert!(!eye.misses(&world, Vec3::new(40.0, 0.0, 60.0)), "beside the wall");
    assert!(eye.misses(&world, Vec3::new(100.0, 0.0, 120.0)), "too far off");
}

#[test]
fn the_volleyball_clears_the_net_and_meets_the_hands() {
    let moment = |k: u64, t: f32| k as f64 * volley::TOUCH as f64 + t as f64;
    for k in 0..400 {
        let (a, b) = (volley::touch(k), volley::touch(k + 1));
        assert!(a.x.abs() < 4.0 && a.z.abs() < 8.0 && (a.z < 0.0) == (volley::player(k) < 2));
        if a.z * b.z < 0.0 {
            let over = volley::TOUCH * a.z / (a.z - b.z);
            assert!(volley::ball(moment(k, over)).y > volley::NET + 0.3);
        }
        // One flight ends where the next begins, and the right one is there with raised arms.
        let end = moment(k, volley::TOUCH - 0.001);
        assert!(volley::ball(end).distance(b) < 0.05);
        let who = volley::player(k + 1);
        assert!(volley::place(who, end).distance(Vec2::new(b.x, b.z)) < 1e-3 && volley::arms(who, end) > 0.9);
    }
}

#[test]
fn nobody_stands_in_the_rim_or_in_a_cabin() {
    let aside = |p: Vec3, angle: f32| wheel::aside(p, 0.34, 1.76, angle);
    let gate = Vec3::new(0.0, wheel::PLATFORM, wheel::GATE.y - wheel::FOOT.y);
    let mut pushed = 0;
    for angle in (0..160).map(|i| i as f32 * 0.0393) {
        assert_eq!(aside(gate, angle), None, "whoever waits on the platform is left alone");
        for (x, z) in (-24..=24).flat_map(|x| (-8..=8).map(move |z| (x as f32 * 0.4, z as f32 * 0.2))) {
            // On the ground, on the platform, and in a jump.
            for up in [0.0, wheel::PLATFORM, 1.1] {
                let Some(out) = aside(Vec3::new(x, up, z), angle) else { continue };
                pushed += 1;
                assert!(out.y == up && out.distance(Vec3::new(x, up, z)) < 1.45, "{x} {up} {z} to {out}");
                // Pushed along by a cabin, a jumper may come under the rim: that takes one step more.
                let out = aside(out, angle).unwrap_or(out);
                assert!(aside(out, angle).is_none_or(|p| p.distance(out) < 1e-3), "{out} is still in it");
            }
        }
    }
    assert!(pushed > 1000, "{pushed}");
}

#[test]
fn the_wheel_brings_everybody_to_the_platform() {
    let gate = Vec3::new(0.0, wheel::PLATFORM, 0.0);
    assert!(wheel::floor(0, 0.0).distance(gate) < 0.1);
    let (mut angle, mut speed, mut seen, mut top) = (0.0f32, 0.0f32, [false; wheel::CABINS], 0.0f32);
    for _ in 0..(100.0 / 0.05) as usize {
        speed = wheel::speed(speed, true, 0.05);
        let before = wheel::floor(3, angle);
        angle += speed * 0.05;
        let moved = wheel::floor(3, angle) - before;
        assert!(moved.distance(wheel::velocity(3, angle, speed) * 0.05) < 0.01);
        top = top.max(wheel::floor(3, angle).y);
        assert!((0..wheel::CABINS).all(|i| wheel::floor(i, angle).y > wheel::PLATFORM));
        if let Some(i) = wheel::waiting(angle) {
            seen[i] = true;
        }
    }
    assert!(seen.iter().all(|s| *s) && top > 20.0 && speed <= wheel::SPEED * 1.001);
    (0..100).for_each(|_| speed = wheel::speed(speed, false, 0.05));
    assert_eq!(speed, 0.0);
}

#[test]
fn the_shells_burst_high_over_the_water() {
    let foot = Vec3::new(RACK.x, 1.0, RACK.y);
    for k in 0..100 {
        let s = shell(5, k, foot);
        assert_eq!((s.at(0.0), s), (foot, shell(5, k, foot)));
        assert!(s.at(CLIMB).distance(s.to) < 0.01 && s.to.y > 70.0 && s.to.x > RACK.x - 20.0);
        assert!((0.5..2.0).contains(&s.size));
    }
    assert!(CLIMB / fireworks::EVERY < fireworks::FLYING as f32);
}

#[test]
fn everybody_has_a_spot_of_their_own_within_the_place() {
    for v in venues() {
        let inside = |p: Vec2| p.distance(v.middle) <= v.reach;
        assert!(!v.spots.is_empty(), "{}", v.id);
        for (i, s) in v.spots.iter().enumerate() {
            assert!(inside(s.at) && s.does.to().is_none_or(inside), "{} spot {i}", v.id);
            if !matches!(s.does, Does::Cabin(_)) {
                let near = v.spots[..i].iter().filter(|o| !matches!(o.does, Does::Cabin(_))).any(|o| o.at.distance(s.at) < 0.5);
                assert!(!near, "{} spot {i} is taken", v.id);
            }
        }
        for id in v.stalls {
            let stall = STALLS.iter().find(|s| s.id == *id).unwrap();
            assert!(inside(stall.counter), "{id}");
        }
        let sets = shapes::sets(&|_| 0.0);
        assert!(v.set.is_none_or(|key| sets.iter().any(|s| s.key == key && !s.always)), "{}", v.id);
    }
}

/// Where somebody stands, and all places between there and the other end of their way.
fn on_the_way(s: &Spot) -> impl Iterator<Item = Vec2> {
    let to = s.does.to().unwrap_or(s.at);
    (0..=100).map(move |i| s.at.lerp(to, i as f32 / 100.0))
}

#[test]
fn nothing_stands_on_the_ground_of_others() {
    let on = |p: Vec2, reach: f32| {
        let on = |[a, b, c, d]: [f32; 4]| p.x > a - reach && p.y > b - reach && p.x < c + reach && p.y < d + reach;
        BUILT.iter().find(|b| on(b.1)).map(|b| b.0)
    };
    for v in venues() {
        assert_eq!(on(v.gate, 0.4), None, "gate of {}", v.id);
        for (i, s) in v.spots.iter().enumerate() {
            let on = on_the_way(s).chain(s.by.into_iter().flatten()).find_map(|p| on(p, 0.4));
            assert_eq!(on, None, "{} spot {i}", v.id);
        }
    }
    for set in shapes::sets(&|_| 0.0) {
        for p in set.parts.iter().filter(|p| p.solid) {
            assert_eq!(on(Vec2::new(p.at.x, p.at.z), p.size.x.max(p.size.z) / 2.0), None, "{} at {}", set.key, p.at);
        }
    }
}

#[test]
fn nothing_stands_on_the_places_of_missions_and_hideouts() {
    let taken = TAKEN.map(Vec2::from);
    let free = |p: Vec2, reach: f32| taken.iter().all(|t| t.distance(p) > 3.0 + reach);
    for v in venues() {
        assert!(free(v.gate, 0.0), "gate of {}", v.id);
        for (i, s) in v.spots.iter().enumerate() {
            assert!(on_the_way(s).all(|p| free(p, 0.0)), "{} spot {i}", v.id);
        }
    }
    for set in shapes::sets(&|_| 0.0) {
        for p in set.parts.iter().filter(|p| p.solid && p.at.y - p.size.y / 2.0 < 2.2) {
            assert!(free(Vec2::new(p.at.x, p.at.z), 0.0), "{} at {}", set.key, p.at);
        }
    }
}

/// Solids are few where they come and go, and none leans: a leaning box stands in the way with its whole plan.
#[test]
fn solids_are_few_and_upright() {
    let sets = shapes::sets(&|_| 0.0);
    let mut passing = 0;
    for set in &sets {
        assert!(set.parts.iter().filter(|p| p.solid).all(|p| p.pitch == 0.0 && p.roll == 0.0), "{}", set.key);
        assert!(set.parts.iter().all(|p| p.size.min_element() > 0.0 && p.at.is_finite()), "{}", set.key);
        passing += if set.always { 0 } else { solids(set).count() };
    }
    assert!(passing <= 40, "{passing}");
}

#[test]
fn whoever_stands_or_walks_there_has_room() {
    let world = world();
    let stands = |p: Vec2| world.slide(p, 0.28, 0.35, 1.7).0.distance(p) < 0.05;
    for v in venues() {
        for (i, s) in v.spots.iter().enumerate().filter(|(_, s)| !s.does.fixed()) {
            assert!(stands(s.at), "{} spot {i} is in something", v.id);
            let Some(to) = s.does.to() else { continue };
            let way = Vec3::new(to.x - s.at.x, 0.0, to.y - s.at.y);
            let free = world.sweep(Vec3::new(s.at.x, 0.6, s.at.y), way.normalize(), way.length(), 0.28);
            assert!(free > way.length() - 0.05, "{} spot {i} gets only {free} m", v.id);
        }
        assert!(stands(v.gate), "gate of {}", v.id);
    }
    for s in &STALLS {
        assert!(stands(s.counter) && stands(s.keeper), "{}", s.id);
    }
}

/// By these places, each to be passed that near, as their minds walk it; where somebody ends who does not get through.
fn walk(world: &World, from: Vec2, way: &[(Vec2, f32)]) -> Result<(), (Vec2, Vec2)> {
    let slide = |p: Vec2| world.slide(p, 0.28, 0.35, 1.7).0;
    let (mut p, mut side) = (slide(from), 0.0);
    for (to, near) in way {
        let mut left = (p.distance(*to) / 1.35 * 2.0 + 10.0) / 0.2;
        while p.distance(*to) > *near {
            let want = (*to - p).normalize();
            let look = LOOK.min(p.distance(*to));
            let found = steer(want, &mut side, |w| clear(world, Vec3::new(p.x, 0.0, p.y), w, look));
            let way = if found == Vec2::ZERO { want } else { found };
            (0..4).for_each(|_| p = slide(p + way * 1.35 * 0.05));
            left -= 1.0;
            if left < 0.0 {
                return Err((*to, p));
            }
        }
    }
    Ok(())
}

/// Everybody's way in from the gate and out again, as their minds walk it, with everything set up that can be there then.
#[test]
fn everybody_finds_the_way_in_and_out() {
    let mut stuck = Vec::new();
    for v in venues() {
        let world = beside(&v);
        let slide = |p: Vec2| world.slide(p, 0.28, 0.35, 1.7).0;
        for (i, s) in v.spots.iter().enumerate().filter(|(_, s)| !matches!(s.does, Does::Cabin(_))) {
            assert_eq!(s.by.iter().take_while(|p| p.is_some()).count(), s.legs());
            assert!(s.by.iter().flatten().all(|p| slide(*p).distance(*p) < 0.05), "{} spot {i} goes through something", v.id);
            let by = || s.by.iter().flatten().map(|p| (*p, 0.7));
            let inward: Vec<_> = by().chain([(s.at, if s.does.fixed() { 1.0 } else { 0.7 })]).collect();
            let outward: Vec<_> = by().rev().chain([(v.gate, 1.5)]).collect();
            if !s.stays
                && let Err(at) = walk(&world, v.gate, &inward)
            {
                stuck.push(format!("{} spot {i} on the way in: {at:?}", v.id));
            }
            // A stage and a tower are left over their edge, which this flat walk does not know.
            if s.up < 0.5
                && let Err(at) = walk(&world, s.at, &outward)
            {
                stuck.push(format!("{} spot {i} on the way out: {at:?}", v.id));
            }
        }
    }
    assert!(stuck.is_empty(), "{stuck:#?}");
}

/// Hands that are farther from the shoulder than an arm is long let go of what they hold.
#[test]
fn hands_stay_within_reach_and_tools_on_the_ground() {
    use Does::*;
    let fits = |p: &poses::Posture, what: &str| {
        let hands = p.hands.unwrap();
        for (side, hand) in [0.2, -0.2].into_iter().zip(hands) {
            let shoulder = p.turn * Vec3::new(side, 0.9 + 0.52 * p.lean.cos(), 0.52 * p.lean.sin());
            assert!(shoulder.distance(hand) < 0.72, "{what}: {hand} from {shoulder}");
        }
    };
    for t in (0..200).map(|i| i as f32 * 0.137) {
        for (seed, does) in [Dance, Dance, Dance, Cheer, Guard, Dj, Sing, Strum, Paint, Knead, Hammer, Hoe].into_iter().enumerate() {
            fits(&poses::pose(does, t, seed as u32).unwrap(), &format!("{does:?}"));
        }
        let (sweeps, hoes) = (poses::sweeping(t), poses::pose(Hoe, t, 3).unwrap());
        fits(&sweeps, "Sweep");
        fits(&poses::skating(t), "Skate");
        fits(&poses::reaching((t * 0.3).fract()), "Volley");
        let p = (t * 0.4).sin();
        fits(&poses::swinging(p), "a stroke");
        fits(&poses::kicking(p), "a kick");
        fits(&poses::dribbling(p.abs()), "a bounce");
        fits(&poses::ready(), "between strokes");
        for (does, p) in [(Sweep { to: Vec2::ZERO }, sweeps), (Hoe, hoes)] {
            let (_, top, turn) = poses::tool(does, &p).unwrap();
            let end = top + turn * Vec3::NEG_Y * 1.38;
            assert!(end.y > -0.05 && end.y < 0.28, "{does:?} ends at {end}");
        }
    }
    let lies = poses::pose(Lie, 1.0, 1).unwrap();
    assert!(!lies.stands && lies.hips.y < 0.2 && lies.turn.dot(Quat::IDENTITY).abs() < 0.8);
    assert!(poses::pose(Stand, 1.0, 1).is_none());
}

/// Against the real city, when `tools/fetch-assets.mjs` has fetched it.
#[test]
fn everything_stands_on_free_ground_in_the_real_city() {
    let folder = oc_city::export::folder();
    if !folder.join("layout.json").exists() {
        return println!("SKIPPED: no city export in {}", folder.display());
    }
    let world = World::from_city(&oc_city::export::City::read(&folder).unwrap());
    let ground = |p| world.ground(p, 1.0, 0.0);
    let mut wrong = Vec::new();
    for v in venues() {
        let spots = v.spots.iter().filter(|s| !s.stays && !matches!(s.does, Does::Swim | Does::Wade { .. }));
        let by = v.spots.iter().flat_map(|s| s.by).flatten();
        for p in spots.flat_map(|s| [Some(s.at), s.does.to()]).flatten().chain(by).chain([v.gate]) {
            let y = ground(p);
            let moved = world.slide(p, 0.28, y + 0.35, y + 1.7).0.distance(p);
            if moved > 0.12 {
                wrong.push(format!("{}: {p} stands in something, {moved}", v.id));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The games on the courts: the ball never jumps, stays on the court and over the ground, and whoever plays it next gets there at the
/// speed of the game.
#[test]
fn players_get_to_the_ball_and_it_stays_on_the_court() {
    const DT: f32 = 0.05;
    for (game, wide, long) in [(Game::Tennis, 4.2, 12.2), (Game::Football, 8.5, 15.5), (Game::Hoops, 5.0, 6.0)] {
        for own in 0..8 {
            let court = Court { game, at: Vec2::new(40.0, -30.0), yaw: 0.0, own };
            let mut at: Vec<Vec2> = (0..games::players(game) as u8).map(|who| court.stand(who, 0.0)).collect();
            let (mut last, mut hits, mut held) = (court.ball(0.0), court.hits(0.0), 0);
            for i in 1..4000 {
                let now = i as f64 * DT as f64;
                let ball = court.ball(now);
                assert!(ball.distance(last) < 1.0 && ball.y > 0.04, "{game:?} {own} at {now}: {last} to {ball}");
                assert!((ball.x - 40.0).abs() < wide && (ball.z + 30.0).abs() < long, "{game:?} {own} at {now}: {ball} is off");
                last = ball;
                for (who, p) in at.iter_mut().enumerate() {
                    let to = court.stand(who as u8, now) - *p;
                    let speed = (to.length() * 3.0).min(games::PACE);
                    *p += to.normalize_or_zero() * if speed < 0.5 { 0.0 } else { speed } * DT;
                }
                // At each stroke and each kick somebody is where they can reach it.
                if std::mem::replace(&mut hits, court.hits(now)) != hits && now > 20.0 && game != Game::Hoops {
                    let near = at.iter().map(|p| p.distance(Vec2::new(ball.x, ball.z))).fold(f32::MAX, f32::min);
                    assert!(near < if game == Game::Tennis { 2.0 } else { 1.4 }, "{game:?} {own} at {now}: nobody within {near}");
                    held += 1;
                }
                // Whoever has the ball in their hands has it before them.
                for (who, p) in at.iter().enumerate().filter(|_| game == Game::Hoops && now > 20.0) {
                    if court.posture(who as u8, now).is_some_and(|p| p.hands.unwrap()[0].y < 1.9) {
                        let near = p.distance(Vec2::new(ball.x, ball.z));
                        // Or is about to catch it.
                        assert!(near < 1.5, "{own} at {now}: number {who} holds a ball that is {near} m away");
                        held += 1;
                    }
                }
            }
            assert!(held > 100, "{game:?} {own}: {held}");
        }
    }
}

#[test]
fn a_rally_goes_over_the_net_and_meets_the_racket() {
    let court = Court { game: Game::Tennis, at: Vec2::ZERO, yaw: 0.0, own: 0 };
    let mut over = 0;
    let mut last = court.ball(0.0);
    for i in 1..30_000 {
        let ball = court.ball(i as f64 * 0.01);
        if ball.z * last.z < 0.0 {
            assert!(ball.y > 1.4, "{ball} is in the net");
            over += 1;
        }
        last = ball;
    }
    assert!(over > 180, "{over}");
    let stroke = poses::swinging(0.0);
    let does = Does::Play { who: 0, on: court };
    let (gear, hand, turn) = poses::tool(does, &stroke).unwrap();
    let head = hand + turn * Vec3::NEG_Y * 0.46;
    let ball = Vec3::new(-games::RACKET.x, games::RACKET.y, games::RACKET.z);
    assert!(gear == poses::Gear::Racket && head.distance(ball) < 0.08, "{head}");
    // A ball goes in through the ring now and then, and now and then it does not.
    let hoop = Court { game: Game::Hoops, ..court };
    let shots: Vec<f32> = (0..60).map(|k| hoop.ball((k as f32 * games::SHOT + 1.05) as f64)).map(|b| b.x.hypot(b.z)).collect();
    assert!(shots.iter().all(|far| *far < 0.4), "{shots:?}");
    assert!((20..50).contains(&shots.iter().filter(|far| **far < 0.05).count()), "{shots:?}");
}

/// Against the real city: through the door in the fence, round the net, and out again.
#[test]
fn everybody_gets_to_their_court_in_the_real_city() {
    let folder = oc_city::export::folder();
    if !folder.join("layout.json").exists() {
        return println!("SKIPPED: no city export in {}", folder.display());
    }
    let world = World::from_city(&oc_city::export::City::read(&folder).unwrap());
    let courts: Vec<Venue> = venues().into_iter().filter(|v| v.court().is_some()).collect();
    assert_eq!(courts.len(), 24);
    let mut stuck = Vec::new();
    for v in &courts {
        for (i, s) in v.spots.iter().enumerate() {
            let by = || s.by.iter().flatten().map(|p| (*p, 0.7));
            let inward: Vec<_> = by().chain([(s.at, 0.7)]).collect();
            let outward: Vec<_> = by().rev().chain([(v.gate, 0.7)]).collect();
            for (from, way) in [(v.gate, &inward), (s.at, &outward)] {
                if let Err(at) = walk(&world, from, way) {
                    stuck.push(format!("{} {} spot {i}: {at:?}", v.id, v.middle));
                }
            }
            // Wherever the ball leads them there is room.
            let on = v.court().unwrap();
            for p in (0..400).map(|k| on.stand(i as u8, k as f64 * 0.7)) {
                let moved = world.slide(p, 0.28, 0.35, 1.7).0.distance(p);
                if moved > 0.05 {
                    stuck.push(format!("{} {} spot {i} plays in something at {p}", v.id, v.middle));
                    break;
                }
            }
        }
    }
    assert!(stuck.is_empty(), "{stuck:#?}");
}

/// The beach's shore for a season, as the root writes it: towels, walkers and their clothes.
fn season(towels: f32, walkers: f32, plain: bool) -> Shore {
    Shore { towels, walkers, plain }
}
const SPRING: Shore = Shore { towels: 0.5, walkers: 0.6, plain: false };
const SUMMER: Shore = Shore { towels: 1.0, walkers: 1.0, plain: false };
const AUTUMN: Shore = Shore { towels: 0.25, walkers: 0.6, plain: true };
const WINTER: Shore = Shore { towels: 0.1, walkers: 0.35, plain: true };

/// The spots of the beach that the season lets be used on a day.
fn beach_used(day: u32, shore: Shore) -> Vec<Spot> {
    let beach = places::venues().into_iter().find(|v| v.id == "beach").expect("the beach");
    slots(&beach, day, shore).into_iter().map(|s| beach.spots[s]).collect()
}
fn count(spots: &[Spot], what: fn(Does) -> bool) -> usize {
    spots.iter().filter(|s| what(s.does)).count()
}
fn towel(d: Does) -> bool {
    matches!(d, Does::Lie | Does::Low { .. })
}
fn bather(d: Does) -> bool {
    matches!(d, Does::Swim | Does::Wade { .. })
}
fn game(d: Does) -> bool {
    matches!(d, Does::Volley(_))
}
fn lifeguard(d: Does) -> bool {
    matches!(d, Does::Guard)
}
fn walker(d: Does) -> bool {
    matches!(d, Does::Jog { .. } | Does::Talk)
}

/// At the usual share (summer) every place keeps every spot, so nothing changes from before the seasons.
#[test]
fn the_usual_share_keeps_every_spot_of_every_place() {
    for venue in places::venues() {
        for day in 0..28 {
            assert_eq!(slots(&venue, day, Shore::default()), (0..venue.spots.len()).collect::<Vec<_>>(), "{} day {day}", venue.id);
        }
    }
}

/// Winter and autumn have no towels, bathers, volleyball or lifeguard on the beach, and the towels are folded in autumn too.
#[test]
fn autumn_and_winter_have_no_towels_bathers_game_or_lifeguard() {
    for day in 0..28 {
        for shore in [AUTUMN, WINTER] {
            let spots = beach_used(day, shore);
            assert_eq!(count(&spots, towel), 0, "towels on day {day} at {shore:?}");
            assert_eq!(count(&spots, bather), 0, "bathers on day {day} at {shore:?}");
            assert_eq!(count(&spots, game), 0, "volleyball on day {day} at {shore:?}");
            assert_eq!(count(&spots, lifeguard), 0, "lifeguard on day {day} at {shore:?}");
        }
    }
}

/// The volleyball game is all four of its players or none, at every share.
#[test]
fn the_game_is_all_four_or_none() {
    for towels in [0.0, 0.1, 0.25, 0.5, 0.9, 1.0] {
        for day in 0..28 {
            let games = count(&beach_used(day, season(towels, 1.0, false)), game);
            assert!(games == 0 || games == 4, "{games} players at share {towels} on day {day}");
            assert_eq!(games == 4, towels >= places::GAME_FROM, "share {towels} day {day}");
        }
    }
}

/// Spring has about half the towels and the lifeguard, and no bathers; summer has all of them.
#[test]
fn spring_has_half_the_towels_and_no_bathers() {
    let total = count(&beach_used(0, SUMMER), towel);
    let spring: usize = (0..28).map(|day| count(&beach_used(day, SPRING), towel)).sum::<usize>() / 28;
    assert!(spring > 0 && spring < total, "about half in spring: {spring} of {total}");
    for day in 0..28 {
        let spots = beach_used(day, SPRING);
        assert_eq!(count(&spots, bather), 0, "bathers in spring");
        assert_eq!(count(&spots, lifeguard), 1, "lifeguard in spring");
        assert_eq!(count(&spots, game), 4, "the game in spring");
    }
}

/// The walkers stay on a cold beach: a share of them in autumn and winter, more of them in autumn than in winter, and all in summer.
#[test]
fn the_walkers_stay_on_a_cold_beach() {
    let total = count(&beach_used(0, SUMMER), walker);
    let mean = |shore: Shore| (0..28).map(|day| count(&beach_used(day, shore), walker)).sum::<usize>() as f32 / 28.0;
    let (autumn, winter) = (mean(AUTUMN), mean(WINTER));
    assert_eq!(mean(SUMMER), total as f32, "all of them in summer");
    assert!(autumn > 0.0 && autumn < total as f32, "some walkers in autumn: {autumn} of {total}");
    assert!(winter > 0.0 && winter < autumn, "fewer in winter than in autumn: {winter} and {autumn}");
    // Not only on average: somebody walks on every day of a cold season.
    for day in 0..28 {
        assert!(count(&beach_used(day, AUTUMN), walker) > 0, "no walker in autumn on day {day}");
        assert!(count(&beach_used(day, WINTER), walker) > 0, "no walker in winter on day {day}");
    }
}

/// The same day gives the same choice of spots, and the choice changes from one day to another.
#[test]
fn the_same_day_gives_the_same_spots() {
    let beach = places::venues().into_iter().find(|v| v.id == "beach").expect("the beach");
    for day in 0..10 {
        assert_eq!(slots(&beach, day, SPRING), slots(&beach, day, SPRING), "day {day}");
    }
    let choices: Vec<Vec<usize>> = (0..10).map(|day| slots(&beach, day, SPRING)).collect();
    assert!(choices.iter().any(|c| *c != choices[0]), "the choice is not the same every day");
}

/// In autumn and winter the walkers wear jackets (no light clothes), and in summer and spring the light ones they have always had.
#[test]
fn the_walkers_wear_jackets_in_a_cold_season() {
    let beach = places::venues().into_iter().find(|v| v.id == "beach").expect("the beach");
    let talker = beach.spots.iter().find(|s| matches!(s.does, Does::Talk)).expect("a walker");
    assert!(matches!(places::dressed(&beach, talker, AUTUMN), Wear::Work(..)));
    assert!(matches!(places::dressed(&beach, talker, WINTER), Wear::Work(..)));
    assert_eq!(places::dressed(&beach, talker, SPRING), Wear::Light);
    assert_eq!(places::dressed(&beach, talker, SUMMER), Wear::Light);
}
